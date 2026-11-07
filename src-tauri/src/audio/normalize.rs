//! Çalarken ses yüksekliği eşitlemesi ve ekolayzer için boşluk yönetimi.
//!
//! - [`LoudnessControl`]: kullanıcının ayarı (eşitleme açık mı); oynatıcı boyunca aynı.
//! - [`TrackLevels`]: bir oturumdaki şarkıların ses akışındaki başlangıç karesi ve ölçülen
//!   ses yüksekliği. Boşluksuz geçişte çözme iş parçacığı yeni şarkıyı ekler; analiz
//!   bitince oynatıcı ölçümü yazar. Hepsi atomiktir: ses iş parçacığı hiç beklemez.
//! - [`Leveler`]: ses iş parçacığında kazancı uygular. Şarkı değişince yeni şarkı ilk
//!   karesinden kendi seviyesinde çalar: kısılacaksa kazanç sınırdan önceki 10 ms'de iner,
//!   yükselecekse sınırdan sonraki 10 ms'de çıkar (doğrusal; tık olmaz). Akıllı geçişte
//!   (iki şarkı üst üste) kazanç farkı çözme tarafında karışımın içine konur; ses iş parçacığı
//!   sınırda kazancı tam o oranla değiştirir (bkz. `audio::crossfade`).
//!
//! Ekolayzer bir bandı yükseltince ses taşmasın diye kısılması gerekir. Eşitleme şarkıyı
//! hedefe getirirken çoğu zaman yer açar (yüksek kaydedilmiş şarkılar kısılır): ön kazanç
//! yalnızca bu boşluğun yetmediği kadar düşürülür. Böylece bas +6 dediğinizde bas gerçekten
//! +6 dB artar, sesin geri kalanı kısılmaz.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::bass::{BassBoost, BassPeaks, PEAK_STEPS_DB};
use super::limiter::CEILING_DBTP;
use super::loudness::{Loudness, TARGET_LUFS};
use super::{LoudnessScope, Sample};

fn scope_code(scope: LoudnessScope) -> u8 {
    match scope {
        LoudnessScope::Track => 0,
        LoudnessScope::Album => 1,
        LoudnessScope::Smart => 2,
    }
}

/// Ölçüm gelmeden önce varsayılan şarkı yüksekliği (LUFS): günümüz kayıtlarının tipik
/// düzeyi. Ölçüm genellikle şarkı başlamadan biter; bitmezse kazanç ondan sonra yumuşakça
/// düzelir.
const ASSUMED_LUFS: f64 = -10.0;
/// Aynı anda tutulan şarkı sayısı (çalan, sıradakiler; çözme en fazla 2 sn önden gider).
const SLOTS: usize = 8;
/// Şarkı sınırındaki doğrusal geçiş (saniye): tık olmayacak kadar uzun, yeni şarkının başını
/// yanlış seviyede çalmayacak kadar kısa.
const BOUNDARY_RAMP_SECONDS: f64 = 0.01;
/// Ölçüm sonradan gelince ya da ayar değişince kazancın yaklaşma süresi (fark edilmesin).
const UPDATE_SECONDS: f64 = 1.5;
/// Ekolayzerin koruma kısması: taşmayı önlemek için hızlı iner, yavaş kalkar.
const PROTECT_ATTACK_SECONDS: f64 = 0.01;
const PROTECT_RELEASE_SECONDS: f64 = 0.5;

/// Albümü henüz bütünüyle ölçülmemiş (ya da albümsüz) şarkının albüm değeri en çok bu sıklıkla
/// yeniden sorulur (arka plan analizi albümün öteki şarkılarını ölçtükçe).
pub const ALBUM_RETRY: Duration = Duration::from_secs(30);

/// Şarkıların bulunmuş albüm değerleri (oynatıcı boyunca; ses iş parçacığı kullanmaz). Yeni oturum
/// (açma, sarma, aygıt değişimi) ilk şarkının albüm değerini buradan, ses başlamadan alır; böylece
/// albüm kazancı ilk örnekten uygulanır (bağımsız inceleme: oturum her kurulduğunda kayboluyordu).
#[derive(Debug, Default)]
pub struct AlbumGains {
    known: Mutex<HashMap<PathBuf, (Option<Loudness>, Instant)>>,
}

impl AlbumGains {
    /// Şarkının bulunmuş albüm değeri.
    pub fn get(&self, path: &Path) -> Option<Loudness> {
        self.known
            .lock()
            .ok()?
            .get(path)
            .and_then(|(album, _)| *album)
    }

    /// Önbelleğe sorulmalı mı: hiç sorulmadıysa ya da bulunamadıysa ve [`ALBUM_RETRY`] geçtiyse.
    pub fn due(&self, path: &Path, now: Instant) -> bool {
        self.known.lock().is_ok_and(|known| match known.get(path) {
            None => true,
            Some((Some(_), _)) => false,
            Some((None, at)) => now.saturating_duration_since(*at) >= ALBUM_RETRY,
        })
    }

    /// Sorunun sonucu (`None`: albüm yok ya da henüz bütünüyle ölçülmedi).
    pub fn put(&self, path: &Path, album: Option<Loudness>, now: Instant) {
        if let Ok(mut known) = self.known.lock() {
            known.insert(path.to_path_buf(), (album, now));
        }
    }
}

/// Kullanıcının eşitleme ayarı (arayüzden ses iş parçacığına kilitsiz): açık mı, kapsamı ve
/// çalma sırasının albüm sırası olup olmadığı (akıllı kapsam için; arayüz bildirir).
#[derive(Debug)]
pub struct LoudnessControl {
    enabled: AtomicBool,
    scope: AtomicU8,
    album_in_order: AtomicBool,
}

impl Default for LoudnessControl {
    fn default() -> Self {
        Self::new(true)
    }
}

impl LoudnessControl {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            scope: AtomicU8::new(scope_code(LoudnessScope::default())),
            album_in_order: AtomicBool::new(false),
        }
    }

    pub fn set_scope(&self, scope: LoudnessScope) {
        self.scope.store(scope_code(scope), Ordering::Relaxed);
    }

    pub fn scope(&self) -> LoudnessScope {
        match self.scope.load(Ordering::Relaxed) {
            0 => LoudnessScope::Track,
            1 => LoudnessScope::Album,
            _ => LoudnessScope::Smart,
        }
    }

    /// Çalma sırası bir albümün sırası mı (karışık değil, hepsi aynı albümden, albüm sırasıyla)?
    pub fn set_album_in_order(&self, on: bool) {
        self.album_in_order.store(on, Ordering::Relaxed);
    }

    /// Arayüzün bildirdiği: çalma sırası bir albümün sırası mı? Akıllı geçiş de buna bakar
    /// (albüm sırasında geçiş yapılmaz; `crossfade::album_order`).
    pub fn album_in_order(&self) -> bool {
        self.album_in_order.load(Ordering::Relaxed)
    }

    /// Şu an albüm kazancı mı uygulanmalı: albüm kapsamında her zaman, akıllıda albüm sırasıyla
    /// çalınırken, şarkı kapsamında hiç.
    pub fn album_active(&self) -> bool {
        match self.scope() {
            LoudnessScope::Track => false,
            LoudnessScope::Album => true,
            LoudnessScope::Smart => self.album_in_order.load(Ordering::Relaxed),
        }
    }

    pub fn set(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }
}

