//! Geçiş ön denetimi (yol haritası F5, "çalmadan önce dinleyen DJ"; yöntem ve kabul ölçütleri ölçümden önce:
//! `docs/dj/F5-ON-DENETIM.md`). Planın üst üste koyacağı iki bölüm **sesten** dinlenir: iki şarkının kick bandındaki
//! başlangıç zarfları çalma saatine getirilir ve örtüşmenin dört penceresinde çapraz ilintiyle aradaki gecikme ölçülür.
//! Analizin ızgarası yanlışsa (yarım vuruş, kayan ızgara, tempo hatası) motor planı kusursuz uygulasa da kick'ler üst
//! üste binmez; bu denetim onu duyulmadan yakalar.
//!
//! - **Zarf:** Hann penceresi (48 kHz'de 2048 örnek), adım 48 kHz'de 256 örnek (5,3 ms); 100–400 Hz bandının
//!   ortalama gücü `E = ln(1 + C·P)`, başlangıç gücü `O = max(0, E[n] − E[n−1])`. Bant kick'in vuruşu (punch) ve
//!   tıkıdır; sürekli sub-bas (< 90 Hz) dışarıda kalır: kick'in gövdesiyle vuru yapıp enerjinin yükseliş anını kaydırır
//!   (geliştirmede 40–160 Hz bandı bazı bas fazlarında 151 ms yanıldı; `docs/dj/F5-ON-DENETIM.md` §5). Bant yalnızca bu birkaç DFT kutusu
//!   olduğu için doğrudan hesaplanır (FFT gerekmez). Kare zamanı pencerenin ortasıdır: iki şarkının pencereleri farklı
//!   uzunlukta olsa da (44,1 / 48 kHz) ikisi de ortaya göre simetrik, gecikmenin tepesi kaymaz.
//! - **Zaman tabanı:** gelenin zarfı şarkı zamanında; çalma zamanına `b(t) = O_b(t_b + s·t)` (motorun varispeed'iyle
//!   aynı eşleme), doğrusal ara değerle.
//! - **Gecikme:** iki zarf ortak saatte aynı Gauss çekirdeğiyle yumuşatılır ([`SMOOTH_SIGMA_FRAMES`]); her pencerede
//!   `|τ| ≤ T/2` için Pearson ilintisi; tepenin kesirli yeri komşu üç noktadan parabolle.
//!   Bütün vuruş kayması ritimden ayırt edilemez; onu ölçü ve cümle hizası (planlayıcı) çözer.
//! - **Hüküm:** ölçülebilir (iki zarf da değişken, tepe ≥ [`MIN_PEAK`], ters faza göre fark ≥ [`MIN_CONTRAST`])
//!   pencere sayısı [`MIN_MEASURABLE`]'dan azsa "ölçülemedi"; değilse en büyük `|τ|` ≤ [`MAX_LAG_MS`] ise "geçti",
//!   aksi halde "kaldı".
//!
//! Saf hesap: dosya, kilit, oynatıcı durumu yok; ürünün oynatıcısına henüz bağlı değil.

use super::planned::MAX_OVERLAP_SECS;
use crate::audio::Sample;
use std::f64::consts::PI;

