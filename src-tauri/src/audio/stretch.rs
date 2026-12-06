//! Zaman germe (akıllı geçiş P6, 1. parça): perdeyi değiştirmeden hızı değiştirmek. Yöntem Bungee Basic
//! (`bungee-rs`, MPL-2.0; seçim ve ölçüm `docs/arastirma/p6-germe/SONUC.md`). Bu parça yalnızca kütüphanenin her
//! hedefte (Windows'ta MSVC dahil) derlenip bağlandığını ve doğru çalıştığını kanıtlar: çevrimdışı germe, testleriyle.
//! Çalmaya henüz bağlı değil. Bağlanınca germe çözme iş parçacığında yapılır, gerçek zamanlı geri çağrıda değil.
//!
//! Bungee "tanecik" (grain) API'si: her adımda istek (`Request`: girişteki konum, hız) verilir, Bungee girişin hangi
//! aralığını istediğini söyler (`specify_grain`), o aralık verilir (`analyse_grain`), çıktı parçası alınır
//! (`synthesise_grain`). Her çıktı parçası girişteki başlangıç ve bitiş konumuyla damgalıdır; konumu 0'dan önce olan
//! (ön ısınma, `preroll`) çıktı atılır. Bu yüzden API gecikmesi yoktur: çıktının ilk örneği girişin 0. örneğidir.

use super::Sample;
use bungee_rs::{OutputChunk, Request, Stretcher};

