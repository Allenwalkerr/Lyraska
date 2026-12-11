# Dışarıdan alınan varlıklar ve lisansları

Programa kod dışında eklenen veri ve varlıkların (yazı tipleri, profiller, görseller) kaynağı ve lisansı burada
kayıtlıdır. Her yeni varlığın lisansı eklenmeden önce doğrulanır ve buraya yazılır (bkz. `CLAUDE.md`, lisans
kuralları). Kod bağımlılıklarının lisanslarını CI denetler (`npm run check:licenses`, `cargo deny`).

## Kod bağımlılıklarının bildirimleri (üçüncü taraf lisansları)

- **Ne için:** programa giren açık kaynak kütüphanelerin (Rust crate'leri: symphonia, rubato, rusqlite, tauri vb.;
  npm: React, Tauri API, Inter) lisansları MIT, BSD, Apache-2.0, ISC gibi lisanslardır; bunlar ikili dağıtımda
  telif ve izin metninin verilmesini şart koşar.
- **Dosya:** `public/lisanslar/UCUNCU-TARAF.txt` programla paketlenir; Ayarlar > Lisanslar'dan açılır. Her paket
  için ad, sürüm, lisans ifadesi, kaynak deposu ve telif satırları; sonda bütün lisans metinleri (aynı metin tek
  kez).
- **Üretim:** `npm run notices` (`scripts/third-party-notices.mjs`). Rust tarafı Windows hedefinde çalıştırılabilir
  dosyaya giren crate'lerdir (`cargo tree`, yalnızca normal bağımlılıklar; derleme betikleri ve proc-macro'lar
  programa girmediği için hariç); metinler crate'in kendi paketinden (`~/.cargo/registry/cache`) okunur. npm tarafı
  `package-lock.json`'daki dev olmayan paketlerdir. Çıktı belirlenimcidir; CI `npm run check:notices` ile
  depodakiyle karşılaştırır.
- **Sınır:** lisans dosyası taşımayan birkaç crate (ör. `realfft`, `webview2-com`) için lisans ifadesi ve kaynak
  deposu yazılır; metin aynı deponun başka paketindeyse ona yollanır.

## Inter yazı tipi

- **Ne için:** arayüzün yazı tipi (başlıklar, düğmeler, paneller). Büyük boyutlarda yazı tipinin "Display"
  kesimi (optik boyut ekseni) kendiliğinden devreye girer.
- **Kaynak:** The Inter Project Authors, <https://github.com/rsms/inter>
- **Paket:** `@fontsource-variable/inter` 5.3.0 (npm). Yalnızca `opsz.css` kullanılır: düz stil, ağırlık ve
  optik boyut eksenleri. Yazı tipi dosyaları programın içine paketlenir; çalışırken internete bağlanılmaz.
- **Lisans:** SIL Open Font License 1.1 (OFL-1.1). Ticari kullanıma açıktır. Yazı tipi programla birlikte
  dağıtılabilir; tek başına satılamaz. Inter'in ayrılmış yazı tipi adı (Reserved Font Name) yoktur. Lyraska,
  Fontsource'un alt kümelere ayrılmış woff2 dosyalarını olduğu gibi kullanır.
- **Lisans metni:** programla birlikte dağıtılır: `public/lisanslar/Inter-OFL-1.1.txt` (paketteki `LICENSE`
  dosyasının kopyası).
- **Doğrulama ve onay:** paketin `package.json` lisans alanı ve `LICENSE` dosyası OFL-1.1; AGPL ya da ticari
  kullanım yasağı yok. OFL-1.1 izin listesinde olmadığı için proje sahibine soruldu, 8 Ekim 2026'da onaylandı;
  `src-tauri/deny.toml` izin listesine eklendi.

## Bricolage Grotesque ve JetBrains Mono yazı tipleri

- **Ne için:** kütüphanenin büyük başlıkları (Bricolage Grotesque; proje sahibi bağımsız denetçinin dört önerisi
  arasından seçti, 23 Ekim 2026) ve listedeki sayılar (JetBrains Mono: tempo, süre, sayaçlar).
- **Kaynak:** The Bricolage Grotesque Project Authors, <https://github.com/ateliertriay/bricolage>; The JetBrains
  Mono Project Authors, <https://github.com/JetBrains/JetBrainsMono>
- **Paket:** `@fontsource-variable/bricolage-grotesque` 5.3.0 (`standard.css`: ağırlık, genişlik, optik boyut) ve
  `@fontsource/jetbrains-mono` 5.3.0 (yalnızca 400, latin ve latin-ext). Dosyalar programın içine paketlenir;
  çalışırken internete bağlanılmaz.
- **Lisans:** SIL Open Font License 1.1 (OFL-1.1); paketlerin `package.json` lisans alanı ve `LICENSE` dosyası
  denetlendi. Ayrılmış yazı tipi adı (Reserved Font Name) yok; dosyalar değiştirilmeden kullanılır.
- **Lisans metni:** `public/lisanslar/BricolageGrotesque-OFL-1.1.txt`, `public/lisanslar/JetBrainsMono-OFL-1.1.txt`.

## Audiowide yazı tipi

- **Ne için:** "Kendi resmin" sahnesinde şarkının adı ve süre (kalın, geniş, köşeleri yuvarlak harfler; proje
  sahibinin gönderdiği örnek görünüme en yakın serbest yazı tipi, 24 Ekim 2026; Michroma ve Orbitron'la yan yana
  karşılaştırıldı).
- **Kaynak:** Brian J. Bonislawsky (Astigmatic), <https://github.com/google/fonts/tree/main/ofl/audiowide>
- **Paket:** `@fontsource/audiowide` 5.3.0 (yalnızca 400, latin ve latin-ext: Türkçe harfler dahil). Dosyalar
  programın içine paketlenir; çalışırken internete bağlanılmaz.
- **Lisans:** SIL Open Font License 1.1 (OFL-1.1); paketin `package.json` lisans alanı ve `LICENSE` dosyası
  denetlendi. Ayrılmış yazı tipi adı "Audiowide": yalnızca değiştirilmiş sürümler bu adı taşıyamaz; Lyraska
  Fontsource'un dosyalarını değiştirmeden kullanır (kalınlık CSS ile, dosyaya dokunmadan).
- **Lisans metni:** `public/lisanslar/Audiowide-OFL-1.1.txt`.

## Martian Mono yazı tipi

