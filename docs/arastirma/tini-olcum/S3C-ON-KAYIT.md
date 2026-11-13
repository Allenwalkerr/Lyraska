# S3c ön kaydı: sızıntıdan arınmış tını ölçümü (13 Kasım 2026)

Bu belge **ölçümden önce** yazıldı ve ayrı commit'le depoya girdi. Yazıldığında seçilen Jamendo parçalarının sesleri
inmekteydi; **hiçbir parçadan gömme, vektör ya da şarkı haritası çıkarılmamıştı** (betikler yalnız sözdizimi ve
sentetik sesle denendi). Sonradan değiştirilmez; sonuç `S3C-SONUC.md`'ye yazılır. Önceki adımlar:
[`README.md`](README.md) (S3, v1), [`S3B-ON-KAYIT.md`](S3B-ON-KAYIT.md) (`a5364c2`), [`S3B-SONUC.md`](S3B-SONUC.md).

## Neden

S3b'de fault-filtered GTZAN'da CLAP %86,6, EffNet %82,1, MERT %80,3, PANNs %77,9 çıktı; ama GTZAN'ın kayıtları
modellerin eğitim sesinde olabilir (CLAP'in "music" verisi yayımlanmadı; LAION'un listesinde MillionSongDataset ve
FMA var) ve GTZAN'ın 10 türü AudioSet'in "Music genre" sınıfları. %86,6 bir **üst sınır**. Bu ölçüm, eğitim
verilerinin **tarihinden sonra** yayımlanmış kayıtlarla aynı soruyu sorar.

## Modellerin kesim tarihleri (doğrulandı, 13 Kasım 2026)

| Aday                   | Kanıt                                                                                                                                                                               | En geç tarih   |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| P2 CLAP music_audioset | HF `lukewys/laion_clap`, dosyanın son commit'i `4226474e` "Upload 3 files", **2023-04-08T01:35:32Z** (HF `paths-info`; dosya SHA-256 `fae3e9c0…` ön kayıttakiyle aynı)              | 2023-04-08     |
| Y1 Discogs-EffNet      | Model kartı `discogs-effnet-bs64-1.json` `release_date: 2022-02-17`; ama `.pb` dosyasının sunucudaki `Last-Modified` başlığı **2023-05-16 07:46:09 GMT** (SHA-256 `3ed9af50…` aynı) | 2023-05-16 (*) |
| Y2 MERT-v1-95M         | HF `m-a-p/MERT-v1-95M`, `pytorch_model.bin` son commit'i "Upload model" **2023-03-17T10:58:08Z** (SHA-256 `a2b8b747…` aynı; `config.json` 2023-03-19)                               | 2023-03-19     |
| P1 PANNs CNN14         | Zenodo 3987831 yayım tarihi 2019-12-15, kayıt 2020-08-17 (SHA-256 `0dc499e4…` aynı)                                                                                                 | 2020-08-17     |

