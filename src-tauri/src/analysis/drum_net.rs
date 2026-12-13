//! "Davul paketi"nin ağı: ADTOF'un `Frame_RNN_adtofAll_0` ağı (Zehren, Alunno, Bientinesi, "High-Quality and
//! Reproducible Automatic Drum Transcription from Crowdsourced Data", Signals 4(4), 2023) ONNX'e çevrilmiş hâliyle
//! `tract` üzerinde. Giriş [`super::drum_features`]'in log-filtreli spektrogramı, çıkış kare başına (100 kare/sn)
//! beş davul sınıfının etkinliği (0..1, sigmoid; ADTOF `LABELS_5`: bas davul, trampet, tom, hi-hat, zil).
//!
//! - **Yerel paket** (CLAUDE.md "Yerel model paketleri"): ağırlıkların lisansı CC BY-NC-SA 4.0 (ticari olmayan);
//!   model depoya, kurulum dosyasına, CI'ya ve herkese açık sürüme girmez. Kullanıcı paketi Ayarlar'dan kurar
//!   ([`super::drum_package`]); dosya veri klasöründe `davul-paketi/` altında durur. Paket yoksa davul analizi yapılmaz.
//! - **Dosya güvenilmez sayılır:** bilinen özetle ([`MODEL_SHA256`]) aynı değilse açılmaz; bir kez okunur, aynı
//!   baytlar hem özetlenir hem açılır (ton paketinin kuralı).
//! - **Pencereler:** tract'ın birleşik GRU'su sabit dizi uzunluğu ister; bütün şarkıyı tek seferde vermek de bellekte
//!   yüzlerce MB tutardı (ilk evrişim katmanı 32 × T × 84). Ağ [`WINDOW`] karelik örtüşen pencerelerle çalışır; her
//!   pencerenin iki ucundan [`WARMUP`] kare (ADTOF'un uzun şarkıdaki kuralı: `trainingSequence` = 412) atılır, ilk
//!   pencere baştan, son pencere şarkının sonuna hizalanır (dolgu yok). Pencereden kısa şarkı tek seferde, kendi
//!   uzunluğuyla çalışır (resmî kodla aynı). Pencere sınırlarının etkisi `docs/arastirma/davul-olcum/PAKET-SONUC.md`.
//! - **Akan:** ürün ağı çözerken [`WindowStream`] ile çalıştırır (`drums`); [`DrumNet::activations`] bütün karelerle
//!   tek seferlik yoldur (ölçüm araçları ve eşdeğerlik testleri).
//! - **İş parçacığı:** ağ kısa ömürlü bir iş parçacığında çalışır (tract'ın AVX çekirdekleri `vzeroupper` yapmadan
//!   döner; aynı iş parçacığındaki sonraki kayan nokta işi yavaşlar, bkz. `lyrics_model`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use sha2::{Digest, Sha256};
use tract_onnx::prelude::*;

use super::drum_features::{DrumFrame, FPS, N_BANDS};

/// Paketteki model dosyasının adı ve bilinen özeti (`davul-modeli/onnx_cevir.py`'nin ADTOF'un
/// `Frame_RNN_adtofAll_0` ağırlıklarından ürettiği ONNX).
pub const MODEL_FILE: &str = "davul-modeli.onnx";
pub const MODEL_SHA256: &str = "6aa77154c3432721d07345082604daee31425245a85cfac1ba593158ba82cc87";
/// Model dosyasının boyutu (bayt).
pub const MODEL_BYTES: u64 = 1_803_570;
/// Açılacak dosyanın en büyük boyu.
const MAX_MODEL_BYTES: u64 = 16 << 20;
/// En uzun şarkı (sn): 4 saat, ritim modeliyle aynı. Ağ pencereleri çözerken akar ([`WindowStream`]); bellekte
/// bir pencerenin kareleri ve etkinlikler (saniyede 2 kB) durur. Eskiden 20 dk idi (bütün kareler bellekte).
pub const MAX_SECS: usize = 4 * 60 * 60;
/// En çok kare.
pub const MAX_FRAMES: usize = MAX_SECS * FPS;
/// Sınıf sayısı (ADTOF `LABELS_5`).
pub const CLASSES: usize = 5;
/// Ağın bir seferde gördüğü kare sayısı (40 sn).
pub const WINDOW: usize = 4000;
/// Pencerelerin uçlarından atılan ısınma payı (kare; ADTOF `predict`'in `trainingSequence`'i).
pub const WARMUP: usize = 412;

