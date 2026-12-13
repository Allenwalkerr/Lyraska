//! Seçicinin testleri: sentetik kütüphane (bilinen tempo, ton, enerji) ve saf puan terimleri.

use std::time::Instant;

use super::score::{
    artist_keys, camelot_score, key_score, pair_hardness, repeat_penalty, tempo_relation,
    tempo_score, KeyKind, WEIGHTS,
};
use super::search::{self, solve_with};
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
        meter: Some(4),
        aksak: false,
        intro_regular_bars: usize::MAX,
        bpm_rel_error: 1e-5,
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
pub(super) fn library(n: usize, seed: u64) -> Vec<FeatureCard> {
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
    println!("düz eğri ortalama sapma: {mean_dev:.4}");
    assert!(mean_dev < 0.06, "ortalama sapma {mean_dev:.3}");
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

/// Aramanın iş bütçesi (M3: 656 şarkıda < 1 sn, 40 000'de < 60 sn). Süre duvar saatiyle değil iş
/// sayısıyla denetlenir (`docs/BILGI-BIRIKIMI.md`). Bütçe **sabit sayıdır**, kodun sabitlerinden
/// (`SHORTLIST`, ışın genişliği) hesaplanmaz: onlar büyütülünce test düşmeli. Değer bugünkü
/// tasarımın en kötü durumu: konum başına ışın (32) × kısa liste (600) adım puanı, kısa liste için
/// konum başına kütüphane kadar şarkı puanı. Ölçülen (12 Kasım, bulut, test profili): 40 000'de
/// 395 bin adım + 2,4 milyon şarkı puanı 0,62 sn; bütçe ~3 kat pay bırakır ve 60 sn'nin çok altında
/// kalır. Tam çizge (her durum × bütün kütüphane) 40 000'de bütçenin ~67 katıdır.
const BUDGET_40K_STEPS: u64 = 1_152_000; // 60 konum × 32 × 600
const BUDGET_40K_SONGS: u64 = 2_400_000; // 60 konum × 40 000
const BUDGET_656_STEPS: u64 = 576_000; // 30 konum × 32 × 600
const BUDGET_656_SONGS: u64 = 19_680; // 30 konum × 656

#[test]
fn kirk_bin_sarkida_altmis_sarkilik_set_is_butcesinde() {
    let cards = library(40_000, 8);
    search::work::take();
    let started = Instant::now();
    let set = select_set(&cards, &request(60, 1)).unwrap();
    let elapsed = started.elapsed();
    let (steps, songs) = search::work::take();
    let (step_budget, song_budget) = (BUDGET_40K_STEPS, BUDGET_40K_SONGS);
    println!(
        "40 000 şarkıda 60 şarkılık set: {:.2} sn; adım puanı {steps} (bütçe {step_budget}), kısa liste {songs} (bütçe {song_budget}); zor çift {}, ilk: {}",
        elapsed.as_secs_f64(),
        set.hard_pairs,
        set.steps[0].explanation
    );
    assert!(steps <= step_budget, "adım puanı {steps} > {step_budget}");
    assert!(songs <= song_budget, "kısa liste {songs} > {song_budget}");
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
            + step.parts.boundary
            + step.parts.transition
            + step.parts.variety;
        assert!((sum - step.parts.total).abs() < 1e-9);
    }
    // İlk adımda çift terimleri yok; sonrakilerde tempo ve ton açıklanır.
    assert_eq!(set.steps[0].parts.tempo, 0.0);
    assert!(set.steps[0].explanation.starts_with("Set açılışı"));
    assert!(set.steps[1].explanation.to_lowercase().contains("tempo"));
    assert!(set
        .notes
        .iter()
        .any(|n| n.contains("tınısı") && n.contains("henüz karşılaştırılmıyor")));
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
        Err(SelectError::StepLocked(3))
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
    assert_eq!(set.steps.len(), 8, "bütün uygun şarkılar kullanılır");
    assert!(set
        .notes
        .iter()
        .any(|n| n.contains("Kütüphane yetmedi: 20 yerine 8")));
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

// ---- İnceleme düzeltmeleri ----

/// Zor sentetik kütüphane: 4 tempo kümesi, LUFS −20…−6, ton güveni karışık.
fn hard_library(n: usize, seed: u64) -> Vec<FeatureCard> {
    let mut rng = Rng(seed);
    (0..n)
        .map(|i| {
            let cluster = [90.0, 110.0, 128.0, 150.0][i % 4];
            let mut card = plain(
                &format!("/h/{i:03}.flac"),
                &format!("Sanatçı {}", i % 14),
                cluster * (1.0 + rng.range(-0.02, 0.02)),
                rng.range(0.1, 0.95) as f32,
            );
            card.loudness_lufs = Some(rng.range(-20.0, -6.0));
            let confidence = if rng.unit() < 0.4 {
                0.25
            } else {
                rng.range(0.5, 0.95)
            };
            card.key = Some(MusicalKey::new(
                (rng.next() % 12) as usize,
                rng.unit() < 0.5,
                confidence,
            ));
            card
        })
        .collect()
}

/// (zor çift, LUFS sıçraması > 6 LU olan çift, toplam çift), bağımsız sayımla.
fn hard_stats(cards: &[FeatureCard], set: &SelectedSet) -> (usize, usize, usize) {
    let (mut hard, mut loud) = (0, 0);
    for w in set.steps.windows(2) {
        let (a, b) = (card_of(cards, &w[0].path), card_of(cards, &w[1].path));
        hard += usize::from(is_hard_pair(a, b));
        loud += usize::from((a.loudness_lufs.unwrap() - b.loudness_lufs.unwrap()).abs() > 6.0);
    }
    (hard, loud, set.steps.len() - 1)
}

fn hard_totals(weights: &score::Weights) -> (usize, usize, usize) {
    let cards = hard_library(72, 21);
    let (mut hard, mut loud, mut pairs) = (0, 0, 0);
    for seed in 1..=6 {
        let set = solve_with(&cards, &request(16, seed), &[], &[], &[], weights).unwrap();
        let (h, l, p) = hard_stats(&cards, &set);
        hard += h;
        loud += l;
        pairs += p;
    }
    (hard, loud, pairs)
}

#[test]
fn zor_kutuphanede_zor_cift_ve_lufs_sicramasi_az() {
    let (hard, loud, pairs) = hard_totals(&WEIGHTS);
    println!("zor kütüphane: zor çift {hard}/{pairs}, LUFS sıçraması {loud}/{pairs}");
    assert!(
        hard as f64 / pairs as f64 <= 0.10,
        "zor çift {hard}/{pairs}"
    );
    assert!(
        loud as f64 / pairs as f64 <= 0.10,
        "LUFS sıçraması {loud}/{pairs}"
    );
}

#[test]
fn tempo_ve_zor_cift_terimi_sifirlanirsa_kabul_testi_duser() {
    let mut broken = WEIGHTS;
    broken.tempo = 0.0;
    broken.hard_pair = 0.0;
    let (hard, loud, pairs) = hard_totals(&broken);
    println!("bozuk seçici: zor çift {hard}/{pairs}, LUFS sıçraması {loud}/{pairs}");
    assert!(hard as f64 / pairs as f64 > 0.10, "zor çift {hard}/{pairs}");
    let (_, good_loud, _) = hard_totals(&WEIGHTS);
    assert!(
        loud > good_loud,
        "LUFS cezası etkisiz: {loud} <= {good_loud}"
    );
}

#[test]
fn ton_komsulugu_secimi_belirler() {
    let mut cards = vec![
        plain("/a", "A", 120.0, 0.5),
        plain("/b", "B", 120.0, 0.5),
        plain("/c", "C", 120.0, 0.5),
    ];
    cards[0].key = Some(MusicalKey::new(9, true, 0.9)); // 8A
    cards[1].key = Some(MusicalKey::new(6, false, 0.9)); // uzak
    cards[2].key = Some(MusicalKey::new(4, true, 0.9)); // 9A
    let mut req = request(2, 1);
    req.start = Some("/a".to_owned());
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[1].path, "/c");
    assert!(set.steps[1].explanation.contains("8A → 9A (komşu ton)"));
}

