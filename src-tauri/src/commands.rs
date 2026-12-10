//! Arayüzün (`invoke`) çağırabildiği Tauri komutları.
//!
//! Komutlar ince tutulur: asıl iş ilgili modülde yapılır, burada yalnızca
//! arayüze uygun veri biçimine çevrilir. Hatalar Türkçe metin olarak döner.
//!
//! Oynatıcı komutları `async`tır: Tauri düz komutları ana (pencere) iş parçacığında
//! çalıştırır; şarkı açmak birkaç yüz milisaniye sürebildiği için pencere donmasın diye
//! bu komutlar arka plandaki iş parçacıklarında çalışır.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{Manager, State};

use crate::analysis::annotation::{
    AnnotatedTrack, Annotation, AnnotationStore, EvaluationSaveError, MIN_EVALUATION_BEATS,
};
use crate::analysis::background::{BackgroundAnalysis, CrashGuard};
use crate::analysis::cache::AnalysisCache;
use crate::analysis::evaluate;
use crate::analysis::lyrics_job::ModelSlot;
use crate::analysis::lyrics_package;
use crate::analysis::lyrics_worker::{LyricsWorker, PACKAGE_DIR};
use crate::analysis::map_file::{ImportedMapStatus, MapFile, MapStore};
use crate::audio::abx::{AbxChoice, AbxRequest, AbxSource, AbxStatus, AbxTest};
use crate::audio::crossfade_abx::pair::{self as crossfade_pair, CrossfadeAbxOverview, PairCheck};
use crate::audio::crossfade_abx::{ComparisonKind, CrossfadeAbxStatus, PairLabel};
use crate::audio::crossfeed::{CrossfeedSettings, CrossfeedState};
use crate::audio::decode::{Decoder, TrackInfo, SUPPORTED_EXTENSIONS};
use crate::audio::eq::{EqSettings, EqState};
use crate::audio::lyrics::{Lyrics, LyricsText};
use crate::audio::peq::{
    HeadphoneProfile, HeadphoneSettings, HeadphoneState, ParametricSettings, ParametricState,
};
use crate::audio::player::{NowPlaying, PlaybackState, PlaybackStatus, Player, Transition};
use crate::audio::PlaybackOptions;
use crate::headphone_package::{
    self, HeadphonePackageInfo, HeadphonePreset, HeadphoneSearchResult, PackageCache,
};
use crate::library::auto_dj::{self, DjRequest, DjSet, DjStepRef};
use crate::library::listening::{ListenSource, ListeningWriter, OpenIntent, PlayRecord};
use crate::library::lyrics_online;
use crate::library::{AlbumRow, ArtistRow, DropOutcome, LibraryService, LibraryStatus, TrackRow};
use crate::milkdrop::{self, MilkdropFolder, MilkdropPreset};
use crate::session_state::{self, RestoredSession, SavedSession, SessionStore};
use crate::settings::SettingsStore;
use crate::visual_bridge::VisualFrame;
use crate::{analysis, audio, diagnostics, visual_bridge};

/// Kullanıcıya dönen hatayı günlüğe de yazar.
fn reported(error: impl std::fmt::Display) -> String {
    let message = error.to_string();
    diagnostics::error(&message);
    message
}

/// Karşılama ekranında gösterilen program bilgisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    /// Derlendiği commit'in kısa kimliği (ör. "a1b2c3d"; yerel derlemede "yerel").
    pub commit: String,
    pub phase: String,
    pub audio_engine: String,
    pub analysis: String,
    pub visual_bridge: String,
    /// "Dosya aç" penceresinde gösterilecek uzantılar.
    pub supported_extensions: Vec<String>,
}

impl AppInfo {
    /// Derleme anındaki bilgilerden program bilgisini oluşturur.
    pub fn current() -> Self {
        Self {
            name: "Lyraska".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: env!("LYRASKA_BUILD_COMMIT").to_owned(),
            // Faz adı değil: programda birden çok fazın işi bir arada; yol haritası docs/ROADMAP.md.
            phase: "Test sürümü".to_owned(),
            audio_engine: audio::status().label().to_owned(),
            analysis: analysis::status().label().to_owned(),
            visual_bridge: visual_bridge::status().label().to_owned(),
            supported_extensions: SUPPORTED_EXTENSIONS
                .iter()
                .map(|e| (*e).to_owned())
                .collect(),
        }
    }
}

/// Tauri'nin yönettiği oynatıcı.
#[derive(Default)]
pub struct PlayerState(Mutex<Player>);

impl PlayerState {
    /// Medya kontrolleri için çalan şarkının yan işsiz özeti ([`Player::now_playing_snapshot`]);
    /// oynatıcı meşgulse `None`: yoklama beklemez, bir sonraki turda yeniden bakar.
    pub fn now_playing_for_media(&self) -> Option<NowPlaying> {
        self.0
            .try_lock()
            .ok()
            .map(|player| player.now_playing_snapshot())
    }

    /// Çalan (ya da duraklatılmış) şarkının yolu ve konumu; kapanışta oturum kaydını tazelemek için.
    pub fn track_and_position(&self) -> Option<(String, f64)> {
        let status = self.0.lock().ok()?.now_playing_snapshot();
        let track = status.track?;
        Some((
            track.path.to_string_lossy().into_owned(),
            status.position_secs,
        ))
    }

    /// Şarkı boşluksuz geçilemeden bittiyse sıradakini açar (bkz. `audio::player::advance_ended`).
    pub fn advance_ended(&self, grace: std::time::Duration) -> crate::audio::player::Advance {
        crate::audio::player::advance_ended(&self.0, grace)
    }

    /// Dinleme günlüğünün kayıt kanalını oynatıcıya bağlar (program açılırken).
    pub fn set_listening_sink(&self, sink: std::sync::mpsc::Sender<PlayRecord>) {
        if let Ok(mut player) = self.0.lock() {
            player.set_listening_sink(Some(sink));
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Player>, String> {
        self.0.lock().map_err(|_| {
            reported("Oynatıcı beklenmedik bir hatayla durdu; programı yeniden başlatın.")
        })
    }
}

/// Programın kapanışındaki ortak adımlar: medya kontrolleri bırakılır, "Birlikte aç" alıcısı durur,
/// oturumun son konumu yazılır, ses durur, son dinleme yazılır, tarama ve analiz iş parçacıkları
/// durur (`lib.rs`, `RunEvent::Exit`; yedekten geri yüklemenin yeniden başlatması).
pub fn prepare_exit(app: &tauri::AppHandle) {
    shutdown_states(
        &ExitStates {
            media: &app.state::<crate::media_keys::MediaKeys>(),
            inbox: &app.state::<Arc<crate::launch::LaunchInbox>>(),
            session: &app.state::<Arc<SessionStore>>(),
        },
        &app.state::<PlayerState>(),
        &app.state::<ListeningState>(),
        &app.state::<LibraryState>(),
        &app.state::<BackgroundState>(),
        &app.state::<LyricsState>(),
    );
}

/// Kapanışta oynatıcıdan önce bırakılanlar.
pub struct ExitStates<'a> {
    pub media: &'a crate::media_keys::MediaKeys,
    pub inbox: &'a crate::launch::LaunchInbox,
    pub session: &'a SessionStore,
}

/// Kapanış adımları. Kaç kez çağrılırsa çağrılsın zararsızdır (her biri yalnızca bir şeyi durdurur):
/// geri yükleme yeniden başlatması takılıp program yine de kapanırken ikinci kez çalışabilir; yeniden
/// başlatma da `RunEvent::Exit`'i ayrıca çalıştırır.
pub fn shutdown_states(
    early: &ExitStates<'_>,
    player: &PlayerState,
    listening: &ListeningState,
    library: &LibraryState,
    background: &BackgroundState,
    lyrics: &LyricsState,
) {
    // Medya kontrolleri önce bırakılır: yoklama kapanan oynatıcıya bakmasın.
    early.media.stop();
    // Kapanan kopya "Birlikte aç" isteği almaz: istek kutuda yeni kopyaya kalır ya da ikinci kopya
    // "iletilemedi" der (bkz. `launch::LaunchInbox::close`).
    early.inbox.close();
    // Kaldığı yerden sürdürme: son konum yazılır (ses durmadan önce okunur; ikinci çağrıda çalan
    // şarkı kalmadığı için hiçbir şey yazılmaz).
    let playing = player.track_and_position();
    early
        .session
        .finish(playing.as_ref().map(|(path, secs)| (path.as_str(), *secs)));
    // Ses önce durur: kapanış sırasında aygıtta yarım arabellek kalmasın.
    stop_on_exit(player);
    // Oynatıcı kapanırken son dinlemeyi kanala bıraktı; kuyruk veritabanına yazılır.
    listening.finish();
    library.shutdown();
    background.shutdown();
    lyrics.shutdown();
}

/// Program kapanırken oynatıcıyı kapatır (`lib.rs`, `RunEvent::Exit`).
pub fn stop_on_exit(player: &PlayerState) {
    if let Ok(mut player) = player.0.lock() {
        player.shutdown();
    }
}

/// Kaldığı yerden sürdürme için kayıtlı oturum (bkz. `session_state`).
#[tauri::command]
pub async fn session_load(
    store: State<'_, Arc<SessionStore>>,
) -> Result<Option<RestoredSession>, String> {
    let store = Arc::clone(&store);
    blocking(move || {
        // Silinmiş ya da taşınmış dosyalar bu açılışta sıradan çıkar, kayıtta kalır.
        Ok(store.load(|p| Path::new(p).is_file()))
    })
    .await
}

/// Çalma sırasını, çalan şarkıyı ve konumu yazar (şarkı değişince, duraklatınca, aralıklarla).
#[tauri::command]
pub async fn session_save(
    session: SavedSession,
    store: State<'_, Arc<SessionStore>>,
) -> Result<(), String> {
    let store = Arc::clone(&store);
    blocking(move || store.save(session).map_err(reported)).await
}

/// Yalnızca konumu yazar (küçük dosya): çalarken aralıklarla, duraklatınca, pencere kapanırken.
#[tauri::command]
pub async fn session_save_position(
    path: String,
    position_secs: f64,
    store: State<'_, Arc<SessionStore>>,
) -> Result<(), String> {
    let store = Arc::clone(&store);
    blocking(move || store.save_position(&path, position_secs).map_err(reported)).await
}

/// Açılışta şarkıyı **duraklatılmış** olarak verilen saniyede yükler (kendiliğinden çalmaz).
/// Bu arada kullanıcı başka bir şarkı açtıysa dokunmaz (`false`). Konum şarkının sonuna çok yakınsa
/// ya da süre okunamazsa başa döner.
#[tauri::command]
pub async fn session_restore_track(
    path: PathBuf,
    start_secs: f64,
    player: State<'_, PlayerState>,
) -> Result<bool, String> {
    restore_on(&player, path, start_secs).await
}

/// [`session_restore_track`]'in gövdesi (testler `State` olmadan çağırır). Karar ve adımlar
/// `session_state`'te; burada yalnızca kilit ve iş parçacıkları.
async fn restore_on(player: &PlayerState, path: PathBuf, start_secs: f64) -> Result<bool, String> {
    if !player.lock()?.is_untouched() {
        return Ok(false);
    }
    let probe = path.clone();
    let start =
        blocking(move || session_state::resume_start(&probe, start_secs).map_err(reported)).await?;
    let Some((transition, seq)) = session_state::begin_restore(&mut *player.lock()?, &path, start)
    else {
        return Ok(false);
    };
    let prepared = tauri::async_runtime::spawn_blocking(move || Player::prepare(transition))
        .await
        .map_err(reported)?;
    session_state::finish_restore(&mut *player.lock()?, prepared, seq).map_err(reported)
}

/// Kayıtlı ayarları oynatıcıya uygular (program açılırken).
pub fn restore_settings(player: &PlayerState, store: &SettingsStore) {
    if let Ok(mut player) = player.lock() {
        let settings = store.get();
        player.set_equalizer(settings.equalizer);
        player.set_headphone(settings.headphone);
        player.set_parametric(settings.parametric);
        player.set_crossfeed(settings.crossfeed);
        player.set_visual_safe(settings.visual_safe);
        player.set_audio_delay_ms(settings.audio_delay_ms);
        // Açılışta çalan şarkı yok: aygıt açılmaz, hata olamaz.
        let _ = player.set_playback_options(settings.playback);
    }
}

/// Ekran güvenli modunu yalnızca bu açılış için açar; kayıtlı ayara yazılmaz (yarım kalmış geri
/// yükleme kilitsiz açılışta toparlanamadı: `backup::recovery_blocked`). Kullanıcı Ayarlar'dan
/// değiştirebilir.
pub fn force_visual_safe(player: &PlayerState) {
    if let Ok(mut player) = player.lock() {
        player.set_visual_safe(true);
    }
}

/// Analiz önbelleğini oynatıcıya bağlar ve kütüphanenin arka plan analizini başlatır
/// (program açılırken). Oynatıcının kendi analizleri sürerken arka plan bekler.
pub fn start_analysis_cache(
    player: &PlayerState,
    cache: Arc<AnalysisCache>,
    guard: CrashGuard,
) -> Option<BackgroundAnalysis> {
    let mut player = player.lock().ok()?;
    player.set_analysis_cache(Arc::clone(&cache));
    Some(BackgroundAnalysis::start(
        cache,
        player.foreground_analyses(),
        guard,
    ))
}

/// Sözleri zamanlama iş parçacığını başlatır. Söz paketi büyük veri klasöründe ([`PACKAGE_DIR`]);
/// yoksa istekler yalnızca kayıtlı sonuçlarla ve emisyon önbelleğiyle karşılanır.
/// `on_done`: bir şarkının sözü zamanlandı.
pub fn start_lyrics_worker(
    player: &PlayerState,
    cache: Arc<AnalysisCache>,
    big: &Path,
    on_done: impl Fn(&Path) + Send + 'static,
) -> Option<Arc<LyricsWorker>> {
    let foreground = player.lock().ok()?.foreground_analyses();
    Some(Arc::new(LyricsWorker::start(
        cache,
        ModelSlot::product(big.join(PACKAGE_DIR)),
        foreground,
        CrashGuard::named(big.to_path_buf(), "soz"),
        on_done,
    )))
}

/// Tauri'nin yönettiği söz zamanlama (önbellek ya da veri klasörü yoksa yok).
pub struct LyricsState(pub Option<Arc<LyricsWorker>>);

impl LyricsState {
    /// Program kapanırken süren zamanlamayı durdurur.
    pub fn shutdown(&self) {
        if let Some(worker) = &self.0 {
            worker.stop();
        }
    }
}

/// Büyük, yeniden üretilebilir verinin klasörü (Windows'ta Local; bulunamadıysa neden).
pub struct BigDataDir(pub Result<PathBuf, String>);

/// Küçük, kullanıcıya ait verinin klasörü (Windows'ta Roaming; bulunamadıysa neden).
pub struct RoamingDataDir(pub Result<PathBuf, String>);

/// Tauri'nin yönettiği dinleme günlüğü yazıcısı (kütüphane açılamadıysa yok).
pub struct ListeningState(pub Option<ListeningWriter>);

impl ListeningState {
    /// Dinleme günlüğünü kurar (program açılırken; geri yüklemeden sonraki açılışta da): yazıcı
    /// başlar ve oynatıcı biten dinlemeyi onun kanalına bırakır (oynatıcının kilidi altında
    /// veritabanı işi yapılmaz). Kütüphane yoksa günlük tutulmaz.
    pub fn connect(player: &PlayerState, service: Option<&LibraryService>) -> Self {
        let writer = service.and_then(|service| ListeningWriter::start(service.clone()));
        if let Some(sender) = writer.as_ref().and_then(ListeningWriter::sender) {
            player.set_listening_sink(sender);
        }
        Self(writer)
    }
}

impl ListeningState {
    /// Program kapanırken kuyruktaki kayıtları yazdırır (önce oynatıcı kapatılmış olmalı).
    pub fn finish(&self) {
        if let Some(writer) = &self.0 {
            writer.finish();
        }
    }
}

/// Tauri'nin yönettiği arka plan analizi (önbellek açılamadıysa yok).
pub struct BackgroundState(pub Option<BackgroundAnalysis>);

impl BackgroundState {
    /// Bekleyen iş değişti (ör. ton paketi kuruldu): arka plan analizi beklemeden yeniden baksın.
    pub fn wake(&self) {
        if let Some(background) = &self.0 {
            background.wake();
        }
    }

    /// Saklanan davul vuruşlarını siler (davul paketi kaldırılınca).
    pub fn clear_drums(&self) -> Result<(), String> {
        match &self.0 {
            Some(background) => background.clear_drums().map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Program kapanırken süren arka plan analizini durdurur.
    pub fn shutdown(&self) {
        if let Some(background) = &self.0 {
            background.stop();
        }
    }
}

/// Tauri'nin yönettiği kütüphane. Veritabanı açılamadıysa nedenini taşır.
pub struct LibraryState {
    service: Result<LibraryService, String>,
}

impl LibraryState {
    pub fn new(service: Result<LibraryService, String>) -> Self {
        Self { service }
    }

    fn get(&self) -> Result<&LibraryService, String> {
        self.service.as_ref().map_err(Clone::clone)
    }

    /// Kütüphane işini engellenebilir iş parçacığında yapar: tarama yazarken bir sorgu
    /// veritabanını saniyelerce bekleyebilir (`busy_timeout`).
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&LibraryService) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let service = self.get()?.clone();
        blocking(move || work(&service)).await
    }

