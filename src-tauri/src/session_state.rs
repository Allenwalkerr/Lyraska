//! Kaldığı yerden sürdürme: program kapanırken çalma sırası, çalan şarkı ve konumu `oturum.json`'a
//! yazılır; açılışta aynı şarkı duraklatılmış olarak o konumda yüklenir (kendiliğinden çalmaz).
//!
//! Sıra arayüzde yaşar (karışık sıra, asıl sıra dahil); çekirdek yalnızca bölünmez yazar (bkz.
//! `atomic_file`), doğrular ve silinmiş dosyaları ayıklar. Dosya yoksa ya da bozuksa sessizce boş
//! başlanır: program her durumda açılır. Kapanışta konum çekirdekten tazelenir (`finish`), böylece
//! arayüz son anı yazamasa da (çökme dışında) kayıp olmaz.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::atomic_file;
use crate::audio::player::{Player, Prepared, Transition};
use crate::audio::AudioError;
use crate::diagnostics;

/// Kaydedilen sıranın üst sınırı (bozuk ya da şişkin dosya belleği doldurmasın).
const MAX_PATHS: usize = 100_000;
/// Dosya biçimi sürümü; tanınmayan sürüm yok sayılır.
const VERSION: u32 = 1;

/// Kaydedilen oturum: arayüzdeki çalma sırası ve çalan şarkının konumu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SavedSession {
    /// Sıradaki şarkıların yolları (karışık sıradaysa karışık sırayla).
    pub paths: Vec<String>,
    /// Çalan şarkının `paths` içindeki yeri.
    pub index: u32,
    /// Karışık sırada listenin asıl sırası; düz sırada yok.
    pub original: Option<Vec<String>>,
    /// Karışık sırada her yerin asıl listedeki yeri; `original` ile birlikte vardır.
    pub positions: Option<Vec<u32>>,
    /// Çalan şarkının konumu (saniye).
    pub position_secs: f64,
}

/// Açılışta döndürülen sonuç: sürdürülecek oturum ve silinmiş olduğu için sıradan çıkarılan şarkı sayısı.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RestoredSession {
    /// Sürdürülecek oturum; hiçbir dosya bulunamadıysa `None` (kayıt korunur, bkz. [`resolve`]).
    pub session: Option<SavedSession>,
    /// Dosyası bulunamayıp sıradan çıkarılan şarkılar.
    pub removed: u32,
}

#[derive(Serialize, Deserialize)]
struct FileForm {
    version: u32,
    /// Sıra dosyasının damgası: konum dosyası yalnızca aynı damgayı taşıyorsa uygulanır.
    #[serde(default)]
    queue_id: u64,
    #[serde(flatten)]
    session: SavedSession,
}

impl SavedSession {
    /// Biçim tutarlı mı? Tutarsız oturum (dışarıdan bozulmuş dosya) kullanılmaz.
    pub fn validate(&self) -> Result<(), &'static str> {
        let len = self.paths.len();
        if len == 0 || len > MAX_PATHS {
            return Err("sıra boş ya da çok büyük");
        }
        if self.index as usize >= len {
            return Err("çalan şarkı sıranın dışında");
        }
        match (&self.original, &self.positions) {
            (None, None) => {}
            (Some(original), Some(positions)) => {
                if positions.len() != len || original.len() != len {
                    return Err("karışık sıranın uzunlukları tutmuyor");
                }
                if positions.iter().any(|&p| p as usize >= len) {
                    return Err("karışık sıranın yerleri sıranın dışında");
                }
            }
            _ => return Err("karışık sıra eksik"),
        }
        Ok(())
    }

    /// Konum geçerli bir sayıya çekilir (eksi, sonsuz ya da NaN → 0).
    fn sanitized(mut self) -> Self {
        if !self.position_secs.is_finite() || self.position_secs < 0.0 {
            self.position_secs = 0.0;
        }
        self
    }

    /// Çalan şarkının yolu (oturum doğrulanmışsa var; değilse boş).
    pub fn current(&self) -> &str {
        self.paths
            .get(self.index as usize)
            .map_or("", String::as_str)
    }
}

/// Dosya metninden oturum ve sıra damgası; bozuk, tanınmayan sürüm ya da tutarsızsa `None`.
fn parse_form(text: &str) -> Option<(SavedSession, u64)> {
    let form: FileForm = serde_json::from_str(text).ok()?;
    if form.version != VERSION {
        return None;
    }
    let session = form.session.sanitized();
    session.validate().ok()?;
    Some((session, form.queue_id))
}

/// Dosya metninden oturum; bozuk, tanınmayan sürüm ya da tutarsızsa `None`.
pub fn parse(text: &str) -> Option<SavedSession> {
    parse_form(text).map(|(session, _)| session)
}