#[test]
fn enerji_surekliligi_secimi_belirler() {
    let mut cards = vec![
        plain("/a", "A", 120.0, 0.8),
        plain("/b", "B", 120.0, 0.50),
        plain("/c", "C", 120.0, 0.60),
    ];
    for c in &mut cards {
        c.key = None;
    }
    let mut req = request(2, 1);
    req.start = Some("/a".to_owned());
    req.curve = EnergyCurve::Flat; // hedef 0,55: b ve c eşit uzaklıkta
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[1].path, "/c", "{:?}", set.steps[1].parts);
}

#[test]
fn sevilen_sarki_buyuk_kutuphanede_kisa_listeye_girer() {
    let mut cards: Vec<FeatureCard> = (0..1000)
        .map(|i| {
            let mut c = plain(&format!("/k/{i:04}"), &format!("S{i}"), 120.0, 0.55);
            c.key = None;
            c.title = format!("Başlık {i}");
            c
        })
        .collect();
    cards[500].plays = 20;
    cards[500].full_plays = 20;
    for seed in 1..=5 {
        let mut req = request(2, seed);
        req.start = Some(cards[0].path.clone());
        req.curve = EnergyCurve::Flat;
        req.exploration = 0.0;
        let set = select_set(&cards, &req).unwrap();
        assert_eq!(set.steps[1].path, cards[500].path, "tohum {seed}");
    }
}