    /// Program kapanırken süren taramayı ve klasör izlemeyi durdurur.
    pub fn shutdown(&self) {
        if let Ok(service) = &self.service {
            service.shutdown();
        }
    }

    /// Program penceresi odağa geldi (bkz. [`LibraryService::on_window_focus`]).
    pub fn on_window_focus(&self) {
        if let Ok(service) = &self.service {
            service.on_window_focus();
        }
    }
}

/// Program adı, sürümü ve modüllerin durumu.
#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo::current()
}

/// "Birlikte aç" ile gelen ve arayüzün henüz almadığı dosyalar (doğrulanmış yollar; bir kez verilir).
#[tauri::command]
pub fn launch_files_take(
    inbox: State<'_, std::sync::Arc<crate::launch::LaunchInbox>>,
) -> Vec<String> {
    inbox.take()
}

/// Şarkıyı açar ve çalmaya başlar. Dosyayı açma, ön dolum ve ses aygıtını açma yüzlerce ms
/// sürer: oynatıcı kilidi dışında, ayrı iş parçacığında yapılır; görseller ve durum sorguları bu
/// sırada beklemez (SES-02).
///
/// `intent` ve `source` dinleme günlüğü içindir (çekirdeğin bilemeyeceği şey: kullanıcı "Sonraki"ye
/// mi bastı, başka şarkı mı seçti, sıra karışık mı); verilmezse çekirdek kendi bildiğiyle kaydeder.
/// `auto_dj`: şarkı Otomatik DJ setinin (DJ'in koyduğu) şarkısı; kullanıcının sete eklediği değil.
#[tauri::command]
pub async fn open_track(
    path: PathBuf,
    intent: Option<OpenIntent>,
    source: Option<ListenSource>,
    auto_dj: Option<bool>,
    player: State<'_, PlayerState>,
) -> Result<TrackInfo, String> {
    open_on_with(&player, path, intent, source, auto_dj.unwrap_or(false)).await
}

/// [`open_track`]'in niyetsiz gövdesi (testler `State` olmadan çağırır).
#[cfg(test)]
async fn open_on(player: &PlayerState, path: PathBuf) -> Result<TrackInfo, String> {
    open_on_with(player, path, None, None, false).await
}

async fn open_on_with(
    player: &PlayerState,
    path: PathBuf,
    intent: Option<OpenIntent>,
    source: Option<ListenSource>,
    auto_dj: bool,
) -> Result<TrackInfo, String> {
    // Açılamayan dosya çalan şarkıyı susturmasın (N1, `Player::load` ile aynı kural): yeni dosya
    // kilit dışında yoklanır, eski oturum ancak yoklama başarılıysa kapanır.
    if player.lock()?.has_session() {
        let probe = path.clone();
        blocking(move || Decoder::open(&probe).map(drop).map_err(reported)).await?;
    }
    let transition = {
        let mut player = player.lock()?;
        if let Some(intent) = intent {
            player.note_open_context(intent, source, auto_dj);
        }
        player.begin_transition(&path, true, None)
    };
    let prepared = tauri::async_runtime::spawn_blocking(move || Player::prepare(transition))
        .await
        .map_err(reported)?;
    player.lock()?.install(prepared).map_err(reported)
}

/// Şarkının içindeki kapak resmi (`data:` adresi; kapak yoksa `null`). Okunamayan dosya
/// hata değildir: kapak yerine özgün renk kapağı gösterilir.
#[tauri::command]
pub async fn track_cover(path: PathBuf) -> Result<Option<String>, String> {
    blocking(move || {
        Ok(crate::audio::decode::read_cover(&path)
            .ok()
            .flatten()
            .map(|cover| cover.data_url()))
    })
    .await
}

/// Şarkının sözleri: kullanıcının Lyraska'da düzenlediği, yoksa yanındaki `.lrc` dosyası ya da şarkıya
/// gömülü sözler; yoksa `null`. Sözler yalnızca kullanıcıdan gelir: internette aramayı yalnızca kullanıcı
/// başlatır (`track_lyrics_search_online`) ve bulunanı kendisi kaydeder.
/// Zamansız söz sese oturtulduysa otomatik zamanlısı; oturtulmadıysa arka planda istenir.
#[tauri::command]
pub async fn track_lyrics(
    path: PathBuf,
    big: State<'_, BigDataDir>,
    lyrics: State<'_, LyricsState>,
) -> Result<Option<Lyrics>, String> {
    let store = user_lyrics_store(&big).ok();
    let worker = lyrics.0.clone();
    blocking(move || {
        let duration = Decoder::open(&path)
            .ok()
            .and_then(|d| d.info().duration_secs);
        let user = store.and_then(|s| s.get(&path.to_string_lossy()));
        let found = crate::audio::lyrics::for_track_with(&path, duration, user.as_deref());
        Ok(match worker {
            Some(worker) => worker.show(&path, found, || {
                crate::audio::lyrics::text_for_track(&path, user.as_deref())
            }),
            None => found,
        })
    })
    .await
}

/// Düzenlemek için sözlerin ham metni (LRC ya da düz metin) ve kaynağı; söz yoksa `null`.
#[tauri::command]
pub async fn track_lyrics_text(
    path: PathBuf,
    big: State<'_, BigDataDir>,
) -> Result<Option<LyricsText>, String> {
    let store = user_lyrics_store(&big).ok();
    blocking(move || {
        let user = store.and_then(|s| s.get(&path.to_string_lossy()));
        Ok(crate::audio::lyrics::text_for_track(&path, user.as_deref()))
    })
    .await
}

/// Kullanıcının düzenlediği sözleri saklar (Lyraska'nın klasöründe; müzik dosyasına dokunulmaz).
/// Boş metin kaydı siler. Zamansız söz arka planda sese oturtulur.
#[tauri::command]
pub async fn track_lyrics_save(
    path: String,
    text: String,
    big: State<'_, BigDataDir>,
    lyrics: State<'_, LyricsState>,
) -> Result<(), String> {
    let store = user_lyrics_store(&big)?;
    let worker = lyrics.0.clone();
    blocking(move || {
        store.set(&path, &text).map_err(|e| e.to_string())?;
        if let Some(worker) = worker {
            if crate::audio::lyrics::is_untimed(&text) {
                worker.request(Path::new(&path), &text);
            }
        }
        Ok(())
    })
    .await
}

/// Söz paketi (sözleri sese oturtan model) kurulu mu?
#[tauri::command]
pub async fn lyrics_package_installed(big: State<'_, BigDataDir>) -> Result<bool, String> {
    let dir = package_dir(&big)?;
    blocking(move || Ok(lyrics_package::installed(&dir, lyrics_package::PRODUCT))).await
}

/// Kullanıcının indirip seçtiği dosyayı söz paketi olarak kurar: boyutu ve SHA-256'sı denetlenir,
/// Lyraska'nın klasörüne kopyalanır (seçilen dosyaya dokunulmaz); zamanlanmayı bekleyen sözler
/// yeniden denenir. Kurulum internete bağlanmaz (paketi kullanıcı kendisi indirir).
#[tauri::command]
pub async fn lyrics_package_install(
    path: PathBuf,
    big: State<'_, BigDataDir>,
    lyrics: State<'_, LyricsState>,
) -> Result<(), String> {
    let dir = package_dir(&big)?;
    let worker = lyrics.0.clone();
    blocking(move || {
        lyrics_package::install(&path, &dir, lyrics_package::PRODUCT)
            .map_err(|e| reported(e.to_string()))?;
        if let Some(worker) = worker {
            worker.package_changed();
        }
        Ok(())
    })
    .await
}

/// Ton paketi (tonu madmom'un ağıyla bulan yerel model) kurulu ve açılabiliyor mu?
#[tauri::command]
pub async fn key_package_installed() -> Result<bool, String> {
    blocking(|| Ok(crate::analysis::key_net::shared().is_some())).await
}

/// Kullanıcının seçtiği dosyayı ton paketi olarak kurar: boyutu ve SHA-256'sı denetlenir, Lyraska'nın klasörüne
/// kopyalanır (seçilen dosyaya dokunulmaz). Kütüphanede yalnızca tonlar arka planda yeniden hesaplanır.
#[tauri::command]
pub async fn key_package_install(
    path: PathBuf,
    big: State<'_, BigDataDir>,
    background: State<'_, BackgroundState>,
) -> Result<(), String> {
    let dir = key_package_dir(&big)?;
    let result = blocking(move || {
        crate::analysis::key_package::install(&path, &dir, crate::analysis::key_package::PRODUCT)
            .map_err(|e| reported(e.to_string()))?;
        crate::analysis::key_net::reload();
        if crate::analysis::key_net::shared().is_some() {
            return Ok(());
        }
        // Açılamayan paket klasörde kalmasın (arayüz onu "kurulu değil" gösterir, kaldırılamazdı).
        let _ = crate::analysis::key_package::uninstall(&dir);
        crate::analysis::key_net::reload();
        Err(reported(
            "Ton paketi açılamadı ve kurulmadı; ayrıntı günlükte (Ayarlar → Program).",
        ))
    })
    .await;
    background.wake();
    result
}

/// Ton paketini kaldırır: ton yeniden programın kendi yoluyla bulunur (kütüphanede arka planda).
#[tauri::command]
pub async fn key_package_uninstall(
    big: State<'_, BigDataDir>,
    background: State<'_, BackgroundState>,
) -> Result<(), String> {
    let dir = key_package_dir(&big)?;
    blocking(move || {
        crate::analysis::key_package::uninstall(&dir).map_err(|e| reported(e.to_string()))?;
        crate::analysis::key_net::reload();
        Ok(())
    })
    .await?;
    background.wake();
    Ok(())
}

/// Davul paketi (bas davul, trampet ve hi-hat vuruşlarını ADTOF'un ağıyla bulan yerel model) kurulu ve açılabiliyor mu?
#[tauri::command]
pub async fn drum_package_installed() -> Result<bool, String> {
    blocking(|| Ok(crate::analysis::drum_net::shared().is_some())).await
}

/// Kullanıcının seçtiği dosyayı davul paketi olarak kurar: boyutu ve SHA-256'sı denetlenir, Lyraska'nın klasörüne
/// kopyalanır (seçilen dosyaya dokunulmaz). Kütüphanede yalnızca davul vuruşları arka planda hesaplanır.
#[tauri::command]
pub async fn drum_package_install(
    path: PathBuf,
    big: State<'_, BigDataDir>,
    background: State<'_, BackgroundState>,
) -> Result<(), String> {
    let dir = drum_package_dir(&big)?;
    let result = blocking(move || {
        crate::analysis::drum_package::install(&path, &dir, crate::analysis::drum_package::PRODUCT)
            .map_err(|e| reported(e.to_string()))?;
        crate::analysis::drum_net::reload();
        if crate::analysis::drum_net::shared().is_some() {
            return Ok(());
        }
        // Açılamayan paket klasörde kalmasın (arayüz onu "kurulu değil" gösterir, kaldırılamazdı).
        let _ = crate::analysis::drum_package::uninstall(&dir);
        crate::analysis::drum_net::reload();
        Err(reported(
            "Davul paketi açılamadı ve kurulmadı; ayrıntı günlükte (Ayarlar → Program).",
        ))
    })
    .await;
    background.wake();
    result
}

/// Davul paketini kaldırır (arayüz önce onay ister): model dosyası ve saklanan davul vuruşları silinir.
#[tauri::command]
pub async fn drum_package_uninstall(
    big: State<'_, BigDataDir>,
    background: State<'_, BackgroundState>,
) -> Result<(), String> {
    let dir = drum_package_dir(&big)?;
    blocking(move || {
        crate::analysis::drum_package::uninstall(&dir).map_err(|e| reported(e.to_string()))?;
        crate::analysis::drum_net::reload();
        Ok(())
    })
    .await?;
    let cleared = background.clear_drums().map_err(reported);
    background.wake();
    cleared
}

/// Düzenlenmiş sözleri siler: şarkının kendi sözlerine (yan `.lrc`, gömülü) dönülür.
#[tauri::command]
pub async fn track_lyrics_clear(path: String, big: State<'_, BigDataDir>) -> Result<(), String> {
    let store = user_lyrics_store(&big)?;
    blocking(move || store.clear(&path).map_err(|e| reported(e.to_string()))).await
}

/// Şarkının sözünü internette (LRCLIB) arar; yalnızca kullanıcı "Sözü internette ara"ya basınca (proje
/// sahibinin kararı, 7 Kasım 2026). Sonuç kaydedilmez: arayüz taslağa koyar, kullanıcı doğruysa kaydeder.
/// Söz paketi kuruluysa düz metin istenir (bkz. `lyrics_online::choose_text`).
#[tauri::command]
pub async fn track_lyrics_search_online(
    path: PathBuf,
    big: State<'_, BigDataDir>,
) -> Result<lyrics_online::OnlineLyrics, String> {
    let dir = package_dir(&big)?;
    blocking(move || {
        let track = lyrics_online::TrackQuery::from_info(
            Decoder::open(&path).map_err(|e| e.to_string())?.info(),
        );
        let installed = lyrics_package::installed(&dir, lyrics_package::PRODUCT);
        lyrics_online::search(&track, installed).map_err(|e| e.to_string())
    })
    .await
}

/// Boşluksuz geçiş için sıradaki şarkıyı bildirir (`null`: sıra yok). `auto_dj`: sıradaki şarkı
/// Otomatik DJ setinin (DJ'in koyduğu) şarkısı; dinleme günlüğü içindir.
#[tauri::command]
pub async fn set_next_track(
    path: Option<PathBuf>,
    auto_dj: Option<bool>,
    player: State<'_, PlayerState>,
) -> Result<(), String> {
    // Analiz önbelleğinin okunması (ya da şarkının açılması) oynatıcı kilidi dışında: veritabanı meşgulse
    // görsel kareler ve öbür komutlar beklemesin.
    let job = player.lock()?.begin_next(path, auto_dj.unwrap_or(false));
    if let Some(job) = job {
        let prepared = blocking(move || Ok(job.start())).await?;
        player.lock()?.finish_next(prepared);
    }
    Ok(())
}

/// Çalıyorsa duraklatır, değilse çalar.
#[tauri::command]
pub async fn toggle_playback(player: State<'_, PlayerState>) -> Result<PlaybackStatus, String> {
    // Duraklatma ve sürdürme anında; bitmiş ya da hatalı şarkıyı yeniden kurmak (dosya açma, ses
    // aygıtı) kilit dışında yapılır (bkz. `open_track`; DENETIM-FAZ0 ISK-01).
    let transition = {
        let mut player = player.lock()?;
        if player.state() == PlaybackState::Playing {
            player.pause();
            None
        } else {
            player.begin_play()
        }
    };
    finish_transition(transition, &player).await
}

/// Kilit altında başlatılmış bir geçişi kilit dışında hazırlar, kilit altında kurar.
async fn finish_transition(
    transition: Option<Transition>,
    player: &PlayerState,
) -> Result<PlaybackStatus, String> {
    if let Some(transition) = transition {
        let prepared = tauri::async_runtime::spawn_blocking(move || Player::prepare(transition))
            .await
            .map_err(reported)?;
        player.lock()?.install(prepared).map_err(reported)?;
    }
    Ok(player.lock()?.status())
}

/// Dosya ya da veritabanı işini tokio'nun engellenebilir iş parçacığında yapar. Async komutlar
/// çalışma zamanının birkaç işçisini paylaşır; diskte uzun süren bir okuma onları bağlarsa görsel
/// kareleri ve durum sorguları sıraya girer (DENETIM-FAZ0 ISK-05).
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(reported)?
}

/// Durdurur ve şarkının başına döner.
#[tauri::command]
pub async fn stop_playback(player: State<'_, PlayerState>) -> Result<PlaybackStatus, String> {
    let transition = player.lock()?.begin_stop();
    finish_transition(transition, &player).await
}

/// Şarkıda verilen saniyeye atlar (yeni oturum; hazırlığı kilit dışında, bkz. `open_track`).
#[tauri::command]
pub async fn seek_playback(
    seconds: f64,
    player: State<'_, PlayerState>,
) -> Result<PlaybackStatus, String> {
    let transition = player.lock()?.begin_seek(seconds);
    finish_transition(transition, &player).await
}