/// Kick'in vuruş ve tık bandı (Hz); sürekli sub-bas dışarıda.
pub const BAND_LOW_HZ: f64 = 100.0;
pub const BAND_HIGH_HZ: f64 = 400.0;
/// 48 kHz'deki pencere ve adım (örnek); başka hızda aynı süreye ölçeklenir.
pub const WINDOW_AT_48K: usize = 2048;
pub const HOP_AT_48K: usize = 256;
/// Log sıkıştırmanın katsayısı.
pub const COMPRESSION: f64 = 1e6;
/// Örtüşmenin bölündüğü pencere sayısı.
pub const WINDOWS: usize = 4;
/// Kabul edilen en büyük gecikme (ms): M2'nin vuruş farkı hedefi.
pub const MAX_LAG_MS: f64 = 10.0;
/// Ölçülebilir pencerenin en küçük ilinti tepesi.
pub const MIN_PEAK: f64 = 0.3;
/// Tepenin ters fazdaki (yarım vuruş ötedeki) ilintiden en az bu kadar yüksek olması.
pub const MIN_CONTRAST: f64 = 0.1;
/// "Geçti" ya da "kaldı" demek için gereken en az ölçülebilir pencere.
pub const MIN_MEASURABLE: usize = 2;
/// Ortak saatteki zarfların Gauss yumuşatması (kare; 48 kHz'de 2 kare ≈ 10,7 ms). Başlangıç zarfı tek karelik
/// iğnelerdir; iki şarkının kare ızgarası farklıysa (44,1 / 48 kHz) iğneler kesirli kayar ve ilinti çöker. Aynı
/// simetrik çekirdek iki yana uygulanınca tepenin yeri korunur: `(g⋆a) ⋆ (g⋆b) = (g⋆g) ⋆ (a⋆b)`.
pub const SMOOTH_SIGMA_FRAMES: f64 = 2.0;

const REFERENCE_RATE: f64 = 48_000.0;
/// Kabul edilen örnekleme hızı; dışı "ölçülemedi".
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
/// En uzun vuruş (30 BPM) ve örtüşme ([`MAX_OVERLAP_SECS`], motorunki): bellek sınırlı kalsın.
const MAX_BEAT_SECS: f64 = 2.0;

/// Bir şarkının çözülmüş bölümü (tek kanal).
#[derive(Debug, Clone, Copy)]
pub struct Excerpt<'a> {
    pub mono: &'a [Sample],
    pub sample_rate: u32,
    /// İlk örneğin şarkı zamanı (saniye).
    pub start_secs: f64,
}

/// Denetlenen plan: zamanlar şarkı zamanında, örtüşme ve vuruş çalma zamanında.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alignment {
    pub out_at_secs: f64,
    pub in_at_secs: f64,
    pub overlap_secs: f64,
    /// Gelenin çalma hızı.
    pub speed: f64,
    pub beat_secs: f64,
}

/// Denetimin hükmü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Vuruşlar sesle doğrulandı.
    Pass,
    /// En az bir pencerede kick'ler [`MAX_LAG_MS`]'den fazla kayık.
    Fail,
    /// Ritim sesle doğrulanamadı (ritimsiz bölüm, sessizlik).
    Inconclusive,
}

/// Bir pencerenin ölçümü.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowLag {
    /// Gelenin gidene göre gecikmesi (ms; artı: gelen geç kalıyor). Ölçülemediyse `None`.
    pub lag_ms: Option<f64>,
    pub peak: f64,
    pub contrast: f64,
}

/// Denetimin raporu.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub verdict: Verdict,
    pub windows: Vec<WindowLag>,
    /// Ölçülebilir pencerelerde en büyük `|gecikme|` (ms).
    pub worst_ms: Option<f64>,
    /// Son ve ilk ölçülebilir pencerenin gecikme farkı (ms): tempo hatasının birikmesi.
    pub drift_ms: Option<f64>,
}

/// Başlangıç zarfı: kare başına değer, kare zamanı = `first_secs + n / fps`.
#[derive(Debug, Clone)]
pub struct Envelope {
    pub values: Vec<f64>,
    pub fps: f64,
    pub first_secs: f64,
}

impl Envelope {
    /// `secs` (şarkı zamanı) anındaki değer, doğrusal ara değerle; zarfın dışı 0.
    pub fn at(&self, secs: f64) -> f64 {
        let x = (secs - self.first_secs) * self.fps;
        // Zarfın sonundan ötesi 0; dizin hesabı taşmasın diye önce (bağımsız inceleme).
        if !x.is_finite() || x < 0.0 || x >= self.values.len() as f64 {
            return 0.0;
        }
        let i = x.floor() as usize;
        match (self.values.get(i), self.values.get(i + 1)) {
            (Some(&a), Some(&b)) => a + (b - a) * (x - i as f64),
            (Some(&a), None) if x == i as f64 => a,
            _ => 0.0,
        }
    }
}

