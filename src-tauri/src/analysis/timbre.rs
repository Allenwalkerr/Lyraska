//! Tını vektörü v1 (Otomatik DJ S3 / F2): şarkının saklanan 32 bant karelerinden sabit boyutlu
//! bir "tını / stil" özeti. Saf hesap; şarkıyı yeniden çözmez, ses yoluna ve veritabanına dokunmaz.
//!
//! Tanım ve gerekçe: `docs/arastirma/tini-olcum/README.md` (ölçümden önce yazıldı). Kısaca, sessiz
//! olmayan karelerde (dB'ye çevrilmiş seviye `x`):
//!
//! - göreli bant ortalaması (32): bant ortalaması − genel ortalama (kazançtan bağımsız biçim);
//! - bant sapması (32);
//! - bant kepstrumu sapması (12): karenin 32 bandına dik DCT-II, katsayı 1…12;
//! - spektral eğim sapması (1): karede bant numarasına en küçük kareler eğimi;
//! - spektral akı (2): ardışık karelerde bant başına artışın ortalaması; ortalama ve sapma;
//! - bant arası ilinti (28): 8 kaba bandın Pearson ilintisinin üst üçgeni.

use super::spectrogram::BANDS;

/// Vektörün boyutu.
pub const DIMENSIONS: usize = 107;
/// Vektör için gereken en az sessiz olmayan kare (60 kare/sn'de 1 sn).
pub const MIN_FRAMES: usize = 60;
/// Kepstrum katsayıları (1…12; 0. katsayı genel yüksekliktir, alınmaz).
const CEPSTRA: usize = 12;
/// Kaba bant sayısı (bant arası ilinti için; her biri dört ardışık bant).
const COARSE: usize = 8;
/// Bir seviye adımının desibel karşılığı (0…255 ↔ 60 dB; `spectrogram::to_level`).
const DB_PER_LEVEL: f64 = 60.0 / 255.0;

/// Vektörün parçalarının başlangıçları (ölçüm ve testler için).
pub const MEAN_START: usize = 0;
pub const STD_START: usize = MEAN_START + BANDS;
pub const CEPSTRUM_START: usize = STD_START + BANDS;
pub const SLOPE_INDEX: usize = CEPSTRUM_START + CEPSTRA;
pub const FLUX_START: usize = SLOPE_INDEX + 1;
pub const CORRELATION_START: usize = FLUX_START + 2;

