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
//! 3. **Hız eşitleme**: tempo farkı ≤ %2 ise (zaman germe ayarında ≤ %4, perde korunur) gelen
//!    şarkı giden şarkının temposuna çekilir (varispeed'de perde ≤ ~35 sent). Daha büyük farkta (ya da varispeed kapalıyken) örtüşme süresi ≤ 10 ms / fark
//!    olmalıdır, yoksa vuruşlar 10 ms'den fazla kayar: uzunluk bu sınıra kısalır ya da `Safe`.

use crate::analysis::beats::BeatGrid;
use crate::analysis::grid_fit::GridFit;
use crate::analysis::structure::SongMap;
use crate::audio::crossfade::TempoMatch;

/// Eşik karşılaştırmalarındaki kayan nokta payı: `102/100 − 1` tam %2 sayılmalı.
const EPS: f64 = 1e-9;
/// Bundan büyük tempo farkında (oktavdan bağımsız) geçiş `Safe` olur. Raveform'da (B1) ardışık
/// çiftlerin %93,8'inin özgün tempo farkı %8'den azdır: eşik gerçek DJ davranışının büyük
/// çoğunluğunu kapsar, ötesi zaman germe (P6) işidir.
pub const MAX_TEMPO_DIFF: f64 = 0.08;
/// Bu orana kadar fark varispeed ile kapatılır (sahibinin kararı, 7 Kasım 2026). Fark simetriktir
/// (`max/min − 1`), oran ise gelenin hızıdır: en çok `1,02` ya da `1/1,02` → perde
/// `1200 · log2(1,02)` ≈ ±34,3 sent (gelene göre bağıl hesapta oran 0,98'e inebilir, −35,0 sent;
/// belge payı için sınır ≤ ~35 sent).
pub const MAX_VARISPEED_DIFF: f64 = 0.02;
/// Zaman germeyle (P6; perde korunur) kapatılan en büyük fark. Gerekçe, kabul ve sonuç
/// `docs/arastirma/p6-germe/BAGLAMA.md` §6–7: ön kayıt %5'ti; gerçek müzikte (K5) zarf kayması %5'te
/// bir koşuda 1 ms'yi aştı, kural gereği sınır ölçütün hepsinde tuttuğu %4'e indi.
pub const MAX_STRETCH_DIFF: f64 = 0.04;
/// Bundan küçük fark varispeed gerektirmez (oran tam 1 olur, yeniden örnekleme boşuna olmaz).
const NEGLIGIBLE_DIFF: f64 = 1e-4;
/// İki şarkının vuruşları örtüşme boyunca en çok bu kadar (saniye) ayrışabilir.
pub const MAX_DRIFT_SECS: f64 = 0.010;
/// Tempo ölçümünün göreli hatasının tabanı (1e-5 ≈ 125 BPM'de 0,0013 BPM): vuruş zamanları 20 ms
/// karelerden gelir; uydurmanın istatistiksel hatası (aşağıda) çok daha küçük çıksa da modelin
/// sistematik kayması (kare ızgarası, sabit gecikme) en küçük kareler ortalamasıyla silinmez.
/// Taban, 16 ölçüde (≈ 31 sn) iki şarkıda toplam ≈ 0,6 ms kayma demektir; 10 ms bütçesinin
/// küçük bir payı.
pub const BPM_ERROR_FLOOR: f64 = 1e-5;
/// Uydurma hatasında güven katsayısı (3σ).
const BPM_ERROR_SIGMA: f64 = 3.0;
/// Artığın %95'inden σ'ya: normal dağılımda |x|'in %95'i 1,96σ'dır.
const P95_TO_SIGMA: f64 = 1.96;
/// Bölüm bilgisi yoksa varsayılan vuruş sayısı (`dj_ready` en az 32 vuruş ister).
const FALLBACK_BEATS: f64 = 32.0;
/// Ölçü güveni bunun altındaysa `Safe` (`SongMap::bars_confident` ile aynı eşik).
pub const MIN_METER_CONFIDENCE: f32 = 0.5;
/// Varsayılan örtüşme (ölçü): B1'de ortanca örtüşme 16,5 ölçü.
pub const DEFAULT_BARS: u32 = 16;
/// Denenen örtüşme uzunlukları, tercih sırasıyla (ölçü). Sonuncusu en kısa hizalı geçiştir.
const BAR_OPTIONS: [u32; 3] = [16, 8, 4];
/// Cümle başı: bu kadar ölçünün katları (8 ölçü).
const PHRASE_BARS: usize = 8;
/// Beklenen ölçüdeki vuruş (yalnızca 4/4 planlanır). Motorun sayısıyla tek kaynak (`crossfade::planned`).
const BEATS_PER_BAR: f64 = crate::audio::crossfade::planned::BEATS_PER_BAR as f64;
/// `Safe` geçişin süresi (saniye); P1 motorunun kabul ettiği en uzun süre (10 sn) içinde.
pub const SAFE_SECONDS: f64 = 5.0;
/// Motorun planlı örtüşme sınırı (saniye, `crossfade::planned::MAX_OVERLAP_SECS`, 60 sn). Planlı
/// geçiş akıtılarak karıştırılır (bellek dilim kadar), bu yüzden sınır bekletme kuyruğuna
/// (`MAX_HOLD_SAMPLES`; eskiden ≈ 41,7 sn) bağlı değil: yavaş şarkıda 16 ölçü (~92 BPM altında
/// 41,7 sn'yi aşar) 8'e düşmez (kalite taraması 2. iş).
pub const ENGINE_MAX_OVERLAP_SECS: f64 = crate::audio::crossfade::planned::MAX_OVERLAP_SECS;
/// Giden şarkıda geçiş şarkının ilk yarısında başlamaz: şarkı en az yarısına kadar dinlenir.
const MIN_OUT_FRACTION: f64 = 0.5;

/// Planlayıcının bir şarkı için bilmesi gerekenler.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanInput {
    /// Tempo (vuruş/dakika); geçersizse (≤ 0, sonlu değil) plan `Safe` olur.
    pub bpm: f64,
    /// Tempo şarkı boyunca belirgin değişiyor (`BeatGrid::variable_tempo`).
    pub variable_tempo: bool,
    /// Ölçüdeki vuruş (`SongMap::meter`; ölçü şarkı içinde değişiyorsa en çok çalan).
    pub meter: usize,
    /// Aksak ölçü (`SongMap::grouping` boş değil).
    pub aksak: bool,
    /// Ölçü başlarının güveni (0..1).
    pub meter_confidence: f32,
    /// Ölçü başları (saniye, artan).
    pub downbeats: Vec<f64>,
    /// Her ölçü başından başlayan ölçünün vuruş sayısı (`downbeats` ile aynı sırada; son ölçü bir
    /// öncekinin uzunluğunda, `SongMap::meter_at` gibi). Boşsa hepsi `meter`. Ölçü şarkı içinde değişebilir (parça parça ölçü): hizalı plan örtüşmeyi
    /// yalnızca düzenli (4 vuruşlu) ölçülere koyar, cümleleri düzensiz ölçüden sonra yeniden sayar.
    pub bar_beats: Vec<usize>,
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
    /// P3a'nın ızgara uydurma artığının %95'i (ms); bilgi için taşınır (karar `dj_ready` ve
    /// `bpm_rel_error` üzerinden verilir).
    pub grid_residual_ms: Option<f64>,
    /// Tempo ölçümünün göreli hatası (`bpm_rel_error`): iki şarkının hatası örtüşmede toplanır
    /// (en kötü durum), varispeed'den sonra bile kalan fark sayılır.
    pub bpm_rel_error: f64,
}

