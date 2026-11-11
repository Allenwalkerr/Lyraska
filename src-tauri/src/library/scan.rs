//! Klasör taraması: ses dosyalarını bulur, etiketlerini okur ve kütüphaneyi günceller.
//!
//! - Değişmeyen dosyalar (aynı boyut ve değişme zamanı) yeniden okunmaz.
//! - Etiketler birkaç iş parçacığında paralel okunur.
//! - Diskte artık olmayan dosyalar kütüphaneden çıkarılır.
//! - Okunamayan (bozuk ya da desteklenmeyen) dosyalar atlanır, tarama sürer.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use walkdir::WalkDir;

use super::db::FileStamp;
use super::{FolderRow, Library, LibraryError};
use crate::analysis::background::CrashGuard;
use crate::audio::decode::{Decoder, TrackInfo, SUPPORTED_EXTENSIONS};

/// Veritabanına tek işlemde yazılan şarkı sayısı.
const BATCH: usize = 200;
/// Etiket okuyan en fazla iş parçacığı.
const MAX_WORKERS: usize = 4;

/// Arayüze gösterilen tarama durumu (iş parçacıkları arasında paylaşılır).
#[derive(Debug, Default)]
pub struct ScanState {
    scanning: AtomicBool,
    found: AtomicUsize,
    processed: AtomicUsize,
    cancel: AtomicBool,
    /// Yalnızca süren klasörün taraması durdurulsun (kaynak kütüphaneden çıkarıldı).
    cancel_folder: AtomicBool,
    current: Mutex<Option<String>>,
    /// Çökme döngüsü koruması ve önceki açılışlarda programı kapatmış (atlanacak) dosyalar.
    guard: OnceLock<(CrashGuard, HashSet<(PathBuf, FileStamp)>)>,
}

/// Tarama durumunun anlık görüntüsü.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ScanProgress {
    pub scanning: bool,
    /// Taranan klasördeki ses dosyası sayısı.
    pub found: usize,
    /// İşlenen dosya sayısı (değişmeyenler dahil).
    pub processed: usize,
    /// Şu an taranan klasör.
    pub current: Option<String>,
}

/// Bir klasör taramasının özeti.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub found: usize,
    /// Etiketi okunup eklenen ya da güncellenen dosya sayısı.
    pub updated: usize,
    /// Değişmediği için atlanan dosya sayısı.
    pub unchanged: usize,
    /// Okunamadığı için atlanan dosya sayısı.
    pub failed: usize,
    /// Diskten silindiği için kütüphaneden çıkarılan dosya sayısı.
    pub removed: usize,
    /// Okunamayan (izin, ağ kopması, G/Ç hatası) alt klasör ya da dosya sayısı. Bunların
    /// altındaki bilinen şarkılar "silinmiş" sayılmaz: tarama onlara dokunmaz.
    pub unreadable: usize,
    /// Kök okunabildiği halde bilinen şarkıların **hiçbiri** (en az 20 şarkılık kaynakta yarıdan
    /// fazlası) bulunamadı (çıkarılmış disk, bağlanmamış ağ paylaşımı, sürücü harfini başka disk
    /// almış): bunlar silinmiş sayılmaz, kütüphanede kalır (KUT-01).
    pub suspicious: usize,
}

impl ScanState {
    pub fn progress(&self) -> ScanProgress {
        ScanProgress {
            scanning: self.scanning.load(Ordering::Acquire),
            found: self.found.load(Ordering::Relaxed),
            processed: self.processed.load(Ordering::Relaxed),
            current: self.current.lock().ok().and_then(|c| c.clone()),
        }
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::Acquire)
    }

    /// Çökme döngüsü korumasını kurar (taramadan önce, bir kez). Sürüm derlemesi panikte kapanır:
    /// etiketi okunurken programı kapatan bir dosya kütüphane klasöründe kalsaydı program her
    /// açılışta aynı dosyada yeniden kapanırdı. İki kez kapatan dosya atlanır; döner: atlananlar.
    pub fn set_crash_guard(&self, guard: CrashGuard) -> Vec<PathBuf> {
        let skip = guard.recover();
        let mut skipped: Vec<PathBuf> = skip.iter().map(|(path, _)| path.clone()).collect();
        skipped.sort();
        let _ = self.guard.set((guard, skip));
        skipped
    }

    /// Süren taramayı durdurur (program kapanırken).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    fn cancel_folder(&self) {
        self.cancel_folder.store(true, Ordering::Release);
    }

    fn begin(&self, folder: &str) {
        self.found.store(0, Ordering::Relaxed);
        self.processed.store(0, Ordering::Relaxed);
        self.cancel_folder.store(false, Ordering::Release);
        if let Ok(mut current) = self.current.lock() {
            *current = Some(folder.to_owned());
        }
    }

    pub(super) fn set_scanning(&self, scanning: bool) {
        self.scanning.store(scanning, Ordering::Release);
        if !scanning {
            if let Ok(mut current) = self.current.lock() {
                *current = None;
            }
        }
    }
}

