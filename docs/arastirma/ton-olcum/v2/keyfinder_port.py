"""libKeyFinder 2.2.8-10'un (mixxxdj/libkeyfinder, commit 941e517, GPL-3.0; Ibrahim Sha'ath) ton tespitinin satır
satır numpy aktarımı. Resmî C++ ölçüm oturumunda derlenemedi (bkz. TON-V2-ARASTIRMA.md); bağımsız inceleme resmî
derlemeyle 34/34 parçada aynı tonu buldu (SONUC.md "Düzeltmeler" 5). Aktarımın doğruluğu ayrıca
`kendini_sina()` ile libKeyFinder'ın kendi birim testlerindeki beklenen sayılara karşı denetlenir.

Ardışık iş (keyfinder.cpp `keyOfAudio`, tek parça hâlinde verilen ses):
1. mono (kanalların ortalaması);
2. alçak geçiren FIR (lowpassfilter.cpp: 2048 noktalı ters FFT'de dikdörtgen tepki, 161 katsayı Hamming pencereli,
   kesim 1975,53 × 1,012 Hz), girdi katsayı toplamına bölünür; 10'a (44,1 kHz'de) seyreltme (ilk örnek, kısayol);
   seyreltme katının artanı (sondaki < kat örnek) atılır;
3. 16 384 örnek Blackman pencereli FFT, atlama 4096 (4410 Hz'de 3,7 sn / 0,93 sn); sonda sıfır dolgu;
4. 72 bant (6 oktav, Do1 32,70 Hz – Si6 1975,5 Hz) doğrudan tayf çekirdeği (chromatransform.cpp: Q = 0,8 × (2^(1/12) − 1),
   1 − cos penceresi, bant frekansıyla ölçekli);
5. bütün atlamaların ortalaması → 72 boyutlu vektör; 24 tonla kosinüs benzerliği (oktav ağırlıklı Sha'ath profilleri);
   en büyük benzerlik (sıfırdan büyük değilse "sessizlik").
"""
import numpy as np

SEMITONES, OCTAVES = 12, 6
BANDS = SEMITONES * OCTAVES
FFTFRAMESIZE = 16384
HOPSIZE = FFTFRAMESIZE // 4
DIRECTSKSTRETCH = 0.8

# constants.cpp
FREQUENCIES = 32.7031956625748 * 2.0 ** (np.arange(BANDS) / 12.0)
FREQUENCIES_CPP = np.array([
    32.7031956625748, 34.647828872109, 36.708095989676, 38.8908729652601, 41.2034446141088, 43.6535289291255,
    46.2493028389543, 48.9994294977187, 51.9130871974932, 55, 58.2704701897613, 61.7354126570155,
    65.4063913251497, 69.2956577442181, 73.4161919793519, 77.7817459305203, 82.4068892282175, 87.307057858251,
    92.4986056779087, 97.9988589954374, 103.826174394986, 110, 116.540940379523, 123.470825314031,
    130.812782650299, 138.591315488436, 146.832383958704, 155.563491861041, 164.813778456435, 174.614115716502,
    184.997211355817, 195.997717990875, 207.652348789973, 220, 233.081880759045, 246.941650628062,
    261.625565300599, 277.182630976872, 293.664767917408, 311.126983722081, 329.62755691287, 349.228231433004,
    369.994422711635, 391.99543598175, 415.304697579946, 440.000000000001, 466.163761518091, 493.883301256125,
    523.251130601198, 554.365261953745, 587.329535834816, 622.253967444163, 659.255113825741, 698.456462866009,
    739.98884542327, 783.9908719635, 830.609395159892, 880.000000000002, 932.327523036182, 987.76660251225,
    1046.5022612024, 1108.73052390749, 1174.65907166963, 1244.50793488833, 1318.51022765148, 1396.91292573202,
    1479.97769084654, 1567.981743927, 1661.21879031978, 1760, 1864.65504607236, 1975.5332050245])
MAJOR_PROFILE = np.array([7.23900502618145225142, 3.50351166725158691406, 3.58445177536649417505,
    2.84511816478676315967, 5.81898892118549859731, 4.55865057415321039969, 2.44778850545506543313,
    6.99473192146829525484, 3.39106613673504853068, 4.55614256655143456953, 4.07392666663523606019,
    4.45932757378886890365])
MINOR_PROFILE = np.array([7.00255045060284420089, 3.14360279015996679775, 4.35904319714962529275,
    5.40418120718934069657, 3.67234420879306133756, 4.08971184917797891956, 3.90791435991553992579,
    6.19960288562316463867, 3.63424625625277419871, 2.87241191079875557435, 5.35467999794542670600,
    3.83242038595048351013])
OCTAVE_WEIGHTS = np.array([0.39997267549999998559, 0.55634425248300645173, 0.52496636345143543600,
    0.60847548384277727607, 0.59898115679999996974, 0.49072435317960994006])