/// Izgara uydurmasından tempo ölçümünün göreli hatası (3σ, tabanlı).
///
/// En küçük kareler doğrusunda (`t = a + b·n`, `N` vuruş) eğim hatası
/// `σ_b = σ · sqrt(12 / (N (N² − 1)))` saniye/vuruştur; `σ` artığın %95'inden (`p95 / 1,96`),
/// `N` bölümlerin vuruş sayısından gelir. Göreli tempo hatası `σ_b / T` (`T = 60 / bpm`);
/// sonuç `3 · σ_b / T`, en az [`BPM_ERROR_FLOOR`]. Uydurma yoksa (`bpm_exact` geçersiz) sonsuz.
pub fn bpm_rel_error(fit: &GridFit) -> f64 {
    if !(fit.bpm_exact.is_finite() && fit.bpm_exact > 0.0) {
        return f64::INFINITY;
    }
    let beats: f64 = fit
        .segments
        .iter()
        .filter(|s| s.bpm.is_finite() && s.bpm > 0.0 && s.end >= s.anchor)
        .map(|s| ((s.end - s.anchor) * s.bpm / 60.0).round() + 1.0)
        .sum();
    let n = if beats >= 3.0 { beats } else { FALLBACK_BEATS };
    let p95 = f64::from(fit.residual_p95_ms);
    if !(p95.is_finite() && p95 >= 0.0) {
        return f64::INFINITY;
    }
    let sigma = p95 / 1000.0 / P95_TO_SIGMA;
    let slope_error = sigma * (12.0 / (n * (n * n - 1.0))).sqrt();
    (BPM_ERROR_SIGMA * slope_error * fit.bpm_exact / 60.0).max(BPM_ERROR_FLOOR)
}

/// Bir bölüm (planlayıcının görüşü).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanSection {
    pub start: f64,
    pub end: f64,
    pub energy: f32,
}

