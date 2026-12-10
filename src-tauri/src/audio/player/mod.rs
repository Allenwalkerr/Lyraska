//! Oynatıcı: çözme ve çıkış iş parçacıklarını yönetir, arayüzden gelen
//! komutları (aç, çal, duraklat, durdur) karşılar.
//!
//! Her açılan şarkı için bir "oturum" kurulur:
//!
//! ```text
//! çözme iş parçacığı ──► halka tampon (2 sn, f64) ──► çıkış iş parçacığı (WASAPI)
//!          ├──────────── SharedState (atomik işaretler) ───────────┘
//!          └──► dalga biçimi dokunuşu (44,1 kHz kopya) ◄── komut iş parçacığı (görseller)
//! ```
//!
//! İş parçacıkları birbirleriyle yalnızca kilitsiz halka tampon ve atomik
//! değişkenler üzerinden konuşur; gerçek zamanlı çıkış hiçbir zaman beklemez.
//!
//! Bu dosyada oynatıcının genel yüzü ([`Player`], durum özeti) durur; işler sorumluluğa göre
//! alt modüllerdedir:
//!
//! - `session`: oturum, iş parçacıkları, halka tampon, paylaşılan durum
//! - `decode_thread`: çözme iş parçacığı (halka tamponu doldurur)
//! - `listening`: dinleme günlüğünün çalma tarafı (geçişleri ve boşluksuz geçişleri izler, biten dinlemeyi kanala bırakır)
//! - `next_track`: boşluksuz geçiş (sıradaki şarkı)
//! - `auto_advance`: boşluksuz olmayan şarkı sonunda çekirdeğin sıradakini arayüzsüz açması
//! - `planned_blend`: planlı geçiş (giden şarkıdan çıkış noktası, gelende giriş noktası ve hız)
//! - `transition`: oturum geçişi (aç, sar, durdur, aygıt değişimi; kilit dışında hazırlık)
//! - `normalization`: ses yüksekliği eşitlemesi (−14 LUFS) ve taşma boşluğu
//! - `bit_perfect`: özel mod kararı, sinyal yolu, çalma seçenekleri
//! - `controls`: ekolayzer, kulaklık düzeltmesi, parametrik EQ, crossfeed
//! - `track_analysis`: çalan ve sıradaki şarkının analizi
//! - `song_maps`: şarkı haritası dışa/içe aktarma
//! - `visuals`: görsel verisi, dalga biçimi, ince spektrum
//! - `blind_test`: kör dinleme testi (ABX) sırasında şarkının durması ve geri gelmesi
//! - `offline`: çevrimdışı çalma (ölçüm araçları: çözme ve ses çıkışının işleyicisi, aygıtsız)

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::Serialize;

use super::abx::AbxTest;
use super::crossfade::CrossfadeControl;
use super::crossfade_abx::CrossfadeAbx;
use super::crossfeed::{CrossfeedControl, CrossfeedSettings};
use super::decode::{Decoder, TrackInfo};
use super::eq::EqControl;
use super::normalize::LoudnessControl;
use super::peq::{HeadphoneSettings, ParametricSettings, PeqControl};
use super::AudioError;
use crate::analysis::spectrogram::BANDS;
use crate::library::listening::EndReason;

mod auto_advance;
mod bit_perfect;
mod blind_test;
mod controls;
mod crossfade_blind;
mod decode_thread;
mod listening;
mod next_track;
mod normalization;
pub mod offline;
mod planned_blend;
mod session;
mod song_maps;
mod track_analysis;
mod transition;
mod visuals;

pub use auto_advance::{advance_ended, Advance};
pub use blind_test::SetupFailure;
use session::Session;
pub use session::SharedState;
pub(crate) use session::{wait_for_fade_out, wait_for_prefill, FADE_OUT_TIMEOUT};
pub use track_analysis::DrumRefresh;
use track_analysis::{Analysis, AnalysisContext};
use transition::PendingTransition;
pub use transition::{Prepared, Transition};
pub use visuals::{StructureNow, VisualData};

