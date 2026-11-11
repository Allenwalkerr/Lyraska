//! Aygıt arabelleğini halka tampondan dolduran gerçek zamanlı kısım.
//!
//! Bu kod ses çıkış iş parçacığında çalışır. Kurallar: bellek ayırma yok,
//! kilit bekleme yok, dosya erişimi yok, panic yok.

use std::sync::Arc;

use rtrb::Consumer;

use super::bass::BassProcessor;
use super::crossfade::CrossfadeControl;
use super::crossfeed::{CrossfeedControl, CrossfeedProcessor};
use super::eq::{EqControl, EqProcessor};
use super::limiter::Limiter;
use super::normalize::{AlbumGains, Leveler, LoudnessControl, TrackLevels};
use super::peq::{PeqControl, PeqProcessor};
use super::Sample;

/// Ses işlemenin ayarları: oynatıcı boyunca aynı olanlar (ekolayzer, kulaklık düzeltmesi,
/// eşitleme ayarı) ve oturuma ait olanlar (şarkı seviyeleri, bit-perfect). Hepsi kilitsiz
/// okunur.
#[derive(Debug, Clone)]
pub struct RenderControls {
    pub eq: Arc<EqControl>,
    pub headphone: Arc<PeqControl>,
    /// Kullanıcının elle parametrik ekolayzeri.
    pub parametric: Arc<PeqControl>,
    /// Crossfeed (yalnızca stereo).
    pub crossfeed: Arc<CrossfeedControl>,
    pub loudness: Arc<LoudnessControl>,
    pub levels: Arc<TrackLevels>,
    /// Bulunmuş albüm değerleri: oturum ilk şarkının değerini ses başlamadan yazar.
    pub album_gains: Arc<AlbumGains>,
    /// Akıllı geçişin süresi. Ses iş parçacığı okumaz: karıştırma çözme tarafında yapılır.
    pub crossfade: Arc<CrossfadeControl>,
    /// Bit-perfect oturum: ses hiç işlenmez (yalnızca duraklatma geçişi ve taşma koruması,
    /// o da tam ölçeğe kadar olan sese dokunmaz).
    pub bit_perfect: bool,
}

impl Default for RenderControls {
    /// Sesi hiç değiştirmeyen ayarlar (ekolayzer düz, düzeltme, crossfeed ve eşitleme kapalı).
    fn default() -> Self {
        Self {
            eq: Arc::default(),
            headphone: Arc::default(),
            parametric: Arc::default(),
            crossfeed: Arc::default(),
            loudness: Arc::new(LoudnessControl::new(false)),
            levels: Arc::new(TrackLevels::new()),
            album_gains: Arc::default(),
            crossfade: Arc::default(),
            bit_perfect: false,
        }
    }
}

/// Duraklat/devam geçişinin süresi. Ani kesilme "tık" sesine yol açar.
pub const FADE_SECONDS: f64 = 0.010;
/// Eşitleme açıkken ilk ses, şarkının ses yüksekliği ölçümü (ya da erken tahmini) gelene kadar
/// en fazla bu kadar bekletilir: seviye ilk örnekten doğru olsun. Önbellekteki şarkılarda ve
/// sarmada ölçüm zaten hazırdır, hiç beklenmez; yeni bir şarkıda kısa şarkıların ölçümü ya da
/// uzunların erken tahmini (ilk 5 sn) genellikle bu sürede gelir. Gelmezse şarkı tipik bir kayıt
/// varsayımıyla başlar ve ölçüm gelince kazanç 1,5 sn'de yumuşakça düzelir (SES-04).
const LOUDNESS_WAIT_SECONDS: f64 = 0.15;

/// Bir doldurma turunun sonucu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOutcome {
    /// Halka tampondan alınan kare sayısı (kare = her kanaldan bir örnek).
    pub frames_consumed: usize,
    /// Çalıyor olması gerekirken veri yetişmediği için sessizlikle doldurulan kare sayısı.
    pub frames_missing: usize,
}

/// Halka tampondaki 64-bit örnekleri ekolayzerden ve taşma korumasından geçirip aygıt
/// arabelleğine (−1..1, 64-bit) yazar; aygıtın biçimine çevirme çıkışta yapılır.
pub struct Renderer {
    channels: usize,
    /// Anlık kazanç (0 = sessiz, 1 = tam).
    gain: f64,
    /// Her karede kazancın değiştiği miktar.
    fade_step: f64,
    eq: EqProcessor,
    /// Bas düğmesi ve küçük hoparlör bası (ekolayzerin ayarlarından).
    bass: BassProcessor,
    headphone: PeqProcessor,
    parametric: PeqProcessor,
    /// Kulaklıkta hoparlörden dinler gibi: orta ses aynen, yan ses süzülür.
    crossfeed: CrossfeedProcessor,
    /// Ses yüksekliği eşitlemesi ve ekolayzerin taşma koruması.
    leveler: Leveler,
    levels: Arc<TrackLevels>,
    loudness: Arc<LoudnessControl>,
    sample_rate: u32,
    /// İlk sesten önce ölçüm için daha ne kadar beklenebilir (kare); 0: çalıyor.
    wait_frames: usize,
    /// Bit-perfect: kulaklık düzeltmesi, ekolayzer ve eşitleme atlanır.
    bit_perfect: bool,
    limiter: Limiter,
    /// Bir karelik çalışma alanı (bellek bir kez ayrılır).
    frame: Vec<Sample>,
}

impl Renderer {
    pub fn new(channels: usize, sample_rate: u32, controls: RenderControls) -> Self {
        let fade_frames = (FADE_SECONDS * f64::from(sample_rate)).max(1.0);
        let channels = channels.max(1);
        let leveler = Leveler::new(sample_rate, &controls.levels, controls.loudness.enabled());
        Self {
            channels,
            gain: 0.0,
            fade_step: 1.0 / fade_frames,
            bass: BassProcessor::new(Arc::clone(&controls.eq), channels, sample_rate),
            eq: EqProcessor::new(controls.eq, channels, sample_rate),
            headphone: PeqProcessor::new(controls.headphone, channels, sample_rate),
            parametric: PeqProcessor::new(controls.parametric, channels, sample_rate),
            crossfeed: CrossfeedProcessor::new(controls.crossfeed, channels, sample_rate),
            leveler,
            levels: controls.levels,
            loudness: controls.loudness,
            sample_rate,
            wait_frames: if controls.bit_perfect {
                0
            } else {
                (LOUDNESS_WAIT_SECONDS * f64::from(sample_rate)) as usize
            },
            bit_perfect: controls.bit_perfect,
            // Bit-perfect'te örnekler aynen geçer: sınırlayıcı yalnızca gecikme hattıdır.
            limiter: Limiter::new(channels, sample_rate).with_bypass(controls.bit_perfect),
            frame: vec![0.0; channels],
        }
    }

