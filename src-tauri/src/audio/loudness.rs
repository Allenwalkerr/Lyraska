//! Ses yüksekliği ölçümü (ITU-R BS.1770-4 / EBU R128) ve eşitleme kazancı.
//!
//! Her şarkının **bütünleşik ses yüksekliği** (LUFS: kulağın duyduğu ortalama yükseklik)
//! ve **gerçek tepe** seviyesi (dBTP: örnekler arasındaki tepeler dahil) analizde bir kez
//! ölçülür. Çalarken şarkı hedef yüksekliğe getirilir: bütün şarkılar aynı yükseklikte
//! çalar ve çok yüksek kaydedilmiş şarkılar kısıldığı için ekolayzere yer açılır.
//!
//! Ölçüm adımları (BS.1770-4):
//! 1. K-ağırlıklı süzgeç: kulağın tize duyarlılığını taklit eden raf + çok alçağı kesen süzgeç.
//! 2. 400 ms'lik bloklar (100 ms aralıkla, %75 örtüşen) için kanal ağırlıklı ortalama kare.
//! 3. Mutlak kapı (−70 LUFS) ve göreli kapı (kapıdan geçenlerin yüksekliği − 10 LU):
//!    sessiz bölümler ortalamayı düşürmez.
//!
//! Gerçek tepe, sinyal 4 kat (96 kHz üstünde 2 kat) sık örneklenerek bulunur: dijital
//! örnekler 0 dBFS'in altında kalsa da aralarında yeniden oluşan dalga tepesi aşabilir.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::Sample;

/// Eşitleme hedefi (LUFS). Yayın ve akış servislerinin ortak düzeyi.
pub const TARGET_LUFS: f64 = -14.0;
/// Eşitleme yükseltirken gerçek tepenin geçmeyeceği sınır (dBTP).
pub const PEAK_CEILING_DBTP: f64 = -1.0;
/// Mutlak kapı: bundan sessiz bloklar ölçüme girmez.
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
/// Göreli kapı: ilk ortalamanın bu kadar altındaki bloklar ölçüme girmez.
const RELATIVE_GATE_LU: f64 = -10.0;
/// BS.1770'te K-ağırlıklı ortalama karenin LUFS'e çevrilmesindeki sabit.
const OFFSET_DB: f64 = -0.691;
/// Gerçek tepe için ara değerleme süzgecinin her fazındaki katsayı sayısı.
const TAPS_PER_PHASE: usize = 12;

/// Bir şarkının ölçülen ses yüksekliği.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loudness {
    /// Bütünleşik ses yüksekliği (LUFS).
    pub integrated_lufs: f64,
    /// Gerçek tepe (dBTP).
    pub true_peak_dbtp: f64,
}

impl Loudness {
    /// Şarkıyı `target` yüksekliğine getiren kazanç (dB). Kısma her zaman tam yapılır;
    /// yükseltme, gerçek tepe [`PEAK_CEILING_DBTP`]'yi geçmeyecek kadar yapılır (sessiz
    /// kaydedilmiş ama tepeleri yüksek şarkılar bozulmasın).
    pub fn gain_db(&self, target: f64) -> f64 {
        let gain = target - self.integrated_lufs;
        if gain <= 0.0 {
            return gain;
        }
        gain.min((PEAK_CEILING_DBTP - self.true_peak_dbtp).max(0.0))
    }
}

/// Albümün ses yüksekliği (albüm modunda eşitleme: albümün bütün şarkıları aynı kazançla çalar,
/// şarkılar arasındaki yükseklik farkı korunur). `tracks`: (süre saniye, ölçüm). Bütünleşik
/// yükseklik süreyle ağırlıklı enerji ortalamasıdır; şarkıların ard arda ölçülmesine, bağıl kapı
/// (−10 LU) hiçbir şarkıyı dışarıda bırakmadığı sürece eşittir. Bu bir yaklaşım: çok sessiz bir ara
/// şarkı (albümden 10 LU'dan fazla alçak) tam ölçümde kapıdan düşer, burada albümü biraz alçaltır.
/// Tepe şarkıların en yükseği (yükseltme sınırı albümün tepesine göre). Süresi olmayan şarkı
/// sayılmaz; hiç şarkı yoksa `None`.
pub fn album_loudness(tracks: &[(f64, Loudness)]) -> Option<Loudness> {
    let mut energy = 0.0;
    let mut seconds = 0.0;
    let mut peak = f64::NEG_INFINITY;
    for &(secs, loudness) in tracks {
        // Tepe her ölçülmüş şarkıdan (süresi bilinmese de): yükseltme sınırı albümün en yüksek tepesi.
        if loudness.true_peak_dbtp.is_finite() {
            peak = peak.max(loudness.true_peak_dbtp);
        }
        // Süresi olmayan (0, eksi ya da NaN) ve ölçümü sonlu olmayan şarkı ortalamaya girmez.
        if secs.is_nan() || secs <= 0.0 || !loudness.integrated_lufs.is_finite() {
            continue;
        }
        energy += secs * 10f64.powf(loudness.integrated_lufs / 10.0);
        seconds += secs;
    }
    (seconds > 0.0).then(|| Loudness {
        integrated_lufs: 10.0 * (energy / seconds).log10(),
        true_peak_dbtp: peak,
    })
}

