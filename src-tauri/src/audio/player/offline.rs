//! Çevrimdışı çalma (ölçüm araçları için; yol haritası P2): oynatıcının gerçek yolu aygıtsız
//! çalıştırılır ve duyulacak çıktı yakalanır.
//!
//! Oturumun kurduğu iki iş parçacığının aynısı kullanılır: çözme iş parçacığı ([`decode_loop`]:
//! dönüştürücü, boşluksuz geçiş, akıllı geçiş karışımı) halka tamponu doldurur, ses çıkışının
//! işleyicisi ([`Renderer`]: ekolayzer, ses yüksekliği eşitlemesi, taşma koruması) onu 10 ms'lik
//! bloklarla boşaltır (WASAPI'nin olağan dönemi). Fark yalnızca aygıtta: bloklar hoparlöre değil
//! belleğe yazılır ve işleyici veri hazır olunca çalışır (takılma olmaz, zaman hızlandırılmıştır).
//! Ses aygıtının kendi gecikmesi ölçülmez.
//!
//! Gerçek zamanlı ses yoluna dokunulmaz: bu dosyadaki her şey çağıranın iş parçacığında ve
//! kısa ömürlü bir çözme iş parçacığında çalışır.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rtrb::RingBuffer;

use super::decode_thread::decode_loop;
use super::session::{NextPlan, Segment, SharedState, RING_SECONDS};
use crate::analysis::spectrogram::Spectrogram;
use crate::audio::crossfade::planned::EnginePlan;
use crate::audio::crossfade::{CrossfadeControl, OutroEffect, TempoMatch};
use crate::audio::decode::Decoder;
use crate::audio::loudness::Loudness;
use crate::audio::normalize::{LoudnessControl, TrackLevels};
use crate::audio::output::{OutputMode, OutputSpec};
use crate::audio::render::{RenderControls, Renderer};
use crate::audio::resample::Converter;
use crate::audio::{AudioError, Sample};

/// İşleyicinin bir turda doldurduğu süre (saniye): WASAPI paylaşımlı modun olağan dönemi.
const BLOCK_SECONDS: f64 = 0.01;
/// Halka tamponda yeterli veri yokken çağıranın bekleme aralığı.
const WAIT: Duration = Duration::from_millis(1);

/// Çevrimdışı çalmanın isteği.
#[derive(Debug, Clone)]
pub struct OfflineRequest {
    /// Oturumun açıldığı şarkı.
    pub first: PathBuf,
    /// Sıradaki şarkı (boşluksuz ya da akıllı geçişle gelir).
    pub next: Option<PathBuf>,
    /// İlk şarkının başlangıç noktası (saniye; 0: baştan). Oynatıcının sarmasıyla aynı yoldan.
    pub start_secs: f64,
    /// Sanal aygıtın örnekleme hızı (paylaşımlı mod).
    pub device_rate: u32,
    /// Akıllı geçişin süresi (saniye; 0 = kapalı).
    pub crossfade_secs: u8,
    /// Ses yüksekliği eşitlemesi (−14 LUFS).
    pub normalize: bool,
    /// Şarkıların ölçülmüş ses yükseklikleri (analizden; `None`: ölçülemedi, eşitlenmez).
    pub first_loudness: Option<Loudness>,
    pub next_loudness: Option<Loudness>,
    /// En çok bu kadar çıkış karesi yakalanır (sonra çalma durdurulur); `None`: sonuna kadar.
    pub max_frames: Option<usize>,
    /// Planlı geçiş (P4b): `first` → `next` çiftinin motor planı; `None`: bekletmeli düz geçiş.
    pub plan: Option<EnginePlan>,
    /// İlk şarkının çalma hızı (1 = normal). Yalnızca ölçüm içindir: planlı geçişte gelen şarkının
    /// tek başına çalınışı aynı hızla karşılaştırılır. Oynatıcı oturumu hep normal hızda açar.
    pub first_speed: f64,
    /// Hızın uygulanışı (P6): planlı geçişte gelen şarkının ve `first_speed`'in. Oynatıcının varsayılanı
    /// [`TempoMatch::Varispeed`].
    pub tempo: TempoMatch,
}

/// Çalınan bir şarkının çıkış akışındaki yeri (oynatıcının konum hesabıyla aynı).
#[derive(Debug, Clone, PartialEq)]
pub struct OfflineSegment {
    pub path: PathBuf,
    /// Şarkının örnekleme hızı.
    pub sample_rate: u32,
    /// Şarkının "çalan şarkı" olduğu çıkış karesi.
    pub first_output_frame: u64,
    /// O karedeki şarkı konumu (şarkı karesi).
    pub start_frame: u64,
    /// Şarkı hızı / aygıt hızı.
    pub rate_ratio: f64,
}

