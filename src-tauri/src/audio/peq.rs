//! Kulaklık düzeltmesi: parametrik ekolayzer.
//!
//! Kulaklıklar sesi düz vermez; ölçüm laboratuvarları her modelin frekans
//! yanıtını ölçer, AutoEq gibi araçlar da bunu bir hedef eğriye (Harman) getiren
//! parametrik filtreler hesaplar. Lyraska bu filtreleri, AutoEq'in ve Equalizer
//! APO'nun ortak metin biçiminden (`ParametricEQ.txt`) okur:
//!
//! ```text
//! Preamp: -6.2 dB
//! Filter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70
//! Filter 2: ON PK Fc 1923 Hz Gain -3.2 dB Q 1.31
//! ```
//!
//! Düzeltme, kullanıcının 10 bantlı ekolayzerinden önce ve ondan bağımsız
//! uygulanır. Filtreler 64-bit tasarlanır ([`super::biquad`]): varsayılan, Equalizer APO ve
//! AutoEq ile bire bir aynı RBJ formülleridir; istenirse analog eğriye eşlenmiş tasarım
//! (yüksek frekanslarda daha doğru) kullanılır. Ayar değişince eski ve yeni filtre takımı
//! ~30 ms boyunca çapraz geçişle karıştırılır (tıkırtı olmaz). Gerçek zamanlı yolda bellek
//! ayırma ve kilit yoktur.
//!
//! Dosya biçimi Equalizer APO'nun anlamlarıyla okunur (kaynak kodundan doğrulandı):
//! "LSC/HSC" orta frekanslı, "LS/HS" köşe frekanslı raftır (orta = köşe × 10^(|kazanç|/(80·S)));
//! raf Q yerine eğimle ("LSC 6 dB": S = 6/12) ya da hiç verilmeden (S = 0,9) yazılabilir;
//! tepe süzgecinde Q yerine bant genişliği ("BW Oct 1") olabilir; LP/HP/BP'de Q yoksa 0,707,
//! çentikte 30'dur.
//!
//! **Ön kazanç ve örnekleme hızı.** Çift doğrusal dönüşüm Nyquist'e yakın filtreleri
//! büker: aynı profilin tepesi 44,1 kHz'te 96 kHz'tekinden birkaç dB farklı olabilir.
//! Bu yüzden ön kazanç sınırı iki yerde hesaplanır: profil okunurken (hız bilinmez)
//! 44,1 ve 48 kHz'in kötüsüne göre ([`HeadphoneProfile::sanitized`]), ses yolunda ise
//! çalan hızda yeniden ([`PeqControl::design`]) — düzeltme hiçbir hızda taşırmaz ve
//! başka bir hızın tahminiyle gereksiz kısmaz. Arayüzün çizdiği eğri 48 kHz'e göredir.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::biquad::{self, Biquad, Kind, Method, Spec};
use super::Sample;

/// Bir profilde en fazla bu kadar filtre (AutoEq genellikle 10 kullanır).
pub const MAX_FILTERS: usize = 20;
/// Kabul edilen sınırlar.
const MIN_FREQ: f64 = 10.0;
const MAX_FREQ: f64 = 24_000.0;
const MAX_GAIN_DB: f64 = 30.0;
const MIN_Q: f64 = 0.05;
const MAX_Q: f64 = 30.0;
/// Equalizer APO'nun varsayılanları: Q'suz rafın eğimi, LP/HP/BP'nin ve çentiğin Q'su.
const DEFAULT_SHELF_SLOPE: f64 = 0.9;
const DEFAULT_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
const DEFAULT_NOTCH_Q: f64 = 30.0;
/// Ön kazanç sınırı: düzeltme sesi yükseltmez, yalnızca kısabilir.
const MIN_PREAMP_DB: f64 = -40.0;
/// Ayar değişince eski ve yeni filtrelerin karıştırılma süresi.
const CROSSFADE_SECONDS: f64 = 0.03;
/// Örnekleme hızı bilinmeyen yerlerde (kulaklık düzeltmesinin arayüz eğrisi, ses aygıtı açık
/// değilken parametrik ekolayzer) kullanılan temsilî hız.
pub(crate) const DISPLAY_RATE: f64 = 48_000.0;
/// [`loudness_gain_db`]'nin hızı: analog eğriye yakın, örnekleme hızından bağımsız bir önizleme.
/// Çalan sesin telafisi aygıtın hızında hesaplanır ([`ParametricSettings::loudness_db_at`]).
const ANALYSIS_RATE: f64 = 96_000.0;
/// Profil okunurken ön kazanç sınırı bu hızların en kötüsüne göre konur (en yaygın iki hız;
/// başka bir hızda çalınırken ses yolu kendi hızıyla yeniden sınırlar).
const REFERENCE_RATES: [f64; 2] = [44_100.0, 48_000.0];
/// Tepe 0 Hz'te ve 1 Hz'ten Nyquist'in hemen altına (0,49 · fs) kadar oktavda bu kadar noktayla
/// taranır; ızgaranın her yerel tepesi komşu noktalarının arasında ince aramayla kesinleştirilir.
/// 20 Hz altındaki raflar ve iki nokta arasına düşen dar (Q = 30, oktavın ~1/20'si) tepeler de
/// bulunur: dar tepenin eteği ızgarada yine yerel tepe verir (Denetim 3, DSP-01).
const PEAK_SCAN_PER_OCTAVE: f64 = 48.0;
const PEAK_SCAN_LOW_HZ: f64 = 1.0;
/// İnce aramanın adımları (altın oran: aralık her adımda 0,618 katına iner).
const PEAK_REFINE_STEPS: usize = 32;

/// Filtre türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum FilterKind {
    /// Tepe/çukur (PK).
    Peaking,
    /// Alçak raf (LSC/LS): belirtilen frekansın altını yükseltir/kısar.
    LowShelf,
    /// Yüksek raf (HSC/HS): belirtilen frekansın üstünü yükseltir/kısar.
    HighShelf,
    /// Alçak geçiren (LP/LPQ), 12 dB/oktav.
    LowPass,
    /// Yüksek geçiren (HP/HPQ), 12 dB/oktav.
    HighPass,
    /// Bant geçiren (BP), tepe kazancı 0 dB.
    BandPass,
    /// Çentik (NO).
    Notch,
    /// Tüm geçiren (AP): genliğe dokunmaz, fazı döndürür.
    AllPass,
}

impl FilterKind {
    const ALL: [Self; 8] = [
        Self::Peaking,
        Self::LowShelf,
        Self::HighShelf,
        Self::LowPass,
        Self::HighPass,
        Self::BandPass,
        Self::Notch,
        Self::AllPass,
    ];

    /// Kazanç kullanılır mı? (Tepe ve raflar.)
    pub fn has_gain(self) -> bool {
        self.shape().has_gain()
    }

    fn shape(self) -> Kind {
        match self {
            Self::Peaking => Kind::Peaking,
            Self::LowShelf => Kind::LowShelf,
            Self::HighShelf => Kind::HighShelf,
            Self::LowPass => Kind::LowPass,
            Self::HighPass => Kind::HighPass,
            Self::BandPass => Kind::BandPass,
            Self::Notch => Kind::Notch,
            Self::AllPass => Kind::AllPass,
        }
    }

    /// Kilitsiz kanalda taşınan sıra numarası.
    fn code(self) -> usize {
        Self::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }

    fn from_code(code: usize) -> Self {
        Self::ALL.get(code).copied().unwrap_or(Self::Peaking)
    }
}

/// Süzgeçlerin tasarım yöntemi (bkz. [`super::biquad`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DesignMethod {
    /// Equalizer APO ve AutoEq ile bire bir aynı (RBJ).
    #[default]
    Rbj,
    /// Analog eğriye eşlenmiş: yüksek frekanslarda tasarlanan eğriye daha yakın.
    Matched,
}

impl DesignMethod {
    fn method(self) -> Method {
        match self {
            Self::Rbj => Method::Rbj,
            Self::Matched => Method::Matched,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "HeadphoneFilter"))]
pub struct PeqFilter {
    pub kind: FilterKind,
    /// Orta frekans (raflarda orta kazanç noktası), Hz.
    pub freq_hz: f64,
    /// Kazanç (dB); kazanç kullanmayan türlerde 0.
    pub gain_db: f64,
    pub q: f64,
}

impl PeqFilter {
    fn spec(&self) -> Spec {
        Spec {
            kind: self.kind.shape(),
            freq_hz: self.freq_hz,
            gain_db: if self.kind.has_gain() {
                self.gain_db
            } else {
                0.0
            },
            q: self.q,
        }
    }
}

/// Bir kulaklığın düzeltme profili.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HeadphoneProfile {
    /// Kullanıcıya gösterilen ad (genellikle kulaklık modeli).
    pub name: String,
    /// Bozulmayı önleyen ön kazanç (dB, ≤ 0).
    pub preamp_db: f64,
    pub filters: Vec<PeqFilter>,
    /// Tasarım yöntemi; eski ayar dosyalarında ve içe aktarılan profillerde Equalizer APO ile
    /// aynı (RBJ).
    #[serde(default)]
    pub design: DesignMethod,
}

/// Kalıcı kulaklık düzeltmesi ayarı.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeadphoneSettings {
    pub enabled: bool,
    pub profile: Option<HeadphoneProfile>,
}

impl HeadphoneSettings {
    pub fn sanitized(self) -> Self {
        let profile = self.profile.map(HeadphoneProfile::sanitized);
        Self {
            enabled: self.enabled && profile.is_some(),
            profile,
        }
    }
}

/// Arayüze giden durum: ayar ve çizim için düzeltme eğrisi.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HeadphoneState {
    pub enabled: bool,
    pub profile: Option<HeadphoneProfile>,
    /// Eğrinin frekansları (Hz) ve kazançları (dB, ön kazanç dahil); profil yoksa boş.
    pub curve_hz: Vec<f64>,
    pub curve_db: Vec<f64>,
}

impl HeadphoneState {
    pub fn new(settings: HeadphoneSettings) -> Self {
        let curve_hz: Vec<f64> = match settings.profile {
            Some(_) => (0..=120)
                .map(|i| 20.0 * 1000f64.powf(f64::from(i) / 120.0))
                .collect(),
            None => Vec::new(),
        };
        let curve_db = settings
            .profile
            .as_ref()
            .map(|p| p.response_db(&curve_hz, DISPLAY_RATE))
            .unwrap_or_default();
        Self {
            enabled: settings.enabled,
            profile: settings.profile,
            curve_hz,
            curve_db,
        }
    }
}

/// Profil dosyası okunamadığında.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProfileError {
    #[error("Dosyada kulaklık düzeltmesi bulunamadı. AutoEq'ten \"ParametricEQ.txt\" (Equalizer APO biçimi) dosyasını seçin.")]
    Empty,
    #[error("{line}. satır okunamadı: \"{text}\"")]
    BadLine { line: usize, text: String },
    #[error("{line}. satırdaki \"{kind}\" filtresi desteklenmiyor (desteklenenler: PK, LS, HS, LSC, HSC, LP, HP, BP, NO, AP).")]
    UnsupportedFilter { line: usize, kind: String },
    #[error("Profilde en fazla {MAX_FILTERS} filtre olabilir.")]
    TooManyFilters,
    #[error("{line}. satırdaki ayar yalnızca bazı kanallar için (\"Channel:\" bölümü). Lyraska aynı düzeltmeyi iki kanala uygular; kanal kanal ayrı düzeltme desteklenmiyor. Dosyayı kanal ayrımı olmadan (sol ve sağ aynı) kaydedin.")]
    PerChannel { line: usize },
}

impl HeadphoneProfile {
    /// Dosya adından kulaklık adı: AutoEq dosyaları "Model ParametricEQ.txt" biçimindedir.
    pub fn name_from_file(stem: &str) -> String {
        let trimmed = stem.trim();
        for suffix in [
            " ParametricEQ",
            " ParametricEq",
            "_ParametricEQ",
            " parametric eq",
        ] {
            if let Some(name) = trimmed.strip_suffix(suffix) {
                return name.trim().to_owned();
            }
        }
        trimmed.to_owned()
    }

    /// AutoEq / Equalizer APO parametrik biçimini okur. Kapalı (OFF) filtreler atlanır.
    pub fn parse(text: &str, name: &str) -> Result<Self, ProfileError> {
        let parsed = parse_apo(text, false)?;
        if parsed.filters.is_empty() {
            return Err(ProfileError::Empty);
        }
        Ok(Self {
            name: name.trim().to_owned(),
            preamp_db: parsed.preamp_db,
            filters: parsed.filters.into_iter().map(|(f, _)| f).collect(),
            design: DesignMethod::Rbj,
        }
        .sanitized())
    }

    /// Metin [`Self::parse`] ile okunabilir mi? Yalnızca ayrıştırır (tepe hesabı yok): binlerce
    /// profilli kulaklık paketi açılırken hızlı denetim için.
    pub fn check(text: &str) -> Result<(), ProfileError> {
        if parse_apo(text, false)?.filters.is_empty() {
            return Err(ProfileError::Empty);
        }
        Ok(())
    }

