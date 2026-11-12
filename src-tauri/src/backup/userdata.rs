//! Veritabanındaki yeniden üretilemeyen kullanıcı verisi: çalma listeleri ve dinleme geçmişi.
//! (Şarkılar, analizler, söz emisyonları yeniden üretilir; yedeğe girmez.)
//!
//! Veri SQLite dosyası olarak değil, kendi JSON biçimiyle yedeklenir: şema sürümünden bağımsız,
//! elle denetlenebilir, yalnızca bu tablolar. Okuma tek bir okuma işleminde yapılır (çalışırken
//! yazılan veriyle yarışmaz: tutarlı anlık görüntü).
//!
//! Şarkı yolları başka bilgisayarda değişebilir. Bu yüzden her yolun yanında etiket bilgisi
//! (sanatçı, ad, albüm, süre) durur ve geri yüklerken [`playlist_file::resolve`] ile (`.m3u8` içe
//! aktarmanın aynı kuralları) bu bilgisayardaki şarkıya eşlenir. Eşlenemeyen yol **özgün haliyle
//! kalır** (kaybolmaz) ve `eslesmeyenler.json`'a yazılır; kütüphane sonradan taranınca
//! [`rematch`] onları yeniden dener ve şarkının sözünü ve kapağını yeni yola taşır.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::BackupError;
use crate::library::covers;
use crate::library::playlist_file::{self, FileEntry, LibraryEntry, Match};
use crate::library::user_lyrics::LYRICS_DIR;

/// `veri/kullanici.json`'ın biçim sürümü.
pub const DATA_VERSION: u32 = 1;
/// Eşlenemeyenlerin listesi (büyük veri klasöründe).
pub const PENDING_FILE: &str = "eslesmeyenler.json";
/// Yedekte en çok çalma listesi / listedeki şarkı / dinleme kaydı: bozuk ya da elle şişirilmiş
/// yedek veritabanını doldurmasın.
const MAX_PLAYLISTS: usize = 100_000;
const MAX_ENTRIES: usize = 5_000_000;
const MAX_PLAYS: usize = 10_000_000;
const MAX_NAME_CHARS: usize = 500;
const MAX_PENDING: usize = 500_000;

/// Şarkının yolu ve etiket özeti (başka bilgisayarda eşlemek için).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackRef {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<f64>,
}

impl TrackRef {
    fn file_entry(&self) -> FileEntry {
        FileEntry {
            path: self.path.clone(),
            duration_secs: self.duration_secs,
            artist: self.artist.clone(),
            title: self.title.clone(),
            album: self.album.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaylistData {
    pub id: i64,
    pub name: String,
    pub created: i64,
    pub modified: i64,
    pub entries: Vec<TrackRef>,
}

/// `play_tracks` satırı: kimlik ve şarkı.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayTrackData {
    pub id: i64,
    #[serde(flatten)]
    pub track: TrackRef,
}

/// `plays` satırı (küçük tamsayılar; yüz binlerce kayıt için dizi olarak yazılır):
/// kimlik, şarkı, önceki şarkı, başlangıç, saat farkı, süre, duyulan, bitiş nedeni, başlangıç
/// nedeni, kaynak, sarıldı mı, geri bildirim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayRow(
    pub i64,
    pub i64,
    pub Option<i64>,
    pub i64,
    pub i64,
    pub Option<i64>,
    pub i64,
    pub i64,
    pub i64,
    pub Option<i64>,
    pub i64,
    pub Option<i64>,
);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserData {
    pub version: u32,
    pub playlists: Vec<PlaylistData>,
    /// `playlists` tablosunun kimlik sayacı (silinen listenin kimliği yeniden kullanılmasın: kapak
    /// dosyası kimlikle anılır).
    pub playlist_seq: Option<i64>,
    pub play_tracks: Vec<PlayTrackData>,
    pub plays: Vec<PlayRow>,
}

/// Geri yüklemenin veritabanı sonucu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imported {
    pub playlists: u32,
    pub playlist_tracks: u32,
    pub plays: u32,
    /// Bu bilgisayarda bulunamayan, özgün yoluyla kalan şarkılar (yollar bazında).
    pub unmatched: u32,
}

