//! Boşluksuz geçiş: sıradaki şarkının bildirilmesi (analizi şimdiden başlar), çözme iş
//! parçacığının şarkı bitince onu açması ve aynı oturuma yeni bir şarkı ([`Segment`]) olarak
//! eklemesi. Ses akışı kesilmez; eşitleme kazancı tam şarkı sınırında değişir. Akıllı geçişte
//! ([`attach_blend`]) gelen şarkı öncekiyle üst üste biner; çalan şarkı geçişin ortasında değişir.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::session::{NextAnalysis, NextPlan, Segment, SharedState};
use super::track_analysis::AnalysisContext;
use super::{Analysis, Player};
use crate::analysis::spectrogram::{Spectrogram, FRAMES_PER_SECOND};
use crate::audio::crossfade::planned::{scale_for_speed, EnginePlan};
use crate::audio::crossfade::TempoMatch;
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::output::{OutputMode, OutputSpec};
use crate::audio::resample::Converter;
use crate::audio::transition_plan::{plan_transition, PlanConfig, PlanInput};

/// Sıradaki (ya da boşluksuz geçişle devralınan) şarkının analizi, oynatıcı kilidi dışında başlatılmak üzere
/// ([`Player::begin_next`], [`Player::take_adopt_job`]).
pub struct NextAnalysisJob {
    path: PathBuf,
    context: AnalysisContext,
    after: Option<Arc<Spectrogram>>,
}

impl NextAnalysisJob {
    pub(super) fn new(
        path: &Path,
        context: &AnalysisContext,
        after: Option<Arc<Spectrogram>>,
    ) -> Self {
        Self {
            path: path.to_path_buf(),
            context: context.clone(),
            after,
        }
    }

    /// Analizi başlatır (önbellekten okur ya da arka planda hesaplar); oynatıcı kilidi **olmadan** çağrılır. Davul
    /// vuruşları da burada okunur.
    pub fn start(self) -> PreparedNext {
        let analysis = Analysis::start(&self.path, &self.context, self.after);
        PreparedNext {
            path: self.path,
            analysis,
        }
    }
}

/// Kilit dışında başlatılmış şarkı analizi ([`Player::finish_next`] ya da [`Player::finish_adopt`] yerleştirir).
pub struct PreparedNext {
    pub(super) path: PathBuf,
    pub(super) analysis: Option<Analysis>,
}

impl Player {
    /// Boşluksuz geçiş için sıradaki şarkıyı bildirir (`None`: sıra yok); testler. Programda analiz oynatıcı kilidi
    /// dışında başlatılır ([`Self::begin_next`], `commands::set_next_track`).
    #[cfg(test)]
    pub fn set_next(&mut self, path: Option<PathBuf>) {
        self.set_next_from(path, false);
    }

    /// [`Self::set_next`]; `auto_dj`: sıradaki şarkı Otomatik DJ setinin şarkısı. Testler: üç adım art arda.
    #[cfg(test)]
    pub fn set_next_from(&mut self, path: Option<PathBuf>, auto_dj: bool) {
        if let Some(job) = self.begin_next(path, auto_dj) {
            self.finish_next(job.start());
        }
    }

