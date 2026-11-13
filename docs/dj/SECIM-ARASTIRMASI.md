# Şarkı seçimi ve set kurgusu araştırması (Faz 7, seçim ve sıralama)

Tarih: 7 Kasım 2026. Soru: Lyraska, kullanıcının kendi kütüphanesinden (bugün 656 şarkı; çoğu EDM, ayrıca pop, rock,
Türkçe pop, anime, film müziği) **hangi şarkıları seçip hangi sırayla çalmalı** ki sonuç profesyonel bir DJ'in set
kurgusuna yaklaşsın? Geçişin ses tarafı (karıştırma, bas takası, germe) bu belgenin dışında; seçimle kesiştiği yer
(geçişi kolay/zor çift) işaretli. Yöntem: [`../gorev/20-BOLUM-II-DJ.md`](../gorev/20-BOLUM-II-DJ.md) §7. Önceki
belgelerin ([`ZANAAT-MODELI.md`](ZANAAT-MODELI.md), [`B1-SONUCLAR.md`](B1-SONUCLAR.md),
[`YOL-HARITASI-TASLAK.md`](YOL-HARITASI-TASLAK.md) §3.11, §11) üstüne kurar, tekrarlamaz. Etiketler:
`[KAYNAKLI]` kaynak okundu · `[ÖLÇÜLDÜ]` · `[HESAPLANDI]` betik `hesap/secim_hesaplar.py` · `[ÇIKARIM]` ·
`[HİPOTEZ]`. Kaynak kimlikleri [`kaynaklar.json`](kaynaklar.json), iddialar [`iddialar.jsonl`](iddialar.jsonl).

## 0. Yönetici özeti (sade)

1. **"En iyi şarkı" tek başına sesten bilinemez.** Yirmi yıllık "hit tahmini" literatürü sesten popülerliği ancak
   zayıf tahmin ediyor; üstelik hiçbiri _senin_ zevkini ölçmüyor. Lyraska'da bugün hiçbir beğeni kaydı yok. İlk ve en
   değerli adım: program **yerel bir dinleme günlüğü** tutsun (hangi şarkı ne kadar dinlendi, atlandı mı, tekrar mı).
   İnternete hiçbir şey gitmez; sıfırlanabilir. Günlük olmadan "en iyi" diye bir şey öğrenilemez.
   [KAYNAKLI · I-149, I-150] [KAYNAKLI · I-205]
2. **Ama tek kullanıcı ve 656 şarkıyla şarkı şarkı öğrenmek yıllar sürer.** Her şarkıya 10 gözlem düşmesi günde bir
   saat dinleyen biri için ~1,3 yıl. Bu yüzden öğrenme şarkı değil **özellik** düzeyinde olmalı: tını, tempo, sanatçı,
   dönem, enerji. Soğuk başlangıçta (günlük boşken) seçici tamamen **içerik tabanlı** çalışır; günlük doldukça
   ağırlıklar kayar. [HESAPLANDI · I-153, I-154] [ÇIKARIM · I-156]
3. **Sıralamada kanıtın gösterdiği en güçlü kaldıraç tını benzerliği**, ardından tempo penceresi; ton ise yumuşak
   bir puan. Gerçek DJ setlerinde (114 BBC Essential Mix) ardışık parçaların tınısı rastgele seçimden ve karışık
   sıradan anlamlı biçimde yakın; ton birincil kaygı değil; "en benzerden başlayıp sırala" sezgiseli DJ sırasına en
   yakın olan **değil**. [KAYNAKLI · I-161]
4. **"Isınma → zirve → iniş" eğrisi için DJ setlerinde ölçülmüş hakemli kanıt bulamadım.** Albüm sıralamasında
   (ön baskı) enerji ve ses başta yüksek; DJ setinde tempo ve ses "hafif kayıyor". Bu kural Lyraska'da varsayılan
   değil, kullanıcının seçtiği bir **hedef eğri** ve sınanacak bir hipotez olmalı. [ÇIKARIM · I-176] [HİPOTEZ · I-177]
5. **Dinleyici deneyleri tekrar tekrar aynı şeyi söylüyor:** insanlar tanıdıkları şarkıları seçiyor (söyledikleriyle
   çelişse de), tanıdık parça öneriyi "iyi" gösteriyor, popüler/tanıdık parçalara yanlılık her algoritmada var; tempo
   tutarlılığı kullanıcı gözünde sanatçı/tema tutarlılığından az önemli. Seçicide **tanıdık–yeni dengesi** açık bir
   kaydırıcı olmalı ("keşif oranı"). [KAYNAKLI · I-146, I-147, I-166, I-167]
6. **Değerlendirme tek dinleyiciyle yapılabilir ama sayı ister:** 20 kör çiftte sonucun anlamlı olması için 15/20
   gerekir ve gerçek tercih %75 bile olsa bunu yakalama şansı %62; **30 çift** (%89) ya da üst üste iki oturum
   gerekir. Çevrimdışı ölçütlerin dinleyici yargısıyla çeliştiği başka alanlarda gösterildi; Lyraska'da vekil ölçütler
   önce sahibinin tercihine karşı doğrulanmalı. [HESAPLANDI · I-152] [KAYNAKLI · I-188]
7. **Ticari araçlar sanıldığından basit:** DJ.Studio Harmonize yalnızca BPM + ton (enerjiyi "öznel" diye dışlıyor) ve
   şarkı seçmiyor, verilen listeyi sıralıyor; Spotify Smart Reorder (Şubat 2026) BPM + ton; rekordbox Track Suggestion
   yıl/tür/BPM/etiket kuralları ve yerel "Collection Radar"; Mixxx Auto DJ az çalınandan rastgele seçiyor. Açıklanabilir,
   kütüphane çapında, öğrenen bir seçici bu alanda gerçekten boşluk. [KAYNAKLI · I-172, I-173, I-174, I-192]

**Önerilen mimari tek paragraf:** (1) yerel dinleme günlüğü; (2) her şarkıya "DJ kartı"nın seçim alanları: tını
vektörü (önce kendi 32 banttan, GTZAN karnesiyle), tempo + oktav, ton + güven, enerji imzası, vokal vekili, süre,
sanatçı/albüm/tür etiketi; (3) **açıklanabilir toplamsal puan** (çift puanı + hedef eğriye uyum + tekrar/aşinalık
cezaları), ağırlıkları başta sabit, günlükten **Bayesçi çift karşılaştırma** ile yavaşça öğrenen; (4) set için **ışın
araması** (tempo penceresiyle budanmış adaylar), kilitli şarkılar ve kullanıcı düzeltmesi; (5) her planlanan çiftin
geçiş zorluğu (tempo farkı, ölçü güveni, vokal çakışması) seçimde ceza olarak; (6) kabul ölçütü sahibinin 30 çiftlik
kör testi. Ayrıntı §7. [ÇIKARIM · I-201]

## 1. "En iyi şarkı" ne demek ve çevrimdışı nasıl bilinir?

### 1.1 Örtük sinyaller: dinleme, atlama, tekrar

- Spotify'ın 160 milyon oturumluk veri setinde "çok kısa çalıp atlanmadı" oranı oturumdaki konumdan bağımsız %34–35;
  yani akış dinlemede parçaların üçte ikisi kısa sürede atlanıyor. [KAYNAKLI · I-142]
- Çalınan şarkıların dörtte biri ilk 5 saniyede atlanıyor, yalnızca yarısı sonuna kadar dinleniyor; şarkının "atlama
  profili" şarkıya özgü (ülkeden ve tarihten bağımsız) ve şarkının yapısıyla ilişkili: atlamalar bölüm sınırlarına
  yığılıyor. Yani **atlama anı bilgi taşır**: ilk saniyelerde atlama "bu şarkıyı istemiyorum", bölüm ortasında atlama
  "bu bölüm sıkıcı" olabilir. [KAYNAKLI · I-143]