/// Dosyası bulunamayan şarkıları sıradan çıkarır. Çalan şarkı yoksa sıra bir sonraki var olan şarkıdan
/// (yoksa sondakinden) sürer ve konum başa döner. Hiç şarkı kalmazsa `None`. İkinci değer: çıkarılan
/// sıra yeri sayısı (aynı şarkı iki kez varsa iki).
pub fn drop_missing(
    session: SavedSession,
    exists: impl Fn(&str) -> bool,
) -> (Option<SavedSession>, u32) {
    let (session, removed, _) = drop_missing_kept(session, exists);
    (session, removed)
}

/// [`drop_missing`] ve kalan her sıra yerinin kayıttaki (eksiksiz sıradaki) yeri.
fn drop_missing_kept(
    session: SavedSession,
    exists: impl Fn(&str) -> bool,
) -> (Option<SavedSession>, u32, Vec<usize>) {
    let mut memo: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut check = |path: &str| -> bool {
        if let Some(&known) = memo.get(path) {
            return known;
        }
        let found = exists(path);
        memo.insert(path.to_owned(), found);
        found
    };
    let keep: Vec<bool> = session.paths.iter().map(|p| check(p)).collect();
    let removed = keep.iter().filter(|k| !**k).count();
    let kept_at: Vec<usize> = (0..keep.len()).filter(|&i| keep[i]).collect();
    if removed == 0 {
        return (Some(session), 0, kept_at);
    }
    let kept_total = keep.len() - removed;
    if kept_total == 0 {
        return (None, removed as u32, kept_at);
    }
    let current = (session.index as usize).min(keep.len() - 1);
    let current_kept = keep[current];
    // Çalan şarkıdan önce kalan şarkı sayısı = yeni yeri (kaybolduysa bir sonraki var olan).
    let before = keep[..current].iter().filter(|k| **k).count();
    let index = before.min(kept_total - 1);
    let paths: Vec<String> = session
        .paths
        .iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(p, _)| p.clone())
        .collect();
    let (original, positions) = match (&session.original, &session.positions) {
        (Some(original), Some(positions)) => {
            // Asıl listede kalanlar ve yeni yerleri.
            let mut renumber: Vec<Option<u32>> = vec![None; original.len()];
            let mut kept_original = Vec::new();
            for (j, path) in original.iter().enumerate() {
                if check(path) {
                    renumber[j] = Some(kept_original.len() as u32);
                    kept_original.push(path.clone());
                }
            }
            let positions: Vec<u32> = positions
                .iter()
                .zip(&keep)
                .filter(|(_, k)| **k)
                .filter_map(|(&p, _)| renumber.get(p as usize).copied().flatten())
                .collect();
            (Some(kept_original), Some(positions))
        }
        _ => (None, None),
    };
    let restored = SavedSession {
        paths,
        index: index as u32,
        original,
        positions,
        position_secs: if current_kept {
            session.position_secs
        } else {
            0.0
        },
    };
    // Asıl liste ile karışık sıra tutmazsa (bozuk dosya) düz sıraya düşülür.
    let restored = if restored.validate().is_ok() {
        restored
    } else {
        SavedSession {
            original: None,
            positions: None,
            ..restored
        }
    };
    (Some(restored), removed as u32, kept_at)
}

/// Yalnızca konumu taşıyan küçük dosya: sık yazılır, sıra dosyasına dokunmaz.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PositionForm {
    version: u32,
    /// Hangi sıra dosyasına ait olduğu (bkz. `FileForm::queue_id`).
    #[serde(default)]
    queue_id: u64,
    path: String,
    position_secs: f64,
}

/// Çok büyük sırayı sınırın içine sığdırır: çalan şarkıdan başlayan ilk `MAX_PATHS` şarkı kalır
/// (karışık sıranın asıl listesi atılır); çalan şarkı ve konum korunur.
fn capped(session: SavedSession) -> SavedSession {
    if session.paths.len() <= MAX_PATHS {
        return session;
    }
    diagnostics::info(&format!(
        "Oturum sırası {} şarkı; kaydedilirken çalan şarkıdan başlayan {} şarkıya kırpıldı.",
        session.paths.len(),
        MAX_PATHS
    ));
    let start = session.index as usize;
    SavedSession {
        paths: session
            .paths
            .into_iter()
            .skip(start)
            .take(MAX_PATHS)
            .collect(),
        index: 0,
        original: None,
        positions: None,
        position_secs: session.position_secs,
    }
}

/// Kayıtlı oturumu bu bilgisayarda var olan dosyalara göre sürdürülecek hâle getirir. Hiçbir şarkı
/// bulunamıyorsa (takılı olmayan harici disk, ağ sürücüsü) oturum `None` döner ve çağıran kaydı
/// silmez: kullanıcı başka şarkı açıp kaydı değiştirmediyse disk geri takılınca sürdürülür.
pub fn resolve(saved: SavedSession, exists: impl Fn(&str) -> bool) -> RestoredSession {
    let (session, removed) = drop_missing(saved, exists);
    RestoredSession { session, removed }
}

