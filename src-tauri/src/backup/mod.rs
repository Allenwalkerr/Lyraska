//! Kullanıcı verisinin yedeklenmesi ve geri yüklenmesi (proje sahibinin isteği, 11 Kasım 2026).
//!
//! **Yedeğe giren** (yeniden üretilemeyen kullanıcı verisi):
//!
//! | Veri                                   | Nerede durur                                    |
//! | -------------------------------------- | ----------------------------------------------- |
//! | Çalma listeleri                        | `library.sqlite3` (`playlists`, `playlist_entries`) |
//! | Dinleme geçmişi ve beğeniler           | `library.sqlite3` (`plays`, `play_tracks`)      |
//! | Ayarlar                                | `settings.json` (Roaming)                       |
//! | İşaretler (beat/drop)                  | `isaretler/` (Roaming)                          |
//! | İçe aktarılmış şarkı haritaları        | `haritalar/` (Roaming)                          |
//! | Kullanıcının sözleri                   | `sozler/` (büyük veri klasörü)                  |
//! | Seçilen kapaklar, "Kendi resmin"       | `kapaklar/` (büyük veri klasörü)                |
//! | Kör geçiş testinin sonuçları           | `gecis-testi.json` (Roaming)                    |
//!
//! Eski kör testin (ABX) sonucu diske yazılmaz (yalnızca o testin ekranında durur); yedeklenecek
//! dosyası yoktur. Kör geçiş testinin bozuk diye kenara aldığı `gecis-testi.json.bozuk-*` kopyaları
//! yedeğe girmez.
//!
//! **Girmeyen** (program yeniden üretir; büyük): şarkılar ve etiketleri, analiz önbelleği (davul
//! vuruşları dahil), söz modelinin emisyonları ve zamanlanmış sözler, ritim ve söz model dosyaları, günlükler. Kulaklık paketi
//! (`kulaklik-paketi/`, AutoEq'in hazır profilleri) de girmez: sahibi aynı kaynaktan yeniden kurar, lisansı
//! belirsiz veridir (bilgisayardan çıkmasın) ve uygulanmış kulaklık düzeltmesi zaten `settings.json`'da
//! kendi başına durur (pakete bağlı değildir). Ton ve davul paketleri (`ton-paketi/`, `davul-paketi/`) de girmez:
//! ağırlıkları ticari olmayan lisanslıdır (CC BY-NC-SA 4.0) ve yalnızca kullanıcının bilgisayarında durur (CLAUDE.md
//! "Yerel model paketleri"); yedek dosyası başka bir bilgisayara taşınabilir ya da paylaşılabilir. Kullanıcı paketi
//! hazırlama betiğiyle her zaman yeniden üretir. Kaldığı
//! yerden sürdürmenin kaydı (`oturum.json`, `oturum-konum.json`) da girmez: bu bilgisayarın dosya
//! yollarından oluşan çalma durumudur; geri yükleme ona dokunmaz, yeniden açılış oradan sürer
//! (açılış sırası `lib.rs`'te, `early_start`).
//!
//! Yedek tek dosyadır ([`container`]); yazmak ve okumak yereldir, ağ yoktur. Geri yükleme çalışan
//! programın altındaki dosyaları değiştirmez: yedek doğrulanıp beklemeye alınır, program yeniden
//! açılır ve veri dosyaları **açılışın en başında**, hiçbir şey açılmadan değiştirilir
//! ([`apply_pending`]). Değiştirmeden önce mevcut verinin otomatik yedeği alınır.
//!
//! Geri yükleme **değiştirir**, birleştirmez: yedek, alındığı andaki durumdur. Klasörler yedekteki
//! hâline döner (yedekte olmayan dosya kalkar; eskisi otomatik yedekte durur). Tek dosyalar
//! (`settings.json`, `gecis-testi.json`) ise yalnızca yedekte **varsa** değişir; yedekte yoksa
//! mevcut dosyaya dokunulmaz. Gerekçe: yokluk "boş" demek değildir. Ayar dosyası okunamayınca ya da
//! çok büyükse yedeğe girmez; geçiş testi sonucu bu sürümden önceki yedeklerde hiç yoktur ve
//! günlerce süren dinlemenin birikimidir; eski bir yedeği geri yüklemek onu sessizce silmemeli
//! (yedekte varsa yedektekiyle değişir, birleştirilmez).
//!
//! Kör geçiş testi sürerken geri yükleme seçilirse: verilen her yanıt anında diske yazılmıştır
//! (bölünmez); yedek beklemeye alınır, program yeniden açılır ve dosya açılışın en başında,
//! test henüz açılmadan değişir. Yarım kalan çift (yanıtlanmamış) kaybolur; o ana kadarki dosya
//! otomatik yedekte durur.

