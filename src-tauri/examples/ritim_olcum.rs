//! Ritim analizinin standart veri setlerinde ölçümü (araştırma aracı; ses ve sonuçlar depoya girmez).
//!
//! Kullanım: `cargo run --release --example ritim_olcum -- <ses klasörü> <işaret klasörü> <sonuç klasörü>`.
//! Ses klasöründeki her şarkı için (alt klasörler dahil) işaret klasöründe aynı adlı `.beats` dosyası
//! aranır: satır başına "zaman vuruş_no" (Ballroom, GTZAN, Hainsworth, SMC işaretlerinin ortak biçimi;
//! `1` ölçü başıdır, numara yoksa yalnızca vuruş). Ölçütler alanın standardı:
//! - **Vuruş F-ölçüsü**: ±70 ms pencere, en büyük eşleştirme (mir_eval `beat.f_measure`); ayrıca ilk 5
//!   saniyesi atılmış hâli (mir_eval `trim_beats`, MIREX kuralı).
//! - **Ölçü başı F-ölçüsü**: ±70 ms (madmom / Beat This değerlendirmesi).
//! - **Tempo**: ACC1 (±%4), ACC2 (±%4, ×2, ×½, ×3, ×⅓ oktav hataları dahil); gerçek tempo işaretli
//!   vuruş aralıklarının ortancasından.
//!
//! - **Vuruş zaman hatası (M1)**: eşleşen vuruşlarda `tahmin − gerçek` (ms): şarkı başına ortanca |hata|,
//!   %95 |hata| ve işaretli ortanca/ortalama (modelin sistematik kayması: hep geç ya da hep erken mi).
//! - **Izgara güveni (M1b)**: uydurma artığı (ortanca, %95; `analysis::grid_fit`), yuvarlanmamış tempo ve
//!   "DJ'e hazır" bayrağı; raporda bayrağın ve −%95 artık puanının AUC'si (olumlu: vuruş F ≥ 0,9).
//!   Ayrıca uydurulmuş ızgaranın kendisi (`izgara_*`: bölümlerden üretilen vuruşların F'si ve ms
//!   hatası) ve bayrağın bileşenleri (%99 artık, kapsam, bölüm sayısı, değişken tempo, aksak): eşik
//!   karşılaştırması `docs/arastirma/ritim-olcum/izgara_guven.py` ile jsonl'dan yapılır.
//!
//! Sonuçlar `sonuclar.jsonl`'a satır satır yazılır; `rapor.md` tür (üst klasör) başına ortalamaları verir.
//!
//! `LYRASKA_RITIM_MODELI` bir model dosyasını gösterirse analiz ritim modeliyle (Beat This,
//! `analysis::rhythm_net`) yapılır (programdaki gibi); ayrıca modelin kendi ölçü başları
//! (`olcu_basi_f_model`, düzenli ölçüye oturtulmadan) ölçülür.
use lyraska_lib::analysis::evaluate::{
    f_measure, interval_bpm, matched_errors, roc_auc, BEAT_TOLERANCE,
};
use lyraska_lib::analysis::grid_fit::{GridFit, GridSegment};
use lyraska_lib::analysis::rhythm_net::{RhythmNet, MODEL_SHA256};
use lyraska_lib::analysis::spectrogram::{analyze_source_with, NetRun, Spectrogram};
use lyraska_lib::audio::decode::Decoder;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