/// Açılışta bazı şarkılar bulunamayıp sıradan **geçici** çıkarıldıysa: kayıttaki eksiksiz sıra ve
/// arayüze verilen sıranın her yerinin eksiksiz sıradaki yeri.
///
/// Kural: arayüzün yazdığı sıra, açılışta verilen sırayla aynı kaldıkça (aynı şarkılar, aynı karışık
/// sıra; yalnızca çalan yer ve konum ilerler: Sonraki, Önceki, şarkı sonu, boşluksuz geçiş) kayda
/// eksiksiz sıra yazılır, bulunamayanlar kayıtta kalır; disk geri takılınca bir sonraki açılışta
/// yeniden sıraya gelirler. Kullanıcı sırayı kendisi değiştirince (başka liste, ekleme, karıştırma)
/// yeni sıra olduğu gibi yazılır ve bu bilgi bırakılır.
struct Kept {
    full: SavedSession,
    shown: SavedSession,
    at: Vec<usize>,
}

impl Kept {
    /// Arayüzün sırası açılıştakiyle aynıysa onun eksiksiz karşılığı; değilse `None`.
    fn expand(&self, incoming: &SavedSession) -> Option<SavedSession> {
        let same = incoming.paths == self.shown.paths
            && incoming.original == self.shown.original
            && incoming.positions == self.shown.positions;
        if !same {
            return None;
        }
        let index = *self.at.get(incoming.index as usize)?;
        Some(SavedSession {
            index: u32::try_from(index).ok()?,
            position_secs: incoming.position_secs,
            ..self.full.clone()
        })
    }
}

/// Sürdürme konumunu güvenli bir yere çeker: geçersiz ya da şarkının son saniyelerinde ise başa.
pub fn clamp_resume_start(start_secs: f64, duration_secs: Option<f64>) -> f64 {
    if !start_secs.is_finite() || start_secs <= 0.0 {
        return 0.0;
    }
    match duration_secs {
        Some(duration) if start_secs >= duration - 1.0 => 0.0,
        _ => start_secs,
    }
}

/// Şarkının süresine bakıp sürdürme konumunu verir (dosyayı açar; kilit dışında çağrılır).
pub fn resume_start(path: &Path, start_secs: f64) -> Result<f64, AudioError> {
    let duration = crate::audio::decode::Decoder::open(path)?
        .info()
        .duration_secs;
    Ok(clamp_resume_start(start_secs, duration))
}

/// Sürdürmenin kilit altındaki ilk adımı (beklemez): bu açılışta henüz hiçbir şarkı açılmaya
/// başlamadıysa ([`Player::is_untouched`]) şarkı **duraklatılmış** olarak açılmaya başlar. Dönen
/// geçiş [`Player::prepare`]'e, numarası [`finish_restore`]'a verilir. `None`: kullanıcı bir şarkı
/// açtı ya da açıyor; ona dokunulmaz.
pub fn begin_restore(
    player: &mut Player,
    path: &Path,
    start_secs: f64,
) -> Option<(Transition, u64)> {
    if !player.is_untouched() {
        return None;
    }
    let start = (start_secs > 0.0).then_some(start_secs);
    let transition = player.begin_transition(path, false, start);
    Some((transition, player.transition_seq()))
}

/// Sürdürmenin kilit altındaki son adımı: hazırlanan oturum takılır. Bu arada kullanıcı başka şarkı
/// açtıysa (daha yeni geçiş) sürdürme sayılmaz: `false`, arayüz kayıtlı sırayı uygulamaz.
pub fn finish_restore(
    player: &mut Player,
    prepared: Prepared,
    seq: u64,
) -> Result<bool, AudioError> {
    let installed = player.install(prepared);
    if player.transition_seq() != seq {
        return Ok(false);
    }
    installed.map(|_| player.has_session())
}

/// Kilit altındaki durum: son yazılan oturum, sıra dosyasının damgası ve açılışta geçici çıkarılan
/// şarkılar (bkz. [`Kept`]).
#[derive(Default)]
struct State {
    session: Option<SavedSession>,
    queue_id: u64,
    kept: Option<Kept>,
}

/// Yeni sıra damgası: saat ve öncekinden büyük (aynı nanosaniyede iki yazım da farklı damga alır).
fn next_queue_id(previous: u64) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    nanos.max(previous.saturating_add(1))
}

