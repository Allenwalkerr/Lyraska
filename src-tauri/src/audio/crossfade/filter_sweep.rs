//! Süzgeç süpürmesi (yol haritası P7, 1. parça): planlı geçişte giden şarkının sesi yüksek geçiren bir süzgeçle
//! "incelerek" çekilir. Bas takasının ([`super::bass_swap`]) olduğu ölçü sınırından (pencerenin ortası) pencerenin
//! sonuna kadar kesim frekansı [`START_HZ`]'den [`END_HZ`]'e logaritmik (kulağa eşit adımlarla) yükselir.
//! Oynatıcı planlı geçişte [`super::OutroEffect::FilterSweep`] seçiliyse kullanır; varsayılan kapalı (sahibinin kör
//! tercihine kadar).
//!
//! - **Süpürmeden önce çıkış girişe bit bit eşittir.** Süzülmüş ses çıkışa [`RAMP_SECS`]'lik bir rampayla karışır:
//!   kuru sesten süzülmüşe bir karede geçmek tık yapar (bozmayla: 80 Hz'de ikinci fark 6 000 kat). Süzgeç pencerenin
//!   başından arka planda çalışır (belleği ısınır); sıfır bellekle süpürmenin başında açmak tık yapmıyor (rampa örter),
//!   yalnızca ilk periyotta küçük bir sapma bırakıyordu (30 Hz'de tepe 0,465 / 0,455; ölçüldü).
//! - **Genlik yanıtı hiçbir frekansta 1'i geçmez:** iki kat ikinci derece Butterworth (`Q = 1/√2`, 24 dB/oktav),
//!   tepesiz; sinüs yükselmez. Keskin kenarlı seste (kare, testere) her yüksek geçiren gibi dalga biçiminde aşım olur:
//!   en kötü durum 50–150 Hz'lik karede tepe girişin 2,6 katı (1 Hz – 2 kHz kare ve testere tarandı;
//!   bağımsız inceleme, 6 Aralık 2026). Giden şarkı aynı anda eşit güçle
//!   kısılır ve çıkıştaki taşma koruması (−1 dBTP) her zaman açıktır (bit-perfect'te geçiş yok); sınır testle tutulur.
//! - **Kesim her karede değişir ve fermuar sesi yoktur:** süzgeç Simper'in TPT durum değişkenli yapısıdır (Cytomic,
//!   "Linear Trapezoidal Optimised SVF"). Önce devrik doğrudan biçim II ile 16 karede bir katsayı yenilemek denendi:
//!   süpürmenin sonunda her adım küçük bir sıçrama yaptı (80 Hz'lik sinüste ikinci fark girişinkinin 1,55 katı, ≈ −75 dB
//!   3 kHz fermuar sesi; tık testi yakaladı). SVF'nin durumu kesim değişince de sürekli kalır.
//!
//! Saf hesap: dosya, kilit, oynatıcı durumu yok; ses iş parçacığına dokunulmaz (çözme iş parçacığında).

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::audio::Sample;

/// Süpürmenin başındaki kesim frekansı (Hz): müzikal bandın altında; süzgeç burada neredeyse geçirgendir.
pub const START_HZ: f64 = 20.0;
/// Pencerenin sonundaki kesim frekansı (Hz): giden şarkının payı sıfıra inerken yalnızca tizleri kalır.
pub const END_HZ: f64 = 2_000.0;
/// Kuru sesten süzülmüş sese geçiş rampası (saniye).
pub const RAMP_SECS: f64 = 0.05;
/// Süzgeç kat sayısı (her biri ikinci derece Butterworth).
const STAGES: usize = 2;
/// Butterworth sönümü (`k = 1/Q`, `Q = 1/√2`).
const DAMPING: f64 = 2.0 * FRAC_1_SQRT_2;
/// Süpürme en az rampanın bu katı olmalı (süpürme pencereye sığsın).
const MIN_SWEEP_RAMPS: usize = 8;

/// Süpürmenin zamanlaması: pencere içindeki kare numarasından (`0 … len`) karışım payı ve kesim frekansı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Schedule {
    len: usize,
    start: usize,
    ramp: usize,
}

impl Schedule {
    /// `len` karelik pencerede süpürme ortadan (bas takasının karesi) başlar; süpürme rampanın 8 katından kısaysa
    /// `None` (süpürme yapılmaz).
    pub fn new(sample_rate: u32, len: usize) -> Option<Self> {
        let ramp = (RAMP_SECS * f64::from(sample_rate)).round() as usize;
        let start = len / 2;
        (ramp >= 1 && len - start >= MIN_SWEEP_RAMPS * ramp).then_some(Self { len, start, ramp })
    }

    /// Süpürmenin başladığı kare.
    pub fn start_frame(&self) -> usize {
        self.start
    }

