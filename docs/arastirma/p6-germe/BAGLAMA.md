# P6 bağlama: zaman germeyi çalmaya bağlamak (yöntem, 6 Aralık 2026)

Bu belge kod yazılmadan önce yazıldı. Ölçüm ve seçim: [SONUC.md](SONUC.md). Bungee'nin bağımsız incelemesi ve onun
"bağlarken bilinecekler" listesi: `src-tauri/src/audio/stretch.rs` başı.

## 1. Bugün ne oluyor

Planlı geçişte gelen şarkı giriş noktasından `s` hızıyla açılır (`planned_blend.rs`). Hız, dönüştürücünün örnekleme
hızına katılır (`Converter::with_speed`): varispeed. Pencere bitince çözme aynı dönüştürücüyle sürer (`Handover`).
Yani gelen şarkı **sonuna kadar** `s` hızında, perdesi `s` oranında kaymış çalar (DJ'in hız sürgüsünü bırakması). Bir
sonraki geçiş bu hıza göre ölçeklenir (`scale_for_speed`). Fark ≤ %2'dir (`MAX_VARISPEED_DIFF`, sahibinin K1 kararı).

## 2. Yöntem

**Karar: germe varispeed'in yerine geçer, zaman eşlemesi aynen kalır.** Sabit `s` hızında germe de şarkı zamanını
gerçek zamanın `s` katı ilerletir. Bu yüzden şarkı saati, görseller, segmentler, sonraki geçişin ölçeklenmesi ve
bütün zaman tabanı testleri değişmez; değişen yalnızca perdedir (aynı kalır).

1. Zincir: çöz → aygıt hızına çevir (`Converter`, hız 1) → **ger** (`s`) → karışım ve sonrası. Germe aygıt hızında
   çalışır (SONUC §5). Çözme iş parçacığında; gerçek zamanlı geri çağrıya dokunulmaz.
2. Germe şarkı sonuna kadar sürer (varispeed gibi). Seçilmeyen yol: pencereden sonra vuruş vuruş 1'e dönen rampa
   (Bittner). Gerekçe: sonraki geçişin planı sabit hız varsayıyor; rampa, planlayıcıyı ve zaman eşlemesini değiştirir.
   Germe ±%2'de varispeed'den az bozuyor (SONUC §4.5, D1), bu yüzden şarkı boyunca germe bugünden kötü değil.
3. Akan germe (`StreamStretch`): giriş parça parça eklenir, çıktı parça parça alınır. Tek uygulama: çevrimdışı
   `stretch` da onu kullanır (her şey aynı kodla sınanır). Bungee taneciği konumun yaklaşık yarım pencere ilerisini
   ister; girişte o kadar yoksa ve giriş bitmediyse tanecik beklenir (çıktı gecikir, kayma olmaz). Bellek kuruluşta
   ayrılır; giriş tamponunun okunan başı atılır.
4. Varsayılan: **varispeed kalır**; germe ayarla seçilir. Hangisinin varsayılan olacağına sahibinin kör tercihi
   (SONUC §6, Test 2) karar verir. P7'deki çıkış efektlerinin kuralının aynısı.
5. Bit-perfect'te geçiş yok (K6), germe de yok.

## 3. Kabul (kod yazılmadan önce)

Akan germe (1. parça, bağlanmadan):

- Akan çıktı, aynı girişin tek seferde verildiği çıktıyla bit bit aynı; parça boyu sonucu değiştirmez.
- Gecikme yok: tık, beklenen yerde (< 0,6 ms; çevrimdışı testlerle aynı matris).
- Giriş bitmeden tanecik istenen girişi beklemeden üretmez: çıktı her zaman girişin gerçek değerleriyle hesaplanır.

Bağlama (2. parça):

- Germe kapalıyken (varispeed) çıktı bugünküyle bit bit aynı.
- Germe açıkken şarkı saati varispeed'le aynı (segment, konum, görsel karesi; mevcut zaman tabanı testi germeli
  geçişe genişletilir).
- Planlı geçişin M2'si (`gecis_olcum`): vuruş farkı %95 ≤ 10 ms, germeli de.
- Gelen şarkının perdesi korunur (sinüste ±%0,5), varispeed'de kayar (testin karşıtı).
- Bağımsız Opus incelemesi (gerçek zaman ve eşzamanlılık kuralı).

