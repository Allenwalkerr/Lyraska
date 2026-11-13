//! "Kulaklık paketi": AutoEq'in hazır kulaklık profillerinin (ParametricEQ.txt, Equalizer APO biçimi)
//! aranabilir listesi. Kullanıcı kulaklığının adını yazar, profili tek tıkla uygular.
//!
//! **Neden ayrı paket?** AutoEq'in kodu MIT lisanslıdır, ama `results/` klasöründeki profiller
//! oratory1990, crinacle, Rtings, Innerfidelity gibi kaynakların ölçümlerinden üretilir ve bu ölçümlerin
//! kullanım izni açıkça yazılı değildir (bkz. `docs/LISANSLAR.md`). Lisansı belirsiz veri yalnızca
//! proje sahibinin bilgisayarında yerel paket olarak kullanılır (CLAUDE.md "Yerel model paketleri"):
//! depoya, kurulum dosyasına ve herkese açık sürüme girmez. Program paketi **indirmez**.
//!
//! Kurulum ([`install`]) iki kaynaktan olur:
//! - AutoEq klasörü (deponun ZIP'i açılmış hâli ya da onun `results/` klasörü): profiller
//!   `results/<kaynak>/<düzenek biçim>/<ad>/<ad> ParametricEQ.txt` yollarından toplanır
//!   ([`build_from_autoeq`]); okunamayan profil atlanır, sayısı bildirilir;
//! - paket dosyası (`kulaklik-paketi.json`, aynı derleyiciyle `examples/kulaklik_paketi.rs` üretir):
//!   bütün profiller okunabilmeli, yoksa paket reddedilir (kendi yazdığımız dosyada okunamayan profil
//!   bozulma demektir).
//!
//! İki yolda da paket büyük veri klasörüne (`kulaklik-paketi/`) bölünmez yazılır; seçilen dosyaya ya
//! da klasöre dokunulmaz. Profil seçilince mevcut içe aktarma yolu ([`HeadphoneProfile::parse`])
//! kullanılır: yeni DSP yoktur, dosyayı elle yüklemekle aynı sonuç.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::audio::peq::{HeadphoneProfile, ProfileError};
use crate::library::search_key;

/// Paketin büyük veri klasöründeki yeri.
pub const PACKAGE_DIR: &str = "kulaklik-paketi";
/// Paket dosyasının adı (klasörde ve sahibine verilen dosya).
pub const PACKAGE_FILE: &str = "kulaklik-paketi.json";
/// Paket dosyasının biçim adı ve sürümü.
pub const FORMAT: &str = "lyraska-kulaklik-paketi";
pub const VERSION: u32 = 1;
/// Paket dosyası en çok bu kadar olabilir (bugünkü AutoEq ~5 MB).
pub const MAX_PACKAGE_BYTES: u64 = 64 << 20;
/// En çok profil sayısı (bugünkü AutoEq 8850).
pub const MAX_PROFILES: usize = 50_000;
/// Bir profil metni en çok bu kadar olabilir (AutoEq'inkiler ~600 bayt).
pub const MAX_EQ_BYTES: usize = 16 << 10;
/// Ad, kaynak ve düzenek metinleri en çok bu kadar karakter.
const MAX_TEXT_CHARS: usize = 200;
/// Aramada en çok bu kadar sonuç döner.
pub const MAX_RESULTS: usize = 50;
/// AutoEq profil dosyalarının ad eki.
const PROFILE_SUFFIX: &str = " ParametricEQ.txt";

/// Paket dosyasının kendisi (diskte JSON).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageFile {
    pub format: String,
    pub version: u32,
    /// Üretildiği AutoEq sürümü (commit), biliniyorsa; yalnızca gösterilir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_commit: Option<String>,
    pub profiles: Vec<RawProfile>,
}