    /// Süzülmüş sesin çıkıştaki payı: süpürmeden önce 0, rampada 0 → 1 (smoothstep), sonra 1.
    pub fn wet(&self, index: usize) -> f64 {
        if index < self.start {
            0.0
        } else if index >= self.start + self.ramp {
            1.0
        } else {
            let t = (index - self.start) as f64 / self.ramp as f64;
            t * t * (3.0 - 2.0 * t)
        }
    }

    /// Karedeki kesim frekansı (Hz): süpürmeden önce [`START_HZ`], sonra pencerenin sonunda [`END_HZ`]'e logaritmik.
    pub fn cutoff_hz(&self, index: usize) -> f64 {
        if index <= self.start {
            return START_HZ;
        }
        let t = ((index - self.start) as f64 / (self.len - self.start) as f64).min(1.0);
        START_HZ * (END_HZ / START_HZ).powf(t)
    }
}

/// Bir karedeki SVF katsayıları (Simper: `g = tan(π f / fs)`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Coefficients {
    a1: f64,
    a2: f64,
    a3: f64,
}

impl Coefficients {
    fn at(freq_hz: f64, sample_rate: f64) -> Self {
        let g = (PI * freq_hz / sample_rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + DAMPING));
        let a2 = g * a1;
        Self { a1, a2, a3: g * a2 }
    }
}

/// Giden şarkının süzgeci: kanal başına [`STAGES`] kat, devrik doğrudan biçim II.
#[derive(Debug, Clone)]
pub struct FilterSweep {
    schedule: Schedule,
    sample_rate: f64,
    channels: usize,
    /// `[kanal][kat]` bellek (iki tümlevecin durumu: `ic1eq`, `ic2eq`).
    states: Vec<[[f64; 2]; STAGES]>,
}

