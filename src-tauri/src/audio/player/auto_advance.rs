//! Boşluksuz olmayan şarkı sonu: çekirdek sıradaki şarkıyı arayüzsüz açar.
//!
//! Sıradaki şarkıya akış kesilmeden geçilemiyorsa (kanal sayısı, bit-perfect'te örnekleme hızı ya
//! da bit derinliği farklı) oturum biter ve sıradaki yeni bir oturumla açılmalıdır. Bunu eskiden
//! yalnızca arayüz yapıyordu: 250 ms'lik yoklamayla bitişi görüp şarkıyı açıyordu. WebView2
//! küçültülmüş ya da gizli pencerede zamanlayıcıları saniyede bire, bir süre sonra dakikada bire
//! düşürür (Tauri'de Windows için kapatma ayarı yok): şarkılar arasında saniyelerce, en kötüsü
//! dakikalarca sessizlik olurdu (DENETIM U2).
//!
//! Burada çekirdek kendi başına açar: arayüzün bildirdiği sıradaki şarkı ([`Player::set_next`])
//! oturum bitmiş ve kısa bir süre (`grace`) kimse açmamışsa açılır. Süre, sağlıklı arayüzün
//! kendisi açmasına yer bırakır (çift açılış, şarkının başında bir kesinti demek olurdu);
//! arayüz yavaşladığında çekirdek araya girer. Hiçbiri ses çıkış geri çağrısına dokunmaz:
//! yoklama ayrı bir iş parçacığında ([`advance_ended`]), açılış arayüzün komutlarıyla aynı geçiş
//! yolundan ([`Player::begin_transition`] → [`Player::prepare`] → [`Player::install`]) yapılır.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{PlaybackState, Player, Prepared, Transition};
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::AudioError;
use crate::diagnostics;
use crate::library::listening::OpenIntent;

/// Çekirdeğin şarkı sonu yoklamasının sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advance {
    /// Yapılacak bir şey yoktu (ya da kullanıcı araya girdi, ya da dosya açılamadı: eski oturum
    /// yerinde, arayüz hatayı kendisi gösterir).
    Idle,
    /// Sıradaki şarkı açıldı ve çalıyor.
    Started,
    /// Eski oturum kapatıldı ama sıradaki şarkı açılamadı (aygıt meşgul ya da yok): çalan şarkı
    /// kalmadı. Arayüze haber verilmeli ki sıradakine geçsin.
    Failed(PathBuf),
}

/// Bir oturumun bitişinin izlenmesi: ne zaman bitti, çekirdek açmayı denedi mi.
pub(super) struct AdvanceWatch {
    /// Bitmiş oturumu kuran geçişin sırası (oturumun kimliği).
    seq: u64,
    since: Instant,
    /// Bu oturum için bir kez denendi: açılamayan şarkı döngüye girmesin.
    tried: bool,
}

impl Player {
    /// Oturum bitmiş, arayüzün bildirdiği sıradaki şarkı var ve bitişin üstünden `grace` geçmişse
    /// o şarkıyı (ve oturumun kimliğini) verir. Her oturum için en çok bir kez döner.
    pub(super) fn auto_advance_target(&mut self, grace: Duration) -> Option<(u64, PathBuf)> {
        // Şarkı sonu ve boşluksuz geçişler arayüz olmadan da dinleme günlüğüne işlenir.
        self.sync_listening();
        let ended = self.state() == PlaybackState::Ended
            && !self.listening_test_active()
            && !self.shut_down;
        let next = self
            .next_path
            .clone()
            .filter(|path| !self.next_already_heard(path));
        let (true, Some(next)) = (ended, next) else {
            self.advance_watch = None;
            return None;
        };
        let seq = self.transition_seq;
        if self
            .advance_watch
            .as_ref()
            .is_none_or(|watch| watch.seq != seq)
        {
            self.advance_watch = Some(AdvanceWatch {
                seq,
                since: Instant::now(),
                tried: false,
            });
        }
        let watch = self.advance_watch.as_mut()?;
        if watch.tried || watch.since.elapsed() < grace {
            return None;
        }
        watch.tried = true;
        Some((seq, next))
    }