/// Veritabanından kullanıcı verisini tek okuma işleminde okur.
pub fn export(conn: &Connection) -> Result<UserData, BackupError> {
    let tx = conn.unchecked_transaction().map_err(db)?;
    let mut data = UserData {
        version: DATA_VERSION,
        ..UserData::default()
    };
    {
        let mut lists = tx
            .prepare("SELECT id, name, created, modified FROM playlists ORDER BY id")
            .map_err(db)?;
        let mut entries = tx
            .prepare(
                "SELECT e.path, t.artist, t.title, t.album, t.duration_secs
                 FROM playlist_entries e LEFT JOIN tracks t ON t.path = e.path
                 WHERE e.playlist_id = ?1 ORDER BY e.position",
            )
            .map_err(db)?;
        let rows = lists
            .query_map([], |r| {
                Ok(PlaylistData {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created: r.get(2)?,
                    modified: r.get(3)?,
                    entries: Vec::new(),
                })
            })
            .map_err(db)?;
        for list in rows {
            let mut list = list.map_err(db)?;
            list.entries = entries
                .query_map([list.id], |r| {
                    Ok(TrackRef {
                        path: r.get(0)?,
                        artist: r.get(1)?,
                        title: r.get(2)?,
                        album: r.get(3)?,
                        duration_secs: r.get(4)?,
                    })
                })
                .map_err(db)?
                .collect::<Result<_, _>>()
                .map_err(db)?;
            data.playlists.push(list);
        }
    }
    data.playlist_seq = tx
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'playlists'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db)?;
    {
        // Etiketler `tracks`'ten (yalnızca kütüphanede o an bulunan şarkılar için).
        let mut stmt = tx
            .prepare(
                "SELECT p.id, p.path, t.artist, t.title, t.album, t.duration_secs
                 FROM play_tracks p LEFT JOIN tracks t ON t.path = p.path ORDER BY p.id",
            )
            .map_err(db)?;
        data.play_tracks = stmt
            .query_map([], |r| {
                Ok(PlayTrackData {
                    id: r.get(0)?,
                    track: TrackRef {
                        path: r.get(1)?,
                        artist: r.get(2)?,
                        title: r.get(3)?,
                        album: r.get(4)?,
                        duration_secs: r.get(5)?,
                    },
                })
            })
            .map_err(db)?
            .collect::<Result<_, _>>()
            .map_err(db)?;
    }
    {
        let mut stmt = tx
            .prepare(
                "SELECT id, track, prev_track, started_at, tz_offset, duration_ms, heard_ms,
                        end_reason, start_reason, source, sought, feedback
                 FROM plays ORDER BY id",
            )
            .map_err(db)?;
        data.plays = stmt
            .query_map([], |r| {
                Ok(PlayRow(
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                ))
            })
            .map_err(db)?
            .collect::<Result<_, _>>()
            .map_err(db)?;
    }
    tx.finish().map_err(db)?;
    Ok(data)
}

fn db(error: rusqlite::Error) -> BackupError {
    BackupError::Database(error.to_string())
}

/// Yedeğin kendi içinde tutarlı olduğunu denetler (içe aktarmadan önce).
pub fn validate(data: &UserData) -> Result<(), BackupError> {
    let bad = |what: &str| BackupError::Invalid(format!("Yedekteki veri bozuk: {what}"));
    if data.version == 0 || data.version > DATA_VERSION {
        return Err(if data.version > DATA_VERSION {
            BackupError::Newer("daha yeni bir Lyraska sürümü".to_owned())
        } else {
            bad("sürüm yok")
        });
    }
    if data.playlists.len() > MAX_PLAYLISTS || data.plays.len() > MAX_PLAYS {
        return Err(BackupError::TooLarge);
    }
    let mut ids = HashSet::new();
    let mut entries = 0usize;
    for list in &data.playlists {
        if list.id <= 0 || !ids.insert(list.id) {
            return Err(bad("çalma listesi kimliği"));
        }
        if list.name.trim().is_empty() || list.name.chars().count() > MAX_NAME_CHARS {
            return Err(bad("çalma listesi adı"));
        }
        entries += list.entries.len();
        if entries > MAX_ENTRIES {
            return Err(BackupError::TooLarge);
        }
        if list.entries.iter().any(|e| e.path.is_empty()) {
            return Err(bad("boş şarkı yolu"));
        }
    }
    let mut track_ids = HashSet::new();
    for track in &data.play_tracks {
        if track.id <= 0 || track.track.path.is_empty() || !track_ids.insert(track.id) {
            return Err(bad("dinleme geçmişindeki şarkı"));
        }
    }
    let mut play_ids = HashSet::new();
    for play in &data.plays {
        if !track_ids.contains(&play.1)
            || play.2.is_some_and(|prev| !track_ids.contains(&prev))
            || !play_ids.insert(play.0)
        {
            return Err(bad("dinleme kaydı"));
        }
    }
    Ok(())
}