/// Kick bandının başlangıç zarfı.
pub fn kick_envelope(excerpt: &Excerpt) -> Envelope {
    // Aşırı hız pencereyi ve tabloları sınırsız büyütürdü (bağımsız inceleme): boş zarf, sonuç "ölçülemedi".
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&excerpt.sample_rate) {
        return Envelope {
            values: Vec::new(),
            fps: 1.0,
            first_secs: excerpt.start_secs,
        };
    }
    let rate = f64::from(excerpt.sample_rate);
    let scale = rate / REFERENCE_RATE;
    let window = ((WINDOW_AT_48K as f64 * scale).round() as usize).max(16);
    let hop = ((HOP_AT_48K as f64 * scale).round() as usize).max(1);
    let bin_hz = rate / window as f64;
    let first_bin = (BAND_LOW_HZ / bin_hz).ceil().max(1.0) as usize;
    let last_bin = ((BAND_HIGH_HZ / bin_hz).floor() as usize).max(first_bin);
    let hann: Vec<f64> = (0..window)
        .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f64 / window as f64).cos())
        .collect();
    // Tam ölçekli sinüs ≈ 1 olsun diye: |X| ≈ A · Σw / 2.
    let norm = 2.0 / hann.iter().sum::<f64>();
    // Kutu başına pencereli cos/sin tabloları.
    let tables: Vec<(Vec<f64>, Vec<f64>)> = (first_bin..=last_bin)
        .map(|k| {
            let w = 2.0 * PI * k as f64 / window as f64;
            (0..window)
                .map(|n| {
                    let (s, c) = (w * n as f64).sin_cos();
                    (hann[n] * c, hann[n] * s)
                })
                .unzip()
        })
        .collect();
    let frames = if excerpt.mono.len() >= window {
        (excerpt.mono.len() - window) / hop + 1
    } else {
        0
    };
    let mut values = Vec::with_capacity(frames);
    let mut previous = None;
    for f in 0..frames {
        let block = &excerpt.mono[f * hop..f * hop + window];
        let power = tables
            .iter()
            .map(|(cos, sin)| {
                let (mut re, mut im) = (0.0, 0.0);
                for ((x, c), s) in block.iter().zip(cos).zip(sin) {
                    re += x * c;
                    im += x * s;
                }
                (re * re + im * im) * norm * norm
            })
            .sum::<f64>()
            / tables.len() as f64;
        let energy = (1.0 + COMPRESSION * power).ln();
        values.push(previous.map_or(0.0, |p: f64| (energy - p).max(0.0)));
        previous = Some(energy);
    }
    Envelope {
        values,
        fps: rate / hop as f64,
        first_secs: excerpt.start_secs + (window as f64 / 2.0) / rate,
    }
}

/// Planın üst üste koyduğu iki bölümün kick hizasını denetler.
pub fn check(outgoing: &Excerpt, incoming: &Excerpt, plan: &Alignment) -> Report {
    let a = kick_envelope(outgoing);
    let b = kick_envelope(incoming);
    check_envelopes(&a, &b, plan)
}

