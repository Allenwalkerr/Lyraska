//! Şarkı haritası önbelleği: analiz sonuçları kütüphane veritabanında (SQLite) saklanır.
//!
//! Bir şarkı bir kez analiz edilir; sonraki açılışlarda spektrum, vuruşlar, ölçü
//! başları, bölümler, droplar ve enerji anında hazırdır. Kayıt anahtarı dosya
//! yolu + boyut + değiştirilme zamanı: dosya değişirse kayıt geçersiz sayılır ve şarkı
//! yeniden analiz edilir.
//!
//! Analiz bağımsız **parçalardan** oluşur ve her parçanın kendi sürümü vardır
//! ([`VERSIONS`]). Bir parçanın hesabı değişince yalnızca o parçanın sürümü artırılır;
//! kütüphanede yalnızca o parça yeniden hesaplanır (bkz. [`PartVersions`]).
//!
//! Saklama biçimi: bant ve kanal seviyeleri zamanda fark alınarak (ardışık kareler
//! birbirine çok benzer) sıkıştırılır (deflate); başlangıç gücü ham `f32` olarak
//! sıkıştırılır. Vuruş ızgarası ve şarkı haritası JSON olarak tutulur; böylece
//! kütüphane listesi BPM'i doğrudan okuyabilir.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use super::beats::BeatGrid;
use super::key::{KeyAnalysis, KeySource, MusicalKey, PITCH_CLASSES};
use super::levels::VALUES_PER_FRAME;
use super::net_rhythm::NetRhythm;
use super::spectrogram::{SavedAnalysis, BANDS};
use super::structure::SongMap;
use crate::audio::bass::BassPeaks;
use crate::audio::loudness::Loudness;

/// Analizin bağımsız parçalarının hesap sürümleri.
///
/// Bir parçanın hesabı değişince **yalnızca o parçanın** sürümü artırılır; kütüphanede
/// yalnızca o parça yeniden hesaplanır, geri kalanı önbellekten okunur:
///
/// - `spectrum`: kareler (bant ve kanal seviyeleri, başlangıç gücü). Artarsa şarkı baştan
///   çözülür ve her şey yeniden hesaplanır (ritim de bu karelerden çıkar).
/// - `rhythm`: vuruşlar, ölçü, bölümler, droplar, enerji. Saklanan karelerden hesaplanır:
///   şarkı **yeniden çözülmez**, şarkı başına milisaniyeler sürer.
/// - `loudness`: ses yüksekliği (EBU R128) ve gerçek tepe. Şarkı yeniden çözülür (FFT'siz).
/// - `bass`: bas tepeleri (bas düğmesinin akıllı koruması). Şarkı yeniden çözülür (FFT'siz).
/// - `key`: ton (kroma ve tahmin). Şarkı yeniden çözülür (uzun pencereli tek FFT); bant
///   kareleri ve ritim yeniden hesaplanmaz.
/// - `key_net`: "Ton paketi" kuruluyken tonun hesabı (madmom ağı, [`super::key_net`]). Paketli ton parçası
///   [`KEY_NET_BASE`]` + key_net` sürümüyle saklanır; beklenen sürüm paketin varlığına göre değişir
///   ([`AnalysisCache::expected_key_version`]): paket kurulunca ya da kaldırılınca kütüphanede **yalnızca ton
///   parçası** yeniden hesaplanır (şarkı çözülür; kareler, ritim, ses yüksekliği ve bas eskimez).
/// - `drums`: "Davul paketi" kuruluyken bas davul, trampet ve hi-hat vuruşları ([`super::drums`]). Kendi tablosunda
///   (`drum_hits`) saklanır; paket kurulunca kütüphanede **yalnızca bu parça** hesaplanır (şarkı bir kez daha çözülür),
///   öbür parçalar değişmez. Paket yoksa beklenmez.
/// - `net`: ritim modelinin vuruş ve ölçü başları (yalnızca model kurulumdaysa beklenir). Şarkı
///   yeniden çözülür ve model çalışır; ritim de onunla yeniden hesaplanır. Ritmin kendi hesabı
///   değişince model yeniden çalışmaz (sonucu saklıdır).
///
/// Tek sürüm döneminin geçmişi (`ANALYSIS_VERSION`): 2 kareler her örnekleme hızında tam
/// 1/60 sn, vuruş gecikmesi hıza göre düşülüyor; 3 ses yüksekliği; 4 bas tepeleri; 5 bas
/// tepeleri 27 dB'ye kadar. Göç 5 o kayıtları parça sürümlerine çevirdi (`storage.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartVersions {
    pub spectrum: i64,
    pub rhythm: i64,
    pub loudness: i64,
    pub bass: i64,
    pub key: i64,
    pub key_net: i64,
    pub net: i64,
    pub drums: i64,
}

/// Parçaların şu anki sürümleri.
pub const VERSIONS: PartVersions = PartVersions {
    // 2: FFT penceresi örnekleme hızına göre (88,2 kHz üstü), alt bantlarda kutu ara değeri.
    spectrum: 2,
    // 2: şarkı haritasında drop güveni. 3: aksak ölçü (9/8, 7/8, 5/8) ve ölçü güveni.
    // 4: değişken tempo (parça parça tempo, ortanca BPM).
    // 5: drop bulma: davulun dönüşü, sakin girişten sonra grup, sıkıştırılmış kayıt, an basın
    // döndüğü kareye oturur.
    // 6: ritmi zayıf ya da basit oranlı (2/3, 3/2) parça sabit tempoyu "değişken" yapmaz.
    // 7: tempo oktavı (drum and bass 87 → 174, yarım tempolu trap 70 → 140, balad 132 → 66).
    // 8: eşit nabız (her vuruşta kick, iki katının araları dolu): hardstyle 80 → 160.
    // 9: üç vuruşta iki (80–100 bulunmuş, gerçek vuruşlar üçte birlerde): KUTE 87 → 130.
    // 10: şarkı haritasına ızgara uydurması (yuvarlanmamış tempo, artık, "DJ'e hazır" bayrağı;
    // `grid_fit`). Yalnızca ritim: kareler ve modelin vuruşları saklıdır, şarkı çözülmez.
    // Ritim modelinin gelişi sürümü artırmadı: model yokken hesap aynı; model varken `net` parçası
    // eskiyse ritim de eski sayılır. Artırılsaydı güncellemeden sonra bütün kütüphanenin BPM'i model
    // her şarkıda çalışana kadar (saatler) boş kalırdı (bağımsız inceleme).
    // 11: modelin ölçü başlarından parça parça düzenli ölçü (`net_rhythm::NetRhythm::meter`,
    // `SongMap::bar_starts`); karelerden ve saklı model vuruşlarından, şarkı çözülmez.
    rhythm: 11,
    // Çok kanallı seste kanal ağırlıkları kanalın yerine göre (BS.1770-5; 4.0, 5.0, 6.1, 7.1):
    // tek ve iki kanallıda sonuç aynı, sürüm artırılmadı; çok kanallılar göçle (storage V11)
    // yeniden ölçülür.
    loudness: 1,
    bass: 1,
    // 2: paketsiz yolun şarkı tonu `key.rs` kroma + Krumhansl–Kessler yerine Essentia bgate ([`super::key_bgate`];
    // GS 46,5 → 68,0, GTZAN 50,8 → 69,3). Yalnızca ton parçası: şarkı yeniden çözülür, kareler/ritim/ses
    // yüksekliği/bas eskimez. Paket kuruluyken beklenen sürüm paketli olduğundan (aşağıda) bu artış paketli
    // kütüphanede yeniden hesap yaptırmaz.
    key: 2,
    // Ton paketinin ağı (madmom 0.16.1 ton CNN'i, `key_net::MODEL_SHA256`) ve girişi (`key_features`). Model,
    // giriş ya da güven ölçeği değişince artırılır; yalnızca paket kuruluyken beklenir.
    // 2: ton kapısı (`key::key_route`): tür etiketi EDM dışıysa ton ağ, bgate ve libKeyFinder'ın uzlaşısı
    // (`SONUC-TON-2.md`, `SONUC-EDM-KAPI.md`; FMAK +0,94). Yalnızca paketli ton parçası: paketli kütüphanede şarkı
    // yeniden çözülür (kareler/ritim/ses yüksekliği/bas eskimez); paketsiz kütüphanede hiçbir şey yeniden hesaplanmaz.
    // 3: Türkçe tür etiketleri ("Elektronik", "Tekno") EDM sayılır (`key::is_edm_genre`): bu şarkılarda uzlaşı yerine
    // ağın tonu. Aynı biçimde yalnızca paketli ton parçası.
    // Eski paketli ton yenilenene kadar gösterilir (`LEGACY_SHOWN_KEY_VERSIONS`).
    key_net: 3,
    // Ritim modelinin (Beat This small0, `rhythm_net::MODEL_SHA256`) vuruş ve ölçü başları. Model ya
    // da çalıştırılışı değişince artırılır. Yalnızca model kurulumdaysa hesaplanır; ritim parçası
    // bunu kullanır (model eskiyse ritim de yeniden hesaplanır). 2: 20 dk sınırı 4 saate çıktı; 1'in
    // dolu sonucu geçerli kalır, yalnızca boşu (çok uzun şarkı) yenilenir ([`net_current`]).
    net: 2,
    // "Davul paketi"nin vuruşları (ADTOF `Frame_RNN`, `drum_net::MODEL_SHA256`; giriş `drum_features`, tepe seçici
    // `drum_peaks`). Ayrı tabloda (`drum_hits`, [`super::drums`]); yalnızca paket kuruluyken hesaplanır. Model,
    // giriş, pencereleme ya da tepe seçici değişince artırılır; öbür parçalar etkilenmez. 2: 20 dk sınırı 4 saate
    // çıktı; 1'in tamamlanmış sonucu geçerli, atlanmışı yeniden denenir (`drums::current_sql`).
    drums: 2,
};

