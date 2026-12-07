//! Geçiş ölçüm tezgâhı (yol haritası P2): iki şarkı + geçiş planı → oynatıcının gerçek yolundan
//! çalınan çıktı ([`crate::audio::player::offline`]) → M2 ölçütleri ve zaman tabanı denetimi
//! ([`super::measure`]). Rapor yalnızca sayılardır (dosya adı içermez); protokol
//! `docs/dj/OLCUM-PROTOKOLU.md`.
//!
//! Aynı geçiş beş kez çalınır, hepsi aynı ayarla (aygıt hızı, eşitleme, ses yükseklikleri):
//!
//! 1. karışım: giden → gelen, geçiş açık (duyulan);
//! 2. gidenin payı: giden → gelenle aynı biçimde **sessiz** bir dosya;
//! 3. gelenin payı: gidenle aynı biçimde sessiz dosya → gelen;
//! 4. giden tek başına (aynı noktadan, sıradaki yok);
//! 5. gelen tek başına (baştan).
//!
//! Karıştırma doğrusal olduğu için 2 + 3 = 1 olmalıdır (taşma koruması devreye girmedikçe; rapor
//! bunu da ölçer). Bas çakışması payları (2, 3) karışımla karşılaştırır; tık ölçüsü payları kendi
//! tek başına çalınışlarıyla (4, 5); zaman tabanı tek başına çalınışı çözülen örneklerle
//! (analizin girdisi) ve payları tek başına çalınışla.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::bass_swap::BassSwap;
use super::measure::{
    band_power, bass_overlap, bass_third_difference, beat_offsets, dbfs, lag_frames, loudness_jump,
    mono, sample_at, simultaneous_bass_overlap, smooth_gain_residual, true_peak_dbtp, windowed_db,
    BassOverlap, BeatOffsets, LoudnessJump, BASS_BLOCK_SECS, BASS_HIGH_HZ, BASS_HOP_SECS,
    BASS_LOW_HZ, BASS_OVERLAP_TARGET_DB, BASS_SMOOTH_TARGET_RATIO, BASS_WINDOW_SECS,
    BEAT_P95_TARGET_MS, CLICK_TARGET_DBFS, LOUDNESS_JUMP_TARGET_LU, RESIDUAL_WINDOW_FRAMES,
    TRUE_PEAK_TARGET_DBTP,
};
use super::planned::{
    EnginePlan, BEATS_PER_BAR, MAX_OVERLAP_SECS, MAX_SPEED_DEVIATION, MIN_OVERLAP_SECS,
};
use super::synthetic::write_wav_f32;
use super::TempoMatch;
use super::MAX_SECONDS;
use crate::analysis::evaluate::BEAT_TOLERANCE;
use crate::analysis::spectrogram::{analyze_source_with, NetRun, Spectrogram};
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::loudness::{short_term_loudness, Loudness};
use crate::audio::player::offline::{render_offline_with, OfflineRender, OfflineRequest};
use crate::audio::render::FADE_SECONDS;
use crate::audio::transition_plan::{PlanInput, TransitionPlan as PlannerPlan};
use crate::audio::{AudioError, Sample};

/// Raporun biçim sürümü.
pub const REPORT_VERSION: u32 = 1;
/// Kayma aranan en büyük aralık (saniye).
const MAX_LAG_SECS: f64 = 0.05;
/// Zaman tabanı denetiminin penceresi: şarkının (ya da çalmanın) bu saniyesinden başlayıp bu
/// kadar süren bölüm (açılışın ses geçişinden uzak).
const LAG_WINDOW_START_SECS: f64 = 0.5;
const LAG_WINDOW_SECS: f64 = 2.0;
/// Zarf ölçümünün kutu süzgeci (sn). Daha kısası tonun dalgalanmasını izler: germede perde
/// korunurken faz değiştiği için ilinti düşer (sentetik çiftte 2 ms'de 0,41, 20 ms'de 0,98).
const ENVELOPE_SECS: f64 = 0.020;
/// Tık ölçüsünün örtüşmenin iki yanına taşan payı (saniye).
const CLICK_MARGIN_SECS: f64 = 0.1;

/// Geçiş planı. Bugünkü motor (parça 1) yalnızca şarkının sonunda, eşit güçlü, saniye cinsinden
/// geçiş yapar; giriş/çıkış noktaları ve stiller sonraki parçalarda (P4–P7) gelince buraya
/// eklenir, araç değişmeden ölçer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPlan {
    /// Geçişin uzunluğu (saniye; 1 … 10).
    pub length_secs: u8,
    #[serde(default)]
    pub style: TransitionStyle,
    /// Gidenin çıkış noktası (şarkı zamanı, saniye): planlı geçiş (P4b). `cue_in_secs` ve
    /// `overlap_secs` ile birlikte verilir; üçü de `None` ise düz geçiş (`length_secs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_out_secs: Option<f64>,
    /// Gelenin giriş noktası (şarkı zamanı, saniye): planlı geçiş.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_in_secs: Option<f64>,
    /// Planlı geçişin örtüşme süresi (çalma saniyesi).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap_secs: Option<f64>,
    /// Gelen şarkının hızı (varispeed; 1 = değişmez). Yalnızca planlı geçişte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub varispeed: Option<f64>,
    /// Gelen şarkının hızının uygulanışı (P6): varispeed (varsayılan, oynatıcınınki) ya da zaman germe.
    #[serde(default)]
    pub tempo: TempoMatch,
    /// Planın gerekçesi (planlayıcıdan; bilgi).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl TransitionPlan {
    /// Planlayıcının planından ölçüm planı. `Safe` planda noktalar boş kalır (P1'in düz geçişi,
    /// `safe_length_secs` uzunluğunda); gerekçe her durumda yazılır. Oynatıcıdaki gibi
    /// [`EnginePlan::from_plan`]ın reddettiği saçma plan da `Safe` sayılır.
    pub fn from_planner(plan: &PlannerPlan, safe_length_secs: u8) -> Self {
        let engine = EnginePlan::from_plan(plan, 1.0);
        Self {
            length_secs: safe_length_secs,
            // Oynatıcı planlı geçişi bas takasıyla yapar ([`super::bass_swap::DEFAULT_ENABLED`]).
            style: if engine.is_some() && super::bass_swap::DEFAULT_ENABLED {
                TransitionStyle::BassSwap
            } else {
                TransitionStyle::EqualPower
            },
            cue_out_secs: engine.map(|e| e.out_at_secs),
            cue_in_secs: engine.map(|e| e.in_at_secs),
            overlap_secs: engine.map(|e| e.overlap_secs),
            varispeed: engine.map(|e| e.speed),
            tempo: TempoMatch::default(),
            reason: Some(plan.reason.clone()),
        }
    }

    /// Planlı geçişin motor planı; düz geçişse `None`. Yarım plan (yalnızca bir nokta) hatadır.
    fn engine(&self) -> Result<Option<EnginePlan>, MeasureError> {
        match (self.cue_out_secs, self.cue_in_secs, self.overlap_secs) {
            (None, None, None) => Ok(None),
            (Some(out_at_secs), Some(in_at_secs), Some(overlap_secs)) => {
                let speed = self.varispeed.unwrap_or(1.0);
                let plan = EnginePlan {
                    out_at_secs,
                    in_at_secs,
                    overlap_secs,
                    speed,
                    // Tezgâh çıkış efekti (P7) seçmez; vuruş yalnızca alanı doldurur (4 ölçü varsayımı).
                    beat_secs: overlap_secs / f64::from(4 * BEATS_PER_BAR),
                };
                let sane = [out_at_secs, in_at_secs, overlap_secs, speed]
                    .iter()
                    .all(|x| x.is_finite())
                    && out_at_secs >= 0.0
                    && in_at_secs >= 0.0
                    && (MIN_OVERLAP_SECS..=MAX_OVERLAP_SECS).contains(&overlap_secs)
                    && (speed - 1.0).abs() <= MAX_SPEED_DEVIATION;
                if sane {
                    Ok(Some(plan))
                } else {
                    Err(MeasureError::Plan(
                        "planlı geçişin noktaları, süresi ya da hızı geçersiz".to_owned(),
                    ))
                }
            }
            _ => Err(MeasureError::Plan(
                "planlı geçiş için çıkış noktası, giriş noktası ve örtüşme süresi birlikte verilmeli"
                    .to_owned(),
            )),
        }
    }
}

/// Geçiş stili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransitionStyle {
    /// Eşit güçlü düz geçiş (parça 1; kullanıcıya sunulmaz, motorun zemini).
    #[default]
    EqualPower,
    /// Planlı geçişte bas takası (P5, [`super::bass_swap`]): örtüşmenin ortasındaki ölçü
    /// sınırında gidenin bası iner, gelenin bası açılır. Yalnızca planlı geçişte (oynatıcının
    /// varsayılanı budur). Tık ölçüsü, payı tek başına çalınışın aynı bas takasından geçmiş
    /// hâliyle karşılaştırır (süzgeçli pay, ham tek başına çalınışın düzgün kazancı olamaz).
    BassSwap,
}

/// Örtüşmeden önce ve sonra çalınacak en az süre (saniye): kısa süreli yükseklik 3 sn'lik
/// pencere ister (`önce` penceresi geçişten önce, `sonra` penceresi geçişten 3 sn sonra biter);
/// 0,5 sn pay, 100 ms'lik adım ve taşma korumasının gecikmesi içindir.
pub const MIN_ROLL_SECS: f64 = 3.5;

/// Ölçümün ayarları.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MeasureOptions {
    /// Sanal aygıtın hızı (paylaşımlı mod; bit-perfect'te geçiş yapılmaz).
    pub device_rate: u32,
    /// Ses yüksekliği eşitlemesi (programın varsayılanı açık).
    pub normalize: bool,
    /// Örtüşmeden önce ve sonra çalınan süre (saniye; en az [`MIN_ROLL_SECS`]).
    pub pre_roll_secs: f64,
    pub post_roll_secs: f64,
}

impl Default for MeasureOptions {
    fn default() -> Self {
        Self {
            device_rate: 48_000,
            normalize: true,
            pre_roll_secs: 5.0,
            post_roll_secs: 5.0,
        }
    }
}

