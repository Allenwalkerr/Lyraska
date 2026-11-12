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

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use super::container::{Reader, FOLDERS, SETTINGS_ENTRY};
use super::userdata::{self, UserData};
use super::{
    folder_dir, list_files, sync_dir, sync_file, unix_now, BackupError, RestoreReport, AUTO_DIR,
    AUTO_KEEP, FILE_EXTENSION, PENDING_RESTORE, REPORT_FILE, RUNNING_RESTORE,
};
use crate::data_dirs::DataDirs;

/// Yarım kalan geri yüklemenin günlüğü (büyük veri klasöründe).
const JOURNAL: &str = "geri-yukleme-gunlugu.json";
/// Otomatik yedeklerin toplam boyutunun sınırı: aşılırsa en eskiler silinir (en yenisi hariç).
const AUTO_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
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
            for suffix in ["", "-wal", "-shm"] {
                let from = with_suffix(&path, suffix);
                if from.exists() {
                    std::fs::rename(&from, with_suffix(&aside, suffix)).map_err(|e| {
                        BackupError::Io(format!("Bozuk kütüphane dosyası kenara alınamadı: {e}"))
                    })?;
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

/// Veritabanındaki geri yükleme izi (yoksa ya da okunamıyorsa `None`).
fn db_marker(big: &Path) -> Option<i32> {
    let conn = Connection::open_with_flags(
        big.join("library.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .ok()?;
    conn.pragma_query_value(None, "application_id", |r| r.get(0))
        .ok()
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

fn empty_data() -> UserData {
    UserData {
        version: userdata::DATA_VERSION,
        ..UserData::default()
    }
}

fn auto_backup(dirs: &DataDirs, data: &UserData) -> Result<PathBuf, BackupError> {
    let (y, m, d, hh, mm, ss) = super::civil(unix_now());
    let dir = dirs.big.join(AUTO_DIR);
    let mut dest = dir.join(format!(
        "Lyraska-otomatik-yedek-{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}{ss:02}.{FILE_EXTENSION}"
    ));
    let mut n = 1;
    while dest.exists() {
        dest = dir.join(format!(
            "Lyraska-otomatik-yedek-{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}{ss:02}-{n}.{FILE_EXTENSION}"
        ));
        n += 1;
    }
    super::create(&dest, dirs, data)?;
    Ok(dest)
}

/// En yeni [`AUTO_KEEP`] otomatik yedek kalır; toplam boyut sınırı aşılırsa en eskiler de gider
/// (en yenisi hariç). Silinenlerin sayısı döner.
pub(crate) fn prune_auto(dir: &Path) -> usize {
    prune_auto_with(dir, AUTO_MAX_BYTES)
}

pub(crate) fn prune_auto_with(dir: &Path, max_bytes: u64) -> usize {
    let Ok(read) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(PathBuf, u64)> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == FILE_EXTENSION))
        .map(|p| {
            let size = std::fs::metadata(&p).map_or(0, |m| m.len());
            (p, size)
        })
        .collect();
    files.sort();
    let mut removed = 0;
    while files.len() > 1 {
        let total: u64 = files.iter().map(|f| f.1).sum();
        if files.len() <= AUTO_KEEP && total <= max_bytes {
            break;
        }
        let (oldest, _) = files.remove(0);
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
    match serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(backup) {
        Ok(mut map) => {
            map.insert("visualSafe".to_owned(), serde_json::Value::Bool(true));
            serde_json::to_vec(&map).unwrap_or_else(|_| backup.to_vec())
        }
        Err(_) => backup.to_vec(),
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
    if let Some(bytes) = reader.read_named(SETTINGS_ENTRY)? {
        let target = dirs.roaming.join("settings.json");
        let new = with_suffix(&target, SIDE_SUFFIX);
        remove_any(&new).map_err(io)?;
        std::fs::create_dir_all(&dirs.roaming).map_err(io)?;
        write_synced(&new, &merge_settings(&bytes, &target)).map_err(io)?;
        pairs.push(Pair {
            old: with_suffix(&target, OLD_SUFFIX),
            had_old: target.exists(),
            target,
            new,
        });
    }
    Ok(pairs)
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
            std::fs::rename(&pair.old, &parked).map_err(|e| {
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
        std::fs::rename(&pair.target, &pair.old)
            .map_err(|e| io("Eski veri kenara alınamadı", e))?;
    }
    if first && hook("crash-mid-swap") == Hook::Crash {
        return Err(BackupError::Corrupt); // çağıran `crash` işaretiyle ayırır
    }
    std::fs::rename(&pair.new, &pair.target)
        .map_err(|e| io("Yedekteki veri yerine konamadı", e))?;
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

/// Değişimi geri alır. Başarısız olan adımlar listelenir.
fn rollback(pairs: &[Pair]) -> Vec<String> {
    let mut failures = Vec::new();
    for pair in pairs {
        let step = (|| -> std::io::Result<()> {
            if pair.had_old {
                if pair.old.exists() {
                    // Değişim yapılmıştı: yedekten gelen kopya kalkar, eskisi döner.
                    if hook("err-rollback") == Hook::Error {
                        return Err(std::io::Error::other("deneme hatası (err-rollback)"));
                    }
                    remove_any(&pair.target)?;
                    std::fs::rename(&pair.old, &pair.target)?;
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

/// Veritabanı değişmişse yarım kalan değişimi tamamlar (yan kopya henüz yerine konmadıysa konur).
fn roll_forward(pairs: &[Pair]) -> Vec<String> {
    let mut failures = Vec::new();
    for pair in pairs {
        if !pair.target.exists() && pair.new.exists() {
            if let Err(e) = std::fs::rename(&pair.new, &pair.target) {
                failures.push(format!("{}: {e}", pair.target.display()));
            }
        }
    }
    failures
}

// ---- Sonuç dosyası ----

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
    let recovered = recover(dirs);
    let pending = dirs.big.join(PENDING_RESTORE);
    let running = dirs.big.join(RUNNING_RESTORE);
    let result = if pending.is_file() {
        if let Err(error) = std::fs::rename(&pending, &running) {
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
    let _ = remove_any(&with_suffix(
        &dirs.roaming.join("settings.json"),
        SIDE_SUFFIX,
    ));
}

/// Açılışta yarım kalmış bir geri yüklemeyi (günlük, çalıştırma işareti) ve kalıntı `.onceki`'leri
/// ele alır.
fn recover(dirs: &DataDirs) -> Option<RestoreReport> {
    let big = &dirs.big;
    let journal_path = big.join(JOURNAL);
    let running = big.join(RUNNING_RESTORE);
    let mut notes: Vec<String> = Vec::new();
    let mut ok = true;
    let mut auto: Option<PathBuf> = None;

    if journal_path.is_file() {
        let journal: Option<Journal> = std::fs::read(&journal_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        match journal {
            None => {
                ok = false;
                let kept = with_suffix(&journal_path, ".sorunlu");
                let _ = std::fs::rename(&journal_path, &kept);
                notes.push(format!(
                    "Yarım kalan bir geri yükleme vardı ama günlüğü okunamadı (\"{}\" olarak saklandı). Verilerinizi kontrol edin; \"otomatik-yedekler\" klasöründeki yedekler yardımcı olur.",
                    kept.display()
                ));
            }
            Some(journal) => {
                auto = journal.auto_backup.as_deref().map(PathBuf::from);
                let committed = db_marker(big) == Some(journal.marker);
                let failures = if committed {
                    roll_forward(&journal.pairs)
                } else {
                    rollback(&journal.pairs)
                };
                if failures.is_empty() {
                    let kept: Vec<String> = journal
                        .pairs
                        .iter()
                        .filter(|p| committed && p.old.exists())
                        .map(|p| p.old.display().to_string())
                        .collect();
                    if committed {
                        notes.push("Önceki geri yükleme yarıda kesilmişti; yedekteki veriler yerine konup tamamlandı.".to_owned());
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
                    let kept = with_suffix(&journal_path, ".sorunlu");
                    let _ = std::fs::rename(&journal_path, &kept);
                    notes.push(format!(
                        "Önceki geri yükleme yarıda kesilmişti ve toparlanamadı: {}. Veriler kısmen değişmiş olabilir.{}",
                        failures.join("; "),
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
    targets.push(dirs.roaming.join("settings.json"));
    for target in targets {
        let old = with_suffix(&target, OLD_SUFFIX);
        if !old.exists() {
            continue;
        }
        if !target.exists() {
            match std::fs::rename(&old, &target) {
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
        } else if !notes.iter().any(|n| n.contains(&old.display().to_string())) {
            notes.push(format!(
                "Eski bir geri yüklemeden kalan \"{}\" silinmedi; gerekmiyorsa kendiniz silebilirsiniz.",
                old.display()
            ));
        }
    }
    if notes.is_empty() {
        return None;
    }
    Some(report(ok, notes.join(" "), auto.as_deref()))
}

/// Bekleyen yedeği uygular. `None`: (yalnızca testte) program kesildi.
fn restore(dirs: &DataDirs, file: &Path) -> Option<RestoreReport> {
    match restore_inner(dirs, file) {
        Ok(done) => done,
        Err(error) => Some(report(
            false,
            format!("Yedek geri yüklenemedi: {error} Verilerinize dokunulmadı."),
            None,
        )),
    }
}

fn restore_inner(dirs: &DataDirs, file: &Path) -> Result<Option<RestoreReport>, BackupError> {
    // 1. Yedek baştan sona doğrulanır; hiçbir şey değişmedi.
    let verified = super::open_verified(file)?;
    let mut reader = Reader::open(file)?;
    // 2. Veritabanı açılır (bozuksa kenara alınır; daha yeniyse burada durur).
    let (mut conn, db_note) = open_library(&dirs.big)?;
    let current_marker: Option<i32> = conn
        .pragma_query_value(None, "application_id", |r| r.get(0))
        .ok();
    // 3. Mevcut verinin otomatik yedeği; alınamıyorsa geri yükleme yapılmaz.
    let before = userdata::export(&conn).unwrap_or_else(|_| empty_data());
    let auto_path = auto_backup(dirs, &before)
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
                format!("Yedek geri yüklenemedi: {error} Değişenler geri alındı. Verilerinize dokunulmadı."),
                None,
            ))
        } else {
            let kept = with_suffix(&journal_path, ".sorunlu");
            let _ = std::fs::rename(&journal_path, &kept);
            Some(report(
                false,
                format!(
                    "Yedek geri yüklenemedi ({error}) ve değişenler tam geri alınamadı ({}). Veriler kısmen değişmiş olabilir. Değişmeden önceki hâliniz şu yedekte: {}",
                    failures.join("; "),
                    auto_path.display()
                ),
                Some(&auto_path),
            ))
        }
    };

    // 6. Yan kopyalar yerine geçer.
    let mut carried: Vec<String> = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let swapped =
            swap(pair, i == 0).and_then(|()| if i == 0 { injected("err-swap") } else { Ok(()) });
        match swapped {
            Ok(()) => {}
            Err(BackupError::Corrupt) if hook("crash-mid-swap") == Hook::Crash => return Ok(None),
            Err(error) => return Ok(fail_after_change(error)),
        }
        carried.extend(carry_extras(pair));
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
    // 8. Bitti: günlük gider, eskiler temizlenir (silinemeyen söylenir, kapsam dışı dosya taşınamayan korunur).
    let _ = std::fs::remove_file(&journal_path);
    let mut kept: Vec<String> = carried;
    for pair in &pairs {
        if kept.iter().any(|k| Path::new(k).starts_with(&pair.old)) {
            continue; // taşınamayan dosyalar var: eski klasör korunur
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
    let removed = prune_auto(&dirs.big.join(AUTO_DIR));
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
