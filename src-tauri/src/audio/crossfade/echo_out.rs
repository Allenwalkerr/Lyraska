//! Yankılı çıkış (yol haritası P7, 2. parça): planlı geçişte giden şarkı vuruşa oturan yankılarla çekilir. Pencerenin son
//! çeyreğinde vuruşa düşen **kesme karesinde** kuru ses kısa bir rampayla kesilir; kesmeden önceki son vuruş gecikme
//! hattına alınmıştır, kesmeden sonra onun yankıları vuruş vuruş azalarak çalar. Oynatıcı planlı geçişte
//! [`super::OutroEffect::EchoOut`] seçiliyse kullanır; varsayılan kapalı (sahibinin kör tercihine kadar). Vuruşun uzunluğu
//! dışarıdan verilir (planın ölçüsünden, [`super::planned::EnginePlan::beat_secs`]).
//!
//! - **Gönderimden önce çıkış girişe bit bit eşittir** (gecikme hattı boş, kuru ses aynen).
//! - **Yankıda bas yok:** gönderilen ses [`SEND_HIGHPASS_HZ`]'de yüksek geçiren süzgeçten geçer; yankı gelen şarkının
//!   basıyla çakışmaz.
//! - **Yankı pencerenin sonunda söner:** geri besleme, penceredeki son yankı [`TAIL_DB`]'de olacak biçimde seçilir
//!   ([`MIN_FEEDBACK`] … [`MAX_FEEDBACK`] arasına kırpılır); kısa pencerede kırpma yetmeyebileceği için yankı son vuruşta
//!   pencerenin sonunda sıfıra iner. Pencereden taşan kuyruk olmaz.
//! - Gönderim penceresinin kenarları ve kuru sesin kesilişi rampalıdır ([`RAMP_SECS`]); süzgeç gönderim bitince de
//!   çalışır (çınlaması kesilmez): tık yok.
//! - Yankının kopyaları üst üste binmez (gönderim tek vuruş, gecikme bir vuruş), kazancı ≤ 1: sinüs yükselmez. Gönderimin
//!   yüksek geçireni keskin kenarlı seste (kare) dalga biçiminde aşım yapar: en kötü durum 150–200 Hz'lik karede tepe
//!   girişin 1,85 katı (1 Hz – 2 kHz kare ve testere tarandı; bağımsız inceleme, 6 Aralık 2026). Çıkıştaki taşma koruması (−1 dBTP) her zaman açıktır; sınır testle tutulur.
//!
//! Saf hesap: dosya, kilit, oynatıcı durumu yok; ses iş parçacığına dokunulmaz (çözme iş parçacığında).

use crate::audio::Sample;

/// Gönderimin yüksek geçiren süzgeci (Hz).
pub const SEND_HIGHPASS_HZ: f64 = 150.0;
/// Pencerenin sonunda yankının en çok düzeyi (dB, ilk yankıya göre).
pub const TAIL_DB: f64 = -60.0;
/// Geri beslemenin sınırları: daha azı yankıyı tek tık gibi bırakır, daha çoğu uzun süre çınlar.
pub const MIN_FEEDBACK: f64 = 0.3;
pub const MAX_FEEDBACK: f64 = 0.7;
/// İlk yankının kuru sese göre kazancı.
pub const WET_GAIN: f64 = 0.8;
/// Kenar rampaları (saniye).
pub const RAMP_SECS: f64 = 0.01;

/// Yankılı çıkışın zamanlaması (pencere içindeki kare numaraları).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Schedule {
    len: usize,
    beat: usize,
    cut: usize,
    ramp: usize,
    feedback: f64,
}

impl Schedule {
    /// `len` karelik pencere ve `beat` karelik vuruş için. Kesme, pencerenin son çeyreğinin başından sonraki ilk vuruş
    /// sınırıdır (pencere bir ölçü başında başlar). Kesmeden sonra en az iki yankı sığmıyorsa ya da vuruş rampadan
    /// kısaysa `None`.
    pub fn new(sample_rate: u32, len: usize, beat: usize) -> Option<Self> {
        let ramp = ((RAMP_SECS * f64::from(sample_rate)).round() as usize).max(1);
        if beat < 4 * ramp {
            return None;
        }
        let cut = (len * 3 / 4).div_ceil(beat) * beat;
        let echoes = len.checked_sub(cut)? / beat;
        if echoes < 2 || cut < beat {
            return None;
        }
        let needed = (10f64.powf(TAIL_DB / 20.0) / WET_GAIN).powf(1.0 / (echoes - 1) as f64);
        Some(Self {
            len,
            beat,
            cut,
            ramp,
            feedback: needed.clamp(MIN_FEEDBACK, MAX_FEEDBACK),
        })
    }

