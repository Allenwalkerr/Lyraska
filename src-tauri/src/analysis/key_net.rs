//! "Ton paketi"nin ağı: madmom'un ton ağı (Korzeniowski ve Widmer, "Genre-Agnostic Key Classification with
//! Convolutional Neural Networks", ISMIR 2018; madmom 0.16.1 `models/key/2018/key_cnn.pkl`) ONNX'e çevrilmiş
//! hâliyle `tract` üzerinde. Giriş [`super::key_features`]'in log-filtreli spektrogramı, çıkış 24 tonun olasılığı.
//!
//! - **Yerel paket** (CLAUDE.md "Yerel model paketleri"): ağırlıkların lisansı CC BY-NC-SA 4.0 (ticari olmayan);
//!   model depoya, kurulum dosyasına ve herkese açık sürüme girmez. Kullanıcı paketi Ayarlar'dan kurar
//!   ([`super::key_package`]); dosya veri klasöründe `ton-paketi/` altında durur. Paket yoksa ton
//!   [`super::key`]'in yoluyla bulunur.
//! - **Dosya güvenilmez sayılır:** bilinen özetle ([`MODEL_SHA256`]) aynı değilse açılmaz; bir kez okunur, aynı
//!   baytlar hem özetlenir hem açılır (ritim modelinin kuralı).
//! - **Güven:** ağın en büyük olasılığı `p`. Ton v2'nin güven kalibrasyonu `p ≥ 0,30`'u önerdi
//!   (`docs/arastirma/ton-olcum/v2/SONUC.md`); ürünün tek gösterme eşiği [`KEY_CONFIDENCE_MIN`] (0,35) olduğundan
//!   `p` parça parça doğrusal olarak o ölçeğe taşınır ([`confidence`]): 0 ↔ 0, 0,30 ↔ 0,35, 1 ↔ 1. Seçici de aynı
//!   eşiği ve aynı [`MusicalKey`]'i kullanır.
//! - **İş parçacığı:** ağ kısa ömürlü bir iş parçacığında çalışır (tract'ın AVX çekirdekleri `vzeroupper` yapmadan
//!   döner; aynı iş parçacığındaki sonraki kayan nokta işi yavaşlar, bkz. `lyrics_model`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use sha2::{Digest, Sha256};
use tract_onnx::prelude::*;

use super::key::{MusicalKey, KEY_CONFIDENCE_MIN, PITCH_CLASSES};
use super::key_features::{KeyFrame, FPS, N_BANDS};

/// Paketteki model dosyasının adı ve bilinen özeti (`ton-modeli/onnx_cevir.py`'nin madmom 0.16.1
/// `key_cnn.pkl`'den ürettiği ONNX; onnx 1.18 ve 1.23'te bayt bayt aynı).
pub const MODEL_FILE: &str = "ton-modeli.onnx";
pub const MODEL_SHA256: &str = "6fa7309501a89f0020bdcd4ed77c34135d0c3f5bbb4fd328f58651c2a43b6bde";
/// Model dosyasının boyutu (bayt).
pub const MODEL_BYTES: u64 = 2_666_691;
/// Açılacak dosyanın en büyük boyu.
const MAX_MODEL_BYTES: u64 = 16 << 20;
/// En uzun şarkı (sn): ritim ve söz modelleriyle aynı sınır; daha uzunu (ör. saatlik set) ağla analiz edilmez.
pub const MAX_SECS: usize = 20 * 60;
/// En çok kare.
pub const MAX_FRAMES: usize = MAX_SECS * FPS;
/// En az kare: ağ zamanı üç kez yarıya indirir (2 × 2 havuz); 8 kareden (1,6 sn) kısa girişte ortalanacak
/// zaman kalmaz.
pub const MIN_FRAMES: usize = 8;
/// Ton v2'nin kalibrasyonunun önerdiği olasılık eşiği; ürünün [`KEY_CONFIDENCE_MIN`]'ine eşlenir.
pub const PROBABILITY_GATE: f64 = 0.30;
/// Sınıf sayısı (12 majör + 12 minör).
pub const CLASSES: usize = 2 * PITCH_CLASSES;

#[derive(Debug, thiserror::Error)]
pub enum KeyNetError {
    #[error("ton modeli okunamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("ton modeli bilinen dosya değil (bozuk ya da başka bir model)")]
    WrongModel,
    #[error("ton modeli çalıştırılamadı: {0}")]
    Run(String),
}

