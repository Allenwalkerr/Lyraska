//! Kör geçiş testi (M4a, `docs/dj/YOL-HARITASI-TASLAK.md` §3.10): aynı şarkı çiftinin iki geçişi,
//! hangisinin hangisi olduğu bilinmeden dinlenir ve biri tercih edilir.
//!
//! - **Akıllı** çizim: oynatıcının yaptığı planlı geçiş (P4b planı, vuruş ve cümle hizası,
//!   varispeed) ve bas takası (P5, oynatıcının varsayılanı).
//! - **Düz** çizim: aynı çiftin, gidenin sonunda 5 sn'lik eşit güçlü geçişi (planı olmayan
//!   oynatıcının yaptığı).
//!
//! İkisi de oynatıcının gerçek yolundan aygıtsız çalınır ([`render_offline_with`]: çözme,
//! dönüştürücü, karışım, eşitleme, taşma koruması); dinletilen, programın çalacağının aynısıdır.
//! Her çizim kendi geçişinin ortasına (çalan şarkının değiştiği ana) göre ortalanır ve ikisi aynı
//! uzunlukta kesilir: akıllı geçişin örtüşmesi + iki yanda [`ROLL_SECS`]. Uzunluk farkı ele
//! vermesin, "aynı konum" iki çizimde geçişe göre aynı yer olsun diye.
//!
//! Ses yükseklikleri ABX'teki gibi eşitlenir ([`abx::equalize`]): tercih yükseklik farkından
//! gelmesin. Hangi çizimin "1", hangisinin "2" olduğu tohumdan ([`label_for_seed`]) çıkar; tohum
//! kayda yazılır, atama yeniden üretilebilir. Çalma ABX'in düzeneğiyle yapılır ([`Playback`]:
//! paylaşımlı mod, ekolayzer ve kulaklık düzeltmesi atlanır; bit-perfect ayarı bu testi
//! etkilemez, ABX gibi). Sonuçlar yalnızca yerel bir JSON'a yazılır ([`results`]).
//!
//! Planı yapılamayan çift (`Safe`: tempo uymuyor, analiz eksik…) dinletilmez: "plan yok" olarak
//! ayrıca kaydedilir, özete girmez.

pub mod results;

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub use self::results::{CrossfadeSummary, CrossfadeVerdict, RESULTS_FILE_NAME};
use self::results::{PairRecord, PlanKind, PlanRecord, ResultsError, SkippedPair, TARGET_PAIRS};
use super::abx::{self, AbxSource, Clips, Playback};
use super::crossfade::bass_swap;
use super::crossfade::planned::EnginePlan;
use super::decode::Decoder;
use super::loudness::Loudness;
use super::output;
use super::player::offline::{render_offline_with, OfflineRender, OfflineRequest};
use super::transition_plan::{
    plan_transition, PlanConfig, PlanInput, TransitionPlan, TransitionStyle, SAFE_SECONDS,
};
use super::{AudioError, Sample};
use crate::analysis::cache::{AnalysisCache, FileStamp};
use crate::analysis::map_file::MapStore;
use crate::analysis::spectrogram::{Spectrogram, FRAMES_PER_SECOND};

/// Düz çizimin süresi (saniye): planı olmayan oynatıcının güvenli geçişi.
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
    fn source(self) -> AbxSource {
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
}

/// İki çizim: aynı uzunlukta, aygıt hızında, kanallar iç içe; eşitlenmemiş.
#[derive(Debug, Clone)]
pub(crate) struct Drawings {
    pub smart: Vec<Sample>,
    pub flat: Vec<Sample>,
    pub channels: usize,
    pub rate: u32,
    /// Bölümde geçişin ortasının (çalan şarkının değiştiği anın) yeri (kare); iki çizimde aynı.
    pub mid_frame: usize,
    pub engine: EnginePlan,
}

impl Drawings {
    pub fn frames(&self) -> usize {
        self.smart.len() / self.channels.max(1)
    }
}

