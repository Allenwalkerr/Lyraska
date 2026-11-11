//! Zaman germe adaylarının ölçümü (yol haritası P6 ön çalışması; araştırma aracı, programa girmez).
//!
//! Adaylar `[dev-dependencies]`'dedir (yalnızca bu örnek ve testler derler): `signalsmith-stretch`
//! (MIT, C++), `wsola` (MIT, saf Rust), `timestretch` (MIT, saf Rust; iki kısıt kipi). Varispeed
//! (Hermite yeniden örnekleme, perde oranla kayar) karşılaştırma tabanıdır. Girdi: projenin
//! sentetik şarkıları (`audio::crossfade::synthetic`), ölçüler `audio::crossfade::measure`.
//!
//! Ölçülenler (tempo `T`: 1,04 = %4 hızlı/kısa): vuruş zaman hatası (germe sonrası beklenen
//! `t/T` anlarına göre; sabit gecikme medyanı ayrı, kalan oynama `beat_offsets` ile), perde
//! sapması (sinüsün temel frekansı, sent), gecikme (sabit kayma, ms), işlemci (gerçek zamanın katı).
//! İşlemci sayısı bulut makinesindedir, sahibinin işlemcisinde DEĞİL.
//!
//! Kullanım (aday kütüphaneleri hızlı derlemek için yalnızca onlar optimize edilir):
//!
//! ```text
//! CARGO_PROFILE_DEV_PACKAGE_SIGNALSMITH_STRETCH_OPT_LEVEL=3 CARGO_PROFILE_DEV_PACKAGE_WSOLA_OPT_LEVEL=3 \
//! CARGO_PROFILE_DEV_PACKAGE_TIMESTRETCH_CORE_OPT_LEVEL=3 CARGO_PROFILE_DEV_PACKAGE_TIMESTRETCH_OPT_LEVEL=3 \
//! CARGO_PROFILE_DEV_PACKAGE_RUSTFFT_OPT_LEVEL=3 \
//! cargo run --example germe_olcum [vurus] [tik] [perde] [cpu]
//! ```

use std::f64::consts::PI;
use std::num::{NonZeroU16, NonZeroU32};
use std::time::Instant;

use lyraska_lib::audio::crossfade::measure::{beat_offsets, lag_frames, mono, sample_at};
use lyraska_lib::audio::crossfade::synthetic::SyntheticTrack;

const RATE: u32 = 44_100;
const TEMPOS: [f64; 7] = [0.94, 0.96, 0.98, 1.0, 1.02, 1.04, 1.06];

type Stretcher = fn(&[f32], u32, usize, f64) -> Vec<f32>;

fn signalsmith(input: &[f32], rate: u32, channels: usize, tempo: f64) -> Vec<f32> {
    let mut s = signalsmith_stretch::Stretch::preset_default(channels as u32, rate);
    let in_frames = input.len() / channels;
    let out_frames = (in_frames as f64 / tempo).round() as usize;
    let mut out = vec![0.0f32; out_frames * channels];
    // Akış gibi: 512 çıkış karesi için tempo kadar girdi (gerçek kullanımdaki gibi blok blok).
    let block = 512usize;
    let (mut in_pos, mut out_pos) = (0usize, 0usize);
    while out_pos < out_frames {
        let n_out = block.min(out_frames - out_pos);
        let target_in = (((out_pos + n_out) as f64) * tempo).round() as usize;
        let n_in = target_in.min(in_frames) - in_pos.min(in_frames);
        s.process(
            &input[in_pos * channels..(in_pos + n_in) * channels],
            &mut out[out_pos * channels..(out_pos + n_out) * channels],
        );
        in_pos += n_in;
        out_pos += n_out;
    }
    out
}

fn wsola_stretch(input: &[f32], rate: u32, channels: usize, tempo: f64) -> Vec<f32> {
    let (Some(r), Some(c)) = (NonZeroU32::new(rate), NonZeroU16::new(channels as u16)) else {
        return Vec::new();
    };
    wsola::stretch(input, r, c, tempo as f32).unwrap_or_default()
}

