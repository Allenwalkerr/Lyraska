//! "Birlikte aç": Windows'ta müzik dosyasına sağ tık → "Birlikte aç → Lyraska" ya da çift tıklama
//! programı dosya yoluyla başlatır (`lyraska.exe "C:\Müzik\a.flac"`).
//!
//! - [`launch_files`]: komut satırı argümanlarından çalınacak dosyaları süzer (saf).
//! - [`accept`]: tek bir yolun doğrulanması; yol dışarıdan gelir, bu yüzden güvenilmez.
//! - [`Mailbox`]: program zaten açıksa ikinci kopya yolları çalışan kopyaya yerel bir dosya
//!   kutusuyla iletir ve kapanır. Ağ yok (soket bile), eklenti yok, `unsafe` yok.
//! - [`forward`]: ikinci kopyanın iletme yolu (iletildi / iletilemedi / dosya yok).
//! - [`spawn_receiver`]: çalışan kopyada kutuyu yoklayan iş parçacığı; yalnızca tek örnek kilidi
//!   alındıysa ve bekleyen geri yükleme uygulandıktan sonra, kütüphane açılmadan başlar (`lib.rs`).
//! - [`LaunchInbox`]: çalışan kopyada arayüzün henüz almadığı yollar; kapanışta kapanır.
//! - [`without_launch_files`]: yeniden başlatmanın argümanları (dosyalar çıkarılır).
//!
//! Neden eklenti (`tauri-plugin-single-instance`) değil: tek örnek kilidi (`data_dirs.rs`) Tauri
//! kurulmadan önce alınır ve ikinci kopyayı oradan çıkarır; eklenti ise Tauri kurulurken çalışır.
//! İkisini birleştirmek ya kilidi eklentinin ardına taşımayı (veri klasörlerine dokunmadan çıkma
//! güvencesi kaybolur) ya da iki ayrı tek-örnek mekanizmasını birlikte yürütmeyi gerektirirdi.
//! Dosya kutusu mevcut kilidin yanında durur, yeni bağımlılık getirmez ve Linux'ta sınanır.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use crate::audio::decode::SUPPORTED_EXTENSIONS;
use crate::library::playlist_file::on_disk;

/// Çalışan kopyaya bir seferde iletilebilecek en çok dosya (çok seçimli "Birlikte aç" ve
/// kötü niyetli kalabalık argümanlara karşı sınır).
pub const MAX_FILES: usize = 64;
/// Arayüze, yeni dosya geldiğini bildiren olay (`src/lib/backend.ts` dinler).
pub const LAUNCH_FILES_EVENT: &str = "dosya-geldi";
/// Kutudaki isteğin geçerli kaldığı süre; eskisi (çalışan kopya çökmüş, kutu ortada kalmış) atılır.
const REQUEST_TTL: Duration = Duration::from_secs(120);
/// Kutudaki istek dosyasının uzantısı.
const REQUEST_EXTENSION: &str = "istek";
/// Bir istek dosyasının en büyük boyutu (64 yol, her biri en çok 32 KB).
const MAX_REQUEST_BYTES: u64 = 64 * 1024;
/// Klasör denetleyen tek yoklamada işlenen en çok istek dosyası.
const MAX_REQUESTS_PER_POLL: usize = 16;
/// Kutuda tek seferde bakılan en çok girdi (bozuk ya da kalabalık klasör yoklamayı yavaşlatmasın).
const MAX_LISTED: usize = 256;

/// Yolu çalınacak dosya olarak kabul eder; kabul edilmezse `None`.
///
/// Kurallar: yerel diskte var olan bir dosya, tam (mutlak) yol, desteklenen uzantı, UTF-8. Ağ
/// yolları (`\\sunucu\…`, `//sunucu/…`) hiç denenmez (`on_disk` kuralı: erişilemeyen sunucu
/// bekletir, Windows parola özetini sunucuya gönderir). `\\?\` ve `\\.\` önekleri de iki ters
/// bölüyle başladığı için aynı kuralla düşer.
pub fn accept(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    if !path.is_absolute() || !has_supported_extension(path) || !on_disk(text) {
        return None;
    }
    Some(path.to_path_buf())
}

fn has_supported_extension(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        SUPPORTED_EXTENSIONS
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}

/// Komut satırı argümanlarından (ilki program yolu) çalınacak dosyaları süzer. Göreli yol,
/// çalışma klasörüne göre mutlaklaştırılır (ikinci kopyanın klasörü çalışan kopyanınkinden farklı
/// olabilir; yol bu yüzden gönderilmeden önce mutlak olmalı). Geçersiz argümanlar sessizce atılır.
/// Sıra korunur, aynı yol bir kez alınır, en çok [`MAX_FILES`] dosya.
pub fn launch_files<I>(args: I) -> Vec<PathBuf>
where
    I: IntoIterator<Item = OsString>,
{
    let mut files: Vec<PathBuf> = Vec::new();
    for arg in args.into_iter().skip(1) {
        let Some(path) = absolute(Path::new(&arg)) else {
            continue;
        };
        if let Some(path) = accept(&path) {
            if !files.contains(&path) {
                files.push(path);
            }
        }
        if files.len() >= MAX_FILES {
            break;
        }
    }
    files
}

/// Göreli yolu çalışma klasörüne göre mutlaklaştırır (`\\?\` biçimine çevirmeden; `canonicalize`
/// Windows'ta onu üretirdi ve ağ yolu kuralına takılırdı).
fn absolute(path: &Path) -> Option<PathBuf> {
    std::path::absolute(path).ok()
}

