"""EDM kapısı (ön kayıt ../ON-KAYIT-EDM-KAPI.md): ayar, kapılar ve istatistik.

Kullanım:
  python -I olc.py birlestir <koşu çıktı klasörü>   işçi dosyalarını sonuclar/ozellik.jsonl.gz'ye toplar
  python -I olc.py ayar                             ses kuralının eşiklerini YALNIZ ayar bölümünde seçer → esik.json
  python -I olc.py olc                              kapılar, fark, GA, Holm, hüküm (esik.json gerekir)

Ton tahminleri ve puanları önceki dosyalardan (ton2/sonuclar, ../ton-olcum/v2/sonuclar); burada yeniden
hesaplanmaz. Aday tanımları, bootstrap ve Holm `../fuzyon_olc.py`'den.
"""
import gzip
import io
import json
import math
import sys
from collections import Counter
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parent / "ton2"))
import fmak_olc  # noqa: E402
import fuzyon_olc as fo  # noqa: E402
import ozellik  # noqa: E402

RES = HERE / "sonuclar"
ESIK = HERE / "esik.json"
KEEP = ("set", "parca", "bolum", "kume", "sira", "electronic", "beatport_turu", "sha256", "bayt", "ham", "v1", "tur",
        "etiket_hatasi", "sure", "tempo_ham", "tempo", "vurus", "izgara_ms", "kapsama", "kick_orani", "hata")
CANDS = ("Ka", "Kb", "Ks", "Kc", "Kd")


def read_gz(p):
    with gzip.open(p, "rt", encoding="utf-8") as f:
        return [json.loads(x) for x in f if x.strip()]


def birlestir(run_dir):
    recs = {}
    for p in sorted(Path(run_dir).glob("ozellik.*.jsonl")):
        for x in open(p, encoding="utf-8"):
            if x.strip():
                r = json.loads(x)
                k = (r["set"], r["parca"])
                assert k not in recs, k
                recs[k] = {f: r[f] for f in KEEP if f in r}
    rows = [recs[k] for k in sorted(recs)]
    RES.mkdir(exist_ok=True)
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as g:
        for r in rows:
            g.write((json.dumps(r, ensure_ascii=False) + "\n").encode("utf-8"))
    (RES / "ozellik.jsonl.gz").write_bytes(buf.getvalue())
    print(Counter((r["set"], "hata" in r) for r in rows))


def load_features():
    return {(r["set"], r["parca"]): r for r in read_gz(RES / "ozellik.jsonl.gz")}


# ---------------------------------------------------------------- ayar (ön kayıt §3)


def grid():
    rs = [2.0 + 0.5 * i for i in range(27)] + [math.inf]
    cs = [0.9, 0.8, 0.7, 0.6, 0.5, 0.0]
    ks = [round(3.0 - 0.05 * i, 2) for i in range(41)]
    for r in rs:
        for c in cs:
            for k in ks:
                yield r, c, k


def rule(f, r, c, k):
    return bool(115.0 <= f["tempo"] <= 150.0 and f["izgara_ms"] <= r and f["kapsama"] >= c and f["kick_orani"] >= k)


def ayar():
    F = load_features()
    pos = [f for f in F.values() if f["set"] == "gsmtg" and "hata" not in f]
    neg = [f for f in F.values() if f["set"] == "fmak" and f["bolum"] == "ayar" and f.get("kume") == "birincil"
           and "hata" not in f]
    best, best_key = None, None
    for r, c, k in grid():
        sens = np.mean([rule(f, r, c, k) for f in pos])
        spec = np.mean([not rule(f, r, c, k) for f in neg])
        key = (sens >= 0.90, spec if sens >= 0.90 else sens, sens if sens >= 0.90 else spec)
        if best_key is None or key > best_key:  # eşitlikte ızgara sırasında ilk kalır
            best, best_key = {"r_max": r, "c_min": c, "k_min": k, "duyarlilik": float(sens),
                              "ozgulluk": float(spec)}, key
    best.update({"olumlu": len(pos), "olumsuz": len(neg), "olumlu_kume": "gsmtg (300)",
                 "olumsuz_kume": "fmak ayar birincil"})
    ESIK.write_text(json.dumps(best, ensure_ascii=False, indent=1) + "\n")
    print(json.dumps(best, ensure_ascii=False))


# ---------------------------------------------------------------- kapılar


def decisions(f, esik, tag):
    """Her aday için A'yı seçip seçmediği (True = A, False = F3). tag: True / False / None."""
    snd = rule(f, esik["r_max"], esik["c_min"], esik["k_min"])
    return {
        "Ka": tag is True,
        "Kb": tag is not False,
        "Ks": snd,
        "Kc": tag if tag is not None else snd,
        "Kd": not (tag is False and not snd),
    }, snd


def fmt(pr):
    return f"{pr['diff']:+.2f} ({pr['lo']:+.2f} … {pr['hi']:+.2f})"


