"""MUSDB ikinci turun analizi (ön kayıt ON-KAYIT-2.md §5, §7). Girdi: harman-2026-12-10.jsonl.

Kullanım: harman_analiz.py <jsonl> [7 Kasım htdemucs jsonl'i]
"""
import json, sys

import numpy as np
from scipy.stats import wilcoxon

STEMS = ["vocals", "drums", "bass", "other"]
SINGLE = ["A", "B", "C"]
NAMES = {"A": "HTDemucs", "B": "SCNet XL IHF", "C": "BS-RoFormer", "D": "Harman ort. (A+B+C)",
         "E": "Harman kök başına en iyi (LOO)", "D2": "Harman ort. (B+C)", "E*": "Kâhin kök seçimi"}
ZFT = {"B": {"bass": 9.23, "drums": 11.81, "vocals": 11.42, "other": 7.88},
       "C": {"bass": 8.48, "drums": 11.61, "vocals": 11.08, "other": 7.44}}
SEED, NBOOT, MIN_GAIN = 20261210, 10_000, 0.20

rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
songs = [r["sarki"] for r in rows]
n = len(rows)
# sdr[c][stem] -> np.array (şarkı)
sdr = {c: {s: np.array([r["adaylar"][c]["bss"][s]["SDR"] for r in rows]) for s in STEMS} for c in ["A", "B", "C", "D", "D2"]}
gs = {c: {s: np.array([r["adaylar"][c]["global_sdr"][s] for r in rows]) for s in STEMS} for c in ["A", "B", "C", "D", "D2"]}

# E: birini dışarıda bırak (öbür şarkılarda o kökte ortalaması en yüksek tek model)
E, E_choice = {s: np.zeros(n) for s in STEMS}, {s: [] for s in STEMS}
for s in STEMS:
    m = np.stack([sdr[c][s] for c in SINGLE])  # 3 × n
    for i in range(n):
        others = np.delete(m, i, axis=1).mean(axis=1)
        k = int(np.argmax(others))
        E[s][i] = m[k, i]
        E_choice[s].append(SINGLE[k])
sdr["E"] = E
oracle = {s: SINGLE[int(np.argmax([sdr[c][s].mean() for c in SINGLE]))] for s in STEMS}
sdr["E*"] = {s: sdr[oracle[s]][s] for s in STEMS}

cands = ["A", "B", "C", "D", "E", "D2", "E*"]
avg4 = {c: np.mean([sdr[c][s] for s in STEMS], axis=0) for c in cands}


def boot_ci(d):
    rng = np.random.default_rng(SEED)
    idx = rng.integers(0, len(d), size=(NBOOT, len(d)))
    means = d[idx].mean(axis=1)
    return float(np.percentile(means, 2.5)), float(np.percentile(means, 97.5))


def holm(ps):
    order = np.argsort(ps)
    adj, run = [0.0] * len(ps), 0.0
    for rank, i in enumerate(order):
        run = max(run, min(1.0, (len(ps) - rank) * ps[i]))
        adj[i] = run
    return adj