fn timestretch_with(
    input: &[f32],
    rate: u32,
    channels: usize,
    tempo: f64,
    constraint: timestretch::RatioConstraint,
) -> Vec<f32> {
    let Ok(t) = timestretch::TempoRate::new(tempo) else {
        return Vec::new();
    };
    let config = timestretch::SessionConfig {
        source_sample_rate: rate,
        output_sample_rate: rate,
        channels,
        parameters: timestretch::Parameters {
            tempo: t,
            constraint,
            ..timestretch::Parameters::default()
        },
        ..timestretch::SessionConfig::default()
    };
    match timestretch::render(input, config) {
        Ok(audio) => audio.samples,
        Err(e) => {
            eprintln!("timestretch hatası: {e:?}");
            Vec::new()
        }
    }
}

fn timestretch_keep_pitch(i: &[f32], r: u32, c: usize, t: f64) -> Vec<f32> {
    timestretch_with(i, r, c, t, timestretch::RatioConstraint::PreservePitch)
}

fn timestretch_keep_duration(i: &[f32], r: u32, c: usize, t: f64) -> Vec<f32> {
    timestretch_with(i, r, c, t, timestretch::RatioConstraint::PreserveDuration)
}

/// Karşılaştırma tabanı: Hermite yeniden örnekleme (çalma hızı `tempo`; perde `tempo` kadar kayar).
fn varispeed(input: &[f32], _rate: u32, channels: usize, tempo: f64) -> Vec<f32> {
    let wide: Vec<f64> = input.iter().map(|&v| f64::from(v)).collect();
    let frames = input.len() / channels;
    let out_frames = (frames as f64 / tempo).round() as usize;
    let lanes: Vec<Vec<f64>> = (0..channels)
        .map(|c| wide.iter().skip(c).step_by(channels).copied().collect())
        .collect();
    let mut out = Vec::with_capacity(out_frames * channels);
    for n in 0..out_frames {
        for lane in &lanes {
            out.push(sample_at(lane, n as f64 * tempo) as f32);
        }
    }
    out
}

fn candidates() -> Vec<(&'static str, Stretcher)> {
    vec![
        ("varispeed (taban)", varispeed),
        ("signalsmith", signalsmith),
        ("wsola", wsola_stretch),
        ("timestretch (perde korunur)", timestretch_keep_pitch),
        ("timestretch (süre korunur)", timestretch_keep_duration),
    ]
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[rank]
}

struct BeatResult {
    delay_ms: f64,
    jitter_p95_ms: f64,
    jitter_max_ms: f64,
    drift_ms_per_beat: f64,
    pairs: usize,
}

/// Vuruş zaman hatası. Her beklenen vuruş (`t/T`) çevresinde kick şablonuyla ilinti (FFT).
fn beat_error(
    beat_times: &[f64],
    template: &[f64],
    rate: f64,
    out_mono: &[f64],
    tempo: f64,
    envelope: bool,
) -> Option<BeatResult> {
    // Zarf kipi: dalga biçimi değil enerji hizalanır (faz vokoderi gürültü patlamasının fazını
    // değiştirir, ama patlamanın zamanını değiştirmemesi beklenir).
    let squared: Vec<f64>;
    let (template, out_mono) = if envelope {
        squared = template.iter().map(|v| v * v).collect();
        (&squared[..], out_mono)
    } else {
        (template, out_mono)
    };
    let envelope_out: Vec<f64>;
    let out_mono = if envelope {
        envelope_out = out_mono.iter().map(|v| v * v).collect();
        &envelope_out[..]
    } else {
        out_mono
    };
    let template_len = template.len();
    let pad = (0.12 * rate) as usize;
    let mut reference = vec![0.0; template_len + 2 * pad];
    reference[pad..pad + template_len].copy_from_slice(template);
    let mut expected = Vec::new();
    let mut measured = Vec::new();
    for &t in beat_times {
        let exp_out = t / tempo;
        let start = (exp_out * rate).round() as i64 - pad as i64;
        if start < 0 || (start as usize) + reference.len() > out_mono.len() {
            continue;
        }
        let window = &out_mono[start as usize..start as usize + reference.len()];
        let Some(lag) = lag_frames(window, &reference, pad) else {
            continue;
        };
        if lag.correlation < 0.3 {
            continue;
        }
        expected.push(exp_out);
        measured.push(exp_out + lag.frames / rate);
    }
    // Ilk ve son saniyeyi at (başlangıç/bitiş etkisi).
    let from = 1.0;
    let to = out_mono.len() as f64 / rate - 1.0;
    let offsets = beat_offsets(&expected, &measured, from, to)?;
    let mut signed: Vec<f64> = expected
        .iter()
        .zip(&measured)
        .filter(|(e, _)| (from..=to).contains(*e))
        .map(|(e, m)| (m - e) * 1000.0)
        .collect();
    signed.sort_by(f64::total_cmp);
    let delay = percentile(&signed, 0.5);
    let mut dev: Vec<f64> = signed.iter().map(|d| (d - delay).abs()).collect();
    dev.sort_by(f64::total_cmp);
    Some(BeatResult {
        delay_ms: delay,
        jitter_p95_ms: percentile(&dev, 0.95),
        jitter_max_ms: dev.last().copied().unwrap_or(f64::NAN),
        drift_ms_per_beat: offsets.drift_ms_per_beat,
        pairs: signed.len(),
    })
}