    /// Taşma korumasının gecikmesi (kare).
    pub fn latency_frames(&self) -> usize {
        self.limiter.latency_frames()
    }

    /// Anlık kazanç (testler ve tanılama için).
    pub fn gain(&self) -> f64 {
        self.gain
    }

    /// `out` arabelleğini doldurur. `out.len()` kanal sayısının katı olmalıdır.
    ///
    /// Duraklatılmışken kazanç yumuşakça sıfıra iner, sonra halka tampondan veri
    /// alınmaz (şarkı kaldığı yerde bekler).
    pub fn render(
        &mut self,
        source: &mut Consumer<Sample>,
        out: &mut [Sample],
        paused: bool,
    ) -> RenderOutcome {
        let target = if paused { 0.0 } else { 1.0 };
        let mut outcome = RenderOutcome::default();
        self.eq.begin_block();
        self.bass.begin_block();
        self.headphone.begin_block();
        self.parametric.begin_block();
        self.crossfeed.begin_block();
        let normalize = self.loudness.enabled();
        if self.wait_frames > 0 {
            if !normalize || self.levels.is_known(0) {
                // Ölçüm geldi: kazanç tahminden değil, ilk örnekten doğru başlar.
                self.wait_frames = 0;
                self.leveler = Leveler::new(self.sample_rate, &self.levels, normalize);
            } else if !paused {
                // Ölçüm bekleniyor: sessizlik yazılır, şarkı yerinde bekler.
                let frames = out.len() / self.channels;
                self.wait_frames = self.wait_frames.saturating_sub(frames);
                for frame in out.chunks_exact_mut(self.channels) {
                    self.frame.fill(0.0);
                    self.write_frame(frame);
                }
                return outcome;
            }
        }
        // Grafik ve parametrik ekolayzerin yükseltmeleri toplanır (en kötü durum: tepeleri aynı
        // frekansta).
        self.leveler.begin_block(
            &self.levels,
            normalize,
            self.eq.boost_db() + self.parametric.boost_db(),
            self.bass.boost(),
        );

        for frame in out.chunks_exact_mut(self.channels) {
            // Sessiz karelerde de taşma korumasının gecikme hattı ilerler: duraklatma
            // anındaki son milisaniyeler de çalınır.
            if paused && self.gain <= 0.0 {
                self.frame.fill(0.0);
                self.write_frame(frame);
                continue;
            }
            // Yarım kare okumamak için bütün kanallar hazır olmalı.
            if source.slots() < self.channels {
                self.frame.fill(0.0);
                self.write_frame(frame);
                if paused {
                    // Veri yokken çıkış zaten sessiz: duraklatma geçişi bitmiş sayılır
                    // (devam edince ses yine yumuşakça açılır).
                    self.gain = 0.0;
                } else {
                    outcome.frames_missing += 1;
                }
                continue;
            }
            for value in self.frame.iter_mut() {
                *value = source.pop().unwrap_or(0.0);
            }
            if self.bit_perfect {
                // Ses işlenmez; çalarken kazanç tam 1 olduğu için örnekler aynen geçer.
                for value in self.frame.iter_mut() {
                    *value *= self.gain;
                }
            } else {
                // Sıra: kulaklık düzeltmesi → parametrik ekolayzer → grafik ekolayzer → bas →
                // crossfeed → eşitleme ve ekolayzerin taşma koruması → ses geçişi → taşma
                // koruması (sınırlayıcı). Crossfeed hiçbir frekansı yükseltmez (|G| ≤ 1): korumaya
                // pay bildirmez; ani yan ses sıçramalarında örnek tepesi biraz aşarsa sınırlayıcı
                // yakalar.
                self.headphone.process_frame(&mut self.frame);
                self.parametric.process_frame(&mut self.frame);
                self.eq.advance_frame();
                for (channel, value) in self.frame.iter_mut().enumerate() {
                    *value = self.eq.process(channel, *value);
                }
                self.bass.process_frame(&mut self.frame);
                self.crossfeed.process_frame(&mut self.frame);
                let level = self.leveler.next_gain(&self.levels, normalize);
                let gain = level * self.gain;
                for value in self.frame.iter_mut() {
                    *value *= gain;
                }
            }
            self.write_frame(frame);
            outcome.frames_consumed += 1;

            // Kayan nokta birikim hatası hedefi bir adım geciktirmesin diye
            // hedefe bir adımdan yakınsa doğrudan hedefe oturt.
            let delta = target - self.gain;
            if delta.abs() <= self.fade_step * (1.0 + 1e-9) {
                self.gain = target;
            } else {
                self.gain += self.fade_step.copysign(delta);
            }
        }
        outcome
    }
}

impl Renderer {
    /// Çalışma alanındaki kareyi taşma korumasından geçirip aygıt arabelleğine yazar.
    fn write_frame(&mut self, out: &mut [Sample]) {
        self.limiter.process_frame(&mut self.frame);
        for (slot, &value) in out.iter_mut().zip(&self.frame) {
            *slot = to_device(value);
        }
    }
}

