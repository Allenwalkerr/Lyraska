use super::*;
use crate::audio::peq::{FilterKind, HeadphoneSettings, HeadphoneState};
use crate::audio::test_util::temp_path;

fn toy_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/kulaklik-paketi")
}

fn toy_profile(source: &str, group: &str, name: &str) -> String {
    std::fs::read_to_string(
        toy_dir()
            .join("results")
            .join(source)
            .join(group)
            .join(name)
            .join(format!("{name}{PROFILE_SUFFIX}")),
    )
    .unwrap()
}

/// Deneme ağacından kurulmuş paket ve kurulduğu klasör.
fn installed_toy() -> (Package, PathBuf) {
    let dir = temp_path("kulaklik-paketi");
    let (package, skipped) = install(&toy_dir(), &dir).unwrap();
    // "Bozuk Profil" ve "Desteklenmeyen Süzgeç" atlanır; dosyasız klasör sayılmaz.
    assert_eq!(skipped, 2);
    (package, dir)
}

fn names(results: &[HeadphonePreset]) -> Vec<(&str, &str)> {
    // Arama sonuçları: bkz. `Package::search`.
    results
        .iter()
        .map(|r| (r.name.as_str(), r.source.as_str()))
        .collect()
}

fn raw(name: &str) -> RawProfile {
    RawProfile {
        source: "oratory1990".into(),
        group: "over-ear".into(),
        name: name.into(),
        eq: "Preamp: -1 dB\nFilter 1: ON PK Fc 1000 Hz Gain 1 dB Q 1\n".into(),
    }
}

fn file_with(profiles: Vec<RawProfile>) -> PackageFile {
    PackageFile {
        format: FORMAT.into(),
        version: VERSION,
        source_commit: Some("abc123".into()),
        profiles,
    }
}

fn bytes_of(file: &PackageFile) -> Vec<u8> {
    serde_json::to_vec(file).unwrap()
}

#[test]
fn autoeq_klasorunden_kurulur_okunamayan_profil_atlanir() {
    let (package, dir) = installed_toy();
    assert_eq!(package.len(), 8);
    assert!(dir.join(PACKAGE_FILE).is_file());
    // Kurulan dosya yeniden açılınca aynı paket.
    let loaded = load(&dir).unwrap().unwrap();
    assert_eq!(loaded.len(), 8);
    assert_eq!(
        names(&loaded.search("deneme", 50)),
        names(&package.search("deneme", 50))
    );
}

#[test]
fn zipin_ust_klasoru_ya_da_results_klasoru_secilebilir() {
    // "results" klasörünün kendisi.
    let (file, _) = build_from_autoeq(&toy_dir().join("results")).unwrap();
    assert_eq!(file.profiles.len(), 8);
    // ZIP'ten çıkan "AutoEq-master" klasörünün üstü: bir alt klasörün results/'ı aranır.
    let top = temp_path("ust");
    let inner = top
        .join("AutoEq-master")
        .join("results")
        .join("oratory1990");
    std::fs::create_dir_all(&inner).unwrap();
    let group = inner.join("over-ear").join("Deneme Akustik HD 100");
    std::fs::create_dir_all(&group).unwrap();
    std::fs::write(
        group.join(format!("Deneme Akustik HD 100{PROFILE_SUFFIX}")),
        toy_profile("oratory1990", "over-ear", "Deneme Akustik HD 100"),
    )
    .unwrap();
    let (file, skipped) = build_from_autoeq(&top).unwrap();
    assert_eq!((file.profiles.len(), skipped), (1, 0));
    // Profilsiz klasör.
    let empty = temp_path("bos");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(matches!(
        build_from_autoeq(&empty),
        Err(PackageError::NoProfiles)
    ));
}

#[test]
fn paket_dosyasi_kurulur_ayni_baytlar_yazilir() {
    let (file, _) = build_from_autoeq(&toy_dir()).unwrap();
    let source = temp_path("paket").with_extension("json");
    let bytes = bytes_of(&file);
    std::fs::write(&source, &bytes).unwrap();
    let dir = temp_path("kurulum");
    let (package, skipped) = install(&source, &dir).unwrap();
    assert_eq!((package.len(), skipped), (8, 0));
    assert_eq!(std::fs::read(dir.join(PACKAGE_FILE)).unwrap(), bytes);
    // Seçilen dosyaya dokunulmaz.
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
}