impl From<TractError> for KeyNetError {
    fn from(e: TractError) -> Self {
        Self::Run(e.to_string())
    }
}

/// Ağın olasılığından ürünün güven ölçeğine (bkz. modül belgesi).
pub fn confidence(probability: f64) -> f64 {
    let p = probability.clamp(0.0, 1.0);
    let gate = f64::from(KEY_CONFIDENCE_MIN);
    if p <= PROBABILITY_GATE {
        p * gate / PROBABILITY_GATE
    } else {
        gate + (p - PROBABILITY_GATE) * (1.0 - gate) / (1.0 - PROBABILITY_GATE)
    }
}

/// madmom'un sınıf sırası (`KEY_LABELS`): 0 = La majör … 11 = La♭ majör, 12 = la minör … 23 = sol♯ minör.
/// Dönüş: (tonik, 0 = Do; minör mü).
pub fn class_key(index: usize) -> (usize, bool) {
    (
        (9 + index % PITCH_CLASSES) % PITCH_CLASSES,
        index >= PITCH_CLASSES,
    )
}

/// 24 olasılıktan ton: en olası sınıf ve güveni. Olasılıklar sonlu değilse `None`.
pub fn key_from_probabilities(probabilities: &[f32; CLASSES]) -> Option<MusicalKey> {
    if !probabilities.iter().all(|p| p.is_finite()) {
        return None;
    }
    let (index, &p) = probabilities
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    let (tonic, minor) = class_key(index);
    Some(MusicalKey::new(tonic, minor, confidence(f64::from(p))))
}