/// Geri çekme (silme) sonucundan "çalışan kopya aldı mı" kararı. Silme başarılıysa istek alınmamıştı
/// ve geri çekildi (`false`). Dosya yoksa (`NotFound`) ya da başka bir hata varsa (Windows paylaşım
/// ihlali, erişim reddi: çalışan kopya tam o an okuyor) çalışan kopya alıyor demektir (`true`):
/// yoksa dosya hem çalar hem "iletilemedi" denirdi.
fn withdrawn_means_taken(removal: io::Result<()>) -> bool {
    removal.is_err()
}

/// Çalışan kopyanın dinlediği dosya kutusu: bir klasör; her istek `*.istek` adlı, satır başına bir
/// yol içeren küçük metin dosyasıdır. İkinci kopya yazar, çalışan kopya okuyup siler.
#[derive(Debug, Clone)]
pub struct Mailbox {
    dir: PathBuf,
}

impl Mailbox {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Yolları çalışan kopyaya bırakır ve istek dosyasının yolunu döndürür (bkz. [`Self::wait_taken`]).
    /// Dosya bölünmez yazılır (yarım istek okunmaz).
    pub fn post(&self, files: &[PathBuf]) -> io::Result<PathBuf> {
        let mut text = String::new();
        for file in files.iter().take(MAX_FILES) {
            let line = file
                .to_str()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "yol UTF-8 değil"))?;
            text.push_str(line);
            text.push('\n');
        }
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("{}-{nanos}.{REQUEST_EXTENSION}", std::process::id());
        let path = self.dir.join(name);
        crate::atomic_file::write(&path, text.as_bytes())?;
        Ok(path)
    }

    /// Bırakılan isteğin çalışan kopyaca alınmasını (dosyanın silinmesini) en çok `timeout` bekler.
    /// `false`: alınmadı (çalışan kopya kapanıyor, kurulum sürüyor ya da eski sürüm); istek geri
    /// çekilir ki sonradan beklenmedik bir şarkı açmasın.
    pub fn wait_taken(&self, request: &Path, timeout: Duration, step: Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if !request.exists() {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                // Geri çekildi: alınmadı. Dosya tam bu sırada silinmişse çalışan kopya almıştır.
                return withdrawn_means_taken(std::fs::remove_file(request));
            }
            std::thread::sleep(step);
        }
    }

    /// Kutudaki istek dosyaları: yalnızca gerçek dosyalar (klasör, bağ ve `*.istek.tmp` kalıntıları
    /// değil), değişme zamanıyla. Silinemeyen bir girdi tek yoklamayı doldurmasın diye sayı sınırı
    /// yoktur (uzantı süzgecinden sonra en çok [`MAX_LISTED`] istek adayına bakılır; yabancı dosyalar saymaz).
    fn requests(&self) -> Vec<(SystemTime, PathBuf)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == REQUEST_EXTENSION))
            .take(MAX_LISTED)
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                meta.is_file().then_some((meta.modified().ok()?, e.path()))
            })
            .collect()
    }

    /// Bekleyen istekleri okur ve siler; doğrulanmış yolları sırayla döndürür. Süresi geçmiş ya da
    /// aşırı büyük istekler silinip atılır. Okunamayan (başka süreç kullanıyor) ya da silinemeyen
    /// istek silinmez ve içeriği kullanılmaz: sonraki yoklamada yeniden denenir (silinemeyen
    /// dosya her yoklamada yeniden çalmasın diye içeriği silinmeden alınmaz).
    pub fn collect(&self) -> Vec<PathBuf> {
        self.collect_with(|path| std::fs::remove_file(path))
    }

    /// [`Self::collect`]; okunan isteğin silinmesi `remove` ile yapılır (testte silinemeyen istek).
    fn collect_with(&self, remove: impl Fn(&Path) -> io::Result<()>) -> Vec<PathBuf> {
        let now = SystemTime::now();
        let (stale, mut fresh): (Vec<_>, Vec<_>) =
            self.requests().into_iter().partition(|(modified, _)| {
                now.duration_since(*modified)
                    .is_ok_and(|age| age > REQUEST_TTL)
            });
        for (_, path) in stale {
            let _ = std::fs::remove_file(path);
        }
        // Eskiden yeniye: ilk gelen ilk çalınır.
        fresh.sort();
        let mut files: Vec<PathBuf> = Vec::new();
        for (_, path) in fresh.into_iter().take(MAX_REQUESTS_PER_POLL) {
            // Sınır doldu: kalan istekler okunmaz ve SİLİNMEZ, sonraki yoklamaya kalır.
            if files.len() >= MAX_FILES {
                break;
            }
            let oversize = path.metadata().is_ok_and(|m| m.len() > MAX_REQUEST_BYTES);
            let text = if oversize {
                let _ = std::fs::remove_file(&path);
                continue;
            } else {
                match std::fs::read_to_string(&path) {
                    Ok(text) => text,
                    // UTF-8 olmayan içerik hiç düzelmez: silinir. Öteki hatalar (paylaşım ihlali)
                    // geçici olabilir: dokunulmaz, sonraki yoklamada yeniden denenir.
                    Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                        let _ = std::fs::remove_file(&path);
                        continue;
                    }
                    Err(_) => continue,
                }
            };
            // Silinemiyorsa içerik kullanılmaz: kullanılırsa her yoklamada yeniden çalardı.
            if remove(&path).is_err() {
                continue;
            }
            for line in text.lines().map(str::trim).take(MAX_FILES) {
                // Kutudaki içerik de güvenilmez: aynı doğrulama (başka bir yerel süreç yazmış olabilir).
                if let Some(file) = accept(Path::new(line)) {
                    if !files.contains(&file) && files.len() < MAX_FILES {
                        files.push(file);
                    }
                }
            }
        }
        files
    }

    /// Açılışta, geçerlilik süresi dolmuş artık istekleri ve `*.istek.tmp` kalıntılarını siler.
    pub fn clear_stale(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let now = SystemTime::now();
        for entry in entries.flatten().take(MAX_LISTED) {
            let path = entry.path();
            let name = path.to_string_lossy();
            let ours = name.ends_with(&format!(".{REQUEST_EXTENSION}"))
                || name.ends_with(&format!(".{REQUEST_EXTENSION}.tmp"));
            let stale = entry
                .metadata()
                .ok()
                .filter(std::fs::Metadata::is_file)
                .and_then(|m| m.modified().ok())
                .is_some_and(|t| now.duration_since(t).is_ok_and(|age| age > REQUEST_TTL));
            if ours && stale {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// İkinci kopyanın, dosyaları çalışan kopyaya iletme sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forward {
    /// İletilecek dosya yoktu (dosyasız açılış): "zaten açık" denir.
    NoFiles,
    /// Çalışan kopya isteği aldı.
    Delivered,
    /// Dosya iletilemedi (kutuya yazılamadı ya da çalışan kopya almadı): kullanıcıya söylenir.
    Failed,
}

/// İkinci kopyanın yolu: dosyaları kutuya bırakır ve alınmasını en çok `timeout` bekler.
pub fn forward(
    mailbox: Option<&Mailbox>,
    files: &[PathBuf],
    timeout: Duration,
    step: Duration,
) -> Forward {
    if files.is_empty() {
        return Forward::NoFiles;
    }
    // Kutu yoksa ya da yazılamıyorsa (disk dolu, erişim reddi) dosya iletilemedi: "zaten açık"
    // demek dosyanın sessizce kaybolması olurdu.
    let Some(mailbox) = mailbox else {
        return Forward::Failed;
    };
    let Ok(request) = mailbox.post(files) else {
        return Forward::Failed;
    };
    if mailbox.wait_taken(&request, timeout, step) {
        Forward::Delivered
    } else {
        Forward::Failed
    }
}

/// Kutudan dosya geldiğinde çalışan kopyanın yapacağı iş (pencereyi öne getirme, arayüze olay).
/// Tauri kurulunca bir kez verilir; ondan önce gelen dosyalar yalnızca gelen kutusuna konur
/// (arayüz açılırken onları zaten alır).
#[derive(Clone, Default)]
pub struct LaunchNotifier(Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>);

impl LaunchNotifier {
    /// Bildirim işini kurar; ikinci çağrı yok sayılır.
    pub fn set(&self, notify: impl Fn() + Send + Sync + 'static) {
        let _ = self.0.set(Box::new(notify));
    }

    fn notify(&self) {
        if let Some(notify) = self.0.get() {
            notify();
        }
    }
}

/// Kutuyu `poll` aralığıyla yoklayan iş parçacığını (`lyraska-acma`) başlatır: gelen yollar gelen
/// kutusuna konur, sonra bildirilir. Gelen kutusu bırakılınca (tüm `Arc`'lar) iş parçacığı biter.
///
/// Tek örnek kilidi alındıktan ve bekleyen geri yükleme uygulandıktan hemen sonra, kütüphane ve
/// Tauri kurulmadan başlatılır (`lib.rs`, `early_start`): çökme sonrası tam denetim ya da
/// veritabanı göçü saniyeler sürse de ikinci kopyalar beklerken (`FORWARD_WAIT`) istekleri alınır;
/// yoksa kapalıyken on dosyayla açılışta dokuz "iletilemedi" penceresi çıkardı. Geri yükleme
/// sürerken gelen istek kutuda bekler (alınmış sayılmaz). Kilidi tutmayan kopya kutuyu dinlemez:
/// kutu kilidin sahibine aittir. Bildirim kurulmadan alınanlar gelen kutusunda bekler, arayüz
/// açılırken ilk alışta gelir.
pub fn spawn_receiver(
    mailbox: Mailbox,
    inbox: &Arc<LaunchInbox>,
    notifier: LaunchNotifier,
    poll: Duration,
) -> io::Result<std::thread::JoinHandle<()>> {
    let inbox = Arc::downgrade(inbox);
    std::thread::Builder::new()
        .name("lyraska-acma".to_owned())
        .spawn(move || loop {
            std::thread::sleep(poll);
            let Some(inbox) = inbox.upgrade() else {
                return;
            };
            match inbox.receive(|| mailbox.collect()) {
                Received::Closed => return,
                Received::Nothing => {}
                Received::Files => notifier.notify(),
            }
        })
}

/// Alıcının bir yoklamasının sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Received {
    /// Program kapanıyor ([`LaunchInbox::close`]): kutuya dokunulmadı, iş parçacığı biter.
    Closed,
    Nothing,
    Files,
}

/// Çalışan kopyada arayüzün henüz almadığı dosyalar. Arayüz açılırken ve [`LAUNCH_FILES_EVENT`]
/// geldiğinde `launch_files_take` komutuyla alır: dinleyici kurulmadan gelen dosya kaybolmaz.
///
/// Kapanışta ([`Self::close`]) alıcı kutudan istek almayı bırakır: kapanan programın aldığı istek
/// çalınmadan kaybolurdu, ikinci kopya da "iletildi" sanırdı. Kapanıştan sonra bırakılan istek
/// kutuda kalır; yeni kopya (ör. yedekten geri yüklemeden sonraki yeniden açılış) 5 sn içinde
/// açılırsa onu alır, açılmazsa ikinci kopya isteği geri çeker ve "iletilemedi" der.
#[derive(Debug, Default)]
pub struct LaunchInbox(Mutex<InboxState>);

#[derive(Debug, Default)]
struct InboxState {
    files: Vec<PathBuf>,
    closed: bool,
}

impl InboxState {
    fn push(&mut self, files: Vec<PathBuf>) {
        for file in files {
            if self.files.len() < MAX_FILES && !self.files.contains(&file) {
                self.files.push(file);
            }
        }
    }
}

impl LaunchInbox {
    fn state(&self) -> std::sync::MutexGuard<'_, InboxState> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Dosyaları sona ekler (en çok [`MAX_FILES`]; tekrarlar atılır).
    pub fn push(&self, files: Vec<PathBuf>) {
        self.state().push(files);
    }

    /// Bekleyenleri verir ve boşaltır (yollar arayüz için metin).
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.state().files)
            .into_iter()
            .filter_map(|p| p.to_str().map(str::to_owned))
            .collect()
    }

    /// Program kapanıyor: alıcı bundan sonra kutudan istek almaz. Kutunun okunması
    /// ([`Self::receive`]) aynı kilit altında olduğu için dönünce hiçbir istek artık alınmaz.
    pub fn close(&self) {
        self.state().closed = true;
    }

    /// Kapanmadıysa kutuyu okur (`collect`) ve gelenleri ekler; kilit okuma boyunca tutulur.
    fn receive(&self, collect: impl FnOnce() -> Vec<PathBuf>) -> Received {
        let mut state = self.state();
        if state.closed {
            return Received::Closed;
        }
        let files = collect();
        if files.is_empty() {
            return Received::Nothing;
        }
        state.push(files);
        Received::Files
    }
}

