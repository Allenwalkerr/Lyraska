# Davul füzyonu: sonuç (13 Kasım 2026)

Ön kayıt: [`FUZYON-ON-KAYIT.md`](FUZYON-ON-KAYIT.md) (commit `b8ef7e44d430`, ölçümden önce push edildi). Bu belge ölçümden
sonra yazıldı; setler, adaylar, ızgaralar, ölçüler ve karar kuralı değişmedi, sapmalar §7'de. Ürün koduna dokunulmadı.
Ses, kökler ve ağırlıklar depoya girmedi; ham sonuçlar [`sonuclar/fuzyon/`](sonuclar/fuzyon/) altında (parça başına
sayımlar `*/sonuc.json`, tablolar `*/tablo.md`, ayarlar `slakh_ayar/fuzyon-ayar.json` ve `ayar-tum.json`, süreler
`sure.jsonl`, `hiz-*.jsonl`).

## 1. Kısa cevap

- **LarsNet'in kick gücü, ADTOF'la birleşince küçük ama tutarlı bir kazanç veriyor; ön kayıtlı çıtayı geçmiyor.** En iyi
  füzyon F4 (HTDemucs davul kökü → ADTOF'un kick etkinliği + LarsNet kick kökünün başlangıç gücü): Slakh testinde kick
  0,965 ↔ C2 0,953 (**+0,013**, Holm sonrası anlamlı). Çıta +0,02 idi; ayrıca eşiği ayarlanmış kontrolü (C2k) yalnızca
  +0,0099 geçiyor (gereken +0,01). İkincil setlerde de aynı yön: MDB 23'te +0,016, Demucs'un görmediği 11'de +0,027.
- **Kuralın hükmü: C2 kalır** (HTDemucs davul kökü → ADTOF, yayımlanan eşikler). Hiçbir aday kural 1'i sağlamadı.
- **Önceki karnenin hükmü (kick için B2, snare ve hi-hat için C1 = F1) geçersizleşti:** sızıntısız sette F1, C2'nin
  her sınıfta gerisinde (kick −0,007, snare −0,012, hi-hat −0,028). LarsNet tek başına (B2) kick'te C2'yi geçmiyor.
- **Etiketler sağlam:** ADTOF, resmî Slakh davul kökünde (ayrıştırmasız) kick 0,959, snare 0,820, hi-hat 0,832; ön kayıtlı
  0,80 sınırının üstünde. Değerlendirme mir_eval 0.8.2'yle 5 724 ölçümde birebir aynı (0 uyuşmazlık): Slakh testinin
  4 896'sı (12 aday × 3 sınıf × 136 parça) ve MDB 23'ün 828'i (12 × 3 × 23); etiket denetimi ve ayar seti bu sayıya dahil
  değil.
- **Önerim (karar sahibinin):** "Davul paketi" ADTOF (C1, şarkı başına ~5 sn) ile başlar; "yüksek kalite" seçeneği C2
  (HTDemucs + ADTOF, ~100 sn; şimdilik ürüne bağlanamıyor: HTDemucs'un ONNX dışa aktarımı başarısız, §6). Süreler
  buluttaki TensorFlow / PyTorch süreleridir (tract ve sahibinin işlemcisinde ölçülmedi). LarsNet şimdilik eklenmez (§5).

## 2. Düzenek (özet; ayrıntı ön kayıtta)

- **Slakh2100-redux test** (birincil): 136 parça × 60 sn kesit (15 parça "seq" notası yüzünden dışlandı,
  [`sonuclar/fuzyon/slakh_test/dislanan.tsv`](sonuclar/fuzyon/slakh_test/dislanan.tsv)); kick 9 480, snare 8 659, hi-hat
  21 375 etiket. 5 parçada (Track01896, 01948, 01980, 02002, 02061) kesitte kick / snare / hi-hat etiketi yok (yalnızca
  yanlış alarm sayılır). Değerlendirme penceresi [0,5; 59,5) sn.
- **Ayar seti:** Slakh validation'ın ilk 60 uygun parçası. Bütün ayarlar yalnızca burada yapıldı, test ve MDB'ye
  değiştirilmeden taşındı.
- **Kopyaların doğrulaması:** resmî arşiv (104 322 767 708 bayt) baştan sona akıtıldı: MD5 Zenodo'nunkiyle aynı
  (`f4b71b6c45ac9b506f59788456b3f0c4`), kullanılan 1 263 dosya (test ve validation'ın mix.flac, metadata.yaml, davul
  MIDI'si) Hugging Face kopyalarıyla **bayt bayt eşit**, fark 0
  ([`sonuclar/fuzyon/slakh-resmi-denetim.json`](sonuclar/fuzyon/slakh-resmi-denetim.json)).
- **İkincil:** MDB-Drums tam karışım 23 parça ve Demucs'un görmediği 11 (ayar yine Slakh'tan).
- Ölçü: ±50 ms toplanmış F (mir_eval kuralı), %95 GA 10 000 bootstrap, C2'ye karşı eşli, Holm ailesi 9 test.
- Makine: bulut, Intel Xeon 2,10 GHz, 4 çekirdek, 15 GB, GPU yok (önceki karnenin makinesinden farklı: 2,30 GHz).

## 3. Sonuçlar

### 3.1 Slakh2100-redux test (birincil)

±50 ms toplanmış F (%95 GA); son sütunlar ±30 ms. Kesinlik / duyarlık ham dosyada.

| Aday              | Kick F (GA)             | Snare F (GA)        | Hi-hat F (GA)       | Kick / snare / hi-hat ±30 |
| ----------------- | ----------------------- | ------------------- | ------------------- | ------------------------- |
| C1 ADTOF          | 0,914 (0,873–0,948)     | 0,757 (0,689–0,822) | 0,751 (0,686–0,808) | 0,914 / 0,756 / 0,750     |
| **C2** (taban)    | 0,953 (0,923–0,976)     | 0,769 (0,698–0,838) | 0,780 (0,729–0,824) | 0,953 / 0,764 / 0,779     |
| B2                | 0,946 (0,919–0,969)     | 0,665 (0,615–0,714) | 0,763 (0,727–0,796) | 0,946 / 0,657 / 0,751     |
| F1 (B2 + C1)      | 0,946 (0,919–0,969)     | = C1                | = C1                |                           |
| F2                | 0,951 (0,920–0,975)     | = C1                | = C1                | 0,951 / – / –             |
| F3                | 0,872 (0,819–0,917)     | = C1                | = C1                | 0,872 / – / –             |
| **F4**            | **0,965** (0,938–0,987) | = C2                | = C2                | 0,965 / – / –             |
| F5                | 0,933 (0,899–0,960)     | = C1                | = C1                | 0,932 / – / –             |
| C1k (kontrol)     | 0,923 (0,886–0,953)     | 0,756 (0,684–0,826) | 0,772 (0,713–0,822) | 0,922 / 0,755 / 0,771     |
| C2k (kontrol)     | 0,955 (0,927–0,978)     | 0,792 (0,725–0,855) | 0,802 (0,755–0,843) | 0,955 / 0,786 / 0,799     |
| B3 (bilgi)        | 0,894 (0,861–0,923)     | 0,537 (0,498–0,575) | 0,667 (0,623–0,707) | 0,885 / 0,527 / 0,651     |
| ADTOF davul kökü¹ | 0,959 (0,934–0,979)     | 0,820 (0,759–0,879) | 0,832 (0,787–0,872) | 0,959 / 0,819 / 0,832     |

¹ Etiket denetimi: resmî arşivin davul kökü (`stems/Sxx.flac`), aynı kesit, yayımlanan eşikler; eşleşen çiftlerde ortanca
fark −2,9 / −3,6 / −2,2 ms. Kök kesitlerinin karışım kesitiyle hizası ilintiyle sınandı: etiketli 131 parçanın hepsinde
gecikme 0; etiketsiz 5 parçanın 4'ünde ilintinin en büyüğü aralığın ucunda (kesitte davul yok denecek kadar az, anlamsız).

**Eşli karşılaştırma, C2'ye karşı (birincil aile, Holm, α = 0,05):**

| Aday − C2 | Sınıf  | ΔF     | %95 GA            | p      | Holm     |
| --------- | ------ | ------ | ----------------- | ------ | -------- |
| C1        | kick   | −0,039 | −0,058…−0,022     | 0,0001 | anlamlı  |
| C1        | snare  | −0,012 | −0,040…+0,017     | 0,408  | anlamsız |
| C1        | hi-hat | −0,028 | −0,067…+0,006     | 0,117  | anlamsız |
| B2        | kick   | −0,007 | −0,021…+0,008     | 0,331  | anlamsız |
| F1        | kick   | −0,007 | −0,021…+0,008     | 0,331  | anlamsız |
| F2        | kick   | −0,002 | −0,014…+0,009     | 0,721  | anlamsız |
| F3        | kick   | −0,081 | −0,119…−0,049     | 0,0001 | anlamlı  |
| **F4**    | kick   | +0,013 | **+0,006…+0,021** | 0,0001 | anlamlı  |
| F5        | kick   | −0,020 | −0,031…−0,011     | 0,0001 | anlamlı  |

Kontrol koşulu (kick, kural 1c): F2 − C1k +0,028; F4 − C2k **+0,0099**; F5 − C1k +0,0096; F3 − C2k −0,083.

### 3.2 Ayarların seçtiği değerler (Slakh validation)

| Aday | Ayar                                                               | Ayar F |
| ---- | ------------------------------------------------------------------ | ------ |
| F2   | w 0,3, toplam, D 8, ℓ 0, θ 0,16 (ağırlık LarsNet'te)               | 0,942  |
| F4   | w 0,7, toplam, D 2, ℓ +1 kare, θ 0,28                              | 0,958  |
| F5   | w 0,8, toplam, D 2, ℓ 0, θ 0,18                                    | 0,927  |
| F3   | θ 0,10                                                             | 0,885  |
| C1k  | kick 0,12, snare 0,32, hi-hat 0,10 (yayımlanan 0,22 / 0,24 / 0,22) |        |
| C2k  | kick 0,18, snare 0,14, hi-hat 0,10                                 |        |

"max" kipi hiçbir füzyonda seçilmedi.

### 3.3 İkincil setler (bilgi; ayar Slakh'tan, değiştirilmeden)

| Aday   | MDB 23: kick / snare / hi-hat | Demucs'un görmediği 11: kick / snare / hi-hat |
| ------ | ----------------------------- | --------------------------------------------- |
| C1     | 0,847 / 0,708 / 0,849         | 0,744 / 0,638 / 0,730                         |
| C2     | 0,916 / 0,772 / 0,866         | 0,862 / 0,719 / 0,751                         |
| B2     | 0,897 / 0,677 / 0,671         | 0,855 / 0,659 / 0,525                         |
| F1     | 0,897 / = C1 / = C1           | 0,855 / = C1 / = C1                           |
| F2     | 0,908                         | 0,851                                         |
| F3     | 0,825                         | 0,659                                         |
| **F4** | **0,932** / = C2 / = C2       | **0,889** / = C2 / = C2                       |
| F5     | 0,834                         | 0,729                                         |
| C2k    | 0,913 / 0,784 / 0,830         | 0,858 / 0,738 / 0,717                         |
| B3     | 0,792 / 0,486 / 0,603         | 0,711 / 0,462 / 0,541                         |

- F4 − C2 kick: MDB 23'te +0,016 (GA +0,002…+0,034, ham p 0,0014), 11'de +0,027 (+0,005…+0,059, p 0,0002). F4'ün kazancı
  gerçek kayıtta da sürüyor; Slakh'ta ayarlanan değerler taşınıyor.
- **Eşik ayarı taşınmıyor:** C2k Slakh'ta snare / hi-hat'te C2'den iyi (+0,023 / +0,022), MDB'de hi-hat'te kötü
  (0,830 ↔ 0,866). Sentetik sette ayarlanan eşik gerçek kayıtta bozuyor; yayımlanan eşikler daha güvenli.
- C1 MDB'de önceki karneyle birebir aynı (0,847 / 0,708 / 0,849). C2 ±0,004 içinde (kick 0,916 ↔ 0,920): Demucs yeniden
  çalıştırıldı (torch 2.15, aynı tohum), küçük fark oradan.
- B3 (LarsNet'in doğrudan karışımda) her yerde Demucs'lu hâlinden kötü: kick'te −0,05…−0,14, snare'de çok kötü.
  LarsNet'e tam karışım verilmez.

### 3.4 Hız ve bellek (ayrı geçiş: Slakh testinin ilk 10 parçası tam uzunlukta, 2 929 sn ses, başka ağır iş yokken)

Sesin saniyesi başına duvar saati (gerçek zaman oranı) ve 4 dakikalık şarkı başına; bulut, PyTorch / TensorFlow.
Ham kayıt [`hiz-sure.jsonl`](sonuclar/fuzyon/hiz-sure.jsonl) (parça başına), [`hiz-zaman.jsonl`](sonuclar/fuzyon/hiz-zaman.jsonl)
(süreç başına, model yüklemesi dahil, tepe bellek).

| Aşama                                           | Oran   | 4 dk şarkı | İşlem süresi oranı | Tepe bellek |
| ----------------------------------------------- | ------ | ---------- | ------------------ | ----------- |
| HTDemucs `--two-stems drums` (4 iş p.)          | 0,409  | 98,1 sn    | 1,49               | 2,4 GB      |
| LarsNet, tek kök (U-Net; kick ≈ snare ≈ hi-hat) | 0,026  | 6,3 sn     | 0,09               | 6,6 GB²     |
| ADTOF (giriş + ağ + tepe seçici)                | 0,019  | 4,7 sn     | 0,056              | 2,8 GB      |
| Füzyon (başlangıç gücü + birleşim + seçici)     | 0,0054 | 1,3 sn     | 0,005              | –           |

² Bütün şarkıyı tek parça işlediği için (LarsNet'in `separate`'i); üründe pencereyle işlenir.

| Aday | Aşamalar                                  | 4 dk şarkı (bulut) | Sınır 120 sn |
| ---- | ----------------------------------------- | ------------------ | ------------ |
| C1   | ADTOF                                     | 4,7 sn             | ✔            |
| C2   | Demucs + ADTOF                            | 102,8 sn           | ✔            |
| B2   | Demucs + LarsNet × 3                      | 117,1 sn           | ✔            |
| F1   | Demucs + LarsNet kick + ADTOF             | 109,1 sn           | ✔            |
| F2   | Demucs + LarsNet kick + ADTOF + füzyon    | 110,4 sn           | ✔            |
| F3   | Demucs + LarsNet kick + ADTOF × 2         | 113,8 sn           | ✔            |
| F4   | Demucs + ADTOF + LarsNet kick + füzyon    | 110,4 sn           | ✔            |
| F5   | ADTOF + LarsNet kick (karışımda) + füzyon | 12,1 sn            | ✔            |

Katsayı 1,0 (ön kayıt §8) bir varsayımdır; Ryzen 7 7435HS'de ve tract'la ölçülmedi.

## 4. Hüküm (ön kayıt §7)

| Aday | 1a: kick ΔF ≥ +0,02 ve Holm | 1b: snare / hi-hat ≥ −0,005 | 1c: kontrolü ≥ +0,01 geçer | 1d: hız | Sonuç    |
| ---- | --------------------------- | --------------------------- | -------------------------- | ------- | -------- |
| B2   | ✘ (−0,007)                  | ✘ (−0,104 / −0,017)         | (kontrolü tanımlı değil)   | ✔       | seçilmez |
| F1   | ✘ (−0,007)                  | ✘ (−0,012 / −0,028)         | –                          | ✔       | seçilmez |
| F2   | ✘ (−0,002)                  | ✘                           | ✔ (+0,028)                 | ✔       | seçilmez |
| F3   | ✘ (−0,081)                  | ✘                           | ✘                          | ✔       | seçilmez |
| F4   | ✘ (+0,013, Holm ✔)          | ✔ (0 / 0)                   | ✘ (+0,0099)                | ✔       | seçilmez |
| F5   | ✘ (−0,020)                  | ✘                           | ✘ (+0,0096)                | ✔       | seçilmez |

- **Kural 3: C2 kalır** (hız sınırının altında: 102,8 sn).
- Kural 4 (ucuz yol notu): F5 ile C2 arasında kick −0,020 ve hi-hat −0,028: "neredeyse aynı" değil. C1 ile C2 arasında kick
  −0,039 (anlamlı); snare ve hi-hat farkı anlamsız (−0,012, −0,028).

## 5. Önerim (karar sahibinin; kural hükmünden ayrı)

1. **"Davul paketi" = ADTOF (C1)**, varsayılan. 4 dakikalık şarkı ~5 sn (bulutta, TensorFlow; tract ve sahibinin
   işlemcisinde ölçülmedi), ağırlık 5,4 MB. Sızıntısız sette kick 0,91, snare 0,76, hi-hat 0,75. Ürüne bağlandı
   (`analysis/drum_net.rs`, `a9c0a0b`). **Varsayılanın C1 olmasının nedeni hız ve uygulanabilirlik, lisans değil:** C1,
   C2 ve F4'ün üçü de yerel pakettir; lisans eleme ölçütü olarak kullanılmadı (CLAUDE.md "Lisans yüzünden kalite kısılmaz").
   C2 kick'te daha iyi ama ~20 kat yavaş ve HTDemucs bugün Rust'ta çalıştırılamıyor.
2. **"Yüksek kalite" seçeneği = C2** (HTDemucs davul kökü → ADTOF): kick'te anlamlı +0,04, gerçek kayıtta (MDB 11) her
   sınıfta C1'den iyi; şarkı başına ~100 sn (bulutta, PyTorch + TensorFlow; tract ve sahibinin işlemcisinde ölçülmedi),
   arka planda bir kez. **Şimdilik ürüne bağlanamıyor:** HTDemucs'un ONNX dışa aktarımı başarısız (§6). Kaynak ayrıştırma (ROADMAP Faz 5) zaten Demucs'u
   getirecekse davul kökü ortak olur, ek maliyet yalnızca ADTOF'un 5 sn'si.
3. **LarsNet şimdi eklenmez.** F4'ün kick kazancı üç sette de aynı yönde (+0,013 / +0,016 / +0,027) ve maliyeti küçük
   (~+8 sn), ama ön kayıtlı çıtanın altında. Slakh'ta kazancın %21,5'i eşik ayarıyla da geliyor (C2k − C2 = +0,0027;
   F4 − C2 = +0,0126). Kick zaten 0,95'te: Görsel Yönetmen için asıl açık snare (0,77) ve hi-hat (0,78).
   **İkincil bulgu (kuralı değiştirmez):** gerçek kayıtta tersine dönüyor: eşik ayarı MDB'de kick'i kötüleştiriyor
   (C2k − C2: MDB 23'te −0,0031, 11'de −0,0041), F4 kontrolünü açıkça geçiyor (F4 − C2k: MDB 23'te +0,019, 11'de +0,031).
   F4'ün kazancı eşikten değil, LarsNet'in kick gücünden geliyor görünüyor. Bu yüzden F4, ileride **ayrı bir ön kayıtla**
   (yeni, sızıntısız, gerçek kayıtlı ikinci set; gerekirse sahibinin kütüphanesinden işaretlenmiş parçalar) denenecek
   güçlü aday olarak kalır.
4. **Ayarlı eşik kullanılmaz:** Slakh'ta ayarlanan eşikler MDB'de hi-hat'i bozuyor (§3.3); yayımlanan eşikler kalır.

## 6. Ürüne bağlama planı (yapılmadı)

- **ADTOF:** önceki karnenin planı ([`SONUC.md`](SONUC.md) §5.2): `tf2onnx`, tract'ın GRU'su, `seq_len` sabit, madmom
  spektrogramının Rust aktarımı; sürüyor (ayrı oturum).
- **HTDemucs (C2 için):** `torch.onnx.export` (opset 17, `do_constant_folding=False`, eğitim parçası boyu 343 980 örnek)
  **başarısız**: "STFT does not currently support complex types" ([`sonuclar/fuzyon/onnx.json`](sonuclar/fuzyon/onnx.json)).
  Bilinen yol: STFT ve iSTFT ağın dışına (Rust, `rustfft`), içteki ağ gerçek / sanal kanallarla dışa aktarılır. Bu yol ve
  dönüşümün tract'ta çalışıp çalışmadığı (transformer katmanları) **denenmedi**; kaynak ayrıştırma işinin ortak sorunu.
- **LarsNet (F4 seçilirse):** kick U-Net'inin maske ağı ONNX'e çevrildi (STFT dışarıda; işlemler BatchNormalization,
  Concat, Constant, Conv, ConvTranspose, LeakyRelu, Pow, Relu, Sigmoid, Transpose; 39 MB) ve **tract 0.23.9'da çalıştı**:
  PyTorch'la en büyük fark 1,1·10⁻⁵, 11,9 sn'lik pencere tek iş parçacığında 0,80 sn (gerçek zamanın 0,067 katı; PyTorch
  4 iş parçacığıyla 0,026). Deneme [`fuzyon/onnx/`](fuzyon/onnx/) altında. STFT (4 096 periyodik Hann, adım 1 024) Rust'ta
  yazılır; maske genliğe uygulanır, kick'in yalnızca başlangıç gücü gerektiği için iSTFT gerekmez.
- **Önbellek ve güvenli mod:** önceki karnenin §5.3'ü aynen: yeni analiz parçası "davul" (kendi sürümü), seçenek
  değişince yalnızca bu parça yeniden hesaplanır; güvenli modda toplam nabız ≤ 1/sn, davul olayları yeni parlama kaynağı
  değil, mevcut nabzın türünü seçer; varsayılan mod sınırsız.
- **Dağıtım:** Davul paketi ve yüksek kalite eki yerel pakette (ADTOF CC BY-NC-SA 4.0, LarsNet CC BY-NC 4.0, HTDemucs
  ağırlığı belirsiz); depoya ve kurulum dosyasına girmez.

## 7. Ön kayıttan sapmalar

1. **Ses yolları** göreli yazılmıştı; ADTOF çalışma klasörünü değiştirdiği için açılamadı. Hazırlık betikleri mutlak yol
   yazacak şekilde düzeltildi (`3f094d4`), listeler yeniden yazıldı. Yöntem aynı.
2. **Disk** (oturumun yazma bütçesi doldu, akış bir kez yarıda kaldı): Demucs'un geçici `no_drums` dosyaları hemen
   silinir oldu; zarfı çıkarılan snare / hi-hat kökleri silindi (füzyon yalnızca kick kökünü kullanır); LarsNet yazmayı
   bitirdiği parçaya `.tamam` işareti koyar. Doğrulamadan sonra Slakh'ın tam karışımları silindi; etiket denetiminde kök
   kesitinin başı **kökün kendi süresinden** hesaplandı ve hizası karışım kesitiyle ilintiyle sınandı (§3.1, ¹).
3. **Kesintiler:** akış bir disk dolması, bir oturum yeniden başlaması ve sahibinin "aynı anda yalnız 2 iş" kararıyla
   (ara kayıt `93fc6c46b09a`) durdu; her seferinde kaldığı yerden sürdü. Yarım kalan tek LarsNet çıktısı (Track02029)
   silinip yeniden hesaplandı. Ölçüm çıktıları ayar ve değerlendirme başlamadan tamamlandı.
4. `_adtof_lk` (ADTOF'un LarsNet kick kökünde yayımlanan eşiklerle çıktısı) tablolarda ayrı satır olarak görünür; F3'ün
   girişidir, aday değildir.
5. **Ön kayıt dışı, bilgi:** ONNX / tract denemesi (§6) ve MDB'deki C2k ile B3 satırları.
6. Hız geçişinin makinesi önceki karneninkinden farklı (Xeon 2,10 GHz ↔ 2,30 GHz); HTDemucs burada 0,409, önceki karnede
   0,376.

## 8. Kısıtlar

- Slakh sentetiktir: Kontakt'ın sekiz davul kiti, otomatik miks, çoğunlukla nicemlenmiş MIDI. Gerçek kayıtta (MDB)
  sayılar daha düşük; Türk müziği ve sahibinin kütüphanesi ölçülmedi.
- Kesit 60 sn; parçanın tamamı ölçülmedi (hız geçişi tam parçayla).
- "Seq" dışlaması yalnızca kesitin **içinde başlayan** seq notalarına bakıyor (`fuzyon/slakh_hazirla.py`, `seq_in`);
  kesitten önce başlayıp içine taşan kalıp dışlanmıyor (o vuruşlar etiketsiz kalır, yanlış alarm gibi sayılır). Etkisi
  küçük: temiz davul kökünde ADTOF'un kesinliği kick 0,993, hi-hat 0,935.
- Kalan sızıntı riskleri: HTDemucs'un iç 800 şarkısı bilinmiyor; ADTOF'un `adtofAll` senaryosu kodda yok (Slakh'ı görmediği
  kuvvetle olası, kesin değil: kanıtın zayıf noktası, yayımlanan ağırlıkla kapalı Slakh yükleyicisinin aynı commit'te,
  `079d8f1`'de girmesi; yani ağırlığın eğitildiği andaki kodun yükleyiciyi kapatıp kapatmadığı bilinmiyor. `egmd` ve
  `tmidt-acc` senaryoları Slakh'ı doğrulamada kullanıyor, `all` ve `adtof-all` kullanmıyor; hüküm "yüksek olasılıkla
  temiz, kesin değil"); beste düzeyinde (aynı pop şarkılarının ADTOF-RGW / YT'de gerçek kaydı) ölçülmedi. MDB'de
  ADTOF'un MDB'yi görmüş olabileceği sürüyor.
- Katsayı 1,0 ile sahibinin Ryzen'ine taşınan hız bir varsayımdır; tract'ta yalnızca LarsNet'in maske ağı ölçüldü.

## 9. Silinenler ve SHA-256

Ölçümden sonra bulut makinesinin diskinden silindi: Slakh karışımları, kesitler ve davul kökleri, Demucs ve LarsNet kökleri,
MDB sesleri, ağırlıklar ve ONNX dosyaları. Özetler (ses setlerinin SHA'ları ön kayıt §3'te):

- HTDemucs ağırlığı `955717e8-8726e21a.th`: `8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4`
- ADTOF `Frame_RNN_adtofAll_0.data-00000-of-00001`: `ff611129cb4a4d30722a54251e893341a58a016a40c419ab1e3786fc77a04779`,
  `.index`: `3fe35e421c448c395984168cd3aa1f979def902df784b6766291e55bb9aa069f`
- LarsNet kick / snare / hihat: ön kayıt §9 (önceki karneyle aynı)
- LarsNet kick maske ağı ONNX (`larsnet_kick_mask.onnx`, 39 346 043 bayt): `4a9a266fd12eebb613bd01a7ddd7df83c75725f4d94c4781869a3e7a85c9b460`

## 10. Kaynaklar

Ön kaydın §9'u; ek olarak Hsu, Chang, Chen, Su, Yang, "Separate-and-Detect: Unified Drum Transcription and Stem Generation
via Latent Diffusion", ISMIR 2026, arXiv 2608.01093 (Tablo 3, ±50 ms: MDB'de LarsNet kick 0,899, hi-hat 0,410; ADTOF kick
0,851, hi-hat 0,773; aynı yön: LarsNet kick'te güçlü, hi-hat'te zayıf; baselinelerin girişi yazılmamış).