impl OfflineSegment {
    /// Şarkı zamanının (saniye) oynatıcının saatindeki çıkış karesi (kesirli). Taşma korumasının
    /// gecikmesi dahil değildir ([`OfflineRender::latency_frames`]).
    pub fn output_frame(&self, song_secs: f64) -> f64 {
        let song_frame = song_secs * f64::from(self.sample_rate);
        self.first_output_frame as f64
            + (song_frame - self.start_frame as f64) / self.rate_ratio.max(1e-12)
    }
}

/// Çevrimdışı çalmanın sonucu.
#[derive(Debug, Clone)]
pub struct OfflineRender {
    /// Aygıtın örnekleme hızı ve kanal sayısı.
    pub sample_rate: u32,
    pub channels: usize,
    /// İşleyicinin aygıta yazdığı örnekler (kanallar iç içe). `i`. kare, halka tampondaki
    /// `i − latency_frames`. karenin duyulan hâlidir.
    pub samples: Vec<Sample>,
    /// Taşma korumasının gecikmesi (kare): ses, oynatıcının saatinden bu kadar sonra çıkar.
    pub latency_frames: usize,
    /// Oturumda çalınan şarkılar.
    pub segments: Vec<OfflineSegment>,
    /// Akıllı geçiş yapıldı mı (sıradaki şarkı öncekiyle üst üste bindi).
    pub blended: bool,
}

impl OfflineRender {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }
}

/// Şarkıyı (ve sıradakini) oynatıcının yolundan aygıtsız çalar; duyulacak çıktıyı döndürür.
pub fn render_offline(request: &OfflineRequest) -> Result<OfflineRender, AudioError> {
    render_offline_with(request, false)
}

/// [`render_offline`], ama planlı geçişte bas takası (P5) `bass_swap` ile seçilir. Oynatıcı
/// takası açık kurar ([`crate::audio::crossfade::bass_swap::DEFAULT_ENABLED`]); ölçüm aracı iki
/// durumu da çalar (önce/sonra). Çıkış efekti yok (oynatıcının varsayılanı).
pub fn render_offline_with(
    request: &OfflineRequest,
    bass_swap: bool,
) -> Result<OfflineRender, AudioError> {
    render_offline_styled(request, bass_swap, OutroEffect::None)
}

