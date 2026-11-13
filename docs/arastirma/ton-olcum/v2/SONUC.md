# Ton v2: sonuç (12 Kasım 2026)

Ölçüm, ön kayıt commit'inden (`14175c9`, [`ON-KAYIT.md`](ON-KAYIT.md); ölçümden önce push edildi) sonra yapıldı.
Yöntem, adaylar, eşikler ve kurallar değiştirilmedi; hiçbir adayın parametresine dokunulmadı.

Tek sapma (araç hatası, yöntem değil): libKeyFinder koşucusu GS'nin ilk turunda 343 parçada ffprobe'un örnekleme hızını
`44100,` diye yazması yüzünden durdu (sayı okunamadı). Okuyucu düzeltildi (ilk sayı alınır), yalnızca hatalı satırlar
silinip aynı kodla yeniden çalıştırıldı; hesap ve ayar aynı. Sonuçta hiçbir sette açılamayan ya da atlanan parça yok.

- Ham sonuçlar ve `ton_olcum degerlendir` çıktıları: [`sonuclar/`](sonuclar/). Her jsonl'un puanı `mireval_denetim.py` ile
  mir_eval 0.8.2'ye karşı yeniden hesaplandı: 14 dosyanın hepsinde fark 0.
- Sesler: GS 604/604 ve GSMTG 1486/1486 MD5 tuttu; GTZAN arşivi SHA-256 `b28cc067…af057531` (ton karnesiyle aynı).

## Düzeltmeler (13 Kasım 2026, bağımsız inceleme sonrası)

Ayrı bir oturumun bağımsız incelemesi kritik bulgu bulmadı; A/B/C kabulü geçerli. Aşağıdaki beş belge hatası düzeltildi.
Ön kayıt ([`ON-KAYIT.md`](ON-KAYIT.md)) olduğu gibi bırakıldı: oradaki yanlışlar burada not edilir. Hiçbir hüküm değişmedi.

1. **B'nin GSMTG sonucu bağımsız değil.** Ön kayıttaki "Aşırı uyum durumu" paragrafı ve araştırma belgesinin bgate satırı
   bgate profillerinin "kurum içi Beatport setinden" çıkarıldığını, GSMTG'den bağımsız olduğunu varsaydı. Faraldo'nun
   tezi (Zenodo 1154586, `Faraldo_PhDThesis.pdf`; Şekil 6.12 başlığı "a sub-collection of the BP dataset", §5.2.1) bu
   Beatport (BP) setini 1486 parça olarak verir; güven dağılımı 1182 / 208 / 96 (tezdeki tablo), GSMTG'nin
   `annotations.txt` güven sütunuyla (2: 1182, 1: 208, 0: 96) birebir aynı. Yani **BP = GiantSteps MTG Key** ve bgate
   profilleri onun 600 parçasından çıkarılmış (bu oturumda tezden okundu). B'nin GSMTG satırı A'nınki gibi
   **"eğitim verisi, yalnız bilgi"** sayılmalı; öneri kuralının 4. koşulu B için bağımsız bir sınama değildir. Kabul GS'de
   verildiği ve B GS'ye dokunmadığı için hüküm değişmez; B'nin EDM dışı genellemesinin kanıtı GTZAN'dır (+18,4, eşli
   anlamlı). GS'nin kendisi bgate'te kullanılmadı (sızıntı yok).
2. **74,6 kıyasları farklı puanlama kuralıyla yapılmış.** Bu işin puanı mir_eval 0.8.2'nin kuralı (yalnızca yukarı beşli
   0,5). A'nın GS sonucu **iki yönlü beşliyle** puanlanınca makalenin satırı birebir çıkıyor: 74,62 / tam 67,9 / beşli 7,0
   / göreli 8,1 / paralel 4,1 / başka 12,9 (Korzeniowski–Widmer 2018 Tablo 2: 74,6 / 67,9 / 7,0 / 8,1 / 4,1 / 12,9; bu
   oturumda sonuç dosyasından yeniden hesaplandı). Demek ki makale gevşek kuralı (mir_eval'de olmayan, aşağı beşliye de
   0,5) kullanıyor ve A aslında makaledeki sonucu **aynen** veriyor (aşağıda "73,0 / 74,6" kıyası düzeltildi). Aynı
   gevşek kuralla B 69,49, C 69,04, `key.rs` 47,40. Ton karnesinin kalibrasyon hedefi 74,6 de bu gevşek kuralla
   yayımlanmış bir sayıdır: bizim (katı) kuralımızla aynı düzey ≈ 1,5 puan daha düşük bir sayıya karşılık gelir, yani
   hedef ≈ 1,5 puan fazla zordur. Kural ön kayıtta yazılı olduğu için uygulandı; A ve B yine de geçti. 59,30'un (Knees 2015) hangi kuralla verildiği makalede yazmıyor; gevşek kuralla adayların hepsi daha yüksek puan aldığından kabul her
   iki okumada da aynı.
