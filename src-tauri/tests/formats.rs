//! Gerçek kodeklerle (MP3, AAC/M4A, OGG Vorbis, FLAC, Opus) çözme ve sarma testleri.
//!
//! Test dosyaları arka arkaya üç ton içerir: 0–1 sn 440 Hz, 1–2 sn 880 Hz,
//! 2–3 sn 1760 Hz. Sarmadan sonra duyulan tonun frekansı, doğru yere gidilip
//! gidilmediğini gösterir. Ayrıntı: `tests/data/README.md`.

// Deneme kodu: beklenmeyen bir hata denemeyi hemen durdurmalı.
#![allow(clippy::unwrap_used, reason = "test: başarısızlık testi düşürür")]

use std::path::PathBuf;

use lyraska_lib::audio::decode::Decoder;

const FORMATS: &[&str] = &["mp3", "m4a", "ogg", "flac"];
const RATE: f64 = 22_050.0;
/// Opus her zaman 48 kHz çözülür; Ogg (`.opus`) ve WebM kapları.
const OPUS_FORMATS: &[&str] = &["opus", "webm"];
const OPUS_RATE: f64 = 48_000.0;

fn fixture(ext: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(format!("uc-uc-ton.{ext}"))
}

/// Sonraki `seconds` saniyelik sesi (mono) çözer.
fn read_seconds(decoder: &mut Decoder, seconds: f64) -> Vec<f64> {
    read_seconds_at(decoder, seconds, RATE)
}

fn read_seconds_at(decoder: &mut Decoder, seconds: f64, rate: f64) -> Vec<f64> {
    let wanted = (seconds * rate) as usize;
    let mut samples = Vec::with_capacity(wanted);
    while samples.len() < wanted {
        match decoder.next_chunk().unwrap() {
            Some(chunk) => samples.extend_from_slice(chunk),
            None => break,
        }
    }
    samples.truncate(wanted);
    samples
}

/// Sıfırdan geçiş sayısından baskın frekansı kestirir.
fn dominant_frequency(samples: &[f64]) -> f64 {
    dominant_frequency_at(samples, RATE)
}

fn dominant_frequency_at(samples: &[f64], rate: f64) -> f64 {
    let crossings = samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    crossings as f64 / 2.0 / (samples.len() as f64 / rate)
}

/// Çözülen sesin, t = 0'da sıfır fazlı `freq` Hz sinüsle normalleştirilmiş ilintisi (−1..1):
/// genlikten bağımsız, zaman kaymasına duyarlı hizalama ölçüsü.
fn alignment(samples: &[f64], freq: f64) -> f64 {
    alignment_at(samples, freq, RATE)
}

fn alignment_at(samples: &[f64], freq: f64, rate: f64) -> f64 {
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (n, &x) in samples.iter().enumerate() {
        let y = (2.0 * std::f64::consts::PI * freq * n as f64 / rate).sin();
        xy += x * y;
        xx += x * x;
        yy += y * y;
    }
    xy / (xx * yy).sqrt()
}

fn assert_near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() / expected < 0.06,
        "{what}: {actual:.1} Hz, beklenen {expected} Hz"
    );
}

#[test]
fn her_bicim_acilir_ve_bilgileri_dogru() {
    for ext in FORMATS {
        let decoder = Decoder::open(&fixture(ext)).unwrap_or_else(|e| panic!("{ext}: {e}"));
        let info = decoder.info();
        assert_eq!(info.sample_rate, 22_050, "{ext}");
        assert_eq!(info.channels, 1, "{ext}");
        let duration = info
            .duration_secs
            .unwrap_or_else(|| panic!("{ext}: süre bilinmiyor"));
        assert!((duration - 3.0).abs() < 0.08, "{ext}: süre {duration}");
        assert_eq!(info.title.as_deref(), Some("Üç Ton"), "{ext}: başlık");
        assert_eq!(
            info.artist.as_deref(),
            Some("Lyraska Test"),
            "{ext}: sanatçı"
        );
        assert_eq!(info.album.as_deref(), Some("Deneme Albümü"), "{ext}: albüm");
        assert_eq!(
            info.album_artist.as_deref(),
            Some("Lyraska"),
            "{ext}: albüm sanatçısı"
        );
        assert_eq!(info.track_number, Some(3), "{ext}: parça no");
        assert_eq!(info.disc_number, Some(1), "{ext}: disk no");
    }
}

