//! Akıllı geçişin ölçümü (yol haritası P2, M2 ölçütleri; araştırma aracı, ses depoya girmez).
//!
//! İki şarkı ve bir geçiş planı alır; geçişi oynatıcının gerçek yolundan (çözme, dönüştürücü,
//! akıllı geçiş, ses çıkışının işleyicisi; aygıtsız) çalar ve şunları ölçer: örtüşmedeki vuruş
//! farkı, bas çakışması (20–120 Hz), kısa süreli ses yüksekliği sıçraması, gerçek tepe, tık;
//! ayrıca analizin zaman tabanı ile çalmanın zaman tabanı arasındaki farkı. Sonuç JSON'dur ve
//! yalnızca sayılar içerir. Ölçütler ve eşikler: `docs/dj/OLCUM-PROTOKOLU.md`.
//!
//! Kullanım:
//!
//! ```text
//! cargo run --release --example gecis_olcum -- <giden> <gelen> [seçenekler]
//! cargo run --release --example gecis_olcum -- --sentetik [seçenekler]
//! ```
//!
//! Seçenekler:
//! - `--sure <sn>`: geçişin uzunluğu (1–10; varsayılan 10) ya da `--plan <plan.json>`
//!   (`{"lengthSecs": 10}`; planlı geçiş için `cueOutSecs`, `cueInSecs`, `overlapSecs`, `varispeed`; stil
//!   `"style": "bassSwap"` planlı geçişi bas takasıyla (P5), varsayılan `"equalPower"` düz eşit güçle ölçer)
//! - `--planli`: planı planlayıcı yapar (iki şarkının analizinden; `Safe` ise `--sure` uzunluğunda
//!   düz geçiş); `Aligned` planı oynatıcının yaptığı gibi bas takasıyla ölçer. Plan (noktalar, örtüşme, hız,
//!   gerekçe) raporun `plan` alanındadır
//! - `--germe`: gelen şarkının hızı varispeed yerine zaman germeyle (P6; planda `"tempo": "stretch"`)
//! - `--aygit <Hz>` (48000), `--esitleme acik|kapali` (açık), `--once <sn>`, `--sonra <sn>` (5; ikisi de
//!   en az 3,5)
//! - `--vuruslar-giden <json>`, `--vuruslar-gelen <json>`: bilinen vuruşlar (saniye dizisi)
//! - `--kaynak-giden <dosya>`, `--kaynak-gelen <dosya>`: sıkıştırılmış dosyanın kayıpsız aslı
//!   (kodlayıcı ön boşluğu denetimi)
//! - `--cikti <json>`: raporun yazılacağı dosya (yoksa ekrana)
//! - `--sentetik`: vuruşları bilinen sentetik çift (`audio::crossfade::synthetic::pair`);
//!   `--sentetik-sn <sn>` (30), `--sentetik-bpm <giden,gelen>` (120,124)
//!
//! `LYRASKA_RITIM_MODELI` bir model dosyasını gösterirse vuruşlar ritim modeliyle bulunur
//! (programdaki gibi).

