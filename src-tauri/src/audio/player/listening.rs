//! Dinleme günlüğünün çalma tarafı: oturum geçişlerini ve boşluksuz geçişleri izleyip biten her
//! dinlemeyi bir kayda ([`PlayRecord`]) çevirir ve bir kanala bırakır.
//!
//! Neden çekirdekte: bitiş nedenini en iyi çekirdek bilir (boşluksuz geçiş ve şarkı sonunda
//! çekirdeğin sıradakini kendiliğinden açması arayüz olmadan da olur; küçültülmüş pencerede arayüz
//! saniyelerce uyuyabilir). Arayüz yalnızca çekirdeğin bilemeyeceği tek şeyi söyler: kullanıcının
//! niyetini ("Sonraki" mi, "Önceki" mi, başka şarkı mı; [`OpenIntent`]).
//!
//! Üç kural:
//! - Ses çıkış geri çağrısına hiçbir şey eklenmez: izleyici yalnızca oynatıcı komutlarında ve
//!   yoklamada (`status`, çekirdeğin şarkı sonu yoklaması) çalışır.
//! - Veritabanına burada yazılmaz: kayıt kanala bırakılır, yazma `ListeningWriter`'ın iş
//!   parçacığındadır (oynatıcı kilidi altında bekleme olmasın).
//! - Duyulan süre konumdan hesaplanır, duvar saatinden değil: duraklatma ve sarılıp atlanan kısım
//!   sayılmaz. Konumlar sesin gerçekten çıktığı andan okunur (`SharedState::output_heard`).
//!
//! Otomatik DJ bağlamı ([`StartReason::AutoDj`]): şarkının DJ setinden mi geldiğini yalnızca arayüzün
//! sırası bilir (kullanıcı sete elle şarkı ekleyebilir). Arayüz bunu iki yerde söyler: şarkı açarken
//! niyetle birlikte ([`Player::note_open_context`]) ve sıradakini bildirirken ([`Player::set_next_from`]).
//! Boşluksuz ve planlı geçişte ve çekirdeğin kendiliğinden açışında çekirdek, sıradaki olarak
//! bildirilen yolun bayrağına bakar. Kural: DJ'in koyduğu şarkı sıra ilerleyince ya da "Sonraki"yle
//! açılırsa `AutoDj`; kullanıcı ona kendisi tıklarsa `Picked`, "Önceki"yle dönerse `Previous`
//! (o şarkıyı kullanıcı seçti); sete elle eklenen şarkı hiçbir zaman `AutoDj` değildir.
//!
//! Bilinen sınırlar: program çökerse çalmakta olan dinleme yazılmaz (biten kayıtlar yazılmıştır);
//! planlı geçişte (akıllı geçiş) giden şarkı çıkış noktasında "sonuna kadar" sayılır, çünkü geçişi
//! çekirdek planlamıştır ve kullanıcı atlamamıştır.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use super::session::{PassedSegment, Session};
use super::{PlaybackState, Player};
use crate::audio::decode::TrackInfo;
use crate::library::listening::{EndReason, ListenSource, OpenIntent, PlayRecord, StartReason};

/// Bundan kısa duyulan dinleme günlüğe yazılmaz: art arda "Sonraki"ye basarken hiç duyulmayan
/// şarkılar günlüğü doldurmasın.
pub(super) const MIN_HEARD_SECS: f64 = 0.5;
/// Sarma sayılması için konum atlaması (saniye): aygıt değişiminde ve kör testten dönüşte konum
/// kendi yerinde sürer, bunlar sarma değildir.
const SEEK_JUMP_SECS: f64 = 1.0;
/// DJ işaretli olarak bildirilmiş sıradaki yolların en çok tutulan sayısı (eskisi düşer).
const AUTO_DJ_REMEMBERED: usize = 8;
/// Önceki şarkı bağlamı için en uzun boşluk (saniye); gerekçe `ListenTracker::previous_for`'da.
pub(super) const PREV_MAX_GAP_SECS: i64 = 600;
/// Giden şarkının duyulan aralığı sonundan bu kadar saniyeden fazla kısaysa geçiş planlı sayılır
/// (boşluksuz geçişte aralık şarkının sonuna kadardır; süre ölçümündeki küçük sapma tolerans).
const PLANNED_EARLY_SECS: f64 = 1.0;

/// Çalan (ya da duraklatılmış) bir dinleme.
#[derive(Debug)]
struct Listen {
    path: PathBuf,
    duration_secs: Option<f64>,
    started_at: i64,
    start: StartReason,
    source: Option<ListenSource>,
    prev_path: Option<PathBuf>,
    sought: bool,
    heard_secs: f64,
    /// Şu an duyulan aralığın başladığı konum; duraklatılmış ya da geçiş sürerken `None`.
    span_from: Option<f64>,
    /// Aralığın en son kapandığı konum.
    last_pos: f64,
    /// Şarkının oturumdaki sırası (boşluksuz geçiş izlenir).
    index: usize,
    /// Kullanıcının bu dinlemede verdiği geri bildirim (kayıt yazılana kadar burada durur).
    feedback: Option<i8>,
}

impl Listen {
    fn close_span(&mut self, position: f64) {
        if let Some(from) = self.span_from.take() {
            self.heard_secs += (position - from).max(0.0);
        }
        self.last_pos = position;
    }
}

/// Geçişin sonunda (yeni oturum takılınca) yapılacak iş.
#[derive(Debug)]
struct Arm {
    seq: u64,
    /// Sarma ya da aygıt değişimi gibi aynı dinlemenin sürmesi.
    continue_listen: bool,
    autoplay: bool,
    start_secs: f64,
    start: StartReason,
    source: Option<ListenSource>,
}

/// Oturumun bir anlık görünümü (izleyici oturumun kendisini görmez: saf mantık, sınanabilir).
#[derive(Debug, Clone)]
pub(super) struct Observation {
    /// Şu an duyulan şarkının oturumdaki sırası ve bilgisi.
    pub(super) index: usize,
    pub(super) info: TrackInfo,
    /// Bu şarkıdaki konum ve şarkının oturumdaki ilk konumu (sarmada sıfır değil).
    pub(super) position: f64,
    pub(super) first_secs: f64,
    pub(super) state: PlaybackState,
    /// İzlenen sıradan şu anki sıraya kadar tamamen duyulmuş şarkılar (şu anki hariç).
    pub(super) passed: Vec<PassedSegment>,
}

