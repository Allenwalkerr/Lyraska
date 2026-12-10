//! Çalan ve sıradaki şarkının analizi: önbellekten okunur ya da arka planda başlatılır,
//! eskiyen parçası yenilenir; içe aktarılmış harita analizin önüne geçer. Oynatıcı analizi
//! boşluksuz geçişte sıradaki şarkınınkine geçirir; şarkının yapısı ve tonu buradan okunur.
//!
//! "Davul paketi"nin vuruşları (Görsel Yönetmen nabzın türünü onlardan seçer) yalnızca önbellekten
//! okunur: şarkının davul parçası henüz hesaplanmadıysa ya da paket yoksa yok sayılır; oynatıcı
//! davul analizini hiç beklemez, başlatmaz (arka plan analizi hesaplar). Davul sorgusu (SQLite) **oynatıcı kilidi
//! altında yapılmaz**: şarkı açılırken hazırlıkta ([`Player::prepare`]) ve sıradaki şarkı bildirilince
//! ([`Player::begin_next`], `NextAnalysisJob::start`) kilit dışında okunur; boşluksuz geçişin yedek yolu
//! ([`Player::adopt_analysis`]) da analizi kilit dışında başlatır ([`Player::take_adopt_job`]). Şarkı
//! çalarken kayıtlar değişirse (arka plan davulu bitirdi, paket kaldırıldı: [`drums::generation`]) de öyle: görsel
//! kare kilit altında yalnızca neyin okunacağını seçer ([`Player::drum_refresh`]), sorgu ve koreografi kilit
//! dışında ([`DrumRefresh::apply`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::next_track::{NextAnalysisJob, PreparedNext};
use super::Player;
use crate::analysis::background::ForegroundGuard;
use crate::analysis::cache::{AnalysisCache, CachedAnalysis, FileStamp};
use crate::analysis::drums::{self, DrumHits};
use crate::analysis::map_file::MapStore;
use crate::analysis::spectrogram::{self, Spectrogram};
use crate::audio::decode::{self, Decoder};
use crate::diagnostics;

/// Bir şarkının arka planda süren (ya da biten) spektrum analizi.
pub(super) struct Analysis {
    pub(super) path: PathBuf,
    pub(super) spectrogram: Arc<Spectrogram>,
    pub(super) thread: Option<JoinHandle<()>>,
    /// Vuruşları okunduğunda davul kayıtlarının değişim sayısı ([`drums::generation`]); `None`: henüz okunmadı
    /// (okuma başarısız oldu ya da analiz önbelleği bağlı değil).
    drums_generation: Option<u64>,
}

/// Analizlerin ortak bağlamı: önbellek ve oynatıcının süren analiz sayacı
/// (arka plan analizi bu sayaç sıfırdan büyükken bekler).
#[derive(Clone, Default)]
pub(super) struct AnalysisContext {
    pub(super) cache: Option<Arc<AnalysisCache>>,
    pub(super) foreground: Arc<AtomicUsize>,
    /// İçe aktarılan şarkı haritaları: şarkının analizi kurulurken uygulanır.
    pub(super) maps: Option<Arc<MapStore>>,
}

impl Analysis {
    /// Şarkının analizini başlatır. Önbellekte geçerli kaydı varsa anında hazırdır.
    /// `after` verilirse (sıradaki şarkı) o analiz bitene kadar bekler: önce çalan şarkı.
    /// Şarkıya içe aktarılmış bir harita varsa (dosyası değişmediyse) analizin önüne geçer.
    /// Davul vuruşları da okunur: oynatıcı kilidi **dışında** çağrılır ([`Player::prepare`]).
    pub(super) fn start(
        path: &Path,
        context: &AnalysisContext,
        after: Option<Arc<Spectrogram>>,
    ) -> Option<Self> {
        let analysis = Self::start_analysis(path, context, after)?;
        if let Some(imported) = context.maps.as_ref().and_then(|maps| maps.load(path)) {
            let (grid, map) = imported.map.rhythm();
            analysis
                .spectrogram
                .set_imported(grid, map, imported.map.musical_key());
        }
        Some(analysis)
    }

