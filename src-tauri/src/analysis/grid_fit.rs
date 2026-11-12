//! Vuruş ızgarası uydurma ve güven (akıllı geçiş P3a): vuruş listesine sabit tempolu bölümler
//! halinde en küçük kareler doğrusu uydurulur; uydurmanın artığından "DJ'e hazır" bayrağı çıkar.
//!
//! Neden: modelin (50 kare/sn) ve takipçinin (60 kare/sn) vuruşları kare adımına oturmuştur
//! (tekdüze ±10 ms / ±8,3 ms) ve `BeatGrid.bpm` 0,1'e yuvarlıdır (60 sn'de ~47 ms kayma). Hizalı
//! geçiş için tempo yuvarlanmamış ve vuruş zamanı ms düzeyinde bilinmelidir. N vuruşa doğrusal
//! uydurmada tempo eğiminin belirsizliği `σ·√(12 / (N(N²−1)))`: 60 sn'de (128 vuruş) yaklaşık
//! 0,3 ms; kare adımı sorun değildir.
//!
//! `BeatGrid` ve gösterilen BPM değişmez; sonuç şarkı haritasına ([`super::structure::SongMap`])
//! `grid_fit` olarak girer. Saf hesap (ses yolundan bağımsız).

use serde::{Deserialize, Serialize};

/// Uydurma için bölümde en az vuruş (inlier). Altında bölüm ve (sabit tempoda) bütün uydurma yok.
pub const MIN_FIT_BEATS: usize = 8;
/// Değişken tempoda uydurulan bölümün uzunluğu (sn); `net_rhythm` ve `beats` ile aynı 20 sn.
const SEGMENT_SECONDS: f64 = 20.0;
/// Akla yatkın vuruş aralığı (sn); dışındakiler (sahte sık vuruş, uzun boşluk) tempo kestiriminde sayılmaz.
const MIN_INTERVAL: f64 = 0.2;
const MAX_INTERVAL: f64 = 2.0;
/// Uydurmaya katılma sınırı (ms): bundan uzak vuruş (fazladan ya da kayık) doğruyu bozmasın diye
/// dışarıda bırakılır. Model kare adımı 20 ms; 30 ms bir buçuk kare, gerçek model oynaklığının üstü.
/// Önceki vuruştan bu orandan (periyoda göre) kısa aralıktaki vuruş fazladan sayılır.
const EXTRA_BEAT_GAP: f64 = 0.65;
const INLIER_GATE_MS: f64 = 30.0;
/// "DJ'e hazır" artık eşikleri (ms). Yalnızca kare adımının getirdiği hata tekdüze ±10 ms'dir:
/// ortanca |artık| 5 ms, %95'i 9,5 ms. Ortanca 8 ms (kare adımı + %60 pay) ızgaranın genel olarak
/// oturduğunu, %95'in 20 ms (bir model karesi) birkaç kayık vuruşa izin verip dağınık ızgarayı
/// eler. GTZAN ölçümü (12 Kasım 2026, `docs/arastirma/ritim-olcum/README.md`, M1b; modelli, olumlu
/// = vuruş F ≥ 0,9): bu eşiklerle TPR 0,39, FPR 0,08, kesinlik 0,93. Ön kayıtlı 5 katlı eşik seçimi
/// gevşetmeyi (ör. ortanca ≤ 10 ms) dış örnekte kesinlik 0,906'ya düşürdü (< 0,92): eşikler bilerek
/// sıkı tutuldu (yanlış "hazır" kayan hizalı geçiştir).
pub const RESIDUAL_MEDIAN_MAX_MS: f64 = 8.0;
pub const RESIDUAL_P95_MAX_MS: f64 = 20.0;
/// %99 artık sınırı (ms), iki model karesi. Vuruşların %1'inden fazlası (400 vuruşta 5'ten çoğu)
/// bundan kayıksa bayrak kapanır: %95 tek başına %5'e kadar kayık vuruşu görmezdi. Tek tük
/// (<%1) kayık vuruş bilinçli olarak affedilir: DJ geçişinde zararı bir vuruşluk kısa kayma,
/// bayrağı bu yüzden kapatmak ise iyi ızgaraları gereksiz yere eler.
pub const RESIDUAL_P99_MAX_MS: f64 = 40.0;
/// Bayrak için kanıt: uydurmaya giren en az vuruş ve girişteki vuruşların en az bu oranı
/// (fazladan/atılan vuruşlar uydurmadan düşer; kısa liste ya da çoğu atılan liste güvenilmez).
/// 32 vuruş ≈ 8 ölçü; 0,8 oranı %6+%9 gibi gürültülü ama sağlam listeleri geçirir.
pub const MIN_COVERAGE_BEATS: usize = 32;
pub const MIN_COVERAGE_RATIO: f64 = 0.8;
/// "DJ'e hazır" için en düşük ölçü güveni (`structure::METER_CONFIDENCE_MIN` ile aynı).
pub const METER_CONFIDENCE_MIN: f32 = 0.5;

