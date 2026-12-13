//! Otomatik DJ katmanının testleri: girdi/çıktı dönüşümü, tohum, kilit, değiştirme, hata mesajları.

use super::*;
use crate::analysis::key::MusicalKey;
use crate::library::feature_card::{EnergySummary, FeatureCard};

const NOW: i64 = 1_800_000_000;

fn card(i: usize) -> FeatureCard {
    let energy = 0.15 + 0.8 * ((i * 7) % 20) as f32 / 20.0;
    FeatureCard {
        path: format!("/m/{i:03}.flac"),
        title: format!("Şarkı {i}"),
        artist: Some(format!("Sanatçı {}", i % 15)),
        album: None,
        album_artist: None,
        duration_secs: Some(200.0 + (i % 5) as f64 * 20.0),
        genres: Vec::new(),
        year: None,
        analyzed: true,
        bpm: Some(118.0 + (i % 7) as f64),
        dj_ready: true,
        meter_confidence: Some(0.9),
        meter: Some(4),
        aksak: false,
        intro_regular_bars: usize::MAX,
        bpm_rel_error: 1e-5,
        key: Some(MusicalKey::new(i % 12, i.is_multiple_of(2), 0.9)),
        loudness_lufs: Some(-9.0),
        energy: Some(EnergySummary {
            mean: energy,
            peak: energy,
            peak_at_secs: 60.0,
            intro_secs: 0.0,
            outro_secs: 0.0,
        }),
        drops: Vec::new(),
        has_lyric_timing: false,
        plays: 0,
        full_plays: 0,
        skips: 0,
        last_played: None,
        feedback: None,
    }
}

fn library(n: usize) -> Vec<FeatureCard> {
    (0..n).map(card).collect()
}

fn tracks(n: u32) -> DjRequest {
    DjRequest {
        tracks: Some(n),
        ..DjRequest::default()
    }
}

fn refs(set: &DjSet) -> Vec<DjStepRef> {
    set.steps
        .iter()
        .map(|s| DjStepRef {
            path: s.path.clone(),
            locked: s.locked,
            discovery: s.discovery,
        })
        .collect()
}

#[test]
fn istenen_sayida_adim_ve_sarki_bilgisi_doner() {
    let cards = library(60);
    let set = suggest(&cards, &tracks(8), &[], NOW, 7).unwrap();
    assert_eq!(set.steps.len(), 8);
    assert_eq!(set.seed, 7);
    for (i, step) in set.steps.iter().enumerate() {
        assert_eq!(step.position as usize, i);
        let c = cards.iter().find(|c| c.path == step.path).unwrap();
        assert_eq!(step.title, c.title);
        assert_eq!(step.artist, c.artist);
        assert_eq!(step.bpm, c.bpm);
        assert_eq!(step.key, c.key.map(|k| k.camelot_code()));
        assert_eq!(step.duration_secs, c.duration_secs);
        assert!(!step.explanation.is_empty());
    }
    let total: f64 = set.steps.iter().filter_map(|s| s.duration_secs).sum();
    assert!((set.total_secs - total).abs() < 1e-6);
    // Tını henüz karşılaştırılmıyor: set notu söyler.
    assert!(set.notes.iter().any(|n| n.contains("tınısı")));
}

#[test]
fn guvenilmeyen_ton_gosterilmez() {
    let mut cards = library(30);
    for c in &mut cards {
        c.key = Some(MusicalKey::new(3, true, 0.05));
    }
    let set = suggest(&cards, &tracks(5), &[], NOW, 1).unwrap();
    assert!(set.steps.iter().all(|s| s.key.is_none()));
}

#[test]
fn ayni_tohum_ayni_seti_verir_tohumsuz_istek_yeni_tohumu_dondurur() {
    let cards = library(60);
    let first = suggest(&cards, &tracks(8), &[], NOW, 11).unwrap();
    let again = suggest(
        &cards,
        &DjRequest {
            seed: Some(first.seed),
            ..tracks(8)
        },
        &[],
        NOW,
        99,
    )
    .unwrap();
    assert_eq!(first, again);
    // Tohum verilmezse çağıranın taze tohumu kullanılır ve döner.
    let fresh = suggest(&cards, &tracks(8), &[], NOW, 12345).unwrap();
    assert_eq!(fresh.seed, 12345);
}

#[test]
fn baslangic_sarkisi_ilk_ve_kilitli_olur() {
    let cards = library(60);
    let request = DjRequest {
        start: Some("/m/010.flac".to_owned()),
        ..tracks(6)
    };
    let set = suggest(&cards, &request, &[], NOW, 3).unwrap();
    assert_eq!(set.steps[0].path, "/m/010.flac");
    assert!(set.steps[0].locked);
}

