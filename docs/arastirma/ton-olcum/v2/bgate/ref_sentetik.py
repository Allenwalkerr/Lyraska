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

CASES = {
    "do_majör": ([[60, 64, 67, 72]], 3.0),
    "la_minör_dizi": ([[57, 60, 64], [62, 65, 69], [64, 68, 71], [57, 60, 64]], 1.25),
    "fa_diyez_majör_kisa": ([[66, 70, 73]], 0.07),
}
res = {}
for name, (chords, sec) in CASES.items():
    x = chord_signal(chords, sec)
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
    mean = np.mean(frames, axis=0)
    mean = mean / mean.max()
    res[name] = {"key": k, "scale": scale, "strength": float(strength), "frames": len(frames), "pcp_norm": [float(v) for v in mean], "n": len(a)}
print(json.dumps(res, ensure_ascii=False, indent=1))
