//! "Davul paketi"nin girişi: ADTOF'un davul ağının (`Frame_RNN`, Zehren ve ark. 2023) beklediği log-filtreli
//! spektrogramın saf Rust hesabı. Ağın kendisi [`super::drum_net`]'te.
//!
//! ADTOF'un ön işlemesi (`adtof/io/mir.py` `openMadmom`, varsayılanlar `adtof/model/hyperparameters.py`) madmom'un
//! işlemci zinciridir; kaynaktan satır satır:
//!
//! 1. **Sinyal** (`SignalProcessor(num_channels=1, sample_rate=44100)`): 44,1 kHz, tek kanal, int16. 44,1 kHz WAV'ı
//!    madmom kendisi okur (kanal ortalaması `astype(int16)` ile sıfıra doğru kesilir); başka dosyayı ffmpeg'le
//!    `-f s16le -ac 1 -ar 44100` açar. Program sesi f64 çözer; burada her örnek ffmpeg'in float → s16 kuralıyla
//!    int16'ya çevrilir ([`super::key_features::quantize`]). Kanal ortalaması ve yeniden örnekleme çağıranın işidir.
//! 2. **Çerçeve** (`FramedSignalProcessor(frame_size=2048, fps=100)`, signal.py `signal_frame`): kare `i`'nin ortası
//!    örnek `i · 441`, pencere `[i·441 − 1024, i·441 + 1024)`; dışı sıfır. Kare sayısı ⌈N / 441⌉ (`end='normal'`).
//!    Kareler örtüşür (adım 441 < 2048): son 2048 örnek tutulur.
//! 3. **STFT** (stft.py): pencere `np.hanning(2048) / 32767`, FFT, ilk 1024 kutunun genliği (Nyquist yok).
//! 4. **Süzgeç takımı** (`LogarithmicFilterbank`, `num_bands=12, fmin=20, fmax=20000, norm_filters=True`, La4 = 440;
//!    tekil kutular): [`N_BANDS`] = 84 üçgen süzgeç (ADTOF `mir.getDim`).
//! 5. **Logaritma** (`LogarithmicSpectrogramProcessor` varsayılanı): log10(1 + x). Fark (`diff`) ve normalleştirme yok
//!    (`Frame_RNN`: `diff=False`, `normalize=False`).
//!
//! İç hesap f64; çıktı ağın girişi gibi f32. madmom STFT'yi complex64, süzgeç çarpımını float32'de yapar: iki yolun
//! farkı 10⁻⁶ düzeyindedir (ölçümü ve ön kayıtlı eşik `docs/arastirma/davul-olcum/PAKET-ON-KAYIT.md`).

use std::collections::VecDeque;
use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::key_features::{quantize, Band, LogFilterbank};
use crate::audio::Sample;

/// Ağın beklediği örnekleme hızı (Hz).
pub const SAMPLE_RATE: u32 = 44_100;
/// Çerçeve boyu (örnek).
pub const FRAME_SIZE: usize = 2048;
/// Saniyedeki kare sayısı (ağın çıktısı da bu hızda).
pub const FPS: usize = 100;
/// Kareler arası adım (örnek): 44 100 / 100.
pub const HOP: usize = SAMPLE_RATE as usize / FPS;
/// Süzgeç takımının bant sayısı (madmom'un `num_bands=12, fmin=20, fmax=20000, unique_filters=True` sonucu).
pub const N_BANDS: usize = 84;
/// int16'nın en büyük değeri: madmom pencereyi buna böler.
const INT16_MAX: f64 = i16::MAX as f64;

/// Bir kare: 84 bandın log10(1 + x) genliği.
pub type DrumFrame = [f32; N_BANDS];

/// ADTOF'un süzgeç takımı.
pub fn filterbank() -> Vec<Band> {
    LogFilterbank {
        frame_size: FRAME_SIZE,
        sample_rate: SAMPLE_RATE,
        bands_per_octave: 12.0,
        fmin: 20.0,
        fmax: 20_000.0,
        fref: 440.0,
    }
    .bands()
}