/// Sinüsün frekansı: orta %40'ta yükselen sıfır geçişleri (doğrusal ara değerle).
fn frequency_hz(x: &[f64], rate: f64) -> f64 {
    let (a, b) = (x.len() * 3 / 10, x.len() * 7 / 10);
    let mut crossings = Vec::new();
    for i in a..b {
        if x[i] < 0.0 && x[i + 1] >= 0.0 {
            crossings.push(i as f64 + (-x[i]) / (x[i + 1] - x[i]));
        }
    }
    if crossings.len() < 2 {
        return f64::NAN;
    }
    (crossings.len() - 1) as f64 * rate / (crossings[crossings.len() - 1] - crossings[0])
}

/// Kick şablonu (`synthetic.rs`'teki kick'in ilk 100 ms'si).
fn kick_template() -> Vec<f64> {
    (0..(0.1 * f64::from(RATE)) as usize)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            (2.0 * PI * 60.0 * t).sin() * (-t / 0.08).exp()
        })
        .collect()
}

/// Keskin vuruş: 3 ms'lik tohumlu geniş bantlı gürültü patlaması (hi-hat/snare ucu gibi).
fn click_burst() -> Vec<f64> {
    let mut state = 0x1234_5678_9ABC_DEF0_u64;
    (0..(0.003 * f64::from(RATE)) as usize)
        .map(|i| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let r = (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            r * (-(i as f64) / (0.0006 * f64::from(RATE))).exp()
        })
        .collect()
}