/// Şu an duyulan anın görsel verisi. Arayüz her ekran karesinde sorar;
/// analiz o ana yetişmediyse `null` döner. `display_lead_secs`: arayüzün ölçtüğü kare süresi
/// (karenin ekrana çıkmasına kadar; görseller o kadar ileriden okunur).
#[tauri::command]
pub async fn visual_frame(
    app: tauri::AppHandle,
    player: State<'_, PlayerState>,
    display_lead_secs: f64,
) -> Result<Option<VisualFrame>, String> {
    // Aygıt değiştiyse şarkı yeni aygıtta kilit dışında yeniden açılır (bkz. `playback_status`). Davul kayıtları
    // değiştiyse (arka plan davulu bitirdi, paket kaldırıldı) vuruşlar kilit dışında, ayrı iş parçacığında okunur:
    // SQLite sorgusu ne öbür komutları ne bu kareyi bekletir (vuruşlar bir sonraki karelerde gelir; yarışan okumaları
    // `Spectrogram::set_drums_at` sıraya koyar). Okuma geçişten önce başlatılır: geçiş başarısız olsa da hazırlanan
    // okuma kaybolmaz (sayaç kilit altında ilerledi, yeniden hazırlanmazdı).
    let (transition, drums) = {
        let mut player = player.lock()?;
        (player.begin_device_recovery(), player.drum_refresh())
    };
    if let Some(drums) = drums {
        drop(tauri::async_runtime::spawn_blocking(move || drums.apply()));
    }
    if transition.is_some() {
        finish_transition(transition, &player).await?;
    }
    // Boşluksuz geçişle gelen şarkının analizi önceden başlatılmadıysa (yedek yol) kilit dışında, ayrı iş parçacığında
    // başlatılır; kare onu beklemez. O arada kareler analizsizdir (`None`), sonraki kareler ikinci kopya başlatmaz.
    let (frame, adopt) = {
        let mut player = player.lock()?;
        let frame = player
            .visual_ahead(display_lead_secs)
            .map(VisualFrame::from);
        (frame, player.take_adopt_job())
    };
    if let Some(job) = adopt {
        drop(tauri::async_runtime::spawn_blocking(move || {
            let prepared = job.start();
            if let Ok(mut player) = app.state::<PlayerState>().lock() {
                player.finish_adopt(prepared);
            }
        }));
    }
    Ok(frame)
}

/// Şu an duyulan anın ham dalga biçimi (MilkDrop sahnesi): ham bayt olarak 3 × 1024 bayt —
/// karışım, sol, sağ; 44,1 kHz; 128 = sessizlik (WebAudio `getByteTimeDomainData` biçimi).
/// JSON sayı dizisi yerine ham yanıt: arayüze `ArrayBuffer` olarak gelir. Çalan şarkı yoksa
/// boş yanıt.
#[tauri::command]
pub async fn visual_waveform(
    player: State<'_, PlayerState>,
    display_lead_secs: f64,
) -> Result<tauri::ipc::Response, String> {
    let bytes = player
        .lock()?
        .visual_waveform_ahead(display_lead_secs)
        .unwrap_or_default();
    Ok(tauri::ipc::Response::new(bytes))
}

/// Şu an duyulan anın ince spektrum çubukları ("Kendi resmin" sahnesi): 200 seviye, 0..1, bas
/// solda (20 Hz – 2 kHz, doğrusal). Duraklatılmışsa hepsi 0; çalan şarkı yoksa boş dizi.
#[tauri::command]
pub async fn visual_spectrum(
    player: State<'_, PlayerState>,
    display_lead_secs: f64,
) -> Result<Vec<f32>, String> {
    Ok(player
        .lock()?
        .visual_spectrum_ahead(display_lead_secs)
        .unwrap_or_default())
}

/// Kütüphane durumu: klasörler, şarkı sayısı, tarama ilerlemesi.
#[tauri::command]
pub async fn library_status(library: State<'_, LibraryState>) -> Result<LibraryStatus, String> {
    library
        .run(|service| service.status().map_err(reported))
        .await
}

/// Klasörü kütüphaneye ekler ve arka planda taramaya başlar.
#[tauri::command]
pub async fn library_add_folder(
    path: PathBuf,
    library: State<'_, LibraryState>,
) -> Result<LibraryStatus, String> {
    library
        .run(move |service| {
            service.add_folder(&path).map_err(reported)?;
            service.status().map_err(reported)
        })
        .await
}

/// Pencereye bırakılan şarkıları ve klasörleri kütüphaneye ekler; çalınacak şarkıları döndürür.
#[tauri::command]
pub async fn library_add_dropped(
    paths: Vec<PathBuf>,
    library: State<'_, LibraryState>,
) -> Result<DropOutcome, String> {
    let (outcome, paths) = library
        .run(move |service| Ok((service.add_dropped(&paths), paths)))
        .await?;
    diagnostics::info(&format!(
        "Bırakılanlar işlendi: {} öğe; {} şarkı çalınacak, {} şarkı ve {} klasör eklendi, \
         {} zaten kütüphanede, {} sorun",
        paths.len(),
        outcome.tracks.len(),
        outcome.added_tracks,
        outcome.added_folders,
        outcome.already,
        outcome.problems.len(),
    ));
    for problem in &outcome.problems {
        diagnostics::info(&format!("Bırakılan eklenemedi: {problem}"));
    }
    Ok(outcome)
}

/// Klasörü (ve şarkılarını) kütüphaneden çıkarır; diskteki dosyalara dokunmaz.
#[tauri::command]
pub async fn library_remove_folder(
    id: i64,
    library: State<'_, LibraryState>,
) -> Result<LibraryStatus, String> {
    library
        .run(move |service| {
            service.remove_folder(id).map_err(reported)?;
            service.status().map_err(reported)
        })
        .await
}

/// Kütüphanedeki albümler (arama kutusundaki yazıyla süzülür).
#[tauri::command]
pub async fn library_albums(
    query: String,
    library: State<'_, LibraryState>,
) -> Result<Vec<AlbumRow>, String> {
    library
        .run(move |service| service.albums(&query).map_err(reported))
        .await
}

/// Kütüphanedeki sanatçılar (arama kutusundaki yazıyla süzülür).
#[tauri::command]
pub async fn library_artists(
    query: String,
    library: State<'_, LibraryState>,
) -> Result<Vec<ArtistRow>, String> {
    library
        .run(move |service| service.artists(&query).map_err(reported))
        .await
}

/// Sanatçının şarkılarının yolları, çalma sırasıyla.
#[tauri::command]
pub async fn library_artist_tracks(
    artist: String,
    library: State<'_, LibraryState>,
) -> Result<Vec<String>, String> {
    library
        .run(move |service| service.artist_tracks(&artist).map_err(reported))
        .await
}

/// Kullanıcının düzenlediği sözlerin deposu (büyük veri klasöründe, kapakların yanında).
fn user_lyrics_store(
    big: &BigDataDir,
) -> Result<crate::library::user_lyrics::UserLyricsStore, String> {
    big.0
        .as_ref()
        .map(|dir| crate::library::user_lyrics::UserLyricsStore::new(dir))
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))
}

/// Söz paketinin klasörü (büyük veri klasöründe).
fn package_dir(big: &BigDataDir) -> Result<PathBuf, String> {
    big.0
        .as_ref()
        .map(|dir| dir.join(PACKAGE_DIR))
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))
}

/// Ton paketinin klasörü (büyük veri klasöründe).
fn key_package_dir(big: &BigDataDir) -> Result<PathBuf, String> {
    big.0
        .as_ref()
        .map(|dir| dir.join(crate::analysis::key_package::PACKAGE_DIR))
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))
}

/// Davul paketinin klasörü (büyük veri klasöründe).
fn drum_package_dir(big: &BigDataDir) -> Result<PathBuf, String> {
    big.0
        .as_ref()
        .map(|dir| dir.join(crate::analysis::drum_package::PACKAGE_DIR))
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))
}

/// Kullanıcının albüme seçtiği kapakların deposu (büyük veri klasöründe).
fn cover_store(big: &BigDataDir) -> Result<crate::library::covers::CoverStore, String> {
    big.0
        .as_ref()
        .map(|dir| crate::library::covers::CoverStore::new(dir))
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))
}

/// Albüme seçilmiş kapak (`data:` adresi); seçilmemişse `null`.
#[tauri::command]
pub async fn album_cover_get(
    album: String,
    artist: Option<String>,
    big: State<'_, BigDataDir>,
) -> Result<Option<String>, String> {
    let store = cover_store(&big)?;
    blocking(move || {
        Ok(store
            .get(&album, artist.as_deref())
            .map(|cover| cover.data_url()))
    })
    .await
}

/// Resmi albümün kapağı yapar (kopyası Lyraska'da saklanır; müzik dosyalarına dokunulmaz).
#[tauri::command]
pub async fn album_cover_set(
    album: String,
    artist: Option<String>,
    path: PathBuf,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || {
        store
            .set(&album, artist.as_deref(), &path)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Albüme seçilmiş kapağı kaldırır.
#[tauri::command]
pub async fn album_cover_clear(
    album: String,
    artist: Option<String>,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.clear(&album, artist.as_deref()).map_err(reported)).await
}

/// Şarkıya seçilmiş kapak (`data:` adresi); seçilmemişse `null`.
#[tauri::command]
pub async fn song_cover_get(
    path: String,
    big: State<'_, BigDataDir>,
) -> Result<Option<String>, String> {
    let store = cover_store(&big)?;
    blocking(move || Ok(store.track_get(&path).map(|cover| cover.data_url()))).await
}

/// Resmi şarkının kapağı yapar (kopyası Lyraska'da saklanır; müzik dosyasına dokunulmaz).
#[tauri::command]
pub async fn song_cover_set(
    path: String,
    image: PathBuf,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.track_set(&path, &image).map_err(|e| e.to_string())).await
}

/// Şarkıya seçilmiş kapağı kaldırır.
#[tauri::command]
pub async fn song_cover_clear(path: String, big: State<'_, BigDataDir>) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.track_clear(&path).map_err(reported)).await
}

/// Dinleme geçmişindeki kayıt sayısı (Ayarlar'da gösterilir).
#[tauri::command]
pub async fn listening_count(library: State<'_, LibraryState>) -> Result<u32, String> {
    library
        .run(move |service| {
            let count = service.listening_count().map_err(reported)?;
            Ok(u32::try_from(count).unwrap_or(u32::MAX))
        })
        .await
}

/// Şarkıya açık geri bildirim yazar: 1 beğen, -1 beğenme, 0 geri al. Şarkı şu an çalıyorsa
/// (duraklatılmış dahil) çalan dinlemeye, değilse günlükteki en son dinlemesine yazılır; günlükte
/// hiç dinlemesi yoksa sessizce hiçbir şey olmaz (`false`).
#[tauri::command]
pub async fn set_track_feedback(
    path: PathBuf,
    value: i8,
    player: State<'_, PlayerState>,
    library: State<'_, LibraryState>,
) -> Result<bool, String> {
    let value = value.signum();
    if player.lock()?.set_listening_feedback(&path, value) {
        return Ok(true);
    }
    let path = path.to_string_lossy().into_owned();
    library
        .run(move |service| service.set_last_feedback(&path, value).map_err(reported))
        .await
}

/// Şarkının geçerli geri bildirimi: 1 beğen, -1 beğenme, `null` yok (hiç verilmedi ya da geri alındı).
#[tauri::command]
pub async fn track_feedback(
    path: PathBuf,
    player: State<'_, PlayerState>,
    library: State<'_, LibraryState>,
) -> Result<Option<i8>, String> {
    if let Some(value) = player.lock()?.listening_feedback(&path) {
        return Ok(Some(value).filter(|&v| v != 0));
    }
    let path = path.to_string_lossy().into_owned();
    library
        .run(move |service| service.track_feedback(&path).map_err(reported))
        .await
}

/// Bütün dinleme geçmişini siler (Ayarlar'da onay sorulduktan sonra).
#[tauri::command]
pub async fn clear_listening(
    player: State<'_, PlayerState>,
    library: State<'_, LibraryState>,
) -> Result<(), String> {
    // Çalan dinlemenin henüz yazılmamış geri bildirimi de silinen geçmişe dahildir.
    player.lock()?.clear_listening_feedback();
    library
        .run(move |service| service.clear_listening().map_err(reported))
        .await
}

/// Otomatik DJ hatası arayüze: kullanıcının karşılaşabileceği durumlar ("başka uygun şarkı yok",
/// "adım kilitli") hata değildir, günlüğe yazılmaz; yalnızca program hatası yazılır.
fn dj_error(error: auto_dj::DjError) -> String {
    if error.is_fault() {
        reported(error)
    } else {
        error.to_string()
    }
}

/// Otomatik DJ: istekten açıklamalı bir şarkı sırası kurar. Kartlar kilit dışında okunur, seçim
/// engellenebilir iş parçacığında çalışır (büyük kütüphanede bile komut iş parçacığı tutulmaz).
#[tauri::command]
pub async fn dj_suggest(
    request: DjRequest,
    library: State<'_, LibraryState>,
) -> Result<DjSet, String> {
    library
        .run(move |service| {
            let cards = service.feature_cards().map_err(reported)?;
            let (now, seed) = auto_dj::clock();
            auto_dj::suggest(&cards, &request, now, seed).map_err(dj_error)
        })
        .await
}

/// Otomatik DJ: setin bir adımını başka şarkıyla değiştirir; kilitli adımlar ve öncekiler korunur.
#[tauri::command]
pub async fn dj_replace(
    request: DjRequest,
    current: Vec<DjStepRef>,
    index: u32,
    library: State<'_, LibraryState>,
) -> Result<DjSet, String> {
    library
        .run(move |service| {
            let cards = service.feature_cards().map_err(reported)?;
            let (now, seed) = auto_dj::clock();
            auto_dj::replace(&cards, &request, &current, index as usize, now, seed)
                .map_err(dj_error)
        })
        .await
}

/// Çalma listeleri, en son değişen önce.
#[tauri::command]
pub async fn playlists_list(
    library: State<'_, LibraryState>,
) -> Result<Vec<crate::library::playlists::PlaylistRow>, String> {
    library
        .run(move |service| service.playlists().map_err(reported))
        .await
}

/// Yeni, boş çalma listesi. Kütüphane dosyası bozulup yeniden kurulduysa (ya da silindiyse) kimlikler
/// baştan başlar: eski listenin `kapaklar/` altında kalan kapağı yeni listeye geçmesin diye silinir.
#[tauri::command]
pub async fn playlist_create(
    name: String,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
) -> Result<crate::library::playlists::PlaylistRow, String> {
    let created = library
        .run(move |service| service.create_playlist(&name).map_err(|e| e.to_string()))
        .await?;
    if let Ok(store) = cover_store(&big) {
        let id = created.id;
        // Kalıntı kapak silinemese de liste kuruldu: yalnızca günlüğe yazılır.
        blocking(move || store.playlist_clear(id).map_err(reported))
            .await
            .ok();
    }
    Ok(created)
}

#[tauri::command]
pub async fn playlist_rename(
    id: i64,
    name: String,
    library: State<'_, LibraryState>,
) -> Result<(), String> {
    library
        .run(move |service| {
            service
                .rename_playlist(id, &name)
                .map_err(|e| e.to_string())
        })
        .await
}

/// Listeyi ve seçilmiş kapağını siler; şarkı dosyalarına dokunulmaz.
#[tauri::command]
pub async fn playlist_delete(
    id: i64,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    library
        .run(move |service| service.delete_playlist(id).map_err(reported))
        .await?;
    let store = cover_store(&big)?;
    blocking(move || store.playlist_clear(id).map_err(reported)).await
}

/// Listedeki şarkıların yolları, sırasıyla (aynı şarkı birden çok kez olabilir).
#[tauri::command]
pub async fn playlist_tracks(
    id: i64,
    library: State<'_, LibraryState>,
) -> Result<Vec<String>, String> {
    library
        .run(move |service| service.playlist_tracks(id).map_err(reported))
        .await
}

/// Şarkıları listenin sonuna ekler; listenin yeni şarkı sayısını döndürür.
#[tauri::command]
pub async fn playlist_add(
    id: i64,
    paths: Vec<String>,
    library: State<'_, LibraryState>,
) -> Result<u32, String> {
    library
        .run(move |service| service.add_to_playlist(id, &paths).map_err(reported))
        .await
}

/// Verilen sıralardaki şarkıları listeden çıkarır.
#[tauri::command]
pub async fn playlist_remove(
    id: i64,
    positions: Vec<u32>,
    library: State<'_, LibraryState>,
) -> Result<(), String> {
    library
        .run(move |service| {
            service
                .remove_from_playlist(id, &positions)
                .map_err(reported)
        })
        .await
}

/// Bir şarkıyı listede başka bir sıraya taşır.
#[tauri::command]
pub async fn playlist_move(
    id: i64,
    from: u32,
    to: u32,
    library: State<'_, LibraryState>,
) -> Result<(), String> {
    library
        .run(move |service| service.move_in_playlist(id, from, to).map_err(reported))
        .await
}

/// Listeye seçilmiş kapak (`data:` adresi); seçilmemişse `null`.
#[tauri::command]
pub async fn playlist_cover_get(
    id: i64,
    big: State<'_, BigDataDir>,
) -> Result<Option<String>, String> {
    let store = cover_store(&big)?;
    blocking(move || Ok(store.playlist_get(id).map(|cover| cover.data_url()))).await
}

/// Resmi listenin kapağı yapar; kopyası Lyraska'nın veri klasöründe saklanır.
#[tauri::command]
pub async fn playlist_cover_set(
    id: i64,
    path: PathBuf,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.playlist_set(id, &path).map_err(|e| e.to_string())).await
}

#[tauri::command]
pub async fn playlist_cover_clear(id: i64, big: State<'_, BigDataDir>) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.playlist_clear(id).map_err(reported)).await
}