/// Germe hatası.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StretchError {
    #[error("zaman germe başlatılamadı: {0}")]
    Init(&'static str),
    #[error("zaman germenin girdisi geçersiz: {0}")]
    Input(&'static str),
}

/// Kabul edilen hız aralığı. Geçişte kullanılan ±%8 ölçüldü (SONUC.md); dışı reddedilir.
pub const MIN_SPEED: f64 = 0.5;
pub const MAX_SPEED: f64 = 2.0;

/// Bir çıktı parçasının en çok kare sayısı için yer (Bungee kendi tamponunu döndürür; bu yalnızca başlangıç).
const OUTPUT_PLACEHOLDER: usize = 8;

/// Tek kanallı ya da çok kanallı (her kanal ayrı dizi, eşit uzunlukta) sesi `speed` hızında çalınmış gibi gerer:
/// çıktı uzunluğu `round(n / speed)` kare, perde aynı. Çevrimdışı (bütün giriş elde); ayırır.
pub fn stretch(
    channels: &[Vec<Sample>],
    sample_rate: u32,
    speed: f64,
) -> Result<Vec<Vec<Sample>>, StretchError> {
    let count = channels.len();
    let frames = channels.first().map_or(0, Vec::len);
    if count == 0 || channels.iter().any(|c| c.len() != frames) {
        return Err(StretchError::Input("kanallar boş ya da uzunlukları farklı"));
    }
    if !(MIN_SPEED..=MAX_SPEED).contains(&speed) {
        return Err(StretchError::Input("hız aralık dışında"));
    }
    if sample_rate == 0 {
        return Err(StretchError::Input("örnekleme hızı sıfır"));
    }
    let target = (frames as f64 / speed).round() as usize;
    let mut out: Vec<Vec<Sample>> = vec![Vec::with_capacity(target); count];
    if target == 0 {
        return Ok(out);
    }
    let mut stretcher = Stretcher::new(sample_rate as usize, count).map_err(StretchError::Init)?;
    let mut request = Request {
        position: 0.0,
        speed,
        pitch: 1.0,
        reset: true,
    };
    stretcher.preroll(&mut request);
    let mut input: Vec<f32> = Vec::with_capacity(stretcher.max_input_frame_count() * count);
    let mut placeholder = vec![0.0f32; OUTPUT_PLACEHOLDER * count];
    // Girişin sonundan sonra sessizlik verilir; çıktı hedef uzunluğa ulaşınca durulur. Güvenlik sınırı: hedefin
    // iki katı adım (her adım en az bir kare üretir).
    let mut guard = 0usize;
    while out[0].len() < target && guard <= 2 * target + 64 {
        guard += 1;
        let chunk = stretcher.specify_grain(&request);
        let len = chunk.len();
        input.clear();
        input.resize(len * count, 0.0);
        for (c, channel) in channels.iter().enumerate() {
            for i in 0..len {
                let at = chunk.begin + i as isize;
                if at >= 0 && (at as usize) < frames {
                    input[c * len + i] = channel[at as usize] as f32;
                }
            }
        }
        stretcher.analyse_grain(&mut input, len);
        let mut output = OutputChunk::new(&mut placeholder, OUTPUT_PLACEHOLDER);
        stretcher.synthesise_grain(&mut output);
        if let [Some(first), Some(after)] = output.request {
            let n = output.frame_count;
            for f in 0..n {
                // Karenin girişteki konumu: parçanın iki ucu arasında doğrusal. Ön ısınmanın ilk parçalarında konum
                // NaN'dır (geçersiz tanecik): onlar da atılır; NaN karşılaştırması yanlış verdiği için açıkça.
                let at = first.position + (after.position - first.position) * f as f64 / n as f64;
                if at.is_nan() || at < 0.0 || out[0].len() >= target {
                    continue;
                }
                for (c, channel) in out.iter_mut().enumerate() {
                    let value = output
                        .data
                        .get(c * output.channel_stride + f)
                        .copied()
                        .unwrap_or(0.0);
                    channel.push(Sample::from(value));
                }
            }
        }
        stretcher.next(&mut request);
    }
    for channel in &mut out {
        channel.resize(target, 0.0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const RATE: u32 = 44_100;

    fn sine(freq: f64, secs: f64) -> Vec<Sample> {
        (0..(secs * f64::from(RATE)) as usize)
            .map(|n| 0.5 * (2.0 * PI * freq * n as f64 / f64::from(RATE)).sin())
            .collect()
    }

    /// Sıfır geçişlerinden frekans (orta bölümde; uçlardaki geçiş bölgesi hariç).
    fn frequency(x: &[Sample]) -> f64 {
        let (from, to) = (x.len() / 4, 3 * x.len() / 4);
        let crossings: Vec<f64> = (from..to - 1)
            .filter(|&i| x[i] <= 0.0 && x[i + 1] > 0.0)
            .map(|i| i as f64 + x[i] / (x[i] - x[i + 1]))
            .collect();
        let periods = (crossings.len() - 1) as f64;
        f64::from(RATE) * periods / (crossings[crossings.len() - 1] - crossings[0])
    }

    fn rms(x: &[Sample]) -> f64 {
        (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn germe_uzunlugu_degistirir_perdeyi_korur() {
        let input = sine(440.0, 2.0);
        for speed in [0.92, 0.96, 1.04, 1.08] {
            let out = stretch(std::slice::from_ref(&input), RATE, speed).unwrap();
            let expected = (input.len() as f64 / speed).round() as usize;
            assert_eq!(out[0].len(), expected, "{speed}");
            let f = frequency(&out[0]);
            // Varispeed perdeyi `speed` oranında kaydırırdı (%4'te 17,6 Hz); germe ±%0,5 içinde tutmalı.
            assert!((f / 440.0 - 1.0).abs() < 0.005, "{speed}: {f} Hz");
            // Ses yüksekliği korunur (orta bölüm, ±1 dB).
            let mid = &out[0][out[0].len() / 4..3 * out[0].len() / 4];
            let ratio_db = 20.0 * (rms(mid) / rms(&input)).log10();
            assert!(ratio_db.abs() < 1.0, "{speed}: {ratio_db} dB");
        }
    }

    #[test]
    fn germe_gecikmesizdir_ilk_kare_girisin_basidir() {
        // Girişin 0,5 sn'sinde tek bir tık; 1,04 hızda çıktıda 0,5 / 1,04 sn'de olmalı (konum damgası, gecikme yok).
        let mut input = vec![0.0; RATE as usize * 2];
        let click = RATE as usize / 2;
        for (k, v) in input[click..click + 32].iter_mut().enumerate() {
            *v = (1.0 - k as f64 / 32.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
        }
        let speed = 1.04;
        let out = stretch(&[input], RATE, speed).unwrap();
        let peak = out[0]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let expected = click as f64 / speed;
        let error_ms = (peak as f64 - expected) / f64::from(RATE) * 1000.0;
        assert!(error_ms.abs() < 0.5, "tık {error_ms} ms kaymış");
    }

    #[test]
    fn stereo_kanallar_ayri_kalir() {
        let left = sine(440.0, 1.0);
        let right = vec![0.0; left.len()];
        let out = stretch(&[left, right], RATE, 0.96).unwrap();
        assert_eq!(out.len(), 2);
        assert!(rms(&out[0]) > 0.2);
        assert!(rms(&out[1]) < 1e-3, "sağ kanala sızma: {}", rms(&out[1]));
    }

    #[test]
    fn gecersiz_girdi_reddedilir() {
        assert!(stretch(&[], RATE, 1.0).is_err());
        assert!(stretch(&[vec![0.0; 10], vec![0.0; 9]], RATE, 1.0).is_err());
        assert!(stretch(&[vec![0.0; 10]], RATE, 3.0).is_err());
        assert!(stretch(&[vec![0.0; 10]], 0, 1.0).is_err());
        assert_eq!(
            stretch(&[Vec::new()], RATE, 1.0).unwrap(),
            vec![Vec::<Sample>::new()]
        );
    }
}