const UNKNOWN: u8 = 0;
const MEASURED: u8 = 1;
/// Hızlı ölçümün ilk saniyelerden tahmini: kazanç buna göre başlar, kesin ölçüm gelince
/// (`MEASURED`/`SILENT`) yumuşakça düzelir.
const ESTIMATED: u8 = 3;
/// Analiz bitti ama ölçülecek ses yok (sessiz şarkı): kazanç uygulanmaz.
const SILENT: u8 = 2;

/// Bas tepeleri: raf kazançlarındaki artışlar ve alt oktav bandı.
const BASS_VALUES: usize = PEAK_STEPS_DB.len() + 1;

#[derive(Debug)]
struct Slot {
    first_frame: AtomicU64,
    state: AtomicU8,
    lufs: AtomicU64,
    peak: AtomicU64,
    /// Bas tepeleri ölçüldü mü (tam analizden; ses yüksekliğinden sonra gelebilir).
    bass_known: AtomicBool,
    bass: [AtomicU64; BASS_VALUES],
    /// Şarkının albümünün ses yüksekliği ve tepesi (albüm modu; albümün bütün şarkıları
    /// ölçülmüşse).
    album_known: AtomicBool,
    album_lufs: AtomicU64,
    album_peak: AtomicU64,
    /// Akıllı geçiş: şarkı öncekiyle üst üste binerek başlar; sınırdaki kazanç farkı karışımın
    /// içindedir ([`TrackLevels::begin_blend`]).
    blended: AtomicBool,
    /// Karışımda kullanılan kazanç oranı (bu şarkının kazancı / öncekinin; doğrusal, `f64` bitleri).
    blend_ratio: AtomicU64,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            first_frame: AtomicU64::new(0),
            state: AtomicU8::new(UNKNOWN),
            lufs: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            bass_known: AtomicBool::new(false),
            bass: std::array::from_fn(|_| AtomicU64::new(0)),
            album_known: AtomicBool::new(false),
            album_lufs: AtomicU64::new(0),
            album_peak: AtomicU64::new(0),
            blended: AtomicBool::new(false),
            blend_ratio: AtomicU64::new(1f64.to_bits()),
        }
    }
}

/// Bir oturumdaki şarkıların başlangıçları ve ses yükseklikleri.
#[derive(Debug, Default)]
pub struct TrackLevels {
    slots: [Slot; SLOTS],
    /// Oturum başından beri eklenen şarkı sayısı.
    count: AtomicUsize,
    /// Albüm modu: albümü bilinen şarkılar albümün kazancıyla çalar (oynatıcı yazar).
    album_mode: AtomicBool,
}

/// Bir şarkının ses iş parçacığının kullandığı seviyesi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackLevel {
    /// Eşitleme kazancı (dB).
    pub gain_db: f64,
    /// Eşitlemeden sonra gerçek tepeyle taşma sınırlayıcısının tavanı (−1 dBTP) arasındaki boşluk
    /// (dB, ≥ 0): ekolayzer bu kadar yükseltebilir, sınırlayıcı çalışmaz.
    pub headroom_db: f64,
    /// Ölçülmüş bas tepeleri: bas düğmesi tepeyi gerçekte ne kadar yükseltiyor.
    pub bass_peaks: Option<BassPeaks>,
}

impl TrackLevels {
    /// İlk şarkısı oturumun başında başlayan tablo.
    pub fn new() -> Self {
        let levels = Self::default();
        levels.begin_track(0);
        levels
    }

    /// Yeni şarkı ses akışında `first_frame` karesinde başlıyor (çözme iş parçacığı).
    pub fn begin_track(&self, first_frame: u64) {
        self.begin(first_frame, false);
    }

    /// Akıllı geçiş (çözme iş parçacığı): yeni şarkı öncekiyle üst üste binmiş olarak ses akışında
    /// `first_frame` karesinde "çalan şarkı" olur. Karışımda giden şarkının payı bu kareden önce
    /// gelenin kazanç oranıyla çarpılmış, sonra bu oranın tersiyle bölünmüştür; ses iş parçacığı
    /// sınırda kazancı tam bu oranla değiştirir ([`Self::set_blend_ratio`]), iniş yapmaz.
    pub fn begin_blend(&self, first_frame: u64) {
        self.begin(first_frame, true);
    }

    fn begin(&self, first_frame: u64, blended: bool) {
        let index = self.count.load(Ordering::Acquire);
        let slot = &self.slots[index % SLOTS];
        slot.first_frame.store(first_frame, Ordering::Relaxed);
        slot.state.store(UNKNOWN, Ordering::Relaxed);
        slot.bass_known.store(false, Ordering::Relaxed);
        slot.album_known.store(false, Ordering::Relaxed);
        slot.blended.store(blended, Ordering::Relaxed);
        slot.blend_ratio.store(1f64.to_bits(), Ordering::Relaxed);
        self.count.store(index + 1, Ordering::Release);
    }

    /// `index`. şarkı öncekiyle üst üste binerek mi başladı (akıllı geçiş)?
    pub fn is_blended(&self, index: usize) -> bool {
        self.slot(index)
            .is_some_and(|s| s.blended.load(Ordering::Acquire))
    }

    /// Karışımda kullanılan kazanç oranı (çözme iş parçacığı yazar, sınırdaki kareler halka
    /// tampona yazılmadan önce). Sıfır, eksi ya da geçersiz oran 1 sayılır.
    pub fn set_blend_ratio(&self, index: usize, ratio: f64) {
        if let Some(slot) = self.slot(index) {
            let ratio = if ratio.is_finite() && ratio > 0.0 {
                ratio
            } else {
                1.0
            };
            slot.blend_ratio.store(ratio.to_bits(), Ordering::Release);
        }
    }

    /// `index`. şarkının karışımdaki kazanç oranı (geçiş yoksa 1).
    pub fn blend_ratio(&self, index: usize) -> f64 {
        self.slot(index).map_or(1.0, |s| {
            f64::from_bits(s.blend_ratio.load(Ordering::Acquire))
        })
    }

    /// Albüm modu açık mı (ses yüksekliğinin kapsamı ve albüm bağlamı; oynatıcı yazar). Değişince
    /// kazanç yumuşakça yeni hedefe gider.
    pub fn set_album_mode(&self, on: bool) {
        self.album_mode.store(on, Ordering::Relaxed);
    }

