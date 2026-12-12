//! Otomatik DJ paneli için çekirdek katmanı (F6 v1): sessiz seçiciyi ([`super::selector`]) arayüzün
//! konuştuğu biçime çevirir. İş seçicidedir; burada yalnızca girdi doğrulama, tohum ve saat, çıktıyı
//! şarkı bilgisiyle (ad, sanatçı, BPM, ton) zenginleştirme ve anlaşılır Türkçe hata mesajları vardır.
//!
//! Durumsuzdur: "adımı değiştir" için arayüz mevcut seti (yol + kilit) geri gönderir, çekirdek hiçbir
//! set saklamaz. Aynı öneriyi yinelemek için çıktıdaki tohum isteğe geri verilir.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::feature_card::FeatureCard;
use super::selector::{
    replace_step, select_set, EnergyCurve, Lock, SelectError, SelectedSet, SelectionRequest,
    SetLength, Step, DEFAULT_EXPLORATION,
};
use crate::audio::tag_meta::genre_key;

/// Bir isteğin en çok şarkı sayısı ve en uzun süresi (dakika). Şarkı tavanı süreyle istenen sete de
/// uygulanır (kısa şarkılarla 600 dk 200'ü aşabilir; set 200'de durur ve notta söylenir).
pub const MAX_TRACKS: u32 = 200;
pub const MAX_MINUTES: u32 = 600;
/// Ne şarkı sayısı ne süre verilmişse kurulan set.
pub const DEFAULT_TRACKS: u32 = 12;

/// Hedef enerji eğrisi (arayüzdeki beş seçenek).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DjCurve {
    Flat,
    Rising,
    Wave,
    PeakMiddle,
    #[default]
    SinglePeak,
}

impl From<DjCurve> for EnergyCurve {
    fn from(curve: DjCurve) -> Self {
        match curve {
            DjCurve::Flat => Self::Flat,
            DjCurve::Rising => Self::Rising,
            DjCurve::Wave => Self::Wave,
            DjCurve::PeakMiddle => Self::PeakMiddle,
            DjCurve::SinglePeak => Self::SinglePeak,
        }
    }
}

/// Setin bir yerine sabitlenmiş şarkı (0 = ilk).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjLock {
    pub position: u32,
    pub path: String,
}

/// Setin şarkılarının seçileceği yer. Başlangıç şarkısı ve kilitli şarkılar havuz dışında da olabilir
/// (çalan şarkıdan albüme geçilebilir); geri kalan her adım havuzdan seçilir.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DjPool {
    /// Bütün kütüphane.
    #[default]
    Library,
    /// Bir albüm: kütüphanedeki albüm sayfasıyla aynı eşleşme (ad ve albüm sanatçısı, yoksa sanatçı).
    Album {
        album: String,
        artist: Option<String>,
    },
    /// Bir sanatçının şarkıları (albüm sanatçısı, yoksa sanatçı; sanatçı sayfasıyla aynı).
    Artist { artist: String },
    /// Bir çalma listesinin kütüphanedeki şarkıları.
    Playlist {
        #[cfg_attr(test, ts(type = "number"))]
        id: i64,
    },
    /// Bir tür (etiketteki türlerden biri; büyük-küçük harf ve Türkçe I/İ farkı yok sayılır).
    Genre { genre: String },
    /// Yıl aralığı (iki uç dahil); yılı etiketlenmemiş şarkı girmez.
    Years { from: u16, to: u16 },
    /// Bir klasör ve alt klasörleri.
    Folder { path: String },
}

