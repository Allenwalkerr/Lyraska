//! Davul paketinin eşdeğerlik ölçümü (araştırma aracı; ses ve model depoya girmez). Yöntem ve önceden yazılı kabul:
//! `docs/arastirma/davul-olcum/PAKET-ON-KAYIT.md`; sonuç `PAKET-SONUC.md`. Model dosyası `LYRASKA_DAVUL_PAKETI`
//! ortam değişkeninden (bilinen SHA-256'yla açılır).
//!
//! - `port <liste.tsv> <çıktı>` (P1, P1t): liste satırı `parça\tsinyal`; sinyal madmom'un `SignalProcessor`'ının verdiği
//!   tek kanallı dizi, ham `.s16` (int16) ya da `.f32` (float32, int16 ölçeğine ×32767). Her parça için
//!   `<parça>.ozellik.f32` (T × 84), `<parça>.etkinlik.f32` ve `<parça>.etkinlik-tam.f32` (T × 5; pencereli ve tek
//!   seferde), `<parça>.vurus.txt` ve `<parça>.vurus-tam.txt` (satır: `zaman\tkick|snare|hihat`).
//! - `urun <sesler.tsv> <çıktı>` (P2): satır `parça\tses`; programın yolu (`drums::analyze`), `<parça>.vurus.txt` ve
//!   `sure.jsonl` (ses süresi, duvar saati: çözme + özellik + ağ + tepe).
//! - `48k <sesler.tsv> <klasör>` (P3'ün hazırlığı): her sesi programın `Converter`'ıyla 48 kHz'e çevirip 32 bit float
//!   WAV yazar, yanına yeni `sesler.tsv`.

use lyraska_lib::analysis::drum_features::{DrumFeatures, DrumFrame, N_BANDS};
use lyraska_lib::analysis::drum_net::{self, DrumNet, MODEL_SHA256};
use lyraska_lib::analysis::drums::{self, DrumHit, DrumHits};
use lyraska_lib::audio::decode::Decoder;
use lyraska_lib::audio::resample::Converter;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("port") if args.len() == 3 => port(Path::new(&args[1]), Path::new(&args[2])),
        Some("urun") if args.len() == 3 => product(Path::new(&args[1]), Path::new(&args[2])),
        Some("48k") if args.len() == 3 => to_48k(Path::new(&args[1]), Path::new(&args[2])),
        _ => Err("kullanım: port <liste.tsv> <çıktı> | urun <sesler.tsv> <çıktı> | 48k <sesler.tsv> <klasör>".into()),
    };
    if let Err(e) = result {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

fn net() -> Result<DrumNet, String> {
    let path = std::env::var("LYRASKA_DAVUL_PAKETI")
        .map_err(|_| "LYRASKA_DAVUL_PAKETI yok".to_string())?;
    DrumNet::open(Path::new(&path), MODEL_SHA256).map_err(|e| e.to_string())
}

fn list(path: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(id, p)| (id.to_string(), PathBuf::from(p)))
        .collect())
}

