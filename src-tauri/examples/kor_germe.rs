//! P6 Test 1: Bungee ↔ Signalsmith kör tercih dosyaları (sahibinin bilgisayarında; ön kayıt
//! `docs/arastirma/p6-germe/ON-KAYIT.md` §7, sonuç belgesi `SONUC.md` "Test 1", DOGRULAMA H13).
//!
//! İki adım:
//!
//! ```text
//! cargo run --release --example kor_germe -- hazirla <10 şarkılık klasör> <çıkış klasörü> [tohum]
//! cargo run --release --example kor_germe -- degerlendir <çıkış klasörü>
//! ```
//!
//! `hazirla`: klasördeki 10 şarkının (alfabe sırası) ortasından 20 sn'lik parça alınır; her parça T = 0,96 ve 1,04'te
//! iki yöntemle gerilir: Bungee (programın kendi yolu, `audio::stretch`) ve Signalsmith Stretch (`signalsmith-stretch`
//! 0.1.3, varsayılan ayar; bulut ölçümünde 1.4.0 ile aynı çıktı). 20 çift gizli adlarla yazılır (`cift-01-1.wav`,
//! `cift-01-2.wav` …); çiftlerin sırası ve hangi yöntemin "1" olduğu tohumlu rastgele. İki dosyanın ses yüksekliği
//! eşitlenir (yüksek olan, alçak olanın bütünleşik LUFS'ine kısılır; tepe 1'i geçerse ikisi birlikte kısılır), iki ucu
//! 20 ms yumuşatılır. Anahtar `anahtar.json`'da (dinlerken açılmaz), cevap şablonu `cevaplar.txt`.
//!
//! `degerlendir`: `cevaplar.txt`'yi anahtarla puanlar. Karar kuralı ön kayıttaki gibi: bir yöntem 20'de 15 ve üstü
//! yeğlenirse "yeğleniyor" (tek yönlü binom, p ≈ 0,021); değilse "fark gösterilemedi" ve bulut ölçümünün seçimi
//! (Bungee) kalır.
//!
//! Ses dosyaları ve anahtar depoya girmez; depoya yalnızca sayılar (`kor-dinleme-sonuc.md`) girer.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lyraska_lib::audio::crossfade::synthetic::write_wav_f32;
use lyraska_lib::audio::decode::Decoder;
use lyraska_lib::audio::loudness::LoudnessMeter;
use lyraska_lib::audio::stretch;
use lyraska_lib::audio::Sample;

/// Ön kayıttaki şarkı sayısı.
const SONGS: usize = 10;
/// Ön kayıttaki tempo çarpanları (çıktı süresi = girdi / T).
const TEMPOS: [f64; 2] = [0.96, 1.04];
/// Parçanın uzunluğu (sn).
const EXCERPT_SECS: f64 = 20.0;
/// Uçlardaki yumuşatma (sn).
const FADE_SECS: f64 = 0.02;
/// "Yeğleniyor" eşiği (20 çiftte).
const PREFER_AT: usize = 15;
/// Desteklenen ses dosyası uzantıları.
const AUDIO_EXT: [&str; 10] = [
    "mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "wma", "aiff", "webm",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("hazirla") if args.len() == 3 || args.len() == 4 => {
            let seed = match args.get(3) {
                Some(s) => s.parse().map_err(|_| format!("tohum sayı olmalı: {s}")),
                None => Ok(time_seed()),
            };
            seed.and_then(|seed| prepare(Path::new(&args[1]), Path::new(&args[2]), seed))
        }
        Some("degerlendir") if args.len() == 2 => evaluate(Path::new(&args[1])),
        _ => Err(
            "Kullanım:\n  kor_germe hazirla <10 şarkılık klasör> <çıkış klasörü> [tohum]\n  \
                  kor_germe degerlendir <çıkış klasörü>"
                .to_string(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("HATA: {e}");
            ExitCode::FAILURE
        }
    }
}

fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(20_261_210, |d| d.as_nanos() as u64)
}

/// Bir çift: hangi şarkı, hangi tempo, "1" hangi yöntem.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    song: usize,
    tempo: usize,
    bungee_is_first: bool,
}

/// splitmix64: küçük, belirlenimci rastgele sayı üreteci (bağımlılıksız).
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

