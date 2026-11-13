//! Davul ağının etkinliğinden vuruş anları: ADTOF'un tepe seçicisi (`adtof/model/peakPicking.py`) madmom'un
//! `NotePeakPickingProcessor`'ıdır; ayarları `threshold=t, smooth=0, pre_avg=0.1, post_avg=0.01, pre_max=0.02,
//! post_max=0.01, combine=0.02, fps=100` (sınıf başına eşik, [`THRESHOLDS`]). madmom'un hesabı
//! (`features/onsets.py` `peak_picking`, `utils.combine_events`), kare olarak:
//!
//! 1. **Kayan ortalama:** kare `i` için `[i − 10, i + 1]` (12 kare; scipy `uniform_filter`, `origin = 4`, dışı 0) —
//!    scipy'nin yolu: ilk pencerenin toplamı, sonra her adımda yeni − eski, her çıktı toplam / 12 (f64), sonuç float32.
//! 2. **Eşik:** `a ≥ ortalama + t` (float32) olan karenin değeri kalır, öbürü 0.
//! 3. **Yerel en büyük:** `[i − 2, i + 1]` içindeki en büyüğe eşit olan (ve 0 olmayan) kare tepedir.
//! 4. **Birleştirme:** son tutulan tepeden en çok 2 kare (0,02 sn) sonraki tepe atılır (`combine='left'`).
//!
//! Kare `i`'nin zamanı `i / 100` sn (`Frame_RNN`: `labelOffset = 0`). Gücü o karenin etkinliğidir (0..1).

use super::drum_net::CLASSES;

/// ADTOF'un yayımlanan eşikleri (`hyperparameters.py` "Frame_RNN" `peakThreshold`; sıra `LABELS_5`: 35 bas davul,
/// 38 trampet, 47 tom, 42 hi-hat, 49 zil). Python'daki değerler aynen (0.22000000000000003 vb.); karşılaştırma
/// float32'de yapılır.
pub const THRESHOLDS: [f64; CLASSES] = [
    0.220_000_000_000_000_03,
    0.240_000_000_000_000_02,
    0.320_000_000_000_000_06,
    0.220_000_000_000_000_03,
    0.300_000_000_000_000_04,
];
/// Kayan ortalamanın geçmiş ve gelecek payı (kare).
const PRE_AVG: usize = 10;
const POST_AVG: usize = 1;
/// Yerel en büyüğün geçmiş ve gelecek payı (kare).
const PRE_MAX: usize = 2;
const POST_MAX: usize = 1;
/// Bu kadar kare içindeki tepeler birleştirilir (0,02 sn).
const COMBINE: usize = 2;

