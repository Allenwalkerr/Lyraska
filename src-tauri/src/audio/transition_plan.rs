//! Akıllı geçiş, planlayıcı (Faz 6, P4a): iki şarkının analizinden geçiş noktaları ve uzunluğu.
//!
//! Saf hesaptır: ses yoluna, motora ve çözme iş parçacığına dokunmaz; motor bağlantısı P4b'dedir.
//! Girdi iki şarkının küçük bir özeti ([`PlanInput`], `SongMap` ve `BeatGrid`'den
//! [`PlanInput::from_analysis`] ile), çıktı [`TransitionPlan`]: geçişin türü, giden şarkıda
//! geçişin başladığı an (`out_at_secs`), gelen şarkıda girilen an (`in_at_secs`), uzunluk (ölçü),
//! gelen şarkının hız oranı ve kullanıcıya gösterilebilir Türkçe gerekçe. Aynı girdi her zaman
//! aynı planı verir.
//!
//! Kurallar (gerekçeler `docs/arastirma/akilli-gecis/TASARIM.md` "2. bölüm: planlayıcı"):
//!
//! 1. **Güvenlik** → [`TransitionStyle::Safe`] (kısa, düz geçiş; P1 motoru): analiz eksik ya da
//!    "DJ'e hazır" değil, değişken tempo, ölçü güveni < 0,5, aksak ölçü, 4/4 değil, tempo farkı
//!    (oktavdan bağımsız) > %8.
//! 2. **Hizalı** → [`TransitionStyle::Aligned`]: giden şarkıda cümle başı (8 ölçünün katı; bölüm
//!    sınırı, drop sonrası ve çıkış bölümü tercih), gelende ilk ölçü başı; uzunluk 16 ölçü
//!    (yoksa 8, en az 4).
//! 3. **Varispeed**: tempo farkı ≤ %2 ise gelen şarkı giden şarkının temposuna çekilir (perde
//!    ≈ 34 sent). Daha büyük farkta (ya da varispeed kapalıyken) örtüşme süresi ≤ 10 ms / fark
//!    olmalıdır, yoksa vuruşlar 10 ms'den fazla kayar: uzunluk bu sınıra kısalır ya da `Safe`.

use crate::analysis::beats::BeatGrid;
use crate::analysis::structure::SongMap;

/// Bundan büyük tempo farkında (oktavdan bağımsız) geçiş `Safe` olur. Raveform'da (B1) ardışık
/// çiftlerin %93,8'inin özgün tempo farkı %8'den azdır: eşik gerçek DJ davranışının büyük
/// çoğunluğunu kapsar, ötesi zaman germe (P6) işidir.
pub const MAX_TEMPO_DIFF: f64 = 0.08;
/// Bu orana kadar fark varispeed ile kapatılır (sahibinin kararı, 7 Kasım 2026). Perde kayması
/// en çok `1200 · log2(1,02)` ≈ 34,3 sent.
pub const MAX_VARISPEED_DIFF: f64 = 0.02;
/// Bundan küçük fark varispeed gerektirmez (oran tam 1 olur, yeniden örnekleme boşuna olmaz).
const NEGLIGIBLE_DIFF: f64 = 1e-4;
/// İki şarkının vuruşları örtüşme boyunca en çok bu kadar (saniye) ayrışabilir.
pub const MAX_DRIFT_SECS: f64 = 0.010;
/// Ölçü güveni bunun altındaysa `Safe` (`SongMap::bars_confident` ile aynı eşik).
pub const MIN_METER_CONFIDENCE: f32 = 0.5;
/// Varsayılan örtüşme (ölçü): B1'de ortanca örtüşme 16,5 ölçü.
pub const DEFAULT_BARS: u32 = 16;
/// Denenen örtüşme uzunlukları, tercih sırasıyla (ölçü). Sonuncusu en kısa hizalı geçiştir.
const BAR_OPTIONS: [u32; 3] = [16, 8, 4];
/// Cümle başı: bu kadar ölçünün katları (8 ölçü).
const PHRASE_BARS: usize = 8;
/// Beklenen ölçüdeki vuruş (yalnızca 4/4 planlanır).
const BEATS_PER_BAR: f64 = 4.0;
/// `Safe` geçişin süresi (saniye); P1 motorunun kabul ettiği en uzun süre (10 sn) içinde.
pub const SAFE_SECONDS: f64 = 5.0;
/// Hizalı geçiş en çok bu kadar sürer (saniye): çok yavaş şarkıda 16 ölçü bir dakikayı aşmasın.
const MAX_OVERLAP_SECS: f64 = 60.0;
/// Giden şarkıda geçiş şarkının ilk yarısında başlamaz: şarkı en az yarısına kadar dinlenir.
const MIN_OUT_FRACTION: f64 = 0.5;

