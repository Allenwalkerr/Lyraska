//! Klavyedeki medya tuşları ve Windows sistem medya kontrolleri (SMTC: ses düzeyi panelindeki
//! şarkı adı, kapak ve düğmeler).
//!
//! İki yön vardır:
//! - **Tuş → program:** Windows'un bildirdiği düğme basışı ([`MediaButton`]) arayüze olayla gider
//!   ([`MEDIA_BUTTON_EVENT`]); çalma sırası arayüzde yaşadığı için Sonraki/Önceki'yi o uygular
//!   (`src/lib/mediaKeys.ts`). Program arka plandayken de çalışır: tuşu işletim sistemi bildirir.
//! - **Program → Windows:** çekirdek çalan şarkıyı ve durumu kendi iş parçacığında yoklar
//!   (WebView küçültülünce yavaşlar); yalnızca değişince Windows'a yazılır ([`plan`]).
//!
//! Kararlar (gerekçe `docs/MIMARI.md`): `souvlaki` (MIT) yalnızca Windows'ta bağımlılıktır; WinRT/Win32
//! çağrılarının `unsafe`'i kütüphanenin içindedir, bu kodda `unsafe` yoktur. Ağ yok. Windows dışında
//! bu modülün yalnızca saf kısmı (düğme adları, ne zaman güncelleneceği) derlenir ve sınanır.

use std::time::Duration;

use crate::audio::player::PlaybackState;

/// Arayüze giden olayın adı (`src/lib/backend.ts`: `MEDIA_BUTTON_EVENT`).
pub const MEDIA_BUTTON_EVENT: &str = "medya-dugmesi";

/// Windows'un bildirdiği medya düğmesi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaButton {
    Play,
    Pause,
    /// Çal/duraklat tuşu: duruma göre ikisinden biri.
    Toggle,
    Next,
    Previous,
    Stop,
    /// Panelin hızlı ileri düğmesi (adımı arayüz bilir).
    SeekForward,
    /// Panelin hızlı geri düğmesi.
    SeekBackward,
}

impl MediaButton {
    /// Arayüze giden yük (`src/lib/mediaKeys.ts` ile aynı adlar).
    pub fn payload(self) -> &'static str {
        match self {
            MediaButton::Play => "play",
            MediaButton::Pause => "pause",
            MediaButton::Toggle => "toggle",
            MediaButton::Next => "next",
            MediaButton::Previous => "previous",
            MediaButton::Stop => "stop",
            MediaButton::SeekForward => "seekForward",
            MediaButton::SeekBackward => "seekBackward",
        }
    }
}

/// Panelin ilerleme çubuğundan istenen konumun arayüze giden yükü ("seek:83.5").
pub fn seek_payload(secs: f64) -> String {
    let secs = if secs.is_finite() && secs > 0.0 {
        secs
    } else {
        0.0
    };
    format!("seek:{secs}")
}

/// Windows paneline yazılan metin alanları. Boş alan boş metin olur (`None` değil): kütüphane
/// yalnızca verilen alanları yazar, `None` önceki şarkının bilgisini panelde bırakırdı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelFields {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// Etiketlerden panel alanları: başlık yoksa dosya adı; sanatçı ve albüm yoksa boş metin.
pub fn panel_fields(
    title: Option<&str>,
    file_name: &str,
    artist: Option<&str>,
    album: Option<&str>,
) -> PanelFields {
    fn clean(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|v| !v.is_empty())
    }
    PanelFields {
        title: clean(title).unwrap_or(file_name).to_owned(),
        artist: clean(artist).unwrap_or("").to_owned(),
        album: clean(album).unwrap_or("").to_owned(),
    }
}

/// Çalan şarkı kalmayınca panele yazılan boş alanlar.
pub fn empty_panel_fields() -> PanelFields {
    PanelFields {
        title: String::new(),
        artist: String::new(),
        album: String::new(),
    }
}

/// Yer tutucu kapağın dosya adı (hiç silinmez).
pub const BLANK_COVER_NAME: &str = "kapak-yok.png";

