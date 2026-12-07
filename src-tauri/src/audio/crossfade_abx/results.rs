//! Kör geçiş testinin sonuç dosyası ve özeti: yalnızca bu bilgisayarda, uygulama veri
//! klasöründe bir JSON (`gecis-testi.json`); ağa hiçbir şey gitmez.
//!
//! Her yanıtlanan çift bir kayıttır (hangi çift, akıllı geçiş hangi etikette, tercih, süre,
//! plan). Planı yapılamayan çift (`Safe`) tercih sorulmadan ayrıca kaydedilir: "akıllı ile düz
//! aynı" denemesi sayılmaz, özete girmez; aynı çift bir kez kaydedilir. Kayıt bölünmez yazılır
//! (`atomic_file`). Okunamayan (bozuk) dosyanın üstüne yazılmaz: önce `.bozuk-<zaman>` adıyla
//! kenara alınır. Daha yeni bir sürümün yazdığı dosyaya hiç dokunulmaz. Okuma-değiştirme-yazma
//! süreç içinde tek sıradadır ([`UPDATE_LOCK`]): aynı anda iki kayıt eklense de biri kaybolmaz.
//!
//! Tekrarlar: aynı (giden, gelen, tür) çifti yeniden kurulup yanıtlanabilir (kayıt tutulur), ama
//! özette yalnızca ilk yanıt sayılır; aynı çiftin tekrarları bağımsız deneme değildir (dinleyici
//! geçişi hatırlar), sayılsaydı binom p iyimser çıkardı. Tekrarlar ayrıca sayılır.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::{ComparisonKind, PairLabel};
use crate::audio::abx::binomial_tail;

/// Dosya biçiminin sürümü.
pub const RESULTS_VERSION: u32 = 1;
/// Sonuç dosyasının adı (uygulama veri klasöründe).
pub const RESULTS_FILE_NAME: &str = "gecis-testi.json";
/// Bir karşılaştırma türünde bu kadar çift kaydedilmeden özet dinleyiciye gösterilmez (ara sonuç
/// görülüp tercih etkilenmesin). Oturumun boyu sabit değildir: özet her zaman kaç çift yapıldığını
/// ve p değerini verir, eşikler ([`THRESHOLDS`]) yalnızca bilgidir.
pub const REVEAL_PAIRS: usize = 20;
/// Eşitlemeden önce iki çizimin farklı bölümündeki ses yüksekliği farkı bundan büyükse çift
/// "düzey ipucu" diye işaretlenir (dB). Geniş bantlı seste duyulabilen en küçük düzey farkı
/// yaklaşık 0,5–1 dB'dir; alt sınır seçildi ki ipucu olabilecek her çift görünsün.
pub const LEVEL_CUE_DB: f64 = 0.5;

/// Bilgi olarak gösterilen eşikler, karşılaştırma türüne göre. Akıllı ↔ düz (M4a): 20 çiftte
/// ≥ 15 hedef (binom p ≈ 0,021), 30 çiftte (S-K5, iki gün; güç 0,89) ≥ 20 (p ≈ 0,049); öldürme
/// sayısı yok (plan: "düz yeğleniyorsa P4–P6'ya dönülür", sayı belirlenmedi). Bas takası ↔
/// takassız (P5'in öldürme ölçütü): 20 çiftte < 12 ise bas takası varsayılan olmaz, ≥ 15 hedef.
pub fn thresholds(kind: ComparisonKind) -> &'static [Threshold] {
    const FLAT: [Threshold; 2] = [
        Threshold {
            pairs: 20,
            kill_below: None,
            target_at_least: 15,
        },
        Threshold {
            pairs: 30,
            kill_below: None,
            target_at_least: 20,
        },
    ];
    const SWAP: [Threshold; 1] = [Threshold {
        pairs: 20,
        kill_below: Some(12),
        target_at_least: 15,
    }];
    // Zaman germe (P6, SONUC.md §6 Test 2): 20'de ≥ 15 germe yeğleniyor (p ≈ 0,021); 20'de ≤ 5, yani
    // varispeed 20'de ≥ 15 yeğleniyorsa (aynı p) germe ürüne girmez (P6 öldürme maddesi). Arası
    // "fark gösterilemedi": germe programda kalır, varsayılan olmaz.
    const STRETCH: [Threshold; 1] = [Threshold {
        pairs: 20,
        kill_below: Some(6),
        target_at_least: 15,
    }];
    match kind {
        ComparisonKind::SmartVsFlat => &FLAT,
        ComparisonKind::StretchVsVarispeed => &STRETCH,
        // Çıkış efekti de bas takası gibi: tercih edilmezse varsayılan olmaz.
        ComparisonKind::BassSwapVsNoSwap
        | ComparisonKind::SweepVsPlain
        | ComparisonKind::EchoVsPlain => &SWAP,
    }
}

