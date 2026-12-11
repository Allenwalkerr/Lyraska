//! Ton tespiti, libKeyFinder'ın `keyOfAudio`'su: saf Rust aktarımı.
//!
//! Ton füzyonu 2 (`docs/arastirma/fuzyon-olcum/SONUC-TON-2.md`, `FUZYON-DENETIMI.md` §5) "EDM ise madmom, değilse
//! üç yöntemin uzlaşısı" kapısını kabul etti; uzlaşının üçüncü ayağı (C) libKeyFinder'dır. Bu modül yalnızca hesaptır;
//! ürünün ton yolunda yalnızca uzlaşıda çalışır (ton paketi kurulu ve tür etiketi EDM dışı; [`super::key::key_route`]).
//!
//! **Kaynak:** libKeyFinder (GPL-3.0, Ibrahim Sha'ath), `mixxxdj/libkeyfinder` commit `941e517`
//! (`2.2.8-10-g941e517`); `docs/LISANSLAR.md`. Hesap o kaynağın satır satır aktarımıdır; her adımın yorumunda
//! dosya adı yazar. Eşdeğerlik ölçümü: `docs/arastirma/fuzyon-olcum/ON-KAYIT-KEYFINDER-RUST.md`.
//!
//! Zincir (`keyfinder.cpp` `keyOfAudio`: ses tek parça hâlinde verilir; Mixxx'in parça parça çağrısı her parçayı
//! sıfırlanmış süzgeç belleğiyle süzdüğü için ondan biraz ayrılabilir):
//!
//! 1. Tek kanal: kanalların ortalaması (`audiodata.cpp` `reduceToMono`).
//! 2. Seyreltme katı `⌊(hız / 2) / (1975,53 × 1,10)⌋` (44,1 kHz'de 10); sondaki `örnek mod kat` örnek atılır.
//! 3. Alçak geçiren FIR (`lowpassfilter.cpp`): 161 katsayı, 2048 noktalı ters FFT'de dikdörtgen tepki, Hamming
//!    penceresi, kesim 1975,53 × 1,012 Hz; girdi katsayı toplamına bölünür; yalnızca her katta bir çıktı hesaplanır
//!    ve o örnek alınır (`downsample`, kısayol). Yeni hız `hız / kat` (tamsayı bölme).
//! 4. 16 384 örnek Blackman pencereli FFT, atlama 4096; son çerçeveler sıfırla doldurulur (`finalChromagram`):
//!    başlangıcı sesin içinde kalan her çerçeve.
//! 5. 72 bant (6 oktav, Do1 32,70 Hz – Si6 1975,5 Hz) doğrudan tayf çekirdeği (`chromatransform.cpp`).
//! 6. Bütün çerçevelerin ortalaması (`collapseToOneHop`); 24 tonla kosinüs benzerliği, oktav ağırlıklı Sha'ath
//!    profilleri (`keyclassifier.cpp`, `toneprofiles.cpp`); en büyüğü sıfırdan büyük değilse sessizlik.
//!
//! libKeyFinder `double` ile hesaplar, burası da `f64` ile; FFT FFTW yerine `rustfft` (yuvarlama farkı kadar).
//! C++'ın istisna attığı yerde (sonlu olmayan örnek, desteklenmeyen hız) burada hata döner.

use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::audio::Sample;

/// `constants.h`: oktavdaki yarım ton, oktav ve bant sayısı.
const SEMITONES: usize = 12;
const OCTAVES: usize = 6;
pub const BANDS: usize = SEMITONES * OCTAVES;
/// Ton sayısı (`KEYS`).
pub const KEYS: usize = SEMITONES * 2;
/// `constants.h`: FFT çerçevesi ve atlama.
const FFT_FRAME_SIZE: usize = 16_384;
const HOP_SIZE: usize = FFT_FRAME_SIZE / 4;
/// `constants.h`: doğrudan tayf çekirdeğinin genişlik çarpanı.
const DIRECT_SK_STRETCH: f64 = 0.8;
/// `keyfinder.cpp` `preprocess`: süzgecin derecesi ve tasarım FFT'si.
const LPF_ORDER: usize = 160;
const LPF_FFT_SIZE: usize = 2048;
const LPF_IMPULSE: usize = LPF_ORDER + 1;
const LPF_DELAY: usize = LPF_ORDER / 2;
/// `constants.h`: `PI` (double'a çevrilince `std::f64::consts::PI`).
const PI: f64 = std::f64::consts::PI;

/// `constants.cpp` `FREQUENCIES`: bantların frekansı (kaynaktaki yazımıyla; 2^(1/12) ile hesaplanan değerden son
/// basamaklarda ayrılabilir).
#[allow(
    clippy::excessive_precision,
    reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
)]
const FREQUENCIES: [f64; BANDS] = [
    32.7031956625748,
    34.647828872109,
    36.708095989676,
    38.8908729652601,
    41.2034446141088,
    43.6535289291255,
    46.2493028389543,
    48.9994294977187,
    51.9130871974932,
    55.0,
    58.2704701897613,
    61.7354126570155,
    65.4063913251497,
    69.2956577442181,
    73.4161919793519,
    77.7817459305203,
    82.4068892282175,
    87.307057858251,
    92.4986056779087,
    97.9988589954374,
    103.826174394986,
    110.0,
    116.540940379523,
    123.470825314031,
    130.812782650299,
    138.591315488436,
    146.832383958704,
    155.563491861041,
    164.813778456435,
    174.614115716502,
    184.997211355817,
    195.997717990875,
    207.652348789973,
    220.0,
    233.081880759045,
    246.941650628062,
    261.625565300599,
    277.182630976872,
    293.664767917408,
    311.126983722081,
    329.62755691287,
    349.228231433004,
    369.994422711635,
    391.99543598175,
    415.304697579946,
    440.000000000001,
    466.163761518091,
    493.883301256125,
    523.251130601198,
    554.365261953745,
    587.329535834816,
    622.253967444163,
    659.255113825741,
    698.456462866009,
    739.98884542327,
    783.9908719635,
    830.609395159892,
    880.000000000002,
    932.327523036182,
    987.76660251225,
    1046.5022612024,
    1108.73052390749,
    1174.65907166963,
    1244.50793488833,
    1318.51022765148,
    1396.91292573202,
    1479.97769084654,
    1567.981743927,
    1661.21879031978,
    1760.0,
    1864.65504607236,
    1975.5332050245,
];