/// Dinleme izleyicisi.
#[derive(Default)]
pub(super) struct ListenTracker {
    sink: Option<Sender<PlayRecord>>,
    current: Option<Listen>,
    arm: Option<Arm>,
    /// Arayüzün bir sonraki geçiş için bildirdiği niyet, sıra türü ve şarkının DJ setinden
    /// gelip gelmediği.
    intent: Option<(OpenIntent, Option<ListenSource>, bool)>,
    /// Sıradaki olarak bildirilmiş ve DJ setinden gelen yollar (son bildirim geçerli). Liste, tek yer
    /// değil: çekirdek DJ şarkısını akışa almışken arayüz araya başka bir sıradaki bildirebilir
    /// ("Sıradakine ekle"); alınmış şarkı duyulunca yine DJ'in şarkısı olarak yazılmalı.
    auto_dj_next: Vec<PathBuf>,
    /// En son biten dinlemenin şarkısı ve sıra türü (bağlam).
    last_path: Option<PathBuf>,
    last_source: Option<ListenSource>,
    /// En son dinlemenin bittiği an (Unix saniyesi): bağlam yalnızca yakın geçmişten alınır.
    last_ended_at: Option<i64>,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl ListenTracker {
    pub(super) fn set_sink(&mut self, sink: Option<Sender<PlayRecord>>) {
        self.sink = sink;
    }

    /// Bir sonraki geçişin niyetini kaydeder (`begin_transition` tüketir; testler).
    #[cfg(test)]
    pub(super) fn note_intent(&mut self, intent: OpenIntent, source: Option<ListenSource>) {
        self.note_intent_from(intent, source, false);
    }

    /// [`Self::note_intent`]; `auto_dj`: açılan şarkı DJ setinin şarkısı.
    pub(super) fn note_intent_from(
        &mut self,
        intent: OpenIntent,
        source: Option<ListenSource>,
        auto_dj: bool,
    ) {
        self.intent = Some((intent, source, auto_dj));
    }

    /// Sıradaki olarak bildirilen yolun DJ bayrağı (son bildirim geçerli).
    pub(super) fn note_next(&mut self, path: Option<&Path>, auto_dj: bool) {
        let Some(path) = path else {
            return;
        };
        self.auto_dj_next.retain(|p| p != path);
        if auto_dj {
            if self.auto_dj_next.len() >= AUTO_DJ_REMEMBERED {
                self.auto_dj_next.remove(0);
            }
            self.auto_dj_next.push(path.to_path_buf());
        }
    }

    /// Yol DJ işaretli sıradaki olarak bildirildiyse işareti tüketir ve `true` verir.
    pub(super) fn take_auto_dj(&mut self, path: &Path) -> bool {
        let before = self.auto_dj_next.len();
        self.auto_dj_next.retain(|p| p != path);
        self.auto_dj_next.len() != before
    }

    /// Sıra kendiliğinden ilerleyince başlayan dinlemenin nedeni.
    fn queue_start(&mut self, path: &Path) -> StartReason {
        if self.take_auto_dj(path) {
            StartReason::AutoDj
        } else {
            StartReason::Queue
        }
    }

    /// Çalan dinlemeye geri bildirim yazar (`value`: 1, -1, 0 geri al). Çalan dinleme `path`'in
    /// değilse (şarkı arada değişti ya da durdu) `false`; çağıran günlüğe düşer.
    pub(super) fn set_feedback(&mut self, path: &Path, value: i8) -> bool {
        match self.current.as_mut() {
            Some(listen) if listen.path == path => {
                listen.feedback = Some(value.signum());
                true
            }
            _ => false,
        }
    }

    pub(super) fn clear_feedback(&mut self) {
        if let Some(listen) = self.current.as_mut() {
            listen.feedback = None;
        }
    }

    /// Çalan dinlemenin geri bildirimi: `None` bu dinlemede hiç verilmedi (veritabanına bakılır);
    /// `Some(0)` geri alındı.
    pub(super) fn feedback_for(&self, path: &Path) -> Option<i8> {
        self.current
            .as_ref()
            .filter(|listen| listen.path == path)
            .and_then(|listen| listen.feedback)
    }

    fn emit(&mut self, listen: Listen, end: EndReason) {
        let short = listen.heard_secs < MIN_HEARD_SECS;
        // Kısa dinleme yalnızca açıkça beğenildi ya da beğenilmediyse yazılır (geri alma yazılmaz).
        // Böyle kısa kayıt yalnızca tercih içindir: bağlama (önceki şarkı) girmez.
        let preference_only = short && matches!(listen.feedback, Some(1 | -1));
        if !preference_only {
            self.last_path = Some(listen.path.clone());
            self.last_source = listen.source;
            self.last_ended_at = Some(now_secs());
        }
        if short && !preference_only {
            return;
        }
        let record = PlayRecord {
            path: path_text(&listen.path),
            prev_path: listen.prev_path.as_deref().map(path_text),
            started_at: listen.started_at,
            duration_ms: listen.duration_secs.map(|d| (d * 1000.0).round() as i64),
            heard_ms: (listen.heard_secs * 1000.0).round() as i64,
            end,
            start: listen.start,
            source: listen.source,
            sought: listen.sought,
            feedback: listen.feedback,
        };
        if let Some(sink) = &self.sink {
            // Alıcı kapanmışsa (program kapanıyor) kayıt sessizce düşer.
            let _ = sink.send(record);
        }
    }

    /// Yeni dinlemenin "önceki şarkısı": bir önceki dinleme yakın zamanda bittiyse ve aynı şarkı
    /// değilse. Aynı şarkı (durdur, sonra çal) "A'dan sonra A" diye bir geçiş değildir. Zaman sınırı:
    /// bir şarkı 3–5 dakikadır, 10 dakikaya kadar boşluk duraklatma ya da kısa mola sayılır; daha
    /// uzunu yeni bir dinleme oturumudur ve "şundan sonra bu" bilgisi taşımaz.
    fn previous_for(&self, path: &Path) -> Option<PathBuf> {
        let ended = self.last_ended_at?;
        if now_secs().saturating_sub(ended) > PREV_MAX_GAP_SECS {
            return None;
        }
        self.last_path.clone().filter(|prev| prev != path)
    }

    fn start_listen(
        &mut self,
        info: &TrackInfo,
        position: f64,
        playing: bool,
        start: StartReason,
        source: Option<ListenSource>,
        index: usize,
    ) {
        self.current = Some(Listen {
            path: info.path.clone(),
            duration_secs: info.duration_secs,
            started_at: now_secs(),
            start,
            source: source.or(self.last_source),
            prev_path: self.previous_for(&info.path),
            sought: false,
            heard_secs: 0.0,
            span_from: playing.then_some(position),
            last_pos: position,
            index,
            feedback: None,
        });
    }

    /// Bitiş konumu: oturum bittiyse şarkının sonu.
    fn end_position(listen: &Listen, position: f64, ended: bool) -> f64 {
        if ended {
            listen.duration_secs.map_or(position, |d| d.max(position))
        } else {
            position
        }
    }

    /// Boşluksuz geçişleri ve şarkı sonunu yakalar: izlenen şarkıdan sonra oturumda yeni şarkılar
    /// duyulmuşsa eskiler "sonuna kadar" biter, şu anki şarkının dinlemesi başlar. Oturum bittiyse
    /// izlenen dinleme de biter.
    pub(super) fn catch_up(&mut self, obs: &Observation) {
        let Some(current) = self.current.as_ref() else {
            return;
        };
        if obs.index > current.index {
            // İzlenen şarkı sonuna kadar duyuldu (planlı geçişte çıkış noktasına kadar).
            let mut passed = obs.passed.iter();
            if let Some(mut listen) = self.current.take() {
                let first = passed.next();
                let end = first.map_or(obs.first_secs, |first| first.to_secs);
                listen.close_span(end);
                let reason = Self::handover_reason(&listen, end);
                self.emit(listen, reason);
            }
            // Araya sığan (yoklamanın kaçırdığı) şarkılar da tamamlanmış sayılır.
            for segment in passed {
                let start = self.queue_start(&segment.info.path);
                self.start_listen(&segment.info, segment.from_secs, true, start, None, 0);
                if let Some(mut listen) = self.current.take() {
                    listen.close_span(segment.to_secs);
                    let reason = Self::handover_reason(&listen, segment.to_secs);
                    self.emit(listen, reason);
                }
            }
            let playing = obs.state != PlaybackState::Paused;
            let start = self.queue_start(&obs.info.path);
            self.start_listen(&obs.info, obs.first_secs, playing, start, None, obs.index);
        }
        let ended = obs.state == PlaybackState::Ended;
        if ended || obs.state == PlaybackState::Error {
            if let Some(mut listen) = self.current.take() {
                let end = Self::end_position(&listen, obs.position, ended);
                listen.close_span(end);
                self.emit(
                    listen,
                    if ended {
                        EndReason::Completed
                    } else {
                        EndReason::Failed
                    },
                );
            }
        }
    }

    /// Boşluksuz ya da planlı geçişte giden şarkının bitiş nedeni: aralık şarkının sonuna kadarsa
    /// "sonuna kadar", daha erken kesildiyse (çıkış noktası) "planlı geçişle bitti".
    fn handover_reason(listen: &Listen, end_secs: f64) -> EndReason {
        match listen.duration_secs {
            Some(duration) if end_secs + PLANNED_EARLY_SECS < duration => EndReason::Planned,
            _ => EndReason::Completed,
        }
    }

    pub(super) fn on_pause(&mut self, position: f64) {
        if let Some(listen) = self.current.as_mut() {
            listen.close_span(position);
        }
    }

    /// Duraklatılmış dinleme sürdü ya da (dinleme yoksa) yenisi başladı.
    pub(super) fn on_resume(&mut self, obs: &Observation) {
        if let Some(listen) = self.current.as_mut() {
            if listen.path == obs.info.path {
                if listen.span_from.is_none() {
                    listen.span_from = Some(obs.position);
                    listen.last_pos = obs.position;
                }
                return;
            }
        }
        if let Some(old) = self.current.take() {
            self.emit(old, EndReason::Replaced);
        }
        self.start_listen(
            &obs.info,
            obs.position,
            true,
            StartReason::Resumed,
            None,
            obs.index,
        );
    }

    /// Program kapanırken (ya da oturum kapatılırken): dinleme biter.
    pub(super) fn on_close(&mut self, obs: Option<&Observation>, end: EndReason) {
        let Some(mut listen) = self.current.take() else {
            return;
        };
        let ended = obs.is_some_and(|o| o.state == PlaybackState::Ended);
        let failed = obs.is_some_and(|o| o.state == PlaybackState::Error);
        let position = obs.map_or(listen.last_pos, |o| o.position);
        let position = Self::end_position(&listen, position, ended);
        listen.close_span(position);
        let end = if ended {
            EndReason::Completed
        } else if failed {
            EndReason::Failed
        } else {
            end
        };
        self.emit(listen, end);
    }

    /// Oynatıcı göndericiyi bırakır (yazıcı kuyruğu boşaltıp bitebilsin).
    pub(super) fn close_sink(&mut self) {
        self.sink = None;
    }

    /// Geçişin başında (eski oturum alındıktan sonra): eski dinlemeyi bitirir ya da sürdürür ve
    /// yeni oturum takılınca yapılacak işi kaydeder. `old`: eski oturumun son görünümü (oturum
    /// yoksa `None`: aralık zaten kapanmıştır).
    pub(super) fn on_transition(
        &mut self,
        seq: u64,
        path: &Path,
        autoplay: bool,
        start_secs: Option<f64>,
        old: Option<&Observation>,
        old_failed: bool,
    ) {
        let (intent, source, auto_dj) = match self.intent.take() {
            Some((intent, source, auto_dj)) => (Some(intent), source, auto_dj),
            None => (None, None, false),
        };
        let ended = old.is_some_and(|o| o.state == PlaybackState::Ended);
        let same = self.current.as_ref().is_some_and(|l| l.path == path);

        if let Some(listen) = self.current.as_mut() {
            if let Some(obs) = old {
                let position = Self::end_position(listen, obs.position, ended);
                listen.close_span(position);
            }
        }

        let continue_listen = same && !ended && start_secs.is_some();
        if continue_listen {
            if let (Some(listen), Some(start)) = (self.current.as_mut(), start_secs) {
                // Sarma: konum eski konumdan belirgin farklıysa (aygıt değişiminde ve kör testten
                // dönüşte aynı yerde sürer).
                if old.is_some() && (start - listen.last_pos).abs() > SEEK_JUMP_SECS {
                    listen.sought = true;
                }
            }
        } else if let Some(listen) = self.current.take() {
            let stop = same && !ended && !old_failed && start_secs.is_none() && !autoplay;
            let end = if ended {
                EndReason::Completed
            } else if old_failed {
                EndReason::Failed
            } else if stop {
                EndReason::Stopped
            } else {
                match intent {
                    Some(OpenIntent::Next) => EndReason::Skipped,
                    Some(OpenIntent::Previous) => EndReason::Back,
                    // Çalan şarkıyı listeden yeniden seçmek (ya da niyetsiz yeniden açmak) o şarkıdan
                    // vazgeçmek değil, baştan dinlemektir: atlama (olumsuz) sayılmasın diye "durdu".
                    _ if same => EndReason::Stopped,
                    _ => EndReason::Replaced,
                }
            };
            self.emit(listen, end);
        }

        let start = match intent {
            // DJ'in koyduğu şarkı: sıra ilerledi ya da "Sonraki" (kullanıcı o şarkıyı seçmedi, öncekini
            // geçti; atlama öncekinin bitiş nedenindedir). Tıklama ve "Önceki" kullanıcının seçimidir.
            Some(OpenIntent::Next | OpenIntent::Auto) if auto_dj => StartReason::AutoDj,
            Some(OpenIntent::Next) => StartReason::Next,
            Some(OpenIntent::Previous) => StartReason::Previous,
            Some(OpenIntent::Auto) => StartReason::Queue,
            Some(OpenIntent::Pick) => StartReason::Picked,
            // Niyetsiz geçiş: aynı şarkı yeniden başlıyorsa (Çal; şarkı bittiyse dinleme az önce
            // yoklamada bitmiştir, bu yüzden son biten dinlemeye de bakılır) "yeniden başladı",
            // çekirdeğin kendiliğinden açtığı şarkıysa sıra (niyeti `begin_auto_advance` bildirir).
            None if same || self.last_path.as_deref() == Some(path) => StartReason::Resumed,
            None => StartReason::Picked,
        };
        self.arm = Some(Arm {
            seq,
            continue_listen,
            autoplay,
            start_secs: start_secs.unwrap_or(0.0),
            start,
            source,
        });
    }

    /// Hazırlanan oturum takıldı.
    pub(super) fn on_installed(&mut self, seq: u64, info: &TrackInfo) {
        let Some(arm) = self.arm.take_if(|arm| arm.seq == seq) else {
            return;
        };
        if arm.continue_listen {
            if let Some(listen) = self.current.as_mut() {
                listen.index = 0;
                listen.last_pos = arm.start_secs;
                listen.span_from = arm.autoplay.then_some(arm.start_secs);
                if listen.duration_secs.is_none() {
                    listen.duration_secs = info.duration_secs;
                }
                return;
            }
        }
        if arm.autoplay {
            self.start_listen(info, arm.start_secs, true, arm.start, arm.source, 0);
        }
    }

    /// Hazırlanan oturum açılamadı: sürmesi beklenen dinleme biter.
    pub(super) fn on_install_failed(&mut self, seq: u64) {
        let Some(arm) = self.arm.take_if(|arm| arm.seq == seq) else {
            return;
        };
        if arm.continue_listen {
            if let Some(listen) = self.current.take() {
                self.emit(listen, EndReason::Failed);
            }
        }
    }
}

impl Player {
    /// Günlük kayıtlarının gideceği kanal (program açılırken bağlanır; yoksa günlük tutulmaz).
    pub fn set_listening_sink(&mut self, sink: Option<Sender<PlayRecord>>) {
        self.listen.set_sink(sink);
    }

