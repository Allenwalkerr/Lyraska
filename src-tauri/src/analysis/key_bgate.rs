//! Ton tespiti, Essentia `KeyExtractor`'ın varsayılanı (profil `bgate`): saf Rust aktarımı.
//!
//! Ton v2 ölçümü (`docs/arastirma/ton-olcum/v2/SONUC.md`) bu yöntemi programın içindeki varsayılan
//! ton tespiti için önerdi: GiantSteps 68,0, GTZAN 69,2 (bugünkü [`super::key`] 46,5 / 50,8). Bu
//! modül yalnızca hesaptır; ürünün ton yoluna henüz bağlı değildir.
//!
//! **Kaynak:** Essentia (AGPL-3.0, Music Technology Group, UPF), `MTG/essentia` commit
//! `36ec3d929402` (PyPI `essentia 2.1b6.dev1389` bu commit'ten derlenir). AGPL-3.0, GPL-3.0 ile
//! birleştirilebilir (GPL-3.0 §13); `docs/LISANSLAR.md`. Hesap o kaynağın satır satır aktarımıdır;
//! her adımın yorumunda dosya ve satır yazar. Algoritmanın kendisi: Gómez 2006 (HPCP), Faraldo,
//! Jordà, Herrera 2017 ("A multi-profile method for key estimation in EDM", AES; `bgate` profili).
//!
//! Zincir (`src/algorithms/extractor/keyextractor.cpp` 61–80, ayarlar 96–135 ve
//! `keyextractor.h` 64–74):
//!
//! 1. 44,1 kHz tek kanal; 4096 örneklik çerçeveler, adım 4096, ilk çerçeve −2048'de başlar
//!    (`FrameCutter`, `startFromZero = false`).
//! 2. Hann penceresi, alanı 2'ye ölçeklenmiş (`Windowing`); genlik spektrumu (`Spectrum`).
//! 3. Tayf tepeleri: 25–3500 Hz, genliği > 0,0001, parabolle inceltilmiş, en güçlü 60 tanesi
//!    (`SpectralPeaks` → `PeakDetection`).
//! 4. Beyazlatma: tepenin genliği yerine spektrum zarfına göre düzeyi (`SpectralWhitening`).
//! 5. HPCP: 12 kutu, La = 440 Hz kutu 0, 4 harmonik, kosinüs ağırlık, pencere 1 yarım ton,
//!    normalleştirmesiz (`HPCP`).
//! 6. Çerçevelerin ortalaması, en büyüğe bölünür, 0,2'nin altı sıfırlanır (`Key` akış hâli).
//! 7. 24 tonun `bgate` profiliyle ilintisi; en yüksek ilinti ton, kendisi güvendir (`Key`).
//!
//! Essentia `float` ile hesaplar, burası `f64` ile: sonuç yuvarlama farkı kadar ayrılabilir.

use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::key::{MusicalKey, PITCH_CLASSES};
use crate::audio::Sample;

/// Yöntemin çalıştığı örnekleme hızı (Essentia `MonoLoader(sampleRate=44100)`, `KeyExtractor`
/// varsayılanı). Başka hızdaki ses önce bu hıza çevrilir.
pub const SAMPLE_RATE: u32 = 44_100;
/// Çerçeve ve adım (`keyextractor.h` 66–67).
const FRAME_SIZE: usize = 4096;
const HOP_SIZE: usize = 4096;
/// Çerçeveleme örtüşmesiz yazıldı: adım değişirse kod da değişmeli.
const _: () = assert!(HOP_SIZE == FRAME_SIZE);
/// Spektrum uzunluğu (`Spectrum`: N/2 + 1).
const SPECTRUM_SIZE: usize = FRAME_SIZE / 2 + 1;
/// Tepe ve HPCP frekans aralığı (`keyextractor.h` 69–70).
const MIN_FREQUENCY: f64 = 25.0;
const MAX_FREQUENCY: f64 = 3500.0;
/// Tepe eşiği ve en çok tepe (`keyextractor.h` 71–72).
const PEAK_THRESHOLD: f64 = 0.0001;
const MAX_PEAKS: usize = 60;
/// HPCP'nin La'sı (`keyextractor.h` 75) ve harmonik sayısı (`keyextractor.cpp` 113).
const REFERENCE_FREQUENCY: f64 = 440.0;
const HARMONICS: usize = 4;
/// `hpcp.cpp` 44: aynı perde sayılan harmoniklerin yakınlığı (yarım ton).
const HARMONIC_PRECISION: f64 = 0.00001;
/// Ortalama HPCP'de bunun altı sıfırlanır (`keyextractor.h` 76).
const PCP_THRESHOLD: f64 = 0.2;
/// `spectralwhitening.cpp` 40: zarfın frekans adımı (Hz).
const WHITENING_STEP: f64 = 100.0;
/// `essentiamath.h` 424–425: `lin2db`'nin sessizlik sınırı.
const SILENCE_CUTOFF: f64 = 1e-10;
const DB_SILENCE_CUTOFF: f64 = -100.0;