const AUDIO: [&str; 6] = ["wav", "flac", "mp3", "ogg", "m4a", "au"];
/// mir_eval `trim_beats`: değerlendirmede atılan başlangıç (saniye).
const TRIM_SECONDS: f64 = 5.0;
/// Tempo doğruluğu penceresi (ACC1 / ACC2).
const TEMPO_TOLERANCE: f64 = 0.04;
/// Izgara güveninin "iyi" saydığı vuruş F-ölçüsü (M1b).
const GOOD_BEAT_F: f64 = 0.9;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("kullanım: ritim_olcum <ses klasörü> <işaret klasörü> <sonuç klasörü>");
        std::process::exit(2);
    }
    let (audio_dir, marks_dir, out_dir) = (
        PathBuf::from(&args[1]),
        PathBuf::from(&args[2]),
        PathBuf::from(&args[3]),
    );
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("sonuç klasörü açılamadı: {e}");
        std::process::exit(1);
    }
    let net = std::env::var_os("LYRASKA_RITIM_MODELI").map(|path| {
        RhythmNet::open(Path::new(&path), MODEL_SHA256).unwrap_or_else(|e| {
            eprintln!("ritim modeli açılamadı: {e}");
            std::process::exit(1);
        })
    });
    let marks = index_marks(&marks_dir);
    let mut songs: Vec<PathBuf> = walkdir::WalkDir::new(&audio_dir)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| AUDIO.contains(&e.to_lowercase().as_str()))
        })
        .collect();
    songs.sort();
    let results_path = out_dir.join("sonuclar.jsonl");
    let mut file = match std::fs::File::create(&results_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("sonuç dosyası açılamadı: {e}");
            std::process::exit(1);
        }
    };
    let mut all = Vec::new();
    for (i, song) in songs.iter().enumerate() {
        let stem = song.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let Some(mark_path) = marks.get(stem) else {
            continue;
        };
        let genre = song
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("-")
            .to_owned();
        let line = measure(song, mark_path, &genre, net.as_ref());
        if let Err(e) = writeln!(file, "{line}") {
            eprintln!("yazılamadı: {e}");
        }
        eprintln!("{}/{} {stem}", i + 1, songs.len());
        all.push(line);
    }
    let report = report(&all);
    println!("{report}");
    if let Err(e) = std::fs::write(out_dir.join("rapor.md"), report) {
        eprintln!("rapor yazılamadı: {e}");
    }
}

/// İşaret klasöründeki `.beats` dosyaları, dosya adının kökünden (uzantısız) yola.
fn index_marks(dir: &Path) -> BTreeMap<String, PathBuf> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("beats"))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_owned();
            Some((stem, p))
        })
        .collect()
}

/// `.beats` dosyası: vuruşlar ve ölçü başları (numarası 1 olanlar).
fn read_marks(path: &Path) -> Option<(Vec<f64>, Vec<f64>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut beats = Vec::new();
    let mut downbeats = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(time) = parts.next().and_then(|t| t.parse::<f64>().ok()) else {
            continue;
        };
        beats.push(time);
        if parts.next().and_then(|n| n.parse::<f64>().ok()) == Some(1.0) {
            downbeats.push(time);
        }
    }
    beats.sort_by(f64::total_cmp);
    downbeats.sort_by(f64::total_cmp);
    Some((beats, downbeats))
}

fn trimmed(times: &[f64]) -> Vec<f64> {
    times
        .iter()
        .copied()
        .filter(|&t| t >= TRIM_SECONDS)
        .collect()
}

/// Tempo doğruluğu: (ACC1, ACC2).
fn tempo_accuracy(estimated: f64, truth: f64) -> (bool, bool) {
    let near = |factor: f64| (estimated - truth * factor).abs() <= TEMPO_TOLERANCE * truth * factor;
    let acc1 = near(1.0);
    let acc2 = [1.0, 2.0, 0.5, 3.0, 1.0 / 3.0].into_iter().any(near);
    (acc1, acc2)
}

/// Bulunan vuruşlar, ölçü başları, tempo, ölçü, ölçü güveni, modelin kendi ölçü başları ve ızgara uydurması.
struct Found {
    beats: Vec<f64>,
    downbeats: Vec<f64>,
    bpm: Option<f64>,
    meter: Option<usize>,
    meter_confidence: Option<f32>,
    net_downbeats: Option<Vec<f64>>,
    grid_fit: Option<GridFit>,
    variable_tempo: bool,
    irregular: bool,
    /// Ölçü uzunluğunun şarkı içinde kaç kez değiştiği (parça parça ölçü).
    meter_changes: usize,
}

