"""madmom 0.16.1 `CNNKeyRecognitionProcessor`'ünün (Korzeniowski & Widmer 2018, "AllConv") numpy karşılığı.

madmom'un kendisi ölçüm oturumunda çalıştırılamadı (bkz. TON-V2-ARASTIRMA.md; bağımsız inceleme resmî madmom'la
29/29 parçada aynı tonu, ≤ 1,5·10⁻⁷ olasılık farkını buldu: SONUC.md "Düzeltmeler" 5); burada onun kaynak kodundan satır satır
aktarılan hesap var ve `kendini_sina()` madmom'un kendi testindeki beklenen çıktılarla
(`tests/data/activations/sample.key_cnn.npz`, `sample2.key_cnn.npz`) karşılaştırır. Model ağırlıkları
(`key_cnn.pkl`, CC BY-NC-SA 4.0) depoya girmez; `madmom_agirlik.py` kısıtlı okuyucuyla açar.

Hesap (madmom/features/key.py):
1. ses → 44,1 kHz mono int16 (madmom ffmpeg'i `-f s16le -ac 1 -ar 44100` ile çağırır; 44,1 kHz mono wav doğrudan);
2. çerçeve 8192, 5 kare/sn (atlama 8820 örnek), çerçeve i'nin ortası örnek int(i·8820), baş ve son sıfır dolgulu,
   kare sayısı ⌈N / 8820⌉ (signal.py `signal_frame`, `FramedSignal`);
3. Hann (np.hanning(8192) / 32767), FFT, ilk 4096 kutunun genliği (stft.py, complex64);
4. logaritmik üçgen süzgeç takımı: oktavda 24 bant, 65–2100 Hz, La4 = 440, kutulara yuvarlanmış, tekil, alanı 1
   (filters.py), sonra log10(1 + x) (spectrogram.py);
5. ağ (ml/nn/layers.py): [dolgu 2, evrişim 5×5 → 24, BN + ELU], [dolgu 1, 3×3, BN + ELU] × 2, 2×2 en büyük havuz, …,
   1×1 → 24, BN + ELU, zaman ve frekansta ortalama, softmax. Evrişim gerçek evrişimdir (çekirdek ters çevrilir).
Sınıf sırası madmom KEY_LABELS: 0 = La majör … 11 = La♭ majör, 12 = la minör … 23 = sol♯ minör.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import madmom_agirlik  # noqa: E402

SAMPLE_RATE = 44100
FRAME = 8192
FPS = 5


def load_int16(path):
    """madmom'un ffmpeg çağrısının aynısı: -f s16le -ac 1 -ar 44100."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "quiet", "-y", "-i", str(path), "-f", "s16le", "-ac", "1", "-ar", str(SAMPLE_RATE),
         "pipe:1"], check=True, stdout=subprocess.PIPE).stdout
    return np.frombuffer(raw, dtype="<i2")


def frames(signal):
    hop = SAMPLE_RATE / float(FPS)
    n = int(np.ceil(len(signal) / hop))
    out = np.zeros((n, FRAME), dtype=np.int16)
    for i in range(n):
        ref = int(i * hop)
        start = ref - FRAME // 2
        stop = start + FRAME
        s0, s1 = max(start, 0), min(stop, len(signal))
        if s1 > s0:
            out[i, s0 - start: s1 - start] = signal[s0:s1]
    return out


def log_frequencies(bpo, fmin, fmax, fref=440.0):
    left = np.floor(np.log2(float(fmin) / fref) * bpo)
    right = np.ceil(np.log2(float(fmax) / fref) * bpo)
    f = fref * 2.0 ** (np.arange(left, right) / float(bpo))
    f = f[np.searchsorted(f, fmin):]
    return f[: np.searchsorted(f, fmax, "right")]


def frequencies2bins(freqs, bin_freqs):
    idx = bin_freqs.searchsorted(freqs)
    idx = np.clip(idx, 1, len(bin_freqs) - 1)
    left, right = bin_freqs[idx - 1], bin_freqs[idx]
    idx = idx - (freqs - left < right - freqs)
    return np.unique(idx)


