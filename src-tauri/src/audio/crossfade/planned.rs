//! Planlı geçişin saf kısmı (yol haritası P4b): planlayıcının planını ([`TransitionPlan`]) motorun
//! kullandığı biçime çevirme ve geçişin pencerelerini kare cinsinden hesaplama.
//!
//! Planlayıcı zamanları bir şarkının **çalma zamanında** (duvar saati) düşünür: şarkı hızlı
//! çalınıyorsa ölçü daha kısa sürer. Birinci şarkı hep normal hızda çalınır; ama bir geçişte
//! gelen olan şarkı hızlandırılmış kalır (bkz. TASARIM.md 3. bölüm), sonraki geçişte giden o olur.
//! Bu yüzden giden şarkının girdisi hızına göre ölçeklenir ([`scale_for_speed`]) ve plan motora
//! şarkı zamanına çevrilerek verilir ([`EnginePlan::from_plan`]).
//!
//! Motor planı olduğu gibi yapar, yeniden değerlendirmez: güvenlik kuralları planlayıcıdadır.
//! Yalnızca saçma girdiyi (sonlu olmayan sayı, aşırı hız, pencere yok) reddeder.

use crate::audio::transition_plan::{PlanInput, PlanSection, TransitionPlan, TransitionStyle};

/// Motorun kabul ettiği en kısa örtüşme (saniye); planlayıcı en az 4 ölçü (≥ ~5 sn) verir.
pub const MIN_OVERLAP_SECS: f64 = 1.0;
/// Motorun kabul ettiği en uzun örtüşme (saniye). Planlı geçiş akıtılarak karıştırılır (bellek
/// dilim kadar); sınır bellek değil, bir politikadır. Planlayıcının varsayılanı
/// ([`crate::audio::transition_plan::ENGINE_MAX_OVERLAP_SECS`]) budur.
pub const MAX_OVERLAP_SECS: f64 = 60.0;
/// Motorun kabul ettiği hız sapması, planlayıcının tanımıyla simetrik (`max(hız, 1/hız) − 1`):
/// planlayıcı en çok %2 (varispeed) ya da %4 (germe; motorun sınırı %5, pay) verir; fazlası bozuk plandır.
pub const MAX_SPEED_DEVIATION: f64 = 0.05;

/// Hız motorun sınırında mı ([`MAX_SPEED_DEVIATION`]; tam sınır kayan nokta payıyla içeride:
/// `105/100 − 1` 0,05'ten biraz büyük çıkar).
pub fn speed_in_range(speed: f64) -> bool {
    speed.is_finite() && speed > 0.0 && speed.max(1.0 / speed) - 1.0 <= MAX_SPEED_DEVIATION + 1e-9
}

// Derleme zamanı tutarlılık: planlayıcının varsayılan sınırı planlı geçişin sınırının içinde; planlı
// geçiş akıtıldığı için sınırı bellek değil politika belirler ve düz geçişin `MAX_SECONDS`'inden uzundur.
const _: () = {
    use crate::audio::crossfade::MAX_SECONDS;
    use crate::audio::transition_plan::{
        ENGINE_MAX_OVERLAP_SECS, MAX_STRETCH_DIFF, MAX_VARISPEED_DIFF,
    };
    assert!(ENGINE_MAX_OVERLAP_SECS <= MAX_OVERLAP_SECS);
    assert!(MAX_VARISPEED_DIFF <= MAX_SPEED_DEVIATION && MAX_STRETCH_DIFF <= MAX_SPEED_DEVIATION);
    assert!(MIN_OVERLAP_SECS < MAX_SECONDS as f64);
    assert!(MAX_OVERLAP_SECS > MAX_SECONDS as f64);
};

/// Motora verilen plan. Zamanlar: giden/gelen şarkının **şarkı zamanı**; örtüşme **çalma zamanı**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnginePlan {
    /// Giden şarkıda örtüşmenin başladığı an (şarkı saniyesi).
    pub out_at_secs: f64,
    /// Gelen şarkıda girilen an (şarkı saniyesi; gelenin normal hızındaki zamanı).
    pub in_at_secs: f64,
    /// Örtüşmenin süresi (çalma saniyesi).
    pub overlap_secs: f64,
    /// Gelen şarkının hızı (1 = normal; 1,02 = %2 hızlı).
    pub speed: f64,
    /// Giden şarkının bir vuruşu (çalma saniyesi): örtüşme / (ölçü × [`BEATS_PER_BAR`]). Yankılı
    /// çıkış ([`super::echo_out`]) yankıyı buna oturtur.
    pub beat_secs: f64,
}

