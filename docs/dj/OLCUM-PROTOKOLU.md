# Geçiş ölçüm protokolü — v0 (11 Kasım 2026)

Yol haritası P2 (`docs/dj/YOL-HARITASI-TASLAK.md` §3.2), M2 ölçütleri (§1). Akıllı geçişin her parçası (P4 cümle
hizalı geçiş, P5 bas takası, P6 zaman germe, P7 yankı/süzgeç) bu araçla, sayıyla kabul edilir. Bu sürüm parça 1'in
düz, eşit güçlü geçişini ölçer (kullanıcıya sunulmaz; motorun zemini).

Kod: `src-tauri/src/audio/crossfade/measure.rs` (saf hesaplar), `crossfade/bench.rs` (tezgâh),
`crossfade/synthetic.rs` (sentetik şarkılar), `audio/player/offline.rs` (çevrimdışı çalma),
`audio/loudness.rs::short_term_loudness`; araç `src-tauri/examples/gecis_olcum.rs`. Depoya yalnızca sayılar girer:
rapor dosya adı taşımaz, ses dosyası yazılmaz (sentetik çift geçici klasörde üretilir ve silinir).

## 1. Ne ölçülür, nasıl

Geçiş **oynatıcının gerçek yolundan** çalınır: oturumun çözme iş parçacığı (`decode_loop`: çözücü, dönüştürücü,
akıllı geçiş karışımı) ve ses çıkışının işleyicisi (`Renderer`: ekolayzer, eşitleme, taşma koruması) aynen; ses aygıtı
yerine işleyicinin 10 ms'lik blokları belleğe yazılır. Ses aygıtının kendi gecikmesi ölçülmez (gerçek aygıtta
`examples/ses_denemesi.rs`). Bit-perfect'te geçiş yapılmaz (karar, 7 Kasım 2026); araç paylaşımlı modu ölçer.

Giden şarkı, örtüşmeden `önce` saniye (varsayılan 5) önce açılır (oynatıcının sarmasıyla aynı yol); çalma örtüşmenin
sonundan `sonra` saniye (5) sonra durur. İkisi de en az 3,5 sn olmalıdır (kısa süreli yükseklik 3 sn'lik pencere ister;
daha azı araç tarafından reddedilir). Şarkı, `önce` kadar öncesi olmayacak kadar kısaysa yükseklik ölçülemez. Aynı geçiş beş kez çalınır, hepsi aynı ayarla ve aynı ses yükseklikleriyle
(analizin ölçtüğü; eşitleme varsayılan açık):

| #   | Çalınış                                        | Ne için                                 |
| --- | ---------------------------------------------- | --------------------------------------- |
| 1   | giden → gelen (karışım; duyulan)               | bas, LUFS, tepe; doğrusallık            |
| 2   | giden → gelenle aynı biçimde sessiz dosya      | gidenin karışımdaki payı                |
| 3   | gidenle aynı biçimde sessiz dosya → gelen      | gelenin karışımdaki payı                |
| 4   | giden tek başına (aynı noktadan, sıradaki yok) | tık ölçüsü ve zaman tabanı için başvuru |
| 5   | gelen tek başına (baştan)                      | aynı                                    |

Karıştırma doğrusal olduğundan `1 = 2 + 3` olmalıdır (taşma koruması devreye girmedikçe); rapor bunu ölçer
(`click.linearityResidualDbfs`). Payların çalınışı karışımla aynı yerlere oturmazsa (`contributionsAligned: false`: çalan
şarkının değiştiği kare ya da gelenin başlangıç karesi farklı, ya da geçiş yapılmadı) bas çakışması, tık, doğrusallık ve
payların zaman tabanı **ölçülemedi** sayılır (`null`, hüküm `ölçülemedi`) ve rapora `warnings` yazılır; eski sayılar hükme
girmez. Albüm sırasında ve bit-perfect'te (geçiş yapılmaz) çiftler `blended: false` ile çıkar ve bu ölçütlerin hepsi
"ölçülemedi"dir. Örtüşme `[S, E]` oynatıcının saatindedir (oturumun başından): `E` gidenin son
karesi, `S` gelenin ilk karesi, oynatıcının konum hesabıyla (`Segment`: `first_output_frame`, `start_frame`, oran).
Şarkı zamanı `t`'nin çıkış karesi: `first_output_frame + (t · f_şarkı − start_frame) / (f_şarkı / f_aygıt)`.

## 2. Ölçütler, denklemler, eşikler

