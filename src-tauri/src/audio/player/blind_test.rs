//! Kör dinleme testi (ABX) oynatıcıda: test kurulurken çalan şarkı durur (ses aygıtı teste
//! geçer), test bitince kaldığı yerde duraklatılmış açılır. Testin kendisi `audio::abx`'te.

use super::{Player, Prepared, Transition};
use crate::audio::abx::{AbxChoice, AbxRequest, AbxSource, AbxStatus, AbxTest, PreparedAbx};
use crate::audio::AudioError;

/// Kurulamayan kör test (ABX ya da kör geçiş testi): neden ve, test başlarken bir şarkı çalıyorduysa,
/// o şarkıya dönüş geçişi. Dönüş (dosyayı açmak, ses aygıtını açmak) oynatıcının kilidi **dışında**
/// hazırlanır ([`Player::prepare`]) ve [`Player::finish_failed_setup`] ile kilit altında takılır:
/// ses aygıtı açılamadığında (aygıt çıkarıldı, özel modda meşgul) komutlar ve görseller dönüş
/// boyunca beklemez.
pub struct SetupFailure {
    pub error: AudioError,
    pub resume: Option<Box<Transition>>,
}

impl Player {
    /// Kör dinleme testini kurar. Çalan şarkı durur (ses aygıtı teste geçer); test bitince
    /// kaldığı yerde duraklatılmış açılır.
    pub fn abx_start(&mut self, request: &AbxRequest) -> Result<AbxStatus, AudioError> {
        self.abx_install(AbxTest::prepare(request))
    }

    /// Hazırlığı (uzun sürebilir: iki dosya çözülür, hizalanır) oynatıcının kilidi **dışında**
    /// yapılmış testi kurar; görseller ve durum sorguları hazırlık boyunca beklemez (#81).
    /// Hazırlık başarısızsa şarkı kesilmez; süren bir test yeniden kuruluyorduysa o test kapanır
    /// ve sakladığı şarkı kaldığı yerde geri gelir.
    ///
    /// Şarkıya dönüşü kilit altında yapar; arayüz komutu [`Self::begin_abx_install`] kullanır.
    pub fn abx_install(
        &mut self,
        prepared: Result<PreparedAbx, AudioError>,
    ) -> Result<AbxStatus, AudioError> {
        self.begin_abx_install(prepared)
            .map_err(|failure| self.resume_now(failure))
    }