#[test]
fn sure_istegi_dakikayi_saniyeye_cevirir() {
    let cards = library(80);
    let request = DjRequest {
        minutes: Some(30),
        ..DjRequest::default()
    };
    let set = suggest(&cards, &request, &[], NOW, 5).unwrap();
    // Süre yaklaşıktır: hedefin makul bir bandında.
    assert!(
        (1200.0..=2400.0).contains(&set.total_secs),
        "{}",
        set.total_secs
    );
}

#[test]
fn ne_sayi_ne_sure_varsayilan_uzunluk() {
    let cards = library(60);
    let set = suggest(&cards, &DjRequest::default(), &[], NOW, 5).unwrap();
    assert_eq!(set.steps.len(), DEFAULT_TRACKS as usize);
}

#[test]
fn bos_kutuphane_anlasilir_mesaj_verir() {
    let err = suggest(&[], &tracks(5), &[], NOW, 1).unwrap_err();
    assert_eq!(err, DjError::EmptyLibrary);
    assert!(err.to_string().contains("klasör ekleyin"));
}

#[test]
fn analizsiz_kutuphane_analizin_bitmesini_ister() {
    let mut cards = library(20);
    for c in &mut cards {
        c.analyzed = false;
        c.bpm = None;
    }
    let err = suggest(&cards, &tracks(5), &[], NOW, 1).unwrap_err();
    assert_eq!(err, DjError::NotAnalyzed);
    assert!(err
        .to_string()
        .contains("Set kurmak için şarkıların analizi bitmeli"));
}

#[test]
fn hepsi_yakinda_calindiysa_uygun_sarki_kalmadi_der() {
    let mut cards = library(20);
    for c in &mut cards {
        c.last_played = Some(NOW - 60);
    }
    assert_eq!(
        suggest(&cards, &tracks(5), &[], NOW, 1).unwrap_err(),
        DjError::NoCandidates
    );
}

#[test]
fn gecersiz_uzunluk_ve_sinirlar() {
    let cards = library(30);
    assert_eq!(
        suggest(&cards, &tracks(0), &[], NOW, 1).unwrap_err(),
        DjError::EmptyRequest
    );
    // Sınırın üstü sınıra çekilir (kütüphane yetmeyince set kısa kalır ama hata vermez).
    let set = suggest(&cards, &tracks(10_000), &[], NOW, 1).unwrap();
    assert!(set.steps.len() <= MAX_TRACKS as usize);
    // Geçersiz keşif oranı hata değil, sınıra çekilir.
    for exploration in [f64::NAN, -3.0, 9.0] {
        let request = DjRequest {
            exploration,
            ..tracks(5)
        };
        assert_eq!(
            suggest(&cards, &request, &[], NOW, 1).unwrap().steps.len(),
            5
        );
    }
}

#[test]
fn kilitler_korunur_ve_set_disindaki_kilit_anlasilir_hata_verir() {
    let cards = library(60);
    let first = suggest(&cards, &tracks(6), &[], NOW, 1).unwrap();
    let kept = first.steps[3].path.clone();
    let request = DjRequest {
        locks: vec![DjLock {
            position: 3,
            path: kept.clone(),
        }],
        ..tracks(6)
    };
    let set = suggest(&cards, &request, &[], NOW, 2).unwrap();
    assert_eq!(set.steps[3].path, kept);
    assert!(set.steps[3].locked);

    let outside = DjRequest {
        locks: vec![DjLock {
            position: 9,
            path: kept,
        }],
        ..tracks(6)
    };
    let err = suggest(&cards, &outside, &[], NOW, 2).unwrap_err();
    assert_eq!(err, DjError::LockOutOfRange(10));
    assert!(err.to_string().contains("10. sıradaki kilit"));
}

#[test]
fn bilinmeyen_baslangic_sarkisi_hata_verir() {
    let cards = library(30);
    let request = DjRequest {
        start: Some("/yok.flac".to_owned()),
        ..tracks(5)
    };
    // Çalan şarkı kütüphanede yoksa (sürükle-bırak) ham yol değil, anlaşılır mesaj gelir.
    let err = suggest(&cards, &request, &[], NOW, 1).unwrap_err();
    assert_eq!(err, DjError::StartNotInLibrary);
    assert!(!err.to_string().contains("/yok.flac"));
    assert!(err.to_string().contains("kütüphanede yok"));
}

