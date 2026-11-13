//! Tını vektörü v1'in GTZAN karnesi (Otomatik DJ S3; araştırma aracı; ses depoya girmez).
//! Yöntem ve önceden yazılı kabul: `docs/arastirma/tini-olcum/README.md`.
//!
//! - `cikar <genres klasörü> <bölme klasörü> <sonuç.jsonl>`: her parçayı programın kendi analiziyle
//!   (`spectrogram::analyze`) açar, saklanan 32 bant karelerinden `timbre::timbre_vector`'ü hesaplar,
//!   satır başına bir parça yazar. Dosyada olan parça atlanır (kaldığı yerden sürer).
//! - `degerlendir <sonuç.jsonl> [taban]`: k-NN tür isabeti. A: fault-filtered bölme (Kereliuk, Sturm,
//!   Larsen 2015; k doğrulamada seçilir, test 290 parça); B: türce dengeli rastgele 10 kat (k iç 5
//!   katla). Standartlaştırma yalnız başvuru kümesinden; ana ölçü standartlaştırılmış Öklid, ikincil
//!   kosinüs; %95 GA parça bootstrap'ı (10 000). `taban`: vektörün yalnız ilk 32 boyutu (göreli bant
//!   ortalaması).
//! - `karsilastir <a.jsonl> <tam|taban> <oklid|kosinus> <b.jsonl> <tam|taban> <oklid|kosinus>`: A'nın
//!   aynı test parçalarında eşli karşılaştırma (isabet farkı, eşli bootstrap %95 GA, McNemar kesin p).
//! - `dogrula <a.jsonl> [<b.jsonl> …]`: S3b için (ör. gömme modelinin katmanı) aday tanımlar arasından
//!   yalnız A'nın doğrulama kümesiyle seçim (başvuru = eğitim, Öklid, aynı k ızgarası); test kümesi
//!   okunmaz ve hiçbir sayı yazılmaz. Her dosyanın en iyi doğrulama isabeti; en yükseği seçilir,
//!   eşitlikte listede önce gelen.

use lyraska_lib::analysis::spectrogram::{analyze, Spectrogram};
use lyraska_lib::analysis::timbre::{cosine, euclidean, timbre_vector, Standardizer};
use lyraska_lib::audio::decode::Decoder;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, Write};
use std::path::Path;

const KS: [usize; 8] = [1, 3, 5, 7, 9, 11, 15, 21];
const BOOTSTRAP: usize = 10_000;
const SEED: u64 = 0x5EED_71A1;
const BASELINE_DIMS: usize = 32;
const SPLITS: [(&str, &str); 3] = [
    ("train_filtered.txt", "egitim"),
    ("valid_filtered.txt", "dogrulama"),
    ("test_filtered.txt", "test"),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("cikar") if args.len() == 4 => extract(&args[1], &args[2], &args[3]),
        Some("degerlendir") if args.len() >= 2 => {
            evaluate(&args[1], args.get(2).map(String::as_str) == Some("taban"))
        }
        Some("karsilastir") if args.len() == 7 => compare(&args[1..4], &args[4..7]),
        Some("dogrula") if args.len() >= 2 => select_on_validation(&args[1..]),
        _ => Err("kullanım: tini_olcum cikar <genres> <bölme> <sonuç.jsonl> | degerlendir <sonuç.jsonl> [taban] | karsilastir <a.jsonl> <tam|taban> <oklid|kosinus> <b.jsonl> <tam|taban> <oklid|kosinus> | dogrula <a.jsonl> [<b.jsonl> …]".into()),
    };
    if let Err(e) = result {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

fn read_splits(dir: &str) -> Result<BTreeMap<String, &'static str>, String> {
    let mut map = BTreeMap::new();
    for (file, name) in SPLITS {
        let text = std::fs::read_to_string(Path::new(dir).join(file))
            .map_err(|e| format!("{file}: {e}"))?;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let stem = Path::new(line)
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| format!("{file}: bozuk satır {line}"))?;
            map.insert(stem.to_owned(), name);
        }
    }
    Ok(map)
}