/// Hizalı plandaki ölçünün vuruş sayısı: planlayıcı 4/4 olmayan şarkıyı hizalamaz
/// (`SafeCause::NotFourFour`), bu yüzden hizalı planın ölçüsü hep 4 vuruştur.
pub const BEATS_PER_BAR: u32 = 4;

/// Bir şarkının akıştaki yerine göre geçişin penceresi (çıkış karesi, aygıt hızında).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Pencerenin başı: şarkının ilk çıkış karesinden (`song_start_secs` anından) sayılır.
    pub start: u64,
    /// Pencerenin uzunluğu.
    pub len: u64,
}

impl EnginePlan {
    /// Planlayıcının planından. `out_speed`: giden şarkının çalma hızı; plan, giden şarkının girdisi
    /// [`scale_for_speed`] ile ölçeklenerek yapıldıysa `out_at_secs` çalma zamanındadır ve şarkı
    /// zamanına burada geri çevrilir. `Safe` planda ya da saçma değerlerde `None` (motor bekletmeli
    /// düz geçişi yapar).
    pub fn from_plan(plan: &TransitionPlan, out_speed: f64) -> Option<Self> {
        if plan.style != TransitionStyle::Aligned {
            return None;
        }
        let speed = plan.varispeed_ratio;
        let engine = Self {
            out_at_secs: plan.out_at_secs * out_speed,
            in_at_secs: plan.in_at_secs,
            overlap_secs: plan.overlap_secs,
            speed,
            beat_secs: plan.overlap_secs / f64::from(plan.bars.max(1) * BEATS_PER_BAR),
        };
        let sane = [
            engine.out_at_secs,
            engine.in_at_secs,
            engine.overlap_secs,
            engine.speed,
            engine.beat_secs,
            out_speed,
        ]
        .iter()
        .all(|x| x.is_finite())
            && engine.out_at_secs >= 0.0
            && engine.in_at_secs >= 0.0
            && (MIN_OVERLAP_SECS..=MAX_OVERLAP_SECS).contains(&engine.overlap_secs)
            && speed_in_range(engine.speed)
            && plan.bars > 0
            && out_speed > 0.0;
        sane.then_some(engine)
    }

    /// Giden şarkıdaki pencere. `song_start_secs`: şarkının dönüştürücüdeki ilk çıkış karesine denk
    /// gelen şarkı zamanı (sarılmışsa sıfırdan farklı); `out_speed`: giden şarkının çalma hızı.
    /// Çıkış noktası şarkının başlangıcından önceyse `None`.
    pub fn window(&self, song_start_secs: f64, out_speed: f64, device_rate: u32) -> Option<Window> {
        if !(out_speed.is_finite() && out_speed > 0.0) || self.out_at_secs < song_start_secs {
            return None;
        }
        let rate = f64::from(device_rate);
        let start = ((self.out_at_secs - song_start_secs) / out_speed * rate).round();
        let len = (self.overlap_secs * rate).round();
        (start.is_finite() && len >= 1.0).then_some(Window {
            start: start as u64,
            len: len as u64,
        })
    }

    /// Gelen şarkıdan pencere boyunca tüketilen süre (şarkı saniyesi): `örtüşme · hız`.
    pub fn consumed_secs(&self) -> f64 {
        self.overlap_secs * self.speed
    }
}