    /// Boşluksuz geçiş için sıradaki şarkıyı bildirir (`None`: sıra yok); çalan şarkı bitince ses akışı kesilmeden bu
    /// şarkıyla devam eder. `auto_dj`: sıradaki şarkı Otomatik DJ setinin (DJ'in koyduğu) şarkısı; dinleme günlüğü o
    /// şarkı duyulunca başlangıcını `AutoDj` yazar (bkz. `listening` modül başı).
    ///
    /// Oynatıcı kilidi altında çağrılır ve analiz başlatmaz: analizi gerekiyorsa döner. Analiz önbelleğinin okunması
    /// (kareler, davul vuruşları; kütüphane taraması veritabanını tutuyorsa 5 sn'ye kadar) ya da önbellekte yoksa
    /// dosyanın açılması kilit dışında yapılır ([`NextAnalysisJob::start`]), sonuç [`Self::finish_next`] ile yerleşir.
    pub fn begin_next(&mut self, path: Option<PathBuf>, auto_dj: bool) -> Option<NextAnalysisJob> {
        // Önceki bildirimle akışa girmiş ve duyulmuş şarkı varsa bayrak değişmeden önce yazılır.
        self.sync_listening();
        self.listen.note_next(path.as_deref(), auto_dj);
        // Oturuma her zaman yazılır: boşluksuz geçişte çözme iş parçacığı sıradakini aldı
        // (`take_next`); aynı şarkı yeniden bildirilince yine sıraya girmeli (hata avı A4).
        // Ancak çözme onu aldıysa ve henüz duyulmadıysa (geçiş açıkken bu pencere N + 2 sn) şarkı
        // akışta zaten var: yeniden bildirmek onu iki kez çaldırırdı. Sıradakini arayüz o şarkı
        // duyulunca (`gaplessCount`) yeniden bildirir.
        if let Some(session) = &self.session {
            let shared = &session.shared;
            let in_stream = path.as_deref().is_some_and(|p| shared.taken_unheard(p));
            shared.set_next(if in_stream { None } else { path.clone() });
        }
        if self.next_path != path {
            self.next_path = path.clone();
            if self.next_analysis.as_ref().map(|a| &a.path) != path.as_ref() {
                self.next_analysis = None;
            }
        }
        // Analizi gerekir mi? Aynı yol yeniden bildirilse de: başka şarkı açılınca sıradakinin analizi atılır
        // (`begin_transition`), yol ise kalır. Analizi varsa, şarkı zaten çalıyorsa ya da analizi kilit dışında
        // başlatılıyorsa (sıradaki ya da devralınan olarak) gerekmez.
        let job = path.as_ref().and_then(|p| {
            let have = self.next_analysis.as_ref().is_some_and(|a| &a.path == p)
                || self.analysis.as_ref().is_some_and(|a| &a.path == p)
                || self.next_pending.as_ref() == Some(p)
                || self.adopt_pending.as_ref() == Some(p);
            (!have).then(|| {
                self.next_pending = Some(p.clone());
                // Sıradaki şarkı, çalanın analizi bitince analiz edilir.
                NextAnalysisJob {
                    path: p.clone(),
                    context: self.analysis_context.clone(),
                    after: self.analysis.as_ref().map(|a| Arc::clone(&a.spectrogram)),
                }
            })
        });
        self.share_next_analysis();
        job
    }

    /// Kilit dışında başlatılan sıradaki şarkı analizini yerleştirir. Arada sıradaki değiştiyse (başka şarkı
    /// bildirildi), aynı şarkının analizi zaten varsa ya da şarkı boşluksuz geçişle çalmaya başladıysa (analizi
    /// [`Self::adopt_analysis`] kurdu) sonuç atılır: analiz iptal edilir, iş parçacığı beklenmez.
    pub fn finish_next(&mut self, prepared: PreparedNext) {
        let PreparedNext { path, analysis } = prepared;
        if self.next_pending.as_ref() == Some(&path) {
            self.next_pending = None;
        }
        let wanted = self.next_path.as_ref() == Some(&path)
            && self.next_analysis.is_none()
            && self.analysis.as_ref().is_none_or(|a| a.path != path);
        if wanted {
            self.next_analysis = analysis;
            self.share_next_analysis();
        }
    }

    /// Sıradaki şarkının analizini oturuma verir: akıllı geçişte çözme iş parçacığı gelen şarkının
    /// ses yüksekliğini karışıma buradan katar (aynı şarkı art arda çalınıyorsa çalanınki).
    pub(super) fn share_next_analysis(&self) {
        let Some(session) = &self.session else {
            return;
        };
        let next = self.next_path.as_ref().and_then(|path| {
            self.analysis_for(path)
                .map(|a| (path.clone(), Arc::clone(&a.spectrogram)))
        });
        session.shared.set_next_analysis(next);
    }

