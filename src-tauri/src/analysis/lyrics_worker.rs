//! Sözleri zamanlama işinin arka plan iş parçacığı ([`lyrics_job::align_track`]).
//!
//! İstek iki yerden gelir: kullanıcı zamansız söz kaydedince ve zamansız söz gösterilirken henüz
//! zamanlanmamışsa ([`LyricsWorker::show`]). Kuyrukta şarkı başına bir istek durur (son metin);
//! en son istenen önce yapılır (kullanıcının baktığı şarkı). Süren işin aynısı yeniden istenirse
//! yok sayılır (kayıttan hemen sonra arayüz sözleri yeniden okur). İş bitince (başarılı ya da kalıcı
//! başarısız; başarısızın nedeni gösterimde `AutoState::Failed`) `on_done` çağrılır:
//! arayüz sözleri yeniden ister ve otomatik zamanlıyı alır.
//!
//! - **Düşük öncelik:** oynatıcının analizi sürerken iş başlamaz; model kendi iş parçacıklarıyla
//!   çalışır (çekirdeklerin yarısı, en çok 4; `lyrics_model`).
//! - **Model yalnızca gerekince:** kuyruk [`IDLE_RELEASE`] boyunca boş kalınca model bırakılır
//!   (~2,5 GB bellek). Açılamayan paket yeniden eklenene kadar denenmez ([`ModelSlot`],
//!   [`LyricsWorker::package_changed`]); o sürede emisyonu önbellekte olmayan şarkı çözülmez bile.
//! - **Başarısızlık hatırlanır:** aynı dosya ve aynı metin için başarısız iş (çözülemeyen şarkı,
//!   kelimesiz söz…) bu oturumda yinelenmez; söz her gösterildiğinde model yeniden çalışmasın. Paket
//!   yüzünden olamayanlar paket eklenince yeniden denenir.
//! - **Çökme döngüsü koruması** ([`CrashGuard`], `soz-…` izleri): her işte iki iz yazılır, şarkının
//!   (yuva 0) ve paketin model dosyasının (yuva 1, dosya varsa). Programı iki kez kapatan şarkı atlanır
//!   (dosya değişince yeniden denenir); model dosyası iki kez kapattıysa (ör. bellek yetmedi; hangi
//!   şarkıda olduğu fark etmez) model, paket yeniden eklenene kadar açılmaz.
//! - **Kapanış:** [`LyricsWorker::stop`] süren işi iptal eder (model pencereleri arasında) ve en çok
//!   [`SHUTDOWN_WAIT`] bekler: model açılırken (birkaç saniye, iptal edilemez) program bekletilmez;
//!   o zaman süren işin izleri silinir (kapanış çökme sayılmaz) ve iş parçacığı bırakılır.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::background::CrashGuard;
use super::cache::{AnalysisCache, FileStamp};
use super::lyrics_job::{align_track, text_sha256, with_auto, JobError, ModelSlot};
use super::lyrics_model::ModelError;
use crate::audio::lyrics::{AutoState, Lyrics, LyricsText};
use crate::diagnostics;

/// Kuyruk bu kadar boş kalınca model bırakılır.
pub const IDLE_RELEASE: Duration = Duration::from_secs(60);
/// Kapanışta süren işin bitmesi en çok bu kadar beklenir.
pub const SHUTDOWN_WAIT: Duration = Duration::from_millis(50);
/// Oynatıcının analizi sürerken bu aralıkla yeniden bakılır.
const FOREGROUND_POLL: Duration = Duration::from_millis(100);
/// "Söz paketi"nin büyük veri klasöründeki yeri.
pub const PACKAGE_DIR: &str = "soz-paketi";
/// Çökme izlerinin yuvaları: şarkı ve model dosyası.
const SONG_TRACE: usize = 0;
const MODEL_TRACE: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    path: PathBuf,
    text: String,
}

/// Bekleyen istekler (şarkı başına bir tane, en son istenen önde) ve süren iş.
#[derive(Debug, Default)]
struct Queue {
    pending: VecDeque<Request>,
    running: Option<Request>,
}

impl Queue {
    fn push(&mut self, request: Request) {
        if self.running.as_ref() == Some(&request) {
            return;
        }
        self.pending.retain(|r| r.path != request.path);
        self.pending.push_front(request);
    }

    fn pop(&mut self) -> Option<Request> {
        self.pending.pop_front()
    }
}

/// Bir işin yinelenmeyecek anahtarı: dosya, damgası ve metnin özeti.
type Key = (PathBuf, FileStamp, String);

/// Başarısız işler ve kullanıcıya gösterilecek nedenleri.
#[derive(Debug, Default)]
struct Failures {
    /// Bu oturumda başarısız işler.
    failed: HashMap<Key, String>,
    /// Paket olmadığı ya da açılamadığı için olamayanlar (paket eklenince silinir).
    no_package: HashMap<Key, String>,
}

impl Failures {
    fn contains(&self, key: &Key) -> bool {
        self.failed.contains_key(key) || self.no_package.contains_key(key)
    }

    fn reason(&self, key: &Key) -> Option<&String> {
        self.failed.get(key).or_else(|| self.no_package.get(key))
    }
}

