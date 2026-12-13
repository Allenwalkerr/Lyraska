//! S7 hafif ön denetimin ölçümü (`docs/dj/S7-ON-DENETIM.md`): Otomatik DJ setlerinde kaç geçişin
//! planlayıcıda güvenli (hizasız) geçişe düştüğü.
//!
//! Kütüphane gerçekçi sentetiktir: M1b'nin modelli GTZAN koşusunun satırları
//! (`docs/arastirma/ritim-olcum/gtzan-izgara-modelli-2026-11-12.jsonl`) şarkı başına olduğu gibi
//! alınır (yuvarlanmamış tempo, "DJ'e hazır", ölçü, aksak, değişken tempo, ölçü güveni, uydurma
//! artığı); süre, ölçü başları, bölümler, enerji, ton, LUFS ve sanatçı tohumla üretilir (GTZAN 30 sn).
//! Her ardışık çift ürünün çağrısıyla planlanır: `plan_transition(.., PlanConfig::default())`.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::score::{self, align_traits, is_hard_pair, tempo_relation, transition_block, Weights};
use super::search::solve_with;
use super::*;
use crate::analysis::grid_fit::{GridFit, GridSegment};
use crate::analysis::key::MusicalKey;
use crate::audio::transition_plan::{
    alignment_block, bpm_rel_error, plan_transition, PlanConfig, PlanInput, PlanSection, SafeCause,
    TransitionStyle,
};
use crate::library::feature_card::{EnergySummary, FeatureCard};

const GTZAN: &str =
    include_str!("../../../../docs/arastirma/ritim-olcum/gtzan-izgara-modelli-2026-11-12.jsonl");

const NOW: i64 = 1_800_000_000;
/// Set uzunluğu (yöntem notu).
const SET_TRACKS: usize = 30;
/// Ayar ve sınama tohumları (ağırlık yalnızca ayar tohumlarında seçildi). İlk sınama tohumları
/// (6–10) çeşitlilik payının biçimi değişmeden önce bir kez görüldü; son kabul yeni tohumlarla
/// (yöntem notu, Ek 2).
const TUNING_SEEDS: [u64; 5] = [1, 2, 3, 4, 5];
const FIRST_HOLDOUT_SEEDS: [u64; 5] = [6, 7, 8, 9, 10];
const HOLDOUT_SEEDS: [u64; 5] = [11, 12, 13, 14, 15];
const CURVES: [EnergyCurve; 4] = [
    EnergyCurve::SinglePeak,
    EnergyCurve::Rising,
    EnergyCurve::Wave,
    EnergyCurve::PeakMiddle,
];
/// "Dans" kütüphanesinin türleri (Otomatik DJ'in asıl işi).
const DANCE: [&str; 4] = ["disco", "hiphop", "pop", "reggae"];
/// M3: bu kadar ardışık şarkıda aynı sanatçı yok.
const ARTIST_SPAN: usize = 5;

#[derive(Deserialize)]
struct Row {
    tur: String,
    sarki: String,
    bpm: Option<f64>,
    izgara_bpm_tam: Option<f64>,
    dj_hazir: Option<bool>,
    olcu: Option<usize>,
    aksak: Option<bool>,
    degisken_tempo: Option<bool>,
    olcu_guveni: Option<f32>,
    izgara_artik_p95_ms: Option<f64>,
    hata: Option<String>,
}

/// Tohumlu, bağımlılıksız üreteç (SplitMix64).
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

/// Bir şarkı: seçicinin kartı ve planlayıcının girdisi, aynı satırdan.
struct Song {
    card: FeatureCard,
    plan: PlanInput,
}

fn rows() -> Vec<Row> {
    GTZAN
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Row>(l).unwrap())
        .filter(|r| r.hata.is_none())
        .collect()
}

