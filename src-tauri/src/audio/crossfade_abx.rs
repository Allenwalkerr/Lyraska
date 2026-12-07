//! Kör geçiş testi (M4a, `docs/dj/YOL-HARITASI-TASLAK.md` §3.10): aynı şarkı çiftinin iki geçişi,
//! hangisinin hangisi olduğu bilinmeden dinlenir ve biri tercih edilir. Beş karşılaştırma türü
//! vardır ([`ComparisonKind`]); ilk ikisinde akıllı çizim aynıdır:
//!
//! - **Akıllı** çizim: oynatıcının yaptığı planlı geçiş (P4b planı, vuruş ve cümle hizası,
//!   varispeed) ve bas takası (P5, oynatıcının varsayılanı).
//! - Karşısında **düz** çizim (`SmartVsFlat`): aynı yerde 5 sn'lik eşit güçlü geçiş, hız eşitleme
//!   ve hizalama yok. Geçişin ortası akıllınınkiyle aynı şarkı anlarına denk gelir: gidenin aynı
//!   bölümü, gelenin aynı bölümü, aynı uzunluk; yalnızca karışım yöntemi farklıdır (şarkı sonunda
//!   ayrı bir yerde yapılsaydı kulak farklı müzik bölümlerini karşılaştırırdı).
//! - Ya da **bas takasısız planlı** çizim (`BassSwapVsNoSwap`): aynı plan, eşit güçlü karışım; P5'in
//!   öldürme ölçütü (20 çiftte < 12 ise bas takası varsayılan olmaz) bununla sınanır.
//! - Çıkış efekti (P7, `SweepVsPlain`, `EchoVsPlain`): akıllı çizim aynı plan ve bas takasıyla, ama
//!   giden şarkı süzgeç süpürmesiyle ya da yankılı çıkışla çekilir ([`OutroEffect`]); karşısı efektsiz.
//!   Efekt oynatıcıda varsayılan kapalıdır; sahibinin bu türlerdeki tercihine göre konur.
//! - Zaman germe (P6, `StretchVsVarispeed`): aynı plan ve bas takası; akıllı çizimde gelen şarkının hızı
//!   germeyle (perde aynı), karşısında varispeed'le (perde kayar). Zaman eşlemesi ikisinde aynıdır
//!   ([`TempoMatch`]). Hız 1 olan çiftte iki çizim aynı olurdu: o çift bu türde hazırlanmaz.
//!
//! İkisi de oynatıcının gerçek yolundan aygıtsız çalınır ([`render_offline_with`]: çözme,
//! dönüştürücü, karışım, eşitleme, taşma koruması); dinletilen, programın çalacağının aynısıdır.
//! Her çizim geçişinin ortasına (çalan şarkının değiştiği ana) göre ortalanır ve ikisi aynı
//! uzunlukta kesilir: akıllı geçişin örtüşmesi + iki yanda [`ROLL_SECS`].
//!
//! ABX'ten (`abx.rs`, ayırt etme testi: X hangisi?) yalnızca işlemsiz çalıcı ([`Playback`]) ve
//! ses yüksekliği ölçümü alınır; iki dosyayı hizalama ve "farklı kayıtlar reddedilir" denetimi
//! tercih testine uymaz (iki çizim zaten aynı çalma zamanında, ama farklı karışımdır),
//! kullanılmaz. Çalıcı paylaşımlı modda, ekolayzer ve kulaklık düzeltmesi atlanır (bit-perfect
//! ayarı bu testi etkilemez, ABX gibi).
//!
//! **Ses yüksekliği (karar).** ABX'in eşitlemesi ([`abx::equalize`]: bütün bölümün LUFS'u, tek
//! kazanç) burada kullanılmaz. İki çizimin geçişten önceki ve sonraki bölümleri örnek örnek
//! aynıdır (aynı şarkı, aynı yer); bütün bölüme göre kazanç verilseydi özdeş giriş bölümü de iki
//! çizimde farklı düzeyde çalardı ve dinleyici geçişi duymadan "hangisi" olduğunu girişin
//! düzeyinden anlardı. Kazanca da gerek yoktur: iki çizim oynatıcının eşitlemesinden
//! (normalize, −14 LUFS) aynı şarkı kazançlarıyla geçer; aradaki tek düzey farkı karışım
//! yönteminin kendisidir ve programda da böyle duyulur. Bu fark, iki çizimin farklı olduğu
//! bölümde (ilk farklı kareden son farklı kareye) ölçülür ve kayda yazılır
//! (`PairRecord::level_diff_db`); [`results::LEVEL_CUE_DB`]'yi (0,5 dB) aşan çift dinletilir ama
//! "düzey ipucu" sayılır, özet bunları ayrıca sayar (atlansaydı, örtüşmede düzeyi değiştiren
//! yöntem sistematik olarak testten düşerdi). Hangi çizimin "1", hangisinin "2" olduğu tohumdan ([`label_for_seed`])
//! çıkar; tohum kayda yazılır, atama yeniden üretilebilir. Sonuçlar yalnızca yerel bir JSON'a
//! yazılır ([`results`]).
//!
//! Planı yapılamayan çift (`Safe`: tempo uymuyor, analiz eksik…) denemeye girmez: "atlandı" diye
//! gerekçesiyle ayrıca kaydedilir (bir kez), özete girmez.
//!
//! Dosya işi oynatıcının kilidi altında yapılmaz: özet hazırlıkta okunur ([`CrossfadeAbx::prepare`]
//! kilit dışında), yanıt üç adımdır: kilit altında kaydı kopyala ([`CrossfadeAbx::begin_answer`]),
//! kilit dışında yaz ([`PendingAnswer::write`]), kilit altında durumu güncelle
//! ([`CrossfadeAbx::finish_answer`]). Yazma sürerken ikinci yanıt alınmaz.

