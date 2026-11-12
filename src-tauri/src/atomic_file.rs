//! Dosyayı bölünmez biçimde yazar: önce aynı klasörde geçici dosyaya yazılır, diske işlenir
//! (`sync_all`), sonra adı hedefe çevrilir. Yazma ya da yeniden adlandırma sırasında elektrik
//! kesilse ya da program çökse de hedefte ya eski ya yeni içerik kalır, yarım dosya kalmaz.
//! Ayarlar, işaretler ve içe aktarılan şarkı haritaları bununla yazılır.

use std::io::{self, Write};
use std::path::Path;

/// `path`'e `bytes`'ı bölünmez biçimde yazar (klasörü yoksa açar).
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp = std::path::PathBuf::from(temp_name);
    let written = (|| {
        let mut file = std::fs::File::create(&temp)?;
        #[cfg(test)]
        if let Some(n) = fault::take() {
            // Yazmanın ortasında hata (disk doldu, çökme): ilk `n` bayt yazılır, sonra hata.
            file.write_all(&bytes[..n.min(bytes.len())])?;
            return Err(io::Error::other("deneme: yazma ortasında hata"));
        }
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    std::fs::rename(&temp, path)
}

/// Testler için yazma ortasında hata enjeksiyonu (iş parçacığına özel; programa girmez).
#[cfg(test)]
pub(crate) mod fault {
    use std::cell::Cell;

    thread_local! {
        static FAIL_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// Bu iş parçacığındaki bir sonraki `write` ilk `bytes` baytı yazıp hata verir.
    pub(crate) fn fail_next_after(bytes: usize) {
        FAIL_AFTER.with(|f| f.set(Some(bytes)));
    }

    pub(super) fn take() -> Option<usize> {
        FAIL_AFTER.with(Cell::take)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    #[test]
    fn yazar_ustune_yazar_gecici_dosya_kalmaz() {
        let dir = temp_path("atomik");
        let path = dir.join("alt/ayar.json");
        write(&path, b"bir").unwrap();
        write(&path, b"iki").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"iki");
        assert!(!dir.join("alt/ayar.json.tmp").exists());
    }

    #[test]
    fn yazilamazsa_hedef_bozulmaz() {
        let dir = temp_path("atomik2");
        let path = dir.join("ayar.json");
        write(&path, b"eski").unwrap();
        // Geçici dosyanın yerinde bir klasör: oluşturma başarısız olur.
        std::fs::create_dir_all(dir.join("ayar.json.tmp")).unwrap();
        assert!(write(&path, b"yeni").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"eski");
    }

    #[test]
    fn yazma_ortasinda_hata_eski_icerigi_bozmaz() {
        let dir = temp_path("atomik3");
        let path = dir.join("ayar.json");
        write(&path, b"eski icerik").unwrap();
        fault::fail_next_after(3);
        assert!(write(&path, b"yeni icerik").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"eski icerik");
        assert!(!dir.join("ayar.json.tmp").exists());
        // Çökmeden kalan yarım geçici dosya sonraki yazmayı bozmaz.
        std::fs::write(dir.join("ayar.json.tmp"), b"yar").unwrap();
        write(&path, b"yeni").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"yeni");
        std::fs::remove_dir_all(dir).ok();
    }
}