/// `constants.cpp`: Sha'ath'ın majör ve minör profilleri (tonikten başlayarak) ve oktav ağırlıkları.
#[allow(
    clippy::excessive_precision,
    reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
)]
const MAJOR_PROFILE: [f64; SEMITONES] = [
    7.23900502618145225142,
    3.50351166725158691406,
    3.58445177536649417505,
    2.84511816478676315967,
    5.81898892118549859731,
    4.55865057415321039969,
    2.44778850545506543313,
    6.99473192146829525484,
    3.39106613673504853068,
    4.55614256655143456953,
    4.07392666663523606019,
    4.45932757378886890365,
];
#[allow(
    clippy::excessive_precision,
    reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
)]
const MINOR_PROFILE: [f64; SEMITONES] = [
    7.00255045060284420089,
    3.14360279015996679775,
    4.35904319714962529275,
    5.40418120718934069657,
    3.67234420879306133756,
    4.08971184917797891956,
    3.90791435991553992579,
    6.19960288562316463867,
    3.63424625625277419871,
    2.87241191079875557435,
    5.35467999794542670600,
    3.83242038595048351013,
];
#[allow(
    clippy::excessive_precision,
    reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
)]
const OCTAVE_WEIGHTS: [f64; OCTAVES] = [
    0.39997267549999998559,
    0.55634425248300645173,
    0.52496636345143543600,
    0.60847548384277727607,
    0.59898115679999996974,
    0.49072435317960994006,
];

/// En çok kanal sayısı (C++'ta sınır yok; burada bozuk başlığın dev bellek istemesini önler).
pub const MAX_CHANNELS: usize = 64;

/// C++'ın istisna attığı durumlar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyFinderError {
    /// Kanal sayısı sıfır.
    NoChannels,
    /// Örnekleme hızı yöntemin çalışamayacağı kadar düşük (seyreltme katı 0 ya da çözünürlük yetmez).
    UnsupportedRate(u32),
    /// Sonlu olmayan örnek (`AudioData::setSample`: "Cannot set sample to NaN").
    NonFiniteSample,
    /// Sonlu olmayan kroma değeri (`Chromagram::setMagnitude`).
    NonFiniteChroma,
    /// Ses tam kare (bütün kanallar) ile bitmedi.
    PartialFrame,
    /// Kanal sayısı `MAX_CHANNELS`'ı aşıyor (bozuk başlık; bellek ayırma kapanışa yol açmasın).
    TooManyChannels(usize),
}

impl std::fmt::Display for KeyFinderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoChannels => write!(f, "kanal sayısı sıfır"),
            Self::UnsupportedRate(rate) => write!(f, "{rate} Hz örnekleme hızı desteklenmiyor"),
            Self::NonFiniteSample => write!(f, "seste sonlu olmayan örnek var"),
            Self::NonFiniteChroma => write!(f, "kroma hesabı sonlu olmayan değer verdi"),
            Self::PartialFrame => write!(f, "ses yarım kareyle bitiyor"),
            Self::TooManyChannels(channels) => write!(f, "{channels} kanal desteklenmiyor"),
        }
    }
}

impl std::error::Error for KeyFinderError {}

/// libKeyFinder'ın sonucu ve ara değerleri.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyFinderKey {
    /// `None`: sessizlik (`SILENCE`). Aksi hâlde (tonik perde sınıfı, 0 = Do … 11 = Si; minör mü).
    pub key: Option<(u8, bool)>,
    /// libKeyFinder'ın `key_t` sırası (0 = La majör, 1 = la minör, 2 = Si♭ majör, …, 24 = sessizlik).
    pub key_index: u8,
    /// 24 kosinüs benzerliği, `key_t` sırasıyla.
    pub scores: [f64; KEYS],
    /// Çerçevelerin ortalama kroması (72 bant, Do1'den).
    pub chroma: [f64; BANDS],
    /// Ortalamaya giren çerçeve sayısı.
    pub hops: usize,
    /// Seyreltilmiş örnekleme hızı.
    pub downsampled_rate: u32,
}

impl KeyFinderKey {
    /// Kazanan tonun benzerliği ile ikincinin farkı (ton füzyonu 2'nin "güven"i; sessizlikte 0).
    pub fn margin(&self) -> f64 {
        let mut sorted = self.scores;
        sorted.sort_by(|a, b| b.total_cmp(a));
        sorted[0] - sorted[1]
    }
}

/// `key_t` sırasındaki indeksi (tonik, minör) çiftine çevirir: ofset `k` → tonik La + k.
fn key_of_index(index: usize) -> Option<(u8, bool)> {
    if index >= KEYS {
        return None;
    }
    let tonic = (9 + index / 2) % SEMITONES;
    Some((tonic as u8, index % 2 == 1))
}

