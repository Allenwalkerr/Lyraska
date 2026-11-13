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

use super::key::{MusicalKey, KEY_CONFIDENCE_MIN, PITCH_CLASSES};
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

/// Bgate'in güveni (`strength`) ürünün gösterme eşiğine ([`KEY_CONFIDENCE_MIN`] = 0,35) bu `strength`'te taşınır.
/// Ton v2'nin kalibrasyon kuralı GiantSteps'te bu eşiği seçti (hedef MIREX 74,6, kapsama ≥ %20, 5 katlı dış örnek
/// "eşik önerilir"; `docs/arastirma/ton-olcum/v2/BGATE-URUN.md`). `key_net`'in `PROBABILITY_GATE`'inin karşılığı.
pub const STRENGTH_GATE: f64 = 0.85;

/// Bgate'in `strength`'inden ürünün güven ölçeğine ([`key_from_pcp`]'nin `strength`'i → [`MusicalKey::confidence`]).
/// `strength ≤ gate` doğrusal 0..0,35; üstü doğrusal 0,35..1 ([`super::key_net::confidence`] ile aynı biçim, farklı
/// eşik). Böylece bir bgate tonu ürünün eşiğini (`is_confident`) ancak `strength ≥ 0,85` iken geçer.
pub fn confidence(strength: f64) -> f64 {
    let s = strength.clamp(0.0, 1.0);
    let gate = f64::from(KEY_CONFIDENCE_MIN);
    if s <= STRENGTH_GATE {
        s * gate / STRENGTH_GATE
    } else {
        gate + (s - STRENGTH_GATE) * (1.0 - gate) / (1.0 - STRENGTH_GATE)
    }
}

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
    /// Programın ton türüne çevirir; güven `strength`'ten ürünün ölçeğine eşlenir ([`confidence`]).
    pub fn musical_key(&self) -> MusicalKey {
        MusicalKey::new(
            usize::from(self.tonic),
            self.minor,
            confidence(self.strength),
        )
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

/// `key.cpp` 371–385: majör yalnızca ilintisi kesin büyükse; eşitlikte minör (`maxOther` = −1).
fn prefers_major(max_major: f64, max_minor: f64) -> bool {
    max_major > max_minor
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
    let (index, minor, strength) = if prefers_major(max_major, max_minor) {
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

    /// `ref_birim.py`'nin elle kurduğu spektrum: her tepe (b−1, b, b+1) = (0,25·v, v, 0,5·v),
    /// değerler `float32`'de tam.
    fn peak_spectrum(bins: &[usize], values: &[f64]) -> Vec<f64> {
        let mut s = vec![0.0f64; SPECTRUM_SIZE];
        for (&b, &v) in bins.iter().zip(values) {
            let v = f64::from(v as f32);
            s[b - 1] = s[b - 1].max(f64::from(0.25f32 * v as f32));
            s[b] = v;
            s[b + 1] = s[b + 1].max(f64::from(0.5f32 * v as f32));
        }
        s
    }

    /// Essentia `SpectralPeaks` (KeyExtractor ayarları) aynı spektrumda: (kutular, değerler,
    /// bulunan frekanslar, genlikler). A: 58 tepe; 32 Hz'te, 3–3,5 kHz'te ve eşik 0,0001–0,001
    /// arasında tepeler. B: 62 tepe; sıralamanın 60. ve 61.'si eşit genlikte (küçük frekans kalır).
    type PeakCase = (
        &'static [usize],
        &'static [f64],
        &'static [f64],
        &'static [f64],
    );
    const PEAK_CASES: [PeakCase; 2] = [
        (
            &[
                3, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100,
                105, 110, 115, 120, 125, 130, 135, 140, 145, 150, 155, 160, 165, 170, 175, 180,
                185, 190, 195, 200, 205, 210, 215, 220, 225, 230, 235, 240, 245, 250, 255, 260,
                265, 280, 290, 300, 310, 324,
            ],
            &[
                0.5,
                0.25,
                0.1666666716337204,
                0.125,
                0.10000000149011612,
                0.0003000000142492354,
                0.0714285746216774,
                0.0625,
                0.0555555559694767,
                0.05000000074505806,
                0.04545454680919647,
                0.0416666679084301,
                0.03846153989434242,
                0.0357142873108387,
                0.03333333507180214,
                0.03125,
                0.029411764815449715,
                0.02777777798473835,
                0.02631578966975212,
                0.02500000037252903,
                0.0005000000237487257,
                0.022727273404598236,
                0.021739130839705467,
                0.02083333395421505,
                0.019999999552965164,
                0.01923076994717121,
                0.018518518656492233,
                0.01785714365541935,
                0.017241379246115685,
                0.01666666753590107,
                0.016129031777381897,
                0.015625,
                0.01515151560306549,
                0.014705882407724857,
                0.014285714365541935,
                0.013888888992369175,
                0.013513513840734959,
                0.01315789483487606,
                0.012820512987673283,
                0.012500000186264515,
                0.012195121496915817,
                0.011904762126505375,
                0.011627906933426857,
                0.011363636702299118,
                0.011111111380159855,
                0.010869565419852734,
                0.010638297535479069,
                0.010416666977107525,
                0.010204081423580647,
                0.009999999776482582,
                0.009803921915590763,
                0.009615384973585606,
                0.009433962404727936,
                0.009259259328246117,
                0.00909090880304575,
                0.008928571827709675,
                0.008771929889917374,
                0.00039999998989515007,
            ],
            &[
                32.2998046875,
                108.74268341064453,
                162.57568359375,
                216.40869140625,
                270.24169921875,
                377.9076843261719,
                431.7406921386719,
                485.5736999511719,
                539.40673828125,
                593.23974609375,
                647.07275390625,
                700.90576171875,
                754.73876953125,
                808.57177734375,
                862.40478515625,
                916.23779296875,
                970.07080078125,
                1023.90380859375,
                1077.73681640625,
                1185.40283203125,
                1239.23583984375,
                1293.06884765625,
                1346.90185546875,
                1400.7349853515625,
                1454.5679931640625,
                1508.4010009765625,
                1562.2340087890625,
                1616.0670166015625,
                1669.9000244140625,
                1723.7330322265625,
                1777.5660400390625,
                1831.3990478515625,
                1885.2320556640625,
                1939.0650634765625,
                1992.8980712890625,
                2046.7310791015625,
                2100.56396484375,
                2154.39697265625,
                2208.22998046875,
                2262.06298828125,
                2315.89599609375,
                2369.72900390625,
                2423.56201171875,
                2477.39501953125,
                2531.22802734375,
                2585.06103515625,
                2638.89404296875,
                2692.72705078125,
                2746.56005859375,
                2800.39306640625,
                2854.22607421875,
                3015.72509765625,
                3123.39111328125,
                3231.05712890625,
                3338.72314453125,
                1131.56982421875,
                3489.45556640625,
                324.07470703125,
            ],
            &[
                0.5,
                0.2515625059604645,
                0.16770833730697632,
                0.12578125298023224,
                0.10062500089406967,
                0.07187500596046448,
                0.06289062649011612,
                0.05590277910232544,
                0.050312500447034836,
                0.04573863744735718,
                0.04192708432674408,
                0.03870192542672157,
                0.03593750298023224,
                0.03354166820645332,
                0.03144531324505806,
                0.029595589265227318,
                0.02795138955116272,
                0.026480263099074364,
                0.025156250223517418,
                0.02286931872367859,
                0.02187499962747097,
                0.02096354216337204,
                0.020124999806284904,
                0.019350962713360786,
                0.018634259700775146,
                0.01796875149011612,
                0.017349136993288994,
                0.01677083410322666,
                0.016229838132858276,
                0.01572265662252903,
                0.015246212482452393,
                0.014797794632613659,
                0.014375000260770321,
                0.01397569477558136,
                0.013597973622381687,
                0.013240131549537182,
                0.012900641188025475,
                0.012578125111758709,
                0.012271340936422348,
                0.011979167349636555,
                0.011700581759214401,
                0.011434659361839294,
                0.011180555447936058,
                0.010937499813735485,
                0.010704786516726017,
                0.01048177108168602,
                0.010267856530845165,
                0.010062499903142452,
                0.00986519642174244,
                0.009675481356680393,
                0.009492924436926842,
                0.009317129850387573,
                0.00914772693067789,
                0.00898437574505806,
                0.008826754055917263,
                0.000503125018440187,
                0.00040249997982755303,
                0.00030187502852641046,
            ],
        ),
        (
            &[
                10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100, 105,
                110, 115, 120, 125, 130, 135, 140, 145, 150, 155, 160, 165, 170, 175, 180, 185,
                190, 195, 200, 205, 210, 215, 220, 225, 230, 235, 240, 245, 250, 255, 260, 265,
                270, 275, 280, 285, 290, 295, 300, 305, 310, 315,
            ],
            &[
                0.8999999761581421,
                0.8899999856948853,
                0.8799999952316284,
                0.8700000047683716,
                0.8600000143051147,
                0.8500000238418579,
                0.8399999737739563,
                0.8299999833106995,
                0.8199999928474426,
                0.8100000023841858,
                0.800000011920929,
                0.7900000214576721,
                0.7799999713897705,
                0.7699999809265137,
                0.7599999904632568,
                0.75,
                0.7400000095367432,
                0.7300000190734863,
                0.7200000286102295,
                0.7099999785423279,
                0.699999988079071,
                0.6899999976158142,
                0.6800000071525574,
                0.6700000166893005,
                0.6600000262260437,
                0.6499999761581421,
                0.6399999856948853,
                0.6299999952316284,
                0.6200000047683716,
                0.6100000143051147,
                0.6000000238418579,
                0.5899999737739563,
                0.5799999833106995,
                0.5699999928474426,
                0.5600000023841858,
                0.550000011920929,
                0.5400000214576721,
                0.5299999713897705,
                0.5199999809265137,
                0.5099999904632568,
                0.5,
                0.49000000953674316,
                0.47999998927116394,
                0.4699999988079071,
                0.46000000834465027,
                0.44999998807907104,
                0.4399999976158142,
                0.4300000071525574,
                0.41999998688697815,
                0.4099999964237213,
                0.4000000059604645,
                0.38999998569488525,
                0.3799999952316284,
                0.3700000047683716,
                0.36000001430511475,
                0.3499999940395355,
                0.3400000035762787,
                0.33000001311302185,
                0.25999999046325684,
                0.25,
                0.23999999463558197,
                0.25,
            ],
            &[
                108.74268341064453,
                162.57568359375,
                216.40869140625,
                270.24169921875,
                324.07470703125,
                377.9076843261719,
                431.7406921386719,
                485.5736999511719,
                539.40673828125,
                593.23974609375,
                647.07275390625,
                700.90576171875,
                754.73876953125,
                808.57177734375,
                862.40478515625,
                916.23779296875,
                970.07080078125,
                1023.90380859375,
                1077.73681640625,
                1131.56982421875,
                1185.40283203125,
                1239.23583984375,
                1293.06884765625,
                1346.90185546875,
                1400.7349853515625,
                1454.5679931640625,
                1508.4010009765625,
                1562.2340087890625,
                1616.0670166015625,
                1669.9000244140625,
                1723.7330322265625,
                1777.5660400390625,
                1831.3990478515625,
                1885.2320556640625,
                1939.0650634765625,
                1992.8980712890625,
                2046.7310791015625,
                2100.56396484375,
                2154.39697265625,
                2208.22998046875,
                2262.06298828125,
                2315.89599609375,
                2369.72900390625,
                2423.56201171875,
                2477.39501953125,
                2531.22802734375,
                2585.06103515625,
                2638.89404296875,
                2692.72705078125,
                2746.56005859375,
                2800.39306640625,
                2854.22607421875,
                2908.05908203125,
                2961.89208984375,
                3015.72509765625,
                3069.55810546875,
                3123.39111328125,
                3177.22412109375,
                3231.05712890625,
                3284.89013671875,
            ],
            &[
                0.9056249856948853,
                0.895562469959259,
                0.8855000138282776,
                0.8754374980926514,
                0.8653750419616699,
                0.8553125262260437,
                0.8452499508857727,
                0.8351874947547913,
                0.825124979019165,
                0.8150625228881836,
                0.8050000071525574,
                0.7949375510215759,
                0.7848749756813049,
                0.7748124599456787,
                0.7647500038146973,
                0.754687488079071,
                0.7446250319480896,
                0.7345625162124634,
                0.7245000004768372,
                0.7144374847412109,
                0.7043749690055847,
                0.6943125128746033,
                0.684249997138977,
                0.6741875410079956,
                0.6641250252723694,
                0.6540624499320984,
                0.6439999938011169,
                0.6339374780654907,
                0.6238750219345093,
                0.6138125061988831,
                0.6037500500679016,
                0.5936874747276306,
                0.5836249589920044,
                0.573562502861023,
                0.5634999871253967,
                0.5534375309944153,
                0.5433750152587891,
                0.5333124995231628,
                0.5232499837875366,
                0.5131874680519104,
                0.503125011920929,
                0.49306249618530273,
                0.4829999804496765,
                0.4729374945163727,
                0.46287500858306885,
                0.4528124928474426,
                0.4427500069141388,
                0.43268752098083496,
                0.42262497544288635,
                0.4125624895095825,
                0.4025000035762787,
                0.39243748784065247,
                0.38237500190734863,
                0.3723125159740448,
                0.3622500002384186,
                0.35218748450279236,
                0.3421249985694885,
                0.3320625126361847,
                0.2616249918937683,
                0.2515625059604645,
            ],
        ),
    ];

    #[test]
    fn tepeler_essentia_spectral_peaks_ile_ayni() {
        for (case, &(bins, values, freq, mag)) in PEAK_CASES.iter().enumerate() {
            let mut peaks = Vec::new();
            detect_peaks(&peak_spectrum(bins, values), &mut peaks);
            assert_eq!(peaks.len(), freq.len(), "{case}: tepe sayısı");
            for (k, (p, (&f, &m))) in peaks.iter().zip(freq.iter().zip(mag)).enumerate() {
                assert!(
                    (p.frequency - f).abs() < 1e-3,
                    "{case}/{k}: {} ≠ {f}",
                    p.frequency
                );
                assert!(
                    (p.magnitude - m).abs() < 1e-6 * m.max(1e-3),
                    "{case}/{k}: {} ≠ {m}",
                    p.magnitude
                );
            }
        }
    }

    /// Essentia `SpectralWhitening` düz spektrumda (0,01; zarf −40 dB): tepeler zarfa göre +6,
    /// −6, −35, −45, −35 dB, 3450 Hz'te −35 dB (3400 Hz'in üstü: düzeyi aynen kalır), 3480 Hz'te
    /// −6 dB.
    const WHITENING_FREQ: &[f64] = &[100.0, 1000.0, 2000.0, 2500.0, 3000.0, 3450.0, 3480.0];
    const WHITENING_MAG: &[f64] = &[
        0.019952623173594475,
        0.005011872388422489,
        0.00017782794020604342,
        5.62341338081751e-05,
        0.00017782794020604342,
        0.00017782794020604342,
        0.005011872388422489,
    ];
    const WHITENING_OUT: &[f64] = &[
        0.9440608620643616,
        0.2818382978439331,
        3.162277731338925e-11,
        2.3713737570818516e-11,
        1.7782794334286756e-11,
        1.3724603918630063e-11,
        0.0676083192229271,
    ];

    #[test]
    fn beyazlatma_essentia_spectral_whitening_ile_ayni() {
        let spectrum = vec![f64::from(0.01f32); SPECTRUM_SIZE];
        let peaks: Vec<Peak> = WHITENING_FREQ
            .iter()
            .zip(WHITENING_MAG)
            .map(|(&frequency, &magnitude)| Peak {
                frequency,
                magnitude,
            })
            .collect();
        let mut envelope = Envelope::default();
        let mut out = Vec::new();
        whiten(&spectrum, &peaks, &mut envelope, &mut out);
        assert_eq!(out.len(), WHITENING_OUT.len());
        for (k, (&got, &want)) in out.iter().zip(WHITENING_OUT).enumerate() {
            assert!((got / want - 1.0).abs() < 1e-5, "{k}: {got} ≠ {want}");
        }
    }

    #[test]
    fn ilinti_esitliginde_minor() {
        // `key.cpp` 371–385: majör yalnızca kesin büyükse.
        assert!(!prefers_major(0.7, 0.7));
        assert!(prefers_major(0.700_001, 0.7));
        assert!(!prefers_major(0.7, 0.700_001));
    }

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
        // Güven ham `strength` değil, ürünün ölçeğine eşlenmiş değerdir.
        assert!((f64::from(musical.confidence) - confidence(key.strength)).abs() < 1e-6);
    }

    #[test]
    fn esik_on_kayitli_kalibrasyonun_sonucu() {
        // `docs/arastirma/ton-olcum/v2/BGATE-URUN.md`: ton karnesinin kuralı GiantSteps'te t = 0,85 seçti (dış örnek
        // 75,7 ≥ 74,6). Eşik yeni bir ölçüm ve ön kayıt olmadan değişmez; değişirse bu sayı da o belgeyle değişir.
        assert_eq!(STRENGTH_GATE, 0.85);
        // Ölçülen kapsama sınırında: 0,85'in altı gösterilmez, 0,85 gösterilir.
        assert!(!MusicalKey::new(0, true, confidence(0.849)).is_confident());
        assert!(MusicalKey::new(0, true, confidence(0.85)).is_confident());
        assert!(!MusicalKey::new(0, true, confidence(0.80)).is_confident());
    }

    #[test]
    fn guven_eslemesi_esikte_gosterme_sinirina_oturur() {
        let min = f64::from(KEY_CONFIDENCE_MIN);
        // Uç noktalar: 0 ↔ 0, eşik ↔ 0,35, 1 ↔ 1.
        assert!((confidence(0.0)).abs() < 1e-12);
        assert!((confidence(STRENGTH_GATE) - min).abs() < 1e-12);
        assert!((confidence(1.0) - 1.0).abs() < 1e-12);
        // Eşiğin yarısı güvenin yarısı (doğrusal alt parça).
        assert!((confidence(STRENGTH_GATE / 2.0) - min / 2.0).abs() < 1e-12);
        // Eşiğin hemen altı 0,35'in altında, hemen üstü üstünde: `is_confident` sınırı tam burada.
        assert!(!MusicalKey::new(0, false, confidence(STRENGTH_GATE - 0.001)).is_confident());
        assert!(MusicalKey::new(0, false, confidence(STRENGTH_GATE + 0.001)).is_confident());
        // Sıra korunur (monoton).
        assert!(confidence(0.5) < confidence(0.85));
        assert!(confidence(0.85) < confidence(0.95));
        // Kırpma: aralık dışı girdi 0..1'e oturur.
        assert!((confidence(-1.0)).abs() < 1e-12);
        assert!((confidence(2.0) - 1.0).abs() < 1e-12);
    }
}