/// Paketteki bir profil, AutoEq'teki yeriyle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawProfile {
    /// Ölçüm kaynağı (AutoEq `results/` altındaki klasör: "oratory1990", "crinacle"...).
    pub source: String,
    /// Düzenek ve biçim (AutoEq'in klasörü: "over-ear", "GRAS 43AG-7 over-ear"...).
    pub group: String,
    /// Kulaklığın adı.
    pub name: String,
    /// ParametricEQ.txt metni, değiştirilmeden.
    pub eq: String,
}

/// Biçim ve sürüm: profiller okunmadan önce bakılır (gelecekteki sürümün yapısı farklı olabilir).
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("Bu dosya Lyraska'nın kulaklık paketi değil (bozuk, yarım ya da başka bir dosya).")]
    NotPackage,
    #[error("Bu kulaklık paketi Lyraska'nın bu sürümünün tanımadığı bir biçimde (sürüm {0}).")]
    UnsupportedVersion(u32),
    #[error("Kulaklık paketi çok büyük (en çok {} MB).", MAX_PACKAGE_BYTES >> 20)]
    TooLarge,
    #[error("Kulaklık paketinde en çok {MAX_PROFILES} profil olabilir.")]
    TooManyProfiles,
    #[error("Seçilen klasörde AutoEq profili bulunamadı. AutoEq'in klasörünü ya da içindeki \"results\" klasörünü seçin.")]
    NoProfiles,
    #[error("Paketteki \"{name}\" profili okunamadı: {reason}")]
    BadProfile { name: String, reason: String },
    #[error("Pakette aynı profil iki kez var: \"{0}\".")]
    Duplicate(String),
    #[error("Kulaklık paketi değişmiş; aramayı yeniden yapın.")]
    Changed,
    #[error("Kulaklık paketi kurulu değil.")]
    NotInstalled,
    #[error("Kulaklık paketi okunamadı ya da yazılamadı: {0}")]
    Io(#[from] std::io::Error),
}

/// Arayüze giden paket bilgisi.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HeadphonePackageInfo {
    pub installed: bool,
    /// Paketteki profil sayısı.
    pub profiles: u32,
    /// Paketin üretildiği AutoEq sürümü (commit), biliniyorsa.
    pub source_commit: Option<String>,
    /// Son kurulumda okunamadığı için atlanan profil sayısı (yalnızca klasörden kurulumda; yoksa 0).
    pub skipped: u32,
    /// Kurulu paket açılamadıysa nedeni.
    pub problem: Option<String>,
}

/// Aramanın bir sonucu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HeadphonePreset {
    /// Paketteki sırası; uygularken adla birlikte geri gönderilir.
    pub id: u32,
    pub name: String,
    /// Ölçüm kaynağı ("oratory1990").
    pub source: String,
    /// Ölçüm düzeneği ("GRAS 43AG-7"); AutoEq yazmadıysa boş.
    pub rig: String,
    /// Kulaklığın biçimi: "over-ear", "in-ear", "earbud" ya da boş.
    pub form: String,
    /// Profilin hedef eğrisi (AutoEq'in bu kaynak için kullandığı), biliniyorsa.
    pub target: Option<String>,
    /// AutoEq'in bu kulaklık için önerdiği (en doğru kabul ettiği) ölçüm mü?
    pub recommended: bool,
}

/// Aramanın arayüze giden sayfası.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HeadphoneSearchResult {
    pub presets: Vec<HeadphonePreset>,
    /// Sınırdan ([`MAX_RESULTS`]) fazla sonuç vardı; yalnızca ilkleri gönderildi.
    pub truncated: bool,
}

/// Açılmış paketteki bir profil.
#[derive(Debug, Clone)]
struct Entry {
    name: String,
    source: String,
    rig: String,
    form: String,
    target: Option<&'static str>,
    /// AutoEq'in kaynak önceliğindeki yeri (0 en doğru); bilinmeyen kaynak en sonda.
    rank: usize,
    recommended: bool,
    eq: String,
    /// Aramanın anahtarı: sade küçük harf, yalnızca harf ve rakam ("sennheiserhd650").
    key: String,
}