3. **libKeyFinder sürümü:** `941e517` = `git describe` **2.2.8-10-g941e517** (`CMakeLists.txt`: `VERSION 2.2.8`); ön kayıtta
   ve araştırma belgesinde yazan "v2.2.6" yanlıştı (etiketler alfabetik sıralandığı için en son etiket yanlış okundu).
4. **"C'nin %60,4'ü Faraldo 2017 ile aynı" kanıt değil.** Sayı Faraldo 2017 Tablo 2'deki KF sütunuyla (.604) çakışıyor,
   ama Faraldo'nun hangi KeyFinder sürümünü ve ayarını kullandığı yazmıyor: bu çakışma aktarımın doğruluğunu
   **doğrulamaz**. Aktarımın doğruluğu resmî derlemeyle gösterildi (madde 5).
5. **"Dış kod çalışmıyor" yalnızca bu oturum için doğruydu.** İnceleme oturumunda resmî kodlar çalıştı ve bu işin
   aktarımlarıyla uçtan uca aynı çıktı verdi (**inceleme oturumunun sayıları**, ben ölçmedim): madmom (git `0.17.dev0`)
   ile `madmom_cnn.py` arasında olasılık farkı ≤ 1,5·10⁻⁷, 29/29 parçada aynı ton; Essentia (pip) ile 25/25 aynı ton;
   libKeyFinder (`941e517` derlemesi) ile `keyfinder_port.py` arasında 34/34 aynı ton; 25 GS parçasında üç resmî kod da
   sonuç dosyalarındaki tonları verdi. Yani A ve C'nin sayıları resmî kodun sayılarıdır.

## Sonuçlar (ham cevap; yüzde, parantez içi %95 bootstrap GA)

| Set (parça)      | Yöntem                                      |    Ağırlıklı puan    |    Tam doğru     | Camelot komşuluğu | Süre / parça ¹ |
| ---------------- | ------------------------------------------- | :------------------: | :--------------: | :---------------: | :------------: |
| **GS (604)**     | Lyraska `key.rs` (bugün)                    |   46,5 (43,2–49,8)   |       33,8       |       56,1        |    0,79 sn     |
|                  | **A. madmom AllConv**                       | **73,0 (69,7–76,2)** | 67,9 (64,2–71,7) | 82,9 (80,0–85,9)  |    0,78 sn     |
|                  | **B. Essentia bgate**                       | **68,0 (64,6–71,3)** | 61,3 (57,5–65,2) | 78,3 (75,0–81,6)  |    0,29 sn     |
|                  | **C. libKeyFinder**                         | **67,4 (64,0–70,7)** | 60,4 (56,6–64,2) | 78,0 (74,7–81,3)  |    0,56 sn     |
|                  | keşif: Essentia edmm                        |   70,1 (66,8–73,5)   |       64,9       |       77,8        |                |
|                  | keşif: Essentia edma                        |   65,0 (61,6–68,4)   |       57,6       |       72,2        |                |
| **GSMTG (1159)** | Lyraska `key.rs`                            |   43,8 (41,5–46,1)   |       30,3       |       48,3        |    0,73 sn     |
|                  | A. madmom (**eğitim verisi**, yalnız bilgi) |   82,0 (80,0–84,0)   |       78,1       |       86,4        |                |
|                  | B. Essentia bgate (**eğitim verisi** ²)     |   65,8 (63,4–68,2)   |       58,5       |       71,5        |                |
|                  | C. libKeyFinder                             |   63,2 (60,8–65,6)   |       54,7       |       71,4        |                |
| **GTZAN (837)**  | Lyraska `key.rs`                            |   50,8 (48,0–53,6)   |       37,2       |       62,4        |    0,11 sn     |
|                  | A. madmom                                   |   69,7 (66,9–72,5)   |       64,0       |       77,8        |                |
|                  | B. Essentia bgate                           |   69,2 (66,4–72,0)   |       63,0       |       76,8        |                |
|                  | C. libKeyFinder                             |   61,0 (58,1–63,8)   |       50,7       |       76,5        |                |
|                  | keşif: Essentia edmm                        |   52,0 (49,1–54,8)   |       41,9       |       64,8        |                |
|                  | keşif: Essentia edma                        |   66,1 (63,3–68,9)   |       57,7       |       72,2        |                |

