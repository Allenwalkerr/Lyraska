"""Rust değerlendirmesinin `mir_eval.onset` ile birebirliğini denetler (ön kayıt §3).

    python mireval_denetim.py <set kökü> [<set kökü> ...]

Her adayın tahminleri (`aday/<KOD>/tahmin/` ya da `vurus/`) ve işaretler (`ref/`) mir_eval 0.8.2 ile parça ve sınıf
başına yeniden ölçülür; `sonuc.json`'daki eşleşme sayısı (TP) tam eşit, parça F'si ≤ 1e-12 farklı olmalı. Toplanmış F de
karşılaştırılır; ±30 ms'de toplanmış F (parça başına ±30 sayımı `sonuc.json`'da yok). Bir uyuşmazlık bile varsa çıkış
kodu 1. Kökte `pencere.txt` (`baş\tson`) varsa işaret ve tahminlerin yalnızca [baş, son) içindekiler sayılır (Rust'taki
gibi; füzyon ölçümünün Slakh kesitleri).
"""

import json
import sys
from pathlib import Path

import mir_eval
import numpy as np

CLASSES = ["kick", "snare", "hihat"]


def read(path: Path, window=None):
    out = {c: [] for c in CLASSES}
    for line in path.read_text().splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1] in out:
            t = float(parts[0])
            if window is None or window[0] <= t < window[1]:
                out[parts[1]].append(t)
    return {c: np.array(sorted(v)) for c, v in out.items()}


def main(roots):
    print("mir_eval", mir_eval.__version__)
    bad = 0
    checked = 0
    checked30 = 0
    for root in map(Path, roots):
        result = json.loads((root / "sonuc.json").read_text())
        window = tuple(map(float, (root / "pencere.txt").read_text().split())) if (root / "pencere.txt").exists() else None
        for code, classes in result["adaylar"].items():
            folder = root / "aday" / code
            est_dir = folder / "tahmin" if (folder / "tahmin").is_dir() else folder / "vurus"
            for cls in CLASSES:
                rows = classes[cls]["parca"]
                hits = est_n = ref_n = 0
                hits30 = 0
                for row in rows:
                    ref = read(root / "ref" / f"{row['parca']}.txt", window)[cls]
                    est = read(est_dir / f"{row['parca']}.txt", window)[cls]
                    f, _, _ = mir_eval.onset.f_measure(ref, est, window=0.05)
                    tp = len(mir_eval.util.match_events(ref, est, 0.05)) if len(ref) and len(est) else 0
                    checked += 1
                    if tp != row["TP"] or abs(f - row["F"]) > 1e-12 or len(est) != row["tahmin"] or len(ref) != row["isaret"]:
                        bad += 1
                        print("UYUŞMUYOR", root.name, code, cls, row["parca"], tp, row["TP"], f, row["F"])
                    hits, est_n, ref_n = hits + tp, est_n + len(est), ref_n + len(ref)
                    hits30 += len(mir_eval.util.match_events(ref, est, 0.03)) if len(ref) and len(est) else 0
                pooled = 2 * hits / (est_n + ref_n) if est_n + ref_n else 0.0
                if abs(pooled - classes[cls]["F50"]) > 1e-12:
                    bad += 1
                    print("TOPLAM UYUŞMUYOR", root.name, code, cls, pooled, classes[cls]["F50"])
                pooled30 = 2 * hits30 / (est_n + ref_n) if est_n + ref_n else 0.0
                checked30 += 1
                if abs(pooled30 - classes[cls]["F30"]) > 1e-12:
                    bad += 1
                    print("±30 TOPLAM UYUŞMUYOR", root.name, code, cls, pooled30, classes[cls]["F30"])
    print(f"±50 ms: {checked} parça × sınıf × aday; ±30 ms: {checked30} toplanmış F (aday × sınıf); {bad} uyuşmazlık")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
