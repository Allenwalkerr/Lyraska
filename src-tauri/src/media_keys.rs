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
        }
    }
}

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

#[cfg(windows)]
pub use windows_impl::start;

#[cfg(windows)]
mod windows_impl {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };
    use tauri::{AppHandle, Emitter, Manager};

    use super::{plan, MediaButton, Shown, ShownState, MEDIA_BUTTON_EVENT};
    use crate::commands::PlayerState;
    use crate::diagnostics;

    /// Çalan şarkının yoklama aralığı.
    const POLL: Duration = Duration::from_millis(500);

    /// Windows düğmesi → program düğmesi. Aramayı (hızlı ileri/geri) ve konum isteğini bu sürüm
    /// işlemez.
    fn button_of(event: &MediaControlEvent) -> Option<MediaButton> {
        match event {
            MediaControlEvent::Play => Some(MediaButton::Play),
            MediaControlEvent::Pause => Some(MediaButton::Pause),
            MediaControlEvent::Toggle => Some(MediaButton::Toggle),
            MediaControlEvent::Next => Some(MediaButton::Next),
            MediaControlEvent::Previous => Some(MediaButton::Previous),
            MediaControlEvent::Stop => Some(MediaButton::Stop),
            _ => None,
        }
    }

    /// Şarkının kapağını geçici bir dosyaya yazar (Windows dosya yolundan okur); yoksa `None`.
    fn write_cover(path: &std::path::Path, dir: &std::path::Path) -> Option<PathBuf> {
        let cover = crate::audio::decode::read_cover(path).ok().flatten()?;
        let extension = if cover.media_type == "image/png" {
            "png"
        } else {
            "jpg"
        };
        let file = dir.join(format!("medya-kapagi.{extension}"));
        crate::atomic_file::write(&file, &cover.data).ok()?;
        Some(file)
    }

    /// Windows medya kontrollerini kurar ve yoklama iş parçacığını başlatır. Kurulamazsa (eski
    /// Windows, pencere yok) günlüğe yazılır ve program medya tuşları olmadan sürer.
    pub fn start(app: &AppHandle, cache_dir: PathBuf) {
        let hwnd = match app.get_webview_window("main").map(|w| w.hwnd()) {
            // Ham işaretçi iş parçacığına taşınamaz; sayı olarak taşınır.
            Some(Ok(hwnd)) => hwnd.0 as usize,
            _ => {
                diagnostics::info("Medya kontrolleri kurulamadı: ana pencere bulunamadı.");
                return;
            }
        };
        let handle = app.clone();
        let spawned = std::thread::Builder::new()
            .name("lyraska-medya".to_owned())
            .spawn(move || {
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
                let attached = controls.attach(move |event| {
                    if let Some(button) = button_of(&event) {
                        let _ = emitter.emit(MEDIA_BUTTON_EVENT, button.payload());
                    }
                });
                if let Err(error) = attached {
                    diagnostics::info(&format!("Medya tuşları bağlanamadı: {error}"));
                    return;
                }
                poll(&handle, &mut controls, &cache_dir);
            });
        if let Err(error) = spawned {
            diagnostics::info(&format!(
                "Medya kontrolleri iş parçacığı açılamadı: {error}"
            ));
        }
    }

    fn poll(app: &AppHandle, controls: &mut MediaControls, cache_dir: &std::path::Path) {
        let mut shown: Option<Shown> = None;
        let mut last_tick = Instant::now();
        loop {
            std::thread::sleep(POLL);
            let status = match app.state::<PlayerState>().status_for_media() {
                Some(status) => status,
                None => continue,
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
            if todo.metadata {
                if let Some(track) = &status.track {
                    let cover = write_cover(&track.path, cache_dir)
                        .map(|p| format!("file://{}", p.to_string_lossy()));
                    let title = track
                        .title
                        .clone()
                        .unwrap_or_else(|| track.file_name.clone());
                    // `from_secs_f64` eksi/sonsuz değerde panik eder: güvenli çeviri.
                    let duration = track
                        .duration_secs
                        .and_then(|secs| Duration::try_from_secs_f64(secs).ok());
                    let mut metadata = MediaMetadata {
                        title: Some(&title),
                        artist: track.artist.as_deref(),
                        album: track.album.as_deref(),
                        cover_url: cover.as_deref(),
                        duration,
                    };
                    if controls.set_metadata(metadata.clone()).is_err() {
                        // Kapak okunamadıysa ad ve sanatçı yine gösterilsin.
                        metadata.cover_url = None;
                        let _ = controls.set_metadata(metadata);
                    }
                }
            }
            if todo.playback {
                let progress = Some(MediaPosition(
                    Duration::try_from_secs_f64(now_shown.position_secs).unwrap_or_default(),
                ));
                let playback = match now_shown.state {
                    ShownState::Playing => MediaPlayback::Playing { progress },
                    ShownState::Paused => MediaPlayback::Paused { progress },
                    ShownState::Stopped => MediaPlayback::Stopped,
                };
                let _ = controls.set_playback(playback);
            }
            shown = Some(now_shown);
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
        ];
        for (button, name) in all {
            assert_eq!(button.payload(), name);
        }
    }
}
