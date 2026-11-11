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
//!
//! **Girmeyen** (program yeniden üretir; büyük): şarkılar ve etiketleri, analiz önbelleği, söz
//! modelinin emisyonları ve zamanlanmış sözler, ritim ve söz model dosyaları, günlükler.
//!
//! Yedek tek dosyadır ([`container`]); yazmak ve okumak yereldir, ağ yoktur. Geri yükleme çalışan
//! programın altındaki dosyaları değiştirmez: yedek doğrulanıp beklemeye alınır, program yeniden
//! açılır ve veri dosyaları **açılışın en başında**, hiçbir şey açılmadan değiştirilir
//! ([`apply_pending`]). Değiştirmeden önce mevcut verinin otomatik yedeği alınır.
//!
//! Geri yükleme **değiştirir**, birleştirmez: yedek, alındığı andaki durumdur.

pub mod container;
pub mod userdata;

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::data_dirs::DataDirs;
use crate::storage::SCHEMA_VERSION;
use container::{Reader, Writer, FOLDERS, SETTINGS_ENTRY, USER_DATA_ENTRY};
use userdata::UserData;

/// Yedeğin içeriğinin biçim sürümü. Yeni bir sürüm eski yedekleri okur; eski sürüm yenisini reddeder.
pub const FORMAT_VERSION: u32 = 1;
/// Yedek dosyalarının uzantısı.
pub const FILE_EXTENSION: &str = "lyraska-yedek";
/// Geri yüklenmeyi bekleyen yedek (büyük veri klasöründe).
pub const PENDING_RESTORE: &str = "geri-yukle-bekliyor.lyraska-yedek";
/// Açılışta uygulanmakta olan geri yükleme; açılışta hâlâ duruyorsa uygulama yarıda kesilmiştir.
const RUNNING_RESTORE: &str = "geri-yukle-bekliyor.lyraska-yedek.deneniyor";
/// Geri yüklemenin sonucu (arayüz bir kez gösterir).
const REPORT_FILE: &str = "geri-yukleme-sonucu.json";
/// Geri yüklemeden önce alınan otomatik yedekler.
pub const AUTO_DIR: &str = "otomatik-yedekler";
const AUTO_KEEP: usize = 5;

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
fn civil(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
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

fn folder_dir(dirs: &DataDirs, folder: &str) -> PathBuf {
    match folder {
        "isaretler" | "haritalar" => dirs.roaming.join(folder),
        _ => dirs.big.join(folder),
    }
}

/// Klasördeki düz dosyalar (ad sırasıyla). Geçici, gizli ve geçersiz adlı dosyalar ile
/// kısayollar atlanır.
fn list_files(dir: &Path) -> Vec<(String, PathBuf)> {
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
    let copied = std::fs::copy(file, &temp).and_then(|_| std::fs::rename(&temp, &target));
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&temp);
        return Err(BackupError::Io(format!("Yedek hazırlanamadı: {error}")));
    }
    Ok(verified.summary)
}

/// Geri yüklenmeyi bekleyen yedek var mı (bu klasörlerden birinde)? Yeniden başlatma sırasında
/// eski kopyanın kilidi bırakmasını beklemek için.
pub fn restore_waiting(dirs: &[&Path]) -> bool {
    dirs.iter().any(|dir| dir.join(PENDING_RESTORE).is_file())
}

fn open_library(big: &Path) -> Result<Option<Connection>, BackupError> {
    let path = big.join("library.sqlite3");
    if !path.is_file() {
        return Ok(None);
    }
    let mut conn = Connection::open(&path).map_err(|e| BackupError::Database(e.to_string()))?;
    conn.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(|e| BackupError::Database(e.to_string()))?;
    match crate::storage::migrate(&mut conn) {
        Ok(_) => Ok(Some(conn)),
        Err(crate::storage::SchemaError::Newer { .. }) => Err(BackupError::Newer(
            "kütüphane dosyası daha yeni bir sürümden".to_owned(),
        )),
        Err(e) => Err(BackupError::Database(e.to_string())),
    }
}

