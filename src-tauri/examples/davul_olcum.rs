//! Davul karnesi: kick / snare / hi-hat vuruş anlarının ölçümü (araştırma aracı; ses depoya girmez). Yöntem ve
//! önceden yazılı kabul: `docs/arastirma/davul-olcum/ON-KAYIT.md`; sonuç `SONUC.md`.
//!
//! - `zarf <ses> <A0.json> <A1.json>`: sesi programdaki gibi açar (mono, 44,1 kHz, 2 048 Hann, 60 kare/sn,
//!   `spectrogram.rs`'in kare düzeni) ve kare başına iki zarf yazar: A0 ham genliğin bant enerjileri (HPSS'siz),
//!   A1 `analysis::hpss::Hpss`'in (değiştirilmeden) `kick`, `snare`, `hihat` enerjileri.
//! - `kok-zarf <kick> <snare> <hihat> <çıktı.json>`: üç ayrı kökün (LarsNet çıktısı) tüm bant enerjileri, aynı kare
//!   düzeniyle.
//! - `degerlendir <kök> [--ayar-kaynagi <mdb kökü>]`: `<kök>/ref/<parça>.txt` (satır: `zaman\tkick|snare|hihat`),
//!   `<kök>/katlar.tsv` (`parça\tA|B`), adaylar `<kök>/aday/<KOD>/zarf/<parça>.json` (ortak vuruş seçici, katlarla
//!   ayar) ya da `<kök>/aday/<KOD>/vurus/<parça>.txt` (adayın kendi vuruşları). Seçilen vuruşları
//!   `<kök>/aday/<KOD>/tahmin/<parça>.txt`'ye yazar (mir_eval denetimi için), sonuç tablosunu ve
//!   `<kök>/sonuc.json`'u üretir. `--ayar-kaynagi`: ayar bu sette yapılmaz, MDB kökündeki `ayar-tum.json` kullanılır
//!   (ENST).
//! - Füzyon ölçümü (`FUZYON-ON-KAYIT.md`) için ek seçenekler: `--referans <KOD>` eşli karşılaştırmaların tabanı
//!   (varsayılan A1), `--aile <KOD:sınıf,...>` Holm ailesi (varsayılan {A0, B1, B2, C1} × 3 sınıf). `<kök>/pencere.txt`
//!   (`baş\tson`, sn) varsa işaret ve tahminlerin yalnızca [baş, son) içindekiler sayılır (Slakh kesitlerinin kenarı).

use lyraska_lib::analysis::hpss::Hpss;
use lyraska_lib::audio::decode::Decoder;
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

const RATE: u32 = 44_100;
const FFT: usize = 2048;
const FPS: u64 = 60;
const CLASSES: [&str; 3] = ["kick", "snare", "hihat"];
/// Ana ve ikincil tolerans (sn).
const WINDOW: f64 = 0.05;
const WINDOW_TIGHT: f64 = 0.03;
/// Ortak vuruş seçicinin ızgarası (ön kayıt §4.1).
const TAUS_MS: [f64; 5] = [0.0, -10.0, 10.0, -20.0, 20.0];
const PEAK_REACH: usize = 3;
const MEAN_REACH: usize = 10;
const MIN_GAP: usize = 3;
const BOOTSTRAP: usize = 10_000;
const SEED: u64 = 0xDA7_0123;
const ALPHA: f64 = 0.05;
/// Birincil karşılaştırma ailesi (ön kayıt §5): A1'e karşı.
const FAMILY: [&str; 4] = ["A0", "B1", "B2", "C1"];
const BASELINE: &str = "A1";

fn deltas() -> Vec<f64> {
    (1..=40).map(|i| f64::from(i) * 0.05).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("zarf") if args.len() == 4 => envelopes(&args[1], &args[2], &args[3]),
        Some("kok-zarf") if args.len() == 5 => stem_envelopes(&args[1..4], &args[4]),
        Some("degerlendir") if args.len() >= 2 => match parse_options(&args[2..]) {
            Ok(opts) => evaluate_set(Path::new(&args[1]), &opts),
            Err(e) => Err(e),
        },
        _ => Err(
            "kullanım: zarf <ses> <A0.json> <A1.json> | kok-zarf <kick> <snare> <hihat> <çıktı> \
                  | degerlendir <kök> [--ayar-kaynagi <kök>] [--referans <KOD>] [--aile <KOD:sınıf,...>]"
                .into(),
        ),
    };
    if let Err(e) = result {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

/// `degerlendir`'in seçenekleri.
#[derive(Debug, Clone, PartialEq)]
struct Options {
    tuning_source: Option<PathBuf>,
    baseline: String,
    /// Holm ailesi: (aday, sınıf sırası).
    family: Vec<(String, usize)>,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        tuning_source: None,
        baseline: BASELINE.to_string(),
        family: FAMILY
            .iter()
            .flat_map(|c| (0..3).map(move |k| (c.to_string(), k)))
            .collect(),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag}: değer yok"))?;
        match flag.as_str() {
            "--ayar-kaynagi" => opts.tuning_source = Some(PathBuf::from(value)),
            "--referans" => opts.baseline = value.clone(),
            "--aile" => {
                opts.family = value
                    .split(',')
                    .map(|item| {
                        let (code, class) = item
                            .split_once(':')
                            .ok_or_else(|| format!("aile öğesi {item:?}: KOD:sınıf olmalı"))?;
                        let k = class_index(class)
                            .ok_or_else(|| format!("aile öğesi {item:?}: sınıf bilinmiyor"))?;
                        Ok((code.to_string(), k))
                    })
                    .collect::<Result<_, String>>()?;
            }
            _ => return Err(format!("bilinmeyen seçenek {flag}")),
        }
    }
    Ok(opts)
}