/// Çevrimdışı çalmadan geçişin ortası (tampondaki kare: taşma korumasının gecikmesi dahil).
fn switch_frame(render: &OfflineRender, what: &str) -> Result<usize, AudioError> {
    match render.segments.get(1) {
        Some(next) if render.blended => {
            Ok(next.first_output_frame as usize + render.latency_frames)
        }
        _ => Err(AudioError::CrossfadeAbx(format!(
            "{what} geçiş çizilemedi (şarkılar üst üste binmedi)."
        ))),
    }
}

/// İki çizimi oynatıcının yolundan çalar ve geçişlerinin ortasına göre aynı uzunlukta keser.
/// `plan`: planlayıcının planı (`Aligned` olmalı). `device_rate`: aygıtın hızı.
pub(crate) fn draw(
    outgoing: &PairSide,
    incoming: &PairSide,
    plan: &TransitionPlan,
    device_rate: u32,
) -> Result<Drawings, AudioError> {
    let engine = EnginePlan::from_plan(plan, 1.0).ok_or_else(|| {
        AudioError::CrossfadeAbx(format!("bu çiftte akıllı geçiş planı yok: {}", plan.reason))
    })?;
    let dev = f64::from(device_rate);
    let half = engine.overlap_secs / 2.0 + ROLL_SECS;
    let request = |start_secs: f64, frames: f64, plan: Option<EnginePlan>| OfflineRequest {
        first: outgoing.path.clone(),
        next: Some(incoming.path.clone()),
        start_secs,
        device_rate,
        crossfade_secs: FLAT_SECS,
        normalize: true,
        first_loudness: outgoing.loudness,
        next_loudness: incoming.loudness,
        max_frames: Some((frames * dev).ceil() as usize),
        plan,
        first_speed: 1.0,
    };

    // Akıllı: planın çıkış noktasından `ROLL_SECS` önce başlar.
    let smart_start = (engine.out_at_secs - ROLL_SECS).max(0.0);
    let smart_mid_song = engine.out_at_secs + engine.overlap_secs / 2.0;
    let smart = render_offline_with(
        &request(
            smart_start,
            smart_mid_song - smart_start + half + RENDER_MARGIN_SECS,
            Some(engine),
        ),
        bass_swap::DEFAULT_ENABLED,
    )?;
    let smart_mid = switch_frame(&smart, "Akıllı")?;
    // Plan gerçekten uygulandı mı: giden çıkış noktasında, gelen giriş noktasında aynı karede.
    if let [first, next, ..] = smart.segments.as_slice() {
        let out_frame = first.output_frame(engine.out_at_secs);
        let in_frame = next.output_frame(engine.in_at_secs);
        if (out_frame - in_frame).abs() > PLAN_TOLERANCE_FRAMES {
            return Err(AudioError::CrossfadeAbx(format!(
                "akıllı geçiş planlandığı yerde yapılmadı (giden {out_frame:.0}. karede, gelen \
                 {in_frame:.0}. karede)"
            )));
        }
    }

    // Düz: gidenin sonundaki 5 sn'lik geçiş; ortası gidenin bitişinden 2,5 sn önce.
    let duration = Decoder::open(&outgoing.path)?
        .info()
        .duration_secs
        .unwrap_or(outgoing.plan_input.duration_secs);
    let flat_mid_song = duration - f64::from(FLAT_SECS) / 2.0;
    let flat_start = (flat_mid_song - half - RENDER_MARGIN_SECS).max(0.0);
    let flat = render_offline_with(
        &request(
            flat_start,
            flat_mid_song - flat_start + half + 2.0 * RENDER_MARGIN_SECS,
            None,
        ),
        false,
    )?;
    let flat_mid = switch_frame(&flat, "Düz")?;
    if smart.channels != flat.channels || smart.sample_rate != flat.sample_rate {
        return Err(AudioError::CrossfadeAbx(
            "iki çizimin biçimi farklı çıktı".to_owned(),
        ));
    }

    // Ortak bölüm: geçişin ortasının iki yanında, iki çizimde de bulunan kadar.
    let half_frames = (half * dev).round() as usize;
    let before = half_frames.min(smart_mid).min(flat_mid);
    let after = half_frames
        .min(smart.frames().saturating_sub(smart_mid))
        .min(flat.frames().saturating_sub(flat_mid));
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
        flat: cut(&flat, flat_mid),
        channels,
        rate: device_rate,
        mid_frame: before,
        engine,
    })
}

