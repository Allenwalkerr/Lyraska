//! Kör geçiş testi (M4a) oynatıcıda: kör test (ABX) gibi, çift kurulurken çalan şarkı durur (ses
//! aygıtı teste geçer), test bitince kaldığı yerde duraklatılmış açılır. İki test aynı anda
//! kurulmaz; biri kurulunca öteki kapanır, dönüş noktası ortaktır. Testin kendisi
//! `audio::crossfade_abx`'te.

use super::blind_test::SetupFailure;
use super::{Player, Transition};
use crate::audio::crossfade_abx::{
    CrossfadeAbx, CrossfadeAbxRequest, CrossfadeAbxStatus, PairLabel, PendingAnswer,
    PreparedCrossfadeAbx, WrittenAnswer,
};
use crate::audio::AudioError;

impl Player {
    /// Çifti hazırlar (oynatıcının kilidi altında; arayüz komutu hazırlığı kilit dışında yapar)
    /// ve kurar.
    pub fn crossfade_abx_start(
        &mut self,
        request: &CrossfadeAbxRequest,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        self.crossfade_abx_install(CrossfadeAbx::prepare(request))
    }

    /// Kilit dışında hazırlanmış çifti kurar. Hazırlık başarısızsa (ör. planı yapılamadı) şarkı
    /// kesilmez; süren bir test (kör test ya da önceki çift) varsa kapanır ve sakladığı şarkı
    /// kaldığı yerde geri gelir.
    ///
    /// Şarkıya dönüşü kilit altında yapar; arayüz komutu
    /// [`Self::begin_crossfade_abx_install_unless_closed`] kullanır.
    pub fn crossfade_abx_install(
        &mut self,
        prepared: Result<PreparedCrossfadeAbx, AudioError>,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        self.begin_crossfade_abx_install(prepared)
            .map_err(|failure| self.resume_now(failure))
    }