    /// Değerleri güvenli aralığa çeker. Ön kazanç, filtrelerin en yüksek
    /// yükseltmesinden az olamaz: düzeltme sesi taşırmasın. Tepe `REFERENCE_RATES`'in
    /// en kötüsüne göre bulunur; çalma hızındaki asıl sınır ses yolunda konur.
    pub fn sanitized(mut self) -> Self {
        self.filters.truncate(MAX_FILTERS);
        for f in &mut self.filters {
            f.freq_hz = finite_or(f.freq_hz, 1000.0).clamp(MIN_FREQ, MAX_FREQ);
            f.gain_db = if f.kind.has_gain() {
                finite_or(f.gain_db, 0.0).clamp(-MAX_GAIN_DB, MAX_GAIN_DB)
            } else {
                0.0
            };
            f.q = finite_or(f.q, 1.0).clamp(MIN_Q, MAX_Q);
        }
        let peak = reference_peak_db(&self.filters, self.design);
        self.preamp_db = finite_or(self.preamp_db, 0.0)
            .min(-peak.max(0.0))
            .clamp(MIN_PREAMP_DB, 0.0);
        self
    }

    /// Verilen frekanslarda toplam düzeltme eğrisi (dB, ön kazanç dahil).
    pub fn response_db(&self, freqs_hz: &[f64], sample_rate: f64) -> Vec<f64> {
        let coefs: Vec<Biquad> = self
            .filters
            .iter()
            .map(|f| design(f, sample_rate, self.design))
            .collect();
        freqs_hz
            .iter()
            .map(|&hz| {
                let w = 2.0 * PI * hz / sample_rate;
                self.preamp_db + coefs.iter().map(|c| c.response_db(w)).sum::<f64>()
            })
            .collect()
    }
}

/// [`parse_apo`]'nun sonucu. Süzgeç çiftinin ikincisi: açık mı (`ON`)?
struct ParsedApo {
    preamp_db: f64,
    filters: Vec<(PeqFilter, bool)>,
    /// Lyraska'nın yazdığı `# Lyraska: kapalı` işareti (ana anahtar kapalıydı).
    master_off: bool,
    /// Lyraska'nın yazdığı `# Lyraska tasarım: ...` işareti; yoksa APO ile aynı (RBJ).
    design: DesignMethod,
    /// `# Lyraska bantlar: 1 2 4`: ana anahtar kapalıyken açık olan bantlar (1'den başlar). Yoksa
    /// bant durumu satırların ON/OFF alanından alınır.
    open_bands: Option<Vec<usize>>,
}

/// Equalizer APO metnini okur. `keep_off` kapalıysa `OFF` filtreler atlanır, açıksa kapalı
/// işaretli olarak tutulur (parametrik ekolayzerin gidiş-dönüşü için).
fn parse_apo(text: &str, keep_off: bool) -> Result<ParsedApo, ProfileError> {
    let mut preamp_db = 0.0;
    let mut filters: Vec<(PeqFilter, bool)> = Vec::new();
    // Equalizer APO'nun "Channel:" bölümü: sonraki satırlar yalnızca seçilen kanallara uygulanır.
    // Lyraska bir düzeltmeyi bütün kanallara uygular; sol ve sağı birlikte kapsamayan bölümdeki
    // filtre ya da ön kazanç anlaşılır hatayla reddedilir (toplanırsa iki kat uygulanırdı).
    let mut both_channels = true;
    let mut master_off = false;
    let mut design = DesignMethod::Rbj;
    let mut open_bands = None;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim().trim_start_matches('\u{feff}');
        if let Some(comment) = trimmed.strip_prefix('#') {
            // Lyraska'nın kendi yazdığı işaretler: ana anahtar ve tasarım yöntemi.
            let comment = comment.trim().to_lowercase();
            if let Some(list) = comment.strip_prefix("lyraska bantlar:") {
                open_bands = Some(
                    list.split_whitespace()
                        .filter_map(|w| w.parse().ok())
                        .collect(),
                );
                continue;
            }
            match comment.as_str() {
                "lyraska: kapalı" => master_off = true,
                "lyraska tasarım: matched" => design = DesignMethod::Matched,
                "lyraska tasarım: rbj" => design = DesignMethod::Rbj,
                _ => {}
            }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("channel:") {
            both_channels = covers_left_and_right(rest);
            continue;
        }
        let is_filter = lower.starts_with("filter") && lower.contains(':');
        if (is_filter || lower.starts_with("preamp:")) && !both_channels {
            return Err(ProfileError::PerChannel { line });
        }
        if let Some(rest) = lower.strip_prefix("preamp:") {
            // Her "Preamp:" zincire bir kazanç daha ekler: satırlar toplanır.
            preamp_db += parse_number(rest.trim().trim_end_matches("db").trim())
                .ok_or_else(|| bad(line, trimmed))?;
            continue;
        }
        if !lower.starts_with("filter") {
            // Equalizer APO'nun başka komutları (Device:, Include: vb.) yok sayılır.
            continue;
        }
        let Some((_, body)) = trimmed.split_once(':') else {
            // "Filter" ile başlayan ama komut olmayan satır (REW'in ilk satırı "Filter Settings
            // file"): yok sayılır.
            continue;
        };
        let words: Vec<&str> = body.split_whitespace().collect();
        let Some((&state, rest)) = words.split_first() else {
            return Err(bad(line, trimmed));
        };
        let on = state.eq_ignore_ascii_case("on");
        if !on && !state.eq_ignore_ascii_case("off") {
            return Err(bad(line, trimmed));
        }
        if !on && !keep_off {
            continue;
        }
        let Some((&kind_word, params)) = rest.split_first() else {
            if on {
                return Err(bad(line, trimmed));
            }
            // Parametresiz "Filter n: OFF": kapalı satırın okunamaması dosyayı bozmaz.
            continue;
        };
        if kind_word.eq_ignore_ascii_case("none") {
            // REW kullanılmayan filtre yuvalarını "None" türüyle yazar.
            continue;
        }
        let filter = match parse_filter(kind_word, params) {
            Ok(filter) => filter,
            // Kapalı satır ayrıştırılamıyorsa (desteklenmeyen tür, bozuk sayı) atlanır.
            Err(_) if !on => continue,
            Err(FilterError::Unsupported) => {
                return Err(ProfileError::UnsupportedFilter {
                    line,
                    kind: kind_word.to_owned(),
                });
            }
            Err(FilterError::Bad) => return Err(bad(line, trimmed)),
        };
        if !keep_off {
            filters.push((filter, on));
            if filters.len() > MAX_FILTERS {
                return Err(ProfileError::TooManyFilters);
            }
            continue;
        }
        // Üst sınır yalnızca saklanabilecek bantlara uygulanır: kapalı satırlar taşarsa atılır, açık
        // satır için yer gerekirse son kapalı satır atılır; yer yoksa hata.
        if filters.len() >= MAX_FILTERS {
            if !on {
                continue;
            }
            let Some(last_off) = filters.iter().rposition(|(_, open)| !open) else {
                return Err(ProfileError::TooManyFilters);
            };
            filters.remove(last_off);
        }
        filters.push((filter, on));
    }
    Ok(ParsedApo {
        preamp_db,
        filters,
        master_off,
        design,
        open_bands,
    })
}

/// "Channel:" satırının seçimi sol ve sağı birlikte kapsıyor mu ("all", "L R", "1 2"; büyük/küçük harf
/// fark etmez). Başka kanallar (C, SUB…) eklenebilir: Lyraska onları da aynı düzeltmeyle çalar.
fn covers_left_and_right(selection: &str) -> bool {
    let words: Vec<&str> = selection.split_whitespace().collect();
    let has = |names: &[&str]| words.iter().any(|w| names.contains(w));
    has(&["all"]) || (has(&["l", "1"]) && has(&["r", "2"]))
}

fn bad(line: usize, text: &str) -> ProfileError {
    ProfileError::BadLine {
        line,
        text: text.chars().take(80).collect(),
    }
}

/// Sayı okur; Türkçe ondalık virgülünü de kabul eder.
fn parse_number(word: &str) -> Option<f64> {
    word.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
}

fn finite_or(x: f64, fallback: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        fallback
    }
}