/// Değerlendirme penceresi: [baş, son) içindeki zamanlar kalır.
fn clip_window(times: &[f64], window: Option<(f64, f64)>) -> Vec<f64> {
    match window {
        Some((a, b)) => times.iter().copied().filter(|&t| t >= a && t < b).collect(),
        None => times.to_vec(),
    }
}

fn read_window(root: &Path) -> Result<Option<(f64, f64)>, String> {
    let path = root.join("pencere.txt");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let mut p = text.split_whitespace().map(str::parse::<f64>);
    match (p.next(), p.next()) {
        (Some(Ok(a)), Some(Ok(b))) if a < b => Ok(Some((a, b))),
        _ => Err(format!("{}: bozuk", path.display())),
    }
}

// ---------------------------------------------------------------------------------------------
// Zarf: programın kare düzeni

/// `spectrogram.rs`'teki `frame_end` (özel işlev; aynı formül): k. karenin penceresi bu örnekte biter.
fn frame_end(k: u64, sample_rate: u32) -> u64 {
    ((k + 1) * u64::from(sample_rate) * 2 + FPS) / (2 * FPS)
}

/// Sesi açar, mono (kanalların ortalaması, programdaki gibi) döndürür.
fn decode_mono(path: &str) -> Result<Vec<f64>, String> {
    let mut decoder = Decoder::open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    let info = decoder.info().clone();
    if info.sample_rate != RATE {
        return Err(format!("{path}: {} Hz (yalnızca 44 100)", info.sample_rate));
    }
    let channels = info.channels.max(1);
    let mut mono = Vec::new();
    while let Some(chunk) = decoder.next_chunk().map_err(|e| format!("{path}: {e}"))? {
        for frame in chunk.chunks_exact(channels) {
            mono.push(frame.iter().sum::<f64>() / channels as f64);
        }
    }
    Ok(mono)
}

/// Karelerin genlik spektrumları (0 … FFT/2) ve kare ortası zamanları. Pencerenin yarısı dolmamış kare
/// sessizdir (programdaki gibi); pencerenin şarkıdan önceki kısmı sıfırdır.
fn spectra(mono: &[f64]) -> (Vec<Vec<f64>>, Vec<f64>) {
    let fft = FftPlanner::new().plan_fft_forward(FFT);
    let hann: Vec<f64> = (0..FFT)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / FFT as f64).cos())
        .collect();
    let mut out = Vec::new();
    let mut times = Vec::new();
    let mut buffer = vec![Complex::new(0.0, 0.0); FFT];
    let mut k = 0;
    loop {
        let end = frame_end(k, RATE) as usize;
        if end > mono.len() {
            break;
        }
        times.push((end as f64 - (FFT / 2) as f64) / f64::from(RATE));
        if end < FFT / 2 {
            out.push(vec![0.0; FFT / 2 + 1]);
        } else {
            for (i, slot) in buffer.iter_mut().enumerate() {
                let at = end as i64 - FFT as i64 + i as i64;
                let x = if at >= 0 { mono[at as usize] } else { 0.0 };
                *slot = Complex::new(x * hann[i], 0.0);
            }
            fft.process(&mut buffer);
            out.push(buffer[..=FFT / 2].iter().map(|c| c.norm()).collect());
        }
        k += 1;
    }
    (out, times)
}

/// `hpss.rs`'in bantları (aynı sınırlar: kick 30–150, snare 150–5 000, hi-hat 5 000 Hz – son kutu; kutu sayısı
/// ⌈12 000 / kutu genişliği⌉ + 1).
fn band_of(bin: usize) -> Option<usize> {
    let bin_hz = f64::from(RATE) / FFT as f64;
    let bins = ((12_000.0 / bin_hz).ceil() as usize + 1).min(FFT / 2 + 1);
    if bin >= bins {
        return None;
    }
    let hz = bin as f64 * bin_hz;
    if (30.0..150.0).contains(&hz) {
        Some(0)
    } else if (150.0..5_000.0).contains(&hz) {
        Some(1)
    } else if hz >= 5_000.0 {
        Some(2)
    } else {
        None
    }
}

fn write_envelope(
    path: &str,
    times: &[f64],
    classes: [Vec<f64>; 3],
    seconds: Value,
) -> Result<(), String> {
    let mut doc = json!({ "fps": FPS, "zaman": times, "sure": seconds });
    for (name, values) in CLASSES.iter().zip(classes) {
        doc[*name] = json!(values);
    }
    std::fs::write(path, doc.to_string()).map_err(|e| format!("{path}: {e}"))
}