/// `lowpassfilter.cpp` `LowPassFilterPrivate`: katsayılar ve kazanç (katsayıların toplamı).
fn lpf_coefficients(frame_rate: u32, corner: f64) -> (Vec<f64>, f64) {
    let n = LPF_FFT_SIZE;
    let cutoff = corner / f64::from(frame_rate);
    let tau = 0.5 / cutoff;
    // `ifft->setInput(i, …)` ve `setInput(N − i − 1, …)`, i < N/2. FFTW'nin c2r'si yalnızca 0..=N/2 girdilerini
    // kullanır (Hermitesel kabul): N/2'deki değer i = N/2 − 1'in aynasıdır.
    let value = |i: usize| -> f64 {
        if i as f64 / n as f64 <= cutoff {
            tau
        } else {
            0.0
        }
    };
    let mut spectrum = vec![Complex::new(0.0, 0.0); n];
    for (k, slot) in spectrum.iter_mut().enumerate().take(n / 2) {
        *slot = Complex::new(value(k), 0.0);
    }
    spectrum[n / 2] = Complex::new(value(n / 2 - 1), 0.0);
    for k in 1..n / 2 {
        spectrum[n - k] = spectrum[k];
    }
    FftPlanner::new().plan_fft_inverse(n).process(&mut spectrum);
    let centre = LPF_ORDER / 2;
    let mut coefficients = Vec::with_capacity(LPF_IMPULSE);
    let mut gain = 0.0;
    for i in 0..LPF_IMPULSE {
        let index = (n - centre + i) % n;
        // `InverseFftAdapter::getOutput`: N'e bölünür.
        let mut coeff = spectrum[index].re / n as f64;
        coeff *= hamming(i, LPF_IMPULSE);
        coefficients.push(coeff);
        gain += coeff;
    }
    (coefficients, gain)
}

/// `windowfunctions.cpp`: Hamming (simetrik, N − 1 paydası).
fn hamming(n: usize, size: usize) -> f64 {
    0.54 - (0.46 * ((2.0 * PI * n as f64) / (size - 1) as f64).cos())
}

/// `windowfunctions.cpp`: Blackman (simetrik, N − 1 paydası).
fn blackman(n: usize, size: usize) -> f64 {
    let m = (size - 1) as f64;
    0.42 - (0.5 * ((2.0 * PI * n as f64) / m).cos()) + (0.08 * ((4.0 * PI * n as f64) / m).cos())
}

/// `chromatransform.cpp`: bandın ilk FFT kutusu ve çekirdeği.
struct Band {
    offset: usize,
    kernel: Vec<f64>,
}

fn spectral_kernel(frame_rate: u32) -> Result<Vec<Band>, KeyFinderError> {
    let rate = f64::from(frame_rate);
    let last = FREQUENCIES[BANDS - 1];
    // `ChromaTransform::ChromaTransform`'un denetimleri.
    if frame_rate < 1
        || last > rate / 2.0
        || rate / FFT_FRAME_SIZE as f64 > FREQUENCIES[1] - FREQUENCIES[0]
    {
        return Err(KeyFinderError::UnsupportedRate(frame_rate));
    }
    let q = DIRECT_SK_STRETCH * (2f64.powf(1.0 / SEMITONES as f64) - 1.0);
    let mut bands = Vec::with_capacity(BANDS);
    for &freq in &FREQUENCIES {
        let centre = freq * FFT_FRAME_SIZE as f64 / rate;
        let width = centre * q;
        let begin = centre - (width / 2.0);
        let end = begin + width;
        let offset = begin.ceil() as usize;
        let last_bin = end.floor() as usize;
        let mut kernel = Vec::new();
        let mut sum = 0.0;
        for bin in offset..=last_bin {
            // `kernelWindow`: 1 − cos(2πn / N).
            let coefficient = 1.0 - ((2.0 * PI * (bin as f64 - begin)) / width).cos();
            sum += coefficient;
            kernel.push(coefficient);
        }
        for c in &mut kernel {
            *c = *c / sum * freq;
        }
        bands.push(Band { offset, kernel });
    }
    Ok(bands)
}

/// `toneprofiles.cpp` `cosineSimilarity`: ofset `k`, `input[o·12 + i]` ↔ profil `[(3 − k + i) mod 12]` (halkanın başı
/// La'dan Do'ya üç adım kaydırılmış, sonra `k` adım sola).
fn cosine_similarity(input: &[f64; BANDS], profile: &[f64; SEMITONES], offset: usize) -> f64 {
    let mut intersection = 0.0;
    let mut profile_norm = 0.0;
    let mut input_norm = 0.0;
    for (o, weight) in OCTAVE_WEIGHTS.iter().enumerate() {
        let mut p = (3 + SEMITONES - offset % SEMITONES) % SEMITONES;
        for &x in &input[o * SEMITONES..(o + 1) * SEMITONES] {
            // `toneProfileMajor()`: OCTAVE_WEIGHTS[o] * PROFILE[s].
            let data = weight * profile[p];
            intersection += x * data;
            profile_norm += data * data;
            input_norm += x * x;
            p = (p + 1) % SEMITONES;
        }
    }
    if profile_norm > 0.0 && input_norm > 0.0 {
        intersection / (profile_norm.sqrt() * input_norm.sqrt())
    } else {
        0.0
    }
}