pub mod pair;
pub mod results;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub use self::results::{CrossfadeSummary, KindSummary, Threshold, RESULTS_FILE_NAME};
use self::results::{PairRecord, PlanKind, PlanRecord, ResultsError, SkippedPair, REVEAL_PAIRS};
use super::abx::{self, AbxSource, Clips, Playback};
use super::crossfade::bass_swap;
use super::crossfade::planned::EnginePlan;
use super::crossfade::{OutroEffect, TempoMatch};
use super::decode::Decoder;
use super::loudness::Loudness;
use super::output;
use super::player::offline::{
    render_offline_styled, OfflineRender, OfflineRequest, OfflineSegment,
};
use super::transition_plan::{
    plan_transition, PlanConfig, PlanInput, TransitionPlan, TransitionStyle, SAFE_SECONDS,
};
use super::{AudioError, Sample};
use crate::analysis::cache::{AnalysisCache, FileStamp};
use crate::analysis::map_file::MapStore;
use crate::analysis::spectrogram::{Spectrogram, FRAMES_PER_SECOND};

/// Düz çizimin örtüşmesi (saniye): planı olmayan oynatıcının güvenli geçişinin uzunluğu.
pub const FLAT_SECS: u8 = SAFE_SECONDS as u8;
/// Geçişin iki yanında dinletilen süre (saniye): gidenin akışına girilsin (120 BPM'de 3 ölçü),
/// gelen oturduktan sonra da duyulsun. Toplam uzunluk akıllı örtüşme + 2 × bu.
pub const ROLL_SECS: f64 = 6.0;
/// İki çizimden de en az bu kadar ortak bölüm çıkmalı (saniye).
pub const MIN_CLIP_SECS: f64 = 4.0;
/// Planın uygulandığının denetimi: gidenin çıkış noktası ile gelenin giriş noktası aynı çıkış
/// karesine bu kadar kare içinde düşmeli (aksi halde plan bırakılıp düz geçiş yapılmıştır).
const PLAN_TOLERANCE_FRAMES: f64 = 2.0;
/// Bekletme payı: çevrimdışı çalma istenenden biraz uzun sürdürülür (taşma korumasının gecikmesi).
const RENDER_MARGIN_SECS: f64 = 1.0;

// Düz çizim, oynatıcının güvenli geçişiyle aynı uzunlukta olmalı (kayıp dönüşüm olmasın).
const _: () = assert!(FLAT_SECS as f64 == SAFE_SECONDS);

/// Akıllı çizim neyle karşılaştırılıyor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ComparisonKind {
    /// Aynı yerde 5 sn düz eşit güçlü geçiş (hız eşitleme ve hizalama yok).
    SmartVsFlat,
    /// Aynı plan, bas takasısız (eşit güçlü karışım): P5'in öldürme ölçütü.
    BassSwapVsNoSwap,
    /// Aynı plan ve bas takası; akıllıda giden şarkı süzgeç süpürmesiyle çekilir (P7).
    SweepVsPlain,
    /// Aynı plan ve bas takası; akıllıda giden şarkı yankılı çıkışla çekilir (P7).
    EchoVsPlain,
    /// Aynı plan ve bas takası; akıllıda gelen şarkının hızı germeyle, karşısında varispeed'le (P6).
    StretchVsVarispeed,
}

impl ComparisonKind {
    pub const ALL: [Self; 5] = [
        Self::SmartVsFlat,
        Self::BassSwapVsNoSwap,
        Self::SweepVsPlain,
        Self::EchoVsPlain,
        Self::StretchVsVarispeed,
    ];

    /// Akıllı çizimin çıkış efekti (karşı çizim hep efektsiz).
    fn smart_outro(self) -> OutroEffect {
        match self {
            Self::SmartVsFlat | Self::BassSwapVsNoSwap | Self::StretchVsVarispeed => {
                OutroEffect::None
            }
            Self::SweepVsPlain => OutroEffect::FilterSweep,
            Self::EchoVsPlain => OutroEffect::EchoOut,
        }
    }

    /// Akıllı çizimin hız eşleme yolu (karşı çizim hep varispeed, oynatıcının varsayılanı).
    fn smart_tempo(self) -> TempoMatch {
        match self {
            Self::StretchVsVarispeed => TempoMatch::Stretch,
            _ => TempoMatch::Varispeed,
        }
    }

    /// Bu türün planlayıcı ayarı: germe ↔ varispeed türü germenin sınırıyla (%4) planlar, çünkü
    /// akıllı çizimi germelidir; öbür türler oynatıcının varsayılanıyla (varispeed, %2).
    pub(crate) fn plan_config(self) -> PlanConfig {
        PlanConfig::for_tempo(self.smart_tempo())
    }