- Last.fm'de çalma sayısı (örtük) ile "love" (açık) birbirini tamamlıyor ve öneri başarımı benzer; biri ötekinin
  yerini tutmuyor. [KAYNAKLI · I-144] Last.fm'in "çalındı" kuralı: süresinin yarısı ya da 4 dakika, hangisi önceyse;
  30 sn'den kısa parça sayılmaz (resmî sayfayı açamadım, üçüncü taraf belgelerden). [KAYNAKLI · I-145]
- Oturum içinde atlama büyük ölçüde tahmin edilebilir: WSDM Cup 2019'da kazanan RNN'in ortalama doğruluğu 0,648,
  ikincinin ilk atlamayı bilme doğruluğu 0,807 (oturumun ilk yarısındaki davranıştan). Yani **aynı oturumdaki
  davranış** güçlü bir bağlam sinyali. [KAYNAKLI · I-203]
- Yandex Music'in açık veri seti Yambda (1 M kullanıcı, 9 M+ parça, 4,79 milyar etkileşim) sinyalleri şöyle ayırıyor:
  listen, like, unlike, dislike, undislike ve her olayda `is_organic` (kullanıcı kendi mi buldu, öneriyle mi). Parçaların
  %90'ından fazlası 100'den az dinlenmiş (uzun kuyruk); değerlendirme rastgele tek etkileşim yerine **zaman kesitiyle**
  öneriliyor. [KAYNAKLI · I-159]

**Lyraska için tanımlar** [ÇIKARIM · I-151]: Bugün `tracks` tablosunda çalma sayısı, atlama, puan yok; `playlists`
var; `analyses` tempo, ton, enerji, LUFS, kroma tutuyor [KAYNAKLI · I-205]. Günlük şunu kaydetsin: şarkı, başlangıç
zamanı, dinlenen süre, bitiş nedeni (sonuna kadar / atlandı / kapatıldı / sıradan çıkarıldı), bağlam (kullanıcı mı
seçti, Otomatik DJ mi, sıra mı), günün saati. İki eşik: **ilk 30 sn içinde atlama = olumsuz** (Spotify dağılımı ilk
saniyelerde yığılıyor), **≥ %50 ya da 4 dk = olumlu** (Last.fm kuralı). Ortası nötr. Açık geri bildirim (beğen /
beğenme / "bir daha çalma") isteğe bağlı ve ayrı sütun; Last.fm bulgusuna göre ikisi birlikte tutulur.

### 1.2 Ne kadar veriyle ne öğrenilir

- Şarkı başına "tam dinlendi" oranını Beta(1,1) öncülüyle kestirirsek %95 güven aralığının genişliği 10 dinlemede
  ≈ 0,50, 40 dinlemede ≈ 0,27. Yani tek bir şarkının "iyi" olduğuna 10 dinlemeyle bile güvenle karar verilemez.
  [HESAPLANDI · I-153]
- 656 şarkıyı birer kez dinlemek (ortalama 4,5 dk varsayımıyla; gerçek ortalama kütüphaneden ölçülmeli) 49 saat.
  Günde 60 dk dinleyen biri kütüphaneyi 49 günde bir tarar; şarkı başına 10 gözlem ≈ 1,3 yıl. [HESAPLANDI · I-154]
- Sonuç [ÇIKARIM · I-156]: tek kullanıcıda öğrenme **özellik düzeyinde** olmalı (tını vektörü, tempo bandı, sanatçı,
  dönem, enerji, tür etiketi): bir atlama yalnızca o şarkıyı değil, benzerlerini de biraz düşürür; bir tam dinleme
  benzerlerini biraz yükseltir. Literatürün adı: içerik tabanlı sistemin yeni parça için soğuk başlangıç sorunu
  yoktur, yalnızca yeni kullanıcı için vardır; melezleme bunu hafifletir. [KAYNAKLI · I-157] Günlük boşken seçici
  saf içerik tabanlıdır; günlük doldukça ağırlıklar kayar.

### 1.3 Açık geri bildirim ve çalma listesi üyeliği

- Kullanıcının kendi çalma listeleri bugün var; liste üyeliği "birlikte iyi gider" sinyalidir (RecSys 2018'in bütün
  görevi buydu). Ama 656 şarkıda liste sayısı azdır; eşdizimlilik seyrek kalır; ağırlığı düşük tutulur.
  [KAYNAKLI · I-168]
- Aşinalık gerçeği: insanlar tanımadıkları müziği istediklerini söylese de **tanıdığı seçiyor**; aşinalık beğeni ve
  doygunluktan daha iyi yordayıcı; zihinsel yük arttıkça aşinalığın gücü artıyor. [KAYNAKLI · I-146] Odaklı
  dinlemede beğeni maruz kalmanın ters-U'su (2 dinlemede artar, 8–32'de düşer); arka plan dinlemede doğrusal artar.
  [KAYNAKLI · I-147] Yenilik isteği kişiden kişiye ve aynı kişide zamanla değişir. [KAYNAKLI · I-148]
- Çıkarım [ÇIKARIM · I-207]: tekrar cezası iki ölçekte: aynı şarkı günler ölçeğinde (son çalınmadan beri geçen süre),
  aynı sanatçı/benzer tını dakikalar ölçeğinde. Çok dinlenen favoriler dışlanmaz (ters-U'nun inen kolu ancak kısa
  aralıklarla ve odaklı dinlemede). "Keşif oranı" kaydırıcısı: setin yüzde kaçı az dinlenmiş/hiç dinlenmemiş olsun.

### 1.4 Sesten "kalite/çekicilik" tahmini güvenilir mi?

- Pachet & Roy (ISMIR 2008) ses özelliklerinden popülerliğin öğrenilemediğini savundu (PDF'in kodlaması okunamadı,
  özetten); Yang ve ark. (ICASSP 2017) KKBOX'ta derin modellerin sığlardan iyi olduğunu buldu ama hedef akış
  sayısından türetilmiş bir skor, tek platform, tek bölge. [KAYNAKLI · I-149] Interiano ve ark. (2018) 500 bin İngiliz
  şarkısında liste başarısını ses özellikleri + "sanatçı yakın zamanda listeye girmiş mi" değişkeniyle tahmin etti;
  basında %75–85 doğruluk, sesin tek başına payı doğrulanamadı. [KAYNAKLI · I-150]
- Hiçbir hit modeli **tek bir dinleyicinin** zevkini ölçmez; "üretim kalitesi" için hakemli, kullanılabilir bir ölçü
  bulamadım. Lyraska'da bunun yerine nesnel ve açıklanabilir vekiller var: LUFS ve gerçek tepe (aşırı sıkıştırılmış ya
  da kırpılmış kayıt), ölçü güveni (ızgarası oturmayan şarkı geçişte risklidir), drop güveni. Bunlar "iyi şarkı" değil
  "sete uygun şarkı" ölçüleridir ve öyle adlandırılmalı. [ÇIKARIM · I-156]

### 1.5 Çevrimdışı öneri örneği: Yandex "Моя волна"

Yandex Music'in çevrimdışı modu cihazda ~30 KB'lık özel bayt kodu çalıştırıyor; sunucudan parça vektörleri iniyor
(boyut yazılmamış), kosinüs benzerliğiyle yerel sıralama yapılıyor, kullanıcı atlayınca önceden hesaplanmış kuyruk
bırakılıp yerel geri bildirimle yeniden kuruluyor; en çok 10.000 parça; ONNX/WASM "uygulamaya onlarca MB ekler" diye
reddedilmiş; A/B sayısı verilmemiş. [KAYNAKLI · I-158] Basına göre canlı sistem like, atlama, dinleme süresi ve
2026'dan beri bağlam (saat, cihaz) kullanıyor; yeniden tasarımdan sonra kullanıcılar isabetin düştüğünü söyledi.
[KAYNAKLI · I-160] Lyraska için ders: **vektör + kosinüs + yerel yeniden sıralama** 10.000 parçada telefonda bile
çalışıyor; sunucu yok, bu yüzden vektörleri Lyraska kendi üretmeli.