    /// [`Self::crossfade_abx_install`]'ın kilit altındaki adımı: kurulamazsa test kapanır, şarkıya
    /// dönüş geçişi kilit dışında hazırlanmak üzere döner ([`SetupFailure`]).
    pub fn begin_crossfade_abx_install(
        &mut self,
        prepared: Result<PreparedCrossfadeAbx, AudioError>,
    ) -> Result<CrossfadeAbxStatus, SetupFailure> {
        // Her kurulum yeni dönem: daha eski bir hazırlık bu çiftin yerine geçmez.
        self.listening_epoch += 1;
        self.abx = None;
        self.crossfade_abx = None;
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return Err(self.fail_setup(error)),
        };
        self.suspend_for_listening_test();
        match prepared.start() {
            Ok(test) => {
                let status = test.status();
                self.crossfade_abx = Some(test);
                Ok(status)
            }
            // Ses aygıtı açılamadı: test kapanır, şarkı kaldığı yerde geri gelir (kilit dışında).
            Err(error) => Err(self.fail_setup(error)),
        }
    }

    /// Dinleme dönemi: kilit dışında hazırlığa başlarken okunur.
    pub fn listening_epoch(&self) -> u64 {
        self.listening_epoch
    }

    /// [`Self::crossfade_abx_install`], ama hazırlık sürerken dinleme dönemi değiştiyse (test
    /// kapatıldı, şarkı açıldı, ABX ya da başka bir çift kuruldu) çift kurulmaz: eski hazırlık
    /// kullanıcının arada yaptığını bozmasın (şarkıyı durdurmasın, ABX'i kapatmasın).
    pub fn crossfade_abx_install_unless_closed(
        &mut self,
        prepared: PreparedCrossfadeAbx,
        epoch_at_start: u64,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        self.begin_crossfade_abx_install_unless_closed(prepared, epoch_at_start)
            .map_err(|failure| self.resume_now(failure))
    }

    /// [`Self::crossfade_abx_install_unless_closed`]'ın kilit altındaki adımı: şarkıya dönüş
    /// gerekirse geçişi kilit dışında hazırlanmak üzere döner ([`SetupFailure`]).
    pub fn begin_crossfade_abx_install_unless_closed(
        &mut self,
        prepared: PreparedCrossfadeAbx,
        epoch_at_start: u64,
    ) -> Result<CrossfadeAbxStatus, SetupFailure> {
        if self.listening_epoch != epoch_at_start {
            return Err(SetupFailure {
                error: AudioError::CrossfadeAbx(
                    "çift kurulmadı: hazırlık sürerken test kapatıldı ya da başka bir şey çalmaya başladı; çifti yeniden hazırlayın."
                        .to_owned(),
                ),
                resume: None,
            });
        }
        self.begin_crossfade_abx_install(Ok(prepared))
    }

    /// "1"i ya da "2"yi çalar (aynı konumdan).
    pub fn crossfade_abx_select(&mut self, label: PairLabel) -> CrossfadeAbxStatus {
        if let Some(test) = &mut self.crossfade_abx {
            test.select(label);
        }
        self.crossfade_abx_status()
    }

    pub fn crossfade_abx_pause(&mut self) -> CrossfadeAbxStatus {
        if let Some(test) = &mut self.crossfade_abx {
            test.pause();
        }
        self.crossfade_abx_status()
    }

    /// Tercihi kaydeder (yerel sonuç dosyasına, bir kez): üç adım bir arada. Dosyaya kilit
    /// altında yazar; arayüz komutu [`Self::crossfade_abx_begin_answer`] ve
    /// [`Self::crossfade_abx_finish_answer`] ile yazmayı kilit dışında yapar. Kayıt yazılamazsa
    /// hata.
    pub fn crossfade_abx_answer(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        match self.crossfade_abx_begin_answer(preference, familiar) {
            Some(pending) => self.crossfade_abx_finish_answer(pending.write()),
            None => Ok(self.crossfade_abx_status()),
        }
    }

    /// Yanıtın kilit altındaki ilk adımı: kaydı kopyalar (dosyaya dokunmaz). Test yoksa, çift
    /// yanıtlandıysa ya da yanıtı yazılıyorsa `None`. Dönen yanıt kilit dışında yazılır
    /// ([`PendingAnswer::write`]).
    pub fn crossfade_abx_begin_answer(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
    ) -> Option<PendingAnswer> {
        self.crossfade_abx
            .as_mut()
            .and_then(|test| test.begin_answer(preference, familiar))
    }

    /// Yanıtın kilit altındaki son adımı: yazılan kaydı kurulu çifte işler. Test arada kapandıysa
    /// kayıt dosyada kalır, durum değişmez. Yazma başarısızsa hata (çift yeniden yanıtlanabilir).
    pub fn crossfade_abx_finish_answer(
        &mut self,
        written: WrittenAnswer,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        match &mut self.crossfade_abx {
            Some(test) => test.finish_answer(written)?,
            None => written.into_result()?,
        }
        Ok(self.crossfade_abx_status())
    }

    /// Testi kapatır; test başlarken çalan şarkı kaldığı yerde duraklatılmış açılır.
    pub fn crossfade_abx_stop(&mut self) -> CrossfadeAbxStatus {
        if let Some(transition) = self.begin_crossfade_abx_stop() {
            // Açılamazsa (ör. dosya silindi) hata durumu gösterilir; test yine kapanır.
            let _ = self.install(Self::prepare(transition));
        }
        CrossfadeAbxStatus::inactive()
    }

    /// Kapatmanın kilit altındaki adımı (hiç beklemez); ses aygıtını açmak kilit dışında.
    pub fn begin_crossfade_abx_stop(&mut self) -> Option<Transition> {
        self.begin_abx_stop()
    }

    pub fn crossfade_abx_status(&self) -> CrossfadeAbxStatus {
        self.crossfade_abx
            .as_ref()
            .map_or_else(CrossfadeAbxStatus::inactive, CrossfadeAbx::status)
    }
}