    /// Çalan şarkıya geri bildirim yazar; şarkı çalan dinleme değilse `false`.
    pub fn set_listening_feedback(&mut self, path: &Path, value: i8) -> bool {
        self.sync_listening();
        self.listen.set_feedback(path, value)
    }

    /// Dinleme geçmişi silinince: çalan dinlemenin henüz yazılmamış geri bildirimi de kalkar.
    pub fn clear_listening_feedback(&mut self) {
        self.listen.clear_feedback();
    }

    /// Çalan dinlemede verilmiş ve henüz yazılmamış geri bildirim (`Some(0)`: geri alındı).
    pub fn listening_feedback(&self, path: &Path) -> Option<i8> {
        self.listen.feedback_for(path)
    }

    /// Arayüzün bir sonraki `begin_transition` için bildirdiği niyet (bkz. [`OpenIntent`]).
    pub fn note_open_intent(&mut self, intent: OpenIntent, source: Option<ListenSource>) {
        self.note_open_context(intent, source, false);
    }

    /// [`Self::note_open_intent`]; `auto_dj`: açılan şarkı Otomatik DJ setinin (DJ'in koyduğu)
    /// şarkısı (bkz. modül başı).
    pub fn note_open_context(
        &mut self,
        intent: OpenIntent,
        source: Option<ListenSource>,
        auto_dj: bool,
    ) {
        self.listen.note_intent_from(intent, source, auto_dj);
    }