/// Açılmış, aranabilir paket.
#[derive(Debug, Clone)]
pub struct Package {
    entries: Vec<Entry>,
    source_commit: Option<String>,
}

/// Paketin nasıl denetleneceği.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    /// Her profil uygulanacağı gibi okunur ([`HeadphoneProfile::parse`]): kurulumda.
    Full,
    /// Yalnızca ayrıştırılır ([`HeadphoneProfile::check`]): kendi yazdığımız dosya açılırken.
    Quick,
}

impl Package {
    /// Paket dosyasının baytlarından (kurulumda: bütün profiller tam denetlenir).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        Self::parse_bytes(bytes, Check::Full)
    }

    fn parse_bytes(bytes: &[u8], check: Check) -> Result<Self, PackageError> {
        if bytes.len() as u64 > MAX_PACKAGE_BYTES {
            return Err(PackageError::TooLarge);
        }
        let header: Header = serde_json::from_slice(bytes).map_err(|_| PackageError::NotPackage)?;
        if header.format != FORMAT {
            return Err(PackageError::NotPackage);
        }
        if header.version != VERSION {
            return Err(PackageError::UnsupportedVersion(header.version));
        }
        let file: PackageFile =
            serde_json::from_slice(bytes).map_err(|_| PackageError::NotPackage)?;
        Self::from_file(file, check)
    }

    fn from_file(file: PackageFile, check: Check) -> Result<Self, PackageError> {
        if file.profiles.is_empty() {
            return Err(PackageError::NotPackage);
        }
        if file.profiles.len() > MAX_PROFILES {
            return Err(PackageError::TooManyProfiles);
        }
        if file
            .source_commit
            .as_deref()
            .is_some_and(|c| !plain_text(c))
        {
            return Err(PackageError::NotPackage);
        }
        let mut seen = HashSet::new();
        let mut entries = Vec::with_capacity(file.profiles.len());
        for raw in file.profiles {
            if !plain_text(&raw.name) || !plain_text(&raw.source) || !plain_text(&raw.group) {
                return Err(PackageError::NotPackage);
            }
            if !seen.insert((raw.source.clone(), raw.group.clone(), raw.name.clone())) {
                return Err(PackageError::Duplicate(raw.name));
            }
            if raw.eq.len() > MAX_EQ_BYTES {
                return Err(bad_profile(&raw.name, "profil çok uzun"));
            }
            let checked = match check {
                Check::Full => HeadphoneProfile::parse(&raw.eq, &raw.name).map(|_| ()),
                Check::Quick => HeadphoneProfile::check(&raw.eq),
            };
            checked.map_err(|e: ProfileError| bad_profile(&raw.name, &e.to_string()))?;
            let (rig, form) = split_group(&raw.group);
            entries.push(Entry {
                key: compact(&raw.name),
                target: target_label(&raw.source, &form, &rig),
                rank: rank(&raw.source, &raw.group),
                recommended: false,
                rig,
                form,
                name: raw.name,
                source: raw.source,
                eq: raw.eq,
            });
        }
        // AutoEq'in önerdiği: aynı ada sahip profillerin önceliği en yüksek olanı.
        let mut best: HashMap<String, usize> = HashMap::new();
        for (i, entry) in entries.iter().enumerate() {
            let slot = best.entry(entry.key.clone()).or_insert(i);
            if entry.rank < entries[*slot].rank {
                *slot = i;
            }
        }
        for i in best.into_values() {
            entries[i].recommended = true;
        }
        Ok(Self {
            entries,
            source_commit: file.source_commit,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn info(&self, skipped: usize) -> HeadphonePackageInfo {
        HeadphonePackageInfo {
            installed: true,
            profiles: u32::try_from(self.entries.len()).unwrap_or(u32::MAX),
            source_commit: self.source_commit.clone(),
            skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
            problem: None,
        }
    }

    /// Kulaklık adıyla arar: büyük-küçük harf, Türkçe harfler, boşluk ve tire fark etmez ("hd650",
    /// "HD 650", "hd-650"); her sözcük adda geçmeli ("senn 650"); bilinen marka kısaltmaları açılır
    /// ("b&o" → Bang & Olufsen). Sıra: adın tamamı eşleşen, kısaltmanın açılımıyla eşleşen, adı aramayla
    /// başlayan, geri kalan; aynı adda AutoEq'in önceliğiyle (önerilen önce). En çok `limit` sonuç.
    pub fn search(&self, query: &str, limit: usize) -> Vec<HeadphonePreset> {
        // Her sözcük: kendisi ve (varsa) marka kısaltmasının açılımları.
        let tokens: Vec<(String, &'static [&'static str])> = query
            .split_whitespace()
            .map(compact)
            .filter(|t| !t.is_empty())
            .map(|t| {
                let expanded = aliases(&t);
                (t, expanded)
            })
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        let whole = compact(query);
        let mut found: Vec<(u8, usize)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                tokens.iter().all(|(t, expanded)| {
                    e.key.contains(t.as_str()) || expanded.iter().any(|a| e.key.contains(a))
                })
            })
            .map(|(i, e)| {
                // Bir kısaltma açılımıyla eşleştiyse ("b&o" → Bang & Olufsen) kullanıcı o markayı
                // kastetmiştir: harfçe eşleşenlerden ("Bose") önce gelir.
                let by_alias = tokens
                    .iter()
                    .any(|(_, expanded)| expanded.iter().any(|a| e.key.contains(a)));
                let (first, first_expanded) = &tokens[0];
                let score = if e.key == whole {
                    0
                } else if by_alias {
                    1
                } else if e.key.starts_with(first.as_str())
                    || first_expanded.iter().any(|a| e.key.starts_with(a))
                {
                    2
                } else {
                    3
                };
                (score, i)
            })
            .collect();
        found.sort_by(|(sa, a), (sb, b)| {
            let (ea, eb) = (&self.entries[*a], &self.entries[*b]);
            sa.cmp(sb)
                .then_with(|| ea.key.len().cmp(&eb.key.len()))
                .then_with(|| ea.key.cmp(&eb.key))
                .then_with(|| ea.rank.cmp(&eb.rank))
                .then_with(|| ea.source.cmp(&eb.source))
        });
        found
            .into_iter()
            .take(limit)
            .map(|(_, i)| {
                let e = &self.entries[i];
                HeadphonePreset {
                    id: u32::try_from(i).unwrap_or(u32::MAX),
                    name: e.name.clone(),
                    source: e.source.clone(),
                    rig: e.rig.clone(),
                    form: e.form.clone(),
                    target: e.target.map(str::to_owned),
                    recommended: e.recommended,
                }
            })
            .collect()
    }

    /// Arayüzün sayfası: en çok `limit` sonuç ve daha fazlası olup olmadığı.
    pub fn search_page(&self, query: &str, limit: usize) -> HeadphoneSearchResult {
        let mut presets = self.search(query, limit.saturating_add(1));
        let truncated = presets.len() > limit;
        presets.truncate(limit);
        HeadphoneSearchResult { presets, truncated }
    }

    /// Aramadan seçilen profil, uygulanmaya hazır. Sıra numarası, ad, kaynak, düzenek ve biçim
    /// aramanın verdiğiyle aynı olmalı: arada paket değiştiyse başka ölçüm uygulanmaz.
    pub fn profile_of(&self, preset: &HeadphonePreset) -> Result<HeadphoneProfile, PackageError> {
        let entry = usize::try_from(preset.id)
            .ok()
            .and_then(|i| self.entries.get(i))
            .filter(|e| {
                e.name == preset.name
                    && e.source == preset.source
                    && e.rig == preset.rig
                    && e.form == preset.form
            })
            .ok_or(PackageError::Changed)?;
        HeadphoneProfile::parse(&entry.eq, &format!("{} ({})", entry.name, entry.source))
            .map_err(|e| bad_profile(&entry.name, &e.to_string()))
    }
}

