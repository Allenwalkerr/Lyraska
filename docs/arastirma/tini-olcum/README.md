# Tını vektörü v1 ve GTZAN karnesi (S3 / F2, 1. parça)

Otomatik DJ planı ([`../../dj/SECIM-ARASTIRMASI.md`](../../dj/SECIM-ARASTIRMASI.md) S3, S-K3; [`../../dj/YOL-HARITASI-TASLAK.md`](../../dj/YOL-HARITASI-TASLAK.md)
F2) seçiminde en güçlü kaldıracın "tını / stil yakınlığı" olduğunu söylüyor, ama Lyraska'nın kendi 32 bant karelerinden
türeyen bir vektörün bunu yakalayıp yakalamadığı hiç ölçülmedi (çürütme turu, karşı kanıt 1). Bu klasör o ölçümü tutar.
**Yöntem ve kabul eşiği ölçümden önce yazıldı ve ayrı commit'le depoya girdi**; sonuç bölümü sonra eklendi, yöntem ve
eşik sonradan değiştirilmedi.

Bu 1. parça yalnızca saf hesabı (`src-tauri/src/analysis/timbre.rs`) ve karnesini içerir: vektör seçiciye bağlanmaz,
analiz önbelleğine ve veritabanına girmez (o 2. parça; ancak karne kabul çıkarsa).

## Girdi: programın kendi kareleri