/// Filtrelerin `REFERENCE_RATES`'teki toplam yanıtının en yükseği (dB): örnekleme hızı
/// bilinmeyen yerlerde (profil okuma, korumaya bildirilen yükseltme, dışa aktarma).
fn reference_peak_db(filters: &[PeqFilter], method: DesignMethod) -> f64 {
    REFERENCE_RATES
        .iter()
        .map(|&rate| response_peak_db(filters, method, rate))
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Filtrelerin `sample_rate`'teki toplam yanıtının en yüksek değeri (dB).
fn response_peak_db(filters: &[PeqFilter], method: DesignMethod, sample_rate: f64) -> f64 {
    let mut coefs = [Biquad::IDENTITY; MAX_FILTERS];
    for (coef, f) in coefs.iter_mut().zip(filters) {
        *coef = design(f, sample_rate, method);
    }
    coefs_peak_db(&coefs[..filters.len().min(MAX_FILTERS)], sample_rate)
}

/// Katsayıları hazır filtrelerin toplam yanıtının en yüksek değeri (dB); 0 Hz'ten 0,49 · fs'e
/// kadar (Nyquist'e yakın raflar en yüksek değerine orada ulaşır, bkz. [`PEAK_SCAN_LOW_HZ`]).
/// Bellek ayırmaz: ses iş parçacığında da çağrılır.
fn coefs_peak_db(coefs: &[Biquad], sample_rate: f64) -> f64 {
    // Güç kazancı, frekansın 2 tabanında logaritmasına göre.
    let power = |octave: f64| {
        let phi = super::biquad::phi(2.0 * PI * octave.exp2() / sample_rate);
        coefs.iter().map(|c| c.power_gain(phi)).product::<f64>()
    };
    let low = PEAK_SCAN_LOW_HZ.log2();
    let high = (sample_rate * 0.49).max(PEAK_SCAN_LOW_HZ).log2();
    let points = ((high - low) * PEAK_SCAN_PER_OCTAVE).ceil().max(1.0) as usize;
    let at = |i: usize| low + (high - low) * i as f64 / points as f64;
    // 0 Hz: alçak raf en yüksek değerine orada ulaşır.
    let dc = super::biquad::phi(0.0);
    let mut best = coefs.iter().map(|c| c.power_gain(dc)).product::<f64>();
    // Izgara: her yerel tepe komşu noktalarının arasında kesinleştirilir (düz bölgede arama yok).
    let (mut before, mut here) = (power(at(0)), power(at(1)));
    best = best.max(before).max(here);
    for i in 1..points {
        let after = power(at(i + 1));
        best = best.max(after);
        if here > before && here >= after {
            best = best.max(refine_peak(&power, at(i - 1), at(i + 1)));
        }
        (before, here) = (here, after);
    }
    best.max(1e-300).log10() * 10.0
}

/// `[from, to]` aralığında `power`'ın en yükseği (altın oran araması; aralıkta tek tepe varsayılır).
fn refine_peak(power: &impl Fn(f64) -> f64, from: f64, to: f64) -> f64 {
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (from, to);
    let (mut c, mut d) = (b - ratio * (b - a), a + ratio * (b - a));
    let (mut at_c, mut at_d) = (power(c), power(d));
    let mut best = at_c.max(at_d);
    for _ in 0..PEAK_REFINE_STEPS {
        if at_c > at_d {
            (b, d, at_d) = (d, c, at_c);
            c = b - ratio * (b - a);
            at_c = power(c);
            best = best.max(at_c);
        } else {
            (a, c, at_c) = (c, d, at_d);
            d = a + ratio * (b - a);
            at_d = power(d);
            best = best.max(at_d);
        }
    }
    best
}

/// Profildeki bir filtrenin katsayıları.
fn design(filter: &PeqFilter, sample_rate: f64, method: DesignMethod) -> Biquad {
    Biquad::design(&filter.spec(), sample_rate, method.method())
}

/// Bir filtre satırı okunamadığında.
enum FilterError {
    Unsupported,
    Bad,
}

/// Bant genişliğinden (oktav) Q: Q = 1 / (2·sinh(ln2/2 · BW)). (Equalizer APO bant genişliğini
/// sayısal alanda, örnekleme hızına bağlı tanımlar; fark yalnızca çok yüksek frekanslarda.)
fn q_from_bandwidth(octaves: f64) -> f64 {
    1.0 / (2.0 * (std::f64::consts::LN_2 / 2.0 * octaves).sinh())
}

/// Raf eğiminden (S) Q: 1/Q² = (A + 1/A)·(1/S − 1) + 2 (RBJ).
fn shelf_q_from_slope(slope: f64, a: f64) -> Option<f64> {
    let inverse_square = (a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0;
    (inverse_square > 1e-6 && inverse_square.is_finite()).then(|| 1.0 / inverse_square.sqrt())
}

/// Raf Q'sundan eğim (S): Equalizer APO'nun köşe frekansı dönüşümü için.
fn shelf_slope_from_q(q: f64, a: f64) -> f64 {
    1.0 / ((1.0 / (q * q) - 2.0) / (a + 1.0 / a) + 1.0)
}

/// "ON" sözcüğünden sonrası: tür, isteğe bağlı eğim ("6 dB", "6dB") ve parametreler.
fn parse_filter(kind_word: &str, params: &[&str]) -> Result<PeqFilter, FilterError> {
    let (kind, corner) = match kind_word.to_ascii_uppercase().as_str() {
        "PK" | "PEQ" | "MODAL" => (FilterKind::Peaking, false),
        "LS" => (FilterKind::LowShelf, true),
        "LSC" => (FilterKind::LowShelf, false),
        "HS" => (FilterKind::HighShelf, true),
        "HSC" => (FilterKind::HighShelf, false),
        "LP" | "LPQ" => (FilterKind::LowPass, false),
        "HP" | "HPQ" => (FilterKind::HighPass, false),
        "BP" => (FilterKind::BandPass, false),
        "NO" => (FilterKind::Notch, false),
        "AP" => (FilterKind::AllPass, false),
        _ => return Err(FilterError::Unsupported),
    };
    // Raf eğimi türün hemen ardından gelir: "LSC 10.8 dB …", "LS 6dB …".
    let mut params = params;
    let mut slope_db = None;
    if let Some(first) = params.first() {
        let lower = first.to_ascii_lowercase();
        if let Some(number) = lower.strip_suffix("db").and_then(parse_number) {
            slope_db = Some(number);
            params = params.get(1..).unwrap_or_default();
        } else if let (Some(number), Some(unit)) = (parse_number(first), params.get(1)) {
            if unit.eq_ignore_ascii_case("db") {
                slope_db = Some(number);
                params = params.get(2..).unwrap_or_default();
            }
        }
    }
    let after = |key: &str| {
        params
            .iter()
            .position(|w| w.eq_ignore_ascii_case(key))
            .map(|i| i + 1)
    };
    let number_at = |i: usize| params.get(i).and_then(|w| parse_number(w));
    let value = |key: &str| after(key).and_then(number_at);
    // "BW Oct 0.167" (APO) ya da "BW 0.167".
    let bandwidth = after("bw").and_then(|i| match params.get(i) {
        Some(w) if w.eq_ignore_ascii_case("oct") => number_at(i + 1),
        _ => number_at(i),
    });
    let freq_hz = value("fc").ok_or(FilterError::Bad)?;
    let gain_db = if kind.has_gain() {
        value("gain").ok_or(FilterError::Bad)?
    } else {
        0.0
    };
    let given_q = value("q");
    let mut filter = PeqFilter {
        kind,
        freq_hz,
        gain_db,
        q: DEFAULT_Q,
    };
    match kind {
        FilterKind::Peaking | FilterKind::AllPass => {
            filter.q = given_q
                .or(bandwidth.map(q_from_bandwidth))
                .ok_or(FilterError::Bad)?;
        }
        FilterKind::LowPass | FilterKind::HighPass | FilterKind::BandPass => {
            filter.q = given_q
                .or(bandwidth.map(q_from_bandwidth))
                .unwrap_or(DEFAULT_Q);
        }
        FilterKind::Notch => {
            filter.q = given_q
                .or(bandwidth.map(q_from_bandwidth))
                .unwrap_or(DEFAULT_NOTCH_Q);
        }
        FilterKind::LowShelf | FilterKind::HighShelf => {
            let a = 10f64.powf(gain_db / 40.0);
            let slope = match (given_q, slope_db) {
                (Some(q), _) => shelf_slope_from_q(q, a),
                (None, Some(db)) => db / 12.0,
                (None, None) => DEFAULT_SHELF_SLOPE,
            };
            filter.q = match given_q {
                Some(q) => q,
                None => shelf_q_from_slope(slope, a).ok_or(FilterError::Bad)?,
            };
            if corner {
                // Köşe frekansından orta frekansa (Equalizer APO, DCX2496 uyumu).
                let slope = if slope.is_finite() && slope > 0.0 {
                    slope
                } else {
                    DEFAULT_SHELF_SLOPE
                };
                let factor = 10f64.powf(gain_db.abs() / 80.0 / slope);
                filter.freq_hz = if kind == FilterKind::LowShelf {
                    freq_hz * factor
                } else {
                    freq_hz / factor
                };
            }
        }
    }
    Ok(filter)
}

/// Elle parametrik ekolayzerin sınırları.
pub const MAX_BANDS: usize = MAX_FILTERS;
pub const PARAMETRIC_MAX_GAIN_DB: f64 = 24.0;
pub const PARAMETRIC_MIN_Q: f64 = 0.1;
/// Eğrilerin çizildiği nokta sayısı (20 Hz – 20 kHz, logaritmik).
const CURVE_POINTS: usize = 241;

/// Elle parametrik ekolayzerin bir bandı.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ParametricBand {
    pub kind: FilterKind,
    pub freq_hz: f64,
    /// Kazanç (dB); kazanç kullanmayan türlerde yok sayılır.
    pub gain_db: f64,
    pub q: f64,
    /// Kapalı bant sese dokunmaz (ayarı durur).
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

impl ParametricBand {
    fn filter(&self) -> PeqFilter {
        PeqFilter {
            kind: self.kind,
            freq_hz: self.freq_hz,
            gain_db: self.gain_db,
            q: self.q,
        }
    }

    /// Sese dokunuyor mu? (Açık ve kazanç kullanan türde kazancı 0 değil.)
    fn is_effective(&self) -> bool {
        self.enabled && (!self.kind.has_gain() || self.gain_db.abs() >= 0.005)
    }
}

/// Kalıcı elle parametrik ekolayzer ayarı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ParametricSettings {
    pub enabled: bool,
    pub bands: Vec<ParametricBand>,
    /// Varsayılan: analog eğriye eşlenmiş (çizilen eğri duyulan eğridir).
    pub design: DesignMethod,
}

impl Default for ParametricSettings {
    /// Düz beş bant: alçak raf, üç tepe, yüksek raf (hemen sürüklenebilsin diye).
    fn default() -> Self {
        let band = |kind, freq_hz, q| ParametricBand {
            kind,
            freq_hz,
            gain_db: 0.0,
            q,
            enabled: true,
        };
        let shelf_q = std::f64::consts::FRAC_1_SQRT_2;
        Self {
            enabled: true,
            bands: vec![
                band(FilterKind::LowShelf, 105.0, shelf_q),
                band(FilterKind::Peaking, 250.0, 1.0),
                band(FilterKind::Peaking, 1000.0, 1.0),
                band(FilterKind::Peaking, 4000.0, 1.0),
                band(FilterKind::HighShelf, 10_000.0, shelf_q),
            ],
            design: DesignMethod::Matched,
        }
    }
}

impl ParametricSettings {
    pub fn sanitized(mut self) -> Self {
        self.bands.truncate(MAX_BANDS);
        for b in &mut self.bands {
            b.freq_hz = finite_or(b.freq_hz, 1000.0).clamp(MIN_FREQ, MAX_FREQ);
            b.gain_db = if b.kind.has_gain() {
                finite_or(b.gain_db, 0.0).clamp(-PARAMETRIC_MAX_GAIN_DB, PARAMETRIC_MAX_GAIN_DB)
            } else {
                0.0
            };
            b.q = finite_or(b.q, 1.0).clamp(PARAMETRIC_MIN_Q, MAX_Q);
        }
        self
    }

    /// Sese dokunan bantların filtreleri.
    pub fn filters(&self) -> Vec<PeqFilter> {
        self.bands
            .iter()
            .filter(|b| b.is_effective())
            .map(ParametricBand::filter)
            .collect()
    }

    /// Ses şu an değişiyor mu?
    pub fn is_active(&self) -> bool {
        self.enabled && self.bands.iter().any(ParametricBand::is_effective)
    }

    /// Ses yoluna giden filtreler (kapalıysa hiçbiri).
    fn active_filters(&self) -> Vec<PeqFilter> {
        if self.enabled {
            self.filters()
        } else {
            Vec::new()
        }
    }

    /// En büyük yükseltme (dB, ≥ 0): taşma koruması bunu karşılar.
    pub fn boost_db(&self) -> f64 {
        reference_peak_db(&self.active_filters(), self.design).max(0.0)
    }

    /// [`Self::boost_db`], `sample_rate`'te çalarken: ses yolu süzgeçleri aygıtın hızında tasarlar,
    /// tepe hıza bağlıdır (Denetim 3, DSP-02; D1-06: 44,1 kHz'te etkisiz kalan bant için ses
    /// kısılmaz).
    pub fn boost_db_at(&self, sample_rate: f64) -> f64 {
        response_peak_db(&self.active_filters(), self.design, sample_rate).max(0.0)
    }

    /// Müziğe benzer seste ses yüksekliği farkı (dB; bkz. [`loudness_gain_db`]).
    pub fn loudness_db(&self) -> f64 {
        loudness_gain_db(&self.active_filters(), self.design)
    }

    /// [`Self::loudness_db`], `sample_rate`'te çalarken (karşılaştırmanın telafisi).
    pub fn loudness_db_at(&self, sample_rate: f64) -> f64 {
        loudness_gain_db_at(&self.active_filters(), self.design, sample_rate)
    }

    /// Verilen frekanslarda toplam eğri (dB), verilen örnekleme hızında (görseller için).
    pub fn response_db(&self, freqs_hz: &[f64], sample_rate: f64) -> Vec<f64> {
        let coefs: Vec<Biquad> = self
            .active_filters()
            .iter()
            .map(|f| design(f, sample_rate, self.design))
            .collect();
        freqs_hz
            .iter()
            .map(|&hz| {
                let w = 2.0 * PI * hz / sample_rate;
                coefs.iter().map(|c| c.response_db(w)).sum::<f64>()
            })
            .collect()
    }

    /// Lyraska'nın kendi yazdığı (ya da başka programın) Equalizer APO dosyasından: kapalı (`OFF`)
    /// filtreler kapalı bant olarak korunur; `# Lyraska: kapalı` ana anahtarı, `# Lyraska tasarım:`
    /// tasarım yöntemini geri verir. Hiç filtre satırı yoksa [`ProfileError::Empty`].
    pub fn from_apo(text: &str) -> Result<Self, ProfileError> {
        let parsed = parse_apo(text, true)?;
        if parsed.filters.is_empty() {
            return Err(ProfileError::Empty);
        }
        Ok(Self {
            enabled: !parsed.master_off,
            bands: parsed
                .filters
                .iter()
                .take(MAX_BANDS)
                .enumerate()
                .map(|(i, (f, on))| ParametricBand {
                    kind: f.kind,
                    freq_hz: f.freq_hz,
                    gain_db: f.gain_db,
                    q: f.q,
                    enabled: match &parsed.open_bands {
                        Some(open) => open.contains(&(i + 1)),
                        None => *on,
                    },
                })
                .collect(),
            design: parsed.design,
        }
        .sanitized())
    }

    /// Bir Equalizer APO dosyasından (AutoEq, REW, Equalizer APO): bütün filtreler bant olur;
    /// tasarım APO ile aynı (RBJ), ön kazanç yok sayılır (taşma koruması kendisi hesaplar).
    pub fn from_profile(profile: &HeadphoneProfile) -> Self {
        Self {
            enabled: true,
            bands: profile
                .filters
                .iter()
                .take(MAX_BANDS)
                .map(|f| ParametricBand {
                    kind: f.kind,
                    freq_hz: f.freq_hz,
                    gain_db: f.gain_db,
                    q: f.q,
                    enabled: true,
                })
                .collect(),
            design: DesignMethod::Rbj,
        }
        .sanitized()
    }

    /// Equalizer APO biçiminde metin (Equalizer APO, Peace, Wavelet ve REW okur). Ön kazanç en
    /// büyük yükseltme kadar düşürülür: başka programda da ses taşmasın.
    ///
    /// Biçim: Lyraska'nın kendi `#` işaretleri (`# Lyraska: kapalı` ana anahtar,
    /// `# Lyraska tasarım: matched`, `# Lyraska bantlar: 1 2 4`), `Preamp:` ve bant başına bir
    /// `Filter n: ON|OFF ...` satırı. Ana anahtar kapalıysa APO'da da kapalı kalsın diye her satır
    /// `OFF` yazılır ve bantların gerçek durumu `# Lyraska bantlar:` ile (açık olanlar) saklanır;
    /// [`Self::from_apo`] işaret varsa durumu ondan okur. APO `#` satırlarını yok sayar.
    pub fn to_apo(&self) -> String {
        let boost = reference_peak_db(&self.filters(), self.design).max(0.0);
        let mut text = String::from("# Lyraska parametrik ekolayzer (Equalizer APO biçimi)\n");
        if !self.enabled {
            // Ana anahtar süzgeçlerin ON/OFF alanına karıştırılmaz: bantlar kendi durumunu korur.
            text.push_str("# Lyraska: kapalı\n");
            let open: Vec<String> = (1..)
                .zip(&self.bands)
                .filter(|(_, b)| b.enabled)
                .map(|(i, _)| i.to_string())
                .collect();
            text.push_str(&format!("# Lyraska bantlar: {}\n", open.join(" ")));
        }
        if self.design == DesignMethod::Matched {
            text.push_str("# Lyraska tasarım: matched\n");
            text.push_str(
                "# Lyraska'da analog eğriye eşlenmiş tasarım: Equalizer APO'da 10 kHz üstü biraz farklı duyulabilir\n",
            );
        }
        text.push_str(&format!("Preamp: {:.2} dB\n", -boost));
        for (i, b) in self.bands.iter().enumerate() {
            let state = if self.enabled && b.enabled {
                "ON"
            } else {
                "OFF"
            };
            let (fc, g, q) = (b.freq_hz, b.gain_db, b.q);
            let body = match b.kind {
                FilterKind::Peaking => format!("PK Fc {fc:.2} Hz Gain {g:.2} dB Q {q:.4}"),
                FilterKind::LowShelf => format!("LSC Fc {fc:.2} Hz Gain {g:.2} dB Q {q:.4}"),
                FilterKind::HighShelf => format!("HSC Fc {fc:.2} Hz Gain {g:.2} dB Q {q:.4}"),
                FilterKind::LowPass => format!("LPQ Fc {fc:.2} Hz Q {q:.4}"),
                FilterKind::HighPass => format!("HPQ Fc {fc:.2} Hz Q {q:.4}"),
                FilterKind::BandPass => format!("BP Fc {fc:.2} Hz Q {q:.4}"),
                FilterKind::Notch => format!("NO Fc {fc:.2} Hz Q {q:.4}"),
                FilterKind::AllPass => format!("AP Fc {fc:.2} Hz Q {q:.4}"),
            };
            text.push_str(&format!("Filter {}: {state} {body}\n", i + 1));
        }
        text
    }
}

/// Arayüze giden durum: ayar, eğriler, taşma koruması ve karşılaştırma bilgisi.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ParametricState {
    pub settings: ParametricSettings,
    /// Karşılaştırma (A/B) açık mı (ses ekolayzersiz ama eşit yükseklikte çalıyor).
    pub comparing: bool,
    /// Eğri frekansları (Hz); toplam eğri ve bant bant eğriler (dB).
    pub curve_hz: Vec<f64>,
    pub curve_db: Vec<f64>,
    pub band_curves_db: Vec<Vec<f64>>,
    /// En büyük yükseltme (dB, ≥ 0): şarkının boşluğu yetmezse ses bu kadar kısılır.
    pub boost_db: f64,
    /// Müziğe benzer seste (pembe gürültü, K ağırlıklı) ses yüksekliği farkı (dB); karşılaştırma
    /// bu kadar telafi edilir.
    pub loudness_db: f64,
    pub max_bands: usize,
    pub max_gain_db: f64,
    pub min_q: f64,
    pub max_q: f64,
}

