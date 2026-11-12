//! Kör geçiş testinin sonuç dosyası ve özeti: yalnızca bu bilgisayarda, uygulama veri
//! klasöründe bir JSON (`gecis-testi.json`); ağa hiçbir şey gitmez.
//!
//! Her yanıtlanan çift bir kayıttır (hangi çift, akıllı geçiş hangi etikette, tercih, süre,
//! plan). Planı yapılamayan çift (`Safe`) tercih sorulmadan ayrıca kaydedilir: "akıllı ile düz
//! aynı" denemesi sayılmaz, özete girmez. Kayıt bölünmez yazılır (`atomic_file`). Okunamayan
//! (bozuk) dosyanın üstüne yazılmaz: önce `.bozuk-<zaman>` adıyla kenara alınır. Daha yeni bir
//! sürümün yazdığı dosyaya hiç dokunulmaz.

use std::path::{Path, PathBuf};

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
/// Bilgi olarak gösterilen eşikler: `(çift, öldürme sınırı, hedef)`. 20 çiftte < 12 akıllı tercih
/// ise (bas takası karşılaştırmasında) bas takası varsayılan olmaz, ≥ 15 hedef (YOL-HARITASI M4);
/// 30 çiftte (S-K5, iki gün; güç 0,89) hedef ≥ 20 (binom p ≈ 0,049).
pub const THRESHOLDS: [Threshold; 2] = [
    Threshold {
        pairs: 20,
        kill_below: Some(12),
        target_at_least: 15,
    },
    Threshold {
        pairs: 30,
        kill_below: None,
        target_at_least: 20,
    },
];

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
    /// Eşitlemeden önce akıllının karşı çizimden ne kadar yüksek olduğu (dB, LUFS farkı).
    pub level_diff_db: f64,
    /// Kayıt zamanı (Unix saniyesi).
    pub recorded_at: u64,
}

impl PairRecord {
    /// Akıllı geçiş mi seçildi?
    pub fn smart_preferred(&self) -> bool {
        self.preference == self.smart_label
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
fn update(
    path: &Path,
    now: u64,
    change: impl FnOnce(&mut ResultsFile),
) -> Result<ResultsFile, ResultsError> {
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
    file.version = RESULTS_VERSION;
    change(&mut file);
    let json =
        serde_json::to_vec_pretty(&file).map_err(|e| ResultsError::Corrupt(e.to_string()))?;
    crate::atomic_file::write(path, &json)?;
    Ok(file)
}

/// Yanıtlanan çifti dosyaya ekler.
pub fn append_trial(path: &Path, record: PairRecord) -> Result<ResultsFile, ResultsError> {
    let now = record.recorded_at;
    update(path, now, |file| file.trials.push(record))
}

/// Planı yapılamayan çifti dosyaya ekler.
pub fn append_skipped(path: &Path, skipped: SkippedPair) -> Result<ResultsFile, ResultsError> {
    let now = skipped.recorded_at;
    update(path, now, |file| file.skipped.push(skipped))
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
    /// Kaydedilen çiftler ve onlarda akıllının seçildiği.
    pub pairs: usize,
    pub smart_preferred: usize,
    /// Rastgele tercihle en az bu kadar akıllı tercih olasılığı (tek yönlü binom, H0: p = 1/2).
    pub p_value: f64,
}

/// Sonuçların özeti: her karşılaştırma türü ayrı.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CrossfadeSummary {
    pub kinds: Vec<KindSummary>,
    /// Planı yapılamadığı için dinletilmeyen çiftler.
    pub skipped: usize,
    /// Bilgi olarak eşikler.
    pub thresholds: Vec<Threshold>,
}

/// Bir türün özeti.
pub fn summarize_kind(file: &ResultsFile, kind: ComparisonKind) -> KindSummary {
    let trials: Vec<&PairRecord> = file.trials.iter().filter(|t| t.kind == kind).collect();
    let smart = trials.iter().filter(|t| t.smart_preferred()).count();
    KindSummary {
        kind,
        pairs: trials.len(),
        smart_preferred: smart,
        p_value: binomial_tail(smart, trials.len()),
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
        thresholds: THRESHOLDS.to_vec(),
    }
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
        let t = summarize(&ResultsFile::default()).thresholds;
        assert_eq!(
            (t[0].pairs, t[0].kill_below, t[0].target_at_least),
            (20, Some(12), 15)
        );
        assert_eq!((t[1].pairs, t[1].target_at_least), (30, 20));
    }

    #[test]
    fn ozet_her_karsilastirma_turu_icin_ayri() {
        let mut file = file_with(11, 20);
        file.trials.extend((0..10).map(|i| PairRecord {
            kind: ComparisonKind::BassSwapVsNoSwap,
            ..record(PairLabel::One, PairLabel::One, 100 + i)
        }));
        let s = summarize(&file);
        assert_eq!(s.kinds.len(), 2);
        let of = |k| s.kinds.iter().find(|x| x.kind == k).unwrap().clone();
        let flat = of(ComparisonKind::SmartVsFlat);
        let swap = of(ComparisonKind::BassSwapVsNoSwap);
        assert_eq!((flat.pairs, flat.smart_preferred), (20, 11));
        assert_eq!((swap.pairs, swap.smart_preferred), (10, 10));
        assert_eq!(swap.p_value, binomial_tail(10, 10));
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
}
