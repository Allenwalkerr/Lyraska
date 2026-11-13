"""Essentia bgate ile Rust aktarımını parça parça karşılaştırır (ön kayıt: ../BGATE-RUST.md).

Kullanım: python -I karsilastir_bgate.py <essentia.jsonl> <rust.jsonl> [--tablo fark.md]
Yazar: aynı ton oranı, MIREX ağırlıklı puanları ve farkı (mir_eval 0.8.2), güvenin Pearson ilintisi, en büyük ve
ortanca mutlak güven farkı, ölçütlerin tutup tutmadığı ve uyuşmayan her parça (iki ton, iki güven, Rust'ın en iyi
majör ve minör ilintisi).
"""
import argparse
import json
import statistics

import mir_eval.key

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def name(k):
    return f"{NAMES[k['tonik']]} {'minor' if k['minor'] else 'major'}"


def load(path):
    out = {}
    for line in open(path, encoding="utf-8"):
        if line.strip():
            r = json.loads(line)
            out[r["parca"]] = r
    return out


def pearson(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    sxx = sum((x - mx) ** 2 for x in xs)
    syy = sum((y - my) ** 2 for y in ys)
    return sxy / (sxx * syy) ** 0.5


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("essentia")
    ap.add_argument("rust")
    ap.add_argument("--tablo")
    a = ap.parse_args()
    ess, rust = load(a.essentia), load(a.rust)
    ids = sorted(set(ess) & set(rust))
    failed = [i for i in ids if "hata" in ess[i] or "hata" in rust[i]]
    missing = sorted(set(ess) ^ set(rust))
    ids = [i for i in ids if i not in failed]
    same, s_e, s_r, g_e, g_r, rows = 0, [], [], [], [], []
    for i in ids:
        e, r = ess[i], rust[i]
        ref = name(e["etiket"])
        pe = mir_eval.key.weighted_score(ref, name(e["tahmin"]))
        pr = mir_eval.key.weighted_score(ref, name(r["tahmin"]))
        s_e.append(pe)
        s_r.append(pr)
        g_e.append(e["guven"])
        g_r.append(r["guven"])
        if name(e["tahmin"]) == name(r["tahmin"]):
            same += 1
        else:
            b = r.get("bgate", {})
            rows.append((i, e.get("tur", ""), ref, name(e["tahmin"]), e["guven"], name(r["tahmin"]), r["guven"],
                         b.get("en_iyi_majör"), b.get("en_iyi_minör"), pe, pr))
    n = len(ids)
    rate = same / n
    me, mr = 100 * statistics.fmean(s_e), 100 * statistics.fmean(s_r)
    r = pearson(g_e, g_r)
    diffs = [abs(x - y) for x, y in zip(g_e, g_r)]
    print(f"parça: {n} (açılamayan {len(failed)}, yalnız bir dosyada {len(missing)})")
    print(f"aynı ton: {same}/{n} = %{100 * rate:.2f}  → ölçüt ≥ %99: {'TUTTU' if rate >= 0.99 else 'TUTMADI'}")
    print(f"MIREX: Essentia {me:.2f}, Rust {mr:.2f}, fark {mr - me:+.2f}  → ölçüt ≤ 0,5: "
          f"{'TUTTU' if abs(mr - me) <= 0.5 else 'TUTMADI'}")
    print(f"güven: Pearson r = {r:.5f} → ölçüt ≥ 0,99: {'TUTTU' if r >= 0.99 else 'TUTMADI'}; "
          f"en büyük |fark| {max(diffs):.2e}, ortanca {statistics.median(diffs):.2e}")
    lines = ["| Parça | Tür | Etiket | Essentia (güven) | Rust (güven) | Rust en iyi majör / minör | MIREX E → R |",
             "| --- | --- | --- | --- | --- | --- | --- |"]
    for (i, tur, ref, te, ge, tr, gr, bm, bn, pe, pr) in rows:
        lines.append(f"| {i} | {tur} | {ref} | {te} ({ge:.4f}) | {tr} ({gr:.4f}) | "
                     f"{bm:.4f} / {bn:.4f} | {pe:g} → {pr:g} |")
    print("\n".join(lines))
    if a.tablo:
        open(a.tablo, "w", encoding="utf-8").write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