    /// [`Self::abx_install`]'ın kilit altındaki adımı (ses aygıtını yalnızca testin kendisi için
    /// açar): kurulamazsa test kapanır ve şarkıya dönüş geçişi kilit dışında hazırlanmak üzere
    /// döner ([`SetupFailure`]).
    pub fn begin_abx_install(
        &mut self,
        prepared: Result<PreparedAbx, AudioError>,
    ) -> Result<AbxStatus, SetupFailure> {
        self.listening_epoch += 1;
        self.abx = None;
        // Kör geçiş testi açıksa kapanır (dönüş noktası korunur: test bitince o şarkıya dönülür).
        self.crossfade_abx = None;
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return Err(self.fail_setup(error)),
        };
        self.suspend_for_listening_test();
        match prepared.start() {
            Ok(test) => {
                let status = test.status();
                self.abx = Some(test);
                Ok(status)
            }
            // Ses aygıtı açılamadı: test kapanır, şarkı kaldığı yerde geri gelir (kilit dışında).
            Err(error) => Err(self.fail_setup(error)),
        }
    }

    /// Kurulamayan testi kapatır (kilit altında, beklemeden); dönüş geçişi kilit dışında
    /// hazırlanmak üzere döner.
    pub(super) fn fail_setup(&mut self, error: AudioError) -> SetupFailure {
        SetupFailure {
            error,
            resume: self.begin_abx_stop().map(Box::new),
        }
    }

    /// Kurulamayan testin son adımı (kilit altında, beklemeden): kilit dışında hazırlanan dönüş
    /// takılır. Şarkıya da dönülemezse (ör. dosya silindi, aygıt hiç yok) oynatıcı hata durumunda
    /// kalır ve dönen hata ikisini birden söyler.
    pub fn finish_failed_setup(
        &mut self,
        error: AudioError,
        resumed: Option<Prepared>,
    ) -> AudioError {
        match resumed.map(|prepared| self.install(prepared)) {
            Some(Err(resume)) => AudioError::TestNoResume {
                error: Box::new(error),
                resume: Box::new(resume),
            },
            _ => error,
        }
    }

    /// Dönüşü kilit altında yapan kısa yol (testler ve kilidi zaten tutan çağıranlar).
    pub(super) fn resume_now(&mut self, failure: SetupFailure) -> AudioError {
        let SetupFailure { error, resume } = failure;
        let resumed = resume.map(|transition| Self::prepare(*transition));
        self.finish_failed_setup(error, resumed)
    }

    /// Kör test (ABX ya da kör geçiş testi) ses aygıtını alırken: çalan şarkı (ya da açılmakta
    /// olan) dönüş noktası olarak saklanır ve oturum kapanır.
    pub(super) fn suspend_for_listening_test(&mut self) {
        // Kilit dışında hazırlanan bir şarkı geçişi sürüyorsa iptal edilir: kurulduğunda oturumunu
        // kendisi kapatır (daha yeni bir geçiş var sayar), kör testle üst üste çalmaz. Test bitince
        // dönülecek şarkı, açılmakta olan şarkıdır.
        let pending = self.pending.take();
        if pending.is_some() {
            self.transition_seq += 1;
            self.gate.begin(self.transition_seq);
        }
        if self.abx_resume.is_none() {
            self.abx_resume = self
                .session
                .as_ref()
                .map(|s| {
                    let (track, position) = s.now_playing();
                    (track.path, position)
                })
                .or_else(|| pending.map(|p| (p.path, p.position_secs)));
        }
        // Ses aygıtında başka oturum kalmasın: süren hazırlık biter, takılmamış oturum kısılır
        // (RTS-01'in kör test ayağı).
        self.gate.quiesce();
        // Dinleme bitmez, durur: test bitince şarkı kaldığı yerden sürer.
        self.listening_suspended();
        self.close_session();
    }

    /// Kör test ya da kör geçiş testi kurulu mu (ses aygıtı testte).
    pub(super) fn listening_test_active(&self) -> bool {
        self.abx.is_some() || self.crossfade_abx.is_some()
    }

    /// Testte A, B ya da X'i çalar.
    pub fn abx_select(&mut self, choice: AbxChoice) -> AbxStatus {
        if let Some(test) = &mut self.abx {
            test.select(choice);
        }
        self.abx_status()
    }

    pub fn abx_pause(&mut self) -> AbxStatus {
        if let Some(test) = &mut self.abx {
            test.pause();
        }
        self.abx_status()
    }

    /// "X, A'dır" ya da "X, B'dir".
    pub fn abx_answer(&mut self, guess: AbxSource) -> AbxStatus {
        if let Some(test) = &mut self.abx {
            test.answer(guess);
        }
        self.abx_status()
    }

    /// Testi kapatır; test başlarken çalan şarkı kaldığı yerde duraklatılmış açılır.
    pub fn abx_stop(&mut self) -> AbxStatus {
        if let Some(transition) = self.begin_abx_stop() {
            // Açılamazsa (ör. dosya silindi) hata durumu gösterilir; test yine kapanır.
            let _ = self.install(Self::prepare(transition));
        }
        AbxStatus::inactive()
    }

    /// Testi kapatmanın kilit altındaki adımı (hiç beklemez): şarkıya dönülecekse geçiş başlar;
    /// ses aygıtını açmak kilit dışında yapılır (`commands::abx_stop`).
    /// Kör geçiş testi de bununla kapanır: iki test aynı anda kurulmaz, ikisi de aynı şarkıya döner.
    pub fn begin_abx_stop(&mut self) -> Option<Transition> {
        self.listening_epoch += 1;
        self.abx = None;
        self.crossfade_abx = None;
        let (path, position) = self.abx_resume.take()?;
        Some(self.begin_transition(&path, false, Some(position)))
    }

    pub fn abx_status(&self) -> AbxStatus {
        self.abx
            .as_ref()
            .map_or_else(AbxStatus::inactive, AbxTest::status)
    }
}