/// Geçişin bir yanı (giden ya da gelen şarkı).
#[derive(Debug, Clone, Default)]
pub struct Side {
    pub path: PathBuf,
    /// Analizin ölçtüğü ses yüksekliği (eşitleme bununla yapılır).
    pub loudness: Option<Loudness>,
    /// Analizin vuruşları (şarkı zamanı, saniye) ve temposu.
    pub analysis_beats: Option<Vec<f64>>,
    pub analysis_bpm: Option<f64>,
    /// Bilinen (doğru) vuruşlar: sentetik şarkıda üreteçten.
    pub known_beats: Option<Vec<f64>>,
    /// Kayıpsız kaynak (ör. sıkıştırılmış dosyanın WAV aslı): kodlayıcı ön boşluğunun denetimi.
    pub reference: Option<PathBuf>,
    /// Planlayıcının girdisi (analizden; planlı geçişi planlayıcıya yaptırmak için).
    pub plan_input: Option<PlanInput>,
}

/// Şarkının analizi (programın analiziyle aynı yol: `analysis::spectrogram`).
#[derive(Debug, Clone, Default)]
pub struct SongAnalysis {
    pub beats: Option<Vec<f64>>,
    pub bpm: Option<f64>,
    pub loudness: Option<Loudness>,
    /// Planlayıcının girdisi (şarkı haritası ve ızgara hazırsa): programın oynatıcısının
    /// kullandığıyla aynı ([`PlanInput::from_analysis`]).
    pub plan_input: Option<PlanInput>,
}

/// Şarkıyı programın analiziyle çözümler (`net`: ritim modeli; yoksa klasik izleyici).
pub fn analyze_song(path: &Path, net: Option<NetRun>) -> Result<SongAnalysis, AudioError> {
    let mut decoder = Decoder::open(path)?;
    let spectrogram = Spectrogram::new();
    analyze_source_with(&mut decoder, &spectrogram, &mut || {}, net);
    let grid = spectrogram.beat_grid();
    let loudness = spectrogram.measured_loudness().flatten();
    let duration = decoder.info().duration_secs.unwrap_or(0.0);
    let plan_input = match (spectrogram.song_map(), grid.as_ref()) {
        (Some(map), Some(grid)) => Some(PlanInput::from_analysis(
            &map,
            grid,
            duration,
            loudness.map(|l| l.integrated_lufs),
        )),
        _ => None,
    };
    Ok(SongAnalysis {
        beats: grid.as_ref().map(|g| g.beats.clone()),
        bpm: grid.map(|g| g.bpm),
        loudness,
        plan_input,
    })
}

/// Ölçüm hatası.
#[derive(Debug, thiserror::Error)]
pub enum MeasureError {
    #[error(transparent)]
    Audio(#[from] AudioError),
    #[error("dosya yazılamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("plan geçersiz: {0}")]
    Plan(String),
}

/// Ölçüm raporu (JSON).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionReport {
    pub version: u32,
    pub plan: TransitionPlan,
    pub options: MeasureOptions,
    pub outgoing: SongSummary,
    pub incoming: SongSummary,
    /// Geçiş yapıldı mı (albüm sırasında, kısa şarkıda yapılmaz).
    pub blended: bool,
    /// Payların çalınışı karışımla aynı yerlere oturdu mu (şarkı sınırları aynı).
    pub contributions_aligned: bool,
    pub overlap: Option<OverlapSpan>,
    pub time_base: TimeBase,
    pub beats: BeatReport,
    /// Bas çakışması, pencere ortalamasıyla (en yüksek tek kaynak = pencerede ortalaması yüksek
    /// olan): bas takasında art arda gelen baslar takas penceresinde toplanıp +3 dB gösterir.
    pub bass: Option<BassOverlap>,
    /// Eşzamanlı bas çakışması ([`simultaneous_bass_overlap`]): bloklarda aynı anda gelen baslar
    /// sayılır, art arda gelenler sayılmaz. Hüküm bundan verilir.
    pub bass_simultaneous: Option<BassOverlap>,
    /// Bas takasında süzgeçten bağımsız düzgünlük kapısı: karışım çıkışının bas bandının en büyük
    /// üçüncü farkı / aynı geçişin eşit güçlü karışımınınki (hedef ≤ 1,5). Yalnızca bas takasında.
    pub bass_smoothness_ratio: Option<f64>,
    pub loudness: Option<LoudnessJump>,
    pub true_peak: TruePeakReport,
    pub click: Option<ClickReport>,
    pub verdict: Verdict,
    /// Ölçümün güvenilirliğini etkileyen uyarılar (ör. payların hizasızlığı); boşsa yok.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Şarkının özeti (dosya adı yok).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSummary {
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_secs: f64,
    pub integrated_lufs: Option<f64>,
    pub analysis_bpm: Option<f64>,
    pub known_beats: bool,
}

/// Örtüşme, oynatıcının saatinde (oturumun başından, saniye).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlapSpan {
    pub start_secs: f64,
    pub end_secs: f64,
    pub length_secs: f64,
    /// "Çalan şarkının" değiştiği an (geçişin ortası).
    pub switch_secs: f64,
}

/// Zaman tabanı denetimi.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeBase {
    /// Taşma korumasının gecikmesi (ms): ses oynatıcının saatinden bu kadar sonra çıkar; iki
    /// şarkıya eşit, vuruş farkını etkilemez.
    pub limiter_latency_ms: f64,
    pub outgoing: SideTimeBase,
    pub incoming: SideTimeBase,
}

/// Bir şarkının zaman tabanı: her biri "beklenen yerden kayma" (ms; pozitif: ses geç).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideTimeBase {
    /// Tek başına çalınış ↔ çözülen örnekler (analizin girdisi), oynatıcının konum hesabıyla
    /// eşlenmiş: dönüştürücünün gecikmesi, sarmanın konumu, taşma korumasının gecikmesi dışında.
    pub playback_vs_decoded: Option<LagMs>,
    /// Aynısı ses zarfıyla (tam dalga doğrultma + 20 ms kutu süzgeci; ikisine aynı süzgeç, kayma
    /// getirmez): perdeden bağımsız. Germede (P6) perde korunduğu için dalga biçimi çözülen
    /// örneklerin hızlandırılmışına benzemez; zamanlamayı bu ölçer.
    pub playback_vs_decoded_envelope: Option<LagMs>,
    /// Geçişteki payı ↔ tek başına çalınışı, oynatıcının konum hesabıyla eşlenmiş: gelen şarkının
    /// başlangıç karesi (`start_frame`), gidenin sonu.
    pub blend_vs_solo: Option<LagMs>,
    /// Çözülen örnekler ↔ kayıpsız kaynak (verildiyse): kodlayıcı ön boşluğu, MP4 elst/iTunSMPB.
    pub decoded_vs_reference: Option<LagMs>,
    /// Analizin vuruşları ↔ bilinen vuruşlar (verildiyse).
    pub analysis_vs_known: Option<BeatBias>,
}

/// Kayma (ms) ve tepedeki ilinti.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LagMs {
    pub ms: f64,
    pub correlation: f64,
}

/// Analizin vuruşlarının bilinen vuruşlara göre sapması (her bilinen vuruşa ±70 ms içindeki
/// en yakın analiz vuruşu).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeatBias {
    pub known: usize,
    pub matched: usize,
    /// İşaretli ortalama (analiz − bilinen) ve en büyük mutlak fark (ms).
    pub mean_ms: f64,
    pub max_abs_ms: f64,
}

/// Örtüşmedeki vuruş farkı: bilinen vuruşlarla (verildiyse) ve analizin vuruşlarıyla.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeatReport {
    pub known: Option<BeatOffsets>,
    pub analysis: Option<BeatOffsets>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TruePeakReport {
    /// Örtüşmede ve bütün çalınan bölümde (dBTP).
    pub overlap_dbtp: Option<f64>,
    pub render_dbtp: Option<f64>,
}

/// Süreksizlik ölçüsü (dBFS): düzgün kazançla açıklanamayan en büyük örnek.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClickReport {
    pub outgoing_residual_dbfs: f64,
    pub incoming_residual_dbfs: f64,
    /// Karışım − (gidenin payı + gelenin payı): doğrusallık (taşma koruması devreye girerse büyür).
    pub linearity_residual_dbfs: f64,
}

/// M2 hedeflerine göre sonuç (ölçülemeyen `None`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub beat_p95: Option<bool>,
    pub bass: Option<bool>,
    pub loudness: Option<bool>,
    pub true_peak: Option<bool>,
    pub click: Option<bool>,
    /// Bas takasında bas bandı düzgünlüğü ([`BASS_SMOOTH_TARGET_RATIO`]).
    pub bass_smooth: Option<bool>,
}

/// Bir şarkının çözülmüş hâli: bilgi, kare sayısı ve `[from, from + kept)` karelerinin tek
/// kanallı kopyası.
struct Decoded {
    info: TrackInfo,
    frames: usize,
    from: usize,
    mono: Vec<Sample>,
}

/// Şarkıyı baştan sona çözer (analizle aynı çözücü); `[from, to)` karelerini tek kanal saklar.
fn decode(path: &Path, from: usize, to: usize) -> Result<Decoded, AudioError> {
    let mut decoder = Decoder::open(path)?;
    let info = decoder.info().clone();
    let channels = info.channels.max(1);
    let mut frames = 0usize;
    let mut kept = Vec::new();
    while let Some(chunk) = decoder.next_chunk()? {
        for frame in chunk.chunks_exact(channels) {
            if (from..to).contains(&frames) {
                kept.push(frame.iter().sum::<f64>() / channels as f64);
            }
            frames += 1;
        }
    }
    Ok(Decoded {
        info,
        frames,
        from,
        mono: kept,
    })
}

impl Decoded {
    /// Şarkının kesirli `frame` karesindeki değer (saklanan bölümün dışı 0).
    fn at(&self, frame: f64) -> Sample {
        sample_at(&self.mono, frame - self.from as f64)
    }
}

/// Sessiz bir kopya: aynı hız ve kanal sayısında `frames` kare sıfır.
fn write_silence(path: &Path, info: &TrackInfo, frames: usize) -> std::io::Result<()> {
    let channels = u16::try_from(info.channels.max(1)).unwrap_or(2);
    write_wav_f32(
        path,
        info.sample_rate,
        channels,
        &vec![0.0; frames * usize::from(channels)],
    )
}

