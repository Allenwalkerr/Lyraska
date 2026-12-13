use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rtrb::RingBuffer;

use super::auto_advance::start_next;
use super::decode_thread::{decode_loop, hold_samples, recycle, PENDING_KEEP};
use super::next_track::{attach_next, open_next};
use super::session::{derive_state, unix_micros, Segment, RING_SECONDS};
use super::transition::MAX_DEVICE_RECOVERIES;
use super::*;
use crate::analysis::cache::{AnalysisCache, FileStamp};
use crate::analysis::map_file::MapError;
use crate::analysis::spectrogram::Spectrogram;
use crate::audio::abx::{AbxChoice, AbxRequest, AbxSource};
use crate::audio::eq::EqSettings;
use crate::audio::output::{self, OutputMode, OutputSpec};
use crate::audio::render::RenderControls;
use crate::audio::resample::Converter;
use crate::audio::spectrum;
use crate::audio::test_util::{temp_path, write_wav};
use crate::audio::Sample;

fn test_segment() -> Segment {
    Segment {
        info: TrackInfo {
            path: PathBuf::from("deneme.wav"),
            file_name: "deneme".into(),
            title: None,
            artist: None,
            album: None,
            album_artist: None,
            track_number: None,
            disc_number: None,
            genre: None,
            year: None,
            codec: "pcm".into(),
            sample_rate: 8_000,
            channels: 2,
            channel_layout: None,
            own_mp3_trim: false,
            duration_secs: None,
        },
        first_output_frame: 0,
        start_frame: 0,
        rate_ratio: 1.0,
        speed: 1.0,
    }
}

#[test]
fn durum_onceligi_dogru() {
    assert_eq!(derive_state(true, true, true), PlaybackState::Error);
    assert_eq!(derive_state(false, true, true), PlaybackState::Ended);
    assert_eq!(derive_state(false, false, true), PlaybackState::Paused);
    assert_eq!(derive_state(false, false, false), PlaybackState::Playing);
}

#[test]
fn yeni_oynatici_bos_durumda() {
    let mut player = Player::new();
    let status = player.status();
    assert_eq!(status.state, PlaybackState::Idle);
    assert!(status.track.is_none());
    assert_eq!(status.position_secs, 0.0);
}

#[test]
fn cozme_dongusu_butun_ornekleri_sirasiyla_aktarir() {
    let path = temp_path("akis.wav");
    let frames = 30_000;
    // Her örnek kendi sırasını taşır; sıra bozulursa test yakalar.
    write_wav(&path, 8_000, 2, frames, |frame, channel| {
        ((frame * 2 + channel) % 2000) as f64 / 2000.0 - 0.5
    });
    let decoder = Decoder::open(&path).unwrap();

    // Küçük tampon: geri basınç (tampon dolu → bekle) yolunu da sınar.
    let (producer, mut consumer) = RingBuffer::<Sample>::new(1_001);
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    let thread_shared = Arc::clone(&shared);
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });

    let mut received = Vec::with_capacity(frames * 2);
    while received.len() < frames * 2 {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();

    assert!(shared.decode_done.load(Ordering::Acquire));
    assert!(shared.prefilled.load(Ordering::Acquire));
    assert!(consumer.is_empty());
    for (i, sample) in received.iter().enumerate() {
        let expected = (i % 2000) as f64 / 2000.0 - 0.5;
        assert!(
            (sample - expected).abs() < 1e-4,
            "örnek {i}: {sample} != {expected}"
        );
    }
    std::fs::remove_file(path).ok();
}

#[test]
fn durdurma_isareti_cozme_dongusunu_bitirir() {
    let path = temp_path("durdur.wav");
    write_wav(&path, 8_000, 1, 80_000, |_, _| 0.1);
    let decoder = Decoder::open(&path).unwrap();
    let (producer, _consumer) = RingBuffer::<Sample>::new(100); // hiç boşalmayacak
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    let thread_shared = Arc::clone(&shared);
    let converter = Converter::new(8_000, 1, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });

    wait_for_prefill(&shared, Duration::from_secs(5));
    shared.stop.store(true, Ordering::Release);
    handle.join().unwrap();
    assert!(
        !shared.decode_done.load(Ordering::Acquire),
        "dosya sonuna gelinmemeli"
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn acilamayan_dosya_hata_durumuna_gecirir() {
    let mut player = Player::new();
    let error = player
        .load(Path::new("/olmayan/sarki.flac"), true)
        .err()
        .unwrap();
    assert!(matches!(error, AudioError::Open(_)));
    let status = player.status();
    assert_eq!(status.state, PlaybackState::Error);
    assert!(status.error.unwrap().contains("Dosya açılamadı"));

    // Oynatıcı bozulmaz: yeni komutlar sorunsuz çalışır.
    player.play().unwrap();
    player.stop().unwrap();
}

#[test]
fn acilamayan_dosya_calan_sarkiyi_susturmaz() {
    let calan = ramp_song("n1-calan.wav");
    let bozuk = temp_path("n1-bozuk.wav");
    std::fs::write(&bozuk, [0u8; 64]).unwrap();
    let mut player = Player::new();
    player.load(&calan, false).unwrap();
    player.seek(1.2).unwrap();
    let before = player.status();

    // Olmayan ve bozuk dosya: hata döner ama çalan oturum yerinde kalır.
    for path in [Path::new("/olmayan/sarki.flac"), bozuk.as_path()] {
        assert!(player.load(path, true).is_err());
        let after = player.status();
        assert_eq!(after.state, before.state);
        assert!(after.error.is_none(), "{:?}", after.error);
        assert_eq!(
            after.track.as_ref().map(|t| &t.path),
            before.track.as_ref().map(|t| &t.path)
        );
        assert!((after.position_secs - before.position_secs).abs() < 0.05);
    }
    std::fs::remove_file(calan).ok();
    std::fs::remove_file(bozuk).ok();
}

/// Koşul sağlanana kadar (en fazla 5 sn) bekler.
fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// Duruma bağlı bekleme: koşul gerçekleşene kadar bekler, 60 sn yalnızca "takıldı" sınırıdır.
/// Analiz ve 50 kat hızlı sanal çıkışta uzun şarkı çalma CPU işidir; yük altında (paylaşılan makine,
/// yavaş CI) 5 sn'yi aşabilir. Zamana değil duruma bağlı iddialar için (planlı geçiş testleri).
fn wait_until_state(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// Her karesi kendi zamanını taşıyan 2 saniyelik mono test şarkısı.
fn ramp_song(name: &str) -> PathBuf {
    let path = temp_path(name);
    write_wav(&path, 8_000, 1, 16_000, |frame, _| frame as f64 / 16_000.0);
    path
}

#[test]
fn bosluksuz_geciste_ornekler_ara_vermeden_surer() {
    // A: 0..3000, B: 3000..5000 değerlerini taşıyan iki şarkı. Halka tampona
    // aralarında tek örnek bile eksik ya da fazla olmadan art arda gelmeli.
    let a = temp_path("bosluksuz-a.wav");
    let b = temp_path("bosluksuz-b.wav");
    write_wav(&a, 8_000, 2, 3_000, |f, _| f as f64 / 10_000.0);
    write_wav(&b, 8_000, 2, 2_000, |f, _| (3_000 + f) as f64 / 10_000.0);
    let decoder = Decoder::open(&a).unwrap();
    let (producer, mut consumer) = RingBuffer::<Sample>::new(777);
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    shared.set_next(Some(b.clone()));
    let thread_shared = Arc::clone(&shared);
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    assert_eq!(received.len(), 5_000 * 2);
    for (i, pair) in received.chunks(2).enumerate() {
        assert!(
            (pair[0] - i as f64 / 10_000.0).abs() < 1e-4,
            "kare {i}: {}",
            pair[0]
        );
    }
    // İkinci şarkı, çıkış akışının 3000. karesinde başlar.
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].first_output_frame, 3_000);
    assert_eq!(segments[1].info.path, b);
    // Konum hesabı: sınırdan önce A'da, sonra B'nin başında.
    shared.output_heard.store(2_999, Ordering::Release);
    assert_eq!(
        shared.now_playing().unwrap().0.path,
        PathBuf::from("deneme.wav")
    );
    shared.output_heard.store(3_400, Ordering::Release);
    let (track, seconds) = shared.now_playing().unwrap();
    assert_eq!(track.path, b);
    assert!((seconds - 0.05).abs() < 1e-9, "{seconds}");
    // Görsel zaman (A3): ses aygıtı 200 ms geç çalıyorsa duyulan B'nin 50. ms'i olsa da
    // görseller hâlâ A'nın sonunu göstermeli (B'nin 0. karesinde donmamalı).
    let (track, seconds) = shared.playing_at(-0.2).unwrap();
    assert_eq!(track.path, PathBuf::from("deneme.wav"), "{seconds}");
    assert!((seconds - 0.225).abs() < 1e-9, "{seconds}");
    // Ekran gecikmesi kadar ileri okurken sınırın hemen öncesinde B'ye geçilir.
    shared.output_heard.store(2_999, Ordering::Release);
    let (track, seconds) = shared.playing_at(0.05).unwrap();
    assert_eq!(track.path, b);
    assert!((seconds - 0.049875).abs() < 1e-9, "{seconds}");
    // Şarkının başından önceye gitmez.
    shared.output_heard.store(100, Ordering::Release);
    assert_eq!(shared.playing_at(-0.2).unwrap().1, 0.0);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn crc_si_bozuk_lame_etiketli_mp3ler_bosluksuz_art_arda_calar() {
    // symphonia bu dosyanın LAME etiketini yok sayar; gecikme ve dolgu atılmasaydı ikinci şarkı
    // 24 192. karede başlar, sesi de 1 105 kare geç gelirdi (şarkı arasında ~38 ms boşluk).
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/lame-gecikme-crc-bozuk.mp3");
    let decoder = Decoder::open(&path).unwrap();
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    shared.set_next(Some(path.clone()));
    let thread_shared = Arc::clone(&shared);
    let converter = Converter::new(44_100, 1, 44_100, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 44_100,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    // FFmpeg'in çözdüğü gibi şarkı başına 22 050 kare; ses her şarkıda 4 412. karede başlar.
    assert_eq!(received.len(), 2 * 22_050 * 2);
    let loud: Vec<usize> = received
        .chunks(2)
        .enumerate()
        .filter(|(_, pair)| pair[0].abs() > 0.05)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(loud.first(), Some(&4_412));
    assert_eq!(loud.iter().find(|&&i| i >= 22_050), Some(&(22_050 + 4_412)));
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].first_output_frame, 22_050);
}

#[test]
fn bosluksuz_geciste_yeniden_orneklenen_dalga_sinirda_kopmaz() {
    // 44,1 kHz kesintisiz albüm, 48 kHz aygıt (#54): iki şarkıya bölünmüş tek bir dalga.
    // Çıkış, aynı örneklerin tek bir dönüştürücüden geçmiş halinin aynısı olmalı;
    // şarkı başına ayrı dönüştürücü sınırda dalgayı koparıyor, tık duyuluyordu.
    let wave =
        |frame: usize| 0.5 * (2.0 * std::f64::consts::PI * 100.0 * frame as f64 / 44_100.0).sin();
    let a = temp_path("kesintisiz-a.wav");
    let b = temp_path("kesintisiz-b.wav");
    write_wav(&a, 44_100, 2, 30_000, |f, _| wave(f));
    write_wav(&b, 44_100, 2, 20_000, |f, _| wave(30_000 + f));
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    shared.set_next(Some(b.clone()));
    let thread_shared = Arc::clone(&shared);
    let decoder = Decoder::open(&a).unwrap();
    let converter = Converter::new(44_100, 2, 48_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 48_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();

    let mut whole = Converter::new(44_100, 2, 48_000, 2).unwrap();
    let mut expected = Vec::new();
    for path in [&a, &b] {
        let mut decoder = Decoder::open(path).unwrap();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            expected.extend_from_slice(whole.process(chunk).unwrap());
        }
    }
    expected.extend_from_slice(whole.finish().unwrap());
    assert_eq!(received.len(), expected.len());
    let worst = received
        .iter()
        .zip(&expected)
        .map(|(got, want)| (got - want).abs())
        .fold(0.0, f64::max);
    assert!(worst < 1e-9, "sınırda {worst} sapma");
    // B, A'nın aygıt hızındaki süresinin bittiği karede başlar.
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].first_output_frame, 32_653);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_siradakine_kesintisiz_gecer() {
    // 8 kHz şarkılar, 48 kHz sanal aygıt: geçiş, aygıt hızına çevrilen akışta olur.
    // Şarkılar 2 saniyelik halka tampondan uzun (4 sn): kısa şarkı tampona tamamen sığıp
    // çözme, sıradaki bildirilmeden bitebilirdi (yük altında yarış).
    output::simulated::set_device_rate(Some(48_000));
    let song = |name: &str| {
        let path = temp_path(name);
        write_wav(&path, 8_000, 1, 32_000, |frame, _| frame as f64 / 32_000.0);
        path
    };
    let a = song("gecis-a.wav");
    let b = song("gecis-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player
        .status()
        .track
        .is_some_and(|t| t.path == b)));
    assert_ne!(
        player.state(),
        PlaybackState::Ended,
        "ilk şarkı bitince durmaz"
    );
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert!(
        (status.position_secs - 4.0).abs() < 1e-9,
        "{}",
        status.position_secs
    );
    assert_eq!(status.underruns, 0);
    // Görseller de yeni şarkının analizine geçer.
    // (Şarkı sonunda görsel kare yok; çağrı yine de analizi yeni şarkıya geçirir.)
    player.visual_now();
    assert_eq!(player.analysis.as_ref().unwrap().path, b);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

// Arayüz "sıradakine ekle" derken çekirdeğin sıradakiyi çoktan alıp almadığını durum özetinden
// bilir: alınmış ama henüz duyulmamış şarkı `taken_next`te durur, duyulunca boşalır.
#[test]
fn alinmis_ama_duyulmamis_siradaki_durum_ozetinde_gorunur() {
    output::simulated::set_device_rate(Some(48_000));
    let a = temp_path("alinan-a.wav");
    let b = temp_path("alinan-b.wav");
    write_wav(&a, 8_000, 1, 24_000, |frame, _| frame as f64 / 24_000.0);
    write_wav(&b, 8_000, 1, 24_000, |frame, _| {
        0.1 + frame as f64 / 48_000.0
    });
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    // Sıradaki bildirilmeden önce özet boş.
    assert_eq!(player.status().taken_next, None);
    player.set_next(Some(b.clone()));
    // Çözme B'yi A bitmeden alır; A hâlâ çalarken özet B'yi gösterir.
    let mut seen = false;
    assert!(wait_until(|| {
        let status = player.status();
        if status.taken_next.as_deref() == Some(b.as_path()) {
            assert_eq!(status.track.unwrap().path, a, "B henüz duyulmuyor");
            seen = true;
        }
        status.gapless_count == 1
    }));
    assert!(seen, "B alındı ama duyulmadan önce özette görünmedi");
    // B duyulunca özet boşalır.
    assert_eq!(player.status().taken_next, None);
    assert_eq!(player.status().track.unwrap().path, b);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

// Hata avı (1 Kasım 2026) A4: aynı şarkı art arda üç kez. Yol değişmediği için arayüz geçişi
// sayaçtan anlar; ikinci kez bildirilen aynı şarkı yine boşluksuz çalar.
#[test]
fn ayni_sarki_art_arda_bosluksuz_ve_sayilarak_calar() {
    output::simulated::set_device_rate(Some(48_000));
    let x = temp_path("ayni-art-arda.wav");
    write_wav(&x, 8_000, 1, 32_000, |frame, _| frame as f64 / 32_000.0);
    let mut player = Player::new();
    player.load(&x, true).unwrap();
    assert_eq!(player.status().gapless_count, 0);
    player.set_next(Some(x.clone()));
    assert!(wait_until(|| player.status().gapless_count == 1));
    // Arayüz sıradakini (yine aynı şarkı) yeniden bildirir.
    player.set_next(Some(x.clone()));
    assert!(
        wait_until(|| player.status().gapless_count == 2),
        "üçüncü kez de boşluksuz geçilir"
    );
    assert_ne!(player.state(), PlaybackState::Ended);
    player.set_next(None);
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.status().gapless_count, 2);
    assert_eq!(player.status().underruns, 0);
    // Yeni şarkı açılınca sayaç geri gitmez; oturum numarası artar.
    let seq = player.status().session_seq;
    player.load(&x, false).unwrap();
    assert_eq!(player.status().gapless_count, 2);
    assert_eq!(player.status().session_seq, seq + 1);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(x).ok();
}

#[test]
fn ayni_sarki_siradayken_sarma_tekrari_silmez() {
    // Sarma çalan şarkıyı yeniden açar; sıradaki aynı şarkı "çoktan çalındı" sayılmamalı.
    output::simulated::set_device_rate(Some(48_000));
    let x = temp_path("ayni-sarma.wav");
    write_wav(&x, 8_000, 1, 16_000, |frame, _| frame as f64 / 16_000.0);
    let mut player = Player::new();
    player.load(&x, true).unwrap();
    player.set_next(Some(x.clone()));
    player.seek(0.5).unwrap();
    assert!(
        wait_until(|| player.status().gapless_count == 1),
        "sarmadan sonra da aynı şarkıya boşluksuz geçilir"
    );
    output::simulated::set_device_rate(None);
    std::fs::remove_file(x).ok();
}

#[test]
fn siradaki_alinip_akisa_eklenmeden_calindi_sayilmaz() {
    // Çözme iş parçacığı sıradakini alıp açarken (eklemeden önce) sarılırsa sıradaki silinmemeli.
    let next = ramp_song("alinan-siradaki.wav");
    let shared = SharedState::new(false, test_segment(), RenderControls::default());
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    shared.set_next(Some(next.clone()));
    let decoder = open_next(&shared, spec).unwrap();
    assert!(!shared.next_consumed(), "alındı ama henüz akışta değil");
    attach_next(&shared, spec, decoder.info().clone(), 0);
    assert!(shared.next_consumed(), "akışa eklendi ve duyuluyor");
    // Açılamayan sıradaki alındı ve hiç eklenmeyecek: eskidir.
    shared.set_next(Some(temp_path("olmayan-siradaki.wav")));
    assert!(open_next(&shared, spec).is_none());
    assert!(shared.next_consumed());
    std::fs::remove_file(next).ok();
}

