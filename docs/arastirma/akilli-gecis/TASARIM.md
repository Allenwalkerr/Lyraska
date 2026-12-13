# Akıllı Geçiş — tasarım notu (Faz 6, 1. bölüm)

7 Kasım 2026. Bu bölüm iki şarkıyı üst üste çalabilen motoru ve düz, eşit güçlü geçişi getirir.
Vuruş/cümle hizalaması, tempo eşitleme ve otomatik sıralama sonraki bölümlerdir (aşağıda).

**Parça 1 kullanıcıya sunulmaz** (proje sahibi, 7 Kasım 2026: "düz geçiş istemiyorum"). Düz eşit güçlü karışım
yalnızca motorun zeminidir; geçiş ancak vuruş/cümle hizalı geçişle (yol haritası P4) birlikte arayüze çıkar. Bu
yüzden Ayarlar'da geçiş seçimi yoktur; çekirdekteki ayar (`PlaybackOptions.crossfade_secs`, komut, motor) kalır,
varsayılanı 0 (kapalı) ve testleri çekirdekte durur.

## Ne yapar

- Çekirdek ayarı: 0 / 2 / 5 / 10 sn (`PlaybackOptions.crossfade_secs`, kalıcı; eski ayar dosyasında alan yoksa
  0; arayüzde düğmesi yok, yukarıya bakın). **Varsayılan kapalı**: akış bugünkü boşluksuz çalmayla bit bit aynıdır.
- Açıkken, şarkı **kendiliğinden** bitip sıradaki şarkı biliniyorsa (boşluksuz geçişin "sıradaki" düzeneği),
  giden şarkının son N saniyesi gelenin ilk N saniyesiyle üst üste çalar: giden `cos`, gelen `sin`
  (`crossfade::gains`, kare ortasından örneklenir; her karede `giden² + gelen² = 1`).
- Geçiş yapılmayan durumlar (boşluksuz çalınır):
  - **bit-perfect** (örnekler değişmeden gitmeli; çözme tarafı yalnızca paylaşımlı modda bekletir). **Karar
    verildi** (proje sahibi, 7 Kasım 2026; `docs/gorev/20-BOLUM-II-DJ.md` §9 Aşama E, "çıkış modu"): bit-perfect'te
    geçiş yok; Otomatik DJ orada da sıralar ama karıştırmaz, şarkılar boşluksuz art arda çalar. Gerekçe: kullanıcı
    bu modu sese dokunulmasın diye seçer; modu geçiş için geçici kapatmak aygıt değişimi demektir.
  - **albüm sırası** (`crossfade::album_order`). Kesintisiz albümler (canlı kayıt, konsept albüm) bölünmez.
    Karar tek yerde, albüm eşitlemesiyle aynı bilgiyle verilir:
    1. Önce çalma sırasının bilgisi: arayüz sıranın bir albümün sırası olduğunu bildirdiyse (`playback_album_order`
       → `LoudnessControl::album_in_order`; akıllı eşitleme kapsamı da buna bakar) aynı albümden ardışık iki şarkı
       arasında geçiş yapılmaz; tekrar açıkken sondan başa dönüşte de (şarkı numarası azalsa da).
    2. Bildirmediyse (karışık sıra, içinde bir albümün ardışık şarkıları olan çalma listesi) yedek olarak şarkı
       çiftine bakılır (`crossfade::album_continues`: (disk, şarkı no) artıyor). Arayüzün bayrağı yalnızca bütün
       sıra tek albümken açıktır; çalma listesindeki canlı albüm parçası bu yedek olmadan bölünürdü.
    3. Her iki durumda da iki şarkının albüm adı (boş ya da yalnızca boşluk değil) ve albüm sanatçısı (yoksa
       sanatçı) aynı olmalı: **etiketsiz dosyalar hiçbir zaman aynı albüm sayılmaz** (bayrak açık olsa da; bayrak
       sıra değişirken bir an eskimiş olabilir). Kütüphanenin çoğu albümsüz olduğu için bu önemlidir.

    Seçimin nedeni: bayrak arayüzün kütüphane bilgisinden gelir ve albüm eşitlemesiyle aynı anlamı taşır (iki
    kural birbirinden ayrılmaz); şarkı çifti kuralı ise bayrağın göremediği durumu (karışık sıradaki albüm
    parçası) kapatır. Testler: `crossfade::albumun_sirasi_once_…`, `player::siranin_album_bilgisi_…`.

  - elle **"Sonraki"** (yeni oturum açar; 1. bölümde geçiş yok).

## Karıştırma çözme tarafında

ROADMAP: "tempo eşitleme ses iş parçacığında değil çözme tarafında". Gerçek zamanlı ses iş parçacığına yeni iş
eklenmedi; halka tampona **karışmış** örnekler gider.

1. Geçiş açıkken çözme iş parçacığı şarkının son N saniyesini halka tampona yazmadan bekletir
   (`crossfade::TailHold`). Bu yalnızca bir gecikmedir: akıştaki kare hesabı (`converter_origin +
input_end_frame`) değişmez, boşluksuz geçiş (albüm sırası) bekletme sürerken de aynen çalışır.
2. Şarkının dosyası bitince sıradaki açılır. Geçiş yapılacaksa giden şarkının dönüştürücüsü boşaltılır,
   kuyruktaki son `L = min(N, kalan)` kare ayrılır (gelen şarkı kısaysa daha az, aşağıda).
3. Gelen şarkı **kendi dönüştürücüsüyle** aygıtın hızına ve kanal sayısına çevrilir (ör. 44,1 kHz ve 32 kHz mono,
   48 kHz stereo aygıt); ilk `L` karesi giden kuyrukla, kuyruğun yerinde karıştırılır
   (`TailHold::blend_last` → `crossfade::mix_in_place`).
4. Karışım ve gelenin devamı yine kuyruktan geçer (sonraki geçiş için gelenin sonu da bekletilir).

Maliyet: açılışta ve sarmada ilk ses için N + 0,25 sn çözülmesi gerekir. Süresi **ölçülmedi**; 192 kHz çok kanallı
şarkıda ya da yavaş diskte ön dolumun 3 sn sınırını (`PREFILL_TIMEOUT`) zorlayabilir (sınır aşılırsa çalma yine
başlar, ilk anda takılma olabilir). Arayüze çıkmadan önce gerçek bilgisayarda ölçülmeli. Geçiş kapalıyken kuyruk
boş kalır, ek iş ve bellek yoktur.

