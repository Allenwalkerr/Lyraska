//! F5b: vuruşa katlanmış ses denetiminin adayları M1c'nin çiftlerinde (araştırma aracı; ses ve ham veri depoya
//! girmez). Yöntem ve önceden yazılı kabul: `docs/dj/F5B-KATLANMIS-DENETIM.md`.
//!
//! - `zarflar <ses kökü> <çıktı klasörü>`: `kapi_olcum sarkilar`'ın yazdığı her şarkı için sesi `<kök>/<tür>/<ad>`'dan
//!   açar, iki spektral akı zarfını (V3: 30–150 Hz, V4: 30 Hz – 8 kHz) `<çıktı>/zarflar/<ad>.json`'a yazar.
//! - `katli <çıktı klasörü>`: `ciftler.jsonl`'daki her çiftte V2–V4'ün hükmünü δ = 0, +20, −20 ms'de hesaplar (V1
//!   çiftin kendi kaydından), `<çıktı>/katli.jsonl`.
use lyraska_lib::audio::crossfade::precheck::{
    Envelope, COMPRESSION, HOP_AT_48K, MAX_LAG_MS, MIN_CONTRAST, MIN_MEASURABLE, MIN_PEAK,
    SMOOTH_SIGMA_FRAMES, WINDOWS, WINDOW_AT_48K,
};
use lyraska_lib::audio::decode::Decoder;
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Katlamada vuruş başına faz kutusu.
const PHASE_BINS: usize = 64;
const LOW_BAND: (f64, f64) = (30.0, 150.0);
const WIDE_BAND: (f64, f64) = (30.0, 8000.0);
const SHIFT_MS: f64 = 20.0;
const WORKERS: usize = 4;

#[derive(Deserialize)]
struct SongLite {
    sarki: String,
    tur: String,
    zarf_fps: f64,
    zarf_ilk: f64,
    zarf: Vec<f32>,
    bolumler: Vec<(f64, f64, f64)>,
}

#[derive(Serialize, Deserialize)]
struct Flux {
    fps: f64,
    ilk: f64,
    dusuk: Vec<f32>,
    genis: Vec<f32>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("zarflar") if args.len() == 4 => fluxes(Path::new(&args[2]), Path::new(&args[3])),
        Some("katli") if args.len() == 3 => folded(Path::new(&args[2])),
        _ => Err("kullanım: katli_olcum zarflar <ses kökü> <çıktı> | katli <çıktı>".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn read_songs(out: &Path) -> Result<Vec<SongLite>, String> {
    Ok(std::fs::read_dir(out.join("sarkilar"))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect())
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn fluxes(root: &Path, out: &Path) -> Result<(), String> {
    let dir = out.join("zarflar");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let songs = read_songs(out)?;
    let next = AtomicUsize::new(0);
    let log = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(song) = songs.get(i) else { break };
                let target = dir.join(format!("{}.json", stem(&song.sarki)));
                if target.exists() {
                    continue;
                }
                let path = root.join(&song.tur).join(&song.sarki);
                let message = match flux_of(&path).and_then(|f| {
                    std::fs::write(&target, serde_json::to_vec(&f).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())
                }) {
                    Ok(()) => format!("{i}/{} {}", songs.len(), song.sarki),
                    Err(e) => format!("{}: {e}", song.sarki),
                };
                let _guard = log.lock();
                eprintln!("{message}");
            });
        }
    });
    Ok(())
}

/// Kutu başına spektral akı: `Σ_k max(0, ln(1 + C·P_k[n]) − ln(1 + C·P_k[n−1]))`, iki bantta.
fn flux_of(path: &Path) -> Result<Flux, String> {
    let mut decoder = Decoder::open(path).map_err(|e| format!("açılamadı: {e}"))?;
    let info = decoder.info().clone();
    let channels = info.channels.max(1);
    let mut mono = Vec::new();
    while let Some(chunk) = decoder.next_chunk().map_err(|e| e.to_string())? {
        for frame in chunk.chunks_exact(channels) {
            mono.push(frame.iter().sum::<f64>() / channels as f64);
        }
    }
    let rate = f64::from(info.sample_rate);
    let scale = rate / 48_000.0;
    let window = ((WINDOW_AT_48K as f64 * scale).round() as usize).max(16);
    let hop = ((HOP_AT_48K as f64 * scale).round() as usize).max(1);
    let hann: Vec<f64> = (0..window)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / window as f64).cos())
        .collect();
    let norm = 2.0 / hann.iter().sum::<f64>();
    let bin_hz = rate / window as f64;
    let bins = |(lo, hi): (f64, f64)| {
        let first = (lo / bin_hz).ceil().max(1.0) as usize;
        let last = ((hi.min(rate / 2.0 - bin_hz) / bin_hz).floor() as usize).max(first);
        first..=last
    };
    let (low, wide) = (bins(LOW_BAND), bins(WIDE_BAND));
    let fft = FftPlanner::new().plan_fft_forward(window);
    let frames = if mono.len() >= window {
        (mono.len() - window) / hop + 1
    } else {
        0
    };
    let mut buffer = vec![Complex::new(0.0, 0.0); window];
    let mut previous: Option<Vec<f64>> = None;
    let (mut dusuk, mut genis) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    for f in 0..frames {
        for (n, slot) in buffer.iter_mut().enumerate() {
            *slot = Complex::new(mono[f * hop + n] * hann[n], 0.0);
        }
        fft.process(&mut buffer);
        let log: Vec<f64> = buffer[..=*wide.end()]
            .iter()
            .map(|x| (1.0 + COMPRESSION * x.norm_sqr() * norm * norm).ln())
            .collect();
        let sum = |range: &std::ops::RangeInclusive<usize>| {
            previous.as_ref().map_or(0.0, |p| {
                range.clone().map(|k| (log[k] - p[k]).max(0.0)).sum::<f64>()
            })
        };
        dusuk.push(sum(&low) as f32);
        genis.push(sum(&wide) as f32);
        previous = Some(log);
    }
    Ok(Flux {
        fps: rate / hop as f64,
        ilk: (window as f64 / 2.0) / rate,
        dusuk,
        genis,
    })
}