/// 10 şarkı × 2 tempo = 20 çift, sıra (Fisher–Yates) ve yer tohumlu rastgele.
fn pair_plan(seed: u64, songs: usize) -> Vec<Pair> {
    let mut rng = Rng(seed);
    let mut pairs: Vec<Pair> = (0..songs)
        .flat_map(|song| {
            (0..TEMPOS.len()).map(move |tempo| Pair {
                song,
                tempo,
                bungee_is_first: false,
            })
        })
        .collect();
    for i in (1..pairs.len()).rev() {
        let j = rng.below(i + 1);
        pairs.swap(i, j);
    }
    for pair in &mut pairs {
        pair.bungee_is_first = rng.below(2) == 0;
    }
    pairs
}

fn prepare(songs_dir: &Path, out_dir: &Path, seed: u64) -> Result<(), String> {
    let mut songs: Vec<PathBuf> = std::fs::read_dir(songs_dir)
        .map_err(|e| format!("{}: {e}", songs_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| AUDIO_EXT.contains(&e.to_lowercase().as_str()))
        })
        .collect();
    songs.sort();
    if songs.len() != SONGS {
        return Err(format!(
            "klasörde tam {SONGS} şarkı olmalı, {} bulundu ({})",
            songs.len(),
            songs_dir.display()
        ));
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    if out_dir.join("anahtar.json").exists() {
        return Err(format!(
            "{} içinde önceki bir test var; boş bir klasör verin",
            out_dir.display()
        ));
    }
    let pairs = pair_plan(seed, SONGS);
    let mut key = Vec::new();
    for (song_index, song) in songs.iter().enumerate() {
        let name = song
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        println!("{}/{SONGS}: {name}", song_index + 1);
        let (excerpt, rate) = read_excerpt(song)?;
        for (tempo_index, &tempo) in TEMPOS.iter().enumerate() {
            let bungee = stretch::stretch(&excerpt, rate, tempo)
                .map_err(|e| format!("{name}: Bungee: {e}"))?;
            let signalsmith = signalsmith_stretch(&excerpt, rate, tempo);
            let (bungee, signalsmith) = match_and_fade(bungee, signalsmith, rate);
            let (number, pair) = pairs
                .iter()
                .enumerate()
                .find(|(_, p)| p.song == song_index && p.tempo == tempo_index)
                .ok_or("çift planı eksik")?;
            let (first, second) = if pair.bungee_is_first {
                (&bungee, &signalsmith)
            } else {
                (&signalsmith, &bungee)
            };
            for (side, audio) in [(1, first), (2, second)] {
                let path = out_dir.join(format!("cift-{:02}-{side}.wav", number + 1));
                write_wav_f32(&path, rate, 2, &interleave(audio))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            key.push(serde_json::json!({
                "cift": number + 1,
                "sarki": name,
                "hiz": tempo,
                "bungee": if pair.bungee_is_first { 1 } else { 2 },
            }));
        }
    }
    key.sort_by_key(|k| k["cift"].as_u64());
    let key = serde_json::json!({ "tohum": seed, "ciftler": key });
    write_text(
        &out_dir.join("anahtar.json"),
        &serde_json::to_string_pretty(&key).map_err(|e| e.to_string())?,
    )?;
    write_text(&out_dir.join("cevaplar.txt"), &answer_template(pairs.len()))?;
    println!(
        "Bitti: {} çift. Dinleyip cevaplar.txt'yi doldurun (anahtar.json'u açmayın), sonra: \
         kor_germe degerlendir {}",
        pairs.len(),
        out_dir.display()
    );
    Ok(())
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Şarkının ortasından 20 sn, stereo (tek kanal ikiye açılır; ikiden çok kanal kabul edilmez), kendi örnekleme hızında.
fn read_excerpt(path: &Path) -> Result<(Vec<Vec<Sample>>, u32), String> {
    let name = path.display();
    let mut decoder = Decoder::open(path).map_err(|e| format!("{name}: {e}"))?;
    let info = decoder.info().clone();
    let channels = info.channels;
    if !(1..=2).contains(&channels) {
        return Err(format!(
            "{name}: yalnızca tek ya da iki kanallı şarkılar ({channels} kanal)"
        ));
    }
    let duration = info
        .duration_secs
        .ok_or_else(|| format!("{name}: şarkının süresi bilinmiyor"))?;
    if duration < EXCERPT_SECS + 2.0 {
        return Err(format!("{name}: şarkı 22 sn'den kısa"));
    }
    let rate = info.sample_rate;
    decoder
        .seek(duration / 2.0 - EXCERPT_SECS / 2.0)
        .map_err(|e| format!("{name}: {e}"))?;
    let frames = (EXCERPT_SECS * f64::from(rate)).round() as usize;
    let mut out = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    while out[0].len() < frames {
        let Some(chunk) = decoder.next_chunk().map_err(|e| format!("{name}: {e}"))? else {
            break;
        };
        for frame in chunk.chunks_exact(channels) {
            if out[0].len() == frames {
                break;
            }
            out[0].push(frame[0]);
            out[1].push(frame[channels - 1]);
        }
    }
    if out[0].len() < frames {
        return Err(format!("{name}: 20 sn okunamadı"));
    }
    Ok((out.into(), rate))
}

/// Signalsmith Stretch, varsayılan ayar; çıktı `round(n / speed)` kare, gecikmesi kütüphanece telafi edilmiş
/// (`exact`: bütün tampon bir kerede).
fn signalsmith_stretch(input: &[Vec<Sample>], rate: u32, speed: f64) -> Vec<Vec<Sample>> {
    let frames = input[0].len();
    let target = (frames as f64 / speed).round() as usize;
    let mut stretcher = signalsmith_stretch::Stretch::preset_default(2, rate);
    let interleaved: Vec<f32> = (0..frames)
        .flat_map(|f| input.iter().map(move |c| c[f] as f32))
        .collect();
    let mut out = vec![0f32; target * 2];
    stretcher.exact(&interleaved, &mut out);
    (0..2)
        .map(|c| {
            out.iter()
                .skip(c)
                .step_by(2)
                .map(|&v| Sample::from(v))
                .collect()
        })
        .collect()
}

fn integrated_lufs(audio: &[Vec<Sample>], rate: u32) -> Option<f64> {
    let mut meter = LoudnessMeter::new(rate, 2);
    for (&l, &r) in audio[0].iter().zip(&audio[1]) {
        meter.add(&[l, r]);
    }
    meter.finish().map(|l| l.integrated_lufs)
}

/// İki çıktının ses yüksekliğini eşitler (yüksek olan alçağa kısılır; tepe 1'i geçerse ikisi birlikte kısılır) ve iki
/// ucunu yumuşatır.
fn match_and_fade(
    mut a: Vec<Vec<Sample>>,
    mut b: Vec<Vec<Sample>>,
    rate: u32,
) -> (Vec<Vec<Sample>>, Vec<Vec<Sample>>) {
    let gains = match (integrated_lufs(&a, rate), integrated_lufs(&b, rate)) {
        (Some(la), Some(lb)) => equal_loudness_gains(la, lb),
        _ => (1.0, 1.0),
    };
    for (audio, gain) in [(&mut a, gains.0), (&mut b, gains.1)] {
        for channel in audio.iter_mut() {
            channel.iter_mut().for_each(|s| *s *= gain);
        }
    }
    let peak = a
        .iter()
        .chain(&b)
        .flat_map(|c| c.iter())
        .fold(0.0f64, |m, &s| m.max(s.abs()));
    let shared = if peak > 0.999 { 0.999 / peak } else { 1.0 };
    let fade = (FADE_SECS * f64::from(rate)).round() as usize;
    for audio in [&mut a, &mut b] {
        for channel in audio.iter_mut() {
            channel.iter_mut().for_each(|s| *s *= shared);
            apply_fade(channel, fade);
        }
    }
    (a, b)
}

/// Doğrusal kazançlar: yüksek olan, alçak olanın düzeyine iner; alçak olan değişmez.
fn equal_loudness_gains(lufs_a: f64, lufs_b: f64) -> (f64, f64) {
    let target = lufs_a.min(lufs_b);
    let gain = |l: f64| 10f64.powf((target - l) / 20.0);
    (gain(lufs_a), gain(lufs_b))
}

/// Yarım kosinüs giriş ve çıkış.
fn apply_fade(channel: &mut [Sample], fade: usize) {
    let n = channel.len();
    let fade = fade.min(n / 2);
    for i in 0..fade {
        let w = 0.5 - 0.5 * (std::f64::consts::PI * i as f64 / fade as f64).cos();
        channel[i] *= w;
        channel[n - 1 - i] *= w;
    }
}

fn interleave(audio: &[Vec<Sample>]) -> Vec<Sample> {
    (0..audio[0].len())
        .flat_map(|f| audio.iter().map(move |c| c[f]))
        .collect()
}

fn answer_template(pairs: usize) -> String {
    let mut text = String::from(
        "# Her çifti dinleyin; daha temiz (bozulması az) bulduğunuz dosyanın numarasını yazın: 1 ya da 2.\n\
         # Örnek: \"01: 2\" = cift-01-2.wav daha temiz. Ayırt edemezseniz yine de birini seçin.\n",
    );
    for i in 1..=pairs {
        let _ = writeln!(text, "{i:02}: ");
    }
    text
}

/// `cevaplar.txt`: "NN: 1|2" satırları; `#` ile başlayan satırlar yok sayılır. Her çift tam bir kez, eksiksiz.
fn parse_answers(text: &str, pairs: usize) -> Result<Vec<u8>, String> {
    let mut answers = vec![None; pairs];
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (number, answer) = line
            .split_once(':')
            .ok_or_else(|| format!("anlaşılmayan satır: \"{line}\""))?;
        let number: usize = number
            .trim()
            .parse()
            .map_err(|_| format!("çift numarası okunamadı: \"{line}\""))?;
        let slot = number
            .checked_sub(1)
            .and_then(|i| answers.get_mut(i))
            .ok_or_else(|| format!("böyle bir çift yok: \"{line}\""))?;
        let answer = match answer.trim() {
            "1" => 1,
            "2" => 2,
            "" => return Err(format!("{number:02}. çiftin cevabı boş")),
            other => {
                return Err(format!(
                    "{number:02}. çiftin cevabı 1 ya da 2 olmalı: \"{other}\""
                ))
            }
        };
        if slot.replace(answer).is_some() {
            return Err(format!("{number:02}. çift iki kez yazılmış"));
        }
    }
    answers
        .into_iter()
        .enumerate()
        .map(|(i, a)| a.ok_or_else(|| format!("{:02}. çiftin cevabı yok", i + 1)))
        .collect()
}

/// Tek yönlü binom kuyruğu: P(X ≥ k), X ~ B(n, 1/2).
fn binomial_tail(k: usize, n: usize) -> f64 {
    let mut total = 0.0;
    for i in k..=n {
        let mut c = 1.0;
        for j in 0..i {
            c = c * (n - j) as f64 / (j + 1) as f64;
        }
        total += c;
    }
    total / 2f64.powi(n as i32)
}

/// Ön kaydın kararı.
fn verdict(bungee: usize, total: usize) -> &'static str {
    let signalsmith = total - bungee;
    if bungee >= PREFER_AT {
        "Bungee yeğleniyor: programda Bungee kalır."
    } else if signalsmith >= PREFER_AT {
        "Signalsmith yeğleniyor: programa Signalsmith girer."
    } else {
        "Fark gösterilemedi (\"fark yok\" değil): bulut ölçümünün seçimi, Bungee, kalır."
    }
}

