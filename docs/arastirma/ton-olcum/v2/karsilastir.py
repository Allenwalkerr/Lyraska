"""İki sonuç dosyasının (aynı set) eşli karşılaştırması: parça başına MIREX puanı farkı (aday − taban).

- Puanlar mir_eval 0.8.2 ile etiket ve tahminden yeniden hesaplanır (dosyadaki `puan`a güvenilmez).
- Ortak parçalar (ikisinde de hatasız) karşılaştırılır; yalnız birinde olan sayılır ve yazılır.
- Eşli bootstrap: 10 000 tekrar, sabit tohum (20261112), ortalama farkın yüzdelik %95 GA'sı.
- Wilcoxon işaretli sıralar (scipy, iki yönlü, sıfır farklar atılır: zero_method="wilcox") ve tam işaret testi.
- Kazanan / kaybeden / eşit parça sayısı.

Kullanım: python -I karsilastir.py <aday.jsonl> <taban.jsonl> [--alfa 0.0167]
"""
import argparse
import json

import mir_eval.key
import numpy as np
from scipy import stats

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
SEED = 20261112


def name(k):
    return "X" if k is None else f"{NAMES[k['tonik']]} {'minor' if k['minor'] else 'major'}"


def scores(path):
    out, failed = {}, 0
    for line in open(path, encoding="utf-8"):
        if not line.strip():
            continue
        r = json.loads(line)
        if "hata" in r:
            failed += 1
            continue
        out[r["parca"]] = mir_eval.key.weighted_score(name(r["etiket"]), name(r.get("tahmin")))
    return out, failed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("aday")
    ap.add_argument("taban")
    ap.add_argument("--alfa", type=float, default=0.05 / 3)
    a = ap.parse_args()
    ca, fa = scores(a.aday)
    cb, fb = scores(a.taban)
    common = sorted(set(ca) & set(cb))
    x = np.array([ca[p] for p in common])
    y = np.array([cb[p] for p in common])
    d = x - y
    rng = np.random.default_rng(SEED)
    idx = rng.integers(0, len(d), size=(10_000, len(d)))
    boot = d[idx].mean(axis=1)
    lo, hi = np.percentile(boot, [2.5, 97.5])
    nz = d[d != 0]
    w = stats.wilcoxon(nz, zero_method="wilcox", alternative="two-sided") if len(nz) else None
    wins, losses = int((d > 0).sum()), int((d < 0).sum())
    sign_p = stats.binomtest(wins, wins + losses, 0.5).pvalue if wins + losses else 1.0
    print(f"ortak parça {len(common)} (aday hatalı {fa}, taban hatalı {fb}; yalnız adayda {len(set(ca) - set(cb))},"
          f" yalnız tabanda {len(set(cb) - set(ca))})")
    print(f"aday {100 * x.mean():.2f}, taban {100 * y.mean():.2f}, fark {100 * d.mean():+.2f}"
          f" (%95 eşli bootstrap GA {100 * lo:+.2f} … {100 * hi:+.2f})")
    print(f"kazanan {wins}, kaybeden {losses}, eşit {len(d) - wins - losses}")
    if w is not None:
        print(f"Wilcoxon (iki yönlü) p = {w.pvalue:.3g}; işaret testi p = {sign_p:.3g}; alfa = {a.alfa:.4f}")
    better = lo > 0 and w is not None and w.pvalue < a.alfa and d.mean() > 0
    print("eşli üstünlük:", "VAR" if better else "yok")


if __name__ == "__main__":
    main()
