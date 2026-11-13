# S3b sonucu: önceden eğitilmiş ses gömmeleri, fault-filtered GTZAN (13 Kasım 2026)

Yöntem, adaylar ve karar kuralı ölçümden önce yazıldı: [`S3B-ON-KAYIT.md`](S3B-ON-KAYIT.md), commit **`a5364c2`**
(GTZAN'dan tek gömme çıkarılmadan; boru hatları yalnız sentetik sesle denendi). Araştırma:
[`S3B-ARASTIRMA.md`](S3B-ARASTIRMA.md). Ölçüm bu commit'ten sonra, aynı `tini_olcum degerlendir` ile yapıldı; eşik
(%60), bölme ve protokol değişmedi.

## Ölçüm

- **Set:** GTZAN, HF `marsyas/gtzan` `genres.tar.gz` (SHA-256 `b28cc067…af057531`, doğrulandı); fault-filtered
  listeler (`2b04966c…`, `f8fbee7c…`, `09cafa6a…`, doğrulandı). 1000 parçanın 999'u: `jazz.00054` dört adayda da
  açılamadı (S3'teki gibi; eğitim 442). Her adayda 999 parçanın hepsinin gömmesi çıktı.
- **Ortam:** bulut, Intel Xeon 2,1 GHz, 4 çekirdek, GPU yok; torch 2.15 (CPU), transformers 5.22, librosa 0.11,
  panns_inference 0.1.1, laion_clap 1.1.7, essentia-tensorflow 2.1b6.dev1389.
- **Ham sonuçlar:** [`gtzan-clap-2026-11-13.jsonl.gz`](gtzan-clap-2026-11-13.jsonl.gz),
  [`gtzan-panns-2026-11-13.jsonl.gz`](gtzan-panns-2026-11-13.jsonl.gz) (vektörler 4 anlamlı basamağa yuvarlandı;
  yuvarlanmış dosyada A ve B'nin bütün sayıları yuvarlanmamışınkiyle aynı çıktı, dört adayda da denendi; açmak için
  `gunzip -k`). Discogs-EffNet ve MERT vektörleri depoya konmadı (3,3 + 2,0 MB sıkıştırılmış; yerel paket, ürün
  önerisi değil): [`gomme_cikar.py`](gomme_cikar.py) ve ön kayıttaki ağırlık SHA'larıyla yeniden üretilir; değerlendirme
  çıktıları (yanlış tahmin edilen her test parçası dahil) depoda.
- **Değerlendirme çıktıları:** [`degerlendirme-clap.txt`](degerlendirme-clap.txt),
  [`degerlendirme-panns.txt`](degerlendirme-panns.txt), [`degerlendirme-effnet.txt`](degerlendirme-effnet.txt),
  [`degerlendirme-mert-katman-07.txt`](degerlendirme-mert-katman-07.txt), MERT katman seçimi
  [`mert-katman-secimi.txt`](mert-katman-secimi.txt), eşli testler
  [`degerlendirme-s3b-esli.txt`](degerlendirme-s3b-esli.txt), lineer sonda [`sonda-s3b.txt`](sonda-s3b.txt), hız
  [`hiz-s3b.txt`](hiz-s3b.txt).

### MERT katman seçimi (yalnız doğrulama; test görülmeden)

`tini_olcum dogrula` 13 katmanın doğrulama isabetini verdi (başvuru = eğitim, Öklid): katman 0…12 sırasıyla en iyi
%46,7 · 52,8 · 55,8 · 60,9 · 70,1 · 69,5 · 70,1 · **74,1** · 70,6 · 70,6 · 64,0 · 62,4 · 55,8 → **katman 7** seçildi;
yalnız o `degerlendir`'e girdi, diğer 12 katmanın test sayısı hesaplanmadı.

## Sonuç tablosu (A = fault-filtered, test 290 parça; karar sütunu: Öklid)

| Aday                             | Lisans sınıfı | Boyut | **A Öklid (k)**            | A kosinüs (k)          | B rastgele 10 kat (Öklid) | Lineer sonda (bilgi) | Kabul                |
| -------------------------------- | ------------- | ----- | -------------------------- | ---------------------- | ------------------------- | -------------------- | -------------------- |
| **P2 LAION-CLAP music_audioset** | programda     | 512   | **%86,6** (82,4–90,3) (9)  | %86,9 (83,1–90,7) (9)  | %90,3 (88,5–92,1)         | %86,2                | **kabul, dayanıklı** |
| Y1 Essentia Discogs-EffNet       | yerel paket   | 1280  | **%82,1** (77,6–86,2) (5)  | %82,4 (77,9–86,6) (11) | %88,3 (86,3–90,3)         | %87,6                | kabul, dayanıklı     |
| Y2 MERT-v1-95M, katman 7         | yerel paket   | 768   | **%80,3** (75,9–84,8) (21) | %70,0 (64,8–75,2) (7)  | %85,7 (83,5–87,8)         | %78,6                | kabul, dayanıklı     |
| P1 PANNs CNN14                   | programda     | 2048  | **%77,9** (73,1–82,4) (7)  | %80,3 (75,5–84,8) (9)  | %82,3 (79,9–84,6)         | %83,4                | kabul, dayanıklı     |
| _S3 v1 (kendi vektörümüz)_       | programda     | 107   | _%48,6 (43,1–54,5) (15)_   | _%47,6_                | _%66,1_                   | –                    | _red (S3)_           |
| _MFCC referansı_                 | –             | 40    | _%41,4_                    | _%45,9_                | _%65,0_                   | –                    | –                    |

Parantez içi %95 bootstrap GA (10 000 tekrar). Şans %10. "Dayanıklı": ön kayıttaki Holm testi (aşağıda) geçti.

### Önceden yazılı karar kuralının uygulanması

1. **Kabul (nokta tahmini ≥ %60):** dört aday da geçti; dördünün de GA alt sınırı %60'ın üstünde (en düşüğü PANNs
   %73,1), yani "sınırda kabul" yok.
2. **Holm düzeltmeli "eşiğin üstünde" testi** (tek yönlü kesin binom, H₀: isabet ≤ 0,60, n = 290, 4 aday): CLAP 251/290
   p = 3,0·10⁻²³ (eşik 0,0125), EffNet 238 p = 5,0·10⁻¹⁶ (0,0167), MERT 233 p = 1,0·10⁻¹³ (0,025), PANNs 226
   p = 7,1·10⁻¹¹ (0,05): **dördü de çoklu denemeye dayanıklı kabul**.
3. **v1'e karşı eşli test** (aynı 290 parça, McNemar kesin, Holm 4): CLAP +37,9 puan (eşli GA +31,7…+44,1; 118/8;
   p = 3,2·10⁻²⁶), EffNet +33,4 (+26,9…+39,7; p = 6,6·10⁻²⁰), MERT +31,7 (+25,5…+37,9; p = 6,9·10⁻²⁰), PANNs +29,3
   (+23,1…+35,5; p = 2,7·10⁻¹⁷): hepsi anlamlı.