#[test]
fn gecis_surerken_bildirilen_siradaki_yeni_oturuma_ulasir() {
    // 5 sn: sarılan yerden sonu ses halkasından (2 sn) uzak, sıradaki şarkı henüz alınmamış olur.
    let a = temp_path("gecis-sirasi-a.wav");
    write_wav(&a, 8_000, 1, 40_000, |frame, _| frame as f64 / 40_000.0);
    let b = ramp_song("gecis-sirasi-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    // Sarma kilit dışında hazırlanırken arayüz sırayı kaldırır.
    let transition = player.begin_transition(&a, true, Some(0.5));
    player.set_next(None);
    player.install(Player::prepare(transition)).unwrap();
    let session = player.session.as_ref().unwrap();
    assert_eq!(
        *session.shared.next_path.lock().unwrap(),
        None,
        "kaldırılan sıradaki şarkı çalmamalı"
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn kanal_sayisi_uymayan_siradaki_sarkiya_gecilmez() {
    let a = ramp_song("kanal-a.wav");
    let b = temp_path("kanal-b.wav");
    write_wav(&b, 8_000, 3, 8_000, |_, _| 0.1); // 3 kanal: stereo akışa eklenemez
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(
        player.status().track.unwrap().path,
        a,
        "ilk şarkı normal biter"
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn sarki_sonuna_kadar_calar_ve_bitti_durumuna_gecer() {
    let path = ramp_song("sona-kadar.wav");
    let mut player = Player::new();
    let info = player.load(&path, true).unwrap();
    assert_eq!(info.sample_rate, 8_000);
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert!(
        (status.position_secs - 2.0).abs() < 1e-9,
        "{}",
        status.position_secs
    );

    // Bitince "çal" baştan başlatır.
    player.play().unwrap();
    assert!(matches!(
        player.state(),
        PlaybackState::Playing | PlaybackState::Ended
    ));
    std::fs::remove_file(path).ok();
}

#[test]
fn aygitin_hizina_cevirip_calar_ve_konumu_dogru_sayar() {
    // Şarkı 8 kHz, sanal aygıt 48 kHz: ses aygıtın hızına çevrilir; konum
    // yine şarkı zamanıyla ilerler ve tam şarkı süresinde biter.
    output::simulated::set_device_rate(Some(48_000));
    let path = ramp_song("aygit-hizi.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    let path_info = player.status().output.unwrap();
    assert_eq!(path_info.sample_rate, 48_000);
    assert_eq!(path_info.channels, 2);
    assert!(path_info.resampled);
    assert_eq!(path_info.device_name, "Sanal aygıt");
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert!(
        (status.position_secs - 2.0).abs() < 1e-9,
        "{}",
        status.position_secs
    );
    assert_eq!(status.underruns, 0);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(path).ok();
}

#[test]
fn duraklatilmisken_sarinca_yeni_noktada_bekler() {
    let path = ramp_song("sar-duraklat.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    assert_eq!(player.state(), PlaybackState::Paused);

    player.seek(1.5).unwrap();
    assert_eq!(player.state(), PlaybackState::Paused);
    std::thread::sleep(Duration::from_millis(30));
    assert!((player.status().position_secs - 1.5).abs() < 1e-9);

    // Devam edince 1,5 saniyeden sona kadar çalar.
    player.play().unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert!((player.status().position_secs - 2.0).abs() < 1e-9);
    std::fs::remove_file(path).ok();
}

#[test]
fn calarken_sarinca_calmaya_devam_eder() {
    let path = ramp_song("sar-cal.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    player.seek(0.5).unwrap();
    assert!(player.status().position_secs >= 0.5);
    assert!(matches!(
        player.state(),
        PlaybackState::Playing | PlaybackState::Ended
    ));
    std::fs::remove_file(path).ok();
}

#[test]
fn aygit_hatasindan_sonra_cal_kaldigi_yerden_surer() {
    // Ör. kulaklık çıkarılınca aygıta yazılamaz ve oturum hata durumuna geçer.
    let path = ramp_song("aygit-hatasi.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    player.seek(1.2).unwrap();
    let session = player.session.as_ref().unwrap();
    session.shared.fail("Ses aygıtına yazılamadı".to_owned());
    assert_eq!(player.state(), PlaybackState::Error);

    player.play().unwrap();
    let session = player.session.as_ref().unwrap();
    let start = session.shared.segments.lock().unwrap()[0].start_frame;
    assert_eq!(start, 9_600, "baştan değil, kalınan yerden (1,2 sn)");
    std::fs::remove_file(path).ok();
}

#[test]
fn aygit_degisince_sarki_yeni_aygitta_kaldigi_yerden_surer() {
    // Kulaklık takıldı: Windows varsayılan aygıtı değiştirdi, çıkış tarafı işareti kaldırdı.
    // Durum sorgusu şarkıyı yeni aygıtta aynı konumdan ve aynı durumda açar (SES-01).
    let path = ramp_song("aygit-degisti.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    player.seek(1.2).unwrap();
    let old = Arc::clone(&player.session.as_ref().unwrap().shared);
    old.device_changed.store(true, Ordering::Release);

    // Durum sorgusu kendisi aygıtı açmaz (kilit altında yavaş iş olmasın); komut katmanı
    // geçişi kilit dışında yapar. Burada aynı adımlar art arda.
    let status = player.status();
    assert!(
        Arc::ptr_eq(&player.session.as_ref().unwrap().shared, &old),
        "sorgu açmaz"
    );
    player.recover_device();
    let status = {
        let _ = status;
        player.status()
    };
    assert_eq!(
        status.state,
        PlaybackState::Paused,
        "duraklatılmıştı, öyle kalır"
    );
    let session = player.session.as_ref().unwrap();
    assert!(!Arc::ptr_eq(&session.shared, &old), "yeni oturum");
    assert!(old.stop.load(Ordering::Acquire), "eskisi kapandı");
    let start = session.shared.segments.lock().unwrap()[0].start_frame;
    assert_eq!(start, 9_600, "kalınan yerden (1,2 sn)");

    // Çalarken: çalmaya devam eder.
    player.play().unwrap();
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    shared.device_changed.store(true, Ordering::Release);
    player.recover_device();
    assert_eq!(player.status().state, PlaybackState::Playing);
    assert!(!Arc::ptr_eq(
        &player.session.as_ref().unwrap().shared,
        &shared
    ));
    std::fs::remove_file(path).ok();
}

#[test]
fn aygit_kopunca_otomatik_toparlanir_surekli_kopuyorsa_hata_durumunda_kalir() {
    // Kulaklık çıkarıldı: akış hata verdi ve işareti kaldırdı. Şarkı o anki varsayılan
    // aygıtta kendiliğinden sürer; "çal"a basmak gerekmez. Aygıt art arda kopuyorsa
    // sonsuz döngüye girilmez: üçüncü denemeden sonra hata durumu gösterilir.
    let path = ramp_song("aygit-koptu.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    for attempt in 1..=MAX_DEVICE_RECOVERIES {
        let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
        shared.fail("Ses aygıtına yazılamadı".to_owned());
        shared.device_changed.store(true, Ordering::Release);
        player.recover_device();
        assert_eq!(
            player.state(),
            PlaybackState::Playing,
            "{attempt}. kopmada toparlanır"
        );
    }
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    shared.fail("Ses aygıtına yazılamadı".to_owned());
    shared.device_changed.store(true, Ordering::Release);
    player.recover_device();
    assert_eq!(
        player.status().state,
        PlaybackState::Error,
        "artık denenmez"
    );
    // Kullanıcı "çal" deyince sayaç sıfırlanır ve yeniden denenir.
    player.play().unwrap();
    assert_eq!(player.state(), PlaybackState::Playing);
    std::fs::remove_file(path).ok();
}

#[test]
fn gecis_kilit_disinda_hazirlanir_durum_bu_sirada_cevap_verir() {
    // Arayüz komutu: begin (kilitli, anında) → prepare (kilitsiz, ayrı iş parçacığı) →
    // install (kilitli, anında). Hazırlık sürerken durum sorgusu hedef durumu söyler ve
    // eski oturumun sesi kısılmaya başlamıştır (SES-02, KUT-08).
    let path = ramp_song("gecis.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    let old = Arc::clone(&player.session.as_ref().unwrap().shared);

    let transition = player.begin_transition(&path, true, Some(1.0));
    assert!(player.session.is_none(), "eski oturum oynatıcıdan alındı");
    assert!(old.paused.load(Ordering::Acquire), "kısılma başladı");
    assert!(
        !old.stop.load(Ordering::Acquire),
        "ama henüz kapanmadı (kilit dışında)"
    );
    let status = player.status();
    assert_eq!(status.state, PlaybackState::Playing, "hedef durum");
    assert_eq!(status.track.map(|t| t.path), Some(path.clone()));
    assert_eq!(status.position_secs, 1.0);

    let prepared = std::thread::spawn(move || Player::prepare(transition))
        .join()
        .unwrap();
    assert!(
        old.stop.load(Ordering::Acquire),
        "hazırlık eskisini kapattı"
    );
    let info = player.install(prepared).unwrap();
    assert_eq!(info.path, path);
    let session = player.session.as_ref().unwrap();
    assert_eq!(
        session.shared.segments.lock().unwrap()[0].start_frame,
        8_000
    );
    assert_eq!(player.state(), PlaybackState::Playing);
    assert!(player.pending.is_none());
    std::fs::remove_file(path).ok();
}

#[test]
fn daha_yeni_gecis_baslamissa_eski_hazirlik_takilmaz() {
    // Kullanıcı art arda iki şarkıya tıkladı: ilk hazırlık sonra bitse de ikinci kazanır.
    let a = ramp_song("gecis-a.wav");
    let b = ramp_song("gecis-b.wav");
    let mut player = Player::new();
    let first = player.begin_transition(&a, false, None);
    let second = player.begin_transition(&b, false, None);
    let second_ready = Player::prepare(second);
    let first_ready = Player::prepare(first);
    player.install(first_ready).unwrap();
    assert!(player.session.is_none(), "eski geçiş takılmadı");
    player.install(second_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    assert_eq!(player.analysis.as_ref().unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

fn rts01_song(name: &str) -> PathBuf {
    let path = temp_path(name);
    // 60 sn: sanal çıkış ~50 kat hızlı, şarkı test sürerken kendiliğinden bitmesin.
    write_wav(&path, 8_000, 1, 480_000, |frame, _| {
        0.5 * (frame as f64 * 0.05).sin()
    });
    path
}

/// RTS-01 (Denetim 3): sarma ile şarkı açma üst üste gelince ("Önceki"ye iki hızlı basış) iki hazırlık
/// aynı anda çalışıyordu: ikisi de ses aygıtını açıp çalıyor, eskimiş olan kısılmadan kesiliyordu
/// (tık; bit-perfect'te özel modu tutup yenisinin açılmasını engelleyebilir). Denetçinin kanıt
/// testinin iddiaları tersine: ses aygıtında aynı anda tek akış açıktır (sanal aygıtın kaydı),
/// eskimiş hazırlık aygıtı hiç açmaz, hiçbir oturum kısılmadan durdurulmaz.
#[test]
fn sarma_ve_acma_ust_uste_gelince_tek_oturum_calar() {
    let a = rts01_song("rts01-a.wav");
    let b = rts01_song("rts01-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    let original = Arc::clone(&player.session.as_ref().unwrap().shared);

    // Arayüz sarmayı ve açmayı ayrı kuyruklardan gönderir: ikisi de kilit altında başlar, hazırlık
    // kilit dışında, aynı anda.
    let seek = player.begin_seek(1.0).unwrap();
    let open = player.begin_transition(&b, true, None);
    let seek_thread = std::thread::spawn(move || Player::prepare(seek));
    let open_thread = std::thread::spawn(move || Player::prepare(open));
    let seek_ready = seek_thread.join().unwrap();
    let open_ready = open_thread.join().unwrap();
    assert!(
        seek_ready.session_shared().is_none(),
        "eskimiş sarma oturum açtı"
    );
    assert_eq!(
        output::simulated::stream_opens(&a),
        1,
        "eskimiş sarma aygıtı açtı"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b]),
        1,
        "aygıtta aynı anda iki akış"
    );
    assert!(
        original.faded_out.load(Ordering::Acquire),
        "çalan şarkı kısılmadan kapandı"
    );

    player.install(seek_ready).unwrap();
    player.install(open_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01: sonraki geçişin hazırlığı öncekinden önce başlarsa (iş parçacıkları sırasız) çalan
/// şarkıyı o kapatır: yeni şarkının akışı eskisininki kapanmadan açılmaz.
#[test]
fn sonraki_hazirlik_once_baslarsa_calan_sarkiyi_kapatir() {
    let a = rts01_song("rts01-ters-a.wav");
    let b = rts01_song("rts01-ters-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    let original = Arc::clone(&player.session.as_ref().unwrap().shared);
    let seek = player.begin_seek(1.0).unwrap();
    let open = player.begin_transition(&b, true, None);
    let open_ready = Player::prepare(open);
    assert!(
        original.faded_out.load(Ordering::Acquire),
        "çalan şarkı kısılmadan kapandı"
    );
    assert!(
        original.stop.load(Ordering::Acquire),
        "çalan şarkı kapatıldı"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b]),
        1,
        "aygıtta aynı anda iki akış"
    );
    let seek_ready = Player::prepare(seek);
    assert!(
        seek_ready.session_shared().is_none(),
        "eskimiş sarma oturum açtı"
    );
    player.install(open_ready).unwrap();
    player.install(seek_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01: hazırlık başlamadan daha yeni bir geçiş başladıysa eskimiş hazırlık ses aygıtını hiç açmaz.
#[test]
fn eskimis_hazirlik_ses_aygitini_acmaz() {
    let a = ramp_song("rts01-eski-a.wav");
    let b = ramp_song("rts01-eski-b.wav");
    let mut player = Player::new();
    let first = player.begin_transition(&a, true, None);
    let second = player.begin_transition(&b, true, None);
    let first_ready = Player::prepare(first);
    assert!(
        first_ready.session_shared().is_none(),
        "eskimiş hazırlık oturum açtı"
    );
    assert_eq!(
        output::simulated::stream_opens(&a),
        0,
        "eskimiş hazırlık aygıtı açtı"
    );
    assert_eq!(player.install(first_ready).unwrap().path, a);
    player.install(Player::prepare(second)).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01: hazırlık ses aygıtını açarken daha yeni bir geçiş başlarsa yeni hazırlık sırasını bekler
/// (aygıt aynı anda iki kez açılmaz), eskimiş oturum kısılarak kapanır.
#[test]
fn aygit_acilirken_baslayan_gecis_sirasini_bekler() {
    let a = rts01_song("rts01-sira-a.wav");
    let b = rts01_song("rts01-sira-b.wav");
    let (opened_tx, opened) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel::<()>();
    output::simulated::on_stream_open(&a, move || {
        opened_tx.send(()).ok();
        go_rx.recv_timeout(Duration::from_secs(5)).ok();
    });
    let mut player = Player::new();
    let first = player.begin_transition(&a, true, None);
    let first_thread = std::thread::spawn(move || Player::prepare(first));
    opened.recv_timeout(Duration::from_secs(5)).unwrap();
    let second = player.begin_transition(&b, true, None);
    let second_thread = std::thread::spawn(move || Player::prepare(second));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        output::simulated::stream_opens(&b),
        0,
        "yeni hazırlık, aygıtı açmakta olan hazırlığı beklemedi"
    );
    go.send(()).unwrap();
    let first_ready = first_thread.join().unwrap();
    let second_ready = second_thread.join().unwrap();
    assert!(
        first_ready.session_shared().is_none(),
        "eskimiş oturum açık bırakıldı"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b]),
        1,
        "aygıtta aynı anda iki akış"
    );
    player.install(first_ready).unwrap();
    player.install(second_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01 (bağımsız inceleme): hazırlık bitip takılmadan önce daha yeni bir geçiş başlarsa yeni
/// hazırlık, eskisi takılıp kısılarak kapanana kadar aygıtı açmaz (eskiden ikisi birlikte çalıyordu).
#[test]
fn takilmayi_bekleyen_oturum_varken_yeni_hazirlik_bekler() {
    let a = rts01_song("rts01-takma-a.wav");
    let b = rts01_song("rts01-takma-b.wav");
    let mut player = Player::new();
    let first = Player::prepare(player.begin_transition(&a, true, None));
    // Zayıf tutamaç: güçlü tutamaç oturumun kapanmasını (bütün tutamaçlar bırakılınca) engellerdi.
    let started = Arc::downgrade(&first.session_shared().expect("ilk hazırlık oturum açtı"));
    let second = player.begin_transition(&b, true, None);
    let second_thread = std::thread::spawn(move || Player::prepare(second));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        output::simulated::stream_opens(&b),
        0,
        "yeni hazırlık, takılmayı bekleyen oturumu beklemedi"
    );
    let installed = Instant::now();
    player.install(first).unwrap();
    let second_ready = second_thread.join().unwrap();
    assert!(
        installed.elapsed() < Duration::from_secs(30),
        "yeni hazırlık kapanan oturumu sınıra kadar bekledi: {:?}",
        installed.elapsed()
    );
    assert!(started.upgrade().is_none(), "eskimiş oturum kapanmadı");
    assert_eq!(
        output::simulated::cut_streams(&a),
        0,
        "eskimiş oturum kısılmadan kesildi"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b]),
        1,
        "aygıtta aynı anda iki akış"
    );
    player.install(second_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01 (ikinci bağımsız inceleme): geç kalan eskimiş hazırlık kapatılan oturumlara dokunmaz; onları
/// en son geçişin hazırlığı kapatır. Yoksa eskimiş hazırlık havuzu alıp kapatırken en son hazırlık
/// havuzu boş bulur ve kapanma bitmeden aygıtı açabilirdi.
#[test]
fn gec_kalan_eskimis_hazirlik_eski_oturumlara_dokunmaz() {
    let a = rts01_song("rts01-gec-a.wav");
    let b = rts01_song("rts01-gec-b.wav");
    let c = rts01_song("rts01-gec-c.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    let late = player.begin_seek(1.0).unwrap();
    let open_b = player.begin_transition(&b, true, None);
    player.install(Player::prepare(open_b)).unwrap();
    let playing_b = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until(|| playing_b
        .output_heard
        .load(Ordering::Acquire)
        > 0));
    let open_c = player.begin_transition(&c, true, None);
    let late_ready = Player::prepare(late);
    assert!(late_ready.session_shared().is_none());
    assert!(
        !playing_b.stop.load(Ordering::Acquire),
        "eskimiş hazırlık en son geçişin kapatacağı oturumu kapattı"
    );
    player.install(Player::prepare(open_c)).unwrap();
    assert!(
        playing_b.faded_out.load(Ordering::Acquire),
        "kısılmadan kapandı"
    );
    assert!(
        playing_b.stop.load(Ordering::Acquire),
        "en son hazırlık kapattı"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b, &c]),
        1,
        "aygıtta aynı anda iki akış"
    );
    player.install(late_ready).unwrap();
    assert_eq!(player.status().track.unwrap().path, c);
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

/// RTS-01: kapatılan ama hazırlığı başlamamış geçişin oturumu, oynatıcı kapanırken de kısılarak kapanır.
#[test]
fn kapanista_bekleyen_eski_oturum_kapatilir() {
    let a = rts01_song("rts01-kapanis-a.wav");
    let b = rts01_song("rts01-kapanis-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    let old = Arc::clone(&player.session.as_ref().unwrap().shared);
    let _pending = player.begin_transition(&b, true, None);
    player.shutdown();
    assert!(
        old.stop.load(Ordering::Acquire),
        "kapanışta eski oturum açık kaldı"
    );
    assert!(old.faded_out.load(Ordering::Acquire), "kısılmadan kapandı");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// RTS-01: hazırlık bittikten sonra daha yeni bir geçiş başladıysa takılmayan oturum kısılarak
/// kapanır (eskiden tam seviyede kesiliyordu: tık); yeni şarkı onun kapanmasını bekler.
#[test]
fn takilmayan_oturum_kisilarak_kapanir() {
    let a = rts01_song("rts01-kis-a.wav");
    let b = ramp_song("rts01-kis-b.wav");
    let mut player = Player::new();
    let first = Player::prepare(player.begin_transition(&a, true, None));
    // Zayıf tutamaç: güçlü tutamaç oturumun kapanmasını (bütün tutamaçlar bırakılınca) engellerdi.
    let started = Arc::downgrade(&first.session_shared().expect("ilk hazırlık oturum açtı"));
    assert!(wait_until(|| started
        .upgrade()
        .is_some_and(|s| s.output_heard.load(Ordering::Acquire) > 0)));
    let second = player.begin_transition(&b, true, None);
    player.install(first).unwrap();
    assert!(player.session.is_none(), "eskimiş oturum takılmadı");
    let preparing = Instant::now();
    let second = Player::prepare(second);
    // Eski oturumun kapanması beklenir ama "takıldı" sınırına (testte 60 sn) kadar değil.
    assert!(
        preparing.elapsed() < Duration::from_secs(30),
        "yeni hazırlık kapanan oturumu sınıra kadar bekledi: {:?}",
        preparing.elapsed()
    );
    player.install(second).unwrap();
    assert!(started.upgrade().is_none(), "takılmayan oturum kapanmadı");
    assert_eq!(
        output::simulated::cut_streams(&a),
        0,
        "takılmayan oturum kısılmadan kesildi"
    );
    assert_eq!(
        output::simulated::max_open_streams(&[&a, &b]),
        1,
        "aygıtta aynı anda iki akış"
    );
    assert_eq!(player.status().track.unwrap().path, b);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn yeni_oturum_album_kazancini_ilk_ornekten_bilir() {
    // Bağımsız inceleme: sarma, yeniden açma, aygıt değişimi yeni oturum kurar; albüm değeri
    // önceden bulunmuşsa ses başlamadan yazılır (eskiden 30 sn şarkının kendi kazancıyla çalıyordu).
    let path = ramp_song("albumlu-oturum.wav");
    let player = Player::new();
    player
        .loudness
        .set_scope(crate::audio::LoudnessScope::Album);
    let album = crate::audio::loudness::Loudness {
        integrated_lufs: -11.0,
        true_peak_dbtp: -1.0,
    };
    player
        .album_gains
        .put(&path, Some(album), std::time::Instant::now());
    let controls = player.render_controls();
    let session = Session::start(&path, false, None, None, &controls, None, false).unwrap();
    let levels = &session.shared.controls.levels;
    assert!(levels.album_mode(), "albüm kapsamı oturumun başında açık");
    assert!(
        levels.has_album_loudness(0),
        "albüm değeri ilk şarkıya ses başlamadan yazıldı"
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn analiz_baslatilamazsa_ilk_ses_beklemez() {
    // Analiz yoksa ölçüm hiç gelmeyecek: eşitleme bu şarkıya uygulanmaz, ses beklemeden
    // başlar (SES-04).
    let path = ramp_song("analizsiz.wav");
    let controls = Player::new().render_controls();
    let session = Session::start(&path, false, None, None, &controls, None, false).unwrap();
    assert!(session.shared.controls.levels.is_known(0));
    assert_eq!(
        session.shared.controls.levels.level(0, true).gain_db,
        0.0,
        "ölçülemeyen şarkıya kazanç uygulanmaz"
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn calarken_sarinca_eski_oturum_sesi_kisilinca_kapanir() {
    let path = temp_path("sar-kis.wav");
    write_wav(&path, 8_000, 1, 80_000, |_, _| 0.5);
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.5));
    let old = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(!old.faded_out.load(Ordering::Acquire), "çalarken ses açık");

    player.seek(0.1).unwrap();
    // Akış ancak kısılma hoparlöre ulaşınca kapatılır (yoksa "tık" duyulur).
    assert!(old.faded_out.load(Ordering::Acquire));
    assert!(old.stop.load(Ordering::Acquire));
    std::fs::remove_file(path).ok();
}

/// Kör test için geniş bantlı, tekrarlanabilir bir kayıt (aynı kaydın iki kopyası).
fn abx_song(name: &str) -> PathBuf {
    let path = temp_path(name);
    let mut state = 12_345u64;
    let noise: Vec<f64> = (0..40_000)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            0.3 * ((state >> 33) as f64 / f64::from(1u32 << 30) - 1.0)
        })
        .collect();
    write_wav(&path, 8_000, 2, noise.len(), |frame, _| noise[frame]);
    path
}

#[test]
fn kor_test_sarkiyi_durdurur_bitince_kaldigi_yerde_acar() {
    let song = ramp_song("kor-test-calan.wav");
    let a = abx_song("kor-a.wav");
    let b = abx_song("kor-b.wav");
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.5));
    let request = AbxRequest {
        a,
        b,
        start_secs: 0.0,
        clip_secs: 3.0,
        trials: 8,
    };
    let status = player.abx_start(&request).unwrap();
    assert!(status.active);
    // Ses aygıtı teste geçti: şarkı oturumu kapandı.
    assert_eq!(player.state(), PlaybackState::Idle);
    let position = player.abx_resume.as_ref().unwrap().1;
    assert!(position > 0.4, "{position}");
    assert_eq!(player.abx_select(AbxChoice::X).playing, Some(AbxChoice::X));
    assert_eq!(player.abx_answer(AbxSource::A).answered, 1);
    // Test kapanınca şarkı kaldığı yerde, duraklatılmış.
    assert!(!player.abx_stop().active);
    assert_eq!(player.state(), PlaybackState::Paused);
    assert!((player.status().position_secs - position).abs() < 0.2);
    // Yeniden kurulup şarkı açılınca test kendiliğinden kapanır.
    player.abx_start(&request).unwrap();
    player.load(&song, false).unwrap();
    assert!(!player.abx_status().active);
    std::fs::remove_file(song).ok();
}

#[test]
fn kor_test_suren_sarki_gecisiyle_ust_uste_calmaz() {
    // Şarkıya tıklandı (geçiş kilit dışında hazırlanıyor) ve hemen kör test başlatıldı.
    let song = ramp_song("kor-gecis-eski.wav");
    let next = ramp_song("kor-gecis-yeni.wav");
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.2));
    let transition = player.begin_transition(&next, true, None);
    let request = AbxRequest {
        a: abx_song("kor-gecis-a.wav"),
        b: abx_song("kor-gecis-b.wav"),
        start_secs: 0.0,
        clip_secs: 3.0,
        trials: 8,
    };
    assert!(player.abx_start(&request).unwrap().active);
    // Geçiş şimdi biter: oturumu takılmaz, test tek ses kaynağı kalır.
    let _ = player.install(Player::prepare(transition));
    assert!(
        player.session.is_none(),
        "şarkı ile test üst üste çalmamalı"
    );
    assert!(player.abx_status().active);
    // Test bitince açılmakta olan şarkıya dönülür.
    player.abx_stop();
    assert_eq!(player.state(), PlaybackState::Paused);
    assert_eq!(player.status().track.map(|t| t.path), Some(next.clone()));
    std::fs::remove_file(song).ok();
    std::fs::remove_file(next).ok();
}

fn abx_request(name: &str) -> AbxRequest {
    AbxRequest {
        a: abx_song(&format!("{name}-a.wav")),
        b: abx_song(&format!("{name}-b.wav")),
        start_secs: 0.0,
        clip_secs: 3.0,
        trials: 8,
    }
}

/// RTS-01'in kör test ayağı (bağımsız inceleme): şarkı ses aygıtını açarken kör test başlatılırsa
/// test, hazırlığın bitmesini bekler; açılmakta olan şarkının akışı test aygıtı alınca açık kalmaz.
#[test]
fn kor_test_aygiti_acilmakta_olan_sarkiyla_paylasmaz() {
    let song = rts01_song("kor-sira-eski.wav");
    let next = rts01_song("kor-sira-yeni.wav");
    let (opened_tx, opened) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel::<()>();
    // Süre değil durum bekler: yük altında (tek çekirdek, meşgul makine) 5 sn'yi aşabilir.
    output::simulated::on_stream_open(&next, move || {
        opened_tx.send(()).ok();
        go_rx.recv_timeout(Duration::from_secs(60)).ok();
    });
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until_state(|| player.status().position_secs > 0.2));
    let transition = player.begin_transition(&next, true, None);
    let preparing = std::thread::spawn(move || Player::prepare(transition));
    opened.recv_timeout(Duration::from_secs(60)).unwrap();
    // Hazırlık aygıtı açarken durdu. Kör test geçişi eskitene (`abx_install` yeni sıra açana) kadar
    // sürmez: eskiden sabit 100 ms beklenirdi; yük altında iki dosyanın çözülmesi (`AbxTest::prepare`)
    // 100 ms'yi aşar, hazırlık henüz eskimemişken biter ve takılmamış (sessiz) oturum akışı açık
    // kalırdı (`kor_test_takilmamis_sarkiyi_kisar` o yolu sınar). Bırakma, eskime görülünce olur.
    let gate = player.gate.clone();
    let seq_before = gate.latest_seq();
    let release = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(60);
        while gate.latest_seq() == seq_before && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        go.send(()).ok();
    });
    assert!(player.abx_start(&abx_request("kor-sira")).unwrap().active);
    assert_eq!(
        output::simulated::open_streams(&next),
        0,
        "kör test, açılmakta olan şarkının akışı açıkken başladı"
    );
    release.join().unwrap();
    let prepared = preparing.join().unwrap();
    let _ = player.install(prepared);
    assert!(
        player.session.is_none(),
        "şarkı ile test üst üste çalmamalı"
    );
    std::fs::remove_file(song).ok();
    std::fs::remove_file(next).ok();
}

/// RTS-01'in kör test ayağı: hazırlanmış ama takılmamış şarkı kör test başlarken kısılır (eskiden
/// takılana kadar tam seviyede testle birlikte çalıyordu).
#[test]
fn kor_test_takilmamis_sarkiyi_kisar() {
    let song = rts01_song("kor-takilmamis-eski.wav");
    let next = rts01_song("kor-takilmamis-yeni.wav");
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.2));
    let prepared = Player::prepare(player.begin_transition(&next, true, None));
    let started = prepared.session_shared().expect("hazırlık oturum açtı");
    assert!(wait_until(
        || started.output_heard.load(Ordering::Acquire) > 0
    ));
    assert!(
        player
            .abx_start(&abx_request("kor-takilmamis"))
            .unwrap()
            .active
    );
    assert!(
        started.paused.load(Ordering::Acquire),
        "takılmamış şarkı testle birlikte çalıyor"
    );
    assert!(
        started.faded_out.load(Ordering::Acquire),
        "kısılması bitmedi"
    );
    let _ = player.install(prepared);
    assert!(player.session.is_none());
    std::fs::remove_file(song).ok();
    std::fs::remove_file(next).ok();
}

#[test]
fn kor_test_kurulamazsa_calan_sarki_durmaz() {
    let song = ramp_song("kor-test-kurulamaz.wav");
    let a = abx_song("kor-kurulamaz-a.wav");
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.3));
    // B başka bir kayıt: test kurulamaz.
    let request = AbxRequest {
        a,
        b: song.clone(),
        start_secs: 0.0,
        clip_secs: 2.0,
        trials: 8,
    };
    let error = player.abx_start(&request).unwrap_err();
    assert!(
        error.to_string().contains("aynı kayda benzemiyor"),
        "{error}"
    );
    // Çalan şarkı hiç kesilmeden sürer; test yarım kalmaz.
    assert_eq!(player.state(), PlaybackState::Playing);
    assert!(player.abx_resume.is_none());
    assert!(!player.abx_status().active);
    let before = player.status().position_secs;
    assert!(wait_until(|| player.status().position_secs > before + 0.1));

    // Süren bir test yeniden kurulamazsa test kapanır, şarkı kaldığı yerde geri gelir.
    let good = AbxRequest {
        b: abx_song("kor-kurulamaz-b.wav"),
        ..request.clone()
    };
    player.abx_start(&good).unwrap();
    assert_eq!(player.state(), PlaybackState::Idle);
    assert!(player.abx_start(&request).is_err());
    assert!(!player.abx_status().active);
    assert_eq!(player.state(), PlaybackState::Paused);
    assert!(player.abx_resume.is_none());
    std::fs::remove_file(song).ok();
}

#[test]
fn durdur_basa_sarar_ve_duraklatir() {
    let path = ramp_song("durdur.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.5));
    player.stop().unwrap();
    assert_eq!(player.state(), PlaybackState::Paused);
    assert_eq!(player.status().position_secs, 0.0);
    std::fs::remove_file(path).ok();
}

#[test]
fn spektrum_calan_ana_karsilik_gelir_ve_sarmada_korunur() {
    let path = ramp_song("spektrum.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    let first = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| first.is_done()));

    player.seek(1.0).unwrap();
    let visual = player.visual_now().unwrap();
    let (seconds, bands) = (visual.seconds, visual.bands);
    assert!(
        visual.vu_reference_db.is_some(),
        "analiz bitti: referans hazır"
    );
    // Görseller ekranda görünecekleri an için okunur (ekran gecikmesi kadar ileri).
    let lead = crate::visual_bridge::DISPLAY_LEAD_SECONDS;
    assert!((seconds - (1.0 + lead)).abs() < 1e-9, "{seconds}");
    assert_eq!(bands.len(), BANDS);
    // Ses aygıtı 200 ms geç çalıyorsa görseller o kadar geriden okunur; sarmanın hemen
    // ardından (henüz hiçbir kare duyulmadı) sarılan noktada bekler, öncesine gitmez.
    assert_eq!(player.set_audio_delay_ms(200), 200);
    let delayed = player.visual_now().unwrap().seconds;
    assert!((delayed - 1.0).abs() < 1e-9, "{delayed}");
    assert_eq!(player.set_audio_delay_ms(10_000), 400, "sınır");
    player.set_audio_delay_ms(0);
    // Arayüzün ölçtüğü kare süresi (144 Hz, 30 kare/sn) kadar ileriden; sınırın üstü kırpılır.
    for lead in [1.0 / 144.0, 1.0 / 30.0] {
        let ahead = player.visual_ahead(lead).unwrap().seconds;
        assert!((ahead - (1.0 + lead)).abs() < 1e-9, "{lead}: {ahead}");
    }
    let capped = player.visual_ahead(9.0).unwrap().seconds;
    let max = crate::visual_bridge::MAX_DISPLAY_LEAD_SECONDS;
    assert!((capped - (1.0 + max)).abs() < 1e-9, "{capped}");
    // Aynı şarkıda sarma analizi yeniden başlatmaz.
    assert!(Arc::ptr_eq(
        &first,
        &player.analysis.as_ref().unwrap().spectrogram
    ));

    // Başka şarkı açılınca analiz yenilenir.
    let other = ramp_song("spektrum-2.wav");
    player.load(&other, false).unwrap();
    assert!(!Arc::ptr_eq(
        &first,
        &player.analysis.as_ref().unwrap().spectrogram
    ));
    std::fs::remove_file(path).ok();
    std::fs::remove_file(other).ok();
}
fn data_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
}

/// Şarkıyı çözdürüp analizini önbelleğe yazar; sonra eski sürümün yazmış gibi zaman çizgisini 0 yapar.
fn analyze_then_age(cache: &Arc<AnalysisCache>, path: &Path) -> FileStamp {
    let stamp = FileStamp::of(path).unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(cache));
    player.load(path, false).unwrap();
    assert!(wait_until(|| cache
        .load(path, stamp)
        .unwrap()
        .is_some_and(|c| !c.stale.any())));
    cache
        .lock_for_test()
        .execute("UPDATE analyses SET timeline = 0", [])
        .unwrap();
    stamp
}

#[test]
fn kutuphane_disi_etkilenen_mp3_eski_zaman_cizgisinde_yeniden_analiz_edilir() {
    // Kütüphane dışı dosya göç 19'un yeniden okumasına uğramaz; eski sürümün kaydettiği analiz kaymış
    // sesten hesaplanmıştı. Açılışta önbellek atlanıp baştan analiz edilmeli (sonra güncel çizgiyle yazılır).
    let path = data_fixture("lame-gecikme-crc-bozuk.mp3");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = analyze_then_age(&cache, &path);

    let mut second = Player::new();
    second.set_analysis_cache(Arc::clone(&cache));
    second.load(&path, false).unwrap();
    assert!(
        second.analysis.as_ref().unwrap().thread.is_some(),
        "eski zaman çizgisi: önbellek atlanıp yeniden analiz edilmeli"
    );
    // Yeniden analiz güncel çizgiyle yazılır: üçüncü açılış artık anında hazır (idempotent).
    assert!(wait_until(|| cache
        .load(&path, stamp)
        .unwrap()
        .is_some_and(|c| c.timeline >= crate::audio::decode::TIMELINE)));
    let mut third = Player::new();
    third.set_analysis_cache(Arc::clone(&cache));
    third.load(&path, false).unwrap();
    assert!(
        third.analysis.as_ref().unwrap().thread.is_none(),
        "artık güncel"
    );
}

#[test]
fn etkilenmeyen_dosyanin_eski_zaman_cizgisi_bir_kez_damgalanir() {
    // Sağlam LAME etiketli MP3 (symphonia zaten kırpıyor) ve WAV: kareler doğru. Eski çizgili kayıt
    // yeniden analiz ettirilmez, bir kez damgalanır (sonraki açılış dosyayı yeniden açmaz).
    for name in ["lame-gecikme.mp3", "parca-saglam.wav"] {
        let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
        let path = if name.ends_with(".wav") {
            ramp_song(name)
        } else {
            data_fixture(name)
        };
        let stamp = analyze_then_age(&cache, &path);
        let mut second = Player::new();
        second.set_analysis_cache(Arc::clone(&cache));
        second.load(&path, false).unwrap();
        assert!(
            second.analysis.as_ref().unwrap().thread.is_none(),
            "{name}: etkilenmeyen dosya önbellekten anında okunmalı"
        );
        assert_eq!(
            cache.load(&path, stamp).unwrap().unwrap().timeline,
            crate::audio::decode::TIMELINE,
            "{name}: damgalandı"
        );
        if name.ends_with(".wav") {
            std::fs::remove_file(path).ok();
        }
    }
}

#[test]
fn analiz_onbellege_yazilir_ve_sonraki_acilista_aninda_hazir() {
    let path = ramp_song("onbellek.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();

    let mut first = Player::new();
    first.set_analysis_cache(Arc::clone(&cache));
    first.load(&path, false).unwrap();
    let analyzed = Arc::clone(&first.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| cache.load(&path, stamp).unwrap().is_some()));
    assert!(analyzed.is_done());

    // Yeni açılış (ör. program yeniden başladı): şarkı çözülmeden, anında hazır.
    let mut second = Player::new();
    second.set_analysis_cache(Arc::clone(&cache));
    second.load(&path, false).unwrap();
    let analysis = second.analysis.as_ref().unwrap();
    assert!(
        analysis.thread.is_none(),
        "önbellekten okundu, analiz başlamadı"
    );
    assert!(analysis.spectrogram.is_done());
    assert_eq!(analysis.spectrogram.frame_at(1.0), analyzed.frame_at(1.0));
    assert_eq!(second.foreground_analyses().load(Ordering::Acquire), 0);
    std::fs::remove_file(path).ok();
}

#[test]
fn eskiyen_parca_acilista_yenilenir_kareler_hemen_hazir() {
    let path = ramp_song("parca-yenile.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut first = Player::new();
    first.set_analysis_cache(Arc::clone(&cache));
    first.load(&path, false).unwrap();
    assert!(wait_until(|| cache.load(&path, stamp).unwrap().is_some()));
    let full = cache.load(&path, stamp).unwrap().unwrap().saved;

    // Program güncellendi: ses yüksekliği hesabı değişti.
    cache
        .lock_for_test()
        .execute("UPDATE analyses SET loudness_version = 0", [])
        .unwrap();
    let mut second = Player::new();
    second.set_analysis_cache(Arc::clone(&cache));
    second.load(&path, false).unwrap();
    let spectrogram = Arc::clone(&second.analysis.as_ref().unwrap().spectrogram);
    // Görseller beklemez: kareler önbellekten hemen okunur.
    assert_eq!(spectrogram.ready_frames(), full.frames());
    assert!(wait_until(|| spectrogram.is_done()));
    assert!(wait_until(|| cache
        .load(&path, stamp)
        .unwrap()
        .is_some_and(|c| !c.stale.any())));
    assert_eq!(spectrogram.saved().unwrap(), full);
    std::fs::remove_file(path).ok();
}

#[test]
fn onbellekten_yenilemede_kareler_is_parcacigini_beklemeden_hazir() {
    // Yenileme iş parçacığı çalan şarkının analizini bekliyorsa (ya da zamanlayıcı onu geç
    // başlattıysa) önbellekteki kareler yine de hemen yayımlanmalı: görseller beklemez.
    // Eskiden kareler iş parçacığının içinde yayımlanıyordu; CI'da yarış olarak yakalandı.
    let path = ramp_song("yenile-hemen.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut first = Player::new();
    first.set_analysis_cache(Arc::clone(&cache));
    first.load(&path, false).unwrap();
    assert!(wait_until(|| cache.load(&path, stamp).unwrap().is_some()));
    cache
        .lock_for_test()
        .execute("UPDATE analyses SET loudness_version = 0", [])
        .unwrap();
    let cached = cache.load(&path, stamp).unwrap().unwrap();
    let frames = cached.saved.frames();
    let context = AnalysisContext {
        cache: Some(Arc::clone(&cache)),
        foreground: Arc::new(AtomicUsize::new(0)),
        maps: None,
    };
    // Hiç bitmeyecek bir "çalan şarkı" analizi: yenileme iş parçacığı onu bekler.
    let never = Spectrogram::new();
    let analysis = Analysis::refresh(
        &path,
        cached,
        &context,
        Some(Arc::clone(&never)),
        stamp,
        (None, Some(crate::analysis::drums::generation())),
    )
    .unwrap();
    assert_eq!(
        analysis.spectrogram.ready_frames(),
        frames,
        "kareler iş parçacığından önce hazır"
    );
    drop(analysis); // bekleyen iş parçacığı iptalle biter
    std::fs::remove_file(path).ok();
}

/// Davul kayıtları değişince analizi henüz bitmemiş şarkıya dokunulmaz (`set_drums` analizle yarışırdı); analiz
/// bitince bir sonraki karede gelir.
#[test]
fn davul_yenilemesi_analiz_bitmeden_dokunmaz_bitince_gelir() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-bitmeden.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut first = Player::new();
    first.set_analysis_cache(Arc::clone(&cache));
    first.load(&path, false).unwrap();
    assert!(wait_until(|| cache.load(&path, stamp).unwrap().is_some()));
    drop(first);
    cache
        .lock_for_test()
        .execute("UPDATE analyses SET loudness_version = 0", [])
        .unwrap();
    let cached = cache.load(&path, stamp).unwrap().unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    // Sıradaki şarkının yenilemesi hiç bitmeyecek bir "çalan şarkı"yı bekler: analizi sürüyor.
    let never = Spectrogram::new();
    let analysis = Analysis::refresh(
        &path,
        cached,
        &player.analysis_context,
        Some(Arc::clone(&never)),
        stamp,
        (None, Some(drums::generation())),
    )
    .unwrap();
    let spectrogram = Arc::clone(&analysis.spectrogram);
    player.next_path = Some(path.clone());
    player.next_analysis = Some(analysis);

    let hits = DrumHits {
        kick: vec![DrumHit {
            frame: 100,
            strength: 0.9,
        }],
        ..DrumHits::default()
    };
    drums::store(&cache, &path, stamp, Status::Done, &hits).unwrap();
    player.refresh_drums();
    assert!(!spectrogram.is_settled());
    assert!(spectrogram.drums().is_none(), "analiz sürerken dokunulmaz");

    never.cancel(); // bekleyen yenileme başlar ve biter
    assert!(wait_until_state(|| spectrogram.is_settled()));
    player.refresh_drums();
    assert_eq!(spectrogram.drums().as_deref(), Some(&hits), "bitince gelir");
    std::fs::remove_file(path).ok();
}

#[test]
fn siradaki_sarki_calanin_analizi_bitince_analiz_edilir() {
    let current = temp_path("once-calan.wav");
    write_wav(&current, 44_100, 2, 44_100 * 6, |frame, _| {
        0.3 * crate::audio::test_util::sine(440.0, 44_100, frame)
    });
    let next = ramp_song("sonra-siradaki.wav");
    let mut player = Player::new();
    let foreground = player.foreground_analyses();
    player.load(&current, false).unwrap();
    player.set_next(Some(next.clone()));
    let first = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    let second = Arc::clone(&player.next_analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| {
        // Sıradakinin ilk karesi ancak çalanın analizi bittikten sonra gelir.
        assert!(second.ready_frames() == 0 || first.is_done());
        second.is_done()
    }));
    assert!(wait_until(|| foreground.load(Ordering::Acquire) == 0));
    std::fs::remove_file(current).ok();
    std::fs::remove_file(next).ok();
}

#[test]
fn ekolayzer_her_oturuma_ulasir_ve_gorsellere_yansir() {
    use crate::audio::eq::BANDS as EQ_BANDS;
    let path = temp_path("eq-sinus.wav");
    let w = 2.0 * std::f64::consts::PI * 1000.0 / 44_100.0;
    write_wav(&path, 44_100, 1, 88_200, |frame, _| {
        0.5 * (w * frame as f64).sin()
    });
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| analysis.is_done()));
    player.seek(1.0).unwrap();
    let before = player.visual_now().unwrap().bands;
    let loudest = (0..BANDS)
        .max_by(|&a, &b| before[a].total_cmp(&before[b]))
        .unwrap();

    // 1 kHz bandını 12 dB kıs: ses yolu ve görseller aynı ayarı kullanır.
    let mut gains = [0.0; EQ_BANDS];
    gains[5] = -12.0;
    let applied = player.set_equalizer(EqSettings {
        enabled: true,
        gains_db: gains,
        ..EqSettings::default()
    });
    assert_eq!(player.equalizer(), applied);
    let after = player.visual_now().unwrap().bands;
    let drop_db = f64::from(before[loudest] - after[loudest]) * 60.0;
    assert!((drop_db - 12.0).abs() < 1.5, "görsel düşüş {drop_db:.1} dB");

    // Sarma yeni bir oturum açar; ekolayzer ayarı yine aynıdır.
    player.seek(0.5).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(Arc::ptr_eq(&session.shared.controls.eq, &player.eq));
    assert_eq!(session.shared.controls.eq.settings().gains_db[5], -12.0);
    std::fs::remove_file(path).ok();
}

#[test]
fn crossfeed_sinirlanir_ve_her_oturuma_ulasir() {
    use crate::audio::crossfeed::CrossfeedSettings;
    let path = temp_path("crossfeed.wav");
    write_wav(&path, 44_100, 2, 44_100, |frame, channel| {
        if channel == 0 {
            0.5 * crate::audio::test_util::sine(100.0, 44_100, frame)
        } else {
            0.0
        }
    });
    let mut player = Player::new();
    assert!(!player.crossfeed().enabled, "varsayılan kapalı");
    let applied = player.set_crossfeed(CrossfeedSettings {
        enabled: true,
        cutoff_hz: 5.0,
        level_db: f64::INFINITY,
    });
    assert_eq!(applied.cutoff_hz, crate::audio::crossfeed::MIN_CUTOFF_HZ);
    assert_eq!(applied.level_db, CrossfeedSettings::default().level_db);
    assert_eq!(player.crossfeed(), applied);

    // Şarkı açılınca ve sarınca yeni oturum aynı kanalı okur: ayar değişikliği çalan sese ulaşır.
    player.load(&path, false).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        &session.shared.controls.crossfeed,
        &player.crossfeed_control
    ));
    player.seek(0.5).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        &session.shared.controls.crossfeed,
        &player.crossfeed_control
    ));
    std::fs::remove_file(path).ok();
}