    /// Oturumun şu anki görünümü; `from_index`'ten bu yana geçilen şarkılarla.
    fn observe(session: &Session, from_index: usize) -> Observation {
        let (info, position, _, index) = session.now_playing_timed();
        let (passed, first_secs) = session.shared.passed_segments(from_index, index);
        Observation {
            index,
            info,
            position,
            first_secs,
            state: session.state(),
            passed,
        }
    }

    /// Oturumun görünümü; izlenen dinlemenin sırasından başlayarak geçilen şarkılarla.
    fn observation(&self) -> Option<Observation> {
        let session = self.session.as_ref()?;
        let from = self.listen.current.as_ref().map_or(0, |l| l.index);
        Some(Self::observe(session, from))
    }

    /// Boşluksuz geçişleri ve şarkı sonunu günlüğe işler. Durum sorgusunda ve çekirdeğin şarkı
    /// sonu yoklamasında çağrılır (ucuz: dinleme yoksa ya da değişen bir şey yoksa hemen döner).
    pub(super) fn sync_listening(&mut self) {
        if self.listen.current.is_none() {
            return;
        }
        if let Some(obs) = self.observation() {
            self.listen.catch_up(&obs);
        }
    }

    /// `pause` çağrısından sonra: duyulan aralık kapanır.
    pub(super) fn listening_paused(&mut self) {
        self.sync_listening();
        if let Some(session) = &self.session {
            let position = session.now_playing().1;
            self.listen.on_pause(position);
        }
    }