/// Sabit tempolu bir bölüm: yuvarlanmamış tempo ve ızgaranın demiri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GridSegment {
    /// Bölümün ilk vuruşunun (uydurulmuş ızgarada) zamanı, saniye. Izgara: `anchor + k · 60 / bpm`.
    pub anchor: f64,
    /// Bölümün son vuruşunun zamanı (uydurulmuş), saniye.
    pub end: f64,
    /// Yuvarlanmamış tempo (vuruş/dakika).
    pub bpm: f64,
}

impl GridSegment {
    /// Izgaranın `t` anına en yakın vuruşunun zamanı (saniye).
    pub fn nearest_beat(&self, t: f64) -> f64 {
        let period = 60.0 / self.bpm;
        self.anchor + ((t - self.anchor) / period).round() * period
    }
}

/// Vuruş ızgarasının uydurulmuş hâli ve güveni. `Default`: uydurma yok (eski kayıt, az vuruş).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GridFit {
    /// Yuvarlanmamış tempo: sabit tempoda tek bölümün, değişken tempoda bölüm tempolarının
    /// ortancası. 0: uydurma yok. Arayüzde gösterilen BPM bu değil, `BeatGrid.bpm`'dir (0,1'e yuvarlı).
    pub bpm_exact: f64,
    /// Uydurma artığının ortancası (ms): her vuruşun uydurulmuş ızgaradan uzaklığı.
    pub residual_median_ms: f32,
    /// Uydurma artığının %95'i (ms).
    pub residual_p95_ms: f32,
    /// Hizalı geçiş için ızgaraya güvenilir: sabit tempo, düzenli ölçü, artık eşiklerin altında
    /// (ortanca, %95, %99), yeterli kapsam (≥ 32 vuruş, girişin ≥ %80'i) ve ölçü güveni yeterli.
    /// Vuruşların %1'inden azı çok kayıksa bayrak bunu görmez (bilinçli sınır).
    pub dj_ready: bool,
    /// Sabit tempolu bölümler: sabit tempoda bir tane, değişken tempoda 20 sn'lik pencereler.
    pub segments: Vec<GridSegment>,
}

/// En küçük kareler doğrusu `t = a + b·n`.
fn least_squares(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let count = points.len() as f64;
    if points.len() < 2 {
        return None;
    }
    let mean_n = points.iter().map(|p| p.0).sum::<f64>() / count;
    let mean_t = points.iter().map(|p| p.1).sum::<f64>() / count;
    let (num, den) = points.iter().fold((0.0, 0.0), |(num, den), &(n, t)| {
        (
            num + (n - mean_n) * (t - mean_t),
            den + (n - mean_n).powi(2),
        )
    });
    (den > 0.0).then(|| {
        let slope = num / den;
        (mean_t - slope * mean_n, slope)
    })
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    Some(if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    })
}