fn envelopes(audio: &str, band_out: &str, hpss_out: &str) -> Result<(), String> {
    let started = Instant::now();
    let mono = decode_mono(audio)?;
    let decoded = started.elapsed().as_secs_f64();
    let (frames, times) = spectra(&mono);
    let stft = started.elapsed().as_secs_f64() - decoded;
    let mut band = [
        vec![0.0; frames.len()],
        vec![0.0; frames.len()],
        vec![0.0; frames.len()],
    ];
    for (n, frame) in frames.iter().enumerate() {
        for (bin, &m) in frame.iter().enumerate() {
            if let Some(b) = band_of(bin) {
                band[b][n] += m * m;
            }
        }
    }
    let after_band = started.elapsed().as_secs_f64();
    let mut hpss = Hpss::new(RATE, FFT);
    let mut separated = Vec::with_capacity(frames.len());
    for frame in &frames {
        separated.extend(hpss.push(frame));
    }
    separated.extend(hpss.finish());
    let hpss_secs = started.elapsed().as_secs_f64() - after_band;
    if separated.len() != frames.len() {
        return Err(format!(
            "HPSS {} kare, beklenen {}",
            separated.len(),
            frames.len()
        ));
    }
    let hp = [
        separated.iter().map(|f| f.kick).collect(),
        separated.iter().map(|f| f.snare).collect(),
        separated.iter().map(|f| f.hihat).collect(),
    ];
    let audio_secs = mono.len() as f64 / f64::from(RATE);
    let seconds = json!({ "ses": audio_secs, "cozme": decoded, "stft": stft, "hpss": hpss_secs });
    write_envelope(band_out, &times, band, seconds.clone())?;
    write_envelope(hpss_out, &times, hp, seconds)
}

fn stem_envelopes(stems: &[String], out: &str) -> Result<(), String> {
    let mut classes: [Vec<f64>; 3] = Default::default();
    let mut times = Vec::new();
    for (i, stem) in stems.iter().enumerate() {
        let (frames, t) = spectra(&decode_mono(stem)?);
        classes[i] = frames
            .iter()
            .map(|f| f.iter().map(|m| m * m).sum())
            .collect();
        if i > 0 && t.len() != times.len() {
            return Err(format!(
                "{stem}: kare sayısı farklı ({} ↔ {})",
                t.len(),
                times.len()
            ));
        }
        times = t;
    }
    write_envelope(out, &times, classes, json!(null))
}

// ---------------------------------------------------------------------------------------------
// Ortak vuruş seçici (ön kayıt §4.1)

/// Zarftan vuruş kareleri (`δ` eşiğiyle). Saf hesap; testli.
fn pick_onsets(energy: &[f64], delta: f64) -> Vec<usize> {
    let n = energy.len();
    if n == 0 {
        return Vec::new();
    }
    let mean = energy.iter().sum::<f64>() / n as f64;
    if mean.is_nan() || mean <= 0.0 {
        return Vec::new();
    }
    let scale = 0.01 * mean;
    let log: Vec<f64> = energy.iter().map(|&e| (1.0 + e / scale).ln()).collect();
    let mut d = vec![0.0; n];
    for i in 1..n {
        d[i] = (log[i] - log[i - 1]).max(0.0);
    }
    let mut onsets: Vec<usize> = Vec::new();
    for i in 0..n {
        let lo = i.saturating_sub(PEAK_REACH);
        let hi = (i + PEAK_REACH).min(n - 1);
        let local_max = d[lo..=hi].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if d[i] != local_max {
            continue;
        }
        let lo = i.saturating_sub(MEAN_REACH);
        let hi = (i + MEAN_REACH).min(n - 1);
        let local_mean = d[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
        if d[i] < local_mean + delta {
            continue;
        }
        if onsets.last().is_some_and(|&last| i - last < MIN_GAP) {
            continue;
        }
        onsets.push(i);
    }
    onsets
}

// ---------------------------------------------------------------------------------------------
// mir_eval.onset ile birebir eşleşme

/// `mir_eval.util.match_events` (pencere `_fast_hit_windows`: `ref ≥ est − w` ve `ref ≤ est + w`, iki uç dahil)
/// + en büyük ikili eşleşme. Dönen: eşleşen çift sayısı. Kuhn algoritması; her en büyük eşleşmenin boyu aynıdır.
fn match_count(reference: &[f64], estimate: &[f64], window: f64) -> usize {
    match_pairs(reference, estimate, window).len()
}

/// Eşleşen (işaret, tahmin) çiftleri.
fn match_pairs(reference: &[f64], estimate: &[f64], window: f64) -> Vec<(usize, usize)> {
    // Her tahminin isabet ettiği işaretler (mir_eval'deki gibi sıralı işaretlerde ikili arama).
    let mut order: Vec<usize> = (0..reference.len()).collect();
    order.sort_by(|&a, &b| reference[a].total_cmp(&reference[b]));
    let sorted: Vec<f64> = order.iter().map(|&i| reference[i]).collect();
    let hits: Vec<Vec<usize>> = estimate
        .iter()
        .map(|&e| {
            let left = sorted.partition_point(|&r| r < e - window);
            let right = sorted.partition_point(|&r| r <= e + window);
            order[left..right].to_vec()
        })
        .collect();
    let mut owner: Vec<Option<usize>> = vec![None; reference.len()];
    for est in 0..estimate.len() {
        let mut seen = vec![false; reference.len()];
        augment(est, &hits, &mut owner, &mut seen);
    }
    let mut pairs: Vec<(usize, usize)> = owner
        .iter()
        .enumerate()
        .filter_map(|(r, e)| e.map(|e| (r, e)))
        .collect();
    pairs.sort_unstable();
    pairs
}

fn augment(
    est: usize,
    hits: &[Vec<usize>],
    owner: &mut [Option<usize>],
    seen: &mut [bool],
) -> bool {
    for &r in &hits[est] {
        if seen[r] {
            continue;
        }
        seen[r] = true;
        if owner[r].is_none_or(|other| augment(other, hits, owner, seen)) {
            owner[r] = Some(est);
            return true;
        }
    }
    false
}

/// Bir parçanın bir sınıftaki sayımları.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Counts {
    hits: usize,
    estimates: usize,
    references: usize,
}

