"""`analysis::key_bgate` birim testlerinin Essentia başvurusu: elle kurulmuş spektrumda `SpectralPeaks` ve
`SpectralWhitening` (KeyExtractor'daki ayarlarla). Çıktı `key_bgate.rs`'teki `PEAK_CASES` ve `WHITENING_*`
sabitlerine yazıldı. Spektrum Rust testinde aynı kuralla kurulur (değerler float32'de tam gösterilir).

Kullanım: python -I ref_birim.py (Essentia 2.1b6.dev1389)
"""
import json

import essentia
import essentia.standard as es
import numpy as np

essentia.log.infoActive = False
SR = 44100
N = 2049


def peak_spectrum(bins, values):
    """Her tepe asimetrik üçlü: (b−1, b, b+1) = (0,25·v, v, 0,5·v); inceltme tepeyi sola kaydırır."""
    s = np.zeros(N, dtype=np.float32)
    for b, v in zip(bins, values):
        v = np.float32(v)
        s[b - 1] = max(s[b - 1], np.float32(0.25) * v)
        s[b] = v
        s[b + 1] = max(s[b + 1], np.float32(0.5) * v)
    return s


# A: 58 tepe (60'ın altında): 3. kutu (32 Hz; 25–40 Hz arası), 280–324. kutular (3015–3488 Hz; 3000–3500 arası),
# 0,0003 ve 0,0005 genlikli tepeler (eşik 0,0001 ile 0,001 arası).
A_BINS = [3] + list(range(10, 270, 5)) + [280, 290, 300, 310, 324]
A_VALUES = [0.5 / (1 + i) for i in range(len(A_BINS))]
A_VALUES[5] = 0.0003
A_VALUES[20] = 0.0005
A_VALUES[-1] = 0.0004
# B: 62 tepe; sıralamada 60. ve 61. aynı genlikte (eşitlikte küçük frekans kalır).
B_BINS = list(range(10, 320, 5))
B_VALUES = [0.9 - 0.01 * i for i in range(len(B_BINS))]
B_VALUES[58] = 0.26
B_VALUES[59] = B_VALUES[61] = 0.25  # sıralamada 60. ve 61. tepe: aynı genlik, farklı frekans
B_VALUES[60] = 0.24

peaks = es.SpectralPeaks(orderBy="magnitude", magnitudeThreshold=0.0001, minFrequency=25, maxFrequency=3500,
                         maxPeaks=60, sampleRate=SR)
res = {}
for name, bins, values in [("A", A_BINS, A_VALUES), ("B", B_BINS, B_VALUES)]:
    f, m = peaks(peak_spectrum(bins, values))
    res[name] = {"bins": bins, "values": [float(np.float32(v)) for v in values],
                 "freq": [float(x) for x in f], "mag": [float(x) for x in m]}

# Beyazlatma: düz spektrum 0,01 (zarf −40 dB); tepeler zarfa göre +6, −6, −35, −45 dB, biri 3450 Hz'te (> 3400).
flat = np.full(N, 0.01, dtype=np.float32)
w_freq = np.array([100.0, 1000.0, 2000.0, 2500.0, 3000.0, 3450.0, 3480.0], dtype=np.float32)
w_rel = [6.0, -6.0, -35.0, -45.0, -35.0, -35.0, -6.0]
w_mag = np.array([10 ** ((-40 + r) / 20) for r in w_rel], dtype=np.float32)
white = es.SpectralWhitening(maxFrequency=3500, sampleRate=SR)(flat, w_freq, w_mag)
res["whitening"] = {"freq": [float(x) for x in w_freq], "mag": [float(x) for x in w_mag],
                    "white": [float(x) for x in white]}
print(json.dumps(res, indent=1))