    /// Planlı geçiş (P4b): çalan (çözülen) şarkıyla sıradaki şarkının analizi hazırsa geçiş planını
    /// yapar ve çözme iş parçacığına verir; hazır değilse ya da geçiş kapalıysa plan yoktur
    /// (bekletmeli düz geçiş). Durum sorgusunda çağrılır; girdiler değişmedikçe iş yapmaz.
    pub(super) fn refresh_plan(&mut self) {
        // Girdiler değişmediyse (çoğu çağrı) hiçbir şey kopyalanmaz.
        let key = self.plan_parts(|parts| match parts {
            None => Some(None),
            Some(parts) if self.planned_for.as_ref().is_some_and(|k| k.matches(&parts)) => None,
            Some(parts) => Some(Some(parts.to_key())),
        });
        let Some(key) = key else {
            return;
        };
        if key == self.planned_for {
            return;
        }
        self.planned_for = key.clone();
        let Some(session) = &self.session else {
            return;
        };
        let plan = key.and_then(|key| self.make_plan(&key));
        session.shared.set_next_plan(plan);
    }

    /// Planın girdileri (ödünç, kopyasız): şarkı çifti, giden şarkının hızı, iki analizin
    /// sürümleri ve hız eşlemenin yolu. Geçiş kapalıyken, bit-perfect'te ya da analiz bitmediyse `None`.
    fn plan_parts<R>(&self, f: impl FnOnce(Option<PlanParts<'_>>) -> R) -> R {
        let Some(session) = self.session.as_ref() else {
            return f(None);
        };
        if !self.crossfade.active() || session.path.bit_perfect {
            return f(None);
        }
        let Ok(segments) = session.shared.segments.lock() else {
            return f(None);
        };
        let (Some(last), Some(to)) = (segments.last(), self.next_path.as_deref()) else {
            return f(None);
        };
        let from = last.info.path.as_path();
        let (Some(a), Some(b)) = (self.analysis_for(from), self.analysis_for(to)) else {
            return f(None);
        };
        let ready = |a: &Analysis| {
            let s = &a.spectrogram;
            s.is_settled()
                && !s.is_truncated()
                && s.song_map().is_some()
                && s.beat_grid().is_some()
                && s.measured_loudness().is_some()
        };
        if !ready(a) || !ready(b) {
            return f(None);
        }
        let revisions = |a: &Analysis| {
            (
                a.spectrogram.rhythm_revision(),
                a.spectrogram.imported_revision(),
            )
        };
        f(Some(PlanParts {
            from,
            to,
            from_speed_bits: last.speed.to_bits(),
            from_duration_bits: last.info.duration_secs.map(f64::to_bits),
            revisions: (revisions(a), revisions(b)),
            tempo: self.crossfade.tempo_match(),
        }))
    }

    fn make_plan(&self, key: &PlanKey) -> Option<NextPlan> {
        let (a, b) = (
            &self.analysis_for(&key.from)?.spectrogram,
            &self.analysis_for(&key.to)?.spectrogram,
        );
        let speed = f64::from_bits(key.from_speed_bits);
        let input = |s: &Spectrogram, duration: Option<f64>| {
            let loudness = s.measured_loudness().flatten();
            let (map, grid) = (s.song_map()?, s.beat_grid()?);
            Some(PlanInput::from_analysis(
                &map,
                &grid,
                duration.unwrap_or(s.ready_frames() as f64 / FRAMES_PER_SECOND),
                loudness.map(|l| l.integrated_lufs),
            ))
        };
        let out = scale_for_speed(
            &input(a, key.from_duration_bits.map(f64::from_bits))?,
            speed,
        );
        let inc = input(b, None)?;
        let plan = plan_transition(&out, &inc, PlanConfig::for_tempo(key.tempo));
        Some(NextPlan {
            from: key.from.clone(),
            to: key.to.clone(),
            plan: EnginePlan::from_plan(&plan, speed)?,
            tempo: key.tempo,
        })
    }
}

/// [`Player::refresh_plan`]'in girdileri: aynıysa plan yeniden yapılmaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlanKey {
    from: PathBuf,
    to: PathBuf,
    from_speed_bits: u64,
    from_duration_bits: Option<u64>,
    /// Her analiz için (ritim sürümü, içe aktarılan harita sürümü).
    revisions: ((u64, u64), (u64, u64)),
    /// Hız eşlemenin yolu: sınırı belirler (varispeed %2, germe %4); değişince yeniden planlanır.
    tempo: TempoMatch,
}