/// Eşitlenmiş iki çizimi etiketlerine göre ABX çalıcısının bölümlerine yerleştirir: "1" = A,
/// "2" = B. Dönen ikinci değer eşitlemeden önce akıllının düzden yüksekliği (dB).
pub(crate) fn label_clips(drawings: &Drawings, smart_label: PairLabel) -> (Clips, f64) {
    let (one, two) = match smart_label {
        PairLabel::One => (&drawings.smart, &drawings.flat),
        PairLabel::Two => (&drawings.flat, &drawings.smart),
    };
    let (a, b, diff_one_minus_two) = abx::equalize(one, two, drawings.channels, drawings.rate);
    let smart_minus_flat = match smart_label {
        PairLabel::One => diff_one_minus_two,
        PairLabel::Two => -diff_one_minus_two,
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
    (clips, smart_minus_flat)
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
    /// Sonuç dosyasında kayıtlı çift sayısı ve hükmün istediği.
    pub recorded_pairs: usize,
    pub target_pairs: usize,
    /// Özet: ancak 20 çift kaydedilince (öncesinde `None`: ara sonuç görülüp tercih etkilenmesin).
    pub summary: Option<CrossfadeSummary>,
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
            outgoing_name: String::new(),
            incoming_name: String::new(),
            clip_secs: 0.0,
            position_secs: 0.0,
            mid_secs: 0.0,
            playing: None,
            answered: false,
            recorded_pairs: 0,
            target_pairs: TARGET_PAIRS,
            summary: None,
            sample_rate: 0,
            notice: None,
        }
    }
}

/// Sonuç dosyasının sayısı ve (20 çift varsa) özeti; okunamıyorsa not.
fn results_overview(path: &Path) -> (usize, Option<CrossfadeSummary>, Option<String>) {
    match results::read(path) {
        Ok(file) => {
            let summary = results::summarize(&file);
            let shown = (file.trials.len() >= TARGET_PAIRS).then_some(summary);
            (file.trials.len(), shown, None)
        }
        Err(error) => (0, None, Some(error.to_string())),
    }
}

/// Hazırlanmış (çizilmiş, eşitlenmiş) ama ses aygıtını açmamış çift. Hazırlık saniyeler sürer;
/// çalan şarkı ancak hazırlık bitince kapatılır (ABX gibi).
pub struct PreparedCrossfadeAbx {
    clips: Clips,
    mid_frame: usize,
    record: PairRecord,
    results_path: PathBuf,
    notice: Option<String>,
}

