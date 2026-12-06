//! M1c: "DJ'e hazır" bayrağı ve geçiş ön denetimi (F5) gerçek şarkı çiftlerinde (araştırma aracı; ses, model ve
//! sonuçların ham verisi depoya girmez). Yöntem ve önceden yazılı kabul: `docs/dj/M1C-IKI-ASAMALI-KAPI.md`.
//!
//! - `sarkilar <ses klasörü> <işaret klasörü> <çıktı klasörü>`: her şarkıyı programın analiziyle (ritim modeli
//!   `LYRASKA_RITIM_MODELI` ile) açar; uydurulmuş ızgarayı, bayrağın bileşenlerini, işaretli vuruşları ve
//!   `precheck::kick_envelope` zarfını `<çıktı>/sarkilar/<ad>.json`'a yazar. Var olan atlanır (kaldığı yerden).
//! - `ciftler <çıktı klasörü>`: §3'ün çiftlerini kurar; her çiftte işaretlerden gerçek gecikmeyi (§4) ve
//!   `precheck::check_envelopes`'un hükmünü δ = 0, +20, −20 ms'de (§5) hesaplar; `<çıktı>/ciftler.jsonl`.
//!
//! Karar tabloları `docs/arastirma/kapi-olcum/kapi_rapor.py` ile jsonl'dan çıkar.
use lyraska_lib::analysis::evaluate::interval_bpm;
use lyraska_lib::analysis::grid_fit::GridSegment;
use lyraska_lib::analysis::rhythm_net::{RhythmNet, MODEL_SHA256};
use lyraska_lib::analysis::spectrogram::{analyze_source_with, NetRun, Spectrogram};
use lyraska_lib::audio::crossfade::precheck::{
    check_envelopes, kick_envelope, Alignment, Envelope, Excerpt, Verdict,
};
use lyraska_lib::audio::decode::Decoder;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const AUDIO: [&str; 4] = ["wav", "au", "flac", "mp3"];
/// İşaretli vuruşla eşleşme penceresi (s): alanın standardı.
const MATCH_TOLERANCE: f64 = 0.07;
/// Çift tohumu ve aday sayısı (§3).
const SEED: u64 = 20_261_206;
const PARTNERS: usize = 3;
const MAX_TEMPO_DIFF: f64 = 0.02;
/// A'nın sonundan, B'nin başından bırakılan pay (s).
const END_MARGIN: f64 = 0.3;
const START_MARGIN: f64 = 0.5;
/// Yapay kaydırma (ms).
const SHIFT_MS: f64 = 20.0;
/// Aynı anda analiz edilen şarkı (her biri modelle 2 iş parçacığı).
const WORKERS: usize = 2;