/// Lyraska'nın analizi (programdaki gibi; model verilmişse onunla): şarkı haritasıyla.
fn run_analysis(song: &Path, net: Option<&RhythmNet>) -> Result<Found, String> {
    let mut decoder = Decoder::open(song).map_err(|e| format!("açılamadı: {e}"))?;
    let spectrogram = Spectrogram::new();
    // İki iş parçacığı: programda çalan şarkının analizi gibi (4 çekirdekte).
    let run = net.map(|net| NetRun { net, threads: 2 });
    analyze_source_with(&mut decoder, &spectrogram, &mut || {}, run);
    let grid = spectrogram.beat_grid();
    let map = spectrogram.song_map();
    Ok(Found {
        beats: grid.as_ref().map(|g| g.beats.clone()).unwrap_or_default(),
        downbeats: map
            .as_ref()
            .map(|m| m.downbeats.clone())
            .unwrap_or_default(),
        bpm: grid.as_ref().map(|g| g.bpm),
        meter: map.as_ref().map(|m| m.meter),
        meter_confidence: map.as_ref().map(|m| m.meter_confidence),
        net_downbeats: spectrogram.net_rhythm().map(|n| n.downbeats),
        grid_fit: map.as_ref().map(|m| m.grid_fit.clone()),
        variable_tempo: grid.as_ref().is_some_and(|g| g.variable_tempo),
        irregular: map.as_ref().is_some_and(|m| !m.grouping.is_empty()),
        meter_changes: map.as_ref().map_or(0, |m| {
            let lengths: Vec<usize> = m.bar_starts.windows(2).map(|w| w[1] - w[0]).collect();
            lengths.windows(2).filter(|w| w[0] != w[1]).count()
        }),
    })
}

/// Ortanca (sıralamayı değiştirmeden kopya üzerinde).
fn median_of(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    })
}

/// Eşleşen vuruşların zaman hatası (ms): (ortanca |hata|, %95 |hata|, işaretli ortanca, işaretli ortalama).
/// İsabet yoksa `None`.
fn timing_error_ms(detected: &[f64], truth: &[f64]) -> Option<(f64, f64, f64, f64)> {
    let signed: Vec<f64> = matched_errors(detected, truth, BEAT_TOLERANCE)
        .into_iter()
        .map(|e| e * 1000.0)
        .collect();
    if signed.is_empty() {
        return None;
    }
    let mut abs: Vec<f64> = signed.iter().map(|e| e.abs()).collect();
    abs.sort_by(f64::total_cmp);
    let p95 = abs[((abs.len() - 1) as f64 * 0.95).round() as usize];
    Some((
        median_of(&abs)?,
        p95,
        median_of(&signed)?,
        signed.iter().sum::<f64>() / signed.len() as f64,
    ))
}

/// Uydurulmuş ızgaranın vuruşları: her bölümde demirden sona `anchor + k · 60 / bpm`.
fn grid_beats(segments: &[GridSegment]) -> Vec<f64> {
    let mut out = Vec::new();
    for seg in segments {
        let period = 60.0 / seg.bpm;
        let count = ((seg.end - seg.anchor) / period).round().max(0.0) as usize;
        out.extend((0..=count).map(|k| seg.anchor + k as f64 * period));
    }
    out.sort_by(f64::total_cmp);
    out
}

/// Bayrağın bileşenleri ölçüm için yeniden: her bulunan vuruş kendi bölümünün en yakın ızgara
/// numarasına atanır, aynı numaraya düşenlerden en yakını kalır (`grid_fit::fit_segment` gibi).
/// Döner: (|artık| ms sıralı, kapsam). `grid_fit` artığı göstermediği için yaklaşık bir kopyadır;
/// ortanca ve %95 jsonl'da kodunkiyle karşılaştırılır.
fn grid_residuals_ms(beats: &[f64], segments: &[GridSegment]) -> Vec<f64> {
    let mut out = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let period = 60.0 / seg.bpm;
        let lo = seg.anchor - 0.5 * period;
        // Bölümler ardışık: sonraki bölümün başından öncesi bu bölümün.
        let hi = segments
            .get(i + 1)
            .map_or(seg.end + 0.5 * period, |next| next.anchor - 0.5 * period);
        let mut best: Vec<(i64, f64)> = Vec::new();
        for &t in beats.iter().filter(|&&t| t >= lo && t < hi) {
            let n = ((t - seg.anchor) / period).round() as i64;
            let r = t - (seg.anchor + n as f64 * period);
            match best.last_mut() {
                Some(prev) if prev.0 == n => {
                    if r.abs() < prev.1.abs() {
                        prev.1 = r;
                    }
                }
                _ => best.push((n, r)),
            }
        }
        out.extend(best.into_iter().map(|(_, r)| r.abs() * 1000.0));
    }
    out.sort_by(f64::total_cmp);
    out
}

