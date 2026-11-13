"""Yapı karnesi: `yapi_olcum.rs` testinin beklenen değerlerini resmî kodla üretir.

Her durum için SongFormer'ın resmî değerlendirmesinin (`evaluation/eval_infer_results.py`,
`--prechorus2what verse`) yaptığı hesap: msaf 0.1.80 `eval.compute_results` (mir_eval 0.8.2) ve
SongFormer `postprocessing/calc_acc.py` `cal_acc`. Çıktı Rust sabitidir; `yapi_olcum.rs`'in test
modülüne aynen yapıştırılır.

Kullanım: python -I mireval_vektor.py <SongFormer/src/SongFormer klasörü>
(gereken: mir_eval==0.8.2, msaf==0.1.80; SongFormer'ın Hugging Face Space'indeki kod)
"""

import random
import sys

import numpy as np
import scipy

scipy.inf = np.inf  # SongFormer'ın infer.py'si de msaf için aynı yamayı yapar.

sys.path.insert(0, sys.argv[1])
from msaf.eval import compute_results  # noqa: E402
from postprocessing.calc_acc import cal_acc  # noqa: E402

FUNCTIONAL = ["intro", "verse", "chorus", "bridge", "inst", "outro", "silence", "pre-chorus"]


def to_inters_labels(msa):
    times = [x[0] for x in msa]
    return np.column_stack([np.array(times[:-1]), np.array(times[1:])]), [x[1] for x in msa[:-1]]


def scores(ref, est):
    ref = [(t, "verse" if l == "pre-chorus" else l) for t, l in ref]
    est = [(t, "verse" if l == "pre-chorus" else l) for t, l in est]
    ri, rl = to_inters_labels(ref)
    ei, el = to_inters_labels(est)
    r = compute_results(ri, ei, np.array(rl), np.array(el), bins=11, est_file="test.txt", weight=0.58)
    keys = ["HitRate_0.5P", "HitRate_0.5R", "HitRate_0.5F", "HitRate_3P", "HitRate_3R", "HitRate_3F",
            "HitRate_t0.5P", "HitRate_t0.5R", "HitRate_t0.5F", "HitRate_t3P", "HitRate_t3R", "HitRate_t3F",
            "PWP", "PWR", "PWF", "So", "Su", "Sf"]
    out = [float(r[k]) for k in keys]
    functional = all(l in FUNCTIONAL or l == "verse" for _, l in est[:-1])
    out.append(cal_acc(ref, est, post_digit=3) if functional else float("nan"))
    return out


FIXED = [
    # Kayma, kesin pencere sınırı (0,5 ve 3,0 sn tam), ön nakarat, ardışık aynı etiket.
    ([(0.0, "intro"), (6.30195, "intro"), (17.990265, "verse"), (43.704558, "chorus"), (67.860409, "verse"),
      (93.574702, "pre-chorus"), (105.263017, "chorus"), (117.730553, "bridge"), (143.444846, "chorus"),
      (168.379918, "outro"), (218.920906, "silence"), (220.628906, "end")],
     [(0.0, "intro"), (6.80195, "verse"), (21.0, "verse"), (43.2, "chorus"), (70.860409, "verse"),
      (93.6, "chorus"), (117.73, "bridge"), (150.0, "chorus"), (168.3, "outro"), (220.7289, "end")]),
    # Kümeleme etiketi (işlevsiz): ACC yok; tahminin sonu başvurudan kısa (sona __T_MAX eklenir).
    ([(0.0, "silence"), (1.28, "intro"), (13.28, "verse"), (33.28, "pre-chorus"), (44.536008, "chorus"),
      (64.3298, "verse"), (90.0, "chorus"), (149.5, "end")],
     [(0.0, "L0"), (12.9, "L1"), (44.4, "L2"), (64.0, "L1"), (91.2, "L2"), (148.0, "end")]),
    # Tahmin başvurudan uzun (kırpılır), tek bölüm.
    ([(0.0, "intro"), (10.0, "verse"), (30.0, "chorus"), (60.0, "end")],
     [(0.0, "L0"), (61.3, "end")]),
    # Eşleştirmede açgözlünün yanıldığı düzen.
    ([(0.0, "intro"), (9.7, "verse"), (10.8, "chorus"), (25.0, "verse"), (40.0, "end")],
     [(0.0, "intro"), (10.0, "chorus"), (10.4, "verse"), (24.6, "verse"), (40.05, "end")]),
    # Sıfır uzunluklu bölüm: mir_eval reddeder (resmî betik şarkıyı atlar).
    ([(0.0, "intro"), (9.7, "verse"), (10.8, "chorus"), (25.0, "verse"), (40.0, "end")],
     [(0.0, "intro"), (10.0, "chorus"), (10.4, "chorus"), (10.4, "verse"), (24.6, "verse"), (40.05, "end")]),
    # Tahmin başvurunun sonundan önce kesin biter, kırpınca son aralık sıfır uzunluklu kalmaz.
    ([(0.0, "intro"), (30.0, "chorus"), (60.0, "end")],
     [(0.0, "L0"), (30.2, "L1"), (59.9999, "end")]),
]


def random_case(rng):
    duration = rng.uniform(60.0, 300.0)
    n = rng.randint(2, 14)
    ref_times = sorted(rng.uniform(1.0, duration - 1.0) for _ in range(n))
    ref = [(0.0, rng.choice(FUNCTIONAL))] + [(round(t, 6), rng.choice(FUNCTIONAL)) for t in ref_times]
    ref.append((round(duration, 6), "end"))
    m = rng.randint(1, 16)
    est_times = sorted(min(duration, max(0.01, t + rng.gauss(0.0, 2.0))) for t in ref_times[: m])
    est_times += sorted(rng.uniform(1.0, duration) for _ in range(rng.randint(0, 3)))
    est_times = sorted(set(round(t, 4) for t in est_times))
    labels = FUNCTIONAL if rng.random() < 0.5 else ["L0", "L1", "L2", "L3"]
    est = [(0.0, rng.choice(labels))] + [(t, rng.choice(labels)) for t in est_times]
    est.append((round(duration + rng.uniform(-0.4, 0.4), 4), "end"))
    return ref, est


def rust(x):
    if x != x:
        return "f64::NAN"
    return repr(float(x)) if "." in repr(float(x)) or "e" in repr(float(x)) else repr(float(x)) + ".0"


def pairs(msa):
    return "&[" + ", ".join(f"({rust(t)}, {l!r})".replace("'", '"') for t, l in msa) + "]"


def main():
    rng = random.Random(20261113)
    cases = FIXED + [random_case(rng) for _ in range(40)]
    print("    const CASES: &[Case] = &[")
    for ref, est in cases:
        try:
            values, fails = scores(ref, est), "false"
        except ValueError:
            values, fails = [float("nan")] * 19, "true"
        want = ", ".join(rust(x) for x in values)
        print(f"        Case {{ reference: {pairs(ref)}, estimate: {pairs(est)}, fails: {fails}, want: [{want}] }},")
    print("    ];")


if __name__ == "__main__":
    main()