    /// Bu tür bu planda sınanacak farkı verir mi. Germe ile varispeed yalnızca hızda ayrışır: hız 1'de
    /// ikisi örnek örnek aynıdır; hız farkı [`MIN_STRETCH_DIFF`]'ten küçükse varispeed'in perde
    /// kayması (≤ 17 sent) müzikte zor duyulur ve çift, sorulanı (perde korunuyor mu) değil germenin
    /// bozulmasını işlenmemiş sese karşı ölçerdi. Sınır iki yönde aynı: `hız` ya da `1 / hız`.
    pub(crate) fn differs(self, engine: &EnginePlan) -> bool {
        let diff = engine.speed.max(1.0 / engine.speed) - 1.0;
        self != Self::StretchVsVarispeed || diff >= MIN_STRETCH_DIFF - 1e-9
    }

    /// Karşı çizimin motor planı ve bas takası: akıllı planın aynı ortası etrafında.
    fn baseline(self, smart: EnginePlan) -> (EnginePlan, bool) {
        match self {
            Self::SmartVsFlat => {
                let flat = f64::from(FLAT_SECS).min(smart.overlap_secs);
                // Ortası akıllınınkiyle aynı şarkı anlarında: giden `out + overlap/2`, gelen
                // `in + overlap/2 · hız` (akıllıda gelen o ana hızla varır); düz geçiş normal hızda.
                let plan = EnginePlan {
                    out_at_secs: smart.out_at_secs + (smart.overlap_secs - flat) / 2.0,
                    in_at_secs: (smart.in_at_secs + smart.overlap_secs / 2.0 * smart.speed
                        - flat / 2.0)
                        .max(0.0),
                    overlap_secs: flat,
                    speed: 1.0,
                    beat_secs: smart.beat_secs,
                };
                (plan, false)
            }
            Self::BassSwapVsNoSwap => (smart, false),
            Self::SweepVsPlain | Self::EchoVsPlain | Self::StretchVsVarispeed => {
                (smart, bass_swap::DEFAULT_ENABLED)
            }
        }
    }

    /// İki çizimin planı ve karışım biçimi: `[akıllı, karşı]`. [`draw`] yalnızca bunu kullanır; tür
    /// başına iki çizimin hangi boyutta ayrıştığı (yalnızca kendi farkı) buradan sınanır.
    fn draw_styles(self, smart: EnginePlan) -> [(EnginePlan, DrawStyle); 2] {
        let (baseline_engine, baseline_swap) = self.baseline(smart);
        [
            (
                smart,
                DrawStyle {
                    bass_swap: bass_swap::DEFAULT_ENABLED,
                    outro: self.smart_outro(),
                    tempo: self.smart_tempo(),
                },
            ),
            (
                baseline_engine,
                DrawStyle {
                    bass_swap: baseline_swap,
                    outro: OutroEffect::None,
                    tempo: TempoMatch::Varispeed,
                },
            ),
        ]
    }
}

/// Germe ↔ varispeed türünün istediği en küçük hız farkı (`hız` ya da `1 / hız` eksi 1): %1, perde
/// kayması 17 sent. Bu türde planlayıcı germenin sınırıyla en çok
/// [`super::transition_plan::MAX_STRETCH_DIFF`] (%4) hizalar (BAGLAMA §7): çift %1–4 farklı olur.
const MIN_STRETCH_DIFF: f64 = 0.01;

/// Germe ↔ varispeed türünde temposu çok yakın çiftin nedeni (önden denetim ve hazırlık aynı metni verir).
pub(crate) const TOO_CLOSE_FOR_STRETCH: &str = "Bu iki şarkının temposu birbirine çok yakın (fark \
     %1'den az): germe ile varispeed arasındaki fark duyulmaz. Temposu %1–4 farklı bir çift seçin.";

/// İki çizimin etiketi: dinleyici yalnızca bunu görür.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum PairLabel {
    One,
    Two,
}

impl PairLabel {
    /// ABX çalıcısındaki karşılığı: "1" = A bölümü, "2" = B bölümü.
    pub(crate) fn source(self) -> AbxSource {
        match self {
            Self::One => AbxSource::A,
            Self::Two => AbxSource::B,
        }
    }
}

/// SplitMix64'ün karıştırıcısı (tohumlu, her makinede aynı).
fn splitmix64(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Akıllı geçişin etiketi: tohumun karışımının en üst biti. Belirlenimci; tohumlar üzerinde iki
/// etikete eşit dağılır.
pub fn label_for_seed(seed: u64) -> PairLabel {
    if splitmix64(seed) >> 63 == 1 {
        PairLabel::Two
    } else {
        PairLabel::One
    }
}

/// İşletim sisteminden rastgele anahtarlı bir tohum (ABX'in yazı-turasıyla aynı kaynak; yeni
/// bağımlılık gerekmez). Dinleyici tahmin edemez; kayda yazıldığı için sonradan yeniden üretilir.
pub fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64),
    );
    hasher.finish()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Çiftin bir yanı: şarkı ve planlayıcının girdisi (analizden).
#[derive(Debug, Clone, PartialEq)]
pub struct PairSide {
    pub path: PathBuf,
    pub plan_input: PlanInput,
    /// Ölçülmüş ses yüksekliği (oynatıcının eşitlemesi bununla yapılır).
    pub loudness: Option<Loudness>,
}