fn bad_profile(name: &str, reason: &str) -> PackageError {
    PackageError::BadProfile {
        name: name.to_owned(),
        reason: reason.to_owned(),
    }
}

/// Boş olmayan, kısa, denetim karaktersiz tek satır.
fn plain_text(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_TEXT_CHARS
        && !text.chars().any(char::is_control)
}

/// Aramanın anahtarı: [`search_key`] (Türkçe harfler ve aksanlar sade, küçük harf), yalnızca harf
/// ve rakam kalır.
fn compact(text: &str) -> String {
    search_key(text)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Adda aynen geçmeyen marka kısaltmaları (adda geçenler zaten bulunur: "senn", "beyer", "ath").
fn aliases(token: &str) -> &'static [&'static str] {
    match token {
        "bo" => &["bangolufsen"],
        "bw" => &["bowerswilkins"],
        "ue" => &["ultimateears"],
        "ak" => &["astellkern"],
        "ss" => &["steelseries"],
        "bd" => &["beyerdynamic"],
        _ => &[],
    }
}

/// AutoEq'in klasör adından düzenek ve biçim: "GRAS 43AG-7 over-ear" → ("GRAS 43AG-7", "over-ear")
/// (AutoEq'in `ResultPath`'i gibi).
fn split_group(group: &str) -> (String, String) {
    for form in ["over-ear", "in-ear", "earbud"] {
        if let Some(rig) = group.trim().strip_suffix(form) {
            return (rig.trim().to_owned(), form.to_owned());
        }
    }
    (group.trim().to_owned(), String::new())
}