/// Verilen klasörleri sırayla tarar. Tarama süresince `state.scanning` açıktır (testler; program
/// `service::run_scan` ile tarar).
#[cfg(test)]
pub fn scan_folders(
    library: &Mutex<Library>,
    folders: &[FolderRow],
    state: &ScanState,
) -> Result<ScanSummary, LibraryError> {
    state.set_scanning(true);
    let mut total = ScanSummary::default();
    let result = folders.iter().try_for_each(|folder| {
        let summary = scan_folder(library, folder, state)?;
        total.found += summary.found;
        total.updated += summary.updated;
        total.unchanged += summary.unchanged;
        total.failed += summary.failed;
        total.removed += summary.removed;
        total.unreadable += summary.unreadable;
        total.suspicious += summary.suspicious;
        Ok(())
    });
    state.set_scanning(false);
    result.map(|()| total)
}

/// Tek bir kaynağı (klasör ya da tek şarkı) tarar ve kütüphaneyi günceller.
pub fn scan_folder(
    library: &Mutex<Library>,
    folder: &FolderRow,
    state: &ScanState,
) -> Result<ScanSummary, LibraryError> {
    scan_folder_within(library, folder, None, state)
}

/// [`scan_folder`] gibi; `within` verilirse yalnızca kaynağın o alt klasörü dolaşılır ve yalnızca
/// oradaki bilinen şarkılar silinmiş sayılabilir (klasör izleme: `D:\` gibi bütün bir sürücüde
/// tek bir indirme bütün diski dolaştırmasın). Alt klasör artık yoksa kaynağın içindeki en yakın
/// var olan üst klasör taranır; kaynağın dışındaysa ya da kökün kendisiyse bütün kaynak.
pub fn scan_folder_within(
    library: &Mutex<Library>,
    folder: &FolderRow,
    within: Option<&Path>,
    state: &ScanState,
) -> Result<ScanSummary, LibraryError> {
    scan(library, folder, within, state, None)
}

/// Bütün kaynağı tarar; kullanıcı bulunamayan `missing` şarkının gerçekten silindiğini onayladı
/// ("Yine de çıkar"): şüpheli silme koruması bu kez uygulanmaz. Onaylanandan fazlası yok
/// görünüyorsa (ör. bu arada ağ paylaşımı yarım bağlandı) onay onları kapsamaz, koruma yine
/// uygulanır. Kök hiç yoksa (disk takılı değil) yine hiçbir şeye dokunulmaz.
pub fn scan_folder_confirmed(
    library: &Mutex<Library>,
    folder: &FolderRow,
    state: &ScanState,
    missing: usize,
) -> Result<ScanSummary, LibraryError> {
    scan(library, folder, None, state, Some(missing))
}