def family(metric, title):
    S = max(SINGLE, key=lambda c: metric[c].mean())
    pairs = [("B", "A"), ("C", "A"), ("D", S), ("E", S)]
    res = []
    for x, y in pairs:
        d = metric[x] - metric[y]
        lo, hi = boot_ci(d)
        p = float(wilcoxon(d, zero_method="wilcox").pvalue) if np.any(d != 0) else 1.0
        res.append({"x": x, "y": y, "ort": float(d.mean()), "ortanca": float(np.median(d)), "ga": (lo, hi), "p": p,
                    "kazanan_sarki": int((d > 0).sum())})
    for r, a in zip(res, holm([r["p"] for r in res])):
        r["p_holm"] = a
        r["iyi"] = r["ort"] >= MIN_GAIN and r["ga"][0] > 0 and a < 0.05
    print(f"\n### {title} (S = {S}, {NAMES[S]})\n")
    print("| Karşılaştırma | Ort. fark (dB) | %95 GA | Ortanca fark | Kazandığı şarkı | Wilcoxon p | Holm p | Kural |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for r in res:
        print(f"| {r['x']} − {r['y']} | {r['ort']:+.3f} | {r['ga'][0]:+.3f} … {r['ga'][1]:+.3f} | {r['ortanca']:+.3f} | "
              f"{r['kazanan_sarki']}/{n} | {r['p']:.2g} | {r['p_holm']:.2g} | {'iyi' if r['iyi'] else 'gösterilemedi'} |")
    harm = [r for r in res if r["x"] in ("D", "E") and r["iyi"]]
    if harm:
        w = max(harm, key=lambda r: metric[r["x"]].mean())["x"]
        print(f"\nHüküm: kazanan {w} ({NAMES[w]}).")
    else:
        print(f"\nHüküm: harman S'den iyi gösterilemedi; kazanan S = {S} ({NAMES[S]}).")
    return S, res


print(f"Şarkı sayısı: {n}")
print("\n### BSS Eval v4 SDR (dB), şarkılar arası ortanca / ortalama\n")
print("| Aday | Vokal | Davul | Bas | Diğer | 4 kök ortalaması |")
print("| --- | --- | --- | --- | --- | --- |")
for c in cands:
    cells = [f"{np.median(sdr[c][s]):.2f} / {sdr[c][s].mean():.2f}" for s in STEMS]
    print(f"| {c} {NAMES[c]} | " + " | ".join(cells) + f" | {np.median(avg4[c]):.2f} / {avg4[c].mean():.2f} |")

print("\nE'nin seçimleri (LOO; şarkı sayısı): " + "; ".join(
    f"{s}: " + ", ".join(f"{c} {E_choice[s].count(c)}" for c in SINGLE if E_choice[s].count(c)) for s in STEMS))
print("E* (kâhin) seçimi: " + ", ".join(f"{s} {oracle[s]}" for s in STEMS))

family(avg4, "Aile 1: 4 kök ortalaması")
family({c: sdr[c]["drums"] for c in cands}, "Aile 2: davul SDR'si")

print("\n### Tutarlılık T1: global SDR (ZFTurbo tanımı), kök başına şarkılar arası ortalama\n")
print("| Aday | Vokal | Davul | Bas | Diğer | Ortalama | Yayımlanmış (tam şarkı) | En büyük fark | ±1,0 dB |")
print("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
for c in ["A", "B", "C", "D", "D2"]:
    m = {s: gs[c][s].mean() for s in STEMS}
    av = np.mean(list(m.values()))
    if c in ZFT:
        pub = ZFT[c]
        diff = max(abs(m[s] - pub[s]) for s in STEMS)
        pubtxt = " / ".join(f"{pub[s]:.2f}" for s in STEMS) + f" ({np.mean(list(pub.values())):.2f})"
        ok = "tutar" if diff <= 1.0 else "tutmaz"
    else:
        pubtxt, diff, ok = "–", float("nan"), "–"
    print(f"| {c} | " + " | ".join(f"{m[s]:.2f}" for s in STEMS) + f" | {av:.2f} | {pubtxt} | {diff:.2f} | {ok} |")
bav = np.mean([gs["B"][s].mean() for s in STEMS]); cav = np.mean([gs["C"][s].mean() for s in STEMS])
print(f"\nSıra (yayımlanmış B > C): {'aynı' if bav > cav else 'ters'} (B {bav:.2f}, C {cav:.2f})")

if len(sys.argv) > 2:
    old = {json.loads(l)["sarki"]: json.loads(l) for l in open(sys.argv[2], encoding="utf-8") if l.strip()}
    common = [i for i, s in enumerate(songs) if s in old]
    print(f"\n### Tutarlılık T2: A kesit ↔ 7 Kasım tam şarkı (aynı {len(common)} şarkı, ortanca)\n")
    print("| Kök | Kesit (bugün) | Tam şarkı (7 Kasım) | Fark | ±1,0 dB |")
    print("| --- | --- | --- | --- | --- |")
    for s in STEMS:
        a = np.median(sdr["A"][s][common]); b = np.median([old[songs[i]]["olcum"][s]["SDR"] for i in common])
        print(f"| {s} | {a:.2f} | {b:.2f} | {a - b:+.2f} | {'tutar' if abs(a - b) <= 1.0 else 'tutmaz'} |")

print("\n### Süre (sn, 30 sn kesit başına; ayırma, 4 iş parçacığı, nice 19)\n")
for c in SINGLE:
    t = [r["adaylar"][c].get("ayirma_sn") for r in rows]
    t = np.array([x for x in t if x is not None])
    print(f"- {c} {NAMES[c]}: ortanca {np.median(t):.0f}, ortalama {t.mean():.0f}, en çok {t.max():.0f}")
tt = np.array([r["toplam_sn"] for r in rows])
print(f"- Şarkı başına toplam (kesit, üç ayırma, harman, beş museval): ortanca {np.median(tt):.0f}, toplam {tt.sum() / 3600:.2f} saat")