- **Ne için:** kütüphanede şarkı adları (şarkı satırları; proje sahibinin seçimi, `--font-songs`).
- **Kaynak:** The Martian Mono Project Authors (Evil Martians), <https://github.com/evilmartians/mono>
- **Paket:** `@fontsource-variable/martian-mono` 5.3.0 (`standard.css`). Dosyalar programın içine paketlenir;
  çalışırken internete bağlanılmaz.
- **Lisans:** SIL Open Font License 1.1 (OFL-1.1); paketin `package.json` lisans alanı OFL-1.1. Telif satırı
  ("Copyright 2020 The Martian Mono Project Authors") "Reserved Font Name" bildirmiyor; Lyraska dosyaları
  değiştirmeden kullanır.
- **Lisans metni:** `public/lisanslar/MartianMono-OFL-1.1.txt`.

## Yıldız atlası: HYG kataloğu ve Stellarium takımyıldız çizgileri

- **Ne için:** Sanatçılar görünümünde her sanatçının "basılı yıldız atlası levhası" (adı gökyüzünde sabit bir yere
  düşer; o yerin gerçek yıldızları ve takımyıldız çizgileri çizilir).
- **Kaynaklar:**
  - **HYG yıldız kataloğu v4.0**, David Nash (astronexus), <https://github.com/astronexus/HYG-Database>
    (`hyg/CURRENT/hygdata_v40.csv.gz`; açılmış CSV'nin SHA-256'sı
    `80152c797783b53449458b675eee65656f1404225481e766f8dab21c00ad3c69`).
  - **Stellarium "modern" gök kültürü** (IAU takımyıldızlarının çizgileri), Stellarium geliştiricileri,
    <https://github.com/Stellarium/stellarium> (`skycultures/modern/index.json`, commit `ad4960210accd4e8ec2178e36db9cd570e6d5084`;
    SHA-256 `1f2f5ffd6c9e25a7d0dcfdbf1f756e2db03dd3b8ed4ec016a2839b09f6b0fe1e`). Yalnızca çizgiler (HIP numaraları) alınır; çizimler (Free Art License) alınmaz.
- **Lisans:** ikisi de **CC BY-SA 4.0** (HYG deposunun `LICENSE`'ı; Stellarium'da `description.md`: "Text and data:
  CC BY-SA 4.0"). CC BY-SA 4.0 GPL-3.0 ile tek yönlü uyumludur. Proje sahibi atıfla kullanımı onayladı (23 Ekim 2026).
- **Lyraska'daki hali:** `src/lib/starAtlas.json`, `scripts/build-star-atlas.mjs` ile üretilir: çıplak göze görünen
  8 920 yıldız (V ≤ 6,5; konum, kadir, HIP) ve 88 takımyıldızın çizgileri. Bu türetilmiş veri de **CC BY-SA 4.0**
  altındadır; ham dosyalar depoya girmez.
- **Lisans metni:** `public/lisanslar/CC-BY-SA-4.0.txt` (SPDX lisans listesindeki metin). Atıf, değişiklik notu ve
  lisans metni programın içinde de görünür: Ayarlar → Lisanslar → `UCUNCU-TARAF.txt` ("GÖMÜLÜ VERİ" bölümü).

## MilkDrop sahnesi: Butterchurn ve kullanıcının kendi görselleri

- **Ne için:** galerideki MilkDrop sahnesi kullanıcının kendi `.milk` dosyalarını (MilkDrop görselleri,
  "preset") Butterchurn ile çizer.
- **Butterchurn** 3.0.0-beta.5 (npm, sürüm tam sabit): Jordan Berg, <https://github.com/jberg/butterchurn>,
  **MIT** ("Copyright (c) 2013-2018 Jordan Berg", paketteki `LICENSE`). Çalışma zamanı bağımlılıkları:
  - `eel-wasm` 0.0.16, <https://github.com/captbaritone/eel-wasm>: **MIT** (yalnızca `package.json` lisans alanı;
    pakette ve depoda `LICENSE` dosyası yok). Bildirim dosyasına lisans ifadesi ve kaynak deposu yazılır.
  - `@assemblyscript/loader` 0.17.14, <https://github.com/AssemblyScript/assemblyscript>: **Apache-2.0** (paket
    lisans ve `NOTICE` dosyası taşımıyor; Apache-2.0 metni bildirim dosyasında başka paketler için zaten var).
  - `ecma-proposal-math-extensions` 0.0.2, <https://github.com/tc39/proposal-math-extensions>: **MIT** (yalnızca
    `package.json`; global `Math`'e `clamp` vb. ekler).
    Dördü de izin listesinde; AGPL ya da ticari kullanım yasağı yok. `npm run notices` bildirimleri üretir.
- **Güvenlik:** Butterchurn yalnızca WebAssembly yoluyla kullanılır (`onlyUseWASM: true`); pakette 8 `new Function`
  vardır, hepsi bu ayarla hiç çağrılmayan `loadJSPreset` içindedir. CSP'ye yalnızca `'wasm-unsafe-eval'` eklendi
  (`'unsafe-eval'` yok); sahne denetimi programı bu CSP ile gerçek tarayıcıda çalıştırır.
- **Hazır görsel (preset) dağıtılmaz.** Yaygın paketlerin (`butterchurn-presets`, projectM "Cream of the Crop" vb.)
  yüzlerce yazarı lisans vermemiştir; paketleyicinin MIT'i yazarların eserlerini kapsamaz. Bu yüzden
  `butterchurn-presets` projeye eklenmez (otomatik lisans denetimi paketin "MIT" alanı yüzünden onu geçirirdi).
  Kullanıcı kendi bilgisayarındaki klasörü seçer; dosyalar kopyalanmaz, saklanmaz, yalnızca klasörün yolu ayarlarda
  hatırlanır. Arayüz "Lyraska hazır görsel içermez" der.
- **`.milk` → Butterchurn çevirisi** (`src-tauri/src/milkdrop/parse.rs`): anahtar eşlemesi ve varsayılanlar
  `milkdrop-preset-utils` 0.2.1'den (Jordan Berg, <https://github.com/jberg/milkdrop-preset-utils>, **MIT**,
  "Copyright (c) 2018") uyarlanmıştır; kod Rust'ta yeniden yazıldı, paket bağımlılık olarak eklenmedi. MIT bildirimi:

  > Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
  > documentation files (the "Software"), to deal in the Software without restriction, including without
  > limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the
  > Software, and to permit persons to whom the Software is furnished to do so, subject to the following
  > conditions: The above copyright notice and this permission notice shall be included in all copies or
  > substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND.