def olc():
    esik = json.loads(ESIK.read_text())
    F = load_features()
    print("# EDM kapısı — ön kayıt ../ON-KAYIT-EDM-KAPI.md")
    print(f"eşikler (ayar bölümünden): {json.dumps(esik, ensure_ascii=False)}")
    print(f"tag_meta aktarım denetimi (§6.3), uyuşmazlık: {ozellik.self_test()}")
    print()

    # ---- FMAK: ton tahminleri ton2'den
    res2 = HERE.parent / "ton2" / "sonuclar"
    liste = {r["parca"]: r for r in read_gz(res2 / "fmak-liste.jsonl.gz")}
    rows = []  # (parca, kume, bolum, electronic, sA, sF3, tag, feat)
    drop = Counter()
    check_all_f3 = {}
    for kume in ("birincil", "elektronik", "turu-yok"):
        D = fmak_olc.load_fmak(res2, kume, liste)
        f3 = fo.consensus(D, ["A", "B", "C"])
        sA = fo.W[D["label"], D["pred"]["A"]]
        sF = fo.W[D["label"], f3]
        check_all_f3[kume] = fo.paired(sF, sA)
        for i, p in enumerate(D["ids"]):
            f = F.get(("fmak", p))
            if f is None or "hata" in f:
                drop[(kume, "yok" if f is None else "hata")] += 1
                continue
            rows.append((p, kume, f["bolum"], bool(f["electronic"]), sA[i], sF[i],
                         ozellik.tag_decision(f.get("tur")), f))
    print("## Denetimler")
    print(f"FMAK ses/özellik düşen: {dict(drop)}; ton sonucu olup özellik satırı olan: {len(rows)}")
    print(f"Denetim 2: her yerde F3, FMAK birincil kümenin tamamı: {fmt(check_all_f3['birincil'])} (SONUC-TON-2: +1,51)")
    hata_gs = sum(1 for f in F.values() if f["set"] in ("gs", "gsmtg") and "hata" in f)
    print(f"GS/GSMTG özellik hatası: {hata_gs}")

    # ---- GS
    GS = fo.load_set("giantsteps")
    gs_f3 = fo.consensus(GS, ["A", "B", "C"])
    gsA_all = fo.W[GS["label"], GS["pred"]["A"]]
    gsF_all = fo.W[GS["label"], gs_f3]
    print(f"Denetim 2: her yerde F3, GS 604: {fmt(fo.paired(gsF_all, gsA_all))} (SONUC: −0,73)")
    gs_rows = []
    for i, p in enumerate(GS["ids"]):
        f = F.get(("gs", p))
        if f is None or "hata" in f:
            continue
        gs_rows.append((p, gsA_all[i], gsF_all[i], ozellik.tag_decision([f["beatport_turu"]]), f))
    print(f"GS ölçülen: {len(gs_rows)} / {len(GS['ids'])}")
    print()

    def gate(rs, tag_override=None):
        out = {c: [] for c in CANDS}
        snd_all = []
        for r in rs:
            tag = r[-2] if tag_override is None else tag_override
            d, snd = decisions(r[-1], esik, tag)
            snd_all.append(snd)
            for c in CANDS:
                out[c].append(d[c])
        return {c: np.array(v) for c, v in out.items()}, np.array(snd_all)

    test = [r for r in rows if r[2] == "test" and r[1] in ("birincil", "elektronik")]
    dt, snd_t = gate(test)
    gsd, snd_g = gate(gs_rows)
    n_el = sum(r[3] for r in test)
    print(f"## Birincil ölçü: FMAK test bölümü ({len(test)} parça; Electronic {n_el} = %{100 * n_el / len(test):.1f}) "
          f"ve GS ({len(gs_rows)})")
    sA_t = np.array([r[4] for r in test])
    print(f"A MIREX FMAK test {100 * sA_t.mean():.2f}; GS {100 * np.mean([r[1] for r in gs_rows]):.2f}")
    res = {}
    for c in CANDS:
        est_t = np.where(dt[c], sA_t, np.array([r[5] for r in test]))
        res[c] = {"fmak": fo.paired(est_t, sA_t),
                  "gs": fo.paired(np.where(gsd[c], [r[1] for r in gs_rows], [r[2] for r in gs_rows]),
                                  np.array([r[1] for r in gs_rows]))}
    adj = fo.holm([res[c]["fmak"]["p"] for c in CANDS])
    print("aday | FMAK test fark (%95 GA) | kaz/kay | Wilcoxon p | Holm p | GS fark (%95 GA) | A seçme: FMAK EDM-dışı / "
          "FMAK Electronic / GS | hüküm")
    verdict = {}
    for c, ap in zip(CANDS, adj):
        fm, gs = res[c]["fmak"], res[c]["gs"]
        el = np.array([r[3] for r in test])
        k1 = gs["lo"] > -1.0
        k2 = fm["diff"] > 0 and fm["lo"] > 0
        k3 = ap < 0.05
        verdict[c] = k1 and k2 and k3
        print(f"{c} | {fmt(fm)} | {fm['win']}/{fm['loss']} | {fm['p']:.3g} | {ap:.3g} | {fmt(gs)} | "
              f"{100 * dt[c][~el].mean():.1f} / {100 * dt[c][el].mean():.1f} / {100 * gsd[c].mean():.1f} | "
              f"{'KABUL' if verdict[c] else 'red'} (GS {'✓' if k1 else '✗'}, FMAK {'✓' if k2 else '✗'}, "
              f"Holm {'✓' if k3 else '✗'})")
    acc = [c for c in CANDS if verdict[c]]
    if acc:
        top = max(acc, key=lambda c: res[c]["fmak"]["diff"])
        near = [c for c in acc if res[top]["fmak"]["diff"] - res[c]["fmak"]["diff"] < 0.30]
        simp = {"Ka": 0, "Kb": 0, "Ks": 1, "Kc": 2, "Kd": 3}
        pick = min(near, key=lambda c: (simp[c], -res[c]["fmak"]["diff"]))
        print(f"Kabul: {acc}; öneri (ön kayıt §5): {pick}")
    else:
        print("Kabul yok: programın elindeki bilgiyle EDM kapısı bu veride kazanç vermiyor.")
    print()

    print("## Bilgi (karara girmez)")
    el = np.array([r[3] for r in test])
    k3 = np.where(el, sA_t, np.array([r[5] for r in test]))
    print(f"K3 (FMA Electronic kökü, kâhin etiket) FMAK test: {fmt(fo.paired(k3, sA_t))}; "
          f"her yerde F3: {fmt(fo.paired(np.array([r[5] for r in test]), sA_t))}")
    tags_t = Counter("yok" if r[6] is None else ("EDM" if r[6] else "EDM değil") for r in test)
    print(f"FMAK test etiket kararı: {dict(tags_t)}")
    for name, m in (("Electronic", el), ("EDM dışı", ~el)):
        tc = Counter("yok" if r[6] is None else ("EDM" if r[6] else "EDM değil") for r, x in zip(test, m) if x)
        print(f"  {name}: {dict(tc)}")
    print(f"Ses kuralı EDM der: FMAK test Electronic %{100 * snd_t[el].mean():.1f}, EDM dışı %{100 * snd_t[~el].mean():.1f}; "
          f"GS %{100 * snd_g.mean():.1f}")
    pos = [f for f in F.values() if f["set"] == "gsmtg" and "hata" not in f]
    print(f"GSMTG ayar örneğinde ses kuralı (ayar içi): %{100 * np.mean([rule(f, esik['r_max'], esik['c_min'], esik['k_min']) for f in pos]):.1f}")
    gs_tag = Counter("EDM" if r[3] else "EDM değil" for r in gs_rows)
    print(f"GS Beatport türü kararı: {dict(gs_tag)}")
    print()
    print("Kümelere göre (FMAK test): aday − A")
    for kume in ("birincil", "elektronik"):
        m = np.array([r[1] == kume for r in test])
        parts = []
        for c in CANDS:
            est = np.where(dt[c][m], sA_t[m], np.array([r[5] for r in test])[m])
            parts.append(f"{c} {fmt(fo.paired(est, sA_t[m]))}")
        print(f"  {kume} ({int(m.sum())}): " + "; ".join(parts))
    allr = [r for r in rows if r[1] in ("birincil", "elektronik")]
    da, _ = gate(allr)
    sA_a = np.array([r[4] for r in allr])
    print(f"FMAK tamamı (ayar dahil, {len(allr)}): " + "; ".join(
        f"{c} {fmt(fo.paired(np.where(da[c], sA_a, np.array([r[5] for r in allr])), sA_a))}" for c in ("Ka", "Kb")))
    ty = [r for r in rows if r[1] == "turu-yok"]
    if ty:
        dty, _ = gate(ty)
        sA_y = np.array([r[4] for r in ty])
        print(f"turu-yok ({len(ty)}): " + "; ".join(
            f"{c} {fmt(fo.paired(np.where(dty[c], sA_y, np.array([r[5] for r in ty])), sA_y))}" for c in CANDS))
    gsu = {}
    for c in CANDS:
        ch = []
        for r in gs_rows:
            d, _ = decisions(r[-1], esik, None)
            ch.append(d[c])
        gsu[c] = fo.paired(np.where(ch, [r[1] for r in gs_rows], [r[2] for r in gs_rows]),
                           np.array([r[1] for r in gs_rows]))
    print("GS etiketsiz senaryo (önizlemeler gerçekte etiketsiz): " + "; ".join(f"{c} {fmt(gsu[c])}" for c in CANDS))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "birlestir":
        birlestir(sys.argv[2])
    elif cmd == "ayar":
        ayar()
    else:
        olc()