fn write_f32(path: &Path, values: impl Iterator<Item = f32>) -> Result<(), String> {
    let bytes: Vec<u8> = values.flat_map(f32::to_le_bytes).collect();
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_hits(path: &Path, hits: &DrumHits) -> Result<(), String> {
    let mut lines: Vec<(u32, &str)> = Vec::new();
    for (name, class) in [
        ("kick", &hits.kick),
        ("snare", &hits.snare),
        ("hihat", &hits.hihat),
    ] {
        lines.extend(class.iter().map(|h: &DrumHit| (h.frame, name)));
    }
    lines.sort();
    let text: String = lines
        .iter()
        .map(|(f, c)| format!("{}\t{c}\n", f64::from(*f) / 100.0))
        .collect();
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn port(list_path: &Path, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let net = net()?;
    for (id, signal) in list(list_path)? {
        let bytes = std::fs::read(&signal).map_err(|e| format!("{}: {e}", signal.display()))?;
        let mut features = DrumFeatures::new(usize::MAX);
        match signal.extension().and_then(|e| e.to_str()) {
            Some("s16") => {
                for b in bytes.chunks_exact(2) {
                    features.add_i16(i16::from_le_bytes([b[0], b[1]]));
                }
            }
            Some("f32") => {
                for b in bytes.chunks_exact(4) {
                    features
                        .add_raw(f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])) * 32767.0);
                }
            }
            _ => return Err(format!("{}: .s16 ya da .f32 değil", signal.display())),
        }
        let frames: Vec<DrumFrame> = features.finish().unwrap_or_default();
        write_f32(
            &out.join(format!("{id}.ozellik.f32")),
            frames.iter().flatten().copied(),
        )?;
        let windowed = net
            .activations_with(&frames, drum_net::WINDOW, drum_net::WARMUP)
            .map_err(|e| e.to_string())?;
        let whole = net
            .activations_with(&frames, frames.len().max(1), 0)
            .map_err(|e| e.to_string())?;
        write_f32(
            &out.join(format!("{id}.etkinlik.f32")),
            windowed.iter().flatten().copied(),
        )?;
        write_f32(
            &out.join(format!("{id}.etkinlik-tam.f32")),
            whole.iter().flatten().copied(),
        )?;
        write_hits(
            &out.join(format!("{id}.vurus.txt")),
            &drums::hits_from(&windowed),
        )?;
        write_hits(
            &out.join(format!("{id}.vurus-tam.txt")),
            &drums::hits_from(&whole),
        )?;
        println!("{id}: {} kare", frames.len());
        debug_assert_eq!(frames.first().map_or(N_BANDS, |f| f.len()), N_BANDS);
    }
    Ok(())
}

fn product(list_path: &Path, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let net = net()?;
    let mut times = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out.join("sure.jsonl"))
        .map_err(|e| e.to_string())?;
    for (id, audio) in list(list_path)? {
        let started = Instant::now();
        let mut decoder = Decoder::open(&audio).map_err(|e| format!("{}: {e}", audio.display()))?;
        let secs = decoder.info().duration_secs.unwrap_or(0.0);
        let mut go = || true;
        let drums::DrumResult::Done(drums::Status::Done, hits) =
            drums::analyze(&mut decoder, &net, &mut go)
        else {
            return Err(format!("{id}: ağ cevap vermedi ya da çözülemedi"));
        };
        let wall = started.elapsed().as_secs_f64();
        write_hits(&out.join(format!("{id}.vurus.txt")), &hits)?;
        writeln!(
            times,
            "{{\"parca\": \"{id}\", \"ses\": {secs}, \"duvar\": {wall}}}"
        )
        .map_err(|e| e.to_string())?;
        println!("{id}: {secs:.1} sn ses, {wall:.2} sn");
    }
    Ok(())
}

/// 32 bit float WAV (WAVE_FORMAT_IEEE_FLOAT).
fn write_float_wav(path: &Path, rate: u32, channels: u16, samples: &[f32]) -> Result<(), String> {
    let data = (samples.len() * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(channels) * 4).to_le_bytes());
    out.extend_from_slice(&(channels * 4).to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

fn to_48k(list_path: &Path, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tsv = String::new();
    for (id, audio) in list(list_path)? {
        let mut decoder = Decoder::open(&audio).map_err(|e| format!("{}: {e}", audio.display()))?;
        let info = decoder.info().clone();
        let channels = info.channels.max(1);
        let mut converter = Converter::new(info.sample_rate, channels, 48_000, channels)
            .map_err(|e| e.to_string())?;
        let mut out: Vec<f32> = Vec::new();
        while let Some(chunk) = decoder.next_chunk().map_err(|e| e.to_string())? {
            out.extend(
                converter
                    .process(chunk)
                    .map_err(|e| e.to_string())?
                    .iter()
                    .map(|&v| v as f32),
            );
        }
        out.extend(
            converter
                .finish()
                .map_err(|e| e.to_string())?
                .iter()
                .map(|&v| v as f32),
        );
        let target = dir.join(format!("{id}.wav"));
        write_float_wav(&target, 48_000, channels as u16, &out)?;
        tsv.push_str(&format!("{id}\t{}\n", target.display()));
    }
    std::fs::write(dir.join("sesler.tsv"), tsv).map_err(|e| e.to_string())
}