/// Bir karenin beş etkinliği (ADTOF sırası: 35 bas davul, 38 trampet, 47 tom, 42 hi-hat, 49 zil).
pub type Activation = [f32; CLASSES];

#[derive(Debug, thiserror::Error)]
pub enum DrumNetError {
    #[error("davul modeli okunamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("davul modeli bilinen dosya değil (bozuk ya da başka bir model)")]
    WrongModel,
    #[error("davul modeli çalıştırılamadı: {0}")]
    Run(String),
}

impl From<TractError> for DrumNetError {
    fn from(e: TractError) -> Self {
        Self::Run(e.to_string())
    }
}

type Plan = TypedRunnableModel;

/// Açılmış davul ağı.
pub struct DrumNet {
    model: InferenceModel,
    /// [`WINDOW`] uzunluklu plan (ilk uzun şarkıda kurulur, sonra paylaşılır).
    window_plan: Mutex<Option<Arc<Plan>>>,
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Pencerelerin başları ve her pencereden alınacak aralık (şarkının karesi olarak, `[alınan_baş, alınan_son)`).
/// `frames ≤ window` ise tek pencere. Bkz. modül belgesi.
pub fn windows(frames: usize, window: usize, warmup: usize) -> Vec<(usize, usize, usize)> {
    if frames <= window {
        return vec![(0, 0, frames)];
    }
    let step = window - 2 * warmup;
    let mut out = Vec::new();
    let mut start = 0;
    let mut done = 0;
    while start + window < frames {
        let keep_to = start + window - warmup;
        out.push((start, done, keep_to));
        done = keep_to;
        start += step;
    }
    out.push((frames - window, done, frames));
    out
}

/// Bir pencerenin etkinliklerini hesaplayan (ağ ya da testte sahtesi).
pub type RunWindow<'a> = dyn FnMut(&[DrumFrame]) -> Result<Vec<Activation>, DrumNetError> + 'a;

/// [`windows`]'un akan hâli: kareler parça parça verilir, düzenli pencere (sonuncusu dışında) kareleri gelir gelmez
/// çalışır; bellekte yalnızca sıradaki ya da son pencerenin kareleri durur. Sonucu bütün karelerle [`windows`]
/// üzerinden hesaplananla aynıdır: düzenli pencere `baş + pencere < kare sayısı` ise vardır ve kare sayısı yalnızca
/// büyür; son pencere şarkının sonuna hizalı olduğundan [`Self::finish`]'te.
pub struct WindowStream {
    window: usize,
    warmup: usize,
    /// Saklanan kareler; ilki şarkının `base`. karesi.
    frames: Vec<DrumFrame>,
    base: usize,
    total: usize,
    next_start: usize,
    done: usize,
    out: Vec<Activation>,
}

impl WindowStream {
    pub fn new(window: usize, warmup: usize) -> Self {
        Self {
            window,
            warmup,
            frames: Vec::new(),
            base: 0,
            total: 0,
            next_start: 0,
            done: 0,
            out: Vec::new(),
        }
    }

    fn part(&self, start: usize, end: usize) -> &[DrumFrame] {
        &self.frames[start - self.base..end - self.base]
    }

    /// Kareleri ekler, kareleri tamamlanan düzenli pencereleri `run` ile çalıştırır.
    pub fn push(&mut self, frames: &[DrumFrame], run: &mut RunWindow) -> Result<(), DrumNetError> {
        self.frames.extend_from_slice(frames);
        self.total += frames.len();
        self.run_regular(run)?;
        // Sıradaki düzenli pencere ve (şarkı şimdi bitse) son pencere bu karelerden önce başlamaz.
        let keep_from = self
            .next_start
            .min(self.total.saturating_sub(self.window))
            .max(self.base);
        if keep_from - self.base > self.window {
            self.frames.drain(..keep_from - self.base);
            self.base = keep_from;
        }
        Ok(())
    }