/// AutoEq'in kaynak önceliği, en doğrudan en aza (AutoEq `dbtools/update_result_indexes.py`,
/// `ResultPath.priorities`; MIT). Aynı kulaklığın birden çok ölçümü varsa AutoEq "önerilen" listesine
/// bunların ilkini koyar.
const PRIORITY: &[(&str, &str)] = &[
    ("oratory1990", "over-ear"),
    ("crinacle", "GRAS 43AG-7 over-ear"),
    ("Kuulokenurkka", "over-ear"),
    ("Super Review", "over-ear"),
    ("Auriculares Argentina", "over-ear"),
    ("kr0mka", "over-ear"),
    ("Filk", "over-ear"),
    ("RikudouGoku", "over-ear"),
    ("Regan Cipher", "over-ear"),
    ("Rtings", "Bruel & Kjaer 5128 over-ear"),
    ("HypetheSonics", "over-ear"),
    ("Rtings", "HMS II.3 over-ear"),
    ("Innerfidelity", "over-ear"),
    ("Headphone.com Legacy", "over-ear"),
    ("crinacle", "EARS + 711 over-ear"),
    ("oratory1990", "in-ear"),
    ("HypetheSonics", "GRAS RA0045 in-ear"),
    ("crinacle", "711 in-ear"),
    ("Super Review", "in-ear"),
    ("freeryder05", "in-ear"),
    ("Harpo", "in-ear"),
    ("kr0mka", "in-ear"),
    ("Fahryst", "in-ear"),
    ("RikudouGoku", "in-ear"),
    ("Hi End Portable", "in-ear"),
    ("Bakkwatan", "in-ear"),
    ("Auriculares Argentina", "in-ear"),
    ("ToneDeafMonk", "in-ear"),
    ("Ted's Squig Hoard", "in-ear"),
    ("Regan Cipher", "in-ear"),
    ("Kazi", "in-ear"),
    ("Jaytiss", "in-ear"),
    ("DHRME", "in-ear"),
    ("Filk", "in-ear"),
    ("Rtings", "Bruel & Kjaer 5128 in-ear"),
    ("crinacle", "Bruel & Kjaer 4620 in-ear"),
    ("HypetheSonics", "Bruel & Kjaer 5128 in-ear"),
    ("Rtings", "HMS II.3 in-ear"),
    ("Innerfidelity", "in-ear"),
    ("Headphone.com Legacy", "in-ear"),
    ("oratory1990", "earbud"),
    ("HypetheSonics", "earbud"),
    ("Rtings", "Bruel & Kjaer 5128 earbud"),
    ("Super Review", "earbud"),
    ("kr0mka", "earbud"),
    ("Regan Cipher", "earbud"),
    ("Kazi", "earbud"),
    ("Innerfidelity", "earbud"),
    ("Rtings", "HMS II.3 earbud"),
    ("Headphone.com Legacy", "earbud"),
];