fn evaluate(out_dir: &Path) -> Result<(), String> {
    let key: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(out_dir.join("anahtar.json"))
            .map_err(|e| format!("anahtar.json: {e}"))?,
    )
    .map_err(|e| format!("anahtar.json: {e}"))?;
    let pairs = key["ciftler"].as_array().ok_or("anahtar.json bozuk")?;
    let answers = parse_answers(
        &std::fs::read_to_string(out_dir.join("cevaplar.txt"))
            .map_err(|e| format!("cevaplar.txt: {e}"))?,
        pairs.len(),
    )?;
    let mut by_tempo = [(0usize, 0usize); TEMPOS.len()];
    let mut bungee_total = 0;
    for (pair, &answer) in pairs.iter().zip(&answers) {
        let bungee_side = pair["bungee"].as_u64().ok_or("anahtar.json bozuk")?;
        let tempo = pair["hiz"].as_f64().ok_or("anahtar.json bozuk")?;
        let t = TEMPOS
            .iter()
            .position(|&x| (x - tempo).abs() < 1e-9)
            .ok_or("anahtar.json'da bilinmeyen hız")?;
        let chose_bungee = u64::from(answer) == bungee_side;
        by_tempo[t].1 += 1;
        if chose_bungee {
            by_tempo[t].0 += 1;
            bungee_total += 1;
        }
    }
    let n = answers.len();
    let signalsmith_total = n - bungee_total;
    println!(
        "Test 1, Bungee ↔ Signalsmith ({n} çift, tohum {})",
        key["tohum"]
    );
    println!(
        "- Bungee yeğlendi: {bungee_total}/{n} (tek yönlü p = {:.3})",
        binomial_tail(bungee_total, n)
    );
    println!(
        "- Signalsmith yeğlendi: {signalsmith_total}/{n} (tek yönlü p = {:.3})",
        binomial_tail(signalsmith_total, n)
    );
    for (t, (b, total)) in TEMPOS.iter().zip(by_tempo) {
        println!("- T = {t}: Bungee {b}/{total}");
    }
    println!(
        "Karar (eşik 20'de {PREFER_AT}): {}",
        verdict(bungee_total, n)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cift_plani_her_sarki_ve_tempoyu_bir_kez_icerir_ve_tohumla_ayni() {
        let plan = pair_plan(7, SONGS);
        assert_eq!(plan.len(), 20);
        for song in 0..SONGS {
            for tempo in 0..TEMPOS.len() {
                assert_eq!(
                    plan.iter()
                        .filter(|p| p.song == song && p.tempo == tempo)
                        .count(),
                    1
                );
            }
        }
        assert_eq!(plan, pair_plan(7, SONGS));
        assert_ne!(plan, pair_plan(8, SONGS));
        // Yer gerçekten karışık: Bungee hep "1" ya da hep "2" değil.
        let first = plan.iter().filter(|p| p.bungee_is_first).count();
        assert!((3..=17).contains(&first), "{first}");
    }

    #[test]
    fn cevaplar_okunur_ve_hatalar_yakalanir() {
        let mut text = answer_template(3);
        assert!(parse_answers(&text, 3).unwrap_err().contains("boş"));
        text = "# yorum\n01: 1\n02: 2\n 03 : 1 \n".into();
        assert_eq!(parse_answers(&text, 3).unwrap(), vec![1, 2, 1]);
        assert!(parse_answers("01: 1\n02: 2\n", 3)
            .unwrap_err()
            .contains("03"));
        assert!(parse_answers("01: 1\n01: 2\n02: 1\n03: 1\n", 3)
            .unwrap_err()
            .contains("iki kez"));
        assert!(parse_answers("01: 3\n", 1)
            .unwrap_err()
            .contains("1 ya da 2"));
        assert!(parse_answers("04: 1\n", 3).unwrap_err().contains("yok"));
    }

    #[test]
    fn binom_ve_karar_on_kayittaki_gibi() {
        assert!((binomial_tail(15, 20) - 0.020_694).abs() < 1e-6);
        assert!((binomial_tail(0, 20) - 1.0).abs() < 1e-12);
        assert!(verdict(15, 20).starts_with("Bungee"));
        assert!(verdict(5, 20).starts_with("Signalsmith"));
        assert!(verdict(14, 20).starts_with("Fark"));
        assert!(verdict(6, 20).starts_with("Fark"));
    }

    #[test]
    fn ses_yuksekligi_esitlemesi_yalnizca_kisar() {
        let (a, b) = equal_loudness_gains(-14.0, -20.0);
        assert!((20.0 * a.log10() + 6.0).abs() < 1e-9);
        assert!((b - 1.0).abs() < 1e-12);
    }

    #[test]
    fn iki_yontem_ayni_uzunlukta_cikti_verir_ve_esitlenir() {
        let rate = 44_100;
        let n = rate as usize * 2;
        let tone: Vec<Sample> = (0..n)
            .map(|i| 0.3 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / f64::from(rate)).sin())
            .collect();
        let input = vec![tone.clone(), tone];
        for speed in TEMPOS {
            let bungee = stretch::stretch(&input, rate, speed).unwrap();
            let signalsmith = signalsmith_stretch(&input, rate, speed);
            let target = (n as f64 / speed).round() as usize;
            assert_eq!(bungee[0].len(), target);
            assert_eq!(signalsmith[0].len(), target);
            let (b, s) = match_and_fade(bungee, signalsmith, rate);
            let (lb, ls) = (
                integrated_lufs(&b, rate).unwrap(),
                integrated_lufs(&s, rate).unwrap(),
            );
            assert!((lb - ls).abs() < 0.05, "{lb} {ls}");
            assert_eq!(b[0][0], 0.0);
            assert!(s[1][s[1].len() - 1].abs() < 1e-9);
        }
    }
}