/// Oynatıcının durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum PlaybackState {
    /// Şarkı açılmadı.
    Idle,
    Playing,
    Paused,
    /// Şarkı sonuna kadar çaldı.
    Ended,
    Error,
}

/// Arayüzün düzenli aralıklarla sorguladığı durum özeti.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PlaybackStatus {
    pub state: PlaybackState,
    pub track: Option<TrackInfo>,
    pub position_secs: f64,
    /// Konumun ses çıkışında ölçüldüğü an (Unix zamanı, milisaniye; bilinmiyorsa `None`). Arayüz
    /// saatini bu ana bağlar (sorgunun gidiş-dönüşünden ve ses aygıtının döneminden bağımsız).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub position_at_ms: Option<f64>,
    /// Durumun okunduğu an (Unix zamanı, milisaniye). Arayüz iki saatin farkını sorgunun gidiş-dönüşüyle
    /// sınırlayıp tahmin eder (duvar saati kayar, arayüzün saati kaymaz): `position_at_ms` ona göre çevrilir.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub read_at_ms: Option<f64>,
    #[cfg_attr(test, ts(type = "number"))]
    pub underruns: u64,
    pub error: Option<String>,
    /// Şarkının temposu (BPM); analiz bitene kadar ya da belirgin ritim yoksa `None`.
    pub bpm: Option<f64>,
    /// Sesin aygıta giden yolu; şarkı açık değilse `None`.
    pub output: Option<SignalPath>,
    /// Çekirdeğin şimdiye dek kendiliğinden (boşluksuz) geçtiği şarkı sayısı; yalnızca artar.
    /// Aynı şarkı art arda çalınınca yol değişmez: arayüz geçişi buradan anlar. Arayüzde seçimlik
    /// (eski çekirdek göndermez).
    #[cfg_attr(test, ts(optional, type = "number"))]
    pub gapless_count: u64,
    /// Oturum numarası: her açma, sarma ve aygıt değişiminde artar. Arayüz kendi açtığı şarkının
    /// yerini alan eski oturumun geçişlerini buradan ayırır. Arayüzde seçimlik.
    #[cfg_attr(test, ts(optional, type = "number"))]
    pub session_seq: u64,
    /// Çalan şarkının ritmi analizden sonra kaç kez yenilendi (ritim modeli gelince artar): arayüz
    /// şarkı haritasını buna bakarak yeniden ister. Arayüzde seçimlik.
    #[cfg_attr(test, ts(optional, type = "number"))]
    pub rhythm_revision: u64,
    /// Çözme iş parçacığının sıradaki olarak aldığı ama henüz duyulmayan şarkı (boşluksuz geçişte
    /// çekirdek sıradakini çalan şarkı bitmeden önce alır; planlı geçişte çok daha erken). O şarkı
    /// akışta zaten vardır: arayüz çalma sırasına eklemeyi onun arkasına yapar, yoksa sıra çekirdekle
    /// ayrılır. Duyulunca ya da çalma başka şarkıya geçince `None`. Arayüzde seçimlik.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub taken_next: Option<PathBuf>,
}

/// Çalan şarkının yan işsiz özeti ([`Player::now_playing_snapshot`]).
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub state: PlaybackState,
    pub track: Option<TrackInfo>,
    pub position_secs: f64,
}