fn rank(source: &str, group: &str) -> usize {
    PRIORITY
        .iter()
        .position(|(s, g)| *s == source && *g == group)
        .unwrap_or(PRIORITY.len())
}

/// AutoEq'in hazır sonuçları üretirken bu kaynak ve düzenek için kullandığı hedef eğri (AutoEq
/// `dbtools/db.ipynb`, `update_results(...)` satırları). "without bass" hedeflerine AutoEq
/// 105 Hz'te bas rafı geri ekler (`DEFAULT_BASS_BOOST_GAINS`, kulak üstünde 6 dB): sonuç Harman
/// eğrisinin bas dahil hâline yakındır; etikette "bassız" yazılmaz.
fn target_label(source: &str, form: &str, rig: &str) -> Option<&'static str> {
    const HARMAN_OVER: &str = "Harman kulak üstü 2018";
    const AUTOEQ_IN: &str = "AutoEq kulak içi";
    const JM1: &str = "JM-1 + Harman tiz";
    const LMG: &str = "LMG 5128";
    Some(match (source, form, rig) {
        ("crinacle", "in-ear", "Bruel & Kjaer 4620") => JM1,
        ("crinacle", "in-ear", "711") => AUTOEQ_IN,
        ("crinacle", "over-ear", _) => HARMAN_OVER,
        ("Rtings", "over-ear", "Bruel & Kjaer 5128") => LMG,
        ("Rtings", "in-ear", "Bruel & Kjaer 5128") => JM1,
        ("Rtings", "earbud", "Bruel & Kjaer 5128") => LMG,
        ("Rtings" | "Innerfidelity" | "Headphone.com Legacy", "over-ear", _) => HARMAN_OVER,
        ("Rtings" | "Innerfidelity" | "Headphone.com Legacy", "in-ear" | "earbud", _) => AUTOEQ_IN,
        ("HypetheSonics", "over-ear" | "earbud", _) => LMG,
        ("HypetheSonics", "in-ear", "Bruel & Kjaer 5128") => JM1,
        ("HypetheSonics", "in-ear", "GRAS RA0045") => HARMAN_OVER,
        ("oratory1990", "in-ear" | "earbud", _) => AUTOEQ_IN,
        ("Regan Cipher" | "Super Review", "earbud", _) => HARMAN_OVER,
        (_, "over-ear", "") => HARMAN_OVER,
        (_, "in-ear" | "earbud", "") => AUTOEQ_IN,
        _ => return None,
    })
}

/// AutoEq klasöründen paket: verilen klasör, onun `results/`'ı ya da bir alt klasörünün `results/`'ı
/// (ZIP'ten çıkan "AutoEq-master" klasörünün üstü seçildiyse). Okunamayan, çok uzun ya da ParametricEQ
/// olarak ayrıştırılamayan profil atlanır; ikinci değer atlananların sayısı.
pub fn build_from_autoeq(dir: &Path) -> Result<(PackageFile, usize), PackageError> {
    for results in candidate_results(dir) {
        let (profiles, skipped) = collect_profiles(&results)?;
        if !profiles.is_empty() {
            let file = PackageFile {
                format: FORMAT.to_owned(),
                version: VERSION,
                source_commit: None,
                profiles,
            };
            return Ok((file, skipped));
        }
    }
    Err(PackageError::NoProfiles)
}