pub mod container;
mod restore;
pub mod userdata;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio::crossfade_abx::RESULTS_FILE_NAME;
use crate::data_dirs::DataDirs;
use crate::storage::SCHEMA_VERSION;
use container::{Reader, Writer, CROSSFADE_TEST_ENTRY, FOLDERS, SETTINGS_ENTRY, USER_DATA_ENTRY};
use userdata::UserData;

pub use restore::{apply_pending, clear_report, recovery_blocked, take_report};
#[cfg(test)]
pub(crate) use restore::{
    denied_left, prune_auto, prune_auto_with, retry_denied, set_denied, set_faults,
    transient_denied,
};

/// Okunabilen en yeni içerik biçimi. Yeni bir sürüm eski yedekleri okur; eski sürüm yenisini açık
/// Türkçe hatayla reddeder ([`BackupError::Newer`]). Her yedek, girdilerini okuyabilen en eski
/// biçimle yazılır ([`container::required_format`]).
///
/// | Biçim | Eklenen                                   |
/// | ----- | ----------------------------------------- |
/// | 1     | ilk biçim (11 Kasım 2026)                 |
/// | 2     | kör geçiş testinin sonuçları (12 Kasım 2026) |
pub const FORMAT_VERSION: u32 = 2;
/// Yedek dosyalarının uzantısı.
pub const FILE_EXTENSION: &str = "lyraska-yedek";
/// Geri yüklenmeyi bekleyen yedek (büyük veri klasöründe).
pub const PENDING_RESTORE: &str = "geri-yukle-bekliyor.lyraska-yedek";
/// Açılışta uygulanmakta olan geri yükleme; açılışta hâlâ duruyorsa uygulama yarıda kesilmiştir.
pub(crate) const RUNNING_RESTORE: &str = "geri-yukle-bekliyor.lyraska-yedek.deneniyor";
/// Geri yüklemenin sonucu (arayüz bir kez gösterir).
pub(crate) const REPORT_FILE: &str = "geri-yukleme-sonucu.json";
/// Geri yüklemeden önce alınan otomatik yedekler.
pub const AUTO_DIR: &str = "otomatik-yedekler";
pub(crate) const AUTO_KEEP: usize = 5;

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("{0}")]
    Io(String),
    #[error("Bu dosya bir Lyraska yedeği değil.")]
    NotBackup,
    #[error("Yedek dosyası bozuk ya da elle değiştirilmiş; geri yüklenemez.")]
    Corrupt,
    #[error("{0}")]
    Invalid(String),
    #[error("Yedek çok büyük ya da beklenenden fazla dosya içeriyor; geri yüklenemez.")]
    TooLarge,
    #[error(
        "Bu yedek Lyraska'nın daha yeni bir sürümüyle alınmış ({0}). Geri yüklemek için önce \
         programı güncelleyin."
    )]
    Newer(String),
    #[error("Kütüphane veritabanı hatası: {0}")]
    Database(String),
    /// Veri dosyaları yarıda yerinden oynadı ve geri konamadı: mesaj "dokunulmadı" demez.
    #[error("{0}")]
    Moved(String),
}

/// Yedeğin içeriği özeti (arayüz onay penceresinde gösterir).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BackupSummary {
    /// Yedeğin alındığı an (Unix saniyesi).
    #[cfg_attr(test, ts(type = "number"))]
    pub created_at: i64,
    /// Yedeği alan Lyraska'nın sürümü.
    pub app_version: String,
    pub playlists: u32,
    pub playlist_tracks: u32,
    pub plays: u32,
    /// Kullanıcının sözleri.
    pub lyrics: u32,
    /// Seçilen kapaklar ("Kendi resmin" arka planı dahil).
    pub covers: u32,
    /// İşaret dosyaları.
    pub marks: u32,
    /// İçe aktarılmış şarkı haritaları.
    pub maps: u32,
    pub settings: bool,
    /// Kör geçiş testinin sonuçları.
    pub crossfade_test: bool,
    /// Yedek dosyasının boyutu (bayt).
    #[cfg_attr(test, ts(type = "number"))]
    pub size_bytes: u64,
}