#[test]
fn degistirirken_baslangic_gonderilse_bile_set_ilk_adimi_tasir() {
    let cards = library(60);
    let mut request = tracks(8);
    request.start = Some("/m/001.flac".to_owned());
    let set = suggest(&cards, &request, &[], NOW, 4).unwrap();
    // Çalan şarkı sonradan değişti: istek başka bir başlangıç taşısa da (kütüphanede olmasa da) çakışma olmaz.
    for start in ["/m/002.flac", "/yok.flac"] {
        request.start = Some(start.to_owned());
        let replaced = replace(&cards, &request, &[], &refs(&set), 3, NOW, 9).unwrap();
        assert_eq!(replaced.steps[0].path, "/m/001.flac");
        assert_ne!(replaced.steps[3].path, set.steps[3].path);
    }
}

#[test]
fn cok_uzun_set_degistirilemez() {
    let cards = library(60);
    let current: Vec<DjStepRef> = (0..=MAX_TRACKS as usize)
        .map(|i| DjStepRef {
            path: format!("/m/{:03}.flac", i % 60),
            locked: false,
            discovery: false,
        })
        .collect();
    let err = replace(&cards, &tracks(8), &[], &current, 1, NOW, 1).unwrap_err();
    assert_eq!(err, DjError::TooLong);
    assert!(err.to_string().contains("200"));
}

#[test]
fn kilitlerdeki_bilinmeyen_sarki_ham_yol_gostermez() {
    let cards = library(30);
    let request = DjRequest {
        locks: vec![DjLock {
            position: 1,
            path: "/yok.flac".to_owned(),
        }],
        ..tracks(5)
    };
    let err = suggest(&cards, &request, &[], NOW, 1).unwrap_err();
    assert!(matches!(err, DjError::UnknownTrack(_)));
    assert!(!err.to_string().contains("/yok.flac"));
}

#[test]
fn adim_degistirme_oncekileri_ve_kilitleri_korur() {
    let cards = library(60);
    let mut request = tracks(8);
    request.start = Some("/m/001.flac".to_owned());
    let set = suggest(&cards, &request, &[], NOW, 4).unwrap();
    let mut current = refs(&set);
    current[5].locked = true;

    let replaced = replace(&cards, &request, &[], &current, 3, NOW, 8).unwrap();
    assert_eq!(replaced.steps.len(), 8);
    for i in 0..3 {
        assert_eq!(replaced.steps[i].path, set.steps[i].path, "önceki {i}");
    }
    assert_ne!(replaced.steps[3].path, set.steps[3].path);
    assert_eq!(replaced.steps[5].path, set.steps[5].path);
    assert!(replaced.steps[5].locked);
    assert_eq!(replaced.seed, 8);
    // Bir şarkı sette iki kez geçmez.
    let mut paths: Vec<_> = replaced.steps.iter().map(|s| &s.path).collect();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 8);
}

#[test]
fn kilitli_ve_olmayan_adim_degistirilemez() {
    let cards = library(60);
    let set = suggest(&cards, &tracks(6), &[], NOW, 4).unwrap();
    let mut current = refs(&set);
    current[2].locked = true;
    assert_eq!(
        replace(&cards, &tracks(6), &[], &current, 2, NOW, 1).unwrap_err(),
        DjError::StepLocked
    );
    assert_eq!(
        replace(&cards, &tracks(6), &[], &current, 6, NOW, 1).unwrap_err(),
        DjError::NoSuchStep
    );
}

#[test]
fn istek_arayuzun_gonderdigi_json_bicimini_okur() {
    let json = r#"{"start":null,"tracks":8,"minutes":null,"curve":"singlePeak",
        "exploration":0.15,"locks":[{"position":2,"path":"/a.flac"}],"seed":null}"#;
    let request: DjRequest = serde_json::from_str(json).unwrap();
    assert_eq!(request.curve, DjCurve::SinglePeak);
    assert_eq!(request.tracks, Some(8));
    assert_eq!(request.locks[0].position, 2);
    let step: DjStepRef =
        serde_json::from_str(r#"{"path":"/a.flac","locked":true,"discovery":true}"#).unwrap();
    assert!(step.locked && step.discovery);
}

#[test]
fn secici_hatalari_anlasilir_mesaja_cevrilir() {
    assert_eq!(
        DjError::from(SelectError::StepLocked(2)),
        DjError::StepLocked
    );
    assert_eq!(
        DjError::from(SelectError::NoAlternative),
        DjError::NoAlternative
    );
    assert_eq!(
        DjError::StepLocked.to_string(),
        "Bu adım kilitli; değiştirmek için önce kilidi açın."
    );
    assert_eq!(
        DjError::NoAlternative.to_string(),
        "Bu adım için başka uygun şarkı bulunamadı; set olduğu gibi kaldı."
    );
}