/// Programı iki kez kapatan şarkının nedeni (dosya değişince yeniden denenir).
const CRASHED_REASON: &str =
    "bu şarkı daha önce programı kapattı, yeniden denenmiyor (dosya değişince denenir)";

struct Shared {
    stop: AtomicBool,
    queue: Mutex<Queue>,
    signal: Condvar,
    failures: Mutex<Failures>,
    /// Paket yeniden eklendi: yuva açılamayan modeli yeniden dener.
    package_changed: AtomicBool,
    /// Programı kapatan şarkılar ve model dosyaları (yol + damga; önceki açılışlardan).
    crashed: HashSet<(PathBuf, FileStamp)>,
    /// Biten iş sayısı (başarılı ya da değil; testler ve günlük için).
    finished: AtomicUsize,
    /// Model şu an bellekte mi (yuva iş parçacığında; testler için).
    loaded: AtomicBool,
}

/// Sözleri zamanlama iş parçacığı. Program kapanırken [`LyricsWorker::stop`] çağrılır.
pub struct LyricsWorker {
    shared: Arc<Shared>,
    cache: Arc<AnalysisCache>,
    model_sha256: String,
    guard: CrashGuard,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl LyricsWorker {
    /// `foreground`: oynatıcının süren analiz sayısı. `on_done`: bir şarkının işi bitti, sözü
    /// zamanlandı ya da kalıcı başarısız oldu (arayüz sözleri yeniden okur).
    pub fn start(
        cache: Arc<AnalysisCache>,
        slot: ModelSlot,
        foreground: Arc<AtomicUsize>,
        guard: CrashGuard,
        on_done: impl Fn(&Path) + Send + 'static,
    ) -> Self {
        Self::start_with(cache, slot, foreground, guard, IDLE_RELEASE, on_done)
    }

    fn start_with(
        cache: Arc<AnalysisCache>,
        slot: ModelSlot,
        foreground: Arc<AtomicUsize>,
        guard: CrashGuard,
        idle_release: Duration,
        on_done: impl Fn(&Path) + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            queue: Mutex::new(Queue::default()),
            signal: Condvar::new(),
            failures: Mutex::new(Failures::default()),
            package_changed: AtomicBool::new(false),
            crashed: guard.recover(),
            finished: AtomicUsize::new(0),
            loaded: AtomicBool::new(false),
        });
        let model_sha256 = slot.model_sha256().to_owned();
        let worker = Arc::clone(&shared);
        let job_cache = Arc::clone(&cache);
        let job_guard = guard.clone();
        let thread = std::thread::Builder::new()
            .name("lyraska-soz-zamanlama".to_owned())
            .spawn(move || {
                // Acelesiz iş: Windows'ta normalin altında (`priority`).
                crate::priority::lower_current();
                let mut slot = slot;
                run(
                    &job_cache,
                    &mut slot,
                    &foreground,
                    &worker,
                    &job_guard,
                    idle_release,
                    &on_done,
                );
            })
            .map_err(|e| diagnostics::error(&format!("Söz zamanlama başlatılamadı: {e}")))
            .ok();
        Self {
            shared,
            cache,
            model_sha256,
            guard,
            thread: Mutex::new(thread),
        }
    }

    /// Şarkının `text` sözünü zamanlama isteği. Aynı dosya ve metinle başarısız olduysa, şarkı programı
    /// kapattıysa ya da aynı iş zaten sürüyorsa yok sayılır.
    pub fn request(&self, path: &Path, text: &str) {
        if let Some(stamp) = FileStamp::of(path) {
            if self.shared.crashed.contains(&(path.to_path_buf(), stamp)) {
                return;
            }
            let key = (path.to_path_buf(), stamp, text_sha256(text));
            if self.shared.failures.lock().is_ok_and(|f| f.contains(&key)) {
                return;
            }
        }
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.push(Request {
                path: path.to_path_buf(),
                text: text.to_owned(),
            });
            self.shared.signal.notify_all();
        }
    }

    /// Söz paketi eklendi ya da yenilendi: açılamayan model ve paket yüzünden olamayan işler yeniden
    /// denenir (istek gelince).
    pub fn package_changed(&self) {
        if let Ok(mut failures) = self.shared.failures.lock() {
            failures.no_package.clear();
        }
        self.shared.package_changed.store(true, Ordering::Release);
    }

    /// Ekranda gösterilecek sözler: zamansızsa otomatik zamanlısı (varsa); yoksa zamanlama istenir
    /// ve sözler olduğu gibi döner. `text`: sözlerin ham metni (`audio::lyrics::text_for_track`);
    /// yalnızca söz zamansızsa okunur.
    pub fn show(
        &self,
        path: &Path,
        lyrics: Option<Lyrics>,
        text: impl FnOnce() -> Option<LyricsText>,
    ) -> Option<Lyrics> {
        let lyrics = lyrics?;
        if lyrics.synced {
            return Some(lyrics);
        }
        let Some(text) = text() else {
            return Some(lyrics);
        };
        let mut shown = with_auto(&self.cache, path, lyrics, &text.text, &self.model_sha256);
        if !shown.synced {
            // Durum istekten önce okunur: iş çok hızlı biterse (ör. kelimesiz söz) gösterilen durum yine
            // gösterim anındaki bilgidir; biten iş zaten bildirilir, arayüz sözleri yeniden okur.
            shown.auto_state = Some(self.state(path, &text.text));
            self.request(path, &text.text);
        }
        Some(shown)
    }

    /// Zamansız sözün zamanlama durumu: bu oturumda başarısız olduysa nedeni, yoksa sırada.
    fn state(&self, path: &Path, text: &str) -> AutoState {
        let Some(stamp) = FileStamp::of(path) else {
            return AutoState::Pending;
        };
        if self.shared.crashed.contains(&(path.to_path_buf(), stamp)) {
            return AutoState::Failed {
                reason: CRASHED_REASON.to_owned(),
            };
        }
        let key = (path.to_path_buf(), stamp, text_sha256(text));
        match self.shared.failures.lock() {
            Ok(failures) => match failures.reason(&key) {
                Some(reason) => AutoState::Failed {
                    reason: reason.clone(),
                },
                None => AutoState::Pending,
            },
            Err(_) => AutoState::Pending,
        }
    }

    /// Biten iş sayısı (başarılı ya da değil).
    pub fn finished(&self) -> usize {
        self.shared.finished.load(Ordering::Acquire)
    }

    /// Model şu an bellekte mi?
    pub fn model_loaded(&self) -> bool {
        self.shared.loaded.load(Ordering::Acquire)
    }

    /// Durdurur ve süren işi iptal eder; iş parçacığının bitmesini en çok [`SHUTDOWN_WAIT`] bekler.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Ok(_queue) = self.shared.queue.lock() {
            self.shared.signal.notify_all();
        }
        let thread = self.thread.lock().ok().and_then(|mut t| t.take());
        let Some(thread) = thread else {
            return;
        };
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        while !thread.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        if thread.is_finished() {
            let _ = thread.join();
        } else {
            // İş iptal bayrağına henüz bakamıyor (model açılıyor): bırakılır. Program kapanıyor;
            // izler kalırsa sonraki açılış bunu çökme sayardı.
            self.guard.end_slot(SONG_TRACE);
            self.guard.end_slot(MODEL_TRACE);
        }
    }
}