    pub fn album_mode(&self) -> bool {
        self.album_mode.load(Ordering::Relaxed)
    }

    /// `index`. şarkının albümünün ölçümü ([`super::loudness::album_loudness`]).
    pub fn set_album_loudness(&self, index: usize, album: Loudness) {
        let Some(slot) = self.slot(index) else {
            return;
        };
        slot.album_lufs
            .store(album.integrated_lufs.to_bits(), Ordering::Relaxed);
        slot.album_peak
            .store(album.true_peak_dbtp.to_bits(), Ordering::Relaxed);
        slot.album_known.store(true, Ordering::Release);
    }

    /// `index`. şarkının albüm ölçümü yazıldı mı?
    pub fn has_album_loudness(&self, index: usize) -> bool {
        self.slot(index)
            .is_some_and(|s| s.album_known.load(Ordering::Acquire))
    }

    /// Albüm modundaysa ve albüm biliniyorsa albümün ölçümü.
    fn album(&self, index: usize) -> Option<Loudness> {
        if !self.album_mode() {
            return None;
        }
        let slot = self.slot(index)?;
        slot.album_known.load(Ordering::Acquire).then(|| Loudness {
            integrated_lufs: f64::from_bits(slot.album_lufs.load(Ordering::Relaxed)),
            true_peak_dbtp: f64::from_bits(slot.album_peak.load(Ordering::Relaxed)),
        })
    }

    /// `index`. şarkının bas tepeleri biliniyor mu?
    pub fn has_bass_peaks(&self, index: usize) -> bool {
        self.slot(index)
            .is_some_and(|s| s.bass_known.load(Ordering::Acquire))
    }

    /// `index`. şarkının bas tepelerini yazar.
    pub fn set_bass_peaks(&self, index: usize, peaks: &BassPeaks) {
        let Some(slot) = self.slot(index) else {
            return;
        };
        let values = peaks
            .shelf_rise_db
            .iter()
            .chain(std::iter::once(&peaks.octave_band_db));
        for (cell, value) in slot.bass.iter().zip(values) {
            cell.store(value.to_bits(), Ordering::Relaxed);
        }
        slot.bass_known.store(true, Ordering::Release);
    }

    fn bass_peaks(&self, index: usize) -> Option<BassPeaks> {
        let slot = self.slot(index)?;
        if !slot.bass_known.load(Ordering::Acquire) {
            return None;
        }
        let value = |i: usize| f64::from_bits(slot.bass[i].load(Ordering::Relaxed));
        Some(BassPeaks {
            shelf_rise_db: std::array::from_fn(value),
            octave_band_db: value(BASS_VALUES - 1),
        })
    }