    /// Gönderim payı: kesmeden önceki son vuruş, kenarları rampalı.
    fn send(&self, index: usize) -> f64 {
        let start = self.cut - self.beat;
        if index < start || index >= self.cut {
            0.0
        } else if index < start + self.ramp {
            smooth((index - start) as f64 / self.ramp as f64)
        } else if index + self.ramp > self.cut {
            smooth((self.cut - index) as f64 / self.ramp as f64)
        } else {
            1.0
        }
    }

    /// Kuru sesin payı: kesmeye kadar 1, kesmeden önceki rampada 1 → 0, sonra 0.
    fn dry(&self, index: usize) -> f64 {
        if index + self.ramp <= self.cut {
            1.0
        } else if index >= self.cut {
            0.0
        } else {
            smooth((self.cut - index) as f64 / self.ramp as f64)
        }
    }

    /// Yankının son sönümü: son vuruşta pencerenin sonunda 0.
    fn fade(&self, index: usize) -> f64 {
        let start = self.len.saturating_sub(self.beat);
        if index < start {
            1.0
        } else {
            smooth(self.len.saturating_sub(index) as f64 / self.beat as f64)
        }
    }

    pub fn cut_frame(&self) -> usize {
        self.cut
    }

    pub fn beat_frames(&self) -> usize {
        self.beat
    }

    pub fn feedback(&self) -> f64 {
        self.feedback
    }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gönderimin yüksek geçiren süzgeci: ikinci derece Butterworth (Simper TPT SVF).
#[derive(Debug, Clone, Copy)]
struct Highpass {
    a1: f64,
    a2: f64,
    a3: f64,
}

const DAMPING: f64 = std::f64::consts::SQRT_2;

impl Highpass {
    fn new(freq_hz: f64, sample_rate: f64) -> Self {
        let g = (std::f64::consts::PI * freq_hz / sample_rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + DAMPING));
        let a2 = g * a1;
        Self { a1, a2, a3: g * a2 }
    }

    fn process(&self, state: &mut [f64; 2], x: f64) -> f64 {
        let [ic1, ic2] = state;
        let v3 = x - *ic2;
        let v1 = self.a1 * *ic1 + self.a2 * v3;
        let v2 = *ic2 + self.a2 * *ic1 + self.a3 * v3;
        *ic1 = 2.0 * v1 - *ic1;
        *ic2 = 2.0 * v2 - *ic2;
        x - DAMPING * v1 - v2
    }
}

/// Giden şarkının yankılı çıkışı: kanal başına bir vuruşluk gecikme hattı (`new`'de ayrılır).
#[derive(Debug, Clone)]
pub struct EchoOut {
    schedule: Schedule,
    channels: usize,
    highpass: Highpass,
    /// Kanal başına süzgeç durumu.
    states: Vec<[f64; 2]>,
    /// Kanallar iç içe, `beat` kare.
    line: Vec<Sample>,
    /// Gecikme hattında sıradaki kare.
    position: usize,
}

