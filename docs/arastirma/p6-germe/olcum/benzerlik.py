"""P6 ölçümü G1 (bilgi): iki germe çıktısı Lyraska'nın ABX'inde hizalanabilir mi?

abx.rs `find_offset`'in aynısı: A'nın ilk 10 sn'si (mono), B'de ±0,5 sn kayma içinde en iyi örtüşen yer ve oradaki
normalleştirilmiş ilinti; ABX bu değer 0,5'in (`MIN_SIMILARITY`) altındaysa "aynı kayıt değil" der.
Kullanım: python3 -I benzerlik.py <calisma_klasoru>   → <calisma>/sonuc/benzerlik.json
"""

import itertools
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from olc import MUZIK, SR, ger, kontrol, oku  # noqa: E402

ADAY = ("rb-r3", "rb-r2", "ss", "ss-ucuz", "bungee", "ts")


def benzerlik(a, b):
    lag = int(0.5 * SR)
    a = a[lag : lag + 10 * SR]
    b = b[: len(a) + 2 * lag]
    n = 1 << int(np.ceil(np.log2(len(a) + len(b))))
    r = np.fft.irfft(np.conj(np.fft.rfft(a, n)) * np.fft.rfft(b, n), n)[: len(b) - len(a) + 1]
    k = int(np.argmax(r))
    w = b[k : k + len(a)]
    return float(np.dot(a, w) / np.sqrt(np.dot(a, a) * np.dot(w, w)))


def main():
    calisma = Path(sys.argv[1])
    sonuc = {}
    for T in (0.96, 1.04):
        cikti = {}
        top = {}
        for g in MUZIK:
            x = oku(calisma / "girdi" / f"{g}.f32")
            cikti = {a: ger(calisma / "bin", a, calisma / "girdi" / f"{g}.f32", T)[0].mean(axis=1) for a in ADAY}
            cikti["vs"] = kontrol("vs", x, T).mean(axis=1)
            for p, q in itertools.combinations(list(cikti), 2):
                top.setdefault(f"{p}~{q}", []).append(benzerlik(cikti[p], cikti[q]))
        sonuc[str(T)] = {
            k: {
                "ort": float(np.mean(v)),
                "min": float(np.min(v)),
                "max": float(np.max(v)),
                "esik_ustu": int(np.sum(np.array(v) >= 0.5)),  # ABX'in kabul ettiği parça sayısı (11'de)
                "parca": [round(float(z), 4) for z in v],
            }
            for k, v in top.items()
        }
        print(T, {k: round(v["min"], 2) for k, v in sonuc[str(T)].items()}, flush=True)
    (calisma / "sonuc" / "benzerlik.json").write_text(json.dumps(sonuc, indent=1))


if __name__ == "__main__":
    main()