/// Planlayıcının bir şarkı için bilmesi gerekenler.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanInput {
    /// Tempo (vuruş/dakika); geçersizse (≤ 0, sonlu değil) plan `Safe` olur.
    pub bpm: f64,
    /// Tempo şarkı boyunca belirgin değişiyor (`BeatGrid::variable_tempo`).
    pub variable_tempo: bool,
    /// Ölçüdeki vuruş (`SongMap::meter`).
    pub meter: usize,
    /// Aksak ölçü (`SongMap::grouping` boş değil).
    pub aksak: bool,
    /// Ölçü başlarının güveni (0..1).
    pub meter_confidence: f32,
    /// Ölçü başları (saniye, artan).
    pub downbeats: Vec<f64>,
    /// Bölümler (başlangıç ve bitiş saniye, enerji 0..1; zamana göre sıralı).
    pub sections: Vec<PlanSection>,
    /// Güveni yeterli droplar (saniye).
    pub drops: Vec<f64>,
    /// Şarkının süresi (saniye).
    pub duration_secs: f64,
    /// Ses yüksekliği (LUFS). Kazanç dengesi motorda yapılır (`normalize`); planlayıcı bugün
    /// kullanmaz, ileride (P5, stil seçimi) kullanılabilsin diye taşınır.
    pub lufs: Option<f64>,
    /// P3a'nın "DJ'e hazır" bayrağı (sabit tempo, küçük uydurma artığı, güvenilir ölçü). `None`:
    /// bilinmiyor (bugünkü analiz) ve plan engellenmez; `Some(false)`: plan `Safe` olur.
    pub dj_ready: Option<bool>,
    /// P3a'nın ızgara uydurma artığı (ms). Yer ayrıldı; P3a gelince kurala bağlanır.
    pub grid_residual_ms: Option<f64>,
}

/// Bir bölüm (planlayıcının görüşü).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanSection {
    pub start: f64,
    pub end: f64,
    pub energy: f32,
}

impl PlanInput {
    /// Bugünkü analizden doldurur: `SongMap` (ölçü, bölüm, drop), `BeatGrid` (tempo), süre ve
    /// LUFS. P3a'nın alanları (`dj_ready`, `grid_residual_ms`) `None` başlar.
    pub fn from_analysis(
        map: &SongMap,
        grid: &BeatGrid,
        duration_secs: f64,
        lufs: Option<f64>,
    ) -> Self {
        Self {
            bpm: grid.bpm,
            variable_tempo: grid.variable_tempo,
            meter: map.meter,
            aksak: !map.grouping.is_empty(),
            meter_confidence: map.meter_confidence,
            downbeats: map.downbeats.clone(),
            sections: map
                .sections
                .iter()
                .map(|s| PlanSection {
                    start: s.start,
                    end: s.end,
                    energy: s.energy,
                })
                .collect(),
            drops: map.confident_drops().collect(),
            duration_secs,
            lufs,
            dj_ready: None,
            grid_residual_ms: None,
        }
    }
}

/// Geçişin türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionStyle {
    /// Kısa, düz, eşit güçlü geçiş (P1 motoru): hizalama güvenilmez.
    Safe,
    /// Vuruş ve cümle hizalı geçiş.
    Aligned,
}