impl DjPool {
    /// "Yetmedi" notundaki adı; kütüphanede `None`.
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::Library => None,
            Self::Album { .. } => Some("Albüm"),
            Self::Artist { .. } => Some("Sanatçının şarkıları"),
            Self::Playlist { .. } => Some("Çalma listesi"),
            Self::Genre { .. } => Some("Bu türün şarkıları"),
            Self::Years { .. } => Some("Bu yılların şarkıları"),
            Self::Folder { .. } => Some("Klasör"),
        }
    }

    /// Kart havuzda mı? Çalma listesinin şarkıları (`playlist`) yalnızca o türde kullanılır.
    fn contains(&self, card: &FeatureCard, playlist: &HashSet<&str>) -> bool {
        let shown_artist = || card.album_artist.as_deref().or(card.artist.as_deref());
        match self {
            Self::Library => true,
            Self::Album { album, artist } => {
                card.album.as_deref() == Some(album.as_str()) && shown_artist() == artist.as_deref()
            }
            Self::Artist { artist } => shown_artist() == Some(artist.as_str()),
            Self::Playlist { .. } => playlist.contains(card.path.as_str()),
            Self::Genre { genre } => {
                let wanted = genre_key(genre.trim());
                card.genres.iter().any(|g| genre_key(g.trim()) == wanted)
            }
            Self::Years { from, to } => {
                let (low, high) = if from <= to { (from, to) } else { (to, from) };
                card.year.is_some_and(|y| (*low..=*high).contains(&y))
            }
            Self::Folder { path } => in_folder(&card.path, path),
        }
    }
}

/// Yol klasörün içinde mi (alt klasörler dahil)? Windows yolları: `\` ile `/` aynı, büyük-küçük harf
/// farksız; "Müzik\Rock" "Müzik\Rock 2"yi kapsamaz.
fn in_folder(path: &str, folder: &str) -> bool {
    // Basit küçük harf: NTFS'in büyük-küçük harf tablosu Türkçe değildir ("İ" ile "i" ayrı harftir).
    let norm = |s: &str| -> String { s.replace('\\', "/").to_lowercase() };
    let folder = norm(folder);
    let folder = folder.trim_end_matches('/');
    if folder.is_empty() {
        return false;
    }
    norm(path)
        .strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Havuz seçeneklerinden biri: ad, şarkı sayısı ve analizi bitmiş (sete girebilecek) şarkı sayısı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjChoice {
    pub name: String,
    /// Albümün sanatçısı (albüm sanatçısı, yoksa sanatçı); albüm dışında `None`.
    pub artist: Option<String>,
    pub tracks: u32,
    /// Sete girebilecek olanlar: analizi bitmiş, temposu bulunmuş, "bir daha çalma" denmemiş.
    pub ready: u32,
}

/// Panelin havuz seçenekleri: kütüphanedeki albümler, sanatçılar, türler ve yıl aralığı. Eşleşme
/// [`DjPool::contains`] ile aynıdır, sayılar o havuzla kurulacak sete girebilecek şarkılardır.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjPoolChoices {
    pub albums: Vec<DjChoice>,
    pub artists: Vec<DjChoice>,
    /// Türler: aynı türün yazım farkları (büyük-küçük harf) tek seçenek; ad en sık yazımdır.
    pub genres: Vec<DjChoice>,
    /// Etiketli en eski ve en yeni yıl; hiç yıl yoksa `None`.
    pub first_year: Option<u16>,
    pub last_year: Option<u16>,
}

/// Sete girebilir mi (seçicinin kuralı; son çalınanlar istek saatine bağlı olduğundan sayılmaz).
fn ready(card: &FeatureCard) -> bool {
    super::selector::can_be_chosen(card)
}

