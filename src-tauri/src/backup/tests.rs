use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sha2::{Digest, Sha256};

use super::container::{Reader, Writer, CROSSFADE_TEST_ENTRY, SETTINGS_ENTRY, USER_DATA_ENTRY};
use super::userdata::{self, UserData};
use super::*;
use crate::audio::crossfade_abx::RESULTS_FILE_NAME;
use crate::audio::test_util::temp_path;
use crate::library::covers;

/// Kör geçiş testinin sonuç dosyası (`populated`): bayt bayt korunmalı (sondaki boşluk dahil).
pub(super) const CROSSFADE_RESULTS: &[u8] =
    "{\"version\":1,\"records\":[{\"not\":\"çift 1\"}]}\n  ".as_bytes();

pub(super) fn dirs(name: &str) -> DataDirs {
    let root = temp_path(name);
    let roaming = root.join("roaming");
    let big = root.join("big");
    fs::create_dir_all(&roaming).unwrap();
    fs::create_dir_all(&big).unwrap();
    DataDirs { roaming, big }
}

pub(super) fn open(dirs: &DataDirs) -> Connection {
    let mut conn = Connection::open(dirs.big.join("library.sqlite3")).unwrap();
    crate::storage::migrate(&mut conn).unwrap();
    conn
}

fn add_track(conn: &Connection, path: &str, artist: &str, title: &str, secs: f64) {
    conn.execute(
        "INSERT OR IGNORE INTO folders (id, path) VALUES (1, 'M')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO tracks (folder_id, path, file_name, title, artist, album, duration_secs,
                             codec, sample_rate, channels, file_size, modified, sort_key, search)
         VALUES (1, ?1, ?2, ?3, ?4, 'Albüm', ?5, 'flac', 44100, 2, 1, 1, ?2, ?2)",
        rusqlite::params![
            path,
            path.rsplit(['/', '\\']).next().unwrap(),
            title,
            artist,
            secs
        ],
    )
    .unwrap();
}

pub(super) fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// Kullanıcı verisi dolu bir veri klasörü çifti.
pub(super) fn populated(name: &str) -> DataDirs {
    let d = dirs(name);
    let conn = open(&d);
    add_track(&conn, "/m/a.flac", "Sanatçı", "Bir", 200.0);
    add_track(&conn, "/m/b.flac", "Sanatçı", "İki", 180.0);
    conn.execute_batch(
        "INSERT INTO playlists (id, name, created, modified) VALUES (3, 'Yolculuk', 10, 20);
         INSERT INTO playlists (id, name, created, modified) VALUES (7, 'Sabah', 11, 21);
         INSERT INTO playlist_entries VALUES (3, 0, '/m/b.flac');
         INSERT INTO playlist_entries VALUES (3, 1, '/m/a.flac');
         INSERT INTO playlist_entries VALUES (3, 2, '/m/a.flac');
         INSERT INTO playlist_entries VALUES (3, 3, '/yok/uc.flac');
         INSERT INTO playlist_entries VALUES (7, 0, '/m/a.flac');
         INSERT INTO play_tracks (id, path) VALUES (1, '/m/a.flac');
         INSERT INTO play_tracks (id, path) VALUES (2, '/m/b.flac');
         INSERT INTO plays (id, track, prev_track, started_at, tz_offset, duration_ms, heard_ms,
                            end_reason, start_reason, source, sought, feedback)
         VALUES (1, 1, NULL, 1000, 180, 200000, 200000, 1, 1, 1, 0, 1);
         INSERT INTO plays (id, track, prev_track, started_at, tz_offset, duration_ms, heard_ms,
                            end_reason, start_reason, source, sought, feedback)
         VALUES (2, 2, 1, 1300, 180, 180000, 30000, 2, 2, NULL, 1, -1);
         INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters, onset) VALUES ('/m/a.flac', 1, 1, 1, 1, x'00', x'00', x'00');",
    )
    .unwrap();
    drop(conn);
    write(
        &d.roaming.join("settings.json"),
        br#"{"visualSafe":true,"audioDelayMs":40}"#,
    );
    write(&d.roaming.join("isaretler/a.json"), b"{\"format\":1}");
    write(&d.roaming.join("haritalar/h.json"), b"{\"v\":1}");
    write(&d.roaming.join(RESULTS_FILE_NAME), CROSSFADE_RESULTS);
    write(
        &d.big
            .join("sozler")
            .join(format!("{}.lrc", covers::track_stem("/m/a.flac"))),
        "[00:01.00]Merhaba şarkı".as_bytes(),
    );
    write(
        &d.big.join("kapaklar/liste-3.jpg"),
        &[0xFF, 0xD8, 0xFF, 1, 2, 3],
    );
    write(
        &d.big.join("kapaklar/arkaplan.png"),
        &[0x89, b'P', b'N', b'G', 9],
    );
    // Yeniden üretilen şeyler yedeğe girmez.
    write(&d.big.join("soz-paketi/model.onnx"), b"buyuk");
    // Ticari olmayan lisanslı yerel paketler (ton, davul) yedeğe girmez.
    write(&d.big.join("ton-paketi/ton-modeli.onnx"), b"ton");
    write(&d.big.join("davul-paketi/davul-modeli.onnx"), b"davul");
    write(
        &d.big.join("kulaklik-paketi/kulaklik-paketi.json"),
        b"{\"format\":\"lyraska-kulaklik-paketi\"}",
    );
    write(&d.big.join("logs/lyraska.log"), b"gunluk");
    d
}