/// Veritabanındaki kullanıcı verisini yedekteki ile **değiştirir** (tek işlemde: yarım kalmaz).
/// Şarkı yolları bu bilgisayarın kütüphanesine eşlenir; eşlenemeyenler özgün yoluyla kalır.
/// Eşlenemeyenlerin listesi [`Imported`] ile birlikte döner.
pub fn import(
    conn: &mut Connection,
    data: &UserData,
    exists: impl Fn(&str) -> bool,
    marker: i32,
) -> Result<(Imported, Vec<TrackRef>), BackupError> {
    validate(data)?;
    let library = library_entries(conn)?;

    // Bütün yolları tek seferde eşle: listelerdeki şarkılar, sonra dinleme geçmişindekiler.
    let mut flat: Vec<FileEntry> = Vec::new();
    for list in &data.playlists {
        flat.extend(list.entries.iter().map(TrackRef::file_entry));
    }
    flat.extend(data.play_tracks.iter().map(|t| t.track.file_entry()));
    let found = playlist_file::resolve(&flat, &library, exists);

    let mut unmatched: Vec<TrackRef> = Vec::new();
    let mut seen_unmatched = HashSet::new();
    let mut note_unmatched = |source: &TrackRef, result: &(String, Match)| {
        if result.1 == Match::Missing && seen_unmatched.insert(source.path.clone()) {
            unmatched.push(source.clone());
        }
    };

    let tx = conn.transaction().map_err(db)?;
    tx.execute("DELETE FROM plays", []).map_err(db)?;
    tx.execute("DELETE FROM play_tracks", []).map_err(db)?;
    tx.execute("DELETE FROM playlist_entries", []).map_err(db)?;
    tx.execute("DELETE FROM playlists", []).map_err(db)?;

    let mut report = Imported::default();
    let mut at = 0usize;
    for list in &data.playlists {
        tx.execute(
            "INSERT INTO playlists (id, name, created, modified) VALUES (?1, ?2, ?3, ?4)",
            params![list.id, list.name.trim(), list.created, list.modified],
        )
        .map_err(db)?;
        let mut insert = tx
            .prepare_cached(
                "INSERT INTO playlist_entries (playlist_id, position, path) VALUES (?1, ?2, ?3)",
            )
            .map_err(db)?;
        for (position, entry) in list.entries.iter().enumerate() {
            let result = &found[at];
            at += 1;
            note_unmatched(entry, result);
            insert
                .execute(params![list.id, position as i64, result.0])
                .map_err(db)?;
        }
        report.playlists += 1;
        report.playlist_tracks += list.entries.len() as u32;
    }
    // Sayaç: silinen listenin kimliği yeniden kullanılmasın (kapak dosyaları kimlikle anılır).
    let seq = data
        .playlist_seq
        .unwrap_or(0)
        .max(data.playlists.iter().map(|l| l.id).max().unwrap_or(0));
    if seq > 0 {
        let updated = tx
            .execute(
                "UPDATE sqlite_sequence SET seq = MAX(seq, ?1) WHERE name = 'playlists'",
                [seq],
            )
            .map_err(db)?;
        if updated == 0 {
            tx.execute(
                "INSERT INTO sqlite_sequence (name, seq) VALUES ('playlists', ?1)",
                [seq],
            )
            .map_err(db)?;
        }
    }

    // Dinleme geçmişi: eşlenince iki eski şarkı aynı yola düşerse tek kayıtta birleşir.
    let mut canonical: HashMap<String, i64> = HashMap::new();
    let mut remap: HashMap<i64, i64> = HashMap::new();
    for track in &data.play_tracks {
        let result = &found[at];
        at += 1;
        note_unmatched(&track.track, result);
        match canonical.get(&result.0) {
            Some(&id) => {
                remap.insert(track.id, id);
            }
            None => {
                tx.execute(
                    "INSERT INTO play_tracks (id, path) VALUES (?1, ?2)",
                    params![track.id, result.0],
                )
                .map_err(db)?;
                canonical.insert(result.0.clone(), track.id);
                remap.insert(track.id, track.id);
            }
        }
    }
    {
        let mut insert = tx
            .prepare_cached(
                "INSERT INTO plays (id, track, prev_track, started_at, tz_offset, duration_ms,
                                    heard_ms, end_reason, start_reason, source, sought, feedback)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )
            .map_err(db)?;
        for p in &data.plays {
            let track = remap.get(&p.1).copied().ok_or(BackupError::Corrupt)?;
            let prev = p.2.and_then(|prev| remap.get(&prev).copied());
            insert
                .execute(params![
                    p.0, track, prev, p.3, p.4, p.5, p.6, p.7, p.8, p.9, p.10, p.11
                ])
                .map_err(db)?;
            report.plays += 1;
        }
    }
    // Geri yüklemenin bu veritabanına işlendiğinin izi (SQLite başlığındaki `application_id`; işlemle
    // birlikte yazılır). Açılışta yarım kalmış geri yükleme, veritabanının değişip değişmediğini
    // buradan anlar ([`super::restore`]).
    tx.pragma_update(None, "application_id", marker)
        .map_err(db)?;
    tx.commit().map_err(db)?;
    report.unmatched = unmatched.len() as u32;
    Ok((report, unmatched))
}