/// `key.cpp` 136–139: `bgate` profilleri, tonikten başlayarak 12 perde (majör, minör). Üçüncü
/// satır ("majmin") `useMajMin` kapalıyken kullanılmaz.
const BGATE_MAJOR: [f64; PITCH_CLASSES] = [
    1.00, 0.00, 0.42, 0.00, 0.53, 0.37, 0.00, 0.77, 0.00, 0.38, 0.21, 0.30,
];
const BGATE_MINOR: [f64; PITCH_CLASSES] = [
    1.00, 0.00, 0.36, 0.39, 0.00, 0.38, 0.00, 0.74, 0.27, 0.00, 0.42, 0.23,
];

/// Bulunan ton ve Essentia'nın verdiği ara değerler.
#[derive(Debug, Clone, PartialEq)]
pub struct BgateKey {
    /// Tonik perde sınıfı: 0 = Do (C), … 11 = Si (B).
    pub tonic: u8,
    pub minor: bool,
    /// Essentia'nın `strength`'i: kazanan tonun ilintisi (−1..1).
    pub strength: f64,
    /// En iyi majör ve en iyi minör tonun ilintisi (kip kararının ne kadar yakın olduğu).
    pub best_major: f64,
    pub best_minor: f64,
    /// İlintiye giren ortalama HPCP (en büyüğü 1, eşiğin altı 0); kutu 0 = La.
    pub pcp: [f64; PITCH_CLASSES],
    /// Ortalamaya giren çerçeve sayısı.
    pub frames: usize,
}

impl BgateKey {
    /// Programın ton türüne çevirir; güven `strength`'in kendisidir (0..1'e kırpılır).
    pub fn musical_key(&self) -> MusicalKey {
        MusicalKey::new(usize::from(self.tonic), self.minor, self.strength)
    }
}

/// Akan sesten ton: örnekler parça parça verilir, sonunda [`Self::finish`].
pub struct BgateAnalyzer {
    fft: Arc<dyn Fft<f64>>,
    window: Vec<f64>,
    frame: Vec<f64>,
    /// Çerçevedeki gerçek (dolgu olmayan) örnek sayısı.
    real_in_frame: usize,
    total: u64,
    buffer: Vec<Complex<f64>>,
    spectrum: Vec<f64>,
    peaks: Vec<Peak>,
    whitened: Vec<f64>,
    envelope: Envelope,
    harmonics: Vec<HarmonicPeak>,
    hpcp_sum: [f64; PITCH_CLASSES],
    frames: usize,
}

impl Default for BgateAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl BgateAnalyzer {
    pub fn new() -> Self {
        let mut analyzer = Self {
            fft: FftPlanner::new().plan_fft_forward(FRAME_SIZE),
            window: hann_normalized(FRAME_SIZE),
            frame: Vec::with_capacity(FRAME_SIZE),
            real_in_frame: 0,
            total: 0,
            buffer: vec![Complex::default(); FRAME_SIZE],
            spectrum: vec![0.0; SPECTRUM_SIZE],
            peaks: Vec::with_capacity(SPECTRUM_SIZE),
            whitened: Vec::with_capacity(MAX_PEAKS),
            envelope: Envelope::default(),
            harmonics: harmonic_table(HARMONICS),
            hpcp_sum: [0.0; PITCH_CLASSES],
            frames: 0,
        };
        analyzer.start_first_frame();
        analyzer
    }

    /// `framecutter.cpp` 164, 277–282: ilk çerçeve −(4096 + 1) / 2 = −2048'de başlar, baştaki
    /// yarısı sıfırdır.
    fn start_first_frame(&mut self) {
        self.frame.clear();
        self.frame.resize(FRAME_SIZE.div_ceil(2), 0.0);
    }

    /// 44,1 kHz tek kanal örnek ekler.
    pub fn push(&mut self, samples: &[Sample]) {
        let mut rest = samples;
        while !rest.is_empty() {
            let take = (FRAME_SIZE - self.frame.len()).min(rest.len());
            self.frame.extend_from_slice(&rest[..take]);
            self.real_in_frame += take;
            self.total += take as u64;
            rest = &rest[take..];
            if self.frame.len() == FRAME_SIZE {
                self.process_frame();
                // Adım çerçeve boyuna eşit (derleme anında denetlenir): sonraki çerçeve boş başlar.
                self.frame.clear();
                self.real_in_frame = 0;
            }
        }
    }

    /// Ses bitti: kalan çerçeve sıfırla doldurulup işlenir, ton bulunur. Ses boşsa ya da hiç
    /// tepe yoksa (sessizlik) `None` (Essentia boş seste hata verir, tepesiz seste "La minör,
    /// güven 0" der).
    pub fn finish(mut self) -> Option<BgateKey> {
        self.flush_tail();
        // `key.cpp` 660–669: çerçevelerin ortalaması (`meanFrames`), en büyüğe bölme
        // (`normalize`) ve eşik (`pcpGate`, 704–707).
        let mut pcp = self.mean_hpcp()?;
        for v in &mut pcp {
            if *v < PCP_THRESHOLD {
                *v = 0.0;
            }
        }
        // `key.cpp` 709–725 (`shiftPcp`): 12 kutuda kaydırma sıfırdır, yalnızca yeniden
        // normalleştirir (değişiklik yok).
        normalize_max(&mut pcp);
        let mut key = key_from_pcp(&pcp)?;
        key.frames = self.frames;
        Some(key)
    }

