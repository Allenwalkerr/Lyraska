# Şarkı haritası şeridi: teşhis ve üç taslak (13 Kasım 2026)

Proje sahibi alttaki şeridi ekran görüntüsüyle "çok yavan" buldu. Bu klasör geçicidir: sahibi bir taslağı seçince o
taslak ayrı bir işte varsayılan olur, bu klasör, geliştirme bayrağı ve öbür taslaklar silinir.

## Bugünkü şerit ne çiziyor

`src/components/SeekBar.tsx` (`SongMapTrack`), DOM + CSS (`global.css`, `.songmap*`), 50 px yükseklik, üstünde 26 px
etiket payı. Veri `PlayerScreen` → `timelineLayout` (`lib/timeline.ts`): çekirdeğin şarkı haritasından (`song_map`).

- **Bloklar:** her bölüm (`sections`, Foote yeniliği) yuvarlatılmış bir dikdörtgen; **yükseklik** bölümün
  _ortalama_ enerjisi (%30 + %70·enerji), **renk** bölümün etiketi mod 4 (`--sky-theme-0…3`: gece göğünün o
  bölümdeki teması). Bloklar arasında 3 px boşluk; görüntüdeki "ince dikey çubuklar" bu boşluklar ve kısa bölümler.
- **Elmas + "DROP":** güveni ≥ 0,6 olan her drop (`confidentDrops`) için turuncu (`--accent`) elmas ve üstünde
  "DROP" yazısı; yazılar yalnızca %7'den yakınsa birleşir (`dropLabels`). Güveni 0,6 ile 1 arasındaki droplar
  **aynı ağırlıkta** çizilir.
- **Çalınan / kalan:** aynı bloklar iki kez; kalan kısım %30 opaklık, çalınan kısım `clip-path` ile kırpılmış tam renk.
- **Konum:** beyaz 2 px çizgi + üstte nokta (`seekbar__thumb`).
- Kullanılmayan veri: saniyede bir **enerji eğrisi** (`energy`), **ölçü başları** (`downbeats`), drop **güveni**.

## Neden yavan

1. **Şekilsizlik:** enerji eğrisi var ama bölüm ortalamasına indiriliyor; şarkının nefesi (yükseliş, drop, sakinleşme)
   düz basamaklara dönüşüyor. Bütün bloklar aynı yuvarlak köşeli kutu.
2. **Rengin anlamı okunmuyor:** renk "bölüm etiketi mod 4"; yan yana pembe/yeşil/mavi/kahve rastgele görünüyor.
   Kalan kısımda %30 opaklık hepsini çamur rengine çeviriyor.
3. **Hiyerarşi yok:** 8–9 "DROP" yazısı ve elması aynı boyda, aynı parlaklıkta; şeridin en güçlü öğesi tekrar eden
   bir kelime. Güven bilgisi (0,65 ile 1,0 arası) gösterime yansımıyor.
4. **Ritim yok:** ölçü ve cümle (8 ölçü) bilgisi var, çizilmiyor; şerit müziğin zamanını değil yalnız bölüm
   sınırlarını gösteriyor.
5. **Hareketsiz:** çalarken yalnız kırpma çizgisi ilerliyor.

## Drop sayısı: 9 normal mi

Analiz algoritması **değiştirilmedi** (ayrı, ölçümlü iş). Ölçüm: sahibinin kütüphanesinin gözetimsiz ölçümü
(`docs/arastirma/koy-isi/sonuclar-esit-nabiz.jsonl`, 656 dosya, 37,3 saat, ritim sürümü 8, ritim modelsiz; drop
kuralı o günden beri aynı: ritim sürümü 5).

