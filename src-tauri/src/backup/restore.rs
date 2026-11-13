//! Geri yükleme: açılışta, hiçbir şey açılmadan uygulanır; **ya tamamen olur ya hiç**.
//!
//! Sıra: (1) yedek doğrulanır, (2) veritabanı açılır (bozuksa kenara alınır), (3) mevcut verinin
//! otomatik yedeği alınır, (4) bütün klasörler ve ayar dosyası **yan kopyalara** yazılıp diske
//! işlenir, (5) bir **günlük** yazılır (hangi yol hangi yola geçecek + veritabanına konacak iz),
//! (6) yan kopyalar yerine geçer (eskisi `.onceki` olarak kalır), (7) veritabanı tek işlemde
//! değişir ve işlemle birlikte günlükteki izi (`application_id`) taşır, (8) günlük silinir,
//! `.onceki`'ler temizlenir.
//!
//! 6 ya da 7 hata verirse yapılanlar geri alınır (klasörler `.onceki`'lerinden dönülür; veritabanı
//! işlemi zaten geri alınmıştır). Program 5–8 arasında kesilirse (elektrik, Görev Yöneticisi)
//! bir sonraki açılış günlüğe bakar ([`recover`]): veritabanındaki iz günlüktekiyle aynıysa veritabanı
//! değişmiştir ve iş **ileriye** tamamlanır, değilse **geriye** alınır. Eski veri hiçbir yolda
//! sessizce silinmez: silinemeyen ya da yerine konamayan her şey kullanıcıya yolu ile bildirilir.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use super::container::{Reader, CROSSFADE_TEST_ENTRY, FOLDERS, SETTINGS_ENTRY};
use super::userdata::{self, UserData};
use super::{
    folder_dir, list_files, sync_dir, sync_file, unix_now, BackupError, RestoreReport, AUTO_DIR,
    AUTO_KEEP, FILE_EXTENSION, PENDING_RESTORE, REPORT_FILE, RUNNING_RESTORE,
};
use crate::audio::crossfade_abx::RESULTS_FILE_NAME;
use crate::data_dirs::DataDirs;

/// Yarım kalan geri yüklemenin günlüğü (büyük veri klasöründe).
pub(crate) const JOURNAL: &str = "geri-yukleme-gunlugu.json";
/// Otomatik yedeklerin toplam boyutunun sınırı: aşılırsa en eskiler silinir (en yenisi hariç).
const AUTO_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Otomatik yedeklerin ad başı: budama yalnızca bu adlı dosyalara dokunur.
const AUTO_PREFIX: &str = "Lyraska-otomatik-yedek-";
/// Ad değiştirmede geçici "erişim engellendi" için deneme sayısı ve aralığı.
const DENIED_ATTEMPTS: u32 = 10;
const DENIED_DELAY: Duration = Duration::from_millis(100);
const OLD_SUFFIX: &str = ".onceki";
const SIDE_SUFFIX: &str = ".geri-yukleniyor";

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Bir yolun yerine geçecek yan kopyanın eşleşmesi.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pair {
    target: PathBuf,
    old: PathBuf,
    new: PathBuf,
    /// `target` değişimden önce vardı (yoksa geri almak yeni konanı kaldırmaktır).
    had_old: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    /// Veritabanına işlemle yazılan iz.
    marker: i32,
    pairs: Vec<Pair>,
    auto_backup: Option<String>,
}

// ---- Test için hata ve kesilme enjeksiyonu (üretimde derlenmez) ----