fn scan(
    library: &Mutex<Library>,
    folder: &FolderRow,
    within: Option<&Path>,
    state: &ScanState,
    confirmed: Option<usize>,
) -> Result<ScanSummary, LibraryError> {
    state.begin(&folder.path);
    let root = Path::new(&folder.path);
    if !(root.is_dir() || root.is_file() && is_audio(root)) {
        return Err(LibraryError::FolderMissing(folder.path.clone()));
    }
    let scope = within.and_then(|within| subtree_scope(root, within));

    let (files, unreadable, skipped) = find_audio_files(scope.unwrap_or(root));
    state.found.store(files.len(), Ordering::Relaxed);
    // Alt klasör taramasında yalnızca oradaki bilinen şarkılar yüklenir (bütün bir sürücünün
    // kaydı kütüphane kilidi altında yüklenmesin).
    let known = match scope {
        Some(scope) => {
            let mut known = lock(library)?.known_files_under(folder.id, scope)?;
            known.retain(|path, _| Path::new(path).starts_with(scope));
            known
        }
        None => lock(library)?.known_files(folder.id)?,
    };

    let on_disk: HashSet<String> = files
        .iter()
        .map(|(p, _)| p.to_string_lossy().into_owned())
        .collect();
    // Atlanan klasörlerin (geri dönüşüm kutusu vb.) altındaki eski kayıtlar da silinmez.
    let untouched: Vec<PathBuf> = unreadable.iter().chain(skipped.iter()).cloned().collect();
    let mut removed = removal_candidates(known.keys(), &on_disk, &untouched);
    // Kütüphanede şarkı vardı ama diskte hiçbiri (büyük kaynakta çoğu) yok: büyük olasılıkla
    // disk takılı değil, ağ paylaşımı bağlı değil ya da sürücü harfini başka disk aldı. Hepsini silmek, geri gelince bütün kütüphaneyi (analizleriyle)
    // baştan kurdurur; onun yerine hiçbirine dokunulmaz ve kullanıcıya söylenir.
    // Alt klasör taramasında uygulanmaz: kök de alt klasör de yerinde (disk takılı); bir albüm
    // klasöründeki bütün şarkıların silinmesi gerçek bir silmedir.
    // Kullanıcının onayı yalnızca onayladığı kadar şarkıyı kapsar.
    let confirmed = confirmed.is_some_and(|missing| removed.len() <= missing);
    let suspicious =
        if !confirmed && scope.is_none() && is_suspicious_removal(known.len(), removed.len()) {
            std::mem::take(&mut removed).len()
        } else {
            0
        };
    let to_read: Vec<(PathBuf, FileStamp)> = files
        .into_iter()
        .filter(|(path, stamp)| {
            known
                .get(path.to_string_lossy().as_ref())
                .copied()
                .flatten()
                != Some(*stamp)
        })
        .collect();

    let mut summary = ScanSummary {
        found: on_disk.len(),
        unchanged: on_disk.len().saturating_sub(to_read.len()),
        removed: removed.len(),
        unreadable: unreadable.len(),
        suspicious,
        ..ScanSummary::default()
    };
    state.processed.store(summary.unchanged, Ordering::Relaxed);

    // Etiketleri paralel oku; sonuçları tek bir yazıcı toplu halde veritabanına yazar.
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, MAX_WORKERS);
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<Option<(TrackInfo, FileStamp)>>();
    let write_result = std::thread::scope(|scope| {
        // Her işçi korumanın kendi yuvasına yazar (1'den başlar; 0 arka plan analizininki gibi tek).
        let guard = state.guard.get();
        for slot in 1..=workers {
            let tx = tx.clone();
            let (next, to_read) = (&next, &to_read);
            scope.spawn(move || loop {
                if state.cancel.load(Ordering::Acquire)
                    || state.cancel_folder.load(Ordering::Acquire)
                {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((path, stamp)) = to_read.get(i) else {
                    break;
                };
                let info = match guard {
                    Some((_, skip)) if skip.contains(&(path.clone(), *stamp)) => None,
                    Some((guard, _)) => {
                        guard.begin_slot(slot, path, *stamp);
                        let info = Decoder::open(path).ok().map(|d| (d.info().clone(), *stamp));
                        guard.end_slot(slot);
                        info
                    }
                    None => Decoder::open(path).ok().map(|d| (d.info().clone(), *stamp)),
                };
                if tx.send(info).is_err() {
                    break;
                }
            });
        }
        drop(tx);

        let mut batch = Vec::with_capacity(BATCH);
        for result in rx {
            state.processed.fetch_add(1, Ordering::Relaxed);
            match result {
                Some(item) => batch.push(item),
                None => summary.failed += 1,
            }
            if batch.len() >= BATCH {
                // Kaynak bu arada kütüphaneden çıkarıldıysa yazılmaz (yabancı anahtar
                // hatası yerine sessizce biter) ve kalan etiketler okunmaz.
                let mut lib = lock(library)?;
                if lib.folder(folder.id)?.is_none() {
                    state.cancel_folder();
                    return Ok(());
                }
                summary.updated += batch.len();
                lib.apply_changes(folder.id, &batch, &[])?;
                batch.clear();
            }
        }
        let mut lib = lock(library)?;
        if lib.folder(folder.id)?.is_none() {
            return Ok(());
        }
        summary.updated += batch.len();
        lib.apply_changes(folder.id, &batch, &removed)
    });
    write_result?;
    Ok(summary)
}

/// Alt klasör taramasında dolaşılacak yer: `within` ya da (silinmişse) kaynağın içindeki en yakın
/// var olan üst klasörü. Kökün kendisine varılırsa ya da yol kaynağın dışındaysa `None` (bütün
/// kaynak taranır).
fn subtree_scope<'a>(root: &Path, within: &'a Path) -> Option<&'a Path> {
    within
        .ancestors()
        .take_while(|dir| super::path_covers(root, dir) && !super::path_covers(dir, root))
        .find(|dir| dir.is_dir())
}