| Şarkı başına                         | Ortanca | Ortalama | %90'ı en çok | En çok          |
| ------------------------------------ | ------- | -------- | ------------ | --------------- |
| Bütün adaylar                        | 3       | 2,93     | 5            | 34 (43 dk miks) |
| Gösterilen (güven ≥ 0,6)             | 2       | 1,81     | 3            | 17 (43 dk miks) |
| Güçlü (güven ≥ 0,85)                 | 1       | 0,90     | 2            | 5               |
| Gösterilen drop / dakika             | 0,58    |          | 1,05         |                 |
| Ardışık iki gösterilen drop arası sn | 63,5    |          | (%10'u ≤ 31) |                 |

- Gösterilen 7 ya da daha çok drop'lu şarkı 656'da **2**: 43 dakikalık bir miks (17) ve 300 sn'lik 170 BPM'lik bir
  şarkı (8 gösterilen, 9 aday: `280 - WATER…`). Yani 9 "DROP" **olağan değil**; uzun ya da hızlı (≥ 160 BPM),
  bölümleri sık değişen bir şarkıda olur. Kural sayıyı sınırlamıyor, yalnızca iki drop arasına 16 ölçü koyuyor:
  170 BPM'de 16 ölçü 22,6 sn, 300 sn'de en çok 13 drop sığar.
- **Olası etken (doğrulanmadı):** sahibinin programında ritim modeli var, ölçüm modelsizdi. Model tempoyu iki katı
  bulursa (ör. 85 → 170) ölçü yarıya iner, 16 ölçülük aralık da saniye olarak yarıya iner, sayı artabilir. Görüntüdeki
  şarkının adı ve süresi bilinirse `koy_isi` aracı model açıkken o şarkıda çalıştırılıp bakılabilir.
- **Gösterim önerisi (taslaklarda uygulandı):** güven < 0,6 hiç çizilmez (bugünkü gibi; çekirdeğin kuralı),
  0,6–0,85 "normal" küçük ve soluk, ≥ 0,85 "güçlü" büyük ve parlak. Hiçbir taslakta "DROP" yazısı yok; fare drop'un
  üstüne gelince ipucu "04:08 · Nakarat · güçlü drop" der. Kütüphanede "güçlü" şarkı başına ortanca 1: şeritte
  genelde bir-iki parlak işaret kalır.

## Üç taslak

Hepsi aynı veriyi kullanır (`src/lib/stripDraft.ts`, çizim `src/components/SeekBarDrafts.tsx`), aynı yükseklikte;
sarma (tıkla/sürükle, klavyede ←/→), ipucu ve `role="slider"` aynen `SeekBar`'da. Renkler `:root` değişkenlerinden
(`--sky-theme-*`, `--accent`, `--ink*`, yeni `--strip-*`). Bölüm adları (Giriş, Kıta, Nakarat, Köprü, Son) **tahmindir**:
analiz bölümün ne olduğunu bilmez; tekrar eden en yüksek enerjili bölüm "Nakarat", tek gelen ara bölüm "Köprü".

- **A — Enerji dalgası:** saniyede bir enerji yumuşatılıp akan bir dalga; renk bölüm boyunca gece göğünün o
  bölümdeki rengine geçer (renk artık "gökyüzü burada bu renk" demek). Altında ince bölüm bantları, üstünde bölüm
  adları. Çalınan kısım parlak ve hâleli, kalan kısım soluk ve renksiz; konum noktası dalganın üstünde yürür.
  Güçlü drop: dalgaya çıkan ince ışık sütunu ve hâleli nokta; normal drop: küçük nokta. Hareket: çalınan kısımda
  6 sn'de bir geçen yumuşak parıltı.
- **B — Lir teli ve takımyıldız:** şerit bir lir teli; ölçü başları telin üstünde enerjisi kadar yükselen yıldızlar
  (cümle başları daha parlak), cümle başları ince çizgilerle takımyıldız gibi bağlanır. Bölüm sınırları teli kesen
  renkli perdeler. Droplar dört köşeli yıldızlar: güçlüsü büyük ve hâleli, normali küçük. Hareket: tel her ölçü başında
  çalma noktasında titreşir (0,22 sn'de söner); sıradaki güçlü drop yıldızı yavaşça ışıldar.
- **C — Cümle cetveli** (öneri; DJ yazılımlarının genel ilkesinden, marka kopyası değil: bir bakışta şarkının bütün
  yapısını gösteren ayna dalga + müziğin cümle ızgarası + işaret bayrakları): ortadan iki yana açılan sade dalga
  (çalınan beyaz, kalan gri), altında bölüm rengi çizgisi ve **ölçü cetveli** (her ölçü küçük, 4 ölçü orta, 8 ölçülük
  cümle başı uzun çizgi; bölüm başından sayılır). Droplar üst kenardan inen çentikler: güçlüsü büyük. Çalınan cümle
  cetvelde hafifçe aydınlanır. En "okunur" taslak: drop'a kaç cümle kaldığı sayılabilir.

**Görsel güvenlik:** epilepsi güvenli modunda, "animasyonları azalt"ta ve duraklatılınca (`calm`) hiçbir taslak
kendiliğinden hareket etmez: parıltı, tel titreşimi, yıldız ışıldaması ve cümle aydınlatması kapalı; yalnız konum
ilerler. Testi: `SeekBarDrafts.test.tsx` ("sakin modda hiçbir şey kendiliğinden hareket etmez") ve
`stripDraft.test.ts` (sakin modda tel hiçbir anda titremez). Ölçü güveni düşükse ölçü noktaları hiç çizilmez.

## Programda seçmek

Sahibinin kararı (13 Kasım 2026: "bütün şeritler güzel, hepsini ekleyelim, kullanıcı değiştirebilsin"): sekiz görünüm
de **Ayarlar → Şarkı haritası şeridi**'nden seçilir (Klasik, Enerji dalgası, Lir teli, Cümle cetveli, Neon, 3B dalga,
Yıldız tozu, Aurora); varsayılan bugünkü şerit (Klasik). WebGL2 görünümlerinde (Neon, 3B dalga, Yıldız tozu, Aurora)
**drop efekti** de seçilir: Işık patlaması, Şimşek, Süpernova. Seçim `localStorage`'da (`lyraska.serit`,
`lyraska.seritDrop`); eski geliştirme bayrağı (`lyraska.dev.serit`) ilk açılışta okunur.