impl PairSide {
    /// Şarkının analizinden (oynatıcının planı yaptığı gibi: `next_track.rs`). Analiz bitmediyse
    /// (şarkı haritası, ızgara ya da ses yüksekliği yok) hata.
    pub fn from_analysis(path: &Path, spectrogram: &Spectrogram) -> Result<Self, AudioError> {
        let missing = || {
            AudioError::CrossfadeAbx(format!(
                "{} henüz analiz edilmedi; analiz bitince yeniden deneyin.",
                file_name(path)
            ))
        };
        let (map, grid) = (
            spectrogram.song_map().ok_or_else(missing)?,
            spectrogram.beat_grid().ok_or_else(missing)?,
        );
        let loudness = spectrogram.measured_loudness().ok_or_else(missing)?;
        let duration = Decoder::open(path)?
            .info()
            .duration_secs
            .unwrap_or(spectrogram.ready_frames() as f64 / FRAMES_PER_SECOND);
        Ok(Self {
            path: path.to_path_buf(),
            plan_input: PlanInput::from_analysis(
                &map,
                &grid,
                duration,
                loudness.map(|l| l.integrated_lufs),
            ),
            loudness,
        })
    }

    /// Analiz önbelleğinden; şarkıya içe aktarılmış harita varsa (oynatıcıdaki gibi) o geçerlidir.
    pub fn from_cache(
        path: &Path,
        cache: &AnalysisCache,
        maps: Option<&MapStore>,
    ) -> Result<Self, AudioError> {
        let stamp = FileStamp::of(path)
            .ok_or_else(|| AudioError::CrossfadeAbx(format!("{} bulunamadı.", file_name(path))))?;
        let cached = cache
            .load(path, stamp)
            .map_err(|e| AudioError::CrossfadeAbx(e.to_string()))?
            .ok_or_else(|| {
                AudioError::CrossfadeAbx(format!(
                    "{} henüz analiz edilmedi; analiz bitince yeniden deneyin.",
                    file_name(path)
                ))
            })?;
        let spectrogram = Spectrogram::from_saved(cached.saved);
        if let Some(imported) = maps.and_then(|m| m.load(path)) {
            let (grid, map) = imported.map.rhythm();
            spectrogram.set_imported(grid, map, imported.map.musical_key());
        }
        Self::from_analysis(path, &spectrogram)
    }
}

/// Bir çifti kurmak için istenenler.
#[derive(Debug, Clone)]
pub struct CrossfadeAbxRequest {
    pub outgoing: PairSide,
    pub incoming: PairSide,
    /// Sonuç dosyası (uygulama veri klasöründe [`RESULTS_FILE_NAME`]).
    pub results_path: PathBuf,
    /// Etiket atamasının tohumu; `None`: rastgele ([`random_seed`]).
    pub seed: Option<u64>,
    /// Akıllı çizim neyle karşılaştırılıyor (oturumda seçilir, kayda yazılır).
    pub kind: ComparisonKind,
}

/// İki çizim: aynı uzunlukta, aygıt hızında, kanallar iç içe; eşitlenmemiş.
#[derive(Debug, Clone)]
pub(crate) struct Drawings {
    pub smart: Vec<Sample>,
    /// Karşı çizim (düz ya da bas takasısız planlı).
    pub baseline: Vec<Sample>,
    pub channels: usize,
    pub rate: u32,
    /// Bölümde geçişin ortasının (çalan şarkının değiştiği anın) yeri (kare); iki çizimde aynı.
    pub mid_frame: usize,
    pub engine: EnginePlan,
    pub baseline_engine: EnginePlan,
}

impl Drawings {
    pub fn frames(&self) -> usize {
        self.smart.len() / self.channels.max(1)
    }
}

/// Bir çizimin karışım biçimi: bas takası, giden şarkının çıkış efekti, gelenin hız eşleme yolu.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DrawStyle {
    bass_swap: bool,
    outro: OutroEffect,
    tempo: TempoMatch,
}

/// Planlı bir çizimi (gidenin `half` sn önce başlayıp geçişin ortasından `half` sn sonrasına kadar)
/// oynatıcının yolundan çalar. Dönen ikinci değer geçişin ortasının tampondaki karesi. Plan
/// uygulanmadıysa (giden çıkış noktasında, gelen giriş noktasında aynı karede değilse) hata.
fn render_planned(
    outgoing: &PairSide,
    incoming: &PairSide,
    engine: EnginePlan,
    style: DrawStyle,
    half: f64,
    device_rate: u32,
) -> Result<(OfflineRender, usize), AudioError> {
    let dev = f64::from(device_rate);
    let mid_song = engine.out_at_secs + engine.overlap_secs / 2.0;
    let start = (mid_song - half - RENDER_MARGIN_SECS)
        .max(0.0)
        .min(engine.out_at_secs);
    let frames = mid_song - start + half + RENDER_MARGIN_SECS;
    let request = OfflineRequest {
        first: outgoing.path.clone(),
        next: Some(incoming.path.clone()),
        start_secs: start,
        device_rate,
        crossfade_secs: FLAT_SECS,
        normalize: true,
        first_loudness: outgoing.loudness,
        next_loudness: incoming.loudness,
        max_frames: Some((frames * dev).ceil() as usize),
        plan: Some(engine),
        first_speed: 1.0,
        tempo: style.tempo,
    };
    let render = render_offline_styled(&request, style.bass_swap, style.outro)?;
    let mid = match render.segments.get(1) {
        Some(next) if render.blended => next.first_output_frame as usize + render.latency_frames,
        _ => {
            return Err(AudioError::CrossfadeAbx(
                "geçiş çizilemedi (şarkılar üst üste binmedi).".to_owned(),
            ))
        }
    };
    if let [first, next, ..] = render.segments.as_slice() {
        check_plan_applied(first, next, &engine)?;
    }
    Ok((render, mid))
}