/// Çıkış karesinin (kanallar iç içe) `[from, to)` bölümü; dizinin dışı sıfır.
fn slice(samples: &[Sample], channels: usize, from: i64, to: i64) -> Vec<Sample> {
    let len = (samples.len() / channels) as i64;
    let mut out = Vec::with_capacity(((to - from).max(0) as usize) * channels);
    for frame in from..to {
        if (0..len).contains(&frame) {
            let i = frame as usize * channels;
            out.extend_from_slice(&samples[i..i + channels]);
        } else {
            out.extend(std::iter::repeat_n(0.0, channels));
        }
    }
    out
}

/// İki dalga arasındaki kayma (ms); tek kanal, aygıt hızında.
fn lag_ms(signal: &[Sample], reference: &[Sample], rate: u32) -> Option<LagMs> {
    let max = (MAX_LAG_SECS * f64::from(rate)) as usize;
    lag_frames(signal, reference, max).map(|lag| LagMs {
        ms: lag.frames / f64::from(rate) * 1000.0,
        correlation: lag.correlation,
    })
}

/// Analizin vuruşlarının bilinen vuruşlara göre sapması.
fn beat_bias(analysis: &[f64], known: &[f64]) -> Option<BeatBias> {
    let errors: Vec<f64> = known
        .iter()
        .filter_map(|&k| {
            analysis
                .iter()
                .map(|&a| a - k)
                .filter(|d| d.abs() <= BEAT_TOLERANCE)
                .min_by(|x, y| x.abs().total_cmp(&y.abs()))
        })
        .collect();
    if errors.is_empty() {
        return None;
    }
    Some(BeatBias {
        known: known.len(),
        matched: errors.len(),
        mean_ms: errors.iter().sum::<f64>() / errors.len() as f64 * 1000.0,
        max_abs_ms: errors.iter().fold(0.0f64, |m, e| m.max(e.abs())) * 1000.0,
    })
}