¹ Tek iş parçacığı, çözme dahil, aynı bulut makinesi; A ve C numpy aktarımı (Rust'taki süreyi temsil etmez), B
Essentia'nın C++ tekeri. Ölçüm sırasında makinede başka işler de çalışıyordu: süreler kabaca karşılaştırılır.

² Düzeltme 1: bgate'in profilleri GSMTG'nin 600 parçasından çıkarıldı; bu satır yalnız bilgi.

Yayımlanmış sayılarla tutarlılık (düzeltme 2 ve 4): A, makalenin puanlama kuralıyla (iki yönlü beşli) Korzeniowski–Widmer
2018 Tablo 2'nin satırını birebir veriyor (74,62 / 67,9 / 7,0 / 8,1 / 4,1 / 12,9); bu işin katı kuralıyla 73,0. (S-KEY
yazarlarının madmom ölçümü 71,0; GTZAN'da 67,9, bizde 69,7.) C'nin tam doğrusu %60,4, Faraldo 2017 Tablo 2'deki KF'nin
.604'üyle çakışıyor, ama oradaki sürüm ve ayar bilinmediğinden bu bir doğrulama değildir. B 68,0 (gevşek kuralla 69,5;
Faraldo 2017: 72,5); fark, Korzeniowski 2017'nin "kütüphanedeki değişiklikler sonucu kötüleştirdi" notuyla uyumlu.

## Kabul (GS ≥ 59,30, önceden yazılı)

| Aday              | GS puanı | GA alt sınırı | Karar     |
| ----------------- | :------: | :-----------: | --------- |
| A. madmom         |  73,05   |     69,7      | **KABUL** |
| B. Essentia bgate |  68,00   |     64,6      | **KABUL** |
| C. libKeyFinder   |  67,38   |     64,0      | **KABUL** |

Üçünün de GA'sının alt sınırı eşiğin üstünde ("sınırda" değil). Literatürdeki 74,6 (en iyi akademik) gevşek kuralla
yayımlandı (düzeltme 2): A aynı kuralla 74,62, yani o düzeyde. Rekordbox (79,55) ve Mixed In Key (74,60) sayılarının
kuralı Knees 2015'te yazmıyor; B ve C gevşek kuralla da (69,5 / 69,0) onların altında.

## Eşli karşılaştırma (`karsilastir.py`, taban `key.rs`, Bonferroni α = 0,0167)

| Set   | Aday        | Fark (puan) | Eşli bootstrap %95 GA | Kazanan / kaybeden / eşit | Wilcoxon p |  Eşli üstünlük  |
| ----- | ----------- | :---------: | :-------------------: | :-----------------------: | :--------: | :-------------: |
| GS    | A           |   +26,56    |    +22,95 … +30,23    |      266 / 52 / 286       | 1,8·10⁻³¹  |     **var**     |
| GS    | B           |   +21,51    |    +18,06 … +24,95    |      243 / 51 / 310       | 2,1·10⁻²⁵  |     **var**     |
| GS    | C           |   +20,89    |    +17,43 … +24,40    |      219 / 49 / 336       | 2,6·10⁻²³  |     **var**     |
| GSMTG | A (bilgi)   |   +38,23    |    +35,41 … +41,16    |      669 / 100 / 390      | 4,7·10⁻⁸⁰  | (eğitim verisi) |
| GSMTG | B (bilgi ²) |   +21,99    |    +19,16 … +24,81    |      496 / 142 / 521      | 2,3·10⁻⁴⁰  | (eğitim verisi) |
| GSMTG | C           |   +19,39    |    +16,48 … +22,30    |      453 / 182 / 524      | 6,9·10⁻³³  |       var       |
| GTZAN | A           |   +18,91    |    +15,59 … +22,03    |      346 / 103 / 388      | 4,5·10⁻²⁴  |       var       |
| GTZAN | B           |   +18,40    |    +15,23 … +21,42    |      315 / 93 / 429       | 4,6·10⁻²⁵  |       var       |
| GTZAN | C           |   +10,16    |    +6,89 … +13,33     |      255 / 141 / 441      |  2,2·10⁻⁹  |       var       |
| GTZAN | keşif edmm  |    +1,16    |     −2,87 … +5,26     |      282 / 308 / 247      |    0,12    |       yok       |

Adaylar arasında (bilgi; önceden yazılı kurala girmez): GS'de A − B = +5,05 (GA +2,53 … +7,60, Wilcoxon p = 2,1·10⁻⁴);
B − C = +0,61 (GA −2,27 … +3,49, p = 0,96, fark yok); GTZAN'da A − B = +0,51 (GA −2,32 … +3,31, p = 0,86, fark yok).