/// Plan uygulandı mı: gidenin çıkış noktası ile gelenin giriş noktası aynı çıkış karesine
/// ([`PLAN_TOLERANCE_FRAMES`] içinde) düşmeli; düşmüyorsa oynatıcı planı bırakıp başka bir geçiş
/// yapmıştır ve dinletilen "akıllı" geçiş olmazdı.
fn check_plan_applied(
    first: &OfflineSegment,
    next: &OfflineSegment,
    engine: &EnginePlan,
) -> Result<(), AudioError> {
    let out_frame = first.output_frame(engine.out_at_secs);
    let in_frame = next.output_frame(engine.in_at_secs);
    if (out_frame - in_frame).abs() > PLAN_TOLERANCE_FRAMES {
        return Err(AudioError::CrossfadeAbx(format!(
            "geçiş planlandığı yerde yapılmadı (giden {out_frame:.0}. karede, gelen \
             {in_frame:.0}. karede)"
        )));
    }
    Ok(())
}

/// İki çizimi oynatıcının yolundan çalar ve geçişlerinin ortasına göre aynı uzunlukta keser.
/// `plan`: planlayıcının planı (`Aligned` olmalı). Karşı çizim `kind`'a göre aynı ortada.
pub(crate) fn draw(
    outgoing: &PairSide,
    incoming: &PairSide,
    plan: &TransitionPlan,
    kind: ComparisonKind,
    device_rate: u32,
) -> Result<Drawings, AudioError> {
    let engine = EnginePlan::from_plan(plan, 1.0).ok_or_else(|| {
        AudioError::CrossfadeAbx(format!("bu çiftte akıllı geçiş planı yok: {}", plan.reason))
    })?;
    if !kind.differs(&engine) {
        return Err(AudioError::CrossfadeAbx(TOO_CLOSE_FOR_STRETCH.to_owned()));
    }
    let dev = f64::from(device_rate);
    let half = engine.overlap_secs / 2.0 + ROLL_SECS;
    let [(smart_engine, smart_style), (baseline_engine, baseline_style)] = kind.draw_styles(engine);
    let (smart, smart_mid) = render_planned(
        outgoing,
        incoming,
        smart_engine,
        smart_style,
        half,
        device_rate,
    )?;
    let (baseline, baseline_mid) = render_planned(
        outgoing,
        incoming,
        baseline_engine,
        baseline_style,
        half,
        device_rate,
    )?;
    if smart.channels != baseline.channels || smart.sample_rate != baseline.sample_rate {
        return Err(AudioError::CrossfadeAbx(
            "iki çizimin biçimi farklı çıktı".to_owned(),
        ));
    }

    // Ortak bölüm: geçişin ortasının iki yanında, iki çizimde de bulunan kadar.
    let half_frames = (half * dev).round() as usize;
    let before = half_frames.min(smart_mid).min(baseline_mid);
    let after = half_frames
        .min(smart.frames().saturating_sub(smart_mid))
        .min(baseline.frames().saturating_sub(baseline_mid));
    if ((before + after) as f64) < MIN_CLIP_SECS * dev {
        return Err(AudioError::CrossfadeAbx(
            "şarkılar bu geçişi dinletmeye yetecek kadar uzun değil".to_owned(),
        ));
    }
    let channels = smart.channels;
    let cut = |r: &OfflineRender, mid: usize| {
        r.samples[(mid - before) * channels..(mid + after) * channels].to_vec()
    };
    Ok(Drawings {
        smart: cut(&smart, smart_mid),
        baseline: cut(&baseline, baseline_mid),
        channels,
        rate: device_rate,
        mid_frame: before,
        engine,
        baseline_engine,
    })
}

/// İki çizimin farklı olduğu bölümde akıllının karşı çizimden yüksekliği (dB, bütünleşik LUFS).
/// Bölüm: ilk farklı kareden son farklı kareye. Çizimler aynıysa ya da bölüm ölçülemeyecek kadar
/// kısaysa 0.
pub(crate) fn differing_level_db(drawings: &Drawings) -> f64 {
    let ch = drawings.channels.max(1);
    let differs = |(a, b): (&[Sample], &[Sample])| a != b;
    let pairs = || {
        drawings
            .smart
            .chunks_exact(ch)
            .zip(drawings.baseline.chunks_exact(ch))
    };
    let Some(first) = pairs().position(differs) else {
        return 0.0;
    };
    let last = pairs().rposition(differs).unwrap_or(first);
    let range = first * ch..(last + 1) * ch;
    match (
        abx::loudness(&drawings.smart[range.clone()], ch, drawings.rate),
        abx::loudness(&drawings.baseline[range], ch, drawings.rate),
    ) {
        (Some(smart), Some(baseline)) => smart - baseline,
        _ => 0.0,
    }
}