/// Kapak dosyası adı kapağın **içeriğinden** türer: etiketteki kapak değişince yeni ad çıkar (eski
/// kapak görünmez), aynı kapak yeniden yazılmaz, Windows önceki kapağı açık tutarken aynı adın üstüne
/// yazılmaz.
pub fn cover_file_name(media_type: &str, data: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    let extension = if media_type == "image/png" {
        "png"
    } else {
        "jpg"
    };
    format!("kapak-{:016x}.{extension}", hasher.finish())
}

/// Panele gidecek kapak dosyası: şarkının kapağı (içerik özetli ad) ya da kapak yoksa yer tutucu.
/// Kütüphane `cover_url` verilmezse önceki kapağı bırakır; bu yüzden kapaksız durumda da bir dosya
/// verilir.
pub fn cover_file<'a>(cover: Option<(&str, &'a [u8])>) -> (String, &'a [u8]) {
    match cover {
        Some((media_type, data)) => (cover_file_name(media_type, data), data),
        None => (BLANK_COVER_NAME.to_owned(), BLANK_COVER_PNG),
    }
}

/// Kapağı olmayan şarkıda panelde kalan önceki kapağın yerine konan şeffaf 1x1 PNG.
pub const BLANK_COVER_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

/// Windows'a gösterilen çalma durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownState {
    Stopped,
    Playing,
    Paused,
}

impl From<PlaybackState> for ShownState {
    fn from(state: PlaybackState) -> Self {
        match state {
            PlaybackState::Playing => ShownState::Playing,
            PlaybackState::Paused => ShownState::Paused,
            PlaybackState::Idle | PlaybackState::Ended | PlaybackState::Error => {
                ShownState::Stopped
            }
        }
    }
}

/// Windows'a en son yazılan (ya da yazılacak) görünüm.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// Çalan şarkının yolu (şarkı değişimini ayırt etmek için).
    pub path: Option<String>,
    pub state: ShownState,
    pub position_secs: f64,
}

/// Konum, beklenenden bu kadar saniye saparsa (sarma) Windows'a yeniden yazılır; Windows konumu
/// çalarken kendi ilerletir.
const POSITION_JUMP_SECS: f64 = 1.5;

/// Windows'a ne yazılacak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Şarkı bilgisi (ad, sanatçı, albüm, süre, kapak).
    pub metadata: bool,
    /// Durum ve konum.
    pub playback: bool,
}

/// Önceki görünümden bu yana (`elapsed_secs`) ne değişti? İlk çağrıda (`previous` yok) hepsi yazılır.
/// Yalnızca değişen yazılır: yoklama sıkça olsa da Windows'a gereksiz yazı gitmez.
pub fn plan(previous: Option<&Shown>, now: &Shown, elapsed_secs: f64) -> Plan {
    let Some(previous) = previous else {
        return Plan {
            metadata: true,
            playback: true,
        };
    };
    let track_changed = previous.path != now.path;
    let expected = previous.position_secs
        + if previous.state == ShownState::Playing {
            elapsed_secs.max(0.0)
        } else {
            0.0
        };
    let jumped = (now.position_secs - expected).abs() > POSITION_JUMP_SECS;
    Plan {
        metadata: track_changed,
        playback: track_changed || previous.state != now.state || jumped,
    }
}

/// Yoklamanın olağan aralığı.
pub const POLL: Duration = Duration::from_millis(500);
/// Bir düğmeye basıldıktan sonraki sık yoklama aralığı: panel yeni durumu hemen gösterir. Windows
/// panelin gösterdiği duruma göre Çal ya da Duraklat gönderir; durum geç yazılırsa basış boşa gider.
pub const QUICK_POLL: Duration = Duration::from_millis(100);
/// Sık yoklamanın düğmeden sonra sürdüğü süre (arayüzün işi uygulaması ve oynatıcının geçişi dahil).
pub const QUICK_WINDOW: Duration = Duration::from_millis(1500);

/// Bir sonraki yoklamaya kadar beklenecek süre; `since_press`: son düğme basışından bu yana geçen süre.
pub fn poll_wait(since_press: Option<Duration>) -> Duration {
    match since_press {
        Some(elapsed) if elapsed < QUICK_WINDOW => QUICK_POLL,
        _ => POLL,
    }
}