    /// Bildirilen sıradaki şarkı boşluksuz geçişle akışa eklenmiş ve çalınmış mı? (Arayüz sonraki
    /// şarkıyı henüz bildirmedi: `next_path` bayat kalır; açılırsa şarkı iki kez çalardı.)
    fn next_already_heard(&self, path: &Path) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.shared.attached_last(path))
    }

    /// Çekirdeğin kendi açışının kilit altındaki ilk adımı. Bu arada oturum ya da sıra değiştiyse
    /// (kullanıcı bir şey yaptı) `None`: kullanıcının komutu önce gelir.
    pub(super) fn begin_auto_advance(&mut self, seq: u64, path: &Path) -> Option<Transition> {
        // Kapanış hazırlığa denk geldiyse yeni oturum açılmaz (kısa ses sızmasın).
        let unchanged = !self.shut_down
            && self.transition_seq == seq
            && self.state() == PlaybackState::Ended
            && self.next_path.as_deref() == Some(path);
        if !unchanged {
            return None;
        }
        // Çekirdeğin her açışı tek sıradakini tüketir: aynı yol art arda gelse ("A, A") ya da arayüz
        // donmuşsa aynı şarkı tekrar tekrar açılmaz. Arayüz sayaç artınca sıradakini yeniden bildirir.
        self.next_path = None;
        // Sıradakinin DJ işareti (arayüz `set_next_from` ile bildirdi): DJ setinin şarkısıysa `AutoDj`.
        let auto_dj = self.listen.take_auto_dj(path);
        self.note_open_context(OpenIntent::Auto, None, auto_dj);
        Some(self.begin_transition(path, true, None))
    }

    /// Çekirdeğin hazırladığı şarkıyı takar. Geçiş başarılıysa boşluksuz geçiş sayacı artar: aynı
    /// şarkı art arda çalınca yol değişmez, arayüz çekirdeğin sıradakine geçtiğini buradan anlar.
    pub(super) fn install_auto_advance(
        &mut self,
        prepared: Prepared,
    ) -> Result<TrackInfo, AudioError> {
        // Sayaç yalnızca oturum gerçekten takılınca artar: kullanıcı araya girip başka şarkı
        // açtıysa (hazırlık eskidi) arayüz "görülmemiş geçiş" sanmasın.
        let installed = prepared.is_current(self.transition_seq);
        let info = self.install(prepared)?;
        if installed {
            self.gapless_base += 1;
        }
        // Kapanış hazırlık sürerken geldiyse takılan oturum hemen kapanır.
        if self.shut_down {
            self.close_session();
        }
        Ok(info)
    }
}

/// Oturum bittiyse ve sıradaki şarkı bildirilmişse onu açar (bkz. modül başı). Arayüzden bağımsız
/// bir iş parçacığı düzenli çağırır. Oynatıcı kilidi yalnızca kısa adımlarda tutulur; dosyayı
/// yoklama, ön dolum ve ses aygıtını açma kilit dışındadır.
pub fn advance_ended(player: &Mutex<Player>, grace: Duration) -> Advance {
    let target = match player.lock() {
        Ok(mut player) => player.auto_advance_target(grace),
        Err(_) => return Advance::Idle,
    };
    let Some((seq, path)) = target else {
        return Advance::Idle;
    };
    // Açılamayan dosya oturumu yerinde bırakır (arayüzün açışıyla aynı kural); denemeyi
    // arayüz sürdürür (şarkıyı atlar, hatayı gösterir).
    if let Err(error) = Decoder::open(&path) {
        diagnostics::error(&format!(
            "Sıradaki şarkı kendiliğinden açılamadı ({}): {error}",
            path.display()
        ));
        return Advance::Idle;
    }
    start_next(player, seq, path)
}

/// Yoklaması geçmiş sıradaki şarkıyı açar: eski oturum kapanır, yenisi hazırlanır ve takılır.
/// Hazırlık ya da takma başarısızsa (aygıt meşgul, özel mod reddi, aygıt yok) çalan şarkı kalmaz;
/// bu `Failed` ile bildirilir (olay gitmezse arayüz `ended`→`error` geçişinde sıradakine geçmez
/// ve sıra donardı). Arayüzün eski `openPath` reddi gibi ele alınır: sıradakini atlar.
pub(super) fn start_next(player: &Mutex<Player>, seq: u64, path: PathBuf) -> Advance {
    let transition = match player.lock() {
        Ok(mut player) => player.begin_auto_advance(seq, &path),
        Err(_) => return Advance::Idle,
    };
    let Some(transition) = transition else {
        return Advance::Idle;
    };
    let prepared = Player::prepare(transition);
    let installed = match player.lock() {
        Ok(mut player) => player.install_auto_advance(prepared),
        Err(_) => return Advance::Idle,
    };
    match installed {
        Ok(_) => Advance::Started,
        Err(error) => {
            diagnostics::error(&format!(
                "Sıradaki şarkı kendiliğinden açılamadı ({}): {error}",
                path.display()
            ));
            Advance::Failed(path)
        }
    }
}