/// [`render_offline_with`], ama planlı geçişte giden şarkının çıkış efekti (P7) de seçilir.
pub fn render_offline_styled(
    request: &OfflineRequest,
    bass_swap: bool,
    outro: OutroEffect,
) -> Result<OfflineRender, AudioError> {
    let mut decoder = Decoder::open(&request.first)?;
    let start_frame = if request.start_secs > 0.0 {
        decoder.seek(request.start_secs)?
    } else {
        0
    };
    let info = decoder.info().clone();
    let channels = Converter::output_channels(info.channels);
    let spec = OutputSpec {
        sample_rate: request.device_rate,
        channels,
        mode: OutputMode::Shared,
    };
    let converter = Converter::with_tempo(
        info.sample_rate,
        info.channels,
        spec.sample_rate,
        channels,
        request.first_speed,
        request.tempo == TempoMatch::Stretch,
    )?;
    let loudness = Arc::new(LoudnessControl::new(request.normalize));
    let levels = Arc::new(TrackLevels::new());
    // Oturumun kurulumundaki gibi: ilk şarkının ölçümü ilk örnekten uygulanır (ses çıkışı
    // ölçümü beklemez).
    levels.set_loudness(0, request.first_loudness);
    levels.set_album_mode(loudness.album_active());
    let controls = RenderControls {
        crossfade: Arc::new({
            let control = CrossfadeControl::with_bass_swap(request.crossfade_secs, bass_swap);
            control.set_outro_effect(outro);
            control.set_tempo_match(request.tempo);
            control
        }),
        loudness,
        levels: Arc::clone(&levels),
        ..RenderControls::default()
    };
    let speed = if request.first_speed.is_finite() && request.first_speed > 0.0 {
        request.first_speed
    } else {
        1.0
    };
    let first = Segment {
        info: info.clone(),
        first_output_frame: 0,
        start_frame,
        rate_ratio: f64::from(info.sample_rate) * speed / f64::from(spec.sample_rate),
        speed,
    };
    let shared = Arc::new(SharedState::new(false, first, controls.clone()));
    if let Some(next) = &request.next {
        shared.set_next_analysis(Some((next.clone(), measured(request.next_loudness))));
        shared.set_next(Some(next.clone()));
        shared.set_next_plan(request.plan.map(|plan| NextPlan {
            from: request.first.clone(),
            to: next.clone(),
            plan,
            tempo: request.tempo,
        }));
    }
    let analysis = Some(measured(request.first_loudness));
    let capacity = spec.sample_rate as usize * channels * RING_SECONDS;
    let (producer, mut consumer) = RingBuffer::<Sample>::new(capacity);
    let decode_shared = Arc::clone(&shared);
    let decode = std::thread::Builder::new()
        .name("lyraska-cevrimdisi-cozme".to_owned())
        .spawn(move || decode_loop(decoder, converter, spec, producer, &decode_shared, analysis))
        .map_err(|e| AudioError::Decode(e.to_string()))?;

    let mut renderer = Renderer::new(channels, spec.sample_rate, controls);
    let latency_frames = renderer.latency_frames();
    let block = ((f64::from(spec.sample_rate) * BLOCK_SECONDS) as usize).max(1);
    let limit = request.max_frames.unwrap_or(usize::MAX);
    let captured = capture(
        &shared.decode_done,
        &|| decode.is_finished(),
        &mut renderer,
        &mut consumer,
        channels,
        block,
        limit,
    );
    let Captured {
        mut samples,
        missing,
        died,
    } = captured;
    shared.stop.store(true, Ordering::Release);
    decode
        .join()
        .map_err(|_| AudioError::Decode("çözme iş parçacığı çöktü".to_owned()))?;
    if let Some(error) = shared.error() {
        return Err(AudioError::Decode(error));
    }
    if died {
        return Err(AudioError::Decode(
            "çözme iş parçacığı bitti ama tamamlandığını bildirmedi".to_owned(),
        ));
    }
    if missing > 0 {
        return Err(AudioError::Output(format!(
            "çevrimdışı çalmada {missing} kare eksik kaldı"
        )));
    }
    // Taşma korumasının gecikme hattında kalan son kareler (sonrası sessizlik).
    if samples.len() / channels < limit {
        let mut tail = vec![0.0; latency_frames * channels];
        let (_, mut empty) = RingBuffer::<Sample>::new(1);
        renderer.render(&mut empty, &mut tail, false);
        samples.extend_from_slice(&tail);
    }
    samples.truncate(limit.saturating_mul(channels));

    let segments = shared
        .segments
        .lock()
        .map(|segments| {
            segments
                .iter()
                .map(|s| OfflineSegment {
                    path: s.info.path.clone(),
                    sample_rate: s.info.sample_rate,
                    first_output_frame: s.first_output_frame,
                    start_frame: s.start_frame,
                    rate_ratio: s.rate_ratio,
                })
                .collect()
        })
        .unwrap_or_default();
    let blended = shared.controls.levels.is_blended(1);
    Ok(OfflineRender {
        sample_rate: spec.sample_rate,
        channels,
        samples,
        latency_frames,
        segments,
        blended,
    })
}

/// [`capture`]'ın sonucu.
struct Captured {
    samples: Vec<Sample>,
    /// İşleyicinin dolduramadığı kare sayısı.
    missing: usize,
    /// Çözme iş parçacığı "bitti" demeden sona erdi (çöktü ya da erken döndü).
    died: bool,
}

/// İşleyiciyi halka tampon boşalana (ya da `limit` kareye) kadar 10 ms'lik bloklarla çalıştırır.
/// `decode_done`: çözme iş parçacığının "bitti" bayrağı; `finished`: iş parçacığının kendisi
/// bitti mi. İş parçacığı bayrağı kurmadan biterse (çökme) beklenmez: tamponda kalan veri
/// boşaltılır ve `died` döner.
fn capture(
    decode_done: &AtomicBool,
    finished: &dyn Fn() -> bool,
    renderer: &mut Renderer,
    consumer: &mut rtrb::Consumer<Sample>,
    channels: usize,
    block: usize,
    limit: usize,
) -> Captured {
    let mut samples: Vec<Sample> = Vec::new();
    let mut out = vec![0.0; block * channels];
    let mut missing = 0usize;
    let mut died = false;
    loop {
        // Önce iş parçacığına, sonra tampona bakılır: bitmişse yazdığı her şey görünür.
        let ended = finished();
        let done = decode_done.load(Ordering::Acquire);
        let ready = consumer.slots() / channels;
        if samples.len() / channels >= limit {
            break;
        }
        let over = done || ended;
        if ready >= block || (over && ready > 0) {
            let frames = ready.min(block);
            let outcome = renderer.render(consumer, &mut out[..frames * channels], false);
            missing += outcome.frames_missing;
            samples.extend_from_slice(&out[..frames * channels]);
        } else if over {
            died = !done;
            break;
        } else {
            std::thread::sleep(WAIT);
        }
    }
    Captured {
        samples,
        missing,
        died,
    }
}