    fn run_regular(&mut self, run: &mut RunWindow) -> Result<(), DrumNetError> {
        let step = self.window - 2 * self.warmup;
        while self.next_start + self.window < self.total {
            let start = self.next_start;
            let part = run(self.part(start, start + self.window))?;
            let keep_to = start + self.window - self.warmup;
            self.out
                .extend_from_slice(&part[self.done - start..keep_to - start]);
            self.done = keep_to;
            self.next_start += step;
        }
        Ok(())
    }

    /// Şarkı bitti: son pencere (`run`), şarkı tek pencereden kısaysa onun yerine `run_short` (kendi uzunluğuyla).
    pub fn finish(
        mut self,
        run: &mut RunWindow,
        run_short: &mut RunWindow,
    ) -> Result<Vec<Activation>, DrumNetError> {
        if self.total == 0 {
            return Ok(Vec::new());
        }
        if self.total <= self.window {
            return run_short(&self.frames);
        }
        self.run_regular(run)?;
        let start = self.total - self.window;
        let part = run(self.part(start, self.total))?;
        self.out.extend_from_slice(&part[self.done - start..]);
        Ok(self.out)
    }

    /// Saklanan kare sayısı (testler).
    #[cfg(test)]
    fn held(&self) -> usize {
        self.frames.len()
    }
}

impl DrumNet {
    /// Model dosyasını açar; özeti `sha256` ile aynı olmalı.
    pub fn open(path: &Path, sha256: &str) -> Result<Self, DrumNetError> {
        if std::fs::metadata(path)?.len() > MAX_MODEL_BYTES {
            return Err(DrumNetError::WrongModel);
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_MODEL_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_MODEL_BYTES || hex(&Sha256::digest(&bytes)) != sha256 {
            return Err(DrumNetError::WrongModel);
        }
        let model = tract_onnx::onnx()
            .with_ignore_output_shapes(true)
            .with_ignore_value_info(true)
            .model_for_read(&mut bytes.as_slice())?;
        Ok(Self {
            model,
            window_plan: Mutex::new(None),
        })
    }

    fn plan(&self, frames: usize) -> Result<Arc<Plan>, DrumNetError> {
        Ok(self
            .model
            .clone()
            .with_input_fact(0, f32::fact([1, 1, frames, N_BANDS]).into())?
            .into_optimized()?
            .into_runnable()?)
    }

    fn window_plan(&self) -> Result<Arc<Plan>, DrumNetError> {
        let mut slot = self
            .window_plan
            .lock()
            .map_err(|_| DrumNetError::Run("plan kilidi bozuk".into()))?;
        if let Some(plan) = slot.as_ref() {
            return Ok(plan.clone());
        }
        let plan = self.plan(WINDOW)?;
        *slot = Some(plan.clone());
        Ok(plan)
    }

    /// Bir pencerenin etkinlikleri (aynı iş parçacığında).
    fn run_window(plan: &Arc<Plan>, frames: &[DrumFrame]) -> Result<Vec<Activation>, DrumNetError> {
        let t = frames.len();
        let flat: Vec<f32> = frames
            .iter()
            .flat_map(|f| f.iter().map(|&v| if v.is_finite() { v } else { 0.0 }))
            .collect();
        let tensor: Tensor = tract_ndarray::Array4::from_shape_vec((1, 1, t, N_BANDS), flat)
            .map_err(|e| DrumNetError::Run(e.to_string()))?
            .into();
        let outputs = plan.run(tvec!(tensor.into()))?;
        let view = outputs
            .first()
            .ok_or_else(|| DrumNetError::Run("çıktı eksik".into()))?
            .to_plain_array_view::<f32>()?;
        if view.shape() != [1, t, CLASSES] {
            return Err(DrumNetError::Run(format!(
                "beklenmeyen çıktı şekli {:?}",
                view.shape()
            )));
        }
        let mut out = vec![[0.0f32; CLASSES]; t];
        for (o, v) in out.iter_mut().flatten().zip(view.iter()) {
            *o = *v;
        }
        Ok(out)
    }

    /// Bütün şarkının etkinlikleri (aynı iş parçacığında); `pace` her pencereden önce çağrılır (arka plan analizi
    /// burada bekler), `false` dönerse iş bırakılır (`None`).
    fn run(
        &self,
        frames: &[DrumFrame],
        pace: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Vec<Activation>>, DrumNetError> {
        if frames.is_empty() {
            return Ok(Some(Vec::new()));
        }
        let parts = windows(frames.len(), WINDOW, WARMUP);
        let plan = if frames.len() <= WINDOW {
            self.plan(frames.len())?
        } else {
            self.window_plan()?
        };
        let mut out = Vec::with_capacity(frames.len());
        for (start, from, to) in parts {
            if !pace() {
                return Ok(None);
            }
            let end = (start + WINDOW).min(frames.len());
            let part = Self::run_window(&plan, &frames[start..end])?;
            out.extend_from_slice(&part[from - start..to - start]);
        }
        Ok(Some(out))
    }

    /// Bütün şarkının etkinlikleri; ağ kısa ömürlü ayrı bir iş parçacığında çalışır. `pace` `false` dönerse
    /// (program kapanıyor) `None`.
    pub fn activations(
        &self,
        frames: &[DrumFrame],
        pace: &mut (dyn FnMut() -> bool + Send),
    ) -> Result<Option<Vec<Activation>>, DrumNetError> {
        // Ağ açanın önceliğinde (arka plan işinde normalin altı; `priority`).
        let level = crate::priority::current();
        std::thread::scope(|scope| {
            // İş parçacığı açılamazsa (işletim sistemi kaynağı) hata döner, panik olmaz.
            match std::thread::Builder::new()
                .name("lyraska-davul-agi".to_owned())
                .spawn_scoped(scope, || {
                    level.apply();
                    self.run(frames, pace)
                }) {
                Ok(handle) => handle
                    .join()
                    .unwrap_or_else(|_| Err(DrumNetError::Run("davul ağı çöktü".into()))),
                Err(e) => Err(DrumNetError::Run(format!("iş parçacığı açılamadı: {e}"))),
            }
        })
    }

    /// Pencere kurallarını sınamak için: etkinlikler, pencere boyu ve ısınma payı verilerek (testler ve ölçüm aracı).
    pub fn activations_with(
        &self,
        frames: &[DrumFrame],
        window: usize,
        warmup: usize,
    ) -> Result<Vec<Activation>, DrumNetError> {
        std::thread::scope(|scope| {
            let run = || -> Result<Vec<Activation>, DrumNetError> {
                if frames.is_empty() {
                    return Ok(Vec::new());
                }
                let plan = self.plan(frames.len().min(window))?;
                let mut out = Vec::with_capacity(frames.len());
                for (start, from, to) in windows(frames.len(), window, warmup) {
                    let end = (start + window).min(frames.len());
                    let part = Self::run_window(&plan, &frames[start..end])?;
                    out.extend_from_slice(&part[from - start..to - start]);
                }
                Ok(out)
            };
            match std::thread::Builder::new()
                .name("lyraska-davul-agi".to_owned())
                .spawn_scoped(scope, run)
            {
                Ok(handle) => handle
                    .join()
                    .unwrap_or_else(|_| Err(DrumNetError::Run("davul ağı çöktü".into()))),
                Err(e) => Err(DrumNetError::Run(format!("iş parçacığı açılamadı: {e}"))),
            }
        })
    }
}

/// Akan pencereler için ağın iki çalıştırıcısı ([`WindowStream`]); ağın iş parçacığında çağrılır.
pub struct StreamRunner<'a> {
    pub net: &'a DrumNet,
}

impl StreamRunner<'_> {
    /// [`WINDOW`] karelik bir pencere.
    pub fn window(&self, frames: &[DrumFrame]) -> Result<Vec<Activation>, DrumNetError> {
        DrumNet::run_window(&self.net.window_plan()?, frames)
    }