impl Counts {
    fn add(&mut self, other: Counts) {
        self.hits += other.hits;
        self.estimates += other.estimates;
        self.references += other.references;
    }
    /// Toplanmış F = 2·TP / (tahmin + işaret).
    fn f(self) -> f64 {
        let total = self.estimates + self.references;
        if total == 0 {
            0.0
        } else {
            2.0 * self.hits as f64 / total as f64
        }
    }
    fn precision(self) -> f64 {
        if self.estimates == 0 {
            0.0
        } else {
            self.hits as f64 / self.estimates as f64
        }
    }
    fn recall(self) -> f64 {
        if self.references == 0 {
            0.0
        } else {
            self.hits as f64 / self.references as f64
        }
    }
    /// `mir_eval.onset.f_measure`'ın parça başına değeri (boş işaret ya da tahminde 0).
    fn track_f(self) -> f64 {
        if self.estimates == 0 || self.references == 0 {
            return 0.0;
        }
        let (p, r) = (self.precision(), self.recall());
        if p + r == 0.0 {
            0.0
        } else {
            2.0 * p * r / (p + r)
        }
    }
}

fn counts(reference: &[f64], estimate: &[f64], window: f64) -> Counts {
    Counts {
        hits: match_count(reference, estimate, window),
        estimates: estimate.len(),
        references: reference.len(),
    }
}

// ---------------------------------------------------------------------------------------------
// Değerlendirme

/// Bir parçanın sınıf başına işaretleri.
type Marks = [Vec<f64>; 3];

fn class_index(name: &str) -> Option<usize> {
    CLASSES.iter().position(|c| *c == name)
}

fn read_marks(path: &Path) -> Result<Marks, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut marks: Marks = Default::default();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut parts = line.split_whitespace();
        let (Some(t), Some(c)) = (parts.next(), parts.next()) else {
            return Err(format!("{}: bozuk satır {line:?}", path.display()));
        };
        let t: f64 = t
            .parse()
            .map_err(|_| format!("{}: zaman {t:?}", path.display()))?;
        if let Some(i) = class_index(c) {
            marks[i].push(t);
        }
    }
    for m in &mut marks {
        m.sort_by(f64::total_cmp);
    }
    Ok(marks)
}

struct Envelope {
    times: Vec<f64>,
    classes: [Vec<f64>; 3],
}

fn read_envelope(path: &Path) -> Result<Envelope, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let arr = |key: &str| -> Result<Vec<f64>, String> {
        doc[key]
            .as_array()
            .ok_or_else(|| format!("{}: {key} yok", path.display()))?
            .iter()
            .map(|v| {
                v.as_f64()
                    .ok_or_else(|| format!("{}: {key} sayı değil", path.display()))
            })
            .collect()
    };
    Ok(Envelope {
        times: arr("zaman")?,
        classes: [arr("kick")?, arr("snare")?, arr("hihat")?],
    })
}

/// Sınıf başına ayar.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Setting {
    delta: f64,
    tau_ms: f64,
}

/// Önceden seçilmiş vuruş kareleri (δ başına) → zamanlar (τ kaydırmasıyla).
fn onset_times(env: &Envelope, frames: &[usize], tau_ms: f64) -> Vec<f64> {
    frames
        .iter()
        .map(|&n| env.times[n] + tau_ms / 1000.0)
        .collect()
}

