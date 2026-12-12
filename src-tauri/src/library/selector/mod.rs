//! Sessiz seçici v1 (Otomatik DJ S4): özellik kartlarından, açıklamalı bir şarkı sırası kurar.
//!
//! Saf hesaptır: veritabanına, ses yoluna ve saate dokunmaz (şimdiki zaman ve rastgelelik tohumu
//! istekle gelir; aynı girdi aynı sırayı verir). Tasarım `docs/dj/SECIM-ARASTIRMASI.md` §7.2–7.4.
//!
//! - [`score`]: puan terimleri ve ağırlıklar ([`score::WEIGHTS`], tek yerde).
//! - `search`: ışın araması (genişlik 32), kilitler, "sıradakini değiştir".
//! - `explain`: her adımın Türkçe gerekçesi.
//!
//! **Puan** toplamsaldır (her terim ayrı görünür, [`ScoreParts`]): çift puanı (tempo penceresi oktavdan
//! bağımsız ve %6 içinde tam; Camelot komşuluğu × ton güveni; enerji sürekliliği; zor çift cezası: ölçü
//! güveni düşük, DJ'e hazır değil, LUFS sıçraması) + şarkı puanı (tercih tahmini, hedef eğriye uyum,
//! tekrar ve sanatçı tekrarı cezası, keşif bonusu). **Tını yakınlığı henüz yok** (tını vektörü S3'te
//! gelecek): ağırlığı 0'dır ve [`ScoreParts::timbre`] `None` döner; açıklamada "yok" diye belirtilir.
//!
//! **Adaylar** budanır: analizi ya da tempo bilgisi olmayan, "bir daha çalma" denmiş ya da son
//! `recent_exclusion_secs` içinde çalınmış şarkı seçilmez (başlangıç ve kilitli şarkı hariç); aynı
//! sanatçı ("feat.", "&", ",", "ve" ile ayrılan adlar, albüm sanatçısı, Türkçe harf farkı ve baştaki "The"
//! yok sayılarak) art arda gelmez; aynı kaydın iki dosyası (aynı sanatçı ve başlık, süre ±2 sn) sette bir kez
//! çıkar. Set en çok [`SelectionRequest::max_tracks`] (en çok [`search::MAX_TRACKS`]) şarkıdır, süreyle
//! istendiğinde de; uygun aday sayısını aşamaz. Her adımda şarkı puanına göre bir kısa liste çıkar (tam çizge kurulmaz).
//!
//! **Keşif:** `exploration` oranında adım "keşif adımı"dır (tohumla rastgele seçilir); o adımda hiç ya da
//! az dinlenmiş şarkı bonus alır ve gerekçede "keşif" yazar.

mod explain;
#[cfg(test)]
mod gtzan_tests;
pub mod score;
mod search;
#[cfg(test)]
mod tests;

use thiserror::Error;

use super::feature_card::FeatureCard;
pub use score::{is_hard_pair, pair_hardness, Hardness};

/// Şarkı, zamandan bağımsız olarak sete seçilebilir mi: analizi bitmiş, temposu var, "bir daha çalma"
/// denmemiş. (Seçici bunun üstüne son çalınanları da dışarıda bırakır; o istek saatine bağlıdır.)
pub fn can_be_chosen(card: &FeatureCard) -> bool {
    card.analyzed && card.bpm.is_some_and(|b| b.is_finite() && b > 0.0) && card.feedback != Some(-1)
}

/// Setin hedef enerji eğrisi (S-K2: kullanıcı seçer, varsayılan [`EnergyCurve::SinglePeak`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnergyCurve {
    /// Düz: hep orta enerji.
    Flat,
    /// Baştan sona yükselen.
    Rising,
    /// İki dalga: alçak, yüksek, alçak, yüksek, alçak.
    Wave,
    /// Ortada zirve.
    PeakMiddle,
    /// Yükselen tek tepe: zirve setin dörtte üçünde, sonra iniş (varsayılan).
    #[default]
    SinglePeak,
}

impl EnergyCurve {
    /// Eğrinin değeri (0..1 enerji) set konumunda (0 = baş, 1 = son).
    pub fn target(self, position: f64) -> f64 {
        score::curve_target(self, position)
    }

