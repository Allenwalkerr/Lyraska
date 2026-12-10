//! Kör geçiş testinin arayüz komutlarına hazırlanan işi (`commands.rs` ince kalsın): çiftin iki
//! yanını analiz önbelleğinden kurma, çiftin hizalanıp hizalanamayacağının önden denetimi (çizmeden,
//! kayda yazmadan) ve testin dışında gösterilen ilerleme (her türde kaç çift; özet yalnızca
//! [`REVEAL_PAIRS`] çifte ulaşan türde).
//!
//! **Körlük.** Buradan arayüze giden hiçbir yapı çiftin hangi etiketinin akıllı olduğunu, tohumu,
//! planın ayrıntısını ya da düzey farkını taşımaz. Hizalanamayan çiftin gerekçesi (ör. "tempo farkı
//! %10") dinlemeden önce, yalnızca o çift denemeye girmeyeceği için gösterilir.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::results::{self, REVEAL_PAIRS};
use super::{
    plan_usable, ComparisonKind, CrossfadeAbx, CrossfadeAbxRequest, CrossfadeSummary, PairSide,
    PreparedCrossfadeAbx, RESULTS_FILE_NAME, TOO_CLOSE_FOR_STRETCH,
};
use crate::analysis::cache::AnalysisCache;
use crate::analysis::map_file::MapStore;
use crate::audio::crossfade::planned::EnginePlan;
use crate::audio::transition_plan::plan_transition;
use crate::audio::AudioError;

/// Planlayıcının güvenli geçiş gerekçesine koyduğu ön ek (arayüzde tekrar etmesin).
const SAFE_PREFIX: &str = "Kısa güvenli geçiş: ";

/// Çiftin önden denetimi: akıllı geçiş planı yapılabiliyor mu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PairCheck {
    /// Plan yapılabiliyor: çift denemeye girebilir.
    pub alignable: bool,
    /// Yapılamıyorsa nedeni (Türkçe, anlaşılır); yapılabiliyorsa `None` (planın ayrıntısı
    /// dinlemeden önce gösterilmez).
    pub reason: Option<String>,
}

/// Bir karşılaştırma türünde kaydedilmiş çift sayısı (yalnızca sayı; tercih değil).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct KindProgress {
    pub kind: ComparisonKind,
    pub pairs: usize,
}

/// Test kurulu değilken de gösterilen ilerleme.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CrossfadeAbxOverview {
    /// Her türde kayıtlı farklı çift sayısı.
    pub kinds: Vec<KindProgress>,
    /// Özetin görünmesi için bir türde gereken çift sayısı.
    pub reveal_pairs: usize,
    /// Özet: yalnızca `reveal_pairs` çifte ulaşmış türler; hiçbiri ulaşmadıysa ya da kör geçiş
    /// testi kuruluysa `None`.
    pub summary: Option<CrossfadeSummary>,
    /// Özet var ama test sürdüğü için verilmedi: "sonuç testi bitirince görünür".
    pub summary_held: bool,
    /// Planı yapılamadığı için atlanan çiftler.
    pub skipped: usize,
    /// Sonuç dosyası okunamadıysa not (ilk kayıtta kenara alınır).
    pub notice: Option<String>,
}

/// Sonuç dosyasının yolu (kullanıcıya ait küçük verinin klasöründe).
pub fn results_path(user_dir: &Path) -> PathBuf {
    user_dir.join(RESULTS_FILE_NAME)
}

/// Çiftin iki yanı analiz önbelleğinden (içe aktarılmış harita varsa o geçerlidir). Aynı şarkı
/// iki yanda olamaz; önbellek yoksa (açılamadıysa) anlaşılır hata.
pub fn sides(
    outgoing: &Path,
    incoming: &Path,
    cache: Option<&AnalysisCache>,
    maps: Option<&MapStore>,
) -> Result<(PairSide, PairSide), AudioError> {
    if outgoing == incoming {
        return Err(AudioError::CrossfadeAbx(
            "Giden ve gelen şarkı aynı olamaz; iki ayrı şarkı seçin.".to_owned(),
        ));
    }
    let cache = cache.ok_or_else(|| {
        AudioError::CrossfadeAbx(
            "Analiz önbelleği açılamadı; kör geçiş testi şarkıların analizine gerek duyar."
                .to_owned(),
        )
    })?;
    Ok((
        PairSide::from_cache(outgoing, cache, maps)?,
        PairSide::from_cache(incoming, cache, maps)?,
    ))
}

