"""Davul paketi ön kaydı §4'ün ölçüleri: resmî ADTOF (R) ile Lyraska'nın yolları (P1, P1t, P2, P3) arasında özellik ve
etkinlik farkı, ±1 kare vuruş eşleşmesi ve ±50 ms F farkı (mir_eval'in eşleştirmesi, parçalar toplanarak).

    python -I paket_karsilastir.py <set kökü> <sinyal klasörü> <P1 klasörü> [P2 klasörü] [P3 klasörü] > <sonuç.json>

<set kökü>: `ref/<parça>.txt` (insan işaretleri) ve `aday/R/{vurus,etkinlik}` (`adtof_resmi.py`). <sinyal klasörü>:
`paket_sinyal.py`'nin çıktısı (`<parça>.madmom.npy`). <P1 klasörü>: `davul_paket port` (`<parça>.ozellik.f32`,
`.etkinlik.f32`, `.etkinlik-tam.f32`, `.vurus.txt`, `.vurus-tam.txt`). P2 / P3: `davul_paket urun` (`<parça>.vurus.txt`).
"""
import json
import sys
from pathlib import Path

import mir_eval
import numpy as np

CLASSES = ("kick", "snare", "hihat")
R_INDEX = {"kick": 0, "snare": 1, "hihat": 3}
FRAME_WINDOW = 0.0105  # ±1 kare (10 ms) ve kayan nokta payı
F_WINDOW = 0.05


def read_hits(path: Path):
    out = {c: [] for c in CLASSES}
    if path.exists():
        for line in path.read_text().splitlines():
            if line.strip():
                t, c = line.split("\t")
                if c in out:
                    out[c].append(float(t))
    return {c: np.array(sorted(v)) for c, v in out.items()}


def matches(a, b, window):
    return len(mir_eval.util.match_events(a, b, window)) if len(a) and len(b) else 0


def compare(set_root: Path, tracks, est_dir: Path, suffix=".vurus.txt"):
    """Yolun R'yle ±1 kare eşleşmesi ve ikisinin insan işaretlerine göre F'si (sınıf başına, toplanmış)."""
    agree = {c: [0, 0] for c in CLASSES}  # eşleşen, max(|R|, |P|)
    f = {c: {"R": [0, 0, 0], "P": [0, 0, 0]} for c in CLASSES}  # TP, |işaret|, |tahmin|
    misses = []
    for t in tracks:
        ref = read_hits(set_root / "ref" / f"{t}.txt")
        r = read_hits(set_root / "aday" / "R" / "vurus" / f"{t}.txt")
        p = read_hits(est_dir / f"{t}{suffix}")
        for c in CLASSES:
            m = mir_eval.util.match_events(r[c], p[c], FRAME_WINDOW) if len(r[c]) and len(p[c]) else []
            agree[c][0] += len(m)
            agree[c][1] += max(len(r[c]), len(p[c]))
            mr = {i for i, _ in m}
            mp = {j for _, j in m}
            misses += [(t, c, "yalnız R", float(x)) for i, x in enumerate(r[c]) if i not in mr]
            misses += [(t, c, "yalnız P", float(x)) for j, x in enumerate(p[c]) if j not in mp]
            for key, est in (("R", r[c]), ("P", p[c])):
                f[c][key][0] += matches(ref[c], est, F_WINDOW)
                f[c][key][1] += len(ref[c])
                f[c][key][2] += len(est)

    def fscore(tp, n_ref, n_est):
        return 2 * tp / (n_ref + n_est) if n_ref + n_est else 1.0

    return {
        c: {
            "eslesme": agree[c][0] / agree[c][1] if agree[c][1] else 1.0,
            "eslesen": agree[c][0],
            "toplam": agree[c][1],
            "F_R": fscore(*f[c]["R"]),
            "F_P": fscore(*f[c]["P"]),
            "F_farki": abs(fscore(*f[c]["P"]) - fscore(*f[c]["R"])),
        }
        for c in CLASSES
    } | {"uyusmayanlar": misses}


def main(set_root: Path, signals: Path, p1: Path, p2=None, p3=None):
    tracks = sorted(p.stem for p in (set_root / "ref").glob("*.txt"))
    out = {"parca": len(tracks), "ozellik": {}, "etkinlik": {}, "pencere": {}}
    for t in tracks:
        madmom = np.load(signals / f"{t}.madmom.npy")
        rust = np.fromfile(p1 / f"{t}.ozellik.f32", dtype="<f4").reshape(-1, 84)
        same_len = len(madmom) == len(rust)
        out["ozellik"][t] = {"kare_ayni": same_len,
                             "en_buyuk": float(np.abs(madmom - rust).max()) if same_len else None}
        r_act = np.load(set_root / "aday" / "R" / "etkinlik" / f"{t}.npy")
        act = np.fromfile(p1 / f"{t}.etkinlik.f32", dtype="<f4").reshape(-1, 5)
        whole = np.fromfile(p1 / f"{t}.etkinlik-tam.f32", dtype="<f4").reshape(-1, 5)
        out["etkinlik"][t] = float(np.abs(r_act - act).max()) if r_act.shape == act.shape else None
        out["pencere"][t] = float(np.abs(whole - act).max()) if whole.shape == act.shape else None
    feats = [v["en_buyuk"] for v in out["ozellik"].values()]
    out["ozet"] = {
        "ozellik_kare_hep_ayni": all(v["kare_ayni"] for v in out["ozellik"].values()),
        "ozellik_en_buyuk": max(x for x in feats if x is not None) if any(x is not None for x in feats) else None,
        "etkinlik_en_buyuk": max(x for x in out["etkinlik"].values() if x is not None),
        "pencere_en_buyuk": max(x for x in out["pencere"].values() if x is not None),
    }
    out["P1"] = compare(set_root, tracks, p1)
    out["P1t"] = compare(set_root, tracks, p1, ".vurus-tam.txt")
    if p2:
        out["P2"] = compare(set_root, tracks, p2)
    if p3:
        out["P3"] = compare(set_root, tracks, p3)
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    if len(sys.argv) not in (4, 5, 6):
        raise SystemExit(__doc__)
    main(*[Path(a) for a in sys.argv[1:]])