/// Akan özellik çıkarımı: 44,1 kHz mono örnekler sırayla verilir ([`Self::add`] ya da [`Self::add_i16`]), şarkı
/// bitince [`Self::finish`] kareleri döndürür. Bellekte yalnızca son pencere ve hesaplanan kareler durur.
pub struct DrumFeatures {
    fft: Arc<dyn Fft<f64>>,
    window: Vec<f64>,
    bands: Vec<Band>,
    /// Sıradaki karenin penceresinin başından (negatifse sıfırdan) itibaren alınan örnekler.
    samples: VecDeque<f64>,
    /// `samples`'ın ilk örneğinin sinyaldeki yeri.
    first: i64,
    buffer: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    /// Alınan örnek sayısı.
    position: u64,
    /// Sıradaki karenin numarası.
    next: u64,
    frames: Vec<DrumFrame>,
    /// En çok bu kadar kare tutulur; fazlası atılır ve [`Self::finish`] `None` döner.
    limit: usize,
    overflow: bool,
}

impl DrumFeatures {
    /// En çok `max_frames` kare (fazlası için `finish` `None` döner: şarkı ağ için çok uzun).
    pub fn new(max_frames: usize) -> Self {
        let fft = FftPlanner::<f64>::new().plan_fft_forward(FRAME_SIZE);
        let scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
        // `np.hanning(M)`: 0,5 − 0,5·cos(2πn / (M − 1)).
        let window = (0..FRAME_SIZE)
            .map(|n| {
                let x = 2.0 * std::f64::consts::PI * n as f64 / (FRAME_SIZE - 1) as f64;
                (0.5 - 0.5 * x.cos()) / INT16_MAX
            })
            .collect();
        Self {
            fft,
            window,
            bands: filterbank(),
            samples: VecDeque::with_capacity(FRAME_SIZE + HOP),
            first: 0,
            buffer: vec![Complex::default(); FRAME_SIZE],
            scratch,
            position: 0,
            next: 0,
            frames: Vec::new(),
            limit: max_frames,
            overflow: false,
        }
    }

    /// Kare `i`'nin penceresinin ilk örneği (negatif olabilir: ilk kareler sıfırla başlar).
    fn window_start(index: u64) -> i64 {
        (index * HOP as u64) as i64 - (FRAME_SIZE / 2) as i64
    }

    /// Sıradaki örnek (−1..1, 44,1 kHz mono): int16'ya çevrilip eklenir.
    pub fn add(&mut self, sample: Sample) {
        self.add_i16(quantize(sample));
    }

    /// Sıradaki örnek, int16 olarak (madmom'un gördüğü değer).
    pub fn add_i16(&mut self, sample: i16) {
        self.add_raw(f64::from(sample));
    }

    /// Sıradaki örnek, int16 ölçeğinde ama yuvarlanmadan (ölçüm aracı: madmom kayan noktalı WAV'ı int16'ya çevirmeden
    /// okur, pencereyi de bölmez; o sinyalin ×32767'si burada aynı genlikleri verir).
    pub fn add_raw(&mut self, sample: f64) {
        self.position += 1;
        if self.overflow {
            return;
        }
        self.samples
            .push_back(if sample.is_finite() { sample } else { 0.0 });
        // Pencerenin son örneği geldiyse kare hesaplanır (bir örnek birden çok kareyi bitirmez: adım ≥ 1).
        if self.position as i64 >= Self::window_start(self.next) + FRAME_SIZE as i64 {
            self.emit();
        }
    }