/// Geri yüklemeden önce mevcut verinin otomatik yedeği. Veritabanı okunamazsa (bozuk) dosyalar
/// yine yedeklenir; `warning` bunu söyler.
fn auto_backup(dirs: &DataDirs) -> Result<(PathBuf, Option<String>), BackupError> {
    let mut warning = None;
    let data = match open_library(&dirs.big) {
        Ok(Some(conn)) => userdata::export(&conn).unwrap_or_else(|e| {
            warning = Some(format!("Çalma listeleri okunamadı ({e})."));
            empty_data()
        }),
        Ok(None) => empty_data(),
        // Daha yeni sürümün veritabanını bozma: geri yükleme hiç başlamaz.
        Err(error @ BackupError::Newer(_)) => return Err(error),
        Err(e) => {
            warning = Some(format!("Kütüphane dosyası okunamadı ({e})."));
            empty_data()
        }
    };
    let (y, m, d, hh, mm, ss) = civil(unix_now());
    let dir = dirs.big.join(AUTO_DIR);
    let dest = dir.join(format!(
        "Lyraska-otomatik-yedek-{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}{ss:02}.{FILE_EXTENSION}"
    ));
    create(&dest, dirs, &data)?;
    prune_auto(&dir);
    Ok((dest, warning))
}

fn empty_data() -> UserData {
    UserData {
        version: userdata::DATA_VERSION,
        ..UserData::default()
    }
}

/// En yeni [`AUTO_KEEP`] otomatik yedek kalır.
fn prune_auto(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == FILE_EXTENSION))
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(AUTO_KEEP);
    for old in names.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
}

/// Açılışta, hiçbir şey açılmadan önce: bekleyen geri yükleme varsa uygular. Sonuç diske yazılır
/// ([`take_report`]); varsa `Some` döner.
pub fn apply_pending(dirs: &DataDirs) -> Option<RestoreReport> {
    let pending = dirs.big.join(PENDING_RESTORE);
    let running = dirs.big.join(RUNNING_RESTORE);
    if running.exists() {
        // Önceki açılışta geri yükleme yarıda kesildi (elektrik, çökme): aynı işi tekrar tekrar
        // denemeyiz. Veritabanı değişikliği tek işlemdi; klasör değişimleri tek tek yapılır.
        let _ = std::fs::remove_file(&running);
        let _ = std::fs::remove_file(&pending);
        let report = RestoreReport {
            ok: false,
            message: "Önceki geri yükleme yarıda kesilmişti. Verileriniz kontrol edilmeli: eksik \
                      görünen bir şey varsa Ayarlar'dan yedeği yeniden geri yükleyin (otomatik \
                      yedekler \"otomatik-yedekler\" klasöründe)."
                .to_owned(),
            playlists: 0,
            unmatched: 0,
            auto_backup: None,
        };
        write_report(&dirs.big, &report);
        return Some(report);
    }
    if !pending.is_file() {
        return None;
    }
    if std::fs::rename(&pending, &running).is_err() {
        return None;
    }
    let report = match restore(dirs, &running) {
        Ok(report) => report,
        Err(error) => RestoreReport {
            ok: false,
            message: format!("Yedek geri yüklenemedi: {error} Verilerinize dokunulmadı."),
            playlists: 0,
            unmatched: 0,
            auto_backup: None,
        },
    };
    let _ = std::fs::remove_file(&running);
    if report.ok {
        crate::diagnostics::info(&report.message);
    } else {
        crate::diagnostics::error(&report.message);
    }
    write_report(&dirs.big, &report);
    Some(report)
}

fn write_report(big: &Path, report: &RestoreReport) {
    if let Ok(bytes) = serde_json::to_vec(report) {
        let _ = crate::atomic_file::write(&big.join(REPORT_FILE), &bytes);
    }
}

/// Geri yüklemenin sonucu; bir kez okunur (dosya silinir).
pub fn take_report(big: &Path) -> Option<RestoreReport> {
    let path = big.join(REPORT_FILE);
    let report = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let _ = std::fs::remove_file(path);
    report
}

