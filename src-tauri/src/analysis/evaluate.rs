//! Analizin doğruluğunu insan işaretlerine göre ölçme.
//!
//! Beat takibinde yaygın ölçüt **F-ölçüsü**dür (MIREX): her işaretli vuruşa en
//! fazla bir bulunan vuruş, ±70 ms içinde eşleşir; isabet (precision) ve kapsama
//! (recall) birleştirilir. Hedef (yol haritası): F ≥ 0,80.
//!
//! İnsan tuşa vuruşu biraz geç (ya da erken) basar. Bu sabit kayma ayrıca ölçülür
//! ve kaydırılmış F-ölçüsü de verilir: böylece analizin hatası ile parmağın
//! gecikmesi birbirinden ayrılır.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::key::{key_relation, KeyRelation, MarkedKey, MusicalKey};
use super::spectrogram::{analyze, Spectrogram};
use crate::audio::decode::Decoder;
use crate::audio::AudioError;

/// Eşleşme toleransı (saniye).
pub const BEAT_TOLERANCE: f64 = 0.07;

/// Bir şarkının beat değerlendirmesi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BeatEvaluation {
    /// İşaretlere doğrudan göre F-ölçüsü (0..1).
    pub f_measure: f64,
    /// İşaretlerin bulunan vuruşlara göre ortanca kayması (ms; artı: işaret geç).
    pub tap_offset_ms: f64,
    /// Bu kayma düzeltildikten sonraki F-ölçüsü.
    pub f_measure_aligned: f64,
    pub detected_bpm: Option<f64>,
    /// İşaretlerden çıkan tempo (ardışık vuruş aralıklarının ortancası).
    pub marked_bpm: Option<f64>,
    pub detected_count: usize,
    pub marked_count: usize,
    /// Programın bulduğu droplar (saniye).
    #[serde(default)]
    pub detected_drops: Vec<f64>,
    /// İşaretlenen droplardan, programın ±`DROP_TOLERANCE` içinde bulduğu.
    #[serde(default)]
    pub drop_hits: usize,
    #[serde(default)]
    pub marked_drops: usize,
    /// Programın bulduğu ton (güveni ne olursa olsun; düşükse programda gösterilmez).
    #[serde(default)]
    pub detected_key: Option<MusicalKey>,
    /// İşaretlenen ton varsa, bulunanın ona göre ilişkisi.
    #[serde(default)]
    pub key_relation: Option<KeyRelation>,
}

/// Drop eşleşme toleransı (saniye): drop bir ölçü başıdır; parmak ve ölçü payı.
pub const DROP_TOLERANCE: f64 = 1.0;

/// Bulunan vuruşları (`detected`) işaretlere (`marked`) göre değerlendirir.
pub fn evaluate_beats(
    detected: &[f64],
    detected_bpm: Option<f64>,
    marked: &[f64],
) -> BeatEvaluation {
    let offset = tap_offset(detected, marked);
    let aligned: Vec<f64> = marked.iter().map(|t| t - offset).collect();
    BeatEvaluation {
        f_measure: f_measure(detected, marked, BEAT_TOLERANCE),
        tap_offset_ms: (offset * 1000.0 * 10.0).round() / 10.0,
        f_measure_aligned: f_measure(detected, &aligned, BEAT_TOLERANCE),
        detected_bpm,
        marked_bpm: interval_bpm(marked),
        detected_count: detected.len(),
        marked_count: marked.len(),
        detected_drops: Vec::new(),
        drop_hits: 0,
        marked_drops: 0,
        detected_key: None,
        key_relation: None,
    }
}

/// Şarkıyı baştan analiz eder ve bulunan vuruşları, dropları ve tonu işaretlere göre
/// değerlendirir. Birkaç saniye sürer; arayüz iş parçacığında çağrılmaz.
pub fn evaluate_file(
    path: &Path,
    marked: &[f64],
    marked_drops: &[f64],
    marked_key: Option<MarkedKey>,
) -> Result<BeatEvaluation, AudioError> {
    let spectrogram = Spectrogram::new();
    analyze(Decoder::open(path)?, &spectrogram);
    let grid = spectrogram.beat_grid();
    let detected = grid.as_ref().map_or(&[][..], |g| &g.beats[..]);
    let mut result = evaluate_beats(detected, grid.as_ref().map(|g| g.bpm), marked);
    // Programın bulduğu droplar: güveni yeterli olanlar (ekranda gösterilenler).
    let drops: Vec<f64> = spectrogram
        .song_map()
        .map(|m| m.confident_drops().collect())
        .unwrap_or_default();
    result.drop_hits = drop_hits(&drops, marked_drops);
    result.marked_drops = marked_drops.len();
    result.detected_drops = drops;
    result.detected_key = spectrogram.key().and_then(|k| k.key);
    result.key_relation = result
        .detected_key
        .zip(marked_key)
        .map(|(detected, marked)| key_relation(&detected, marked));
    Ok(result)
}