#[test]
fn alternatifi_olmayan_adim_degistirilince_set_bozulmaz_hata_doner() {
    // Yalnızca setin şarkıları aday: bu sıraya başka şarkı yok.
    let cards = library(4);
    let set = suggest(&cards, &tracks(4), &[], NOW, 1).unwrap();
    let err = replace(&cards, &tracks(4), &[], &refs(&set), 3, NOW, 2).unwrap_err();
    assert_eq!(err, DjError::NoAlternative);
}

#[test]
fn degistirirken_onceki_kesif_adimlari_kesif_olarak_kalir() {
    let cards = library(80);
    let request = DjRequest {
        exploration: 1.0,
        ..tracks(10)
    };
    let set = suggest(&cards, &request, &[], NOW, 21).unwrap();
    let before: Vec<bool> = set.steps[..6].iter().map(|s| s.discovery).collect();
    assert!(before.iter().any(|&d| d), "keşif adımı yok: test anlamsız");
    let replaced = replace(&cards, &request, &[], &refs(&set), 6, NOW, 22).unwrap();
    let after: Vec<bool> = replaced.steps[..6].iter().map(|s| s.discovery).collect();
    assert_eq!(before, after);
    assert_eq!(&replaced.steps[..6], &set.steps[..6]);
}

#[test]
fn istek_en_cok_200_sarkiya_cekilir() {
    // Kütüphane sınırdan büyük: set sınırda durmalı (kütüphane yettiği için değil).
    let cards = library(MAX_TRACKS as usize + 40);
    let set = suggest(&cards, &tracks(MAX_TRACKS + 300), &[], NOW, 1).unwrap();
    assert_eq!(set.steps.len(), MAX_TRACKS as usize);
    // Sınırdaki set "Buradan değiştir"e de açıktır.
    let replaced = replace(&cards, &tracks(MAX_TRACKS), &[], &refs(&set), 5, NOW, 2).unwrap();
    assert_eq!(replaced.steps.len(), MAX_TRACKS as usize);
}

#[test]
fn olagan_kullanici_durumlari_program_hatasi_sayilmaz() {
    // Kullanıcının karşılaşabileceği durumlar: günlüğe hata diye yazılmaz.
    for situation in [
        DjError::EmptyLibrary,
        DjError::NotAnalyzed,
        DjError::NoCandidates,
        DjError::UnknownTrack("/m/x.flac".to_owned()),
        DjError::StartNotInLibrary,
        DjError::TooLong,
        DjError::LockOutOfRange(3),
        DjError::ConflictingLocks,
        DjError::StepLocked,
        DjError::NoAlternative,
    ] {
        assert!(!situation.is_fault(), "{situation:?}");
    }
    // Arayüzün göndermemesi gereken istekler program hatasıdır: günlüğe yazılır.
    for fault in [DjError::NoSuchStep, DjError::EmptyRequest] {
        assert!(fault.is_fault(), "{fault:?}");
    }
}

/// Hedef enerji eğrisinin tablosu: arayüz önizlemesi (`autoDj.ts` `curveTarget`) aynı değerleri
/// vermeli. Tablo buradan üretilir (`src/lib/bindings/DjCurveTargets.json`, ts-rs gibi; CI üretilenin
/// depodakiyle aynı olduğunu denetler) ve arayüz testi (`autoDj.test.ts`) ona bağlıdır.
#[test]
fn egri_tablosu_arayuz_icin_uretilir() {
    let curves = [
        DjCurve::Flat,
        DjCurve::Rising,
        DjCurve::Wave,
        DjCurve::PeakMiddle,
        DjCurve::SinglePeak,
    ];
    // Uçların dışı da: konum 0..1'e kırpılır.
    let positions: Vec<f64> = std::iter::once(-0.5)
        .chain((0..=20).map(|i| f64::from(i) / 20.0))
        .chain([0.7499, 1.5])
        .collect();
    let rows: Vec<serde_json::Value> = curves
        .iter()
        .map(|&curve| {
            let targets: Vec<f64> = positions
                .iter()
                .map(|&x| EnergyCurve::from(curve).target(x))
                .collect();
            serde_json::json!({ "curve": curve, "targets": targets })
        })
        .collect();
    let table = serde_json::json!({ "positions": positions, "curves": rows });
    let mut text = serde_json::to_string_pretty(&table).unwrap();
    text.push('\n');
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../src/lib/bindings/DjCurveTargets.json");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&path, &text).unwrap();
    }
    // Eğrinin bilinen noktaları (tablo boş ya da kaymış üretilmesin).
    let single = &rows[4]["targets"];
    assert_eq!(rows[4]["curve"], "singlePeak");
    assert!(
        (single[16].as_f64().unwrap() - 0.9).abs() < 1e-12,
        "x = 0,75 zirve"
    );
    assert!(
        (single[0].as_f64().unwrap() - 0.25).abs() < 1e-12,
        "x < 0 kırpılır"
    );
}