pub(super) fn names(path: &Path) -> Vec<String> {
    Reader::open(path)
        .unwrap()
        .manifest()
        .entries
        .iter()
        .map(|e| e.name.clone())
        .collect()
}

pub(super) fn backup_of(src: &DataDirs, dest: &Path) -> BackupSummary {
    let data = userdata::export(&open(src)).unwrap();
    create(dest, src, &data).unwrap()
}

pub(super) fn restore_into(target: &DataDirs, file: &Path) -> RestoreReport {
    stage(file, &target.big).unwrap();
    apply_pending(target).unwrap()
}

pub(super) fn read_playlists(conn: &Connection) -> Vec<(i64, String, Vec<String>)> {
    let mut stmt = conn
        .prepare("SELECT id, name FROM playlists ORDER BY id")
        .unwrap();
    let lists: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    lists
        .into_iter()
        .map(|(id, name)| {
            let mut e = conn
                .prepare(
                    "SELECT path FROM playlist_entries WHERE playlist_id = ?1 ORDER BY position",
                )
                .unwrap();
            let paths = e
                .query_map([id], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            (id, name, paths)
        })
        .collect()
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn yedek_alinir_geri_yuklenir_ve_her_sey_ayni_olur() {
    let src = populated("yedek-kaynak");
    let file = temp_path("yedek.lyraska-yedek");
    let summary = backup_of(&src, &file);
    assert_eq!(summary.playlists, 2);
    assert_eq!(summary.playlist_tracks, 5);
    assert_eq!(summary.plays, 2);
    assert_eq!(
        (summary.lyrics, summary.covers, summary.marks, summary.maps),
        (1, 2, 1, 1)
    );
    assert!(summary.settings);

    // Yeni, boş bir veri klasörüne geri yüklenir.
    let dst = dirs("yedek-hedef");
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    assert_eq!(report.playlists, 2);

    let conn = open(&dst);
    // Aynı kimlikler (kapak dosyaları kimlikle anılır), aynı sıra, aynı çift kayıt.
    assert_eq!(
        read_playlists(&conn),
        vec![
            (
                3,
                "Yolculuk".to_owned(),
                vec!["/m/b.flac", "/m/a.flac", "/m/a.flac", "/yok/uc.flac"]
                    .into_iter()
                    .map(String::from)
                    .collect()
            ),
            (7, "Sabah".to_owned(), vec!["/m/a.flac".to_owned()]),
        ]
    );
    // Silinen listenin kimliği yeniden kullanılmaz.
    conn.execute(
        "INSERT INTO playlists (name, created, modified) VALUES ('Yeni', 1, 1)",
        [],
    )
    .unwrap();
    assert_eq!(
        conn.query_row("SELECT MAX(id) FROM playlists", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        8
    );
    // Dinleme geçmişi ve beğeniler.
    assert_eq!(count(&conn, "plays"), 2);
    let feedback: Vec<Option<i64>> = conn
        .prepare("SELECT feedback FROM plays ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(feedback, vec![Some(1), Some(-1)]);
    let prev: Option<i64> = conn
        .query_row("SELECT prev_track FROM plays WHERE id = 2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(prev, Some(1));
    // Analiz önbelleği yedekte yok.
    assert_eq!(count(&conn, "analyses"), 0);
    assert_eq!(count(&conn, "tracks"), 0);
    // Dosyalar ve ayarlar.
    assert_eq!(
        fs::read(dst.roaming.join("settings.json")).unwrap(),
        br#"{"visualSafe":true,"audioDelayMs":40}"#
    );
    assert_eq!(
        fs::read(dst.roaming.join("isaretler/a.json")).unwrap(),
        b"{\"format\":1}"
    );
    assert_eq!(
        fs::read(dst.roaming.join("haritalar/h.json")).unwrap(),
        b"{\"v\":1}"
    );
    let lyrics = dst
        .big
        .join("sozler")
        .join(format!("{}.lrc", covers::track_stem("/m/a.flac")));
    assert_eq!(
        fs::read_to_string(lyrics).unwrap(),
        "[00:01.00]Merhaba şarkı"
    );
    assert_eq!(
        fs::read(dst.big.join("kapaklar/liste-3.jpg")).unwrap(),
        [0xFF, 0xD8, 0xFF, 1, 2, 3]
    );
    assert!(dst.big.join("kapaklar/arkaplan.png").is_file());
    // Yeniden üretilenler yedeğe girmemiş.
    assert!(!dst.big.join("soz-paketi").exists());
    assert!(!dst.big.join("ton-paketi").exists());
    assert!(!dst.big.join("davul-paketi").exists());
    assert!(!dst.big.join("kulaklik-paketi").exists());
    assert!(!dst.big.join("logs").exists());
    let all = names(&file);
    assert!(
        all.iter()
            .all(|n| !n.contains("model") && !n.contains("log") && !n.contains("kulaklik")),
        "{all:?}"
    );
    // Bekleyen yedek ve çalışıyor işareti kalmaz; sonuç bir kez okunur.
    assert!(!dst.big.join(PENDING_RESTORE).exists());
    assert!(!dst.big.join(RUNNING_RESTORE).exists());
    assert_eq!(take_report(&dst.big).unwrap().playlists, 2);
    assert!(take_report(&dst.big).is_none());
}

#[test]
fn geri_yuklemeden_once_mevcut_verinin_otomatik_yedegi_alinir() {
    let src = populated("otomatik-kaynak");
    let file = temp_path("otomatik.lyraska-yedek");
    backup_of(&src, &file);

    // Hedefte başka veri var: yedekten sonra bu veri otomatik yedekte durmalı.
    let dst = dirs("otomatik-hedef");
    let conn = open(&dst);
    conn.execute_batch(
        "INSERT INTO playlists (id, name, created, modified) VALUES (1, 'Eski liste', 1, 1);",
    )
    .unwrap();
    drop(conn);
    write(&dst.big.join("sozler/eski.lrc"), b"eski soz");
    write(
        &dst.roaming.join("settings.json"),
        br#"{"visualSafe":false}"#,
    );

    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    let auto = PathBuf::from(report.auto_backup.unwrap());
    assert!(auto.is_file());
    let old = open_verified(&auto).unwrap();
    assert_eq!(old.data.playlists.len(), 1);
    assert_eq!(old.data.playlists[0].name, "Eski liste");
    assert!(names(&auto).contains(&"sozler/eski.lrc".to_owned()));
    assert!(names(&auto).contains(&SETTINGS_ENTRY.to_owned()));
    // Yeni veri geldi, eskisi gitti.
    assert!(!dst.big.join("sozler/eski.lrc").exists());
    let conn = open(&dst);
    assert_eq!(read_playlists(&conn).len(), 2);
}

#[test]
fn otomatik_yedekler_sinirli_sayida_tutulur() {
    let dir = temp_path("budama").with_extension("");
    for i in 0..9 {
        write(
            &dir.join(format!("Lyraska-otomatik-yedek-{i}.{FILE_EXTENSION}")),
            b"x",
        );
    }
    write(&dir.join("baska.txt"), b"x");
    prune_auto(&dir, None);
    let left: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left.len(), 6); // 5 yedek + başka.txt
    assert!(!left.iter().any(|n| n.contains("-0.") || n.contains("-3.")));
}

#[test]
fn baska_bilgisayarda_yollar_etiketle_eslesir_bulunmayan_kaybolmaz() {
    let src = populated("eslesme-kaynak");
    let file = temp_path("eslesme.lyraska-yedek");
    backup_of(&src, &file);

    // Yeni bilgisayarda aynı şarkılar başka yerde ("D:/Müzik/…"): yalnızca "Bir" kütüphanede.
    let dst = dirs("eslesme-hedef");
    let conn = open(&dst);
    add_track(&conn, "/yeni/Bir.flac", "Sanatçı", "Bir", 200.0);
    drop(conn);
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    // "İki" ve "uc" bulunamadı.
    assert_eq!(report.unmatched, 2); // /m/b.flac ve /yok/uc.flac (dinleme geçmişindeki b aynı yol)
    let conn = open(&dst);
    let lists = read_playlists(&conn);
    assert_eq!(
        lists[0].2,
        vec![
            "/m/b.flac",
            "/yeni/Bir.flac",
            "/yeni/Bir.flac",
            "/yok/uc.flac"
        ]
    );
    // Dinleme geçmişi de yeni yola gitti.
    let path: String = conn
        .query_row(
            "SELECT t.path FROM plays p JOIN play_tracks t ON t.id = p.track WHERE p.id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(path, "/yeni/Bir.flac");
    assert!(userdata::has_pending(&dst.big));
    // Söz yeni yola taşınmamıştı (eşleme anında dosya özgün yolun özetiyle duruyor).
    let old_lrc = dst
        .big
        .join("sozler")
        .join(format!("{}.lrc", covers::track_stem("/m/a.flac")));
    assert!(old_lrc.is_file());
    drop(conn);

    // Sonradan: "İki" kütüphaneye eklenir, tarama biter; yeniden eşleme çalışır.
    let conn = open(&dst);
    add_track(&conn, "/yeni/Iki.flac", "Sanatçı", "İki", 180.0);
    let moved = userdata::rematch(&conn, &dst.big, |_| false).unwrap();
    assert_eq!(moved, 1);
    assert_eq!(read_playlists(&conn)[0].2[0], "/yeni/Iki.flac");
    // Hâlâ bulunamayan listede kalır.
    assert!(userdata::has_pending(&dst.big));
    let still = fs::read_to_string(userdata::pending_path(&dst.big)).unwrap();
    assert!(still.contains("/yok/uc.flac") && !still.contains("/m/b.flac"));
    let again = userdata::rematch(&conn, &dst.big, |_| false).unwrap();
    assert_eq!(again, 0);
}

#[test]
fn yeniden_eslemede_soz_ve_kapak_yeni_yola_tasinir() {
    let dst = dirs("tasima");
    let conn = open(&dst);
    let old = "/eski/a.flac";
    let new = "/yeni/a.flac";
    add_track(&conn, new, "Sanatçı", "Bir", 200.0);
    write(
        &dst.big
            .join("sozler")
            .join(format!("{}.lrc", covers::track_stem(old))),
        b"soz",
    );
    write(
        &dst.big
            .join("kapaklar")
            .join(format!("{}.png", covers::track_stem(old))),
        b"kapak",
    );
    conn.execute_batch(
        "INSERT INTO playlists (id, name, created, modified) VALUES (1, 'L', 1, 1);
         INSERT INTO playlist_entries VALUES (1, 0, '/eski/a.flac');
         INSERT INTO play_tracks (id, path) VALUES (1, '/eski/a.flac');
         INSERT INTO play_tracks (id, path) VALUES (2, '/yeni/a.flac');
         INSERT INTO plays (id, track, prev_track, started_at, tz_offset, heard_ms, end_reason, start_reason)
         VALUES (1, 1, NULL, 1, 0, 1, 1, 1);
         INSERT INTO plays (id, track, prev_track, started_at, tz_offset, heard_ms, end_reason, start_reason)
         VALUES (2, 2, 1, 2, 0, 1, 1, 1);",
    )
    .unwrap();
    userdata::save_pending(
        &dst.big,
        vec![userdata::TrackRef {
            path: old.into(),
            artist: Some("Sanatçı".into()),
            title: Some("Bir".into()),
            album: None,
            duration_secs: Some(200.0),
        }],
    )
    .unwrap();
    assert_eq!(userdata::rematch(&conn, &dst.big, |_| false).unwrap(), 1);
    assert_eq!(read_playlists(&conn)[0].2, vec![new]);
    // İki şarkı kaydı tek olur, geçmiş birleşir.
    assert_eq!(count(&conn, "play_tracks"), 1);
    let tracks: Vec<i64> = conn
        .prepare("SELECT track FROM plays ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(tracks, vec![2, 2]);
    let prev: i64 = conn
        .query_row("SELECT prev_track FROM plays WHERE id = 2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(prev, 2);
    assert!(dst
        .big
        .join("sozler")
        .join(format!("{}.lrc", covers::track_stem(new)))
        .is_file());
    assert!(dst
        .big
        .join("kapaklar")
        .join(format!("{}.png", covers::track_stem(new)))
        .is_file());
    assert!(!dst
        .big
        .join("sozler")
        .join(format!("{}.lrc", covers::track_stem(old)))
        .exists());
    assert!(!userdata::has_pending(&dst.big));
}

// ---- Bozuk ve kötü niyetli yedekler ----

pub(super) fn good_backup(name: &str) -> PathBuf {
    let src = populated(name);
    let file = temp_path(&format!("{name}.lyraska-yedek"));
    backup_of(&src, &file);
    file
}

#[test]
fn bozuk_dosyalar_panik_olmadan_reddedilir() {
    let file = good_backup("bozuk");
    let bytes = fs::read(&file).unwrap();
    let probe = |bad: &[u8]| {
        let path = temp_path("kotu.lyraska-yedek");
        fs::write(&path, bad).unwrap();
        open_verified(&path).err()
    };
    // Boş, rastgele, yalnızca başlık.
    assert!(matches!(probe(b""), Some(BackupError::NotBackup)));
    assert!(matches!(
        probe(b"merhaba dunya, bu bir yedek degil"),
        Some(BackupError::NotBackup)
    ));
    assert!(probe(b"LYRYEDEK").is_some());
    // Her uzunlukta kesilmiş dosya hata verir, panik olmaz.
    for cut in [1, 12, 40, bytes.len() / 2, bytes.len() - 1] {
        assert!(probe(&bytes[..cut]).is_some(), "kesik {cut}");
    }
    // Her bayt tek tek bozulur (örnekleme): ya hata ya (hiç etkilemeyen bayt yoksa) hata.
    for at in (0..bytes.len()).step_by(7) {
        let mut broken = bytes.clone();
        broken[at] ^= 0x55;
        assert!(probe(&broken).is_some(), "bayt {at}");
    }
    // Sonuna çöp eklenmiş.
    let mut tail = bytes.clone();
    tail.extend_from_slice(b"cop");
    assert!(probe(&tail).is_some());
    // Sağlam dosya hâlâ açılır.
    assert!(open_verified(&file).is_ok());
}

/// Elle kurulmuş kap: (ad, sıkıştırılmış veri, bildirilen boyut, özet).
pub(super) struct RawEntry {
    name: String,
    packed: Vec<u8>,
    size: u64,
    sha: String,
}

pub(super) fn raw_entry(name: &str, data: &[u8]) -> RawEntry {
    RawEntry {
        name: name.to_owned(),
        packed: miniz_oxide::deflate::compress_to_vec(data, 6),
        size: data.len() as u64,
        sha: Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    }
}

pub(super) fn raw_container(path: &Path, entries: &[RawEntry], format: u32, schema: i64) {
    let mut out = b"LYRYEDEK".to_vec();
    out.extend_from_slice(&1u32.to_le_bytes());
    for e in entries {
        out.extend_from_slice(&e.packed);
    }
    let manifest = serde_json::json!({
        "format": format, "schema": schema, "appVersion": "9.9.9", "createdAt": 1,
        "entries": entries.iter().map(|e| serde_json::json!({
            "name": e.name, "size": e.size, "packed": e.packed.len(), "sha256": e.sha
        })).collect::<Vec<_>>(),
    });
    let json = serde_json::to_vec(&manifest).unwrap();
    out.extend_from_slice(&json);
    out.extend_from_slice(&(json.len() as u64).to_le_bytes());
    out.extend_from_slice(&Sha256::digest(&json));
    out.extend_from_slice(b"LYRYEDEK");
    fs::write(path, out).unwrap();
}

pub(super) fn user_json() -> Vec<u8> {
    serde_json::to_vec(&UserData {
        version: userdata::DATA_VERSION,
        ..UserData::default()
    })
    .unwrap()
}

#[test]
fn yol_kacisi_ve_gecersiz_adlar_reddedilir() {
    let path = temp_path("kacis.lyraska-yedek");
    for bad in [
        "sozler/../../x.lrc",
        "../ayarlar.json",
        "sozler/..",
        "/etc/passwd",
        "C:/windows/x",
        "sozler/a/b.lrc",
        "sozler\\a.lrc",
        "sozler/C:evil",
        "sozler/ad.",
        "baska/a.lrc",
        "ayarlar/baska.json",
        "sozler/",
        "",
    ] {
        raw_container(
            &path,
            &[
                raw_entry(USER_DATA_ENTRY, &user_json()),
                raw_entry(bad, b"x"),
            ],
            1,
            1,
        );
        assert!(
            matches!(open_verified(&path), Err(BackupError::Invalid(_))),
            "kabul edilmemeli: {bad:?}"
        );
    }
    // Aynı ad iki kez (büyük/küçük harf farkıyla da).
    raw_container(
        &path,
        &[
            raw_entry(USER_DATA_ENTRY, &user_json()),
            raw_entry("sozler/a.lrc", b"1"),
            raw_entry("sozler/A.lrc", b"2"),
        ],
        1,
        1,
    );
    assert!(matches!(open_verified(&path), Err(BackupError::Invalid(_))));
    // Yazıcı da kötü adı yazmaz.
    let mut w = Writer::create(&temp_path("yazici.lyraska-yedek")).unwrap();
    assert!(w.add("sozler/../x", b"x").is_err());
    assert!(w.add("sozler/ok.lrc", b"x").is_ok());
    assert!(w.add("sozler/OK.lrc", b"x").is_err());
}

#[test]
fn yedek_icindeki_kotu_ad_geri_yuklemede_klasor_disina_yazmaz() {
    let dst = dirs("kacis-hedef");
    let path = temp_path("kacis2.lyraska-yedek");
    raw_container(
        &path,
        &[
            raw_entry(USER_DATA_ENTRY, &user_json()),
            raw_entry("sozler/../../disari.txt", b"x"),
        ],
        1,
        1,
    );
    assert!(stage(&path, &dst.big).is_err());
    assert!(!dst.big.join(PENDING_RESTORE).exists());
    assert!(!dst.big.parent().unwrap().join("disari.txt").exists());
}

#[test]
fn zip_bombasi_reddedilir() {
    let path = temp_path("bomba.lyraska-yedek");
    // Bildirilen boyut küçük, açılınca büyük.
    let big = vec![0u8; 5 * 1024 * 1024];
    let mut lie = raw_entry("sozler/a.lrc", &big);
    lie.size = 10;
    lie.sha = raw_entry("sozler/a.lrc", &big[..10]).sha;
    raw_container(
        &path,
        &[raw_entry(USER_DATA_ENTRY, &user_json()), lie],
        1,
        1,
    );
    assert!(matches!(open_verified(&path), Err(BackupError::Corrupt)));
    // Boyut sınırını aşan bildirim, hiçbir şey açılmadan reddedilir.
    let mut huge = raw_entry("sozler/b.lrc", b"x");
    huge.size = container::MAX_ENTRY_BYTES + 1;
    raw_container(
        &path,
        &[raw_entry(USER_DATA_ENTRY, &user_json()), huge],
        1,
        1,
    );
    assert!(matches!(open_verified(&path), Err(BackupError::TooLarge)));
    // Toplam sınır.
    let many: Vec<RawEntry> = (0..10)
        .map(|i| {
            let mut e = raw_entry(&format!("sozler/{i}.lrc"), b"x");
            e.size = container::MAX_ENTRY_BYTES;
            e
        })
        .collect();
    raw_container(&path, &many, 1, 1);
    assert!(matches!(open_verified(&path), Err(BackupError::TooLarge)));
    // Manifest uzunluğu dosyadan büyük.
    let mut bytes = fs::read(good_backup("bomba-iyi")).unwrap();
    let n = bytes.len();
    bytes[n - 48..n - 40].copy_from_slice(&u64::MAX.to_le_bytes());
    fs::write(&path, bytes).unwrap();
    assert!(matches!(open_verified(&path), Err(BackupError::Corrupt)));
}

#[test]
fn cok_fazla_girdi_reddedilir() {
    let path = temp_path("cok.lyraska-yedek");
    let mut entries = vec![raw_entry(USER_DATA_ENTRY, &user_json())];
    for i in 0..container::MAX_ENTRIES {
        entries.push(RawEntry {
            name: format!("sozler/{i}.lrc"),
            packed: Vec::new(),
            size: 0,
            sha: "0".repeat(64),
        });
    }
    raw_container(&path, &entries, 1, 1);
    assert!(matches!(open_verified(&path), Err(BackupError::TooLarge)));
}

#[test]
fn daha_yeni_surumun_yedegi_acik_hatayla_reddedilir() {
    let path = temp_path("yeni.lyraska-yedek");
    // Daha yeni içerik biçimi.
    raw_container(
        &path,
        &[raw_entry(USER_DATA_ENTRY, &user_json())],
        FORMAT_VERSION + 1,
        1,
    );
    let error = open_verified(&path).err().unwrap();
    assert!(matches!(error, BackupError::Newer(_)));
    assert!(error.to_string().contains("daha yeni bir sürümüyle"));
    // Daha yeni veritabanı şeması.
    raw_container(
        &path,
        &[raw_entry(USER_DATA_ENTRY, &user_json())],
        1,
        SCHEMA_VERSION + 1,
    );
    assert!(matches!(open_verified(&path), Err(BackupError::Newer(_))));
    // Daha yeni kullanıcı verisi sürümü.
    let newer = serde_json::to_vec(&UserData {
        version: userdata::DATA_VERSION + 1,
        ..UserData::default()
    })
    .unwrap();
    raw_container(&path, &[raw_entry(USER_DATA_ENTRY, &newer)], 1, 1);
    assert!(matches!(open_verified(&path), Err(BackupError::Newer(_))));
    // Beklemeye de alınmaz.
    let dst = dirs("yeni-hedef");
    assert!(stage(&path, &dst.big).is_err());
    assert!(!dst.big.join(PENDING_RESTORE).exists());
}

#[test]
fn kullanici_verisi_tutarsizsa_reddedilir() {
    let path = temp_path("tutarsiz.lyraska-yedek");
    let broken = |edit: &dyn Fn(&mut UserData)| {
        let mut data: UserData = serde_json::from_slice(&user_json()).unwrap();
        edit(&mut data);
        raw_container(
            &path,
            &[raw_entry(
                USER_DATA_ENTRY,
                &serde_json::to_vec(&data).unwrap(),
            )],
            1,
            1,
        );
        open_verified(&path).is_err()
    };
    use userdata::{PlayRow, PlayTrackData, PlaylistData};
    assert!(broken(&|d| d
        .plays
        .push(PlayRow(1, 99, None, 0, 0, None, 0, 0, 0, None, 0, None))));
    assert!(broken(&|d| {
        d.playlists.push(PlaylistData {
            id: 1,
            name: "a".into(),
            ..Default::default()
        });
        d.playlists.push(PlaylistData {
            id: 1,
            name: "b".into(),
            ..Default::default()
        });
    }));
    assert!(broken(&|d| d.playlists.push(PlaylistData {
        id: 0,
        name: "a".into(),
        ..Default::default()
    })));
    assert!(broken(&|d| d.playlists.push(PlaylistData {
        id: 1,
        name: "  ".into(),
        ..Default::default()
    })));
    assert!(broken(&|d| d.play_tracks.push(PlayTrackData {
        id: 1,
        ..Default::default()
    })));
    // Kullanıcı verisi girdisi hiç yoksa yedek eksiktir.
    raw_container(&path, &[raw_entry("sozler/a.lrc", b"x")], 1, 1);
    assert!(open_verified(&path).is_err());
}

#[test]
fn bozuk_yedek_geri_yuklenmez_ve_mevcut_veriye_dokunulmaz() {
    let dst = populated("dokunma");
    let before = fs::read(dst.big.join("library.sqlite3"))
        .map(|b| b.len())
        .unwrap();
    // Beklemeye elle bozuk dosya konur (arayüz atlanmış gibi).
    fs::write(dst.big.join(PENDING_RESTORE), b"LYRYEDEK bozuk").unwrap();
    let report = apply_pending(&dst).unwrap();
    assert!(!report.ok);
    assert!(report.message.contains("Verilerinize dokunulmadı"));
    assert!(!dst.big.join(PENDING_RESTORE).exists());
    assert!(!dst.big.join(RUNNING_RESTORE).exists());
    assert!(!dst.big.join(AUTO_DIR).exists());
    let conn = open(&dst);
    assert_eq!(read_playlists(&conn).len(), 2);
    assert!(fs::read(dst.big.join("library.sqlite3")).unwrap().len() >= before / 2);
    assert!(dst.big.join("sozler").is_dir());
}

#[test]
fn daha_yeni_veritabanina_geri_yukleme_yapilmaz() {
    let file = good_backup("yenidb-kaynak");
    let dst = dirs("yenidb-hedef");
    let conn = open(&dst);
    conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(conn);
    write(&dst.big.join("sozler/korunan.lrc"), b"x");
    stage(&file, &dst.big).unwrap();
    let report = apply_pending(&dst).unwrap();
    assert!(!report.ok);
    assert!(report.message.contains("daha yeni"));
    assert!(dst.big.join("sozler/korunan.lrc").is_file());
    assert!(!dst.big.join(AUTO_DIR).exists());
}

#[test]
fn yarida_kesilen_geri_yukleme_tekrarlanmaz() {
    let dst = dirs("yarida");
    write(&dst.big.join(RUNNING_RESTORE), b"x");
    write(&dst.big.join(PENDING_RESTORE), b"x");
    let report = apply_pending(&dst).unwrap();
    assert!(!report.ok);
    assert!(report.message.contains("yarıda"));
    assert!(!dst.big.join(RUNNING_RESTORE).exists());
    assert!(!dst.big.join(PENDING_RESTORE).exists());
    assert!(apply_pending(&dst).is_none());
}

#[test]
fn bekleyen_yedek_yoksa_hicbir_sey_olmaz() {
    let dst = populated("bos-gecis");
    assert!(apply_pending(&dst).is_none());
    assert!(!restore_waiting(&[&dst.big, &dst.roaming]));
    assert_eq!(read_playlists(&open(&dst)).len(), 2);
}

#[test]
fn bekleyen_yedek_algilanir() {
    let file = good_backup("bekleyen");
    let dst = dirs("bekleyen-hedef");
    assert!(!restore_waiting(&[&dst.big]));
    stage(&file, &dst.big).unwrap();
    assert!(restore_waiting(&[&dst.roaming, &dst.big]));
}

#[test]
fn gecici_ve_gecersiz_adli_dosyalar_yedege_girmez() {
    let src = populated("gecici");
    write(&src.big.join("sozler/yarim.lrc.tmp"), b"x");
    write(&src.big.join("sozler/.gizli"), b"x");
    fs::create_dir_all(src.big.join("sozler/altklasor")).unwrap();
    write(&src.big.join("sozler/altklasor/ic.lrc"), b"x");
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hostname", src.big.join("sozler/kisayol.lrc")).unwrap();
    let file = temp_path("gecici.lyraska-yedek");
    backup_of(&src, &file);
    let all = names(&file);
    assert_eq!(
        all.iter().filter(|n| n.starts_with("sozler/")).count(),
        2, // söz + baştaki nokta geçerli bir addır (".gizli")
        "{all:?}"
    );
    assert!(all.contains(&"sozler/.gizli".to_owned()));
}

#[test]
fn yedek_yazilirken_yarim_dosya_kalmaz() {
    let src = populated("yarim");
    let file = temp_path("yarim.lyraska-yedek");
    backup_of(&src, &file);
    assert!(file.is_file());
    assert!(!PathBuf::from(format!("{}.tmp", file.display())).exists());
    // Yazılamayan hedef: hata, geçici dosya kalmaz.
    let blocked = temp_path("engel").with_extension("");
    fs::create_dir_all(&blocked).unwrap();
    let data = userdata::export(&open(&src)).unwrap();
    assert!(create(&blocked, &src, &data).is_err());
    assert!(blocked.is_dir());
    assert!(!PathBuf::from(format!("{}.tmp", blocked.display())).exists());
}

#[test]
fn okuma_islemi_tutarli_goruntu_verir() {
    // Yazan bağlantı arada ekleme yapsa da okuma tek işlemde: oynama sırasında yazılan geçmiş
    // yarım görünmez (plays içindeki her şarkı play_tracks'te vardır).
    let src = populated("tutarli");
    let data = userdata::export(&open(&src)).unwrap();
    userdata::validate(&data).unwrap();
    assert_eq!(data.plays.len(), 2);
}

#[test]
fn dosya_adi_onerisi_tarihi_icerir() {
    // 2026-11-11 12:00 UTC
    assert_eq!(
        suggested_name(1_794_398_400),
        "Lyraska-yedek-2026-11-11.lyraska-yedek"
    );
    assert_eq!(civil(0), (1970, 1, 1, 0, 0, 0));
    assert_eq!(civil(951_782_400).0, 2000); // 2000-02-29
    assert_eq!(civil(951_782_400).1, 2);
    assert_eq!(civil(951_782_400).2, 29);
}

#[test]
fn ayarlar_olmayan_yedek_mevcut_ayari_silmez() {
    let src = dirs("ayarsiz-kaynak");
    let file = temp_path("ayarsiz.lyraska-yedek");
    backup_of(&src, &file);
    assert!(!open_verified(&file).unwrap().summary.settings);
    let dst = dirs("ayarsiz-hedef");
    write(&dst.roaming.join("settings.json"), b"{}");
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    assert!(dst.roaming.join("settings.json").is_file());
}

#[test]
fn gecis_testi_sonuclari_yedege_girer_ve_bayt_bayt_geri_gelir() {
    let src = populated("gecis-kaynak");
    let file = temp_path("gecis.lyraska-yedek");
    let summary = backup_of(&src, &file);
    assert!(summary.crossfade_test);
    assert!(names(&file).contains(&CROSSFADE_TEST_ENTRY.to_owned()));
    // Eski programın bilmediği girdi: biçim 2 (eski program "daha yeni sürüm" der).
    assert_eq!(Reader::open(&file).unwrap().manifest().format, 2);
    let dst = dirs("gecis-hedef");
    write(
        &dst.roaming.join(RESULTS_FILE_NAME),
        b"{\"version\":1,\"records\":[]}",
    );
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    assert_eq!(
        fs::read(dst.roaming.join(RESULTS_FILE_NAME)).unwrap(),
        CROSSFADE_RESULTS
    );
    // Değiştirilen sonuçlar otomatik yedekte durur.
    let auto = PathBuf::from(report.auto_backup.unwrap());
    let mut reader = Reader::open(&auto).unwrap();
    assert_eq!(
        reader.read_named(CROSSFADE_TEST_ENTRY).unwrap().unwrap(),
        b"{\"version\":1,\"records\":[]}"
    );
}

#[test]
fn gecis_testi_yoksa_yedek_eski_bicimde_ve_geri_yukleme_dosyaya_dokunmaz() {
    let src = populated("gecissiz-kaynak");
    fs::remove_file(src.roaming.join(RESULTS_FILE_NAME)).unwrap();
    let file = temp_path("gecissiz.lyraska-yedek");
    let summary = backup_of(&src, &file);
    assert!(!summary.crossfade_test);
    // Biçim 1 kalır: eski program bu yedeği açabilir.
    assert_eq!(Reader::open(&file).unwrap().manifest().format, 1);
    // Hedefte dosya yoksa oluşturulmaz.
    let empty = dirs("gecissiz-bos");
    assert!(restore_into(&empty, &file).ok);
    assert!(!empty.roaming.join(RESULTS_FILE_NAME).exists());
    // Hedefte dosya varsa silinmez (ayar dosyası gibi; gerekçe `backup/mod.rs`).
    let dst = dirs("gecissiz-hedef");
    write(&dst.roaming.join(RESULTS_FILE_NAME), b"mevcut");
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    assert_eq!(
        fs::read(dst.roaming.join(RESULTS_FILE_NAME)).unwrap(),
        b"mevcut"
    );
}

#[test]
fn eski_surumun_yedegi_acilir_ve_mevcut_gecis_testini_silmez() {
    // Bu iş öncesi programın yazdığı yedek: biçim 1, gecis-testi girdisi yok.
    let path = temp_path("eski-bicim.lyraska-yedek");
    raw_container(&path, &[raw_entry(USER_DATA_ENTRY, &user_json())], 1, 1);
    assert!(!open_verified(&path).unwrap().summary.crossfade_test);
    let dst = dirs("eski-bicim-hedef");
    write(&dst.roaming.join(RESULTS_FILE_NAME), CROSSFADE_RESULTS);
    let report = restore_into(&dst, &path);
    assert!(report.ok, "{}", report.message);
    assert_eq!(
        fs::read(dst.roaming.join(RESULTS_FILE_NAME)).unwrap(),
        CROSSFADE_RESULTS
    );
}

#[test]
fn eski_program_gecis_testli_yedegi_acik_hatayla_reddeder() {
    // Eski program (biçim 1) yeni yedeğin biçimine bakar: girdi adına gelmeden "daha yeni
    // sürüm" der. Aynı denetim burada bir sürüm geride benzetilir.
    let path = temp_path("eski-program.lyraska-yedek");
    raw_container(
        &path,
        &[
            raw_entry(USER_DATA_ENTRY, &user_json()),
            raw_entry(CROSSFADE_TEST_ENTRY, b"{}"),
        ],
        2,
        1,
    );
    let manifest_format = Reader::open(&path).unwrap().manifest().format;
    assert!(manifest_format > 1, "eski program reddetmeli");
    assert_eq!(FORMAT_VERSION, 2);
    // Aynı girdi biçim 1 diye etiketlenmiş olsa da yeni program açar (adı tanır).
    raw_container(
        &path,
        &[
            raw_entry(USER_DATA_ENTRY, &user_json()),
            raw_entry(CROSSFADE_TEST_ENTRY, b"{}"),
        ],
        1,
        1,
    );
    assert!(open_verified(&path).unwrap().summary.crossfade_test);
}

/// Sapma 9 (Otomatik DJ bağlamı) uyumluluğu: dinleme kaydının `start_reason`'ı bu programın
/// bilmediği bir kodsa (6 = Otomatik DJ daha eski bir sürüme göre; 99 = gelecek bir sürüm)
/// yedek alınır, doğrulanır, geri yüklenir ve kod olduğu gibi korunur; şarkı başına özet ve
/// özellik kartı satırı atlamadan sayar. Test yalnızca ham tamsayı kullanır (enum adı değil):
/// aynı test `AutoDj` eklenmeden önceki kodda da derlenir ve geçer (eski sürüm kanıtı).
#[test]
fn bilinmeyen_baslangic_kodu_yedekte_korunur_ve_ozet_sayar() {
    let src = dirs("bilinmeyen-kod-kaynak");
    let conn = open(&src);
    add_track(&conn, "/m/a.flac", "Sanatçı", "Bir", 200.0);
    conn.execute_batch(
        "INSERT INTO play_tracks (id, path) VALUES (1, '/m/a.flac');
         INSERT INTO plays (id, track, started_at, tz_offset, duration_ms, heard_ms, end_reason, start_reason)
         VALUES (1, 1, 1000, 0, 200000, 200000, 1, 1);
         INSERT INTO plays (id, track, started_at, tz_offset, duration_ms, heard_ms, end_reason, start_reason)
         VALUES (2, 1, 2000, 0, 200000, 200000, 1, 6);
         INSERT INTO plays (id, track, started_at, tz_offset, duration_ms, heard_ms, end_reason, start_reason)
         VALUES (3, 1, 3000, 0, 200000, 5000, 2, 99);",
    )
    .unwrap();
    drop(conn);
    let file = temp_path("bilinmeyen-kod.lyraska-yedek");
    let summary = backup_of(&src, &file);
    assert_eq!(summary.plays, 3);

    let dst = dirs("bilinmeyen-kod-hedef");
    let report = restore_into(&dst, &file);
    assert!(report.ok, "{}", report.message);
    let conn = open(&dst);
    let codes: Vec<i64> = conn
        .prepare("SELECT start_reason FROM plays ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(codes, vec![1, 6, 99], "kodlar olduğu gibi kalır");
    // Kütüphane yedeğe girmez: şarkı bu bilgisayarda taranmış olsun (özellik kartı için).
    add_track(&conn, "/m/a.flac", "Sanatçı", "Bir", 200.0);
    drop(conn);

    let library = crate::library::db::Library::open(&dst.big.join("library.sqlite3")).unwrap();
    let summaries = library.listening_summaries().unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(
        (summaries[0].plays, summaries[0].full, summaries[0].skipped),
        (3, 2, 1),
        "bilinmeyen kodlu satırlar atlanmaz, sayılır"
    );
    assert_eq!(library.listening_count().unwrap(), 3);
    let cards = library.feature_cards().unwrap();
    let card = cards.iter().find(|c| c.path == "/m/a.flac").unwrap();
    assert_eq!((card.plays, card.full_plays), (3, 2));
}