#[test]
fn her_bicim_bastan_sona_cozulur() {
    for ext in FORMATS {
        let mut decoder = Decoder::open(&fixture(ext)).unwrap();
        let samples = read_seconds(&mut decoder, 10.0);
        let seconds = samples.len() as f64 / RATE;
        assert!((seconds - 3.0).abs() < 0.08, "{ext}: {seconds} sn çözüldü");
        // Ortadaki ton: 1,2–1,8 sn arası 880 Hz.
        let middle = &samples[(1.2 * RATE) as usize..(1.8 * RATE) as usize];
        assert_near(dominant_frequency(middle), 880.0, ext);
    }
}

#[test]
fn her_bicimde_sarma_dogru_yere_gider() {
    for ext in FORMATS {
        let mut decoder = Decoder::open(&fixture(ext)).unwrap();

        // İleri: 2,2 sn → 1760 Hz bölümü
        decoder.seek(2.2).unwrap();
        let after = read_seconds(&mut decoder, 0.5);
        assert_near(dominant_frequency(&after), 1760.0, &format!("{ext} 2,2 sn"));

        // Geri: 0,2 sn → 440 Hz bölümü
        decoder.seek(0.2).unwrap();
        let after = read_seconds(&mut decoder, 0.5);
        assert_near(dominant_frequency(&after), 440.0, &format!("{ext} 0,2 sn"));

        // Bölüm sınırının hemen sonrası: 1,05 sn'den itibaren 880 Hz duyulmalı;
        // kaba bir sarma 440 Hz bölümüne düşerdi.
        decoder.seek(1.05).unwrap();
        let after = read_seconds(&mut decoder, 0.4);
        assert_near(dominant_frequency(&after), 880.0, &format!("{ext} 1,05 sn"));
    }
}

#[test]
fn bosluksuz_calma_icin_dolgu_atilir() {
    // Her dosyada tam 3 saniye (66 150 örnek) ses var. Kodlayıcının başa ve sona
    // eklediği dolgu atılmazsa ard arda çalınan şarkılar arasında boşluk duyulur.
    for ext in FORMATS {
        let mut decoder = Decoder::open(&fixture(ext)).unwrap();
        let mut samples = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            samples.extend_from_slice(chunk);
        }
        // Her biçimde tam 66 150 örnek: ne baştan ne sondan dolgu kalır, örnek de kaybolmaz.
        // (Eskiden MP3'e 64 örnek tolerans vardı; o tolerans baştan atılan 47 örneği gizliyordu.)
        assert_eq!(samples.len(), 66_150, "{ext}: örnek sayısı");
        // Ses ilk örneklerden başlar: baştaki sessizlik (dolgu) yok.
        let first_loud = samples.iter().position(|s| s.abs() > 0.05).unwrap();
        assert!(first_loud < 20, "{ext}: ses {first_loud}. örnekte başlıyor");
        // Hizalama: çözülen ses, kaynağın t = 0'da sıfır fazla başlayan 440 Hz sinüsüyle örnek
        // örnek örtüşür (ilinti ≈ 1). 47 örneklik kayma 440 Hz'te 0,84 radyan faz farkı eder;
        // ilinti 0,92'ye düşer ve bu ölçüden kaçmaz.
        let corr = alignment(&samples[..2000], 440.0);
        assert!(
            corr > 0.98,
            "{ext}: ilk 2000 örnek kaynakla hizalı değil (ilinti {corr:.3})"
        );
        let duration = decoder.info().duration_secs.unwrap();
        assert!(
            (duration - 3.0).abs() < 1e-9 || *ext == "ogg",
            "{ext}: süre {duration}"
        );
    }
}