/// Kısa şarkılı (120 sn) kütüphane: 600 dakika = 300 şarkı; set sınırı 200.
fn short_library(n: usize) -> Vec<FeatureCard> {
    (0..n)
        .map(|i| FeatureCard {
            duration_secs: Some(120.0),
            ..card(i)
        })
        .collect()
}

fn minutes(m: u32) -> DjRequest {
    DjRequest {
        minutes: Some(m),
        ..DjRequest::default()
    }
}

#[test]
fn sureyle_istenen_set_200_sarkiyi_asmaz_ve_degistirilebilir() {
    let cards = short_library(400);
    let request = minutes(MAX_MINUTES);
    let set = suggest(&cards, &request, &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), MAX_TRACKS as usize);
    // Kullanıcıya dürüst not: istenen süre ve kurulan setin gerçek süresi.
    assert!(
        set.notes.iter().any(|n| n.contains("600 dakika")
            && n.contains("200 şarkı")
            && n.contains("6 sa 40 dk")),
        "{:?}",
        set.notes
    );
    // "Buradan değiştir" bu sette de çalışır: ilk, orta ve son adım.
    for index in [0, 100, MAX_TRACKS as usize - 1] {
        let replaced = replace(&cards, &request, &[], &refs(&set), index, NOW, 9).unwrap();
        assert_eq!(replaced.steps.len(), MAX_TRACKS as usize, "{index}");
        assert_eq!(&replaced.steps[..index], &set.steps[..index]);
        assert_ne!(replaced.steps[index].path, set.steps[index].path);
    }
}

#[test]
fn sureyle_sinir_tam_200_ve_201() {
    let cards = short_library(400);
    // 400 dk / 2 dk = tam 200: not yok (istenen karşılandı).
    let set = suggest(&cards, &minutes(400), &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), 200);
    assert!(
        !set.notes.iter().any(|n| n.contains("dakika istendi")),
        "{:?}",
        set.notes
    );
    // 402 dk = 201 şarkı: sınıra çekilir ve söylenir.
    let set = suggest(&cards, &minutes(402), &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), 200);
    assert!(
        set.notes.iter().any(|n| n.contains("402 dakika istendi")),
        "{:?}",
        set.notes
    );
}

#[test]
fn sureyle_istekte_sinirdaki_kilit_korunur_otesindeki_anlasilir_hata_verir() {
    let cards = short_library(400);
    // Son sıradaki (200.) kilit sette kalır.
    let mut request = minutes(MAX_MINUTES);
    request.locks = vec![DjLock {
        position: MAX_TRACKS - 1,
        path: "/m/007.flac".to_owned(),
    }];
    let set = suggest(&cards, &request, &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), MAX_TRACKS as usize);
    let last = &set.steps[MAX_TRACKS as usize - 1];
    assert!(last.locked);
    assert_eq!(last.path, "/m/007.flac");
    // Kilitli son adım değiştirilemez; ondan önceki değiştirilir, kilit yerinde kalır.
    assert_eq!(
        replace(
            &cards,
            &request,
            &[],
            &refs(&set),
            MAX_TRACKS as usize - 1,
            NOW,
            4
        )
        .unwrap_err(),
        DjError::StepLocked
    );
    let replaced = replace(
        &cards,
        &request,
        &[],
        &refs(&set),
        MAX_TRACKS as usize - 2,
        NOW,
        4,
    )
    .unwrap();
    assert_eq!(replaced.steps.len(), MAX_TRACKS as usize);
    assert_eq!(replaced.steps[MAX_TRACKS as usize - 1].path, "/m/007.flac");
    // 201. sıradaki kilit set dışındadır.
    request.locks[0].position = MAX_TRACKS;
    assert_eq!(
        suggest(&cards, &request, &[], NOW, 3).unwrap_err(),
        DjError::LockOutOfRange(MAX_TRACKS as usize + 1)
    );
}

// --- Havuz: setin şarkılarının seçildiği yer (albüm, sanatçı, liste, tür, yıl, klasör) ---

