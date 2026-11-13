//! "Davul paketi": bas davul, trampet ve hi-hat vuruşlarını ADTOF'un davul ağıyla bulan modelin kurulumu (proje sahibinin
//! kararı, 13 Kasım 2026: "ADTOF, sonra Demucs"). Ton paketinin ([`super::key_package`]) kalıbı: model programla gelmez,
//! kullanıcı `src-tauri/davul-modeli/hazirla.ps1` ile kendi bilgisayarında hazırlar ve dosyayı Ayarlar'dan seçer;
//! programa ağ kodu girmez.
//!
//! - **Lisans:** ADTOF'un kodu ve ağırlıkları CC BY-NC-SA 4.0 (ticari olmayan). CLAUDE.md "Yerel model paketleri": dosya
//!   depoya, kurulum dosyasına, CI'ya ve herkese açık sürüme girmez (`check:rules` iş akışlarını denetler); yalnızca
//!   kullanıcının bilgisayarında, veri klasöründe `davul-paketi/` altında durur. Yedeğe de girmez (`backup` modülü).
//! - **Kurulum** ([`install`]): seçilen dosyanın boyutu ve SHA-256'sı bilinen paketinkiyle aynı olmalı; dosya önce geçici
//!   ada kopyalanırken özeti hesaplanır ve diske eşitlenir (`sync_all`), tutmazsa kopya silinir ve kurulu pakete
//!   dokunulmaz; tutarsa tek ad değiştirmeyle yerine geçer. Seçilen dosyaya dokunulmaz.
//! - **Kaldırma** ([`uninstall`]; arayüz önce onay ister): model dosyası silinir; çağıran saklanan vuruşları da siler
//!   ([`super::drums::clear`]).
//!
//! Kurulumdan ya da kaldırmadan sonra çağıran [`super::drum_net::reload`]'u çağırır ve arka plan analizini uyandırır:
//! kütüphanede yalnızca davul parçası hesaplanır (spektrum, ritim, ton ve öbür parçalar değişmez).

use std::path::Path;

use super::drum_net::{MODEL_BYTES, MODEL_FILE, MODEL_SHA256};
use super::lyrics_package::{copy_hashing, sha256_of, PackageError as CopyError};

/// Paketin veri klasöründeki yeri (büyük veri klasörünün altında).
pub const PACKAGE_DIR: &str = "davul-paketi";

/// Kurulacak bir paket: model dosyasının özeti ve boyutu.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    pub sha256: &'a str,
    pub bytes: u64,
}

/// Programın bildiği davul paketi.
pub const PRODUCT: Package<'static> = Package {
    sha256: MODEL_SHA256,
    bytes: MODEL_BYTES,
};

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error(
        "Bu dosya Lyraska'nın davul paketi değil (bozuk, yarım ya da başka bir dosya). Davul paketi \
         davul-modeli.onnx adlı, 1,8 MB'lık dosyadır."
    )]
    NotPackage,
    #[error("Davul paketi kopyalanamadı: {0}")]
    Io(#[from] std::io::Error),
}

impl From<CopyError> for PackageError {
    fn from(e: CopyError) -> Self {
        match e {
            CopyError::Io(e) => Self::Io(e),
            CopyError::NotPackage => Self::NotPackage,
        }
    }
}

/// Kurulumları ve kaldırmaları sıraya koyan kilit.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Paket kurulu mu? Yalnızca dosyanın varlığına ve boyutuna bakar (özet model açılırken denetlenir).
pub fn installed(dir: &Path, package: Package<'_>) -> bool {
    std::fs::metadata(dir.join(MODEL_FILE)).is_ok_and(|m| m.is_file() && m.len() == package.bytes)
}