impl ParametricState {
    /// Ses aygıtı açık değilken: [`DISPLAY_RATE`]'te.
    pub fn new(settings: ParametricSettings, comparing: bool) -> Self {
        Self::at_rate(settings, comparing, DISPLAY_RATE)
    }

    /// Eğriler, korumaya bildirilen yükseltme ve karşılaştırma telafisi `sample_rate`'te (çalan
    /// aygıtın hızı): çizilen eğri duyulan eğridir (Denetim 3, DSP-02 / D1-04 / ARY-03).
    pub fn at_rate(settings: ParametricSettings, comparing: bool, sample_rate: f64) -> Self {
        let settings = settings.sanitized();
        let curve_hz: Vec<f64> = (0..CURVE_POINTS)
            .map(|i| 20.0 * 1000f64.powf(i as f64 / (CURVE_POINTS - 1) as f64))
            .collect();
        let band_curves_db = settings
            .bands
            .iter()
            .map(|b| response_curve(&[b.filter()], settings.design, &curve_hz, sample_rate))
            .collect();
        let filters = settings.active_filters();
        let curve_db = response_curve(&filters, settings.design, &curve_hz, sample_rate);
        Self {
            boost_db: settings.boost_db_at(sample_rate),
            loudness_db: settings.loudness_db_at(sample_rate),
            comparing: comparing && settings.is_active(),
            settings,
            curve_hz,
            curve_db,
            band_curves_db,
            max_bands: MAX_BANDS,
            max_gain_db: PARAMETRIC_MAX_GAIN_DB,
            min_q: PARAMETRIC_MIN_Q,
            max_q: MAX_Q,
        }
    }
}

/// Verilen frekanslarda filtrelerin `sample_rate`'teki toplam eğrisi (dB).
fn response_curve(
    filters: &[PeqFilter],
    method: DesignMethod,
    freqs_hz: &[f64],
    sample_rate: f64,
) -> Vec<f64> {
    let coefs: Vec<Biquad> = filters
        .iter()
        .map(|f| design(f, sample_rate, method))
        .collect();
    freqs_hz
        .iter()
        .map(|&hz| {
            let w = 2.0 * PI * hz / sample_rate;
            coefs.iter().map(|c| c.response_db(w)).sum::<f64>()
        })
        .collect()
}

/// Filtrelerin müziğe benzer bir seste (pembe gürültü: oktav başına eşit güç) ses yüksekliğini
/// ne kadar değiştirdiği (dB), ITU-R BS.1770'in K ağırlığıyla (insan kulağının duyarlılığına
/// yakın; EBU R128 ölçümünün kendisi). Karşılaştırma (A/B) bu kadar telafi edilir: ekolayzerli ve
/// ekolayzersiz ses eşit yükseklikte dinlenir, "yüksek olan daha iyi gelir" yanılgısı olmaz.
pub fn loudness_gain_db(filters: &[PeqFilter], method: DesignMethod) -> f64 {
    loudness_gain_db_at(filters, method, ANALYSIS_RATE)
}

/// [`loudness_gain_db`], süzgeçler `sample_rate`'te tasarlanmış olarak.
pub fn loudness_gain_db_at(filters: &[PeqFilter], method: DesignMethod, sample_rate: f64) -> f64 {
    if filters.is_empty() {
        return 0.0;
    }
    // K ağırlığı: BS.1770'in iki aşaması (raf ve yüksek geçiren), analog karşılıkları.
    let shelf = Spec {
        kind: Kind::HighShelf,
        freq_hz: 1_681.974_450_955_533,
        gain_db: 3.999_843_853_973_347,
        q: 0.707_175_236_955_419_6,
    };
    let highpass = Spec {
        kind: Kind::HighPass,
        freq_hz: 38.135_470_876_024_44,
        gain_db: 0.0,
        q: 0.500_327_037_323_877_3,
    };
    let coefs: Vec<Biquad> = filters
        .iter()
        .map(|f| design(f, sample_rate, method))
        .collect();
    let (mut weighted, mut total) = (0.0, 0.0);
    for i in 0..CURVE_POINTS {
        let hz = 20.0 * 1000f64.powf(i as f64 / (CURVE_POINTS - 1) as f64);
        let k = shelf.analog(hz).norm_sqr() * highpass.analog(hz).norm_sqr();
        let w = 2.0 * PI * hz / sample_rate;
        let gain = 10f64.powf(coefs.iter().map(|c| c.response_db(w)).sum::<f64>() / 10.0);
        weighted += k * gain;
        total += k;
    }
    10.0 * (weighted / total).log10()
}

/// Arayüzden ses iş parçacığına profil taşıyan kilitsiz kanal (bkz. `EqControl`).
#[derive(Debug)]
pub struct PeqControl {
    version: AtomicU64,
    enabled: AtomicBool,
    count: AtomicUsize,
    preamp_db: AtomicU64,
    /// Eşlenmiş tasarım mı (değilse RBJ)?
    matched: AtomicBool,
    /// Filtrelerin en büyük yükseltmesi (dB, ≥ 0): ön kazançla karşılanmıyorsa taşma koruması
    /// ([`super::normalize::Leveler`]) bunu bilir.
    boost_db: AtomicU64,
    /// Karşılaştırma (A/B): filtreler atlanır, ses `compare_gain_db` kadar değişir (eşit ses
    /// yüksekliğinde dinlensin diye).
    compare: AtomicBool,
    compare_gain_db: AtomicU64,
    /// Her filtre için tür, frekans, kazanç, Q.
    filters: [[AtomicU64; 4]; MAX_FILTERS],
}

impl Default for PeqControl {
    fn default() -> Self {
        Self {
            version: AtomicU64::new(0),
            enabled: AtomicBool::new(false),
            count: AtomicUsize::new(0),
            preamp_db: AtomicU64::new(0f64.to_bits()),
            matched: AtomicBool::new(false),
            boost_db: AtomicU64::new(0f64.to_bits()),
            compare: AtomicBool::new(false),
            compare_gain_db: AtomicU64::new(0f64.to_bits()),
            filters: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
        }
    }
}

impl PeqControl {
    /// Profili ve açık/kapalı durumunu uygular. Profil yoksa düzeltme kapalıdır.
    pub fn set(&self, profile: Option<&HeadphoneProfile>, enabled: bool) {
        match profile {
            Some(p) => self.set_filters(&p.filters, p.preamp_db, 0.0, p.design, enabled),
            None => self.set_filters(&[], 0.0, 0.0, DesignMethod::Rbj, false),
        }
    }