/// Geri yüklemenin sonucu: program yeniden açılınca bir kez gösterilir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RestoreReport {
    pub ok: bool,
    /// Kullanıcıya gösterilecek açıklama.
    pub message: String,
    pub playlists: u32,
    /// Bu bilgisayarda bulunamayan şarkılar (özgün yoluyla listelerde kaldı).
    pub unmatched: u32,
    /// Geri yüklemeden önce alınan otomatik yedeğin yolu.
    #[serde(default)]
    pub auto_backup: Option<String>,
}

/// Şu an (Unix saniyesi).
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Unix saniyesinden UTC tarih ve saat: (yıl, ay, gün, saat, dakika, saniye).
pub(crate) fn civil(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400) as u32;
    // Howard Hinnant'ın "civil_from_days" algoritması.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Önerilen yedek dosya adı: `Lyraska-yedek-2026-11-11.lyraska-yedek`.
pub fn suggested_name(secs: i64) -> String {
    let (y, m, d, ..) = civil(secs);
    format!("Lyraska-yedek-{y:04}-{m:02}-{d:02}.{FILE_EXTENSION}")
}

pub(crate) fn folder_dir(dirs: &DataDirs, folder: &str) -> PathBuf {
    match folder {
        "isaretler" | "haritalar" => dirs.roaming.join(folder),
        _ => dirs.big.join(folder),
    }
}

/// Klasördeki düz dosyalar (ad sırasıyla). Geçici, gizli ve geçersiz adlı dosyalar ile
/// kısayollar atlanır.
pub(crate) fn list_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(String, PathBuf)> = read
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let meta = std::fs::symlink_metadata(entry.path()).ok()?;
            let usable = meta.is_file()
                && meta.len() <= container::MAX_ENTRY_BYTES
                && container::valid_file_name(&name)
                && !name.ends_with(".tmp");
            usable.then(|| (name, entry.path()))
        })
        .collect();
    files.sort();
    files
}

/// Yedeği `dest` dosyasına yazar. `data` veritabanından alınmış kullanıcı verisidir.
pub fn create(dest: &Path, dirs: &DataDirs, data: &UserData) -> Result<BackupSummary, BackupError> {
    let mut writer = Writer::create(dest)?;
    let json = serde_json::to_vec(data).map_err(|e| BackupError::Invalid(e.to_string()))?;
    writer.add(USER_DATA_ENTRY, &json)?;
    if let Ok(bytes) = std::fs::read(dirs.roaming.join("settings.json")) {
        if bytes.len() as u64 <= 16 * 1024 * 1024 {
            writer.add(SETTINGS_ENTRY, &bytes)?;
        }
    }
    // Kör geçiş testinin sonuçları: okunamazsa yedek alınmaz (sessizce eksik yedek olmasın).
    let crossfade = dirs.roaming.join(RESULTS_FILE_NAME);
    match std::fs::read(&crossfade) {
        Ok(bytes) => writer.add(CROSSFADE_TEST_ENTRY, &bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(BackupError::Io(format!(
                "{} okunamadı: {e}",
                crossfade.display()
            )))
        }
    }
    for folder in FOLDERS {
        for (name, path) in list_files(&folder_dir(dirs, folder)) {
            match std::fs::read(&path) {
                Ok(bytes) => writer.add(&format!("{folder}/{name}"), &bytes)?,
                // Okurken silinen dosya (ör. kapak kaldırıldı) yedeğe girmez.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(BackupError::Io(format!(
                        "{} okunamadı: {e}",
                        path.display()
                    )))
                }
            }
        }
    }
    writer.finish(SCHEMA_VERSION, env!("CARGO_PKG_VERSION"), unix_now())?;
    // Yazılan dosya baştan sona okunup doğrulanır: bozuk yedek "başarılı" sayılmasın.
    Ok(open_verified(dest)?.summary)
}

/// Baştan sona doğrulanmış yedek.
pub struct Verified {
    pub summary: BackupSummary,
    pub data: UserData,
}