**Bellek** (çözme iş parçacığında, gerçek zamanlı yolda değil): kuyruk ve gelen şarkının başı önceden ayrılmaz,
ihtiyaç oldukça büyür; her biri en çok `crossfade::MAX_HOLD_SAMPLES` = 4 milyon örnek (32 MB, `f64`). 10 sn stereo
48 kHz ~7,7 MB; 192 kHz stereo ve 48 kHz 7.1'de 10 sn sınırın içinde; 192 kHz 7.1'de (10 sn 123 MB olurdu) geçiş
sınıra göre ~2,6 sn'ye kısalır. Karışım kuyruğun yerinde yapılır (`TailHold::blend_last`, kopya yok): en çok iki
tampon (~64 MB). Geçişten sonra dilim tamponu halka tampona yazılınca 512 KB'a küçülür (`decode_thread::recycle`);
kuyruğun belleği geçiş açıkken tutulur (her şarkının sonu için yine gerekir), geçiş kapatılınca bırakılır
(`TailHold::trim`). Testler: `player::geciste_bekletilen_son_bellek_sinirini_asmaz`,
`player::gecisten_sonra_dilim_tamponu_kuculur`, `crossfade::gecis_kapatilinca_kuyrugun_bellegi_birakilir`.

**Kısa gelen şarkı:** gelen şarkı geçişten kısaysa (geçiş için çözülürken bitti) geçiş onun yarısına kısalır
(`crossfade::overlap_for_incoming`): "çalan şarkı" onun içinde değişir, sonraki şarkıya geçiş de kalanında yapılır.
Bir geçiş, önceki karışımın sonundan önce başlamaz; üç şarkı üst üste binmez. Test:
`player::gecisten_kisa_sarki_yarisinda_girer_yarisinda_sonrakine_gecer`.

**Geç bildirilen sıradaki (bağımsız inceleme, 7 Kasım 2026):** arayüz sıradakini ancak önceki sınır duyulunca
bildirir (`usePlayback`). Kuyruk her şarkının son N sn'sini beklettiği için çözme iş parçacığı dosyanın sonuna
duyulanın N + 2 sn önünde varır; eskiden o an sıradaki yoksa şarkı biterdi: albüm sırasında N + 2 sn'den, geçişten
sonra 1,5·N + 2 sn'den kısa şarkı zinciri koparırdı (N = 10'da 12/17 sn; kısa ara parçalar albümü bölerdi). Şimdi
dosya sonunda sıradaki yoksa ve son bekletiliyorsa şarkı bitirilmez: bekletilen son, halka tamponda 0,5 sn kalacak
biçimde azar azar çalınır (`TailHold::release`) ve her turda sıradaki yeniden sorulur; gelirse kalan kuyrukla geçiş
(ya da albüm sırasında boşluksuz geçiş) yapılır, kuyruk biterse şarkı biter. Geçiş kapalıyken kuyruk boştur, akış
bit bit aynı. Testler: `player::geciste_kisa_sarkidan_sonraki_sinir_duyulunca_…`,
`player::gecis_acikken_albumun_kisa_sarkisi_sinir_duyulunca_…` (sıradaki yalnızca sınır duyulunca bildirilir).

**Aynı şarkının yeniden bildirilmesi:** çözme sıradakini aldıktan sonra o duyulana kadar (artık N + 2 sn) arayüz aynı
yolu yeniden bildirirse şarkı ikinci kez sıraya girmez (`SharedState::taken_unheard`; oturumun sıradakisi
boşaltılır, arayüz o şarkı duyulunca sırayı yeniden bildirir). Duyulduktan sonra aynı yol (tekrar-bir) yine sıraya
girer. Test: `player::alinmis_ama_henuz_duyulmamis_siradaki_…`, `player::tekrar_birde_sarki_kendisiyle_…`.

### Yol haritasından sapmalar (bilerek)

- ROADMAP Faz 6 "iki şarkı ayrı çözülür, **çıkışta karıştırılır**": karışım çıkışta (ses iş parçacığında) değil,
  **çözme tarafında**. Neden: gerçek zamanlı iş parçacığına ikinci bir halka tampon, ikinci süzgeç zinciri ve
  zamanlama işi eklemek "bellek ayırma / kilit / panik yok" kuralının riskini artırır; tempo eşitleme de zaten
  çözme tarafında olacak (aynı maddede). İki şarkı yine ayrı çözülür ve ayrı dönüştürücüden geçer; ses
  iş parçacığına yalnızca orta noktadaki kazanç oranı eklendi.
- ROADMAP "geçiş uzunluğu **ölçü cinsinden**": uzunluk şimdilik **saniye**. Neden: 1. bölümde hizalama yok; ölçü
  cinsinden uzunluk ancak vuruş/cümle planlayıcısıyla (2. bölüm) anlam kazanır, şarkı haritası olmayan ya da beat
  güveni düşük şarkıda da saniyeye düşülmesi gerekir. Planlayıcı gelince uzunluk ölçüden hesaplanıp motora kare
  olarak verilir; motor değişmez.

## Eşitleme kazancı (karar)

Kazançlar her kapsamda (Parça, Albüm, Akıllı) **o an uygulanan** kazançlardır: `TrackLevels::level` albüm modunda
albümü ölçülmüş şarkıya albüm kazancını, ötekine şarkı kazancını verir. Gelen şarkının albüm değerini çözme
tarafı karışımdan önce `AlbumGains`'ten yazar (önbelleğe erişimi yok); oynatıcı albüm kazancı uygulanırken
sıradaki şarkının değerini önceden bulur (`Player::sync_levels`). Test: `player::geciste_her_kapsamda_…` (Parça,
Albüm, gelenin albümü ölçülmemiş Albüm, Akıllı karışık sıra, Akıllı albüm sırası; her karede beklenen ses, tık
sınırı) ve `player::album_kapsaminda_siradakinin_album_degeri_onceden_bulunur`.

Ses iş parçacığı her karede **tek** bir "çalan şarkının" eşitleme kazancını uygular (`Leveler`). Geçişte iki
şarkı aynı karede çalar; kazançlar şöyle dağıtılır:

- "Çalan şarkı" geçişin **ortasında** (`M = S + L/2`) değişir.
- `r = G_gelen / G_giden` (doğrusal; eşitleme kapalıysa 1). Karışımda `M`'den önce gelenin payı `r` ile çarpılır,
  `M`'den sonra gidenin payı `r`'ye bölünür.
- Ses iş parçacığı `M`'de kazancını tam `r` ile çarpar (`TrackLevels::begin_blend` işaretli sınır,
  `set_blend_ratio`); bu sınırda bugünkü 10 ms iniş/çıkış yapılmaz. Böylece duyulan ses her karede
  `G_giden·cos·giden + G_gelen·sin·gelen` olur, sınırda sürekli (test: `geciste_iki_sarki_da_kendi_esitleme_…`).
- `r` gelen şarkının ölçümünden hesaplanır: oynatıcı sıradakinin analizini oturuma verir
  (`SharedState::next_analysis`), çözme tarafı ölçümü seviye tablosuna yazar. Analiz bitmemişse erken tahmin, o
  da yoksa tipik kayıt varsayımı (−10 LUFS) kullanılır; ölçüm sonradan gelince ses iş parçacığının kazancı
  `M`'den sonra her zamanki gibi 1,5 sn'de yumuşakça hedefe gider (tık yok; geçişin ikinci yarısında giden
  şarkının payı da aynı oranda kayar — bilinen, küçük ve yumuşak bir sapma).
- Oranı ses iş parçacığı sınırı geçerken okur; çözme tarafı oranı, sınırdaki kareleri halka tampona yazmadan önce
  yazar. İşaret (`blended`) sayaçla birlikte görünür: yanlışlıkla 10 ms iniş başlamaz.
- Ekolayzer koruması (`protect`) şarkıya özgüdür; `M`'de hedefi değişir ve her zamanki gibi üstel yaklaşır
  (10 ms / 0,5 sn): ses sürekli, tık yok. Taşmayı sınırlayıcı yine yakalar.
- `ses_yolu_bellek_ayirmaz` testi bu sınırı da geçer.

## Konum, durum, görseller (karar: orta nokta)

- Gelen şarkının `Segment`'i `first_output_frame = M`, `start_frame = (M − S) · (şarkı hızı / aygıt hızı)`
  ile eklenir: `M`'den önce durum, konum ve "şimdi çalan" giden şarkıdır; `M`'de gelen şarkı, konumu `L/2`
  süresinden başlar. `gapless_count` `M`'de artar; arayüz sırayı orada ilerletir ve sonraki şarkıyı bildirir.