/// Programın yeniden başlatılma argümanları (yedekten geri yüklemeden sonra): "Birlikte aç"
/// dosyaları çıkarılır, program yolu ve öteki argümanlar kalır. Yoksa ilk açılışın dosyası yeni
/// kopyada yeniden çalar ve kaldığı yerden sürdürmenin önüne geçerdi (dosya sürdürmeyi yener).
pub fn without_launch_files<I>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    let program = args.next();
    program
        .into_iter()
        .chain(args.filter(|arg| {
            absolute(Path::new(arg))
                .and_then(|path| accept(&path))
                .is_none()
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    fn song(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"x").unwrap();
        path
    }

    fn args(items: &[&str]) -> Vec<OsString> {
        std::iter::once("lyraska.exe")
            .chain(items.iter().copied())
            .map(OsString::from)
            .collect()
    }

    #[test]
    fn var_olan_desteklenen_dosya_kabul_edilir_buyuk_harf_de() {
        let dir = temp_path("ac-kabul");
        let a = song(&dir, "a.flac");
        let b = song(&dir, "B.MP3");
        assert_eq!(accept(&a), Some(a));
        assert_eq!(accept(&b), Some(b));
    }

    #[test]
    fn desteklenmeyen_uzanti_olmayan_dosya_klasor_ve_goreli_yol_reddedilir() {
        let dir = temp_path("ac-red");
        let txt = song(&dir, "not.txt");
        let noext = song(&dir, "uzantisiz");
        assert_eq!(accept(&txt), None);
        assert_eq!(accept(&noext), None);
        assert_eq!(accept(&dir.join("yok.flac")), None);
        // Klasör adı şarkı uzantılı olsa bile dosya değildir.
        let folder = dir.join("albüm.flac");
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(accept(&folder), None);
        assert_eq!(accept(Path::new("a.flac")), None);
    }

    #[test]
    fn ag_yollari_ve_windows_onekleri_hic_denenmeden_reddedilir() {
        for p in [
            r"\\sunucu\paylasim\a.flac",
            "//sunucu/paylasim/a.flac",
            r"\\?\C:\Müzik\a.flac",
            r"\\.\pipe\a.flac",
            r"\\?\UNC\sunucu\a.flac",
        ] {
            assert_eq!(accept(Path::new(p)), None, "{p}");
        }
    }

    #[test]
    fn argumanlardan_gecerli_dosyalar_sirayla_ve_tekrarsiz_suzulur() {
        let dir = temp_path("ac-args");
        let a = song(&dir, "a.flac");
        let b = song(&dir, "b.ogg");
        let a_text = a.to_str().unwrap();
        let b_text = b.to_str().unwrap();
        let files = launch_files(args(&[
            "--bayrak",
            a_text,
            "yok.mp3",
            b_text,
            a_text,
            r"\\sunucu\a.flac",
        ]));
        assert_eq!(files, vec![a, b]);
        // Program yolundan başka argüman yoksa dosya yok.
        assert!(launch_files(args(&[])).is_empty());
    }

    #[test]
    fn goreli_arguman_calisma_klasorune_gore_mutlaklasir() {
        // Test sürecinin çalışma klasöründe (paralel testleri bozmamak için klasör değiştirmeden):
        // Cargo.toml var ama uzantısı desteklenmiyor → reddedilir; mutlaklaştırma hata vermez.
        assert!(launch_files(args(&["Cargo.toml"])).is_empty());
        let abs = absolute(Path::new("a.flac")).unwrap();
        assert!(abs.is_absolute());
    }

    #[test]
    fn dosya_sayisi_sinirlidir() {
        let dir = temp_path("ac-sinir");
        let names: Vec<String> = (0..MAX_FILES + 5).map(|i| format!("{i}.wav")).collect();
        let items: Vec<String> = names
            .iter()
            .map(|n| song(&dir, n).to_str().unwrap().to_owned())
            .collect();
        let refs: Vec<&str> = items.iter().map(String::as_str).collect();
        assert_eq!(launch_files(args(&refs)).len(), MAX_FILES);
    }

    #[test]
    fn kutuya_birakilan_yollar_okunur_ve_istek_silinir() {
        let dir = temp_path("ac-kutu");
        let a = song(&dir, "a.flac");
        let b = song(&dir, "b.m4a");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        assert!(mailbox.collect().is_empty());
        mailbox.post(std::slice::from_ref(&a)).unwrap();
        mailbox.post(&[b.clone(), a.clone()]).unwrap();
        assert_eq!(mailbox.collect(), vec![a, b]);
        // Okunan istekler silindi.
        assert!(mailbox.collect().is_empty());
        assert_eq!(
            std::fs::read_dir(dir.join("acma-kutusu")).unwrap().count(),
            0
        );
    }

    #[test]
    fn kutudaki_gecersiz_ve_agdaki_yollar_atilir() {
        let dir = temp_path("ac-kutu-kotu");
        let good = song(&dir, "iyi.opus");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let body = format!(
            "\\\\sunucu\\a.flac\n/yok/yok.mp3\n{}\nnot.txt\n",
            good.display()
        );
        std::fs::write(box_dir.join("1-1.istek"), body).unwrap();
        // Uzantısı farklı dosyaya dokunulmaz.
        std::fs::write(box_dir.join("baska.txt"), "x").unwrap();
        let mailbox = Mailbox::new(box_dir.clone());
        assert_eq!(mailbox.collect(), vec![good]);
        assert!(box_dir.join("baska.txt").exists());
    }

    #[test]
    fn asiri_buyuk_istek_okunmadan_silinir() {
        let dir = temp_path("ac-kutu-buyuk");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let big = format!(
            "{}\n{}",
            good.display(),
            "x".repeat(MAX_REQUEST_BYTES as usize)
        );
        std::fs::write(box_dir.join("1-1.istek"), big).unwrap();
        let mailbox = Mailbox::new(box_dir.clone());
        assert!(mailbox.collect().is_empty());
        assert!(!box_dir.join("1-1.istek").exists());
    }

    #[test]
    fn suresi_gecen_istek_acilmaz_ama_silinir() {
        let dir = temp_path("ac-kutu-eski");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let request = box_dir.join("1-1.istek");
        std::fs::write(&request, format!("{}\n", good.display())).unwrap();
        let old = SystemTime::now() - REQUEST_TTL - Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&request)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let mailbox = Mailbox::new(box_dir);
        // Açılışta temizlik de, yoklama da eskiyi atar.
        mailbox.clear_stale();
        assert!(!request.exists());
        std::fs::write(&request, format!("{}\n", good.display())).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&request)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(mailbox.collect().is_empty());
        assert!(!request.exists());
    }

    #[test]
    fn taze_istek_acilista_temizlikten_kurtulur() {
        let dir = temp_path("ac-kutu-taze");
        let good = song(&dir, "iyi.flac");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        mailbox.post(std::slice::from_ref(&good)).unwrap();
        mailbox.clear_stale();
        assert_eq!(mailbox.collect(), vec![good]);
    }

    #[test]
    fn uzantilar_kurulum_dosyasiyla_ayni() {
        // windows/hooks.nsh "Birlikte aç" listesini kurar: programın çaldığı biçimler eksi video kapları.
        const VIDEO: [&str; 2] = ["mp4", "webm"];
        let hooks = include_str!("../windows/hooks.nsh");
        let mut listed: Vec<&str> = hooks
            .lines()
            .filter_map(|l| l.trim().strip_prefix("!insertmacro ${ACTION} \""))
            .filter_map(|l| l.strip_suffix('"'))
            .collect();
        let mut expected: Vec<&str> = SUPPORTED_EXTENSIONS
            .iter()
            .copied()
            .filter(|e| !VIDEO.contains(e))
            .collect();
        listed.sort_unstable();
        expected.sort_unstable();
        assert_eq!(listed, expected);
        // Program video kaplarını yine çalar (komut satırı, sürükle-bırak).
        assert!(VIDEO.iter().all(|e| SUPPORTED_EXTENSIONS.contains(e)));
        // Varsayılan sınıfı çalan ilişkilendirme (Tauri'nin fileAssociations'ı) kullanılmaz.
        let conf = include_str!("../tauri.conf.json");
        assert!(!conf.contains("fileAssociations"));
        assert!(conf.contains("\"installerHooks\": \"windows/hooks.nsh\""));
    }

    fn set_age(path: &Path, age: Duration) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - age)
            .unwrap();
    }

    #[test]
    fn video_dosyasi_komut_satirindan_yine_calinir() {
        let dir = temp_path("ac-video");
        let video = song(&dir, "klip.mp4");
        assert_eq!(accept(&video), Some(video));
    }

    #[test]
    fn goreli_arguman_gercek_dosyayla_mutlaklasir() {
        let cwd = std::env::current_dir().unwrap();
        let name = format!("ac_goreli_{}.flac", std::process::id());
        std::fs::write(cwd.join(&name), b"x").unwrap();
        let files = launch_files(args(&[&name]));
        let _ = std::fs::remove_file(cwd.join(&name));
        assert_eq!(files, vec![cwd.join(&name)]);
    }

    #[cfg(unix)]
    #[test]
    fn utf8_olmayan_yol_reddedilir_ve_kutuya_birakilmaz() {
        use std::os::unix::ffi::OsStrExt;
        let dir = temp_path("ac-utf8");
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join(std::ffi::OsStr::from_bytes(b"\xff\xfe.flac"));
        std::fs::write(&bad, b"x").unwrap();
        assert_eq!(accept(&bad), None);
        assert!(launch_files([OsString::from("lyraska"), bad.clone().into()]).is_empty());
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        assert!(mailbox.post(&[bad]).is_err());
    }

    #[test]
    fn istek_tmp_kalintisi_okunmaz_ve_acilista_temizlenir() {
        let dir = temp_path("ac-tmp");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let tmp = box_dir.join("1-1.istek.tmp");
        std::fs::write(&tmp, format!("{}\n", good.display())).unwrap();
        let mailbox = Mailbox::new(box_dir);
        assert!(mailbox.collect().is_empty());
        assert!(tmp.exists());
        // Taze kalıntıya dokunulmaz (yazılmakta olan istek olabilir); eskisi silinir.
        mailbox.clear_stale();
        assert!(tmp.exists());
        set_age(&tmp, REQUEST_TTL + Duration::from_secs(5));
        mailbox.clear_stale();
        assert!(!tmp.exists());
    }

    #[test]
    fn istek_adli_klasorler_kutuyu_tikamaz_ve_silinmez() {
        let dir = temp_path("ac-klasor");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        // 20 klasör, hepsi `.istek` adlı; gerçek istek yine alınır.
        for i in 0..20 {
            std::fs::create_dir_all(box_dir.join(format!("{i}.istek"))).unwrap();
        }
        let mailbox = Mailbox::new(box_dir.clone());
        mailbox.post(std::slice::from_ref(&good)).unwrap();
        assert_eq!(mailbox.collect(), vec![good]);
        mailbox.clear_stale();
        assert!(box_dir.join("0.istek").is_dir());
    }

    #[test]
    fn okunamayan_istek_silinmez_utf8_olmayan_silinir() {
        let dir = temp_path("ac-okunamaz");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        // UTF-8 olmayan içerik hiç düzelmez: silinir.
        std::fs::write(box_dir.join("1-1.istek"), [0xff, 0xfe, 0xfd]).unwrap();
        let mailbox = Mailbox::new(box_dir.clone());
        assert!(mailbox.collect().is_empty());
        assert!(!box_dir.join("1-1.istek").exists());
        // Dosya olmayan ama istek adlı girdi (okunamaz): silinmez, sonraki yoklamaya kalır.
        let dir_entry = box_dir.join("2-2.istek");
        std::fs::create_dir_all(&dir_entry).unwrap();
        assert!(mailbox.collect().is_empty());
        assert!(dir_entry.is_dir());
        mailbox.post(std::slice::from_ref(&good)).unwrap();
        assert_eq!(mailbox.collect(), vec![good]);
    }

    #[test]
    fn crlf_bos_satir_ve_bosluklu_satirlar_okunur() {
        let dir = temp_path("ac-crlf");
        let a = song(&dir, "a.flac");
        let b = song(&dir, "b.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let body = format!("\r\n{}\r\n\r\n  {}  \r\n\n", a.display(), b.display());
        std::fs::write(box_dir.join("1-1.istek"), body).unwrap();
        assert_eq!(Mailbox::new(box_dir).collect(), vec![a, b]);
    }

    #[test]
    fn yoklama_basina_16_istek_ve_istek_basina_64_dosya_siniri() {
        let dir = temp_path("ac-sinir2");
        let box_dir = dir.join("acma-kutusu");
        let mailbox = Mailbox::new(box_dir.clone());
        let songs: Vec<PathBuf> = (0..40).map(|i| song(&dir, &format!("{i}.wav"))).collect();
        // 40 istek: bir yoklamada en çok 16'sı işlenir, kalanı bir sonrakine kalır.
        for s in &songs {
            mailbox.post(std::slice::from_ref(s)).unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(mailbox.collect().len(), MAX_REQUESTS_PER_POLL);
        assert_eq!(mailbox.collect().len(), MAX_REQUESTS_PER_POLL);
        assert_eq!(mailbox.collect().len(), 40 - 2 * MAX_REQUESTS_PER_POLL);
        assert!(mailbox.collect().is_empty());
        // Tek istekte MAX_FILES + 10 satır: MAX_FILES'ta kesilir.
        let many: Vec<PathBuf> = (0..MAX_FILES + 10)
            .map(|i| song(&dir, &format!("m{i}.wav")))
            .collect();
        let body: String = many.iter().map(|p| format!("{}\n", p.display())).collect();
        std::fs::write(box_dir.join("9-9.istek"), body).unwrap();
        assert_eq!(mailbox.collect().len(), MAX_FILES);
    }

    #[test]
    fn istek_alinmazsa_bekleyen_geri_cekilir_alinirsa_true_doner() {
        let dir = temp_path("ac-bekle");
        let good = song(&dir, "iyi.flac");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        let request = mailbox.post(std::slice::from_ref(&good)).unwrap();
        let step = Duration::from_millis(5);
        // Kimse almıyor: false döner ve istek geri çekilir (sonradan çalmaz).
        assert!(!mailbox.wait_taken(&request, Duration::from_millis(80), step));
        assert!(!request.exists());
        assert!(mailbox.collect().is_empty());
        // Çalışan kopya biraz sonra alıyor: true.
        let request = mailbox.post(std::slice::from_ref(&good)).unwrap();
        let taker = mailbox.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            taker.collect()
        });
        assert!(mailbox.wait_taken(&request, Duration::from_secs(5), step));
        assert_eq!(handle.join().unwrap(), vec![good]);
    }

    #[test]
    fn geri_cekme_sonucu_paylasim_ihlalinde_aliniyor_sayilir() {
        // Silme başarılı: istek geri çekildi, alınmadı.
        assert!(!withdrawn_means_taken(Ok(())));
        // Dosya tam o sırada silindi: çalışan kopya aldı.
        assert!(withdrawn_means_taken(Err(io::ErrorKind::NotFound.into())));
        // Windows paylaşım ihlali ya da erişim reddi: çalışan kopya şu an okuyor, "alınıyor".
        assert!(withdrawn_means_taken(Err(
            io::ErrorKind::PermissionDenied.into()
        )));
        assert!(withdrawn_means_taken(Err(io::Error::from_raw_os_error(32))));
    }

    #[test]
    fn yabanci_girdiler_gercek_istegi_gizlemez() {
        let dir = temp_path("ac-yabanci");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        for i in 0..(MAX_LISTED * 12) {
            std::fs::write(box_dir.join(format!("yabanci-{i}.txt")), b"x").unwrap();
        }
        let mailbox = Mailbox::new(box_dir);
        mailbox.post(std::slice::from_ref(&good)).unwrap();
        assert_eq!(mailbox.collect(), vec![good]);
    }

    #[test]
    fn dolu_yoklamada_kalan_istekler_silinmez_sonraki_yoklamaya_kalir() {
        let dir = temp_path("ac-dolu");
        let box_dir = dir.join("acma-kutusu");
        std::fs::create_dir_all(&box_dir).unwrap();
        let mailbox = Mailbox::new(box_dir.clone());
        // 40'ar şarkılık üç istek: ilki 40, ikincisinin 24'ü sığar (64; sığmayan satırlar atılır),
        // üçüncü okunmadan kalır.
        let songs: Vec<PathBuf> = (0..120).map(|i| song(&dir, &format!("d{i}.wav"))).collect();
        for chunk in songs.chunks(40) {
            let body: String = chunk.iter().map(|p| format!("{}\n", p.display())).collect();
            let name = format!("{}.istek", chunk[0].file_stem().unwrap().to_string_lossy());
            std::fs::write(box_dir.join(name), body).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(mailbox.collect().len(), MAX_FILES);
        // Üçüncü istek okunmadı, silinmedi.
        assert_eq!(std::fs::read_dir(&box_dir).unwrap().count(), 1);
        assert_eq!(mailbox.collect().len(), 40);
        assert!(mailbox.collect().is_empty());
    }

    #[test]
    fn istek_120_sn_gecerlidir() {
        assert_eq!(REQUEST_TTL, Duration::from_secs(120));
        let dir = temp_path("ac-ttl");
        let good = song(&dir, "iyi.flac");
        let box_dir = dir.join("acma-kutusu");
        let mailbox = Mailbox::new(box_dir);
        let request = mailbox.post(std::slice::from_ref(&good)).unwrap();
        // 90 sn önceki istek (kurulumu uzun süren çalışan kopya) hâlâ geçerli.
        set_age(&request, Duration::from_secs(90));
        assert_eq!(mailbox.collect(), vec![good]);
    }

    #[test]
    fn gelen_kutusu_en_cok_64_dosya_tutar() {
        let inbox = LaunchInbox::default();
        let many: Vec<PathBuf> = (0..MAX_FILES + 10)
            .map(|i| PathBuf::from(format!("/m/{i}.flac")))
            .collect();
        inbox.push(many);
        assert_eq!(inbox.take().len(), MAX_FILES);
    }

    #[test]
    fn gelen_kutusu_birikir_tekrarsiz_ve_bir_kez_alinir() {
        let inbox = LaunchInbox::default();
        assert!(inbox.take().is_empty());
        inbox.push(vec![PathBuf::from("/a.flac")]);
        inbox.push(vec![PathBuf::from("/a.flac"), PathBuf::from("/b.flac")]);
        assert_eq!(
            inbox.take(),
            vec!["/a.flac".to_owned(), "/b.flac".to_owned()]
        );
        assert!(inbox.take().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn cift_bolulu_yol_ayni_dosyaya_ulassa_da_ag_yolu_sayilir() {
        // Linux'ta `//tmp/x/a.flac` ile `/tmp/x/a.flac` aynı dosyadır: ret yalnızca ağ yolu
        // kuralından gelebilir (dosya var, uzantı uygun, yol mutlak).
        let dir = temp_path("ac-cift-bolu");
        let file = song(&dir, "a.flac");
        let doubled = PathBuf::from(format!("/{}", file.display()));
        assert!(doubled.is_file(), "deneme yolu gerçek dosyaya ulaşmalı");
        assert_eq!(accept(&file), Some(file.clone()));
        assert_eq!(accept(&doubled), None);
        // Kutudan gelen satır da aynı kurala takılır.
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        mailbox.post(&[doubled]).unwrap();
        assert!(mailbox.collect().is_empty());
    }

    #[test]
    fn silinemeyen_istek_kullanilmaz_ve_yeniden_calmaz() {
        let dir = temp_path("ac-silinemez");
        let a = song(&dir, "a.flac");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        let request = mailbox.post(std::slice::from_ref(&a)).unwrap();
        let locked = |_: &Path| Err(io::Error::new(io::ErrorKind::PermissionDenied, "kilitli"));
        // Her yoklamada silinemiyor: içerik bir kez bile alınmaz (yoksa her yoklamada çalardı).
        for _ in 0..3 {
            assert!(mailbox.collect_with(locked).is_empty());
        }
        assert!(request.exists());
        // Kilit kalkınca bir kez alınır.
        assert_eq!(mailbox.collect(), vec![a]);
        assert!(mailbox.collect().is_empty());
    }

    #[test]
    fn kutuya_yazilamazsa_iletilemedi_denir_dosyasizsa_zaten_acik() {
        let dir = temp_path("ac-ilet");
        let a = song(&dir, "a.flac");
        let step = Duration::from_millis(5);
        let wait = Duration::from_millis(30);
        // Kutu klasörünün yerinde bir dosya var (ya da disk dolu): istek yazılamaz.
        let blocked = dir.join("dosya-olan-kutu");
        std::fs::write(&blocked, b"x").unwrap();
        let mailbox = Mailbox::new(blocked.join("acma-kutusu"));
        let files = std::slice::from_ref(&a);
        assert_eq!(forward(Some(&mailbox), files, wait, step), Forward::Failed);
        // Veri klasörü hiç bulunamadıysa da dosya iletilemedi.
        assert_eq!(forward(None, files, wait, step), Forward::Failed);
        assert_eq!(forward(Some(&mailbox), &[], wait, step), Forward::NoFiles);
        assert_eq!(forward(None, &[], wait, step), Forward::NoFiles);
        // Kimse almazsa da iletilemedi; alınırsa iletildi.
        let open = Mailbox::new(dir.join("acma-kutusu"));
        assert_eq!(forward(Some(&open), files, wait, step), Forward::Failed);
        let inbox = Arc::new(LaunchInbox::default());
        spawn_receiver(open.clone(), &inbox, LaunchNotifier::default(), step).unwrap();
        assert_eq!(
            forward(Some(&open), files, Duration::from_secs(5), step),
            Forward::Delivered
        );
    }

    #[test]
    fn kutu_kurulum_bitmeden_alinir_bildirim_kurulunca_gider() {
        // Soğuk açılış: kilit alındı, kütüphane açılıyor (çökme sonrası denetim, göç). Kurulumun
        // süresi enjekte edilir: bildirim, ikinci kopyanın bekleme süresi dolduktan SONRA kurulur.
        let dir = temp_path("ac-soguk");
        let first = song(&dir, "ilk.flac");
        let a = song(&dir, "a.flac");
        let b = song(&dir, "b.flac");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        let inbox = Arc::new(LaunchInbox::default());
        inbox.push(vec![first.clone()]);
        let notifier = LaunchNotifier::default();
        let step = Duration::from_millis(5);
        spawn_receiver(mailbox.clone(), &inbox, notifier.clone(), step).unwrap();
        let wait = Duration::from_millis(300);
        // İkinci kopya: kurulum sürerken bile istek alınır, "iletilemedi" denmez.
        assert_eq!(
            forward(Some(&mailbox), std::slice::from_ref(&a), wait, step),
            Forward::Delivered
        );
        // Kurulum ancak şimdi bitti (gecikme > bekleme süresi).
        std::thread::sleep(wait);
        let notified = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&notified);
        notifier.set(move || {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        // Arayüzün ilk alışı: ilk kopyanın dosyası ve kutudan gelen tek seferde, sırayla.
        let text = |p: &PathBuf| p.to_str().unwrap().to_owned();
        assert_eq!(inbox.take(), vec![text(&first), text(&a)]);
        // Kurulumdan sonra gelen dosya gelen kutusuna konur ve bildirilir.
        assert_eq!(
            forward(
                Some(&mailbox),
                std::slice::from_ref(&b),
                Duration::from_secs(5),
                step
            ),
            Forward::Delivered
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while notified.load(std::sync::atomic::Ordering::SeqCst) == 0 {
            assert!(std::time::Instant::now() < deadline, "bildirim gelmedi");
            std::thread::sleep(step);
        }
        assert_eq!(inbox.take(), vec![text(&b)]);
    }

    #[test]
    fn kapanan_kopya_kutudan_istek_almaz_istek_yeni_kopyaya_kalir() {
        // Yedekten geri yüklemede eski kopya kapanırken (kapanış adımları bitti, süreç henüz
        // sonlanmadı) gelen istek eski kopyaca alınırsa çalınmadan kaybolur, ikinci kopya da
        // "iletildi" sanır. Kapanan kopya kutuya dokunmaz; istek yeni kopyanın alıcısına kalır.
        let dir = temp_path("ac-kapanis");
        let a = song(&dir, "a.flac");
        let mailbox = Mailbox::new(dir.join("acma-kutusu"));
        let step = Duration::from_millis(5);
        let old = Arc::new(LaunchInbox::default());
        let receiver =
            spawn_receiver(mailbox.clone(), &old, LaunchNotifier::default(), step).unwrap();
        old.close();
        // Kapanmış alıcı biter (gelen kutusu hâlâ yaşasa da); bitmezse test takılmaz, düşer.
        crate::audio::test_util::join_within(receiver, Duration::from_secs(5));
        assert_eq!(
            forward(
                Some(&mailbox),
                std::slice::from_ref(&a),
                Duration::from_millis(100),
                step
            ),
            Forward::Failed,
            "kimse almadıysa ikinci kopya iletilemedi demeli"
        );
        assert!(old.take().is_empty());
        // Yeni kopya açıkken bırakılan istek yeni kopyaya gider.
        let new = Arc::new(LaunchInbox::default());
        spawn_receiver(mailbox.clone(), &new, LaunchNotifier::default(), step).unwrap();
        assert_eq!(
            forward(
                Some(&mailbox),
                std::slice::from_ref(&a),
                Duration::from_secs(5),
                step
            ),
            Forward::Delivered
        );
        assert_eq!(new.take(), vec![a.to_str().unwrap().to_owned()]);
        // Kapanmış gelen kutusu okumaz bile (kilit altında karar).
        let read = std::cell::Cell::new(false);
        assert_eq!(
            old.receive(|| {
                read.set(true);
                Vec::new()
            }),
            Received::Closed
        );
        assert!(!read.get());
    }

    #[test]
    fn yeniden_baslatma_birlikte_ac_dosyalarini_tasimaz() {
        // İlk açılış "Birlikte aç" ile olduysa, geri yüklemeden sonraki yeniden başlatma aynı
        // dosyayı yeniden çalıp kaldığı yerden sürdürmeyi ezmesin; öteki argümanlar kalır.
        let dir = temp_path("ac-yeniden");
        let a = song(&dir, "a.flac");
        let text = song(&dir, "not.txt");
        let missing = dir.join("yok.flac");
        let given: Vec<OsString> = vec![
            "lyraska.exe".into(),
            a.clone().into_os_string(),
            "--bayrak".into(),
            text.clone().into_os_string(),
            missing.clone().into_os_string(),
        ];
        let kept = without_launch_files(given.clone());
        assert_eq!(
            kept,
            vec![
                OsString::from("lyraska.exe"),
                OsString::from("--bayrak"),
                text.into_os_string(),
                missing.into_os_string(),
            ]
        );
        // Kalan argümanlardan yeni kopya hiçbir dosya çıkarmaz; özgün argümanlardan çıkarırdı.
        assert!(launch_files(kept).is_empty());
        assert_eq!(launch_files(given), vec![a]);
        // Program yolu tek başına ya da hiç argüman yoksa olduğu gibi.
        assert_eq!(
            without_launch_files(vec![OsString::from("lyraska.exe")]),
            vec![OsString::from("lyraska.exe")]
        );
        assert!(without_launch_files(Vec::new()).is_empty());
    }
}