impl Drop for LyricsWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    cache: &AnalysisCache,
    slot: &mut ModelSlot,
    foreground: &AtomicUsize,
    shared: &Shared,
    guard: &CrashGuard,
    idle_release: Duration,
    on_done: &dyn Fn(&Path),
) {
    while let Some(request) = next(shared, slot, idle_release) {
        let outcome = job(cache, slot, foreground, shared, guard, &request);
        if let Ok(mut queue) = shared.queue.lock() {
            queue.running = None;
        }
        let Some((stamp, outcome)) = outcome else {
            // Program kapanıyor.
            return;
        };
        shared.loaded.store(slot.is_loaded(), Ordering::Release);
        let key = || (request.path.clone(), stamp, text_sha256(&request.text));
        // Arayüz başarıda (zamanlı söz) ve kalıcı başarısızlıkta (neden) sözleri yeniden okur.
        let mut notify = outcome.is_ok();
        match outcome {
            Ok(()) => {}
            // Kapanış, ya da dosya kayboldu ya da iş sürerken değişti (sonraki gösterimde yeniden
            // istenir).
            Err(
                JobError::Model(ModelError::Cancelled) | JobError::FileGone | JobError::FileChanged,
            ) => {}
            // Paket yok ya da açılamadı (ilk deneme açılış hatasını, sonrakiler `Unavailable` döndürür):
            // paket eklenince yeniden denenir.
            Err(JobError::Model(e)) if slot.is_unavailable() => {
                if !matches!(e, ModelError::Unavailable) {
                    diagnostics::error(&format!("Söz paketi açılamadı: {e}"));
                }
                if let Ok(mut failures) = shared.failures.lock() {
                    let reason = if matches!(e, ModelError::Unavailable) {
                        "söz paketi kurulu değil ya da açılamadı".to_owned()
                    } else {
                        format!("söz paketi açılamadı ({e}); paketi yeniden ekleyin")
                    };
                    failures.no_package.insert(key(), reason);
                }
                notify = true;
            }
            Err(e) => {
                diagnostics::error(&format!(
                    "Sözler zamanlanamadı ({}): {e}",
                    request.path.display()
                ));
                if let Ok(mut failures) = shared.failures.lock() {
                    failures.failed.insert(key(), e.to_string());
                }
                notify = true;
            }
        }
        // Önce sayılır, sonra bildirilir: bildirimi alan iş bitmiş sayılır.
        shared.finished.fetch_add(1, Ordering::AcqRel);
        if notify {
            on_done(&request.path);
        }
    }
}

