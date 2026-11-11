//! Seçicinin testleri: sentetik kütüphane (bilinen tempo, ton, enerji) ve saf puan terimleri.

use std::time::Instant;

use super::score::{
    camelot_score, key_score, pair_hardness, repeat_penalty, tempo_relation, tempo_score, KeyKind,
};
use super::*;
use crate::analysis::key::MusicalKey;
use crate::library::feature_card::{EnergySummary, FeatureCard};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

/// Tohumlu, bağımlılıksız rastgele sayı üreteci (SplitMix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

/// Kartı elle kurmak için boş, analizli ve DJ'e hazır şarkı.
fn plain(path: &str, artist: &str, bpm: f64, energy: f32) -> FeatureCard {
    FeatureCard {
        path: path.to_owned(),
        title: path.to_owned(),
        artist: Some(artist.to_owned()),
        album: None,
        album_artist: None,
        duration_secs: Some(240.0),
        genres: Vec::new(),
        year: None,
        analyzed: true,
        bpm: Some(bpm),
        dj_ready: true,
        meter_confidence: Some(0.9),
        key: Some(MusicalKey::new(0, true, 0.9)),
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

/// Sentetik kütüphane: tempo 80–170, enerji 0,1–0,95, rastgele ton; %10 DJ'e hazır değil, %10
/// ölçü güveni düşük; `n / 6` sanatçı; çoğu hiç çalınmamış, bir kısmının dinleme geçmişi var.
fn library(n: usize, seed: u64) -> Vec<FeatureCard> {
    let mut rng = Rng(seed);
    let artists = (n / 6).max(2) as u64;
    (0..n)
        .map(|i| {
            let artist = format!("Sanatçı {}", rng.next() % artists);
            let mut card = plain(
                &format!("/m/{i:05}.flac"),
                &artist,
                rng.range(80.0, 170.0),
                rng.range(0.1, 0.95) as f32,
            );
            card.duration_secs = Some(rng.range(180.0, 300.0));
            card.dj_ready = rng.unit() > 0.1;
            card.meter_confidence = Some(if rng.unit() < 0.1 { 0.3 } else { 0.8 });
            let confidence = if rng.unit() < 0.15 {
                0.2
            } else {
                rng.range(0.5, 0.95)
            };
            card.key = Some(MusicalKey::new(
                (rng.next() % 12) as usize,
                rng.unit() < 0.5,
                confidence,
            ));
            card.loudness_lufs = Some(-9.0 + rng.range(-3.0, 3.0));
            if rng.unit() < 0.3 {
                card.plays = (rng.next() % 20) as u32 + 1;
                card.full_plays = (f64::from(card.plays) * rng.unit()) as u32;
                card.skips = card.plays - card.full_plays;
                card.last_played = Some(NOW - (rng.range(0.1, 90.0) * DAY as f64) as i64);
            }
            card
        })
        .collect()
}

fn request(tracks: usize, seed: u64) -> SelectionRequest {
    SelectionRequest::new(SetLength::Tracks(tracks), seed, NOW)
}

fn energy_of(cards: &[FeatureCard], set: &SelectedSet) -> Vec<f64> {
    set.steps
        .iter()
        .map(|s| {
            let card = cards.iter().find(|c| c.path == s.path).unwrap();
            f64::from(card.energy.as_ref().unwrap().mean)
        })
        .collect()
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}

fn curve_values(curve: EnergyCurve, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| curve.target(i as f64 / (n - 1) as f64))
        .collect()
}

fn card_of<'a>(cards: &'a [FeatureCard], path: &str) -> &'a FeatureCard {
    cards.iter().find(|c| c.path == path).unwrap()
}

// ---- Kabul (S4) ----

#[test]
fn secilen_setin_enerjisi_hedef_egriyle_en_az_0_8_iliskili() {
    let cards = library(300, 1);
    for curve in [
        EnergyCurve::SinglePeak,
        EnergyCurve::Rising,
        EnergyCurve::Wave,
        EnergyCurve::PeakMiddle,
    ] {
        for seed in 1..=3 {
            let mut req = request(24, seed);
            req.curve = curve;
            let set = select_set(&cards, &req).unwrap();
            assert_eq!(set.steps.len(), 24);
            let r = pearson(&energy_of(&cards, &set), &curve_values(curve, 24));
            println!("korelasyon {} tohum {seed}: {r:.3}", curve.label());
            assert!(
                r >= 0.8,
                "{} tohum {seed}: korelasyon {r:.3}",
                curve.label()
            );
        }
    }
}