/// `keyclassifier.cpp` `classify`: 24 benzerlik ve kazanan (`None` = sessizlik; sessizlik profilinin benzerliği 0).
fn classify(chroma: &[f64; BANDS]) -> ([f64; KEYS], Option<usize>) {
    let mut scores = [0.0; KEYS];
    for i in 0..SEMITONES {
        scores[i * 2] = cosine_similarity(chroma, &MAJOR_PROFILE, i);
        scores[i * 2 + 1] = cosine_similarity(chroma, &MINOR_PROFILE, i);
    }
    let mut best_score = 0.0;
    let mut best = None;
    for (i, &score) in scores.iter().enumerate() {
        if score > best_score {
            best_score = score;
            best = Some(i);
        }
    }
    (scores, best)
}

/// Akan sesten ton: örnekler parça parça verilir (kanallar sırayla, iç içe), sonunda [`Self::finish`]. Sonuç
/// parçalamadan bağımsızdır ve sesin tek parça hâlinde `keyOfAudio`'ya verilmesine eşittir.
pub struct KeyFinderAnalyzer {
    channels: usize,
    factor: usize,
    downsampled_rate: u32,
    coefficients: Vec<f64>,
    gain: f64,
    bands: Vec<Band>,
    window: Vec<f64>,
    fft: Arc<dyn Fft<f64>>,
    fft_buffer: Vec<Complex<f64>>,
    /// Yarım kalan kare (kanal sayısından az örnek).
    partial: Vec<Sample>,
    /// Kazanca bölünmüş tek kanal örnekler; `mono[0]` = sesin `mono_start`. örneği.
    mono: Vec<f64>,
    mono_start: usize,
    /// Toplam tek kanal örnek.
    received: usize,
    /// Sıradaki süzgeç çıktısının (seyreltmeden önceki) indeksi; katın katı.
    next_out: usize,
    /// Seyreltilmiş örnekler; `downsampled[0]` = seyreltilmiş sesin `ds_start`. örneği.
    downsampled: Vec<f64>,
    ds_start: usize,
    /// Sıradaki çerçevenin başlangıcı (seyreltilmiş örnek).
    next_frame: usize,
    /// Her çerçevenin 72 bantlık kroması (`Chromagram`).
    chromagram: Vec<[f64; BANDS]>,
    non_finite: bool,
}

impl KeyFinderAnalyzer {
    /// `rate`: sesin örnekleme hızı; `channels`: kanal sayısı.
    pub fn new(rate: u32, channels: usize) -> Result<Self, KeyFinderError> {
        if channels == 0 {
            return Err(KeyFinderError::NoChannels);
        }
        if channels > MAX_CHANNELS {
            return Err(KeyFinderError::TooManyChannels(channels));
        }
        let last = FREQUENCIES[BANDS - 1];
        let lpf_cutoff = last * 1.012;
        let ds_cutoff = last * 1.10;
        // `(int) floor(workingAudio.getFrameRate() / 2 / dsCutoff)`: hız / 2 tamsayı bölmesidir.
        let factor = (f64::from(rate / 2) / ds_cutoff).floor() as usize;
        if factor == 0 {
            return Err(KeyFinderError::UnsupportedRate(rate));
        }
        // `AudioData::downsample`: `setFrameRate(getFrameRate() / factor)` (tamsayı bölme).
        let downsampled_rate = rate / factor as u32;
        let bands = spectral_kernel(downsampled_rate)?;
        let (coefficients, gain) = lpf_coefficients(rate, lpf_cutoff);
        let window = (0..FFT_FRAME_SIZE)
            .map(|i| blackman(i, FFT_FRAME_SIZE))
            .collect();
        Ok(Self {
            channels,
            factor,
            downsampled_rate,
            coefficients,
            gain,
            bands,
            window,
            fft: FftPlanner::new().plan_fft_forward(FFT_FRAME_SIZE),
            fft_buffer: vec![Complex::new(0.0, 0.0); FFT_FRAME_SIZE],
            partial: Vec::with_capacity(channels),
            mono: Vec::new(),
            mono_start: 0,
            received: 0,
            next_out: 0,
            downsampled: Vec::new(),
            ds_start: 0,
            next_frame: 0,
            chromagram: Vec::new(),
            non_finite: false,
        })
    }

    /// Kanalları iç içe örnekler ekler.
    pub fn push(&mut self, samples: &[Sample]) {
        if samples.iter().any(|s| !s.is_finite()) {
            self.non_finite = true;
        }
        if self.non_finite {
            return;
        }
        let mut rest = samples;
        if !self.partial.is_empty() {
            let take = (self.channels - self.partial.len()).min(rest.len());
            self.partial.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.partial.len() == self.channels {
                let frame = std::mem::take(&mut self.partial);
                self.push_frame(&frame);
                self.partial = frame;
                self.partial.clear();
            }
        }
        let mut frames = rest.chunks_exact(self.channels);
        for frame in &mut frames {
            self.push_frame(frame);
        }
        self.partial.extend_from_slice(frames.remainder());
        // Gelecekteki atılabilecek artan (< kat) hiçbir çıktıya karışmasın: yalnızca kesin kalacak örneklere
        // dayanan çıktılar hesaplanır.
        let safe = self.received.saturating_sub(self.factor - 1);
        self.filter_until(safe, None);
        self.analyse_frames(false);
    }

    /// `reduceToMono`: kanalların toplamı / kanal sayısı (tek kanalda dokunulmaz); `filter`: kazanca bölünür.
    fn push_frame(&mut self, frame: &[Sample]) {
        let mono = if self.channels < 2 {
            frame[0]
        } else {
            let mut sum = 0.0;
            for &s in frame {
                sum += s;
            }
            sum / self.channels as f64
        };
        self.mono.push(mono / self.gain);
        self.received += 1;
    }