/// İki şarkı arasındaki geçişi ölçer. `work_dir`: sessiz kopyaların yazıldığı geçici klasör.
pub fn measure_transition(
    outgoing: &Side,
    incoming: &Side,
    plan: &TransitionPlan,
    options: &MeasureOptions,
    work_dir: &Path,
) -> Result<TransitionReport, MeasureError> {
    let engine = plan.engine()?;
    let swap = plan.style == TransitionStyle::BassSwap;
    if swap && engine.is_none() {
        return Err(MeasureError::Plan(
            "bas takası yalnızca planlı geçişte (çıkış, giriş ve örtüşme verilerek) ölçülür"
                .to_owned(),
        ));
    }
    if plan.length_secs == 0 || plan.length_secs > MAX_SECONDS {
        return Err(MeasureError::Plan(format!(
            "geçiş 1 ile {MAX_SECONDS} sn arasında olmalı"
        )));
    }
    if !(options.pre_roll_secs >= MIN_ROLL_SECS && options.post_roll_secs >= MIN_ROLL_SECS) {
        return Err(MeasureError::Plan(format!(
            "geçişten önce ve sonra en az {MIN_ROLL_SECS} sn çalınmalı (kısa süreli yükseklik \
             3 sn'lik pencere ister)"
        )));
    }
    let rate = options.device_rate;
    let dev = f64::from(rate);
    // Örtüşmenin süresi (çalma saniyesi): planlı geçişte plandan, düz geçişte ayardan.
    let length = engine.map_or(f64::from(plan.length_secs), |e| e.overlap_secs);
    let speed = engine.map_or(1.0, |e| e.speed);

    // Gidenin uzunluğu; çalma örtüşmeden `pre_roll` önce başlar (oynatıcının sarmasıyla).
    let counted = decode(&outgoing.path, 0, 0)?;
    let a_rate = f64::from(counted.info.sample_rate);
    let a_secs = counted.frames as f64 / a_rate;
    let start_secs = match engine {
        Some(e) => (e.out_at_secs - options.pre_roll_secs).max(0.0),
        None => (a_secs - length - options.pre_roll_secs).max(0.0),
    };
    let limit = match engine {
        Some(e) => (e.out_at_secs - start_secs + e.overlap_secs + options.post_roll_secs) * dev,
        None => (a_secs - start_secs + options.post_roll_secs) * dev,
    }
    .ceil() as usize;
    // `plan_shift`: ilk şarkının dosyasındaki 0, gerçek giden şarkının hangi zamanına denk gelir
    // (payların sessiz kopyası gidenin `start_secs`'inden başlar).
    let request =
        |first: &Path, next: Option<&Path>, first_l, next_l, plan_shift: f64| OfflineRequest {
            first: first.to_path_buf(),
            next: next.map(Path::to_path_buf),
            start_secs: 0.0,
            device_rate: rate,
            crossfade_secs: plan.length_secs,
            normalize: options.normalize,
            first_loudness: first_l,
            next_loudness: next_l,
            max_frames: Some(limit),
            plan: engine.map(|e| EnginePlan {
                out_at_secs: e.out_at_secs - plan_shift,
                ..e
            }),
            first_speed: 1.0,
            tempo: plan.tempo,
        };
    let (la, lb) = (outgoing.loudness, incoming.loudness);
    let from_start = |mut r: OfflineRequest| {
        r.start_secs = start_secs;
        r
    };
    let mix = render_offline_with(
        &from_start(request(&outgoing.path, Some(&incoming.path), la, lb, 0.0)),
        swap,
    )?;
    let channels = mix.channels;
    let a_seg =
        mix.segments.first().cloned().ok_or_else(|| {
            MeasureError::Audio(AudioError::Decode("çalma bölümü yok".to_owned()))
        })?;
    let a = decode(
        &outgoing.path,
        (a_seg.start_frame as usize).saturating_sub(a_rate as usize),
        usize::MAX,
    )?;
    let b_info = Decoder::open(&incoming.path)?.info().clone();
    let b_rate = f64::from(b_info.sample_rate);
    let in_at = engine.map_or(0.0, |e| e.in_at_secs);
    let b_keep =
        (((in_at + (length + options.post_roll_secs) * speed) + 2.0) * b_rate).ceil() as usize;
    let b = decode(&incoming.path, 0, b_keep)?;

    let summary = |d: &Decoded, side: &Side| SongSummary {
        sample_rate: d.info.sample_rate,
        channels: d.info.channels,
        duration_secs: d.frames as f64 / f64::from(d.info.sample_rate.max(1)),
        integrated_lufs: side.loudness.map(|l| l.integrated_lufs),
        analysis_bpm: side.analysis_bpm,
        known_beats: side.known_beats.is_some(),
    };
    let lat = mix.latency_frames as i64;
    let mut report = TransitionReport {
        version: REPORT_VERSION,
        plan: plan.clone(),
        options: options.clone(),
        outgoing: summary(&a, outgoing),
        incoming: summary(&b, incoming),
        blended: mix.blended && mix.segments.len() >= 2,
        contributions_aligned: false,
        overlap: None,
        time_base: TimeBase {
            limiter_latency_ms: lat as f64 / dev * 1000.0,
            outgoing: SideTimeBase::default(),
            incoming: SideTimeBase::default(),
        },
        beats: BeatReport::default(),
        bass: None,
        bass_simultaneous: None,
        bass_smoothness_ratio: None,
        loudness: None,
        true_peak: TruePeakReport {
            overlap_dbtp: None,
            render_dbtp: true_peak_dbtp(&mix.samples, channels, rate),
        },
        click: None,
        verdict: Verdict::default(),
        warnings: Vec::new(),
    };

    // Tek başına çalınışlar ve zaman tabanı (çözülen örneklere göre).
    let a_solo = render_offline_with(
        &from_start(request(&outgoing.path, None, la, None, 0.0)),
        false,
    )?;
    // Gelen tek başına: planlıysa giriş noktasından ve aynı hızla (payı onunla karşılaştırılır).
    let mut b_request = request(&incoming.path, None, lb, None, 0.0);
    b_request.plan = None;
    b_request.start_secs = in_at;
    b_request.first_speed = speed;
    b_request.max_frames = Some(((length + options.post_roll_secs + 1.0) * dev).ceil() as usize);
    let b_solo = render_offline_with(&b_request, false)?;
    report.time_base.outgoing.playback_vs_decoded = playback_vs_decoded(&a_solo, &a);
    report.time_base.incoming.playback_vs_decoded = playback_vs_decoded(&b_solo, &b);
    report.time_base.outgoing.playback_vs_decoded_envelope =
        playback_vs_decoded_envelope(&a_solo, &a);
    report.time_base.incoming.playback_vs_decoded_envelope =
        playback_vs_decoded_envelope(&b_solo, &b);
    for (side, decoded, base) in [
        (outgoing, &a, &mut report.time_base.outgoing),
        (incoming, &b, &mut report.time_base.incoming),
    ] {
        if let Some(reference) = &side.reference {
            base.decoded_vs_reference = decoded_vs_reference(decoded, reference)?;
        }
        if let (Some(analysis), Some(known)) = (&side.analysis_beats, &side.known_beats) {
            base.analysis_vs_known = beat_bias(analysis, known);
        }
    }
    if !report.blended {
        return Ok(report);
    }

    // Payların çalınışı: öteki şarkının yerinde aynı biçimde sessizlik.
    let b_seg = mix.segments[1].clone();
    std::fs::create_dir_all(work_dir)?;
    let silent_a = work_dir.join("sessiz-giden.wav");
    let silent_b = work_dir.join("sessiz-gelen.wav");
    write_silence(
        &silent_a,
        &a.info,
        a.frames.saturating_sub(a_seg.start_frame as usize),
    )?;
    write_silence(&silent_b, &b.info, b.frames.min(b_keep))?;
    let only_a = render_offline_with(
        &from_start(request(&outgoing.path, Some(&silent_b), la, lb, 0.0)),
        swap,
    )?;
    let only_b = render_offline_with(
        &request(&silent_a, Some(&incoming.path), la, lb, start_secs),
        swap,
    )?;
    std::fs::remove_file(&silent_a).ok();
    std::fs::remove_file(&silent_b).ok();
    report.contributions_aligned = contributions_aligned(&mix, &only_a, &only_b);
    if !report.contributions_aligned {
        report.warnings.push(
            "payların çalınışı karışımla aynı yerlere oturmadı: bas çakışması, tık ve doğrusallık \
             ölçülemedi"
                .to_owned(),
        );
    }

    // Örtüşme (oynatıcının saatinde) ve tampondaki yeri (taşma korumasının gecikmesiyle).
    let start = b_seg.output_frame(in_at);
    let end = match engine {
        Some(e) => a_seg.output_frame(e.out_at_secs) + e.overlap_secs * dev,
        None => a_seg.output_frame(a.frames as f64 / a_rate),
    };
    if let Some(e) = engine {
        // Planın uygulandığı doğrulanır: giden şarkıdaki çıkış noktası ile gelendeki giriş
        // noktası aynı çıkış karesine denk gelmeli (aksi halde plan bırakılmış, bekletmeli düz
        // geçiş yapılmış demektir).
        let planned_start = a_seg.output_frame(e.out_at_secs);
        if (planned_start - start).abs() > 2.0 {
            return Err(MeasureError::Plan(format!(
                "plan uygulanmadı: giden {planned_start:.1}. karede, gelen {start:.1}. karede başlıyor"
            )));
        }
    }
    report.overlap = Some(OverlapSpan {
        start_secs: start / dev,
        end_secs: end / dev,
        length_secs: (end - start) / dev,
        switch_secs: b_seg.first_output_frame as f64 / dev,
    });
    let (s_idx, e_idx) = (start.round() as i64 + lat, end.round() as i64 + lat);

    // (1) Vuruş farkı: her şarkının vuruşları oynatıcının konum hesabıyla çıkış zamanına.
    let to_output = |beats: &[f64], seg: &crate::audio::player::offline::OfflineSegment| {
        beats
            .iter()
            .map(|&t| seg.output_frame(t) / dev)
            .collect::<Vec<f64>>()
    };
    let offsets = |x: &Option<Vec<f64>>, y: &Option<Vec<f64>>| match (x, y) {
        (Some(x), Some(y)) => beat_offsets(
            &to_output(x, &a_seg),
            &to_output(y, &b_seg),
            start / dev,
            end / dev,
        ),
        _ => None,
    };
    report.beats = BeatReport {
        known: offsets(&outgoing.known_beats, &incoming.known_beats),
        analysis: offsets(&outgoing.analysis_beats, &incoming.analysis_beats),
    };

    // (2) Bas çakışması: örtüşmenin içindeki pencereler.
    if report.contributions_aligned {
        let window = (BASS_WINDOW_SECS * dev).round() as usize;
        let hop = (BASS_HOP_SECS * dev).round() as usize;
        let power =
            |r: &OfflineRender| band_power(&r.samples, channels, rate, BASS_LOW_HZ, BASS_HIGH_HZ);
        let (p_mix, p_out, p_in) = (power(&mix), power(&only_a), power(&only_b));
        let windows_db = |p: &[f64]| windowed_db(p, window, hop);
        let first_window = (s_idx.max(0) as usize).div_ceil(hop);
        let last_window = (e_idx.max(0) as usize).saturating_sub(window) / hop;
        let shift_time = |w: BassOverlap| BassOverlap {
            worst_at_secs: w.worst_at_secs + (first_window * hop) as f64 / dev - s_idx as f64 / dev,
            ..w
        };
        report.bass = bass_overlap(
            &windows_db(&p_mix),
            &windows_db(&p_out),
            &windows_db(&p_in),
            first_window..last_window + 1,
            BASS_HOP_SECS,
        )
        .map(shift_time);
        let block = (BASS_BLOCK_SECS * dev).round() as usize;
        report.bass_simultaneous = simultaneous_bass_overlap(
            &p_mix,
            &p_out,
            &p_in,
            (window, hop, block),
            first_window..last_window + 1,
            BASS_HOP_SECS,
        )
        .map(shift_time);
    }

    // (2b) Bas takasında süzgeçten bağımsız düzgünlük kapısı: tık ölçüsü süzgeçli referansla
    // karşılaştırdığı için süzgecin kendi süreksizliğini göremez; burada yalnızca çıkışa bakılır.
    if swap {
        let plain = render_offline_with(
            &from_start(request(&outgoing.path, Some(&incoming.path), la, lb, 0.0)),
            false,
        )?;
        let margin = (CLICK_MARGIN_SECS * dev) as i64;
        let window = |r: &OfflineRender| {
            bass_third_difference(
                &slice(&r.samples, channels, s_idx - margin, e_idx + margin),
                channels,
                rate,
            )
        };
        let reference = window(&plain);
        report.bass_smoothness_ratio = (reference > 0.0).then(|| window(&mix) / reference);
    }

    // (3) Kısa süreli ses yüksekliği; (4) gerçek tepe.
    let series = short_term_loudness(&mix.samples, channels, rate);
    report.loudness = loudness_jump(&series, s_idx as f64 / dev, e_idx as f64 / dev);
    report.true_peak.overlap_dbtp =
        true_peak_dbtp(&slice(&mix.samples, channels, s_idx, e_idx), channels, rate);

    // (5) Süreksizlik: her payın kendi tek başına çalınışından düzgün kazançla farkı. Gelenin
    // tek başına çalınışı açılışta 10 ms'lik ses geçişiyle başlar: o bölüm (ve gecikme hattı)
    // sayılmaz; gelenin payı orada zaten ~0'dır.
    if report.contributions_aligned {
        // Bas takasında pay, ham tek başına çalınışın düzgün kazancı olamaz (rafın tepkisi
        // frekansa bağlı): karşılaştırma, tek başına çalınışın aynı bas takasından geçmiş hâli.
        // Süzgeç motorla aynı kod; bu karşılaştırma motorun akıtma, hizalama ve kazanç
        // bağlantısını (atlanan, yinelenen, kaymış örnek) denetler. Rafın kendi sürekliliği
        // `bass_swap` testlerindedir.
        let swapped = |solo: &OfflineRender, window_start: usize, outgoing_side: bool| {
            let mut reference = solo.clone();
            if let Some(mut bass) = BassSwap::new(rate, channels, (length * dev).round() as usize) {
                let from = window_start * channels;
                let to = (from + bass.schedule().len() * channels).min(reference.samples.len());
                if from < to {
                    let block = &mut reference.samples[from..to];
                    if outgoing_side {
                        bass.process_outgoing(block, 0);
                    } else {
                        bass.process_incoming(block, 0);
                    }
                }
            }
            reference
        };
        let swapped_refs = swap.then(|| {
            (
                swapped(&a_solo, s_idx.max(0) as usize, true),
                swapped(&b_solo, lat.max(0) as usize, false),
            )
        });
        let (a_ref, b_ref) = match &swapped_refs {
            Some((a, b)) => (a, b),
            None => (&a_solo, &b_solo),
        };
        let margin = (CLICK_MARGIN_SECS * dev) as i64;
        let w = RESIDUAL_WINDOW_FRAMES as i64;
        let part = |r: &OfflineRender, from, to| slice(&r.samples, channels, from, to);
        let outgoing_residual = smooth_gain_residual(
            &part(&only_a, s_idx - margin, e_idx + margin),
            &part(a_ref, s_idx - margin, e_idx + margin),
            channels,
            RESIDUAL_WINDOW_FRAMES,
        );
        let skip = (FADE_SECONDS * dev).ceil() as i64 + 2 * w;
        let before_b = part(&only_b, s_idx - margin, s_idx);
        let before_residual = smooth_gain_residual(
            &before_b,
            &vec![0.0; before_b.len()],
            channels,
            RESIDUAL_WINDOW_FRAMES,
        );
        // Gelenin tek başına çalınışı karışımdaki gelenle kare kare aynı ızgarada olmalı: karışımda
        // gelen şarkı çıkışın tamsayı bir karesinde (`stream_start`), tamsayı bir şarkı karesinden
        // (`seek_frame`) başlar; tek başına çalınış da aynı şarkı karesinden 0. çıkış karesinde.
        // Ama `start` yalnızca geçiş anındaki (tamsayıya kırpılmış) şarkı karesinden geriye
        // uzatılmış bir kestirimdir; kesir kırpması, varispeedde süreye göre ±1 kareyi aşar ve
        // `start.round()` bir kare yanlış çıkabilir (126 ↔ 124 BPM, 16 sn). Gerçek tamsayı
        // kayma, kestirimin bir yanındaki üç adaydan referansa en iyi uyandır; aday sabit bir
        // kayma olduğundan karışımın ortasındaki atlama ya da yinelenen örnek yine de kalıntı
        // olarak görünür.
        let incoming_residual_at = |shift: i64| {
            smooth_gain_residual(
                &part(&only_b, s_idx + skip, e_idx + margin),
                &part(b_ref, s_idx + skip - shift, e_idx + margin - shift),
                channels,
                RESIDUAL_WINDOW_FRAMES,
            )
        };
        let guess = start.round() as i64;
        let (shift, incoming_residual) = (guess - 1..=guess + 1)
            .map(|shift| (shift, incoming_residual_at(shift)))
            .fold(
                (guess, f64::INFINITY),
                |best, c| if c.1 < best.1 { c } else { best },
            );
        let incoming_residual = incoming_residual.max(before_residual);
        let (m, x, y) = (
            part(&mix, s_idx - margin, e_idx + margin),
            part(&only_a, s_idx - margin, e_idx + margin),
            part(&only_b, s_idx - margin, e_idx + margin),
        );
        let linearity = m
            .iter()
            .zip(&x)
            .zip(&y)
            .fold(0.0f64, |worst, ((m, x), y)| worst.max((m - x - y).abs()));
        report.click = Some(ClickReport {
            outgoing_residual_dbfs: dbfs(outgoing_residual),
            incoming_residual_dbfs: dbfs(incoming_residual),
            linearity_residual_dbfs: dbfs(linearity),
        });

        // Zaman tabanı: payların tek başına çalınışa göre kayması.
        report.time_base.outgoing.blend_vs_solo = lag_ms(
            &mono(&part(&only_a, s_idx, e_idx), channels),
            &mono(&part(a_ref, s_idx, e_idx), channels),
            rate,
        );
        report.time_base.incoming.blend_vs_solo = lag_ms(
            &mono(&part(&only_b, s_idx + skip, e_idx), channels),
            &mono(&part(b_ref, s_idx + skip - shift, e_idx - shift), channels),
            rate,
        );
    }

    report.verdict = verdict_of(&report);
    Ok(report)
}