/// Tek bir sınıfın etkinliğinden tepe kareleri (artan sırada).
pub fn peaks(activation: &[f32], threshold: f64) -> Vec<usize> {
    let n = activation.len();
    if n == 0 {
        return Vec::new();
    }
    let at = |i: isize| -> f64 {
        if i < 0 || i as usize >= n {
            0.0
        } else {
            f64::from(activation[i as usize])
        }
    };
    let size = PRE_AVG + POST_AVG + 1;
    let threshold = threshold as f32;
    // 1–2: kayan ortalama (scipy'nin toplama sırasıyla) ve eşik.
    let mut detections = vec![0.0f32; n];
    let mut sum: f64 = (0..size as isize).map(|k| at(k - PRE_AVG as isize)).sum();
    for i in 0..n {
        if i > 0 {
            let i = i as isize;
            sum += at(i + POST_AVG as isize) - at(i - PRE_AVG as isize - 1);
        }
        let avg = (sum / size as f64) as f32;
        let a = activation[i];
        if a >= avg + threshold {
            detections[i] = a;
        }
    }
    // 3–4: yerel en büyük, sonra birleştirme.
    let mut out: Vec<usize> = Vec::new();
    for i in 0..n {
        let d = detections[i];
        if d == 0.0 || !d.is_finite() {
            continue;
        }
        let from = i.saturating_sub(PRE_MAX);
        let to = (i + POST_MAX).min(n - 1);
        let max = detections[from..=to].iter().copied().fold(0.0f32, f32::max);
        if d != max {
            continue;
        }
        if out.last().is_some_and(|&last| i - last <= COMBINE) {
            continue;
        }
        out.push(i);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// madmom'un sınandığı dizinin aynısı (float32 bölme ve çarpma iki dilde de tam yuvarlanır).
    fn sequence(n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let a = ((i * 37) % 101) as f32 / 101.0;
                let b = ((i * 13) % 7) as f32 / 7.0;
                a * a * b
            })
            .collect()
    }

    /// Beklenen kareler madmom 0.17.dev0'ın `NotePeakPickingProcessor`'ından (ADTOF'un ayarlarıyla) okundu.
    #[test]
    fn madmomun_sectigi_tepeler() {
        let x = sequence(400);
        let want_022 = [
            2, 8, 16, 30, 38, 43, 57, 60, 65, 79, 87, 92, 106, 109, 114, 120, 128, 136, 141, 150,
            155, 163, 169, 177, 191, 199, 204, 218, 221, 226, 232, 240, 248, 253, 262, 267, 275,
            281, 289, 297, 302, 311, 316, 324, 330, 333, 338, 352, 360, 365, 379, 382, 387, 393,
        ];
        assert_eq!(peaks(&x, THRESHOLDS[0]), want_022);
        let want_024 = [
            2, 8, 16, 30, 38, 43, 57, 60, 65, 79, 87, 92, 106, 114, 120, 128, 141, 150, 155, 169,
            177, 191, 199, 204, 218, 226, 232, 240, 248, 253, 262, 267, 275, 281, 289, 311, 316,
            330, 333, 338, 352, 360, 365, 379, 387, 393,
        ];
        assert_eq!(peaks(&x, THRESHOLDS[1]), want_024);
        let low = peaks(&x, 0.05);
        assert_eq!(low.len(), 89);
        assert_eq!(&low[..8], &[2, 5, 8, 16, 19, 24, 30, 38]);
        assert_eq!(&low[80..], &[365, 368, 373, 376, 379, 382, 387, 390, 393]);
    }

    /// İki sınır durumu, beklenenler madmom 0.17.dev0'dan (ADTOF'un ayarları, eşik 0,22): (1) tek tepe 0,24 (float32):
    /// kayan ortalama 0,24 / 12 = 0,02 ile eşik toplamı tam 0,24 eder; madmom `≥` ile seçer (`>` seçmezdi). (2) 1,0;
    /// 0; 0,95; 0,3; 0,9: son kare yalnızca `[i − 1, i + 1]`'in en büyüğü, `[i − 2, i + 1]`'in değil; madmom
    /// (`pre_max = 2`) seçmez (`pre_max = 1` seçerdi).
    #[test]
    fn esitlikte_secer_ve_iki_kare_geriye_bakar() {
        let mut x = vec![0.0f32; 30];
        x[15] = 0.24;
        assert_eq!(peaks(&x, THRESHOLDS[0]), [15]);
        let mut y = vec![0.0f32; 30];
        y[5] = 1.0;
        y[7] = 0.95;
        y[8] = 0.3;
        y[9] = 0.9;
        assert_eq!(peaks(&y, THRESHOLDS[0]), [5]);
    }

    #[test]
    fn duz_tepe_birlesir_esik_ve_kenarlar() {
        assert!(peaks(&[], 0.2).is_empty());
        assert!(peaks(&[0.0; 50], 0.2).is_empty());
        // Eşit üç kare: üçü de yerel en büyük; ilki tutulur, 2 kare içindekiler birleşir.
        let mut x = vec![0.0f32; 40];
        x[20..23].fill(0.9);
        assert_eq!(peaks(&x, 0.22), [20]);
        // 3 kare arayla iki tepe ayrı kalır; eşiğin altındaki atılır.
        let mut x = vec![0.0f32; 40];
        x[10] = 0.8;
        x[13] = 0.7;
        x[30] = 0.2;
        assert_eq!(peaks(&x, 0.22), [10, 13]);
        // İlk ve son kare de tepe olabilir.
        let mut x = vec![0.0f32; 12];
        x[0] = 0.9;
        x[11] = 0.9;
        assert_eq!(peaks(&x, 0.22), [0, 11]);
        // Sonlu olmayan değer tepe sayılmaz.
        let mut x = vec![0.0f32; 12];
        x[5] = f32::NAN;
        x[8] = f32::INFINITY;
        assert!(peaks(&x, 0.22).is_empty());
    }
}