/// İki çizimi etiketlerine göre ABX çalıcısının bölümlerine yerleştirir: "1" = A, "2" = B
/// ([`PairLabel::source`]). Kazanç uygulanmaz (modül başı: özdeş bölümler özdeş kalır). Dönen
/// ikinci değer iki çizimin farklı bölümünde akıllının karşı çizimden yüksekliği (dB).
pub(crate) fn label_clips(drawings: &Drawings, smart_label: PairLabel) -> (Clips, f64) {
    let (smart, baseline): (Arc<[Sample]>, Arc<[Sample]>) = (
        Arc::from(drawings.smart.as_slice()),
        Arc::from(drawings.baseline.as_slice()),
    );
    let smart_minus_baseline = differing_level_db(drawings);
    let (a, b, diff_one_minus_two) = match smart_label {
        PairLabel::One => (smart, baseline, smart_minus_baseline),
        PairLabel::Two => (baseline, smart, -smart_minus_baseline),
    };
    let clips = Clips {
        a,
        b,
        channels: drawings.channels,
        rate: drawings.rate,
        frames: drawings.frames(),
        level_diff_db: diff_one_minus_two,
        offset_frames: 0,
        similarity: 0.0,
    };
    (clips, smart_minus_baseline)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn results_error(error: ResultsError) -> AudioError {
    AudioError::CrossfadeAbx(error.to_string())
}

/// Arayüzün gösterdiği durum.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CrossfadeAbxStatus {
    /// Çift kurulu mu?
    pub active: bool,
    /// Karşılaştırma türü (kurulu değilken `SmartVsFlat`).
    pub kind: ComparisonKind,
    pub outgoing_name: String,
    pub incoming_name: String,
    /// Dinletilen bölümün uzunluğu ve içindeki duyulan konum (saniye).
    pub clip_secs: f64,
    pub position_secs: f64,
    /// Bölümde geçişin ortası (saniye): arayüz şeritte işaretleyebilir (iki çizimde aynı yer).
    pub mid_secs: f64,
    /// Çalan etiket (duraklatılmışsa `None`).
    pub playing: Option<PairLabel>,
    /// Bu çift yanıtlandı mı (yanıt kaydedildi).
    pub answered: bool,
    /// Bu türde sonuç dosyasında kayıtlı çift sayısı ve özetin görünmesi için gereken.
    ///
    /// Özet bu durumda **hiç yoktur**: test sürerken (eşik geçilmiş olsa da) her yanıttan sonra
    /// güncellenen bir sayı, az önce yanıtlanan çiftte akıllının hangi etiket olduğunu söylerdi.
    /// Özet yalnızca test kurulu değilken verilir ([`pair::overview`]).
    pub recorded_pairs: usize,
    pub reveal_pairs: usize,
    /// Aygıtın örnekleme hızı.
    pub sample_rate: u32,
    /// Bilgi notu (ör. sonuç dosyası okunamadı, ilk kayıtta kenara alınacak).
    pub notice: Option<String>,
}

impl CrossfadeAbxStatus {
    /// Test kurulu değilken.
    pub fn inactive() -> Self {
        Self {
            active: false,
            kind: ComparisonKind::SmartVsFlat,
            outgoing_name: String::new(),
            incoming_name: String::new(),
            clip_secs: 0.0,
            position_secs: 0.0,
            mid_secs: 0.0,
            playing: None,
            answered: false,
            recorded_pairs: 0,
            reveal_pairs: REVEAL_PAIRS,
            sample_rate: 0,
            notice: None,
        }
    }
}

/// Bu türde kayıtlı çift sayısı (yalnızca sayı; tercih değil).
fn pairs_of(file: &results::ResultsFile, kind: ComparisonKind) -> usize {
    results::summarize_kind(file, kind).pairs
}

/// Sonuç dosyasındaki çift sayısı; okunamıyorsa not.
fn results_overview(path: &Path, kind: ComparisonKind) -> (usize, Option<String>) {
    match results::read(path) {
        Ok(file) => (pairs_of(&file, kind), None),
        Err(error) => (0, Some(error.to_string())),
    }
}

/// Hazırlanmış (çizilmiş, eşitlenmiş) ama ses aygıtını açmamış çift. Hazırlık saniyeler sürer;
/// çalan şarkı ancak hazırlık bitince kapatılır (ABX gibi).
pub struct PreparedCrossfadeAbx {
    clips: Clips,
    mid_frame: usize,
    record: PairRecord,
    results_path: PathBuf,
    /// Sonuç dosyasında bu türün hazırlıkta (kilit dışında) okunan çift sayısı.
    recorded_pairs: usize,
    notice: Option<String>,
}

/// Kurulan her çiftin kimliği: yanıt yazılırken başka çift kurulduysa sonuç eskisine uygulanmaz.
static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