impl PlanInput {
    /// Bugünkü analizden doldurur: `SongMap` (ölçü, bölüm, drop, ızgara uydurma), `BeatGrid`
    /// (yalnızca değişken tempo bayrağı), süre ve LUFS.
    ///
    /// Tempo `SongMap::grid_fit.bpm_exact`'ten gelir (`BeatGrid::bpm` 0,1'e yuvarlıdır: 124,04
    /// ile 123,96 aynı görünür, 16 ölçüde ~25 ms kayar). `bpm_exact` 0 ya da geçersizse tempo
    /// 0 kalır ve plan `Safe` olur (yuvarlı tempoya düşülmez). `dj_ready` her zaman `Some`'dur:
    /// ızgarası uydurulmamış eski kayıt (`GridFit::default()`) `Some(false)` verir, yani analiz
    /// eksik sayılır ve plan `Safe` olur; ritim sürümü 10 olduğundan kütüphane yeniden
    /// hesaplanınca dolar.
    pub fn from_analysis(
        map: &SongMap,
        grid: &BeatGrid,
        duration_secs: f64,
        lufs: Option<f64>,
    ) -> Self {
        Self {
            bpm: if map.grid_fit.bpm_exact.is_finite() && map.grid_fit.bpm_exact > 0.0 {
                map.grid_fit.bpm_exact
            } else {
                0.0
            },
            variable_tempo: grid.variable_tempo,
            meter: map.meter,
            aksak: !map.grouping.is_empty(),
            meter_confidence: map.meter_confidence,
            downbeats: map.downbeats.clone(),
            bar_beats: if map.bar_starts.len() == map.downbeats.len() {
                bar_beats_from_starts(&map.bar_starts, map.meter)
            } else {
                Vec::new()
            },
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
            dj_ready: Some(map.grid_fit.dj_ready),
            grid_residual_ms: Some(f64::from(map.grid_fit.residual_p95_ms)),
            bpm_rel_error: bpm_rel_error(&map.grid_fit),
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanConfig {
    /// Küçük tempo farkını (≤ [`PlanConfig::max_speed_diff`]) hız eşitlemeyle kapat. Kapalıyken
    /// yalnızca vuruşların 10 ms'den fazla kaymayacağı kadar uzun geçiş yapılır.
    pub allow_varispeed: bool,
    /// Hız eşitlemenin yolu: varispeed (perde kayar, en çok [`MAX_VARISPEED_DIFF`]) ya da zaman
    /// germe (perde korunur, en çok [`MAX_STRETCH_DIFF`]). Oynatıcının ayarıyla aynı olmalı.
    pub tempo: TempoMatch,
    /// Motorun kaldırabileceği en uzun örtüşme (saniye); plan bunu aşmaz. Çok yavaş şarkıda
    /// 16 ölçü bile bundan uzun olabilir: kısa seçenek denenir, hiçbiri sığmazsa `Safe`.
    pub max_overlap_secs: f64,
}

impl Default for PlanConfig {
    fn default() -> Self {
        Self {
            allow_varispeed: true,
            tempo: TempoMatch::default(),
            max_overlap_secs: ENGINE_MAX_OVERLAP_SECS,
        }
    }
}

impl PlanConfig {
    /// Oynatıcının hız eşleme yoluna göre ayar (öteki alanlar varsayılan).
    pub fn for_tempo(tempo: TempoMatch) -> Self {
        Self {
            tempo,
            ..Self::default()
        }
    }

    /// Hız eşitlemeyle kapatılan en büyük tempo farkı (simetrik, `max/min − 1`).
    pub fn max_speed_diff(&self) -> f64 {
        match self.tempo {
            TempoMatch::Varispeed => MAX_VARISPEED_DIFF,
            TempoMatch::Stretch => MAX_STRETCH_DIFF,
        }
    }
}

/// Oktavdan bağımsız tempo ilişkisi: `(ratio, octave)`. `ratio` = gelenin çalınacağı hız
/// (giden / gelen, en yakın oktava düzeltilmiş); `octave` = kaç oktav kaydırıldığı (0: yok).
fn tempo_ratio(out_bpm: f64, in_bpm: f64) -> (f64, i32) {
    let octave = (out_bpm / in_bpm).log2().round();
    (out_bpm / (in_bpm * octave.exp2()), octave as i32)
}

/// Simetrik tempo farkı: `max/min − 1` (100→98 ile 98→100 aynı).
fn symmetric_diff(ratio: f64) -> f64 {
    ratio.max(1.0 / ratio) - 1.0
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

fn valid_time(t: f64) -> bool {
    t.is_finite() && t >= 0.0
}

fn valid_input(input: &PlanInput) -> bool {
    input.bpm.is_finite()
        && input.bpm > 0.0
        && input.bpm_rel_error.is_finite()
        && input.duration_secs.is_finite()
        && input.duration_secs > 0.0
        && !input.downbeats.is_empty()
        && input.downbeats.iter().all(|&t| valid_time(t))
        && input
            .sections
            .iter()
            .all(|s| valid_time(s.start) && valid_time(s.end) && s.end >= s.start)
        && input.drops.iter().all(|&t| valid_time(t))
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

/// Planlayıcının çift kararında (hizalı mı, güvenli mi) bir şarkıdan baktığı küçük özellikler:
/// ölçü başları ve bölümler gibi büyük diziler yoktur. Seçici (Otomatik DJ) aynı kararı şarkıların
/// özellik kartından sorabilsin diye ayrıdır; [`plan_transition`] de kararını bununla verir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignTraits {
    /// Tempo (yuvarlanmamış, vuruş/dakika).
    pub bpm: f64,
    /// Analiz plan için tam: geçerli tempo ve ölçüm hatası, süre, ölçü başları, geçerli zamanlar.
    pub complete: bool,
    pub dj_ready: Option<bool>,
    pub variable_tempo: bool,
    pub aksak: bool,
    pub meter: usize,
    pub meter_confidence: f32,
    pub bpm_rel_error: f64,
    /// Girişte (ilk [`ENTRY_BARS`] ölçü başının birinden) art arda düzenli (4 vuruşlu) ölçü sayısı
    /// ([`intro_regular_run`]); sınırsızsa `usize::MAX`.
    pub intro_regular_bars: usize,
}

impl PlanInput {
    /// Çift kararının baktığı özellikler.
    pub fn traits(&self) -> AlignTraits {
        AlignTraits {
            bpm: self.bpm,
            complete: valid_input(self),
            dj_ready: self.dj_ready,
            variable_tempo: self.variable_tempo,
            aksak: self.aksak,
            meter: self.meter,
            meter_confidence: self.meter_confidence,
            bpm_rel_error: self.bpm_rel_error,
            intro_regular_bars: intro_regular_run(&self.bar_beats, self.meter),
        }
    }
}

/// Geçişin hizalanamayıp güvenli geçişe düşmesinin nedeni (kuralların sırasıyla ilk takılan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SafeCause {
    /// Analiz eksik (tempo, ölçüm hatası, süre ya da ölçü başları yok ya da geçersiz).
    Incomplete,
    /// Izgara "DJ'e hazır" değil.
    NotDjReady,
    VariableTempo,
    Aksak,
    NotFourFour,
    /// Gelen şarkının girişinde en kısa örtüşmeye yetecek kadar art arda düzenli (4 vuruşlu) ölçü yok.
    IntroMeter,
    /// Ölçü güveni < [`MIN_METER_CONFIDENCE`].
    MeterConfidence,
    /// Tempo farkı (oktavdan bağımsız) > [`MAX_TEMPO_DIFF`].
    TempoTooFar,
    /// Tempo farkı hız eşitlemeyle kapatılamıyor (> [`PlanConfig::max_speed_diff`] ya da kapalı):
    /// vuruşlar en kısa örtüşmede bile [`MAX_DRIFT_SECS`]'ten fazla kayar.
    TempoDrift,
}

/// Şarkıya bağlı nedenin hangi şarkıdan geldiği.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Out,
    In,
}

/// Çiftin hizalı planlanamamasının nedeni; `side` şarkıya bağlı nedenlerde dolu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeBlock {
    pub cause: SafeCause,
    pub side: Option<Side>,
}

/// Bir şarkının kendi başına hizalı geçişe engeli.
fn song_block(t: &AlignTraits) -> Option<SafeCause> {
    if !t.complete {
        return Some(SafeCause::Incomplete);
    }
    if t.dj_ready == Some(false) {
        return Some(SafeCause::NotDjReady);
    }
    if t.variable_tempo {
        return Some(SafeCause::VariableTempo);
    }
    if t.aksak {
        return Some(SafeCause::Aksak);
    }
    if t.meter != 4 {
        return Some(SafeCause::NotFourFour);
    }
    if t.meter_confidence < MIN_METER_CONFIDENCE {
        return Some(SafeCause::MeterConfidence);
    }
    None
}

/// İki şarkının tempo hesabı (oktav, fark, varispeed, kalan kayma).
struct TempoFit {
    octave: i32,
    diff: f64,
    use_varispeed: bool,
    varispeed_ratio: f64,
    /// Örtüşme boyunca vuruşların ayrışma oranı (kalan fark + iki ölçüm hatası).
    residual: f64,
    /// Kaymanın [`MAX_DRIFT_SECS`]'i aşmadığı en uzun örtüşme (saniye).
    max_overlap: f64,
    engine_limit: f64,
    bar_secs: f64,
}

fn tempo_fit(out: &AlignTraits, inc: &AlignTraits, config: PlanConfig) -> TempoFit {
    let (ratio, octave) = tempo_ratio(out.bpm, inc.bpm);
    let diff = symmetric_diff(ratio);
    // Hız eşitleme: fark sınırın (varispeed %2, germe %4) içindeyse gelen şarkı giden şarkının
    // temposuna çekilir, kayma kalmaz.
    let use_varispeed =
        config.allow_varispeed && (NEGLIGIBLE_DIFF..=config.max_speed_diff() + EPS).contains(&diff);
    let varispeed_ratio = if use_varispeed { ratio } else { 1.0 };
    // Kalan tempo farkı: varispeed'siz fark, her durumda iki şarkının ölçüm hatası (en kötü
    // durum toplamı; varispeed oranı da ölçülmüş tempolardan hesaplandığı için hata ona taşınır).
    // Örtüşme boyunca vuruşlar bu oranda ayrışır.
    let measure_error = out.bpm_rel_error.max(0.0) + inc.bpm_rel_error.max(0.0);
    let residual = if use_varispeed { 0.0 } else { diff } + measure_error;
    let max_overlap = if residual > 0.0 {
        MAX_DRIFT_SECS / residual
    } else {
        f64::INFINITY
    };
    let engine_limit = if config.max_overlap_secs.is_finite() {
        config.max_overlap_secs.max(0.0)
    } else {
        0.0
    };
    TempoFit {
        octave,
        diff,
        use_varispeed,
        varispeed_ratio,
        residual,
        max_overlap,
        engine_limit,
        bar_secs: BEATS_PER_BAR * 60.0 / out.bpm,
    }
}

/// En kısa örtüşme seçeneği (ölçü).
const SHORTEST_BARS: u32 = BAR_OPTIONS[BAR_OPTIONS.len() - 1];

/// Çiftin hizalı planlanmasını engelleyen kural; yoksa `None` (plan büyük olasılıkla `Aligned`;
/// yalnızca giden şarkıda düzenli ölçülere düşen uygun cümle başı ya da gelen şarkıda yeterli süre
/// bulunamazsa `Safe`, bunlar ölçü başlarına bağlıdır). Gelen şarkının girişinde en kısa örtüşmeye
/// yetecek düzenli ölçü yoksa `IntroMeter` (kart da aynı sayıyı taşır, tahmin planla aynı). [`plan_transition`] kararını bununla verir: `Some` dönen çift
/// her zaman `Safe` planlanır. Saf ve ucuzdur (seçicinin ön denetimi, S7).
pub fn alignment_block(
    out: &AlignTraits,
    inc: &AlignTraits,
    config: PlanConfig,
) -> Option<SafeBlock> {
    if let Some(cause) = song_block(out) {
        return Some(SafeBlock {
            cause,
            side: Some(Side::Out),
        });
    }
    if let Some(cause) = song_block(inc) {
        return Some(SafeBlock {
            cause,
            side: Some(Side::In),
        });
    }
    let fit = tempo_fit(out, inc, config);
    if fit.diff > MAX_TEMPO_DIFF + EPS {
        return Some(SafeBlock {
            cause: SafeCause::TempoTooFar,
            side: None,
        });
    }
    if inc.intro_regular_bars < incoming_bars(SHORTEST_BARS, fit.octave) {
        return Some(SafeBlock {
            cause: SafeCause::IntroMeter,
            side: Some(Side::In),
        });
    }
    // En kısa seçenek motora sığıyor ama kayma bütçesini aşıyorsa uzunlar da aşar (ya da motora
    // sığmaz): hizalı geçiş yok.
    let shortest = f64::from(SHORTEST_BARS) * fit.bar_secs;
    if shortest <= fit.engine_limit && shortest > fit.max_overlap {
        return Some(SafeBlock {
            cause: SafeCause::TempoDrift,
            side: None,
        });
    }
    None
}

impl SafeBlock {
    /// Kullanıcıya gösterilen kısa neden (planın gerekçesi; "Kısa güvenli geçiş: " öneki yok).
    pub fn reason(&self, out: &AlignTraits, inc: &AlignTraits, config: PlanConfig) -> String {
        let who = match self.side {
            Some(Side::In) => "gelen",
            _ => "giden",
        };
        match self.cause {
            SafeCause::Incomplete => format!("{who} şarkının analizi eksik"),
            SafeCause::NotDjReady => format!("{who} şarkının ızgarası DJ geçişine hazır değil"),
            SafeCause::VariableTempo => format!("{who} şarkının temposu değişiyor"),
            SafeCause::Aksak => format!("{who} şarkı aksak ölçüde"),
            SafeCause::NotFourFour => format!("{who} şarkı 4/4 değil"),
            SafeCause::IntroMeter => String::from("gelen şarkının girişinde ölçü değişiyor"),
            SafeCause::MeterConfidence => format!("{who} şarkının ölçüsü güvenilir değil"),
            SafeCause::TempoTooFar => format!(
                "tempo farkı %{} (en çok %{})",
                fmt_num(tempo_fit(out, inc, config).diff * 100.0),
                fmt_num(MAX_TEMPO_DIFF * 100.0)
            ),
            SafeCause::TempoDrift => format!(
                "kalan tempo farkı ve ölçüm payı %{} ile en az {SHORTEST_BARS} ölçüde 10 ms'den fazla kayar",
                fmt_num(tempo_fit(out, inc, config).residual * 100.0),
            ),
        }
    }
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

/// Gelen şarkının girilebileceği ilk ölçü başları (ör. 2 vuruşluk bir girişten sonra).
pub const ENTRY_BARS: usize = 4;

/// Ölçü başlarının vuruş sırasından ölçü uzunlukları: son ölçü bir öncekinin uzunluğunda (tek ölçü
/// başı varsa `meter`; `SongMap::meter_at` gibi).
pub fn bar_beats_from_starts(starts: &[usize], meter: usize) -> Vec<usize> {
    let mut lengths: Vec<usize> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    if !starts.is_empty() {
        lengths.push(lengths.last().copied().unwrap_or(meter));
    }
    lengths
}

/// Girişte, ilk [`ENTRY_BARS`] ölçü başının birinden başlayan en uzun düzenli (4 vuruşlu) ölçü dizisi.
/// Dizi listenin sonuna varırsa ve `meter` 4 ise sınırsızdır (`usize::MAX`; liste boşsa da).
pub fn intro_regular_run(bar_beats: &[usize], meter: usize) -> usize {
    let four = BEATS_PER_BAR as usize;
    if bar_beats.is_empty() {
        return if meter == four { usize::MAX } else { 0 };
    }
    (0..ENTRY_BARS.min(bar_beats.len()))
        .map(|start| {
            let run = bar_beats
                .iter()
                .skip(start)
                .take_while(|&&b| b == four)
                .count();
            if start + run >= bar_beats.len() && meter == four {
                usize::MAX
            } else {
                run
            }
        })
        .max()
        .unwrap_or(0)
}

/// Giden şarkının `bars` ölçüsü boyunca gelen şarkıdan geçen ölçü: `octave` = log2(giden / gelen)
/// (gelen yavaşsa ölçüsü uzun, daha az ölçü), yukarı yuvarlı.
fn incoming_bars(bars: u32, octave: i32) -> usize {
    let bars = bars as usize;
    if octave >= 0 {
        let div = 1usize << octave.unsigned_abs().min(16);
        bars.div_ceil(div)
    } else {
        bars << octave.unsigned_abs().min(16)
    }
}

/// `index`. ölçü başının vuruş sayısı (bilinmiyorsa `meter`).
fn bar_beats_at(input: &PlanInput, index: usize) -> usize {
    input.bar_beats.get(index).copied().unwrap_or(input.meter)
}

/// `from`'dan başlayan `count` ölçünün hepsi 4 vuruşlu mu (hizalı plan yalnızca bunlara örtüşür).
fn regular_bars(input: &PlanInput, from: usize, count: usize) -> bool {
    (from..from + count).all(|i| bar_beats_at(input, i) == BEATS_PER_BAR as usize)
}

/// Her ölçü başının cümle içindeki sırası (vuruş sayısı 4'ün katı değilse `None`). Düzensiz ölçüler
/// biri birini dengeliyorsa (3 + 5) sayım sürer; düzensiz dizi bittiğinde vuruşlar kaymışsa sayım
/// orada sıfırdan başlar (cümle düzensiz ölçüden sonra yeniden başlar).
fn phrase_positions(input: &PlanInput) -> Vec<Option<usize>> {
    let four = BEATS_PER_BAR as usize;
    let mut beats = 0usize;
    (0..input.downbeats.len())
        .map(|i| {
            let after_irregular = i > 0 && bar_beats_at(input, i - 1) != four;
            if after_irregular && bar_beats_at(input, i) == four && !beats.is_multiple_of(four) {
                beats = 0;
            }
            let here = beats.is_multiple_of(four).then_some(beats / four);
            beats += bar_beats_at(input, i);
            here
        })
        .collect()
}

/// Giden şarkıda, `overlap` saniyelik (`bars` ölçü) örtüşmenin sığacağı en iyi cümle başı. Örtüşme
/// yalnızca düzenli ölçülere düşer.
fn pick_out_point(out: &PlanInput, overlap: f64, bars: usize) -> Option<OutCandidate> {
    let bar_secs = BEATS_PER_BAR * 60.0 / out.bpm;
    let tolerance = bar_secs / 2.0;
    let last_section = out.sections.len().checked_sub(1);
    let phrases = phrase_positions(out);
    let mut best: Option<OutCandidate> = None;
    for (index, &t) in out.downbeats.iter().enumerate() {
        let Some(phrase) = phrases[index] else {
            continue;
        };
        if !phrase.is_multiple_of(PHRASE_BARS)
            || !regular_bars(out, index, bars)
            || !t.is_finite()
            || t < out.duration_secs * MIN_OUT_FRACTION
            || t + overlap > out.duration_secs
        {
            continue;
        }
        let mut score = t / out.duration_secs;
        if phrase.is_multiple_of(4 * PHRASE_BARS) {
            score += 1.0;
        } else if phrase.is_multiple_of(2 * PHRASE_BARS) {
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
    let (out_traits, in_traits) = (out.traits(), inc.traits());
    if let Some(block) = alignment_block(&out_traits, &in_traits, config) {
        let reason = block.reason(&out_traits, &in_traits, config);
        return safe_plan(out, inc, reason);
    }
    let TempoFit {
        octave,
        diff,
        use_varispeed,
        varispeed_ratio,
        max_overlap,
        engine_limit,
        bar_secs,
        ..
    } = tempo_fit(&out_traits, &in_traits, config);

    let mut last_reason = String::from("uygun cümle başı bulunamadı");
    for bars in BAR_OPTIONS {
        let overlap = f64::from(bars) * bar_secs;
        // Uzun seçenek motora sığmıyor ya da vuruşlar kayıyor: kısası denenir (en kısası
        // `alignment_block`'ta denetlendi).
        if overlap > engine_limit || overlap > max_overlap {
            continue;
        }
        // Gelen şarkı, ilk [`ENTRY_BARS`] ölçü başından örtüşmesi düzenli (4 vuruşlu) ölçülere düşen
        // ilkinden girer (hız eşitlemesi ölçüyü korur; oktavda ölçü sayısı `incoming_bars`).
        let in_bars = incoming_bars(bars, octave);
        let Some(&in_at) = (0..ENTRY_BARS.min(inc.downbeats.len()))
            .find(|&i| regular_bars(inc, i, in_bars))
            .and_then(|i| inc.downbeats.get(i))
        else {
            last_reason = String::from("gelen şarkının girişinde ölçü değişiyor");
            continue;
        };
        // Gelen şarkıdan tüketilen süre hız oranıyla ölçeklenir.
        if in_at + overlap * varispeed_ratio > inc.duration_secs {
            last_reason = String::from("gelen şarkı çok kısa");
            continue;
        }
        let Some(point) = pick_out_point(out, overlap, bars as usize) else {
            last_reason = String::from("uygun cümle başı bulunamadı");
            continue;
        };
        let mut reason = if use_varispeed && config.tempo == TempoMatch::Stretch {
            format!(
                "{} → {} BPM, %{} hız eşitleme (germe, perde korunur), ",
                fmt_num(out.bpm),
                fmt_num(inc.bpm),
                fmt_num(diff * 100.0),
            )
        } else if use_varispeed {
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
        if octave != 0 {
            // Gelenin ölçüsü iki kat uzun/kısa: cümle hizası yalnızca ilk ölçü başında tutar.
            reason.push_str(" (yarım/çift tempo eşleşmesi)");
        }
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
            bar_beats: Vec::new(),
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
            bpm_rel_error: 0.0,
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
            ..PlanConfig::default()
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
            ..PlanConfig::default()
        };
        let p = plan_transition(&song(124.0, 128), &song(126.0, 128), off);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("10 ms"), "{}", p.reason);
    }

    #[test]
    fn buyuk_tempo_farki_safe() {
        let p = plan(&song(120.0, 128), &song(132.0, 128)); // simetrik: 132/120 − 1 = %10
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("tempo farkı %10"), "{}", p.reason);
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
        // Aynı girdinin kopyası, her ayarda ve çeşitli çiftlerde birebir aynı planı verir.
        let off = PlanConfig {
            allow_varispeed: false,
            ..PlanConfig::default()
        };
        for (x, y) in [(124.0, 125.0), (140.0, 70.0), (100.0, 130.0), (70.0, 71.0)] {
            let (a, b) = (song(x, 128), song(y, 96));
            for config in [PlanConfig::default(), off] {
                assert_eq!(
                    plan_transition(&a, &b, config),
                    plan_transition(&a.clone(), &b.clone(), config)
                );
            }
        }
    }

    #[test]
    fn germe_ayarinda_yuzde_dorde_kadar_hizalanir_iki_yonde_de() {
        let stretch = PlanConfig::for_tempo(TempoMatch::Stretch);
        assert_eq!(stretch.max_speed_diff(), MAX_STRETCH_DIFF);
        assert_eq!(PlanConfig::default().max_speed_diff(), MAX_VARISPEED_DIFF);
        // %3 ve tam %4 (104/100 − 1, kayan noktada biraz üstü olsa da), iki yönde.
        for (a, b) in [
            (100.0, 103.0),
            (103.0, 100.0),
            (100.0, 104.0),
            (104.0, 100.0),
            (120.0, 124.8),
            (120.0, 115.4),
        ] {
            let p = plan_transition(&song(a, 128), &song(b, 128), stretch);
            assert_eq!(p.style, TransitionStyle::Aligned, "{a}→{b}: {}", p.reason);
            assert!((p.varispeed_ratio - a / b).abs() < 1e-12, "{a}→{b}");
            // Kayma kalmadığı için en uzun seçenek (16 ölçü) seçilir.
            assert_eq!(p.bars, 16, "{a}→{b}");
            assert!(p.reason.contains("germe, perde korunur"), "{}", p.reason);
            assert!(
                alignment_block(&song(a, 128).traits(), &song(b, 128).traits(), stretch).is_none()
            );
            // Varispeed ayarında (bugünkü varsayılan) aynı çift hizalanmaz.
            let v = plan(&song(a, 128), &song(b, 128));
            assert_eq!(
                (v.style, v.varispeed_ratio),
                (TransitionStyle::Safe, 1.0),
                "{a}→{b}"
            );
        }
        // %4'ün hemen üstü: iki yönde de hız eşitleme yok, kayma kuralıyla Safe.
        for (a, b) in [(100.0, 104.01), (104.01, 100.0)] {
            let p = plan_transition(&song(a, 128), &song(b, 128), stretch);
            assert_eq!(
                (p.style, p.varispeed_ratio),
                (TransitionStyle::Safe, 1.0),
                "{a}→{b}"
            );
            let block =
                alignment_block(&song(a, 128).traits(), &song(b, 128).traits(), stretch).unwrap();
            assert_eq!(block.cause, SafeCause::TempoDrift);
        }
        // %2'ye kadar iki ayar aynı oranı seçer; yalnızca gerekçe yolu söyler.
        let (v, g) = (
            plan(&song(100.0, 128), &song(101.5, 128)),
            plan_transition(&song(100.0, 128), &song(101.5, 128), stretch),
        );
        assert_eq!(
            (
                v.style,
                v.out_at_secs,
                v.in_at_secs,
                v.bars,
                v.varispeed_ratio
            ),
            (
                g.style,
                g.out_at_secs,
                g.in_at_secs,
                g.bars,
                g.varispeed_ratio
            )
        );
        assert!(
            v.reason.contains("sent") && !v.reason.contains("germe"),
            "{}",
            v.reason
        );
        assert!(
            g.reason.contains("germe") && !g.reason.contains("sent"),
            "{}",
            g.reason
        );
    }

    fn is_tempo_block(p: &TransitionPlan) -> bool {
        p.style == TransitionStyle::Safe && p.reason.contains("(en çok %8)")
    }

    #[test]
    fn tempo_farki_simetrik() {
        // 100→98 ile 98→100 aynı fark (%2,04) ve aynı karar: varispeed dışı, kayma kuralıyla Safe.
        for (a, b) in [(100.0, 98.0), (98.0, 100.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert_eq!(p.style, TransitionStyle::Safe, "{a}→{b}: {}", p.reason);
            assert_eq!(p.varispeed_ratio, 1.0);
            assert!(p.reason.contains("%2"), "{}", p.reason);
        }
        // %1,93: iki yönde de varispeed.
        for (a, b) in [(100.0, 98.1), (98.1, 100.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert_eq!(p.style, TransitionStyle::Aligned, "{a}→{b}: {}", p.reason);
            assert!((p.varispeed_ratio - a / b).abs() < 1e-12);
        }
        // %8'in üstü (108,1 / 100): iki yönde de tempo farkından Safe, aynı gerekçe.
        let (x, y) = (
            plan(&song(100.0, 128), &song(108.1, 128)),
            plan(&song(108.1, 128), &song(100.0, 128)),
        );
        assert!(
            is_tempo_block(&x) && is_tempo_block(&y),
            "{} / {}",
            x.reason,
            y.reason
        );
        assert!(x.reason.contains("%8,1") && y.reason.contains("%8,1"));
    }

    #[test]
    fn tam_sinirlar_kayan_noktaya_takilmaz() {
        // Tam %2: iki yönde varispeed (102/100 − 1 = 0,020000000000000018 olsa da).
        for (a, b) in [(100.0, 102.0), (102.0, 100.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert_eq!(p.style, TransitionStyle::Aligned, "{a}→{b}: {}", p.reason);
            assert!((p.varispeed_ratio - a / b).abs() < 1e-12);
            assert!(p.pitch_cents().abs() <= 35.0);
        }
        // %2'nin hemen üstü: varispeed yok.
        for (a, b) in [(100.0, 102.01), (102.01, 100.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert_eq!(p.varispeed_ratio, 1.0, "{a}→{b}");
            assert_eq!(p.style, TransitionStyle::Safe);
        }
        // Tam %8: güvenlik kuralından geçer (Safe yalnızca 10 ms kaymasından); hemen üstü tempo
        // farkından Safe.
        for (a, b) in [(100.0, 108.0), (108.0, 100.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert_eq!(p.style, TransitionStyle::Safe);
            assert!(!is_tempo_block(&p), "{a}→{b}: {}", p.reason);
            assert!(p.reason.contains("10 ms"), "{}", p.reason);
        }
        for (a, b) in [(100.0, 108.01), (108.01, 100.0)] {
            assert!(
                is_tempo_block(&plan(&song(a, 128), &song(b, 128))),
                "{a}→{b}"
            );
        }
    }

    #[test]
    fn perde_siniri_iki_yonde() {
        for (a, b) in [
            (100.0, 102.0),
            (102.0, 100.0),
            (124.0, 126.0),
            (126.0, 124.0),
        ] {
            let c = plan(&song(a, 128), &song(b, 128)).pitch_cents();
            assert!(c.abs() <= 35.0 && c.abs() > 0.0, "{a}→{b}: {c}");
            assert_eq!(c < 0.0, a < b, "{a}→{b}: {c}");
        }
    }

    #[test]
    fn yuzde_sekiz_alti_guvenlik_kuralindan_gecer() {
        // %7,9 fark: tempo kuralı Safe demez; Safe'in nedeni 10 ms kaymasıdır.
        let p = plan(&song(100.0, 128), &song(107.9, 128));
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(!is_tempo_block(&p), "{}", p.reason);
        assert!(p.reason.contains("10 ms"), "{}", p.reason);
    }

    #[test]
    fn uc_ikiye_oran_safe() {
        for (a, b) in [(120.0, 180.0), (180.0, 120.0)] {
            let p = plan(&song(a, 128), &song(b, 128));
            assert!(is_tempo_block(&p), "{a}→{b}: {}", p.reason);
        }
    }

    #[test]
    fn varispeed_oraninda_gelenden_tuketilen_sure_sarkiya_sigar() {
        // Giden 102 BPM, gelen 100 BPM: oran 1,02 → gelenden 16 ölçülük örtüşme 16 · 2,4 sn
        // tüketir. 15 ölçülük gelen şarkıya 16 ölçü sığmaz (8'e düşer), 17 ölçülüğe sığar.
        let out = song(102.0, 128);
        let short = song(100.0, 15);
        let p = plan(&out, &short);
        assert_eq!(p.bars, 8, "{}", p.reason);
        assert!(p.varispeed_ratio > 1.0);
        let long = song(100.0, 17);
        let q = plan(&out, &long);
        assert_eq!(q.bars, 16, "{}", q.reason);
        for (plan, inc) in [(&p, &short), (&q, &long)] {
            let used = plan.in_at_secs + plan.overlap_secs * plan.varispeed_ratio;
            assert!(used <= inc.duration_secs + 1e-9, "{used}");
        }
    }

    #[test]
    fn bozuk_zamanlar_safe_olur() {
        let base = song(124.0, 128);
        let mut nan_first = base.clone();
        nan_first.downbeats[0] = f64::NAN;
        let mut negative = base.clone();
        negative.downbeats[0] = -1.0;
        let mut inf = base.clone();
        inf.downbeats[10] = f64::INFINITY;
        let mut section = base.clone();
        section.sections[0].start = f64::NAN;
        let mut reversed = base.clone();
        reversed.sections[1].end = reversed.sections[1].start - 1.0;
        let mut drop = base.clone();
        drop.drops.push(-0.5);
        for bad in [&nan_first, &negative, &inf, &section, &reversed, &drop] {
            for p in [plan(bad, &base), plan(&base, bad)] {
                assert_eq!(p.style, TransitionStyle::Safe, "{}", p.reason);
                assert!(p.reason.contains("eksik"), "{}", p.reason);
                assert!(p.out_at_secs.is_finite() && p.in_at_secs.is_finite());
                assert!(p.overlap_secs.is_finite() && p.varispeed_ratio.is_finite());
            }
        }
    }

    #[test]
    fn oktav_eslesmesi_gerekcede_belirtilir() {
        for (a, b) in [(140.0, 70.0), (70.0, 140.0)] {
            let p = plan(&song(a, 160), &song(b, 160));
            assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
            assert!(p.reason.contains("yarım/çift tempo"), "{}", p.reason);
        }
        let same = plan(&song(124.0, 128), &song(124.0, 128));
        assert!(!same.reason.contains("yarım/çift"), "{}", same.reason);
    }

    #[test]
    fn motor_siniri_asilmaz() {
        // 70 BPM'de 16 ölçü 54,9 sn: motorun planlı örtüşme sınırına (60 sn) sığar (eski bekletme
        // kuyruğu sınırında, ≈ 41,7 sn, 8 ölçüye düşüyordu; kalite taraması 2. iş). 52 BPM'de 16 ölçü
        // 73,8 sn: sığmaz, 8 ölçü.
        let (out, inc) = (song(70.0, 128), song(70.0, 128));
        let p = plan(&out, &inc);
        assert_eq!(p.bars, 16, "{}", p.reason);
        assert_eq!(plan(&song(52.0, 128), &song(52.0, 128)).bars, 8);
        assert!(p.overlap_secs <= ENGINE_MAX_OVERLAP_SECS);
        // Daha dar sınır daha kısa, çok dar sınır Safe; geniş sınır 16 ölçü.
        let with = |max_overlap_secs| PlanConfig {
            max_overlap_secs,
            ..PlanConfig::default()
        };
        let q = plan_transition(&out, &inc, with(20.0));
        assert_eq!(q.bars, 4, "{}", q.reason);
        assert!(q.overlap_secs <= 20.0);
        assert_eq!(
            plan_transition(&out, &inc, with(5.0)).style,
            TransitionStyle::Safe
        );
        assert_eq!(plan_transition(&out, &inc, with(60.0)).bars, 16);
        // Geçersiz sınır (NaN) hizalı plan üretmez.
        assert_eq!(
            plan_transition(&out, &inc, with(f64::NAN)).style,
            TransitionStyle::Safe
        );
        // Varsayılan sınır motorun planlı örtüşme sınırıdır (akıtılır; bekletme kuyruğuna bağlı değil).
        assert_eq!(
            ENGINE_MAX_OVERLAP_SECS,
            crate::audio::crossfade::planned::MAX_OVERLAP_SECS
        );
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

    fn fitted_map(bpm_exact: f64, dj_ready: bool) -> SongMap {
        use crate::analysis::grid_fit::GridSegment;
        use crate::analysis::structure::Section;
        let mut map = SongMap {
            meter: 4,
            downbeat_phase: 0,
            grouping: vec![],
            meter_confidence: 0.8,
            downbeats: vec![1.0, 3.0],
            bar_starts: Vec::new(),
            sections: vec![Section {
                start: 0.0,
                end: 4.0,
                energy: 0.5,
                label: 0,
            }],
            drops: vec![1.0, 2.0],
            drop_confidence: vec![0.9, 0.2],
            energy: vec![],
            grid_fit: GridFit::default(),
        };
        if bpm_exact > 0.0 {
            map.grid_fit = GridFit {
                bpm_exact,
                residual_median_ms: 4.0,
                residual_p95_ms: 12.0,
                dj_ready,
                segments: vec![GridSegment {
                    anchor: 1.0,
                    end: 1.0 + 399.0 * 60.0 / bpm_exact,
                    bpm: bpm_exact,
                }],
            };
        }
        map
    }

    fn fitted_input(bpm_exact: f64, dj_ready: bool) -> PlanInput {
        let grid = BeatGrid {
            bpm: (bpm_exact * 10.0).round() / 10.0,
            beats: vec![],
            variable_tempo: false,
        };
        let map = fitted_map(bpm_exact, dj_ready);
        PlanInput::from_analysis(&map, &grid, 4.0, Some(-8.0))
    }

    #[test]
    fn songmap_ten_doldurur() {
        let mut map = fitted_map(120.03, true);
        map.sections[0].end = 4.0;
        let grid = BeatGrid {
            bpm: 120.0,
            beats: vec![],
            variable_tempo: true,
        };
        let input = PlanInput::from_analysis(&map, &grid, 4.0, Some(-8.0));
        // Tempo yuvarlı 120,0 değil, uydurmanın yuvarlanmamış değeri.
        assert_eq!(input.bpm, 120.03);
        assert!(input.variable_tempo && !input.aksak);
        assert_eq!(input.drops, vec![1.0]);
        assert_eq!(input.sections.len(), 1);
        assert_eq!(input.lufs, Some(-8.0));
        assert_eq!(input.dj_ready, Some(true));
        assert_eq!(input.grid_residual_ms, Some(12.0));
        assert!(input.bpm_rel_error >= BPM_ERROR_FLOOR && input.bpm_rel_error < 1e-4);
    }

    /// Parça parça ölçü: ölçü başı başına ölçünün vuruş sayısı haritadan (son ölçü `meter`); ölçü
    /// şarkının çoğunda 4 ise şarkı 4/4 sayılır (düzensiz ölçüler planda ayrıca kaçınılır).
    #[test]
    fn olcu_uzunluklari_haritadan_gelir() {
        let grid = BeatGrid {
            bpm: 120.0,
            beats: vec![],
            variable_tempo: false,
        };
        let mut map = fitted_map(120.03, true);
        map.downbeats = vec![1.0, 3.0, 4.5, 6.5];
        map.bar_starts = vec![0, 4, 7, 11];
        let input = PlanInput::from_analysis(&map, &grid, 8.0, None);
        assert_eq!(input.meter, 4);
        assert_eq!(input.bar_beats, vec![4, 3, 4, 4]);
        // Ölçü başlarıyla eşleşmeyen sıralar (eski önbellek): boş, hepsi `meter`.
        map.bar_starts.clear();
        assert!(PlanInput::from_analysis(&map, &grid, 8.0, None)
            .bar_beats
            .is_empty());
    }

    /// Giden şarkıda düzensiz ölçü (ör. araya giren 3'lük) örtüşmenin içine düşmez; cümleler düzensiz
    /// ölçüden sonra yeniden sayılır.
    #[test]
    fn duzensiz_olcu_ortusmeye_dusmez() {
        let mut out = song(124.0, 128);
        out.bar_beats = vec![4; 128];
        out.bar_beats[115] = 3;
        let p = plan(&out, &song(124.0, 128));
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        let index = out
            .downbeats
            .iter()
            .position(|&d| (d - p.out_at_secs).abs() < 1e-9)
            .unwrap();
        let covered = index..index + p.bars as usize;
        assert!(!covered.contains(&115), "{index} + {}", p.bars);
        assert!(
            index % 8 == 0 || index > 115 && (index - 116) % 8 == 0,
            "{index}"
        );
        // Düzensiz ölçü erken ve bütün şarkı boyunca kayma: cümle başı düzensizden sonra sayılır.
        let mut out = song(124.0, 128);
        out.bar_beats = vec![4; 128];
        out.bar_beats[2] = 2;
        let p = plan(&out, &song(124.0, 128));
        let index = out
            .downbeats
            .iter()
            .position(|&d| (d - p.out_at_secs).abs() < 1e-9)
            .unwrap();
        assert_eq!((index - 3) % 8, 0, "{index}");
    }

    /// Gelen şarkının girişinde (örtüşmenin süresince) ölçü düzenli olmalı; değilse kısa seçenek, o da
    /// olmazsa güvenli geçiş.
    #[test]
    fn gelen_sarkinin_girisi_duzenli_olmali() {
        let out = song(124.0, 128);
        let mut inc = song(124.0, 128);
        inc.bar_beats = vec![4; 128];
        inc.bar_beats[5] = 2;
        let p = plan(&out, &inc);
        assert_eq!(
            (p.style, p.bars),
            (TransitionStyle::Aligned, 4),
            "{}",
            p.reason
        );
        inc.bar_beats[5] = 4;
        inc.bar_beats[3] = 2;
        let p = plan(&out, &inc);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(
            p.reason.contains("girişinde ölçü değişiyor"),
            "{}",
            p.reason
        );
    }

    /// Yarım/çift tempo eşleşmesinde gelen şarkının denetlenen ölçüsü oktava göre: gelen yarı hızdaysa
    /// ölçüsü iki kat uzun (yarısı kadar ölçü), iki kat hızlıysa iki katı (bağımsız inceleme).
    #[test]
    fn oktav_eslesmesinde_gelen_olcu_sayisi() {
        // 128 → 64: 16 ölçülük seçenek gelende 8 ölçü ister (5. ölçü düzensiz: olmaz), 8'lik 4 ister.
        let mut slow = song(64.0, 96);
        slow.bar_beats = vec![4; 96];
        slow.bar_beats[5] = 2;
        let p = plan(&song(128.0, 128), &slow);
        assert_eq!(
            (p.style, p.bars),
            (TransitionStyle::Aligned, 8),
            "{}",
            p.reason
        );
        // 70 → 140: 4 ölçülük seçenek gelende 8 ölçü ister; 9. ölçü düzensiz: 4'lük olur, 8'lik olmaz.
        let mut fast = song(140.0, 192);
        fast.bar_beats = vec![4; 192];
        fast.bar_beats[9] = 2;
        let p = plan(&song(70.0, 96), &fast);
        assert_eq!(
            (p.style, p.bars),
            (TransitionStyle::Aligned, 4),
            "{}",
            p.reason
        );
        fast.bar_beats[9] = 4;
        fast.bar_beats[7] = 2;
        let p = plan(&song(70.0, 96), &fast);
        assert_eq!(p.style, TransitionStyle::Safe, "{}", p.reason);
    }

    /// Gelen şarkının ilk ölçüsü düzensizse (ör. 2 vuruşluk giriş) sonraki ölçü başından girilir.
    #[test]
    fn gelen_sarki_duzensiz_ilk_olcuden_sonra_girer() {
        let mut inc = song(124.0, 128);
        inc.bar_beats = vec![4; 128];
        inc.bar_beats[0] = 2;
        let p = plan(&song(124.0, 128), &inc);
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert!(
            (p.in_at_secs - inc.downbeats[1]).abs() < 1e-9,
            "{}",
            p.in_at_secs
        );
    }

    /// Örtüşmenin hemen ardındaki ölçü (index + bars) düzensiz olabilir: örtüşme orada biter.
    #[test]
    fn ortusmeden_sonraki_olcu_duzensiz_olabilir() {
        let mut out = song(124.0, 128);
        out.bar_beats = vec![4; 128];
        out.bar_beats[120] = 3;
        let bar_secs = 4.0 * 60.0 / 124.0;
        let point = pick_out_point(&out, 8.0 * bar_secs, 8).unwrap();
        assert!((point.at - out.downbeats[112]).abs() < 1e-9, "{}", point.at);
    }

    /// Birbirini dengeleyen düzensiz ölçüler (3 + 5 = iki ölçü) cümle sayımını kaydırmaz.
    #[test]
    fn dengelenen_duzensiz_olculer_cumleyi_kaydirmaz() {
        let mut out = song(124.0, 128);
        out.bar_beats = vec![4; 128];
        out.bar_beats[100] = 3;
        out.bar_beats[101] = 5;
        let p = plan(&out, &song(124.0, 128));
        assert!((p.out_at_secs - out.downbeats[112]).abs() < 1e-9, "{p:?}");
    }

    /// Gerekçe gerçek nedeni söyler: giriş uzun seçenekte düzensiz, kısalarda giden şarkıda yer yoksa
    /// "uygun cümle başı bulunamadı".
    #[test]
    fn gerekce_son_nedeni_soyler() {
        let mut inc = song(124.0, 128);
        inc.bar_beats = vec![4; 128];
        inc.bar_beats[7] = 2;
        let p = plan(&song(124.0, 10), &inc);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("uygun cümle başı"), "{}", p.reason);
    }

    /// Dört ondalıklı tempolu, planlamaya uygun (süre ve ölçü başları yeterli) şarkı.
    fn long_song(bpm: f64, error: f64) -> PlanInput {
        PlanInput {
            bpm_rel_error: error,
            dj_ready: Some(true),
            ..song(bpm, 128)
        }
    }

    #[test]
    fn yuvarlamada_esit_gorunen_cift_dogru_varispeed_orani_kullanir() {
        // 124,04 ve 123,96 tek ondalığa yuvarlanınca ikisi de 124,0: eski yol "fark 0" sayardı.
        assert_eq!(
            (124.04_f64 * 10.0).round() / 10.0,
            (123.96_f64 * 10.0).round() / 10.0
        );
        let p = plan(
            &long_song(124.04, BPM_ERROR_FLOOR),
            &long_song(123.96, BPM_ERROR_FLOOR),
        );
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert!(
            (p.varispeed_ratio - 124.04 / 123.96).abs() < 1e-12,
            "{}",
            p.varispeed_ratio
        );
        assert_ne!(p.varispeed_ratio, 1.0);
        // Varispeed'siz aynı çiftte 16 ölçü ~25 ms kayardı: plan kısalır ya da Safe olur.
        let off = PlanConfig {
            allow_varispeed: false,
            ..PlanConfig::default()
        };
        let q = plan_transition(&long_song(124.04, 0.0), &long_song(123.96, 0.0), off);
        let drift = q.overlap_secs * (124.04_f64 / 123.96 - 1.0);
        assert!(
            q.style == TransitionStyle::Safe || drift <= MAX_DRIFT_SECS,
            "{drift}"
        );
    }

    #[test]
    fn dj_hazir_degilse_safe() {
        let mut inc = long_song(124.0, BPM_ERROR_FLOOR);
        inc.dj_ready = Some(false);
        let p = plan(&long_song(124.0, BPM_ERROR_FLOOR), &inc);
        assert_eq!(p.style, TransitionStyle::Safe);
        assert!(p.reason.contains("DJ"), "{}", p.reason);
        // Analizden gelen: bayrak kapalı → Safe.
        let out = fitted_input(124.0, false);
        assert_eq!(out.dj_ready, Some(false));
    }

    #[test]
    fn eski_kayit_izgarasiz_safe() {
        // grid_fit varsayılan (ritim sürümü 10 öncesi kayıt): tempo 0, dj_ready false.
        let old = fitted_input(0.0, false);
        assert_eq!(old.bpm, 0.0);
        assert_eq!(old.dj_ready, Some(false));
        assert!(!old.bpm_rel_error.is_finite());
        let p = plan(&old, &long_song(124.0, BPM_ERROR_FLOOR));
        assert_eq!(p.style, TransitionStyle::Safe);
        assert_eq!(p.varispeed_ratio, 1.0);
        let q = plan(&long_song(124.0, BPM_ERROR_FLOOR), &old);
        assert_eq!(q.style, TransitionStyle::Safe);
    }

    #[test]
    fn olcum_hatasi_buyukse_ortusme_kisalir() {
        // Her şarkıda 2e-4 → toplam 4e-4: varispeed'li bile 10 ms / 4e-4 = 25 sn; 124 BPM'de
        // 16 ölçü 30,97 sn sığmaz, 8 ölçü 15,5 sn sığar.
        let p = plan(&long_song(124.0, 2e-4), &long_song(124.0, 2e-4));
        assert_eq!(p.style, TransitionStyle::Aligned, "{}", p.reason);
        assert_eq!(p.bars, 8);
        assert!(p.overlap_secs * 4e-4 <= MAX_DRIFT_SECS);
        // Çok büyük hata: 4 ölçü (7,7 sn) bile sığmaz → Safe.
        let q = plan(&long_song(124.0, 1e-3), &long_song(124.0, 1e-3));
        assert_eq!(q.style, TransitionStyle::Safe);
        assert!(q.reason.contains("10 ms"), "{}", q.reason);
        // Taban hata: tam uzunluk korunur.
        let r = plan(
            &long_song(124.0, BPM_ERROR_FLOOR),
            &long_song(124.0, BPM_ERROR_FLOOR),
        );
        assert_eq!(r.bars, 16);
    }

    #[test]
    fn bpm_hatasi_artik_ve_vurus_sayisina_gore_buyur() {
        use crate::analysis::grid_fit::GridSegment;
        let fit = |p95: f32, beats: f64| GridFit {
            bpm_exact: 124.0,
            residual_median_ms: p95 / 2.0,
            residual_p95_ms: p95,
            dj_ready: true,
            segments: vec![GridSegment {
                anchor: 0.0,
                end: (beats - 1.0) * 60.0 / 124.0,
                bpm: 124.0,
            }],
        };
        // Küçük artık, çok vuruş: taban.
        assert_eq!(bpm_rel_error(&fit(5.0, 400.0)), BPM_ERROR_FLOOR);
        // Büyük artık, az vuruş: taban üstü ve tek yönlü büyüyen.
        let few = bpm_rel_error(&fit(60.0, 40.0));
        let more = bpm_rel_error(&fit(60.0, 80.0));
        assert!(
            few > 1e-3 && few > more && more > BPM_ERROR_FLOOR,
            "{few} {more}"
        );
        assert!(bpm_rel_error(&fit(60.0, 40.0)) > bpm_rel_error(&fit(20.0, 40.0)));
        // Elle kontrol: σ = 60/1,96 ms, N = 40 → 3·σ·sqrt(12/(40·1599))·124/60.
        let sigma = 0.060 / 1.96;
        let expected = 3.0 * sigma * (12.0_f64 / (40.0 * 1599.0)).sqrt() * 124.0 / 60.0;
        assert!((few - expected).abs() / expected < 1e-6, "{few} {expected}");
        assert!(!bpm_rel_error(&GridFit::default()).is_finite());
    }

    /// Çift kararı büyük diziler olmadan verilir ve planla aynıdır: `Some` hep `Safe`, nedeni
    /// planın gerekçesiyle aynı; `None` düzenli şarkıda `Aligned`.
    #[test]
    fn cift_karari_planla_ayni() {
        let cfg = PlanConfig::default();
        let check = |out: &PlanInput, inc: &PlanInput| {
            let block = alignment_block(&out.traits(), &inc.traits(), cfg);
            let plan = plan_transition(out, inc, cfg);
            match block {
                Some(b) => {
                    assert_eq!(plan.style, TransitionStyle::Safe);
                    assert_eq!(
                        plan.reason,
                        format!(
                            "Kısa güvenli geçiş: {}",
                            b.reason(&out.traits(), &inc.traits(), cfg)
                        )
                    );
                }
                None => assert_eq!(plan.style, TransitionStyle::Aligned, "{}", plan.reason),
            }
            block.map(|b| (b.cause, b.side))
        };
        let base = song(126.0, 96);
        assert_eq!(check(&base, &song(127.0, 96)), None);
        assert_eq!(check(&base, &song(128.5, 96)), None, "%2 içinde");
        assert_eq!(
            check(&base, &song(129.5, 96)),
            Some((SafeCause::TempoDrift, None)),
            "%2,8: hız eşitlenmez, 4 ölçüde de kayar"
        );
        assert_eq!(
            check(&base, &song(140.0, 96)),
            Some((SafeCause::TempoTooFar, None))
        );
        // Gelen şarkının girişinde (ilk dört ölçü başının hiçbirinden) 4 düzenli ölçü yok: tahmin de
        // planla aynı.
        let mut broken_intro = song(126.0, 96);
        broken_intro.bar_beats = vec![4; 96];
        broken_intro.bar_beats[1] = 2;
        broken_intro.bar_beats[3] = 2;
        assert_eq!(
            check(&base, &broken_intro),
            Some((SafeCause::IntroMeter, Some(Side::In)))
        );
        broken_intro.bar_beats[3] = 4;
        assert_eq!(
            check(&base, &broken_intro),
            None,
            "girişin 3. ölçüsünden 4 düzenli ölçü"
        );
        let mut three = song(126.0, 96);
        three.meter = 3;
        assert_eq!(
            check(&base, &three),
            Some((SafeCause::NotFourFour, Some(Side::In)))
        );
        let mut shaky = song(126.0, 96);
        shaky.meter_confidence = 0.3;
        assert_eq!(
            check(&shaky, &base),
            Some((SafeCause::MeterConfidence, Some(Side::Out)))
        );
        let mut not_ready = song(126.0, 96);
        not_ready.dj_ready = Some(false);
        not_ready.meter = 3;
        assert_eq!(
            check(&base, &not_ready),
            Some((SafeCause::NotDjReady, Some(Side::In))),
            "ilk takılan kural"
        );
        let mut empty = song(126.0, 96);
        empty.downbeats.clear();
        assert_eq!(
            check(&empty, &base),
            Some((SafeCause::Incomplete, Some(Side::Out)))
        );
        let no_vari = PlanConfig {
            allow_varispeed: false,
            ..cfg
        };
        assert_eq!(
            alignment_block(&base.traits(), &song(127.0, 96).traits(), no_vari).map(|b| b.cause),
            Some(SafeCause::TempoDrift),
            "hız eşitleme kapalıyken %0,8 de kayar"
        );
    }

    /// 16 ölçü kaymadan engellenip kısa seçeneklerde cümle başı bulunamayınca gerekçe "kayar" demez:
    /// 8 ve 4 ölçü kaymıyordu, sorun cümle başı (P4a'nın eski metni burada yanlıştı; 12 Kasım).
    #[test]
    fn uzun_secenek_kayip_kisada_cumle_basi_yoksa_gerekce_dogru() {
        let cfg = PlanConfig::default();
        let mut out = song(126.0, 18);
        // Ölçüm payı: 16 ölçü (~30,5 sn) kayar, 8 ve 4 ölçü (≤ 20 sn) kaymaz.
        out.bpm_rel_error = 2.5e-4;
        let mut inc = song(126.0, 96);
        inc.bpm_rel_error = 2.5e-4;
        assert_eq!(alignment_block(&out.traits(), &inc.traits(), cfg), None);
        let plan = plan_transition(&out, &inc, cfg);
        assert_eq!(plan.style, TransitionStyle::Safe);
        assert_eq!(
            plan.reason,
            "Kısa güvenli geçiş: uygun cümle başı bulunamadı"
        );
    }

    #[test]
    fn sayi_bicimi_turkce() {
        assert_eq!(fmt_num(1.6), "1,6");
        assert_eq!(fmt_num(126.0), "126");
        assert_eq!(fmt_num(123.96), "124");
    }
}
