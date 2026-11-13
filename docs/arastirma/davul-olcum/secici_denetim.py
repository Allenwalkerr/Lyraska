"""`genis_izgara.py`'deki numpy seçicinin `davul_olcum.rs`'in `pick_onsets`'iyle birebir aynı olduğunu denetler.

    python secici_denetim.py <set kökü> <aday kodu> [<aday kodu> ...]

Rust'ın yazdığı `aday/<KOD>/tahmin/<parça>.txt` ile, aynı zarf ve aynı kat ayarıyla (`sonuc.json` "ayar") numpy
seçicinin vuruşları karşılaştırılır: sayı aynı, zamanlar ≤ 1e-9 sn.
"""

import json
import sys
from pathlib import Path

import numpy as np

from genis_izgara import pick


def main(root: Path, codes):
    folds = dict(line.split("\t") for line in (root / "katlar.tsv").read_text().split("\n") if line)
    settings = json.loads((root / "sonuc.json").read_text())["ayar"]
    checked = bad = 0
    for code in codes:
        for track, fold in folds.items():
            env = json.loads((root / "aday" / code / "zarf" / f"{track}.json").read_text())
            rust = {c: [] for c in ("kick", "snare", "hihat")}
            for line in (root / "aday" / code / "tahmin" / f"{track}.txt").read_text().splitlines():
                t, c = line.split()
                rust[c].append(float(t))
            for cls, times in rust.items():
                s = settings[code][cls][f"{fold}_icin"]
                mine = [env["zaman"][i] + s["tau_ms"] / 1000 for i in pick(env[cls], s["delta"])]
                checked += 1
                if len(mine) != len(times) or (mine and np.max(np.abs(np.array(mine) - np.sort(times))) > 1e-9):
                    bad += 1
                    print("FARK", code, track, cls)
    print(f"{checked} parça × sınıf × aday karşılaştırıldı, {bad} fark")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).parent))
    sys.exit(main(Path(sys.argv[1]), sys.argv[2:]))
