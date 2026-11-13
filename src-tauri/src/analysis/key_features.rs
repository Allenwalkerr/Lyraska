//! "Ton paketi"nin girişi: madmom 0.16.1'in ton ağının (`CNNKeyRecognitionProcessor`, Korzeniowski ve Widmer,
//! ISMIR 2018) beklediği log-filtreli spektrogramın saf Rust hesabı. Ağın kendisi [`super::key_net`]'te.
//!
//! madmom'un işlemci zinciri (madmom/features/key.py, kaynaktan satır satır; numpy karşılığı ve madmom'un resmî test
//! çıktısıyla karşılaştırması `docs/arastirma/ton-olcum/v2/madmom_cnn.py`):
//!
//! 1. **Sinyal:** 44,1 kHz, tek kanal, int16 (madmom sesi ffmpeg'le `-f s16le -ac 1 -ar 44100` açar). Program
//!    sesi f64 çözer; burada her örnek ffmpeg'in float → s16 kuralıyla (×32768, yarımda çifte yuvarlama, kırpma)
//!    int16'ya çevrilir ([`quantize`]). Kanal ortalaması ve yeniden örnekleme çağıranın işidir.
//! 2. **Çerçeve** (`FramedSignalProcessor(frame_size=8192, fps=5)`, signal.py `signal_frame`): kare `i`'nin ortası
//!    örnek `i · 8820`, pencere `[i·8820 − 4096, i·8820 + 4096)`; dışı sıfır. Kare sayısı ⌈N / 8820⌉ (`end='normal'`).
//!    Adım (8820) pencereden (8192) uzun olduğundan kareler örtüşmez: akış hâlinde tek pencere tutulur.
//! 3. **STFT** (stft.py): pencere `np.hanning(8192) / 32767` (int16 sinyalde madmom pencereyi tamsayının en büyük
//!    değerine böler), FFT, ilk 4096 kutunun genliği (Nyquist yok).
//! 4. **Süzgeç takımı** (filters.py `LogarithmicFilterbank`): oktavda 24 bant, 65–2100 Hz, La4 = 440 Hz; frekanslar
//!    en yakın FFT kutusuna yuvarlanır, tekrar eden kutular atılır (`unique_filters=True`); her ardışık üç kutudan
//!    bir üçgen süzgeç (çok dar olan tek kutu), alanı 1 (`norm_filters=True`). Toplam [`N_BANDS`] bant.
//! 5. **Logaritma** (spectrogram.py `LogarithmicSpectrogram`): log10(1 + x).
//!
//! İç hesap f64; çıktı ağın girişi gibi f32. madmom STFT'yi complex64, süzgeç çarpımını float32'de yapar: iki yolun
//! farkı 10⁻⁶ düzeyindedir (ön kayıtlı eşik 10⁻⁵; `docs/arastirma/ton-olcum/v2/PAKET-ON-KAYIT.md`).

use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::audio::Sample;

/// Ağın beklediği örnekleme hızı (Hz).
pub const SAMPLE_RATE: u32 = 44_100;
/// Çerçeve boyu (örnek).
pub const FRAME_SIZE: usize = 8192;
/// Saniyedeki kare sayısı.
pub const FPS: usize = 5;
/// Kareler arası adım (örnek): 44 100 / 5.
pub const HOP: usize = SAMPLE_RATE as usize / FPS;
/// Süzgeç takımının bant sayısı (madmom'un `num_bands=24, fmin=65, fmax=2100, unique_filters=True` sonucu).
pub const N_BANDS: usize = 105;
/// FFT'nin kullanılan kutuları (Nyquist hariç).
#[cfg(test)]
const BINS: usize = FRAME_SIZE / 2;
const BANDS_PER_OCTAVE: f64 = 24.0;
const FMIN: f64 = 65.0;
const FMAX: f64 = 2100.0;
const FREF: f64 = 440.0;
/// int16'nın en büyük değeri: madmom pencereyi buna böler.
const INT16_MAX: f64 = i16::MAX as f64;

/// Bir kare: 105 bandın log10(1 + x) genliği.
pub type KeyFrame = [f32; N_BANDS];

/// Süzgeç takımının bir bandı: ilk kutu ve kutu kutu ağırlıklar (alanı 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub start: usize,
    pub weights: Vec<f64>,
}

