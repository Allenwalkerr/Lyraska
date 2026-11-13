//! timestretch 0.16.0'ı (perde korunur kipi) germe_cli.cpp ile aynı giriş/çıkış biçiminde çalıştırır.
//! `timestretch::render`'ın döngüsünün aynısı (aynı oturum, 1024 karelik bloklar), yalnızca her tur ölçülür.
//! Kullanım: germe_ts ayar T giris.f32 cikis.f32 [tekrar]   (ayar yok sayılır: "pitch")
use std::time::Instant;
use timestretch::{
    Parameters, PreparedSession, ProcessStatus, SessionConfig, SourceAccess, TempoRate,
};

const CH: usize = 2;
const SR: u32 = 44_100;

struct Sonuc {
    out: Vec<f32>,
    total: f64,
    worst_ms: f64,
    latency_ms: f64,
}

fn calistir(input: &[f32], t: f64) -> Result<Sonuc, String> {
    let frames = (input.len() / CH) as u64;
    let config = SessionConfig {
        source_sample_rate: SR,
        output_sample_rate: SR,
        channels: CH,
        source_frames: Some(frames),
        source_access: SourceAccess::Seekable,
        parameters: Parameters::keylock(TempoRate::new(t).map_err(|e| format!("{e:?}"))?),
        ..SessionConfig::default()
    };
    let mut session = PreparedSession::new(config)
        .map_err(|e| format!("{e:?}"))?
        .activate();
    let timing = session.timing();
    let latency_ms =
        1000.0 * timing.output_alignment_delay_frames as f64 / f64::from(SR);
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut block = vec![0.0f32; 1024 * CH];
    let (mut total, mut worst_ms) = (0.0f64, 0.0f64);
    while !session.finished() {
        let t0 = Instant::now();
        let progress = session.advance(32);
        match progress.status {
            ProcessStatus::Fault => return Err("fault".into()),
            ProcessStatus::NeedSource => {
                let request = session.source_request().ok_or("istek yok")?;
                let start = request.start_frame as usize * CH;
                let end = (start + request.frames * CH).min(input.len());
                if start == end {
                    session.finish_input().map_err(|e| format!("{e:?}"))?;
                } else {
                    session
                        .supply(request, &input[start..end])
                        .map_err(|e| format!("{e:?}"))?;
                }
            }
            _ => {}
        }
        let stamp = session.read_output(&mut block).map_err(|e| format!("{e:?}"))?;
        let d = t0.elapsed().as_secs_f64();
        total += d;
        worst_ms = worst_ms.max(d * 1000.0);
        out.extend_from_slice(&block[..stamp.frames * CH]);
        session
            .acknowledge(stamp.consumed(stamp.frames).map_err(|e| format!("{e:?}"))?)
            .map_err(|e| format!("{e:?}"))?;
    }
    eprintln!("ts: elde edilen oran {:?}", session.applied_parameters().achieved_stretch);
    Ok(Sonuc { out, total, worst_ms, latency_ms })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 {
        eprintln!("kullanim: germe_ts ayar T giris.f32 cikis.f32 [tekrar]");
        std::process::exit(2);
    }
    let t: f64 = a[2].parse().unwrap_or(1.0);
    let reps: usize = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    let bytes = std::fs::read(&a[3]).unwrap_or_default();
    let input: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let n = input.len() / CH;
    let hedef = (n as f64 / t).round() as usize;
    let mut best: Option<Sonuc> = None;
    let mut worsts = Vec::new();
    for _ in 0..reps {
        match calistir(&input, t) {
            Ok(s) => {
                worsts.push(s.worst_ms);
                if best.as_ref().is_none_or(|b| s.total < b.total) {
                    best = Some(s);
                }
            }
            Err(e) => {
                eprintln!("ts hata: {e}");
                std::process::exit(1);
            }
        }
    }
    let Some(best) = best else { std::process::exit(1) };
    worsts.sort_by(f64::total_cmp);
    let n_out = best.out.len() / CH;
    let mut yaz = vec![0.0f32; hedef * CH];
    let m = n_out.min(hedef) * CH;
    yaz[..m].copy_from_slice(&best.out[..m]);
    let raw: Vec<u8> = yaz.iter().flat_map(|v| v.to_le_bytes()).collect();
    if std::fs::write(&a[4], raw).is_err() {
        std::process::exit(5);
    }
    let ses = n as f64 / f64::from(SR);
    println!(
        "{{\"n_in\":{n},\"n_out\":{n_out},\"n_hedef\":{hedef},\"sure_s\":{:.6},\"ses_s\":{ses:.6},\"rtf\":{:.6},\"en_kotu_blok_ms\":{:.4},\"gecikme_ms\":{:.3},\"bellek_mb\":-1}}",
        best.total,
        best.total / ses,
        worsts[worsts.len() / 2],
        best.latency_ms
    );
}