    /// `framecutter.cpp` 284–300, 357–360: başı sesin sonundan önceki son çerçeve sıfırla
    /// tamamlanır (başı sondaysa çerçeve yoktur).
    fn flush_tail(&mut self) {
        if self.real_in_frame > 0 {
            self.frame.resize(FRAME_SIZE, 0.0);
            self.process_frame();
            self.frame.clear();
            self.real_in_frame = 0;
        }
    }

    /// Çerçevelerin ortalama HPCP'si, en büyüğü 1 (eşikten önce); ses ya da çerçeve yoksa `None`.
    fn mean_hpcp(&self) -> Option<[f64; PITCH_CLASSES]> {
        if self.total == 0 || self.frames == 0 {
            return None;
        }
        let mut pcp = self.hpcp_sum.map(|v| v / self.frames as f64);
        normalize_max(&mut pcp);
        Some(pcp)
    }

    fn process_frame(&mut self) {
        // `framecutter.cpp` 364–380: sessiz çerçeveye (ortalama güç < 1e-10) Essentia −100 dB
        // gürültü ekler; o gürültünün tepeleri 0,0001 eşiğinin çok altındadır, HPCP'si sıfırdır.
        // Burada gürültü eklenmez, sonuç aynıdır (çerçeve yine sayılır).
        self.frames += 1;
        // `windowing.cpp` 103–118: sıfır evreli pencere çerçeveyi yarım döndürür; genlik
        // spektrumunu değiştirmez, burada döndürülmez.
        for ((dst, &x), &w) in self.buffer.iter_mut().zip(&self.frame).zip(&self.window) {
            *dst = Complex::new(x * w, 0.0);
        }
        self.fft.process(&mut self.buffer);
        for (m, c) in self.spectrum.iter_mut().zip(&self.buffer) {
            *m = c.norm();
        }
        detect_peaks(&self.spectrum, &mut self.peaks);
        whiten(
            &self.spectrum,
            &self.peaks,
            &mut self.envelope,
            &mut self.whitened,
        );
        let mut hpcp = [0.0; PITCH_CLASSES];
        for (peak, &magnitude) in self.peaks.iter().zip(&self.whitened) {
            // `hpcp.cpp` 246–258: yalnızca aralıktaki tepeler.
            if peak.frequency >= MIN_FREQUENCY && peak.frequency <= MAX_FREQUENCY {
                add_contribution(peak.frequency, magnitude, &self.harmonics, &mut hpcp);
            }
        }
        for (sum, v) in self.hpcp_sum.iter_mut().zip(hpcp) {
            *sum += v;
        }
    }
}

/// Bütün sesten ton (44,1 kHz tek kanal).
pub fn estimate(samples: &[Sample]) -> Option<BgateKey> {
    let mut analyzer = BgateAnalyzer::new();
    analyzer.push(samples);
    analyzer.finish()
}

/// `windowing.cpp` 158–163 (simetrik Hann) ve 238–255 (`normalize`: alanı 1, sonra 2 katı).
fn hann_normalized(size: usize) -> Vec<f64> {
    let denominator = size as f64 - 1.0;
    let mut window: Vec<f64> = (0..size)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / denominator).cos())
        .collect();
    let sum: f64 = window.iter().map(|w| w.abs()).sum();
    if sum != 0.0 {
        let scale = 2.0 / sum;
        for w in &mut window {
            *w *= scale;
        }
    }
    window
}

/// Bir tayf tepesi: frekans (Hz) ve genlik.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Peak {
    frequency: f64,
    magnitude: f64,
}

/// `peakdetection.cpp` 60–244 (`PeakDetection::compute`): aralık 0..22 050 Hz, `minPosition`
/// 25, `maxPosition` 3500, eşik 0,0001, parabolle inceltme, genliğe göre sıra, en çok 60 tepe
/// (`spectralpeaks.cpp` 44–52 ayarları). Çıktı genliğe göre azalan, eşitlikte frekansa göre artan.
fn detect_peaks(array: &[f64], peaks: &mut Vec<Peak>) {
    peaks.clear();
    let size = array.len();
    if size < 3 {
        return;
    }
    let range = f64::from(SAMPLE_RATE) / 2.0;
    let scale = range / (size - 1) as f64;
    // 80–89: alt sınırdan yukarı yuvarlanan ilk kutu; o kutu kendi sağından büyükse tepedir.
    let mut i = ((MIN_FREQUENCY / scale).ceil() as usize).min(size - 1);
    if i + 1 < size && array[i] > array[i + 1] && array[i] > PEAK_THRESHOLD {
        peaks.push(Peak {
            frequency: i as f64 * scale,
            magnitude: array[i],
        });
    }
    loop {
        // 92–100: inişi geç, sonra çıkışı.
        while i + 1 < size - 1 && array[i] >= array[i + 1] {
            i += 1;
        }
        while i + 1 < size - 1 && array[i] < array[i + 1] {
            i += 1;
        }
        // 102–106: düzlük.
        let mut j = i;
        while j + 1 < size - 1 && array[j] == array[j + 1] {
            j += 1;
        }
        // 108–138: düzlüğün sonunda iniş varsa tepe.
        if j + 1 < size - 1 && array[j + 1] < array[j] && array[j] > PEAK_THRESHOLD {
            let (bin, value) = if j != i {
                ((i + j) as f64 * 0.5, array[i])
            } else {
                interpolate(array[j - 1], array[j], array[j + 1], j)
            };
            let frequency = bin * scale;
            if frequency > MAX_FREQUENCY {
                break;
            }
            peaks.push(Peak {
                frequency,
                magnitude: value,
            });
        }
        // 141–159: döngü sonu; sondan bir önceki kutu ayrıca denetlenir.
        i = j;
        if i + 1 >= size - 1 {
            if i == size - 2
                && array[i - 1] < array[i]
                && array[i + 1] < array[i]
                && array[i] > PEAK_THRESHOLD
            {
                let (bin, value) = interpolate(array[i - 1], array[i], array[i + 1], j);
                peaks.push(Peak {
                    frequency: bin * scale,
                    magnitude: value,
                });
            }
            break;
        }
    }
    // 162–168: üst sınır son kutudaysa son kutu da tepe olabilir (3500 Hz'te hiç olmaz).
    let position = MAX_FREQUENCY / scale;
    if ((size - 2) as f64) < position
        && position <= (size - 1) as f64
        && array[size - 1] > array[size - 2]
        && array[size - 1] > PEAK_THRESHOLD
    {
        peaks.push(Peak {
            frequency: (size - 1) as f64 * scale,
            magnitude: array[size - 1],
        });
    }
    // 216–231: genliğe göre azalan, eşit genlikte küçük frekans önce; 234–243: ilk 60.
    peaks.sort_by(|a, b| {
        b.magnitude
            .total_cmp(&a.magnitude)
            .then(a.frequency.total_cmp(&b.frequency))
    });
    peaks.truncate(MAX_PEAKS);
}