/// Kütüphaneden çıkarılacak yollar: bilinen ama diskte bulunmayanlar. Okunamayan bir klasörün
/// (ya da dosyanın) altındakiler bulunmamış sayılmaz: orası okunamadı, silinmedi.
fn removal_candidates<'a>(
    known: impl Iterator<Item = &'a String>,
    on_disk: &HashSet<String>,
    unreadable: &[PathBuf],
) -> Vec<String> {
    known
        .filter(|p| !on_disk.contains(*p))
        .filter(|p| !unreadable.iter().any(|u| Path::new(p).starts_with(u)))
        .cloned()
        .collect()
}

/// Taranmayan sistem klasörleri: Windows geri dönüşüm kutusu ve sistem bilgisi, Synology NAS
/// küçük resim klasörü. Nokta ile başlayan gizli klasörler de atlanır (`.Trash-1000`,
/// `.stfolder`). Buralardaki "silinmiş" şarkılar kütüphaneye girmez.
const SKIPPED_DIRS: &[&str] = &["$RECYCLE.BIN", "System Volume Information", "@eaDir"];

/// Bu klasöre girilmez mi? (Kökün kendisi hiç atlanmaz: kullanıcı onu seçti.)
fn is_skipped_dir(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_dir()
        && entry.file_name().to_str().is_some_and(is_skipped_dir_name)
}

/// Bu adlı klasör taranmaz mı? (Gizli klasörler ve [`SKIPPED_DIRS`]; klasör izleme de kullanır.)
pub(super) fn is_skipped_dir_name(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

/// Silme kararı şüpheli mi? `known` bilinen, `missing` diskte bulunamayan şarkı sayısı.
/// Hepsi yok görünüyorsa ya da (büyük kütüphanede, en az 20 şarkıda) yarıdan fazlası yok
/// görünüyorsa şüphelidir. Küçük kütüphanede bir iki şarkının gerçekten silinmesi normaldir.
fn is_suspicious_removal(known: usize, missing: usize) -> bool {
    known > 0 && (missing == known || (known >= 20 && missing * 2 > known))
}

/// Klasördeki (alt klasörler dahil) desteklenen ses dosyaları ve damgaları; ikinci değer
/// okunamayan yollar (izin reddi, ağ kopması, G/Ç hatası), üçüncüsü atlanan sistem klasörleri.
/// Okunamayan yer bilinmiyorsa kökün kendisi sayılır: o taramada hiçbir şey silinmez.
fn find_audio_files(root: &Path) -> (Vec<(PathBuf, FileStamp)>, Vec<PathBuf>, Vec<PathBuf>) {
    let mut files = Vec::new();
    let mut unreadable = Vec::new();
    let mut skipped = Vec::new();
    let walker = WalkDir::new(root).follow_links(false).into_iter();
    for entry in walker.filter_entry(|entry| {
        let skip = is_skipped_dir(entry);
        if skip {
            skipped.push(entry.path().to_path_buf());
        }
        !skip
    }) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                unreadable.push(error.path().unwrap_or(root).to_path_buf());
                continue;
            }
        };
        if !(entry.file_type().is_file() && is_audio(entry.path())) {
            continue;
        }
        match entry.metadata() {
            Ok(meta) => files.push((entry.into_path(), FileStamp::of_metadata(&meta))),
            Err(_) => unreadable.push(entry.into_path()),
        }
    }
    (files, unreadable, skipped)
}

/// Uzantısı desteklenen bir ses dosyası mı? (Büyük/küçük harf fark etmez.)
pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        SUPPORTED_EXTENSIONS
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}