## 2. Sıralama ve set kurgusu

### 2.1 Gerçek DJ setlerinden ölçülen

- **Kell & Tzanetakis (ISMIR 2013), 114 BBC Essential Mix:** ardışık 2 dakikalık kesitler arasında tını uzaklığı DJ
  setlerinde (1,09 ± 0,44) rastgele EDM'den (1,44) ve aynı setin karıştırılmış sırasından (1,20) anlamlı küçük
  (Welch, p < 0,0001); yani DJ hem benzer tınılı parça **seçiyor** hem de tını farkını küçültecek biçimde
  **sıralıyor**. Tempo ve ses farkları küçük ve set boyunca hafif kayıyor; ton analizi DJ'lerin tonu birincil kaygı
  yapmadığını düşündürüyor. Sıralama sezgisellerinde "ilk parçaya benzerliğe göre sırala" (ranked) özgün sıraya en
  uzak; Median ve Equal-step (tutarlı adımlar) daha yakın: **tutarlı geçişler, ilk parçaya yakınlıktan önemli**.
  [KAYNAKLI · I-161]
- B1'in Raveform ölçümleri (bu depoda): art arda parçaların özgün tempo farkı %90 durumda %6'dan az; örtüşme ortanca
  16,5 ölçü [ÖLÇÜLDÜ · I-101, I-098]. Ton, EQ ve enerji o veride yok.
- **Set boyu enerji eğrisi:** DJ setlerinde "ısınma → zirve → iniş"i ölçen hakemli çalışma **bulamadım** (bu tarama
  İngilizce, Almanca, Fransızca, Japonca, Korece, Çince, Türkçe, İspanyolca, Portekizce, Rusça arama dizgileriyle).
  En yakın kanıtlar: Kell'in "tempo ve ses hafif kayıyor"u; albümlerde (ön baskı, hakemsiz) valence/enerji/ses ilk
  parçalarda yüksek ve özgün sıra rastgeleden daha olası (d = 1,79), Sarroff & Casey (2012) ardışık çift ayırt etmede
  %22,6 (şans %20) [KAYNAKLI · I-171]; ZANAAT'taki gayriresmî tracklist analizi [KAYNAKLI · I-063]. Sonuç: eğri
  Lyraska'da **kullanıcının seçtiği hedef**, kanıtlı kural değil. [ÇIKARIM · I-176] Hipotez: EDM setlerinde enerji ve
  BPM yörüngesi öncesinde yükseliş olan tek bir tepe gösterir; B2'de Raveform mix seslerinden ölçülür (B1'de BPM
  eğimi DJ'e göre değişiyordu [ÖLÇÜLDÜ · I-112]). [HİPOTEZ · I-177]

### 2.2 Mix yapan insanların kuralları