/// Yoklama iş parçacığına giden ileti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Bir medya düğmesine basıldı: yoklama bir süre sıklaşır.
    Pressed,
    /// Program kapanıyor.
    Stop,
}

/// Bekleyişin sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// Süre doldu: yoklama zamanı.
    Tick,
    /// Düğmeye basıldı.
    Pressed,
    /// Durma istendi (ya da iş parçacığının sahibi gitti).
    Stop,
}

/// İş parçacığının tarafı: iletileri bekler. Düşünce (iş parçacığı bitince) sahibine haber verir.
pub struct Inbox {
    signals: std::sync::mpsc::Receiver<Signal>,
    sender: std::sync::mpsc::Sender<Signal>,
    _done: std::sync::mpsc::Sender<()>,
}

impl Inbox {
    /// En çok `timeout` kadar bekler.
    pub fn wait(&self, timeout: Duration) -> Wake {
        use std::sync::mpsc::RecvTimeoutError;
        match self.signals.recv_timeout(timeout) {
            Ok(Signal::Pressed) => Wake::Pressed,
            Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => Wake::Stop,
            Err(RecvTimeoutError::Timeout) => Wake::Tick,
        }
    }

    /// Düğme olayının iş parçacığına haber vermesi için gönderici.
    pub fn sender(&self) -> std::sync::mpsc::Sender<Signal> {
        self.sender.clone()
    }
}

/// Sahibin tarafı: kapanışta iş parçacığını durdurur.
pub struct Worker {
    signals: std::sync::mpsc::Sender<Signal>,
    done: std::sync::mpsc::Receiver<()>,
}

impl Worker {
    /// İş parçacığını `body(inbox)` ile açar.
    pub fn spawn(name: &str, body: impl FnOnce(Inbox) + Send + 'static) -> std::io::Result<Self> {
        let (signals, receiver) = std::sync::mpsc::channel();
        let (done_sender, done) = std::sync::mpsc::channel();
        let inbox = Inbox {
            signals: receiver,
            sender: signals.clone(),
            _done: done_sender,
        };
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || body(inbox))?;
        Ok(Self { signals, done })
    }

    /// Durmasını ister ve en çok `timeout` kadar bekler; bittiyse `true`. Bitmezse (Windows çağrısı
    /// takıldı) kapanış bekletilmez: iş parçacığı süreçle birlikte biter.
    pub fn stop(&self, timeout: Duration) -> bool {
        let _ = self.signals.send(Signal::Stop);
        matches!(
            self.done.recv_timeout(timeout),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        )
    }
}

/// Programın durumunda tutulan medya kontrolleri (Windows dışında hep boş).
#[derive(Default)]
pub struct MediaKeys(std::sync::Mutex<Option<Worker>>);

impl MediaKeys {
    pub fn new(worker: Option<Worker>) -> Self {
        Self(std::sync::Mutex::new(worker))
    }

    /// Kapanışta: iş parçacığı durur, medya kontrolleri bırakılır (en çok [`STOP_WAIT`]).
    pub fn stop(&self) {
        let worker = match self.0.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(worker) = worker {
            if !worker.stop(STOP_WAIT) {
                crate::diagnostics::info("Medya kontrolleri kapanışta zamanında durmadı.");
            }
        }
    }
}

/// Kapanışta medya iş parçacığının beklendiği en uzun süre.
pub const STOP_WAIT: Duration = Duration::from_millis(300);

#[cfg(windows)]
pub use windows_impl::start;