fn sine(hz: f64, secs: f64) -> Vec<f32> {
    (0..(secs * f64::from(RATE)) as usize)
        .map(|n| (0.5 * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

fn to_f32(samples: &[f64]) -> Vec<f32> {
    samples.iter().map(|&v| v as f32).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want = |name: &str| args.is_empty() || args.iter().any(|a| a == name);
    let tempos: Vec<f64> = TEMPOS.to_vec();
    let track = SyntheticTrack {
        sample_rate: RATE,
        channels: 1,
        seconds: 40.0,
        bpm: 124.0,
        first_beat_secs: 0.3,
        bass_hz: 55.0,
        bass_amp: 0.03,
        kick_amp: 0.3,
        noise_amp: 0.01,
        seed: 7,
    };
    let input = to_f32(&track.samples());

    if want("vurus") {
        println!(
            "## (a)+(c) Vuruş zaman hatası ve gecikme (sentetik, 124 BPM, 40 sn, mono 44,1 kHz)"
        );
        println!("aday | T | etkin T (girdi/çıktı uzunluğu) | gecikme ms (medyan) | oynama p95 ms | oynama maks ms | kayma ms/vuruş | çift");
        for (name, f) in candidates() {
            for &t in &tempos {
                let out = f(&input, RATE, 1, t);
                let out64: Vec<f64> = out.iter().map(|&v| f64::from(v)).collect();
                let effective = input.len() as f64 / out.len().max(1) as f64;
                match beat_error(
                    &track.beat_times(),
                    &kick_template(),
                    f64::from(RATE),
                    &out64,
                    t,
                    false,
                ) {
                    Some(r) => println!(
                        "{name} | {t:.2} | {effective:.4} | {:+.2} | {:.2} | {:.2} | {:+.3} | {}",
                        r.delay_ms, r.jitter_p95_ms, r.jitter_max_ms, r.drift_ms_per_beat, r.pairs
                    ),
                    None => println!("{name} | {t:.2} | ölçülemedi (çıktı {} örnek)", out.len()),
                }
            }
        }
    }
    if want("tik") {
        println!(
            "\n## (a2) Keskin vuruşla (3 ms gürültü patlaması; bas ve kick yok): zaman hatası"
        );
        println!("aday | T | gecikme ms (medyan) | oynama p95 ms | oynama maks ms | kayma ms/vuruş | çift");
        let silent = SyntheticTrack {
            kick_amp: 0.0,
            bass_amp: 0.0,
            ..track.clone()
        };
        let mut clicks = silent.samples();
        let burst = click_burst();
        for beat in silent.beat_frames() {
            for (i, b) in burst.iter().enumerate() {
                if let Some(v) = clicks.get_mut(beat + i) {
                    *v += 0.4 * b;
                }
            }
        }
        let clicks32 = to_f32(&clicks);
        for (name, f) in candidates() {
            for &t in &[0.96, 0.98, 1.02, 1.04] {
                let out = f(&clicks32, RATE, 1, t);
                let out64: Vec<f64> = out.iter().map(|&v| f64::from(v)).collect();
                match beat_error(
                    &track.beat_times(),
                    &burst,
                    f64::from(RATE),
                    &out64,
                    t,
                    true,
                ) {
                    Some(r) => println!(
                        "{name} | {t:.2} | {:+.2} | {:.2} | {:.2} | {:+.3} | {}",
                        r.delay_ms, r.jitter_p95_ms, r.jitter_max_ms, r.drift_ms_per_beat, r.pairs
                    ),
                    None => println!("{name} | {t:.2} | ölçülemedi"),
                }
            }
        }
    }
    if want("perde") {
        println!("\n## (b) Perde sapması (sent; + yukarı). Girdi sinüs 110 Hz ve 440 Hz, 20 sn");
        println!("aday | T | 110 Hz sapma | 440 Hz sapma | beklenen varispeed sapması");
        for (name, f) in candidates() {
            for &t in &[0.94, 0.98, 1.02, 1.04, 1.06] {
                let dev = |hz: f64| {
                    let out = f(&sine(hz, 20.0), RATE, 1, t);
                    let out64: Vec<f64> = out.iter().map(|&v| f64::from(v)).collect();
                    1200.0 * (frequency_hz(&out64, f64::from(RATE)) / hz).log2()
                };
                println!(
                    "{name} | {t:.2} | {:+.2} | {:+.2} | {:+.2}",
                    dev(110.0),
                    dev(440.0),
                    1200.0 * t.log2()
                );
            }
        }
    }
    if want("cpu") {
        println!("\n## (d) İşlemci: 60 sn stereo 48 kHz sentetik, 3 tekrarın en iyisi (gerçek zamanın katı)");
        println!("aday | T | süre sn | x gerçek zaman");
        let heavy = SyntheticTrack {
            sample_rate: 48_000,
            channels: 2,
            seconds: 60.0,
            ..track.clone()
        };
        let stereo = to_f32(&heavy.samples());
        for (name, f) in candidates() {
            for &t in &[0.96, 1.04] {
                let mut best = f64::INFINITY;
                for _ in 0..3 {
                    let start = Instant::now();
                    let out = f(&stereo, 48_000, 2, t);
                    best = best.min(start.elapsed().as_secs_f64());
                    std::hint::black_box(&out);
                }
                println!("{name} | {t:.2} | {best:.3} | {:.4}", best / 60.0);
            }
        }
    }
    // Ölçüm hattının kendisi doğru mu: tek kanala indirgeme ve varispeed'in vuruşları t/T'de mi?
    let _ = mono(&[0.0], 1);
    println!("\nSignalsmith bildirilen gecikme (44,1 kHz, 1 kanal):");
    let s = signalsmith_stretch::Stretch::preset_default(1, RATE);
    println!(
        "input_latency = {} örnek, output_latency = {} örnek",
        s.input_latency(),
        s.output_latency()
    );
}