Cunningham ve ark. (ISMIR 2006; görüşmeler + Art of the Mix istekleri): "tek kural: kural yok" ama ardından gevşek
öneriler: aynı sanatçı/türden art arda en çok iki (özel bağ yoksa); ardışık şarkılar tarzca tamamlayıcı ("çarpışmasın");
ilk şarkı iyi ama en iyi değil (dinleyiciyi tutsun, istediğini hemen vermesin); son şarkı özenle seçilir ("hatırlanan
odur"); ani değişim bazen "çalar saat gibi" iyidir; çok yavaş/sert/hüzünlü art arda gelmesin; mix uzunluğu kullanım
süresine uysun. [KAYNAKLI · I-162] Bunlar Lyraska'da doğrudan **kısıt ve ceza** olur: sanatçı tekrarı penceresi, tını
sıçrama cezası, ilk/son şarkı için ayrı puan, "bilerek kırılma" için küçük olasılık.

### 2.3 Akademik sistemler: ne yaptılar, nasıl değerlendirildiler

| Çalışma                                   | Seçim/sıralama yöntemi                                                     | Değerlendirme ve sonuç                                                                                                                                                                                    | Kaynak             |
| ----------------------------------------- | -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| Bittner ve ark. (Spotify, ISMIR 2017)     | Tempo, ton, tınıda en kısa Hamilton yolu                                   | 4 küratör, 48 çift: %64 iyi; kötünün ana nedeni ızgara; ton çatışması işaretlenmedi                                                                                                                       | [KAYNAKLI · I-019] |
| Vande Veire & De Bie (2018, DnB)          | Ton süzgeci → stil uzayında yakınlık → vokal → ritim                       | 18 dinleyici, 17'si stil-benzerlikli mix'i yeğledi                                                                                                                                                        | [KAYNAKLI · I-030] |
| DJ-MC (AAMAS 2015)                        | Pekiştirmeli öğrenme: şarkı ödülü + geçiş ödülü, 25 keşif + 25 sömürü      | 47 kişi (24 açgözlü, 23 DJ-MC), 50 × 60 sn: geçiş beğenisi DJ-MC'de anlamlı yüksek, şarkı beğenisi eşit                                                                                                   | [KAYNAKLI · I-163] |
| Kamehkhosh & Jannach (UMAP 2017)          | kNN, kNN + tür/tempo/enerji tutarlılığı, CAGH (popüler parçalar)           | 277 kişi: gizli (gerçek) parça %41 ilk sırada, CAGH %46 (fark anlamsız); bilinmeyen parçalarda gizli %43, CAGH %32; tutarlılık eklemek kNN'i %30 → %36; tempo tutarlılığı sanatçı tutarlılığından önemsiz | [KAYNAKLI · I-166] |
| Jannach ve ark. (UMAP 2016)               | Aynı aile + Echo Nest ticari çalma listesi                                 | Hepsi popüler parçalara yanlı; devamlar gerçek kullanıcılarınkinden farklı                                                                                                                                | [KAYNAKLI · I-167] |
| Vall ve ark. (2018, JKU/Pandora)          | Bağlam uzunluğu ve sıra denemeleri                                         | Önceki şarkılar yardımcı; **sıra** sonraki şarkı tahminini iyileştirmedi; popülerlik yanlılığı bağlam etkisini maskeler                                                                                   | [KAYNAKLI · I-165] |
| RecSys Challenge 2018 (TIST 2019)         | 1 M çalma listesi (ort. 66 parça); CF + gömme + sıralama topluluğu         | En iyi R-prec 0,224; rastgele verilmiş parçalar ilk parçalardan daha bilgilendirici (komşular benzer); ses özellikleri yalnızca yeniden sıralamada küçük katkı                                            | [KAYNAKLI · I-168] |
| DJ-AI (Sabancı, Audio Mostly 2025)        | Camelot aynı/komşu + ±2 BPM; çizgede en uzun uyumlu yol; MERT gömmeleri    | 20 kişi × 10 çift: DJ-AI %70,5 vs 10 sn crossfade                                                                                                                                                         | [KAYNAKLI · I-184] |
| Fedi (UBA tezi, 2024, İspanyolca)         | Öz-denetimli gömmeler (MERT vb.) + TSP sezgiselleri (en yakın komşu, tabu) | MERT'in ilk katmanı + en yakın komşu homojen listelerde özgün sıraya benzer; özgün listeler gömme uzaklık toplamını en aza indirmiyor                                                                     | [KAYNAKLI · I-183] |
| Klasikler (Pachet/Roy/Cazaly; Alghoniemy) | Kısıt tatmini; ağ akışı (dal-sınır, en kötü durumda üstel)                 | Yöntem makaleleri; dinleyici testi yok                                                                                                                                                                    | [KAYNAKLI · I-208] |
| Deezer Flow / Flow Moods (RecSys 2022)    | CF gömmeleri + ses analizi + küratör ruh hâli (6 kip)                      | Günde milyonlarca kullanıcı; çevrimdışı ölçüm sayısı yayımlanmadı                                                                                                                                         | [KAYNAKLI · I-169] |
| Spotify BaRT (RecSys 2018)                | Bağlamsal bandit + açıklama ("recsplanation")                              | Canlı trafikte "anlamlı" artış; sayı yok                                                                                                                                                                  | [KAYNAKLI · I-170] |

DJ-MC'nin anlamlılığı 8 kişilik alt örneklerin 250.000 kez yeniden örneklenmesiyle hesaplanmış; bu bağımsız gözlem
sayısını şişirir. Sonuç "geçiş tercihleri öğrenilebilir" yönünde ama etki büyüklüğü belirsiz. [ÇIKARIM · I-164]

**Ne öğreniyoruz?** (a) Bağlam (son birkaç şarkı) sonraki şarkı tahminini iyileştiriyor, ama "sıra" kendi başına tahmin
için değil **dinleme deneyimi** için önemli (Kell: karıştırılmış sıra tını açısından anlamlı kötü). (b) Küratör
testlerinde fark yaratan şey geçiş efektinden çok **hangi şarkının yanına hangisinin geldiği** (Vande Veire 17/18,
DJ-AI'da optimize listede kroma uzaklığı düşüyor). (c) Değerlendirmede aşinalık yanlılığı o kadar güçlü ki, Lyraska
kör testinde "tanıdık mı" sorusu her çifte eklenmeli.

### 2.4 Ticari sistemler: gerçekte ne yapıyorlar

| Ürün                                   | Seçim/sıralama                                                                                                                                                                                                          | Kaynak                    |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| DJ.Studio Harmonize (eski adı Automix) | **Yalnızca BPM ve ton**; enerji "öznel" diye dışlanmış; verilen listeyi sıralar, şarkı seçmez; "Solve" köprü parça arar; 20–30 benzer türde parça önerir; kilitli geçişler korunur                                      | [KAYNAKLI · I-172]        |
| Spotify Smart Reorder (Şubat 2026)     | Premium; listeyi BPM ve tona göre yeniden sıralar; elle sırayı siler                                                                                                                                                    | [KAYNAKLI · I-173]        |
| Spotify automix (2018 denemesi)        | DnB listesinde gelen parça intro'da ~16 vuruş önce, drop/cümle değişiminde mix, yoksa yankı çıkışı; **sıra seçimi açıklanmadı**; aynı çiftte aynı geçiş                                                                 | [KAYNAKLI · I-175]        |
| rekordbox 7 Track Suggestion           | Era (yıl + BPM), Mood (tür + BPM), Association (plak şirketi, besteci), Collection Radar (yerel "AI öğrenilmiş" müzikal özellik), Streaming Radar (sunucu); Related Tracks (eski kılavuz): BPM, ton, renk, puan, My Tag | [KAYNAKLI · I-174, I-204] |
| Mixxx Auto DJ                          | İçerik benzerliği yok: çalma sayısı ve son çalınmaya göre sıralı görünümden, en az çalınan %15 dilimden rastgele (`kLeastPreferredPercent = 15`); "ignore time" ayarı                                                   | [KAYNAKLI · I-192]        |
| MusicBee Auto-DJ                       | Sanatçı, kişisel puan, Last.fm puanı; benzer sanatçı Last.fm'den (internet); 15 şarkı (resmî sayfa açılmadı)                                                                                                            | [KAYNAKLI · I-197]        |
| Plex Sonic Analysis / Sonic Adventure  | Sunucuda sinir ağı, ~50 ağırlıklı parametre; "benzer = N boyutlu uzayda yakın"; iki parça arasında yol; ARM'de yok; yol algoritması yayımlanmamış                                                                       | [KAYNAKLI · I-187]        |
| Mixed In Key                           | Camelot hamleleri ve 1–10 Energy Level önerir                                                                                                                                                                           | [KAYNAKLI · I-022]        |
| Apple AutoMix, djay Automix AI         | Yöntem yayımlanmamış; djay "Match" sıradakini önerir                                                                                                                                                                    | [KAYNAKLI · I-013, I-007] |

Hiçbiri (a) kütüphane çapında seçim + (b) hedef eğri + (c) açıklama + (d) yerel öğrenmeyi birlikte sunmuyor; en yakını
rekordbox'ın Collection Radar'ı (yerel, ama kuralı kapalı) ve Plex (yerel gömme, yol). [ÇIKARIM · I-201]

## 3. Benzerlik ve uyum

### 3.1 Tını/stil gömmeleri: açık modeller ve lisans

| Model                              | Lisans                                                                                               | Lyraska'da yeri                                                             | Kaynak             |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- | ------------------ |
| MERT v1 (95M, 330M)                | Ağırlık CC-BY-NC-4.0                                                                                 | Yalnızca yerel paket (ticari olmayan); programa derlenmez                   | [KAYNAKLI · I-180] |
| MuQ / MuQ-MuLan (Tencent)          | Kod MIT, ağırlık CC-BY-NC 4.0                                                                        | Yerel paket                                                                 | [KAYNAKLI · I-180] |
| Essentia (Discogs-EffNet, MusiCNN) | CC BY-NC-SA 4.0 (ticari lisans istekle)                                                              | Yerel paket; Discogs400 türlerinde J-pop/K-pop var, **Türkçe ve anime yok** | [KAYNAKLI · I-180] |
| LAION CLAP                         | Depo LICENSE dosyası CC0 1.0; ağırlıkların ayrı notu doğrulanamadı; eğitim verisi çoğunlukla telifli | Lisans netleşirse programa; aksi hâlde yerel paket                          | [KAYNAKLI · I-181] |
| OpenL3, CLaMP 3                    | MIT (kod; OpenL3 ağırlıkları Essentia dağıtımında NC)                                                | Doğrulanacak                                                                | [KAYNAKLI · I-181] |
| bliss-rs (Rust)                    | GPL-3.0-only; model değil, elle özellik                                                              | Fikir ve kod uyumlu (bkz. §5)                                               | [KAYNAKLI · I-182] |

CPU hızı: hiçbir model kartında doğrulanmış sayı bulamadım; ölçülmeden söz verilmez (Bilmediklerim). Türk müziği ve
anime türlerinde başarı: hiçbir açık modelin karnesi yok; Discogs taksonomisinde Türkçe etiket bile yok. Bu yüzden
**önce Lyraska'nın kendi 32 bant karelerinden** türetilen bir tını vektörü (F2) ölçülmeli; gömme modeli ancak bu
vektör karnede yetersiz kalırsa ve yerel pakette denenir. [ÇIKARIM · I-185] [HİPOTEZ · I-186]

### 3.2 Tempo ve tonun gerçek ağırlığı

- Tını > tempo > ton sıralaması üç bağımsız kaynakta tutarlı: Kell 2013 (DJ setlerinde tını belirleyici, ton
  birincil değil), Vande Veire (stil benzerliği 17/18), Kamehkhosh (tempo tutarlılığı kullanıcı için sanatçı/tema
  tutarlılığından az önemli). [KAYNAKLI · I-161, I-030, I-166] Bittner'in küratörleri ton çatışmasını hiç
  işaretlemedi [KAYNAKLI · I-019]; DJ'ler tonu %2,5 kaydırıyor [KAYNAKLI · I-043].
- Ton uyumunu Camelot etiketinden daha iyi ölçen yol var: Gebhardt ve ark. (DAFx 2015, Applied Sciences 2016)
  pürüzlülük (roughness) ve perde ortaklığından hesaplanan uyumun, ticari ton eşlemeli sisteme göre dinleyicilerce
  yeğlendiğini ve az sayıda kısmi ile hesaplanan pürüzlülüğün eğitimli dinleyicilerin uyum/hoşluk puanını güvenilir
  yordadığını bildiriyor (±6 yarım ton, 1/8 adım arama; tam metin açılamadı). [KAYNAKLI · I-178] Lyraska'da kroma
  zaten saklı; **kroma ilintisi + Camelot komşuluğu** yumuşak puan olarak başlar (ZANAAT §7 madde 5), pürüzlülük
  sonraki adım.
- EDM'de ton etiketinin kendisi kaygan: Faraldo'nun tezi (UPF, 2017) majör/minör ikili ayrımının bazı alt türlerde
  uygunsuz olduğunu, EDM'nin ağırlıkla minör ve frigyen/aeol ayrımına muhtaç olduğunu, 2.000+ parçalık derlemde
  "amodal" parçaların bulunduğunu yazıyor. [KAYNAKLI · I-179] Türkçe şarkılarda makam sorunu buna eklenir (YOL
  §10). Ton puanı **güvenle çarpılır**; güven düşükse sıfır etki.
- Geçişle kesişme [ÇIKARIM · I-185]: seçici, çiftin geçiş zorluğunu bilmeli: tempo farkı > %6 (oktav sonrası), iki
  parçadan birinde ölçü güveni düşük, iki parçada da vokal yoğun, LUFS farkı büyük → "zor çift" cezası. Zor çift
  yasak değil (DJ'ler bilerek kırar), ama hedef eğride kırılma istenen yere (nefes, bölüm sonu) kaydırılır.

### 3.3 Çeşitlilik–tutarlılık ve tekrar

- RecSys 2018'de komşu parçaların benzerliği o kadar güçlü ki rastgele örneklenmiş parçalar ilk parçalardan daha çok
  bilgi veriyor [KAYNAKLI · I-168]; Kell'in Median/Equal-step sezgiselleri de "adımları eşit tut, sona doğru
  sürüklenme" diyor [KAYNAKLI · I-161]. Yani **tutarlılık yerel** (komşular yakın), **çeşitlilik küresel** (set
  başından sonuna yol alsın) kurulmalı; bu, Kell'in Equal-step'inin ve Bittner'in Hamilton yolunun ortak ruhu.
- Tekrar ve aşinalık için §1.3: iki ölçekli ceza + keşif oranı. [ÇIKARIM · I-207]

## 4. Değerlendirme: tek dinleyiciyle set kalitesi

- **Çevrimdışı ölçüt ≠ dinleyici yargısı.** Rossetti ve ark. (RecSys 2016) aynı kullanıcılarla çevrimdışı doğruluk
  sıralamasının çevrimiçi sonuçla açıkça çeliştiğini gösterdi [KAYNAKLI · I-188]; Kamehkhosh & Jannach'ta çevrimdışı
  iyi olan yöntemler kullanıcıda da iyiydi ama aşinalık yanlılığı sonucu şişiriyordu [KAYNAKLI · I-166].
- **Güç hesabı (binom, tek yönlü α = 0,05):** 20 kör çiftte anlamlılık için 15/20 gerekir; gerçek tercih %75 ise bunu
  yakalama gücü 0,62, %65 ise 0,25. %80 güç için %75'te 23 çift, %65'te 69 çift. 30 çift %75'te 0,89 güç verir.
  [HESAPLANDI · I-152]
- **Tasarım önerisi** [ÇIKARIM · I-189]: N-of-1 (tek denek) deneylerinin ilkeleri: rastgele sıra, çapraz geçiş, en az
  üç döngü, taşıma etkisine dikkat [KAYNAKLI · I-190]. Lyraska'da: aynı başlangıç şarkısından iki seçici (A: sabit
  ağırlık, B: öğrenen / ya da B: rastgele-tempo-penceresi) 6'şar şarkılık kısa setler üretir; sahibi hangisinin "elle
  seçilmiş gibi" olduğunu söyler; her çifte "şarkıları tanıyor muydun?" sorusu eklenir (aşinalık yanlılığı
  ayrıştırılır); 30 çift, iki ayrı günde 15'er; mevcut Kör test (ABX) aracı çift karşılaştırma kipiyle yeniden
  kullanılır. Yalnızca **setin seçimi** sınanır: geçiş her iki kolda aynı (düz ya da aynı stil), yoksa geçiş kalitesi
  seçimle karışır.