**(1) Vuruş farkı** (ms; hedef **%95 ≤ 10 ms**). Her şarkının vuruşları (analizin `BeatGrid.beats`'i; sentetikte
ayrıca bilinen vuruşlar) yukarıdaki hesapla çıkış zamanına taşınır; `[S, E]` içindekiler alınır. Eşleme bire birdir:
birbirine en yakın iki vuruş çapadır, oradan iki yöne ardışık vuruşlar sırayla eşlenir (DJ'in vuruşları üst üste
koyması). `d_k = t_gelen,k − t_giden,k`. Eşlemenin sınırları: (a) çapa tek bir çifttir (en küçük `|d|`); çapa yanlış
seçilirse (ör. yarım/çift tempo çiftlerinde: 60 ↔ 120 BPM'de her ikinci vuruş eşleşir ama sıra tutmaz) bütün çiftler
kayar; (b) bir tarafta tek bir vuruş kaçarsa (analiz hatası) çapadan sonraki bütün çiftler bir vuruş kayar ve `d` bir
periyot sıçrar; (c) uçlarda duyulmayan (örtüşmenin kenarındaki, sesi kısılmış) vuruşlar da öbürleriyle eşit ağırlıktadır,
%95 ve `max` onları da sayar. Raporlanan: `max |d|`, %95 (en yakın sıra: `⌈0,95·n⌉`. değer), ilk ve son
`d`, yayılım `max d − min d`, kaydırmayla erişilebilecek en iyi en büyük fark `yayılım / 2` (`bestShiftMaxMs`: germesiz,
yalnızca giriş noktasını kaydıran bir planlayıcının alt sınırı) ve eğim `Δd/vuruş` (en küçük kareler; iki temponun
periyot farkı `60/BPM_gelen − 60/BPM_giden`). En yakın komşuya göre ölçmek kaymayı yarım periyotta "sarardı"; bire bir
eşlemede tempo farkı doğrusal büyüyen fark olarak görünür.

**(2) Bas çakışması** (dB; hedef **≤ +1 dB**). Her çalınış kanal kanal 4. dereceden Butterworth 20 Hz yüksek ve
120 Hz alçak geçirenden geçer; kare başına güç `p = ortalama_kanal(y²)`; 400 ms'lik pencere, 100 ms adım,
`E = 10·log10(ortalama p)`. Tamamen `[S, E]` içindeki her pencerede `aşım = E_karışım − max(E_giden payı,
E_gelen payı)`; iki pay da −60 dB'nin altındaysa pencere sayılmaz. Raporlanan: en kötü pencere. Anlamı: aynı anda tek
bas çalıyorsa ≈ 0 dB; ilintisiz iki eşit bas +3,01 dB; aynı fazda iki eşit bas +6,02 dB (birim testi
`ilintisiz_iki_esit_bas_uc_db_cakisir`). Payların karışımdaki düzeyleri kullanılır (eğrili); "+1 dB", DJ'in "iki bas
hattı aynı anda çalmaz" kuralının sayısıdır.

**(3) Kısa süreli ses yüksekliği sıçraması** (LU; hedef **≤ 1 LU**). EBU R128 / Tech 3341 kısa süreli yükseklik
"S": K-ağırlıklı, kanal ağırlıklı ortalama kare, 3 sn dikdörtgen pencere, 100 ms adım, kapısız
(`loudness::short_term_loudness`; Tech 3341 durum 1 ve 2 ile sınanır). Penceresi geçişle kesişen her pencere (bitişi
`S` ile `E + 3 sn` arası) sayılır. Dizi `E + 3 sn`'ye yetmiyorsa (çalma erken bitti) ya da `S`'den önce 3 sn yoksa ölçüm
yoktur (`ölçülemedi`); `sonra` penceresi asla geçişin içine çekilmez. `önce` = `S`'de biten pencere (yalnızca giden), `sonra` = `E + 3 sn`'de biten
(yalnızca gelen); `sapma = max |S_i − (önce + (sonra − önce)·(i − i₀)/(i₁ − i₀))|`. Geçişin getirdiği tümsek ya da
çukurdur; iki şarkının düzey farkı (`sonra − önce`, eşitleme açıkken ≈ 0) ayrıca raporlanır.

**(4) Gerçek tepe** (dBTP; hedef **≤ −1 dBTP**): karışımın örtüşmedeki bölümü, BS.1770 gerçek tepe (4× ara değer;
`LoudnessMeter`). Bütün çalınan bölümünki de raporlanır.

**(5) Tık / süreksizlik** (dBFS; hedef **≤ −90 dBFS**, 16 bitlik bir basamağın altı). Her şarkının karışımdaki payı
kendi tek başına çalınışıyla karşılaştırılır (gelenin tek başına çalınışı `S` kadar kaydırılır): her 32 karelik
pencerede bütün kanallara ortak doğrusal kazanç `g(n) = a + b·u` en küçük karelerle uydurulur (pencereler yarım pencere
kaydırılarak üst üste biner; kazanç sıçraması bir pencerenin sınırına denk gelse de ötekinin ortasında kalır, birim
testi `duzgun_kazanc_artigi_atlanan_ornegi_yakalar`); kalan
`max |pay − g·tek|` tık ölçüsüdür. Eşit güçlü eğri, eşitlemenin orta noktadaki oranı, açılışın 10 ms'lik doğrusal
geçişi pencere içinde doğrusaldır; atlanan/yinelenen örnek ve kazançtaki ani sıçrama kalır (birim testi
`duzgun_kazanc_artigi_atlanan_ornegi_yakalar`). Gelenin tek başına çalınışının ilk 10 ms + 64 karesi (açılış geçişi)
sayılmaz; gelenin payı orada ≈ 0'dır. `S`'den önceki 100 ms'de gelenin payının sessiz olduğu ayrıca denetlenir.

**(Z) Zaman tabanı** (ms; pozitif = ses beklenenden geç). Fark varsa geçiş vuruşa oturmaz, görseller ve analiz
çalınana göre kayar. Kayma her yerde FFT'li çapraz ilintinin ±50 ms içindeki tepesidir (parabolle kesirli), 2 sn'lik
pencerede.

- `playbackVsDecoded`: tek başına çalınış ↔ çözülen örnekler (analizin girdisiyle aynı çözücü), oynatıcının konum
  hesabıyla eşlenip dört noktalı Hermite ara değerle aygıt hızına getirilmiş: dönüştürücünün gecikmesi (rubato),
  sarmanın konumu. Taşma korumasının sabit gecikmesi (`limiterLatencyMs`, iki şarkıya eşit) dışarıda.
- `blendVsSolo`: geçişteki pay ↔ tek başına çalınış: gelen şarkının başlangıç karesi (`attach_blend`'in
  `start_frame`'i), gidenin sonu.
- `decodedVsReference` (kayıpsız asıl verilirse): çözülen sıkıştırılmış dosya ↔ asıl: kodlayıcı ön boşluğu
  (MP3 LAME başlığı, MP4 elst/iTunSMPB, Opus pre-skip).
- `analysisVsKnown` (bilinen vuruşlar verilirse): her bilinen vuruşa ±70 ms içindeki en yakın analiz vuruşu;
  işaretli ortalama ve en büyük mutlak fark.

## 3. Nasıl çalıştırılır

```sh
cd src-tauri
# İki şarkı (analiz programınkiyle aynı; LYRASKA_RITIM_MODELI verilirse ritim modeliyle):
cargo run --release --example gecis_olcum -- giden.flac gelen.mp3 --sure 10 --cikti sonuc.json
# Vuruşları bilinen sentetik çift (giden 48 kHz stereo 120 BPM, gelen 44,1 kHz mono 124 BPM):
cargo run --release --example gecis_olcum -- --sentetik --sentetik-sn 30 --sure 10
cargo run --release --example gecis_olcum -- --sentetik --sentetik-bpm 120,120.6 --sure 5   # virgül çifti ayırır; ondalık nokta
# Kodlayıcı ön boşluğu: çifti yaz, sıkıştır, aslıyla ölç
cargo run --release --example gecis_olcum -- --sentetik --sentetik-yaz /tmp/cift
ffmpeg -i /tmp/cift/giden.wav -c:a aac -b:a 192k /tmp/cift/giden.m4a   # gelen için de
cargo run --release --example gecis_olcum -- /tmp/cift/giden.m4a /tmp/cift/gelen.m4a \
  --vuruslar-giden /tmp/cift/giden-vuruslar.json --vuruslar-gelen /tmp/cift/gelen-vuruslar.json \
  --kaynak-giden /tmp/cift/giden.wav --kaynak-gelen /tmp/cift/gelen.wav
```

Planlı geçiş (P4b): `--plan plan.json` (`{"lengthSecs": 10, "cueOutSecs": 19.6, "cueInSecs": 9.6, "overlapSecs": 12,
"varispeed": 0.9841}`; nokta alanları ya hep birlikte ya hiç) ya da `--planli` (planı planlayıcı iki şarkının
analizinden yapar; `Safe` ise `--sure` uzunluğunda düz geçiş; plan ve gerekçesi raporun `plan` alanında).
Sentetik şarkılarda sonuç çifte bağlıdır: ölçü güveni (ölçü başı vurgusu yok) ve ızgara artığı BPM'e göre
dalgalandığı için 120 ↔ 121 çifti hazır (`Aligned`), 120 ↔ 124 ve 120 ↔ 120 çiftlerinde gelen şarkı hazır değil (`Safe`).

```sh
cargo run --release --example gecis_olcum -- --sentetik --sentetik-sn 60 --sentetik-bpm 124,126 --plan plan.json
```

Diğer seçenekler: `--aygit <Hz>` (48000), `--esitleme kapali`, `--once <sn>`, `--sonra <sn>` (ikisi de ≥ 3,5). Rapor JSON'dur
(`TransitionReport`, sürüm 1; alanlar yukarıdaki adlarla); `verdict` beş M2 hedefini geçti/kaldı olarak verir.

CI'da `audio::crossfade::bench::sentetik_ciftte_m2_olcutleri_bilinen_degerlerle` küçük bir çiftte (6 + 6 sn, geçiş
2 sn, eşitleme kapalı) bütün ölçütleri bilinen değerlerle karşılaştırır: vuruş farkı üreteçten hesaplanan değere
±1 ms, zaman tabanı ±0,02 ms, tık ≤ −90 dBFS, doğrusallık < −200 dBFS, bas çakışması payların düzeylerinden
hesaplanan kuramsal aşıma (`10·log10(1 + küçük/büyük)`, eşit paylarda +3,01 dB) ±0,6 dB ve en çok +3,11 dB.
`esitleme_acikken_olcum_ayni_sonucu_verir` aynı ölçümü eşitleme açıkken (programın varsayılanı) yapar: iki şarkı
−14 LUFS'a ±0,3, tık, doğrusallık ve zaman tabanı aynı sınırlarda.

## 4. Sonuçlar (11 Kasım 2026; sentetik, yerelde `--profile test` derlemesiyle)

Analiz klasik izleyiciyle (ritim modeli bu makinede kurulu değildi). Bütün sayılar aracın çıktısıdır.

### 4.1 Ana çift: 120 ↔ 124 BPM (%3,3), 30 sn şarkılar, geçiş 10 sn, aygıt 48 kHz, eşitleme açık

| Ölçüt                            | Değer                                                                                                              | Hedef   | Sonuç |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ------- | ----- |
| Vuruş farkı (bilinen vuruşlar)   | 20 çift; %95 317,7 ms, en büyük 333,9; ilk 333,9 → son 27,4; eğim −16,13 ms/vuruş (beklenen 60/124 − 0,5 = −16,13) | ≤ 10 ms | kaldı |
| Vuruş farkı (analizin vuruşları) | %95 316,4 ms, eğim −15,71 ms/vuruş                                                                                 | ≤ 10 ms | kaldı |
| Bas çakışması                    | +3,42 dB (örtüşmenin 5,4. sn'sinde; iki pay −16,55 / −16,54 dB, karışım −13,11)                                    | ≤ +1 dB | kaldı |
| Kısa süreli LUFS                 | önce −14,00, sonra −14,04; en büyük sapma 0,22 LU                                                                  | ≤ 1 LU  | geçti |
| Gerçek tepe (örtüşme)            | −3,39 dBTP                                                                                                         | ≤ −1    | geçti |
| Tık                              | giden −185,6, gelen −185,5 dBFS; doğrusallık kalanı 0 (−240)                                                       | ≤ −90   | geçti |

Bas: iki bas tonu (55 ve 82 Hz) ilintisizdir (+3,01 dB beklenir); fazlası iki şarkının 60 Hz kick'lerinin kısmen
üst üste binmesinden. Düz eşit güçlü geçiş M2'nin vuruş ve bas hedeflerini tutmaz: beklenen sonuç, P4 (vuruş
hizalama, tempo eşitleme) ve P5 (bas takası) bunun için.

### 4.2 Zaman tabanı

| Durum                                                    | `playbackVsDecoded` giden / gelen              | `blendVsSolo` giden / gelen | Not                                                                                    |
| -------------------------------------------------------- | ---------------------------------------------- | --------------------------- | -------------------------------------------------------------------------------------- |
| WAV, aygıt 48 kHz (giden dönüştürülmez, gelen 44,1 → 48) | 0,000 / 0,000 ms                               | 0,000 / 0,000 ms            |                                                                                        |
| WAV, aygıt 44,1 kHz (giden 48 → 44,1)                    | 0,011 / 0,000 ms                               | 0,000 / 0,000 ms            | 0,011 ms ≈ yarım örnek (olası neden: ara değerin 20 kHz üstündeki payı; araştırılmadı) |
| Taşma koruması gecikmesi                                 | 1,50 ms (48 kHz'te 72 kare; 44,1 kHz'te 1,497) |                             | iki şarkıya eşit                                                                       |

Kodlayıcı ön boşluğu (`decodedVsReference`, asıl 32 bit kayan noktalı WAV; ffmpeg 6.1.1):

| Biçim                   | giden (48 kHz stereo)  | gelen (44,1 kHz mono) |
| ----------------------- | ---------------------- | --------------------- |
| FLAC                    | 0,000 ms               | 0,000 ms              |
| MP3 (libmp3lame 192k)   | 0,000                  | 0,000                 |
| M4A (aac 192k)          | 0,000                  | 0,000                 |
| Ogg Vorbis (q5)         | 0,000                  | 0,000                 |
| Opus (128k; hep 48 kHz) | −0,146 (7 örnek erken) | −0,003                |

Bütün biçimlerde `playbackVsDecoded` ve `blendVsSolo` 0,000 ms. Analizin vuruşları ↔ bilinen vuruşlar (WAV):
giden ortalama −1,07 ms (en büyük 1,56; 60/60 eşleşti), gelen +0,25 ms (en büyük 3,81; 61/62 eşleşti, bkz. 5.2).

**Sonuç: çözücü ↔ çalma arasında ölçülebilir fark yok** (≤ 0,011 ms; analiz ve çalma aynı çözücüyü kullanır,
dönüştürücünün gecikmesi atılır, gelenin `start_frame`'i doğru). Bu, analizin **vuruşlarının** doğru yerde olduğu
anlamına gelmez: analizin vuruşları bilinen vuruşlara göre ayrı bir zaman tabanı payı taşır (giden ortalama −1,07 ms, en
büyük 1,56; gelen +0,25 ms, en büyük 3,81; yukarıdaki sayılar); bu pay analizin (ızgara, ilk kare konumlaması) hatasıdır,
çalmanınki değil, 10 ms'lik hedefin bir bölümünü tek başına yer. Tek sabit çalma farkı taşma korumasının 1,5 ms'lik
gecikmesidir (oynatıcının saati sesin 1,5 ms önündedir; iki şarkıya eşit). Opus'ta çözülen ses asıldan 7 örnek (0,15 ms)
erken; zararsız, nedeni araştırılmadı (Opus ön atlamasının hesabı).

### 4.3 Germesiz geçiş 10 ms'yi tutmaz

Giden 120 BPM; gelenin temposu değişir. `yayılım/2`, giriş noktası mükemmel seçilse (germe yok) erişilebilecek en iyi
en büyük vuruş farkıdır. Bilinen vuruşlarla:

| Gelen BPM (fark) | Geçiş 10 sn: çift, %95 (P1), en iyi kaydırma | 5 sn: %95, en iyi | 2 sn: %95, en iyi |
| ---------------- | -------------------------------------------- | ----------------- | ----------------- |
| 124 (%3,3)       | 20; 317,7 ms; **153,2 ms**                   | 295,2; 72,6       | 198,4; 24,2       |
| 121,2 (%1)       | 20; 239,1; **47,0**                          | 194,6; 22,3       | 164,9; 7,4        |
| 120,6 (%0,5)     | 20; 194,8; **23,6**                          | 172,4; 11,2       | 157,5; 3,7        |
| 120,12 (%0,1)    | 20; 159,0; **4,8**                           | 154,5; 2,2        | 151,5; 0,8        |
| 120,036 (%0,03)  | 20; 152,7; **1,4**                           | 151,4; 0,7        | 150,5; 0,2        |
| 120 (aynı)       | 20; 150,0; **0,0**                           | 150,0; 0,0        | 150,0; 0,0        |

Eğimler beklenen periyot farkına eşit (ör. %1: −4,95 ms/vuruş). P1'in sabit 150 ms'si iki şarkının ilk vuruş
yerlerinden gelir (0,25 ve 0,1 sn; P1 hizalamaz). 10 sn'lik (20 vuruş) geçişte en iyi kaydırmayla 10 ms için tempo
farkı ≤ ~%0,2 olmalı; 60 sn'de ≤ ~%0,03 (yol haritası §3.7 ile uyumlu). Yani ≤ %2 tempo eşitleme (sahibinin kararı,
7 Kasım 2026) ya da germe (P6) uzun geçişin ön koşuludur; yalnızca giriş noktası seçmek yetmez.

### 4.4 Planlı geçiş (P4b; sentetik, 60 sn şarkılar, aygıt 48 kHz, eşitleme açık)

`--plan plan.json` ile (giriş/çıkış noktası, örtüşme, hız); P1 ile aynı yoldan, üç plan:

| Plan                                                  | Vuruş farkı %95 (bilinen) | En büyük | Yükseklik sıçraması | Tepe (dBTP) | Tık (gelen/giden) | Zaman tabanı (çalma ↔ çözücü) |
| ----------------------------------------------------- | ------------------------- | -------- | ------------------- | ----------- | ----------------- | ----------------------------- |
| 120 ↔ 120, çıkış 20,25 sn, giriş 10,1 sn, 8 sn, hız 1 | 1,8·10⁻¹² ms (16 çift)    | aynı     | 0,79 LU             | −1,71       | −183 / −108 dBFS  | giden ≈ 0, gelen 6·10⁻⁷ ms    |
| 124 ↔ 126, 12 sn, hız 124/126 (varispeed)             | **0,015 ms** (24 çift)    | 0,015 ms | 1,006 LU            | −0,992      | −189 / −111 dBFS  | giden ≈ 0, gelen −0,008 ms    |
| 124 ↔ 126, aynı noktalar, **varispeedsiz** (hız 1)    | 176,7 ms                  | 184,3 ms | 0,32 LU             | −2,21       | −189 / −111 dBFS  | giden ≈ 0, gelen 2·10⁻⁶ ms    |

- Hedef (M2) vuruş farkı %95 ≤ 10 ms: planlı ve varispeedli geçiş 0,015 ms (hedefin ~700 de biri); aynı noktalar hız
  eşitlemesiz 177 ms, yani varispeed'in işe yaradığının kanıtı (4.3'teki doğrusal kayma). Giriş/çıkış noktaları planın
  zamanında: ölçüm, giden şarkıdaki çıkış karesi ile gelendeki giriş karesi 2 kareden fazla ayrışırsa "plan uygulanmadı"
  diye reddeder; örtüşme 12,000005 sn (plan 12 sn), "çalan şarkı" ortada (11. saniye).
