//! Yapı karnesi: Lyraska'nın şarkı yapısı analizinin (`analysis::structure`: bölüm sınırları, bölüm
//! etiketleri, droplar) SongFormBench'te ölçümü (araştırma aracı; ses depoya girmez). Yöntem ve önceden
//! yazılı kabul: `docs/arastirma/yapi-olcum/ON-KAYIT.md`.
//!
//! - `cikar <SongFormBench.jsonl> <ses kökü> <sonuç.jsonl>`: kümenin her şarkısı (`audio_path`, ses
//!   kökünün altında) programın kendi analiziyle açılır (`analyze_source_with`; şarkı açılınca çalışan
//!   hattın aynısı). `LYRASKA_RITIM_MODELI` bir model dosyası gösterirse ritim modeliyle (kurulumdaki
//!   yol), yoksa modelsiz. Ölçülen: `SongMap.sections` (başlangıç ve kümeleme etiketi; son bölümün sonu
//!   şarkının sonu), droplar ve güvenleri. Satır başına bir şarkı; dosyada olan şarkı atlanır.
//! - `degerlendir <SongFormBench.jsonl> <tahmin.jsonl> <şarkı-sonuçları.jsonl>`: SongFormer'ın resmî
//!   değerlendirme betiğinin (`evaluation/eval_infer_results.py`, `--prechorus2what verse`) ölçüleri:
//!   msaf 0.1.80 `eval.compute_results` (mir_eval 0.8.2 `segment.detection` ±0,5 / ±3 sn, kırpmasız ve
//!   kırpılmış; `segment.pairwise`; `segment.nce`) ve `postprocessing/calc_acc.py` (işlev etiketi
//!   doğruluğu; yalnızca tahmin işlev etiketi taşıyorsa). Tahmin dosyası her yöntem için aynı biçimdir
//!   (`msa`: `[[başlangıç, etiket], …, [son, "end"]]`); adayların çıktısı da bu biçime çevrilir.
//!   Şarkı başına sonuçlar ayrı dosyaya yazılır (eşli karşılaştırma ve mir_eval denetimi onu okur).

use lyraska_lib::analysis::rhythm_net::{RhythmNet, MODEL_SHA256};
use lyraska_lib::analysis::spectrogram::{analyze_source_with, NetRun, Spectrogram};
use lyraska_lib::analysis::structure::DROP_CONFIDENCE_MIN;
use lyraska_lib::audio::decode::Decoder;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Instant;

const BOOTSTRAP: usize = 10_000;
const SEED: u64 = 20_261_113;
/// SongFormBench'in işlev etiketleri (8 sınıf; değerlendirmede `pre-chorus` → `verse`).
const FUNCTIONAL: [&str; 8] = [
    "intro",
    "verse",
    "chorus",
    "bridge",
    "inst",
    "outro",
    "silence",
    "pre-chorus",
];
/// mir_eval `segment.pairwise` / `nce` kare boyu (saniye).
const FRAME_SIZE: f64 = 0.1;

/// `(başlangıç, etiket)` dizisi; son öğe `(son, "end")` (SongFormer'ın `MsaInfo`'su).
type Msa = Vec<(f64, String)>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("cikar") if args.len() == 4 => extract(&args[1], &args[2], &args[3]),
        Some("degerlendir") if args.len() == 4 => evaluate(&args[1], &args[2], &args[3]),
        _ => Err(
            "kullanım: yapi_olcum cikar <SongFormBench.jsonl> <ses kökü> <sonuç.jsonl> | \
                  degerlendir <SongFormBench.jsonl> <tahmin.jsonl> <şarkı-sonuçları.jsonl>"
                .into(),
        ),
    };
    if let Err(e) = result {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------------------------------------
// Küme ve tahmin dosyaları

/// SongFormBench'in bir şarkısı.
struct Song {
    id: String,
    /// "BHX" (HarmonixSet) ya da "BC" (CN).
    set: &'static str,
    audio: String,
    msa: Msa,
}

fn set_of(subset: &str) -> Result<&'static str, String> {
    match subset {
        "HarmonixSet" => Ok("BHX"),
        "CN" => Ok("BC"),
        _ => Err(format!("bilinmeyen alt küme {subset}")),
    }
}

fn read_lines(path: &str) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{path}: {e}")))
        .collect()
}

fn load_bench(path: &str) -> Result<Vec<Song>, String> {
    read_lines(path)?
        .iter()
        .map(|v| {
            let id = v["id"].as_str().ok_or("id yok")?.to_owned();
            let msa = v["labels"]
                .as_array()
                .ok_or("labels yok")?
                .iter()
                .map(|l| {
                    Ok((
                        l["start"].as_f64().ok_or("start yok")?,
                        l["label"].as_str().ok_or("label yok")?.to_owned(),
                    ))
                })
                .collect::<Result<Msa, String>>()?;
            if msa.last().map(|(_, l)| l.as_str()) != Some("end") {
                return Err(format!("{id}: son etiket end değil"));
            }
            Ok(Song {
                set: set_of(v["subset"].as_str().unwrap_or(""))?,
                audio: v["audio_path"].as_str().ok_or("audio_path yok")?.to_owned(),
                id,
                msa,
            })
        })
        .collect()
}

fn msa_of(v: &Value) -> Option<Msa> {
    v.as_array()?
        .iter()
        .map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_str()?.to_owned())))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// cikar: programın analizi