- **Deneme presetleri:** `src-tauri/tests/data/milkdrop/lyraska-*.milk` (ve onlardan üretilen `.json`) bu proje için
  yazıldı (GPL-3.0); yalnızca testlerde ve sahne denetiminde kullanılır, programla dağıtılmaz. Ölçümün parlamayı
  gördüğünü kanıtlamak için **bilerek parlar** (saniyede dört kez tersine dönme; `lyraska-golge` HLSL gölgelendiricisi
  ekranın yarısını saniyede dört kez beyaza çakar). `milkdrop/shader.rs` testlerindeki HLSL parçaları da özgündür.

## MilkDrop gölgelendirici çeviricisi (HLSL → GLSL)

- **Ne için:** MilkDrop 2 presetlerinin HLSL gölgelendiricilerini Butterchurn'ün GLSL ES 3.00 biçimine çevirmek
  (`src-tauri/src/milkdrop/shader.rs`). Çevirici WebAssembly'dir (`src-tauri/hlsl/hlslparser.wasm`), programın
  içine gömülür ve Rust'ta `wasmi` ile kum havuzunda çalışır.
- **hlslparser**, projectM'in çatalı: <https://github.com/projectM-visualizer/projectm/tree/master/vendor/hlslparser>,
  commit `349b7cc2db312d47cef6be24c6856ced6643a385` (10 Ekim 2026). Klasörün kendi `LICENSE`'ı **MIT**, "Copyright
  (c) 2013-2014 Unknown Worlds Entertainment, Inc." (üst kaynak Thekla/hlslparser ve Unknown Worlds'ün aynı MIT
  bildirimi); metin `src-tauri/vendor/hlslparser/LICENSE`. projectM'in geri kalanı LGPL-2.1-or-later'dır; ekibin bu
  klasördeki değişiklikleri hangi lisansla geldiği belirsiz, iki durumda da GPL-3.0-only ile uyumlu (LGPL kaynağı
  zaten depoda). Lyraska'nın yaması küçük ve `LYRASKA` yorumlu (`Engine.cpp`).
