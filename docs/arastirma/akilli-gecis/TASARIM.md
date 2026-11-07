# Akıllı Geçiş — tasarım notu (Faz 6, 1. bölüm)

7 Kasım 2026. Bu bölüm iki şarkıyı üst üste çalabilen motoru ve düz, eşit güçlü geçişi getirir.
Vuruş/cümle hizalaması, tempo eşitleme ve otomatik sıralama sonraki bölümlerdir (aşağıda).

## Ne yapar

- Ayarlar > Ses > **Geçiş**: Kapalı / 2 sn / 5 sn / 10 sn (`PlaybackOptions.crossfade_secs`, kalıcı; eski ayar
  dosyasında alan yoksa 0). **Varsayılan Kapalı**: akış bugünkü boşluksuz çalmayla bit bit aynıdır.
- Açıkken, şarkı **kendiliğinden** bitip sıradaki şarkı biliniyorsa (boşluksuz geçişin "sıradaki" düzeneği),
  giden şarkının son N saniyesi gelenin ilk N saniyesiyle üst üste çalar: giden `cos`, gelen `sin`
  (`crossfade::gains`, kare ortasından örneklenir; her karede `giden² + gelen² = 1`).
- Geçiş yapılmayan durumlar (boşluksuz çalınır):
  - **bit-perfect** (örnekler değişmeden gitmeli; çözme tarafı yalnızca paylaşımlı modda bekletir);
  - **aynı albümün sırasıyla sonraki şarkısı** (`crossfade::album_continues`: albüm adı ve albüm sanatçısı — yoksa
    sanatçı — aynı, (disk, şarkı no) artıyor). Kesintisiz albümler (canlı kayıt, konsept albüm) bölünmez.
    Not: `LoudnessControl::album_active()` / `album_in_order` bu dalın tabanında yoktu (başka dalda,
    `74debeb`); o birleşince arayüzün "sıra bir albüm sırası" bildirimi de buna eklenebilir. Şarkı çiftine
    bakan bu kural tek başına da doğru sonucu verir: albüm sırasında ardışık iki şarkı hep aynı albümdendir.
  - elle **"Sonraki"** (yeni oturum açar; 1. bölümde geçiş yok).

## Karıştırma çözme tarafında

ROADMAP: "tempo eşitleme ses iş parçacığında değil çözme tarafında". Gerçek zamanlı ses iş parçacığına yeni iş
eklenmedi; halka tampona **karışmış** örnekler gider.

1. Geçiş açıkken çözme iş parçacığı şarkının son N saniyesini halka tampona yazmadan bekletir
   (`crossfade::TailHold`). Bu yalnızca bir gecikmedir: akıştaki kare hesabı (`converter_origin +
input_end_frame`) değişmez, boşluksuz geçiş (albüm sırası) bekletme sürerken de aynen çalışır.
2. Şarkının dosyası bitince sıradaki açılır. Geçiş yapılacaksa giden şarkının dönüştürücüsü boşaltılır,
   kuyruktaki son `L = min(N, kalan)` kare ayrılır.
3. Gelen şarkı **kendi dönüştürücüsüyle** aygıtın hızına ve kanal sayısına çevrilir (ör. 44,1 kHz ve 32 kHz mono,
   48 kHz stereo aygıt); ilk `L` karesi giden kuyrukla `crossfade::mix` ile karıştırılır.
4. Karışım ve gelenin devamı yine kuyruktan geçer (sonraki geçiş için gelenin sonu da bekletilir).

Maliyet: açılışta ve sarmada ilk ses için N + 0,25 sn çözülmesi gerekir (10 sn'de birkaç on ms); bellek 10 sn
stereo 48 kHz için ~7,7 MB (f64). Geçiş kapalıyken kuyruk boş kalır, ek iş yoktur.

## Eşitleme kazancı (karar)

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
- Geçiş, giden şarkının "çalan şarkı" olduğu kareden önce başlamaz (kısa şarkılar, art arda geçişler): sınırlar
  hep artan sırada kalır.

## Sarma ve durdurma (karar)

- Sarma ve durdurma bugünkü gibi **çalan şarkıda** yeni oturum açar.
- İlk yarıda (çalan: giden) sarılırsa giden şarkı sarılan yerden açılır, sıradaki yerinde kalır; geçiş giden
  şarkının kalanı kadar kısalır (`L = kalan`; ör. 2 sn geçişte son 1,5 sn'ye sarınca 1,5 sn geçiş).
- İkinci yarıda (çalan: gelen) sarılırsa gelen şarkı tek başına, sarılan yerden çalar.
- Durdurma çalan şarkının başına, duraklatılmış döner.
- Test: `geciste_sarinca_gecis_sarilan_yerden_kisalarak_ya_da_hic_olmadan_surer`.

## Testler

- `audio::crossfade`: eğri (eşit güç, uçlar, tekdüzelik), karışımın oranı, kısa gelen şarkı, albüm kuralı,
  kuyruk.
- `audio::normalize`: işaretli sınırda kazanç oranla, inişsiz; ölçüm sonradan gelince yumuşak yaklaşma.
- `audio::player` (sanal çıkış ve çözme döngüsü): kapalıyken bit bit aynı; albüm sırasında bit bit aynı;
  uzunluk, eşit güç (50 ms pencerelerde ±0,5 dB), tık sınırı; yeniden örneklenen şarkılar; eşitleme kazançları;
  konum ve şarkı değişimi; sarma ve durdurma; bit-perfect'te geçiş yok.
- `settings`: eski dosyada kapalı, seçim kalıcı. Arayüz: `components.test.tsx` "geçiş".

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
- Açık: geçiş stilleri (bas takası, yankılı çıkış) `crossfade::mix`'in yerine geçen süzgeçli karıştırıcılar;
  "geçişi dinle" önizlemesi aynı `blend`'i ayrı bir oturumda çalar.