/// madmom `LogarithmicFilterbank`'ın ayarları (filters.py): çerçeve boyu, oktavdaki bant sayısı, frekans aralığı ve
/// başvuru frekansı (La4). Davul paketi de aynı süzgeç takımını başka ayarlarla kullanır ([`super::drum_features`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct LogFilterbank {
    pub frame_size: usize,
    pub sample_rate: u32,
    pub bands_per_octave: f64,
    pub fmin: f64,
    pub fmax: f64,
    pub fref: f64,
}

impl LogFilterbank {
    /// FFT kutularının frekansları (`np.fft.fftfreq(frame_size, 1 / sample_rate)[:frame_size / 2]`).
    fn bin_frequencies(&self) -> Vec<f64> {
        let step = 1.0 / (self.frame_size as f64 * (1.0 / f64::from(self.sample_rate)));
        (0..self.frame_size / 2).map(|k| k as f64 * step).collect()
    }

    /// madmom `log_frequencies(bands_per_octave, fmin, fmax, fref)`: La4'ten oktavda `bands_per_octave` adımlık
    /// frekanslar, [fmin, fmax] içinde.
    fn log_frequencies(&self) -> Vec<f64> {
        let left = ((self.fmin / self.fref).log2() * self.bands_per_octave).floor() as i64;
        let right = ((self.fmax / self.fref).log2() * self.bands_per_octave).ceil() as i64;
        (left..right)
            .map(|k| self.fref * 2f64.powf(k as f64 / self.bands_per_octave))
            // `searchsorted(f, fmin)` (soldan) ve `searchsorted(f, fmax, 'right')`: fmin ≤ f ≤ fmax.
            .filter(|&f| (self.fmin..=self.fmax).contains(&f))
            .collect()
    }

    /// Üçgen süzgeçler, alanı 1, tekil kutular (`norm_filters=True, unique_filters=True`).
    pub fn bands(&self) -> Vec<Band> {
        let bins = frequencies_to_bins(&self.log_frequencies(), &self.bin_frequencies());
        bins.windows(3)
            .map(|w| {
                let (start, mut center, mut stop) = (w[0], w[1], w[2]);
                // `TriangularFilter.band_bins`: çok dar süzgeç tek kutudur.
                if stop - start < 2 {
                    center = start;
                    stop = start + 1;
                }
                let (c, s) = (center - start, stop - start);
                // Yükselen kenar merkezsiz `linspace(0, 1, c, endpoint=False)`, inen kenar merkezli
                // `linspace(1, 0, s − c, endpoint=False)`.
                let mut weights: Vec<f64> = (0..c)
                    .map(|j| j as f64 / c as f64)
                    .chain((0..s - c).map(|j| 1.0 - j as f64 / (s - c) as f64))
                    .collect();
                let area: f64 = weights.iter().sum();
                for w in &mut weights {
                    *w /= area;
                }
                Band { start, weights }
            })
            .collect()
    }
}

/// madmom `frequencies2bins(..., unique_bins=True)`: her frekansa en yakın kutu (eşitlikte üstteki), sıralı ve tekil.
fn frequencies_to_bins(frequencies: &[f64], bins: &[f64]) -> Vec<usize> {
    let mut out: Vec<usize> = frequencies
        .iter()
        .map(|&f| {
            // `searchsorted` (soldan): f'den küçük olmayan ilk kutu; [1, len − 1] aralığına kırpılır.
            let idx = bins.partition_point(|&b| b < f).clamp(1, bins.len() - 1);
            let (left, right) = (bins[idx - 1], bins[idx]);
            if f - left < right - f {
                idx - 1
            } else {
                idx
            }
        })
        .collect();
    out.dedup();
    out
}

/// madmom `LogarithmicFilterbank` (ton ağının ayarlarıyla: oktavda 24 bant, 65–2100 Hz).
pub fn filterbank() -> Vec<Band> {
    LogFilterbank {
        frame_size: FRAME_SIZE,
        sample_rate: SAMPLE_RATE,
        bands_per_octave: BANDS_PER_OCTAVE,
        fmin: FMIN,
        fmax: FMAX,
        fref: FREF,
    }
    .bands()
}