#[test]
fn tekrar_cezasi_secimi_belirler() {
    let mut cards = vec![
        plain("/a", "A", 120.0, 0.55),
        plain("/b", "B", 120.0, 0.55),
        plain("/c", "C", 120.0, 0.55),
    ];
    for c in &mut cards {
        c.key = None;
        c.plays = 5;
    }
    cards[1].last_played = Some(NOW - 3 * 3600);
    let mut req = request(2, 1);
    req.start = Some("/a".to_owned());
    req.curve = EnergyCurve::Flat;
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps[1].path, "/c");
}

#[test]
fn buyuk_kutuphanede_kisa_liste_dalinda_determinizm_ve_kilit() {
    let cards = library(1500, 22);
    let mut req = request(20, 9);
    req.locks = vec![Lock {
        position: 4,
        path: cards[1400].path.clone(),
    }];
    let a = select_set(&cards, &req).unwrap();
    let b = select_set(&cards, &req).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.steps[4].path, cards[1400].path);
    req.seed = 10;
    assert_ne!(a.paths(), select_set(&cards, &req).unwrap().paths());
}

#[test]
fn sirayi_degistirince_onceki_adimlar_birebir_ayni_kalir() {
    let mut cards = library(300, 23);
    for c in &mut cards {
        c.plays = 0;
        c.full_plays = 0;
        c.skips = 0;
        c.last_played = None;
    }
    let mut req = request(24, 3);
    req.exploration = 0.3;
    let set = select_set(&cards, &req).unwrap();
    assert!(set.steps[..12].iter().any(|s| s.discovery));
    let replaced = replace_step(&cards, &req, &set, 12).unwrap();
    assert_eq!(replaced.steps[..12], set.steps[..12]);
    assert_ne!(replaced.steps[12].path, set.steps[12].path);
}

#[test]
fn alternatif_yoksa_sirayi_degistir_hata_verir() {
    let cards: Vec<_> = (0..3)
        .map(|i| plain(&format!("/{i}"), &format!("S{i}"), 120.0, 0.5))
        .collect();
    let req = request(3, 1);
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps.len(), 3);
    assert_eq!(
        replace_step(&cards, &req, &set, 2),
        Err(SelectError::NoAlternative)
    );
}

#[test]
fn sure_modunda_kesif_adimlari_secilen_denemeyle_tutarli() {
    let mut cards = library(200, 24);
    let mut rng = Rng(5);
    for c in &mut cards {
        c.plays = 0;
        c.full_plays = 0;
        c.skips = 0;
        c.last_played = None;
        c.duration_secs = Some(rng.range(30.0, 700.0));
    }
    for seed in 1..=40 {
        for target in [900.0, 2400.0, 3600.0] {
            let mut req = SelectionRequest::new(SetLength::Seconds(target), seed, NOW);
            req.exploration = 0.25;
            let set = select_set(&cards, &req).unwrap();
            let free = set.steps.len() - 1;
            let expected = (0.25 * free as f64).round() as usize;
            let found = set.steps.iter().filter(|s| s.discovery).count();
            assert_eq!(found, expected, "tohum {seed}, hedef {target}");
        }
    }
}

