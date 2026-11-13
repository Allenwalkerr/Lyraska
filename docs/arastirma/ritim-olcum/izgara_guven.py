"""M1 (vuruş zaman hatası) ve M1b ("DJ'e hazır" bayrağı) tabloları: `ritim_olcum` jsonl'larından.

Kullanım: python3 -I izgara_guven.py <sonuclar.jsonl> [etiket]
Yalnızca standart kütüphane. Bootstrap: 2000 yeniden örnekleme, tohum 20261112, %95 yüzdelik aralığı.

Tanımlar (ölçümden önce yazıldı, 12 Kasım 2026):
- Olumlu ("iyi ızgara", birincil): vuruş F ≥ 0,9 (yol haritası M1b; `ritim_olcum` GOOD_BEAT_F).
- İkincil: uydurulmuş ızgaranın kendi vuruşlarının F'si ≥ 0,9 (DJ'in kullandığı ızgara).
- Izgarası kurulamayan (bpm_exact = 0) şarkı: bayrak 0, artık +∞ (en kötü puan).
- Bayrağın kopyası eşik karşılaştırması içindir; kodun bayrağıyla uyuşması ayrıca yazılır.
"""

import json
import random
import statistics
import sys
from collections import defaultdict

SEED = 20261112
BOOT = 2000
GOOD = 0.9


def auc(scored):
    pos = [s for s, y in scored if y]
    neg = [s for s, y in scored if not y]
    if not pos or not neg:
        return None
    # Sıra toplamı (Mann–Whitney), eşitlikte yarım.
    allv = sorted(scored, key=lambda x: x[0])
    ranks = {}
    i = 0
    while i < len(allv):
        j = i
        while j < len(allv) and allv[j][0] == allv[i][0]:
            j += 1
        ranks[allv[i][0]] = (i + j + 1) / 2
        i = j
    r = sum(ranks[s] for s in pos)
    return (r - len(pos) * (len(pos) + 1) / 2) / (len(pos) * len(neg))


def boot_ci(rows, stat, rng):
    vals = []
    n = len(rows)
    for _ in range(BOOT):
        sample = [rows[rng.randrange(n)] for _ in range(n)]
        v = stat(sample)
        if v is not None:
            vals.append(v)
    vals.sort()
    if not vals:
        return None, None
    return vals[int(0.025 * len(vals))], vals[min(len(vals) - 1, int(0.975 * len(vals)))]


def num(v, default):
    return default if v is None else v


def flag(r, med=8.0, p95=20.0, p99=40.0, cov=32, ratio=0.8, meter=0.5, use_p99=True):
    if not r.get("izgara_bpm_tam"):
        return False
    if r["degisken_tempo"] or r["aksak"] or r["izgara_bolum"] != 1:
        return False
    if num(r["izgara_artik_ortanca_kopya_ms"], 1e9) > med:
        return False
    if num(r["izgara_artik_p95_kopya_ms"], 1e9) > p95:
        return False
    if use_p99 and num(r["izgara_artik_p99_ms"], 1e9) > p99:
        return False
    k = num(r["izgara_kapsam"], 0)
    if k < cov or k < ratio * r["vurus_sayisi"]:
        return False
    return num(r["olcu_guveni"], 0) >= meter


def rates(rows, pred, good):
    tp = sum(1 for r in rows if pred(r) and good(r))
    fp = sum(1 for r in rows if pred(r) and not good(r))
    p = sum(1 for r in rows if good(r))
    n = len(rows) - p
    tpr = tp / p if p else None
    fpr = fp / n if n else None
    prec = tp / (tp + fp) if tp + fp else None
    return tpr, fpr, prec, tp + fp


def f3(x):
    return "-" if x is None else f"{x:.3f}".replace(".", ",")


def f1(x):
    return "-" if x is None else f"{x:.1f}".replace(".", ",")