/// Kartlardan havuz seçenekleri. Sıra: ada göre (arayüz Türkçe sıralar); boş ad seçenek olmaz.
pub fn pool_choices(cards: &[FeatureCard]) -> DjPoolChoices {
    type Count = (u32, u32);
    let bump = |count: &mut Count, card: &FeatureCard| {
        count.0 += 1;
        count.1 += u32::from(ready(card));
    };
    let mut albums: HashMap<(String, Option<String>), Count> = HashMap::new();
    let mut artists: HashMap<String, Count> = HashMap::new();
    // Tür anahtarı → (yazımların sayısı, sayaç).
    let mut genres: HashMap<String, (HashMap<String, u32>, Count)> = HashMap::new();
    let (mut first_year, mut last_year) = (None::<u16>, None::<u16>);
    for card in cards {
        let shown = card.album_artist.as_deref().or(card.artist.as_deref());
        if let Some(album) = card.album.as_deref().filter(|a| !a.trim().is_empty()) {
            bump(
                albums
                    .entry((album.to_owned(), shown.map(str::to_owned)))
                    .or_default(),
                card,
            );
        }
        if let Some(artist) = shown.filter(|a| !a.trim().is_empty()) {
            bump(artists.entry(artist.to_owned()).or_default(), card);
        }
        let mut seen = HashSet::new();
        for genre in &card.genres {
            let name = genre.trim();
            let key = genre_key(name);
            if key.is_empty() || !seen.insert(key.clone()) {
                continue;
            }
            let entry = genres.entry(key).or_default();
            *entry.0.entry(name.to_owned()).or_default() += 1;
            bump(&mut entry.1, card);
        }
        if let Some(year) = card.year {
            first_year = Some(first_year.map_or(year, |y| y.min(year)));
            last_year = Some(last_year.map_or(year, |y| y.max(year)));
        }
    }
    let choice = |name: String, artist: Option<String>, (tracks, ready): Count| DjChoice {
        name,
        artist,
        tracks,
        ready,
    };
    let mut albums: Vec<DjChoice> = albums
        .into_iter()
        .map(|((album, artist), count)| choice(album, artist, count))
        .collect();
    let mut artists: Vec<DjChoice> = artists
        .into_iter()
        .map(|(artist, count)| choice(artist, None, count))
        .collect();
    let mut genres: Vec<DjChoice> = genres
        .into_values()
        .map(|(spellings, count)| {
            // En sık yazım; eşitlikte sözlük sırası (sonuç her seferinde aynı).
            let name = spellings
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
                .map(|(name, _)| name)
                .unwrap_or_default();
            choice(name, None, count)
        })
        .collect();
    let order =
        |a: &DjChoice, b: &DjChoice| a.name.cmp(&b.name).then_with(|| a.artist.cmp(&b.artist));
    albums.sort_by(order);
    artists.sort_by(order);
    genres.sort_by(order);
    DjPoolChoices {
        albums,
        artists,
        genres,
        first_year,
        last_year,
    }
}

/// "Set öner" isteği.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjRequest {
    /// Başlangıç şarkısının yolu (çalan ya da seçilen); `None`: seçici açılışı seçer.
    pub start: Option<String>,
    /// Şarkı sayısı. `minutes` verilmişse o geçerlidir; ikisi de yoksa [`DEFAULT_TRACKS`].
    pub tracks: Option<u32>,
    /// Hedef süre (dakika); sonuç yaklaşıktır.
    pub minutes: Option<u32>,
    pub curve: DjCurve,
    /// Keşif oranı 0..1 (arayüz 0–0,30 sunar).
    pub exploration: f64,
    /// Yeniden önerirken korunacak kilitli şarkılar.
    pub locks: Vec<DjLock>,
    /// Tohum; `None`: her öneride yeni. Aynı tohum ve girdi aynı seti verir.
    pub seed: Option<u32>,
    /// Şarkıların seçileceği yer (eski arayüz göndermezse bütün kütüphane).
    #[serde(default)]
    pub pool: DjPool,
}

impl Default for DjRequest {
    fn default() -> Self {
        Self {
            start: None,
            tracks: None,
            minutes: None,
            curve: DjCurve::default(),
            exploration: DEFAULT_EXPLORATION,
            locks: Vec::new(),
            seed: None,
            pool: DjPool::Library,
        }
    }
}

/// Mevcut setin bir adımı: "adımı değiştir" isteğinde geri gelir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjStepRef {
    pub path: String,
    pub locked: bool,
    /// Bu adım keşif adımıydı (setteki değer geri gönderilir; değiştirmede önceki keşif adımları korunur).
    pub discovery: bool,
}

/// Önerilen setin bir adımı.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjStep {
    pub position: u32,
    pub path: String,
    pub title: String,
    pub artist: Option<String>,
    pub bpm: Option<f64>,
    /// Camelot kodu (ör. "8A"); yalnızca güvenilir ton.
    pub key: Option<String>,
    pub duration_secs: Option<f64>,
    /// Neden bu şarkı (Türkçe).
    pub explanation: String,
    /// Kullanıcının kilitlediği ya da başlangıç olarak verdiği adım.
    pub locked: bool,
    /// Önceki şarkıyla geçiş zor mu.
    pub hard_pair: bool,
    pub discovery: bool,
}

