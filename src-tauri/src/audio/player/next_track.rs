//! Boşluksuz geçiş: sıradaki şarkının bildirilmesi (analizi şimdiden başlar), çözme iş
//! parçacığının şarkı bitince onu açması ve aynı oturuma yeni bir şarkı ([`Segment`]) olarak
//! eklemesi. Ses akışı kesilmez; eşitleme kazancı tam şarkı sınırında değişir. Akıllı geçişte
//! ([`attach_blend`]) gelen şarkı öncekiyle üst üste biner; çalan şarkı geçişin ortasında değişir.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::session::{NextAnalysis, Segment, SharedState};
use super::{Analysis, Player};
use crate::analysis::spectrogram::Spectrogram;
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::output::{OutputMode, OutputSpec};
use crate::audio::resample::Converter;

impl Player {
    /// Boşluksuz geçiş için sıradaki şarkıyı bildirir (`None`: sıra yok).
    /// Çalan şarkı bitince ses akışı kesilmeden bu şarkıyla devam eder; analizi de
    /// şimdiden başlar.
    pub fn set_next(&mut self, path: Option<PathBuf>) {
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
            self.next_analysis = match &path {
                Some(p) if self.next_analysis.as_ref().is_some_and(|a| &a.path == p) => {
                    self.next_analysis.take()
                }
                Some(p) if self.analysis.as_ref().is_none_or(|a| &a.path != p) => {
                    // Sıradaki şarkı, çalanın analizi bitince analiz edilir.
                    let current = self.analysis.as_ref().map(|a| Arc::clone(&a.spectrogram));
                    Analysis::start(p, &self.analysis_context, current)
                }
                _ => None,
            };
        }
        self.share_next_analysis();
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
}

impl SharedState {
    pub(super) fn set_next(&self, path: Option<PathBuf>) {
        if let Ok(mut next) = self.next_path.lock() {
            *next = path;
        }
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

    /// `path` çözme iş parçacığının en son aldığı şarkı mı ve henüz duyulmadı mı (açılıyor ya da
    /// akışa eklendi ama "çalan şarkı" olmadı)?
    pub(super) fn taken_unheard(&self, path: &Path) -> bool {
        if !self
            .last_taken
            .lock()
            .is_ok_and(|taken| taken.as_deref() == Some(path))
        {
            return false;
        }
        let segments = self.segments.lock().map_or(0, |segments| segments.len());
        self.next_attaching.load(Ordering::Acquire)
            || self
                .now_playing_index()
                .is_some_and(|index| index + 1 < segments)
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
    });
    shared.next_attaching.store(false, Ordering::Release);
    // Eşitleme kazancı tam bu karede yeni şarkınınkine geçer (ölçümünü oynatıcı yazar).
    shared.controls.levels.begin_track(first_output_frame);
}

/// Akıllı geçiş: sıradaki şarkıyı oturuma üst üste binmiş olarak ekler. Gelen şarkı çıkış akışında
/// `overlap_start` karesinde başlar ama "çalan şarkı" `switch_frame` karesinde (geçişin ortasında)
/// olur: konum, durum ve görseller oradan itibaren gelen şarkıyı gösterir. Eşitleme kazancı da o
/// karede, karışımın oranıyla değişir ([`crate::audio::normalize::TrackLevels::begin_blend`]).
pub(super) fn attach_blend(
    shared: &SharedState,
    spec: OutputSpec,
    info: TrackInfo,
    overlap_start: u64,
    switch_frame: u64,
) {
    let rate_ratio = f64::from(info.sample_rate) / f64::from(spec.sample_rate);
    let start_frame =
        (switch_frame.saturating_sub(overlap_start) as f64 * rate_ratio).round() as u64;
    shared.push_segment(Segment {
        rate_ratio,
        info,
        first_output_frame: switch_frame,
        start_frame,
    });
    shared.next_attaching.store(false, Ordering::Release);
    shared.controls.levels.begin_blend(switch_frame);
}