## Ürüne öneri kuralının sonucu

| Koşul                             |    A     |     B     |    C     |
| --------------------------------- | :------: | :-------: | :------: |
| 1. GS kabul                       |    ✓     |     ✓     |    ✓     |
| 2. GS'de eşli üstünlük            |    ✓     |     ✓     |    ✓     |
| 3. GTZAN'da kötü değil (fark ≥ 0) | ✓ +18,9  |  ✓ +18,4  | ✓ +10,2  |
| 4. GSMTG'de fark > 0 (B, C)       | (bilgi)  | ✓ +22,0 ² | ✓ +19,4  |
| **Ürüne aday**                    | **evet** | **evet**  | **evet** |

- **Programın içindeki varsayılan:** B ve C'den GS puanı yüksek olan → **B (Essentia bgate)**, 68,00 > 67,38. (Fark
  istatistiksel olarak yok; ama GTZAN'da B açıkça önde: 69,2'ye 61,0.)
- **Yerel paket:** A − B = 5,05 ≥ 3 → **A "Ton paketi" olarak önerilir** (söz paketi gibi, yalnız sahibinin bilgisayarında).
- Keşif: edmm EDM'de B'den biraz iyi (70,1) ama GTZAN'da çöküyor (52,0; `key.rs`'ten farkı yok): EDM'e aşırı uyan profil.
  bgate'in iki alanda da tutması, Faraldo 2017'nin "kapılı" minör profilinin genellediğini gösteriyor.

## Hata yapısı (GS): minör → majör sorunu çözüldü mü

|                 | Minör etiket → majör tahmin | Majör etiket → minör tahmin | Paralel | Göreli |
| --------------- | :-------------------------: | :-------------------------: | :-----: | :----: |
| `key.rs`        |     **212 / 511 (%41)**     |           26 / 93           |   104   |   30   |
| A. madmom       |       60 / 511 (%12)        |           44 / 93           |   25    |   49   |
| B. bgate        |       115 / 511 (%23)       |           33 / 93           |   44    |   53   |
| C. libKeyFinder |       64 / 511 (%13)        |           48 / 93           |   34    |   39   |

Ton karnesinin teşhisi (asıl hata minörü majör sanmak) doğrulandı: üç aday bu hatayı %41'den %12–23'e indiriyor. Bedeli
majör parçaları biraz daha sık minör sanmak (GS'nin %85'i minör olduğundan net kazanç büyük).

## Güven kalibrasyonu (ton karnesinin kuralı, her adayın kendi güveniyle)

| Aday (güven)          | GS'de kuralın eşiği      | 5 katlı dış örnek           | Karar                   | Aynı eşik GTZAN'da                                                                                               |
| --------------------- | ------------------------ | --------------------------- | ----------------------- | ---------------------------------------------------------------------------------------------------------------- |
| A (softmax olasılığı) | t = 0,30 (kapsama %93,0) | 562 parça, 75,1 (71,8–78,2) | **eşik önerilir: 0,30** | %90,7 kapsama, 73,6 (70,8–76,4): 74,6'nın biraz altı → "EDM'de geçerli" (hedef ≈ 1,5 puan fazla zor, düzeltme 2) |
| B (Essentia strength) | t = 0,85 (kapsama %65,4) | 395 parça, 75,6 (71,8–79,3) | **eşik önerilir: 0,85** | %62,2 kapsama, 81,2 (78,2–84,0): tutuyor                                                                         |
| C (kosinüs farkı)     | yok                      | seçilen parça yok           | önerilmez               | –                                                                                                                |

- A'nın güveni iyi kalibre: en üst dilimde (0,9–1, 254 parça) tam doğru %82,7, ağırlıklı 86,2; en alt dilimlerde %27–50.
- C'nin güveni (en iyi iki tonun kosinüs farkı) çoğunlukla 0,05'in altında: ızgara bu ölçeğe uymuyor. Bu, ön kayıtta
  seçilen güven ölçüsünün yetersizliği; kural yazıldığı gibi uygulandı, sonradan değiştirilmedi.
- Seçici için anlamı: bugün Camelot uyumu %56; B ile %78, A ile %83. Ton terimi yeniden anlamlı hâle gelir (seçicinin
  ağırlığı ve güven eşiği, ürüne bağlanan işte kendi ölçümüyle belirlenir).

## Rust yolu: kanıtlanan ve kalan