fn lock(library: &Mutex<Library>) -> Result<std::sync::MutexGuard<'_, Library>, LibraryError> {
    library
        .lock()
        .map_err(|_| LibraryError::Database(rusqlite::Error::InvalidQuery))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    /// Test verisinden geçici bir müzik klasörü kurar:
    /// 4 şarkı (biri alt klasörde), bir metin dosyası ve bozuk bir ".mp3".
    fn music_folder() -> PathBuf {
        let dir = temp_path("muzik");
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        std::fs::create_dir_all(dir.join("Alt Klasör")).unwrap();
        for ext in ["mp3", "m4a", "ogg"] {
            let name = format!("uc-uc-ton.{ext}");
            std::fs::copy(data.join(&name), dir.join(name)).unwrap();
        }
        std::fs::copy(
            data.join("uc-uc-ton.flac"),
            dir.join("Alt Klasör/şarkı.FLAC"),
        )
        .unwrap();
        std::fs::write(dir.join("notlar.txt"), "ses değil").unwrap();
        std::fs::write(dir.join("bozuk.mp3"), b"bozuk".repeat(50)).unwrap();
        dir
    }

    fn setup() -> (Mutex<Library>, FolderRow, PathBuf) {
        let dir = music_folder();
        let library = Library::open_in_memory().unwrap();
        let folder = library.add_folder(&dir.to_string_lossy()).unwrap();
        (Mutex::new(library), folder, dir)
    }

    #[test]
    fn klasoru_alt_klasorleriyle_tarar_bozuk_dosyayi_atlar() {
        let (library, folder, _dir) = setup();
        let state = ScanState::default();
        let summary = scan_folders(&library, &[folder], &state).unwrap();
        assert_eq!(
            summary.found, 5,
            "4 şarkı + bozuk mp3; metin dosyası sayılmaz"
        );
        assert_eq!(summary.updated, 4);
        assert_eq!(summary.failed, 1);
        assert!(!state.is_scanning());
        assert_eq!(state.progress().processed, 5);

        let lib = library.lock().unwrap();
        assert_eq!(lib.track_count().unwrap(), 4);
        let found = lib.search("deneme albümü", 10).unwrap();
        assert_eq!(found.len(), 4);
        assert!(found.iter().all(|t| t.title == "Üç Ton"));
    }

    #[test]
    fn alt_klasor_taramasi_yalnizca_orayi_dolasir() {
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        let count = || library.lock().unwrap().track_count().unwrap();
        assert_eq!(count(), 4);
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        let sub = dir.join("Alt Klasör");

        // Kökteki bir şarkı silinir, alt klasöre şarkı eklenir; yalnızca alt klasör taranır.
        std::fs::remove_file(dir.join("uc-uc-ton.mp3")).unwrap();
        std::fs::copy(data.join("uc-uc-ton.mp3"), sub.join("yeni.mp3")).unwrap();
        let summary = scan_folder_within(&library, &folder, Some(&sub), &state).unwrap();
        assert_eq!((summary.found, summary.updated, summary.removed), (2, 1, 0));
        assert_eq!(
            count(),
            5,
            "kökteki silinen şarkıya dokunulmadı (dolaşılmadı)"
        );

        // Alt klasörün bütün şarkıları silinir: alt klasör taramasında bu gerçek bir silmedir
        // (bütün kaynak taramasındaki "disk takılı değil" kuşkusu uygulanmaz).
        std::fs::remove_file(sub.join("yeni.mp3")).unwrap();
        std::fs::remove_file(sub.join("şarkı.FLAC")).unwrap();
        let summary = scan_folder_within(&library, &folder, Some(&sub), &state).unwrap();
        assert_eq!((summary.removed, summary.suspicious), (2, 0));
        assert_eq!(count(), 3);

        // Alt klasör de silindi: en yakın var olan üst klasör (burada kök, yani bütün kaynak)
        // taranır; kökteki silinen şarkı da çıkar.
        std::fs::remove_dir_all(&sub).unwrap();
        scan_folder_within(&library, &folder, Some(&sub.join("x.mp3")), &state).unwrap();
        assert_eq!(count(), 2);
    }

    #[test]
    fn alt_klasor_kapsami_kaynagin_icinde_kalir() {
        let root = temp_path("kapsam");
        let sub = root.join("A").join("B");
        std::fs::create_dir_all(&sub).unwrap();
        assert_eq!(subtree_scope(&root, &sub), Some(sub.as_path()));
        assert_eq!(
            subtree_scope(&root, &sub.join("silinmiş").join("x.mp3")),
            Some(sub.as_path())
        );
        assert_eq!(subtree_scope(&root, &root), None, "kökün kendisi");
        assert_eq!(subtree_scope(&root, &root.join("yok")), None);
        assert_eq!(subtree_scope(&root, &temp_path("başka")), None);
    }

    #[test]
    fn programi_iki_kez_kapatan_dosya_atlanir_degisince_yeniden_denenir() {
        let (library, folder, dir) = setup();
        let traces = temp_path("tarama-izleri");
        std::fs::create_dir_all(&traces).unwrap();
        let culprit = dir.join("uc-uc-ton.ogg");
        let meta = std::fs::metadata(&culprit).unwrap();
        let stamp = FileStamp::of_metadata(&meta);
        // İki açılışta da tarama bu dosyayı okurken program kapandı (iz kaldı).
        let guard = CrashGuard::named(traces.clone(), "tarama");
        guard.begin_slot(3, &culprit, stamp);
        assert!(guard.recover().is_empty(), "bir kez yetmez");
        guard.begin_slot(2, &culprit, stamp);

        let state = ScanState::default();
        let skipped = state.set_crash_guard(CrashGuard::named(traces.clone(), "tarama"));
        assert_eq!(skipped, vec![culprit.clone()]);
        let summary = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(summary.updated, 3, "atlanan dosya okunmaz");
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 3);
        // Düzgün okunan dosyalar iz bırakmaz.
        let left: Vec<_> = std::fs::read_dir(&traces)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("tarama-suruyor")
            })
            .collect();
        assert!(left.is_empty());

        // Dosya değişti (başka damga): yeniden denenir.
        std::fs::File::options()
            .write(true)
            .open(&culprit)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
            .unwrap();
        let state = ScanState::default();
        state.set_crash_guard(CrashGuard::named(traces, "tarama"));
        let again = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(again.updated, 1);
    }

    #[test]
    fn yeniden_taramada_degismeyenleri_atlar_silinenleri_cikarir() {
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();

        let again = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(
            again.unchanged, 4,
            "bozuk dosya kayıtlı olmadığı için yeniden denenir"
        );
        assert_eq!(again.updated, 0);

        std::fs::remove_file(dir.join("uc-uc-ton.ogg")).unwrap();
        let after = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(after.removed, 1);
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 3);
    }

    #[test]
    fn degisen_dosya_yeniden_okunur() {
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();

        // Dosyayı başka bir şarkıyla değiştir (boyut değişir).
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        std::fs::copy(data.join("uc-uc-ton.flac"), dir.join("uc-uc-ton.mp3")).unwrap();
        let after = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(after.updated, 1);
        let lib = library.lock().unwrap();
        let mp3 = lib.search("uc-uc-ton", 10).unwrap();
        assert!(mp3
            .iter()
            .any(|t| t.path.ends_with("uc-uc-ton.mp3") && t.codec == "flac"));
    }

    #[test]
    fn eski_kuralla_okunmus_etiket_dosya_degismese_de_yeniden_okunur() {
        // Göç 4 eski kuralla (ID3v1 Latin-1) okunmuş MP3'leri işaretler: etiketleri bir
        // sonraki taramada yeniden okunur, diğer dosyalar atlanır.
        let (library, folder, _dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        library.lock().unwrap().execute_for_test(
            "UPDATE tracks SET title = 'Üç Ton (eski)', tags_version = 0
                 WHERE path LIKE '%.mp3'",
        );

        let again = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(again.updated, 1);
        assert_eq!(again.unchanged, 3);
        let lib = library.lock().unwrap();
        assert!(lib.search("eski", 10).unwrap().is_empty());
        drop(lib);
        // Bir daha okunmaz.
        assert_eq!(scan_folder(&library, &folder, &state).unwrap().updated, 0);
    }

    #[test]
    fn tur_ve_yil_taramada_kaydedilir_ve_eski_okunmus_kayit_bir_kez_yeniden_okunur() {
        // Tür ve yıl okuması göç 16 / TAGS_VERSION 2 ile geldi: eski kuralla (sürüm 1) okunmuş,
        // türü ve yılı boş satır dosya değişmese de bir kez yeniden okunur.
        let dir = temp_path("tur-yil");
        std::fs::create_dir_all(&dir).unwrap();
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        for name in ["tur-yil.flac", "tur-yil.ogg", "uc-uc-ton.mp3"] {
            std::fs::copy(data.join(name), dir.join(name)).unwrap();
        }
        let library = Library::open_in_memory().unwrap();
        let folder = library.add_folder(&dir.to_string_lossy()).unwrap();
        let library = Mutex::new(library);
        let state = ScanState::default();
        assert_eq!(scan_folder(&library, &folder, &state).unwrap().updated, 3);

        let read = |name: &str| -> (Option<String>, Option<i64>) {
            library
                .lock()
                .unwrap()
                .conn()
                .query_row(
                    "SELECT genre, year FROM tracks WHERE path LIKE ?1",
                    [format!("%{name}")],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap()
        };
        assert_eq!(
            read("tur-yil.flac"),
            (Some("Pop; Rock".to_owned()), Some(1971))
        );
        assert_eq!(
            read("tur-yil.ogg"),
            (Some("Türk Halk Müziği".to_owned()), Some(1987))
        );
        assert_eq!(read("uc-uc-ton.mp3"), (None, None));
        // Değişmeyenler atlanır.
        assert_eq!(scan_folder(&library, &folder, &state).unwrap().updated, 0);

        // Göç 16 öncesi bir satır: sürüm 1, tür ve yıl boş.
        library
            .lock()
            .unwrap()
            .execute_for_test("UPDATE tracks SET genre = NULL, year = NULL, tags_version = 1");
        let again = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!((again.updated, again.unchanged), (3, 0));
        assert_eq!(
            read("tur-yil.flac"),
            (Some("Pop; Rock".to_owned()), Some(1971))
        );
        assert_eq!(scan_folder(&library, &folder, &state).unwrap().updated, 0);
    }

    #[test]
    fn okunamayan_klasorun_altindakiler_silinmis_sayilmaz() {
        // Bilinen üç şarkı; "Ağ" klasörü bu taramada okunamadı (izin, kopma): altındaki
        // "Ağ/a.flac" listede yok ama silinmemiş sayılır. Gerçekten silinen "c.mp3" çıkarılır.
        let known = ["Ağ/a.flac", "b.mp3", "c.mp3"].map(str::to_owned);
        let on_disk: HashSet<String> = ["b.mp3".to_owned()].into_iter().collect();
        let removed = removal_candidates(known.iter(), &on_disk, &[PathBuf::from("Ağ")]);
        assert_eq!(removed, vec!["c.mp3".to_owned()]);
        // Kök okunamadıysa hiçbir şey silinmez.
        let none = removal_candidates(known.iter(), &HashSet::new(), &[PathBuf::from("")]);
        assert!(none.is_empty());
        // "Ağ2" klasörü "Ağ"ın altı sayılmaz (bileşen bileşen karşılaştırma).
        let known2 = ["Ağ2/x.mp3".to_owned()];
        let removed2 = removal_candidates(known2.iter(), &HashSet::new(), &[PathBuf::from("Ağ")]);
        assert_eq!(removed2.len(), 1);
    }

    #[test]
    fn bos_gorunen_kok_sarkilari_silmez() {
        // Klasör var ama içinde hiç şarkı yok (sürücü harfi başka diske gitmiş, bölüm bağlı
        // değil, bulut klasörü boşaltılmış): bilinen bütün şarkılar "kayıp" görünür. Hepsini ve
        // analizlerini silmek yerine dokunulmaz ve kullanıcıya söylenir (DENETIM-2 KUT-01).
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        let before = library.lock().unwrap().track_count().unwrap();
        assert_eq!(before, 4);
        let aside = dir.parent().unwrap().join("kenara");
        std::fs::rename(&dir, &aside).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let summary = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(summary.removed, 0);
        assert_eq!(
            summary.suspicious, 4,
            "kayıp görünen şarkılar sayılır, silinmez"
        );
        assert_eq!(library.lock().unwrap().track_count().unwrap(), before);
        // Şarkılar geri gelince tarama olağan sürer, hiçbir şey yeniden okunmaz.
        std::fs::remove_dir(&dir).unwrap();
        std::fs::rename(&aside, &dir).unwrap();
        let again = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(again.suspicious, 0);
        assert_eq!(again.unchanged, 4);
        // Gerçekten silinen tek bir şarkı yine çıkarılır (kısmi kayıp olağandır).
        std::fs::remove_file(dir.join("uc-uc-ton.ogg")).unwrap();
        let partial = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(partial.removed, 1);
        assert_eq!(partial.suspicious, 0);
    }

    #[test]
    fn geri_donusum_kutusu_ve_gizli_klasorler_taranmaz() {
        // Sürücü kökü eklenince $RECYCLE.BIN, "System Volume Information", @eaDir ve nokta ile
        // başlayan klasörler atlanır; oradaki eski kayıtlar da "silinmiş" sayılmaz (KUT-05).
        let (library, folder, dir) = setup();
        for skipped in [
            "$RECYCLE.BIN",
            "System Volume Information",
            "@eaDir",
            ".gizli",
        ] {
            std::fs::create_dir_all(dir.join(skipped)).unwrap();
            std::fs::copy(dir.join("uc-uc-ton.mp3"), dir.join(skipped).join("cop.mp3")).unwrap();
        }
        let state = ScanState::default();
        let summary = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(summary.found, 5, "atlanan klasörlerdeki dosyalar sayılmaz");
        assert_eq!(summary.unreadable, 0, "atlamak okunamamak değildir");
        let known: Vec<String> = library
            .lock()
            .unwrap()
            .known_files(folder.id)
            .unwrap()
            .into_keys()
            .collect();
        assert!(known.iter().all(|p| !p.contains("cop.mp3")), "{known:?}");
    }

    #[test]
    fn supheli_silme_esigi() {
        assert!(!is_suspicious_removal(0, 0));
        assert!(!is_suspicious_removal(4, 1), "tek şarkı silindi: normal");
        assert!(is_suspicious_removal(4, 4), "hepsi yok görünüyor");
        assert!(
            !is_suspicious_removal(10, 6),
            "küçük kütüphanede çoğunluk eşiği yok"
        );
        assert!(is_suspicious_removal(20, 11), "büyük kütüphanede çoğu yok");
        assert!(
            !is_suspicious_removal(20, 10),
            "tam yarısı şüpheli sayılmaz"
        );
    }

    #[test]
    fn klasor_yerinde_sarkilar_silinince_kutuphane_korunur() {
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 4);

        // Klasör yerinde kalır ama bütün şarkılar yok olur (ör. sürücü harfini başka bir disk
        // aldı ya da bölüm bağlı değil).
        for name in ["uc-uc-ton.mp3", "uc-uc-ton.m4a", "uc-uc-ton.ogg"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_file(dir.join("Alt Klasör/şarkı.FLAC")).unwrap();

        let after = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(after.removed, 0);
        assert_eq!(after.suspicious, 4);
        assert_eq!(
            library.lock().unwrap().track_count().unwrap(),
            4,
            "şarkılar ve analizleri korunur"
        );
    }

    #[test]
    fn kullanici_onaylayinca_bulunamayan_sarkilar_cikarilir() {
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        for name in ["uc-uc-ton.mp3", "uc-uc-ton.m4a", "uc-uc-ton.ogg"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_file(dir.join("Alt Klasör/şarkı.FLAC")).unwrap();
        assert_eq!(
            scan_folder(&library, &folder, &state).unwrap().suspicious,
            4
        );

        // Kullanıcı "yine de çıkar" dedi: şarkılar gerçekten silinmiş.
        let confirmed = scan_folder_confirmed(&library, &folder, &state, 4).unwrap();
        assert_eq!((confirmed.removed, confirmed.suspicious), (4, 0));
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 0);
    }

    #[test]
    fn onay_kaybolan_kaynagi_silmez() {
        // Kök hiç yoksa (disk takılı değil) onay da şarkılara dokunmaz.
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(
            scan_folder_confirmed(&library, &folder, &state, 4),
            Err(LibraryError::FolderMissing(_))
        ));
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 4);
    }

    #[test]
    fn onay_onaylanandan_fazla_kaybolani_silmez() {
        // Kullanıcı 3 şarkının çıkmasını onayladı; tarama anında 4'ü birden yok (ör. ağ paylaşımı
        // yarım bağlandı): onay o kadarını kapsamaz, koruma yine uygulanır.
        let (library, folder, dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        for name in ["uc-uc-ton.mp3", "uc-uc-ton.m4a", "uc-uc-ton.ogg"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_file(dir.join("Alt Klasör/şarkı.FLAC")).unwrap();
        let summary = scan_folder_confirmed(&library, &folder, &state, 3).unwrap();
        assert_eq!((summary.removed, summary.suspicious), (0, 4));
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 4);
    }

    #[test]
    fn tarama_sirasinda_cikarilan_kaynak_yazilmaz_ve_hata_vermez() {
        let (library, folder, _dir) = setup();
        let state = ScanState::default();
        scan_folder(&library, &folder, &state).unwrap();
        library.lock().unwrap().remove_folder(folder.id).unwrap();
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 0);
        // Eski klasör kaydıyla tarama sürüyormuş gibi: yabancı anahtar hatası yok, yazma yok.
        let summary = scan_folder(&library, &folder, &state).unwrap();
        assert_eq!(library.lock().unwrap().track_count().unwrap(), 0);
        assert_eq!(summary.removed, 0);
    }

    #[test]
    fn olmayan_klasor_hata_verir_ve_tarama_durumu_kapanir() {
        let library = Mutex::new(Library::open_in_memory().unwrap());
        let folder = library
            .lock()
            .unwrap()
            .add_folder("/olmayan/klasor")
            .unwrap();
        let state = ScanState::default();
        let error = scan_folders(&library, &[folder], &state).unwrap_err();
        assert!(matches!(error, LibraryError::FolderMissing(_)));
        assert!(!state.is_scanning());
    }
}