/// Yalnızca ses yüksekliği ölçümünü taşıyan analiz (oynatıcının analizi bunu böyle verir).
fn measured(loudness: Option<Loudness>) -> Arc<Spectrogram> {
    let spectrogram = Spectrogram::new();
    spectrogram.set_measured_loudness(loudness);
    spectrogram
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::{sine, temp_path, write_wav};
    use std::path::Path;

    fn request(first: &Path, next: Option<&Path>, crossfade: u8) -> OfflineRequest {
        OfflineRequest {
            first: first.to_path_buf(),
            next: next.map(Path::to_path_buf),
            start_secs: 0.0,
            device_rate: 48_000,
            crossfade_secs: crossfade,
            normalize: false,
            first_loudness: None,
            next_loudness: None,
            max_frames: None,
            plan: None,
            first_speed: 1.0,
            tempo: TempoMatch::Varispeed,
        }
    }

    #[test]
    fn cevrimdisi_calma_sarkiyi_aynen_ve_gecikmeyle_verir() {
        // 48 kHz stereo, aygıt 48 kHz: dönüştürme yok; çıktı yalnızca açılıştaki 10 ms'lik ses
        // geçişi ve taşma korumasının gecikmesi kadar kayar.
        let path = temp_path("cevrimdisi-tek.wav");
        write_wav(&path, 48_000, 2, 48_000, |f, c| {
            if c == 0 {
                0.3 * sine(440.0, 48_000, f)
            } else {
                0.2 * sine(660.0, 48_000, f)
            }
        });
        let render = render_offline(&request(&path, None, 0)).unwrap();
        assert_eq!(render.channels, 2);
        assert!(!render.blended);
        let d = render.latency_frames;
        assert!(d > 0);
        assert_eq!(render.frames(), 48_000 + d);
        // Açılış geçişinden (10 ms) sonra örnekler 16 bitlik dosyanın kendisi (gecikmeyle).
        for frame in 1_000..48_000 {
            let want = 0.3 * sine(440.0, 48_000, frame);
            let got = render.samples[(frame + d) * 2];
            assert!((got - want).abs() < 1e-4, "kare {frame}: {got} != {want}");
        }
        assert_eq!(render.segments.len(), 1);
        assert_eq!(render.segments[0].output_frame(0.5), 24_000.0);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn olen_cozme_is_parcacigi_sonsuz_beklemez() {
        // Çözme iş parçacığı "bitti" bayrağını kurmadan sona erdi (çökme): döngü beklemeden
        // çıkar ve bunu bildirir; tamponda kalan veri yine de boşaltılır.
        let controls = RenderControls::default();
        let mut renderer = Renderer::new(2, 48_000, controls);
        let (mut producer, mut consumer) = RingBuffer::<Sample>::new(48_000 * 2);
        for _ in 0..(1_000 * 2) {
            producer.push(0.25).unwrap();
        }
        let done = AtomicBool::new(false);
        let started = std::time::Instant::now();
        let captured = capture(
            &done,
            &|| true,
            &mut renderer,
            &mut consumer,
            2,
            480,
            usize::MAX,
        );
        assert!(captured.died);
        assert_eq!(captured.samples.len(), 1_000 * 2);
        assert!(started.elapsed() < Duration::from_secs(5));
        // Bayrak kurulmuşsa (olağan bitiş) `died` yok.
        let done = AtomicBool::new(true);
        let (_producer, mut consumer) = RingBuffer::<Sample>::new(16);
        let captured = capture(
            &done,
            &|| true,
            &mut renderer,
            &mut consumer,
            2,
            480,
            usize::MAX,
        );
        assert!(!captured.died && captured.samples.is_empty());
    }

    #[test]
    fn cevrimdisi_calmada_gecis_yapilir_ve_yerleri_bildirilir() {
        let a = temp_path("cevrimdisi-a.wav");
        let b = temp_path("cevrimdisi-b.wav");
        write_wav(&a, 48_000, 2, 48_000 * 3, |f, _| {
            0.3 * sine(300.0, 48_000, f)
        });
        write_wav(&b, 32_000, 1, 32_000 * 3, |f, _| {
            0.3 * sine(500.0, 32_000, f)
        });
        let render = render_offline(&request(&a, Some(&b), 1)).unwrap();
        assert!(render.blended);
        assert_eq!(render.segments.len(), 2);
        let incoming = &render.segments[1];
        // Geçiş giden şarkının son 1 sn'si: gelen 2. saniyede başlar, ortada çalan şarkı olur.
        assert_eq!(incoming.first_output_frame, 96_000 + 24_000);
        assert!((incoming.output_frame(0.0) - 96_000.0).abs() < 1e-9);
        assert_eq!(render.frames(), 48_000 * 5 + render.latency_frames);
        // Sınırla yakalama.
        let mut short = request(&a, Some(&b), 1);
        short.max_frames = Some(10_000);
        assert_eq!(render_offline(&short).unwrap().frames(), 10_000);
        std::fs::remove_file(a).ok();
        std::fs::remove_file(b).ok();
    }
}