#[derive(Serialize, Deserialize)]
struct Song {
    sarki: String,
    tur: String,
    sure: f64,
    bpm_exact: f64,
    /// (demir, son, bpm)
    bolumler: Vec<(f64, f64, f64)>,
    dj_hazir: bool,
    artik_ortanca: f64,
    artik_p95: f64,
    artik_p99: f64,
    kapsam: usize,
    vurus_sayisi: usize,
    olcu_guveni: f64,
    degisken_tempo: bool,
    aksak: bool,
    isaret: Vec<f64>,
    zarf_fps: f64,
    zarf_ilk: f64,
    zarf: Vec<f32>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("sarkilar") if args.len() == 5 => songs(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
        ),
        Some("ciftler") if args.len() == 3 => pairs(Path::new(&args[2])),
        _ => Err("kullanım: kapi_olcum sarkilar <ses> <işaret> <çıktı> | ciftler <çıktı>".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn read_beats(path: &Path) -> Option<Vec<f64>> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut beats: Vec<f64> = text
        .lines()
        .filter_map(|l| l.split_whitespace().next()?.parse().ok())
        .collect();
    beats.sort_by(f64::total_cmp);
    Some(beats)
}

fn songs(audio_dir: &Path, marks_dir: &Path, out: &Path) -> Result<(), String> {
    let dir = out.join("sarkilar");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let net = match std::env::var_os("LYRASKA_RITIM_MODELI") {
        Some(p) => RhythmNet::open(Path::new(&p), MODEL_SHA256).map_err(|e| e.to_string())?,
        None => return Err("LYRASKA_RITIM_MODELI gerekli (ürünün yolu)".into()),
    };
    let marks: std::collections::BTreeMap<String, PathBuf> = walkdir::WalkDir::new(marks_dir)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("beats"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), p)))
        .collect();
    let mut list: Vec<PathBuf> = walkdir::WalkDir::new(audio_dir)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| AUDIO.contains(&e.to_lowercase().as_str()))
        })
        .collect();
    list.sort();
    let next = AtomicUsize::new(0);
    let log = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = list.get(i) else { break };
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let target = dir.join(format!("{stem}.json"));
                if target.exists() {
                    continue;
                }
                let message = match marks.get(stem).and_then(|m| read_beats(m)) {
                    None => format!("{stem}: işaret yok"),
                    Some(isaret) => match analyze(path, &net, isaret) {
                        Ok(song) => match serde_json::to_vec(&song)
                            .map_err(|e| e.to_string())
                            .and_then(|b| std::fs::write(&target, b).map_err(|e| e.to_string()))
                        {
                            Ok(()) => format!("{i}/{} {stem}", list.len()),
                            Err(e) => format!("{stem}: yazılamadı {e}"),
                        },
                        Err(e) => format!("{stem}: {e}"),
                    },
                };
                let _guard = log.lock();
                eprintln!("{message}");
            });
        }
    });
    Ok(())
}

fn analyze(path: &Path, net: &RhythmNet, isaret: Vec<f64>) -> Result<Song, String> {
    let mut decoder = Decoder::open(path).map_err(|e| format!("açılamadı: {e}"))?;
    let spectrogram = Spectrogram::new();
    analyze_source_with(
        &mut decoder,
        &spectrogram,
        &mut || {},
        Some(NetRun { net, threads: 2 }),
    );
    let grid = spectrogram.beat_grid();
    let map = spectrogram.song_map().ok_or("şarkı haritası yok")?;
    let beats = grid.as_ref().map(|g| g.beats.clone()).unwrap_or_default();
    let fit = &map.grid_fit;
    let residuals = grid_residuals_ms(&beats, &fit.segments);
    let pct = |q: f64| {
        residuals
            .get(((residuals.len().max(1) - 1) as f64 * q).round() as usize)
            .copied()
            .unwrap_or(f64::INFINITY)
    };
    // Zarf için ikinci çözme: analiz çözücüyü tüketti.
    let mut decoder = Decoder::open(path).map_err(|e| format!("açılamadı: {e}"))?;
    let info = decoder.info().clone();
    let channels = info.channels.max(1);
    let mut mono = Vec::new();
    while let Some(chunk) = decoder.next_chunk().map_err(|e| e.to_string())? {
        for frame in chunk.chunks_exact(channels) {
            mono.push(frame.iter().sum::<f64>() / channels as f64);
        }
    }
    let envelope = kick_envelope(&Excerpt {
        mono: &mono,
        sample_rate: info.sample_rate,
        start_secs: 0.0,
    });
    Ok(Song {
        sarki: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("-")
            .into(),
        tur: path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("-")
            .into(),
        sure: mono.len() as f64 / f64::from(info.sample_rate),
        bpm_exact: fit.bpm_exact,
        bolumler: fit
            .segments
            .iter()
            .map(|s| (s.anchor, s.end, s.bpm))
            .collect(),
        dj_hazir: fit.dj_ready,
        artik_ortanca: f64::from(fit.residual_median_ms),
        artik_p95: f64::from(fit.residual_p95_ms),
        artik_p99: pct(0.99),
        kapsam: residuals.len(),
        vurus_sayisi: beats.len(),
        olcu_guveni: f64::from(map.meter_confidence),
        degisken_tempo: grid.as_ref().is_some_and(|g| g.variable_tempo),
        aksak: !map.grouping.is_empty(),
        isaret,
        zarf_fps: envelope.fps,
        zarf_ilk: envelope.first_secs,
        zarf: envelope.values.iter().map(|&v| v as f32).collect(),
    })
}

