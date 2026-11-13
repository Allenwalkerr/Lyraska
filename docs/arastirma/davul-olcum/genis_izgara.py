"""Ön kayıt dışı duyarlılık denetimi (yalnızca bilgi): ortak vuruş seçicinin ızgarası genişletilince sonuç değişir mi?

    python genis_izgara.py <set kökü> <aday kodu> [<aday kodu> ...]

Ön kayıtlı ızgara δ 0,05…2,00 ve τ ±20 ms; bazı adaylarda seçilen değer ızgaranın ucunda kaldı. Burada aynı seçici
(`davul_olcum.rs` `pick_onsets`'in numpy kopyası) δ 0,05…6,00 ve τ −40…+40 ms ile, aynı iki katla ayarlanır ve
mir_eval ile ölçülür. Hüküm kuralına girmez; yalnızca HPSS'in hükmünün ızgaraya bağlı olup olmadığını gösterir.
"""

import json
import sys
from pathlib import Path

import mir_eval
import numpy as np

CLASSES = ["kick", "snare", "hihat"]
DELTAS = np.round(np.arange(1, 121) * 0.05, 4)
TAUS = [0, -10, 10, -20, 20, -30, 30, -40, 40]


def pick(energy, delta):
    e = np.asarray(energy, dtype=float)
    n = len(e)
    mean = e.mean() if n else 0.0
    if not mean > 0:
        return []
    log = np.log1p(e / (0.01 * mean))
    d = np.zeros(n)
    d[1:] = np.maximum(log[1:] - log[:-1], 0.0)
    out = []
    for i in range(n):
        lo, hi = max(0, i - 3), min(n - 1, i + 3)
        if d[i] != d[lo : hi + 1].max():
            continue
        lo, hi = max(0, i - 10), min(n - 1, i + 10)
        if d[i] < d[lo : hi + 1].mean() + delta:
            continue
        if out and i - out[-1] < 3:
            continue
        out.append(i)
    return out


def read_ref(path):
    out = {c: [] for c in CLASSES}
    for line in path.read_text().splitlines():
        t, c = line.split()[:2]
        out[c].append(float(t))
    return {c: np.array(sorted(v)) for c, v in out.items()}


def counts(ref, est):
    tp = len(mir_eval.util.match_events(ref, est, 0.05)) if len(ref) and len(est) else 0
    return tp, len(ref) + len(est)


def main(root, codes):
    folds = dict(line.split("\t") for line in (root / "katlar.tsv").read_text().split("\n") if line)
    refs = {t: read_ref(root / "ref" / f"{t}.txt") for t in folds}
    result = {}
    for code in codes:
        env = {t: json.loads((root / "aday" / code / "zarf" / f"{t}.json").read_text()) for t in folds}
        for cls in CLASSES:
            picked = {t: {d: pick(env[t][cls], d) for d in DELTAS} for t in folds}
            times = {t: np.array(env[t]["zaman"]) for t in folds}

            def est(t, d, tau):
                return times[t][picked[t][d]] + tau / 1000.0 if picked[t][d] else np.array([])

            total_tp = total_n = 0
            chosen = {}
            for fold in ("A", "B"):
                tuning = [t for t in folds if folds[t] != fold]
                best, best_f = None, -1.0
                for tau in TAUS:
                    for d in DELTAS:
                        tp = n = 0
                        for t in tuning:
                            a, b = counts(refs[t][cls], est(t, d, tau))
                            tp, n = tp + a, n + b
                        f = 2 * tp / n if n else 0.0
                        if f > best_f:
                            best, best_f = (float(d), tau), f
                chosen[fold] = best
                for t in folds:
                    if folds[t] == fold:
                        a, b = counts(refs[t][cls], est(t, *best))
                        total_tp, total_n = total_tp + a, total_n + b
            f = 2 * total_tp / total_n
            result.setdefault(code, {})[cls] = {"F50": f, "ayar": chosen}
            print(code, cls, f"F ±50 = {f:.3f}", "ayar (δ, τ):", chosen, flush=True)
    (root / "genis_izgara.json").write_text(json.dumps(result, indent=1))


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2:])
