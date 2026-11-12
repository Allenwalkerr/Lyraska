//! Kör geçiş testi (M4a) oynatıcıda: kör test (ABX) gibi, çift kurulurken çalan şarkı durur (ses
//! aygıtı teste geçer), test bitince kaldığı yerde duraklatılmış açılır. İki test aynı anda
//! kurulmaz; biri kurulunca öteki kapanır, dönüş noktası ortaktır. Testin kendisi
//! `audio::crossfade_abx`'te.

use super::{Player, Transition};
use crate::audio::crossfade_abx::{
    CrossfadeAbx, CrossfadeAbxRequest, CrossfadeAbxStatus, PairLabel, PreparedCrossfadeAbx,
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
    pub fn crossfade_abx_install(
        &mut self,
        prepared: Result<PreparedCrossfadeAbx, AudioError>,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        self.abx = None;
        self.crossfade_abx = None;
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.crossfade_abx_stop();
                return Err(error);
            }
        };
        self.suspend_for_listening_test();
        match prepared.start() {
            Ok(test) => {
                let status = test.status();
                self.crossfade_abx = Some(test);
                Ok(status)
            }
            Err(error) => {
                // Ses aygıtı açılamadı: şarkı kaldığı yerde geri gelir.
                self.crossfade_abx_stop();
                Err(error)
            }
        }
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

    /// Tercihi kaydeder (yerel sonuç dosyasına, bir kez). Kayıt yazılamazsa hata.
    pub fn crossfade_abx_answer(
        &mut self,
        preference: PairLabel,
    ) -> Result<CrossfadeAbxStatus, AudioError> {
        if let Some(test) = &mut self.crossfade_abx {
            test.answer(preference)?;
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