/// Paketli ton parçasının sürümlerinin başladığı yer: paketsiz yolun sürümleriyle (`key`, küçük sayılar)
/// karışmasın diye. Saklanan sürüm `KEY_NET_BASE + key_net`.
pub const KEY_NET_BASE: i64 = 1_000;

/// Ton parçasının, onu bulan yola göre sürümü (bkz. [`PartVersions`]). Paket kuruluyken ağın cevap veremediği
/// şarkı ([`KeySource::NetSkipped`]) da paketli sürümle saklanır: her taramada yeniden denenmez.
pub fn key_version(source: KeySource) -> i64 {
    match source {
        // Paketsiz yol: bgate ya da (bgate cevap veremezse / eski kayıt) kroma. İkisi de paketsiz sürüm slotunda.
        KeySource::Chroma | KeySource::Bgate => VERSIONS.key,
        KeySource::Net | KeySource::NetSkipped | KeySource::Consensus => {
            KEY_NET_BASE + VERSIONS.key_net
        }
    }
}

/// Ton parçasının şu an beklenen sürümü: "Ton paketi" kurulu ve açılabiliyorsa paketli, değilse paketsiz
/// ([`super::key_net::shared`]). Kütüphane listesi ve özellik kartı "analizi tamamen güncel mi" sorusunda bunu
/// kullanır.
pub fn current_key_version() -> i64 {
    key_version(if super::key_net::shared().is_some() {
        KeySource::Net
    } else {
        KeySource::Chroma
    })
}

/// Hâlâ gösterilen eski ton sürümleri: 1 = `key.rs` kroma yolu (bgate'ten önce, paketsiz); `KEY_NET_BASE + 1` = ton
/// kapısından önceki paketli yol (yalnızca ağ); `KEY_NET_BASE + 2` = Türkçe EDM etiketlerinden önceki ton kapısı. Kütüphane yeni yolla ton bulurken (binlerce şarkıda saatler sürebilir)
/// eski ton görünmeye devam eder, yenisi gelince yerini alır; Camelot kodları boşalmaz. Bu kayıtlar yine de eski
/// sayılır ([`AnalysisCache::expected_key_version`]) ve yenilenir. Eski tonun güveni kendi ölçeğinde saklıdır (key.rs'in
/// 0,35'i; ağınki [`super::key_net::confidence`]): kütüphane ve seçici onu güncellemeden önceki sürümün davrandığı gibi
/// kullanır (o sürüm de bu tonu bu güvenle gösteriyor ve seçicide kullanıyordu).
pub const LEGACY_SHOWN_KEY_VERSIONS: [i64; 3] = [1, KEY_NET_BASE + 1, KEY_NET_BASE + 2];

/// Gösterilebilir tonun SQL koşulu (`<sütun> IN (paketsiz, paketli, eski paketsiz)`): iki yolun da güncel sürümle
/// bulduğu ton ve yenilenmeyi bekleyen eski ton (paketsiz ya da kapıdan önceki paketli; [`LEGACY_SHOWN_KEY_VERSIONS`])
/// gösterilir. Paket kurulunca
/// kütüphanenin tonları yeniden hesaplanırken (saatler sürebilir) eski ton görünmeye devam eder, yenisi gelince yerini
/// alır; güncel iki yolun güveni aynı ölçekte ([`super::key_net::confidence`], [`super::key_bgate::confidence`]).
pub fn shown_key_condition(column: &str) -> String {
    let legacy: String = LEGACY_SHOWN_KEY_VERSIONS
        .iter()
        .map(|v| format!(", {v}"))
        .collect();
    format!(
        "{column} IN ({}, {}{legacy})",
        VERSIONS.key,
        KEY_NET_BASE + VERSIONS.key_net
    )
}

/// Eski tek sürüm sütununa (`version`) yazılan değer. Parça sürümlerinden önceki program
/// sürümleri bu kaydı geçersiz sayar (5 bekler) ve kendi kaydını yazar; onların yazdığı
/// kayıtta parça sürümleri 0 kalır, bu sürüm de onları yeniden hesaplar.
const LEGACY_VERSION: i64 = 6;

/// Ritim modelinin 20 dk sınırının olduğu sürüm: dolu sonucu bugünküyle bit bit aynı (akan log-mel).
const NET_VERSION_20_MIN: i64 = 1;
/// Ritim modelinin boş sonucunun JSON'u ([`NetRhythm::default`]): model çalışmadı (çok uzun şarkı).
const EMPTY_NET_PREFIX: &str = "{\"beats\":[]";

/// 20 dk sınırının kalktığı sürüm. Eski sürümün dolu sonucu yalnızca bugünkü sürüm bu iken geçerli: model ya da
/// çalıştırılışı değişip sürüm artınca eski sonuç da yenilenir.
const NET_VERSION_STREAMING: i64 = 2;

/// Saklı model sonucu güncel mi (`current`: bugünkü sürüm): bugünkü sürüm ya da, bugünkü sürüm
/// [`NET_VERSION_STREAMING`] iken, 20 dk sınırlı sürümün dolu sonucu.
fn net_current(version: i64, net_json: Option<&str>, current: i64) -> bool {
    version == current
        || (current == NET_VERSION_STREAMING
            && version == NET_VERSION_20_MIN
            && net_json.is_some_and(|json| !json.starts_with(EMPTY_NET_PREFIX)))
}

/// [`net_current`]'in SQL'i (`analyses a`; `v` bugünkü sürümün parametresi, `current` değeri).
fn net_current_sql(v: &str, current: i64) -> String {
    if current != NET_VERSION_STREAMING {
        return format!("(a.net_version = {v})");
    }
    format!(
        "(a.net_version = {v} OR (a.net_version = {NET_VERSION_20_MIN} AND a.net_beats IS NOT NULL
             AND substr(a.net_beats, 1, {len}) != '{EMPTY_NET_PREFIX}'))",
        len = EMPTY_NET_PREFIX.len()
    )
}

/// Önbellekteki kaydın yeniden hesaplanması gereken (sürümü eskimiş) parçaları.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StaleParts {
    pub rhythm: bool,
    pub loudness: bool,
    pub bass: bool,
    pub key: bool,
    /// Ritim modelinin sonucu eski ya da yok (yalnızca model kurulumdaysa; o zaman ritim de eski).
    pub net: bool,
}

impl StaleParts {
    pub fn any(self) -> bool {
        self.rhythm || self.loudness || self.bass || self.key || self.net
    }

    /// Şarkının yeniden çözülmesi gerekir mi (ses yüksekliği, bas tepeleri, ton ya da ritim
    /// modeli eski)?
    pub fn needs_decoding(self) -> bool {
        self.loudness || self.bass || self.key || self.net
    }
}

