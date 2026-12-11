"""Ton füzyonu 2 (FMAK): sonuçları birleştirir ve ön kayıttaki hesapları yapar (../ON-KAYIT-TON-2.md).

Kullanım:
  python -I fmak_olc.py birlestir <koşu çıktı klasörü> <liste.jsonl> <sonuclar klasörü>
      işçi dosyalarını (fmak-<küme>-<yöntem>.<no>.jsonl) parça sırasıyla tek .jsonl.gz'ye toplar (gzip zamanı 0)
  python -I fmak_olc.py olc [sonuclar klasörü]      (varsayılan: bu klasörün sonuclar/'ı)

Bağımlılıklar: numpy, scipy, mir_eval 0.8.2. Aday tanımları ve istatistik `../fuzyon_olc.py`'den içe aktarılır.
"""
import gzip
import io
import json
import sys
from collections import defaultdict
from pathlib import Path

import mir_eval.key
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import fuzyon_olc as fo  # noqa: E402

METHODS = {"A": "madmom", "B": "essentia-bgate", "C": "keyfinder"}
SETS = ("birincil", "elektronik", "turu-yok")


def read_gz(p):
    with gzip.open(p, "rt", encoding="utf-8") as f:
        return [json.loads(x) for x in f if x.strip()]


def write_gz(p, rows):
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as g:
        for r in rows:
            g.write((json.dumps(r, ensure_ascii=False) + "\n").encode("utf-8"))
    Path(p).write_bytes(buf.getvalue())


def birlestir(run_dir, liste, out_dir):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    rows = [json.loads(x) for x in open(liste, encoding="utf-8") if x.strip()]
    write_gz(out / "fmak-liste.jsonl.gz", rows)
    for s in SETS:
        for kind in (*METHODS.values(), "ses"):
            parts = sorted(Path(run_dir).glob(f"fmak-{s}-{kind}.*.jsonl"))
            if not parts:
                continue
            recs = {}
            for p in parts:
                for x in open(p, encoding="utf-8"):
                    if x.strip():
                        r = json.loads(x)
                        assert r["parca"] not in recs, (s, kind, r["parca"])
                        recs[r["parca"]] = r
            write_gz(out / f"fmak-{s}-{kind}.jsonl.gz", [recs[k] for k in sorted(recs)])
            print(s, kind, len(recs))


# ---------------------------------------------------------------- yükleme


def load_fmak(res, s, liste):
    """Ön kayıt §2: bütün parçaları denenmiş en uzun `sira` öneki; düşen parçalar sayılır."""
    ses_p = res / f"fmak-{s}-ses.jsonl.gz"
    if not ses_p.exists():
        return None
    ses = {r["parca"]: r for r in read_gz(ses_p)}
    raw = {m: {r["parca"]: r for r in read_gz(res / f"fmak-{s}-{k}.jsonl.gz")} for m, k in METHODS.items()}
    order = sorted([r for r in liste.values() if r["kume"] == s], key=lambda r: r["sira"])
    prefix = []
    for r in order:
        if r["parca"] not in ses:
            break
        prefix.append(r["parca"])
    dropped = defaultdict(int)
    ids = []
    for p in prefix:
        if "hata" in ses[p]:
            dropped["ses"] += 1
            continue
        bad = [m for m in METHODS if p not in raw[m] or "hata" in raw[m][p]]
        if bad:
            dropped["+".join(bad)] += 1
            continue
        ids.append(p)
    label = np.array([fo.kidx(liste[p]["etiket"]) for p in ids])
    for m in METHODS:
        for i, p in enumerate(ids):
            assert fo.kidx(raw[m][p]["etiket"]) == label[i], f"{s}/{m}/{p}: etiket listeyle farklı"
    pred = {m: np.array([fo.kidx(raw[m][p]["tahmin"]) for p in ids]) for m in METHODS}
    conf = {m: np.array([float(raw[m][p]["guven"]) for p in ids]) for m in METHODS}
    pa = np.zeros((len(ids), 24))
    for i, p in enumerate(ids):
        for j, x in enumerate(raw["A"][p]["olasilik"]):
            pa[i, fo.MADMOM_TO_IDX[j]] = x
    puan_mism = sum(
        1
        for m in METHODS
        for p in ids
        if abs(raw[m][p]["puan"] - mir_eval.key.weighted_score(liste[p]["etiket"]["ad"], fo.kname(fo.kidx(raw[m][p]["tahmin"]))))
        > 1e-12
    )
    return {
        "ids": ids,
        "label": label,
        "label_v2": np.array([fo.kidx(liste[p]["etiket_v2"]) for p in ids]),
        "roots": [liste[p]["kokler"] for p in ids],
        "edm": np.array(["Electronic" in liste[p]["kokler"] for p in ids]),
        "pred": pred,
        "conf": conf,
        "pa": pa,
        "argmax_mismatch": int((pa.argmax(axis=1) != pred["A"]).sum()),
        "puan_mismatch": puan_mism,
        "n_order": len(order),
        "n_prefix": len(prefix),
        "dropped": dict(dropped),
        "sha_missing": sum(1 for p in prefix if "hata" not in ses[p] and len(ses[p].get("sha256", "")) != 64),
    }