/// Önerilen set.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DjSet {
    /// Bu setin tohumu (yinelemek için isteğe verilir).
    pub seed: u32,
    pub steps: Vec<DjStep>,
    pub total_secs: f64,
    pub hard_pairs: u32,
    pub notes: Vec<String>,
}

/// Kullanıcıya doğrudan gösterilen hatalar.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DjError {
    #[error("Kütüphanede şarkı yok. Önce Kütüphane sekmesinden bir klasör ekleyin.")]
    EmptyLibrary,
    #[error("Set kurmak için şarkıların analizi bitmeli. Analiz arka planda sürüyor; biraz sonra yeniden deneyin.")]
    NotAnalyzed,
    #[error("Uygun şarkı kalmadı: analizi bitmiş ve son zamanlarda çalınmamış şarkı gerekir.")]
    NoCandidates,
    #[error("Setteki bir şarkı kütüphanede bulunamadı (taşınmış ya da silinmiş olabilir).")]
    UnknownTrack(String),
    #[error("Çalan şarkı kütüphanede yok, o yüzden ondan başlanamaz. Şarkıyı kütüphaneye ekleyin ya da \"Çalan şarkıdan başla\" seçeneğini kapatın.")]
    StartNotInLibrary,
    #[error("Set çok uzun: en çok {} şarkılık set değiştirilebilir.", MAX_TRACKS)]
    TooLong,
    #[error("{0}. sıradaki kilit set dışında kalıyor; kilidi kaldırın ya da seti uzatın.")]
    LockOutOfRange(usize),
    #[error("Kilitler birbiriyle çelişiyor: aynı sıra ya da aynı şarkı iki kez kilitlenmiş.")]
    ConflictingLocks,
    #[error("Bu adım kilitli; değiştirmek için önce kilidi açın.")]
    StepLocked,
    #[error("Bu adım için başka uygun şarkı bulunamadı; set olduğu gibi kaldı.")]
    NoAlternative,
    #[error("Değiştirilecek sıra sette yok.")]
    NoSuchStep,
    #[error("Set en az bir şarkı olmalı.")]
    EmptyRequest,
    #[error("Seçtiğin kaynakta set kurulacak şarkı yok: şarkılar kütüphanede olmalı ve analizleri bitmiş olmalı.")]
    EmptyPool,
}

impl DjError {
    /// Program hatası mı (günlüğe yazılır)? Kullanıcının karşılaşabileceği durumlar (boş ya da analizsiz
    /// kütüphane, kilitli adım, başka uygun şarkı yok, taşınan şarkı…) hata değildir: yalnızca ekranda
    /// söylenir. Arayüzün hiç göndermemesi gereken istekler (sette olmayan sıra, boş istek) hatadır.
    pub fn is_fault(&self) -> bool {
        matches!(self, Self::NoSuchStep | Self::EmptyRequest)
    }
}

impl From<SelectError> for DjError {
    fn from(error: SelectError) -> Self {
        match error {
            SelectError::EmptyRequest => Self::EmptyRequest,
            SelectError::NoCandidates => Self::NoCandidates,
            SelectError::UnknownTrack(path) => Self::UnknownTrack(path),
            SelectError::LockOutOfRange(position) => Self::LockOutOfRange(position + 1),
            SelectError::ConflictingLocks => Self::ConflictingLocks,
            SelectError::NoSuchStep(_) => Self::NoSuchStep,
            SelectError::StepLocked(_) => Self::StepLocked,
            SelectError::NoAlternative => Self::NoAlternative,
        }
    }
}

/// Şimdi (Unix saniyesi, UTC) ve her öneride yeni bir tohum (saatin nanosaniyesinden).
pub fn clock() -> (i64, u32) {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seed = elapsed.as_nanos() as u64;
    (elapsed.as_secs() as i64, (seed ^ (seed >> 32)) as u32)
}