/// `ritim_olcum`'daki kopya: bulunan vuruşun bölümündeki en yakın ızgara numarasına uzaklığı (ms, sıralı).
fn grid_residuals_ms(beats: &[f64], segments: &[GridSegment]) -> Vec<f64> {
    let mut out = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let period = 60.0 / seg.bpm;
        let lo = seg.anchor - 0.5 * period;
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

/// Bağımlılıksız tohumlu üreteç (splitmix64).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// En yakın işaretli vuruşa göre ızgara vuruşunun hatası (s); ±70 ms dışında `None`.
fn mark_error(marks: &[f64], t: f64) -> Option<f64> {
    let i = marks.partition_point(|&m| m < t);
    [i.checked_sub(1), Some(i)]
        .into_iter()
        .flatten()
        .filter_map(|j| marks.get(j))
        .map(|&m| t - m)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .filter(|e| e.abs() <= MATCH_TOLERANCE)
}

fn median(values: &[f64]) -> Option<f64> {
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

/// Çiftin geometrisi (§3): (t_a, t_b, N) ya da sığmazsa `None`.
fn geometry(a: &Song, b: &Song) -> Option<(f64, f64, usize)> {
    let &(a_anchor, a_end, a_bpm) = a.bolumler.last()?;
    let &(b_anchor, b_end, b_bpm) = b.bolumler.first()?;
    let (pa, pb) = (60.0 / a_bpm, 60.0 / b_bpm);
    let a_last = ((a_end.min(a.sure - END_MARGIN) - a_anchor) / pa + 1e-9).floor();
    let b_first = ((START_MARGIN - b_anchor) / pb).ceil().max(0.0);
    let b_limit = b_end.min(b.sure - END_MARGIN);
    [32usize, 16].into_iter().find_map(|n| {
        let ka = a_last - n as f64;
        let tb = b_anchor + b_first * pb;
        (ka >= 0.0 && tb + n as f64 * pb <= b_limit + 1e-9).then_some((a_anchor + ka * pa, tb, n))
    })
}

fn verdict_name(v: Verdict) -> &'static str {
    match v {
        Verdict::Pass => "gecti",
        Verdict::Fail => "kaldi",
        Verdict::Inconclusive => "olculemedi",
    }
}

fn pairs(out: &Path) -> Result<(), String> {
    let mut songs: Vec<Song> = std::fs::read_dir(out.join("sarkilar"))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect();
    songs.sort_by(|a, b| a.sarki.cmp(&b.sarki));
    let envelopes: Vec<Envelope> = songs
        .iter()
        .map(|s| Envelope {
            values: s.zarf.iter().map(|&v| f64::from(v)).collect(),
            fps: s.zarf_fps,
            first_secs: s.zarf_ilk,
        })
        .collect();
    let mut rng = Rng(SEED);
    let mut file = std::fs::File::create(out.join("ciftler.jsonl")).map_err(|e| e.to_string())?;
    let (mut written, mut no_fit) = (0usize, 0usize);
    for (ia, a) in songs.iter().enumerate() {
        if a.bpm_exact <= 0.0 {
            continue;
        }
        let mut candidates: Vec<usize> = songs
            .iter()
            .enumerate()
            .filter(|&(ib, b)| {
                ib != ia
                    && b.bpm_exact > 0.0
                    && (a.bpm_exact / b.bpm_exact - 1.0).abs() <= MAX_TEMPO_DIFF
            })
            .map(|(ib, _)| ib)
            .collect();
        // Fisher–Yates, ilk `PARTNERS`.
        for i in 0..candidates.len().min(PARTNERS) {
            let j = i + (rng.next() % (candidates.len() - i) as u64) as usize;
            candidates.swap(i, j);
        }
        candidates.truncate(PARTNERS);
        for ib in candidates {
            let b = &songs[ib];
            let Some((ta, tb, n)) = geometry(a, b) else {
                no_fit += 1;
                continue;
            };
            let pa = 60.0 / a.bolumler.last().map_or(1.0, |s| s.2);
            let pb = 60.0 / b.bolumler.first().map_or(1.0, |s| s.2);
            let speed = pb / pa;
            // §4: gerçek gecikme.
            let (mut matched_a, mut matched_b, mut deltas) = (0usize, 0usize, Vec::new());
            for k in 0..=n {
                let ea = mark_error(&a.isaret, ta + k as f64 * pa);
                let eb = mark_error(&b.isaret, tb + k as f64 * pb);
                matched_a += usize::from(ea.is_some());
                matched_b += usize::from(eb.is_some());
                if let (Some(ea), Some(eb)) = (ea, eb) {
                    deltas.push((ea - eb / speed) * 1000.0);
                }
            }
            let mark_bpm = |s: &Song| interval_bpm(&s.isaret).unwrap_or(0.0);
            let octave_ok = |s: &Song| {
                let m = mark_bpm(s);
                m > 0.0 && (s.bpm_exact / m - 1.0).abs() <= 0.04
            };
            let beats = (n + 1) as f64;
            let grid_ok = matched_a as f64 >= 0.8 * beats
                && matched_b as f64 >= 0.8 * beats
                && octave_ok(a)
                && octave_ok(b);
            let delta = median(&deltas);
            let drift = if deltas.len() >= 16 {
                median(&deltas[deltas.len() - 8..])
                    .zip(median(&deltas[..8]))
                    .map(|(l, f)| l - f)
            } else {
                None
            };
            // §5: ses denetimi, δ = 0, +20, −20 ms (gelen δ geç).
            let mut verdicts = Vec::new();
            for shift in [0.0, SHIFT_MS, -SHIFT_MS] {
                let plan = Alignment {
                    out_at_secs: ta,
                    in_at_secs: tb - shift / 1000.0 * speed,
                    overlap_secs: n as f64 * pa,
                    speed,
                    beat_secs: pa,
                };
                let report = check_envelopes(&envelopes[ia], &envelopes[ib], &plan);
                let lags: Vec<f64> = report.windows.iter().filter_map(|w| w.lag_ms).collect();
                verdicts.push(serde_json::json!({
                    "kaydirma_ms": shift,
                    "hukum": verdict_name(report.verdict),
                    "en_kotu_ms": report.worst_ms,
                    "ortanca_gecikme_ms": median(&lags),
                    "olculebilir": lags.len(),
                }));
            }
            let row = serde_json::json!({
                "a": a.sarki, "b": b.sarki, "tur_a": a.tur, "tur_b": b.tur,
                "n": n, "hiz": speed, "t_a": ta, "t_b": tb,
                "izgara_dogru": grid_ok, "eslesen_a": matched_a, "eslesen_b": matched_b,
                "delta_ms": delta, "kayma_ms": drift,
                "denetim": verdicts,
                "a_kosul": conditions(a), "b_kosul": conditions(b),
            });
            writeln!(file, "{row}").map_err(|e| e.to_string())?;
            written += 1;
        }
    }
    eprintln!(
        "{} şarkı, {written} çift, {no_fit} çift sığmadı",
        songs.len()
    );
    Ok(())
}

/// Şarkının kapı bileşenleri (§6; eşikler raporda uygulanır).
fn conditions(s: &Song) -> serde_json::Value {
    let fixed = s.bpm_exact > 0.0
        && !s.degisken_tempo
        && !s.aksak
        && s.bolumler.len() == 1
        && s.kapsam >= 32
        && s.kapsam as f64 >= 0.8 * s.vurus_sayisi as f64;
    serde_json::json!({
        "sabit": fixed, "dj_hazir": s.dj_hazir,
        "ortanca": s.artik_ortanca, "p95": s.artik_p95, "p99": s.artik_p99,
        "olcu": s.olcu_guveni,
    })
}