    /// Duraklatılmış oturum sürdü.
    pub(super) fn listening_resumed(&mut self) {
        self.sync_listening();
        if let Some(obs) = self.observation() {
            self.listen.on_resume(&obs);
        }
    }

    /// Program kapanırken ya da oturum kapatılırken (kör test): dinleme biter.
    pub(super) fn listening_closed(&mut self, end: EndReason) {
        self.sync_listening();
        let obs = self.observation();
        self.listen.on_close(obs.as_ref(), end);
    }

    /// Kör test başlarken şarkı durur ama dinleme bitmez (test bitince kaldığı yerden sürer).
    pub(super) fn listening_suspended(&mut self) {
        self.listening_paused();
    }

    /// `begin_transition` içinde, eski oturum alındıktan sonra.
    pub(super) fn listening_transition(
        &mut self,
        seq: u64,
        path: &Path,
        autoplay: bool,
        start_secs: Option<f64>,
        old: Option<&Session>,
    ) {
        let from = self.listen.current.as_ref().map_or(0, |l| l.index);
        let obs = old.map(|session| Self::observe(session, from));
        if let Some(obs) = &obs {
            self.listen.catch_up(obs);
        }
        let failed = obs
            .as_ref()
            .is_some_and(|o| o.state == PlaybackState::Error);
        self.listen
            .on_transition(seq, path, autoplay, start_secs, obs.as_ref(), failed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{channel, Receiver};

    use super::*;

    fn info(path: &str, duration: Option<f64>) -> TrackInfo {
        TrackInfo {
            path: PathBuf::from(path),
            file_name: path.into(),
            title: None,
            artist: None,
            album: None,
            album_artist: None,
            track_number: None,
            disc_number: None,
            genre: None,
            year: None,
            codec: "pcm".into(),
            sample_rate: 44_100,
            channels: 2,
            channel_layout: None,
            own_mp3_trim: false,
            duration_secs: duration,
        }
    }

    fn obs(path: &str, position: f64, state: PlaybackState) -> Observation {
        Observation {
            index: 0,
            info: info(path, Some(200.0)),
            position,
            first_secs: 0.0,
            state,
            passed: Vec::new(),
        }
    }

    fn tracker() -> (ListenTracker, Receiver<PlayRecord>) {
        let (sender, receiver) = channel();
        let mut tracker = ListenTracker::default();
        tracker.set_sink(Some(sender));
        (tracker, receiver)
    }

    /// Kullanıcı `path`'i açtı ve oturum takıldı.
    fn open(tracker: &mut ListenTracker, seq: u64, path: &str, old: Option<&Observation>) {
        tracker.on_transition(seq, Path::new(path), true, None, old, false);
        tracker.on_installed(seq, &info(path, Some(200.0)));
    }

    fn drain(receiver: &Receiver<PlayRecord>) -> Vec<PlayRecord> {
        receiver.try_iter().collect()
    }

    #[test]
    fn duraklatma_ve_surdurme_duyulan_sureyi_bolmez() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_pause(10.0);
        // Duraklatmada konum ilerlemez; sürünce 10. saniyeden devam.
        tracker.on_resume(&obs("a.flac", 10.0, PlaybackState::Playing));
        tracker.on_close(
            Some(&obs("a.flac", 25.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].heard_ms, 25_000);
        assert_eq!(records[0].end, EndReason::Closed);
        assert_eq!(records[0].start, StartReason::Picked);
        assert_eq!(records[0].duration_ms, Some(200_000));
        assert!(!records[0].sought);
    }

    #[test]
    fn sarma_atlanan_kismi_saymaz_ve_isaretler() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // 20. saniyede 100. saniyeye sarıldı (aynı şarkı, konum verildi).
        tracker.on_transition(
            2,
            Path::new("a.flac"),
            true,
            Some(100.0),
            Some(&obs("a.flac", 20.0, PlaybackState::Playing)),
            false,
        );
        assert!(drain(&rx).is_empty(), "sarma dinlemeyi bitirmez");
        tracker.on_installed(2, &info("a.flac", Some(200.0)));
        tracker.on_close(
            Some(&obs("a.flac", 130.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].heard_ms, 50_000, "20 sn + 30 sn");
        assert!(records[0].sought);
    }

    #[test]
    fn ayni_yerde_surdurme_sarma_sayilmaz() {
        // Aygıt değişimi: konum aynı yerden sürer.
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_transition(
            2,
            Path::new("a.flac"),
            true,
            Some(20.2),
            Some(&obs("a.flac", 20.0, PlaybackState::Playing)),
            false,
        );
        tracker.on_installed(2, &info("a.flac", Some(200.0)));
        tracker.on_close(
            Some(&obs("a.flac", 30.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert!(!records[0].sought);
        assert_eq!(records[0].heard_ms, 29_800);
    }

    #[test]
    fn kor_test_donusu_ayni_dinlemeyi_surdurur() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // Kör test başlar: şarkı durur (oturum kapanır), dönüşte duraklatılmış açılır.
        tracker.on_pause(40.0);
        tracker.on_transition(2, Path::new("a.flac"), false, Some(40.0), None, false);
        tracker.on_installed(2, &info("a.flac", Some(200.0)));
        assert!(drain(&rx).is_empty());
        tracker.on_resume(&obs("a.flac", 40.0, PlaybackState::Playing));
        tracker.on_close(
            Some(&obs("a.flac", 45.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].heard_ms, 45_000);
        assert!(!records[0].sought);
    }

    #[test]
    fn sonraki_ve_onceki_yazar_ve_yeni_dinlemenin_baglamini_kurar() {
        let (mut tracker, rx) = tracker();
        tracker.note_intent(OpenIntent::Pick, Some(ListenSource::Shuffled));
        open(&mut tracker, 1, "a.flac", None);
        tracker.note_intent(OpenIntent::Next, None);
        open(
            &mut tracker,
            2,
            "b.flac",
            Some(&obs("a.flac", 12.0, PlaybackState::Playing)),
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].end, EndReason::Skipped);
        assert_eq!(records[0].heard_ms, 12_000);
        assert_eq!(records[0].source, Some(ListenSource::Shuffled));

        tracker.note_intent(OpenIntent::Previous, None);
        open(
            &mut tracker,
            3,
            "a.flac",
            Some(&obs("b.flac", 3.0, PlaybackState::Playing)),
        );
        tracker.on_close(
            Some(&obs("a.flac", 9.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records[0].path, "b.flac");
        assert_eq!(records[0].end, EndReason::Back);
        assert_eq!(records[0].start, StartReason::Next);
        assert_eq!(records[0].prev_path.as_deref(), Some("a.flac"));
        assert_eq!(
            records[0].source,
            Some(ListenSource::Shuffled),
            "bağlam sürer"
        );
        assert_eq!(records[1].start, StartReason::Previous);
        assert_eq!(records[1].prev_path.as_deref(), Some("b.flac"));
    }

    #[test]
    fn baska_sarki_secmek_ve_niyetsiz_acmak_degistirildi_sayilir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.note_intent(OpenIntent::Pick, None);
        open(
            &mut tracker,
            2,
            "b.flac",
            Some(&obs("a.flac", 5.0, PlaybackState::Playing)),
        );
        open(
            &mut tracker,
            3,
            "c.flac",
            Some(&obs("b.flac", 6.0, PlaybackState::Playing)),
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 2);
        assert!(records.iter().all(|r| r.end == EndReason::Replaced));
        assert_eq!(records[0].start, StartReason::Picked);
    }

    #[test]
    fn sarki_bitmisse_niyet_ne_olursa_olsun_sonuna_kadar_sayilir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // Oturum bitti (Ended); kullanıcı sonra "Sonraki"ye bastı.
        tracker.note_intent(OpenIntent::Next, None);
        open(
            &mut tracker,
            2,
            "b.flac",
            Some(&obs("a.flac", 200.0, PlaybackState::Ended)),
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].end, EndReason::Completed);
        assert_eq!(records[0].heard_ms, 200_000);
    }

    #[test]
    fn durdurma_yazar_ve_cal_yeni_dinleme_baslatir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // Durdur: aynı şarkı, başa, duraklatılmış.
        tracker.on_transition(
            2,
            Path::new("a.flac"),
            false,
            None,
            Some(&obs("a.flac", 8.0, PlaybackState::Playing)),
            false,
        );
        tracker.on_installed(2, &info("a.flac", Some(200.0)));
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].end, EndReason::Stopped);
        assert_eq!(records[0].heard_ms, 8_000);
        assert!(!tracker.current.is_some());
        // Çal.
        tracker.on_resume(&obs("a.flac", 0.0, PlaybackState::Playing));
        tracker.on_close(
            Some(&obs("a.flac", 4.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records[0].start, StartReason::Resumed);
        assert_eq!(records[0].heard_ms, 4_000);
    }

    #[test]
    fn hizli_tiklamada_hic_calmayan_gecis_yazilmaz() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // B açılırken (henüz takılmadan) C istendi; B hiç duyulmadı.
        tracker.note_intent(OpenIntent::Next, None);
        tracker.on_transition(
            2,
            Path::new("b.flac"),
            true,
            None,
            Some(&obs("a.flac", 30.0, PlaybackState::Playing)),
            false,
        );
        tracker.note_intent(OpenIntent::Next, None);
        tracker.on_transition(3, Path::new("c.flac"), true, None, None, false);
        // B'nin hazırlığı eskidi: takılmaz; C takılır.
        tracker.on_installed(3, &info("c.flac", Some(200.0)));
        tracker.on_close(
            Some(&obs("c.flac", 7.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        let paths: Vec<_> = records.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, ["a.flac", "c.flac"]);
        assert_eq!(records[0].end, EndReason::Skipped);
        assert_eq!(records[1].start, StartReason::Next);
        assert_eq!(records[1].prev_path.as_deref(), Some("a.flac"));
    }

    #[test]
    fn duyulmayan_kisa_dinleme_yazilmaz_ama_baglam_surer() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.note_intent(OpenIntent::Next, None);
        open(
            &mut tracker,
            2,
            "b.flac",
            Some(&obs("a.flac", 0.2, PlaybackState::Playing)),
        );
        assert!(drain(&rx).is_empty());
        tracker.on_close(
            Some(&obs("b.flac", 5.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        assert_eq!(drain(&rx)[0].prev_path.as_deref(), Some("a.flac"));
    }

    #[test]
    fn surmesi_beklenen_dinleme_acilamazsa_hata_ile_biter() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_transition(
            2,
            Path::new("a.flac"),
            true,
            Some(50.0),
            Some(&obs("a.flac", 10.0, PlaybackState::Playing)),
            false,
        );
        tracker.on_install_failed(2);
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].end, EndReason::Failed);
        assert_eq!(records[0].heard_ms, 10_000);
    }

    #[test]
    fn hatali_oturumdan_baska_sarkiya_gecis_hata_sayilir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_transition(
            2,
            Path::new("b.flac"),
            true,
            None,
            Some(&obs("a.flac", 10.0, PlaybackState::Error)),
            true,
        );
        assert_eq!(drain(&rx)[0].end, EndReason::Failed);
    }

    #[test]
    fn bosluksuz_gecis_eskiyi_tamamlar_yenisini_sirayla_baslatir() {
        let (mut tracker, rx) = tracker();
        tracker.note_intent(OpenIntent::Pick, Some(ListenSource::Ordered));
        open(&mut tracker, 1, "a.flac", None);
        // Yoklama gecikti: B de bitti, C çalıyor. A 0–200, B 0–180 duyuldu.
        let handover = Observation {
            index: 2,
            info: info("c.flac", Some(200.0)),
            position: 1.0,
            first_secs: 0.0,
            state: PlaybackState::Playing,
            passed: vec![
                PassedSegment {
                    info: info("a.flac", Some(200.0)),
                    from_secs: 0.0,
                    to_secs: 200.0,
                },
                PassedSegment {
                    info: info("b.flac", Some(200.0)),
                    from_secs: 0.0,
                    to_secs: 180.0,
                },
            ],
        };
        tracker.catch_up(&handover);
        let records = drain(&rx);
        assert_eq!(records.len(), 2);
        assert_eq!(
            (records[0].path.as_str(), records[0].heard_ms),
            ("a.flac", 200_000)
        );
        assert_eq!(
            (records[1].path.as_str(), records[1].heard_ms),
            ("b.flac", 180_000)
        );
        assert_eq!(records[0].end, EndReason::Completed);
        // B 200 sn'lik şarkının 180. saniyesinde karışıma girdi: planlı geçiş.
        assert_eq!(records[1].end, EndReason::Planned);
        assert_eq!(records[0].start, StartReason::Picked);
        assert_eq!(records[1].start, StartReason::Queue);
        assert_eq!(records[1].prev_path.as_deref(), Some("a.flac"));
        assert_eq!(records[1].source, Some(ListenSource::Ordered));
        // C'nin dinlemesi sürüyor; biten oturum onu da tamamlar.
        let mut end = obs("c.flac", 200.0, PlaybackState::Ended);
        end.index = 2;
        tracker.catch_up(&end);
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].path, "c.flac");
        assert_eq!(records[0].start, StartReason::Queue);
        assert_eq!(records[0].heard_ms, 200_000);
        assert!(!tracker.current.is_some());
    }