/// Listeyi `.m3u8` dosyasına aktarır (kapak yanına); kaydedilen dosyanın yolu, vazgeçilirse `null`.
#[tauri::command]
pub async fn playlist_export(
    id: i64,
    app: tauri::AppHandle,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
) -> Result<Option<String>, String> {
    let file = library
        .run(move |service| service.playlist_file(id).map_err(reported))
        .await?;
    let name: String = file
        .name
        .as_deref()
        .unwrap_or("liste")
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let Some(target) = ask_save_path(
        app,
        "Çalma listesini kaydet",
        format!("{}.m3u8", name.trim()),
        ("Çalma listesi", "m3u8"),
    )
    .await?
    else {
        return Ok(None);
    };
    let store = cover_store(&big)?;
    blocking(move || {
        let cover = store.playlist_get(id);
        crate::library::playlist_file::export(file, cover, &target)
            .map_err(|e| reported(format!("Liste kaydedilemedi: {e}")))?;
        Ok(Some(target.to_string_lossy().into_owned()))
    })
    .await
}

/// Yedek alındı: dosyanın yolu ve içeriğin özeti.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BackupCreated {
    pub path: String,
    pub summary: crate::backup::BackupSummary,
}

/// Kullanıcı verisinin yedeğini kullanıcının seçtiği tek dosyaya yazar (yerel; ağ yok). Kaydedilen
/// dosya ve özeti döner; kullanıcı vazgeçtiyse `null`. `file_name` yalnızca önerilen addır.
#[tauri::command]
pub async fn backup_create(
    file_name: Option<String>,
    app: tauri::AppHandle,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
    roaming: State<'_, RoamingDataDir>,
) -> Result<Option<BackupCreated>, String> {
    let dirs = backup_dirs(&big, &roaming)?;
    let suggested = file_name
        .filter(|name| {
            name.strip_suffix(&format!(".{}", crate::backup::FILE_EXTENSION))
                .is_some_and(crate::backup::container::valid_file_name)
        })
        .unwrap_or_else(|| crate::backup::suggested_name(crate::backup::unix_now()));
    let Some(target) = ask_save_path(
        app,
        "Yedeği kaydet",
        suggested,
        ("Lyraska yedeği", crate::backup::FILE_EXTENSION),
    )
    .await?
    else {
        return Ok(None);
    };
    // Veritabanı tek okuma işleminde okunur (çalma sürerken yazılan geçmişle yarışmaz).
    let data = library.run(|service| service.export_user_data()).await?;
    blocking(move || {
        let summary = crate::backup::create(&target, &dirs, &data).map_err(reported)?;
        Ok(Some(BackupCreated {
            path: target.display().to_string(),
            summary,
        }))
    })
    .await
}

/// Yedek dosyasını baştan sona denetler ve içeriğini özetler (hiçbir şey değişmez). Geri yükleme
/// onayında gösterilir; bozuk, elle değiştirilmiş ya da daha yeni sürümün yedeği açık hatayla döner.
#[tauri::command]
pub async fn backup_inspect(file: PathBuf) -> Result<crate::backup::BackupSummary, String> {
    blocking(move || {
        crate::backup::open_verified(&file)
            .map(|verified| verified.summary)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Yedeği geri yüklemek üzere hazırlar ve programı yeniden başlatır: veri dosyaları açılışın en
/// başında, hiçbir şey açılmadan değiştirilir; önce mevcut verinin otomatik yedeği alınır.
#[tauri::command]
pub async fn backup_restore(
    file: PathBuf,
    app: tauri::AppHandle,
    big: State<'_, BigDataDir>,
) -> Result<(), String> {
    let dir = big.0.clone()?;
    blocking({
        let dir = dir.clone();
        move || {
            crate::backup::stage(&file, &dir)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    })
    .await?;
    // Kapanış adımları yeni kopya başlatılmadan önce burada yapılır (oturumun son konumu yazılmış,
    // veritabanı kapanmış olsun; `RunEvent::Exit` onları sonra yeniden, zararsızca çalıştırır). Bir adım
    // takılırsa (kilitli veritabanı, ses aygıtı) arayüz sonsuza dek beklemesin: süre dolunca
    // kullanıcıya ne yapacağı söylenir (yedek zaten beklemeye alındı, açılışta uygulanır).
    blocking(move || {
        let handle = app.clone();
        let session = dir.clone();
        let finished = finish_within(RESTART_TIMEOUT, move || {
            prepare_exit(&handle);
            crate::data_dirs::end_session(&session);
        })?;
        match finished {
            true => restart_without_launch_files(&app),
            false => {
                // Yarım kapanmış süreçte çalışmaya devam edilmez (kütüphane ve dinleme günlüğü
                // durmuş olabilir). SQLite işlemleri kesilmeye karşı korunur; bekleyen yedek
                // açılışta zaten uygulanır. Mesaj görünsün diye kısa bir süre sonra kapanır.
                // `end_session` bilerek çağrılmaz: takılan adım kütüphane olabilir; oturum işareti
                // kalırsa sonraki açılış veritabanını tam denetler (zararsız, daha güvenli).
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    std::process::exit(0);
                });
                Err(reported(
                    "Lyraska kapanıyor (kapanış takıldı); yedek açılışta uygulanacak. Birkaç saniye \
                     sonra Lyraska'yı yeniden açın.",
                ))
            }
        }
    })
    .await
}

/// Programı yeniden başlatır ve bu süreci kapatır; dönmez. Tauri'nin `restart`'ı ilk açılışın
/// argümanlarını aynen geçirirdi: program "Birlikte aç" ile açıldıysa aynı dosya yeni kopyada yeniden
/// çalar, kaldığı yerden sürdürmenin önüne geçerdi. Bu yüzden yeni kopya dosyasız başlatılır
/// (`launch::without_launch_files`); öteki argümanlar kalır. Yeni kopya eski kopyanın kilidi
/// bırakmasını bekler (`lib.rs`, en çok 30 sn). Başlatılamazsa kullanıcıya söylenir ve kapanılır:
/// bekleyen yedek bir sonraki açılışta uygulanır.
fn restart_without_launch_files(app: &tauri::AppHandle) -> Result<(), String> {
    let env = app.env();
    match spawn_restart(tauri::process::current_binary(&env), &env.args_os) {
        Ok(_) => {
            // Olay döngüsü kapanır (`RunEvent::Exit` kapanış adımlarını yeniden, zararsızca
            // çalıştırır). Süreç kapanana kadar komut dönmez (arayüz "bitti" sanıp düğmeyi açmasın).
            app.exit(0);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
            }
        }
        Err(e) => {
            // Kapanış adımları bitti, program sürdürülemez: mesaj görünsün diye kısa süre sonra kapanır.
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                handle.exit(0);
            });
            Err(reported(format!(
                "Lyraska yeniden açılamadı ({e}); kapanıyor. Lyraska'yı elle açın: yedek açılışta \
                 uygulanır."
            )))
        }
    }
}

/// Yeni kopyayı başlatır: program `binary` (bulunamadıysa hata), argümanlar [`restart_command`]'ınki.
fn spawn_restart(
    binary: std::io::Result<PathBuf>,
    args_os: &[std::ffi::OsString],
) -> std::io::Result<std::process::Child> {
    binary.and_then(|binary| restart_command(binary, args_os).spawn())
}

/// `work`'ü ayrı iş parçacığında (`lyraska-kapanis`) çalıştırır ve en çok `limit` bekler: bitti mi.
/// Bitmediyse iş parçacığı bırakılır (takılan adım, ör. kilitli veritabanı ya da ses aygıtı, arayüzü
/// sonsuza dek bekletmesin).
fn finish_within(
    limit: std::time::Duration,
    work: impl FnOnce() + Send + 'static,
) -> Result<bool, String> {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("lyraska-kapanis".to_owned())
        .spawn(move || {
            work();
            let _ = done.send(());
        })
        .map_err(|e| reported(format!("Kapanış başlatılamadı: {e}")))?;
    Ok(finished.recv_timeout(limit).is_ok())
}

/// Yeni kopyayı başlatacak komut: program `binary`, argümanlar ilk açılışınkiler (`args_os`, ilki
/// program yolu) "Birlikte aç" dosyaları çıkarılarak (`launch::without_launch_files`).
fn restart_command(binary: PathBuf, args_os: &[std::ffi::OsString]) -> std::process::Command {
    let args = crate::launch::without_launch_files(args_os.iter().cloned());
    let mut command = std::process::Command::new(binary);
    command.args(args.iter().skip(1));
    command
}

/// Geri yüklemeden önce kapanış adımlarının en çok beklenecek süresi.
const RESTART_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Geri yüklemenin sonucu (program yeniden açılınca); yalnızca bir kez döner.
#[tauri::command]
pub async fn backup_restore_report(
    big: State<'_, BigDataDir>,
) -> Result<Option<crate::backup::RestoreReport>, String> {
    let dir = big.0.clone()?;
    blocking(move || Ok(crate::backup::take_report(&dir))).await
}

/// Kullanıcı geri yükleme sonucunu kapattı (başarısız sonuç o ana kadar her açılışta gelir).
#[tauri::command]
pub async fn backup_restore_report_clear(big: State<'_, BigDataDir>) -> Result<(), String> {
    let dir = big.0.clone()?;
    blocking(move || {
        crate::backup::clear_report(&dir);
        Ok(())
    })
    .await
}

/// Geri yüklemeden önce alınan otomatik yedeklerin klasörünü dosya gezgininde açar.
#[tauri::command]
pub async fn backup_open_auto_folder(big: State<'_, BigDataDir>) -> Result<(), String> {
    let dir = big.0.clone()?.join(crate::backup::AUTO_DIR);
    blocking(move || {
        std::fs::create_dir_all(&dir).map_err(|e| reported(format!("Klasör açılamadı: {e}")))?;
        crate::file_manager::open_folder(&dir)
            .map_err(|e| reported(format!("Klasör açılamadı: {e}")))
    })
    .await
}

fn backup_dirs(
    big: &BigDataDir,
    roaming: &RoamingDataDir,
) -> Result<crate::data_dirs::DataDirs, String> {
    Ok(crate::data_dirs::DataDirs {
        roaming: roaming.0.clone()?,
        big: big.0.clone()?,
    })
}

/// `.m3u8`/`.m3u` dosyasından yeni liste kurar; şarkılar bu bilgisayarın kütüphanesinde aranır.
#[tauri::command]
pub async fn playlist_import(
    file: PathBuf,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
) -> Result<crate::library::playlist_file::PlaylistImport, String> {
    let parsed =
        blocking(move || crate::library::playlist_file::read(&file).map_err(|e| e.to_string()))
            .await?;
    let imported = library
        .run(move |service| service.import_playlist(&parsed).map_err(reported))
        .await?;
    if let Ok(store) = cover_store(&big) {
        let id = imported.playlist.id;
        let cover = imported.cover.clone();
        // Kapak konamazsa (ya da kalıntı silinemezse) liste yine kurulmuş olur; neden günlüğe yazılır.
        let _ = blocking(move || {
            store
                .playlist_import(id, cover.as_deref())
                .map_err(reported)
        })
        .await;
    }
    Ok(imported)
}

/// "Kendi resmin" sahnesinin arka planı (`data:` adresi); seçilmemişse `null`.
#[tauri::command]
pub async fn background_image_get(big: State<'_, BigDataDir>) -> Result<Option<String>, String> {
    let store = cover_store(&big)?;
    blocking(move || Ok(store.background_get().map(|cover| cover.data_url()))).await
}

/// Resmi arka plan yapar; kopyası Lyraska'nın veri klasöründe saklanır.
#[tauri::command]
pub async fn background_image_set(path: PathBuf, big: State<'_, BigDataDir>) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.background_set(&path).map_err(|e| e.to_string())).await
}

/// Arka plan resmini kaldırır.
#[tauri::command]
pub async fn background_image_clear(big: State<'_, BigDataDir>) -> Result<(), String> {
    let store = cover_store(&big)?;
    blocking(move || store.background_clear().map_err(reported)).await
}

/// Albümün şarkılarının yolları, çalma sırasıyla.
#[tauri::command]
pub async fn library_album_tracks(
    album: String,
    artist: Option<String>,
    library: State<'_, LibraryState>,
) -> Result<Vec<String>, String> {
    library
        .run(move |service| {
            service
                .album_tracks(&album, artist.as_deref())
                .map_err(reported)
        })
        .await
}

/// Bütün klasörleri yeniden tarar (değişmeyen dosyalar atlanır).
#[tauri::command]
pub async fn library_rescan(library: State<'_, LibraryState>) -> Result<LibraryStatus, String> {
    library
        .run(|service| {
            service.request_scan();
            service.status().map_err(reported)
        })
        .await
}

/// Kullanıcı kaynağın bulunamayan şarkılarını gerçekten sildiğini onayladı ("Yine de çıkar"):
/// kaynak arka planda taranır, bulunamayanlar kütüphaneden çıkar. Müzik dosyalarına dokunulmaz.
#[tauri::command]
pub async fn library_remove_missing(
    folder_id: i64,
    library: State<'_, LibraryState>,
) -> Result<LibraryStatus, String> {
    library
        .run(move |service| {
            service.remove_missing(folder_id);
            service.status().map_err(reported)
        })
        .await
}

/// Kütüphanede arar; boş arama bütün şarkıları döndürür.
#[tauri::command]
pub async fn library_search(
    query: String,
    limit: Option<usize>,
    library: State<'_, LibraryState>,
    big: State<'_, BigDataDir>,
) -> Result<Vec<TrackRow>, String> {
    let store = cover_store(&big).ok();
    library
        .run(move |service| {
            let mut rows = service.search(&query, limit).map_err(reported)?;
            // Şarkıya seçilmiş kapaklar: klasör bir kez okunur, her şarkının adı özetle bulunur.
            let chosen = store.map(|s| s.track_stems()).unwrap_or_default();
            if !chosen.is_empty() {
                for row in &mut rows {
                    row.custom_cover = chosen
                        .contains(&crate::library::covers::track_stem(&row.path))
                        .then_some(true);
                }
            }
            Ok(rows)
        })
        .await
}

/// Ekolayzer ayarları ve uygulanan eğri.
#[tauri::command]
pub async fn equalizer_get(player: State<'_, PlayerState>) -> Result<EqState, String> {
    Ok(player.lock()?.equalizer_state())
}