/// Davul paketinin vuruşları önbellekten Görsel Yönetmen'e gelir (açılışta, eskiyen parça yenilenirken);
/// davul parçası yoksa ya da şarkı atlandıysa yönetmen davulsuz çalışır ve oynatıcı hiçbir şey beklemez.
#[test]
fn davul_vuruslari_onbellekten_yonetmene_gelir_oynatici_beklemez() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    use crate::analysis::fingerprint::tests::song;
    use crate::director::DrumKind;
    let rate = 44_100;
    let samples = song(1, 120.0, 20.0, rate);
    let path = temp_path("davul-yonetmen.wav");
    write_wav(&path, rate, 1, samples.len(), |f, _| samples[f]);
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let open = |cache: &Arc<AnalysisCache>| {
        let mut player = Player::new();
        player.set_analysis_cache(Arc::clone(cache));
        player.load(&path, false).unwrap();
        let spectrogram = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
        (player, spectrogram)
    };

    // Davul parçası yok (paket kurulu değil ya da henüz hesaplanmadı).
    let (_first, spectrogram) = open(&cache);
    assert!(spectrogram.drums().is_none());
    assert!(wait_until_state(|| spectrogram.is_done()));
    assert!(wait_until(|| cache.load(&path, stamp).unwrap().is_some()));
    let grid = spectrogram.beat_grid().unwrap();
    assert!(grid.beats.len() > 20);
    let director = spectrogram.choreography().unwrap();
    for &beat in &grid.beats {
        let r = director.frame_at(beat + 0.01).rhythm;
        assert_eq!((r.drum, r.drum_pulse), (DrumKind::None, 0.0));
    }

    // Ağ bu şarkıya cevap veremedi (atlandı): yine davulsuz.
    drums::store(&cache, &path, stamp, Status::Skipped, &DrumHits::default()).unwrap();
    let (_skipped, spectrogram) = open(&cache);
    assert!(spectrogram.drums().is_none());

    // Arka plan analizi davul parçasını hesapladı: her vuruşta bas davul.
    let hits = DrumHits {
        kick: grid
            .beats
            .iter()
            .map(|&t| DrumHit {
                frame: (t * 100.0).round() as u32,
                strength: 0.9,
            })
            .collect(),
        ..DrumHits::default()
    };
    drums::store(&cache, &path, stamp, Status::Done, &hits).unwrap();
    let (second, spectrogram) = open(&cache);
    assert!(
        second.analysis.as_ref().unwrap().thread.is_none(),
        "önbellekten anında"
    );
    assert_eq!(spectrogram.drums().as_deref(), Some(&hits));
    let kick_at = |spectrogram: &Spectrogram| {
        let director = spectrogram.choreography().unwrap();
        let r = director.frame_at(grid.beats[6] + 0.01).rhythm;
        // Varsayılan modda nabız × vuruşun gücü.
        (
            r.drum,
            r.drum_pulse > 0.1 && (r.drum_pulse - 0.9 * r.pulse).abs() < 1e-6,
        )
    };
    assert_eq!(kick_at(&spectrogram), (DrumKind::Kick, true));

    // Eskiyen parça yenilenirken (ses yüksekliği hesabı değişti) de davul gelir.
    cache
        .lock_for_test()
        .execute("UPDATE analyses SET loudness_version = 0", [])
        .unwrap();
    let (third, spectrogram) = open(&cache);
    assert!(third.analysis.as_ref().unwrap().thread.is_some());
    assert!(wait_until_state(|| spectrogram.is_done()));
    assert_eq!(kick_at(&spectrogram), (DrumKind::Kick, true));
    std::fs::remove_file(path).ok();
}

/// Şarkı çalarken arka plan davul parçasını bitirirse vuruşlar yeniden açmayı beklemeden (bir sonraki görsel
/// karede) çalan ve sıradaki şarkıya gelir; davul paketi kaldırılınca (`drums::clear`) ikisinden de gider.
/// Eskiden yalnızca şarkı açılırken okunuyordu: biten davul ancak yeniden açılışta gelir, paket kaldırılınca çalan
/// şarkı davullu kalırdı.
#[test]
fn calarken_biten_davul_gelir_paket_kaldirilinca_gider() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    use crate::analysis::fingerprint::tests::song;
    use crate::director::DrumKind;
    let rate = 44_100;
    let samples = song(1, 120.0, 20.0, rate);
    let path = temp_path("davul-calarken.wav");
    let next = temp_path("davul-calarken-sonraki.wav");
    for p in [&path, &next] {
        write_wav(p, rate, 1, samples.len(), |f, _| samples[f]);
    }
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    player.set_next(Some(next.clone()));
    let spectrogram =
        |player: &Player, p: &Path| Arc::clone(&player.analysis_for(p).unwrap().spectrogram);
    let (now, later) = (spectrogram(&player, &path), spectrogram(&player, &next));
    assert!(wait_until_state(|| now.is_settled() && later.is_settled()));
    player.refresh_drums(); // görsel kare: kilit altında seçim, kilit dışında okuma
    assert!(now.drums().is_none() && later.drums().is_none());

    let grid = now.beat_grid().unwrap();
    let hits = DrumHits {
        kick: grid
            .beats
            .iter()
            .map(|&t| DrumHit {
                frame: (t * 100.0).round() as u32,
                strength: 0.9,
            })
            .collect(),
        ..DrumHits::default()
    };
    let kick = |s: &Spectrogram| {
        let r = s
            .choreography()
            .unwrap()
            .frame_at(grid.beats[6] + 0.01)
            .rhythm;
        r.drum == DrumKind::Kick
    };
    // Arka plan iki şarkının davulunu bitirdi: bir sonraki karede ikisine de gelir, koreografi yenilenir.
    for p in [&path, &next] {
        drums::store(&cache, p, FileStamp::of(p).unwrap(), Status::Done, &hits).unwrap();
    }
    player.refresh_drums();
    assert_eq!(now.drums().as_deref(), Some(&hits), "çalan şarkı");
    assert_eq!(later.drums().as_deref(), Some(&hits), "sıradaki şarkı");
    assert!(kick(&now) && kick(&later));

    // Paket kaldırıldı: bir sonraki karede ikisinden de gider.
    drums::clear(&cache).unwrap();
    player.refresh_drums();
    assert!(now.drums().is_none() && later.drums().is_none());
    assert!(!kick(&now) && !kick(&later));
    for p in [&path, &next] {
        std::fs::remove_file(p).ok();
    }
}

/// Davul sorgusu oynatıcı kilidi altında yapılmaz: veritabanı meşgulken (ör. kütüphane taraması yazıyor) davul
/// kayıtları değişse de görsel kare veritabanını beklemez; sorgu kilit dışında yapılır.
#[test]
fn davul_yenilemesi_kilit_altinda_veritabanini_beklemez() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-kilit-kare.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let spectrogram = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| spectrogram.is_settled()));
    let hits = DrumHits {
        kick: vec![DrumHit {
            frame: 100,
            strength: 0.9,
        }],
        ..DrumHits::default()
    };
    drums::store(&cache, &path, stamp, Status::Done, &hits).unwrap();

    let busy = cache.lock_for_test();
    let (sent, received) = std::sync::mpsc::channel();
    let refresh = std::thread::scope(|scope| {
        scope.spawn(|| {
            // Oynatıcı kilidi altında yapılanlar (`commands::visual_frame`).
            let refresh = player.drum_refresh();
            let _ = player.visual_now();
            sent.send(refresh).ok();
        });
        let waited = received.recv_timeout(Duration::from_secs(2));
        drop(busy);
        waited.expect("kilit altındaki iş veritabanını bekledi")
    });
    assert!(spectrogram.drums().is_none(), "henüz okunmadı");
    // Kilit dışında: sorgu ve koreografi.
    refresh.expect("davul kayıtları değişti").apply();
    assert_eq!(spectrogram.drums().as_deref(), Some(&hits));
    assert!(
        player.drum_refresh().is_none(),
        "aynı değişim iki kez okunmaz"
    );
    std::fs::remove_file(path).ok();
}

/// Kilit dışındaki iki davul okuması yarışırsa (kayıtlar okuma sürerken yeniden değişti) eski değişimde okunan sonuç
/// sonra gelse de yenisinin üstüne yazılmaz; okuma sürerken kayıtlar değişirse sonraki kare yeniden okur.
#[test]
fn davul_okumalari_yarisirsa_eskisi_yenisini_ezmez() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-yaris.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let spectrogram = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| spectrogram.is_settled()));
    let hits = |frame| DrumHits {
        kick: vec![DrumHit {
            frame,
            strength: 0.9,
        }],
        ..DrumHits::default()
    };
    let (old, new) = (hits(100), hits(200));

    drums::store(&cache, &path, stamp, Status::Done, &old).unwrap();
    let first = player.drum_refresh().expect("ilk değişim");
    let first = first.load(); // eski kayıt okundu, henüz uygulanmadı
    drums::store(&cache, &path, stamp, Status::Done, &new).unwrap();
    let second = player
        .drum_refresh()
        .expect("okuma sürerken değişen kayıt yeniden okunur");
    for loaded in second.load() {
        assert!(loaded.apply());
    }
    assert_eq!(spectrogram.drums().as_deref(), Some(&new));
    for loaded in first {
        assert!(!loaded.apply(), "eski okuma atılır");
    }
    assert_eq!(spectrogram.drums().as_deref(), Some(&new));
    std::fs::remove_file(path).ok();
}

/// Okuma kilit dışındayken şarkı değişirse sonuç yalnızca okunduğu şarkının (artık çalınmayan) analizine gider;
/// yeni şarkının vuruşları kendi kaydından gelir.
#[test]
fn davul_okumasi_surerken_sarki_degisirse_yeni_sarkiya_gecmez() {
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-degisen-eski.wav");
    let other = ramp_song("davul-degisen-yeni.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let old = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| old.is_settled()));
    let hits = DrumHits {
        kick: vec![DrumHit {
            frame: 100,
            strength: 0.9,
        }],
        ..DrumHits::default()
    };
    drums::store(
        &cache,
        &path,
        FileStamp::of(&path).unwrap(),
        Status::Done,
        &hits,
    )
    .unwrap();
    let refresh = player.drum_refresh().expect("değişim");

    // Kilit bırakıldı; bu arada başka şarkı açıldı (eski analiz iptal).
    player.load(&other, false).unwrap();
    let new = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(!Arc::ptr_eq(&old, &new) && old.is_cancelled());
    assert!(refresh.load().is_empty(), "artık çalınmayan şarkı okunmaz");
    assert!(wait_until_state(|| new.is_settled()));
    player.refresh_drums();
    assert!(new.drums().is_none(), "yeni şarkının davul kaydı yok");
    for p in [&path, &other] {
        std::fs::remove_file(p).ok();
    }
}

/// Sıradaki şarkı bildirilirken (oynatıcı kilidi altında) davul sorgusu yapılmaz; vuruşlar analiz bitince kilit
/// dışındaki yenilemeyle gelir.
#[test]
fn siradaki_bildirilirken_kilit_altinda_davul_sorgusu_yok() {
    use super::track_analysis::DRUM_READS;
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-kilit-calan.wav");
    let next = ramp_song("davul-kilit-siradaki.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let hits = DrumHits {
        kick: vec![DrumHit {
            frame: 50,
            strength: 0.8,
        }],
        ..DrumHits::default()
    };
    drums::store(
        &cache,
        &next,
        FileStamp::of(&next).unwrap(),
        Status::Done,
        &hits,
    )
    .unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    DRUM_READS.with(|reads| reads.set(0));
    let job = player
        .begin_next(Some(next.clone()), false)
        .expect("analiz kilit dışında başlar");
    assert_eq!(
        DRUM_READS.with(|reads| reads.get()),
        0,
        "kilit altında sorgu"
    );
    // Kilit dışında: önbellek ve davul okunur.
    player.finish_next(job.start());
    let later = Arc::clone(&player.analysis_for(&next).unwrap().spectrogram);
    assert_eq!(later.drums().as_deref(), Some(&hits), "kilit dışında gelir");
    for p in [&path, &next] {
        std::fs::remove_file(p).ok();
    }
}

// Analiz CPU işidir: bitişi süreyle değil durumla beklenir (yükte 5 sn'yi aşıyordu).
#[test]
fn sarki_haritasi_disa_aktarilir_baska_dosyaya_uygulanir_ve_kalici() {
    use crate::analysis::fingerprint::tests::song;
    use crate::analysis::map_file::{MapFile, MapStore};
    let rate = 44_100;
    let samples = song(1, 120.0, 30.0, rate);
    let original = temp_path("harita-sarki.wav");
    let copy = temp_path("harita-kopya.wav");
    for path in [&original, &copy] {
        write_wav(path, rate, 1, samples.len(), |f, _| samples[f]);
    }
    let dir = temp_path("harita-oynatici-deposu");
    let info = |path: &Path| Decoder::open(path).unwrap().info().clone();

    let mut player = Player::new();
    player.set_map_store(Arc::new(MapStore::new(dir.clone())));
    player.load(&original, false).unwrap();
    assert!(matches!(
        player.export_song_map(&info(&copy), None),
        Err(MapError::NotAnalyzed)
    ));
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| analysis.is_done()));
    let exported = player.export_song_map(&info(&original), None).unwrap();
    // Paylaşılan dosya: metin olarak gider gelir.
    let shared = MapFile::parse(&exported.to_json()).unwrap();
    // Biri tonu düzeltmiş (analizin bulduğundan farklı bir ton).
    let analysis_key = player.song_key().and_then(|k| k.key).map(|k| k.tonic);
    let corrected = analysis_key.map_or(9, |t| (t + 6) % 12);
    let edited = MapFile {
        key: Some(crate::analysis::map_file::MapKey {
            tonic: corrected,
            minor: true,
            confidence: 1.0,
        }),
        ..shared
    };

    // Aynı kaydın başka dosyası.
    player.load(&copy, false).unwrap();
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| analysis.is_done()));
    assert_eq!(player.imported_song_map(&copy), None);
    let status = player
        .import_song_map(&info(&copy), &edited, "gece.lyraska-harita.json")
        .unwrap();
    assert!(status.similarity > 0.9, "{status:?}");
    assert!(status.offset_secs.abs() < 0.02, "{status:?}");
    assert_eq!(status.source_name, "gece.lyraska-harita.json");
    assert_eq!(player.imported_song_map(&copy), Some(status.clone()));
    assert_eq!(player.song_key().unwrap().key.unwrap().tonic, corrected);

    // Program yeniden açılır: harita şarkı açılınca, analiz beklenmeden uygulanır.
    let mut reopened = Player::new();
    reopened.set_map_store(Arc::new(MapStore::new(dir.clone())));
    reopened.load(&copy, false).unwrap();
    let spectrogram = Arc::clone(&reopened.analysis.as_ref().unwrap().spectrogram);
    assert!(spectrogram.has_imported());
    assert_eq!(
        spectrogram.beat_grid().unwrap().beats.len(),
        edited.beats.len()
    );
    assert!(wait_until_state(|| spectrogram.is_done()));
    assert_eq!(reopened.imported_song_map(&copy), Some(status));
    // Kaldırınca programın analizi geri gelir; bir daha açılınca da uygulanmaz.
    reopened.remove_song_map(&copy).unwrap();
    assert_eq!(reopened.imported_song_map(&copy), None);
    assert!(!spectrogram.has_imported());
    assert_eq!(
        reopened.song_key().and_then(|k| k.key).map(|k| k.tonic),
        analysis_key
    );
    let mut again = Player::new();
    again.set_map_store(Arc::new(MapStore::new(dir.clone())));
    again.load(&copy, false).unwrap();
    assert!(!again.analysis.as_ref().unwrap().spectrogram.has_imported());

    // Başka şarkıya uygulanmaz.
    let other_samples = song(5, 120.0, 30.0, rate);
    let other = temp_path("harita-baska.wav");
    write_wav(&other, rate, 1, other_samples.len(), |f, _| {
        other_samples[f]
    });
    again.load(&other, false).unwrap();
    let analysis = Arc::clone(&again.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| analysis.is_done()));
    assert!(matches!(
        again.import_song_map(&info(&other), &edited, "gece.json"),
        Err(MapError::NoMatch(_))
    ));
    assert!(!analysis.has_imported());
    for path in [original, copy, other] {
        std::fs::remove_file(path).ok();
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn gorseller_ekolayzer_yukseltmesini_duyuldugu_gibi_gosterir() {
    use crate::audio::eq::BANDS as EQ_BANDS;
    // Yarım genlikte 1 kHz sinüs: tepe −6 dBTP; eşitleme sonrası tepeye 14 dB boşluk kalır.
    let path = temp_path("eq-yukselt.wav");
    write_wav(&path, 44_100, 1, 88_200, |frame, _| {
        0.5 * crate::audio::test_util::sine(1000.0, 44_100, frame)
    });
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| analysis.is_done()));
    player.seek(1.0).unwrap();
    let before = player.visual_now().unwrap().bands;
    let loudest = (0..BANDS)
        .max_by(|&a, &b| before[a].total_cmp(&before[b]))
        .unwrap();
    let change_db = |player: &mut Player| {
        let after = player.visual_now().unwrap().bands;
        f64::from(after[loudest] - before[loudest]) * 60.0
    };

    // 31 Hz +12 dB: boşluk yettiği için ses kısılmaz; 1 kHz görselde yerinde kalır.
    // (Eskiden ekolayzer bütün sesi 12 dB kısıyordu; görseller de öyle gösteriyordu.)
    let mut gains = [0.0; EQ_BANDS];
    gains[0] = 12.0;
    player.set_equalizer(EqSettings {
        enabled: true,
        gains_db: gains,
        ..EqSettings::default()
    });
    let change = change_db(&mut player);
    assert!(change.abs() < 1.0, "1 kHz değişimi {change:.1} dB");

    // Eşitleme kapalıyken boşluk yalnızca şarkının tepesinden (−6 dBTP) taşma korumasının
    // tavanına (−1 dBTP) kadar: yükseltmenin (eğrinin gerçek tepesi, 12 dB sürgüde ~12,7 dB)
    // boşluğu aşan kısmı için ses kısılır, görsel de öyle.
    player
        .set_playback_options(super::super::PlaybackOptions {
            normalize: false,
            ..Default::default()
        })
        .unwrap();
    let boost = -crate::audio::eq::Design::new(&gains, 44_100.0).preamp_db;
    let headroom = crate::audio::limiter::CEILING_DBTP - 20.0 * 0.5f64.log10();
    let expected = -(boost - headroom);
    let change = change_db(&mut player);
    assert!(
        (change - expected).abs() < 1.0,
        "1 kHz değişimi {change:.1} dB, beklenen {expected:.1} dB"
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn parametrik_ekolayzer_aygitin_hizinda_hesaplanir() {
    use crate::audio::peq::{DesignMethod, FilterKind, ParametricBand, ParametricSettings};
    // Denetim 3, D1-06 / DSP-02: 23 kHz'lik bant 44,1 kHz'te seste yoktu (Nyquist'in üstü), ama
    // korumaya 48 kHz'e göre 23,5 dB bildiriliyor, ses boşuna kısılıyordu. DSP-03'ten beri bant
    // 44,1 kHz'te de eteğiyle çalar; korumaya bildirilen yine çalan hızın değeri.
    let path = temp_path("parametrik-aygit-hizi.wav");
    write_wav(&path, 44_100, 1, 44_100, |frame, _| {
        0.5 * crate::audio::test_util::sine(1000.0, 44_100, frame)
    });
    let settings = ParametricSettings {
        enabled: true,
        bands: vec![ParametricBand {
            kind: FilterKind::Peaking,
            freq_hz: 23_000.0,
            gain_db: 24.0,
            q: 1.0,
            enabled: true,
        }],
        design: DesignMethod::Matched,
    };
    let mut player = Player::new();
    output::simulated::set_device_rate(Some(44_100));
    player.load(&path, false).unwrap();
    player.set_parametric(settings.clone());
    let at_44k = settings.boost_db_at(44_100.0);
    assert_eq!(player.parametric_state().boost_db, at_44k);
    assert_eq!(
        player.parametric_control.boost_db(),
        at_44k,
        "ses yolu da çalan hızın değeriyle"
    );
    // Aygıt 48 kHz'e geçince (yeni oturum) yükseltme o hızda yeniden bildirilir.
    output::simulated::set_device_rate(Some(48_000));
    player.load(&path, false).unwrap();
    let boost = settings.boost_db_at(48_000.0);
    assert!(boost > 10.0, "{boost}");
    assert!(
        (boost - at_44k).abs() > 0.1,
        "iki hız ayırt edilmeli: {boost} {at_44k}"
    );
    assert_eq!(player.parametric_control.boost_db(), boost);
    assert_eq!(player.parametric_state().boost_db, boost);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(path).ok();
}

/// İki sesin karışımındaki genlik (her biri).
const TWO_TONE_AMPLITUDE: f64 = 0.05;

/// 100 Hz ve 1 kHz'lik iki sinüsün karışımını (1 sn, stereo) `controls` ile, aygıtın
/// arabelleği gibi 512 karelik bloklar hâlinde ses yolundan geçirir. Çıkışın son yarım
/// saniyesinde iki sesin seviyesini (dB, girişe göre) döndürür: geçişler (açılış, süzgeç
/// yumuşatması) çoktan bitmiştir. Yarım saniyede iki frekans da tam tur atar (50 ve 500), bu
/// yüzden iki sinüs birbirine diktir; [`fit`] her birini ötekinden etkilenmeden ölçer.
fn heard_two_tones(controls: &RenderControls, rate: u32) -> (f64, f64) {
    use crate::audio::render::Renderer;
    use crate::audio::test_util::{fit, sine};
    let frames = rate as usize;
    let (mut producer, mut consumer) = RingBuffer::new(frames * 2);
    for frame in 0..frames {
        let value = TWO_TONE_AMPLITUDE * (sine(100.0, rate, frame) + sine(1000.0, rate, frame));
        producer.push(value).unwrap();
        producer.push(value).unwrap();
    }
    let mut renderer = Renderer::new(2, rate, controls.clone());
    let mut out = vec![0.0; frames * 2];
    for block in out.chunks_mut(512 * 2) {
        renderer.render(&mut consumer, block, false);
    }
    let left: Vec<Sample> = out.iter().step_by(2).skip(frames / 2).copied().collect();
    let level = |hz: f64| 20.0 * (fit(&left, hz, rate).0 / TWO_TONE_AMPLITUDE).log10();
    (level(100.0), level(1000.0))
}

#[test]
fn parametrik_karsilastirma_ekolayzeri_atlar_ve_esit_yukseklikte_calar() {
    use crate::audio::normalize::TrackLevels;
    use crate::audio::peq::{DesignMethod, FilterKind, ParametricBand, ParametricSettings};
    // A/B'nin oynatıcıdaki bağlantısı: karşılaştırma açılınca çalan oturumun sesi parametrik
    // ekolayzersiz, ama ekolayzerli hâliyle aynı yükseklikte çıkmalı; kapanınca ekolayzer döner.
    let rate = 44_100;
    output::simulated::set_device_rate(Some(rate));
    let path = temp_path("parametrik-ab.wav");
    write_wav(&path, rate, 2, rate as usize, |_, _| 0.0);
    let mut player = Player::new();
    // Eşitleme ilk sesi şarkının ölçümüne kadar bekletir; burada konu değil.
    player
        .set_playback_options(super::super::PlaybackOptions {
            normalize: false,
            ..Default::default()
        })
        .unwrap();
    player.load(&path, false).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        &session.shared.controls.parametric,
        &player.parametric_control
    ));
    // Çalan oturumun ses yolunun ayarları (sanal çıkış da bunlarla doldurur). Şarkı seviyeleri
    // her ölçümde aynı (bilinmiyor) kalsın: taşma korumasının düz kazancı iki tarafta aynı olur.
    let controls = RenderControls {
        levels: Arc::new(TrackLevels::new()),
        ..session.shared.controls.clone()
    };
    let one_band = |kind, freq_hz, gain_db, q| ParametricSettings {
        enabled: true,
        bands: vec![ParametricBand {
            kind,
            freq_hz,
            gain_db,
            q,
            enabled: true,
        }],
        design: DesignMethod::Matched,
    };

    // 1) 1 kHz'te +12 dB, Q 1. El hesabı (analog tepe süzgeci): merkezde tam 12 dB; on kat
    // aşağıda, 100 Hz'te |H|² = (0,99² + (0,1·A/Q)²) / (0,99² + (0,1/(A·Q))²), A = 10^(12/40)
    // → +0,16 dB. 1 kHz, 100 Hz'ten 11,84 dB yüksek çıkar. Tolerans 0,1 dB: eşlenmiş tasarım
    // 44,1 kHz'te bu frekanslarda analog eğriden bunun çok altında sapar. Düz kazançlar (taşma
    // koruması, karşılaştırma telafisi) iki sesi birlikte değiştirir, farkı değiştirmez.
    let eq_tilt = 12.0 - 0.16;
    player.set_parametric(one_band(FilterKind::Peaking, 1000.0, 12.0, 1.0));
    let (low, high) = heard_two_tones(&controls, rate);
    assert!(
        (high - low - eq_tilt).abs() < 0.1,
        "ekolayzerli: 1 kHz 100 Hz'ten {:.2} dB yüksek, beklenen {eq_tilt:.2}",
        high - low
    );
    assert!(!player.parametric_state().comparing);

    // Karşılaştırma: ekolayzer atlanır, iki ses girişteki gibi eşit. Tolerans 0,05 dB: bu
    // tarafta ses yolu yalnızca düz kazançtır, fark sıfır olmalı (hesap kayan noktada).
    player.set_parametric_compare(true);
    let (low, high) = heard_two_tones(&controls, rate);
    assert!(
        (high - low).abs() < 0.05,
        "karşılaştırma: 1 kHz 100 Hz'ten {:.2} dB yüksek, ekolayzer atlanmadı",
        high - low
    );
    assert!(player.parametric_state().comparing);

    // Kapatınca ekolayzer geri gelir.
    player.set_parametric_compare(false);
    let (low, high) = heard_two_tones(&controls, rate);
    assert!(
        (high - low - eq_tilt).abs() < 0.1,
        "karşılaştırma kapalı: fark {:.2} dB, beklenen {eq_tilt:.2}",
        high - low
    );
    assert!(!player.parametric_state().comparing);

    // 2) Eşit yükseklik. En alt frekansta (10 Hz) +6 dB'lik raf duyulan bandın tamamını 6 dB
    // yükseltir: ekolayzerli ses müzikte de 1 kHz'te de 6 dB yüksektir, karşılaştırma tarafı da
    // aynı yükseklikte çalmalı. Raf yalnızca ~40 Hz altında 6 dB'den azdır; orada K ağırlığı
    // (38 Hz yüksek geçiren) ve pembe gürültüdeki payı (10 oktavdan biri) küçük olduğu için
    // telafi 6 dB'den en çok birkaç yüzde bir dB ayrılır. Tolerans 0,1 dB.
    player.set_parametric(one_band(FilterKind::HighShelf, 10.0, 6.0, 0.707));
    let (_, with_eq) = heard_two_tones(&controls, rate);
    player.set_parametric_compare(true);
    let (_, compared) = heard_two_tones(&controls, rate);
    assert!(
        (compared - with_eq).abs() < 0.1,
        "1 kHz: ekolayzerli {with_eq:.2} dB, karşılaştırma {compared:.2} dB"
    );
    reset_device();
    std::fs::remove_file(path).ok();
}

