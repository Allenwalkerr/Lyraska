//! Geri yüklemenin "ya tamamen ya hiç" kuralı ve kesilme kurtarması (inceleme bulguları).

use std::fs;
use std::path::{Path, PathBuf};

use super::container::USER_DATA_ENTRY;
use super::restore::JOURNAL as JOURNAL_NAME;
use super::tests::{
    backup_of, dirs, good_backup, names, open, populated, raw_container, raw_entry, read_playlists,
    restore_into, user_json, write,
};
use super::userdata;
use super::*;
use crate::audio::crossfade_abx::RESULTS_FILE_NAME;
use crate::audio::test_util::temp_path;

/// Hedef veri klasörü: bir "eski" liste, bir eski söz, eski ayar, eski kapak, eski işaret.
fn old_state(name: &str) -> DataDirs {
    let d = dirs(name);
    let conn = open(&d);
    conn.execute_batch(
        "INSERT INTO playlists (id, name, created, modified) VALUES (1, 'Eski liste', 1, 1);",
    )
    .unwrap();
    drop(conn);
    write(&d.big.join("sozler/eski.lrc"), b"eski soz");
    write(&d.big.join("kapaklar/eski.png"), b"eski kapak");
    write(
        &d.roaming.join("settings.json"),
        br#"{"visualSafe":false,"audioDelayMs":5}"#,
    );
    write(&d.roaming.join("isaretler/eski.json"), b"eski isaret");
    write(&d.roaming.join(RESULTS_FILE_NAME), b"eski gecis testi");
    d
}

#[derive(Debug, PartialEq)]
struct Snapshot {
    lists: Vec<String>,
    lyrics: Vec<String>,
    covers: Vec<String>,
    marks: Vec<String>,
    settings: String,
    crossfade: Vec<u8>,
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.retain(|n| !n.contains("onceki") && !n.contains("geri-yukleniyor"));
    v
}

fn snapshot(d: &DataDirs) -> Snapshot {
    let conn = open(d);
    Snapshot {
        lists: read_playlists(&conn).into_iter().map(|l| l.1).collect(),
        lyrics: file_names(&d.big.join("sozler")),
        covers: file_names(&d.big.join("kapaklar")),
        marks: file_names(&d.roaming.join("isaretler")),
        settings: fs::read_to_string(d.roaming.join("settings.json")).unwrap_or_default(),
        crossfade: fs::read(d.roaming.join(RESULTS_FILE_NAME)).unwrap_or_default(),
    }
}

/// Ne `.onceki`, ne yan klasör, ne günlük, ne işaret kalmış.
fn assert_no_leftovers(d: &DataDirs) {
    for dir in [&d.big, &d.roaming] {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            assert!(
                !n.contains("onceki")
                    && !n.contains("geri-yukleniyor")
                    && !n.contains("gunlugu")
                    && !n.contains("deneniyor"),
                "kalıntı: {n}"
            );
        }
    }
}

/// `old` klasörüne uygulanmak üzere bir yedek bekletir; yedeğin temiz bir klasöre geri yüklenmiş
/// (beklenen "yeni") hâlini döndürür.
fn staged_backup(old: &DataDirs, name: &str) -> Snapshot {
    let src = populated(name);
    let file = temp_path(&format!("{name}.lyraska-yedek"));
    backup_of(&src, &file);
    stage(&file, &old.big).unwrap();
    let probe = dirs(&format!("{name}-beklenen"));
    assert!(restore_into(&probe, &file).ok);
    snapshot(&probe)
}

#[test]
fn degisim_sirasinda_hata_her_seyi_geri_alir_ve_dogru_mesaj_verir() {
    for point in ["err-swap", "err-db"] {
        let d = old_state(&format!("hata-{point}"));
        let before = snapshot(&d);
        staged_backup(&d, &format!("hata-kaynak-{point}"));
        set_faults(&[(point, false)]);
        let report = apply_pending(&d).unwrap();
        set_faults(&[]);
        assert!(!report.ok, "{point}");
        assert!(
            report.message.contains("Verilerinize dokunulmadı"),
            "{point}: {}",
            report.message
        );
        assert_eq!(snapshot(&d), before, "{point}: veri değişmemeli");
        assert_no_leftovers(&d);
        // Veri değişmediği için gereksiz otomatik yedek de kalmaz.
        assert!(file_names(&d.big.join(AUTO_DIR)).is_empty(), "{point}");
    }
}