    /// Tek pencereden kısa bütün şarkı (kendi uzunluğunda plan; resmî kodla aynı).
    pub fn short(&self, frames: &[DrumFrame]) -> Result<Vec<Activation>, DrumNetError> {
        DrumNet::run_window(&self.net.plan(frames.len())?, frames)
    }
}

/// Programın ortak davul ağı: paket klasörü ([`set_package_dir`]) ve açılmış ağ. Paket çalışırken kurulabildiği ve
/// kaldırılabildiği için [`reload`] ile yenilenir.
struct Shared {
    dir: Option<PathBuf>,
    /// `None`: henüz bakılmadı; `Some(None)`: paket yok ya da açılamadı.
    net: Option<Option<Arc<DrumNet>>>,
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

/// Programın ortak ağı: paket kurulu ve açılabiliyorsa. Açılamayan paket günlüğe yazılır.
pub fn shared() -> Option<Arc<DrumNet>> {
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
        Some(path) if path.is_file() => match DrumNet::open(&path, MODEL_SHA256) {
            Ok(net) => {
                crate::diagnostics::info(&format!("Davul paketi: {}", path.display()));
                Some(Arc::new(net))
            }
            Err(e) => {
                crate::diagnostics::error(&format!("Davul paketi açılamadı: {e}"));
                None
            }
        },
        _ => None,
    };
    shared.net = Some(net.clone());
    net
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Ağın hatası akarken ya da sonda olduğu gibi döner (panik yok, sonraki pencereler çalışmaz).
    #[test]
    fn akan_pencerede_agin_hatasi_doner() {
        let frames = vec![[0.0f32; N_BANDS]; 200];
        let mut calls = 0;
        let mut failing = |f: &[DrumFrame]| -> Result<Vec<Activation>, DrumNetError> {
            calls += 1;
            if calls == 2 {
                Err(DrumNetError::Run("deneme".into()))
            } else {
                Ok(vec![[0.0; CLASSES]; f.len()])
            }
        };
        let mut stream = WindowStream::new(40, 6);
        assert!(matches!(
            stream.push(&frames, &mut failing),
            Err(DrumNetError::Run(_))
        ));
        assert_eq!(calls, 2);
        let stream = WindowStream::new(40, 6);
        let mut fail = |_: &[DrumFrame]| -> Result<Vec<Activation>, DrumNetError> {
            Err(DrumNetError::Run("son".into()))
        };
        let mut ok = |f: &[DrumFrame]| -> Result<Vec<Activation>, DrumNetError> {
            Ok(vec![[0.0; CLASSES]; f.len()])
        };
        let mut short = WindowStream::new(40, 6);
        short.push(&frames[..10], &mut ok).unwrap();
        assert!(short.finish(&mut ok, &mut fail).is_err());
        let mut fail_short = |_: &[DrumFrame]| -> Result<Vec<Activation>, DrumNetError> {
            Err(DrumNetError::Run("son".into()))
        };
        assert!(stream
            .finish(&mut fail, &mut fail_short)
            .unwrap()
            .is_empty());
    }