    /// `lowpassfilter.cpp` `filter` (kısayol katıyla) ve `downsample` (kısayol): `y[n] = Σ c[k]·x[n − 80 + k]`,
    /// yalnızca kat katı `n` için. `end`: sesin (artan atıldıktan sonraki) uzunluğu bilinince ötesi sıfırdır.
    fn filter_until(&mut self, safe: usize, end: Option<usize>) {
        let limit = end.unwrap_or(usize::MAX);
        loop {
            let out = self.next_out;
            if out >= limit {
                break;
            }
            if end.is_none() && out + LPF_DELAY >= safe {
                break;
            }
            let mut sum = 0.0;
            for (k, c) in self.coefficients.iter().enumerate() {
                let j = out + k;
                let x = if j < LPF_DELAY || j - LPF_DELAY >= limit {
                    0.0
                } else {
                    self.mono[j - LPF_DELAY - self.mono_start]
                };
                sum += c * x;
            }
            self.downsampled.push(sum);
            self.next_out += self.factor;
        }
        // Artık gerekmeyen örnekler atılır (sıradaki çıktı en geriye `next_out − 80`'e bakar).
        let keep_from = self
            .next_out
            .saturating_sub(LPF_DELAY)
            .min(self.mono_start + self.mono.len());
        if keep_from > self.mono_start + 65_536 {
            let drop = keep_from - self.mono_start;
            self.mono.drain(..drop);
            self.mono_start = keep_from;
        }
    }

    /// `spectrumanalyser.cpp` `chromagramOfWholeFrames` ve `finalChromagram`'ın sıfır dolgusu: başlangıcı seyreltilmiş
    /// sesin içinde kalan her çerçeve (`last`: ses bitti, eksik kısım sıfır).
    fn analyse_frames(&mut self, last: bool) {
        let available = self.ds_start + self.downsampled.len();
        loop {
            let start = self.next_frame;
            let complete = start + FFT_FRAME_SIZE <= available;
            if !(complete || (last && start < available)) {
                break;
            }
            for (i, slot) in self.fft_buffer.iter_mut().enumerate() {
                let index = start + i;
                let x = if index < available {
                    self.downsampled[index - self.ds_start]
                } else {
                    0.0
                };
                *slot = Complex::new(x * self.window[i], 0.0);
            }
            self.fft.process(&mut self.fft_buffer);
            let mut chroma = [0.0; BANDS];
            for (value, band) in chroma.iter_mut().zip(&self.bands) {
                let mut sum = 0.0;
                for (j, k) in band.kernel.iter().enumerate() {
                    let bin = self.fft_buffer[band.offset + j];
                    // `getOutputMagnitude`: sqrt(re² + im²).
                    let magnitude = (bin.re * bin.re + bin.im * bin.im).sqrt();
                    sum += magnitude * k;
                }
                *value = sum;
            }
            if chroma.iter().any(|v| !v.is_finite()) {
                self.non_finite = true;
            }
            self.chromagram.push(chroma);
            self.next_frame += HOP_SIZE;
        }
        let keep_from = self.next_frame.min(available);
        if keep_from > self.ds_start + 65_536 {
            let drop = keep_from - self.ds_start;
            self.downsampled.drain(..drop);
            self.ds_start = keep_from;
        }
    }

    /// Ses bitti: sondaki `örnek mod kat` örnek atılır, kalan çıktılar sıfır dolguyla hesaplanır, ton bulunur.
    pub fn finish(mut self) -> Result<KeyFinderKey, KeyFinderError> {
        if self.non_finite {
            return Err(KeyFinderError::NonFiniteSample);
        }
        if !self.partial.is_empty() {
            return Err(KeyFinderError::PartialFrame);
        }
        // `preprocess`: `bufferExcess = sampleCount % downsampleFactor` artanı ayrılır; `finalChromagram`'da
        // süzülse de sonucu hiçbir yere eklenmez.
        let length = self.received - self.received % self.factor;
        self.filter_until(length, Some(length));
        self.analyse_frames(true);
        if self.non_finite {
            return Err(KeyFinderError::NonFiniteChroma);
        }
        // `collapseToOneHop`: her bant için Σ (değer / çerçeve sayısı), çerçeve sırasıyla.
        let hops = self.chromagram.len();
        let mut chroma = [0.0; BANDS];
        for frame in &self.chromagram {
            for (sum, v) in chroma.iter_mut().zip(frame) {
                *sum += v / hops as f64;
            }
        }
        let (scores, best) = classify(&chroma);
        Ok(KeyFinderKey {
            key: best.and_then(key_of_index),
            key_index: best.unwrap_or(KEYS) as u8,
            scores,
            chroma,
            hops,
            downsampled_rate: self.downsampled_rate,
        })
    }
}