fn extract(genres: &str, split_dir: &str, out: &str) -> Result<(), String> {
    let splits = read_splits(split_dir)?;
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
    let mut genre_dirs: Vec<_> = std::fs::read_dir(genres)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    genre_dirs.sort();
    for dir in genre_dirs {
        let genre = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_owned();
        let mut songs: Vec<_> = std::fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "wav"))
            // Arşivdeki macOS "._" ek dosyaları ses değildir.
            .filter(|p| {
                !p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("._"))
            })
            .collect();
        songs.sort();
        for song in songs {
            let id = song
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_owned();
            if done.contains(&id) {
                continue;
            }
            let split = splits.get(&id).copied().unwrap_or("yok");
            let record = match Decoder::open(&song) {
                Err(e) => {
                    json!({"parca": id, "tur": genre, "bolme": split, "hata": format!("açılamadı: {e}")})
                }
                Ok(decoder) => {
                    let spectrogram = Spectrogram::new();
                    analyze(decoder, &spectrogram);
                    match spectrogram.snapshot() {
                        None => {
                            json!({"parca": id, "tur": genre, "bolme": split, "hata": "analiz bitmedi"})
                        }
                        Some(saved) => match timbre_vector(&saved.levels) {
                            None => {
                                json!({"parca": id, "tur": genre, "bolme": split, "kareler": saved.frames(), "hata": "vektör yok (sessiz ya da kısa)"})
                            }
                            Some(v) => json!({
                                "parca": id, "tur": genre, "bolme": split, "kareler": saved.frames(),
                                "vektor": v.iter().map(|x| (x * 1e4).round() / 1e4).collect::<Vec<_>>(),
                            }),
                        },
                    }
                }
            };
            if record.get("hata").is_some() {
                eprintln!("atlandı {id}: {}", record["hata"]);
            }
            writeln!(file, "{record}").map_err(|e| e.to_string())?;
        }
        eprintln!("{genre} bitti");
    }
    Ok(())
}

struct Item {
    id: String,
    genre: usize,
    split: String,
    vector: Vec<f64>,
}

type Metric = fn(&[f64], &[f64]) -> f64;

/// Bir sorgunun başvuru kümesindeki komşuları (uzaklık, tür), yakından uzağa.
fn neighbours(refs: &[(Vec<f64>, usize)], query: &[f64], metric: Metric) -> Vec<(f64, usize)> {
    let mut d: Vec<(f64, usize)> = refs.iter().map(|(v, g)| (metric(v, query), *g)).collect();
    d.sort_by(|a, b| a.0.total_cmp(&b.0));
    d
}

/// k-NN çoğunluk oyu. Eşitlikte, eşit oylu türlerden en yakın komşusu sıralı listede önce gelen
/// kazanır (sıra konumu tektir, belirlenimli). `sorted` kararlı sıralıdır: eşit uzaklıkta başvuru
/// kümesinin sırası korunur, bu yüzden tam eşit uzaklıklarda da sonuç her koşuda aynıdır.
fn vote(sorted: &[(f64, usize)], k: usize, classes: usize) -> usize {
    let mut count = vec![0usize; classes];
    let mut first = vec![usize::MAX; classes];
    for (pos, &(_, g)) in sorted.iter().take(k).enumerate() {
        count[g] += 1;
        first[g] = first[g].min(pos);
    }
    let mut best = 0;
    for g in 1..classes {
        if count[g] > count[best] || (count[g] == count[best] && first[g] < first[best]) {
            best = g;
        }
    }
    best
}

/// `train` başvuru (standartlaştırma da ondan), `test` sorgu: her k için tahminler.
fn predict_all(
    items: &[Item],
    train: &[usize],
    test: &[usize],
    metric: Metric,
    classes: usize,
) -> Vec<Vec<usize>> {
    let Some(std) = Standardizer::fit(train.iter().map(|&i| items[i].vector.as_slice())) else {
        return vec![Vec::new(); KS.len()];
    };
    let refs: Vec<(Vec<f64>, usize)> = train
        .iter()
        .map(|&i| (std.apply(&items[i].vector), items[i].genre))
        .collect();
    let mut out = vec![Vec::with_capacity(test.len()); KS.len()];
    for &q in test {
        let sorted = neighbours(&refs, &std.apply(&items[q].vector), metric);
        for (ki, &k) in KS.iter().enumerate() {
            out[ki].push(vote(&sorted, k, classes));
        }
    }
    out
}

fn accuracy(items: &[Item], test: &[usize], predicted: &[usize]) -> f64 {
    let hits = test
        .iter()
        .zip(predicted)
        .filter(|(&i, &p)| items[i].genre == p)
        .count();
    hits as f64 / test.len().max(1) as f64
}