/// Bozma tablosunda beklenen hata.
type Expected = fn(&PackageError) -> bool;

/// Bozma tablosu: her bozuk paket reddedilir, kurulu pakete dokunulmaz, iz kalmaz.
#[test]
fn bozuk_paketler_reddedilir_kurulu_pakete_dokunmaz() {
    let (_, dir) = installed_toy();
    let before = std::fs::read(dir.join(PACKAGE_FILE)).unwrap();
    let good = file_with(vec![raw("Deneme A"), raw("Deneme B")]);
    let good_bytes = bytes_of(&good);

    let mut wrong_format = good.clone();
    wrong_format.format = "baska-bir-sey".into();
    let mut future = good.clone();
    future.version = 2;
    let mut bad_eq = good.clone();
    bad_eq.profiles[1].eq = "Filter 1: ON PK Fc abc Hz Gain 1 dB Q 1\n".into();
    let mut empty_eq = good.clone();
    empty_eq.profiles[0].eq = "# yalnızca yorum\n".into();
    let mut unsupported = good.clone();
    unsupported.profiles[0].eq = "Filter 1: ON XX Fc 100 Hz Gain 1 dB Q 1\n".into();
    let mut long_eq = good.clone();
    long_eq.profiles[0].eq = format!(
        "{}Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n",
        "# x\n".repeat(MAX_EQ_BYTES / 4 + 1)
    );
    let mut duplicate = good.clone();
    duplicate.profiles[1] = raw("Deneme A");
    let mut no_name = good.clone();
    no_name.profiles[0].name = "  ".into();
    let mut control = good.clone();
    control.profiles[0].name = "Deneme\nA".into();
    let mut long_name = good.clone();
    long_name.profiles[0].name = "a".repeat(MAX_TEXT_CHARS + 1);
    let mut no_profiles = good.clone();
    no_profiles.profiles.clear();
    let mut too_many = good.clone();
    too_many.profiles = (0..=MAX_PROFILES)
        .map(|i| raw(&format!("Deneme {i}")))
        .collect();
    let mut bad_commit = good.clone();
    bad_commit.source_commit = Some("a\u{0}b".into());

    let cases: Vec<(&str, Vec<u8>, Expected)> = vec![
        ("boş dosya", Vec::new(), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("JSON değil", b"Preamp: -1 dB".to_vec(), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        (
            "yarım dosya",
            good_bytes[..good_bytes.len() / 2].to_vec(),
            |e| matches!(e, PackageError::NotPackage),
        ),
        ("başka biçim", bytes_of(&wrong_format), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("gelecek sürüm", bytes_of(&future), |e| {
            matches!(e, PackageError::UnsupportedVersion(2))
        }),
        (
            "gelecek sürüm, farklı yapı",
            br#"{"format":"lyraska-kulaklik-paketi","version":3,"kayitlar":[]}"#.to_vec(),
            |e| matches!(e, PackageError::UnsupportedVersion(3)),
        ),
        (
            "alan eksik",
            br#"{"format":"lyraska-kulaklik-paketi","version":1}"#.to_vec(),
            |e| matches!(e, PackageError::NotPackage),
        ),
        (
            "bozuk sayı",
            bytes_of(&bad_eq),
            |e| matches!(e, PackageError::BadProfile { name, .. } if name == "Deneme B"),
        ),
        ("süzgeçsiz profil", bytes_of(&empty_eq), |e| {
            matches!(e, PackageError::BadProfile { .. })
        }),
        ("desteklenmeyen süzgeç", bytes_of(&unsupported), |e| {
            matches!(e, PackageError::BadProfile { .. })
        }),
        ("çok uzun profil", bytes_of(&long_eq), |e| {
            matches!(e, PackageError::BadProfile { .. })
        }),
        ("aynı profil iki kez", bytes_of(&duplicate), |e| {
            matches!(e, PackageError::Duplicate(_))
        }),
        ("adsız profil", bytes_of(&no_name), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("adda satır sonu", bytes_of(&control), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("çok uzun ad", bytes_of(&long_name), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("profilsiz paket", bytes_of(&no_profiles), |e| {
            matches!(e, PackageError::NotPackage)
        }),
        ("çok profil", bytes_of(&too_many), |e| {
            matches!(e, PackageError::TooManyProfiles)
        }),
        ("bozuk sürüm bilgisi", bytes_of(&bad_commit), |e| {
            matches!(e, PackageError::NotPackage)
        }),
    ];
    for (i, (label, bytes, expected)) in cases.iter().enumerate() {
        let source = temp_path(&format!("bozuk-{i}")).with_extension("json");
        std::fs::write(&source, bytes).unwrap();
        match install(&source, &dir) {
            Err(e) => assert!(expected(&e), "{label}: {e}"),
            Ok(_) => panic!("{label}: kabul edildi"),
        }
        assert_eq!(
            std::fs::read(dir.join(PACKAGE_FILE)).unwrap(),
            before,
            "{label}"
        );
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files.len(), 1, "{label}: klasörde iz kaldı");
    }
    // Sağlam paket aynı klasöre kurulur.
    let source = temp_path("saglam").with_extension("json");
    std::fs::write(&source, &good_bytes).unwrap();
    assert_eq!(install(&source, &dir).unwrap().0.len(), 2);
}

#[test]
fn okuma_siniri_tam_sinirdaki_dosyayi_alir_bir_bayt_fazlasini_reddeder() {
    let path = temp_path("sinir.bin");
    std::fs::write(&path, vec![7u8; 100]).unwrap();
    assert_eq!(read_limited(&path, 100).unwrap().len(), 100);
    assert!(matches!(
        read_limited(&path, 99),
        Err(PackageError::TooLarge)
    ));
    // Sınırın kendisi okunanı kısaltmaz: dosyanın tamamı gelir.
    assert_eq!(read_limited(&path, 1000).unwrap(), vec![7u8; 100]);
}

#[test]
fn sinirdan_buyuk_paket_dosyasi_kurulmaz() {
    let source = temp_path("buyuk").with_extension("json");
    let file = std::fs::File::create(&source).unwrap();
    file.set_len(MAX_PACKAGE_BYTES + 1).unwrap();
    let dir = temp_path("buyuk-kurulum");
    assert!(matches!(
        install(&source, &dir),
        Err(PackageError::TooLarge)
    ));
    assert!(!dir.exists());
    // Olmayan dosya.
    assert!(matches!(
        install(&temp_path("yok.json"), &dir),
        Err(PackageError::Io(_))
    ));
}

#[test]
fn arama_turkce_harflere_buyuk_kucuk_harfe_bosluga_dayanikli() {
    let (package, _) = installed_toy();
    for query in [
        "Şimşek İğne",
        "şimşek iğne",
        "SIMSEK IGNE",
        "simsek igne ie5",
        "ŞİMŞEK-İĞNE IE-5",
        "igne",
    ] {
        assert_eq!(
            names(&package.search(query, 50)),
            [("Şimşek İğne IE 5", "crinacle")],
            "{query}"
        );
    }
    // "I" ve "ı" aynı sayılır ("Ilık" yazmak için Türkçe klavye gerekmez).
    for query in ["ılık", "ILIK", "ilik örnek", "IlIk ornek pro"] {
        assert_eq!(
            names(&package.search(query, 50)),
            [("Ilık Örnek Pro", "Super Review")],
            "{query}"
        );
    }
    // Model adı boşluksuz ya da tireli yazılabilir; sözcük sırası fark etmez.
    for query in ["hd100", "HD-100", "hd 100", "100 deneme", "akustik hd"] {
        assert_eq!(package.search(query, 50).len(), 3, "{query}");
    }
    assert!(package.search("", 50).is_empty());
    assert!(package.search("  - ", 50).is_empty());
    assert!(package.search("yok böyle", 50).is_empty());
}

#[test]
fn marka_kisaltmalari_acilir() {
    let (package, _) = installed_toy();
    for query in ["b&o", "B&O deneme", "bo 9", "bang olufsen"] {
        assert_eq!(
            names(&package.search(query, 50)),
            [("Bang & Olufsen Deneme 9", "oratory1990")],
            "{query}"
        );
    }
    assert_eq!(
        names(&package.search("ue deneme", 50)),
        [("Ultimate Ears Deneme 3", "Innerfidelity")]
    );
}

#[test]
fn kisaltmanin_acilimi_harf_eslesmesinden_once_gelir() {
    // "b&o" → "bo": "Bose" ve "Boss" da harfçe eşleşir, ama aranan Bang & Olufsen'dir.
    let profiles = ["Bose Deneme 35", "Boss Deneme X", "Bang & Olufsen Deneme 9"]
        .into_iter()
        .map(raw)
        .collect();
    let package = Package::from_bytes(&bytes_of(&file_with(profiles))).unwrap();
    for query in ["b&o", "B&O", "bo"] {
        assert_eq!(
            package.search(query, 50).first().map(|p| p.name.as_str()),
            Some("Bang & Olufsen Deneme 9"),
            "{query}"
        );
    }
    // Harfçe eşleşenler yine listede.
    assert_eq!(package.search("b&o", 50).len(), 3);
    // Kısaltma olmayan aramada sıra değişmez: adı aramayla başlayanlar önce.
    let bos = package.search("bos", 50);
    assert_eq!(
        names(&bos),
        [
            ("Boss Deneme X", "oratory1990"),
            ("Bose Deneme 35", "oratory1990")
        ]
    );
}

#[test]
fn ayni_kulaklikta_autoeqin_onerdigi_once_kaynak_etiketiyle() {
    let (package, _) = installed_toy();
    let results = package.search("deneme akustik hd 100", 50);
    assert_eq!(
        names(&results),
        [
            ("Deneme Akustik HD 100", "oratory1990"),
            ("Deneme Akustik HD 100", "crinacle"),
            ("Deneme Akustik HD 100", "Rtings"),
        ]
    );
    assert_eq!(
        results.iter().map(|r| r.recommended).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(
        (results[1].rig.as_str(), results[1].form.as_str()),
        ("GRAS 43AG-7", "over-ear")
    );
    assert_eq!(
        results
            .iter()
            .map(|r| r.target.as_deref())
            .collect::<Vec<_>>(),
        [Some("Harman kulak üstü 2018"); 3]
    );
    let in_ear = package.search("iğne", 1);
    assert_eq!(
        (in_ear[0].rig.as_str(), in_ear[0].target.as_deref()),
        ("711", Some("AutoEq kulak içi"))
    );
    // Bilinmeyen kaynak ve klasör: hedef yazılmaz, yine de bulunur ve önerilir (tek ölçüm).
    let unknown = package.search("kayıp düzenek", 50);
    assert_eq!(
        (
            unknown[0].form.as_str(),
            unknown[0].target.as_deref(),
            unknown[0].recommended
        ),
        ("", None, true)
    );
    // Adın tamamı eşleşen, adı aramayla başlayandan önce; sonuç sayısı sınırlı.
    assert_eq!(package.search("deneme", 2).len(), 2);
    assert_eq!(
        package.search("deneme", 50)[0].name,
        "Deneme Akustik HD 100"
    );
}

#[test]
fn secilen_profil_elle_yuklenenle_ayni_peq_durumuna_gecer() {
    let (package, _) = installed_toy();
    let hit = &package.search("deneme akustik hd 100", 50)[1];
    assert_eq!(hit.source, "crinacle");
    let applied = package.profile_of(hit).unwrap();
    let text = toy_profile("crinacle", "GRAS 43AG-7 over-ear", "Deneme Akustik HD 100");
    let by_hand = HeadphoneProfile::parse(&text, "Deneme Akustik HD 100 (crinacle)").unwrap();
    assert_eq!(applied, by_hand);
    assert_eq!(applied.preamp_db, -3.0);
    assert_eq!(applied.filters.len(), 2);
    assert_eq!(applied.filters[1].kind, FilterKind::Peaking);
    assert_eq!(
        (
            applied.filters[1].freq_hz,
            applied.filters[1].gain_db,
            applied.filters[1].q
        ),
        (6000.0, -4.0, 3.0)
    );
    // Arayüzün gördüğü durum ve eğri de elle yüklemeyle aynı.
    let state = |profile: HeadphoneProfile| {
        HeadphoneState::new(
            HeadphoneSettings {
                enabled: true,
                profile: Some(profile),
            }
            .sanitized(),
        )
    };
    assert_eq!(state(applied), state(by_hand));
}

#[test]
fn arada_paket_degistiyse_baska_profil_uygulanmaz() {
    let (package, _) = installed_toy();
    let hit = &package.search("iğne", 1)[0];
    let renamed = HeadphonePreset {
        name: "Başka Kulaklık".into(),
        ..hit.clone()
    };
    assert!(matches!(
        package.profile_of(&renamed),
        Err(PackageError::Changed)
    ));
    let missing = HeadphonePreset {
        id: u32::MAX,
        ..hit.clone()
    };
    assert!(matches!(
        package.profile_of(&missing),
        Err(PackageError::Changed)
    ));
    // Aynı ad, başka ölçüm (kaynak ya da düzenek farklı): uygulanmaz.
    let other = HeadphonePreset {
        source: "oratory1990".into(),
        ..hit.clone()
    };
    assert!(matches!(
        package.profile_of(&other),
        Err(PackageError::Changed)
    ));
    let other_rig = HeadphonePreset {
        rig: "Başka Düzenek".into(),
        ..hit.clone()
    };
    assert!(matches!(
        package.profile_of(&other_rig),
        Err(PackageError::Changed)
    ));
    let other_form = HeadphonePreset {
        form: "over-ear".into(),
        ..hit.clone()
    };
    assert!(matches!(
        package.profile_of(&other_form),
        Err(PackageError::Changed)
    ));
    assert!(package.profile_of(hit).is_ok());
}

#[test]
fn paket_yokken_onbellek_kurulu_degil_der_eski_yol_calisir() {
    let data = temp_path("veri");
    let cache = PackageCache::new(Ok(data.clone()));
    assert_eq!(cache.info().unwrap(), HeadphonePackageInfo::default());
    assert_eq!(
        cache.package().unwrap_err(),
        PackageError::NotInstalled.to_string()
    );
    // Elle içe aktarma pakete bağlı değil.
    let text = toy_profile("oratory1990", "over-ear", "Deneme Akustik HD 100");
    assert!(HeadphoneProfile::parse(&text, "Elle").is_ok());
    // Kurulunca bilgi ve arama.
    let info = cache.install(&toy_dir()).unwrap();
    assert_eq!((info.installed, info.profiles, info.skipped), (true, 8, 2));
    assert_eq!(cache.package().unwrap().search("igne", 5).len(), 1);
    // Yeni açılan önbellek diskten okur (program yeniden başladı).
    let again = PackageCache::new(Ok(data));
    let info = again.info().unwrap();
    assert_eq!((info.installed, info.profiles, info.skipped), (true, 8, 0));
}

#[test]
fn diskte_bozulmus_paket_sorunu_bildirir_yeniden_kurulabilir() {
    let data = temp_path("veri-bozuk");
    let dir = data.join(PACKAGE_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(PACKAGE_FILE), b"{\"format\":").unwrap();
    let cache = PackageCache::new(Ok(data));
    let info = cache.info().unwrap();
    assert!(!info.installed);
    assert!(info.problem.is_some());
    assert!(cache.package().is_err());
    assert!(cache.install(&toy_dir()).unwrap().installed);
    assert!(cache.info().unwrap().installed);
}

#[test]
fn veri_klasoru_yoksa_anlasilir_hata() {
    let cache = PackageCache::new(Err("veri klasörü yok".into()));
    assert_eq!(cache.info().unwrap_err(), "veri klasörü yok");
    assert!(cache.install(&toy_dir()).is_err());
}

#[test]
fn ayni_anda_iki_kurulum_birbirini_bozmaz() {
    let dir = temp_path("ayni-anda");
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| install(&toy_dir(), &dir)))
            .collect();
        for run in runs {
            assert!(run.join().unwrap().is_ok());
        }
    });
    assert_eq!(load(&dir).unwrap().unwrap().len(), 8);
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert_eq!(files.len(), 1);
}

#[test]
fn hedef_ve_oncelik_tablolari_autoeqin_klasorleriyle_tutarli() {
    // Öncelik listesinde her (kaynak, klasör) bir kez.
    let unique: HashSet<_> = PRIORITY.iter().collect();
    assert_eq!(unique.len(), PRIORITY.len());
    // Listedeki her klasörün hedefi bilinir.
    for (source, group) in PRIORITY {
        let (rig, form) = split_group(group);
        assert!(
            target_label(source, &form, &rig).is_some(),
            "{source} / {group}"
        );
    }
    assert_eq!(
        split_group("Bruel & Kjaer 5128 in-ear"),
        ("Bruel & Kjaer 5128".to_owned(), "in-ear".to_owned())
    );
    assert_eq!(split_group("deneme"), ("deneme".to_owned(), String::new()));
}

/// Gerçek AutoEq verisiyle (yalnızca sahibinin ya da Claude'un bilgisayarında): bütün profiller okunur,
/// bilinen kulaklıklar bulunur. Elle: `LYRASKA_AUTOEQ=<AutoEq klasörü> cargo test gercek_autoeq -- --ignored`.
#[test]
#[ignore = "gerçek AutoEq klasörü gerekir; elle: LYRASKA_AUTOEQ"]
fn gercek_autoeq_klasoru_kurulur_ve_aranir() {
    let source = PathBuf::from(std::env::var("LYRASKA_AUTOEQ").expect("LYRASKA_AUTOEQ"));
    let dir = temp_path("gercek-autoeq");
    let started = std::time::Instant::now();
    let (package, skipped) = install(&source, &dir).unwrap();
    eprintln!(
        "{} profil, {skipped} atlandı, {:.1} sn",
        package.len(),
        started.elapsed().as_secs_f64()
    );
    let started = std::time::Instant::now();
    let loaded = load(&dir).unwrap().unwrap();
    eprintln!("yeniden açma {:.2} sn", started.elapsed().as_secs_f64());
    assert_eq!(loaded.len(), package.len());
    let started = std::time::Instant::now();
    let hd650 = loaded.search("hd650", MAX_RESULTS);
    eprintln!("arama {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
    for hit in hd650.iter().take(6) {
        eprintln!(
            "  {} — {} {} {:?} {}",
            hit.name, hit.source, hit.rig, hit.target, hit.recommended
        );
    }
    let first = &hd650[0];
    assert_eq!(
        (first.name.as_str(), first.source.as_str()),
        ("Sennheiser HD 650", "oratory1990")
    );
    assert!(first.recommended);
    assert!(loaded.profile_of(first).is_ok());
    // Kısaltma: "b&o" Bose'u değil Bang & Olufsen'i getirir (incelemede Bose önce geliyordu).
    for query in ["b&o", "b&o h9"] {
        let hit = &loaded.search(query, 5)[0];
        eprintln!("  {query}: {}", hit.name);
        assert!(
            hit.name.starts_with("Bang & Olufsen"),
            "{query}: {}",
            hit.name
        );
    }
}

#[test]
fn sonuc_sayfasi_sinirda_kesildigini_soyler() {
    let (package, _) = installed_toy();
    let page = package.search_page("deneme", 2);
    assert_eq!((page.presets.len(), page.truncated), (2, true));
    let page = package.search_page("deneme", 50);
    assert!(!page.truncated);
    assert_eq!(page.presets, package.search("deneme", 50));
    // Tam sınır kadar sonuç: kesilmedi.
    let all = page.presets.len();
    assert!(!package.search_page("deneme", all).truncated);
}

#[test]
fn paket_kaldirilinca_arama_kapanir_uygulanmis_profil_ve_baska_dosyalar_kalir() {
    let data = temp_path("veri-kaldir");
    let cache = PackageCache::new(Ok(data.clone()));
    cache.install(&toy_dir()).unwrap();
    let hit = cache.package().unwrap().search("iğne", 1)[0].clone();
    let applied = cache.package().unwrap().profile_of(&hit).unwrap();
    // Veri klasöründeki başka dosyalar (ayarlar, başka paketler) kaldırmadan etkilenmez.
    std::fs::write(data.join("settings.json"), b"{}").unwrap();
    std::fs::write(data.join(PACKAGE_DIR).join("baska.txt"), b"x").unwrap();
    let info = cache.uninstall().unwrap();
    assert_eq!(info, HeadphonePackageInfo::default());
    assert!(!data.join(PACKAGE_DIR).join(PACKAGE_FILE).exists());
    assert!(data.join("settings.json").is_file());
    assert!(data.join(PACKAGE_DIR).join("baska.txt").is_file());
    assert_eq!(
        cache.package().unwrap_err(),
        PackageError::NotInstalled.to_string()
    );
    // Uygulanmış profil kendi başına durur (settings.json'daki kopya): paket olmadan da aynı.
    let text = toy_profile("crinacle", "711 in-ear", "Şimşek İğne IE 5");
    assert_eq!(
        applied,
        HeadphoneProfile::parse(&text, "Şimşek İğne IE 5 (crinacle)").unwrap()
    );
    // Yeni açılan önbellek de kurulu değil der; kurulu değilken kaldırmak hata değil.
    assert!(
        !PackageCache::new(Ok(data.clone()))
            .info()
            .unwrap()
            .installed
    );
    assert!(cache.uninstall().is_ok());
    // Yeniden kurulabilir.
    assert!(cache.install(&toy_dir()).unwrap().installed);
}

#[test]
fn bozulmus_paket_de_kaldirilabilir() {
    let data = temp_path("veri-bozuk-kaldir");
    let dir = data.join(PACKAGE_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(PACKAGE_FILE), b"bozuk").unwrap();
    let cache = PackageCache::new(Ok(data));
    assert!(cache.info().unwrap().problem.is_some());
    cache.uninstall().unwrap();
    assert_eq!(cache.info().unwrap(), HeadphonePackageInfo::default());
}

/// İki farklı paket aynı anda kurulunca bellekteki paket diskteki paketle aynı kalmalı.
#[test]
fn yarisan_kurulumlarda_bellek_ve_disk_ayni_paketi_gosterir() {
    let small = temp_path("kucuk").with_extension("json");
    std::fs::write(
        &small,
        bytes_of(&file_with(vec![raw("Tek Deneme Kulaklık")])),
    )
    .unwrap();
    for round in 0..20 {
        let data = temp_path(&format!("yaris-{round}"));
        let cache = PackageCache::new(Ok(data.clone()));
        std::thread::scope(|scope| {
            for i in 0..4 {
                let (cache, small) = (&cache, &small);
                scope.spawn(move || {
                    let source = if i % 2 == 0 { toy_dir() } else { small.clone() };
                    cache.install(&source).unwrap();
                });
            }
            for _ in 0..2 {
                scope.spawn(|| {
                    let _ = cache.uninstall();
                });
            }
        });
        let on_disk = load(&data.join(PACKAGE_DIR)).unwrap().map(|p| p.len());
        let in_memory = cache.package().ok().map(|p| p.len());
        assert_eq!(in_memory, on_disk, "tur {round}");
    }
}

/// Paketi hazırlayan `hazirla.ps1` Windows PowerShell 5.1'de çalışır ve bu ortamda çalıştırılamadığı için metni
/// denetlenir: UTF-8 BOM'lu (5.1 BOM'suz Türkçeyi bozar), her hatada durur (`$ErrorActionPreference = "Stop"`,
/// bütün işten önce, yorum satırı değil), "Bitti"yi yalnızca son denetimden sonra yazar, dosyalar C: diskine değil
/// D:'ye (yoksa İndirilenler'e) iner ve sabit AutoEq sürümünü ister.
#[test]
fn hazirlama_betigi_hatada_durur_ve_bitti_yalniz_denetimden_sonra() {
    let ps1 = include_str!("../../kulaklik-paketi/hazirla.ps1");
    assert!(ps1.starts_with('\u{feff}'), "BOM yok");
    let at = |text: &str| {
        ps1.find(text)
            .unwrap_or_else(|| panic!("betikte yok: {text}"))
    };
    let stop = ps1
        .lines()
        .position(|l| l.trim() == "$ErrorActionPreference = \"Stop\"")
        .expect("$ErrorActionPreference = \"Stop\" satırı yok");
    let first_try = ps1
        .lines()
        .position(|l| l.trim() == "try {")
        .expect("try bloğu yok");
    assert!(stop < first_try, "Stop ayarı işten sonra geliyor");
    let done = at("Write-Host \"Bitti:");
    assert!(at("$bad = @($items | Where-Object") < done);
    assert!(at("if ($verified -ne $Expected -or $bad.Count -ne 0)") < done);
    assert!(at("\"D:\\Lyraska-calisma\\kulaklik-paketi\"") < at("$client = New-Object"));
    assert!(ps1.contains("$Commit = \"7ae0f56d53074872b028649617a22bbb4232feb7\""));
    assert!(!ps1.contains("C:\\"), "betik C: diskine yazmamalı");
}