impl FilterSweep {
    /// `len` karelik pencere için; pencere çok kısaysa `None`.
    pub fn new(sample_rate: u32, channels: usize, len: usize) -> Option<Self> {
        let rate = f64::from(sample_rate.max(1));
        Some(Self {
            schedule: Schedule::new(sample_rate, len)?,
            sample_rate: rate,
            channels: channels.max(1),
            states: vec![[[0.0; 2]; STAGES]; channels.max(1)],
        })
    }

    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// Giden şarkının penceredeki bir dilimini (kanallar iç içe) yerinde işler. `first_index`: dilimin ilk karesinin
    /// pencere başından yeri. Dilimler sırayla ve boşluksuz verilmelidir.
    pub fn process_outgoing(&mut self, block: &mut [Sample], first_index: usize) {
        let channels = self.channels;
        for (local, frame) in block.chunks_exact_mut(channels).enumerate() {
            let index = first_index + local;
            let Coefficients { a1, a2, a3 } =
                Coefficients::at(self.schedule.cutoff_hz(index), self.sample_rate);
            let wet = self.schedule.wet(index);
            for (value, stages) in frame.iter_mut().zip(self.states.iter_mut()) {
                let dry = *value;
                let mut x = dry;
                for [ic1, ic2] in stages.iter_mut() {
                    let v3 = x - *ic2;
                    let v1 = a1 * *ic1 + a2 * v3;
                    let v2 = *ic2 + a2 * *ic1 + a3 * v3;
                    *ic1 = 2.0 * v1 - *ic1;
                    *ic2 = 2.0 * v2 - *ic2;
                    x -= DAMPING * v1 + v2;
                }
                // Süpürmeden önce kuru ses aynen (bit bit); süzgeç arka planda ısınır.
                if wet > 0.0 {
                    *value = dry + wet * (x - dry);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(freq: f64, frames: usize, amp: f64) -> Vec<Sample> {
        (0..frames)
            .map(|n| amp * (2.0 * PI * freq * n as f64 / f64::from(RATE)).sin())
            .collect()
    }

    /// Tek kanallı sinyali `len` karelik pencerede süzer (dilim dilim).
    fn sweep(x: &[Sample], len: usize, block: usize) -> Vec<Sample> {
        let mut sweep = FilterSweep::new(RATE, 1, len).unwrap();
        let mut y = x.to_vec();
        for (k, chunk) in y.chunks_mut(block).enumerate() {
            sweep.process_outgoing(chunk, k * block);
        }
        y
    }

    fn peak(x: &[Sample]) -> f64 {
        x.iter().fold(0.0f64, |m, v| m.max(v.abs()))
    }

    /// En büyük ikinci fark (tık ölçüsü: düzgün sinyalde küçük, süreksizlikte sıçrar).
    fn max_second_difference(x: &[Sample]) -> f64 {
        x.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn zamanlama_ortadan_baslar_rampa_ve_logaritmik_supurme() {
        let len = 8 * RATE as usize;
        let s = Schedule::new(RATE, len).unwrap();
        let ramp = (RAMP_SECS * f64::from(RATE)).round() as usize;
        assert_eq!(s.start_frame(), len / 2);
        assert_eq!(s.wet(len / 2 - 1), 0.0);
        assert_eq!(s.wet(len / 2 + ramp), 1.0);
        assert!((s.wet(len / 2 + ramp / 2) - 0.5).abs() < 0.05);
        assert_eq!(s.cutoff_hz(0), START_HZ);
        assert_eq!(s.cutoff_hz(len / 2), START_HZ);
        assert!((s.cutoff_hz(len) - END_HZ).abs() < 1e-9);
        // Yarı yolda geometrik ortalama (logaritmik).
        let mid = s.cutoff_hz(len / 2 + len / 4);
        assert!((mid - (START_HZ * END_HZ).sqrt()).abs() < 1.0, "{mid}");
        // Çok kısa pencere: süpürme yok.
        assert!(Schedule::new(RATE, 2 * MIN_SWEEP_RAMPS * ramp - 2).is_none());
    }

    #[test]
    fn supurmeden_once_cikis_girise_bit_bit_esittir() {
        let len = 4 * RATE as usize;
        let x: Vec<Sample> = (0..len)
            .map(|n| 0.4 * ((n as f64) * 0.013).sin() + 0.2 * ((n as f64) * 0.71).cos())
            .collect();
        let y = sweep(&x, len, 480);
        assert_eq!(&y[..len / 2], &x[..len / 2]);
        assert_ne!(&y[len / 2..], &x[len / 2..]);
    }

    #[test]
    fn sonda_basi_ve_ortayi_keser_tizi_birakir() {
        let len = 4 * RATE as usize;
        // Son 50 ms'de kesim ≈ END_HZ: 100 Hz ve 500 Hz kısılır, 10 kHz geçer.
        let tail = |freq: f64| {
            let y = sweep(&sine(freq, len, 0.5), len, 512);
            20.0 * (peak(&y[len - 2_400..]) / 0.5).log10()
        };
        assert!(tail(100.0) < -60.0, "100 Hz: {}", tail(100.0));
        assert!(tail(500.0) < -20.0, "500 Hz: {}", tail(500.0));
        assert!(tail(10_000.0) > -0.5, "10 kHz: {}", tail(10_000.0));
    }

    #[test]
    fn hicbir_frekansta_sesi_yukseltmez() {
        let len = 4 * RATE as usize;
        for freq in [40.0, 150.0, 400.0, 1_000.0, 2_000.0, 3_000.0, 8_000.0] {
            let y = sweep(&sine(freq, len, 0.5), len, 333);
            let gain = 20.0 * (peak(&y) / 0.5).log10();
            assert!(gain < 0.1, "{freq} Hz: +{gain} dB");
        }
    }

    /// Keskin kenarlı seste aşım sınırlı kalır (bağımsız incelemenin bulgusu: sinüs testi bunu görmüyordu).
    #[test]
    fn kare_dalgada_asim_sinirli() {
        let len = 4 * RATE as usize;
        for freq in [2.0, 30.0, 50.0, 100.0, 200.0, 1_000.0] {
            let x: Vec<Sample> = (0..len)
                .map(|n| {
                    if (freq * n as f64 / f64::from(RATE)).fract() < 0.5 {
                        0.5
                    } else {
                        -0.5
                    }
                })
                .collect();
            let y = sweep(&x, len, 500);
            assert!(y.iter().all(|v| v.is_finite()));
            assert!(peak(&y) <= 2.7 * 0.5, "{freq} Hz kare: tepe {}", peak(&y));
        }
    }

    #[test]
    fn rampa_ve_supurme_tik_yapmaz() {
        // Alçak bir sinüsün ikinci farkı küçüktür; süreksizlik (süzgeci akışın ortasında açmak, kuru sesten süzülmüşe
        // bir karede geçmek) onu kat kat büyütürdü.
        let len = 4 * RATE as usize;
        for freq in [80.0, 200.0, 1_000.0] {
            let x = sine(freq, len, 0.5);
            let y = sweep(&x, len, 256);
            let (dx, dy) = (max_second_difference(&x), max_second_difference(&y));
            assert!(
                dy <= 1.5 * dx,
                "{freq} Hz: ikinci fark {dy:e} > 1,5 × {dx:e}"
            );
        }
    }

    #[test]
    fn kanallar_ayri_suzulur_dilim_boyu_sonucu_degistirmez() {
        let len = 2 * RATE as usize;
        let left = sine(300.0, len, 0.5);
        let right = sine(3_000.0, len, 0.3);
        let mut stereo: Vec<Sample> = left
            .iter()
            .zip(&right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        let mut sweep2 = FilterSweep::new(RATE, 2, len).unwrap();
        for (k, chunk) in stereo.chunks_mut(2 * 100).enumerate() {
            sweep2.process_outgoing(chunk, k * 100);
        }
        let (l, r): (Vec<Sample>, Vec<Sample>) =
            stereo.chunks_exact(2).map(|f| (f[0], f[1])).unzip();
        assert_eq!(l, sweep(&left, len, 777));
        assert_eq!(r, sweep(&right, len, 1));
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    }
}