/// ffmpeg'in float → s16 çevirisi (`av_clip_int16(lrintf(x · 32768))`): yarımda çifte yuvarlama, kırpma. Sonlu
/// olmayan örnek sessizlik sayılır.
pub fn quantize(sample: Sample) -> i16 {
    if !sample.is_finite() {
        return 0;
    }
    (sample * 32768.0)
        .round_ties_even()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// Akan özellik çıkarımı: 44,1 kHz mono örnekler sırayla verilir ([`Self::add`] ya da [`Self::add_i16`]), şarkı
/// bitince [`Self::finish`] kareleri döndürür. Bellekte yalnızca bir pencere ve hesaplanan kareler durur.
pub struct KeyFeatures {
    fft: Arc<dyn Fft<f64>>,
    window: Vec<f64>,
    bands: Vec<Band>,
    /// Sıradaki karenin penceresi (int16 değerleri, f64).
    frame: Vec<f64>,
    buffer: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    /// Alınan örnek sayısı.
    position: u64,
    /// Sıradaki karenin numarası.
    next: u64,
    frames: Vec<KeyFrame>,
    /// En çok bu kadar kare tutulur; fazlası atılır ve [`Self::finish`] `None` döner.
    limit: usize,
    overflow: bool,
}

impl KeyFeatures {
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
            frame: vec![0.0; FRAME_SIZE],
            buffer: vec![Complex::default(); FRAME_SIZE],
            scratch,
            position: 0,
            next: 0,
            frames: Vec::new(),
            limit: max_frames,
            overflow: false,
        }
    }

    /// Sıradaki karenin penceresinin ilk örneği (negatif olabilir: ilk kare sıfırla başlar).
    fn window_start(&self) -> i64 {
        (self.next * HOP as u64) as i64 - (FRAME_SIZE / 2) as i64
    }

    /// Sıradaki örnek (−1..1, 44,1 kHz mono): int16'ya çevrilip eklenir.
    pub fn add(&mut self, sample: Sample) {
        self.add_i16(quantize(sample));
    }

    /// Sıradaki örnek, int16 olarak (madmom'un gördüğü değer).
    pub fn add_i16(&mut self, sample: i16) {
        let p = self.position as i64;
        self.position += 1;
        if self.overflow {
            return;
        }
        let offset = p - self.window_start();
        if (0..FRAME_SIZE as i64).contains(&offset) {
            self.frame[offset as usize] = f64::from(sample);
            if offset as usize == FRAME_SIZE - 1 {
                self.emit();
            }
        }
    }

    /// Pencerenin karesini hesaplar, pencereyi boşaltır ve sıradaki kareye geçer.
    fn emit(&mut self) {
        if self.frames.len() >= self.limit {
            self.overflow = true;
            self.frames = Vec::new();
            return;
        }
        for ((slot, &x), &w) in self.buffer.iter_mut().zip(&self.frame).zip(&self.window) {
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
        self.frame.fill(0.0);
        self.next += 1;
    }

    /// Kare tavanı aşıldı mı (şarkı ağ için çok uzun; sonraki örnekler boşuna verilmesin).
    pub fn is_full(&self) -> bool {
        self.overflow
    }

    /// Şarkı bitti: son karelerin pencereleri sıfırla tamamlanır. Kare sayısı ⌈N / 8820⌉; şarkı `max_frames`'ten
    /// uzunsa `None`.
    pub fn finish(mut self) -> Option<Vec<KeyFrame>> {
        let total = self.position.div_ceil(HOP as u64);
        while !self.overflow && self.next < total {
            self.emit();
        }
        (!self.overflow).then_some(self.frames)
    }
}