/// Satırdan şarkı. Tempo: yuvarlanmamış tempo; yoksa kart yuvarlı tempoyu taşır, planlayıcı 0 alır
/// (`PlanInput::from_analysis` ve `FeatureCard` ile aynı kural).
fn song(row: &Row, index: usize, artists: u64, rng: &mut Rng) -> Song {
    let exact = row.izgara_bpm_tam.filter(|b| b.is_finite() && *b > 0.0);
    let shown = exact.or(row.bpm.filter(|b| b.is_finite() && *b > 0.0));
    let duration = rng.range(180.0, 300.0);
    let meter = row.olcu;
    let meter_confidence = row.olcu_guveni.unwrap_or(0.0);
    let dj_ready = row.dj_hazir.unwrap_or(false);
    let residual = row.izgara_artik_p95_ms.unwrap_or(f64::INFINITY);
    let fit = GridFit {
        bpm_exact: exact.unwrap_or(0.0),
        residual_median_ms: 0.0,
        residual_p95_ms: residual as f32,
        dj_ready,
        segments: exact
            .map(|bpm| {
                vec![GridSegment {
                    anchor: 0.5,
                    end: duration - 0.5,
                    bpm,
                }]
            })
            .unwrap_or_default(),
    };
    let rel_error = bpm_rel_error(&fit);
    // Ölçü başları tempoya göre düzenli (DJ'e hazır şarkı tek sabit tempolu bölümdür).
    let bar_secs = shown.map(|b| meter.unwrap_or(4).max(1) as f64 * 60.0 / b);
    let downbeats: Vec<f64> = match (bar_secs, meter) {
        (Some(bar), Some(_)) => (0..)
            .map(|i| 0.5 + f64::from(i) * bar)
            .take_while(|&t| t < duration)
            .collect(),
        _ => Vec::new(),
    };
    let bars = downbeats.len();
    let at = |bar: usize| downbeats.get(bar).copied().unwrap_or(duration);
    let sections = if bars >= 64 {
        vec![
            PlanSection {
                start: 0.0,
                end: at(16),
                energy: 0.4,
            },
            PlanSection {
                start: at(16),
                end: at(48),
                energy: 0.9,
            },
            PlanSection {
                start: at(48),
                end: at(bars - 16),
                energy: 0.7,
            },
            PlanSection {
                start: at(bars - 16),
                end: duration,
                energy: 0.3,
            },
        ]
    } else {
        vec![PlanSection {
            start: 0.0,
            end: duration,
            energy: 0.6,
        }]
    };
    let drops = if bars >= 64 { vec![at(16)] } else { vec![] };
    let lufs = -9.0 + rng.range(-3.0, 3.0);
    let energy = rng.range(0.1, 0.95) as f32;
    let key_confidence = if rng.unit() < 0.15 {
        0.2
    } else {
        rng.range(0.5, 0.95)
    };
    let key = MusicalKey::new((rng.next() % 12) as usize, rng.unit() < 0.5, key_confidence);
    let artist = format!("Sanatçı {}", rng.next() % artists);
    let path = format!("/g/{index:04}-{}", row.sarki);
    let card = FeatureCard {
        path: path.clone(),
        title: path,
        artist: Some(artist),
        album: None,
        album_artist: None,
        duration_secs: Some(duration),
        genres: vec![row.tur.clone()],
        year: None,
        analyzed: true,
        bpm: shown,
        dj_ready,
        meter_confidence: row.olcu_guveni,
        meter,
        aksak: row.aksak.unwrap_or(false),
        intro_regular_bars: usize::MAX,
        bpm_rel_error: rel_error,
        key: Some(key),
        loudness_lufs: Some(lufs),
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
    };
    let plan = PlanInput {
        bpm: exact.unwrap_or(0.0),
        variable_tempo: row.degisken_tempo.unwrap_or(false),
        meter: meter.unwrap_or(0),
        aksak: row.aksak.unwrap_or(false),
        meter_confidence,
        downbeats,
        bar_beats: Vec::new(),
        sections,
        drops,
        duration_secs: duration,
        lufs: Some(lufs),
        dj_ready: Some(dj_ready),
        grid_residual_ms: Some(residual),
        bpm_rel_error: rel_error,
    };
    Song { card, plan }
}