/// Kare başına `BANDS` seviyelik (0…255, art arda) dizilimden tını vektörü. Sessiz olmayan kare
/// [`MIN_FRAMES`]'ten azsa (sessiz ya da çok kısa şarkı) `None`. Eksik son kare atılır.
pub fn timbre_vector(levels: &[u8]) -> Option<[f64; DIMENSIONS]> {
    let frames: Vec<[f64; BANDS]> = levels
        .chunks_exact(BANDS)
        .filter(|frame| frame.iter().any(|&l| l > 0))
        .map(|frame| std::array::from_fn(|b| f64::from(frame[b]) * DB_PER_LEVEL))
        .collect();
    if frames.len() < MIN_FRAMES {
        return None;
    }
    let n = frames.len() as f64;
    let mut out = [0.0; DIMENSIONS];

    // Bant ortalaması ve sapması.
    let mut mean = [0.0; BANDS];
    for frame in &frames {
        for (m, &x) in mean.iter_mut().zip(frame) {
            *m += x / n;
        }
    }
    let overall = mean.iter().sum::<f64>() / BANDS as f64;
    for b in 0..BANDS {
        out[MEAN_START + b] = mean[b] - overall;
        out[STD_START + b] = std_dev(frames.iter().map(|f| f[b]), mean[b], n);
    }

    // Kepstrum ve eğim: kare başına değerler, sonra sapma.
    let basis = dct_basis();
    let mut cepstra = vec![[0.0; CEPSTRA]; frames.len()];
    let mut slopes = Vec::with_capacity(frames.len());
    let center = (BANDS as f64 - 1.0) / 2.0;
    let spread: f64 = (0..BANDS).map(|b| (b as f64 - center).powi(2)).sum();
    for (frame, cep) in frames.iter().zip(&mut cepstra) {
        for (c, row) in cep.iter_mut().zip(&basis) {
            *c = row.iter().zip(frame).map(|(w, x)| w * x).sum();
        }
        let frame_mean = frame.iter().sum::<f64>() / BANDS as f64;
        let slope = frame
            .iter()
            .enumerate()
            .map(|(b, &x)| (b as f64 - center) * (x - frame_mean))
            .sum::<f64>()
            / spread;
        slopes.push(slope);
    }
    for c in 0..CEPSTRA {
        let m = cepstra.iter().map(|cep| cep[c]).sum::<f64>() / n;
        out[CEPSTRUM_START + c] = std_dev(cepstra.iter().map(|cep| cep[c]), m, n);
    }
    let slope_mean = slopes.iter().sum::<f64>() / n;
    out[SLOPE_INDEX] = std_dev(slopes.iter().copied(), slope_mean, n);

    // Spektral akı (ardışık sessiz olmayan kareler).
    let flux: Vec<f64> = frames
        .windows(2)
        .map(|w| {
            w[1].iter()
                .zip(&w[0])
                .map(|(b, a)| (b - a).max(0.0))
                .sum::<f64>()
                / BANDS as f64
        })
        .collect();
    let flux_n = flux.len() as f64;
    let flux_mean = flux.iter().sum::<f64>() / flux_n;
    out[FLUX_START] = flux_mean;
    out[FLUX_START + 1] = std_dev(flux.iter().copied(), flux_mean, flux_n);

    // Kaba bantlar arası ilinti.
    let per = BANDS / COARSE;
    let coarse: Vec<[f64; COARSE]> = frames
        .iter()
        .map(|f| {
            std::array::from_fn(|c| f[c * per..(c + 1) * per].iter().sum::<f64>() / per as f64)
        })
        .collect();
    let coarse_mean: [f64; COARSE] =
        std::array::from_fn(|c| coarse.iter().map(|f| f[c]).sum::<f64>() / n);
    let coarse_std: [f64; COARSE] =
        std::array::from_fn(|c| std_dev(coarse.iter().map(|f| f[c]), coarse_mean[c], n));
    let mut index = CORRELATION_START;
    for i in 0..COARSE {
        for j in i + 1..COARSE {
            let denominator = coarse_std[i] * coarse_std[j];
            out[index] = if denominator > 1e-9 {
                let covariance = coarse
                    .iter()
                    .map(|f| (f[i] - coarse_mean[i]) * (f[j] - coarse_mean[j]))
                    .sum::<f64>()
                    / n;
                (covariance / denominator).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            index += 1;
        }
    }
    Some(out)
}

/// Popülasyon standart sapması (`n` > 0).
fn std_dev(values: impl Iterator<Item = f64>, mean: f64, n: f64) -> f64 {
    (values.map(|v| (v - mean).powi(2)).sum::<f64>() / n)
        .max(0.0)
        .sqrt()
}

/// Dik DCT-II'nin 1…[`CEPSTRA`] satırları (32 noktada).
fn dct_basis() -> [[f64; BANDS]; CEPSTRA] {
    let scale = (2.0 / BANDS as f64).sqrt();
    std::array::from_fn(|k| {
        let k = (k + 1) as f64;
        std::array::from_fn(|b| {
            scale * (std::f64::consts::PI * k * (b as f64 + 0.5) / BANDS as f64).cos()
        })
    })
}

/// Bir başvuru kümesinden boyut başına ortalama ve sapma (standartlaştırılmış uzaklık için).
/// Sapması 0 olan boyut [`Standardizer::apply`]'da 0'a gider.
#[derive(Debug, Clone, PartialEq)]
pub struct Standardizer {
    mean: Vec<f64>,
    std: Vec<f64>,
}

impl Standardizer {
    /// Aynı boyutlu vektörlerden; küme boşsa `None`.
    pub fn fit<'a>(vectors: impl IntoIterator<Item = &'a [f64]>) -> Option<Self> {
        let vectors: Vec<&[f64]> = vectors.into_iter().collect();
        let dims = vectors.first()?.len();
        if vectors.iter().any(|v| v.len() != dims) {
            return None;
        }
        let n = vectors.len() as f64;
        let mean: Vec<f64> = (0..dims)
            .map(|d| vectors.iter().map(|v| v[d]).sum::<f64>() / n)
            .collect();
        let std = (0..dims)
            .map(|d| std_dev(vectors.iter().map(|v| v[d]), mean[d], n))
            .collect();
        Some(Self { mean, std })
    }

    /// z-puanları (boyutu uymayan vektörde fazla ya da eksik boyut yok sayılır).
    pub fn apply(&self, vector: &[f64]) -> Vec<f64> {
        vector
            .iter()
            .zip(self.mean.iter().zip(&self.std))
            .map(|(&x, (&m, &s))| if s > 1e-12 { (x - m) / s } else { 0.0 })
            .collect()
    }
}