fn candidate_results(dir: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![dir.join("results"), dir.to_path_buf()];
    if let Ok(children) = std::fs::read_dir(dir) {
        let mut nested: Vec<PathBuf> = children
            .filter_map(Result::ok)
            .map(|c| c.path().join("results"))
            .filter(|p| p.is_dir())
            .collect();
        nested.sort();
        candidates.extend(nested);
    }
    candidates.retain(|p| p.is_dir());
    candidates
}

/// Klasörün alt klasörleri, adlarına göre sıralı (paket her makinede aynı sırada çıksın).
fn subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut dirs: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    dirs
}

fn collect_profiles(results: &Path) -> Result<(Vec<RawProfile>, usize), PackageError> {
    let mut profiles = Vec::new();
    let mut skipped = 0;
    for (source, source_dir) in subdirs(results) {
        for (group, group_dir) in subdirs(&source_dir) {
            for (name, name_dir) in subdirs(&group_dir) {
                let file = name_dir.join(format!("{name}{PROFILE_SUFFIX}"));
                if !file.is_file() {
                    continue;
                }
                let eq = read_limited(&file, MAX_EQ_BYTES as u64)
                    .ok()
                    .and_then(|bytes| String::from_utf8(bytes).ok());
                let valid = |eq: &String| {
                    plain_text(&source)
                        && plain_text(&group)
                        && plain_text(&name)
                        && HeadphoneProfile::parse(eq, &name).is_ok()
                };
                match eq {
                    Some(eq) if valid(&eq) => profiles.push(RawProfile {
                        source: source.clone(),
                        group: group.clone(),
                        name,
                        eq,
                    }),
                    _ => skipped += 1,
                }
                if profiles.len() > MAX_PROFILES {
                    return Err(PackageError::TooManyProfiles);
                }
            }
        }
    }
    Ok((profiles, skipped))
}

/// Dosyayı en çok `limit` bayt okur; daha uzunsa hata (okurken büyüyen dosya da).
fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, PackageError> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(PackageError::TooLarge);
    }
    Ok(bytes)
}

/// Kurulumları sıraya koyan kilit.
static INSTALLING: Mutex<()> = Mutex::new(());

/// `source`'u (AutoEq klasörü ya da paket dosyası) `dir` klasörüne kulaklık paketi olarak kurar.
/// Kurulu paketin yerine geçer; kaynak paket değilse kurulu olana dokunulmaz. İkinci değer klasörden
/// kurulumda atlanan profil sayısı.
pub fn install(source: &Path, dir: &Path) -> Result<(Package, usize), PackageError> {
    let _turn = INSTALLING.lock().unwrap_or_else(PoisonError::into_inner);
    let (file, skipped) = if source.is_dir() {
        build_from_autoeq(source)?
    } else {
        let bytes = read_limited(source, MAX_PACKAGE_BYTES)?;
        let package = Package::from_bytes(&bytes)?;
        // Dosya tam denetlendi; aynı baytlar yazılır (sahibinin dosyasıyla bire bir).
        std::fs::create_dir_all(dir)?;
        crate::atomic_file::write(&dir.join(PACKAGE_FILE), &bytes)?;
        return Ok((package, 0));
    };
    let package = Package::from_file(file.clone(), Check::Quick)?;
    let bytes = serde_json::to_vec(&file).map_err(|e| PackageError::Io(e.into()))?;
    std::fs::create_dir_all(dir)?;
    crate::atomic_file::write(&dir.join(PACKAGE_FILE), &bytes)?;
    Ok((package, skipped))
}