/// İşaretli droplardan kaçı, programın bulduğu bir dropa ±`DROP_TOLERANCE` içinde.
pub fn drop_hits(detected: &[f64], marked: &[f64]) -> usize {
    marked
        .iter()
        .filter(|&&m| detected.iter().any(|&d| (d - m).abs() <= DROP_TOLERANCE))
        .count()
}

/// F-ölçüsü: her gerçek vuruşa en fazla bir tahmin, `tolerance` saniye içinde (sınır dahil).
/// İki liste de artan sırada olmalıdır. İsabet sayısı mir_eval'in (`util.match_events`) en büyük
/// iki parçalı eşleştirmesiyle aynıdır.
pub fn f_measure(estimated: &[f64], truth: &[f64], tolerance: f64) -> f64 {
    if estimated.is_empty() || truth.is_empty() {
        return 0.0;
    }
    // Her gerçek vuruşa (sırayla) penceresindeki henüz kullanılmamış en erken tahmin. Pencereler
    // aynı genişlikte olduğundan bu en çok isabeti verir: bir tahmini sonraki vuruşa bırakmak hiçbir
    // zaman daha fazla eşleştirme sağlamaz (aralık eşleştirmesinin bilinen açgözlü çözümü). Penceresinin
    // gerisinde kalan tahmin sonraki vuruşların da gerisindedir, bir daha bakılmaz. (Önceki "en yakın
    // tahmin" seçimi, vuruşlar 2 × `tolerance`'tan sık olunca isabet kaybettiriyordu.)
    let mut next = 0usize;
    let mut hits = 0usize;
    for &t in truth {
        while next < estimated.len() && estimated[next] < t - tolerance {
            next += 1;
        }
        if next < estimated.len() && estimated[next] <= t + tolerance {
            hits += 1;
            next += 1;
        }
    }
    if hits == 0 {
        return 0.0;
    }
    let precision = hits as f64 / estimated.len() as f64;
    let recall = hits as f64 / truth.len() as f64;
    2.0 * precision * recall / (precision + recall)
}

/// Eşleşen vuruşların işaretli zaman farkı (`tahmin − gerçek`, saniye): [`f_measure`]'nin eşleştirmesiyle
/// aynı (her gerçek vuruşa penceresindeki henüz kullanılmamış en erken tahmin). İki liste de artan
/// sırada olmalıdır. Modelin sistematik kaymasını (hep geç/erken) ve ızgara hatasını ölçer (M1).
pub fn matched_errors(estimated: &[f64], truth: &[f64], tolerance: f64) -> Vec<f64> {
    let mut next = 0usize;
    let mut errors = Vec::new();
    for &t in truth {
        while next < estimated.len() && estimated[next] < t - tolerance {
            next += 1;
        }
        if next < estimated.len() && estimated[next] <= t + tolerance {
            errors.push(estimated[next] - t);
            next += 1;
        }
    }
    errors
}

/// ROC eğrisi altındaki alan (Mann–Whitney): `(puan, olumlu mu)` çiftlerinde rastgele bir olumlunun
/// rastgele bir olumsuzdan yüksek puanlı olma olasılığı (eşitlik yarım sayılır). 0,5 şans, 1 kusursuz
/// ayrım. Olumlu ya da olumsuz yoksa `None`. İkili bayrak için puan 0/1 verilir.
pub fn roc_auc(scored: &[(f64, bool)]) -> Option<f64> {
    let positives: Vec<f64> = scored.iter().filter(|s| s.1).map(|s| s.0).collect();
    let negatives: Vec<f64> = scored.iter().filter(|s| !s.1).map(|s| s.0).collect();
    if positives.is_empty() || negatives.is_empty() {
        return None;
    }
    let wins: f64 = positives
        .iter()
        .map(|&p| {
            negatives
                .iter()
                .map(|&n| match p.total_cmp(&n) {
                    std::cmp::Ordering::Greater => 1.0,
                    std::cmp::Ordering::Equal => 0.5,
                    std::cmp::Ordering::Less => 0.0,
                })
                .sum::<f64>()
        })
        .sum();
    Some(wins / (positives.len() * negatives.len()) as f64)
}