- **wasi-sdk 30.0** (<https://github.com/WebAssembly/wasi-sdk>, araç: Apache-2.0 WITH LLVM-exception) yalnızca derleme
  aracıdır; `.wasm`'a giren kitaplıkları: **wasi-libc** (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR **MIT**;
  içindeki musl MIT "Copyright © 2005-2020 Rich Felker, et al.", cloudlibc BSD-2-Clause "Copyright (c) 2015-2017
  Nuxi", dlmalloc CC0) ve **libc++/libc++abi** (LLVM, Apache-2.0 WITH LLVM-exception). Metinler
  `src-tauri/hlsl/lisanslar/` altında (wasi-libc `wasi-sdk-30` etiketinden, libc++ `llvmorg-21.1.0`'dan).
- **wasmi** 2.0.0 (crates.io, <https://github.com/wasmi-labs/wasmi>): **MIT OR Apache-2.0**; bağımlılıkları
  `wasmparser` 0.228 (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT), `spin`, `libm`, `hashbrown`,
  `foldhash`, `string-interner` (MIT ya da MIT/Apache-2.0). Hepsi `deny.toml` izin listesinde; `cargo deny` denetler.
- **Hazırlık kodu** (`shader.rs`'te `prepare`/`PREAMBLE` ve Butterchurn biçimine getirme): `milkdrop-preset-utils`
  0.2.1'in `prepareShader` ve `processUnOptimizedShader` işlevlerinden (yukarıdaki MIT bildirimi) uyarlandı; Rust'ta
  yeniden yazıldı.
- Bildirimler: `npm run notices` bu üç gömülü kitaplığı (hlslparser, wasi-libc, libc++) `UCUNCU-TARAF.txt`'e "Gömülü
  C/C++ kütüphaneleri" başlığıyla ekler; metinler depodaki dosyalardan okunur.
- **AGPL ya da ticari kullanım yasağı yok.** projectM'in preset setleri **kullanılmadı ve dağıtılmaz**; çeviri oranı
  yalnızca geliştiricinin bilgisayarında ölçüldü (bkz. ROADMAP).

## Zaman germe: Bungee Basic (P6)

- **Kaynak:** `bungee-rs` ve `bungee-sys` 0.1.1 (crates.io, MPL-2.0; Eduard Müller). `bungee-sys`, Bungee v2.3.25'in C++
  kaynağını (MPL-2.0; Parabola Research) ve onun alt modüllerini içinde taşır, derlemede CMake ile derler.
- **Programa giren C++:** Bungee (MPL-2.0); Eigen başlıkları (MPL-2.0, bazı dosyalar Apache-2.0 ve BSD-3-Clause;
  MINPACK lisanslı `unsupported/` modülleri kullanılmıyor, Bungee'nin kaynağında `unsupported` geçmiyor); KISS FFT
  (BSD-3-Clause). `cxxopts` yalnızca Bungee'nin komut satırı aracında, programa girmez.
- **GPL-3.0 ile birleşme:** MPL-2.0 §3.3 (ikincil lisans) izin verir. Bungee dosyalarında "Incompatible With Secondary
  Licenses" bildirimi yok. Bungee dosyalarını değiştirirsek değişikliği MPL altında açık tutarız (bugün değişiklik yok).
- **Metinler:** `src-tauri/bungee-lisanslar/` (crate'in `vendor/` klasöründen kopya); `npm run notices` bunları
  `public/lisanslar/UCUNCU-TARAF.txt`'ye "Gömülü C/C++ kütüphaneleri" bölümüne yazar.
- **Seçim:** `docs/arastirma/p6-germe/SONUC.md`.

## Ton profilleri (Krumhansl ve Kessler, 1982)

- **Ne için:** ton tespiti (`src-tauri/src/analysis/key.rs`): her tonda 12 perdenin ne kadar "yerinde" duyulduğunu
  gösteren 24 sayılık iki profil (majör ve minör).
- **Kaynak:** C. L. Krumhansl ve E. J. Kessler, "Tracing the dynamic changes in perceived tonal organization in a
  spatial representation of musical keys", _Psychological Review_ 89 (1982). Sayılar dinleyici deneylerinin
  yayımlanmış sonuçlarıdır.
- **Lisans:** yayımlanmış ölçüm sonuçları (bilimsel olgu); bir kod, veri seti ya da model dosyası alınmadı. Lisans
  gerektirmez; kaynak burada ve kodda belirtilir.

## Essentia ton tespiti (KeyExtractor, bgate profili)

- **Ne için:** `src-tauri/src/analysis/key_bgate.rs`: Essentia'nın `KeyExtractor` zincirinin (`FrameCutter`,
  `Windowing`, `Spectrum`, `SpectralPeaks`/`PeakDetection`, `SpectralWhitening`, `HPCP`, `Key`) saf Rust aktarımı ve
  `bgate` profilinin 24 sayısı.
- **Kaynak:** Essentia, Music Technology Group (Universitat Pompeu Fabra), https://github.com/MTG/essentia, commit
  `36ec3d929402d491cbbb1120c54631e8c205b0ff` (24 Temmuz 2025; PyPI `essentia 2.1b6.dev1389` bu commit'ten). Dosyalar:
  `src/algorithms/extractor/keyextractor.{cpp,h}`, `src/algorithms/tonal/key.{cpp,h}`,
  `src/algorithms/spectral/{hpcp,spectralwhitening,spectralpeaks}.{cpp,h}`,
  `src/algorithms/standard/{peakdetection,spectrum,windowing,framecutter}.{cpp,h}`, `src/essentia/essentiamath.h`,
  `src/essentia/utils/bpfutil.h`. Profil: Á. Faraldo, S. Jordà, P. Herrera, "A multi-profile method for key estimation
  in EDM", AES Semantic Audio 2017.
- **Lisans:** **AGPL-3.0** (Essentia). C++ kodu kopyalanmadı ve bağlanmadı; mantığı Rust'a aktarıldı, yorumlarda
  dosya ve satır yazılı. AGPL-3.0 ile GPL-3.0 birleştirilebilir (GPL-3.0 §13; CLAUDE.md "AGPL serbest", 7 Kasım 2026).
  Masaüstü programda AGPL'in ağ üzerinden sunma maddesi (AGPL-3.0 §13) ek yük getirmez.
- Ölçümde kullanılan Python tekeri (`essentia 2.1b6.dev1389`) yalnızca bulut makinesinde kuruldu; depoya ve programa
  girmez.

## libKeyFinder ton tespiti

- **Ne için:** `src-tauri/src/analysis/key_keyfinder.rs`: libKeyFinder'ın `keyOfAudio` zincirinin (tek kanal, alçak
  geçiren FIR + seyreltme, Blackman pencereli FFT, 72 bantlık doğrudan tayf çekirdeği, kosinüs benzerliği) saf Rust
  aktarımı; bant frekansları, Sha'ath'ın majör/minör profilleri ve oktav ağırlıkları kaynaktan aynen alındı. Ton
  füzyonunun üçüncü ayağı; ürüne bağlı değil.
- **Kaynak:** LibKeyFinder, Ibrahim Sha'ath (2011–2015), Mixxx bakımı: https://github.com/mixxxdj/libkeyfinder, commit
  `941e517` (`2.2.8-10-g941e517`). Dosyalar: `src/{keyfinder,lowpassfilter,audiodata,spectrumanalyser,chromatransform,
  chromagram,keyclassifier,toneprofiles,windowfunctions,temporalwindowfactory,constants}.{cpp,h}`; deneme sayıları
  `tests/{lowpassfiltertest,keyfindertest}.cpp`.
- **Lisans:** **GPL-3.0-or-later** (LibKeyFinder): projenin GPL-3.0-only lisansıyla uyumlu. C++ kodu programa
  bağlanmadı; mantığı Rust'a aktarıldı. Eşdeğerlik ölçümü için kaynak ve FFTW (GPL-2.0-or-later) yalnızca bulut
  makinesinde geçici klasörde derlendi; ölçüm sürücüsü `docs/arastirma/fuzyon-olcum/keyfinder/surucu.cpp` (GPL-3.0).

## Söz modeli çalıştırıcısı ve deneme modeli

- **tract** (`tract-onnx` 0.23.9 ve bağımlılıkları, Sonos): MIT OR Apache-2.0 (crate üst verisi; `cargo deny`
  denetler). Saf Rust ONNX çalıştırıcı; ek DLL ya da ağ bağımlılığı yok. Bildirimleri `UCUNCU-TARAF.txt`'de.
- **Deneme modeli** (`src-tauri/tests/data/soz-modeli/`): projenin `uret.py` ile ürettiği 10 KB'lık özgün ONNX
  dosyası (bir yeniden şekillendirme ve bir çarpım); dışarıdan alınmadı, proje lisansıyla.
- **Asıl model** (Omnilingual ASR CTC 300M v2, Meta; sherpa-onnx int8 ONNX dönüşümü): kod ve ağırlık Apache-2.0
  (birincil kaynak: omnilingual-asr README "code and models are released under the Apache 2.0" ve sherpa-onnx sürüm
  dosyasındaki LICENSE). Model dosyası programla gelmez ve depoya girmez; kullanıcı "Söz paketi" olarak ayrı indirir,
  Lyraska değiştirmeden kopyalar (`analysis/lyrics_package.rs`). Harf listesi (`tokens.txt`, 90 KB) değiştirilmeden
  programın içinde (`src-tauri/soz-modeli/`). Atıf, değiştirilmiş eser notu (Apache-2.0 §4(b): sherpa-onnx'in ONNX'e
  çevirip int8'e nicemlemesi) ve lisans metni: `public/lisanslar/Omnilingual-ASR-Apache-2.0.txt`. Eğitim verisinin
  tam listesi doğrulanamadı (proje sahibinin kararı, RAPOR karar 3).

## Ritim modeli (Beat This small0)

- **Ne için:** vuruş ve ölçü başı (`src-tauri/src/analysis/rhythm_model.rs`, `rhythm_net.rs`).
- **Kaynak:** F. Foscarin, J. Schlüter, G. Widmer, "Beat this! Accurate beat tracking without DBN postprocessing",
  ISMIR 2024; GitHub `CPJKU/beat_this`, pip `beat-this` 1.1.0. Ağırlıklar (`small0.ckpt`, SHA-256
  `6074be2c…c7d47b`) yazarların sunucusundan (`cloud.cp.jku.at`).
- **Lisans:** kod ve ağırlıklar MIT (birincil kaynak: README "The code and the published model weights are released
  under the MIT license" ve LICENSE dosyası; lisans metni `src-tauri/ritim-modeli/LICENSE`). Eğitim setleri karışık
  (README uyarısı); ağırlığın lisansı MIT.
- **Depoya girmez:** CI ağırlıkları indirir, SHA-256'sını denetler, `src-tauri/ritim-modeli/onnx_cevir.py` ile
  ONNX'e çevirir ve çıkan dosyanın özetini denetler (`scripts/ritim-modeli.sh`). Çevirme betiği projenin kendi kodu.
- **Kurulum dosyasına girer** (`src-tauri/tauri.ritim.conf.json`, ~9,5 MB): telif ve lisans metni
  `public/lisanslar/UCUNCU-TARAF.txt`'de ("Gömülü veri"; ONNX'e çevirme değişiklik olarak yazılı).
- **Deneme modeli** (`src-tauri/tests/data/ritim-modeli/`): projenin `uret.py` ile ürettiği 3 KB'lık özgün ONNX
  dosyası (bir evrişim); dışarıdan alınmadı, proje lisansıyla.

## Kulaklık paketi (AutoEq hazır profilleri; yerel paket)

- **Ne için:** Ekolayzer → Kulaklık düzeltmesi'nde kulaklık adıyla arama (`src-tauri/src/headphone_package.rs`).
- **AutoEq kodu** (jaakkopasanen/AutoEq): MIT ("Copyright (c) 2018-2022 Jaakko Pasanen", deponun `LICENSE` dosyası,
  13 Kasım 2026'da okundu, commit `7ae0f56d`). Programa AutoEq kodu girmez; yalnızca iki küçük tablo, kaynak önceliği
  (`dbtools/update_result_indexes.py`, `ResultPath.priorities`) ve kaynak başına hedef eğri (`dbtools/db.ipynb`,
  `update_results(...)` satırları) Lyraska'nın kendi kodunda yeniden yazıldı (kaynak gösterilerek).
- **Profillerin verisi** (`results/`, 8 850 ParametricEQ.txt, 23 kaynak): ölçümlerden üretilir. README'nin saydığı
  kaynaklar: oratory1990, crinacle, Innerfidelity, Rtings, Headphone.com (eski); ayrıca Super Review, ToneDeafMonk,
  HypetheSonics vb. Depoda verinin lisansını ayrıca söyleyen bir dosya ya da cümle **yok** (kök `LICENSE` yalnızca MIT
  metni; verinin onun kapsamında olup olmadığı yazılı değil). Kaynakların kendi izinleri **doğrulanamadı**: oratory1990
  bir Reddit yorumunda (2021) verisinin AutoEq üzerinden ticari bir uygulamada kullanılmasından hoşnut olmadığını
  yazmış, AutoEq ile ilgisi olmadığını, soruların AutoEq'e sorulmasını söylemiş (resmî izin ya da yasak değil);
  crinacle ve Rtings için yazılı izin bulunamadı.
- **Sonuç:** lisansı belirsiz veri → **yerel paket** (CLAUDE.md "Yerel model paketleri", 6 Kasım 2026). Profiller
  depoya, kurulum dosyasına ve herkese açık sürüme **girmez**; test-surumu Release'ine ya da herkese açık hiçbir yere
  **asla konmaz** (`check:rules`: iş akışlarında ve `tauri*.conf.json`'da paketin adı, AutoEq ve ParametricEQ geçemez;
  depoda `kulaklik-paketi.json` ve deneme ağacı dışında ParametricEQ dosyası olamaz; `.gitignore`). Program onları
  indirmez. Sahibi kendi bilgisayarında `src-tauri/kulaklik-paketi/hazirla.ps1`'i çalıştırır (yalnızca 8 850
  ParametricEQ.txt, 4,25 MB, sabit commit, her dosyanın git özeti denetlenir; deponun tamamı o commit'te 550 MB
  sıkıştırılmış, 1,15 GB açık, ikisi de 13 Kasım 2026'da ölçüldü) ve klasörü Lyraska'da seçer; Lyraska veri klasörüne
  (`kulaklik-paketi/`) tek dosya olarak yazar. Paket yedeğe girmez (`backup/mod.rs`). Depodaki test ağacı
  (`src-tauri/tests/data/kulaklik-paketi/`) özgündür: uydurma adlar ve değerler, ölçüm değil.
- **Öncelik** (AutoEq'in kendi sırası; aynı kulaklığın birden çok ölçümü varsa "önerilen" bu): kulak üstünde
  oratory1990, crinacle (GRAS 43AG-7), Kuulokenurkka, Super Review…, en sonda Headphone.com ve crinacle EARS; kulak
  içinde oratory1990, HypetheSonics (GRAS RA0045), crinacle (711)…
- **Hedef eğriler** (AutoEq'in hazır sonuçları): kulak üstünde çoğunlukla Harman over-ear 2018 (bassız hedef + 105 Hz'te
  bas rafı, kulak üstünde 6 dB), kulak içinde "AutoEq in-ear"; B&K 5128 ölçümlerinde "LMG 5128 0.6" ve "JM-1 + Harman
  tiz süzgeci". Biçim: Equalizer APO `ParametricEQ.txt` (Preamp + en çok 10 süzgeç; LSC, PK, HSC).

## Ton paketi (madmom ton ağı; yerel paket)

- **Ne için:** şarkının tonu (`src-tauri/src/analysis/key_features.rs`, `key_net.rs`, `key_package.rs`); ölçüm
  `docs/arastirma/ton-olcum/v2/` (GiantSteps Key 73,0, programın kendi yolu 46,5).
- **Kaynak:** F. Korzeniowski, G. Widmer, "Genre-Agnostic Key Classification with Convolutional Neural Networks", ISMIR
  2018; madmom 0.16.1 (PyPI `madmom-0.16.1.tar.gz`, SHA-256 `64a86a29…d68cb2`), ağırlık dosyası
  `madmom/models/key/2018/key_cnn.pkl` (SHA-256 `c58ba553…bfc7a6`).
- **Lisans:** madmom'un kaynak kodu BSD (PKG-INFO "License: BSD", README "all source code files are published under the
  BSD license"; BSD metni kaynak paketinde yok, GitHub'daki LICENSE bu ortamdan açılamadı: doğrulanacak). Model ve veri
  dosyaları **CC BY-NC-SA 4.0** (kaynak paketindeki `madmom/models/LICENSE`; ticari olmayan, aynı lisansla paylaşım).
  Lyraska madmom'un kodunu içermez: ön işlemcilerin hesabı Rust'ta yeniden yazıldı, kaynağı modül belgesinde.
- **Yerel paket** (CLAUDE.md "Yerel model paketleri"; proje sahibinin kararı, 13 Kasım 2026: "madmom çok iyi, onu
  yapalım; zaten satış yapmayacağız"): ağırlıklar ve onlardan üretilen `ton-modeli.onnx` depoya, kurulum dosyasına ve
  herkese açık sürüme **girmez**. Kullanıcı `src-tauri/ton-modeli/hazirla.py` (Windows'ta `hazirla.ps1`) ile kendi
  bilgisayarında üretir; betik madmom'u PyPI'dan indirir, iki özeti denetler ve ağı ONNX'e çevirir (değişiklik notu ve
  lisans metni `src-tauri/ton-modeli/LICENSE`, `LICENSE-modeller.txt`; paketin yanına da yazılır). Lyraska dosyayı
  Ayarlar → Ton paketi'nden boyut ve SHA-256 denetleyerek kurar (`6fa73095…3b6bde`).
- **Deneme modeli** (`src-tauri/tests/data/ton-modeli/`): projenin `uret.py` ile ürettiği 10 KB'lık özgün ONNX dosyası
  (üç havuz, ortalama, bant → ton çarpımı, softmax); madmom'dan hiçbir şey içermez, proje lisansıyla.
- **Paket hazırlama betiğinin bağımlılıkları** (`ton-modeli/gereksinim.txt`, karmalı): numpy (BSD-3-Clause), onnx
  (Apache-2.0), protobuf (BSD-3-Clause), ml-dtypes (Apache-2.0), typing-extensions (PSF-2.0); programa girmez.

## Davul paketi (ADTOF davul ağı; yerel paket)

- **Ne için:** bas davul, trampet ve hi-hat vuruş anları ve güçleri (`src-tauri/src/analysis/drum_features.rs`,
  `drum_net.rs`, `drum_peaks.rs`, `drums.rs`, `drum_package.rs`); seçim davul karnesinde
  ([arastirma/davul-olcum/SONUC.md](arastirma/davul-olcum/SONUC.md)), eşdeğerlik
  [arastirma/davul-olcum/PAKET-SONUC.md](arastirma/davul-olcum/PAKET-SONUC.md).
- **Kaynak:** M. Zehren, M. Alunno, P. Bientinesi, "High-Quality and Reproducible Automatic Drum Transcription from
  Crowdsourced Data", Signals 4(4), 2023. GitHub `MZehren/ADTOF`, commit `b3968fb332f69b65ee07c089fc62f436503755db`
  (ağırlıklar `079d8f1`'den beri aynı): `adtof/models/Frame_RNN_adtofAll_0.index` (SHA-256 `3fe35e42…aa069f`) ve
  `.data-00000-of-00001` (SHA-256 `ff611129…a04779`).
- **Lisans:** deponun içeriği (kod ve ağırlıklar) **CC BY-NC-SA 4.0** (README ve LICENSE; `setup.py`'deki "GPLv3"
  sınıflandırıcısı LICENSE'la çelişiyor, kısıtlayıcı olan CC BY-NC-SA esas alındı). Lyraska ADTOF'un kodunu içermez:
  ağın yapısı (`onnx_cevir.py`), ön işleme ve tepe seçici madmom'un ve ADTOF'un kaynağından okunup Lyraska'nın kendi
  kodunda yeniden yazıldı (kaynakları modül belgelerinde). madmom'un kodu BSD (0.17.dev0'ın `LICENSE`'ı: "all source
  code files are published under this license", BSD 3 maddeli; telif Department of Computational Perception, JKU
  Linz); madmom'un modelleri bu işte kullanılmadı.
- **Yerel paket** (CLAUDE.md "Yerel model paketleri"; proje sahibinin kararı, 13 Kasım 2026: "ADTOF, sonra Demucs"):
  ağırlıklar ve onlardan üretilen `davul-modeli.onnx` depoya, kurulum dosyasına, CI'ya ve herkese açık sürüme
  **girmez** (`check:rules`, `scripts/lib/modelPackages.mjs`). Kullanıcı `src-tauri/davul-modeli/hazirla.py`
  (Windows'ta `hazirla.ps1`) ile kendi bilgisayarında üretir; betik iki ağırlık dosyasını ve lisansı sabit commit'ten
  indirir, özetleri denetler ve ağı ONNX'e çevirir (TensorFlow gerekmez; değişiklik notu `src-tauri/davul-modeli/LICENSE`,
  ADTOF'un lisans metni paketin yanına `LICENSE-ADTOF.txt` olarak yazılır). Lyraska dosyayı Ayarlar → Davul paketi'nden
  boyut ve SHA-256 denetleyerek kurar (`6aa77154…ba82cc87`, 1 803 570 bayt).
- **Deneme modeli** (`src-tauri/tests/data/davul-modeli/`): projenin `uret.py` ile ürettiği 2 KB'lık özgün ONNX dosyası
  (birim evrişim, iki havuz, iki birimli GRU, iki sınıf); ADTOF'tan hiçbir şey içermez, proje lisansıyla.
- **Paket hazırlama betiğinin bağımlılıkları** (`davul-modeli/gereksinim.txt`, ton paketininkiyle aynı, karmalı):
  numpy (BSD-3-Clause), onnx (Apache-2.0), protobuf (BSD-3-Clause), ml-dtypes (Apache-2.0), typing-extensions
  (PSF-2.0); programa girmez.

## Programa girmeyen araştırma dosyaları

### LAME 3.100 ölçüm yaması

- **Ne için:** Veritas araştırmasında kodlayıcının nicemlediği katsayıları ölçmek
  ([VERITAS.md](VERITAS.md), [arastirma/veritas/](arastirma/veritas/)).
- **Dosya:** `docs/arastirma/veritas/lame-3.100-veritas-dump.patch`. LAME kodu depoya girmez; yama yalnızca
  `libmp3lame/encoder.c`'nin birkaç bağlam satırını içerir. Yamalı LAME depo dışında, yalnızca ölçüm için derlenir;
  programla derlenmez, paketlenmez, dağıtılmaz.
- **Kaynak:** The LAME Project, <https://lame.sourceforge.io> (`lame-3.100.tar.gz`, sha256
  `ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e`)
- **Lisans:** GNU LGPL 2.0 ya da sonrası (`COPYING`: Library General Public License, Version 2; dosya başlıkları "or
  (at your option) any later version"). GPL-3.0 projeyle uyumlu; AGPL ya da ticari kullanım yasağı yok.

### R1 deney müziği ve algısal ölçü

- **Ne için:** Veritas R1 ölçümleri (gerçek enstrüman örnekleriyle çalınan deney müziği; algısal kalite ölçüsü).
  Programa girmez, dağıtılmaz; çalışma klasöründe kurulur ve üretilir.
- **FluidR3_GM ses bankası:** Frank Wen ve katkıda bulunanlar; Ubuntu paketi `fluid-soundfont-gm` 3.1. Lisans: MIT
  (paketin `copyright` dosyası: "I hereby release Fluid under the MIT license"). Parçalar `beste.py` ile programla
  yazılır; hiçbir hazır şarkı kullanılmaz.
- **FluidSynth:** Ubuntu paketi `fluidsynth` 2.3.4; LGPL-2.1 ya da sonrası. Yalnızca çalıştırılır.
- **Zimtohrli:** Google, PyPI `zimtohrli` 0.2.1; Apache-2.0 (kaynak dosya başlığı). Yalnızca ölçüm için.

### R2 öğrenmeli önsel araştırması

- **Ne için:** Veritas R2 ([VERITAS.md](VERITAS.md) bölüm 8): delik katsayıları için koşullu yoğunluk ve akış
  örnekleyici eğitimi. Programa girmez, dağıtılmaz; yalnızca araştırma betiklerinde (`r2_model.py`,
  `r2_degerlendir.py`) kullanılır.
- **PyTorch:** PyPI `torch` 2.14.1 (işlemci kullanımı); lisans BSD-3-Clause (`LICENSE`), paket üst verisi bileşenler
  için Apache-2.0, MIT, BSD-2-Clause ve BSL-1.0 da sayar. AGPL ya da ticari kullanım yasağı yok.
- **Eğitim müziği:** `r2_beste.py` ile programla yazılan rastgele parçalar, yine FluidR3_GM (MIT) ile çalınır. Hazır
  şarkı, MUSDB18, MoisesDB ya da telifli kayıt kullanılmadı. Eğitilen ağırlıklar depoya konmadı (kapı geçilmedi).

### Zaman germe ölçümü, P6 (13 Kasım 2026)

- **Ne için:** perdeyi bozmadan tempo eşitleme kütüphanesinin seçimi ([arastirma/p6-germe/](arastirma/p6-germe/SONUC.md)).
  Bu PR'da **hiçbiri programa bağımlılık olarak girmedi**; kaynaklar yalnızca bulutta geçici klasörde derlendi.
- **Kütüphaneler:** Signalsmith Stretch 1.4.0 ve Signalsmith Linear 0.6.6 (MIT, `LICENSE.txt`); Rust sarmalayıcısı
  `signalsmith-stretch` 0.1.3 (MIT); Rubber Band 4.0.0 (GPL-2.0-or-later ya da ticari; README ve `COPYING`); Bungee
  (`bungee-sys` 0.1.1, MPL-2.0; içindeki Eigen MPL-2.0, kissfft BSD-3-Clause); `timestretch` 0.16.0 (MIT).
- **Karar notu:** ürüne **Bungee** önerildi (ölçüm; sahibinin kör tercihiyle kesinleşir), Signalsmith Stretch ikinci aday. Bağlayan PR `Cargo.toml`'a
  `bungee-rs` ekler, `npm run notices` ile `UCUNCU-TARAF.txt`'i yeniden üretir ve crate'in içindeki C++ kodunun
  metinlerinin orada olduğunu denetler, eksikse ekler: Bungee (MPL-2.0; gömülü kaynak üst kaynağın v2.3.25'i), Eigen
  (çoğunlukla MPL-2.0; `Eigen/Core` içinde Apache-2.0 lisanslı `BFloat16.h` ve BSD lisanslı parçalar: `COPYING.APACHE`,
  `COPYING.BSD`), kissfft (BSD-3-Clause). Yeni lisans gerekmez (MPL-2.0 izin
  listesinde; Bungee dosyalarında "Incompatible With Secondary Licenses" bildirimi yok, GPL ile birleşir). Rubber Band seçilmediği
  için `deny.toml`'a `GPL-2.0-or-later` eklenmedi (sahibi 13 Kasım'da izin vermişti; gerekirse eklenir).
- **Ölçüm müziği** (depoya girmez, dağıtılmaz; bulutta indirildi, ölçüldü, silindi): Kevin MacLeod'un 9 parçası
  (incompetech.com, CC BY 4.0), Funnywico "Sunshine (feat Andres Franco)" ve gpunkz "Runaway" (ccmixter.org, CC BY 3.0).
  Liste, kaynak adresleri ve SHA-256: `arastirma/p6-germe/olcum/muzik.json`.

### Tını araştırması, S3b ve S3c (12–13 Kasım 2026)

- **Ne için:** Otomatik DJ'in tını vektörü seçimi ([arastirma/tini-olcum/](arastirma/tini-olcum/S3C-SONUC.md)).
  Bu işlerde **hiçbir model programa girmedi**; ağırlıklar ve ses yalnız bulutta indirildi, ölçüldü, silindi.
- **Modeller:** LAION-CLAP `music_audioset_epoch_15_esc_90.14.pt` (HF `lukewys/laion_clap`, CC0-1.0; dosyanın son
  commit'i 2023-04-08, SHA-256 `fae3e9c0…` doğrulandı; programa önerilen); PANNs CNN14 (Zenodo 3987831, CC-BY-4.0);
  Essentia Discogs-EffNet `discogs-effnet-bs64-1.pb` (CC BY-NC-SA 4.0; yalnız yerel paket olabilir); MERT-v1-95M (HF
  `m-a-p/MERT-v1-95M`, CC-BY-NC-4.0; yalnız yerel paket olabilir); etiket denetimi için AST (HF
  `MIT/ast-finetuned-audioset-10-10-0.4593`, BSD-3-Clause). SHA'lar `arastirma/tini-olcum/S3B-ON-KAYIT.md`'de.
- **Ölçüm verisi:** GTZAN (S3, S3b; HF `marsyas/gtzan`, ticari kayıtların araştırma kopyası; dağıtılmaz). S3c:
  JamendoMaxCaps meta verisi (HF `amaai-lab/JamendoMaxCaps`, CC-BY-SA-3.0; seçim listesi
  `arastirma/tini-olcum/s3c/jamendo-secim.jsonl` bu meta veriden türetildi) ve Jamendo'dan indirilen 710 parça
  (parça başına Creative Commons: 595 BY-NC-ND, 53 BY-NC-SA, 19 BY-SA, 17 BY-NC, 13 BY, 13 BY-ND). Ses depoya
  girmez, değiştirilmiş hâli dağıtılmaz; yalnız yerel ölçüm. Depoda yalnız meta veri, SHA-256'lar ve CLAP gömmeleri
  (sesten geri üretilemeyen 512 sayı) var.

### Kaynak ayrıştırma ölçümü (6 Kasım 2026)

- **Ne için:** `analysis/separation_eval.rs`'in (SI-SDR, BSS Eval v4) başvuru değerleri. Programa girmez, dağıtılmaz;
  yalnızca testlerdeki beklenen sayıları bağımsız hesaplamak için geçici bir Python ortamında çalıştırıldı. Kod
  kopyalanmadı; tanım makalelerden ve museval'in belgelenmiş adımlarından Rust'ta yeniden yazıldı.
- **museval:** PyPI `museval` 0.4.1 (sigsep); lisans MIT (paket üst verisi). numpy 2.5.4 ve scipy 1.18.1 (BSD-3-Clause)
  ile.

### Söz hizalama araştırması (30 Ekim 2026)

- **Ne için:** sözleri sese otomatik hizalama ([arastirma/soz-hizalama/](arastirma/soz-hizalama/README.md)). Aşağıdaki
  veri setleri programa girmez, dağıtılmaz, depoya konmaz; yalnızca geçici klasörde ölçüm için kullanıldı.
- **JamendoLyrics** (GitHub `f90/jamendolyrics`): şarkılar şarkı başına Creative Commons lisanslı, çoğu NC/ND.
- **Türk sanat müziği seti** (Dzhambazov, GitHub): deposunda lisans dosyası yok, sesler ticari kayıtlardır; yalnızca
  yerel ölçüm.
- **Piper Türkçe `dfki` sesi** (vekil seti üretmek için): ses verisi CC BY-NC-SA (ticari olmayan); yalnızca yerel
  ölçüm.
- **Model**: Omnilingual ASR CTC 300M v2 artık "Söz paketi" olarak dağıtılıyor; bkz. yukarıda "Söz modeli
  çalıştırıcısı ve deneme modeli".

### Davul karnesi (13 Kasım 2026)

- **Ne için:** kick / snare / hi-hat vuruş anı ölçümü ([arastirma/davul-olcum/](arastirma/davul-olcum/SONUC.md)).
  Aşağıdakilerin hiçbiri programa girmez, dağıtılmaz, depoya konmaz; yalnızca bulut makinesinin diskinde ölçüm için
  kullanıldı. Depoda yalnızca araçlar, parça adları ve sayılar var.
- **MDB-Drums** (GitHub `CarlSouthall/MDBDrums`): ses ve ek açıklama CC BY-NC-SA 4.0 (README); yerel ölçüm.
- **ENST-Drums** (Zenodo 21506051): CC BY-NC-ND 4.0, yalnızca araştırma amaçlı (kayıt sayfası); yerel ölçüm.
- **ADTOF** (GitHub `MZehren/ADTOF`, ağırlık `Frame_RNN_adtofAll_0`): depo içeriği CC BY-NC-SA 4.0 (README); ölçümde
  resmî kodu TensorFlow 2.18 + `tf_keras` ile çalıştı. Üründe yalnızca yerel paket ("Davul paketi", yukarıda).
- **LarsNet** (GitHub `polimi-ispl/larsnet`): ağırlıklar CC BY-NC 4.0 (README); kodda lisans dosyası yok. Yalnızca yerel.
- **HTDemucs** (PyPI `demucs`): kod MIT, `htdemucs` ağırlığının lisansı belirsiz (`BILGI-BIRIKIMI` §6); yalnızca yerel.
- **Spleeter** (PyPI `spleeter` 2.4.2): kod ve ağırlık MIT (JOSS makalesi); bu işte yalnızca ölçüldü.
- **madmom** (GitHub `CPJKU/madmom`, 0.17.dev0) ve **mir_eval** 0.8.2 (PyPI): ölçüm araçları; madmom kodu BSD, modelleri
  CC BY-NC-SA 4.0 (bu işte madmom'un modeli kullanılmadı). mir_eval MIT.
- **MUSDB18-HQ** (Zenodo 3338373): yalnızca arşivin içerik listesi okundu (sızıntı denetimi), ses indirilmedi.

### Davul füzyonu (13 Kasım 2026)

- **Ne için:** LarsNet ile ADTOF'un füzyonunun sızıntısız ölçümü ([arastirma/davul-olcum/](arastirma/davul-olcum/FUZYON-ON-KAYIT.md)).
  Yukarıdaki modellerin aynısı (ADTOF, LarsNet, HTDemucs); yeni veriler aşağıda. Hiçbiri programa girmez, dağıtılmaz,
  depoya konmaz; yalnızca bulut makinesinin diskinde ölçüm için kullanıldı, ölçümden sonra silindi.
- **Slakh2100-redux** (Zenodo 4599666, Manilow ve ark. 2019): **CC BY 4.0** (kayıt sayfası). Test ve validation
  bölümlerinin karışımları Hugging Face kopyası `DreamyWanderer/Slakh2100-FLAC-Redux-Reduced`'dan (kartı "cc-by-nc-sa-4.0"
  diyor; geçerli olan resmî kaydın lisansı), metadata ve MIDI `aashishbishow/slakh2100_midi_only_redux`'tan; ikisi resmî
  arşivle (HF `projectlosangeles/Slakh2100`, MD5 Zenodo'yla denetlenerek) bayt bayt karşılaştırıldı. Etiket eşlemesi
  ADTOF'un `instrumentsMapping.py`'si (CC BY-NC-SA 4.0, yalnızca okundu).
- **STAR Drums** (Zenodo 15690078, BSD-3-Clause): yalnızca zip'in içerik listesi okundu (sızıntı denetimi; kullanılmadı).