- Görseller (`visual_bridge`, `playing_at`) aynı `Segment`'lerden okur: ilk yarıda giden şarkının analizi,
  ikinci yarıda gelenin (konumu `L/2`'den). Görsel Yönetmen'in geçişi koreografe etmesi sonraki bölüm.
- Görsellerin ham dalgası (`waveform`, MilkDrop ve "Kendi resmin" çubukları) halka tampona giden karışımı, eşitleme
  kazancından **önce** okur: geçişte `M`'den önce gelen şarkı `r` kat, sonra giden `1/r` kat görünür (duyulan doğru).
  Dalga her zaman eşitlemesiz okunur; geçişte buna oran da eklenir. Görsel Yönetmen geçişi koreografe ederken bunu
  dikkate almalı.
- Geçiş, giden şarkının "çalan şarkı" olduğu kareden önce başlamaz (kısa şarkılar, art arda geçişler): sınırlar
  hep artan sırada kalır.

## Sarma ve durdurma (karar)

- Sarma ve durdurma bugünkü gibi **çalan şarkıda** yeni oturum açar.
- İlk yarıda (çalan: giden) sarılırsa giden şarkı sarılan yerden açılır, sıradaki yerinde kalır; geçiş giden
  şarkının kalanı kadar kısalır (`L = kalan`; ör. 2 sn geçişte son 1,5 sn'ye sarınca 1,5 sn geçiş).
- İkinci yarıda (çalan: gelen) sarılırsa gelen şarkı tek başına, sarılan yerden çalar.
- Durdurma çalan şarkının başına, duraklatılmış döner. Karışımın ilk yarısında durdurulursa yarım karışım yeni
  oturuma geçmez (tek şarkı), gelen şarkı sırada kalır, `gaplessCount` artmaz; yeniden çalınca geçiş baştan, tam
  yapılır. İkinci yarıda sarılınca gelen şarkı sıradan düşmüş sayılır (`next_consumed`), sayaç geri gitmez.
- Aygıt değişimi sarma gibidir (çalan şarkı kaldığı yerden yeni oturumda): ilk yarıda değişirse geçiş yeni aygıtta
  giden şarkının kalanı kadar yapılır.
- Geçiş süresi şarkının ortasında değişebilir: kapatılınca bekletilen son sırasıyla akışa geçer, sıradaki boşluksuz
  gelir.
- Testler: `geciste_sarinca_gecis_sarilan_yerden_kisalarak_ya_da_hic_olmadan_surer`,
  `geciste_durdurup_sarinca_siradaki_ve_sayac_tutarli`, `gecisin_ilk_yarisinda_aygit_degisince_…`,
  `gecis_sarkinin_ortasinda_kapatilinca_kuyruk_bosalir_…`.

## Testler

- `audio::crossfade`: eğri (eşit güç, uçlar, tekdüzelik), karışımın oranı, kısa gelen şarkı, albüm kuralı,
  kuyruk.
- `audio::normalize`: işaretli sınırda kazanç oranla, inişsiz; ölçüm sonradan gelince yumuşak yaklaşma.
- `audio::player` (sanal çıkış ve çözme döngüsü): kapalıyken bit bit aynı; albüm sırasında bit bit aynı;
  uzunluk, eşit güç (50 ms pencerelerde ±0,5 dB), tık sınırı; yeniden örneklenen şarkılar; eşitleme kazançları;
  konum ve şarkı değişimi; sarma ve durdurma; bit-perfect'te geçiş yok.
- `settings`: eski dosyada kapalı, seçim kalıcı. Arayüzde geçiş seçimi yok (yukarıya bakın).

## Sonraki bölümler bunun üstüne

- **2. bölüm — vuruş/cümle hizalı geçiş (zaman germe yok):** bugün geçiş noktası "giden şarkının son N
  saniyesi"dir. Planlayıcı bunu şarkı haritasından seçilen iki noktaya çevirir: gidenin son cümlesinin başı
  (`S`, şarkı zamanında) ve gelenin ilk cümlesi; uzunluk ölçü cinsinden (8/16/32). Motorda değişecek yer:
  bekletilen kuyruk "son N sn" yerine "S'den sonrası" olur (S şarkı içindeyse giden şarkı S'den sonra kısılır,
  sonu atılabilir), gelen şarkı `next.seek()` ile kendi giriş noktasından açılır, `Segment.start_frame` buna
  göre. Güvenlik kuralı (tempo farkı > %8, değişken tempo, düşük beat güveni) bu eşit güçlü düz geçişe düşer.
  Sarmada geçiş şarkı zamanına bağlı olacağı için "sarılan yerden aynı geçiş" doğal olarak gelir.
- **3. bölüm — tempo eşitleme (zaman germe):** gelen şarkının dönüştürücüsünün yerine (ya da önüne) perdeyi
  koruyan germe (Signalsmith Stretch / Rubber Band, ölçülerek) çözme tarafına girer; karışım yeri aynı
  (`blend`). Konum hesabı için `Segment.rate_ratio` geçiş boyunca değişken olur: geçiş için ayrı bir
  "gerilmiş bölüm" kaydı (başlangıç, oran eğrisi) eklenir. Ses iş parçacığına yine iş eklenmez.
- **4. bölüm — Otomatik DJ sıralaması:** motor yalnızca "sıradaki"yi ister; sırayı seçen katman arayüzde ya da
  çekirdekte ayrı durur ve `set_next` ile bildirir. Geçiş türü ve uzunluğu şarkı çifti başına `set_next`'e
  eklenecek bir "geçiş planı" ile gelir (bugün tek global ayar).
- Açık: geçiş stilleri (bas takası, yankılı çıkış) `crossfade::mix_in_place`'in yerine geçen süzgeçli karıştırıcılar;
  "geçişi dinle" önizlemesi aynı `blend`'i ayrı bir oturumda çalar.

## 2. bölüm: planlayıcı (P4a, yapıldı; motor bağlantısı 3. bölümde)

`audio/transition_plan.rs` saf bir hesaptır: ses yoluna, çözme iş parçacığına ve analize dokunmaz. Girdisi iki
şarkının küçük özeti (`PlanInput`: tempo, değişken tempo, ölçü ve güveni, aksak mı, ölçü başları, bölümler, güvenli
droplar, süre, LUFS, tempo ölçüm hatası); `PlanInput::from_analysis(&SongMap, &BeatGrid, süre, lufs)` bugünkü analizden
doldurur ve **P3a'ya bağlıdır (P4a-2)**: tempo `SongMap.grid_fit.bpm_exact`'ten gelir (`BeatGrid.bpm` 0,1'e yuvarlı:
124,04 ile 123,96 "fark 0" sayılır, 16 ölçüde ~25 ms kayardı); `bpm_exact` 0 ya da geçersizse tempo 0 olur ve plan
`Safe` (yuvarlı tempoya düşülmez). `dj_ready` her zaman `Some(grid_fit.dj_ready)`; `grid_residual_ms` = uydurma
artığının %95'i (bilgi). Ritim sürümü 10 öncesi kayıtta `grid_fit` varsayılandır (`bpm_exact` 0, `dj_ready` false):
analiz eksik sayılır ve plan `Safe` olur; kütüphane yeniden hesaplanınca (ritim sürümü 10) dolar. Çıktı `TransitionPlan { style, out_at_secs,
in_at_secs, bars, overlap_secs, varispeed_ratio, reason }`; `pitch_cents()` perde kaymasını verir. Aynı girdi aynı planı
verir.

**Sıra ve kurallar** (`plan_transition`):

1. **Güvenlik → `Safe`** (5 sn düz geçiş; P1 motoru): analiz eksik; `dj_ready == Some(false)`; değişken tempo; aksak
   ölçü; ölçü 4 değil; ölçü güveni < 0,5; tempo farkı > %8. Tempo farkı oktavdan bağımsızdır: gelenin tempo oranı
   `giden / (gelen · 2^round(log2(giden / gelen)))` (70 ↔ 140 uyumlu). %8 eşiği Raveform ölçümünden (B1): ardışık
   çiftlerin %93,8'inin özgün tempo farkı %8'in altında; ötesi zaman germe (P6) işi. Her iki şarkıya da uygulanır.
2. **Varispeed**: fark ≤ %2 ise gelen şarkı giden şarkının temposuna çekilir (`varispeed_ratio` = oran; perde en
   çok 1200·log2(1,02) ≈ 34,3 sent (belgede ≤ ~35 sent), sahibinin 7 Kasım kararı), vuruş kayması kalmaz. Fark < 10⁻⁴ ise oran tam 1.
   `PlanConfig::allow_varispeed = false` ile kapatılabilir.
3. **Kayma sınırı** (varispeed uygulanmadığında: fark > %2 ya da ayar kapalı): iki şarkının vuruşları örtüşme boyunca
   en çok 10 ms ayrışabilir, yani **örtüşme süresi ≤ 0,010 sn / |Δtempo/tempo|**. Uzunluk 16 → 8 → 4 ölçüden bu sınıra
   sığan ilkidir; 4 ölçü bile sığmazsa `Safe`. Sayılarla: %2,1 farkta sınır 0,48 sn, 4 ölçü ise ≥ 6 sn; yani varispeed'siz
   hizalı geçiş ancak fark ≈ %0,04'ün altında mümkün (124 BPM'de 8 ölçü 15,5 sn için fark ≤ %0,065). Varispeed
   açıkken %2'nin üstü pratikte hep `Safe`; çaresi P6.
4. **Hizalı geçiş**: uzunluk 16 ölçü (B1: ortanca örtüşme 16,5 ölçü), sığmazsa 8, en az 4 (giden şarkının ölçüsüyle;
   örtüşme saniyesi `bars · 240 / BPM`, ≤ 60 sn). **Giden şarkıdan çıkış** = ölçü başlarından cümle başı (ilk ölçü
   başından sayılan 8 ölçünün katı), şarkının ilk yarısından sonra, örtüşme şarkı bitmeden sığacak. Puan: bölüm sınırı
   +3 (`Section` başlangıcı yarım ölçü içinde), sınırın öncesindeki bölümde güvenli drop varsa +2 ("drop sonrası"),
   çıkış bölümü (son bölüm ve enerjisi öncekilerin ortalamasından düşük) +2, 32 ölçülük katı +1 / 16'lık +0,5, şarkıdaki
   konum (0..1; eşit puanda daha geç). B1: giden şarkı çıkışı drop sonu %35, outro %28, cooldown %21. **Gelende giriş** =
   ilk ölçü başı (B1: intro %42, buildup %24); gelen şarkıdan tüketilen süre (`örtüşme · varispeed`) şarkıya sığmalı.
5. Her karar kısa Türkçe `reason` taşır ("124 → 126 BPM, %1,6 hız eşitleme (27,8 sent), 16 ölçü, drop sonrası";
   güvenli geçişte "Kısa güvenli geçiş: …nedeni").

**Tempo ölçüm hatası payı (P4a-2).** Varispeed'den sonra kalan fark sıfır varsayılmaz: ölçülen tempolar kesin
değildir ve varispeed oranı da onlardan hesaplanır, yani hata orana taşınır. Her şarkı için göreli tempo hatası
`e = max(1e-5, 3 · σ_b · bpm / 60)`; `σ_b = σ · sqrt(12 / (N (N² − 1)))` en küçük kareler doğrusunun eğim hatası
(saniye/vuruş), `σ = artık_%95 / 1,96` (normal dağılımda |x|'in %95'i 1,96σ), `N` = bölümlerin vuruş sayısı
(`Σ round((end − anchor) · bpm / 60) + 1`; bölüm yoksa 32, `dj_ready`'nin alt sınırı). Taban 1e-5 (125 BPM'de
0,0013 BPM): 20 ms'lik kare ızgarasının ve modelin sistematik kaymasının ortalamayla silinmeyen payı; 16 ölçüde
iki şarkıda ≈ 0,6 ms. Tipik bir şarkıda (artık %95 ≈ 10 ms, N 400) istatistiksel hata ≈ 1,4e-5, tabanla aynı mertebe (artık %95 ≤ 7 ms ise taban baskın). Artık
bayrak eşiklerine yakın ve vuruş azsa hata büyür (σ 30 ms, N 40 → 2,6e-3). Çift için en kötü durum toplamı
`e_çift = e_giden + e_gelen`; örtüşme boyunca beklenen kayma `T_örtüşme · (Δ + e_çift) ≤ 10 ms`, `Δ` varispeed
uygulandıysa 0, değilse tempo farkı. Yani **örtüşme ≤ 0,010 / (Δ + e_çift)**; 16 → 8 → 4 ölçüden sığan ilki,
sığmazsa `Safe` (gerekçe "kalan tempo farkı ve ölçüm payı %… ile en az 4 ölçüde 10 ms'den fazla kayar"). Örnek:
iki şarkıda 2e-4 → toplam 4e-4 → 25 sn: 124 BPM'de 16 ölçü (31 sn) sığmaz, 8 ölçü (15,5 sn) sığar. Bilinmeyen ya da
sonlu olmayan artık/tempo → hata sonsuz → analiz eksik → `Safe`.

**Bilinen sınırlar:** tempo farkı simetriktir (`max/min − 1`, oktav düzeltmesinden sonra; eşiklerde 1e-9 kayan nokta payı);
oktav eşleşmesinde (140↔70) gelenin ölçüsü iki kat uzun/kısa olduğundan cümle hizası yalnızca ilk ölçü başında tutar
(`reason`'a "yarım/çift tempo eşleşmesi" yazılır); planın en uzun örtüşmesi `PlanConfig.max_overlap_secs` ile sınırlıdır
(motorun planlı örtüşme sınırı, 60 sn); bozuk (NaN, negatif) zaman girdisi `Safe`'e düşer; bölüm türü (intro/outro) analizde yok, çıkış bölümü enerjiden çıkarılır; gelen şarkının girişi
bugün hep ilk ölçü başı (sessiz giriş kırpma, buildup seçimi ileride); motor bugün en çok 10 sn geçiş kabul eder
(`crossfade::MAX_SECONDS`) ve bekletme kuyruğu `MAX_HOLD_SAMPLES` ile sınırlı; planlı geçiş bu sınırlara bağlı
değildir (akıtılarak karıştırılır, 3. bölüm).

## 3. bölüm: motor bağlantısı (P4b, yapıldı)

Planlayıcının planı motorda uygulanır: giden şarkı planın çıkış noktasından kısılır, gelen şarkı giriş noktasından
(gerekirse hız oranıyla) açılır, ikisi planın örtüşme süresince eşit güçle (P1'in eğrisi) üst üste çalar. Ayrı bir
arayüz ayarı yoktur: planlı geçiş, geçiş ayarı (`crossfade_secs`) > 0 iken ve plan varken yapılır. Parçalar:

- `audio/crossfade/planned.rs` (saf): `EnginePlan { out_at_secs, in_at_secs, overlap_secs, speed }`,
  `EnginePlan::from_plan` (yalnızca `Aligned` plan ve sağlam değerler; `Safe` ya da saçma plan `None`), `window`
  (pencerenin çıkış karesi), `scale_for_speed` (giden şarkı hızlı çalınıyorsa planlayıcı girdisinin ölçeklenmesi).
- `player/planned_blend.rs`: çözme iş parçacığında planlı karışım.
- `player/next_track.rs`: `Player::refresh_plan` planı yapar ve ortak duruma (`SharedState::next_plan`) yazar.

**Plan nerede yapılır.** `Player::status` (arayüz sık sorar) `refresh_plan`ı çağırır. Plan yalnızca geçiş açıkken,
bit-perfect değilken ve çözülen şarkı ile sıradaki şarkının analizi **bitmişken** (harita, ızgara, ses yüksekliği ölçümü,
kesilmemiş) yapılır; girdiler (şarkı çifti, giden şarkının hızı, iki analizin ritim sürümü) değişmedikçe iş yapmaz.
Plan `plan_transition(giden, gelen, PlanConfig::default())`tir (`allow_varispeed` açık). Sonuç `Safe` ise ya da analiz
hazır değilse ortak duruma plan yazılmaz ve P1'in bekletmeli düz geçişi **aynen** çalışır (bit bit aynı; mevcut P1
testleri değişmedi). Yeni oturum açılınca (aç, sar, durdur, aygıt değişimi) plan sıfırlanır ve yeniden yapılır.

**Zaman eksenleri.** Planlayıcı zamanları bir şarkının _çalma zamanındadır_ (ölçü süresi o şarkının çalma hızına
göre). Birinci şarkı normal hızdadır; ama aşağıdaki karar gereği gelen şarkı hızlı kalır, sonraki geçişte giden o olur:
bu yüzden giden şarkının girdisi hızına göre ölçeklenir (`scale_for_speed`: tempo × hız, zamanlar ÷ hız) ve planın
`out_at_secs`'i motora şarkı zamanına geri çevrilerek verilir (`× giden hızı`). Gelen şarkı `in_at_secs`'e (kendi
şarkı zamanı) `Decoder::seek` ile sarılır; örtüşme çalma saniyesidir ve gelenden `örtüşme · hız` saniyelik şarkı tüketir.
Hız `Converter::with_speed` ile (keyfi oranlı sinc yeniden örnekleme; aygıt hızına çevirme ile aynı adımda) uygulanır.

**Çözme tarafı (akıtılan karışım).** Bekletmeli düz geçiş giden şarkının sonunu halka tampona yazmadan tutar (bellek
`MAX_HOLD_SAMPLES` ile sınırlı). Planlı geçişte pencere şarkının ortasındadır ve uzun olabilir (16 ölçü ≈ 30 sn), bu
yüzden bekletme yok: pencereye gelince gelen şarkı açılır; giden şarkının her çözülen dilimiyle aynı uzunlukta gelen
şarkı dilimi çözülüp `crossfade::mix_range` ile karıştırılır (parçalara bölünmüş karışım tek parçalı `mix_in_place`
ile bit bit aynıdır). Bellek dilim kadardır, halka tampon beslenmeye devam eder, takılma riski yoktur. Pencere
bitince giden şarkının kalanı atılır, çözme gelen şarkının dönüştürücüsüyle sürer (`Handover`). Bekletmeli geçişte
olduğu gibi gelen şarkının eşitleme kazancı karışımın oranıyla dağıtılır ve "çalan şarkı" geçişin ortasında
değişir (`attach_blend`).

**Konum, süre, görseller (varispeed).** `Segment` bir `speed` ve `rate_ratio = şarkı hızı · speed / aygıt hızı`
taşır; konum `start_frame + (kare − ilk kare) · rate_ratio` olduğundan **çalma konumu hep şarkı zamanındadır**:
kullanıcıya görünen konum ve süre şarkının kendi saniyeleridir (hızlı çalınan şarkıda konum duvar saatinden %2 hızlı
ilerler, süre değişmez), görseller analizi o şarkı zamanından okur (duyulan ses ile analiz karesi aynı içerik). Ölçüm:
her iki şarkıda çalma ↔ çözücü zaman farkı |0,05| ms'nin altında (varispeed'li gelen şarkı dahil).

**Karar: örtüşmeden sonra hız ne olur? — oranla kalır.** Seçenekler: (a) oranla sürer, (b) yavaşça 1'e döner. (b)
zamanla değişen oran ister (perde süren bir kayma olarak duyulur, ek karmaşıklık, konum hesabı integral olur) ve
kazandırdığı yalnızca ≤ ~35 sent; (a) tek sabit oran, konum hesabı doğrusal kalır, yeniden örnekleyici değişmez.
Perde sapması 1200·log2(oran) ≤ 34,3 sent (şarkının tamamında sabit). Birikmez: bir şarkının hızı her zaman _kendi_
özgün temposuna göredir (`çalınan giden tempo / gelenin tempo`), zincirde bir şarkının hızı öncekilerin hızlarının
çarpımı değildir; ama giden hızlı çalındığı için gelenin hedef temposu da kayar (zincirleme sürüklenir). Motor hızı
mutlak olarak `|hız − 1| ≤ %5` ile sınırlar (`MAX_SPEED_DEVIATION`); aşan plan `Safe` sayılır. Bilinen sınır:
kullanıcı sararsa/oturum yeniden açılırsa şarkı normal hızda sürer (konum şarkı zamanında korunur).

**Sınırlar (tutarlılık).** Planlı örtüşme `MIN_OVERLAP_SECS` = 1 … `MAX_OVERLAP_SECS` = 60 sn (planlayıcı ≥ ~5 sn,
≤ `ENGINE_MAX_OVERLAP_SECS` = 60 sn verir; bu sabit doğrudan `planned::MAX_OVERLAP_SECS`'tir: planlı geçiş akıtılır,
bellekte yalnızca bir dilim tutulur, eski 41,7 sn sınırı boşluksuz kuyruğun `MAX_HOLD_SAMPLES`'inden geliyordu). Planlı geçişin sınırı bellek değil politikadır
(akıtılır). Bekletmeli düz geçiş değişmedi: `MAX_SECONDS` = 10 sn ve `MAX_HOLD_SAMPLES` = 4 000 000 örnek (her biri,
≈ 32 MB; son ve gelen başı) üst sınırı korunur. Gelen şarkının analizi giderken `Mix` bellekte dilim kadar kare tutar
(birkaç yüz KB).

**Yarım kalma.** Plan, pencere başlamadan: sıradaki değişirse, gelen açılamazsa, albüm sırasına dönerse bırakılır ve
bekletmeli düz geçiş (ya da albüm sırasında boşluksuz) devralır; hiçbir örnek kaybolmaz. Plan geç gelir
(pencerenin başı çoktan çözülmüşse) kullanılmaz. Dosya pencere bitmeden biterse kalan pencere sessizlikle tamamlanır. Bekletme kuyruğu pencere başına kadar yerinde kalır
(pencereden önceki kareler kuyruktan geçer) ve yalnızca gelen şarkı açılabilince boşaltılır; plan bırakılırsa P1 tam
kuyrukla devralır.
Albüm sırasında, geçiş kapalıyken (`crossfade_secs` = 0) ve bit-perfect'te planlı geçiş yoktur (akış boşluksuz
çalmayla bit bit aynı).

**Ölçüm.** `examples/gecis_olcum.rs` planlı geçişi ölçer (`--plan plan.json`: `cueOutSecs`, `cueInSecs`,
`overlapSecs`, `varispeed`; ya da `--planli`: planı planlayıcı yapar). Sentetik sonuçlar: `docs/dj/OLCUM-PROTOKOLU.md` §4.4.
Sentetik şarkılarda `--planli` çifte göre değişir: ölçü güveni (her vuruşta aynı kick, ölçü başı vurgusu yok) ve ızgara
artığı BPM'e göre dalgalandığı için 120 ↔ 121 çifti "DJ'e hazır" çıkar ve `Aligned` plan verir (çıkış ≈ 49,75 sn,
giriş ≈ 0,015 sn, 32 sn, hız ≈ 0,9917; `audio::player` `oynatici_hizalanabilir_ciftte_...` bunu uçtan uca sınar),
120 ↔ 124 ve 120 ↔ 120 çiftlerinde gelen şarkı hazır sayılmaz ve plan `Safe` olur. Hazır olmayan çiftte planlı yol
`--plan` ile ölçülür.