#[test]
fn asiri_uzunluk_istegi_cokmez_ve_kutuphaneyle_sinirlanir() {
    let cards = library(40, 25);
    let set = select_set(&cards, &request(usize::MAX, 1)).unwrap();
    assert!(set.steps.len() <= 40 && set.steps.len() >= 30);
    assert!(set.notes.iter().any(|n| n.contains("Kütüphane yetmedi")));
}

#[test]
fn asiri_sure_istegi_cokmez() {
    let cards = library(40, 25);
    let req = SelectionRequest::new(SetLength::Seconds(1e12), 1, NOW);
    let set = select_set(&cards, &req).unwrap();
    assert!(set.steps.len() <= 40);
    let req = SelectionRequest::new(SetLength::Seconds(f64::INFINITY), 1, NOW);
    assert_eq!(select_set(&cards, &req), Err(SelectError::EmptyRequest));
}

#[test]
fn kisa_set_egrinin_tamamini_izler() {
    // 30 şarkı, enerjileri 0,1…0,97; 100 şarkı istenir: set 30 şarkıdır ve eğri 30 adıma yayılır.
    let cards: Vec<_> = (0..30)
        .map(|i| {
            plain(
                &format!("/{i:02}"),
                &format!("S{i}"),
                120.0,
                0.1 + 0.03 * i as f32,
            )
        })
        .collect();
    let mut req = request(100, 1);
    req.curve = EnergyCurve::PeakMiddle;
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps.len(), 30);
    let r = pearson(
        &energy_of(&cards, &set),
        &curve_values(EnergyCurve::PeakMiddle, 30),
    );
    assert!(r >= 0.8, "korelasyon {r:.3}");
}

#[test]
fn sanatci_anahtari_yazim_ayrimlarini_birlestirir() {
    let key = |artist: &str| {
        let mut c = plain("/x", artist, 120.0, 0.5);
        c.artist = Some(artist.to_owned());
        artist_keys(&c)
    };
    assert_eq!(key("The Beatles"), key("beatles"));
    assert_eq!(key("BEATLES"), key("The Beatles"));
    assert_eq!(key("İbrahim Tatlıses"), key("ibrahim tatlises"));
    assert_eq!(key("ISPARTA"), key("ıspartA"));
    let overlap = |a: Vec<String>, b: Vec<String>| a.iter().any(|x| b.contains(x));
    assert!(overlap(key("Sezen Aksu feat. Gripin"), key("Gripin")));
    assert!(overlap(key("Tarkan & Sertab"), key("Sertab")));
    assert!(overlap(key("Ajda, Sezen"), key("Sezen")));
    assert!(overlap(key("Athena ve Mor"), key("Mor")));
    assert!(overlap(key("A ft. B"), key("B")));
    assert!(!overlap(key("Tarkan"), key("Sertab")));
    // Albüm sanatçısı da anahtar.
    let mut c = plain("/x", "Konuk", 120.0, 0.5);
    c.album_artist = Some("Ev Sahibi".to_owned());
    assert!(overlap(artist_keys(&c), key("Ev Sahibi")));
}

#[test]
fn yazimi_farkli_ayni_sanatci_art_arda_gelmez() {
    let mut cards = vec![plain("/s", "The Beatles", 120.0, 0.5)];
    for (i, name) in ["Beatles", "BEATLES", "Beatles feat. Biri"]
        .iter()
        .enumerate()
    {
        cards.push(plain(&format!("/b{i}"), name, 120.0, 0.5));
    }
    for i in 0..6 {
        cards.push(plain(&format!("/o{i}"), &format!("Başka {i}"), 120.0, 0.5));
    }
    for (i, c) in cards.iter_mut().enumerate() {
        c.title = format!("Başlık {i}");
    }
    let mut req = request(5, 1);
    req.start = Some("/s".to_owned());
    req.curve = EnergyCurve::Flat;
    req.exploration = 0.0;
    let set = select_set(&cards, &req).unwrap();
    let beatles = |s: &Step| s.path == "/s" || s.path.starts_with("/b");
    for w in set.steps.windows(2) {
        assert!(!(beatles(&w[0]) && beatles(&w[1])), "{:?}", set.paths());
    }
}