4. **Ürün önerisi, 1. adım:** programa girebilenlerden (P1, P2) nokta tahmini en yüksek olan **CLAP (%86,6)**. Bilgi:
   CLAP − PANNs = +8,6 puan (eşli GA +4,1…+13,1; McNemar p = 3,5·10⁻⁴).
5. **2. adım (yerel paket, ancak CLAP'ten anlamlı iyiyse):** EffNet − CLAP = −4,5 (eşli GA −9,3…+0,3; p = 0,098);
   MERT − CLAP = −6,2 (−10,3…−2,1; p = 0,0064, Holm 2'de anlamlı **kötü**). İkisi de CLAP'ten iyi değil →
   **yerel paket önerilmez.**

**Karar: S3b kabul. Önerilen tını vektörü LAION-CLAP music_audioset (CC0, programın içine girebilir).**

> **Okurken:** %86,6 bir **üst sınır tahmini**dir. GTZAN'ın 10 türü bu modellerin eğitim etiketleri arasında
> (AudioSet "Music genre"; aşağıda "Sızıntı") ve GTZAN kayıtlarının eğitim sesinde olup olmadığı bilinmiyor. Bu sonuç
> "gömme türü ayırıyor" der; **ürün kalitesinin (DJ setinde tını yakınlığı) kanıtı değildir**. O kanıt sızıntıdan
> arınmış, ön kayıtlı ölçümden gelecek (aşağıda "Sızıntısız ölçüm önerisi").

Sahibinin 12 Kasım kararı ("lisans yüzünden kalite kısılmaz"; ana oturumun ilettiği "lisans eleme ölçütü değil"
notu bu oturuma ön kayıttan sonra ulaştı): ön kaydın 2. adımı programdakini yerel paketten önce tutuyordu; bu
ölçümde en iyi aday zaten programa girebilen CLAP olduğu için karar kuralının sırası sonucu değiştirmiyor. Ön kayıt
sonradan değiştirilmedi.

## Okuma

- **Sızıntı küçüldü:** gömmelerde B − A farkı 3,7–6,2 puan (v1'de 17,5, MFCC'de 23,6). Bu, önceden eğitilmiş modellerin sanatçıdan çok türe ait özellik taşımasıyla uyumlu (ama eğitim verilerinde etiketli müzik ya da GTZAN'ın kendisi bulunmasıyla da açıklanabilir; aşağıda sızıntı).
- **Tür başına (A, Öklid):** CLAP blues 0,97, klasik 1,00, country 0,83, disco 1,00, hiphop 0,85, caz 1,00, metal
  1,00, pop 0,80, reggae 0,77, **rock 0,47** (rock'un 32 parçasının 4'ü blues, 4'ü disco, 4'ü metal). v1'in
  karıştırdığı blues–caz ve hiphop–pop–reggae ayrımları CLAP'te büyük ölçüde çözülmüş. Rock her adayda en zor tür
  (PANNs 0,47, MERT 0,31, EffNet 0,78).
- **Literatürle bağ:** MARBLE'ın aynı bölmede MERT-v1-95M MLP sondası %74,8 (MERT makalesi %78,6); burada katman 7'nin
  k-NN'i %80,3, lineer sondası %78,6: aynı düzey (ölçümler aynı bölmede, sınıflandırıcı ve havuzlama farklı).
  Araştırmanın "beklenen" aralıkları ([`S3B-ARASTIRMA.md`](S3B-ARASTIRMA.md) §4) CLAP (%55–72) ve PANNs (%55–72) için
  ölçülenin altında kaldı; EffNet (%62–75) ve MERT (%45–75) için de üst sınır aşıldı. Beklenti tutucuydu.
- **Kosinüs:** CLAP ve EffNet'te Öklid'le aynı, PANNs'te +2,4, MERT'te −10,3 puan. Ürün için ana ölçü (standartlaştırılmış
  Öklid) CLAP'te iyi.
- **Lineer sonda** bütün adaylarda C ızgarasının alt ucunu (0,001) seçti; sonda sayıları bu yüzden olası iyi değerin
  altında kalmış olabilir. Karara girmez.

## Sapmalar ve sınırlar (dürüstçe)

- **MERT çıkarımı bir kez kesildi** (bulut makinesi yeniden başladı; 511/999 parçada). 13 dosyanın hepsi aynı 511
  parçada tutarlıydı; betik kaldığı yerden sürdü (model `eval()` ve belirlenimli; sonuç kesintiden etkilenmez).
- **CLAP'te int16 nicemleme iki kez uygulandı:** ön kayıttaki betik (`gomme_cikar.py`, `clap()` içinde `gom`'un ilk
  satırı) nicemleyip `get_audio_embedding_from_data`'ya veriyor, kütüphane de içeride (`use_tensor=False` yolunda)
  bir kez daha nicemliyor (ikincisi örnek başına en çok 1 LSB, −90 dBFS). tract karşılaştırması tek nicemlemeyle
  yapıldı. Etkisi ihmal edilebilir. **Ürün kodu için not:** nicemleme yalnız bir kez yapılır (README'deki eğitim
  girişi); 2. parçada isabetin tek nicemlemeyle aynı kaldığı yeniden ölçülür.
- **Sızıntı olasılığı (doğrulanamadı, ama gerçek bir risk):**
  - **Tür etiketi:** AudioSet ontolojisinin "Music genre" dalı (`/m/0kpv1t`; github.com/audioset/ontology
    `ontology.json`, okundu) GTZAN'ın 10 türünün hepsini sınıf olarak içeriyor (Blues, Classical music, Country, Disco,
    Hip hop music, Jazz, Heavy metal, Pop music, Reggae, Rock music). PANNs AudioSet etiketleriyle eğitildi; CLAP
    music_audioset AudioSet'i de içeriyor (README: "music + Audioset + LAION-Audio-630k"). Yani GTZAN'ın türü bu
    modellerin **eğitim hedefi**; tür ayırmaları beklenen bir şey.
  - **Kayıt örtüşmesi:** CLAP'in "music" eğitim seti yayımlanmamış. LAION-AI/CLAP issue #145'te (4 Nisan 2024) eğitim
    verisi soruldu; katkıcının yanıtı (4 Mayıs 2025) seti adlandırmıyor ("I lost access to the dataset … mostly recorded
    instrumental music"). LAION'un veri toplama listesinde (LAION-AI/audio-dataset `data_collection/README.md`,
    okundu) GTZAN geçmiyor ama **MillionSongDataset** ("72222 hours … as 30 second clips, one million different
    songs") ve FMA var; GTZAN'ın ticari kayıtları bu önizlemelerde ya da AudioSet'in YouTube videolarında bulunabilir.
    EffNet Discogs etiketli kayıtlarla, MERT internet müziğiyle eğitildi: kayıt düzeyinde örtüşme orada da olası.
  - **Fault-filtered bölme bu riski azaltmaz:** sanatçıyı katlar arasında böler, modelin eğitim verisiyle ilgilenmez.
  - CLAP README'sindeki sıfır atış GTZAN %71, istem "This audio is a <genre> song." ile (README'nin cümlesi); GTZAN
    orada değerlendirme seti diye kullanılıyor, eğitimde olmadığına dair bir beyan yok.
  - CLAP'in blues/disco/metal/cazda %97–100'ü bu yüzden temkinle okunmalı.
- **Ölçülmeyenler:** tam uzunluktaki şarkılarda pencere seçimi (burada 30 sn parçanın 3 × 10 sn'si); 44,1/48 kHz
  kaynak (GTZAN 22 050 Hz, CLAP girişi 48 kHz'e yukarı örneklendi: GTZAN'ın 11 kHz üstü boş); fp16/int8 ağırlık;
  sahibinin Ryzen'inde hız; seçicide tını teriminin ağırlığı ve set kalitesine etkisi (M4b). **Harmanlama (ensemble)**
  ön kayıtta yoktu; bu test kümesi artık görüldüğü için burada denenip "kabul"e çevrilmez, gerekirse yeni bir veriyle
  (sahibinin etiketli şarkıları) ön kayıtla ölçülür.

## Rust'ta çalıştırma (tract 0.23.9) — ölçüldü

`src-tauri/examples/gomme_tract.rs` (programın tract'ı) ONNX'i çalıştırıp çıktıyı yazar; Python'daki çıktıyla
karşılaştırıldı (sentetik + `blues.00000`, `metal.00010`, `classical.00020`).

| Model                                              | ONNX (opset 17, katlamasız), SHA-256 | Boyut  | En büyük mutlak fark | Kosinüs            | tract, tek çekirdek                           |
| -------------------------------------------------- | ------------------------------------ | ------ | -------------------- | ------------------ | --------------------------------------------- |
| **CLAP ses kolu** ([`clap_onnx.py`](clap_onnx.py)) | `ac692de2…e1e3de90`                  | 285 MB | **2,8·10⁻⁷**         | 1,0000000 ± 1·10⁻⁷ | **0,58 sn / 10 sn pencere** (30 sn = 1,75 sn) |
| PANNs CNN14 ([`panns_onnx.py`](panns_onnx.py))     | `bb952ff3…6948b0b459`                | 323 MB | 2,6·10⁻⁶             | 0,9999998          | 2,2 sn / 30 sn                                |

- CLAP'te tek engel HTSAT'ın zaman eksenini 1001 → 1024 kareye **bikübik** uzatmasıydı (ONNX Resize cubic); giriş
  boyu sabit olduğundan bu doğrusal bir dönüşüm, 1024 × 1001 sabit matrisle çarpıma çevrildi (PyTorch'ta asıl
  modelle fark 6·10⁻⁸). Spektrum (torchlibrosa Conv1d-STFT) ve log-mel modelin içinde: **Rust'ta öznitelik kodu
  gerekmez**, yalnız 48 kHz mono 10 sn pencere.
- Tam ONNX SHA'ları: CLAP `ac692de2da9d4badff33cb9fb020403ea53267f3da843c910dd48b75e1e3de90`, PANNs
  `bb952ff3816e5b6fa0e565dea4bdf174e384b3b82bb744b649c0ab6948b0b459` (bu makinede; CI'da yeniden üretimin aynı
  özeti verdiği ayrıca denenmeli).

## Hesap maliyeti (Python, 30 sn sentetik, 5 tekrarın ortancası; yükleme ve yeniden örnekleme hariç)

| Aday     | 1 çekirdek | 4 çekirdek | tract, 1 çekirdek |
| -------- | ---------- | ---------- | ----------------- |
| CLAP     | 1,09 sn    | 0,33 sn    | 1,75 sn           |
| PANNs    | 1,50 sn    | 0,42 sn    | 2,2 sn            |
| EffNet   | 1,57 sn    | 0,84 sn    | –                 |
| MERT-95M | 7,17 sn    | 1,93 sn    | –                 |

Kaba hesap (ölçüm değil; CLAP tract, 10 sn pencere 0,58 sn, bulut işlemcisi):

| Pencere tanımı                     | Şarkı başına (tek çekirdek) | 656 şarkı | 40 000 şarkı, tek çekirdek | 40 000 şarkı, 4 çekirdek |
| ---------------------------------- | --------------------------- | --------- | -------------------------- | ------------------------ |
| 3 pencere (GTZAN'da ölçülen düzen) | ~1,8 sn                     | ~20 dk    | ~20 saat                   | ~5 saat                  |
| Tam kapsama, 4 dk = 24 pencere     | ~14 sn                      | ~2,5 saat | ~6,4 gün                   | ~1,6 gün                 |

Tam kapsama pahalı; 3 pencere ise uzun şarkıda girişi, nakaratı ya da sonu kaçırabilir. **Öneri:** 2. parçadan önce
pencere tanımı kararlaştırılsın, ör. şarkı haritasının bölümlerinden bölüm başına bir pencere (en çok 6–8; ~3,5–4,6
sn/şarkı), ve bu tanım sızıntısız ölçümde ön kayıtla sınansın. Süreler sahibinin Ryzen'inde ölçülmeli.

## Öneri ve sonraki parçalar

1. **Tını vektörü: LAION-CLAP music_audioset ses kolu** (CC0-1.0; atıf zorunlu değil ama `docs/LISANSLAR.md`'ye
   kaynak, SHA ve "ONNX'e çevrildi, bikübik uzatma matrise" notu yazılır). Programın içine girebilir.
2. **2. parça (ayrı PR, Beat This emsali):** `scripts/` altında indir (HF `lukewys/laion_clap`, 2,35 GB) → SHA →
   `clap_onnx.py` ile çevir → ONNX SHA denetimi (CI'da önbellekli); `analysis/` altında yeni modül (tract, kısa ömürlü
   iş parçacığı; BILGI-BIRIKIMI'nin `vzeroupper` dersi), şarkıdan 48 kHz mono pencereler (projedeki `resample.rs`),
   analiz önbelleğinde **yeni parça** (kendi sürümüyle; diğer parçalar yeniden hesaplanmaz), göç; seçicide tını terimi
   (standartlaştırma kütüphanenin kendi istatistiğinden) ve ağırlığı **ölçülerek** (S5/M4b).
3. **Sahibine karar (2. parçadan önce):** model 285 MB (fp32). Seçenekler: (a) kurulum dosyasına gömülü (+~285 MB);
   (b) ağırlıklar dosyada **fp16 saklanıp açılışta f32'ye çevrilir** (~143 MB; hesap f32 kalır). tract'ta fp16 hesabı
   doğrulanmadığı için daha güvenli yol bu; emsali söz modelinin "tamsayı çarpımları açılışta ondalıklı" düzeni
   (`analysis/lyrics_model.rs`). Ön kayıtla yeniden ölçülerek kabul: A isabeti fp32'den en çok 1 puan düşük (290
   parçada ≈ 3 parça) **ve** fp32'ye karşı eşli McNemar anlamlı değil, tract'ta fp32 çıktısıyla kosinüs ≥ 0,9999;
   (c) "Söz paketi" gibi ayrı paket. **Öneri: (b)**, olmazsa (a).
4. **Ölçülecekler:** pencere tanımı, Ryzen hızı, 44,1 kHz kaynakta davranış ve aşağıdaki sızıntısız ölçüm.
5. Yerel paket (EffNet, MERT) bu ölçümde CLAP'ten iyi çıkmadığı için önerilmez; harmanlama ancak yeni veride ön
   kayıtla.

## Sızıntısız ölçüm önerisi

> **Yapıldı (13 Kasım 2026): [`S3C-SONUC.md`](S3C-SONUC.md)** (ön kayıt [`S3C-ON-KAYIT.md`](S3C-ON-KAYIT.md)). 2023-06
> sonrası Jamendo'da CLAP %66,7 (sınırda kabul), alt tür %50,9 (kısmi kabul); diğer üç aday eşiğin altında. Aşağıdaki
> öneri olduğu gibi bırakıldı.

Amaç: CLAP'in tür/stil ayırmasının eğitim verisinde görülmemiş kayıtlarda da sürdüğünü göstermek. CLAP music
checkpoint'leri README'nin 7 Nisan 2023 güncellemesiyle yayımlandı; bu tarihten **sonra** çıkmış kayıtlar o modelin
eğitiminde olamaz (PANNs 2020, MERT 2023, EffNet 2023 için de aynı mantık).

1. **İdeal (planın 2. ölçütü):** sahibinin kütüphanesinden 100 şarkı, sahibinin verdiği alt tür etiketleri; "aynı alt
   tür" en yakın komşu oranı ≥ %70. Önce ön kayıt (şarkı seçimi kuralı, pencere tanımı, uzaklık, eşik), sonra ölçüm.
   Kütüphanedeki kayıtların çoğu eski olabilir; yalnız 2023 sonrası çıkmış şarkılar ayrı bir alt küme olarak raporlanır.
2. **Bulutta yapılabilecek sürüm:** Jamendo (Creative Commons müzik). API'nin `tracks` ucu `datebetween=2024-01-01_…`
   (yayım tarihi aralığı), `tags` (tür etiketleri), `audiodlformat` ve `include=licenses` destekliyor
   (developer.jamendo.com/v3.0/tracks, okundu); ücretsiz `client_id` ister (sahibinin ya da projenin; anahtar depoya
   girmez). Ön kayıtta: 2024 sonrası yayımlanmış, tek tür etiketli, tür başına eşit sayıda (ör. 8–10 tür × 50 parça),
   sanatçılar katlar arasında bölünür; aynı k-NN protokolü (`tini_olcum degerlendir` bölme dosyalarıyla) ve önceden
   yazılı eşik. Sınırlar: Jamendo türleri GTZAN'ınkiyle birebir değil, kullanıcı etiketli (gürültülü), bağımsız
   müzik ağırlıklı; MTG-Jamendo (2019) daha eski kayıtlardır, kullanılmaz. Sesler yalnız bulut diskinde kalır.
3. İki ölçümün de kararı ürün önerisini değiştirebilir: CLAP orada da eşiği tutmazsa tını terimi 0 kalır ya da
   ağırlığı düşürülür.