fn measure(song: &Path, mark_path: &Path, genre: &str, net: Option<&RhythmNet>) -> Value {
    let name = song.file_name().and_then(|n| n.to_str()).unwrap_or("-");
    let Some((beats, downbeats)) = read_marks(mark_path) else {
        return json!({ "sarki": name, "tur": genre, "hata": "işaret okunamadı" });
    };
    let started = Instant::now();
    let found = run_analysis(song, net);
    let Found {
        beats: detected,
        downbeats: detected_down,
        bpm,
        meter,
        meter_confidence,
        net_downbeats: net_down,
        grid_fit,
        variable_tempo,
        irregular,
        meter_changes,
    } = match found {
        Ok(found) => found,
        Err(e) => return json!({ "sarki": name, "tur": genre, "hata": e }),
    };
    let timing = timing_error_ms(&detected, &beats);
    let fit = grid_fit.filter(|f| f.bpm_exact > 0.0);
    let grid = fit.as_ref().map(|f| grid_beats(&f.segments));
    let grid_timing = grid.as_ref().and_then(|g| timing_error_ms(g, &beats));
    let residuals = fit
        .as_ref()
        .map(|f| grid_residuals_ms(&detected, &f.segments));
    let pct = |q: f64| {
        residuals
            .as_ref()
            .filter(|r| !r.is_empty())
            .map(|r| r[((r.len() - 1) as f64 * q).round() as usize])
    };
    let seconds = started.elapsed().as_secs_f64();
    let truth_bpm = interval_bpm(&beats);
    let (acc1, acc2) = match (bpm, truth_bpm) {
        (Some(e), Some(t)) => {
            let (a, b) = tempo_accuracy(e, t);
            (Some(a), Some(b))
        }
        _ => (None, None),
    };
    json!({
        "sarki": name,
        "tur": genre,
        "vurus_f": f_measure(&detected, &beats, BEAT_TOLERANCE),
        "vurus_f_kirpik": f_measure(&trimmed(&detected), &trimmed(&beats), BEAT_TOLERANCE),
        "olcu_basi_f": if downbeats.is_empty() {
            Value::Null
        } else {
            json!(f_measure(&detected_down, &downbeats, BEAT_TOLERANCE))
        },
        "bpm": bpm,
        "gercek_bpm": truth_bpm,
        "acc1": acc1,
        "acc2": acc2,
        "olcu_basi_f_model": match (&net_down, downbeats.is_empty()) {
            (Some(d), false) => json!(f_measure(d, &downbeats, BEAT_TOLERANCE)),
            _ => Value::Null,
        },
        "vurus_ms_ortanca": timing.map(|t| t.0),
        "vurus_ms_p95": timing.map(|t| t.1),
        "vurus_ms_isaretli_ortanca": timing.map(|t| t.2),
        "vurus_ms_isaretli_ortalama": timing.map(|t| t.3),
        "izgara_bpm_tam": fit.as_ref().map(|f| f.bpm_exact),
        "izgara_artik_ortanca_ms": fit.as_ref().map(|f| f.residual_median_ms),
        "izgara_artik_p95_ms": fit.as_ref().map(|f| f.residual_p95_ms),
        "dj_hazir": fit.as_ref().is_some_and(|f| f.dj_ready),
        "izgara_vurus_f": grid.as_ref().map(|g| f_measure(g, &beats, BEAT_TOLERANCE)),
        "izgara_ms_ortanca": grid_timing.map(|t| t.0),
        "izgara_ms_p95": grid_timing.map(|t| t.1),
        "izgara_ms_isaretli_ortalama": grid_timing.map(|t| t.3),
        "izgara_bolum": fit.as_ref().map(|f| f.segments.len()),
        "izgara_artik_ortanca_kopya_ms": pct(0.5),
        "izgara_artik_p95_kopya_ms": pct(0.95),
        "izgara_artik_p99_ms": pct(0.99),
        "izgara_kapsam": residuals.as_ref().map(Vec::len),
        "vurus_sayisi": detected.len(),
        "degisken_tempo": variable_tempo,
        "aksak": irregular,
        "olcu_degisimi": meter_changes,
        "olcu": meter,
        "olcu_guveni": meter_confidence,
        "analiz_sn": seconds,
    })
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    (n > 0).then(|| sum / n as f64)
}

