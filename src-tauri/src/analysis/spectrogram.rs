//! Spektrogram: şarkının her anı için frekans bantlarının seviyesi.
//!
//! Şarkı açılınca ayrı bir iş parçacığında baştan sona taranır (çalmadan çok
//! daha hızlı). Görseller çalma konumuna karşılık gelen kareyi okur; böylece ses
//! ve görüntü tam eş zamanlıdır ve gerçek zamanlı ses yoluna hiç yük binmez.
//! Bu, "görseller şarkıyı önceden bilir" fikrinin ilk adımıdır.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::beats::{self, BeatGrid, OnsetDetector};
use super::cache::CachedAnalysis;
use super::drums::DrumHits;
use super::grid_fit;
use super::key::{self, ChromaAnalyzer, KeyAnalysis, KeyRoute, KeySource, MusicalKey};
use super::key_bgate::{self, BgateAnalyzer};
use super::key_features::{self, KeyFeatures};
use super::key_keyfinder::KeyFinderAnalyzer;
use super::key_net::{self, KeyNet};
use super::levels::{self, ChannelLevels, LevelAccumulator, VALUES_PER_FRAME};
use super::meter;
use super::net_rhythm::NetRhythm;
use super::rhythm_net::{self, RhythmNet, RhythmNetError};
use super::structure::{self, SongMap};
use super::tempo;
use crate::audio::bass::{BassPeakMeter, BassPeaks};
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::loudness::{Loudness, LoudnessMeter};
use crate::audio::resample::Converter;
use crate::audio::{AudioError, Sample};
use crate::director::Choreography;

/// Saniyedeki analiz karesi sayısı (ekran tazeleme hızıyla aynı).
pub const FRAMES_PER_SECOND: f64 = 60.0;
/// Saklanan frekans bandı sayısı. Sahneler kendi bant sayılarına indirger.
pub const BANDS: usize = 32;
/// FFT pencere uzunluğu 48 kHz'e kadar (44,1 kHz'te ~46 ms; bas frekanslar için yeterli
/// çözünürlük). Daha yüksek hızlarda [`fft_size`] bunu katlar.
const BASE_FFT_SIZE: usize = 2048;

/// Örnekleme hızına göre FFT pencere uzunluğu: 48 kHz'e kadar 2048 örnek; 88,2/96 kHz'te 4096,
/// 176,4/192 kHz'te 8192. Pencere **süresi** (~43–46 ms) ve kutu genişliği (~21–23 Hz) böylece
/// hızdan bağımsız kalır: yüksek çözünürlüklü dosyada kare adımı (192 kHz'te 3 200 örnek) pencereden
/// uzun olup sesin üçte biri analiz dışı kalmaz; bas bantları aynı kutulara düşmez (ANL-01).
pub fn fft_size(sample_rate: u32) -> usize {
    let mut size = BASE_FFT_SIZE;
    while sample_rate as usize > 48_000 * (size / BASE_FFT_SIZE) {
        size *= 2;
    }
    size
}
/// Bantların kapsadığı aralık.
const MIN_FREQ: f64 = 30.0;
const MAX_FREQ: f64 = 16_000.0;
/// Seviye ölçeği: bu aralıktaki desibel değerleri 0..1'e eşlenir.
const FLOOR_DB: f64 = -66.0;
const CEIL_DB: f64 = -6.0;
/// Müzikte yüksek frekansların enerjisi doğal olarak düşüktür; görsel denge için
/// 1 kHz üstünde oktav başına bu kadar desibel eklenir (altında çıkarılır).
const TILT_DB_PER_OCTAVE: f64 = 3.0;

/// Bir şarkının spektrogramı ve kanal seviyeleri. Analiz sürerken de okunabilir.
pub struct Spectrogram {
    /// Her kare için `BANDS` adet 0..255 seviye (art arda).
    levels: RwLock<Vec<u8>>,
    /// Her kare için kanal seviyeleri ([`levels`] modülünün saklama biçimi).
    meters: RwLock<Vec<u8>>,
    /// Her karenin başlangıç gücü (beat takibi için).
    onset: RwLock<Vec<f32>>,
    /// Analiz bitince hesaplanan VU referansı (dBFS).
    vu_reference: RwLock<Option<f32>>,
    /// Analiz bitince bulunan vuruş ızgarası (ritim yoksa `None`).
    beats: RwLock<Option<Arc<BeatGrid>>>,
    /// Analiz bitince çıkarılan şarkı yapısı (ölçü, bölüm, drop, enerji).
    song_map: RwLock<Option<Arc<SongMap>>>,
    /// Analiz bitince kurulan koreografi (Görsel Yönetmen).
    choreography: RwLock<Option<Arc<Choreography>>>,
    /// Şarkının davul vuruşları ("Davul paketi"; önbellekte yoksa `None`): koreografi nabzın türünü
    /// bunlardan seçer ([`Self::set_drums`]).
    drums: RwLock<Option<Arc<DrumHits>>>,
    /// Sonradan verilen vuruşların davul kayıtlarındaki değişim sayısı ([`Self::set_drums_at`]); kilit,
    /// oynatıcı kilidi dışında yarışan iki yenilemeyi sıraya koyar: eski sayıyla okunan yenisinin üstüne yazılmaz.
    drums_applied: Mutex<Option<u64>>,
    /// Davul okuması başarısız olduysa yeniden denenme anı ([`Self::retry_drums_at`]).
    drums_retry: Mutex<Option<Instant>>,
    /// Ölçülen ses yüksekliği ve gerçek tepe (sessiz şarkıda `None`). Hızlı ölçüm
    /// geçişiyle analiz bitmeden de gelebilir ([`Spectrogram::set_measured_loudness`]).
    loudness: RwLock<Option<Loudness>>,
    loudness_ready: AtomicBool,
    /// Hızlı ölçümün ilk saniyelerden erken tahmini (kesin ölçüm gelene kadar).
    early_loudness: RwLock<Option<Loudness>>,
    /// Bas tepeleri (yalnızca tam analizde ölçülür).
    bass_peaks: RwLock<Option<BassPeaks>>,
    /// Ton analizi: kroma zaman çizgisi ve şarkının tonu (analiz bitince).
    key: RwLock<Option<Arc<KeyAnalysis>>>,
    /// İçe aktarılan şarkı haritası ([`super::map_file`]): analizin vuruşlarının, yapısının ve
    /// tonunun önüne geçer; önbelleğe yazılmaz.
    imported: RwLock<Option<Imported>>,
    /// Şarkının örnekleme hızı (ritim karelerden yeniden hesaplanırken gerekir).
    sample_rate: RwLock<Option<u32>>,
    /// Ritim modelinin sonucu ([`super::rhythm_net`]); model yoksa ya da bu analizde
    /// çalışmadıysa `None`.
    net: RwLock<Option<NetRhythm>>,
    /// Ritim modeli çalışıyor: kareler ve ilk ritim yayımlandı ama sonuç henüz saklanmaz.
    net_pending: AtomicBool,
    /// Ritim (ızgara, harita, koreografi) sonradan kaç kez yenilendi (ritim modeli gelince artar):
    /// arayüz şarkı haritasını buna bakarak yeniden ister.
    rhythm_revision: AtomicU64,
    /// İçe aktarılan harita kaç kez uygulandı ya da kaldırıldı (ızgara ve harita değişir; ritim
    /// sürümü artmaz): ızgaraya bakıp hesap yapanlar (geçiş planı) buna bakarak yeniler.
    imported_revision: AtomicU64,
    /// Hazır kare sayısı.
    ready: AtomicUsize,
    done: AtomicBool,
    cancelled: AtomicBool,
    /// Çözme yarıda kesildi (EOF dışı hata): kareler çalma için kullanılır ama analiz
    /// "tamamlanmış" diye önbelleğe yazılmaz; şarkı bir dahaki açılışta baştan analiz edilir.
    truncated: AtomicBool,
}