/// [`check`]'in zarf üzerinden hesabı (zarflar ayrıca hesaplandıysa).
pub fn check_envelopes(a: &Envelope, b: &Envelope, plan: &Alignment) -> Report {
    let inconclusive = |windows| Report {
        verdict: Verdict::Inconclusive,
        windows,
        worst_ms: None,
        drift_ms: None,
    };
    let sane = [
        plan.out_at_secs,
        plan.in_at_secs,
        plan.overlap_secs,
        plan.speed,
        plan.beat_secs,
    ]
    .iter()
    .all(|x| x.is_finite())
        && plan.overlap_secs > 0.0
        && plan.overlap_secs <= MAX_OVERLAP_SECS
        && plan.speed > 0.0
        && plan.beat_secs > 0.0
        && plan.beat_secs <= MAX_BEAT_SECS;
    if !sane {
        return inconclusive(Vec::new());
    }
    // Ortak çalma saati: gidenin zarfının adımı.
    let step = 1.0 / a.fps;
    let max_lag = ((plan.beat_secs / 2.0) / step).floor() as isize;
    let n = (plan.overlap_secs / step).floor() as isize;
    if max_lag < 1 || n < WINDOWS as isize * 4 {
        return inconclusive(Vec::new());
    }
    // t = i·step çalma saniyesi; gelen `±max_lag` kadar kaydırılabilsin diye iki yana pay.
    let out_at = |i: isize| a.at(plan.out_at_secs + i as f64 * step);
    let in_at = |i: isize| b.at(plan.in_at_secs + plan.speed * i as f64 * step);
    let xs = smooth(&(0..n).map(out_at).collect::<Vec<f64>>());
    let ys = smooth(&(-max_lag..n + max_lag).map(in_at).collect::<Vec<f64>>());
    let y = |i: isize| ys[(i + max_lag) as usize];

    let per = n / WINDOWS as isize;
    let windows: Vec<WindowLag> = (0..WINDOWS as isize)
        .map(|k| {
            let (from, to) = (k * per, (k + 1) * per);
            let r = |lag: isize| pearson(&xs[from as usize..to as usize], |i| y(from + i + lag));
            let lags: Vec<f64> = (-max_lag..=max_lag).map(r).collect();
            measure_window(&lags, max_lag, step)
        })
        .collect();
    let measured: Vec<f64> = windows.iter().filter_map(|w| w.lag_ms).collect();
    if measured.len() < MIN_MEASURABLE {
        return inconclusive(windows);
    }
    let worst = measured.iter().fold(0.0f64, |m, l| m.max(l.abs()));
    let drift = measured.last().copied().unwrap_or(0.0) - measured.first().copied().unwrap_or(0.0);
    Report {
        verdict: if worst <= MAX_LAG_MS {
            Verdict::Pass
        } else {
            Verdict::Fail
        },
        windows,
        worst_ms: Some(worst),
        drift_ms: Some(drift),
    }
}

/// [`SMOOTH_SIGMA_FRAMES`]'lik Gauss yumuşatması (±3σ; dizinin dışı 0 sayılır).
fn smooth(values: &[f64]) -> Vec<f64> {
    let reach = (3.0 * SMOOTH_SIGMA_FRAMES).ceil() as isize;
    let kernel: Vec<f64> = (-reach..=reach)
        .map(|k| (-0.5 * (k as f64 / SMOOTH_SIGMA_FRAMES).powi(2)).exp())
        .collect();
    let total: f64 = kernel.iter().sum();
    let len = values.len() as isize;
    (0..len)
        .map(|i| {
            (-reach..=reach)
                .filter(|k| (0..len).contains(&(i + k)))
                .map(|k| values[(i + k) as usize] * kernel[(k + reach) as usize])
                .sum::<f64>()
                / total
        })
        .collect()
}

