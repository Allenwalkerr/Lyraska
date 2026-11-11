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
        let ended = self.state() == PlaybackState::Ended && self.abx.is_none() && !self.shut_down;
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
        let unchanged = self.transition_seq == seq
            && self.state() == PlaybackState::Ended
            && self.next_path.as_deref() == Some(path);
        unchanged.then(|| self.begin_transition(path, true, None))
    }

    /// Çekirdeğin hazırladığı şarkıyı takar. Geçiş başarılıysa boşluksuz geçiş sayacı artar: aynı
    /// şarkı art arda çalınca yol değişmez, arayüz çekirdeğin sıradakine geçtiğini buradan anlar.
    pub(super) fn install_auto_advance(
        &mut self,
        prepared: Prepared,
    ) -> Result<TrackInfo, AudioError> {
        let info = self.install(prepared)?;
        self.gapless_base += 1;
        Ok(info)
    }
}

/// Oturum bittiyse ve sıradaki şarkı bildirilmişse onu açar (bkz. modül başı). Arayüzden bağımsız
/// bir iş parçacığı düzenli çağırır. Bir şarkı açıldıysa `true`. Oynatıcı kilidi yalnızca kısa
/// adımlarda tutulur; dosyayı yoklama, ön dolum ve ses aygıtını açma kilit dışındadır.
pub fn advance_ended(player: &Mutex<Player>, grace: Duration) -> bool {
    let target = match player.lock() {
        Ok(mut player) => player.auto_advance_target(grace),
        Err(_) => return false,
    };
    let Some((seq, path)) = target else {
        return false;
    };
    // Açılamayan dosya oturumu yerinde bırakır (arayüzün açışıyla aynı kural); denemeyi
    // arayüz sürdürür (şarkıyı atlar, hatayı gösterir).
    if let Err(error) = Decoder::open(&path) {
        diagnostics::error(&format!(
            "Sıradaki şarkı kendiliğinden açılamadı ({}): {error}",
            path.display()
        ));
        return false;
    }
    let transition = match player.lock() {
        Ok(mut player) => player.begin_auto_advance(seq, &path),
        Err(_) => return false,
    };
    let Some(transition) = transition else {
        return false;
    };
    let prepared = Player::prepare(transition);
    let installed = match player.lock() {
        Ok(mut player) => player.install_auto_advance(prepared),
        Err(_) => return false,
    };
    match installed {
        Ok(_) => true,
        Err(error) => {
            diagnostics::error(&format!(
                "Sıradaki şarkı kendiliğinden açılamadı ({}): {error}",
                path.display()
            ));
            false
        }
    }
}
