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

## Taslağı programda açmak (geliştirme bayrağı)

Ürünün varsayılanı değişmedi. Tarayıcı geliştirme modunda (`npm run dev` / `npm run tauri dev`) konsolda:
`localStorage.setItem("lyraska.dev.serit", "a")` (ya da `"b"`, `"c"`; silmek için `removeItem`) ve sayfayı yenileyin.

## Görüntüler

Üretim: `npm run build`, sonra `node docs/gorsel/serit-taslak/cek.mjs` (Playwright, Chromium, 1920×1080, ölçek 2).
Şarkı haritası gerçekçi ve sentetik: drop anları ve güvenleri kütüphane ölçümündeki iki şarkıdan (280: 300 sn,
170 BPM, 9 aday / 8 gösterilen; 457: 205 sn, 123 BPM, 3 aday / 2 gösterilen), bölümler, enerji ve ölçüler betiğin
üretimi; ses dosyası yok. Tam pencere görüntüleri boyut için 1920×1080'e indirilip 256 renge çevrildi (Pillow);
şerit görüntüleri ölçek 2'de.

| Dosya                            | İçerik                                                   |
| -------------------------------- | -------------------------------------------------------- |
| `klasik-*.png`                   | bugünkü şerit (karşılaştırma)                            |
| `a-*.png`, `b-*.png`, `c-*.png`  | taslaklar                                                |
| `*-pencere.png`                  | tam pencere, çok drop'lu şarkı, duraklatılmış (2:12)     |
| `*-serit.png`                    | yalnız şerit, aynı an                                    |
| `*-serit-tipik.png`              | tipik şarkı (biri güçlü, biri normal, biri zayıf: gizli) |
| `*-serit-ipucu.png`              | fare güçlü bir drop'un üstünde: ipucu                    |
| `a-hareket-1…3`, `b-hareket-1…3` | çalarken art arda üç kare (A parıltı, B tel titreşimi)   |