/// Bir istek: oynatıcının analizini bekler, izleri yazar, işi yapar. Program kapanıyorsa `None`;
/// dosya yoksa sonuç `FileGone`.
fn job(
    cache: &AnalysisCache,
    slot: &mut ModelSlot,
    foreground: &AtomicUsize,
    shared: &Shared,
    guard: &CrashGuard,
    request: &Request,
) -> Option<(FileStamp, Result<(), JobError>)> {
    let stopping = || shared.stop.load(Ordering::Acquire);
    while foreground.load(Ordering::Acquire) > 0 && !stopping() {
        std::thread::sleep(FOREGROUND_POLL);
    }
    if stopping() {
        return None;
    }
    if shared.package_changed.swap(false, Ordering::AcqRel) {
        slot.forget_failure();
    }
    let model = slot.model_file();
    let model_stamp = FileStamp::of(&model);
    if let Some(stamp) = model_stamp {
        if shared.crashed.contains(&(model.clone(), stamp)) {
            slot.disable();
        }
    }
    let Some(stamp) = FileStamp::of(&request.path) else {
        return Some((
            FileStamp {
                size: 0,
                modified: 0,
            },
            Err(JobError::FileGone),
        ));
    };
    guard.begin_slot(SONG_TRACE, &request.path, stamp);
    if let Some(model_stamp) = model_stamp {
        guard.begin_slot(MODEL_TRACE, &model, model_stamp);
    }
    // Durdurma izler yazılırken geldiyse (izleri silmiş olabilir) iş başlamaz.
    let outcome = if stopping() {
        None
    } else {
        Some(align_track(cache, &request.path, &request.text, slot, &shared.stop).map(|_| ()))
    };
    guard.end_slot(SONG_TRACE);
    guard.end_slot(MODEL_TRACE);
    outcome.map(|outcome| (stamp, outcome))
}