    #[test]
    fn gonderici_yoksa_hicbir_sey_olmaz() {
        let mut tracker = ListenTracker::default();
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_close(
            Some(&obs("a.flac", 9.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        assert!(!tracker.current.is_some());
    }
    #[test]
    fn ayni_sarki_kendisinin_oncesi_olmaz_ve_uzun_bosluk_baglam_tasimaz() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // Durdur, sonra Çal: "A'dan sonra A" yok.
        tracker.on_transition(
            2,
            Path::new("a.flac"),
            false,
            None,
            Some(&obs("a.flac", 8.0, PlaybackState::Playing)),
            false,
        );
        tracker.on_installed(2, &info("a.flac", Some(200.0)));
        tracker.on_resume(&obs("a.flac", 0.0, PlaybackState::Playing));
        tracker.on_close(
            Some(&obs("a.flac", 4.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records[1].path, "a.flac");
        assert_eq!(records[1].prev_path, None);

        // Önceki dinleme 10 dakikadan eski: bağlam yok; sınırda hâlâ var.
        let mut tracker = ListenTracker {
            last_path: Some(PathBuf::from("a.flac")),
            last_ended_at: Some(now_secs() - PREV_MAX_GAP_SECS + 5),
            ..ListenTracker::default()
        };
        assert_eq!(
            tracker.previous_for(Path::new("b.flac")),
            Some(PathBuf::from("a.flac"))
        );
        tracker.last_ended_at = Some(now_secs() - PREV_MAX_GAP_SECS - 5);
        assert_eq!(tracker.previous_for(Path::new("b.flac")), None);
    }

    #[test]
    fn calan_sarkiyi_yeniden_secmek_atlama_sayilmaz() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.note_intent(OpenIntent::Pick, None);
        open(
            &mut tracker,
            2,
            "a.flac",
            Some(&obs("a.flac", 6.0, PlaybackState::Playing)),
        );
        let records = drain(&rx);
        assert_eq!(records[0].end, EndReason::Stopped);
        assert_eq!(
            crate::library::listening::verdict(
                records[0].heard_ms,
                records[0].duration_ms,
                records[0].end
            ),
            crate::library::listening::Verdict::Neutral
        );
        // Başka şarkıya geçmek yine "değiştirildi".
        tracker.note_intent(OpenIntent::Pick, None);
        open(
            &mut tracker,
            3,
            "b.flac",
            Some(&obs("a.flac", 6.0, PlaybackState::Playing)),
        );
        assert_eq!(drain(&rx)[0].end, EndReason::Replaced);
    }

    #[test]
    fn hatali_oturum_yoklamada_ve_kapanista_hata_ile_biter() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        tracker.catch_up(&obs("a.flac", 30.0, PlaybackState::Error));
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].end, EndReason::Failed);
        assert_eq!(records[0].heard_ms, 30_000);

        open(&mut tracker, 2, "b.flac", None);
        tracker.on_close(
            Some(&obs("b.flac", 9.0, PlaybackState::Error)),
            EndReason::Closed,
        );
        assert_eq!(drain(&rx)[0].end, EndReason::Failed);
    }