/// Payların çalınışı karışımla aynı yerlere oturdu mu: çalan şarkının değiştiği çıkış karesi ve
/// gelenin başlangıç karesi aynı, ikisinde de geçiş yapılmış.
fn contributions_aligned(
    mix: &OfflineRender,
    only_a: &OfflineRender,
    only_b: &OfflineRender,
) -> bool {
    let boundary = |r: &OfflineRender| {
        r.segments
            .get(1)
            .map(|s| (s.first_output_frame, s.start_frame))
    };
    boundary(only_a).is_some()
        && boundary(only_a) == boundary(mix)
        && boundary(only_b) == boundary(mix)
        && only_a.blended
        && only_b.blended
}

/// M2 hedeflerine göre sonuç. Bas çakışması, tık ve doğrusallık payların karışımla hizalı
/// çalınmasına dayanır: hizasızsa ölçüm yok sayılır ("ölçülemedi"), eski sayılar hükme girmez.
fn verdict_of(report: &TransitionReport) -> Verdict {
    let aligned = report.contributions_aligned;
    Verdict {
        beat_p95: report
            .beats
            .known
            .as_ref()
            .or(report.beats.analysis.as_ref())
            .map(|b| b.p95_ms <= BEAT_P95_TARGET_MS),
        // Hüküm eşzamanlı ölçüden (art arda gelen baslar çakışma sayılmaz); yoksa pencere ölçüsü.
        bass: report
            .bass_simultaneous
            .as_ref()
            .or(report.bass.as_ref())
            .filter(|_| aligned)
            .map(|b| b.worst_db <= BASS_OVERLAP_TARGET_DB),
        loudness: report
            .loudness
            .as_ref()
            .map(|l| l.max_deviation_lu <= LOUDNESS_JUMP_TARGET_LU),
        true_peak: report
            .true_peak
            .overlap_dbtp
            .map(|p| p <= TRUE_PEAK_TARGET_DBTP),
        bass_smooth: report
            .bass_smoothness_ratio
            .map(|r| r <= BASS_SMOOTH_TARGET_RATIO),
        click: report
            .click
            .as_ref()
            .filter(|_| aligned)
            .map(|c| c.outgoing_residual_dbfs.max(c.incoming_residual_dbfs) <= CLICK_TARGET_DBFS),
    }
}

/// Tek başına çalınışın çözülen örneklere göre kayması: çalınışın `i`. karesi oynatıcının
/// saatinde `i − gecikme`, şarkıda `start_frame + (i − gecikme) · oran` karesidir; o karedeki
/// çözülmüş örnek ara değerle bulunur ve ikisi ilişkilendirilir.
fn playback_vs_decoded(render: &OfflineRender, decoded: &Decoded) -> Option<LagMs> {
    let (played, predicted) = playback_and_prediction(render, decoded)?;
    lag_ms(&played, &predicted, render.sample_rate)
}

/// `playback_vs_decoded`'ın ses zarfıyla olanı (perdeden bağımsız; germeli çalınış için).
fn playback_vs_decoded_envelope(render: &OfflineRender, decoded: &Decoded) -> Option<LagMs> {
    let (played, predicted) = playback_and_prediction(render, decoded)?;
    let width = ((ENVELOPE_SECS * f64::from(render.sample_rate)).round() as usize).max(1);
    lag_ms(
        &envelope(&played, width),
        &envelope(&predicted, width),
        render.sample_rate,
    )
}

/// Ses zarfı: tam dalga doğrultma ve `width` örneklik kutu süzgeci (ortalaması çıkarılmış).
fn envelope(x: &[Sample], width: usize) -> Vec<Sample> {
    let mut out = Vec::with_capacity(x.len());
    let mut sum = 0.0;
    for i in 0..x.len() {
        sum += x[i].abs();
        if i >= width {
            sum -= x[i - width].abs();
        }
        out.push(sum / width as Sample);
    }
    let mean = out.iter().sum::<Sample>() / out.len().max(1) as Sample;
    out.iter_mut().for_each(|v| *v -= mean);
    out
}

/// Tek başına çalınışın penceresi ve oynatıcının konum hesabıyla o pencereye düşen çözülmüş
/// örnekler (tek kanal).
fn playback_and_prediction(
    render: &OfflineRender,
    decoded: &Decoded,
) -> Option<(Vec<Sample>, Vec<Sample>)> {
    let seg = render.segments.first()?;
    let rate = render.sample_rate;
    let dev = f64::from(rate);
    let lat = render.latency_frames;
    let from = lat + (LAG_WINDOW_START_SECS * dev) as usize;
    let to = (from + (LAG_WINDOW_SECS * dev) as usize).min(render.frames());
    if to <= from + 64 {
        return None;
    }
    let played = mono(
        &render.samples[from * render.channels..to * render.channels],
        render.channels,
    );
    let predicted: Vec<Sample> = (from..to)
        .map(|i| decoded.at(seg.start_frame as f64 + (i - lat) as f64 * seg.rate_ratio))
        .collect();
    Some((played, predicted))
}

/// Çözülen örneklerin kayıpsız kaynağa göre kayması (şarkının zaman tabanında; ms).
fn decoded_vs_reference(decoded: &Decoded, reference: &Path) -> Result<Option<LagMs>, AudioError> {
    let rate = f64::from(decoded.info.sample_rate);
    let from = decoded.from + (LAG_WINDOW_START_SECS * rate) as usize;
    let to = (from + (LAG_WINDOW_SECS * rate) as usize).min(decoded.from + decoded.mono.len());
    if to <= from + 64 {
        return Ok(None);
    }
    let ref_rate = f64::from(Decoder::open(reference)?.info().sample_rate);
    let scale = ref_rate / rate;
    let first = ((from as f64 * scale).floor() as usize).saturating_sub(4);
    let last = (to as f64 * scale).ceil() as usize + 4;
    let source = decode(reference, first, last)?;
    let signal: Vec<Sample> = (from..to).map(|n| decoded.at(n as f64)).collect();
    let predicted: Vec<Sample> = (from..to).map(|n| source.at(n as f64 * scale)).collect();
    Ok(lag_ms(&signal, &predicted, decoded.info.sample_rate))
}

#[cfg(test)]
mod tests {
    use super::super::synthetic::pair;
    use super::*;
    use crate::audio::player::offline::OfflineSegment;
    use crate::audio::test_util::temp_path;

    #[test]
    fn zarf_kaymasi_perdeden_bagimsiz_kaymayi_bulur() {
        // Aynı yerlerde başlayan ama farklı perdeli patlamalar: dalga biçimiyle ilinti zayıf,
        // zarfla kayma bulunur. Çalınış 3 ms geç.
        let rate = 48_000u32;
        let dev = f64::from(rate);
        let bursts = |hz: f64, delay: f64| -> Vec<Sample> {
            (0..(2.0 * dev) as usize)
                .map(|i| {
                    let t = i as f64 / dev - delay;
                    let phase = t.rem_euclid(0.5);
                    if t >= 0.0 && phase < 0.1 {
                        (2.0 * std::f64::consts::PI * hz * t).sin() * (-phase * 30.0).exp()
                    } else {
                        0.0
                    }
                })
                .collect()
        };
        let width = (ENVELOPE_SECS * dev).round() as usize;
        let played = bursts(660.0, 0.103);
        let predicted = bursts(440.0, 0.100);
        let lag = lag_ms(
            &envelope(&played, width),
            &envelope(&predicted, width),
            rate,
        )
        .unwrap();
        assert!((lag.ms - 3.0).abs() < 0.2, "zarf kayması {} ms", lag.ms);
        assert!(lag.correlation > 0.9, "ilinti {}", lag.correlation);
        let wave = lag_ms(&played, &predicted, rate).unwrap();
        assert!(
            wave.correlation < 0.5,
            "dalga ilintisi {}",
            wave.correlation
        );
    }

    /// Sentetik çifti yazar; (giden, gelen) yanlarını bilinen vuruşlarla döndürür.
    fn synthetic_sides(seconds: f64) -> (Side, Side, PathBuf) {
        let (a, b) = pair(seconds);
        let dir = temp_path("gecis-olcum").with_extension("");
        std::fs::create_dir_all(&dir).unwrap();
        let (pa, pb) = (dir.join("giden.wav"), dir.join("gelen.wav"));
        a.write_wav(&pa).unwrap();
        b.write_wav(&pb).unwrap();
        let side = |path: PathBuf, beats: Vec<f64>| Side {
            path,
            known_beats: Some(beats),
            ..Side::default()
        };
        (side(pa, a.beat_times()), side(pb, b.beat_times()), dir)
    }

    /// İlintisiz iki kaynakta karışımın gücü payların toplamıdır: kuramsal aşım
    /// `10·log10(1 + küçük/büyük)` (eşit paylarda +3,01 dB, üst sınır). Ölçülen, o penceredeki
    /// payların düzeylerinden hesaplanana `tolerance` dB içinde olmalı (400 ms'lik pencerede
    /// 55 ve 82 Hz'in çapraz terimi ve eğrinin pencere içindeki değişimi kadar sapar) ve 3,01'i
    /// (+0,1) geçmemeli. Gevşek bir aralık yerine kuramın kendisiyle karşılaştırılır.
    fn assert_bass_matches_theory(bass: &BassOverlap, tolerance: f64) {
        let (o, g) = (bass.outgoing_db, bass.incoming_db);
        let theory = 10.0 * (1.0 + 10f64.powf(-(o - g).abs() / 10.0)).log10();
        assert!(
            (bass.worst_db - theory).abs() < tolerance,
            "{bass:?} kuram {theory}"
        );
        assert!(bass.worst_db > 2.0 && bass.worst_db < 3.11, "{bass:?}");
    }