/// 60 şarkılık kütüphane: 0–9 "Gece" albümü (tek sanatçı), 10–29 "rock" ve 1990'lar, gerisi "pop"
/// ve 2010'lar; 40–59 `D:\Müzik\Rock\` altında.
fn pooled_library() -> Vec<FeatureCard> {
    (0..60)
        .map(|i| {
            let mut c = card(i);
            if i < 10 {
                c.album = Some("Gece".into());
                c.album_artist = Some("Ay Işığı".into());
                c.artist = Some("Ay Işığı".into());
            }
            c.genres = vec![if (10..30).contains(&i) { "Rock" } else { "Pop" }.into()];
            c.year = Some(if (10..30).contains(&i) {
                1990 + (i % 10) as u16
            } else {
                2015
            });
            if i >= 40 {
                c.path = format!("D:\\Müzik\\Rock\\{i:03}.flac");
            }
            c
        })
        .collect()
}

fn pooled(pool: DjPool, n: u32) -> DjRequest {
    DjRequest { pool, ..tracks(n) }
}

fn paths(set: &DjSet) -> Vec<&str> {
    set.steps.iter().map(|s| s.path.as_str()).collect()
}

#[test]
fn albumden_set_yalnizca_albumun_sarkilarini_alir_tek_sanatci_engel_olmaz() {
    let cards = pooled_library();
    let pool = DjPool::Album {
        album: "Gece".into(),
        artist: Some("Ay Işığı".into()),
    };
    let set = suggest(&cards, &pooled(pool, 8), &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), 8, "tek sanatçılı albüm de set verir");
    for p in paths(&set) {
        let i: usize = p[3..6].parse().unwrap();
        assert!(i < 10, "albüm dışı şarkı: {p}");
    }
}

#[test]
fn kucuk_havuz_yetmezse_notta_havuzun_adi_gecer() {
    let cards = pooled_library();
    let pool = DjPool::Album {
        album: "Gece".into(),
        artist: Some("Ay Işığı".into()),
    };
    let set = suggest(&cards, &pooled(pool, 20), &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), 10);
    assert!(
        set.notes
            .iter()
            .any(|n| n.starts_with("Albüm yetmedi: 20 yerine 10")),
        "{:?}",
        set.notes
    );
    // Süreyle istekte de söylenir (eskiden kısa set sessiz kalıyordu).
    let pool = DjPool::Album {
        album: "Gece".into(),
        artist: Some("Ay Işığı".into()),
    };
    let request = DjRequest {
        pool,
        minutes: Some(120),
        ..DjRequest::default()
    };
    let set = suggest(&cards, &request, &[], NOW, 3).unwrap();
    assert_eq!(set.steps.len(), 10);
    assert!(
        set.notes
            .iter()
            .any(|n| n.starts_with("Albüm yetmedi: 120 dakika yerine")),
        "{:?}",
        set.notes
    );
}

#[test]
fn butun_kutuphane_suresi_yetince_kisa_set_notu_cikmaz() {
    let set = suggest(
        &library(60),
        &DjRequest {
            minutes: Some(30),
            ..DjRequest::default()
        },
        &[],
        NOW,
        3,
    )
    .unwrap();
    assert!(
        !set.notes.iter().any(|n| n.contains("yetmedi")),
        "{:?}",
        set.notes
    );
}

#[test]
fn sanatci_tur_yil_ve_klasor_havuzlari() {
    let cards = pooled_library();
    let artist = suggest(
        &cards,
        &pooled(
            DjPool::Artist {
                artist: "Ay Işığı".into(),
            },
            5,
        ),
        &[],
        NOW,
        1,
    )
    .unwrap();
    assert!(paths(&artist)
        .iter()
        .all(|p| p[3..6].parse::<usize>().unwrap() < 10));

    // Tür: büyük-küçük harf ve boşluk farkı yok sayılır.
    let genre = suggest(
        &cards,
        &pooled(
            DjPool::Genre {
                genre: " ROCK ".into(),
            },
            12,
        ),
        &[],
        NOW,
        1,
    )
    .unwrap();
    assert_eq!(genre.steps.len(), 12);
    assert!(paths(&genre)
        .iter()
        .all(|p| (10..30).contains(&p[3..6].parse::<usize>().unwrap())));

    // Yıl aralığı ters verilse de aynı; uçlar dahil.
    let years = suggest(
        &cards,
        &pooled(
            DjPool::Years {
                from: 1995,
                to: 1990,
            },
            30,
        ),
        &[],
        NOW,
        1,
    )
    .unwrap();
    for s in &years.steps {
        let i: usize = s.path[3..6].parse().unwrap();
        assert!((10..30).contains(&i) && i % 10 <= 5, "{}", s.path);
    }
    assert_eq!(years.steps.len(), 12, "1990–1995: 12 şarkı");

    // Klasör: ayraç ve harf farkı yok sayılır, alt klasörler dahil.
    let folder = suggest(
        &cards,
        &pooled(
            DjPool::Folder {
                path: "d:/müzik/rock/".into(),
            },
            30,
        ),
        &[],
        NOW,
        1,
    )
    .unwrap();
    assert_eq!(folder.steps.len(), 20);
    assert!(paths(&folder)
        .iter()
        .all(|p| p.starts_with("D:\\Müzik\\Rock\\")));
}