/// Tür başına ve toplam ortalamalar (Markdown tablosu).
fn report(all: &[Value]) -> String {
    let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for v in all.iter().filter(|v| v.get("hata").is_none()) {
        let genre = v["tur"].as_str().unwrap_or("-").to_owned();
        groups.entry(genre).or_default().push(v);
        groups.entry("HEPSİ".to_owned()).or_default().push(v);
    }
    let errors = all.iter().filter(|v| v.get("hata").is_some()).count();
    let f = |rows: &[&Value], key: &str| mean(rows.iter().filter_map(|v| v[key].as_f64()));
    let rate = |rows: &[&Value], key: &str| {
        mean(
            rows.iter()
                .filter_map(|v| v[key].as_bool())
                .map(|b| if b { 1.0 } else { 0.0 }),
        )
    };
    let show = |x: Option<f64>| x.map_or("-".to_owned(), |x| format!("{x:.3}"));
    let mut out = String::from(
        "| Tür | Şarkı | Vuruş F | Vuruş F (5 sn kırpık) | Ölçü başı F | ACC1 | ACC2 |\n\
         |---|---|---|---|---|---|---|\n",
    );
    for (genre, rows) in &groups {
        out.push_str(&format!(
            "| {genre} | {} | {} | {} | {} | {} | {} |\n",
            rows.len(),
            show(f(rows, "vurus_f")),
            show(f(rows, "vurus_f_kirpik")),
            show(f(rows, "olcu_basi_f")),
            show(rate(rows, "acc1")),
            show(rate(rows, "acc2")),
        ));
    }
    out.push_str(&timing_report(all));
    out.push_str(&format!(
        "\nHata (açılamayan ya da işareti okunamayan): {errors}\n"
    ));
    out
}