/// `peakdetection.cpp` 271–275: üç kutudan parabol (doğrusal genlikte; kaynağın yorumu dB der,
/// kod doğrusal genlikle hesaplar). Döner: (kesirli kutu, genlik).
fn interpolate(left: f64, middle: f64, right: f64, bin: usize) -> (f64, f64) {
    let delta = 0.5 * ((left - right) / (left - 2.0 * middle + right));
    (bin as f64 + delta, middle - 0.25 * (left - right) * delta)
}

/// `essentiamath.h` 544–546.
fn lin2db(value: f64) -> f64 {
    if value < SILENCE_CUTOFF {
        DB_SILENCE_CUTOFF
    } else {
        10.0 * value.log10()
    }
}

/// `essentiamath.h` 552–554.
fn db2lin(value: f64) -> f64 {
    10f64.powf(value / 10.0)
}

/// Beyazlatmanın zarfı: 0, 100, … 4200 Hz'te dB değerleri (`bpfutil.h` `BPF`).
#[derive(Debug, Default)]
struct Envelope {
    x: Vec<f64>,
    y: Vec<f64>,
}

impl Envelope {
    /// `bpfutil.h` 64–80 (`BPF::operator()`): parçalı doğrusal; `x` ilk noktanın altındaysa ilk, son
    /// noktanın üstündeyse son nokta (Essentia orada hata verir; aralık dışı frekans gelmez).
    fn at(&self, x: f64) -> f64 {
        let last = self.x.len().saturating_sub(1);
        if last == 0 {
            return self.y.first().copied().unwrap_or(0.0);
        }
        let mut j = 0;
        while j + 1 < last && x > self.x[j + 1] {
            j += 1;
        }
        let slope = (self.y[j + 1] - self.y[j]) / (self.x[j + 1] - self.x[j]);
        (x - self.x[j]) * slope + self.y[j]
    }
}

/// `spectralwhitening.cpp` 47–162 (`SpectralWhitening::compute`; `maxFrequency` 3500 × 1,2).
/// Her tepenin yeni genliği, tepenin spektrum zarfına göre düzeyidir.
fn whiten(spectrum: &[f64], peaks: &[Peak], envelope: &mut Envelope, out: &mut Vec<f64>) {
    out.clear();
    if peaks.is_empty() {
        return;
    }
    let max_freq = MAX_FREQUENCY * 1.2;
    let spectral_range = f64::from(SAMPLE_RATE) / 2.0;
    // 67–69: tepelerin dB'si. (72–77'deki en güçlü tepe yalnızca 145–146. satırlardaki etkisiz atamada
    // kullanılır; aktarılmadı.)
    let amps_db: Vec<f64> = peaks.iter().map(|p| 2.0 * lin2db(p.magnitude)).collect();
    // 80–118: zarf, 100 Hz adımlarla, her noktada kaydırılmış üçgenle ağırlıklı ortalama.
    envelope.x.clear();
    envelope.y.clear();
    let spec_size = spectrum.len() as i64;
    let mut step = 0u32;
    loop {
        let freq = f64::from(step) * WHITENING_STEP;
        if freq > max_freq || freq > spectral_range {
            break;
        }
        step += 1;
        let bf = freq - (freq * 0.34).max(50.0);
        let ef = freq + (freq * 0.58).max(50.0);
        // C++ `int()` sıfıra doğru keser (`as` da öyle).
        let mut b = (bf / spectral_range * (spec_size as f64 - 1.0) + 0.5) as i64;
        let mut e = (ef / spectral_range * (spec_size as f64 - 1.0) + 0.5) as i64;
        b = b.max(0).min(spec_size - 1);
        e = e.max(b + 1).min(spec_size);
        let c = b as f64 / 2.0 + e as f64 / 2.0;
        let half = e as f64 - c;
        let mut n = 0.0;
        let mut wavg = 0.0;
        for i in b..e {
            let mut weight = 1.0 - (i as f64 - c).abs() / half;
            weight *= weight;
            weight *= weight;
            let energy = spectrum[i as usize] * spectrum[i as usize];
            weight *= energy;
            wavg += energy * weight;
            n += weight;
        }
        if n != 0.0 {
            wavg /= n;
        }
        envelope.x.push(freq);
        envelope.y.push(wavg);
    }
    // 120–126: son nokta bir öncekine eşitlenir; zarf dB'ye çevrilir.
    let points = envelope.y.len();
    if points >= 2 {
        envelope.y[points - 1] = envelope.y[points - 2];
    }
    for y in &mut envelope.y {
        *y = 2.0 * lin2db(y.sqrt());
    }
    // 131–155: tepenin zarfa göre düzeyi. Kaynakta 145–146. satırlardaki atama hemen ardından
    // üzerine yazıldığı için etkisizdir; aktarılmadı.
    for (peak, &amp) in peaks.iter().zip(&amps_db) {
        let freq = peak.frequency;
        let white = if freq > max_freq - WHITENING_STEP {
            amp
        } else {
            let env = envelope.at(freq);
            let level = if amp > env {
                0.0
            } else if amp > env - 30.0 {
                amp - env
            } else {
                -200.0
            };
            level - 20.0 * freq / 4000.0
        };
        // 158–161: doğrusala dönüş (dB'nin yarısı: genlik).
        out.push(db2lin(white / 2.0));
    }
}