Sonra (3. parça, yapıldı 7 Aralık 2026): kör geçiş testine "germe ↔ varispeed" türü (SONUC §6 Test 2;
`ComparisonKind::StretchVsVarispeed`, eşik 20'de 15; 20'de ≤ 5 germe ürüne girmez; hız farkı %1'den az çift reddedilir;
bağımsız inceleme 7 Aralık: bu iki eksik onunla bulundu, ses tarafında sızıntı ya da karışan etken ölçülmedi). Ayrı ve ölçüme bağlı (4. parça):
germeyle %2'den büyük farkı hizalamak (planlayıcı ve seçici değişir; DJ'ler %86'da ≤ %5).

## 4. Sonuç (2. parça, 7 Aralık 2026)

Bağlandı: `TempoMatch` (`crossfade.rs`; `Varispeed` varsayılan, `Stretch` ayarla). `Converter::with_tempo`'da germe
dönüştürücünün çıktısında, aygıt hızında, şarkı sonuna kadar; çözme iş parçacığında. Kullanıcıya açık ayar yok
(kör testten sonra).

- Kapalıyken bit bit aynı: bütün mevcut testler değişmeden geçiyor; varispeed yolu eski koddur (`with_speed`).
- Şarkı saati aynı: oynatıcı testi (`planli_geciste_germe_zamani_varispeed_gibi_tutar_perdeyi_korur`) segmentlerin
  (ilk çıkış karesi, başlangıç karesi, hız, oran) ve uzunluğun varispeed'le aynı, pencere öncesinin bit bit aynı
  olduğunu sınar. Dönüştürücü testi: darbe hıza göre beklenen yerde (< 0,6 ms), parça boyu 1 / 4096 / 50 000 aynı çıktı.
- Perde: 660 Hz gelen şarkı germede 660 Hz'de (±1 dB), kaymış bileşen < 0,1; varispeed'de 660·1,02 Hz (testin karşıtı).
  Dönüştürücüde tonun genliği ±1 dB, gürültü −48,5 / −51,2 dB.
- M2 (`gecis_olcum --sentetik --sentetik-bpm 120,122`, elle vuruş hizalı plan, bas takası, hız 120/122): ikisi de
  bütün ölçütlerden geçti. Dikkat: raporun "vuruş farkı" bilinen vuruşları oynatıcının konum hesabıyla eşler, sesten
  ölçmez; iki yolda zaman eşlemesi aynı olduğu için aynı çıkar (0,017 ms). Sesten ölçüm için ölçüm aracına zarf
  kayması eklendi (`playbackVsDecodedEnvelope`, 20 ms kutu süzgeci, perdeden bağımsız): gelen şarkı germede
  −0,010 ms (ilinti 0,978), varispeed'de −0,0006 ms (0,999999). Dalga biçimiyle kayma germede anlamsız (ilinti 0,14):
  perde korunduğu için çalınış hızlandırılmış çözümlüye benzemez. Tık kalıntısı germede −115,8 dBFS (varispeed
  −112,1), bas en kötü pencere +2,17 dB (ikisinde aynı).
