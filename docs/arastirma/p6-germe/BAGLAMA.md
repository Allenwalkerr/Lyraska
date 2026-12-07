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