impl PreparedCrossfadeAbx {
    /// Ses aygıtını açar; ses duraklatılmış başlar.
    pub fn start(self) -> Result<CrossfadeAbx, AudioError> {
        let rate = self.clips.rate;
        let mid_secs = self.mid_frame as f64 / f64::from(rate);
        let playback = Playback::start(self.clips)?;
        let (recorded, summary, notice) = results_overview(&self.results_path);
        Ok(CrossfadeAbx {
            playback,
            record: self.record,
            results_path: self.results_path,
            started: Instant::now(),
            playing: None,
            answered: false,
            recorded_pairs: recorded,
            summary,
            notice: notice.or(self.notice),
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

/// Kurulu bir çift.
pub struct CrossfadeAbx {
    playback: Playback,
    /// Yanıtlanınca tamamlanan kayıt (tercih ve süre o zaman yazılır).
    record: PairRecord,
    results_path: PathBuf,
    started: Instant,
    playing: Option<PairLabel>,
    answered: bool,
    recorded_pairs: usize,
    summary: Option<CrossfadeSummary>,
    notice: Option<String>,
    mid_secs: f64,
    sample_rate: u32,
}

impl CrossfadeAbx {
    /// Çifti hazırlar: plan yapılır, iki çizim çizilir ve eşitlenir. Ses aygıtına dokunmaz. Plan
    /// yapılamazsa çift "plan yok" olarak sonuç dosyasına yazılır ve hata döner.
    pub fn prepare(request: &CrossfadeAbxRequest) -> Result<PreparedCrossfadeAbx, AudioError> {
        let plan = plan_transition(
            &request.outgoing.plan_input,
            &request.incoming.plan_input,
            PlanConfig::default(),
        );
        Self::prepare_with_plan(request, &plan)
    }

    /// [`Self::prepare`], ama plan verilir (testler ve ileride elle düzeltilen plan için).
    pub fn prepare_with_plan(
        request: &CrossfadeAbxRequest,
        plan: &TransitionPlan,
    ) -> Result<PreparedCrossfadeAbx, AudioError> {
        let (outgoing, incoming) = (&request.outgoing, &request.incoming);
        if plan.style != TransitionStyle::Aligned || EnginePlan::from_plan(plan, 1.0).is_none() {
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
        let drawings = draw(outgoing, incoming, plan, rate)?;
        let seed = request.seed.unwrap_or_else(random_seed);
        let smart_label = label_for_seed(seed);
        let (clips, smart_minus_flat) = label_clips(&drawings, smart_label);
        let clip_secs = clips.frames as f64 / f64::from(rate);
        let engine = drawings.engine;
        let record = PairRecord {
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
            flat_secs: FLAT_SECS,
            seed,
            smart_label,
            // Yanıtlanınca yazılır.
            preference: smart_label,
            decision_secs: 0.0,
            clip_secs,
            level_diff_db: smart_minus_flat,
            recorded_at: 0,
        };
        Ok(PreparedCrossfadeAbx {
            clips,
            mid_frame: drawings.mid_frame,
            record,
            results_path: request.results_path.clone(),
            notice: None,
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

    /// Tercihi kaydeder (bir çiftte bir kez). Kayıt yazılamazsa hata döner ve çift yanıtlanmamış
    /// kalır (yeniden denenebilir).
    pub fn answer(&mut self, preference: PairLabel) -> Result<(), AudioError> {
        self.answer_after(preference, self.started.elapsed().as_secs_f64())
    }

    pub(crate) fn answer_after(
        &mut self,
        preference: PairLabel,
        decision_secs: f64,
    ) -> Result<(), AudioError> {
        if self.answered {
            return Ok(());
        }
        let record = PairRecord {
            preference,
            decision_secs,
            recorded_at: unix_now(),
            ..self.record.clone()
        };
        let file = results::append_trial(&self.results_path, record).map_err(results_error)?;
        self.answered = true;
        self.recorded_pairs = file.trials.len();
        self.summary = (file.trials.len() >= TARGET_PAIRS).then(|| results::summarize(&file));
        self.notice = None;
        Ok(())
    }

    pub fn status(&self) -> CrossfadeAbxStatus {
        CrossfadeAbxStatus {
            active: true,
            outgoing_name: file_name(&self.record.outgoing),
            incoming_name: file_name(&self.record.incoming),
            clip_secs: self.record.clip_secs,
            position_secs: self.playback.position_secs(),
            mid_secs: self.mid_secs,
            playing: self.playing,
            answered: self.answered,
            recorded_pairs: self.recorded_pairs,
            target_pairs: TARGET_PAIRS,
            summary: self.summary.clone(),
            sample_rate: self.sample_rate,
            notice: self.notice.clone(),
        }
    }
}

/// Sonuç dosyasının özeti (arayüzün sonuç ekranı için; 20 çiftten önce de okunabilir, ama
/// arayüz bunu ancak dinleyici isterse göstermeli).
pub fn summary_of(results_path: &Path) -> Result<CrossfadeSummary, AudioError> {
    results::read(results_path)
        .map(|file| results::summarize(&file))
        .map_err(results_error)
}

#[cfg(test)]
pub(crate) mod tests;