- **Vekil ölçütler** (çevrimdışı, CI'da sentetik kütüphaneyle): ardışık tını uzaklığının ortalaması ve en büyüğü,
  tempo penceresi ihlali sayısı, hedef eğriye uyum (enerji yörüngesinin korelasyonu), sanatçı tekrar sayısı, keşif
  oranı, zor çift sayısı. Bunlar sahibinin tercihine karşı doğrulanmadan "kalite" sayılmaz. [HİPOTEZ · I-191]

## 5. GitHub ve forumlardan öğrenilenler

**Depolar (kod okundu, yalnızca README değil):**

- **bliss-rs** (Polochon-street; Rust; GPL-3.0-only; 0.13.0): şarkıdan ~20+ boyutlu elle özellik (tempo, sıfır
  geçiş, tını, ses, kroma); Version2 ağırlıklarında tempo 0,25 ("vuruş izleyici başlangıcı az müzikte güvenilmez"),
  kroma toplamda ~3 boyut ağırlığında; `symphonia` ile çözme (ffmpeg'siz, %5–10 yavaş); `song_to_song`
  (zincir), `closest_to_songs` (gruba en yakın; önerilen metrik genişletilmiş izolasyon ormanı), `dedup_playlist`,
  Mahalanobis ağırlıklar; `bliss-metric-learning` üçlü anketle ("üçünden en farklısı", ~200 tur) Mahalanobis
  matrisi öğreniyor, yazarı "deneysel, kısmen çalışıyor" diyor; kullanıcı ölçümü yok. MPD için `blissify` ile
  gerçek kullanıcıları var. [KAYNAKLI · I-182] Lyraska'ya en yakın açık proje (Rust + symphonia + GPL): fikir ve
  gerekirse kod uyumlu; ama Lyraska'nın analizinde zaten daha zengin özellik var. [ÇIKARIM · I-198]
- **Mixxx** (`autodjcratesdao.cpp`): seçim tamamen çalma geçmişine dayalı (az çalınan %15 dilimden rastgele, son
  çalınma); içerik benzerliği yok; Auto DJ'nin vuruş eşlemesi yıllardır istenen konu [KAYNAKLI · I-192, I-002].
- **lenvdv/dnb-autodj-3** (AGPL-3.0; 23 yıldız, 2 commit; bakımsız): seçim mantığı K-01 makalesinde (ton → stil →
  vokal → ritim); kod `src/autodj/` altında, ağ kısıtı nedeniyle dosyaları tek tek okuyamadım. [KAYNAKLI · I-193]
- **RecSys 2018 kazananları** (vl6, hello world!, Avito…): kodları açık (TIST makalesi tablo 2–3'te bağlantılar);
  hepsi CF + topluluk; ses yalnızca yeniden sıralama. Lyraska'nın tek kullanıcılı, çalma listesi fakir ortamında CF
  işe yaramaz; ders yöntem değil ölçümdür (rastgele parçalar > ilk parçalar). [KAYNAKLI · I-168]
- **mir-aidj** depoları: B1'de kullanıldı (Raveform); seçimle ilgili kod yok. [KAYNAKLI · I-048]

**Forumlar ve kullanıcı deneyimi** (hepsi (e) ya da (d) sınıfı; örüntü olarak okunmalı):

- VirtualDJ forumu (2014, uzun iplik): "çok otomatik ama iyi karıştırmıyor"; downbeat tam oturmalı; POI işaretleri
  güvensiz; düğün DJ'leri "kolay ve hızlı kurulan" basit araç istiyor; **şarkı seçimi ana şikâyet değil**, "zamanlama
  ve seçim yine DJ'in işi" deniyor. [KAYNAKLI · I-194]
- DJ TechTools'un Spotify automix denemesi (2018): geçişler çoğu dinleyiciye canlı DJ gibi gelebilir, "efsanevi çift
  drop yok"; sıra seçimi görünmüyor. [KAYNAKLI · I-175]
- Tüketici basını (2025): djay Automix parti denemesinde "derin hayal kırıklığı", insan DJ daha iyi (tek yazar, tek
  deneme). [KAYNAKLI · I-195]
- DJ.Studio geri bildirim panosu: "rekordbox listemden belirli süreye ~40 uyumlu parça seç" isteği "yapılıyor"
  durumunda: **şarkı seçimi otomasyonu** talep görüyor, mevcut araçlar yalnızca sıralıyor. [KAYNAKLI · I-196]
- Plex forumu: Sonic Adventure 10 bin parçanın altında "iyi sonuç vermiyor" (tek kullanıcı anekdotu). [KAYNAKLI · I-187]
- **Sapma:** Reddit (r/DJs, r/Beatmatch, r/Mixxx), Mixxx Discourse ve Hacker News bu oturumun ağından açılamadı
  (engel/403); arama motoru üzerinden de Reddit sonucu dönmedi. Bu yüzden forum kanıtı VirtualDJ, Plex, DJ.Studio
  panoları ve basınla sınırlı; Reddit örüntüsü **bulamadım** (yok değil).

## 6. Dillere göre tarama

| Dil        | Arama dizgileri (özet)                                    | Bulunan                                                                                                                                                                                      | Okuma      |
| ---------- | --------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| İngilizce  | playlist sequencing, skip behavior, next-track, automix…  | Bu belgenin omurgası (ISMIR, RecSys, UMAP, TIST, PLOS ONE, AAMAS, WWW)                                                                                                                       | tam/kısmi  |
| İspanyolca | generación de playlists, secuenciamiento, tesis, MTG      | Fedi (UBA 2024): MERT + TSP sezgiselleri; Faraldo (UPF 2017, İngilizce tez): EDM tonalitesi; USM 2012 ve UMA 2018 tezleri (yalnız kayıt)                                                     | tam/kısmi  |
| Portekizce | geração automática de playlists, SBCM, dissertação        | UFMG Almeida (ROPE/STRAW: heterojen ama yumuşak geçişli listeler), UFCG (DJ'lerle görüşme); SBCM'de doğrudan sıralama makalesi bulamadım                                                     | özet       |
| Rusça      | Моя волна, рекомендации, плейлист, диссертация            | Yandex mühendislik yazıları (çevrimdışı öneri; Yambda veri seti), basın; hakemli tez bulamadım (SPbGU kurs projesi var)                                                                      | tam (Habr) |
| Almanca    | Playlist-Generierung, Übergänge, Hörerstudie              | Yerli kaynak yok; Alman/Avusturyalı gruplar (Jannach, Schedl/Vall, Knees) İngilizce yayımlıyor, onlar okundu                                                                                 | —          |
| Fransızca  | génération de playlists, Deezer, IRCAM                    | Deezer'in yayını İngilizce (Flow Moods); Fransızca tez bulamadım                                                                                                                             | —          |
| Japonca    | 自動DJ, 選曲, 曲順, プレイリスト生成                      | Hirai MusicMixer (İngilizce), Ishizaki (İngilizce); Japonca makale: Hidaka (Chūō, 2013) çalma süresi uyarlaması (sıra değil); SIGMUS'ta seçim-sıralama makalesi bulamadım [KAYNAKLI · I-206] | özet       |
| Korece     | 플레이리스트 자동 생성, 곡 순서, DJ 믹스                  | KAIST (Kim/Nam) İngilizce; Korece hakemli bulamadım                                                                                                                                          | —          |
| Çince      | 歌单续写, 曲序, 自动DJ, 选曲                              | Çince hakemli bulamadım; aramalar İngilizce makalelere döndü                                                                                                                                 | —          |
| Türkçe     | otomatik çalma listesi, şarkı sıralaması, DJ set, YÖK tez | KORAL (makam/usul benzerliğiyle fasıl listesi, 2018, tasarım yazısı); öneri sistemi tezleri var, sıralama/DJ seti yok                                                                        | özet       |

[ÇIKARIM · I-199] [KAYNAKLI · I-183, I-200, I-158]

## 7. Lyraska için mimari önerisi

Her adımın kanıt düzeyi yanında; (D) depoda doğrulandı, (K) kaynaklı, (H) hipotez.

### 7.1 Sinyaller (toplanacak veri)

| Sinyal                                                                           | Nereden                                                                                    | Kanıt                                               |
| -------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ | --------------------------------------------------- |
| Dinleme günlüğü (süre, bitiş nedeni, bağlam, saat)                               | Yeni tablo `plays` (storage.rs göçü, sona eklenir); yalnızca yerel; Ayarlar'dan sıfırlanır | (K) I-142, I-143, I-145, I-159; (D) bugün yok I-205 |
| Açık geri bildirim (beğen / beğenme / bir daha çalma)                            | İsteğe bağlı düğme; ayrı sütun                                                             | (K) I-144                                           |
| Çalma listesi üyeliği                                                            | Var                                                                                        | (K) I-168 (zayıf, seyrek)                           |
| Tını vektörü                                                                     | 32 bant karelerden (F2); gerekirse yerel paket gömme                                       | (K) I-161, I-030; (H) I-186                         |
| Tempo + oktav, ton + güven, enerji imzası, LUFS, drop, vokal vekili, ölçü güveni | Var (DJ kartı F1)                                                                          | (D)                                                 |
| Sanatçı/albüm/tür etiketi, yıl                                                   | Tür ve yıl taramada okunmalı (K10)                                                         | (K) I-162, I-174                                    |

### 7.2 Model: açıklanabilir puan + yavaş öğrenen ağırlıklar (ikisi birden)

Puan toplamsaldır ki her seçim Türkçe açıklanabilsin ("124 BPM, tını yakın, 8A → 9A, enerji yükseliyor, 3 haftadır
çalmadın"):

- **Çift puanı** p(a → b) = w_t·tını_yakınlığı + w_b·tempo_penceresi (oktavdan bağımsız, %6 içinde tam, dışında hızla
  düşen) + w_k·ton_puanı × ton_güveni (kroma ilintisi + Camelot komşuluğu) + w_e·enerji_sürekliliği − zor_çift_cezası
  (ölçü güveni düşük, vokal çakışması, LUFS sıçraması). [KAYNAKLI · I-161, I-178] [ÇIKARIM · I-185]
- **Şarkı puanı** s(b | bağlam) = tercih_tahmini(b) + hedef_eğriye_uyum(b, konum) − tekrar_cezası(b) −
  sanatçı_tekrarı − keşif_dengesi. Tercih tahmini özellik düzeyinde (lojistik ya da Beta-ağırlıklı k-NN: benzer tınılı
  şarkıların tam dinleme/atlama oranı), şarkı düzeyinde yalnızca yeterli gözlem varsa. [ÇIKARIM · I-156, I-207]
- **Ağırlıklar**: başlangıçta sabit ve kanıta göre (tını > tempo > ton); günlük biriktikçe **ikili karşılaştırma**
  (hangi çift tam dinlendi, hangisi atlandı) üzerinden Bayesçi güncelleme; Spotify BaRT'ın "keşfet, sömür, açıkla"
  çerçevesi yerel ve küçük ölçekte (ε-açgözlü keşif: setin keşif oranı kadar). [KAYNAKLI · I-170, I-163]
  Öğrenen kısım kapatılabilir ve sıfırlanabilir; açıklama hep görünür.

### 7.3 Arama

- Adaylar tempo penceresi ve "son N dakikada çalınmadı" ile budanır; 656'da yönlü çift sayısı 429.680, 40.000'de
  1,6 milyar: tam çizge kurulmaz. Işın araması (genişlik 32, 60 şarkılık set) 40.000'de en çok 76,8 milyon puanlama;
  puan hesabı vektör işlemi olduğundan saniyeler mertebesi (ölçülecek). [HESAPLANDI · I-155]
- Amaç: ∑ çift puanı + ∑ şarkı puanı; Kell'in Equal-step dersiyle adım tutarlılığı ödüllendirilir, "ilk şarkıya
  benzerlik"e göre sıralama yapılmaz. [KAYNAKLI · I-161] İlk ve son şarkı için ayrı ölçüt (Cunningham). [KAYNAKLI · I-162]
- Kullanıcı kilitleri (DJ.Studio gibi) ve "sıradakini değiştir" yeniden arama tetikler. [KAYNAKLI · I-172]

### 7.4 Adımlar, kabul ve öldürme ölçütleri

| #   | Adım                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Makine                                   | Kabul                                                                                                 | Öldürme                                                                                                          |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | ----------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| S1  | Dinleme günlüğü (göç + kayıt + sıfırla)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Bulut (Rust, test)                       | Testler; günlük boyutu yılda < 1 MB; telemetri yok (check:rules)                                      | —                                                                                                                |
| S2  | Tür/yıl etiketi taramada (K10) + DJ kartı seçim alanları (F1)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Bulut                                    | 656 şarkıda kart < 100 ms                                                                             | —                                                                                                                |
| S3  | Tını vektörü v1 (32 bant istatistikleri) + karne — **ölçüldü, red (12 Kasım 2026)**: 107 boyut (`analysis/timbre.rs`), GTZAN fault-filtered (Kereliuk/Sturm 443/197/290) k-NN %48,6 (%95 GA 43,1–54,5); rastgele 10 kat %66,1 (sızıntılı, kabule girmez); taban (bant ortalaması) %35,2, MFCC referansı %41,4; ürünün tını terimi 0 kalır; `docs/arastirma/tini-olcum/` → S3b (13 Kasım): GTZAN'da LAION-CLAP %86,6 kabul (üst sınır: sızıntı dışlanamadı) → **S3c sızıntısız (13 Kasım, ön kayıt `fbfbcf2`)**: 2023-06 sonrası 560 Jamendo parçası, sanatçıya göre bölme, 8 tür: CLAP %66,7 (GA 59,4–73,3) **sınırda kabul** (Holm'a dayanıklı değil), tam kapsama pencereleriyle %75,6; PANNs %59,4, EffNet %49,4, MERT %47,2 red; "aynı alt tür komşu" (12 alt tür, sanatçı dışarıda) CLAP %50,9 < %70 → **kısmi kabul**; öneri CLAP, `w1-tam`, karma fp16; `docs/arastirma/tini-olcum/S3C-SONUC.md` | Bulut (GTZAN ~1,5 GB)                    | GTZAN k-NN tür isabeti ≥ %60 (şans %10); sahibinin 100 etiketli şarkısında "aynı alt tür" komşu ≥ %70 | Altındaysa S3b: yerel paket gömme (MERT/MuQ/Essentia) ölçülür; o da olmazsa seçici tempo + ton + enerjiyle kalır |
| S4  | Sessiz seçici v1: sabit ağırlık, ışın araması, açıklama, kilit — **yapıldı (11 Kasım 2026, incelemeden sonra yeniden ölçüldü)**: 300 şarkıda korelasyon 0,982–0,993 (4 eğri × 3 tohum), art arda sanatçı 0, zor çift 0/290 (%0); **zor sentetik kütüphane** (72 şarkı, 4 tempo kümesi, LUFS −20…−6, ton güveni karışık; 6 tohum × 16 şarkı) zor çift 6/90 (%6,7), LUFS sıçraması 0/90; tempo ve zor çift terimi sıfırlanmış "bozuk seçici" 36/90 ve 24/90 (test onu yakalar); 40 000 şarkıda 60'lık set 1,24 sn (test profili, bulut), korelasyon 0,998; tını terimi 0 (S3 yok); `library/selector/`                                                                                                                                                                                                                                                                                                    | Bulut (sentetik kütüphane testleri)      | Sentetik sette hedef eğriye korelasyon ≥ 0,8; sanatçı tekrarı 0; zor çift ≤ %10                       | —                                                                                                                |
| S5  | Sahibinin kör testi M4b-seçim: 30 çift, iki gün, "tanıyor muydun" sorusu                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Sahibinin bilgisayarı (gerçek kütüphane) | ≥ 20/30 seçici yeğlenir (rastgele-tempo-penceresine karşı)                                            | < 15/30 ise ağırlıklar yerine önce tını vektörü sorgulanır (S3 karnesi)                                          |
| S6  | Öğrenen ağırlıklar (günlükten)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Bulut (kod) + sahibi (8 hafta kullanım)  | 8 hafta sonra kör testte öğrenen ≥ 20/30 sabit ağırlığa karşı                                         | Fark yoksa öğrenen kısım kapalı kalır, günlük yalnızca tekrar cezası için [HİPOTEZ · I-202]                      |
| S7  | Geçişle birleşme (F4/F5): zor çift cezası P2 ölçüm aracının çıktısıyla. **Hafif ön denetim yapıldı (12 Kasım 2026, `docs/dj/S7-ON-DENETIM.md`):** çift planlayıcının `alignment_block`'uyla sınanır, güvenli geçişe düşecek çifte 0,2 ceza, açılışa tohumlu çeşitlilik payı 0,5 (ölçümle seçildi); GTZAN satırlarından kurulan kütüphanelerde güvenli geçiş %61,2 → %0 ve %78,4 → %0,7, korelasyon ≥ 0,96; M2 (çizilip ölçülen geçiş) henüz yok                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Bulut                                    | Planlanan çiftlerin ≥ %90'ı M2 eşiğini geçer                                                          | —                                                                                                                |

GPU hiçbir adımda gerekmez; S3b'deki gömme çıkarımı sahibinin CPU'sunda bir kez ve düşük öncelikle (hız önce
ölçülür). Bulutta 4 çekirdek; Rust/TS ve GTZAN ölçümü uygun; dinleme testleri yalnızca sahibinde.

### 7.5 Lisans

Programa: yalnızca kendi kod ve özellikler (GPL uyumlu); bliss-rs GPL-3.0 (uyumlu, gerekirse). Yerel pakete: MERT,
MuQ, Essentia (ticari olmayan). CLAP ağırlık lisansı netleşmeden programa girmez. [KAYNAKLI · I-180, I-181, I-182]

## 8. Sahibine sorulacak kararlar (seçenek + öneri)

| #    | Karar                                            | Seçenekler                                                                                                                     | Önerim                                                |
| ---- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------- |
| S-K1 | Dinleme günlüğü tutulsun mu, ne kadar ayrıntıyla | (a) yok; (b) süre + bitiş nedeni + bağlam + saat (öneri); (c) b + açık beğen/beğenme düğmesi                                   | **(c)**: yerel, sıfırlanabilir; düğmeler isteğe bağlı |
| S-K2 | Hedef eğri                                       | (a) sabit "ısınma → zirve → iniş"; (b) kullanıcı seçer (düz / yükselen / dalga / zirve-ortada), varsayılan "yükselen tek tepe" | **(b)**: eğri kanıtsız, hipotez olarak sınanır        |
| S-K3 | Tını gömme modeli                                | (a) yalnızca kendi 32 bant vektörü; (b) a + yerel pakette MERT/MuQ denemesi (ölçülerek)                                        | **(b)**, ama önce (a)'nın karnesi                     |
| S-K4 | Keşif oranı varsayılanı                          | %0 / %15 / %30                                                                                                                 | **%15**, kaydırıcıyla                                 |
| S-K5 | Kör testin boyu                                  | 20 çift tek gün / 30 çift iki gün                                                                                              | **30 çift iki gün** (güç 0,89 vs 0,62)                |
| S-K6 | Öğrenen ağırlık                                  | (a) hiç; (b) kapatılabilir, açıklaması görünür (öneri)                                                                         | **(b)**; 8 haftalık ölçümle kalır ya da kapanır       |

**Kararlar (11 Kasım 2026; sahibi vizyon kararlarını Claude'a bıraktı: "halüsinasyon görmeden Lyraska'nın vizyonu için
sen karar ver"):** altısı da önerildiği gibi. S-K1 (c): dinleme günlüğü yerel ve sıfırlanabilir, beğen/beğenme
düğmeleri isteğe bağlı (S1 yapıldı: günlük ve silme; düğme sonra). S-K2 (b): kullanıcı seçer, varsayılan "yükselen
tek tepe". S-K3 (b): önce kendi 32 bant vektörünün karnesi (S3), yerel paket gömmesi yalnızca karne yetmezse. S-K4:
keşif %15, kaydırıcıyla. S-K5: 30 çift, iki gün. S-K6 (b): öğrenen ağırlık kapatılabilir, açıklaması görünür.

**S1/S6 notu (12 Kasım 2026, DURUM sapma 9 kapandı):** dinleme günlüğü şarkıyı Otomatik DJ'in seçtiğini ayırır:
`start_reason` 6 = `AutoDj` (göç yok; kod tamsayı, sona eklendi). DJ setinin şarkısı sıra ilerleyince (boşluksuz,
planlı ya da çekirdeğin kendiliğinden açışı), "Sonraki"yle ya da setin başında açılırsa `AutoDj`; kullanıcının sete
eklediği şarkı `Queue`/`Next`, setten bir şarkıya kendisinin tıklaması `Picked`, "Önceki" `Previous`. Şarkı başına
özette `auto_dj` sayısı ayrı durur; bu dinlemeler çalınma, tam dinleme, atlama ve son çalınma sayılarına girer
(tekrar cezası, özellik kartı, Ayarlar'daki sayı). **S6 bunu kullanmalı:** tercih öğrenmesi `AutoDj` dinlemelerini
"kullanıcı bunu seçti" diye saymamalı (yoksa DJ kendi seçimini geri besler); DJ şarkısının erken atlanması ise
olumsuz sinyal olarak kullanılabilir. Bilinmeyen kod (gelecek sürüm) da `auto_dj`'ye sayılır. Bugünkü seçici bu
ayrımı kullanmıyor; davranış değişmedi. Sınır: kaldığı yerden sürdürmede işaretler kaydedilmez (sürdürülen set
kullanıcının sırası sayılır).

## 9. Bilmediklerim ve yanılabileceğim yerler

| Konu                                                              | Neden bilmiyorum                                             | Etkisi                                | Nasıl kapanır                                               |
| ----------------------------------------------------------------- | ------------------------------------------------------------ | ------------------------------------- | ----------------------------------------------------------- |
| Set boyu enerji eğrisi                                            | DJ setlerinde hakemli ölçüm bulamadım                        | Hedef eğri kanıtsız                   | B2'de Raveform mix seslerinden enerji yörüngesi             |
| Gömme modellerinin CPU hızı ve Türkçe/anime başarısı              | Hiçbir model kartında sayı yok; Discogs'ta Türkçe etiket yok | S3b kararı                            | Sahibinin bilgisayarında 20 şarkılık hız ve komşuluk ölçümü |
| Pachet & Roy 2008'in sayıları                                     | PDF yazı tipi kodlaması okunamadı, OCR aracı yok             | "Hit tahmini zayıf" iddiası özetten   | Metni başka kaynaktan açmak                                 |
| Gebhardt'ın dinleyici sayısı ve etki büyüklüğü                    | MDPI sayfası 403 verdi                                       | Pürüzlülük puanının önceliği          | Tam metin                                                   |
| Reddit/HN/Mixxx forumu örüntüsü                                   | Ağ engeli                                                    | Forum kanıtı dar                      | Sahibinin bilgisayarında yerel oturum tarayabilir           |
| Kullanıcının gerçek dinleme hacmi                                 | Günlük yok; 4,5 dk ve 60 dk/gün varsayım                     | Öğrenme hızı tahmini                  | S1'den 4 hafta sonra ölçülür                                |
| Aşinalık yanlılığının sahibindeki büyüklüğü                       | Tek kişi; literatür toplu                                    | Kör test yorumu                       | Her çifte "tanıyor muydun" sorusu                           |
| DJ-MC'nin gerçek etkisi                                           | 8 kişilik yeniden örnekleme ile anlamlılık                   | "Geçiş tercihi öğrenilir" güveni orta | Kendi S6 ölçümü                                             |
| Ticari sistemlerin iç yöntemi (Collection Radar, Plex yolu, djay) | Yayımlanmamış                                                | Karşılaştırma tablosu eksik           | Gerekirse programlar gözlenir                               |
| lenvdv kodunun seçim ayrıntısı                                    | Dosyalar ağ kısıtıyla okunamadı; makale okundu               | Küçük                                 | Yerel oturumda klonlama                                     |

## 10. Çürütme turu (en güçlü 5 sonuç)

1. **"Seçimde en büyük kaldıraç tını benzerliği."** [KAYNAKLI · I-161] _Karşı kanıt:_ Kell'in tını vektörü Echo Nest ve
   Marsyas'ın kaba tınısı; "benzer tını" ile "aynı alt tür" karışıyor olabilir; Vande Veire tek tür (DnB); Kamehkhosh
   tempo homojen listesinde kullanıcıların başka bir temayı (tür) algıladığını buldu, yani tempo önemsiz değil
   algılanmıyor olabilir. _Sonuç:_ **çürütülemedi** ama "tını" burada "alt tür/stil yakınlığı" diye okunmalı; Lyraska'nın
   32 bant vektörünün bunu yakalayıp yakalamadığı S3 karnesine bağlı. _S3 karnesi (12 Kasım 2026):_ eşiği tutmadı (ölçülen GTZAN tür isabeti; alt tür ölçülmedi);
   fault-filtered GTZAN %48,6 < %60, aynı enstrümantasyonlu türler (blues–caz, hiphop–pop–reggae) karışıyor → S3b.
2. **"Enerji eğrisi kanıtsız."** [ÇIKARIM · I-176] _Karşı kanıt:_ Kell "tempo ve ses set boyunca hafif kayıyor" diyor,
   Raveform'da BPM eğimi DJ'e göre değişiyor [ÖLÇÜLDÜ · I-112]; albümlerde başlangıç enerjisi yüksek. _Sonuç:_ "ölçülmüş
   hakemli kanıt yok" **doğru kalıyor**; ama "eğri yok" demek değil: hipotez B2'de sınanacak.
3. **"Tek kullanıcıda şarkı düzeyinde öğrenme yıllar alır."** [HESAPLANDI · I-154] _Karşı kanıt:_ dinleme eşit dağılmaz;
   favoriler çok, kuyruk hiç dinlenmez (Yambda'da %90 parça < 100 dinleme); favoriler için yeterli gözlem hızla birikir.
   _Sonuç:_ **kısmen çürütüldü**: favoriler için şarkı düzeyi erken güvenilir, kuyruk için özellik düzeyi şart. Mimari
   zaten ikisini birlikte kullanıyor.
4. **"Ton yumuşak puan, ağırlığı küçük."** [ÇIKARIM · I-185] _Karşı kanıt:_ Gebhardt'ta ton/uyum farkı dinleyicilerce
   duyuluyor; DJ-AI'da Camelot sert süzgeç + MERT 20 kişide %70,5 yeğlendi (ama karşılaştırma düz crossfade'le,
   süzgeçsiz seçiciyle değil); uzun örtüşmede ton çatışması belirginleşir [KAYNAKLI · I-057]. _Sonuç:_ **çürütülemedi**;
   ağırlık örtüşme uzunluğuna bağlı olmalı (uzun örtüşme → ton ağırlığı artar). Bu, önceki belgenin iddiasını inceltir.
5. **"30 çiftlik kör test yeterli."** [HESAPLANDI · I-152] _Karşı kanıt:_ güç hesabı çiftlerin bağımsız olduğunu
   varsayıyor; aynı başlangıç şarkısından üretilen çiftler ve aynı günün ruh hâli bağımlılık yaratır; aşinalık
   yanlılığı sonucu şişirebilir. _Sonuç:_ **zayıfladı**: 30 çift alt sınır; iki gün, farklı başlangıçlar ve tanıdıklık
   sorusu şart; sonuç yine n = 1'dir, genellenmez.