/// Sonuç dosyasının okuma-değiştirme-yazmasını süreç içinde sıraya koyar (oynatıcının kilidinden
/// ayrı; yalnızca dosya işi sırasında tutulur, ses yoluyla ilgisi yoktur).
static UPDATE_LOCK: Mutex<()> = Mutex::new(());

/// Planın türü (kayıt için).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanKind {
    /// Vuruş ve cümle hizalı planlı geçiş (P4b).
    Aligned,
    /// Plan yapılamadı: oynatıcı bu çiftte düz geçiş yapardı.
    Safe,
}

/// Çiftin planı: neyin dinletildiği yeniden üretilebilsin diye.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanRecord {
    pub kind: PlanKind,
    pub out_at_secs: f64,
    pub in_at_secs: f64,
    pub overlap_secs: f64,
    pub bars: u32,
    pub varispeed: f64,
    pub reason: String,
}

/// Yanıtlanan bir çift.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRecord {
    /// Neyin neyle karşılaştırıldığı.
    pub kind: ComparisonKind,
    pub outgoing: PathBuf,
    pub incoming: PathBuf,
    pub plan: PlanRecord,
    /// Akıllı çizimde bas takası açık mıydı (oynatıcının varsayılanı).
    pub bass_swap: bool,
    /// Karşı çizimin örtüşmesi (saniye): düz geçişte 5, bas takasısız planlıda planınki.
    pub baseline_overlap_secs: f64,
    /// Etiket atamasının tohumu: akıllı geçişin etiketi `label_for_seed(seed)`'dir.
    pub seed: u64,
    /// Akıllı geçişin etiketi ("1" ya da "2"); karşı çizim ötekidir.
    pub smart_label: PairLabel,
    /// Dinleyicinin tercihi.
    pub preference: PairLabel,
    /// Çift kurulduktan yanıta kadar geçen süre (saniye).
    pub decision_secs: f64,
    /// Dinletilen bölümün uzunluğu (saniye; iki çizimde aynı).
    pub clip_secs: f64,
    /// İki çizimin farklı bölümünde akıllının karşı çizimden ne kadar yüksek olduğu (dB, LUFS
    /// farkı). Dinletilen çizimlere kazanç uygulanmaz (bkz. `crossfade_abx` modül başı); fark
    /// [`LEVEL_CUE_DB`]'yi aşarsa çift "düzey ipucu" sayılır.
    pub level_diff_db: f64,
    /// Kayıt zamanı (Unix saniyesi).
    pub recorded_at: u64,
    /// "Şarkıları tanıyor muydun?" (aşinalık yanlılığı; `SECIM-ARASTIRMASI.md`): yanıtlanmadıysa
    /// `None`. Eski kayıtlarda yoktur.
    #[serde(default)]
    pub familiar: Option<bool>,
}

impl PairRecord {
    /// Akıllı geçiş mi seçildi?
    pub fn smart_preferred(&self) -> bool {
        self.preference == self.smart_label
    }

    /// İki çizimin düzey farkı duyulabilir mi (tercihi düzey belirlemiş olabilir)?
    pub fn level_cue(&self) -> bool {
        self.level_diff_db.abs() > LEVEL_CUE_DB
    }
}

/// Planı yapılamadığı için dinletilmeyen çift.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPair {
    pub outgoing: PathBuf,
    pub incoming: PathBuf,
    /// Planlayıcının gerekçesi.
    pub reason: String,
    pub recorded_at: u64,
}

/// Sonuç dosyasının içeriği.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultsFile {
    pub version: u32,
    #[serde(default)]
    pub trials: Vec<PairRecord>,
    #[serde(default)]
    pub skipped: Vec<SkippedPair>,
}

impl Default for ResultsFile {
    fn default() -> Self {
        Self {
            version: RESULTS_VERSION,
            trials: Vec::new(),
            skipped: Vec::new(),
        }
    }
}