## v2: WebGL2 görünümleri ve drop efektleri

Sahibi A–C'yi beğenmedi ("dehşet bir şey olsun, bakan kişi vay be desin"); dört yönü de seçti: neon, canlı 3B dalga,
yıldız tozu, aurora. Hepsi tek parça gölgelendiricide (`src/lib/stripShaders.ts`), çizici `src/lib/stripRenderer.ts`,
ışık ve hareket `src/lib/stripLight.ts` (saf hesap, testli), bileşen `src/components/SeekBarGl.tsx`. Hâleler ve bloom
mesafeden hesaplanır (ek geçiş yok); tuval şeridin üstüne 180 px taşar (drop'un ışığı camın dışına, sahneye düşer),
fareyi geçirir; sarma, ipucu ve `role="slider"` `SeekBar`'da aynen. Veri: saniye saniye enerji, bölümlerin gece göğü
renkleri, ölçü başları, drop'lar (güçlü / normal), çalma konumu ve Görsel Yönetmen'in notu (`director.rhythm`: nabız,
beklenti, açılım). Şerit 64 px (A–C'de 50); Dock 14 px uzar, düzen bozulmaz.

- **D — Neon:** enerji eğrisi hâleli neon tüp (çekirdek + iki katlı hâle), bölümün renginde; altında cam dolgu, tabanda
  ıslak zemin yansıması; geçmişte çalma noktasına akan ışık paketleri; drop'lar tabandan eğriye neon direk ve küre,
  güçlüsünde halka ve yatay ışık çizgisi.
- **E — 3B dalga:** derinliğe uzanan 16 ışıklı dalga sırtı; çalınan kısım yükselir ve parlar, kalan kısım sisli; drop'lar
  bütün sırtlarda tepe ve tepede ışık direği; çalma çizgisi sırtları kesen ışık düzlemi; patlamada sırtlar dalga dalga kabarır.
- **F — Yıldız tozu:** iki katman binlerce parçacık (enerji zarfının altında yoğun), bulutsu bant, çalma noktasında dönen
  toz halkası; drop'lar çapraz ışınlı büyük yıldızlar; patlamada şok dalgası tozu iter.
- **G — Aurora:** enerjiyle yükselen, katlanan kuzey ışığı perdesi (alt kenar parlak çizgi, ışınlar); renkler sahnenin
  bölüm temalarından; drop'lar perdeden yükselen ışık demeti (korona); patlamada perde boyunca yayılan ışık dalgası.

**Drop'a giden yol ve drop anı** (hepsinde; varsayılan modda):

- **Fitil:** drop'a 12 sn kala çalma noktasından drop'a uzanan, çıtırdayan ışık; ucu drop'ta büyür, sıradaki drop'un işareti
  hızlanarak nabız atar. Çalma noktası drop'a varınca fitil biter, patlama başlar.
- **Işık patlaması:** göz alan beyaz-sıcak çekirdek, renk kaymalı (kırmızı/yeşil/mavi ayrı yarıçap) çift şok halkası, yukarı
  fışkıran ışık hüzmeleri, şerit boyunca anamorfik çizgi, iki yana koşan ışık dalgası, 56 kıvılcım.
- **Şimşek:** drop'tan iki yana şerit boyunca koşan, 45 ms'de bir biçim değiştiren iki ana şimşek; yukarı ve aşağı çatallanan
  dallar; tuval bir an mavimsi beyaza ağarır.
- **Süpernova:** drop'tan önceki son 0,18 sn'de ışık drop'a çöker (halka daralır, şerit kararır); drop anında parlak
  kenarlı kabuk patlar, kutupsal parça halkası savrulur, renkli bulutsu yavaşça genişler.
- **Vuruş donması:** drop anında görüntünün akışı 70 ms neredeyse durur, 0,5 sn'de ağır çekimden normale döner (patlamanın
  kendisi, ses ve çalma konumu hiç durmaz). **Dock darbesi:** Dock 6 px'lik sönümlü bir sarsıntıyla "vurulur" (0,4 sn).

Fikirlerin bir kısmı ödüllü işlerin taramasından: [`docs/arastirma/serit-odullu-tasarimlar.md`](../../arastirma/serit-odullu-tasarimlar.md)
(45 kaynak; fitil, vuruş donması, "akor" gibi birlikte ateşlenen tepkiler; beş yeni yön önerisi). Hiçbir marka ya da
varlık kopyalanmadı.

**Görsel güvenlik:** Epilepsi güvenli modunda parlaklık iki hız sınırlı değerden gelir: genel çarpan (`SAFE_GLOW_RATE`
0,04/sn) ve drop'a gerilim (`SAFE_TENSION_RATE` 0,055/sn; drop işaretini ve fitili parlatır). Parlaklık modeli
(`stripBrightness`: `glow · (1 + 0,6·nabız + 1,2·patlama) · (1 + 1,6·gerilim)`) en çok 0,2/sn değişir: 0,1'lik iki zıt
değişim (bir parlama) en az 1 sn sürer, girdi ne olursa olsun saniyede ≤ 1 parlama. Gerilim drop başınadır: drop geçilince
onun gerilimi hız sınırlı söner, sıradaki drop'a ancak sıfırdan geçilir (inceleme bulgusu Ö1: fitil ve işaret tek karede
70 sn uzaktaki drop'a atlıyordu). Drop işaretinin "çalındı" parlaklığı 2 sn'de yumuşakça geçer. Nabız ve patlama ışığa
yansımaz, fitil çıtırdamaz, süpernovanın çöküşü ve Dock darbesi yoktur; drop'un açılımı yavaş bir aydınlanmadır.
"Animasyonları azalt"ta ve duraklatınca akış durur, patlama ve darbe olmaz. Varsayılan modda drop patlamasının ışığı
şeridin üstündeki başlık ve bilgi kartlarının bölgesinde %40'a kısılır (yazı okunur kalsın).

Denetimler:

- `stripLight.test.ts`: güvenli modda en kötü girdiyle (saniyede 8 nabız, beklenti ve açılım açık-kapalı, 0,5 sn'de bir drop)
  saniyede ≤ 1 parlama, kare kare değişim ≤ 0,2/60; hız sınırlarının toplamı ≤ 0,2/sn; drop geçilince gerilim sıradakine
  atlamaz; varsayılan modda aynı girdi sınırsız parlar (ölçüm çalışıyor).
- Tarayıcıda `check:scenes` (`SCENE_ONLY=serit`): güvenli modda 4 görünüm × 3 drop efekti, varsayılan modda 4 görünüm
  (ışık patlaması) ile şimşek ve süpernova birer görünümde. Şerit iki drop'un üstünden geçer, ardından güvenilir bir drop
  daha gelir; Yönetmen'in notu bilerek en kötü desende. Tuval kare kare okunur: WCAG penceresinde ve 16 px bloklarda
  saniyede ≤ 1 parlama, hiçbir blok tek karede 0,02'den çok değişmez, patlama başlamaz. Bağlam kaybı (WEBGL_lose_context):
  Klasik şerit ve konum çizgisi görünür, bağlam geri gelince WebGL2 şeridi yeniden kurulur.
- Bozmalar yeni testte düşüyor (13 Kasım 2026, yerel, D güvenli mod): M1 güvenli modda nabız ışığa (16 px blokta 8,0
  parlama/sn, blok sıçraması 0,189), M2 `SAFE_GLOW_RATE` = 1000 (blok sıçraması 0,039), M4 güvenli modda gerilim sınırsız
  (3,67 parlama/sn, 0,332), eski Ö1 davranışı (0,051). Temiz kodda blok sıçraması 0,004. Birim testinde de M1, M2, M4 düşer.

Son yerel sonuç (`SCENE_ONLY=serit`, yazılımla çizen Chromium, 19 denetim temiz; 13 Kasım 2026):

| Görünüm       | Güvenli mod (ışık / şimşek / süpernova): parlama/sn, 16 px blokta, en büyük blok sıçraması | Varsayılan (ışık): parlama/sn, blokta, patlama   |
| ------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------ |
| D Neon        | 0,00 · 0,00 · 0,004 (üç efektte aynı)                                                      | 1,0 · 6,5 · 1,00                                 |
| E 3B dalga    | 0,00 · 0,00 · 0,011                                                                        | 1,0 · 7,5 · 1,00                                 |
| F Yıldız tozu | 0,00 · 0,00 · 0,008                                                                        | 1,0 · 2,5 · 1,00 (şimşekle 2,0 · 7,0 · 1,00)     |
| G Aurora      | 0,00 · 0,00 · 0,004                                                                        | 1,0 · 3,0 · 1,00 (süpernovayla 1,0 · 3,5 · 1,00) |

Güvenli modda hiçbir denetimde patlama başlamadı. Bağlam kaybı denetimi: Klasik şerit (2 bölüm) ve konum çizgisi
(opaklık 1) göründü, bağlam geri gelince WebGL2 şeridi yeniden kuruldu.

Varsayılan moddaki parlamalar, Yönetmen'in notunun bilerek saniyede 8 kez açılıp kapandığı en kötü desenden gelir (gerçek
müzikte vuruşla gelen nabız); varsayılan modda sınır yoktur (sahibinin kararı, 24 Ekim 2026).

**Kare maliyeti** (ölçüm yöntemi: yazılımla çizen tarayıcıda — SwiftShader, gerçek ekran kartı yok — aynı koşulda ürünün
akıcı çalışan galeri sahneleriyle karşılaştırma; mutlak süre gerçek ekran kartını göstermez, oran gösterir):

Kare başına ms, aynı makinede, 1080p ekran (piksel oranı 1): şerit tuvali 1916×252, galeri sahneleri tam ekran 1920×1080.

| Şerit         | Patlamasız | Işık patlaması | Şimşek | Süpernova |
| ------------- | ---------- | -------------- | ------ | --------- |
| D Neon        | 193        | 323            | 334    | 337       |
| E 3B dalga    | 229        | 418            | 455    | 421       |
| F Yıldız tozu | 237        | 464            | 511    | 452       |
| G Aurora      | 185        | 282            | 309    | 269       |

Karşılaştırma (ürünün galeri sahneleri, tam ekran): Sarmal gökada 101, İpek şeritler 136, Işık tüneli 138, Kaleydoskop 164,
Bulutsu 182, Yağmurlu cam 583.

Okuma: patlama yokken şerit, tam ekran bir galeri sahnesi (Bulutsu) kadar iş yapar; drop'tan sonraki ~1,5 sn'de bunun
1,5–2,2 katına çıkar, en ağır galeri sahnesinin (Yağmurlu cam) altında kalır. Programda şerit sahnenin üstüne eklenir:
toplam yük patlamasız ~2, patlamada ~2,5–3,5 galeri sahnesi. Patlamanın hesabı yalnızca etkilediği bölgede yapılır
(kıvılcımların ulaşabileceği uzaklık, halka ve hüzmelerin cephesi); yıldız tozu 2×2 komşuluk arar; patlama yokken şeridin
çok üstündeki pikseller hiç hesaplanmaz. Piksel oranı 2 olan ekranda maliyet ~4 katıdır.

Gerçek dahili ekran kartında 60 kare/sn'nin tutup tutmadığı ancak sahibinin bilgisayarında görülür (Ayarlar'dan görünüm
seçip bir drop'u izlemek yeter). Tutmazsa ilk önlem şeridin piksel oranını 1'e indirmek.

## Görüntüler

Depoda görünüm ve efekt başına tek küçük görüntü durur (1280 px WebP; klasör ≤ 2 MB). Büyük görüntüler (tam
pencere, ölçek 2) ve hareketli kayıtlar (animasyonlu WebP, 5 sn, drop anı dahil) sahibine gönderildi; depoya
girmez, betiklerle yeniden üretilir (`cikti/`, git dışı):

1. `npm run build`
2. `node docs/gorsel/serit-taslak/cek.mjs` (Klasik, A–C; Playwright, Chromium, 1920×1080, ölçek 2)
3. `node docs/gorsel/serit-taslak/cek-gl.mjs` (D–G: durgunlar ve kayıtlar) ve `cek-gl.mjs --efekt` (şimşek,
   süpernova); saat sanaldır (kare kare), kayıt gerçek zamanlı görünür
4. `python3 docs/gorsel/serit-taslak/kucult.py` (depoya giren küçük görüntüler)

Şarkı haritası gerçekçi ve sentetik: drop anları ve güvenleri kütüphane ölçümündeki iki şarkıdan (280: 300 sn,
170 BPM, 9 aday / 8 gösterilen; 457: 205 sn, 123 BPM, 3 aday / 2 gösterilen), bölümler, enerji ve ölçüler
betiklerin üretimi (`ortak.mjs`); ses dosyası yok.

| Dosya                   | İçerik                                                                     |
| ----------------------- | -------------------------------------------------------------------------- |
| `klasik.webp`           | bugünkü şerit (karşılaştırma): bölüm blokları, 8 "DROP" yazısı             |
| `a-enerji-dalgasi.webp` | A Enerji dalgası                                                           |
| `b-lir-teli.webp`       | B Lir teli                                                                 |
| `c-cumle-cetveli.webp`  | C Cümle cetveli                                                            |
| `d-neon.webp`           | D Neon, güçlü drop'tan 0,3 sn sonra: ışık patlaması (üstteki 190 px dahil) |
| `e-3b-dalga.webp`       | E 3B dalga, aynı an                                                        |
| `f-yildiz-tozu.webp`    | F Yıldız tozu, aynı an                                                     |
| `g-aurora.webp`         | G Aurora, aynı an                                                          |
| `efekt-simsek.webp`     | Şimşek (Neon üstünde), drop'tan 0,15 sn sonra                              |
| `efekt-supernova.webp`  | Süpernova (Neon üstünde), drop'tan 0,3 sn sonra                            |
