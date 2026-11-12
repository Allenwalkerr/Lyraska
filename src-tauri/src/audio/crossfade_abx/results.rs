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

use super::PairLabel;
use crate::audio::abx::binomial_tail;

/// Dosya biçiminin sürümü.
pub const RESULTS_VERSION: u32 = 1;
/// Sonuç dosyasının adı (uygulama veri klasöründe).
pub const RESULTS_FILE_NAME: &str = "gecis-testi.json";
/// Ön kayıtlı protokol (`docs/dj/OLCUM-PROTOKOLU.md` M4a): hüküm ilk 20 çiftten verilir.
pub const TARGET_PAIRS: usize = 20;
/// 20 çiftte akıllı geçiş bundan az seçildiyse bas takası varsayılan olmaz.
pub const KILL_BELOW: usize = 12;
/// 20 çiftte en az bu kadar akıllı geçiş tercihi hedeftir (binom p < 0,05).
pub const TARGET_AT_LEAST: usize = 15;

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
    pub outgoing: PathBuf,
    pub incoming: PathBuf,
    pub plan: PlanRecord,
    /// Akıllı çizimde bas takası açık mıydı (oynatıcının varsayılanı).
    pub bass_swap: bool,
    /// Düz çizimin süresi (saniye).
    pub flat_secs: u8,
    /// Etiket atamasının tohumu: akıllı geçişin etiketi `label_for_seed(seed)`'dir.
    pub seed: u64,
    /// Akıllı geçişin etiketi ("1" ya da "2"); düz geçiş ötekidir.
    pub smart_label: PairLabel,
    /// Dinleyicinin tercihi.
    pub preference: PairLabel,
    /// Çift kurulduktan yanıta kadar geçen süre (saniye).
    pub decision_secs: f64,
    /// Dinletilen bölümün uzunluğu (saniye; iki çizimde aynı).
    pub clip_secs: f64,
    /// Eşitlemeden önce akıllının düzden ne kadar yüksek olduğu (dB, LUFS farkı).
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

/// Hüküm (ilk 20 çiftten).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum CrossfadeVerdict {
    /// Henüz 20 çift yok.
    Insufficient,
    /// 20 çiftte < 12 akıllı tercih: bas takası varsayılan olmaz, düz geçiş yeğleniyor.
    BassSwapNotDefault,
    /// 12–14: ne öldürme ne hedef.
    Inconclusive,
    /// ≥ 15: hedef (binom p < 0,05).
    TargetMet,
}

/// Sonuçların özeti.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CrossfadeSummary {
    /// Kaydedilen bütün çiftler ve onlarda akıllının seçildiği.
    pub pairs: usize,
    pub smart_preferred: usize,
    /// Planı yapılamadığı için dinletilmeyen çiftler.
    pub skipped: usize,
    /// Hükmün dayandığı ilk 20 çift (ön kayıtlı protokol: sonradan çift ekleyip eşiği aşmak
    /// "durdurma yanlılığı" olurdu) ve onlarda akıllı tercih.
    pub verdict_pairs: usize,
    pub verdict_smart: usize,
    /// Rastgele tercihle en az `verdict_smart` akıllı tercih olasılığı (tek yönlü binom).
    pub p_value: f64,
    pub verdict: CrossfadeVerdict,
}

/// Dosyanın özeti.
pub fn summarize(file: &ResultsFile) -> CrossfadeSummary {
    let smart = file.trials.iter().filter(|t| t.smart_preferred()).count();
    let first: Vec<&PairRecord> = file.trials.iter().take(TARGET_PAIRS).collect();
    let verdict_smart = first.iter().filter(|t| t.smart_preferred()).count();
    let verdict = if first.len() < TARGET_PAIRS {
        CrossfadeVerdict::Insufficient
    } else if verdict_smart < KILL_BELOW {
        CrossfadeVerdict::BassSwapNotDefault
    } else if verdict_smart >= TARGET_AT_LEAST {
        CrossfadeVerdict::TargetMet
    } else {
        CrossfadeVerdict::Inconclusive
    };
    CrossfadeSummary {
        pairs: file.trials.len(),
        smart_preferred: smart,
        skipped: file.skipped.len(),
        verdict_pairs: first.len(),
        verdict_smart,
        p_value: binomial_tail(verdict_smart, first.len()),
        verdict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    fn record(smart: PairLabel, preference: PairLabel, n: u64) -> PairRecord {
        PairRecord {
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
            flat_secs: 5,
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
    fn ozet_esikleri_yirmi_ciftte() {
        let cases = [
            (11, 20, CrossfadeVerdict::BassSwapNotDefault),
            (12, 20, CrossfadeVerdict::Inconclusive),
            (14, 20, CrossfadeVerdict::Inconclusive),
            (15, 20, CrossfadeVerdict::TargetMet),
            (20, 20, CrossfadeVerdict::TargetMet),
            (19, 19, CrossfadeVerdict::Insufficient),
            (0, 0, CrossfadeVerdict::Insufficient),
        ];
        for (wins, total, verdict) in cases {
            let s = summarize(&file_with(wins, total));
            assert_eq!(s.verdict, verdict, "{wins}/{total}");
            assert_eq!(s.smart_preferred, wins);
            assert_eq!(s.pairs, total);
        }
        // 15/20 binom p < 0,05 (hedefin gerekçesi), 14/20 değil.
        assert!(summarize(&file_with(15, 20)).p_value < 0.05);
        assert!(summarize(&file_with(14, 20)).p_value > 0.05);
    }

    #[test]
    fn hukum_ilk_yirmi_ciftten_verilir() {
        // İlk 20'de 11 akıllı (öldürme); sonradan eklenen 10 akıllı tercih hükmü değiştirmez.
        let mut file = file_with(11, 20);
        file.trials
            .extend((0..10).map(|i| record(PairLabel::One, PairLabel::One, 100 + i)));
        let s = summarize(&file);
        assert_eq!(s.pairs, 30);
        assert_eq!(s.smart_preferred, 21);
        assert_eq!((s.verdict_pairs, s.verdict_smart), (20, 11));
        assert_eq!(s.verdict, CrossfadeVerdict::BassSwapNotDefault);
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
        assert_eq!((s.pairs, s.skipped), (20, 1));
        assert_eq!(s.verdict, CrossfadeVerdict::TargetMet);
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