/// F5 ile aynı Gauss yumuşatması (±3σ; dışı 0).
fn smooth(values: &[f64]) -> Vec<f64> {
    let reach = (3.0 * SMOOTH_SIGMA_FRAMES).ceil() as isize;
    let kernel: Vec<f64> = (-reach..=reach)
        .map(|k| (-0.5 * (k as f64 / SMOOTH_SIGMA_FRAMES).powi(2)).exp())
        .collect();
    let total: f64 = kernel.iter().sum();
    let len = values.len() as isize;
    (0..len)
        .map(|i| {
            (-reach..=reach)
                .filter(|k| (0..len).contains(&(i + k)))
                .map(|k| values[(i + k) as usize] * kernel[(k + reach) as usize])
                .sum::<f64>()
                / total
        })
        .collect()
}

/// Dizide kesirli indeksteki değer (doğrusal; dışı 0).
fn sample(values: &[f64], x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return 0.0;
    }
    let i = x.floor() as usize;
    match (values.get(i), values.get(i + 1)) {
        (Some(&a), Some(&b)) => a + (b - a) * (x - i as f64),
        (Some(&a), None) => a,
        _ => 0.0,
    }
}

struct Plan {
    out_at: f64,
    in_at: f64,
    overlap: f64,
    speed: f64,
    beat: f64,
}

/// Vuruşa katlanmış denetim (§2): hüküm ve pencere gecikmeleri.
fn folded_check(a: &Envelope, b: &Envelope, plan: &Plan) -> (&'static str, Vec<Option<f64>>) {
    let step = 1.0 / a.fps;
    let n = (plan.overlap / step).floor() as usize;
    let xs = smooth(
        &(0..n)
            .map(|i| a.at(plan.out_at + i as f64 * step))
            .collect::<Vec<_>>(),
    );
    let ys = smooth(
        &(0..n)
            .map(|i| b.at(plan.in_at + plan.speed * i as f64 * step))
            .collect::<Vec<_>>(),
    );
    let per = n / WINDOWS;
    let mut lags = Vec::new();
    for w in 0..WINDOWS {
        let (from, to) = ((w * per) as f64 * step, ((w + 1) * per) as f64 * step);
        let first = (from / plan.beat).ceil() as usize;
        let last = ((to - plan.beat) / plan.beat).floor();
        if last < first as f64 {
            lags.push(None);
            continue;
        }
        let mut pa = [0.0f64; PHASE_BINS];
        let mut pb = [0.0f64; PHASE_BINS];
        for k in first..=last as usize {
            for j in 0..PHASE_BINS {
                let t = k as f64 * plan.beat + j as f64 * plan.beat / PHASE_BINS as f64;
                pa[j] += sample(&xs, t / step);
                pb[j] += sample(&ys, t / step);
            }
        }
        lags.push(circular_lag(&pa, &pb, plan.beat));
    }
    let measured: Vec<f64> = lags.iter().flatten().copied().collect();
    let verdict = if measured.len() < MIN_MEASURABLE {
        "olculemedi"
    } else if measured.iter().all(|l| l.abs() <= MAX_LAG_MS) {
        "gecti"
    } else {
        "kaldi"
    };
    (verdict, lags)
}