/// Açılmış ton ağı.
pub struct KeyNet {
    model: InferenceModel,
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

impl KeyNet {
    /// Model dosyasını açar; özeti `sha256` ile aynı olmalı.
    pub fn open(path: &Path, sha256: &str) -> Result<Self, KeyNetError> {
        if std::fs::metadata(path)?.len() > MAX_MODEL_BYTES {
            return Err(KeyNetError::WrongModel);
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_MODEL_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_MODEL_BYTES || hex(&Sha256::digest(&bytes)) != sha256 {
            return Err(KeyNetError::WrongModel);
        }
        let model = tract_onnx::onnx()
            .with_ignore_output_shapes(true)
            .with_ignore_value_info(true)
            .model_for_read(&mut bytes.as_slice())?;
        Ok(Self { model })
    }

    /// Spektrogramın 24 olasılığı (aynı iş parçacığında). [`MIN_FRAMES`]'ten kısa girişte `None`.
    fn run(&self, frames: &[KeyFrame]) -> Result<Option<[f32; CLASSES]>, KeyNetError> {
        let t = frames.len();
        if t < MIN_FRAMES {
            return Ok(None);
        }
        let plan = self
            .model
            .clone()
            .with_input_fact(0, f32::fact([1, 1, t, N_BANDS]).into())?
            .into_optimized()?
            .into_runnable()?;
        let flat: Vec<f32> = frames
            .iter()
            .flat_map(|f| f.iter().map(|&v| if v.is_finite() { v } else { 0.0 }))
            .collect();
        let tensor: Tensor = tract_ndarray::Array4::from_shape_vec((1, 1, t, N_BANDS), flat)
            .map_err(|e| KeyNetError::Run(e.to_string()))?
            .into();
        let outputs = plan.run(tvec!(tensor.into()))?;
        let view = outputs
            .first()
            .ok_or_else(|| KeyNetError::Run("çıktı eksik".into()))?
            .to_plain_array_view::<f32>()?;
        if view.shape() != [1, CLASSES] {
            return Err(KeyNetError::Run(format!(
                "beklenmeyen çıktı şekli {:?}",
                view.shape()
            )));
        }
        let mut out = [0.0f32; CLASSES];
        for (o, &v) in out.iter_mut().zip(view.iter()) {
            *o = v;
        }
        Ok(Some(out))
    }

    /// Spektrogramın 24 olasılığı; ağ kısa ömürlü ayrı bir iş parçacığında çalışır. Şarkı ağ için çok kısaysa
    /// (< [`MIN_FRAMES`]) `None`.
    pub fn probabilities(
        &self,
        frames: &[KeyFrame],
    ) -> Result<Option<[f32; CLASSES]>, KeyNetError> {
        // Ağ açanın önceliğinde (arka plan işinde normalin altı; `priority`).
        let level = crate::priority::current();
        std::thread::scope(|scope| {
            // İş parçacığı açılamazsa (işletim sistemi kaynağı) hata döner, panik olmaz.
            match std::thread::Builder::new()
                .name("lyraska-ton-agi".to_owned())
                .spawn_scoped(scope, || {
                    level.apply();
                    self.run(frames)
                }) {
                Ok(handle) => handle
                    .join()
                    .unwrap_or_else(|_| Err(KeyNetError::Run("ton ağı çöktü".into()))),
                Err(e) => Err(KeyNetError::Run(format!("iş parçacığı açılamadı: {e}"))),
            }
        })
    }

    /// Şarkının tonu ve güveni; şarkı ağ için çok kısaysa `None`.
    pub fn key(&self, frames: &[KeyFrame]) -> Result<Option<MusicalKey>, KeyNetError> {
        Ok(self
            .probabilities(frames)?
            .and_then(|p| key_from_probabilities(&p)))
    }
}

/// Programın ortak ton ağı: paket klasörü ([`set_package_dir`]) ve açılmış ağ. Paket çalışırken kurulabildiği ve
/// kaldırılabildiği için [`reload`] ile yenilenir.
struct Shared {
    dir: Option<PathBuf>,
    /// `None`: henüz bakılmadı; `Some(None)`: paket yok ya da açılamadı.
    net: Option<Option<Arc<KeyNet>>>,
}

static SHARED: RwLock<Shared> = RwLock::new(Shared {
    dir: None,
    net: None,
});

/// Paketin klasörünü kaydeder (program açılırken). Ağ ilk istendiğinde açılır.
pub fn set_package_dir(dir: PathBuf) {
    if let Ok(mut shared) = SHARED.write() {
        shared.dir = Some(dir);
        shared.net = None;
    }
}

/// Paket kurulunca ya da kaldırılınca: ağ bir sonraki istekte yeniden açılır.
pub fn reload() {
    if let Ok(mut shared) = SHARED.write() {
        shared.net = None;
    }
}

/// Programın ortak ağı: paket kurulu ve açılabiliyorsa. Açılamayan paket günlüğe yazılır; ton o zaman
/// [`super::key`]'in yoluyla bulunur.
pub fn shared() -> Option<Arc<KeyNet>> {
    if let Ok(shared) = SHARED.read() {
        if let Some(net) = &shared.net {
            return net.clone();
        }
    }
    let Ok(mut shared) = SHARED.write() else {
        return None;
    };
    if let Some(net) = &shared.net {
        return net.clone();
    }
    let path = shared.dir.as_ref().map(|d| d.join(MODEL_FILE));
    let net = match path {
        Some(path) if path.is_file() => match KeyNet::open(&path, MODEL_SHA256) {
            Ok(net) => {
                crate::diagnostics::info(&format!("Ton paketi: {}", path.display()));
                Some(Arc::new(net))
            }
            Err(e) => {
                crate::diagnostics::error(&format!("Ton paketi açılamadı: {e}"));
                None
            }
        },
        _ => None,
    };
    shared.net = Some(net.clone());
    net
}

/// Deneme modeli (`tests/data/ton-modeli/uret.py`; bkz. oradaki belge). Başka modüllerin testleri için.
#[cfg(test)]
pub(crate) fn test_model() -> KeyNet {
    KeyNet::open(&tests::test_path(), tests::TEST_SHA256).expect("deneme modeli açılır")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::analysis::key_features::spectrogram_i16;

    pub(crate) const TEST_SHA256: &str =
        "b74cbf632b232f84d2d2f9b076257afc6b9fc204009201111d5402c4302866d8";

    pub(crate) fn test_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/ton-modeli/deneme.onnx")
    }

    #[test]
    fn guven_olcegi_esigi_urunun_esigine_tasir() {
        assert_eq!(confidence(0.0), 0.0);
        assert!((confidence(PROBABILITY_GATE) - f64::from(KEY_CONFIDENCE_MIN)).abs() < 1e-12);
        assert!((confidence(1.0) - 1.0).abs() < 1e-12);
        assert!((confidence(0.15) - f64::from(KEY_CONFIDENCE_MIN) / 2.0).abs() < 1e-12);
        // Tekdüze artan; aralık dışı kırpılır.
        let mut last = -1.0;
        for i in 0..=100 {
            let c = confidence(f64::from(i) / 100.0);
            assert!(c > last);
            last = c;
        }
        assert_eq!(confidence(-0.2), 0.0);
        assert_eq!(confidence(1.7), 1.0);
        // Eşiğin hemen altı gösterilmez, üstü gösterilir.
        let below = MusicalKey::new(0, false, confidence(0.299));
        let above = MusicalKey::new(0, false, confidence(0.301));
        assert!(!below.is_confident() && above.is_confident());
    }