(*) Eğitim büyük olasılıkla 2022'de bitti; temkin için dosya tarihi alındı. **Kesim: 2023-05-31**, yani yalnız
**2023-06-01 ve sonrasında** yayımlanmış parçalar alınır (en geç kanıttan 16 gün, CLAP'ten 54 gün sonra).

## Veri: JamendoMaxCaps meta verisi + Jamendo'nun kendi sesi

**Seçilen kaynak:** HF `amaai-lab/JamendoMaxCaps` (AMAAI Lab, arXiv 2502.07461, 2025; commit
`13090d785d071dcd617636deaa4a9775936ac995`, kart lisansı CC-BY-SA-3.0). Veri seti Jamendo API'nin `tracks` yanıtlarını
olduğu gibi saklıyor (id, artist_id, releasedate, `musicinfo.tags.genres/instruments/vartags`, lisans,
`audiodownload`, `audiodownload_allowed`). Kullanılan dosyalar `2023-03-01.jsonl` … `2024-01-02.jsonl` (61 dosya;
SHA-256'ları [`s3c/jamendo-meta-sha256.txt`](s3c/jamendo-meta-sha256.txt)); veri setinin son dosyası 2024-01-02.
Ses veri setinin parquet'inden değil, parçanın kendi `audiodownload` adresinden (Jamendo, anahtar gerekmiyor; yalnız
`audiodownload_allowed` parçalar) tek bağlantıyla indirilir; SHA-256'lar sonuca yazılır. Ses bulut diskinde kalır.

**Tarih kanıtı (iki bağımsız gösterge):** (1) Jamendo `releasedate` ≥ 2023-06-01; (2) Jamendo parça kimliği yüklemede
sırayla verilir: seçilen her parçanın kimliği, bu 61 dosyada (2023-03-01'den başlayan) `releasedate` ≤ 2023-05-31 olan **bütün** parçaların
en büyük kimliğinden (**2034001**) büyük; yani o parçaların hepsinden sonra yüklendi (önceden yüklenip ileri tarihli
yayımlanan parça bu yüzden dışarıda kalır). **Dışlanamayan:** aynı kaydın 2023'ten önce başka bir yerde (Bandcamp,
YouTube, başka platform) yayımlanmış olması; bağımsız müzisyenler çoğu zaman aynı anda birçok platforma yükler. Bu
risk kayıt düzeyinde sızıntıyı sıfırlamaz ama GTZAN'ınkinden (2000–2001 ticari kayıtları) çok küçüktür.

**Tür etiketinin kalitesi:** Jamendo etiketleri **yükleyen sanatçının** girdiği etiketlerdir (MTG-Jamendo README'si:
"tags provided by content uploaders"); editör etiketi değil. Bu set yalnız **enstrümantal** parçalar içerir
(JamendoMaxCaps'in kendisi enstrümantal; `vocalinstrumental` hepsinde "instrumental"), çoğu bağımsız ve kütüphane
müziğidir. Sözlü şarkılar ölçülmez (sınır olarak yazılır).

**Elenen adaylar:** Jamendo API (`client_id` ister; bu oturumda yok, anahtar istemek sahibine iş bırakır),
Free Music Archive (sitenin `robots.txt`'i yapay zekâ tarayıcılarını açıkça reddediyor: CCBot, GPTBot, ChatGPT-User,
Google-Extended; bu isteğe uyuldu), Internet Archive netlabels (2024 sonrası 2 894 öğe ama etiketler serbest ve
gürültülü, büyük çoğunluğu deneysel/ambient; 8 dengeli tür çıkmıyor), ccMixter (remiks platformu: aynı kök kayıtlar
farklı sanatçılarda; sanatçıya göre bölme sızıntıyı önlemez), Bandcamp (403, API yok), MTG-Jamendo (2019, kesimden
önce), Internet Archive Music Dataset (arXiv 2609.20870, Eylül 2026; sayfada tür etiketi, tarih ve indirme bilgisi
yok).

## Seçim kuralı ([`s3c/jamendo_sec.py`](s3c/jamendo_sec.py); çıktı [`s3c/jamendo-secim.jsonl`](s3c/jamendo-secim.jsonl))

1. Tekil parça (dosyalarda aynı parça birden çok kez geçiyor): 21 927. Tarih (yukarıdaki iki gösterge), süre 60–900 sn,
   `audiodownload_allowed`.
2. **Tür:** sabit eşleme tablosu (betikte `ESLEME`; her Jamendo etiketi tek üst türe). Parçanın **bütün** tür
   etiketleri tabloda ve **tek** üst türde olmalı; tabloda olmayan etiket (corporate, filmscore, trailer, pop, chillout,
   newage, experimental …) ya da iki üst türe yayılan etiket listesi → parça alınmaz. Havuz: 3 527 parça, 474 sanatçı.
3. **Ana set:** en az 20 sanatçısı ve sanatçı başına en çok 3 parçayla en az 70 parçası olan üst türler: **ambient,
   classical, electronic, funk, hiphop, jazz, rock, world** (8 tür; folk, metal, blues, country yetmedi). Tür başına
   **70** parça; sanatçılar sha256 sırasıyla sırayla (önce her sanatçıdan bir parça), sanatçı başına türde en çok 3.
   **560 parça, 331 sanatçı**, şans %12,5.
4. **Alt tür seti:** parçanın üst tür dışındaki tür etiketleri tek bir alt etikete iniyorsa (chillhop = lofi; genel
   "electronica", "dance", "edm" alt tür sayılmaz) o alt tür; en az 15 sanatçılı alt türler: **darkambient,
   neoclassical, symphonic, dubstep, futurebass, house, synthwave, techno, lofi, trap, jazzfusion, hardrock** (12). Alt
   tür başına **18** parça, sanatçı başına en çok 2. **216 parça, 152 sanatçı** (66'sı ana sette de var), şans ≈ %8.
5. **Bölme (sanatçıya göre):** u = sha256("s3c-bolme|artist_id")'nın ilk 4 baytı / 2³²; u < 0,30 test, < 0,50
   doğrulama, değilse eğitim. Bir sanatçının bütün parçaları aynı kümede. Ana set: **eğitim 241 / doğrulama 139 /
   test 180** (tür başına test 20–25).
6. Lisanslar: 595 BY-NC-ND, 53 BY-NC-SA, 19 BY-SA, 17 BY-NC, 13 BY, 13 BY-ND (710 tekil parça). Yalnız yerel ölçüm;
   ses dağıtılmaz, değiştirilmiş hâli yayımlanmaz.

## Gömmeler ve kesit (değişmeyen: S3b'nin tanımları)

- **Ana kesit:** tam şarkının **ortadaki 30 sn**'si ([`s3c/jamendo_hazirla.py`](s3c/jamendo_hazirla.py) `kes`:
  libsndfile çözümü, başlangıç ⌊(n − 30·sr) / 2⌋, kendi hızı ve kanalları, 16 bit WAV). GTZAN'ın 30 sn parçasının
  karşılığı.
- Adaylar **aynen S3b**: P1 PANNs, P2 CLAP, Y1 EffNet, Y2 MERT **katman 7** (S3b'de GTZAN doğrulamasıyla seçildi;
  burada yeniden seçilmez; bilgi için Jamendo doğrulamasında 13 katmanın `dogrula` çıktısı yazılır, karar
  değişmez), [`gomme_cikar.py`](gomme_cikar.py) değiştirilmeden, aynı ağırlık SHA'ları (indirildi, dördü de
  ön kayıttakiyle aynı); referanslar v1 (`tini_olcum cikar`) ve MFCC ([`mfcc_cikar.py`](mfcc_cikar.py)).
- Hepsi kesitlerden tek klasörde (`hepsi`) çıkarılır; tür, bölme, sanatçı [`s3c/s3c_birlestir.py`](s3c/s3c_birlestir.py)
  ile seçimden eklenir.

## Protokol

- **Ana ölçü (karar):** `tini_olcum degerlendir <aday>-ana.jsonl`'un A çıktısı (k ∈ {1, 3, 5, 7, 9, 11, 15, 21}
  doğrulamada, standartlaştırma başvurudan, son ölçüm başvuru = eğitim + doğrulama, **test 180**; standartlaştırılmış
  Öklid; %95 GA bootstrap 10 000). Test hiçbir seçime girmez. Kosinüs ve B (türce dengeli rastgele 10 kat; sanatçıya
  göre değil) bilgi.
