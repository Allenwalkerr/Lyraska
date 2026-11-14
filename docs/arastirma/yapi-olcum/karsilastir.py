"""Yapı karnesi: iki yöntemin eşli karşılaştırması (ön kayıt §6).

Aynı şarkılarda (ikisinin de değerlendirdiği) şarkı başına fark (aday − taban): ortalama, 10 000 tekrarlı eşli
bootstrap %95 GA (tohum 20261113), Wilcoxon işaretli sıralar (iki yönlü, sıfırlar atılır) ve işaret testi.

Kullanım: python -I karsilastir.py <taban şarkı-sonuçları.jsonl> <aday şarkı-sonuçları.jsonl> [küme]
"""

import json
import sys

import numpy as np
from scipy.stats import binomtest, wilcoxon

METRICS = {"HR.5F": ("hr05", 2), "HR3F": ("hr3", 2), "PWF": ("pairwise", 2), "Sf": ("nce", 2)}


def load(path):
    return {json.loads(l)["parca"]: json.loads(l) for l in open(path) if l.strip()}


def main():
    base, cand = load(sys.argv[1]), load(sys.argv[2])
    sets = [sys.argv[3]] if len(sys.argv) > 3 else ["BHX", "BC"]
    name_b = next(iter(base.values()))["yontem"]
    name_c = next(iter(cand.values()))["yontem"]
    print(f"### {name_c} − {name_b}\n")
    print("| Küme | Ölçü | Şarkı | Taban | Aday | Fark (eşli bootstrap %95 GA) | Wilcoxon p | İşaret p (+/−) |")
    print("| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |")
    for s in sets:
        ids = sorted(i for i in base if i in cand and base[i]["set"] == s)
        if not ids:
            continue
        for label, (key, k) in METRICS.items():
            b = np.array([base[i][key][k] for i in ids])
            c = np.array([cand[i][key][k] for i in ids])
            d = c - b
            rng = np.random.default_rng(20261113)
            idx = rng.integers(0, len(d), size=(10_000, len(d)))
            means = np.sort(d[idx].mean(axis=1))
            lo, hi = means[250], means[9750]
            nz = d[d != 0]
            p_w = wilcoxon(nz).pvalue if len(nz) > 0 else 1.0
            pos, neg = int((d > 0).sum()), int((d < 0).sum())
            p_s = binomtest(pos, pos + neg).pvalue if pos + neg > 0 else 1.0
            print(f"| {s} | {label} | {len(ids)} | {b.mean():.3f} | {c.mean():.3f} | "
                  f"{d.mean():+.3f} ({lo:+.3f} – {hi:+.3f}) | {p_w:.2g} | {p_s:.2g} ({pos}/{neg}) |")


if __name__ == "__main__":
    main()