/// Dairesel ilintinin tepesi (ms; artı: gelen geç); ölçülemezse `None`.
fn circular_lag(pa: &[f64; PHASE_BINS], pb: &[f64; PHASE_BINS], beat: f64) -> Option<f64> {
    let mean = |p: &[f64]| p.iter().sum::<f64>() / p.len() as f64;
    let (ma, mb) = (mean(pa), mean(pb));
    let da: Vec<f64> = pa.iter().map(|v| v - ma).collect();
    let db: Vec<f64> = pb.iter().map(|v| v - mb).collect();
    let den =
        (da.iter().map(|v| v * v).sum::<f64>() * db.iter().map(|v| v * v).sum::<f64>()).sqrt();
    if den <= 1e-18 {
        return None;
    }
    let r: Vec<f64> = (0..PHASE_BINS)
        .map(|m| {
            (0..PHASE_BINS)
                .map(|j| da[j] * db[(j + m) % PHASE_BINS])
                .sum::<f64>()
                / den
        })
        .collect();
    let (best, &peak) = r.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1))?;
    let left = r[(best + PHASE_BINS - 1) % PHASE_BINS];
    let right = r[(best + 1) % PHASE_BINS];
    let curvature = left - 2.0 * peak + right;
    let offset = if curvature < 0.0 {
        (0.5 * (left - right) / curvature).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let anti = r[(best + PHASE_BINS / 2) % PHASE_BINS];
    if peak < MIN_PEAK || peak - anti < MIN_CONTRAST {
        return None;
    }
    let mut m = best as f64 + offset;
    if m > PHASE_BINS as f64 / 2.0 {
        m -= PHASE_BINS as f64;
    }
    Some(m * beat / PHASE_BINS as f64 * 1000.0)
}

fn folded(out: &Path) -> Result<(), String> {
    let songs = read_songs(out)?;
    let mut env: BTreeMap<String, [Envelope; 3]> = BTreeMap::new();
    let mut periods: BTreeMap<String, f64> = BTreeMap::new();
    for s in songs {
        if let Some(last) = s.bolumler.last() {
            periods.insert(s.sarki.clone(), 60.0 / last.2);
        }
        let path = out.join("zarflar").join(format!("{}.json", stem(&s.sarki)));
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let flux: Flux = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let make = |v: &[f32], fps, first| Envelope {
            values: v.iter().map(|&x| f64::from(x)).collect(),
            fps,
            first_secs: first,
        };
        env.insert(
            s.sarki.clone(),
            [
                make(&s.zarf, s.zarf_fps, s.zarf_ilk),
                make(&flux.dusuk, flux.fps, flux.ilk),
                make(&flux.genis, flux.fps, flux.ilk),
            ],
        );
    }
    let text = std::fs::read_to_string(out.join("ciftler.jsonl")).map_err(|e| e.to_string())?;
    let mut file = std::fs::File::create(out.join("katli.jsonl")).map_err(|e| e.to_string())?;
    let mut count = 0;
    for line in text.lines() {
        let mut pair: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let get = |k: &str| pair[k].as_f64().unwrap_or(f64::NAN);
        let (ta, tb, n, speed) = (get("t_a"), get("t_b"), get("n"), get("hiz"));
        let (Some(ea), Some(eb)) = (
            pair["a"].as_str().and_then(|a| env.get(a)),
            pair["b"].as_str().and_then(|b| env.get(b)),
        ) else {
            continue;
        };
        // Gidenin vuruş periyodu: `kapi_olcum`'un geometrisindeki gibi son ızgara bölümünden.
        let Some(&beat) = pair["a"].as_str().and_then(|a| periods.get(a)) else {
            continue;
        };
        let mut methods = serde_json::Map::new();
        methods.insert(
            "V1".into(),
            json!(pair["denetim"]
                .as_array()
                .map(|v| v.iter().map(|d| d["hukum"].clone()).collect::<Vec<_>>())),
        );
        for (name, idx) in [("V2", 0usize), ("V3", 1), ("V4", 2)] {
            let checks: Vec<(&str, Vec<Option<f64>>)> = [0.0, SHIFT_MS, -SHIFT_MS]
                .iter()
                .map(|shift| {
                    let plan = Plan {
                        out_at: ta,
                        in_at: tb - shift / 1000.0 * speed,
                        overlap: n * beat,
                        speed,
                        beat,
                    };
                    folded_check(&ea[idx], &eb[idx], &plan)
                })
                .collect();
            let verdicts: Vec<&str> = checks.iter().map(|c| c.0).collect();
            methods.insert(name.into(), json!(verdicts));
            // δ = 0'da pencere gecikmeleri (ms): hükmün dağılımı için (bilgi).
            methods.insert(format!("{name}_gecikme"), json!(checks[0].1));
        }
        pair["yontemler"] = Value::Object(methods);
        if let Some(obj) = pair.as_object_mut() {
            obj.remove("denetim");
        }
        writeln!(file, "{pair}").map_err(|e| e.to_string())?;
        count += 1;
    }
    eprintln!("{count} çift");
    Ok(())
}