    /// Akan pencereler, bütün karelerle `windows` üzerinden hesaplananla aynı: her uzunlukta (boş, tek pencere,
    /// sınırlar, çok pencere) ve her parça boyunda; bellekte bir pencereden fazlası kalmaz.
    #[test]
    fn akan_pencereler_tek_seferliyle_ayni() {
        // Sahte ağ: çıktı karenin değerine, penceredeki yerine ve pencerenin boyuna bağlı (yanlış pencere ya da
        // kayık alma farklı sonuç verir).
        let fake = |frames: &[DrumFrame]| -> Result<Vec<Activation>, DrumNetError> {
            Ok(frames
                .iter()
                .enumerate()
                .map(|(i, f)| [f[0], i as f32, frames.len() as f32, f[1], 0.0])
                .collect())
        };
        let (window, warmup) = (40usize, 6usize);
        let reference = |frames: &[DrumFrame]| -> Vec<Activation> {
            if frames.is_empty() {
                return Vec::new();
            }
            let mut out = Vec::new();
            for (start, from, to) in windows(frames.len(), window, warmup) {
                let end = (start + window).min(frames.len());
                let part = fake(&frames[start..end]).unwrap();
                out.extend_from_slice(&part[from - start..to - start]);
            }
            out
        };
        for total in [
            0usize, 1, 39, 40, 41, 42, 67, 68, 69, 70, 95, 96, 97, 200, 1001,
        ] {
            let frames: Vec<DrumFrame> = (0..total)
                .map(|i| {
                    let mut f = [0.0f32; N_BANDS];
                    f[0] = i as f32;
                    f[1] = (i * 7 % 13) as f32;
                    f
                })
                .collect();
            let expected = reference(&frames);
            assert_eq!(expected.len(), total);
            for block in [1usize, 3, 40, 41, 100, 5000] {
                let mut stream = WindowStream::new(window, warmup);
                let mut held = 0;
                for part in frames.chunks(block) {
                    stream.push(part, &mut |f: &[DrumFrame]| fake(f)).unwrap();
                    held = held.max(stream.held());
                }
                assert!(
                    held <= 2 * window + block,
                    "{held} kare saklı (uzunluk {total}, parça {block})"
                );
                let got = stream
                    .finish(&mut |f: &[DrumFrame]| fake(f), &mut |f: &[DrumFrame]| {
                        fake(f)
                    })
                    .unwrap();
                assert_eq!(got, expected, "uzunluk {total}, parça {block}");
            }
        }
    }

