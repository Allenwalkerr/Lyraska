"""Yapı karnesi: SongFormer'ın iki çalıştırmasını (ör. özgün dikkat ↔ bellek dostu dikkat, CPU ↔ GPU) karşılaştırır.

- Çıktı düzeyi: `python esdeger_denetim.py <a.jsonl> <b.jsonl>`: her ortak şarkıda bölüm sayısı, etiketler ve
  zamanlar aynı mı; en büyük zaman farkı.
- Logit düzeyi: `python esdeger_denetim.py --logit <a klasörü> <b klasörü>`: `songformer_olc.py --logit <klasör>`'ün
  yazdığı şarkı başına `<ad>.npz` (işlev ve sınır logitleri, son işlemden önce) dosyalarında en büyük mutlak fark.
"""

import json
import os
import sys


def compare_outputs(path_a, path_b):
    a = {json.loads(l)["parca"]: json.loads(l) for l in open(path_a) if l.strip()}
    b = {json.loads(l)["parca"]: json.loads(l) for l in open(path_b) if l.strip()}
    rows = []
    for k in [k for k in a if k in b and "msa" in a[k] and "msa" in b[k]]:
        ma, mb = a[k]["msa"], b[k]["msa"]
        same = len(ma) == len(mb) and all(x[1] == y[1] for x, y in zip(ma, mb))
        gap = max(abs(x[0] - y[0]) for x, y in zip(ma, mb)) if same else float("nan")
        rows.append((k, same, len(ma) - 1, gap))
    return rows


def compare_logits(dir_a, dir_b):
    """Ortak her `<ad>.npz` için (ad, işlev logitlerinde en büyük |fark|, sınır logitlerinde en büyük |fark|).
    Biçimler farklıysa fark sonsuz sayılır."""
    import numpy as np

    names = sorted(
        f[:-4] for f in os.listdir(dir_a) if f.endswith(".npz") and os.path.exists(os.path.join(dir_b, f))
    )
    rows = []
    for name in names:
        x = np.load(os.path.join(dir_a, name + ".npz"))
        y = np.load(os.path.join(dir_b, name + ".npz"))
        diffs = []
        for key in ("function_logits", "boundary_logits"):
            p, q = x[key], y[key]
            diffs.append(float(np.max(np.abs(p - q))) if p.shape == q.shape else float("inf"))
        rows.append((name, diffs[0], diffs[1]))
    return rows


def main():
    if sys.argv[1] == "--logit":
        for name, func, bound in compare_logits(sys.argv[2], sys.argv[3]):
            print(f"{name}: işlev logiti en büyük fark {func:.3g}, sınır logiti {bound:.3g}")
        return
    for k, same, n, gap in compare_outputs(sys.argv[1], sys.argv[2]):
        print(f"{k}: {'aynı' if same else 'FARKLI'} ({n} bölüm, en büyük zaman farkı {gap:.3g} sn)")


if __name__ == "__main__":
    main()
