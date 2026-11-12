# Tını vektörü v1 ve GTZAN karnesi (S3 / F2, 1. parça)

Otomatik DJ planı ([`../../dj/SECIM-ARASTIRMASI.md`](../../dj/SECIM-ARASTIRMASI.md) S3, S-K3; [`../../dj/YOL-HARITASI-TASLAK.md`](../../dj/YOL-HARITASI-TASLAK.md)
F2) seçiminde en güçlü kaldıracın "tını / stil yakınlığı" olduğunu söylüyor, ama Lyraska'nın kendi 32 bant karelerinden
türeyen bir vektörün bunu yakalayıp yakalamadığı hiç ölçülmedi (çürütme turu, karşı kanıt 1). Bu klasör o ölçümü tutar.
**Yöntem ve kabul eşiği ölçümden önce yazıldı ve ayrı commit'le depoya girdi**; sonuç bölümü sonra eklendi, yöntem ve
eşik sonradan değiştirilmedi.

Bu 1. parça yalnızca saf hesabı (`src-tauri/src/analysis/timbre.rs`) ve karnesini içerir: vektör seçiciye bağlanmaz,
analiz önbelleğine ve veritabanına girmez (o 2. parça; ancak karne kabul çıkarsa).

## Girdi: programın kendi kareleri

`analysis/spectrogram.rs` şarkıyı saniyede 60 kare, 32 bantla saklar. Bantlar 30 Hz – 16 kHz logaritmik aralıklı;
her bant o banttaki en güçlü FFT bileşeni (Hann, 44,1 kHz'te 2048 örnek), 1 kHz'e göre oktav başına +3 dB eğimli,
−66…−6 dB aralığı 0…255'e eşlenmiş (`to_level`). Vektör yalnızca bu saklanan karelerden hesaplanır: şarkı yeniden
çözülmez (2. parçada önbellekteki karelerden üretilebilsin diye). Her seviye desibele geri çevrilir:
`x = seviye · 60 / 255` (dB, taban üstü).

**Sessiz kare:** 32 bandın hepsi 0. Hesaba yalnızca sessiz olmayan kareler girer. Sessiz olmayan kare sayısı 60'tan
(1 sn) azsa vektör yoktur (`None`): sessiz ya da çok kısa şarkı; seçici bu şarkıda tını terimini kullanmaz.

## Vektör v1 (107 boyut, sabit)

| Parça                 | Boyut | Tanım                                                                                                    | Gerekçe                                                                                                                   |
| --------------------- | ----- | -------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Göreli bant ortalaması | 32    | Her bandın kareler üzerinden ortalaması − 32 bandın genel ortalaması (dB)                                | Uzun süreli spektrum biçimi ("parlak / koyu / bas ağır"): Tzanetakis–Cook'un tını dokusu özelliklerinin özü. Genel ortalama çıkarılır: mastering yüksekliği tını değildir (LUFS seçicide ayrı). |
| Bant sapması          | 32    | Her bandın kareler üzerinden standart sapması (dB)                                                       | Bantta dinamik: vurmalı müzikte basta ve tizde büyük, yaylıda / pad'de küçük.                                             |
| Bant kepstrum sapması | 12    | Her karenin 32 bandına dik DCT-II; katsayı 1…12'nin kareler üzerinden standart sapması                   | MFCC'nin mantığı (log bant enerjisinin DCT'si), mel yerine Lyraska'nın log bantlarıyla. Kepstrum ortalaması göreli bant ortalamasının doğrusal dönüşümü olduğu için eklenmez (aynı bilgi iki kez sayılmasın). |
| Spektral eğim sapması | 1     | Her karede x'in bant numarasına en küçük kareler eğimi (dB/bant); kareler üzerinden standart sapma       | Spektrumun kare kare "parlaklık" oynaması (vokal / zil girip çıkması). Eğim ortalaması bant ortalamasından türediği için eklenmez. |
| Spektral akı          | 2     | Ardışık iki sessiz olmayan kare arasında bant başına `max(0, x_t − x_{t−1})`'in ortalaması; kareler üzerinden ortalama ve sapma | Saniyede 60 karede doku hızı: perküsif / sürekli ayrımı.                                                     |
| Bant arası ilinti     | 28    | 32 bant ardışık dörderli 8 kaba banda ortalanır; 8 × 8 Pearson ilinti matrisinin üst üçgeni (köşegensiz) | Bant arası kovaryans özeti: bas ile tizin birlikte mi (tam karışım) ayrı mı (bas hattı + zil) oynadığı. İlinti, kovaryanstan farklı olarak yükseklikten bağımsızdır. Sabit (sapması 0) kaba bantta ilinti 0 sayılır. |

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
- **Taban (ölçülecek, aynı protokol):** yalnız göreli bant ortalaması (vektörün ilk 32 boyutu): "ortalama spektrum
  biçimi yeter mi?". v1'in tabandan iyi olmaması ek boyutların işe yaramadığını gösterir (rapor edilir, kabulü
  değiştirmez).
- **Referans (aynı protokolde ölçülecek):** librosa 0.10.2 ile 20 MFCC'nin ortalama + sapması (40 boyut,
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
```

`cikar` her parçayı programın kendi analiziyle (`spectrogram::analyze`) açar, kareleri `timbre::timbre_vector`'e
verir ve satır başına bir parça yazar (parça, tür, bölme, kare sayısı, vektör); dosyada olan parça atlanır (kaldığı
yerden sürer). `degerlendir` A ve B'yi, k seçimini, bootstrap'ı ve karışıklığı hesaplar. MFCC referansı
[`mfcc_cikar.py`](mfcc_cikar.py) ile aynı biçimde jsonl yazar ve aynı `degerlendir` ile ölçülür.