    pub(crate) fn test_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/davul-modeli/deneme.onnx")
    }

    pub(crate) fn test_sha256() -> String {
        crate::analysis::lyrics_model::file_sha256(&test_path()).expect("deneme modeli")
    }

    pub(crate) fn test_model() -> DrumNet {
        DrumNet::open(&test_path(), &test_sha256()).expect("deneme modeli açılır")
    }

    #[test]
    fn pencereler_sarkiyi_bir_kez_ve_isinma_payiyla_kaplar() {
        for frames in [1, 10, 999, 1000, 1001, 1500, 1752, 1753, 2000, 7777, 12_345] {
            let (window, warmup) = (1000, 124);
            let parts = windows(frames, window, warmup);
            let mut done = 0;
            for (i, &(start, from, to)) in parts.iter().enumerate() {
                assert_eq!(from, done, "{frames}: boşluk ya da üst üste binme");
                assert!(from < to && to <= frames && start <= from);
                assert!(start + window.min(frames) <= frames, "dolgu yok");
                if i > 0 {
                    assert!(
                        from - start >= warmup,
                        "{frames}: sol ısınma {}",
                        from - start
                    );
                }
                if i + 1 < parts.len() {
                    assert!(start + window - to >= warmup, "{frames}: sağ ısınma");
                } else {
                    assert_eq!(to, frames);
                }
                done = to;
            }
            assert_eq!(done, frames);
            assert_eq!(parts.len() == 1, frames <= window);
        }
    }

    #[test]
    fn bilinmeyen_model_acilmaz() {
        assert!(matches!(
            DrumNet::open(&test_path(), MODEL_SHA256),
            Err(DrumNetError::WrongModel)
        ));
        assert!(matches!(
            DrumNet::open(&test_path().with_file_name("yok.onnx"), &test_sha256()),
            Err(DrumNetError::Io(_))
        ));
    }

    /// Deneme modeli gerçek modelin biçiminde (aynı giriş, çıkış ve GRU), ağırlıkları rastgele; pencereli çalışma
    /// tek seferdekinden pencere sınırlarında ancak az sapar, ilk ve son kareler aynıdır.
    #[test]
    fn pencereli_calisma_tek_seferdekiyle_uyusur() {
        let net = test_model();
        let frames: Vec<DrumFrame> = (0..900)
            .map(|i| std::array::from_fn(|b| (((i * 31 + b * 17) % 97) as f32 / 97.0) * 2.0))
            .collect();
        let whole = net.activations_with(&frames, frames.len(), 0).unwrap();
        let parts = net.activations_with(&frames, 300, 60).unwrap();
        assert_eq!(whole.len(), frames.len());
        assert_eq!(parts.len(), frames.len());
        let worst = whole
            .iter()
            .flatten()
            .zip(parts.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 1e-2, "en büyük fark {worst}");
        assert!(whole.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
        // İlk pencerenin baş kısmı ve son pencerenin son kareleri aynı girdiyle hesaplanır.
        assert!(whole[..10]
            .iter()
            .flatten()
            .zip(parts[..10].iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-6));
        // Boş şarkı.
        assert!(net.activations_with(&[], 300, 60).unwrap().is_empty());
        let mut go = || true;
        assert_eq!(
            net.activations(&frames, &mut go).unwrap().map(|a| a.len()),
            Some(900)
        );
        let mut stop = || false;
        assert_eq!(net.activations(&frames, &mut stop).unwrap(), None);
    }
}