use lyraska_lib::analysis::rhythm_net::{RhythmNet, MODEL_SHA256};
use lyraska_lib::analysis::spectrogram::NetRun;
use lyraska_lib::audio::crossfade::bench::{
    analyze_song, measure_transition, MeasureOptions, Side, TransitionPlan, TransitionStyle,
};
use lyraska_lib::audio::crossfade::synthetic::pair;
use lyraska_lib::audio::crossfade::TempoMatch;
use lyraska_lib::audio::transition_plan::{plan_transition, PlanConfig};
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let number = |name: &str| value(name).and_then(|v| v.replace(',', ".").parse::<f64>().ok());
    let fail = |message: String| -> ! {
        eprintln!("{message}");
        std::process::exit(2);
    };
    let plan = match value("--plan") {
        Some(path) => std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<TransitionPlan>(&text).ok())
            .unwrap_or_else(|| fail(format!("plan okunamadı: {path}"))),
        None => TransitionPlan {
            length_secs: number("--sure").unwrap_or(10.0) as u8,
            style: TransitionStyle::EqualPower,
            cue_out_secs: None,
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        },
    };
    let mut options = MeasureOptions::default();
    if let Some(rate) = number("--aygit") {
        options.device_rate = rate as u32;
    }
    if let Some(on) = value("--esitleme") {
        options.normalize = on != "kapali";
    }
    options.pre_roll_secs = number("--once").unwrap_or(options.pre_roll_secs);
    options.post_roll_secs = number("--sonra").unwrap_or(options.post_roll_secs);

    let work_dir = std::env::temp_dir().join(format!("lyraska-gecis-olcum-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&work_dir) {
        fail(format!("geçici klasör açılamadı: {e}"));
    }
    let (mut outgoing, mut incoming) = if args.iter().any(|a| a == "--sentetik") {
        let seconds = number("--sentetik-sn").unwrap_or(30.0);
        let (mut a, mut b) = pair(seconds);
        if let Some(bpm) = value("--sentetik-bpm") {
            let parts: Vec<f64> = bpm.split(',').filter_map(|p| p.parse().ok()).collect();
            if let [x, y] = parts[..] {
                a.bpm = x;
                b.bpm = y;
            }
        }
        // `--sentetik-yaz <klasör>`: çifti ve bilinen vuruşları yazıp çıkar (ör. ffmpeg ile
        // sıkıştırıp `--kaynak-*` ile kodlayıcı ön boşluğunu ölçmek için).
        let target = value("--sentetik-yaz").map(PathBuf::from);
        let dir = target.clone().unwrap_or_else(|| work_dir.clone());
        let (pa, pb) = (dir.join("giden.wav"), dir.join("gelen.wav"));
        let beats = |t: &lyraska_lib::audio::crossfade::synthetic::SyntheticTrack, name: &str| {
            let json = serde_json::to_string(&t.beat_times()).unwrap_or_default();
            std::fs::write(dir.join(name), json)
        };
        let written = std::fs::create_dir_all(&dir)
            .and(a.write_wav(&pa))
            .and(b.write_wav(&pb))
            .and(beats(&a, "giden-vuruslar.json"))
            .and(beats(&b, "gelen-vuruslar.json"));
        if written.is_err() {
            fail("sentetik çift yazılamadı".to_owned());
        }
        if target.is_some() {
            eprintln!("sentetik çift yazıldı: {}", dir.display());
            std::fs::remove_dir_all(&work_dir).ok();
            return;
        }
        eprintln!(
            "sentetik çift: giden {} Hz {} kanal {} BPM, gelen {} Hz {} kanal {} BPM, {seconds} sn",
            a.sample_rate, a.channels, a.bpm, b.sample_rate, b.channels, b.bpm
        );
        let side = |path, beats| Side {
            path,
            known_beats: Some(beats),
            ..Side::default()
        };
        (side(pa, a.beat_times()), side(pb, b.beat_times()))
    } else {
        let files: Vec<&String> = args
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                !a.starts_with("--")
                    && (*i == 0 || !args[*i - 1].starts_with("--") || args[*i - 1] == "--sentetik")
            })
            .map(|(_, a)| a)
            .collect();
        let [first, second] = files[..] else {
            fail("kullanım: gecis_olcum <giden> <gelen> [seçenekler] | --sentetik".to_owned());
        };
        let side = |path: &String, beats: &str, reference: &str| Side {
            path: PathBuf::from(path),
            known_beats: value(beats).map(|p| read_beats(Path::new(&p))),
            reference: value(reference).map(PathBuf::from),
            ..Side::default()
        };
        (
            side(first, "--vuruslar-giden", "--kaynak-giden"),
            side(second, "--vuruslar-gelen", "--kaynak-gelen"),
        )
    };

    let net = std::env::var_os("LYRASKA_RITIM_MODELI").map(|path| {
        RhythmNet::open(Path::new(&path), MODEL_SHA256)
            .unwrap_or_else(|e| fail(format!("ritim modeli açılamadı: {e}")))
    });
    for side in [&mut outgoing, &mut incoming] {
        let run = net.as_ref().map(|net| NetRun { net, threads: 4 });
        match analyze_song(&side.path, run) {
            Ok(analysis) => {
                side.analysis_beats = analysis.beats;
                side.analysis_bpm = analysis.bpm;
                side.loudness = analysis.loudness;
                side.plan_input = analysis.plan_input;
            }
            Err(e) => fail(format!("{}: analiz edilemedi: {e}", side.path.display())),
        }
    }
    let mut plan = if args.iter().any(|a| a == "--planli") {
        match (&outgoing.plan_input, &incoming.plan_input) {
            (Some(out), Some(inc)) => {
                let planned = plan_transition(out, inc, PlanConfig::default());
                eprintln!("planlayıcı: {:?} · {}", planned.style, planned.reason);
                TransitionPlan::from_planner(&planned, plan.length_secs)
            }
            _ => fail("--planli: şarkı haritası ya da ızgara çıkarılamadı".to_owned()),
        }
    } else {
        plan
    };
    if args.iter().any(|a| a == "--germe") {
        plan.tempo = TempoMatch::Stretch;
    }
    let report = measure_transition(&outgoing, &incoming, &plan, &options, &work_dir)
        .unwrap_or_else(|e| fail(format!("ölçülemedi: {e}")));
    std::fs::remove_dir_all(&work_dir).ok();
    let json = serde_json::to_string_pretty(&report).unwrap_or_default();
    match value("--cikti") {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, &json) {
                fail(format!("rapor yazılamadı: {e}"));
            }
        }
        None => println!("{json}"),
    }
    let verdict = &report.verdict;
    let mark = |ok: Option<bool>| match ok {
        Some(true) => "geçti",
        Some(false) => "KALDI",
        None => "ölçülemedi",
    };
    for warning in &report.warnings {
        eprintln!("UYARI: {warning}");
    }
    eprintln!(
        "M2: vuruş %95 {} · bas {} · yükseklik {} · tepe {} · tık {}",
        mark(verdict.beat_p95),
        mark(verdict.bass),
        mark(verdict.loudness),
        mark(verdict.true_peak),
        mark(verdict.click)
    );
}

/// Bilinen vuruşlar: saniye dizisi (`[0.5, 1.0, …]`) ya da `{"beats": [...]}`.
fn read_beats(path: &Path) -> Vec<f64> {
    let value: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let list = value.get("beats").cloned().unwrap_or(value);
    serde_json::from_value(list).unwrap_or_default()
}