**Bilinen sınır (kayıplı dosya).** MP3/AAC gibi kayıplı dosyada giriş noktasına sarmadan sonra çözücü ön ısınması yok
(ilk dilimler çözücü durumu oturmadan çözülür); gelen şarkının payı karışımda 0 kazançla başladığı için duyulmaz,
ama giriş noktası ilk ölçü başından çok sonraysa ilk milisaniyelerde küçük bozulma olabilir.

## 4. bölüm: bas takası (P5, yapıldı)

Planlı (`Aligned`) geçişte aynı anda tek bas duyulur: örtüşmenin ortasındaki ölçü sınırında gidenin bası iner,
gelenin bası açılır. Bas dışında karışım eşit güçlüdür, ama raf yalnızca basta değil 120–400 Hz'te de etkilidir (aşağıda Karar 2). Kod: `audio/crossfade/bass_swap.rs` (saf hesap),
`player/planned_blend.rs`'te `Mix::mix_into` karışımdan önce çağırır (çözme iş parçacığı; ses iş parçacığına bir şey
eklenmedi). Kullanıcı ayarı yok; çekirdek bayrağı `CrossfadeControl::bass_swap` (`bass_swap::DEFAULT_ENABLED`;
`CrossfadeControl::default()` açık kurar (üretim `PlayerState::default()` ile kurulur), `CrossfadeControl::new` kapalı bırakır). Yalnızca planlı geçişte çalışır: `Safe`, plan
yok, P1 bekletmeli geçiş, albüm sırası, geçiş kapalı, bit-perfect aynen (bit bit aynı; bayrak yalnızca `PlannedBlend`
tarafından okunur). Testler: `crossfade::bass_swap`, `audio::player` `planli_gecis_bas_takasi_*`,
`audio::crossfade::bench` `bas_takasi_*`.