    /// Sıradaki karenin penceresini hesaplar ve artık gerekmeyen örnekleri atar.
    fn emit(&mut self) {
        if self.frames.len() >= self.limit {
            self.overflow = true;
            self.frames = Vec::new();
            self.samples = VecDeque::new();
            return;
        }
        let start = Self::window_start(self.next);
        for (j, (slot, &w)) in self.buffer.iter_mut().zip(&self.window).enumerate() {
            let at = start + j as i64 - self.first;
            let x = if at >= 0 {
                self.samples.get(at as usize).copied().unwrap_or(0.0)
            } else {
                0.0
            };
            *slot = Complex::new(x * w, 0.0);
        }
        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);
        let mut out = [0.0f32; N_BANDS];
        for (value, band) in out.iter_mut().zip(&self.bands) {
            let energy: f64 = band
                .weights
                .iter()
                .zip(&self.buffer[band.start..])
                .map(|(w, c)| w * c.norm())
                .sum();
            *value = (1.0 + energy).log10() as f32;
        }
        self.frames.push(out);
        self.next += 1;
        // Sıradaki pencereden önceki örnekler bir daha kullanılmaz.
        let keep_from = Self::window_start(self.next).max(0);
        while self.first < keep_from && self.samples.pop_front().is_some() {
            self.first += 1;
        }
    }

    /// Şimdiye kadar hesaplanan kareleri alır (akan kullanım; sonrakiler boş listeden devam eder). Tavan alınmayan
    /// karelere uygulanır: akan kullanımda tavanı çağıran denetler.
    pub fn take_frames(&mut self) -> Vec<DrumFrame> {
        std::mem::take(&mut self.frames)
    }

    /// Kare tavanı aşıldı mı (şarkı ağ için çok uzun; sonraki örnekler boşuna verilmesin).
    pub fn is_full(&self) -> bool {
        self.overflow
    }

    /// Şarkı bitti: son karelerin pencereleri sıfırla tamamlanır. Kare sayısı ⌈N / 441⌉; şarkı `max_frames`'ten
    /// uzunsa `None`.
    pub fn finish(mut self) -> Option<Vec<DrumFrame>> {
        let total = self.position.div_ceil(HOP as u64);
        while !self.overflow && self.next < total {
            self.emit();
        }
        (!self.overflow).then_some(self.frames)
    }
}