/// İşaretlerin en yakın bulunan vuruşa göre ortanca kayması (saniye).
/// 100 ms'den uzaktaki işaretler (yanlış vuruş) hesaba katılmaz.
pub fn tap_offset(detected: &[f64], marked: &[f64]) -> f64 {
    let mut diffs: Vec<f64> = marked
        .iter()
        .filter_map(|&m| {
            let i = detected.partition_point(|&d| d < m);
            [i.checked_sub(1), Some(i)]
                .into_iter()
                .flatten()
                .filter_map(|j| detected.get(j))
                .map(|&d| m - d)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        })
        .filter(|d| d.abs() <= 0.1)
        .collect();
    if diffs.is_empty() {
        return 0.0;
    }
    diffs.sort_by(f64::total_cmp);
    diffs[diffs.len() / 2]
}

/// Ardışık aralıkların ortancasından tempo; en az dört işaret gerekir.
pub fn interval_bpm(times: &[f64]) -> Option<f64> {
    let mut intervals: Vec<f64> = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&d| d > 0.2 && d < 2.0)
        .collect();
    if intervals.len() < 3 {
        return None;
    }
    intervals.sort_by(f64::total_cmp);
    Some((600.0 / intervals[intervals.len() / 2]).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(start: f64, step: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| start + step * i as f64).collect()
    }

    #[test]
    fn f_olcusu_tam_eslesme_ve_kaymalar() {
        let truth = grid(1.0, 0.5, 40);
        assert_eq!(f_measure(&truth, &truth, BEAT_TOLERANCE), 1.0);
        // 60 ms kayma tolerans içinde, 80 ms dışında.
        let late: Vec<f64> = truth.iter().map(|t| t + 0.06).collect();
        assert_eq!(f_measure(&late, &truth, BEAT_TOLERANCE), 1.0);
        let too_late: Vec<f64> = truth.iter().map(|t| t + 0.08).collect();
        assert_eq!(f_measure(&too_late, &truth, BEAT_TOLERANCE), 0.0);
        // Çift tempo: isabet yarı, kapsama tam → F = 2/3.
        let double = grid(1.0, 0.25, 80);
        assert!((f_measure(&double, &truth, BEAT_TOLERANCE) - 2.0 / 3.0).abs() < 0.02);
        assert_eq!(f_measure(&[], &truth, BEAT_TOLERANCE), 0.0);
    }

    #[test]
    fn f_olcusu_tam_sinirdaki_tahmini_sayar() {
        // mir_eval (`util.match_events`): |tahmin − gerçek| ≤ pencere isabettir, sınır dahil.
        // 0,0625 ve sayılar ikilik tabanda tam yazılır: sınır gerçekten tam sınırdır.
        let tolerance = 0.0625;
        let truth = [1.0, 2.0];
        assert_eq!(f_measure(&[1.0625, 1.9375], &truth, tolerance), 1.0);
        // Sınırın bir kayan nokta adımı ötesi dışarıda.
        let beyond = [1.0625f64.next_up(), 1.9375f64.next_down()];
        assert_eq!(f_measure(&beyond, &truth, tolerance), 0.0);
    }

    #[test]
    fn f_olcusu_en_cok_isabeti_bulur() {
        // Pencereler örtüşünce (vuruşlar 2 × 70 ms'den sık) en yakını seçmek isabet kaybettirir.
        // El hesabı: gerçek 1,00 ve 1,10; tahmin 0,94 ve 1,05. 0,94 yalnızca 1,00'ın penceresinde,
        // 1,05 ikisinin de. En çok eşleştirme 1,00↔0,94 ve 1,10↔1,05: iki isabet, F = 1. (1,00'a en
        // yakın olan 1,05'i verirsek 1,10 eşsiz kalır: F = 0,5.) mir_eval'in en büyük iki parçalı
        // eşleştirmesi de 1 verir.
        assert_eq!(f_measure(&[0.94, 1.05], &[1.0, 1.1], BEAT_TOLERANCE), 1.0);
        // Aynalısı: 1,10'un yalnızca kendi penceresinde bir tahmini var.
        assert_eq!(f_measure(&[1.05, 1.16], &[1.0, 1.1], BEAT_TOLERANCE), 1.0);
    }

    #[test]
    fn parmak_gecikmesi_ayrilir() {
        let detected = grid(0.5, 0.5, 60);
        // İşaretler 90 ms geç ve biraz dağınık: doğrudan F düşük, kaydırınca yüksek.
        let marked: Vec<f64> = detected
            .iter()
            .enumerate()
            .map(|(i, t)| t + 0.09 + if i % 2 == 0 { 0.01 } else { -0.01 })
            .collect();
        let e = evaluate_beats(&detected, Some(120.0), &marked);
        assert!(e.f_measure < 0.6, "{}", e.f_measure);
        assert!(
            (e.tap_offset_ms - 90.0).abs() <= 10.0,
            "{}",
            e.tap_offset_ms
        );
        assert!(e.f_measure_aligned > 0.99, "{}", e.f_measure_aligned);
        assert!(
            (e.marked_bpm.unwrap() - 120.0).abs() < 6.0,
            "{:?}",
            e.marked_bpm
        );
        assert_eq!(e.detected_count, 60);
    }

    #[test]
    fn dosyadan_uctan_uca_degerlendirme() {
        use crate::analysis::beats::tests::drum_track;
        use crate::audio::test_util::{temp_path, write_wav};
        let rate = 22_050;
        let (samples, truth) = drum_track(120.0, 0.8, 20.0, rate, 9);
        let path = temp_path("degerlendirme.wav");
        write_wav(&path, rate, 1, samples.len(), |f, _| 0.8 * samples[f]);
        // İnsan gibi: 40 ms geç basılmış işaretler.
        let marked: Vec<f64> = truth.iter().map(|t| t + 0.04).collect();
        let e = evaluate_file(&path, &marked, &[10.0], None).unwrap();
        assert!(e.f_measure > 0.95, "{e:?}");
        assert!((e.tap_offset_ms - 40.0).abs() < 8.0, "{e:?}");
        assert!(e.f_measure_aligned > 0.95, "{e:?}");
        assert!((e.detected_bpm.unwrap() - 120.0).abs() < 0.5, "{e:?}");
        assert_eq!(e.marked_drops, 1);
        assert_eq!(e.drop_hits, 0, "düz davul kaydında drop yok");
        assert_eq!(e.key_relation, None, "ton işaretlenmedi");
        assert!(evaluate_file(&path.with_extension("yok"), &marked, &[], None).is_err());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn drop_isabeti() {
        assert_eq!(drop_hits(&[30.0, 90.0], &[30.8, 60.0, 89.5]), 2);
        assert_eq!(drop_hits(&[], &[1.0]), 0);
        // Eski (dropsuz) sonuç dosyaları da okunur.
        let old: BeatEvaluation = serde_json::from_str(
            r#"{"fMeasure":0.9,"tapOffsetMs":40,"fMeasureAligned":0.95,"detectedBpm":120,
               "markedBpm":120,"detectedCount":10,"markedCount":10}"#,
        )
        .unwrap();
        assert_eq!(old.drop_hits, 0);
        assert_eq!((old.detected_key, old.key_relation), (None, None));
    }

    #[test]
    fn tempo_ve_bos_durumlar() {
        assert_eq!(interval_bpm(&grid(0.0, 0.4687, 10)), Some(128.0));
        assert_eq!(interval_bpm(&[1.0, 1.5]), None);
        assert_eq!(tap_offset(&[], &[1.0]), 0.0);
    }

    #[test]
    fn eslesen_vuruslarin_isaretli_farki() {
        let truth = grid(1.0, 0.5, 10);
        // Hepsi 12 ms geç; bir vuruş kaçmış; bir tahmin pencere dışında.
        let mut estimated: Vec<f64> = truth.iter().map(|t| t + 0.012).collect();
        estimated.remove(3);
        estimated[7] += 0.2;
        let errors = matched_errors(&estimated, &truth, BEAT_TOLERANCE);
        assert_eq!(errors.len(), 8);
        assert!(
            errors.iter().all(|e| (e - 0.012).abs() < 1e-12),
            "{errors:?}"
        );
        assert!(matched_errors(&[], &truth, BEAT_TOLERANCE).is_empty());
    }

    #[test]
    fn roc_auc_el_hesabiyla() {
        // Olumlular 0,9 0,8 0,4; olumsuzlar 0,5 0,3: 6 çiftten 5'i doğru sıralı → 5/6.
        let scored = [
            (0.9, true),
            (0.8, true),
            (0.4, true),
            (0.5, false),
            (0.3, false),
        ];
        assert!((roc_auc(&scored).unwrap() - 5.0 / 6.0).abs() < 1e-12);
        // Eşitlik yarım: ikili bayrak, olumlu 1'in 1'i, olumsuz 1'in 0'ı → (1 + 0,5 ...)
        let flags = [(1.0, true), (0.0, true), (1.0, false), (0.0, false)];
        // Çiftler: (1,1) .5; (1,0) 1; (0,1) 0; (0,0) .5 → 2/4.
        assert!((roc_auc(&flags).unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(roc_auc(&[(1.0, true)]), None);
        assert_eq!(roc_auc(&[]), None);
    }
}
