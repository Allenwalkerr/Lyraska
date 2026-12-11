//! Ton karnesi: Lyraska'nın ton tespitinin GiantSteps Key ve GTZAN'da ölçümü (araştırma aracı; ses
//! depoya girmez). Yöntem ve önceden yazılı kabul: `docs/arastirma/ton-olcum/README.md`.
//!
//! - `cikar giantsteps <ses> <etiket> <sonuç.jsonl>`: `<ses>/<kimlik>.LOFI.mp3`, etiketler
//!   `<etiket>/key/<kimlik>.LOFI.key` (ve tür `<etiket>/genre/`), yani depodaki `annotations/` klasörü.
//! - `cikar gtzan <genres> <gtzan_key/genres> <sonuç.jsonl>`: `<genres>/<tür>/<tür>.<no>.wav`, etiketler
//!   `<tür>.<no>.lerch.txt` (0…11 majör, 12…23 minör, La'dan; −1 bilinmiyor, ölçülmez).
//!
//! Her parça programın kendi analiziyle (`spectrogram::analyze`) açılır; ölçülen `KeyAnalysis.key`
//! (şarkının tonu ve güveni). Satır başına bir parça yazılır; dosyada olan parça atlanır.
//!
//! - `degerlendir <sonuç.jsonl> [--esik t]`: MIREX ağırlıklı puan (mir_eval 0.8.2 kuralları), tam doğru,
//!   Camelot komşuluğu, hata dağılımı, kip karışıklığı, bootstrap %95 GA, güven dilimleri, önceden yazılı
//!   eşik kuralı ve 5 katlı dış örnek doğrulaması. `--esik`: verilen eşiği (ör. GiantSteps'te seçileni)
//!   bu sette dener.
//! - `ag <model.onnx> <girdi klasörü>`: ton v2'nin Rust yolu kanıtı (`docs/arastirma/ton-olcum/v2/`). madmom ton
//!   ağının ONNX'i (yerel paket; depoya girmez) tract ile çalıştırılır; girdi klasöründeki her `<ad>.f32` dosyası
//!   (küçük sonlu f32, T × 105 log-filtreli spektrogram) için 24 olasılık JSON satırı olarak yazılır.
//! - `ozellik <girdi klasörü> <çıktı klasörü>`: Ton paketi girişinin ölçümü (`v2/PAKET-ON-KAYIT.md`, 1. ölçüm).
//!   Her `<ad>.s16` (44,1 kHz mono int16, küçük sonlu; madmom'un `ffmpeg -f s16le -ac 1 -ar 44100` çıktısı) için
//!   programın özellik çıkarımı (`analysis::key_features`) `<çıktı>/<ad>.f32` olarak yazılır (`ag`'nin girdisi).
//! - `paket <referans.jsonl> <ses kökü> <paket klasörü> <sonuç.jsonl>`: ürünün yolu Ton paketiyle (3. ölçüm).
//!   Parçalar ve etiketler ton v2'nin sonuç dosyasından (`referans.jsonl`); ses `<kök>/<tür>/<parça>.wav`
//!   (GTZAN) ya da `<kök>/<parça>.wav` veya `.mp3` (GiantSteps). `<paket klasörü>/ton-modeli.onnx` programdaki gibi açılır;
//!   satırlar `cikar`'ınkiyle aynı biçimde (`degerlendir` okur), ek olarak `kaynak`, `referans` ve `ayni`.
//! - `bgate giantsteps|gtzan <ses> <etiket> <sonuç.jsonl>`: Essentia bgate'in Rust aktarımı
//!   (`analysis::key_bgate`; ön kayıt `docs/arastirma/ton-olcum/v2/BGATE-RUST.md`). Ses programın çözücüsüyle
//!   açılır, kanalların ortalaması alınır, 44,1 kHz değilse programın dönüştürücüsüyle çevrilir. Satırlar
//!   `cikar`'ınkiyle aynı biçimde (güven = Essentia `strength`; gösterilen = tahmin); ayrıca aşama süreleri ve
//!   aynı örneklerde bugünkü `key.rs` kromasının süresi.
//! - `bgate-ham <klasör>`: tanı. Klasördeki her `<ad>.f32` (küçük sonlu f32, 44,1 kHz tek kanal; Essentia
//!   `MonoLoader` çıktısı) aynı aktarımla çalıştırılır, satır başına bir JSON yazılır.
//! - `keyfinder-ham <ses.f32> <hız> <kanal> <ad>`: libKeyFinder'ın Rust aktarımı (`analysis::key_keyfinder`; ön kayıt
//!   `docs/arastirma/fuzyon-olcum/ON-KAYIT-KEYFINDER-RUST.md`) ham örneklerde: küçük sonlu f32, kanallar iç içe (ör.
//!   `ffmpeg -f f32le` çıktısı). Tek JSON satırı: ton, `key_t` indeksi, 24 benzerlik, 72 bant kroma, çerçeve, süre.
//! - `keyfinder <ses dosyası> <ad>`: aynısı programın çözücüsüyle (`Decoder`; dosyanın kendi hızı ve kanalları).

use lyraska_lib::analysis::key::{key_relation, ChromaAnalyzer, MarkedKey, KEY_CONFIDENCE_MIN};
use lyraska_lib::analysis::key_bgate::{self, BgateKey};
use lyraska_lib::analysis::key_keyfinder::{KeyFinderAnalyzer, KeyFinderKey};
use lyraska_lib::analysis::spectrogram::{analyze, Spectrogram};
use lyraska_lib::audio::decode::Decoder;
use lyraska_lib::audio::resample::Converter;
use lyraska_lib::audio::Sample;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Instant;

const BOOTSTRAP: usize = 10_000;
const SEED: u64 = 0x70E_4A2E;
/// Eşik kuralının hedefi: en iyi araçların GiantSteps düzeyi (CNN 74,6; Mixed-In-Key 74,60).
const RULE_TARGET: f64 = 74.6;
/// Eşik kuralının en küçük kapsaması.
const RULE_MIN_COVERAGE: f64 = 0.20;
/// Dış örnek doğrulamasının kat sayısı.
const FOLDS: usize = 5;
/// Önceden yazılı kabul (GiantSteps, ham cevap): KeyFinder düzeyi (Knees 2015, Tablo 5).
const ACCEPT: f64 = 59.30;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Bir ton: tonik (0 = Do … 11 = Si) ve kip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    tonic: u8,
    minor: bool,
}

impl Key {
    fn name(self) -> String {
        format!(
            "{} {}",
            NAMES[usize::from(self.tonic % 12)],
            if self.minor { "minor" } else { "major" }
        )
    }
}

/// mir_eval'in ton adı ("C minor", "Eb major", "F# minor"); ad tanınmazsa `None`.
fn parse_key_name(text: &str) -> Option<Key> {
    let mut words = text.split_whitespace();
    let (note, mode) = (words.next()?, words.next()?);
    if words.next().is_some() {
        return None;
    }
    let tonic = match note.to_lowercase().as_str() {
        "c" => 0,
        "c#" | "db" => 1,
        "d" => 2,
        "d#" | "eb" => 3,
        "e" => 4,
        "f" => 5,
        "f#" | "gb" => 6,
        "g" => 7,
        "g#" | "ab" => 8,
        "a" => 9,
        "a#" | "bb" => 10,
        "b" => 11,
        _ => return None,
    };
    let minor = match mode {
        "major" => false,
        "minor" => true,
        _ => return None,
    };
    Some(Key { tonic, minor })
}