impl Spectrogram {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            levels: RwLock::new(Vec::new()),
            meters: RwLock::new(Vec::new()),
            onset: RwLock::new(Vec::new()),
            vu_reference: RwLock::new(None),
            beats: RwLock::new(None),
            song_map: RwLock::new(None),
            choreography: RwLock::new(None),
            drums: RwLock::new(None),
            drums_applied: Mutex::new(None),
            drums_retry: Mutex::new(None),
            loudness: RwLock::new(None),
            loudness_ready: AtomicBool::new(false),
            early_loudness: RwLock::new(None),
            bass_peaks: RwLock::new(None),
            key: RwLock::new(None),
            imported: RwLock::new(None),
            sample_rate: RwLock::new(None),
            net: RwLock::new(None),
            net_pending: AtomicBool::new(false),
            rhythm_revision: AtomicU64::new(0),
            imported_revision: AtomicU64::new(0),
            ready: AtomicUsize::new(0),
            done: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            truncated: AtomicBool::new(false),
        })
    }

    /// Analizi durdurur (başka şarkı açıldığında).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// Analiz tamamen bitti mi (ritim modeli dahil) ya da iptal mi edildi? Sıradaki şarkının analizi
    /// bunu bekler: iki model aynı anda çalışmasın.
    pub fn is_settled(&self) -> bool {
        (self.is_done() && !self.net_pending.load(Ordering::Acquire)) || self.is_cancelled()
    }

    /// Ritmin sonradan yenilenme sayısı ([`Self::replace_rhythm`]).
    pub fn rhythm_revision(&self) -> u64 {
        self.rhythm_revision.load(Ordering::Acquire)
    }

    /// İçe aktarılan haritanın değişim sayısı (uygulama ve kaldırma).
    pub fn imported_revision(&self) -> u64 {
        self.imported_revision.load(Ordering::Acquire)
    }

    /// Analiz iptal edildi mi (bitmeden başka şarkı açıldı)?
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    /// Çözme yarıda kesildi mi (dosya sonu değil, hata)? Böyle bir analiz saklanmaz.
    pub fn is_truncated(&self) -> bool {
        self.truncated.load(Ordering::Acquire)
    }

    fn mark_truncated(&self, error: &AudioError) {
        if !self.truncated.swap(true, Ordering::AcqRel) {
            crate::diagnostics::error(&format!(
                "Analiz yarıda kesildi, sonuç saklanmayacak: {error}"
            ));
        }
    }

    /// Önbellekteki sonuçtan hazır (bitmiş) bir spektrogram kurar: şarkı yeniden
    /// çözülmez. Koreografi ve VU referansı saklanan veriden hesaplanır.
    pub fn from_saved(saved: SavedAnalysis) -> Arc<Self> {
        Self::from_saved_with_drums(saved, None)
    }

    /// [`Self::from_saved`]; koreografi şarkının davul vuruşlarıyla kurulur (bir kez).
    pub fn from_saved_with_drums(saved: SavedAnalysis, drums: Option<Arc<DrumHits>>) -> Arc<Self> {
        let spectrogram = Self::new();
        spectrogram.set_drums(drums);
        spectrogram.set_sample_rate(saved.sample_rate);
        spectrogram.set_net(saved.net);
        spectrogram.push(&saved.levels, &saved.meters, &saved.onset);
        spectrogram.complete(
            saved.beats,
            saved.song_map,
            saved.loudness,
            saved.bass_peaks,
            saved.key,
        );
        spectrogram
    }

    /// Bitmiş analizin saklanacak hâli; analiz bitmediyse, ritim modeli sürüyorsa ya da çözme yarıda
    /// kesildiyse `None`.
    pub fn saved(&self) -> Option<SavedAnalysis> {
        if self.net_pending.load(Ordering::Acquire) {
            return None;
        }
        self.snapshot()
    }

    /// Bitmiş analizin o anki hâli; ritim modeli henüz sürüyor olabilir (ritim karelerden). Harita
    /// dışa ve içe aktarma bunu kullanır: kareler, ses yüksekliği ve ton hazırken kullanıcı
    /// beklemesin. Önbelleğe [`Self::saved`] yazılır.
    pub fn snapshot(&self) -> Option<SavedAnalysis> {
        if !self.is_done() || self.is_truncated() {
            return None;
        }
        Some(SavedAnalysis {
            levels: self.levels.read().ok()?.clone(),
            meters: self.meters.read().ok()?.clone(),
            onset: self.onset.read().ok()?.clone(),
            // Programın kendi analizi (içe aktarılan harita önbelleğe yazılmaz).
            beats: self.analysis_beat_grid().map(|b| (*b).clone()),
            song_map: self.analysis_song_map().map(|m| (*m).clone()),
            loudness: self.loudness(),
            bass_peaks: self.bass_peaks(),
            key: self.key().map(|k| (*k).clone()),
            sample_rate: self.sample_rate.read().ok().and_then(|r| *r),
            net: self.net.read().ok().and_then(|n| n.clone()),
        })
    }

    fn set_net(&self, net: Option<NetRhythm>) {
        if let Ok(mut stored) = self.net.write() {
            *stored = net;
        }
    }

    /// Ritim modelinin sonucu (analiz bitince; model yoksa `None`).
    pub fn net_rhythm(&self) -> Option<NetRhythm> {
        self.net.read().ok().and_then(|n| n.clone())
    }

    /// Ritim modelini çalıştırır (kareler ve ilk ritim yayımlandıktan sonra) ve ritmi onunla
    /// yeniden kurar. Model bu şarkıda çalışamazsa (çok uzun) sonuç boş kalır, ritim karelerden
    /// kalır. İptal edilirse analiz modelin sonucu olmadan saklanabilir.
    fn run_net(
        &self,
        run: NetRun,
        spect: Option<Vec<super::rhythm_model::MelFrame>>,
        pace: &mut dyn FnMut(),
    ) {
        self.net_pending.store(true, Ordering::Release);
        let result = match spect {
            Some(spect) => run
                .net
                .analyze_mel_paced(&spect, run.threads, &self.cancelled, pace),
            None => Err(RhythmNetError::TooLong),
        };
        let found = match result {
            Ok(out) => NetRhythm {
                beats: out.beats,
                downbeats: out.downbeats,
            },
            // Başka şarkı açıldı: kareler, ses yüksekliği, bas ve ton yine saklanır; modelin sonucu
            // olmadan (sürümü 0), bir dahaki sefere yalnızca çözme ve model gerekir.
            Err(RhythmNetError::Cancelled) => {
                self.net_pending.store(false, Ordering::Release);
                return;
            }
            Err(e) => {
                crate::diagnostics::info(&format!("Ritim modeli bu şarkıda çalışmadı: {e}"));
                NetRhythm::default()
            }
        };
        let rate = self
            .sample_rate
            .read()
            .ok()
            .and_then(|r| *r)
            .unwrap_or(44_100);
        let rhythm = match (self.levels.read(), self.meters.read(), self.onset.read()) {
            (Ok(levels), Ok(meters), Ok(onset)) => {
                rhythm_from_frames(&levels, &meters, &onset, rate, Some(&found))
            }
            _ => return,
        };
        self.set_net(Some(found));
        self.replace_rhythm(rhythm.0, rhythm.1);
        self.net_pending.store(false, Ordering::Release);
    }

    /// Vuruş ızgarasını, şarkı haritasını ve koreografiyi yenisiyle değiştirir (ritim modeli
    /// sonradan gelince); diğer analiz sonuçları aynı kalır.
    fn replace_rhythm(&self, grid: Option<BeatGrid>, map: Option<SongMap>) {
        let choreography = match (&grid, &map) {
            (Some(grid), Some(map)) => self.build_choreography(grid, map),
            _ => None,
        };
        if let Ok(mut stored) = self.beats.write() {
            *stored = grid.map(Arc::new);
        }
        if let Ok(mut stored) = self.choreography.write() {
            *stored = choreography.map(Arc::new);
        }
        if let Ok(mut stored) = self.song_map.write() {
            *stored = map.map(Arc::new);
        }
        self.rhythm_revision.fetch_add(1, Ordering::AcqRel);
    }

    fn set_sample_rate(&self, rate: Option<u32>) {
        if let Ok(mut stored) = self.sample_rate.write() {
            *stored = rate;
        }
    }

    pub fn ready_frames(&self) -> usize {
        self.ready.load(Ordering::Acquire)
    }

    /// Verilen saniyedeki bant seviyeleri (0..1). O an henüz analiz edilmediyse `None`.
    ///
    /// `k`. karenin penceresi `(k+1)/60` saniyede biter; içeriği pencerenin **ortasını**
    /// (`(k+1)/60 − N/2r`) temsil eder. Kare, `seconds`'a en yakın orta noktaya göre seçilir;
    /// yoksa görsel 44,1 kHz'te ortalama 15 ms, 8 kHz'te 120 ms geç kalırdı (ANL-03).
    pub fn frame_at(&self, seconds: f64) -> Option<[f32; BANDS]> {
        if !seconds.is_finite() || seconds < 0.0 {
            return None;
        }
        let rate = self
            .sample_rate
            .read()
            .ok()
            .and_then(|r| *r)
            .unwrap_or(44_100);
        let half_window = fft_size(rate) as f64 / (2.0 * f64::from(rate.max(1)));
        let index = ((seconds + half_window) * FRAMES_PER_SECOND - 1.0)
            .round()
            .max(0.0) as usize;
        if index >= self.ready_frames() {
            return None;
        }
        let levels = self.levels.read().ok()?;
        let frame = levels.get(index * BANDS..(index + 1) * BANDS)?;
        let mut out = [0.0f32; BANDS];
        for (dst, &src) in out.iter_mut().zip(frame) {
            *dst = f32::from(src) / 255.0;
        }
        Some(out)
    }

    /// Verilen saniyedeki kanal seviyeleri. O an henüz analiz edilmediyse `None`.
    pub fn meters_at(&self, seconds: f64) -> Option<ChannelLevels> {
        if !seconds.is_finite() || seconds < 0.0 {
            return None;
        }
        let index = (seconds * FRAMES_PER_SECOND).floor() as usize;
        if index >= self.ready_frames() {
            return None;
        }
        let meters = self.meters.read().ok()?;
        levels::decode_frame(meters.get(index * VALUES_PER_FRAME..(index + 1) * VALUES_PER_FRAME)?)
    }

    /// 0 VU'ya denk gelen seviye (dBFS); analiz bitene kadar `None`.
    pub fn vu_reference_db(&self) -> Option<f32> {
        self.vu_reference.read().ok().and_then(|r| *r)
    }

    /// Şarkının davul vuruşlarını verir ("Davul paketi"). Analiz iş parçacığı başlamadan çağrılmalı:
    /// koreografi analiz bitince bunlarla kurulur. Analiz bitmişse koreografi (içe aktarılan
    /// haritanınki de) hemen yeniden kurulur. Analiz ya da ritim modeli sürerken çağrılırsa yarışır
    /// (davul kaybolabilir ya da eski ızgara geri gelebilir): çağrılar ya iş parçacığından önce ya da analiz
    /// tamamen bittikten sonradır ([`Self::is_settled`]; oynatıcının davul yenilemesi, [`Self::set_drums_at`]).
    pub(crate) fn set_drums(&self, drums: Option<Arc<DrumHits>>) {
        if let Ok(mut stored) = self.drums.write() {
            *stored = drums;
        }
        if !self.is_done() {
            return;
        }
        let grid = self.beats.read().ok().and_then(|g| g.clone());
        let map = self.song_map.read().ok().and_then(|m| m.clone());
        if let (Some(grid), Some(map)) = (grid, map) {
            let choreography = self.build_choreography(&grid, &map).map(Arc::new);
            if let Ok(mut stored) = self.choreography.write() {
                *stored = choreography;
            }
        }
        if let Ok(mut imported) = self.imported.write() {
            if let Some(i) = imported.as_mut() {
                i.choreography = self.build_choreography(&i.beats, &i.map).map(Arc::new);
            }
        }
    }

    /// Davul okuması başarısız oldu: elde olan vuruşlar kalır, okuma `at` anından sonra yeniden denenir.
    pub(crate) fn retry_drums_at(&self, at: Instant) {
        if let Ok(mut retry) = self.drums_retry.lock() {
            *retry = Some(at);
        }
    }

    /// Okuması başarısız olan vuruşların yeniden denenme zamanı geldiyse `true` (bekleyen deneme alınır: bir kez).
    pub(crate) fn drums_retry_due(&self, now: Instant) -> bool {
        let Ok(mut retry) = self.drums_retry.lock() else {
            return false;
        };
        if retry.is_some_and(|at| now >= at) {
            *retry = None;
            return true;
        }
        false
    }

    /// Analizi tamamen bitmiş şarkıya, davul kayıtlarının değişim sayısı `generation` iken okunan vuruşları verir
    /// ([`crate::analysis::drums::generation`]). Okuma oynatıcı kilidi dışında yapıldığından iki yenileme yarışabilir:
    /// daha eski sayıyla okunan sonuç sonra gelirse atılır (`false`); yenilemeler (koreografinin kuruluşu dahil) birbirini
    /// bekler. Vuruşlar değişmediyse koreografi yeniden kurulmaz.
    pub(crate) fn set_drums_at(&self, drums: Option<Arc<DrumHits>>, generation: u64) -> bool {
        let Ok(mut applied) = self.drums_applied.lock() else {
            return false;
        };
        if applied.is_some_and(|newer| newer > generation) {
            return false;
        }
        *applied = Some(generation);
        if drums.as_deref() != self.drums().as_deref() {
            self.set_drums(drums);
        }
        true
    }

    /// Şarkının davul vuruşları (verildiyse).
    pub fn drums(&self) -> Option<Arc<DrumHits>> {
        self.drums.read().ok().and_then(|d| d.clone())
    }

    /// Şarkının koreografisi (içe aktarılan harita varsa ondan); analiz bitene kadar ya da
    /// ritim yoksa `None`.
    pub fn choreography(&self) -> Option<Arc<Choreography>> {
        self.imported
            .read()
            .ok()
            .and_then(|i| i.as_ref().and_then(|i| i.choreography.clone()))
            .or_else(|| self.choreography.read().ok().and_then(|c| c.clone()))
    }

    /// Şarkının yapısı (içe aktarılan harita varsa o); analiz bitene kadar ya da ritim yoksa
    /// `None`.
    pub fn song_map(&self) -> Option<Arc<SongMap>> {
        self.imported_part(|i| Arc::clone(&i.map))
            .or_else(|| self.analysis_song_map())
    }

    /// Programın kendi analizinin yapısı.
    pub fn analysis_song_map(&self) -> Option<Arc<SongMap>> {
        self.song_map.read().ok().and_then(|m| m.clone())
    }

    /// İçe aktarılan şarkı haritasını uygular: vuruşlar, yapı, koreografi ve (varsa) ton onun
    /// olur. Analiz bitmediyse koreografi analiz bitince kurulur.
    pub fn set_imported(&self, grid: BeatGrid, map: SongMap, key: Option<MusicalKey>) {
        let Ok(mut imported) = self.imported.write() else {
            return;
        };
        let choreography = if self.is_done() {
            self.build_choreography(&grid, &map).map(Arc::new)
        } else {
            None
        };
        *imported = Some(Imported {
            beats: Arc::new(grid),
            map: Arc::new(map),
            key,
            choreography,
        });
        self.imported_revision.fetch_add(1, Ordering::AcqRel);
    }

    /// İçe aktarılan haritayı kaldırır: programın analizi geri gelir.
    pub fn clear_imported(&self) {
        if let Ok(mut imported) = self.imported.write() {
            *imported = None;
        }
        self.imported_revision.fetch_add(1, Ordering::AcqRel);
    }

    /// İçe aktarılan harita uygulanmış mı?
    pub fn has_imported(&self) -> bool {
        self.imported.read().is_ok_and(|i| i.is_some())
    }

    /// İçe aktarılan haritanın tonu.
    pub fn imported_key(&self) -> Option<MusicalKey> {
        self.imported.read().ok().and_then(|i| i.as_ref()?.key)
    }

    fn imported_part<T>(&self, part: impl FnOnce(&Imported) -> T) -> Option<T> {
        self.imported.read().ok().and_then(|i| i.as_ref().map(part))
    }

    /// Koreografi (bütün kareler hazırken).
    fn build_choreography(&self, grid: &BeatGrid, map: &SongMap) -> Option<Choreography> {
        let drums = self.drums();
        let levels = self.levels.read().ok()?;
        let onset = self.onset.read().ok()?;
        Some(Choreography::build(
            grid,
            map,
            &levels,
            BANDS,
            &onset,
            FRAMES_PER_SECOND,
            drums.as_deref(),
        ))
    }

    /// Şarkının ses yüksekliği ve gerçek tepesi; ölçülmediyse ya da sessizse `None`.
    /// Bas tepeleri (tam analiz bitince; sessiz şarkıda `None`).
    pub fn bass_peaks(&self) -> Option<BassPeaks> {
        self.bass_peaks.read().ok().and_then(|b| *b)
    }

    /// Ton analizi (analiz bitince; eski kayıtta yeniden hesaplanana kadar `None`).
    pub fn key(&self) -> Option<Arc<KeyAnalysis>> {
        self.key.read().ok().and_then(|k| k.clone())
    }

    pub fn loudness(&self) -> Option<Loudness> {
        self.loudness.read().ok().and_then(|l| *l)
    }

    /// Ölçüm bittiyse sonucu (`Some(None)`: sessiz şarkı); bitmediyse `None`.
    pub fn measured_loudness(&self) -> Option<Option<Loudness>> {
        self.loudness_ready
            .load(Ordering::Acquire)
            .then(|| self.loudness())
    }

    /// Hızlı ölçümün ilk saniyelerden tahmini; kesin ölçüm hazırsa ya da tahmin henüz yoksa
    /// `None`. Eşitleme ilk sesi 0,6 s yerine 0,15 s bekler ve bununla başlar (SES-04).
    pub fn early_loudness(&self) -> Option<Loudness> {
        if self.loudness_ready.load(Ordering::Acquire) {
            return None;
        }
        self.early_loudness.read().ok().and_then(|l| *l)
    }

    pub fn set_early_loudness(&self, loudness: Loudness) {
        if let Ok(mut stored) = self.early_loudness.write() {
            *stored = Some(loudness);
        }
    }

    /// Ses yüksekliği ölçümünü yayımlar (hızlı ölçüm geçişi ya da analizin sonu).
    pub fn set_measured_loudness(&self, loudness: Option<Loudness>) {
        if let Ok(mut stored) = self.loudness.write() {
            *stored = loudness;
        }
        self.loudness_ready.store(true, Ordering::Release);
    }

    /// Şarkının vuruş ızgarası (içe aktarılan harita varsa onunki); analiz bitene kadar ya da
    /// ritim yoksa `None`.
    pub fn beat_grid(&self) -> Option<Arc<BeatGrid>> {
        self.imported_part(|i| Arc::clone(&i.beats))
            .or_else(|| self.analysis_beat_grid())
    }

    /// Programın kendi analizinin vuruş ızgarası.
    pub fn analysis_beat_grid(&self) -> Option<Arc<BeatGrid>> {
        self.beats.read().ok().and_then(|b| b.clone())
    }

    fn push(&self, frames: &[u8], meters: &[u8], onset: &[f32]) {
        // Önce seviyeler: hazır kare sayısı arttığında hepsi okunabilir olsun.
        if let Ok(mut stored) = self.meters.write() {
            stored.extend_from_slice(meters);
        }
        if let Ok(mut stored) = self.onset.write() {
            stored.extend_from_slice(onset);
        }
        if let Ok(mut levels) = self.levels.write() {
            levels.extend_from_slice(frames);
            self.ready.store(levels.len() / BANDS, Ordering::Release);
        }
    }

    /// Analiz bitince: vuruşlar, şarkı yapısı ve koreografi.
    fn finish(
        &self,
        sample_rate: u32,
        loudness: Option<Loudness>,
        bass_peaks: Option<BassPeaks>,
        key: Option<KeyAnalysis>,
    ) {
        let rhythm = match (self.levels.read(), self.meters.read(), self.onset.read()) {
            (Ok(levels), Ok(meters), Ok(onset)) => {
                rhythm_from_frames(&levels, &meters, &onset, sample_rate, None)
            }
            _ => (None, None),
        };
        self.set_sample_rate(Some(sample_rate));
        self.complete(rhythm.0, rhythm.1, loudness, bass_peaks, key);
    }

    /// Analizi tamamlar: VU referansı ve koreografi hesaplanır, sonuçlar yayımlanır.
    fn complete(
        &self,
        grid: Option<BeatGrid>,
        map: Option<SongMap>,
        loudness: Option<Loudness>,
        bass_peaks: Option<BassPeaks>,
        key: Option<KeyAnalysis>,
    ) {
        if let Ok(mut stored) = self.bass_peaks.write() {
            *stored = bass_peaks;
        }
        if let Ok(mut stored) = self.key.write() {
            *stored = key.map(Arc::new);
        }
        self.set_measured_loudness(loudness);
        let reference = self
            .meters
            .read()
            .ok()
            .and_then(|m| levels::vu_reference_db(&m, FRAMES_PER_SECOND));
        if let Ok(mut stored) = self.vu_reference.write() {
            *stored = reference;
        }
        let choreography = match (&grid, &map) {
            (Some(grid), Some(map)) => self.build_choreography(grid, map),
            _ => None,
        };
        if let Ok(mut stored) = self.beats.write() {
            *stored = grid.map(Arc::new);
        }
        if let Ok(mut stored) = self.choreography.write() {
            *stored = choreography.map(Arc::new);
        }
        if let Ok(mut stored) = self.song_map.write() {
            *stored = map.map(Arc::new);
        }
        self.done.store(true, Ordering::Release);
        // Analiz sürerken içe aktarılan haritanın koreografisi şimdi kurulur ([`Self::set_imported`]
        // aynı kilidi tutar: biri ötekini görür).
        if let Ok(mut imported) = self.imported.write() {
            if let Some(i) = imported.as_mut().filter(|i| i.choreography.is_none()) {
                i.choreography = self.build_choreography(&i.beats, &i.map).map(Arc::new);
            }
        }
    }
}

/// İçe aktarılan şarkı haritasının programın türlerindeki hâli.
struct Imported {
    beats: Arc<BeatGrid>,
    map: Arc<SongMap>,
    key: Option<MusicalKey>,
    /// Bütün kareler hazır olunca kurulur.
    choreography: Option<Arc<Choreography>>,
}

/// Bir şarkının saklanabilir analiz sonucu (önbellek için): ham kareler ve
/// onlardan çıkarılan vuruş ızgarası ile şarkı haritası.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedAnalysis {
    /// Kare başına `BANDS` bant seviyesi (0..255).
    pub levels: Vec<u8>,
    /// Kare başına kanal seviyeleri ([`levels`] modülünün saklama biçimi).
    pub meters: Vec<u8>,
    /// Kare başına başlangıç gücü.
    pub onset: Vec<f32>,
    pub beats: Option<BeatGrid>,
    pub song_map: Option<SongMap>,
    /// Ses yüksekliği ve gerçek tepe (sessiz şarkıda `None`).
    pub loudness: Option<Loudness>,
    /// Bas tepeleri (sessiz şarkıda `None`).
    pub bass_peaks: Option<BassPeaks>,
    /// Ton analizi (önbellekte bu parça eskimişse `None`).
    pub key: Option<KeyAnalysis>,
    /// Şarkının örnekleme hızı; eski önbellek kayıtlarında bilinmeyebilir.
    pub sample_rate: Option<u32>,
    /// Ritim modelinin sonucu (model yoksa ya da önbellekte bu parça eskimişse `None`; model bu
    /// şarkıda çalışamadıysa boş).
    pub net: Option<NetRhythm>,
}

impl SavedAnalysis {
    /// Kare sayısı.
    pub fn frames(&self) -> usize {
        self.levels.len() / BANDS
    }

    /// Veri kendi içinde tutarlı mı (bozuk önbellek kaydına karşı)?
    pub fn is_consistent(&self) -> bool {
        let frames = self.frames();
        self.levels.len() == frames * BANDS
            && self.meters.len() == frames * VALUES_PER_FRAME
            && self.onset.len() == frames
    }
}

/// Yalnızca ses yüksekliğini ölçen hızlı geçiş: şarkı açılınca, tam analiz bitmeden
/// eşitleme kazancı bilinsin diye (çözme + süzgeç; FFT yok). Analiz iptal edilir ya da
/// biterse durur; sonucu [`Spectrogram::set_measured_loudness`] ile yayımlar.
pub fn measure_loudness(mut decoder: Decoder, target: &Spectrogram) {
    let info = decoder.info().clone();
    let channels = info.channels.max(1);
    let mut meter = LoudnessMeter::with_layout(info.sample_rate, channels, info.channel_layout);
    // Bütünleşik ölçüm bütün şarkıyı ister (4 dk'lık MP3 1–3 sn); ilk saniyelerden bir
    // tahmin yayımlanır ki ilk ses −10 LUFS varsayımıyla değil, şarkının kendi girişiyle
    // başlasın. Kesin ölçüm gelince kazanç yumuşakça düzelir.
    let early_frames = info.sample_rate as usize * EARLY_LOUDNESS_SECONDS;
    let mut frames = 0usize;
    let mut early_sent = false;
    loop {
        if target.is_cancelled() || target.measured_loudness().is_some() {
            return;
        }
        match decoder.next_chunk() {
            Ok(Some(chunk)) => {
                for frame in chunk.chunks_exact(channels) {
                    meter.add(frame);
                }
                frames += chunk.len() / channels;
                if !early_sent && frames >= early_frames {
                    early_sent = true;
                    if let Some(early) = meter.finish() {
                        target.set_early_loudness(early);
                    }
                }
            }
            Ok(None) => break,
            // Çözülemeyen yerde durulur; tam analiz de aynı yerde durur, sonuç aynıdır.
            Err(_) => break,
        }
    }
    if target.measured_loudness().is_none() {
        target.set_measured_loudness(meter.finish());
    }
}

/// Erken ses yüksekliği tahmini için ölçülen ilk süre (saniye).
const EARLY_LOUDNESS_SECONDS: usize = 5;

/// Ritim modelinin arka plan analizinde aynı anda çalıştırdığı parça: tek çekirdek (çalan şarkı
/// ve görseller beklemesin). Çalan şarkının analizi [`super::lyrics_model::window_threads`] kadar.
pub const BACKGROUND_NET_THREADS: usize = 1;

/// Ritim modeli ve aynı anda çalışan parça sayısı.
#[derive(Clone, Copy)]
pub struct NetRun<'a> {
    pub net: &'a RhythmNet,
    pub threads: usize,
}

/// Programın ortak modeli (kurulumdaysa) `threads` parçayla; yoksa `None`.
fn shared_run<T>(threads: usize, f: impl FnOnce(Option<NetRun>) -> T) -> T {
    let net = rhythm_net::shared();
    f(net.as_deref().map(|net| NetRun { net, threads }))
}

/// Şarkıyı baştan sona çözerek spektrogramı doldurur (çalan şarkı: ritim modeli birkaç çekirdekle).
/// Ayrı iş parçacığında çalışır.
pub fn analyze(mut decoder: Decoder, target: &Spectrogram) {
    shared_run(super::lyrics_model::window_threads(), |net| {
        analyze_source_with(&mut decoder, target, &mut || {}, net)
    });
}

/// Analizin okuduğu ses kaynağı. Gerçek kaynak [`Decoder`]'dır; testler yarıda kesilen bir
/// kaynağı taklit eder.
pub trait ChunkSource {
    fn info(&self) -> &TrackInfo;
    fn next_chunk(&mut self) -> Result<Option<&[Sample]>, AudioError>;
}

impl ChunkSource for Decoder {
    fn info(&self) -> &TrackInfo {
        Decoder::info(self)
    }

    fn next_chunk(&mut self) -> Result<Option<&[Sample]>, AudioError> {
        Decoder::next_chunk(self)
    }
}

/// [`analyze`] gibi; ama her çözülen parçadan ve modelin her parçasından önce `pace` çağrılır (arka
/// plan analizi burada bekleyerek işlemciyi çalan şarkıya bırakır), model tek çekirdekle çalışır.
pub fn analyze_paced(mut decoder: Decoder, target: &Spectrogram, pace: &mut dyn FnMut()) {
    analyze_source(&mut decoder, target, pace);
}