/// Pearson ilintisi: `xs[i]` ile `y(i)`; değişkenlik yoksa 0.
fn pearson(xs: &[f64], y: impl Fn(isize) -> f64) -> f64 {
    let len = xs.len() as f64;
    let ys: Vec<f64> = (0..xs.len() as isize).map(y).collect();
    let (mx, my) = (xs.iter().sum::<f64>() / len, ys.iter().sum::<f64>() / len);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in xs.iter().zip(&ys) {
        let (dx, dy) = (x - mx, y - my);
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    let denominator = (sxx * syy).sqrt();
    if denominator > 1e-18 {
        sxy / denominator
    } else {
        0.0
    }
}

/// İlinti eğrisinden (`lags[j]`, gecikme `j − max_lag` adım) pencerenin ölçümü.
fn measure_window(lags: &[f64], max_lag: isize, step: f64) -> WindowLag {
    let Some((best, &peak)) = lags.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)) else {
        return WindowLag {
            lag_ms: None,
            peak: 0.0,
            contrast: 0.0,
        };
    };
    // Parabolle kesirli tepe (kenarda değilse).
    let offset = match (best.checked_sub(1).map(|i| lags[i]), lags.get(best + 1)) {
        (Some(left), Some(&right)) => {
            let curvature = left - 2.0 * peak + right;
            if curvature < 0.0 {
                (0.5 * (left - right) / curvature).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    let lag_steps = best as f64 - max_lag as f64 + offset;
    // Ters faz: tepeden yarım vuruş öte (aralığın içinde kalan yana).
    let anti = if lag_steps >= 0.0 {
        best as isize - max_lag
    } else {
        best as isize + max_lag
    };
    let anti_value = lags
        .get(anti.clamp(0, lags.len() as isize - 1) as usize)
        .copied()
        .unwrap_or(peak);
    let contrast = peak - anti_value;
    let measurable = peak >= MIN_PEAK && contrast >= MIN_CONTRAST;
    WindowLag {
        // Artı: gelenin kick'i `lag` adım sonra (gelen geç kalıyor).
        lag_ms: measurable.then_some(lag_steps * step * 1000.0),
        peak,
        contrast,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bağımsız incelemenin bulguları (6 Aralık 2026): çok büyük zamanda `at` taşıyordu (testte panik); sınırsız
    /// örtüşme petabaytlarca bellek istiyordu (SIGABRT).
    #[test]
    fn asiri_girdiler_panik_ve_sinirsiz_bellek_yapmaz() {
        let e = Envelope {
            values: vec![1.0; 10],
            fps: 187.5,
            first_secs: 0.0,
        };
        assert_eq!(e.at(1e30), 0.0);
        assert_eq!(e.at(f64::MAX), 0.0);
        for (overlap_secs, beat_secs) in [(1e12, 0.5), (30.0, 1e9), (f64::MAX, 0.5)] {
            let plan = Alignment {
                out_at_secs: 0.0,
                in_at_secs: 0.0,
                overlap_secs,
                speed: 1.0,
                beat_secs,
            };
            assert_eq!(
                check_envelopes(&e, &e, &plan).verdict,
                Verdict::Inconclusive
            );
        }
        let silent = vec![0.0; 1_000];
        for sample_rate in [0, 1, u32::MAX] {
            let env = kick_envelope(&Excerpt {
                mono: &silent,
                sample_rate,
                start_secs: 0.0,
            });
            assert!(env.values.len() <= 1_000, "{sample_rate} Hz");
        }
    }

    /// Gerçekçi kick'li sentetik şarkı (tek kanal). `crossfade::synthetic`'in kick'i saf 60 Hz sinüstür: altındaki
    /// 55 Hz bas ters fazda başlayınca kick'in ilk ~50 ms'sini söndürür ve bandın enerjisi geç yükselir (ölçüldü:
    /// iki şarkının bas fazı farklıysa ≈ 8,5 ms sabit sapma). Gerçek kick böyle değildir: perdesi hızla iner
    /// (150 → 50 Hz, 30 ms) ve başında kısa, tiz bir tık vardır. Burada ikisi de var; bas sürekli 55 Hz (kick'e yakın,
    /// kötü durum), hi-hat (gürültü patlaması) vuruş arasında, zemin gürültüsü.
    #[derive(Debug, Clone)]
    struct Track {
        rate: u32,
        bpm: f64,
        first_beat_secs: f64,
        kick_amp: f64,
        hat_amp: f64,
        seed: u64,
    }

    const SECONDS: f64 = 40.0;

    fn track(bpm: f64, first_beat_secs: f64, rate: u32, seed: u64) -> Track {
        Track {
            rate,
            bpm,
            first_beat_secs,
            kick_amp: 0.5,
            hat_amp: 0.08,
            seed,
        }
    }

    impl Track {
        fn samples(&self) -> Vec<Sample> {
            let rate = f64::from(self.rate);
            let frames = (SECONDS * rate) as usize;
            let mut state = self
                .seed
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(1);
            let mut noise = move || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
            };
            let bass_phase = (self.seed % 7) as f64;
            let mut x: Vec<Sample> = (0..frames)
                .map(|n| {
                    0.15 * (2.0 * PI * 55.0 * n as f64 / rate + bass_phase).sin() + 0.01 * noise()
                })
                .collect();
            let period = 60.0 / self.bpm;
            let mut beat = self.first_beat_secs;
            while beat < SECONDS {
                let start = (beat * rate).round() as usize;
                let mut phase = 0.0;
                for (i, v) in x
                    .iter_mut()
                    .skip(start)
                    .take((0.4 * rate) as usize)
                    .enumerate()
                {
                    let t = i as f64 / rate;
                    let freq = 50.0 + 100.0 * (-t / 0.03).exp();
                    phase += 2.0 * PI * freq / rate;
                    let click = if t < 0.002 {
                        0.6 * self.kick_amp * noise()
                    } else {
                        0.0
                    };
                    *v += self.kick_amp * phase.sin() * (-t / 0.12).exp() + click;
                }
                // Hi-hat: vuruş arasında 30 ms'lik gürültü.
                let hat = ((beat + period / 2.0) * rate).round() as usize;
                for (i, v) in x
                    .iter_mut()
                    .skip(hat)
                    .take((0.03 * rate) as usize)
                    .enumerate()
                {
                    *v += self.hat_amp * noise() * (-(i as f64) / (0.01 * rate)).exp();
                }
                beat += period;
            }
            x
        }
    }

    /// Gidenin `out_at`'teki vuruşuna gelenin `in_at`'teki vuruşunu koyan plan; `shift_ms`: gelenin bilerek kaydırılması.
    fn run(out: &Track, inc: &Track, speed: f64, plan_speed: f64, shift_ms: f64) -> Report {
        run_with(
            out,
            &out.samples(),
            inc,
            &inc.samples(),
            speed,
            plan_speed,
            shift_ms,
        )
    }

    /// [`run`], üretilmiş örneklerle. Ürün gibi yalnızca örtüşme (± 1 sn) zarfa girer.
    fn run_with(
        out: &Track,
        xa: &[Sample],
        inc: &Track,
        xb: &[Sample],
        speed: f64,
        plan_speed: f64,
        shift_ms: f64,
    ) -> Report {
        let beat_out = 60.0 / out.bpm;
        let out_at = out.first_beat_secs + 32.0 * beat_out;
        // Gelenin 4. vuruşu; artı kaydırma: gelen geç gelsin (giriş noktası geri alınır).
        let in_at = inc.first_beat_secs + 4.0 * 60.0 / inc.bpm - shift_ms / 1000.0 * speed;
        let plan = Alignment {
            out_at_secs: out_at,
            in_at_secs: in_at,
            overlap_secs: 16.0,
            speed: plan_speed,
            beat_secs: beat_out,
        };
        let excerpt = |x: &'_ [Sample], rate: u32, from: f64, secs: f64| {
            let r = f64::from(rate);
            let start = ((from - 1.0).max(0.0) * r) as usize;
            let end = (((from + secs + 1.0) * r) as usize).min(x.len());
            (start as f64 / r, start, end)
        };
        let (a0, sa, ea) = excerpt(xa, out.rate, out_at, 16.0);
        let (b0, sb, eb) = excerpt(xb, inc.rate, in_at, 16.0 * plan_speed.max(speed));
        check(
            &Excerpt {
                mono: &xa[sa..ea],
                sample_rate: out.rate,
                start_secs: a0,
            },
            &Excerpt {
                mono: &xb[sb..eb],
                sample_rate: inc.rate,
                start_secs: b0,
            },
            &plan,
        )
    }

    #[test]
    fn bas_fazi_ne_olursa_olsun_hata_bir_ms_icinde() {
        // Kick'e yakın (55 Hz) sürekli bas, iki şarkıda 5 × 5 faz çifti; 120 BPM 48 kHz ve 128 BPM 44,1 kHz.
        // Geliştirmede ölçülen (7 × 7): 40–160 Hz bandında bazı fazlarda 151 ms yanılgı; 100–400 Hz'de en çok 0,58 ms.
        for (bpm, rb) in [(120.0, 48_000u32), (128.0, 44_100)] {
            let beat = 60.0 / bpm;
            let plan = Alignment {
                out_at_secs: 0.25 + 32.0 * beat,
                in_at_secs: 0.1 + 4.0 * beat,
                overlap_secs: 16.0,
                speed: 1.0,
                beat_secs: beat,
            };
            // Zarf şarkı başına bir kez, örtüşme ± 1 sn'den.
            let envelope = |t: Track, at: f64| {
                let x = t.samples();
                let r = f64::from(t.rate);
                let (from, to) = (((at - 1.0) * r) as usize, ((at + 17.0) * r) as usize);
                kick_envelope(&Excerpt {
                    mono: &x[from..to],
                    sample_rate: t.rate,
                    start_secs: from as f64 / r,
                })
            };
            let outs: Vec<Envelope> = (0..5u64)
                .map(|s| envelope(track(bpm, 0.25, 48_000, s + 7), plan.out_at_secs))
                .collect();
            let incs: Vec<Envelope> = (0..5u64)
                .map(|s| envelope(track(bpm, 0.1, rb, s + 14), plan.in_at_secs))
                .collect();
            for (sa, a) in outs.iter().enumerate() {
                for (sb, b) in incs.iter().enumerate() {
                    let r = check_envelopes(a, b, &plan);
                    assert_eq!(r.verdict, Verdict::Pass, "{bpm} {sa} {sb} {r:?}");
                    assert!(r.worst_ms.unwrap() <= 1.0, "{bpm} {sa} {sb} {r:?}");
                }
            }
        }
    }

    #[test]
    fn dogru_hizada_gecer_gecikme_iki_ms_icinde() {
        for (out_bpm, in_bpm, in_rate) in [(120.0, 120.0, 48_000), (128.0, 128.0, 44_100)] {
            let out = track(out_bpm, 0.25, 48_000, 1);
            let inc = track(in_bpm, 0.1, in_rate, 2);
            let r = run(&out, &inc, 1.0, 1.0, 0.0);
            assert_eq!(r.verdict, Verdict::Pass, "{out_bpm} {r:?}");
            assert!(r.worst_ms.unwrap() <= 2.0, "{r:?}");
        }
        // Hız oranıyla (gelen 122,4 BPM, 120'ye 0,98 hızla eşlenir) ve tersi.
        for in_bpm in [122.4, 117.6] {
            let out = track(120.0, 0.25, 48_000, 1);
            let inc = track(in_bpm, 0.1, 44_100, 2);
            let speed = 120.0 / in_bpm;
            let r = run(&out, &inc, speed, speed, 0.0);
            assert_eq!(r.verdict, Verdict::Pass, "{in_bpm} {r:?}");
            assert!(r.worst_ms.unwrap() <= 2.0, "{in_bpm} {r:?}");
        }
    }

    #[test]
    fn kaydirilan_gelen_kalir_gecikme_dogru_olculur() {
        let out = track(120.0, 0.25, 48_000, 1);
        let inc = track(120.0, 0.1, 44_100, 2);
        for shift in [15.0, 25.0, 40.0, -15.0, -40.0] {
            let r = run(&out, &inc, 1.0, 1.0, shift);
            assert_eq!(r.verdict, Verdict::Fail, "{shift} {r:?}");
            for w in &r.windows {
                let lag = w.lag_ms.unwrap();
                assert!((lag - shift).abs() <= 2.0, "{shift}: {lag}");
            }
        }
        // Yarım vuruş: ters faz, hüküm "kaldı".
        let r = run(&out, &inc, 1.0, 1.0, 250.0);
        assert_eq!(r.verdict, Verdict::Fail, "{r:?}");
    }

    #[test]
    fn tempo_hatasi_birikince_kalir_kayma_gorunur() {
        // Gerçek hız oranı 120/120,6; plan %0,5 farklı (1,0): 16 sn'de ≈ 80 ms birikir.
        let out = track(120.0, 0.25, 48_000, 1);
        let inc = track(120.6, 0.1, 48_000, 2);
        let r = run(&out, &inc, 120.0 / 120.6, 1.0, 0.0);
        assert_eq!(r.verdict, Verdict::Fail, "{r:?}");
        assert!(r.drift_ms.unwrap().abs() >= 25.0, "{r:?}");
    }

    #[test]
    fn vurmalisiz_bolum_olculemedi_yalniz_hi_hat_hizaliysa_asla_kaldi_degil() {
        for seed in 1..6 {
            let mut out = track(120.0, 0.25, 48_000, seed);
            let mut inc = track(120.0, 0.1, 48_000, seed + 10);
            out.kick_amp = 0.0;
            inc.kick_amp = 0.0;
            // Yalnızca hi-hat: hizalıysa "kaldı" olmaz (doğrulanır ya da ölçülemez); 30 ms kaymayı da yakalar.
            let r = run(&out, &inc, 1.0, 1.0, 0.0);
            assert_ne!(r.verdict, Verdict::Fail, "{seed} {r:?}");
            // Vurmalı yok (yalnızca bas ve gürültü): ölçülemedi, kaydırılsa da.
            out.hat_amp = 0.0;
            inc.hat_amp = 0.0;
            for shift in [0.0, 30.0] {
                let r = run(&out, &inc, 1.0, 1.0, shift);
                assert_eq!(r.verdict, Verdict::Inconclusive, "{seed} {shift} {r:?}");
            }
        }
        // Sessizlik de.
        let silent = vec![0.0; 48_000 * 60];
        let ex = Excerpt {
            mono: &silent,
            sample_rate: 48_000,
            start_secs: 0.0,
        };
        let plan = Alignment {
            out_at_secs: 10.0,
            in_at_secs: 2.0,
            overlap_secs: 16.0,
            speed: 1.0,
            beat_secs: 0.5,
        };
        assert_eq!(check(&ex, &ex, &plan).verdict, Verdict::Inconclusive);
    }

    #[test]
    fn sacma_plan_olculemedi() {
        let x = vec![0.0; 1000];
        let ex = Excerpt {
            mono: &x,
            sample_rate: 48_000,
            start_secs: 0.0,
        };
        for plan in [
            Alignment {
                out_at_secs: f64::NAN,
                in_at_secs: 0.0,
                overlap_secs: 16.0,
                speed: 1.0,
                beat_secs: 0.5,
            },
            Alignment {
                out_at_secs: 0.0,
                in_at_secs: 0.0,
                overlap_secs: 0.05,
                speed: 1.0,
                beat_secs: 0.5,
            },
        ] {
            assert_eq!(check(&ex, &ex, &plan).verdict, Verdict::Inconclusive);
        }
    }

    #[test]
    fn otuz_saniyelik_ortusme_bir_saniyeden_kisa() {
        let out = track(120.0, 0.25, 48_000, 1);
        let inc = track(120.0, 0.1, 48_000, 2);
        let (xa, xb) = (out.samples(), inc.samples());
        // Ürün yalnızca örtüşmeyi (± yarım vuruş) çözer: 32 sn'lik bölümler.
        let part = |x: &[Sample], from: f64| {
            let s = (from * 48_000.0) as usize;
            x[s..s + 32 * 48_000].to_vec()
        };
        let (pa, pb) = (part(&xa, 3.0), part(&xb, 1.5));
        let plan = Alignment {
            out_at_secs: 0.25 + 8.0 * 0.5,
            in_at_secs: 0.1 + 4.0 * 0.5,
            overlap_secs: 30.0,
            speed: 1.0,
            beat_secs: 0.5,
        };
        let started = std::time::Instant::now();
        let r = check(
            &Excerpt {
                mono: &pa,
                sample_rate: 48_000,
                start_secs: 3.0,
            },
            &Excerpt {
                mono: &pb,
                sample_rate: 48_000,
                start_secs: 1.5,
            },
            &plan,
        );
        let elapsed = started.elapsed();
        assert_eq!(r.verdict, Verdict::Pass, "{r:?}");
        assert!(elapsed.as_secs_f64() <= 1.0, "{elapsed:?}");
    }
}