def main():
    path = sys.argv[1]
    label = sys.argv[2] if len(sys.argv) > 2 else path
    rows = [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]
    rows = [r for r in rows if "hata" not in r]
    rng = random.Random(SEED)
    good1 = lambda r: r["vurus_f"] >= GOOD
    good2 = lambda r: num(r.get("izgara_vurus_f"), 0.0) >= GOOD
    print(f"# {label}: {len(rows)} şarkı\n")

    # Kopyanın kodla uyuşması.
    agree = sum(1 for r in rows if flag(r) == bool(r["dj_hazir"]))
    dmed = [
        abs(r["izgara_artik_ortanca_kopya_ms"] - r["izgara_artik_ortanca_ms"])
        for r in rows
        if r.get("izgara_artik_ortanca_ms") is not None and r.get("izgara_artik_ortanca_kopya_ms") is not None
    ]
    print(
        f"Bayrak kopyası kodla uyuşuyor: {agree}/{len(rows)}; ortanca artık farkı (kopya−kod) "
        f"ortancası {f3(statistics.median(dmed) if dmed else None)} ms, en büyük {f3(max(dmed) if dmed else None)} ms\n"
    )

    # M1.
    print("## M1: vuruş zaman hatası (eşleşen vuruşlar, ±70 ms), şarkı başına değerlerin dağılımı\n")
    print("| Ölçüt | n | Ortanca [%95 GA] | Ç1 | Ç3 | %90 |")
    print("|---|---|---|---|---|---|")
    for key, name in [
        ("vurus_ms_ortanca", "Vuruşlar: ortanca \\|hata\\| ms"),
        ("vurus_ms_p95", "Vuruşlar: %95 \\|hata\\| ms"),
        ("vurus_ms_isaretli_ortalama", "Vuruşlar: işaretli ortalama ms"),
        ("izgara_ms_ortanca", "Izgara: ortanca \\|hata\\| ms"),
        ("izgara_ms_p95", "Izgara: %95 \\|hata\\| ms"),
        ("izgara_ms_isaretli_ortalama", "Izgara: işaretli ortalama ms"),
        ("izgara_artik_ortanca_ms", "Uydurma artığı ortanca ms"),
        ("izgara_artik_p95_ms", "Uydurma artığı %95 ms"),
    ]:
        vals = sorted(r[key] for r in rows if r.get(key) is not None)
        if not vals:
            continue
        q = statistics.quantiles(vals, n=20)
        lo, hi = boot_ci(vals, statistics.median, rng)
        print(
            f"| {name} | {len(vals)} | {f1(statistics.median(vals))} [{f1(lo)}–{f1(hi)}] | {f1(q[4])} | {f1(q[14])} | {f1(q[17])} |"
        )
    good_rows = [r for r in rows if good1(r) and r.get("vurus_ms_ortanca") is not None]
    if good_rows:
        v = [r["vurus_ms_ortanca"] for r in good_rows]
        g = [r["izgara_ms_ortanca"] for r in good_rows if r.get("izgara_ms_ortanca") is not None]
        print(
            f"\nYalnızca vuruş F ≥ 0,9 şarkılar ({len(good_rows)}): vuruşlar ortanca {f1(statistics.median(v))} ms, "
            f"ızgara ortanca {f1(statistics.median(g) if g else None)} ms\n"
        )

    # M1b.
    for gname, good in [("birincil: vuruş F ≥ 0,9", good1), ("ikincil: ızgara F ≥ 0,9", good2)]:
        npos = sum(1 for r in rows if good(r))
        flag_auc = lambda s: auc([(1.0 if r["dj_hazir"] else 0.0, good(r)) for r in s])
        res_auc = lambda s: auc(
            [(-num(r.get("izgara_artik_p95_ms"), float("inf")), good(r)) for r in s]
        )
        med_auc = lambda s: auc(
            [(-num(r.get("izgara_artik_ortanca_ms"), float("inf")), good(r)) for r in s]
        )
        print(f"## M1b ({gname}): olumlu {npos}/{len(rows)}\n")
        print("| Puan | AUC | %95 GA |")
        print("|---|---|---|")
        for name, fn in [
            ("Bayrak (0/1, kodun)", flag_auc),
            ("−artık %95", res_auc),
            ("−artık ortanca", med_auc),
        ]:
            lo, hi = boot_ci(rows, fn, rng)
            print(f"| {name} | {f3(fn(rows))} | {f3(lo)}–{f3(hi)} |")
        tpr, fpr, prec, k = rates(rows, lambda r: bool(r["dj_hazir"]), good)
        print(
            f"\nKodun eşikleri (8/20/40 ms, 32 vuruş, %80, ölçü güveni 0,5): hazır {k}, "
            f"TPR {f3(tpr)}, FPR {f3(fpr)}, kesinlik {f3(prec)}\n"
        )
        # Eşik karşılaştırması (kopya).
        print("| Eşik takımı | Hazır | TPR | FPR | Kesinlik | AUC (=(TPR+1−FPR)/2) |")
        print("|---|---|---|---|---|---|")
        variants = [
            ("kod: 8/20/40, 32, %80, ölçü 0,5", {}),
            ("ölçü güveni koşulu yok", {"meter": -1}),
            ("%99 koşulu yok", {"use_p99": False}),
            ("kapsam yok (≥ 8, oran 0)", {"cov": 8, "ratio": 0.0}),
            ("gevşek: 10/25/50", {"med": 10, "p95": 25, "p99": 50}),
            ("gevşek: 12/30/60", {"med": 12, "p95": 30, "p99": 60}),
            ("sıkı: 6/15/30", {"med": 6, "p95": 15, "p99": 30}),
            ("yalnızca artık %95 ≤ 20 (diğer koşullar aynı)", {"med": 1e9, "use_p99": False}),
            ("yalnızca tek bölüm + kapsam", {"med": 1e9, "p95": 1e9, "use_p99": False, "meter": -1}),
        ]
        for name, kw in variants:
            pred = lambda r, kw=kw: flag(r, **kw)
            tpr, fpr, prec, k = rates(rows, pred, good)
            a = None if tpr is None or fpr is None else (tpr + 1 - fpr) / 2
            print(f"| {name} | {k} | {f3(tpr)} | {f3(fpr)} | {f3(prec)} | {f3(a)} |")
        print("\n−artık %95 eşiğinin ROC noktaları (yalnızca bu puan, başka koşul yok):\n")
        print("| %95 artık ≤ ms | TPR | FPR |")
        print("|---|---|---|")
        for t in [8, 10, 12, 15, 20, 25, 30, 40]:
            tpr, fpr, _, _ = rates(rows, lambda r, t=t: num(r.get("izgara_artik_p95_ms"), 1e9) <= t, good)
            print(f"| {t} | {f3(tpr)} | {f3(fpr)} |")
        print()

    # Tür kırılımı (birincil tanım).
    groups = defaultdict(list)
    for r in rows:
        groups[r["tur"]].append(r)
    print("## Tür kırılımı (birincil tanım)\n")
    print(
        "| Tür | n | Olumlu | Hazır | TPR | FPR | AUC bayrak | AUC −artık %95 | Vuruş ortanca \\|hata\\| ms | Işaretli ort. ms |"
    )
    print("|---|---|---|---|---|---|---|---|---|---|")
    for tur in sorted(groups):
        g = groups[tur]
        tpr, fpr, _, k = rates(g, lambda r: bool(r["dj_hazir"]), good1)
        a1 = auc([(1.0 if r["dj_hazir"] else 0.0, good1(r)) for r in g])
        a2 = auc([(-num(r.get("izgara_artik_p95_ms"), float("inf")), good1(r)) for r in g])
        v = [r["vurus_ms_ortanca"] for r in g if r.get("vurus_ms_ortanca") is not None]
        s = [r["vurus_ms_isaretli_ortalama"] for r in g if r.get("vurus_ms_isaretli_ortalama") is not None]
        print(
            f"| {tur} | {len(g)} | {sum(1 for r in g if good1(r))} | {k} | {f3(tpr)} | {f3(fpr)} | {f3(a1)} | {f3(a2)} | "
            f"{f1(statistics.median(v) if v else None)} | {f1(statistics.mean(s) if s else None)} |"
        )
    print()


if __name__ == "__main__":
    main()