fn restore(dirs: &DataDirs, file: &Path) -> Result<RestoreReport, BackupError> {
    // 1. Yedek baştan sona doğrulanır; hiçbir şey değişmedi.
    let verified = open_verified(file)?;
    let mut reader = Reader::open(file)?;
    // 2. Veritabanı bu sürümün şemasına getirilir (daha yeniyse burada durur).
    let mut conn = match open_library(&dirs.big)? {
        Some(conn) => conn,
        None => {
            let path = dirs.big.join("library.sqlite3");
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| BackupError::Io(e.to_string()))?;
            }
            let mut conn =
                Connection::open(&path).map_err(|e| BackupError::Database(e.to_string()))?;
            crate::storage::migrate(&mut conn).map_err(|e| BackupError::Database(e.to_string()))?;
            conn
        }
    };
    // 3. Mevcut verinin otomatik yedeği; alınamıyorsa geri yükleme yapılmaz.
    let (auto_path, warning) = auto_backup(dirs)
        .map_err(|e| BackupError::Io(format!("Mevcut verinin otomatik yedeği alınamadı ({e}).")))?;
    // 4. Klasörler yan klasörlere hazırlanır (hata olursa gerçek klasörlere dokunulmamış olur).
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
    let stage_result = stage_folders(dirs, &mut reader, &mut staged);
    if let Err(error) = stage_result {
        for (new, _) in &staged {
            let _ = std::fs::remove_dir_all(new);
        }
        return Err(error);
    }
    // 5. Veritabanı tek işlemde değişir.
    let exists = |path: &str| Path::new(path).exists();
    let imported = userdata::import(&mut conn, &verified.data, exists);
    let (imported, unmatched) = match imported {
        Ok(done) => done,
        Err(error) => {
            for (new, _) in &staged {
                let _ = std::fs::remove_dir_all(new);
            }
            return Err(error);
        }
    };
    drop(conn);
    // 6. Klasörler yerine geçer, ayarlar yazılır.
    for (new, target) in &staged {
        swap_dir(new, target)?;
    }
    if let Some(bytes) = reader.read_named(SETTINGS_ENTRY)? {
        crate::atomic_file::write(&dirs.roaming.join("settings.json"), &bytes)
            .map_err(|e| BackupError::Io(format!("Ayarlar yazılamadı: {e}")))?;
    }
    // Bulunamayanlar, kütüphane sonradan taranınca yeniden denenir.
    let _ = std::fs::remove_file(userdata::pending_path(&dirs.big));
    if !unmatched.is_empty() {
        let _ = userdata::save_pending(&dirs.big, unmatched.clone());
    }
    let mut message = format!(
        "Yedek geri yüklendi: {} çalma listesi, {} dinleme kaydı.",
        imported.playlists, imported.plays
    );
    if imported.unmatched > 0 {
        message.push_str(&format!(
            " {} şarkı bu bilgisayarda bulunamadı; çalma listelerinde yerlerinde duruyorlar. \
             Müzik klasörlerinizi ekleyince Lyraska onları kendiliğinden eşleştirir.",
            imported.unmatched
        ));
    }
    if let Some(warning) = warning {
        message.push_str(&format!(" Not: {warning}"));
    }
    Ok(RestoreReport {
        ok: true,
        message,
        playlists: imported.playlists,
        unmatched: imported.unmatched,
        auto_backup: Some(auto_path.display().to_string()),
    })
}

/// Yedekteki klasörleri `<klasör>.geri-yukleniyor` yan klasörlerine yazar.
fn stage_folders(
    dirs: &DataDirs,
    reader: &mut Reader,
    staged: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<(), BackupError> {
    for folder in FOLDERS {
        let target = folder_dir(dirs, folder);
        let mut side = target.as_os_str().to_owned();
        side.push(".geri-yukleniyor");
        let side = PathBuf::from(side);
        let _ = std::fs::remove_dir_all(&side);
        std::fs::create_dir_all(&side)
            .map_err(|e| BackupError::Io(format!("Klasör hazırlanamadı: {e}")))?;
        staged.push((side.clone(), target));
        let prefix = format!("{folder}/");
        let indexes: Vec<(usize, String)> = reader
            .manifest()
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.name.strip_prefix(&prefix).map(|n| (i, n.to_owned())))
            .collect();
        for (index, name) in indexes {
            // Ad `valid_file_name`'den geçti (kapta doğrulandı): klasörün dışına çıkamaz.
            let bytes = reader.read(index)?;
            std::fs::write(side.join(&name), bytes)
                .map_err(|e| BackupError::Io(format!("{name} yazılamadı: {e}")))?;
        }
    }
    Ok(())
}

/// `new` klasörü `target` olur; eskisi silinir. İkinci adım başarısız olursa eskisi geri gelir.
fn swap_dir(new: &Path, target: &Path) -> Result<(), BackupError> {
    let mut old_name = target.as_os_str().to_owned();
    old_name.push(".onceki");
    let old = PathBuf::from(old_name);
    let _ = std::fs::remove_dir_all(&old);
    let had_old = target.exists();
    if had_old {
        std::fs::rename(target, &old)
            .map_err(|e| BackupError::Io(format!("Eski klasör kenara alınamadı: {e}")))?;
    }
    if let Err(error) = std::fs::rename(new, target) {
        if had_old {
            let _ = std::fs::rename(&old, target);
        }
        return Err(BackupError::Io(format!("Klasör yerine konamadı: {error}")));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

#[cfg(test)]
mod tests;