- Sınır: sentetik çift; gerçek şarkıda germe ölçümü sahibinin bilgisayarında (kör test, SONUC §6).
- Bağımsız Opus incelemesi (7 Aralık 2026): kritik bulgu yok. Önemli bulgu: gelen şarkı pencerede biterse çözme
  döngüsü dönüştürücüyü ikinci kez boşaltıyor, germede bu hataydı ve çalma duruyordu; düzeltildi, iki test. Küçük
  bulgu: Bungee konumu `i32` (384 kHz'de 1,55 saat); sınırda bozuk ses yerine hata, test. Doğrulananlar: germe
  yalnızca çözme iş parçacığında; 10 dakikalık şarkıda bellek sabit, darbeler ±0,023 ms; uzunluk 0 – 100 003 karede
  varispeed'le aynı; varispeed yolu değişmedi.

## 5. Bilinen sınırlar

- Sahibinin işlemcisinde süre ölçülmedi (bulutta katsayı 0,017).
- Bungee'de tepe +3,2 dB'e kadar artabilir: germe çıktısı taşma korumasından önce kırpılmaz (iç işleme `f64`,
  Bungee `f32`; dönüşüm germenin iki ucunda).
- Girişteki NaN ≈ 104 ms bozar; çözücü çıktısı sonlu (decode testleri), yine de girişte temizlenir.

## 6. 4. parça: germeyle %5'e kadar hizalama (ön kayıt, 7 Aralık 2026; kod ve ölçümden önce)

**Neden:** SONUC §6 Test 2 ≈ ±%4 tempo farkı ister; program en çok %2 hizalıyor (`MAX_VARISPEED_DIFF`, K1). DJ'lerin hız
değişimi %93,4'te %5'ten az (Raveform, I-100), Kim 2020'de %86,1 (I-042): %2 profesyonel ölçünün altında.

**Değişiklik:**

1. `PlanConfig` hız eşlemenin üst sınırını taşır, `TempoMatch`'ten türer: varispeed **%2 (değişmez, K1: perde)**, germe
   **%5**. `PlanConfig::default()` = `TempoMatch::default()`'un ayarı (bugün varispeed): Otomatik DJ ve oynatıcı varsayılanı
   değiştiğinde birlikte izler. Oynatıcı planı `CrossfadeControl::tempo_match()` ile yapar.
2. Kör geçiş testinin "Germeli ↔ varispeed" türü germe sınırıyla planlar: %1–5 çiftler hizalanır, karşı çizim aynı hızda
   varispeed (Test 2'nin sorusu tam budur). Öteki türler varsayılanla. Çift önerisi türe göre (incelemenin küçük bulgusu 3).
3. Otomatik DJ'in gerekçe metni sınırı sabit %2 yerine ayardan okur.

**%5'in gerekçesi:** Bungee'nin bozması (D1, 11 gerçek parça) ±%4'te 0,97–1,16 dB, ±%6'da 1,01–1,27 dB; sahibinin K1 ile
kabul ettiği varispeed ±%2'de 2,37–2,50 dB (SONUC §2). Zaman oynaması ±%8'de ≤ 0,37 ms (S3). %8'e (planlayıcının üst
sınırı) gidilmez: bütün şarkı gerilmiş çalar, %5 DJ'lerin büyük çoğunluğunu kapsar; ötesi yeni ölçümle.

**Kabul (hepsi; biri tutmazsa sınır geçen en büyük değere iner: %4, yoksa %2):**

- K1. Varispeed ayarında planlayıcı bugünküyle aynı plan verir: tempo ızgarasında (60–180 BPM, %0–8, oktavlar) eski ve
  yeni planlar alan alan eşit; bütün mevcut testler değişmeden geçer.
- K2. Germe ayarında %4 ve %5 çift hizalanır, %5 + ε `Safe`; sınır iki yönde aynı; kalan kayma yalnızca ölçüm hatası.
- K3. Oynatıcıda %5 germeli planlı geçiş (0,95 ve 1,05): şarkı saati varispeed'le aynı, perde korunur (±%0,5).
- K4. M2, sentetik (`gecis_olcum --germe`, 120 → 126 ve 120 → 114,3 BPM): vuruş farkı %95 ≤ 10 ms; zarf kayması |·| ≤ 1 ms,
  ilinti ≥ 0,9.
- K5. **Gerçek müzik** (SONUC'un 11 CC BY parçası, `olcum/muzik.py`; ses depoya girmez): ardışık 10 çift (m01 → m02 …),
  açık planla (giden 20. sn'den, 8 sn örtüşme), hız 1/1,05 · 0,96 · 1,04 · 1,05, germe ve varispeed (40 + 40 koşu). Germede
  gelen şarkının zarf kayması |·| ≤ 1 ms ve ilinti ≥ 0,9 her koşuda; gerçek tepe ≤ −1 dBTP; tık ölçüsü varispeed'den
  kötü değil (+3 dB pay). Varispeed kontrol: zarf kayması |·| ≤ 0,1 ms (ölçünün kendisi).
- K6. Bilgi (karara girmez): GTZAN gerçekçi kütüphanesinde (`gtzan_tests.rs`) hizalanan geçiş oranı %2 ↔ %5; bulutta
  germenin gerçek zaman katsayısı (sahibinin işlemcisi F1, ayrı iş).
- K7. Bağımsız Opus incelemesi (planlayıcı ve ses yolu).

**Düzeltme (7 Aralık 2026, K5 hiçbir sonuç vermeden):** ilk K5 koşusu ilk koşuda durdu: motor 0,95 hızını reddetti. 0,95 simetrik
tanımla %5,26'dır, sınırın dışında; K5'te yerine 1/1,05 (≈ 0,9524) kondu. Aynı koşu bir hatayı da gösterdi: motorun hız
denetimi (`MAX_SPEED_DEVIATION`, `|hız − 1|`, kayan nokta payı yok) tam %5'lik hızlanmayı (1,05) reddediyordu; planlayıcı
hizalar, oynatıcı planı bırakırdı. Denetim planlayıcının tanımına getirildi (`speed_in_range`: simetrik, pay 1e-9), önce
test.

## 7. 4. parça: sonuç (7 Aralık 2026) — sınır %4

Ön kaydın kuralı uygulandı: K5'in zarf ölçütü %5'te bir koşuda tutmadı, %4'te hepsi tuttu → **`MAX_STRETCH_DIFF` = 0,04**.
Test 2'nin istediği ≈ ±%4 karşılanır.

- **K1 geçti.** Tempo ızgarasında 28 908 plan (3 366'sı hizalı; `allow_varispeed` kapalı olanlar dahil) eski ve yeni kodda
  alan alan aynı; mevcut testler değişmeden geçer.
- **K2 geçti.** Germe ayarında %3, %4 ve 120 → 124,8 / 115,4 iki yönde hizalı (16 ölçü), %4 + ε (%4,01) iki yönde `Safe`;
  %1,5'te iki ayarın planı alan alan aynı (`germe_ayarinda_yuzde_dorde_kadar_hizalanir_iki_yonde_de`). Motor sınırdaki planı
  iki yönde kabul eder (`motor_planlayicinin_hiz_sinirindaki_plani_iki_yonde_kabul_eder`); §6 düzeltmesindeki hatayı
  motorun denetimini doğrudan sınayan test yakalar (`motorun_hiz_denetimi_simetrik_ve_tam_sinirda_kabul_eder`; eski
  formülle düştüğü mutasyonla gösterildi).
- **K3 geçti (%4'te).** Oynatıcı germe ayarında %2,3'lük çifti planlar, ayar varispeed'e dönünce plan düşer, geri gelince
  döner; geçiş planın yapıldığı yolu (germe / varispeed) taşır, o anki ayarı değil. Hız 1,04'te 660 Hz ton germede 660 Hz
  kalır, varispeed'de 686 Hz olur.
- **K4 geçti (%5 ve %4).** Sentetik M2: vuruş farkı %95 ≤ 0,02 ms, zarf kayması ≤ 0,23 ms, ilinti ≥ 0,975.
- **K5 (80 koşu, hepsi harmanlandı):**

  | yol / hız            | zarf kayması en çok      | ilinti en az | gerçek tepe en çok |
  | -------------------- | ------------------------ | ------------ | ------------------ |
  | germe 1/1,05         | **1,053 ms** (m03 → m04) | 0,918        | −0,996 dBTP        |
  | germe 0,96           | 0,527 ms                 | 0,940        | −0,994 dBTP        |
  | germe 1,04           | 0,494 ms                 | 0,945        | −0,979 dBTP        |
  | germe 1,05           | 0,549 ms                 | 0,939        | −0,996 dBTP        |
  | varispeed (dört hız) | ≤ 0,005 ms               | ≥ 0,999      | −0,992 dBTP        |
  - Zarf: yalnızca 1/1,05'te bir koşu 1 ms'yi geçti → sınır %4.
  - Gerçek tepe: −1 dBTP'yi en çok 0,021 dB aşan koşular germede 10, varispeed'de 8; hızsız (1,0) ürün yolu da aynı çiftte
    −0,991 dBTP veriyor. Bu germenin değil, sınırlayıcının var olan küçük aşmasıdır; ölçüt yanlış kurulmuştu (germeyi değil
    sınırlayıcıyı ölçüyor). Hata değil: sınırlayıcının belgelenmiş toleransı (`limiter.rs` baş yorumu, Denetim 3 DSP-06:
    8× ızgaranın iki noktası arasında ≤ ~0,14 dB kaçırma; geniş bantlı sinyalde çıkış −0,95 … −0,99 dBTP). 16× ızgara
    işlemciyi ikiye katlayıp en çok 0,15 dB kazandırır; bilerek yapılmadı. Açık konu kapatıldı (10 Aralık).
  - Tık (+3 dB pay): 8 sapma, hepsi açıklandı. 4'ü m01 → m02'de, sınırlayıcı karışımda iki yolda da çalışıyor (doğrusallık
    artığı −25…−62 dBFS); 3'ü mutlak olarak −108 dBFS'nin altında; 1'i m08 → m09, 1,04'te (−65,5 ↔ −118,8 dBFS): germeli tek
    başına gelenin tepesi (0,8905, kare 157 037) sınırlayıcının tavanına (0,8913) değip sınırlayıcı karışımı değil kaynağı
    bükmüş; gelenin tek başına tepesi 0,78, ikinci farkta sıçrama yok. Kanıt zinciri: WAV ile aynı (MP3 değil), eşit güçle
    aynı (bas takası değil), `StreamStretch` ile `Converter` gerçek müzikte rastgele parçalamada bit bit aynı, bütün
    çizimlerde germe girişi ve çıkışı aynı.

- **K6 (bilgi).** Hizaya uygun rastgele çiftlerde hizalanan oran: varispeed %2 → %7,2–7,7; germe %4 → %13,6–14,6; %5 olsaydı
  %16,5–17,7.
- **K7.** Bağımsız Opus incelemesi PR'dan önce (sonucu devir notunda).

**Kapsam:** Otomatik DJ ve oynatıcının varsayılanı varispeed kalır; germe ayarı kullanıcıya henüz açık değil (yalnızca
çevrimdışı ölçüm ve kör test kullanır). Ayar açılınca: üstlenilmiş geçiş, ayar sonradan değişse de planın yoluyla çalar (perde
korunur), yeni ayar sonraki geçişte geçerli olur. Otomatik DJ planlarını
`PlanConfig::default()` ile puanlar, yani germe açıkken %2–4 çiftleri "hizalanmaz" sayar (temkinli yön; germe varsayılan olursa
birlikte değişir). Kör geçiş testinin "Germeli ↔ varispeed" türü önden denetimde ve hazırlıkta germenin sınırıyla planlar:
%1–4 çiftler.

**Ön kayıttan sapmalar (§6):** madde 2'nin "çift önerisi türe göre" kısmı #365'te yapılmadı; ardından yapıldı (10 Aralık:
germe türünde öneri, sıradaki 20 şarkıdan temposu %1,1–3,9 farklı çiftler, büyük farktan; `stretchPairs`). Madde 3: Otomatik DJ'in gerekçe metni sınırı
puanlamayla aynı yerden, `PlanConfig::default()`'tan okur (kullanıcı ayarı olmadığı için "ayar" o).

**Ek ölçüm: NCS (10 Aralık 2026, sahibinin isteği; karardan sonra, kararı değiştirmez).** Popüler elektronik parçalarla aynı
K5 ölçümü (`gecis_k5.py --dosyalar`): Spektrem – Shine, Elektronomia – Sky High, Janji – Heroes Tonight (NCS sitesinden,
giriş yapmadan günde 3 indirme sınırı; ses depoya girmez). Çiftler Shine → Sky High → Heroes Tonight → Shine; dört hız, iki
yol, 24 koşu, hepsi harmanlandı.

- Germe: zarf kayması en çok 0,561 ms (Heroes Tonight → Shine, 1,05), ilinti en az 0,903 (Sky High → Heroes Tonight, 0,96);
  varispeed ≤ 0,002 ms, ≥ 0,9999. Gerçek tepe en çok −3,06 dBTP (eşitleme yüksek sesli parçaları kısıyor); sınır aşılmadı.
- Tık: bütün artıklar −110 dBFS'nin altında; germe varispeed'den bir koşuda 3,4 dB kötü (Sky High → Heroes Tonight, 1/1,05:
  −110,6 ↔ −114,0 dBFS), mutlak düzeyi duyulmaz (K5'teki üç "mutlak −108 dBFS altı" sapmasıyla aynı tür).
- %4 sınırının içinde (0,96 ve 1,04) bütün ölçütler tuttu.
- 11 Aralık: Lost Sky – Dreams eklendi, zincir Heroes Tonight → Dreams → Shine (16 koşu, hepsi harmanlandı). Germe: zarf
  kayması en çok 0,561 ms (Dreams → Shine, 1,05), ilinti en az 0,975 (Dreams → Shine, 1/1,05); varispeed ≤ 0,002 ms, ≥ 0,9999.
  Gerçek tepe en çok −5,22 dBTP, tık artıkları en çok −108,2 dBFS; germe varispeed'den en çok 2,6 dB kötü (Heroes Tonight →
  Dreams, 0,96), duyulmaz düzeyde. Bütün ölçütler tuttu. Blank ve Firefly sitenin güvenlik denetimine takıldı (dolanılmadı).
- Kalan 7 parça (Blank, Firefly, Invincible, Symbolism, My Heart, Feel Good, On & On): 12 Aralık'ta yedisi de sitenin
  güvenlik denetimine takıldı (dolanılmadı); bu bulut makinesinden NCS indirmesi şimdilik kapalı. Ek ölçüm dört parçayla
  (40 koşu) kalır; sonucu değişmez.