#[test]
fn opus_acilir_ve_bilgileri_dogru() {
    for ext in OPUS_FORMATS {
        let decoder = Decoder::open(&fixture(ext)).unwrap_or_else(|e| panic!("{ext}: {e}"));
        let info = decoder.info();
        assert_eq!(info.codec, "opus", "{ext}");
        assert_eq!(info.sample_rate, 48_000, "{ext}");
        assert_eq!(info.channels, 1, "{ext}");
        // WebM süreyi bildirmez; paketlerden hesaplanır (milisaniye çözünürlüğünde).
        let duration = info
            .duration_secs
            .unwrap_or_else(|| panic!("{ext}: süre bilinmiyor"));
        assert!((duration - 3.0).abs() < 0.03, "{ext}: süre {duration}");
        assert_eq!(
            info.artist.as_deref(),
            Some("Lyraska Test"),
            "{ext}: sanatçı"
        );
        assert_eq!(info.album.as_deref(), Some("Deneme Albümü"), "{ext}: albüm");
        assert_eq!(
            info.album_artist.as_deref(),
            Some("Lyraska"),
            "{ext}: albüm sanatçısı"
        );
        assert_eq!(info.track_number, Some(3), "{ext}: parça no");
        assert_eq!(info.disc_number, Some(1), "{ext}: disk no");
    }
    // Ogg Opus başlığı etikettir; WebM'de başlık etiket değil (symphonia okumuyor): dosya adı kullanılır.
    let ogg = Decoder::open(&fixture("opus")).unwrap();
    assert_eq!(ogg.info().title.as_deref(), Some("Üç Ton"));
}

#[test]
fn opus_bastan_sona_hizali_cozulur() {
    for ext in OPUS_FORMATS {
        let mut decoder = Decoder::open(&fixture(ext)).unwrap();
        let mut samples = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            samples.extend_from_slice(chunk);
        }
        // Opus'un baştaki ön boşluğu (312 örnek) bir kez atılır: ne kalır ne iki kez atılır.
        // Ogg sondaki dolguyu da bildirir (tam 144 000 örnek); WebM bildirmez, en çok bir
        // Opus çerçevesi (20 ms) fazlalık kalabilir.
        if *ext == "opus" {
            assert_eq!(samples.len(), 144_000, "{ext}: örnek sayısı");
        } else {
            assert!(
                (144_000..=144_960).contains(&samples.len()),
                "{ext}: {} örnek",
                samples.len()
            );
        }
        let corr = alignment_at(&samples[..4000], 440.0, OPUS_RATE);
        assert!(
            corr > 0.98,
            "{ext}: baş kaynakla hizalı değil (ilinti {corr:.3})"
        );
        let middle = &samples[(1.2 * OPUS_RATE) as usize..(1.8 * OPUS_RATE) as usize];
        assert_near(dominant_frequency_at(middle, OPUS_RATE), 880.0, ext);
    }
}

#[test]
fn opus_sarma_dogru_yere_gider() {
    // WebM'de symphonia'nın sarması hata veriyor; dosya baştan okunup hedefe ilerlenir.
    for ext in OPUS_FORMATS {
        let mut decoder = Decoder::open(&fixture(ext)).unwrap();
        for (at, freq) in [(2.2, 1760.0), (0.2, 440.0), (1.05, 880.0)] {
            decoder
                .seek(at)
                .unwrap_or_else(|e| panic!("{ext} {at} sn: {e}"));
            let after = read_seconds_at(&mut decoder, 0.4, OPUS_RATE);
            assert_eq!(after.len(), (0.4 * OPUS_RATE) as usize, "{ext} {at} sn");
            assert_near(
                dominant_frequency_at(&after, OPUS_RATE),
                freq,
                &format!("{ext} {at} sn"),
            );
        }
    }
}