/// Yedeği açar ve **her şeyi** doğrular: kap, sürümler, her girdinin özeti, kullanıcı verisinin
/// tutarlılığı. Hiçbir şey yazmaz.
pub fn open_verified(path: &Path) -> Result<Verified, BackupError> {
    let mut reader = Reader::open(path)?;
    check_versions(&reader)?;
    let mut data = None;
    for index in 0..reader.manifest().entries.len() {
        let bytes = reader.read(index)?;
        if reader.manifest().entries[index].name == USER_DATA_ENTRY {
            let parsed: UserData =
                serde_json::from_slice(&bytes).map_err(|_| BackupError::Corrupt)?;
            userdata::validate(&parsed)?;
            data = Some(parsed);
        }
    }
    let data = data.ok_or(BackupError::Corrupt)?;
    let manifest = reader.manifest();
    let count = |folder: &str| {
        manifest
            .entries
            .iter()
            .filter(|e| e.name.split_once('/').is_some_and(|(f, _)| f == folder))
            .count() as u32
    };
    let summary = BackupSummary {
        created_at: manifest.created_at,
        app_version: manifest.app_version.clone(),
        playlists: data.playlists.len() as u32,
        playlist_tracks: data.playlists.iter().map(|l| l.entries.len() as u32).sum(),
        plays: data.plays.len() as u32,
        lyrics: count("sozler"),
        covers: count("kapaklar"),
        marks: count("isaretler"),
        maps: count("haritalar"),
        settings: manifest.entries.iter().any(|e| e.name == SETTINGS_ENTRY),
        crossfade_test: manifest
            .entries
            .iter()
            .any(|e| e.name == CROSSFADE_TEST_ENTRY),
        size_bytes: std::fs::metadata(path).map_or(0, |m| m.len()),
    };
    Ok(Verified { summary, data })
}

fn check_versions(reader: &Reader) -> Result<(), BackupError> {
    let manifest = reader.manifest();
    if manifest.schema > SCHEMA_VERSION {
        return Err(BackupError::Newer(format!(
            "Lyraska {}",
            manifest.app_version
        )));
    }
    Ok(())
}

/// Yedeği doğrular ve geri yüklenmek üzere beklemeye alır (dosya `big` klasörüne kopyalanır).
/// Veri dosyalarına dokunulmaz: değişiklik program yeniden açılınca yapılır ([`apply_pending`]).
pub fn stage(file: &Path, big: &Path) -> Result<BackupSummary, BackupError> {
    let verified = open_verified(file)?;
    let target = big.join(PENDING_RESTORE);
    let mut temp_name = target.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp = PathBuf::from(temp_name);
    let copied = std::fs::copy(file, &temp)
        .and_then(|_| make_writable(&temp))
        .and_then(|_| sync_file(&temp))
        .and_then(|_| std::fs::rename(&temp, &target))
        .and_then(|_| sync_dir(big));
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&temp);
        return Err(BackupError::Io(format!("Yedek hazırlanamadı: {error}")));
    }
    Ok(verified.summary)
}

/// `fs::copy` izinleri de kopyalar (Windows'ta salt okunur özniteliğini): salt okunur kopya yazma
/// izniyle eşlenemez ([`sync_handle`]) ve Windows'ta silinemez. Kopyanın salt okunur işareti
/// kaldırılır (yalnızca sahibine yazma izni; başkalarına açılmaz).
pub(crate) fn make_writable(path: &Path) -> std::io::Result<()> {
    let mut perms = std::fs::metadata(path)?.permissions();
    if !perms.readonly() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(perms.mode() | 0o200);
    }
    #[cfg(not(unix))]
    {
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "Windows'ta yalnızca salt okunur özniteliği kalkar; \"herkese yazma\" anlamı yoktur"
        )]
        perms.set_readonly(false);
    }
    std::fs::set_permissions(path, perms)
}

/// Dosyanın içeriğini diske işler (elektrik kesilse de yarım kalmasın).
pub(crate) fn sync_file(path: &Path) -> std::io::Result<()> {
    sync_handle(path)?.sync_all()
}

/// Eşleme için açılan tutamak. **Yazma izniyle** açılır: Windows'ta `FlushFileBuffers` salt okunur
/// tutamakta "erişim engellendi" (os error 5) döner.
pub(crate) fn sync_handle(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().write(true).open(path)
}

/// Klasörün girdilerini diske işler (dosyanın adı değişti / dosya eklendi). Windows klasörü bu
/// biçimde açıp eşleyemez; orada yalnızca dosyaların kendisi eşlenir.
pub(crate) fn sync_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(dir)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}

/// Geri yüklenmeyi bekleyen yedek var mı (bu klasörlerden birinde)? Yeniden başlatma sırasında
/// eski kopyanın kilidi bırakmasını beklemek için.
pub fn restore_waiting(dirs: &[&Path]) -> bool {
    dirs.iter().any(|dir| dir.join(PENDING_RESTORE).is_file())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod restore_tests;