/// [`PlanKey`]'in ödünç hali (her durum sorgusunda kopyasız karşılaştırmak için).
struct PlanParts<'a> {
    from: &'a Path,
    to: &'a Path,
    from_speed_bits: u64,
    from_duration_bits: Option<u64>,
    revisions: ((u64, u64), (u64, u64)),
    tempo: TempoMatch,
}

impl PlanParts<'_> {
    fn to_key(&self) -> PlanKey {
        PlanKey {
            from: self.from.to_path_buf(),
            to: self.to.to_path_buf(),
            from_speed_bits: self.from_speed_bits,
            from_duration_bits: self.from_duration_bits,
            revisions: self.revisions,
            tempo: self.tempo,
        }
    }
}

impl PlanKey {
    fn matches(&self, parts: &PlanParts<'_>) -> bool {
        self.from == parts.from
            && self.to == parts.to
            && self.from_speed_bits == parts.from_speed_bits
            && self.from_duration_bits == parts.from_duration_bits
            && self.revisions == parts.revisions
            && self.tempo == parts.tempo
    }
}

impl SharedState {
    pub(super) fn set_next(&self, path: Option<PathBuf>) {
        if let Ok(mut next) = self.next_path.lock() {
            *next = path;
        }
    }

    /// Planlı geçiş için şarkı çiftinin planı (`None`: plan yok, bekletmeli düz geçiş).
    pub(super) fn set_next_plan(&self, plan: Option<NextPlan>) {
        if let Ok(mut slot) = self.next_plan.lock() {
            *slot = plan;
        }
    }

    /// `from` → `to` çiftinin planı; oynatıcı başka bir çift için yazdıysa `None`.
    #[cfg(test)]
    pub(super) fn next_plan_for(&self, from: &Path, to: &Path) -> Option<EnginePlan> {
        self.next_plan_with_tempo(from, to).map(|(plan, _)| plan)
    }

    /// [`Self::next_plan_for`] ve planın yapıldığı hız yolu (tek okumada).
    pub(super) fn next_plan_with_tempo(
        &self,
        from: &Path,
        to: &Path,
    ) -> Option<(EnginePlan, TempoMatch)> {
        let slot = self.next_plan.lock().ok()?;
        slot.as_ref()
            .filter(|p| p.from == from && p.to == to)
            .map(|p| (p.plan, p.tempo))
    }

    /// Sıradaki şarkının yolu (almadan).
    pub(super) fn peek_next(&self) -> Option<PathBuf> {
        self.next_path.lock().ok().and_then(|next| next.clone())
    }

    /// Alınmış ama akışa eklenmemiş sıradakini geri koyar (planlı geçiş başlayamadı).
    pub(super) fn give_back_next(&self, path: PathBuf) {
        self.set_next(Some(path));
        self.next_attaching.store(false, Ordering::Release);
    }

    pub(super) fn set_next_analysis(&self, analysis: Option<(PathBuf, Arc<Spectrogram>)>) {
        if let Ok(mut next) = self.next_analysis.lock() {
            *next = NextAnalysis(analysis);
        }
    }