#[test]
fn ayni_kayit_iki_dosyada_sette_tekrarlanmaz() {
    let mut cards: Vec<_> = (0..8)
        .map(|i| plain(&format!("/{i}.flac"), &format!("S{i}"), 120.0, 0.5))
        .collect();
    for (i, c) in cards.iter_mut().enumerate() {
        c.title = format!("Şarkı {i}");
    }
    let mut mp3 = cards[2].clone();
    mp3.path = "/2.mp3".to_owned();
    mp3.title = "ŞARKI 2".to_owned();
    mp3.duration_secs = Some(241.5);
    cards.push(mp3);
    let set = select_set(&cards, &request(9, 1)).unwrap();
    let both = set.paths().contains(&"/2.flac") && set.paths().contains(&"/2.mp3");
    assert!(!both, "{:?}", set.paths());
    assert_eq!(set.steps.len(), 8);
}

#[test]
fn gecersiz_tempo_aday_olmaz_ve_aciklamada_nan_yazmaz() {
    let mut cards = library(40, 26);
    cards[0].bpm = Some(f64::NAN);
    cards[1].bpm = Some(0.0);
    cards[2].bpm = Some(-90.0);
    cards[3].bpm = Some(f64::INFINITY);
    cards[4].energy.as_mut().unwrap().mean = f32::NAN;
    let set = select_set(&cards, &request(30, 1)).unwrap();
    for c in &cards[..4] {
        assert!(!set.paths().contains(&c.path.as_str()), "{}", c.path);
    }
    // Başlangıç şarkısı bozuk tempoluysa da açıklama sayı yazar, NaN değil.
    let mut req = request(5, 1);
    req.start = Some(cards[0].path.clone());
    let with_start = select_set(&cards, &req).unwrap();
    for s in set.steps.iter().chain(&with_start.steps) {
        assert!(!s.explanation.contains("NaN"), "{}", s.explanation);
        assert!(!s.explanation.contains("inf"), "{}", s.explanation);
    }
    let mut req = request(5, 1);
    req.start = Some(cards[4].path.clone());
    for s in select_set(&cards, &req).unwrap().steps {
        assert!(!s.explanation.contains("NaN"), "{}", s.explanation);
    }
}

#[test]
fn oktav_etiketleri() {
    let explain_of = |from: f64, to: f64| {
        let cards = vec![plain("/a", "A", from, 0.5), plain("/b", "B", to, 0.5)];
        let mut req = request(2, 1);
        req.start = Some("/a".to_owned());
        select_set(&cards, &req).unwrap().steps[1]
            .explanation
            .clone()
    };
    assert!(explain_of(70.0, 140.0).contains("iki katı"));
    assert!(explain_of(140.0, 70.0).contains("yarısı"));
    assert!(explain_of(60.0, 240.0).contains("dört katı"));
    assert!(explain_of(240.0, 60.0).contains("çeyreği"));
}

/// İki şarkılık setin ikinci adımının gerekçesi (başlangıç `/a`).
fn second_explanation(a: FeatureCard, b: FeatureCard) -> String {
    let cards = vec![a, b];
    let mut req = request(2, 1);
    req.start = Some("/a".to_owned());
    select_set(&cards, &req).unwrap().steps[1]
        .explanation
        .clone()
}

#[test]
fn tempo_gerekcesi_motorun_hiza_sinirini_soyler() {
    let tempo =
        |to: f64| second_explanation(plain("/a", "A", 120.0, 0.5), plain("/b", "B", to, 0.5));
    // Akıllı geçişin varispeed sınırı (%2, `transition_plan::MAX_VARISPEED_DIFF`) içinde.
    for to in [120.0, 121.2, 122.4] {
        let text = tempo(to);
        assert!(text.contains("hizalanabilir tempo"), "{to}: {text}");
        assert!(!text.contains("hizalanmaz"), "{to}: {text}");
    }
    // Seçicinin penceresinde (%6) ama motorun hizalamadığı fark: "uyumlu" denmez.
    for to in [123.0, 124.8, 127.0] {
        let text = tempo(to);
        assert!(text.contains("yakın tempo"), "{to}: {text}");
        assert!(text.contains("geçiş vuruşa hizalanmaz"), "{to}: {text}");
        assert!(!text.contains("uyumlu"), "{to}: {text}");
    }
    let far = tempo(132.0);
    assert!(far.contains("tempo farkı büyük"), "{far}");
    assert!(!far.contains("pencere"), "{far}");
}