/// GTZAN etiketi (Lerch): 0…11 majör, 12…23 minör, 0 = La; −1 bilinmiyor (`Ok(None)`).
fn gtzan_label(text: &str) -> Result<Option<Key>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let n: i32 = text.parse().map_err(|e| format!("etiket {text:?}: {e}"))?;
    match n {
        -1 => Ok(None),
        0..=23 => Ok(Some(Key {
            tonic: ((n % 12 + 9) % 12) as u8,
            minor: n >= 12,
        })),
        _ => Err(format!("etiket aralık dışı: {n}")),
    }
}

/// MIREX ilişki sınıfı (mir_eval `key.weighted_score`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mirex {
    Correct,
    Fifth,
    Relative,
    Parallel,
    Other,
}

const CLASSES: [(Mirex, &str); 5] = [
    (Mirex::Correct, "doğru"),
    (Mirex::Fifth, "beşli (yukarı)"),
    (Mirex::Relative, "göreli"),
    (Mirex::Parallel, "paralel"),
    (Mirex::Other, "başka"),
];

impl Mirex {
    fn score(self) -> f64 {
        match self {
            Self::Correct => 1.0,
            Self::Fifth => 0.5,
            Self::Relative => 0.3,
            Self::Parallel => 0.2,
            Self::Other => 0.0,
        }
    }

    fn label(self) -> &'static str {
        CLASSES
            .iter()
            .find(|(c, _)| *c == self)
            .map_or("?", |(_, l)| l)
    }
}

/// Etikete göre tahminin MIREX sınıfı; tahmin yoksa ("X") başka.
fn mirex_class(reference: Key, estimate: Option<Key>) -> Mirex {
    let Some(estimate) = estimate else {
        return Mirex::Other;
    };
    // Tahminin etikete göre yarım ton farkı (0..12).
    let step = (i16::from(estimate.tonic) - i16::from(reference.tonic)).rem_euclid(12);
    if estimate == reference {
        Mirex::Correct
    } else if estimate.minor == reference.minor && step == 7 {
        Mirex::Fifth
    } else if (!reference.minor && estimate.minor && step == 9)
        || (reference.minor && !estimate.minor && step == 3)
    {
        Mirex::Relative
    } else if estimate.minor != reference.minor && step == 0 {
        Mirex::Parallel
    } else {
        Mirex::Other
    }
}

/// Aşağı beşli: aynı kip, tahmin etiketin 7 yarım ton altı (MIREX 0, Camelot'ta komşu).
fn descending_fifth(reference: Key, estimate: Option<Key>) -> bool {
    estimate.is_some_and(|e| {
        e.minor == reference.minor
            && (i16::from(e.tonic) - i16::from(reference.tonic)).rem_euclid(12) == 5
    })
}

/// İki yönlü beşliyle puan (Korzeniowski–Widmer 2018 §3.2'nin tanımı: tahmin etiketin beşlisi "ya da
/// tersi"): MIREX puanının aynısı, yalnız aşağı beşli de 0,5. Bilgi için; kabul mir_eval kuralıyla.
fn score_two_way(reference: Key, estimate: Option<Key>) -> f64 {
    if descending_fifth(reference, estimate) {
        0.5
    } else {
        mirex_class(reference, estimate).score()
    }
}

/// Çift düzeyi ton uyumu (seçicinin kullandığı biçim): tahmini olan her parça çifti için bulunan iki
/// tonun Camelot komşusu olup olmadığı ile etiketlerin komşu olup olmadığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct PairStats {
    /// Tahminleri komşu bulunan çiftler ve bunların etiketleri de komşu olanları.
    found_compatible: (u64, u64),
    /// Tahminleri komşu bulunmayan çiftler ve bunların etiketleri komşu olanları.
    found_incompatible: (u64, u64),
}

impl PairStats {
    /// Etiketlere göre bütün çiftlerde komşuluk payı (taban).
    fn base_rate(&self) -> f64 {
        let n = self.found_compatible.0 + self.found_incompatible.0;
        (self.found_compatible.1 + self.found_incompatible.1) as f64 / n.max(1) as f64
    }
}

/// `items`: (etiket, tahmin). Tahmini olmayan parça çiftlere girmez.
fn pair_stats(items: &[(Key, Option<Key>)]) -> PairStats {
    let known: Vec<(Key, Key)> = items
        .iter()
        .filter_map(|&(label, estimate)| estimate.map(|e| (label, e)))
        .collect();
    let mut stats = PairStats::default();
    for (i, &(label_a, found_a)) in known.iter().enumerate() {
        for &(label_b, found_b) in &known[i + 1..] {
            let truth = u64::from(camelot_hit(label_a, Some(label_b)));
            let slot = if camelot_hit(found_a, Some(found_b)) {
                &mut stats.found_compatible
            } else {
                &mut stats.found_incompatible
            };
            slot.0 += 1;
            slot.1 += truth;
        }
    }
    stats
}

/// Camelot sayısı (1…12): Do majör 8B, la minör 8A.
fn camelot_number(key: Key) -> u8 {
    // Minör tonun sayısı göreli majörününkidir (3 yarım ton yukarı); Do majör 8, her beşli +1.
    let major = (usize::from(key.tonic) + if key.minor { 3 } else { 0 }) % 12;
    ((7 * major + 7) % 12 + 1) as u8
}

/// Camelot komşuluğu: aynı ton, aynı harfle bir yan ya da aynı sayı öteki harf
/// (`key::key_relation(..).is_hit()` ile aynı tanım).
fn camelot_hit(reference: Key, estimate: Option<Key>) -> bool {
    let Some(estimate) = estimate else {
        return false;
    };
    let (a, b) = (camelot_number(reference), camelot_number(estimate));
    let ring = (i16::from(a) - i16::from(b)).rem_euclid(12);
    estimate == reference
        || a == b
        || (estimate.minor == reference.minor && (ring == 1 || ring == 11))
}

/// Önceden yazılı eşik kuralı: güveni ≥ t olan parçalarda ağırlıklı puan (× 100) ≥ `target` ve
/// kapsama ≥ `min_coverage` olan en küçük t ∈ {0; 0,05; …; 0,95}. `items`: (güven, puan 0..1).
fn choose_threshold(items: &[(f64, f64)], target: f64, min_coverage: f64) -> Option<f64> {
    if items.is_empty() {
        return None;
    }
    candidates().find(|&t| {
        let chosen: Vec<f64> = items
            .iter()
            .filter(|(c, _)| *c >= t - 1e-12)
            .map(|p| p.1)
            .collect();
        !chosen.is_empty()
            && chosen.len() as f64 >= min_coverage * items.len() as f64
            && mean(&chosen) * 100.0 >= target
    })
}

fn candidates() -> impl Iterator<Item = f64> {
    (0..20).map(|i| f64::from(i) * 0.05)
}

/// SplitMix64: bootstrap ve kat bölmesi için sabit tohumlu üreteç.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Ortalamanın yüzdelik bootstrap %95 aralığı (parça yeniden örneklemesi).
fn bootstrap(values: &[f64], seed: u64) -> (f64, f64) {
    if values.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mut rng = Rng(seed);
    let n = values.len();
    let mut means: Vec<f64> = (0..BOOTSTRAP)
        .map(|_| (0..n).map(|_| values[rng.below(n)]).sum::<f64>() / n as f64)
        .collect();
    means.sort_by(f64::total_cmp);
    let lo = means[(BOOTSTRAP as f64 * 0.025) as usize];
    let hi = means[((BOOTSTRAP as f64 * 0.975) as usize).min(BOOTSTRAP - 1)];
    (lo, hi)
}