    /// `path`'in (sıradaki şarkının) analizi; oynatıcı başka bir şarkıyı bildirdiyse `None`.
    pub(super) fn next_analysis_for(&self, path: &Path) -> Option<Arc<Spectrogram>> {
        let next = self.next_analysis.lock().ok()?;
        next.0
            .as_ref()
            .filter(|(p, _)| p == path)
            .map(|(_, analysis)| Arc::clone(analysis))
    }

    pub(super) fn take_next(&self) -> Option<PathBuf> {
        let taken = self.next_path.lock().ok().and_then(|mut n| n.take());
        if taken.is_some() {
            if let Ok(mut last) = self.last_taken.lock() {
                last.clone_from(&taken);
            }
        }
        taken
    }

    /// Sıradaki şarkı çözme iş parçacığınca alındı ve o an duyuluyor (ya da açılamadı): oynatıcının
    /// bildirdiği sıradaki artık eskidir. Alınıp henüz akışa eklenmediyse ya da duyulmadıysa `false`.
    pub(super) fn next_consumed(&self) -> bool {
        let taken = self.next_path.lock().is_ok_and(|next| next.is_none())
            && !self.next_attaching.load(Ordering::Acquire);
        let segments = self.segments.lock().map_or(0, |segments| segments.len());
        taken
            && self
                .now_playing_index()
                .is_some_and(|index| index + 1 >= segments)
    }

    /// Çözme iş parçacığının en son aldığı şarkı, henüz duyulmadıysa (açılıyor ya da akışa eklendi
    /// ama "çalan şarkı" olmadı). `last_taken` duyulduktan sonra da durur; duyulup duyulmadığına
    /// `next_attaching` (henüz akışa eklenmedi) ve çalan bölümün sırası bakar.
    pub(super) fn unheard_taken(&self) -> Option<PathBuf> {
        let taken = self
            .last_taken
            .lock()
            .ok()
            .and_then(|taken| taken.clone())?;
        // `take_next` önce `last_taken`ı yazar, sonra `next_attaching`i kurar; sonra çözme şarkıyı
        // `segments`e ekler. Okuma sırası yazmanın tersidir: `next_attaching` ÖNCE okunur. Önce
        // `segments` okunsaydı eski uzunluk + kalkmış bayrak birleşip alınmış şarkı mikrosaniyelik
        // bir aralıkta "duyulmuş" sayılırdı.
        let attaching = self.next_attaching.load(Ordering::Acquire);
        let segments = self.segments.lock().map_or(0, |segments| segments.len());
        let unheard = attaching
            || self
                .now_playing_index()
                .is_some_and(|index| index + 1 < segments);
        unheard.then_some(taken)
    }

    /// `path` çözme iş parçacığının en son aldığı şarkı mı ve henüz duyulmadı mı?
    pub(super) fn taken_unheard(&self, path: &Path) -> bool {
        self.unheard_taken().as_deref() == Some(path)
    }

    /// `path` oturumun son şarkısı mı ve boşluksuz geçişle akışa eklenip (çözme iş parçacığının son
    /// aldığı) çalınmış mı? Oturumun ilk şarkısı değil: o hep `last_taken` dışındadır.
    pub(super) fn attached_last(&self, path: &Path) -> bool {
        let taken = self
            .last_taken
            .lock()
            .is_ok_and(|taken| taken.as_deref() == Some(path));
        taken
            && self.segments.lock().is_ok_and(|segments| {
                segments.len() > 1 && segments.last().is_some_and(|s| s.info.path == path)
            })
    }

    pub(super) fn push_segment(&self, segment: Segment) {
        if let Ok(mut segments) = self.segments.lock() {
            segments.push(segment);
        }
    }
}