#[test]
fn varsayilan_egri_yukselen_tek_tepedir() {
    assert_eq!(EnergyCurve::default(), EnergyCurve::SinglePeak);
    let req = request(10, 1);
    assert_eq!(req.curve, EnergyCurve::SinglePeak);
    assert!((req.exploration - 0.15).abs() < 1e-12);
    let curve = curve_values(EnergyCurve::SinglePeak, 21);
    let peak = curve
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    assert_eq!(peak, 15, "zirve setin dörtte üçünde");
    assert!(curve[20] < curve[15] && curve[0] < curve[5]);
}

#[test]
fn duz_egride_enerji_ortada_kalir() {
    let cards = library(300, 2);
    let mut req = request(20, 3);
    req.curve = EnergyCurve::Flat;
    let set = select_set(&cards, &req).unwrap();
    let mean_dev: f64 = energy_of(&cards, &set)
        .iter()
        .map(|e| (e - 0.55).abs())
        .sum::<f64>()
        / 20.0;
    assert!(mean_dev < 0.12, "ortalama sapma {mean_dev:.3}");
}

#[test]
fn art_arda_ayni_sanatci_yok() {
    let cards = library(300, 4);
    for seed in 1..=10 {
        let set = select_set(&cards, &request(60, seed)).unwrap();
        assert_eq!(set.steps.len(), 60);
        for pair in set.steps.windows(2) {
            let a = card_of(&cards, &pair[0].path).artist.as_ref().unwrap();
            let b = card_of(&cards, &pair[1].path).artist.as_ref().unwrap();
            assert_ne!(
                a, b,
                "tohum {seed}: art arda aynı sanatçı ({})",
                pair[1].position
            );
        }
    }
}

#[test]
fn sette_ayni_sarki_iki_kez_yok() {
    let cards = library(300, 5);
    let set = select_set(&cards, &request(60, 2)).unwrap();
    let mut paths = set.paths();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), 60);
}

#[test]
fn zor_cift_orani_yuzde_ondan_az() {
    let cards = library(300, 6);
    let (mut hard, mut pairs) = (0, 0);
    for seed in 1..=10 {
        let set = select_set(&cards, &request(30, seed)).unwrap();
        // Kaynak: sayıyı seçicinin kendi bayrağına değil, bağımsız olarak çiftlerden say.
        let counted = set
            .steps
            .windows(2)
            .filter(|w| is_hard_pair(card_of(&cards, &w[0].path), card_of(&cards, &w[1].path)))
            .count();
        assert_eq!(
            counted, set.hard_pairs,
            "bayrak ile bağımsız sayım uyuşmalı"
        );
        hard += counted;
        pairs += set.steps.len() - 1;
    }
    let ratio = hard as f64 / pairs as f64;
    println!("zor çift oranı: {hard}/{pairs} = {:.1}%", ratio * 100.0);
    assert!(ratio <= 0.10, "zor çift oranı {:.1}%", ratio * 100.0);
}

#[test]
fn ayni_tohum_ayni_sonuc_baska_tohum_baska_sonuc() {
    let cards = library(300, 7);
    let a = select_set(&cards, &request(30, 42)).unwrap();
    let b = select_set(&cards, &request(30, 42)).unwrap();
    assert_eq!(a, b);
    let c = select_set(&cards, &request(30, 43)).unwrap();
    assert_ne!(a.paths(), c.paths());
}

/// 40 000 şarkılık sentetik kütüphanede 60 şarkılık setin süresi. Sınır konmaz (bulut makinesi, test
/// profili: opt-level 1); ölçülen süre `--nocapture` çıktısındadır.
#[test]
fn kirk_bin_sarkida_altmis_sarkilik_set_olculur() {
    let cards = library(40_000, 8);
    let started = Instant::now();
    let set = select_set(&cards, &request(60, 1)).unwrap();
    let elapsed = started.elapsed();
    println!(
        "40 000 şarkıda 60 şarkılık set: {:.2} sn (zor çift {}, ilk: {})",
        elapsed.as_secs_f64(),
        set.hard_pairs,
        set.steps[0].explanation
    );
    assert_eq!(set.steps.len(), 60);
    for pair in set.steps.windows(2) {
        let a = card_of(&cards, &pair[0].path).artist.as_ref().unwrap();
        let b = card_of(&cards, &pair[1].path).artist.as_ref().unwrap();
        assert_ne!(a, b);
    }
    let r = pearson(
        &energy_of(&cards, &set),
        &curve_values(EnergyCurve::SinglePeak, 60),
    );
    println!("40 000 şarkıda korelasyon: {r:.3}");
    assert!(r >= 0.8);
}