/// Sonuç dosyasının okunması ya da yazılması başarısız.
#[derive(Debug, thiserror::Error)]
pub enum ResultsError {
    #[error("sonuç dosyası okunamadı ya da yazılamadı: {0}")]
    Io(#[from] std::io::Error),
    /// JSON değil ya da biçimi tanınmıyor.
    #[error("sonuç dosyası bozuk: {0}")]
    Corrupt(String),
    /// Daha yeni bir Lyraska sürümü yazmış: dokunulmaz (eski sürüm alanlarını silebilirdi).
    #[error("sonuç dosyası daha yeni bir sürümle yazılmış (sürüm {0}); dosyaya dokunulmadı")]
    Newer(u32),
}

/// Dosyayı okur. Dosya yoksa boş sonuç; bozuksa [`ResultsError::Corrupt`] (dosyaya dokunmaz).
pub fn read(path: &Path) -> Result<ResultsFile, ResultsError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ResultsFile::default())
        }
        Err(error) => return Err(error.into()),
    };
    // Önce yalnızca sürüm: daha yeni bir biçimin alanları bu sürümde tanınmasa da "bozuk"
    // sayılıp kenara alınmasın.
    #[derive(Deserialize)]
    struct VersionOnly {
        version: u32,
    }
    let version = serde_json::from_str::<VersionOnly>(&text)
        .map_err(|e| ResultsError::Corrupt(e.to_string()))?
        .version;
    if version > RESULTS_VERSION {
        return Err(ResultsError::Newer(version));
    }
    if version == 0 {
        return Err(ResultsError::Corrupt("sürüm 0".to_owned()));
    }
    serde_json::from_str(&text).map_err(|e| ResultsError::Corrupt(e.to_string()))
}

/// Okunamayan dosyayı `<ad>.bozuk-<zaman>` adıyla kenara alır (aynı adda varsa sayı eklenir);
/// yeni adı döner.
fn move_aside(path: &Path, now: u64) -> std::io::Result<PathBuf> {
    for n in 0u32.. {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".bozuk-{now}"));
        if n > 0 {
            name.push(format!("-{n}"));
        }
        let target = PathBuf::from(name);
        if !target.exists() {
            std::fs::rename(path, &target)?;
            return Ok(target);
        }
    }
    Err(std::io::Error::other("kenara alma adı bulunamadı"))
}

/// Dosyayı okuyup `change` ile değiştirir ve bölünmez yazar. Bozuk dosya önce kenara alınır
/// (günlüğe yazılır); daha yeni sürümün dosyasına dokunulmaz.
/// `change` dosyayı değiştirmediyse (`false`) yazılmaz.
fn update(
    path: &Path,
    now: u64,
    change: impl FnOnce(&mut ResultsFile) -> bool,
) -> Result<ResultsFile, ResultsError> {
    // Zehirlenmiş kilit (başka bir iş parçacığı yazarken çöktü) yine kullanılır: dosya bölünmez
    // yazıldığı için yarım kalmış olamaz.
    let _guard = UPDATE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut file = match read(path) {
        Ok(file) => file,
        Err(ResultsError::Corrupt(reason)) => {
            let moved = move_aside(path, now)?;
            crate::diagnostics::error(&format!(
                "Kör geçiş testinin sonuç dosyası okunamadı ({reason}); {} olarak saklandı, yeni \
                 dosya açıldı",
                moved.display()
            ));
            ResultsFile::default()
        }
        Err(error) => return Err(error),
    };
    if !change(&mut file) {
        return Ok(file);
    }
    file.version = RESULTS_VERSION;
    let json =
        serde_json::to_vec_pretty(&file).map_err(|e| ResultsError::Corrupt(e.to_string()))?;
    crate::atomic_file::write(path, &json)?;
    Ok(file)
}

/// Yanıtlanan çifti dosyaya ekler.
pub fn append_trial(path: &Path, record: PairRecord) -> Result<ResultsFile, ResultsError> {
    let now = record.recorded_at;
    update(path, now, |file| {
        file.trials.push(record);
        true
    })
}

/// Planı yapılamayan çifti dosyaya ekler; aynı (giden, gelen) zaten kayıtlıysa eklemez.
pub fn append_skipped(path: &Path, skipped: SkippedPair) -> Result<ResultsFile, ResultsError> {
    let now = skipped.recorded_at;
    update(path, now, |file| {
        let known = file
            .skipped
            .iter()
            .any(|s| s.outgoing == skipped.outgoing && s.incoming == skipped.incoming);
        if !known {
            file.skipped.push(skipped);
        }
        !known
    })
}

/// Bilgi olarak gösterilen bir eşik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Threshold {
    pub pairs: usize,
    /// Akıllı tercih bundan azsa öldürme (bas takası varsayılan olmaz); yoksa tanımsız.
    pub kill_below: Option<usize>,
    /// Hedef: en az bu kadar akıllı tercih.
    pub target_at_least: usize,
}