/// Sesin şarkıdan hoparlöre giden yolu (profesyonel çalarlardaki "sinyal yolu").
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SignalPath {
    /// Aygıtın adı (ör. "Hoparlörler (Realtek(R) Audio)"); bilinmiyorsa boş.
    pub device_name: String,
    /// Aygıta giden örnekleme hızı ve kanal sayısı.
    pub sample_rate: u32,
    pub channels: usize,
    /// Şarkı aygıtın hızına Lyraska'nın yüksek kaliteli dönüştürücüsüyle çevriliyor mu?
    pub resampled: bool,
    /// Ses yüksekliği eşitlemesinin uyguladığı kazanç (dB); eşitleme kapalıysa ya da
    /// şarkı henüz ölçülmediyse `None`.
    pub normalization_db: Option<f64>,
    /// Bit-perfect: aygıt özel modda, şarkının örnekleri değişmeden gidiyor.
    pub bit_perfect: bool,
    /// Özel modda aygıta giden örneğin anlamlı bit sayısı (16, 24, 32).
    pub bit_depth: Option<u16>,
    /// Bit-perfect istendiği hâlde açılamadıysa nedeni (ses normal yoldan çalar).
    pub notice: Option<String>,
}

/// Arayüzün kullandığı oynatıcı. Tauri tarafında bir `Mutex` içinde tutulur.
#[derive(Default)]
pub struct Player {
    session: Option<Session>,
    /// Çalan şarkının spektrumu. Sarma ve durdurmada (aynı şarkı) korunur.
    analysis: Option<Analysis>,
    /// Boşluksuz geçiş için sıradaki şarkı ve önceden başlatılan analizi.
    next_path: Option<PathBuf>,
    next_analysis: Option<Analysis>,
    /// Analizi oynatıcı kilidi dışında başlatılan, henüz yerleşmemiş sıradaki şarkı ([`Player::begin_next`]): aynı
    /// şarkıyı yeniden bildirmek ikinci kopya başlatmasın.
    next_pending: Option<PathBuf>,
    /// Boşluksuz geçişle çalmaya başlayan, analizi kilit dışında başlatılacak (`adopt_job`) ya da başlatılmış ama
    /// henüz yerleşmemiş şarkı ([`Player::adopt_analysis`]): sonraki kareler ikinci kopya başlatmasın.
    adopt_pending: Option<PathBuf>,
    adopt_job: Option<next_track::NextAnalysisJob>,
    /// Biten oturumun izlenmesi: çekirdek sıradakini arayüzsüz açar (`auto_advance`).
    advance_watch: Option<auto_advance::AdvanceWatch>,
    /// Program kapanıyor: çekirdek artık kendiliğinden şarkı açmaz.
    shut_down: bool,
    /// Kapanan oturumlarda duyulan boşluksuz geçişler ([`PlaybackStatus::gapless_count`]).
    gapless_base: u64,
    /// Son açma girişimi başarısız olduysa nedeni.
    last_error: Option<String>,
    /// Ekolayzer ayarları; bütün oturumların ses çıkışı buradan okur.
    eq: Arc<EqControl>,
    /// Kulaklık düzeltmesi: ses çıkışının okuduğu kanal ve son ayar.
    headphone_control: Arc<PeqControl>,
    /// Elle parametrik ekolayzer: ses çıkışının okuduğu kanal, son ayar ve karşılaştırma.
    parametric_control: Arc<PeqControl>,
    parametric: ParametricSettings,
    parametric_compare: bool,
    /// Parametrik ekolayzerin yükseltmesinin ve telafisinin hesaplandığı hız (aygıtın hızı).
    parametric_applied_rate: f64,
    /// Crossfeed: ses çıkışının okuduğu kanal ve son ayar.
    crossfeed_control: Arc<CrossfeedControl>,
    crossfeed: CrossfeedSettings,
    /// Ses yüksekliği eşitlemesi açık mı (ses çıkışı okur).
    loudness: Arc<LoudnessControl>,
    /// Akıllı geçişin süresi (çözme iş parçacığı okur).
    crossfade: Arc<CrossfadeControl>,
    /// Bit-perfect (özel mod) isteniyor mu? Yeni oturumlarda uygulanır.
    bit_perfect: bool,
    headphone: HeadphoneSettings,
    /// Epilepsi güvenli modu: Görsel Yönetmen nabızları saniyede en fazla bire indirir.
    visual_safe: bool,
    /// Analiz önbelleği ve süren analiz sayacı.
    analysis_context: AnalysisContext,
    /// Ses aygıtının ek gecikmesi (ms): görseller bu kadar geriden okunur.
    audio_delay_ms: i32,
    /// Görsellere uygulanan ekolayzer tepkisi (dB, spektrum bantları için) ve en büyük
    /// yükseltme, hangi ayar sürümü ve örnekleme hızı için hesaplandığıyla birlikte.
    visual_eq: Option<(u64, u32, [f64; BANDS], f64, super::bass::BassBoost)>,
    /// Kurulu kör dinleme testi. Ses aygıtını kullanırken şarkı çalmaz.
    abx: Option<AbxTest>,
    /// Kurulu kör geçiş testi (`audio::crossfade_abx`); kör testle aynı anda kurulmaz, aynı
    /// dönüş noktasını (`abx_resume`) kullanır.
    crossfade_abx: Option<CrossfadeAbx>,
    /// Kör test başlarken çalan şarkı ve konumu: test bitince orada duraklatılmış açılır.
    abx_resume: Option<(PathBuf, f64)>,
    /// Dinleme dönemi: ses aygıtının kime ait olduğu her değiştiğinde artar (kör test ya da kör
    /// geçiş testi kurulunca ya da kapanınca, şarkı açılınca). Kilit dışında hazırlanan kör geçiş
    /// çifti, hazırlık sürerken dönem değiştiyse kurulmaz (`crossfade_abx_install_unless_closed`):
    /// kullanıcının arada açtığı şarkıyı durdurmaz, kurduğu ABX'i sessizce kapatmaz.
    listening_epoch: u64,
    /// Son başlatılan geçişin sırası: eskisi sonradan bitse de takılmaz.
    transition_seq: u64,
    /// Geçişlerin sırası (RTS-01): hazırlıklar arasında paylaşılır.
    gate: Arc<transition::TransitionGate>,
    /// Kilit dışında süren geçiş (durum sorgusu için).
    pending: Option<PendingTransition>,
    /// Aygıt değişiminde art arda yapılan otomatik yeniden açma sayısı.
    device_recoveries: u8,
    /// Bulunmuş albüm değerleri (albüm modu): yeni oturumlar ilk şarkınınkini buradan alır.
    album_gains: Arc<crate::audio::normalize::AlbumGains>,
    /// Planlı geçişin son hesaplandığı girdiler ([`Player::refresh_plan`]).
    planned_for: Option<next_track::PlanKey>,
    /// Dinleme günlüğü: geçişleri izler, biten dinlemeyi kanala bırakır (veritabanına yazmaz).
    listen: listening::ListenTracker,
}