// ---- Açıklama, kilit, değiştirme ----

#[test]
fn her_adimin_turkce_aciklamasi_ve_puan_bilesenleri_var() {
    let cards = library(300, 9);
    let set = select_set(&cards, &request(12, 5)).unwrap();
    for step in &set.steps {
        assert!(step.explanation.ends_with('.'), "{}", step.explanation);
        assert!(step.explanation.contains("BPM"), "{}", step.explanation);
        assert!(step.explanation.contains("enerji"), "{}", step.explanation);
        assert_eq!(step.parts.timbre, None, "tını vektörü yok");
        let sum = step.parts.tempo
            + step.parts.key
            + step.parts.energy_continuity
            + step.parts.hard_pair
            + step.parts.preference
            + step.parts.target_fit
            + step.parts.repeat
            + step.parts.artist
            + step.parts.discovery
            + step.parts.boundary;
        assert!((sum - step.parts.total).abs() < 1e-9);
    }
    // İlk adımda çift terimleri yok; sonrakilerde tempo ve ton açıklanır.
    assert_eq!(set.steps[0].parts.tempo, 0.0);
    assert!(set.steps[0].explanation.starts_with("Set açılışı"));
    assert!(set.steps[1].explanation.to_lowercase().contains("tempo"));
    assert!(set
        .notes
        .iter()
        .any(|n| n.contains("Tını benzerliği henüz yok")));
}

#[test]
fn baslangic_sarkisi_ilk_adim_olur_ve_etiketlenir() {
    let cards = library(300, 10);
    let mut req = request(15, 1);
    req.start = Some(cards[17].path.clone());
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[0].path, cards[17].path);
    assert!(set.steps[0].locked);
    assert!(set.steps[0].explanation.starts_with("Başlangıç şarkısı"));
    assert!(!set.steps[1].locked);
}

#[test]
fn kilitli_sarkilar_yerinde_kalir() {
    let cards = library(300, 11);
    let mut req = request(20, 2);
    req.locks = vec![
        Lock {
            position: 5,
            path: cards[40].path.clone(),
        },
        Lock {
            position: 12,
            path: cards[41].path.clone(),
        },
    ];
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[5].path, cards[40].path);
    assert_eq!(set.steps[12].path, cards[41].path);
    assert!(set.steps[5].locked && set.steps[12].locked && !set.steps[6].locked);
    assert!(set.steps[5].explanation.starts_with("Kilitli şarkı"));
    let mut paths = set.paths();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), 20, "kilitli şarkı başka yerde de seçilmez");
}

#[test]
fn sirayi_degistir_oncekileri_korur_eskisini_secmez() {
    let cards = library(300, 12);
    let req = request(20, 3);
    let set = select_set(&cards, &req).unwrap();
    let replaced = replace_step(&cards, &req, &set, 8).unwrap();
    assert_eq!(replaced.steps.len(), 20);
    assert_eq!(replaced.paths()[..8], set.paths()[..8]);
    assert_ne!(replaced.steps[8].path, set.steps[8].path);
    for pair in replaced.steps.windows(2) {
        let a = card_of(&cards, &pair[0].path).artist.as_ref().unwrap();
        let b = card_of(&cards, &pair[1].path).artist.as_ref().unwrap();
        assert_ne!(a, b);
    }
    assert_eq!(
        replace_step(&cards, &req, &set, 99),
        Err(SelectError::NoSuchStep(99))
    );
}

#[test]
fn kilitli_adim_degistirilemez_ve_diger_kilitler_korunur() {
    let cards = library(300, 13);
    let mut req = request(16, 4);
    req.locks = vec![
        Lock {
            position: 3,
            path: cards[7].path.clone(),
        },
        Lock {
            position: 12,
            path: cards[8].path.clone(),
        },
    ];
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(
        replace_step(&cards, &req, &set, 3),
        Err(SelectError::ConflictingLocks)
    );
    let replaced = replace_step(&cards, &req, &set, 6).unwrap();
    assert_eq!(replaced.steps[3].path, cards[7].path);
    assert_eq!(replaced.steps[12].path, cards[8].path);
}

#[test]
fn sure_istegi_hedefe_yakin_biter() {
    let cards = library(300, 14);
    let target = 3600.0;
    let req = SelectionRequest::new(SetLength::Seconds(target), 1, NOW);
    let set = select_set(&cards, &req).unwrap();
    assert!(
        (set.total_secs - target).abs() <= 300.0,
        "süre {:.0} sn, hedef {target:.0}",
        set.total_secs
    );
}