/// Sıradaki şarkıyı açar. Sıra yoksa, açılamazsa ya da akışa uymuyorsa `None` (şarkı
/// normal biçimde biter).
pub(super) fn open_next(shared: &SharedState, spec: OutputSpec) -> Option<Decoder> {
    let path = shared.take_next()?;
    // Alındı ama akışta değil: bu arada sarılırsa sıradaki "çalındı" sayılmasın (`next_consumed`).
    shared.next_attaching.store(true, Ordering::Release);
    let decoder = open_checked(&path, spec);
    if decoder.is_none() {
        shared.next_attaching.store(false, Ordering::Release);
    }
    decoder
}

/// Sıradakini açar; akışa uymuyorsa `None`.
fn open_checked(path: &Path, spec: OutputSpec) -> Option<Decoder> {
    let decoder = Decoder::open(path).ok()?;
    let info = decoder.info();
    if Converter::output_channels(info.channels) != spec.channels {
        return None;
    }
    // Bit-perfect akış şarkının kendi hızında açıldı: hızı farklı şarkı dönüştürülmez,
    // oturum biter ve sıradaki şarkı kendi hızında yeni bir akışla açılır.
    if matches!(spec.mode, OutputMode::Exclusive(_)) && info.sample_rate != spec.sample_rate {
        return None;
    }
    // Aygıtın özel mod biçiminden derin şarkı orada bit bit aynı çıkamaz (ilk şarkıdaki denetim,
    // `bit_perfect::output_mode`): oturum biter, sıradaki kendi biçiminde açılır (Denetim 3, RTS-03).
    if let OutputMode::Exclusive(format) = spec.mode {
        if decoder
            .source_bits()
            .is_some_and(|bits| bits > u32::from(format.valid_bits))
        {
            return None;
        }
    }
    Some(decoder)
}

/// Sıradaki şarkıyı oturuma ekler: çıkış akışında `first_output_frame` karesinde başlar.
pub(super) fn attach_next(
    shared: &SharedState,
    spec: OutputSpec,
    info: TrackInfo,
    first_output_frame: u64,
) {
    shared.push_segment(Segment {
        rate_ratio: f64::from(info.sample_rate) / f64::from(spec.sample_rate),
        info,
        first_output_frame,
        start_frame: 0,
        speed: 1.0,
    });
    shared.next_attaching.store(false, Ordering::Release);
    // Eşitleme kazancı tam bu karede yeni şarkınınkine geçer (ölçümünü oynatıcı yazar).
    shared.controls.levels.begin_track(first_output_frame);
}

/// Akıllı geçiş: sıradaki şarkıyı oturuma üst üste binmiş olarak ekler. Gelen şarkı çıkış akışında
/// `overlap_start` karesinde başlar ama "çalan şarkı" `switch_frame` karesinde (geçişin ortasında)
/// olur: konum, durum ve görseller oradan itibaren gelen şarkıyı gösterir. Eşitleme kazancı da o
/// karede, karışımın oranıyla değişir ([`crate::audio::normalize::TrackLevels::begin_blend`]).
///
/// Planlı geçişte gelen şarkı kendi giriş noktasından (`seek_frame`, şarkı karesi) ve `speed` kat
/// hızla çalınır: konum `seek_frame + (kare − başlangıç) · şarkı hızı · speed / aygıt hızı`
/// (şarkı zamanı; hızlı çalınan şarkıda da süre ve konum şarkının kendi zamanıdır). Düz geçişte
/// `seek_frame` 0, `speed` 1.
pub(super) fn attach_blend(
    shared: &SharedState,
    spec: OutputSpec,
    info: TrackInfo,
    overlap_start: u64,
    switch_frame: u64,
    seek_frame: u64,
    speed: f64,
) {
    let rate_ratio = f64::from(info.sample_rate) * speed / f64::from(spec.sample_rate);
    let start_frame = seek_frame
        + (switch_frame.saturating_sub(overlap_start) as f64 * rate_ratio).round() as u64;
    shared.push_segment(Segment {
        rate_ratio,
        info,
        first_output_frame: switch_frame,
        start_frame,
        speed,
    });
    shared.next_attaching.store(false, Ordering::Release);
    shared.controls.levels.begin_blend(switch_frame);
}