/// Tohumu seçicinin 64 bitlik tohumuna açar (SplitMix64 karıştırması: yakın tohumlar yakın set vermez).
fn mix_seed(seed: u32) -> u64 {
    let mut z = u64::from(seed).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Kütüphane boşsa ya da hiçbir şarkının analizi bitmemişse anlaşılır hata.
fn check_library(cards: &[FeatureCard]) -> Result<(), DjError> {
    if cards.is_empty() {
        return Err(DjError::EmptyLibrary);
    }
    if !cards.iter().any(ready) {
        return Err(DjError::NotAnalyzed);
    }
    Ok(())
}

fn selection(
    request: &DjRequest,
    locks: Vec<Lock>,
    seed: u32,
    now: i64,
) -> Result<SelectionRequest, DjError> {
    let length = match (request.minutes, request.tracks) {
        (Some(0), _) | (None, Some(0)) => return Err(DjError::EmptyRequest),
        (Some(minutes), _) => SetLength::Seconds(f64::from(minutes.min(MAX_MINUTES)) * 60.0),
        (None, Some(tracks)) => SetLength::Tracks(tracks.min(MAX_TRACKS) as usize),
        (None, None) => SetLength::Tracks(DEFAULT_TRACKS as usize),
    };
    let mut selection = SelectionRequest::new(length, mix_seed(seed), now);
    selection.start = request.start.clone();
    selection.curve = request.curve.into();
    selection.exploration = if request.exploration.is_finite() {
        request.exploration.clamp(0.0, 1.0)
    } else {
        DEFAULT_EXPLORATION
    };
    selection.locks = locks;
    // Tavan süre isteğinde de geçerli: yoksa kısa şarkılarla 600 dk 200'ü aşar ve "Buradan
    // değiştir" o sette `TooLong` verirdi.
    selection.max_tracks = MAX_TRACKS as usize;
    selection.pool_name = request.pool.label().map(str::to_owned);
    Ok(selection)
}

fn present(cards: &[FeatureCard], set: SelectedSet, seed: u32) -> DjSet {
    let by_path: HashMap<&str, &FeatureCard> = cards.iter().map(|c| (c.path.as_str(), c)).collect();
    let steps = set
        .steps
        .iter()
        .map(|step| {
            let card = by_path.get(step.path.as_str());
            DjStep {
                position: step.position as u32,
                path: step.path.clone(),
                title: card.map_or_else(|| step.path.clone(), |c| c.title.clone()),
                artist: card.and_then(|c| c.artist.clone()),
                bpm: card.and_then(|c| c.bpm),
                key: card
                    .and_then(|c| c.key.as_ref())
                    .filter(|k| k.is_confident())
                    .map(|k| k.camelot_code()),
                duration_secs: card.and_then(|c| c.duration_secs),
                explanation: step.explanation.clone(),
                locked: step.locked,
                hard_pair: step.hard_pair,
                discovery: step.discovery,
            }
        })
        .collect();
    DjSet {
        seed,
        steps,
        total_secs: set.total_secs,
        hard_pairs: set.hard_pairs as u32,
        notes: set.notes,
    }
}

/// Havuzdaki kartlar ve havuz dışından kalması gerekenler (`keep`: başlangıç, kilitler, mevcut set).
/// Bütün kütüphanede kartlar olduğu gibi döner. Havuzda analizi bitmiş şarkı yoksa anlaşılır hata.
fn pool_cards<'a>(
    cards: &'a [FeatureCard],
    pool: &DjPool,
    playlist: &[String],
    keep: &[&str],
) -> Result<std::borrow::Cow<'a, [FeatureCard]>, DjError> {
    if *pool == DjPool::Library {
        return Ok(std::borrow::Cow::Borrowed(cards));
    }
    let listed: HashSet<&str> = playlist.iter().map(String::as_str).collect();
    let mut any = false;
    let chosen: Vec<FeatureCard> = cards
        .iter()
        .filter(|c| {
            let inside = pool.contains(c, &listed);
            any |= inside && ready(c);
            inside || keep.contains(&c.path.as_str())
        })
        .cloned()
        .collect();
    if !any {
        return Err(DjError::EmptyPool);
    }
    Ok(std::borrow::Cow::Owned(chosen))
}