/// `source` dosyasını `dir` klasörüne davul paketi olarak kurar (bkz. modül belgesi). Kurulu paketin yerine geçer;
/// dosya paket değilse kurulu olana dokunulmaz.
pub fn install(source: &Path, dir: &Path, package: Package<'_>) -> Result<(), PackageError> {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let meta = std::fs::metadata(source)?;
    if !meta.is_file() || meta.len() != package.bytes {
        return Err(PackageError::NotPackage);
    }
    std::fs::create_dir_all(dir)?;
    let target = dir.join(MODEL_FILE);
    let same = match (source.canonicalize(), target.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same {
        // Kurulu dosyanın kendisi seçildi: kopyalanmaz, yalnızca denetlenir.
        return if sha256_of(source)? == package.sha256 {
            Ok(())
        } else {
            Err(PackageError::NotPackage)
        };
    }
    let temp = dir.join(format!("{MODEL_FILE}.yeni"));
    let copied = copy_hashing(source, &temp, package.bytes);
    if !matches!(&copied, Ok(sha) if sha == package.sha256) {
        let _ = std::fs::remove_file(&temp);
        copied?;
        return Err(PackageError::NotPackage);
    }
    std::fs::rename(&temp, &target)?;
    Ok(())
}

/// Kurulu paketi kaldırır (kurulu değilse bir şey yapmaz).
pub fn uninstall(dir: &Path) -> Result<(), PackageError> {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match std::fs::remove_file(dir.join(MODEL_FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::drum_net::tests::{test_path, test_sha256};
    use crate::analysis::drum_net::DrumNet;
    use crate::audio::test_util::temp_path;
    use std::path::PathBuf;

    struct Toy {
        file: PathBuf,
        sha256: String,
        bytes: u64,
    }

    impl Toy {
        fn new() -> Self {
            let file = test_path();
            Self {
                sha256: test_sha256(),
                bytes: std::fs::metadata(&file).unwrap().len(),
                file,
            }
        }

        fn package(&self) -> Package<'_> {
            Package {
                sha256: &self.sha256,
                bytes: self.bytes,
            }
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn kurulur_kaldirilir_ve_kurulu_model_acilir() {
        let toy = Toy::new();
        let dir = temp_path("davul-paketi-kur");
        assert!(!installed(&dir, toy.package()));
        install(&toy.file, &dir, toy.package()).unwrap();
        assert!(installed(&dir, toy.package()));
        assert_eq!(files(&dir), [MODEL_FILE]);
        assert!(DrumNet::open(&dir.join(MODEL_FILE), &toy.sha256).is_ok());
        install(&dir.join(MODEL_FILE), &dir, toy.package()).unwrap();
        assert_eq!(files(&dir), [MODEL_FILE]);
        uninstall(&dir).unwrap();
        assert!(!installed(&dir, toy.package()));
        assert!(files(&dir).is_empty());
        uninstall(&dir).unwrap();
        uninstall(&temp_path("davul-paketi-hic-yok")).unwrap();
    }

    #[test]
    fn yanlis_ozet_yarim_ya_da_uzun_dosya_reddedilir_kurulu_pakete_dokunulmaz() {
        let toy = Toy::new();
        let dir = temp_path("davul-paketi-yanlis");
        install(&toy.file, &dir, toy.package()).unwrap();
        let before = std::fs::read(dir.join(MODEL_FILE)).unwrap();
        let bytes = toy.bytes as usize;
        let mut corrupt = before.clone();
        corrupt[bytes / 2] ^= 1;
        let cases = [
            corrupt,
            before[..bytes - 1].to_vec(),
            [&before[..], b"x"].concat(),
        ];
        for (i, data) in cases.iter().enumerate() {
            let source = temp_path(&format!("davul-paketi-yanlis-{i}")).with_extension("onnx");
            std::fs::write(&source, data).unwrap();
            assert!(
                matches!(
                    install(&source, &dir, toy.package()),
                    Err(PackageError::NotPackage)
                ),
                "durum {i}"
            );
            assert_eq!(std::fs::read(dir.join(MODEL_FILE)).unwrap(), before);
            assert_eq!(files(&dir), [MODEL_FILE], "durum {i}: geçici dosya kalmaz");
            assert_eq!(
                &std::fs::read(&source).unwrap(),
                data,
                "seçilen dosyaya dokunulmaz"
            );
        }
        assert!(matches!(
            install(&dir.join("yok.onnx"), &dir, toy.package()),
            Err(PackageError::Io(_))
        ));
        assert!(install(&dir, &dir, toy.package()).is_err());
        assert_eq!(files(&dir), [MODEL_FILE]);
    }

    #[test]
    fn urun_paketi_boyutu_tutmayan_dosyayi_kopyalamadan_reddeder() {
        let toy = Toy::new();
        let dir = temp_path("davul-paketi-urun");
        assert!(matches!(
            install(&toy.file, &dir, PRODUCT),
            Err(PackageError::NotPackage)
        ));
        assert!(files(&dir).is_empty());
        assert_eq!(PRODUCT.sha256.len(), 64);
        assert!(PRODUCT.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    /// Paketi hazırlayan betikler programın beklediği dosyayı üretir: üçünde de aynı özet. `hazirla.ps1` Windows
    /// PowerShell 5.1'de dış programın hatasında durur (her `& ` çağrısının ardından `$LASTEXITCODE`), "Bitti"yi yalnızca
    /// dosya ve özeti denetlendikten sonra yazar, UTF-8 BOM'ludur ve C: diskine yalnızca D: yoksa (İndirilenler) yazar.
    /// Betik bu ortamda çalıştırılamadığı için metni denetlenir.
    #[test]
    fn hazirlama_betikleri_ayni_ozeti_bekler_ve_hatada_durur() {
        let ps1 = include_str!("../../davul-modeli/hazirla.ps1");
        let py = include_str!("../../davul-modeli/onnx_cevir.py");
        let prep = include_str!("../../davul-modeli/hazirla.py");
        assert!(ps1.starts_with('\u{feff}'), "BOM yok");
        assert!(ps1.contains("$ErrorActionPreference = \"Stop\""));
        assert!(ps1.contains(&format!("$expected = \"{MODEL_SHA256}\"")));
        assert!(py.contains(&format!("ONNX_SHA256 = \"{MODEL_SHA256}\"")));
        // Ağırlıklar sabit commit'ten, özetleri onnx_cevir.py'dekilerle.
        assert!(prep.contains("b3968fb332f69b65ee07c089fc62f436503755db"));
        assert!(
            prep.contains("onnx_cevir.INDEX_SHA256") && prep.contains("onnx_cevir.DATA_SHA256")
        );
        let lines: Vec<&str> = ps1
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let mut calls = 0;
        for (i, line) in lines.iter().enumerate() {
            if line.starts_with("& ") {
                calls += 1;
                let next = lines.get(i + 1).copied().unwrap_or("");
                assert!(next.contains("$LASTEXITCODE"), "denetimsiz çağrı: {line}");
            }
        }
        assert_eq!(calls, 5, "py, python, venv, pip, hazirla.py");
        let at = |text: &str| {
            ps1.find(text)
                .unwrap_or_else(|| panic!("betikte yok: {text}"))
        };
        let done = at("Write-Host \"Bitti.");
        assert!(at("Test-Path $onnx") < done);
        assert!(at("Get-FileHash -Algorithm SHA256 $onnx") < done);
        assert!(at("Python 3.12 bulunamadı") < at("-m venv"));
        assert!(
            at("if (Test-Path \"D:\\\") { \"D:\\Lyraska-calisma\\davul-paketi\" }") < at("-m venv")
        );
        assert!(!ps1.contains("C:\\"), "C: diskine yazılmaz");
        assert!(ps1.contains("--require-hashes"));
    }

    #[test]
    fn ayni_anda_kurulumlar_birbirini_bozmaz() {
        let toy = Toy::new();
        let dir = temp_path("davul-paketi-ayni-anda");
        std::thread::scope(|scope| {
            let runs: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| install(&toy.file, &dir, toy.package())))
                .collect();
            for run in runs {
                assert!(run.join().unwrap().is_ok());
            }
        });
        assert_eq!(files(&dir), [MODEL_FILE]);
    }
}