/// En iyi k'nın sırası (eşitlikte küçük k).
fn best_k(scores: &[f64]) -> usize {
    let mut best = 0;
    for (i, &s) in scores.iter().enumerate() {
        if s > scores[best] + 1e-12 {
            best = i;
        }
    }
    best
}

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
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// Parça bootstrap'ı: %95 yüzdelik aralık.
fn bootstrap(correct: &[bool], seed: u64) -> (f64, f64) {
    let n = correct.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mut rng = Rng(seed);
    let mut means: Vec<f64> = (0..BOOTSTRAP)
        .map(|_| (0..n).filter(|_| correct[rng.below(n)]).count() as f64 / n as f64)
        .collect();
    means.sort_by(f64::total_cmp);
    (
        means[BOOTSTRAP * 25 / 1000],
        means[BOOTSTRAP * 975 / 1000 - 1],
    )
}

/// Türce dengeli `folds` kat (sabit tohum): her parçanın kat numarası.
fn stratified_folds(
    items: &[Item],
    subset: &[usize],
    folds: usize,
    classes: usize,
    rng: &mut Rng,
) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); folds];
    for g in 0..classes {
        let mut members: Vec<usize> = subset
            .iter()
            .copied()
            .filter(|&i| items[i].genre == g)
            .collect();
        rng.shuffle(&mut members);
        for (pos, i) in members.into_iter().enumerate() {
            out[pos % folds].push(i);
        }
    }
    out
}

/// Parçalar, tür adları ve vektörü olmayan parçalar.
type Loaded = (Vec<Item>, Vec<String>, Vec<String>);

/// Ölçüm dosyası: parçalar, tür adları (dosyadaki ilk görülüş sırasıyla), vektörü olmayan parçalar.
fn load(path: &str, baseline: bool) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut genres: Vec<String> = Vec::new();
    let mut items = Vec::new();
    let mut skipped = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let id = v["parca"].as_str().unwrap_or("").to_owned();
        let Some(vec) = v["vektor"].as_array() else {
            skipped.push(id);
            continue;
        };
        let mut vector: Vec<f64> = vec.iter().filter_map(Value::as_f64).collect();
        if baseline {
            vector.truncate(BASELINE_DIMS);
        }
        let genre_name = v["tur"].as_str().unwrap_or("").to_owned();
        let genre = match genres.iter().position(|g| *g == genre_name) {
            Some(g) => g,
            None => {
                genres.push(genre_name);
                genres.len() - 1
            }
        };
        let split = v["bolme"].as_str().unwrap_or("yok").to_owned();
        items.push(Item {
            id,
            genre,
            split,
            vector,
        });
    }
    Ok((items, genres, skipped))
}

/// Yalnız doğrulama kümesiyle aday seçimi (S3b ön kaydı): test parçaları tahmin edilmez.
fn select_on_validation(paths: &[String]) -> Result<(), String> {
    let mut best: Option<(usize, f64)> = None;
    for (n, path) in paths.iter().enumerate() {
        let (items, genres, _) = load(path, false)?;
        let by_split =
            |s: &str| -> Vec<usize> { (0..items.len()).filter(|&i| items[i].split == s).collect() };
        let (train, valid) = (by_split("egitim"), by_split("dogrulama"));
        let preds = predict_all(&items, &train, &valid, euclidean, genres.len());
        let scores: Vec<f64> = preds.iter().map(|p| accuracy(&items, &valid, p)).collect();
        let ki = best_k(&scores);
        println!(
            "{path}: doğrulamada k isabetleri {:?} → en iyi {:.4} (k = {})",
            KS.iter()
                .zip(&scores)
                .map(|(k, s)| format!("{k}:{s:.3}"))
                .collect::<Vec<_>>(),
            scores[ki],
            KS[ki]
        );
        if best.is_none_or(|(_, b)| scores[ki] > b + 1e-12) {
            best = Some((n, scores[ki]));
        }
    }
    if let Some((n, s)) = best {
        println!("SECILEN {} (doğrulama {s:.4})", paths[n]);
    }
    Ok(())
}