/// 40 sn pembe gürültü (tekrarsız: kayma tek anlamlı ölçülür). `uzun.webm` YouTube dosyaları gibi
/// çok kümeli ve Cues'lu; `uzun.opus` ondan kopyalanmış (yt-dlp gibi): Ogg akışı 360 örnek kaymalı başlar.
const LONG_FORMATS: &[&str] = &["webm", "opus"];

fn long_fixture(ext: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(format!("uzun.{ext}"))
}

fn decode_all(decoder: &mut Decoder) -> Vec<f64> {
    let mut samples = Vec::new();
    while let Some(chunk) = decoder.next_chunk().unwrap() {
        samples.extend_from_slice(chunk);
    }
    samples
}

/// `part`'ın `whole` içinde `at` örneğine göre kayması (örnek) ve o kaymadaki ilinti.
fn best_lag(whole: &[f64], part: &[f64], at: usize, range: i64) -> (i64, f64) {
    let mut best = (0, f64::MIN);
    for lag in -range..=range {
        let Some(start) = usize::try_from(at as i64 + lag).ok() else {
            continue;
        };
        let Some(reference) = whole.get(start..start + part.len()) else {
            continue;
        };
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (x, y) in part.iter().zip(reference) {
            xy += x * y;
            xx += x * x;
            yy += y * y;
        }
        let corr = xy / (xx * yy).sqrt();
        if corr > best.1 {
            best = (lag, corr);
        }
    }
    best
}

#[test]
fn uzun_opus_sarma_ornek_hassasiyetinde() {
    let mut wholes = Vec::new();
    for ext in LONG_FORMATS {
        let mut decoder = Decoder::open(&long_fixture(ext)).unwrap();
        let duration = decoder.info().duration_secs.unwrap();
        let whole = decode_all(&mut decoder);
        let seconds = whole.len() as f64 / OPUS_RATE;
        assert!((seconds - 40.0).abs() < 0.03, "{ext}: {seconds} sn çözüldü");
        assert!((duration - 40.0).abs() < 0.03, "{ext}: süre {duration}");
        // Ardışık sarmalar: ileri, geri, başa, sona yakın. Her birinde çıkan ses, baştan çözülen
        // sesin aynı yeriyle örtüşmeli (en çok 1 ms kayma); Cues'lu dosyada okuyucu hedeften
        // sonraki kümeye atlayıp "başarılı" dönebiliyordu (30 sn → 35 sn).
        for at in [7.3, 30.0, 36.0, 0.7, 0.5, 0.0, 0.15, 39.5, 12.0] {
            decoder
                .seek(at)
                .unwrap_or_else(|e| panic!("{ext} {at} sn: {e}"));
            let part = read_seconds_at(&mut decoder, 0.25, OPUS_RATE);
            assert_eq!(part.len(), (0.25 * OPUS_RATE) as usize, "{ext} {at} sn");
            let (lag, corr) = best_lag(&whole, &part, (at * OPUS_RATE) as usize, 2400);
            assert!(
                lag.abs() <= 48 && corr > 0.9,
                "{ext} {at} sn: {lag} örnek kayma (ilinti {corr:.3})"
            );
        }
        wholes.push(whole);
    }
    // İki kap aynı Opus akışını taşır: baştan çözülen sesleri de hizalı olmalı.
    let (lag, corr) = best_lag(&wholes[0], &wholes[1][48_000..72_000], 48_000, 2000);
    assert!(
        lag.abs() <= 48 && corr > 0.99,
        "webm ↔ opus: {lag} örnek (ilinti {corr:.3})"
    );
}