/// Bir şarkı çifti için geçiş planı.
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionPlan {
    pub style: TransitionStyle,
    /// Giden şarkıda geçişin başladığı an (şarkı saniyesi).
    pub out_at_secs: f64,
    /// Gelen şarkıda girilen an (şarkı saniyesi).
    pub in_at_secs: f64,
    /// Örtüşmenin uzunluğu (giden şarkının ölçüsü cinsinden); `Safe`'te 0.
    pub bars: u32,
    /// Örtüşmenin süresi (giden şarkı zamanında, saniye).
    pub overlap_secs: f64,
    /// Gelen şarkının hız oranı (1 = değişmez, > 1 hızlanır).
    pub varispeed_ratio: f64,
    /// Kullanıcıya gösterilebilir kısa gerekçe.
    pub reason: String,
}

impl TransitionPlan {
    /// Hız oranının perdeye etkisi (sent; 100 sent = yarım ton).
    pub fn pitch_cents(&self) -> f64 {
        1200.0 * self.varispeed_ratio.log2()
    }
}

/// Planlayıcı ayarı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanConfig {
    /// Küçük tempo farkını (≤ %2) hız eşitlemeyle kapat. Kapalıyken yalnızca vuruşların 10 ms'den
    /// fazla kaymayacağı kadar uzun geçiş yapılır.
    pub allow_varispeed: bool,
}

impl Default for PlanConfig {
    fn default() -> Self {
        Self {
            allow_varispeed: true,
        }
    }
}

/// Oktavdan bağımsız tempo ilişkisi: gelen şarkının giden şarkıya en yakın oktavdaki tempo
/// oranı. `ratio` = gelenin çalınacağı hız (giden / gelen, oktav düzeltilmiş); fark = `|ratio − 1|`.
fn tempo_ratio(out_bpm: f64, in_bpm: f64) -> f64 {
    let octave = (out_bpm / in_bpm).log2().round();
    out_bpm / (in_bpm * octave.exp2())
}

/// Türkçe sayı: virgüllü, en çok bir ondalık ("1,6"; tam sayıysa "126").
fn fmt_num(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{}", rounded.round() as i64)
    } else {
        format!("{rounded:.1}").replace('.', ",")
    }
}

fn valid_input(input: &PlanInput) -> bool {
    input.bpm.is_finite()
        && input.bpm > 0.0
        && input.duration_secs.is_finite()
        && input.duration_secs > 0.0
        && !input.downbeats.is_empty()
}

/// `Safe` plan: giden şarkının sonundan ve gelenin başından kısa geçiş.
fn safe_plan(out: &PlanInput, inc: &PlanInput, reason: String) -> TransitionPlan {
    let out_duration = if out.duration_secs.is_finite() {
        out.duration_secs.max(0.0)
    } else {
        0.0
    };
    let in_duration = if inc.duration_secs.is_finite() {
        inc.duration_secs.max(0.0)
    } else {
        0.0
    };
    let overlap = SAFE_SECONDS.min(out_duration).min(in_duration);
    TransitionPlan {
        style: TransitionStyle::Safe,
        out_at_secs: out_duration - overlap,
        in_at_secs: 0.0,
        bars: 0,
        overlap_secs: overlap,
        varispeed_ratio: 1.0,
        reason: format!("Kısa güvenli geçiş: {reason}"),
    }
}

/// Güvenlik kurallarından birine takılan şarkı için neden; yoksa `None`.
fn safety_block(input: &PlanInput, who: &str) -> Option<String> {
    if !valid_input(input) {
        return Some(format!("{who} şarkının analizi eksik"));
    }
    if input.dj_ready == Some(false) {
        return Some(format!("{who} şarkının ızgarası DJ geçişine hazır değil"));
    }
    if input.variable_tempo {
        return Some(format!("{who} şarkının temposu değişiyor"));
    }
    if input.aksak {
        return Some(format!("{who} şarkı aksak ölçüde"));
    }
    if input.meter != 4 {
        return Some(format!("{who} şarkı 4/4 değil"));
    }
    if input.meter_confidence < MIN_METER_CONFIDENCE {
        return Some(format!("{who} şarkının ölçüsü güvenilir değil"));
    }
    None
}