impl EchoOut {
    pub fn new(sample_rate: u32, channels: usize, len: usize, beat: usize) -> Option<Self> {
        let schedule = Schedule::new(sample_rate, len, beat)?;
        let channels = channels.max(1);
        Some(Self {
            schedule,
            channels,
            highpass: Highpass::new(SEND_HIGHPASS_HZ, f64::from(sample_rate.max(1))),
            states: vec![[0.0; 2]; channels],
            line: vec![0.0; channels * beat],
            position: 0,
        })
    }

    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// Giden şarkının penceredeki bir dilimini (kanallar iç içe) yerinde işler; dilimler sırayla ve boşluksuz verilir.
    pub fn process_outgoing(&mut self, block: &mut [Sample], first_index: usize) {
        let schedule = self.schedule;
        let channels = self.channels;
        for (local, frame) in block.chunks_exact_mut(channels).enumerate() {
            let index = first_index + local;
            let (send, dry) = (schedule.send(index), schedule.dry(index));
            // Gecikme hattı boşken (gönderimden önce) kuru ses aynen: bit bit eşit.
            if send == 0.0 && dry == 1.0 && index < schedule.cut {
                continue;
            }
            let wet = WET_GAIN * schedule.fade(index);
            let base = self.position * channels;
            for (c, value) in frame.iter_mut().enumerate() {
                let delayed = self.line[base + c];
                // Süzgeç gönderim bitince de çalışır: çınlaması kesilirse yankıda tık olur.
                let input = self.highpass.process(&mut self.states[c], *value * send);
                self.line[base + c] = input + schedule.feedback * delayed;
                *value = dry * *value + wet * delayed;
            }
            self.position = (self.position + 1) % schedule.beat;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const RATE: u32 = 48_000;
    /// 120 BPM: vuruş 0,5 sn.
    const BEAT: usize = 24_000;
    /// 8 ölçü (32 vuruş).
    const LEN: usize = 32 * BEAT;

    fn sine(freq: f64, frames: usize, amp: f64) -> Vec<Sample> {
        (0..frames)
            .map(|n| amp * (2.0 * PI * freq * n as f64 / f64::from(RATE)).sin())
            .collect()
    }

    fn run(x: &[Sample], block: usize) -> Vec<Sample> {
        let mut echo = EchoOut::new(RATE, 1, LEN, BEAT).unwrap();
        let mut y = x.to_vec();
        for (k, chunk) in y.chunks_mut(block).enumerate() {
            echo.process_outgoing(chunk, k * block);
        }
        y
    }

    fn peak(x: &[Sample]) -> f64 {
        x.iter().fold(0.0f64, |m, v| m.max(v.abs()))
    }

    fn max_second_difference(x: &[Sample]) -> f64 {
        x.windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn zamanlama_son_ceyrekte_vurusa_oturur_geri_besleme_sinirli() {
        let s = Schedule::new(RATE, LEN, BEAT).unwrap();
        assert_eq!(s.cut_frame(), 24 * BEAT);
        assert_eq!(s.cut_frame() % BEAT, 0);
        // 8 yankı kalır; sonuncusu (7. kuvvet) −60 dB'de: geri besleme ≈ 0,385.
        let f = s.feedback();
        assert!((MIN_FEEDBACK..=MAX_FEEDBACK).contains(&f), "{f}");
        assert!(
            (20.0 * (WET_GAIN * f.powi(7)).log10() - TAIL_DB).abs() < 0.01,
            "{f}"
        );
        // Vuruşu tutmayan pencere (son çeyrek vuruşun ortasında başlar): kesme sonraki vuruşta.
        let odd = Schedule::new(RATE, 30 * BEAT + BEAT / 2, BEAT).unwrap();
        assert_eq!(odd.cut_frame() % BEAT, 0);
        assert!(odd.cut_frame() >= (30 * BEAT + BEAT / 2) * 3 / 4);
        // Kesmeden sonra iki yankı sığmıyor ya da vuruş çok kısa: yok.
        assert!(Schedule::new(RATE, 4 * BEAT, BEAT).is_none());
        assert!(Schedule::new(RATE, LEN, 100).is_none());
    }

    #[test]
    fn gonderimden_once_cikis_girise_bit_bit_esittir() {
        let x: Vec<Sample> = (0..LEN)
            .map(|n| 0.4 * ((n as f64) * 0.013).sin() + 0.2 * ((n as f64) * 0.71).cos())
            .collect();
        let y = run(&x, 480);
        let send_start = 23 * BEAT - (RAMP_SECS * f64::from(RATE)) as usize;
        assert_eq!(&y[..send_start], &x[..send_start]);
        assert_ne!(&y[24 * BEAT..], &x[24 * BEAT..]);
    }

    #[test]
    fn kesmeden_sonra_kuru_ses_yok_yankilar_vurusta_azalir() {
        // Yalnızca son vuruşta (gönderimde) ses var; kesmeden sonra duyulan her şey yankı.
        let mut x = vec![0.0; LEN];
        let tone = sine(1_000.0, BEAT, 0.5);
        x[23 * BEAT..24 * BEAT].copy_from_slice(&tone);
        // Kesmeden sonraki kuru ses: kesilmeseydi bu da duyulurdu.
        let after = sine(3_000.0, LEN - 24 * BEAT, 0.5);
        x[24 * BEAT..].copy_from_slice(&after);
        let y = run(&x, 1024);
        let f = Schedule::new(RATE, LEN, BEAT).unwrap().feedback();
        let ramp = (RAMP_SECS * f64::from(RATE)) as usize;
        let mut previous = None;
        for k in 0..8 {
            // k. yankı [24 + k] vuruşunda; kenarlardaki rampa dışı ortası.
            let start = (24 + k) * BEAT + 2 * ramp;
            let level = peak(&y[start..start + BEAT - 4 * ramp]);
            let expected = 0.5 * WET_GAIN * f.powi(k as i32);
            assert!(
                (level - expected).abs() < 0.02 * 0.5,
                "{k}. yankı {level} (beklenen {expected})"
            );
            if let Some(p) = previous {
                assert!(level < p);
            }
            previous = Some(level);
        }
        // 3 kHz'lik kuru ses kesmeden sonra yok: yankının (1 kHz) dışında enerji kalmaz. 3 kHz'lik bileşeni ölç.
        let window = &y[26 * BEAT..27 * BEAT];
        let (mut re, mut im) = (0.0, 0.0);
        for (n, v) in window.iter().enumerate() {
            let a = 2.0 * PI * 3_000.0 * n as f64 / f64::from(RATE);
            re += v * a.cos();
            im += v * a.sin();
        }
        let amp3k = 2.0 * (re * re + im * im).sqrt() / window.len() as f64;
        assert!(amp3k < 1e-4, "kesmeden sonra kuru ses: {amp3k}");
    }

    #[test]
    fn pencere_sonunda_kuyruk_altmis_db_altinda() {
        let x = sine(1_000.0, LEN, 0.5);
        let y = run(&x, 4096);
        let tail = peak(&y[LEN - BEAT / 2..]);
        assert!(20.0 * (tail / 0.5).log10() < TAIL_DB, "kuyruk {tail}");
    }

    #[test]
    fn yankida_bas_yok() {
        let x = sine(60.0, LEN, 0.5);
        let y = run(&x, 4096);
        let level = peak(&y[25 * BEAT..26 * BEAT]);
        assert!(20.0 * (level / 0.5).log10() < -20.0, "60 Hz yankı {level}");
    }

    #[test]
    fn sesi_yukseltmez_tik_yapmaz() {
        for freq in [200.0, 1_000.0, 5_000.0] {
            let x = sine(freq, LEN, 0.5);
            let y = run(&x, 999);
            assert!(peak(&y) <= 0.5 + 1e-9, "{freq} Hz: {}", peak(&y));
            let (dx, dy) = (max_second_difference(&x), max_second_difference(&y));
            assert!(
                dy <= 1.5 * dx,
                "{freq} Hz: ikinci fark {dy:e} > 1,5 × {dx:e}"
            );
        }
    }

    /// Keskin kenarlı seste yankının aşımı sınırlı kalır (bağımsız incelemenin bulgusu).
    #[test]
    fn kare_dalgada_yanki_asimi_sinirli() {
        for freq in [2.0, 30.0, 150.0, 200.0, 1_000.0] {
            let x: Vec<Sample> = (0..LEN)
                .map(|n| {
                    if (freq * n as f64 / f64::from(RATE)).fract() < 0.5 {
                        0.5
                    } else {
                        -0.5
                    }
                })
                .collect();
            let y = run(&x, 1000);
            assert!(y.iter().all(|v| v.is_finite()));
            assert!(peak(&y) <= 2.0 * 0.5, "{freq} Hz kare: tepe {}", peak(&y));
        }
    }

    #[test]
    fn kanallar_ayri_dilim_boyu_sonucu_degistirmez() {
        let left = sine(440.0, LEN, 0.5);
        let right = sine(2_000.0, LEN, 0.3);
        let mut stereo: Vec<Sample> = left
            .iter()
            .zip(&right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        let mut echo = EchoOut::new(RATE, 2, LEN, BEAT).unwrap();
        for (k, chunk) in stereo.chunks_mut(2 * 300).enumerate() {
            echo.process_outgoing(chunk, k * 300);
        }
        let (l, r): (Vec<Sample>, Vec<Sample>) =
            stereo.chunks_exact(2).map(|f| (f[0], f[1])).unzip();
        assert_eq!(l, run(&left, 7_777));
        assert_eq!(r, run(&right, 1));
    }
}