impl PreparedCrossfadeAbx {
    /// Ses aygıtını açar; ses duraklatılmış başlar. Dosyaya dokunmaz (oynatıcının kilidi altında
    /// çağrılır).
    pub fn start(self) -> Result<CrossfadeAbx, AudioError> {
        let rate = self.clips.rate;
        let mid_secs = self.mid_frame as f64 / f64::from(rate);
        let playback = Playback::start(self.clips)?;
        Ok(CrossfadeAbx {
            id: NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed),
            playback,
            record: self.record,
            results_path: self.results_path,
            started: Instant::now(),
            playing: None,
            answer: AnswerState::Open,
            recorded_pairs: self.recorded_pairs,
            notice: self.notice,
            mid_secs,
            sample_rate: rate,
        })
    }

    /// Akıllı geçişin etiketi (testler için; arayüze gitmez).
    #[cfg(test)]
    pub(crate) fn smart_label(&self) -> PairLabel {
        self.record.smart_label
    }
}

/// Yanıtın durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnswerState {
    /// Yanıt bekleniyor.
    Open,
    /// Yanıt kilit dışında yazılıyor: ikinci yanıt alınmaz.
    Writing,
    /// Yanıt kaydedildi.
    Answered,
}

/// Kilit altında kopyalanmış, kilit dışında yazılacak yanıt.
#[derive(Debug, Clone)]
pub struct PendingAnswer {
    test_id: u64,
    record: PairRecord,
    results_path: PathBuf,
}

impl PendingAnswer {
    /// Kaydı sonuç dosyasına yazar (okuma, serileştirme, fsync, ad değiştirme). Oynatıcının
    /// kilidi dışında çağrılır; aynı anda iki yazma sonuçlar modülünde sıraya girer.
    pub fn write(self) -> WrittenAnswer {
        let result = results::append_trial(&self.results_path, self.record).map_err(results_error);
        WrittenAnswer {
            test_id: self.test_id,
            result,
        }
    }
}

/// Yazılmış (ya da yazılamamış) yanıt: [`CrossfadeAbx::finish_answer`]'a verilir.
#[derive(Debug)]
pub struct WrittenAnswer {
    test_id: u64,
    result: Result<results::ResultsFile, AudioError>,
}

impl WrittenAnswer {
    /// Yazmanın sonucu (kurulu çift yokken).
    pub fn into_result(self) -> Result<(), AudioError> {
        self.result.map(|_| ())
    }
}

/// Kurulu bir çift.
pub struct CrossfadeAbx {
    id: u64,
    playback: Playback,
    /// Yanıtlanınca tamamlanan kayıt (tercih ve süre o zaman yazılır).
    record: PairRecord,
    results_path: PathBuf,
    started: Instant,
    playing: Option<PairLabel>,
    answer: AnswerState,
    recorded_pairs: usize,
    notice: Option<String>,
    mid_secs: f64,
    sample_rate: u32,
}

/// Plan denemeye girebilir mi: hizalı ve motorun uygulayabileceği bir plan. Çiftin önden denetimi
/// ([`pair::check_sides`]) ve hazırlık aynı koşulu kullanır.
pub(crate) fn plan_usable(plan: &TransitionPlan) -> bool {
    plan.style == TransitionStyle::Aligned && EnginePlan::from_plan(plan, 1.0).is_some()
}

impl CrossfadeAbx {
    /// Çifti hazırlar: plan yapılır, iki çizim çizilir ve eşitlenir. Ses aygıtına dokunmaz. Plan
    /// yapılamazsa çift "plan yok" olarak sonuç dosyasına yazılır ve hata döner.
    pub fn prepare(request: &CrossfadeAbxRequest) -> Result<PreparedCrossfadeAbx, AudioError> {
        let plan = plan_transition(
            &request.outgoing.plan_input,
            &request.incoming.plan_input,
            request.kind.plan_config(),
        );
        Self::prepare_with_plan(request, &plan)
    }

    /// [`Self::prepare`], ama plan verilir (testler ve ileride elle düzeltilen plan için).
    pub fn prepare_with_plan(
        request: &CrossfadeAbxRequest,
        plan: &TransitionPlan,
    ) -> Result<PreparedCrossfadeAbx, AudioError> {
        let (outgoing, incoming) = (&request.outgoing, &request.incoming);
        if !plan_usable(plan) {
            let skipped = SkippedPair {
                outgoing: outgoing.path.clone(),
                incoming: incoming.path.clone(),
                reason: plan.reason.clone(),
                recorded_at: unix_now(),
            };
            let saved = results::append_skipped(&request.results_path, skipped);
            let note = match saved {
                Ok(_) => "Çift \"plan yok\" olarak kaydedildi; başka bir çift seçin.".to_owned(),
                Err(error) => format!("Çift kaydedilemedi: {error}."),
            };
            return Err(AudioError::CrossfadeAbx(format!(
                "Bu çiftte akıllı geçiş planı yapılamadı ({}). {note}",
                plan.reason
            )));
        }
        let rate = match output::device_info() {
            Some(device) => device.sample_rate,
            None => Decoder::open(&outgoing.path)?.info().sample_rate,
        };
        let drawings = draw(outgoing, incoming, plan, request.kind, rate)?;
        let seed = request.seed.unwrap_or_else(random_seed);
        let smart_label = label_for_seed(seed);
        let (clips, smart_minus_baseline) = label_clips(&drawings, smart_label);
        let clip_secs = clips.frames as f64 / f64::from(rate);
        let engine = drawings.engine;
        let (recorded_pairs, notice) = results_overview(&request.results_path, request.kind);
        let record = PairRecord {
            kind: request.kind,
            outgoing: outgoing.path.clone(),
            incoming: incoming.path.clone(),
            plan: PlanRecord {
                kind: PlanKind::Aligned,
                out_at_secs: engine.out_at_secs,
                in_at_secs: engine.in_at_secs,
                overlap_secs: engine.overlap_secs,
                bars: plan.bars,
                varispeed: engine.speed,
                reason: plan.reason.clone(),
            },
            bass_swap: bass_swap::DEFAULT_ENABLED,
            baseline_overlap_secs: drawings.baseline_engine.overlap_secs,
            seed,
            smart_label,
            // Yanıtlanınca yazılır.
            preference: smart_label,
            decision_secs: 0.0,
            clip_secs,
            level_diff_db: smart_minus_baseline,
            recorded_at: 0,
            familiar: None,
        };
        Ok(PreparedCrossfadeAbx {
            clips,
            mid_frame: drawings.mid_frame,
            record,
            results_path: request.results_path.clone(),
            recorded_pairs,
            notice,
        })
    }

