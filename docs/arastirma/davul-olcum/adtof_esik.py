"""ADTOF'un katlarla ayarlanmış eşiği (ön kayıt §4.1, yalnızca bilgi; kabul kuralı yayımlanan eşikle).

    python adtof_esik.py <set kökü> <kaynak aday kodu> <yeni aday kodu>
    python adtof_esik.py <set kökü> <kaynak aday kodu> <yeni aday kodu> --sabit kick=0.22,snare=0.24,hihat=0.32

`--sabit`: katla ayar yok, verilen eşikler (bilgi: ön kayıttaki yanlış okunmuş hi-hat eşiği 0,32 ile ölçmek için).
Seçilen ya da verilen eşikler `aday/<yeni>/esikler.json`'a yazılır.

`aday/<kaynak>/etkinlik/<parça>.npy` (ADTOF'un 100 kare/sn çıktısı, etiket sırası 35, 38, 47, 42, 49) üzerinde,
ADTOF'un kendi tepe seçicisi (madmom `NotePeakPickingProcessor`, `peakPicking.py`'deki ayarlar) ve kendi ızgarası
(0,10 … 0,88, adım 0,02) ile, sınıf başına: A katında ayarla B'yi ölç, B'de ayarla A'yı ölç (ölçüt ±50 ms toplanmış F).
"""

import json
import sys
from pathlib import Path

import madmom
import mir_eval
import numpy as np

COLUMNS = {"kick": 0, "snare": 1, "hihat": 3}
GRID = np.arange(0.1, 0.9, 0.02)


def read_ref(path: Path):
    out = {c: [] for c in COLUMNS}
    for line in path.read_text().splitlines():
        t, c = line.split()[:2]
        if c in out:
            out[c].append(float(t))
    return {c: np.array(sorted(v)) for c, v in out.items()}


def pick(act, threshold):
    p = madmom.features.notes.NotePeakPickingProcessor(
        threshold=threshold, smooth=0, pre_avg=0.1, post_avg=0.01, pre_max=0.02, post_max=0.01, combine=0.02, fps=100
    )
    return np.array(sorted(t for t, _ in p.process(np.reshape(act, (-1, 1)))))


def pooled(pairs):
    tp = n = 0
    for ref, est in pairs:
        if len(ref) and len(est):
            tp += len(mir_eval.util.match_events(ref, est, 0.05))
        n += len(ref) + len(est)
    return 2 * tp / n if n else 0.0


def main(root: Path, source: str, target: str, fixed=None):
    folds = dict(line.split("\t") for line in (root / "katlar.tsv").read_text().split("\n") if line)
    acts = {t: np.load(root / "aday" / source / "etkinlik" / f"{t}.npy") for t in folds}
    refs = {t: read_ref(root / "ref" / f"{t}.txt") for t in folds}
    out = {t: [] for t in folds}
    chosen = {}
    for cls, col in COLUMNS.items():
        if fixed is not None:
            chosen[cls] = {"sabit": fixed[cls]}
            for t in folds:
                out[t] += [(x, cls) for x in pick(acts[t][:, col], fixed[cls])]
            continue
        for fold in ("A", "B"):
            tuning = [t for t in folds if folds[t] != fold]
            best = max(GRID, key=lambda th: (pooled([(refs[t][cls], pick(acts[t][:, col], th)) for t in tuning]), -th))
            print(cls, f"{fold} için eşik {best:.2f}")
            chosen.setdefault(cls, {})[f"{fold}_icin"] = round(float(best), 4)
            for t in folds:
                if folds[t] == fold:
                    out[t] += [(x, cls) for x in pick(acts[t][:, col], best)]
    (root / "aday" / target).mkdir(parents=True, exist_ok=True)
    (root / "aday" / target / "esikler.json").write_text(json.dumps(chosen, indent=1))
    folder = root / "aday" / target / "vurus"
    folder.mkdir(parents=True, exist_ok=True)
    for t, events in out.items():
        (folder / f"{t}.txt").write_text("".join(f"{float(x)!r}\t{c}\n" for x, c in sorted(events)))


if __name__ == "__main__":
    if len(sys.argv) == 6 and sys.argv[4] == "--sabit":
        fixed = {k: float(v) for k, v in (kv.split("=") for kv in sys.argv[5].split(","))}
        main(Path(sys.argv[1]), sys.argv[2], sys.argv[3], fixed)
    elif len(sys.argv) == 4:
        main(Path(sys.argv[1]), sys.argv[2], sys.argv[3])
    else:
        raise SystemExit(__doc__)