`analysis/spectrogram.rs` şarkıyı saniyede 60 kare, 32 bantla saklar. Bantlar 30 Hz'den
min(16 kHz, 0,475 · örnekleme hızı)'na logaritmik aralıklı (`band_edges`; 44,1/48 kHz'te 16 kHz'e, GTZAN'ın 22 050 Hz'inde
10,47 kHz'e kadar; inceleme sonrası düzeltme, ilk sürüm hep "16 kHz" diyordu); her bant o banttaki en güçlü FFT
bileşeni (Hann, 48 kHz'e kadar 2048 örnek: 44,1 kHz'te 46 ms, 22 050 Hz'te 93 ms), 1 kHz'e göre oktav başına +3 dB eğimli,
−66…−6 dB aralığı 0…255'e eşlenmiş (`to_level`). Vektör yalnızca bu saklanan karelerden hesaplanır: şarkı yeniden
çözülmez (2. parçada önbellekteki karelerden üretilebilsin diye). Her seviye desibele geri çevrilir:
`x = seviye · 60 / 255` (dB, taban üstü).

**Sessiz kare:** 32 bandın hepsi 0. Hesaba yalnızca sessiz olmayan kareler girer. Sessiz olmayan kare sayısı 60'tan
(1 sn) azsa vektör yoktur (`None`): sessiz ya da çok kısa şarkı; seçici bu şarkıda tını terimini kullanmaz.

## Vektör v1 (107 boyut, sabit)

| Parça                  | Boyut | Tanım                                                                                                                           | Gerekçe                                                                                                                                                                                                              |
| ---------------------- | ----- | ------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Göreli bant ortalaması | 32    | Her bandın kareler üzerinden ortalaması − 32 bandın genel ortalaması (dB)                                                       | Uzun süreli spektrum biçimi ("parlak / koyu / bas ağır"): Tzanetakis–Cook'un tını dokusu özelliklerinin özü. Genel ortalama çıkarılır: mastering yüksekliği tını değildir (LUFS seçicide ayrı).                      |
| Bant sapması           | 32    | Her bandın kareler üzerinden standart sapması (dB)                                                                              | Bantta dinamik: vurmalı müzikte basta ve tizde büyük, yaylıda / pad'de küçük.                                                                                                                                        |
| Bant kepstrum sapması  | 12    | Her karenin 32 bandına dik DCT-II; katsayı 1…12'nin kareler üzerinden standart sapması                                          | MFCC'nin mantığı (log bant enerjisinin DCT'si), mel yerine Lyraska'nın log bantlarıyla. Kepstrum ortalaması göreli bant ortalamasının doğrusal dönüşümü olduğu için eklenmez (aynı bilgi iki kez sayılmasın).        |
| Spektral eğim sapması  | 1     | Her karede x'in bant numarasına en küçük kareler eğimi (dB/bant); kareler üzerinden standart sapma                              | Spektrumun kare kare "parlaklık" oynaması (vokal / zil girip çıkması). Eğim ortalaması bant ortalamasından türediği için eklenmez.                                                                                   |
| Spektral akı           | 2     | Ardışık iki sessiz olmayan kare arasında bant başına `max(0, x_t − x_{t−1})`'in ortalaması; kareler üzerinden ortalama ve sapma | Saniyede 60 karede doku hızı: perküsif / sürekli ayrımı.                                                                                                                                                             |
| Bant arası ilinti      | 28    | 32 bant ardışık dörderli 8 kaba banda ortalanır; 8 × 8 Pearson ilinti matrisinin üst üçgeni (köşegensiz)                        | Bant arası kovaryans özeti: bas ile tizin birlikte mi (tam karışım) ayrı mı (bas hattı + zil) oynadığı. İlinti, kovaryanstan farklı olarak yükseklikten bağımsızdır. Sabit (sapması 0) kaba bantta ilinti 0 sayılır. |

Toplam 32 + 32 + 12 + 1 + 2 + 28 = **107**. Özellikler:

- **Kazanç değişmezliği:** bütün bantlara aynı dB eklemek (sınıra değmeden) vektörü değiştirmez (göreli ortalama,
  sapmalar, kepstrum katsayı 1…12, eğim, akı ve ilinti sabit kaymaya duyarsız).
- **Uzunluk değişmezliği:** ortalama ve sapma kareler üzerinden; şarkıyı iki kez art arda koymak vektörü (akının tek
  sınır farkı dışında) değiştirmez.
- `f64`; `unwrap`/`panic` yok; giriş dilimi `BANDS`'in katı değilse son eksik kare atılır.

## Uzaklık

**Ana ölçü: standartlaştırılmış Öklid.** Her boyut, yalnız o değerlendirmedeki **başvuru (eğitim) kümesinin**
ortalaması ve sapmasıyla z-puanına çevrilir (sapma 0 olan boyut 0'a), sonra Öklid uzaklığı. Test şarkıları
istatistiğe girmez. İkincil olarak aynı z-puanlarında kosinüs uzaklığı da raporlanır; **kabul kararı yalnız ana
ölçüyle** verilir.

## Değerlendirme

- **Set:** GTZAN (Tzanetakis–Cook 2002; 1000 parça, 30 sn, 10 tür, 22 050 Hz mono). Ses Hugging Face
  `marsyas/gtzan` `data/genres.tar.gz` (SHA-256 `b28cc067…af057531`, ritim ölçümüyle aynı yol), yalnızca bulut
  diskinde; depoya girmez. Açılamayan parça (bilinen: `jazz.00054`) atılır ve sayısı raporlanır.
- **Sınıflandırıcı:** k-NN, çoğunluk oyu; eşitlikte eşit oylu türlerden en yakın komşusu daha yakın olan kazanır.
  (İnceleme sonrası: tam eşit uzaklıkta da belirlenimli olsun diye "kararlı sıralı listede önce gelen"; ilk kod tam
  eşitlikte son türü seçiyordu. Yalnızca B'de bir parçayı değiştirdi: GTZAN'ın birebir tekrar kayıtları; A aynı.)
  k ∈ {1, 3, 5, 7, 9, 11, 15, 21}.
- **A. Fault-filtered bölme (birincil, kabul buna göre):** Kereliuk, Sturm, Larsen 2015 ("Deep learning and music
  adversaries", IEEE Trans. Multimedia 17(11)); Sturm'un GTZAN hata kataloğuna (Sturm 2013, arXiv:1306.1461:
  tekrar kayıtlar, sanatçı tekrarı, yanlış etiket, bozulma) göre elle kurulmuş 443 eğitim / 197 doğrulama / 290 test;
  sanatçılar katlar arasında bölünmez. Listeler `coreyker/dnn-mgr` deposunun `gtzan/` klasöründen
  (`train_filtered.txt` `2b04966c…`, `valid_filtered.txt` `f8fbee7c…`, `test_filtered.txt` `09cafa6a…`; SHA-256
  baş harfleri). k, başvuru kümesi = eğitim, ölçüm = doğrulama ile seçilir (eşitlikte küçük k); son ölçüm başvuru =
  eğitim + doğrulama (standartlaştırma da onlardan), test = 290 parça.
- **B. Rastgele 10 kat (bilgi, sızıntılı):** 10 kata türce dengeli rastgele bölme (sabit tohum); her dış katta k,
  eğitim katları içinde 5 katlı iç doğrulamayla seçilir. Literatürün çoğu GTZAN sayısı bu düzendedir; sanatçı ve tekrar
  kayıt sızıntısı içerdiği için **kabul kararına girmez**, yalnızca A ile farkı (sızıntının büyüklüğü) gösterilir.
- **Güven aralığı:** test tahminlerinin (A'da 290, B'de bütün parçalar) parça üzerinden 10 000 tekrarlı bootstrap'ı,
  yüzdelik %95 aralık (sabit tohum).
- **Karışıklık:** A'nın test karışıklık matrisi ve tür başına isabet.
- **Taban (ölçüldü, aynı protokol):** yalnız göreli bant ortalaması (vektörün ilk 32 boyutu): "ortalama spektrum
  biçimi yeter mi?". v1'in tabandan iyi olmaması ek boyutların işe yaramadığını gösterir (rapor edilir, kabulü
  değiştirmez).
- **Referans (aynı protokolde ölçüldü):** librosa 0.10.2 ile 20 MFCC'nin ortalama + sapması (40 boyut,
  varsayılan ayarlar, dosyanın kendi 22 050 Hz'i), aynı k-NN ve bölmeler. Literatürdeki düzey: Tzanetakis–Cook 2002
  bütün özellik kümesiyle (tını + ritim + perde) rastgele katlamada %61 (GMM); ikincil kaynaklar yalnız MFCC'li k-NN
  için %53–60 aralığı veriyor (birincil tablolar bu oturumda okunamadı, doğrulanmadı). Fault-filtered bölmede
  sayıların rastgele bölmeden belirgin düşük olduğu bilinir (Rodríguez-Algarra ve Sturm, ISMIR 2015 LBD). Bu yüzden
  referans burada kendimiz, aynı bölmede ölçülür.

## Önceden yazılı kabul

- **Kabul:** A'nın test isabeti (nokta tahmini, ana ölçü) **≥ %60** (şans %10). Plan eşiği; sonradan değiştirilmez.
  %95 GA'nın alt sınırı %60'ın altındaysa sonuç "sınırda kabul" diye yazılır.
- **Red (öldürme yolu):** < %60 ise S3b önerilir: yerel pakette gömme modeli (MERT / MuQ / Essentia) aynı protokolle
  ölçülür; ürünün tını terimi 0 kalır. S3b de tutmazsa seçici tempo + ton + enerjiyle kalır.
- Planın ikinci ölçütü (sahibinin 100 etiketli şarkısında "aynı alt tür" komşu ≥ %70) bu parçada ölçülmez; sahibinin
  bilgisayarı ister.

## Araç

`src-tauri/examples/tini_olcum.rs`:

```
cargo run --release --example tini_olcum -- cikar <genres klasörü> <bölme klasörü> <sonuç.jsonl>
cargo run --release --example tini_olcum -- degerlendir <sonuç.jsonl> [taban]
cargo run --release --example tini_olcum -- karsilastir <a.jsonl> <tam|taban> <oklid|kosinus> <b.jsonl> <tam|taban> <oklid|kosinus>
```

`cikar` her parçayı programın kendi analiziyle (`spectrogram::analyze`) açar, kareleri `timbre::timbre_vector`'e
verir ve satır başına bir parça yazar (parça, tür, bölme, kare sayısı, vektör); dosyada olan parça atlanır (kaldığı
yerden sürer). `degerlendir` A ve B'yi, k seçimini, bootstrap'ı ve karışıklığı hesaplar; `karsilastir` iki vektörü A'nın aynı test
parçalarında eşli karşılaştırır (eşli bootstrap, McNemar). MFCC referansı
[`mfcc_cikar.py`](mfcc_cikar.py) ile aynı biçimde jsonl yazar ve aynı `degerlendir` ile ölçülür.

## Sonuç (12 Kasım 2026)

Ölçüm yukarıdaki yöntemle, yöntem commit'inden (6354bd1) sonra yapıldı. 1000 parçanın 999'u ölçüldü: `jazz.00054`
hem programda hem librosa'da açılamadı (bilinen bozuk dosya; fault-filtered eğitim kümesinde, eğitim 442 parça kaldı).
Vektör 999 parçanın hepsinde çıktı (sessiz ya da kısa parça yok). Çıkarım 999 parçada 2 dk 19 sn (tek iş parçacığı,
bulut makinesi; tam analiz dahil).

- **Ham sonuçlar:** [`gtzan-tini-v1-2026-11-12.jsonl`](gtzan-tini-v1-2026-11-12.jsonl) (parça başına vektör; taban
  onun ilk 32 boyutu), [`gtzan-mfcc-2026-11-12.jsonl`](gtzan-mfcc-2026-11-12.jsonl) (MFCC referansı). Değerlendirme
  çıktıları (k seçimi, karışıklık matrisleri, yanlış parçalar): [`degerlendirme-v1.txt`](degerlendirme-v1.txt),
  [`degerlendirme-taban.txt`](degerlendirme-taban.txt), [`degerlendirme-mfcc.txt`](degerlendirme-mfcc.txt).

| Vektör                        | Boyut | A fault-filtered, Öklid (k) | A, kosinüs (k)         | B rastgele 10 kat, Öklid | B, kosinüs        |
| ----------------------------- | ----- | --------------------------- | ---------------------- | ------------------------ | ----------------- |
| **v1 (bu iş)**                | 107   | **%48,6** (43,1–54,5) (15)  | %47,6 (41,7–53,4) (5)  | %66,1 (63,2–69,0)        | %62,9 (59,9–65,8) |
| Taban: göreli bant ortalaması | 32    | %35,2 (29,7–40,7) (7)       | %33,8 (28,3–39,3) (21) | %53,9 (50,8–57,0)        | %53,7 (50,6–56,7) |
| Referans: MFCC ort. + sapma   | 40    | %41,4 (35,9–47,2) (11)      | %45,9 (40,0–51,7) (5)  | %65,0 (62,1–67,9)        | %65,1 (62,2–68,0) |

Parantez içi %95 bootstrap GA; A'da test 290 parça, B'de 999. Şans %10.

**Eşli karşılaştırma** (inceleme sonrası eklendi; aynı 290 test parçası, `tini_olcum karsilastir`; eşli bootstrap
10 000 ve McNemar kesin testi; çıktı [`degerlendirme-esli.txt`](degerlendirme-esli.txt)). İki ayrı GA'nın örtüşmesi
eşli farkın anlamsız olduğunu göstermez; doğrusu bu:

| Karşılaştırma (A)               | Fark  | Eşli %95 GA | Yalnız ilki / yalnız ikincisi doğru | McNemar p |
| ------------------------------- | ----- | ----------- | ----------------------------------- | --------- |
| v1 Öklid − taban Öklid          | +13,4 | +7,9…+19,0  | 58 / 19                             | 1,0·10⁻⁵  |
| v1 Öklid − MFCC Öklid           | +7,2  | +1,7…+12,4  | 43 / 22                             | 0,013     |
| v1 Öklid − MFCC kosinüs (%45,9) | +2,8  | −3,1…+8,6   | 41 / 33                             | 0,42      |
| v1 kosinüs − MFCC kosinüs       | +1,7  | −3,4…+6,9   | 34 / 29                             | 0,62      |

### Karar: **red** (önceden yazılı eşik %60; v1 %48,6, GA'nın üst sınırı bile %54,5)

- **Ürünün tını terimi 0 kalır**; 2. parça (önbellek parçası, göç, seçiciye bağlama) bu vektörle **yapılmaz**.
- **S3b önerilir:** yerel pakette gömme modeli (MERT / MuQ / Essentia) aynı protokolle, aynı bölmede, aynı
  `degerlendir` ile ölçülür (araç jsonl'u boyuttan bağımsız okur). O da %60'ı tutmazsa seçici tempo + ton + enerjiyle
  kalır.
- **Eşiğin zorluğu (sahibine hatırlatılacak):** %60 planda yazılırken literatürdeki GTZAN düzeyinden alındı, o
  düzey ise sızıntılı rastgele katlamanın düzeyidir (burada da v1 ve MFCC orada %65–66). Fault-filtered bölmede
  bilinen MFCC referansı bile %41. Yani eşik bu bölmede zor; ama önceden yazıldı ve değiştirilmez. S3b'de gömme
  modelleri aynı eşikle ölçülür; eşiğin yeniden düşünülmesi gerekiyorsa bu, ölçümden **önce** sahibinin kararıdır.

### Okuma

- **Sızıntı büyük:** rastgele katlamada v1 %66,1, fault-filtered'da %48,6 (−18 puan); MFCC'de −24 puan. Rastgele
  katlamada aynı sanatçının (ve tekrar kayıtların) eğitimde olması k-NN'i şişiriyor; literatürdeki %60 dolayı GTZAN
  sayıları bu düzende. Eşik birincil bölmede tutmadı; B'nin %60 üstü kabulü değiştirmez.
- **v1 ek boyutları işe yarıyor:** tabana göre A'da +13,4 puan (eşli p ≈ 10⁻⁵), B'de +12,2. Öklid'de MFCC
  referansından +7,2 puan önde ve eşli testte anlamlı (p = 0,013); ama kosinüslü MFCC (%45,9) ile fark anlamlı değil
  (p = 0,42). Yani v1 en az MFCC düzeyinde; "MFCC'den iyi" demek uzaklık seçimine bağlı. B'de aynı düzey.
- **Tür başına (v1, A, Öklid):** klasik 0,97, metal 0,74, pop 0,70, caz 0,63, reggae 0,62, country 0,50, disco 0,34,
  rock 0,19, hiphop 0,15, blues 0,06. Blues'un 31 test parçasının 16'sı cazla, hiphop'un 27'sinin 21'i pop ya da
  reggae ile karışıyor; rock dağınık (disco 9, country 5, metal 5). Yani vektör "akustik / elektrik / yoğun gitar /
  temiz pop prodüksiyonu" gibi kaba prodüksiyon eksenlerini ayırıyor, aynı enstrümantasyonlu türleri (blues–caz,
  hiphop–pop–reggae) ayıramıyor. DJ seçimi için "alt tür yakınlığı" tam da bu ince ayrımdır.
- **Kosinüs Öklid'den iyi değil** (A'da −1,0 puan); ana ölçü seçimi sonucu değiştirmezdi.
- **Örnekleme hızı:** GTZAN 22 050 Hz olduğu için karne programın bu hızdaki bant düzenini (30 Hz – 10,47 kHz, 93 ms
  pencere) ölçtü, kullanıcı kütüphanesinin çoğunu oluşturan 44,1/48 kHz düzenini (30 Hz – 16 kHz, 46 ms) değil. MFCC de
  aynı 22 kHz sesten hesaplandığı için karşılaştırma adil ve red değişmez. S3b ve olası 2. parça için not: bant
  sınırları örnekleme hızına bağlı olduğundan, düşük hızlı şarkıların (22/32 kHz) vektörünün bantları 44,1 kHz'lik
  şarkılarınkiyle aynı frekansa düşmez; vektörler farklı hızlar arasında doğrudan karşılaştırılamaz.
- Ölçülmeyenler: planın ikinci ölçütü (sahibinin 100 etiketli şarkısında "aynı alt tür" komşu ≥ %70), farklı k-NN
  ağırlıklandırmaları ya da öğrenilmiş uzaklık (yöntemde yoktu; eşik tutmadığı için sonradan denenip "kabul"e
  çevrilmez).

## S3b (13 Kasım 2026): önceden eğitilmiş gömmeler — kabul

S3'ün reddinden sonra dört gömme modeli aynı protokolle, ön kayıtla ölçüldü (araştırma
[`S3B-ARASTIRMA.md`](S3B-ARASTIRMA.md), ön kayıt [`S3B-ON-KAYIT.md`](S3B-ON-KAYIT.md) commit `a5364c2`, sonuç
[`S3B-SONUC.md`](S3B-SONUC.md)). Fault-filtered A, Öklid: **LAION-CLAP music_audioset %86,6** (GA 82,4–90,3; CC0,
programa girebilir), Discogs-EffNet %82,1, MERT-v1-95M katman 7 %80,3, PANNs CNN14 %77,9; dördü de eşiği Holm
düzeltmesiyle geçti. Öneri: CLAP (tract'ta Python'la fark ≤ 2,8·10⁻⁷); 2. parça (önbellek + seçici) ayrı PR. Uyarı: %86,6 bir üst sınır tahmini; GTZAN'ın türleri bu modellerin eğitim etiketi (AudioSet "Music genre"), GTZAN kayıtlarının eğitim sesinde olup olmadığı bilinmiyor; ürün kalitesinin kanıtı değil. Sızıntısız ön kayıtlı ölçüm (sahibinin kütüphanesi ya da 2024 sonrası Jamendo) önerildi, yapılmadı.