/// Öklid uzaklığı (standartlaştırılmış vektörlerde ana ölçü).
pub fn euclidean(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// Kosinüs uzaklığı (1 − kosinüs benzerliği); sıfır vektörde 1.
pub fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm =
        a.iter().map(|x| x * x).sum::<f64>().sqrt() * b.iter().map(|y| y * y).sum::<f64>().sqrt();
    if norm > 1e-12 {
        1.0 - dot / norm
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kare kare üreten yardımcı: `f(kare, bant)` seviyesi.
    fn levels(frames: usize, f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        (0..frames)
            .flat_map(|t| (0..BANDS).map(move |b| (t, b)))
            .map(|(t, b)| f(t, b))
            .collect()
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn sabit_duz_spektrumda_her_sey_sifir() {
        let v = timbre_vector(&levels(120, |_, _| 128)).unwrap();
        assert!(v.iter().all(|&x| x.abs() < 1e-9), "{v:?}");
    }

    #[test]
    fn bilinen_egimli_sabit_spektrum() {
        // Seviye = 4·bant: dB'de x = 4·b·60/255; göreli ortalama x_b − ortalama; sapmalar 0;
        // eğim her karede aynı (sapması 0).
        let v = timbre_vector(&levels(100, |_, b| (4 * b) as u8)).unwrap();
        let step = 4.0 * DB_PER_LEVEL;
        for b in 0..BANDS {
            assert!(close(v[MEAN_START + b], step * (b as f64 - 15.5), 1e-9));
            assert!(close(v[STD_START + b], 0.0, 1e-9));
        }
        assert!(close(v[SLOPE_INDEX], 0.0, 1e-9));
        assert!(close(v[FLUX_START], 0.0, 1e-9));
        assert!(v[CEPSTRUM_START..SLOPE_INDEX]
            .iter()
            .all(|c| c.abs() < 1e-9));
    }

    #[test]
    fn iki_degerli_bantta_sapma_ve_aki() {
        // 0. bant 100 ile 200 arasında gidip gelir (öteki bantlar 50): sapma 50 seviye; akı her iki
        // karede bir 100 seviyelik artış / 32 bant.
        let v = timbre_vector(&levels(200, |t, b| match (b, t % 2) {
            (0, 0) => 100,
            (0, _) => 200,
            _ => 50,
        }))
        .unwrap();
        assert!(close(v[STD_START], 50.0 * DB_PER_LEVEL, 1e-9));
        assert!(close(v[STD_START + 1], 0.0, 1e-9));
        // 199 geçişin 100'ü artış (tek kareye geçiş).
        let rise = 100.0 * DB_PER_LEVEL / BANDS as f64;
        assert!(close(v[FLUX_START], rise * 100.0 / 199.0, 1e-9));
        assert!(v[FLUX_START + 1] > 0.0);
    }

    #[test]
    fn birlikte_oynayan_kaba_bantlar_tam_ilintili() {
        // Bas (0–3) ile tiz (28–31) aynı yönde, orta (4–7) ters yönde oynar; ötekiler sabit.
        let v = timbre_vector(&levels(120, |t, b| {
            let up = if t % 3 == 0 { 180 } else { 60 };
            match b / 4 {
                0 | 7 => up,
                1 => 240 - up,
                _ => 90,
            }
        }))
        .unwrap();
        // (0,1) ilk çift, (0,7) yedinci çift, (2,3) sabit bantlar → 0.
        assert!(close(v[CORRELATION_START], -1.0, 1e-9));
        assert!(close(v[CORRELATION_START + 6], 1.0, 1e-9));
        let pair_2_3 = CORRELATION_START + 7 + 6;
        assert!(close(v[pair_2_3], 0.0, 1e-12));
    }

    #[test]
    fn kepstrum_birinci_katsayidan_baslar() {
        // Tek kosinüs deseni (k = 1) bir kare var bir kare yok: bandın toplamı değişmez (0. katsayı
        // sabit), yalnızca 1. katsayı oynar. Vektörün kepstrum dilimi 1…12 ise ilk elemanı büyük,
        // ötekiler (u8 yuvarlamasının sızıntısı dışında) sıfırdır; dilim 0'dan başlasaydı ilk eleman 0
        // olurdu.
        let v = timbre_vector(&levels(200, |t, b| {
            let wave = (std::f64::consts::PI * (b as f64 + 0.5) / BANDS as f64).cos();
            if t % 2 == 0 {
                128
            } else {
                (128.0 + 100.0 * wave).round() as u8
            }
        }))
        .unwrap();
        // c1 = √(2/32) · 100 · Σcos² (= 16) seviye = 400 seviye; 0 ile 400 arasında gidip gelir.
        let expected = 200.0 * DB_PER_LEVEL;
        let first = v[CEPSTRUM_START];
        assert!(
            (first - expected).abs() < 0.01 * expected,
            "{first} ≠ {expected}"
        );
        for c in 1..CEPSTRA {
            assert!(
                v[CEPSTRUM_START + c] < 0.5,
                "c{}: {}",
                c + 1,
                v[CEPSTRUM_START + c]
            );
        }
    }

    #[test]
    fn kazanctan_bagimsiz() {
        let base = levels(300, |t, b| (40 + (t * 7 + b * 13) % 120) as u8);
        let louder: Vec<u8> = base.iter().map(|&l| l + 30).collect();
        let a = timbre_vector(&base).unwrap();
        let b = timbre_vector(&louder).unwrap();
        for (x, y) in a.iter().zip(&b) {
            assert!(close(*x, *y, 1e-9), "{x} ≠ {y}");
        }
    }

    #[test]
    fn uzunluktan_bagimsiz() {
        let base = levels(400, |t, b| (20 + (t * 11 + b * b) % 200) as u8);
        let twice: Vec<u8> = base.iter().chain(&base).copied().collect();
        let a = timbre_vector(&base).unwrap();
        let b = timbre_vector(&twice).unwrap();
        for (i, (x, y)) in a.iter().zip(&b).enumerate() {
            // Akıda tek sınır farkı var; geri kalanı birebir.
            let tol = if (FLUX_START..CORRELATION_START).contains(&i) {
                0.05
            } else {
                1e-9
            };
            assert!(close(*x, *y, tol), "{i}: {x} ≠ {y}");
        }
    }

    #[test]
    fn sessiz_ve_kisa_sarkida_vektor_yok() {
        assert_eq!(timbre_vector(&[]), None);
        assert_eq!(timbre_vector(&levels(10_000, |_, _| 0)), None);
        assert_eq!(timbre_vector(&levels(MIN_FRAMES - 1, |_, _| 100)), None);
        assert!(timbre_vector(&levels(MIN_FRAMES, |_, _| 100)).is_some());
        // Sessiz kareler sayılmaz: 59 sesli + çok sessiz = yok.
        let mixed = levels(5000, |t, _| if t < MIN_FRAMES - 1 { 100 } else { 0 });
        assert_eq!(timbre_vector(&mixed), None);
    }

    #[test]
    fn sessiz_kareler_vektoru_degistirmez_ve_eksik_kare_atilir() {
        let base = levels(200, |t, b| (30 + (t * 5 + b * 3) % 150) as u8);
        let mut padded = levels(50, |_, _| 0);
        padded.extend(&base);
        padded.extend(levels(80, |_, _| 0));
        padded.extend([7u8; BANDS - 1]); // eksik son kare
        let a = timbre_vector(&base).unwrap();
        let b = timbre_vector(&padded).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn degerler_sonlu_ve_boyut_sabit() {
        let v = timbre_vector(&levels(MIN_FRAMES, |t, b| ((t * 31 + b * 17) % 256) as u8)).unwrap();
        assert_eq!(v.len(), DIMENSIONS);
        assert_eq!(CORRELATION_START + COARSE * (COARSE - 1) / 2, DIMENSIONS);
        assert!(v.iter().all(|x| x.is_finite()));
        assert!(v[CORRELATION_START..]
            .iter()
            .all(|r| (-1.0..=1.0).contains(r)));
    }

    #[test]
    fn standartlastirma_ve_uzakliklar() {
        let refs: Vec<Vec<f64>> = vec![vec![0.0, 5.0, 1.0], vec![2.0, 5.0, 3.0]];
        let s = Standardizer::fit(refs.iter().map(Vec::as_slice)).unwrap();
        assert_eq!(s.apply(&[1.0, 9.0, 3.0]), vec![0.0, 0.0, 1.0]);
        assert_eq!(s.apply(&[2.0, 5.0, 1.0]), vec![1.0, 0.0, -1.0]);
        assert!(Standardizer::fit(std::iter::empty()).is_none());
        let ragged: Vec<Vec<f64>> = vec![vec![1.0], vec![1.0, 2.0]];
        assert!(Standardizer::fit(ragged.iter().map(Vec::as_slice)).is_none());
        assert!(close(euclidean(&[0.0, 3.0], &[4.0, 0.0]), 5.0, 1e-12));
        assert!(close(cosine(&[1.0, 0.0], &[0.0, 2.0]), 1.0, 1e-12));
        assert!(close(cosine(&[1.0, 1.0], &[2.0, 2.0]), 0.0, 1e-12));
        assert_eq!(cosine(&[0.0, 0.0], &[1.0, 0.0]), 1.0);
    }
}