/// `n` öğeyi sabit tohumla `k` kata böler (karıştır, sırayla dağıt).
fn fold_of(n: usize, k: usize, seed: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let mut rng = Rng(seed);
    for i in (1..n).rev() {
        order.swap(i, rng.below(i + 1));
    }
    let mut fold = vec![0; n];
    for (position, &i) in order.iter().enumerate() {
        fold[i] = position % k;
    }
    fold
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("cikar") if args.len() == 5 => extract(&args[1], &args[2], &args[3], &args[4]),
        Some("ag") if args.len() == 3 => run_network(&args[1], &args[2]),
        Some("ozellik") if args.len() == 3 => write_features(&args[1], &args[2]),
        Some("paket") if args.len() == 5 => with_package(&args[1], &args[2], &args[3], &args[4]),
        Some("bgate") if args.len() == 5 => extract_bgate(&args[1], &args[2], &args[3], &args[4]),
        Some("bgate-ham") if args.len() == 2 => run_bgate_raw(&args[1]),
        Some("keyfinder-ham") if args.len() == 5 => {
            run_keyfinder_raw(&args[1], &args[2], &args[3], &args[4])
        }
        Some("keyfinder") if args.len() == 3 => run_keyfinder_decoded(&args[1], &args[2]),
        Some("degerlendir") if args.len() == 2 => evaluate(&args[1], None),
        Some("degerlendir") if args.len() == 4 && args[2] == "--esik" => args[3]
            .parse::<f64>()
            .map_err(|e| format!("eşik: {e}"))
            .and_then(|t| evaluate(&args[1], Some(t))),
        _ => Err(
            "kullanım: ton_olcum cikar|bgate giantsteps|gtzan <ses> <etiket> <sonuç.jsonl> | \
                  degerlendir <sonuç.jsonl> [--esik t] | ag <model.onnx> <girdi klasörü> | \
                  ozellik <girdi> <çıktı> | paket <referans.jsonl> <ses kökü> <paket> <sonuç.jsonl> | \
                  bgate-ham <klasör> | keyfinder-ham <ses.f32> <hız> <kanal> <ad> | \
                  keyfinder <ses dosyası> <ad>"
                .into(),
        ),
    };
    if let Err(e) = result {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

/// madmom ton ağının spektrogram bant sayısı (oktavda 24 bant, 65–2100 Hz, tekil kutular).
const NET_BANDS: usize = lyraska_lib::analysis::key_features::N_BANDS;

/// `ozellik`: her `.s16` dosyasının programdaki özellik çıkarımıyla kareleri (`.f32`, T × 105).
fn write_features(inputs: &str, out: &str) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut count = 0;
    for path in sorted_dir(Path::new(inputs))? {
        if path.extension().and_then(|e| e.to_str()) != Some("s16") {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let signal: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        let frames = lyraska_lib::analysis::key_features::spectrogram_i16(&signal);
        let flat: Vec<u8> = frames
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        std::fs::write(Path::new(out).join(format!("{name}.f32")), flat)
            .map_err(|e| e.to_string())?;
        count += 1;
    }
    eprintln!("{count} dosya");
    Ok(())
}

/// `paket`: ürünün yolu Ton paketiyle; parçalar ton v2'nin sonuç dosyasından.
fn with_package(reference: &str, audio: &str, package: &str, out: &str) -> Result<(), String> {
    use lyraska_lib::analysis::key_net;
    key_net::set_package_dir(Path::new(package).to_path_buf());
    if key_net::shared().is_none() {
        return Err(format!("{package}: ton paketi açılamadı"));
    }
    let mut tracks = Vec::new();
    for line in read_text(Path::new(reference))?.lines() {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let (Some(set), Some(id), Some(label)) = (
            v["set"].as_str(),
            v["parca"].as_str(),
            value_key(&v["etiket"]),
        ) else {
            return Err(format!("referans satırı eksik: {line}"));
        };
        let genre = v["tur"].as_str().unwrap_or("").to_owned();
        let file = if set == "gtzan" {
            Path::new(audio).join(&genre).join(format!("{id}.wav"))
        } else {
            // GiantSteps: WAV (yansı) ya da mp3 (asıl önizlemeler; mp3 çözücüsünün denetimi).
            let wav = Path::new(audio).join(format!("{id}.wav"));
            if wav.is_file() {
                wav
            } else {
                Path::new(audio).join(format!("{id}.mp3"))
            }
        };
        tracks.push((
            set.to_owned(),
            Track {
                id: id.to_owned(),
                genre,
                audio: file,
                label,
            },
            v["tahmin"].clone(),
        ));
    }
    let done: HashSet<String> = std::fs::File::open(out)
        .map(|f| {
            std::io::BufReader::new(f)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
                .filter_map(|v| v["parca"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    eprintln!("{} parça, {} tanesi dosyada", tracks.len(), done.len());
    for (set, track, reference) in tracks.iter().filter(|t| !done.contains(&t.1.id)) {
        if !track.audio.is_file() {
            continue;
        }
        let base = json!({"set": set, "parca": track.id, "tur": track.genre, "etiket": key_json(track.label), "aday": "ton-paketi"});
        let mut record = measure(track, base);
        record["referans"] = reference.clone();
        record["ayni"] = json!(
            value_key(&record["tahmin"]).is_some()
                && value_key(&record["tahmin"]) == value_key(reference)
        );
        if let Some(e) = record.get("hata") {
            eprintln!("atlandı {}: {e}", track.id);
        }
        writeln!(file, "{record}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `ag`: ONNX ağını tract ile her girdide çalıştırır ve olasılıkları yazar.
fn run_network(model_path: &str, inputs: &str) -> Result<(), String> {
    use tract_onnx::prelude::*;
    let model = tract_onnx::onnx()
        .model_for_path(model_path)
        .map_err(|e| e.to_string())?;
    for path in sorted_dir(Path::new(inputs))? {
        if path.extension().and_then(|e| e.to_str()) != Some("f32") {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let values: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let frames = values.len() / NET_BANDS;
        if frames == 0 || frames * NET_BANDS != values.len() {
            return Err(format!(
                "{}: boyut {NET_BANDS}'in katı değil",
                path.display()
            ));
        }
        let started = Instant::now();
        let plan = model
            .clone()
            .with_input_fact(0, f32::fact([1, 1, frames, NET_BANDS]).into())
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(|e| e.to_string())?;
        let tensor: Tensor =
            tract_ndarray::Array4::from_shape_vec((1, 1, frames, NET_BANDS), values)
                .map_err(|e| e.to_string())?
                .into();
        let outputs = plan.run(tvec!(tensor.into())).map_err(|e| e.to_string())?;
        let probs: Vec<f32> = outputs
            .first()
            .ok_or("çıktı yok")?
            .to_plain_array_view::<f32>()
            .map_err(|e| e.to_string())?
            .iter()
            .copied()
            .collect();
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        println!(
            "{}",
            json!({"parca": name, "kare": frames, "olasilik": probs, "sn": started.elapsed().as_secs_f64()})
        );
    }
    Ok(())
}

/// Ölçülecek bir parça: kimlik, tür, ses dosyası ve etiket.
struct Track {
    id: String,
    genre: String,
    audio: std::path::PathBuf,
    label: Key,
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn sorted_dir(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    Ok(entries)
}

fn giantsteps_tracks(audio: &str, labels: &str) -> Result<Vec<Track>, String> {
    let labels = Path::new(labels);
    let mut tracks = Vec::new();
    for path in sorted_dir(&labels.join("key"))? {
        let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(id) = file.strip_suffix(".LOFI.key") else {
            continue;
        };
        let text = read_text(&path)?;
        let label = parse_key_name(text.trim())
            .ok_or_else(|| format!("{file}: tanınmayan etiket {:?}", text.trim()))?;
        let genre = read_text(&labels.join("genre").join(format!("{id}.LOFI.genre")))
            .map(|g| g.trim().to_owned())
            .unwrap_or_default();
        tracks.push(Track {
            id: id.to_owned(),
            genre,
            audio: Path::new(audio).join(format!("{id}.LOFI.mp3")),
            label,
        });
    }
    Ok(tracks)
}

fn gtzan_tracks(genres: &str, labels: &str) -> Result<Vec<Track>, String> {
    let mut tracks = Vec::new();
    for dir in sorted_dir(Path::new(labels))? {
        let Some(genre) = dir.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !dir.is_dir() {
            continue;
        }
        for path in sorted_dir(&dir)? {
            let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(id) = file.strip_suffix(".lerch.txt") else {
                continue;
            };
            let Some(label) =
                gtzan_label(&read_text(&path)?).map_err(|e| format!("{file}: {e}"))?
            else {
                continue;
            };
            tracks.push(Track {
                id: id.to_owned(),
                audio: Path::new(genres).join(&genre).join(format!("{id}.wav")),
                genre: genre.clone(),
                label,
            });
        }
    }
    Ok(tracks)
}

fn key_json(key: Key) -> Value {
    json!({"tonik": key.tonic, "minor": key.minor, "ad": key.name(), "camelot": format!("{}{}", camelot_number(key), if key.minor { 'A' } else { 'B' })})
}

fn extract(set: &str, audio: &str, labels: &str, out: &str) -> Result<(), String> {
    extract_with(set, audio, labels, out, measure)
}

fn extract_bgate(set: &str, audio: &str, labels: &str, out: &str) -> Result<(), String> {
    extract_with(set, audio, labels, out, measure_bgate)
}

fn extract_with(
    set: &str,
    audio: &str,
    labels: &str,
    out: &str,
    measure: fn(&Track, Value) -> Value,
) -> Result<(), String> {
    let tracks = match set {
        "giantsteps" => giantsteps_tracks(audio, labels)?,
        "gtzan" => gtzan_tracks(audio, labels)?,
        _ => return Err(format!("bilinmeyen set {set}")),
    };
    let done: HashSet<String> = std::fs::File::open(out)
        .map(|f| {
            std::io::BufReader::new(f)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
                .filter_map(|v| v["parca"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    eprintln!("{} parça, {} tanesi dosyada", tracks.len(), done.len());
    for track in tracks.iter().filter(|t| !done.contains(&t.id)) {
        let base = json!({"set": set, "parca": track.id, "tur": track.genre, "etiket": key_json(track.label)});
        let record = measure(track, base);
        if let Some(e) = record.get("hata") {
            eprintln!("atlandı {}: {e}", track.id);
        }
        writeln!(file, "{record}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Bir parçanın analizi ve puanları.
fn measure(track: &Track, mut record: Value) -> Value {
    let started = Instant::now();
    let decoder = match Decoder::open(&track.audio) {
        Ok(d) => d,
        Err(e) => {
            record["hata"] = json!(format!("açılamadı: {e}"));
            return record;
        }
    };
    let duration = decoder.info().duration_secs;
    let spectrogram = Spectrogram::new();
    analyze(decoder, &spectrogram);
    // Çözme yarıda kesildiyse (bozuk kare) analiz o ana kadarki sesle yapılmıştır: kayda yazılır.
    record["kesik"] = json!(spectrogram.is_truncated());
    let Some(analysis) = spectrogram.key() else {
        record["hata"] = json!("ton analizi yok");
        return record;
    };
    let found = analysis.key;
    record["kaynak"] = json!(format!("{:?}", analysis.source));
    let estimate = found.map(|k| Key {
        tonic: k.tonic,
        minor: k.minor,
    });
    let shown = found.filter(|k| k.is_confident()).map(|k| Key {
        tonic: k.tonic,
        minor: k.minor,
    });
    // Örneğin kendi Camelot hesabı ürününkiyle aynı olmalı.
    if let (Some(k), Some(e)) = (found, estimate) {
        let marked = MarkedKey {
            tonic: track.label.tonic,
            minor: track.label.minor,
        };
        if k.camelot != camelot_number(e)
            || key_relation(&k, marked).is_hit() != camelot_hit(track.label, Some(e))
        {
            record["hata"] = json!("Camelot hesabı ürününkiyle uyuşmuyor");
            return record;
        }
    }
    let class = mirex_class(track.label, estimate);
    record["tahmin"] = estimate.map_or(Value::Null, key_json);
    record["gosterilen"] = shown.map_or(Value::Null, key_json);
    record["guven"] = json!(found.map(|k| f64::from(k.confidence)));
    record["akort"] = json!(f64::from(analysis.tuning));
    record["sinif"] = json!(class.label());
    record["puan"] = json!(class.score());
    record["puan_gosterilen"] = json!(mirex_class(track.label, shown).score());
    record["camelot_uyumlu"] = json!(camelot_hit(track.label, estimate));
    record["asagi_besli"] = json!(descending_fifth(track.label, estimate));
    record["sure_sn"] = json!(duration);
    record["analiz_sn"] = json!(started.elapsed().as_secs_f64());
    record
}

/// Dosyayı programın çözücüsüyle açar; kanalların ortalaması (Essentia `MonoMixer` "mix") ve hız.
fn decode_mono(path: &Path) -> Result<(Vec<Sample>, u32), String> {
    let mut decoder = Decoder::open(path).map_err(|e| format!("açılamadı: {e}"))?;
    let rate = decoder.info().sample_rate;
    let channels = decoder.info().channels.max(1);
    let mut mono = Vec::new();
    while let Some(chunk) = decoder
        .next_chunk()
        .map_err(|e| format!("çözülemedi: {e}"))?
    {
        mono.extend(
            chunk
                .chunks_exact(channels)
                .map(|f| f.iter().sum::<Sample>() / channels as Sample),
        );
    }
    Ok((mono, rate))
}

/// Tek kanalı programın dönüştürücüsüyle 44,1 kHz'e çevirir (zaten öyleyse kopyalar).
fn to_bgate_rate(mono: &[Sample], rate: u32) -> Result<Vec<Sample>, String> {
    if rate == key_bgate::SAMPLE_RATE {
        return Ok(mono.to_vec());
    }
    let mut converter =
        Converter::new(rate, 1, key_bgate::SAMPLE_RATE, 1).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(
        (mono.len() as f64 * f64::from(key_bgate::SAMPLE_RATE) / f64::from(rate)) as usize + 1,
    );
    for chunk in mono.chunks(8192) {
        out.extend_from_slice(converter.process(chunk).map_err(|e| e.to_string())?);
    }
    out.extend_from_slice(converter.finish().map_err(|e| e.to_string())?);
    Ok(out)
}

fn bgate_json(key: &BgateKey) -> Value {
    // Essentia'nın HPCP'si La'dan başlar; burada Do'dan başlayan sıraya çevrilir.
    let pcp: Vec<f64> = (0..12).map(|pc| key.pcp[(pc + 3) % 12]).collect();
    json!({"en_iyi_majör": key.best_major, "en_iyi_minör": key.best_minor, "cerceve": key.frames, "pcp_do": pcp})
}

/// Bir parçanın bgate aktarımıyla analizi (`measure` ile aynı alanlar ve aşama süreleri).
fn measure_bgate(track: &Track, mut record: Value) -> Value {
    let started = Instant::now();
    let (mono, rate) = match decode_mono(&track.audio) {
        Ok(v) => v,
        Err(e) => {
            record["hata"] = json!(e);
            return record;
        }
    };
    let decoded = started.elapsed().as_secs_f64();
    let converting = Instant::now();
    let samples = match to_bgate_rate(&mono, rate) {
        Ok(v) => v,
        Err(e) => {
            record["hata"] = json!(format!("dönüştürülemedi: {e}"));
            return record;
        }
    };
    let converted = converting.elapsed().as_secs_f64();
    let analysing = Instant::now();
    let found = key_bgate::estimate(&samples);
    let analysed = analysing.elapsed().as_secs_f64();
    let total = started.elapsed().as_secs_f64();
    // Aynı örneklerde (dosyanın kendi hızında) bugünkü `key.rs`: kroma + ton.
    let legacy = Instant::now();
    let mut chroma = ChromaAnalyzer::new(rate);
    for &x in &mono {
        chroma.add(x);
    }
    let legacy_key = chroma.finish().key;
    let legacy_seconds = legacy.elapsed().as_secs_f64();
    let Some(found) = found else {
        record["hata"] = json!("ton yok (sessiz ya da boş ses)");
        return record;
    };
    let estimate = Some(Key {
        tonic: found.tonic,
        minor: found.minor,
    });
    let class = mirex_class(track.label, estimate);
    record["aday"] = json!("bgate-rust");
    record["tahmin"] = estimate.map_or(Value::Null, key_json);
    record["gosterilen"] = record["tahmin"].clone();
    record["guven"] = json!(found.strength);
    record["sinif"] = json!(class.label());
    record["puan"] = json!(class.score());
    record["puan_gosterilen"] = json!(class.score());
    record["camelot_uyumlu"] = json!(camelot_hit(track.label, estimate));
    record["asagi_besli"] = json!(descending_fifth(track.label, estimate));
    record["bgate"] = bgate_json(&found);
    record["hiz"] = json!(rate);
    record["sure_sn"] = json!(mono.len() as f64 / f64::from(rate.max(1)));
    record["analiz_sn"] = json!(total);
    record["cozme_sn"] = json!(decoded);
    record["donusturme_sn"] = json!(converted);
    record["bgate_sn"] = json!(analysed);
    record["keyrs_sn"] = json!(legacy_seconds);
    record["keyrs_tahmin"] = legacy_key.map_or(Value::Null, |k| {
        key_json(Key {
            tonic: k.tonic,
            minor: k.minor,
        })
    });
    record
}

/// `bgate-ham`: Essentia'nın çözdüğü örneklerde (f32) aynı aktarım; satır başına bir JSON.
fn run_bgate_raw(dir: &str) -> Result<(), String> {
    for path in sorted_dir(Path::new(dir))? {
        if path.extension().and_then(|e| e.to_str()) != Some("f32") {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let samples: Vec<Sample> = bytes
            .chunks_exact(4)
            .map(|c| Sample::from(f32::from_le_bytes([c[0], c[1], c[2], c[3]])))
            .collect();
        let started = Instant::now();
        let found = key_bgate::estimate(&samples);
        let seconds = started.elapsed().as_secs_f64();
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        let mut record = json!({"parca": name, "ornek": samples.len(), "bgate_sn": seconds});
        match found {
            Some(k) => {
                record["tahmin"] = key_json(Key {
                    tonic: k.tonic,
                    minor: k.minor,
                });
                record["guven"] = json!(k.strength);
                record["bgate"] = bgate_json(&k);
            }
            None => record["hata"] = json!("ton yok"),
        }
        println!("{record}");
    }
    Ok(())
}

/// libKeyFinder aktarımının sonucunu JSON satırına yazar.
fn keyfinder_json(
    name: &str,
    key: &KeyFinderKey,
    rate: u32,
    channels: usize,
    seconds: f64,
) -> Value {
    json!({
        "parca": name,
        "tahmin": key.key.map_or(Value::Null, |(tonic, minor)| key_json(Key { tonic, minor })),
        "key_t": key.key_index,
        "guven": key.margin(),
        "kosinus": key.scores.to_vec(),
        "kroma": key.chroma.to_vec(),
        "cerceve": key.hops,
        "hiz": rate,
        "kanal": channels,
        "keyfinder_sn": seconds,
    })
}

/// `keyfinder-ham`: ham f32 örneklerde (kanallar iç içe) libKeyFinder aktarımı.
fn run_keyfinder_raw(path: &str, rate: &str, channels: &str, name: &str) -> Result<(), String> {
    let rate: u32 = rate.parse().map_err(|e| format!("hız: {e}"))?;
    let channels: usize = channels.parse().map_err(|e| format!("kanal: {e}"))?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let samples: Vec<Sample> = bytes
        .chunks_exact(4)
        .map(|c| Sample::from(f32::from_le_bytes([c[0], c[1], c[2], c[3]])))
        .collect();
    let started = Instant::now();
    let mut analyzer = KeyFinderAnalyzer::new(rate, channels).map_err(|e| e.to_string())?;
    analyzer.push(&samples);
    let key = analyzer.finish().map_err(|e| e.to_string())?;
    let seconds = started.elapsed().as_secs_f64();
    println!("{}", keyfinder_json(name, &key, rate, channels, seconds));
    Ok(())
}

/// `keyfinder`: programın çözücüsüyle açılan dosyada libKeyFinder aktarımı (çözme süresi ayrı yazılır).
fn run_keyfinder_decoded(path: &str, name: &str) -> Result<(), String> {
    let started = Instant::now();
    let mut decoder = Decoder::open(Path::new(path)).map_err(|e| format!("açılamadı: {e}"))?;
    let rate = decoder.info().sample_rate;
    let channels = decoder.info().channels.max(1);
    let mut samples = Vec::new();
    while let Some(chunk) = decoder
        .next_chunk()
        .map_err(|e| format!("çözülemedi: {e}"))?
    {
        samples.extend_from_slice(chunk);
    }
    let decoded = started.elapsed().as_secs_f64();
    let analysing = Instant::now();
    let mut analyzer = KeyFinderAnalyzer::new(rate, channels).map_err(|e| e.to_string())?;
    analyzer.push(&samples);
    let key = analyzer.finish().map_err(|e| e.to_string())?;
    let mut record = keyfinder_json(
        name,
        &key,
        rate,
        channels,
        analysing.elapsed().as_secs_f64(),
    );
    record["cozme_sn"] = json!(decoded);
    record["ornek"] = json!(samples.len() / channels);
    println!("{record}");
    Ok(())
}

/// Değerlendirilen bir parça.
struct Item {
    genre: String,
    label: Key,
    estimate: Option<Key>,
    confidence: f64,
    seconds: f64,
    truncated: bool,
}

impl Item {
    fn class(&self) -> Mirex {
        mirex_class(self.label, self.estimate)
    }
    fn score(&self) -> f64 {
        self.class().score()
    }
    fn shown(&self) -> Option<Key> {
        self.estimate
            .filter(|_| self.confidence >= f64::from(KEY_CONFIDENCE_MIN))
    }
}

fn value_key(v: &Value) -> Option<Key> {
    Some(Key {
        tonic: u8::try_from(v.get("tonik")?.as_u64()?).ok()?,
        minor: v.get("minor")?.as_bool()?,
    })
}

fn pct(x: f64) -> String {
    format!("{:.1}", x * 100.0).replace('.', ",")
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        f64::NAN
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// "nokta (alt–üst)" biçiminde yüzde ve bootstrap GA.
fn with_ci(values: &[f64], seed: u64) -> String {
    let (lo, hi) = bootstrap(values, seed);
    format!("{} ({}–{})", pct(mean(values)), pct(lo), pct(hi))
}

fn summary_row(name: &str, items: &[&Item], answer: impl Fn(&Item) -> Option<Key>) -> String {
    let score: Vec<f64> = items
        .iter()
        .map(|i| mirex_class(i.label, answer(i)).score())
        .collect();
    let exact: Vec<f64> = items
        .iter()
        .map(|i| f64::from(u8::from(answer(i) == Some(i.label))))
        .collect();
    let camelot: Vec<f64> = items
        .iter()
        .map(|i| f64::from(u8::from(camelot_hit(i.label, answer(i)))))
        .collect();
    let coverage = items.iter().filter(|i| answer(i).is_some()).count();
    format!(
        "| {name} | {} | {} | {} | {} | {} |",
        items.len(),
        with_ci(&score, SEED),
        with_ci(&exact, SEED + 1),
        with_ci(&camelot, SEED + 2),
        pct(coverage as f64 / items.len().max(1) as f64)
    )
}

fn load(path: &str) -> Result<(Vec<Item>, usize, String), String> {
    let text = read_text(Path::new(path))?;
    let mut items = Vec::new();
    let mut failed = 0;
    let mut set = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        set = v["set"].as_str().unwrap_or("").to_owned();
        if v.get("hata").is_some() {
            failed += 1;
            eprintln!("atlandı {}: {}", v["parca"], v["hata"]);
            continue;
        }
        let label = value_key(&v["etiket"]).ok_or("etiket okunamadı")?;
        items.push(Item {
            genre: v["tur"].as_str().unwrap_or("").to_owned(),
            label,
            estimate: value_key(&v["tahmin"]),
            confidence: v["guven"].as_f64().unwrap_or(0.0),
            seconds: v["analiz_sn"].as_f64().unwrap_or(0.0),
            truncated: v["kesik"].as_bool().unwrap_or(false),
        });
    }
    Ok((items, failed, set))
}

fn evaluate(path: &str, fixed: Option<f64>) -> Result<(), String> {
    let (items, failed, set) = load(path)?;
    let all: Vec<&Item> = items.iter().collect();
    println!(
        "# {set}: {} parça ölçüldü, {failed} açılamadı; parça başına analiz {:.2} sn\n",
        items.len(),
        mean(&items.iter().map(|i| i.seconds).collect::<Vec<_>>())
    );

    println!("## Özet (yüzde; parantez içi bootstrap %95 GA)\n");
    println!("| Cevap | Parça | Ağırlıklı puan | Tam doğru | Camelot komşuluğu | Kapsama |");
    println!("| --- | --- | --- | --- | --- | --- |");
    println!("{}", summary_row("Ham (ana ölçü)", &all, |i| i.estimate));
    println!(
        "{}",
        summary_row("Gösterilen (güven ≥ 0,35)", &all, Item::shown)
    );
    let raw = mean(&items.iter().map(Item::score).collect::<Vec<_>>()) * 100.0;
    if set == "giantsteps" {
        let (lo, _) = bootstrap(&items.iter().map(Item::score).collect::<Vec<_>>(), SEED);
        let verdict = if raw < ACCEPT {
            "RED"
        } else if lo * 100.0 < ACCEPT {
            "SINIRDA KABUL"
        } else {
            "KABUL"
        };
        println!(
            "\nÖnceden yazılı kabul (ham ağırlıklı puan ≥ {ACCEPT:.2}): {:.2} → **{verdict}**",
            raw
        );
    }

    println!(
        "\nÇözmesi yarıda kesilen (analizi kısmi) parça: {}",
        items.iter().filter(|i| i.truncated).count()
    );

    println!("\n## İki yönlü beşliyle (bilgi; Korzeniowski–Widmer 2018 §3.2 tanımı, kabul mir_eval kuralıyla)\n");
    let two_way: Vec<f64> = items
        .iter()
        .map(|i| score_two_way(i.label, i.estimate))
        .collect();
    println!("Ağırlıklı puan (ham): {}", with_ci(&two_way, SEED + 5));
    let best = candidates()
        .filter_map(|t| {
            let chosen: Vec<f64> = items
                .iter()
                .zip(&two_way)
                .filter(|(i, _)| i.confidence >= t - 1e-12)
                .map(|(_, s)| *s)
                .collect();
            (chosen.len() as f64 >= RULE_MIN_COVERAGE * items.len() as f64 && !chosen.is_empty())
                .then(|| (t, mean(&chosen)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((t, score)) = best {
        println!(
            "Eşik ızgarasında (kapsama ≥ %20) en yüksek: {} (t = {t:.2})",
            pct(score)
        );
    }
    let any_best = candidates()
        .filter_map(|t| {
            let chosen: Vec<f64> = items
                .iter()
                .zip(&two_way)
                .filter(|(i, _)| i.confidence >= t - 1e-12)
                .map(|(_, s)| *s)
                .collect();
            (!chosen.is_empty()).then(|| (t, mean(&chosen)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((t, score)) = any_best {
        println!(
            "Eşik ızgarasında (kapsama şartsız) en yüksek: {} (t = {t:.2})",
            pct(score)
        );
    }

    println!("\n## Çift düzeyi ton uyumu (Camelot komşuluğu; seçicinin kullandığı biçim)\n");
    for (name, answer) in [
        (
            "ham",
            &(|i: &Item| i.estimate) as &dyn Fn(&Item) -> Option<Key>,
        ),
        ("gösterilen (güven ≥ 0,35)", &|i: &Item| i.shown()),
    ] {
        let pairs: Vec<(Key, Option<Key>)> = items.iter().map(|i| (i.label, answer(i))).collect();
        let stats = pair_stats(&pairs);
        let rate = |(n, hit): (u64, u64)| hit as f64 / n.max(1) as f64;
        println!(
            "- {name}: komşu bulunan {} çiftte gerçekten komşu oranı %{}; komşu bulunmayan {} çiftte \
             %{}; taban (bütün çiftler) %{}; oran {:.2} kat",
            stats.found_compatible.0,
            pct(rate(stats.found_compatible)),
            stats.found_incompatible.0,
            pct(rate(stats.found_incompatible)),
            pct(stats.base_rate()),
            rate(stats.found_compatible) / rate(stats.found_incompatible).max(1e-12)
        );
    }

    println!("\n## Hata dağılımı (ham)\n");
    println!("| Sınıf | Parça | Pay |");
    println!("| --- | --- | --- |");
    for (class, label) in CLASSES {
        let n = items.iter().filter(|i| i.class() == class).count();
        println!(
            "| {label} | {n} | {} |",
            pct(n as f64 / items.len().max(1) as f64)
        );
    }
    let down = items
        .iter()
        .filter(|i| descending_fifth(i.label, i.estimate))
        .count();
    let none = items.iter().filter(|i| i.estimate.is_none()).count();
    println!("\n\"Başka\"nın içinde aşağı beşli: {down}; tahmin yok: {none}.");

    println!("\n## Kip karışıklığı (satır etiket, sütun tahmin)\n");
    println!("| Etiket | Majör | Minör | Yok |");
    println!("| --- | --- | --- | --- |");
    for (name, minor) in [("majör", false), ("minör", true)] {
        let row: Vec<&&Item> = all.iter().filter(|i| i.label.minor == minor).collect();
        let count = |f: &dyn Fn(Option<Key>) -> bool| row.iter().filter(|i| f(i.estimate)).count();
        println!(
            "| {name} ({}) | {} | {} | {} |",
            row.len(),
            count(&|e| e.is_some_and(|k| !k.minor)),
            count(&|e| e.is_some_and(|k| k.minor)),
            count(&|e| e.is_none())
        );
    }

    println!("\n## Türe göre (ham)\n");
    println!("| Tür | Parça | Ağırlıklı puan | Tam doğru |");
    println!("| --- | --- | --- | --- |");
    let mut genres: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in &items {
        genres.entry(item.genre.as_str()).or_default().push(item);
    }
    for (genre, group) in &genres {
        let score = mean(&group.iter().map(|i| i.score()).collect::<Vec<_>>());
        let exact = group.iter().filter(|i| i.estimate == Some(i.label)).count();
        println!(
            "| {genre} | {} | {} | {} |",
            group.len(),
            pct(score),
            pct(exact as f64 / group.len() as f64)
        );
    }

    calibration(&items, fixed);
    Ok(())
}

fn calibration(items: &[Item], fixed: Option<f64>) {
    println!("\n## Güven dilimleri (ham cevap)\n");
    println!("| Güven | Parça | Tam doğru | Ağırlıklı puan | Camelot komşuluğu |");
    println!("| --- | --- | --- | --- | --- |");
    for bin in 0..10 {
        let lo = f64::from(bin) / 10.0;
        let group: Vec<&Item> = items
            .iter()
            .filter(|i| {
                let b = ((i.confidence * 10.0).floor() as i32).clamp(0, 9);
                b == bin
            })
            .collect();
        if group.is_empty() {
            println!("| {lo:.1}–{:.1} | 0 | – | – | – |", lo + 0.1);
            continue;
        }
        let n = group.len() as f64;
        println!(
            "| {lo:.1}–{:.1} | {} | {} | {} | {} |",
            lo + 0.1,
            group.len(),
            pct(group.iter().filter(|i| i.estimate == Some(i.label)).count() as f64 / n),
            pct(mean(&group.iter().map(|i| i.score()).collect::<Vec<_>>())),
            pct(group
                .iter()
                .filter(|i| camelot_hit(i.label, i.estimate))
                .count() as f64
                / n),
        );
    }

    println!("\n## Bugünkü eşik (0,35) üstü ve altı\n");
    println!("| Küme | Parça | Ağırlıklı puan | Tam doğru | Camelot komşuluğu | Pay |");
    println!("| --- | --- | --- | --- | --- | --- |");
    let threshold = f64::from(KEY_CONFIDENCE_MIN);
    let above: Vec<&Item> = items.iter().filter(|i| i.confidence >= threshold).collect();
    let below: Vec<&Item> = items.iter().filter(|i| i.confidence < threshold).collect();
    println!("{}", summary_row("güven ≥ 0,35", &above, |i| i.estimate));
    println!("{}", summary_row("güven < 0,35", &below, |i| i.estimate));
    println!("(Son sütun burada o kümede tahmin olan parçaların payıdır; kümenin bütüne payı: üst {}, alt {}.)",
        pct(above.len() as f64 / items.len().max(1) as f64),
        pct(below.len() as f64 / items.len().max(1) as f64));

    println!("\n## Eşik kuralı (≥ t'de puan ≥ {RULE_TARGET} ve kapsama ≥ %20 olan en küçük t)\n");
    let pairs: Vec<(f64, f64)> = items.iter().map(|i| (i.confidence, i.score())).collect();
    println!("| t | Kapsama | Ağırlıklı puan (≥ t) |");
    println!("| --- | --- | --- |");
    for t in candidates() {
        let chosen: Vec<f64> = pairs
            .iter()
            .filter(|(c, _)| *c >= t - 1e-12)
            .map(|p| p.1)
            .collect();
        println!(
            "| {:.2} | {} | {} |",
            t,
            pct(chosen.len() as f64 / pairs.len().max(1) as f64),
            if chosen.is_empty() {
                "–".into()
            } else {
                pct(mean(&chosen))
            }
        );
    }
    let whole = choose_threshold(&pairs, RULE_TARGET, RULE_MIN_COVERAGE);
    println!(
        "\nBütün sette kuralın eşiği: {}",
        whole.map_or("yok (kuralı sağlayan t yok)".into(), |t| format!(
            "{t:.2}"
        ))
    );

    println!("\n## Dış örnek doğrulaması ({FOLDS} kat)\n");
    let fold = fold_of(items.len(), FOLDS, SEED + 7);
    let mut pooled = Vec::new();
    println!("| Kat | Eğitimde t | Sınanan parça | Seçilen | Ağırlıklı puan (seçilen) |");
    println!("| --- | --- | --- | --- | --- |");
    for k in 0..FOLDS {
        let train: Vec<(f64, f64)> = pairs
            .iter()
            .zip(&fold)
            .filter(|(_, &f)| f != k)
            .map(|(p, _)| *p)
            .collect();
        let test: Vec<(f64, f64)> = pairs
            .iter()
            .zip(&fold)
            .filter(|(_, &f)| f == k)
            .map(|(p, _)| *p)
            .collect();
        let t = choose_threshold(&train, RULE_TARGET, RULE_MIN_COVERAGE);
        let chosen: Vec<f64> = match t {
            Some(t) => test
                .iter()
                .filter(|(c, _)| *c >= t - 1e-12)
                .map(|p| p.1)
                .collect(),
            None => Vec::new(),
        };
        println!(
            "| {} | {} | {} | {} | {} |",
            k + 1,
            t.map_or("yok".into(), |t| format!("{t:.2}")),
            test.len(),
            chosen.len(),
            if chosen.is_empty() {
                "–".into()
            } else {
                pct(mean(&chosen))
            }
        );
        pooled.extend(chosen);
    }
    if pooled.is_empty() {
        println!("\nDış örnekte seçilen parça yok.");
    } else {
        let score = mean(&pooled) * 100.0;
        println!(
            "\nBirleşik dış örnek: {} parça (kapsama {}), ağırlıklı puan {} → {}",
            pooled.len(),
            pct(pooled.len() as f64 / items.len() as f64),
            with_ci(&pooled, SEED + 3),
            if score >= RULE_TARGET && whole.is_some() {
                "eşik önerilir"
            } else {
                "eşik önerilmez"
            }
        );
    }

    if let Some(t) = fixed {
        let chosen: Vec<f64> = pairs
            .iter()
            .filter(|(c, _)| *c >= t - 1e-12)
            .map(|p| p.1)
            .collect();
        println!(
            "\n## Verilen eşik t = {t:.2} bu sette\n\nKapsama {}, ağırlıklı puan {}",
            pct(chosen.len() as f64 / pairs.len().max(1) as f64),
            if chosen.is_empty() {
                "–".into()
            } else {
                with_ci(&chosen, SEED + 4)
            }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// mir_eval 0.8.2 `key.weighted_score`, 24 × 24 çift (etiket dış, tahmin iç; 0…11 majör Do'dan,
    /// 12…23 minör). T = 1, 5 = 0,5, 3 = 0,3, 2 = 0,2, 0 = 0. Üreten: `docs/arastirma/ton-olcum/mireval_tablo.py`.
    const MIREVAL_TABLE: &str = "T000000500002000000003000T000000500002000000003000T000000500002000000003000T000000503002000000000000T000000503002000000050000T000000003002000000050000T000000003002000000050000T000000003002000000050000T000000003002000000050000T000000003002000000050000T000000003002000000050000T000000003002200300000000T000000500000200300000000T000000500000200300000000T000000500000200300000000T000000500000200300000000T000000500000200300050000T000000000000200300050000T000000000000200300050000T000000000000200300050000T000300000000200000050000T000300000000200000050000T000300000000200000050000T";

    fn key(index: usize) -> Key {
        Key {
            tonic: (index % 12) as u8,
            minor: index >= 12,
        }
    }

    #[test]
    fn mirex_puani_mir_eval_ile_576_ciftte_ayni() {
        assert_eq!(MIREVAL_TABLE.len(), 576);
        for (n, code) in MIREVAL_TABLE.chars().enumerate() {
            let (reference, estimate) = (key(n / 24), key(n % 24));
            let want = match code {
                'T' => 1.0,
                '5' => 0.5,
                '3' => 0.3,
                '2' => 0.2,
                _ => 0.0,
            };
            let got = mirex_class(reference, Some(estimate)).score();
            assert!(
                (got - want).abs() < 1e-12,
                "{} / {}: {got} ≠ {want}",
                reference.name(),
                estimate.name()
            );
        }
        // Tahmin yok ("X"): 0.
        assert_eq!(mirex_class(key(0), None), Mirex::Other);
    }

    #[test]
    fn mirex_siniflari_ornekle() {
        let c = Key {
            tonic: 0,
            minor: false,
        };
        let g = Key {
            tonic: 7,
            minor: false,
        };
        let f = Key {
            tonic: 5,
            minor: false,
        };
        let a_minor = Key {
            tonic: 9,
            minor: true,
        };
        let c_minor = Key {
            tonic: 0,
            minor: true,
        };
        assert_eq!(mirex_class(c, Some(c)), Mirex::Correct);
        assert_eq!(mirex_class(c, Some(g)), Mirex::Fifth);
        // Aşağı beşli MIREX'te 0, ama Camelot komşusu.
        assert_eq!(mirex_class(c, Some(f)), Mirex::Other);
        assert!(descending_fifth(c, Some(f)));
        assert!(!descending_fifth(c, Some(g)));
        assert!(camelot_hit(c, Some(f)));
        assert_eq!(mirex_class(c, Some(a_minor)), Mirex::Relative);
        assert_eq!(mirex_class(a_minor, Some(c)), Mirex::Relative);
        assert_eq!(mirex_class(c, Some(c_minor)), Mirex::Parallel);
        assert!(!camelot_hit(c, Some(c_minor)));
        assert!(!camelot_hit(c, None));
    }

    #[test]
    fn camelot_carki() {
        let k = |tonic, minor| Key { tonic, minor };
        assert_eq!(camelot_number(k(0, false)), 8); // Do majör 8B
        assert_eq!(camelot_number(k(9, true)), 8); // la minör 8A
        assert_eq!(camelot_number(k(7, false)), 9); // Sol majör 9B
        assert_eq!(camelot_number(k(11, false)), 1); // Si majör 1B
        assert_eq!(camelot_number(k(8, true)), 1); // sol diyez minör 1A
        assert_eq!(camelot_number(k(5, false)), 7); // Fa majör 7B
        assert_eq!(camelot_number(k(4, true)), 9); // mi minör 9A
                                                   // Komşuluk: aynı, ±1 aynı harf, aynı sayı öteki harf.
        assert!(camelot_hit(k(9, true), Some(k(4, true)))); // 8A → 9A
        assert!(camelot_hit(k(9, true), Some(k(2, true)))); // 8A → 7A
        assert!(camelot_hit(k(9, true), Some(k(0, false)))); // 8A → 8B
        assert!(!camelot_hit(k(9, true), Some(k(7, false)))); // 8A → 9B
        assert!(!camelot_hit(k(9, true), Some(k(11, true)))); // 8A → 10A
    }

    #[test]
    fn etiketler_okunur() {
        assert_eq!(
            parse_key_name("C minor"),
            Some(Key {
                tonic: 0,
                minor: true
            })
        );
        assert_eq!(
            parse_key_name("Eb major"),
            Some(Key {
                tonic: 3,
                minor: false
            })
        );
        assert_eq!(
            parse_key_name("F# minor"),
            Some(Key {
                tonic: 6,
                minor: true
            })
        );
        assert_eq!(
            parse_key_name("Gb minor"),
            Some(Key {
                tonic: 6,
                minor: true
            })
        );
        assert_eq!(
            parse_key_name("Bb major"),
            Some(Key {
                tonic: 10,
                minor: false
            })
        );
        assert_eq!(parse_key_name("H minor"), None);
        assert_eq!(parse_key_name("C dorian"), None);
        assert_eq!(parse_key_name("X"), None);
        // GTZAN (Lerch): 0 = La majör, 3 = Do majör, 12 = la minör, 23 = sol diyez minör.
        let g = |s| gtzan_label(s).unwrap();
        assert_eq!(
            g("0"),
            Some(Key {
                tonic: 9,
                minor: false
            })
        );
        assert_eq!(
            g("3\n"),
            Some(Key {
                tonic: 0,
                minor: false
            })
        );
        assert_eq!(
            g("12"),
            Some(Key {
                tonic: 9,
                minor: true
            })
        );
        assert_eq!(
            g("23"),
            Some(Key {
                tonic: 8,
                minor: true
            })
        );
        assert_eq!(g("-1"), None);
        assert_eq!(g(""), None);
        assert!(gtzan_label("24").is_err());
        assert!(gtzan_label("abc").is_err());
    }

    #[test]
    fn esik_kurali() {
        // 10 parça, güven 0,02; 0,12; …; 0,92 (aday ızgarasına denk gelmez); 0,62 ve üstü doğru.
        let items: Vec<(f64, f64)> = (0..10)
            .map(|i| (f64::from(i) / 10.0 + 0.02, if i >= 6 { 1.0 } else { 0.0 }))
            .collect();
        let rule = |target, coverage| {
            choose_threshold(&items, target, coverage).map(|t| (t * 100.0).round() as i32)
        };
        // t = 0,45 ve 0,50: 5 parça, 4 doğru (80 ≥ 74,6), kapsama %50; 0,40: 4/6 (66,7) tutmaz.
        assert_eq!(rule(74.6, 0.2), Some(45));
        // Hedef 90: yalnızca 4/4 kümesi (t = 0,55), kapsama %40.
        assert_eq!(rule(90.0, 0.2), Some(55));
        // Kapsama şartı tutmazsa eşik yok.
        assert_eq!(rule(90.0, 0.5), None);
        assert_eq!(rule(74.6, 0.6), None);
        assert_eq!(choose_threshold(&[], 74.6, 0.2), None);
    }

    #[test]
    fn iki_yonlu_besli() {
        let k = |tonic, minor| Key { tonic, minor };
        // Do majör etiket: Sol majör (yukarı) ve Fa majör (aşağı) beşli ikisi de 0,5.
        assert_eq!(score_two_way(k(0, false), Some(k(7, false))), 0.5);
        assert_eq!(score_two_way(k(0, false), Some(k(5, false))), 0.5);
        // Öteki sınıflar MIREX'le aynı.
        assert_eq!(score_two_way(k(0, false), Some(k(0, false))), 1.0);
        assert_eq!(score_two_way(k(0, false), Some(k(9, true))), 0.3);
        assert_eq!(score_two_way(k(0, false), Some(k(0, true))), 0.2);
        assert_eq!(score_two_way(k(0, false), Some(k(2, false))), 0.0);
        assert_eq!(score_two_way(k(0, false), None), 0.0);
    }

    #[test]
    fn cift_duzeyi_uyum() {
        let k = |tonic, minor| Key { tonic, minor };
        // Etiketler: Do majör (8B), Sol majör (9B), Re bemol majör (3B). Tahminler: 1. ve 2. doğru;
        // 3. Fa majör (7B) bulunmuş; 4. parçanın tahmini yok (çiftlere girmez).
        let items = [
            (k(0, false), Some(k(0, false))),
            (k(7, false), Some(k(7, false))),
            (k(1, false), Some(k(5, false))),
            (k(0, false), None),
        ];
        let stats = pair_stats(&items);
        // Çiftler: (1,2) bulunan 8B–9B komşu, etiket komşu; (1,3) 8B–7B komşu, etiket 8B–3B değil;
        // (2,3) 9B–7B komşu değil, etiket 9B–3B değil.
        assert_eq!(stats.found_compatible, (2, 1));
        assert_eq!(stats.found_incompatible, (1, 0));
        assert!((stats.base_rate() - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(pair_stats(&[]), PairStats::default());
    }

    #[test]
    fn bootstrap_ve_katlar() {
        let values = [1.0; 50];
        assert_eq!(bootstrap(&values, 1), (1.0, 1.0));
        let mixed: Vec<f64> = (0..200).map(|i| f64::from(i % 2)).collect();
        let (lo, hi) = bootstrap(&mixed, 1);
        assert!(lo < 0.5 && hi > 0.5 && lo > 0.38 && hi < 0.62, "{lo} {hi}");
        let fold = fold_of(23, 5, 9);
        for k in 0..5 {
            let n = fold.iter().filter(|&&f| f == k).count();
            assert!((4..=5).contains(&n));
        }
        assert_eq!(fold, fold_of(23, 5, 9));
    }
}