/// Giden şarkıda geçiş başlangıcı adayı.
struct OutCandidate {
    at: f64,
    score: f64,
    tag: &'static str,
}

fn section_starting_at(sections: &[PlanSection], t: f64, tolerance: f64) -> Option<usize> {
    sections
        .iter()
        .position(|s| (s.start - t).abs() <= tolerance)
}

/// Giden şarkıda, `overlap` saniyelik örtüşmenin sığacağı en iyi cümle başı.
fn pick_out_point(out: &PlanInput, overlap: f64) -> Option<OutCandidate> {
    let bar_secs = BEATS_PER_BAR * 60.0 / out.bpm;
    let tolerance = bar_secs / 2.0;
    let last_section = out.sections.len().checked_sub(1);
    let mut best: Option<OutCandidate> = None;
    for (index, &t) in out.downbeats.iter().enumerate() {
        if index % PHRASE_BARS != 0
            || !t.is_finite()
            || t < out.duration_secs * MIN_OUT_FRACTION
            || t + overlap > out.duration_secs
        {
            continue;
        }
        let mut score = t / out.duration_secs;
        if index % (4 * PHRASE_BARS) == 0 {
            score += 1.0;
        } else if index % (2 * PHRASE_BARS) == 0 {
            score += 0.5;
        }
        let mut tag = "cümle başında";
        if let Some(section) = section_starting_at(&out.sections, t, tolerance) {
            score += 3.0;
            tag = "bölüm sınırında";
            let after_drop = section
                .checked_sub(1)
                .and_then(|prev| out.sections.get(prev))
                .is_some_and(|prev| out.drops.iter().any(|&d| d >= prev.start && d < prev.end));
            if after_drop {
                score += 2.0;
                tag = "drop sonrası";
            }
        }
        if let (Some(last), Some(here)) = (
            last_section,
            out.sections
                .iter()
                .position(|s| t >= s.start - tolerance && t < s.end),
        ) {
            let others: Vec<f32> = out.sections[..last].iter().map(|s| s.energy).collect();
            let mean = if others.is_empty() {
                None
            } else {
                Some(others.iter().sum::<f32>() / others.len() as f32)
            };
            let quiet_end = mean.is_some_and(|m| out.sections[last].energy < m);
            if here == last && quiet_end {
                score += 2.0;
                if tag != "drop sonrası" {
                    tag = "çıkış bölümünde";
                }
            }
        }
        // Eşit puanda daha geç olan (şarkının daha çoğu dinlenir): `>=`, artan sırada gezilir.
        if best.as_ref().is_none_or(|b| score >= b.score) {
            best = Some(OutCandidate { at: t, score, tag });
        }
    }
    best
}