/// G-hepsi (`dance = false`) ya da G-dans kütüphanesi.
fn library(dance: bool) -> Vec<Song> {
    let rows: Vec<Row> = rows()
        .into_iter()
        .filter(|r| !dance || DANCE.contains(&r.tur.as_str()))
        .collect();
    let mut rng = Rng(if dance { 20_261_113 } else { 20_261_112 });
    let artists = (rows.len() / 6).max(2) as u64;
    rows.iter()
        .enumerate()
        .map(|(i, r)| song(r, i, artists, &mut rng))
        .collect()
}

fn cause_label(cause: Option<SafeCause>) -> &'static str {
    match cause {
        None => "geometri (cümle başı / süre)",
        Some(SafeCause::Incomplete) => "analiz eksik",
        Some(SafeCause::NotDjReady) => "DJ'e hazır değil",
        Some(SafeCause::VariableTempo) => "değişken tempo",
        Some(SafeCause::Aksak) => "aksak",
        Some(SafeCause::NotFourFour) => "4/4 değil",
        Some(SafeCause::IntroMeter) => "girişte ölçü değişiyor",
        Some(SafeCause::MeterConfidence) => "ölçü güveni düşük",
        Some(SafeCause::TempoTooFar) => "tempo farkı > %8",
        Some(SafeCause::TempoDrift) => "tempo farkı %2–8 (kayma)",
    }
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}

/// Bir ağırlık takımının setlerdeki ölçümü.
#[derive(Default)]
struct Stats {
    pairs: usize,
    safe: usize,
    causes: BTreeMap<&'static str, usize>,
    /// Seçicinin ön denetimi (kartla) ile planlayıcının kararı uyuşmayan çift.
    disagree: usize,
    hard: usize,
    tempo_within_6: usize,
    /// 5 ardışık şarkı içinde aynı sanatçı (pencere sayısı).
    artist_repeats: usize,
    corr: Vec<f64>,
    /// Set başına güvenli geçiş sayısı (eşleştirilmiş işaret testi için; sıra: eğri × tohum).
    per_set_safe: Vec<usize>,
    /// Çeşitlilik: aynı eğride farklı tohumların iki seti arasında ortak şarkı oranının ortalaması.
    overlap: f64,
}

impl Stats {
    fn safe_rate(&self) -> f64 {
        self.safe as f64 / self.pairs as f64
    }

    fn corr_min(&self) -> f64 {
        self.corr.iter().copied().fold(f64::INFINITY, f64::min)
    }

    fn corr_mean(&self) -> f64 {
        self.corr.iter().sum::<f64>() / self.corr.len() as f64
    }

    fn row(&self, name: &str) -> String {
        format!(
            "| {name} | {}/{} = {:.1} % | {:.3} / {:.3} | {:.1} % | {:.1} % | {} | {:.2} | {} |",
            self.safe,
            self.pairs,
            100.0 * self.safe_rate(),
            self.corr_min(),
            self.corr_mean(),
            100.0 * self.hard as f64 / self.pairs as f64,
            100.0 * self.tempo_within_6 as f64 / self.pairs as f64,
            self.artist_repeats,
            self.overlap,
            self.disagree,
        )
    }
}