/// Gerekçe planlayıcının kararını söyler: tempo ≤ %2 ama şarkılardan biri hizaya uygun değilse
/// "hizalanabilir" denmez, nedeni yazılır; adımın bayrağı ve sayacı aynı kararı taşır.
#[test]
fn gerekce_planlayicinin_hiza_kararini_soyler() {
    let mut three = plain("/b", "B", 121.0, 0.5);
    three.meter = Some(3);
    let text = second_explanation(plain("/a", "A", 120.0, 0.5), three);
    assert!(text.contains("yakın tempo (fark %0,8)"), "{text}");
    assert!(!text.contains("hizalanabilir"), "{text}");
    assert!(
        text.contains("geçiş vuruşa hizalanmaz: gelen şarkı 4/4 değil"),
        "{text}"
    );

    let mut not_ready = plain("/a", "A", 120.0, 0.5);
    not_ready.dj_ready = false;
    let text = second_explanation(not_ready, plain("/b", "B", 120.0, 0.5));
    assert!(
        text.contains("giden şarkının ızgarası DJ geçişine hazır değil"),
        "{text}"
    );

    // ≤ %2 ama tempo ölçümünün payı büyük (ızgara artığı): planlayıcı kayma der, gerekçe de söyler.
    let mut loose = plain("/b", "B", 121.0, 0.5);
    loose.bpm_rel_error = 0.002;
    let text = second_explanation(plain("/a", "A", 120.0, 0.5), loose);
    assert!(
        text.contains("tempo ölçümü yeterince kesin değil, geçiş vuruşa hizalanmaz"),
        "{text}"
    );
    assert!(!text.contains("hizalanabilir"), "{text}");

    // Tempo nedeni (%2–8 kayma) ikinci kez yazılmaz: tempo parçası söyler.
    let text = second_explanation(plain("/a", "A", 120.0, 0.5), plain("/b", "B", 124.8, 0.5));
    assert!(!text.contains("geçiş vuruşa hizalanmaz:"), "{text}");

    let cards = vec![
        plain("/a", "A", 120.0, 0.5),
        plain("/b", "B", 121.0, 0.5),
        {
            let mut c = plain("/c", "C", 121.5, 0.5);
            c.meter = Some(3);
            c
        },
    ];
    let mut req = request(3, 1);
    req.locks = vec![
        Lock {
            position: 0,
            path: "/a".to_owned(),
        },
        Lock {
            position: 1,
            path: "/b".to_owned(),
        },
        Lock {
            position: 2,
            path: "/c".to_owned(),
        },
    ];
    let set = select_set(&cards, &req).unwrap();
    let flags: Vec<bool> = set.steps.iter().map(|s| s.safe_transition).collect();
    assert_eq!(flags, [false, false, true]);
    assert_eq!(set.safe_transitions, 1);
    assert!(set.steps[2].parts.transition < 0.0);
    assert_eq!(set.steps[1].parts.transition, 0.0);
}

/// Metinde "0,42" gibi iki ondalıklı ham sayı var mı.
fn has_raw_decimal(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.windows(4).any(|w| {
        w[0].is_ascii_digit() && w[1] == ',' && w[2].is_ascii_digit() && w[3].is_ascii_digit()
    })
}

#[test]
fn enerji_gerekcesi_ham_sayi_yerine_sozle_anlatir() {
    let energy = |from: f32, to: f32| {
        second_explanation(plain("/a", "A", 120.0, from), plain("/b", "B", 120.0, to))
    };
    let rising = energy(0.3, 0.4);
    assert!(rising.contains("enerji yükseliyor"), "{rising}");
    let leap = energy(0.3, 0.7);
    assert!(
        leap.contains("enerji belirgin yükseliyor (yüksek)"),
        "{leap}"
    );
    let falling = energy(0.8, 0.7);
    assert!(falling.contains("enerji düşüyor"), "{falling}");
    let steady = energy(0.5, 0.52);
    assert!(steady.contains("enerji aynı düzeyde (orta)"), "{steady}");
    for text in [&rising, &leap, &falling, &steady] {
        assert!(!has_raw_decimal(text), "{text}");
        assert!(!text.contains("hedef"), "{text}");
        assert!(text.contains("setin gidişi"), "{text}");
    }
    // Açılış adımında da ham sayı yok.
    let cards = vec![plain("/a", "A", 120.0, 0.5), plain("/b", "B", 120.0, 0.5)];
    let first = select_set(&cards, &request(2, 1)).unwrap().steps[0]
        .explanation
        .clone();
    assert!(!has_raw_decimal(&first), "{first}");
    assert!(first.contains("enerji orta"), "{first}");
}