/// Bir karşılaştırma türünün sonucu.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct KindSummary {
    pub kind: ComparisonKind,
    /// Kaydedilen farklı çiftler (her çiftin ilk yanıtı) ve onlarda akıllının seçildiği.
    pub pairs: usize,
    pub smart_preferred: usize,
    /// Rastgele tercihle en az bu kadar akıllı tercih olasılığı (tek yönlü binom, H0: p = 1/2;
    /// yalnızca ilk yanıtlarla).
    pub p_value: f64,
    /// Aynı çiftin sonraki yanıtları (özete ve p değerine girmez).
    pub repeats: usize,
    /// Sayılan çiftlerden düzey farkı duyulabilir olanlar ([`LEVEL_CUE_DB`]).
    pub level_cues: usize,
    /// Sayılan çiftlerden dinleyicinin şarkıları tanıdığını söyledikleri.
    pub familiar: usize,
    /// Bu türün bilgi olarak eşikleri.
    pub thresholds: Vec<Threshold>,
    /// Bu türde dosyada kayıtlı bütün farklı çiftler. Dinleyiciye giden özette `pairs` eşik
    /// noktasında donar (ilk 20, sonra ilk 30 çift); bu sayı ise her yanıtta artar (tercih
    /// taşımaz).
    pub recorded_pairs: usize,
    /// Gösterilen sonucun yenileneceği bir sonraki eşik (ör. 30); yoksa `None`.
    pub next_reveal: Option<usize>,
}

/// Sonuçların özeti: her karşılaştırma türü ayrı.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CrossfadeSummary {
    pub kinds: Vec<KindSummary>,
    /// Planı yapılamadığı için dinletilmeyen çiftler.
    pub skipped: usize,
}

/// Bir türün özeti: her (giden, gelen) çiftinin yalnızca ilk yanıtı sayılır. Ölçüm ve devir
/// içindir (donmaz); dinleyiciye giden [`revealed`].
pub fn summarize_kind(file: &ResultsFile, kind: ComparisonKind) -> KindSummary {
    summarize_prefix(file, kind, None)
}

/// Bir türün kayıtlı farklı çift sayısı.
fn distinct_pairs(file: &ResultsFile, kind: ComparisonKind) -> usize {
    file.trials
        .iter()
        .filter(|t| t.kind == kind)
        .map(|t| (&t.outgoing, &t.incoming))
        .collect::<HashSet<_>>()
        .len()
}

/// Gösterilen sonucun donduğu noktalar: türün eşiklerinin çift sayıları (en küçüğü
/// [`REVEAL_PAIRS`]), sıralı.
fn checkpoints(kind: ComparisonKind) -> Vec<usize> {
    let mut points: Vec<usize> = thresholds(kind)
        .iter()
        .map(|t| t.pairs)
        .chain([REVEAL_PAIRS])
        .filter(|&p| p >= REVEAL_PAIRS)
        .collect();
    points.sort_unstable();
    points.dedup();
    points
}

/// Bir türün, kayıt sırasıyla ilk `limit` farklı çiftinin özeti (`None`: hepsi). Sınıra
/// ulaşılınca sonraki kayıtlar (tekrarlar dahil) okunmaz: özet o noktada donar.
fn summarize_prefix(file: &ResultsFile, kind: ComparisonKind, limit: Option<usize>) -> KindSummary {
    let mut seen = HashSet::new();
    let (mut firsts, mut repeats) = (Vec::new(), 0);
    for trial in file.trials.iter().filter(|t| t.kind == kind) {
        if limit.is_some_and(|n| firsts.len() >= n) {
            break;
        }
        if seen.insert((&trial.outgoing, &trial.incoming)) {
            firsts.push(trial);
        } else {
            repeats += 1;
        }
    }
    let smart = firsts.iter().filter(|t| t.smart_preferred()).count();
    KindSummary {
        kind,
        pairs: firsts.len(),
        smart_preferred: smart,
        p_value: binomial_tail(smart, firsts.len()),
        repeats,
        level_cues: firsts.iter().filter(|t| t.level_cue()).count(),
        familiar: firsts.iter().filter(|t| t.familiar == Some(true)).count(),
        thresholds: thresholds(kind).to_vec(),
        recorded_pairs: distinct_pairs(file, kind),
        next_reveal: None,
    }
}

/// Dosyanın özeti.
pub fn summarize(file: &ResultsFile) -> CrossfadeSummary {
    CrossfadeSummary {
        kinds: ComparisonKind::ALL
            .iter()
            .map(|&kind| summarize_kind(file, kind))
            .collect(),
        skipped: file.skipped.len(),
    }
}