fn evaluate(path: &str, baseline: bool) -> Result<(), String> {
    let (items, genres, skipped) = load(path, baseline)?;
    let classes = genres.len();
    let dims = items.first().map_or(0, |i| i.vector.len());
    println!(
        "dosya {path}: {} parça, {dims} boyut, {classes} tür; atlanan {}: {:?}",
        items.len(),
        skipped.len(),
        skipped
    );

    let by_split =
        |s: &str| -> Vec<usize> { (0..items.len()).filter(|&i| items[i].split == s).collect() };
    let (train, valid, test) = (by_split("egitim"), by_split("dogrulama"), by_split("test"));
    let mut summary =
        json!({"dosya": path, "boyut": dims, "parca": items.len(), "atlanan": skipped});

    for (metric_name, metric) in [
        ("oklid", euclidean as Metric),
        ("kosinus", cosine as Metric),
    ] {
        // A: fault-filtered.
        let valid_pred = predict_all(&items, &train, &valid, metric, classes);
        let valid_scores: Vec<f64> = valid_pred
            .iter()
            .map(|p| accuracy(&items, &valid, p))
            .collect();
        let ki = best_k(&valid_scores);
        let reference: Vec<usize> = train.iter().chain(&valid).copied().collect();
        let test_pred = predict_all(&items, &reference, &test, metric, classes).swap_remove(ki);
        let correct: Vec<bool> = test
            .iter()
            .zip(&test_pred)
            .map(|(&i, &p)| items[i].genre == p)
            .collect();
        let acc = accuracy(&items, &test, &test_pred);
        let (lo, hi) = bootstrap(&correct, SEED);
        println!(
            "\n[{metric_name}] A fault-filtered: eğitim {} / doğrulama {} / test {}; doğrulamada k isabetleri {:?} → k = {}",
            train.len(), valid.len(), test.len(),
            KS.iter().zip(&valid_scores).map(|(k, s)| format!("{k}:{s:.3}")).collect::<Vec<_>>(), KS[ki]
        );
        println!("[{metric_name}] A test isabeti {acc:.4} (%95 GA {lo:.4}–{hi:.4})");
        let mut confusion = vec![vec![0usize; classes]; classes];
        for (&i, &p) in test.iter().zip(&test_pred) {
            confusion[items[i].genre][p] += 1;
        }
        println!(
            "karışıklık (satır gerçek, sütun tahmin): {}",
            genres.join(" ")
        );
        let mut per_genre = BTreeMap::new();
        for (g, row) in confusion.iter().enumerate() {
            let total: usize = row.iter().sum();
            let hit = row[g] as f64 / total.max(1) as f64;
            per_genre.insert(genres[g].clone(), json!({"isabet": hit, "parca": total}));
            println!("{:>10} {:?} isabet {hit:.3}", genres[g], row);
        }
        let mistakes: Vec<String> = test
            .iter()
            .zip(&test_pred)
            .filter(|(&i, &p)| items[i].genre != p)
            .map(|(&i, &p)| format!("{}→{}", items[i].id, genres[p]))
            .collect();

        // B: rastgele 10 kat, iç 5 kat.
        let all: Vec<usize> = (0..items.len()).collect();
        let mut rng = Rng(SEED);
        let outer = stratified_folds(&items, &all, 10, classes, &mut rng);
        let mut pooled = Vec::new();
        let mut chosen = Vec::new();
        for f in 0..outer.len() {
            let held = &outer[f];
            let training: Vec<usize> = outer
                .iter()
                .enumerate()
                .filter(|(g, _)| *g != f)
                .flat_map(|(_, v)| v.iter().copied())
                .collect();
            let inner = stratified_folds(&items, &training, 5, classes, &mut rng);
            let mut scores = vec![0.0; KS.len()];
            for j in 0..inner.len() {
                let inner_train: Vec<usize> = inner
                    .iter()
                    .enumerate()
                    .filter(|(h, _)| *h != j)
                    .flat_map(|(_, v)| v.iter().copied())
                    .collect();
                let preds = predict_all(&items, &inner_train, &inner[j], metric, classes);
                for (s, p) in scores.iter_mut().zip(&preds) {
                    *s += p
                        .iter()
                        .zip(&inner[j])
                        .filter(|(&p, &i)| items[i].genre == p)
                        .count() as f64;
                }
            }
            let k = best_k(&scores);
            chosen.push(KS[k]);
            let preds = predict_all(&items, &training, held, metric, classes).swap_remove(k);
            pooled.extend(held.iter().zip(&preds).map(|(&i, &p)| items[i].genre == p));
        }
        let b_acc = pooled.iter().filter(|&&c| c).count() as f64 / pooled.len().max(1) as f64;
        let (b_lo, b_hi) = bootstrap(&pooled, SEED ^ 1);
        println!("[{metric_name}] B rastgele 10 kat: isabet {b_acc:.4} (%95 GA {b_lo:.4}–{b_hi:.4}); katlarda k {chosen:?}");

        summary[metric_name] = json!({
            "A": {"k": KS[ki], "dogrulama": valid_scores, "isabet": acc, "ga": [lo, hi], "tur": per_genre,
                  "karisiklik": confusion, "turler": genres, "yanlislar": mistakes},
            "B": {"isabet": b_acc, "ga": [b_lo, b_hi], "k": chosen},
        });
    }
    println!("\nOZET {summary}");
    Ok(())
}