/// Planlayıcının kararı (çizmeden; sonuç dosyasına yazmaz). `kind`: hazırlıkla aynı ayarla planlanır
/// (germe ↔ varispeed türü %4'e kadar hizalar) ve o türün en küçük hız farkı da burada denetlenir.
pub fn check_sides(outgoing: &PairSide, incoming: &PairSide, kind: ComparisonKind) -> PairCheck {
    let plan = plan_transition(
        &outgoing.plan_input,
        &incoming.plan_input,
        kind.plan_config(),
    );
    // Hazırlığın koşuluyla aynı (`CrossfadeAbx::prepare_with_plan`, `draw`): ikisi ayrışmasın.
    if plan_usable(&plan) {
        let differs = EnginePlan::from_plan(&plan, 1.0).is_some_and(|e| kind.differs(&e));
        return PairCheck {
            alignable: differs,
            reason: (!differs).then(|| TOO_CLOSE_FOR_STRETCH.to_owned()),
        };
    }
    let reason = plan
        .reason
        .strip_prefix(SAFE_PREFIX)
        .unwrap_or(&plan.reason)
        .to_owned();
    PairCheck {
        alignable: false,
        reason: Some(format!(
            "Bu iki şarkı arasında geçiş vuruşa hizalanamıyor ({reason}). Başka bir çift seçin."
        )),
    }
}

/// [`sides`] + [`check_sides`]: analiz eksikse hata yerine nedeniyle "hizalanamıyor".
pub fn check_pair(
    outgoing: &Path,
    incoming: &Path,
    kind: ComparisonKind,
    cache: Option<&AnalysisCache>,
    maps: Option<&MapStore>,
) -> PairCheck {
    match sides(outgoing, incoming, cache, maps) {
        Ok((out, inc)) => check_sides(&out, &inc, kind),
        Err(error) => PairCheck {
            alignable: false,
            reason: Some(error.to_string()),
        },
    }
}

/// Çifti hazırlar (uzun sürer; oynatıcının kilidi dışında çağrılır). Etiket ataması rastgele.
pub fn prepare_pair(
    outgoing: &Path,
    incoming: &Path,
    kind: ComparisonKind,
    cache: Option<&AnalysisCache>,
    maps: Option<&MapStore>,
    results_path: PathBuf,
) -> Result<PreparedCrossfadeAbx, AudioError> {
    let (outgoing, incoming) = sides(outgoing, incoming, cache, maps)?;
    CrossfadeAbx::prepare(&CrossfadeAbxRequest {
        outgoing,
        incoming,
        results_path,
        seed: None,
        kind,
    })
}

/// İlerleme. Dosya okunamıyorsa sayılar sıfır, not dolu (hata değil: ilk kayıtta dosya kenara
/// alınır ve test sürebilir). `test_active`: kör geçiş testi kuruluysa özet verilmez (her yanıttan
/// sonra güncellenen sayı az önceki çiftte akıllının etiketini söylerdi); yalnızca tutulduğu bildirilir.
pub fn overview(results_path: &Path, test_active: bool) -> CrossfadeAbxOverview {
    let (file, notice) = match results::read(results_path) {
        Ok(file) => (file, None),
        Err(error) => (results::ResultsFile::default(), Some(error.to_string())),
    };
    let summary = results::summarize(&file);
    let revealed = results::revealed(&file);
    CrossfadeAbxOverview {
        kinds: summary
            .kinds
            .iter()
            .map(|k| KindProgress {
                kind: k.kind,
                pairs: k.pairs,
            })
            .collect(),
        reveal_pairs: REVEAL_PAIRS,
        summary_held: test_active && revealed.is_some(),
        summary: revealed.filter(|_| !test_active),
        skipped: summary.skipped,
        notice,
    }
}
