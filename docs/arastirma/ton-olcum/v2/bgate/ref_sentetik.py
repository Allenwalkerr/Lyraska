"""`analysis::key_bgate` testlerinin Essentia başvurusu: formülden üretilen sentetik akorlar (ses dosyası yok).

Essentia 2.1b6.dev1389 ile çalıştırılır (`python -I ref_sentetik.py`); çıktı `key_bgate.rs`'in `REFERENCES`
sabitine yazıldı: `KeyExtractor()` tonu ve güveni, standart zincirle çerçeve sayısı ve en büyüğe bölünmüş ortalama
HPCP. Sinyal Essentia'ya float32 verilir; Rust aynı formülü f64'te hesaplar.
"""
import json
import math
import numpy as np
import essentia
import essentia.standard as es
essentia.log.infoActive = False
essentia.log.warningActive = False
SR = 44100

def note_hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12)

def chord_signal(chords, seconds_each):
    """chords: list of midi lists; each note with 4 harmonics (1/h amplitude)."""
    out = []
    n_each = int(seconds_each * SR)
    for ci, notes in enumerate(chords):
        n = np.arange(n_each, dtype=np.float64) + ci * n_each
        x = np.zeros(n_each)
        for k, m in enumerate(notes):
            f = note_hz(m)
            for h in range(1, 5):
                x += 0.2 / h * np.sin(2 * math.pi * f * h * n / SR + 0.3 * k + 0.7 * h)
        out.append(x)
    return np.concatenate(out)

def lcg_noise(n, seed, level):
    """Tohumlu gürültü (Rust testindeki aynı LCG): x ← x·6364136223846793005 + 1442695040888963407 (mod 2^64),
    değer (x >> 11) / 2^53 · 2 − 1."""
    x = seed
    out = np.empty(n)
    mask = (1 << 64) - 1
    for i in range(n):
        x = (x * 6364136223846793005 + 1442695040888963407) & mask
        out[i] = ((x >> 11) / 2.0 ** 53 * 2.0 - 1.0) * level
    return out


# Zor karışım: tepe sayısı 60'ı aşar, 25–40 Hz ve 3–3,5 kHz'te bileşen, zarfın ~30–40 dB altında zayıf kısmi
# sesler (her kısmi sesin %3 kaymış, 0,02 katı genlikli eşi), gürültü (tepe eşiği 0,0001 civarında tepeler).
HARD_NOTES = [[21, 26, 33, 45, 52, 57, 64, 69, 76, 81, 88, 93, 100, 104],
              [23, 30, 38, 50, 54, 62, 66, 74, 78, 86, 90, 98, 102, 103]]


def hard_signal(seconds_each):
    n_each = int(seconds_each * SR)
    out = []
    for ci, notes in enumerate(HARD_NOTES):
        n = np.arange(n_each, dtype=np.float64) + ci * n_each
        x = np.zeros(n_each)
        for k, m in enumerate(notes):
            f = note_hz(m)
            for h in range(1, 9):
                if f * h > 3490:
                    break
                a = 0.05 / h
                x += a * np.sin(2 * math.pi * f * h * n / SR + 0.37 * k + 0.11 * h)
                x += 0.02 * a * np.sin(2 * math.pi * f * h * 1.03 * n / SR + 0.5 * h)
        out.append(x)
    x = np.concatenate(out)
    return x + lcg_noise(len(x), 20261113, 0.01)


CASES = {
    "do_majör": ([[60, 64, 67, 72]], 3.0),
    "la_minör_dizi": ([[57, 60, 64], [62, 65, 69], [64, 68, 71], [57, 60, 64]], 1.25),
    "fa_diyez_majör_kisa": ([[66, 70, 73]], 0.07),
}
res = {}
for name, (chords, sec) in list(CASES.items()) + [("zor_karisim", (None, 2.0))]:
    x = chord_signal(chords, sec) if chords else hard_signal(sec)
    a = x.astype(np.float32)
    k, scale, strength = es.KeyExtractor()(a)
    # standart zincirle çerçeve başına HPCP ve ortalaması
    w = es.Windowing(type="hann", size=4096)
    sp = es.Spectrum(size=4096)
    pk = es.SpectralPeaks(orderBy="magnitude", magnitudeThreshold=0.0001, minFrequency=25, maxFrequency=3500, maxPeaks=60, sampleRate=SR)
    wh = es.SpectralWhitening(maxFrequency=3500, sampleRate=SR)
    hp = es.HPCP(bandPreset=False, harmonics=4, maxFrequency=3500, minFrequency=25, nonLinear=False, normalized="none", referenceFrequency=440, sampleRate=SR, size=12, weightType="cosine", windowSize=1.0, maxShifted=False)
    frames = []
    for fr in es.FrameGenerator(a, frameSize=4096, hopSize=4096, startFromZero=False):
        s = sp(w(fr))
        f, m = pk(s)
        mw = wh(s, f, m)
        frames.append(hp(f, mw))
        peaks_max = max(globals().get("peaks_max", 0), len(f))
        globals()["peaks_max"] = peaks_max
    mean = np.mean(frames, axis=0)
    mean = mean / mean.max()
    res[name] = {"key": k, "scale": scale, "strength": float(strength), "frames": len(frames), "pcp_norm": [float(v) for v in mean], "n": len(a), "en_cok_tepe": globals().pop("peaks_max", 0)}
print(json.dumps(res, ensure_ascii=False, indent=1))