/// İkinci dereceden süzgeç (çift doğrusal dönüşümle tasarlanmış), doğrudan biçim I.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 2]) -> Self {
        Self {
            b,
            a,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// K-ağırlıklı süzgecin iki aşaması, her örnekleme hızı için (48 kHz'te BS.1770'teki
/// katsayıların aynısını verir; libebur128 ile aynı analog örnekten türetilir).
fn k_weighting(sample_rate: f64) -> [Biquad; 2] {
    // 1. aşama: ~1,7 kHz üstünü +4 dB yükselten raf (başın akustik etkisi).
    let (f0, gain_db, q) = (
        1_681.974_450_955_533,
        3.999_843_853_973_347,
        0.707_175_236_955_419_6,
    );
    let k = (PI * f0 / sample_rate).tan();
    let vh = 10f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad::new(
        [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    // 2. aşama: ~38 Hz altını kesen süzgeç (RLB).
    let (f0, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let k = (PI * f0 / sample_rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let highpass = Biquad::new(
        [1.0, -2.0, 1.0],
        [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    [shelf, highpass]
}

/// Bir kanalın gerçek tepesini bulan sık örnekleyici (çok fazlı, pencereli sinc).
#[derive(Debug, Clone)]
struct TruePeak {
    /// `phases[p][t]`: p. ara noktanın t. katsayısı.
    phases: Vec<[f64; TAPS_PER_PHASE]>,
    /// Bir fazın mutlak katsayı toplamı (en büyüğü): ara değer bunu aşamaz.
    max_gain: f64,
    history: [f64; TAPS_PER_PHASE],
    head: usize,
    peak: f64,
}

impl TruePeak {
    fn new(sample_rate: f64) -> Self {
        let factor = if sample_rate < 96_000.0 {
            4
        } else if sample_rate < 192_000.0 {
            2
        } else {
            1
        };
        let len = factor * TAPS_PER_PHASE;
        let center = (len as f64 - 1.0) / 2.0;
        let mut phases = vec![[0.0; TAPS_PER_PHASE]; factor];
        for n in 0..len {
            let x = (n as f64 - center) / factor as f64;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                (PI * x).sin() / (PI * x)
            };
            // Blackman penceresi: kısa süzgeçte geçirme bandı düz kalır.
            let w = 0.42 - 0.5 * (2.0 * PI * n as f64 / (len as f64 - 1.0)).cos()
                + 0.08 * (4.0 * PI * n as f64 / (len as f64 - 1.0)).cos();
            phases[n % factor][n / factor] = sinc * w;
        }
        // Her faz tek başına birim kazançlı olsun (düz sinyal aynen kalsın).
        for phase in &mut phases {
            let sum: f64 = phase.iter().sum();
            if sum.abs() > 1e-12 {
                for c in phase.iter_mut() {
                    *c /= sum;
                }
            }
        }
        let max_gain = phases
            .iter()
            .map(|p| p.iter().map(|c| c.abs()).sum::<f64>())
            .fold(0.0, f64::max);
        Self {
            phases,
            max_gain,
            history: [0.0; TAPS_PER_PHASE],
            head: 0,
            peak: 0.0,
        }
    }

    fn add(&mut self, x: f64) {
        self.history[self.head] = x;
        self.head = (self.head + 1) % TAPS_PER_PHASE;
        self.peak = self.peak.max(x.abs());
        // Ara değerler pencerenin en büyük örneğinin `max_gain` katını aşamaz: tepeye
        // yaklaşamayacak pencereler hesaplanmaz (ölçümü çok hızlandırır).
        let window_max = self.history.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if window_max * self.max_gain <= self.peak {
            return;
        }
        for phase in &self.phases {
            let mut sum = 0.0;
            for (t, &c) in phase.iter().enumerate() {
                // t = 0 en yeni örnek.
                let index = (self.head + TAPS_PER_PHASE - 1 - t) % TAPS_PER_PHASE;
                sum += c * self.history[index];
            }
            self.peak = self.peak.max(sum.abs());
        }
    }
}

/// Şarkı boyunca ses yüksekliğini ve gerçek tepeyi ölçer (analiz iş parçacığında).
#[derive(Debug, Clone)]
pub struct LoudnessMeter {
    /// Kanal başına K-ağırlıklı süzgeç ve ağırlık.
    filters: Vec<[Biquad; 2]>,
    weights: Vec<f64>,
    peaks: Vec<TruePeak>,
    /// 100 ms'lik alt blok uzunluğu (kare).
    hop: usize,
    /// Süren alt bloğun ağırlıklı kare toplamı ve kare sayısı.
    sub_sum: f64,
    sub_frames: usize,
    /// Son dört alt bloğun toplamları (400 ms'lik blok bunlardan oluşur).
    recent: [f64; 4],
    recent_count: usize,
    /// 400 ms'lik blokların ortalama kareleri.
    blocks: Vec<f64>,
    /// Blok oluşmayacak kadar kısa sesler için bütün sesin toplamı.
    total_sum: f64,
    total_frames: usize,
}

/// Çevre kanallarının ağırlığı (BS.1770-5: +1,5 dB).
const SURROUND_WEIGHT: f64 = 1.41;

/// Düzeni bilinmeyen `channels` kanallı sesin varsayılan düzeni (symphonia `Position` bitleri):
/// FLAC'ın ve Vorbis'in kanal sayısına göre düzeni (6 kanalda WAV'ınki de aynı).
fn default_layout(channels: usize) -> Option<u64> {
    use symphonia::core::audio::Position as P;
    let front = P::FRONT_LEFT | P::FRONT_RIGHT;
    let rear = P::REAR_LEFT | P::REAR_RIGHT;
    let side = P::SIDE_LEFT | P::SIDE_RIGHT;
    let layout = match channels {
        1 => P::FRONT_CENTER,
        2 => front,
        3 => front | P::FRONT_CENTER,
        4 => front | rear,
        5 => front | P::FRONT_CENTER | rear,
        6 => front | P::FRONT_CENTER | P::LFE1 | rear,
        7 => front | P::FRONT_CENTER | P::LFE1 | P::REAR_CENTER | side,
        8 => front | P::FRONT_CENTER | P::LFE1 | rear | side,
        _ => return None,
    };
    Some(layout.bits())
}

/// BS.1770-5 kanal ağırlıkları, kanalın yerine göre. `layout`: symphonia `Position` bitleri
/// (kanallar bit sırasıyla); bilinmiyorsa ya da kanal sayısını tutmuyorsa [`default_layout`].
///
/// Ek 1 Tablo 3: L, R, C 1,0; çevre (Ls, Rs) 1,41. Ek 3 Tablo 4 ve 5: yatayda 60°–120° arası
/// (yan ±90°, geniş ön ±60°) 1,41, geri kalanı (önler, arka 135°–180°, üstler) 1,0; LFE ölçüme
/// girmez. 5.x'in arka çifti (yan kanal yoksa) çevre kanalıdır (±110°); 7.1'de arka çift
/// ±135°'dedir, çevre yandır.
pub fn channel_weights(channels: usize, layout: Option<u64>) -> Vec<f64> {
    use symphonia::core::audio::Position as P;
    // Tek kanallı şarkı iki hoparlörden aynı çalınır: iki kanal sayılır. İki kanal her zaman
    // sol ve sağ çalınır.
    match channels {
        0 | 1 => return vec![2.0],
        2 => return vec![1.0, 1.0],
        _ => {}
    }
    let Some(mask) = layout
        .filter(|m| m.count_ones() as usize == channels)
        .or_else(|| default_layout(channels))
    else {
        // 8'den çok kanal, düzen bilinmiyor: 5.1'in sırası varsayılır.
        return (0..channels)
            .map(|c| match c {
                3 => 0.0,
                4 | 5 => SURROUND_WEIGHT,
                _ => 1.0,
            })
            .collect();
    };
    let lfe = (P::LFE1 | P::LFE2).bits();
    let side = (P::SIDE_LEFT | P::SIDE_RIGHT).bits();
    let wide = (P::FRONT_LEFT_WIDE | P::FRONT_RIGHT_WIDE).bits();
    let rear = (P::REAR_LEFT | P::REAR_RIGHT).bits();
    let rear_is_surround = mask & side == 0;
    (0..u64::BITS)
        .map(|b| 1u64 << b)
        .filter(|bit| mask & bit != 0)
        .map(|bit| {
            if bit & lfe != 0 {
                0.0
            } else if bit & (side | wide) != 0 || (bit & rear != 0 && rear_is_surround) {
                SURROUND_WEIGHT
            } else {
                1.0
            }
        })
        .collect()
}

impl LoudnessMeter {
    /// Düzeni bilinmeyen ses: kanal sayısının varsayılan düzeni ([`channel_weights`]).
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        Self::with_layout(sample_rate, channels, None)
    }

    /// `layout`: kanalların yeri ([`crate::audio::decode::TrackInfo::channel_layout`]).
    pub fn with_layout(sample_rate: u32, channels: usize, layout: Option<u64>) -> Self {
        let rate = f64::from(sample_rate.max(1));
        let channels = channels.max(1);
        let weights = channel_weights(channels, layout);
        Self {
            filters: vec![k_weighting(rate); channels],
            weights,
            peaks: vec![TruePeak::new(rate); channels],
            hop: ((rate * 0.1).round() as usize).max(1),
            sub_sum: 0.0,
            sub_frames: 0,
            recent: [0.0; 4],
            recent_count: 0,
            blocks: Vec::new(),
            total_sum: 0.0,
            total_frames: 0,
        }
    }

    /// Bir kare (her kanaldan bir örnek) ekler.
    pub fn add(&mut self, frame: &[Sample]) {
        let mut energy = 0.0;
        for (channel, &x) in frame.iter().enumerate().take(self.filters.len()) {
            let x = if x.is_finite() { x } else { 0.0 };
            self.peaks[channel].add(x);
            let [shelf, highpass] = &mut self.filters[channel];
            let y = highpass.process(shelf.process(x));
            energy += self.weights[channel] * y * y;
        }
        self.sub_sum += energy;
        self.sub_frames += 1;
        self.total_sum += energy;
        self.total_frames += 1;
        if self.sub_frames == self.hop {
            self.recent.rotate_left(1);
            self.recent[3] = self.sub_sum;
            self.recent_count += 1;
            self.sub_sum = 0.0;
            self.sub_frames = 0;
            if self.recent_count >= 4 {
                self.blocks
                    .push(self.recent.iter().sum::<f64>() / (4 * self.hop) as f64);
            }
        }
    }

    /// Ölçümü bitirir. Sessiz (ya da boş) seste `None`.
    pub fn finish(&self) -> Option<Loudness> {
        let to_lufs = |z: f64| OFFSET_DB + 10.0 * z.log10();
        let integrated = if self.blocks.is_empty() {
            // 400 ms'den kısa ses: bütünü tek blok sayılır.
            if self.total_frames == 0 {
                return None;
            }
            let z = self.total_sum / self.total_frames as f64;
            (to_lufs(z) > ABSOLUTE_GATE_LUFS).then(|| to_lufs(z))?
        } else {
            let gated: Vec<f64> = self
                .blocks
                .iter()
                .copied()
                .filter(|&z| z > 0.0 && to_lufs(z) > ABSOLUTE_GATE_LUFS)
                .collect();
            if gated.is_empty() {
                return None;
            }
            let relative =
                to_lufs(gated.iter().sum::<f64>() / gated.len() as f64) + RELATIVE_GATE_LU;
            let kept: Vec<f64> = gated
                .into_iter()
                .filter(|&z| to_lufs(z) > relative)
                .collect();
            if kept.is_empty() {
                return None;
            }
            to_lufs(kept.iter().sum::<f64>() / kept.len() as f64)
        };
        let peak = self.peaks.iter().map(|p| p.peak).fold(0.0, f64::max);
        Some(Loudness {
            integrated_lufs: integrated,
            true_peak_dbtp: 20.0 * peak.max(1e-12).log10(),
        })
    }
}

/// Kısa süreli ses yüksekliğinin penceresi (saniye; EBU R128 "S", Tech 3341).
pub const SHORT_TERM_WINDOW_SECS: f64 = 3.0;
/// Kısa süreli ses yüksekliğinin adımı (saniye; Tech 3341 en az 10 Hz ister).
pub const SHORT_TERM_HOP_SECS: f64 = 0.1;

/// Kısa süreli ses yüksekliği (LUFS; EBU R128 / Tech 3341 "S"): K-ağırlıklı, kanal ağırlıklı
/// ortalama kare, 3 sn'lik dikdörtgen pencere, 100 ms adım, kapısız. `i`. değer
/// `[i·0,1 sn, i·0,1 + 3 sn)` penceresidir (ilki sesin 3. saniyesinde biter); 3 sn'den kısa
/// seste boş. Sessiz pencere `−∞`. `samples` kanalları iç içe; kanal ağırlıkları kanal
/// sayısının varsayılan düzeninden ([`channel_weights`]).
pub fn short_term_loudness(samples: &[Sample], channels: usize, sample_rate: u32) -> Vec<f64> {
    let channels = channels.max(1);
    let rate = f64::from(sample_rate.max(1));
    let hop = ((rate * SHORT_TERM_HOP_SECS).round() as usize).max(1);
    let per_window = (SHORT_TERM_WINDOW_SECS / SHORT_TERM_HOP_SECS).round() as usize;
    let weights = channel_weights(channels, None);
    let mut filters = vec![k_weighting(rate); channels];
    // 100 ms'lik alt blokların ağırlıklı kare toplamları.
    let mut blocks = Vec::with_capacity(samples.len() / channels / hop + 1);
    let (mut sum, mut frames) = (0.0, 0usize);
    for frame in samples.chunks_exact(channels) {
        for ((&x, [shelf, highpass]), weight) in frame.iter().zip(&mut filters).zip(&weights) {
            let x = if x.is_finite() { x } else { 0.0 };
            let y = highpass.process(shelf.process(x));
            sum += weight * y * y;
        }
        frames += 1;
        if frames == hop {
            blocks.push(sum);
            sum = 0.0;
            frames = 0;
        }
    }
    blocks
        .windows(per_window)
        .map(|w| OFFSET_DB + 10.0 * (w.iter().sum::<f64>() / (per_window * hop) as f64).log10())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn kisa_sureli_yukseklik_ebu_3341_sinusu_ve_dikdortgen_pencere() {
        // Tech 3341 durum 1 ve 2: iki kanalda 1 kHz, −23 ve −33 dBFS sinüs → S = −23 ve −33 LUFS
        // (±0,1). Ardından 2 sn sessizlik: 3 sn'lik dikdörtgen pencerede sesin payı p iken
        // yükseklik 10·log10(p) kadar düşer.
        let mut samples = Vec::new();
        for (db, secs) in [(-23.0, 5.0), (-33.0, 5.0)] {
            let amp = 10f64.powf(db / 20.0);
            let start = samples.len() / 2;
            for n in 0..(secs * f64::from(RATE)) as usize {
                let v = amp * (2.0 * PI * 1000.0 * (start + n) as f64 / f64::from(RATE)).sin();
                samples.extend([v, v]);
            }
        }
        samples.extend(vec![0.0; 2 * 2 * RATE as usize]);
        let series = short_term_loudness(&samples, 2, RATE);
        // 12 sn ses, 100 ms adım: 120 − 30 + 1 pencere.
        assert_eq!(series.len(), 91);
        // [0, 3) … [2, 5): tamamen −23; [5, 8) … [7, 10): tamamen −33.
        for value in &series[..=20] {
            assert!((value + 23.0).abs() < 0.1, "{value}");
        }
        for value in &series[50..=70] {
            assert!((value + 33.0).abs() < 0.1, "{value}");
        }
        // Son pencere [9, 12): 1 sn −33, 2 sn sessizlik.
        let last = series[90];
        let want = -33.0 + 10.0 * (1.0f64 / 3.0).log10();
        assert!((last - want).abs() < 0.1, "{last} != {want}");
        // 3 sn'den kısa ses: pencere yok; sessizlik −∞.
        assert!(short_term_loudness(&samples[..2 * 48_000], 2, RATE).is_empty());
        let silent = short_term_loudness(&vec![0.0; 2 * 4 * 48_000], 2, RATE);
        assert_eq!(silent.len(), 11);
        assert!(silent.iter().all(|v| *v == f64::NEG_INFINITY));
    }

    /// `parts`: (saniye, dBFS) bölümleri; her bölüm 1 kHz sinüs, `channels` kanalda aynı.
    fn measure(rate: u32, channels: usize, freq: f64, parts: &[(f64, f64)]) -> Loudness {
        let mut meter = LoudnessMeter::new(rate, channels);
        let mut n = 0u64;
        for &(seconds, db) in parts {
            let amplitude = 10f64.powf(db / 20.0);
            for _ in 0..(seconds * f64::from(rate)) as usize {
                let x = amplitude * (2.0 * PI * freq * n as f64 / f64::from(rate)).sin();
                n += 1;
                meter.add(&vec![x; channels]);
            }
        }
        meter.finish().expect("ses var")
    }

    #[test]
    fn k_agirlikli_suzgec_48_khzde_standart_katsayilari_verir() {
        // BS.1770-4, Tablo 1 ve 2.
        let [shelf, highpass] = k_weighting(48_000.0);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-8;
        assert!(close(shelf.b[0], 1.535_124_859_586_97));
        assert!(close(shelf.b[1], -2.691_696_189_406_38));
        assert!(close(shelf.b[2], 1.198_392_810_852_85));
        assert!(close(shelf.a[0], -1.690_659_293_182_41));
        assert!(close(shelf.a[1], 0.732_480_774_215_85));
        assert!(close(highpass.a[0], -1.990_047_454_833_98));
        assert!(close(highpass.a[1], 0.990_072_250_366_21));
    }

    #[test]
    fn ebu_3341_durum_1_ve_2_sabit_sinus() {
        // Stereo 1 kHz sinüs −23 dBFS → −23,0 LUFS; −33 dBFS → −33,0 LUFS (±0,1).
        let a = measure(RATE, 2, 1000.0, &[(20.0, -23.0)]);
        assert!((a.integrated_lufs + 23.0).abs() < 0.1, "{a:?}");
        let b = measure(RATE, 2, 1000.0, &[(20.0, -33.0)]);
        assert!((b.integrated_lufs + 33.0).abs() < 0.1, "{b:?}");
    }

    #[test]
    fn ebu_3341_durum_3_4_5_kapilar() {
        // Durum 3: −36 / −23 / −36 dBFS (10 / 60 / 10 sn) → −23,0 LUFS (göreli kapı).
        let c3 = measure(
            RATE,
            2,
            1000.0,
            &[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)],
        );
        assert!((c3.integrated_lufs + 23.0).abs() < 0.1, "{c3:?}");
        // Durum 4: −72 / −36 / −23 / −36 / −72 dBFS → −23,0 LUFS (mutlak kapı da).
        let c4 = measure(
            RATE,
            2,
            1000.0,
            &[
                (10.0, -72.0),
                (10.0, -36.0),
                (60.0, -23.0),
                (10.0, -36.0),
                (10.0, -72.0),
            ],
        );
        assert!((c4.integrated_lufs + 23.0).abs() < 0.1, "{c4:?}");
        // Durum 5: −26 / −20 / −26 dBFS (20 / 20,1 / 20 sn) → −23,0 LUFS.
        let c5 = measure(
            RATE,
            2,
            1000.0,
            &[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)],
        );
        assert!((c5.integrated_lufs + 23.0).abs() < 0.1, "{c5:?}");
    }

    #[test]
    fn ebu_3341_durum_6_bes_kanal() {
        // 5.0 kanal 1 kHz sinüs, 20 sn; kanal başına tepe: L ve R −28, C −24, Ls ve Rs −30
        // dBFS → −23,0 LUFS (±0,1). Sıra FLAC/Vorbis'in 5 kanal düzeni: L, R, C, Ls, Rs.
        let levels = [-28.0, -28.0, -24.0, -30.0, -30.0];
        let mut meter = LoudnessMeter::new(RATE, 5);
        let mut frame = [0.0; 5];
        for n in 0..20 * RATE as usize {
            let x = (2.0 * PI * 1000.0 * n as f64 / f64::from(RATE)).sin();
            for (sample, db) in frame.iter_mut().zip(levels) {
                *sample = 10f64.powf(db / 20.0) * x;
            }
            meter.add(&frame);
        }
        let l = meter.finish().expect("ses var");
        assert!((l.integrated_lufs + 23.0).abs() < 0.1, "{l:?}");
    }

    /// EBU Tech 3341'in gerçek tepe toleransı: beklenenin +0,2 / −0,4 dB'i içinde.
    fn assert_true_peak(case: u32, rate: u32, l: Loudness, expected: f64) {
        assert!(
            l.true_peak_dbtp <= expected + 0.2 && l.true_peak_dbtp >= expected - 0.4,
            "durum {case}, {rate} Hz: {:.3} dBTP (beklenen {expected})",
            l.true_peak_dbtp
        );
    }

    /// Kenarları 10 ms'lik yükselen kosinüsle yumuşatılmış pencere (EBU: "10 ms fade-in ve
    /// fade-out").
    fn taper(n: usize, len: usize, fade: usize) -> f64 {
        let edge = n.min(len - 1 - n);
        if edge >= fade {
            1.0
        } else {
            0.5 - 0.5 * (PI * edge as f64 / fade as f64).cos()
        }
    }

    /// Stereo ölçüm (iki kanal aynı).
    fn measure_stereo(rate: u32, samples: &[f64]) -> Loudness {
        let mut meter = LoudnessMeter::new(rate, 2);
        for &x in samples {
            meter.add(&[x, x]);
        }
        meter.finish().expect("ses var")
    }

    #[test]
    fn ebu_3341_durum_15_19_gercek_tepe_sinusleri() {
        // (durum, frekansın fs'e bölümü, genlik, faz derecesi, beklenen dBTP). Faz sinüsün
        // fazıdır: fs/6'da 60° ile örnekler tepenin 1,25 dB altında kalır (kosinüs olsaydı
        // örneklerden biri tam tepeye düşer, durum anlamsızlaşırdı).
        let cases = [
            (15, 4.0, 0.50, 0.0, -6.0),
            (16, 4.0, 0.50, 45.0, -6.0),
            (17, 6.0, 0.50, 60.0, -6.0),
            (18, 8.0, 0.50, 67.5, -6.0),
            (19, 4.0, 1.41, 45.0, 3.0),
        ];
        for rate in [44_100, 48_000] {
            let len = rate as usize; // 1 sn: süre önemsiz (EBU)
            let fade = rate as usize / 100;
            for (case, divisor, amplitude, phase, expected) in cases {
                let samples: Vec<f64> = (0..len)
                    .map(|n| {
                        let angle = 2.0 * PI * n as f64 / divisor + phase * PI / 180.0;
                        amplitude * angle.sin() * taper(n, len, fade)
                    })
                    .collect();
                assert_true_peak(case, rate, measure_stereo(rate, &samples), expected);
            }
        }
    }

    /// EBU Tech 3341 durum 20–23'ün sinyali: 4·fs'de üretilen fs/6, 0,50 genlikli sinüs; içinde
    /// fazı iki yanda da kesintisiz süren tek bir fs/4, 1,00 genlikli dönem; alçak geçiren
    /// (örtüşme önleyici) süzgeçten geçmiş hâli, 4·fs'de. Durumlar bunu 0–3 örnek kaydırarak fs'e
    /// seyreltir.
    fn ebu_peak_restoration(rate: u32) -> Vec<f64> {
        let fast = 4 * rate as usize;
        // 0,5 sn (süre önemsiz).
        let len = fast / 2;
        // Tek dönem fs/6'nın sıfırdan yükselen geçişinde başlar (4·fs'de fs/6 dönemi 24 örnek):
        // faz da değer de kesintisiz kalır; dönem 16 örnek, tepesi tam 1,00.
        let burst = len / 2 - (len / 2) % 24;
        let fade = fast / 100;
        let mut phase = 0.0;
        let signal: Vec<f64> = (0..len)
            .map(|n| {
                let (cycles_per_sample, amplitude) = if (burst..burst + 16).contains(&n) {
                    (1.0 / 16.0, 1.0)
                } else {
                    (1.0 / 24.0, 0.5)
                };
                let x = amplitude * (2.0 * PI * phase).sin() * taper(n, len, fade);
                phase = (phase + cycles_per_sample).fract();
                x
            })
            .collect();
        // Örtüşme önleyici süzgeç: Blackman pencereli sinc, 511 katsayı, kesim 0,45·fs (fs/6
        // tonu geçirme bandında kalır, fs/2 üstü ≥ 70 dB bastırılır). Gecikme (510/2) düşülür:
        // süzülmüş sinyal üretilenle aynı ızgaradadır.
        const TAPS: usize = 511;
        let cutoff = 0.45 * f64::from(rate) / fast as f64;
        let center = (TAPS - 1) as f64 / 2.0;
        let mut kernel: Vec<f64> = (0..TAPS)
            .map(|i| {
                let m = i as f64 - center;
                let sinc = if m == 0.0 {
                    2.0 * cutoff
                } else {
                    (2.0 * PI * cutoff * m).sin() / (PI * m)
                };
                let w = 0.42 - 0.5 * (2.0 * PI * i as f64 / (TAPS - 1) as f64).cos()
                    + 0.08 * (4.0 * PI * i as f64 / (TAPS - 1) as f64).cos();
                sinc * w
            })
            .collect();
        let sum: f64 = kernel.iter().sum();
        kernel.iter_mut().for_each(|c| *c /= sum);
        let half = TAPS / 2;
        (0..len)
            .map(|n| {
                kernel
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &c)| (n + half).checked_sub(i).map(|j| (j, c)))
                    .filter(|&(j, _)| j < len)
                    .map(|(j, c)| c * signal[j])
                    .sum()
            })
            .collect()
    }

    #[test]
    fn ebu_3341_durum_20_23_tepe_yeniden_kurulumu() {
        for rate in [44_100, 48_000] {
            let filtered = ebu_peak_restoration(rate);
            // Belge süzgeci tanımlamaz; süzgeç tepeyi biraz alçaltır (~0,15 dB). Ölçer belgenin
            // sınırlarına ek olarak üretecin kendi tepesini (4·fs'de süzülmüş sinyalinkini) de
            // 0,25 dB içinde bulmalı: test süzgeci değil ölçeri sınasın.
            let reference = 20.0 * filtered.iter().fold(0.0f64, |m, x| m.max(x.abs())).log10();
            for offset in 0..4 {
                let samples: Vec<f64> = filtered.iter().skip(offset).step_by(4).copied().collect();
                let case = 20 + offset as u32;
                let l = measure_stereo(rate, &samples);
                assert_true_peak(case, rate, l, 0.0);
                assert!(
                    (l.true_peak_dbtp - reference).abs() <= 0.25,
                    "durum {case}, {rate} Hz: ölçer {:.3}, üretecin tepesi {reference:.3} dBTP",
                    l.true_peak_dbtp
                );
            }
        }
    }

    #[test]
    fn genis_on_kanallar_cevre_agirliginda() {
        use symphonia::core::audio::Position as P;
        // BS.1770-5 Tablo 4 ve 5: M±060 (geniş ön, Dolby'nin Lw/Rw'si) 60°–120° aralığındadır: 1,41.
        let layout = P::FRONT_LEFT
            | P::FRONT_RIGHT
            | P::FRONT_CENTER
            | P::LFE1
            | P::SIDE_LEFT
            | P::SIDE_RIGHT
            | P::FRONT_LEFT_WIDE
            | P::FRONT_RIGHT_WIDE;
        assert_eq!(
            channel_weights(8, Some(layout.bits())),
            [1.0, 1.0, 1.0, 0.0, 1.41, 1.41, 1.41, 1.41]
        );
    }

    #[test]
    fn her_ornekleme_hizinda_ayni_sonuc() {
        for rate in [22_050, 44_100, 48_000, 96_000, 192_000] {
            let l = measure(rate, 2, 1000.0, &[(10.0, -23.0)]);
            assert!((l.integrated_lufs + 23.0).abs() < 0.1, "{rate} Hz: {l:?}");
        }
    }

    #[test]
    fn tek_kanalli_sarki_iki_hoparlorde_calindigi_gibi_olculur() {
        let mono = measure(RATE, 1, 1000.0, &[(10.0, -23.0)]);
        let stereo = measure(RATE, 2, 1000.0, &[(10.0, -23.0)]);
        assert!((mono.integrated_lufs - stereo.integrated_lufs).abs() < 0.01);
    }

    #[test]
    fn dort_yuz_ms_den_kisa_ses_tek_blok_olculur() {
        // Ne EBU Tech 3341 ne BS.1770 400 ms'den kısa ses için bir değer tanımlar (ölçüm 400 ms'lik
        // bloklarla yapılır). Sesin bütününü tek blok saymak projenin kararıdır: kısa ses de
        // eşitlensin. İlk blok dördüncü 100 ms'lik alt blokla oluşur; 0,3 sn'lik seste hiç blok
        // yoktur. Sinyal durum 1'inki (stereo 1 kHz, −23 dBFS), süresi kısa; beklenen −23,0 LUFS
        // (±0,1), çünkü sabit sinüste tek bloğun ortalaması 400 ms'lik bloklarınkiyle aynıdır.
        let short = measure(RATE, 2, 1000.0, &[(0.3, -23.0)]);
        assert!((short.integrated_lufs + 23.0).abs() < 0.1, "{short:?}");
    }

    #[test]
    fn sessizlik_olculmez() {
        let mut meter = LoudnessMeter::new(RATE, 2);
        for _ in 0..RATE {
            meter.add(&[0.0, 0.0]);
        }
        assert_eq!(meter.finish(), None);
        assert_eq!(LoudnessMeter::new(RATE, 2).finish(), None);
    }

    #[test]
    fn gercek_tepe_ornekler_arasindaki_tepeyi_bulur() {
        // fs/4'te 45° kaydırılmış tam ölçekli sinüs: örnekler ±0,707'de (−3,01 dBFS),
        // dalganın tepesi 0 dBTP'dir.
        let mut meter = LoudnessMeter::new(RATE, 1);
        for n in 0..RATE {
            let x = (PI / 2.0 * f64::from(n) + PI / 4.0).sin();
            meter.add(&[x]);
        }
        let l = meter.finish().unwrap();
        assert!(l.true_peak_dbtp > -0.3 && l.true_peak_dbtp < 0.2, "{l:?}");
        // Alçak frekansta gerçek tepe örnek tepesiyle aynıdır.
        let low = measure(RATE, 2, 997.0, &[(2.0, -6.0)]);
        assert!((low.true_peak_dbtp + 6.0).abs() < 0.05, "{low:?}");
    }

    #[test]
    fn esitleme_kazanci() {
        let loud = Loudness {
            integrated_lufs: -8.0,
            true_peak_dbtp: 0.0,
        };
        assert_eq!(loud.gain_db(TARGET_LUFS), -6.0, "yüksek şarkı kısılır");
        let quiet = Loudness {
            integrated_lufs: -20.0,
            true_peak_dbtp: -10.0,
        };
        assert_eq!(
            quiet.gain_db(TARGET_LUFS),
            6.0,
            "boşluğu olan sessiz şarkı yükseltilir"
        );
        let dynamic = Loudness {
            integrated_lufs: -20.0,
            true_peak_dbtp: -3.0,
        };
        assert_eq!(dynamic.gain_db(TARGET_LUFS), 2.0, "tepe −1 dBTP'yi geçmez");
        let clipped = Loudness {
            integrated_lufs: -16.0,
            true_peak_dbtp: 0.5,
        };
        assert_eq!(
            clipped.gain_db(TARGET_LUFS),
            0.0,
            "tepesi zaten yüksekse yükseltilmez"
        );
    }

    #[test]
    fn albumun_yuksekligi_ard_arda_olcumle_ayni() {
        // İki "şarkı": 10 sn −18 dBFS ve 30 sn −14 dBFS (ikisi de bağıl kapının üstünde).
        let a = measure(RATE, 2, 1000.0, &[(10.0, -18.0)]);
        let b = measure(RATE, 2, 1000.0, &[(30.0, -14.0)]);
        let together = measure(RATE, 2, 1000.0, &[(10.0, -18.0), (30.0, -14.0)]);
        let album = album_loudness(&[(10.0, a), (30.0, b)]).unwrap();
        assert!(
            (album.integrated_lufs - together.integrated_lufs).abs() < 0.05,
            "albüm {} ↔ ard arda {}",
            album.integrated_lufs,
            together.integrated_lufs
        );
        // Tepe şarkıların en yükseği.
        assert_eq!(album.true_peak_dbtp, a.true_peak_dbtp.max(b.true_peak_dbtp));
        // Daha uzun ve daha yüksek şarkı ağırlıklı: albüm ikisinin arasında, yükseğe yakın.
        assert!(
            album.integrated_lufs > a.integrated_lufs && album.integrated_lufs < b.integrated_lufs
        );
        assert!(
            b.integrated_lufs - album.integrated_lufs < album.integrated_lufs - a.integrated_lufs
        );
    }

    #[test]
    fn albumde_suresiz_ve_olculmemis_sarki_sayilmaz() {
        let l = |lufs: f64, peak: f64| Loudness {
            integrated_lufs: lufs,
            true_peak_dbtp: peak,
        };
        assert_eq!(album_loudness(&[]), None);
        assert_eq!(album_loudness(&[(0.0, l(-10.0, -1.0))]), None);
        let one = album_loudness(&[(60.0, l(-12.0, -2.0)), (0.0, l(-3.0, 0.0))]).unwrap();
        assert!((one.integrated_lufs + 12.0).abs() < 1e-12);
        assert!(album_loudness(&[(60.0, l(f64::NEG_INFINITY, -2.0))]).is_none());
        // Süresi bilinmeyen şarkı ortalamaya girmez ama tepesi albümün tepesidir (yükseltme sınırı).
        let peaked = album_loudness(&[(60.0, l(-12.0, -2.0)), (0.0, l(-8.0, 0.5))]).unwrap();
        assert_eq!(peaked.true_peak_dbtp, 0.5);
    }
}