/// Oturum dosyaları ve son yazılan oturum. Bütün yazımlar tek kilit altında sıralanır: sayfa
/// kapanışı, zamanlayıcı ve program çıkışı aynı anda yazmaya kalkışsa da biri ötekinin geçici
/// dosyasını bozmaz, eski bir istek yenisinin üstüne geçmez. Konum dosyası sıranın damgasını taşır:
/// eski sıranın konum dosyası silinemese bile yeni sıraya uygulanmaz.
pub struct SessionStore {
    /// `None`: yalnızca bellekte (veri klasörü bulunamadı).
    path: Option<PathBuf>,
    last: Mutex<State>,
}

impl SessionStore {
    pub fn open(path: &Path) -> Self {
        Self {
            path: Some(path.to_path_buf()),
            last: Mutex::new(State::default()),
        }
    }

    pub fn in_memory() -> Self {
        Self {
            path: None,
            last: Mutex::new(State::default()),
        }
    }

    /// Kilit; bir yazım paniğiyle zehirlenmişse içindeki durum yine de kullanılır (kayıt sessizce
    /// kaybolmasın).
    fn state(&self) -> MutexGuard<'_, State> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn position_path(&self) -> Option<PathBuf> {
        let path = self.path.as_ref()?;
        Some(path.with_file_name("oturum-konum.json"))
    }

    fn read_files(&self) -> Option<(SavedSession, u64)> {
        let text = std::fs::read_to_string(self.path.as_ref()?).ok()?;
        let (mut session, queue_id) = parse_form(&text)?;
        if let Some(text) = self
            .position_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
        {
            if let Ok(form) = serde_json::from_str::<PositionForm>(&text) {
                if form.version == VERSION
                    && form.queue_id == queue_id
                    && form.path == session.current()
                {
                    session.position_secs = form.position_secs;
                    session = session.sanitized();
                }
            }
        }
        Some((session, queue_id))
    }

    /// Kayıtlı oturum; dosya yok ya da bozuksa `None`.
    pub fn read(&self) -> Option<SavedSession> {
        let _guard = self.state();
        self.read_files().map(|(session, _)| session)
    }

    /// Açılışta: kayıtlı oturumu var olan dosyalara göre sürdürülecek hâle getirir ([`resolve`]).
    /// Bulunamayan şarkılar kayıttan silinmez: kullanıcı sırayı değiştirene kadar [`Self::save`]
    /// onları yerlerinde tutar (bkz. [`Kept`]). Kayıt yok ya da bozuksa `None`.
    pub fn load(&self, exists: impl Fn(&str) -> bool) -> Option<RestoredSession> {
        let mut state = self.state();
        let (saved, _) = self.read_files()?;
        let full = saved.clone();
        let (session, removed, at) = drop_missing_kept(saved, exists);
        state.kept = match &session {
            Some(shown) if removed > 0 => Some(Kept {
                full,
                shown: shown.clone(),
                at,
            }),
            _ => None,
        };
        Some(RestoredSession { session, removed })
    }

    /// Sırayı ve konumu doğrular, bölünmez yazar (sıra ya da çalan şarkı değişince). Açılışta
    /// geçici çıkarılan şarkılar, sıra açılıştakiyle aynı kaldıkça kayıtta korunur (bkz. [`Kept`]).
    pub fn save(&self, session: SavedSession) -> io::Result<()> {
        let mut state = self.state();
        let session = session.sanitized();
        let expanded = state.kept.as_ref().and_then(|kept| kept.expand(&session));
        let changed = expanded.is_none();
        let session = capped(expanded.unwrap_or(session));
        session
            .validate()
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))?;
        if changed {
            // Kullanıcı sırayı değiştirdi: yeni sıra olduğu gibi yazılır.
            state.kept = None;
        }
        let queue_id = next_queue_id(state.queue_id);
        if let Some(path) = &self.path {
            let form = FileForm {
                version: VERSION,
                queue_id,
                session: session.clone(),
            };
            let bytes = serde_json::to_vec(&form).map_err(io::Error::other)?;
            atomic_file::write(path, &bytes)?;
            // Eski sıranın konum dosyası artık gereksiz. Silinemezse zararsızdır: damgası eskidir,
            // okunurken uygulanmaz.
            if let Some(position) = self.position_path() {
                if let Err(error) = std::fs::remove_file(&position) {
                    if error.kind() != io::ErrorKind::NotFound {
                        diagnostics::info(&format!("Eski konum dosyası silinemedi: {error}"));
                    }
                }
            }
        }
        state.session = Some(session);
        state.queue_id = queue_id;
        Ok(())
    }

    /// Yalnızca konumu yazar (küçük dosya). Kayıttaki çalan şarkıdan başka bir şarkıya aitse
    /// (eski bir istek) yok sayılır.
    pub fn save_position(&self, path: &str, secs: f64) -> io::Result<()> {
        let mut state = self.state();
        if state.session.is_none() {
            if let Some((session, queue_id)) = self.read_files() {
                state.session = Some(session);
                state.queue_id = queue_id;
            }
        }
        let queue_id = state.queue_id;
        let Some(saved) = state.session.as_mut() else {
            return Ok(());
        };
        if saved.current() != path {
            return Ok(());
        }
        let secs = if secs.is_finite() && secs > 0.0 {
            secs
        } else {
            0.0
        };
        if let Some(position) = self.position_path() {
            let form = PositionForm {
                version: VERSION,
                queue_id,
                path: path.to_owned(),
                position_secs: secs,
            };
            let bytes = serde_json::to_vec(&form).map_err(io::Error::other)?;
            atomic_file::write(&position, &bytes)?;
        }
        saved.position_secs = secs;
        Ok(())
    }

    /// Kapanışta: çalan şarkı kayıttaki şarkıysa konumu çekirdeğin bildiği son konumla tazeler.
    pub fn finish(&self, playing: Option<(&str, f64)>) {
        if let Some((path, secs)) = playing {
            let _ = self.save_position(path, secs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::{temp_path, write_wav};

    fn flat(paths: &[&str], index: u32, secs: f64) -> SavedSession {
        SavedSession {
            paths: paths.iter().map(|p| p.to_string()).collect(),
            index,
            original: None,
            positions: None,
            position_secs: secs,
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lyraska-oturum-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("oturum.json")
    }

    #[test]
    fn kaydedilen_oturum_aynen_okunur() {
        let file = temp("gidis-donus");
        let store = SessionStore::open(&file);
        let session = SavedSession {
            paths: vec!["c".into(), "a".into(), "b".into()],
            index: 1,
            original: Some(vec!["a".into(), "b".into(), "c".into()]),
            positions: Some(vec![2, 0, 1]),
            position_secs: 83.5,
        };
        store.save(session.clone()).unwrap();
        assert_eq!(SessionStore::open(&file).read(), Some(session));
    }

    #[test]
    fn dosya_yoksa_ya_da_bozuksa_bos_baslar() {
        let file = temp("bozuk");
        let store = SessionStore::open(&file);
        assert_eq!(store.read(), None);
        std::fs::write(&file, "{ bozuk").unwrap();
        assert_eq!(store.read(), None);
        std::fs::write(&file, "").unwrap();
        assert_eq!(store.read(), None);
    }

    #[test]
    fn tutarsiz_ya_da_yabanci_surumlu_dosya_kullanilmaz() {
        let ok = r#"{"version":1,"paths":["a"],"index":0,"original":null,"positions":null,"positionSecs":1.0}"#;
        assert!(parse(ok).is_some());
        assert_eq!(parse(&ok.replace("\"version\":1", "\"version\":2")), None);
        assert_eq!(parse(&ok.replace("\"index\":0", "\"index\":3")), None);
        assert_eq!(parse(&ok.replace("[\"a\"]", "[]")), None);
        let half = ok.replace("\"original\":null", "\"original\":[\"a\"]");
        assert_eq!(parse(&half), None);
        let bad_pos = ok
            .replace("\"original\":null", "\"original\":[\"a\"]")
            .replace("\"positions\":null", "\"positions\":[5]");
        assert_eq!(parse(&bad_pos), None);
    }

    #[test]
    fn gecersiz_konum_basa_cekilir() {
        let text = r#"{"version":1,"paths":["a"],"index":0,"original":null,"positions":null,"positionSecs":-4.0}"#;
        assert_eq!(parse(text).unwrap().position_secs, 0.0);
    }

    #[test]
    fn tutarsiz_oturum_yazilmaz() {
        let file = temp("yazilmaz");
        let store = SessionStore::open(&file);
        assert!(store.save(flat(&[], 0, 0.0)).is_err());
        assert!(store.save(flat(&["a"], 1, 0.0)).is_err());
        assert!(!file.exists());
    }

    #[test]
    fn eksik_dosya_siradan_cikar_calan_korunur() {
        let (kept, removed) = drop_missing(flat(&["a", "b", "c", "d"], 2, 40.0), |p| p != "a");
        let kept = kept.unwrap();
        assert_eq!(removed, 1);
        assert_eq!(kept.paths, ["b", "c", "d"]);
        assert_eq!(kept.current(), "c");
        assert_eq!(kept.position_secs, 40.0);
    }

    #[test]
    fn calan_sarki_yoksa_siradaki_var_olan_baslar_konum_sifirlanir() {
        let (kept, removed) = drop_missing(flat(&["a", "b", "c", "d"], 1, 40.0), |p| {
            p != "b" && p != "a"
        });
        let kept = kept.unwrap();
        assert_eq!(removed, 2);
        assert_eq!(kept.current(), "c");
        assert_eq!(kept.position_secs, 0.0);
        // Çalan sondaysa ve kaybolduysa sondaki var olan.
        let (kept, _) = drop_missing(flat(&["a", "b", "c"], 2, 9.0), |p| p != "c");
        assert_eq!(kept.unwrap().current(), "b");
    }

    #[test]
    fn hepsi_eksikse_oturum_olmaz() {
        let (kept, removed) = drop_missing(flat(&["a", "b"], 0, 5.0), |_| false);
        assert_eq!(kept, None);
        assert_eq!(removed, 2);
    }

    #[test]
    fn hicbiri_eksik_degilse_oturum_degismez() {
        let session = flat(&["a", "b"], 1, 5.0);
        let (kept, removed) = drop_missing(session.clone(), |_| true);
        assert_eq!(kept, Some(session));
        assert_eq!(removed, 0);
    }

    #[test]
    fn karisik_siranin_yerleri_eksik_dosyadan_sonra_tutar() {
        let session = SavedSession {
            paths: vec!["c".into(), "a".into(), "d".into(), "b".into()],
            index: 2,
            original: Some(vec!["a".into(), "b".into(), "c".into(), "d".into()]),
            positions: Some(vec![2, 0, 3, 1]),
            position_secs: 12.0,
        };
        let (kept, removed) = drop_missing(session, |p| p != "b");
        let kept = kept.unwrap();
        assert_eq!(removed, 1);
        assert_eq!(kept.paths, ["c", "a", "d"]);
        assert_eq!(kept.current(), "d");
        assert_eq!(kept.original.as_deref().unwrap(), ["a", "c", "d"]);
        let original = kept.original.as_ref().unwrap();
        let positions = kept.positions.as_ref().unwrap();
        for (i, &p) in positions.iter().enumerate() {
            assert_eq!(kept.paths[i], original[p as usize]);
        }
    }

    #[test]
    fn ayni_sarki_iki_kez_varsa_ikisi_de_sayilir() {
        let (kept, removed) = drop_missing(flat(&["a", "x", "a", "x"], 2, 1.0), |p| p == "a");
        assert_eq!(removed, 2);
        assert_eq!(kept.unwrap().paths, ["a", "a"]);
    }

    #[test]
    fn kapanista_konum_tazelenir_baska_sarki_dokunmaz() {
        let file = temp("kapanis");
        let store = SessionStore::open(&file);
        store.save(flat(&["a", "b"], 0, 10.0)).unwrap();
        store.finish(Some(("b", 99.0)));
        assert_eq!(store.read().unwrap().position_secs, 10.0);
        store.finish(None);
        assert_eq!(store.read().unwrap().position_secs, 10.0);
        store.finish(Some(("a", 99.0)));
        assert_eq!(store.read().unwrap().position_secs, 99.0);
    }

    #[test]
    fn eszamanli_yazimlar_birbirini_dusurmez() {
        // pagehide, visibilitychange, zamanlayıcı ve kapanış aynı anda yazabilir.
        let file = temp("eszamanli");
        let store = std::sync::Arc::new(SessionStore::open(&file));
        let handles: Vec<_> = (0..8)
            .map(|t| {
                let store = std::sync::Arc::clone(&store);
                std::thread::spawn(move || {
                    (0..100)
                        .filter(|i| {
                            store
                                .save(flat(&["a", "b"], 0, f64::from(t * 100 + i)))
                                .is_err()
                        })
                        .count()
                })
            })
            .collect();
        let failed: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
        assert_eq!(
            failed, 0,
            "eşzamanlı yazımlardan {failed} tanesi hata verdi"
        );
        assert!(store.read().is_some());
    }

    #[test]
    fn kapanis_konumu_eski_yazimin_ustune_gecmez() {
        let file = temp("sira");
        let store = SessionStore::open(&file);
        store.save(flat(&["a"], 0, 5.0)).unwrap();
        store.finish(Some(("a", 77.0)));
        assert_eq!(store.read().unwrap().position_secs, 77.0);
        // Aynı şarkıda küçük bir konum yazımı, kapanıştan sonra gelen eski bir istek gibi
        // sıralanır: son yazılan kazanır, dosya her zaman tutarlıdır.
        store.save_position("a", 80.0).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 80.0);
    }

    #[test]
    fn konum_yazimi_sirayi_degistirmez_ve_baska_sarkiya_ait_degilse_yok_sayilir() {
        let file = temp("konum");
        let store = SessionStore::open(&file);
        store.save(flat(&["a", "b"], 1, 5.0)).unwrap();
        store.save_position("b", 33.0).unwrap();
        let read = store.read().unwrap();
        assert_eq!(read.paths, ["a", "b"]);
        assert_eq!(read.position_secs, 33.0);
        // Başka şarkıya ait konum (eski istek) yok sayılır.
        store.save_position("a", 99.0).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 33.0);
    }

    #[test]
    fn cok_buyuk_sira_kirpilir_calan_sarki_ve_konum_korunur() {
        let file = temp("buyuk");
        let store = SessionStore::open(&file);
        let paths: Vec<String> = (0..MAX_PATHS + 50).map(|i| format!("s{i}")).collect();
        let big = SavedSession {
            index: (MAX_PATHS + 10) as u32,
            paths,
            original: None,
            positions: None,
            position_secs: 12.0,
        };
        store.save(big).unwrap();
        let read = store.read().unwrap();
        assert_eq!(read.current(), format!("s{}", MAX_PATHS + 10));
        assert_eq!(read.position_secs, 12.0);
        assert!(read.paths.len() <= MAX_PATHS);
    }

    #[test]
    fn hicbir_dosya_bulunamazsa_oturum_bos_doner_kayit_silinmez() {
        let file = temp("disk-yok");
        let store = SessionStore::open(&file);
        store.save(flat(&["d:/a", "d:/b"], 1, 9.0)).unwrap();
        let restored = resolve(store.read().unwrap(), |_| false);
        assert_eq!(restored.session, None);
        assert_eq!(restored.removed, 2);
        // Kayıt yerinde: disk geri takılınca sürdürülür.
        let again = resolve(store.read().unwrap(), |_| true);
        assert_eq!(again.session.unwrap().current(), "d:/b");
    }

    #[test]
    fn silinemeyen_eski_konum_dosyasi_yeni_siraya_uygulanmaz() {
        let file = temp("damga");
        let position_file = file.with_file_name("oturum-konum.json");
        let store = SessionStore::open(&file);
        store.save(flat(&["a", "b"], 0, 1.0)).unwrap();
        store.save_position("a", 80.0).unwrap();
        let stale = std::fs::read(&position_file).unwrap();
        // Aynı şarkıyla yeni sıra yazılır, eski konum dosyası "silinemedi" (geri konur).
        store.save(flat(&["a", "c"], 0, 5.0)).unwrap();
        std::fs::write(&position_file, stale).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 5.0);
        // Yeni sıranın kendi konumu yine uygulanır.
        store.save_position("a", 9.0).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 9.0);
    }

    #[test]
    fn zehirlenmis_kilitte_kayit_kaybolmaz() {
        let file = temp("zehir");
        let store = std::sync::Arc::new(SessionStore::open(&file));
        let other = std::sync::Arc::clone(&store);
        let crashed = std::thread::spawn(move || {
            let _guard = other.last.lock().unwrap();
            panic!("yazım sırasında çökme");
        })
        .join();
        assert!(crashed.is_err());
        store.save(flat(&["a"], 0, 3.0)).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 3.0);
        store.save_position("a", 7.0).unwrap();
        assert_eq!(store.read().unwrap().position_secs, 7.0);
    }

    #[test]
    fn bulunamayan_sarkilar_sira_degismedikce_kayitta_kalir() {
        let path = temp("eksik-korunur");
        let store = SessionStore::open(&path);
        store.save(flat(&["a", "b", "c", "d"], 1, 10.0)).unwrap();
        // Bu açılışta "c" bulunamadı (disk takılı değil).
        let store = SessionStore::open(&path);
        let restored = store.load(|p| p != "c").unwrap();
        assert_eq!(restored.removed, 1);
        let shown = restored.session.unwrap();
        assert_eq!(shown.paths, vec!["a", "b", "d"]);
        // Kullanıcı yalnızca Sonraki'ye bastı: "d" çalıyor; arayüz geçici sırayı yazar.
        store
            .save(SavedSession {
                index: 2,
                position_secs: 4.0,
                ..shown.clone()
            })
            .unwrap();
        // Kayıtta eksiksiz sıra durur, çalan yer doğru eşlenir.
        let saved = SessionStore::open(&path).read().unwrap();
        assert_eq!(saved.paths, vec!["a", "b", "c", "d"]);
        assert_eq!(saved.index, 3);
        assert_eq!(saved.position_secs, 4.0);
        // Konum yazımı da eksiksiz kayda uygulanır.
        store.save_position("d", 9.0).unwrap();
        assert_eq!(SessionStore::open(&path).read().unwrap().position_secs, 9.0);
        // Disk geri takıldı: bir sonraki açılışta "c" yeniden sırada.
        let back = SessionStore::open(&path).load(|_| true).unwrap();
        assert_eq!(back.removed, 0);
        assert_eq!(back.session.unwrap().paths, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn kullanici_sirayi_degistirince_eksikler_kayittan_duser() {
        let path = temp("eksik-duser");
        let store = SessionStore::open(&path);
        store.save(flat(&["a", "b", "c"], 0, 0.0)).unwrap();
        let store = SessionStore::open(&path);
        let shown = store.load(|p| p != "b").unwrap().session.unwrap();
        assert_eq!(shown.paths, vec!["a", "c"]);
        // Kullanıcı sıraya şarkı ekledi: yeni sıra olduğu gibi yazılır.
        store.save(flat(&["a", "c", "x"], 0, 1.0)).unwrap();
        assert_eq!(
            SessionStore::open(&path).read().unwrap().paths,
            vec!["a", "c", "x"]
        );
        // Sonra açılıştaki sıraya geri dönse de eksikler geri gelmez (bilgi bırakıldı).
        store.save(flat(&["a", "c"], 1, 0.0)).unwrap();
        assert_eq!(
            SessionStore::open(&path).read().unwrap().paths,
            vec!["a", "c"]
        );
    }

    #[test]
    fn karisik_sirada_eksikler_korunur_asil_sira_bozulmaz() {
        let path = temp("eksik-karisik");
        let store = SessionStore::open(&path);
        let full = SavedSession {
            paths: vec!["c".into(), "a".into(), "b".into()],
            index: 0,
            original: Some(vec!["a".into(), "b".into(), "c".into()]),
            positions: Some(vec![2, 0, 1]),
            position_secs: 5.0,
        };
        store.save(full.clone()).unwrap();
        let store = SessionStore::open(&path);
        let shown = store.load(|p| p != "a").unwrap().session.unwrap();
        store.save(SavedSession { index: 1, ..shown }).unwrap();
        let saved = SessionStore::open(&path).read().unwrap();
        assert_eq!(saved.paths, full.paths);
        assert_eq!(saved.original, full.original);
        assert_eq!(saved.positions, full.positions);
        // Geçici sıranın 2. yeri ("b") eksiksiz sırada 3. yerdir.
        assert_eq!(saved.current(), "b");
    }

    #[test]
    fn surdurme_acilmakta_olan_kullanici_sarkisini_ezmez() {
        let saved = temp_path("kayitli.wav");
        let chosen = temp_path("secilen.wav");
        for p in [&saved, &chosen] {
            write_wav(p, 8_000, 1, 80_000, |f, _| (f % 50) as f64 / 100.0);
        }
        let mut player = Player::new();
        // Kullanıcı açılışta bir şarkı seçti; geçiş başladı, henüz kurulmadı.
        let user = player.begin_transition(&chosen, true, None);
        assert!(begin_restore(&mut player, &saved, 3.0).is_none());
        let _ = player.install(Player::prepare(user));
        assert_eq!(player.status().track.map(|t| t.path), Some(chosen.clone()));
        player.shutdown();
    }

    #[test]
    fn surdurme_yuklenirken_kullanici_sarki_acarsa_surdurme_sayilmaz() {
        let saved = temp_path("kayitli.wav");
        let chosen = temp_path("secilen.wav");
        for p in [&saved, &chosen] {
            write_wav(p, 8_000, 1, 80_000, |f, _| (f % 50) as f64 / 100.0);
        }
        let mut player = Player::new();
        let (restore, seq) = begin_restore(&mut player, &saved, 3.0).unwrap();
        // Sürdürme hazırlanırken kullanıcı şarkı açtı ve o kuruldu.
        let user = player.begin_transition(&chosen, true, None);
        let _ = player.install(Player::prepare(user));
        let restored = finish_restore(&mut player, Player::prepare(restore), seq).unwrap();
        assert!(!restored, "arayüz kayıtlı sırayı uygulamamalı");
        assert_eq!(player.status().track.map(|t| t.path), Some(chosen.clone()));
        player.shutdown();
    }

    #[test]
    fn acilamayan_kullanici_secimi_de_surdurmeyi_durdurur() {
        let saved = temp_path("kayitli.wav");
        write_wav(&saved, 8_000, 1, 80_000, |f, _| (f % 50) as f64 / 100.0);
        let mut player = Player::new();
        let user = player.begin_transition(Path::new("/yok/secilen.flac"), true, None);
        assert!(player.install(Player::prepare(user)).is_err());
        // Kullanıcı seçti (açılamadı): kayıtlı şarkı onun yerine kendiliğinden gelmez.
        assert!(begin_restore(&mut player, &saved, 3.0).is_none());
    }

    #[test]
    fn surdurme_konumu_gecersizse_ya_da_sonda_ise_basa_doner() {
        assert_eq!(clamp_resume_start(12.0, Some(30.0)), 12.0);
        assert_eq!(clamp_resume_start(12.0, None), 12.0);
        assert_eq!(clamp_resume_start(29.5, Some(30.0)), 0.0);
        assert_eq!(clamp_resume_start(99.0, Some(30.0)), 0.0);
        assert_eq!(clamp_resume_start(-3.0, Some(30.0)), 0.0);
        assert_eq!(clamp_resume_start(f64::NAN, Some(30.0)), 0.0);
        assert_eq!(clamp_resume_start(f64::INFINITY, None), 0.0);
    }
}