fn measure(songs: &[Song], weights: &Weights, seeds: &[u64]) -> Stats {
    let cards: Vec<FeatureCard> = songs.iter().map(|s| s.card.clone()).collect();
    let by_path: BTreeMap<&str, &Song> = songs.iter().map(|s| (s.card.path.as_str(), s)).collect();
    let mut stats = Stats::default();
    let (mut shared, mut compared) = (0.0, 0);
    for curve in CURVES {
        let mut curve_sets: Vec<Vec<String>> = Vec::new();
        for &seed in seeds {
            let mut request = SelectionRequest::new(SetLength::Tracks(SET_TRACKS), seed, NOW);
            request.curve = curve;
            let set = solve_with(&cards, &request, &[], &[], &[], weights).unwrap();
            assert_eq!(set.steps.len(), SET_TRACKS);
            let set_songs: Vec<&Song> =
                set.steps.iter().map(|s| by_path[s.path.as_str()]).collect();
            let mut safe_here = 0;
            for w in set_songs.windows(2) {
                let (a, b) = (w[0], w[1]);
                let plan = plan_transition(&a.plan, &b.plan, PlanConfig::default());
                let truth =
                    alignment_block(&a.plan.traits(), &b.plan.traits(), PlanConfig::default());
                let predicted = transition_block(&align_traits(&a.card), &align_traits(&b.card));
                stats.disagree += usize::from(truth != predicted);
                stats.pairs += 1;
                if plan.style == TransitionStyle::Safe {
                    stats.safe += 1;
                    safe_here += 1;
                    *stats
                        .causes
                        .entry(cause_label(truth.map(|t| t.cause)))
                        .or_default() += 1;
                }
                stats.hard += usize::from(is_hard_pair(&a.card, &b.card));
                stats.tempo_within_6 += usize::from(
                    tempo_relation(a.card.bpm, b.card.bpm)
                        .is_some_and(|(rel, _)| rel <= score::TEMPO_FULL),
                );
            }
            // Adımın kendi bayrağı bağımsız planla aynı sayıyı vermeli (geometri hariç).
            assert_eq!(
                set.safe_transitions,
                set.steps.iter().filter(|s| s.safe_transition).count()
            );
            for window in set.steps.windows(ARTIST_SPAN) {
                let keys: Vec<Vec<String>> = window
                    .iter()
                    .map(|s| score::artist_keys(&by_path[s.path.as_str()].card))
                    .collect();
                let repeated = (0..keys.len()).any(|i| {
                    (i + 1..keys.len()).any(|j| keys[i].iter().any(|k| keys[j].contains(k)))
                });
                stats.artist_repeats += usize::from(repeated);
            }
            let energy: Vec<f64> = set_songs
                .iter()
                .map(|s| f64::from(s.card.energy.as_ref().unwrap().mean))
                .collect();
            let target: Vec<f64> = (0..SET_TRACKS)
                .map(|i| curve.target(i as f64 / (SET_TRACKS - 1) as f64))
                .collect();
            stats.corr.push(pearson(&energy, &target));
            stats.per_set_safe.push(safe_here);
            curve_sets.push(set.paths().iter().map(|p| p.to_string()).collect());
        }
        for i in 0..curve_sets.len() {
            for j in i + 1..curve_sets.len() {
                let common = curve_sets[i]
                    .iter()
                    .filter(|p| curve_sets[j].contains(p))
                    .count();
                shared += common as f64 / SET_TRACKS as f64;
                compared += 1;
            }
        }
    }
    stats.overlap = shared / compared.max(1) as f64;
    stats
}

/// Kütüphanenin rastgele (sırasız) çiftlerinde planlayıcının hizalı oranı ve hizaya uygun şarkı oranı.
fn library_floor(songs: &[Song]) -> (f64, f64) {
    let mut rng = Rng(7);
    let mut aligned = 0;
    let trials = 20_000;
    for _ in 0..trials {
        let a = &songs[(rng.next() % songs.len() as u64) as usize];
        let b = &songs[(rng.next() % songs.len() as u64) as usize];
        let plan = plan_transition(&a.plan, &b.plan, PlanConfig::default());
        aligned += usize::from(plan.style == TransitionStyle::Aligned);
    }
    let capable = songs
        .iter()
        .filter(|s| {
            alignment_block(&s.plan.traits(), &s.plan.traits(), PlanConfig::default()).is_none()
        })
        .count();
    (
        aligned as f64 / trials as f64,
        capable as f64 / songs.len() as f64,
    )
}

