//! "Ton paketi": tonu madmom'un ton ağıyla bulan modelin kurulumu (proje sahibinin kararı, 13 Kasım 2026: "madmom
//! çok iyi, onu yapalım"). Söz paketinin ([`super::lyrics_package`]) kalıbı: model programla gelmez, kullanıcı
//! dosyayı Ayarlar'dan seçer; programa ağ kodu girmez.
//!
//! - **Lisans:** ağırlıklar CC BY-NC-SA 4.0 (ticari olmayan; madmom_models), madmom'un kodu BSD. CLAUDE.md "Yerel
//!   model paketleri": dosya depoya, kurulum dosyasına ve herkese açık sürüme girmez; yalnızca kullanıcının
//!   bilgisayarında, veri klasöründe `ton-paketi/` altında durur. Dosya `src-tauri/ton-modeli/onnx_cevir.py` ile
//!   madmom 0.16.1'in `key_cnn.pkl`'inden üretilir ([`super::key_net::MODEL_SHA256`]).
//! - **Kurulum** ([`install`]): seçilen dosyanın boyutu ve SHA-256'sı bilinen paketinkiyle aynı olmalı; dosya
//!   önce geçici ada kopyalanırken özeti hesaplanır, tutmazsa kopya silinir ve kurulu pakete dokunulmaz. Seçilen
//!   dosyaya dokunulmaz.
//! - **Kaldırma** ([`uninstall`]): model dosyası silinir; ton yeniden programın kendi yoluyla bulunur.
//!
//! Kurulumdan ya da kaldırmadan sonra çağıran [`super::key_net::reload`]'u çağırır ve arka plan analizini uyandırır:
//! önbellekteki ton parçasının beklenen sürümü değişir, kütüphanede yalnızca ton yeniden hesaplanır.

use std::path::Path;

use super::key_net::{MODEL_BYTES, MODEL_FILE, MODEL_SHA256};
use super::lyrics_package::{copy_hashing, sha256_of, PackageError as CopyError};

/// Paketin veri klasöründeki yeri (büyük veri klasörünün altında).
pub const PACKAGE_DIR: &str = "ton-paketi";

/// Kurulacak bir paket: model dosyasının özeti ve boyutu.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    pub sha256: &'a str,
    pub bytes: u64,
}

/// Programın bildiği ton paketi.
pub const PRODUCT: Package<'static> = Package {
    sha256: MODEL_SHA256,
    bytes: MODEL_BYTES,
};

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error(
        "Bu dosya Lyraska'nın ton paketi değil (bozuk, yarım ya da başka bir dosya). Ton paketi \
         ton-modeli.onnx adlı, 2,7 MB'lık dosyadır."
    )]
    NotPackage,
    #[error("Ton paketi kopyalanamadı: {0}")]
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