/// İki şarkı için geçiş planı. Giden şarkı `out`, gelen `inc`.
pub fn plan_transition(out: &PlanInput, inc: &PlanInput, config: PlanConfig) -> TransitionPlan {
    if let Some(reason) = safety_block(out, "giden").or_else(|| safety_block(inc, "gelen")) {
        return safe_plan(out, inc, reason);
    }

    let ratio = tempo_ratio(out.bpm, inc.bpm);
    let diff = (ratio - 1.0).abs();
    if diff > MAX_TEMPO_DIFF {
        return safe_plan(
            out,
            inc,
            format!(
                "tempo farkı %{} (en çok %{})",
                fmt_num(diff * 100.0),
                fmt_num(MAX_TEMPO_DIFF * 100.0)
            ),
        );
    }

    // Varispeed: fark ≤ %2 ise gelen şarkı giden şarkının temposuna çekilir, kayma kalmaz.
    let use_varispeed =
        config.allow_varispeed && (NEGLIGIBLE_DIFF..=MAX_VARISPEED_DIFF).contains(&diff);
    let varispeed_ratio = if use_varispeed { ratio } else { 1.0 };
    // Varispeed'siz kalan tempo farkı: örtüşme boyunca vuruşlar bu oranda ayrışır.
    let residual = if use_varispeed { 0.0 } else { diff };
    let max_overlap = if residual > 0.0 {
        MAX_DRIFT_SECS / residual
    } else {
        f64::INFINITY
    };

    let bar_secs = BEATS_PER_BAR * 60.0 / out.bpm;
    let in_at = inc.downbeats.first().copied().unwrap_or(0.0);

    let mut drift_blocked = false;
    let mut last_reason = String::from("uygun cümle başı bulunamadı");
    for bars in BAR_OPTIONS {
        let overlap = f64::from(bars) * bar_secs;
        if overlap > MAX_OVERLAP_SECS {
            continue;
        }
        if overlap > max_overlap {
            drift_blocked = true;
            continue;
        }
        // Gelen şarkıdan tüketilen süre hız oranıyla ölçeklenir.
        if in_at + overlap * varispeed_ratio > inc.duration_secs {
            last_reason = String::from("gelen şarkı çok kısa");
            continue;
        }
        let Some(point) = pick_out_point(out, overlap) else {
            continue;
        };
        let mut reason = if use_varispeed {
            format!(
                "{} → {} BPM, %{} hız eşitleme ({} sent), ",
                fmt_num(out.bpm),
                fmt_num(inc.bpm),
                fmt_num(diff * 100.0),
                fmt_num((1200.0 * varispeed_ratio.log2()).abs()),
            )
        } else {
            format!("{} → {} BPM, ", fmt_num(out.bpm), fmt_num(inc.bpm))
        };
        reason.push_str(&format!("{bars} ölçü, {}", point.tag));
        return TransitionPlan {
            style: TransitionStyle::Aligned,
            out_at_secs: point.at,
            in_at_secs: in_at,
            bars,
            overlap_secs: overlap,
            varispeed_ratio,
            reason,
        };
    }

    if drift_blocked && last_reason == "uygun cümle başı bulunamadı" {
        last_reason = format!(
            "tempo farkı %{} hız eşitlemesiz en az {} ölçüde 10 ms'den fazla kayar",
            fmt_num(diff * 100.0),
            BAR_OPTIONS[BAR_OPTIONS.len() - 1]
        );
    }
    safe_plan(out, inc, last_reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4/4, verilen tempoda `bars` ölçülük sentetik şarkı: ölçü başları tam aralıklı, ilk ölçü
    /// başı 0,5 sn'de; sonda düşük enerjili çıkış bölümü, ortada drop.
    fn song(bpm: f64, bars: usize) -> PlanInput {
        let bar_secs = 4.0 * 60.0 / bpm;
        let first = 0.5;
        let downbeats: Vec<f64> = (0..bars).map(|i| first + i as f64 * bar_secs).collect();
        let duration = first + bars as f64 * bar_secs;
        let at = |bar: usize| first + bar as f64 * bar_secs;
        PlanInput {
            bpm,
            variable_tempo: false,
            meter: 4,
            aksak: false,
            meter_confidence: 0.9,
            downbeats,
            sections: if bars >= 64 {
                vec![
                    PlanSection {
                        start: 0.0,
                        end: at(16),
                        energy: 0.4,
                    },
                    PlanSection {
                        start: at(16),
                        end: at(48),
                        energy: 0.9,
                    },
                    PlanSection {
                        start: at(48),
                        end: at(bars - 16),
                        energy: 0.7,
                    },
                    PlanSection {
                        start: at(bars - 16),
                        end: duration,
                        energy: 0.3,
                    },
                ]
            } else {
                vec![PlanSection {
                    start: 0.0,
                    end: duration,
                    energy: 0.6,
                }]
            },
            drops: if bars >= 64 { vec![at(16)] } else { vec![] },
            duration_secs: duration,
            lufs: Some(-9.0),
            dj_ready: None,
            grid_residual_ms: None,
        }
    }

    fn plan(out: &PlanInput, inc: &PlanInput) -> TransitionPlan {
        plan_transition(out, inc, PlanConfig::default())
    }

    #[test]
    fn ayni_tempoda_hizali_gecis_olur() {
        let p = plan(&song(124.0, 128), &song(124.0, 128));
        assert_eq!(p.style, TransitionStyle::Aligned);
        assert_eq!(p.bars, 16);
        assert_eq!(p.varispeed_ratio, 1.0);
        assert!((p.in_at_secs - 0.5).abs() < 1e-9);
        assert!(p.reason.contains("16 ölçü"), "{}", p.reason);
    }

    #[test]
    fn cikis_noktasi_cumle_basi_ve_sarki_icinde() {
        let out = song(124.0, 128);
        let p = plan(&out, &song(124.0, 128));
        let index = out
            .downbeats
            .iter()
            .position(|&d| (d - p.out_at_secs).abs() < 1e-9)
            .expect("çıkış bir ölçü başına denk gelmeli");
        assert_eq!(index % 8, 0, "cümle başı olmalı");
        assert!(p.out_at_secs >= out.duration_secs * 0.5);
        assert!(p.out_at_secs + p.overlap_secs <= out.duration_secs + 1e-9);
        assert!(p.in_at_secs + p.overlap_secs <= song(124.0, 128).duration_secs);
    }

    #[test]
    fn cikis_bolumu_ve_sinir_tercih_edilir() {
        // 128 ölçü: son bölüm 112'de başlar (düşük enerji, çıkış). 16 ölçü sığması için 112 uygun.
        let out = song(124.0, 128);
        let p = plan(&out, &song(124.0, 128));
        assert_eq!(p.style, TransitionStyle::Aligned);
        assert!((p.out_at_secs - out.downbeats[112]).abs() < 1e-9, "{p:?}");
        assert!(p.reason.contains("çıkış bölümünde"), "{}", p.reason);
    }

    #[test]
    fn drop_sonrasi_tercih_edilir() {
        // Drop bölümü 16..48: 48 sınırı (drop sonrası) çıkış bölümünün 112'sinden de önce
        // seçilebilsin diye son bölümü kaldırıp enerjiyi düz tut.
        let mut out = song(124.0, 80);
        let bar = 4.0 * 60.0 / 124.0;
        let at = |b: usize| 0.5 + b as f64 * bar;
        out.sections = vec![
            PlanSection {
                start: 0.0,
                end: at(40),
                energy: 0.8,
            },
            PlanSection {
                start: at(40),
                end: out.duration_secs,
                energy: 0.8,
            },
        ];
        out.drops = vec![at(24)];
        let p = plan(&out, &song(124.0, 128));
        assert!((p.out_at_secs - at(40)).abs() < 1e-9, "{p:?}");
        assert!(p.reason.contains("drop sonrası"), "{}", p.reason);
    }

    #[test]
    fn oktav_uyumlu_sayilir() {
        let p = plan(&song(140.0, 160), &song(70.0, 80));
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert_eq!(p.varispeed_ratio, 1.0);
        let q = plan(&song(70.0, 80), &song(140.0, 160));
        assert_eq!(q.style, TransitionStyle::Aligned, "{}", q.reason);
    }

    #[test]
    fn oktavda_kucuk_fark_varispeed_olur() {
        // 142 / 2 = 71 → 70'e: %1,4.
        let p = plan(&song(70.0, 80), &song(142.0, 160));
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert!((p.varispeed_ratio - 70.0 / 71.0).abs() < 1e-12);
    }

    #[test]
    fn iki_yuzde_siniri() {
        // Tam %2: varispeed; %2'nin hemen üstü: varispeed yok, 10 ms kuralı → Safe.
        let at_limit = plan(&song(100.0, 128), &song(102.0, 128));
        assert_eq!(
            at_limit.style,
            TransitionStyle::Aligned,
            "{}",
            at_limit.reason
        );
        assert!((at_limit.varispeed_ratio - 100.0 / 102.0).abs() < 1e-12);
        assert!(at_limit.pitch_cents().abs() <= 34.4);
        let above = plan(&song(100.0, 128), &song(102.1, 128));
        assert_eq!(above.style, TransitionStyle::Safe, "{}", above.reason);
        assert_eq!(above.varispeed_ratio, 1.0);
    }

    #[test]
    fn varispeed_hizi_ve_perdeyi_raporlar() {
        let p = plan(&song(124.0, 128), &song(126.0, 128));
        assert_eq!(p.style, TransitionStyle::Aligned);
        assert!((p.varispeed_ratio - 124.0 / 126.0).abs() < 1e-12);
        assert!(p.pitch_cents() < 0.0 && p.pitch_cents() > -34.4);
        assert!(p.reason.contains("124 → 126 BPM"), "{}", p.reason);
        assert!(p.reason.contains("%1,6 hız eşitleme"), "{}", p.reason);
    }

    #[test]
    fn varispeed_kapaliyken_kayma_siniri_uzunlugu_kisaltir() {
        // Fark ≈ %0,04: örtüşme ≤ 0,010 / 0,0004 = 25 sn. 124 BPM'de 16 ölçü 30,97 sn (fazla),
        // 8 ölçü 15,5 sn (olur).
        let off = PlanConfig {
            allow_varispeed: false,
        };
        let p = plan_transition(&song(124.0, 128), &song(124.05, 128), off);
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert_eq!(p.bars, 8);
        assert_eq!(p.varispeed_ratio, 1.0);
        let drift = p.overlap_secs * (124.05_f64 / 124.0 - 1.0).abs();
        assert!(drift <= MAX_DRIFT_SECS, "{drift}");
        // Aynı çift varispeed açıkken tam uzunlukta.
        let on = plan(&song(124.0, 128), &song(124.05, 128));
        assert_eq!(on.bars, 16);
    }

    #[test]
    fn varispeed_kapaliyken_buyuk_fark_safe_olur() {
        let off = PlanConfig {
            allow_varispeed: false,
        };
        let p = plan_transition(&song(124.0, 128), &song(126.0, 128), off);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("10 ms"), "{}", p.reason);
    }

    #[test]
    fn buyuk_tempo_farki_safe() {
        let p = plan(&song(120.0, 128), &song(132.0, 128)); // gelene göre %9,1
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("tempo farkı %9,1"), "{}", p.reason);
        // %8'in hemen altı: güvenlik kuralından geçer ama varispeed'siz kayma 10 ms'yi aşar → Safe.
        let q = plan(&song(120.0, 128), &song(129.4, 128));
        assert_eq!(q.style, TransitionStyle::Safe);
    }

    #[test]
    fn guvenlik_kurallari() {
        let base = song(124.0, 128);
        let mut variable = base.clone();
        variable.variable_tempo = true;
        let mut weak = base.clone();
        weak.meter_confidence = 0.49;
        let mut aksak = base.clone();
        aksak.aksak = true;
        let mut waltz = base.clone();
        waltz.meter = 3;
        let mut not_ready = base.clone();
        not_ready.dj_ready = Some(false);
        let mut empty = base.clone();
        empty.downbeats.clear();
        for (bad, text) in [
            (&variable, "temposu değişiyor"),
            (&weak, "güvenilir değil"),
            (&aksak, "aksak"),
            (&waltz, "4/4 değil"),
            (&not_ready, "hazır değil"),
            (&empty, "eksik"),
        ] {
            // Hem giden hem gelen olarak.
            for p in [plan(bad, &base), plan(&base, bad)] {
                assert_eq!(p.style, TransitionStyle::Safe, "{text}");
                assert!(p.reason.contains(text), "{} / {text}", p.reason);
            }
        }
        // 0,5 tam eşik geçerli; DJ'e hazır bilinmiyorsa (None) engel yok.
        let mut edge = base.clone();
        edge.meter_confidence = 0.5;
        edge.dj_ready = Some(true);
        assert_eq!(plan(&edge, &base).style, TransitionStyle::Aligned);
    }

    #[test]
    fn safe_plan_sinirlar_icinde() {
        let mut weak = song(124.0, 128);
        weak.meter_confidence = 0.1;
        let inc = song(124.0, 128);
        let p = plan(&weak, &inc);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert_eq!(p.bars, 0);
        assert_eq!(p.varispeed_ratio, 1.0);
        assert!((p.out_at_secs - (weak.duration_secs - SAFE_SECONDS)).abs() < 1e-9);
        assert_eq!(p.in_at_secs, 0.0);
        // Çok kısa şarkıda örtüşme şarkıdan uzun olmaz.
        let mut tiny = weak.clone();
        tiny.duration_secs = 2.0;
        let q = plan(&tiny, &inc);
        assert!(q.out_at_secs >= 0.0 && q.overlap_secs <= 2.0);
    }

    #[test]
    fn kisa_sarkida_ölcu_kisalir_ya_da_safe() {
        // 40 ölçü (124 BPM ≈ 77 sn): 16 ölçü (31 sn) cümle başına sığar mı? Yarıdan sonra 24 sınırı
        // vardır (≥ 38 sn), 24 + 16 ölçü = 40 ölçü sığar.
        let p = plan(&song(124.0, 40), &song(124.0, 128));
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert!(p.out_at_secs + p.overlap_secs <= song(124.0, 40).duration_secs + 1e-9);
        // 12 ölçü: hiçbir cümle başı (8, ≥ yarı) 4 ölçü sığdırmaz değil: 8 + 4 = 12 → 4 ölçü olur.
        let q = plan(&song(124.0, 12), &song(124.0, 128));
        assert_eq!(q.bars, 4, "{}", q.reason);
        // 6 ölçü: cümle başı 0 yarıdan önce → Safe.
        let r = plan(&song(124.0, 6), &song(124.0, 128));
        assert_eq!(r.style, TransitionStyle::Safe);
    }

    #[test]
    fn kisa_gelen_sarki_gecisi_kisaltir() {
        // Gelen şarkı 10 ölçü (~19 sn): 16 ölçü sığmaz, 8 ölçü sığar.
        let p = plan(&song(124.0, 128), &song(124.0, 10));
        assert_eq!(p.bars, 8, "{}", p.reason);
    }

    #[test]
    fn deterministik() {
        let (a, b) = (song(124.0, 128), song(125.0, 96));
        assert_eq!(plan(&a, &b), plan(&a, &b));
    }

    #[test]
    fn bozuk_girdi_panik_etmez() {
        let mut bad = song(124.0, 128);
        bad.bpm = f64::NAN;
        assert_eq!(plan(&bad, &song(124.0, 128)).style, TransitionStyle::Safe);
        let mut zero = song(124.0, 128);
        zero.duration_secs = 0.0;
        let p = plan(&song(124.0, 128), &zero);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.overlap_secs >= 0.0);
    }

    #[test]
    fn songmap_ten_doldurur() {
        use crate::analysis::structure::Section;
        let map = SongMap {
            meter: 4,
            downbeat_phase: 0,
            grouping: vec![],
            meter_confidence: 0.8,
            downbeats: vec![1.0, 3.0],
            sections: vec![Section {
                start: 0.0,
                end: 4.0,
                energy: 0.5,
                label: 0,
            }],
            drops: vec![1.0, 2.0],
            drop_confidence: vec![0.9, 0.2],
            energy: vec![],
        };
        let grid = BeatGrid {
            bpm: 120.0,
            beats: vec![],
            variable_tempo: true,
        };
        let input = PlanInput::from_analysis(&map, &grid, 4.0, Some(-8.0));
        assert_eq!(input.bpm, 120.0);
        assert!(input.variable_tempo && !input.aksak);
        assert_eq!(input.drops, vec![1.0]);
        assert_eq!(input.sections.len(), 1);
        assert_eq!(input.lufs, Some(-8.0));
        assert_eq!(input.dj_ready, None);
    }

    #[test]
    fn sayi_bicimi_turkce() {
        assert_eq!(fmt_num(1.6), "1,6");
        assert_eq!(fmt_num(126.0), "126");
        assert_eq!(fmt_num(123.96), "124");
    }
}