/// Sıradaki istek (süren iş olarak işaretlenir); yoksa bekler. Model açıkken kuyruk `idle_release`
/// boyunca boş kalırsa modeli bırakır. Program kapanıyorsa `None`.
fn next(shared: &Shared, slot: &mut ModelSlot, idle_release: Duration) -> Option<Request> {
    let mut queue = shared.queue.lock().ok()?;
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return None;
        }
        if let Some(request) = queue.pop() {
            queue.running = Some(request.clone());
            return Some(request);
        }
        if slot.is_loaded() {
            let (guard, timeout) = shared
                .signal
                .wait_timeout_while(queue, idle_release, |q| {
                    q.pending.is_empty() && !shared.stop.load(Ordering::Acquire)
                })
                .ok()?;
            queue = guard;
            if timeout.timed_out() {
                slot.release();
                shared.loaded.store(false, Ordering::Release);
            }
        } else {
            queue = shared
                .signal
                .wait_while(queue, |q| {
                    q.pending.is_empty() && !shared.stop.load(Ordering::Acquire)
                })
                .ok()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::lyrics_model::{
        file_sha256, FRAME_SAMPLES, MODEL_FILE, SAMPLE_RATE, TOKENS_FILE,
    };
    use crate::audio::lyrics::{parse, LyricsSource};
    use crate::audio::test_util::{temp_path, write_wav};
    use std::sync::mpsc;
    use std::time::Instant;

    const LYRICS: &str = "ab ab\nab ab";

    fn slot() -> ModelSlot {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/soz-modeli");
        let model = file_sha256(&dir.join(MODEL_FILE)).unwrap();
        let tokens = file_sha256(&dir.join(TOKENS_FILE)).unwrap();
        ModelSlot::new(dir, &model, &tokens)
    }

    /// Deneme modeli: artı blok 'a', eksi blok 'b' (37 kare).
    fn song(name: &str, blocks: usize) -> PathBuf {
        const BLOCK: usize = 37;
        let path = temp_path(name).with_extension("wav");
        write_wav(
            &path,
            SAMPLE_RATE,
            1,
            blocks * BLOCK * FRAME_SAMPLES,
            |i, _| {
                if (i / FRAME_SAMPLES / BLOCK).is_multiple_of(2) {
                    0.5
                } else {
                    -0.5
                }
            },
        );
        path
    }

    struct Fixture {
        worker: LyricsWorker,
        done: mpsc::Receiver<PathBuf>,
        foreground: Arc<AtomicUsize>,
    }

    fn start(guard: CrashGuard, idle_release: Duration) -> Fixture {
        let (sender, done) = mpsc::channel();
        let foreground = Arc::new(AtomicUsize::new(0));
        let worker = LyricsWorker::start_with(
            Arc::new(AnalysisCache::open_in_memory().unwrap()),
            slot(),
            Arc::clone(&foreground),
            guard,
            idle_release,
            move |path| {
                let _ = sender.send(path.to_path_buf());
            },
        );
        Fixture {
            worker,
            done,
            foreground,
        }
    }

    fn wait_until(mut condition: impl FnMut() -> bool, seconds: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        condition()
    }

    fn plain(text: &str) -> Option<Lyrics> {
        Some(parse(text, LyricsSource::User, None))
    }

    fn raw(text: &str) -> impl FnOnce() -> Option<LyricsText> + '_ {
        move || {
            Some(LyricsText {
                source: LyricsSource::User,
                text: text.to_owned(),
            })
        }
    }

    #[test]
    fn zamansiz_soz_gosterilince_zamanlanir_sonra_zamanli_gosterilir() {
        let f = start(CrashGuard::disabled(), IDLE_RELEASE);
        let path = song("soz-isci-goster", 8);
        let first = f.worker.show(&path, plain(LYRICS), raw(LYRICS)).unwrap();
        assert!(!first.synced, "ilk gösterimde henüz zamanlanmadı");
        let done = f.done.recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(done, path);
        let shown = f.worker.show(&path, plain(LYRICS), raw(LYRICS)).unwrap();
        assert!(shown.synced && shown.auto.is_some());
        assert_eq!(shown.source, LyricsSource::User);
        // Zamanlanmış söz yeniden istenmez.
        assert_eq!(f.worker.finished(), 1);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.worker.finished(), 1);
    }

    #[test]
    fn bildirim_geldiginde_is_bitmis_sayilir() {
        // Bildirim, iş sayısı artmadan gelirse bildirimi alan "biten iş yok" görür (Windows CI'da
        // `zamansiz_soz_gosterilince...` bir kez böyle düştü). Bildirim yavaş işlenirse yarış her
        // seferinde görünür.
        let (sender, done) = mpsc::channel();
        let worker = LyricsWorker::start_with(
            Arc::new(AnalysisCache::open_in_memory().unwrap()),
            slot(),
            Arc::new(AtomicUsize::new(0)),
            CrashGuard::disabled(),
            IDLE_RELEASE,
            move |path| {
                let _ = sender.send(path.to_path_buf());
                std::thread::sleep(Duration::from_millis(300));
            },
        );
        let path = song("soz-isci-bildirim", 4);
        worker.show(&path, plain(LYRICS), raw(LYRICS)).unwrap();
        assert_eq!(done.recv_timeout(Duration::from_secs(60)).unwrap(), path);
        assert_eq!(worker.finished(), 1);
    }

    #[test]
    fn zamanli_soz_ve_soz_yoklugu_is_istemez() {
        let f = start(CrashGuard::disabled(), IDLE_RELEASE);
        let path = song("soz-isci-zamanli", 4);
        let timed = "[00:01.00]ab ab\n[00:02.00]ab ab";
        let mut asked = false;
        let shown = f.worker.show(&path, plain(timed), || {
            asked = true;
            None
        });
        assert!(shown.unwrap().synced);
        assert!(!asked, "zamanlı sözde ham metin okunmaz");
        assert!(f.worker.show(&path, None, raw(LYRICS)).is_none());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.worker.finished(), 0);
    }

    #[test]
    fn basarisiz_is_ayni_metinle_yinelenmez_metin_degisince_denenir() {
        let f = start(CrashGuard::disabled(), IDLE_RELEASE);
        let path = song("soz-isci-basarisiz", 4);
        // Kelimesiz söz: hizalanacak bir şey yok.
        f.worker.request(&path, "♪ ♪");
        assert!(wait_until(|| f.worker.finished() == 1, 30));
        f.worker.request(&path, "♪ ♪");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.worker.finished(), 1, "aynı metin yeniden denenmez");
        f.worker.request(&path, LYRICS);
        assert_eq!(f.done.recv_timeout(Duration::from_secs(60)).unwrap(), path);
    }

    #[test]
    fn basarisiz_is_bildirilir_ve_nedeniyle_gosterilir() {
        // Sahibi (7 Kasım): panel başarısız işte sonsuza dek "oturtuluyor" diyordu. İş başarısız olunca
        // da bildirilir (arayüz sözleri yeniden okur); sonraki gösterim nedeni taşır.
        let f = start(CrashGuard::disabled(), IDLE_RELEASE);
        let path = song("soz-isci-neden", 4);
        let first = f.worker.show(&path, plain("♪ ♪"), raw("♪ ♪")).unwrap();
        assert_eq!(first.auto_state, Some(AutoState::Pending));
        assert_eq!(f.done.recv_timeout(Duration::from_secs(30)).unwrap(), path);
        let again = f.worker.show(&path, plain("♪ ♪"), raw("♪ ♪")).unwrap();
        match again.auto_state {
            Some(AutoState::Failed { reason }) => assert!(reason.contains("kelime"), "{reason}"),
            other => panic!("başarısız durum bekleniyordu: {other:?}"),
        }
        // Başarısız iş yinelenmez (gösterim yeniden istemez).
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(f.worker.finished(), 1);
    }

    #[test]
    fn kuyrukta_sarki_basina_son_metin_durur_son_istenen_once() {
        let mut queue = Queue::default();
        let request = |path: &str, text: &str| Request {
            path: PathBuf::from(path),
            text: text.to_owned(),
        };
        queue.push(request("a", "1"));
        queue.push(request("b", "1"));
        queue.push(request("a", "2"));
        assert_eq!(queue.pop(), Some(request("a", "2")));
        assert_eq!(queue.pop(), Some(request("b", "1")));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn oynaticinin_analizi_surerken_is_baslamaz() {
        let f = start(CrashGuard::disabled(), IDLE_RELEASE);
        let path = song("soz-isci-oncelik", 8);
        f.foreground.store(1, Ordering::Release);
        f.worker.request(&path, LYRICS);
        assert!(f.done.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(f.worker.finished(), 0);
        f.foreground.store(0, Ordering::Release);
        assert_eq!(f.done.recv_timeout(Duration::from_secs(60)).unwrap(), path);
    }

    #[test]
    fn bosta_model_birakilir_durdurunca_hemen_biter() {
        let f = start(CrashGuard::disabled(), Duration::from_millis(50));
        let path = song("soz-isci-birak", 8);
        f.worker.request(&path, LYRICS);
        f.done.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(
            wait_until(|| !f.worker.model_loaded(), 10),
            "model bırakılmadı"
        );
        // Model bırakılınca iş parçacığı süresiz bekler; durdurma onu hemen uyandırır.
        let started = Instant::now();
        f.worker.stop();
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn paket_eklenince_bekleyen_sozler_yeniden_denenir() {
        let package = temp_path("soz-isci-sonra-paket");
        let real = slot();
        let (sender, done) = mpsc::channel();
        let worker = LyricsWorker::start_with(
            Arc::new(AnalysisCache::open_in_memory().unwrap()),
            ModelSlot::new(
                package.clone(),
                real.model_sha256(),
                &file_sha256(
                    &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("tests/data/soz-modeli")
                        .join(TOKENS_FILE),
                )
                .unwrap(),
            ),
            Arc::new(AtomicUsize::new(0)),
            CrashGuard::disabled(),
            IDLE_RELEASE,
            move |path| {
                let _ = sender.send(path.to_path_buf());
            },
        );
        let path = song("soz-isci-sonra-paket-sarki", 8);
        worker.request(&path, LYRICS);
        assert!(wait_until(|| worker.finished() == 1, 30));
        // Paket gelmeden aynı istek yinelenmez.
        let toy = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/soz-modeli");
        std::fs::create_dir_all(&package).unwrap();
        for file in [MODEL_FILE, TOKENS_FILE] {
            std::fs::copy(toy.join(file), package.join(file)).unwrap();
        }
        worker.request(&path, LYRICS);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(worker.finished(), 1);
        worker.package_changed();
        worker.request(&path, LYRICS);
        assert_eq!(done.recv_timeout(Duration::from_secs(60)).unwrap(), path);
    }

    #[test]
    fn programi_iki_kez_kapatan_sarki_atlanir() {
        let dir = temp_path("soz-isci-cokme");
        let path = song("soz-isci-cokme-sarki", 8);
        let stamp = FileStamp::of(&path).unwrap();
        // Önceki iki açılış bu şarkının zamanlamasında kapandı.
        for _ in 0..2 {
            let guard = CrashGuard::named(dir.clone(), "soz");
            guard.recover();
            guard.begin_slot(0, &path, stamp);
        }
        let f = start(CrashGuard::named(dir.clone(), "soz"), IDLE_RELEASE);
        f.worker.request(&path, LYRICS);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(f.worker.finished(), 0);
        // Başka şarkı zamanlanır.
        let other = song("soz-isci-cokme-baska", 8);
        f.worker.request(&other, LYRICS);
        assert_eq!(f.done.recv_timeout(Duration::from_secs(60)).unwrap(), other);
    }
}

/// Bağımsız incelemenin karşı örnekleri. Başarısız olan testler bir kusuru gösterir.
#[cfg(test)]
mod inceleme_karsi_ornekler {
    use super::*;
    use crate::analysis::lyrics_model::{
        file_sha256, FRAME_SAMPLES, MODEL_FILE, SAMPLE_RATE, TOKENS_FILE,
    };
    use crate::audio::lyrics::{parse, LyricsSource};
    use crate::audio::test_util::{temp_path, write_wav};
    use std::sync::mpsc;
    use std::time::Instant;

    const LYRICS: &str = "ab ab\nab ab";

    fn model_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/soz-modeli")
    }

    fn slot_in(dir: PathBuf) -> ModelSlot {
        let real = model_dir();
        let model = file_sha256(&real.join(MODEL_FILE)).unwrap();
        let tokens = file_sha256(&real.join(TOKENS_FILE)).unwrap();
        ModelSlot::new(dir, &model, &tokens)
    }

    /// Deneme modeli: artı blok 'a', eksi blok 'b' (37 kare).
    fn song(name: &str, blocks: usize) -> PathBuf {
        const BLOCK: usize = 37;
        let path = temp_path(name).with_extension("wav");
        write_wav(
            &path,
            SAMPLE_RATE,
            1,
            blocks * BLOCK * FRAME_SAMPLES,
            |i, _| {
                if (i / FRAME_SAMPLES / BLOCK).is_multiple_of(2) {
                    0.5
                } else {
                    -0.5
                }
            },
        );
        path
    }

    struct Fixture {
        worker: LyricsWorker,
        done: mpsc::Receiver<PathBuf>,
        foreground: Arc<AtomicUsize>,
    }

    fn start(slot: ModelSlot, guard: CrashGuard) -> Fixture {
        let (sender, done) = mpsc::channel();
        let foreground = Arc::new(AtomicUsize::new(0));
        let worker = LyricsWorker::start_with(
            Arc::new(AnalysisCache::open_in_memory().unwrap()),
            slot,
            Arc::clone(&foreground),
            guard,
            IDLE_RELEASE,
            move |path| {
                let _ = sender.send(path.to_path_buf());
            },
        );
        Fixture {
            worker,
            done,
            foreground,
        }
    }

    fn wait_until(mut condition: impl FnMut() -> bool, seconds: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        condition()
    }

    fn plain(text: &str) -> Option<Lyrics> {
        Some(parse(text, LyricsSource::User, None))
    }

    fn raw(text: &str) -> impl FnOnce() -> Option<LyricsText> + '_ {
        move || {
            Some(LyricsText {
                source: LyricsSource::User,
                text: text.to_owned(),
            })
        }
    }

    /// Bulgu 1: söz paketi yokken (bugün programdaki durum) ilk başarısızlıktan sonra yuva
    /// `Unavailable` döner; ama `align_track` modeli istemeden önce şarkıyı baştan sona çözer ve
    /// `run` bu sonucu hatırlamaz. Zamansız söz her gösterildiğinde şarkı yeniden çözülür.
    #[test]
    fn paket_yokken_her_gosterim_sarkiyi_yeniden_cozmez() {
        let f = start(
            slot_in(temp_path("olmayan-soz-paketi")),
            CrashGuard::disabled(),
        );
        let first = song("inceleme-paket-yok-ilk", 8);
        f.worker.request(&first, LYRICS);
        assert!(wait_until(|| f.worker.finished() == 1, 30));
        let path = song("inceleme-paket-yok", 8);
        f.worker.show(&path, plain(LYRICS), raw(LYRICS));
        assert!(wait_until(|| f.worker.finished() == 2, 30));
        // Kullanıcı aynı şarkıya iki kez daha döner (şarkı değişimi, söz kaydı...).
        for _ in 0..2 {
            f.worker.show(&path, plain(LYRICS), raw(LYRICS));
            std::thread::sleep(Duration::from_millis(300));
        }
        assert_eq!(
            f.worker.finished(),
            2,
            "paket yokken aynı şarkı ve metin için iş yeniden çalıştı (şarkı her seferinde çözüldü)"
        );
    }

    /// Bulgu 2: `track_lyrics_save` isteği gönderir, hemen ardından arayüz sözleri yeniden okur ve
    /// `show` aynı isteği yeniden kuyruğa koyar (ilk istek kuyruktan çıkmış, iş sürüyor). İş iki kez
    /// çalışır ve `sozler-zamanlandi` iki kez gider (arayüz iki kez yeniden okur).
    #[test]
    fn is_surerken_gelen_ayni_istek_isi_ve_olayi_yinelemez() {
        let f = start(slot_in(model_dir()), CrashGuard::disabled());
        let path = song("inceleme-cift-istek", 8);
        // İş kuyruktan çıksın ama başlamasın (oynatıcının analizi sürüyor).
        f.foreground.store(1, Ordering::Release);
        f.worker.request(&path, LYRICS); // track_lyrics_save
        std::thread::sleep(Duration::from_millis(300));
        let shown = f.worker.show(&path, plain(LYRICS), raw(LYRICS)); // arayüzün yeniden okuması
        assert!(!shown.unwrap().synced);
        f.foreground.store(0, Ordering::Release);
        assert_eq!(f.done.recv_timeout(Duration::from_secs(60)).unwrap(), path);
        assert!(
            f.done.recv_timeout(Duration::from_secs(2)).is_err(),
            "aynı şarkı ve metin için ikinci 'zamanlandı' olayı"
        );
        assert_eq!(f.worker.finished(), 1, "aynı iş iki kez çalıştı");
    }

    /// Bulgu 3: `stop` model açılırken beklemek zorunda: `LyricsModel::open` iptal bayrağına
    /// bakmaz (dosyanın tamamını okur, özetini alır, tract ile iyileştirir). Gerçek pakette bu
    /// saniyeler sürer; program kapanırken pencere o süre takılır. Burada 400 MB'lık (özeti tutmayan)
    /// bir model dosyasıyla gösterilir.
    #[test]
    fn durdurma_model_acilirken_hemen_biter() {
        let package = temp_path("buyuk-soz-paketi");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::copy(model_dir().join(TOKENS_FILE), package.join(TOKENS_FILE)).unwrap();
        let big = std::fs::File::create(package.join(MODEL_FILE)).unwrap();
        big.set_len(400 << 20).unwrap();
        drop(big);
        let traces = temp_path("inceleme-buyuk-paket-izleri");
        let f = start(
            slot_in(package.clone()),
            CrashGuard::named(traces.clone(), "soz"),
        );
        let path = song("inceleme-buyuk-paket", 8);
        f.worker.request(&path, LYRICS);
        // İş başladı (çökme izi yazıldı); kısa şarkı hemen çözülür, ardından model açılır.
        assert!(wait_until(|| traces.join("soz-suruyor.txt").exists(), 10));
        std::thread::sleep(Duration::from_millis(30));
        let started = Instant::now();
        f.worker.stop();
        let elapsed = started.elapsed();
        let _ = std::fs::remove_file(package.join(MODEL_FILE));
        assert!(
            elapsed < Duration::from_millis(100),
            "durdurma model açılışını bekledi: {elapsed:?}"
        );
    }

    /// Olay döngüsü yok mu: başarıyla biten her iş gösterimde zamanlı dönmeli. Dönmezse `on_done` →
    /// arayüz yeniden okur → `show` yeniden ister → iş saklanan sonucu yeniden hesaplar → `on_done`...
    /// sonsuza dek sürerdi. Rastgele sözlerle denenir.
    #[test]
    fn basariyla_zamanlanan_her_soz_gosterimde_zamanli_doner() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let mut slot = slot_in(model_dir());
        let path = song("inceleme-dongu", 12);
        let cancel = AtomicBool::new(false);
        let pieces = [
            "a",
            "b",
            "ab",
            "ba",
            "aab",
            "abba",
            "—",
            "-",
            "21",
            "x",
            "♪",
            "[Nakarat]",
            "(x2)",
            "a-b",
            "A",
            "B'",
            "…",
            "",
            " ",
            "\t",
            "r",
        ];
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        let mut ok = 0;
        for _ in 0..300 {
            let lines = 1 + next(6);
            let text: String = (0..lines)
                .map(|_| {
                    let words = next(5);
                    (0..words)
                        .map(|_| pieces[next(pieces.len())])
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join("\n");
            if align_track(&cache, &path, &text, &mut slot, &cancel).is_ok() {
                ok += 1;
                let shown = with_auto(
                    &cache,
                    &path,
                    parse(&text, LyricsSource::User, None),
                    &text,
                    slot.model_sha256(),
                );
                assert!(
                    shown.synced,
                    "başarılı iş gösterimde bulunamadı (olay döngüsü): {text:?}"
                );
            }
        }
        assert!(ok > 50, "yeterince başarılı örnek yok: {ok}");
    }

    /// Kapanışta durdurulan iş çökme izi bırakmaz (bırakırsa sonraki açılış şarkıyı bir kez
    /// "programı kapattı" sayar).
    #[test]
    fn durdurulan_is_cokme_izi_birakmaz() {
        let traces = temp_path("inceleme-durdurma-izleri");
        let f = start(
            slot_in(model_dir()),
            CrashGuard::named(traces.clone(), "soz"),
        );
        let path = song("inceleme-durdurma", 600);
        f.worker.request(&path, LYRICS);
        assert!(wait_until(|| traces.join("soz-suruyor.txt").exists(), 10));
        f.worker.stop();
        assert!(!traces.join("soz-suruyor.txt").exists());
        assert!(CrashGuard::named(traces, "soz").recover().is_empty());
    }

    /// Bulgu 4: çökme koruması şarkı başına; ama işteki en olası çökme (modül belgesindeki "bellek
    /// yetmedi": ~2,5 GB'lık modelin açılması) şarkıdan bağımsızdır. Önceki iki açılış söz
    /// zamanlamasında (farklı şarkılarda) kapandıysa üçüncü şarkı yine denenir: her zamansız şarkı
    /// programı iki kez kapatmadan atlanmaz.
    ///
    /// Yazarın uyarlaması (düzeltmeden sonra): iş artık şarkının izinin yanında paketin model
    /// dosyasının izini de yazar (yuva 1); çökme burada işin bıraktığı iki izle taklit edilir. Üçüncü
    /// şarkının işi model açılmadan biter (paket yeniden eklenene kadar).
    #[test]
    fn soz_zamanlamasi_iki_kez_kapattiysa_baska_sarkida_da_denenmez() {
        let dir = temp_path("inceleme-cokme-dongusu");
        let model = model_dir().join(MODEL_FILE);
        for name in ["inceleme-cokme-x", "inceleme-cokme-y"] {
            let crashed = song(name, 8);
            let guard = CrashGuard::named(dir.clone(), "soz");
            guard.recover();
            guard.begin_slot(0, &crashed, FileStamp::of(&crashed).unwrap());
            guard.begin_slot(1, &model, FileStamp::of(&model).unwrap());
        }
        let f = start(slot_in(model_dir()), CrashGuard::named(dir, "soz"));
        let path = song("inceleme-cokme-z", 8);
        f.worker.request(&path, LYRICS);
        assert!(wait_until(|| f.worker.finished() == 1, 30));
        // 7 Kasım'dan beri başarısız iş de bildirilir (arayüz nedeni gösterir); bu yüzden eskiden
        // "bildirim gelmedi" diye dolaylı denetlenen şey doğrudan denetlenir: model açılmadı, şarkı
        // zamanlanmadı ve neden "paket açılamadı".
        assert!(
            !f.worker.model_loaded(),
            "iki çökmeden sonra model yine açıldı (üçüncü çökme)"
        );
        let shown = f.worker.show(&path, plain(LYRICS), raw(LYRICS)).unwrap();
        assert!(!shown.synced, "model açılmadan şarkı zamanlanmış görünüyor");
        match shown.auto_state {
            Some(AutoState::Failed { reason }) => assert!(reason.contains("paket"), "{reason}"),
            other => panic!("paket açılamadı nedeni bekleniyordu: {other:?}"),
        }
    }

    /// `request` ile `stop` yarışında (oynatıcının analizini beklerken de) iş parçacığı takılmaz.
    #[test]
    fn istek_ve_durdurma_yarisinda_takilma_yok() {
        for i in 0..20 {
            let f = start(slot_in(model_dir()), CrashGuard::disabled());
            let path = song(&format!("inceleme-yaris-{i}"), 4);
            if i % 2 == 0 {
                f.foreground.store(1, Ordering::Release);
            }
            let worker = &f.worker;
            std::thread::scope(|s| {
                s.spawn(|| worker.request(&path, LYRICS));
                s.spawn(|| worker.request(&path, "ab"));
                let started = Instant::now();
                worker.stop();
                assert!(started.elapsed() < Duration::from_secs(5));
            });
        }
    }
}