/// Bütün sesin tonu (`keyOfAudio`): `samples` kanalları iç içe, `rate` örnekleme hızı.
pub fn estimate(
    samples: &[Sample],
    rate: u32,
    channels: usize,
) -> Result<KeyFinderKey, KeyFinderError> {
    let mut analyzer = KeyFinderAnalyzer::new(rate, channels)?;
    analyzer.push(samples);
    analyzer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// libKeyFinder'ın deneme yardımcısı (`tests/_testhelpers.cpp` `sine_wave`): açı `float` ile hesaplanır.
    fn sine_wave(index: u32, frequency: f32, rate: u32) -> f32 {
        let angle = f64::from(index as f32 * frequency / rate as f32) * 2.0 * PI;
        angle.sin() as f32
    }

    /// `keyfindertest.cpp` BasicUseCase: La–Do–Mi üçlüsü, 1 sn (float toplamı).
    fn a_minor_triad(rate: u32, seconds: u32) -> Vec<Sample> {
        (0..rate * seconds)
            .map(|i| {
                let i = i % rate;
                let mut s = 0.0f32;
                s += sine_wave(i, 440.0, rate);
                s += sine_wave(i, 523.2511, rate);
                s += sine_wave(i, 659.2551, rate);
                f64::from(s)
            })
            .collect()
    }

    /// Harmonikli akor dizisi (her akor `seconds_each` sn); notalar MIDI numarası.
    fn chord_signal(chords: &[&[i32]], rate: u32, seconds_each: f64) -> Vec<Sample> {
        let per = (seconds_each * f64::from(rate)) as usize;
        let mut out = Vec::with_capacity(per * chords.len());
        for chord in chords {
            for n in 0..per {
                let t = n as f64 / f64::from(rate);
                let mut s = 0.0;
                for &note in *chord {
                    let f = 440.0 * 2f64.powf(f64::from(note - 69) / 12.0);
                    for h in 1..=4 {
                        s += (2.0 * PI * f * f64::from(h) * t).sin() / f64::from(h * h);
                    }
                }
                out.push(0.1 * s);
            }
        }
        out
    }

    const C_MAJOR: &[&[i32]] = &[
        &[48, 60, 64, 67],
        &[53, 60, 65, 69],
        &[55, 59, 62, 67],
        &[48, 60, 64, 67],
    ];
    const A_MINOR: &[&[i32]] = &[
        &[45, 57, 60, 64],
        &[50, 57, 62, 65],
        &[52, 56, 59, 64],
        &[45, 57, 60, 64],
    ];

    #[test]
    fn varsayilan_suzgec_fisher_katsayilarina_uyar() {
        // `lowpassfiltertest.cpp` DefaultFilterMatchesFisherCoefficients (`ASSERT_FLOAT_EQ`: float'a yuvarlanmış
        // değerler 4 ULP içinde; burada göreli 10⁻⁶).
        #[allow(
            clippy::excessive_precision,
            reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
        )]
        let fisher: [f64; 81] = [
            -0.0022979864,
            -0.0014851155,
            -0.0005276345,
            0.0005287637,
            0.0016288105,
            0.0027066298,
            0.0036859262,
            0.0044820600,
            0.0050064517,
            0.0051734225,
            0.0049091760,
            0.0041622026,
            0.0029140060,
            0.0011887658,
            -0.0009395862,
            -0.0033443515,
            -0.0058483343,
            -0.0082321768,
            -0.0102489292,
            -0.0116443067,
            -0.0121813339,
            -0.0116673677,
            -0.0099809222,
            -0.0070953669,
            -0.0030964983,
            0.0018087642,
            0.0072947272,
            0.0129315999,
            0.0182126619,
            0.0225928091,
            0.0255360681,
            0.0265684688,
            0.0253317039,
            0.0216323992,
            0.0154816648,
            0.0071199603,
            -0.0029768131,
            -0.0141127078,
            -0.0254095608,
            -0.0358661777,
            -0.0444356705,
            -0.0501157252,
            -0.0520448654,
            -0.0495965416,
            -0.0424622921,
            -0.0307153754,
            -0.0148472270,
            0.0042291942,
            0.0252127139,
            0.0464845605,
            0.0662137647,
            0.0824916099,
            0.0934864451,
            0.0976077458,
            0.0936666466,
            0.0810194757,
            0.0596811993,
            0.0303971839,
            -0.0053357703,
            -0.0453047237,
            -0.0866737087,
            -0.1261316811,
            -0.1600878564,
            -0.1849028543,
            -0.1971406561,
            -0.1938239736,
            -0.1726744703,
            -0.1323195052,
            -0.0724487288,
            0.0060931437,
            0.1012868940,
            0.2099971950,
            0.3281078087,
            0.4507269541,
            0.5724509503,
            0.6876697384,
            0.7908945043,
            0.8770856432,
            0.9419588972,
            0.9822487143,
            0.9959106445,
        ];
        let (c, gain) = lpf_coefficients(44_100, 2000.0);
        assert_eq!(c.len(), 161);
        for (i, expected) in fisher.iter().enumerate() {
            assert!(
                (c[i] - expected).abs() <= 1e-6 * expected.abs() + 1e-9,
                "katsayı {i}: {} ≠ {expected}",
                c[i]
            );
            assert!((c[i] - c[160 - i]).abs() < 1e-15, "simetri {i}");
        }
        let sum: f64 = c.iter().sum();
        assert!((gain - sum).abs() < 1e-12);
    }

    #[test]
    fn la_do_mi_uclusu_la_minor() {
        // `keyfindertest.cpp` BasicUseCase.
        let key = estimate(&a_minor_triad(44_100, 1), 44_100, 1).expect("ton");
        assert_eq!(key.key, Some((9, true)));
        assert_eq!(key.key_index, 1, "A_MINOR");
        assert_eq!(key.downsampled_rate, 4410);
    }

    #[test]
    fn ilerleyen_kullanim_cerceve_sayisi() {
        // `keyfindertest.cpp` ProgressiveUseCase: 4 sessiz örnek + 10 × 1 sn → 441 004 örnek, 4'ü artan, seyreltilmiş
        // 44 100 örnek; 7 tam çerçeve + 4 dolgulu = 11.
        let mut samples = vec![0.0; 4];
        samples.extend(a_minor_triad(44_100, 10));
        let key = estimate(&samples, 44_100, 1).expect("ton");
        assert_eq!(key.hops, 11);
        assert_eq!(key.key, Some((9, true)));
    }

    /// 48 kHz stereo, 3 sn + 7 örnek (artan ve tek sayılı hız yolu): sol Re–Fa–La, sağ La–Do♯–Mi yarım genlikle.
    fn stereo_48k() -> Vec<Sample> {
        let rate = 48_000;
        (0..3 * rate + 7)
            .flat_map(|i| {
                let mut l = 0.0f32;
                l += sine_wave(i, 293.6648, rate);
                l += sine_wave(i, 349.2282, rate);
                l += sine_wave(i, 440.0, rate);
                let mut r = 0.0f32;
                r += sine_wave(i, 220.0, rate);
                r += sine_wave(i, 277.1826, rate);
                r += sine_wave(i, 329.6276, rate);
                r *= 0.5;
                [f64::from(l), f64::from(r)]
            })
            .collect()
    }

    fn assert_close(actual: f64, expected: f64, what: &str) {
        let rel = (actual - expected).abs() / expected.abs();
        assert!(
            rel < 1e-12,
            "{what}: {actual} ≠ {expected} (göreli {rel:e})"
        );
    }

    #[test]
    #[allow(
        clippy::excessive_precision,
        reason = "C++ sürücüsünün %.17g çıktısı aynen"
    )]
    fn libkeyfinder_ile_ayni_kroma_ve_benzerlik() {
        // C++ başvurusu: libKeyFinder 941e517 + FFTW 3.3.10, aynı örneklerle (libKeyFinder'ın `sine_wave`'iyle
        // üretilmiş float ses), `progressiveChromagram` + `finalChromagram` + `collapseToOneHop` ve
        // `ToneProfile::cosineSimilarity`; değerler sürücünün `%.17g` çıktısı. Fark yalnızca FFT yuvarlaması.
        let triad = estimate(&a_minor_triad(44_100, 1), 44_100, 1).expect("ton");
        assert_eq!(triad.hops, 2);
        for (i, expected) in [
            15.772310103768103,
            16.722972603844415,
            17.730495248220759,
            18.798036965149553,
        ]
        .iter()
        .enumerate()
        {
            assert_close(triad.chroma[i], *expected, &format!("üçlü bant {i}"));
        }

        #[allow(
            clippy::excessive_precision,
            reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
        )]
        const CHROMA: [(usize, f64); 8] = [
            (0, 26.138939632209876),
            (9, 45.476585139201944),
            (20, 99.198306225395413),
            (33, 15949.232135761014),
            (45, 36340.618864593751),
            (57, 351.12590701392946),
            (64, 344.31923315846819),
            (71, 438.02036791260093),
        ];
        #[allow(
            clippy::excessive_precision,
            reason = "libKeyFinder'in kaynağındaki ya da çıktısındaki yazım aynen korunur"
        )]
        const SCORES: [f64; KEYS] = [
            0.3998446023896704,
            0.37648127857736258,
            0.36051607208052777,
            0.33899059488407679,
            0.26554109997164804,
            0.35535193301673501,
            0.32207547522467012,
            0.27910658389237503,
            0.32187694715393111,
            0.3111564082037061,
            0.39099803085099255,
            0.41508054113539355,
            0.26625860477914504,
            0.310508796867079,
            0.33170344188602263,
            0.32666403386272591,
            0.39038463798371176,
            0.32197859810507545,
            0.29670903641332935,
            0.35233322914902943,
            0.32717823999398699,
            0.35506062507543079,
            0.2765113359313367,
            0.26860575187296987,
        ];
        let key = estimate(&stereo_48k(), 48_000, 2).expect("ton");
        assert_eq!(key.key_index, 11, "D_MINOR");
        assert_eq!(key.key, Some((2, true)));
        assert_eq!(key.hops, 4);
        assert_eq!(key.downsampled_rate, 4363);
        for (band, expected) in CHROMA {
            assert_close(key.chroma[band], expected, &format!("bant {band}"));
        }
        for (i, expected) in SCORES.iter().enumerate() {
            assert!((key.scores[i] - expected).abs() < 1e-12, "benzerlik {i}");
        }
    }

    #[test]
    fn sentetik_akorlarla_bilinen_ton() {
        let c = estimate(&chord_signal(C_MAJOR, 44_100, 2.0), 44_100, 1).expect("ton");
        assert_eq!(c.key, Some((0, false)), "Do majör");
        let a = estimate(&chord_signal(A_MINOR, 44_100, 2.0), 44_100, 1).expect("ton");
        assert_eq!(a.key, Some((9, true)), "la minör");
        assert!(c.margin() > 0.0 && a.margin() > 0.0);
    }

    #[test]
    fn farkli_orneklemede_ayni_ton() {
        for rate in [22_050, 32_000, 44_100, 48_000, 88_200, 96_000] {
            let key = estimate(&chord_signal(A_MINOR, rate, 2.0), rate, 1).expect("ton");
            assert_eq!(key.key, Some((9, true)), "{rate} Hz");
        }
        // Seyreltme katı ve yeni hız tamsayı bölmesidir (48 kHz: 24 000 / 2173,09 → 11, 48 000 / 11 = 4363).
        let key = estimate(&chord_signal(A_MINOR, 48_000, 1.0), 48_000, 1).expect("ton");
        assert_eq!(key.downsampled_rate, 4363);
    }

    #[test]
    fn stereo_kanallarin_ortalamasidir() {
        let mono = chord_signal(C_MAJOR, 44_100, 1.0);
        let stereo: Vec<Sample> = mono.iter().flat_map(|&s| [s * 1.5, s * 0.5]).collect();
        let a = estimate(&mono, 44_100, 1).expect("ton");
        let b = estimate(&stereo, 44_100, 2).expect("ton");
        assert_eq!(a.key, b.key);
        for (x, y) in a.chroma.iter().zip(&b.chroma) {
            assert!((x - y).abs() <= 1e-12 * x.abs().max(1.0));
        }
    }

    #[test]
    fn parca_parca_vermek_sonucu_degistirmez() {
        let samples: Vec<Sample> = chord_signal(A_MINOR, 44_100, 1.5)
            .iter()
            .flat_map(|&s| [s, -0.5 * s])
            .collect();
        let whole = estimate(&samples, 44_100, 2).expect("ton");
        // Tek sayılı (yarım kare bırakan) ve çok küçük parçalar dahil.
        for size in [1, 3, 7, 1001, 70_001] {
            let mut analyzer = KeyFinderAnalyzer::new(44_100, 2).expect("çözümleyici");
            for chunk in samples.chunks(size) {
                analyzer.push(chunk);
            }
            assert_eq!(analyzer.finish().expect("ton"), whole, "parça {size}");
        }
    }

    #[test]
    fn uzun_seste_parca_parca_vermek_sonucu_degistirmez() {
        // Seyreltilmiş bellek 65 536 örnekten sonra boşaltılır (44,1 kHz'te ≈ 15 sn); ≥ 25 sn bu dalı çalıştırır.
        let samples = chord_signal(C_MAJOR, 44_100, 6.5);
        let whole = estimate(&samples, 44_100, 1).expect("ton");
        for size in [4096, 44_100, 100_003] {
            let mut analyzer = KeyFinderAnalyzer::new(44_100, 1).expect("çözümleyici");
            for chunk in samples.chunks(size) {
                analyzer.push(chunk);
            }
            assert_eq!(analyzer.finish().expect("ton"), whole, "parça {size}");
        }
    }

    #[test]
    fn asiri_kanal_sayisi_hata_verir() {
        assert_eq!(
            KeyFinderAnalyzer::new(44_100, MAX_CHANNELS + 1).err(),
            Some(KeyFinderError::TooManyChannels(MAX_CHANNELS + 1))
        );
        assert_eq!(
            KeyFinderAnalyzer::new(44_100, 4_000_000_000_000).err(),
            Some(KeyFinderError::TooManyChannels(4_000_000_000_000))
        );
        assert!(KeyFinderAnalyzer::new(44_100, MAX_CHANNELS).is_ok());
    }

    #[test]
    fn sessizlik_ve_bos_ses() {
        let silent = estimate(&vec![0.0; 44_100], 44_100, 1).expect("ton");
        assert_eq!(silent.key, None);
        assert_eq!(silent.key_index, 24, "SILENCE");
        assert_eq!(silent.margin(), 0.0);
        let empty = estimate(&[], 44_100, 1).expect("ton");
        assert_eq!(empty.key, None);
        assert_eq!(empty.hops, 0);
    }

    #[test]
    fn kisa_giris_panik_vermez() {
        for n in [1, 9, 10, 11, 161, 4096, 16_383 * 10] {
            let samples = chord_signal(C_MAJOR, 44_100, 1.0);
            let take = n.min(samples.len());
            let key = estimate(&samples[..take], 44_100, 1).expect("ton");
            // Seyreltilmiş uzunluğun içinde başlayan her çerçeve: ⌈m / 4096⌉.
            let m = take / 10;
            assert_eq!(key.hops, m.div_ceil(HOP_SIZE), "{n} örnek");
        }
    }

    #[test]
    fn desteklenmeyen_girdi_hata_verir() {
        assert_eq!(
            KeyFinderAnalyzer::new(4000, 1).err(),
            Some(KeyFinderError::UnsupportedRate(4000))
        );
        assert_eq!(
            KeyFinderAnalyzer::new(44_100, 0).err(),
            Some(KeyFinderError::NoChannels)
        );
        assert_eq!(
            estimate(&[0.0, f64::NAN, 0.0], 44_100, 1),
            Err(KeyFinderError::NonFiniteSample)
        );
        assert_eq!(
            estimate(&[0.0, 0.0, 0.0], 44_100, 2),
            Err(KeyFinderError::PartialFrame)
        );
        // En düşük desteklenen hız (kat 1): yöntem çalışır.
        assert!(estimate(&chord_signal(A_MINOR, 8000, 1.0), 8000, 1).is_ok());
    }

    #[test]
    fn ton_sirasi_libkeyfinder_key_t() {
        assert_eq!(key_of_index(0), Some((9, false)), "A_MAJOR");
        assert_eq!(key_of_index(7), Some((0, true)), "C_MINOR");
        assert_eq!(key_of_index(23), Some((8, true)), "A_FLAT_MINOR");
        assert_eq!(key_of_index(24), None, "SILENCE");
    }

    #[test]
    fn frekanslar_esit_aralikli() {
        for (i, f) in FREQUENCIES.iter().enumerate() {
            let expected = 32.703_195_662_574_8 * 2f64.powf(i as f64 / 12.0);
            assert!((f - expected).abs() / expected < 1e-12, "bant {i}");
        }
    }
}