/// Yeni set önerir. `playlist`: havuz çalma listesiyse onun şarkılarının yolları (yoksa boş). `now`: Unix saniyesi (UTC); `fresh_seed`: istekte tohum yoksa kullanılır.
pub fn suggest(
    cards: &[FeatureCard],
    request: &DjRequest,
    playlist: &[String],
    now: i64,
    fresh_seed: u32,
) -> Result<DjSet, DjError> {
    check_library(cards)?;
    if let Some(start) = &request.start {
        // Çalan şarkı sürükle-bırakla açılmış olabilir: kütüphanede yoksa anlaşılır hata.
        if !cards.iter().any(|c| &c.path == start) {
            return Err(DjError::StartNotInLibrary);
        }
    }
    let seed = request.seed.unwrap_or(fresh_seed);
    let locks = request
        .locks
        .iter()
        .map(|l| Lock {
            position: l.position as usize,
            path: l.path.clone(),
        })
        .collect();
    let mut keep: Vec<&str> = request.locks.iter().map(|l| l.path.as_str()).collect();
    keep.extend(request.start.as_deref());
    let cards = pool_cards(cards, &request.pool, playlist, &keep)?;
    let set = select_set(&cards, &selection(request, locks, seed, now)?)?;
    Ok(present(&cards, set, seed))
}

/// `index`. adımı havuzdan başka bir şarkıyla değiştirir; kilitli adımlar korunur. Her değiştirmede yeni tohum
/// kullanılır (aynı tohumla art arda değiştirmek iki şarkı arasında gidip gelirdi).
pub fn replace(
    cards: &[FeatureCard],
    request: &DjRequest,
    playlist: &[String],
    current: &[DjStepRef],
    index: usize,
    now: i64,
    fresh_seed: u32,
) -> Result<DjSet, DjError> {
    check_library(cards)?;
    if current.len() > MAX_TRACKS as usize {
        return Err(DjError::TooLong);
    }
    let step = current.get(index).ok_or(DjError::NoSuchStep)?;
    if step.locked {
        return Err(DjError::StepLocked);
    }
    let locks: Vec<Lock> = current
        .iter()
        .enumerate()
        .filter(|(_, s)| s.locked)
        .map(|(position, s)| Lock {
            position,
            path: s.path.clone(),
        })
        .collect();
    // Başlangıç yok sayılır: set ilk adımını zaten taşır (çalan şarkı sonradan değişmiş olabilir).
    let mut selection = selection(request, locks.clone(), fresh_seed, now)?;
    selection.start = None;
    // Seçici yolu, sırayı, kilidi ve keşif işaretini okur (önceki keşif adımları korunur); puan
    // ayrıntısı yeniden hesaplanır.
    let previous = SelectedSet {
        steps: current
            .iter()
            .enumerate()
            .map(|(position, s)| Step {
                position,
                path: s.path.clone(),
                explanation: String::new(),
                parts: Default::default(),
                hard_pair: false,
                safe_transition: false,
                discovery: s.discovery,
                locked: s.locked,
            })
            .collect(),
        total_secs: 0.0,
        hard_pairs: 0,
        safe_transitions: 0,
        notes: Vec::new(),
    };
    // Değişen adımdan öncekiler ve kilitliler yerinde kalır: havuz dışında olsalar da (havuz sonradan
    // değişmiş olabilir) seçici onları tanımalı. Sonraki kilitsiz adımlar yeniden seçilir, o yüzden eski
    // setin havuz dışı şarkıları aday olmaz.
    let keep: Vec<&str> = current
        .iter()
        .enumerate()
        .filter(|(i, s)| *i < index || s.locked)
        .map(|(_, s)| s.path.as_str())
        .collect();
    let cards = pool_cards(cards, &request.pool, playlist, &keep)?;
    let set = replace_step(&cards, &selection, &previous, index)?;
    Ok(present(&cards, set, fresh_seed))
}

#[cfg(test)]
mod tests;