/// Bütün bir int16 sinyalin kareleri (testler ve ölçüm aracı).
pub fn spectrogram_i16(signal: &[i16]) -> Vec<KeyFrame> {
    let mut features = KeyFeatures::new(usize::MAX);
    for &s in signal {
        features.add_i16(s);
    }
    features.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bandın orta kutusunun frekansı (Hz).
    fn band_center_hz(band: &Band) -> f64 {
        let peak = band
            .weights
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i);
        (band.start + peak) as f64 * f64::from(SAMPLE_RATE) / FRAME_SIZE as f64
    }

    /// Frekansı en yakın bandın numarası (orta kutusuna göre).
    fn nearest_band(bands: &[Band], hz: f64) -> usize {
        bands
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (band_center_hz(a.1) - hz)
                    .abs()
                    .total_cmp(&(band_center_hz(b.1) - hz).abs())
            })
            .map_or(0, |(i, _)| i)
    }

    fn tone(freqs: &[(f64, f64)], seconds: f64) -> Vec<i16> {
        let n = (seconds * f64::from(SAMPLE_RATE)) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(SAMPLE_RATE);
                let x: f64 = freqs
                    .iter()
                    .map(|&(f, a)| a * (2.0 * std::f64::consts::PI * f * t).sin())
                    .sum();
                x.round().clamp(-32768.0, 32767.0) as i16
            })
            .collect()
    }

    fn argmax(frame: &KeyFrame) -> usize {
        frame
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i)
    }

    #[test]
    fn suzgec_takimi_madmomunkiyle_ayni_bicimde() {
        let bands = filterbank();
        assert_eq!(bands.len(), N_BANDS);
        // Alanı 1, kutular artan, son band 2100 Hz'in kutusunu aşmaz.
        let mut last = 0;
        for (i, band) in bands.iter().enumerate() {
            let area: f64 = band.weights.iter().sum();
            assert!((area - 1.0).abs() < 1e-12, "band {i}: alan {area}");
            assert!(band.weights.iter().all(|&w| w >= 0.0));
            assert!(i == 0 || band.start >= last, "band {i}");
            last = band.start;
            assert!(band.start + band.weights.len() <= BINS);
        }
        // madmom'un süzgeç takımının bilinen kenarları (numpy aktarımından okundu): ilk bant 12–14. kutulardan
        // (yalnızca 13. kutu, 70 Hz, ağırlık 1); son bant 367–388. kutular, tepesi 378. kutuda (2035 Hz), tepe
        // ağırlığı 1/11.
        assert_eq!(
            (bands[0].start, bands[0].weights.clone()),
            (12, vec![0.0, 1.0])
        );
        let last_band = &bands[N_BANDS - 1];
        assert_eq!((last_band.start, last_band.weights.len()), (367, 22));
        assert!((band_center_hz(last_band) - 378.0 * 44100.0 / 8192.0).abs() < 1e-9);
        assert!((last_band.weights[11] - 1.0 / 11.0).abs() < 1e-15);
    }

    /// madmom'un numpy aktarımının (`madmom_cnn.spectrogram`) aynı sinyaldeki çıktısı: dört sinüs (220, 261,626,
    /// 329,628 ve 1234,5 Hz), 2,3 sn, int16'ya `np.round`. Değerler numpy'den okundu (float32).
    #[test]
    fn madmom_numpy_aktarimiyla_ayni_degerler() {
        let n = (2.3 * f64::from(SAMPLE_RATE)) as usize;
        let signal: Vec<i16> = (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(SAMPLE_RATE);
                let pi2 = 2.0 * std::f64::consts::PI;
                let x = 8000.0 * (pi2 * 220.0 * t).sin()
                    + 6000.0 * (pi2 * 261.626 * t).sin()
                    + 5000.0 * (pi2 * 329.628 * t).sin()
                    + 3000.0 * (pi2 * 1234.5 * t + 0.3).sin();
                x.round_ties_even().clamp(-32768.0, 32767.0) as i16
            })
            .collect();
        let frames = spectrogram_i16(&signal);
        assert_eq!(frames.len(), 12);
        let want = [
            (0, 0, 1.275_997_2),
            (0, 40, 1.777_757_5),
            (2, 30, 0.630_717_2),
            (2, 44, 0.141_568_56),
            (3, 57, 0.000_729_578_2),
            (5, 104, 0.000_215_887_06),
            (11, 63, 0.000_345_078_12),
            (6, 12, 0.010_871_821),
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
            (total - 438.644_280_063_526_8).abs() < 1e-3,
            "toplam {total}"
        );
    }

    #[test]
    fn sinus_kendi_bandinda_tepe_verir() {
        let bands = filterbank();
        for hz in [110.0, 261.63, 440.0, 1000.0, 1760.0] {
            let frames = spectrogram_i16(&tone(&[(hz, 10_000.0)], 2.0));
            // İç kareler (kenardaki sıfır dolgulu kareler hariç).
            for frame in &frames[1..frames.len() - 1] {
                assert_eq!(argmax(frame), nearest_band(&bands, hz), "{hz} Hz");
            }
        }
    }

    #[test]
    fn la_minor_akorunun_uc_notasi_en_guclu_uc_bant() {
        let bands = filterbank();
        // La3, Do4, Mi4 (220, 261,63, 329,63 Hz), eşit genlik.
        let notes = [220.0, 261.626, 329.628];
        let frames = spectrogram_i16(&tone(&notes.map(|f| (f, 7000.0)), 2.0));
        let frame = &frames[5];
        let mut order: Vec<usize> = (0..N_BANDS).collect();
        order.sort_by(|&a, &b| frame[b].total_cmp(&frame[a]));
        let mut top: Vec<usize> = order[..3].to_vec();
        top.sort_unstable();
        let mut want: Vec<usize> = notes.iter().map(|&f| nearest_band(&bands, f)).collect();
        want.sort_unstable();
        assert_eq!(top, want);
    }

    #[test]
    fn kare_sayisi_ve_pencere_yeri_madmom_kurali() {
        // ⌈N / 8820⌉ kare; boş sinyal karesiz.
        for n in [0usize, 1, 8819, 8820, 8821, 44_100, 44_101] {
            assert_eq!(
                spectrogram_i16(&vec![1000; n]).len(),
                n.div_ceil(HOP),
                "{n}"
            );
        }
        // Tek bir dürtü yalnızca penceresi onu kapsayan karede görünür: kare 3'ün penceresi
        // [3·8820 − 4096, 3·8820 + 4096); Hann penceresi uçlarda sıfır olduğu için uçtan bir içerisi.
        for (at, frame) in [(3 * HOP, 3usize), (3 * HOP - 4095, 3), (3 * HOP + 4094, 3)] {
            let mut signal = vec![0i16; 6 * HOP];
            signal[at] = 20_000;
            let frames = spectrogram_i16(&signal);
            for (i, f) in frames.iter().enumerate() {
                assert_eq!(
                    f.iter().any(|&v| v > 0.0),
                    i == frame,
                    "dürtü {at}, kare {i}"
                );
            }
        }
        // Pencereler arasındaki örnekler (kare 3'ün sonu ile kare 4'ün başı arası) hiçbir kareye girmez.
        let mut signal = vec![0i16; 6 * HOP];
        signal[3 * HOP + 4096] = 20_000;
        assert!(spectrogram_i16(&signal).iter().flatten().all(|&v| v == 0.0));
    }

    #[test]
    fn akarken_ve_toplu_ayni_tavan_asilinca_bos() {
        let signal = tone(&[(330.0, 9000.0), (95.0, 4000.0)], 3.3);
        let whole = spectrogram_i16(&signal);
        let mut f = KeyFeatures::new(usize::MAX);
        for &s in &signal {
            f.add(f64::from(s) / 32768.0);
        }
        assert_eq!(f.finish().unwrap(), whole);
        // Tavan: tam sığan şarkı kabul, bir kare fazlası reddedilir.
        let mut fits = KeyFeatures::new(whole.len());
        let mut over = KeyFeatures::new(whole.len() - 1);
        for &s in &signal {
            fits.add_i16(s);
            over.add_i16(s);
        }
        assert!(!fits.is_full() && over.is_full());
        assert_eq!(fits.finish().map(|v| v.len()), Some(whole.len()));
        assert_eq!(over.finish(), None);
    }

    #[test]
    fn int16_cevirisi_ffmpeg_kurali() {
        assert_eq!(quantize(0.0), 0);
        assert_eq!(quantize(1.0), i16::MAX);
        assert_eq!(quantize(-1.0), i16::MIN);
        assert_eq!(quantize(1.7), i16::MAX);
        assert_eq!(quantize(-3.0), i16::MIN);
        // ×32768, yarımda çifte: 0,5/32768 → 0, 1,5/32768 → 2, 2,5/32768 → 2.
        assert_eq!(quantize(0.5 / 32768.0), 0);
        assert_eq!(quantize(1.5 / 32768.0), 2);
        assert_eq!(quantize(2.5 / 32768.0), 2);
        assert_eq!(quantize(-1.5 / 32768.0), -2);
        assert_eq!(quantize(f64::NAN), 0);
        assert_eq!(quantize(f64::INFINITY), 0);
    }
}