/// Ekolayzer ayarlarını değiştirir (çalan sese hemen yansır) ve kaydeder.
#[tauri::command]
pub async fn equalizer_set(
    settings: EqSettings,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<EqState, String> {
    let applied = player.lock()?.set_equalizer(settings);
    store
        .update(|s| s.equalizer = applied)
        .map_err(|e| reported(format!("Ekolayzer ayarı kaydedilemedi: {e}")))?;
    Ok(player.lock()?.equalizer_state())
}

/// Ses aygıtının ek gecikmesi (ms; görseller bu kadar geriden gösterilir).
#[tauri::command]
pub async fn audio_delay_get(player: State<'_, PlayerState>) -> Result<i32, String> {
    Ok(player.lock()?.audio_delay_ms())
}

/// Ses gecikmesini ayarlar (görsellere hemen yansır), kaydeder ve uygulanan değeri döndürür.
#[tauri::command]
pub async fn audio_delay_set(
    ms: i32,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<i32, String> {
    let applied = player.lock()?.set_audio_delay_ms(ms);
    store
        .update(|s| s.audio_delay_ms = applied)
        .map_err(|e| reported(format!("Senkron ayarı kaydedilemedi: {e}")))?;
    Ok(applied)
}

/// Senkron ölçümü için tıklama kaydı: dosya yolu ve tıklamaların zamanları.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CalibrationTrack {
    pub path: PathBuf,
    pub clicks: Vec<f64>,
}

/// Tıklama kaydını büyük veri klasörüne (Local) yazar: her seferinde yeniden üretilir (~1,6 MB),
/// gezici profilde eşitlenmesin.
#[tauri::command]
pub async fn calibration_track(big: State<'_, BigDataDir>) -> Result<CalibrationTrack, String> {
    let dir = big
        .0
        .as_ref()
        .map_err(|e| reported(format!("Uygulama klasörü bulunamadı: {e}")))?;
    let path = dir.join("kalibrasyon").join("tiklama.wav");
    visual_bridge::calibration::write(&path)
        .map_err(|e| reported(format!("Tıklama kaydı yazılamadı: {e}")))?;
    Ok(CalibrationTrack {
        path,
        clicks: visual_bridge::calibration::click_times(),
    })
}

/// MilkDrop sahnesi: hatırlanan klasör ve içindeki `.milk` görselleri (seçilmediyse boş).
#[tauri::command]
pub async fn milkdrop_list(store: State<'_, SettingsStore>) -> Result<MilkdropFolder, String> {
    // Klasörü taramak diskte sürebilir: arka plandaki iş parçacığında.
    let folder = store.get().milkdrop_folder;
    tauri::async_runtime::spawn_blocking(move || milkdrop::folder_state(folder))
        .await
        .map_err(reported)
}

/// MilkDrop klasörünü seçer (hatırlanır) ve içindeki görselleri döndürür.
#[tauri::command]
pub async fn milkdrop_set_folder(
    path: PathBuf,
    store: State<'_, SettingsStore>,
) -> Result<MilkdropFolder, String> {
    let folder = milkdrop::sanitize_folder(Some(path))
        .ok_or_else(|| reported("MilkDrop klasörünün yolu geçersiz"))?;
    store
        .update(|s| s.milkdrop_folder = Some(folder.clone()))
        .map_err(|e| reported(format!("MilkDrop klasörü kaydedilemedi: {e}")))?;
    tauri::async_runtime::spawn_blocking(move || milkdrop::folder_state(Some(folder)))
        .await
        .map_err(reported)
}

/// Seçilen klasördeki bir `.milk` görselini Butterchurn biçimine çevirir. Açılamayan görsel
/// kullanıcının dosyasıdır, programın hatası değil: günlüğe yazılmaz, nedeni arayüzde görünür.
#[tauri::command]
pub async fn milkdrop_load(
    path: PathBuf,
    store: State<'_, SettingsStore>,
) -> Result<MilkdropPreset, String> {
    let folder = store.get().milkdrop_folder;
    let preset =
        tauri::async_runtime::spawn_blocking(move || milkdrop::load(folder.as_deref(), &path))
            .await
            .map_err(reported)?
            .map_err(|e| e.to_string())?;
    // Gölgelendiricisi çevrilemeyen görsel yine çalar; neden bilgi olarak günlüğe yazılır
    // (çevirici iyileştirilirken hangi presetlerin kaldığı görülsün).
    if let Some(reason) = &preset.shader_error {
        diagnostics::info(&format!(
            "MilkDrop görseli sade çalıyor ({}): {reason}",
            preset.name
        ));
    }
    Ok(preset)
}

/// Epilepsi güvenli modu açık mı.
#[tauri::command]
pub async fn visual_safe_get(player: State<'_, PlayerState>) -> Result<bool, String> {
    Ok(player.lock()?.visual_safe())
}

/// Epilepsi güvenli modunu açar ya da kapatır (görsellere hemen yansır) ve kaydeder.
#[tauri::command]
pub async fn visual_safe_set(
    enabled: bool,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<bool, String> {
    player.lock()?.set_visual_safe(enabled);
    store
        .update(|s| s.visual_safe = enabled)
        .map_err(|e| reported(format!("Güvenli mod ayarı kaydedilemedi: {e}")))?;
    Ok(enabled)
}

/// Çalma seçenekleri (ses yüksekliği eşitlemesi vb.).
#[tauri::command]
pub async fn playback_options_get(
    player: State<'_, PlayerState>,
) -> Result<PlaybackOptions, String> {
    Ok(player.lock()?.playback_options())
}

/// Çalma seçeneklerini uygular (çalan sese hemen yansır) ve kaydeder. Bit-perfect
/// değişince ses aygıtı yeniden açılır; açılamazsa seçenek yine kaydedilir, hata döner.
#[tauri::command]
pub async fn playback_options_set(
    options: PlaybackOptions,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<PlaybackOptions, String> {
    let applied = player.lock()?.set_playback_options(options);
    store
        .update(|s| s.playback = options)
        .map_err(|e| reported(format!("Çalma seçenekleri kaydedilemedi: {e}")))?;
    applied.map_err(reported)?;
    Ok(options)
}

/// Çalma sırası bir albümün sırası mı (karışık değil, hepsi aynı albümden, albüm sırasıyla)?
/// Akıllı kapsamda albüm kazancını açar ya da kapatır (kaydedilmez; sıra değişince yeniden bildirilir).
#[tauri::command]
pub async fn playback_album_order(
    in_order: bool,
    player: State<'_, PlayerState>,
) -> Result<(), String> {
    player.lock()?.set_album_in_order(in_order);
    Ok(())
}

/// Kulaklık düzeltmesi ve eğrisi.
#[tauri::command]
pub async fn headphone_get(player: State<'_, PlayerState>) -> Result<HeadphoneState, String> {
    Ok(HeadphoneState::new(player.lock()?.headphone()))
}

/// AutoEq / Equalizer APO parametrik profil dosyasını okur, açar ve kaydeder.
#[tauri::command]
pub async fn headphone_import(
    path: String,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<HeadphoneState, String> {
    let profile = blocking(move || {
        let path = std::path::Path::new(&path);
        let text = std::fs::read_to_string(path)
            .map_err(|e| reported(format!("Profil dosyası okunamadı: {e}")))?;
        let name = path
            .file_stem()
            .map(|s| HeadphoneProfile::name_from_file(&s.to_string_lossy()))
            .unwrap_or_default();
        HeadphoneProfile::parse(&text, &name).map_err(reported)
    })
    .await?;
    apply_headphone(
        HeadphoneSettings {
            enabled: true,
            profile: Some(profile),
        },
        &player,
        &store,
    )
}

/// Kulaklık düzeltmesini açar ya da kapatır (profil korunur).
#[tauri::command]
pub async fn headphone_set_enabled(
    enabled: bool,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<HeadphoneState, String> {
    let current = player.lock()?.headphone();
    apply_headphone(HeadphoneSettings { enabled, ..current }, &player, &store)
}

/// Kulaklık profilini kaldırır.
#[tauri::command]
pub async fn headphone_clear(
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<HeadphoneState, String> {
    apply_headphone(HeadphoneSettings::default(), &player, &store)
}

/// Kulaklık paketi (AutoEq'in hazır profilleri) kurulu mu, kaç profil var?
#[tauri::command]
pub async fn headphone_package_info(
    cache: State<'_, Arc<PackageCache>>,
) -> Result<HeadphonePackageInfo, String> {
    let cache = Arc::clone(&cache);
    blocking(move || cache.info()).await
}

/// Kullanıcının seçtiği AutoEq klasörünü ya da paket dosyasını kulaklık paketi olarak kurar
/// (denetlenir, veri klasörüne yazılır; seçilene dokunulmaz). İnternete bağlanmaz.
#[tauri::command]
pub async fn headphone_package_install(
    path: PathBuf,
    cache: State<'_, Arc<PackageCache>>,
) -> Result<HeadphonePackageInfo, String> {
    let cache = Arc::clone(&cache);
    blocking(move || cache.install(&path).map_err(reported)).await
}

/// Kulaklık paketini kaldırır. Uygulanmış kulaklık düzeltmesi kalır (profil ayarlarda kendi başına
/// durur); yalnızca arama kapanır.
#[tauri::command]
pub async fn headphone_package_uninstall(
    cache: State<'_, Arc<PackageCache>>,
) -> Result<HeadphonePackageInfo, String> {
    let cache = Arc::clone(&cache);
    blocking(move || cache.uninstall().map_err(reported)).await
}

/// Kulaklık paketinde ada göre arar (en çok `headphone_package::MAX_RESULTS` sonuç).
#[tauri::command]
pub async fn headphone_package_search(
    query: String,
    cache: State<'_, Arc<PackageCache>>,
) -> Result<HeadphoneSearchResult, String> {
    let cache = Arc::clone(&cache);
    blocking(move || {
        Ok(cache
            .package()?
            .search_page(&query, headphone_package::MAX_RESULTS))
    })
    .await
}

/// Paketten seçilen profili uygular: elle içe aktarmayla aynı yol (açar ve kaydeder).
#[tauri::command]
pub async fn headphone_package_apply(
    preset: HeadphonePreset,
    cache: State<'_, Arc<PackageCache>>,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<HeadphoneState, String> {
    let cache = Arc::clone(&cache);
    let profile = blocking(move || {
        cache
            .package()?
            .profile_of(&preset)
            .map_err(|e| reported(e.to_string()))
    })
    .await?;
    apply_headphone(
        HeadphoneSettings {
            enabled: true,
            profile: Some(profile),
        },
        &player,
        &store,
    )
}

fn apply_headphone(
    settings: HeadphoneSettings,
    player: &PlayerState,
    store: &SettingsStore,
) -> Result<HeadphoneState, String> {
    let applied = player.lock()?.set_headphone(settings);
    store
        .update(|s| s.headphone = applied.clone())
        .map_err(|e| reported(format!("Kulaklık ayarı kaydedilemedi: {e}")))?;
    Ok(HeadphoneState::new(applied))
}

/// Elle parametrik ekolayzer: ayar, eğriler, taşma koruması.
#[tauri::command]
pub async fn parametric_get(player: State<'_, PlayerState>) -> Result<ParametricState, String> {
    Ok(player.lock()?.parametric_state())
}

/// Parametrik ekolayzeri uygular ve kaydeder.
#[tauri::command]
pub async fn parametric_set(
    settings: ParametricSettings,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<ParametricState, String> {
    apply_parametric(settings, &player, &store)
}

/// Karşılaştırma (A/B): açıkken parametrik ekolayzer atlanır, ses eşit yükseklikte çalar.
#[tauri::command]
pub async fn parametric_compare(
    compare: bool,
    player: State<'_, PlayerState>,
) -> Result<ParametricState, String> {
    let mut player = player.lock()?;
    player.set_parametric_compare(compare);
    Ok(player.parametric_state())
}

/// Equalizer APO biçimindeki dosyayı (AutoEq, REW, Equalizer APO) parametrik ekolayzere yükler.
#[tauri::command]
pub async fn parametric_import(
    path: String,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<ParametricState, String> {
    let settings = blocking(move || {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| reported(format!("Dosya okunamadı: {e}")))?;
        ParametricSettings::from_apo(&text).map_err(reported)
    })
    .await?;
    apply_parametric(settings, &player, &store)
}

/// Kaydetme penceresini çekirdek açar: yazılacak yol arayüzden gelmez. Arayüzde bir hata yüzünden
/// betik çalıştırılabilse bile kullanıcının seçmediği bir yere dosya yazılamaz (DENETIM-FAZ0
/// KAB-06). Kullanıcı vazgeçerse `None`.
async fn ask_save_path(
    app: tauri::AppHandle,
    title: &'static str,
    file_name: String,
    filter: (&'static str, &'static str),
) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    blocking(move || {
        app.dialog()
            .file()
            .set_title(title)
            .set_file_name(file_name)
            .add_filter(filter.0, &[filter.1])
            .blocking_save_file()
            .map(|chosen| {
                chosen
                    .into_path()
                    .map_err(|e| reported(format!("Kaydetme yolu okunamadı: {e}")))
            })
            .transpose()
    })
    .await
}

/// Seçilen yola yazar; kaydedilen dosyanın yolu.
async fn write_chosen(path: PathBuf, bytes: Vec<u8>) -> Result<Option<String>, String> {
    blocking(move || {
        std::fs::write(&path, bytes).map_err(|e| reported(format!("Dosya yazılamadı: {e}")))?;
        Ok(Some(path.display().to_string()))
    })
    .await
}

/// Parametrik ekolayzeri Equalizer APO biçiminde kullanıcının seçtiği dosyaya yazar; kaydedilen
/// dosyanın yolu (vazgeçildiyse `null`).
#[tauri::command]
pub async fn parametric_export(
    app: tauri::AppHandle,
    player: State<'_, PlayerState>,
) -> Result<Option<String>, String> {
    let text = player.lock()?.parametric().to_apo();
    let Some(path) = ask_save_path(
        app,
        "Parametrik ekolayzeri kaydet (Equalizer APO biçimi)",
        "Lyraska ParametricEQ.txt".to_owned(),
        ("Equalizer APO", "txt"),
    )
    .await?
    else {
        return Ok(None);
    };
    write_chosen(path, text.into_bytes()).await
}

fn apply_parametric(
    settings: ParametricSettings,
    player: &PlayerState,
    store: &SettingsStore,
) -> Result<ParametricState, String> {
    // Oynatıcı kilidi yalnızca ayarı uygularken tutulur; dosyaya yazma (diske işleme) kilit
    // dışında: bant sürüklenirken görsel veri ve durum sorguları beklemez (DENETIM-FAZ0 ISK-01).
    let (applied, comparing, rate) = {
        let mut player = player.lock()?;
        let applied = player.set_parametric(settings);
        (
            applied,
            player.parametric_comparing(),
            player.parametric_rate(),
        )
    };
    store
        .update(|s| s.parametric = applied.clone())
        .map_err(|e| reported(format!("Parametrik ekolayzer kaydedilemedi: {e}")))?;
    Ok(ParametricState::at_rate(applied, comparing, rate))
}

/// Crossfeed: ayar, hazır ayarlar ve çizim için eğriler.
#[tauri::command]
pub async fn crossfeed_get(player: State<'_, PlayerState>) -> Result<CrossfeedState, String> {
    Ok(CrossfeedState::new(player.lock()?.crossfeed()))
}

/// Crossfeed'i uygular ve kaydeder; uygulanan (sınırlara çekilmiş) durumu döndürür.
#[tauri::command]
pub async fn crossfeed_set(
    settings: CrossfeedSettings,
    player: State<'_, PlayerState>,
    store: State<'_, SettingsStore>,
) -> Result<CrossfeedState, String> {
    let applied = player.lock()?.set_crossfeed(settings);
    store
        .update(|s| s.crossfeed = applied)
        .map_err(|e| reported(format!("Crossfeed ayarı kaydedilemedi: {e}")))?;
    Ok(CrossfeedState::new(applied))
}

/// Şarkı haritasını kullanıcının seçtiği dosyaya yazar (açık biçim, `docs/SARKI-HARITASI.md`);
/// kaydedilen dosyanın yolu (vazgeçildiyse `null`). Kullanıcının işaretlediği vuruş, drop ve ton
/// analizinkinin yerine geçer. `default_name`: pencerede önerilen dosya adı (klasör kısmı atılır).
#[tauri::command]
pub async fn song_map_export(
    path: PathBuf,
    default_name: String,
    app: tauri::AppHandle,
    player: State<'_, PlayerState>,
    annotations: State<'_, AnnotationStore>,
) -> Result<Option<String>, String> {
    let info = blocking(move || Ok(Decoder::open(&path).map_err(reported)?.info().clone())).await?;
    let marks = annotations.load(&AnnotatedTrack::from_info(&info));
    let map = player
        .lock()?
        .export_song_map(&info, marks.as_ref())
        .map_err(reported)?;
    let default_name = std::path::Path::new(&default_name).file_name().map_or_else(
        || "sarki.harita.json".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let Some(target) = ask_save_path(
        app,
        "Şarkı haritasını kaydet",
        default_name,
        ("Lyraska şarkı haritası", "json"),
    )
    .await?
    else {
        return Ok(None);
    };
    write_chosen(target, map.to_json().into_bytes()).await
}

/// Şarkı haritası dosyasını şarkıya uygular (parmak iziyle eşleşirse).
#[tauri::command]
pub async fn song_map_import(
    path: PathBuf,
    file: PathBuf,
    player: State<'_, PlayerState>,
) -> Result<ImportedMapStatus, String> {
    let (info, map, file) = blocking(move || {
        let info = Decoder::open(&path).map_err(reported)?.info().clone();
        let map = MapFile::read(&file).map_err(reported)?;
        Ok((info, map, file))
    })
    .await?;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    player
        .lock()?
        .import_song_map(&info, &map, &name)
        .map_err(reported)
}

/// Şarkıya içe aktarılmış ve uygulanan harita (yoksa `null`).
#[tauri::command]
pub async fn song_map_imported(
    path: PathBuf,
    player: State<'_, PlayerState>,
) -> Result<Option<ImportedMapStatus>, String> {
    Ok(player.lock()?.imported_song_map(&path))
}

/// İçe aktarılan haritayı kaldırır: programın analizi geri gelir.
#[tauri::command]
pub async fn song_map_remove(path: PathBuf, player: State<'_, PlayerState>) -> Result<(), String> {
    player
        .lock()?
        .remove_song_map(&path)
        .map_err(|e| reported(format!("Harita kaldırılamadı: {e}")))
}

/// İçe aktarılan şarkı haritalarının deposunu oynatıcıya bağlar (program açılırken).
pub fn set_map_store(player: &PlayerState, store: MapStore) {
    if let Ok(mut player) = player.lock() {
        player.set_map_store(Arc::new(store));
    }
}

/// İşaretleme: şarkının kayıtlı işaretleri (yoksa `null`).
#[tauri::command]
pub async fn annotation_get(
    path: PathBuf,
    store: State<'_, AnnotationStore>,
) -> Result<Option<Annotation>, String> {
    Ok(store.load(&annotated_track(path).await?))
}

/// İşaretleri şarkının işaret dosyasına yazar; dosyanın yolunu döndürür.
/// Önceki "doğruluk" sonucu, işaretler değiştiği için silinir.
#[tauri::command]
pub async fn annotation_save(
    path: PathBuf,
    beats: Vec<f64>,
    drops: Vec<f64>,
    key: Option<crate::analysis::key::MarkedKey>,
    store: State<'_, AnnotationStore>,
) -> Result<String, String> {
    let annotation = Annotation::new(annotated_track(path.clone()).await?, beats, drops, key);
    store
        .save(&annotation)
        .map(|p| p.display().to_string())
        .map_err(|e| reported(format!("İşaretler kaydedilemedi: {e}")))
}

/// Kayıtlı işaretleri programın beat analiziyle karşılaştırır (birkaç saniye
/// sürer); sonucu işaret dosyasına ekler ve döndürür.
#[tauri::command]
pub async fn annotation_evaluate(
    path: PathBuf,
    store: State<'_, AnnotationStore>,
) -> Result<Annotation, String> {
    let track = annotated_track(path.clone()).await?;
    let annotation = store
        .load(&track)
        .ok_or_else(|| "Önce işaretleri kaydedin.".to_owned())?;
    if annotation.beats.len() < MIN_EVALUATION_BEATS {
        return Err(format!(
            "Doğruluğu ölçmek için en az {MIN_EVALUATION_BEATS} beat işaretleyin."
        ));
    }
    let marked = annotation.beats.clone();
    let marked_drops = annotation.drops.clone();
    let marked_key = annotation.key;
    let result = tauri::async_runtime::spawn_blocking(move || {
        evaluate::evaluate_file(&path, &marked, &marked_drops, marked_key)
    })
    .await
    .map_err(reported)?
    .map_err(reported)?;
    // Yalnızca ölçülen işaretler hâlâ diskteyse yazılır: ölçüm sürerken kaydedilen yeni işaretler
    // eskileriyle ezilmez (DENETIM-FAZ0 ISK-03).
    store
        .save_evaluation(&annotation, result)
        .map_err(|e| match e {
            EvaluationSaveError::MarksChanged => {
                "Ölçüm sürerken işaretler değişti; sonuç yazılmadı. Yeniden ölçün.".to_owned()
            }
            EvaluationSaveError::Io(e) => reported(format!("Sonuç kaydedilemedi: {e}")),
        })
}

/// Çalan şarkının yapısı (ölçü, bölümler, droplar, enerji); analiz bitmediyse `null`.
#[tauri::command]
pub async fn song_map(
    player: State<'_, PlayerState>,
) -> Result<Option<crate::analysis::structure::SongMap>, String> {
    Ok(player.lock()?.song_map().map(|m| (*m).clone()))
}

/// Çalan şarkının tonu (Camelot) ve tonu farklı bölümleri; ton analizi bitmediyse `null`.
#[tauri::command]
pub async fn song_key(
    player: State<'_, PlayerState>,
) -> Result<Option<crate::analysis::key::KeyMap>, String> {
    Ok(player.lock()?.song_key())
}

/// İşaret dosyalarının klasörünü dosya gezgininde açar.
#[tauri::command]
pub fn annotation_open_folder(store: State<'_, AnnotationStore>) -> Result<(), String> {
    let dir = store
        .dir()
        .ok_or_else(|| "İşaret klasörü bulunamadı.".to_owned())?;
    std::fs::create_dir_all(dir).map_err(|e| reported(format!("Klasör açılamadı: {e}")))?;
    crate::file_manager::open_folder(dir).map_err(|e| reported(format!("Klasör açılamadı: {e}")))
}

async fn annotated_track(path: PathBuf) -> Result<AnnotatedTrack, String> {
    blocking(move || {
        let decoder = Decoder::open(&path).map_err(reported)?;
        Ok(AnnotatedTrack::from_info(decoder.info()))
    })
    .await
}

/// Arayüzde oluşan hatayı (yakalanmamış istisna vb.) günlüğe yazar.
#[tauri::command]
pub fn log_frontend_error(message: String) {
    diagnostics::error(&format!(
        "arayüz: {}",
        message.chars().take(4000).collect::<String>()
    ));
}

/// Şarkının dosyasını dosya gezgininde seçili gösterir (Steam'deki "yerel dosyalara göz at" gibi).
/// Yalnızca kütüphanedeki ya da bir çalma listesindeki yol açılır: arayüz rastgele bir yolu
/// gezgine açtıramaz.
#[tauri::command]
pub async fn reveal_track(path: String, library: State<'_, LibraryState>) -> Result<(), String> {
    let known = path.clone();
    let allowed = library
        .run(move |service| service.knows_path(&known).map_err(reported))
        .await?;
    if !allowed {
        return Err("Bu şarkı kütüphanede yok.".to_owned());
    }
    blocking(move || {
        let file = PathBuf::from(&path);
        if !file.is_file() {
            return Err(format!(
                "Dosya bulunamadı (taşınmış, silinmiş ya da diski takılı değil): {path}"
            ));
        }
        crate::file_manager::reveal(&file).map_err(|e| reported(format!("Klasör açılamadı: {e}")))
    })
    .await
}

/// Hata günlüğünü dosya gezgininde seçili olarak gösterir (hata kaydına eklemek için).
#[tauri::command]
pub fn open_log() -> Result<(), String> {
    let path = diagnostics::log_path()
        .ok_or_else(|| "Hata günlüğü açılamadı: uygulama veri klasörü bulunamadı.".to_owned())?;
    crate::file_manager::reveal(&path).map_err(|e| format!("Hata günlüğü açılamadı: {e}"))
}

/// Kör dinleme testini kurar: iki dosyanın aynı bölümü belleğe çözülür, hizalanır, ses yüksekliği
/// eşitlenir. Çalan şarkı durur; test bitince kaldığı yerde duraklatılmış açılır.
#[tauri::command]
pub async fn abx_start(
    a: PathBuf,
    b: PathBuf,
    start_secs: f64,
    clip_secs: f64,
    trials: usize,
    player: State<'_, PlayerState>,
) -> Result<AbxStatus, String> {
    let request = AbxRequest {
        a,
        b,
        start_secs,
        clip_secs,
        trials,
    };
    start_abx_on(&player, move || AbxTest::prepare(&request)).await
}

/// [`abx_start`]'ın gövdesi (testler `State` olmadan, hazırlığı verip çağırır).
async fn start_abx_on(
    player: &PlayerState,
    prepare: impl FnOnce() -> Result<crate::audio::abx::PreparedAbx, audio::AudioError> + Send + 'static,
) -> Result<AbxStatus, String> {
    // Hazırlık (iki dosyayı çözme, hizalama) saniyeler sürebilir: oynatıcının kilidi dışında ve
    // ayrı bir iş parçacığında yapılır; görseller ve durum sorguları bu sırada beklemez.
    let prepared = tauri::async_runtime::spawn_blocking(prepare)
        .await
        .map_err(reported)?;
    let installed = player.lock()?.begin_abx_install(prepared);
    match installed {
        Ok(status) => Ok(status),
        Err(failure) => Err(resume_after_failed_test(player, failure).await),
    }
}

/// Kurulamayan kör testten (ses aygıtı açılamadı, hazırlık başarısız) sonra test başlarken çalan
/// şarkıya dönüş: geçiş oynatıcının kilidi **dışında** hazırlanır (dosyayı ve ses aygıtını açmak),
/// kilit altında takılır. Dönen hata kullanıcıya gösterilir (şarkıya da dönülemediyse ikisini söyler).
async fn resume_after_failed_test(
    player: &PlayerState,
    failure: crate::audio::player::SetupFailure,
) -> String {
    let crate::audio::player::SetupFailure { error, resume } = failure;
    let resumed = match resume {
        Some(transition) => {
            match tauri::async_runtime::spawn_blocking(move || Player::prepare(*transition)).await {
                Ok(prepared) => Some(prepared),
                Err(join) => {
                    return reported(format!("{error} (Çalan şarkıya dönülemedi: {join})"))
                }
            }
        }
        None => None,
    };
    match player.lock() {
        Ok(mut player) => reported(player.finish_failed_setup(error, resumed)),
        Err(locked) => locked,
    }
}

/// Testte A, B ya da X'i çalar (aynı konumdan).
#[tauri::command]
pub async fn abx_select(
    choice: AbxChoice,
    player: State<'_, PlayerState>,
) -> Result<AbxStatus, String> {
    Ok(player.lock()?.abx_select(choice))
}

#[tauri::command]
pub async fn abx_pause(player: State<'_, PlayerState>) -> Result<AbxStatus, String> {
    Ok(player.lock()?.abx_pause())
}

/// "X, A'dır" ya da "X, B'dir".
#[tauri::command]
pub async fn abx_answer(
    guess: AbxSource,
    player: State<'_, PlayerState>,
) -> Result<AbxStatus, String> {
    Ok(player.lock()?.abx_answer(guess))
}

#[tauri::command]
pub async fn abx_status(player: State<'_, PlayerState>) -> Result<AbxStatus, String> {
    Ok(player.lock()?.abx_status())
}

/// Testi kapatır.
#[tauri::command]
pub async fn abx_stop(player: State<'_, PlayerState>) -> Result<AbxStatus, String> {
    // Şarkıya dönüş (ses aygıtını açmak) kilit dışında: görsel kareler ve durum sorguları beklemez.
    let transition = player.lock()?.begin_abx_stop();
    if let Some(transition) = transition {
        let prepared = tauri::async_runtime::spawn_blocking(move || Player::prepare(transition))
            .await
            .map_err(reported)?;
        // Açılamazsa (ör. dosya silindi) hata durumu gösterilir; test yine kapanır.
        let _ = player.lock()?.install(prepared);
    }
    Ok(AbxStatus::inactive())
}

/// Kör geçiş testinin sonuç dosyası (kullanıcıya ait küçük verinin klasöründe).
fn crossfade_results(roaming: &RoamingDataDir) -> Result<PathBuf, String> {
    roaming
        .0
        .as_ref()
        .map(|dir| crossfade_pair::results_path(dir))
        .map_err(|e| format!("Kör geçiş testinin sonuçları kaydedilemez: {e}"))
}

/// Kör geçiş testi: çiftte akıllı geçiş planı yapılabilir mi (dinlemeden önce; kayda yazmaz).
#[tauri::command]
pub async fn crossfade_abx_check(
    outgoing: PathBuf,
    incoming: PathBuf,
    kind: ComparisonKind,
    player: State<'_, PlayerState>,
) -> Result<PairCheck, String> {
    let (cache, maps) = player.lock()?.analysis_sources();
    blocking(move || {
        Ok(crossfade_pair::check_pair(
            &outgoing,
            &incoming,
            kind,
            cache.as_deref(),
            maps.as_deref(),
        ))
    })
    .await
}

/// Kör geçiş testinde çifti kurar: iki geçiş (akıllı ve karşısındaki) çizilir, "1" ve "2" diye
/// rastgele dağıtılır. Çalan şarkı durur; test bitince kaldığı yerde duraklatılmış açılır.
/// Planı yapılamayan çift "atlandı" diye kaydedilir ve nedeniyle hata döner.
#[tauri::command]
pub async fn crossfade_abx_start(
    outgoing: PathBuf,
    incoming: PathBuf,
    kind: ComparisonKind,
    player: State<'_, PlayerState>,
    roaming: State<'_, RoamingDataDir>,
) -> Result<CrossfadeAbxStatus, String> {
    let results = crossfade_results(&roaming)?;
    start_crossfade_on(&player, move |cache, maps| {
        crossfade_pair::prepare_pair(&outgoing, &incoming, kind, cache, maps, results)
    })
    .await
}

/// [`crossfade_abx_start`]'ın gövdesi (testler `State` olmadan, hazırlığı verip çağırır).
async fn start_crossfade_on(
    player: &PlayerState,
    prepare: impl FnOnce(
            Option<&AnalysisCache>,
            Option<&MapStore>,
        )
            -> Result<crate::audio::crossfade_abx::PreparedCrossfadeAbx, audio::AudioError>
        + Send
        + 'static,
) -> Result<CrossfadeAbxStatus, String> {
    let ((cache, maps), epoch) = {
        let player = player.lock()?;
        (player.analysis_sources(), player.listening_epoch())
    };
    // Hazırlık (iki şarkıyı çevrimdışı çalma, sonuç dosyasını okuma) saniyeler sürer: oynatıcının
    // kilidi dışında; görseller ve durum sorguları beklemez.
    let prepared =
        tauri::async_runtime::spawn_blocking(move || prepare(cache.as_deref(), maps.as_deref()))
            .await
            .map_err(reported)?
            // Hazırlık başarısızsa hiçbir şey değişmez: süren çift (ya da ABX testi) kurulu kalır,
            // dinleyici başka bir çift seçebilir; şarkı kesilmez.
            .map_err(reported)?;
    let installed = player
        .lock()?
        .begin_crossfade_abx_install_unless_closed(prepared, epoch);
    match installed {
        Ok(status) => Ok(status),
        Err(failure) => Err(resume_after_failed_test(player, failure).await),
    }
}

/// "1"i ya da "2"yi çalar (aynı konumdan).
#[tauri::command]
pub async fn crossfade_abx_select(
    label: PairLabel,
    player: State<'_, PlayerState>,
) -> Result<CrossfadeAbxStatus, String> {
    Ok(player.lock()?.crossfade_abx_select(label))
}

#[tauri::command]
pub async fn crossfade_abx_pause(
    player: State<'_, PlayerState>,
) -> Result<CrossfadeAbxStatus, String> {
    Ok(player.lock()?.crossfade_abx_pause())
}

/// Tercihi kaydeder (bir çiftte bir kez); `familiar`: dinleyici şarkıları tanıyor muydu (isteğe
/// bağlı). Sonuç dosyasına yazmak oynatıcının kilidi dışında.
#[tauri::command]
pub async fn crossfade_abx_answer(
    preference: PairLabel,
    familiar: Option<bool>,
    player: State<'_, PlayerState>,
) -> Result<CrossfadeAbxStatus, String> {
    answer_crossfade_on(&player, preference, familiar).await
}

/// [`crossfade_abx_answer`]'ın gövdesi (testler `State` olmadan çağırır).
async fn answer_crossfade_on(
    player: &PlayerState,
    preference: PairLabel,
    familiar: Option<bool>,
) -> Result<CrossfadeAbxStatus, String> {
    let pending = player
        .lock()?
        .crossfade_abx_begin_answer(preference, familiar);
    let Some(pending) = pending else {
        return Ok(player.lock()?.crossfade_abx_status());
    };
    let written = blocking(move || Ok(pending.write())).await?;
    player
        .lock()?
        .crossfade_abx_finish_answer(written)
        .map_err(reported)
}

#[tauri::command]
pub async fn crossfade_abx_status(
    player: State<'_, PlayerState>,
) -> Result<CrossfadeAbxStatus, String> {
    Ok(player.lock()?.crossfade_abx_status())
}

/// Testi kapatır; şarkı kaldığı yerde duraklatılmış geri gelir.
#[tauri::command]
pub async fn crossfade_abx_stop(
    player: State<'_, PlayerState>,
) -> Result<CrossfadeAbxStatus, String> {
    finish_crossfade_abx_stop(&player).await?;
    Ok(CrossfadeAbxStatus::inactive())
}

/// Kapatma: kilit altında test kapanır, şarkıya dönüş (ses aygıtı) kilit dışında hazırlanır.
async fn finish_crossfade_abx_stop(player: &PlayerState) -> Result<(), String> {
    let transition = player.lock()?.begin_crossfade_abx_stop();
    if let Some(transition) = transition {
        let prepared = tauri::async_runtime::spawn_blocking(move || Player::prepare(transition))
            .await
            .map_err(reported)?;
        // Açılamazsa (ör. dosya silindi) hata durumu gösterilir; test yine kapanır.
        let _ = player.lock()?.install(prepared);
    }
    Ok(())
}

/// Kör geçiş testinin ilerlemesi: her türde kaç çift; özet yalnızca 20 çifte ulaşan türde ve
/// yalnızca test kurulu değilken (sürerken verilmez; arayüz isteyemez).
#[tauri::command]
pub async fn crossfade_abx_overview(
    player: State<'_, PlayerState>,
    roaming: State<'_, RoamingDataDir>,
) -> Result<CrossfadeAbxOverview, String> {
    let results = crossfade_results(&roaming)?;
    overview_on(&player, results).await
}

/// [`crossfade_abx_overview`]'ın gövdesi (testler `State` olmadan çağırır).
async fn overview_on(
    player: &PlayerState,
    results: PathBuf,
) -> Result<CrossfadeAbxOverview, String> {
    // Bilinen küçük yarış (bilerek): `active` kilit altında okunur, dosya kilit dışında. Arada test
    // kapanırsa özet bir sorgu gecikmeyle görünür (zararsız); arada çift kurulursa bu yanıt özeti
    // taşıyabilir, ama özet eşik noktalarında donduğu için (`results::revealed`) yeni çifte dair
    // hiçbir şey söylemez: kurulan çift henüz yanıtlanmamıştır. Dosyayı kilit altında okumak
    // görselleri ve durum sorgularını bekletirdi.
    let active = player.lock()?.crossfade_abx_status().active;
    blocking(move || Ok(crossfade_pair::overview(&results, active))).await
}

/// Konum, durum ve şarkı bilgisi. Arayüz bunu düzenli aralıklarla sorar.
#[tauri::command]
pub async fn playback_status(player: State<'_, PlayerState>) -> Result<PlaybackStatus, String> {
    // Kulaklık takılıp çıkarılınca: yeni aygıtı açmak kilit dışında (görseller beklemez).
    let transition = player.lock()?.begin_device_recovery();
    finish_transition(transition, &player).await
}

#[cfg(test)]
mod tests {
    /// Kapanış adımları iki kez çalışsa da zararsızdır (geri yükleme yeniden başlatması takılıp
    /// program yine de kapanırken ikinci kez çalışabilir).
    #[test]
    fn kapanis_adimlari_iki_kez_calisabilir() {
        let player = PlayerState::default();
        let listening = ListeningState(None);
        let library = LibraryState::new(Err("yok".to_owned()));
        let background = BackgroundState(None);
        let lyrics = LyricsState(None);
        let media = crate::media_keys::MediaKeys::default();
        let inbox = crate::launch::LaunchInbox::default();
        let session = SessionStore::in_memory();
        let early = ExitStates {
            media: &media,
            inbox: &inbox,
            session: &session,
        };
        for _ in 0..2 {
            shutdown_states(&early, &player, &listening, &library, &background, &lyrics);
        }
    }

    /// Kapanan kopya "Birlikte aç" isteği almaz: kapanış adımları gelen kutusunu kapatır, alıcı
    /// biter, ikinci kopyanın isteği alınmaz ("iletilemedi"; istek yeni kopyaya kalır).
    #[test]
    fn kapanis_birlikte_ac_kutusunu_kapatir() {
        use crate::audio::test_util::{join_within, temp_path};
        use crate::launch::{
            forward, spawn_receiver, Forward, LaunchInbox, LaunchNotifier, Mailbox,
        };
        use std::time::Duration;
        let dir = temp_path("kapanis-kutu");
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("a.flac");
        std::fs::write(&song, b"x").unwrap();
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        let step = Duration::from_millis(5);
        let inbox = Arc::new(LaunchInbox::default());
        let receiver =
            spawn_receiver(mailbox.clone(), &inbox, LaunchNotifier::default(), step).unwrap();
        let media = crate::media_keys::MediaKeys::default();
        let session = SessionStore::in_memory();
        shutdown_states(
            &ExitStates {
                media: &media,
                inbox: &inbox,
                session: &session,
            },
            &PlayerState::default(),
            &ListeningState(None),
            &LibraryState::new(Err("yok".to_owned())),
            &BackgroundState(None),
            &LyricsState(None),
        );
        // Gelen kutusu yaşarken de alıcı biter (kapandı).
        join_within(receiver, Duration::from_secs(5));
        assert_eq!(
            forward(
                Some(&mailbox),
                std::slice::from_ref(&song),
                Duration::from_millis(100),
                step
            ),
            Forward::Failed
        );
        assert!(inbox.take().is_empty());
    }

    /// Kaldığı yerden sürdürme: kapanışta çalan şarkının konumu ses durmadan **önce** okunup yazılır
    /// (oynatıcı kapanınca çalan şarkı kalmaz, konum kaybolurdu).
    #[test]
    fn kapanis_calan_sarkinin_konumunu_ses_durmadan_once_yazar() {
        use crate::audio::test_util::{temp_path, write_wav};
        let path = temp_path("kapanis-konum.wav");
        // 30 sn.
        write_wav(&path, 8_000, 1, 240_000, |frame, _| {
            frame as f64 / 240_000.0
        });
        let text = path.to_str().unwrap().to_owned();
        let session = SessionStore::open(&temp_path("oturum.json"));
        session
            .save(crate::session_state::SavedSession {
                paths: vec![text.clone()],
                index: 0,
                original: None,
                positions: None,
                position_secs: 0.0,
            })
            .unwrap();
        let player = PlayerState::default();
        assert!(tauri::async_runtime::block_on(restore_on(&player, path.clone(), 12.0)).unwrap());
        let media = crate::media_keys::MediaKeys::default();
        let inbox = crate::launch::LaunchInbox::default();
        shutdown_states(
            &ExitStates {
                media: &media,
                inbox: &inbox,
                session: &session,
            },
            &player,
            &ListeningState(None),
            &LibraryState::new(Err("yok".to_owned())),
            &BackgroundState(None),
            &LyricsState(None),
        );
        let saved = session.read().expect("oturum kaydı");
        assert_eq!(saved.paths, vec![text]);
        assert!(
            (saved.position_secs - 12.0).abs() < 0.5,
            "kapanışta yazılan konum {}",
            saved.position_secs
        );
        std::fs::remove_file(path).ok();
    }

    /// Geri yüklemeden sonraki yeniden başlatma: yeni kopya aynı programla, "Birlikte aç" dosyaları
    /// çıkarılmış argümanlarla başlar; öteki bayraklar ve dosya olmayan yollar (boşluklu, Unicode)
    /// sırasıyla kalır, program yolu argüman olarak tekrarlanmaz.
    #[test]
    fn yeniden_baslatma_komutu_acilis_dosyalarini_tasimaz() {
        use crate::audio::test_util::temp_path;
        use std::ffi::{OsStr, OsString};
        let dir = temp_path("yeniden-baslat").with_file_name("Müzik klasörü ğüşıöç");
        std::fs::create_dir_all(&dir).unwrap();
        let spaced = dir.join("Şarkı adı boşluklu.flac");
        let unicode = dir.join("çalğı-♫.mp3");
        let note = dir.join("not defteri.txt");
        for file in [&spaced, &unicode, &note] {
            std::fs::write(file, b"x").unwrap();
        }
        let missing = dir.join("yok şarkı.flac");
        let binary = PathBuf::from("/program yolu/Lyraska Çalar.exe");
        let given: Vec<OsString> = vec![
            binary.clone().into_os_string(),
            spaced.clone().into_os_string(),
            "--bayrak".into(),
            unicode.clone().into_os_string(),
            note.clone().into_os_string(),
            "--ayar=değer boşluklu".into(),
            missing.clone().into_os_string(),
        ];
        let command = restart_command(binary.clone(), &given);
        assert_eq!(command.get_program(), binary.as_os_str());
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(
            args,
            vec![
                OsStr::new("--bayrak"),
                note.as_os_str(),
                OsStr::new("--ayar=değer boşluklu"),
                missing.as_os_str(),
            ]
        );
        // Yalnızca program yolu varsa argümansız.
        assert_eq!(
            restart_command(binary.clone(), &given[..1])
                .get_args()
                .count(),
            0
        );
        assert_eq!(restart_command(binary, &[]).get_args().count(), 0);
    }

    /// Üretimde oynatıcı `PlayerState::default()` ile kurulur (lib.rs): planlı geçişte bas takası
    /// (P5) orada da açık olmalı, yalnızca `Player::new`'de değil.
    #[test]
    fn uretimdeki_oynatici_bas_takasi_acik_baslar() {
        let state = PlayerState::default();
        assert!(state.0.lock().unwrap().bass_swap_enabled());
        assert!(Player::default().bass_swap_enabled());
        assert!(Player::new().bass_swap_enabled());
    }

    use super::*;

    #[test]
    fn surum_package_json_ile_ayni() {
        // Sürüm numarası `package.json`'da; Cargo.toml aynı tutulur (CLAUDE.md). Biri unutulursa
        // ekrandaki sürüm ile kurulu farklı olur (DENETIM.md C7).
        let package: serde_json::Value =
            serde_json::from_str(include_str!("../../package.json")).unwrap();
        assert_eq!(
            package["version"].as_str(),
            Some(env!("CARGO_PKG_VERSION")),
            "package.json ile src-tauri/Cargo.toml sürümleri farklı"
        );
    }

    #[test]
    fn surdurme_sarkiyi_duraklatilmis_ve_konumunda_yukler() {
        use crate::audio::test_util::{temp_path, write_wav};
        let path = temp_path("surdurme.wav");
        // 30 sn.
        write_wav(&path, 8_000, 1, 240_000, |frame, _| {
            frame as f64 / 240_000.0
        });
        let player = PlayerState::default();
        assert!(tauri::async_runtime::block_on(restore_on(&player, path.clone(), 12.0)).unwrap());
        let status = player.lock().unwrap().status();
        assert_eq!(status.state, PlaybackState::Paused);
        assert_eq!(status.track.as_ref().map(|t| &t.path), Some(&path));
        assert!(
            (status.position_secs - 12.0).abs() < 0.5,
            "konum {}",
            status.position_secs
        );
        // Çalan şarkı varken ikinci sürdürme dokunmaz.
        assert!(!tauri::async_runtime::block_on(restore_on(&player, path.clone(), 3.0)).unwrap());
        let again = player.lock().unwrap().status();
        assert!((again.position_secs - 12.0).abs() < 0.5);
        player.lock().unwrap().shutdown();
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn surdurme_olmayan_dosyada_hata_verir_oynatici_bos_kalir() {
        let player = PlayerState::default();
        let result =
            tauri::async_runtime::block_on(restore_on(&player, PathBuf::from("/yok/a.flac"), 1.0));
        assert!(result.is_err());
        assert!(!player.lock().unwrap().has_session());
    }

    #[test]
    fn arayuzden_acilamayan_dosya_calan_sarkiyi_susturmaz() {
        // N1 arayüzün yolunda da geçerli: `Player::load` değil, `open_track` kullanılır.
        use crate::audio::test_util::{temp_path, write_wav};
        let calan = temp_path("n1-arayuz-calan.wav");
        write_wav(&calan, 8_000, 1, 16_000, |frame, _| frame as f64 / 16_000.0);
        let bozuk = temp_path("n1-arayuz-bozuk.wav");
        std::fs::write(&bozuk, [0u8; 64]).unwrap();
        let player = PlayerState::default();
        tauri::async_runtime::block_on(open_on(&player, calan.clone())).unwrap();
        player.lock().unwrap().pause();
        let before = player.lock().unwrap().status();

        for path in [PathBuf::from("/olmayan/sarki.flac"), bozuk.clone()] {
            assert!(tauri::async_runtime::block_on(open_on(&player, path)).is_err());
            let after = player.lock().unwrap().status();
            assert_eq!(after.state, before.state);
            assert!(after.error.is_none(), "{:?}", after.error);
            assert_eq!(
                after.track.as_ref().map(|t| &t.path),
                before.track.as_ref().map(|t| &t.path)
            );
        }
        player.lock().unwrap().shutdown();
        std::fs::remove_file(calan).ok();
        std::fs::remove_file(bozuk).ok();
    }

    #[test]
    fn acilis_niyeti_dinleme_gunlugune_islenir() {
        // Arayüzün bildirdiği niyet (Sonraki) ve sıra türü, açılan şarkının kaydına ve bir önceki
        // şarkının bitiş nedenine yansır.
        use crate::audio::test_util::{temp_path, write_wav};
        use crate::library::listening::{EndReason, StartReason};
        let song = |name: &str| {
            let path = temp_path(name);
            write_wav(&path, 8_000, 1, 2_400_000, |frame, _| {
                frame as f64 / 2_400_000.0
            });
            path
        };
        let (a, b) = (song("niyet-a.wav"), song("niyet-b.wav"));
        let (sender, records) = std::sync::mpsc::channel();
        let player = PlayerState::default();
        player.set_listening_sink(sender);
        tauri::async_runtime::block_on(open_on_with(
            &player,
            a.clone(),
            Some(OpenIntent::Pick),
            Some(ListenSource::Shuffled),
            false,
        ))
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while player.lock().unwrap().status().position_secs < 1.0 {
            assert!(std::time::Instant::now() < deadline, "şarkı ilerlemedi");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        tauri::async_runtime::block_on(open_on_with(
            &player,
            b.clone(),
            Some(OpenIntent::Next),
            None,
            // DJ setinin şarkısına "Sonraki"yle geçildi: bayrak komuttan dinleme kaydına ulaşır.
            true,
        ))
        .unwrap();
        while player.lock().unwrap().status().position_secs < 1.0 {
            assert!(
                std::time::Instant::now() < deadline,
                "ikinci şarkı ilerlemedi"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        stop_on_exit(&player);
        let records: Vec<_> = records.try_iter().collect();
        assert_eq!(records.len(), 2, "{records:?}");
        assert_eq!(records[0].end, EndReason::Skipped);
        assert_eq!(records[0].start, StartReason::Picked);
        assert_eq!(records[0].source, Some(ListenSource::Shuffled));
        assert_eq!(records[1].start, StartReason::AutoDj);
        assert_eq!(
            records[1].source,
            Some(ListenSource::Shuffled),
            "sıra türü sürer"
        );
        std::fs::remove_file(a).ok();
        std::fs::remove_file(b).ok();
    }

    #[test]
    fn surum_cargo_toml_ile_ayni() {
        assert_eq!(AppInfo::current().version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn arayuze_camel_case_gonderilir() {
        let json = serde_json::to_value(AppInfo::current()).unwrap();
        assert!(json.get("audioEngine").is_some());
        assert!(json.get("supportedExtensions").is_some());
        assert!(json.get("audio_engine").is_none());
    }

    #[test]
    fn ekolayzer_arayuz_bicimine_uyar() {
        let json = serde_json::to_value(EqState::new(EqSettings::default(), 0.0, None)).unwrap();
        for key in [
            "enabled",
            "gainsDb",
            "bandsHz",
            "maxGainDb",
            "preampDb",
            "curveHz",
            "curveDb",
        ] {
            assert!(json.get(key).is_some(), "{key} eksik");
        }
        // Arayüzden gelen ayar biçimi.
        let settings: EqSettings = serde_json::from_value(
            serde_json::json!({"enabled": false, "gainsDb": [1,0,0,0,0,0,0,0,0,0]}),
        )
        .unwrap();
        assert!(!settings.enabled);
        assert_eq!(settings.gains_db[0], 1.0);
    }

    #[test]
    fn guvenli_mod_bellekte_acilir_kayitli_ayar_degismez() {
        let store = SettingsStore::in_memory();
        let player = PlayerState::default();
        restore_settings(&player, &store);
        assert!(!player.lock().unwrap().visual_safe());
        force_visual_safe(&player);
        assert!(player.lock().unwrap().visual_safe());
        assert!(!store.get().visual_safe, "diske yazılmaz");
    }

    #[test]
    fn kayitli_ayarlar_oynaticiya_uygulanir() {
        let store = SettingsStore::in_memory();
        let profile = HeadphoneProfile::parse(
            "Preamp: -3 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\n",
            "Deneme",
        )
        .unwrap();
        store
            .update(|s| {
                s.equalizer.gains_db[4] = 7.0;
                s.visual_safe = true;
                s.audio_delay_ms = 180;
                s.headphone = HeadphoneSettings {
                    enabled: true,
                    profile: Some(profile.clone()),
                };
            })
            .unwrap();
        let player = PlayerState::default();
        restore_settings(&player, &store);
        let restored = player.lock().unwrap();
        assert_eq!(restored.equalizer().gains_db[4], 7.0);
        assert!(restored.headphone().enabled);
        assert!(restored.visual_safe());
        assert_eq!(restored.audio_delay_ms(), 180);
        assert_eq!(restored.headphone().profile.unwrap().name, "Deneme");
    }

    #[test]
    fn eski_ayar_dosyasi_kulaklik_ayari_olmadan_okunur() {
        let settings: crate::settings::Settings = serde_json::from_str(
            r#"{"equalizer":{"enabled":true,"gainsDb":[0,0,0,0,0,0,0,0,0,0]}}"#,
        )
        .unwrap();
        assert_eq!(settings.headphone, HeadphoneSettings::default());
        assert!(!settings.visual_safe);
        assert_eq!(settings.audio_delay_ms, 0);
    }

    #[test]
    fn oynatici_durumu_arayuz_bicimine_uyar() {
        let json = serde_json::to_value({
            let mut player = Player::new();
            player.status()
        })
        .unwrap();
        assert_eq!(json["state"], "idle");
        assert_eq!(json["positionSecs"], 0.0);
        assert!(json.get("underruns").is_some());
    }

    /// Kör geçiş testinin arayüze giden durumu çiftin hangi etiketinin akıllı olduğunu, tohumu,
    /// planı ya da düzey farkını taşımaz (körlük; alan eklenirse bu test düşer).
    #[test]
    fn kor_gecis_durumu_ipucu_tasimaz() {
        let (request, dir) =
            crate::audio::crossfade_abx::tests::request("komut-kor-gecis-kor", 60.0);
        let prepared = crate::audio::crossfade_abx::CrossfadeAbx::prepare(&request).unwrap();
        let player = PlayerState::default();
        let status = player
            .lock()
            .unwrap()
            .crossfade_abx_install(Ok(prepared))
            .unwrap();
        let json = serde_json::to_value(&status).unwrap();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "active",
                "answered",
                "clipSecs",
                "incomingName",
                "kind",
                "midSecs",
                "notice",
                "outgoingName",
                "playing",
                "positionSecs",
                "recordedPairs",
                "revealPairs",
                "sampleRate",
            ]
        );
        // Türün adı ("smartVsFlat") karşılaştırmanın kendisidir, etiketi söylemez; geri kalanda
        // hiçbir değer ipucu taşımaz.
        let mut rest = json.clone();
        rest.as_object_mut().unwrap().remove("kind");
        let text = rest.to_string().to_lowercase();
        for hint in ["smart", "seed", "akıllı", "baseline", "level"] {
            assert!(!text.contains(hint), "{hint}: {text}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// Yanıt komutu tercihi sonuç dosyasına yazar (kilit dışında), ikinci yanıtı yok sayar.
    #[test]
    fn kor_gecis_yaniti_komutla_kaydedilir() {
        use crate::audio::crossfade_abx::{results, CrossfadeAbx};
        let (request, dir) =
            crate::audio::crossfade_abx::tests::request("komut-kor-gecis-yanit", 60.0);
        let player = PlayerState::default();
        // Test yokken yanıt yok sayılır.
        let idle =
            tauri::async_runtime::block_on(answer_crossfade_on(&player, PairLabel::One, None))
                .unwrap();
        assert!(!idle.active);
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        player
            .lock()
            .unwrap()
            .crossfade_abx_install(Ok(prepared))
            .unwrap();
        let status = tauri::async_runtime::block_on(answer_crossfade_on(
            &player,
            PairLabel::Two,
            Some(false),
        ))
        .unwrap();
        assert!(status.answered);
        assert_eq!(status.recorded_pairs, 1);
        let again =
            tauri::async_runtime::block_on(answer_crossfade_on(&player, PairLabel::One, None))
                .unwrap();
        assert_eq!(again.recorded_pairs, 1);
        let file = results::read(&request.results_path).unwrap();
        assert_eq!(file.trials.len(), 1);
        assert_eq!(file.trials[0].preference, PairLabel::Two);
        assert_eq!(file.trials[0].familiar, Some(false));
        std::fs::remove_dir_all(dir).ok();
    }

    /// Hazırlık sürerken test kapatılırsa (şarkı geri geldi) bitmiş hazırlık çifti kurmaz.
    #[test]
    fn kor_gecis_hazirlik_surerken_kapatilirsa_cift_kurulmaz() {
        use crate::audio::crossfade_abx::CrossfadeAbx;
        let (request, dir) =
            crate::audio::crossfade_abx::tests::request("komut-kor-gecis-iptal", 60.0);
        let player = PlayerState::default();
        let epoch = player.lock().unwrap().listening_epoch();
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        // "Testi bitir" hazırlık sürerken.
        tauri::async_runtime::block_on(finish_crossfade_abx_stop(&player)).unwrap();
        let error = player
            .lock()
            .unwrap()
            .crossfade_abx_install_unless_closed(prepared, epoch)
            .unwrap_err();
        assert!(error.to_string().contains("kapatıldı"), "{error}");
        assert!(!player.lock().unwrap().crossfade_abx_status().active);
        // Kapatma olmadıysa kurulur.
        let epoch = player.lock().unwrap().listening_epoch();
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        let status = player
            .lock()
            .unwrap()
            .crossfade_abx_install_unless_closed(prepared, epoch)
            .unwrap();
        assert!(status.active);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Kör testlerin (ABX ve kör geçiş) aygıt hatası denemesi: şarkı çalarken test kurulur, testin
    /// ses aygıtı açılamaz. `resume_ok`: şarkının dosyası yerinde mi (değilse dönüş de başarısız).
    /// Dönen: komutun hatası, şarkının akışı yeniden açılırken oynatıcı kilidi boş muydu, oynatıcı.
    fn kor_test_aygit_hatasi(
        name: &str,
        abx: bool,
        resume_ok: bool,
    ) -> (String, Option<bool>, std::sync::Arc<PlayerState>, PathBuf) {
        use crate::audio::abx::AbxRequest;
        use crate::audio::crossfade_abx::CrossfadeAbx;
        use crate::audio::output::simulated;
        let (request, dir) = crate::audio::crossfade_abx::tests::request(name, 60.0);
        // Çalan şarkı: çiftin gelen şarkısının kopyası (silinebilsin).
        let song = dir.join("calan.wav");
        std::fs::copy(&request.incoming.path, &song).unwrap();
        let player = std::sync::Arc::new(PlayerState::default());
        player.lock().unwrap().load(&song, true).unwrap();
        let started = std::time::Instant::now();
        while player.lock().unwrap().status().position_secs < 0.2 {
            assert!(started.elapsed() < std::time::Duration::from_secs(30));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if !resume_ok {
            std::fs::remove_file(&song).unwrap();
        }
        // Şarkının akışı yeniden açılırken (dönüş) oynatıcının kilidi tutuluyor mu?
        let (sender, receiver) = std::sync::mpsc::channel();
        let probe = std::sync::Arc::clone(&player);
        simulated::on_stream_open(&song, move || {
            sender.send(probe.0.try_lock().is_ok()).ok();
        });
        // Testin ses aygıtı (bu iş parçacığında, kilit altında açılır) açılamaz.
        simulated::fail_next_open();
        let error = if abx {
            let same = request.outgoing.path.clone();
            let abx_request = AbxRequest {
                a: same.clone(),
                b: same,
                start_secs: 0.0,
                clip_secs: 3.0,
                trials: 8,
            };
            tauri::async_runtime::block_on(start_abx_on(&player, move || {
                AbxTest::prepare(&abx_request)
            }))
            .map(|_| ())
        } else {
            tauri::async_runtime::block_on(start_crossfade_on(&player, move |_, _| {
                CrossfadeAbx::prepare(&request)
            }))
            .map(|_| ())
        }
        .unwrap_err();
        // Dosya silindiyse akış hiç açılmaz (kanca çalmaz): 30 sn boşuna beklenmez. Hata dönmüş
        // olduğundan dönüş denemesi bitmiştir; kanca çalmışsa şimdi kuyrukta olur.
        let lock_free = if resume_ok {
            receiver
                .recv_timeout(std::time::Duration::from_secs(30))
                .ok()
        } else {
            receiver.try_recv().ok()
        };
        (error, lock_free, player, dir)
    }

    /// Kör test kurulurken ses aygıtı açılamazsa test kapanır ve çalan şarkıya dönüş (dosyayı ve
    /// ses aygıtını açmak) oynatıcının kilidi dışında hazırlanır: komutlar ve görseller beklemez.
    #[test]
    fn kor_test_aygiti_acilamazsa_sarkiya_donus_kilit_disinda() {
        for abx in [true, false] {
            let name = if abx {
                "komut-kor-aygit-abx"
            } else {
                "komut-kor-aygit-gecis"
            };
            let (error, lock_free, player, dir) = kor_test_aygit_hatasi(name, abx, true);
            assert!(error.contains("sanal aygıt açılamadı"), "{error}");
            assert_eq!(lock_free, Some(true), "{name}: dönüş kilit altında yapıldı");
            let mut player = player.lock().unwrap();
            assert!(!player.abx_status().active && !player.crossfade_abx_status().active);
            // Şarkı kaldığı yerde, duraklatılmış.
            let status = player.status();
            assert_eq!(status.state, PlaybackState::Paused, "{name}");
            assert_eq!(
                status.track.map(|t| t.path),
                Some(dir.join("calan.wav")),
                "{name}"
            );
            assert!(status.position_secs > 0.1, "{}", status.position_secs);
            drop(player);
            std::fs::remove_dir_all(dir).ok();
        }
    }

    /// Şarkıya da dönülemezse (dosya silindi) hata ikisini birden söyler, oynatıcı hata
    /// durumunda kalır, test kurulu kalmaz.
    #[test]
    fn kor_test_aygiti_acilamaz_sarkiya_da_donulemezse_anlasilir_hata() {
        for abx in [true, false] {
            let name = if abx {
                "komut-kor-donulemez-abx"
            } else {
                "komut-kor-donulemez-gecis"
            };
            let (error, lock_free, player, dir) = kor_test_aygit_hatasi(name, abx, false);
            assert_eq!(lock_free, None, "{name}: silinen şarkının akışı açılmamalı");
            assert!(error.contains("sanal aygıt açılamadı"), "{error}");
            assert!(error.contains("Çalan şarkıya da dönülemedi"), "{error}");
            let mut player = player.lock().unwrap();
            assert!(!player.abx_status().active && !player.crossfade_abx_status().active);
            assert_eq!(player.status().state, PlaybackState::Error, "{name}");
            drop(player);
            std::fs::remove_dir_all(dir).ok();
        }
    }

    /// Yeni çiftin hazırlığı başarısızsa süren çift kurulu kalır (şarkı kesilmez, ABX kapanmaz).
    #[test]
    fn kor_gecis_hazirlik_basarisizsa_suren_cift_kalir() {
        use crate::audio::crossfade_abx::CrossfadeAbx;
        let (request, dir) =
            crate::audio::crossfade_abx::tests::request("komut-kor-gecis-basarisiz", 60.0);
        let player = PlayerState::default();
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        player
            .lock()
            .unwrap()
            .crossfade_abx_install(Ok(prepared))
            .unwrap();
        let error = tauri::async_runtime::block_on(start_crossfade_on(&player, |cache, _| {
            assert!(cache.is_none());
            Err(audio::AudioError::CrossfadeAbx(
                "plan yapılamadı".to_owned(),
            ))
        }))
        .unwrap_err();
        assert!(error.contains("plan yapılamadı"), "{error}");
        let status = player.lock().unwrap().crossfade_abx_status();
        assert!(status.active && status.outgoing_name == "giden.wav");
        std::fs::remove_dir_all(dir).ok();
    }

    /// Yirminci çift yanıtlansa da test sürerken sonuç arayüze gitmez (her yanıtta değişen sayı
    /// akıllının etiketini söylerdi); test kapanınca görünür.
    #[test]
    fn kor_gecis_sonucu_test_surerken_gosterilmez() {
        use crate::audio::crossfade_abx::results;
        use crate::audio::crossfade_abx::CrossfadeAbx;
        let (request, dir) =
            crate::audio::crossfade_abx::tests::request("komut-kor-gecis-sonuc", 60.0);
        // Dosyada aynı türde 19 farklı çift.
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        let player = PlayerState::default();
        player
            .lock()
            .unwrap()
            .crossfade_abx_install(Ok(prepared))
            .unwrap();
        tauri::async_runtime::block_on(answer_crossfade_on(&player, PairLabel::One, None)).unwrap();
        let mut file = results::read(&request.results_path).unwrap();
        let first = file.trials[0].clone();
        file.trials = (0..19)
            .map(|i| results::PairRecord {
                incoming: PathBuf::from(format!("/m/gelen-{i}.flac")),
                ..first.clone()
            })
            .collect();
        crate::atomic_file::write(&request.results_path, &serde_json::to_vec(&file).unwrap())
            .unwrap();
        let prepared = CrossfadeAbx::prepare(&request).unwrap();
        player
            .lock()
            .unwrap()
            .crossfade_abx_install(Ok(prepared))
            .unwrap();
        let status =
            tauri::async_runtime::block_on(answer_crossfade_on(&player, PairLabel::Two, None))
                .unwrap();
        assert_eq!(status.recorded_pairs, 20);
        let json = serde_json::to_value(&status).unwrap();
        assert!(json.get("summary").is_none(), "{json}");
        let path = request.results_path.clone();
        let during = tauri::async_runtime::block_on(overview_on(&player, path.clone())).unwrap();
        assert!(during.summary.is_none() && during.summary_held);
        tauri::async_runtime::block_on(finish_crossfade_abx_stop(&player)).unwrap();
        let after = tauri::async_runtime::block_on(overview_on(&player, path)).unwrap();
        assert!(!after.summary_held);
        assert_eq!(after.summary.unwrap().kinds[0].pairs, 20);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn kor_gecis_sonuc_klasoru_yoksa_anlasilir_hata() {
        let missing = RoamingDataDir(Err("veri klasörü bulunamadı".to_owned()));
        let error = crossfade_results(&missing).unwrap_err();
        assert!(error.contains("sonuçları kaydedilemez"), "{error}");
        let dir = RoamingDataDir(Ok(PathBuf::from("/veri")));
        assert_eq!(
            crossfade_results(&dir).unwrap(),
            PathBuf::from("/veri").join(crate::audio::crossfade_abx::RESULTS_FILE_NAME)
        );
    }

    /// Dinleme günlüğü kapanışta beklemeden diske iner: oynatıcı önce kapanır (son dinlemeyi kanala
    /// bırakır, göndericiyi bırakır), yazıcı ondan **sonra** kuyruğu boşaltır. Sıra ters olsaydı
    /// yazıcı açık göndericiyi süre sınırı kadar (3 sn) bekler, son dinleme kapanış bittiğinde henüz
    /// yazılmamış olurdu (yeniden başlatmada kaybolabilirdi).
    #[test]
    fn kapanis_son_dinlemeyi_beklemeden_diske_yazar() {
        use crate::audio::test_util::{temp_path, write_wav};
        use crate::library::Library;
        let dir = temp_path("kapanis-dinleme");
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("library.sqlite3");
        let service = LibraryService::new(Library::open(&db).unwrap());
        let player = PlayerState::default();
        let listening = ListeningState::connect(&player, Some(&service));
        let song = dir.join("uzun.wav");
        // 300 sn: test sürerken bitmez.
        write_wav(&song, 8_000, 1, 2_400_000, |frame, _| {
            (frame % 100) as f64 / 200.0
        });
        player.0.lock().unwrap().load(&song, true).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while player.0.lock().unwrap().status().position_secs < 2.0 {
            assert!(std::time::Instant::now() < deadline, "şarkı çalmadı");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let media = crate::media_keys::MediaKeys::default();
        let inbox = crate::launch::LaunchInbox::default();
        let session = SessionStore::in_memory();
        let started = std::time::Instant::now();
        shutdown_states(
            &ExitStates {
                media: &media,
                inbox: &inbox,
                session: &session,
            },
            &player,
            &listening,
            &LibraryState::new(Err("yok".to_owned())),
            &BackgroundState(None),
            &LyricsState(None),
        );
        let took = started.elapsed();
        assert!(
            took < std::time::Duration::from_millis(1_500),
            "kapanış {took:?} sürdü: yazıcı açık göndericiyi bekledi"
        );
        // Kapanış döndüğünde kayıt dosyadadır (yeni bağlantıyla okunur).
        assert_eq!(Library::open(&db).unwrap().listening_count().unwrap(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Geri yüklemeden sonraki açılışta dinleme günlüğü yeniden kurulur: geri yüklenen veritabanına
    /// yeni dinleme yazılır, geri yüklenen geçmiş de kalır.
    #[test]
    fn geri_yuklemeden_sonra_yeni_dinleme_diske_yazilir() {
        use crate::audio::test_util::{temp_path, write_wav};
        use crate::data_dirs::DataDirs;
        use crate::library::listening::{EndReason, StartReason};
        use crate::library::Library;
        let make = |name: &str| {
            let root = temp_path(name);
            let dirs = DataDirs {
                roaming: root.join("roaming"),
                big: root.join("big"),
            };
            std::fs::create_dir_all(&dirs.roaming).unwrap();
            std::fs::create_dir_all(&dirs.big).unwrap();
            dirs
        };
        let db = |dirs: &DataDirs| dirs.big.join("library.sqlite3");
        // Yedeği alınan bilgisayar: iki eski dinleme.
        let source = make("geri-dinleme-kaynak");
        let old = LibraryService::new(Library::open(&db(&source)).unwrap());
        for path in ["/m/a.flac", "/m/b.flac"] {
            old.record_play(&PlayRecord {
                path: path.to_owned(),
                prev_path: None,
                started_at: 1_700_000_000,
                duration_ms: Some(200_000),
                heard_ms: 100_000,
                end: EndReason::Completed,
                start: StartReason::Picked,
                source: None,
                sought: false,
                feedback: None,
            })
            .unwrap();
        }
        let file = source.big.join("yedek.lyraska-yedek");
        crate::backup::create(&file, &source, &old.export_user_data().unwrap()).unwrap();
        drop(old);
        // Geri yüklenen bilgisayar: kendi geçmişi yok; yedek bekletilir, açılışta uygulanır.
        let target = make("geri-dinleme-hedef");
        drop(Library::open(&db(&target)).unwrap());
        crate::backup::stage(&file, &target.big).unwrap();
        assert!(crate::backup::apply_pending(&target).unwrap().ok);
        // Açılışın geri kalanı (`lib.rs`): kütüphane, dinleme günlüğü, oynatıcı.
        let service = LibraryService::new(Library::open(&db(&target)).unwrap());
        assert_eq!(service.listening_count().unwrap(), 2);
        let player = PlayerState::default();
        let listening = ListeningState::connect(&player, Some(&service));
        let song = target.big.join("yeni.wav");
        write_wav(&song, 8_000, 1, 2_400_000, |frame, _| {
            (frame % 100) as f64 / 200.0
        });
        player.0.lock().unwrap().load(&song, true).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while player.0.lock().unwrap().status().position_secs < 2.0 {
            assert!(std::time::Instant::now() < deadline, "şarkı çalmadı");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        stop_on_exit(&player);
        listening.finish();
        drop(service);
        assert_eq!(
            Library::open(&db(&target))
                .unwrap()
                .listening_count()
                .unwrap(),
            3,
            "geri yüklemeden sonraki dinleme diske yazılmadı"
        );
        for dirs in [source, target] {
            if let Some(root) = dirs.big.parent() {
                std::fs::remove_dir_all(root).ok();
            }
        }
    }

    /// Geri yüklemenin kapanış adımları takılırsa (kilitli veritabanı, ses aygıtı) sınırlı beklenir:
    /// süre dolunca "bitmedi" döner, arayüz sonsuza dek beklemez. Biten iş "bitti" döner.
    #[test]
    fn kapanis_takilirsa_sinirli_beklenir() {
        use crate::audio::test_util::join_within;
        use std::time::Duration;
        assert_eq!(finish_within(Duration::from_secs(5), || {}), Ok(true));
        let (_hold, stuck) = std::sync::mpsc::channel::<()>();
        let waiting = std::thread::spawn(move || {
            // Takılan adım: hiç gelmeyecek bir şeyi bekler.
            finish_within(Duration::from_millis(50), move || {
                let _ = stuck.recv();
            })
        });
        assert_eq!(join_within(waiting, Duration::from_secs(5)), Ok(false));
    }

    /// Geri yüklemeden sonraki yeniden başlatma gerçekten yeni kopyayı başlatır: aynı program,
    /// "Birlikte aç" dosyası olmadan, öteki argümanlar aynen; program bulunamazsa hata.
    #[cfg(unix)]
    #[test]
    fn yeniden_baslatma_yeni_kopyayi_dosyasiz_baslatir() {
        use crate::audio::test_util::temp_path;
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_path("yeniden-baslat-calistir");
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("çalan şarkı.flac");
        std::fs::write(&song, b"x").unwrap();
        let out = dir.join("argumanlar.txt");
        let program = dir.join("lyraska-deneme");
        std::fs::write(
            &program,
            format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", out.display()),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let args: Vec<std::ffi::OsString> = vec![
            program.clone().into_os_string(),
            song.clone().into_os_string(),
            "--bayrak".into(),
        ];
        let status = spawn_restart(Ok(program.clone()), &args)
            .unwrap()
            .wait()
            .unwrap();
        assert!(status.success());
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "--bayrak\n");
        assert!(spawn_restart(Err(std::io::Error::other("program yok")), &args).is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