/// [`analyze_paced`]'in kaynağı soyutlanmış hâli. Çözme dosya sonuna gelmeden hata verirse
/// (ağ kopması, okunamayan disk) eldeki kareler yayımlanır ama analiz saklanmaz
/// ([`Spectrogram::is_truncated`]): geçici bir hata o şarkının görsellerini kalıcı kısaltmasın.
/// Ritim modeli kurulumdaysa ([`rhythm_net::shared`]) kareler ve ilk ritimden sonra çalışır.
pub fn analyze_source(decoder: &mut dyn ChunkSource, target: &Spectrogram, pace: &mut dyn FnMut()) {
    shared_run(BACKGROUND_NET_THREADS, |net| {
        analyze_source_with(decoder, target, pace, net)
    });
}

/// Ritim modelinin girişi: şarkının 22 050 Hz mono kopyası çözerken parça parça log-mel karelerine
/// akar ([`super::rhythm_model::LogMelStream`]; bellekte ham ses değil kareler durur, ≈ 1/3,4'ü).
/// Model için çok uzun şarkıda ([`rhythm_net::MAX_FRAMES`]) kareler bırakılır.
struct NetAudio {
    converter: Converter,
    mono: Vec<Sample>,
    scratch: Vec<f32>,
    /// Kareler; şarkı model için çok uzunsa ya da dönüştürme bozulduysa `None` (bellek bırakılır).
    mel: Option<super::rhythm_model::LogMelStream>,
    max_frames: usize,
}

impl NetAudio {
    const BLOCK: usize = 8192;

    fn new(sample_rate: u32, duration_secs: Option<f64>) -> Option<Self> {
        Self::with_limit(sample_rate, duration_secs, rhythm_net::MAX_FRAMES)
    }

    /// `duration_secs` biliniyorsa karelerin yeri %2 payla baştan ayrılır (büyürken iki katına
    /// çıkmasın); süresi sınırı açıkça aşan şarkıda kopya hiç kurulmaz.
    fn with_limit(sample_rate: u32, duration_secs: Option<f64>, max_frames: usize) -> Option<Self> {
        let known = duration_secs.filter(|d| d.is_finite() && *d > 0.0);
        let expected = known.map(|d| (d * super::rhythm_model::FPS) as usize);
        if expected.is_some_and(|frames| frames > max_frames + max_frames / 50) {
            return None;
        }
        let mut mel = super::rhythm_model::LogMelStream::new();
        mel.reserve_frames(expected.map_or(0, |f| (f + f / 50 + 2).min(max_frames)));
        Some(Self {
            converter: Converter::new(sample_rate, 1, super::rhythm_model::SAMPLE_RATE, 1).ok()?,
            mono: Vec::with_capacity(Self::BLOCK),
            scratch: Vec::with_capacity(Self::BLOCK),
            mel: Some(mel),
            max_frames,
        })
    }

    fn add(&mut self, sample: Sample) {
        if self.mel.is_none() {
            return;
        }
        self.mono.push(sample);
        if self.mono.len() >= Self::BLOCK {
            self.flush();
        }
    }

    /// Dönüştürülen örnekleri karelere ekler; dönüştürme bozulduysa (`None`) kareler bırakılır.
    fn take(&mut self, converted: Option<&[Sample]>) {
        let Some(mel) = self.mel.as_mut() else {
            return;
        };
        let Some(samples) = converted else {
            self.mel = None;
            return;
        };
        self.scratch.clear();
        self.scratch.extend(
            samples
                .iter()
                .map(|&v| if v.is_finite() { v as f32 } else { 0.0 }),
        );
        mel.push(&self.scratch);
        if mel.frame_count() > self.max_frames {
            self.mel = None;
        }
    }

    fn flush(&mut self) {
        if self.mel.is_none() {
            self.mono.clear();
            return;
        }
        let converted = self.converter.process(&self.mono).map(<[Sample]>::to_vec);
        self.mono.clear();
        self.take(converted.ok().as_deref());
    }

    /// Bütün kareler; çok uzunsa ya da dönüştürme bozulduysa `None`.
    fn finish(mut self) -> Option<Vec<super::rhythm_model::MelFrame>> {
        self.flush();
        self.mel.as_ref()?;
        let rest = self.converter.finish().map(<[Sample]>::to_vec);
        self.take(rest.ok().as_deref());
        let frames = self.mel?.finish();
        (frames.len() <= self.max_frames).then_some(frames)
    }
}

/// "Ton paketi"nin girişi: şarkının 44,1 kHz mono kopyası, çözerken parça parça özellik çıkarımına akar
/// ([`key_features`]; bellekte yalnızca kareler durur). Ağ için çok uzun şarkıda kareler bırakılır.
struct KeyNetAudio {
    converter: Converter,
    mono: Vec<Sample>,
    features: KeyFeatures,
    broken: bool,
}

impl KeyNetAudio {
    const BLOCK: usize = 8192;

    fn new(sample_rate: u32) -> Option<Self> {
        Some(Self {
            converter: Converter::new(sample_rate, 1, key_features::SAMPLE_RATE, 1).ok()?,
            mono: Vec::with_capacity(Self::BLOCK),
            features: KeyFeatures::new(key_net::MAX_FRAMES),
            broken: false,
        })
    }

    fn add(&mut self, sample: Sample) {
        if self.broken {
            return;
        }
        self.mono.push(sample);
        if self.mono.len() >= Self::BLOCK {
            self.flush();
        }
    }

    fn flush(&mut self) {
        // Alanlar ayrı ödünç alınır: dönüştürücünün çıktısı kopyalanmadan özellik çıkarımına akar.
        match self.converter.process(&self.mono) {
            Ok(samples) => {
                for &v in samples {
                    self.features.add(v);
                }
            }
            Err(_) => self.broken = true,
        }
        self.mono.clear();
        // Ağ için çok uzun şarkıda (> 20 dk) yeniden örnekleme sürdürülmez.
        if self.features.is_full() {
            self.broken = true;
        }
    }

    /// Kareler; dönüştürme bozulduysa ya da şarkı ağ için çok uzunsa `None`.
    fn finish(mut self) -> Option<Vec<key_features::KeyFrame>> {
        self.flush();
        match self.converter.finish() {
            Ok(samples) => {
                for &v in samples {
                    self.features.add(v);
                }
            }
            Err(_) => self.broken = true,
        }
        if self.broken {
            return None;
        }
        self.features.finish()
    }
}

/// "Ton paketi"nin girişi gibi, bgate'in girişi: şarkının 44,1 kHz mono kopyası çözerken parça parça
/// [`BgateAnalyzer`]'a akar (bellekte yalnızca 12 HPCP toplamı ve bir çerçevelik tampon durur; şarkı tutulmaz).
struct BgateAudio {
    converter: Converter,
    analyzer: BgateAnalyzer,
    mono: Vec<Sample>,
    broken: bool,
}

impl BgateAudio {
    const BLOCK: usize = 8192;

    fn new(sample_rate: u32) -> Option<Self> {
        Some(Self {
            converter: Converter::new(sample_rate, 1, key_bgate::SAMPLE_RATE, 1).ok()?,
            analyzer: BgateAnalyzer::new(),
            mono: Vec::with_capacity(Self::BLOCK),
            broken: false,
        })
    }

    fn add(&mut self, sample: Sample) {
        if self.broken {
            return;
        }
        self.mono.push(sample);
        if self.mono.len() >= Self::BLOCK {
            self.flush();
        }
    }

    fn flush(&mut self) {
        match self.converter.process(&self.mono) {
            Ok(samples) => self.analyzer.push(samples),
            Err(_) => self.broken = true,
        }
        self.mono.clear();
    }

    /// Bulunan ton (ürünün ton türüne çevrilmiş; güven [`key_bgate::confidence`] ile eşlenmiş). Dönüştürme bozulduysa
    /// ya da ses sessiz/boşsa `None`.
    fn finish(mut self) -> Option<MusicalKey> {
        self.flush();
        match self.converter.finish() {
            Ok(samples) => self.analyzer.push(samples),
            Err(_) => self.broken = true,
        }
        if self.broken {
            return None;
        }
        self.analyzer.finish().map(|k| k.musical_key())
    }
}

/// Şarkının tonunu bulan yolların girişleri; hangilerinin çalışacağını ton kapısı seçer ([`key::key_route`]):
/// paket yoksa bgate, paket varken tür etiketi EDM ya da yoksa yalnızca ağ, EDM dışıysa ağ + bgate + libKeyFinder.
/// Gerekmeyen yol hiç çalışmaz (libKeyFinder yalnızca uzlaşıda).
struct KeyInputs<'a> {
    route: KeyRoute,
    net: Option<&'a KeyNet>,
    net_audio: Option<KeyNetAudio>,
    bgate: Option<BgateAudio>,
    /// libKeyFinder (C) şarkının kendi hızında ve kanallarıyla (ölçülen yol: `ton_olcum keyfinder`).
    keyfinder: Option<KeyFinderAnalyzer>,
}

impl<'a> KeyInputs<'a> {
    fn new(key_net: Option<&'a KeyNet>, info: &TrackInfo) -> Self {
        let route = key::key_route(key_net.is_some(), info.genre.as_deref());
        let rate = info.sample_rate;
        Self {
            route,
            net: key_net,
            net_audio: key_net.and_then(|_| KeyNetAudio::new(rate)),
            // Paketliyken bgate yalnızca uzlaşıda çalışır (EDM ya da etiketsizde çift örnekleme yok).
            bgate: (route != KeyRoute::Net)
                .then(|| BgateAudio::new(rate))
                .flatten(),
            keyfinder: (route == KeyRoute::Consensus)
                .then(|| KeyFinderAnalyzer::new(rate, info.channels.max(1)).ok())
                .flatten(),
        }
    }

    /// Çözülen parça (kanallar iç içe): libKeyFinder kanal ortalamasını kendisi alır.
    fn add_chunk(&mut self, chunk: &[Sample]) {
        if let Some(keyfinder) = self.keyfinder.as_mut() {
            keyfinder.push(chunk);
        }
    }

    /// Tek kanal örnek (kanalların ortalaması): ağın ve bgate'in girişi.
    fn add_mono(&mut self, mono: Sample) {
        if let Some(audio) = self.net_audio.as_mut() {
            audio.add(mono);
        }
        if let Some(audio) = self.bgate.as_mut() {
            audio.add(mono);
        }
    }

    /// Şarkının tonunu koyar. `unbroken` değilse (iptal ya da yarıda kalan çözme) hiçbir yol çalışmaz, kroma yolunun
    /// tonu kalır (sonuç saklanmaz). Paket kuruluysa ağ önceliklidir ([`finish_key_net`]); kapı uzlaşı dediyse ve ağ
    /// cevap verdiyse ton uzlaşıdır ([`KeySource::Consensus`]; bgate ya da libKeyFinder ton veremezse ağınki kalır).
    /// Paket yoksa şarkının tonu bgate'tendir ([`KeySource::Bgate`]); bgate cevap veremezse (ses sessiz/boş ya da
    /// dönüştürme bozuk) ton kroma yolundan kalır ([`KeySource::Chroma`]). Kroma ([`KeyAnalysis::chroma`]) her yolda
    /// bu modülden gelir (parmak izi ve bölüm tonları için).
    fn finish(self, analysis: KeyAnalysis, unbroken: bool) -> KeyAnalysis {
        if !unbroken {
            return analysis;
        }
        if let Some(net) = self.net {
            let by_net = finish_key_net(analysis, net, self.net_audio);
            let net_key = by_net.key.filter(|_| by_net.source == KeySource::Net);
            let Some(net_key) = net_key.filter(|_| self.route == KeyRoute::Consensus) else {
                return by_net;
            };
            let bgate = self.bgate.and_then(BgateAudio::finish);
            let keyfinder = self.keyfinder.and_then(|k| match k.finish() {
                Ok(found) => found.key,
                Err(e) => {
                    crate::diagnostics::error(&format!("libKeyFinder bu şarkıda çalışmadı: {e}"));
                    None
                }
            });
            return match key::consensus_key(net_key, bgate, keyfinder) {
                Some(key) => KeyAnalysis {
                    key: Some(key),
                    source: KeySource::Consensus,
                    ..by_net
                },
                None => by_net,
            };
        }
        match self.bgate.and_then(BgateAudio::finish) {
            Some(key) => KeyAnalysis {
                key: Some(key),
                source: KeySource::Bgate,
                ..analysis
            },
            // Bgate ton veremedi (sessiz ya da boş ses): kroma yolunun tonu olduğu gibi kalır (`Chroma`). Paketsiz
            // sürüm slotunda saklanır, her taramada yeniden denenmez.
            None => analysis,
        }
    }
}

/// Ton paketinin ağının sonucunu koyar: ağ cevap verirse şarkının tonu ağınkidir ([`KeySource::Net`]). Ağ cevap
/// veremezse (şarkı çok kısa ya da çok uzun, hata) ton kroma yolundandır ama [`KeySource::NetSkipped`] işaretlenir
/// (önbellek yeniden denemez).
fn finish_key_net(analysis: KeyAnalysis, net: &KeyNet, audio: Option<KeyNetAudio>) -> KeyAnalysis {
    let skipped = KeyAnalysis {
        source: KeySource::NetSkipped,
        ..analysis.clone()
    };
    let Some(frames) = audio.and_then(KeyNetAudio::finish) else {
        return skipped;
    };
    match net.key(&frames) {
        Ok(Some(key)) => KeyAnalysis {
            key: Some(key),
            source: KeySource::Net,
            ..analysis
        },
        Ok(None) => skipped,
        // Geçici bir hata (iş parçacığı açılamadı, tract hatası) da bilerek `NetSkipped` saklanır: şarkı her taramada
        // yeniden denenmez (sonsuz yeniden analiz yok); paket kaldırılıp yeniden kurulunca ya da `key_net` sürümü
        // artınca yeniden denenir.
        Err(e) => {
            crate::diagnostics::error(&format!("Ton paketi bu şarkıda çalışmadı: {e}"));
            skipped
        }
    }
}

/// [`analyze_source`]; ritim modeli açıkça verilir (testler deneme modeliyle). Ton paketi kuruluysa
/// ([`key_net::shared`]) ton onunla bulunur.
pub fn analyze_source_with(
    decoder: &mut dyn ChunkSource,
    target: &Spectrogram,
    pace: &mut dyn FnMut(),
    net: Option<NetRun>,
) {
    let key = key_net::shared();
    analyze_source_with_key(decoder, target, pace, net, key.as_deref());
}

/// [`analyze_source_with`]; ton paketinin ağı da açıkça verilir (testler deneme modeliyle).
pub fn analyze_source_with_key(
    decoder: &mut dyn ChunkSource,
    target: &Spectrogram,
    pace: &mut dyn FnMut(),
    net: Option<NetRun>,
    key_net: Option<&KeyNet>,
) {
    let info = decoder.info().clone();
    let channels = info.channels.max(1);
    // Hız baştan bilinir: `frame_at` kareyi pencere ortasına göre seçerken kullanır.
    target.set_sample_rate(Some(info.sample_rate));
    let fft_size = fft_size(info.sample_rate);
    let mut analyzer = BandAnalyzer::new(info.sample_rate);

    // Dairesel pencere: son `fft_size` mono örnek (`head` en eski örneğin yeri).
    // Her 1/60 saniyede bir kare üretilir ([`frame_end`]).
    let mut window = vec![0.0; fft_size];
    let mut head = 0usize;
    let mut filled = 0usize;
    // İşlenen örnek sayısı ve sıradaki karenin bittiği örnek.
    let mut position = 0u64;
    let mut frame_index = 0u64;
    let mut next_end = frame_end(0, info.sample_rate);
    let mut batch: Vec<u8> = Vec::with_capacity(BANDS * 64);
    let mut meters = LevelAccumulator::default();
    let mut meter_batch: Vec<u8> = Vec::with_capacity(VALUES_PER_FRAME * 64);
    let mut onset_batch: Vec<f32> = Vec::with_capacity(64);
    // Ses yüksekliği şarkının kendi hızında, bütün kanallarıyla ölçülür (EBU R128).
    let mut loudness = LoudnessMeter::with_layout(info.sample_rate, channels, info.channel_layout);
    // Bas düğmesinin şarkının tepesini ne kadar yükselttiği (taşma koruması buna göre).
    let mut bass_peaks = BassPeakMeter::new(info.sample_rate, channels);
    // Ton: uzun pencereli kroma, aynı geçişte.
    let mut chroma = ChromaAnalyzer::new(info.sample_rate);
    // Ritim modelinin girişi (model varsa).
    let mut net_audio = net.and_then(|_| NetAudio::new(info.sample_rate, info.duration_secs));
    // Şarkının tonunu bulan yolların girişleri (ton kapısına göre: ağ, bgate, libKeyFinder).
    let mut key_inputs = KeyInputs::new(key_net, &info);

    loop {
        if target.cancelled.load(Ordering::Acquire) {
            return;
        }
        pace();
        let chunk = match decoder.next_chunk() {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(error) => {
                target.mark_truncated(&error);
                break;
            }
        };
        key_inputs.add_chunk(chunk);
        for frame in chunk.chunks_exact(channels) {
            meters.add(frame);
            loudness.add(frame);
            bass_peaks.add(frame);
            let mono = frame.iter().sum::<Sample>() / channels as Sample;
            chroma.add(mono);
            if let Some(audio) = net_audio.as_mut() {
                audio.add(mono);
            }
            key_inputs.add_mono(mono);
            window[head] = mono;
            head = (head + 1) % fft_size;
            filled = (filled + 1).min(fft_size);
            position += 1;
            if position == next_end {
                frame_index += 1;
                next_end = frame_end(frame_index, info.sample_rate);
                // k. karenin penceresi (k+1)/60 saniyede biter; 44,1 kHz'te ortası k/60
                // saniyenin yaklaşık 6 ms gerisindedir: görüntü sesle hizalı kalır.
                // Pencerenin yarısı dolana kadar kare sessiz sayılır.
                let (levels, onset) = if filled < fft_size / 2 {
                    ([0u8; BANDS], analyzer.onset.silent())
                } else {
                    analyzer.process(&window, head)
                };
                batch.extend_from_slice(&levels);
                meter_batch.extend_from_slice(&meters.finish());
                onset_batch.push(onset);
                if batch.len() >= BANDS * 64 {
                    target.push(&batch, &meter_batch, &onset_batch);
                    batch.clear();
                    meter_batch.clear();
                    onset_batch.clear();
                }
            }
        }
    }
    target.push(&batch, &meter_batch, &onset_batch);
    // Kareler ve karelerden ritim hemen yayımlanır (görseller modeli beklemez); model sonra
    // ritmi yeniler.
    target.net_pending.store(net.is_some(), Ordering::Release);
    // Ton paketinin ağı kısa sürer (120 sn'lik şarkıda ≈ 0,1 sn); iptal ya da yarıda kalan analizde çalışmaz
    // (sonuç saklanmaz). Bgate ve libKeyFinder de aynı: yarıda kalan sesten ton çıkarılmaz, kroma yolunun tonu kalır.
    let unbroken = !(target.is_cancelled() || target.is_truncated());
    let key = key_inputs.finish(chroma.finish(), unbroken);
    target.finish(
        info.sample_rate,
        loudness.finish(),
        bass_peaks.finish(),
        Some(key),
    );
    if let Some(net) = net {
        if target.is_cancelled() || target.is_truncated() {
            // Bekleyen (sıradaki şarkının analizi) takılmasın; yarıda kalan analiz zaten saklanmaz.
            target.net_pending.store(false, Ordering::Release);
        } else {
            target.run_net(net, net_audio.and_then(NetAudio::finish), pace);
        }
    }
}