fn extract(bench: &str, root: &str, out: &str) -> Result<(), String> {
    let songs = load_bench(bench)?;
    let net = match std::env::var_os("LYRASKA_RITIM_MODELI") {
        Some(path) => Some(
            RhythmNet::open(Path::new(&path), MODEL_SHA256)
                .map_err(|e| format!("ritim modeli açılamadı: {e}"))?,
        ),
        None => None,
    };
    let method = if net.is_some() {
        "lyraska-modelli"
    } else {
        "lyraska"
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
    eprintln!("{} şarkı, {} tanesi dosyada", songs.len(), done.len());
    for song in songs.iter().filter(|s| !done.contains(&s.id)) {
        let record = measure(
            song,
            &Path::new(root).join(&song.audio),
            net.as_ref(),
            method,
        );
        if let Some(e) = record.get("hata") {
            eprintln!("atlandı {}: {e}", song.id);
        }
        writeln!(file, "{record}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn measure(song: &Song, audio: &Path, net: Option<&RhythmNet>, method: &str) -> Value {
    let mut record = json!({"set": song.set, "parca": song.id, "yontem": method});
    let started = Instant::now();
    let mut decoder = match Decoder::open(audio) {
        Ok(d) => d,
        Err(e) => {
            record["hata"] = json!(format!("açılamadı: {e}"));
            return record;
        }
    };
    let duration = decoder.info().duration_secs;
    let spectrogram = Spectrogram::new();
    // Ritim ölçümündeki gibi iki iş parçacığı (programda çalan şarkının analizi, 4 çekirdekte).
    analyze_source_with(
        &mut decoder,
        &spectrogram,
        &mut || {},
        net.map(|net| NetRun { net, threads: 2 }),
    );
    record["kesik"] = json!(spectrogram.is_truncated());
    record["sure_sn"] = json!(duration);
    match spectrogram.song_map() {
        Some(map) if !map.sections.is_empty() => {
            let mut msa: Vec<Value> = map
                .sections
                .iter()
                .map(|s| json!([s.start, format!("L{}", s.label)]))
                .collect();
            let end = map.sections.last().map_or(0.0, |s| s.end);
            msa.push(json!([end, "end"]));
            record["msa"] = json!(msa);
            record["droplar"] = json!(map.drops);
            record["drop_guven"] = json!(map.drop_confidence);
            record["olcu_guven"] = json!(map.meter_confidence);
            record["olcu"] = json!(map.meter);
        }
        _ => {
            // Harita yoksa program bölüm göstermez: bütün şarkı tek bölüm sayılır.
            record["harita_yok"] = json!(true);
            record["msa"] = json!([[0.0, "L0"], [duration.unwrap_or(0.0), "end"]]);
            record["droplar"] = json!([]);
            record["drop_guven"] = json!([]);
        }
    }
    record["bpm"] = json!(spectrogram.beat_grid().map(|g| g.bpm));
    record["analiz_sn"] = json!(started.elapsed().as_secs_f64());
    record
}

// ---------------------------------------------------------------------------------------------
// mir_eval 0.8.2 ve msaf 0.1.80'in ölçüleri (birebir aktarım)

type Intervals = Vec<[f64; 2]>;

/// SongFormer `to_inters_labels`: `[(t0, l0), (t1, l1), …, (tn, end)]` → aralıklar ve etiketler.
fn to_intervals(msa: &[(f64, String)]) -> (Intervals, Vec<String>) {
    let n = msa.len().saturating_sub(1);
    let intervals = (0..n).map(|i| [msa[i].0, msa[i + 1].0]).collect();
    let labels = msa[..n].iter().map(|(_, l)| l.clone()).collect();
    (intervals, labels)
}

/// `--prechorus2what verse`: ön nakarat kıtaya katılır (yedi sınıflı ana akım değerlendirme).
fn prechorus_to_verse(msa: &[(f64, String)]) -> Msa {
    msa.iter()
        .map(|(t, l)| {
            let l = if l == "pre-chorus" { "verse" } else { l };
            (*t, l.to_owned())
        })
        .collect()
}

/// numpy `round(x, 5)`: `rint(x · 10⁵) / 10⁵` (yarıda çifte).
fn round5(x: f64) -> f64 {
    (x * 1e5).round_ties_even() / 1e5
}

/// `util.intervals_to_boundaries`: bütün uçlar, 5 basamağa yuvarlanmış, tekil ve sıralı.
fn boundaries(intervals: &[[f64; 2]]) -> Vec<f64> {
    let mut b: Vec<f64> = intervals.iter().flatten().map(|&x| round5(x)).collect();
    b.sort_by(f64::total_cmp);
    b.dedup();
    b
}

/// `util.validate_intervals`: zamanlar ≥ 0 ve her aralığın süresi > 0 (yoksa mir_eval hata verir;
/// resmî betik şarkıyı atlar).
fn valid_intervals(intervals: &[[f64; 2]]) -> bool {
    intervals
        .iter()
        .all(|[s, e]| *s >= 0.0 && *e >= 0.0 && e > s)
}

/// `util.f_measure` (β = 1).
fn f_measure(precision: f64, recall: f64) -> f64 {
    if precision == 0.0 && recall == 0.0 {
        0.0
    } else {
        2.0 * precision * recall / (precision + recall)
    }
}

/// `util.match_events` ile en büyük eşleştirmenin boyu. Komşuluk `_fast_hit_windows` gibi:
/// tahmin `e` için `e − w ≤ r ≤ e + w`.
fn match_count(reference: &[f64], estimate: &[f64], window: f64) -> usize {
    let adjacency: Vec<Vec<usize>> = estimate
        .iter()
        .map(|&e| {
            let (lo, hi) = (e - window, e + window);
            (0..reference.len())
                .filter(|&r| reference[r] >= lo && reference[r] <= hi)
                .collect()
        })
        .collect();
    // Kuhn'un artıran yolları: en büyük eşleştirmenin boyu algoritmadan bağımsızdır (Hopcroft–Karp ile aynı).
    let mut matched: Vec<Option<usize>> = vec![None; reference.len()];
    fn augment(
        e: usize,
        adjacency: &[Vec<usize>],
        seen: &mut [bool],
        matched: &mut [Option<usize>],
    ) -> bool {
        for &r in &adjacency[e] {
            if seen[r] {
                continue;
            }
            seen[r] = true;
            if matched[r].is_none_or(|other| augment(other, adjacency, seen, matched)) {
                matched[r] = Some(e);
                return true;
            }
        }
        false
    }
    (0..estimate.len())
        .filter(|&e| {
            let mut seen = vec![false; reference.len()];
            augment(e, &adjacency, &mut seen, &mut matched)
        })
        .count()
}

/// `segment.detection`: (kesinlik, duyarlılık, F).
fn detection(reference: &[[f64; 2]], estimate: &[[f64; 2]], window: f64, trim: bool) -> [f64; 3] {
    let mut r = boundaries(reference);
    let mut e = boundaries(estimate);
    if trim {
        r = r.get(1..r.len().saturating_sub(1)).unwrap_or(&[]).to_vec();
        e = e.get(1..e.len().saturating_sub(1)).unwrap_or(&[]).to_vec();
    }
    if r.is_empty() || e.is_empty() {
        return [0.0; 3];
    }
    let m = match_count(&r, &e, window) as f64;
    let (p, rc) = (m / e.len() as f64, m / r.len() as f64);
    [p, rc, f_measure(p, rc)]
}

/// `util.adjust_intervals`: aralıkları `[t_min, t_max]`'a kırpar ya da uzatır.
fn adjust_intervals(
    mut intervals: Intervals,
    mut labels: Vec<String>,
    t_min: f64,
    t_max: Option<f64>,
) -> Result<(Intervals, Vec<String>), String> {
    if intervals.is_empty() {
        return Err("boş aralık".into());
    }
    if let Some(first) = intervals.iter().position(|[_, e]| *e >= t_min) {
        intervals.drain(..first);
        labels.drain(..first);
    }
    for iv in &mut intervals {
        iv[0] = iv[0].max(t_min);
        iv[1] = iv[1].max(t_min);
    }
    let lowest = intervals
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min);
    if lowest > t_min {
        intervals.insert(0, [t_min, lowest]);
        labels.insert(0, "__T_MIN".into());
    }
    if let Some(t_max) = t_max {
        if let Some(last) = intervals.iter().position(|[s, _]| *s > t_max) {
            intervals.truncate(last);
            labels.truncate(last);
        }
        if intervals.is_empty() {
            return Err("kırpınca aralık kalmadı".into());
        }
        for iv in &mut intervals {
            iv[0] = iv[0].min(t_max);
            iv[1] = iv[1].min(t_max);
        }
        let highest = max_of(&intervals);
        if highest < t_max {
            intervals.push([highest, t_max]);
            labels.push("__T_MAX".into());
        }
    }
    Ok((intervals, labels))
}

fn max_of(intervals: &[[f64; 2]]) -> f64 {
    intervals
        .iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
}

fn min_of(intervals: &[[f64; 2]]) -> f64 {
    intervals
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min)
}

/// numpy `allclose` (rtol 1e-5, atol 1e-8).
fn allclose(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 + 1e-5 * b.abs()
}

/// `util.intervals_to_samples` + `util.index_labels`: 0,1 sn'lik karelerin etiket sırası. Kare zamanları
/// numpy'deki gibi float32'de hesaplanır (`arange(n, dtype=float32) * 0.1`); aralığa düşmeyen kare
/// `None` etiketi alır.
fn frame_labels(intervals: &[[f64; 2]], labels: &[String]) -> Vec<usize> {
    let count = (max_of(intervals) / FRAME_SIZE).floor() as usize;
    let times: Vec<f64> = (0..count)
        .map(|i| f64::from(i as f32 * FRAME_SIZE as f32))
        .collect();
    let mut aligned: Vec<Option<&str>> = vec![None; count];
    for ([s, e], label) in intervals.iter().zip(labels) {
        let start = times.partition_point(|&t| t < *s);
        let end = times.partition_point(|&t| t <= *e);
        for slot in aligned.iter_mut().take(end).skip(start) {
            *slot = Some(label);
        }
    }
    // index_labels: küçük harfe çevrilmiş ad, sıralı tekil listede sırası (None → "none").
    let names: Vec<String> = aligned
        .iter()
        .map(|l| l.map_or_else(|| "none".to_owned(), str::to_lowercase))
        .collect();
    let mut unique: Vec<&String> = names.iter().collect();
    unique.sort();
    unique.dedup();
    let index: HashMap<&String, usize> = unique.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    names.iter().map(|n| index[n]).collect()
}

/// Kare etiketlerinden çapraz sayım tablosu (satır: başvuru sınıfı, sütun: tahmin sınıfı).
fn contingency(reference: &[usize], estimate: &[usize]) -> Vec<Vec<f64>> {
    let rows = reference.iter().max().map_or(0, |m| m + 1);
    let cols = estimate.iter().max().map_or(0, |m| m + 1);
    let mut table = vec![vec![0.0; cols]; rows];
    for (&r, &e) in reference.iter().zip(estimate) {
        table[r][e] += 1.0;
    }
    // np.unique: yalnızca görülen sınıflar (index_labels zaten 0..k sıkışık verir).
    table
}

/// `segment.pairwise`: (kesinlik, duyarlılık, F).
fn pairwise(reference: &[usize], estimate: &[usize]) -> [f64; 3] {
    let n = reference.len() as f64;
    let table = contingency(reference, estimate);
    let squares = |v: &mut dyn Iterator<Item = f64>| v.map(|x| x * x).sum::<f64>();
    let rows: Vec<f64> = table.iter().map(|r| r.iter().sum()).collect();
    let cols: Vec<f64> = (0..table.first().map_or(0, Vec::len))
        .map(|c| table.iter().map(|r| r[c]).sum())
        .collect();
    let agree_ref = (squares(&mut rows.iter().copied()) - n) / 2.0;
    let agree_est = (squares(&mut cols.iter().copied()) - n) / 2.0;
    let matches = (squares(&mut table.iter().flatten().copied()) - n) / 2.0;
    let (p, r) = (matches / agree_est, matches / agree_ref);
    [p, r, f_measure(p, r)]
}

/// scipy `stats.entropy(pk, base=2)`: `pk` toplamına bölünür.
fn entropy2(pk: &[f64]) -> f64 {
    let total: f64 = pk.iter().sum();
    -pk.iter()
        .map(|&p| p / total)
        .filter(|&p| p > 0.0)
        .map(|p| p * p.ln())
        .sum::<f64>()
        / 2f64.ln()
}

/// `segment.nce` (marginal = False): (S_o, S_u, S_F).
fn nce(reference: &[usize], estimate: &[usize]) -> [f64; 3] {
    let n = reference.len() as f64;
    let table: Vec<Vec<f64>> = contingency(reference, estimate)
        .into_iter()
        .map(|r| r.into_iter().map(|x| x / n).collect())
        .collect();
    let (rows, cols) = (table.len(), table.first().map_or(0, Vec::len));
    let p_ref: Vec<f64> = table.iter().map(|r| r.iter().sum()).collect();
    let column = |c: usize| -> Vec<f64> { table.iter().map(|r| r[c]).collect() };
    let p_est: Vec<f64> = (0..cols).map(|c| column(c).iter().sum()).collect();
    let true_given_est: f64 = (0..cols).map(|c| p_est[c] * entropy2(&column(c))).sum();
    let pred_given_ref: f64 = (0..rows).map(|r| p_ref[r] * entropy2(&table[r])).sum();
    let (z_ref, z_est) = ((rows as f64).log2(), (cols as f64).log2());
    let under = if z_ref > 0.0 {
        1.0 - true_given_est / z_ref
    } else {
        0.0
    };
    let over = if z_est > 0.0 {
        1.0 - pred_given_ref / z_est
    } else {
        0.0
    };
    [over, under, f_measure(over, under)]
}

/// Python `int(round(t, 3) * 1000)`: üç basamağa doğru yuvarlama (ondalık açılımla), sonra kesme.
fn millis(t: f64) -> i64 {
    let rounded: f64 = format!("{t:.3}").parse().unwrap_or(t);
    (rounded * 1000.0) as i64
}

/// SongFormer `postprocessing/calc_acc.py` `cal_acc`: ortak zaman aralığında etiketi doğru kare payı.
fn accuracy(reference: &[(f64, String)], estimate: &[(f64, String)]) -> f64 {
    let rt: Vec<i64> = reference.iter().map(|(t, _)| millis(*t)).collect();
    let et: Vec<i64> = estimate.iter().map(|(t, _)| millis(*t)).collect();
    let start = rt[0].max(et[0]);
    let end = rt[rt.len() - 1].min(et[et.len() - 1]);
    let mut points: Vec<i64> = vec![start, end];
    points.extend(rt.iter().chain(&et).filter(|&&t| t >= start && t <= end));
    points.sort_unstable();
    points.dedup();
    // bisect_right(times, t) - 1; Python'da −1 son öğeyi verir.
    let label_at = |times: &[i64], msa: &[(f64, String)], t: i64| -> String {
        let i = times.partition_point(|&x| x <= t);
        let idx = if i == 0 { msa.len() - 1 } else { i - 1 };
        msa[idx].1.clone()
    };
    let (mut total, mut score) = (0i64, 0i64);
    for w in points.windows(2) {
        let duration = w[1] - w[0];
        total += duration;
        if label_at(&rt, reference, w[0]) == label_at(&et, estimate, w[0]) {
            score += duration;
        }
    }
    score as f64 / total as f64
}

/// Bir şarkının bütün ölçüleri (msaf `compute_results` + `cal_acc`).
#[derive(Debug, Clone, Default, PartialEq)]
struct Scores {
    hr05: [f64; 3],
    hr3: [f64; 3],
    hr05_trim: [f64; 3],
    hr3_trim: [f64; 3],
    pairwise: [f64; 3],
    nce: [f64; 3],
    acc: Option<f64>,
}

fn score_song(reference: &[(f64, String)], estimate: &[(f64, String)]) -> Result<Scores, String> {
    let (reference, estimate) = (prechorus_to_verse(reference), prechorus_to_verse(estimate));
    if reference.len() < 2 || estimate.len() < 2 {
        return Err("en az bir bölüm gerekli".into());
    }
    let (ri, rl) = to_intervals(&reference);
    let (ei, el) = to_intervals(&estimate);
    if !valid_intervals(&ri) || !valid_intervals(&ei) {
        return Err("geçersiz aralık (süre ≤ 0 ya da eksi zaman)".into());
    }
    let mut s = Scores {
        hr3: detection(&ri, &ei, 3.0, false),
        hr05: detection(&ri, &ei, 0.5, false),
        hr3_trim: detection(&ri, &ei, 3.0, true),
        hr05_trim: detection(&ri, &ei, 0.5, true),
        ..Scores::default()
    };
    let (ri, rl) = adjust_intervals(ri, rl, 0.0, None)?;
    let t_max = max_of(&ri);
    let (ei, el) = adjust_intervals(ei, el, 0.0, Some(t_max))?;
    for iv in [&ri, &ei] {
        if !allclose(min_of(iv), 0.0) {
            return Err("bölümler 0'da başlamıyor".into());
        }
    }
    if !valid_intervals(&ri) || !valid_intervals(&ei) {
        return Err("kırpınca geçersiz aralık".into());
    }
    if !allclose(max_of(&ri), max_of(&ei)) {
        return Err("bitişler uyuşmuyor".into());
    }
    let (fr, fe) = (frame_labels(&ri, &rl), frame_labels(&ei, &el));
    s.pairwise = pairwise(&fr, &fe);
    s.nce = nce(&fr, &fe);
    let functional = estimate[..estimate.len() - 1]
        .iter()
        .all(|(_, l)| FUNCTIONAL.contains(&l.as_str()));
    if functional {
        s.acc = Some(accuracy(&reference, &estimate));
    }
    Ok(s)
}

// ---------------------------------------------------------------------------------------------
// Drop (bilgi): güvenli dropların başvurudaki sınırlara ve nakarat girişlerine uzaklığı

/// Başvurudaki iç sınırlar (ilk ve son hariç) ve nakarat girişleri (önceki bölüm nakarat değilken
/// nakarat başlayan an).
fn reference_marks(reference: &[(f64, String)]) -> (Vec<f64>, Vec<f64>) {
    let n = reference.len();
    let inner: Vec<f64> = reference[1..n.saturating_sub(1)]
        .iter()
        .map(|(t, _)| *t)
        .collect();
    let chorus: Vec<f64> = (1..n.saturating_sub(1))
        .filter(|&i| reference[i].1 == "chorus" && reference[i - 1].1 != "chorus")
        .map(|i| reference[i].0)
        .collect();
    (inner, chorus)
}

fn near(t: f64, marks: &[f64], window: f64) -> bool {
    marks.iter().any(|m| (m - t).abs() <= window)
}

// ---------------------------------------------------------------------------------------------
// degerlendir

/// SplitMix64: bootstrap için sabit tohumlu üreteç.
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

/// Ortalamanın yüzdelik bootstrap %95 aralığı (şarkı yeniden örneklemesi).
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

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        f64::NAN
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn num(x: f64) -> String {
    format!("{x:.3}").replace('.', ",")
}

fn with_ci(values: &[f64], seed: u64) -> String {
    let (lo, hi) = bootstrap(values, seed);
    format!("{} ({}–{})", num(mean(values)), num(lo), num(hi))
}

fn evaluate(bench: &str, predictions: &str, out: &str) -> Result<(), String> {
    let songs: HashMap<String, Song> = load_bench(bench)?
        .into_iter()
        .map(|s| (s.id.clone(), s))
        .collect();
    let mut per_set: BTreeMap<&'static str, Vec<(Scores, Value)>> = BTreeMap::new();
    let mut failed: Vec<String> = Vec::new();
    let mut method = String::new();
    let mut file = std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?;
    for v in read_lines(predictions)? {
        let id = v["parca"].as_str().unwrap_or("").to_owned();
        method = v["yontem"].as_str().unwrap_or("").to_owned();
        let Some(song) = songs.get(&id) else {
            return Err(format!("kümede yok: {id}"));
        };
        if let Some(e) = v.get("hata") {
            failed.push(format!("{id}: {e}"));
            continue;
        }
        let estimate = msa_of(&v["msa"]).ok_or_else(|| format!("{id}: msa okunamadı"))?;
        let scores = match score_song(&song.msa, &estimate) {
            Ok(s) => s,
            Err(e) => {
                failed.push(format!("{id}: {e}"));
                continue;
            }
        };
        let row = json!({
            "set": song.set, "parca": id, "yontem": method,
            "hr05": scores.hr05, "hr3": scores.hr3, "hr05_trim": scores.hr05_trim,
            "hr3_trim": scores.hr3_trim, "pairwise": scores.pairwise, "nce": scores.nce,
            "acc": scores.acc, "bolum_sayisi": estimate.len() - 1,
            "basvuru_bolum_sayisi": song.msa.len() - 1,
        });
        writeln!(file, "{row}").map_err(|e| e.to_string())?;
        per_set.entry(song.set).or_default().push((scores, v));
    }
    println!("# Yapı karnesi: {method}\n");
    if !failed.is_empty() {
        println!(
            "Değerlendirilemeyen {}: {}\n",
            failed.len(),
            failed.join("; ")
        );
    }
    println!(
        "Ortalama (bootstrap %95 GA, 10 000 tekrar). HR: msaf/mir_eval kırpmasız (yayımlanmış sayılarla aynı); \
         HRt: kırpılmış (ilk ve son sınır atılır).\n"
    );
    println!("| Küme | Şarkı | HR.5F | HR3F | HR.5P | HR.5R | HRt.5F | HRt3F | PWF | Sf | So | Su | ACC | Bölüm (tahmin / başvuru) |");
    println!("| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | --- | --- | ---: | ---: | --- | ---: |");
    for (set, rows) in &per_set {
        let pick =
            |f: &dyn Fn(&Scores) -> f64| -> Vec<f64> { rows.iter().map(|(s, _)| f(s)).collect() };
        let acc: Vec<f64> = rows.iter().filter_map(|(s, _)| s.acc).collect();
        let segments = mean(
            &rows
                .iter()
                .map(|(_, v)| msa_of(&v["msa"]).map_or(0.0, |m| (m.len() - 1) as f64))
                .collect::<Vec<_>>(),
        );
        let ref_segments = mean(
            &rows
                .iter()
                .filter_map(|(_, v)| songs.get(v["parca"].as_str().unwrap_or("")))
                .map(|s| (s.msa.len() - 1) as f64)
                .collect::<Vec<_>>(),
        );
        println!(
            "| {set} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} / {} |",
            rows.len(),
            with_ci(&pick(&|s| s.hr05[2]), SEED),
            with_ci(&pick(&|s| s.hr3[2]), SEED + 1),
            num(mean(&pick(&|s| s.hr05[0]))),
            num(mean(&pick(&|s| s.hr05[1]))),
            num(mean(&pick(&|s| s.hr05_trim[2]))),
            num(mean(&pick(&|s| s.hr3_trim[2]))),
            with_ci(&pick(&|s| s.pairwise[2]), SEED + 2),
            with_ci(&pick(&|s| s.nce[2]), SEED + 3),
            num(mean(&pick(&|s| s.nce[0]))),
            num(mean(&pick(&|s| s.nce[1]))),
            if acc.len() == rows.len() {
                with_ci(&acc, SEED + 4)
            } else {
                "—".into()
            },
            format!("{segments:.1}").replace('.', ","),
            format!("{ref_segments:.1}").replace('.', ","),
        );
    }
    drop_report(&per_set, &songs);
    Ok(())
}

/// Drop (bilgi): güvenli dropların başvurudaki iç sınırlara ve nakarat girişlerine ±0,5 / ±3 sn yakınlığı.
fn drop_report(
    per_set: &BTreeMap<&'static str, Vec<(Scores, Value)>>,
    songs: &HashMap<String, Song>,
) {
    let has_drops = per_set
        .values()
        .flatten()
        .any(|(_, v)| v.get("drop_guven").is_some());
    if !has_drops {
        return;
    }
    println!("\n## Drop (bilgi; kabul vermez)\n");
    println!("Güvenli drop: güven ≥ {DROP_CONFIDENCE_MIN}. Nakarat girişi: önceki bölüm nakarat değilken başlayan nakarat.\n");
    println!("| Küme | Şarkı | Dropu olan şarkı | Drop / şarkı | Sınıra ±0,5 sn | Sınıra ±3 sn | Nakarat girişine ±0,5 sn | Nakarat girişine ±3 sn |");
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for (set, rows) in per_set {
        let (mut drops, mut with, mut b05, mut b3, mut c05, mut c3) = (0usize, 0usize, 0, 0, 0, 0);
        for (_, v) in rows {
            let Some(song) = songs.get(v["parca"].as_str().unwrap_or("")) else {
                continue;
            };
            let (inner, chorus) = reference_marks(&prechorus_to_verse(&song.msa));
            let times = v["droplar"].as_array().cloned().unwrap_or_default();
            let confidence = v["drop_guven"].as_array().cloned().unwrap_or_default();
            let confident: Vec<f64> = times
                .iter()
                .zip(&confidence)
                .filter(|(_, c)| c.as_f64().unwrap_or(0.0) >= f64::from(DROP_CONFIDENCE_MIN))
                .filter_map(|(t, _)| t.as_f64())
                .collect();
            if !confident.is_empty() {
                with += 1;
            }
            drops += confident.len();
            for &t in &confident {
                b05 += usize::from(near(t, &inner, 0.5));
                b3 += usize::from(near(t, &inner, 3.0));
                c05 += usize::from(near(t, &chorus, 0.5));
                c3 += usize::from(near(t, &chorus, 3.0));
            }
        }
        let share =
            |k: usize| format!("{:.1}", 100.0 * k as f64 / drops.max(1) as f64).replace('.', ",");
        println!(
            "| {set} | {} | {with} | {} | %{} | %{} | %{} | %{} |",
            rows.len(),
            format!("{:.2}", drops as f64 / rows.len().max(1) as f64).replace('.', ","),
            share(b05),
            share(b3),
            share(c05),
            share(c3)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msa(pairs: &[(f64, &str)]) -> Msa {
        pairs.iter().map(|(t, l)| (*t, (*l).to_owned())).collect()
    }

    /// mir_eval 0.8.2 + msaf 0.1.80 `compute_results` ve SongFormer `cal_acc` ile üretilen beklenen
    /// değerler (`docs/arastirma/yapi-olcum/mireval_vektor.py`; çıktısı burada sabit). Sıra: HR.5 (P, R,
    /// F), HR3, HRt.5, HRt3, PW (P, R, F), NCE (So, Su, Sf), ACC (yoksa NaN).
    struct Case {
        reference: &'static [(f64, &'static str)],
        estimate: &'static [(f64, &'static str)],
        /// mir_eval hata verir (resmî betik şarkıyı atlar).
        fails: bool,
        want: [f64; 19],
    }

    const CASES: &[Case] = &[
        Case {
            reference: &[
                (0.0, "intro"),
                (6.30195, "intro"),
                (17.990265, "verse"),
                (43.704558, "chorus"),
                (67.860409, "verse"),
                (93.574702, "pre-chorus"),
                (105.263017, "chorus"),
                (117.730553, "bridge"),
                (143.444846, "chorus"),
                (168.379918, "outro"),
                (218.920906, "silence"),
                (220.628906, "end"),
            ],
            estimate: &[
                (0.0, "intro"),
                (6.80195, "verse"),
                (21.0, "verse"),
                (43.2, "chorus"),
                (70.860409, "verse"),
                (93.6, "chorus"),
                (117.73, "bridge"),
                (150.0, "chorus"),
                (168.3, "outro"),
                (220.7289, "end"),
            ],
            fails: false,
            want: [
                0.6,
                0.5,
                0.5454545454545454,
                0.8,
                0.6666666666666666,
                0.7272727272727272,
                0.5,
                0.4,
                0.4444444444444445,
                0.75,
                0.6,
                0.6666666666666665,
                0.734440575197673,
                0.793099176771216,
                0.7626436101919738,
                0.8075471546682906,
                0.7741397052156384,
                0.7904906237995991,
                0.8427223982341396,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (1.28, "intro"),
                (13.28, "verse"),
                (33.28, "pre-chorus"),
                (44.536008, "chorus"),
                (64.3298, "verse"),
                (90.0, "chorus"),
                (149.5, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (12.9, "L1"),
                (44.4, "L2"),
                (64.0, "L1"),
                (91.2, "L2"),
                (148.0, "end"),
            ],
            fails: false,
            want: [
                0.6666666666666666,
                0.5,
                0.5714285714285715,
                1.0,
                0.75,
                0.8571428571428571,
                0.75,
                0.5,
                0.6,
                1.0,
                0.6666666666666666,
                0.8,
                0.9694034564175169,
                0.9472705357031906,
                0.9582092053715459,
                0.9116097497532973,
                0.9260353584141389,
                0.9187659331985671,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (10.0, "verse"),
                (30.0, "chorus"),
                (60.0, "end"),
            ],
            estimate: &[(0.0, "L0"), (61.3, "end")],
            fails: false,
            want: [
                0.5,
                0.25,
                0.3333333333333333,
                1.0,
                0.5,
                0.6666666666666666,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.38786867000556485,
                1.0,
                0.5589414595028067,
                0.0,
                0.07938016428569483,
                0.0,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (9.7, "verse"),
                (10.8, "chorus"),
                (25.0, "verse"),
                (40.0, "end"),
            ],
            estimate: &[
                (0.0, "intro"),
                (10.0, "chorus"),
                (10.4, "verse"),
                (24.6, "verse"),
                (40.05, "end"),
            ],
            fails: false,
            want: [
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                0.546157643574132,
                0.9660893610828118,
                0.6978186596583442,
                0.9330845873393525,
                0.5113558962708644,
                0.6606548499151597,
                0.6275,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (9.7, "verse"),
                (10.8, "chorus"),
                (25.0, "verse"),
                (40.0, "end"),
            ],
            estimate: &[
                (0.0, "intro"),
                (10.0, "chorus"),
                (10.4, "chorus"),
                (10.4, "verse"),
                (24.6, "verse"),
                (40.05, "end"),
            ],
            fails: true,
            want: [
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
            ],
        },
        Case {
            reference: &[(0.0, "intro"), (30.0, "chorus"), (60.0, "end")],
            estimate: &[(0.0, "L0"), (30.2, "L1"), (59.9999, "end")],
            fails: false,
            want: [
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                1.0,
                0.9933113350575226,
                0.993355629877369,
                0.9933334819736461,
                0.9711110199149331,
                0.9710789597876508,
                0.9710949895866804,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "chorus"),
                (1.970634, "verse"),
                (7.626822, "intro"),
                (37.726875, "silence"),
                (65.30264, "intro"),
                (102.876383, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (1.5644, "L3"),
                (7.331, "L3"),
                (37.9805, "L2"),
                (52.3747, "L2"),
                (65.082, "L1"),
                (97.0845, "L1"),
                (103.1958, "end"),
            ],
            fails: false,
            want: [
                0.75,
                1.0,
                0.8571428571428571,
                0.75,
                1.0,
                0.8571428571428571,
                0.6666666666666666,
                1.0,
                0.8,
                0.6666666666666666,
                1.0,
                0.8,
                0.8823187270727395,
                0.573374599099588,
                0.6950628093399689,
                0.6475350313156162,
                0.8534658614190606,
                0.7363740367854521,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (14.403241, "outro"),
                (85.223594, "pre-chorus"),
                (106.779306, "verse"),
                (119.000595, "inst"),
                (130.340647, "inst"),
                (212.248945, "intro"),
                (215.253823, "intro"),
                (270.435687, "end"),
            ],
            estimate: &[
                (0.0, "bridge"),
                (13.4805, "bridge"),
                (82.368, "silence"),
                (107.7708, "outro"),
                (118.7041, "verse"),
                (128.4384, "verse"),
                (139.261, "chorus"),
                (212.5608, "bridge"),
                (270.6061, "end"),
            ],
            fails: false,
            want: [
                0.4444444444444444,
                0.4444444444444444,
                0.4444444444444444,
                0.8888888888888888,
                0.8888888888888888,
                0.8888888888888888,
                0.2857142857142857,
                0.2857142857142857,
                0.2857142857142857,
                0.8571428571428571,
                0.8571428571428571,
                0.8571428571428571,
                0.5539626474417966,
                0.7884363923317975,
                0.6507220257089058,
                0.8032437243062961,
                0.664792585176031,
                0.727489461342147,
                0.0010982265674688281,
            ],
        },
        Case {
            reference: &[
                (0.0, "chorus"),
                (29.085265, "bridge"),
                (67.169638, "pre-chorus"),
                (99.990079, "inst"),
                (100.497615, "intro"),
                (105.866838, "inst"),
                (116.588668, "intro"),
                (120.277754, "bridge"),
                (129.668017, "silence"),
                (132.266356, "outro"),
                (137.433442, "outro"),
                (137.503069, "intro"),
                (138.725021, "inst"),
                (146.446835, "verse"),
                (164.276075, "end"),
            ],
            estimate: &[
                (0.0, "inst"),
                (13.4264, "verse"),
                (29.4633, "bridge"),
                (64.9544, "inst"),
                (70.6077, "outro"),
                (101.2443, "pre-chorus"),
                (101.866, "inst"),
                (106.1479, "bridge"),
                (116.0485, "chorus"),
                (124.0436, "silence"),
                (126.8554, "intro"),
                (131.6308, "outro"),
                (134.9124, "pre-chorus"),
                (138.6586, "chorus"),
                (140.7025, "chorus"),
                (144.0133, "verse"),
                (164.3876, "end"),
            ],
            fails: false,
            want: [
                0.29411764705882354,
                0.3333333333333333,
                0.3125,
                0.8235294117647058,
                0.9333333333333333,
                0.8749999999999999,
                0.2,
                0.23076923076923078,
                0.21428571428571427,
                0.8,
                0.9230769230769231,
                0.8571428571428571,
                0.5508731749212711,
                0.5018255789693302,
                0.525206758195267,
                0.5386014370229888,
                0.5666068885518608,
                0.5522493403991081,
                0.3423872020258589,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (26.138107, "pre-chorus"),
                (96.130967, "chorus"),
                (135.422297, "verse"),
                (157.747818, "chorus"),
                (158.579908, "inst"),
                (160.197608, "chorus"),
                (223.88934, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (27.6739, "L2"),
                (98.2539, "L2"),
                (135.2578, "L1"),
                (156.6593, "L1"),
                (158.2295, "L1"),
                (158.3659, "L1"),
                (223.7953, "end"),
            ],
            fails: false,
            want: [
                0.625,
                0.625,
                0.625,
                1.0,
                1.0,
                1.0,
                0.5,
                0.5,
                0.5,
                1.0,
                1.0,
                1.0,
                0.5735760796867465,
                0.5797699051134426,
                0.5766563610189123,
                0.4834871827427828,
                0.5686034610855899,
                0.5226022816773834,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (38.268716, "inst"),
                (59.680113, "verse"),
                (67.682841, "bridge"),
                (85.860551, "inst"),
                (106.443239, "chorus"),
                (111.940859, "intro"),
                (113.856179, "verse"),
                (123.054502, "end"),
            ],
            estimate: &[
                (0.0, "silence"),
                (36.4836, "outro"),
                (61.0396, "bridge"),
                (69.193, "outro"),
                (122.793, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.2222222222222222,
                0.2857142857142857,
                1.0,
                0.5555555555555556,
                0.7142857142857143,
                0.0,
                0.0,
                0.0,
                1.0,
                0.42857142857142855,
                0.6,
                0.4735309645319724,
                0.9163540672325275,
                0.6243998825694782,
                0.8543490581979549,
                0.5231015326549512,
                0.6488963084896431,
                0.30941503180148705,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (1.901381, "chorus"),
                (3.919139, "bridge"),
                (8.336523, "verse"),
                (37.231658, "verse"),
                (47.521585, "intro"),
                (48.940584, "bridge"),
                (81.257742, "outro"),
                (87.735286, "pre-chorus"),
                (89.180761, "outro"),
                (125.542577, "chorus"),
                (126.035041, "chorus"),
                (134.837134, "outro"),
                (141.557714, "intro"),
                (141.760943, "verse"),
                (143.722665, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (0.01, "L2"),
                (2.5395, "L3"),
                (7.2071, "L2"),
                (39.5355, "L1"),
                (45.4813, "L2"),
                (48.897, "L2"),
                (80.5092, "L1"),
                (87.2566, "L2"),
                (90.4655, "L2"),
                (126.6059, "L3"),
                (127.527, "L3"),
                (133.8841, "L1"),
                (143.638, "end"),
            ],
            fails: false,
            want: [
                0.2857142857142857,
                0.25,
                0.26666666666666666,
                1.0,
                0.875,
                0.9333333333333333,
                0.16666666666666666,
                0.14285714285714285,
                0.15384615384615383,
                1.0,
                0.8571428571428571,
                0.923076923076923,
                0.32435345684174377,
                0.687904403211286,
                0.4408445317412471,
                0.5423064064238707,
                0.30112934855135765,
                0.3872360732121066,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (93.288595, "intro"),
                (112.287322, "outro"),
                (129.49347, "intro"),
                (135.193728, "intro"),
                (168.248624, "silence"),
                (171.594824, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (34.3619, "L0"),
                (62.7168, "L0"),
                (93.1929, "L2"),
                (109.7674, "L3"),
                (126.7148, "L2"),
                (134.1172, "L1"),
                (169.4879, "L3"),
                (171.6223, "end"),
            ],
            fails: false,
            want: [
                0.3333333333333333,
                0.42857142857142855,
                0.375,
                0.7777777777777778,
                1.0,
                0.8750000000000001,
                0.14285714285714285,
                0.2,
                0.16666666666666666,
                0.7142857142857143,
                1.0,
                0.8333333333333333,
                0.968522453553111,
                0.8521175289793153,
                0.9065987430801266,
                0.7582091312667448,
                0.8830434825458712,
                0.8158788307627424,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (8.641138, "intro"),
                (109.555008, "outro"),
                (153.220092, "outro"),
                (170.204636, "outro"),
                (175.714888, "inst"),
                (181.705223, "pre-chorus"),
                (209.827493, "silence"),
                (218.417632, "outro"),
                (266.197331, "outro"),
                (290.907541, "end"),
            ],
            estimate: &[
                (0.0, "bridge"),
                (10.6945, "chorus"),
                (107.9484, "bridge"),
                (151.477, "silence"),
                (171.8973, "verse"),
                (175.7132, "chorus"),
                (183.6215, "silence"),
                (209.8599, "verse"),
                (213.9295, "inst"),
                (290.5236, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.36363636363636365,
                0.380952380952381,
                0.9,
                0.8181818181818182,
                0.8571428571428572,
                0.25,
                0.2222222222222222,
                0.23529411764705882,
                0.875,
                0.7777777777777778,
                0.823529411764706,
                0.8005616247259815,
                0.5806393542465608,
                0.6730918843704529,
                0.6345558667213944,
                0.7362767465007782,
                0.6816422727562998,
                0.00011358786193223279,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (21.402423, "chorus"),
                (53.002085, "intro"),
                (61.363118, "chorus"),
                (66.555576, "outro"),
                (85.850588, "bridge"),
                (113.81758, "intro"),
                (145.340044, "inst"),
                (153.085605, "chorus"),
                (168.65449, "chorus"),
                (203.285336, "chorus"),
                (208.13325, "outro"),
                (214.019044, "end"),
            ],
            estimate: &[
                (0.0, "L3"),
                (22.1773, "L1"),
                (22.8373, "L0"),
                (48.8966, "L0"),
                (58.0648, "L2"),
                (65.2458, "L0"),
                (83.5824, "L2"),
                (114.1174, "L0"),
                (116.2423, "L0"),
                (144.8571, "L3"),
                (158.6156, "L0"),
                (213.6579, "end"),
            ],
            fails: false,
            want: [
                0.3333333333333333,
                0.3076923076923077,
                0.32,
                0.5833333333333334,
                0.5384615384615384,
                0.5599999999999999,
                0.2,
                0.18181818181818182,
                0.1904761904761905,
                0.5,
                0.45454545454545453,
                0.47619047619047616,
                0.4392921226086539,
                0.7448195898058066,
                0.5526393753831499,
                0.7125149076853532,
                0.414425172472624,
                0.5240458098986498,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (1.316941, "silence"),
                (23.573486, "chorus"),
                (25.145674, "outro"),
                (37.092386, "silence"),
                (61.357394, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (0.3415, "silence"),
                (24.2493, "outro"),
                (61.7297, "end"),
            ],
            fails: false,
            want: [
                0.5,
                0.3333333333333333,
                0.4,
                1.0,
                0.6666666666666666,
                0.8,
                0.0,
                0.0,
                0.0,
                1.0,
                0.5,
                0.6666666666666666,
                0.6194089131497474,
                0.5305020584746354,
                0.5715185115579777,
                0.19856307588651412,
                0.5691377935519603,
                0.294410897238141,
                0.5574262105383249,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (8.380896, "silence"),
                (73.432747, "inst"),
                (81.530532, "chorus"),
                (103.837256, "chorus"),
                (124.524808, "intro"),
                (223.258814, "end"),
            ],
            estimate: &[
                (0.0, "inst"),
                (10.3132, "outro"),
                (74.2114, "inst"),
                (90.4681, "bridge"),
                (116.3168, "bridge"),
                (159.1005, "silence"),
                (223.5059, "end"),
            ],
            fails: false,
            want: [
                0.2857142857142857,
                0.2857142857142857,
                0.2857142857142857,
                0.5714285714285714,
                0.5714285714285714,
                0.5714285714285714,
                0.0,
                0.0,
                0.0,
                0.4,
                0.4,
                0.4000000000000001,
                0.7844854366930847,
                0.6262486410248876,
                0.6964926223765255,
                0.6173644820205402,
                0.7386509710770568,
                0.6725835949896585,
                0.03278703210172938,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (5.398869, "verse"),
                (7.572373, "bridge"),
                (10.42971, "bridge"),
                (10.46677, "pre-chorus"),
                (23.902641, "bridge"),
                (39.843285, "silence"),
                (42.230704, "outro"),
                (53.630716, "bridge"),
                (55.419881, "bridge"),
                (55.963788, "intro"),
                (59.93872, "verse"),
                (67.101393, "intro"),
                (69.367609, "outro"),
                (70.691171, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (4.5443, "L3"),
                (5.4732, "L0"),
                (11.3892, "L1"),
                (12.5001, "L1"),
                (23.2957, "L3"),
                (40.3555, "L3"),
                (42.2394, "L2"),
                (70.6959, "end"),
            ],
            fails: false,
            want: [
                0.4444444444444444,
                0.26666666666666666,
                0.33333333333333337,
                1.0,
                0.6,
                0.7499999999999999,
                0.2857142857142857,
                0.15384615384615385,
                0.2,
                1.0,
                0.5384615384615384,
                0.7000000000000001,
                0.4591489077426682,
                0.5753004988783608,
                0.5107037502136291,
                0.5655713343586046,
                0.5029385812814018,
                0.532419288491806,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (131.482777, "silence"),
                (242.887543, "verse"),
                (259.271053, "silence"),
                (270.293942, "outro"),
                (298.819719, "end"),
            ],
            estimate: &[
                (0.0, "pre-chorus"),
                (133.938, "outro"),
                (150.0553, "chorus"),
                (243.0516, "verse"),
                (299.1897, "end"),
            ],
            fails: false,
            want: [
                0.6,
                0.5,
                0.5454545454545454,
                0.8,
                0.6666666666666666,
                0.7272727272727272,
                0.3333333333333333,
                0.25,
                0.28571428571428575,
                0.6666666666666666,
                0.5,
                0.5714285714285715,
                0.7054810916980538,
                0.8409199719223965,
                0.7672694409994502,
                0.7269491258976812,
                0.6097920153017005,
                0.6632365217774621,
                0.49428418445887157,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (8.690372, "outro"),
                (66.000973, "verse"),
                (74.328471, "silence"),
                (87.879244, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (10.2521, "outro"),
                (69.5343, "intro"),
                (73.2342, "chorus"),
                (87.6705, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.4,
                0.4000000000000001,
                0.8,
                0.8,
                0.8000000000000002,
                0.0,
                0.0,
                0.0,
                0.6666666666666666,
                0.6666666666666666,
                0.6666666666666666,
                0.7051838843138651,
                0.9877012398479829,
                0.8228685891518666,
                0.927503853943552,
                0.6425774510546803,
                0.7591875152110179,
                0.6537053301547833,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (23.732196, "bridge"),
                (47.446958, "inst"),
                (47.761275, "verse"),
                (56.079281, "silence"),
                (76.97425, "pre-chorus"),
                (78.077308, "pre-chorus"),
                (81.821427, "outro"),
                (82.925874, "inst"),
                (86.350045, "bridge"),
                (95.146148, "inst"),
                (100.61901, "pre-chorus"),
                (100.653395, "inst"),
                (129.474745, "chorus"),
                (157.195296, "verse"),
                (164.29594, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (23.3492, "L1"),
                (47.9053, "L2"),
                (47.9204, "L3"),
                (55.0103, "L1"),
                (77.1247, "L0"),
                (77.8364, "L0"),
                (79.4618, "L0"),
                (83.2446, "L2"),
                (83.8419, "L0"),
                (95.7821, "L3"),
                (100.5678, "L1"),
                (164.1986, "end"),
            ],
            fails: false,
            want: [
                0.6923076923076923,
                0.5625,
                0.6206896551724138,
                1.0,
                0.8125,
                0.896551724137931,
                0.6363636363636364,
                0.5,
                0.56,
                1.0,
                0.7857142857142857,
                0.88,
                0.18690723832266318,
                0.7262795855792433,
                0.2973037018005123,
                0.6773096449219157,
                0.11110731164675713,
                0.1908991255774416,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (2.365825, "verse"),
                (31.414813, "pre-chorus"),
                (58.843853, "inst"),
                (59.467434, "silence"),
                (84.68468, "inst"),
                (97.035976, "bridge"),
                (105.907627, "silence"),
                (112.923458, "outro"),
                (124.785672, "silence"),
                (137.850037, "silence"),
                (138.701509, "outro"),
                (148.142733, "end"),
            ],
            estimate: &[
                (0.0, "chorus"),
                (2.6894, "chorus"),
                (34.0735, "verse"),
                (58.9952, "silence"),
                (59.5569, "chorus"),
                (84.7115, "silence"),
                (96.2349, "verse"),
                (104.8671, "chorus"),
                (117.7993, "silence"),
                (122.5002, "pre-chorus"),
                (135.877, "chorus"),
                (139.5502, "verse"),
                (148.2162, "end"),
            ],
            fails: false,
            want: [
                0.46153846153846156,
                0.46153846153846156,
                0.46153846153846156,
                0.9230769230769231,
                0.9230769230769231,
                0.9230769230769231,
                0.36363636363636365,
                0.36363636363636365,
                0.36363636363636365,
                0.9090909090909091,
                0.9090909090909091,
                0.9090909090909091,
                0.3668833954916004,
                0.5547873419995808,
                0.441681080952217,
                0.422998766476957,
                0.3672280125745979,
                0.3931453614398585,
                0.16781083142639205,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (35.8722, "outro"),
                (151.283546, "outro"),
                (168.409079, "end"),
            ],
            estimate: &[
                (0.0, "verse"),
                (38.5147, "pre-chorus"),
                (86.7495, "chorus"),
                (134.903, "intro"),
                (138.5112, "pre-chorus"),
                (151.0736, "silence"),
                (168.6115, "end"),
            ],
            fails: false,
            want: [
                0.42857142857142855,
                0.75,
                0.5454545454545454,
                0.5714285714285714,
                1.0,
                0.7272727272727273,
                0.2,
                0.5,
                0.28571428571428575,
                0.4,
                1.0,
                0.5714285714285715,
                0.635221657902708,
                0.42101802507087766,
                0.5063997730885006,
                0.38456161961299073,
                0.44338548638668895,
                0.41188389819149807,
                0.21300524318771563,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (1.456083, "intro"),
                (61.729056, "chorus"),
                (97.588225, "pre-chorus"),
                (102.582541, "intro"),
                (151.078159, "intro"),
                (157.83877, "chorus"),
                (174.069032, "chorus"),
                (177.846278, "inst"),
                (195.409683, "intro"),
                (234.850131, "end"),
            ],
            estimate: &[
                (0.0, "L3"),
                (2.9777, "L3"),
                (95.4609, "L1"),
                (232.7861, "L1"),
                (235.0419, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.18181818181818182,
                0.25000000000000006,
                0.8,
                0.36363636363636365,
                0.5000000000000001,
                0.0,
                0.0,
                0.0,
                0.6666666666666666,
                0.2222222222222222,
                0.3333333333333333,
                0.5095522092707481,
                0.5286048836025942,
                0.518903715285544,
                0.10133783485619552,
                0.3874093638940639,
                0.1606524855402849,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (65.070536, "verse"),
                (83.255741, "bridge"),
                (89.772114, "bridge"),
                (94.693407, "outro"),
                (98.875842, "verse"),
                (135.636078, "end"),
            ],
            estimate: &[
                (0.0, "chorus"),
                (18.9782, "silence"),
                (30.4562, "outro"),
                (59.8028, "intro"),
                (65.2816, "inst"),
                (80.9989, "intro"),
                (88.9655, "intro"),
                (93.1431, "chorus"),
                (96.9119, "bridge"),
                (135.6408, "end"),
            ],
            fails: false,
            want: [
                0.3,
                0.42857142857142855,
                0.3529411764705882,
                0.7,
                1.0,
                0.8235294117647058,
                0.125,
                0.2,
                0.15384615384615385,
                0.625,
                1.0,
                0.7692307692307693,
                0.8751176354568764,
                0.213696948680477,
                0.34351113799926347,
                0.14708801549276496,
                0.7821228993904339,
                0.24760988770186143,
                0.0,
            ],
        },
        Case {
            reference: &[
                (0.0, "bridge"),
                (18.900239, "intro"),
                (24.088607, "intro"),
                (30.006895, "inst"),
                (51.778264, "bridge"),
                (73.424355, "outro"),
                (90.398272, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (15.0512, "outro"),
                (28.2557, "verse"),
                (32.3015, "bridge"),
                (54.5081, "outro"),
                (72.4331, "verse"),
                (90.3018, "end"),
            ],
            fails: false,
            want: [
                0.2857142857142857,
                0.2857142857142857,
                0.2857142857142857,
                0.7142857142857143,
                0.7142857142857143,
                0.7142857142857143,
                0.0,
                0.0,
                0.0,
                0.6,
                0.6,
                0.6,
                0.6827422801546874,
                0.8380378793882242,
                0.7524610168526734,
                0.7270978698156866,
                0.609884967522496,
                0.663353407888285,
                0.030231888551748576,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (10.617326, "inst"),
                (27.276447, "chorus"),
                (36.536929, "bridge"),
                (49.799733, "inst"),
                (66.177503, "outro"),
                (84.202375, "chorus"),
                (90.148361, "end"),
            ],
            estimate: &[
                (0.0, "intro"),
                (9.5767, "inst"),
                (28.0472, "inst"),
                (73.4234, "outro"),
                (79.415, "pre-chorus"),
                (90.3278, "end"),
            ],
            fails: false,
            want: [
                0.3333333333333333,
                0.25,
                0.28571428571428575,
                0.6666666666666666,
                0.5,
                0.5714285714285715,
                0.0,
                0.0,
                0.0,
                0.5,
                0.3333333333333333,
                0.4,
                0.38302833092297994,
                0.6282588365886852,
                0.4759101891073912,
                0.5781603219835623,
                0.33313937517593384,
                0.42271048485471036,
                0.4444801881350668,
            ],
        },
        Case {
            reference: &[
                (0.0, "pre-chorus"),
                (2.689358, "pre-chorus"),
                (42.178459, "inst"),
                (50.447421, "outro"),
                (72.195433, "pre-chorus"),
                (105.979016, "verse"),
                (116.304343, "chorus"),
                (129.979238, "pre-chorus"),
                (136.750345, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (0.6284, "L0"),
                (10.9574, "L0"),
                (40.513, "L3"),
                (42.4441, "L0"),
                (52.5013, "L2"),
                (64.5932, "L2"),
                (136.9287, "end"),
            ],
            fails: false,
            want: [
                0.375,
                0.3333333333333333,
                0.35294117647058826,
                0.625,
                0.5555555555555556,
                0.5882352941176471,
                0.16666666666666666,
                0.14285714285714285,
                0.15384615384615383,
                0.5,
                0.42857142857142855,
                0.4615384615384615,
                0.5050927829058551,
                0.5188022195021048,
                0.511855719990406,
                0.4731674998496037,
                0.418537073971158,
                0.4441788159429323,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (7.868798, "intro"),
                (63.67135, "chorus"),
                (64.220333, "verse"),
                (85.911806, "intro"),
                (118.57632, "intro"),
                (131.221967, "chorus"),
                (151.235503, "bridge"),
                (161.026561, "end"),
            ],
            estimate: &[
                (0.0, "L3"),
                (8.8979, "L0"),
                (63.9143, "L3"),
                (66.7931, "L0"),
                (82.3543, "L1"),
                (127.251, "L3"),
                (161.1858, "end"),
            ],
            fails: false,
            want: [
                0.42857142857142855,
                0.3333333333333333,
                0.375,
                0.7142857142857143,
                0.5555555555555556,
                0.6250000000000001,
                0.2,
                0.14285714285714285,
                0.16666666666666666,
                0.6,
                0.42857142857142855,
                0.5,
                0.612488906746023,
                0.49293319806766717,
                0.5462458444942563,
                0.41115750692670494,
                0.555753969059897,
                0.472643922547579,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (9.234772, "verse"),
                (61.627928, "intro"),
                (83.926475, "chorus"),
                (98.384934, "silence"),
                (189.137644, "outro"),
                (197.670435, "outro"),
                (224.801551, "chorus"),
                (229.117789, "end"),
            ],
            estimate: &[
                (0.0, "inst"),
                (12.5867, "inst"),
                (40.4836, "silence"),
                (61.0562, "intro"),
                (83.834, "bridge"),
                (87.0244, "verse"),
                (100.6668, "intro"),
                (188.9325, "verse"),
                (194.1021, "chorus"),
                (219.9629, "silence"),
                (228.9668, "end"),
            ],
            fails: false,
            want: [
                0.36363636363636365,
                0.4444444444444444,
                0.39999999999999997,
                0.5454545454545454,
                0.6666666666666666,
                0.6,
                0.2222222222222222,
                0.2857142857142857,
                0.25,
                0.4444444444444444,
                0.5714285714285714,
                0.5,
                0.6697638478158381,
                0.7150787989717777,
                0.6916799233499009,
                0.7151751487142539,
                0.6657791945313654,
                0.6895937389801694,
                0.09698340808937532,
            ],
        },
        Case {
            reference: &[
                (0.0, "bridge"),
                (48.924543, "silence"),
                (61.637205, "outro"),
                (105.325495, "inst"),
                (119.834669, "outro"),
                (162.069361, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (46.735, "intro"),
                (49.3464, "chorus"),
                (50.2552, "silence"),
                (63.1235, "pre-chorus"),
                (107.4955, "silence"),
                (120.0782, "pre-chorus"),
                (161.9584, "end"),
            ],
            fails: false,
            want: [
                0.5,
                0.6666666666666666,
                0.5714285714285715,
                0.75,
                1.0,
                0.8571428571428571,
                0.3333333333333333,
                0.5,
                0.4,
                0.6666666666666666,
                1.0,
                0.8,
                0.9299747619929256,
                0.9432396585089119,
                0.9365602435295295,
                0.8913783436437108,
                0.8498840523739135,
                0.8701367934285719,
                0.07027747934649724,
            ],
        },
        Case {
            reference: &[
                (0.0, "inst"),
                (25.209086, "outro"),
                (43.455252, "bridge"),
                (61.128174, "chorus"),
                (110.960713, "bridge"),
                (141.035741, "outro"),
                (158.60703, "end"),
            ],
            estimate: &[
                (0.0, "L3"),
                (25.6329, "L1"),
                (40.4349, "L3"),
                (45.5504, "L0"),
                (60.941, "L3"),
                (79.9572, "L1"),
                (111.9614, "L3"),
                (137.9326, "L0"),
                (138.484, "L0"),
                (158.912, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.5714285714285714,
                0.47058823529411764,
                0.7,
                1.0,
                0.8235294117647058,
                0.25,
                0.4,
                0.3076923076923077,
                0.625,
                1.0,
                0.7692307692307693,
                0.39275739418968275,
                0.5431988714808812,
                0.4558874834536343,
                0.4101571924819474,
                0.3132061137839639,
                0.3551845640635473,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (27.801161, "silence"),
                (30.393808, "bridge"),
                (49.277371, "verse"),
                (78.234658, "intro"),
                (86.251353, "outro"),
                (87.889296, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (26.0013, "L0"),
                (27.6624, "L0"),
                (49.6822, "L3"),
                (80.2115, "L3"),
                (87.8482, "L3"),
                (88.1697, "end"),
            ],
            fails: false,
            want: [
                0.5714285714285714,
                0.5714285714285714,
                0.5714285714285714,
                1.0,
                1.0,
                1.0,
                0.4,
                0.4,
                0.4000000000000001,
                1.0,
                1.0,
                1.0,
                0.7174561730697501,
                0.9055855821924258,
                0.8006176847643308,
                0.847507132043793,
                0.7055096206327879,
                0.7700167228476994,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "bridge"),
                (13.731432, "outro"),
                (34.011869, "chorus"),
                (41.424378, "outro"),
                (44.914228, "outro"),
                (45.936832, "silence"),
                (46.778201, "chorus"),
                (50.609371, "intro"),
                (52.329484, "chorus"),
                (58.446023, "silence"),
                (67.692146, "chorus"),
                (70.451722, "bridge"),
                (70.830821, "pre-chorus"),
                (78.133166, "end"),
            ],
            estimate: &[
                (0.0, "L2"),
                (11.8106, "L2"),
                (31.07, "L0"),
                (41.4143, "L3"),
                (78.5228, "end"),
            ],
            fails: false,
            want: [
                0.6,
                0.21428571428571427,
                0.3157894736842105,
                1.0,
                0.35714285714285715,
                0.5263157894736842,
                0.3333333333333333,
                0.08333333333333333,
                0.13333333333333333,
                1.0,
                0.25,
                0.4,
                0.36751802984479376,
                0.6449651512058557,
                0.46822767256983766,
                0.5881129154191996,
                0.41263866888670164,
                0.48499174896030167,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "pre-chorus"),
                (11.291751, "silence"),
                (56.042192, "outro"),
                (58.311799, "inst"),
                (76.915803, "outro"),
                (91.28998, "verse"),
                (153.228385, "pre-chorus"),
                (166.28281, "bridge"),
                (197.691581, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (10.3995, "L3"),
                (27.3228, "L1"),
                (57.0848, "L0"),
                (58.0403, "L2"),
                (75.9453, "L3"),
                (94.5967, "L1"),
                (130.7065, "L1"),
                (151.047, "L0"),
                (168.6148, "L3"),
                (197.9559, "end"),
            ],
            fails: false,
            want: [
                0.2727272727272727,
                0.3333333333333333,
                0.3,
                0.7272727272727273,
                0.8888888888888888,
                0.7999999999999999,
                0.1111111111111111,
                0.14285714285714285,
                0.125,
                0.6666666666666666,
                0.8571428571428571,
                0.75,
                0.4937584136144652,
                0.5696445690447238,
                0.5289938119832451,
                0.5680828947192431,
                0.5073391035917445,
                0.5359954827506145,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (18.312073, "outro"),
                (47.85913, "intro"),
                (78.843234, "intro"),
                (96.992326, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (18.33, "L0"),
                (47.8374, "L2"),
                (94.7207, "L1"),
                (96.7947, "end"),
            ],
            fails: false,
            want: [
                0.8,
                0.8,
                0.8000000000000002,
                0.8,
                0.8,
                0.8000000000000002,
                0.6666666666666666,
                0.6666666666666666,
                0.6666666666666666,
                0.6666666666666666,
                0.6666666666666666,
                0.6666666666666666,
                0.7581288405067352,
                0.9451740497538971,
                0.8413814248942322,
                0.9324722706688335,
                0.7003080306621117,
                0.7998844902609582,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (42.194942, "verse"),
                (48.079174, "bridge"),
                (59.104171, "chorus"),
                (63.186018, "inst"),
                (89.436383, "silence"),
                (110.184517, "chorus"),
                (127.605415, "chorus"),
                (127.872945, "bridge"),
                (147.975313, "silence"),
                (157.383246, "pre-chorus"),
                (158.783709, "pre-chorus"),
                (176.44938, "silence"),
                (178.487789, "chorus"),
                (200.962005, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (41.4332, "L0"),
                (46.5915, "L3"),
                (59.1277, "L1"),
                (64.147, "L1"),
                (79.8111, "L2"),
                (91.8928, "L2"),
                (107.7157, "L1"),
                (128.3055, "L1"),
                (130.5775, "L0"),
                (148.6199, "L2"),
                (200.6116, "end"),
            ],
            fails: false,
            want: [
                0.3333333333333333,
                0.26666666666666666,
                0.2962962962962963,
                0.9166666666666666,
                0.7333333333333333,
                0.8148148148148148,
                0.2,
                0.15384615384615385,
                0.17391304347826086,
                0.9,
                0.6923076923076923,
                0.7826086956521738,
                0.32973352858330834,
                0.5155985595604251,
                0.4022327668872849,
                0.5301041402024791,
                0.289559167533747,
                0.3745355247562671,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (6.31962, "inst"),
                (40.685997, "inst"),
                (66.924778, "inst"),
                (71.028056, "verse"),
                (74.856515, "bridge"),
                (106.250369, "verse"),
                (135.851168, "pre-chorus"),
                (196.764623, "outro"),
                (222.735908, "outro"),
                (223.567903, "inst"),
                (248.840964, "end"),
            ],
            estimate: &[
                (0.0, "L3"),
                (7.1273, "L2"),
                (36.326, "L3"),
                (65.094, "L0"),
                (71.4796, "L3"),
                (249.0744, "end"),
            ],
            fails: false,
            want: [
                0.5,
                0.25,
                0.3333333333333333,
                0.8333333333333334,
                0.4166666666666667,
                0.5555555555555556,
                0.25,
                0.1,
                0.14285714285714288,
                0.75,
                0.3,
                0.4285714285714285,
                0.3372042719204472,
                0.7848679166026021,
                0.47173580644586516,
                0.7114699113222633,
                0.22511983134247338,
                0.3420195185704606,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (1.224658, "silence"),
                (25.623465, "chorus"),
                (114.597036, "verse"),
                (126.578876, "verse"),
                (132.188799, "verse"),
                (132.974933, "inst"),
                (163.400315, "outro"),
                (169.62134, "chorus"),
                (188.032175, "inst"),
                (195.842798, "outro"),
                (230.817819, "pre-chorus"),
                (282.9737, "intro"),
                (285.68867, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (0.4707, "L0"),
                (25.8235, "L1"),
                (80.4039, "L3"),
                (99.814, "L0"),
                (112.1766, "L3"),
                (127.0109, "L1"),
                (130.8415, "L1"),
                (131.2524, "L1"),
                (165.151, "L1"),
                (168.0039, "L1"),
                (169.69, "L1"),
                (189.5806, "L0"),
                (285.7245, "end"),
            ],
            fails: false,
            want: [
                0.35714285714285715,
                0.35714285714285715,
                0.35714285714285715,
                0.7857142857142857,
                0.7857142857142857,
                0.7857142857142857,
                0.25,
                0.25,
                0.25,
                0.75,
                0.75,
                0.75,
                0.359371851541607,
                0.5819902437870196,
                0.4443580478261737,
                0.4301824164004815,
                0.34581644465800165,
                0.3834133302491817,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "intro"),
                (17.030543, "bridge"),
                (48.989797, "pre-chorus"),
                (57.787209, "pre-chorus"),
                (59.745596, "pre-chorus"),
                (70.908965, "verse"),
                (123.384632, "bridge"),
                (148.890758, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (20.2527, "pre-chorus"),
                (51.3627, "outro"),
                (102.025, "inst"),
                (102.4386, "intro"),
                (121.9794, "chorus"),
                (148.8716, "end"),
            ],
            fails: false,
            want: [
                0.2857142857142857,
                0.25,
                0.26666666666666666,
                0.5714285714285714,
                0.5,
                0.5333333333333333,
                0.0,
                0.0,
                0.0,
                0.4,
                0.3333333333333333,
                0.3636363636363636,
                0.6648693312727898,
                0.518375845684672,
                0.5825541630426186,
                0.5357095862676499,
                0.6006443179667329,
                0.5663216677004618,
                0.01593986780590037,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (63.026084, "intro"),
                (70.665905, "bridge"),
                (144.055539, "silence"),
                (169.362822, "silence"),
                (256.370716, "end"),
            ],
            estimate: &[
                (0.0, "bridge"),
                (47.7927, "verse"),
                (64.8934, "bridge"),
                (69.2023, "intro"),
                (111.7628, "bridge"),
                (143.2649, "intro"),
                (170.4399, "pre-chorus"),
                (216.2535, "pre-chorus"),
                (256.1187, "end"),
            ],
            fails: false,
            want: [
                0.2222222222222222,
                0.3333333333333333,
                0.26666666666666666,
                0.6666666666666666,
                1.0,
                0.8,
                0.0,
                0.0,
                0.0,
                0.5714285714285714,
                1.0,
                0.7272727272727273,
                0.5939114522895653,
                0.6051430322862883,
                0.5994746390114096,
                0.5653155264598055,
                0.5075672966898972,
                0.5348872539494325,
                0.12871360578481097,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (6.069378, "chorus"),
                (14.699157, "intro"),
                (42.939405, "inst"),
                (46.413607, "inst"),
                (53.345125, "intro"),
                (63.717233, "pre-chorus"),
                (86.533424, "inst"),
                (92.183067, "pre-chorus"),
                (145.713885, "outro"),
                (197.42279, "bridge"),
                (213.616824, "outro"),
                (215.237363, "silence"),
                (230.855645, "end"),
            ],
            estimate: &[
                (0.0, "inst"),
                (8.0001, "outro"),
                (14.6605, "chorus"),
                (15.2985, "inst"),
                (44.0149, "bridge"),
                (45.6359, "outro"),
                (57.0237, "bridge"),
                (62.0869, "verse"),
                (86.9284, "outro"),
                (94.0414, "verse"),
                (106.6596, "chorus"),
                (147.9608, "bridge"),
                (196.8292, "chorus"),
                (212.9749, "outro"),
                (216.2052, "bridge"),
                (230.6538, "end"),
            ],
            fails: false,
            want: [
                0.25,
                0.2857142857142857,
                0.26666666666666666,
                0.8125,
                0.9285714285714286,
                0.8666666666666666,
                0.14285714285714285,
                0.16666666666666666,
                0.15384615384615383,
                0.7857142857142857,
                0.9166666666666666,
                0.8461538461538461,
                0.5658297009836154,
                0.5956034115214665,
                0.5803349269405955,
                0.6370314496657108,
                0.5829174375533921,
                0.6087742595946427,
                0.1654816304941601,
            ],
        },
        Case {
            reference: &[
                (0.0, "chorus"),
                (64.705579, "silence"),
                (125.613419, "inst"),
                (160.688572, "inst"),
                (167.082184, "silence"),
                (185.40588, "end"),
            ],
            estimate: &[
                (0.0, "pre-chorus"),
                (26.85, "bridge"),
                (51.18, "inst"),
                (62.8618, "outro"),
                (126.894, "verse"),
                (132.2003, "outro"),
                (160.7203, "verse"),
                (165.9257, "silence"),
                (185.3519, "end"),
            ],
            fails: false,
            want: [
                0.3333333333333333,
                0.5,
                0.4,
                0.6666666666666666,
                1.0,
                0.8,
                0.14285714285714285,
                0.25,
                0.18181818181818182,
                0.5714285714285714,
                1.0,
                0.7272727272727273,
                0.5861328602333518,
                0.5322073460397301,
                0.5578699794958389,
                0.5129661773179682,
                0.542756436305097,
                0.5274409977648813,
                0.09856920885666191,
            ],
        },
        Case {
            reference: &[
                (0.0, "verse"),
                (11.867765, "chorus"),
                (22.438596, "outro"),
                (23.56377, "silence"),
                (27.050059, "bridge"),
                (30.089837, "chorus"),
                (33.767805, "intro"),
                (41.993376, "silence"),
                (42.879121, "inst"),
                (48.507387, "intro"),
                (60.268682, "pre-chorus"),
                (62.04165, "end"),
            ],
            estimate: &[
                (0.0, "L0"),
                (12.5669, "L2"),
                (22.2269, "L0"),
                (24.1121, "L2"),
                (28.7359, "L1"),
                (29.1674, "L0"),
                (34.5207, "L3"),
                (41.8467, "L2"),
                (44.0257, "L2"),
                (62.0303, "end"),
            ],
            fails: false,
            want: [
                0.4,
                0.3333333333333333,
                0.3636363636363636,
                1.0,
                0.8333333333333334,
                0.9090909090909091,
                0.25,
                0.2,
                0.22222222222222224,
                1.0,
                0.8,
                0.888888888888889,
                0.3068202776309156,
                0.5932106689487947,
                0.4044506754621263,
                0.5954317000904796,
                0.35971745188533755,
                0.44848948142860245,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "outro"),
                (2.623335, "intro"),
                (9.051371, "pre-chorus"),
                (21.181507, "silence"),
                (25.419922, "pre-chorus"),
                (29.79665, "silence"),
                (32.040259, "outro"),
                (36.098608, "verse"),
                (62.311203, "intro"),
                (75.86951, "silence"),
                (76.058015, "inst"),
                (81.03761, "bridge"),
                (105.500133, "end"),
            ],
            estimate: &[
                (0.0, "L1"),
                (0.01, "L0"),
                (12.8309, "L3"),
                (19.8105, "L1"),
                (19.9181, "L2"),
                (28.8113, "L3"),
                (31.4602, "L0"),
                (35.4481, "L1"),
                (54.7911, "L2"),
                (59.8001, "L0"),
                (64.5638, "L3"),
                (68.3446, "L0"),
                (105.754, "end"),
            ],
            fails: false,
            want: [
                0.15384615384615385,
                0.15384615384615385,
                0.15384615384615385,
                0.6153846153846154,
                0.6153846153846154,
                0.6153846153846154,
                0.0,
                0.0,
                0.0,
                0.5454545454545454,
                0.5454545454545454,
                0.5454545454545454,
                0.3569087054522136,
                0.5107799358956798,
                0.4202009730317517,
                0.49970258607292584,
                0.419310768446327,
                0.4559904909552994,
                f64::NAN,
            ],
        },
        Case {
            reference: &[
                (0.0, "silence"),
                (20.124761, "outro"),
                (30.014174, "bridge"),
                (43.163943, "chorus"),
                (63.416145, "inst"),
                (76.442905, "bridge"),
                (86.996233, "outro"),
                (91.940126, "inst"),
                (123.283063, "pre-chorus"),
                (154.425852, "pre-chorus"),
                (164.011529, "outro"),
                (185.735889, "end"),
            ],
            estimate: &[
                (0.0, "outro"),
                (19.6567, "verse"),
                (25.63, "outro"),
                (31.632, "chorus"),
                (39.814, "chorus"),
                (62.5974, "chorus"),
                (78.182, "pre-chorus"),
                (85.8349, "bridge"),
                (93.8576, "intro"),
                (107.4117, "inst"),
                (117.2837, "verse"),
                (120.8081, "pre-chorus"),
                (185.4971, "end"),
            ],
            fails: false,
            want: [
                0.23076923076923078,
                0.25,
                0.24000000000000002,
                0.6923076923076923,
                0.75,
                0.7199999999999999,
                0.09090909090909091,
                0.1,
                0.09523809523809525,
                0.6363636363636364,
                0.7,
                0.6666666666666666,
                0.39986730000142034,
                0.6238496968929549,
                0.4873555770980888,
                0.6690883931132585,
                0.49045181705302743,
                0.5660098982241042,
                0.41185571734313764,
            ],
        },
    ];

    #[test]
    fn olculer_mir_eval_ve_msaf_ile_ayni() {
        assert!(!CASES.is_empty());
        for (n, case) in CASES.iter().enumerate() {
            let result = score_song(&msa(case.reference), &msa(case.estimate));
            assert_eq!(result.is_err(), case.fails, "durum {n}: {result:?}");
            let Ok(s) = result else { continue };
            let got: Vec<f64> = [s.hr05, s.hr3, s.hr05_trim, s.hr3_trim, s.pairwise, s.nce]
                .iter()
                .flatten()
                .copied()
                .chain(std::iter::once(s.acc.unwrap_or(f64::NAN)))
                .collect();
            for (k, (g, w)) in got.iter().zip(case.want).enumerate() {
                assert!(
                    (g.is_nan() && w.is_nan()) || (g - w).abs() < 1e-9,
                    "durum {n}, ölçü {k}: {g} ≠ {w}"
                );
            }
        }
    }

    #[test]
    fn esleştirme_en_buyuk() {
        // Açgözlü eşleştirme 1 bulur (0,4 → 0,0), en büyüğü 2'dir (0,4 → 0,8; 0,0 → −0,3).
        assert_eq!(match_count(&[-0.3, 0.8], &[0.0, 0.4], 0.5), 2);
        assert_eq!(match_count(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0], 0.5), 3);
        assert_eq!(match_count(&[1.0], &[1.6], 0.5), 0);
        assert_eq!(match_count(&[1.0], &[1.5], 0.5), 1);
    }

    #[test]
    fn acc_python_yuvarlamasi() {
        // round(6.30195, 3) = 6.302; 6.302 * 1000 = 6301.999… → int 6301 (Python'daki gibi).
        assert_eq!(millis(6.30195), (6.302f64 * 1000.0) as i64);
        assert_eq!(millis(0.0), 0);
        assert_eq!(millis(1.5), 1500);
    }

    #[test]
    fn nakarat_girisleri() {
        let r = msa(&[
            (0.0, "intro"),
            (5.0, "verse"),
            (20.0, "chorus"),
            (30.0, "chorus"),
            (40.0, "verse"),
            (50.0, "chorus"),
            (60.0, "end"),
        ]);
        let (inner, chorus) = reference_marks(&r);
        assert_eq!(inner, vec![5.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(chorus, vec![20.0, 50.0]);
    }
}