/// Ton tahmininin saklanan hâli (`musical_key` sütunu, JSON).
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedKey {
    key: Option<MusicalKey>,
    tuning: f32,
    /// Tonu bulan yol (eski kayıtlarda yok: kroma).
    #[serde(default)]
    source: KeySource,
}

/// Önbellekten okunan kayıt. Eskimiş parçalar `saved` içinde boştur (`None`) ve `stale`
/// içinde işaretlidir; kareler (spektrum) her zaman günceldir.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedAnalysis {
    pub saved: SavedAnalysis,
    pub stale: StaleParts,
    /// Kaydın çözülen sesi hangi zaman çizgisinde ([`crate::audio::decode::TIMELINE`]); alanı olmayan eski
    /// kayıt ve göçten gelen 0. Kareler eski, kaymış sesten hesaplanmış olabilir: çağıran (`track_analysis`)
    /// dosya gerçekten etkileniyorsa (MP3'ün LAME kırpması) yeniden analiz eder.
    pub timeline: u32,
}

/// Sıkıştırma düzeyi (0–10): 6 hız ve boyut arasında iyi bir denge.
const COMPRESSION_LEVEL: u8 = 6;

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("Analiz önbelleği hatası: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Analiz önbelleği açılamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("Analiz önbelleği kilitlenemedi")]
    Lock,
    #[error("{0}")]
    Schema(#[from] crate::storage::SchemaError),
}

/// Bir dosyanın değişip değişmediğini anlamak için boyutu ve değişme zamanı
/// (kütüphane taramasıyla aynı kural: Unix zamanı, saniye).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileStamp {
    pub size: u64,
    pub modified: i64,
}

impl FileStamp {
    pub fn of_metadata(meta: &std::fs::Metadata) -> Self {
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        Self {
            size: meta.len(),
            modified,
        }
    }

    /// Dosyanın şu anki damgası; dosya okunamıyorsa `None`.
    pub fn of(path: &Path) -> Option<Self> {
        std::fs::metadata(path).ok().map(|m| Self::of_metadata(&m))
    }
}

/// Analiz önbelleği. Kendi veritabanı bağlantısıyla çalışır (kütüphaneyle aynı dosya);
/// oynatıcının ve arka plan analizinin iş parçacıklarından kullanılır.
pub struct AnalysisCache {
    conn: Mutex<Connection>,
    /// Ritim modelinin sonucu bekleniyor mu (model kurulumda ve açılabiliyor; ilk soruda bir kez
    /// [`super::rhythm_net::shared`]'dan). Beklenmiyorsa o parça hiç eski sayılmaz: model yokken
    /// kütüphane boşuna yeniden analiz edilmez.
    net_expected: std::sync::OnceLock<bool>,
    /// Ton paketinin ağı bekleniyor mu (testler sabitler); `None`: o an kurulu paket ([`super::key_net::shared`]).
    /// Paket program çalışırken kurulup kaldırılabildiği için her soruda bakılır.
    key_net_expected: Option<bool>,
}