    #[test]
    fn madmom_sinif_sirasi() {
        // KEY_LABELS: 'A major', 'Bb major', 'B major', 'C major', … 'Ab major', 'A minor', … 'G# minor'.
        assert_eq!(class_key(0), (9, false));
        assert_eq!(class_key(1), (10, false));
        assert_eq!(class_key(3), (0, false));
        assert_eq!(class_key(11), (8, false));
        assert_eq!(class_key(12), (9, true));
        assert_eq!(class_key(15), (0, true));
        assert_eq!(class_key(23), (8, true));
        let mut p = [0.01f32; CLASSES];
        p[15] = 0.77; // do minör
        let key = key_from_probabilities(&p).unwrap();
        assert_eq!(
            (key.tonic, key.minor, key.camelot_code()),
            (0, true, "5A".into())
        );
        assert!((f64::from(key.confidence) - confidence(0.77)).abs() < 1e-6);
        p[3] = f32::NAN;
        assert_eq!(key_from_probabilities(&p), None);
    }

    #[test]
    fn bilinmeyen_model_acilmaz() {
        assert!(matches!(
            KeyNet::open(&test_path(), MODEL_SHA256),
            Err(KeyNetError::WrongModel)
        ));
        assert!(matches!(
            KeyNet::open(&test_path().with_file_name("yok.onnx"), TEST_SHA256),
            Err(KeyNetError::Io(_))
        ));
    }

    /// Deneme modeli: bant `b`'nin zaman ve frekans ortalamasından 24 sınıfın logiti (bkz. `uret.py`); en güçlü
    /// bandı belli bir tona götürür.
    #[test]
    fn deneme_modeli_sesten_tona() {
        let net = test_model();
        // Kısa giriş: ağ çalıştırılmaz, sonuç yok; tam sınırda çalışır.
        assert!(net
            .probabilities(&[[0.0; N_BANDS]; MIN_FRAMES - 1])
            .unwrap()
            .is_none());
        assert!(net
            .probabilities(&[[0.0; N_BANDS]; MIN_FRAMES])
            .unwrap()
            .is_some_and(|p| p.iter().all(|v| v.is_finite())));
        let sr = f64::from(crate::analysis::key_features::SAMPLE_RATE);
        let signal: Vec<i16> = (0..(4.0 * sr) as usize)
            .map(|i| (12_000.0 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin()) as i16)
            .collect();
        let frames = spectrogram_i16(&signal);
        let p = net.probabilities(&frames).unwrap().unwrap();
        let total: f32 = p.iter().sum();
        assert!((total - 1.0).abs() < 1e-4, "olasılıkların toplamı {total}");
        let key = net.key(&frames).unwrap().unwrap();
        assert_eq!(
            (key.tonic, key.minor),
            (9, true),
            "La'nın bandı la minöre gider"
        );
    }

    /// Gerçek paketin ağı (elle; `LYRASKA_TON_PAKETI` model dosyası): madmom'un belge örneğindeki gibi her sınıfa
    /// olasılık verir, toplamı 1.
    #[test]
    #[ignore = "gerçek ton paketi gerekir; elle: LYRASKA_TON_PAKETI (ton-modeli.onnx)"]
    fn gercek_paket_acilir_ve_calisir() {
        let path = PathBuf::from(std::env::var("LYRASKA_TON_PAKETI").expect("model yolu"));
        let net = KeyNet::open(&path, MODEL_SHA256).expect("açılır");
        let sr = f64::from(crate::analysis::key_features::SAMPLE_RATE);
        // La minör akoru (La3, Do4, Mi4) ve basta La2, 20 sn.
        let signal: Vec<i16> = (0..(20.0 * sr) as usize)
            .map(|i| {
                let t = i as f64 / sr;
                let x: f64 = [110.0, 220.0, 261.626, 329.628]
                    .iter()
                    .map(|f| 5000.0 * (2.0 * std::f64::consts::PI * f * t).sin())
                    .sum();
                x as i16
            })
            .collect();
        let t = std::time::Instant::now();
        let p = net
            .probabilities(&spectrogram_i16(&signal))
            .unwrap()
            .unwrap();
        println!("{:.3} sn; {p:?}", t.elapsed().as_secs_f64());
        assert!((p.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        let key = key_from_probabilities(&p).unwrap();
        println!("ton {} {}", key.camelot_code(), key.confidence);
    }
}