/// Vuruş zaman hatası (M1) ve ızgara güveninin AUC'si (M1b): tür başına ve toplam.
fn timing_report(all: &[Value]) -> String {
    let rows: Vec<&Value> = all.iter().filter(|v| v.get("hata").is_none()).collect();
    let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for v in &rows {
        groups
            .entry(v["tur"].as_str().unwrap_or("-").to_owned())
            .or_default()
            .push(v);
    }
    groups.insert("HEPSİ".to_owned(), rows.clone());
    let show =
        |x: Option<f64>, digits: usize| x.map_or("-".to_owned(), |x| format!("{x:.digits$}"));
    let med = |rows: &[&Value], key: &str| {
        median_of(
            &rows
                .iter()
                .filter_map(|v| v[key].as_f64())
                .collect::<Vec<_>>(),
        )
    };
    let mut out = String::from(
        "\n| Tür | Ortanca \\|hata\\| ms | %95 \\|hata\\| ms (şarkı ortancası) | İşaretli ortanca ms | İşaretli ortalama ms | Artık ortanca ms | Artık %95 ms | DJ'e hazır | AUC bayrak | AUC −artık %95 |\n\
         |---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (genre, rows) in &groups {
        let ready = rows.iter().filter(|v| v["dj_hazir"] == true).count();
        // Olumlu: vuruş F ≥ 0,9. Izgarası olmayan şarkı en kötü puanı alır (bayrak 0, artık sonsuz).
        let scored = |score: &dyn Fn(&Value) -> f64| -> Vec<(f64, bool)> {
            rows.iter()
                .filter_map(|v| Some((score(v), v["vurus_f"].as_f64()? >= GOOD_BEAT_F)))
                .collect()
        };
        let flag = scored(&|v| if v["dj_hazir"] == true { 1.0 } else { 0.0 });
        let residual = scored(&|v| -v["izgara_artik_p95_ms"].as_f64().unwrap_or(f64::MAX));
        out.push_str(&format!(
            "| {genre} | {} | {} | {} | {} | {} | {} | {}/{} | {} | {} |\n",
            show(med(rows, "vurus_ms_ortanca"), 1),
            show(med(rows, "vurus_ms_p95"), 1),
            show(med(rows, "vurus_ms_isaretli_ortanca"), 1),
            show(
                mean(
                    rows.iter()
                        .filter_map(|v| v["vurus_ms_isaretli_ortalama"].as_f64())
                ),
                1
            ),
            show(med(rows, "izgara_artik_ortanca_ms"), 1),
            show(med(rows, "izgara_artik_p95_ms"), 1),
            ready,
            rows.len(),
            show(roc_auc(&flag), 3),
            show(roc_auc(&residual), 3),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_dogrulugu_tanimdaki_gibi() {
        // ACC1: ±%4; ACC2: ayrıca ×2, ×½, ×3, ×⅓.
        assert_eq!(tempo_accuracy(124.0, 120.0), (true, true));
        assert_eq!(tempo_accuracy(125.0, 120.0), (false, false));
        assert_eq!(tempo_accuracy(240.0, 120.0), (false, true));
        assert_eq!(tempo_accuracy(60.0, 120.0), (false, true));
        assert_eq!(tempo_accuracy(40.0, 120.0), (false, true));
        assert_eq!(tempo_accuracy(180.0, 120.0), (false, false));
    }

    #[test]
    fn vurus_zaman_hatasi_ve_rapor() {
        // 12 ms geç, düzgün: ortanca |hata| = %95 = ortalama = 12.
        let truth: Vec<f64> = (0..40).map(|i| 1.0 + f64::from(i) * 0.5).collect();
        let late: Vec<f64> = truth.iter().map(|t| t + 0.012).collect();
        let (median, p95, signed_median, signed_mean) = timing_error_ms(&late, &truth).unwrap();
        for v in [median, p95, signed_median, signed_mean] {
            assert!((v - 12.0).abs() < 1e-9, "{v}");
        }
        assert!(timing_error_ms(&[], &truth).is_none());
        // Rapor: iki şarkı (biri iyi ve hazır, biri kötü ve hazır değil) AUC 1.
        let row = |f: f64, ready: bool, p95: f64| {
            json!({
                "tur": "x", "vurus_f": f, "dj_hazir": ready, "izgara_artik_p95_ms": p95,
                "izgara_artik_ortanca_ms": 4.0, "vurus_ms_ortanca": 5.0, "vurus_ms_p95": 9.0,
                "vurus_ms_isaretli_ortanca": 1.0, "vurus_ms_isaretli_ortalama": 1.0,
            })
        };
        let table = timing_report(&[row(0.95, true, 9.0), row(0.4, false, 60.0)]);
        assert!(
            table.contains("| x | 5.0 | 9.0 | 1.0 | 1.0 | 4.0 | 34.5 | 1/2 | 1.000 | 1.000 |"),
            "{table}"
        );
    }

    #[test]
    fn izgara_vuruslari_ve_artik_kopyasi() {
        // 120 BPM, 0,5 sn'den 10,5 sn'ye: 21 ızgara vuruşu.
        let seg = GridSegment {
            anchor: 0.5,
            end: 10.5,
            bpm: 120.0,
        };
        let grid = grid_beats(std::slice::from_ref(&seg));
        assert_eq!(grid.len(), 21);
        assert!((grid[20] - 10.5).abs() < 1e-9);
        // Bulunan vuruşlar: 4 ms geç, bir tanesi 30 ms geç, bir fazladan (aynı numara, 100 ms
        // geç: atılır), biri kaçmış. Kapsam 20, en büyük artık 30 ms.
        let mut beats: Vec<f64> = grid.iter().map(|t| t + 0.004).collect();
        beats[5] += 0.026;
        beats.push(grid[7] + 0.1);
        beats.remove(10);
        beats.sort_by(f64::total_cmp);
        let r = grid_residuals_ms(&beats, &[seg]);
        assert_eq!(r.len(), 20);
        assert!(
            (r[0] - 4.0).abs() < 1e-6 && (r[19] - 30.0).abs() < 1e-6,
            "{r:?}"
        );
    }

    #[test]
    fn isaret_dosyasi_ve_kirpma() {
        let dir = std::env::temp_dir().join(format!("ritim-olcum-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deneme.beats");
        std::fs::write(&path, "0.5 1\n1.0 2\n4.9 3\n5.4 1\n\nbozuk satir\n6.0\n").unwrap();
        let (beats, downbeats) = read_marks(&path).unwrap();
        assert_eq!(beats, vec![0.5, 1.0, 4.9, 5.4, 6.0]);
        assert_eq!(downbeats, vec![0.5, 5.4]);
        assert_eq!(trimmed(&beats), vec![5.4, 6.0]);
    }
}