/// Bütün bir int16 sinyalin kareleri (testler ve ölçüm aracı).
pub fn spectrogram_i16(signal: &[i16]) -> Vec<DrumFrame> {
    let mut features = DrumFeatures::new(usize::MAX);
    for &s in signal {
        features.add_i16(s);
    }
    features.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aynı hesabın akmayan, doğrudan yazılmış hâli: her kare için pencere tüm sinyalden kesilir.
    fn direct(signal: &[i16]) -> Vec<DrumFrame> {
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(FRAME_SIZE);
        let bands = filterbank();
        let frames = signal.len().div_ceil(HOP);
        (0..frames)
            .map(|i| {
                let start = (i * HOP) as i64 - (FRAME_SIZE / 2) as i64;
                let mut buf: Vec<Complex<f64>> = (0..FRAME_SIZE)
                    .map(|j| {
                        let at = start + j as i64;
                        let x = if at >= 0 && (at as usize) < signal.len() {
                            f64::from(signal[at as usize])
                        } else {
                            0.0
                        };
                        let w = 0.5
                            - 0.5
                                * (2.0 * std::f64::consts::PI * j as f64 / (FRAME_SIZE - 1) as f64)
                                    .cos();
                        Complex::new(x * w / INT16_MAX, 0.0)
                    })
                    .collect();
                fft.process(&mut buf);
                let mut out = [0.0f32; N_BANDS];
                for (o, b) in out.iter_mut().zip(&bands) {
                    let e: f64 = b
                        .weights
                        .iter()
                        .zip(&buf[b.start..])
                        .map(|(w, c)| w * c.norm())
                        .sum();
                    *o = (1.0 + e).log10() as f32;
                }
                out
            })
            .collect()
    }

    fn noise(n: usize, seed: u64) -> Vec<i16> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((s >> 33) as i32 % 20_000) as i16
            })
            .collect()
    }

    #[test]
    fn suzgec_takimi_adtof_boyutunda() {
        let bands = filterbank();
        assert_eq!(bands.len(), N_BANDS);
        for (i, band) in bands.iter().enumerate() {
            let area: f64 = band.weights.iter().sum();
            assert!((area - 1.0).abs() < 1e-12, "band {i}: alan {area}");
            assert!(band.start + band.weights.len() <= FRAME_SIZE / 2);
        }
    }

    #[test]
    fn akan_hesap_dogrudan_hesapla_ayni() {
        for n in [
            0usize, 1, 440, 441, 442, 1024, 2047, 2048, 2049, 9_000, 44_100,
        ] {
            let signal = noise(n, n as u64 + 7);
            assert_eq!(spectrogram_i16(&signal), direct(&signal), "{n} örnek");
            assert_eq!(spectrogram_i16(&signal).len(), n.div_ceil(HOP), "{n}");
        }
    }

    #[test]
    fn durtu_yalniz_penceresini_kapsayan_karelerde_gorunur() {
        // Örnek `at`, ortası `i·441` olan karelerin [i·441 − 1024, i·441 + 1024) penceresindedir; Hann penceresi
        // ilk örnekte sıfır olduğu için pencerenin ilk örneği görünmez.
        let at = 10 * HOP + 5;
        let mut signal = vec![0i16; 30 * HOP];
        signal[at] = 20_000;
        let frames = spectrogram_i16(&signal);
        for (i, f) in frames.iter().enumerate() {
            let start = (i * HOP) as i64 - 1024;
            let inside = (start + 1..start + FRAME_SIZE as i64 - 1).contains(&(at as i64));
            assert_eq!(f.iter().any(|&v| v > 0.0), inside, "kare {i}");
        }
    }

    /// madmom 0.17.dev0'ın (ADTOF'un kullandığı GitHub sürümü) aynı işlemci zinciriyle (`openMadmom`'daki ayarlar)
    /// aynı sinyaldeki çıktısı: 55, 180,5, 2345,6 ve 9876,5 Hz sinüsleri, 0,5 sn'de 200 örneklik basamak, 1,3 sn,
    /// int16'ya `np.round`. Değerler madmom'dan okundu (float32; betik `PAKET-SONUC.md`).
    #[test]
    fn madmomun_ciktisiyla_ayni_degerler() {
        let sr = f64::from(SAMPLE_RATE);
        let n = (1.3 * sr) as usize;
        let step = (0.5 * sr) as usize;
        let signal: Vec<i16> = (0..n)
            .map(|i| {
                let t = i as f64 / sr;
                let pi2 = 2.0 * std::f64::consts::PI;
                let mut x = 8000.0 * (pi2 * 55.0 * t).sin()
                    + 6000.0 * (pi2 * 180.5 * t).sin()
                    + 4000.0 * (pi2 * 2345.6 * t + 0.3).sin()
                    + 3000.0 * (pi2 * 9876.5 * t).sin();
                if (step..step + 200).contains(&i) {
                    x += 12_000.0;
                }
                x.round_ties_even().clamp(-32768.0, 32767.0) as i16
            })
            .collect();
        let frames = spectrogram_i16(&signal);
        assert_eq!(frames.len(), 130);
        let want = [
            (0, 0, 1.842_668_4),
            (0, 10, 0.969_477_36),
            (10, 30, 0.000_109_690_87),
            (50, 5, 1.436_301_1),
            (50, 83, 0.089_706_65),
            (60, 70, 0.000_125_942_85),
            (129, 40, 0.223_444_18),
            (64, 2, 1.414_025_3),
            (100, 60, 0.000_072_888_77),
        ];
        for (f, b, v) in want {
            assert!(
                (frames[f][b] - v).abs() <= 1e-5,
                "kare {f} bant {b}: {} ≠ {v}",
                frames[f][b]
            );
        }
        let total: f64 = frames.iter().flatten().map(|&v| f64::from(v)).sum();
        assert!(
            (total - 2_290.911_819_349_818).abs() < 1e-3,
            "toplam {total}"
        );
    }

    #[test]
    fn tavan_asilinca_bos() {
        let signal = noise(5 * HOP, 3);
        let whole = spectrogram_i16(&signal);
        let mut fits = DrumFeatures::new(whole.len());
        let mut over = DrumFeatures::new(whole.len() - 1);
        for &s in &signal {
            fits.add_i16(s);
            over.add_i16(s);
        }
        assert_eq!(fits.finish(), Some(whole));
        assert_eq!(over.finish(), None);
    }
}