    /// Kullanıcıya görünen ad.
    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "düz",
            Self::Rising => "yükselen",
            Self::Wave => "dalga",
            Self::PeakMiddle => "zirve ortada",
            Self::SinglePeak => "yükselen tek tepe",
        }
    }
}

/// İstenen set uzunluğu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SetLength {
    /// Şarkı sayısı.
    Tracks(usize),
    /// Süre (saniye). Şarkı süreleri farklı olduğundan sonuç yaklaşıktır: ortalama süreyle şarkı sayısı
    /// kestirilir, sonuç hedeften çok saparsa bir kez daha denenir. Gerçek süre [`SelectedSet::total_secs`].
    Seconds(f64),
}

/// Setin belirli bir yerine sabitlenmiş şarkı (0 = ilk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    pub position: usize,
    pub path: String,
}

/// Seçim isteği.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionRequest {
    /// Başlangıç şarkısı (yolu); verilirse setin ilk şarkısıdır. Boşsa seçici açılış şarkısını seçer.
    pub start: Option<String>,
    pub length: SetLength,
    pub curve: EnergyCurve,
    /// Keşif oranı 0..1 (S-K4: varsayılan 0,15).
    pub exploration: f64,
    /// Kilitli şarkılar: yerleri değişmez, gerisi onların etrafına kurulur.
    pub locks: Vec<Lock>,
    /// Rastgelelik tohumu: aynı tohum, aynı girdi, aynı sonuç.
    pub seed: u64,
    /// Şimdi (Unix saniyesi, UTC); son çalınmaya göre cezalar buna göre hesaplanır.
    pub now: i64,
    /// Bu süre içinde çalınmış şarkı aday olmaz (saniye).
    pub recent_exclusion_secs: i64,
    /// Işın araması genişliği.
    pub beam_width: usize,
    /// Setin en çok şarkı sayısı; sayı da süre de olsa uygulanır (en çok [`search::MAX_TRACKS`]).
    /// Süre isteği bu tavana çarparsa set tavanda durur ve notta söylenir.
    pub max_tracks: usize,
    /// Şarkıların seçildiği kaynağın adı, "yetmedi" notunda ("Albüm yetmedi: …"); `None`: kütüphane.
    pub pool_name: Option<String>,
}

/// Varsayılan keşif oranı (S-K4).
pub const DEFAULT_EXPLORATION: f64 = 0.15;
/// Varsayılan ışın genişliği (araştırma §7.3).
pub const DEFAULT_BEAM_WIDTH: usize = 32;
/// Son kaç dakikada çalınmış şarkı varsayılan olarak aday olmaz.
pub const DEFAULT_RECENT_EXCLUSION_SECS: i64 = 90 * 60;

impl SelectionRequest {
    /// Varsayılanlarla istek: başlangıç yok, yükselen tek tepe, keşif %15, kilit yok.
    pub fn new(length: SetLength, seed: u64, now: i64) -> Self {
        Self {
            start: None,
            length,
            curve: EnergyCurve::default(),
            exploration: DEFAULT_EXPLORATION,
            locks: Vec::new(),
            seed,
            now,
            recent_exclusion_secs: DEFAULT_RECENT_EXCLUSION_SECS,
            beam_width: DEFAULT_BEAM_WIDTH,
            max_tracks: search::MAX_TRACKS,
            pool_name: None,
        }
    }
}

/// Bir adımın puan bileşenleri. Hepsi **ağırlıkla çarpılmış, işaretli katkıdır** (cezalar eksi);
/// `total` bileşenlerin toplamıdır.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScoreParts {
    pub tempo: f64,
    pub key: f64,
    pub energy_continuity: f64,
    /// Tını yakınlığı: tını vektörü (S3) yokken `None`.
    pub timbre: Option<f64>,
    /// Zor çift cezası (≤ 0).
    pub hard_pair: f64,
    pub preference: f64,
    pub target_fit: f64,
    /// Son çalınma cezası (≤ 0).
    pub repeat: f64,
    /// Aynı sanatçı yakınlık cezası (≤ 0).
    pub artist: f64,
    pub discovery: f64,
    /// Açılış/kapanış (sakin giriş/çıkış) bonusu.
    pub boundary: f64,
    /// Geçişi motorun hizalayamayacağı çiftin cezası (≤ 0).
    pub transition: f64,
    /// Tohumlu çeşitlilik payı (≥ 0).
    pub variety: f64,
    pub total: f64,
}