#[test]
fn webm_opus_kabin_yazdigi_hizdan_bagimsiz_48_khz_cozulur() {
    // Matroska'da SamplingFrequency kodlayıcının giriş hızı olabiliyor (ör. 44 100); Opus ise
    // her zaman 48 kHz çözülür. libopus 44 100'ü kabul etmez: şarkı hiç açılmıyordu.
    let mut bytes = std::fs::read(fixture("webm")).unwrap();
    let mut from = vec![0xB5, 0x88];
    from.extend_from_slice(&48_000f64.to_be_bytes());
    let at = bytes
        .windows(from.len())
        .position(|w| w == from.as_slice())
        .expect("örnek dosyada SamplingFrequency 48 000 yazılı");
    bytes[at + 2..at + 10].copy_from_slice(&44_100f64.to_be_bytes());
    let dir = std::env::temp_dir().join(format!("lyraska-formats-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hiz-44100.webm");
    std::fs::write(&path, &bytes).unwrap();

    let mut decoder = Decoder::open(&path).unwrap_or_else(|e| panic!("açılmadı: {e}"));
    assert_eq!(decoder.info().sample_rate, 48_000);
    let duration = decoder.info().duration_secs.unwrap();
    assert!((duration - 3.0).abs() < 0.03, "süre {duration}");
    decoder.seek(1.2).unwrap();
    let after = read_seconds_at(&mut decoder, 0.4, OPUS_RATE);
    assert_near(
        dominant_frequency_at(&after, OPUS_RATE),
        880.0,
        "44 100 yazılı webm",
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn webm_sondaki_opus_dolgusu_discard_padding_ile_atilir() {
    // ffmpeg son pakete DiscardPadding yazar (648 örnek): 151 paket × 960 − 312 (ön boşluk) − 648
    // = tam 144 000. Dolgu atılmayınca 648 örnek (13,5 ms) fazla ses kalıyordu.
    let mut decoder = Decoder::open(&fixture("webm")).unwrap();
    let duration = decoder.info().duration_secs.unwrap();
    assert!((duration - 3.0).abs() < 1e-9, "süre {duration}");
    assert_eq!(decode_all(&mut decoder).len(), 144_000);

    // Çok kümeli, Cues'lu 40 sn'lik dosya da tam uzunlukta; sarmadan sonra da aynı yerde biter.
    let mut long = Decoder::open(&long_fixture("webm")).unwrap();
    assert!((long.info().duration_secs.unwrap() - 40.0).abs() < 1e-9);
    assert_eq!(decode_all(&mut long).len(), 1_920_000);
    long.seek(39.0).unwrap();
    assert_eq!(decode_all(&mut long).len(), 48_000);
}

#[test]
fn webm_segment_basligi_etiket_yoksa_sarki_adi_olur() {
    // Fixture'daki "Üç Ton" Segment Info/Title'dır (ffmpeg -metadata title=); Tags'ta başlık yok.
    let decoder = Decoder::open(&fixture("webm")).unwrap();
    assert_eq!(decoder.info().title.as_deref(), Some("Üç Ton"));
}

fn genre_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
}

/// Dosyanın okunan türü ve yılı.
fn genre_and_year(name: &str) -> (Option<String>, Option<u16>) {
    let decoder = Decoder::open(&genre_fixture(name)).unwrap();
    let info = decoder.info();
    (info.genre.clone(), info.year)
}

#[test]
fn tur_ve_yil_her_bicimde_okunur() {
    // ID3v2.3: "(13)" numarası "Pop" olur; TYER 2019 yıl.
    assert_eq!(
        genre_and_year("tur-yil.mp3"),
        (Some("Pop".to_owned()), Some(2019))
    );
    // Gerçek TCON "(13)(17)": symphonia ham değeri "(17)"ye indirir; ham değer okunur, iki tür de kalır.
    assert_eq!(
        genre_and_year("tur-yil-cok.mp3"),
        (Some("Pop; Rock".to_owned()), None)
    );
    // TDAT tarih değil GGAA'dır ("1503" = 15 Mart): TYER'den önce gelse de yıl 1503 olmaz.
    assert_eq!(genre_and_year("tur-yil-tdat.mp3"), (None, Some(2019)));
    // FLAC / Vorbis yorumu: ";" ile iki tür; DATE 2011 (yeniden basım), ORIGINALDATE 1971: özgün
    // çıkış yılı kazanır.
    assert_eq!(
        genre_and_year("tur-yil.flac"),
        (Some("Pop; Rock".to_owned()), Some(1971))
    );
    // MP4: "/" ile iki tür; ©day tam tarih.
    assert_eq!(
        genre_and_year("tur-yil.m4a"),
        (Some("Hip-Hop; Rap".to_owned()), Some(2005))
    );
    // Ogg Vorbis: küçük harfli Türkçe tür baş harfleri büyür; "05.03.1987" gün.ay.yıl yazımı.
    assert_eq!(
        genre_and_year("tur-yil.ogg"),
        (Some("Türk Halk Müziği".to_owned()), Some(1987))
    );
    // Matroska/WebM: düz GENRE ve DATE (symphonia DATE'i tanımaz).
    assert_eq!(
        genre_and_year("tur-yil.webm"),
        (Some("Electronic".to_owned()), Some(2020))
    );
}

#[test]
fn eski_tip_id3v1_tur_numarasi_ve_yili_okunur() {
    // Yalnızca ID3v1 etiketi: tür numarası 13 ("Pop"), yıl "1999".
    assert_eq!(
        genre_and_year("tur-yil-v1.mp3"),
        (Some("Pop".to_owned()), Some(1999))
    );
}

#[test]
fn etiketsiz_dosyada_tur_ve_yil_yoktur() {
    for ext in FORMATS {
        let decoder = Decoder::open(&fixture(ext)).unwrap();
        let info = decoder.info();
        assert_eq!((info.genre.clone(), info.year), (None, None), "{ext}");
    }
}

/// LAME gecikme testlerinin dosyaları (README: `lame-gecikme*.mp3`): 44,1 kHz mono, 0,1 sn sessizlik + 0,4 sn
/// 440 Hz. Beklenen değerler FFmpeg 6.1'in aynı dosyalardan çözdüğü sestir (`ffmpeg -i … -f f32le`).
fn lame_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(format!("{name}.mp3"))
}

/// FFmpeg'in çözdüğü örnek sayısı: sağlam ya da CRC'si bozuk LAME etiketiyle 0,5 sn = 22 050.
const LAME_FFMPEG_FRAMES: usize = 22_050;
/// FFmpeg'de ilk |x| > 0,05 örneği: sinüs 0,1 sn'de (4 410) başlar.
const LAME_FFMPEG_FIRST: usize = 4_412;
/// Etiketsiz dosyada FFmpeg de dolguyu bilemez: 21 çerçeve × 1 152, ilk ses 1 105 örnek geç.
const BARE_FFMPEG_FRAMES: usize = 24_192;
const BARE_FFMPEG_FIRST: usize = 5_517;

fn first_loud(samples: &[f64]) -> Option<usize> {
    samples.iter().position(|s| s.abs() > 0.05)
}

#[test]
fn lame_etiketi_crc_tutmasa_da_mp3_gecikmesi_ve_dolgusu_ffmpeg_gibi_atilir() {
    let mut sound = Decoder::open(&lame_fixture("lame-gecikme")).unwrap();
    let expected = decode_all(&mut sound);
    assert_eq!(expected.len(), LAME_FFMPEG_FRAMES);
    assert_eq!(first_loud(&expected), Some(LAME_FFMPEG_FIRST));

    // Aynı dosya, yalnızca LAME etiketinin CRC'si bozuk: symphonia etiketi bütünüyle yok sayar.
    let mut broken = Decoder::open(&lame_fixture("lame-gecikme-crc-bozuk")).unwrap();
    let duration = broken.info().duration_secs.unwrap();
    assert!((duration - 0.5).abs() < 1e-9, "süre {duration}");
    let samples = decode_all(&mut broken);
    assert_eq!(samples.len(), LAME_FFMPEG_FRAMES);
    assert_eq!(first_loud(&samples), Some(LAME_FFMPEG_FIRST));
    assert_eq!(samples, expected, "ses sağlam etiketliyle örnek örnek aynı");
}

#[test]
fn info_cercevesinin_yan_bilgisi_bos_degilse_de_ffmpeg_gibi_kirpilir() {
    // symphonia yan bilgisi sıfır olmayan Info çerçevesini etiket saymaz, ses paketi diye çözer (paket zamanları
    // onu da sayar); FFmpeg yan bilgiye bakmaz, çerçeveyi atar ve LAME gecikmesini uygular.
    let mut decoder = Decoder::open(&lame_fixture("lame-gecikme-yan-bilgi")).unwrap();
    let duration = decoder.info().duration_secs.unwrap();
    assert!((duration - 0.5).abs() < 1e-9, "süre {duration}");
    let samples = decode_all(&mut decoder);
    assert_eq!(samples.len(), LAME_FFMPEG_FRAMES);
    assert_eq!(first_loud(&samples), Some(LAME_FFMPEG_FIRST));
    let at = decoder.seek(0.3).unwrap() as usize;
    assert_eq!(decode_all(&mut decoder).len(), LAME_FFMPEG_FRAMES - at);
}

#[test]
fn etiketsiz_mp3_dolgusu_bilinmez_ve_degismez() {
    let mut decoder = Decoder::open(&lame_fixture("lame-gecikme-etiketsiz")).unwrap();
    let samples = decode_all(&mut decoder);
    assert_eq!(samples.len(), BARE_FFMPEG_FRAMES);
    assert_eq!(first_loud(&samples), Some(BARE_FFMPEG_FIRST));
}

#[test]
fn crc_si_bozuk_lame_etiketli_mp3te_sarma_dogru_ornege_gider() {
    let mut whole = Decoder::open(&lame_fixture("lame-gecikme")).unwrap();
    let whole = decode_all(&mut whole);
    // Sağlam etiketi symphonia kendisi kırpar: CRC'si bozuk dosyada sarma ondan ayırt edilmemeli.
    let mut sound = Decoder::open(&lame_fixture("lame-gecikme")).unwrap();
    let mut broken = Decoder::open(&lame_fixture("lame-gecikme-crc-bozuk")).unwrap();
    for target in [0.3, 0.05, 0.0, 0.45, 0.2] {
        let at = broken.seek(target).unwrap() as usize;
        assert_eq!(at, (target * 44_100.0_f64).round() as usize);
        assert_eq!(sound.seek(target).unwrap() as usize, at);
        let part = decode_all(&mut broken);
        assert_eq!(part.len(), LAME_FFMPEG_FRAMES - at, "{target} sn");
        let reference = decode_all(&mut sound);
        let error = part
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        eprintln!("{target}: sağlamla en büyük fark {error:e}");
        assert_eq!(part, reference, "{target} sn");
        // Sarmadan sonraki ilk çerçeve çözücünün belleği ısınırken biraz farklıdır; sonrası
        // baştan çözülenle aynı yerde (kayma 0). Sessiz pencerede ilinti tanımsız: denetlenmez.
        let window = &part[part.len().min(1_152)..part.len().min(3_200)];
        if window.iter().any(|s| s.abs() > 0.01) {
            let (lag, corr) = best_lag(&whole, window, at + 1_152, 64);
            assert!(
                lag == 0 && corr > 0.999,
                "{target}: kayma {lag}, ilinti {corr}"
            );
        }
    }
}