    /// Etiketi çalar (aynı konumdan, kısa geçişle).
    pub fn select(&mut self, label: PairLabel) {
        self.playing = Some(label);
        self.playback.play(label.source());
    }

    pub fn pause(&mut self) {
        self.playing = None;
        self.playback.pause();
    }

    /// Tercihi kaydeder (bir çiftte bir kez): [`Self::begin_answer`], yazma ve
    /// [`Self::finish_answer`] bir arada. Dosyaya yazdığı için oynatıcının kilidi altında
    /// çağrılmamalı (testler ve kilitsiz kullanım için). Kayıt yazılamazsa hata döner ve çift
    /// yanıtlanmamış kalır (yeniden denenebilir).
    pub fn answer(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
    ) -> Result<(), AudioError> {
        self.answer_after(preference, familiar, self.started.elapsed().as_secs_f64())
    }

    pub(crate) fn answer_after(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
        decision_secs: f64,
    ) -> Result<(), AudioError> {
        match self.begin_answer_after(preference, familiar, decision_secs) {
            Some(pending) => self.finish_answer(pending.write()),
            None => Ok(()),
        }
    }

    /// Yanıtın kilit altındaki ilk adımı: kaydı kopyalar, dosyaya dokunmaz. Çift zaten
    /// yanıtlandıysa ya da yanıtı yazılıyorsa `None` (ikinci yanıt yok sayılır).
    pub fn begin_answer(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
    ) -> Option<PendingAnswer> {
        self.begin_answer_after(preference, familiar, self.started.elapsed().as_secs_f64())
    }

    pub(crate) fn begin_answer_after(
        &mut self,
        preference: PairLabel,
        familiar: Option<bool>,
        decision_secs: f64,
    ) -> Option<PendingAnswer> {
        if self.answer != AnswerState::Open {
            return None;
        }
        self.answer = AnswerState::Writing;
        Some(PendingAnswer {
            test_id: self.id,
            record: PairRecord {
                preference,
                decision_secs,
                familiar,
                recorded_at: unix_now(),
                ..self.record.clone()
            },
            results_path: self.results_path.clone(),
        })
    }

    /// Yanıtın kilit altındaki son adımı. Yazma başarısızsa çift yeniden yanıtlanabilir ve hata
    /// döner. Yanıt başka bir çiftinse (arada yeni çift kuruldu) durum değişmez.
    pub fn finish_answer(&mut self, written: WrittenAnswer) -> Result<(), AudioError> {
        let mine = written.test_id == self.id;
        match written.result {
            Ok(file) if mine => {
                self.answer = AnswerState::Answered;
                self.recorded_pairs = pairs_of(&file, self.record.kind);
                self.notice = None;
                Ok(())
            }
            Ok(_) => Ok(()),
            Err(error) => {
                if mine {
                    self.answer = AnswerState::Open;
                }
                Err(error)
            }
        }
    }

    pub fn status(&self) -> CrossfadeAbxStatus {
        CrossfadeAbxStatus {
            active: true,
            kind: self.record.kind,
            outgoing_name: file_name(&self.record.outgoing),
            incoming_name: file_name(&self.record.incoming),
            clip_secs: self.record.clip_secs,
            position_secs: self.playback.position_secs(),
            mid_secs: self.mid_secs,
            playing: self.playing,
            answered: self.answer == AnswerState::Answered,
            recorded_pairs: self.recorded_pairs,
            reveal_pairs: REVEAL_PAIRS,
            sample_rate: self.sample_rate,
            notice: self.notice.clone(),
        }
    }
}

/// Sonuç dosyasının bütün özeti (her tür, kaç çift olursa olsun): ölçüm ve devir için; dinleyiciye
/// test sürerken gösterilmez (ara sonuç). Dinleyicinin gördüğü [`pair::overview`] (test kurulu değilken).
pub fn summary_of(results_path: &Path) -> Result<CrossfadeSummary, AudioError> {
    results::read(results_path)
        .map(|file| results::summarize(&file))
        .map_err(results_error)
}

#[cfg(test)]
pub(crate) mod tests;