/// Setin bir adımı.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub position: usize,
    pub path: String,
    /// Neden bu şarkı (Türkçe, görünür).
    pub explanation: String,
    pub parts: ScoreParts,
    /// Önceki şarkıyla geçiş zor mu ([`is_hard_pair`]); ilk adımda hep `false`.
    pub hard_pair: bool,
    /// Önceki şarkıdan geçişi planlayıcı vuruşa hizalayamayacak (güvenli geçiş); ilk adımda `false`.
    pub safe_transition: bool,
    /// Bu adım keşif adımıydı ve şarkı keşif adayıydı.
    pub discovery: bool,
    /// Kullanıcının kilitlediği ya da başlangıç olarak verdiği adım.
    pub locked: bool,
}

/// Seçicinin çıktısı.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedSet {
    pub steps: Vec<Step>,
    /// Bilinen şarkı sürelerinin toplamı (saniye).
    pub total_secs: f64,
    /// Zor çift sayısı ([`Step::hard_pair`]).
    pub hard_pairs: usize,
    /// Güvenli (hizasız) geçişe düşecek çift sayısı ([`Step::safe_transition`]).
    pub safe_transitions: usize,
    /// Kullanıcıya gösterilecek set notları (ör. tını benzerliği yok, kütüphane yetmedi).
    pub notes: Vec<String>,
}

impl SelectedSet {
    /// Şarkı yolları, sırayla.
    pub fn paths(&self) -> Vec<&str> {
        self.steps.iter().map(|s| s.path.as_str()).collect()
    }
}

/// Seçici hataları.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SelectError {
    #[error("istenen set uzunluğu sıfır")]
    EmptyRequest,
    #[error("seçilebilecek şarkı yok (analizli, tempo bilgisi olan ve yakın zamanda çalınmamış şarkı gerekir)")]
    NoCandidates,
    #[error("şarkı kütüphanede yok: {0}")]
    UnknownTrack(String),
    #[error("kilit set dışında: {0}. sıra")]
    LockOutOfRange(usize),
    #[error("kilitler çelişiyor: aynı sıra ya da aynı şarkı iki kez")]
    ConflictingLocks,
    #[error("değiştirilecek sıra sette yok: {0}")]
    NoSuchStep(usize),
    #[error("kilitli adım değiştirilemez: {0}. sıra")]
    StepLocked(usize),
    #[error("bu sıraya başka uygun şarkı bulunamadı")]
    NoAlternative,
}

/// İsteğe göre set kurar.
pub fn select_set(
    cards: &[FeatureCard],
    request: &SelectionRequest,
) -> Result<SelectedSet, SelectError> {
    search::solve(cards, request, &[], &[], &[])
}

/// "Sıradakini değiştir": `index`. adımı başka bir şarkıyla yeniden arar. Önceki adımlar olduğu gibi
/// kalır, `index`'ten sonrası yeni şarkıya göre baştan aranır; eski şarkı o sırada bir daha seçilmez.
/// Kullanıcının kilitleri (`request.locks`) korunur; kilitli bir adım değiştirilemez.
pub fn replace_step(
    cards: &[FeatureCard],
    request: &SelectionRequest,
    current: &SelectedSet,
    index: usize,
) -> Result<SelectedSet, SelectError> {
    let step = current
        .steps
        .get(index)
        .ok_or(SelectError::NoSuchStep(index))?;
    if step.locked {
        return Err(SelectError::StepLocked(index));
    }
    let pins: Vec<Lock> = current.steps[..index]
        .iter()
        .map(|s| Lock {
            position: s.position,
            path: s.path.clone(),
        })
        .collect();
    let banned = [Lock {
        position: index,
        path: step.path.clone(),
    }];
    // Önceki set kaç adımdıysa o kadar kalır.
    let mut request = request.clone();
    request.length = SetLength::Tracks(current.steps.len());
    let kept: Vec<usize> = current.steps[..index]
        .iter()
        .filter(|s| s.discovery)
        .map(|s| s.position)
        .collect();
    let replaced = search::solve(cards, &request, &pins, &banned, &kept)?;
    // Sıra kısaldıysa uygun alternatif yok demektir: set olduğu gibi kalır, hata döner.
    if replaced.steps.len() < current.steps.len() {
        return Err(SelectError::NoAlternative);
    }
    Ok(replaced)
}