/// Tek yönlü işaret testi: `better` set iyileşti, `worse` kötüleşti (eşitler atılmış). P(X ≥ better).
fn sign_test(better: usize, worse: usize) -> f64 {
    let n = better + worse;
    let mut p = 0.0;
    for k in better..=n {
        // C(n, k) / 2^n, log ile (n küçük).
        let ln_c: f64 = (1..=n).map(|i| (i as f64).ln()).sum::<f64>()
            - (1..=k).map(|i| (i as f64).ln()).sum::<f64>()
            - (1..=n - k).map(|i| (i as f64).ln()).sum::<f64>();
        p += (ln_c - n as f64 * std::f64::consts::LN_2).exp();
    }
    p
}

fn header() -> &'static str {
    "| Seçici | Güvenli geçiş | Korelasyon en küçük / ortalama | Zor çift | Tempo ≤ %6 | Sanatçı (5'lik pencere) | Tohumlar arası ortak şarkı | Ön denetim ≠ planlayıcı |\n|---|---|---|---|---|---|---|---|"
}

fn causes(stats: &Stats) -> String {
    stats
        .causes
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Kartla yapılan ön denetim planlayıcının kendi kararıyla (aynı şarkının `PlanInput`'u) birebir
/// aynıdır; `None` dönen çift gerçekten hizalı planlanır (geometri payı ölçülür, beklenen 0).
#[test]
fn on_denetim_planlayicinin_kararini_birebir_verir() {
    for dance in [false, true] {
        let songs = library(dance);
        let mut rng = Rng(99);
        let (mut geometry, mut safe) = (0, 0);
        let trials = 20_000;
        for _ in 0..trials {
            let a = &songs[(rng.next() % songs.len() as u64) as usize];
            let b = &songs[(rng.next() % songs.len() as u64) as usize];
            let truth = alignment_block(&a.plan.traits(), &b.plan.traits(), PlanConfig::default());
            let predicted = transition_block(&align_traits(&a.card), &align_traits(&b.card));
            assert_eq!(truth, predicted, "{} → {}", a.card.path, b.card.path);
            let plan = plan_transition(&a.plan, &b.plan, PlanConfig::default());
            if truth.is_some() {
                assert_eq!(plan.style, TransitionStyle::Safe, "{}", plan.reason);
            }
            safe += usize::from(plan.style == TransitionStyle::Safe);
            geometry += usize::from(truth.is_none() && plan.style == TransitionStyle::Safe);
        }
        println!(
            "{}: rastgele çiftlerde güvenli {safe}/{trials}, geometri {geometry}",
            if dance { "G-dans" } else { "G-hepsi" }
        );
        assert_eq!(
            geometry, 0,
            "tam uzunluklu şarkılarda cümle başı hep bulunmalı"
        );
    }
}

/// M3 "güvenli geçişe düşme oranı" ve S7 kabulü (yöntem notunun sınama tohumlarında).
#[test]
fn otomatik_dj_setlerinde_guvenli_gecis_orani_dusuk() {
    // Bugünkü seçici: ön denetim terimi yok.
    let mut old = score::WEIGHTS;
    old.safe_transition = 0.0;
    old.variety = 0.0;
    println!("{}", header());
    for (name, dance) in [("G-hepsi", false), ("G-dans", true)] {
        let songs = library(dance);
        let (floor, capable) = library_floor(&songs);
        let first = measure(&songs, &score::WEIGHTS, &FIRST_HOLDOUT_SEEDS);
        println!("{}", first.row(&format!("{name}, S7, tohum 6–10")));
        let before = measure(&songs, &old, &HOLDOUT_SEEDS);
        let after = measure(&songs, &score::WEIGHTS, &HOLDOUT_SEEDS);
        println!(
            "{}\n{}",
            before.row(&format!("{name}, bugünkü")),
            after.row(&format!("{name}, S7"))
        );
        println!(
            "{name}: {} şarkı, hizaya uygun şarkı {:.1} %, rastgele çiftte hizalı {:.1} %",
            songs.len(),
            100.0 * capable,
            100.0 * floor
        );
        println!("{name} bugünkü nedenler: {}", causes(&before));
        println!("{name} S7 nedenler: {}", causes(&after));
        let better = before
            .per_set_safe
            .iter()
            .zip(&after.per_set_safe)
            .filter(|(b, a)| a < b)
            .count();
        let worse = before
            .per_set_safe
            .iter()
            .zip(&after.per_set_safe)
            .filter(|(b, a)| a > b)
            .count();
        let p = sign_test(better, worse);
        println!("{name}: işaret testi {better} iyi / {worse} kötü, p = {p:.2e}");

        // Kabul ölçütü (yöntem notu, önceden yazıldı).
        assert_eq!(after.disagree, 0);
        assert!(
            before.safe_rate() - after.safe_rate() >= 0.10,
            "{name}: güvenli geçiş {:.3} → {:.3}",
            before.safe_rate(),
            after.safe_rate()
        );
        assert!(p < 0.01, "{name}: işaret testi p = {p}");
        assert!(
            after.corr_min() >= 0.8,
            "{name}: korelasyon {:.3}",
            after.corr_min()
        );
        assert!(
            after.hard <= before.hard,
            "{name}: zor çift {} > {}",
            after.hard,
            before.hard
        );
        assert!(
            after.tempo_within_6 as f64 / after.pairs as f64
                >= before.tempo_within_6 as f64 / before.pairs as f64 - 0.02,
            "{name}: tempo ≤ %6 oranı düştü"
        );
        assert_eq!(
            after.artist_repeats, 0,
            "{name}: 5'lik pencerede sanatçı tekrarı"
        );
    }
}

/// Ağırlık taraması (yöntem notu): ayar tohumlarında her aday için tablo satırı. Uzun sürdüğü için
/// yalnızca `LYRASKA_S7_TARAMA=1` ile tablo yazar; değer seçimi bir kez yapılıp belgeye yazıldı.
#[test]
fn agirlik_taramasi_ayar_tohumlarinda() {
    let full: Vec<(f64, f64)> = [0.2, 0.3]
        .iter()
        .flat_map(|&w| [0.0, 0.1, 0.2, 0.3, 0.5].map(|v| (w, v)))
        .chain([0.0, 0.1].map(|w| (w, 0.0)))
        .collect();
    let candidates: Vec<(f64, f64)> = if std::env::var("LYRASKA_S7_TARAMA").is_ok() {
        full
    } else {
        vec![
            (0.0, 0.0),
            (score::WEIGHTS.safe_transition, score::WEIGHTS.variety),
        ]
    };
    println!("{}", header());
    for (name, dance) in [("G-hepsi", false), ("G-dans", true)] {
        let songs = library(dance);
        for &(w, v) in &candidates {
            let mut weights = score::WEIGHTS;
            weights.safe_transition = w;
            weights.variety = v;
            let stats = measure(&songs, &weights, &TUNING_SEEDS);
            println!("{}", stats.row(&format!("{name}, w = {w}, v = {v}")));
            println!("  nedenler: {}", causes(&stats));
            assert_eq!(stats.disagree, 0);
        }
    }
}

/// Çeşitlilik ve kapsamın **sabit kurulumu** (inceleme sonrası eklendi, 12 Kasım; yöntem notu Ek 3):
/// varsayılan eğri (yükselen tek tepe), 30 şarkı, tohum 1–10, keşif varsayılan. Belgedeki sayılar
/// bu kodla üretilir.
const DIVERSITY_SEEDS: std::ops::RangeInclusive<u64> = 1..=10;

/// Sabit kurulumda ölçülenler.
struct Diversity {
    /// İki tohumun setlerinde ortak şarkı oranı (45 çiftin ortalaması).
    overlap: f64,
    /// On setin birleşimindeki farklı şarkı sayısı.
    distinct: usize,
    /// Kütüphanede ve seçilenlerde hizaya uygun (kendi başına engeli olmayan) şarkı oranı.
    capable_library: f64,
    capable_selected: f64,
    /// Açılış şarkısının enerjisinin eğrinin başından uzaklığı (ortalama).
    open_gap: f64,
}

fn capable(card: &FeatureCard) -> bool {
    let t = align_traits(card);
    transition_block(&t, &t).is_none()
}

fn diversity(cards: &[FeatureCard], weights: &Weights) -> Diversity {
    let curve = EnergyCurve::default();
    let sets: Vec<Vec<&FeatureCard>> = DIVERSITY_SEEDS
        .map(|seed| {
            let request = SelectionRequest::new(SetLength::Tracks(SET_TRACKS), seed, NOW);
            let set = solve_with(cards, &request, &[], &[], &[], weights).unwrap();
            set.steps
                .iter()
                .map(|s| cards.iter().find(|c| c.path == s.path).unwrap())
                .collect()
        })
        .collect();
    let (mut shared, mut pairs) = (0.0, 0);
    for i in 0..sets.len() {
        for j in i + 1..sets.len() {
            let common = sets[i]
                .iter()
                .filter(|a| sets[j].iter().any(|b| b.path == a.path))
                .count();
            shared += common as f64 / sets[i].len() as f64;
            pairs += 1;
        }
    }
    let mut distinct: Vec<&str> = sets.iter().flatten().map(|c| c.path.as_str()).collect();
    distinct.sort_unstable();
    distinct.dedup();
    let selected: Vec<&&FeatureCard> = sets.iter().flatten().collect();
    let energy = |c: &FeatureCard| f64::from(c.energy.as_ref().map_or(0.5, |e| e.mean));
    Diversity {
        overlap: shared / pairs as f64,
        distinct: distinct.len(),
        capable_library: cards.iter().filter(|c| capable(c)).count() as f64 / cards.len() as f64,
        capable_selected: selected.iter().filter(|c| capable(c)).count() as f64
            / selected.len() as f64,
        open_gap: sets
            .iter()
            .map(|s| (energy(s[0]) - curve.target(0.0)).abs())
            .sum::<f64>()
            / sets.len() as f64,
    }
}

/// Tohumlar arası çeşitlilik ve kapsam, sabit kurulumda (bugünkü ↔ S7). **Regresyon denetimi sonradan
/// eklendi** (bağımsız inceleme, 12 Kasım): gerçek dağılımlı G kütüphanelerinde S7'nin ortak şarkı
/// oranı bugünkünden küçük olmalı. Sentetik 300 ve 1500 yalnızca yazdırılır (yön kuruluma bağlı).
#[test]
fn cesitlilik_ve_kapsam_sabit_kurulumda() {
    let mut old = score::WEIGHTS;
    old.safe_transition = 0.0;
    old.variety = 0.0;
    println!("| Kütüphane | Seçici | Ortak şarkı | Farklı şarkı (10 set) | Hizaya uygun: kütüphane / seçilen | Açılış enerji farkı |");
    println!("|---|---|---|---|---|---|");
    let libraries: Vec<(&str, Vec<FeatureCard>, bool)> = vec![
        (
            "G-hepsi",
            library(false).into_iter().map(|s| s.card).collect(),
            true,
        ),
        (
            "G-dans",
            library(true).into_iter().map(|s| s.card).collect(),
            true,
        ),
        ("sentetik 300", super::tests::library(300, 1), false),
        ("sentetik 1500", super::tests::library(1500, 22), false),
    ];
    for (name, cards, guarded) in &libraries {
        let before = diversity(cards, &old);
        let after = diversity(cards, &score::WEIGHTS);
        for (label, d) in [("bugünkü", &before), ("S7", &after)] {
            println!(
                "| {name} | {label} | {:.2} | {} | {:.1} % / {:.1} % | {:.3} |",
                d.overlap,
                d.distinct,
                100.0 * d.capable_library,
                100.0 * d.capable_selected,
                d.open_gap
            );
        }
        if *guarded {
            // Kesin küçük: ön denetim cezası tek başına (çeşitlilik payı 0) ortak oranı bugünkü gibi
            // 1,00'de bırakıyordu; eşitlik o bozmayı geçirirdi.
            assert!(
                after.overlap < before.overlap,
                "{name}: ortak şarkı {:.2} > {:.2}",
                after.overlap,
                before.overlap
            );
        }
    }
}