#[test]
fn klasor_eslesmesi_bilesen_sinirinda() {
    assert!(in_folder("D:\\Müzik\\Rock\\a.flac", "D:\\Müzik\\Rock"));
    assert!(in_folder("D:\\Müzik\\Rock\\Eski\\a.flac", "d:/MÜZIK/rock"));
    // NTFS'te "İ" ile "i" ayrı harftir: "Kİtap" klasörü "kitap"ı kapsamaz (bağımsız inceleme).
    assert!(!in_folder("D:\\kitap\\a.flac", "D:\\Kİtap"));
    assert!(!in_folder("D:\\Müzik\\Rock 2\\a.flac", "D:\\Müzik\\Rock"));
    assert!(!in_folder("D:\\Müzik\\Rock", "D:\\Müzik\\Rock"));
    assert!(!in_folder("D:\\a.flac", ""));
    assert!(!in_folder("D:\\a.flac", "\\"));
}

#[test]
fn calma_listesi_havuzu_komutun_verdigi_yollari_kullanir() {
    let cards = pooled_library();
    let listed: Vec<String> = [3, 17, 25, 33, 41]
        .iter()
        .map(|&i| cards[i].path.clone())
        .collect();
    let set = suggest(
        &cards,
        &pooled(DjPool::Playlist { id: 7 }, 10),
        &listed,
        NOW,
        2,
    )
    .unwrap();
    let mut got: Vec<String> = set.steps.iter().map(|s| s.path.clone()).collect();
    got.sort();
    let mut want = listed.clone();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn baslangic_ve_kilit_havuz_disinda_olabilir_geri_kalan_havuzdan() {
    let cards = pooled_library();
    let start = cards[35].path.clone(); // pop, albüm dışı
    let lock = cards[50].path.clone();
    let request = DjRequest {
        start: Some(start.clone()),
        locks: vec![DjLock {
            position: 4,
            path: lock.clone(),
        }],
        ..pooled(
            DjPool::Album {
                album: "Gece".into(),
                artist: Some("Ay Işığı".into()),
            },
            6,
        )
    };
    let set = suggest(&cards, &request, &[], NOW, 9).unwrap();
    assert_eq!(set.steps[0].path, start);
    assert_eq!(set.steps[4].path, lock);
    for (i, s) in set.steps.iter().enumerate() {
        if i != 0 && i != 4 {
            assert!(s.path[3..6].parse::<usize>().unwrap() < 10, "{}", s.path);
        }
    }

    // Değiştirme de havuzdan seçer; setin havuz dışı şarkıları yerinde kalır.
    let replaced = replace(&cards, &request, &[], &refs(&set), 2, NOW, 5).unwrap();
    assert_eq!(replaced.steps[0].path, start);
    assert_eq!(replaced.steps[4].path, lock);
    assert!(replaced.steps[2].path[3..6].parse::<usize>().unwrap() < 10);
}

#[test]
fn bos_ya_da_analizsiz_havuz_anlasilir_hata_verir() {
    let mut cards = pooled_library();
    let nowhere = DjPool::Genre {
        genre: "caz".into(),
    };
    let err = suggest(&cards, &pooled(nowhere, 5), &[], NOW, 1).unwrap_err();
    assert_eq!(err, DjError::EmptyPool);
    assert!(!err.is_fault());
    for c in cards.iter_mut().take(10) {
        c.analyzed = false;
    }
    let album = DjPool::Album {
        album: "Gece".into(),
        artist: Some("Ay Işığı".into()),
    };
    assert_eq!(
        suggest(&cards, &pooled(album, 5), &[], NOW, 1).unwrap_err(),
        DjError::EmptyPool
    );
    // Silinmiş liste: komut boş yol listesi verir (`commands::dj_playlist`).
    assert_eq!(
        suggest(&cards, &pooled(DjPool::Playlist { id: 99 }, 5), &[], NOW, 1).unwrap_err(),
        DjError::EmptyPool
    );
}

#[test]
fn havuzsuz_eski_istek_butun_kutuphaneyi_kullanir() {
    let json = r#"{"start":null,"tracks":5,"minutes":null,"curve":"rising","exploration":0.1,"locks":[],"seed":3}"#;
    let request: DjRequest = serde_json::from_str(json).unwrap();
    assert_eq!(request.pool, DjPool::Library);
    let tagged: DjPool =
        serde_json::from_str(r#"{"kind":"album","album":"Gece","artist":null}"#).unwrap();
    assert_eq!(
        tagged,
        DjPool::Album {
            album: "Gece".into(),
            artist: None
        }
    );
}

#[test]
fn havuz_degisince_degistirme_sonraki_adimlari_yeni_havuzdan_secer() {
    // Bağımsız inceleme: eski setin havuz dışı şarkıları sonraki adımlara geri seçiliyordu.
    let cards = pooled_library();
    for seed in 0..10 {
        let set = suggest(&cards, &tracks(10), &[], NOW, seed).unwrap();
        let album = DjRequest {
            pool: DjPool::Album {
                album: "Gece".into(),
                artist: Some("Ay Işığı".into()),
            },
            ..tracks(10)
        };
        let replaced = replace(&cards, &album, &[], &refs(&set), 1, NOW, seed + 100).unwrap();
        assert_eq!(
            replaced.steps[0].path, set.steps[0].path,
            "önceki adım yerinde"
        );
        for s in &replaced.steps[1..] {
            let i: usize = s.path[3..6].parse().unwrap_or(99);
            assert!(i < 10, "tohum {seed}: havuz dışı {}", s.path);
        }
    }
}

#[test]
fn sureleri_farkli_buyuk_kutuphanede_sure_isteginde_yanlis_yetmedi_notu_yok() {
    // Bağımsız inceleme: süre düzeltmesi daha kısa sayıda kalınca "Kütüphane yetmedi" çıkıyordu.
    let cards: Vec<FeatureCard> = (0..400)
        .map(|i| {
            let mut c = card(i);
            c.artist = Some(format!("Sanatçı {}", i % 97));
            c.duration_secs = Some(60.0 + ((i * 37) % 85) as f64 * 10.0);
            c
        })
        .collect();
    for minutes in [15, 30, 45, 60, 90, 120, 180] {
        for seed in 0..12 {
            let request = DjRequest {
                minutes: Some(minutes),
                ..DjRequest::default()
            };
            let set = suggest(&cards, &request, &[], NOW, seed).unwrap();
            assert!(
                !set.notes.iter().any(|n| n.contains("yetmedi")),
                "{minutes} dk, tohum {seed}: {:?}",
                set.notes
            );
        }
    }
}

#[test]
fn havuz_secenekleri_havuz_eslesmesiyle_ayni_sayar() {
    let mut cards = pooled_library();
    cards[0].analyzed = false; // albümde 10 şarkı, 7'si hazır
    cards[1].feedback = Some(-1); // "bir daha çalma": sete girmez (bağımsız inceleme)
    cards[2].bpm = Some(f64::NAN); // tempo yok sayılır
    cards[11].genres = vec!["ROCK".into(), "rock ".into()]; // aynı tür iki kez sayılmaz
    cards[12].album = Some("  ".into()); // boş ad seçenek olmaz
    cards[12].year = Some(1975);
    let choices = pool_choices(&cards);

    let gece = choices.albums.iter().find(|a| a.name == "Gece").unwrap();
    assert_eq!(
        (gece.artist.as_deref(), gece.tracks, gece.ready),
        (Some("Ay Işığı"), 10, 7)
    );
    assert!(choices.albums.iter().all(|a| !a.name.trim().is_empty()));
    let ay = choices
        .artists
        .iter()
        .find(|a| a.name == "Ay Işığı")
        .unwrap();
    assert_eq!((ay.tracks, ay.ready), (10, 7));

    assert_eq!(choices.genres.len(), 2);
    let rock = choices.genres.iter().find(|g| g.name == "Rock").unwrap();
    assert_eq!(rock.tracks, 20, "yazım farkı tek tür, en sık yazım ad");
    assert_eq!(
        (choices.first_year, choices.last_year),
        (Some(1975), Some(2015))
    );

    // Her seçeneğin sayısı o havuzun gerçekten içerdiği şarkı sayısıdır.
    let listed = HashSet::new();
    for g in &choices.genres {
        let pool = DjPool::Genre {
            genre: g.name.clone(),
        };
        let n = cards.iter().filter(|c| pool.contains(c, &listed)).count() as u32;
        assert_eq!(n, g.tracks, "{}", g.name);
    }
    for a in &choices.albums {
        let pool = DjPool::Album {
            album: a.name.clone(),
            artist: a.artist.clone(),
        };
        let n = cards.iter().filter(|c| pool.contains(c, &listed)).count() as u32;
        assert_eq!(n, a.tracks, "{}", a.name);
    }
    assert_eq!(pool_choices(&[]), DjPoolChoices::default());
}