#[test]
fn arayuzdeki_ekolayzer_korumasi_aygitin_hizinda() {
    use crate::audio::eq::{EqState, BANDS as EQ_BANDS};
    // Bağımsız inceleme: eğrinin tepesi hıza bağlı; arayüzdeki koruma ses yolundaki gibi
    // aygıtın hızında hesaplanır (bu ayarda 48 ile 192 kHz arası 3,5 dB).
    output::simulated::set_device_rate(Some(192_000));
    let path = temp_path("eq-aygit-hizi.wav");
    write_wav(&path, 44_100, 1, 44_100, |frame, _| {
        0.5 * crate::audio::test_util::sine(1000.0, 44_100, frame)
    });
    let mut player = Player::new();
    // Eşitleme kapalı: boşluk yalnızca şarkının kendi tepesinden gelir (−6,02 dBTP → 5,02 dB);
    // açıkken 13 dB boşluk bu eğriyi iki hızda da tamamen karşılardı (koruma 0, iddia boş kalırdı).
    player
        .set_playback_options(super::super::PlaybackOptions {
            normalize: false,
            ..Default::default()
        })
        .unwrap();
    player.load(&path, false).unwrap();
    let gains: [f64; EQ_BANDS] = [
        -12.0, 12.0, -12.0, 12.0, -12.0, -12.0, -12.0, 12.0, -12.0, 12.0,
    ];
    let settings = player.set_equalizer(EqSettings {
        enabled: true,
        gains_db: gains,
        ..EqSettings::default()
    });
    // Koruma şarkının ölçümüne bağlıdır ve ölçüm arka plandaki analizden gelir: beklenen ile
    // oynatıcının değeri aynı ölçümle karşılaştırılsın diye analiz bitip ses yoluna geçene kadar
    // beklenir (yoksa ölçüm iki okuma arasında gelebilir: CI'da 0 ile −12,47 dB, 12 Kasım 2026).
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| analysis.is_done()));
    assert!(wait_until_state(|| player
        .current_level()
        .is_some_and(|l| l.bass_peaks.is_some())));
    let level = player.current_level().unwrap();
    assert!((level.headroom_db - 5.02).abs() < 0.1, "{level:?}");
    let expected = EqState::at_rate(
        settings,
        level.headroom_db,
        level.bass_peaks.as_ref(),
        Some(192_000.0),
    );
    let at_display_rate =
        EqState::at_rate(settings, level.headroom_db, level.bass_peaks.as_ref(), None);
    assert!(
        (expected.preamp_db - at_display_rate.preamp_db).abs() > 1.0,
        "iddia hıza bağlı olmalı: 192 kHz {:.2}, 48 kHz {:.2}",
        expected.preamp_db,
        at_display_rate.preamp_db
    );
    assert_eq!(player.equalizer_state().preamp_db, expected.preamp_db);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(path).ok();
}