    /// Oturumdaki şarkı sayısı.
    pub fn count(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// `index`. şarkının ölçümü (tahmin de olsa) biliniyor mu? Ses çıkışı ilk sesi buna bakarak
    /// başlatır.
    pub fn is_known(&self, index: usize) -> bool {
        self.slot(index)
            .is_some_and(|s| s.state.load(Ordering::Acquire) != UNKNOWN)
    }

    /// `index`. şarkının kesin ölçümü yazıldı mı (tahmin sayılmaz)?
    pub fn is_final(&self, index: usize) -> bool {
        self.slot(index)
            .is_some_and(|s| matches!(s.state.load(Ordering::Acquire), MEASURED | SILENT))
    }

    /// `index`. şarkı için erken tahmin (ilk saniyelerin ölçümü). Kesin ölçümün üstüne yazmaz.
    pub fn set_loudness_estimate(&self, index: usize, loudness: Loudness) {
        let Some(slot) = self.slot(index) else {
            return;
        };
        if matches!(slot.state.load(Ordering::Acquire), MEASURED | SILENT) {
            return;
        }
        slot.lufs
            .store(loudness.integrated_lufs.to_bits(), Ordering::Relaxed);
        slot.peak
            .store(loudness.true_peak_dbtp.to_bits(), Ordering::Relaxed);
        slot.state.store(ESTIMATED, Ordering::Release);
    }

    /// `index`. şarkının ölçümünü yazar (`None`: sessiz şarkı, ölçülecek ses yok).
    pub fn set_loudness(&self, index: usize, loudness: Option<Loudness>) {
        let Some(slot) = self.slot(index) else {
            return;
        };
        match loudness {
            Some(l) => {
                slot.lufs
                    .store(l.integrated_lufs.to_bits(), Ordering::Relaxed);
                slot.peak
                    .store(l.true_peak_dbtp.to_bits(), Ordering::Relaxed);
                slot.state.store(MEASURED, Ordering::Release);
            }
            None => slot.state.store(SILENT, Ordering::Release),
        }
    }

    /// `index`. şarkının seviyesi; eşitleme kapalıysa kazanç 0, boşluk yalnızca tepeden.
    pub fn level(&self, index: usize, normalize: bool) -> TrackLevel {
        let measured = self
            .slot(index)
            .and_then(|slot| match slot.state.load(Ordering::Acquire) {
                MEASURED | ESTIMATED => Some(Some(Loudness {
                    integrated_lufs: f64::from_bits(slot.lufs.load(Ordering::Relaxed)),
                    true_peak_dbtp: f64::from_bits(slot.peak.load(Ordering::Relaxed)),
                })),
                SILENT => Some(None),
                _ => None,
            });
        let bass_peaks = self.bass_peaks(index);
        match measured {
            Some(Some(loudness)) => {
                // Albüm modunda albümün kazancı (şarkılar arasındaki fark korunur); boşluk yine
                // şarkının kendi tepesinden.
                let gain_db = if normalize {
                    self.album(index).unwrap_or(loudness).gain_db(TARGET_LUFS)
                } else {
                    0.0
                };
                TrackLevel {
                    gain_db,
                    headroom_db: (CEILING_DBTP - (loudness.true_peak_dbtp + gain_db)).max(0.0),
                    bass_peaks,
                }
            }
            // Sessiz şarkı: ne kazanç ne boşluk.
            Some(None) => TrackLevel {
                gain_db: 0.0,
                headroom_db: 0.0,
                bass_peaks,
            },
            // Henüz ölçülmedi: tipik bir kayıt varsayılır, boşluğa güvenilmez.
            None => TrackLevel {
                gain_db: if normalize {
                    TARGET_LUFS - ASSUMED_LUFS
                } else {
                    0.0
                },
                headroom_db: 0.0,
                bass_peaks,
            },
        }
    }

    /// `index`. şarkıdan sonraki şarkının başladığı kare (yoksa `None`).
    fn next_start(&self, index: usize) -> Option<u64> {
        let count = self.count();
        (index + 1 < count).then(|| {
            self.slots[(index + 1) % SLOTS]
                .first_frame
                .load(Ordering::Relaxed)
        })
    }

    fn slot(&self, index: usize) -> Option<&Slot> {
        let count = self.count();
        (index < count && count - index <= SLOTS).then(|| &self.slots[index % SLOTS])
    }
}

/// Ses iş parçacığında eşitleme kazancını ve ekolayzerin koruma kısmasını uygular.
/// Bellek ayırmaz, beklemez.
#[derive(Debug)]
pub struct Leveler {
    /// Ses akışında sıradaki karenin yeri (oturum başından).
    frame: u64,
    /// Çalan şarkının sırası ve sonraki şarkının başladığı kare.
    track: usize,
    next_start: Option<u64>,
    /// Eşitleme kazancı: şu anki ve hedef (doğrusal).
    gain: f64,
    target: f64,
    /// Ekolayzerin koruma kısması: şu anki ve hedef (doğrusal, ≤ 1).
    protect: f64,
    protect_target: f64,
    /// Sıradaki şarkının (varsa) eşitleme kazancı ve koruması: sınırda bunlara geçilir.
    next_target: f64,
    next_protect: f64,
    /// Sıradaki şarkı akıllı geçişle başlıyor: sınırda kazanç karışımın oranıyla değişir.
    next_blended: bool,
    update_coef: f64,
    attack_coef: f64,
    release_coef: f64,
    /// Şarkı sınırındaki doğrusal geçişin uzunluğu ve sınırdan sonra kalan karesi.
    ramp_frames: u64,
    ramp_left: u64,
    /// Kazanç sınırdan önce iniyor (sınıra tam `ramp_frames` kala başladı).
    ramping_down: bool,
    /// Henüz hiç tur başlamadı: koruma ilk turda doğrudan hedefinden başlar (oturumun ilk
    /// karesi korumasız çalmasın).
    fresh: bool,
    /// Çalan şarkının boşluğu (dB).
    headroom_db: f64,
    /// Son bildirilen ekolayzer ve bas yükseltmesi (şarkı sınırında yeniden kullanılır).
    eq_db: f64,
    bass: BassBoost,
}

fn coefficient(seconds: f64, sample_rate: f64) -> f64 {
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

fn db_to_linear(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

fn linear_to_db(gain: f64) -> f64 {
    20.0 * gain.max(1e-9).log10()
}

/// Ekolayzerin ve bas motorunun yükseltmesi boşluğu aşıyorsa koruma kısması (doğrusal, ≤ 1).
fn protection(level: &TrackLevel, headroom_db: f64, eq_db: f64, bass: BassBoost) -> f64 {
    let boost_db = eq_db + bass.rise_db(level.bass_peaks.as_ref());
    db_to_linear(-(boost_db - headroom_db).max(0.0))
}

impl Leveler {
    /// Oturum başında: ilk şarkının o anki bilinen seviyesiyle (geçişsiz) başlar.
    pub fn new(sample_rate: u32, levels: &TrackLevels, normalize: bool) -> Self {
        let rate = f64::from(sample_rate.max(1));
        let level = levels.level(0, normalize);
        let gain = db_to_linear(level.gain_db);
        Self {
            frame: 0,
            track: 0,
            next_start: levels.next_start(0),
            gain,
            target: gain,
            protect: 1.0,
            protect_target: 1.0,
            next_target: gain,
            next_protect: 1.0,
            next_blended: false,
            update_coef: coefficient(UPDATE_SECONDS, rate),
            attack_coef: coefficient(PROTECT_ATTACK_SECONDS, rate),
            release_coef: coefficient(PROTECT_RELEASE_SECONDS, rate),
            ramp_frames: ((BOUNDARY_RAMP_SECONDS * rate).round() as u64).max(1),
            ramp_left: 0,
            ramping_down: false,
            fresh: true,
            headroom_db: level.headroom_db,
            eq_db: 0.0,
            bass: BassBoost::default(),
        }
    }

    /// Her doldurma turunun başında: hedefleri günceller. `eq_db`: ekolayzerin (o anki) en
    /// büyük yükseltmesi; `bass`: bas motorunun yükseltmesi (şarkının ölçülmüş bas
    /// tepeleriyle gerçek artışa çevrilir).
    pub fn begin_block(
        &mut self,
        levels: &TrackLevels,
        normalize: bool,
        eq_db: f64,
        bass: BassBoost,
    ) {
        self.eq_db = eq_db;
        self.bass = bass;
        self.next_start = levels.next_start(self.track);
        let level = levels.level(self.track, normalize);
        self.target = db_to_linear(level.gain_db);
        self.headroom_db = level.headroom_db;
        // Kazanç hedefine inerken (eşitleme yeni açıldı, ölçüm sonradan geldi) boşluk henüz
        // açılmadı: koruma o anki kazancın boşluğuna göre. Yoksa koruma kazançtan önce kalkar,
        // ekolayzerli ses 0 dBFS'yi aşar (#55).
        let falling_db = (level.gain_db - linear_to_db(self.gain)).min(0.0);
        self.protect_target = protection(
            &level,
            (level.headroom_db + falling_db).max(0.0),
            eq_db,
            bass,
        );
        if self.fresh {
            self.protect = self.protect_target;
            self.fresh = false;
        }
        self.next_blended = self.next_start.is_some() && levels.is_blended(self.track + 1);
        if self.next_start.is_some() {
            let next = levels.level(self.track + 1, normalize);
            self.next_target = db_to_linear(next.gain_db);
            self.next_protect = protection(&next, next.headroom_db, eq_db, bass);
        }
    }

    /// Bir kare için toplam kazanç (eşitleme × koruma); her kare bir kez çağrılır.
    #[inline]
    pub fn next_gain(&mut self, levels: &TrackLevels, normalize: bool) -> Sample {
        if self.next_start.is_some_and(|start| self.frame >= start) {
            self.track += 1;
            self.ramping_down = false;
            if self.next_blended {
                // Akıllı geçiş: karışımda giden şarkının payı bu kareden sonra yeni şarkının
                // kazancına göre ölçeklidir. Kazanç tam karışımın oranıyla değişir: duyulan ses
                // sürekli kalır (iniş ya da doğrusal geçiş yok). Ölçüm karışımdan sonra değiştiyse
                // kazanç yeni hedefe her zamanki gibi yumuşakça yaklaşır; koruma da öyle.
                self.gain *= levels.blend_ratio(self.track);
                self.ramp_left = 0;
                self.begin_block(levels, normalize, self.eq_db, self.bass);
            } else {
                // Boşluksuz geçiş: yeni şarkının ilk karesi. Daha kısık çalacaksa kazanç sınırdan
                // önce inmiştir (aşağıda); daha yüksek çalacaksa (ya da sınır inişe yetecek kadar
                // önce bilinmediyse) şimdi kısa bir doğrusal geçişle yeni seviyeye gider.
                self.begin_block(levels, normalize, self.eq_db, self.bass);
                let total = self.gain * self.protect;
                let target = self.target * self.protect_target;
                self.ramp_left = if (total - target).abs() > 1e-12 {
                    self.ramp_frames
                } else {
                    0
                };
            }
        }
        let frame = self.frame;
        self.frame += 1;

        // Sınıra tam 10 ms kalmışken yeni şarkı daha kısık çalacaksa kazanç doğrusal olarak iner
        // ve tam sınırda yeni seviyeye varır: yeni şarkının ilk karesi fazla yüksek çalmaz (#55).
        // (Sınır daha geç öğrenildiyse iniş birkaç kareye sıkışıp tık üretmesin diye yapılmaz.)
        if let Some(start) = self.next_start {
            let left = start.saturating_sub(frame);
            if left == self.ramp_frames
                && !self.next_blended
                && self.next_target * self.next_protect < self.gain * self.protect
            {
                self.ramping_down = true;
            }
            if self.ramping_down && left > 0 {
                let n = left as f64;
                self.gain += (self.next_target - self.gain) / n;
                self.protect += (self.next_protect - self.protect) / n;
                return self.gain * self.protect;
            }
        }
        if self.ramp_left > 0 {
            let n = self.ramp_left as f64;
            self.gain += (self.target - self.gain) / n;
            self.protect += (self.protect_target - self.protect) / n;
            self.ramp_left -= 1;
            return self.gain * self.protect;
        }

        self.gain = approach(self.gain, self.target, self.update_coef);
        let coef = if self.protect_target < self.protect {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.protect = approach(self.protect, self.protect_target, coef);
        self.gain * self.protect
    }

    /// Çalan şarkının boşluğu (dB).
    pub fn headroom_db(&self) -> f64 {
        self.headroom_db
    }
}

/// `value`'yu `target`'a yaklaştırır; çok yaklaşınca tam hedefe oturur (kazanç 1 ise ses
/// bit bit aynen geçsin).
#[inline]
fn approach(value: f64, target: f64, coef: f64) -> f64 {
    let next = value + (target - value) * coef;
    if (next - target).abs() < 1e-9 {
        target
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::bass::BassPeaks;

    const RATE: u32 = 48_000;

    fn loud() -> Loudness {
        Loudness {
            integrated_lufs: -8.0,
            true_peak_dbtp: 0.0,
        }
    }

    fn quiet() -> Loudness {
        Loudness {
            integrated_lufs: -20.0,
            true_peak_dbtp: -12.0,
        }
    }

    fn to_db(gain: f64) -> f64 {
        20.0 * gain.log10()
    }

    fn run(leveler: &mut Leveler, levels: &TrackLevels, frames: usize, boost: f64) -> f64 {
        leveler.begin_block(levels, true, boost, BassBoost::default());
        let mut gain = 0.0;
        for _ in 0..frames {
            gain = leveler.next_gain(levels, true);
        }
        gain
    }

    #[test]
    fn album_degerleri_bulununca_saklanir_bulunamayinca_arayla_sorulur() {
        let gains = AlbumGains::default();
        let path = Path::new("C:/Müzik/a.flac");
        let t0 = Instant::now();
        assert!(gains.due(path, t0), "hiç sorulmadı");
        gains.put(path, None, t0);
        assert!(
            !gains.due(path, t0 + ALBUM_RETRY / 2),
            "yeni sorulanı hemen yinelemez"
        );
        assert!(
            gains.due(path, t0 + ALBUM_RETRY),
            "bulunamayan arayla yeniden sorulur"
        );
        assert_eq!(gains.get(path), None);
        let album = Loudness {
            integrated_lufs: -11.0,
            true_peak_dbtp: -0.5,
        };
        gains.put(path, Some(album), t0 + ALBUM_RETRY);
        assert_eq!(gains.get(path), Some(album));
        assert!(
            !gains.due(path, t0 + ALBUM_RETRY * 10),
            "bulunan bir daha sorulmaz"
        );
    }

    #[test]
    fn kapsam_albumu_ne_zaman_acar() {
        let control = LoudnessControl::new(true);
        assert_eq!(control.scope(), LoudnessScope::Smart, "varsayılan akıllı");
        assert!(
            !control.album_active(),
            "akıllı: albüm sırası bildirilmedikçe şarkı"
        );
        control.set_album_in_order(true);
        assert!(control.album_active());
        control.set_scope(LoudnessScope::Track);
        assert!(
            !control.album_active(),
            "şarkı kapsamı albüm sırasında da şarkı"
        );
        control.set_scope(LoudnessScope::Album);
        control.set_album_in_order(false);
        assert!(control.album_active(), "albüm kapsamı karışıkta da albüm");
        assert_eq!(control.scope(), LoudnessScope::Album);
    }

    #[test]
    fn album_modunda_albumun_kazanci_sarkinin_tepesiyle() {
        // Şarkı −8 LUFS (tepe −0 dBTP); albüm −11 LUFS (albüm tepesi −0 dBTP).
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let album = Loudness {
            integrated_lufs: -11.0,
            true_peak_dbtp: 0.0,
        };
        // Albüm değeri gelmeden ya da albüm modu kapalıyken şarkının kendi kazancı.
        levels.set_album_mode(true);
        assert_eq!(levels.level(0, true).gain_db, -6.0);
        levels.set_album_loudness(0, album);
        levels.set_album_mode(false);
        assert_eq!(levels.level(0, true).gain_db, -6.0);
        // Albüm modunda albümün kazancı: −14 − (−11) = −3 dB; boşluk şarkının kendi tepesinden.
        levels.set_album_mode(true);
        let level = levels.level(0, true);
        assert_eq!(level.gain_db, -3.0);
        assert_eq!(
            level.headroom_db, 2.0,
            "tepe 0 − 3 = −3 dBTP; tavana (−1) 2 dB"
        );
        // Eşitleme kapalıyken albüm modu kazanç vermez.
        assert_eq!(levels.level(0, false).gain_db, 0.0);
        // Yuvası yeniden kullanılan yeni şarkı (8 şarkı sonra aynı yuva) eski albüm değerini taşımaz.
        for _ in 0..SLOTS {
            levels.begin_track(0);
        }
        let newest = levels.count() - 1;
        assert_eq!(newest % SLOTS, 0, "ilk şarkının yuvası");
        levels.set_loudness(newest, Some(loud()));
        assert_eq!(levels.level(newest, true).gain_db, -6.0);
    }

    #[test]
    fn olculmus_sarki_hedefe_getirilir_ve_bosluk_hesaplanir() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let level = levels.level(0, true);
        assert_eq!(level.gain_db, -6.0);
        assert_eq!(
            level.headroom_db, 5.0,
            "kısılan şarkının tepesi −6 dBTP'ye iner; sınırlayıcının tavanına (−1 dBTP) 5 dB kalır"
        );
        // Eşitleme kapalıyken kazanç yok; boşluk yalnızca tepeden.
        assert_eq!(
            levels.level(0, false),
            TrackLevel {
                gain_db: 0.0,
                headroom_db: 0.0,
                bass_peaks: None,
            }
        );
        // Ölçülmemiş şarkı: tipik kayıt varsayılır, boşluğa güvenilmez.
        let unknown = TrackLevels::new().level(0, true);
        assert_eq!(unknown.gain_db, -4.0);
        assert_eq!(unknown.headroom_db, 0.0);
    }

    #[test]
    fn olcum_baslangicta_biliniyorsa_gecis_olmadan_baslar() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        let first = leveler.next_gain(&levels, true);
        assert!((to_db(first) + 6.0).abs() < 1e-9);
    }

    #[test]
    fn olcum_sonradan_gelince_yavasca_duzelir() {
        let levels = TrackLevels::new();
        let mut leveler = Leveler::new(RATE, &levels, true);
        assert!((to_db(run(&mut leveler, &levels, 10, 0.0)) + 4.0).abs() < 1e-6);
        levels.set_loudness(0, Some(quiet())); // +6 dB'ye çıkmalı (tepe izin veriyor)
        let after_100ms = to_db(run(&mut leveler, &levels, RATE as usize / 10, 0.0));
        assert!(
            after_100ms > -4.0 && after_100ms < 0.0,
            "ani değil: {after_100ms}"
        );
        let settled = to_db(run(&mut leveler, &levels, RATE as usize * 15, 0.0));
        assert!((settled - 6.0).abs() < 0.01, "{settled}");
    }

    #[test]
    fn bosluksuz_geciste_kazanc_tam_sinirda_degisir() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        // 1. şarkı 1000. karede biter; 2. şarkı (sessiz kayıt) o karede başlar.
        levels.begin_track(1000);
        levels.set_loudness(1, Some(quiet()));
        leveler.begin_block(&levels, true, 0.0, BassBoost::default());
        let mut gains = Vec::new();
        for _ in 0..1000 + RATE as usize {
            gains.push(to_db(leveler.next_gain(&levels, true)));
        }
        assert!(
            gains[..1000].iter().all(|&g| (g + 6.0).abs() < 1e-9),
            "sınırdan önce −6"
        );
        assert!(gains[1000] > -6.0, "sınırda değişmeye başlar");
        assert!(gains[1000] < -5.0, "tık olmasın diye kısa bir geçişle");
        // Yeni şarkı 10 ms içinde kendi seviyesinde (eskiden 0,1 sn'lik yaklaşma).
        let ramp = RATE as usize / 100;
        assert!(
            gains[1000 + ramp..].iter().all(|&g| (g - 6.0).abs() < 1e-9),
            "10 ms sonra +6"
        );
    }

    /// Bir oturumu ses iş parçacığı gibi çalar: her 10 ms'lik turun başında hedefler güncellenir.
    fn render_blocks(
        leveler: &mut Leveler,
        levels: &TrackLevels,
        frames: usize,
        normalize: bool,
        boost: f64,
    ) -> Vec<f64> {
        let block = RATE as usize / 100;
        let mut gains = Vec::with_capacity(frames);
        while gains.len() < frames {
            leveler.begin_block(levels, normalize, boost, BassBoost::default());
            for _ in 0..block.min(frames - gains.len()) {
                gains.push(leveler.next_gain(levels, normalize));
            }
        }
        gains
    }

    #[test]
    fn sessizden_yuksege_geciste_yeni_sarki_fazla_yuksek_baslamaz() {
        // Sessiz kayıt (+6 dB) bitince yüksek kayıt (−6 dB) başlar (#55): yeni şarkının ilk
        // karesi bile hedefinin üstünde çalmamalı (eskiden ~50 ms 9–12 dB fazla yüksekti).
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(quiet()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        let boundary = RATE as usize;
        levels.begin_track(boundary as u64);
        levels.set_loudness(1, Some(loud()));
        let gains = render_blocks(&mut leveler, &levels, 2 * RATE as usize, true, 0.0);
        let ramp = RATE as usize / 100;
        assert!(
            gains[..boundary - ramp]
                .iter()
                .all(|&g| (to_db(g) - 6.0).abs() < 1e-9),
            "sınıra 10 ms kalana kadar +6"
        );
        assert!(
            gains[boundary..].iter().all(|&g| to_db(g) <= -6.0 + 1e-9),
            "yeni şarkı ilk karesinden hedefinde: {}",
            to_db(gains[boundary])
        );
        // Geçiş tık üretmez: kare başına değişim, 10 ms'lik doğrusal inişten büyük değil.
        let step = (db_to_linear(6.0) - db_to_linear(-6.0)) / ramp as f64;
        let worst = gains
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(worst <= step * (1.0 + 1e-9), "{worst} > {step}");
    }

    #[test]
    fn sinir_gec_ogrenilirse_gecis_sinirdan_sonra_ve_tiksiz() {
        // Sıradaki şarkı sınıra 2 ms kala eklendi (ör. tampon neredeyse boşken): iniş birkaç
        // kareye sıkışmaz; yeni şarkı ilk 10 ms'de kendi seviyesine iner.
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(quiet()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        let boundary = RATE as usize;
        let ramp = RATE as usize / 100;
        let mut gains = render_blocks(&mut leveler, &levels, boundary - ramp / 5, true, 0.0);
        levels.begin_track(boundary as u64);
        levels.set_loudness(1, Some(loud()));
        gains.extend(render_blocks(
            &mut leveler,
            &levels,
            RATE as usize,
            true,
            0.0,
        ));
        let step = (db_to_linear(6.0) - db_to_linear(-6.0)) / ramp as f64;
        let worst = gains
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(worst <= step * (1.0 + 1e-9), "{worst} > {step}");
        assert!(gains[boundary + ramp..]
            .iter()
            .all(|&g| (to_db(g) + 6.0).abs() < 1e-9));
    }

    /// Sınırdan önceki iniş (yeni şarkı daha kısık): eşitleme kazancı da ekolayzerin koruma
    /// kısması da kalan kare sayısına bölünerek iner, yani ikisi de düz bir çizgidir. Her biri
    /// her karede hedefine doğru monoton ilerler, hedefini aşmaz ve tam sınırda hedefine varır.
    /// Beklenen değerler el hesabıdır: N = 480 karelik inişin k. karesinde değer
    /// v₀ + (v₁ − v₀)·k/N (k = 1..N). Kanıt: değer k. karede buradaysa kalan N − k kareye
    /// bölünen fark (v₁ − v₀)·(N − k)/N / (N − k) = (v₁ − v₀)/N'dir, her kare aynı adım.
    /// Mevcut testlerde ekolayzer düz olduğundan koruma hep 1'di: korumanın inişi sınanmıyordu.
    #[test]
    fn sinirdan_once_inis_dogrusal_ve_hedefi_asmaz() {
        // Ekolayzer +5 dB. 1. şarkı: −20 LUFS, tepe −12 dBTP → eşitleme +6 dB, tepe −6 dBTP;
        // −1 dBTP tavanına 5 dB boşluk: koruma kısmaz (1). 2. şarkı: −8 LUFS, tepe +2 dBTP →
        // eşitleme −6 dB, tepe −4 dBTP; 3 dB boşluk: koruma 5 − 3 = 2 dB kısar.
        let eq_db = 5.0;
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(quiet()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        let boundary = RATE as usize;
        levels.begin_track(boundary as u64);
        levels.set_loudness(
            1,
            Some(Loudness {
                integrated_lufs: -8.0,
                true_peak_dbtp: 2.0,
            }),
        );
        // Ses iş parçacığı gibi: her 10 ms'lik turun başında hedefler güncellenir. Kazanç ve
        // koruma ayrı ayrı kaydedilir (ikisi de inişte doğrusal; çarpımları değil).
        let block = RATE as usize / 100;
        let frames = boundary + RATE as usize / 10;
        let mut gains = Vec::with_capacity(frames);
        let mut protects = Vec::with_capacity(frames);
        let mut totals = Vec::with_capacity(frames);
        while totals.len() < frames {
            leveler.begin_block(&levels, true, eq_db, BassBoost::default());
            for _ in 0..block {
                totals.push(leveler.next_gain(&levels, true));
                gains.push(leveler.gain);
                protects.push(leveler.protect);
            }
        }

        let ramp = RATE as usize / 100; // 10 ms = 480 kare
        let start = boundary - ramp;
        // 480 ardışık toplamanın yuvarlama birikimi en çok ~480 · 2⁻⁵² · 2 ≈ 2e-13'tür; 1e-12
        // bunun üstünde, ama en küçük iniş adımının ((1 − 0,79) / 480 ≈ 4e-4) çok altında.
        let tolerance = 1e-12;
        let check = |name: &str, values: &[f64], from: f64, to: f64| {
            assert!(
                (values[start - 1] - from).abs() < tolerance,
                "{name}: iniş sınıra 10 ms kala başlar ({} ≠ {from})",
                values[start - 1]
            );
            for (k, &value) in values[start..boundary].iter().enumerate() {
                let step = (k + 1) as f64;
                let expected = from + (to - from) * step / ramp as f64;
                assert!(
                    (value - expected).abs() < tolerance,
                    "{name}, iniş karesi {}: {value}, beklenen {expected}",
                    k + 1
                );
                assert!(
                    value >= to - tolerance,
                    "{name}, iniş karesi {}: hedefin altına indi",
                    k + 1
                );
            }
            // Değişmez: her kare hedefe doğru (aşağı) ilerler. Negatif bir fark eklemek kayan
            // noktada sayıyı büyütemez: tolerans yok.
            assert!(
                values[start - 1..boundary].windows(2).all(|w| w[1] <= w[0]),
                "{name}: iniş monoton olmalı"
            );
            // Tam sınırda hedefte; yeni şarkı da orada kalır.
            assert!(
                values[boundary - 1..]
                    .iter()
                    .all(|&v| (v - to).abs() < tolerance),
                "{name}: sınırdan sonra hedefte kalmalı"
            );
        };
        check("kazanç", &gains, db_to_linear(6.0), db_to_linear(-6.0));
        check("koruma", &protects, 1.0, db_to_linear(-2.0));
        // Toplam kazanç da iki inişin çarpımı olarak monoton iner, hiçbir karede yeni şarkının
        // seviyesinin altına düşmez ve sınırdan sonra onu aşmaz (yeni şarkı fazla yüksek başlamaz).
        let new_total = db_to_linear(-6.0) * db_to_linear(-2.0);
        assert!(totals[start - 1..boundary].windows(2).all(|w| w[1] <= w[0]));
        assert!(totals[start..].iter().all(|&g| g >= new_total - tolerance));
        assert!(totals[boundary..]
            .iter()
            .all(|&g| g <= new_total + tolerance));
    }

    #[test]
    fn esitleme_acilinca_koruma_kazanctan_once_kalkmaz() {
        // 0 dBTP'lik yüksek kayıt, ekolayzer +6 dB (#55). Eşitleme kapalıyken koruma 6 dB
        // kısar. Eşitleme açılınca kazanç 1,5 sn'de −6 dB'ye iner; koruma ondan önce kalkarsa
        // ses 0 dBFS'yi aşar (eskiden ~0,7 sn sonra +3 dBFS). Oturumun ilk karesi de korumalı
        // (eskiden koruma 0 dB'den başlayıp 10 ms'de iniyordu: her sarmada +6 dBFS).
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let mut leveler = Leveler::new(RATE, &levels, false);
        let mut gains = render_blocks(&mut leveler, &levels, RATE as usize, false, 6.0);
        gains.extend(render_blocks(
            &mut leveler,
            &levels,
            10 * RATE as usize,
            true,
            6.0,
        ));
        let worst = gains
            .iter()
            .map(|&g| 6.0 + to_db(g))
            .fold(f64::MIN, f64::max);
        assert!(worst <= 0.05, "ekolayzerli tepe {worst:.2} dBFS");
        // Sonunda: −6 dB eşitleme; −1 dBTP tavanına 5 dB boşluk, +6 dB'nin 1 dB'sini koruma kısar.
        assert!((to_db(*gains.last().unwrap()) + 7.0).abs() < 0.01);
    }

    #[test]
    fn ekolayzer_ancak_bosluk_yetmezse_kisilir() {
        let levels = TrackLevels::new();
        // −6 dB eşitleme → tepe −6 dBTP, sınırlayıcının tavanına (−1 dBTP) 5 dB boşluk.
        levels.set_loudness(0, Some(loud()));
        let mut leveler = Leveler::new(RATE, &levels, true);
        // +5 dB bas: boşluk yetiyor, koruma kısması yok.
        let g = to_db(run(&mut leveler, &levels, RATE as usize, 5.0));
        assert!((g + 6.0).abs() < 1e-6, "{g}");
        // +10 dB: 5 dB yetmiyor, hızla (10 ms) kısılır.
        let g = to_db(run(&mut leveler, &levels, RATE as usize / 10, 10.0));
        assert!((g + 11.0).abs() < 0.01, "{g}");
        // Yükseltme azalınca koruma yavaşça kalkar.
        let g = to_db(run(&mut leveler, &levels, RATE as usize / 100, 0.0));
        assert!(g < -10.0, "hemen kalkmaz: {g}");
        let g = to_db(run(&mut leveler, &levels, RATE as usize * 10, 0.0));
        assert!((g + 6.0).abs() < 1e-6, "{g}");
    }

    #[test]
    fn olculen_bas_tepeleri_korumayi_gereksiz_kismaktan_kurtarir() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud())); // −6 dB eşitleme → −1 dBTP tavanına 5 dB boşluk
        let bass = BassBoost {
            shelf_db: 12.0,
            ..BassBoost::default()
        };
        let mut leveler = Leveler::new(RATE, &levels, true);
        // Ölçüm yok: en kötü durum, rafın tamamı (12 − 5 = 7 dB kısılır).
        leveler.begin_block(&levels, true, 0.0, bass);
        let mut gain = 0.0;
        for _ in 0..RATE {
            gain = leveler.next_gain(&levels, true);
        }
        assert!((to_db(gain) + 13.0).abs() < 0.01, "{}", to_db(gain));
        // Ölçüldü: bu şarkıda +12 dB bas tepeyi yalnızca 2,5 dB yükseltiyor; boşluk yetiyor.
        levels.set_bass_peaks(
            0,
            &BassPeaks {
                shelf_rise_db: [0.3, 0.8, 1.5, 2.5, 4.0, 6.0, 8.0, 10.5, 13.0],
                octave_band_db: -9.0,
            },
        );
        assert!(levels.has_bass_peaks(0));
        leveler.begin_block(&levels, true, 0.0, bass);
        for _ in 0..RATE * 10 {
            gain = leveler.next_gain(&levels, true);
        }
        assert!(
            (to_db(gain) + 6.0).abs() < 0.01,
            "yalnızca eşitleme: {}",
            to_db(gain)
        );
        // Yeni şarkı başlayınca ölçümü yoktur.
        levels.begin_track(1_000_000);
        assert!(!levels.has_bass_peaks(1));
    }

    #[test]
    fn esitleme_kapali_ve_ekolayzer_duzken_kazanc_tam_bir() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud()));
        let mut leveler = Leveler::new(RATE, &levels, false);
        leveler.begin_block(&levels, false, 0.0, BassBoost::default());
        for _ in 0..1000 {
            assert_eq!(leveler.next_gain(&levels, false), 1.0);
        }
    }

    #[test]
    fn eski_sarkilar_tablodan_duser() {
        let levels = TrackLevels::new();
        for i in 1..20u64 {
            levels.begin_track(i * 100);
        }
        assert_eq!(levels.count(), 20);
        assert!(!levels.is_known(0), "çok eskisi artık tutulmuyor");
        levels.set_loudness(0, Some(loud())); // yok sayılır, yeni şarkıyı bozmaz
        assert!(!levels.is_known(16));
        levels.set_loudness(19, Some(loud()));
        assert!(levels.is_known(19));
    }
    /// Akıllı geçiş (Faz 6): karışımın içinde giden şarkının payı sınırdan önce gelenin kazanç
    /// oranıyla, sonra bu oranın tersiyle çarpılmıştır. Ses iş parçacığı sınırda kazancı tam bu
    /// oranla değiştirir: duyulan ses sürekli kalır, sınırdan önce kısılma (10 ms iniş) olmaz.
    #[test]
    fn gecis_sinirinda_kazanc_karisimin_oraniyla_atlamadan_degisir() {
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud())); // −6 dB
        let mut leveler = Leveler::new(RATE, &levels, true);
        levels.begin_blend(1000);
        assert!(levels.is_blended(1));
        assert!(!levels.is_blended(0));
        levels.set_loudness(1, Some(quiet())); // +6 dB
        let ratio = db_to_linear(12.0);
        levels.set_blend_ratio(1, ratio);
        leveler.begin_block(&levels, true, 0.0, BassBoost::default());
        let gains: Vec<f64> = (0..1000 + RATE as usize)
            .map(|_| to_db(leveler.next_gain(&levels, true)))
            .collect();
        assert!(
            gains[..1000].iter().all(|&g| (g + 6.0).abs() < 1e-9),
            "sınırdan önce iniş yok: karışım oranı zaten içinde"
        );
        assert!(
            gains[1000..].iter().all(|&g| (g - 6.0).abs() < 1e-9),
            "sınırda tam oranla (+12 dB), geçişsiz: {}",
            gains[1000]
        );
        // Sıradan şarkı sınırı yine eskisi gibi: yeni şarkı başlayınca işaret kalkar.
        levels.begin_track(5000);
        assert!(!levels.is_blended(2));
    }

    #[test]
    fn gecis_orani_sonradan_degisen_olcume_yumusakca_yaklasir() {
        // Karıştırırken gelen şarkının ölçümü yoktu (varsayım, −4 dB); ölçüm sonradan geldi
        // (+6 dB). Sınırda kazanç karışımın oranıyla değişir, sonra ölçüme yumuşakça yaklaşır.
        let levels = TrackLevels::new();
        levels.set_loudness(0, Some(loud())); // −6 dB
        let mut leveler = Leveler::new(RATE, &levels, true);
        levels.begin_blend(100);
        levels.set_blend_ratio(1, db_to_linear(2.0)); // varsayımla −4 dB
        levels.set_loudness(1, Some(quiet()));
        leveler.begin_block(&levels, true, 0.0, BassBoost::default());
        let mut gains = Vec::new();
        for _ in 0..101 {
            gains.push(to_db(leveler.next_gain(&levels, true)));
        }
        assert!((gains[99] + 6.0).abs() < 1e-9);
        assert!((gains[100] + 4.0).abs() < 1e-3, "{}", gains[100]);
        let settled = to_db(run(&mut leveler, &levels, RATE as usize * 15, 0.0));
        assert!((settled - 6.0).abs() < 0.01, "{settled}");
        // Geçersiz oran (sıfır, NaN) sesi susturmaz: 1 sayılır.
        levels.begin_blend(RATE as u64 * 20);
        levels.set_blend_ratio(2, f64::NAN);
        assert_eq!(levels.blend_ratio(2), 1.0);
        levels.set_blend_ratio(2, 0.0);
        assert_eq!(levels.blend_ratio(2), 1.0);
    }

    #[test]
    fn erken_tahmin_kesin_olcumun_ustune_yazmaz_ve_kesin_sayilmaz() {
        let levels = TrackLevels::new();
        assert!(!levels.is_known(0) && !levels.is_final(0));
        levels.set_loudness_estimate(0, quiet());
        assert!(levels.is_known(0), "ilk ses başlayabilir");
        assert!(!levels.is_final(0), "kesin ölçüm hâlâ bekleniyor");
        assert!((levels.level(0, true).gain_db - 6.0).abs() < 1e-9);
        levels.set_loudness(0, Some(loud()));
        assert!(levels.is_final(0));
        levels.set_loudness_estimate(0, quiet());
        assert!(
            (levels.level(0, true).gain_db + 6.0).abs() < 1e-9,
            "kesin ölçüm korunur"
        );
    }
}