/// Giden şarkının girdisini çalma hızına göre ölçekler: bir şarkı `speed` kat hızlı çalınıyorsa
/// tempo `speed` kat, zamanlar `1/speed` kat (çalma zamanı). Hız 1 ise girdi aynen.
pub fn scale_for_speed(input: &PlanInput, speed: f64) -> PlanInput {
    if !(speed.is_finite() && speed > 0.0) || (speed - 1.0).abs() < 1e-12 {
        return input.clone();
    }
    let time = |t: f64| t / speed;
    PlanInput {
        bpm: input.bpm * speed,
        downbeats: input.downbeats.iter().map(|&t| time(t)).collect(),
        sections: input
            .sections
            .iter()
            .map(|s| PlanSection {
                start: time(s.start),
                end: time(s.end),
                energy: s.energy,
            })
            .collect(),
        drops: input.drops.iter().map(|&t| time(t)).collect(),
        duration_secs: time(input.duration_secs),
        ..input.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::transition_plan::TransitionStyle;

    fn plan(style: TransitionStyle) -> TransitionPlan {
        TransitionPlan {
            style,
            out_at_secs: 100.0,
            in_at_secs: 2.0,
            bars: 16,
            overlap_secs: 30.0,
            varispeed_ratio: 1.01,
            reason: String::new(),
        }
    }

    #[test]
    fn motor_planlayicinin_hiz_sinirindaki_plani_iki_yonde_kabul_eder() {
        use crate::audio::crossfade::TempoMatch;
        use crate::audio::transition_plan::PlanConfig;
        // Planlayıcı tam sınırdaki farkı hizalar (`105/100 − 1`, kayan noktada 0,05'ten biraz
        // büyük); motor aynı planı reddederse oynatıcı planı bırakır, söz verilen geçiş olmaz.
        for tempo in [TempoMatch::Varispeed, TempoMatch::Stretch] {
            let limit = PlanConfig::for_tempo(tempo).max_speed_diff();
            for (a, b) in [
                (100.0, 100.0 * (1.0 + limit)),
                (100.0 * (1.0 + limit), 100.0),
            ] {
                let mut p = plan(TransitionStyle::Aligned);
                p.varispeed_ratio = a / b;
                assert!(
                    EnginePlan::from_plan(&p, 1.0).is_some(),
                    "{tempo:?}: hız {} reddedildi",
                    p.varispeed_ratio
                );
            }
        }
    }

    #[test]
    fn motor_en_uzun_ortusmeyi_kabul_eder_otesini_reddeder() {
        // 64 BPM'de 16 ölçü tam 60 sn: planlayıcının verebileceği en uzun örtüşme.
        let mut p = plan(TransitionStyle::Aligned);
        p.overlap_secs = 64.0 * 60.0 / 64.0;
        assert!(EnginePlan::from_plan(&p, 1.0).is_some());
        p.overlap_secs = MAX_OVERLAP_SECS + 1e-9;
        assert!(EnginePlan::from_plan(&p, 1.0).is_none());
    }

    #[test]
    fn motorun_hiz_denetimi_simetrik_ve_tam_sinirda_kabul_eder() {
        // §6 düzeltmesindeki hata: `|hız − 1| ≤ 0,05` kayan noktada 1,05'i reddediyor, 0,95'i
        // (%5,26) kabul ediyordu. Sınır iki yönde aynı: `hız` ya da `1 / hız`.
        let edge = 1.0 + MAX_SPEED_DEVIATION;
        for speed in [1.0, edge, 1.0 / edge, 105.0 / 100.0, 100.0 / 105.0] {
            assert!(speed_in_range(speed), "{speed} reddedildi");
        }
        for speed in [
            0.95,
            1.0501,
            1.0 / 1.0501,
            0.0,
            -1.0,
            f64::NAN,
            f64::INFINITY,
        ] {
            assert!(!speed_in_range(speed), "{speed} kabul edildi");
        }
    }

    #[test]
    fn motor_sinirlari_planlayicinin_sinirindan_dar_degil() {
        use crate::audio::transition_plan::{PlanConfig, ENGINE_MAX_OVERLAP_SECS};
        // Planlayıcının varsayılan üst sınırı, motorun planlı örtüşme sınırının içinde.
        assert!(PlanConfig::default().max_overlap_secs <= MAX_OVERLAP_SECS);
        assert_eq!(
            PlanConfig::default().max_overlap_secs,
            ENGINE_MAX_OVERLAP_SECS
        );
    }

    #[test]
    fn guvenli_plan_motor_plani_olmaz_hizali_plan_olur() {
        assert_eq!(
            EnginePlan::from_plan(&plan(TransitionStyle::Safe), 1.0),
            None
        );
        let engine = EnginePlan::from_plan(&plan(TransitionStyle::Aligned), 1.0).unwrap();
        assert_eq!(engine.out_at_secs, 100.0);
        assert_eq!(engine.in_at_secs, 2.0);
        assert_eq!(engine.overlap_secs, 30.0);
        assert_eq!(engine.speed, 1.01);
        assert!((engine.consumed_secs() - 30.3).abs() < 1e-12);
        // Vuruş: 30 sn / (ölçü × 4).
        let bars = plan(TransitionStyle::Aligned).bars;
        assert!((engine.beat_secs - 30.0 / f64::from(bars * BEATS_PER_BAR)).abs() < 1e-12);
    }

    #[test]
    fn hizli_calan_gidenin_cikis_noktasi_sarki_zamanina_cevrilir() {
        // Giden %2 hızlı çalıyor: planlayıcı çalma zamanında 100 sn dedi → şarkıda 102 sn.
        let engine = EnginePlan::from_plan(&plan(TransitionStyle::Aligned), 1.02).unwrap();
        assert!((engine.out_at_secs - 102.0).abs() < 1e-9);
        // Pencere yine çalma zamanında 100 sn (şarkı başından): 102 / 1,02.
        let window = engine.window(0.0, 1.02, 48_000).unwrap();
        assert_eq!(window.start, 100 * 48_000);
        assert_eq!(window.len, 30 * 48_000);
    }

    #[test]
    fn pencere_sarilan_sarkinin_basindan_sayilir() {
        let engine = EnginePlan::from_plan(&plan(TransitionStyle::Aligned), 1.0).unwrap();
        let window = engine.window(40.0, 1.0, 44_100).unwrap();
        assert_eq!(window.start, 60 * 44_100);
        // Çıkış noktası şarkının başlangıcından önceyse pencere yok.
        assert_eq!(engine.window(101.0, 1.0, 44_100), None);
        assert_eq!(engine.window(0.0, 0.0, 44_100), None);
        assert_eq!(engine.window(0.0, f64::NAN, 44_100), None);
    }

    #[test]
    fn sacma_plan_reddedilir() {
        let mut p = plan(TransitionStyle::Aligned);
        p.overlap_secs = 0.2;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        p.overlap_secs = 600.0;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        let mut p = plan(TransitionStyle::Aligned);
        p.varispeed_ratio = 1.2;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        let mut p = plan(TransitionStyle::Aligned);
        p.out_at_secs = f64::NAN;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        let mut p = plan(TransitionStyle::Aligned);
        p.in_at_secs = -1.0;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        // Ölçüsüz hizalı plan: vuruş bilinmez.
        let mut p = plan(TransitionStyle::Aligned);
        p.bars = 0;
        assert_eq!(EnginePlan::from_plan(&p, 1.0), None);
        assert_eq!(
            EnginePlan::from_plan(&plan(TransitionStyle::Aligned), 0.0),
            None
        );
    }

    #[test]
    fn hiza_gore_olcekleme_tempoyu_carpar_zamani_boler() {
        let input = PlanInput {
            bpm: 120.0,
            variable_tempo: false,
            meter: 4,
            aksak: false,
            meter_confidence: 0.9,
            downbeats: vec![1.0, 3.0],
            bar_beats: Vec::new(),
            sections: vec![PlanSection {
                start: 0.0,
                end: 100.0,
                energy: 0.5,
            }],
            drops: vec![50.0],
            duration_secs: 200.0,
            lufs: Some(-9.0),
            dj_ready: Some(true),
            grid_residual_ms: Some(5.0),
            bpm_rel_error: 1e-5,
        };
        assert_eq!(scale_for_speed(&input, 1.0), input);
        let scaled = scale_for_speed(&input, 1.25);
        assert!((scaled.bpm - 150.0).abs() < 1e-9);
        assert!((scaled.downbeats[1] - 2.4).abs() < 1e-9);
        assert!((scaled.sections[0].end - 80.0).abs() < 1e-9);
        assert!((scaled.drops[0] - 40.0).abs() < 1e-9);
        assert!((scaled.duration_secs - 160.0).abs() < 1e-9);
        assert_eq!(scaled.meter, 4);
        assert_eq!(scaled.dj_ready, Some(true));
        assert_eq!(scaled.bpm_rel_error, 1e-5);
    }
}
