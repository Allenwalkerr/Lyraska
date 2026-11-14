"""Yapı karnesi: `yapi_olcum degerlendir`'in şarkı başına sonuçlarını resmî kodla yeniden hesaplar.

Her şarkıda SongFormer'ın resmî değerlendirmesinin hesabı (msaf 0.1.80 `eval.compute_results`, mir_eval 0.8.2;
`postprocessing/calc_acc.py` `cal_acc`; `--prechorus2what verse`) yapılır ve Rust aracının yazdığıyla
karşılaştırılır. Çıktı: denetlenen şarkı, en büyük mutlak fark, 1e-9'u aşan şarkı sayısı.

Kullanım: python -I mireval_denetim.py <SongFormer/src/SongFormer> <SongFormBench.jsonl> <tahmin.jsonl> <şarkı-sonuçları.jsonl>
"""

import json
import sys

import numpy as np
import scipy

scipy.inf = np.inf

sys.path.insert(0, sys.argv[1])
from msaf.eval import compute_results  # noqa: E402
from postprocessing.calc_acc import cal_acc  # noqa: E402

FUNCTIONAL = {"intro", "verse", "chorus", "bridge", "inst", "outro", "silence"}
KEYS = {
    "hr05": ["HitRate_0.5P", "HitRate_0.5R", "HitRate_0.5F"],
    "hr3": ["HitRate_3P", "HitRate_3R", "HitRate_3F"],
    "hr05_trim": ["HitRate_t0.5P", "HitRate_t0.5R", "HitRate_t0.5F"],
    "hr3_trim": ["HitRate_t3P", "HitRate_t3R", "HitRate_t3F"],
    "pairwise": ["PWP", "PWR", "PWF"],
    "nce": ["So", "Su", "Sf"],
}


def verse(msa):
    return [(t, "verse" if l == "pre-chorus" else l) for t, l in msa]


def inter(msa):
    times = [x[0] for x in msa]
    return np.column_stack([np.array(times[:-1]), np.array(times[1:])]), np.array([x[1] for x in msa[:-1]])


def main():
    bench = {}
    for line in open(sys.argv[2]):
        r = json.loads(line)
        bench[r["id"]] = verse([(x["start"], x["label"]) for x in r["labels"]])
    est = {}
    for line in open(sys.argv[3]):
        r = json.loads(line)
        if "msa" in r:
            est[r["parca"]] = verse([(t, l) for t, l in r["msa"]])
    worst, over, count = 0.0, 0, 0
    for line in open(sys.argv[4]):
        row = json.loads(line)
        ref, e = bench[row["parca"]], est[row["parca"]]
        ri, rl = inter(ref)
        ei, el = inter(e)
        res = compute_results(ri, ei, rl, el, bins=11, est_file="test.txt", weight=0.58)
        diff = 0.0
        for key, names in KEYS.items():
            for got, name in zip(row[key], names):
                diff = max(diff, abs(got - float(res[name])))
        if all(l in FUNCTIONAL for _, l in e[:-1]):
            diff = max(diff, abs(row["acc"] - cal_acc(ref, e, post_digit=3)))
        elif row["acc"] is not None:
            diff = float("inf")
        worst = max(worst, diff)
        over += diff > 1e-9
        count += 1
    print(f"denetlenen şarkı {count}, en büyük fark {worst:.3g}, 1e-9'u aşan {over}")


if __name__ == "__main__":
    main()