- **Hedefi tutmayanlar (dürüst):** varispeedli satırda yükseklik sıçraması 1,006 LU (hedef ≤ 1) ve tepe −0,992 dBTP
  (hedef ≤ −1,0; sınırlayıcı payı 0,008 dB). Neden: sentetik şarkılar aynı davul sentezini kullanır; vuruşlar hizalı
  olunca iki davul aynı anda gelir ve eş fazlı toplanır (bas çakışması +3,8…+4,3 dB, eşit güçlü eğrinin ilintisiz
  kuramı +3 dB'dir). Gerçek şarkılarda davullar ilintisizdir; sorun bas takasıyla (P5) çözülür. Testler bu iki sınıra
  küçük pay koyar (yükseklik ≤ 1,1 LU, tepe ≤ −0,95 dBTP); aynı tempo satırı hedefi tutar (0,79 LU, −1,71 dBTP).
- Bas çakışması üç satırda da hedefin dışında (+3,8…+4,3 dB, düz karışımda beklenen); P5 bunu çözdü (§4.5).
- **Örtüşme süresine bağlı sahte tık (bulundu ve düzeltildi, 11 Kasım 2026): tezgâh hatasıydı, motor değil.**
  126 ↔ 124 BPM varispeedli geçişte 16 sn ve 24 sn örtüşmede gelenin tık ölçüsü −27,6 dBFS çıkıyordu (8, 12, 14, 15,
  15,5, 17, 20 sn'de −181…−197; 124 ↔ 126'da hiçbir sürede). Kök neden: gelenin payı ile tek başına çalınışı arasındaki
  tamsayı kayma `start.round()` idi; `start`, "çalan şarkı" anındaki **tamsayıya kırpılmış** şarkı karesinden (`start_frame`)
  geriye uzatılan bir kestirim, kesir kırpması varispeedde (oran ≠ 1) süreye göre ±1 kareyi aşıyor (16 sn'de `start` =
  240000,553 → 240001; gerçek 240000, 17 sn'de 240000,173 → doğru). Referans bir kare kayınca uyuşmayan yalnızca
  kayma: payla referans arasındaki en iyi tamsayı gecikme −1 kareydi ve **bütün örtüşme boyunca** sabitti (motorun ortasında
  bir atlama/yinelenme olsaydı gecikme sürenin ortasında değişirdi). Motor gelen şarkıyı çıkışın tamsayı bir karesinde,
  tamsayı bir şarkı karesinden başlatır (`planned_blend.rs` `begin`), yani karışımdaki ızgara tek başına çalınışla aynıdır.
  Düzeltme (`bench.rs`): tamsayı kayma kestirimin ±1 karelik üç adayından referansa en iyi uyan seçilir; sabit kayma
  olduğundan karışımın ortasındaki bir atlama yine kalıntı olarak görünür. Sonuç (gelen/giden tık): 126 ↔ 124, 8 sn
  −181,3 / −110,2; 16 sn −131,7 / −114,9 (eskiden −27,6); 24 sn −135,2 / −118,8 (eskiden −27,5); 124 ↔ 126, 16 sn −193,8 /
  −119,9; 20 sn −197,2 / −117,5 dBFS. 16 ve 24 sn'deki −132…−135 dBFS (öteki sürelerdeki −180…−197'den yüksek) farkın
  bir kısmının hâlâ kareden küçük bir faz farkından olduğunu gösterir; ayrıca incelenmedi, hedefin (−90 dBFS) altında.
- Testler: `audio::crossfade::bench` `planli_gecis_ayni_tempoda_vurusu_hizalar`,
  `planli_gecis_varispeedle_farkli_tempoyu_hizalar`, `planli_gecis_olcumu_orutusme_suresinden_bagimsiz` (iki BPM çifti,
  8–24 sn); `audio::player` `planli_gecis_*`.

### 4.5 Bas takası (P5; sentetik, 60 sn şarkılar, planlı geçiş 12 sn, aygıt 48 kHz, eşitleme açık)

Aynı plan, iki stil: önce eşit güçlü planlı geçiş (`equalPower`), sonra bas takası (`bassSwap`; örtüşmenin ortasında
60 ms'lik takas, 200 Hz raf, −30 dB). Çiftler `audio::crossfade::bench` testi `bas_takasi_planli_gecisin_bas_cakismasini_giderir`ile
ölçülür (`cargo test --lib bas_takasi_planli -- --nocapture`); ilk satır §4.4'teki 124 ↔ 126 satırını yeniden üretir
(1,006 LU, −0,992 dBTP). "Bas" eşzamanlı çakışmadır (50 ms bloklar, 20–120 Hz); "pencere" eski 0,4 sn pencere ölçüsü
(bas takasında takas penceresinde art arda gelen baslar toplanır, bkz. TASARIM 4. bölüm). Hepsi sentetik çift (aynı davul
sentezi, eş fazlı), gerçek şarkı değil.

| Çift (giden ↔ gelen)   | Bas: önce → sonra (dB) | Pencere ölçüsü (dB) | Yükseklik sıçraması (LU) | Tepe (dBTP)     | Tık giden / gelen (dBFS), önce → sonra | Vuruş %95 (ms)  |
| ---------------------- | ---------------------- | ------------------- | ------------------------ | --------------- | -------------------------------------- | --------------- |
| 124 ↔ 126, hız 124/126 | 3,64 → **0,09**        | 3,79 → 2,35         | 1,006 → **0,302**        | −0,992 → −1,777 | −110,7 / −189,3 → −122,3 / −111,0      | 0,0148 → 0,0148 |
| 126 ↔ 124, hız 126/124 | 3,85 → **0,10**        | 4,03 → 2,09         | 0,875 → **0,404**        | −1,007 → −1,898 | −124,2 / −188,3 → −132,2 / −113,9      | 0,0199 → 0,0199 |
| 120 ↔ 120, hız 1       | 3,81 → **0,09**        | 3,92 → 2,17         | 0,798 → **0,128**        | −1,666 → −3,716 | −111,3 / −190,1 → −122,6 / −113,6      | 0 → 0           |

- Hedefler (M2): bas ≤ +1 dB (0,09…0,10 dB), yükseklik sıçraması ≤ 1 LU (0,13…0,40), tepe ≤ −1 dBTP (−1,78…−3,72),
  tık ≤ −90 dBFS (en kötü −111 dBFS), vuruş %95 ≤ 10 ms (0,015…0,020 ms; bas takası zamanı oynatmaz: öncekiyle aynı).
  Üçü de tutuyor; §4.4'te hedefin hemen dışında kalan 124 ↔ 126 yükseklik (1,006 LU) ve tepe (−0,992 dBTP) da içeri girdi
  (sebep, eş fazlı iki davulun artık aynı anda gelmemesi).
- **Kapsam (yalnızca 12 sn):** bu tablodaki "üçü de tutuyor" sonuçları yalnızca 12 sn örtüşmede ölçüldü; 16 sn ve diğer
  uzunluklar ölçülmedi (16 sn'deki eski tık bulgusu tezgâh hatasıydı, §4.4). Üç sentetik çift, gerçek şarkı yok.
- **Hüküm ölçüsü:** `verdict.bass` artık bütün geçişlerde (P1, P2 düz geçiş ve planlı dahil) eşzamanlı ölçüden
  (`bassSimultaneous`) verilir; eski pencere ölçüsü (`bass`) yalnızca raporda durur, hükümde kullanılmaz. Eşzamanlı
  ölçünün sınırı bloktur (50 ms): dönüşümlü kick'ler 250 ms kayıkken 0,38 dB verir (çakışma sayılmaz, doğru); 20 ms kayık
  (flam) aynı bloğa düşer ve 3,16 dB verir (yakalanır). Yani 50 ms'den kısa kayıkla üst üste binen baslar çakışma
  sayılır, 50 ms'den uzun kayıkla art arda gelenler sayılmaz; arada blok sınırına denk gelen kayıklar kaba çıkar. Test:
  `esazamanli_bas_olcusu_donusumlu_kicklerde_bloklara_gore_ayirir`.
- **Tık sayısı (−111 dBFS) neyi doğrular, neyi doğrulamaz:** payı, tek başına çalınışın **aynı süzgeçten geçmiş** hâliyle
  karşılaştırır. Doğruladığı: motorun akıtma/hizalama/kazanç bağlantısında atlanan, yinelenen, kaymış örnek ve kazanç
  sıçraması yok. Doğrulamadığı: süzgecin kendi süreksizliği (aynı kod iki tarafta, görünmez). Bunun için ayrı, süzgeçten
  bağımsız kapı eklendi: karışım çıkışının ≤ 500 Hz bandında en büyük üçüncü fark / eşit güçlü karışımınki ≤ 1,5
  (`bassSmoothnessRatio`). Üç çiftte 0,81…0,82. Dişi, saf bas sinyalinde gösterildi: rampalı takas 1,46, aynı kazancın
  rampasız sıçraması 9,7 katı (test `bas_duzgunluk_kapisi_rampasiz_sicramayi_yakalar`; süzgeç düzeyinde
  `rampada_tik_yok` / `tik_denetimi_ani_sicramayi_yakalar`: sıçrama girişin 330 ve 2 300 katı). Sınır: gerçek çift
  ölçümünde gürültü/kick tabanı kapının duyarlılığını düşürür; dişi temiz bas sinyalinde gösterildi, çiftlerde değil.
- Payların toplamı karışıma eşit kalır (doğrusallık kalıntısı −240 dBFS, yani bit bit): süzgeç doğrusal ve her kaynakta
  ayrı; eşit güçlü stilde −16…−20 dBFS çıkmıştı (taşma korumasının devreye girmesinden olduğunu varsayıyorum, ayrıca doğrulamadım).
- Zaman tabanı: payın tek başına çalınışa göre kayması |0,05| ms'nin altında (testte denetlenir).
- Ölçülmeyenler: gerçek şarkı çiftleri (sahibinin bilgisayarı), kulakla bas takası kalitesi (kör test; yol haritası
  P5 öldürme ölçütü), CPU maliyeti.
- **Bulgu kapandı (11 Kasım 2026):** 126 ↔ 124 BPM'de 16 sn örtüşmedeki −27,6 dBFS tık ölçüsü motorun değil ölçüm
  tezgâhının hatasıydı (gelenin referansı bir kare kayıyordu; §4.4). Bas takası testleri yine 12 sn örtüşmede; başka
  uzunluklarda bas takası henüz ölçülmedi.

## 5. Bulgular (düzeltmesi ayrı iş)

1. **Zaman tabanı farkı yok** (4.2). Opus'taki 0,15 ms ve taşma korumasının 1,5 ms'si bilinen, küçük, iki şarkıya eşit.
2. **Analizin ilk vuruşu dosyanın ani başlangıcına konuyor** (klasik izleyici, model yok): gelen şarkının (ilk vuruşu
   0,1 sn) analizdeki ilk vuruşu 0,015 sn'de (analizin ilk karelerinde); 120 ↔ 120 çiftinde 5 ve 2 sn'lik geçişlerde analizin
   vuruşlarıyla %95 234 ms çıkıyor (bilinenle 150 ms). Gelen şarkının girişi tam bu bölgede olduğu için P4'ün hizalaması
   ilk vuruşlara güvenmemeli (Izgara 2.0, P3). Sentetik sinyal sessizliksiz başlıyor; gerçek şarkılarda sıklığı ölçülmeli.
3. **Klasik izleyici 121,2 BPM'lik sentetiği 48,4 BPM buldu** (120,6 ve 124'te doğru): analizin vuruşlarıyla %95
   saniyelerce. Ritim modeliyle yeniden ölçülmeli (P3).
4. Düz eşit güçlü geçiş: bas +3,3–3,4 dB (10 sn), vuruş farkı tempo farkıyla doğrusal; yükseklik (0,1–0,25 LU), tepe ve
   tık hedeflerin içinde.

## 6. Sınırlar ve sıradaki

- Ses aygıtının gecikmesi ve gerçek zamanlı takılmalar ölçülmez (çevrimdışı). Ritim modeli kurulu değilken analiz klasik
  izleyicidir; gerçek çiftler sahibinin bilgisayarında modelle ölçülecek (`docs/dj/YEREL-OTURUM.md`).
- Bas ölçütü payların karışımdaki (eğrili) düzeyini kullanır; süzgeçli stillerde (P5, P7) de geçerlidir (payların
  çalınışı aynı yoldan). Bas takasında hüküm eşzamanlı ölçüden verilir (art arda gelen baslar çakışma sayılmaz; §4.5). Tık ölçüsü düzgün sinüste tek örneklik kaymayı tepelerde kısmen kazançla açıklayabilir; kaymayı
  ayrıca `blendVsSolo` ölçer.
- Plan P4b ile yalnızca uzunluk değildir: `cueOutSecs`, `cueInSecs`, `overlapSecs`, `varispeed` (hepsi birlikte) planlı
  geçişi ölçer; hiçbiri yoksa P1'in düz geçişi (`lengthSecs`).