impl Player {
    pub fn new() -> Self {
        Self::default()
    }

    /// Planlı geçişte bas takası (P5) açık mı (varsayılan: açık, kullanıcı ayarı yok).
    pub fn bass_swap_enabled(&self) -> bool {
        self.crossfade.bass_swap()
    }

    /// Şarkıyı açar. `autoplay` ise hemen çalmaya başlar, değilse başında duraklatılmış bekler.
    /// Kilit altında bloklar; arayüz komutu bunun yerine [`Self::begin_transition`] →
    /// [`Self::prepare`] → [`Self::install`] üçlüsünü kullanır.
    pub fn load(&mut self, path: &Path, autoplay: bool) -> Result<TrackInfo, AudioError> {
        // Açılamayan dosya çalan şarkıyı da susturmasın: yeni dosya önce yoklanır, eski oturum
        // ancak yoklama başarılıysa kapanır. Çalan oturum yoksa mevcut yol izlenir (hata durumu
        // gösterilir).
        if self.has_session() {
            Decoder::open(path)?;
        }
        self.device_recoveries = 0;
        self.restart(path, autoplay, None)
    }

    /// Açık bir şarkı oturumu var mı (çalıyor, duraklatılmış ya da bitmiş).
    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }

    /// Çalan oturumu kapatır. Ses önce yumuşakça kısılır, kısılma hoparlöre ulaşınca oturum
    /// kapanır: "tık" sesi olmasın (aygıt arabelleği sesi ~100 ms önden tutar). Ses aygıtı
    /// serbest kalır; iki şarkı üst üste çalmaz.
    fn close_session(&mut self) {
        if let Some(session) = &self.session {
            if matches!(
                session.state(),
                PlaybackState::Playing | PlaybackState::Paused
            ) {
                session.shared.paused.store(true, Ordering::Release);
                wait_for_fade_out(&session.shared, FADE_OUT_TIMEOUT);
            }
        }
        self.retire_session();
        // Hazırlığı henüz başlamamış geçişlerin kapattığı oturumlar da (kapanış, kör test).
        self.gate.close_retired();
    }

    /// Oturumu kapatır; duyulan boşluksuz geçişleri sayaca ekler (sayaç yalnızca artar).
    fn retire_session(&mut self) -> Option<Session> {
        let old = self.session.take();
        if let Some(session) = &old {
            let heard = session.shared.now_playing_index().unwrap_or(0);
            self.gapless_base += heard as u64;
        }
        old
    }

    /// Program kapanırken: ses yumuşakça kısılır, oturum ve kör test kapanır, ses aygıtı bırakılır
    /// (süreç sonlanırken aygıtta yarım arabellek "tık"ı kalmasın).
    pub fn shutdown(&mut self) {
        self.shut_down = true;
        self.abx = None;
        self.crossfade_abx = None;
        // Dinleme, ses kısılmadan önceki konumla biter; gönderici bırakılır ki günlük yazıcısı
        // kuyruğu boşaltıp bitebilsin.
        self.listening_closed(EndReason::Closed);
        self.listen.close_sink();
        self.close_session();
    }

    /// Çalar ya da kaldığı yerden devam eder. Şarkı bittiyse baştan çalar.
    pub fn play(&mut self) -> Result<(), AudioError> {
        match self.begin_play() {
            Some(transition) => self.install(Self::prepare(transition)).map(|_| ()),
            None => Ok(()),
        }
    }

    /// Duraklatır (ses ~10 ms içinde yumuşakça kısılır).
    pub fn pause(&mut self) {
        // Önce boşluksuz sınır yakalanır: duraklatma bayrağı yazıldıktan sonra yakalanan yeni şarkı
        // "duraklatılmış" başlar ve duyulan ilk süresi kaybolurdu.
        self.sync_listening();
        if let Some(session) = &self.session {
            session.shared.paused.store(true, Ordering::Release);
            self.listening_paused();
        }
    }

    /// Çalıyorsa duraklatır, değilse çalar (testler; komut geçişi kilit dışında yapar).
    #[cfg(test)]
    pub fn toggle(&mut self) -> Result<(), AudioError> {
        if self.state() == PlaybackState::Playing {
            self.pause();
            Ok(())
        } else {
            self.play()
        }
    }

    /// Şarkıda verilen saniyeye atlar. Çalıyorsa çalmaya devam eder, değilse
    /// yeni noktada duraklatılmış bekler.
    pub fn seek(&mut self, seconds: f64) -> Result<(), AudioError> {
        match self.begin_seek(seconds) {
            Some(transition) => self.install(Self::prepare(transition)).map(|_| ()),
            None => Ok(()),
        }
    }

    /// Durdurur ve şarkının başına döner (duraklatılmış olarak).
    pub fn stop(&mut self) -> Result<(), AudioError> {
        match self.begin_stop() {
            Some(transition) => self.install(Self::prepare(transition)).map(|_| ()),
            None => Ok(()),
        }
    }

    pub fn state(&self) -> PlaybackState {
        match (&self.session, &self.pending) {
            (Some(session), _) => session.state(),
            (None, Some(pending)) if pending.playing => PlaybackState::Playing,
            (None, Some(_)) => PlaybackState::Paused,
            (None, None) if self.last_error.is_some() => PlaybackState::Error,
            (None, None) => PlaybackState::Idle,
        }
    }

    /// Bu açılışta henüz hiçbir şarkı açılmaya başlamadı mı: oturum yok, süren geçiş yok, hiç geçiş
    /// başlamadı (başarısız açma da sayılır), kör test yok. Kaldığı yerden sürdürme yalnızca bu
    /// durumda şarkı yükler: kullanıcının açtığı (belki hâlâ açılmakta olan) şarkıyı ezmesin.
    pub fn is_untouched(&self) -> bool {
        self.session.is_none()
            && self.pending.is_none()
            && self.transition_seq == 0
            && self.abx.is_none()
    }

    /// Son başlatılan geçişin numarası (her açma, sarma, aygıt değişiminde artar).
    pub fn transition_seq(&self) -> u64 {
        self.transition_seq
    }

    /// Çalan şarkı, durum ve konum; [`Self::status`]'un aksine **yan işsizdir** (dinleme günlüğünü
    /// ilerletmez, geçiş planını yenilemez, analize bakmaz). Medya kontrollerinin yoklaması ve
    /// kapanıştaki konum tazelemesi bunu okur.
    pub fn now_playing_snapshot(&self) -> NowPlaying {
        match &self.session {
            Some(session) => {
                let (track, position_secs) = session.now_playing();
                NowPlaying {
                    state: session.state(),
                    track: Some(track),
                    position_secs,
                }
            }
            None => NowPlaying {
                state: self.state(),
                track: self.pending.as_ref().and_then(|p| p.track.clone()),
                position_secs: self.pending.as_ref().map_or(0.0, |p| p.position_secs),
            },
        }
    }

    pub fn status(&mut self) -> PlaybackStatus {
        self.sync_listening();
        self.refresh_plan();
        let level = self.current_level();
        match &self.session {
            Some(session) => {
                let (track, position_secs, heard_at_us, index) = session.now_playing_timed();
                let analysis = self.analysis_for(&track.path);
                let bpm = analysis
                    .and_then(|a| a.spectrogram.beat_grid())
                    .map(|grid| grid.bpm);
                let rhythm_revision = analysis.map_or(0, |a| a.spectrogram.rhythm_revision());
                let mut output = session.path.clone();
                output.resampled = output.sample_rate != track.sample_rate;
                output.normalization_db = level
                    .filter(|_| self.loudness.enabled() && !output.bit_perfect)
                    .map(|level| level.gain_db);
                PlaybackStatus {
                    state: session.state(),
                    track: Some(track),
                    position_secs,
                    position_at_ms: heard_at_us.map(|us| us as f64 / 1000.0),
                    read_at_ms: Some(session::unix_micros() as f64 / 1000.0),
                    underruns: session.shared.underruns.load(Ordering::Relaxed),
                    error: session.shared.error(),
                    bpm,
                    output: Some(output),
                    gapless_count: self.gapless_base + index as u64,
                    session_seq: self.transition_seq,
                    rhythm_revision,
                    taken_next: session.shared.unheard_taken(),
                }
            }
            // Geçiş sürüyor (yeni şarkı açılıyor ya da sarılıyor): hedef durum gösterilir.
            None => PlaybackStatus {
                state: self.state(),
                track: self.pending.as_ref().and_then(|p| p.track.clone()),
                position_secs: self.pending.as_ref().map_or(0.0, |p| p.position_secs),
                position_at_ms: None,
                read_at_ms: None,
                underruns: 0,
                error: self.last_error.clone(),
                bpm: None,
                output: None,
                gapless_count: self.gapless_base,
                session_seq: self.transition_seq,
                rhythm_revision: 0,
                taken_next: None,
            },
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod listening_tests;