#[test]
fn kesif_orani_adim_sayisini_belirler() {
    let mut cards = library(300, 15);
    for c in &mut cards {
        c.plays = 0;
        c.full_plays = 0;
        c.skips = 0;
        c.last_played = None;
    }
    let mut req = request(41, 6);
    req.exploration = 0.0;
    let none = select_set(&cards, &req).unwrap();
    assert_eq!(none.steps.iter().filter(|s| s.discovery).count(), 0);
    req.exploration = 0.25;
    let some = select_set(&cards, &req).unwrap();
    let count = some.steps.iter().filter(|s| s.discovery).count();
    assert_eq!(count, 10, "40 serbest adımın dörtte biri");
    assert!(some
        .steps
        .iter()
        .filter(|s| s.discovery)
        .all(|s| s.explanation.contains("keşif")));
}

// ---- Aday budama ve hatalar ----

#[test]
fn yakin_zamanda_calinan_analizsiz_ve_reddedilen_secilmez() {
    let mut cards = library(60, 16);
    for c in &mut cards {
        c.last_played = None;
        c.plays = 0;
    }
    cards[0].last_played = Some(NOW - 600);
    cards[1].analyzed = false;
    cards[2].feedback = Some(-1);
    cards[3].bpm = None;
    let set = select_set(&cards, &request(56, 1)).unwrap();
    for (n, card) in cards.iter().take(4).enumerate() {
        assert!(!set.paths().contains(&card.path.as_str()), "{n}");
    }
}

#[test]
fn kutuphane_yetmezse_kisa_set_ve_not() {
    let cards = library(8, 17);
    let set = select_set(&cards, &request(20, 1)).unwrap();
    assert!(set.steps.len() <= 8 && set.steps.len() >= 2);
    assert!(set.notes.iter().any(|n| n.contains("Kütüphane yetmedi")));
}

#[test]
fn hatalar() {
    let cards = library(30, 18);
    assert_eq!(
        select_set(&cards, &request(0, 1)),
        Err(SelectError::EmptyRequest)
    );
    assert_eq!(
        select_set(&[], &request(5, 1)),
        Err(SelectError::NoCandidates)
    );
    let mut req = request(5, 1);
    req.start = Some("/yok.flac".to_owned());
    assert_eq!(
        select_set(&cards, &req),
        Err(SelectError::UnknownTrack("/yok.flac".to_owned()))
    );
    let mut req = request(5, 1);
    req.locks = vec![Lock {
        position: 9,
        path: cards[0].path.clone(),
    }];
    assert_eq!(
        select_set(&cards, &req),
        Err(SelectError::LockOutOfRange(9))
    );
    let mut req = request(5, 1);
    req.locks = vec![
        Lock {
            position: 1,
            path: cards[0].path.clone(),
        },
        Lock {
            position: 2,
            path: cards[0].path.clone(),
        },
    ];
    assert_eq!(select_set(&cards, &req), Err(SelectError::ConflictingLocks));
}

// ---- Saf puan terimleri ----

#[test]
fn tempo_oktavdan_bagimsiz_ve_yuzde_alti_icinde_tam() {
    let (rel, octave) = tempo_relation(Some(70.0), Some(140.0)).unwrap();
    assert!(rel < 1e-9 && octave == 1);
    let (rel, octave) = tempo_relation(Some(140.0), Some(70.0)).unwrap();
    assert!(rel < 1e-9 && octave == -1);
    assert_eq!(
        tempo_score(tempo_relation(Some(120.0), Some(120.0 * 1.059))),
        1.0
    );
    let wide = tempo_score(tempo_relation(Some(120.0), Some(120.0 * 1.12)));
    assert!(wide < 0.35, "pencere dışı hızla düşer: {wide}");
    assert!(wide > tempo_score(tempo_relation(Some(120.0), Some(120.0 * 1.25))));
    assert_eq!(tempo_score(None), 0.5);
}