#[test]
fn set_notu_proje_dilini_kullanmaz() {
    let cards = library(40, 3);
    let set = select_set(&cards, &request(6, 1)).unwrap();
    let note = set
        .notes
        .iter()
        .find(|n| n.contains("tını"))
        .expect("tını notu");
    assert!(!note.contains("S3"), "{note}");
    assert!(!note.contains("vektör"), "{note}");
}

#[test]
fn alti_yuz_elli_alti_sarkida_set_is_butcesinde() {
    let cards = library(656, 30);
    search::work::take();
    let set = select_set(&cards, &request(30, 1)).unwrap();
    let (steps, songs) = search::work::take();
    let (step_budget, song_budget) = (BUDGET_656_STEPS, BUDGET_656_SONGS);
    println!(
        "656 şarkıda 30 şarkılık set: adım puanı {steps} (bütçe {step_budget}), kısa liste {songs}"
    );
    assert_eq!(set.steps.len(), 30);
    assert!(steps <= step_budget, "adım puanı {steps} > {step_budget}");
    assert!(songs <= song_budget, "kısa liste {songs} > {song_budget}");
}

/// M3: sanatçı tekrarı 0, "ardışık ≤ 5 şarkı": setin her 5 ardışık şarkısında sanatçı anahtarları
/// ("feat.", "&" ile ayrılan adlar) ortak değil.
#[test]
fn bes_ardisik_sarkida_ayni_sanatci_yok() {
    let cards = library(300, 4);
    for seed in 1..=10 {
        let set = select_set(&cards, &request(60, seed)).unwrap();
        for window in set.steps.windows(5) {
            let keys: Vec<Vec<String>> = window
                .iter()
                .map(|s| artist_keys(card_of(&cards, &s.path)))
                .collect();
            for i in 0..keys.len() {
                for j in i + 1..keys.len() {
                    assert!(
                        !keys[i].iter().any(|k| keys[j].contains(k)),
                        "tohum {seed}: {}. ve {}. sırada aynı sanatçı",
                        window[i].position,
                        window[j].position
                    );
                }
            }
        }
    }
}

/// Küçük kütüphanede pencere yetmezse set kısalmaz: sanatçı yalnızca art arda yasak kalır.
#[test]
fn az_sanatcida_pencere_seti_kisaltmaz() {
    let cards: Vec<FeatureCard> = (0..12)
        .map(|i| plain(&format!("/s/{i:02}"), &format!("S{}", i % 3), 120.0, 0.5))
        .collect();
    let set = select_set(&cards, &request(12, 1)).unwrap();
    assert_eq!(set.steps.len(), 12);
    for pair in set.steps.windows(2) {
        assert_ne!(
            card_of(&cards, &pair[0].path).artist,
            card_of(&cards, &pair[1].path).artist
        );
    }
}

#[test]
fn sarki_tavani_sayi_ve_sure_isteginde_ayni_uygulanir() {
    let cards = library(80, 5);
    // Sayı isteği tavana çekilir; kütüphane yettiği için "yetmedi" notu yazılmaz.
    let mut req = request(30, 1);
    req.max_tracks = 10;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps.len(), 10);
    assert!(
        !set.notes.iter().any(|n| n.contains("yetmedi")),
        "{:?}",
        set.notes
    );
    // Süre isteği de tavanda durur ve notta istenen dakika ile gerçek süre söylenir.
    let mut req = SelectionRequest::new(SetLength::Seconds(600.0 * 60.0), 1, NOW);
    req.max_tracks = 10;
    let set = select_set(&cards, &req).unwrap();
    assert_eq!(set.steps.len(), 10);
    assert!(
        set.notes
            .iter()
            .any(|n| n.starts_with("600 dakika istendi; set en çok 10 şarkı")),
        "{:?}",
        set.notes
    );
    // Tavan "sıradakini değiştir"de de: tavandaki set değiştirilebilir, boyu aynı kalır.
    let replaced = replace_step(&cards, &req, &set, 9).unwrap();
    assert_eq!(replaced.steps.len(), 10);
    assert_eq!(&replaced.steps[..9], &set.steps[..9]);
}