    #[test]
    fn sentetik_ciftte_m2_olcutleri_bilinen_degerlerle() {
        // Giden 6 sn (48 kHz stereo, 120 BPM, ilk vuruş 0,25 sn), gelen 6 sn (44,1 kHz mono,
        // 124 BPM, ilk vuruş 0,1 sn), aygıt 48 kHz, geçiş 2 sn, eşitleme kapalı.
        let (outgoing, incoming, dir) = synthetic_sides(6.0);
        let plan = TransitionPlan {
            length_secs: 2,
            style: TransitionStyle::EqualPower,
            cue_out_secs: None,
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        };
        let options = MeasureOptions {
            normalize: false,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let r = measure_transition(&outgoing, &incoming, &plan, &options, &dir).unwrap();
        assert!(r.blended && r.contributions_aligned);
        // Düz geçiş gidenin son 2 sn'si: örtüşme [4, 6] sn, çalan şarkı 5. saniyede değişir.
        let overlap = r.overlap.clone().unwrap();
        assert!((overlap.start_secs - 4.0).abs() < 1e-4, "{overlap:?}");
        assert!((overlap.end_secs - 6.0).abs() < 1e-9);
        assert!((overlap.switch_secs - 5.0).abs() < 1e-9);

        // (1) Bilinen değer: gidenin vuruşları 4,25; 4,75; 5,25; 5,75 sn. Gelenin vuruşu k,
        // örtüşmenin başından round((0,1 + k·60/124)·44 100)/44 100 sn sonra. En yakın çift
        // (4,25 ↔ 4,1) çapadır, ardışıklar sırayla: fark her vuruşta 60/124 − 0,5 = −16,13 ms
        // değişir (germesiz geçişte kayma doğrusal büyür).
        let incoming_beat = |k: f64| 4.0 + ((0.1 + k * 60.0 / 124.0) * 44_100.0).round() / 44_100.0;
        let expected: Vec<f64> = (0..4)
            .map(|k| (incoming_beat(f64::from(k)) - (4.25 + 0.5 * f64::from(k))) * 1000.0)
            .collect();
        let beats = r.beats.known.clone().unwrap();
        assert_eq!(beats.pairs, 4);
        let worst = expected.iter().fold(0.0f64, |m, d| m.max(d.abs()));
        assert!(
            (beats.max_ms - worst).abs() < 1.0,
            "{beats:?} != {expected:?}"
        );
        assert!((beats.p95_ms - worst).abs() < 1.0);
        assert!((beats.first_ms - expected[0]).abs() < 1.0);
        assert!((beats.last_ms - expected[3]).abs() < 1.0);
        assert!((beats.drift_ms_per_beat - (60_000.0 / 124.0 - 500.0)).abs() < 0.1);
        assert_eq!(r.verdict.beat_p95, Some(false), "düz geçiş vuruşu tutmaz");

        // Zaman tabanı: dönüştürücü, sarma ve gelen şarkının başlangıç karesi kaymasız.
        for base in [&r.time_base.outgoing, &r.time_base.incoming] {
            let played = base.playback_vs_decoded.unwrap();
            assert!(
                played.ms.abs() < 0.02 && played.correlation > 0.99,
                "{base:?}"
            );
            // Pay geçiş eğrisiyle kısıldığı için ilinti 1'in altında (biçim aynı, kazanç değişiyor).
            let blend = base.blend_vs_solo.unwrap();
            assert!(blend.ms.abs() < 0.02 && blend.correlation > 0.8, "{base:?}");
        }
        assert!((r.time_base.limiter_latency_ms - 1.5).abs() < 1e-9);

        // (2) İlintisiz, eşit güçte iki bas: eşit güçlü geçişte karışım +3 dB'ye kadar çakışır
        // (bas takası olmadan M2'nin +1 dB'si tutmaz).
        let bass = r.bass.clone().unwrap();
        assert_bass_matches_theory(&bass, 0.6);
        assert_eq!(r.verdict.bass, Some(false));
        // (3) İki şarkı aynı düzeyde, eşit güç: sıçrama 1 LU'nun altında.
        let loudness = r.loudness.clone().unwrap();
        assert!(loudness.max_deviation_lu < 1.0, "{loudness:?}");
        assert!((loudness.before_lufs - loudness.after_lufs).abs() < 1.5);
        // (4) Tepe: kaynaklar 0,46'nın altında, toplam taşma korumasına ulaşmaz.
        let peak = r.true_peak.overlap_dbtp.unwrap();
        assert!(peak <= -1.0 && peak > -10.0, "{peak}");
        // (5) Tık yok; karıştırma doğrusal.
        let click = r.click.clone().unwrap();
        assert!(
            click.outgoing_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert!(
            click.incoming_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert!(click.linearity_residual_dbfs < -200.0, "{click:?}");
        assert_eq!(r.verdict.click, Some(true));
        assert!(r.warnings.is_empty());

        // Payları hizasız bir ölçümde bas, tık ve doğrusallık hükmü ölçülemedi olur; öteki
        // hükümler değişmez.
        let mut unaligned = r.clone();
        unaligned.contributions_aligned = false;
        let verdict = verdict_of(&unaligned);
        assert_eq!((verdict.bass, verdict.click), (None, None));
        assert_eq!(verdict.beat_p95, r.verdict.beat_p95);
        assert_eq!(verdict.loudness, r.verdict.loudness);
        assert_eq!(verdict.true_peak, r.verdict.true_peak);
        assert_eq!(verdict_of(&r), r.verdict);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Sentetik çift, verilen tempolarla (giden, gelen).
    fn synthetic_sides_bpm(seconds: f64, out_bpm: f64, in_bpm: f64) -> (Side, Side, PathBuf) {
        let (mut a, mut b) = pair(seconds);
        a.bpm = out_bpm;
        b.bpm = in_bpm;
        let dir = temp_path("gecis-planli").with_extension("");
        std::fs::create_dir_all(&dir).unwrap();
        let (pa, pb) = (dir.join("giden.wav"), dir.join("gelen.wav"));
        a.write_wav(&pa).unwrap();
        b.write_wav(&pb).unwrap();
        let side = |path: PathBuf, beats: Vec<f64>| Side {
            path,
            known_beats: Some(beats),
            ..Side::default()
        };
        (side(pa, a.beat_times()), side(pb, b.beat_times()), dir)
    }

    fn planned(out_at: f64, in_at: f64, overlap: f64, speed: f64) -> TransitionPlan {
        TransitionPlan {
            length_secs: 10,
            style: TransitionStyle::EqualPower,
            cue_out_secs: Some(out_at),
            cue_in_secs: Some(in_at),
            overlap_secs: Some(overlap),
            varispeed: Some(speed),
            tempo: TempoMatch::Varispeed,
            reason: None,
        }
    }

    /// Planlı geçişte M2: vuruş farkı %95 ≤ 10 ms, giriş/çıkış planın zamanında, tık yok,
    /// ses yüksekliği sıçraması ≤ 1 LU. Dönen rapor ek denetimler için.
    fn assert_planned_m2(
        out_bpm: f64,
        in_bpm: f64,
        plan: &TransitionPlan,
        seconds: f64,
        max_lu: f64,
    ) -> TransitionReport {
        let (mut outgoing, mut incoming, dir) = synthetic_sides_bpm(seconds, out_bpm, in_bpm);
        // Eşitleme açık (programdaki gibi): şarkıların ölçülen ses yüksekliği hedefe çekilir.
        for side in [&mut outgoing, &mut incoming] {
            side.loudness = analyze_song(&side.path, None).unwrap().loudness;
            assert!(side.loudness.is_some());
        }
        let options = MeasureOptions {
            normalize: true,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let r = measure_transition(&outgoing, &incoming, plan, &options, &dir).unwrap();
        std::fs::remove_dir_all(dir).ok();
        let overlap_secs = plan.overlap_secs.unwrap();
        assert!(r.blended && r.contributions_aligned, "{r:?}");
        // Giriş/çıkış: örtüşme, gidenin çıkış noktasında başlar ve planın süresi kadar sürer;
        // gelen şarkı giriş noktasından girer (ölçüm, ikisi aynı karede değilse zaten reddeder).
        let overlap = r.overlap.clone().unwrap();
        assert!(
            (overlap.length_secs - overlap_secs).abs() < 1e-3,
            "{overlap:?}"
        );
        assert!((overlap.switch_secs - overlap.start_secs - overlap_secs / 2.0).abs() < 1e-3);
        // Vuruş farkı: bilinen vuruşlarla.
        let beats = r.beats.known.clone().unwrap();
        assert!(beats.pairs >= 8, "{beats:?}");
        assert!(beats.p95_ms <= BEAT_P95_TARGET_MS, "{beats:?}");
        assert_eq!(r.verdict.beat_p95, Some(true));
        // Tık yok, ses yüksekliği sıçraması sınırda, tepe güvenli.
        let click = r.click.clone().unwrap();
        assert!(
            click.outgoing_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert!(
            click.incoming_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert_eq!(r.verdict.click, Some(true));
        let loudness = r.loudness.clone().unwrap();
        // Hizalı vuruşta iki sentetik şarkının davulu (aynı sentez) aynı anda gelir ve eş fazlı
        // toplanır; kısa süreli yükseklik hedefin biraz üstüne çıkabilir (bkz. OLCUM-PROTOKOLU,
        // planlı geçiş). Burada sınır `max_lu`.
        assert!(loudness.max_deviation_lu <= max_lu, "{loudness:?}");
        // Eş fazlı davullar taşma korumasını devreye sokar; sınırlayıcı −1 dBTP'ye 0,05 dB payla
        // oturur (ölçüm: −0,992; bkz. OLCUM-PROTOKOLU).
        let peak = r.true_peak.overlap_dbtp.unwrap();
        assert!(peak <= TRUE_PEAK_TARGET_DBTP + 0.05, "{:?}", r.true_peak);
        // Zaman tabanı: çalma ↔ çözücü farkı yok (varispeed'de de).
        for base in [&r.time_base.outgoing, &r.time_base.incoming] {
            let played = base.playback_vs_decoded.unwrap();
            assert!(
                played.ms.abs() < 0.05 && played.correlation > 0.9,
                "{base:?}"
            );
        }
        r
    }

    #[test]
    fn planli_gecis_ayni_tempoda_vurusu_hizalar() {
        // 120 ↔ 120 BPM: çıkış 20,25 sn (giden vuruşu), giriş 10,1 sn (gelen vuruşu), 8 sn örtüşme.
        assert_planned_m2(
            120.0,
            120.0,
            &planned(20.25, 10.1, 8.0, 1.0),
            40.0,
            LOUDNESS_JUMP_TARGET_LU,
        );
    }

    #[test]
    fn planli_gecis_varispeedle_farkli_tempoyu_hizalar() {
        // 124 ↔ 126 BPM: gelen 124/126 hızla çalınır. Giriş, gelenin 20. vuruşu (0,1 + 20·60/126).
        let speed = 124.0 / 126.0;
        let in_at = 0.1 + 20.0 * 60.0 / 126.0;
        let out_at = 0.25 + 40.0 * 60.0 / 124.0;
        assert_planned_m2(
            124.0,
            126.0,
            &planned(out_at, in_at, 12.0, speed),
            60.0,
            1.1,
        );
        // Aynı çift varispeedsiz kayar (hız eşitlemenin gerçekten çalıştığının kanıtı).
        let (outgoing, incoming, dir) = synthetic_sides_bpm(60.0, 124.0, 126.0);
        let options = MeasureOptions {
            normalize: false,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let r = measure_transition(
            &outgoing,
            &incoming,
            &planned(out_at, in_at, 12.0, 1.0),
            &options,
            &dir,
        )
        .unwrap();
        std::fs::remove_dir_all(dir).ok();
        assert_eq!(r.verdict.beat_p95, Some(false));
    }

    /// Giden, gelen ve çalışma klasörü.
    type Leveled = (Side, Side, PathBuf);

    /// Sentetik şarkı çifti ve ölçülen ses yükseklikleri: eşitleme açık (programdaki gibi).
    /// Aynı çiftin birkaç ölçümü (stil, örtüşme) bir kez üretilen çifti paylaşır (üretim
    /// belirlenimci; ölçüm dosyaları değiştirmez).
    fn leveled_sides(seconds: f64, out_bpm: f64, in_bpm: f64) -> Leveled {
        let (mut outgoing, mut incoming, dir) = synthetic_sides_bpm(seconds, out_bpm, in_bpm);
        for side in [&mut outgoing, &mut incoming] {
            side.loudness = analyze_song(&side.path, None).unwrap().loudness;
        }
        (outgoing, incoming, dir)
    }

    /// Planlı geçiş (12 sn örtüşme) verilen stille ölçülür: (giden BPM, gelen BPM, giden
    /// çıkış vuruşu, gelen giriş vuruşu). `sides`: `leveled_sides(60.0, …)`.
    fn measure_bass_style(
        (out_bpm, in_bpm): (f64, f64),
        style: TransitionStyle,
        (outgoing, incoming, dir): &Leveled,
    ) -> TransitionReport {
        let speed = out_bpm / in_bpm;
        let in_at = 0.1 + 20.0 * 60.0 / in_bpm;
        let out_at = 0.25 + 40.0 * 60.0 / out_bpm;
        let mut plan = planned(out_at, in_at, 12.0, speed);
        plan.style = style;
        let options = MeasureOptions {
            normalize: true,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let r = measure_transition(outgoing, incoming, &plan, &options, dir).unwrap();
        assert!(r.blended && r.contributions_aligned, "{r:?}");
        r
    }

    /// Bas takası (P5): önce (eşit güçlü) bas çakışır; sonra çakışmaz, tık yok, yükseklik
    /// sıçraması ≤ 1 LU, tepe ≤ −1 dBTP, vuruş farkı bozulmaz. Sayılar OLCUM-PROTOKOLU §4.5.
    #[test]
    fn bas_takasi_planli_gecisin_bas_cakismasini_giderir() {
        for pair in [(124.0, 126.0), (126.0, 124.0), (120.0, 120.0)] {
            let sides = leveled_sides(60.0, pair.0, pair.1);
            let before = measure_bass_style(pair, TransitionStyle::EqualPower, &sides);
            let after = measure_bass_style(pair, TransitionStyle::BassSwap, &sides);
            std::fs::remove_dir_all(&sides.2).ok();
            let (b, a) = (
                before.bass_simultaneous.clone().unwrap(),
                after.bass_simultaneous.clone().unwrap(),
            );
            let (lb, la) = (
                before.loudness.clone().unwrap(),
                after.loudness.clone().unwrap(),
            );
            let (cb, ca) = (before.click.clone().unwrap(), after.click.clone().unwrap());
            eprintln!(
                "{pair:?}: bas {:.2} → {:.2} dB | pencere ölçüsü {:.2} → {:.2} dB | \
                 yükseklik {:.3} → {:.3} LU | tepe {:?} → {:?} dBTP | tık {:.1}/{:.1} → {:.1}/{:.1} \
                 dBFS | vuruş p95 {:.4} → {:.4} ms",
                b.worst_db,
                a.worst_db,
                before.bass.as_ref().unwrap().worst_db,
                after.bass.as_ref().unwrap().worst_db,
                lb.max_deviation_lu,
                la.max_deviation_lu,
                before.true_peak.overlap_dbtp,
                after.true_peak.overlap_dbtp,
                cb.outgoing_residual_dbfs,
                cb.incoming_residual_dbfs,
                ca.outgoing_residual_dbfs,
                ca.incoming_residual_dbfs,
                before.beats.known.as_ref().unwrap().p95_ms,
                after.beats.known.as_ref().unwrap().p95_ms,
            );
            // Önce: eşit güçlü geçişte bas aynı anda iki kaynaktan gelir.
            assert!(b.worst_db > 2.0, "{pair:?}: {b:?}");
            assert_eq!(before.verdict.bass, Some(false), "{pair:?}");
            // Sonra: toplam ≤ en yüksek tek kaynak + 1 dB.
            assert!(a.worst_db <= BASS_OVERLAP_TARGET_DB, "{pair:?}: {a:?}");
            assert_eq!(after.verdict.bass, Some(true), "{pair:?}");
            // Tık yok (bas takasından geçmiş tek başına çalınışa göre), doğrusallık korunur.
            assert!(
                ca.outgoing_residual_dbfs <= CLICK_TARGET_DBFS,
                "{pair:?}: {ca:?}"
            );
            assert!(
                ca.incoming_residual_dbfs <= CLICK_TARGET_DBFS,
                "{pair:?}: {ca:?}"
            );
            assert!(ca.linearity_residual_dbfs < -200.0, "{pair:?}: {ca:?}");
            assert_eq!(after.verdict.click, Some(true), "{pair:?}");
            // Ses yüksekliği sıçraması ≤ 1 LU ve eşit güçlü karışımdan kötü değil; tepe güvenli
            // (eş fazlı davullar artık çakışmadığı için eşit güçlü karışımdan düşük).
            assert!(
                la.max_deviation_lu <= LOUDNESS_JUMP_TARGET_LU,
                "{pair:?}: {la:?}"
            );
            assert!(
                la.max_deviation_lu <= lb.max_deviation_lu + 0.05,
                "{pair:?}"
            );
            let peak = after.true_peak.overlap_dbtp.unwrap();
            assert!(peak <= TRUE_PEAK_TARGET_DBTP, "{pair:?}: {peak}");
            assert!(
                peak <= before.true_peak.overlap_dbtp.unwrap() + 1e-9,
                "{pair:?}"
            );
            // Vuruş farkı bozulmaz (bas takası zamanı oynatmaz): %95 ≤ 10 ms, öncekiyle aynı.
            let (pb, pa) = (
                before.beats.known.clone().unwrap(),
                after.beats.known.clone().unwrap(),
            );
            assert!(pa.p95_ms <= BEAT_P95_TARGET_MS, "{pair:?}: {pa:?}");
            assert!((pa.p95_ms - pb.p95_ms).abs() < 1e-9, "{pair:?}");
            // Süzgeçten bağımsız düzgünlük kapısı: çıkışın bas bandı eşit güçlü karışımdan
            // daha sıçramalı değil.
            let ratio = after.bass_smoothness_ratio.unwrap();
            eprintln!("{pair:?}: bas düzgünlüğü (üçüncü fark oranı) {ratio:.3}");
            assert!(ratio <= BASS_SMOOTH_TARGET_RATIO, "{pair:?}: {ratio}");
            assert_eq!(after.verdict.bass_smooth, Some(true), "{pair:?}");
            assert!(before.bass_smoothness_ratio.is_none());
            for base in [&after.time_base.outgoing, &after.time_base.incoming] {
                assert!(
                    base.blend_vs_solo.unwrap().ms.abs() < 0.05,
                    "{pair:?}: {base:?}"
                );
            }
        }
    }

    /// Düzgünlük kapısının dişi: aynı bas sinyali, rampalı takas ve rampasız (anlık) kazanç
    /// sıçraması. Kapı (`bass_third_difference`, rampasız / rampalı) sıçramayı yakalar.
    #[test]
    fn bas_duzgunluk_kapisi_rampasiz_sicramayi_yakalar() {
        use super::super::bass_swap::{Role, Schedule, Shelves};
        let rate = 48_000u32;
        let len = 4 * rate as usize;
        let schedule = Schedule::new(rate, len).unwrap();
        let x: Vec<Sample> = (0..len)
            .map(|n| {
                let t = n as f64 / f64::from(rate);
                0.3 * (2.0 * std::f64::consts::PI * 55.0 * t).sin()
                    + 0.2 * (2.0 * std::f64::consts::PI * 90.0 * t).sin()
            })
            .collect();
        let run = |instant: bool| {
            let mut y = x.clone();
            let mut shelves = Shelves::new(rate, 1);
            let swap = schedule.swap_frame();
            let (low, high) = (
                schedule.gain_db(Role::Outgoing, 0),
                schedule.gain_db(Role::Outgoing, len - 1),
            );
            shelves.process(&mut y, 0, |i| {
                if instant {
                    if i < swap {
                        low
                    } else {
                        high
                    }
                } else {
                    schedule.gain_db(Role::Outgoing, i)
                }
            });
            bass_third_difference(&y, 1, rate)
        };
        let reference = bass_third_difference(&x, 1, rate);
        let (ramp, instant) = (run(false) / reference, run(true) / reference);
        eprintln!("rampalı {ramp:.2}, anlık sıçrama {instant:.1} (giriş = 1)");
        assert!(ramp <= BASS_SMOOTH_TARGET_RATIO, "{ramp}");
        assert!(instant > 5.0 * BASS_SMOOTH_TARGET_RATIO, "{instant}");
    }

    #[test]
    fn bas_takasi_yalniz_planli_gecisi_olcer() {
        let (outgoing, incoming, dir) = synthetic_sides(6.0);
        let plan = TransitionPlan {
            length_secs: 2,
            style: TransitionStyle::BassSwap,
            cue_out_secs: None,
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        };
        let options = MeasureOptions {
            normalize: false,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let err = measure_transition(&outgoing, &incoming, &plan, &options, &dir).unwrap_err();
        std::fs::remove_dir_all(dir).ok();
        assert!(matches!(err, MeasureError::Plan(_)), "{err}");
    }

    #[test]
    fn planli_gecis_hizlandirilan_gelen_sarkiyi_da_hizalar() {
        // 126 ↔ 124 BPM: gelen 126/124 (> 1) hızla çalınır; giriş gelenin 20. vuruşu (0,1 + 20·60/124).
        let speed = 126.0 / 124.0;
        let in_at = 0.1 + 20.0 * 60.0 / 124.0;
        let out_at = 0.25 + 40.0 * 60.0 / 126.0;
        assert_planned_m2(
            126.0,
            124.0,
            &planned(out_at, in_at, 12.0, speed),
            60.0,
            1.1,
        );
    }

    #[test]
    fn paylarin_hizasi_sinir_karelerine_bakar() {
        let segment = |first_output_frame, start_frame| OfflineSegment {
            path: PathBuf::new(),
            sample_rate: 48_000,
            first_output_frame,
            start_frame,
            rate_ratio: 1.0,
        };
        let render = |second: Option<OfflineSegment>, blended| OfflineRender {
            sample_rate: 48_000,
            channels: 2,
            samples: Vec::new(),
            latency_frames: 72,
            segments: std::iter::once(segment(0, 0)).chain(second).collect(),
            blended,
        };
        let mix = render(Some(segment(240_000, 0)), true);
        let same = render(Some(segment(240_000, 0)), true);
        assert!(contributions_aligned(&mix, &same, &same));
        // Çalan şarkının değiştiği kare bir kare kaymış, gelenin başlangıcı farklı, geçiş
        // yapılmamış ya da sıradaki şarkı hiç yok: hizasız.
        let moved = render(Some(segment(240_001, 0)), true);
        assert!(!contributions_aligned(&mix, &moved, &same));
        assert!(!contributions_aligned(&mix, &same, &moved));
        let started = render(Some(segment(240_000, 5)), true);
        assert!(!contributions_aligned(&mix, &same, &started));
        let unblended = render(Some(segment(240_000, 0)), false);
        assert!(!contributions_aligned(&mix, &unblended, &same));
        let alone = render(None, false);
        assert!(!contributions_aligned(&alone, &alone, &alone));
    }

    #[test]
    fn esitleme_acikken_olcum_ayni_sonucu_verir() {
        // Eşitleme açık (programın varsayılanı): her şarkıya kendi ölçülmüş yüksekliğine göre
        // kazanç uygulanır; karıştırma yine doğrusal, pay zaman tabanı kaymasız, tık yok.
        let (mut outgoing, mut incoming, dir) = synthetic_sides(6.0);
        for side in [&mut outgoing, &mut incoming] {
            side.loudness = analyze_song(&side.path, None).unwrap().loudness;
            assert!(side.loudness.is_some());
        }
        let plan = TransitionPlan {
            length_secs: 2,
            style: TransitionStyle::EqualPower,
            cue_out_secs: None,
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        };
        let options = MeasureOptions {
            normalize: true,
            post_roll_secs: 3.5,
            ..MeasureOptions::default()
        };
        let r = measure_transition(&outgoing, &incoming, &plan, &options, &dir).unwrap();
        assert!(r.blended && r.contributions_aligned, "{:?}", r.warnings);
        let click = r.click.clone().unwrap();
        assert!(
            click.outgoing_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert!(
            click.incoming_residual_dbfs <= CLICK_TARGET_DBFS,
            "{click:?}"
        );
        assert!(click.linearity_residual_dbfs < -200.0, "{click:?}");
        assert_eq!(r.verdict.click, Some(true));
        for base in [&r.time_base.outgoing, &r.time_base.incoming] {
            assert!(base.blend_vs_solo.unwrap().ms.abs() < 0.02, "{base:?}");
            assert!(
                base.playback_vs_decoded.unwrap().ms.abs() < 0.02,
                "{base:?}"
            );
        }
        // Eşitleme açık: iki şarkı da hedef düzeye (−14 LUFS) çekilir, sıçrama küçük.
        let loudness = r.loudness.clone().unwrap();
        assert!(loudness.max_deviation_lu < 1.0, "{loudness:?}");
        assert!((loudness.before_lufs + 14.0).abs() < 0.3, "{loudness:?}");
        assert!((loudness.after_lufs + 14.0).abs() < 0.3, "{loudness:?}");
        assert_bass_matches_theory(&r.bass.clone().unwrap(), 0.6);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn yuruyus_suresi_cok_kisaysa_olcum_reddedilir() {
        let side = Side::default();
        let plan = TransitionPlan {
            length_secs: 2,
            style: TransitionStyle::EqualPower,
            cue_out_secs: None,
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        };
        let dir = std::env::temp_dir();
        for (pre, post) in [(1.0, 5.0), (5.0, 1.0), (3.4, 5.0), (5.0, f64::NAN)] {
            let options = MeasureOptions {
                pre_roll_secs: pre,
                post_roll_secs: post,
                ..MeasureOptions::default()
            };
            assert!(
                matches!(
                    measure_transition(&side, &side, &plan, &options, &dir),
                    Err(MeasureError::Plan(_))
                ),
                "{pre} {post}"
            );
        }
    }

    #[test]
    fn plan_motorun_yapamadigini_istemez() {
        let side = Side::default();
        let options = MeasureOptions::default();
        let dir = std::env::temp_dir();
        let mut plan = TransitionPlan {
            length_secs: 2,
            style: TransitionStyle::EqualPower,
            cue_out_secs: Some(30.0),
            cue_in_secs: None,
            overlap_secs: None,
            varispeed: None,
            tempo: TempoMatch::Varispeed,
            reason: None,
        };
        let refused = |plan: &TransitionPlan| {
            matches!(
                measure_transition(&side, &side, plan, &options, &dir),
                Err(MeasureError::Plan(_))
            )
        };
        assert!(refused(&plan));
        plan.cue_out_secs = None;
        plan.length_secs = 0;
        assert!(refused(&plan));
        plan.length_secs = 11;
        assert!(refused(&plan));
        // Plan JSON'dan okunur; eksik alanlar varsayılan.
        let parsed: TransitionPlan = serde_json::from_str(r#"{"lengthSecs": 10}"#).unwrap();
        assert_eq!(parsed.length_secs, 10);
        assert_eq!(parsed.style, TransitionStyle::EqualPower);
        assert!(parsed.cue_in_secs.is_none());
    }

    #[test]
    fn analizin_vuruslari_bilinenlere_gore_sapma() {
        let known = [1.0, 2.0, 3.0, 4.0];
        let analysis = [1.01, 1.98, 3.5, 4.004];
        let bias = beat_bias(&analysis, &known).unwrap();
        assert_eq!((bias.known, bias.matched), (4, 3));
        assert!((bias.mean_ms - (10.0 - 20.0 + 4.0) / 3.0).abs() < 1e-9);
        assert!((bias.max_abs_ms - 20.0).abs() < 1e-9);
        assert!(beat_bias(&[], &known).is_none());
    }

    #[test]
    fn planli_gecis_olcumu_orutusme_suresinden_bagimsiz() {
        // Varispeedde gelenin payı, tek başına çalınışıyla her örtüşme süresinde karşılaştırılabilir
        // olmalı. Eskiden `start`, geçiş anındaki (tamsayıya kırpılmış) şarkı karesinden
        // geriye uzatılıyordu; kesir kırpması süreye göre ±1 kareyi aşıp referansı bir kare
        // kaydırıyordu (126 ↔ 124 BPM, 16 ve 24 sn: tık −27,6 dBFS).
        let cases = [
            (126.0, 124.0, 8.0),
            (126.0, 124.0, 16.0),
            (126.0, 124.0, 24.0),
            (124.0, 126.0, 16.0),
            (124.0, 126.0, 20.0),
        ];
        // İki tempo çifti, beş örtüşme: her çift bir kez üretilir ve ölçülür.
        let mut sides: Vec<((f64, f64), Leveled)> = Vec::new();
        for (out_bpm, in_bpm, overlap) in cases {
            let in_at = 0.1 + 20.0 * 60.0 / in_bpm;
            let out_at = 0.25 + 40.0 * 60.0 / out_bpm;
            if !sides.iter().any(|(bpm, _)| *bpm == (out_bpm, in_bpm)) {
                sides.push(((out_bpm, in_bpm), leveled_sides(52.0, out_bpm, in_bpm)));
            }
            let (_, (outgoing, incoming, dir)) = sides
                .iter()
                .find(|(bpm, _)| *bpm == (out_bpm, in_bpm))
                .unwrap();
            let plan = planned(out_at, in_at, overlap, out_bpm / in_bpm);
            let options = MeasureOptions {
                normalize: true,
                post_roll_secs: 3.5,
                ..MeasureOptions::default()
            };
            let r = measure_transition(outgoing, incoming, &plan, &options, dir).unwrap();
            let label = format!("{out_bpm} ↔ {in_bpm} BPM, {overlap} sn");
            assert!(r.blended && r.contributions_aligned, "{label}: {r:?}");
            let click = r.click.clone().unwrap();
            eprintln!(
                "{label}: gelen {:.1}, giden {:.1} dBFS",
                click.incoming_residual_dbfs, click.outgoing_residual_dbfs
            );
            assert!(
                click.outgoing_residual_dbfs <= CLICK_TARGET_DBFS
                    && click.incoming_residual_dbfs <= CLICK_TARGET_DBFS,
                "{label}: {click:?}"
            );
            assert_eq!(r.verdict.click, Some(true), "{label}");
            let lag = r.time_base.incoming.blend_vs_solo.unwrap();
            assert!(lag.ms.abs() < 0.05, "{label}: {lag:?}");
        }
        for (_, (_, _, dir)) in sides {
            std::fs::remove_dir_all(dir).ok();
        }
    }
}