impl AnalysisCache {
    /// Veritabanını açar (yoksa oluşturur).
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    /// Bellekte geçici önbellek (testler için).
    pub fn open_in_memory() -> Result<Self, CacheError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, CacheError> {
        // Kütüphane taraması aynı dosyaya yazarken kısa süre beklenir.
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        // Tablo kütüphaneyle ortak şemada (`crate::storage`).
        crate::storage::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            net_expected: std::sync::OnceLock::new(),
            key_net_expected: None,
        })
    }

    /// Ritim modelinin sonucunun beklenip beklenmediğini sabitler (testler; program kurulumdaki
    /// modele bakar).
    pub fn with_net_expected(self, expected: bool) -> Self {
        let _ = self.net_expected.set(expected);
        self
    }

    /// Ton paketinin ağının beklenip beklenmediğini sabitler (testler; program kurulu pakete bakar).
    pub fn with_key_net_expected(mut self, expected: bool) -> Self {
        self.key_net_expected = Some(expected);
        self
    }

    /// Ton parçasının beklenen sürümü: paket kurulu ve açılabiliyorsa paketli sürüm, değilse paketsiz
    /// ([`current_key_version`]; testler [`Self::with_key_net_expected`] ile sabitler).
    pub fn expected_key_version(&self) -> i64 {
        match self.key_net_expected {
            Some(true) => key_version(KeySource::Net),
            Some(false) => key_version(KeySource::Chroma),
            None => current_key_version(),
        }
    }

    fn net_expected(&self) -> bool {
        *self
            .net_expected
            .get_or_init(|| super::rhythm_net::shared().is_some())
    }

    pub(super) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, CacheError> {
        self.conn.lock().map_err(|_| CacheError::Lock)
    }

    /// Testlerde veritabanına doğrudan erişim (ör. bir parçayı eskitmek).
    #[cfg(test)]
    pub fn lock_for_test(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }

    /// Şarkının albümünün ses yüksekliği (albüm modu; [`crate::audio::loudness::album_loudness`]).
    /// Albüm, albüm sayfalarındaki gibi albüm adı ve albüm sanatçısı (yoksa sanatçı). Albümün
    /// bütün şarkıları güncel sürümle ölçülmüş olmalı (sessiz şarkı sayılmaz); biri eksikse, şarkı
    /// kütüphanede değilse ya da albüm adı yoksa `None`: şarkı kendi kazancıyla çalar.
    pub fn album_loudness(&self, path: &Path) -> Result<Option<Loudness>, CacheError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT t2.duration_secs, a.loudness_lufs, a.true_peak_dbtp, a.loudness_version
             FROM tracks t1
             JOIN tracks t2 ON t2.album = t1.album
              AND COALESCE(t2.album_artist, t2.artist) IS COALESCE(t1.album_artist, t1.artist)
             LEFT JOIN analyses a ON a.path = t2.path
              AND a.file_size = t2.file_size AND a.modified = t2.modified
             WHERE t1.path = ?1 AND t1.album IS NOT NULL AND t1.album <> ''",
        )?;
        let rows = stmt.query_map(params![path.to_string_lossy()], |r| {
            Ok((
                r.get::<_, Option<f64>>(0)?,
                r.get::<_, Option<f64>>(1)?,
                r.get::<_, Option<f64>>(2)?,
                r.get::<_, Option<i64>>(3)?,
            ))
        })?;
        let mut tracks = Vec::new();
        for row in rows {
            let (secs, lufs, peak, version) = row?;
            if version != Some(VERSIONS.loudness) {
                return Ok(None); // albümün bir şarkısı henüz ölçülmedi
            }
            if let (Some(secs), Some(lufs), Some(peak)) = (secs, lufs, peak) {
                tracks.push((
                    secs,
                    Loudness {
                        integrated_lufs: lufs,
                        true_peak_dbtp: peak,
                    },
                ));
            }
        }
        Ok(crate::audio::loudness::album_loudness(&tracks))
    }

    /// Şarkının kaydı (dosya değişmemişse). Kareleri eski bir sürümle hesaplanmışsa, kayıt
    /// yoksa ya da bozuksa `None` (şarkı baştan analiz edilir). Diğer parçalardan eskimiş
    /// olanlar boş döner ve [`CachedAnalysis::stale`] içinde işaretlidir.
    pub fn load(
        &self,
        path: &Path,
        stamp: FileStamp,
    ) -> Result<Option<CachedAnalysis>, CacheError> {
        let net_expected = self.net_expected();
        let key_expected = self.expected_key_version();
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT frames, levels, meters, onset, beats, song_map, loudness_lufs, true_peak_dbtp,
                        bass_peaks, sample_rate, rhythm_version, loudness_version, bass_version,
                        chroma, musical_key, key_version, net_beats, net_version, timeline
                 FROM analyses
                 WHERE path = ?1 AND file_size = ?2 AND modified = ?3 AND spectrum_version = ?4",
                params![
                    path.to_string_lossy(),
                    stamp.size as i64,
                    stamp.modified,
                    VERSIONS.spectrum
                ],
                |r| {
                    Ok(Row {
                        frames: r.get(0)?,
                        levels: r.get(1)?,
                        meters: r.get(2)?,
                        onset: r.get(3)?,
                        beats: r.get(4)?,
                        song_map: r.get(5)?,
                        lufs: r.get(6)?,
                        peak: r.get(7)?,
                        bass_peaks: r.get(8)?,
                        sample_rate: r.get(9)?,
                        chroma: r.get(13)?,
                        musical_key: r.get(14)?,
                        net: r.get(16)?,
                        timeline: r.get::<_, i64>(18)? as u32,
                        stale: {
                            let net = net_expected
                                && !net_current(
                                    r.get::<_, i64>(17)?,
                                    r.get::<_, Option<String>>(16)?.as_deref(),
                                    VERSIONS.net,
                                );
                            StaleParts {
                                rhythm: net || r.get::<_, i64>(10)? != VERSIONS.rhythm,
                                loudness: r.get::<_, i64>(11)? != VERSIONS.loudness,
                                bass: r.get::<_, i64>(12)? != VERSIONS.bass,
                                key: r.get::<_, i64>(15)? != key_expected,
                                net,
                            }
                        },
                    })
                },
            )
            .optional()?;
        drop(conn);
        Ok(row.and_then(Row::into_cached))
    }

    /// Dosyanın etkilenmediği anlaşılınca (MP3'ün LAME kırpması yok) kaydın zaman çizgisini güncelleştirir:
    /// kareler bugünkü sese göredir, bir daha denetlenmesin. Kayıt yoksa bir şey yapmaz.
    pub fn touch_timeline(&self, path: &Path, stamp: FileStamp) -> Result<(), CacheError> {
        self.lock()?.execute(
            "UPDATE analyses SET timeline = ?4
             WHERE path = ?1 AND file_size = ?2 AND modified = ?3 AND timeline < ?4",
            params![
                path.to_string_lossy(),
                stamp.size as i64,
                stamp.modified,
                i64::from(crate::audio::decode::TIMELINE),
            ],
        )?;
        Ok(())
    }

    /// Analiz sonucunu saklar (aynı yolun eski kaydının yerini alır).
    pub fn store(
        &self,
        path: &Path,
        stamp: FileStamp,
        saved: &SavedAnalysis,
    ) -> Result<(), CacheError> {
        let onset: Vec<u8> = saved.onset.iter().flat_map(|v| v.to_le_bytes()).collect();
        let beats = saved
            .beats
            .as_ref()
            .and_then(|b| serde_json::to_string(b).ok());
        let song_map = saved
            .song_map
            .as_ref()
            .and_then(|m| serde_json::to_string(m).ok());
        let bass_peaks = saved
            .bass_peaks
            .as_ref()
            .and_then(|b| serde_json::to_string(b).ok());
        // Ton parçası yoksa (eski kayıt yeniden hesaplanamadı) sürümü 0 yazılır: sonra hesaplanır.
        let key = saved.key.as_ref();
        let chroma = key.map(|k| deflate(&k.chroma.concat()));
        let musical_key = key.and_then(|k| {
            serde_json::to_string(&SavedKey {
                key: k.key,
                tuning: k.tuning,
                source: k.source,
            })
            .ok()
        });
        let camelot = key
            .and_then(|k| k.key)
            .filter(MusicalKey::is_confident)
            .map(|k| k.camelot_code());
        let key_version = key.map_or(0, |k| key_version(k.source));
        // Ritim modelinin sonucu yoksa (model yok ya da eski kayıt yenilenemedi) sürümü 0.
        let net_beats = saved
            .net
            .as_ref()
            .and_then(|n| serde_json::to_string(n).ok());
        let net_version = if net_beats.is_some() { VERSIONS.net } else { 0 };
        let row = params![
            path.to_string_lossy(),
            stamp.size as i64,
            stamp.modified,
            LEGACY_VERSION,
            saved.frames() as i64,
            saved.beats.as_ref().map(|b| b.bpm),
            deflate(&delta(&saved.levels, BANDS)),
            deflate(&delta(&saved.meters, VALUES_PER_FRAME)),
            deflate(&onset),
            beats,
            song_map,
            saved.loudness.map(|l| l.integrated_lufs),
            saved.loudness.map(|l| l.true_peak_dbtp),
            bass_peaks,
            saved.sample_rate,
            VERSIONS.spectrum,
            VERSIONS.rhythm,
            VERSIONS.loudness,
            VERSIONS.bass,
            chroma,
            musical_key,
            camelot,
            key_version,
            net_beats,
            net_version,
            i64::from(crate::audio::decode::TIMELINE),
        ];
        self.lock()?.execute(
            "INSERT OR REPLACE INTO analyses
                 (path, file_size, modified, version, frames, bpm, levels, meters, onset, beats,
                  song_map, loudness_lufs, true_peak_dbtp, bass_peaks, sample_rate,
                  spectrum_version, rhythm_version, loudness_version, bass_version,
                  chroma, musical_key, camelot, key_version, net_beats, net_version, timeline)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                     ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
            row,
        )?;
        Ok(())
    }

    /// Analizi olmayan ya da bir parçası eskimiş kütüphane şarkıları ve kütüphanedeki (son
    /// taramadaki) damgaları (en fazla `limit`). Kütüphane tablosu yoksa boş döner.
    ///
    /// Yalnızca ritmi eskimiş olanlar (şarkı çözülmeden, milisaniyelerde yenilenir) önce
    /// gelir: ritim hesabı değişince bütün kütüphanenin haritası çabucak güncellenir.
    pub fn pending_library_tracks(
        &self,
        limit: usize,
    ) -> Result<Vec<(PathBuf, FileStamp)>, CacheError> {
        let net_expected = self.net_expected();
        let key_expected = self.expected_key_version();
        let conn = self.lock()?;
        let has_tracks: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tracks'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        if !has_tracks {
            return Ok(Vec::new());
        }
        let net_stale = format!("(?7 AND NOT {})", net_current_sql("?8", VERSIONS.net));
        let mut stmt = conn.prepare(&format!(
            "SELECT t.path, t.file_size, t.modified FROM tracks t
             LEFT JOIN analyses a ON a.path = t.path AND a.file_size = t.file_size
                 AND a.modified = t.modified
             WHERE a.path IS NULL OR a.spectrum_version != ?1 OR a.rhythm_version != ?2
                 OR a.loudness_version != ?3 OR a.bass_version != ?4 OR a.key_version != ?5
                 OR {net_stale}
             ORDER BY (a.path IS NULL OR a.spectrum_version != ?1 OR a.loudness_version != ?3
                       OR a.bass_version != ?4 OR a.key_version != ?5
                       OR {net_stale}),
                      t.sort_key
             LIMIT ?6",
        ))?;
        let v = VERSIONS;
        let values = params![
            v.spectrum,
            v.rhythm,
            v.loudness,
            v.bass,
            key_expected,
            limit as i64,
            net_expected,
            v.net
        ];
        let rows = stmt.query_map(values, |r| {
            Ok((
                PathBuf::from(r.get::<_, String>(0)?),
                FileStamp {
                    size: r.get::<_, i64>(1)? as u64,
                    modified: r.get(2)?,
                },
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

/// Veritabanındaki bir analiz kaydı (çözülmemiş hâli).
struct Row {
    frames: i64,
    levels: Vec<u8>,
    meters: Vec<u8>,
    onset: Vec<u8>,
    beats: Option<String>,
    song_map: Option<String>,
    lufs: Option<f64>,
    peak: Option<f64>,
    bass_peaks: Option<String>,
    sample_rate: Option<u32>,
    chroma: Option<Vec<u8>>,
    musical_key: Option<String>,
    net: Option<String>,
    timeline: u32,
    stale: StaleParts,
}

impl Row {
    /// Kaydı çözer; bozuksa `None`. Eskimiş parçalar boş bırakılır.
    fn into_cached(self) -> Option<CachedAnalysis> {
        let stale = self.stale;
        let saved = SavedAnalysis {
            levels: undelta(&inflate(&self.levels)?, BANDS),
            meters: undelta(&inflate(&self.meters)?, VALUES_PER_FRAME),
            onset: inflate(&self.onset)?
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect(),
            beats: self
                .beats
                .filter(|_| !stale.rhythm)
                .and_then(|j| serde_json::from_str::<BeatGrid>(&j).ok()),
            song_map: self
                .song_map
                .filter(|_| !stale.rhythm)
                .and_then(|j| serde_json::from_str::<SongMap>(&j).ok()),
            loudness: self.lufs.zip(self.peak).filter(|_| !stale.loudness).map(
                |(integrated_lufs, true_peak_dbtp)| Loudness {
                    integrated_lufs,
                    true_peak_dbtp,
                },
            ),
            bass_peaks: self
                .bass_peaks
                .filter(|_| !stale.bass)
                .and_then(|j| serde_json::from_str::<BassPeaks>(&j).ok()),
            key: if stale.key {
                None
            } else {
                Some(decode_key(
                    self.chroma.as_deref(),
                    self.musical_key.as_deref(),
                )?)
            },
            sample_rate: self.sample_rate,
            net: self
                .net
                .filter(|_| !stale.net)
                .and_then(|j| serde_json::from_str::<NetRhythm>(&j).ok()),
        };
        (saved.is_consistent() && saved.frames() as i64 == self.frames).then_some(CachedAnalysis {
            saved,
            stale,
            timeline: self.timeline,
        })
    }
}

/// Saklanan ton parçasını çözer; bozuksa `None` (kayıt baştan analiz edilir).
fn decode_key(chroma: Option<&[u8]>, musical_key: Option<&str>) -> Option<KeyAnalysis> {
    let flat = inflate(chroma?)?;
    if flat.len() % PITCH_CLASSES != 0 {
        return None;
    }
    let saved: SavedKey = serde_json::from_str(musical_key?).ok()?;
    Some(KeyAnalysis {
        chroma: flat
            .chunks_exact(PITCH_CLASSES)
            .map(|c| std::array::from_fn(|i| c[i]))
            .collect(),
        key: saved.key,
        tuning: saved.tuning,
        source: saved.source,
    })
}

/// Kareleri bir öncekinden farka çevirir (taşmalı çıkarma): ardışık kareler benzer
/// olduğu için farklar çoğunlukla sıfıra yakındır ve çok daha iyi sıkışır.
fn delta(data: &[u8], stride: usize) -> Vec<u8> {
    let mut out = data.to_vec();
    for i in (stride..out.len()).rev() {
        out[i] = data[i].wrapping_sub(data[i - stride]);
    }
    out
}

fn undelta(data: &[u8], stride: usize) -> Vec<u8> {
    let mut out = data.to_vec();
    for i in stride..out.len() {
        out[i] = out[i].wrapping_add(out[i - stride]);
    }
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(data, COMPRESSION_LEVEL)
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec(data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::structure::Section;

    fn sample(frames: usize) -> SavedAnalysis {
        SavedAnalysis {
            levels: (0..frames * BANDS)
                .map(|i| ((i / BANDS) % 200 + i % BANDS) as u8)
                .collect(),
            meters: (0..frames * VALUES_PER_FRAME)
                .map(|i| (i * 7 % 251) as u8)
                .collect(),
            onset: (0..frames).map(|i| (i as f32 * 0.37).sin().abs()).collect(),
            beats: Some(BeatGrid {
                bpm: 128.0,
                beats: vec![0.25, 0.72, 1.19],
                variable_tempo: false,
            }),
            song_map: Some(SongMap {
                meter: 4,
                downbeat_phase: 1,
                grouping: Vec::new(),
                meter_confidence: 1.0,
                downbeats: vec![0.72],
                bar_starts: Vec::new(),
                sections: vec![Section {
                    start: 0.0,
                    end: 3.0,
                    energy: 0.5,
                    label: 0,
                }],
                drops: vec![],
                drop_confidence: vec![],
                energy: vec![0.1, 0.9, 0.4],
                grid_fit: Default::default(),
            }),
            loudness: Some(Loudness {
                integrated_lufs: -9.25,
                true_peak_dbtp: 0.4,
            }),
            bass_peaks: Some(BassPeaks {
                shelf_rise_db: [0.2, 0.5, 1.25, 2.5, 4.0, 6.5, 8.75, 11.0, 13.5],
                octave_band_db: -7.5,
            }),
            key: Some(KeyAnalysis {
                chroma: (0..frames / 60 + 1)
                    .map(|s| std::array::from_fn(|i| ((s * 31 + i * 17) % 256) as u8))
                    .collect(),
                key: Some(MusicalKey {
                    tonic: 9,
                    minor: true,
                    confidence: 0.75,
                    camelot: 8,
                }),
                tuning: -0.125,
                source: KeySource::Chroma,
            }),
            sample_rate: Some(44_100),
            net: None,
        }
    }

    /// Kaydın güncel hâli (bütün parçaları geçerliyse).
    fn fresh(cache: &AnalysisCache, path: &Path, stamp: FileStamp) -> Option<SavedAnalysis> {
        cache
            .load(path, stamp)
            .unwrap()
            .filter(|c| !c.stale.any())
            .map(|c| c.saved)
    }

    /// Bir parçanın sürümünü elle eskitir (o parçanın hesabı değişmiş gibi).
    fn age(cache: &AnalysisCache, column: &str) {
        cache
            .lock()
            .unwrap()
            .execute(&format!("UPDATE analyses SET {column} = {column} - 1"), [])
            .unwrap();
    }

    const STAMP: FileStamp = FileStamp {
        size: 1234,
        modified: 1_700_000_000,
    };

    #[test]
    fn saklanan_analiz_aynen_geri_okunur() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("C:/Müzik/şarkı.flac");
        let saved = sample(600);
        cache.store(path, STAMP, &saved).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(saved));
    }

    #[test]
    fn dosya_ya_da_surum_degisince_kayit_gecersiz() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/a.mp3");
        cache.store(path, STAMP, &sample(10)).unwrap();
        let bigger = FileStamp {
            size: 1235,
            ..STAMP
        };
        let newer = FileStamp {
            modified: STAMP.modified + 1,
            ..STAMP
        };
        assert_eq!(cache.load(path, bigger).unwrap(), None);
        assert_eq!(cache.load(path, newer).unwrap(), None);
        assert_eq!(cache.load(Path::new("/muzik/b.mp3"), STAMP).unwrap(), None);
        // Kareleri eski sürümle hesaplanmış kayıt da geçersiz: şarkı baştan analiz edilir.
        age(&cache, "spectrum_version");
        assert_eq!(cache.load(path, STAMP).unwrap(), None);
    }

    #[test]
    fn ritim_surumu_bir_geriden_gelince_yalniz_ritim_eskir_sarki_cozulmez() {
        // Izgara uydurması (ritim sürümü 10): önceki sürümle yazılmış kayıtta yalnızca ritim eskir;
        // kareler, ses yüksekliği, bas tepeleri ve ton olduğu gibi kalır, şarkı çözülmez.
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/a.mp3");
        let saved = sample(60);
        cache.store(path, STAMP, &saved).unwrap();
        cache
            .lock()
            .unwrap()
            .execute(
                "UPDATE analyses SET rhythm_version = ?1",
                [VERSIONS.rhythm - 1],
            )
            .unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                rhythm: true,
                ..StaleParts::default()
            }
        );
        assert!(!cached.stale.needs_decoding());
        assert_eq!(cached.saved.levels, saved.levels);
        assert_eq!(cached.saved.loudness, saved.loudness);
    }

    #[test]
    fn paketsiz_eski_ton_surumu_yalniz_tonu_eskitir_sarki_cozulerek() {
        // Paketsiz yolun şarkı tonu `key.rs`'ten bgate'e geçince `VERSIONS.key` 1 → 2 arttı. Paket yokken eski
        // `key.rs` kaydı (ton sürümü 1) yalnızca ton parçasında eskir; kareler, ritim, ses yüksekliği ve bas olduğu
        // gibi kalır. Yeniden hesap şarkıyı çözerek yapılır (yalnız ton).
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_key_net_expected(false);
        let path = Path::new("/muzik/a.mp3");
        let saved = sample(60);
        cache.store(path, STAMP, &saved).unwrap();
        // Güncel paketsiz kayıt (bgate ya da kroma, sürüm 2) taze.
        assert!(!cache.load(path, STAMP).unwrap().unwrap().stale.any());
        // Eski key.rs kaydı: ton sürümü 1 (bgate öncesi).
        cache
            .lock()
            .unwrap()
            .execute("UPDATE analyses SET key_version = 1", [])
            .unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                key: true,
                ..StaleParts::default()
            }
        );
        assert!(cached.stale.needs_decoding());
        // Eskiyen ton boş döner; kalan parçalar önbellekten gelir.
        assert!(cached.saved.key.is_none());
        assert_eq!(cached.saved.levels, saved.levels);
        assert_eq!(cached.saved.loudness, saved.loudness);
        assert_eq!(cached.saved.bass_peaks, saved.bass_peaks);
    }

    #[test]
    fn ton_kapisi_yalniz_paketli_ton_surumunu_artirir() {
        // Ton kapısı (uzlaşı) yalnızca paketli yolu değiştirdi: paketli sürüm 1001 → 1002; paketsiz ton, kareler ve
        // öbür parçalar aynı (paketsiz kütüphanede hiçbir şey yeniden hesaplanmaz).
        // Sürüm sayıları `turkce_edm_etiketi_yalniz_paketli_ton_surumunu_artirir`'de (1002 → 1003).
        // Uzlaşının tonu paketli slotta (EDM'de ağ, EDM dışında uzlaşı aynı kütüphanede: biri saklanıp öbürü
        // beklenince yeniden hesap olmaz).
        assert_eq!(
            key_version(KeySource::Consensus),
            key_version(KeySource::Net)
        );
        assert_eq!(
            key_version(KeySource::Consensus),
            KEY_NET_BASE + VERSIONS.key_net
        );
        // Kapıdan önceki paketli ton yenilenene kadar gösterilir (Camelot boşalmaz) ama eski sayılır.
        assert!(LEGACY_SHOWN_KEY_VERSIONS.contains(&(KEY_NET_BASE + 1)));
        assert_eq!(
            shown_key_condition("v"),
            format!(
                "v IN (2, {}, 1, {}, {})",
                KEY_NET_BASE + 3,
                KEY_NET_BASE + 1,
                KEY_NET_BASE + 2
            )
        );
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_key_net_expected(true);
        let path = Path::new("/muzik/uzlasi.flac");
        let mut saved = sample(60);
        if let Some(key) = saved.key.as_mut() {
            key.source = KeySource::Consensus;
        }
        cache.store(path, STAMP, &saved).unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert!(!cached.stale.any());
        assert_eq!(cached.saved.key.unwrap().source, KeySource::Consensus);
        // Eski paketli kayıt (1001): yalnızca ton eski.
        cache
            .lock_for_test()
            .execute("UPDATE analyses SET key_version = ?1", [KEY_NET_BASE + 1])
            .unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                key: true,
                ..StaleParts::default()
            }
        );
    }

    #[test]
    fn turkce_edm_etiketi_yalniz_paketli_ton_surumunu_artirir() {
        // "Elektronik", "Tekno" artık EDM (ağın tonu, uzlaşı değil): paketli sürüm 1002 → 1003; öbür parçalar aynı.
        assert_eq!(VERSIONS.key_net, 3);
        assert_eq!(VERSIONS.key, 2);
        assert_eq!(VERSIONS.spectrum, 2);
        assert_eq!(VERSIONS.rhythm, 11); // parça parça ölçü (12 Aralık 2026)
        assert_eq!(key_version(KeySource::Consensus), KEY_NET_BASE + 3);
        // Önceki iki paketli ton yenilenene kadar kütüphanede gösterilir (`shown_key_condition`) ama eski sayılır.
        assert!(LEGACY_SHOWN_KEY_VERSIONS.contains(&(KEY_NET_BASE + 1)));
        assert!(LEGACY_SHOWN_KEY_VERSIONS.contains(&(KEY_NET_BASE + 2)));
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_key_net_expected(true);
        let path = Path::new("/muzik/elektronik.flac");
        cache.store(path, STAMP, &sample(60)).unwrap();
        cache
            .lock_for_test()
            .execute("UPDATE analyses SET key_version = ?1", [KEY_NET_BASE + 2])
            .unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                key: true,
                ..StaleParts::default()
            }
        );
    }

    #[test]
    fn bgate_ve_kroma_tonu_ayni_paketsiz_surumde_saklanir() {
        // Paketsiz yolun iki kaynağı (bgate; bgate cevap veremezse kroma) aynı sürüm slotunda (`VERSIONS.key`):
        // ikisi de taze sayılır, biri saklanıp öbürü beklenince yeniden hesap olmaz.
        assert_eq!(key_version(KeySource::Bgate), VERSIONS.key);
        assert_eq!(key_version(KeySource::Chroma), VERSIONS.key);
        assert_ne!(key_version(KeySource::Bgate), key_version(KeySource::Net));
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_key_net_expected(false);
        for (name, source) in [("bgate", KeySource::Bgate), ("kroma", KeySource::Chroma)] {
            let mut saved = sample(60);
            if let Some(key) = saved.key.as_mut() {
                key.source = source;
            }
            let path = PathBuf::from(format!("/muzik/{name}.flac"));
            cache.store(&path, STAMP, &saved).unwrap();
            let cached = cache.load(&path, STAMP).unwrap().unwrap();
            assert!(!cached.stale.any());
            assert_eq!(cached.saved.key.unwrap().source, source);
        }
    }

    #[test]
    fn yalnizca_eskiyen_parca_bos_doner_digerleri_kullanilir() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/a.mp3");
        let saved = sample(60);
        cache.store(path, STAMP, &saved).unwrap();

        // Ritim hesabı değişti: kareler, ses yüksekliği ve bas tepeleri kullanılır.
        age(&cache, "rhythm_version");
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                rhythm: true,
                ..StaleParts::default()
            }
        );
        assert!(!cached.stale.needs_decoding(), "ritim için şarkı çözülmez");
        assert_eq!(cached.saved.levels, saved.levels);
        assert_eq!(cached.saved.onset, saved.onset);
        assert_eq!((cached.saved.beats, cached.saved.song_map), (None, None));
        assert_eq!(cached.saved.loudness, saved.loudness);
        assert_eq!(cached.saved.bass_peaks, saved.bass_peaks);
        assert_eq!(cached.saved.sample_rate, Some(44_100));

        // Yenilenip saklanınca yeniden tamamen güncel.
        cache.store(path, STAMP, &saved).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(saved.clone()));

        // Ses yüksekliği ya da bas tepeleri eskiyince şarkı çözülmeli; ritim kullanılır.
        age(&cache, "loudness_version");
        age(&cache, "bass_version");
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert!(cached.stale.loudness && cached.stale.bass && !cached.stale.rhythm);
        assert!(cached.stale.needs_decoding());
        assert_eq!(cached.saved.beats, saved.beats);
        assert_eq!(
            (cached.saved.loudness, cached.saved.bass_peaks),
            (None, None)
        );
    }

    #[test]
    fn yalnizca_ritmi_eskiyenler_once_yenilenir() {
        use crate::library::Library;
        let db = crate::audio::test_util::temp_path("oncelik.sqlite3");
        let mut library = Library::open(&db).unwrap();
        let folder = library.add_folder("/muzik").unwrap();
        let cache = AnalysisCache::open(&db).unwrap();
        // Sırayla: analizi olmayan, sesi eskimiş, ritmi eskimiş, güncel.
        let names = ["a-yok", "b-ses", "c-ritim", "d-guncel"];
        let tracks: Vec<_> = names
            .iter()
            .map(|name| {
                let mut info = crate::audio::test_util::track_info(&format!("/muzik/{name}.flac"));
                info.title = Some((*name).to_owned());
                (info, STAMP)
            })
            .collect();
        library.apply_changes(folder.id, &tracks, &[]).unwrap();
        for name in &names[1..] {
            cache
                .store(
                    Path::new(&format!("/muzik/{name}.flac")),
                    STAMP,
                    &sample(10),
                )
                .unwrap();
        }
        let set = |name: &str, column: &str| {
            cache
                .lock()
                .unwrap()
                .execute(
                    &format!("UPDATE analyses SET {column} = 0 WHERE path = ?1"),
                    [format!("/muzik/{name}.flac")],
                )
                .unwrap();
        };
        set("b-ses", "loudness_version");
        set("c-ritim", "rhythm_version");
        let pending: Vec<String> = cache
            .pending_library_tracks(10)
            .unwrap()
            .into_iter()
            .map(|(p, _)| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            pending,
            [
                "/muzik/c-ritim.flac",
                "/muzik/a-yok.flac",
                "/muzik/b-ses.flac"
            ]
        );
    }

    /// Ton paketi kurulunca paketsiz tonlu şarkılar bekleyen listesine girer; paketle ölçülen (ağ cevap vermese de,
    /// `NetSkipped`) bir daha girmez: sonsuz yeniden analiz yok. Paket kaldırılınca paketli olanlar yeniden girer.
    #[test]
    fn ton_paketi_bekleyen_listesini_yalniz_tonla_degistirir_dongu_yok() {
        use crate::library::Library;
        let db = crate::audio::test_util::temp_path("ton-paketi-bekleyen.sqlite3");
        let mut library = Library::open(&db).unwrap();
        let folder = library.add_folder("/muzik").unwrap();
        let names = ["kroma", "ag", "cevapsiz"];
        let tracks: Vec<_> = names
            .iter()
            .map(|name| {
                let mut info = crate::audio::test_util::track_info(&format!("/muzik/{name}.flac"));
                info.title = Some((*name).to_owned());
                (info, STAMP)
            })
            .collect();
        library.apply_changes(folder.id, &tracks, &[]).unwrap();
        let plain = AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(false);
        for (name, source) in
            names
                .iter()
                .zip([KeySource::Chroma, KeySource::Net, KeySource::NetSkipped])
        {
            let mut saved = sample(10);
            if let Some(key) = saved.key.as_mut() {
                key.source = source;
            }
            plain
                .store(Path::new(&format!("/muzik/{name}.flac")), STAMP, &saved)
                .unwrap();
        }
        let pending = |cache: &AnalysisCache| -> Vec<String> {
            let mut p: Vec<String> = cache
                .pending_library_tracks(10)
                .unwrap()
                .into_iter()
                .map(|(p, _)| p.to_string_lossy().into_owned())
                .collect();
            p.sort();
            p
        };
        let packaged = AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(true);
        assert_eq!(pending(&packaged), ["/muzik/kroma.flac"]);
        let loaded = packaged
            .load(Path::new("/muzik/cevapsiz.flac"), STAMP)
            .unwrap()
            .unwrap();
        assert!(!loaded.stale.any());
        assert_eq!(loaded.saved.key.unwrap().source, KeySource::NetSkipped);
        assert_eq!(pending(&plain), ["/muzik/ag.flac", "/muzik/cevapsiz.flac"]);
        // `source` alanı olmayan güncel paketsiz kayıt kroma sayılır (serde default).
        plain
            .lock()
            .unwrap()
            .execute(
                "UPDATE analyses SET musical_key = '{\"key\":null,\"tuning\":0.0}', key_version = ?1
                 WHERE path = '/muzik/kroma.flac'",
                [VERSIONS.key],
            )
            .unwrap();
        let old = plain
            .load(Path::new("/muzik/kroma.flac"), STAMP)
            .unwrap()
            .unwrap();
        assert_eq!(old.saved.key.unwrap().source, KeySource::Chroma);
    }

    fn with_net(frames: usize) -> SavedAnalysis {
        SavedAnalysis {
            net: Some(NetRhythm {
                beats: vec![0.5, 1.0, 1.5],
                downbeats: vec![0.5],
            }),
            ..sample(frames)
        }
    }

    /// Ritim modelinin 20 dk sınırı kalkınca (net sürüm 2) eski sürümün boş sonucu (çok uzun şarkı)
    /// yeniden hesaplanır; dolu sonucu aynen geçerli (akan log-mel bit bit aynı: kütüphane yeniden
    /// çözülmez).
    #[test]
    fn eski_surumun_bos_model_sonucu_yenilenir_dolusu_gecerli() {
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_net_expected(true);
        let set_version = |path: &Path, version: i64| {
            cache
                .lock()
                .unwrap()
                .execute(
                    "UPDATE analyses SET net_version = ?1 WHERE path = ?2",
                    params![version, path.to_string_lossy()],
                )
                .unwrap();
        };
        let full = Path::new("/muzik/dolu.flac");
        cache.store(full, STAMP, &with_net(30)).unwrap();
        set_version(full, 1);
        let loaded = cache.load(full, STAMP).unwrap().unwrap();
        assert!(!loaded.stale.any(), "eski sürümün dolu sonucu geçerli");
        assert_eq!(loaded.saved.net, with_net(30).net);

        let empty = Path::new("/muzik/uzun.flac");
        let failed = SavedAnalysis {
            net: Some(NetRhythm::default()),
            ..sample(30)
        };
        cache.store(empty, STAMP, &failed).unwrap();
        assert!(
            !cache.load(empty, STAMP).unwrap().unwrap().stale.any(),
            "güncel boş sonuç kalır"
        );
        set_version(empty, 1);
        let loaded = cache.load(empty, STAMP).unwrap().unwrap();
        assert!(
            loaded.stale.net && loaded.stale.rhythm,
            "eski boş sonuç yenilenir"
        );
        assert_eq!(VERSIONS.net, NET_VERSION_STREAMING);
        // Sürüm bir daha artınca (model değişti) eski sürümün dolu sonucu da yenilenir.
        let full_json = serde_json::to_string(&with_net(30).net).unwrap();
        assert!(net_current(1, Some(&full_json), 2));
        assert!(!net_current(1, Some(&full_json), 3));
        assert!(!net_current_sql("?8", 3).contains("net_beats"));
    }

    #[test]
    fn ritim_modelinin_sonucu_saklanir_ve_yalnizca_model_varsa_beklenir() {
        let path = Path::new("/muzik/a.mp3");
        // Model kurulumda: sonucu olan kayıt güncel, aynen geri okunur.
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_net_expected(true);
        let saved = with_net(30);
        cache.store(path, STAMP, &saved).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(saved.clone()));

        // Modelsiz analiz edilmiş kayıt: model gelince model ve ritim eski, şarkı çözülür; diğer
        // parçalar kullanılır.
        cache.store(path, STAMP, &sample(30)).unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert_eq!(
            cached.stale,
            StaleParts {
                rhythm: true,
                net: true,
                ..StaleParts::default()
            }
        );
        assert!(cached.stale.needs_decoding());
        assert_eq!((cached.saved.beats, cached.saved.net), (None, None));
        assert_eq!(cached.saved.loudness, saved.loudness);

        // Modelin sürümü artınca da eski.
        cache.store(path, STAMP, &saved).unwrap();
        cache
            .lock()
            .unwrap()
            .execute("UPDATE analyses SET net_version = 0", [])
            .unwrap();
        let cached = cache.load(path, STAMP).unwrap().unwrap();
        assert!(cached.stale.net && cached.stale.rhythm);
        assert_eq!(cached.saved.net, None);

        // Model yok: modelsiz kayıt güncel; modelli kaydın sonucu yine kullanılır.
        let cache = AnalysisCache::open_in_memory()
            .unwrap()
            .with_net_expected(false);
        cache.store(path, STAMP, &sample(30)).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(sample(30)));
        cache.store(path, STAMP, &saved).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(saved));
    }

    #[test]
    fn model_varsa_sonucu_olmayanlar_cozulecekler_arasinda_bekler() {
        use crate::library::Library;
        for expected in [true, false] {
            let db =
                crate::audio::test_util::temp_path(&format!("model-bekler-{expected}.sqlite3"));
            let mut library = Library::open(&db).unwrap();
            let folder = library.add_folder("/muzik").unwrap();
            let cache = AnalysisCache::open(&db)
                .unwrap()
                .with_net_expected(expected);
            // "d-calismadi": model bu şarkıda çalışamadı (çok uzun); boş sonuç saklandı, bir daha
            // beklenmez (arka planda döngü olmaz).
            let names = ["a-modelsiz", "b-ritim", "c-modelli", "d-calismadi"];
            let tracks: Vec<_> = names
                .iter()
                .map(|name| {
                    let mut info =
                        crate::audio::test_util::track_info(&format!("/muzik/{name}.flac"));
                    info.title = Some((*name).to_owned());
                    (info, STAMP)
                })
                .collect();
            library.apply_changes(folder.id, &tracks, &[]).unwrap();
            let file = |name: &str| format!("/muzik/{name}.flac");
            cache
                .store(Path::new(&file("a-modelsiz")), STAMP, &sample(10))
                .unwrap();
            cache
                .store(Path::new(&file("b-ritim")), STAMP, &with_net(10))
                .unwrap();
            cache
                .store(Path::new(&file("c-modelli")), STAMP, &with_net(10))
                .unwrap();
            let failed = SavedAnalysis {
                net: Some(NetRhythm::default()),
                ..sample(10)
            };
            cache
                .store(Path::new(&file("d-calismadi")), STAMP, &failed)
                .unwrap();
            cache
                .lock()
                .unwrap()
                .execute(
                    "UPDATE analyses SET rhythm_version = 0 WHERE path = ?1",
                    [file("b-ritim")],
                )
                .unwrap();
            let pending: Vec<String> = cache
                .pending_library_tracks(10)
                .unwrap()
                .into_iter()
                .map(|(p, _)| p.to_string_lossy().into_owned())
                .collect();
            // Ritmi eskiyen önce (çözülmez); modelin sonucu çözme gerektirir, sona.
            let want: Vec<String> = if expected {
                vec![file("b-ritim"), file("a-modelsiz")]
            } else {
                vec![file("b-ritim")]
            };
            assert_eq!(pending, want, "model bekleniyor: {expected}");
            // 20 dk sınırlı sürümün kayıtları: boş sonuç (çok uzun şarkı) yeniden beklenir, dolu
            // sonuç geçerli kalır.
            cache
                .lock()
                .unwrap()
                .execute(
                    "UPDATE analyses SET net_version = 1 WHERE path IN (?1, ?2)",
                    [file("c-modelli"), file("d-calismadi")],
                )
                .unwrap();
            let pending: Vec<String> = cache
                .pending_library_tracks(10)
                .unwrap()
                .into_iter()
                .map(|(p, _)| p.to_string_lossy().into_owned())
                .collect();
            let want: Vec<String> = if expected {
                vec![file("b-ritim"), file("a-modelsiz"), file("d-calismadi")]
            } else {
                vec![file("b-ritim")]
            };
            assert_eq!(pending, want, "eski sürüm, model bekleniyor: {expected}");
            std::fs::remove_file(&db).ok();
        }
    }

    #[test]
    fn bozuk_kayit_yok_sayilir() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/a.mp3");
        cache.store(path, STAMP, &sample(10)).unwrap();
        cache
            .lock()
            .unwrap()
            .execute("UPDATE analyses SET levels = x'00ff'", [])
            .unwrap();
        assert_eq!(cache.load(path, STAMP).unwrap(), None);
    }

    #[test]
    fn ritimsiz_sarki_da_saklanir() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/yagmur.ogg");
        let saved = SavedAnalysis {
            beats: None,
            song_map: None,
            loudness: None,
            bass_peaks: None,
            key: Some(KeyAnalysis {
                chroma: vec![[0; 12]],
                key: None,
                tuning: 0.0,
                source: KeySource::Chroma,
            }),
            ..sample(30)
        };
        cache.store(path, STAMP, &saved).unwrap();
        assert_eq!(fresh(&cache, path, STAMP), Some(saved));
    }

    #[test]
    fn fark_kodlamasi_geri_alinir_ve_sikistirir() {
        let saved = sample(3600); // 1 dakika
        assert_eq!(undelta(&delta(&saved.levels, BANDS), BANDS), saved.levels);
        let plain = deflate(&saved.levels).len();
        let coded = deflate(&delta(&saved.levels, BANDS)).len();
        assert!(coded < plain, "fark kodlaması {coded} ≥ düz {plain}");
    }

    #[test]
    fn onbellek_yazarken_kutuphane_taramasi_bekler_hata_vermez() {
        use crate::library::Library;
        let db = crate::audio::test_util::temp_path("kilit.sqlite3");
        let mut library = Library::open(&db).unwrap();
        let folder = library.add_folder("/muzik").unwrap();
        let cache = AnalysisCache::open(&db).unwrap();
        // Önbellek bir analiz sonucunu yazarken (yazma kilidi elinde) kütüphane taraması gelir.
        cache
            .lock()
            .unwrap()
            .execute_batch("BEGIN IMMEDIATE")
            .unwrap();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            cache.lock().unwrap().execute_batch("COMMIT").unwrap();
        });
        let result = library.apply_changes(folder.id, &[], &["/muzik/yok.mp3".to_owned()]);
        writer.join().unwrap();
        assert!(result.is_ok(), "kütüphane beklemeli: {result:?}");
    }

    #[test]
    fn kutuphane_tablosu_yoksa_bekleyen_sarki_yok() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        assert!(cache.pending_library_tracks(10).unwrap().is_empty());
    }

    /// Albüm testleri için: şarkının ses yüksekliği kaydı (`lufs`: `None` sessiz).
    fn measure_loudness(cache: &AnalysisCache, path: &str, lufs: Option<f64>, version: i64) {
        cache
            .lock_for_test()
            .execute(
                "INSERT OR REPLACE INTO analyses (path, file_size, modified, version, frames, levels,
                     meters, onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version, loudness_lufs, true_peak_dbtp)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', ?2, ?3, ?4, ?5, ?6, ?7, -1.0)",
                params![
                    path,
                    VERSIONS.spectrum,
                    VERSIONS.rhythm,
                    version,
                    VERSIONS.bass,
                    VERSIONS.key,
                    lufs
                ],
            )
            .unwrap();
    }

    #[test]
    fn albumun_yuksekligi_butun_sarkilari_olculunce_ve_ayni_albumden() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        {
            let conn = cache.lock_for_test();
            conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
                .unwrap();
            // (yol, albüm, albüm sanatçısı, sanatçı, süre)
            for (path, album, album_artist, artist, secs) in [
                ("a1", Some("Gece"), None, Some("Kuş"), 10.0),
                ("a2", Some("Gece"), None, Some("Kuş"), 30.0),
                ("b1", Some("Gece"), None, Some("Başka"), 60.0), // aynı adlı başka sanatçının albümü
                ("c1", Some("Derleme"), Some("Çeşitli"), Some("X"), 60.0),
                ("c2", Some("Derleme"), Some("Çeşitli"), Some("Y"), 60.0),
                ("d1", None, None, Some("Kuş"), 60.0),
            ] {
                conn.execute(
                    "INSERT INTO tracks (folder_id, path, file_name, album, album_artist, artist,
                         duration_secs, codec, sample_rate, channels, file_size, modified, sort_key,
                         search)
                     VALUES (1, ?1, ?1, ?2, ?3, ?4, ?5, 'flac', 48000, 2, 1, 1, '', '')",
                    params![path, album, album_artist, artist, secs],
                )
                .unwrap();
            }
        }
        let now = VERSIONS.loudness;
        measure_loudness(&cache, "a1", Some(-18.0), now);
        // a2 ölçülmedi: albüm bilinmez.
        assert_eq!(cache.album_loudness(Path::new("a1")).unwrap(), None);
        // Eski sürümle ölçülmüş de sayılmaz.
        measure_loudness(&cache, "a2", Some(-14.0), now - 1);
        assert_eq!(cache.album_loudness(Path::new("a1")).unwrap(), None);
        measure_loudness(&cache, "a2", Some(-14.0), now);
        measure_loudness(&cache, "b1", Some(-30.0), now); // aynı adlı başka albüm karışmaz
        measure_loudness(&cache, "c1", Some(-10.0), now);
        measure_loudness(&cache, "c2", None, now); // sessiz şarkı sayılmaz
        measure_loudness(&cache, "d1", Some(-10.0), now);
        let album = cache.album_loudness(Path::new("a2")).unwrap().unwrap();
        let expected = 10.0 * ((10.0 * 10f64.powf(-1.8) + 30.0 * 10f64.powf(-1.4)) / 40.0).log10();
        assert!((album.integrated_lufs - expected).abs() < 1e-9);
        assert_eq!(album.true_peak_dbtp, -1.0);
        // Albüm sanatçısı olan derleme: sanatçıları farklı şarkılar bir albüm; sessiz sayılmaz.
        let compilation = cache.album_loudness(Path::new("c1")).unwrap().unwrap();
        assert!((compilation.integrated_lufs + 10.0).abs() < 1e-9);
        // Dosyası değişmiş şarkının (boyut ya da zaman tutmuyor) eski ölçümü sayılmaz.
        cache
            .lock_for_test()
            .execute("UPDATE tracks SET modified = 2 WHERE path = 'a2'", [])
            .unwrap();
        assert_eq!(cache.album_loudness(Path::new("a1")).unwrap(), None);
        // Albümsüz ya da kütüphanede olmayan şarkı.
        assert_eq!(cache.album_loudness(Path::new("d1")).unwrap(), None);
        assert_eq!(cache.album_loudness(Path::new("yok")).unwrap(), None);
    }
}