fn library_entries(conn: &Connection) -> Result<Vec<LibraryEntry>, BackupError> {
    let mut stmt = conn
        .prepare("SELECT path, artist, title, album, duration_secs FROM tracks")
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LibraryEntry {
                path: r.get(0)?,
                artist: r.get(1)?,
                title: r.get(2)?,
                album: r.get(3)?,
                duration_secs: r.get(4)?,
            })
        })
        .map_err(db)?
        .collect::<Result<_, _>>()
        .map_err(db)?;
    Ok(rows)
}

/// Eşlenemeyenlerin listesi.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Pending {
    tracks: Vec<TrackRef>,
}

fn read_pending(big: &Path) -> Pending {
    std::fs::read(big.join(PENDING_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_pending(big: &Path, pending: &Pending) -> std::io::Result<()> {
    let path = big.join(PENDING_FILE);
    if pending.tracks.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let bytes = serde_json::to_vec(pending).map_err(std::io::Error::other)?;
    crate::atomic_file::write(&path, &bytes)
}

/// Eşlenemeyen şarkıları kaydeder (geri yüklemeden sonra). Listede zaten olanlara eklenir.
pub fn save_pending(big: &Path, tracks: Vec<TrackRef>) -> std::io::Result<()> {
    let mut pending = read_pending(big);
    let known: HashSet<String> = pending.tracks.iter().map(|t| t.path.clone()).collect();
    pending
        .tracks
        .extend(tracks.into_iter().filter(|t| !known.contains(&t.path)));
    pending.tracks.truncate(MAX_PENDING);
    write_pending(big, &pending)
}

/// Eşlenemeyen şarkı var mı (ucuz denetim: kütüphane taramasından sonra her seferinde sorulur).
pub fn has_pending(big: &Path) -> bool {
    big.join(PENDING_FILE).is_file()
}

/// Geri yüklemede bulunamayan şarkıları kütüphanede yeniden arar; bulunanların yolu çalma
/// listelerinde ve dinleme geçmişinde güncellenir, sözü ve kapağı yeni yola taşınır. Yeniden
/// eşlenen şarkı sayısını döndürür.
pub fn rematch(
    conn: &Connection,
    big: &Path,
    exists: impl Fn(&str) -> bool,
) -> Result<u32, BackupError> {
    let mut pending = read_pending(big);
    if pending.tracks.is_empty() {
        let _ = write_pending(big, &pending);
        return Ok(0);
    }
    let library = library_entries(conn)?;
    let entries: Vec<FileEntry> = pending.tracks.iter().map(TrackRef::file_entry).collect();
    let found = playlist_file::resolve(&entries, &library, exists);

    let mut moved: Vec<(String, String)> = Vec::new();
    let mut still: Vec<TrackRef> = Vec::new();
    let tx = conn.unchecked_transaction().map_err(db)?;
    for (track, (new_path, how)) in pending.tracks.drain(..).zip(found) {
        if how == Match::Missing {
            still.push(track);
            continue;
        }
        if new_path != track.path {
            tx.execute(
                "UPDATE playlist_entries SET path = ?2 WHERE path = ?1",
                params![track.path, new_path],
            )
            .map_err(db)?;
            repoint_plays(&tx, &track.path, &new_path)?;
            moved.push((track.path, new_path));
        }
    }
    tx.commit().map_err(db)?;
    pending.tracks = still;
    write_pending(big, &pending).map_err(|e| BackupError::Io(e.to_string()))?;
    for (old, new) in &moved {
        move_track_files(big, old, new);
    }
    Ok(moved.len() as u32)
}

/// Dinleme geçmişindeki `old` şarkısını `new` yoluna taşır (zaten `new` varsa kayıtlar birleşir).
fn repoint_plays(tx: &rusqlite::Transaction<'_>, old: &str, new: &str) -> Result<(), BackupError> {
    let old_id: Option<i64> = tx
        .query_row("SELECT id FROM play_tracks WHERE path = ?1", [old], |r| {
            r.get(0)
        })
        .optional()
        .map_err(db)?;
    let Some(old_id) = old_id else {
        return Ok(());
    };
    let new_id: Option<i64> = tx
        .query_row("SELECT id FROM play_tracks WHERE path = ?1", [new], |r| {
            r.get(0)
        })
        .optional()
        .map_err(db)?;
    match new_id {
        Some(new_id) if new_id != old_id => {
            tx.execute(
                "UPDATE plays SET track = ?2 WHERE track = ?1",
                params![old_id, new_id],
            )
            .map_err(db)?;
            tx.execute(
                "UPDATE plays SET prev_track = ?2 WHERE prev_track = ?1",
                params![old_id, new_id],
            )
            .map_err(db)?;
            tx.execute("DELETE FROM play_tracks WHERE id = ?1", [old_id])
                .map_err(db)?;
        }
        _ => {
            tx.execute(
                "UPDATE play_tracks SET path = ?2 WHERE id = ?1",
                params![old_id, new],
            )
            .map_err(db)?;
        }
    }
    Ok(())
}

/// Şarkının sözü ve kapağı yolunun özetiyle adlanır: yeni yolun özetine taşınır. Yeni yolda zaten
/// bir dosya varsa ona dokunulmaz (kullanıcının sonradan yaptığı kaybolmaz).
fn move_track_files(big: &Path, old: &str, new: &str) {
    let (old_stem, new_stem) = (covers::track_stem(old), covers::track_stem(new));
    if old_stem == new_stem {
        return;
    }
    let lyrics = big.join(LYRICS_DIR);
    move_if_free(
        &lyrics.join(format!("{old_stem}.lrc")),
        &lyrics.join(format!("{new_stem}.lrc")),
    );
    let covers_dir = big.join(covers::COVERS_DIR);
    // Yeni yolun herhangi bir kapağı varsa eskisi taşınmaz.
    let has_new = covers::EXTENSIONS
        .iter()
        .any(|ext| covers_dir.join(format!("{new_stem}.{ext}")).exists());
    if has_new {
        return;
    }
    for ext in covers::EXTENSIONS {
        move_if_free(
            &covers_dir.join(format!("{old_stem}.{ext}")),
            &covers_dir.join(format!("{new_stem}.{ext}")),
        );
    }
}

fn move_if_free(from: &Path, to: &Path) {
    if from.is_file() && !to.exists() {
        let _ = std::fs::rename(from, to);
    }
}

/// Yedekten gelen yol bu bilgisayarın diskinde var mı. Ağ yolları (`\\sunucu\…`, `//sunucu/…`,
/// `\\?\UNC\…`, `\??\UNC\…`) hiç denenmez: Windows sunucuya bağlanır (parola özeti gider), erişilemeyen sunucu
/// saniyelerce bekletir ve programın tek ağ isteği sözü internette aramadır
/// ([`playlist_file::on_disk`]; `.m3u8` içe aktarmayla aynı kural).
pub fn playlist_exists(path: &str) -> bool {
    playlist_file::on_disk(path)
}

/// Eşlenemeyen şarkıların yolları (varlık denetimi kilit dışında yapılsın diye).
pub fn pending_paths(big: &Path) -> Vec<String> {
    read_pending(big)
        .tracks
        .into_iter()
        .map(|t| t.path)
        .collect()
}

/// Eşlenemeyenlerin dosya yolu (testler ve belgeler için).
pub fn pending_path(big: &Path) -> PathBuf {
    big.join(PENDING_FILE)
}