**Karar 1: ayrıştırma değil alçak raf.** İstek, ayrıştırmanın toplamının (bas + kalan) kazançlar 1 iken girişe eşit
olmasıydı. Üç aday:

- _Linkwitz–Riley (LR4) alçak + yüksek:_ toplam düz değil, **tüm geçiren**dir (genlik 1, faz kesim frekansında 180°,
  yukarıda 360° döner). Süzgeç yalnızca pencerede çalışacağı için pencerenin girişinde ham sinyalden faz
  döndürülmüş sinyale geçilirdi: dalga biçimi sıçrar (tık). Kaldırmanın yolu süzgeci her zaman yolda tutmak ya da
  ham ↔ süzülmüş arasında uzun bir geçiş (kesim çevresinde çentik) olurdu.
- _Çıkarmalı tamamlayıcı (`kalan = giriş − alçak(giriş)`):_ toplam girişe tam eşit, ama kalan, bas bandında
  yeterince kısmaz: alçak geçirenin faz gecikmesi yüzünden `1 − H` düşük frekansta yalnızca 6 dB/oktav iner
  (kesimin altında bile bas büyük ölçüde kalır). Basın "inmesi" olmazdı.
- _Alçak raf (seçilen):_ kazanç 0 dB iken `b = a` (süzgeç girişe eşit; bellek sıfırken `y = x` bit bit; testi
  `kazanc_sifirken_siizgec_girise_bit_bit_esittir`). Kazanç −30 dB iken basta ≥ 25 dB kısar. Toplam düzlüğü için
  ayrıca bir "kalan" yoktur: tek süzgeç, tek sinyal; faz farkı ölçülmesi gerekmez çünkü iki yolun toplanması yok.
  Ham ↔ süzülmüş geçiş kazancın 0 dB'den sürekli uzaklaşmasıdır.