#[test]
fn esitleme_calan_sarkiyi_olcer_ve_kapatinca_kalkar() {
    use crate::audio::loudness::TARGET_LUFS;
    // Yarım genlikte 1 kHz sinüs: −6 LUFS, tepe −6 dBTP.
    let path = temp_path("esitleme.wav");
    write_wav(&path, 44_100, 1, 44_100 * 3, |frame, _| {
        0.5 * crate::audio::test_util::sine(1000.0, 44_100, frame)
    });
    let mut player = Player::new();
    assert!(player.playback_options().normalize, "varsayılan açık");
    player.load(&path, false).unwrap();
    let analysis = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until(|| analysis.measured_loudness().is_some()));
    let loudness = analysis.loudness().unwrap();
    assert!(
        (loudness.integrated_lufs + 6.02).abs() < 0.1,
        "{loudness:?}"
    );

    // Çalan şarkı −14 LUFS'e kısılır; ekolayzer için sınırlayıcının tavanına (−1 dBTP) 13 dB boşluk kalır.
    let gain = player.status().output.unwrap().normalization_db.unwrap();
    assert!((gain - (TARGET_LUFS - loudness.integrated_lufs)).abs() < 1e-9);
    assert!(
        (player.headroom_db() - 13.0).abs() < 0.1,
        "{}",
        player.headroom_db()
    );
    let session = player.session.as_ref().unwrap();
    assert!(
        session.shared.controls.levels.is_known(0),
        "ses yoluna yazıldı"
    );
    // Tam analiz bitince bas tepeleri de ses yoluna geçer (taşma koruması için).
    assert!(wait_until(|| analysis.is_done()));
    player.status();
    let session = player.session.as_ref().unwrap();
    assert!(session.shared.controls.levels.has_bass_peaks(0));
    assert!(player.equalizer_state().preamp_db <= 0.0);

    // Sarma yeni oturum açar: ölçüm baştan bilinir, ilk ses beklemez.
    player.seek(1.0).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(session.shared.controls.levels.is_known(0));
    assert!(Arc::ptr_eq(
        &session.shared.controls.loudness,
        &player.loudness
    ));

    // Kapatınca kazanç kalkar; boşluk yalnızca şarkının kendi tepesinden gelir (−6,02 dBTP → 5,02 dB).
    player
        .set_playback_options(super::super::PlaybackOptions {
            normalize: false,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(player.status().output.unwrap().normalization_db, None);
    assert!(
        (player.headroom_db() - 5.02).abs() < 0.1,
        "{}",
        player.headroom_db()
    );
    std::fs::remove_file(path).ok();
}

/// Sanal aygıt: paylaşımlı modda 48 kHz; özel modda verilen biçim.
fn exclusive_device(format: Option<output::IntFormat>, busy: bool) {
    output::simulated::set_device_rate(Some(48_000));
    output::simulated::set_exclusive(format, busy);
}

fn reset_device() {
    output::simulated::set_device_rate(None);
    output::simulated::set_exclusive(None, false);
}

fn bit_perfect(on: bool) -> super::super::PlaybackOptions {
    super::super::PlaybackOptions {
        bit_perfect: on,
        ..Default::default()
    }
}

#[test]
fn bit_perfect_aygiti_sarkinin_hizinda_ozel_modda_acar() {
    exclusive_device(Some(output::IntFormat::new(32, 24)), false);
    let path = temp_path("bit-perfect.wav");
    write_wav(&path, 44_100, 2, 44_100 * 2, |frame, channel| {
        0.3 * crate::audio::test_util::sine(440.0 + 110.0 * channel as f64, 44_100, frame)
    });
    let mut player = Player::new();
    player.set_playback_options(bit_perfect(true)).unwrap();
    assert!(player.playback_options().bit_perfect);
    assert!(
        player.playback_options().normalize,
        "eşitleme ayarı korunur"
    );
    player.load(&path, false).unwrap();

    let output = player.status().output.unwrap();
    assert!(output.bit_perfect);
    assert_eq!(
        output.sample_rate, 44_100,
        "aygıtın 48 kHz'i değil, şarkının hızı"
    );
    assert!(!output.resampled);
    assert_eq!(output.bit_depth, Some(24));
    assert_eq!(output.notice, None);
    assert_eq!(output.normalization_db, None, "ses işlenmez");
    let session = player.session.as_ref().unwrap();
    assert!(session.shared.controls.bit_perfect);

    // Kapatınca aygıt paylaşımlı modda yeniden açılır; şarkı kaldığı yerde bekler.
    player.seek(1.0).unwrap();
    player.set_playback_options(bit_perfect(false)).unwrap();
    assert_eq!(player.state(), PlaybackState::Paused);
    assert!((player.status().position_secs - 1.0).abs() < 1e-9);
    let output = player.status().output.unwrap();
    assert!(!output.bit_perfect);
    assert_eq!(output.sample_rate, 48_000);
    assert!(output.resampled);
    assert_eq!(output.bit_depth, None);
    assert!(!player.session.as_ref().unwrap().shared.controls.bit_perfect);
    reset_device();
    std::fs::remove_file(path).ok();
}

#[test]
fn bit_perfect_aygit_sarkidan_dar_bit_derinligindeyse_acilmaz_ve_nedenini_soyler() {
    // Aygıt özel modda yalnızca 16 bit kabul ediyor; 24 bit şarkı orada bit bit aynı çıkamaz.
    exclusive_device(Some(output::IntFormat::new(16, 16)), false);
    let path = temp_path("bit-perfect-24.wav");
    crate::audio::test_util::write_wav_bits(&path, 44_100, 2, 24, 44_100, |frame, _| {
        0.3 * crate::audio::test_util::sine(440.0, 44_100, frame)
    });
    let mut player = Player::new();
    player.set_playback_options(bit_perfect(true)).unwrap();
    player.load(&path, false).unwrap();
    let output = player.status().output.unwrap();
    assert!(
        !output.bit_perfect,
        "16 bit aygıtta 24 bit şarkı bit-perfect sayılmaz"
    );
    assert_eq!(output.bit_depth, None);
    let notice = output.notice.unwrap();
    assert!(
        notice.contains("24 bit") && notice.contains("16 bit"),
        "{notice}"
    );
    assert!(!player.session.as_ref().unwrap().shared.controls.bit_perfect);

    // Aynı şarkı 24 bit kabul eden aygıtta bit-perfect açılır.
    exclusive_device(Some(output::IntFormat::new(32, 24)), false);
    player.load(&path, false).unwrap();
    let output = player.status().output.unwrap();
    assert!(output.bit_perfect);
    assert_eq!(output.bit_depth, Some(24));
    reset_device();
    std::fs::remove_file(path).ok();
}

#[test]
fn bit_perfect_acilamazsa_normal_yoldan_calar_ve_nedenini_soyler() {
    let path = ramp_song("bit-perfect-yok.wav");
    let mut player = Player::new();
    player.set_playback_options(bit_perfect(true)).unwrap();

    // Aygıt bu biçimi özel modda desteklemiyor.
    exclusive_device(None, false);
    player.load(&path, true).unwrap();
    let output = player.status().output.unwrap();
    assert!(!output.bit_perfect);
    assert_eq!(output.sample_rate, 48_000, "Lyraska'nın dönüştürücüsüyle");
    let notice = output.notice.unwrap();
    assert!(notice.contains("desteklemiyor"), "{notice}");
    assert!(!player.session.as_ref().unwrap().shared.controls.bit_perfect);

    // Destekliyor ama aygıtı başka program tutuyor: akış açılamaz, yine çalar.
    exclusive_device(Some(output::IntFormat::new(16, 16)), true);
    player.load(&path, true).unwrap();
    let output = player.status().output.unwrap();
    assert!(!output.bit_perfect);
    let notice = output.notice.unwrap();
    assert!(notice.contains("başka bir program"), "{notice}");
    assert!(matches!(
        player.state(),
        PlaybackState::Playing | PlaybackState::Ended
    ));
    reset_device();
    std::fs::remove_file(path).ok();
}

#[test]
fn bit_perfect_hizi_farkli_siradaki_sarkiya_bosluksuz_gecilmez() {
    exclusive_device(Some(output::IntFormat::new(16, 16)), false);
    // 3 saniyelik şarkılar: 2 saniyelik tampona sığmasınlar, sıradaki zamanında bilinsin.
    let song = |name: &str, rate: u32| {
        let path = temp_path(name);
        write_wav(&path, rate, 1, rate as usize * 3, |_, _| 0.1);
        path
    };
    let a = song("bp-a.wav", 8_000);
    let same = song("bp-ayni.wav", 8_000);
    let other = song("bp-farkli.wav", 16_000);
    let mut player = Player::new();
    player.set_playback_options(bit_perfect(true)).unwrap();

    // Aynı hızdaki şarkıya akış kesilmeden geçilir.
    player.load(&a, true).unwrap();
    player.set_next(Some(same.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.status().track.unwrap().path, same);

    // Hızı farklı şarkı dönüştürülmez: oturum biter, arayüz sıradakini kendi hızında açar.
    player.load(&a, true).unwrap();
    player.set_next(Some(other.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.status().track.unwrap().path, a);
    player.load(&other, true).unwrap();
    assert_eq!(player.status().output.unwrap().sample_rate, 16_000);
    reset_device();
    for path in [a, same, other] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn bit_perfect_bit_derinligi_buyuk_siradaki_sarkiya_bosluksuz_gecilmez() {
    // Denetim 3, RTS-03: aygıt özel modda yalnızca 16 bit kabul ediyor. 24 bitlik şarkı ilk şarkı
    // olarak bit-perfect açılmaz; 16 bitlik şarkının ardından sıradaki olarak da akışa eklenmemeli
    // (alt 8 biti yuvarlanır, ekran "bit-perfect, 16 bit" derdi).
    exclusive_device(Some(output::IntFormat::new(16, 16)), false);
    let first = temp_path("bp-16.wav");
    write_wav(&first, 8_000, 1, 8_000 * 3, |_, _| 0.1);
    let deep = temp_path("bp-24.wav");
    crate::audio::test_util::write_wav_bits(&deep, 8_000, 1, 24, 8_000 * 3, |_, _| 0.1);
    let mut player = Player::new();
    player.set_playback_options(bit_perfect(true)).unwrap();

    player.load(&deep, false).unwrap();
    assert!(
        !player.status().output.unwrap().bit_perfect,
        "ilk şarkıda denetleniyor"
    );

    player.load(&first, true).unwrap();
    assert!(player.status().output.unwrap().bit_perfect);
    player.set_next(Some(deep.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    // Oturum biter; arayüz sıradakini kendi biçiminde açar (bit-perfect değil, nedeniyle).
    assert_eq!(player.status().track.unwrap().path, first);
    player.load(&deep, true).unwrap();
    assert!(!player.status().output.unwrap().bit_perfect);
    reset_device();
    for path in [first, deep] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn bit_perfect_zinciri_dosyadaki_tamsayilari_aynen_aygita_verir() {
    use crate::audio::render::Renderer;
    // 16 bitlik stereo dosya; değerler tam ölçek dahil bütün aralığa yayılır.
    let path = temp_path("bit-perfect-zincir.wav");
    let (rate, frames) = (44_100u32, 6_000usize);
    let value = |frame: usize, channel: usize| {
        ((frame * 7_919 + channel * 104_729) % 65_535) as f64 / 32_767.0 - 1.0
    };
    write_wav(&path, rate, 2, frames, value);
    // `write_wav`'ın yazdığı tamsayılar.
    let expected: Vec<i16> = (0..frames)
        .flat_map(|f| (0..2).map(move |c| (value(f, c) * 32_767.0).round() as i16))
        .collect();

    // Çözme → dönüştürücü (aynı hız: dokunmaz) → halka tampon → ses çıkışı → aygıt.
    let mut decoder = Decoder::open(&path).unwrap();
    let mut converter = Converter::new(rate, 2, rate, 2).unwrap();
    let (mut producer, mut consumer) = RingBuffer::new(frames * 2);
    while let Some(chunk) = decoder.next_chunk().unwrap() {
        for &sample in converter.process(chunk).unwrap() {
            producer.push(sample).unwrap();
        }
    }
    let controls = RenderControls {
        eq: Arc::new(EqControl::new(EqSettings {
            enabled: true,
            gains_db: [6.0; crate::audio::eq::BANDS],
            ..EqSettings::default()
        })),
        loudness: Arc::new(LoudnessControl::new(true)),
        bit_perfect: true,
        ..RenderControls::default()
    };
    let mut renderer = Renderer::new(2, rate, controls);
    let latency = renderer.latency_frames();
    let mut out = vec![0.0; (frames + latency) * 2];
    renderer.render(&mut consumer, &mut out, false);

    let format = output::IntFormat::new(32, 24);
    let mut bytes = [0u8; 4];
    // Açılış geçişinden (10 ms) sonrası taşma korumasının gecikmesi kadar kayık.
    let fade = (rate as usize / 100 + 1) * 2;
    for (i, &want) in expected.iter().enumerate().skip(fade) {
        format.encode(out[latency * 2 + i], &mut bytes);
        assert_eq!(
            i32::from_le_bytes(bytes),
            i32::from(want) << 16,
            "{i}. örnek değişti"
        );
    }
    std::fs::remove_file(path).ok();
}

// --- Görseller için dalga biçimi dokunuşu (MilkDrop) ---

use super::super::loudness::Loudness;
use super::super::waveform::{to_byte, TAP_FRAMES, WAVEFORM_BYTES, WINDOW};
use crate::visual_bridge::{visual_offset_secs, DISPLAY_LEAD_SECONDS, MAX_AUDIO_DELAY_MS};

/// Kazancı 0 dB yapan ölçüm (−14 LUFS).
const NEUTRAL: Loudness = Loudness {
    integrated_lufs: -14.0,
    true_peak_dbtp: -6.0,
};

/// Şarkıları (boşluksuz sırayla, en çok iki) `device_rate` hızındaki stereo akışa çözer ve
/// halka tamponu sonuna kadar boşaltır; dalga biçimi dokunuşu dolmuş ortak durumu döndürür.
fn decode_all(songs: &[&Path], device_rate: u32) -> Arc<SharedState> {
    let decoder = Decoder::open(songs[0]).unwrap();
    let info = decoder.info().clone();
    let converter = Converter::new(info.sample_rate, info.channels, device_rate, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: device_rate,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    shared.set_next(songs.get(1).map(|p| p.to_path_buf()));
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        if consumer.pop().is_err() {
            std::thread::yield_now();
        }
    }
    handle.join().unwrap();
    shared
}

/// Bir pencerenin sol kanalı.
fn left(bytes: &[u8]) -> &[u8] {
    &bytes[WINDOW..2 * WINDOW]
}

#[test]
fn dalga_bicimi_sinusun_periyodunu_ve_kare_kare_surekliligini_korur() {
    // 48 kHz aygıt, 441 Hz sinüs: 44,1 kHz'te periyot tam 100 örnek.
    let wave = |frame: usize, amp: f64| {
        amp * (2.0 * std::f64::consts::PI * 441.0 * frame as f64 / 48_000.0).sin()
    };
    let path = temp_path("dalga-sinus.wav");
    write_wav(&path, 48_000, 2, 48_000, |f, ch| {
        wave(f, if ch == 0 { 0.5 } else { 0.25 })
    });
    let shared = decode_all(&[&path], 48_000);
    shared.controls.levels.set_loudness(0, Some(NEUTRAL));

    // 0,5. saniye (48 kHz'te 24000. kare = 44,1 kHz'te 22050. örnek): pencere o anla biter.
    let first = shared.waveform_at(24_000, 0.0).unwrap();
    assert_eq!(first.len(), WAVEFORM_BYTES);
    let start = 22_050 - (WINDOW - 1);
    for k in 0..WINDOW {
        let t = (start + k) as f64 / 44_100.0;
        let value = (2.0 * std::f64::consts::PI * 441.0 * t).sin();
        let expect = [0.375 * value, 0.5 * value, 0.25 * value].map(to_byte);
        for (channel, want) in expect.iter().enumerate() {
            let got = first[channel * WINDOW + k];
            assert!(
                got.abs_diff(*want) <= 1,
                "kanal {channel}, örnek {k}: {got} != {want}"
            );
        }
    }
    // Periyot 100 örnek.
    let l = left(&first);
    for k in 0..WINDOW - 100 {
        assert!(l[k].abs_diff(l[k + 100]) <= 1, "örnek {k}");
    }
    // Bir sonraki ekran karesi (1/60 sn = 48 kHz'te 800 kare, 44,1 kHz'te 735 örnek):
    // pencere tam o kadar kayar, örtüşen kısım bayt bayt aynı (faz sürekli).
    let next = shared.waveform_at(24_800, 0.0).unwrap();
    for channel in 0..3 {
        let a = &first[channel * WINDOW..(channel + 1) * WINDOW];
        let b = &next[channel * WINDOW..(channel + 1) * WINDOW];
        assert_eq!(&b[..WINDOW - 735], &a[735..], "kanal {channel}");
    }
    std::fs::remove_file(path).ok();
}

#[test]
fn dalga_bicimi_sessizlikte_hep_128() {
    let path = temp_path("dalga-sessiz.wav");
    write_wav(&path, 44_100, 2, 20_000, |_, _| 0.0);
    let shared = decode_all(&[&path], 48_000);
    // Ölçülmemiş şarkı (varsayılan kazanç) da sessizliği değiştirmez; şarkı sonundan
    // sonrası da sessizlik.
    for heard in [0, 10_000, 21_000, 40_000] {
        let bytes = shared.waveform_at(heard, 0.0).unwrap();
        assert!(bytes.iter().all(|&b| b == 128), "{heard}");
    }
    std::fs::remove_file(path).ok();
}

#[test]
fn dalga_bicimi_bosluksuz_geciste_tam_sinirda_degisir() {
    // A: +0,25 (3000 kare), B: −0,25 (2000 kare); 44,1 kHz aygıt. B'nin eşitleme kazancı
    // +6 dB: hem dalga hem kazanç akışın 3000. karesinde değişmeli.
    let a = temp_path("dalga-gecis-a.wav");
    let b = temp_path("dalga-gecis-b.wav");
    write_wav(&a, 44_100, 2, 3_000, |_, _| 0.25);
    write_wav(&b, 44_100, 2, 2_000, |_, _| -0.25);
    let shared = decode_all(&[&a, &b], 44_100);
    assert_eq!(shared.segments.lock().unwrap()[1].first_output_frame, 3_000);
    let levels = &shared.controls.levels;
    levels.set_loudness(0, Some(NEUTRAL));
    levels.set_loudness(
        1,
        Some(Loudness {
            integrated_lufs: -20.0,
            true_peak_dbtp: -10.0,
        }),
    );
    let quantized = 8_192.0 / 32_767.0;
    let gain = 10f64.powf(6.0 / 20.0);
    let bytes = shared.waveform_at(3_500, 0.0).unwrap();
    let first = 3_500 - (WINDOW - 1);
    let boundary = 3_000 - first;
    let l = left(&bytes);
    assert!(l[..boundary].iter().all(|&v| v == to_byte(quantized)));
    assert!(l[boundary..]
        .iter()
        .all(|&v| v == to_byte(-quantized * gain)));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn dalga_bicimi_ses_gecikmesi_kadar_geriden_okunur() {
    let path = temp_path("dalga-gecikme.wav");
    write_wav(&path, 48_000, 2, 48_000, |f, _| {
        0.5 * (2.0 * std::f64::consts::PI * 441.0 * f as f64 / 48_000.0).sin()
    });
    let shared = decode_all(&[&path], 48_000);
    shared.controls.levels.set_loudness(0, Some(NEUTRAL));
    // 100 ms ses gecikmesi: pencere duyulandan 100 ms (48 kHz'te 4800 kare) önce biter.
    let heard = 24_080;
    let delayed = shared.waveform_at(heard, visual_offset_secs(100)).unwrap();
    let earlier = shared
        .waveform_at(heard - 4_800, visual_offset_secs(0))
        .unwrap();
    assert_eq!(delayed, earlier);
    let undelayed = shared.waveform_at(heard, visual_offset_secs(0)).unwrap();
    assert_ne!(delayed, undelayed);
    std::fs::remove_file(path).ok();
}

#[test]
fn dalga_dokunusu_yeterince_uzun() {
    // Okunan pencerenin en eski örneği (ses gecikmesi + 1024 örnek geride) ile yazılan uç
    // (halka tampon + aygıt arabelleği ~100 ms + ekran gecikmesi ileride) arası payla sığmalı.
    let span_secs =
        RING_SECONDS as f64 + 0.1 + f64::from(MAX_AUDIO_DELAY_MS) / 1000.0 + DISPLAY_LEAD_SECONDS;
    let needed = span_secs * 44_100.0 + WINDOW as f64;
    assert!(
        TAP_FRAMES as f64 >= 1.25 * needed,
        "{TAP_FRAMES} < {needed}"
    );
}

#[test]
fn dalga_dokunusu_en_uzun_ekran_gecikmesine_de_yeter() {
    // Arayüz ağır sahnede kare süresini 250 ms'ye kadar gönderebilir: pencere yine halkada.
    let lead = crate::visual_bridge::MAX_DISPLAY_LEAD_SECONDS;
    let span_secs = RING_SECONDS as f64 + 0.1 + f64::from(MAX_AUDIO_DELAY_MS) / 1000.0 + lead;
    let needed = span_secs * 44_100.0 + WINDOW as f64;
    assert!(
        TAP_FRAMES as f64 >= 1.25 * needed,
        "{TAP_FRAMES} < {needed}"
    );
}

/// 8 kHz mono, 30 sn: ilk 10 sn −0,5, sonrası +0,5 (dalganın işareti konumu söyler).
fn split_song(name: &str) -> PathBuf {
    let path = temp_path(name);
    write_wav(&path, 8_000, 1, 240_000, |frame, _| {
        if frame < 80_000 {
            -0.5
        } else {
            0.5
        }
    });
    path
}

#[test]
fn dalga_bicimi_sarinca_eski_konumu_hic_gostermez() {
    let path = split_song("dalga-sarma.wav");
    let mut player = Player::new();
    assert_eq!(player.visual_waveform(), None, "şarkı yokken boş");
    player.load(&path, true).unwrap();
    // Başta yalnızca eksi örnekler (eşitleme kazancı işareti değiştirmez).
    assert!(wait_until(|| player
        .visual_waveform()
        .is_some_and(|w| w.iter().any(|&b| b < 128))));
    player.seek(10.05).unwrap();
    // Sarmadan sonra hiçbir pencerede sarmadan önceki (eksi) örnek yok; yeni konumun artı
    // örnekleri hemen görünür.
    let mut seen_new = false;
    for _ in 0..50 {
        let Some(bytes) = player.visual_waveform() else {
            continue;
        };
        assert!(bytes.iter().all(|&b| b >= 128), "eski konumdan örnek");
        seen_new |= bytes.iter().any(|&b| b > 128);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(seen_new);
    std::fs::remove_file(path).ok();
}

#[test]
fn dalga_bicimi_cok_geriden_okununca_da_delik_yok() {
    // En büyük ses gecikmesinde (400 ms) çalarken okunan pencere tamamen dolu: halka
    // tampon önden giderken dokunuş eski örnekleri silmemiş olmalı.
    let path = split_song("dalga-delik.wav");
    let mut player = Player::new();
    player.set_audio_delay_ms(MAX_AUDIO_DELAY_MS);
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs >= 1.0));
    let bytes = player.visual_waveform().unwrap();
    assert!(bytes.iter().all(|&b| b < 128), "pencerede boşluk");
    std::fs::remove_file(path).ok();
}

#[test]
fn dalga_bicimi_duraklatinca_ve_sarki_bitince_sessiz() {
    let path = ramp_song("dalga-durum.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    assert_eq!(player.visual_waveform(), Some(vec![128; WAVEFORM_BYTES]));
    player.play().unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.visual_waveform(), Some(vec![128; WAVEFORM_BYTES]));
    std::fs::remove_file(path).ok();
}

// --- "Kendi resmin" sahnesinin spektrum çubukları ---

/// Çubuğun (bas solda, doğrusal frekans) hangi frekansta olduğu: en güçlü çubuğun sırası.
fn loudest_bar(levels: &[f32]) -> usize {
    levels
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i)
}

#[test]
fn spektrum_bas_sesini_kendi_cubugunda_ve_duyulan_anda_gosterir() {
    // 48 kHz aygıt; ilk 1 sn 60 Hz, sonrası 80 Hz sinüs (çubuğu doldurmayan genlikte).
    let path = temp_path("spektrum-bas.wav");
    write_wav(&path, 48_000, 2, 96_000, |f, _| {
        let hz = if f < 48_000 { 60.0 } else { 80.0 };
        0.02 * (2.0 * std::f64::consts::PI * hz * f as f64 / 48_000.0).sin()
    });
    let shared = decode_all(&[&path], 48_000);
    shared.controls.levels.set_loudness(0, Some(NEUTRAL));
    let first = shared.spectrum_at(24_000, 0.0).unwrap();
    let second = shared.spectrum_at(72_000, 0.0).unwrap();
    assert_eq!(first.len(), spectrum::BARS);
    let (a, b) = (loudest_bar(&first), loudest_bar(&second));
    // Doğrusal eksende 9,9 Hz aralık: 60 Hz 4., 80 Hz 6. çubuk.
    assert_eq!((a, b), (4, 6), "60 Hz {a}, 80 Hz {b}");
    // Pencere duyulan ana ortalanır: geçişten 30 ms önce hâlâ 60 Hz baskın.
    let before = shared.spectrum_at(48_000 - 1_440, 0.0).unwrap();
    assert!(before[a] > before[b], "{} {}", before[a], before[b]);
    // Kazanç uygulanır: şarkı 20 dB yüksek ölçülmüşse çubuk kısalır.
    shared.controls.levels.set_loudness(
        0,
        Some(Loudness {
            integrated_lufs: 6.0,
            true_peak_dbtp: -6.0,
        }),
    );
    let quiet = shared.spectrum_at(24_000, 0.0).unwrap();
    assert!(quiet[a] < first[a], "{} {}", quiet[a], first[a]);
    std::fs::remove_file(path).ok();
}

#[test]
fn spektrum_sarki_yokken_bos_duraklatinca_ve_bitince_sifir() {
    let path = ramp_song("spektrum-durum.wav");
    let mut player = Player::new();
    assert_eq!(player.visual_spectrum(), None, "şarkı yokken boş");
    player.load(&path, false).unwrap();
    assert_eq!(player.visual_spectrum(), Some(vec![0.0; spectrum::BARS]));
    player.play().unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.visual_spectrum(), Some(vec![0.0; spectrum::BARS]));
    std::fs::remove_file(path).ok();
}

#[test]
fn spektrum_calarken_ses_gorunur() {
    let path = split_song("spektrum-calar.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs >= 0.5));
    let levels = player.visual_spectrum().unwrap();
    assert_eq!(levels.len(), spectrum::BARS);
    assert!(levels.iter().all(|v| (0.0..=1.0).contains(v)));
    std::fs::remove_file(path).ok();
}

#[test]
fn duyulan_sayac_olculdugu_anla_birlikte_okunur() {
    // Söz zamanlaması: arayüz konumu, çıkışın sayacı ölçtüğü ana bağlar.
    let shared = SharedState::new(false, test_segment(), RenderControls::default());
    assert_eq!(shared.heard_with_time(), (0, None)); // henüz ölçülmedi
    let before = unix_micros();
    shared.record_heard(8_000, true);
    let after = unix_micros();
    let (heard, at) = shared.heard_with_time();
    assert_eq!(heard, 8_000);
    let at = at.unwrap();
    assert!(before <= at && at <= after, "{before} ≤ {at} ≤ {after}");
    // Sayaç geri gitmez (aygıt tamponunun tahmini); an yine güncellenir.
    std::thread::sleep(Duration::from_millis(2));
    shared.record_heard(4_000, true);
    let (heard, later) = shared.heard_with_time();
    assert_eq!(heard, 8_000);
    assert!(later.unwrap() > at);
    // Konum ölçüm anıyla: 8000 kare = 8 kHz'de 1 sn.
    let (_, seconds, timed) = shared.now_playing_timed().unwrap();
    assert!((seconds - 1.0).abs() < 1e-12);
    assert_eq!(timed, later);
}

#[test]
fn yazilirken_okunan_cift_tutarli() {
    // Yazan iş parçacığı sayacı ve anı sürekli yeniler; okuyan hiçbir zaman yarım yazılmış çifti
    // (yeni sayaç + 0 an) almamalı; an bilindiğinde sayaçla birlikte ileri gitmeli.
    let shared = Arc::new(SharedState::new(
        false,
        test_segment(),
        RenderControls::default(),
    ));
    shared.record_heard(1, false);
    let writer = {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            for frames in 2..200_000u64 {
                shared.record_heard(frames, false);
            }
        })
    };
    let mut last = (0u64, 0u64);
    let mut timed = 0;
    while !writer.is_finished() {
        let (heard, at) = shared.heard_with_time();
        if let Some(at) = at {
            timed += 1;
            assert!(at > 0);
            assert!(
                heard >= last.0 && at >= last.1,
                "geri gitti: {last:?} → ({heard}, {at})"
            );
            last = (heard, at);
        }
    }
    writer.join().unwrap();
    assert!(timed > 0);
}

#[test]
fn durum_konumun_olculdugu_ani_bildirir() {
    let path = ramp_song("olcum-ani.wav");
    let mut player = Player::new();
    player.load(&path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.05));
    let status = player.status();
    let at = status.position_at_ms.expect("çalarken ölçüm anı bilinir");
    let read = status.read_at_ms.expect("durumun okunduğu an bilinir");
    assert!(
        at <= read && read <= unix_micros() as f64 / 1000.0 + 1.0,
        "{at} ≤ {read}"
    );
    // Sanal çıkış birkaç ms'de bir yazar: ölçüm sorgudan kısa süre önce. Eskiliği sorgunun KENDİ
    // okuma anına (`read`) göre ölçeriz: testin sorgudan önce aldığı bir saat okumasına bağlamak
    // yanlıştır, çünkü çıkış iş parçacığı o okuma ile `status()` arasında yeni ölçüm yazabilir
    // (yükte test iş parçacığı orada kesintiye uğrar) ve ölçüm "öncekinden sonra" olur.
    assert!(read - at < 500.0, "an {at}, sorgu {read}");
    player.stop().unwrap();
    assert_eq!(player.status().position_at_ms, None);
    std::fs::remove_file(path).ok();
}

// --- Akıllı geçiş (Faz 6, 1. bölüm): iki şarkı üst üste, eşit güçlü geçiş ---

/// `seconds` saniyelik geçiş ayarı ve (istenirse) eşitleme ile çözme ayarları.
fn crossfading(seconds: u8, normalize: bool) -> RenderControls {
    RenderControls {
        crossfade: Arc::new(crate::audio::crossfade::CrossfadeControl::new(seconds)),
        loudness: Arc::new(crate::audio::normalize::LoudnessControl::new(normalize)),
        ..RenderControls::default()
    }
}

/// `songs[0]`'ı çalan, `songs[1]`'i sıradaki şarkı olarak `rate` hızındaki stereo akışa çözer;
/// halka tampona giden bütün örnekleri ve ortak durumu döndürür.
fn decode_with(
    songs: &[&Path],
    rate: u32,
    controls: RenderControls,
    next_analysis: Option<Arc<Spectrogram>>,
) -> (Vec<Sample>, Arc<SharedState>) {
    let decoder = Decoder::open(songs[0]).unwrap();
    let info = decoder.info().clone();
    let converter = Converter::new(info.sample_rate, info.channels, rate, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: rate,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    let next = songs.get(1).map(|p| p.to_path_buf());
    if let (Some(path), Some(analysis)) = (&next, next_analysis) {
        shared.set_next_analysis(Some((path.clone(), analysis)));
    }
    shared.set_next(next);
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    (received, shared)
}

/// Dosyanın bütün örnekleri (dönüştürmeden).
fn decoded(path: &Path) -> Vec<Sample> {
    let mut decoder = Decoder::open(path).unwrap();
    let mut samples = Vec::new();
    while let Some(chunk) = decoder.next_chunk().unwrap() {
        samples.extend_from_slice(chunk);
    }
    samples
}

/// 8 kHz stereo sinüs şarkısı (sağ kanal yarı genlikte).
fn tone_song(name: &str, freq: f64, frames: usize) -> PathBuf {
    let path = temp_path(name);
    write_wav(&path, 8_000, 2, frames, |frame, channel| {
        let gain = if channel == 0 { 0.5 } else { 0.25 };
        gain * crate::audio::test_util::sine(freq, 8_000, frame)
    });
    path
}

/// WAV dosyasının başına albüm etiketi ekler (ID3v2.4: TALB albüm, TPE1 sanatçı, TRCK şarkı
/// numarası; symphonia dosya başındaki ID3v2'yi her biçimde okur, WAV'ın INFO öbeğini okumaz).
fn tag_wav(path: &Path, album: &str, track: u32) {
    let mut frames = Vec::new();
    let fields = [
        (b"TALB", album.to_owned()),
        (b"TPE1", "Sanatçı".to_owned()),
        (b"TRCK", track.to_string()),
    ];
    for (id, value) in fields {
        let mut text = vec![3u8]; // UTF-8
        text.extend_from_slice(value.as_bytes());
        assert!(text.len() < 128, "boyut 7 bitlik tek baytta");
        frames.extend_from_slice(id);
        frames.extend_from_slice(&(text.len() as u32).to_be_bytes());
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(&text);
    }
    assert!(frames.len() < 128);
    let mut bytes = b"ID3\x04\x00\x00\x00\x00\x00".to_vec();
    bytes.push(frames.len() as u8);
    bytes.extend_from_slice(&frames);
    bytes.extend_from_slice(&std::fs::read(path).unwrap());
    std::fs::write(path, bytes).unwrap();
}

/// Ardışık iki karenin aynı kanaldaki en büyük farkı: tık ölçüsü.
fn largest_step(samples: &[Sample], channels: usize) -> f64 {
    let frames: Vec<&[Sample]> = samples.chunks_exact(channels).collect();
    frames
        .windows(2)
        .flat_map(|w| w[0].iter().zip(w[1]).map(|(a, b)| (b - a).abs()))
        .fold(0.0, f64::max)
}

fn worst_difference(got: &[Sample], want: &[Sample]) -> f64 {
    assert_eq!(got.len(), want.len());
    got.iter()
        .zip(want)
        .map(|(g, w)| (g - w).abs())
        .fold(0.0, f64::max)
}

#[test]
fn gecis_kapaliyken_akis_bugunku_bosluksuz_akisla_bit_bit_ayni() {
    let a = tone_song("gecis-kapali-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-kapali-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    // Kapalı (varsayılan): halka tampona giden akış iki şarkının art arda örnekleriyle bit bit aynı.
    let (received, shared) = decode_with(&[&a, &b], 8_000, RenderControls::default(), None);
    assert!(received == expected, "geçiş kapalıyken akış değişti");
    assert_eq!(crate::audio::PlaybackOptions::default().crossfade_secs, 0);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 24_000);
    assert_eq!(segments[1].start_frame, 0);
    assert!(!shared.controls.levels.is_blended(1));
    // Eşitleme açıkken de aynı (kazanç oranı yalnızca geçişte kullanılır).
    let (received, _) = decode_with(&[&a, &b], 8_000, crossfading(0, true), None);
    assert!(received == expected);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn albumun_sirasiyla_sonraki_sarkisina_gecis_yapilmaz_bosluksuz_kalir() {
    let a = tone_song("gecis-album-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-album-b.wav", 660.0, 20_000);
    tag_wav(&a, "Kesintisiz Albüm", 1);
    tag_wav(&b, "Kesintisiz Albüm", 2);
    let info = Decoder::open(&b).unwrap().info().clone();
    assert_eq!(info.album.as_deref(), Some("Kesintisiz Albüm"));
    assert_eq!(info.track_number, Some(2));
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let (received, shared) = decode_with(&[&a, &b], 8_000, crossfading(1, false), None);
    assert!(received == expected, "albüm sırası boşluksuz kalmalı");
    assert!(!shared.controls.levels.is_blended(1));
    // Albüm sırası değilse (geriye doğru) geçiş yapılır.
    let (received, shared) = decode_with(&[&b, &a], 8_000, crossfading(1, false), None);
    assert_eq!(received.len(), (24_000 + 20_000 - 8_000) * 2);
    assert!(shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn gecis_acikken_son_saniyeler_esit_gucle_ust_uste_biner() {
    // A: 3 sn 440 Hz, B: 2,5 sn 660 Hz; geçiş 1 sn (8000 kare).
    let a = tone_song("gecis-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-b.wav", 660.0, 20_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let (received, shared) = decode_with(&[&a, &b], 8_000, crossfading(1, false), None);
    let len = 8_000;
    // Üst üste binen kısım tam geçişin uzunluğu: akış ikisinin toplamından o kadar kısa.
    assert_eq!(received.len(), (24_000 + 20_000 - len) * 2);
    let start = 24_000 - len;
    let mut expected = xa[..start * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[start * 2..],
        &xb[..len * 2],
        2,
        len / 2,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xb[len * 2..]);
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "karışım eşit güçlü eğriden {worst} sapıyor");
    // Enerji eşit güçlü eğriyi izler: iki ilintisiz sinüsün toplam gücü geçiş boyunca sabit
    // (her 50 ms'lik pencerede ±0,5 dB).
    let rms = |samples: &[Sample]| {
        let left: Vec<f64> = samples.iter().step_by(2).copied().collect();
        (left.iter().map(|v| v * v).sum::<f64>() / left.len() as f64).sqrt()
    };
    let reference = rms(&xa[..len * 2]);
    for window in (start..start + len).step_by(400) {
        let level = rms(&received[window * 2..(window + 400) * 2]);
        let db = 20.0 * (level / reference).log10();
        assert!(db.abs() < 0.5, "{window}. karede güç {db:.2} dB değişti");
    }
    // Tık yok: hiçbir yerde iki şarkının kendi en büyük adımlarının toplamından büyük sıçrama yok.
    let bound = largest_step(&xa, 2) + largest_step(&xb, 2);
    assert!(largest_step(&received, 2) <= bound + 1e-9);
    // Çalan şarkı geçişin ortasında değişir; B'nin konumu orada geçişin yarısı.
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].first_output_frame, (start + len / 2) as u64);
    assert_eq!(segments[1].start_frame, (len / 2) as u64);
    assert!(shared.controls.levels.is_blended(1));
    shared
        .output_heard
        .store((start + len / 2 - 1) as u64, Ordering::Release);
    assert_eq!(
        shared.now_playing().unwrap().0.path,
        PathBuf::from("deneme.wav")
    );
    shared
        .output_heard
        .store((start + len / 2 + 800) as u64, Ordering::Release);
    let (track, seconds) = shared.now_playing().unwrap();
    assert_eq!(track.path, b);
    assert!((seconds - 0.6).abs() < 1e-9, "{seconds}");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn gecis_yeniden_orneklenen_sarkilarda_da_aygitin_hizinda_karisir() {
    // 44,1 kHz stereo ve 32 kHz mono şarkılar, 48 kHz aygıt: ikisi de kendi dönüştürücüsüyle
    // aygıtın hızına ve kanal sayısına çevrilir, karışım aygıtın karesiyle hizalı.
    let wave = |freq: f64, rate: u32| {
        move |frame: usize, _| 0.4 * crate::audio::test_util::sine(freq, rate, frame)
    };
    let a = temp_path("gecis-hiz-a.wav");
    let b = temp_path("gecis-hiz-b.wav");
    write_wav(&a, 44_100, 2, 44_100 * 3, wave(300.0, 44_100));
    write_wav(&b, 32_000, 1, 32_000 * 3, wave(500.0, 32_000));
    let (received, shared) = decode_with(&[&a, &b], 48_000, crossfading(1, false), None);
    let convert = |path: &Path| {
        let mut decoder = Decoder::open(path).unwrap();
        let info = decoder.info().clone();
        let mut converter = Converter::new(info.sample_rate, info.channels, 48_000, 2).unwrap();
        let mut out = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            out.extend_from_slice(converter.process(chunk).unwrap());
        }
        out.extend_from_slice(converter.finish().unwrap());
        out
    };
    let (xa, xb) = (convert(&a), convert(&b));
    assert_eq!(xa.len(), 144_000 * 2);
    assert_eq!(received.len(), xa.len() + xb.len() - 48_000 * 2);
    let start = 144_000 - 48_000;
    let mut expected = xa[..start * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[start * 2..],
        &xb[..96_000],
        2,
        24_000,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xb[96_000..]);
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-9, "{worst}");
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, (start + 24_000) as u64);
    // B'nin konumu kendi hızında: 24 000 aygıt karesi = 0,5 sn = 16 000 şarkı karesi.
    assert_eq!(segments[1].start_frame, 16_000);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

fn measured(lufs: f64, peak: f64) -> Arc<Spectrogram> {
    let spectrogram = Spectrogram::new();
    spectrogram.set_measured_loudness(Some(crate::audio::loudness::Loudness {
        integrated_lufs: lufs,
        true_peak_dbtp: peak,
    }));
    spectrogram
}

#[test]
fn geciste_iki_sarki_da_kendi_esitleme_kazanciyla_ve_tiksiz_duyulur() {
    // A yüksek kaydedilmiş (−8 LUFS → −6 dB), B sessiz (−20 LUFS → +6 dB). Ses iş parçacığı her
    // karede tek kazanç uygular; karışımdaki oran sayesinde duyulan ses iki şarkının kendi
    // seviyesinde eşit güçlü geçiştir, orta noktada sıçrama yoktur.
    let a = tone_song("gecis-kazanc-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-kazanc-b.wav", 660.0, 20_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let controls = crossfading(1, true);
    controls.levels.set_loudness(
        0,
        Some(crate::audio::loudness::Loudness {
            integrated_lufs: -8.0,
            true_peak_dbtp: 0.0,
        }),
    );
    let levels = Arc::clone(&controls.levels);
    let (received, _shared) = decode_with(&[&a, &b], 8_000, controls, Some(measured(-20.0, -12.0)));
    // Çözme tarafı gelen şarkının ölçümünü sıradakinin analizinden yazdı, oranı kaydetti.
    assert!(levels.is_final(1));
    let ratio = levels.blend_ratio(1);
    assert!((20.0 * ratio.log10() - 12.0).abs() < 1e-9, "{ratio}");
    // Ses iş parçacığı gibi: her 10 ms'de hedefler güncellenir, her karede kazanç.
    let mut leveler = crate::audio::normalize::Leveler::new(8_000, &levels, true);
    let mut heard = Vec::with_capacity(received.len());
    for (index, frame) in received.chunks_exact(2).enumerate() {
        if index % 80 == 0 {
            leveler.begin_block(&levels, true, 0.0, Default::default());
        }
        let gain = leveler.next_gain(&levels, true);
        heard.extend(frame.iter().map(|v| v * gain));
    }
    let (ga, gb) = (10f64.powf(-6.0 / 20.0), 10f64.powf(6.0 / 20.0));
    let len = 8_000;
    let start = 24_000 - len;
    for frame in 0..received.len() / 2 {
        for channel in 0..2 {
            let i = frame * 2 + channel;
            let want = if frame < start {
                ga * xa[i]
            } else if frame < start + len {
                let (fade_out, fade_in) = crate::audio::crossfade::gains(frame - start, len);
                ga * fade_out * xa[i] + gb * fade_in * xb[i - start * 2]
            } else {
                gb * xb[i - start * 2]
            };
            assert!(
                (heard[i] - want).abs() < 1e-9,
                "kare {frame}: {} != {want}",
                heard[i]
            );
        }
    }
    let bound = ga * largest_step(&xa, 2) + gb * largest_step(&xb, 2);
    assert!(largest_step(&heard, 2) <= bound + 1e-9);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// 8 kHz mono, `seconds` saniyelik sinüs şarkısı (sanal 48 kHz aygıtta çalınır).
fn player_song(name: &str, freq: f64, seconds: usize) -> PathBuf {
    let path = temp_path(name);
    write_wav(&path, 8_000, 1, 8_000 * seconds, |frame, _| {
        0.3 * crate::audio::test_util::sine(freq, 8_000, frame)
    });
    path
}

fn crossfade_options(seconds: u8) -> super::super::PlaybackOptions {
    super::super::PlaybackOptions {
        crossfade_secs: seconds,
        ..Default::default()
    }
}

#[test]
fn geciste_calan_sarki_ortada_degisir_konum_dogru_bildirilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-konum-a.wav", 440.0, 4);
    let b = player_song("gecis-konum-b.wav", 660.0, 4);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    assert_eq!(player.playback_options().crossfade_secs, 2);
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    // A'nın son 2 sn'si B'nin ilk 2 sn'siyle üst üste: çalan şarkı ortada (A'nın 3., B'nin 1.
    // saniyesinde) değişir.
    let mut last_a = 0.0;
    let mut first_b = None;
    assert!(wait_until(|| {
        let status = player.status();
        match status.track {
            Some(track) if track.path == b => {
                first_b = Some((status.position_secs, status.gapless_count));
                true
            }
            _ => {
                last_a = status.position_secs;
                false
            }
        }
    }));
    let (position, count) = first_b.unwrap();
    assert!(
        last_a <= 3.0 + 1e-9 && last_a > 2.8,
        "A'nın son konumu {last_a}"
    );
    assert!(
        (1.0..1.2).contains(&position),
        "B'nin ilk konumu {position}"
    );
    assert_eq!(count, 1, "arayüz geçişi sayaçtan anlar");
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 144_000);
    assert_eq!(segments[1].start_frame, 8_000);
    // Görseller de aynı anda yeni şarkının analizine geçer.
    player.visual_now();
    assert_eq!(player.analysis.as_ref().unwrap().path, b);
    // B sonuna kadar çalar; toplam süre 4 + 4 − 2 sn.
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert!((status.position_secs - 4.0).abs() < 1e-9);
    assert_eq!(status.underruns, 0);
    assert_eq!(shared.output_heard.load(Ordering::Acquire), 288_000);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn geciste_sarinca_gecis_sarilan_yerden_kisalarak_ya_da_hic_olmadan_surer() {
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-sarma-a.wav", 440.0, 4);
    let b = player_song("gecis-sarma-b.wav", 660.0, 4);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    // Geçişin ilk yarısına (A'nın 2,5. saniyesi) sarılır: çalan şarkı hâlâ A. A'nın kalanı (1,5 sn)
    // B'nin başıyla üst üste biner; çalan şarkı yine ortada değişir.
    player.seek(2.5).unwrap();
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until(|| shared.segments.lock().unwrap().len() == 2));
    let status = player.status();
    assert_eq!(status.track.as_ref().unwrap().path, a);
    assert!((status.position_secs - 2.5).abs() < 1e-9);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 36_000);
    assert_eq!(segments[1].start_frame, 6_000);
    player.play().unwrap();
    assert!(wait_until(|| player
        .status()
        .track
        .is_some_and(|t| t.path == b)));
    // Geçişin ikinci yarısında (çalan şarkı B) sarılır: B tek başına, sarılan yerden çalar.
    player.seek(1.0).unwrap();
    let status = player.status();
    assert_eq!(status.track.as_ref().unwrap().path, b);
    assert!(
        (status.position_secs - 1.0).abs() < 0.06,
        "{}",
        status.position_secs
    );
    assert_eq!(
        player
            .session
            .as_ref()
            .unwrap()
            .shared
            .segments
            .lock()
            .unwrap()
            .len(),
        1
    );
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.status().track.unwrap().path, b);
    // Durdurma geçişte de çalan şarkının başına döner.
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player
        .status()
        .track
        .is_some_and(|t| t.path == b)));
    player.stop().unwrap();
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert_eq!(status.position_secs, 0.0);
    assert_eq!(status.state, PlaybackState::Paused);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn bit_perfect_acikken_gecis_yapilmaz() {
    exclusive_device(Some(output::IntFormat::new(16, 16)), false);
    let a = player_song("gecis-bp-a.wav", 440.0, 3);
    let b = player_song("gecis-bp-b.wav", 660.0, 3);
    let mut player = Player::new();
    player
        .set_playback_options(super::super::PlaybackOptions {
            crossfade_secs: 2,
            ..bit_perfect(true)
        })
        .unwrap();
    player.load(&a, true).unwrap();
    assert!(player.status().output.unwrap().bit_perfect);
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert_eq!(player.status().track.unwrap().path, b);
    // Örnekler değişmeden gider: B, A'nın bittiği karede başlar (boşluksuz), üst üste binme yok.
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 24_000);
    assert_eq!(segments[1].start_frame, 0);
    assert!(!shared.controls.levels.is_blended(1));
    assert_eq!(shared.output_heard.load(Ordering::Acquire), 48_000);
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn siranin_album_bilgisi_gecisi_kapatir_etiketsizde_kapatmaz() {
    // Arayüz sıranın albüm sırası olduğunu bildirdiyse (albüm eşitlemesiyle aynı bilgi) aynı
    // albümün ardışık şarkısında geçiş yapılmaz; tekrar açıkken sondan başa dönüşte de (şarkı
    // çiftinin numarası azalsa da).
    let a = tone_song("gecis-sira-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-sira-b.wav", 660.0, 20_000);
    tag_wav(&a, "Konser", 1);
    tag_wav(&b, "Konser", 2);
    let mut expected = decoded(&b);
    expected.extend(decoded(&a));
    let controls = crossfading(1, false);
    controls.loudness.set_album_in_order(true);
    let (received, shared) = decode_with(&[&b, &a], 8_000, controls, None);
    assert!(received == expected, "albüm sırası boşluksuz kalmalı");
    assert!(!shared.controls.levels.is_blended(1));
    // Etiketsiz dosyalar: sıra bilgisi açık olsa da aynı albüm sayılmaz, geçiş yapılır.
    let x = tone_song("gecis-sira-x.wav", 440.0, 24_000);
    let y = tone_song("gecis-sira-y.wav", 660.0, 20_000);
    assert_eq!(Decoder::open(&x).unwrap().info().album, None);
    let controls = crossfading(1, false);
    controls.loudness.set_album_in_order(true);
    let (received, shared) = decode_with(&[&x, &y], 8_000, controls, None);
    assert_eq!(received.len(), (24_000 + 20_000 - 8_000) * 2);
    assert!(shared.controls.levels.is_blended(1));
    for path in [a, b, x, y] {
        std::fs::remove_file(path).ok();
    }
}

/// Ses iş parçacığı gibi: her 10 ms'de hedefler güncellenir, her karede kazanç uygulanır.
fn through_leveler(
    received: &[Sample],
    levels: &crate::audio::normalize::TrackLevels,
) -> Vec<Sample> {
    let mut leveler = crate::audio::normalize::Leveler::new(8_000, levels, true);
    let mut heard = Vec::with_capacity(received.len());
    for (index, frame) in received.chunks_exact(2).enumerate() {
        if index % 80 == 0 {
            leveler.begin_block(levels, true, 0.0, Default::default());
        }
        let gain = leveler.next_gain(levels, true);
        heard.extend(frame.iter().map(|v| v * gain));
    }
    heard
}

#[test]
fn geciste_her_kapsamda_iki_sarki_da_kendi_kapsaminin_kazanciyla_duyulur() {
    use crate::audio::loudness::Loudness;
    use crate::audio::LoudnessScope;
    // A: şarkı −8 LUFS (−6 dB), albümü −11 LUFS (−3 dB). B: şarkı −20 LUFS (+6 dB), albümü
    // −17 LUFS (+3 dB). Albüm değerleri oynatıcının bulduğu yerde (`AlbumGains`); A'nınki oturum
    // başında yazılmış (`Session::start` gibi), B'ninkini karıştırırken çözme tarafı yazar.
    let a = tone_song("gecis-kapsam-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-kapsam-b.wav", 660.0, 20_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let album_a = Loudness {
        integrated_lufs: -11.0,
        true_peak_dbtp: -1.0,
    };
    let album_b = Loudness {
        integrated_lufs: -17.0,
        true_peak_dbtp: -6.0,
    };
    for (scope, in_order, b_album, (ga_db, gb_db)) in [
        (LoudnessScope::Track, false, Some(album_b), (-6.0, 6.0)),
        (LoudnessScope::Album, false, Some(album_b), (-3.0, 3.0)),
        // B'nin albümü henüz bütünüyle ölçülmedi: B kendi şarkı kazancıyla çalar.
        (LoudnessScope::Album, false, None, (-3.0, 6.0)),
        // Akıllı, sıra albüm sırası değil: şarkı kazancı.
        (LoudnessScope::Smart, false, Some(album_b), (-6.0, 6.0)),
        // Akıllı, sıra albüm sırası (arayüz bildirdi): albüm kazancı. Etiketsiz dosyalar aynı albüm
        // sayılmadığı için geçiş yine yapılır (sıra bilgisi eskimiş olabilir).
        (LoudnessScope::Smart, true, Some(album_b), (-3.0, 3.0)),
    ] {
        let controls = crossfading(1, true);
        controls.loudness.set_scope(scope);
        controls.loudness.set_album_in_order(in_order);
        let now = Instant::now();
        controls.album_gains.put(&a, Some(album_a), now);
        controls.album_gains.put(&b, b_album, now);
        let levels = Arc::clone(&controls.levels);
        levels.set_album_mode(controls.loudness.album_active());
        levels.set_album_loudness(0, album_a);
        levels.set_loudness(
            0,
            Some(Loudness {
                integrated_lufs: -8.0,
                true_peak_dbtp: 0.0,
            }),
        );
        let (received, _shared) =
            decode_with(&[&a, &b], 8_000, controls, Some(measured(-20.0, -12.0)));
        assert!(levels.is_blended(1), "{scope:?}/{in_order}: geçiş yapıldı");
        let ratio_db = 20.0 * levels.blend_ratio(1).log10();
        assert!(
            (ratio_db - (gb_db - ga_db)).abs() < 1e-9,
            "{scope:?}/{in_order}: oran {ratio_db} dB"
        );
        let heard = through_leveler(&received, &levels);
        let (ga, gb) = (10f64.powf(ga_db / 20.0), 10f64.powf(gb_db / 20.0));
        let len = 8_000;
        let start = 24_000 - len;
        for frame in 0..received.len() / 2 {
            for channel in 0..2 {
                let i = frame * 2 + channel;
                let want = if frame < start {
                    ga * xa[i]
                } else if frame < start + len {
                    let (fade_out, fade_in) = crate::audio::crossfade::gains(frame - start, len);
                    ga * fade_out * xa[i] + gb * fade_in * xb[i - start * 2]
                } else {
                    gb * xb[i - start * 2]
                };
                assert!(
                    (heard[i] - want).abs() < 1e-9,
                    "{scope:?}/{in_order}, kare {frame}: {} != {want}",
                    heard[i]
                );
            }
        }
        let bound = ga * largest_step(&xa, 2) + gb * largest_step(&xb, 2);
        assert!(
            largest_step(&heard, 2) <= bound + 1e-9,
            "{scope:?}/{in_order}: tık"
        );
    }
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Şarkıları sırayla (`songs[0]` çalan; her biri akışa eklenince sıradaki bildirilir) `rate`
/// hızındaki stereo akışa çözer; halka tampona giden örnekleri ve ortak durumu döndürür.
fn decode_queue(
    songs: &[&Path],
    rate: u32,
    controls: RenderControls,
) -> (Vec<Sample>, Arc<SharedState>) {
    let decoder = Decoder::open(songs[0]).unwrap();
    let info = decoder.info().clone();
    let converter = Converter::new(info.sample_rate, info.channels, rate, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: rate,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(songs.get(1).map(|p| p.to_path_buf()));
    let mut announced = 1;
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        let attached = shared.segments.lock().unwrap().len();
        if attached > announced && announced + 1 < songs.len() {
            announced += 1;
            shared.set_next(Some(songs[announced].to_path_buf()));
        }
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    (received, shared)
}

#[test]
fn gecisten_kisa_sarki_yarisinda_girer_yarisinda_sonrakine_gecer() {
    // A 3 sn, B 0,5 sn, C 2 sn; geçiş 1 sn. B geçişten kısa: A→B geçişi B'nin yarısına kısalır,
    // B→C geçişi de (A→B bitmeden başlamaz). Üç şarkı sırayla, hiç örnek kaybolmadan.
    let a = tone_song("gecis-kisa-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-kisa-b.wav", 660.0, 4_000);
    let c = tone_song("gecis-kisa-c.wav", 550.0, 16_000);
    let (xa, xb, xc) = (decoded(&a), decoded(&b), decoded(&c));
    let (received, shared) = decode_queue(&[&a, &b, &c], 8_000, crossfading(1, false));
    assert_eq!(
        received.len(),
        (24_000 + 4_000 - 2_000 + 16_000 - 2_000) * 2
    );
    let mut expected = xa[..22_000 * 2].to_vec();
    let mut ab = xa[22_000 * 2..].to_vec();
    crate::audio::crossfade::mix_in_place(&mut ab, &xb[..2_000 * 2], 2, 1_000, 1.0);
    expected.extend_from_slice(&ab);
    crate::audio::crossfade::mix(
        &xb[2_000 * 2..],
        &xc[..2_000 * 2],
        2,
        1_000,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xc[2_000 * 2..]);
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "{worst}");
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 3);
    assert_eq!(
        (segments[1].first_output_frame, segments[1].start_frame),
        (23_000, 1_000)
    );
    assert_eq!(
        (segments[2].first_output_frame, segments[2].start_frame),
        (25_000, 1_000)
    );
    assert!(shared.controls.levels.is_blended(1) && shared.controls.levels.is_blended(2));
    // Yeniden örneklenen akışta da (8 → 12 kHz) dönüştürücü iki kez boşaltılmaz: uzunluk tam.
    let (received, shared) = decode_queue(&[&a, &b, &c], 12_000, crossfading(1, false));
    assert_eq!(
        received.len(),
        (36_000 + 6_000 - 3_000 + 24_000 - 3_000) * 2
    );
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 34_500);
    assert_eq!(segments[2].first_output_frame, 37_500);
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn geciste_durdurup_sarinca_siradaki_ve_sayac_tutarli() {
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-tutarli-a.wav", 440.0, 4);
    let b = player_song("gecis-tutarli-b.wav", 660.0, 4);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    // Karışımın ilk yarısında (A'nın 2–3. saniyesi; B duyulmaya başladı, çalan hâlâ A) durdurulur.
    assert!(wait_until(|| {
        let status = player.status();
        status.track.is_some_and(|t| t.path == a) && status.position_secs > 2.2
    }));
    player.stop().unwrap();
    let status = player.status();
    assert_eq!(status.track.as_ref().unwrap().path, a);
    assert_eq!(status.position_secs, 0.0);
    assert_eq!(status.state, PlaybackState::Paused);
    assert_eq!(status.gapless_count, 0, "B çalan şarkı olmadı");
    assert_eq!(
        player.next_path.as_deref(),
        Some(b.as_path()),
        "B sırada kalır"
    );
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    {
        // Yarım karışım yeni oturuma geçmez: yeni oturum A'nın başından tek parçayla başlar. Duraklatılmış
        // oturumda da çözme ilerler; A'nın sonuna varınca B, yeni oturumdaki geçişin kendi yerinde
        // (A'nın 2. saniyesinden sonra) gelecekteki bir parça olarak eklenebilir. Bu doğru davranış ve
        // zamanlamaya bağlı (yavaş makinede test geç kalır); denetlenen, durdurulan karışımın
        // taşınmamasıdır (Windows CI'da görüldü, 11 Kasım 2026).
        let segments = shared.segments.lock().unwrap();
        assert_eq!(
            segments[0].info.path, a,
            "yarım karışım yeni oturuma geçmez"
        );
        assert_eq!(segments[0].first_output_frame, 0);
        assert_eq!(segments[0].start_frame, 0);
        assert!(segments.len() <= 2, "yarım karışım yeni oturuma geçmez");
        if let Some(next) = segments.get(1) {
            assert_eq!(next.info.path, b);
            assert!(
                next.first_output_frame >= 2 * 48_000,
                "B yalnızca yeni geçişin kendi yerinde gelir, durdurulan karışımdan değil"
            );
        }
    }
    // Yeniden çalınca geçiş baştan, tam olarak yapılır.
    player.play().unwrap();
    assert!(wait_until(|| player
        .status()
        .track
        .is_some_and(|t| t.path == b)));
    assert_eq!(player.status().gapless_count, 1);
    assert!(shared.controls.levels.is_blended(1));
    // İkinci yarıda (çalan B) sarılır: sayaç geri gitmez, B yeniden "sıradaki" olmaz.
    player.seek(1.5).unwrap();
    let status = player.status();
    assert_eq!(status.track.as_ref().unwrap().path, b);
    assert_eq!(status.gapless_count, 1);
    assert_eq!(player.next_path, None, "B çalındı, sıradan düştü");
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert_eq!(status.gapless_count, 1);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn album_kapsaminda_siradakinin_album_degeri_onceden_bulunur() {
    // Geçişte çözme tarafı gelen şarkının albüm değerini `AlbumGains`'ten okur (önbelleğe
    // erişimi yok): oynatıcı sıradaki şarkınınkini önceden bulur.
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    {
        let conn = cache.lock_for_test();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        let v = crate::analysis::cache::VERSIONS;
        for (path, lufs) in [("n1", -12.0), ("n2", -16.0)] {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, album, album_artist, artist,
                     duration_secs, codec, sample_rate, channels, file_size, modified, sort_key,
                     search)
                 VALUES (1, ?1, ?1, 'Gece', NULL, 'Kuş', 60.0, 'flac', 48000, 2, 1, 1, '', '')",
                rusqlite::params![path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels,
                     meters, onset, spectrum_version, rhythm_version, loudness_version,
                     bass_version, key_version, loudness_lufs, true_peak_dbtp)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', ?2, ?3, ?4, ?5, ?6, ?7, -1.0)",
                rusqlite::params![path, v.spectrum, v.rhythm, v.loudness, v.bass, v.key, lufs],
            )
            .unwrap();
        }
    }
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    let next = PathBuf::from("n1");
    player.next_path = Some(next.clone());
    player
        .loudness
        .set_scope(crate::audio::LoudnessScope::Track);
    player.sync_levels();
    assert_eq!(
        player.album_gains.get(&next),
        None,
        "şarkı kapsamında gerekmez"
    );
    player
        .loudness
        .set_scope(crate::audio::LoudnessScope::Album);
    player.sync_levels();
    let album = player.album_gains.get(&next).expect("albüm değeri bulundu");
    assert!((album.integrated_lufs + 14.0).abs() < 0.5, "{album:?}");
}

#[test]
fn geciste_bekletilen_son_bellek_sinirini_asmaz() {
    use crate::audio::crossfade::MAX_HOLD_SAMPLES;
    let shared = SharedState::new(false, test_segment(), crossfading(10, false));
    let spec = |sample_rate, channels| OutputSpec {
        sample_rate,
        channels,
        mode: OutputMode::Shared,
    };
    // Olağan aygıtta tam 10 sn.
    assert_eq!(
        hold_samples(shared.controls.crossfade.snapshot(), spec(48_000, 2)),
        960_000
    );
    // 192 kHz 7.1'de 10 sn 15,4 milyon örnek (123 MB) olurdu: sınırda kalır, tam karelerle.
    let samples = hold_samples(shared.controls.crossfade.snapshot(), spec(192_000, 8));
    assert!(
        samples <= MAX_HOLD_SAMPLES && samples.is_multiple_of(8),
        "{samples}"
    );
    assert!(samples > MAX_HOLD_SAMPLES - 8);
    // Kuyruk her eklemeden sonra bekletilenden fazlasını tutmaz (en eskiler akışa geçer).
    let mut hold = crate::audio::crossfade::TailHold::default();
    let mut out = Vec::new();
    let chunk = vec![0.0; 8 * 4_096];
    for _ in 0..200 {
        hold.push(&chunk, samples, &mut out);
        assert!(hold.len() <= samples);
        out.clear();
    }
    // Bit-perfect'te hiç bekletilmez.
    let exclusive = OutputSpec {
        mode: OutputMode::Exclusive(crate::audio::output::IntFormat::new(32, 32)),
        ..spec(48_000, 2)
    };
    assert_eq!(
        hold_samples(shared.controls.crossfade.snapshot(), exclusive),
        0
    );
}

/// Arayüz gibi çalar: sıradaki şarkı ancak bir önceki "çalan şarkı" olunca (sınır duyulunca)
/// bildirilir (`usePlayback`: `upcoming` çalan şarkıdan hesaplanır). Duyulan şarkıları sırayla ve
/// son durumu döndürür.
fn play_announcing_when_heard(
    player: &mut Player,
    songs: &[&Path],
) -> (Vec<PathBuf>, PlaybackStatus) {
    player.load(songs[0], true).unwrap();
    player.set_next(songs.get(1).map(|p| p.to_path_buf()));
    let mut heard = vec![songs[0].to_path_buf()];
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let status = player.status();
        if let Some(track) = &status.track {
            if heard.last() != Some(&track.path) {
                heard.push(track.path.clone());
                // Şimdi çalan şarkının ardındaki bildirilir.
                player.set_next(songs.get(heard.len()).map(|p| p.to_path_buf()));
            }
        }
        if status.state == PlaybackState::Ended || Instant::now() > deadline {
            return (heard, status);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn geciste_kisa_sarkidan_sonraki_sinir_duyulunca_bildirilse_de_zincir_kopmaz() {
    // B (3 sn) geçişten (2 sn) sonra yalnızca 1 sn tek başına çalar; çözme iş parçacığı onun
    // sonuna, arayüz C'yi bildirmeden çok önce varır. Bekletilen son C'yi bekler: zincir kopmaz.
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-zincir-a.wav", 440.0, 4);
    let b = player_song("gecis-zincir-b.wav", 660.0, 3);
    let c = player_song("gecis-zincir-c.wav", 550.0, 3);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    let (heard, status) = play_announcing_when_heard(&mut player, &[&a, &b, &c]);
    assert_eq!(heard, [a.clone(), b.clone(), c.clone()]);
    assert_eq!(status.state, PlaybackState::Ended);
    assert_eq!(status.gapless_count, 2);
    assert_eq!(status.underruns, 0);
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(shared.controls.levels.is_blended(1) && shared.controls.levels.is_blended(2));
    output::simulated::set_device_rate(None);
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn gecis_acikken_albumun_kisa_sarkisi_sinir_duyulunca_bildirilse_de_bosluksuz_surer() {
    // Albüm sırası (geçiş yapılmaz, boşluksuz): B 3 sn. Geçiş ayarı açıkken her şarkının sonu
    // bekletilir; arayüz C'yi B duyulunca bildirse de albüm bölünmez.
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-album-zincir-a.wav", 440.0, 4);
    let b = player_song("gecis-album-zincir-b.wav", 660.0, 3);
    let c = player_song("gecis-album-zincir-c.wav", 550.0, 3);
    for (path, track) in [(&a, 1), (&b, 2), (&c, 3)] {
        tag_wav(path, "Konser", track);
    }
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.set_album_in_order(true);
    let (heard, status) = play_announcing_when_heard(&mut player, &[&a, &b, &c]);
    assert_eq!(heard, [a.clone(), b.clone(), c.clone()]);
    assert_eq!(status.state, PlaybackState::Ended);
    assert_eq!(status.gapless_count, 2);
    assert_eq!(status.underruns, 0);
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(!shared.controls.levels.is_blended(1) && !shared.controls.levels.is_blended(2));
    // Boşluksuz: toplam süre 4 + 3 + 3 sn.
    assert_eq!(shared.output_heard.load(Ordering::Acquire), 10 * 48_000);
    output::simulated::set_device_rate(None);
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn alinmis_ama_henuz_duyulmamis_siradaki_yeniden_bildirilince_iki_kez_calmaz() {
    // Geçiş açıkken çözme sıradakini şarkı sınırından N + 2 sn önce alır. Arayüz bu arada aynı
    // şarkıyı yeniden bildirirse (sıra düzenlendi, aynı şarkıya dönüldü) şarkı akışta zaten var:
    // ikinci kez sıraya girmez.
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-cift-a.wav", 440.0, 6);
    let b = player_song("gecis-cift-b.wav", 660.0, 3);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until(|| shared.segments.lock().unwrap().len() == 2));
    assert_eq!(player.status().track.unwrap().path, a, "B henüz duyulmadı");
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert_eq!(status.gapless_count, 1);
    assert_eq!(shared.segments.lock().unwrap().len(), 2, "B bir kez");
    assert_eq!(
        shared.output_heard.load(Ordering::Acquire),
        (6 + 3 - 2) * 48_000
    );
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn gecisten_sonra_dilim_tamponu_kuculur() {
    // Geçişte dilim tamponu saniyelerce örnek tutar (karışımdan önceki kısım); halka tampona
    // yazılınca fazlası bırakılır, olağan dilimlerde ayırma yinelenmez.
    let mut pending: Vec<Sample> = vec![0.0; 960_000];
    recycle(&mut pending);
    assert!(pending.is_empty());
    assert!(pending.capacity() <= PENDING_KEEP);
    let mut small: Vec<Sample> = Vec::with_capacity(4_096);
    small.extend_from_slice(&[0.0; 4_096]);
    recycle(&mut small);
    assert_eq!(small.capacity(), 4_096, "küçük tampon olduğu gibi kalır");
}

#[test]
fn gecis_sarkinin_ortasinda_kapatilinca_kuyruk_bosalir_bosluksuz_surer() {
    // Geçiş 1 sn iken A çalmaya başlar (sonu bekletilir); A'nın ortasında kapatılır: bekletilen
    // son sırasıyla akışa geçer, B boşluksuz gelir, akış iki şarkının art arda örnekleriyle aynı.
    let a = tone_song("gecis-kapanir-a.wav", 440.0, 24_000);
    let b = tone_song("gecis-kapanir-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let controls = crossfading(1, false);
    let crossfade = Arc::clone(&controls.crossfade);
    let decoder = Decoder::open(&a).unwrap();
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(Some(b.clone()));
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        if received.len() == 1_000 {
            // Çözme en çok halka + kuyruk + bir dilim öndedir: A'nın sonuna daha çok var.
            crossfade.set(0);
        }
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    assert!(received == expected, "kuyruk sırasıyla boşalmalı");
    assert!(!shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn tekrar_birde_sarki_kendisiyle_gecis_yapar() {
    // Aynı şarkı art arda (tekrar-bir): sonu kendi başıyla eşit güçle karışır.
    let a = tone_song("gecis-tekrar-a.wav", 440.0, 24_000);
    let xa = decoded(&a);
    let (received, shared) = decode_with(&[&a, &a], 8_000, crossfading(1, false), None);
    let mut expected = xa[..16_000 * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[16_000 * 2..],
        &xa[..8_000 * 2],
        2,
        4_000,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xa[8_000 * 2..]);
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "{worst}");
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].info.path, a);
    assert_eq!(
        (segments[1].first_output_frame, segments[1].start_frame),
        (20_000, 4_000)
    );
    std::fs::remove_file(a).ok();
}

#[test]
fn gecisin_ilk_yarisinda_aygit_degisince_gecis_yeni_aygitta_tam_yapilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = player_song("gecis-aygit-a.wav", 440.0, 4);
    let b = player_song("gecis-aygit-b.wav", 660.0, 4);
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    // Karışımın ilk yarısı (A'nın 2–3. saniyesi): B duyulmaya başladı, çalan hâlâ A.
    assert!(wait_until(|| {
        let status = player.status();
        status.track.is_some_and(|t| t.path == a) && status.position_secs > 2.2
    }));
    let old = Arc::clone(&player.session.as_ref().unwrap().shared);
    old.device_changed.store(true, Ordering::Release);
    player.recover_device();
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(!Arc::ptr_eq(&shared, &old), "yeni oturum");
    assert!(old.stop.load(Ordering::Acquire));
    let status = player.status();
    assert_eq!(status.track.as_ref().unwrap().path, a, "A kaldığı yerden");
    assert!(status.position_secs > 2.2 && status.position_secs < 3.0);
    assert_eq!(status.gapless_count, 0);
    assert_eq!(player.next_path.as_deref(), Some(b.as_path()), "B sırada");
    // Yeni aygıtta geçiş A'nın kalanı kadar yapılır; B duyulur, sonuna kadar çalar.
    assert!(wait_until(|| player
        .status()
        .track
        .is_some_and(|t| t.path == b)));
    assert!(shared.controls.levels.is_blended(1));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let status = player.status();
    assert_eq!(status.track.unwrap().path, b);
    assert_eq!(status.gapless_count, 1);
    assert!((status.position_secs - 4.0).abs() < 1e-9);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

// ---- Boşluksuz olmayan şarkı sonu: çekirdek sıradakini arayüzsüz açar (DENETIM U2) ----

/// Sanal aygıt hızını ayarlar, test bitince (assert düşse bile) sıfırlar.
struct DeviceRateGuard;

impl DeviceRateGuard {
    fn set(rate: u32) -> Self {
        output::simulated::set_device_rate(Some(rate));
        Self
    }
}

impl Drop for DeviceRateGuard {
    fn drop(&mut self) {
        output::simulated::set_device_rate(None);
    }
}

/// `a` yüklenir, sıradaki olarak `b` bildirilir ve `a`'nın bitmesi beklenir.
fn load_and_wait_for_end(player: &Mutex<Player>, a: &Path, b: Option<&Path>) {
    {
        let mut p = player.lock().unwrap();
        p.load(a, true).unwrap();
        if let Some(b) = b {
            p.set_next(Some(b.to_path_buf()));
        }
    }
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
}

#[test]
fn bosluksuz_olmayan_gecis_arayuz_olmadan_siradakini_acar() {
    let a = ramp_song("oto-a.wav");
    let b = temp_path("oto-b.wav");
    // 3 kanal: stereo akışa eklenemez, boşluksuz geçilmez (oturum biter).
    write_wav(&b, 8_000, 3, 16_000, |frame, _| frame as f64 / 16_000.0);
    let player = Mutex::new(Player::new());
    load_and_wait_for_end(&player, &a, Some(&b));
    assert_eq!(player.lock().unwrap().status().track.unwrap().path, a);

    // Arayüz yok (ör. küçültülmüş pencerede zamanlayıcılar yavaş): çekirdek kendisi açar.
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Started);
    let status = player.lock().unwrap().status();
    assert_eq!(status.track.unwrap().path, b);
    assert!(matches!(
        status.state,
        PlaybackState::Playing | PlaybackState::Ended
    ));
    assert_eq!(status.gapless_count, 1, "arayüz geçişi sayaçtan anlar");

    // Sıradaki tüketildi: ikinci çağrı bir şey yapmaz.
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn bosluksuz_olmayan_gecis_arayuze_sure_tanir() {
    let a = ramp_song("oto-sure-a.wav");
    let b = temp_path("oto-sure-b.wav");
    write_wav(&b, 8_000, 3, 16_000, |_, _| 0.1);
    let player = Mutex::new(Player::new());
    load_and_wait_for_end(&player, &a, Some(&b));

    // Arayüz normalde bu sürede kendisi açar (250 ms yoklama): çekirdek araya girmez.
    assert_eq!(
        advance_ended(&player, Duration::from_secs(30)),
        Advance::Idle
    );
    assert_eq!(player.lock().unwrap().status().track.unwrap().path, a);
    assert_eq!(player.lock().unwrap().state(), PlaybackState::Ended);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn siradaki_yoksa_ya_da_acilamazsa_cekirdek_acmaz_ve_donmez() {
    let a = ramp_song("oto-yok-a.wav");
    let bozuk = temp_path("oto-yok-bozuk.wav");
    std::fs::write(&bozuk, [0u8; 64]).unwrap();
    let player = Mutex::new(Player::new());
    load_and_wait_for_end(&player, &a, None);
    // Sıra yok: son şarkı bitti, çekirdek bir şey açmaz.
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);

    // Sıradaki açılamıyor: oturum yerinde kalır, deneme yinelenmez.
    player.lock().unwrap().set_next(Some(bozuk.clone()));
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    let status = player.lock().unwrap().status();
    assert_eq!(status.state, PlaybackState::Ended);
    assert_eq!(status.track.unwrap().path, a);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(bozuk).ok();
}

#[test]
fn bosluksuz_gecisle_zaten_calinan_siradaki_yeniden_acilmaz() {
    // Boşluksuz geçiş B'yi akışa ekledi, arayüz henüz C'yi bildirmedi (yoklama yavaş) ve B bitti:
    // oynatıcıdaki `next_path` hâlâ B. Çekirdek B'yi baştan çaldırmamalı.
    // Yarışsız kurulum: şarkılar 2 saniyelik halka tampondan uzun (4 sn) ve duraklatılmış açılır;
    // tampon dolunca çözme bekler, sıradaki bildirilmeden dosyanın sonuna varamaz. Yoksa kısa şarkı
    // tampona tamamen sığıp çözme sıradakinden önce biter, oturum biter (yük altında, Windows CI).
    let _rate = DeviceRateGuard::set(48_000);
    let song = |name: &str| {
        let path = temp_path(name);
        write_wav(&path, 8_000, 1, 32_000, |frame, _| frame as f64 / 32_000.0);
        path
    };
    let a = song("oto-bg-a.wav");
    let b = song("oto-bg-b.wav");
    let player = Mutex::new(Player::new());
    {
        let mut p = player.lock().unwrap();
        p.load(&a, false).unwrap();
        p.set_next(Some(b.clone()));
        p.play().unwrap();
    }
    assert!(wait_until(
        || player.lock().unwrap().status().gapless_count == 1
    ));
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    let status = player.lock().unwrap().status();
    assert_eq!(status.track.unwrap().path, b, "boşluksuz geçildi");
    assert_eq!(status.gapless_count, 1);
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    assert_eq!(player.lock().unwrap().status().gapless_count, 1);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Üç kanallı şarkı: stereo akışa eklenemez, boşluksuz geçilmez.
fn surround_song(name: &str) -> PathBuf {
    let path = temp_path(name);
    write_wav(&path, 8_000, 3, 16_000, |frame, _| frame as f64 / 16_000.0);
    path
}

#[test]
fn araya_girilen_cekirdek_gecisi_gapless_sayacini_artirmaz() {
    let a = ramp_song("oto-ara-a.wav");
    let b = surround_song("oto-ara-b.wav");
    let c = ramp_song("oto-ara-c.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let (seq, path) = player.auto_advance_target(Duration::ZERO).unwrap();
    let transition = player.begin_auto_advance(seq, &path).unwrap();
    // Hazırlık sürerken kullanıcı başka bir şarkı açar.
    player.load(&c, true).unwrap();
    let prepared = Player::prepare(transition);
    player.install_auto_advance(prepared).unwrap();
    let status = player.status();
    assert_eq!(status.track.unwrap().path, c);
    assert_eq!(status.gapless_count, 0, "çekirdek geçişi takılmadı");
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn cekirdek_acisi_basarisizsa_arayuze_bildirilir_ve_yinelenmez() {
    let a = ramp_song("oto-hata-a.wav");
    let yok = temp_path("oto-hata-yok.wav");
    std::fs::remove_file(&yok).ok();
    let player = Mutex::new(Player::new());
    load_and_wait_for_end(&player, &a, Some(&yok));
    let (seq, path) = player
        .lock()
        .unwrap()
        .auto_advance_target(Duration::ZERO)
        .unwrap();
    // Dosya yoklamadan sonra kayboldu (ya da aygıt açılamadı): eski oturum kapandı, yenisi yok.
    assert_eq!(start_next(&player, seq, path), Advance::Failed(yok.clone()));
    let status = player.lock().unwrap().status();
    assert_eq!(status.state, PlaybackState::Error);
    assert_eq!(status.gapless_count, 0);
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    std::fs::remove_file(a).ok();
}

#[test]
fn kapanista_cekirdek_yeni_oturum_acmaz() {
    let a = ramp_song("oto-kapan-a.wav");
    let b = surround_song("oto-kapan-b.wav");
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    let (seq, path) = player.auto_advance_target(Duration::ZERO).unwrap();
    // Kapanış ilk adımdan önce geldi: hiçbir şey açılmaz.
    let transition = player.begin_auto_advance(seq, &path).unwrap();
    player.shutdown();
    // Kapanış hazırlık sürerken geldi: takılan oturum hemen kapanır.
    let prepared = Player::prepare(transition);
    player.install_auto_advance(prepared).unwrap();
    assert!(player.session.is_none());
    assert!(player.begin_auto_advance(seq, &path).is_none());
    assert!(player.auto_advance_target(Duration::ZERO).is_none());
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn cekirdek_acisi_siradakini_tuketir_ayni_sarki_art_arda_tekrarlanmaz() {
    let a = ramp_song("oto-tuket-a.wav");
    let b = surround_song("oto-tuket-b.wav");
    let player = Mutex::new(Player::new());
    load_and_wait_for_end(&player, &a, Some(&b));
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Started);
    assert_eq!(player.lock().unwrap().next_path, None, "sıradaki tüketildi");
    // B bitti; arayüz donmuş, yeni sıradaki bildirilmedi: B yeniden çalmaz.
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Idle);
    assert_eq!(player.lock().unwrap().status().gapless_count, 1);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

// --- Planlı geçiş (P4b): çıkış noktası, giriş noktası, hız ---

/// `decode_with`, ama oynatıcı `songs[0]` → `songs[1]` için `plan`ı da vermiş gibi.
fn decode_planned(
    songs: &[&Path],
    rate: u32,
    controls: RenderControls,
    plan: Option<crate::audio::crossfade::planned::EnginePlan>,
    plan_for: Option<(&Path, &Path)>,
) -> (Vec<Sample>, Arc<SharedState>) {
    // Plan, oynatıcıdaki gibi ayarın yoluyla yapılmış sayılır.
    let tempo = controls.crossfade.tempo_match();
    decode_planned_with(songs, rate, controls, plan, plan_for, tempo)
}

/// [`decode_planned`]; planın yapıldığı hız yolu ayrıca verilir.
fn decode_planned_with(
    songs: &[&Path],
    rate: u32,
    controls: RenderControls,
    plan: Option<crate::audio::crossfade::planned::EnginePlan>,
    plan_for: Option<(&Path, &Path)>,
    tempo: crate::audio::crossfade::TempoMatch,
) -> (Vec<Sample>, Arc<SharedState>) {
    let decoder = Decoder::open(songs[0]).unwrap();
    let info = decoder.info().clone();
    let converter = Converter::new(info.sample_rate, info.channels, rate, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: rate,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(songs.get(1).map(|p| p.to_path_buf()));
    if let Some(plan) = plan {
        let (from, to) = plan_for.unwrap_or((songs[0], songs[1]));
        shared.set_next_plan(Some(super::session::NextPlan {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            plan,
            tempo,
        }));
    }
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    (received, shared)
}

fn engine_plan(
    out_at_secs: f64,
    in_at_secs: f64,
    overlap_secs: f64,
    speed: f64,
) -> crate::audio::crossfade::planned::EnginePlan {
    crate::audio::crossfade::planned::EnginePlan {
        out_at_secs,
        in_at_secs,
        overlap_secs,
        speed,
        // 4 ölçü × 4 vuruş.
        beat_secs: overlap_secs / 16.0,
    }
}

#[test]
fn planli_gecis_cikis_ve_giris_noktasindan_esit_gucle_karisir() {
    // A: 3 sn, B: 2,5 sn (8 kHz). Plan: A'nın 1. saniyesinden itibaren 1 sn, B'nin 0,5. saniyesinden.
    let a = tone_song("planli-a.wav", 440.0, 24_000);
    let b = tone_song("planli-b.wav", 660.0, 20_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let plan = engine_plan(1.0, 0.5, 1.0, 1.0);
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    // A'nın 1. saniyesine kadar aynen, 1 sn karışım, sonra B'nin 1,5. saniyesinden sonu.
    let mut expected = xa[..8_000 * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[8_000 * 2..16_000 * 2],
        &xb[4_000 * 2..12_000 * 2],
        2,
        4_000,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xb[12_000 * 2..]);
    assert_eq!(received.len(), expected.len());
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "planlı karışım eğriden {worst} sapıyor");
    // Giden şarkının kalanı atıldı: toplam = 1 sn + 1 sn + B'nin kalan 1 sn'si.
    assert_eq!(received.len(), 24_000 * 2);
    // "Çalan şarkı" geçişin ortasında B olur; konumu giriş noktasından sayılır.
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].first_output_frame, 8_000 + 4_000);
    assert_eq!(segments[1].start_frame, 4_000 + 4_000);
    assert_eq!(segments[1].speed, 1.0);
    assert!(shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Motorun en uzun planlı örtüşmesi (60 sn, `planned::MAX_OVERLAP_SECS`) akıtılarak birebir karışır:
/// planlayıcının tavanı (kalite taraması 2. iş) bekletme kuyruğuna değil bu sınıra bağlı.
#[test]
fn planli_gecis_en_uzun_ortusmede_de_esit_gucle_karisir() {
    use crate::audio::crossfade::planned::MAX_OVERLAP_SECS;
    let overlap = MAX_OVERLAP_SECS as usize;
    // A: 70 sn, B: 65 sn (8 kHz). A'nın 5. saniyesinden 60 sn, B'nin 1. saniyesinden.
    let a = tone_song("planli-uzun-a.wav", 440.0, 70 * 8_000);
    let b = tone_song("planli-uzun-b.wav", 660.0, 65 * 8_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    // Plan planlayıcının çıktısından motorun kendi denetimiyle kurulur: 60 sn'lik plan kabul edilmeli.
    let plan = crate::audio::crossfade::planned::EnginePlan::from_plan(
        &crate::audio::transition_plan::TransitionPlan {
            style: crate::audio::transition_plan::TransitionStyle::Aligned,
            out_at_secs: 5.0,
            in_at_secs: 1.0,
            bars: 16,
            overlap_secs: MAX_OVERLAP_SECS,
            varispeed_ratio: 1.0,
            reason: String::new(),
        },
        1.0,
    )
    .expect("60 sn'lik planı motor kabul etmeli");
    let (received, _) = decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    let mut expected = xa[..5 * 8_000 * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[5 * 8_000 * 2..(5 + overlap) * 8_000 * 2],
        &xb[8_000 * 2..(1 + overlap) * 8_000 * 2],
        2,
        overlap * 8_000 / 2,
        1.0,
        &mut expected,
    );
    expected.extend_from_slice(&xb[(1 + overlap) * 8_000 * 2..]);
    assert_eq!(received.len(), expected.len());
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "60 sn'lik karışım eğriden {worst} sapıyor");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_bas_takasi_yalniz_pencerede_ve_yalniz_acikken_calisir() {
    // A: 4 sn 60 Hz, B: 4 sn 60 Hz (8 kHz). Plan: A'nın 0,5. saniyesinden 2 sn, B'nin 0,5. saniyesinden.
    let a = tone_song("bas-takasi-a.wav", 60.0, 32_000);
    let b = tone_song("bas-takasi-b.wav", 60.0, 32_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let (start, len) = (4_000usize, 16_000usize);
    // Beklenen: pencereden önce A ham; pencerede iki kaynak kendi raflarından geçip eşit güçle
    // karışır; sonra B ham (rafın hatası pencere sonunda söndü).
    let mut out_part = xa[start * 2..(start + len) * 2].to_vec();
    let mut in_part = xb[start * 2..(start + len) * 2].to_vec();
    let mut swap = crate::audio::crossfade::bass_swap::BassSwap::new(8_000, 2, len).unwrap();
    swap.process_outgoing(&mut out_part, 0);
    swap.process_incoming(&mut in_part, 0);
    let mut expected = xa[..start * 2].to_vec();
    crate::audio::crossfade::mix(&out_part, &in_part, 2, len / 2, 1.0, &mut expected);
    expected.extend_from_slice(&xb[(start + len) * 2..]);

    let controls = crossfading(1, false);
    controls.crossfade.set_bass_swap(true);
    let plan = engine_plan(0.5, 0.5, 2.0, 1.0);
    let (received, _) = decode_planned(&[&a, &b], 8_000, controls, Some(plan), None);
    assert_eq!(received.len(), expected.len());
    // Pencereden önce bit bit aynı (süzgeç pencereden önce çalışmaz).
    assert_eq!(&received[..start * 2], &expected[..start * 2]);
    let worst = worst_difference(&received, &expected);
    assert!(worst < 1e-12, "bas takası motorda sapıyor: {worst}");
    // Bas takası gerçekten bir şey yapıyor: ham eşit güçlü karışımdan belirgin farklı.
    let mut plain = xa[..start * 2].to_vec();
    crate::audio::crossfade::mix(
        &xa[start * 2..(start + len) * 2],
        &xb[start * 2..(start + len) * 2],
        2,
        len / 2,
        1.0,
        &mut plain,
    );
    plain.extend_from_slice(&xb[(start + len) * 2..]);
    assert!(worst_difference(&received, &plain) > 0.05);
    // Pencere sonunda ham akışa geçiş sürekli: son karışım karesi ile B'nin ilk ham karesi
    // arasındaki sıçrama, ham sinyalin kendi adımından büyük değil.
    let seam = (start + len) * 2;
    let step = (xb[seam] - xb[seam - 2]).abs();
    assert!((received[seam] - received[seam - 2]).abs() < step * 1.5 + 1e-3);

    // Kapalıyken (varsayılan) aynı plan düz eşit güçlü karışımdır: bit bit.
    let (flat, _) = decode_planned(
        &[&a, &b],
        8_000,
        crossfading(1, false),
        Some(engine_plan(0.5, 0.5, 2.0, 1.0)),
        None,
    );
    assert_eq!(flat, plain);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_cikis_efekti_yalniz_giden_sarkiya_ve_yalniz_secilince_uygulanir() {
    use crate::audio::crossfade::echo_out::EchoOut;
    use crate::audio::crossfade::filter_sweep::FilterSweep;
    use crate::audio::crossfade::OutroEffect;
    // A: 4 sn 440 Hz, B: 4 sn 660 Hz (8 kHz). Plan: A'nın 0,5. saniyesinden 2 sn (vuruş 0,125 sn).
    let a = tone_song("cikis-efekti-a.wav", 440.0, 32_000);
    let b = tone_song("cikis-efekti-b.wav", 660.0, 32_000);
    let (xa, xb) = (decoded(&a), decoded(&b));
    let (start, len, beat) = (4_000usize, 16_000usize, 1_000usize);
    let expected_with = |effect: &dyn Fn(&mut [Sample])| {
        let mut out_part = xa[start * 2..(start + len) * 2].to_vec();
        effect(&mut out_part);
        let mut expected = xa[..start * 2].to_vec();
        crate::audio::crossfade::mix(
            &out_part,
            &xb[start * 2..(start + len) * 2],
            2,
            len / 2,
            1.0,
            &mut expected,
        );
        expected.extend_from_slice(&xb[(start + len) * 2..]);
        expected
    };
    let run = |outro: OutroEffect| {
        let controls = crossfading(1, false);
        controls.crossfade.set_outro_effect(outro);
        decode_planned(
            &[&a, &b],
            8_000,
            controls,
            Some(engine_plan(0.5, 0.5, 2.0, 1.0)),
            None,
        )
        .0
    };
    let plain = expected_with(&|_| {});
    // Varsayılan: efekt yok, düz eşit güçlü karışım bit bit.
    assert_eq!(OutroEffect::default(), OutroEffect::None);
    assert_eq!(run(OutroEffect::None), plain);

    let sweep = expected_with(&|part| {
        FilterSweep::new(8_000, 2, len)
            .unwrap()
            .process_outgoing(part, 0)
    });
    let echo = expected_with(&|part| {
        EchoOut::new(8_000, 2, len, beat)
            .unwrap()
            .process_outgoing(part, 0)
    });
    for (outro, expected) in [
        (OutroEffect::FilterSweep, sweep),
        (OutroEffect::EchoOut, echo),
    ] {
        let received = run(outro);
        assert_eq!(received.len(), expected.len(), "{outro:?}");
        // Pencereden önce ve sonra bit bit aynı; pencerede yalnızca giden şarkı işlenir.
        assert_eq!(&received[..start * 2], &plain[..start * 2], "{outro:?}");
        assert_eq!(
            &received[(start + len) * 2..],
            &plain[(start + len) * 2..],
            "{outro:?}"
        );
        let worst = worst_difference(&received, &expected);
        assert!(worst < 1e-12, "{outro:?} motorda sapıyor: {worst}");
        assert!(
            worst_difference(&received, &plain) > 0.05,
            "{outro:?} etkisiz"
        );
    }
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

// Planlı geçişte gelen şarkı karışımın başında akışa girer ama "çalan şarkı" karışımın ortasında
// (`first_output_frame = switch_frame`) olur: `taken_next` ortaya kadar B'yi gösterir, sonra boşalır.
// Duyulan kare elle sürülür (durumdan bağımsız, zamanlamaya bağlı değil).
#[test]
fn planli_gecis_taken_next_karisimin_ortasina_kadar_gorunur() {
    let a = tone_song("planli-taken-a.wav", 440.0, 40_000);
    let b = tone_song("planli-taken-b.wav", 660.0, 40_000);
    let plan = engine_plan(1.0, 0.5, 2.0, 1.0);
    let (_, shared) = decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    let switch = segments[1].first_output_frame;
    assert!(switch > 1);
    // Karışımın ilk yarısında (ve öncesinde) B alınmış ama duyulmuyor.
    for heard in [0, switch / 2, switch - 1] {
        shared.output_heard.store(heard, Ordering::SeqCst);
        assert_eq!(
            shared.unheard_taken().as_deref(),
            Some(b.as_path()),
            "kare {heard}"
        );
    }
    // Orta noktadan sonra B çalan şarkıdır: boşalır.
    for heard in [switch, switch + 1_000] {
        shared.output_heard.store(heard, Ordering::SeqCst);
        assert_eq!(shared.unheard_taken(), None, "kare {heard}");
    }
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_gelen_sarkiyi_hizla_calar_konum_sarki_zamaninda_kalir() {
    let a = tone_song("planli-hiz-a.wav", 440.0, 40_000);
    let b = tone_song("planli-hiz-b.wav", 660.0, 40_000);
    let speed = 1.01;
    let plan = engine_plan(1.0, 0.5, 2.0, speed);
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments.len(), 2);
    // Gelen şarkı hızla çalınır: bir çıkış karesi `hız` şarkı karesi. Konum şarkı zamanında:
    // giriş noktası + geçişin yarısı (8 000 çıkış karesi) · hız.
    assert_eq!(segments[1].speed, speed);
    assert!((segments[1].rate_ratio - speed).abs() < 1e-12);
    assert_eq!(
        segments[1].start_frame,
        4_000 + (8_000.0 * speed).round() as u64
    );
    // B'nin kalanı hızla çalınır: 5 sn'lik B, giriş 0,5 sn + 2 sn·1,01 tüketildi, kalan
    // (5 − 0,5 − 2,02) / 1,01 sn. Toplam çıkış = 1 sn + 2 sn + kalan.
    let remaining = (40_000.0 - 4_000.0 - 16_000.0 * speed) / speed;
    let total = 8_000.0 + 16_000.0 + remaining;
    assert!(
        (received.len() as f64 / 2.0 - total).abs() < 32.0,
        "{} kare, beklenen {total}",
        received.len() / 2
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_geciste_germe_zamani_varispeed_gibi_tutar_perdeyi_korur() {
    use crate::audio::crossfade::TempoMatch;
    // A: 5 sn 440 Hz, B: 5 sn 660 Hz (8 kHz). Plan: A'nın 1. saniyesinden 2 sn, B'nin 0,5. saniyesinden, hız 1,02.
    let a = tone_song("planli-germe-a.wav", 440.0, 40_000);
    let b = tone_song("planli-germe-b.wav", 660.0, 40_000);
    let speed = 1.02;
    let run = |tempo: TempoMatch| {
        let controls = crossfading(1, false);
        controls.crossfade.set_tempo_match(tempo);
        let (received, shared) = decode_planned(
            &[&a, &b],
            8_000,
            controls,
            Some(engine_plan(1.0, 0.5, 2.0, speed)),
            None,
        );
        let segments = shared.segments.lock().unwrap().clone();
        (received, segments)
    };
    assert_eq!(TempoMatch::default(), TempoMatch::Varispeed);
    let (vari, vari_segments) = run(TempoMatch::Varispeed);
    let (stretched, stretch_segments) = run(TempoMatch::Stretch);
    // Zaman eşlemesi aynı: segmentler (başlangıç karesi, hız, oran) ve toplam uzunluk.
    assert_eq!(stretch_segments.len(), 2);
    for (x, y) in vari_segments.iter().zip(&stretch_segments) {
        assert_eq!(x.first_output_frame, y.first_output_frame);
        assert_eq!(x.start_frame, y.start_frame);
        assert_eq!(x.speed, y.speed);
        assert_eq!(x.rate_ratio, y.rate_ratio);
    }
    assert_eq!(stretched.len(), vari.len());
    // Pencereden önce (yalnızca A) bit bit aynı.
    assert_eq!(&stretched[..8_000 * 2], &vari[..8_000 * 2]);
    // Pencereden sonra B: germede 660 Hz (perde aynı), varispeed'de 660 × 1,02.
    let left = |x: &[Sample]| -> Vec<Sample> {
        // Toplam ≈ 8 000 + 16 000 + 19 294 kare; pencereden sonraki 2 – 16. bin kare.
        x[(24_000 + 2_000) * 2..(24_000 + 16_000) * 2]
            .chunks_exact(2)
            .map(|f| f[0])
            .collect()
    };
    let (kept, _) = crate::audio::test_util::fit(&left(&stretched), 660.0, 8_000);
    let (shifted, _) = crate::audio::test_util::fit(&left(&stretched), 660.0 * speed, 8_000);
    assert!((20.0 * (kept / 0.5).log10()).abs() < 1.0, "germe: {kept}");
    assert!(shifted < 0.1 * kept, "germe perdeyi kaydırdı: {shifted}");
    let (vari_shifted, _) = crate::audio::test_util::fit(&left(&vari), 660.0 * speed, 8_000);
    assert!(
        (20.0 * (vari_shifted / 0.5).log10()).abs() < 0.5,
        "varispeed: {vari_shifted}"
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_kapaliyken_ve_baska_cift_icin_planda_akis_degismez() {
    let a = tone_song("planli-kapali-a.wav", 440.0, 24_000);
    let b = tone_song("planli-kapali-b.wav", 660.0, 20_000);
    let c = tone_song("planli-kapali-c.wav", 880.0, 20_000);
    let plan = engine_plan(1.0, 0.5, 1.0, 1.0);
    // Geçiş kapalı (0 sn): plan olsa da akış iki şarkının art arda örnekleri.
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(0, false), Some(plan), None);
    assert!(
        received == expected,
        "geçiş kapalıyken plan akışı değiştirdi"
    );
    assert!(!shared.controls.levels.is_blended(1));
    // Plan başka bir çift (a → c) için yazılmış: bu çift (a → b) P1'in düz geçişini yapar.
    let (plain, _) = decode_with(&[&a, &b], 8_000, crossfading(1, false), None);
    let (received, _) = decode_planned(
        &[&a, &b],
        8_000,
        crossfading(1, false),
        Some(plan),
        Some((&a, &c)),
    );
    assert!(received == plain, "başka çiftin planı geçişi değiştirdi");
    for path in [a, b, c] {
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn planli_gecis_albumun_sirasiyla_sonrakinde_yapilmaz() {
    let a = tone_song("planli-album-a.wav", 440.0, 24_000);
    let b = tone_song("planli-album-b.wav", 660.0, 20_000);
    tag_wav(&a, "Kesintisiz Albüm", 1);
    tag_wav(&b, "Kesintisiz Albüm", 2);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let plan = engine_plan(1.0, 0.5, 1.0, 1.0);
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    assert!(
        received == expected,
        "albüm sırasında planlı geçiş yapılmamalı"
    );
    assert!(!shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_giden_sarki_pencere_bitmeden_biterse_sessizlikle_tamamlanir() {
    // A 1,5 sn; plan A'nın 1. saniyesinden 1 sn: pencere A'dan 0,5 sn taşar.
    let a = tone_song("planli-kisa-a.wav", 440.0, 12_000);
    let b = tone_song("planli-kisa-b.wav", 660.0, 24_000);
    let plan = engine_plan(1.0, 0.0, 1.0, 1.0);
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    // 1 sn A + 1 sn karışım + B'nin kalan 2 sn'si.
    assert_eq!(received.len(), (8_000 + 8_000 + 16_000) * 2);
    assert!(shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_pencere_baslamadan_birakilirsa_bekletmeli_gecis_tam_yapilir() {
    // Plan A'nın 10. saniyesini ister ama A 3 sn: dosya pencere başlamadan biter, plan bırakılır.
    // P1'in bekletmeli düz geçişi, planın hiç olmadığı akışla aynı olmalı (kuyruk boşaltılmamış).
    let a = tone_song("planli-birak-a.wav", 440.0, 24_000);
    let b = tone_song("planli-birak-b.wav", 660.0, 20_000);
    let plan = engine_plan(10.0, 0.0, 1.0, 1.0);
    let (plain, plain_shared) = decode_with(&[&a, &b], 8_000, crossfading(1, false), None);
    assert!(plain_shared.controls.levels.is_blended(1), "düz geçiş var");
    let (received, shared) =
        decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    assert!(shared.controls.levels.is_blended(1), "P1 geçişi yapılmalı");
    assert_eq!(received.len(), plain.len());
    let worst = worst_difference(&received, &plain);
    assert!(worst < 1e-12, "bırakılan plan düz geçişi bozdu: {worst}");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_planli_gecisi_yalniz_gecis_aciksa_ve_iki_analiz_hazirsa_hesaplar() {
    output::simulated::set_device_rate(Some(48_000));
    // Vuruşlu sentetik çift (ızgara ve harita çıkar).
    let (sa, sb) = crate::audio::crossfade::synthetic::pair(30.0);
    let (a, b) = (temp_path("planli-oyn-a.wav"), temp_path("planli-oyn-b.wav"));
    sa.write_wav(&a).unwrap();
    sb.write_wav(&b).unwrap();
    let mut player = Player::new();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let (first, second) = (
        Arc::clone(&player.analysis.as_ref().unwrap().spectrogram),
        Arc::clone(&player.next_analysis.as_ref().unwrap().spectrogram),
    );
    assert!(wait_until_state(|| first.is_done() && second.is_done()));
    // Geçiş kapalı: plan hesaplanmaz.
    player.status();
    assert!(player.planned_for.is_none());
    // Geçiş açık ve iki analiz hazır: girdiler kaydedilir (sinüs şarkıda ızgara DJ'e hazır
    // değildir, plan `Safe` olur: çözme iş parçacığına plan verilmez, bekletmeli geçiş kalır).
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.status();
    assert!(player.planned_for.is_some());
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(shared.next_plan_for(&a, &b).is_none());
    // Sıradaki değişince plan yeniden hesaplanır; sıra yoksa girdiler boşalır.
    player.set_next(None);
    player.status();
    assert!(player.planned_for.is_none());
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_hizalanabilir_ciftte_hizalanmis_plan_uretir_ve_cozme_uygular() {
    output::simulated::set_device_rate(Some(48_000));
    // 120 → 121 BPM, 90 sn: gelen şarkı hazır, planlayıcı `Aligned` plan verir (hız ≈ 120/121).
    let (sa, mut sb) = crate::audio::crossfade::synthetic::pair(90.0);
    sb.bpm = 121.0;
    let (a, b) = (
        temp_path("planli-uctan-uca-a.wav"),
        temp_path("planli-uctan-uca-b.wav"),
    );
    sa.write_wav(&a).unwrap();
    sb.write_wav(&b).unwrap();
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    // Duraklatılmış açılır: çözme halka tampon dolunca bekler, plan pencereden önce gelir
    // (yük altında da yarış yok). Bekleme koşulları duruma bağlıdır (`wait_until_state`): iki
    // 90 sn şarkının analizi ve ~66 sn sesin çözülüp çalınması CPU işidir; tek çekirdekte 6 meşgul
    // süreçle `wait_until`in 5 sn sınırı plan beklerken düşüyordu.
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    // Durum sorgusu planı hesaplayıp çözme iş parçacığına verir.
    assert!(wait_until_state(|| {
        player.status();
        shared.next_plan_for(&a, &b).is_some()
    }));
    let plan = shared.next_plan_for(&a, &b).unwrap();
    assert!((plan.out_at_secs - 49.75).abs() < 0.5, "{plan:?}");
    assert!(plan.in_at_secs < 0.5, "{plan:?}");
    assert!((plan.overlap_secs - 32.0).abs() < 1.0, "{plan:?}");
    assert!((plan.speed - 120.0 / 121.0).abs() < 1e-3, "{plan:?}");
    player.play().unwrap();
    // Çözme iş parçacığı planı uygular: ikinci segment pencerenin ortasında başlar.
    assert!(wait_until_state(
        || shared.segments.lock().unwrap().len() == 2
    ));
    let segments = shared.segments.lock().unwrap().clone();
    let start = (plan.out_at_secs * 48_000.0).round() as u64;
    let len = (plan.overlap_secs * 48_000.0).round() as u64;
    assert_eq!(segments[1].first_output_frame, start + len / 2);
    assert_eq!(segments[1].speed, plan.speed);
    assert!((segments[1].rate_ratio - 44_100.0 * plan.speed / 48_000.0).abs() < 1e-12);
    assert!(shared.controls.levels.is_blended(1));
    // Çalan şarkı B olur; konum şarkı zamanında ilerler (giriş noktası + yarım örtüşme · hız).
    let mut position = 0.0;
    assert!(wait_until_state(|| {
        let status = player.status();
        position = status.position_secs;
        status.track.is_some_and(|t| t.path == b)
    }));
    let expected = plan.in_at_secs + plan.overlap_secs / 2.0 * plan.speed;
    assert!(
        position >= expected - 0.01 && position < expected + 2.0,
        "konum {position}, beklenen ≈ {expected}"
    );
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_plani_ice_aktarilan_harita_degisince_yeniler() {
    output::simulated::set_device_rate(Some(48_000));
    let (sa, sb) = crate::audio::crossfade::synthetic::pair(30.0);
    let (a, b) = (
        temp_path("planli-harita-a.wav"),
        temp_path("planli-harita-b.wav"),
    );
    sa.write_wav(&a).unwrap();
    sb.write_wav(&b).unwrap();
    let mut player = Player::new();
    player.set_playback_options(crossfade_options(2)).unwrap();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let first = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    let second = Arc::clone(&player.next_analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| first.is_done() && second.is_done()));
    player.status();
    let before = player.planned_for.clone();
    assert!(before.is_some());
    // Aynı girdilerle durum sorgusu planı değiştirmez.
    player.status();
    assert_eq!(player.planned_for, before);
    // Sıradaki şarkıya içe aktarılan harita uygulanınca (ritim sürümü artmaz) plan yenilenir.
    let (grid, map) = (
        second.beat_grid().unwrap().as_ref().clone(),
        second.song_map().unwrap().as_ref().clone(),
    );
    second.set_imported(grid, map, None);
    player.status();
    assert_ne!(player.planned_for, before, "içe aktarma planı yenilemedi");
    let applied = player.planned_for.clone();
    second.clear_imported();
    player.status();
    assert_ne!(player.planned_for, applied, "kaldırma planı yenilemedi");
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Akıllı geçiş kipi: geçiş süresi kapalı (0), yalnızca planlı geçiş açık.
fn planned_only() -> RenderControls {
    let controls = crossfading(0, false);
    controls.crossfade.set_planned_only(true);
    controls
}

#[test]
fn akilli_gecis_kipinde_plansiz_cift_bosluksuz_surer_duz_karisim_yok() {
    let a = tone_song("akilli-plansiz-a.wav", 440.0, 24_000);
    let b = tone_song("akilli-plansiz-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    // Plan yok (analiz bitmedi / `Safe`): akış iki şarkının art arda örnekleriyle bit bit aynı.
    let (received, shared) = decode_with(&[&a, &b], 8_000, planned_only(), None);
    assert!(received == expected, "plansız çift boşluksuz olmalı");
    assert!(!shared.controls.levels.is_blended(1));
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 24_000);
    // Karşılaştırma: aynı çiftte düz geçiş ayarı açıksa karışım yapılırdı.
    let (mixed, _) = decode_with(&[&a, &b], 8_000, crossfading(1, false), None);
    assert!(mixed.len() < expected.len());
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn akilli_gecis_kipinde_acilamayan_plan_duz_geciste_dusmez_bosluksuz_surer() {
    // Plan A'nın 10. saniyesini ister ama A 3 sn: plan bırakılır. Düz geçiş ayarında P1 devralırdı
    // (`planli_gecis_pencere_baslamadan_birakilirsa_…`); akıllı geçiş kipinde boşluksuz.
    let a = tone_song("akilli-birak-a.wav", 440.0, 24_000);
    let b = tone_song("akilli-birak-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let plan = engine_plan(10.0, 0.0, 1.0, 1.0);
    let (received, shared) = decode_planned(&[&a, &b], 8_000, planned_only(), Some(plan), None);
    assert!(received == expected, "bırakılan plan boşluksuz akmalı");
    assert!(!shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn akilli_gecis_kipinde_hizalanabilir_cift_planli_gecis_yapar() {
    let a = tone_song("akilli-planli-a.wav", 440.0, 24_000);
    let b = tone_song("akilli-planli-b.wav", 660.0, 20_000);
    let plan = engine_plan(1.0, 0.5, 1.0, 1.0);
    let (received, shared) = decode_planned(&[&a, &b], 8_000, planned_only(), Some(plan), None);
    assert!(shared.controls.levels.is_blended(1), "planlı geçiş var");
    // Düz geçiş süresiyle verilen aynı planla aynı akış: kip yalnızca düz geçişi kapatır.
    let (reference, _) = decode_planned(&[&a, &b], 8_000, crossfading(1, false), Some(plan), None);
    assert_eq!(received.len(), reference.len());
    assert!(worst_difference(&received, &reference) < 1e-12);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

fn smart_options() -> super::super::PlaybackOptions {
    super::super::PlaybackOptions {
        smart_transition: true,
        ..Default::default()
    }
}

#[test]
fn oynatici_akilli_gecis_secenegi_kalici_ve_kapaliyken_plan_yok() {
    assert!(!crate::audio::PlaybackOptions::default().smart_transition);
    let mut player = Player::new();
    assert!(!player.playback_options().smart_transition);
    player.set_playback_options(smart_options()).unwrap();
    assert!(player.playback_options().smart_transition);
    assert_eq!(player.playback_options().crossfade_secs, 0);
    player
        .set_playback_options(super::super::PlaybackOptions::default())
        .unwrap();
    assert!(!player.playback_options().smart_transition);

    // Kapalıyken plan yok: analizi hazır, hizalanabilir çiftte düğme açıkken plan yapılır;
    // kapatılınca bir sonraki durum sorgusunda geri alınır, açılınca yeniden yapılır.
    output::simulated::set_device_rate(Some(48_000));
    let (sa, mut sb) = crate::audio::crossfade::synthetic::pair(90.0);
    sb.bpm = 121.0;
    let (a, b) = (
        temp_path("akilli-kalici-a.wav"),
        temp_path("akilli-kalici-b.wav"),
    );
    sa.write_wav(&a).unwrap();
    sb.write_wav(&b).unwrap();
    player.set_playback_options(smart_options()).unwrap();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until_state(|| {
        player.status();
        shared.next_plan_for(&a, &b).is_some()
    }));
    player
        .set_playback_options(super::super::PlaybackOptions::default())
        .unwrap();
    player.status();
    assert!(
        shared.next_plan_for(&a, &b).is_none(),
        "kapalıyken plan olmamalı"
    );
    player.status();
    assert!(shared.next_plan_for(&a, &b).is_none());
    player.set_playback_options(smart_options()).unwrap();
    player.status();
    assert!(
        shared.next_plan_for(&a, &b).is_some(),
        "açılınca plan yeniden yapılır"
    );
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_germe_ayarinda_genis_farki_planlar_ayar_degisince_yeniden_planlar() {
    use crate::audio::crossfade::TempoMatch;
    // 123,75 → 121 BPM (%2,3): varispeed'de (%2) hizalanmaz, germede (%4) hizalanır. Ölçü başları
    // vurgulu ([`write_accented`]): ikisinin de ölçüsü bulunur, ızgara "DJ'e hazır".
    output::simulated::set_device_rate(Some(48_000));
    let (mut sa, mut sb) = crate::audio::crossfade::synthetic::pair(90.0);
    (sa.bpm, sb.bpm) = (123.75, 121.0);
    let (a, b) = (temp_path("germe-plan-a.wav"), temp_path("germe-plan-b.wav"));
    write_accented(&sa, &a);
    write_accented(&sb, &b);
    let mut player = Player::new();
    player.set_playback_options(smart_options()).unwrap();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    // Analiz bitene kadar bekle: germede plan var.
    shared
        .controls
        .crossfade
        .set_tempo_match(TempoMatch::Stretch);
    assert!(wait_until_state(|| {
        player.status();
        shared.next_plan_for(&a, &b).is_some()
    }));
    let (plan, tempo) = shared.next_plan_with_tempo(&a, &b).unwrap();
    assert_eq!(tempo, TempoMatch::Stretch);
    assert!(
        (plan.speed - 123.75 / 121.0).abs() < 0.002,
        "hız {}",
        plan.speed
    );
    // Varispeed'e dönülünce bir sonraki durum sorgusunda plan geri alınır (fark %2'nin üstünde).
    shared
        .controls
        .crossfade
        .set_tempo_match(TempoMatch::Varispeed);
    player.status();
    assert!(
        shared.next_plan_for(&a, &b).is_none(),
        "varispeed'de %4'lük plan kalmamalı"
    );
    shared
        .controls
        .crossfade
        .set_tempo_match(TempoMatch::Stretch);
    player.status();
    assert_eq!(
        shared.next_plan_with_tempo(&a, &b).map(|(_, t)| t),
        Some(TempoMatch::Stretch)
    );
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn planli_gecis_ayarin_o_anki_degerine_degil_planin_yoluna_uyar() {
    use crate::audio::crossfade::TempoMatch;
    // Plan germe için yapıldıysa (%4'e kadar hız) ayar sonradan varispeed'e dönse de germeyle
    // çalınır; tersi de. Yoksa %4'lük plan varispeed'le, perde 68 sent kayarak çalınabilirdi.
    let a = tone_song("plan-yolu-a.wav", 440.0, 40_000);
    let b = tone_song("plan-yolu-b.wav", 660.0, 40_000);
    let speed = 1.04;
    let run = |setting: TempoMatch, planned: TempoMatch| {
        let controls = crossfading(1, false);
        controls.crossfade.set_tempo_match(setting);
        decode_planned_with(
            &[&a, &b],
            8_000,
            controls,
            Some(engine_plan(1.0, 0.5, 2.0, speed)),
            None,
            planned,
        )
        .0
    };
    let left = |x: &[Sample]| -> Vec<Sample> {
        x[(24_000 + 2_000) * 2..(24_000 + 14_000) * 2]
            .chunks_exact(2)
            .map(|f| f[0])
            .collect()
    };
    let shifted = |x: &[Sample]| {
        let (kept, _) = crate::audio::test_util::fit(&left(x), 660.0, 8_000);
        let (moved, _) = crate::audio::test_util::fit(&left(x), 660.0 * speed, 8_000);
        moved > kept
    };
    assert!(
        !shifted(&run(TempoMatch::Varispeed, TempoMatch::Stretch)),
        "germe planı"
    );
    assert!(
        shifted(&run(TempoMatch::Stretch, TempoMatch::Varispeed)),
        "varispeed planı"
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_akilli_gecis_hizalanabilir_ciftte_planli_gecis_yapar() {
    output::simulated::set_device_rate(Some(48_000));
    let (sa, mut sb) = crate::audio::crossfade::synthetic::pair(90.0);
    sb.bpm = 121.0;
    let (a, b) = (temp_path("akilli-oyn-a.wav"), temp_path("akilli-oyn-b.wav"));
    sa.write_wav(&a).unwrap();
    sb.write_wav(&b).unwrap();
    let mut player = Player::new();
    // Düz geçiş süresi 0: yalnızca düğme açık.
    player.set_playback_options(smart_options()).unwrap();
    player.load(&a, false).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until_state(|| {
        player.status();
        shared.next_plan_for(&a, &b).is_some()
    }));
    let plan = shared.next_plan_for(&a, &b).unwrap();
    player.play().unwrap();
    assert!(wait_until_state(
        || shared.segments.lock().unwrap().len() == 2
    ));
    let segments = shared.segments.lock().unwrap().clone();
    let start = (plan.out_at_secs * 48_000.0).round() as u64;
    let len = (plan.overlap_secs * 48_000.0).round() as u64;
    assert_eq!(segments[1].first_output_frame, start + len / 2);
    assert!(shared.controls.levels.is_blended(1));
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn oynatici_akilli_gecis_hizalanamayan_ciftte_bosluksuz_surer() {
    output::simulated::set_device_rate(Some(48_000));
    // Vuruşsuz sinüs şarkılar: plan `Safe`. Düz geçiş ayarıyla P1 karışırdı; akıllı geçişte
    // B, A'nın bittiği karede (3 sn · 48 kHz) başlar ve karışım yoktur.
    let a = player_song("akilli-safe-a.wav", 440.0, 3);
    let b = player_song("akilli-safe-b.wav", 660.0, 3);
    let mut player = Player::new();
    player.set_playback_options(smart_options()).unwrap();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    let shared = Arc::clone(&player.session.as_ref().unwrap().shared);
    assert!(wait_until_state(|| {
        player.status();
        shared.segments.lock().unwrap().len() == 2
    }));
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 3 * 48_000);
    assert!(!shared.controls.levels.is_blended(1));
    player.stop().unwrap();
    reset_device();
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn akilli_gecis_kapatilinca_ustlenilmis_plan_da_bosluksuz_surer() {
    // Plan çözme iş parçacığınca üstlenildikten sonra kullanıcı düğmeyi kapatır: pencere başında
    // ayar yeniden denetlenir, o tek geçiş de planlı olmaz.
    let a = tone_song("akilli-kapanir-a.wav", 440.0, 80_000);
    let b = tone_song("akilli-kapanir-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let controls = planned_only();
    let crossfade = Arc::clone(&controls.crossfade);
    let decoder = Decoder::open(&a).unwrap();
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(Some(b.clone()));
    shared.set_next_plan(Some(super::session::NextPlan {
        from: a.clone(),
        to: b.clone(),
        plan: engine_plan(8.0, 0.5, 1.0, 1.0),
        tempo: crate::audio::crossfade::TempoMatch::Varispeed,
    }));
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        if received.len() == 1_000 {
            // Çözme halka tamponla sınırlı: pencere (8. saniye) çok ilerde.
            crossfade.set_planned_only(false);
        }
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    assert!(received == expected, "kapatılınca plan uygulanmamalı");
    assert!(!shared.controls.levels.is_blended(1));
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn yan_issiz_ozet_durumla_ayni_sarkiyi_ve_konumu_verir() {
    let path = temp_path("ozet.wav");
    write_wav(&path, 8_000, 1, 80_000, |f, _| (f % 40) as f64 / 80.0);
    let mut player = Player::new();
    assert!(player.is_untouched());
    let empty = player.now_playing_snapshot();
    assert_eq!(empty.state, PlaybackState::Idle);
    assert!(empty.track.is_none());
    player.load(&path, false).unwrap();
    assert!(!player.is_untouched());
    player.seek(4.0).unwrap();
    let snapshot = player.now_playing_snapshot();
    let status = player.status();
    assert_eq!(snapshot.state, status.state);
    assert_eq!(snapshot.track.map(|t| t.path), status.track.map(|t| t.path));
    assert!((snapshot.position_secs - status.position_secs).abs() < 0.2);
    player.shutdown();
}

/// `decode_with` gibi, ama çözme iş parçacığına dosya sonu kancası kurulur
/// ([`super::decode_thread::test_hook`]) ve isteğe bağlı plan verilir.
fn decode_with_end_hook(
    songs: &[&Path],
    controls: RenderControls,
    plan: Option<crate::audio::crossfade::planned::EnginePlan>,
    hook: impl FnMut(&SharedState) + Send + 'static,
) -> (Vec<Sample>, Arc<SharedState>) {
    let decoder = Decoder::open(songs[0]).unwrap();
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(songs.get(1).map(|p| p.to_path_buf()));
    if let Some(plan) = plan {
        shared.set_next_plan(Some(super::session::NextPlan {
            from: songs[0].to_path_buf(),
            to: songs[1].to_path_buf(),
            plan,
            tempo: crate::audio::crossfade::TempoMatch::Varispeed,
        }));
    }
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        super::decode_thread::test_hook::set_end_of_file(hook);
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => received.push(sample),
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    (received, shared)
}

#[test]
fn akilli_gecis_dosya_sonunda_kapatilinca_tek_seferlik_duz_karisim_olmaz() {
    // Yarış (inceleme bulgusu): bekletilen sonun uzunluğu (akıllı geçiş kipinde 2 sn) turun başında
    // okunur; kullanıcı düğmeyi tam çözücü dosyanın sonuna vardığı turda kapatırsa düz geçiş kararı
    // "kapalı" okur ve 2 sn'lik düz eşit güçlü karışım yapılırdı (düz geçiş süresi 0 iken). Kanca
    // bayrağı tam o iki okumanın arasında çevirir: zamanlamaya dayanmaz.
    let a = tone_song("akilli-yaris-a.wav", 440.0, 24_000);
    let b = tone_song("akilli-yaris-b.wav", 660.0, 20_000);
    let mut expected = decoded(&a);
    expected.extend(decoded(&b));
    let (received, shared) = decode_with_end_hook(&[&a, &b], planned_only(), None, |shared| {
        shared.controls.crossfade.set_planned_only(false);
    });
    assert!(!shared.controls.crossfade.planned_only(), "kanca çalıştı");
    assert!(
        !shared.controls.levels.is_blended(1),
        "düz geçiş süresi 0: karışım olmamalı"
    );
    assert!(received == expected, "A ve B boşluksuz art arda");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// `decode_planned` gibi, ama tüketici her örneği aldıktan sonra `watch` çağrılır (alınan örnek
/// sayısı ve ortak durumla): ayarı akışın belli bir yerinde değiştirmek için. Çözme halka tamponla
/// (4 096 örnek) ve bekletilen sonla sınırlıdır; tüketicinin önüne bundan fazla geçemez.
fn decode_planned_watching(
    songs: &[&Path],
    controls: RenderControls,
    plan: crate::audio::crossfade::planned::EnginePlan,
    mut watch: impl FnMut(usize, &SharedState),
) -> (Vec<Sample>, Arc<SharedState>) {
    let decoder = Decoder::open(songs[0]).unwrap();
    let converter = Converter::new(8_000, 2, 8_000, 2).unwrap();
    let spec = OutputSpec {
        sample_rate: 8_000,
        channels: 2,
        mode: OutputMode::Shared,
    };
    let (producer, mut consumer) = RingBuffer::<Sample>::new(4_096);
    let shared = Arc::new(SharedState::new(false, test_segment(), controls));
    shared.set_next(Some(songs[1].to_path_buf()));
    shared.set_next_plan(Some(super::session::NextPlan {
        from: songs[0].to_path_buf(),
        to: songs[1].to_path_buf(),
        plan,
        tempo: crate::audio::crossfade::TempoMatch::Varispeed,
    }));
    let thread_shared = Arc::clone(&shared);
    let handle = std::thread::spawn(move || {
        decode_loop(decoder, converter, spec, producer, &thread_shared, None)
    });
    let mut received = Vec::new();
    while !(shared.decode_done.load(Ordering::Acquire) && consumer.is_empty()) {
        match consumer.pop() {
            Ok(sample) => {
                received.push(sample);
                watch(received.len(), &shared);
            }
            Err(_) => std::thread::yield_now(),
        }
    }
    handle.join().unwrap();
    (received, shared)
}

#[test]
fn akilli_gecis_karisim_akarken_kapatilinca_karisim_sonuna_kadar_surer() {
    // A: 10 sn, B: 8 sn. Plan: A'nın 2. saniyesinden 6 sn, B'nin 0,5. saniyesinden. Karışım
    // başlayınca ("çalan şarkı" listesine B eklenince) düğme kapatılır. Çözme tüketicinin en çok
    // bekletilen son (2 sn) + halka tampon + bir dilim önündedir: tüketici pencere başından önceyse
    // çözme 6 sn'lik pencerenin (2.–8. sn) içindedir. Karışım yarıda kesilmez; akış hiç
    // kapatılmamış akışla bit bit aynı.
    let a = tone_song("akilli-akarken-a.wav", 440.0, 80_000);
    let b = tone_song("akilli-akarken-b.wav", 660.0, 64_000);
    let plan = engine_plan(2.0, 0.5, 6.0, 1.0);
    let (reference, _) = decode_planned(&[&a, &b], 8_000, planned_only(), Some(plan), None);
    let mut closed_at = None;
    let (received, shared) =
        decode_planned_watching(&[&a, &b], planned_only(), plan, |count, shared| {
            if closed_at.is_none() && shared.segments.lock().unwrap().len() == 2 {
                shared.controls.crossfade.set_planned_only(false);
                closed_at = Some(count / 2);
            }
        });
    // Kapatıldığında tüketici pencere başından öndedir: çözme ≤ 2 + 2 + 0,26 sn + dilim < 8 sn.
    let closed_at = closed_at.expect("karışım başladı");
    assert!(closed_at < 16_000, "kapatma karesi {closed_at}");
    assert!(!shared.controls.crossfade.active());
    assert!(shared.controls.levels.is_blended(1));
    assert_eq!(received.len(), reference.len());
    assert!(received == reference, "karışım sonuna kadar sürmeli");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn akilli_gecis_sarki_ortasinda_acilinca_plan_ustlenilir() {
    // Düğme kapalıyken çalmaya başlanır (bekletme yok); şarkının başında açılır. Çözme halka
    // tamponla sınırlı, plan penceresi (8. saniye) çok ilerde: plan üstlenilir, akış baştan açık
    // olan akışla bit bit aynı.
    let a = tone_song("akilli-acilir-a.wav", 440.0, 80_000);
    let b = tone_song("akilli-acilir-b.wav", 660.0, 20_000);
    let plan = engine_plan(8.0, 0.5, 1.0, 1.0);
    let (reference, _) = decode_planned(&[&a, &b], 8_000, planned_only(), Some(plan), None);
    let (received, shared) =
        decode_planned_watching(&[&a, &b], crossfading(0, false), plan, |count, shared| {
            if count == 1_000 {
                shared.controls.crossfade.set_planned_only(true);
            }
        });
    assert!(shared.controls.levels.is_blended(1), "plan üstlenildi");
    let segments = shared.segments.lock().unwrap().clone();
    assert_eq!(segments[1].first_output_frame, 8 * 8_000 + 4_000);
    assert_eq!(received.len(), reference.len());
    assert!(received == reference, "baştan açık akışla aynı olmalı");
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn kor_gecis_testi_sarkiyi_durdurur_bitince_kaldigi_yerde_acar() {
    use crate::audio::crossfade_abx::{tests::request, PairLabel};
    let (pair, dir) = request("kor-gecis-oynatici", 60.0);
    // Çalan şarkı 60 sn: çift hazırlanırken (saniyeler) bitmesin.
    let song = pair.outgoing.path.clone();
    let mut player = Player::new();
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.4));
    let status = player.crossfade_abx_start(&pair).unwrap();
    assert!(status.active && !status.answered);
    // Ses aygıtı teste geçti: şarkı oturumu kapandı, dönüş noktası saklandı.
    assert_eq!(player.state(), PlaybackState::Idle);
    let position = player.abx_resume.as_ref().unwrap().1;
    assert!(position > 0.3, "{position}");
    assert_eq!(
        player.crossfade_abx_select(PairLabel::One).playing,
        Some(PairLabel::One)
    );
    assert!(
        player
            .crossfade_abx_answer(PairLabel::Two, None)
            .unwrap()
            .answered
    );
    // Kör test (ABX) kurulunca kör geçiş testi kapanır; ikisi üst üste çalmaz, dönüş aynı.
    player.abx_start(&abx_request("kor-gecis-abx")).unwrap();
    assert!(!player.crossfade_abx_status().active);
    assert!(player.abx_status().active);
    player.crossfade_abx_start(&pair).unwrap();
    assert!(!player.abx_status().active);
    // Test kapanınca şarkı kaldığı yerde, duraklatılmış.
    assert!(!player.crossfade_abx_stop().active);
    assert_eq!(player.state(), PlaybackState::Paused);
    assert!((player.status().position_secs - position).abs() < 0.2);
    assert!(player.abx_resume.is_none());

    // Planı yapılamayan çift: çalan şarkı kesilmez, çift "plan yok" diye kaydedilir.
    player.load(&song, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.2));
    let mut unplannable = pair.clone();
    unplannable.incoming.plan_input.bpm = 90.0;
    let error = player.crossfade_abx_start(&unplannable).unwrap_err();
    assert!(error.to_string().contains("planı yapılamadı"), "{error}");
    assert_eq!(player.state(), PlaybackState::Playing);
    assert!(player.abx_resume.is_none());
    let file = crate::audio::crossfade_abx::results::read(&pair.results_path).unwrap();
    assert_eq!((file.trials.len(), file.skipped.len()), (1, 1));
    std::fs::remove_dir_all(dir).ok();
}

/// Kör geçiş çifti hazırlanırken (kilit dışında, saniyeler) kullanıcı başka şarkı açarsa bitmiş
/// hazırlık o şarkıyı durdurup çifti kurmaz (bağımsız inceleme Ö2).
#[test]
fn kor_gecis_hazirligi_surerken_sarki_acilirsa_cift_kurulmaz() {
    use crate::audio::crossfade_abx::{tests::request, CrossfadeAbx};
    let (pair, dir) = request("kor-gecis-donem-sarki", 60.0);
    let mut player = Player::new();
    let epoch = player.listening_epoch();
    let prepared = CrossfadeAbx::prepare(&pair).unwrap();
    // Hazırlık sürerken şarkı açıldı.
    player.load(&pair.outgoing.path, true).unwrap();
    assert!(wait_until(|| player.status().position_secs > 0.2));
    let error = player
        .crossfade_abx_install_unless_closed(prepared, epoch)
        .unwrap_err();
    assert!(error.to_string().contains("kurulmadı"), "{error}");
    assert_eq!(player.state(), PlaybackState::Playing);
    assert!(!player.crossfade_abx_status().active);
    std::fs::remove_dir_all(dir).ok();
}

/// Hazırlık sürerken ABX testi kurulursa bitmiş hazırlık ABX'i sessizce kapatmaz.
#[test]
fn kor_gecis_hazirligi_surerken_abx_kurulursa_cift_kurulmaz() {
    use crate::audio::crossfade_abx::{tests::request, CrossfadeAbx};
    let (pair, dir) = request("kor-gecis-donem-abx", 60.0);
    let mut player = Player::new();
    let epoch = player.listening_epoch();
    let prepared = CrossfadeAbx::prepare(&pair).unwrap();
    player
        .abx_start(&abx_request("kor-gecis-donem-abx"))
        .unwrap();
    assert!(player
        .crossfade_abx_install_unless_closed(prepared, epoch)
        .is_err());
    assert!(player.abx_status().active);
    assert!(!player.crossfade_abx_status().active);
    // Yeni dönemde hazırlanan çift kurulur (ABX kapanır: iki test aynı anda kurulmaz).
    let epoch = player.listening_epoch();
    let prepared = CrossfadeAbx::prepare(&pair).unwrap();
    assert!(
        player
            .crossfade_abx_install_unless_closed(prepared, epoch)
            .unwrap()
            .active
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn germede_gelen_sarki_pencerede_biterse_calma_hatasiz_surer() {
    use crate::audio::crossfade::TempoMatch;
    // A 3 sn, B 1 sn (8 kHz); plan B'yi 0,5. saniyeden 2 sn'lik pencereye alır: B pencerede biter ve
    // çözme döngüsü dönüştürücüyü ikinci kez boşaltır (bağımsız incelemenin bulgusu, 7 Aralık 2026).
    let a = tone_song("germe-erken-biten-a.wav", 440.0, 24_000);
    let b = tone_song("germe-erken-biten-b.wav", 660.0, 8_000);
    let mut lengths = Vec::new();
    for tempo in [TempoMatch::Varispeed, TempoMatch::Stretch] {
        let controls = crossfading(1, false);
        controls.crossfade.set_tempo_match(tempo);
        let (received, shared) = decode_planned(
            &[&a, &b],
            8_000,
            controls,
            Some(engine_plan(1.0, 0.5, 2.0, 1.02)),
            None,
        );
        assert!(shared.error().is_none(), "{tempo:?}: {:?}", shared.error());
        lengths.push(received.len());
    }
    assert_eq!(
        lengths[0], lengths[1],
        "germeli uzunluk varispeed'le aynı olmalı"
    );
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Sentetik şarkıyı ölçü başı vurgusuyla yazar: her dördüncü vuruşta kısa, parlak bir "zil" (ölçü
/// başını analiz bulsun; vurgusuz sentetik şarkıda ölçü güveni çoğu tempoda 0'dır).
fn write_accented(track: &crate::audio::crossfade::synthetic::SyntheticTrack, path: &Path) {
    let channels = usize::from(track.channels.max(1));
    let rate = f64::from(track.sample_rate);
    let mut samples = track.samples();
    let len = (0.12 * rate) as usize;
    let mut state = 0x9E37_79B9_7F4A_7C15_u64 ^ track.seed;
    for beat in track.beat_frames().into_iter().step_by(4) {
        for i in 0..len {
            let Some(frame) = samples.get_mut((beat + i) * channels..(beat + i + 1) * channels)
            else {
                break;
            };
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let noise = (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            let t = i as f64 / rate;
            let value = 0.12 * noise * (-t / 0.03).exp()
                + 0.15 * (2.0 * std::f64::consts::PI * 880.0 * t).sin() * (-t / 0.06).exp();
            for sample in frame {
                *sample += value;
            }
        }
    }
    crate::audio::crossfade::synthetic::write_wav_f32(
        path,
        track.sample_rate,
        track.channels,
        &samples,
    )
    .unwrap();
}

/// Boşluksuz geçişin yedek yolu (`adopt_analysis`, önceden başlatılmış analiz yoksa) oynatıcı kilidi altında davul
/// sorgusu yapmaz; vuruşlar analizle birlikte kilit dışında okunur.
#[test]
fn analiz_devralinirken_kilit_altinda_davul_sorgusu_yok() {
    use super::track_analysis::DRUM_READS;
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-devral-calan.wav");
    let other = ramp_song("davul-devral-yeni.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let hits = DrumHits {
        kick: vec![DrumHit {
            frame: 60,
            strength: 0.7,
        }],
        ..DrumHits::default()
    };
    drums::store(
        &cache,
        &other,
        FileStamp::of(&other).unwrap(),
        Status::Done,
        &hits,
    )
    .unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    DRUM_READS.with(|reads| reads.set(0));
    player.adopt_analysis(&other);
    let job = player
        .take_adopt_job()
        .expect("analiz kilit dışında başlar");
    assert_eq!(
        DRUM_READS.with(|reads| reads.get()),
        0,
        "kilit altında sorgu"
    );
    player.finish_adopt(job.start());
    let adopted = Arc::clone(&player.analysis_for(&other).unwrap().spectrogram);
    assert!(wait_until_state(|| adopted.is_settled()));
    assert_eq!(
        adopted.drums().as_deref(),
        Some(&hits),
        "kilit dışında gelir"
    );
    for p in [&path, &other] {
        std::fs::remove_file(p).ok();
    }
}

/// Davul okuması hata verirse (veritabanı meşgul) önceki vuruşlar silinmez ve okuma bir süre sonra yeniden denenir:
/// sayaç ilerlemiş olsa da şarkı vuruşsuz kalmaz.
#[test]
fn davul_okumasi_basarisiz_olursa_vuruslar_kalir_ve_yeniden_denenir() {
    use super::track_analysis::FAIL_DRUM_READS;
    use crate::analysis::drums::{self, DrumHit, DrumHits, Status};
    let path = ramp_song("davul-hata.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let stamp = FileStamp::of(&path).unwrap();
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let spectrogram = Arc::clone(&player.analysis.as_ref().unwrap().spectrogram);
    assert!(wait_until_state(|| spectrogram.is_settled()));
    let hits = |frame| DrumHits {
        kick: vec![DrumHit {
            frame,
            strength: 0.9,
        }],
        ..DrumHits::default()
    };
    let (old, new) = (hits(100), hits(200));
    drums::store(&cache, &path, stamp, Status::Done, &old).unwrap();
    player.refresh_drums();
    assert_eq!(spectrogram.drums().as_deref(), Some(&old));

    drums::store(&cache, &path, stamp, Status::Done, &new).unwrap();
    let now = std::time::Instant::now();
    FAIL_DRUM_READS.with(|fail| fail.set(true));
    player
        .drum_refresh_at(now)
        .expect("kayıtlar değişti")
        .apply_at(now);
    FAIL_DRUM_READS.with(|fail| fail.set(false));
    assert_eq!(
        spectrogram.drums().as_deref(),
        Some(&old),
        "okunamayınca önceki vuruşlar silinmez"
    );
    assert!(
        player.drum_refresh_at(now).is_none(),
        "hemen yeniden denenmez (her kare sorgu olmasın)"
    );
    player
        .drum_refresh_at(now + Duration::from_secs(5))
        .expect("bir süre sonra yeniden denenir")
        .apply_at(now + Duration::from_secs(5));
    assert_eq!(spectrogram.drums().as_deref(), Some(&new));
    assert!(
        player
            .drum_refresh_at(now + Duration::from_secs(10))
            .is_none(),
        "başarılı okumadan sonra yeniden okunmaz"
    );
    std::fs::remove_file(path).ok();
}

/// Sıradaki şarkı bildirilirken analiz önbelleği oynatıcı kilidi altında okunmaz: veritabanı meşgulken (kütüphane
/// taraması) kilit altındaki iş beklemez; okuma kilit dışında yapılır ve sonuç yerleşir.
#[test]
fn siradaki_bildirilirken_kilit_altinda_onbellek_beklenmez() {
    let path = ramp_song("onbellek-kilit-calan.wav");
    let next = ramp_song("onbellek-kilit-siradaki.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let busy = cache.lock_for_test();
    let (sent, received) = std::sync::mpsc::channel();
    let job = std::thread::scope(|scope| {
        scope.spawn(|| {
            // Oynatıcı kilidi altında yapılanlar (`commands::set_next_track`).
            sent.send(player.begin_next(Some(next.clone()), false)).ok();
        });
        let waited = received.recv_timeout(Duration::from_secs(2));
        drop(busy);
        waited.expect("kilit altındaki iş analiz önbelleğini bekledi")
    });
    assert!(player.analysis_for(&next).is_none(), "henüz başlamadı");
    player.finish_next(job.expect("sıradakinin analizi gerekir").start());
    let later = Arc::clone(&player.analysis_for(&next).unwrap().spectrogram);
    assert!(wait_until_state(|| later.is_settled()));
    for p in [&path, &next] {
        std::fs::remove_file(p).ok();
    }
}

/// Boşluksuz geçişin yedek yolu (`adopt_analysis`, önceden başlatılmış analiz yoksa) oynatıcı kilidi altında analiz
/// önbelleğini beklemez (kütüphane taraması veritabanını tutuyorsa 5 sn'ye kadar): analiz kilit dışında başlatılır
/// (`take_adopt_job`, `finish_adopt`), aynı şarkı için iki kez başlatılmaz.
#[test]
fn analiz_devralinirken_kilit_altinda_onbellek_beklenmez() {
    let path = ramp_song("devral-kilit-calan.wav");
    let other = ramp_song("devral-kilit-yeni.wav");
    let cache = Arc::new(AnalysisCache::open_in_memory().unwrap());
    let mut player = Player::new();
    player.set_analysis_cache(Arc::clone(&cache));
    player.load(&path, false).unwrap();
    let busy = cache.lock_for_test();
    let (sent, received) = std::sync::mpsc::channel();
    let job = std::thread::scope(|scope| {
        scope.spawn(|| {
            // Oynatıcı kilidi altında yapılanlar (`commands::visual_frame`).
            player.adopt_analysis(&other);
            sent.send(player.take_adopt_job()).ok();
        });
        let waited = received.recv_timeout(Duration::from_secs(2));
        drop(busy);
        waited.expect("kilit altındaki iş analiz önbelleğini bekledi")
    });
    let job = job.expect("devralınan şarkının analizi gerekir");
    assert!(player.analysis_for(&other).is_none(), "henüz başlamadı");
    // Sonraki kareler aynı şarkı için ikinci iş çıkarmaz.
    player.adopt_analysis(&other);
    assert!(player.take_adopt_job().is_none(), "ikinci kopya yok");
    player.finish_adopt(job.start());
    let adopted = Arc::clone(&player.analysis_for(&other).unwrap().spectrogram);
    assert!(wait_until_state(|| adopted.is_settled()));
    for p in [&path, &other] {
        std::fs::remove_file(p).ok();
    }
}

/// Devralınan şarkının analizi kilit dışında hazırlanırken başka şarkı açıldıysa ya da boşluksuz geçiş başka şarkıya
/// geçtiyse geç gelen sonuç atılır (iptal edilir).
#[test]
fn devralinan_analiz_gec_gelirse_atilir() {
    let path = ramp_song("devral-gec-calan.wav");
    let a = ramp_song("devral-gec-a.wav");
    let b = ramp_song("devral-gec-b.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();

    // A devralındı, analizi sürerken boşluksuz geçiş B'ye geçti: A'nınki atılır, B'ninki yerleşir.
    player.adopt_analysis(&a);
    let job_a = player.take_adopt_job().unwrap();
    player.adopt_analysis(&b);
    let job_b = player.take_adopt_job().unwrap();
    let late_a = job_a.start();
    let a_spectrogram = Arc::clone(&late_a.analysis.as_ref().unwrap().spectrogram);
    player.finish_adopt(late_a);
    assert!(
        a_spectrogram.is_cancelled(),
        "eski şarkının analizi iptal edilir"
    );
    assert!(player.analysis.is_none());
    player.finish_adopt(job_b.start());
    assert!(player.analysis_for(&b).is_some());

    // A devralındı, analizi sürerken başka şarkı açılıyor (hazırlık kilit dışında): geç gelen hazırlık sırasında
    // gelse de atılır, açılan şarkınınki kalır.
    player.adopt_analysis(&a);
    let job = player.take_adopt_job().unwrap();
    let transition = player.begin_transition(&path, false, None);
    let late = job.start();
    let late_spectrogram = Arc::clone(&late.analysis.as_ref().unwrap().spectrogram);
    player.finish_adopt(late);
    assert!(player.analysis.is_none(), "açılış sürerken yerleşmez");
    player.install(Player::prepare(transition)).unwrap();
    let opened = Arc::clone(&player.analysis_for(&path).unwrap().spectrogram);
    assert!(late_spectrogram.is_cancelled(), "geç gelen atılır");
    assert!(Arc::ptr_eq(
        &opened,
        &player.analysis.as_ref().unwrap().spectrogram
    ));
    for p in [&path, &a, &b] {
        std::fs::remove_file(p).ok();
    }
}

/// Sıradaki şarkının analizi kilit dışında hazırlanırken şarkı boşluksuz geçişle çalmaya başlarsa (yedek yol) ikinci
/// iş çıkmaz, sıradakinin sonucu devralınır; devralma sürerken aynı şarkı yeniden sıradaki bildirilirse de ikinci iş
/// çıkmaz. Aynı şarkı için tek analiz kalır; sıradaki aynı şarkıysa oturum onu görür.
#[test]
fn siradakinin_analizi_ile_devralma_cakisinca_tek_kopya_kalir() {
    let path = ramp_song("cakisma-calan.wav");
    let b = ramp_song("cakisma-b.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();

    // A: sıradaki işi uçuşta, şarkı çalmaya başladı.
    let job = player.begin_next(Some(b.clone()), false).unwrap();
    player.adopt_analysis(&b);
    assert!(player.take_adopt_job().is_none(), "sıradakinin işi bekler");
    player.finish_next(job.start());
    player.adopt_analysis(&b);
    assert!(player.take_adopt_job().is_none());
    assert!(
        player.analysis_for(&b).is_some(),
        "sıradakinin sonucu devralınır"
    );
    assert!(player.next_analysis.is_none(), "tek kopya");

    // B: devralma uçuşta, aynı şarkı yeniden sıradaki bildirildi.
    player.load(&path, false).unwrap();
    player.adopt_analysis(&b);
    let adopt = player.take_adopt_job().unwrap();
    assert!(
        player.begin_next(Some(b.clone()), false).is_none(),
        "devralma sürerken ikinci iş yok"
    );
    player.finish_adopt(adopt.start());
    assert!(player.analysis_for(&b).is_some());
    assert!(player.next_analysis.is_none(), "tek kopya");
    let session = player.session.as_ref().unwrap();
    assert!(
        session.shared.next_analysis_for(&b).is_some(),
        "oturum sıradakinin (devralınanın) analizini görür"
    );
    for p in [&path, &b] {
        std::fs::remove_file(p).ok();
    }
}

/// Kilit dışında başlatılan analiz gelene kadar sıradaki değiştiyse ya da şarkı boşluksuz geçişle çalmaya
/// başladıysa sonuç atılır (iptal edilir); en son bildirilen şarkının analizi yerleşir.
#[test]
fn siradakinin_analizi_gec_gelirse_yalnizca_guncelse_yerlesir() {
    let path = ramp_song("gec-analiz-calan.wav");
    let a = ramp_song("gec-analiz-a.wav");
    let b = ramp_song("gec-analiz-b.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();

    // A bildirildi, analizi sürerken B bildirildi: A'nınki atılır, B'ninki yerleşir.
    let job_a = player.begin_next(Some(a.clone()), false).unwrap();
    let job_b = player.begin_next(Some(b.clone()), false).unwrap();
    let late_a = job_a.start();
    let a_spectrogram = Arc::clone(&late_a.analysis.as_ref().unwrap().spectrogram);
    player.finish_next(late_a);
    assert!(
        a_spectrogram.is_cancelled(),
        "eski sıradakinin analizi iptal edilir"
    );
    assert!(player.analysis_for(&a).is_none());
    player.finish_next(job_b.start());
    assert!(player.analysis_for(&b).is_some());

    // Aynı şarkı iki kez bildirildi (arada başka biri): ikinci sonuç ilkinin üstüne yazılmaz.
    let first = player.begin_next(Some(a.clone()), false).unwrap().start();
    assert!(player.begin_next(Some(b.clone()), false).is_some());
    let second = player.begin_next(Some(a.clone()), false).unwrap().start();
    let second_spectrogram = Arc::clone(&second.analysis.as_ref().unwrap().spectrogram);
    player.finish_next(first);
    let installed = Arc::clone(&player.analysis_for(&a).unwrap().spectrogram);
    player.finish_next(second);
    assert!(Arc::ptr_eq(
        &installed,
        &player.analysis_for(&a).unwrap().spectrogram
    ));
    assert!(second_spectrogram.is_cancelled());

    // Şarkı analizi gelmeden çalmaya başladı (yedek yol sıradakinin işini bekler), arada sıra değişti: sıradakinin
    // geç sonucu atılır, devralma kendi işini çıkarır.
    let job = player.begin_next(Some(b.clone()), false).unwrap();
    player.adopt_analysis(&b);
    assert!(
        player.take_adopt_job().is_none(),
        "sıradakinin işi beklenir"
    );
    assert!(player.begin_next(None, false).is_none());
    let late = job.start();
    let late_spectrogram = Arc::clone(&late.analysis.as_ref().unwrap().spectrogram);
    player.finish_next(late);
    assert!(late_spectrogram.is_cancelled(), "geç gelen atılır");
    player.adopt_analysis(&b);
    let adopt = player
        .take_adopt_job()
        .expect("devralma kendi işini çıkarır");
    player.finish_adopt(adopt.start());
    assert!(player.analysis_for(&b).is_some());
    assert!(player.next_analysis.is_none());
    for p in [&path, &a, &b] {
        std::fs::remove_file(p).ok();
    }
}

/// Kilit dışında başlatılan sıradaki şarkı analizi yerleşince oturuma da verilir: akıllı geçiş gelen şarkının ses
/// yüksekliğini ve bas tepelerini ondan okur (yoksa tahminde kalırdı).
#[test]
fn siradakinin_analizi_yerlesince_oturuma_verilir() {
    let path = ramp_song("oturum-analiz-calan.wav");
    let next = ramp_song("oturum-analiz-siradaki.wav");
    let mut player = Player::new();
    player.load(&path, false).unwrap();
    let job = player.begin_next(Some(next.clone()), false).unwrap();
    let session = player.session.as_ref().unwrap();
    assert!(session.shared.next_analysis_for(&next).is_none());
    player.finish_next(job.start());
    let session = player.session.as_ref().unwrap();
    assert!(
        session.shared.next_analysis_for(&next).is_some(),
        "oturum sıradakinin analizini görmeli"
    );
    for p in [&path, &next] {
        std::fs::remove_file(p).ok();
    }
}

/// Başka bir şarkı açılınca sıradakinin analizi (çalan şarkıya bağlı olduğu için) atılır; arayüz aynı sıradakini
/// yeniden bildirince analizi yeniden başlar (eskiden yol aynı diye başlamıyordu: geçiş planı ve ses yüksekliği
/// tahminde kalıyordu). Analiz sürerken aynı şarkıyı yeniden bildirmek ikinci kopya başlatmaz.
#[test]
fn baska_sarki_acilinca_ayni_siradakinin_analizi_yeniden_baslar() {
    let x = ramp_song("yeniden-siradaki-x.wav");
    let c = ramp_song("yeniden-siradaki-c.wav");
    let d = ramp_song("yeniden-siradaki-d.wav");
    let mut player = Player::new();
    player.load(&x, false).unwrap();
    player.set_next(Some(d.clone()));
    assert!(player.analysis_for(&d).is_some());
    player.load(&c, false).unwrap();
    let job = player.begin_next(Some(d.clone()), false);
    assert!(job.is_some(), "analiz yeniden başlamalı");
    assert!(
        player.begin_next(Some(d.clone()), false).is_none(),
        "analiz sürerken ikinci kopya yok"
    );
    player.finish_next(job.unwrap().start());
    assert!(player.analysis_for(&d).is_some());
    assert!(
        player.begin_next(Some(d.clone()), false).is_none(),
        "analizi varken yeniden başlamaz"
    );
    for p in [&x, &c, &d] {
        std::fs::remove_file(p).ok();
    }
}