/// 64-bit iç örneği aygıtın aralığına (−1..1) getirir. Taşma koruması tepeleri zaten
/// sınırın altına indirir; bu kırpma ve geçersiz sayının sessizliğe çevrilmesi yalnızca son
/// güvenlik önlemidir (aygıta asla NaN gitmez).
fn to_device(sample: Sample) -> Sample {
    if sample.is_nan() {
        0.0
    } else {
        sample.clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rtrb::RingBuffer;

    /// 1000 Hz örnekleme: geçiş 10 kare sürer, hesaplar kolay olur.
    const RATE: u32 = 1000;

    fn filled(samples: &[Sample]) -> Consumer<Sample> {
        let (mut producer, consumer) = RingBuffer::new(samples.len().max(1));
        for &s in samples {
            producer.push(s).unwrap();
        }
        consumer
    }

    #[test]
    fn aygita_gecersiz_sayi_gitmez() {
        assert_eq!(to_device(Sample::NAN), 0.0);
        assert_eq!(to_device(Sample::INFINITY), 1.0);
        assert_eq!(to_device(Sample::NEG_INFINITY), -1.0);
        assert_eq!(to_device(0.5), 0.5);
    }

    #[test]
    fn baslangicta_sesi_yumusakca_acar() {
        let mut renderer = Renderer::new(1, RATE, RenderControls::default());
        let mut source = filled(&[0.8; 20]);
        let mut out = [0.0f64; 20];
        let outcome = renderer.render(&mut source, &mut out, false);

        let d = renderer.latency_frames(); // taşma korumasının gecikmesi
        assert_eq!(outcome.frames_consumed, 20);
        assert_eq!(out[0], 0.0); // ilk kare sessiz başlar
        assert!(out[5 + d] > 0.3 && out[5 + d] < 0.5);
        assert_eq!(out[19], 0.8); // geçiş bitti (sınırın altında: aynen)
        assert!(
            out.windows(2).all(|w| w[0] <= w[1]),
            "kazanç yalnızca artmalı"
        );
    }

    #[test]
    fn duraklatinca_yumusakca_susar_ve_veri_tuketmez() {
        let mut renderer = Renderer::new(2, RATE, RenderControls::default());
        let mut source = filled(&[0.5; 200]);
        let mut out = [0.0f64; 40];
        renderer.render(&mut source, &mut out, false); // tam sese ulaş
        assert_eq!(renderer.gain(), 1.0);

        let mut out = [0.0f64; 60]; // 30 kare
        let outcome = renderer.render(&mut source, &mut out, true);
        assert_eq!(
            outcome.frames_consumed, 10,
            "yalnızca geçiş süresince veri alınır"
        );
        assert_eq!(outcome.frames_missing, 0);
        assert!(out[0] > 0.45);
        assert!(out[40..].iter().all(|&s| s == 0.0));

        // Duraklatılmışken tampondaki veri yerinde kalır.
        let before = source.slots();
        renderer.render(&mut source, &mut out, true);
        assert_eq!(source.slots(), before);
    }

    #[test]
    fn devam_edince_kaldigi_yerden_surer() {
        let samples: Vec<Sample> = (0..100).map(|i| f64::from(i) / 100.0).collect();
        let mut renderer = Renderer::new(1, RATE, RenderControls::default());
        let mut source = filled(&samples);
        let mut out = [0.0f64; 30];
        renderer.render(&mut source, &mut out, false);
        renderer.render(&mut source, &mut out, true); // 10 karede susar
        renderer.render(&mut source, &mut out, true);
        assert_eq!(source.slots(), 100 - 30 - 10);

        let outcome = renderer.render(&mut source, &mut out, false);
        assert_eq!(outcome.frames_consumed, 30);
        // İlk kare, duraklatmadan önce kalınan örnektir (0,40), sessiz başlar.
        // Çıkış, taşma korumasının gecikmesi kadar geriden gelir.
        let d = renderer.latency_frames();
        assert_eq!(out[0], 0.0);
        assert!((out[29] - (0.69 - 0.01 * d as f64)).abs() < 1e-6);
    }

    #[test]
    fn duraklatilmisken_veri_yoksa_gecis_bitmis_sayilir() {
        let mut renderer = Renderer::new(1, RATE, RenderControls::default());
        let mut source = filled(&[0.5; 40]);
        let mut out = [0.0f64; 40];
        renderer.render(&mut source, &mut out, false); // tam ses, tampon boşaldı
        assert_eq!(renderer.gain(), 1.0);
        renderer.render(&mut source, &mut out, true);
        assert_eq!(renderer.gain(), 0.0);
    }

    #[test]
    fn veri_yetismezse_sessizlik_yazar_ve_sayar() {
        let mut renderer = Renderer::new(2, RATE, RenderControls::default());
        let mut source = filled(&[0.3; 5]); // 2,5 kare: son yarım kare okunmamalı
        let mut out = [9.0f64; 8];
        let outcome = renderer.render(&mut source, &mut out, false);
        assert_eq!(outcome.frames_consumed, 2);
        assert_eq!(outcome.frames_missing, 2);
        assert_eq!(source.slots(), 1, "yarım kare tamponda kalır");
        // Gecikme hattındaki son veri çıktıktan sonra yalnızca sessizlik gelir.
        let mut out = [9.0f64; 8];
        renderer.render(&mut source, &mut out, false);
        assert!(out.iter().all(|&s| s == 0.0), "{out:?}");
    }

    #[test]
    fn ekolayzer_ses_yolundadir() {
        use crate::audio::eq::{EqSettings, BANDS};
        // Bütün bantlar -12 dB: ses ~-12 dB'ye iner (ön kazanç 0, çünkü yükseltme yok;
        // tasarım sapması ±1 dB içinde).
        let eq = Arc::new(EqControl::new(EqSettings {
            enabled: true,
            gains_db: [-12.0; BANDS],
            ..EqSettings::default()
        }));
        let rate = 48_000;
        let controls = RenderControls {
            eq,
            ..RenderControls::default()
        };
        let mut renderer = Renderer::new(1, rate, controls);
        let w = 2.0 * std::f64::consts::PI * 1000.0 / f64::from(rate);
        let samples: Vec<Sample> = (0..rate).map(|i| (w * f64::from(i)).sin()).collect();
        let mut source = filled(&samples);
        let mut out = vec![0.0f64; rate as usize];
        renderer.render(&mut source, &mut out, false);
        let tail = &out[rate as usize / 2..];
        let rms = (tail.iter().map(|&s| s.powi(2)).sum::<f64>() / tail.len() as f64).sqrt();
        let db = 20.0 * (rms * 2f64.sqrt()).log10();
        assert!((db + 12.0).abs() < 1.0, "{db:.2} dB");
    }

    /// CLAUDE.md kuralı: ses çıkış geri çağrısında bellek ayırma yok. Ekolayzer ve kulaklık
    /// düzeltmesi açıkken, çalarken ayarlar değişirken (filtreler ses iş parçacığında yeniden
    /// tasarlanır), duraklatıp devam ederken ve veri yetişmezken tek bir ayırma bile olmamalı.
    #[test]
    fn ses_yolu_bellek_ayirmaz() {
        use crate::audio::crossfeed::CrossfeedSettings;
        use crate::audio::eq::{EqSettings, BANDS};
        use crate::audio::peq::{FilterKind, HeadphoneProfile, PeqControl, PeqFilter};
        use crate::audio::LoudnessScope;

        // Hazırlık (burada ayırma serbest).
        let rate = 48_000;
        let eq = Arc::new(EqControl::new(EqSettings {
            enabled: true,
            gains_db: [6.0, 5.0, 3.0, 1.0, 0.0, -1.0, 0.0, 2.0, 3.0, 4.0],
            ..EqSettings::default()
        }));
        let headphone = Arc::new(PeqControl::default());
        let profile = HeadphoneProfile {
            name: "Deneme".into(),
            design: Default::default(),
            preamp_db: -4.0,
            filters: vec![
                PeqFilter {
                    kind: FilterKind::LowShelf,
                    freq_hz: 105.0,
                    gain_db: 4.0,
                    q: 0.7,
                },
                PeqFilter {
                    kind: FilterKind::Peaking,
                    freq_hz: 3000.0,
                    gain_db: -3.0,
                    q: 2.0,
                },
                PeqFilter {
                    kind: FilterKind::HighShelf,
                    freq_hz: 10_000.0,
                    gain_db: 2.0,
                    q: 0.7,
                },
            ],
        };
        headphone.set(Some(&profile), true);
        // Elle parametrik ekolayzer (eşlenmiş tasarım: ses iş parçacığında yeniden tasarlanır).
        let parametric = Arc::new(PeqControl::default());
        let user_filters = [
            PeqFilter {
                kind: FilterKind::Peaking,
                freq_hz: 9000.0,
                gain_db: 4.0,
                q: 2.0,
            },
            PeqFilter {
                kind: FilterKind::HighPass,
                freq_hz: 25.0,
                gain_db: 0.0,
                q: 0.7,
            },
        ];
        parametric.set_filters(
            &user_filters,
            0.0,
            4.0,
            crate::audio::peq::DesignMethod::Matched,
            true,
        );
        // Crossfeed açık (yan ses de olsun: sağ kanal sol kanalın yarısı).
        let crossfeed = Arc::new(CrossfeedControl::default());
        crossfeed.set(CrossfeedSettings {
            enabled: true,
            cutoff_hz: 700.0,
            level_db: 6.0,
        });
        let w = 2.0 * std::f64::consts::PI * 220.0 / f64::from(rate);
        let samples: Vec<Sample> = (0..rate * 2)
            .map(|i| 0.9 * (w * f64::from(i / 2)).sin() * if i % 2 == 0 { 1.0 } else { 0.5 })
            .collect();
        let mut source = filled(&samples);
        let loudness = Arc::new(LoudnessControl::new(true));
        let levels = Arc::new(TrackLevels::new());
        let controls = RenderControls {
            eq: eq.clone(),
            headphone: headphone.clone(),
            parametric: parametric.clone(),
            crossfeed: crossfeed.clone(),
            loudness: loudness.clone(),
            levels: levels.clone(),
            album_gains: Arc::default(),
            crossfade: Arc::default(),
            bit_perfect: false,
        };
        let mut renderer = Renderer::new(2, rate, controls.clone());
        // Bit-perfect oturumun yolu da aynı ölçümde.
        let mut bit_perfect = Renderer::new(
            2,
            rate,
            RenderControls {
                bit_perfect: true,
                ..controls
            },
        );
        let mut bit_perfect_source = filled(&samples[..rate as usize]);
        let mut out = vec![0.0f64; 2 * 480]; // 10 ms
        let flat = EqSettings {
            enabled: true,
            gains_db: [0.0; BANDS],
            ..EqSettings::default()
        };
        // Bas düğmesi, derinlik (alt oktav), vuruş ve küçük hoparlör bası da ölçüme girsin.
        let boosted = EqSettings {
            enabled: true,
            gains_db: [12.0; BANDS],
            bass_db: 18.0,
            small_speaker: false,
            bass_depth: 1.0,
            bass_punch: 1.0,
        };
        let small = EqSettings {
            small_speaker: true,
            ..boosted
        };

        // Hazırlık: albüm ölçümü (burada ayırma serbest).
        let album_loud = |lufs: f64, peak: f64| crate::audio::loudness::Loudness {
            integrated_lufs: lufs,
            true_peak_dbtp: peak,
        };

        let info = allocation_counter::measure(|| {
            for block in 0..250 {
                match block {
                    40 => {
                        eq.set(boosted);
                    }
                    60 => levels.set_loudness(
                        0,
                        Some(crate::audio::loudness::Loudness {
                            integrated_lufs: -8.0,
                            true_peak_dbtp: 0.0,
                        }),
                    ),
                    70 => levels.begin_track(70 * 480),
                    // Akıllı geçiş: sınırda kazanç karışımın oranıyla değişir (ses iş parçacığı
                    // oranı sınırı geçerken okur).
                    150 => {
                        levels.begin_blend(140 * 480);
                        levels.set_blend_ratio(2, 2.0);
                    }
                    // Albüm kazancı: albüm kipi, albüm ses yüksekliği ve kapsam (Parça/Albüm/Akıllı)
                    // çalarken değişir; oynatıcı her değişimde `set_album_mode(album_active())` yazar.
                    // Ses iş parçacığı yalnızca bu atomikleri okur (`TrackLevels::level` albüm dalı).
                    20 => {
                        levels.set_album_loudness(0, album_loud(-11.0, -2.0));
                        loudness.set_scope(LoudnessScope::Album);
                        levels.set_album_mode(loudness.album_active());
                    }
                    30 => {
                        loudness.set_scope(LoudnessScope::Smart);
                        loudness.set_album_in_order(true);
                        levels.set_album_mode(loudness.album_active());
                    }
                    55 => {
                        loudness.set_scope(LoudnessScope::Track);
                        levels.set_album_mode(loudness.album_active());
                    }
                    65 => {
                        loudness.set_scope(LoudnessScope::Album);
                        levels.set_album_mode(loudness.album_active());
                    }
                    72 => levels.set_album_loudness(1, album_loud(-9.0, -0.5)),
                    // Geçişin ikinci sınırı (akıllı geçiş, albüm kazancıyla): üst üste binen şarkının
                    // albüm değeri sınırdan sonra gelir.
                    160 => {
                        levels.begin_blend(155 * 480);
                        levels.set_blend_ratio(3, 0.5);
                        levels.set_album_loudness(2, album_loud(-12.0, -3.0));
                    }
                    165 => levels.set_album_loudness(3, album_loud(-7.0, 0.0)),
                    170 => {
                        // Sıra albüm sırasından çıkınca akıllı kapsam albümsüz kazanca döner.
                        loudness.set_scope(LoudnessScope::Smart);
                        loudness.set_album_in_order(false);
                        levels.set_album_mode(loudness.album_active());
                    }
                    // Boşluksuz geçiş, albüm kipi açıkken ve yeni şarkının albümü bilinmezken.
                    180 => {
                        loudness.set_scope(LoudnessScope::Album);
                        levels.set_album_mode(loudness.album_active());
                        levels.begin_track(175 * 480);
                    }
                    190 => levels.set_album_loudness(4, album_loud(-10.0, -1.0)),
                    75 => levels.set_bass_peaks(
                        1,
                        &crate::audio::bass::BassPeaks {
                            shelf_rise_db: [0.5, 1.0, 2.0, 3.0, 4.5, 6.0, 8.0, 10.0, 12.5],
                            octave_band_db: -6.0,
                        },
                    ),
                    85 => {
                        eq.set(small);
                    }
                    80 => headphone.set(Some(&profile), false),
                    95 => parametric.set_compare(true, 1.5),
                    105 => parametric.set_compare(false, 1.5),
                    110 => parametric.set_filters(
                        &user_filters,
                        0.0,
                        4.0,
                        crate::audio::peq::DesignMethod::Rbj,
                        true,
                    ),
                    90 => loudness.set(false),
                    // Crossfeed ayarı çalarken değişir (çapraz geçiş), duraklatılmışken kapanır,
                    // sonra yeniden açılır.
                    115 => crossfeed.set(CrossfeedSettings {
                        enabled: true,
                        cutoff_hz: 570.0,
                        level_db: 1.0,
                    }),
                    125 => crossfeed.set(CrossfeedSettings::default()),
                    145 => crossfeed.set(CrossfeedSettings {
                        enabled: true,
                        cutoff_hz: 1200.0,
                        level_db: 15.0,
                    }),
                    100 => {
                        eq.set(flat);
                    }
                    _ => {}
                }
                let paused = (120..140).contains(&block);
                renderer.render(&mut source, &mut out, paused);
                bit_perfect.render(&mut bit_perfect_source, &mut out, paused);
            }
        });
        // Son bloklarda tampon boşaldı: veri yetişmeme yolu da çalıştı.
        assert_eq!(source.slots(), 0);
        assert_eq!(bit_perfect_source.slots(), 0);
        assert_eq!(
            info.count_total, 0,
            "ses yolu {} kez bellek ayırdı ({} bayt)",
            info.count_total, info.bytes_total
        );
    }

    fn normalizing(levels: &Arc<TrackLevels>) -> RenderControls {
        RenderControls {
            loudness: Arc::new(LoudnessControl::new(true)),
            levels: Arc::clone(levels),
            ..RenderControls::default()
        }
    }

    fn loud() -> crate::audio::loudness::Loudness {
        // −8 LUFS'lik şarkı: eşitleme −6 dB.
        crate::audio::loudness::Loudness {
            integrated_lufs: -8.0,
            true_peak_dbtp: 0.0,
        }
    }

    #[test]
    fn ilk_ses_olcumu_bekler_ve_dogru_seviyeden_baslar() {
        let levels = Arc::new(TrackLevels::new());
        let mut renderer = Renderer::new(1, RATE, normalizing(&levels));
        let mut source = filled(&[0.5; 400]);
        let mut out = [9.0f64; 100];
        let outcome = renderer.render(&mut source, &mut out, false);
        assert_eq!(
            outcome.frames_consumed, 0,
            "ölçüm yokken şarkı yerinde bekler"
        );
        assert_eq!(outcome.frames_missing, 0, "bekleme takılma sayılmaz");
        assert!(out.iter().all(|&s| s == 0.0));
        assert_eq!(source.slots(), 400);

        levels.set_loudness(0, Some(loud()));
        let mut out = [0.0f64; 200];
        let outcome = renderer.render(&mut source, &mut out, false);
        assert_eq!(outcome.frames_consumed, 200);
        // Açılış geçişinden sonra tam −6 dB'de: tahminden düzelme (yavaş kayma) yok.
        let expected = 0.5 * 10f64.powf(-6.0 / 20.0);
        assert!((out[199] - expected).abs() < 1e-6, "{}", out[199]);
        assert!((out[100] - expected).abs() < 1e-6, "{}", out[100]);
    }

    #[test]
    fn olcum_yetismezse_tahmini_seviyeyle_baslar() {
        let levels = Arc::new(TrackLevels::new());
        let mut renderer = Renderer::new(1, RATE, normalizing(&levels));
        let mut source = filled(&[0.5; 1000]);
        let mut out = [0.0f64; 50];
        for _ in 0..3 {
            // En çok 0,15 sn (150 kare) beklenir: önce 0,6 sn'ydi, önbelleksiz her şarkıda
            // duyulur bir sessizlikti (SES-04).
            assert_eq!(
                renderer
                    .render(&mut source, &mut out, false)
                    .frames_consumed,
                0
            );
        }
        let mut out = [0.0f64; 200];
        assert_eq!(
            renderer
                .render(&mut source, &mut out, false)
                .frames_consumed,
            200
        );
        // Tipik kayıt varsayılır (−10 LUFS → −4 dB).
        let expected = 0.5 * 10f64.powf(-4.0 / 20.0);
        assert!((out[199] - expected).abs() < 1e-6, "{}", out[199]);
    }

    #[test]
    fn erken_tahmin_ilk_sesi_baslatir_kesin_olcum_yumusakca_duzeltir() {
        // Uzun şarkıda kesin ölçüm saniyeler sürer; ilk 5 sn'nin tahmini gelince şarkı başlar,
        // kesin ölçüm gelince kazanç 1,5 sn'de kayar (SES-04).
        let levels = Arc::new(TrackLevels::new());
        let mut renderer = Renderer::new(1, RATE, normalizing(&levels));
        let mut source = filled(&[0.4; 12_000]);
        let mut out = [0.0f64; 50];
        assert_eq!(
            renderer
                .render(&mut source, &mut out, false)
                .frames_consumed,
            0
        );
        // Tahmin: −8 LUFS → −6 dB.
        levels.set_loudness_estimate(0, loud());
        let mut out = [0.0f64; 200];
        assert_eq!(
            renderer
                .render(&mut source, &mut out, false)
                .frames_consumed,
            200
        );
        let estimated = 0.4 * 10f64.powf(-6.0 / 20.0);
        assert!((out[199] - estimated).abs() < 1e-6, "{}", out[199]);
        // Kesin ölçüm: −20 LUFS → +6 dB; 1,5 sn zaman sabitiyle oraya kayar, arada sıçrama yok.
        levels.set_loudness(
            0,
            Some(crate::audio::loudness::Loudness {
                integrated_lufs: -20.0,
                true_peak_dbtp: -12.0,
            }),
        );
        let mut last = out[199];
        let mut out = [0.0f64; 100];
        for _ in 0..100 {
            renderer.render(&mut source, &mut out, false);
            for &s in &out {
                assert!((s - last).abs() < 0.02, "sıçrama: {last} → {s}");
                last = s;
            }
        }
        let expected = 0.4 * 10f64.powf(6.0 / 20.0);
        assert!((last - expected).abs() < 2e-3, "{last} ≠ {expected}");
    }

    #[test]
    fn esitleme_kapaliyken_beklemez_ve_ses_aynen_gecer() {
        let levels = Arc::new(TrackLevels::new());
        let controls = RenderControls {
            levels: Arc::clone(&levels),
            ..RenderControls::default()
        };
        let mut renderer = Renderer::new(1, RATE, controls);
        let mut source = filled(&[0.5; 100]);
        let mut out = [0.0f64; 100];
        assert_eq!(
            renderer
                .render(&mut source, &mut out, false)
                .frames_consumed,
            100
        );
        assert_eq!(out[99], 0.5, "kazanç tam 1: bit bit aynı");
        assert!(!levels.is_known(0));
    }

    #[test]
    fn ses_yolu_bozulma_ve_gurultu_eklemez() {
        use crate::audio::eq::{EqSettings, BANDS};
        use crate::audio::peq::{FilterKind, HeadphoneProfile, PeqFilter};
        use crate::audio::test_util::{fit, sine};
        // Bütün doğrusal işlemler açık: kulaklık düzeltmesi, "Bas" ayarı, bas düğmesi,
        // crossfeed, eşitleme. (Küçük hoparlör bası bilerek harmonik ekler; kendi testinde.) Ses yolu doğrusal
        // olmalı: çıkışta tondan başka bir şey (bozulma, gürültü, cızırtı) olmamalı.
        let rate = 48_000u32;
        let mut gains = [0.0; BANDS];
        gains[..4].copy_from_slice(&[4.0, 7.0, 6.0, 2.5]);
        let headphone = Arc::new(PeqControl::default());
        headphone.set(
            Some(&HeadphoneProfile {
                name: "Deneme".into(),
                design: Default::default(),
                preamp_db: -4.0,
                filters: vec![
                    PeqFilter {
                        kind: FilterKind::LowShelf,
                        freq_hz: 105.0,
                        gain_db: 4.0,
                        q: 0.7,
                    },
                    PeqFilter {
                        kind: FilterKind::Peaking,
                        freq_hz: 3000.0,
                        gain_db: -3.0,
                        q: 2.0,
                    },
                ],
            }),
            true,
        );
        let levels = Arc::new(TrackLevels::new());
        levels.set_loudness(
            0,
            Some(crate::audio::loudness::Loudness {
                integrated_lufs: -9.0,
                true_peak_dbtp: -6.0,
            }),
        );
        let crossfeed = Arc::new(CrossfeedControl::default());
        crossfeed.set(crate::audio::crossfeed::CrossfeedSettings {
            enabled: true,
            cutoff_hz: 700.0,
            level_db: 4.5,
        });
        let mut renderer = Renderer::new(
            2,
            rate,
            RenderControls {
                eq: Arc::new(EqControl::new(EqSettings {
                    enabled: true,
                    gains_db: gains,
                    bass_db: 6.0,
                    ..EqSettings::default()
                })),
                headphone,
                parametric: Arc::default(),
                crossfeed: crossfeed.clone(),
                loudness: Arc::new(LoudnessControl::new(true)),
                levels,
                album_gains: Arc::default(),
                crossfade: Arc::default(),
                bit_perfect: false,
            },
        );
        for freq in [100.0, 1000.0, 10_000.0] {
            let frames = rate as usize * 2;
            // Sağ kanal sol kanalın ters işaretli yarısı: yan ses de var, crossfeed çalışır.
            let samples: Vec<Sample> = (0..frames)
                .flat_map(|f| {
                    let x = 0.5 * sine(freq, rate, f);
                    [x, -0.5 * x]
                })
                .collect();
            let mut source = filled(&samples);
            let mut left = Vec::with_capacity(frames);
            let mut out = vec![0.0; 2 * 480];
            while left.len() < frames {
                renderer.render(&mut source, &mut out, false);
                // Paylaşımlı modda aygıta 32-bit kayan nokta gider: o dönüşüm de ölçüme girer.
                left.extend(out.chunks_exact(2).map(|f| f64::from(f[0] as f32)));
            }
            // Açılış ve ayarların yumuşak geçişi bittikten sonrası ölçülür.
            let (amplitude, noise_db) = fit(&left[rate as usize / 2..frames], freq, rate);
            assert!(amplitude > 0.05, "{freq} Hz: ses kayboldu ({amplitude})");
            assert!(
                noise_db < -MAX_PATH_NOISE_DB,
                "{freq} Hz: bozulma + gürültü {noise_db:.1} dB"
            );
        }
    }

    /// Ses yolunun eklediği bozulma ve gürültü en fazla bu kadar olabilir (sinüse göre, dB).
    /// Ölçülen ~−152 dB (32-bit kayan nokta çıkışın sınırı). Karşılaştırma: 24 bitlik
    /// kaydın kendi gürültüsü ~−144 dB, 16 bitliğinki (CD) ~−98 dB.
    const MAX_PATH_NOISE_DB: f64 = 140.0;

    #[test]
    fn bit_perfect_ornekleri_aynen_gecirir() {
        use crate::audio::eq::{EqSettings, BANDS};
        // Ekolayzer +12 dB, kulaklık düzeltmesi ve eşitleme açık: bit-perfect hepsini atlar.
        let eq = Arc::new(EqControl::new(EqSettings {
            enabled: true,
            gains_db: [12.0; BANDS],
            ..EqSettings::default()
        }));
        let levels = Arc::new(TrackLevels::new());
        let controls = RenderControls {
            eq,
            loudness: Arc::new(LoudnessControl::new(true)),
            levels: Arc::clone(&levels),
            bit_perfect: true,
            ..RenderControls::default()
        };
        let mut renderer = Renderer::new(2, RATE, controls);
        // 16 bitlik şarkının örnekleri (çözücünün verdiği biçimde), tam ölçek dahil.
        let samples: Vec<Sample> = (0..400)
            .map(|i| f64::from(((i * 7919) % 65_536 - 32_768) as i16) / 32_768.0)
            .chain([1.0 - 1.0 / 32_768.0, -1.0])
            .collect();
        let mut source = filled(&samples);
        let latency = renderer.latency_frames();
        let mut out = vec![0.0; samples.len() + 2 * latency + 40];
        let outcome = renderer.render(&mut source, &mut out, false);
        assert_eq!(
            outcome.frames_consumed,
            samples.len() / 2,
            "ölçüm beklenmez"
        );
        // Açılış geçişinden (10 kare) sonra örnekler taşma korumasının gecikmesi kadar
        // kayarak, bit bit aynı çıkar.
        let fade = 2 * 10;
        let start = 2 * latency;
        assert_eq!(&out[start + fade..start + samples.len()], &samples[fade..]);
        assert!(!levels.is_known(0));
    }

    /// Bit-perfect oturumda kazanç yalnızca açılış/devam ve duraklatma geçişinde 1'den farklıdır
    /// (`render` sonundaki geçiş adımı). Geçiş sesi yalnızca kısabilir: hiçbir çıkış örneği
    /// girişin genliğini aşmaz, geçiş sessizlikten başlar ve sessizlikte biter. Kazancın her
    /// karedeki değeri el hesabıdır: geçiş 10 kare (1000 Hz'de 10 ms), adım 1/10.
    /// Özel modda duraklatırken ses yükselirse kullanıcının kulağına ve aygıtına zarar verir.
    #[test]
    fn bit_perfect_gecisi_sesi_yalnizca_kisar() {
        let controls = RenderControls {
            bit_perfect: true,
            ..RenderControls::default()
        };
        let mut renderer = Renderer::new(2, RATE, controls);
        let latency = renderer.latency_frames();
        // Sabit genlik, iki işaret: sol +0,5, sağ −0,5.
        let amp = 0.5;
        let samples: Vec<Sample> = (0..100).flat_map(|_| [amp, -amp]).collect();
        let mut source = filled(&samples);
        // 40 kare çalar (10 karede açılır), sonra 30 kare duraklatılır (10 karede susar).
        let mut playing = vec![0.0; 2 * 40];
        let mut pausing = vec![0.0; 2 * 30];
        renderer.render(&mut source, &mut playing, false);
        let outcome = renderer.render(&mut source, &mut pausing, true);
        assert_eq!(outcome.frames_consumed, 10, "susma geçişi 10 kare sürer");
        assert_eq!(renderer.gain(), 0.0);
        let out: Vec<Sample> = playing.into_iter().chain(pausing).collect();
        assert!(
            latency + 50 < out.len() / 2,
            "susmanın sonu çıkışta görünmeli"
        );

        // Değişmez: kazanç ≤ 1 olduğundan |x·g| ≤ |x|. Kayan noktada çarpımın yuvarlaması
        // monotondur (x·g ≤ x·1 = x), bu yüzden tolerans yok.
        for (i, &s) in out.iter().enumerate() {
            assert!(
                s.abs() <= amp,
                "kare {}: {s} girişin genliğini ({amp}) aşıyor",
                i / 2
            );
        }

        // El hesabı: giriş karesi k'nin kazancı açılışta k/10 (k < 10), sonra 1; duraklatmada
        // (giriş karesi 40'tan itibaren) 1 − j/10 (j < 10), sonra 0 ve veri alınmaz. Çıkış
        // sınırlayıcının gecikme hattı kadar geriden gelir; hattın başı sessizdir.
        let gain_at = |input_frame: usize| -> f64 {
            match input_frame {
                k if k < 10 => k as f64 / 10.0,
                k if k < 40 => 1.0,
                k if k < 50 => 1.0 - (k - 40) as f64 / 10.0,
                _ => 0.0,
            }
        };
        for (frame, pair) in out.chunks_exact(2).enumerate() {
            let expected = if frame < latency {
                0.0
            } else {
                amp * gain_at(frame - latency)
            };
            // Kazanç 0,1'lik adımların toplamıdır; 0,1 ikilik tabanda tam yazılamaz, en çok
            // 10 toplamanın yuvarlama birikimi ~1e-15'tir. 1e-12 bunun çok üstünde, ama
            // en küçük geçiş adımının (0,5 · 0,1 = 0,05) çok altında.
            assert!(
                (pair[0] - expected).abs() < 1e-12 && (pair[1] + expected).abs() < 1e-12,
                "kare {frame}: {pair:?}, beklenen ±{expected}"
            );
        }
        // Geçişin arasında ses tam ölçekte, bit bit aynı (kazanç tam 1).
        assert_eq!(out[2 * (latency + 20)], amp);
        // Sessizlikten başlar, sessizlikte biter.
        assert_eq!(out[2 * latency], 0.0);
        assert!(out[2 * (latency + 50)..].iter().all(|&s| s == 0.0));
    }

    /// Crossfeed ses yolunda: tamamen sola kaydırılmış bas sağ kulağa da gider (alçak frekansta
    /// ayar kadar kısık); ortadaki ses (L = R) bütün yoldan bit bit aynı geçer; bit-perfect'te
    /// ve kapalıyken sağ kanal sessiz kalır.
    #[test]
    fn crossfeed_ses_yolunda_ortadaki_ses_ayni_bit_perfectte_atlanir() {
        use crate::audio::crossfeed::CrossfeedSettings;
        use crate::audio::test_util::sine;
        let rate = 48_000u32;
        let crossfeed = Arc::new(CrossfeedControl::default());
        crossfeed.set(CrossfeedSettings {
            enabled: true,
            cutoff_hz: 700.0,
            level_db: 6.0,
        });
        let controls = RenderControls {
            crossfeed: Arc::clone(&crossfeed),
            ..RenderControls::default()
        };
        let frames = rate as usize;
        let run = |controls: RenderControls, samples: &[Sample]| -> Vec<Sample> {
            let mut renderer = Renderer::new(2, rate, controls);
            let mut source = filled(samples);
            let mut out = vec![0.0; samples.len()];
            renderer.render(&mut source, &mut out, false);
            out
        };
        let left_only: Vec<Sample> = (0..frames)
            .flat_map(|f| [0.5 * sine(100.0, rate, f), 0.0])
            .collect();
        let tail = |out: &[Sample], channel: usize| {
            out.chunks_exact(2)
                .skip(frames / 2)
                .map(|f| f[channel].abs())
                .fold(0.0f64, f64::max)
        };

        let out = run(controls.clone(), &left_only);
        let ild = 20.0 * (tail(&out, 0) / tail(&out, 1)).log10();
        assert!((ild - 6.0).abs() < 0.3, "kulaklar arası fark {ild:.2} dB");

        // Ortadaki ses: açılış geçişinden sonra, sınırlayıcının gecikmesi kadar kayarak aynen.
        let center: Vec<Sample> = (0..frames)
            .flat_map(|f| [0.5 * sine(440.0, rate, f); 2])
            .collect();
        let out = run(controls.clone(), &center);
        let latency = Renderer::new(2, rate, controls.clone()).latency_frames();
        let start = 2 * (latency + 480);
        assert_eq!(
            &out[start..],
            &center[start - 2 * latency..center.len() - 2 * latency]
        );

        // Bit-perfect oturumda ve crossfeed kapalıyken sağ kulağa hiçbir şey gitmez.
        let bit_perfect = run(
            RenderControls {
                bit_perfect: true,
                ..controls
            },
            &left_only,
        );
        assert_eq!(tail(&bit_perfect, 1), 0.0);
        crossfeed.set(CrossfeedSettings::default());
        let off = run(
            RenderControls {
                crossfeed,
                ..RenderControls::default()
            },
            &left_only,
        );
        assert_eq!(tail(&off, 1), 0.0);
    }

    #[test]
    fn tasmalari_kirpar() {
        assert_eq!(to_device(1.7), 1.0);
        assert_eq!(to_device(-3.0), -1.0);
        assert_eq!(to_device(0.25), 0.25);
    }

    /// Koruma ekolayzer yükseltmesini sınırlayıcının tavanına (−1 dBTP) göre karşılar: koruma
    /// yetiyorsa sınırlayıcı hiç kısmaz (bas vuruşlarında "pompalama" olmaz). Denetim 3, D1-01:
    /// boşluk 0 dBTP'ye göre hesaplanıyordu, +6 dB'de koruma 5 dB kısıyor, sınırlayıcı her tepede
    /// 1 dB daha kısıyordu.
    #[test]
    fn koruma_yetince_sinirlayici_kismaz() {
        use crate::audio::loudness::Loudness;
        use crate::audio::peq::{DesignMethod, FilterKind, ParametricBand, ParametricSettings};

        let levels = Arc::new(TrackLevels::new());
        levels.set_loudness(
            0,
            Some(Loudness {
                integrated_lufs: -14.0,
                true_peak_dbtp: -1.0,
            }),
        );
        let settings = ParametricSettings {
            enabled: true,
            bands: vec![ParametricBand {
                kind: FilterKind::Peaking,
                freq_hz: 1000.0,
                gain_db: 6.0,
                q: 1.0,
                enabled: true,
            }],
            design: DesignMethod::Rbj,
        };
        let parametric = Arc::new(PeqControl::default());
        parametric.set_filters(
            &settings.filters(),
            0.0,
            settings.boost_db(),
            settings.design,
            true,
        );
        let controls = RenderControls {
            parametric,
            loudness: Arc::new(LoudnessControl::new(true)),
            levels,
            ..RenderControls::default()
        };
        let rate = 48_000u32;
        let mut renderer = Renderer::new(1, rate, controls);
        // −1 dBFS'lik 1 kHz: tepesi şarkının ölçülen gerçek tepesi kadar.
        let amp = 10f64.powf(-1.0 / 20.0);
        let samples: Vec<Sample> = (0..rate)
            .map(|i| amp * crate::audio::test_util::sine(1000.0, rate, i as usize))
            .collect();
        let mut source = filled(&samples);
        let mut out = vec![0.0; rate as usize];
        let mut lowest: Sample = 1.0;
        for chunk in out.chunks_mut(480) {
            renderer.render(&mut source, chunk, false);
            lowest = lowest.min(renderer.limiter.gain());
        }
        let peak = out[rate as usize / 2..]
            .iter()
            .fold(0.0f64, |m, s| m.max(s.abs()));
        assert!(
            lowest > 0.999,
            "koruma varken sınırlayıcı {:.2} dB kıstı",
            20.0 * lowest.log10()
        );
        assert!(
            20.0 * peak.log10() <= super::super::limiter::CEILING_DBTP + 0.05,
            "çıkış tepesi {:.2} dBFS",
            20.0 * peak.log10()
        );
    }
}