/// Model varken aksak ölçünün kabulü: grup başı temposu / modelin temposu en az bu kadar.
const NET_AKSAK_MIN_TEMPO_RATIO: f64 = 0.6;

/// Saklanan karelerden ritim: vuruş ızgarası (başlangıç gücünün örnekleme hızına bağlı
/// gecikmesi düşülerek, [`beats::onset_latency`]) ve şarkı haritası. Şarkı çözülmez.
///
/// Ritim modelinin sonucu varsa (`net`, en az 8 vuruş) vuruşlar ve ölçü ondan gelir; bölümler,
/// droplar ve enerji yine karelerden. Yoksa ya da boşsa Lyraska'nın kendi takipçisi.
pub fn rhythm_from_frames(
    levels: &[u8],
    meters: &[u8],
    onset: &[f32],
    sample_rate: u32,
    net: Option<&NetRhythm>,
) -> (Option<BeatGrid>, Option<SongMap>) {
    if let Some((net, grid)) = net.and_then(|n| Some((n, n.grid()?))) {
        // Aksak ölçü (9/8, 7/8, 5/8) modelin vuruşlarıyla da aranır (model düzenli ölçülerle eğitildi);
        // ama grup başları modelin vuruşunun en az %60'ı hızındaysa kabul edilir. Sentetik aksak
        // davullarda oran 0,80–0,88; GTZAN'da (aksak şarkı yok) 28 yanlış aksağın 27'sinde 0,40–0,54:
        // takipçi modelin vuruşunu yarıya indirip iki vuruşu bir "grup" sayıyordu.
        let latency = beats::onset_latency(sample_rate, fft_size(sample_rate));
        let aksak = meter::detect(onset, levels, BANDS, &grid, FRAMES_PER_SECOND, latency)
            .filter(|a| a.beat_grid().bpm >= NET_AKSAK_MIN_TEMPO_RATIO * grid.bpm);
        if let Some(aksak) = aksak {
            let grid = aksak.beat_grid();
            let map = structure_for_beats(levels, meters, &grid, Some(&aksak));
            return (Some(grid.clone()), with_grid_fit(map, &grid, true));
        }
        let map = structure::map_song_with_meter(
            levels,
            BANDS,
            &frame_loudness(meters),
            &grid,
            FRAMES_PER_SECOND,
            net.meter(),
        );
        return (Some(grid.clone()), with_grid_fit(map, &grid, false));
    }
    let latency = beats::onset_latency(sample_rate, fft_size(sample_rate));
    // Tempo oktavı (yarısı / iki katı) ızgaranın kendi kanıtıyla seçilir; aksak ölçü düzeltilmiş
    // tempoya göre aranır.
    let tracked = beats::track(onset, FRAMES_PER_SECOND, latency)
        .map(|g| tempo::resolve_octave(g, onset, levels, BANDS, FRAMES_PER_SECOND, latency));
    // Aksak ölçü (9/8, 7/8, 5/8): vuruşlar grup başları olur, ölçü başları sekizlik ızgarasından.
    let aksak = tracked
        .as_ref()
        .and_then(|g| meter::detect(onset, levels, BANDS, g, FRAMES_PER_SECOND, latency));
    let grid = match &aksak {
        Some(aksak) => Some(aksak.beat_grid()),
        None => tracked,
    };
    let map = grid
        .as_ref()
        .and_then(|grid| structure_for_beats(levels, meters, grid, aksak.as_ref()));
    let map = match &grid {
        Some(grid) => with_grid_fit(map, grid, aksak.is_some()),
        None => map,
    };
    (grid, map)
}

/// Şarkı haritasına vuruş ızgarasının uydurmasını ve "DJ'e hazır" bayrağını koyar
/// ([`super::grid_fit::assess`]). Aksak ölçüde vuruşlar eşit aralıklı grup başları olmadığından
/// bayrak kapalıdır. Yalnızca ritim parçasının hesabıdır (kareler ve model vuruşları saklıdır).
fn with_grid_fit(map: Option<SongMap>, grid: &BeatGrid, irregular: bool) -> Option<SongMap> {
    map.map(|mut map| {
        map.grid_fit = grid_fit::assess(
            &grid.beats,
            grid.variable_tempo,
            irregular,
            map.meter_confidence,
        );
        map
    })
}

/// Verilen vuruşlara göre şarkı yapısı (ölçü başları, bölümler, droplar, enerji): analizin
/// kendi vuruşlarıyla ya da kullanıcının işaretlediği vuruşlarla ([`super::map_file`]).
pub fn structure_for_beats(
    levels: &[u8],
    meters: &[u8],
    grid: &BeatGrid,
    aksak: Option<&meter::Aksak>,
) -> Option<SongMap> {
    structure::map_song(
        levels,
        BANDS,
        &frame_loudness(meters),
        grid,
        FRAMES_PER_SECOND,
        aksak,
    )
}

/// Kare başına ses yüksekliği: iki kanalın etkin seviyesinin ortalaması.
fn frame_loudness(meters: &[u8]) -> Vec<f32> {
    meters
        .chunks_exact(VALUES_PER_FRAME)
        .filter_map(levels::decode_frame)
        .map(|m| 0.5 * (m.rms_db[0] + m.rms_db[1]))
        .collect()
}

/// Önbellekteki kaydın eskimiş parçalarını yeniden hesaplayıp `target`'ı tamamlar.
///
/// Kareler hemen okunabilir (görseller beklemez); geçerli ses yüksekliği hemen yayımlanır.
/// - Ritim eskiyse saklanan karelerden hesaplanır: şarkı **çözülmez**.
/// - Ses yüksekliği, bas tepeleri ya da ton eskiyse şarkı bir kez çözülür ve yalnızca eskimiş
///   olan ölçülür (bant kareleri yeniden hesaplanmaz).
///
/// `open` şarkıyı açar; yalnızca gerektiğinde çağrılır (çözme ya da örnekleme hızı
/// bilinmeyen eski kayıtta başlığı okumak için). Açılamaz ya da iptal edilirse analiz bitmiş
/// sayılmaz ve `false` döner. `pace` her çözülen parçadan sonra çağrılır ([`analyze_paced`]).
/// Önbellekteki kareleri ve (eskimemişse) ses yüksekliğini hemen yayımlar. Yenileme ayrı iş
/// parçacığında ve belki bekleyerek (önce çalan şarkı) başlar; görseller onu beklemesin diye
/// çağıran bunu iş parçacığını açmadan önce çağırır.
pub fn publish_cached(target: &Spectrogram, cached: &CachedAnalysis) {
    target.push(
        &cached.saved.levels,
        &cached.saved.meters,
        &cached.saved.onset,
    );
    if !cached.stale.loudness {
        target.set_measured_loudness(cached.saved.loudness);
    }
}

///
/// Ritim modelinin sonucu eskiyse (`stale.net`; yalnızca model kurulumdaysa) şarkı çözülür ve model
/// çalışır; ritim önce karelerden yayımlanır, model bitince onunla yenilenir.
///
/// `net_threads`: ritim modelinin aynı anda çalıştırdığı parça (arka planda
/// [`BACKGROUND_NET_THREADS`], çalan şarkıda daha çok).
pub fn refresh_paced(
    cached: CachedAnalysis,
    open: &mut dyn FnMut() -> Option<Decoder>,
    target: &Spectrogram,
    pace: &mut dyn FnMut(),
    net_threads: usize,
) -> bool {
    shared_run(net_threads, |net| {
        refresh_paced_with(cached, open, target, pace, net)
    })
}

/// [`refresh_paced`]; ritim modeli açıkça verilir (testler deneme modeliyle). Ton paketi kuruluysa
/// ([`key_net::shared`]) eskiyen ton onunla bulunur.
pub fn refresh_paced_with(
    cached: CachedAnalysis,
    open: &mut dyn FnMut() -> Option<Decoder>,
    target: &Spectrogram,
    pace: &mut dyn FnMut(),
    net: Option<NetRun>,
) -> bool {
    let key = key_net::shared();
    refresh_paced_with_key(cached, open, target, pace, net, key.as_deref())
}

/// [`refresh_paced_with`]; ton paketinin ağı da açıkça verilir (testler deneme modeliyle).
pub fn refresh_paced_with_key(
    cached: CachedAnalysis,
    open: &mut dyn FnMut() -> Option<Decoder>,
    target: &Spectrogram,
    pace: &mut dyn FnMut(),
    net: Option<NetRun>,
    key_net: Option<&KeyNet>,
) -> bool {
    // Model ancak varsa çalışır: yoksa eski kaydın modelsiz ritmi karelerden yeniden hesaplanır.
    let net = net.filter(|_| cached.stale.net);
    // Kareler çağıran tarafından önceden yayımlanmış olabilir ([`publish_cached`]); iki kez
    // eklenmesin.
    if target.ready_frames() == 0 {
        publish_cached(target, &cached);
    }
    let CachedAnalysis { saved, stale, .. } = cached;
    let mut sample_rate = saved.sample_rate;
    let mut loudness = saved.loudness;
    let mut bass_peaks = saved.bass_peaks;
    let mut key = saved.key;
    let mut net_audio = None;
    // Önbellekteki modelin sonucu (eskimemişse) ritmi kurar.
    let saved_net = saved.net.clone().filter(|_| !stale.net);
    // Yalnızca ritim ve modelin sonucu eskiyse ritim, çözmeyi ve modeli beklemeden karelerden
    // yayımlanır (görseller vuruşsuz kalmasın); model bitince yenilenir.
    let early = net.is_some() && !(stale.loudness || stale.bass || stale.key);
    if let (true, Some(rate)) = (early, sample_rate) {
        let (grid, map) =
            rhythm_from_frames(&saved.levels, &saved.meters, &saved.onset, rate, None);
        target.set_sample_rate(sample_rate);
        target.net_pending.store(true, Ordering::Release);
        target.complete(grid, map, loudness, bass_peaks, key.clone());
    }
    let published = early && sample_rate.is_some();

    if stale.needs_decoding() || net.is_some() {
        let Some(mut decoder) = open() else {
            target.net_pending.store(false, Ordering::Release);
            return false;
        };
        let info = decoder.info().clone();
        let channels = info.channels.max(1);
        sample_rate = Some(info.sample_rate);
        let mut loudness_meter = stale
            .loudness
            .then(|| LoudnessMeter::with_layout(info.sample_rate, channels, info.channel_layout));
        let mut bass_meter = stale
            .bass
            .then(|| BassPeakMeter::new(info.sample_rate, channels));
        let mut chroma = stale.key.then(|| ChromaAnalyzer::new(info.sample_rate));
        // Ton eskidiyse yeniden bulunur; hangi yolların çalışacağını ton kapısı seçer ([`KeyInputs`]).
        let mut key_inputs = stale.key.then(|| KeyInputs::new(key_net, &info));
        net_audio = net.and_then(|_| NetAudio::new(info.sample_rate, info.duration_secs));
        loop {
            if target.is_cancelled() {
                return false;
            }
            pace();
            let chunk = match decoder.next_chunk() {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                // Tam analizdeki gibi: yarıda kesilen ölçüm saklanmaz.
                Err(error) => {
                    target.mark_truncated(&error);
                    break;
                }
            };
            if let Some(inputs) = key_inputs.as_mut() {
                inputs.add_chunk(chunk);
            }
            for frame in chunk.chunks_exact(channels) {
                if let Some(meter) = loudness_meter.as_mut() {
                    meter.add(frame);
                }
                if let Some(meter) = bass_meter.as_mut() {
                    meter.add(frame);
                }
                if chroma.is_some() || net_audio.is_some() {
                    let mono = frame.iter().sum::<Sample>() / channels as Sample;
                    if let Some(chroma) = chroma.as_mut() {
                        chroma.add(mono);
                    }
                    if let Some(audio) = net_audio.as_mut() {
                        audio.add(mono);
                    }
                    if let Some(inputs) = key_inputs.as_mut() {
                        inputs.add_mono(mono);
                    }
                }
            }
        }
        if let Some(meter) = loudness_meter {
            loudness = meter.finish();
        }
        if let Some(meter) = bass_meter {
            bass_peaks = meter.finish();
        }
        if let (Some(chroma), Some(inputs)) = (chroma, key_inputs) {
            let unbroken = !(target.is_cancelled() || target.is_truncated());
            key = Some(inputs.finish(chroma.finish(), unbroken));
        }
    }

    if !published {
        let (grid, map) = if stale.rhythm {
            let rate = match sample_rate {
                Some(rate) => rate,
                None => match open() {
                    Some(decoder) => decoder.info().sample_rate,
                    None => return false,
                },
            };
            sample_rate = Some(rate);
            rhythm_from_frames(
                &saved.levels,
                &saved.meters,
                &saved.onset,
                rate,
                saved_net.as_ref(),
            )
        } else {
            (saved.beats, saved.song_map)
        };
        target.set_sample_rate(sample_rate);
        target.set_net(saved_net);
        target.net_pending.store(net.is_some(), Ordering::Release);
        target.complete(grid, map, loudness, bass_peaks, key);
    }
    if let Some(net) = net {
        if target.is_cancelled() || target.is_truncated() {
            target.net_pending.store(false, Ordering::Release);
            return false;
        }
        target.run_net(net, net_audio.and_then(NetAudio::finish), pace);
    }
    true
}

/// `k`. karenin bittiği örnek (hariç): (k + 1) / 60 saniyeye en yakın örnek.
/// Kare aralığı tam sayı olmayan hızlarda da (ör. 22 050 / 60 = 367,5 örnek) kareler
/// zamanda kaymaz; aralıklar 367 ile 368 arasında değişir.
fn frame_end(k: u64, sample_rate: u32) -> u64 {
    let fps = FRAMES_PER_SECOND as u64;
    ((k + 1) * u64::from(sample_rate) * 2 + fps) / (2 * fps)
}

/// Bir bandın FFT'den nasıl okunduğu.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BandPick {
    /// Bant bir kutudan geniş: [başlangıç, bitiş) kutularının en güçlüsü.
    Range(usize, usize),
    /// Bant bir kutudan dar (alt bantlar): bant ortasındaki kesirli kutuda komşu kutular arası
    /// doğrusal ara değer. Komşu bantlar aynı kutuyu paylaşsa da her biri kendi frekansına
    /// göre farklı okunur; eskiden ilk 3–5 bant birbirinin kopyasıydı (ANL-02).
    Interpolate(f64),
}

/// Bir pencereyi frekans bantlarına ayıran FFT çözümleyici.
struct BandAnalyzer {
    fft: Arc<dyn Fft<f64>>,
    hann: Vec<f64>,
    buffer: Vec<Complex<f64>>,
    /// Her bandın FFT'den okunuşu.
    picks: Vec<BandPick>,
    /// Her bandın orta frekansına göre eğim düzeltmesi (dB).
    tilt: Vec<f64>,
    /// Tam ölçekli bir sinüsün 0 dB çıkması için ölçek.
    norm: f64,
    /// Aynı FFT'den beat takibi için başlangıç gücü.
    onset: OnsetDetector,
}

impl BandAnalyzer {
    fn new(sample_rate: u32) -> Self {
        let fft_size = fft_size(sample_rate);
        let fft = FftPlanner::new().plan_fft_forward(fft_size);
        let hann: Vec<f64> = (0..fft_size)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / fft_size as f64).cos())
            .collect();
        let norm = 2.0 / hann.iter().sum::<f64>();
        let edges = band_edges(BANDS, f64::from(sample_rate));
        let bin_hz = f64::from(sample_rate) / fft_size as f64;
        let max_bin = fft_size / 2;
        let picks = edges
            .windows(2)
            .map(|e| {
                if e[1] - e[0] < bin_hz {
                    let center = ((e[0] * e[1]).sqrt() / bin_hz).clamp(1.0, (max_bin - 1) as f64);
                    return BandPick::Interpolate(center);
                }
                let start = ((e[0] / bin_hz).round() as usize).clamp(1, max_bin - 1);
                let end = ((e[1] / bin_hz).round() as usize).clamp(start + 1, max_bin);
                BandPick::Range(start, end)
            })
            .collect();
        let tilt = edges
            .windows(2)
            .map(|e| TILT_DB_PER_OCTAVE * ((e[0] * e[1]).sqrt() / 1000.0).log2())
            .collect();
        Self {
            fft,
            hann,
            buffer: vec![Complex::default(); fft_size],
            picks,
            tilt,
            norm,
            onset: OnsetDetector::new(sample_rate, fft_size),
        }
    }

    /// `window` dairesel tampondur; en eski örnek `head` konumundadır.
    /// Bant seviyelerini ve başlangıç gücünü döndürür.
    fn process(&mut self, window: &[Sample], head: usize) -> ([u8; BANDS], f32) {
        let ordered = window[head..].iter().chain(&window[..head]);
        for ((dst, &x), &w) in self.buffer.iter_mut().zip(ordered).zip(&self.hann) {
            *dst = Complex::new(x * w, 0.0);
        }
        self.fft.process(&mut self.buffer);

        let mut out = [0u8; BANDS];
        for (band, &pick) in self.picks.iter().enumerate() {
            let peak = match pick {
                // Banttaki en güçlü bileşen: dar bantlarda tek bir notayı da yakalar.
                BandPick::Range(start, end) => self.buffer[start..end]
                    .iter()
                    .map(|c| c.norm())
                    .fold(0.0, f64::max),
                BandPick::Interpolate(center) => {
                    let low = center.floor() as usize;
                    let t = center - low as f64;
                    let a = self.buffer[low].norm();
                    let b = self.buffer[(low + 1).min(self.buffer.len() - 1)].norm();
                    a + (b - a) * t
                }
            } * self.norm;
            let db = 20.0 * peak.max(1e-12).log10() + self.tilt[band];
            out[band] = to_level(db);
        }
        (out, self.onset.process(&self.buffer, self.norm))
    }
}