#[test]
fn camelot_komsulugu_ve_guven() {
    let eight_a = MusicalKey::new(9, true, 0.9);
    let nine_a = MusicalKey::new(4, true, 0.9);
    let eight_b = MusicalKey::new(0, false, 0.9);
    let far = MusicalKey::new(6, false, 0.9);
    assert_eq!(eight_a.camelot_code(), "8A");
    assert_eq!(nine_a.camelot_code(), "9A");
    assert_eq!(camelot_score(&eight_a, &eight_a), (1.0, KeyKind::Same));
    assert_eq!(camelot_score(&eight_a, &nine_a).1, KeyKind::Neighbor);
    assert_eq!(camelot_score(&eight_a, &eight_b).1, KeyKind::Relative);
    assert_eq!(camelot_score(&eight_a, &far).1, KeyKind::Distant);
    // 12 → 1 çarkın başına sarar.
    let twelve = MusicalKey::new(1, true, 0.9);
    let one = MusicalKey::new(8, true, 0.9);
    assert_eq!((twelve.camelot, one.camelot), (12, 1));
    assert_eq!(camelot_score(&twelve, &one).1, KeyKind::Neighbor);

    let mut a = plain("/a", "A", 120.0, 0.5);
    let mut b = plain("/b", "B", 120.0, 0.5);
    a.key = Some(eight_a);
    b.key = Some(far);
    let confident = key_score(&a, &b);
    assert!(confident.0 < 0.5 && confident.1.is_some());
    // Güveni düşük ton: etki sıfır (nötr 0,5), açıklamada hesaba katılmadı.
    b.key = Some(MusicalKey::new(6, false, 0.2));
    assert_eq!(key_score(&a, &b), (0.5, None));
}

#[test]
fn zor_cift_nedenleri() {
    let a = plain("/a", "A", 120.0, 0.5);
    assert!(!is_hard_pair(&a, &plain("/b", "B", 122.0, 0.5)));
    assert_eq!(
        pair_hardness(&a, &plain("/b", "B", 122.0, 0.5)).penalty,
        0.0
    );
    let far_tempo = pair_hardness(&a, &plain("/b", "B", 140.0, 0.5));
    assert_eq!(far_tempo.reasons, ["tempo farkı %6'dan büyük"]);
    let mut b = plain("/b", "B", 120.0, 0.5);
    b.meter_confidence = Some(0.3);
    assert_eq!(pair_hardness(&a, &b).reasons, ["ölçü güveni düşük"]);
    let mut b = plain("/b", "B", 120.0, 0.5);
    b.dj_ready = false;
    assert_eq!(
        pair_hardness(&b, &a).reasons,
        ["vuruş ızgarası DJ'e hazır değil"]
    );
    let mut b = plain("/b", "B", 120.0, 0.5);
    b.loudness_lufs = Some(-18.0);
    let jump = pair_hardness(&a, &b);
    assert_eq!(jump.reasons, ["ses yüksekliği sıçraması"]);
    assert!(jump.penalty > 0.1 && jump.penalty <= 0.3);
}

#[test]
fn tekrar_cezasi_zamanla_azalir() {
    let mut c = plain("/a", "A", 120.0, 0.5);
    assert_eq!(repeat_penalty(&c, NOW), 0.0);
    c.last_played = Some(NOW - 2 * 3600);
    let recent = repeat_penalty(&c, NOW);
    c.last_played = Some(NOW - 3 * DAY);
    let days = repeat_penalty(&c, NOW);
    c.last_played = Some(NOW - 60 * DAY);
    let months = repeat_penalty(&c, NOW);
    assert!(recent > days && days > months && months >= 0.0);
}

#[test]
fn tercih_yeterli_gozlem_olmadan_notr() {
    let mut c = plain("/a", "A", 120.0, 0.5);
    assert_eq!(score::preference(&c), (0.5, false));
    c.full_plays = 1;
    c.skips = 1;
    assert_eq!(score::preference(&c), (0.5, false), "iki gözlem yetmez");
    c.full_plays = 9;
    c.skips = 1;
    let (liked, enough) = score::preference(&c);
    assert!(enough && liked > 0.8);
    c.full_plays = 1;
    c.skips = 9;
    assert!(score::preference(&c).0 < 0.2);
}

#[test]
fn sevilen_sarki_tercih_tahminini_artirir() {
    // İki aynı şarkıdan sevileni (açık beğeni) ve çok atlananı seçici sıralamada ayırt eder.
    let mut cards = vec![
        plain("/a", "A", 120.0, 0.4),
        plain("/b", "B", 121.0, 0.4),
        plain("/c", "C", 122.0, 0.4),
    ];
    cards[1].feedback = Some(1);
    cards[2].full_plays = 0;
    cards[2].skips = 9;
    cards[2].plays = 9;
    let mut req = request(2, 1);
    req.start = Some("/a".to_owned());
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[1].path, "/b");
    assert!(set.steps[1].explanation.contains("beğendiğin"));
}