/// Ayar katındaki parçalarda en iyi (δ, τ): toplanmış ±50 ms F; eşitlikte önce küçük |τ| (sıra `TAUS_MS`), sonra
/// küçük δ.
fn tune(
    tracks: &[(&Envelope, &Marks)],
    class: usize,
    window: Option<(f64, f64)>,
) -> (Setting, f64) {
    let mut best = (
        Setting {
            delta: 0.05,
            tau_ms: 0.0,
        },
        -1.0,
    );
    let deltas = deltas();
    let picked: Vec<Vec<Vec<usize>>> = deltas
        .iter()
        .map(|&d| {
            tracks
                .iter()
                .map(|(env, _)| pick_onsets(&env.classes[class], d))
                .collect()
        })
        .collect();
    for &tau in &TAUS_MS {
        for (di, &delta) in deltas.iter().enumerate() {
            let mut total = Counts::default();
            for (ti, (env, marks)) in tracks.iter().enumerate() {
                let est = clip_window(&onset_times(env, &picked[di][ti], tau), window);
                total.add(counts(&marks[class], &est, WINDOW));
            }
            if total.f() > best.1 {
                best = (Setting { delta, tau_ms: tau }, total.f());
            }
        }
    }
    best
}

/// Adayın parça başına tahminleri (sınıf başına zaman listeleri).
type Estimates = BTreeMap<String, Marks>;

struct SetData {
    root: PathBuf,
    tracks: Vec<String>,
    folds: BTreeMap<String, String>,
    marks: BTreeMap<String, Marks>,
    window: Option<(f64, f64)>,
}

fn load_set(root: &Path) -> Result<SetData, String> {
    let mut tracks = Vec::new();
    let mut marks = BTreeMap::new();
    let dir = root.join("ref");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        marks.insert(name.clone(), read_marks(&path)?);
        tracks.push(name);
    }
    let mut folds = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(root.join("katlar.tsv")) {
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let mut p = line.split('\t');
            if let (Some(t), Some(f)) = (p.next(), p.next()) {
                folds.insert(t.to_string(), f.trim().to_string());
            }
        }
    }
    Ok(SetData {
        root: root.to_path_buf(),
        tracks,
        folds,
        marks,
        window: None,
    })
}

/// Zarflı adayın tahminleri: katlarla ayar (ya da dışarıdan verilen ayar). Dönen: tahminler ve ayar özeti.
fn envelope_candidate(
    set: &SetData,
    code: &str,
    external: Option<&Value>,
) -> Result<(Estimates, Value, Value), String> {
    let dir = set.root.join("aday").join(code).join("zarf");
    let mut envs = BTreeMap::new();
    for t in &set.tracks {
        envs.insert(t.clone(), read_envelope(&dir.join(format!("{t}.json")))?);
    }
    let mut estimates: Estimates = set
        .tracks
        .iter()
        .map(|t| (t.clone(), Marks::default()))
        .collect();
    let mut summary = json!({});
    let mut all_setting = json!({});
    for (class, name) in CLASSES.iter().enumerate() {
        let settings_for: Box<dyn Fn(&str) -> Setting> = if let Some(ext) = external {
            let s = Setting {
                delta: ext[code][*name]["delta"]
                    .as_f64()
                    .ok_or("dış ayar: delta yok")?,
                tau_ms: ext[code][*name]["tau_ms"]
                    .as_f64()
                    .ok_or("dış ayar: tau yok")?,
            };
            summary[*name] = json!({ "dis_ayar": { "delta": s.delta, "tau_ms": s.tau_ms } });
            Box::new(move |_| s)
        } else {
            // İki kat: A'da ayarla B'yi ölç, B'de ayarla A'yı ölç.
            let mut by_fold = BTreeMap::new();
            for fold in ["A", "B"] {
                let tuning: Vec<(&Envelope, &Marks)> = set
                    .tracks
                    .iter()
                    .filter(|t| set.folds.get(*t).is_some_and(|f| f != fold))
                    .map(|t| (&envs[t], &set.marks[t]))
                    .collect();
                if tuning.is_empty() {
                    return Err(format!(
                        "{code}: {fold} dışında ayar parçası yok (katlar.tsv?)"
                    ));
                }
                let (s, f) = tune(&tuning, class, set.window);
                summary[*name][format!("{fold}_icin")] =
                    json!({ "delta": s.delta, "tau_ms": s.tau_ms, "ayar_F": f });
                by_fold.insert(fold.to_string(), s);
            }
            // Bütün setle ayar (ENST'ye taşınır).
            let all: Vec<(&Envelope, &Marks)> = set
                .tracks
                .iter()
                .map(|t| (&envs[t], &set.marks[t]))
                .collect();
            let (s, f) = tune(&all, class, set.window);
            all_setting[*name] = json!({ "delta": s.delta, "tau_ms": s.tau_ms, "ayar_F": f });
            let folds = set.folds.clone();
            Box::new(move |t: &str| by_fold[folds.get(t).map(String::as_str).unwrap_or("A")])
        };
        for t in &set.tracks {
            let s = settings_for(t);
            let env = &envs[t];
            let frames = pick_onsets(&env.classes[class], s.delta);
            estimates.get_mut(t).ok_or("parça")?[class] = onset_times(env, &frames, s.tau_ms);
        }
    }
    Ok((estimates, summary, all_setting))
}