/// Desibeli 0..255 seviyeye çevirir.
fn to_level(db: f64) -> u8 {
    let x = ((db - FLOOR_DB) / (CEIL_DB - FLOOR_DB)).clamp(0.0, 1.0);
    (x * 255.0).round() as u8
}

/// Her bandın orta frekansı (Hz, geometrik orta).
pub fn band_centers(sample_rate: f64) -> [f64; BANDS] {
    let edges = band_edges(BANDS, sample_rate);
    std::array::from_fn(|i| (edges[i] * edges[i + 1]).sqrt())
}

/// Seviyeyi (0..1) verilen desibel kadar kaydırır: ekolayzer gibi sonradan
/// uygulanan kazançlar görsellerde de görünsün. Sessiz (0) bantlar sessiz kalır.
pub fn shift_level(level: f32, db: f64) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    (f64::from(level) + db / (CEIL_DB - FLOOR_DB)).clamp(0.0, 1.0) as f32
}

/// Logaritmik aralıklı bant sınırları (Hz). `bands + 1` değer döner.
/// Üst sınır Nyquist frekansını aşmaz.
pub fn band_edges(bands: usize, sample_rate: f64) -> Vec<f64> {
    let max = MAX_FREQ.min(sample_rate / 2.0 * 0.95);
    let ratio = (max / MIN_FREQ).ln();
    (0..=bands)
        .map(|i| MIN_FREQ * (ratio * i as f64 / bands as f64).exp())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ritim modelinin girişi: sınır içindeki şarkıda kareler `log_mel` ile aynı; sınırı (kare)
    /// aşınca ya da süresi sınırı açıkça aşınca kareler bırakılır.
    #[test]
    fn ritim_girisi_sinir_icinde_aynen_disinda_birakilir() {
        let rate = crate::analysis::rhythm_model::SAMPLE_RATE;
        let samples: Vec<Sample> = (0..30_000).map(|n| (n as f64 * 0.05).sin() * 0.3).collect();
        let feed = |limit: usize, duration: Option<f64>| {
            let mut audio = NetAudio::with_limit(rate, duration, limit)?;
            for &x in &samples {
                audio.add(x);
            }
            audio.finish()
        };
        let as_f32: Vec<f32> = samples.iter().map(|&x| x as f32).collect();
        let expected = crate::analysis::rhythm_model::log_mel(&as_f32);
        let frames = expected.len();
        assert_eq!(feed(frames, None), Some(expected.clone()));
        assert_eq!(
            feed(frames, Some(30_000.0 / f64::from(rate))),
            Some(expected)
        );
        assert_eq!(feed(frames - 1, None), None, "bir kare fazlası bırakılır");
        assert_eq!(feed(10, None), None, "akarken sınırı aşan bırakılır");
        assert!(
            NetAudio::with_limit(rate, Some(4.0 * 60.0 * 60.0 * 2.0), rhythm_net::MAX_FRAMES)
                .is_none(),
            "süresi sınırı açıkça aşan şarkıda kopya kurulmaz"
        );
        assert!(
            NetAudio::with_limit(rate, Some(4.0 * 60.0 * 60.0), rhythm_net::MAX_FRAMES).is_some()
        );
    }
    use crate::analysis::cache::StaleParts;
    use crate::audio::test_util::{
        sine, temp_path, write_caf, write_wav, write_wav_bits, write_wav_extensible,
        write_wav_layout,
    };
    use std::path::Path;

    #[test]
    fn seviye_kaydirma_desibel_olcegine_uyar() {
        // 60 dB'lik ölçekte +6 dB = 0,1 seviye.
        assert!((shift_level(0.5, 6.0) - 0.6).abs() < 1e-6);
        assert!((shift_level(0.5, -12.0) - 0.3).abs() < 1e-6);
        assert_eq!(shift_level(0.95, 12.0), 1.0);
        assert_eq!(shift_level(0.0, 12.0), 0.0, "sessizlik yükseltilmez");
        let centers = band_centers(44100.0);
        assert!(centers[0] > 30.0 && centers[BANDS - 1] < 16_000.0);
        assert!(centers.windows(2).all(|w| w[0] < w[1]));
    }

    fn analyze_file(path: &Path) -> Arc<Spectrogram> {
        let spectrogram = Spectrogram::new();
        analyze(Decoder::open(path).unwrap(), &spectrogram);
        spectrogram
    }

    /// Paketsiz ürün yolunun ton analizi (ritim modeli ve ton paketi yok).
    fn plain_key(path: &Path) -> KeyAnalysis {
        let spectrogram = Spectrogram::new();
        let mut decoder = Decoder::open(path).unwrap();
        analyze_source_with_key(&mut decoder, &spectrogram, &mut || {}, None, None);
        KeyAnalysis::clone(&spectrogram.key().unwrap())
    }

    /// Dosyanın kanal ortalaması, kendi hızında (ürünün ve ölçüm aracının karışımı).
    fn mono_of(path: &Path) -> (Vec<Sample>, u32) {
        let mut decoder = Decoder::open(path).unwrap();
        let rate = decoder.info().sample_rate;
        let channels = decoder.info().channels.max(1);
        let mut mono = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            mono.extend(
                chunk
                    .chunks_exact(channels)
                    .map(|f| f.iter().sum::<Sample>() / channels as Sample),
            );
        }
        (mono, rate)
    }

    /// Ölçüm aracının yolu (`ton_olcum bgate`, BGATE-RUST.md'nin kabul aldığı yol): kanal ortalaması, 44,1 kHz değilse
    /// 8192'lik bloklarla dönüştürücü, `key_bgate::estimate`, `musical_key`.
    fn bgate_reference(path: &Path) -> Option<MusicalKey> {
        let (mono, rate) = mono_of(path);
        let samples = if rate == key_bgate::SAMPLE_RATE {
            mono
        } else {
            let mut converter = Converter::new(rate, 1, key_bgate::SAMPLE_RATE, 1).unwrap();
            let mut out = Vec::new();
            for block in mono.chunks(8192) {
                out.extend_from_slice(converter.process(block).unwrap());
            }
            out.extend_from_slice(converter.finish().unwrap());
            out
        };
        key_bgate::estimate(&samples).map(|k| k.musical_key())
    }

    /// La minör akorları (i–iv–v–i), iki kanal farklı karışımla: kanal ortalaması da sınanır.
    fn a_minor_song(rate: u32) -> std::path::PathBuf {
        let path = temp_path(&format!("bgate-la-minor-{rate}")).with_extension("wav");
        let chords: [[f64; 3]; 4] = [
            [220.0, 261.63, 329.63],
            [146.83, 174.61, 220.0],
            [164.81, 196.0, 246.94],
            [220.0, 261.63, 329.63],
        ];
        let seconds = 8.0;
        write_wav(
            &path,
            rate,
            2,
            (seconds * f64::from(rate)) as usize,
            |i, channel| {
                let t = i as f64 / f64::from(rate);
                let chord = chords[((t / 2.0) as usize).min(3)];
                let gains = if channel == 0 {
                    [0.2, 0.1, 0.15]
                } else {
                    [0.1, 0.2, 0.1]
                };
                chord
                    .iter()
                    .zip(gains)
                    .map(|(&f, g)| {
                        g * ((2.0 * std::f64::consts::PI * f * t).sin()
                            + 0.4 * (4.0 * std::f64::consts::PI * f * t).sin())
                    })
                    .sum()
            },
        );
        path
    }

    #[test]
    fn paketsiz_urun_yolunun_tonu_olcum_aracininkiyle_ayni() {
        // Ön kayıt (BGATE-URUN.md "Veri"): ürün yolu (`BgateAudio`) ölçüm aracıyla aynı hesabı yapar; eşik o aracın
        // sonuçlarıyla seçildi. 48 kHz'te dönüştürme atlanırsa perde ~1,5 yarım ses kayar.
        for rate in [44_100, 48_000] {
            let path = a_minor_song(rate);
            let product = plain_key(&path);
            assert_eq!(product.source, KeySource::Bgate, "{rate} Hz");
            let reference = bgate_reference(&path);
            assert!(reference.is_some());
            assert_eq!(product.key, reference, "{rate} Hz");
            let key = product.key.unwrap();
            assert_eq!((key.tonic, key.minor), (9, true), "{rate} Hz: {key:?}");
        }
    }

    /// Dosyanın tür etiketini değiştiren kaynak (deneme WAV'larında etiket yok).
    struct Etiketli {
        decoder: Decoder,
        info: TrackInfo,
    }

    impl Etiketli {
        fn open(path: &Path, genre: Option<&str>) -> Self {
            let decoder = Decoder::open(path).unwrap();
            let info = TrackInfo {
                genre: genre.map(str::to_owned),
                ..decoder.info().clone()
            };
            Self { decoder, info }
        }
    }

    impl ChunkSource for Etiketli {
        fn info(&self) -> &TrackInfo {
            &self.info
        }

        fn next_chunk(&mut self) -> Result<Option<&[Sample]>, AudioError> {
            self.decoder.next_chunk()
        }
    }

    /// Tür etiketiyle ürünün ton yolu (paket deneme modeliyle ya da paketsiz).
    fn gated_key(path: &Path, genre: Option<&str>, net: Option<&KeyNet>) -> KeyAnalysis {
        let spectrogram = Spectrogram::new();
        let mut source = Etiketli::open(path, genre);
        analyze_source_with_key(&mut source, &spectrogram, &mut || {}, None, net);
        KeyAnalysis::clone(&spectrogram.key().unwrap())
    }

    /// Ölçüm aracının libKeyFinder yolu (`ton_olcum keyfinder`): programın çözücüsü, dosyanın kendi hızı ve kanalları.
    fn keyfinder_reference(path: &Path) -> Option<(u8, bool)> {
        let mut decoder = Decoder::open(path).unwrap();
        let (rate, channels) = (decoder.info().sample_rate, decoder.info().channels);
        let mut analyzer = KeyFinderAnalyzer::new(rate, channels).unwrap();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            analyzer.push(chunk);
        }
        analyzer.finish().unwrap().key
    }

    /// Do majör akorları (I–IV–V–I) altında güçlü Do3 sesi: bgate ve libKeyFinder Do majör der; deneme modeli en güçlü
    /// bandın minör tonunu (do minör) seçer. Uzlaşı (A do minör, B ve C Do majör) Do majördür: ağdan ayrılır.
    fn c_major_song(rate: u32) -> std::path::PathBuf {
        let path = temp_path(&format!("kapi-do-major-{rate}")).with_extension("wav");
        let chords: [[f64; 3]; 4] = [
            [261.63, 329.63, 392.0],
            [174.61, 220.0, 261.63],
            [196.0, 246.94, 293.66],
            [261.63, 329.63, 392.0],
        ];
        let seconds = 8.0;
        write_wav(
            &path,
            rate,
            2,
            (seconds * f64::from(rate)) as usize,
            |i, channel| {
                let t = i as f64 / f64::from(rate);
                let chord = chords[((t / 2.0) as usize).min(3)];
                let tone = |f: f64| {
                    (2.0 * std::f64::consts::PI * f * t).sin()
                        + 0.4 * (4.0 * std::f64::consts::PI * f * t).sin()
                };
                let gain = if channel == 0 { 0.1 } else { 0.08 };
                0.3 * tone(130.81) + chord.iter().map(|&f| gain * tone(f)).sum::<f64>()
            },
        );
        path
    }

    #[test]
    fn ton_kapisi_edm_disi_etikette_uzlasi_edm_ve_etiketsizde_ag() {
        let net = crate::analysis::key_net::test_model();
        let path = c_major_song(48_000);
        // Etiketsiz ve EDM etiketli: yalnızca ağ (bugünkü paketli yol); ikisi aynı.
        let untagged = gated_key(&path, None, Some(&net));
        assert_eq!(untagged.source, KeySource::Net);
        let edm = gated_key(&path, Some("House"), Some(&net));
        assert_eq!(edm, untagged);
        // EDM dışı etiket: üç yöntemin uzlaşısı; her ayak ölçüm araçlarının yoluyla aynı sesten.
        let rock = gated_key(&path, Some("Rock"), Some(&net));
        assert_eq!(rock.source, KeySource::Consensus);
        let a = untagged.key.unwrap();
        let b = bgate_reference(&path).unwrap();
        let c = keyfinder_reference(&path).unwrap();
        let expected = key::consensus((a.tonic, a.minor), (b.tonic, b.minor), c);
        // Örnek bilerek ayrışan: ağ do minör, ötekiler Do majör, uzlaşı Do majör (ağınkinden farklı).
        assert_eq!((a.tonic, a.minor), (0, true), "{a:?}");
        assert_eq!(
            ((b.tonic, b.minor), c),
            ((0, false), (0, false)),
            "{b:?} {c:?}"
        );
        assert_eq!(expected, (0, false));
        let got = rock.key.unwrap();
        assert_eq!(
            (got.tonic, got.minor),
            expected,
            "A {a:?}, B {b:?}, C {c:?}"
        );
        // Güven ağınki; kroma ve akort aynı (parmak izi, bölümler).
        assert_eq!(got.confidence, a.confidence);
        assert_eq!(rock.chroma, untagged.chroma);
        assert_eq!(rock.tuning, untagged.tuning);
    }

    #[test]
    fn paket_yokken_tur_etiketi_tonu_degistirmez() {
        // Paketsiz davranış aynen kalır: etiket ne olursa olsun bgate (ölçülmüş paketsiz kapı yok).
        let path = a_minor_song(44_100);
        let plain = plain_key(&path);
        assert_eq!(plain.source, KeySource::Bgate);
        for genre in [None, Some("House"), Some("Rock")] {
            assert_eq!(gated_key(&path, genre, None), plain, "{genre:?}");
        }
    }

    #[test]
    fn uzlasida_bir_ayak_ton_veremezse_agin_tonu_kalir() {
        // Sessiz şarkı: bgate ve libKeyFinder ton vermez; uzlaşı yolunda ağın sonucu (ya da cevap veremediyse
        // `NetSkipped`) etiketsizdekiyle aynı kalır.
        let path = temp_path("kapi-sessiz").with_extension("wav");
        write_wav(&path, 44_100, 2, 44_100 * 4, |_, _| 0.0);
        let net = crate::analysis::key_net::test_model();
        assert_eq!(keyfinder_reference(&path), None);
        let untagged = gated_key(&path, None, Some(&net));
        assert_ne!(untagged.source, KeySource::Consensus);
        assert_eq!(gated_key(&path, Some("Rock"), Some(&net)), untagged);
    }

    #[test]
    fn bgate_ton_veremezse_kroma_yolunun_tonu_kalir() {
        // Sessiz şarkı: bgate ton vermez (tepe yok). Ton kroma yolununki (aynı sesten `ChromaAnalyzer`), kaynak `Chroma`.
        let path = temp_path("bgate-sessiz").with_extension("wav");
        write_wav(&path, 44_100, 2, 44_100 * 4, |_, _| 0.0);
        assert_eq!(bgate_reference(&path), None);
        let (mono, rate) = mono_of(&path);
        let mut chroma = ChromaAnalyzer::new(rate);
        for &x in &mono {
            chroma.add(x);
        }
        let expected = chroma.finish();
        let product = plain_key(&path);
        assert_eq!(product.source, KeySource::Chroma);
        assert_eq!(product, expected);
    }

    #[test]
    fn bgate_cevapsizken_kroma_analizi_aynen_doner() {
        // Kroma yolunun bir tonu varken bgate ton vermezse (sessiz giriş) analiz olduğu gibi kalır: ton silinmez,
        // kaynak bgate'e dönmez.
        let analysis = KeyAnalysis {
            chroma: vec![[255; 12]; 3],
            key: Some(MusicalKey::new(9, true, 0.8)),
            tuning: 0.01,
            source: KeySource::Chroma,
        };
        let mut silent = BgateAudio::new(48_000).unwrap();
        for _ in 0..48_000 {
            silent.add(0.0);
        }
        let inputs = |bgate| KeyInputs {
            route: KeyRoute::Bgate,
            net: None,
            net_audio: None,
            bgate,
            keyfinder: None,
        };
        assert_eq!(
            inputs(Some(silent)).finish(analysis.clone(), true),
            analysis
        );
        assert_eq!(inputs(None).finish(analysis.clone(), true), analysis);
    }

    /// Çözme ortasında hata veren kaynak (ağ kopması, okunamayan disk).
    struct Kopan {
        decoder: Decoder,
        remaining: usize,
    }

    impl ChunkSource for Kopan {
        fn info(&self) -> &TrackInfo {
            self.decoder.info()
        }

        fn next_chunk(&mut self) -> Result<Option<&[Sample]>, AudioError> {
            if self.remaining == 0 {
                return Err(AudioError::Decode("ağ paylaşımı koptu".to_owned()));
            }
            self.remaining -= 1;
            self.decoder.next_chunk()
        }
    }

    #[test]
    fn yarida_kesilen_cozme_bitmis_sayilir_ama_saklanmaz() {
        let path = drum_song("kopan");
        let mut source = Kopan {
            decoder: Decoder::open(&path).unwrap(),
            remaining: 20,
        };
        let spectrogram = Spectrogram::new();
        analyze_source(&mut source, &spectrogram, &mut || {});
        assert!(
            spectrogram.is_done(),
            "bekleyenler (sıradaki şarkı) serbest kalır"
        );
        assert!(spectrogram.is_truncated());
        assert!(
            spectrogram.ready_frames() > 0,
            "eldeki kareler görseller için kullanılır"
        );
        assert!(
            spectrogram.saved().is_none(),
            "kısa analiz dosya damgasıyla önbelleğe yazılmaz"
        );
        // Dosya sonuna kadar çözülen analiz saklanır (kesilme bayrağı yanlışlıkla kalkmaz).
        let full = analyze_file(&path);
        assert!(!full.is_truncated());
        assert!(full.saved().is_some());
    }

    /// Davullu 22,05 kHz test şarkısı (vuruş, ölçü ve bölüm bulunacak kadar uzun).
    fn drum_song(name: &str) -> std::path::PathBuf {
        let rate = 22_050;
        let (samples, _) = crate::analysis::beats::tests::drum_track(124.0, 0.6, 40.0, rate, 7);
        let path = temp_path(name);
        write_wav(&path, rate, 2, samples.len(), |f, c| {
            (samples[f] * if c == 0 { 1.0 } else { 0.8 }).clamp(-1.0, 1.0)
        });
        path
    }

    /// Tam analizin önbellekte bir parçası eskimiş hâli.
    fn aged(full: &SavedAnalysis, stale: StaleParts) -> CachedAnalysis {
        let mut saved = full.clone();
        if stale.rhythm {
            saved.beats = None;
            saved.song_map = None;
        }
        if stale.loudness {
            saved.loudness = None;
        }
        if stale.bass {
            saved.bass_peaks = None;
        }
        if stale.key {
            saved.key = None;
        }
        CachedAnalysis {
            saved,
            stale,
            timeline: crate::audio::decode::TIMELINE,
        }
    }

    #[test]
    fn eskiyen_ritim_sarki_cozulmeden_karelerden_ayni_hesaplanir() {
        let path = drum_song("ritim-yenile.wav");
        let full = analyze_file(&path).saved().unwrap();
        assert!(full.beats.is_some() && full.song_map.is_some());
        let stale = StaleParts {
            rhythm: true,
            ..StaleParts::default()
        };
        let target = Spectrogram::new();
        let mut opened = 0;
        let mut open = || {
            opened += 1;
            Decoder::open(&path).ok()
        };
        assert!(refresh_paced(
            aged(&full, stale),
            &mut open,
            &target,
            &mut || {},
            1
        ));
        assert_eq!(opened, 0, "örnekleme hızı biliniyor: şarkı hiç açılmadı");
        assert_eq!(target.saved().unwrap(), full, "tam analizle birebir aynı");
        assert!(target.choreography().is_some(), "Yönetmen de kuruldu");

        // Örnekleme hızı bilinmeyen eski kayıt: yalnızca başlık okunur (çözülmez).
        let mut old = aged(&full, stale);
        old.saved.sample_rate = None;
        let target = Spectrogram::new();
        let mut opened = 0;
        let mut open = || {
            opened += 1;
            Decoder::open(&path).ok()
        };
        assert!(refresh_paced(old, &mut open, &target, &mut || {}, 1));
        assert_eq!(opened, 1);
        assert_eq!(target.saved().unwrap(), full);
        std::fs::remove_file(path).ok();
    }

    fn run(net: &RhythmNet) -> Option<NetRun<'_>> {
        Some(NetRun { net, threads: 2 })
    }

    fn analyze_with_net(path: &Path, net: &RhythmNet) -> Arc<Spectrogram> {
        let spectrogram = Spectrogram::new();
        let mut decoder = Decoder::open(path).unwrap();
        analyze_source_with(&mut decoder, &spectrogram, &mut || {}, run(net));
        spectrogram
    }

    #[test]
    fn ritim_modeli_varsa_vuruslar_ve_olcu_ondan_digerleri_ayni() {
        let path = drum_song("model-analiz.wav");
        let net = crate::analysis::rhythm_net::test_model();
        let plain = analyze_file(&path).saved().unwrap();
        assert_eq!(
            plain.net, None,
            "model verilmedi (testlerde kurulumda model yok)"
        );
        let spectrogram = analyze_with_net(&path, &net);
        let saved = spectrogram.saved().unwrap();
        let found = saved.net.clone().expect("modelin sonucu saklanır");
        assert!(found.beats.len() >= 8, "{} vuruş", found.beats.len());

        // Model aynı sesi bağımsız görür: 22 050 Hz mono kopya modelin kendi girişiyle aynı sonucu
        // verir (şarkı 22 050 Hz, dönüştürme yok).
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let audio = crate::analysis::lyrics_model::decode_mono_at(
            &path,
            crate::analysis::rhythm_model::SAMPLE_RATE,
            &cancel,
        )
        .unwrap();
        let direct = net.analyze(&audio, 1, &cancel).unwrap();
        assert_eq!(found.beats, direct.beats);
        assert_eq!(found.downbeats, direct.downbeats);

        // Izgara ve ölçü modelden; ölçü başları ölçünün düzenli dizisi.
        let grid = saved.beats.clone().unwrap();
        assert_eq!(grid, found.grid().unwrap());
        let map = saved.song_map.clone().unwrap();
        let meter = found.meter();
        assert_eq!(
            (map.meter, map.downbeat_phase, map.meter_confidence),
            (meter.meter, meter.downbeat_phase, meter.confidence)
        );
        let expected_downbeats: Vec<f64> = (meter.downbeat_phase..grid.beats.len())
            .step_by(meter.meter)
            .map(|i| grid.beats[i])
            .collect();
        assert_eq!(map.downbeats, expected_downbeats);
        assert!(spectrogram.choreography().is_some());

        // Kareler, ses yüksekliği, bas ve ton modelden etkilenmez.
        assert_eq!(saved.levels, plain.levels);
        assert_eq!(saved.meters, plain.meters);
        assert_eq!(saved.onset, plain.onset);
        assert_eq!(saved.loudness, plain.loudness);
        assert_eq!(saved.bass_peaks, plain.bass_peaks);
        assert_eq!(saved.key, plain.key);

        // Önbellekten kurulunca aynı.
        let restored = Spectrogram::from_saved(saved.clone());
        assert_eq!(restored.saved().unwrap(), saved);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn model_calisirken_iptal_edilince_modelsiz_saklanir() {
        let path = drum_song("model-iptal.wav");
        let net = crate::analysis::rhythm_net::test_model();
        let plain = analyze_file(&path).saved().unwrap();
        let spectrogram = Spectrogram::new();
        let mut decoder = Decoder::open(&path).unwrap();
        // Kareler ve ilk ritim bitince (model başlarken) başka şarkı açılır.
        let target = &spectrogram;
        let mut settled_while_running = false;
        let mut pace = || {
            if target.is_done() {
                settled_while_running |= target.is_settled();
                target.cancel();
            }
        };
        analyze_source_with(&mut decoder, target, &mut pace, run(&net));
        assert!(
            !settled_while_running,
            "model sürerken sıradaki şarkı beklemede"
        );
        assert!(spectrogram.is_settled());
        assert!(
            spectrogram.beat_grid().is_some(),
            "görseller karelerin ritmini aldı"
        );
        // Kareler, ses yüksekliği, bas ve ton saklanır; modelin sonucu yok (bir dahaki sefere).
        assert_eq!(spectrogram.saved().unwrap(), plain);
        assert_eq!(spectrogram.rhythm_revision(), 0, "ritim yenilenmedi");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn model_bitince_ritim_yenilenir_ve_sayac_artar() {
        let path = drum_song("model-sayac.wav");
        let net = crate::analysis::rhythm_net::test_model();
        let spectrogram = Spectrogram::new();
        let mut decoder = Decoder::open(&path).unwrap();
        let target = &spectrogram;
        let mut before: Option<(Option<Arc<BeatGrid>>, bool, u64)> = None;
        let mut early_snapshot = false;
        let mut pace = || {
            if target.is_done() && before.is_none() {
                before = Some((
                    target.beat_grid(),
                    target.saved().is_some(),
                    target.rhythm_revision(),
                ));
                early_snapshot = target.snapshot().is_some();
            }
        };
        analyze_source_with(&mut decoder, target, &mut pace, run(&net));
        let (first_grid, saved_early, revision) =
            before.expect("model parçaları arasında çağrıldı");
        assert!(first_grid.is_some(), "önce karelerin ritmi");
        assert!(!saved_early, "model sürerken saklanmaz");
        assert!(early_snapshot, "ama harita aktarımı için anlık hâli hazır");
        assert_eq!(revision, 0);
        assert_eq!(spectrogram.rhythm_revision(), 1);
        let net_grid = spectrogram.net_rhythm().unwrap().grid().unwrap();
        assert_eq!(*spectrogram.beat_grid().unwrap(), net_grid);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn modelin_girisi_yeniden_ornekleme_sonrasi_ayni() {
        // 44,1 kHz şarkı: analizin 22 050 Hz kopyası, şarkının 22 050 Hz'e çözülmüş hâliyle aynı
        // sonucu verir (dönüştürücünün gecikmesi ve uzunluğu doğru).
        let rate = 44_100;
        let (samples, _) = crate::analysis::beats::tests::drum_track(124.0, 0.6, 40.0, rate, 7);
        let path = temp_path("model-44k.wav");
        write_wav(&path, rate, 2, samples.len(), |f, _| {
            samples[f].clamp(-1.0, 1.0)
        });
        let net = crate::analysis::rhythm_net::test_model();
        let found = analyze_with_net(&path, &net).saved().unwrap().net.unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let audio = crate::analysis::lyrics_model::decode_mono_at(
            &path,
            crate::analysis::rhythm_model::SAMPLE_RATE,
            &cancel,
        )
        .unwrap();
        assert_eq!(audio.len(), samples.len() / 2, "uzunluk yarıya iner");
        let direct = net.analyze(&audio, 1, &cancel).unwrap();
        assert!(found.beats.len() >= 8);
        assert_eq!(found.beats, direct.beats);
        assert_eq!(found.downbeats, direct.downbeats);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn modelin_sonucu_eski_kayitta_tek_cozmeyle_eklenir() {
        let path = drum_song("model-yenile.wav");
        let net = crate::analysis::rhythm_net::test_model();
        let plain = analyze_file(&path).saved().unwrap();
        let full = analyze_with_net(&path, &net).saved().unwrap();
        // Modelsiz analiz edilmiş kayıt, model kurulduktan sonra: model ve ritim eski.
        let stale = StaleParts {
            rhythm: true,
            net: true,
            ..StaleParts::default()
        };
        let target = Spectrogram::new();
        let mut opened = 0;
        let mut grid_before_decoding = false;
        let mut open = || {
            opened += 1;
            grid_before_decoding = target.beat_grid().is_some();
            Decoder::open(&path).ok()
        };
        // `pace` çözülen her parçadan ve modelin her parça grubundan önce çağrılır; sonuncusu modelin.
        let mut paces = 0;
        assert!(refresh_paced_with(
            aged(&plain, stale),
            &mut open,
            &target,
            &mut || paces += 1,
            run(&net)
        ));
        assert_eq!(opened, 1, "şarkı bir kez çözüldü");
        assert!(
            grid_before_decoding,
            "ritim çözmeyi beklemeden karelerden yayımlandı"
        );
        assert_eq!(target.saved().unwrap(), full, "tam analizle birebir aynı");

        // Ses yüksekliği de eskiyse: aynı sonuç, tek çözme.
        let both = StaleParts {
            loudness: true,
            ..stale
        };
        let target = Spectrogram::new();
        let mut opened = 0;
        let mut open = || {
            opened += 1;
            Decoder::open(&path).ok()
        };
        assert!(refresh_paced_with(
            aged(&plain, both),
            &mut open,
            &target,
            &mut || {},
            run(&net)
        ));
        assert_eq!(opened, 1);
        assert_eq!(target.saved().unwrap(), full);

        // Model sürerken iptal (son `pace`, modelin ilk parça grubu): diğer parçalar saklanabilir,
        // modelin sonucu yok.
        let target = Spectrogram::new();
        let mut open = || Decoder::open(&path).ok();
        let t = &target;
        let mut count = 0;
        let mut pace = || {
            count += 1;
            if count == paces {
                t.cancel();
            }
        };
        assert!(refresh_paced_with(
            aged(&plain, stale),
            &mut open,
            t,
            &mut pace,
            run(&net)
        ));
        assert!(target.is_settled());
        assert_eq!(target.saved().unwrap().net, None);

        // Ritmi eskiyen ama modelin sonucu güncel kayıt: model çalışmaz, şarkı çözülmez.
        let mut cached = aged(
            &full,
            StaleParts {
                rhythm: true,
                ..StaleParts::default()
            },
        );
        cached.saved.net = full.net.clone();
        let target = Spectrogram::new();
        let mut opened = 0;
        let mut open = || {
            opened += 1;
            Decoder::open(&path).ok()
        };
        assert!(refresh_paced_with(
            cached,
            &mut open,
            &target,
            &mut || {},
            run(&net)
        ));
        assert_eq!(opened, 0);
        assert_eq!(target.saved().unwrap(), full);
        std::fs::remove_file(path).ok();
    }

    /// Düzenli aralıklı "model vuruşları" (sn) ve her dördüncüsü ölçü başı.
    fn regular_net(bpm: f64, seconds: f64) -> NetRhythm {
        let beats: Vec<f64> = (0..)
            .map(|i| 0.2 + f64::from(i) * 60.0 / bpm)
            .take_while(|&t| t < seconds)
            .collect();
        let downbeats = beats.iter().step_by(4).copied().collect();
        NetRhythm { beats, downbeats }
    }

    #[test]
    fn model_varken_aksak_modelin_vurusunu_yariya_indirmiyorsa_kabul_edilir() {
        // 9/8 (2+2+2+3), sekizlik 200 BPM: grup başları ortalama 200 / 2,25 ≈ 88,9 BPM.
        let rate = 22_050;
        let (samples, _, _) =
            crate::analysis::meter::tests::aksak_drums(200.0, &[2, 2, 2, 3], 40.0, rate);
        let path = temp_path("aksak-model.wav");
        write_wav(&path, rate, 1, samples.len(), |f, _| {
            samples[f].clamp(-1.0, 1.0)
        });
        let saved = analyze_file(&path).saved().unwrap();
        assert_eq!(saved.song_map.as_ref().unwrap().grouping, vec![2, 2, 2, 3]);
        let rhythm = |net: &NetRhythm| {
            rhythm_from_frames(&saved.levels, &saved.meters, &saved.onset, rate, Some(net))
        };
        // Model grup başları hızında (gerçek aksak şarkıda görülen: oran ~0,8–0,9): aksak kalır.
        let (_, map) = rhythm(&regular_net(100.0, 40.0));
        assert_eq!(map.unwrap().grouping, vec![2, 2, 2, 3]);
        // Model iki katı hızda (GTZAN'daki yanlış aksakların oranı ~0,45): aksak, modelin vuruşunu
        // yarıya indirirdi; modelin ızgarası kalır.
        let net = regular_net(197.0, 40.0);
        let (grid, map) = rhythm(&net);
        assert!(map.unwrap().grouping.is_empty());
        assert_eq!(grid.unwrap(), net.grid().unwrap());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn ritim_izgara_uydurmasini_haritaya_koyar_gosterilen_bpm_ayni_kalir() {
        let path = drum_song("izgara-uydurma.wav");
        let saved = analyze_file(&path).saved().unwrap();
        let rate = 22_050;
        // Model vuruşları 128,37 BPM (düzenli ölçü, her dördüncüsü ölçü başı).
        let net = regular_net(128.37, 40.0);
        let (grid, map) =
            rhythm_from_frames(&saved.levels, &saved.meters, &saved.onset, rate, Some(&net));
        let (grid, map) = (grid.unwrap(), map.unwrap());
        // Gösterilen BPM eskisi gibi 0,1'e yuvarlı; yuvarlanmamışı haritada.
        assert_eq!(grid.bpm, 128.4);
        let fit = &map.grid_fit;
        assert!((fit.bpm_exact - 128.37).abs() < 1e-6, "{fit:?}");
        assert!(fit.residual_p95_ms < 0.01, "{fit:?}");
        assert!(fit.dj_ready, "{fit:?}");
        assert_eq!(fit.segments.len(), 1);
        // Düzenli ölçü başı yoksa (model ölçü başı vermedi) ölçü güveni 0: bayrak kapalı.
        let without_bars = NetRhythm {
            downbeats: Vec::new(),
            ..net.clone()
        };
        let (_, map) = rhythm_from_frames(
            &saved.levels,
            &saved.meters,
            &saved.onset,
            rate,
            Some(&without_bars),
        );
        let fit = map.unwrap().grid_fit;
        assert!(!fit.dj_ready && fit.bpm_exact > 0.0, "{fit:?}");
        // Modelsiz yol (kendi takipçisi) de uydurur; aksak olmayan davul şarkısında tempo ~124.
        let (_, map) = rhythm_from_frames(&saved.levels, &saved.meters, &saved.onset, rate, None);
        let fit = map.unwrap().grid_fit;
        assert!((fit.bpm_exact - 124.0).abs() < 1.0, "{fit:?}");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn eskiyen_ses_yuksekligi_bas_tepeleri_ve_ton_tek_cozmeyle_ayni_olculur() {
        let path = drum_song("olcum-yenile.wav");
        let full = analyze_file(&path).saved().unwrap();
        assert!(full.loudness.is_some() && full.bass_peaks.is_some());
        for stale in [
            StaleParts {
                loudness: true,
                ..StaleParts::default()
            },
            StaleParts {
                bass: true,
                ..StaleParts::default()
            },
            StaleParts {
                key: true,
                ..StaleParts::default()
            },
            StaleParts {
                rhythm: true,
                loudness: true,
                bass: true,
                key: true,
                net: false,
            },
        ] {
            let target = Spectrogram::new();
            let mut opened = 0;
            let mut open = || {
                opened += 1;
                Decoder::open(&path).ok()
            };
            let mut chunks = 0;
            assert!(refresh_paced(
                aged(&full, stale),
                &mut open,
                &target,
                &mut || chunks += 1,
                1
            ));
            assert_eq!(opened, 1, "{stale:?}: bir kez çözülür");
            assert!(chunks > 0, "arka planda işlemciyi paylaşır (pace)");
            assert_eq!(target.saved().unwrap(), full, "{stale:?}");
        }
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn yenileme_acilamaz_ya_da_iptal_edilirse_bitmis_sayilmaz() {
        let path = drum_song("yenile-iptal.wav");
        let full = analyze_file(&path).saved().unwrap();
        let stale = StaleParts {
            loudness: true,
            ..StaleParts::default()
        };
        // Dosya açılamadı: eksik ölçüm "sessiz şarkı" diye saklanmasın.
        let target = Spectrogram::new();
        assert!(!refresh_paced(
            aged(&full, stale),
            &mut || None,
            &target,
            &mut || {},
            1
        ));
        assert!(target.saved().is_none());
        // Görseller yine de kareleri hemen kullanabilir.
        assert_eq!(target.ready_frames(), full.frames());

        let target = Spectrogram::new();
        target.cancel();
        let mut open = || Decoder::open(&path).ok();
        assert!(!refresh_paced(
            aged(&full, stale),
            &mut open,
            &target,
            &mut || {},
            1
        ));
        assert!(target.saved().is_none());
        std::fs::remove_file(path).ok();
    }

    fn band_of(freq: f64, rate: f64) -> usize {
        let edges = band_edges(BANDS, rate);
        edges
            .windows(2)
            .position(|e| freq >= e[0] && freq < e[1])
            .unwrap()
    }

    #[test]
    fn her_ornekleme_hizinda_saniyede_tam_60_kare() {
        // 22 050 / 60 = 367,5 gibi tam bölünmeyen hızlarda kare aralığı yuvarlanınca
        // kareler zamanda kayıyordu (4. dakikada ~0,3 sn): görüntü ve vuruşlar sesten
        // önce ya da sonra gelirdi.
        for rate in [8_000, 22_050, 32_000, 44_100] {
            let path = temp_path(&format!("kare-{rate}.wav"));
            let frames = rate as usize * 60;
            write_wav(&path, rate, 1, frames, |i, _| 0.1 * sine(440.0, rate, i));
            let spectrogram = analyze_file(&path);
            assert_eq!(spectrogram.ready_frames(), 3_600, "{rate} Hz");
            std::fs::remove_file(path).ok();
        }
    }

    #[test]
    fn bant_sinirlari_logaritmik_ve_artan() {
        let edges = band_edges(BANDS, 44_100.0);
        assert_eq!(edges.len(), BANDS + 1);
        assert!((edges[0] - MIN_FREQ).abs() < 1e-9);
        assert!((edges[BANDS] - MAX_FREQ).abs() < 1e-6);
        let ratios: Vec<f64> = edges.windows(2).map(|e| e[1] / e[0]).collect();
        assert!(
            ratios.iter().all(|r| (r - ratios[0]).abs() < 1e-9),
            "eşit oranlı olmalı"
        );
        // Düşük örnekleme hızında Nyquist aşılmaz.
        assert!(band_edges(BANDS, 16_000.0)[BANDS] < 8_000.0);
    }

    #[test]
    fn sinus_dogru_bantta_en_yuksek_cikar() {
        let path = temp_path("spektrum-1k.wav");
        let rate = 44_100;
        write_wav(&path, rate, 2, rate as usize, |f, _| {
            0.5 * sine(1000.0, rate, f)
        });
        let spectrogram = analyze_file(&path);
        assert!(spectrogram.is_done());

        let frame = spectrogram.frame_at(0.5).unwrap();
        let loudest = frame
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert_eq!(loudest, band_of(1000.0, f64::from(rate)));
        assert!(
            frame[loudest] > 0.8,
            "1 kHz bandı güçlü olmalı: {}",
            frame[loudest]
        );
        // Uzak bantlar sessiz kalır.
        assert!(frame[0] < 0.2 && frame[BANDS - 1] < 0.2, "{frame:?}");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn kanal_seviyeleri_ve_vu_referansi_hesaplanir() {
        let path = temp_path("seviye-stereo.wav");
        let rate = 44_100;
        // Sol kanal -6 dB tepeli sinüs, sağ kanal sessiz; 2 saniye.
        write_wav(&path, rate, 2, 2 * rate as usize, |f, ch| {
            if ch == 0 {
                0.5 * sine(440.0, rate, f)
            } else {
                0.0
            }
        });
        let spectrogram = analyze_file(&path);
        let levels = spectrogram.meters_at(1.0).unwrap();
        assert!((levels.peak_db[0] + 6.0).abs() < 0.3, "{levels:?}");
        assert!((levels.rms_db[0] + 9.0).abs() < 0.3, "{levels:?}");
        assert_eq!(levels.rms_db[1], levels::FLOOR_DB);
        // Sabit seviyeli şarkıda 0 VU, o seviyedir.
        let reference = spectrogram.vu_reference_db().unwrap();
        assert!((reference + 9.0).abs() < 0.3, "{reference}");
        assert!(spectrogram.meters_at(2.5).is_none());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn saklanan_analizden_ayni_spektrogram_kurulur() {
        // 120 BPM tıklamalar üstünde 200 Hz ton: vuruşlar ve seviyeler olsun.
        let path = temp_path("spektrum-sakla.wav");
        let rate = 22_050;
        write_wav(&path, rate, 2, rate as usize * 8, |frame, _| {
            let t = frame as f64 / f64::from(rate);
            let click = if (t * 2.0).fract() < 0.01 { 0.8 } else { 0.0 };
            click + 0.2 * (2.0 * std::f64::consts::PI * 200.0 * t).sin()
        });
        let original = Spectrogram::new();
        analyze(Decoder::open(&path).unwrap(), &original);
        let saved = original.saved().expect("analiz bitti");
        assert!(saved.is_consistent());
        assert!(saved.bass_peaks.is_some(), "bas tepeleri ölçüldü");
        assert!(saved.beats.is_some(), "tıklamalarda tempo bulunur");

        let restored = Spectrogram::from_saved(saved.clone());
        assert!(restored.is_done());
        assert_eq!(restored.ready_frames(), original.ready_frames());
        assert_eq!(restored.saved(), Some(saved));
        for seconds in [0.5, 3.0, 7.5] {
            assert_eq!(restored.frame_at(seconds), original.frame_at(seconds));
            assert_eq!(restored.meters_at(seconds), original.meters_at(seconds));
        }
        assert_eq!(restored.vu_reference_db(), original.vu_reference_db());
        assert_eq!(restored.beat_grid(), original.beat_grid());
        assert_eq!(restored.song_map(), original.song_map());
        assert_eq!(
            restored.choreography().is_some(),
            original.choreography().is_some()
        );
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn bitmeyen_analiz_saklanmaz() {
        assert_eq!(Spectrogram::new().saved(), None);
    }

    #[test]
    fn sessizlik_sifir_seviye_verir_ve_kare_sayisi_dogru() {
        let path = temp_path("spektrum-sessiz.wav");
        write_wav(&path, 48_000, 1, 96_000, |_, _| 0.0); // 2 saniye
        let spectrogram = analyze_file(&path);
        assert_eq!(spectrogram.ready_frames(), 120, "saniyede 60 kare");
        assert!(spectrogram.frame_at(1.0).unwrap().iter().all(|&l| l == 0.0));
        assert!(
            spectrogram.frame_at(2.5).is_none(),
            "şarkı sonrası kare yok"
        );
        assert!(spectrogram.frame_at(-1.0).is_none());
        assert_eq!(
            spectrogram.meters_at(1.0).unwrap().peak_db,
            [levels::FLOOR_DB; 2]
        );
        assert_eq!(spectrogram.vu_reference_db(), None);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn kare_zamani_sesle_hizali() {
        // İlk yarı sessiz, ikinci yarı 200 Hz: geçiş 1,0 saniyede görünmeli.
        let path = temp_path("spektrum-gecis.wav");
        let rate = 44_100;
        write_wav(&path, rate, 1, rate as usize * 2, |f, _| {
            if f < rate as usize {
                0.0
            } else {
                0.5 * sine(200.0, rate, f)
            }
        });
        let spectrogram = analyze_file(&path);
        let band = band_of(200.0, f64::from(rate));
        assert!(spectrogram.frame_at(0.9).unwrap()[band] < 0.1);
        assert!(spectrogram.frame_at(1.1).unwrap()[band] > 0.7);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn kare_icerigi_her_hizda_sesle_ayni_anda() {
        // Sessizlikten 1 kHz'e keskin geçiş tam 1,000 saniyede. Karenin içeriği pencere ortasına
        // göre okunduğundan geçiş her hızda ±9 ms içinde görünür (kare adımı 16,7 ms). Eskiden
        // 44,1 kHz'te ~15 ms, 8 kHz'te ~120 ms geç görünürdü (ANL-03).
        for rate in [8_000u32, 22_050, 44_100, 48_000, 96_000, 192_000] {
            let path = temp_path("spektrum-hiza.wav");
            write_wav(&path, rate, 1, rate as usize * 2, |f, _| {
                if f < rate as usize {
                    0.0
                } else {
                    0.5 * sine(1000.0, rate, f)
                }
            });
            let spectrogram = analyze_file(&path);
            let band = band_of(1000.0, f64::from(rate));
            let steady = spectrogram.frame_at(1.5).unwrap()[band];
            // Hann penceresinin yarısı sesteyken kutu genliği yarıya (−6 dB = 0,1 seviye) iner.
            let threshold = steady - 0.1;
            let crossing = (900..1100)
                .map(|ms| ms as f64 / 1000.0)
                .find(|&s| spectrogram.frame_at(s).unwrap()[band] >= threshold)
                .expect("geçiş görünmeli");
            let error_ms = (crossing - 1.0) * 1000.0;
            eprintln!("{rate} Hz: geçiş {error_ms:+.1} ms");
            assert!(
                error_ms.abs() <= 9.0,
                "{rate} Hz: geçiş {error_ms:+.1} ms kaydı"
            );
            std::fs::remove_file(path).ok();
        }
    }

    #[test]
    fn alt_bantlar_birbirinin_kopyasi_degil() {
        // 44,1 kHz'te FFT kutusu 21,5 Hz; ilk bantlar bundan dar. Eskiden bant 0 ile 2 aynı
        // kutudan okunur, aynı hareketi yapardı. 33 Hz tonunda bant 0, 48 Hz tonunda bant 2
        // öne çıkmalı (ANL-02).
        let rate = 44_100;
        let mut levels = Vec::new();
        for freq in [33.0, 48.0] {
            let path = temp_path("spektrum-bas.wav");
            write_wav(&path, rate, 1, rate as usize * 2, |f, _| {
                0.5 * sine(freq, rate, f)
            });
            levels.push(analyze_file(&path).frame_at(1.0).unwrap());
            std::fs::remove_file(path).ok();
        }
        let (b0, b2) = (
            band_of(33.0, f64::from(rate)),
            band_of(48.0, f64::from(rate)),
        );
        assert_ne!(b0, b2);
        assert!(
            levels[0][b0] > levels[0][b2],
            "33 Hz: {:?}",
            &levels[0][..4]
        );
        assert!(
            levels[1][b2] > levels[1][b0],
            "48 Hz: {:?}",
            &levels[1][..4]
        );
        assert_ne!(levels[0][b0 + 1], levels[0][b0], "komşu bant kopya değil");
    }

    #[test]
    fn fft_penceresi_yuksek_hizda_katlanir_suresi_sabit() {
        assert_eq!(fft_size(44_100), 2048);
        assert_eq!(fft_size(48_000), 2048);
        assert_eq!(fft_size(88_200), 4096);
        assert_eq!(fft_size(96_000), 4096);
        assert_eq!(fft_size(176_400), 8192);
        assert_eq!(fft_size(192_000), 8192);
        // Pencere kare adımından (1/60 sn) hiçbir hızda kısa değil.
        for rate in [44_100u32, 96_000, 192_000] {
            assert!(
                fft_size(rate) as f64 >= f64::from(rate) / FRAMES_PER_SECOND,
                "{rate}"
            );
        }
    }

    #[test]
    fn iptal_edilen_analiz_durur() {
        let path = temp_path("spektrum-iptal.wav");
        write_wav(&path, 8_000, 1, 80_000, |f, _| sine(440.0, 8_000, f));
        let spectrogram = Spectrogram::new();
        spectrogram.cancel();
        analyze(Decoder::open(&path).unwrap(), &spectrogram);
        assert!(!spectrogram.is_done());
        assert_eq!(spectrogram.ready_frames(), 0);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn hizli_olcum_ilk_saniyelerden_erken_tahmin_yayimlar() {
        // 8 sn: ilk 5 sn yarım genlik (−6 LUFS), sonrası −8 dB daha sessiz (göreli kapının
        // üstünde). Erken tahmin yalnızca ilk 5 sn'yi görür; kesin ölçüm bütünü (daha sessiz).
        // Kesin ölçüm gelince tahmin dışarıya verilmez (SES-04).
        let path = temp_path("spektrum-erken.wav");
        let rate = 8_000;
        write_wav(&path, rate, 1, rate as usize * 8, |f, _| {
            let gain = if f < rate as usize * 5 { 0.5 } else { 0.2 };
            gain * sine(1000.0, rate, f)
        });
        let quick = Spectrogram::new();
        assert_eq!(quick.early_loudness(), None);
        measure_loudness(Decoder::open(&path).unwrap(), &quick);
        let early = quick.early_loudness.read().unwrap().unwrap();
        let measured = quick.measured_loudness().flatten().unwrap();
        assert!(
            (early.integrated_lufs + 6.0).abs() < 0.5,
            "erken tahmin yüksek bölümü ölçer: {early:?}"
        );
        assert!(
            measured.integrated_lufs < early.integrated_lufs - 1.0,
            "kesin ölçüm bütünü: {measured:?}"
        );
        assert_eq!(
            quick.early_loudness(),
            None,
            "kesin ölçüm varken tahmin verilmez"
        );
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn hizli_olcum_tam_analizle_ayni_ses_yuksekligini_verir() {
        let path = temp_path("spektrum-olcum.wav");
        let rate = 44_100;
        write_wav(&path, rate, 2, rate as usize * 3, |f, ch| {
            let gain = if ch == 0 { 0.5 } else { 0.25 };
            gain * sine(1000.0, rate, f)
        });
        let quick = Spectrogram::new();
        assert_eq!(
            quick.measured_loudness(),
            None,
            "ölçülmeden önce bilinmiyor"
        );
        measure_loudness(Decoder::open(&path).unwrap(), &quick);
        let full = analyze_file(&path);
        let measured = quick.measured_loudness().flatten().unwrap();
        assert_eq!(Some(measured), full.loudness());
        assert!(!quick.is_done(), "yalnızca ses yüksekliği ölçüldü");

        // Tam analiz önce bitmişse hızlı ölçüm hiç çözmeden çıkar, sonucu değiştirmez.
        measure_loudness(Decoder::open(&path).unwrap(), &full);
        assert_eq!(full.loudness(), Some(measured));

        // Sessiz şarkı: ölçüm bitti ama ses yüksekliği yok (kazanç uygulanmaz).
        let silent_path = temp_path("spektrum-olcum-sessiz.wav");
        write_wav(&silent_path, 8_000, 1, 8_000, |_, _| 0.0);
        let silent = Spectrogram::new();
        measure_loudness(Decoder::open(&silent_path).unwrap(), &silent);
        assert_eq!(silent.measured_loudness(), Some(None));
        std::fs::remove_file(path).ok();
        std::fs::remove_file(silent_path).ok();
    }

    /// İçe aktarılan harita görsellerin, bilgi kartının ve tonun kullandığı ritmin önüne geçer;
    /// önbelleğe programın kendi analizi yazılır; kaldırılınca analiz geri gelir.
    #[test]
    fn ice_aktarilan_harita_analizin_onune_gecer_onbellege_yazilmaz() {
        use crate::analysis::fingerprint::tests::{analyze_samples, song};
        let rate = 44_100;
        let spectrogram = analyze_samples(&song(1, 120.0, 30.0, rate), rate, "ice-aktar.wav");
        let analysis_grid = spectrogram.beat_grid().unwrap();
        let analysis_map = spectrogram.song_map().unwrap();
        // Düzeltilmiş harita: vuruşlar çeyrek vuruş kaydırılmış, tek bölüm, ton La minör.
        let grid = BeatGrid {
            bpm: 120.0,
            beats: analysis_grid.beats.iter().map(|t| t + 0.125).collect(),
            variable_tempo: false,
        };
        let map = SongMap {
            sections: vec![structure::Section {
                start: 0.0,
                end: 30.0,
                energy: 0.5,
                label: 0,
            }],
            ..(*analysis_map).clone()
        };
        let key = MusicalKey::new(9, true, 0.9);
        spectrogram.set_imported(grid.clone(), map.clone(), Some(key));
        assert!(spectrogram.has_imported());
        assert_eq!(*spectrogram.beat_grid().unwrap(), grid);
        assert_eq!(*spectrogram.song_map().unwrap(), map);
        assert_eq!(spectrogram.imported_key(), Some(key));
        let director = spectrogram.choreography().unwrap();
        assert!(!Arc::ptr_eq(
            &director,
            &spectrogram.choreography.read().unwrap().clone().unwrap()
        ));
        // Önbelleğe yazılacak olan programın analizi.
        let saved = spectrogram.saved().unwrap();
        assert_eq!(saved.beats.as_ref(), Some(&*analysis_grid));
        assert_eq!(saved.song_map.as_ref(), Some(&*analysis_map));
        spectrogram.clear_imported();
        assert!(!spectrogram.has_imported());
        assert_eq!(spectrogram.beat_grid(), Some(analysis_grid));
        assert_eq!(spectrogram.imported_key(), None);
    }

    /// Davul vuruşları sonradan verilirse (analiz bitmişken) koreografi, içe aktarılan haritanınki de,
    /// davulla yeniden kurulur; `None` verilince davulsuz hâline döner.
    #[test]
    fn sonradan_verilen_davul_koreografiyi_yeniler() {
        use crate::analysis::drums::{DrumHit, DrumHits};
        use crate::analysis::fingerprint::tests::{analyze_samples, song};
        use crate::director::DrumKind;
        let rate = 44_100;
        let spectrogram = analyze_samples(&song(1, 120.0, 20.0, rate), rate, "davul-sonra.wav");
        let grid = spectrogram.beat_grid().unwrap();
        let t = grid.beats[5] + 0.01;
        let drum = |s: &Spectrogram| s.choreography().unwrap().frame_at(t).rhythm.drum;
        assert_eq!(drum(&spectrogram), DrumKind::None);
        let hits = Arc::new(DrumHits {
            snare: grid
                .beats
                .iter()
                .map(|&b| DrumHit {
                    frame: (b * 100.0).round() as u32,
                    strength: 0.7,
                })
                .collect(),
            ..DrumHits::default()
        });
        spectrogram.set_drums(Some(Arc::clone(&hits)));
        assert_eq!(drum(&spectrogram), DrumKind::Snare);
        // İçe aktarılan haritanın koreografisi de davullu.
        spectrogram.set_imported(
            (*grid).clone(),
            (*spectrogram.song_map().unwrap()).clone(),
            None,
        );
        assert_eq!(drum(&spectrogram), DrumKind::Snare);
        spectrogram.set_drums(None);
        assert_eq!(drum(&spectrogram), DrumKind::None);
        // Önbellekten açılışta da (bir kez kurulur).
        let restored = Spectrogram::from_saved_with_drums(spectrogram.saved().unwrap(), Some(hits));
        assert_eq!(drum(&restored), DrumKind::Snare);
    }

    /// Analiz sürerken uygulanan haritanın koreografisi analiz bitince kurulur.
    #[test]
    fn analiz_bitmeden_uygulanan_haritanin_koreografisi_sonra_kurulur() {
        use crate::analysis::fingerprint::tests::song;
        let rate = 44_100;
        let samples = song(2, 100.0, 20.0, rate);
        let path = temp_path("ice-aktar-erken.wav");
        write_wav(&path, rate, 1, samples.len(), |f, _| samples[f]);
        let spectrogram = Spectrogram::new();
        let grid = BeatGrid {
            bpm: 100.0,
            beats: (0..33).map(|i| 0.6 * f64::from(i)).collect(),
            variable_tempo: false,
        };
        let map = SongMap {
            meter: 4,
            downbeat_phase: 0,
            grouping: Vec::new(),
            meter_confidence: 1.0,
            downbeats: (0..9).map(|i| 2.4 * f64::from(i)).collect(),
            bar_starts: Vec::new(),
            sections: Vec::new(),
            drops: Vec::new(),
            drop_confidence: Vec::new(),
            energy: vec![0.5; 20],
            grid_fit: Default::default(),
        };
        spectrogram.set_imported(grid.clone(), map, None);
        assert!(spectrogram.choreography().is_none(), "kareler daha yok");
        analyze(Decoder::open(&path).unwrap(), &spectrogram);
        assert!(spectrogram.choreography().is_some());
        assert_eq!(*spectrogram.beat_grid().unwrap(), grid);
        assert_ne!(
            spectrogram.saved().unwrap().beats.as_ref(),
            Some(&grid),
            "önbelleğe analiz yazılır"
        );
        std::fs::remove_file(path).ok();
    }

    /// Çok kanallı dosyanın ses yüksekliği dosyanın kanal düzeniyle ölçülür: analizin üç yolu
    /// da (hızlı ölçüm, tam analiz, eskiyen parçanın yenilenmesi) aynı ağırlıkları kullanır.
    #[test]
    fn ebu_3341_durum_6_bes_kanalli_dosya() {
        // EBU Tech 3341 durum 6: 5.0, 1 kHz, 20 sn; L ve R −28, C −24, Ls ve Rs −30 dBFS →
        // −23,0 LUFS (±0,1). Maske 0x607: L, R, C, yan sol, yan sağ.
        let rate = 48_000;
        let path = temp_path("ebu-durum-6.wav");
        let levels = [-28.0, -28.0, -24.0, -30.0, -30.0];
        write_wav_layout(&path, rate, 0x607, 20 * rate as usize, |f, ch| {
            10f64.powf(levels[ch] / 20.0) * sine(1000.0, rate, f)
        });
        let check = |what: &str, l: Option<Loudness>| {
            let l = l.unwrap_or_else(|| panic!("{what}: ölçülmedi"));
            assert!((l.integrated_lufs + 23.0).abs() < 0.1, "{what}: {l:?}");
        };
        let quick = Spectrogram::new();
        measure_loudness(Decoder::open(&path).unwrap(), &quick);
        check("hızlı ölçüm", quick.measured_loudness().flatten());
        let full = analyze_file(&path);
        check("tam analiz", full.loudness());
        let target = Spectrogram::new();
        let stale = StaleParts {
            loudness: true,
            ..StaleParts::default()
        };
        let mut open = || Decoder::open(&path).ok();
        assert!(refresh_paced(
            aged(&full.saved().unwrap(), stale),
            &mut open,
            &target,
            &mut || {},
            1
        ));
        check("yenileme", target.loudness());
        std::fs::remove_file(path).ok();
    }

    /// BS.1770-5 kanal ağırlıkları kanalın yerine göre (Ek 1 Tablo 3, Ek 3 Tablo 4): yatayda
    /// 60°–120° arası (yan; 5.x'te çevre) 1,41, LFE 0, geri kalanı 1,0. Aynı sinyal yalnızca
    /// seçilen kanallarda çalınır, ön çifte (L + R) göre farkı ölçülür.
    #[test]
    fn cok_kanalli_dosyada_agirlik_kanalin_yerine_gore() {
        let rate = 48_000;
        let measure = |mask: u32, active: &[usize]| {
            let path = temp_path("kanal-duzeni.wav");
            write_wav_layout(&path, rate, mask, 3 * rate as usize, |f, ch| {
                if active.contains(&ch) {
                    0.1 * sine(1000.0, rate, f)
                } else {
                    0.0
                }
            });
            let quick = Spectrogram::new();
            measure_loudness(Decoder::open(&path).unwrap(), &quick);
            std::fs::remove_file(path).ok();
            quick.measured_loudness().flatten()
        };
        // Çevre çifti: +1,49 dB (10·log10 1,41); ağırlığı 1 olan tek kanal: −3,01 dB.
        let surround = 10.0 * 1.41f64.log10();
        let single = -10.0 * 2f64.log10();
        // (düzen, maske, sinyalli kanallar, ön çifte göre beklenen fark; None: ölçülmez)
        let cases: [(&str, u32, &[usize], Option<f64>); 7] = [
            // 5.0: L R C, yan sol, yan sağ
            ("5.0 yan", 0x607, &[3, 4], Some(surround)),
            // 5.0: L R C, arka sol, arka sağ (5.x'te tek çevre çifti, ±110°)
            ("5.0 arka", 0x037, &[3, 4], Some(surround)),
            // 5.1: L R C LFE, arka sol, arka sağ
            ("5.1 çevre", 0x03F, &[4, 5], Some(surround)),
            ("5.1 LFE", 0x03F, &[3], None),
            // 7.1: L R C LFE, arka sol, arka sağ (±135°), yan sol, yan sağ (±90°)
            ("7.1 arka", 0x63F, &[4, 5], Some(0.0)),
            ("7.1 yan", 0x63F, &[6, 7], Some(surround)),
            // 6.1: L R C LFE, arka orta (180°), yan sol, yan sağ
            ("6.1 arka orta", 0x70F, &[4], Some(single)),
        ];
        // Bütün düzenler ölçülür, hatalılar birlikte bildirilir.
        let mut wrong = Vec::new();
        for (name, mask, active, expected) in cases {
            let front = measure(mask, &[0, 1]).expect("ön çift ölçülür");
            let diff = measure(mask, active).map(|l| l.integrated_lufs - front.integrated_lufs);
            let ok = match (diff, expected) {
                (Some(d), Some(e)) => (d - e).abs() < 0.05,
                (None, None) => true,
                _ => false,
            };
            if !ok {
                wrong.push(format!("{name}: {diff:?} dB, beklenen {expected:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Dosyanın hızlı ölçümdeki ses yüksekliği; dosya sonra silinir.
    fn quick_loudness(path: &Path) -> Option<Loudness> {
        let quick = Spectrogram::new();
        measure_loudness(Decoder::open(path).unwrap(), &quick);
        std::fs::remove_file(path).ok();
        quick.measured_loudness().flatten()
    }

    /// Yalnızca `active` kanallarında 1 kHz, 0,1 genlikli sinüs.
    fn tone_in(rate: u32, active: &[usize]) -> impl Fn(usize, usize) -> f64 + '_ {
        move |f, ch| {
            if active.contains(&ch) {
                0.1 * sine(1000.0, rate, f)
            } else {
                0.0
            }
        }
    }

    /// Kanal maskesi olmayan dosyada symphonia düzeni kanal sayısından uydurur (`from_count`: 4
    /// kanal L R C LFE, 5 kanal L R C LFE arka sol). Bu düzen gerçek sayılmaz; kanal sayısının
    /// varsayılan düzeni kullanılır (4: dörtlü, 5: 5.0).
    #[test]
    fn maskesiz_cok_kanalli_dosya_varsayilan_duzenle_olculur() {
        let rate = 48_000;
        let mut wrong = Vec::new();
        // EBU Tech 3341 durum 6: düz PCM başlıklı (WAVEFORMATEX) ve maskesi 0 olan uzantılı başlıklı
        // 5 kanallı dosya → −23,0 LUFS (±0,1).
        let levels = [-28.0, -28.0, -24.0, -30.0, -30.0];
        let case_6 = |f: usize, ch: usize| 10f64.powf(levels[ch] / 20.0) * sine(1000.0, rate, f);
        let plain = temp_path("ebu-durum-6-duz.wav");
        write_wav_bits(&plain, rate, 5, 24, 20 * rate as usize, case_6);
        let unmasked = temp_path("ebu-durum-6-maske-0.wav");
        write_wav_extensible(&unmasked, rate, 5, 0, 20 * rate as usize, case_6);
        for (name, path) in [("düz PCM", plain), ("maske 0", unmasked)] {
            let l = quick_loudness(&path).expect("ölçülür");
            if (l.integrated_lufs + 23.0).abs() >= 0.1 {
                wrong.push(format!("durum 6, {name}: {:.3} LUFS", l.integrated_lufs));
            }
        }
        // Düz PCM 4 kanal: dörtlü (L, R, arka sol, arka sağ); arka çift çevredir (+1,49 dB).
        let quad = |active: &[usize]| {
            let path = temp_path("dortlu-duz.wav");
            write_wav_bits(&path, rate, 4, 24, 3 * rate as usize, tone_in(rate, active));
            quick_loudness(&path)
        };
        let front = quad(&[0, 1]).expect("ön çift ölçülür");
        let rear = quad(&[2, 3]).map(|l| l.integrated_lufs - front.integrated_lufs);
        let surround = 10.0 * 1.41f64.log10();
        if !rear.is_some_and(|d| (d - surround).abs() < 0.05) {
            wrong.push(format!(
                "düz 4 kanal, arka çift: {rear:?} dB, beklenen {surround:.3}"
            ));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Kanal sayısından uydurulmuş düzenle biti bite aynı düzen dosyada gerçekten yazılı olabilir:
    /// CAF'ın 3.1 (`DVD_10`, L R C LFE) ve 7.1 (`MPEG_7_1_A`, L R C LFE Ls Rs Lc Rc) etiketleri,
    /// WAV'ın 0x0F (3.1) maskesi. Bunlar dosyanın düzeniyle ölçülür (BS.1770-5: LFE ölçüme girmez,
    /// çevre 1,41, ön orta-yan Lc/Rc 1,0); düzen bildirmeyen CAF ise kanal sayısının varsayılanıyla
    /// (4: dörtlü, arka çift çevre).
    #[test]
    fn dosyada_yazili_duzen_uydurma_sayilmaz() {
        let rate = 48_000;
        // Apple CoreAudioTypes.h: etiket = (kimlik << 16) | kanal sayısı.
        const DVD_10: u32 = (136 << 16) | 4;
        const MPEG_7_1_A: u32 = (126 << 16) | 8;
        let surround = 10.0 * 1.41f64.log10();
        let single = -10.0 * 2f64.log10();
        let caf = |channels: u32, tag: Option<u32>, active: &[usize]| {
            let path = temp_path("kanal-duzeni.caf");
            write_caf(
                &path,
                rate,
                channels,
                tag,
                3 * rate as usize,
                tone_in(rate, active),
            );
            quick_loudness(&path)
        };
        let wav_3_1 = |active: &[usize]| {
            let path = temp_path("kanal-duzeni-3-1.wav");
            write_wav_layout(&path, rate, 0x0F, 3 * rate as usize, tone_in(rate, active));
            quick_loudness(&path)
        };
        let mut wrong = Vec::new();
        let mut check =
            |name: &str, front: Option<Loudness>, got: Option<Loudness>, want: Option<f64>| {
                let diff = got
                    .zip(front)
                    .map(|(g, f)| g.integrated_lufs - f.integrated_lufs);
                let ok = match (diff, want) {
                    (Some(d), Some(e)) => (d - e).abs() < 0.05,
                    (None, None) => got.is_none(),
                    _ => false,
                };
                if !ok || front.is_none() {
                    wrong.push(format!("{name}: {diff:?} dB, beklenen {want:?}"));
                }
            };
        let front = caf(4, Some(DVD_10), &[0, 1]);
        check("CAF 3.1 LFE", front, caf(4, Some(DVD_10), &[3]), None);
        check(
            "CAF 3.1 orta",
            front,
            caf(4, Some(DVD_10), &[2]),
            Some(single),
        );
        let front = caf(8, Some(MPEG_7_1_A), &[0, 1]);
        check(
            "CAF 7.1 Ls Rs",
            front,
            caf(8, Some(MPEG_7_1_A), &[4, 5]),
            Some(surround),
        );
        check(
            "CAF 7.1 Lc Rc",
            front,
            caf(8, Some(MPEG_7_1_A), &[6, 7]),
            Some(0.0),
        );
        let front = caf(4, None, &[0, 1]);
        check(
            "CAF düzensiz 4",
            front,
            caf(4, None, &[2, 3]),
            Some(surround),
        );
        // symphonia'nın çeviremediği etiket (dörtlü, L R Ls Rs): düzen kanal sayısından uydurulmuş
        // kalır (L R C LFE), o yüzden yine varsayılan dörtlü; 4. kanal arka sağdır, LFE değil.
        const QUADRAPHONIC: u32 = (108 << 16) | 4;
        let front = caf(4, Some(QUADRAPHONIC), &[0, 1]);
        check(
            "CAF dörtlü etiket",
            front,
            caf(4, Some(QUADRAPHONIC), &[2, 3]),
            Some(surround),
        );
        let fourth = caf(4, Some(QUADRAPHONIC), &[3]);
        check(
            "CAF dörtlü etiket, 4. kanal",
            front,
            fourth,
            Some(single + surround),
        );
        let front = wav_3_1(&[0, 1]);
        check("WAV 3.1 LFE", front, wav_3_1(&[3]), None);
        check("WAV 3.1 orta", front, wav_3_1(&[2]), Some(single));
        // İki `fmt ` öbeği: symphonia `data`'dan önceki sonuncusunu okur. Sonuncu düz PCM (maskesiz):
        // düzen uydurmadır, 4 kanalın varsayılanı (dörtlü) geçerli; 4. kanal arka sağdır, LFE değil.
        let two_fmt = |active: &[usize]| {
            let path = temp_path("iki-fmt.wav");
            write_wav_layout(&path, rate, 0x0F, 3 * rate as usize, tone_in(rate, active));
            let mut bytes = std::fs::read(&path).unwrap();
            let data = bytes.windows(4).position(|w| w == b"data").unwrap();
            let mut plain = b"fmt ".to_vec();
            plain.extend_from_slice(&16u32.to_le_bytes());
            plain.extend_from_slice(&1u16.to_le_bytes()); // PCM
            plain.extend_from_slice(&4u16.to_le_bytes());
            plain.extend_from_slice(&rate.to_le_bytes());
            plain.extend_from_slice(&(rate * 12).to_le_bytes());
            plain.extend_from_slice(&12u16.to_le_bytes());
            plain.extend_from_slice(&24u16.to_le_bytes());
            bytes.splice(data..data, plain);
            let riff = (bytes.len() - 8) as u32;
            bytes[4..8].copy_from_slice(&riff.to_le_bytes());
            std::fs::write(&path, bytes).unwrap();
            quick_loudness(&path)
        };
        let front = two_fmt(&[0, 1]);
        check(
            "WAV iki fmt, 4. kanal",
            front,
            two_fmt(&[3]),
            Some(single + surround),
        );
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Maskesi yazılı dörtlü (0x33: L, R, arka sol, arka sağ) ve 2.1 (0x0B: L, R, LFE) dosya.
    #[test]
    fn dortlu_ve_2_1_dosyada_agirlik() {
        let rate = 48_000;
        let measure = |mask: u32, active: &[usize]| {
            let path = temp_path("dortlu-2-1.wav");
            write_wav_layout(&path, rate, mask, 3 * rate as usize, tone_in(rate, active));
            quick_loudness(&path)
        };
        let surround = 10.0 * 1.41f64.log10();
        let quad_front = measure(0x33, &[0, 1]).expect("ön çift ölçülür");
        let quad_rear =
            measure(0x33, &[2, 3]).map(|l| l.integrated_lufs - quad_front.integrated_lufs);
        assert!(
            quad_rear.is_some_and(|d| (d - surround).abs() < 0.05),
            "dörtlü arka çift: {quad_rear:?} dB, beklenen {surround:.3}"
        );
        let stereo = measure(0x03, &[0, 1]).expect("stereo ölçülür");
        let front = measure(0x0B, &[0, 1]).expect("2.1 ön çift ölçülür");
        assert!(
            (front.integrated_lufs - stereo.integrated_lufs).abs() < 0.01,
            "2.1'in ön çifti stereo gibi: {front:?} / {stereo:?}"
        );
        assert_eq!(measure(0x0B, &[2]), None, "2.1'in LFE'si ölçüme girmez");
    }
}