def filterbank():
    bin_freqs = np.fft.fftfreq(FRAME, 1.0 / SAMPLE_RATE)[: FRAME // 2]
    bins = frequencies2bins(log_frequencies(24, 65, 2100), bin_freqs)
    fb = np.zeros((len(bin_freqs), len(bins) - 2), dtype=np.float32)
    for band in range(len(bins) - 2):
        start, center, stop = (int(b) for b in bins[band: band + 3])
        if stop - start < 2:
            center, stop = start, start + 1
        c, s = center - start, stop - start
        data = np.zeros(s)
        data[:c] = np.linspace(0, 1, c, endpoint=False)
        data[c:] = np.linspace(1, 0, s - c, endpoint=False)
        data = data.astype(np.float32)
        data /= np.sum(data)
        seg = fb[start:stop, band]
        np.maximum(data[: len(seg)], seg, out=seg)
    return fb


def spectrogram(signal):
    window = np.hanning(FRAME) / float(np.iinfo(np.int16).max)
    fr = frames(signal)
    stft = np.empty((len(fr), FRAME // 2), dtype=np.complex64)
    for i, f in enumerate(fr):
        stft[i] = np.fft.fft(np.multiply(f, window), FRAME)[: FRAME // 2]
    spec = np.abs(stft)
    filt = np.dot(spec, filterbank())
    return np.log10(filt + 1.0)


def conv_valid(x, w):
    """x (T, F, C), w (C, W, kh, kw): Σ_c gerçek evrişim, 'valid'."""
    c_in, c_out, kh, kw = w.shape
    if x.shape[0] < kh or x.shape[1] < kw:
        return np.zeros((max(x.shape[0] - kh + 1, 0), max(x.shape[1] - kw + 1, 0), c_out))
    win = np.lib.stride_tricks.sliding_window_view(x, (kh, kw), axis=(0, 1))  # (T', F', C, kh, kw)
    flipped = w[:, :, ::-1, ::-1]
    return np.einsum("tfcij,cwij->tfw", win, flipped, optimize=True)


def maxpool2(x):
    t, f = x.shape[0] // 2 * 2, x.shape[1] // 2 * 2
    x = x[:t, :f]
    return x.reshape(t // 2, 2, f // 2, 2, -1).max(axis=(1, 3))


def elu(x):
    return np.where(x < 0, np.exp(np.minimum(x, 0)) - 1, x)


def network(layers, spec):
    x = spec[:, :, None].astype(np.float64)
    for layer in layers:
        k = layer.kind
        if k == "PadLayer":
            w = layer.width
            x = np.pad(x, ((w, w), (w, w), (0, 0)), constant_values=layer.value)
        elif k == "ConvolutionalLayer":
            x = conv_valid(x, layer.weights.astype(np.float64)) + layer.bias
            assert layer.activation_fn == "linear" and layer.pad == "valid" and layer.stride == 1
        elif k == "BatchNormLayer":
            x = (x - layer.mean) * (layer.gamma * layer.inv_std) + layer.beta
            assert layer.activation_fn == "elu"
            x = elu(x)
        elif k == "MaxPoolLayer":
            assert tuple(layer.size) == (2, 2) and tuple(layer.stride) == (2, 2)
            x = maxpool2(x)
        elif k == "AverageLayer":
            x = x.mean(axis=tuple(layer.axis))
        else:
            raise ValueError(k)
    e = np.exp(x - x.max())
    return e / e.sum()


def probabilities(layers, path=None, signal=None):
    sig = load_int16(path) if signal is None else signal
    return network(layers, spectrogram(sig))


def to_key(index):
    """madmom KEY_LABELS sırası → (tonik 0 = Do, minör mü)."""
    return ((9 + index % 12) % 12, index >= 12)


def kendini_sina(model, madmom_tests):
    layers = madmom_agirlik.load(model)
    worst = 0.0
    for name in ("sample", "sample2"):
        want = np.load(Path(madmom_tests) / "data/activations" / f"{name}.key_cnn.npz",
                       allow_pickle=False)["activations"][0]
        got = probabilities(layers, Path(madmom_tests) / "data/audio" / f"{name}.wav")
        diff = float(np.max(np.abs(got - want)))
        worst = max(worst, diff)
        print(f"{name}: en büyük fark {diff:.2e}; argmax {int(np.argmax(got))} / madmom {int(np.argmax(want))}")
        assert np.allclose(got, want), name  # madmom testinin ölçütü (np.allclose)
        assert int(np.argmax(got)) == int(np.argmax(want))
    return worst


if __name__ == "__main__":
    kendini_sina(sys.argv[1], sys.argv[2])