    fn start_analysis(
        path: &Path,
        context: &AnalysisContext,
        after: Option<Arc<Spectrogram>>,
    ) -> Option<Self> {
        let stamp = FileStamp::of(path);
        let (drums, drums_generation) = match context.cache.as_deref() {
            Some(cache) => {
                // Sayaç okumadan önce: arada yazılan kayıt bir sonraki karede yeniden okunur, kaçmaz.
                let generation = drums::generation();
                match cached_drums(cache, path) {
                    Ok(drums) => (drums, Some(generation)),
                    // Okunamadı: hiç okunmamış sayılır, analiz bitince ilk karede kilit dışında yeniden okunur.
                    Err(()) => (None, None),
                }
            }
            None => (None, None),
        };
        if let (Some(cache), Some(stamp)) = (&context.cache, stamp) {
            let cached = match cache.load(path, stamp) {
                Ok(cached) => cached,
                Err(e) => {
                    diagnostics::error(&e.to_string());
                    None
                }
            };
            if let Some(cached) = cached {
                // Kareler eski, kaymış sesten mi hesaplandı? MP3'ün LAME kırpması eklendiğinden beri (zaman
                // çizgisi) kaydedilmemişse ve dosya gerçekten etkileniyorsa (kütüphane dışı dosya göç 19'un
                // yeniden okumasına uğramaz) önbellek atlanıp baştan analiz edilir. Dosya açılamıyorsa karar
                // verilemez: önbellek olduğu gibi kullanılır, sonra yeniden denenir.
                let affected = if cached.timeline < decode::TIMELINE {
                    match decode::legacy_timeline_shift(path) {
                        Ok(Some(_)) => true,
                        Ok(None) => {
                            let _ = cache.touch_timeline(path, stamp);
                            false
                        }
                        Err(_) => false,
                    }
                } else {
                    false
                };
                if !affected {
                    if !cached.stale.any() {
                        return Some(Self {
                            path: path.to_path_buf(),
                            spectrogram: Spectrogram::from_saved_with_drums(cached.saved, drums),
                            thread: None,
                            drums_generation,
                        });
                    }
                    // Bir parçası eskimiş (ör. ritim hesabı değişti): kareler hemen kullanılır,
                    // yalnızca eskiyen parça yeniden hesaplanır.
                    return Self::refresh(
                        path,
                        cached,
                        context,
                        after,
                        stamp,
                        (drums, drums_generation),
                    );
                }
            }
        }
        let decoder = Decoder::open(path).ok()?;
        let spectrogram = Spectrogram::new();
        // Analiz iş parçacığından önce: koreografi analiz bitince davulla kurulur.
        spectrogram.set_drums(drums);
        // Ses yüksekliği ayrı, hızlı bir geçişle ölçülür: eşitleme kazancı çoğu zaman
        // ilk sesten önce bilinir (tam analiz birkaç saniye sürer).
        if let Ok(quick) = Decoder::open(path) {
            let target = Arc::clone(&spectrogram);
            let _ = std::thread::Builder::new()
                .name("lyraska-olcum".to_owned())
                .spawn(move || spectrogram::measure_loudness(quick, &target));
        }
        let target = Arc::clone(&spectrogram);
        let busy = ForegroundGuard::new(&context.foreground);
        let cache = context.cache.clone();
        let file = path.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("lyraska-analiz".to_owned())
            .spawn(move || {
                let _busy = busy;
                if let Some(first) = after {
                    while !first.is_settled() && !target.is_cancelled() {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                spectrogram::analyze(decoder, &target);
                if let (Some(cache), Some(stamp), Some(saved)) = (cache, stamp, target.saved()) {
                    if let Err(e) = cache.store(&file, stamp, &saved) {
                        diagnostics::error(&e.to_string());
                    }
                }
            })
            .ok()?;
        Some(Self {
            path: path.to_path_buf(),
            spectrogram,
            thread: Some(thread),
            drums_generation,
        })
    }
}

impl Analysis {
    /// Önbellekteki kaydın eskimiş parçalarını ayrı iş parçacığında yeniler ve saklar
    /// ([`spectrogram::refresh_paced`]).
    pub(super) fn refresh(
        path: &Path,
        cached: CachedAnalysis,
        context: &AnalysisContext,
        after: Option<Arc<Spectrogram>>,
        stamp: FileStamp,
        (drums, drums_generation): (Option<Arc<DrumHits>>, Option<u64>),
    ) -> Option<Self> {
        let spectrogram = Spectrogram::new();
        spectrogram.set_drums(drums);
        let target = Arc::clone(&spectrogram);
        // Kareler önbellekten hemen: görseller iş parçacığının başlamasını (ya da çalan şarkının
        // analizinin bitmesini) beklemez.
        spectrogram::publish_cached(&target, &cached);
        let busy = ForegroundGuard::new(&context.foreground);
        let cache = context.cache.clone();
        let file = path.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("lyraska-analiz".to_owned())
            .spawn(move || {
                let _busy = busy;
                if let Some(first) = after {
                    while !first.is_settled() && !target.is_cancelled() {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                let mut open = || Decoder::open(&file).ok();
                if !spectrogram::refresh_paced(
                    cached,
                    &mut open,
                    &target,
                    &mut || {},
                    crate::analysis::lyrics_model::window_threads(),
                ) {
                    return;
                }
                if let (Some(cache), Some(saved)) = (cache, target.saved()) {
                    if let Err(e) = cache.store(&file, stamp, &saved) {
                        diagnostics::error(&e.to_string());
                    }
                }
            })
            .ok()?;
        Some(Self {
            path: path.to_path_buf(),
            spectrogram,
            thread: Some(thread),
            drums_generation,
        })
    }
}

/// Okuması başarısız olan vuruşların yeniden denenmesine kadar geçen süre: veritabanı meşgulse her karede sorgu
/// açılmasın.
const DRUM_RETRY_DELAY: Duration = Duration::from_secs(2);

/// Şarkının önbellekteki davul vuruşları ("Davul paketi"): yalnızca ağ çalışmışsa
/// ([`drums::Status::Done`]); kayıt yoksa, eskiyse ya da şarkı atlandıysa `Ok(None)`. Okunamazsa (veritabanı
/// meşgul) hata günlüğe yazılır ve `Err` döner: elde olan vuruşlar silinmez, okuma sonra yeniden denenir. Paket
/// kaldırılınca kayıtlar silinir ([`drums::clear`]), ayrıca paket denetimi gerekmez.
fn cached_drums(cache: &AnalysisCache, path: &Path) -> Result<Option<Arc<DrumHits>>, ()> {
    #[cfg(test)]
    DRUM_READS.with(|reads| reads.set(reads.get() + 1));
    #[cfg(test)]
    if FAIL_DRUM_READS.with(|fail| fail.get()) {
        return Err(());
    }
    let Some(stamp) = FileStamp::of(path) else {
        return Ok(None);
    };
    match drums::load(cache, path, stamp) {
        Ok(Some((drums::Status::Done, hits))) => Ok(Some(Arc::new(hits))),
        Ok(_) => Ok(None),
        Err(e) => {
            diagnostics::error(&e.to_string());
            Err(())
        }
    }
}

/// Davul kayıtları değişince çalan ve sıradaki şarkının vuruşlarının yeniden okunması: oynatıcı kilidi altında
/// hazırlanır ([`Player::drum_refresh`]), kilit dışında yapılır ([`Self::apply`]). Her okuma kendi şarkısının analizini
/// (`Arc`) taşır: arada şarkı değişse de sonuç başka şarkıya uygulanmaz.
pub struct DrumRefresh {
    cache: Arc<AnalysisCache>,
    reads: Vec<DrumRead>,
}

/// Bir şarkının okunacak vuruşları: hangi analize, kayıtların hangi değişiminde.
struct DrumRead {
    path: PathBuf,
    spectrogram: Arc<Spectrogram>,
    generation: u64,
}

/// Okunmuş, henüz uygulanmamış vuruşlar (`Err`: okunamadı).
pub(super) struct LoadedDrums {
    spectrogram: Arc<Spectrogram>,
    generation: u64,
    drums: Result<Option<Arc<DrumHits>>, ()>,
}

impl DrumRefresh {
    /// Vuruşları önbellekten okur ve uygular (koreografi yenilenir). Oynatıcı kilidi **olmadan** çağrılır: SQLite
    /// sorgusu ve dosya damgası (kütüphane taraması veritabanını tutuyorsa beklenebilir) görsel kareleri ve komutları
    /// bekletmesin.
    pub fn apply(self) {
        self.apply_at(Instant::now());
    }

    /// [`Self::apply`]; `now`: okunamayan vuruşların yeniden denenme süresi bundan sayılır.
    pub(super) fn apply_at(self, now: Instant) {
        for loaded in self.load() {
            loaded.apply_at(now);
        }
    }

    /// Vuruşları okur (iptal edilmiş, yani artık çalınmayan şarkınınkiler okunmaz).
    pub(super) fn load(self) -> Vec<LoadedDrums> {
        let cache = self.cache;
        self.reads
            .into_iter()
            .filter(|read| !read.spectrogram.is_cancelled())
            .map(|read| LoadedDrums {
                drums: cached_drums(&cache, &read.path),
                spectrogram: read.spectrogram,
                generation: read.generation,
            })
            .collect()
    }
}

impl LoadedDrums {
    /// Vuruşları şarkının analizine verir; daha yeni bir değişimde okunmuş vuruşlar önce geldiyse atılır (`false`).
    /// Okunamadıysa elde olan vuruşlar kalır ve okuma [`DRUM_RETRY_DELAY`] sonra yeniden denenir (`false`).
    #[cfg(test)]
    pub(super) fn apply(self) -> bool {
        self.apply_at(Instant::now())
    }

    fn apply_at(self, now: Instant) -> bool {
        match self.drums {
            Ok(drums) => self.spectrogram.set_drums_at(drums, self.generation),
            Err(()) => {
                self.spectrogram.retry_drums_at(now + DRUM_RETRY_DELAY);
                false
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Bu iş parçacığında yapılan davul sorgusu sayısı (testler: oynatıcı kilidi altında sorgu yok).
    pub(super) static DRUM_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Testler: bu iş parçacığındaki davul sorguları veritabanı hatası verir.
    pub(super) static FAIL_DRUM_READS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Drop for Analysis {
    /// İptal eder ama iş parçacığını **beklemez**: iş parçacığı o anda önbelleğe yazıyorsa
    /// (kütüphane taramasıyla çakışırsa 5 sn'ye kadar) oynatıcı kilidi onu beklemesin; iş
    /// parçacığı iptali ilk dilimde görür ve kendi biter (ANL-06).
    fn drop(&mut self) {
        self.spectrogram.cancel();
        drop(self.thread.take());
    }
}

impl Player {
    /// Analiz önbelleğini bağlar: analizler önce önbellekten okunur, bitenler yazılır.
    pub fn set_analysis_cache(&mut self, cache: Arc<AnalysisCache>) {
        self.analysis_context.cache = Some(cache);
    }

    /// İçe aktarılan şarkı haritalarının deposu (program açılırken).
    pub fn set_map_store(&mut self, store: Arc<MapStore>) {
        self.analysis_context.maps = Some(store);
    }

    /// Analiz önbelleği ve içe aktarılan haritalar (kör geçiş testi çiftini kilit dışında kursun).
    pub fn analysis_sources(&self) -> (Option<Arc<AnalysisCache>>, Option<Arc<MapStore>>) {
        (
            self.analysis_context.cache.clone(),
            self.analysis_context.maps.clone(),
        )
    }

    /// Oynatıcının süren analiz sayacı (arka plan analizi bununla bekler).
    pub fn foreground_analyses(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.analysis_context.foreground)
    }

    /// Analizi verilen şarkınınkine geçirir (boşluksuz geçiş): önceden başlatılmışsa onu kullanır. Yoksa (yedek yol,
    /// sıradaki bildirilmeden geçildi) analiz oynatıcı kilidi altında **başlatılmaz**: analiz önbelleğinin okunması
    /// (kütüphane taraması veritabanını tutuyorsa 5 sn'ye kadar) ya da dosyanın açılması kilit dışında yapılır
    /// ([`Self::take_adopt_job`], [`NextAnalysisJob::start`], [`Self::finish_adopt`]); o şarkı için tek iş çıkar (sıradaki olarak
    /// hazırlanıyorsa o beklenir).
    pub(super) fn adopt_analysis(&mut self, path: &Path) {
        if self.analysis.as_ref().is_some_and(|a| a.path == path) {
            return;
        }
        if self.next_analysis.as_ref().is_some_and(|a| a.path == path) {
            self.analysis = self.next_analysis.take();
            self.adopt_pending = None;
            self.adopt_job = None;
        } else {
            self.analysis = None;
            // Sıradaki olarak analizi zaten kilit dışında hazırlanıyorsa onu bekler: `finish_next` yerleştirince
            // sonraki kare devralır (atılırsa `next_pending` temizlenir, sonraki kare kendi işini çıkarır).
            let preparing = self.next_pending.as_deref() == Some(path);
            if !preparing && self.adopt_pending.as_deref() != Some(path) {
                self.adopt_pending = Some(path.to_path_buf());
                self.adopt_job = Some(NextAnalysisJob::new(path, &self.analysis_context, None));
            }
        }
    }

    /// Boşluksuz geçişle çalmaya başlayan şarkının kilit dışında başlatılacak analizi (yoksa `None`). Görsel karede,
    /// kilit altında [`Self::visual_ahead`]'den sonra alınır.
    pub fn take_adopt_job(&mut self) -> Option<NextAnalysisJob> {
        self.adopt_job.take()
    }

    /// Kilit dışında başlatılan devralınan şarkı analizini yerleştirir. Arada boşluksuz geçiş başka şarkıya geçtiyse ya
    /// da başka şarkı açıldıysa sonuç atılır: analiz iptal edilir, iş parçacığı beklenmez.
    pub fn finish_adopt(&mut self, prepared: PreparedNext) {
        if self.adopt_pending.as_ref() != Some(&prepared.path) {
            return;
        }
        self.adopt_pending = None;
        if self.analysis.is_none() {
            // Aynı şarkının sıradaki olarak hazırlanmış analizi geldiyse o kullanılır: tek kopya kalır.
            self.analysis = match self.next_analysis.take() {
                Some(next) if next.path == prepared.path => Some(next),
                other => {
                    self.next_analysis = other;
                    prepared.analysis
                }
            };
            self.share_next_analysis();
        }
    }

    /// Devralınmayı bekleyen analizi unutur (başka şarkı açılıyor).
    pub(super) fn forget_adopt(&mut self) {
        self.adopt_pending = None;
        self.adopt_job = None;
    }

    /// Davul kayıtları değiştiyse ([`drums::generation`]) ya da vuruşları hiç okunmadıysa çalan ve sıradaki şarkının
    /// vuruşlarının yeniden okunmasını hazırlar; okuma ve koreografinin yenilenmesi oynatıcı kilidi **dışında**
    /// ([`DrumRefresh::apply`]). Her görsel karede kilit altında çağrılır; sayaç aynıysa iki sayı karşılaştırmasıdır.
    /// Analizi tamamen bitmemiş (ritim modeli dahil) şarkıya dokunulmaz: `set_drums` analizle yarışırdı; sayaç geride
    /// kaldığı için sonraki karelerde yeniden denenir. Hazırlanan okuma sayacı ilerletir: aynı değişim iki kez okunmaz.
    /// Okuması başarısız olan şarkı, sayacı ilerlemiş olsa da bir süre sonra yeniden okunur
    /// ([`Spectrogram::drums_retry_due`]).
    pub fn drum_refresh(&mut self) -> Option<DrumRefresh> {
        self.drum_refresh_at(Instant::now())
    }

    /// [`Self::drum_refresh`], `now` anında.
    pub(super) fn drum_refresh_at(&mut self, now: Instant) -> Option<DrumRefresh> {
        let generation = drums::generation();
        let mut reads = Vec::new();
        for analysis in [&mut self.analysis, &mut self.next_analysis]
            .into_iter()
            .flatten()
        {
            let spectrogram = &analysis.spectrogram;
            if spectrogram.is_cancelled() || !spectrogram.is_settled() {
                continue;
            }
            if analysis.drums_generation == Some(generation) && !spectrogram.drums_retry_due(now) {
                continue;
            }
            analysis.drums_generation = Some(generation);
            reads.push(DrumRead {
                path: analysis.path.clone(),
                spectrogram: Arc::clone(spectrogram),
                generation,
            });
        }
        // Önbellek yoksa vuruş da yoktur: okunacak bir şey kalmaz.
        let cache = self.analysis_context.cache.clone()?;
        (!reads.is_empty()).then_some(DrumRefresh { cache, reads })
    }

    /// Testler: [`Self::drum_refresh`] ve hemen ardından [`DrumRefresh::apply`] (programda ikisinin arasında kilit
    /// bırakılır).
    #[cfg(test)]
    pub(super) fn refresh_drums(&mut self) {
        if let Some(refresh) = self.drum_refresh() {
            refresh.apply();
        }
    }

    /// Çalan şarkının analizi (boşluksuz geçişten hemen sonra önceden başlatılan da olabilir).
    pub(super) fn analysis_for(&self, path: &Path) -> Option<&Analysis> {
        [&self.analysis, &self.next_analysis]
            .into_iter()
            .flatten()
            .find(|a| a.path == path)
    }

    /// Çalan şarkının yapısı (analiz bittiyse).
    pub fn song_map(&self) -> Option<Arc<crate::analysis::structure::SongMap>> {
        let (track, _) = self.session.as_ref()?.now_playing();
        self.analysis_for(&track.path)?.spectrogram.song_map()
    }

    /// Çalan şarkının tonu ve tonu farklı bölümleri; ton analizi bitmediyse `None`. Ritim yoksa
    /// (bölüm yok) yalnızca şarkının tonu.
    pub fn song_key(&self) -> Option<crate::analysis::key::KeyMap> {
        let (track, _) = self.session.as_ref()?.now_playing();
        let spectrogram = &self.analysis_for(&track.path)?.spectrogram;
        let key = spectrogram.key()?;
        let sections = spectrogram
            .song_map()
            .map(|m| m.sections.clone())
            .unwrap_or_default();
        let mut map = key.key_map(&sections);
        // İçe aktarılan haritanın tonu (ör. kullanıcının düzelttiği) şarkının tonunun yerine.
        if let Some(imported) = spectrogram.imported_key() {
            map.key = Some(imported).filter(crate::analysis::key::MusicalKey::is_confident);
        }
        Some(map)
    }
}