def window(kind, n, N):
    """windowfunctions.cpp (simetrik: N − 1 paydası)."""
    n = np.asarray(n, dtype=float)
    if kind == "blackman":
        return 0.42 - 0.5 * np.cos(2 * np.pi * n / (N - 1)) + 0.08 * np.cos(4 * np.pi * n / (N - 1))
    return 0.54 - 0.46 * np.cos(2 * np.pi * n / (N - 1))


def lpf_coefficients(order, frame_rate, corner, fft_size):
    """lowpassfilter.cpp: FFTW c2r yalnız ilk N/2 + 1 girdiyi kullanır; çıktı N'e bölünür (numpy irfft'in aynısı)."""
    cutoff = corner / frame_rate
    tau = 0.5 / cutoff
    spec = np.zeros(fft_size)
    for i in range(fft_size // 2):
        val = tau if i / fft_size <= cutoff else 0.0
        spec[i] = val
        spec[fft_size - i - 1] = val
    out = np.fft.irfft(spec[: fft_size // 2 + 1].astype(complex), n=fft_size)
    impulse = order + 1
    centre = order // 2
    idx = (fft_size - centre + np.arange(impulse)) % fft_size
    coeffs = out[idx] * window("hamming", np.arange(impulse), impulse)
    return coeffs, coeffs.sum()


def preprocess(mono, frame_rate):
    last = FREQUENCIES_CPP[-1]
    lpf_cutoff = last * 1.012
    ds_cutoff = last * 1.10
    factor = int(np.floor(frame_rate / 2 / ds_cutoff))
    excess = len(mono) % factor
    if excess:
        mono = mono[: len(mono) - excess]
    coeffs, gain = lpf_coefficients(160, frame_rate, lpf_cutoff, 2048)
    delay = 80
    x = mono / gain
    # y[n] = Σ_k c[k]·x[n − delay + k] (tampon sıfırla başlar ve dosya sonunda sıfırla dolar)
    full = np.convolve(x, coeffs[::-1])  # full[m] = Σ_k c[::-1][k] x[m-k]
    # Σ_k c[k] x[n-delay+k] = Σ_j c[160-j] x[n+delay-j] = full[n + delay]
    y = full[delay: delay + len(x)]
    return y[::factor], frame_rate // factor if frame_rate % factor == 0 else frame_rate / factor


def spectral_kernel(frame_rate):
    q = DIRECTSKSTRETCH * (2 ** (1.0 / SEMITONES) - 1)
    offsets, kernels = [], []
    for i in range(BANDS):
        f = FREQUENCIES_CPP[i]
        centre = f * FFTFRAMESIZE / frame_rate
        width = centre * q
        begin = centre - width / 2
        end = begin + width
        first = int(np.ceil(begin))
        bins = np.arange(first, int(np.floor(end)) + 1)
        coeff = 1.0 - np.cos(2 * np.pi * (bins - begin) / width)
        coeff = coeff / coeff.sum() * f
        offsets.append(first)
        kernels.append(coeff)
    return offsets, kernels


def chromagram(buf, frame_rate):
    """İki geçiş (keyfinder.cpp): önce bütün çerçeveler, sonra kalanı sıfırla doldurup son çerçeveler."""
    offsets, kernels = spectral_kernel(frame_rate)
    tw = window("blackman", np.arange(FFTFRAMESIZE), FFTFRAMESIZE)
    starts = []
    n = len(buf)
    hops1 = 0 if n < FFTFRAMESIZE else 1 + (n - FFTFRAMESIZE) // HOPSIZE
    starts += [h * HOPSIZE for h in range(hops1)]
    rest = n - hops1 * HOPSIZE
    padded_hops = int(np.ceil(rest / HOPSIZE))
    final_len = FFTFRAMESIZE + (padded_hops - 1) * HOPSIZE
    base = hops1 * HOPSIZE
    hops2 = 1 + (final_len - FFTFRAMESIZE) // HOPSIZE if final_len >= FFTFRAMESIZE else 0
    starts += [base + h * HOPSIZE for h in range(hops2)]
    total = base + final_len
    padded = np.zeros(max(total, n))
    padded[:n] = buf
    rows = []
    for s in starts:
        mag = np.abs(np.fft.rfft(padded[s: s + FFTFRAMESIZE] * tw))
        rows.append([float(np.dot(mag[o: o + len(k)], k)) for o, k in zip(offsets, kernels)])
    return np.array(rows)


def profile_72(p):
    return np.concatenate([w * p for w in OCTAVE_WEIGHTS])


def scores(chroma):
    """keyclassifier.cpp + toneprofiles.cpp: ofset k → tonik La + k; profil 3 adım döndürülmüş başlar."""
    out = np.zeros(24)  # sıra: libKeyFinder key_t (0 = La majör, 1 = la minör, 2 = Si♭ majör, ...)
    for m, prof in enumerate((profile_72(MAJOR_PROFILE), profile_72(MINOR_PROFILE))):
        for k in range(SEMITONES):
            rotated = np.empty(BANDS)
            for o in range(OCTAVES):
                block = prof[o * 12:(o + 1) * 12]
                # chroma[i] (i = Do'dan) ↔ profil[(3 − k + i) mod 12]
                rotated[o * 12:(o + 1) * 12] = block[(3 - k + np.arange(12)) % 12]
            num = float(np.dot(chroma, rotated))
            pn, cn = float(np.dot(rotated, rotated)), float(np.dot(chroma, chroma))
            out[2 * k + m] = num / (np.sqrt(pn) * np.sqrt(cn)) if pn > 0 and cn > 0 else 0.0
    return out


def key_of_audio(samples, frame_rate):
    """samples: (n,) mono ya da (n, kanal). Döner: (tonik 0 = Do, minör mü) ya da None (sessizlik), puanlar."""
    x = np.asarray(samples, dtype=float)
    if x.ndim == 2:
        x = x.mean(axis=1)
    y, rate = preprocess(x, frame_rate)
    ch = chromagram(y, rate)
    vec = ch.mean(axis=0) if len(ch) else np.zeros(BANDS)
    sc = scores(vec)
    best, best_i = 0.0, None  # sessizlik profilinin benzerliği 0
    for i in range(24):
        if sc[i] > best:
            best, best_i = sc[i], i
    if best_i is None:
        return None, sc
    k, minor = best_i // 2, bool(best_i % 2)
    tonic = (9 + k) % 12
    return (tonic, minor), sc


def kendini_sina():
    """libKeyFinder'ın birim testleri: lowpassfiltertest.cpp (Fisher katsayıları), keyfindertest.cpp (La-Do-Mi
    üçlüsü → la minör), constants (frekanslar)."""
    fisher = [-0.0022979864, -0.0014851155, -0.0005276345, +0.0005287637, +0.0016288105, +0.0027066298,
        +0.0036859262, +0.0044820600, +0.0050064517, +0.0051734225, +0.0049091760, +0.0041622026, +0.0029140060,
        +0.0011887658, -0.0009395862, -0.0033443515, -0.0058483343, -0.0082321768, -0.0102489292, -0.0116443067,
        -0.0121813339, -0.0116673677, -0.0099809222, -0.0070953669, -0.0030964983, +0.0018087642, +0.0072947272,
        +0.0129315999, +0.0182126619, +0.0225928091, +0.0255360681, +0.0265684688, +0.0253317039, +0.0216323992,
        +0.0154816648, +0.0071199603, -0.0029768131, -0.0141127078, -0.0254095608, -0.0358661777, -0.0444356705,
        -0.0501157252, -0.0520448654, -0.0495965416, -0.0424622921, -0.0307153754, -0.0148472270, +0.0042291942,
        +0.0252127139, +0.0464845605, +0.0662137647, +0.0824916099, +0.0934864451, +0.0976077458, +0.0936666466,
        +0.0810194757, +0.0596811993, +0.0303971839, -0.0053357703, -0.0453047237, -0.0866737087, -0.1261316811,
        -0.1600878564, -0.1849028543, -0.1971406561, -0.1938239736, -0.1726744703, -0.1323195052, -0.0724487288,
        +0.0060931437, +0.1012868940, +0.2099971950, +0.3281078087, +0.4507269541, +0.5724509503, +0.6876697384,
        +0.7908945043, +0.8770856432, +0.9419588972, +0.9822487143, +0.9959106445]
    c, _ = lpf_coefficients(160, 44100, 2000.0, 2048)
    assert np.allclose(c[:81], fisher, rtol=1e-6, atol=1e-9), np.max(np.abs(c[:81] - fisher))
    assert np.allclose(c, c[::-1], atol=1e-15)
    assert np.allclose(FREQUENCIES, FREQUENCIES_CPP, rtol=1e-12)
    sr = 44100
    i = np.arange(sr)
    tri = sum(np.sin(i * f / sr * 2.0 * np.pi) for f in (440.0, 523.2511, 659.2551)).astype(np.float32)
    key, _ = key_of_audio(tri, sr)
    assert key == (9, True), key  # A_MINOR
    # ProgressiveUseCase: 10 sn + 4 örnek → 44 100 örnek seyreltilmiş, 11 atlama
    y, rate = preprocess(np.concatenate([np.zeros(4), np.tile(tri, 10)]), sr)
    assert rate == 4410 and len(y) == 44100, (rate, len(y))
    assert len(chromagram(y, rate)) == 11
    key, _ = key_of_audio(np.zeros(sr), sr)
    assert key is None
    return True


if __name__ == "__main__":
    print("kendini_sina:", kendini_sina())