#[cfg(windows)]
mod windows_impl {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };
    use tauri::{AppHandle, Emitter, Manager};

    use super::{
        cover_file, empty_panel_fields, panel_fields, plan, poll_wait, seek_payload, Inbox,
        MediaButton, Shown, ShownState, Signal, Wake, Worker, BLANK_COVER_NAME, BLANK_COVER_PNG,
        MEDIA_BUTTON_EVENT,
    };
    use crate::commands::PlayerState;
    use crate::diagnostics;

    /// Windows düğmesi → arayüze giden yük. Bu sürümün işlemediği olaylar (ses, rastgele sıra) `None`.
    fn payload_of(event: &MediaControlEvent) -> Option<String> {
        let button = match event {
            MediaControlEvent::Play => MediaButton::Play,
            MediaControlEvent::Pause => MediaButton::Pause,
            MediaControlEvent::Toggle => MediaButton::Toggle,
            MediaControlEvent::Next => MediaButton::Next,
            MediaControlEvent::Previous => MediaButton::Previous,
            MediaControlEvent::Stop => MediaButton::Stop,
            MediaControlEvent::Seek(SeekDirection::Forward) => MediaButton::SeekForward,
            MediaControlEvent::Seek(SeekDirection::Backward) => MediaButton::SeekBackward,
            MediaControlEvent::SetPosition(MediaPosition(position)) => {
                return Some(seek_payload(position.as_secs_f64()));
            }
            _ => return None,
        };
        Some(button.payload().to_owned())
    }

    /// Kapak baytlarını verilen adla klasöre yazar (aynı ad varsa yeniden yazmaz).
    fn write_cover_file(dir: &std::path::Path, name: &str, bytes: &[u8]) -> Option<PathBuf> {
        let file = dir.join(name);
        if !file.exists() {
            crate::atomic_file::write(&file, bytes).ok()?;
        }
        Some(file)
    }

    /// Şeffaf yer tutucu kapak dosyası.
    fn blank_cover(dir: &std::path::Path) -> Option<PathBuf> {
        write_cover_file(dir, BLANK_COVER_NAME, BLANK_COVER_PNG)
    }

    /// Şarkının kapağı (içerik özetli adla; öncekinin yerine geçmez); kapak yok ya da yazılamadıysa
    /// yer tutucu.
    fn write_cover(path: &std::path::Path, dir: &std::path::Path) -> Option<PathBuf> {
        let cover = crate::audio::decode::read_cover(path).ok().flatten();
        let (name, bytes) = cover_file(cover.as_ref().map(|c| (c.media_type, c.data.as_slice())));
        write_cover_file(dir, &name, bytes).or_else(|| blank_cover(dir))
    }

    fn file_url(path: &std::path::Path) -> String {
        format!("file://{}", path.to_string_lossy())
    }

    /// Kapak klasöründe, şu an gösterilenden başka ne varsa siler (Windows açık tutuyorsa atlanır).
    fn remove_old_covers(dir: &std::path::Path, keep: &std::path::Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with("kapak-") && name != BLANK_COVER_NAME && path != keep {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Windows medya kontrollerini kurar ve yoklama iş parçacığını başlatır. Kurulamazsa (eski
    /// Windows, pencere yok) günlüğe yazılır ve program medya tuşları olmadan sürer. `cover_dir`:
    /// kapakların geçici yazıldığı klasör (büyük veri klasörünün altı). Dönen [`Worker`] kapanışta
    /// iş parçacığını durdurur.
    pub fn start(app: &AppHandle, cover_dir: PathBuf) -> Option<Worker> {
        let hwnd = match app.get_webview_window("main").map(|w| w.hwnd()) {
            // Ham işaretçi iş parçacığına taşınamaz; sayı olarak taşınır.
            Some(Ok(hwnd)) => hwnd.0 as usize,
            _ => {
                diagnostics::info("Medya kontrolleri kurulamadı: ana pencere bulunamadı.");
                return None;
            }
        };
        let handle = app.clone();
        let spawned = Worker::spawn("lyraska-medya", move |inbox| {
            let config = PlatformConfig {
                display_name: "Lyraska",
                dbus_name: "lyraska",
                hwnd: Some(hwnd as *mut std::ffi::c_void),
            };
            let mut controls = match MediaControls::new(config) {
                Ok(controls) => controls,
                Err(error) => {
                    diagnostics::info(&format!("Medya kontrolleri kurulamadı: {error}"));
                    return;
                }
            };
            let emitter = handle.clone();
            let pressed = std::sync::Mutex::new(inbox.sender());
            let attached = controls.attach(move |event| {
                if let Some(payload) = payload_of(&event) {
                    let _ = emitter.emit(MEDIA_BUTTON_EVENT, payload);
                    // Yoklama sıklaşır: panel yeni durumu hemen gösterir.
                    if let Ok(sender) = pressed.lock() {
                        let _ = sender.send(Signal::Pressed);
                    }
                }
            });
            if let Err(error) = attached {
                diagnostics::info(&format!("Medya tuşları bağlanamadı: {error}"));
                return;
            }
            poll(&handle, &mut controls, &cover_dir, &inbox);
            // Kapanış: Windows'a kayıt bırakılır (panelde Lyraska kalmasın).
            let _ = controls.detach();
        });
        match spawned {
            Ok(worker) => Some(worker),
            Err(error) => {
                diagnostics::info(&format!(
                    "Medya kontrolleri iş parçacığı açılamadı: {error}"
                ));
                None
            }
        }
    }

    fn poll(
        app: &AppHandle,
        controls: &mut MediaControls,
        cover_dir: &std::path::Path,
        inbox: &Inbox,
    ) {
        let mut shown: Option<Shown> = None;
        let mut last_tick = Instant::now();
        let mut pressed_at: Option<Instant> = None;
        loop {
            match inbox.wait(poll_wait(pressed_at.map(|at| at.elapsed()))) {
                Wake::Stop => return,
                Wake::Pressed => {
                    // Arayüzün işi uygulaması için kısa bir süre tanınır, sonra sık yoklanır.
                    pressed_at = Some(Instant::now());
                    continue;
                }
                Wake::Tick => {}
            }
            let Some(status) = app.state::<PlayerState>().now_playing_for_media() else {
                continue;
            };
            let now_shown = Shown {
                path: status
                    .track
                    .as_ref()
                    .map(|t| t.path.to_string_lossy().into_owned()),
                state: status.state.into(),
                position_secs: status.position_secs,
            };
            let elapsed = last_tick.elapsed().as_secs_f64();
            last_tick = Instant::now();
            let todo = plan(shown.as_ref(), &now_shown, elapsed);
            let mut written = true;
            if todo.metadata {
                let blank = blank_cover(cover_dir);
                let blank_url = blank.as_deref().map(file_url);
                // Şarkı yoksa (sıra bitti, durduruldu) panelde önceki şarkının bilgisi kalmasın.
                let (fields, cover, duration) = match &status.track {
                    Some(track) => (
                        panel_fields(
                            track.title.as_deref(),
                            &track.file_name,
                            track.artist.as_deref(),
                            track.album.as_deref(),
                        ),
                        write_cover(&track.path, cover_dir),
                        // `from_secs_f64` eksi/sonsuz değerde panik eder: güvenli çeviri.
                        track
                            .duration_secs
                            .and_then(|secs| Duration::try_from_secs_f64(secs).ok()),
                    ),
                    None => (empty_panel_fields(), blank.clone(), None),
                };
                let url = cover.as_deref().map(file_url);
                let mut metadata = MediaMetadata {
                    title: Some(&fields.title),
                    artist: Some(&fields.artist),
                    album: Some(&fields.album),
                    cover_url: url.as_deref(),
                    duration,
                };
                let mut ok = controls.set_metadata(metadata.clone()).is_ok();
                if !ok {
                    // Kapak okunamadıysa ad ve sanatçı yine gösterilsin; kapak yer tutucu olur
                    // (`None` önceki kapağı panelde bırakırdı).
                    metadata.cover_url = blank_url.as_deref();
                    ok = controls.set_metadata(metadata).is_ok();
                }
                written &= ok;
                if let (true, Some(cover)) = (ok, &cover) {
                    remove_old_covers(cover_dir, cover);
                }
            }
            if todo.playback && written {
                let progress = Some(MediaPosition(
                    Duration::try_from_secs_f64(now_shown.position_secs).unwrap_or_default(),
                ));
                let playback = match now_shown.state {
                    ShownState::Playing => MediaPlayback::Playing { progress },
                    ShownState::Paused => MediaPlayback::Paused { progress },
                    ShownState::Stopped => MediaPlayback::Stopped,
                };
                written &= controls.set_playback(playback).is_ok();
            }
            // Yalnızca yazıldıysa "gösterilen" güncellenir: hata olursa bir sonraki turda yeniden denenir.
            if written {
                shown = Some(now_shown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(path: Option<&str>, state: ShownState, position: f64) -> Shown {
        Shown {
            path: path.map(str::to_owned),
            state,
            position_secs: position,
        }
    }

    #[test]
    fn ilk_yoklamada_hepsi_yazilir() {
        let now = shown(Some("a"), ShownState::Playing, 0.0);
        assert_eq!(
            plan(None, &now, 0.5),
            Plan {
                metadata: true,
                playback: true
            }
        );
    }

    #[test]
    fn calarken_normal_ilerleme_yazi_gerektirmez() {
        let before = shown(Some("a"), ShownState::Playing, 10.0);
        let now = shown(Some("a"), ShownState::Playing, 10.5);
        assert_eq!(
            plan(Some(&before), &now, 0.5),
            Plan {
                metadata: false,
                playback: false
            }
        );
    }

    #[test]
    fn sarki_degisince_ad_ve_durum_yazilir() {
        let before = shown(Some("a"), ShownState::Playing, 200.0);
        let now = shown(Some("b"), ShownState::Playing, 0.2);
        assert_eq!(
            plan(Some(&before), &now, 0.5),
            Plan {
                metadata: true,
                playback: true
            }
        );
    }

    #[test]
    fn duraklatma_ve_surdurme_durumu_yazar_sarkiyi_yazmaz() {
        let playing = shown(Some("a"), ShownState::Playing, 10.0);
        let paused = shown(Some("a"), ShownState::Paused, 10.2);
        assert_eq!(
            plan(Some(&playing), &paused, 0.5),
            Plan {
                metadata: false,
                playback: true
            }
        );
        assert!(plan(Some(&paused), &playing, 0.5).playback);
    }

    #[test]
    fn sarma_konumu_yeniden_yazar_duraklatilmisken_kayma_sayilmaz() {
        let before = shown(Some("a"), ShownState::Playing, 10.0);
        let sought = shown(Some("a"), ShownState::Playing, 60.0);
        assert!(plan(Some(&before), &sought, 0.5).playback);
        // Duraklatılmışken konum geçen süreyle kaymaz.
        let paused = shown(Some("a"), ShownState::Paused, 10.0);
        let still = shown(Some("a"), ShownState::Paused, 10.0);
        assert!(!plan(Some(&paused), &still, 30.0).playback);
        // Uzun bir donmadan sonra (ör. uyku) beklenen konum geçen süreyle ilerler.
        let resumed = shown(Some("a"), ShownState::Playing, 40.0);
        assert!(!plan(Some(&before), &resumed, 30.0).playback);
    }

    #[test]
    fn calma_durumlari_gosterilen_duruma_eslenir() {
        assert_eq!(
            ShownState::from(PlaybackState::Playing),
            ShownState::Playing
        );
        assert_eq!(ShownState::from(PlaybackState::Paused), ShownState::Paused);
        for state in [
            PlaybackState::Idle,
            PlaybackState::Ended,
            PlaybackState::Error,
        ] {
            assert_eq!(ShownState::from(state), ShownState::Stopped);
        }
    }

    #[test]
    fn dugme_yukleri_arayuzle_ayni_adlardir() {
        let all = [
            (MediaButton::Play, "play"),
            (MediaButton::Pause, "pause"),
            (MediaButton::Toggle, "toggle"),
            (MediaButton::Next, "next"),
            (MediaButton::Previous, "previous"),
            (MediaButton::Stop, "stop"),
            (MediaButton::SeekForward, "seekForward"),
            (MediaButton::SeekBackward, "seekBackward"),
        ];
        for (button, name) in all {
            assert_eq!(button.payload(), name);
        }
    }

    #[test]
    fn bos_alanlar_bos_metin_olur_onceki_sarkinin_bilgisi_kalmaz() {
        let fields = panel_fields(Some("Ad"), "dosya", None, None);
        assert_eq!(fields.title, "Ad");
        assert_eq!(fields.artist, "");
        assert_eq!(fields.album, "");
        let blank = panel_fields(Some("  "), "dosya", Some(""), Some(" Albüm "));
        assert_eq!(blank.title, "dosya");
        assert_eq!(blank.artist, "");
        assert_eq!(blank.album, "Albüm");
    }

    #[test]
    fn kapak_dosya_adi_icerikten_turer_ve_turune_gore_uzanti_alir() {
        let a = cover_file_name("image/jpeg", b"kapak-bir");
        assert_eq!(a, cover_file_name("image/jpeg", b"kapak-bir"));
        // Etiketteki kapak değişince ad da değişir: eski kapak görünmez.
        assert_ne!(a, cover_file_name("image/jpeg", b"kapak-iki"));
        assert!(a.starts_with("kapak-") && a.ends_with(".jpg"));
        assert!(cover_file_name("image/png", b"x").ends_with(".png"));
    }

    #[test]
    fn kapak_yoksa_yer_tutucu_dosya_verilir() {
        let (name, bytes) = cover_file(None);
        assert_eq!(name, BLANK_COVER_NAME);
        assert_eq!(bytes, BLANK_COVER_PNG);
        let (name, bytes) = cover_file(Some(("image/png", b"abc")));
        assert!(name.ends_with(".png") && name != BLANK_COVER_NAME);
        assert_eq!(bytes, b"abc");
    }

    #[test]
    fn sarki_kalmayinca_panel_alanlari_bostur() {
        let empty = empty_panel_fields();
        assert!(empty.title.is_empty() && empty.artist.is_empty() && empty.album.is_empty());
    }

    #[test]
    fn yer_tutucu_kapak_gecerli_png_imzasi_tasir() {
        assert_eq!(&BLANK_COVER_PNG[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn panelden_sarma_istegi_guvenli_yuk_olur() {
        assert_eq!(seek_payload(83.5), "seek:83.5");
        assert_eq!(seek_payload(-4.0), "seek:0");
        assert_eq!(seek_payload(f64::NAN), "seek:0");
    }

    #[test]
    fn dugmeden_sonra_yoklama_bir_sure_siklasir() {
        assert_eq!(poll_wait(None), POLL);
        assert_eq!(poll_wait(Some(Duration::ZERO)), QUICK_POLL);
        assert_eq!(
            poll_wait(Some(QUICK_WINDOW - Duration::from_millis(1))),
            QUICK_POLL
        );
        assert_eq!(poll_wait(Some(QUICK_WINDOW)), POLL);
        // Panelin eski durumu en çok bir sık yoklama kadar görünür.
        assert!(QUICK_POLL <= Duration::from_millis(150));
    }

    #[test]
    fn is_parcacigi_kapanista_durur() {
        let ticks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = std::sync::Arc::clone(&ticks);
        let worker = Worker::spawn("deneme-medya", move |inbox| loop {
            match inbox.wait(POLL) {
                Wake::Stop => return,
                Wake::Pressed | Wake::Tick => {
                    seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        })
        .unwrap();
        let started = std::time::Instant::now();
        assert!(worker.stop(Duration::from_secs(2)), "iş parçacığı durmadı");
        // Yoklama aralığını beklemeden durur.
        assert!(started.elapsed() < POLL);
    }

    #[test]
    fn dugme_iletisi_bekleyisi_hemen_bitirir() {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = Worker::spawn("deneme-medya-2", move |inbox| {
            let sender = inbox.sender();
            sender.send(Signal::Pressed).unwrap();
            let _ = tx.send(inbox.wait(Duration::from_secs(5)));
            while inbox.wait(POLL) != Wake::Stop {}
        })
        .unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Wake::Pressed
        );
        assert!(worker.stop(Duration::from_secs(2)));
    }

    #[test]
    fn takilan_is_parcacigi_kapanisi_bekletmez() {
        let worker = Worker::spawn("deneme-medya-3", move |_inbox| {
            std::thread::sleep(Duration::from_secs(3));
        })
        .unwrap();
        let started = std::time::Instant::now();
        assert!(!worker.stop(Duration::from_millis(100)));
        assert!(started.elapsed() < Duration::from_secs(1));
        // Bir kez durdurulan kayıt yeniden durdurulmaz.
        let keys = MediaKeys::new(None);
        keys.stop();
    }
}
