"""P6 keşif (ön kayıt dışı, karara girmez): D1'in kanal kanal hali.

Ön kayıttaki D1 orta kanalda ((L+R)/2) ölçülür; Rubber Band'in varsayılanı (`OptionChannelsApart`) kendi belgesine
göre kanalları tek tek en iyi korur ama ortayı (mono uyumluluğunu) bozar. Bu betik D1'i sol ve sağ kanalda ayrı ayrı
ölçer (aynı spektrum, aynı eşleme), birincil oranlarda, 11 parçada.
Kullanım: python3 -I kanal.py <calisma_klasoru>   → <calisma>/sonuc/kanal.json
"""

import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from olc import BIRINCIL, MUZIK, ger, oku, spektral  # noqa: E402

ADAY = ("rb-r3", "rb-r3-birlikte", "rb-r2", "rb-r2-birlikte", "ss", "ss-ucuz", "bungee")


def is_(arg):
    calisma, a, g, T = arg
    x = oku(calisma / "girdi" / f"{g}.f32")
    y, _ = ger(calisma / "bin", a, calisma / "girdi" / f"{g}.f32", T)
    out = [spektral(x[:, [c, c]], y[:, [c, c]], T, 0.0)["lmd_db"] for c in (0, 1)]
    return a, g, T, float(np.mean(out))


def main():
    calisma = Path(sys.argv[1])
    isler = [(calisma, a, g, T) for a in ADAY for g in MUZIK for T in BIRINCIL]
    sonuc = {}
    with ProcessPoolExecutor(4) as ex:
        for a, g, T, v in ex.map(is_, isler):
            sonuc.setdefault(a, []).append(v)
    ozet = {a: float(np.mean(v)) for a, v in sonuc.items()}
    print(ozet)
    (calisma / "sonuc" / "kanal.json").write_text(json.dumps(ozet, indent=1))


if __name__ == "__main__":
    main()
