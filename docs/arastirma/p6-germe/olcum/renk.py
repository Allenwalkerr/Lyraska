"""P6 ölçümü D2'nin (renklenme) düzeltilmiş bantlarla yeniden hesabı (SONUC.md sapma 7).

İlk koşuda (ham.jsonl, kesif.jsonl) 49,6 Hz bandı kod hatasıyla düşmüştü. Bu betik aynı aday × parça × birincil oran
koşularını yeniden çalıştırır ve yalnızca D2'yi (renk_db: 50 Hz – 11,3 kHz; renk_genis_db: + 12,7 kHz bandı, bilgi)
yazar. ozet.py bu dosya varsa D2'yi buradan okur.
Kullanım: python3 -I renk.py <calisma_klasoru>   → <calisma>/sonuc/renk.jsonl
"""

import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from olc import ADAYLAR, BIRINCIL, KONTROLLER, MUZIK, ger, kontrol, ltas, oku  # noqa: E402

import numpy as np  # noqa: E402


def is_(arg):
    calisma, a, g, T = arg
    x = oku(calisma / "girdi" / f"{g}.f32")
    y = kontrol(a, x, T) if a in KONTROLLER else ger(calisma / "bin", a, calisma / "girdi" / f"{g}.f32", T)[0]
    lx, ly = ltas(x.mean(axis=1)), ltas(y.mean(axis=1))
    d = np.abs(ly - lx)
    return {"aday": a, "girdi": g, "T": T, "renk_db": float(d[:-1].max()), "renk_genis_db": float(d.max())}


def main():
    calisma = Path(sys.argv[1])
    isler = [(calisma, a, g, T) for a in list(ADAYLAR) + list(KONTROLLER) for g in MUZIK for T in BIRINCIL]
    with ProcessPoolExecutor(4) as ex, open(calisma / "sonuc" / "renk.jsonl", "w") as f:
        for s in ex.map(is_, isler, chunksize=4):
            f.write(json.dumps(s) + "\n")


if __name__ == "__main__":
    main()