fn list_candidates(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join("aday");
    let mut codes: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    codes.sort();
    Ok(codes)
}

/// Tohumlu, tekrarlanabilir rastgele sayı (splitmix64).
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

/// Yüzdelik (doğrusal ara değer, numpy varsayılanı).
fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let pos = q * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64)
}

/// Holm–Bonferroni: her p için "reddedildi mi".
fn holm(p: &[f64], alpha: f64) -> Vec<bool> {
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let m = p.len();
    let mut reject = vec![false; m];
    for (rank, &i) in order.iter().enumerate() {
        if p[i] <= alpha / (m - rank) as f64 {
            reject[i] = true;
        } else {
            break;
        }
    }
    reject
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}

fn write_estimates(dir: &Path, estimates: &Estimates) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (track, marks) in estimates {
        let mut lines = Vec::new();
        for (class, times) in marks.iter().enumerate() {
            for t in times {
                lines.push((*t, CLASSES[class]));
            }
        }
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        let text: String = lines.iter().map(|(t, c)| format!("{t}\t{c}\n")).collect();
        let path = dir.join(format!("{track}.txt"));
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn evaluate_set(root: &Path, opts: &Options) -> Result<(), String> {
    let mut set = load_set(root)?;
    if set.tracks.is_empty() {
        return Err("ref/ boş".into());
    }
    let window = read_window(root)?;
    set.window = window;
    for marks in set.marks.values_mut() {
        for m in marks.iter_mut() {
            *m = clip_window(m, window);
        }
    }
    let baseline = opts.baseline.as_str();
    let external = match opts.tuning_source.as_deref() {
        Some(src) => {
            let path = src.join("ayar-tum.json");
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Some(serde_json::from_str::<Value>(&text).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    let codes = list_candidates(root)?;
    let mut all_estimates: BTreeMap<String, Estimates> = BTreeMap::new();
    let mut settings = json!({});
    let mut tuned_all = json!({});
    for code in &codes {
        let dir = root.join("aday").join(code);
        let estimates = if dir.join("zarf").is_dir() {
            let (est, summary, all) = envelope_candidate(&set, code, external.as_ref())?;
            settings[code] = summary;
            tuned_all[code] = all;
            write_estimates(&dir.join("tahmin"), &est)?;
            est
        } else if dir.join("vurus").is_dir() {
            let mut est = Estimates::new();
            for t in &set.tracks {
                est.insert(
                    t.clone(),
                    read_marks(&dir.join("vurus").join(format!("{t}.txt")))?,
                );
            }
            est
        } else {
            eprintln!("{code}: zarf/ ya da vurus/ yok, atlandı");
            continue;
        };
        let estimates = estimates
            .into_iter()
            .map(|(t, m)| (t, m.map(|times| clip_window(&times, window))))
            .collect();
        all_estimates.insert(code.clone(), estimates);
    }
    if external.is_none() {
        let path = root.join("ayar-tum.json");
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&tuned_all).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }

    // Parça başına sayımlar: [aday][sınıf][parça] (±50 ve ±30 ms).
    let n_tracks = set.tracks.len();
    let mut per: BTreeMap<String, [[Vec<Counts>; 3]; 2]> = BTreeMap::new();
    let mut offsets: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    for (code, est) in &all_estimates {
        let mut table: [[Vec<Counts>; 3]; 2] = Default::default();
        let mut off = [0.0; 3];
        for class in 0..3 {
            let mut diffs = Vec::new();
            for t in &set.tracks {
                let r = &set.marks[t][class];
                let e = &est[t][class];
                table[0][class].push(counts(r, e, WINDOW));
                table[1][class].push(counts(r, e, WINDOW_TIGHT));
                for (ri, ei) in match_pairs(r, e, WINDOW) {
                    diffs.push((e[ei] - r[ri]) * 1000.0);
                }
            }
            off[class] = median(&mut diffs);
        }
        per.insert(code.clone(), table);
        offsets.insert(code.clone(), off);
    }

    // Bootstrap: aynı yeniden örneklemeler bütün adaylarda (eşli).
    let mut rng = Rng(SEED);
    let samples: Vec<Vec<usize>> = (0..BOOTSTRAP)
        .map(|_| (0..n_tracks).map(|_| rng.below(n_tracks)).collect())
        .collect();
    let pooled = |c: &[Counts], idx: &[usize]| -> f64 {
        let mut total = Counts::default();
        for &i in idx {
            total.add(c[i]);
        }
        total.f()
    };
    let mut boot: BTreeMap<String, [Vec<f64>; 3]> = BTreeMap::new();
    for (code, table) in &per {
        let mut b: [Vec<f64>; 3] = Default::default();
        for class in 0..3 {
            b[class] = samples
                .iter()
                .map(|s| pooled(&table[0][class], s))
                .collect();
        }
        boot.insert(code.clone(), b);
    }

    let mut result = json!({ "parca": n_tracks, "adaylar": {}, "ayar": settings, "karsilastirma": [],
        "referans": baseline, "pencere": window.map(|(a, b)| vec![a, b]),
        "aile": opts.family.iter().map(|(c, k)| format!("{c}:{}", CLASSES[*k])).collect::<Vec<_>>() });
    println!("| Aday | Sınıf | F ±50 | %95 GA | P | R | F ±30 | parça ort. F | ort. fark (ms) |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for (code, table) in &per {
        for class in 0..3 {
            let mut total = Counts::default();
            let mut tight = Counts::default();
            for c in &table[0][class] {
                total.add(*c);
            }
            for c in &table[1][class] {
                tight.add(*c);
            }
            let mean_track =
                table[0][class].iter().map(|c| c.track_f()).sum::<f64>() / n_tracks as f64;
            let mut b = boot[code][class].clone();
            b.sort_by(f64::total_cmp);
            let (lo, hi) = (percentile(&b, 0.025), percentile(&b, 0.975));
            let off = offsets[code][class];
            println!(
                "| {code} | {} | {:.3} | {:.3}–{:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:+.1} |",
                CLASSES[class],
                total.f(),
                lo,
                hi,
                total.precision(),
                total.recall(),
                tight.f(),
                mean_track,
                off
            );
            result["adaylar"][code][CLASSES[class]] = json!({
                "F50": total.f(), "GA": [lo, hi], "P": total.precision(), "R": total.recall(),
                "TP": total.hits, "tahmin": total.estimates, "isaret": total.references,
                "F30": tight.f(), "parca_ort_F": mean_track, "ortanca_fark_ms": off,
                "parca": set.tracks.iter().zip(&table[0][class]).map(|(t, c)| json!({
                    "parca": t, "TP": c.hits, "tahmin": c.estimates, "isaret": c.references, "F": c.track_f()
                })).collect::<Vec<_>>(),
            });
        }
    }

    // Eşli karşılaştırmalar (tabana karşı); aile Holm ile.
    if boot.contains_key(baseline) {
        let mut rows = Vec::new();
        for code in boot.keys().filter(|c| c.as_str() != baseline) {
            for class in 0..3 {
                let base = &boot[baseline][class];
                let cand = &boot[code][class];
                let mut d: Vec<f64> = cand.iter().zip(base).map(|(a, b)| a - b).collect();
                let le = d.iter().filter(|&&x| x <= 0.0).count() as f64 / BOOTSTRAP as f64;
                let ge = d.iter().filter(|&&x| x >= 0.0).count() as f64 / BOOTSTRAP as f64;
                let p = (2.0 * le.min(ge)).clamp(1.0 / BOOTSTRAP as f64, 1.0);
                d.sort_by(f64::total_cmp);
                let point = {
                    let all: Vec<usize> = (0..n_tracks).collect();
                    pooled(&per[code][0][class], &all) - pooled(&per[baseline][0][class], &all)
                };
                rows.push((
                    code.clone(),
                    class,
                    point,
                    percentile(&d, 0.025),
                    percentile(&d, 0.975),
                    p,
                ));
            }
        }
        let family: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| opts.family.iter().any(|(c, k)| *c == r.0 && *k == r.1))
            .map(|(i, _)| i)
            .collect();
        let rejected = holm(
            &family.iter().map(|&i| rows[i].5).collect::<Vec<_>>(),
            ALPHA,
        );
        println!();
        println!("| Aday − {baseline} | Sınıf | ΔF ±50 | %95 GA | p | Holm (aile) |");
        println!("| --- | --- | --- | --- | --- | --- |");
        for (i, (code, class, point, lo, hi, p)) in rows.iter().enumerate() {
            let holm_text = match family.iter().position(|&j| j == i) {
                Some(k) if rejected[k] => "anlamlı",
                Some(_) => "anlamsız",
                None => "aile dışı",
            };
            println!(
                "| {code} | {} | {point:+.3} | {lo:+.3}–{hi:+.3} | {p:.4} | {holm_text} |",
                CLASSES[*class]
            );
            if let Some(list) = result["karsilastirma"].as_array_mut() {
                list.push(
                    json!({ "aday": code, "sinif": CLASSES[*class], "dF": point, "GA": [lo, hi],
                    "p": p, "holm": holm_text }),
                );
            }
        }
    }
    let path = root.join("sonuc.json");
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kare_duzeni_programinki() {
        // 44,1 kHz'te 60 kare/sn: 735 örnek; frame_end(k) = (k+1)·735.
        assert_eq!(frame_end(0, RATE), 735);
        assert_eq!(frame_end(59, RATE), 44_100);
        // 48 kHz'te 800.
        assert_eq!(frame_end(0, 48_000), 800);
    }

    #[test]
    fn bantlar_hpss_ile_ayni() {
        // hpss.rs testi: kick 2..=6, snare 7..=232, hi-hat 233..=558, kutu sayısı 559.
        let kick: Vec<usize> = (0..1025).filter(|&b| band_of(b) == Some(0)).collect();
        let snare: Vec<usize> = (0..1025).filter(|&b| band_of(b) == Some(1)).collect();
        let hat: Vec<usize> = (0..1025).filter(|&b| band_of(b) == Some(2)).collect();
        assert_eq!((kick[0], *kick.last().unwrap(), kick.len()), (2, 6, 5));
        assert_eq!(
            (snare[0], *snare.last().unwrap(), snare.len()),
            (7, 232, 226)
        );
        assert_eq!((hat[0], *hat.last().unwrap(), hat.len()), (233, 558, 326));
    }

    #[test]
    fn eslesme_birebir_ve_en_buyuk() {
        // İki uç dahil: tam 50 ms isabet.
        assert_eq!(match_count(&[1.0], &[1.05], 0.05), 1);
        assert_eq!(match_count(&[1.0], &[1.0501], 0.05), 0);
        // Her işaret en çok bir kez.
        assert_eq!(match_count(&[1.0], &[0.99, 1.01], 0.05), 1);
        // Açgözlü ilk eşleşme yanlış olurdu: tahmin 1,04 hem 1,0 hem 1,08'e; 1,10 yalnız 1,08'e.
        // En büyük eşleşme 2 (1,04↔1,0; 1,10↔1,08).
        assert_eq!(match_count(&[1.0, 1.08], &[1.04, 1.10], 0.05), 2);
        let c = counts(&[1.0, 2.0, 3.0], &[1.01, 2.5], 0.05);
        assert_eq!(
            c,
            Counts {
                hits: 1,
                estimates: 2,
                references: 3
            }
        );
        assert!((c.f() - 2.0 / 5.0).abs() < 1e-12);
        assert!((c.track_f() - 2.0 / 5.0).abs() < 1e-12);
        assert_eq!(counts(&[], &[1.0], 0.05).track_f(), 0.0);
    }

    #[test]
    fn secici_darbeleri_bulur() {
        // Her 30 karede bir sıçrayan enerji: vuruşlar tam o karelerde.
        let mut e = vec![1.0; 300];
        for k in (15..300).step_by(30) {
            e[k] = 100.0;
            if k + 1 < 300 {
                e[k + 1] = 50.0;
            }
        }
        let onsets = pick_onsets(&e, 0.5);
        assert_eq!(onsets, (15..300).step_by(30).collect::<Vec<_>>());
        // Düz zarfta vuruş yok; sessiz zarfta da.
        assert!(pick_onsets(&[1.0; 100], 0.05).is_empty());
        assert!(pick_onsets(&[0.0; 100], 0.05).is_empty());
        // Ölçekten bağımsız.
        let scaled: Vec<f64> = e.iter().map(|x| x * 1e6).collect();
        assert_eq!(pick_onsets(&scaled, 0.5), onsets);
    }

    #[test]
    fn secici_en_az_uc_kare_arali() {
        let mut e = vec![1.0; 60];
        e[20] = 100.0;
        e[21] = 1.0;
        e[22] = 100.0;
        let onsets = pick_onsets(&e, 0.1);
        assert_eq!(onsets, vec![20]);
    }

    #[test]
    fn holm_tanimdaki_gibi() {
        // m = 3: 0,01 ≤ 0,05/3 → red; 0,02 ≤ 0,05/2 → red; 0,04 ≤ 0,05 → red.
        assert_eq!(holm(&[0.04, 0.01, 0.02], 0.05), vec![true, true, true]);
        // 0,03 > 0,025 → dur.
        assert_eq!(holm(&[0.01, 0.03, 0.04], 0.05), vec![true, false, false]);
    }

    #[test]
    fn secenekler_ve_aile() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // Varsayılan: ilk karnenin düzeni (A1 tabanı, 4 aday × 3 sınıf).
        let d = parse_options(&[]).unwrap();
        assert_eq!(d.baseline, "A1");
        assert_eq!(d.family.len(), 12);
        assert!(d.tuning_source.is_none());
        let o = parse_options(&s(&[
            "--referans",
            "C2",
            "--aile",
            "F2:kick,C1:hihat",
            "--ayar-kaynagi",
            "/x",
        ]))
        .unwrap();
        assert_eq!(o.baseline, "C2");
        assert_eq!(o.family, vec![("F2".into(), 0), ("C1".into(), 2)]);
        assert_eq!(o.tuning_source, Some(PathBuf::from("/x")));
        assert!(parse_options(&s(&["--aile", "F2:tom"])).is_err());
        assert!(parse_options(&s(&["--aile", "F2"])).is_err());
        assert!(parse_options(&s(&["--referans"])).is_err());
        assert!(parse_options(&s(&["--bilinmeyen", "1"])).is_err());
    }

    #[test]
    fn pencere_yarim_acik() {
        let t = [0.4, 0.5, 30.0, 59.4999, 59.5, 60.0];
        assert_eq!(clip_window(&t, Some((0.5, 59.5))), vec![0.5, 30.0, 59.4999]);
        assert_eq!(clip_window(&t, None), t.to_vec());
    }

    #[test]
    fn yuzdelik_numpy_gibi() {
        let v = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(percentile(&v, 0.5), 2.5);
        assert_eq!(percentile(&v, 0.0), 1.0);
        assert_eq!(percentile(&v, 1.0), 4.0);
    }
}