/// HPCP'de bir harmonik: tonikten uzaklığı (yarım ton, 0..12) ve ağırlığı.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HarmonicPeak {
    semitone: f64,
    strength: f64,
}

/// `hpcp.cpp` 107–135 (`initHarmonicContributionTable`).
fn harmonic_table(harmonics: usize) -> Vec<HarmonicPeak> {
    let mut table: Vec<HarmonicPeak> = Vec::new();
    for i in 0..=harmonics {
        let mut semitone = 12.0 * (i as f64 + 1.0).log2();
        let octave_weight = (semitone / 12.0 * 0.5).max(1.0);
        while semitone >= 12.0 - HARMONIC_PRECISION {
            semitone -= 12.0;
        }
        match table.iter_mut().find(|p| {
            p.semitone > semitone - HARMONIC_PRECISION && p.semitone < semitone + HARMONIC_PRECISION
        }) {
            Some(p) => p.strength += 1.0 / octave_weight,
            None => table.push(HarmonicPeak {
                semitone,
                strength: 1.0 / octave_weight,
            }),
        }
    }
    table
}

/// `hpcp.cpp` 200–218 (`addContribution`) ve 139–176 (`addContributionWithWeight`, kosinüs
/// ağırlık, pencere 1 yarım ton, 12 kutu: kutu başına bir yarım ton).
fn add_contribution(
    freq: f64,
    magnitude: f64,
    harmonics: &[HarmonicPeak],
    hpcp: &mut [f64; PITCH_CLASSES],
) {
    let size = PITCH_CLASSES as i64;
    let resolution = 1.0;
    let window = 1.0;
    for harmonic in harmonics {
        let f = freq * 2f64.powf(-harmonic.semitone / 12.0);
        let weight_h = harmonic.strength;
        let bin = (f / REFERENCE_FREQUENCY).log2() * PITCH_CLASSES as f64;
        let left = (bin - resolution * window / 2.0).ceil() as i64;
        let right = (bin + resolution * window / 2.0).floor() as i64;
        for i in left..=right {
            let distance = (bin - i as f64).abs() / resolution;
            let weight = (std::f64::consts::PI * distance / window).cos();
            let wrapped = i.rem_euclid(size) as usize;
            hpcp[wrapped] += weight * (magnitude * magnitude) * weight_h * weight_h;
        }
    }
}

/// `essentiamath.h` 842–852: en büyük öğeye bölme (en büyük 0 ise dokunmaz).
fn normalize_max(values: &mut [f64; PITCH_CLASSES]) {
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if max != 0.0 {
        for v in values.iter_mut() {
            *v /= max;
        }
    }
}

/// `key.cpp` 447–500 (`resize`, 12 kutuda ara değer yok): profilin ortalaması ve kare sapmaların
/// toplamının kökü (Essentia bu "std"yi uzunluğa bölmez).
fn mean_and_spread(values: &[f64; PITCH_CLASSES]) -> (f64, f64) {
    let mean = values.iter().sum::<f64>() / PITCH_CLASSES as f64;
    let spread = values
        .iter()
        .map(|v| (v - mean) * (v - mean))
        .sum::<f64>()
        .sqrt();
    (mean, spread)
}

/// `key.cpp` 506–531 (`correlation`): profil `shift` kutu kaydırılarak ilinti.
fn correlation(
    pcp: &[f64; PITCH_CLASSES],
    pcp_stats: (f64, f64),
    profile: &[f64; PITCH_CLASSES],
    profile_stats: (f64, f64),
    shift: usize,
) -> f64 {
    let (mean1, std1) = pcp_stats;
    let (mean2, std2) = profile_stats;
    if std1 == 0.0 || std2 == 0.0 {
        return 0.0;
    }
    let mut r = 0.0;
    for (i, &v) in pcp.iter().enumerate() {
        let index = (i + PITCH_CLASSES - shift) % PITCH_CLASSES;
        r += (v - mean1) * (profile[index] - mean2);
    }
    r / (std1 * std2)
}