/// `source` dosyasını `dir` klasörüne ton paketi olarak kurar (bkz. modül belgesi). Kurulu paketin yerine geçer;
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
    use crate::analysis::cache::{key_version, AnalysisCache, FileStamp, VERSIONS};
    use crate::analysis::key::{ChromaAnalyzer, KeySource};
    use crate::analysis::key_net::{tests::test_path, KeyNet};
    use crate::analysis::lyrics_model::file_sha256;
    use crate::analysis::spectrogram::{
        analyze_source_with_key, refresh_paced_with_key, Spectrogram,
    };
    use crate::audio::decode::Decoder;
    use crate::audio::test_util::{temp_path, write_wav};
    use crate::audio::Sample;
    use std::path::PathBuf;

    /// Deneme modelinin paketi.
    struct Toy {
        file: PathBuf,
        sha256: String,
        bytes: u64,
    }

    impl Toy {
        fn new() -> Self {
            let file = test_path();
            Self {
                sha256: file_sha256(&file).unwrap(),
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
        let dir = temp_path("ton-paketi-kur");
        assert!(!installed(&dir, toy.package()));
        install(&toy.file, &dir, toy.package()).unwrap();
        assert!(installed(&dir, toy.package()));
        assert_eq!(files(&dir), [MODEL_FILE]);
        assert!(KeyNet::open(&dir.join(MODEL_FILE), &toy.sha256).is_ok());
        // Kurulu dosyanın kendisi yeniden seçilebilir (kopyalanmaz).
        install(&dir.join(MODEL_FILE), &dir, toy.package()).unwrap();
        assert_eq!(files(&dir), [MODEL_FILE]);
        uninstall(&dir).unwrap();
        assert!(!installed(&dir, toy.package()));
        assert!(files(&dir).is_empty());
        // Kurulu değilken kaldırmak hata değil.
        uninstall(&dir).unwrap();
        uninstall(&temp_path("ton-paketi-hic-yok")).unwrap();
    }

    #[test]
    fn yanlis_ozet_yarim_ya_da_uzun_dosya_reddedilir_kurulu_pakete_dokunulmaz() {
        let toy = Toy::new();
        let dir = temp_path("ton-paketi-yanlis");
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
            let source = temp_path(&format!("ton-paketi-yanlis-{i}")).with_extension("onnx");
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
        // Eksik dosya ya da klasör seçildi.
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
        let dir = temp_path("ton-paketi-urun");
        assert!(matches!(
            install(&toy.file, &dir, PRODUCT),
            Err(PackageError::NotPackage)
        ));
        assert!(files(&dir).is_empty());
        assert_eq!(PRODUCT.sha256.len(), 64);
    }

    /// Paketi hazırlayan betikler programın beklediği dosyayı üretir: üçünde de aynı özet. `hazirla.ps1` Windows
    /// PowerShell 5.1'de dış programın hatasında durur (her `& ` çağrısının ardından `$LASTEXITCODE`), "Bitti"yi
    /// yalnızca dosya ve özeti denetlendikten sonra yazar ve UTF-8 BOM'ludur (5.1 BOM'suz Türkçeyi bozar). Betik bu
    /// ortamda çalıştırılamadığı için metni denetlenir.
    #[test]
    fn hazirlama_betikleri_ayni_ozeti_bekler_ve_hatada_durur() {
        let ps1 = include_str!("../../ton-modeli/hazirla.ps1");
        let py = include_str!("../../ton-modeli/onnx_cevir.py");
        assert!(ps1.starts_with('\u{feff}'), "BOM yok");
        assert!(ps1.contains(&format!("$expected = \"{MODEL_SHA256}\"")));
        assert!(py.contains(&format!("ONNX_SHA256 = \"{MODEL_SHA256}\"")));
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
    }

    #[test]
    fn ayni_anda_kurulumlar_birbirini_bozmaz() {
        let toy = Toy::new();
        let dir = temp_path("ton-paketi-ayni-anda");
        std::thread::scope(|scope| {
            let runs: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| install(&toy.file, &dir, toy.package())))
                .collect();
            for run in runs {
                assert!(run.join().unwrap().is_ok());
            }
        });
        assert_eq!(files(&dir), [MODEL_FILE]);
        assert_eq!(file_sha256(&dir.join(MODEL_FILE)).unwrap(), toy.sha256);
    }

    /// La4 (440 Hz) ağırlıklı, 44,1 kHz dışı (48 kHz, stereo) bir şarkı: deneme modeli la minör der; kroma yolu
    /// tek notadan La majör ya da minör bulabilir.
    fn song(seconds: f64) -> PathBuf {
        let path = temp_path("ton-paketi-sarki").with_extension("wav");
        let rate = 48_000;
        write_wav(
            &path,
            rate,
            2,
            (seconds * f64::from(rate)) as usize,
            |i, _| {
                let t = i as f64 / f64::from(rate);
                0.3 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
                    + 0.1 * (2.0 * std::f64::consts::PI * 880.0 * t).sin()
            },
        );
        path
    }

    fn analyze(path: &Path, net: Option<&KeyNet>) -> crate::analysis::spectrogram::SavedAnalysis {
        let spectrogram = Spectrogram::new();
        let mut decoder = Decoder::open(path).unwrap();
        analyze_source_with_key(&mut decoder, &spectrogram, &mut || {}, None, net);
        spectrogram.saved().expect("analiz bitti")
    }

    #[test]
    fn paketle_ton_agdan_paketsiz_eski_yol_digerleri_ayni() {
        let path = song(6.0);
        let net = KeyNet::open(&test_path(), &Toy::new().sha256).unwrap();
        let plain = analyze(&path, None);
        let with = analyze(&path, Some(&net));
        let plain_key = plain.key.clone().unwrap();
        let net_key = with.key.clone().unwrap();
        // Paketsiz: şarkının tonu bgate'ten; kroma yine saklanır (parmak izi, bölümler).
        assert_eq!(plain_key.source, KeySource::Bgate);
        // Paketle: ton ağdan (la minör), kroma ve akort aynı (parmak izi ve bölümler için saklanır).
        assert_eq!(net_key.source, KeySource::Net);
        let k = net_key.key.unwrap();
        assert_eq!((k.tonic, k.minor, k.camelot_code()), (9, true, "8A".into()));
        assert_eq!(net_key.chroma, plain_key.chroma);
        assert_eq!(net_key.tuning, plain_key.tuning);
        // Ton dışındaki her şey aynı.
        assert_eq!(with.levels, plain.levels);
        assert_eq!(with.beats, plain.beats);
        assert_eq!(with.loudness, plain.loudness);
        assert_eq!(with.bass_peaks, plain.bass_peaks);
    }

    #[test]
    fn ag_icin_cok_kisa_sarki_kroma_yolunda_kalir_ama_paketli_sayilir() {
        // 1 sn: 5 kare (< 8). Ağ atlar: ton kroma yolunun yedeğinden (bgate paketli yolda çalışmaz, maliyet için),
        // ama önbellekte paketli sürümle saklanır (her taramada yeniden denenmez).
        let path = song(1.0);
        let net = KeyNet::open(&test_path(), &Toy::new().sha256).unwrap();
        let with = analyze(&path, Some(&net)).key.unwrap();
        assert_eq!(with.source, KeySource::NetSkipped);
        // Beklenen ton: aynı sesten kroma yolu (bgate değil).
        let mut decoder = Decoder::open(&path).unwrap();
        let (rate, channels) = (decoder.info().sample_rate, decoder.info().channels.max(1));
        let mut chroma = ChromaAnalyzer::new(rate);
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            for frame in chunk.chunks_exact(channels) {
                chroma.add(frame.iter().sum::<Sample>() / channels as Sample);
            }
        }
        let expected = chroma.finish();
        assert!(expected.key.is_some());
        assert_eq!(with.key, expected.key);
        assert_eq!(with.chroma, expected.chroma);
        assert_eq!(key_version(with.source), key_version(KeySource::Net));
        assert_ne!(key_version(with.source), key_version(KeySource::Bgate));
    }

    /// Önbellek: paket kurulunca yalnızca ton parçası eskir; yenileme tonu ağla hesaplar, kareler ve ritim
    /// önbellekten aynen gelir. Paket kaldırılınca ton yeniden kroma yolundan.
    #[test]
    fn paket_kurulunca_yalniz_ton_yeniden_hesaplanir_kaldirilinca_geri_doner() {
        let path = song(6.0);
        let stamp = FileStamp::of(&path).unwrap();
        let net = KeyNet::open(&test_path(), &Toy::new().sha256).unwrap();
        let db = temp_path("ton-paketi-onbellek.sqlite3");
        let plain = analyze(&path, None);
        AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(false)
            .store(&path, stamp, &plain)
            .unwrap();
        // Paketsiz önbellek: hiçbir parça eski değil.
        let cache = AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(false);
        assert!(!cache.load(&path, stamp).unwrap().unwrap().stale.any());
        // Paket kuruldu: yalnızca ton eski.
        let cache = AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(true);
        let cached = cache.load(&path, stamp).unwrap().unwrap();
        assert!(cached.stale.key);
        assert!(!(cached.stale.rhythm || cached.stale.loudness || cached.stale.bass));
        assert!(cached.saved.key.is_none());
        assert_eq!(cached.saved.levels, plain.levels);
        assert_eq!(cache.expected_key_version(), key_version(KeySource::Net));
        assert_ne!(cache.expected_key_version(), VERSIONS.key);
        let target = Spectrogram::new();
        let mut open = || Decoder::open(&path).ok();
        assert!(refresh_paced_with_key(
            cached,
            &mut open,
            &target,
            &mut || {},
            None,
            Some(&net)
        ));
        let refreshed = target.saved().unwrap();
        let key = refreshed.key.clone().unwrap();
        assert_eq!(key.source, KeySource::Net);
        assert_eq!(key.key.map(|k| (k.tonic, k.minor)), Some((9, true)));
        assert_eq!(refreshed.levels, plain.levels);
        assert_eq!(refreshed.beats, plain.beats);
        cache.store(&path, stamp, &refreshed).unwrap();
        assert!(!cache.load(&path, stamp).unwrap().unwrap().stale.any());
        // Paket kaldırıldı: ton yeniden eski, yenilenince kroma yolundan.
        let cache = AnalysisCache::open(&db)
            .unwrap()
            .with_key_net_expected(false);
        let cached = cache.load(&path, stamp).unwrap().unwrap();
        assert!(cached.stale.key && !cached.stale.rhythm);
        let target = Spectrogram::new();
        assert!(refresh_paced_with_key(
            cached,
            &mut open,
            &target,
            &mut || {},
            None,
            None
        ));
        assert_eq!(target.saved().unwrap().key, plain.key);
    }
}