**Karar 2: kesim ve derinlik.** Raf iki kat, her biri −15 dB, orta kazanç noktası **200 Hz**, `Q = 1/√2`
(`CORNER_HZ`, `KILL_DB = 30`). Tepki (RBJ alçak raf, hesaplanan ve `raf_bas_bandini_kisar_ustunu_birakir` testinde
denetlenen): 20–120 Hz'de en az −25 dB (120 Hz'de −25,4), 200 Hz'de −15, 400 Hz'de −2,5, 1 kHz'de −0,1 dB. Gerekçe:
ölçüt bandı 20–120 Hz; kısık kalan bas, öteki kaynağın tam basının yanında −25 dB'de eş fazlı en kötü durumda
+0,5 dB ekler (ölçüt +1 dB). 120–200 Hz arası kesim (istek) sağlandı, daha yüksek kesim (250 Hz) bas çakışmasını
biraz daha iyi bastırır ama alt ortayı (snare gövdesi, erkek sesi) gereksiz inceltir. Gerçek müzikte kulak sahibinde.

Rafın bas bandının üstündeki etkisi (Rust'ta ölçüldü, `raf_bas_bandini_kisar_ustunu_birakir`): 120 Hz −25,4 dB, 200 Hz
−15,0 dB, 400 Hz −2,5 dB, 1 kHz −0,1 dB. Yani takastan önce gelenin, sonra gidenin alt ortası (≈ 150–400 Hz: snare
gövdesi, erkek sesi) de kısılır; "bas dışı eşit güç" yalnızca ≈ 500 Hz üstü için doğrudur.

**Karar 3: zamanlama.** Takas, pencerenin ortasında (`len / 2`): planlayıcı çift ölçü sayısı verir (16, 8, 4), yani orta
her zaman bir ölçü sınırıdır (8. ölçü / 4. / 2.) ve eşitleme "çalan şarkı" değişimiyle (`switch`) aynı kareye
oturur. `EnginePlan` ölçü sayısını taşımaz (taşısaydı mevcut testlerin plan nesneleri değişirdi); orta nokta
bunu gerektirmez. Rampa **takasta biter** (gelenin ilk vuruşu, ölçü başı, tam basla girer; gidenin son bas vuruşu
tam basla gider) ve 60 ms sürer (`RAMP_SECS`): bir vuruşun (≈ 480 ms) onda biri, bir EQ düğmesinin hızlı çevrilişi;
süzgecin kendi zaman sabitinden (≈ 1 ms) çok yavaş, yani tık yok. Kazanç rampada dB cinsinden smoothstep ile
değişir. Pencere rampanın 8 katından kısaysa (`MIN_WINDOW_RAMPS`; 0,48 sn; planlayıcı en az ≈ 5 sn verir) takas yapılmaz.

**Karar 4: bas eşit güç eğrisini izlemez.** İlk deneme: bas da `cos`/`sin` payıyla kısılıyordu. Bas tek kaynaktan
geldiği için takasta karışımın basında −3 dB çukur açıldı: sentetik bas ağırlıklı çiftte (124 ↔ 126, 16 sn, ilk
deneme) kısa süreli yükseklikte **2,60 LU** sapma (hedef ≤ 1). Çözüm: etkin yanın rafı payın kısılmasını bastan
geri alır (`+20·log10(1/pay)`, en çok +3,01 dB; `Schedule::gain_db`). Karışımdaki bas pencere boyunca tek
kaynakla sabit düzeydedir, ≈ 500 Hz üstü eşit güçlü kalır. Giden için kazanç 0 dB'den başlar (pay ≈ 1); gelen için pencere
sonunda 0 dB'ye iner (pay → 1): son karede süzgeç çıkışı girişe ≈ −170 dBFS yakınlıkta ve fark ikinci dereceden sıfıra
gider, yani pencereden sonra ham akışa geçerken tık yok (test: `gelen_kaynak_pencere_sonunda_girise_iner`). Giden
için kazanç takastan sonra −30 dB'de sabittir, payı zaten sıfıra iner.

**Süzgeç bellek ve maliyet.** Kanal başına iki kat, kat başına 2 durum değişkeni; bellek ayırma yok. Rampa ve geri alma
sürerken kare başına katsayı hesabı (`sin`, `cos`, `powf`); 16 sn'lik pencerede kaynak başına ≈ 0,8 milyon kare. Gerçek
zaman maliyeti ölçülmedi (çevrimdışı testler gerçek zamandan çok hızlı koşar); sahibinin işlemcisinde ölçülmeli.

**Ölçüm tarafı.** Üç şey eklendi (`crossfade/bench.rs`, `crossfade/measure.rs`):

- `TransitionStyle::BassSwap`: planlı geçişi bas takasıyla çalar (`render_offline_with`); `--planli` oynatıcının
  davranışı olarak bas takasıyla ölçer.
- **Eşzamanlı bas çakışması** (`measure::simultaneous_bass_overlap`). Eski ölçü (`bass_overlap`, 0,4 sn pencere
  ortalaması) bas takasında takasın ortasındaki pencerede iki kaynağın yarım pencerelik enerjisini toplar ve
  kaynaklar art arda gelse bile +2…+3 dB gösterir (ölçümde 2,1…2,4 dB). Yeni ölçü pencereyi 50 ms bloklara böler
  ve paydada her bloğun o bloktaki en yüksek tek kaynağını kullanır: art arda gelen baslar 0 dB, aynı anda gelenler
  eskisi gibi +3 dB (test: `esazamanli_bas_olcusu_art_arda_gelen_baslari_cakisma_saymaz`). Hüküm bundan verilir
  (`verdict.bass`); eski sayı raporda `bass` olarak kalır.
- **Tık ölçüsü referansı.** Süzgeçli pay, ham tek başına çalınışın düzgün kazancı olamaz. Bas takasında pay, tek
  başına çalınışın **aynı süzgeçten geçmiş** hâliyle karşılaştırılır: motorun akıtma, hizalama ve kazanç bağlantısını
  (atlanan, yinelenen, kaymış örnek, kazançta sıçrama) denetler. Süzgecin kendi sürekliliği birim testlerindedir
  (`rampada_tik_yok`; dişi olduğu `tik_denetimi_ani_sicramayi_yakalar` ile gösterilir).

Sayılar: `docs/dj/OLCUM-PROTOKOLU.md` §4.5.

**Bilinen sınırlar.** (1) Takastan sonra giden şarkının 200–400 Hz çevresi de kısılır (alt orta incelir); gerçek şarkıda
duyuşu sahibinin kör testinde (yol haritası P5 öldürme ölçütü). (2) Takas tek noktalıdır (ortada); şarkı çifti başına
farklı takas ölçüsü (örn. 3/4'ünde) sonraki iş. (3) Eş fazlı davul varsayımı sentetiktir: bas ölçüsü ilintisiz iki
bas için de çalışır, ama gerçek bas çizgileri ölçülmedi. (4) Takas ölçü sınırında olsa da ses, gelenin ilk vuruşunun
ölçü başına denk geldiğine dayanır (planlayıcı bunu garanti eder: giriş = ilk ölçü başı).

## 5. bölüm: açma düğmesi (yapıldı)

Kullanıcıya tek düğme sunulur: **Ayarlar → Ses → Akıllı geçiş** (Kapalı / Açık, varsayılan Kapalı; varsayılanı
sahibinin kör testi K9 belirleyecek). Sahibinin kararı "düz geçiş istemiyorum" olduğu için düğme düz karışımı açmaz:
çekirdekte `PlaybackOptions::smart_transition` / `CrossfadeControl::planned_only` kipi vardır. Açıkken iki şarkı
hizalanabiliyorsa (`plan_transition` → `Aligned`) planlı geçiş ve bas takası yapılır; hizalanamıyorsa (plan yok,
analiz bitmedi, `Safe`, pencere açılamadı) bekletmeli düz geçiş (P1) yapılmaz, şarkılar boşluksuz art arda çalar.
Albüm sırası ve bit-perfect aynen geçişsiz. Örtüşme süresi planlayıcıdan gelir. `crossfade_secs` (düz geçiş süresi)
hâlâ arayüzde yok ve motorun ölçüm/test yolu olarak kalır. Ayar `settings.json`'da kalıcıdır (eski dosyada kapalı).