/// Dinleyiciye gösterilebilen özet: yalnızca [`REVEAL_PAIRS`] çifte ulaşmış türler (öteki türün
/// ara sonucu görülüp o türdeki tercih etkilenmesin). Her türün sonucu eşik noktalarında donar
/// ([`checkpoints`]: ilk 20 çift, eşiği varsa ilk 30): aradaki her yanıt sayıyı değiştirseydi,
/// iki bakış arasındaki fark az önce yanıtlanan çiftte akıllının etiketini söylerdi. Aradaki
/// yanıtlar kayda yazılır, özete bir sonraki eşikte girer. Hiçbiri ulaşmadıysa `None`.
pub fn revealed(file: &ResultsFile) -> Option<CrossfadeSummary> {
    let kinds: Vec<KindSummary> = ComparisonKind::ALL
        .iter()
        .filter_map(|&kind| {
            let recorded = distinct_pairs(file, kind);
            let points = checkpoints(kind);
            let frozen = points.iter().copied().filter(|&p| p <= recorded).max()?;
            Some(KindSummary {
                next_reveal: points.iter().copied().find(|&p| p > recorded),
                ..summarize_prefix(file, kind, Some(frozen))
            })
        })
        .collect();
    (!kinds.is_empty()).then_some(CrossfadeSummary {
        kinds,
        skipped: file.skipped.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    fn record(smart: PairLabel, preference: PairLabel, n: u64) -> PairRecord {
        PairRecord {
            kind: ComparisonKind::SmartVsFlat,
            outgoing: PathBuf::from(format!("/m/giden-{n}.flac")),
            incoming: PathBuf::from(format!("/m/gelen-{n}.flac")),
            plan: PlanRecord {
                kind: PlanKind::Aligned,
                out_at_secs: 100.0,
                in_at_secs: 8.0,
                overlap_secs: 30.0,
                bars: 16,
                varispeed: 1.01,
                reason: "16 ölçü".to_owned(),
            },
            bass_swap: true,
            baseline_overlap_secs: 5.0,
            seed: u64::MAX - n,
            smart_label: smart,
            preference,
            decision_secs: 12.5,
            clip_secs: 42.0,
            level_diff_db: 0.4,
            recorded_at: 1_700_000_000 + n,
            familiar: None,
        }
    }

    fn file_with(smart_wins: usize, total: usize) -> ResultsFile {
        ResultsFile {
            trials: (0..total)
                .map(|i| {
                    let pref = if i < smart_wins {
                        PairLabel::Two
                    } else {
                        PairLabel::One
                    };
                    record(PairLabel::Two, pref, i as u64)
                })
                .collect(),
            ..ResultsFile::default()
        }
    }

    #[test]
    fn ozet_cift_sayisi_ve_p_degeri_verir_oturum_boyu_sabit_degil() {
        for (wins, total) in [(15, 20), (14, 20), (20, 30), (19, 30), (3, 7), (0, 0)] {
            let s = summarize_kind(&file_with(wins, total), ComparisonKind::SmartVsFlat);
            assert_eq!((s.pairs, s.smart_preferred), (total, wins));
            assert_eq!(s.p_value, binomial_tail(wins, total));
        }
        // Eşiklerin gerekçesi: 20'de 15 ve 30'da 20 tek yönlü p < 0,05; 14/20 ve 19/30 değil.
        let p = |w, t| summarize_kind(&file_with(w, t), ComparisonKind::SmartVsFlat).p_value;
        assert!(p(15, 20) < 0.05 && p(14, 20) > 0.05);
        assert!(p(20, 30) < 0.05 && p(19, 30) > 0.05);
        let s = summarize(&ResultsFile::default());
        let t = &s.kinds[0].thresholds;
        assert_eq!(s.kinds[0].kind, ComparisonKind::SmartVsFlat);
        assert_eq!(
            (t[0].pairs, t[0].kill_below, t[0].target_at_least),
            (20, None, 15)
        );
        assert_eq!((t[1].pairs, t[1].target_at_least), (30, 20));
        // Öldürme sınırı yalnızca bas takası karşılaştırmasında.
        let t = &s.kinds[1].thresholds;
        assert_eq!(s.kinds[1].kind, ComparisonKind::BassSwapVsNoSwap);
        assert_eq!(
            (t.len(), t[0].pairs, t[0].kill_below, t[0].target_at_least),
            (1, 20, Some(12), 15)
        );
    }

    #[test]
    fn germenin_esigi_20de_15_varispeed_yeglenirse_oldurur() {
        // SONUC.md §6 Test 2: 20'de ≥ 15 germe yeğleniyor; ≤ 5 (varispeed 20'de ≥ 15) germe ürüne
        // girmez. Öldürme eşiği hedefin aynası: iki yönde aynı anlamlılık (p ≈ 0,021).
        let t = thresholds(ComparisonKind::StretchVsVarispeed);
        assert_eq!(
            (t.len(), t[0].pairs, t[0].kill_below, t[0].target_at_least),
            (1, 20, Some(6), 15)
        );
        let kill = t[0].kill_below.unwrap();
        assert_eq!(kill - 1, t[0].pairs - t[0].target_at_least);
        assert_eq!(
            binomial_tail(t[0].pairs - (kill - 1), t[0].pairs),
            binomial_tail(t[0].target_at_least, t[0].pairs)
        );
    }

    #[test]
    fn ozet_her_karsilastirma_turu_icin_ayri() {
        let mut file = file_with(11, 20);
        file.trials.extend((0..10).map(|i| PairRecord {
            kind: ComparisonKind::BassSwapVsNoSwap,
            ..record(PairLabel::One, PairLabel::One, 100 + i)
        }));
        file.trials.extend((0..3).map(|i| PairRecord {
            kind: ComparisonKind::EchoVsPlain,
            ..record(PairLabel::Two, PairLabel::One, 200 + i)
        }));
        let s = summarize(&file);
        assert_eq!(s.kinds.len(), ComparisonKind::ALL.len());
        let of = |k| s.kinds.iter().find(|x| x.kind == k).unwrap().clone();
        let flat = of(ComparisonKind::SmartVsFlat);
        let swap = of(ComparisonKind::BassSwapVsNoSwap);
        let sweep = of(ComparisonKind::SweepVsPlain);
        let echo = of(ComparisonKind::EchoVsPlain);
        assert_eq!((flat.pairs, flat.smart_preferred), (20, 11));
        assert_eq!((swap.pairs, swap.smart_preferred), (10, 10));
        assert_eq!(swap.p_value, binomial_tail(10, 10));
        assert_eq!((sweep.pairs, sweep.smart_preferred), (0, 0));
        assert_eq!((echo.pairs, echo.smart_preferred), (3, 0));
        // Çıkış efektleri bas takası gibi: 20 çiftte < 12 ise varsayılan olmaz.
        for k in [sweep, echo] {
            assert_eq!(k.thresholds, swap.thresholds);
        }
    }

    #[test]
    fn atlanan_cift_ozete_girmez() {
        let mut file = file_with(15, 20);
        file.skipped.push(SkippedPair {
            outgoing: "/m/a".into(),
            incoming: "/m/b".into(),
            reason: "tempo uymuyor".to_owned(),
            recorded_at: 1,
        });
        let s = summarize(&file);
        assert_eq!(s.skipped, 1);
        assert_eq!(s.kinds[0].pairs, 20);
    }

    #[test]
    fn dosya_gidis_donus_ve_ekleme() {
        let dir = temp_path("gecis-testi-dosya").with_extension("");
        let path = dir.join(RESULTS_FILE_NAME);
        assert_eq!(read(&path).unwrap(), ResultsFile::default());
        append_trial(&path, record(PairLabel::One, PairLabel::Two, 1)).unwrap();
        append_skipped(
            &path,
            SkippedPair {
                outgoing: "/m/a".into(),
                incoming: "/m/b".into(),
                reason: "tempo uymuyor".to_owned(),
                recorded_at: 5,
            },
        )
        .unwrap();
        let file = append_trial(&path, record(PairLabel::Two, PairLabel::Two, 2)).unwrap();
        assert_eq!(read(&path).unwrap(), file);
        assert_eq!(file.trials.len(), 2);
        assert_eq!(file.skipped.len(), 1);
        assert_eq!(file.trials[0], record(PairLabel::One, PairLabel::Two, 1));
        // Büyük tohum (u64) bit bit korunur.
        assert_eq!(file.trials[1].seed, u64::MAX - 2);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": 1") && text.contains("\"smartLabel\": \"two\""));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn bozuk_dosya_kenara_alinir_veri_kaybolmaz() {
        let dir = temp_path("gecis-testi-bozuk").with_extension("");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(RESULTS_FILE_NAME);
        for broken in ["{yarım", "[]", "{\"trials\": []}", "{\"version\": 0}"] {
            std::fs::write(&path, broken).unwrap();
            assert!(
                matches!(read(&path), Err(ResultsError::Corrupt(_))),
                "{broken}"
            );
            // Okuma dosyaya dokunmaz.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        }
        std::fs::write(&path, "{yarım").unwrap();
        let file = append_trial(&path, record(PairLabel::One, PairLabel::One, 7)).unwrap();
        assert_eq!(file.trials.len(), 1);
        // Eski içerik bayt bayt kenarda.
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bozuk-"))
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), "{yarım");
        // İkinci bozulma ilk yedeğin üstüne yazmaz (aynı saniyede bile).
        std::fs::write(&path, "{yine").unwrap();
        append_trial(&path, record(PairLabel::One, PairLabel::One, 7)).unwrap();
        let count = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bozuk-"))
            .count();
        assert_eq!(count, 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn yeni_surumun_dosyasina_dokunulmaz() {
        let dir = temp_path("gecis-testi-yeni").with_extension("");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(RESULTS_FILE_NAME);
        let newer = "{\"version\": 2, \"trials\": [], \"yeniAlan\": 1}";
        std::fs::write(&path, newer).unwrap();
        assert!(matches!(read(&path), Err(ResultsError::Newer(2))));
        assert!(append_trial(&path, record(PairLabel::One, PairLabel::One, 1)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Gösterilen özet eşik noktalarında donar (bağımsız inceleme Ö1): 20 ile 30 arasındaki her
    /// yanıt sayıyı değiştirseydi, test kapanıp açılınca az önceki çiftte akıllının etiketi
    /// öğrenilirdi.
    #[test]
    fn gosterilen_ozet_esik_noktalarinda_donar() {
        let kind_of =
            |s: &CrossfadeSummary, kind| s.kinds.iter().find(|k| k.kind == kind).cloned().unwrap();
        // 20 çift: 14'ünde akıllı; 3 düzey ipucu, 2 tanıdık.
        let mut file = file_with(14, 20);
        for (i, t) in file.trials.iter_mut().enumerate() {
            t.level_diff_db = if i < 3 { 1.0 } else { 0.1 };
            t.familiar = (i < 2).then_some(true);
        }
        let at20 = kind_of(&revealed(&file).unwrap(), ComparisonKind::SmartVsFlat);
        assert_eq!(
            (at20.pairs, at20.smart_preferred, at20.recorded_pairs),
            (20, 14, 20)
        );
        assert_eq!(at20.next_reveal, Some(30));
        // 21.–29. çiftler: hepsi akıllı tercih, düzey ipucu, tanıdık, artı bir tekrar. Gösterilen
        // hiçbir sayı değişmez.
        for n in 20..29u64 {
            let mut r = record(PairLabel::Two, PairLabel::Two, n);
            r.level_diff_db = 2.0;
            r.familiar = Some(true);
            file.trials.push(r);
            let mut again = record(PairLabel::Two, PairLabel::One, 0);
            again.recorded_at += 1000 + n;
            file.trials.push(again);
            let now = kind_of(&revealed(&file).unwrap(), ComparisonKind::SmartVsFlat);
            assert_eq!(
                KindSummary {
                    recorded_pairs: at20.recorded_pairs,
                    ..now.clone()
                },
                at20,
                "{n}. çiftten sonra"
            );
            assert_eq!(now.recorded_pairs, n as usize + 1);
        }
        // 30. çift: yeni eşik, yeni sonuç (ilk 30 çiftle).
        file.trials.push(record(PairLabel::Two, PairLabel::One, 29));
        let at30 = kind_of(&revealed(&file).unwrap(), ComparisonKind::SmartVsFlat);
        assert_eq!((at30.pairs, at30.smart_preferred), (30, 23));
        assert_eq!(at30.level_cues, 12);
        assert_eq!(at30.next_reveal, None);
        assert_eq!(at30.p_value, binomial_tail(23, 30));
        // Sonrası yine donuk.
        file.trials.push(record(PairLabel::Two, PairLabel::Two, 30));
        let after = kind_of(&revealed(&file).unwrap(), ComparisonKind::SmartVsFlat);
        assert_eq!(
            (after.pairs, after.smart_preferred, after.recorded_pairs),
            (30, 23, 31)
        );

        // Bas takası türünde tek eşik (20): sonrası hep ilk 20 çift.
        let mut swap = file_with(11, 20);
        for t in &mut swap.trials {
            t.kind = ComparisonKind::BassSwapVsNoSwap;
        }
        let mut r = record(PairLabel::Two, PairLabel::Two, 99);
        r.kind = ComparisonKind::BassSwapVsNoSwap;
        swap.trials.push(r);
        let s = kind_of(&revealed(&swap).unwrap(), ComparisonKind::BassSwapVsNoSwap);
        assert_eq!((s.pairs, s.smart_preferred, s.recorded_pairs), (20, 11, 21));
        assert_eq!(s.next_reveal, None);
        // Ölçüm için bütün özet donmaz.
        let full = summarize_kind(&swap, ComparisonKind::BassSwapVsNoSwap);
        assert_eq!((full.pairs, full.smart_preferred), (21, 12));
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    fn rec(n: u64, smart: bool) -> PairRecord {
        PairRecord {
            kind: ComparisonKind::SmartVsFlat,
            outgoing: PathBuf::from(format!("/m/giden-{n}.flac")),
            incoming: PathBuf::from(format!("/m/gelen-{n}.flac")),
            plan: PlanRecord {
                kind: PlanKind::Aligned,
                out_at_secs: 100.0,
                in_at_secs: 8.0,
                overlap_secs: 30.0,
                bars: 16,
                varispeed: 1.0,
                reason: String::new(),
            },
            bass_swap: true,
            baseline_overlap_secs: 5.0,
            seed: n,
            smart_label: PairLabel::One,
            preference: if smart {
                PairLabel::One
            } else {
                PairLabel::Two
            },
            decision_secs: 1.0,
            clip_secs: 40.0,
            level_diff_db: 0.0,
            recorded_at: n,
            familiar: None,
        }
    }

    #[test]
    fn ayni_cift_tekrarlaninca_yalnizca_ilk_yanit_sayilir() {
        let mut file = ResultsFile::default();
        file.trials.push(rec(1, false));
        // Aynı çift üç kez daha, hep akıllı: n şişmez, binom yalnızca ilk yanıtla.
        for _ in 0..3 {
            file.trials.push(rec(1, true));
        }
        file.trials.push(rec(2, true));
        let s = summarize_kind(&file, ComparisonKind::SmartVsFlat);
        assert_eq!((s.pairs, s.smart_preferred), (2, 1));
        assert_eq!(s.p_value, binomial_tail(1, 2));
    }

    #[test]
    fn atlanan_cift_tekrar_eklenmez() {
        let dir = temp_path("gecis-testi-atlanan").with_extension("");
        let path = dir.join(RESULTS_FILE_NAME);
        for t in 0..3 {
            let skipped = SkippedPair {
                outgoing: "/m/a".into(),
                incoming: "/m/b".into(),
                reason: "tempo uymuyor".to_owned(),
                recorded_at: t,
            };
            append_skipped(&path, skipped).unwrap();
        }
        assert_eq!(read(&path).unwrap().skipped.len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn es_zamanli_eklemelerde_kayit_kaybolmaz() {
        let dir = temp_path("gecis-testi-yaris").with_extension("");
        let path = dir.join(RESULTS_FILE_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let handles: Vec<_> = (0..8u64)
            .map(|t| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for i in 0..5 {
                        append_trial(&path, rec(t * 100 + i, true)).unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(read(&path).unwrap().trials.len(), 40);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn yazma_ortasinda_hata_eski_kaydi_bozmaz() {
        let dir = temp_path("gecis-testi-yarim").with_extension("");
        let path = dir.join(RESULTS_FILE_NAME);
        append_trial(&path, rec(1, true)).unwrap();
        let before = std::fs::read(&path).unwrap();
        // Yeni kayıt yazılırken yarıda hata: eski kayıt bayt bayt sağlam, okunur.
        crate::atomic_file::fault::fail_next_after(40);
        assert!(append_trial(&path, rec(2, true)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(read(&path).unwrap().trials, vec![rec(1, true)]);
        // Çökmeden kalan yarım geçici dosya: kayıt yine sağlam, sonraki ekleme çalışır.
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        std::fs::write(PathBuf::from(temp), &before[..before.len() / 2]).unwrap();
        assert_eq!(read(&path).unwrap().trials.len(), 1);
        assert_eq!(append_trial(&path, rec(2, true)).unwrap().trials.len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tanidiklik_ve_duzey_ipucu_ozette_eski_kayit_okunur() {
        let mut file = ResultsFile::default();
        file.trials.push(PairRecord {
            familiar: Some(true),
            level_diff_db: -0.8,
            ..rec(1, true)
        });
        file.trials.push(PairRecord {
            familiar: Some(false),
            level_diff_db: 0.4,
            ..rec(2, true)
        });
        let s = summarize_kind(&file, ComparisonKind::SmartVsFlat);
        assert_eq!((s.familiar, s.level_cues), (1, 1));
        // `familiar` alanı olmayan eski kayıt okunur (None).
        let mut json = serde_json::to_value(&file).unwrap();
        json["trials"][0]
            .as_object_mut()
            .unwrap()
            .remove("familiar");
        let old: ResultsFile = serde_json::from_value(json).unwrap();
        assert_eq!(old.trials[0].familiar, None);
        assert_eq!(old.trials[1].familiar, Some(false));
    }

    #[test]
    fn ozet_yalnizca_esige_ulasan_turleri_gosterir() {
        let mut file = ResultsFile::default();
        file.trials.extend((0..20).map(|i| rec(i, true)));
        file.trials.extend((0..19).map(|i| PairRecord {
            kind: ComparisonKind::BassSwapVsNoSwap,
            ..rec(i, true)
        }));
        let shown = revealed(&file).unwrap();
        assert_eq!(shown.kinds.len(), 1);
        assert_eq!(shown.kinds[0].kind, ComparisonKind::SmartVsFlat);
        file.trials.truncate(19);
        assert!(revealed(&file).is_none());
    }

    #[test]
    fn binom_buyuk_n_de_dogru() {
        // Simetri: n çift (2m) iken P(K ≥ m) = 1/2 + P(K = m)/2 > 1/2; n = 2000'de ≈ 0,509.
        let p = binomial_tail(1000, 2000);
        assert!((p - 0.508_919_505_572_927).abs() < 1e-9, "{p}");
        // Tamamlayıcı: P(K ≥ k) + P(K ≥ n − k + 1) = 1.
        let (a, b) = (binomial_tail(1100, 3000), binomial_tail(1901, 3000));
        assert!((a + b - 1.0).abs() < 1e-9, "{a} {b}");
    }
}