/// Sıralı değerlerin `q` (0..1) yüzdeliği (en yakın sıra).
fn percentile(sorted: &[f64], q: f64) -> f64 {
    let rank = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

/// Tek bir bölümün uydurması: demir, tempo ve her vuruşun artığı (saniye, işaretli).
struct SegmentFit {
    anchor: f64,
    end: f64,
    period: f64,
    residuals: Vec<f64>,
}

/// Bölümün vuruşlarına (artan) sabit aralıklı ızgara uydurur. Kaçan vuruş (aralık iki kat) ve
/// fazladan vuruş (aynı yerde iki) ızgara numarasından anlaşılır: numara `round((t − a) / b)`,
/// aynı numaraya düşenlerden uydurmaya en yakın olan kalır; `INLIER_GATE_MS`'den uzak olanlar
/// uydurmaya girmez (artığa girer: kayık vuruş güveni düşürür).
fn fit_segment(beats: &[f64]) -> Option<SegmentFit> {
    let mut intervals: Vec<f64> = beats
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|i| (MIN_INTERVAL..=MAX_INTERVAL).contains(i))
        .collect();
    // Kaba periyot: ortancaya %20 yakın aralıkların ortalaması. Ortanca tek başına kare adımına
    // oturmuş vuruşlarda %2'ye kadar yanılır; uzun vuruşsuz aralıkta `gap.round()` bu hatayla
    // ~25 vuruşu geçince bir vuruş yanlış sayar. Ortalama kuantalama hatasını sönümler.
    let med = median(&mut intervals)?;
    let near: Vec<f64> = intervals
        .iter()
        .copied()
        .filter(|i| (i / med - 1.0).abs() < 0.2)
        .collect();
    let rough = near.iter().sum::<f64>() / near.len() as f64;
    // İlk numaralar: son kabul edilen vuruştan beri geçen aralığı yaklaşık periyoda bölerek (kaçanı
    // sayar). Yarım periyottan kısa aralığın vuruşu fazladan sayılıp atılır (sıfıra ya da yarıma
    // yuvarlayıp ızgarayı bir vuruş kaydırmasın); 0,65 periyodun altı bu yüzden atılır.
    let mut index = 0.0f64;
    let mut points: Vec<(f64, f64)> = Vec::with_capacity(beats.len());
    let mut last = *beats.first()?;
    for &t in beats {
        let gap = (t - last) / rough;
        if !points.is_empty() && gap < EXTRA_BEAT_GAP {
            continue;
        }
        index += gap.round();
        last = t;
        points.push((index, t));
    }
    let (mut a, mut b) = least_squares(&points)?;
    for _ in 0..5 {
        // Numarayı uydurmadan yeniden ata; aynı numaraya düşenlerden en yakını kalsın.
        let mut best: Vec<(f64, f64)> = Vec::with_capacity(points.len());
        for &(_, t) in &points {
            let n = ((t - a) / b).round();
            match best.last_mut() {
                Some(prev) if prev.0 == n => {
                    if (t - (a + b * n)).abs() < (prev.1 - (a + b * n)).abs() {
                        prev.1 = t;
                    }
                }
                _ => best.push((n, t)),
            }
        }
        points = best;
        let inliers: Vec<(f64, f64)> = points
            .iter()
            .copied()
            .filter(|&(n, t)| (t - (a + b * n)).abs() * 1000.0 <= INLIER_GATE_MS)
            .collect();
        if inliers.len() < MIN_FIT_BEATS {
            return None;
        }
        let (na, nb) = least_squares(&inliers)?;
        let settled = (nb - b).abs() < 1e-12 && (na - a).abs() < 1e-12;
        (a, b) = (na, nb);
        if settled {
            break;
        }
    }
    if !(b.is_finite() && b > 0.0) {
        return None;
    }
    let first = points.first()?.0;
    let last_n = points.last()?.0;
    Some(SegmentFit {
        anchor: a + b * first,
        end: a + b * last_n,
        period: b,
        residuals: points.iter().map(|&(n, t)| t - (a + b * n)).collect(),
    })
}