#[test]
fn geri_alma_da_basarisizsa_kismen_degistigi_ve_otomatik_yedek_soylenir() {
    let d = old_state("kismen");
    staged_backup(&d, "kismen-kaynak");
    set_faults(&[("err-db", false), ("err-rollback", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok);
    assert!(report.message.contains("kısmen"), "{}", report.message);
    let auto = PathBuf::from(report.auto_backup.clone().expect("otomatik yedek raporda"));
    assert!(report.message.contains(&auto.display().to_string()));
    let old = open_verified(&auto).unwrap();
    assert_eq!(old.data.playlists[0].name, "Eski liste");
    assert!(names(&auto).contains(&"sozler/eski.lrc".to_owned()));
}

/// Kesilme noktaları: sonuç ya tamamen eski ya tamamen yeni olmalı, karışık olmamalı.
#[test]
fn her_kesilme_noktasinda_acilis_tutarli_duruma_getirir() {
    for (point, expect_new) in [
        ("crash-before-journal", false),
        ("crash-after-journal", false),
        ("crash-mid-swap", false),
        ("crash-after-swaps", false),
        ("crash-after-db", true),
    ] {
        let d = old_state(&format!("kesil-{point}"));
        let old = snapshot(&d);
        let new = staged_backup(&d, &format!("kesil-kaynak-{point}"));
        assert_ne!(old, new);
        set_faults(&[(point, true)]);
        assert!(apply_pending(&d).is_none(), "{point}: kesilme sonuç vermez");
        set_faults(&[]);
        // Program yeniden açılır.
        let report = apply_pending(&d).unwrap_or_else(|| panic!("{point}: bildirim beklenir"));
        let got = snapshot(&d);
        if expect_new {
            assert_eq!(got, new, "{point}: ileri tamamlanmalı");
            assert!(report.ok, "{point}: {}", report.message);
            // Eski kopyalar doğrulanmış otomatik yedekte durduğu için temizlenir ve bu söylenir.
            assert!(
                report.message.contains("otomatik yedekte"),
                "{point}: {}",
                report.message
            );
            assert_no_leftovers(&d);
        } else {
            assert_eq!(got, old, "{point}: geri alınmalı");
            assert!(
                report.message.contains("yarıda"),
                "{point}: {}",
                report.message
            );
            assert_no_leftovers(&d);
        }
        // Üçüncü açılışta kesilme bildirimi tekrarlanmaz.
        if let Some(again) = apply_pending(&d) {
            assert!(!again.message.contains("kesilmişti"), "{point}");
        }
    }
}

#[test]
fn kalinti_onceki_klasor_geri_adlandirilir_ya_da_dokunulmaz() {
    let d = old_state("kalinti");
    // İki rename arasında kesilmiş: sozler yok, veri sozler.onceki'de.
    fs::rename(d.big.join("sozler"), d.big.join("sozler.onceki")).unwrap();
    // Tek dosya da: kör geçiş testinin sonuçları yalnızca `.onceki`'de.
    let crossfade = d.roaming.join(RESULTS_FILE_NAME);
    fs::rename(&crossfade, suffixed(&crossfade, ".onceki")).unwrap();
    // Her ikisi de var: dokunulmaz, söylenir.
    write(&d.big.join("kapaklar.onceki/baska.png"), b"baska");
    let report = apply_pending(&d).unwrap();
    assert!(d.big.join("sozler/eski.lrc").is_file());
    assert_eq!(fs::read(&crossfade).unwrap(), b"eski gecis testi");
    assert!(!suffixed(&crossfade, ".onceki").exists());
    assert!(!d.big.join("sozler.onceki").exists());
    assert!(
        d.big.join("kapaklar.onceki/baska.png").is_file(),
        "silinmemeli"
    );
    assert!(d.big.join("kapaklar/eski.png").is_file());
    assert!(
        report.message.contains("kapaklar.onceki"),
        "{}",
        report.message
    );
}

#[test]
fn sonraki_geri_yukleme_dolu_onceki_klasorunu_silmez() {
    let d = old_state("dolu-onceki");
    write(&d.big.join("sozler.onceki/degerli.lrc"), b"degerli");
    staged_backup(&d, "dolu-onceki-kaynak");
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    let parked: Vec<String> = fs::read_dir(&d.big)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("sozler.onceki"))
        .collect();
    assert_eq!(parked.len(), 1, "{parked:?}");
    assert_eq!(
        fs::read(d.big.join(&parked[0]).join("degerli.lrc")).unwrap(),
        b"degerli"
    );
    assert!(report.message.contains("silinmedi"));
}

#[test]
fn bozuk_veritabani_kenara_alinir_ve_geri_yukleme_yapilir() {
    let d = dirs("bozuk-db");
    fs::write(
        d.big.join("library.sqlite3"),
        b"bu bir sqlite dosyasi degil, bozuk icerik......",
    )
    .unwrap();
    let file = good_backup("bozuk-db-kaynak");
    let report = restore_into(&d, &file);
    assert!(report.ok, "{}", report.message);
    assert!(report.message.contains("bozuktu"), "{}", report.message);
    let aside: Vec<String> = file_names(&d.big)
        .into_iter()
        .filter(|n| n.starts_with("library.sqlite3.bozuk-"))
        .collect();
    assert_eq!(aside.len(), 1);
    assert!(fs::read(d.big.join(&aside[0]))
        .unwrap()
        .starts_with(b"bu bir sqlite"));
    assert_eq!(read_playlists(&open(&d)).len(), 2);
}

#[test]
fn bos_calistirma_isareti_sahte_yarida_kesildi_uyarisi_vermez() {
    let d = dirs("bos-isaret");
    write(&d.big.join(RUNNING_RESTORE), b"");
    assert!(apply_pending(&d).is_none());
    assert!(!d.big.join(RUNNING_RESTORE).exists());
}

#[test]
fn guvenli_mod_geri_yuklemede_yalnizca_sikilasir() {
    let make = |name: &str, backup_safe: bool, now_safe: Option<bool>| -> String {
        let src = dirs(&format!("{name}-src"));
        write(
            &src.roaming.join("settings.json"),
            format!(r#"{{"visualSafe":{backup_safe},"audioDelayMs":40}}"#).as_bytes(),
        );
        let file = temp_path(&format!("{name}.lyraska-yedek"));
        backup_of(&src, &file);
        let dst = dirs(&format!("{name}-dst"));
        if let Some(safe) = now_safe {
            write(
                &dst.roaming.join("settings.json"),
                format!(r#"{{"visualSafe":{safe}}}"#).as_bytes(),
            );
        }
        assert!(restore_into(&dst, &file).ok);
        fs::read_to_string(dst.roaming.join("settings.json")).unwrap()
    };
    let value = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    // Şimdi açık, yedekte kapalı: açık kalır; öteki ayar yedekten gelir.
    let a = value(&make("gm-a", false, Some(true)));
    assert_eq!(a["visualSafe"], true);
    assert_eq!(a["audioDelayMs"], 40);
    // Yedekte açık, şimdi kapalı: açılır.
    assert_eq!(value(&make("gm-b", true, Some(false)))["visualSafe"], true);
    // İkisi de kapalı: yedekteki gibi.
    assert_eq!(
        value(&make("gm-c", false, Some(false)))["visualSafe"],
        false
    );
    // Şimdi ayar dosyası yok: yedek aynen.
    assert_eq!(value(&make("gm-d", false, None))["visualSafe"], false);
}

#[test]
fn kapsam_disi_dosyalar_silinmez_yeni_klasore_tasinir() {
    let d = old_state("kapsam");
    write(&d.big.join("sozler/alt/ic.txt"), b"ic");
    staged_backup(&d, "kapsam-kaynak");
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert_eq!(fs::read(d.big.join("sozler/alt/ic.txt")).unwrap(), b"ic");
    assert!(!d.big.join("sozler.onceki").exists());
}

#[test]
fn kapsam_disi_dosya_tasinamazsa_eski_klasor_korunur() {
    let d = old_state("kapsam-cakisma");
    // Yedekteki dosyayla aynı adlı alt klasör: taşınamaz.
    let src = populated("kapsam-cakisma-src");
    let name = fs::read_dir(src.big.join("sozler"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    write(&d.big.join("sozler").join(&name).join("ic.txt"), b"ic");
    let file = temp_path("kapsam-cakisma.lyraska-yedek");
    backup_of(&src, &file);
    stage(&file, &d.big).unwrap();
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert_eq!(
        fs::read(d.big.join("sozler.onceki").join(&name).join("ic.txt")).unwrap(),
        b"ic"
    );
    assert!(
        report.message.contains("sozler.onceki"),
        "{}",
        report.message
    );
}

#[test]
fn baslayan_nokta_gecerli_ad_ayrilmis_aygit_adlari_degil() {
    use super::container::valid_file_name as ok;
    assert!(ok(".38 Special.json"));
    assert!(ok(".gizli"));
    assert!(!ok(".") && !ok("..") && !ok("a.") && !ok("a "));
    for bad in [
        "CON",
        "con.lrc",
        "NUL",
        "nul.txt",
        "Prn",
        "AUX.x",
        "COM1",
        "com9.json",
        "LPT1",
        "lpt9.a",
    ] {
        assert!(!ok(bad), "{bad}");
    }
    for good in ["COM0", "COM10", "CONSOLE", "nulled.txt", "LPT"] {
        assert!(ok(good), "{good}");
    }
    // Kapta da reddedilir.
    let path = temp_path("rezerve.lyraska-yedek");
    raw_container(
        &path,
        &[
            raw_entry(USER_DATA_ENTRY, &user_json()),
            raw_entry("sozler/NUL.txt", b"x"),
        ],
        1,
        1,
    );
    assert!(matches!(open_verified(&path), Err(BackupError::Invalid(_))));
    // Nokta ile başlayan gerçek dosya yedeğe girer, geri yüklenir, silinmez.
    let src = populated("nokta-src");
    write(&src.roaming.join("isaretler/.38 Special.json"), b"{}");
    let file = temp_path("nokta.lyraska-yedek");
    backup_of(&src, &file);
    assert!(names(&file).contains(&"isaretler/.38 Special.json".to_owned()));
    let dst = dirs("nokta-dst");
    assert!(restore_into(&dst, &file).ok);
    assert!(dst.roaming.join("isaretler/.38 Special.json").is_file());
}

#[test]
fn basarisiz_geri_yuklemeler_iyi_otomatik_yedekleri_itmez() {
    let d = old_state("budama-basarisiz");
    let auto = d.big.join(AUTO_DIR);
    for i in 0..AUTO_KEEP {
        write(
            &auto.join(format!(
                "Lyraska-otomatik-yedek-2020-01-0{i}.{FILE_EXTENSION}"
            )),
            b"x",
        );
    }
    for round in 0..3 {
        staged_backup(&d, &format!("budama-kaynak-{round}"));
        set_faults(&[("err-swap", false)]);
        assert!(!apply_pending(&d).unwrap().ok);
        set_faults(&[]);
    }
    assert_eq!(file_names(&auto).len(), AUTO_KEEP);
    // Başarılı geri yüklemede en eskisi gider.
    staged_backup(&d, "budama-kaynak-son");
    assert!(apply_pending(&d).unwrap().ok);
    let left = file_names(&auto);
    assert_eq!(left.len(), AUTO_KEEP);
    assert!(!left.iter().any(|n| n.contains("2020-01-00")));
}

#[test]
fn otomatik_yedekler_boyut_sinirini_asmaz_en_yenisi_kalir() {
    let dir = temp_path("boyut").with_extension("");
    let name = |i: usize| format!("Lyraska-otomatik-yedek-2026-01-0{i}-000000.{FILE_EXTENSION}");
    for i in 0..3 {
        write(&dir.join(name(i)), &[0u8; 100]);
    }
    assert_eq!(prune_auto_with(&dir, None, 150), 2);
    assert_eq!(file_names(&dir), vec![name(2)]);
    // Tek yedek sınırı aşsa da silinmez.
    assert_eq!(prune_auto_with(&dir, None, 1), 0);
}

#[test]
fn ag_yollari_dosya_sistemine_sorulmaz() {
    for unc in [
        r"\\sunucu\paylasim\a.flac",
        "//sunucu/paylasim/a.flac",
        r"\\?\UNC\sunucu\a.flac",
        r"\\.\pipe\x",
    ] {
        assert!(!userdata::playlist_exists(unc), "{unc}");
    }
    let file = temp_path("var.flac");
    fs::write(&file, b"x").unwrap();
    assert!(userdata::playlist_exists(&file.to_string_lossy()));
}

#[test]
fn buyuk_gecmis_yedegi_makul_surede_okunur() {
    let d = dirs("buyuk");
    let conn = open(&d);
    conn.execute_batch("INSERT INTO play_tracks (id, path) VALUES (1, '/m/a.flac');")
        .unwrap();
    {
        let tx = conn.unchecked_transaction().unwrap();
        let mut stmt = tx
            .prepare(
                "INSERT INTO plays (track, started_at, tz_offset, heard_ms, end_reason, start_reason)
                 VALUES (1, ?1, 0, 1000, 1, 1)",
            )
            .unwrap();
        for i in 0..200_000 {
            stmt.execute([i]).unwrap();
        }
        drop(stmt);
        tx.commit().unwrap();
    }
    let start = std::time::Instant::now();
    let data = userdata::export(&conn).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(data.plays.len(), 200_000);
    // Kütüphane kilidi bu süre boyunca tutulur: 200 bin dinleme için hata ayıklama derlemesinde
    // bile birkaç saniyeden az olmalı.
    assert!(elapsed < std::time::Duration::from_secs(5), "{elapsed:?}");
}

// ---- Yeniden inceleme bulguları ----

/// Eski durumda kapsam dışı bir dosya (alt klasör) bulunan hedef.
fn old_state_with_extra(name: &str) -> DataDirs {
    let d = old_state(name);
    write(&d.big.join("sozler/alt/ic.txt"), b"ic");
    d
}

fn assert_extra_intact(d: &DataDirs, what: &str) {
    assert_eq!(
        fs::read(d.big.join("sozler/alt/ic.txt")).unwrap_or_default(),
        b"ic",
        "{what}: kapsam dışı dosya kaybolmamalı"
    );
}

#[test]
fn veritabani_hatasinda_kapsam_disi_dosyalar_kaybolmaz() {
    let d = old_state_with_extra("kapsam-err-db");
    let before = snapshot(&d);
    staged_backup(&d, "kapsam-err-db-kaynak");
    set_faults(&[("err-db", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok);
    assert_extra_intact(&d, "err-db");
    assert_eq!(snapshot(&d), before);
    assert_no_leftovers(&d);
}

#[test]
fn degisimden_sonra_kesilirse_geri_almada_kapsam_disi_dosyalar_kaybolmaz() {
    let d = old_state_with_extra("kapsam-crash-swaps");
    staged_backup(&d, "kapsam-crash-swaps-kaynak");
    set_faults(&[("crash-after-swaps", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[]);
    let report = apply_pending(&d).unwrap();
    assert!(report.message.contains("geri alındı"), "{}", report.message);
    assert_extra_intact(&d, "crash-after-swaps");
    assert_no_leftovers(&d);
}

#[test]
fn veritabanindan_sonra_kesilirse_ileri_tamamlamada_kapsam_disi_dosyalar_tasinir() {
    let d = old_state_with_extra("kapsam-crash-db");
    let new = staged_backup(&d, "kapsam-crash-db-kaynak");
    set_faults(&[("crash-after-db", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[]);
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert_extra_intact(&d, "crash-after-db");
    assert_eq!(snapshot(&d).lists, new.lists);
    // Eski kopyalar otomatik yedekte durduğu için temizlenir ve bu söylenir; kalıntı yok.
    assert!(
        report.message.contains("otomatik yedekte"),
        "{}",
        report.message
    );
    assert_no_leftovers(&d);
    // Tekrar açılışta bir şey söylenmez.
    assert!(apply_pending(&d).is_none());
}

#[test]
fn veritabani_izi_okunamazsa_tahmin_edilmez_hicbir_seye_dokunulmaz() {
    for corrupt in [false, true] {
        let d = old_state(&format!("iz-okunamaz-{corrupt}"));
        staged_backup(&d, &format!("iz-okunamaz-kaynak-{corrupt}"));
        set_faults(&[("crash-after-swaps", true)]);
        assert!(apply_pending(&d).is_none());
        set_faults(&[]);
        let swapped = snapshot(&d);
        if corrupt {
            fs::write(
                d.big.join("library.sqlite3"),
                b"bozuk bozuk bozuk bozuk bozuk bozuk bozuk",
            )
            .unwrap();
        } else {
            set_faults(&[("err-db-marker", false)]);
        }
        // Yeni bir geri yükleme de bekliyor: uygulanmamalı.
        let probe = good_backup(&format!("iz-okunamaz-ikinci-{corrupt}"));
        stage(&probe, &d.big).unwrap();
        let report = apply_pending(&d).unwrap();
        set_faults(&[]);
        assert!(!report.ok, "{}", report.message);
        assert!(
            report.message.contains("hiçbir şeye dokunulmadı"),
            "{}",
            report.message
        );
        assert!(report.message.contains("uygulanmadı"), "{}", report.message);
        assert!(
            report.auto_backup.is_some(),
            "otomatik yedek yolu verilmeli"
        );
        assert!(d.big.join(format!("{JOURNAL_NAME}.sorunlu")).is_file());
        assert!(!d.big.join(PENDING_RESTORE).exists());
        assert!(file_names(&d.big).iter().any(|n| n.contains(".askida")));
        // Klasörlere dokunulmadı: değişim sonrası hâlindeler (geri alınmadı, tahmin yok).
        if !corrupt {
            assert_eq!(snapshot(&d).lyrics, swapped.lyrics);
        }
    }
}

#[test]
fn hata_yolunda_bozuk_veritabaninin_kenara_alindigi_da_soylenir() {
    let d = dirs("bozuk-db-hata");
    fs::write(
        d.big.join("library.sqlite3"),
        b"bozuk bozuk bozuk bozuk bozuk bozuk bozuk",
    )
    .unwrap();
    write(&d.big.join("sozler/eski.lrc"), b"eski");
    staged_backup(&d, "bozuk-db-hata-kaynak");
    set_faults(&[("err-swap", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok);
    assert!(report.message.contains("Verilerinize dokunulmadı"));
    assert!(report.message.contains("bozuktu"), "{}", report.message);
    assert!(file_names(&d.big)
        .iter()
        .any(|n| n.starts_with("library.sqlite3.bozuk-")));
    assert_eq!(fs::read(d.big.join("sozler/eski.lrc")).unwrap(), b"eski");
}

#[test]
fn mevcut_veri_okunamazsa_geri_yukleme_baslamaz() {
    let d = old_state("export-hata");
    let before = snapshot(&d);
    staged_backup(&d, "export-hata-kaynak");
    set_faults(&[("err-export", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok, "{} {:?}", report.message, file_names(&d.big));
    assert!(
        report.message.contains("Verilerinize dokunulmadı"),
        "{}",
        report.message
    );
    assert!(report.message.contains("okunamadığı"), "{}", report.message);
    assert_eq!(snapshot(&d), before);
    assert!(file_names(&d.big.join(AUTO_DIR)).is_empty());
    assert_no_leftovers(&d);
}

#[test]
fn kalinti_uyarisi_bir_kez_verilir() {
    let d = old_state("kalinti-bir-kez");
    write(&d.big.join("kapaklar.onceki/baska.png"), b"baska");
    assert!(apply_pending(&d)
        .unwrap()
        .message
        .contains("kapaklar.onceki"));
    assert!(apply_pending(&d).is_none(), "ikinci açılışta susmalı");
    assert!(
        d.big.join("kapaklar.onceki/baska.png").is_file(),
        "silinmemeli"
    );
}

#[test]
fn basarisiz_rapor_kapatilana_kadar_kalir_basarili_bir_kez_gelir() {
    let d = old_state("rapor-kalici");
    staged_backup(&d, "rapor-kalici-kaynak");
    set_faults(&[("err-swap", false)]);
    let first = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!first.ok);
    assert!(take_report(&d.big).is_some());
    assert!(take_report(&d.big).is_some(), "başarısız rapor kalır");
    // İkinci başarısızlık öncekini ezmez, ekler.
    staged_backup(&d, "rapor-kalici-kaynak2");
    set_faults(&[("err-db", false)]);
    apply_pending(&d).unwrap();
    set_faults(&[]);
    let both = take_report(&d.big).unwrap();
    assert!(
        both.message.contains("err-swap") && both.message.contains("err-db"),
        "{}",
        both.message
    );
    clear_report(&d.big);
    assert!(take_report(&d.big).is_none());
    // Başarılı rapor bir kez gelir.
    staged_backup(&d, "rapor-kalici-kaynak3");
    assert!(apply_pending(&d).unwrap().ok);
    assert!(take_report(&d.big).is_some());
    assert!(take_report(&d.big).is_none());
}

#[test]
fn sorunlu_gunluk_uzerine_yazilmaz() {
    let d = old_state("sorunlu-eski");
    write(
        &d.big.join(format!("{JOURNAL_NAME}.sorunlu")),
        b"eski sorunlu",
    );
    // Okunamayan günlük.
    write(&d.big.join(JOURNAL_NAME), b"bu json degil");
    let report = apply_pending(&d).unwrap();
    assert!(!report.ok);
    assert_eq!(
        fs::read(d.big.join(format!("{JOURNAL_NAME}.sorunlu"))).unwrap(),
        b"eski sorunlu"
    );
    assert!(d.big.join(format!("{JOURNAL_NAME}.sorunlu-1")).is_file());
}

#[test]
fn otomatik_yedek_dogrulanamazsa_eski_kopyalar_silinmez() {
    for broken in [true, false] {
        let d = old_state(&format!("dogrula-{broken}"));
        let new = staged_backup(&d, &format!("dogrula-kaynak-{broken}"));
        set_faults(&[("crash-after-db", true)]);
        assert!(apply_pending(&d).is_none());
        set_faults(&[]);
        let auto = file_names(&d.big.join(AUTO_DIR));
        assert_eq!(auto.len(), 1);
        let auto_path = d.big.join(AUTO_DIR).join(&auto[0]);
        if broken {
            // Dosya var ama kesik: doğrulama başarısız olmalı.
            let bytes = fs::read(&auto_path).unwrap();
            fs::write(&auto_path, &bytes[..bytes.len() / 2]).unwrap();
        }
        let report = apply_pending(&d).unwrap();
        assert!(report.ok, "{}", report.message);
        assert_eq!(snapshot(&d).lists, new.lists);
        let olds = fs::read_dir(&d.big)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".onceki"))
            .count();
        if broken {
            assert!(
                olds > 0,
                "doğrulanamayan yedek varken eski kopyalar silinmemeli"
            );
            assert!(report.message.contains("silinmedi"), "{}", report.message);
        } else {
            assert_eq!(olds, 0);
        }
    }
}

#[test]
fn okunamayan_izde_mesaj_bilinen_durumu_soyler() {
    let d = old_state("bilinen-durum");
    staged_backup(&d, "bilinen-durum-kaynak");
    set_faults(&[("crash-after-swaps", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[("err-db-marker", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok);
    assert!(report.auto_backup.is_some());
    assert!(
        report.message.contains("Bilinen durum") && report.message.contains(".onceki"),
        "{}",
        report.message
    );
}

#[test]
fn tasima_yarida_kesilip_kurtarmada_tekrar_calisinca_dosyalar_tek_kopya_kalir() {
    let d = old_state("tasima-yarim");
    write(&d.big.join("sozler/a/bir.txt"), b"bir");
    write(&d.big.join("sozler/b/iki.txt"), b"iki");
    let new = staged_backup(&d, "tasima-yarim-kaynak");
    set_faults(&[("crash-after-db", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[]);
    // Taşıma yarıda kesilmiş gibi: "a" taşınmış, "b" henüz eski klasörde.
    fs::rename(d.big.join("sozler.onceki/a"), d.big.join("sozler/a")).unwrap();
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert_eq!(fs::read(d.big.join("sozler/a/bir.txt")).unwrap(), b"bir");
    assert_eq!(fs::read(d.big.join("sozler/b/iki.txt")).unwrap(), b"iki");
    assert_eq!(snapshot(&d).lists, new.lists);
    assert!(
        !d.big.join("sozler.onceki/b").exists(),
        "taşınmış olmalı, ikinci kopya kalmamalı"
    );
    assert_no_leftovers(&d);
}

// ---- Son bağımsız incelemenin bulguları ----

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[test]
fn esleme_tutamagi_yazma_izinli_acilir() {
    // Windows'ta `FlushFileBuffers` yazma izni ister: salt okunur açılan dosyada `sync_all`
    // "erişim engellendi" döner ve yedek hazırlama, günlük yazma hep başarısız olur. Linux'ta
    // `fsync` salt okunurda da çalıştığı için yazma izni `set_len` (ftruncate) ile sınanır.
    let path = temp_path("esleme.bin");
    fs::write(&path, b"icerik").unwrap();
    let handle = sync_handle(&path).unwrap();
    handle
        .set_len(6)
        .expect("eşleme tutamağı yazma izinli olmalı");
    handle.sync_all().unwrap();
    drop(handle);
    assert_eq!(fs::read(&path).unwrap(), b"icerik");
}

#[test]
fn budama_az_once_alinan_otomatik_yedegi_silmez() {
    // (a) Kullanıcı kendi yedeklerini bu klasöre koymuş (adları "Lyraska-yedek-…", otomatiklerden
    // sonra sıralanır); (b) saat geride: eski otomatik yedeklerin adı "gelecekte".
    let cases: [(&str, Vec<String>); 2] = [
        (
            "budama-kullanici",
            (0..AUTO_KEEP)
                .map(|i| format!("Lyraska-yedek-2026-01-0{i}.{FILE_EXTENSION}"))
                .collect(),
        ),
        (
            "budama-saat",
            (0..AUTO_KEEP)
                .map(|i| format!("Lyraska-otomatik-yedek-2099-01-0{i}-000000.{FILE_EXTENSION}"))
                .collect(),
        ),
    ];
    for (name, files) in cases {
        let d = old_state(name);
        let auto = d.big.join(AUTO_DIR);
        for file in &files {
            write(&auto.join(file), b"x");
        }
        staged_backup(&d, &format!("{name}-kaynak"));
        let report = apply_pending(&d).unwrap();
        assert!(report.ok, "{name}: {}", report.message);
        let path = PathBuf::from(report.auto_backup.clone().expect("otomatik yedek raporda"));
        assert!(
            path.is_file(),
            "{name}: az önce alınan otomatik yedek silinmemeli ({})",
            report.message
        );
        assert_eq!(
            open_verified(&path).unwrap().data.playlists[0].name,
            "Eski liste"
        );
        if name == "budama-kullanici" {
            // Kullanıcının kendi dosyaları otomatik yedek değildir: hiçbiri silinmez.
            for file in &files {
                assert!(auto.join(file).is_file(), "{file}");
            }
        } else {
            assert_eq!(file_names(&auto).len(), AUTO_KEEP);
        }
    }
}

#[test]
fn guvenli_mod_bozuk_yedek_ayariyla_kapanmaz() {
    let deep = format!("{}1{}", "[".repeat(200), "]".repeat(200));
    let cases: Vec<Vec<u8>> = vec![
        b"[1,2]".to_vec(),
        b"cop { degil json".to_vec(),
        b"\"metin\"".to_vec(),
        deep.clone().into_bytes(),
        format!(r#"{{"visualSafe":false,"derin":{deep}}}"#).into_bytes(),
    ];
    for (i, backup_settings) in cases.into_iter().enumerate() {
        let src = dirs(&format!("gm-bozuk-src-{i}"));
        write(&src.roaming.join("settings.json"), &backup_settings);
        let file = temp_path(&format!("gm-bozuk-{i}.lyraska-yedek"));
        backup_of(&src, &file);
        let dst = dirs(&format!("gm-bozuk-dst-{i}"));
        write(
            &dst.roaming.join("settings.json"),
            br#"{"visualSafe":true}"#,
        );
        assert!(restore_into(&dst, &file).ok, "{i}");
        let store = crate::settings::SettingsStore::open(&dst.roaming.join("settings.json"));
        assert!(store.get().visual_safe, "{i}: güvenli mod kapanmamalı");
    }
}

#[test]
fn veritabani_islenip_klasor_degisimi_diske_yazilmadiysa_ileri_tamamlanir() {
    let d = old_state("ileri-eski-yerinde");
    let new = staged_backup(&d, "ileri-eski-yerinde-kaynak");
    set_faults(&[("crash-after-db", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[]);
    // Elektrik kesintisi: veritabanı işlendi ama klasör adı değişimleri diske yazılmadı (Windows'ta
    // klasör eşlenemez). Hedefte eski içerik, yan kopya duruyor, `.onceki` yok.
    let mut targets: Vec<PathBuf> = super::container::FOLDERS
        .iter()
        .map(|f| folder_dir(&d, f))
        .collect();
    targets.push(d.roaming.join("settings.json"));
    targets.push(d.roaming.join(RESULTS_FILE_NAME));
    let mut undone = 0;
    for target in targets {
        let old = suffixed(&target, ".onceki");
        if old.exists() {
            fs::rename(&target, suffixed(&target, ".geri-yukleniyor")).unwrap();
            fs::rename(&old, &target).unwrap();
            undone += 1;
        }
    }
    assert!(undone >= 3, "{undone}");
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert_eq!(snapshot(&d), new);
    assert_no_leftovers(&d);
}

#[test]
fn gecici_erisim_engeli_yeniden_denenir() {
    // Windows'ta antivirüs yeni klasörü bir an tutunca ad değiştirme "erişim engellendi" döner.
    let d = old_state("erisim-engeli");
    let new = staged_backup(&d, "erisim-engeli-kaynak");
    set_denied(3);
    let report = apply_pending(&d).unwrap();
    set_denied(0);
    assert!(report.ok, "{}", report.message);
    assert_eq!(snapshot(&d), new);
    assert_no_leftovers(&d);
}

#[test]
fn bozuk_veritabaninin_yan_dosyasi_kenara_alinamazsa_ana_dosya_yerinde_kalir() {
    // Ana dosya kenara alındıktan sonra `-wal` adımı başarısız olur.
    let d = dirs("bozuk-wal");
    let garbage = b"bozuk bozuk bozuk bozuk bozuk bozuk bozuk".to_vec();
    fs::write(d.big.join("library.sqlite3"), &garbage).unwrap();
    write(&d.big.join("sozler/eski.lrc"), b"eski");
    staged_backup(&d, "bozuk-wal-kaynak");
    set_faults(&[("err-aside-wal", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok, "{} {:?}", report.message, file_names(&d.big));
    assert!(
        report.message.contains("Verilerinize dokunulmadı"),
        "{}",
        report.message
    );
    // "Dokunulmadı" doğru olsun: ana dosya yerine geri konmuş.
    assert_eq!(fs::read(d.big.join("library.sqlite3")).unwrap(), garbage);
    assert!(
        !file_names(&d.big)
            .iter()
            .any(|n| n.starts_with("library.sqlite3.bozuk-")),
        "{:?}",
        file_names(&d.big)
    );
    assert_eq!(fs::read(d.big.join("sozler/eski.lrc")).unwrap(), b"eski");
}

#[test]
fn otomatik_yedege_girmeyen_ayar_dosyasinin_eski_kopyasi_silinmez() {
    // 16 MB'tan büyük ayar dosyası otomatik yedeğe girmez: eski kopyası tek kopyadır.
    for crash in [false, true] {
        let name = format!("buyuk-ayar-{crash}");
        let d = old_state(&name);
        let big_settings = format!(
            r#"{{"visualSafe":false,"x":"{}"}}"#,
            "a".repeat(17 * 1024 * 1024)
        );
        write(&d.roaming.join("settings.json"), big_settings.as_bytes());
        staged_backup(&d, &format!("{name}-kaynak"));
        if crash {
            set_faults(&[("crash-after-db", true)]);
            assert!(apply_pending(&d).is_none());
            set_faults(&[]);
        }
        let report = apply_pending(&d).unwrap();
        assert!(report.ok, "{crash}: {}", report.message);
        let kept = d.roaming.join("settings.json.onceki");
        assert_eq!(
            fs::read(&kept).map(|b| b.len()).ok(),
            Some(big_settings.len()),
            "{crash}: {}",
            report.message
        );
        assert!(
            report.message.contains("settings.json.onceki"),
            "{crash}: {}",
            report.message
        );
    }
}

#[test]
fn yarim_kalan_otomatik_yedek_atigi_temizlenir() {
    let d = old_state("tmp-atik");
    let auto = d.big.join(AUTO_DIR);
    let leftover = auto.join(format!(
        "Lyraska-otomatik-yedek-2020-01-01-000000.{FILE_EXTENSION}.tmp"
    ));
    write(&leftover, b"yarim");
    let foreign = auto.join("benim-notum.tmp");
    write(&foreign, b"benim");
    staged_backup(&d, "tmp-atik-kaynak");
    assert!(apply_pending(&d).unwrap().ok);
    assert!(!leftover.exists());
    assert!(foreign.is_file(), "başkasının dosyasına dokunulmaz");
}

#[test]
fn gercek_disa_aktarma_hatasinda_geri_yukleme_baslamaz() {
    // Hata enjekte edilmeden: veritabanındaki gerçek bir okuma hatası (tamsayı sütunda metin).
    // Hatayı yutup boş veri yedekleyen bir değişiklik bu testi düşürür.
    let d = old_state("export-gercek");
    open(&d)
        .execute(
            "UPDATE playlists SET created = 'tarih degil' WHERE id = 1",
            [],
        )
        .unwrap();
    assert!(userdata::export(&open(&d)).is_err());
    let before = snapshot(&d);
    staged_backup(&d, "export-gercek-kaynak");
    let report = apply_pending(&d).unwrap();
    assert!(!report.ok, "{}", report.message);
    assert!(report.message.contains("okunamadığı"), "{}", report.message);
    assert_eq!(snapshot(&d), before);
    assert!(file_names(&d.big.join(AUTO_DIR)).is_empty());
    assert_no_leftovers(&d);
}

#[test]
fn yeniden_deneme_yalnizca_erisim_engelinde_ve_sinirli() {
    use std::io::{Error, ErrorKind};
    let zero = std::time::Duration::ZERO;
    // İlk iki deneme engellenir, üçüncüsü geçer.
    let mut calls = 0;
    let result = retry_denied(10, zero, || {
        calls += 1;
        if calls <= 2 {
            Err(Error::from(ErrorKind::PermissionDenied))
        } else {
            Ok(calls)
        }
    });
    assert_eq!(result.unwrap(), 3);
    // Başka hata yeniden denenmez.
    let mut calls = 0;
    let result: std::io::Result<()> = retry_denied(10, zero, || {
        calls += 1;
        Err(Error::from(ErrorKind::NotFound))
    });
    assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(calls, 1);
    // Engel sürerse en çok `attempts` kez denenir, son hata döner.
    let mut calls = 0;
    let result: std::io::Result<()> = retry_denied(4, zero, || {
        calls += 1;
        Err(Error::from(ErrorKind::PermissionDenied))
    });
    assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
    assert_eq!(calls, 4);
}

#[test]
fn budama_yeni_yedegi_saat_geride_olsa_da_en_yeni_sayar() {
    let dir = temp_path("budama-keep").with_extension("");
    let name = |s: &str| format!("Lyraska-otomatik-yedek-{s}.{FILE_EXTENSION}");
    for stamp in [
        "2099-01-01-000000",
        "2099-01-02-000000",
        "2099-01-02-000000-2",
    ] {
        write(&dir.join(name(stamp)), &[0u8; 100]);
    }
    write(
        &dir.join(format!("Lyraska-yedek-elle.{FILE_EXTENSION}")),
        &[0u8; 100],
    );
    let fresh = dir.join(name("2020-01-01-000000"));
    write(&fresh, &[0u8; 100]);
    // Boyut sınırı yalnızca yenisine yeter: öteki otomatikler gider, yenisi ve elle konan kalır.
    assert_eq!(prune_auto_with(&dir, Some(&fresh), 150), 3);
    assert_eq!(
        file_names(&dir),
        vec![
            name("2020-01-01-000000"),
            format!("Lyraska-yedek-elle.{FILE_EXTENSION}")
        ]
    );
    // Aynı saniyedeki sıra sayıyla karşılaştırılır ("-10" "-2"den yenidir).
    let dir = temp_path("budama-sira").with_extension("");
    for stamp in [
        "2026-01-01-000000-10",
        "2026-01-01-000000-2",
        "2026-01-01-000000",
    ] {
        write(&dir.join(name(stamp)), b"x");
    }
    assert_eq!(prune_auto_with(&dir, None, 1), 2);
    assert_eq!(file_names(&dir), vec![name("2026-01-01-000000-10")]);
}

// ---- İkinci bağımsız incelemenin bulguları ----

#[test]
fn salt_okunur_yedek_dosyasi_beklemeye_alinabilir_ve_uygulanir() {
    // Y1: `fs::copy` izinleri de kopyalar (Windows'ta salt okunur özniteliğini). Kopya salt okunur
    // kalırsa eşleme tutamağı yazma izniyle açılamaz (root olmayan kullanıcıda "Permission
    // denied"); root izinleri aştığı için bu ortamda açılış geçer, ama kopyanın salt okunur kalması
    // her kullanıcıda ölçülür. Windows'ta salt okunur bekleyen dosya ayrıca silinemezdi.
    let d = old_state("salt-okunur");
    let src = populated("salt-okunur-kaynak");
    let file = temp_path("salt-okunur.lyraska-yedek");
    backup_of(&src, &file);
    let mut perms = fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&file, perms).unwrap();
    let staged = stage(&file, &d.big);
    assert!(staged.is_ok(), "{:?}", staged.err().map(|e| e.to_string()));
    let pending = d.big.join(PENDING_RESTORE);
    assert!(
        !fs::metadata(&pending).unwrap().permissions().readonly(),
        "bekleyen kopya salt okunur kalmamalı"
    );
    // Kaynak dosyaya dokunulmaz.
    assert!(fs::metadata(&file).unwrap().permissions().readonly());
    let report = apply_pending(&d).unwrap();
    assert!(report.ok, "{}", report.message);
    assert!(!pending.exists() && !d.big.join(RUNNING_RESTORE).exists());
}

#[test]
fn park_adi_diske_yazilmadan_kesilirse_guncel_veri_silinmez() {
    // Y2 (inceleyenin senaryosu): önceki bir işten `sozler.onceki` (bayat) kalmış. Yeni geri yükleme
    // onu `sozler.onceki-1`'e park eder, günlüğü yazar; elektrik kesilir ve park ad değişikliği diske
    // yazılmamış olur. Açılışta `sozler` (güncel), `sozler.onceki` (bayat) ve yan kopya birlikte durur.
    let d = old_state("park-kesinti");
    write(&d.big.join("sozler.onceki/bayat.lrc"), b"bayat");
    staged_backup(&d, "park-kesinti-kaynak");
    set_faults(&[("crash-after-journal", true)]);
    // Kalıntı bildirimi döner; iş günlükten sonra kesildi.
    let _ = apply_pending(&d);
    set_faults(&[]);
    assert!(d.big.join(JOURNAL_NAME).is_file());
    fs::rename(d.big.join("sozler.onceki-1"), d.big.join("sozler.onceki")).unwrap();
    let report = apply_pending(&d).unwrap();
    assert!(!report.ok, "{}", report.message);
    assert!(
        report.message.contains("toparlanamadı"),
        "{}",
        report.message
    );
    assert!(
        !report.message.contains("hiçbir şey kaybolmadı"),
        "{}",
        report.message
    );
    // Güncel veri yerinde, bayat kalıntı da silinmedi.
    assert_eq!(
        fs::read(d.big.join("sozler/eski.lrc")).unwrap(),
        b"eski soz"
    );
    assert!(!d.big.join("sozler/bayat.lrc").exists());
    assert_eq!(
        fs::read(d.big.join("sozler.onceki/bayat.lrc")).unwrap(),
        b"bayat"
    );
    // Otomatik yedek silinmez ve raporda durur.
    let auto = PathBuf::from(report.auto_backup.clone().expect("otomatik yedek raporda"));
    assert!(open_verified(&auto).is_ok(), "{}", auto.display());
}

#[test]
fn windows_paylasim_ve_kilit_ihlali_gecici_engel_sayilir() {
    // K1: Windows'ta antivirüs dosyayı paylaşımsız tutunca ERROR_SHARING_VIOLATION (32) ya da
    // ERROR_LOCK_VIOLATION (33) döner; Rust bunları `PermissionDenied` saymayabilir.
    use std::io::{Error, ErrorKind};
    for code in [32, 33] {
        assert!(transient_denied(&Error::from_raw_os_error(code), true));
        // Başka platformda aynı sayı başka anlama gelir (Linux'ta 32 EPIPE).
        assert!(!transient_denied(&Error::from_raw_os_error(code), false));
    }
    assert!(transient_denied(
        &Error::from(ErrorKind::PermissionDenied),
        false
    ));
    assert!(!transient_denied(&Error::from(ErrorKind::NotFound), true));
    assert!(!transient_denied(&Error::from_raw_os_error(2), true));
}

#[test]
fn bekleyen_yedegin_calisma_isaretine_gecisi_de_yeniden_denenir() {
    // K1: bekleyen yedek → çalışma işareti ad değişikliği de geçici engelde yeniden denenir.
    let d = old_state("isaret-engel");
    staged_backup(&d, "isaret-engel-kaynak");
    set_denied(2);
    set_faults(&[("crash-before-journal", true)]);
    assert!(
        apply_pending(&d).is_none(),
        "engel geçince uygulama başlamalı"
    );
    set_faults(&[]);
    assert_eq!(denied_left(), 0, "engeller çalışma işaretinde tükenmeli");
    set_denied(0);
    assert!(d.big.join(RUNNING_RESTORE).is_file());
}

#[test]
fn kilit_yokken_yarim_is_bildirilir_ve_guvenli_mod_sikilasir() {
    // K2: tek örnek kilidi alınamadıysa yarım kalmış geri yükleme kurtarılmaz (başka kopya
    // verileri kullanıyor olabilir), ama kullanıcıya söylenir ve ekran güvenli modu bu açılışta
    // açılır (yarım ayar dosyası güvenli modu kapatmış olabilir). Veriye dokunulmaz.
    let d = old_state("kilitsiz");
    staged_backup(&d, "kilitsiz-kaynak");
    set_faults(&[("crash-after-swaps", true)]);
    assert!(apply_pending(&d).is_none());
    set_faults(&[]);
    let before: Vec<String> = file_names(&d.big);
    let report = recovery_blocked(&d.big).expect("yarım iş bildirilmeli");
    assert!(!report.ok);
    assert!(report.message.contains("güvenli mod"), "{}", report.message);
    let mut after = file_names(&d.big);
    after.retain(|n| n != REPORT_FILE);
    assert_eq!(
        after, before,
        "veriye dokunulmamalı (yalnızca rapor yazılır)"
    );
    for folder in ["sozler", "sozler.onceki", "kapaklar", "kapaklar.onceki"] {
        assert!(d.big.join(folder).is_dir(), "{folder} yerinde kalmalı");
    }
    assert!(d.big.join(JOURNAL_NAME).is_file(), "günlük yerinde kalmalı");
    assert!(!take_report(&d.big).unwrap().ok, "rapor arayüze gitmeli");
    // Kilit alınabilen açılışta kurtarma yapılır.
    let report = apply_pending(&d).unwrap();
    assert!(
        report.message.contains("yarıda kesilmişti"),
        "{}",
        report.message
    );
    // Yarım iş yoksa bildirim yok (bekleyen yedek tek başına yarım iş değildir).
    let clean = old_state("kilitsiz-temiz");
    staged_backup(&clean, "kilitsiz-temiz-kaynak");
    assert!(recovery_blocked(&clean.big).is_none());
    write(&clean.big.join(RUNNING_RESTORE), b"");
    assert!(
        recovery_blocked(&clean.big).is_none(),
        "boş işaret yarım iş değil"
    );
    write(&clean.big.join(RUNNING_RESTORE), b"x");
    assert!(recovery_blocked(&clean.big).is_some());
}

#[test]
fn bozuk_veritabani_kenara_alinip_geri_konamazsa_dokunulmadi_denmez() {
    // K3: ana dosya kenara alındı, `-wal` adımı başarısız, ana dosya da geri konamadı.
    let d = dirs("bozuk-geri-konamaz");
    fs::write(
        d.big.join("library.sqlite3"),
        b"bozuk bozuk bozuk bozuk bozuk bozuk bozuk",
    )
    .unwrap();
    staged_backup(&d, "bozuk-geri-konamaz-kaynak");
    set_faults(&[("err-aside-wal", false), ("err-aside-back", false)]);
    let report = apply_pending(&d).unwrap();
    set_faults(&[]);
    assert!(!report.ok);
    assert!(
        !report.message.contains("dokunulmadı"),
        "{}",
        report.message
    );
    assert!(
        report.message.contains("geri konamadı"),
        "{}",
        report.message
    );
    assert!(
        report.message.contains("library.sqlite3.bozuk-"),
        "{}",
        report.message
    );
}

// ---- Açılış sırası: geri yükleme, kaldığı yerden sürdürme ve "Birlikte aç" (`crate::early_start`) ----

/// Bu bilgisayarın oturum kaydı (çalma sırası ve konum), geri yüklemeden önceki eski kopyanın
/// kapanırken yazdığı gibi.
fn saved_session(d: &DataDirs) -> crate::session_state::SavedSession {
    let store = crate::session_state::SessionStore::open(&d.roaming.join("oturum.json"));
    let session = crate::session_state::SavedSession {
        paths: vec!["/m/a.flac".to_owned(), "/m/b.flac".to_owned()],
        index: 1,
        original: None,
        positions: None,
        position_secs: 12.0,
    };
    store.save(session.clone()).unwrap();
    store.finish(Some(("/m/b.flac", 95.5)));
    crate::session_state::SavedSession {
        position_secs: 95.5,
        ..session
    }
}

fn session_bytes(d: &DataDirs) -> (Vec<u8>, Vec<u8>) {
    (
        fs::read(d.roaming.join("oturum.json")).unwrap(),
        fs::read(d.roaming.join("oturum-konum.json")).unwrap(),
    )
}

fn song_file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    write(&path, b"x");
    path
}

#[test]
fn acilis_geri_yukleme_oturum_kaydina_dokunmaz_birlikte_ac_dosyasi_once_gelir() {
    // Kilit alındı, bekleyen yedek var; ilk açılışın "Birlikte aç" dosyası ve geri yükleme sürerken
    // ikinci bir kopyanın kutuya bıraktığı istek var.
    let d = old_state("acilis");
    let session = saved_session(&d);
    let session_before = session_bytes(&d);
    let expected = staged_backup(&d, "acilis-kaynak");
    let songs = temp_path("acilis-sarkilar");
    let launched = song_file(&songs, "acilan.flac");
    let forwarded = song_file(&songs, "iletilen.flac");
    let mailbox = crate::launch::Mailbox::new(d.big.join("acma-kutusu"));
    mailbox.post(std::slice::from_ref(&forwarded)).unwrap();

    let start = crate::early_start(
        Some(&d),
        true,
        vec![launched.clone()],
        Some(mailbox.clone()),
        std::time::Duration::from_millis(5),
    );

    // Geri yükleme uygulandı; kilit alındığı için güvenli mod zorlanmaz.
    assert_eq!(snapshot(&d), expected);
    assert!(!d.big.join(PENDING_RESTORE).exists());
    assert!(!start.force_visual_safe);
    // Oturum kaydı yedeğin kapsamında değil: bayt bayt aynı kalır ve sürdürme onu kullanır
    // (yedekte oturum kaydı yoktur; eski kopyanın kapanırken yazdığı konumdan sürer).
    assert_eq!(session_bytes(&d), session_before);
    let restored = crate::session_state::SessionStore::open(&d.roaming.join("oturum.json"))
        .load(|_| true)
        .unwrap();
    assert_eq!(restored.session, Some(session));
    // "Birlikte aç": açılışın dosyası önce, geri yükleme sürerken kutuda bekleyen istek sonra
    // (alıcı geri yüklemeden sonra başladı; istek kaybolmadı). Dosya geldiği için arayüz sürdürmeyi
    // uygulamaz (`usePlayback`), kayıt yine silinmez.
    let text = |p: &PathBuf| p.to_str().unwrap().to_owned();
    let mut got = start.inbox.take();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while got.len() < 2 {
        assert!(
            std::time::Instant::now() < deadline,
            "istek alınmadı: {got:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        got.extend(start.inbox.take());
    }
    assert_eq!(got, vec![text(&launched), text(&forwarded)]);
    // Alıcı gelen kutusuyla yaşar, kapanışta durur.
    let receiver = start.receiver.expect("kilit alındıysa alıcı başlar");
    start.inbox.close();
    // Bitmezse test takılmaz, düşer.
    crate::audio::test_util::join_within(receiver, std::time::Duration::from_secs(5));
}

#[test]
fn acilis_kilitsizse_veriye_ve_kutuya_dokunulmaz_acilis_dosyasi_yine_gelir() {
    // Kilit dosyası açılamadı (G/Ç): başka bir kopya açık olabilir. Bekleyen yedek uygulanmaz,
    // yarım iş kurtarılmaz (güvenli mod bu açılış için açılır), kutu dinlenmez (kilidin sahibinin);
    // bu açılışın kendi dosyası yine çalar, oturum kaydı aynen kalır.
    let d = old_state("acilis-kilitsiz");
    saved_session(&d);
    let session_before = session_bytes(&d);
    staged_backup(&d, "acilis-kilitsiz-kaynak");
    write(&d.big.join(RUNNING_RESTORE), b"yarim");
    let before = snapshot(&d);
    let songs = temp_path("acilis-kilitsiz-sarkilar");
    let launched = song_file(&songs, "acilan.flac");
    let forwarded = song_file(&songs, "iletilen.flac");
    let mailbox = crate::launch::Mailbox::new(d.big.join("acma-kutusu"));
    let request = mailbox.post(std::slice::from_ref(&forwarded)).unwrap();

    let start = crate::early_start(
        Some(&d),
        false,
        vec![launched.clone()],
        Some(mailbox),
        std::time::Duration::from_millis(5),
    );

    assert!(start.force_visual_safe);
    assert!(start.receiver.is_none());
    assert_eq!(snapshot(&d), before);
    assert!(d.big.join(PENDING_RESTORE).is_file(), "yedek beklemeli");
    assert!(
        d.big.join(RUNNING_RESTORE).is_file(),
        "yarım iş kurtarılmamalı"
    );
    assert_eq!(session_bytes(&d), session_before);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(request.is_file(), "kilitsiz kopya kutudan istek almamalı");
    assert_eq!(
        start.inbox.take(),
        vec![launched.to_str().unwrap().to_owned()]
    );
    // Kullanıcıya söylenir (arayüz ana ekranda gösterir).
    assert!(take_report(&d.big).is_some_and(|r| !r.ok));
}

#[test]
fn acilis_alicisi_geri_yuklemeden_sonra_baslar() {
    // Geri yükleme sürerken ikinci kopyanın bıraktığı istek kutuda beklemeli (alınmış sayılmaz):
    // alıcı geri yüklemeden önce başlasaydı isteği alırdı. Geri yükleme adımı yerine, gerçek
    // geri yüklemeyi yapıp alıcıya kutuyu boşaltacak kadar (yoklama 1 ms, 200 kat) süre tanıyan
    // adım verilir: alıcı erken başladıysa istek bu sürede kesin alınır.
    let d = old_state("acilis-sira");
    let expected = staged_backup(&d, "acilis-sira-kaynak");
    let songs = temp_path("acilis-sira-sarkilar");
    let forwarded = song_file(&songs, "iletilen.flac");
    let mailbox = crate::launch::Mailbox::new(d.big.join("acma-kutusu"));
    let request = mailbox.post(std::slice::from_ref(&forwarded)).unwrap();
    let poll = std::time::Duration::from_millis(1);
    let waited_in_restore = std::cell::Cell::new(None);

    let start = crate::early_start_with(Some(&d), true, Vec::new(), Some(mailbox), poll, |dirs| {
        apply_pending(dirs);
        std::thread::sleep(poll * 200);
        waited_in_restore.set(Some(request.is_file()));
    });

    assert_eq!(
        waited_in_restore.get(),
        Some(true),
        "geri yükleme sürerken istek kutuda beklemeli (alıcı geri yüklemeden sonra başlar)"
    );
    assert_eq!(snapshot(&d), expected);
    // Geri yüklemeden sonra başlayan alıcı isteği alır.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut got = start.inbox.take();
    while got.is_empty() {
        assert!(std::time::Instant::now() < deadline, "istek alınmadı");
        std::thread::sleep(poll);
        got = start.inbox.take();
    }
    assert_eq!(got, vec![forwarded.to_str().unwrap().to_owned()]);
    start.inbox.close();
    crate::audio::test_util::join_within(
        start.receiver.expect("kilit alındıysa alıcı başlar"),
        std::time::Duration::from_secs(5),
    );
}