- **Alt tür ölçüsü:** yeni `tini_olcum komsu <aday>-alt.jsonl` (bu commit'te eklendi): **sanatçı dışarıda**
  (leave-one-artist-out) en yakın komşu: her parça için başvuru = başka sanatçıların 216 setindeki parçaları,
  standartlaştırma onlardan, standartlaştırılmış Öklid; komşu aynı alt türdeyse isabet. Ayar yok (k = 1 sabit), bu
  yüzden bölme gerekmez ve 216 parçanın hepsi sorgu olur. %95 GA sanatçı kümeli bootstrap; şans düzeyi yazılır.
  (S3'ün planındaki "sahibinin 100 etiketli şarkısında aynı alt tür komşu" ölçüsünün aynısı, sanatçı dışarıda.)
- **Eşli testler:** `tini_olcum karsilastir` (aynı 180 test parçası; eşli bootstrap GA, McNemar kesin p); alt türde
  `tini_olcum komsu <a> <b>` (aynı 216 parça; sanatçı kümeli eşli GA, McNemar).

## Kabul ve karar kuralı

1. **Kabul (her aday ayrı, S3 ile aynı eşik):** ana test isabeti, Öklid, nokta tahmini **≥ %60**; GA alt sınırı
   %60'ın altındaysa "sınırda kabul".
2. **Holm "eşiğin üstünde":** tek yönlü kesin binom, H₀: isabet ≤ 0,60 (n = 180), 4 aday, α = 0,05 → "dayanıklı".
3. **v1'e karşı eşli** (karsilastir, McNemar; Holm 4).
4. **Alt tür ölçütü (planın 2. ölçütü):** `komsu` oranı **≥ %70**. Kabul alan her aday için yazılır.
   - Ana ölçüt ve alt tür ölçütü geçerse: **tam kabul**.
   - Ana ölçüt geçer, alt tür geçmezse: **kısmi kabul** ("tür düzeyinde yakınlık var, alt tür düzeyinde
     kanıtlanmadı"): ürün önerisi değişmez ama tını teriminin ağırlığı yalnız ölçümle (S5 / M4b) belirlenir ve
     sahibinin kendi kütüphanesindeki alt tür ölçümü yine gerekir.
   - Ana ölçüt geçmezse: o aday **red**.
5. **Ürün önerisi (S3b'nin kuralı aynen):** (1) programa girebilenlerden (P1, P2) kabul alan varsa nokta tahmini en
   yüksek olan programa önerilir (eşitlikte daha hızlı olan). (2) Yerel paket (Y1, Y2) kabul alır ve 1. adımdakinden
   eşli testte (ana ölçü, McNemar, 2 karşılaştırma üzerinden Holm, α = 0,05) **anlamlı iyiyse** "yerel pakette isteğe
   bağlı" önerilir; değilse önerilmez. (3) P1, P2 kabul almaz, Y1/Y2 alırsa: en yüksek yerel paket. (4) Hiçbiri: red,
   tını terimi 0.
6. **GTZAN ile fark ("sızıntı payı" tahmini, yalnız betimleyici):** her aday için Δ = A_GTZAN − A_Jamendo; şansa göre
   düzeltilmiş isabet (isabet − şans) / (1 − şans) ile de (GTZAN 10 tür, Jamendo 8 tür). Veri zorluğunun payı için
   önceden eğitilmemiş referansların Δ'sı (MFCC, v1) da yazılır; "fazla düşüş" = Δ_aday − Δ_MFCC. İki set türleri,
   etiketleyeni, kaydı ve ses türü (enstrümantal) bakımından farklı olduğundan bu **nedensellik iddiası değildir**.

## Ek ölçümler (önceden yazılı, kararı değiştirmez)

- **Pencere tanımı** ([`s3c/pencere_clap.py`](s3c/pencere_clap.py), yalnız CLAP, ana set, tam şarkı; int16 nicemleme
  **bir kez**, ürün düzeni): `w0-orta30` (ortadaki 30 sn, 3 pencere), `w1-tam` (örtüşmesiz bütün 10 sn pencereler),
  `w2-bolum` (programın şarkı haritasındaki bölümler, `tini_olcum bolumler`; bölüm başına ortalanmış 1 pencere, en çok
  8, fazlaysa en uzun 8'i; bölüm yoksa w0), `w3-rastgele3` (tohumlu 3 pencere), `w4-orta1` (ortada 1 pencere). Her biri
  aynı `degerlendir` (aynı 180 test) ve `w1-tam`'a karşı `karsilastir` (4 karşılaştırma, Holm). **"Yeterli"** = eşli
  fark nokta tahmini ≥ −2 puan **ve** Holm'la anlamlı kötü değil; yeterli olanlardan şarkı başına ortalama pencere
  sayısı en az olan önerilir (yoksa `w1-tam`). Süre: pencere sayısı × pencere süresi (S3b'nin tract tek çekirdek
  0,58 sn'si ve bu makinede yeniden ölçülen); 656 ve 40 000 şarkı için; şarkı başına pencere sayısı bu setin
  dağılımından (ortalama ve %90'lık). Not: `w0-orta30` burada mp3'ten doğrudan 48 kHz'e çözülür ve bir kez nicemlenir;
  ana tablodaki CLAP (WAV kesit, `gomme_cikar.py`) ile tanım aynı, yol farklı: ikisi de yazılır.
- **fp16:** CLAP'in bütün ağırlık ve tamponları fp16'ya çevrilip f32'ye açılır (`--fp16`), `w0-orta30`. Kabul (S3b
  önerisi (b)'nin ölçütü): ana test isabeti fp32'ninkinden (aynı betik, `w0-orta30`) en çok 1 puan düşük **ve**
  eşli McNemar anlamlı değil (α = 0,05) **ve** tract'ta fp16'dan açılmış ONNX ile fp32 ONNX'in çıktısı arasında
  kosinüs ≥ 0,9999 (sentetik + 3 Jamendo kesiti; [`clap_onnx.py`](clap_onnx.py) ve `examples/gomme_tract.rs`). Ses
  kolunun fp32 ve fp16 dosya boyutu (`--boyut`, safetensors).
- **Etiket denetimi (50 parça):** ana setten sha256("s3c-denetim|parca") sırasıyla ilk 50 parça. Dinleyerek değil
  (bu oturumda kulak yok); üç kanıtla: (a) meta verinin kendi içinde tutarlılığı (tür etiketleri, enstrümanlar,
  vartags, albüm/parça adı) elle okunup "tutarlı / şüpheli / çelişkili"; (b) sanatçı tutarlılığı: sanatçının tarih
  havuzundaki diğer parçalarında aynı üst türden bir etiket geçme payı; (c) bağımsız bir ses etiketleyicisi
  (AST, HF `MIT/ast-finetuned-audioset-10-10-0.4593`, BSD-3; adaylardan biri değil) ortadaki 10 sn'de AudioSet tür
  sınıflarından hangisini en yüksek veriyor, eşleme tablosuyla üst türe çevrilip etiketle uyuşma oranı. Rapor edilir,
  set değiştirilmez.
- **Sağlamlık:** ana set 4 başka sanatçı bölmesiyle (`s3c_birlestir.py --tohum 1…4`) her aday için A isabeti
  (yalnız bilgi). **Kopya denetimi:** farklı iki parçanın CLAP `w0` ham kosinüsü ≥ 0,995 olan çiftler ve bölmeleri
  yazılır (çıkarılmaz).
- **Hız:** CLAP ONNX'in tract'ta tek çekirdek 10 sn pencere süresi bu makinede yeniden ölçülür (10 tekrarın
  ortancası).
- Eşik, protokol ve adaylar sonradan değiştirilmez; harmanlama (ensemble), öğrenilmiş uzaklık, PCA **yoktur**.