/// `key.cpp` 285–443 (`Key::compute`, `usePolyphony` kapalı, `useMajMin` kapalı): 24 tonun
/// ilintisi, en büyüğü ton. Sessizlikte (bütün kutular 0) `None`.
fn key_from_pcp(pcp: &[f64; PITCH_CLASSES]) -> Option<BgateKey> {
    if pcp.iter().all(|&v| v == 0.0) {
        return None;
    }
    let pcp_stats = mean_and_spread(pcp);
    let major_stats = mean_and_spread(&BGATE_MAJOR);
    let minor_stats = mean_and_spread(&BGATE_MINOR);
    // 329–362: kaydırma sırasıyla en büyük (ilk en büyük kalır).
    let (mut max_major, mut index_major) = (-1.0, None);
    let (mut max_minor, mut index_minor) = (-1.0, None);
    for shift in 0..PITCH_CLASSES {
        let major = correlation(pcp, pcp_stats, &BGATE_MAJOR, major_stats, shift);
        if major > max_major {
            max_major = major;
            index_major = Some(shift);
        }
        let minor = correlation(pcp, pcp_stats, &BGATE_MINOR, minor_stats, shift);
        if minor > max_minor {
            max_minor = minor;
            index_minor = Some(shift);
        }
    }
    // 371–390: majör yalnızca kesin büyükse; eşitlikte minör (`maxOther` = −1).
    let (index, minor, strength) = if max_major > max_minor {
        (index_major?, false, max_major)
    } else {
        (index_minor?, true, max_minor)
    };
    // 82, 423: kutu 0 La (A); Do = 0 düzenine: +9.
    let tonic = ((index + 9) % PITCH_CLASSES) as u8;
    Some(BgateKey {
        tonic,
        minor,
        strength,
        best_major: max_major,
        best_minor: max_minor,
        pcp: *pcp,
        frames: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Başvuru betiğindeki (`docs/arastirma/ton-olcum/v2/bgate/ref_sentetik.py`) sentetik akor dizisi:
    /// her nota 4 harmonikli (genlik 0,2 / h), evre 0,3·k + 0,7·h, `n` bütün dizide sayılır.
    fn chord_signal(chords: &[&[i32]], seconds_each: f64) -> Vec<f64> {
        let each = (seconds_each * f64::from(SAMPLE_RATE)) as usize;
        let mut out = Vec::with_capacity(each * chords.len());
        for (ci, notes) in chords.iter().enumerate() {
            for local in 0..each {
                let n = (ci * each + local) as f64;
                let mut x = 0.0;
                for (k, &midi) in notes.iter().enumerate() {
                    let f = 440.0 * 2f64.powf(f64::from(midi - 69) / 12.0);
                    for h in 1..=4 {
                        let h = f64::from(h);
                        x += 0.2 / h
                            * (2.0 * std::f64::consts::PI * f * h * n / f64::from(SAMPLE_RATE)
                                + 0.3 * k as f64
                                + 0.7 * h)
                                .sin();
                    }
                }
                out.push(x);
            }
        }
        out
    }

    /// Başvuru betiğindeki tohumlu gürültü (LCG, `lcg_noise`).
    fn lcg_noise(n: usize, seed: u64, level: f64) -> Vec<f64> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((x >> 11) as f64 / 2f64.powi(53) * 2.0 - 1.0) * level
            })
            .collect()
    }

    /// Başvuru betiğindeki zor karışım (`hard_signal`): 14 notalı iki akor, 8 harmonik (3490 Hz'e
    /// kadar), her kısmi sesin %3 kaymış 0,02 katı eşi ve gürültü. Çerçevede 60 tepe sınırına
    /// ulaşır; 25–40 Hz ve 3–3,5 kHz'te bileşen, zarfın 30–40 dB altında zayıf tepeler, eşik
    /// civarında gürültü tepeleri vardır.
    const HARD_NOTES: [[i32; 14]; 2] = [
        [21, 26, 33, 45, 52, 57, 64, 69, 76, 81, 88, 93, 100, 104],
        [23, 30, 38, 50, 54, 62, 66, 74, 78, 86, 90, 98, 102, 103],
    ];

    fn hard_signal(seconds_each: f64) -> Vec<f64> {
        let each = (seconds_each * f64::from(SAMPLE_RATE)) as usize;
        let rate = f64::from(SAMPLE_RATE);
        let tau = 2.0 * std::f64::consts::PI;
        let mut out = vec![0.0; each * HARD_NOTES.len()];
        for (ci, notes) in HARD_NOTES.iter().enumerate() {
            for (k, &midi) in notes.iter().enumerate() {
                let f = 440.0 * 2f64.powf(f64::from(midi - 69) / 12.0);
                for h in 1..=8 {
                    let h = f64::from(h);
                    if f * h > 3490.0 {
                        break;
                    }
                    let a = 0.05 / h;
                    for local in 0..each {
                        let n = (ci * each + local) as f64;
                        out[ci * each + local] += a
                            * (tau * f * h * n / rate + 0.37 * k as f64 + 0.11 * h).sin()
                            + 0.02 * a * (tau * f * h * 1.03 * n / rate + 0.5 * h).sin();
                    }
                }
            }
        }
        let noise = lcg_noise(out.len(), 20_261_113, 0.01);
        for (x, e) in out.iter_mut().zip(noise) {
            *x += e;
        }
        out
    }

    /// Başvuru sinyali: akor dizisi ya da zor karışım.
    enum Signal {
        Chords(&'static [&'static [i32]], f64),
        Hard(f64),
    }

    impl Signal {
        fn samples(&self) -> Vec<f64> {
            match *self {
                Signal::Chords(chords, seconds) => chord_signal(chords, seconds),
                Signal::Hard(seconds) => hard_signal(seconds),
            }
        }
    }

    /// Resmî Essentia'nın (2.1b6.dev1389) aynı sinyallerde verdiği: `KeyExtractor()` tonu ve
    /// güveni, standart zincirin çerçeve sayısı ve en büyüğe bölünmüş ortalama HPCP'si (eşiksiz;
    /// kutu 0 La). Sinyal Essentia'ya `float32` verildi.
    struct Reference {
        signal: Signal,
        tonic: u8,
        minor: bool,
        strength: f64,
        frames: usize,
        pcp: [f64; PITCH_CLASSES],
    }

    const REFERENCES: [Reference; 4] = [
        Reference {
            signal: Signal::Chords(&[&[60, 64, 67, 72]], 3.0),
            tonic: 0,
            minor: false,
            strength: 0.847_893_893_718_719_5,
            frames: 33,
            pcp: [
                0.066_786_929_965_019_23,
                0.007_187_517_359_852_791,
                0.061_465_468_257_665_634,
                1.0,
                2.243_127_062_516_716e-26,
                0.098_237_827_420_234_68,
                0.039_147_123_694_419_86,
                0.607_730_448_246_002_2,
                0.099_255_576_729_774_48,
                0.0,
                0.538_497_209_548_950_2,
                0.068_779_751_658_439_64,
            ],
        },
        Reference {
            signal: Signal::Chords(
                &[&[57, 60, 64], &[62, 65, 69], &[64, 68, 71], &[57, 60, 64]],
                1.25,
            ),
            tonic: 9,
            minor: true,
            strength: 0.923_557_460_308_075,
            frames: 55,
            pcp: [
                1.0,
                0.061_011_098_325_252_53,
                0.352_363_884_449_005_1,
                0.783_727_407_455_444_3,
                0.043_761_428_445_577_62,
                0.399_087_458_848_953_25,
                0.065_002_374_351_024_63,
                0.944_993_734_359_741_2,
                0.398_864_567_279_815_7,
                0.039_835_821_837_186_81,
                0.227_345_332_503_318_8,
                0.280_887_454_748_153_7,
            ],
        },
        Reference {
            signal: Signal::Chords(&[&[66, 70, 73]], 0.07),
            tonic: 6,
            minor: false,
            strength: 0.829_568_982_124_328_6,
            frames: 2,
            pcp: [
                0.065_471_522_510_051_73,
                0.899_398_863_315_582_3,
                0.094_004_996_120_929_72,
                0.0,
                0.918_266_892_433_166_5,
                0.061_654_858_291_149_14,
                0.096_362_695_097_923_28,
                0.010_186_430_998_146_534,
                0.370_864_599_943_161,
                1.0,
                0.0,
                0.147_650_465_369_224_55,
            ],
        },
        Reference {
            signal: Signal::Hard(2.0),
            tonic: 2,
            minor: false,
            strength: 0.8441745638847351,
            frames: 44,
            pcp: [
                1.0,
                0.06747927516698837,
                0.10737103223800659,
                0.3228130638599396,
                0.06499092280864716,
                0.8659154176712036,
                0.10615432262420654,
                0.5995381474494934,
                0.1145784854888916,
                0.6251369714736938,
                0.13076481223106384,
                0.13287533819675446,
            ],
        },
    ];

    #[test]
    fn essentia_ile_ayni_ton_guven_ve_hpcp() {
        for (i, r) in REFERENCES.iter().enumerate() {
            let samples = r.signal.samples();
            // Eşikten önceki ortalama HPCP: küçük kutular da (eşiğin altı) Essentia'nınkiyle aynı.
            let mut analyzer = BgateAnalyzer::new();
            analyzer.push(&samples);
            analyzer.flush_tail();
            let Some(mean) = analyzer.mean_hpcp() else {
                unreachable!("{i}: HPCP yok");
            };
            for (bin, (&got, &want)) in mean.iter().zip(&r.pcp).enumerate() {
                assert!(
                    (got - want).abs() < HPCP_TOLERANCE,
                    "{i}, kutu {bin}: {got} ≠ {want}"
                );
            }
            let Some(key) = estimate(&samples) else {
                unreachable!("{i}: ton yok");
            };
            assert_eq!((key.tonic, key.minor), (r.tonic, r.minor), "{i}");
            assert_eq!(key.frames, r.frames, "{i}");
            assert!(
                (key.strength - r.strength).abs() < 1e-5,
                "{i}: güven {} ≠ {}",
                key.strength,
                r.strength
            );
            for (bin, (&got, &want)) in key.pcp.iter().zip(&r.pcp).enumerate() {
                let want = if want < PCP_THRESHOLD { 0.0 } else { want };
                assert!((got - want).abs() < 1e-5, "{i}, kutu {bin}: {got} ≠ {want}");
            }
        }
    }

    /// Eşik öncesi HPCP'de Essentia (`float`) ile fark sınırı.
    const HPCP_TOLERANCE: f64 = 1e-5;

    #[test]
    fn parca_parca_vermek_sonucu_degistirmez() {
        let x = REFERENCES[3].signal.samples();
        let whole = estimate(&x);
        let mut analyzer = BgateAnalyzer::new();
        for chunk in x.chunks(1234) {
            analyzer.push(chunk);
        }
        assert_eq!(analyzer.finish(), whole);
    }

    #[test]
    fn cerceve_sayisi_essentia_frame_cutter_gibi() {
        // İlk çerçeve −2048'de başlar; başı sesin sonundan önce olan her çerçeve sayılır.
        let tone = |n: usize| -> Vec<f64> {
            (0..n)
                .map(|i| 0.5 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / 44_100.0).sin())
                .collect()
        };
        for (n, frames) in [
            (500, 1),
            (2048, 1),
            (2049, 2),
            (6144, 2),
            (6145, 3),
            (132_300, 33),
        ] {
            let key = estimate(&tone(n));
            assert_eq!(key.map(|k| k.frames), Some(frames), "{n} örnek");
        }
    }

    #[test]
    fn bos_ve_sessiz_seste_ton_yok() {
        assert_eq!(estimate(&[]), None);
        assert_eq!(estimate(&vec![0.0; 44_100]), None);
        // Essentia'nın sessiz çerçeveye eklediği −100 dB gürültü düzeyinde ses: tepe yok.
        let quiet: Vec<f64> = (0..44_100)
            .map(|i| 1e-6 * (i as f64 * 0.37).sin())
            .collect();
        assert_eq!(estimate(&quiet), None);
    }

    #[test]
    fn pencere_alani_iki_ve_simetrik() {
        let w = hann_normalized(FRAME_SIZE);
        assert!((w.iter().sum::<f64>() - 2.0).abs() < 1e-12);
        assert_eq!(w[0], 0.0);
        for i in 0..FRAME_SIZE / 2 {
            assert!((w[i] - w[FRAME_SIZE - 1 - i]).abs() < 1e-15);
        }
    }

    #[test]
    fn harmonik_tablosu_hpcp_cpp_gibi() {
        // 1., 2. ve 4. harmonik aynı perde (ağırlık 1 + 1 + 1), 3. harmonik beşli (19,02 − 12),
        // 5. harmonik büyük üçlü (27,86 − 24; ağırlık 1 / 1,16).
        let table = harmonic_table(4);
        assert_eq!(table.len(), 3);
        assert!(table[0].semitone.abs() < 1e-12 && (table[0].strength - 3.0).abs() < 1e-12);
        assert!((table[1].semitone - (12.0 * 3f64.log2() - 12.0)).abs() < 1e-12);
        assert!((table[1].strength - 1.0).abs() < 1e-12);
        let fifth = 12.0 * 5f64.log2();
        assert!((table[2].semitone - (fifth - 24.0)).abs() < 1e-12);
        assert!((table[2].strength - 1.0 / (fifth / 24.0)).abs() < 1e-12);
    }

    #[test]
    fn tepeler_genlige_gore_ve_aralikta() {
        let mut spectrum = vec![0.0; SPECTRUM_SIZE];
        let scale = 22_050.0 / (SPECTRUM_SIZE - 1) as f64;
        // 100. kutuda tek tepe (tam ortada: inceltme kaydırmaz), 200–201'de düzlük, 2 kutuda
        // (21,5 Hz: aralık dışı), 400. kutuda (4306 Hz: aralık dışı).
        for (bin, value) in [(99, 0.5), (100, 1.0), (101, 0.5), (200, 0.3), (201, 0.3)] {
            spectrum[bin] = value;
        }
        spectrum[2] = 2.0;
        spectrum[400] = 2.0;
        let mut peaks = Vec::new();
        detect_peaks(&spectrum, &mut peaks);
        assert_eq!(peaks.len(), 2);
        assert!((peaks[0].frequency - 100.0 * scale).abs() < 1e-9);
        assert!((peaks[0].magnitude - 1.0).abs() < 1e-12);
        assert!((peaks[1].frequency - 200.5 * scale).abs() < 1e-9);
        assert!((peaks[1].magnitude - 0.3).abs() < 1e-12);
        // Eşik altındaki tepe sayılmaz; en çok 60 tepe kalır.
        let mut many = vec![0.0; SPECTRUM_SIZE];
        for k in 0..100 {
            many[10 + 3 * k] = 0.001 + k as f64 * 1e-5;
        }
        many[500] = 0.000_05;
        detect_peaks(&many, &mut peaks);
        assert_eq!(peaks.len(), MAX_PEAKS);
        assert!(peaks.windows(2).all(|p| p[0].magnitude >= p[1].magnitude));
        assert!(peaks.iter().all(|p| p.frequency <= MAX_FREQUENCY));
    }

    #[test]
    fn programin_ton_turune_cevrilir() {
        let x = REFERENCES[1].signal.samples();
        let Some(key) = estimate(&x) else {
            unreachable!("ton yok");
        };
        let musical = key.musical_key();
        // La minör: Camelot 8A.
        assert_eq!((musical.tonic, musical.minor), (9, true));
        assert_eq!(musical.camelot_code(), "8A");
        assert!((f64::from(musical.confidence) - key.strength).abs() < 1e-6);
    }
}