def candidates(D, edm):
    f3 = fo.consensus(D, ["A", "B", "C"])
    return {
        "F1": fo.vote(D, ["A", "B", "C"], ["A"]),
        "F3": f3,
        "F4": fo.mbr_a(D),
        "K3": np.where(edm, D["pred"]["A"], f3),
    }


CANDS = ("F1", "F3", "F4", "K3")


def row(label, est, base, name):
    mc, mb = fo.metrics(label, est), fo.metrics(label, base)
    pr = fo.paired(mc["scores"], mb["scores"])
    return mc, pr


def fmt(pr):
    return f"{pr['diff']:+.2f} ({pr['lo']:+.2f} … {pr['hi']:+.2f})"


# ---------------------------------------------------------------- ölçüm


def olc(res):
    liste = {r["parca"]: r for r in read_gz(res / "fmak-liste.jsonl.gz")}
    P = load_fmak(res, "birincil", liste)
    print("# Ton füzyonu 2 (FMAK) — ön kayıt ../ON-KAYIT-TON-2.md")
    print()
    print("## Denetimler")
    for s in SETS:
        D = P if s == "birincil" else load_fmak(res, s, liste)
        if D is None:
            print(f"{s}: koşulmadı")
            continue
        print(f"{s}: küme {D['n_order']}, denenmiş önek {D['n_prefix']}, ölçülen {len(D['ids'])}, düşen {D['dropped']}; "
              f"A argmax ≠ tahmin {D['argmax_mismatch']}; dosyadaki puan ≠ mir_eval {D['puan_mismatch']}; "
              f"SHA-256 eksik {D['sha_missing']}")
    GS = fo.load_set("giantsteps")
    GZ = fo.load_set("gtzan")
    gs_c = candidates(GS, np.ones(len(GS["label"]), bool))  # GiantSteps: her parça EDM (setin tanımı)
    gz_c = candidates(GZ, np.zeros(len(GZ["label"]), bool))  # GTZAN'da EDM türü yok
    print("Denetim 4 (GS, önceki SONUC: F1 −0,75 (−2,28…+0,83), F3 −0,73 (−2,33…+0,94), F4 +0,30 (−0,60…+1,27)):")
    for c in ("F1", "F3", "F4"):
        print(f"  GS {c}: {fmt(row(GS['label'], gs_c[c], GS['pred']['A'], c)[1])}")
    print()

    n = len(P["ids"])
    if n < 1000:
        print(f"## Hüküm: YETERSİZ VERİ ({n} < 1000 parça; ön kayıt §2)")
        return
    L = P["label"]
    pc = candidates(P, P["edm"])
    print(f"## Birincil küme (FMAK, Electronic'siz; {n} parça, etiket v1)")
    print("yöntem | MIREX | tam | Camelot")
    for m in "ABC":
        mt = fo.metrics(L, P["pred"][m])
        print(f"{m} | {mt['mirex']:.2f} | {mt['tam']:.1f} | {mt['camelot']:.1f}")
    print()
    print("aday | MIREX | tam | Camelot | fark (%95 GA) | kazanan/kaybeden | Wilcoxon p | Holm p")
    rs = {c: row(L, pc[c], P["pred"]["A"], c) for c in CANDS}
    adj = fo.holm([rs[c][1]["p"] for c in CANDS])
    for c, ap in zip(CANDS, adj):
        mc, pr = rs[c]
        print(f"{c} | {mc['mirex']:.2f} | {mc['tam']:.1f} | {mc['camelot']:.1f} | {fmt(pr)} | {pr['win']}/{pr['loss']} | "
              f"{pr['p']:.3g} | {ap:.3g}")
    print()
    print("## GiantSteps (604; mevcut dosyalar) ve GTZAN (837; bilgi)")
    gsr = {c: row(GS["label"], gs_c[c], GS["pred"]["A"], c)[1] for c in CANDS}
    for c in CANDS:
        gz = row(GZ["label"], gz_c[c], GZ["pred"]["A"], c)[1]
        print(f"{c}: GS {fmt(gsr[c])}; GTZAN {fmt(gz)}")
    print()
    print("## Hüküm (ön kayıt §5)")
    for c, ap in zip(CANDS, adj):
        pr = rs[c][1]
        a_ = pr["diff"] >= 1.0
        b_ = gsr[c]["lo"] > -1.0
        kabul = a_ and b_
        day = kabul and pr["lo"] > 0 and ap < 0.05
        print(f"{c}: FMAK {pr['diff']:+.2f} ({'✓' if a_ else '✗'} ≥ +1,00); GS GA alt {gsr[c]['lo']:+.2f} "
              f"({'✓' if b_ else '✗'} > −1,00) → {'DAYANIKLI KABUL' if day else ('KABUL' if kabul else 'red')}")
    print()

    print("## Tanılar (birincil, tam doğru üzerinden)")
    ok = {m: P["pred"][m] == L for m in "ABC"}
    print("çift | ikisi doğru | yalnız ilk | yalnız ikinci | ikisi yanlış | Yule Q | κ")
    for a_, b_ in (("A", "B"), ("A", "C"), ("B", "C")):
        n11, n10, n01, n00, q, k = fo.yule_q(ok[a_], ok[b_])
        print(f"{a_}-{b_} | {n11} | {n10} | {n01} | {n00} | {q:.3f} | {k:.3f}")
    aw = ~ok["A"]
    print(f"A yanlış: {int(aw.sum())}; bunların B ya da C'si doğru: {int((aw & (ok['B'] | ok['C'])).sum())}")
    sc = [fo.W[L, P["pred"][m]] for m in "ABC"]
    print(f"kâhin ABC: {100 * np.maximum.reduce(sc).mean():.2f}")
    print()

    print("## Duyarlılık (bilgi; karara girmez): F3 − A ve F4 − A")

    def sub(name, mask, labels=None):
        lab = L if labels is None else labels
        if mask.sum() == 0:
            return
        a = fo.W[lab[mask], P["pred"]["A"][mask]]
        parts = []
        for c in ("F1", "F3", "F4"):
            pr = fo.paired(fo.W[lab[mask], pc[c][mask]], a)
            parts.append(f"{c} {fmt(pr)}")
        print(f"{name} ({int(mask.sum())}): A {100 * a.mean():.2f}; " + "; ".join(parts))

    allm = np.ones(n, bool)
    sub("etiket v2", allm, P["label_v2"])
    sub("v1 ≠ v2 parçalar çıkınca", P["label"] == P["label_v2"])
    sub("Classical kökü çıkınca", np.array(["Classical" not in r for r in P["roots"]]))
    sub("tek köklü", np.array([len(r) == 1 for r in P["roots"]]))
    for g in sorted({x for r in P["roots"] for x in r}):
        sub(f"kök {g}", np.array([g in r for r in P["roots"]]))
    print()

    E = load_fmak(res, "elektronik", liste)
    if E is not None and len(E["ids"]):
        print(f"## Elektronik küme (bilgi; {len(E['ids'])} parça; K3 burada = A)")
        ec = candidates(E, E["edm"])
        for m in "ABC":
            print(f"{m}: MIREX {fo.metrics(E['label'], E['pred'][m])['mirex']:.2f}")
        for c in ("F1", "F3", "F4"):
            print(f"{c} − A: {fmt(row(E['label'], ec[c], E['pred']['A'], c)[1])}")
        print()
    T = load_fmak(res, "turu-yok", liste)
    parts = [x for x in (P, E, T) if x is not None]
    tot = sum(len(x["ids"]) for x in parts)
    print("## Tutarlılık 5 (bilgi): A'nın FMAKv2 etiketleriyle MIREX'i, ölçülen bütün parçalar")
    s2 = np.concatenate([fo.W[x["label_v2"], x["pred"]["A"]] for x in parts])
    print(f"{tot} parça (FMAK 5 489): A {100 * s2.mean():.2f} (S-KEY Tablo II madmom FMAKv2: 73,1)")


if __name__ == "__main__":
    if sys.argv[1] == "birlestir":
        birlestir(*sys.argv[2:5])
    else:
        olc(Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "sonuclar")