    #[test]
    fn planli_gecis_cikis_noktasinda_ayri_nedenle_biter() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        // A 200 sn'lik şarkı, planlı geçişte 150. saniyede karışıma girdi.
        let handover = Observation {
            index: 1,
            info: info("b.flac", Some(200.0)),
            position: 1.0,
            first_secs: 0.0,
            state: PlaybackState::Playing,
            passed: vec![PassedSegment {
                info: info("a.flac", Some(200.0)),
                from_secs: 0.0,
                to_secs: 150.0,
            }],
        };
        tracker.catch_up(&handover);
        let records = drain(&rx);
        assert_eq!(records[0].end, EndReason::Planned);
        assert_eq!(records[0].heard_ms, 150_000);
    }

    /// Planlı geçişte (giden şarkı çıkış noktasında karışıma girer) ve yoklamanın kaçırdığı ara
    /// şarkıda da DJ işareti doğru şarkıya gider; araya eklenen işaretsiz şarkı `Queue` kalır.
    #[test]
    fn planli_geciste_ve_kacirilan_arada_dj_isareti_dogru_sarkiya_gider() {
        let (mut tracker, rx) = tracker();
        tracker.note_intent(OpenIntent::Pick, Some(ListenSource::Ordered));
        open(&mut tracker, 1, "a.flac", None);
        // Sıra: A (kullanıcı) → B (DJ) → X (kullanıcının eklediği) → C (DJ).
        tracker.note_next(Some(Path::new("b.flac")), true);
        tracker.note_next(Some(Path::new("x.flac")), false);
        // Yoklama gecikti: A planlı geçişle 150'de, B 180'de karışıma girdi; X çalıyor.
        let handover = Observation {
            index: 2,
            info: info("x.flac", Some(200.0)),
            position: 1.0,
            first_secs: 0.0,
            state: PlaybackState::Playing,
            passed: vec![
                PassedSegment {
                    info: info("a.flac", Some(200.0)),
                    from_secs: 0.0,
                    to_secs: 150.0,
                },
                PassedSegment {
                    info: info("b.flac", Some(200.0)),
                    from_secs: 0.0,
                    to_secs: 180.0,
                },
            ],
        };
        tracker.catch_up(&handover);
        tracker.note_next(Some(Path::new("c.flac")), true);
        let to_c = Observation {
            index: 3,
            info: info("c.flac", Some(200.0)),
            position: 1.0,
            first_secs: 0.0,
            state: PlaybackState::Playing,
            passed: vec![PassedSegment {
                info: info("x.flac", Some(200.0)),
                from_secs: 0.0,
                to_secs: 170.0,
            }],
        };
        tracker.catch_up(&to_c);
        let mut end = obs("c.flac", 200.0, PlaybackState::Ended);
        end.index = 3;
        tracker.catch_up(&end);
        let got: Vec<_> = drain(&rx)
            .into_iter()
            .map(|r| (r.path, r.start, r.end))
            .collect();
        assert_eq!(
            got,
            vec![
                ("a.flac".into(), StartReason::Picked, EndReason::Planned),
                ("b.flac".into(), StartReason::AutoDj, EndReason::Planned),
                ("x.flac".into(), StartReason::Queue, EndReason::Planned),
                ("c.flac".into(), StartReason::AutoDj, EndReason::Completed),
            ]
        );
        // İşaret tüketildi: aynı yol sonra işaretsiz gelirse sıra kendiliğinden ilerlemiştir.
        assert!(!tracker.take_auto_dj(Path::new("b.flac")));
    }

    #[test]
    fn dj_isareti_son_bildirimle_gecerli_ve_sinirli() {
        let (mut tracker, _rx) = tracker();
        tracker.note_next(Some(Path::new("b.flac")), true);
        tracker.note_next(Some(Path::new("b.flac")), false);
        assert!(
            !tracker.take_auto_dj(Path::new("b.flac")),
            "son bildirim işaretsiz"
        );
        tracker.note_next(None, true);
        for i in 0..20 {
            tracker.note_next(Some(Path::new(&format!("{i}.flac"))), true);
        }
        assert_eq!(tracker.auto_dj_next.len(), AUTO_DJ_REMEMBERED);
        assert!(tracker.take_auto_dj(Path::new("19.flac")));
        assert!(
            !tracker.take_auto_dj(Path::new("0.flac")),
            "en eskisi düştü"
        );
    }

    #[test]
    fn geri_bildirim_calan_dinlemenin_kaydina_yazilir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        assert_eq!(tracker.feedback_for(Path::new("a.flac")), None);
        assert!(tracker.set_feedback(Path::new("a.flac"), 1));
        assert_eq!(tracker.feedback_for(Path::new("a.flac")), Some(1));
        tracker.on_close(
            Some(&obs("a.flac", 30.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].feedback, Some(1));
    }

    #[test]
    fn geri_alinca_sifir_yazilir_ve_baska_sarkiya_gecmez() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        assert!(tracker.set_feedback(Path::new("a.flac"), -1));
        assert!(tracker.set_feedback(Path::new("a.flac"), 0));
        // Çalmayan şarkıya yazılamaz.
        assert!(!tracker.set_feedback(Path::new("b.flac"), 1));
        assert_eq!(tracker.feedback_for(Path::new("b.flac")), None);
        let first = obs("a.flac", 30.0, PlaybackState::Playing);
        open(&mut tracker, 2, "a.flac", Some(&first));
        // Yeni dinleme (aynı şarkı bile olsa) öncekinin geri bildirimini taşımaz.
        assert_eq!(tracker.feedback_for(Path::new("a.flac")), None);
        tracker.on_close(
            Some(&obs("a.flac", 20.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 2, "{records:?}");
        assert_eq!(records[0].feedback, Some(0));
        assert_eq!(records[1].feedback, None);
    }

    #[test]
    fn durdurulan_sarkida_geri_bildirim_yazilamaz() {
        let (mut tracker, _rx) = tracker();
        assert!(!tracker.set_feedback(Path::new("a.flac"), 1));
        open(&mut tracker, 1, "a.flac", None);
        tracker.on_close(
            Some(&obs("a.flac", 30.0, PlaybackState::Playing)),
            EndReason::Stopped,
        );
        assert!(!tracker.set_feedback(Path::new("a.flac"), 1));
    }

    #[test]
    fn begenilen_kisa_dinleme_de_yazilir() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        assert!(tracker.set_feedback(Path::new("a.flac"), 1));
        // Hiç duyulmadan kapanır; geri bildirim yoksa yazılmazdı (başka test), varsa yazılır.
        tracker.on_close(
            Some(&obs("a.flac", 0.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].feedback, Some(1));
    }

    #[test]
    fn kisa_dinlemede_yalnizca_begen_ya_da_begenme_yazilir_geri_alma_yazilmaz() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        assert!(tracker.set_feedback(Path::new("a.flac"), 0));
        tracker.on_close(
            Some(&obs("a.flac", 0.1, PlaybackState::Playing)),
            EndReason::Closed,
        );
        assert!(drain(&rx).is_empty());
    }

    #[test]
    fn kisa_geri_bildirim_kaydi_sonraki_dinlemenin_baglamina_girmez() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        let a = obs("a.flac", 40.0, PlaybackState::Playing);
        open(&mut tracker, 2, "b.flac", Some(&a));
        assert!(tracker.set_feedback(Path::new("b.flac"), 1));
        let b = obs("b.flac", 0.2, PlaybackState::Playing);
        open(&mut tracker, 3, "c.flac", Some(&b));
        tracker.on_close(
            Some(&obs("c.flac", 30.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        let records = drain(&rx);
        assert_eq!(records.len(), 3, "{records:?}");
        assert_eq!(records[1].path, "b.flac");
        assert_eq!(records[1].feedback, Some(1));
        // c'nin önceki şarkısı kısa b değil, a'dır.
        assert_eq!(records[2].prev_path.as_deref(), Some("a.flac"));
    }

    #[test]
    fn gecmis_silinince_yazilmamis_geri_bildirim_de_gider() {
        let (mut tracker, rx) = tracker();
        open(&mut tracker, 1, "a.flac", None);
        assert!(tracker.set_feedback(Path::new("a.flac"), 1));
        tracker.clear_feedback();
        assert_eq!(tracker.feedback_for(Path::new("a.flac")), None);
        tracker.on_close(
            Some(&obs("a.flac", 30.0, PlaybackState::Playing)),
            EndReason::Closed,
        );
        assert_eq!(drain(&rx)[0].feedback, None);
    }
}