    /// Filtreleri, ön kazancı, taşma korumasına bildirilen yükseltmeyi ve yöntemi uygular.
    pub fn set_filters(
        &self,
        filters: &[PeqFilter],
        preamp_db: f64,
        boost_db: f64,
        design: DesignMethod,
        enabled: bool,
    ) {
        let filters = &filters[..filters.len().min(MAX_FILTERS)];
        for (slot, f) in self.filters.iter().zip(filters) {
            let kind = f.kind.code() as f64;
            for (cell, value) in slot.iter().zip([kind, f.freq_hz, f.gain_db, f.q]) {
                cell.store(value.to_bits(), Ordering::Relaxed);
            }
        }
        self.count.store(filters.len(), Ordering::Relaxed);
        self.matched
            .store(design == DesignMethod::Matched, Ordering::Relaxed);
        self.preamp_db.store(preamp_db.to_bits(), Ordering::Relaxed);
        let enabled = enabled && !filters.is_empty();
        self.boost_db.store(
            if enabled { boost_db.max(0.0) } else { 0.0 }.to_bits(),
            Ordering::Relaxed,
        );
        self.enabled.store(enabled, Ordering::Relaxed);
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Karşılaştırma (A/B) açık mı; açıksa ses `gain_db` kadar değişir.
    pub fn set_compare(&self, compare: bool, gain_db: f64) {
        self.compare_gain_db
            .store(finite_or(gain_db, 0.0).to_bits(), Ordering::Relaxed);
        self.compare.store(compare, Ordering::Relaxed);
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Taşma korumasına bildirilen en büyük yükseltme (dB, ≥ 0).
    pub fn boost_db(&self) -> f64 {
        f64::from_bits(self.boost_db.load(Ordering::Relaxed))
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    /// Ses iş parçacığı için katsayılar (ayırma yok). Yükseltmesi taşma korumasına
    /// bildirilmeyen takımda (kulaklık profili) ön kazanç, filtrelerin bu hızdaki tepesini de
    /// aşmayacak kadar düşürülür: profil başka hızlar için sınırlanmıştı. Yükseltmesi
    /// bildirilen takımı (parametrik ekolayzer) koruma karşılar; burada bir daha kısılmaz.
    fn design(&self, sample_rate: f64, bank: &mut Bank) {
        let enabled = self.enabled.load(Ordering::Relaxed);
        if enabled && self.compare.load(Ordering::Relaxed) {
            // Karşılaştırma: filtresiz, eşit ses yüksekliğinde.
            bank.coefs = [Biquad::IDENTITY; MAX_FILTERS];
            bank.count = 0;
            bank.gain =
                10f64.powf(f64::from_bits(self.compare_gain_db.load(Ordering::Relaxed)) / 20.0);
            return;
        }
        let count = if enabled {
            self.count.load(Ordering::Relaxed).min(MAX_FILTERS)
        } else {
            0
        };
        let method = if self.matched.load(Ordering::Relaxed) {
            DesignMethod::Matched
        } else {
            DesignMethod::Rbj
        };
        for (i, coef) in bank.coefs.iter_mut().enumerate() {
            *coef = if i < count {
                let v = |k: usize| f64::from_bits(self.filters[i][k].load(Ordering::Relaxed));
                design(
                    &PeqFilter {
                        kind: FilterKind::from_code(v(0) as usize),
                        freq_hz: v(1),
                        gain_db: v(2),
                        q: v(3),
                    },
                    sample_rate,
                    method,
                )
            } else {
                Biquad::IDENTITY
            };
        }
        bank.count = count;
        bank.gain = if enabled {
            let preamp_db = f64::from_bits(self.preamp_db.load(Ordering::Relaxed));
            let limit_db = if self.boost_db() > 0.0 {
                0.0
            } else {
                coefs_peak_db(&bank.coefs[..count], sample_rate).max(0.0)
            };
            10f64.powf(preamp_db.min(-limit_db) / 20.0)
        } else {
            1.0
        };
    }
}

/// Bir filtre takımı ve her kanal için durumları.
struct Bank {
    coefs: [Biquad; MAX_FILTERS],
    count: usize,
    gain: f64,
    state: Vec<[[f64; 2]; MAX_FILTERS]>,
}

impl Bank {
    fn new(channels: usize) -> Self {
        Self {
            coefs: [Biquad::IDENTITY; MAX_FILTERS],
            count: 0,
            gain: 1.0,
            state: vec![[[0.0; 2]; MAX_FILTERS]; channels],
        }
    }

    fn is_bypass(&self) -> bool {
        self.count == 0 && self.gain == 1.0
    }

    fn clear(&mut self) {
        for value in self.state.iter_mut().flatten().flatten() {
            *value = 0.0;
        }
    }

    #[inline]
    fn process(&mut self, channel: usize, x: Sample) -> Sample {
        if self.is_bypass() {
            return x;
        }
        let Some(state) = self.state.get_mut(channel) else {
            return x;
        };
        let mut y = x;
        for (f, s) in self.coefs.iter().zip(state.iter_mut()).take(self.count) {
            y = f.process(s, y);
        }
        y * self.gain
    }
}

/// Kulaklık düzeltmesini uygulayan gerçek zamanlı işlemci.
pub struct PeqProcessor {
    control: Arc<PeqControl>,
    sample_rate: f64,
    seen_version: u64,
    current: Bank,
    next: Bank,
    /// Çapraz geçişte kalan kare sayısı (0 = geçiş yok).
    fade_left: usize,
    fade_frames: usize,
}

impl PeqProcessor {
    pub fn new(control: Arc<PeqControl>, channels: usize, sample_rate: u32) -> Self {
        let rate = f64::from(sample_rate.max(1));
        let channels = channels.max(1);
        // Sürüm tasarımdan önce okunur: profil tam arada değişirse ilk turda yeniden tasarlanır
        // (sonra okunsaydı değişiklik bu oturum boyunca uygulanmazdı; `EqProcessor` da böyle).
        let seen_version = control.version();
        let mut current = Bank::new(channels);
        control.design(rate, &mut current);
        Self {
            seen_version,
            control,
            sample_rate: rate,
            current,
            next: Bank::new(channels),
            fade_left: 0,
            fade_frames: ((CROSSFADE_SECONDS * rate) as usize).max(1),
        }
    }

    /// Düzeltme şu an sese dokunmuyor mu?
    pub fn is_bypass(&self) -> bool {
        self.fade_left == 0 && self.current.is_bypass()
    }

    /// Taşma korumasının hesaba katacağı yükseltme (dB, ≥ 0). Değişince koruma 10 ms'de
    /// iner, filtreler 30 ms'de geçer: yükseltme korumadan önce gelmez.
    pub fn boost_db(&self) -> f64 {
        self.control.boost_db()
    }

    /// Her doldurma turunun başında: yeni profil varsa çapraz geçişi başlatır.
    pub fn begin_block(&mut self) {
        let version = self.control.version();
        if version != self.seen_version && self.fade_left == 0 {
            self.seen_version = version;
            self.control.design(self.sample_rate, &mut self.next);
            self.next.clear();
            self.fade_left = self.fade_frames;
        }
        for bank in [&mut self.current, &mut self.next] {
            bank.state.iter_mut().flatten().for_each(biquad::flush);
        }
    }

    /// Bir karenin bütün kanallarını yerinde işler.
    #[inline]
    pub fn process_frame(&mut self, frame: &mut [Sample]) {
        if self.fade_left == 0 {
            if !self.current.is_bypass() {
                for (channel, x) in frame.iter_mut().enumerate() {
                    *x = self.current.process(channel, *x);
                }
            }
            return;
        }
        // Eşit güçlü değil, doğrusal çapraz geçiş: iki takım aynı sesi işlediği için
        // (ilintili) doğrusal geçiş seviyeyi korur.
        let t = 1.0 - self.fade_left as f64 / self.fade_frames as f64;
        for (channel, x) in frame.iter_mut().enumerate() {
            let old = self.current.process(channel, *x);
            let new = self.next.process(channel, *x);
            *x = old + (new - old) * t;
        }
        self.fade_left -= 1;
        if self.fade_left == 0 {
            std::mem::swap(&mut self.current, &mut self.next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTOEQ_SAMPLE: &str = "Preamp: -6.4 dB
Filter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70
Filter 2: ON PK Fc 1923 Hz Gain -3.2 dB Q 1.31
Filter 3: ON PK Fc 3500 Hz Gain 4.0 dB Q 2.00
Filter 4: OFF PK Fc 5000 Hz Gain 9.0 dB Q 1.00
Filter 5: ON HSC Fc 10000 Hz Gain 2.0 dB Q 0.70
";

    fn gain_at(profile: &HeadphoneProfile, hz: f64) -> f64 {
        profile.response_db(&[hz], 48_000.0)[0]
    }

    #[test]
    fn dosya_adindan_kulaklik_adi() {
        assert_eq!(
            HeadphoneProfile::name_from_file("Sennheiser HD 600 ParametricEQ"),
            "Sennheiser HD 600"
        );
        assert_eq!(HeadphoneProfile::name_from_file("kulakligim"), "kulakligim");
    }

    #[test]
    fn ayar_ve_durum() {
        let profile = HeadphoneProfile::parse(AUTOEQ_SAMPLE, "x").unwrap();
        let settings = HeadphoneSettings {
            enabled: true,
            profile: None,
        }
        .sanitized();
        assert!(!settings.enabled, "profil yoksa açık olamaz");
        let state = HeadphoneState::new(HeadphoneSettings {
            enabled: true,
            profile: Some(profile),
        });
        assert_eq!(state.curve_hz.len(), state.curve_db.len());
        assert!(state.curve_hz.len() > 100);
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["profile"]["filters"][0]["kind"], "lowShelf");
        assert!(json["profile"]["preampDb"].is_number());
        assert!(json["curveDb"].is_array());
    }

    #[test]
    fn autoeq_dosyasini_okur() {
        let profile = HeadphoneProfile::parse(AUTOEQ_SAMPLE, " Sennheiser HD 600 ").unwrap();
        assert_eq!(profile.name, "Sennheiser HD 600");
        assert_eq!(profile.filters.len(), 4, "kapalı filtre atlanır");
        assert_eq!(profile.filters[0].kind, FilterKind::LowShelf);
        assert_eq!(profile.filters[3].kind, FilterKind::HighShelf);
        assert!((profile.filters[1].freq_hz - 1923.0).abs() < 1e-9);
        assert!((profile.filters[1].gain_db + 3.2).abs() < 1e-9);
        assert!((profile.filters[1].q - 1.31).abs() < 1e-9);
        assert!((profile.preamp_db + 6.4).abs() < 1e-9);
    }

    #[test]
    fn bozuk_ve_desteklenmeyen_dosyalar_anlasilir_hata_verir() {
        assert_eq!(HeadphoneProfile::parse("", "x"), Err(ProfileError::Empty));
        assert_eq!(
            HeadphoneProfile::parse("merhaba dünya\n", "x"),
            Err(ProfileError::Empty)
        );
        assert!(matches!(
            HeadphoneProfile::parse("Filter 1: ON IIR Order 2 Coefficients 1 0 0 1 0 0\n", "x"),
            Err(ProfileError::UnsupportedFilter { line: 1, .. })
        ));
        assert!(matches!(
            HeadphoneProfile::parse(
                "Preamp: -3 dB\nFilter 1: ON PK Fc abc Hz Gain 1 dB Q 1\n",
                "x"
            ),
            Err(ProfileError::BadLine { line: 2, .. })
        ));
        let many: String = (1..=25)
            .map(|i| format!("Filter {i}: ON PK Fc 1000 Hz Gain 1 dB Q 1\n"))
            .collect();
        assert_eq!(
            HeadphoneProfile::parse(&many, "x"),
            Err(ProfileError::TooManyFilters)
        );
    }

    /// DENETIM-3 D1-05: Equalizer APO'da her "Preamp:" satırı zincire bir kazanç daha ekler; iki satır
    /// toplanır (Lyraska yalnızca sonuncusunu alıyordu).
    #[test]
    fn birden_cok_preamp_satiri_toplanir() {
        let text = "Preamp: -2 dB\nFilter 1: ON PK Fc 1000 Hz Gain -3 dB Q 1\nPreamp: -1,5 dB\n";
        let profile = HeadphoneProfile::parse(text, "x").unwrap();
        assert!(
            (profile.preamp_db + 3.5).abs() < 1e-9,
            "{}",
            profile.preamp_db
        );
    }

    /// DENETIM-3 D1-05: "Channel:" bölümleri kanal kanal ayrı düzeltmedir. Lyraska bir düzeltmeyi
    /// bütün kanallara uygular; sol ve sağın ayrı filtreleri toplanarak iki kanala birden (+12 dB)
    /// uygulanıyordu. Artık anlaşılır hata verir; iki kanalı birden seçen bölüm ("all", "L R") olduğu gibi okunur.
    #[test]
    fn kanal_kanal_ayri_duzeltme_anlasilir_hata_verir() {
        let split = "Preamp: -6 dB\nChannel: L\nFilter 1: ON PK Fc 1000 Hz Gain 6 dB Q 1\n\
                     Channel: R\nFilter 2: ON PK Fc 1000 Hz Gain 6 dB Q 1\n";
        assert_eq!(
            HeadphoneProfile::parse(split, "x"),
            Err(ProfileError::PerChannel { line: 3 })
        );
        // Yalnızca bir kanala ön kazanç da aynı şekilde.
        assert_eq!(
            HeadphoneProfile::parse(
                "Filter 1: ON PK Fc 1000 Hz Gain -3 dB Q 1\nChannel: R\nPreamp: -2 dB\n",
                "x"
            ),
            Err(ProfileError::PerChannel { line: 3 })
        );
        // Sayıyla kanal (1 = sol) da tek kanaldır.
        assert_eq!(
            HeadphoneProfile::parse("Channel: 1\nFilter: ON PK Fc 1000 Hz Gain -3 dB Q 1\n", "x"),
            Err(ProfileError::PerChannel { line: 2 })
        );
        for both in [
            "Channel: all",
            "Channel: L R",
            "channel: r l c",
            "Channel: 1 2",
        ] {
            let text = format!("{both}\nFilter: ON PK Fc 1000 Hz Gain -3 dB Q 1\n");
            let profile = HeadphoneProfile::parse(&text, "x").unwrap();
            assert_eq!(profile.filters.len(), 1, "{both}");
        }
        // Tek kanallı bölümden sonra "all" ile dönülürse ve tek kanala hiçbir şey yazılmadıysa sorun yok.
        let back = "Channel: L\nChannel: all\nFilter: ON PK Fc 1000 Hz Gain -3 dB Q 1\n";
        assert_eq!(HeadphoneProfile::parse(back, "x").unwrap().filters.len(), 1);
    }

    #[test]
    fn virgullu_sayi_kabul_edilir() {
        let profile =
            HeadphoneProfile::parse("\u{feff}Filter: ON LSC Fc 100 Hz Gain 3,5 dB Q 0,7\n", "x")
                .unwrap();
        assert!((profile.filters[0].gain_db - 3.5).abs() < 1e-9);
        assert!((profile.filters[0].q - 0.7).abs() < 1e-9);
    }

    /// Equalizer APO'da Q'su yazılmamış raf, eğimi S = 0,9 olan raftır (Q = 0,707 değil):
    /// 1/Q² = (A + 1/A)·(1/S − 1) + 2, A = 10^(kazanç/40).
    fn q_from_slope(gain_db: f64, slope: f64) -> f64 {
        let a = 10f64.powf(gain_db / 40.0);
        1.0 / ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt()
    }

    #[test]
    fn apo_q_suz_raf_egimi_0_9_sayilir() {
        let profile = HeadphoneProfile::parse("Filter: ON LSC Fc 100 Hz Gain 6 dB\n", "x").unwrap();
        let f = profile.filters[0];
        assert!((f.freq_hz - 100.0).abs() < 1e-9);
        assert!((f.q - q_from_slope(6.0, 0.9)).abs() < 1e-9, "{}", f.q);
    }

    /// "LS" ve "HS" (sonunda C yok) Equalizer APO'da köşe frekanslıdır: orta frekans
    /// köşe × 10^(|kazanç|/(80·S)) (alçak rafta; yüksek rafta bölü).
    #[test]
    fn apo_ls_hs_kose_frekansini_ortaya_cevirir() {
        let profile = HeadphoneProfile::parse(
            "Filter 1: ON LS Fc 100 Hz Gain 6 dB\nFilter 2: ON HS Fc 8000 Hz Gain -6 dB Q 0.7\n",
            "x",
        )
        .unwrap();
        let low = profile.filters[0];
        assert!(
            (low.freq_hz - 100.0 * 10f64.powf(6.0 / 72.0)).abs() < 1e-6,
            "{}",
            low.freq_hz
        );
        assert!((low.q - q_from_slope(6.0, 0.9)).abs() < 1e-9);
        let high = profile.filters[1];
        let a = 10f64.powf(-6.0 / 40.0);
        let slope = 1.0 / ((1.0 / (0.7 * 0.7) - 2.0) / (a + 1.0 / a) + 1.0);
        let expected = 8000.0 / 10f64.powf(6.0 / 80.0 / slope);
        assert!(
            (high.freq_hz - expected).abs() < 1e-6,
            "{} != {expected}",
            high.freq_hz
        );
        assert!((high.q - 0.7).abs() < 1e-9);
    }

    #[test]
    fn apo_egim_ve_bant_genisligi_okunur() {
        let profile = HeadphoneProfile::parse(
            "Filter: ON LSC 6 dB Fc 300 Hz Gain 5 dB\n\
             Filter: ON LS 12dB Fc 2000 Hz Gain -5.0 dB\n\
             Filter: ON PK Fc 1000 Hz Gain 3 dB BW Oct 1\n\
             Filter: ON PEQ Fc 100 Hz Gain 1.0 dB BW Oct 0.5\n",
            "x",
        )
        .unwrap();
        let [six, twelve, bw, peq] = [0, 1, 2, 3].map(|i| profile.filters[i]);
        assert!((six.q - q_from_slope(5.0, 0.5)).abs() < 1e-9, "{}", six.q);
        assert!((six.freq_hz - 300.0).abs() < 1e-9);
        assert!((twelve.q - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
        assert!((twelve.freq_hz - 2000.0 * 10f64.powf(5.0 / 80.0)).abs() < 1e-6);
        // Q = 1 / (2·sinh(ln2/2 · BW)): 1 oktavda √2.
        assert!((bw.q - std::f64::consts::SQRT_2).abs() < 1e-9, "{}", bw.q);
        let expected = 1.0 / (2.0 * (std::f64::consts::LN_2 / 2.0 * 0.5).sinh());
        assert!((peq.q - expected).abs() < 1e-9);
    }

    #[test]
    fn rew_disa_aktarimi_okunur() {
        // Hata avı raporu (A3): REW'in "Filter Settings file" dışa aktarımının ilk satırı "Filter"
        // ile başlar ama komut değildir; dosya hiç okunamıyordu. Kullanılmayan filtre yuvaları da
        // "None" türüyle yazılır.
        let profile = HeadphoneProfile::parse(
            "Filter Settings file
             
             Room EQ V5.20
             Dated: 1 Kas 2026 14:03:11
             
             Notes:
             
             Equaliser: Generic
             Averages 1
             Filter  1: ON  PK       Fc   63.5 Hz  Gain  -5.20 dB  Q  4.000
             Filter  2: ON  PK       Fc   120 Hz   Gain  -3.00 dB  Q  2.000
             Filter  3: ON  None
             Filter  4: OFF None
",
            "rew",
        )
        .unwrap();
        assert_eq!(profile.filters.len(), 2);
        assert_eq!(profile.filters[0].kind, FilterKind::Peaking);
        assert!((profile.filters[0].freq_hz - 63.5).abs() < 1e-9);
        assert!((profile.filters[1].gain_db + 3.0).abs() < 1e-9);
        // Komut olmayan satır ve boş yuva dışında bozuk satır yine reddedilir.
        assert!(matches!(
            HeadphoneProfile::parse(
                "Filter 1: ON PK Fc abc Hz Gain 1 dB Q 1
",
                "x"
            ),
            Err(ProfileError::BadLine { line: 1, .. })
        ));
        // Yalnızca boş yuvalar: filtre yok.
        assert!(matches!(
            HeadphoneProfile::parse(
                "Filter 1: ON None
",
                "x"
            ),
            Err(ProfileError::Empty)
        ));
    }

    #[test]
    fn apo_diger_suzgec_turleri_okunur() {
        let profile = HeadphoneProfile::parse(
            "Filter: ON LP Fc 8000 Hz\n\
             Filter: ON LPQ Fc 10000 Hz Q 0.400\n\
             Filter: ON HP Fc 30.0 Hz\n\
             Filter: ON HPQ Fc 20.0 Hz Q 0.500\n\
             Filter: ON BP Fc 1000 Hz Q 0.100\n\
             Filter: ON NO Fc 800 Hz\n\
             Filter: ON AP Fc 900 Hz Q 0.707\n\
             Filter: ON Modal Fc 100 Hz Gain 3.0 dB Q 5.41 T60 target 100 ms\n",
            "x",
        )
        .unwrap();
        let kinds: Vec<FilterKind> = profile.filters.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            [
                FilterKind::LowPass,
                FilterKind::LowPass,
                FilterKind::HighPass,
                FilterKind::HighPass,
                FilterKind::BandPass,
                FilterKind::Notch,
                FilterKind::AllPass,
                FilterKind::Peaking,
            ]
        );
        let q: Vec<f64> = profile.filters.iter().map(|f| f.q).collect();
        let r = std::f64::consts::FRAC_1_SQRT_2;
        for (got, want) in q.iter().zip([r, 0.4, r, 0.5, 0.1, 30.0, 0.707, 5.41]) {
            assert!((got - want).abs() < 1e-9, "{q:?}");
        }
        // Kazanç kullanmayan türlerde kazanç 0; tepe süzgecinde Q zorunlu.
        assert!(profile.filters[..7].iter().all(|f| f.gain_db == 0.0));
        assert!(matches!(
            HeadphoneProfile::parse("Filter: ON PK Fc 100 Hz Gain 3 dB\n", "x"),
            Err(ProfileError::BadLine { .. })
        ));
        assert!(matches!(
            HeadphoneProfile::parse("Filter: ON AP Fc 100 Hz\n", "x"),
            Err(ProfileError::BadLine { .. })
        ));
    }

    #[test]
    fn filtreler_istenen_egriyi_verir() {
        let pk = HeadphoneProfile {
            name: "pk".into(),
            design: Default::default(),
            preamp_db: -6.0,
            filters: vec![PeqFilter {
                kind: FilterKind::Peaking,
                freq_hz: 1000.0,
                gain_db: 6.0,
                q: 1.0,
            }],
        };
        assert!(
            (gain_at(&pk, 1000.0) - 0.0).abs() < 0.01,
            "tepe + ön kazanç"
        );
        assert!((gain_at(&pk, 30.0) + 6.0).abs() < 0.05);

        let low = HeadphoneProfile {
            name: "ls".into(),
            design: Default::default(),
            preamp_db: -8.0,
            filters: vec![PeqFilter {
                kind: FilterKind::LowShelf,
                freq_hz: 100.0,
                gain_db: 8.0,
                q: std::f64::consts::FRAC_1_SQRT_2,
            }],
        };
        assert!((gain_at(&low, 20.0) - 0.0).abs() < 0.3, "raf altı yükselir");
        assert!(
            (gain_at(&low, 100.0) + 4.0).abs() < 0.1,
            "köşede yarı kazanç"
        );
        assert!((gain_at(&low, 5000.0) + 8.0).abs() < 0.05);
    }

    /// Filtrelerin `rate`'teki gerçek tepesi (dB): 0 Hz ve 0,1 Hz'ten 0,49 · fs'e 200 000 noktayla.
    fn dense_peak_db(filters: &[PeqFilter], method: DesignMethod, rate: f64) -> f64 {
        let coefs: Vec<Biquad> = filters.iter().map(|f| design(f, rate, method)).collect();
        let top = rate * 0.49;
        let n = 200_000;
        std::iter::once(0.0)
            .chain((0..=n).map(|i| 0.1 * (top / 0.1).powf(f64::from(i) / f64::from(n))))
            .map(|hz| {
                let phi = biquad::phi(2.0 * PI * hz / rate);
                coefs.iter().map(|c| c.power_gain(phi)).product::<f64>()
            })
            .fold(0.0, f64::max)
            .log10()
            * 10.0
    }

    #[test]
    fn tepe_taramasi_20_hz_altini_ve_dar_tepeleri_gorur() {
        // Denetim 3, DSP-01: tarama 20 Hz'te başlıyordu ve tarama noktaları arasındaki dar tepeleri
        // kaçırıyordu. Korumaya (ve kulaklığın ön kazancına) bildirilen tepe gerçeğinden az olmamalı.
        let filter = |kind, freq_hz, gain_db, q| PeqFilter {
            kind,
            freq_hz,
            gain_db,
            q,
        };
        let mut cases = vec![
            vec![filter(FilterKind::LowShelf, 15.0, 12.0, 2.0)],
            vec![filter(FilterKind::Peaking, 14.0, 12.0, 2.0)],
            vec![filter(FilterKind::Peaking, 10.0, 24.0, 4.0)],
            vec![filter(FilterKind::LowShelf, 30.0, 6.0, DEFAULT_Q)],
            vec![filter(FilterKind::Peaking, 12.0, 10.0, 1.4)],
            vec![filter(FilterKind::LowShelf, 10.0, 12.0, 30.0)],
            vec![filter(FilterKind::HighShelf, 15_000.0, 12.0, 30.0)],
        ];
        // Dar tepeler tarama ızgarasına göre farklı yerlerde (oktavın 1/192'si adımla).
        for j in 0..8 {
            let hz = 1000.0 * 2f64.powf(f64::from(j) / 192.0);
            cases.push(vec![filter(FilterKind::Peaking, hz, 12.0, 30.0)]);
            cases.push(vec![filter(FilterKind::Peaking, hz, 12.0, 10.0)]);
            // Geniş bir tepenin yanında dar tepe: ızgaranın en yükseği geniş tepede kalır.
            cases.push(vec![
                filter(FilterKind::Peaking, 200.0, 11.0, 0.5),
                filter(FilterKind::Peaking, hz * 8.0, 12.0, 30.0),
            ]);
        }
        for filters in &cases {
            for method in [DesignMethod::Rbj, DesignMethod::Matched] {
                let truth = REFERENCE_RATES
                    .iter()
                    .map(|&rate| dense_peak_db(filters, method, rate))
                    .fold(f64::NEG_INFINITY, f64::max);
                let reported = reference_peak_db(filters, method);
                assert!(
                    reported >= truth - 0.01,
                    "{filters:?} {method:?}: bildirilen {reported:.3}, gerçek {truth:.3} dB"
                );
                assert!(
                    reported <= truth + 1e-3,
                    "tepe abartılmaz: {reported} > {truth}"
                );
                // Ses yolu çalan hızda tarar.
                for rate in [44_100.0, 96_000.0, 192_000.0] {
                    let coefs: Vec<Biquad> =
                        filters.iter().map(|f| design(f, rate, method)).collect();
                    let scanned = coefs_peak_db(&coefs, rate);
                    let truth = dense_peak_db(filters, method, rate);
                    assert!(
                        scanned >= truth - 0.01,
                        "{filters:?} {method:?} {rate} Hz: {scanned:.3} < {truth:.3} dB"
                    );
                }
            }
        }
    }

    /// Verilen hızda profilin tepesi (ön kazanç dahil, dB).
    fn peak_with_preamp(profile: &HeadphoneProfile, rate: f64) -> f64 {
        let freqs: Vec<f64> = (0..=2000)
            .map(|i| 20.0 * 1000f64.powf(f64::from(i) / 2000.0))
            .filter(|&hz| hz < rate * 0.49)
            .collect();
        profile
            .response_db(&freqs, rate)
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max)
    }

    #[test]
    fn on_kazanc_siniri_44_1_ve_48_khzde_gecerli() {
        // Nyquist'e yakın yüksek raf: tepe 96 kHz'te +5,74, 44,1 kHz'te +6,00 dB. Sınır
        // 96 kHz'e göre konsaydı 44,1 kHz'te 0,25 dB taşardı.
        let profile =
            HeadphoneProfile::parse("Filter 1: ON HSC Fc 10000 Hz Gain 6 dB Q 0.7\n", "x").unwrap();
        for rate in [44_100.0, 48_000.0] {
            let peak = peak_with_preamp(&profile, rate);
            assert!(peak <= 1e-6, "{rate} Hz: tepe {peak:+.3} dB > 0");
        }
        assert!(profile.preamp_db <= -5.99, "{}", profile.preamp_db);
    }

    #[test]
    fn ses_yolu_on_kazanci_calan_hizda_sinirlar() {
        // Yüksek frekans filtrelerinin birikmesi: tepe 96 kHz'te +18,9, 48 kHz'te +15,9,
        // 44,1 kHz'te +15,1 dB. Eski kod 96 kHz tahminiyle 44,1 kHz'te 3,8 dB gereksiz
        // kısıyordu; şimdi profil 48 kHz'e, ses yolu çalan hıza göre sınırlar.
        let text = "Filter 1: ON HSC Fc 10000 Hz Gain 6 dB Q 0.7
Filter 2: ON PK Fc 16000 Hz Gain 6 dB Q 1.41
Filter 3: ON PK Fc 8000 Hz Gain 5 dB Q 1.0
Filter 4: ON PK Fc 19000 Hz Gain 8 dB Q 3.0
";
        let profile = HeadphoneProfile::parse(text, "x").unwrap();
        let peak_96k = response_peak_db(&profile.filters, DesignMethod::Rbj, 96_000.0);
        let peak_44k = response_peak_db(&profile.filters, DesignMethod::Rbj, 44_100.0);
        assert!(peak_96k - peak_44k > 3.0, "{peak_96k} {peak_44k}");
        assert!(
            profile.preamp_db > -(peak_44k + 1.0),
            "profil gereksiz kısıyor: {} dB, 44,1 kHz tepesi {peak_44k:.2}",
            profile.preamp_db
        );

        for rate in [44_100u32, 96_000] {
            let control = Arc::new(PeqControl::default());
            control.set(Some(&profile), true);
            let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
            // 100 Hz'te filtreler etkisiz: ölçülen, uygulanan ön kazançtır.
            let applied = measure(&mut processor, 100.0, rate);
            let peak = response_peak_db(&profile.filters, DesignMethod::Rbj, f64::from(rate));
            assert!(
                applied <= -peak + 0.05,
                "{rate} Hz: {applied:.2} dB, tepe {peak:.2}"
            );
            assert!(
                applied >= -(peak.max(-profile.preamp_db) + 0.05),
                "{rate} Hz: gereksiz kısma {applied:.2} dB"
            );
        }
    }

    #[test]
    fn on_kazanc_tasmayi_onler() {
        // Dosyada ön kazanç yok (0 dB) ama 6 dB yükseltme var: ön kazanç düşürülür.
        let profile =
            HeadphoneProfile::parse("Filter 1: ON PK Fc 1000 Hz Gain 6 dB Q 1\n", "x").unwrap();
        assert!(profile.preamp_db <= -5.99, "{}", profile.preamp_db);
        // Yükseltmeyen profilde ön kazanç 0'ı geçmez.
        let cut = HeadphoneProfile::parse(
            "Preamp: 4 dB\nFilter 1: ON PK Fc 1000 Hz Gain -6 dB Q 1\n",
            "x",
        )
        .unwrap();
        assert_eq!(cut.preamp_db, 0.0);
    }

    fn measure(processor: &mut PeqProcessor, hz: f64, rate: u32) -> f64 {
        let n = rate as usize;
        let w = 2.0 * PI * hz / f64::from(rate);
        let mut sum = 0.0;
        for i in 0..n {
            if i % 512 == 0 {
                processor.begin_block();
            }
            let mut frame = [(w * i as f64).sin(), 0.0];
            processor.process_frame(&mut frame);
            if i >= n / 2 {
                sum += frame[0] * frame[0];
            }
        }
        10.0 * (sum / (n / 2) as f64 * 2.0).log10()
    }

    /// Yükseltmesi taşma korumasına bildirilen takım (parametrik ekolayzer) ses yolunda bir de
    /// ön kazançla kısılmaz: koruma ikisini toplayıp ikinci kez kısardı. Bildirilmeyen takım
    /// (kulaklık profili) çalan hızda yine sınırlanır.
    #[test]
    fn bildirilen_yukseltme_ses_yolunda_ikinci_kez_kisilmaz() {
        let rate = 48_000;
        let filters = [PeqFilter {
            kind: FilterKind::Peaking,
            freq_hz: 8000.0,
            gain_db: 6.0,
            q: 1.0,
        }];
        let control = Arc::new(PeqControl::default());
        let boost = reference_peak_db(&filters, DesignMethod::Matched);
        control.set_filters(&filters, 0.0, boost, DesignMethod::Matched, true);
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
        // 100 Hz'te tepe süzgeci etkisiz: ölçülen yalnızca uygulanan kazanç.
        let applied = measure(&mut processor, 100.0, rate);
        assert!(
            applied.abs() < 0.05,
            "parametrik takım kısıldı: {applied:.2} dB"
        );
        assert!((processor.boost_db() - boost).abs() < 1e-12);

        // Aynı filtre korumaya bildirilmeden (kulaklık profili gibi): ön kazanç tepeyi karşılar.
        control.set_filters(&filters, 0.0, 0.0, DesignMethod::Matched, true);
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
        let applied = measure(&mut processor, 100.0, rate);
        let peak = response_peak_db(&filters, DesignMethod::Matched, f64::from(rate));
        assert!(
            (applied + peak).abs() < 0.05,
            "{applied:.2} dB, tepe {peak:.2}"
        );
    }

    #[test]
    fn islemci_profili_uygular_ve_kapatinca_dokunmaz() {
        let rate = 48_000;
        let control = Arc::new(PeqControl::default());
        let profile = HeadphoneProfile::parse(AUTOEQ_SAMPLE, "x").unwrap();
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
        assert!(processor.is_bypass());

        control.set(Some(&profile), true);
        for hz in [50.0, 1923.0, 3500.0, 12_000.0] {
            let measured = measure(&mut processor, hz, rate);
            let expected = gain_at(&profile, hz);
            assert!(
                (measured - expected).abs() < 0.05,
                "{hz} Hz: {measured} != {expected}"
            );
        }

        // Kapatınca ses bit bit aynı geçer (geçiş bittikten sonra).
        control.set(Some(&profile), false);
        measure(&mut processor, 1000.0, rate);
        assert!(processor.is_bypass());
        let mut frame = [0.123, -0.456];
        processor.process_frame(&mut frame);
        assert_eq!(frame, [0.123, -0.456]);
    }

    #[test]
    fn profil_degisirken_ani_sicrama_olmaz() {
        let rate = 48_000;
        let control = Arc::new(PeqControl::default());
        let mut processor = PeqProcessor::new(Arc::clone(&control), 1, rate);
        let loud = HeadphoneProfile {
            name: "x".into(),
            design: Default::default(),
            preamp_db: -12.0,
            filters: vec![PeqFilter {
                kind: FilterKind::Peaking,
                freq_hz: 200.0,
                gain_db: 12.0,
                q: 0.7,
            }],
        };
        let w = 2.0 * PI * 200.0 / f64::from(rate);
        let mut previous = 0.0;
        let mut biggest = 0.0f64;
        for i in 0..rate as usize {
            if i == rate as usize / 3 {
                control.set(Some(&loud), true);
            }
            if i % 256 == 0 {
                processor.begin_block();
            }
            let mut frame = [0.5 * (w * i as f64).sin()];
            processor.process_frame(&mut frame);
            biggest = biggest.max((frame[0] - previous).abs());
            previous = frame[0];
        }
        // 200 Hz, 0,5 genlikli sinüsün örnekler arası en büyük adımı ~0,013.
        assert!(biggest < 0.02, "{biggest}");
    }

    fn band(kind: FilterKind, freq_hz: f64, gain_db: f64, q: f64) -> ParametricBand {
        ParametricBand {
            kind,
            freq_hz,
            gain_db,
            q,
            enabled: true,
        }
    }

    #[test]
    fn parametrik_varsayilan_duz_ve_sese_dokunmaz() {
        let settings = ParametricSettings::default();
        assert_eq!(settings.bands.len(), 5);
        assert!(settings.filters().is_empty(), "düz bantlar filtre değil");
        assert!(!settings.is_active());
        let state = ParametricState::new(settings, true);
        assert!(state.curve_db.iter().all(|&db| db.abs() < 1e-9));
        assert_eq!(state.boost_db, 0.0);
        assert_eq!(state.loudness_db, 0.0);
        assert!(
            !state.comparing,
            "düz ekolayzerde karşılaştırılacak bir şey yok"
        );
        assert_eq!(state.band_curves_db.len(), 5);
        let json = serde_json::to_value(&state).unwrap();
        assert_eq!(json["settings"]["design"], "matched");
        assert_eq!(json["settings"]["bands"][0]["kind"], "lowShelf");
        assert!(json["bandCurvesDb"].is_array());
    }

    #[test]
    fn parametrik_ayar_sinirlara_cekilir_ve_eski_dosya_okunur() {
        let wild = ParametricSettings {
            enabled: true,
            bands: (0..30)
                .map(|_| band(FilterKind::Peaking, f64::NAN, 99.0, 0.0))
                .collect(),
            design: DesignMethod::Matched,
        }
        .sanitized();
        assert_eq!(wild.bands.len(), MAX_BANDS);
        assert_eq!(wild.bands[0].freq_hz, 1000.0);
        assert_eq!(wild.bands[0].gain_db, PARAMETRIC_MAX_GAIN_DB);
        assert_eq!(wild.bands[0].q, PARAMETRIC_MIN_Q);
        // Kazanç kullanmayan türde kazanç sıfırlanır.
        let lp = ParametricSettings {
            bands: vec![band(FilterKind::LowPass, 8000.0, 5.0, 0.7)],
            ..ParametricSettings::default()
        }
        .sanitized();
        assert_eq!(lp.bands[0].gain_db, 0.0);
        // "enabled" yazılmamış bant açık sayılır; eksik alanlar varsayılanla dolar.
        let old: ParametricSettings =
            serde_json::from_str(r#"{"bands":[{"kind":"peaking","freqHz":500,"gainDb":2,"q":1}]}"#)
                .unwrap();
        assert!(old.enabled && old.bands[0].enabled);
        assert_eq!(old.design, DesignMethod::Matched);
    }

    /// Equalizer APO'ya yazılan dosya aynı bantları geri verir (kapalı bantlar OFF).
    #[test]
    fn parametrik_apo_ile_gidip_gelir() {
        let settings = ParametricSettings {
            enabled: true,
            bands: vec![
                band(FilterKind::LowShelf, 105.5, 4.5, 0.71),
                band(FilterKind::Peaking, 1923.0, -3.25, 1.31),
                band(FilterKind::HighShelf, 9000.0, 2.0, 0.7),
                band(FilterKind::HighPass, 25.0, 0.0, 0.54),
                band(FilterKind::LowPass, 18_000.0, 0.0, 0.707),
                band(FilterKind::BandPass, 3000.0, 0.0, 2.0),
                band(FilterKind::Notch, 60.0, 0.0, 30.0),
                band(FilterKind::AllPass, 900.0, 0.0, 0.707),
            ],
            design: DesignMethod::Rbj,
        };
        let text = settings.to_apo();
        assert!(text.contains("Preamp: -"), "{text}");
        let back = ParametricSettings::from_profile(&HeadphoneProfile::parse(&text, "").unwrap());
        assert_eq!(back.bands.len(), settings.bands.len());
        for (a, b) in settings.bands.iter().zip(&back.bands) {
            assert_eq!(a.kind, b.kind);
            assert!((a.freq_hz - b.freq_hz).abs() < 0.006, "{a:?} {b:?}");
            assert!((a.gain_db - b.gain_db).abs() < 0.006);
            assert!((a.q - b.q).abs() < 1e-4);
        }
        // Kapalı bant APO'da da kapalı (okuyucu atlar).
        let mut off = settings.clone();
        off.bands[1].enabled = false;
        let text = off.to_apo();
        assert!(text.contains("Filter 2: OFF PK"));
        let back = ParametricSettings::from_profile(&HeadphoneProfile::parse(&text, "").unwrap());
        assert_eq!(back.bands.len(), settings.bands.len() - 1);
    }

    /// Denetim 3, ARY-04: ana anahtar kapalıyken kaydedilen dosya geri yüklenebilmeli; kapalı bant
    /// ve tasarım yöntemi gidiş-dönüşte kaybolmamalı.
    #[test]
    fn ary_kapali_ekolayzer_kaydedilip_geri_yuklenir() {
        let mut settings = ParametricSettings::default();
        settings.bands[1].gain_db = 4.0;
        settings.bands[3].gain_db = -3.0;
        settings.bands[3].enabled = false;
        for enabled in [true, false] {
            for design in [DesignMethod::Matched, DesignMethod::Rbj] {
                settings.enabled = enabled;
                settings.design = design;
                let back = ParametricSettings::from_apo(&settings.to_apo()).unwrap();
                assert_eq!(back.enabled, enabled, "{design:?}");
                assert_eq!(back.design, design);
                assert_eq!(back.bands.len(), settings.bands.len());
                for (a, b) in settings.bands.iter().zip(&back.bands) {
                    assert_eq!(a.kind, b.kind);
                    assert_eq!(a.enabled, b.enabled, "{a:?} {b:?}");
                    assert!((a.gain_db - b.gain_db).abs() < 0.006);
                }
            }
        }
    }

    #[test]
    fn eski_bicimli_apo_dosyalari_okunmaya_devam_eder() {
        // Eski Lyraska çıktısı (işaret satırı yok; eşlenmiş tasarım yalnızca açıklama satırıydı).
        let old = "# Lyraska parametrik ekolayzer (Equalizer APO biçimi)\n\
            # Lyraska'da analog eğriye eşlenmiş tasarım: bir açıklama\n\
            Preamp: -4.00 dB\n\
            Filter 1: ON PK Fc 250.00 Hz Gain 4.00 dB Q 1.0000\n\
            Filter 2: OFF PK Fc 1000.00 Hz Gain 2.00 dB Q 1.0000\n";
        let back = ParametricSettings::from_apo(old).unwrap();
        assert!(back.enabled);
        assert_eq!(back.design, DesignMethod::Rbj);
        assert_eq!(back.bands.len(), 2);
        assert!(back.bands[0].enabled && !back.bands[1].enabled);
        // AutoEq dosyaları ve profil okuyucusu eskisi gibi: OFF atlanır, hiç filtre yoksa Empty.
        assert_eq!(HeadphoneProfile::parse(old, "x").unwrap().filters.len(), 1);
        assert_eq!(
            ParametricSettings::from_apo("Preamp: -1 dB\n"),
            Err(ProfileError::Empty)
        );
    }

    /// İnceleme bulgusu: Equalizer APO `#` satırlarını yok sayar; ana anahtar kapalıyken dosyadaki
    /// her süzgeç `OFF` olmalı (APO'da da kapalı), bantların gerçek durumu işaretten geri gelmeli.
    #[test]
    fn kapali_ekolayzer_apo_da_kapali_bant_durumu_isaretten_gelir() {
        let mut settings = ParametricSettings {
            enabled: false,
            ..ParametricSettings::default()
        };
        settings.bands[0].gain_db = 3.0;
        settings.bands[1].gain_db = 4.5;
        settings.bands[1].freq_hz = 311.0;
        settings.bands[1].q = 2.5;
        settings.bands[2].enabled = false;
        settings.bands[4].enabled = false;
        let text = settings.to_apo();
        for line in text.lines().filter(|l| l.starts_with("Filter")) {
            assert!(line.contains(": OFF "), "{line}");
        }
        assert!(text.contains("# Lyraska bantlar: 1 2 4\n"), "{text}");
        let back = ParametricSettings::from_apo(&text).unwrap();
        assert!(!back.enabled);
        assert_eq!(back.design, settings.design);
        assert_eq!(back.bands.len(), 5);
        for (a, b) in settings.bands.iter().zip(&back.bands) {
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.enabled, b.enabled, "{a:?} {b:?}");
            assert!((a.freq_hz - b.freq_hz).abs() < 0.006, "{a:?} {b:?}");
            assert!((a.gain_db - b.gain_db).abs() < 0.006);
            assert!((a.q - b.q).abs() < 1e-4);
        }
        // Profil okuyucusu (APO'nun gördüğü) bu dosyada hiç filtre görmez.
        assert_eq!(
            HeadphoneProfile::parse(&text, "x"),
            Err(ProfileError::Empty)
        );
        // Hepsi kapalı bantlı dosya da geri yüklenir (Empty değil).
        for b in &mut settings.bands {
            b.enabled = false;
        }
        settings.enabled = true;
        let back = ParametricSettings::from_apo(&settings.to_apo()).unwrap();
        assert_eq!(back.bands.len(), 5);
        assert!(back.bands.iter().all(|b| !b.enabled));
    }

    #[test]
    fn autoeq_dosyasi_parametrik_ekolayzere_okunur() {
        let back = ParametricSettings::from_apo(AUTOEQ_SAMPLE).unwrap();
        let profile = HeadphoneProfile::parse(AUTOEQ_SAMPLE, "x").unwrap();
        assert!(back.enabled && back.design == DesignMethod::Rbj);
        // Profil okuyucusu OFF satırı atlar (4 filtre); parametrik EQ onu kapalı bant olarak tutar.
        assert_eq!(profile.filters.len(), 4);
        assert_eq!(back.bands.len(), 5);
        assert_eq!(back.bands.iter().filter(|b| b.enabled).count(), 4);
        assert!(!back.bands[3].enabled);
    }

    /// İnceleme bulgusu: kapalı satırlar okunamasa da dosya alınır (eski `parse` böyleydi).
    #[test]
    fn parametrik_ice_aktarma_kapali_satirlara_hosgorulu() {
        // Parametresiz OFF, desteklenmeyen türde OFF: atlanır, açık filtre alınır.
        let text = "Filter 1: OFF\nFilter 2: OFF IIR Order 2 Coefficients 1 0 0 1 0 0\n\
            Filter 3: ON PK Fc 1000 Hz Gain -3 dB Q 1\n";
        let back = ParametricSettings::from_apo(text).unwrap();
        assert_eq!(back.bands.len(), 1);
        assert!(back.bands[0].enabled);
        // 20'den çok satır, çoğu OFF: yalnızca saklanabilecek kadarı alınır.
        let mut many = String::new();
        for i in 0..30 {
            let state = if i % 10 == 0 { "ON" } else { "OFF" };
            many.push_str(&format!(
                "Filter {}: {state} PK Fc {} Hz Gain 1 dB Q 1\n",
                i + 1,
                100 + i
            ));
        }
        let back = ParametricSettings::from_apo(&many).unwrap();
        assert_eq!(back.bands.len(), MAX_BANDS);
        assert_eq!(back.bands.iter().filter(|b| b.enabled).count(), 3);
        // Açık satır 20'yi aşarsa hata sürer.
        let on: String = (0..21)
            .map(|i| format!("Filter {}: ON PK Fc {} Hz Gain 1 dB Q 1\n", i + 1, 100 + i))
            .collect();
        assert_eq!(
            ParametricSettings::from_apo(&on),
            Err(ProfileError::TooManyFilters)
        );
    }

    /// Karşılaştırma telafisi, müziğe benzer seste (pembe gürültü, K ağırlıklı) ses yüksekliği
    /// farkıdır: bütün duyulur bandı 6 dB yükselten ayar ~6 dB, dar bir tepe çok daha az.
    #[test]
    fn ses_yuksekligi_telafisi_algiya_gore() {
        let all = [PeqFilter {
            kind: FilterKind::LowShelf,
            freq_hz: 24_000.0,
            gain_db: 6.0,
            q: 0.707,
        }];
        let broad = loudness_gain_db(&all, DesignMethod::Matched);
        assert!(broad > 5.0 && broad < 6.01, "{broad}");
        let narrow = [PeqFilter {
            kind: FilterKind::Peaking,
            freq_hz: 3000.0,
            gain_db: 6.0,
            q: 4.0,
        }];
        let small = loudness_gain_db(&narrow, DesignMethod::Matched);
        assert!(small > 0.1 && small < 1.5, "{small}");
        // Derin bas K ağırlığında az sayılır (kulak alçak frekansta daha az duyarlı).
        let sub = [PeqFilter {
            kind: FilterKind::LowShelf,
            freq_hz: 40.0,
            gain_db: 6.0,
            q: 0.707,
        }];
        let bass = loudness_gain_db(&sub, DesignMethod::Matched);
        assert!(bass < small, "{bass} {small}");
        assert_eq!(loudness_gain_db(&[], DesignMethod::Matched), 0.0);
    }

    /// Karşılaştırmada filtreler atlanır, ses yalnızca telafi kazancıyla çarpılır; taşma
    /// korumasına bildirilen yükseltme değişmez (iki taraf aynı korumayla dinlenir).
    #[test]
    fn karsilastirma_filtresiz_ve_esit_yukseklikte() {
        let rate = 48_000;
        let control = Arc::new(PeqControl::default());
        let filters = [PeqFilter {
            kind: FilterKind::Peaking,
            freq_hz: 1000.0,
            gain_db: 6.0,
            q: 1.0,
        }];
        control.set_filters(&filters, 0.0, 6.0, DesignMethod::Matched, true);
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
        assert!(!processor.is_bypass());
        assert_eq!(processor.boost_db(), 6.0);
        control.set_compare(true, 2.0);
        measure(&mut processor, 1000.0, rate); // geçiş biter
        let gain = 10f64.powf(2.0 / 20.0);
        let mut frame = [0.25, -0.5];
        processor.process_frame(&mut frame);
        assert_eq!(frame, [0.25 * gain, -0.5 * gain]);
        assert_eq!(processor.boost_db(), 6.0);
        // Kapatınca filtreler döner.
        control.set_compare(false, 2.0);
        let measured = measure(&mut processor, 1000.0, rate);
        assert!((measured - 6.0).abs() < 0.05, "{measured}");
        // Ekolayzer kapalıysa bildirilen yükseltme yok.
        control.set_filters(&filters, 0.0, 6.0, DesignMethod::Matched, false);
        assert_eq!(processor.boost_db(), 0.0);
    }

    #[test]
    fn parametrik_egri_tasarlanan_sesle_ayni() {
        let settings = ParametricSettings {
            enabled: true,
            bands: vec![
                band(FilterKind::Peaking, 120.0, 5.0, 0.9),
                band(FilterKind::HighShelf, 12_000.0, -4.0, 0.7),
            ],
            design: DesignMethod::Matched,
        };
        let state = ParametricState::new(settings.clone(), false);
        // Toplam eğri bantların toplamı; en büyük yükseltme ~5 dB.
        for (i, total) in state.curve_db.iter().enumerate() {
            let sum: f64 = state.band_curves_db.iter().map(|c| c[i]).sum();
            assert!((total - sum).abs() < 1e-9);
        }
        assert!((state.boost_db - 5.0).abs() < 0.1, "{}", state.boost_db);
        // İşlemci aynı eğriyi çalar (48 kHz).
        let control = Arc::new(PeqControl::default());
        control.set_filters(
            &settings.filters(),
            0.0,
            state.boost_db,
            settings.design,
            true,
        );
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, 48_000);
        for hz in [120.0, 1000.0, 12_000.0] {
            let measured = measure(&mut processor, hz, 48_000);
            let expected = settings.response_db(&[hz], 48_000.0)[0];
            assert!(
                (measured - expected).abs() < 0.05,
                "{hz}: {measured} != {expected}"
            );
        }
        // Kapalıyken eğri düz, yükseltme yok.
        let off = ParametricState::new(
            ParametricSettings {
                enabled: false,
                ..settings
            },
            false,
        );
        assert!(off.curve_db.iter().all(|&db| db.abs() < 1e-9));
        assert_eq!(off.boost_db, 0.0);
    }

    #[test]
    fn parametrik_cizilen_egri_aygitin_hizinda_duyulan_egri() {
        // Denetim 3, DSP-02 / D1-04 / ARY-03: eğri 96 kHz'te çiziliyor, ses aygıtın hızında
        // tasarlanıyordu (RBJ'de tizde 3 dB fark). Çizilen eğri işlemcinin çaldığıyla aynı olmalı.
        let cases = [
            (
                DesignMethod::Rbj,
                vec![
                    band(FilterKind::HighShelf, 10_000.0, 6.0, 0.7),
                    band(FilterKind::Peaking, 16_000.0, 6.0, 1.41),
                ],
            ),
            (
                DesignMethod::Rbj,
                vec![band(FilterKind::Peaking, 18_000.0, -8.0, 4.0)],
            ),
            (
                DesignMethod::Matched,
                vec![band(FilterKind::Peaking, 12_000.0, 9.0, 2.0)],
            ),
            (
                DesignMethod::Matched,
                vec![band(FilterKind::HighShelf, 22_000.0, 12.0, 0.7)],
            ),
        ];
        for (design, bands) in cases {
            let settings = ParametricSettings {
                enabled: true,
                bands,
                design,
            };
            for rate in [44_100, 48_000, 96_000] {
                let state = ParametricState::at_rate(settings.clone(), false, f64::from(rate));
                assert_eq!(
                    state.boost_db,
                    settings.boost_db_at(f64::from(rate)),
                    "korumaya bildirilen, gösterilenle aynı"
                );
                let control = Arc::new(PeqControl::default());
                control.set_filters(&settings.filters(), 0.0, state.boost_db, design, true);
                let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
                for (hz, drawn) in state.curve_hz.iter().zip(&state.curve_db).step_by(16) {
                    if *hz < 2000.0 {
                        continue;
                    }
                    let heard = measure(&mut processor, *hz, rate);
                    assert!(
                        (heard - drawn).abs() < 0.1,
                        "{design:?} {rate} Hz, {hz:.0} Hz: çizilen {drawn:.2}, duyulan {heard:.2}"
                    );
                }
            }
        }
    }

    #[test]
    fn karsilastirma_telafisi_aygitin_hizinda() {
        // DSP-02: 48 kHz'te etkisiz kalan 24 kHz'lik raf için karşılaştırma tarafı 5,85 dB yüksek
        // çalıyordu. A/B'nin iki tarafı 1 kHz'te eşit yükseklikte olmalı. (DSP-03'ten beri raf
        // 48 kHz'te de çalar; yükseltmesi oynatıcıdaki gibi korumaya bildirilir.)
        let settings = ParametricSettings {
            enabled: true,
            bands: vec![band(FilterKind::LowShelf, 24_000.0, 6.0, 0.707)],
            design: DesignMethod::Matched,
        };
        let rate = 48_000;
        let control = Arc::new(PeqControl::default());
        let boost = settings.boost_db_at(f64::from(rate));
        control.set_filters(&settings.filters(), 0.0, boost, settings.design, true);
        let mut processor = PeqProcessor::new(Arc::clone(&control), 2, rate);
        let with_eq = measure(&mut processor, 1000.0, rate);
        control.set_compare(true, settings.loudness_db_at(f64::from(rate)));
        let compared = measure(&mut processor, 1000.0, rate);
        assert!(
            (compared - with_eq).abs() < 0.5,
            "ekolayzerli {with_eq:.2}, karşılaştırma {compared:.2} dB"
        );
    }
}