/// A protokolü (fault-filtered): k doğrulamada seçilir; test parçaları ve tahminleri.
fn fault_filtered(
    items: &[Item],
    metric: Metric,
    classes: usize,
) -> (usize, Vec<usize>, Vec<usize>) {
    let by_split =
        |s: &str| -> Vec<usize> { (0..items.len()).filter(|&i| items[i].split == s).collect() };
    let (train, valid, test) = (by_split("egitim"), by_split("dogrulama"), by_split("test"));
    let valid_pred = predict_all(items, &train, &valid, metric, classes);
    let scores: Vec<f64> = valid_pred
        .iter()
        .map(|p| accuracy(items, &valid, p))
        .collect();
    let ki = best_k(&scores);
    let reference: Vec<usize> = train.iter().chain(&valid).copied().collect();
    let pred = predict_all(items, &reference, &test, metric, classes).swap_remove(ki);
    (KS[ki], test, pred)
}

/// İki vektörün A protokolünde **eşli** karşılaştırması (aynı 290 test parçası): isabet farkı, eşli
/// bootstrap %95 GA (aynı parçalar birlikte yeniden örneklenir) ve McNemar kesin binom testi (iki
/// yönlü; yalnız birinin doğru bildiği parçalar).
fn compare(a: &[String], b: &[String]) -> Result<(), String> {
    let side = |spec: &[String]| -> Result<(BTreeMap<String, bool>, usize, f64), String> {
        let baseline = match spec[1].as_str() {
            "tam" => false,
            "taban" => true,
            other => return Err(format!("kip tam ya da taban olmalı: {other}")),
        };
        let metric: Metric = match spec[2].as_str() {
            "oklid" => euclidean,
            "kosinus" => cosine,
            other => return Err(format!("ölçü oklid ya da kosinus olmalı: {other}")),
        };
        let (items, genres, _) = load(&spec[0], baseline)?;
        let (k, test, pred) = fault_filtered(&items, metric, genres.len());
        let correct: BTreeMap<String, bool> = test
            .iter()
            .zip(&pred)
            .map(|(&i, &p)| (items[i].id.clone(), items[i].genre == p))
            .collect();
        let acc = correct.values().filter(|&&c| c).count() as f64 / correct.len().max(1) as f64;
        Ok((correct, k, acc))
    };
    let (ca, ka, acc_a) = side(a)?;
    let (cb, kb, acc_b) = side(b)?;
    if ca.keys().ne(cb.keys()) {
        return Err("iki dosyanın test parçaları aynı değil".into());
    }
    let pairs: Vec<(bool, bool)> = ca.iter().map(|(id, &x)| (x, cb[id])).collect();
    let n = pairs.len();
    let only_a = pairs.iter().filter(|&&(x, y)| x && !y).count();
    let only_b = pairs.iter().filter(|&&(x, y)| !x && y).count();
    let mut rng = Rng(SEED ^ 2);
    let mut diffs: Vec<f64> = (0..BOOTSTRAP)
        .map(|_| {
            (0..n)
                .map(|_| {
                    let (x, y) = pairs[rng.below(n)];
                    f64::from(u8::from(x)) - f64::from(u8::from(y))
                })
                .sum::<f64>()
                / n as f64
        })
        .collect();
    diffs.sort_by(f64::total_cmp);
    let (lo, hi) = (
        diffs[BOOTSTRAP * 25 / 1000],
        diffs[BOOTSTRAP * 975 / 1000 - 1],
    );
    let p = mcnemar_exact(only_a, only_b);
    println!(
        "A eşli: {} {} {} (k {ka}) {acc_a:.4}  ↔  {} {} {} (k {kb}) {acc_b:.4}; {n} parça",
        a[0], a[1], a[2], b[0], b[1], b[2]
    );
    println!(
        "fark {:+.4} (eşli bootstrap %95 GA {lo:+.4}…{hi:+.4}); yalnız a doğru {only_a}, yalnız b doğru {only_b}; McNemar kesin p = {p:.2e}",
        acc_a - acc_b
    );
    Ok(())
}

/// McNemar'ın kesin (binom, p = ½) iki yönlü testi.
fn mcnemar_exact(b: usize, c: usize) -> f64 {
    let n = b + c;
    if n == 0 {
        return 1.0;
    }
    // log C(n, i) − n·log 2, küçük kuyruk toplamı.
    let ln_fact = |m: usize| -> f64 { (1..=m).map(|v| (v as f64).ln()).sum() };
    let tail: f64 = (0..=b.min(c))
        .map(|i| {
            (ln_fact(n) - ln_fact(i) - ln_fact(n - i) - n as f64 * std::f64::consts::LN_2).exp()
        })
        .sum();
    (2.0 * tail).min(1.0)
}