/// Vuruş listesinden ızgara uydurması ve güveni.
///
/// - Sabit tempoda bütün şarkı tek bölümdür.
/// - Değişken tempoda (`variable_tempo`) vuruşlar ilk vuruştan 20 sn'lik pencerelere bölünüp her
///   pencere ayrı uydurulur (en az [`MIN_FIT_BEATS`] vuruşlu pencereler); artık bütün pencerelerin
///   artığıdır. Bayrak yine de **kapalıdır**: tempo kayan şarkıda tek ızgaraya güvenilemez.
/// - `irregular`: vuruşlar eşit aralıklı değil (aksak ölçüde grup başları): bayrak kapalı.
/// - `meter_confidence`: ölçü güveni (0..1); [`METER_CONFIDENCE_MIN`]'in altında bayrak kapalı.
pub fn assess(
    beats: &[f64],
    variable_tempo: bool,
    irregular: bool,
    meter_confidence: f32,
) -> GridFit {
    let windows: Vec<&[f64]> = if variable_tempo {
        let Some(&first) = beats.first() else {
            return GridFit::default();
        };
        let mut windows = Vec::new();
        let mut start = 0;
        while start < beats.len() {
            let k = ((beats[start] - first) / SEGMENT_SECONDS).floor();
            let limit = first + SEGMENT_SECONDS * (k + 1.0);
            let end = beats[start..]
                .iter()
                .position(|&b| b >= limit)
                .map_or(beats.len(), |p| start + p);
            windows.push(&beats[start..end]);
            start = end.max(start + 1);
        }
        windows
    } else {
        vec![beats]
    };
    let fits: Vec<SegmentFit> = windows.into_iter().filter_map(fit_segment).collect();
    if fits.is_empty() {
        return GridFit::default();
    }
    let mut residuals: Vec<f64> = fits
        .iter()
        .flat_map(|f| f.residuals.iter().map(|r| r.abs() * 1000.0))
        .collect();
    residuals.sort_by(f64::total_cmp);
    let residual_median = percentile(&residuals, 0.5);
    let residual_p95 = percentile(&residuals, 0.95);
    let residual_p99 = percentile(&residuals, 0.99);
    let covered = residuals.len();
    let mut bpms: Vec<f64> = fits.iter().map(|f| 60.0 / f.period).collect();
    let bpm_exact = median(&mut bpms).unwrap_or(0.0);
    let dj_ready = !variable_tempo
        && !irregular
        && fits.len() == 1
        && residual_median <= RESIDUAL_MEDIAN_MAX_MS
        && residual_p95 <= RESIDUAL_P95_MAX_MS
        && residual_p99 <= RESIDUAL_P99_MAX_MS
        && covered >= MIN_COVERAGE_BEATS
        && covered as f64 >= MIN_COVERAGE_RATIO * beats.len() as f64
        && meter_confidence >= METER_CONFIDENCE_MIN;
    GridFit {
        bpm_exact,
        residual_median_ms: residual_median as f32,
        residual_p95_ms: residual_p95 as f32,
        dj_ready,
        segments: fits
            .iter()
            .map(|f| GridSegment {
                anchor: f.anchor,
                end: f.end,
                bpm: 60.0 / f.period,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tohumlu, bağımlılıksız [0, 1) üreteci.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn true_beats(bpm: f64, start: f64, seconds: f64) -> Vec<f64> {
        (0..)
            .map(|i| start + f64::from(i) * 60.0 / bpm)
            .take_while(|&t| t < seconds)
            .collect()
    }

    /// Uydurulan ızgaranın, 60. saniyeye en yakın gerçek vuruştaki kayması (ms) ve bütün gerçek
    /// vuruşlardaki en büyük kayma.
    fn drift_ms(fit: &GridFit, truth: &[f64]) -> (f64, f64) {
        let seg = &fit.segments[0];
        let err = |t: f64| (seg.nearest_beat(t) - t).abs() * 1000.0;
        let at_60 = truth
            .iter()
            .copied()
            .min_by(|a, b| (a - 60.0).abs().total_cmp(&(b - 60.0).abs()))
            .map_or(f64::NAN, err);
        let worst = truth.iter().copied().map(err).fold(0.0, f64::max);
        (at_60, worst)
    }

    #[test]
    fn tekduze_gurultude_60_snde_kayma_2_ms_alti() {
        for (i, bpm) in [72.0, 90.0, 120.0, 128.37, 140.0, 174.0]
            .into_iter()
            .enumerate()
        {
            let mut rng = Rng(7 + i as u64);
            let truth = true_beats(bpm, 0.31 + i as f64 * 0.07, 180.0);
            let noisy: Vec<f64> = truth
                .iter()
                .map(|t| t + (rng.next() - 0.5) * 0.020)
                .collect();
            let fit = assess(&noisy, false, false, 1.0);
            let (at_60, worst) = drift_ms(&fit, &truth);
            assert!(at_60 <= 2.0, "{bpm} BPM: 60 sn'de kayma {at_60:.2} ms");
            assert!(worst <= 3.0, "{bpm} BPM: en büyük kayma {worst:.2} ms");
            assert!(fit.dj_ready, "{bpm} BPM: sağlam ızgara hazır sayılmadı");
            assert!(
                (fit.bpm_exact - bpm).abs() < 0.01,
                "{bpm}: {}",
                fit.bpm_exact
            );
        }
    }

    #[test]
    fn kare_adimina_yuvarlanmis_zamanlarda_kayma_2_ms_alti() {
        // Model 20 ms, takipçi 16,67 ms adımına oturur.
        for (step, bpm, start) in [
            (0.02, 128.0, 0.30),
            // 117 BPM: periyot kare adımının tam katı olmasın (tam katsa yuvarlama sabit bir
            // 10 ms'lik faz kaymasıdır ve veriden hiçbir uydurmayla anlaşılamaz).
            (0.02, 117.0, 0.11),
            (0.02, 133.3, 0.50),
            (1.0 / 60.0, 128.0, 0.42),
            (1.0 / 60.0, 99.7, 0.05),
        ] {
            let truth = true_beats(bpm, start, 180.0);
            let rounded: Vec<f64> = truth.iter().map(|t| (t / step).round() * step).collect();
            let fit = assess(&rounded, false, false, 1.0);
            let (at_60, worst) = drift_ms(&fit, &truth);
            assert!(
                at_60 <= 2.0,
                "{bpm} BPM adım {step}: 60 sn'de {at_60:.2} ms"
            );
            assert!(
                worst <= 3.0,
                "{bpm} BPM adım {step}: en büyük {worst:.2} ms"
            );
            assert!(fit.dj_ready, "{bpm} BPM adım {step}: hazır değil {fit:?}");
        }
    }

    #[test]
    fn kacan_ve_fazla_vuruslar_izgarayi_bozmaz() {
        let mut rng = Rng(99);
        let truth = true_beats(126.0, 0.4, 120.0);
        let mut beats = Vec::new();
        for (i, &t) in truth.iter().enumerate() {
            let t = t + (rng.next() - 0.5) * 0.020;
            // %6 kaçan vuruş (ardışık ikili de olur).
            if rng.next() < 0.06 {
                continue;
            }
            beats.push(t);
            // %6 fazladan vuruş 100 ms sonra; %3 yarım aralıkta.
            let r = rng.next();
            if r < 0.06 {
                beats.push(t + 0.1);
            } else if r < 0.09 && i + 1 < truth.len() {
                beats.push(t + 30.0 / 126.0);
            }
        }
        beats.sort_by(f64::total_cmp);
        let fit = assess(&beats, false, false, 0.9);
        let (at_60, worst) = drift_ms(&fit, &truth);
        assert!(at_60 <= 2.0, "60 sn'de kayma {at_60:.2} ms");
        assert!(worst <= 3.0, "en büyük kayma {worst:.2} ms");
        assert!((fit.bpm_exact - 126.0).abs() < 0.01, "{}", fit.bpm_exact);
        assert!(fit.dj_ready, "{fit:?}");
    }

    #[test]
    fn degisken_tempoda_bayrak_kapali_ve_bolum_bolum_uydurulur() {
        // 20 sn 100 BPM, 20 sn 120 BPM, 20 sn 140 BPM.
        let mut beats = Vec::new();
        let mut t = 0.5;
        for bpm in [100.0, 120.0, 140.0] {
            let end = t + 20.0;
            while t < end {
                beats.push(t);
                t += 60.0 / bpm;
            }
        }
        let fit = assess(&beats, true, false, 1.0);
        assert!(!fit.dj_ready);
        assert!(fit.segments.len() >= 3, "{:?}", fit.segments);
        let last = fit.segments.last().map_or(0.0, |s| s.bpm);
        assert!(fit.segments[0].bpm < last - 20.0, "{:?}", fit.segments);
        // Aynı vuruşlar "sabit" diye verilse artık büyür, bayrak yine kapalı kalır.
        let wrong = assess(&beats, false, false, 1.0);
        assert!(!wrong.dj_ready);
    }

    #[test]
    fn artik_dogru_hesaplanir() {
        // Her vuruş ızgaradan ±5 ms (dönüşümlü): ortanca ve %95 = 5 ms.
        let beats: Vec<f64> = (0..120)
            .map(|i| {
                let jitter = if i % 2 == 0 { 0.005 } else { -0.005 };
                1.0 + f64::from(i) * 0.5 + jitter
            })
            .collect();
        let fit = assess(&beats, false, false, 1.0);
        assert!((fit.residual_median_ms - 5.0).abs() < 0.05, "{fit:?}");
        assert!((fit.residual_p95_ms - 5.0).abs() < 0.2, "{fit:?}");
        assert!((fit.bpm_exact - 120.0).abs() < 1e-3);
        // Kusursuz ızgarada artık ~0.
        let exact: Vec<f64> = (0..120).map(|i| 1.0 + f64::from(i) * 0.5).collect();
        let fit = assess(&exact, false, false, 1.0);
        assert!(fit.residual_p95_ms < 1e-3, "{fit:?}");
    }

    #[test]
    fn yuvarlanmamis_bpm_yeniden_hesaplanabilir() {
        // 128,37 BPM: 0,1'e yuvarlama 128,4 olurdu; 128 vuruşta ~2,5 ms kayma.
        let truth = true_beats(128.37, 0.2, 90.0);
        let rounded_drift = (60.0f64 / 128.4 - 60.0 / 128.37).abs() * 128.0 * 1000.0;
        assert!(rounded_drift > 1.5, "{rounded_drift}");
        let quantized: Vec<f64> = truth.iter().map(|t| (t / 0.02).round() * 0.02).collect();
        let fit = assess(&quantized, false, false, 1.0);
        assert!((fit.bpm_exact - 128.37).abs() < 0.01, "{}", fit.bpm_exact);
        assert!((fit.bpm_exact - 128.4).abs() > 0.02, "yuvarlanmış kalmış");
    }

    #[test]
    fn bayrak_sartlari() {
        let beats = true_beats(120.0, 0.3, 120.0);
        assert!(assess(&beats, false, false, 0.5).dj_ready);
        assert!(
            !assess(&beats, false, false, 0.49).dj_ready,
            "ölçü güveni düşük"
        );
        assert!(!assess(&beats, false, true, 1.0).dj_ready, "aksak");
        // Dağınık vuruşlar (±25 ms): artık eşiklerini aşar.
        let mut rng = Rng(5);
        let loose: Vec<f64> = beats
            .iter()
            .map(|t| t + (rng.next() - 0.5) * 0.050)
            .collect();
        let fit = assess(&loose, false, false, 1.0);
        assert!(!fit.dj_ready, "{fit:?}");
    }

    #[test]
    fn az_ya_da_duzensiz_vurusta_uydurma_yok() {
        assert_eq!(assess(&[], false, false, 1.0), GridFit::default());
        let few = true_beats(120.0, 0.0, 3.0);
        assert_eq!(assess(&few, false, false, 1.0), GridFit::default());
        assert_eq!(assess(&few, true, false, 1.0), GridFit::default());
        // Aralıkları akla yatkın aralığın dışında (0,05 sn) olan liste.
        let dense: Vec<f64> = (0..100).map(|i| f64::from(i) * 0.05).collect();
        assert_eq!(assess(&dense, false, false, 1.0), GridFit::default());
    }

    /// Vuruşsuz aralıklı (breakdown) şarkı: `gap_start`'tan `gap_len` sn vuruş yok.
    fn with_gap(bpm: f64, step: f64, gap_start: f64, gap_len: f64) -> (Vec<f64>, Vec<f64>) {
        let truth = true_beats(bpm, 0.31, 200.0);
        let beats = truth
            .iter()
            .filter(|&&t| t < gap_start || t >= gap_start + gap_len)
            .map(|t| (t / step).round() * step)
            .collect();
        (truth, beats)
    }

    #[test]
    fn uzun_vurussuz_aralikta_numaralandirma_kaymaz() {
        // Kare adımına oturmuş vuruşlarda aralık medyanı %2'ye kadar yanılır; boşluk ~25 vuruşu
        // geçince `gap.round()` bir vuruş yanlış sayardı (bpm_exact 128,41, dj_ready false).
        for (bpm, gap) in [
            (128.0, 30.0),
            (128.37, 20.0),
            (140.0, 40.0),
            (101.0, 30.0),
            (174.0, 25.0),
            (91.0, 35.0),
        ] {
            for step in [0.02, 1.0 / 60.0] {
                let (truth, beats) = with_gap(bpm, step, 80.0, gap);
                let fit = assess(&beats, false, false, 1.0);
                let tag = format!("{bpm} BPM, {gap} sn boşluk, adım {step}");
                assert!(
                    (fit.bpm_exact - bpm).abs() < 0.02,
                    "{tag}: {}",
                    fit.bpm_exact
                );
                let (_, worst) = drift_ms(&fit, &truth);
                // Numaralandırma kaysa kayma bir periyot (yüzlerce ms) olurdu; 5 ms eşiği
                // yalnızca kuantalamanın (periyot kare adımının kesirli katı) kalıcı etkisine pay bırakır.
                assert!(worst <= 5.0, "{tag}: en büyük kayma {worst:.2} ms");
                assert!(fit.residual_median_ms <= 8.0, "{tag}: {fit:?}");
                assert!(fit.dj_ready, "{tag}: hazır değil {fit:?}");
            }
        }
    }

    #[test]
    fn cok_kisa_listede_bayrak_kapali() {
        // 8 vuruş, 4 sn: uydurma var ama bir geçiş ızgarası için kanıt az.
        let few = true_beats(120.0, 0.3, 4.3);
        assert_eq!(few.len(), 8);
        let fit = assess(&few, false, false, 1.0);
        assert!(fit.bpm_exact > 0.0);
        assert!(!fit.dj_ready, "{fit:?}");
    }

    #[test]
    fn yuzde_dort_kayik_vurusta_bayrak_kapali() {
        // 400 vuruşun 16'sı (%4) 120 ms kaymış: %95 bunu görmezdi, %99 görür.
        let mut beats = true_beats(120.0, 0.3, 200.2);
        assert_eq!(beats.len(), 400);
        for i in (5..400).step_by(25) {
            beats[i] += 0.12;
        }
        let fit = assess(&beats, false, false, 1.0);
        assert!(!fit.dj_ready, "{fit:?}");
    }

    #[test]
    fn bayrak_iyi_ve_kotu_izgarayi_ayirir_sentetik_auc() {
        // UYARI: bu test M1b'yi (AUC ≥ 0,8) DOĞRULAMAZ. Etiket ("iyi/kötü") ile bayrak aynı
        // yapay kaymadan türetildiği için büyük ölçüde totolojiktir; yalnızca bayrağın ve artığın
        // yönünün doğru olduğunu (kayık vuruş → düşük puan) sınar. M1b gerçek GTZAN ölçümüyle
        // (`ritim_olcum`) yapılacaktır.
        // `ritim_olcum`un M1b ölçümünün küçük sentetik karşılığı: "iyi" şarkı (vuruş F ≥ 0,9)
        // kare adımına oturmuş düzenli vuruşlar; "kötü" şarkı vuruşlarının üçte biri 80–200 ms
        // kaymış, kalanı yerinde. Bayrağın ve −%95 artık puanının AUC'si.
        use crate::analysis::evaluate::{f_measure, roc_auc, BEAT_TOLERANCE};
        let mut rng = Rng(1234);
        let mut flag_scored = Vec::new();
        let mut residual_scored = Vec::new();
        for i in 0..60 {
            let bpm = 80.0 + f64::from(i) * 1.7;
            let truth = true_beats(bpm, 0.3 + rng.next() * 0.4, 60.0);
            let bad = i % 2 == 1;
            let detected: Vec<f64> = truth
                .iter()
                .map(|t| {
                    let step = (t / 0.02).round() * 0.02;
                    if bad && rng.next() < 0.33 {
                        let sign = if rng.next() < 0.5 { -1.0 } else { 1.0 };
                        step + sign * (0.08 + rng.next() * 0.12)
                    } else {
                        step
                    }
                })
                .collect();
            let good = f_measure(&detected, &truth, BEAT_TOLERANCE) >= 0.9;
            assert_eq!(good, !bad, "{i}: etiket beklenenden farklı");
            let fit = assess(&detected, false, false, 1.0);
            flag_scored.push((if fit.dj_ready { 1.0 } else { 0.0 }, good));
            residual_scored.push((-f64::from(fit.residual_p95_ms), good));
        }
        assert_eq!(roc_auc(&flag_scored), Some(1.0));
        // Sürekli puan: yarım periyodu aşan kayık vuruş komşu vuruşla aynı yuvaya düşüp elenir
        // (artığa girmez), bu yüzden bazı kötü şarkılar temiz görünür; yine de ayrım güçlü.
        let auc = roc_auc(&residual_scored).unwrap();
        assert!(auc >= 0.9, "artık AUC {auc}");
    }
}