#[cfg(test)]
thread_local! {
    static FAULT: std::cell::RefCell<Vec<(&'static str, bool)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Testte: noktalarda hata (`false`) ya da program kesilmesi (`true`) üretir.
#[cfg(test)]
pub(crate) fn set_faults(points: &[(&'static str, bool)]) {
    FAULT.with(|f| *f.borrow_mut() = points.to_vec());
}

#[derive(PartialEq)]
enum Hook {
    None,
    Error,
    Crash,
}

#[cfg(test)]
fn hook(point: &str) -> Hook {
    FAULT.with(
        |f| match f.borrow().iter().find(|(name, _)| *name == point) {
            Some((_, true)) => Hook::Crash,
            Some((_, false)) => Hook::Error,
            None => Hook::None,
        },
    )
}

#[cfg(not(test))]
fn hook(_point: &str) -> Hook {
    Hook::None
}

// Testte: sonraki `n` ad değiştirme "erişim engellendi" ile başarısız olur (antivirüs benzetimi).
#[cfg(test)]
thread_local! {
    static DENIED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn set_denied(count: u32) {
    DENIED.with(|d| d.set(count));
}

fn injected_denied() -> std::io::Result<()> {
    #[cfg(test)]
    if DENIED.with(|d| {
        let left = d.get();
        d.set(left.saturating_sub(1));
        left > 0
    }) {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    Ok(())
}

/// Geçici "erişim engellendi" mi? Windows'ta antivirüs ya da dizinleyici dosyayı paylaşımsız
/// tutunca `ERROR_SHARING_VIOLATION` (32) ya da `ERROR_LOCK_VIOLATION` (33) döner; Rust bunları
/// `PermissionDenied` saymayabilir. Bu sayılar başka platformda başka anlama gelir (Linux'ta 32
/// EPIPE), yalnızca `windows` doğruyken bakılır (çağıran `cfg!(windows)` verir; test ikisini sınar).
pub(crate) fn transient_denied(error: &std::io::Error, windows: bool) -> bool {
    error.kind() == std::io::ErrorKind::PermissionDenied
        || (windows && matches!(error.raw_os_error(), Some(32 | 33)))
}

#[cfg(test)]
pub(crate) fn denied_left() -> u32 {
    DENIED.with(std::cell::Cell::get)
}

/// Yarım kalmış bir geri yükleme var mı (günlük ya da dolu çalıştırma işareti)?
fn recovery_pending(big: &Path) -> bool {
    big.join(JOURNAL).is_file()
        || std::fs::metadata(big.join(RUNNING_RESTORE)).is_ok_and(|m| m.len() > 0)
}

/// Tek örnek kilidi alınamadığı (G/Ç hatası) açılışta: başka bir kopya verileri kullanıyor
/// olabileceği için yarım kalmış iş **kurtarılmaz** (klasörlerin adını değiştirmek o kopyanın
/// altından veri çeker). Ama yarım iş varsa veriler eksik görünebilir (ör. `settings.json` yerinde
/// değilse ekran güvenli modu kapalı açılır): kullanıcıya söylenir, günlüğe yazılır ve çağıran bu
/// açılış için güvenli modu **bellekte** açar (`Some`). Diske ayar yazılmaz: yarım işin yolları
/// değişmesin, sonraki açılışın kurtarması günlükteki durumu bulsun. Güvenli mod yalnızca
/// sıkılaşır (CLAUDE.md).
pub fn recovery_blocked(big: &Path) -> Option<RestoreReport> {
    if !recovery_pending(big) {
        return None;
    }
    let report = report(
        false,
        "Önceki geri yükleme yarıda kalmış, ama Lyraska'nın tek örnek kilidi alınamadığı için bu açılışta toparlanmadı; verilerinize dokunulmadı. Bazı ayarlar, sözler ya da kapaklar eksik görünebilir; bu yüzden ekran güvenli modu bu açılış için açıldı. Lyraska'yı kapatıp yeniden açın: kilit alınabilen ilk açılışta iş kendiliğinden tamamlanır ya da geri alınır.".to_owned(),
        None,
    );
    crate::diagnostics::error(&report.message);
    write_report(big, &report);
    Some(report)
}

/// İşlemi yalnızca "erişim engellendi" hatasında, en çok `attempts` kez, aralarında `delay`
/// bekleyerek dener. Windows'ta antivirüs ya da arama dizinleyicisi yeni yazılan klasörü bir an
/// tutunca ad değiştirme bu hatayı verir ve kısa süre sonra geçer. Başka hatalar hemen döner.
pub(crate) fn retry_denied<T>(
    attempts: u32,
    delay: Duration,
    mut op: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut left = attempts.max(1);
    loop {
        match op() {
            Err(e) if transient_denied(&e, cfg!(windows)) && left > 1 => {
                left -= 1;
                std::thread::sleep(delay);
            }
            result => return result,
        }
    }
}

/// Klasör ya da dosya adı değiştirme (geçici erişim engelinde yeniden denenir).
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    retry_denied(DENIED_ATTEMPTS, DENIED_DELAY, || {
        injected_denied()?;
        std::fs::rename(from, to)
    })
}

fn injected(point: &str) -> Result<(), BackupError> {
    if hook(point) == Hook::Error {
        return Err(BackupError::Io(format!("deneme hatası ({point})")));
    }
    Ok(())
}

// ---- Veritabanı ----

fn corruption(error: &crate::storage::SchemaError) -> bool {
    matches!(
        error,
        crate::storage::SchemaError::Database(
            rusqlite::Error::SqliteFailure(e, _) | rusqlite::Error::SqlInputError { error: e, .. }
        ) if matches!(
            e.code,
            rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt
        )
    )
}

fn open_and_migrate(path: &Path) -> Result<Connection, crate::storage::SchemaError> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    crate::storage::migrate(&mut conn)?;
    Ok(conn)
}

/// Kütüphane veritabanını açar. Dosya yoksa kurulur. **Bozuksa silinmez**: `.bozuk-<zaman>` adıyla
/// kenara alınır ve boş veritabanı kurulur (ikinci değer bunu söyler). Daha yeni bir sürümün
/// dosyası olduğu gibi bırakılır (hata).
pub(crate) fn open_library(big: &Path) -> Result<(Connection, Option<String>), BackupError> {
    let path = big.join("library.sqlite3");
    std::fs::create_dir_all(big).map_err(|e| BackupError::Io(e.to_string()))?;
    match open_and_migrate(&path) {
        Ok(conn) => Ok((conn, None)),
        Err(crate::storage::SchemaError::Newer { .. }) => Err(BackupError::Newer(
            "kütüphane dosyası daha yeni bir sürümden".to_owned(),
        )),
        Err(error) if corruption(&error) => {
            let stamp = unix_now();
            let aside = with_suffix(&path, &format!(".bozuk-{stamp}"));
            // Ana dosya ve `-wal`/`-shm` birlikte taşınır; biri taşınamazsa taşınanlar geri konur
            // (ana dosya `-wal`'sız açılırsa son işlemleri kaybolur).
            let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
            for suffix in ["", "-wal", "-shm"] {
                let from = with_suffix(&path, suffix);
                let to = with_suffix(&aside, suffix);
                let step = if suffix == "-wal" && hook("err-aside-wal") == Hook::Error {
                    Err(std::io::Error::other("deneme hatası (err-aside-wal)"))
                } else if from.exists() {
                    rename(&from, &to).map(|()| moved.push((from, to)))
                } else {
                    Ok(())
                };
                if let Err(e) = step {
                    let stuck: Vec<String> = moved
                        .iter()
                        .rev()
                        .filter(|(from, to)| {
                            hook("err-aside-back") == Hook::Error || rename(to, from).is_err()
                        })
                        .map(|(_, to)| to.display().to_string())
                        .collect();
                    return Err(if stuck.is_empty() {
                        BackupError::Io(format!("Bozuk kütüphane dosyası kenara alınamadı: {e}"))
                    } else {
                        BackupError::Moved(format!(
                            "Bozuk kütüphane dosyası kenara alınamadı ({e}) ve yerine de geri konamadı; şu adlarla duruyor: {}. Lyraska'yı kapatıp bu dosyaların adını \"{}\" olarak geri verin.",
                            stuck.join(", "),
                            path.display()
                        ))
                    });
                }
            }
            let conn = open_and_migrate(&path).map_err(|e| BackupError::Database(e.to_string()))?;
            Ok((
                conn,
                Some(format!(
                    "Kütüphane dosyası bozuktu; \"{}\" adıyla kenara alındı (silinmedi) ve boş kütüphane kuruldu; müzik klasörlerinizi yeniden ekleyin.",
                    aside.display()
                )),
            ))
        }
        Err(error) => Err(BackupError::Database(error.to_string())),
    }
}

/// Veritabanındaki geri yükleme izi. **Okunamazsa hata**: izin değeri bilinmeden ileri mi geri mi
/// alınacağı tahmin edilmez.
fn db_marker(big: &Path) -> Result<i32, String> {
    if hook("err-db-marker") == Hook::Error {
        return Err("deneme hatası (err-db-marker)".to_owned());
    }
    let conn = Connection::open_with_flags(
        big.join("library.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(|e| e.to_string())?;
    conn.pragma_query_value(None, "application_id", |r| r.get(0))
        .map_err(|e| e.to_string())
}

/// `.sorunlu` adı; var olanın üstüne yazılmaz.
fn sorunlu(path: &Path) -> PathBuf {
    let kept = with_suffix(path, ".sorunlu");
    if kept.exists() {
        unique_name(&kept)
    } else {
        kept
    }
}

fn fresh_marker(current: Option<i32>) -> i32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| {
            d.subsec_nanos() ^ (d.as_secs() as u32).rotate_left(16)
        });
    let marker = (nanos & 0x7fff_ffff) as i32 | 1;
    if Some(marker) == current {
        marker ^ 2
    } else {
        marker
    }
}

// ---- Otomatik yedek ----

fn auto_backup(
    dirs: &DataDirs,
    data: &UserData,
) -> Result<(PathBuf, super::BackupSummary), BackupError> {
    let (y, m, d, hh, mm, ss) = super::civil(unix_now());
    let dir = dirs.big.join(AUTO_DIR);
    remove_auto_temps(&dir);
    let mut dest = dir.join(format!(
        "{AUTO_PREFIX}{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}{ss:02}.{FILE_EXTENSION}"
    ));
    let mut n = 1;
    while dest.exists() {
        dest = dir.join(format!(
            "{AUTO_PREFIX}{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}{ss:02}-{n}.{FILE_EXTENSION}"
        ));
        n += 1;
    }
    let summary = super::create(&dest, dirs, data)?;
    Ok((dest, summary))
}

/// Yarıda kesilmiş otomatik yedeklerin geçici dosyaları (yalnızca otomatik yedek adlıları; tek örnek
/// kilidi alınmışken çağrılır, yazılmakta olan başka yedek yoktur).
fn remove_auto_temps(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let suffix = format!(".{FILE_EXTENSION}.tmp");
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(AUTO_PREFIX) && name.ends_with(&suffix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Otomatik yedek adından sıralama anahtarı: (zaman, aynı saniyedeki sıra). Otomatik yedek adı
/// değilse `None` (kullanıcının oraya koyduğu dosyalara dokunulmaz).
fn auto_key(name: &str) -> Option<(String, u64)> {
    let stem = name
        .strip_prefix(AUTO_PREFIX)?
        .strip_suffix(&format!(".{FILE_EXTENSION}"))?;
    // "2026-11-12-093000" ya da "2026-11-12-093000-2".
    if let Some((stamp, n)) = stem.split_at_checked(17) {
        if let Some(n) = n.strip_prefix('-').and_then(|n| n.parse().ok()) {
            return Some((stamp.to_owned(), n));
        }
    }
    Some((stem.to_owned(), 0))
}

/// En yeni [`AUTO_KEEP`] otomatik yedek kalır; toplam boyut sınırı aşılırsa en eskiler de gider.
/// `keep` (az önce alınan yedek) **hiçbir zaman silinmez** ve en yeni sayılır (saat geride olsa
/// da); `keep` yoksa adına göre en yenisi kalır. Yalnızca `Lyraska-otomatik-yedek-…` adlı dosyalar
/// budanır. Silinenlerin sayısı döner.
pub(crate) fn prune_auto(dir: &Path, keep: Option<&Path>) -> usize {
    prune_auto_with(dir, keep, AUTO_MAX_BYTES)
}

pub(crate) fn prune_auto_with(dir: &Path, keep: Option<&Path>, max_bytes: u64) -> usize {
    let Ok(read) = std::fs::read_dir(dir) else {
        return 0;
    };
    let keep_name = keep.and_then(Path::file_name);
    let keep_size = keep
        .and_then(|k| std::fs::metadata(k).ok())
        .map(|m| m.len());
    let mut files: Vec<((String, u64), PathBuf, u64)> = read
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            if keep_name == Some(name.as_os_str()) {
                return None;
            }
            let key = auto_key(name.to_str()?)?;
            let meta = std::fs::symlink_metadata(entry.path()).ok()?;
            meta.is_file().then(|| (key, entry.path(), meta.len()))
        })
        .collect();
    files.sort();
    // Silinmeyecek en yeni: `keep`, yoksa adına göre en yenisi.
    let newest = match keep_size {
        Some(size) => Some(size),
        None => files.pop().map(|f| f.2),
    };
    let Some(newest) = newest else {
        return 0;
    };
    let mut removed = 0;
    while !files.is_empty() {
        let total: u64 = newest + files.iter().map(|f| f.2).sum::<u64>();
        if files.len() < AUTO_KEEP && total <= max_bytes {
            break;
        }
        let (_, oldest, _) = files.remove(0);
        if std::fs::remove_file(oldest).is_ok() {
            removed += 1;
        }
    }
    removed
}

// ---- Dosyalar ----

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)?;
    sync_file(path)
}

fn remove_any(path: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Ekran güvenli modu yalnızca sıkılaştırılır (CLAUDE.md): şimdi açıksa yedek kapalı olsa da açık
/// kalır; yedekte açıksa açılır.
fn merge_settings(backup: &[u8], current: &Path) -> Vec<u8> {
    let now_safe = std::fs::read(current)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("visualSafe").and_then(serde_json::Value::as_bool))
        .unwrap_or(false);
    if !now_safe {
        return backup.to_vec();
    }
    // Yedekteki ayar bir JSON nesnesi değilse (bozuk, dizi, çok derin iç içe) program açılışta onu
    // varsayılanlara döndürür ve güvenli mod kapanırdı: yerine yalnızca güvenli mod yazılır
    // (öteki ayarlar zaten varsayılana dönecekti).
    let safe_only = || br#"{"visualSafe":true}"#.to_vec();
    match serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(backup) {
        Ok(mut map) => {
            map.insert("visualSafe".to_owned(), serde_json::Value::Bool(true));
            serde_json::to_vec(&map).unwrap_or_else(|_| safe_only())
        }
        Err(_) => safe_only(),
    }
}

/// Yedekteki klasörleri ve ayarı yan kopyalara yazar ve diske işler.
fn stage_all(dirs: &DataDirs, reader: &mut Reader) -> Result<Vec<Pair>, BackupError> {
    let io = |e: std::io::Error| BackupError::Io(format!("Geri yükleme hazırlanamadı: {e}"));
    let mut pairs = Vec::new();
    for folder in FOLDERS {
        let target = folder_dir(dirs, folder);
        let new = with_suffix(&target, SIDE_SUFFIX);
        remove_any(&new).map_err(io)?;
        std::fs::create_dir_all(&new).map_err(io)?;
        pairs.push(Pair {
            old: with_suffix(&target, OLD_SUFFIX),
            had_old: target.exists(),
            target,
            new: new.clone(),
        });
        let prefix = format!("{folder}/");
        let indexes: Vec<(usize, String)> = reader
            .manifest()
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.name.strip_prefix(&prefix).map(|n| (i, n.to_owned())))
            .collect();
        for (index, name) in indexes {
            // Ad kapta doğrulandı (düz dosya adı): klasörün dışına çıkamaz.
            let bytes = reader.read(index)?;
            write_synced(&new.join(&name), &bytes).map_err(io)?;
        }
        sync_dir(&new).map_err(io)?;
    }
    // Tek dosyalar yalnızca yedekte varsa değişir; yoksa mevcut dosyaya dokunulmaz (`backup/mod.rs`).
    for (entry, target) in single_files(dirs) {
        let Some(bytes) = reader.read_named(entry)? else {
            continue;
        };
        let new = with_suffix(&target, SIDE_SUFFIX);
        remove_any(&new).map_err(io)?;
        std::fs::create_dir_all(&dirs.roaming).map_err(io)?;
        let bytes = if entry == SETTINGS_ENTRY {
            merge_settings(&bytes, &target)
        } else {
            bytes
        };
        write_synced(&new, &bytes).map_err(io)?;
        pairs.push(Pair {
            old: with_suffix(&target, OLD_SUFFIX),
            had_old: target.exists(),
            target,
            new,
        });
    }
    Ok(pairs)
}

/// Yedekteki tek dosyalar ve yerleri (Roaming).
fn single_files(dirs: &DataDirs) -> [(&'static str, PathBuf); 2] {
    [
        (SETTINGS_ENTRY, dirs.roaming.join("settings.json")),
        (CROSSFADE_TEST_ENTRY, dirs.roaming.join(RESULTS_FILE_NAME)),
    ]
}

fn unique_name(base: &Path) -> PathBuf {
    let mut n = 1;
    loop {
        let candidate = with_suffix(base, &format!("-{n}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Önceki işlerden kalan `.onceki` yolları silinmez, yanlarına park edilir (yeni değişimin yeri açılır).
fn park_leftovers(pairs: &[Pair], notes: &mut Vec<String>) -> Result<(), BackupError> {
    for pair in pairs {
        if pair.old.exists() {
            let parked = unique_name(&pair.old);
            // Ad değişikliği günlükten önce diske işlenir: işlenmeden elektrik kesilirse açılışta
            // bayat kalıntı bu işin `.onceki`'si sanılırdı (geri almada ayrıca [`rollback`] denetler).
            rename(&pair.old, &parked)
                .and_then(|()| match pair.old.parent() {
                    Some(parent) => sync_dir(parent),
                    None => Ok(()),
                })
                .map_err(|e| {
                    BackupError::Io(format!("{} kenara alınamadı: {e}", pair.old.display()))
                })?;
            notes.push(format!(
                "Önceki bir işten kalan \"{}\" silinmedi, \"{}\" adıyla duruyor.",
                pair.old.display(),
                parked.display()
            ));
        }
    }
    Ok(())
}

fn swap(pair: &Pair, first: bool) -> Result<(), BackupError> {
    let io = |what: &str, e: std::io::Error| {
        BackupError::Io(format!("{what} ({}): {e}", pair.target.display()))
    };
    if pair.had_old {
        rename(&pair.target, &pair.old).map_err(|e| io("Eski veri kenara alınamadı", e))?;
    }
    if first && hook("crash-mid-swap") == Hook::Crash {
        return Err(BackupError::Corrupt); // çağıran `crash` işaretiyle ayırır
    }
    rename(&pair.new, &pair.target).map_err(|e| io("Yedekteki veri yerine konamadı", e))?;
    Ok(())
}

/// Değişimden sonra: eski klasörde yedek kapsamına girmeyen dosyalar (alt klasör, uzun ya da
/// özel adlı) yeni klasöre taşınır; taşınamayanlar için `.onceki` korunur. Korunacak yollar döner.
fn carry_extras(pair: &Pair) -> Vec<String> {
    if !pair.had_old || !pair.old.is_dir() {
        return Vec::new();
    }
    let covered: std::collections::HashSet<String> =
        list_files(&pair.old).into_iter().map(|(n, _)| n).collect();
    let mut left = Vec::new();
    let Ok(read) = std::fs::read_dir(&pair.old) else {
        return vec![pair.old.display().to_string()];
    };
    for entry in read.flatten() {
        let name = entry.file_name();
        if covered.contains(&name.to_string_lossy().into_owned()) {
            continue;
        }
        let to = pair.target.join(&name);
        if to.exists() || std::fs::rename(entry.path(), &to).is_err() {
            left.push(entry.path().display().to_string());
        }
    }
    left
}

/// Eski kopya (`pair.old`) otomatik yedekte var mı? Klasörlerde yedeğe girmeyen dosyaları
/// [`carry_extras`] taşır; ayar dosyası ise okunamaz ya da çok büyükse yedeğe hiç girmez. Geçiş
/// testi dosyası okunamazsa otomatik yedek hiç alınmaz; yine de özete bakılır.
fn in_auto_backup(dirs: &DataDirs, pair: &Pair, summary: &super::BackupSummary) -> bool {
    if pair.target == dirs.roaming.join("settings.json") {
        summary.settings
    } else if pair.target == dirs.roaming.join(RESULTS_FILE_NAME) {
        summary.crossfade_test
    } else {
        true
    }
}

/// Değişimi geri alır. Başarısız olan adımlar listelenir.
fn rollback(pairs: &[Pair]) -> Vec<String> {
    let mut failures = Vec::new();
    for pair in pairs {
        let step = (|| -> std::io::Result<()> {
            if pair.had_old {
                if pair.old.exists() && pair.new.exists() && pair.target.exists() {
                    // Yan kopya hâlâ duruyor: hedef yedekten gelen kopya olamaz, bu yol hiç
                    // değişmemiştir. `.onceki` ise bu işin değil, park ad değişikliği diske
                    // yazılmadan kesilmiş eski bir kalıntıdır. Hedef silinmez; tahmin edilmez.
                    return Err(std::io::Error::other(format!(
                        "yedekteki kopya ({}) hâlâ duruyor, yani bu klasör değişmemiş; yanındaki \"{}\" önceki bir işten kalmış olabilir. Hiçbirine dokunulmadı",
                        pair.new.display(),
                        pair.old.display()
                    )));
                }
                if pair.old.exists() {
                    // Değişim yapılmıştı: yedekten gelen kopya kalkar, eskisi döner.
                    if hook("err-rollback") == Hook::Error {
                        return Err(std::io::Error::other("deneme hatası (err-rollback)"));
                    }
                    retry_denied(DENIED_ATTEMPTS, DENIED_DELAY, || remove_any(&pair.target))?;
                    rename(&pair.old, &pair.target)?;
                }
                remove_any(&pair.new)
            } else {
                // Eskisi yoktu: yeni konmuşsa kalkar.
                if pair.target.exists() && !pair.new.exists() {
                    remove_any(&pair.target)?;
                }
                remove_any(&pair.new)
            }
        })();
        if let Err(e) = step {
            failures.push(format!("{}: {e}", pair.target.display()));
        }
    }
    failures
}

/// Veritabanı değişmişse yarım kalan değişimi tamamlar: yan kopya duruyorsa yerine konur.
fn roll_forward(pairs: &[Pair]) -> Vec<String> {
    let mut failures = Vec::new();
    for pair in pairs {
        if !pair.new.exists() {
            continue; // bu yol değişmiş
        }
        let step = if !pair.target.exists() {
            rename(&pair.new, &pair.target)
        } else if pair.had_old && !pair.old.exists() {
            // Hedefte eski içerik duruyor: veritabanı işlendi ama ad değişimleri diske yazılmadan
            // elektrik kesildi (Windows klasörü eşleyemez). Değişim baştan yapılır.
            rename(&pair.target, &pair.old).and_then(|()| rename(&pair.new, &pair.target))
        } else {
            Err(std::io::Error::other(
                "yedekteki kopya ile hedef birlikte duruyor; hangisinin güncel olduğu bilinmediği için dokunulmadı",
            ))
        };
        if let Err(e) = step {
            failures.push(format!("{}: {e}", pair.target.display()));
        }
    }
    failures
}

// ---- Sonuç dosyası ----

fn write_report(big: &Path, report: &RestoreReport) {
    // Kullanıcının henüz kapatmadığı başarısız bir rapor varsa üstüne yazılmaz, eklenir.
    let mut report = report.clone();
    if let Some(old) = read_report(big).filter(|old| !old.ok) {
        report.message = format!("{} {}", old.message, report.message);
        report.ok = false;
        report.auto_backup = report.auto_backup.or(old.auto_backup);
    }
    if let Ok(bytes) = serde_json::to_vec(&report) {
        let _ = crate::atomic_file::write(&big.join(REPORT_FILE), &bytes);
    }
}

fn read_report(big: &Path) -> Option<RestoreReport> {
    std::fs::read(big.join(REPORT_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

/// Geri yüklemenin sonucu. Başarılı rapor bir kez okunur (dosya silinir); başarısız ya da yarım
/// kalmış rapor, kullanıcı kapatana kadar ([`clear_report`]) her açılışta gelir.
pub fn take_report(big: &Path) -> Option<RestoreReport> {
    let report = read_report(big)?;
    if report.ok {
        let _ = std::fs::remove_file(big.join(REPORT_FILE));
    }
    Some(report)
}

/// Kullanıcı raporu kapattı.
pub fn clear_report(big: &Path) {
    let _ = std::fs::remove_file(big.join(REPORT_FILE));
}

fn report(ok: bool, message: String, auto_backup: Option<&Path>) -> RestoreReport {
    RestoreReport {
        ok,
        message,
        playlists: 0,
        unmatched: 0,
        auto_backup: auto_backup.map(|p| p.display().to_string()),
    }
}

// ---- Açılış ----

/// Açılışta, hiçbir şey açılmadan önce: yarım kalmış bir işi kurtarır, sonra bekleyen geri
/// yükleme varsa uygular. Sonuç diske yazılır ([`take_report`]); söylenecek bir şey varsa `Some`.
pub fn apply_pending(dirs: &DataDirs) -> Option<RestoreReport> {
    let (recovered, blocked) = recover(dirs);
    let pending = dirs.big.join(PENDING_RESTORE);
    let running = dirs.big.join(RUNNING_RESTORE);
    let result = if blocked && pending.is_file() {
        // Kurtarma tamamlanamadı: bekleyen yedek uygulanmaz (üstüne yazmak durumu kötüleştirir);
        // sonraki açılışta kendiliğinden uygulanmasın diye kenara alınır.
        let parked = unique_name(&with_suffix(&pending, ".askida"));
        let moved = std::fs::rename(&pending, &parked).is_ok();
        Some(report(
            false,
            format!(
                "Bekleyen yedek, önceki yarım işin toparlanamaması yüzünden uygulanmadı ({}). Önce verilerinizi kontrol edin.",
                if moved {
                    format!("yedek \"{}\" olarak saklandı", parked.display())
                } else {
                    "yedek dosyası yerinde duruyor".to_owned()
                }
            ),
            None,
        ))
    } else if pending.is_file() {
        if let Err(error) = rename(&pending, &running) {
            // Çalıştırma işareti konamadı: yedek uygulanmaz (kullanıcının hatırlamadığı bir açılışta
            // uygulanmasın); kaldırılamıyorsa söylenir.
            let removed = std::fs::remove_file(&pending).is_ok();
            let mut message =
                format!("Bekleyen yedek geri yüklenmedi ({error}). Verilerinize dokunulmadı.");
            if removed {
                message.push_str(" Yedeği Ayarlar'dan yeniden geri yükleyebilirsiniz.");
            } else {
                message.push_str(&format!(
                    " Bekleyen dosya silinemedi ({}); elle silmezseniz bir sonraki açılışta yine denenir.",
                    pending.display()
                ));
            }
            Some(report(false, message, None))
        } else {
            let result = restore(dirs, &running);
            // `None`: (yalnızca testte) program kesildi; işaret de kalır.
            if result.is_some() {
                finish_marker(&running);
            }
            result
        }
    } else {
        None
    };
    let combined = match (recovered, result) {
        (None, None) => return None,
        (Some(r), None) | (None, Some(r)) => r,
        (Some(first), Some(mut second)) => {
            second.message = format!("{} {}", first.message, second.message);
            second.ok &= first.ok;
            second.auto_backup = second.auto_backup.or(first.auto_backup);
            second
        }
    };
    if combined.ok {
        crate::diagnostics::info(&combined.message);
    } else {
        crate::diagnostics::error(&combined.message);
    }
    write_report(&dirs.big, &combined);
    Some(combined)
}

/// Çalıştırma işaretini kaldırır; kaldırılamazsa boşaltır (boş işaret "bitti" demektir).
fn finish_marker(running: &Path) {
    if std::fs::remove_file(running).is_err() {
        let _ = std::fs::write(running, b"");
    }
}

/// Hazırlık aşamasında kalmış yan kopyalar (yedek dosyasından yeniden üretilebilir).
fn discard_sides(dirs: &DataDirs) {
    for folder in FOLDERS {
        let _ = remove_any(&with_suffix(&folder_dir(dirs, folder), SIDE_SUFFIX));
    }
    for (_, target) in single_files(dirs) {
        let _ = remove_any(&with_suffix(&target, SIDE_SUFFIX));
    }
}

/// Açılışta yarım kalmış bir geri yüklemeyi (günlük, çalıştırma işareti) ve kalıntı `.onceki`'leri
/// ele alır.
fn recover(dirs: &DataDirs) -> (Option<RestoreReport>, bool) {
    let big = &dirs.big;
    let journal_path = big.join(JOURNAL);
    let running = big.join(RUNNING_RESTORE);
    let mut notes: Vec<String> = Vec::new();
    let mut ok = true;
    let mut auto: Option<PathBuf> = None;
    // Kurtarma tamamlanamadıysa bekleyen yedek uygulanmaz.
    let mut blocked = false;

    if journal_path.is_file() {
        let journal: Option<Journal> = std::fs::read(&journal_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        match journal {
            None => {
                ok = false;
                blocked = true;
                let kept = sorunlu(&journal_path);
                let _ = std::fs::rename(&journal_path, &kept);
                notes.push(format!(
                    "Yarım kalan bir geri yükleme vardı ama günlüğü okunamadı (\"{}\" olarak saklandı). Verilerinizi kontrol edin; \"otomatik-yedekler\" klasöründeki yedekler yardımcı olur.",
                    kept.display()
                ));
            }
            Some(journal) => {
                auto = journal.auto_backup.as_deref().map(PathBuf::from);
                let state = db_marker(big).map(|m| m == journal.marker);
                let committed = state == Ok(true);
                let failures = match &state {
                    // İz okunamadı: ileri mi geri mi bilinmiyor, hiçbir şeye dokunulmaz.
                    Err(e) => vec![format!(
                        "kütüphane dosyası okunamadı ({e}); hiçbir şeye dokunulmadı"
                    )],
                    Ok(true) => roll_forward(&journal.pairs),
                    Ok(false) => rollback(&journal.pairs),
                };
                if failures.is_empty() {
                    if committed {
                        notes.push("Önceki geri yükleme yarıda kesilmişti; yedekteki veriler yerine konup tamamlandı.".to_owned());
                        // Kapsam dışı dosyalar yeni klasörlere taşınır (tekrarlanabilir); eski kopyalar,
                        // içeriği doğrulanmış otomatik yedekte durduğu ve taşınmayan dosya kalmadığı
                        // sürece temizlenir. Aksi halde korunur ve söylenir.
                        // Otomatik yedek gerçekten okunup doğrulanır (dosyanın varlığı yetmez).
                        let backed_up = auto
                            .as_ref()
                            .and_then(|p| super::open_verified(p).ok())
                            .map(|v| v.summary);
                        let mut kept: Vec<String> = Vec::new();
                        let mut removed: Vec<String> = Vec::new();
                        for pair in &journal.pairs {
                            let left = carry_extras(pair);
                            if !pair.old.exists() {
                                continue;
                            }
                            let covered = backed_up
                                .as_ref()
                                .is_some_and(|s| in_auto_backup(dirs, pair, s));
                            if covered && left.is_empty() && remove_any(&pair.old).is_ok() {
                                removed.push(pair.old.display().to_string());
                            } else {
                                kept.push(pair.old.display().to_string());
                                kept.extend(left);
                            }
                        }
                        if !removed.is_empty() {
                            notes.push(format!(
                                "Eski kopyalar otomatik yedekte durduğu için silindi: {}.",
                                removed.join(", ")
                            ));
                        }
                        if !kept.is_empty() {
                            notes.push(format!(
                                "Eski verileriniz silinmedi, şu adlarla duruyor: {}.",
                                kept.join(", ")
                            ));
                        }
                    } else {
                        notes.push("Önceki geri yükleme yarıda kesilmişti; eski verileriniz yerine konup geri alındı, hiçbir şey kaybolmadı.".to_owned());
                    }
                    let _ = std::fs::remove_file(&journal_path);
                    if !committed {
                        if let Some(path) = &auto {
                            // Veriler değişmedi: yedeği gereksiz.
                            let _ = std::fs::remove_file(path);
                            auto = None;
                        }
                    }
                } else {
                    ok = false;
                    blocked = true;
                    let kept = sorunlu(&journal_path);
                    let _ = std::fs::rename(&journal_path, &kept);
                    notes.push(format!(
                        "Önceki geri yükleme yarıda kesilmişti ve toparlanamadı: {}. Veriler kısmen değişmiş olabilir.{}{}",
                        failures.join("; "),
                        {
                            let olds: Vec<String> = journal
                                .pairs
                                .iter()
                                .filter(|p| p.old.exists() && !p.new.exists())
                                .map(|p| p.old.display().to_string())
                                .collect();
                            if olds.is_empty() {
                                String::new()
                            } else {
                                format!(
                                    " Bilinen durum: yedekteki yeni klasörler yerinde, eski klasörleriniz şu adlarla duruyor: {}.",
                                    olds.join(", ")
                                )
                            }
                        },
                        auto.as_ref().map_or(String::new(), |p| format!(
                            " Değişmeden önceki hâliniz şu yedekte: {}.",
                            p.display()
                        ))
                    ));
                }
            }
        }
        // Çalıştırma işareti bu yolda anlamsızdır.
        let _ = std::fs::remove_file(&running);
    } else if let Ok(meta) = std::fs::metadata(&running) {
        if meta.len() > 0 {
            // Günlük yazılmadan kesildi: veriye dokunulmamıştı. Yarım hazırlanmış yan kopyalar
            // yedek dosyasından yeniden üretilebilir; silinir ve söylenir.
            ok = false;
            let _ = std::fs::remove_file(&running);
            discard_sides(dirs);
            notes.push("Önceki geri yükleme yarıda kesilmişti; verilerinize dokunulmamıştı (yarım hazırlanan yan kopyalar silindi; yedek dosyanız yerinde). Yedeği Ayarlar'dan yeniden geri yükleyebilirsiniz.".to_owned());
        } else {
            let _ = std::fs::remove_file(&running);
        }
    }

    // Kalıntı `.onceki`'ler: hedef yoksa geri adlandır; ikisi de varsa dokunma, söyle.
    let mut targets: Vec<PathBuf> = FOLDERS.iter().map(|f| folder_dir(dirs, f)).collect();
    targets.extend(single_files(dirs).into_iter().map(|(_, target)| target));
    for target in targets {
        let old = with_suffix(&target, OLD_SUFFIX);
        if !old.exists() {
            continue;
        }
        if !target.exists() {
            match rename(&old, &target) {
                Ok(()) => notes.push(format!(
                    "\"{}\" kenara alınmış kalmıştı; yerine geri konuldu.",
                    target.display()
                )),
                Err(e) => {
                    ok = false;
                    notes.push(format!(
                        "\"{}\" geri konamadı ({e}); verileriniz bu klasörde duruyor.",
                        old.display()
                    ));
                }
            }
        } else if !notes.iter().any(|n| n.contains(&old.display().to_string()))
            && mark_reported(big, &old)
        {
            // Yalnızca bir kez bildirilir (sonraki açılışlarda susar).
            notes.push(format!(
                "Eski bir geri yüklemeden kalan \"{}\" silinmedi; gerekmiyorsa kendiniz silebilirsiniz.",
                old.display()
            ));
        }
    }
    if notes.is_empty() {
        return (None, blocked);
    }
    (Some(report(ok, notes.join(" "), auto.as_deref())), blocked)
}

/// Kalıntı yolu daha önce bildirildi mi? İlk seferde `true` döner ve yolu kaydeder.
fn mark_reported(big: &Path, path: &Path) -> bool {
    let file = big.join("kalinti-bildirildi.txt");
    let line = path.display().to_string();
    let known = std::fs::read_to_string(&file).unwrap_or_default();
    if known.lines().any(|l| l == line) {
        return false;
    }
    let _ = std::fs::write(&file, format!("{known}{line}\n"));
    true
}

/// Bekleyen yedeği uygular. `None`: (yalnızca testte) program kesildi.
fn restore(dirs: &DataDirs, file: &Path) -> Option<RestoreReport> {
    let mut aside = None;
    match restore_inner(dirs, file, &mut aside) {
        Ok(done) => done,
        Err(error) => {
            // Bozuk kütüphane dosyası kenara alındıysa bu da söylenir (hata yolunda da geçerli).
            let note = aside.map_or(String::new(), |n| format!(" Not: {n}"));
            let untouched = if matches!(error, BackupError::Moved(_)) {
                ""
            } else {
                " Verilerinize dokunulmadı."
            };
            Some(report(
                false,
                format!("Yedek geri yüklenemedi: {error}{untouched}{note}"),
                None,
            ))
        }
    }
}

fn restore_inner(
    dirs: &DataDirs,
    file: &Path,
    aside_note: &mut Option<String>,
) -> Result<Option<RestoreReport>, BackupError> {
    // 1. Yedek baştan sona doğrulanır; hiçbir şey değişmedi.
    let verified = super::open_verified(file)?;
    let mut reader = Reader::open(file)?;
    // 2. Veritabanı açılır (bozuksa kenara alınır; daha yeniyse burada durur).
    let (mut conn, db_note) = open_library(&dirs.big)?;
    aside_note.clone_from(&db_note);
    let aside_text = db_note
        .as_deref()
        .map_or(String::new(), |n| format!(" Not: {n}"));
    let current_marker: Option<i32> = conn
        .pragma_query_value(None, "application_id", |r| r.get(0))
        .ok();
    // 3. Mevcut verinin otomatik yedeği; alınamıyorsa geri yükleme yapılmaz.
    // Okunamazsa durulur: boş yedek alıp sonra her şeyi silmek kullanıcı verisini yok eder.
    let before = injected("err-export")
        .and_then(|()| userdata::export(&conn))
        .map_err(|e| {
            BackupError::Io(format!(
                "Mevcut çalma listeleri ve dinleme geçmişi okunamadığı için ({e}) geri yükleme başlatılmadı."
            ))
        })?;
    let (auto_path, auto_summary) = auto_backup(dirs, &before)
        .map_err(|e| BackupError::Io(format!("Mevcut verinin otomatik yedeği alınamadı ({e}).")))?;
    let untouched = |error: BackupError| -> BackupError {
        let _ = std::fs::remove_file(&auto_path);
        error
    };
    // 4. Yan kopyalar hazırlanır.
    let pairs = match stage_all(dirs, &mut reader) {
        Ok(pairs) => pairs,
        Err(error) => {
            discard_sides(dirs);
            return Err(untouched(error));
        }
    };
    let discard_pairs = |pairs: &[Pair]| {
        for pair in pairs {
            let _ = remove_any(&pair.new);
        }
    };
    if hook("crash-before-journal") == Hook::Crash {
        return Ok(None);
    }
    let mut notes: Vec<String> = db_note.into_iter().collect();
    if let Err(error) = park_leftovers(&pairs, &mut notes) {
        discard_pairs(&pairs);
        return Err(untouched(error));
    }
    // 5. Günlük: bundan sonra kesilirse açılış neyin yapılacağını bilir.
    let marker = fresh_marker(current_marker);
    let journal = Journal {
        marker,
        pairs: pairs.clone(),
        auto_backup: Some(auto_path.display().to_string()),
    };
    let journal_path = dirs.big.join(JOURNAL);
    let written = serde_json::to_vec(&journal)
        .map_err(|e| BackupError::Io(e.to_string()))
        .and_then(|bytes| {
            crate::atomic_file::write(&journal_path, &bytes)
                .and_then(|_| sync_file(&journal_path))
                .map_err(|e| BackupError::Io(format!("Geri yükleme günlüğü yazılamadı: {e}")))
        });
    if let Err(error) = written {
        discard_pairs(&pairs);
        let _ = std::fs::remove_file(&journal_path);
        return Err(untouched(error));
    }
    if hook("crash-after-journal") == Hook::Crash {
        return Ok(None);
    }

    let fail_after_change = |error: BackupError| -> Option<RestoreReport> {
        let failures = rollback(&pairs);
        if failures.is_empty() {
            let _ = std::fs::remove_file(&journal_path);
            let _ = std::fs::remove_file(&auto_path);
            Some(report(
                false,
                format!("Yedek geri yüklenemedi: {error} Değişenler geri alındı. Verilerinize dokunulmadı.{aside_text}"),
                None,
            ))
        } else {
            let kept = sorunlu(&journal_path);
            let _ = std::fs::rename(&journal_path, &kept);
            Some(report(
                false,
                format!(
                    "Yedek geri yüklenemedi ({error}) ve değişenler tam geri alınamadı ({}). Veriler kısmen değişmiş olabilir. Değişmeden önceki hâliniz şu yedekte: {}{aside_text}",
                    failures.join("; "),
                    auto_path.display()
                ),
                Some(&auto_path),
            ))
        }
    };

    // 6. Yan kopyalar yerine geçer.
    for (i, pair) in pairs.iter().enumerate() {
        let swapped =
            swap(pair, i == 0).and_then(|()| if i == 0 { injected("err-swap") } else { Ok(()) });
        match swapped {
            Ok(()) => {}
            Err(BackupError::Corrupt) if hook("crash-mid-swap") == Hook::Crash => return Ok(None),
            Err(error) => return Ok(fail_after_change(error)),
        }
    }
    if hook("crash-after-swaps") == Hook::Crash {
        return Ok(None);
    }
    // 7. Veritabanı tek işlemde değişir.
    let exists = userdata::playlist_exists;
    let imported = injected("err-db")
        .and_then(|()| userdata::import(&mut conn, &verified.data, exists, marker));
    let (imported, unmatched) = match imported {
        Ok(done) => done,
        Err(error) => return Ok(fail_after_change(error)),
    };
    drop(conn);
    if hook("crash-after-db") == Hook::Crash {
        return Ok(None);
    }
    // 8. Veritabanı değiştikten SONRA (geri alma yolunda kapsam dışı dosyalar hep `.onceki`'de
    // kalsın diye) yedek kapsamı dışındaki dosyalar yeni klasörlere taşınır; sonra günlük gider,
    // eskiler temizlenir (silinemeyen ve taşınamayan dosyası olan korunur ve söylenir).
    let mut kept: Vec<String> = pairs.iter().flat_map(carry_extras).collect();
    let _ = std::fs::remove_file(&journal_path);
    for pair in &pairs {
        if kept.iter().any(|k| Path::new(k).starts_with(&pair.old)) {
            continue; // taşınamayan dosyalar var: eski klasör korunur
        }
        if pair.old.exists() && !in_auto_backup(dirs, pair, &auto_summary) {
            kept.push(pair.old.display().to_string()); // tek kopyası bu
            continue;
        }
        if let Err(e) = remove_any(&pair.old) {
            kept.push(format!("{} ({e})", pair.old.display()));
        }
    }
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
            " {} şarkı bu bilgisayarda bulunamadı; çalma listelerinde yerlerinde duruyorlar. Müzik klasörlerinizi ekleyince Lyraska onları kendiliğinden eşleştirir.",
            imported.unmatched
        ));
    }
    for note in notes {
        message.push_str(&format!(" {note}"));
    }
    if !kept.is_empty() {
        message.push_str(&format!(
            " Yedeğin kapsamı dışındaki ya da silinemeyen eski dosyalar korundu: {}.",
            kept.join(", ")
        ));
    }
    let removed = prune_auto(&dirs.big.join(AUTO_DIR), Some(&auto_path));
    if removed > 0 {
        message.push_str(&format!(
            " {removed} eski otomatik yedek silindi (en çok {AUTO_KEEP} yedek ve 2 GB tutulur)."
        ));
    }
    Ok(Some(RestoreReport {
        ok: true,
        message,
        playlists: imported.playlists,
        unmatched: imported.unmatched,
        auto_backup: Some(auto_path.display().to_string()),
    }))
}