|     | Kanıtlanan (bu işte)                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Kalan (sonraki PR)                                                                                                                                                                                                                                                                     |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A   | **Ağ:** `madmom_onnx.py` ağı ONNX'e çevirdi (2,67 MB, opset 18; ağırlık lisansı nedeniyle dosya depoya girmez). `ton_olcum ag` (bu işte eklenen alt komut) ağı **tract 0.23.9** ile çalıştırdı: GS'den 20 parçanın numpy spektrogramında 24 olasılığın en büyük farkı **3,0·10⁻⁷**, 20'sinde de ton aynı; ağ 120 sn'lik parçada ≈ 0,10 sn (plan kurma dahil). onnxruntime – numpy farkı 2,4·10⁻⁷. numpy aktarımı madmom'un resmî test çıktısıyla 1,4·10⁻⁷ içinde aynı. | Girişin Rust'ta yazılması (44,1 kHz mono int16, 8192 Hann, 5 kare/sn, 105 bantlık log üçgen süzgeç; `madmom_cnn.spectrogram` birebir şablon) ve aynı tonları verdiğinin GS'de gösterilmesi; "Ton paketi" kurulumu (SHA-256 denetimli ONNX, söz paketiyle aynı düzen).                  |
| B   | Resmî Essentia kodu ölçüldü.                                                                                                                                                                                                                                                                                                                                                                                                                                           | Essentia `KeyExtractor`'ın (çerçeve 4096/4096, Hann, tayf tepeleri, beyazlatma, 12 kutulu HPCP, ayar düzeltmesi, bgate profili) saf Rust aktarımı; ölçüt: bu sonuç dosyalarındaki Essentia tonlarıyla GS/GTZAN/GSMTG'de ≥ %99 aynı ton. C++'ı bağlamak `unsafe` FFI ister: kural dışı. |
| C   | Python aktarımı libKeyFinder'ın birim testleriyle aynı; algoritma küçük (FIR + FFT + 72 bant çekirdek + kosinüs).                                                                                                                                                                                                                                                                                                                                                      | Gerekirse saf Rust aktarımı (B'nin yedeği; GS'de B'den farkı yok, GTZAN'da 8 puan geride).                                                                                                                                                                                             |

**B'nin Rust aktarımı yapıldı (13 Kasım 2026):** [`BGATE-RUST.md`](BGATE-RUST.md), `analysis/key_bgate.rs`. Programın
çözme yoluyla resmî Essentia ile GS'de 604/604, GTZAN'da 836/837 aynı ton (MIREX farkı +0,00 / +0,12); Essentia'nın
çözdüğü örneklerde 1441/1441. Ürüne bağlama ayrı iş.

## Öneri

1. **Programın içine Essentia bgate'in Rust aktarımı** (AGPL-3.0; CLAUDE.md'ye göre serbest): `key.rs`'in yerine ya da
   yanında; önbellekte yalnız ton parçasının sürümü (`cache::VERSIONS`) artar, kütüphanede yalnız ton yeniden hesaplanır
   (bugün kroma çözme geçişinde `ChromaAnalyzer` ile toplanıyor; HPCP de büyük olasılıkla aynı geçişte hesaplanır, yani
   ton parçası değişince şarkılar yeniden çözülür: bu, o PR'da ölçülüp yazılır).
   Beklenen: GS 46,5 → 68, GTZAN 50,8 → 69, Camelot uyumu %56 → %78. Lisansı temiz yol bu olur.
2. **"Ton paketi" (yerel, madmom AllConv):** kuruluysa programın içindekinin yerine kullanılır. GS'de bgate'ten 5 puan
   iyi (eşli anlamlı), GTZAN'da aynı; güveni iyi kalibre (eşik 0,30). Ağ tract'ta kanıtlandı; kalan Rust'ta spektrogram.
   Ağırlık CC BY-NC-SA 4.0: depoya, kuruluma, herkese açık sürüme girmez.
3. **Sıra (sahibinin kararı):** önerim önce 2 (Ton paketi; en riskli parçası kanıtlandı, kazanç en büyük, sahibi
   programın tek kullanıcısı), sonra 1 (paketsiz yol). Lisans kuralına göre paketsiz yol bugün de var (`key.rs`), yalnızca
   zayıf; 1 bitince paketsiz yol da kabul düzeyine çıkar.
4. Seçici: ton ağırlığı, yeni ton tespiti ürüne girince kendi ölçümüyle yeniden belirlenir (bugünkü 0,12 ve 0,35 eşiği
   `key.rs`'e göreydi).

Ölçülmeyenler: sahibinin kütüphanesi (Türkçe / makam), bölüm bölüm ton, A + B birleşimi (ensemble), bgate'in
`useMajMin` seçeneği (KeyExtractor'da yok; varsayılan dışı olduğu için ölçülmedi).