/// Kurulu paketi siler (yoksa bir şey yapmaz). Klasördeki başka dosyalara dokunmaz. Uygulanmış kulaklık
/// düzeltmesi pakete bağlı değildir (profil ayarlarda kendi başına durur): kaldırınca o düzeltme aynen
/// çalışmaya devam eder, yalnızca arama kapanır.
pub fn uninstall(dir: &Path) -> Result<(), PackageError> {
    let _turn = INSTALLING.lock().unwrap_or_else(PoisonError::into_inner);
    match std::fs::remove_file(dir.join(PACKAGE_FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Kurulu paketi açar; yoksa `None`.
pub fn load(dir: &Path) -> Result<Option<Package>, PackageError> {
    let path = dir.join(PACKAGE_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = read_limited(&path, MAX_PACKAGE_BYTES)?;
    Package::parse_bytes(&bytes, Check::Quick).map(Some)
}

/// Komutların paylaştığı, bir kez açılan paket. Klasör yoksa (veri klasörü bulunamadı) her işlem
/// anlaşılır hata verir.
pub struct PackageCache {
    dir: Result<PathBuf, String>,
    state: Mutex<Option<Loaded>>,
}

#[derive(Clone)]
enum Loaded {
    Missing,
    Ready(Arc<Package>),
    Broken(String),
}

impl PackageCache {
    /// `data_dir`: büyük veri klasörü (paket onun `kulaklik-paketi/` alt klasöründe).
    pub fn new(data_dir: Result<PathBuf, String>) -> Self {
        Self {
            dir: data_dir.map(|d| d.join(PACKAGE_DIR)),
            state: Mutex::new(None),
        }
    }

    fn dir(&self) -> Result<&Path, String> {
        self.dir.as_deref().map_err(Clone::clone)
    }

    fn loaded(&self) -> Result<Loaded, String> {
        let dir = self.dir()?;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(loaded) = state.as_ref() {
            return Ok(loaded.clone());
        }
        let loaded = match load(dir) {
            Ok(Some(package)) => Loaded::Ready(Arc::new(package)),
            Ok(None) => Loaded::Missing,
            Err(e) => Loaded::Broken(e.to_string()),
        };
        *state = Some(loaded.clone());
        Ok(loaded)
    }

    pub fn info(&self) -> Result<HeadphonePackageInfo, String> {
        Ok(match self.loaded()? {
            Loaded::Ready(package) => package.info(0),
            Loaded::Missing => HeadphonePackageInfo::default(),
            Loaded::Broken(problem) => HeadphonePackageInfo {
                problem: Some(problem),
                ..HeadphonePackageInfo::default()
            },
        })
    }

    /// Kurulu paket; kurulu değilse ya da açılamadıysa hata.
    pub fn package(&self) -> Result<Arc<Package>, String> {
        match self.loaded()? {
            Loaded::Ready(package) => Ok(package),
            Loaded::Missing => Err(PackageError::NotInstalled.to_string()),
            Loaded::Broken(problem) => Err(problem),
        }
    }

    /// Kurar; bellekteki paket aynı kilit altında değişir (iki kurulum yarışırsa bellek diskte
    /// kalanı gösterir). Kurulum sürerken arama bekler.
    pub fn install(&self, source: &Path) -> Result<HeadphonePackageInfo, String> {
        let dir = self.dir()?;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (package, skipped) = install(source, dir).map_err(|e| e.to_string())?;
        let info = package.info(skipped);
        *state = Some(Loaded::Ready(Arc::new(package)));
        Ok(info)
    }

    /// Kaldırır (bkz. [`uninstall`]); bellekteki durum aynı kilit altında "kurulu değil" olur.
    pub fn uninstall(&self) -> Result<HeadphonePackageInfo, String> {
        let dir = self.dir()?;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        uninstall(dir).map_err(|e| e.to_string())?;
        *state = Some(Loaded::Missing);
        Ok(HeadphonePackageInfo::default())
    }
}

#[cfg(test)]
mod tests;
