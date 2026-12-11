# Lyraska mimarisi

Bu belge programın nasıl çalıştığını ve hangi kuralın neyle denetlendiğini anlatır. Amaç: her yeni aşama
sağlam bir zeminde başlasın, hata birikmesin. Kurallar `CLAUDE.md`'dedir; burada **neden** ve **nasıl
denetlendiği** yazar.

## Genel görünüm

Program iki parçadır ve tek bir Windows penceresinde birlikte çalışır:

- **Çekirdek (Rust, `src-tauri/`):** ses, analiz, kütüphane, ayarlar. Ağır işin hepsi burada.
- **Arayüz (React + TypeScript, `src/`):** gösterir ve komut gönderir. Hesap yapmaz, sesi işlemez.

İkisi Tauri komutlarıyla konuşur: arayüz `invoke("komut", { … })` çağırır, çekirdek yanıtı JSON olarak döner.

```
Arayüz (WebView2)                         Çekirdek (Rust)
───────────────────                       ──────────────────────────────────────────────
PlayerScreen ── usePlayback ── invoke ──▶ commands.rs (ince) ──▶ audio::player
     │          useLibrary                                    ──▶ library::service
     │          useSongMap                                    ──▶ analysis (önbellek)
     └─ sahneler ─ useVisualFeed ─ her karede visual_frame ──▶ visual_bridge
                   (MilkDrop) ─ her karede visual_waveform ──▶ audio::player (dalga dokunuşu, ham bayt)
                              └─ görsel açılınca milkdrop_load ──▶ milkdrop (kullanıcının .milk dosyası → JSON)
```

## Birlikte aç (dosyayla açılış)

Windows'ta müzik dosyasına sağ tık → "Birlikte aç → Lyraska" ya da çift tık programı `lyraska.exe "yol"` ile başlatır
(proje sahibinin kararı, 11 Kasım 2026).

- **Kurulum** (`src-tauri/windows/hooks.nsh`, `tauri.conf.json` > `installerHooks`): Tauri'nin `fileAssociations`
  ayarı bilerek kullanılmaz; NSIS betiği her uzantının varsayılan sınıfını ezer. Onun yerine `OpenWithProgids`
  (yalnızca "Birlikte aç" listesi), `Applications\lyraska.exe` (listede görünen ad) ve `Capabilities` +
  `RegisteredApplications` ("Varsayılan uygulamalar"da görünür) yazılır; varsayılanı kullanıcı seçer. Kaldırınca hepsi
  silinir. Uzantılar `SUPPORTED_EXTENSIONS` ile aynıdır (`launch.rs` testi karşılaştırır).
- **Doğrulama** (`launch::accept`): yol yerel diskte var olan bir dosya, mutlak, desteklenen uzantılı ve UTF-8 olmalı;
  ağ yolları (`\\…`, `//…`, `\\?\…`) `playlist_file::on_disk` kuralıyla hiç denenmez. Aynı kural dosya kutusundan
  okunurken yeniden uygulanır. En çok 64 dosya.
- **Program açıkken ikinci kopya**: tek örnek kilidi (`data_dirs.rs`) aynen kalır. Kilidi alamayan kopya dosya
  argümanlarını `Local/acma-kutusu/*.istek` dosyasına bölünmez yazar ve sessizce kapanır; çalışan kopyanın
  `lyraska-acma` iş parçacığı kutuyu 500 ms'de bir okur, isteği siler (120 sn'den eskisi atılır), pencereyi öne
  getirir ve arayüze `dosya-geldi` olayını yollar. İş parçacığı kilit alınıp bekleyen geri yükleme uygulanır
  uygulanmaz, kütüphane açılmadan başlar (`lib.rs`, `early_start`; sıra: kilit → geri yükleme/kurtarma → alıcı →
  kütüphane → Tauri): çökme sonrası denetim ya da göç 5 sn'yi aşsa da istekler alınır; kurulum bitmeden gelenler gelen
  kutusunda bekler, geri yükleme sürerken gelenler dosya kutusunda bekler (alınmış sayılmaz). Kilidi alamamış kopya
  (G/Ç hatası) kutuyu dinlemez: kutu kilidin sahibine aittir; kendi dosyaları yine çalar. Kapanışta
  (`commands::shutdown_states`) alıcı durur (`LaunchInbox::close`): kapanan kopya istek alıp kaybetmez. Eklenti (`tauri-plugin-single-instance`) seçilmedi: kilit Tauri
  kurulmadan önce alınıyor, eklenti kurulurken çalışıyor; ikisini birleştirmek veri klasörlerine dokunmadan çıkma
  güvencesini bozar. Dosya kutusu yeni bağımlılık, ağ (soket dahil) ve `unsafe` gerektirmez, Linux'ta sınanır.
- **İletilememe** (Ö1): ikinci kopya isteği bıraktıktan sonra 5 sn içinde alınmadığını görürse (çalışan kopya kapanıyor,
  kurulum sürüyor, eski sürüm) isteği geri çeker ve "Lyraska zaten açık; dosya iletilemedi" der.
- **Arayüz**: gelen yollar çekirdekte `LaunchInbox`'ta bekler. **Açılış kararının tek yeri `usePlayback`'in açılış
  etkisidir**: sürdürmeden önce `launch_files_take` beklenir; dosya geldiyse kayıtlı oturum uygulanmaz (kayıt silinmez,
  yeni sıra kaydedilince yerini alır) ve dosyalar çalar. Karar verildikten sonra (`launchReady`) `useLaunchFiles`
  olayı dinler ve dinleyici kaydedildikten sonra kutuyu bir kez daha boşaltır (dar yarış). Windows `"%1"` ile her
  dosya için ayrı süreç başlattığından dosyalar parti parti gelir: toplama penceresi (`lib/launchBatch.ts`) ilk partide
  sırayı değiştirir ve çalar, son partiden sonra 1,5 sn (en çok 15 sn) içinde gelenleri sıranın sonuna ekler.

## İş parçacıkları

| İş parçacığı                                                             | Ne yapar                                                                                                                                         | Kural                                                                                         |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| Tauri komutları                                                          | Arayüzün isteklerini karşılar                                                                                                                    | Kısa sürer; ağır işi arka plana verir                                                         |
| Çözme (`player/decode_thread.rs`)                                        | Dosyayı çözer, boşluksuz geçiş, akıllı geçiş, hız dönüştürme                                                                                     | Halka tampona (rtrb) yazar                                                                    |
| ↳ dalga dokunuşu                                                         | Halkaya gidenin 44,1 kHz kopyası (`audio/waveform.rs`)                                                                                           | Önceden ayrılmış halka; kısa kilit                                                            |
| **Ses çıkışı**                                                           | Halka tampondan okur, EQ, eşitleme, aygıta yazar                                                                                                 | **Gerçek zamanlı:** ayırma/kilit/panik yok                                                    |
| Analiz (şarkı açılınca)                                                  | Spektrum, seviye, vuruş, şarkı haritası, LUFS, ton                                                                                               | Sonuç önbelleğe yazılır                                                                       |
| Hızlı ölçüm                                                              | Yalnızca ses yüksekliği (EBU R128), FFT'siz                                                                                                      | İlk sesten önce bitsin diye ayrı ve hızlı                                                     |
| Arka plan analizi                                                        | Kütüphaneyi düşük öncelikle analiz eder                                                                                                          | Çalan → sıradaki → geri kalan                                                                 |
| Şarkı sırası (`player/auto_advance.rs`, `lyraska-sira`)                  | Şarkı boşluksuz geçilemeden bittiyse sıradakini açar, arayüze olay yollar                                                                        | Bitişten 1,5 sn sonra; ses çıkışına dokunmaz; kilit kısa                                      |
| Medya kontrolleri (`media_keys.rs`, `lyraska-medya`)                     | Windows'ta çalan şarkıyı 500 ms'de bir (düğmeden sonra 100 ms) yan işsiz yoklar; değişeni sistem medya paneline yazar                            | Yalnızca Windows; `try_lock` (oynatıcı meşgulse bekler); ses yoluna dokunmaz; kapanışta durur |
| "Birlikte aç" kutusu (`launch.rs`, `lyraska-acma`)                       | Yerel dosya kutusunu yoklar; gelen yolu çalar, pencereyi öne getirir                                                                             | 500 ms; ses çıkışına dokunmaz; ağ yok                                                         |
| Özellik kartı (`library/feature_card.rs`)                                | Seçicinin okuyacağı şarkı başına özet; yalnızca okur (tek SQL)                                                                                   | Ses yoluna dokunmaz; tüketici sonra (F3)                                                      |
| Sessiz seçici (`library/selector/`)                                      | Kartlardan açıklamalı set kurar (ışın araması); çağıran iş parçacığında, saf                                                                     | Ses yoluna ve DB'ye dokunmaz; paneli `auto_dj.rs` besler                                      |
| Otomatik DJ komutları (`library/auto_dj.rs`, `dj_suggest`, `dj_replace`) | Seçiciyi arayüze çevirir (durumsuz: set istemcide, değiştirirken geri gelir); kartlar kilit dışında okunur, seçim engellenebilir iş parçacığında | Ses yoluna dokunmaz; çalma mevcut `playList` sırası ve planlı geçiş yoluyla                   |
| Dinleme günlüğü (`library/listening.rs`)                                 | Oynatıcının bıraktığı biten dinlemeleri veritabanına yazar (`lyraska-dinleme`)                                                                   | Oynatıcı kilidi altında DB işi yok                                                            |
| Kütüphane taraması                                                       | Klasörleri tarar, etiketleri okur                                                                                                                | Değişmeyeni atlar                                                                             |
| Kör test besleme (`abx.rs`)                                              | Bellekteki iki bölümden A, B ya da X'i halka tampona yazar                                                                                       | Gerçek zamanlı değil; çıkış işlemsiz yoldan                                                   |
| Kör geçiş testi çizimi (`crossfade_abx.rs`)                              | İki geçişi çevrimdışı çizer, ABX'in beslemesiyle çalar                                                                                           | Kilit dışında hazırlanır; ses yoluna yeni iş eklemez                                          |
| Klasör izleme (`library/watch.rs`)                                       | Eklenen/silinen şarkıyı görür, yalnızca o alt klasörü taratır                                                                                    | 2 sn sessizlik bekler; kaybolan kökü arar                                                     |
| Söz zamanlama (`lyrics_worker.rs`, `lyraska-soz-zamanlama`)              | Sözleri söz modeliyle sese oturtur                                                                                                               | Oynatıcının analizi sürerken başlamaz; boşta modeli bırakır                                   |
| Ritim modeli (`rhythm_net.rs`, `lyraska-ritim-modeli`)                   | Açılışta modeli açar; 30 sn parçaları kısa ömürlü iş parçacıklarında çalıştırır                                                                  | Model yoksa klasik yol; ses yoluna dokunmaz                                                   |

## Ses yolu

```
dosya ─▶ symphonia (çözme) ─▶ f64 ─▶ boşluksuz kırpma ─▶ rubato (aygıt hızına) ─▶ halka tampon
      ─▶ [ses çıkışı] kulaklık düzeltmesi ─▶ parametrik ekolayzer ─▶ grafik ekolayzer ─▶ bas
      ─▶ crossfeed ─▶ eşitleme × ekolayzer koruması
      ─▶ geçiş (fade) ─▶ taşma koruması (sınırlayıcı) ─▶ f32 ─▶ WASAPI
```

- İç işlem 64-bit kayan noktadır; dönüşüm yalnızca çözme girişinde ve aygıt çıkışında yapılır.
- **Boşluksuz kırpma** (`audio/decode.rs`, `audio/gapless.rs`): baştaki kodlayıcı gecikmesi ve sondaki dolgu atılır;
  sarma ve şarkı süresi kırpılmış zamana göredir. Vorbis'te ve sağlam LAME etiketli MP3'te symphonia kırpar; MP4'te
  (iTunSMPB, elst), Opus'ta (ön boşluk, Matroska'nın DiscardPadding'i) ve LAME etiketinin CRC'si tutmayan MP3'te
  (symphonia etiketi bütünüyle atlar; FFmpeg gecikmeyi ve dolguyu CRC'ye bakmadan kullanır) değerleri biz okuruz.
  Analizler aynı çözücüyü kullandığı için kırpma onlara da yansır; MP3 düzeltmesinden etkilenen dosyaların analizi göç
  19'un yeniden okumasıyla eskitilir (`TrackInfo::own_mp3_trim`; testler `formats.rs` `lame_…`, `crc_si_bozuk_…`).
  Çözülen sesin zaman çizgisine göre saklanan kullanıcı verisi (`decode::TIMELINE`; dosyada `timeline`, eskisinde yok
  = 0) ve kararlar:
  - **İşaretler** (`isaretler/`) ve **içe aktarılmış haritalar** (`haritalar/`; eşleşme yerel şarkının o günkü
    analizine göre yapılmıştı): eski sese göre. İlk okunuşta, şarkı etkileniyorsa bir kez `−gecikme/hız` kaydırılır,
    `timeline` 1 yazılır (bölünmez, deponun yazma sırasında); eksiye düşen vuruş ve drop atılır, bölüm başı 0'a
    kırpılır (`MapFile::shifted`). Şarkı açılamıyorsa dokunulmaz, sonra yeniden denenir. Yedekten dönen eski dosya
    alanı taşımaz, yine kaydırılır (testler `eski_surumun_…_bir_kez_geri_kaydirilir`).
  - **Kaydırılmayanlar:** kullanıcının sözleri (`sozler/`; zamanlar LRCLIB'den, yapıştırılan LRC'den ya da elle
    yazılmış olabilir, kaynağı bilinmez; dışarıdan gelen gerçek sese göredir, düzeltmeyle doğru olur), şarkı başına
    söz kaydırması (arayüzde, 50 ms adımlı; kullanıcı neyi telafi ettiğini bilinmez), kör geçiş testinin sonuçları
    (geçmişin kaydı, yeniden çalınmaz), oturum kaydındaki konum (≤ 25 ms, kapanışta yeniden yazılır). Dinleme
    günlüğü zaman çizgisi taşımaz (süreler).
  - **Analiz önbelleği** (`analyses.timeline`, göç 20): kaydın kareleri hangi çözülen sese göre hesaplandı. Eski
    zaman çizgisindeki (0) kayıt, dosya gerçekten etkileniyorsa (`own_mp3_trim`) eski sayılır: kütüphane içi dosya
    göç 19'un yeniden okumasıyla (`apply_changes`, yalnızca `timeline < TIMELINE` olanı, idempotent), kütüphane
    dışı dosya çalınınca (`track_analysis::start_analysis`, önbellek atlanır) yeniden analiz edilir. Etkilenmeyen
    dosya bir kez güncel çizgiyle damgalanır (`cache::touch_timeline`), bir daha açılmaz. Harita içe aktarma bitmiş
    (bu yüzden güncel) analize göre eşleştiği için doğru kayma ile yazılır.
  - **Sınır — eski sürüme dönüş:** `timeline` alanları `serde(default)` olduğu için eski program sürümü işaret ve
    harita dosyalarını alanı olmadan yeniden yazar; sonra yeni sürüme dönülürse kayıt bir kez daha kaydırılır (çift
    kayma). Test sürümü hep ileri gittiği için (sürüm = commit sayısı) bu gerçekte olmaz; yine de kullanıcı elle eski
    bir kuruluma dönerse olabilir. Düşük risk, bilerek kabul edildi.
- **Oturum geçişi** (`player/transition.rs`: yeni şarkı, sarma, durdurma, aygıt değişimi): kilit altında başlar,
  hazırlık (dosya, ön dolum, aygıt) kilit dışında, takma kilit altında. Üst üste gelen geçişler (ör. "Önceki"ye
  iki hızlı basış) tek sırada hazırlanır: ses aygıtında aynı anda tek akış vardır, eskimiş hazırlık aygıtı
  açmaz, eski oturumlar kısılarak kapanır (Denetim 3, RTS-01; testler sanal aygıtın akış kaydıyla ölçer:
  `player::tests::sarma_ve_acma_ust_uste_gelince_tek_oturum_calar` ve yanındakiler). Kör test başlarken süren
  hazırlığın bitmesini bekler, takılmamış oturumu kısar.
- **Davul vuruşları** (`player/track_analysis.rs`): SQLite sorgusu oynatıcı kilidi altında yapılmaz. Açılışta
  hazırlıkta (kilit dışında) okunur; kilit altında başlayan analizde (sıradaki şarkı, boşluksuz geçişte yedek) hiç
  okunmaz. Görsel kare (`visual_frame`) kilit altında yalnızca okunacakları seçer (`Player::drum_refresh`: analizi
  bitmiş, vuruşları hiç okunmamış ya da kayıtlar değişmiş şarkılar; sayaç hemen ilerler), sorgu ve koreografi kilit
  dışında (`DrumRefresh::apply`), ayrı iş parçacığında; kare onu beklemez, okuma aygıt geçişinden önce başlatılır (geçiş
  başarısız olsa da kaybolmaz). Okuma kendi şarkısının analizini taşır, iptal edilmiş şarkı okunmaz; yarışan iki
  okumadan eski değişimde okunan sonra gelirse atılır (`Spectrogram::set_drums_at`). Okunamazsa (veritabanı meşgul)
  elde olan vuruşlar kalır, okuma 2 sn sonra yeniden denenir. Testler:
  `player::tests::davul_yenilemesi_kilit_altinda_veritabanini_beklemez`, `siradaki_bildirilirken_kilit_altinda_…`,
  `analiz_devralinirken_…`, `davul_okumalari_yarisirsa_…`, `davul_okumasi_surerken_sarki_degisirse_…`,
  `davul_okumasi_basarisiz_olursa_…`.
- **Sıradaki şarkının analizi** (`player/next_track.rs`): şarkı bildirilince (`set_next_track`) analiz önbelleğinin
  okunması (kareler, davul; kütüphane taraması veritabanını tutuyorsa 5 sn'ye kadar) ya da önbellekte yoksa dosyanın
  açılması oynatıcı kilidi dışında: `Player::begin_next` kilit altında yalnızca sırayı yazar, `NextAnalysisJob::start`
  kilit dışında başlatır, `Player::finish_next` yerleştirir; arada sıradaki değiştiyse ya da şarkı çalmaya başladıysa
  sonuç atılır. Testler: `player::tests::siradaki_bildirilirken_kilit_altinda_onbellek_beklenmez`,
  `siradakinin_analizi_gec_gelirse_…`, `siradakinin_analizi_yerlesince_oturuma_verilir`,
  `baska_sarki_acilinca_ayni_siradakinin_analizi_yeniden_baslar`.
- **Boşluksuz geçişin yedek yolu** (`Player::adopt_analysis`; sıradakinin analizi önceden başlamadıysa): analiz kilit
  altında başlatılmaz; görsel kare (`visual_frame`) işi `Player::take_adopt_job` ile alır, kilit dışında ayrı iş
  parçacığında başlatır (kare beklemez),
  `Player::finish_adopt` yerleştirir; arada başka şarkıya geçildiyse ya da şarkı açılıyorsa sonuç atılır, aynı şarkı
  için ikinci iş çıkmaz (sıradaki olarak hazırlanıyorsa o beklenir; tek kopya). Testler:
  `player::tests::analiz_devralinirken_kilit_altinda_onbellek_beklenmez`, `devralinan_analiz_gec_gelirse_atilir`,
  `siradakinin_analizi_ile_devralma_cakisinca_tek_kopya_kalir`.
- EQ, kulaklık ve eşitleme ayarları ses iş parçacığına kilitsiz (atomik) iletilir; değişiklik yumuşakça uygulanır.
- **Süzgeç tasarımı** (`audio/biquad.rs`): sekiz tür (tepe, alçak/yüksek raf, alçak/yüksek/bant geçiren, çentik,
  tüm geçiren), iki yöntem:
  - RBJ: Equalizer APO ve AutoEq'in formülleri; kulaklık profillerinin varsayılanı (APO ile bire bir aynı ses).
  - Eşlenmiş: kutuplar analog kutupların tam karşılığı (z = e^{sT}); pay, genliğin karesinin φ-tabanındaki doğrusal
    yazılışıyla DC, merkez ve Nyquist'te ya da en küçük karelerle analog eğriye eşlenir (Vicanek 2016). Birkaç aday
    seyrek bir ızgarada (65–74 nokta) analog eğriye göre ölçülür, en yakını kazanır; kazanan sık (1 024 noktalı)
    doğrulamada RBJ ile karşılaştırılır, kötüyse RBJ seçilir (Denetim 3, DSP-07; bütün adayları sık puanlamak ses iş
    parçacığındaki tasarımın işini ~3,3 kat artırırdı; test `eslenmis_takimin_tasarimi_butce_icinde` duvar saatini değil,
    yalnızca testte derlenen sayaçla hesaplanan nokta sayısını ölçer, bütçe 3 sık doğrulama). Sonuç ölçülmüştür, kategorik "hiçbir ayarda" değil: bağımsız
    4 000 noktalı ölçerde RBJ'den Q ≤ 8'de en çok 0,05 dB, Q 30'a ve 192 kHz'e kadar en çok 0,1 dB kötü. 44,1 kHz'te ortalama sapma: tepe 0,70 → 0,16 dB, raflar ~0,6 → ~0,2 dB, alçak geçiren
    3,97 → 0,16 dB, bant geçiren 4,06 → 0,33 dB (`biquad::tests::dogruluk_tablosu`).
  - Nyquist'e yakın ya da üstündeki süzgeç (f ≥ 0,49·fs): iki yöntemde de duyulur banttaki analog eğrisine
    uydurulur (silinmez, sınıra çekilmez; Denetim 3, DSP-03). Kutup seçenekleri için pay en küçük karelerle bulunur,
    en yakın aday seçilir; Q ≤ 2, ±12 dB'de sapma < 1 dB (`biquad::tests::nyquist_yakinindaki_…`). Yanıtı
    0,499·fs'e kadar bir yerde analog tepeyi (ve 0 dB'yi) aşan aday seçilmez: 20 kHz üstündeki sahte tepe taşma
    korumasına yükseltme diye girerdi (`…_sahte_tepe_yapmaz`, Q ≤ 30, ±30 dB'de < 1 dB). 16/32 kHz'te bandın üstü
    (0,49–0,5·fs) de uydurulur. RBJ 0,49·fs altında APO ile aynı; eşikte eğri analog eğriye sıçrar.
- **Elle parametrik ekolayzer** (`audio/peq.rs`, arayüz `ParametricEq.tsx`): en çok 20 bant, sekiz tür, varsayılan
  eşlenmiş tasarım. Eğri, korumaya bildirilen yükseltme ve karşılaştırma telafisi çalan aygıtın hızında
  hesaplanır (aygıt yoksa 48 kHz; hız değişince yeniden): çizilen eğri duyulan eğridir, iki tasarımda da
  (`parametrik_cizilen_egri_aygitin_hizinda_duyulan_egri`). Kulaklık düzeltmesiyle aynı kilitsiz kanal (`PeqControl`)
  ve 30 ms çapraz geçiş. En büyük yükseltme taşma korumasına bildirilir (grafik ekolayzerinkiyle toplanır).
  Karşılaştırma (A/B): filtreler atlanır, ses ekolayzerin pembe gürültüde ve BS.1770 K ağırlığında ölçülen ses
  yüksekliği farkı kadar değiştirilir; iki taraf eşit yükseklikte ve aynı korumayla dinlenir. Equalizer APO
  biçiminde içe/dışa aktarılır. Görseller (spektrum) parametrik ekolayzeri de yansıtır.
- **Crossfeed** (`audio/crossfeed.rs`, 0.0.54; arayüz `CrossfeedStrip.tsx`, Ekolayzer panelinde kulaklık
  düzeltmesinin altında): orta/yan biçimi; orta (mono) bileşen bit bit aynı, yan bileşen
  G(s) = (s + ωc(1 − r0))/(s + ωc(1 + r0)) süzgecinden geçer. Bu, sola kaydırılmış seste kulaklar arası oranı tam
  ρ = r0/(1 + s/ωc) yapar (alçak frekansta seviye farkı −20·log₁₀ r0, zaman farkı 1/ωc) ve |G| ≤ 1'dir: hiçbir
  frekans yükselmez. Hazır ayarlar bs2b'nin değerleri ve küresel baş modeline (Brown–Duda, ±30°) uyum.
  - Ses yolunda bastan sonra, eşitlemeden önce; kilitsiz kanal (`CrossfeedControl`), ayar değişince 30 ms çapraz
    geçiş. Yalnız stereo; bit-perfect'te atlanır. Kapalıyken ses bit bit aynı.
  - Korumaya pay bildirilmez (frekansta yükseltme yok). Örnek tepesinin kesin sınırı ‖g‖₁ = 2·b0 − G(1) < 2:
    yalnız ters fazlı tam ölçekli kare dalga yaklaşır (Orta +4 dB), sola kaydırılmış davulda aşma yok, tam ölçekli
    geniş gürültüde ~1,6 dB. Bu seyrek aşmaları sınırlayıcı yakalar (`crossfeed::tests::ornek_tepesi_siniri_dogru`).
  - Ekrandaki eğri (aynı kulak / karşı kulak) çekirdeğin 96 kHz'teki sayısal süzgecinden; sürgü sürüklenirken arayüz
    aynı analog formülle anında çizer (`lib/crossfeed.ts`: yakın kulak 1/(1 + ρ), karşı kulak ρ/(1 + ρ)).
- **Kulaklık profili okuma** (`audio/peq.rs`): Equalizer APO biçimi, APO'nun kaynak kodundaki anlamlarla: LSC/HSC
  orta frekanslı, LS/HS köşe frekanslı raf; eğim ("6 dB" → S = 0,5) ya da Q'suz rafta S = 0,9; tepe süzgecinde
  "BW Oct"; LP/HP/BP'de Q yoksa 0,707, çentikte 30.
- **Kulaklık paketi** (`headphone_package.rs`; arayüz `HeadphoneSearch.tsx`): AutoEq'in hazır profilleri, lisansı
  belirsiz veri olduğu için yalnızca sahibinin bilgisayarında yerel paket (`docs/LISANSLAR.md`); program indirmez. Kurulum
  AutoEq klasöründen (`results/<kaynak>/<düzenek biçim>/<ad>/<ad> ParametricEQ.txt`; okunamayan profil atlanır) ya da
  `examples/kulaklik_paketi.rs`'nin ürettiği tek JSON dosyasından (sürümlü biçim; bir profil bile okunamazsa reddedilir,
  sınırlar: 64 MB, 50 000 profil, profil 16 KB); veri klasörüne `kulaklik-paketi/` bölünmez yazılır, kurulu paket ancak
  yenisi tamamen doğrulanınca değişir. Arama çekirdekte, bellekte: `library::search_key` (Türkçe harfler, aksan,
  büyük-küçük harf) + yalnızca harf ve rakam ("hd650" = "HD-650"), her sözcük adda geçmeli, adda geçmeyen marka
  kısaltmaları açılır ("b&o"); sıra tam eşleşme, baştan eşleşme, sonra AutoEq'in kaynak önceliği (önerilen önce). Seçilen
  profil `HeadphoneProfile::parse` ile uygulanır: elle yüklemeyle aynı yol, yeni DSP yok; uygulanacak ölçüm sıra numarası,
  ad, kaynak, düzenek ve biçimle doğrulanır. Kaldırma yalnızca paket dosyasını siler: uygulanmış düzeltme `settings.json`'da
  kendi başına durur ve kalır. Kurulum ve kaldırma bellekteki paketi diskle aynı kilit altında değiştirir (yarışan
  kurulumlarda bellek = disk). Paketin hazırlanması programın dışında: `src-tauri/kulaklik-paketi/hazirla.ps1` (sahibinin
  bilgisayarında; AutoEq'in sabit commit'inden yalnızca ParametricEQ.txt, git özetiyle; liste bir kez GitHub'dan alınıp
  `liste.json`'da saklanır, saatlik sınır önce sorulur). Yayına girmediğini `check:rules`
  (`scripts/lib/localPackages.mjs`) denetler. Testler `headphone_package::tests` (bozma tablosu, yarış dahil),
  `HeadphoneSearch.test.tsx`, `useHeadphone.test.ts`, `localPackages.test.mjs`.
- **Ses yüksekliği eşitlemesi** (`audio/loudness.rs`, `audio/normalize.rs`):
  - Her şarkının EBU R128 yüksekliği (LUFS) ve gerçek tepesi (dBTP) analizde ölçülür, önbellekte saklanır.
    Önbellekte yoksa şarkı açılınca ayrı bir hızlı ölçüm yapılır.
  - Kanal ağırlıkları kanalın yerine göre (BS.1770-5): yan kanallar ve 5.x'in çevre çifti 1,41, LFE 0, gerisi 1,0.
    Düzen symphonia'nın bildirdiğidir (`TrackInfo::channel_layout`): WAV'ın kanal maskesi, CAF'ın `chan` öbeği,
    kodeğin kendi düzeni (FLAC, Vorbis, ALAC). Maskesiz WAV'da, `chan` öbeği olmayan CAF'ta ve MP4'teki PCM'de symphonia
    düzeni kanal sayısından uydurur; bu başlığa bakılarak anlaşılır ve kanal sayısının FLAC düzeni varsayılır.
    FLAC'ın `WAVEFORMATEXTENSIBLE_CHANNEL_MASK` etiketini symphonia okumaz (ör. 2.1 FLAC L R C sayılır).
  - Şarkı −14 LUFS'e getirilir; yükseltme gerçek tepeyi −1 dBTP'nin üstüne çıkarmaz.
  - Ekolayzer artık sesi kendisi kısmaz; yalnızca en büyük yükseltmesini bildirir. Eşitlemenin tepeye açtığı
    boşluk yetiyorsa hiç kısılmaz, yetmezse yalnızca eksik kadar kısılır (hızlı iner, yavaş kalkar).
  - Oturumdaki her şarkının akıştaki başlangıç karesi `TrackLevels`'ta tutulur: boşluksuz geçişte kazanç tam
    şarkı sınırında değişir.
- **Akıllı geçiş** (Faz 6, 1. bölüm; `audio/crossfade.rs`, `player/decode_thread.rs`; kullanıcıya yalnızca "Akıllı geçiş"
  düğmesi sunulur (aşağıda), düz geçiş sunulmaz): çekirdek geçiş süresi açıksa (2/5/10 sn; arayüzde yok) şarkı kendiliğinden bitince son N saniyesi sıradakinin ilk N saniyesiyle eşit güçle (cos/sin) üst üste çalar.
  Karıştırma çözme iş parçacığındadır: şarkının son N saniyesi halka tampona yazılmadan bekletilir, gelen şarkı
  kendi dönüştürücüsüyle aygıtın hızına çevrilip karıştırılır; halka tampona karışmış örnekler gider. "Çalan şarkı"
  (konum, durum, görseller, eşitleme kazancı) geçişin ortasında değişir; karışımda kazanç oranı o noktaya göre
  dağıtılır, ses iş parçacığı orada kazancı tam bu oranla çarpar (`TrackLevels::begin_blend`), ses sürekli kalır.
  Kapalıyken, bit-perfect'te ve albüm sırasında (`crossfade::album_order`) akış boşluksuz çalmayla bit bit aynıdır.
  Tasarım: `docs/arastirma/akilli-gecis/TASARIM.md`.
  - Geçişin ölçümü (yol haritası P2; `audio/crossfade/measure.rs` saf hesaplar, `crossfade/bench.rs` tezgâh,
    `crossfade/synthetic.rs` vuruşları bilinen sentetik şarkılar, `player/offline.rs` çevrimdışı çalma): geçiş
    oynatıcının gerçek yolundan (aynı `decode_loop` ve `Renderer`, aygıt yerine bellek) beş kez çalınır (karışım, iki
    pay, iki tek başına çalınış) ve M2 ölçütleri (vuruş farkı, bas çakışması, kısa süreli LUFS sıçraması, dBTP, tık)
    ile zaman tabanı ölçülür. Ses yoluna dokunmaz. Araç `examples/gecis_olcum.rs`; protokol ve ilk sonuçlar
    `docs/dj/OLCUM-PROTOKOLU.md`.
  - **Planlı geçiş** (P4b; `crossfade/planned.rs` saf, `player/planned_blend.rs`, `Player::refresh_plan` in
    `player/next_track.rs`): iki şarkının analizi bitince `Player::status` planı yapar (`plan_transition`) ve çözme
    iş parçacığına verir; plan `Aligned` ise giden şarkı planın çıkış noktasından kısılır, gelen şarkı giriş
    noktasından (seek) ve gerekirse `Converter::with_speed` ile hızla açılır, örtüşme **akıtılarak** karıştırılır
    (bekletme yok, bellek dilim kadar; `mix_range`). Hız örtüşmeden sonra oranla kalır; `Segment.speed`/`rate_ratio`
    ile konum ve süre şarkı zamanındadır (görseller doğru kareyi okur). `Safe`/plan yok/albüm sırası/geçiş kapalı/
    bit-perfect: P1 aynen (geçiş süresi > 0 iken). Testler: `audio::player` `planli_gecis_*`,
    `audio::crossfade::bench` `planli_gecis_*`. Gerçek zamanlı ses iş parçacığına dokunmaz.
  - **Akıllı geçiş düğmesi** (`PlaybackOptions::smart_transition`, Ayarlar → Ses; varsayılan kapalı; `settings.json`
    `playback.smartTransition`, eski dosyada kapalı): çekirdekte `CrossfadeControl::planned_only` kipi. Açıkken yalnızca
    planlı (`Aligned`) geçiş yapılır, örtüşme süresi planlayıcıdan gelir (ölçü sayısı; kullanıcıya süre sorulmaz) ve
    bas takası eşlik eder. Plan yoksa (analiz bitmedi, `Safe`, pencere açılamadı) bekletmeli düz geçiş (P1) **yapılmaz**:
    `decode_thread` P1 koluna girmez, şarkılar boşluksuz art arda çalar (bekletilen son `PLANNED_ONLY_HOLD_SECONDS` =
    2 sn, yalnızca planlı geçişin kapısı ve sıradaki geç bildirilse de şarkının hemen bitmemesi için). Albüm sırası ve
    bit-perfect aynen (geçiş yok). `crossfade_secs` arayüzde hâlâ yok (hep 0). Testler: `audio::player`
    `akilli_gecis_*`, `oynatici_akilli_gecis_*`, `settings` `akilli_gecis_ayari_kalicidir`, arayüz
    `usePlaybackOptions.test.ts`.
  - **Bas takası** (P5; `crossfade/bass_swap.rs` saf, `planned_blend.rs`'te çağrılır): planlı geçişte örtüşmenin
    ortasındaki ölçü sınırında (`pencere / 2`) gidenin bası iner, gelenin bası açılır. Her kaynak, karışımdan önce,
    çözme iş parçacığında iki katlı alçak raftan geçer (orta nokta 200 Hz, toplam −30 dB; 20–120 Hz'de ≥ 25 dB);
    kazanç 0 dB iken süzgeç girişe bit bit eşittir (tık yok). Bas eşit güç eğrisini izlemez: etkin yanın rafı payın
    kısılmasını bastan geri alır (karışımdaki bas sabit). Çekirdek bayrağı `CrossfadeControl::bass_swap`
    (`bass_swap::DEFAULT_ENABLED`; `CrossfadeControl::default()` açık kurar (üretimde `PlayerState::default()` → `Player::default()`), `CrossfadeControl::new` kapalı; kullanıcı ayarı yok, bas takası düğmeyle açılan planlı geçişte hep açık); yalnızca planlı (`Aligned`) geçişte
    çalışır, `Safe`/P1/albüm sırası/kapalı/bit-perfect aynen. Ölçüm: `crossfade/bench.rs` `TransitionStyle::BassSwap`,
    eşzamanlı bas çakışması (`measure::simultaneous_bass_overlap`). Gerçek zamanlı ses iş parçacığına dokunmaz.
    Tasarım: TASARIM.md 4. bölüm.
  - **Planlayıcı** (P4a; `audio/transition_plan.rs`, saf hesap): `PlanInput` (tempo, ölçü, bölüm,
    drop, süre) → `TransitionPlan`: güvenlik kuralı (değişken tempo, ölçü güveni < 0,5, aksak/4/4 değil, tempo farkı
    oktavdan bağımsız > %8) → `Safe`; yoksa cümle başından 16 (8, 4) ölçülük hizalı geçiş, tempo farkı ≤ %2 ise
    varispeed oranı. Testler: `audio::transition_plan`.
  - İlk ses, ölçüm (ya da ilk 5 saniyeden erken tahmin) için en fazla 0,15 sn bekler (sessizlik yazılır, şarkı
    yerinde durur); önbellekteki şarkıda ve sarmada beklenmez. Ölçüm yetişmezse tipik bir kayıt (−10 LUFS)
    varsayılır, ölçüm gelince 1,5 sn'de yavaşça düzelir.
  - Taşma koruması (`audio/limiter.rs`): ileriye bakan sınırlayıcı **örnekler arası** (gerçek) tepeyi her hızda
    8× ara değerleyerek (faz başına 48 katsayı; 32 kHz'in altında 16) ölçer ve çıkışı −1 dBTP'de tutar (EBU R128
    tavanı); gecikme 1,5 ms. Kırpılmış tizde 44,1–192 kHz'te sınırı
    `limiter::tests::her_hizda_kirpilmis_tiz_tavani_asmaz` denetler. Bit-perfect'te yalnızca gecikme hattıdır.
- **Bas motoru** (`audio/bass.rs`; ayarları ekolayzerinkinin içinde, aynı kilitsiz kanaldan):
  - Bas düğmesi (0–18 dB; 12'nin üstü kulüp düzeyi): 100 Hz alçak raf.
  - Derinlik (alt oktav): bas bandının (40–160 Hz) periyodu yükselen geçişlerden izlenir ve yarı frekansta bir
    sinüs üretilir (faz izleyici; periyot aralık dışına çıkınca susar) × bandın zarfı, dördüncü dereceden 85 Hz
    süzgeçle yumuşatılır. Seviye notadan bağımsızdır (55 ve 110 Hz arası fark ~1 dB; 3. harmonik −45 dB). Aynı anda
    iki bas notasından yalnız biri izlenir. Bas bandı sesin geri kalanından 40 dB'den kısıksa yumuşakça susar.
  - Vuruş (`audio/punch.rs`, %0–100): davul vuruşunun ilk anı 8 dB'ye kadar güçlenir, sürekli bas aynen kalır.
    Bas bandında (150 Hz altı) bir tepe tutucu (20 ms tutar) vuruşu anında görür; gecikmeli zarf onu ~30 ms
    gecikmeyle izler, inişte birlikte iner. Aradaki fark (1 dB eşiğin üstü) 100 Hz alçak rafı yükseltir; raf
    her 16 örnekte yeniden hesaplanır. Açılınca önce şarkının bas düzeyini öğrenir (150 ms; yanlış vuruş yok).
  - Küçük hoparlör bası: dizüstü hoparlörü 100 Hz altını çalamaz. O bölge dördüncü dereceden süzülür (80 Hz),
    yerine basın 2., 3. ve 4. harmonikleri (Chebyshev polinomları, tepe zarfıyla) eklenir; alt oktav eklenmez.
  - **Akıllı taşma koruması:** her şarkının bas tepeleri tam analizde ölçülür (`BassPeakMeter`: 3–27 dB raflarda
    şarkının tepesi ne kadar yükseliyor, alt oktav bandının tepesi). Koruma bas için en kötü durumu (rafın tamamı)
    değil bu ölçülen artışı kullanır: çoğu şarkıda tepe vokal ve davuldan gelir, bas yükselince ses kısılmaz.
    Vuruşun rafı bas düğmesininkiyle aynı köşede (100 Hz): ikisi tek raf gibi, kazançları toplanarak hesaplanır;
    vuruşun en yüksek anı (en fazla 8 dB) ayrılır. Ölçülen kazançlar bas + vuruşun tavanını kapsar (derlemede denetlenir).
    Ölçüm önbellekte saklanır; yeni şarkının ilk çalınışında birkaç saniye en kötü durum geçerlidir.
  - Ayar değişince raf ~40 ms'de, küçük hoparlör, derinlik ve vuruş geçişleri her örnekte yumuşakça uygulanır
    (tık yok). Sıra: vuruş → bas düğmesi → alt oktav → küçük hoparlör (harmonikler de vuruşlu bastan üretilir).
- **Bit-perfect (özel mod, ayarla açılır):**
  - Aygıt WASAPI özel modda, şarkının kendi hızında açılır; biçim aygıtın kabul ettiği en yüksek tamsayıdır
    (32 → 24 → 16 bit, `output::IntFormat`). Yeniden örnekleme yoktur.
  - Ses çıkışı kulaklık düzeltmesini, ekolayzeri ve eşitlemeyi atlar (`RenderControls.bit_perfect`). Çözücü
    tamsayıları 2'nin kuvvetine böldüğü için çıkışta aynı kuvvetle çarpılan örnekler bit bit aynıdır.
  - Tek istisna açılış ve kapanış geçişi: çalma başlarken (sarınca da, yeni oturum) ve duraklatıp sürdürürken ses
    10 ms'de doğrusal açılıp kapanır (tık olmasın). Geçişte kazanç ≤ 1'dir, ses yalnızca kısılır; arada kazanç tam
    1'dir. Bit bit karşılaştıran testler (`bit_perfect_zinciri_…`) geçişten sonrasını karşılaştırır. Sahibinin
    kararı (5 Kasım 2026, Denetim-2 B8): kalsın, belgeye ve Ayarlar'daki yazıya eklensin.
  - Özel modun iki zamanlaması var, ikisi de bazı sürücülerde bozuk: yoklamalı (arabellek ~100 ms) USB ses
    sürücüsünde iyi, Realtek'te aygıt arabelleği hiç tüketmiyor ve ilk arabelleği döngüyle çalıyor (vızıltı; 5 Kasım
    2026, ölçülen oran 0); olaylı (arabellek bir periyot, ~10 ms, her yazım tam arabellek) Realtek'te iyi, USB
    sürücüsünde takılabiliyor (wasapi-rs belgesi). Açılışta önce yoklamalı 400 ms sessizlikle ölçülür (ilk 150 ms sayılmaz: geç
    başlayan aygıt; kalan pencerede tüketilen ≥ sürenin yarısı), olmazsa olaylı denenir (ilk olay 500 ms); o da olmazsa
    şarkı paylaşımlı yoldan çalar. Karar aygıt ve hız başına hatırlanır; başarısızlık ancak iki kez üst üste olursa
    kalıcıdır. Şarkı sonunda bir arabellek sessizlik yazılır; "bitti" yalnızca o kalınca denir.
  - Aygıt biçimi desteklemiyorsa ya da başka program aygıtı tutuyorsa ses paylaşımlı yoldan çalar; neden sinyal
    yolunda (`SignalPath.notice`) yazar.
  - Boşluksuz geçişte hızı farklı şarkı dönüştürülmez: oturum biter, sıradaki şarkı kendi hızında açılır.
  - Boşluksuz geçilemeyen şarkı sonunu (kanal, bit-perfect hız/derinlik farkı) arayüzün yoklamasına bırakmak
    küçültülmüş pencerede sessizlik demekti: WebView2 gizli sayfada zamanlayıcıları saniyede bire, bir süre
    sonra dakikada bire düşürür ve Tauri'nin `backgroundThrottling` ayarı Windows'ta yoktur. Oturum bitmiş,
    arayüzün bildirdiği sıradaki şarkı hâlâ açılmamışsa `lyraska-sira` iş parçacığı (250 ms) 1,5 sn sonra onu
    arayüzün komutlarıyla aynı geçiş yolundan açar (`player::advance_ended`) ve `calma-ilerledi` olayını yollar;
    arayüz olayda durumu hemen sorar (olay zamanlayıcıya bağlı değil). 1,5 sn, sağlıklı arayüzün (250 ms) kendisi
    açmasına yer bırakır: çift açılış olmaz. Her oturum için tek deneme; boşluksuz geçişle zaten çalınmış
    sıradaki yeniden açılmaz; açılamayan dosya oturumu yerinde bırakır (arayüz atlar).
- Ses çıkışı 64-bit örnek verir; aygıtın biçimine (32-bit kayan nokta ya da tamsayı) çevirme yalnızca
  `output`'ta yapılır.
- **Kör test (ABX, `audio/abx.rs`):** aynı şarkının iki sürümünü (ör. FLAC ve MP3) hangisinin çaldığını bilmeden
  karşılaştırma.
  - Önce iki dosya hazırlanır; bu sırada şarkı çalmayı sürdürür, test kurulamazsa hiçbir şey değişmez. Sonra çalan
    oturum kapanır (şarkı ve konum saklanır); test bitince şarkı kaldığı yerde duraklatılmış açılır ve arayüz
    oynatıcının durumunu yeniden sorar. Test sürerken bir şarkı açılırsa test kapanır.
  - İki dosyanın seçilen bölümü (2–60 sn) belleğe çözülür ve aygıtın hızına çevrilir. B, 0,5 sn önceden çözülür;
    kayma (MP3 kodlayıcı gecikmesi gibi), A'nın tek kanala indirilmiş ilk 10 saniyesi B içinde FFT çapraz
    ilintisiyle aranarak ±0,5 sn içinde bulunur. Normalleştirilmiş ilinti 0,5'in altındaysa iki dosya aynı kayıt sayılmaz.
  - Ses yükseklikleri (EBU R128) yalnızca kısarak eşitlenir; eşitlemeden sonra iki bölüm aynı oranda kısılarak
    tepe 0,99'un altında tutulur (taşma koruması bu testte yoktur, gerekmez).
  - Besleme iş parçacığı A, B ya da X'i aynı konumdan çalar: değişim 10 ms çapraz geçişle, bölüm sonu 15 ms
    kısma/açmayla. Halka tampon 80 ms: seçim ~100 ms içinde duyulur. Ses çıkışı `RenderControls.bit_perfect` ile
    kulaklık düzeltmesini, ekolayzeri, bas motorunu ve eşitlemeyi atlar.
  - X her denemede rastgele (işletim sisteminin rastgele tohumu) A ya da B'dir. Sonuç yalnızca sonda verilir: tek
    yönlü binom sınaması (16 denemede 12 doğru ≈ %3,8).
- **Kör geçiş testi (M4a, `audio/crossfade_abx.rs`; oynatıcıda `player/crossfade_blind.rs`):** aynı şarkı çiftinin
  akıllı geçişi (P4b planı + P5 bas takası, oynatıcının varsayılanı) bir karşı çizimle, hangisi olduğu bilinmeden
  karşılaştırılır. Karşılaştırma türü oturumda seçilir ve kayda yazılır: `SmartVsFlat` (aynı yerde 5 sn düz eşit
  güçlü geçiş, hız eşitleme yok) ya da `BassSwapVsNoSwap` (aynı plan, bas takasısız; P5'in öldürme ölçütü).
  - İki çizim de oynatıcının gerçek yolundan aygıtsız çalınır (`player/offline.rs`; eşitleme −14 LUFS ve taşma
    koruması dahil). Karşı çizimin ortası akıllınınkiyle aynı şarkı anlarındadır (gidenin ve gelenin aynı bölümü);
    ikisi de geçişin ortasına göre aynı uzunlukta kesilir: akıllı örtüşme + iki yanda 6 sn. Yalnızca karışım
    yöntemi farklıdır. Her çizimde plan uygulandı mı denetlenir (çıkış ve giriş noktası ±2 kare); uygulanmadıysa
    çift kurulmaz.
  - ABX'ten yalnızca işlemsiz çalıcı (`abx::Playback`, paylaşımlı mod; bit-perfect ayarı testi etkilemez) ve LUFS
    ölçümü alınır. ABX'in bütün bölüme tek kazançlı eşitlemesi kullanılmaz: iki çizimin örnek örnek aynı olan giriş
    ve çıkış bölümleri farklı düzeyde çalar, giriş düzeyi ipucu olurdu. İki çizim zaten oynatıcının eşitlemesinden
    (−14 LUFS) aynı şarkı kazançlarıyla geçer; kazanç verilmez, yalnızca farklı bölümün (ilk farklı kareden son
    farklı kareye) LUFS farkı kayda yazılır, 0,5 dB'yi aşan çift "düzey ipucu" diye özette ayrıca sayılır; hizalama ve "farklı kayıtlar reddedilir" denetimi ayırt etme testi
    içindir, tercih testinde kullanılmaz. Kurulma, şarkının durması ve dönüşü kör testle aynıdır; iki test aynı anda
    kurulmaz.
  - Akıllının etiketi ("1"/"2") tohumdan çıkar (SplitMix64'ün üst biti; tohum işletim sisteminin rastgele anahtarlı
    özetinden); tohum kayda yazılır. Planı yapılamayan çift (`Safe`) denemeye girmez, "atlandı" diye gerekçesiyle
    ayrıca kaydedilir (aynı çift bir kez). Kayda isteğe bağlı "şarkıları tanıyor muydun" yanıtı da yazılır.
  - Dosya işi oynatıcının kilidi altında yapılmaz: özet hazırlıkta okunur, yanıt kilit altında kopyalanır, kilit
    dışında yazılır, kilit altında işlenir (yazılırken ikinci yanıt alınmaz); sonuç dosyasının okuma-değiştirme-yazması
    süreç içinde tek sıradadır (eş zamanlı iki kayıtta biri kaybolmaz).
  - Sonuç yalnızca yerel JSON (veri klasöründe `gecis-testi`, sürüm alanlı, bölünmez yazma); okunamayan dosya
    `.bozuk-<zaman>` adıyla kenara alınır, daha yeni sürümün dosyasına dokunulmaz. Oturum boyu sabit değildir: özet
    her tür için kaç çift yapıldığını ve tek yönlü binom p değerini verir (aynı çiftin tekrarı bağımsız deneme
    değildir: yalnızca ilk yanıt sayılır, tekrarlar ayrıca); eşikler tür başınadır ve yalnızca bilgidir (düz: 20'de
    ≥ 15, 30'da ≥ 20; bas takası: 20'de < 12 öldürme, ≥ 15 hedef). Binom logaritma uzayında hesaplanır (her n'de
    kararlı). Özet o türde 20 çift kaydedilmeden ve test sürerken dinleyiciye gösterilmez; içinde yalnızca 20'ye ulaşmış türler
    bulunur (öteki türün ara sonucu görünmez).
  - Arayüz (Kör test panelinde "Geçiş" sekmesi; `CrossfadeAbxPanel`, `useCrossfadeAbx`, saf metinler
    `lib/crossfadeAbx.ts`): tür seçimi, çalma sırasından önerilen ardışık çiftler ya da kütüphaneden iki şarkı, çiftin
    önden denetimi (`crossfade_abx_check`: plan yapılabiliyor mu; çizmez, kayda yazmaz; yapılamıyorsa planlayıcının
    nedeni), "1"/"2" (aynı görünür; yalnızca çalan seçili), ikisi de dinlenmeden yanıt yok, isteğe bağlı "tanıyor
    muydunuz", sonraki çift (test kurulu kalır). Komutların işi `crossfade_abx/pair.rs`'te: iki yan analiz
    önbelleğinden (`Player::analysis_sources`, kilit altında yalnızca `Arc` kopyası), hazırlık kilit dışında; başarısız
    hazırlıkta hiçbir şey değişmez (süren çift ya da ABX kurulu kalır, şarkı kesilmez); hazırlık sürerken dinleme
    dönemi değiştiyse (test kapatıldı, şarkı açıldı, ABX ya da başka çift kuruldu) bitmiş hazırlık çifti kurmaz
    (`Player::listening_epoch`, `begin_transition`, `abx_install`, `begin_abx_stop` ve her çift kurulumunda artar;
    `crossfade_abx_install_unless_closed`): arada açılan şarkıyı durdurmaz, kurulan ABX'i sessizce kapatmaz; arayüzde
    hazırlık sürerken "Testi bitir" kapalı; çift denetimi ve hazırlık aynı koşulu kullanır (`plan_usable`); yanıt `begin_answer` → kilit dışında yazma →
    `finish_answer`. Sonuç dosyası küçük kullanıcı verisinin klasöründe (Roaming). Test kurulu değilken ilerleme
    `crossfade_abx_overview`: her türde yalnızca çift sayısı, özet yalnızca 20'ye ulaşan türde. Körlük: arayüze giden
    durumda etiketin akıllı olduğu, tohum, plan ve düzey farkı yoktur (`kor_gecis_durumu_ipucu_tasimaz` alan listesini
    sabitler); dinlerken "akıllı/düz" yazılmaz, türün yansız adı gösterilir. Sonuç test
    sürerken hiç verilmez (20 çift dolmuş olsa da; düzenleyici oturumun kararı, 12 Kasım 2026): her yanıttan sonra
    güncellenen sayı, akıllı tercih sayısının artıp artmadığından az önce yanıtlanan çiftte akıllının hangi etiket
    olduğunu söylerdi. Bu yüzden `CrossfadeAbxStatus`'ta özet alanı yoktur; `crossfade_abx_overview` kör geçiş testi
    kuruluyken özeti vermez, yalnızca `summaryHeld` ("sonuç hazır, testi bitirince görünür") der. Karar çekirdekte:
    arayüz atlayamaz (`kor_gecis_sonucu_test_surerken_gosterilmez`). Sonuç test kapatılınca ("Testi bitir"), panel
    test kapalıyken açılınca ya da sonraki oturumda görünür. Gösterilen sonuç da eşik noktalarında **donar**
    (`results::revealed`; bağımsız inceleme Ö1): tür başına ilk 20 çiftin sonucu 20. çiftte, o türde 30 eşiği varsa
    ilk 30'unki 30. çiftte; aradaki yanıtlar (tekrarlar dahil) kayda girer ama gösterilen hiçbir tercih türevi sayıyı
    (akıllı tercih, p, düzey ipucu, tanıdık, tekrar) değiştirmez. Yoksa her yeni çiftten sonra "Testi bitir" ya da
    panel kapat-aç ile sayının artıp artmadığına bakıp o çiftin etiketi öğrenilirdi. Özet bunu dürüstçe yazar ("ilk
    20 çiftin…; sonraki n çift kayda girdi ama bu sayıyı değiştirmez"); `recordedPairs` ve `nextReveal` tercih taşımaz.
    Ölçüm özeti (`summary_of`) donmaz (`gosterilen_ozet_esik_noktalarinda_donar`). Arayüz komutlarının sıra numarası yanıt gelince verilir: komut sürerken gönderilmiş eski
    bir durum sorgusu komutun yanıtını ezmez.

## Görsel yolu

- Şarkı açılınca (ya da önceden, arka planda) analiz edilir: spektrum (60 kare/sn), seviyeler, vuruşlar,
  ölçü başları, bölümler, droplar, enerji. Sonuç `analysis::cache`'te saklanır.
- Görsel Yönetmen (`director`) şarkı haritasından her an için bir not çıkarır (atmosfer, ritim, doku).
- Tempo oktavı (`analysis/tempo.rs`): öz-ilinti tempoyu yarısı ya da iki katıyla karıştırabilir (drum and bass 87,
  yarım tempolu trap 70, yavaş balad 132). Takipçinin ızgarası bant seviyelerinden sınanır: kick ya da snare vuruş
  aralarına düşüyorsa iki katı, tempo 80'in altındayken iki katında da vuruş araları doluysa (hi-hat) iki katı, aralar
  boşsa yarısı seçilir. Gerçek kütüphaneden iki kural daha: 80–100 bulunmuşsa ve gerçek vuruşlar aralığın üçte
  birlerine düşüyorsa 1,5 katı (üç vuruşta iki); aralar vuruşlar kadar güçlü, basta da (her vuruşta kick) ve iki katın
  araları doluysa iki katı (eşit nabız). Aksak ölçü düzeltilmiş tempoya göre aranır. Ölçüm: `docs/arastirma/tempo/`.
- Ölçü (`analysis/meter.rs`, `structure.rs`): vuruş takipçisi eşit aralıklı vuruş arar; aksak ölçüde (9/8 = 2+2+2+3)
  iki sekizlikte bir vuruş bulur ve üçlü grupları atlar. Bu yüzden ölçü sekizlik ızgarasında da çözümlenir; aksak
  bulunursa şarkının vuruşları grup başları olur (`BeatGrid`), şarkı haritasında `grouping` ve ölçü başları
  ızgaradan gelir. Her ölçünün bir güveni var (`meter_confidence`); düşükse yönetmen ölçü başını vurgulamaz
  (`Rhythm.bars_confident`), otoyolun lambaları ölçüye kilitlenmez, bilgi kartında ölçü yazmaz.
- Izgara uydurma ve güven (`analysis/grid_fit.rs`, akıllı geçiş P3a): vuruşlar kare adımına oturmuştur (model 20 ms,
  takipçi 16,7 ms) ve `BeatGrid.bpm` 0,1'e yuvarlıdır (gösterim; değişmedi). Şarkı haritasının `grid_fit` alanı vuruşlara
  sabit tempolu bölümler halinde en küçük kareler doğrusu uydurur: yuvarlanmamış tempo (`bpm_exact`), her bölümün
  demiri (`anchor`), uydurma artığının ortancası ve %95'i (ms) ve `dj_ready`. Kaçan vuruş ızgara numarasından anlaşılır,
  fazladan vuruş (aynı yuvada iki ya da periyodun 0,65'inden yakın) elenir, uydurmadan 30 ms uzak vuruş doğruyu
  bozmaz ama artığa girer. `dj_ready` = sabit tempo (`variable_tempo` kapalı) + eşit aralıklı vuruş (aksak değil) +
  artık ortanca ≤ 8 ms ve %95 ≤ 20 ms + ölçü güveni ≥ 0,5. Eşikler kare adımından türetilmiş ilk tahmindir (yalnızca
  kare adımı: ortanca 5 ms, %95 9,5 ms); GTZAN'da bayrağın AUC'si (`ritim_olcum`, M1b) onları doğrular. Değişken
  tempoda 20 sn'lik pencereler ayrı uydurulur (bölüm tempoları `segments`'te), bayrak her zaman kapalıdır. Hesap
  ritim parçasının parçasıdır (`rhythm_from_frames`): sürüm 10, kareler ve modelin vuruşları önbellekten, şarkı çözülmez.
- Tını vektörü (`analysis/timbre.rs`, Otomatik DJ S3 1. parça): saklanan 32 bant karelerden (şarkı çözülmeden) 107
  boyutlu, kazanç ve uzunluktan bağımsız özet; uzaklık başvuru kümesiyle standartlaştırılmış Öklid. Henüz hiçbir yere
  bağlı değil (önbellekte parçası yok, seçicinin tını terimi 0): GTZAN fault-filtered k-NN karnesi %48,6, önceden yazılı
  eşik %60 tutmadı (`docs/arastirma/tini-olcum/`, `examples/tini_olcum.rs`); sıradaki S3b (yerel paket gömmesi).
- Ton (`analysis/key.rs`): tam analizle aynı geçişte uzun pencereli (~0,37 sn) FFT'den kroma; akort kayması
  dairesel ortalamayla bulunur; Krumhansl–Kessler profilleriyle ilinti. Kroma (saniye başına 12 perde) her zaman
  hesaplanır ve saklanır (parmak izi ve bölüm tonları için). Şarkının tonu için bu yol yalnızca yedektir: paketsiz
  yolun şarkı tonu artık Essentia bgate'ten gelir (aşağıda); kroma yolu yalnızca bgate cevap veremediğinde (sessiz/boş
  ses) şarkının tonunu bulur (`KeySource::Chroma`). Güveni düşük ton gösterilmez. Arayüz `song_key` ile alır;
  kütüphane listesi Camelot kodunu önbellekteki `camelot` sütunundan okur. Ton herkesin dilinde gösterilir
  ("La minör"); Otomatik DJ paneli DJ görünümü sayılır: orada ad yanında Camelot kodu parantezde durur
  ("La minör (8A)", `autoDj.stepKeyText`).
- Ton paketi (yerel; `analysis/key_features.rs`, `key_net.rs`, `key_package.rs`; ölçüm `docs/arastirma/ton-olcum/v2/`):
  kullanıcı Ayarlar → Ton paketi'nden madmom'un ton ağının ONNX'ini kurarsa (ağırlıklar CC BY-NC-SA 4.0: programla
  gelmez, `ton-modeli/hazirla.py` kullanıcının bilgisayarında üretir; boyut + SHA-256 denetimli, veri klasöründe
  `ton-paketi/`) şarkının tonu o ağla bulunur. Aynı çözme geçişinde kanal ortalaması 44,1 kHz'e çevrilir, int16'ya
  yuvarlanır ve madmom'un ön işlemcileriyle birebir log-filtreli spektrograma akar (5 kare/sn, 105 bant; bellekte
  yalnızca kareler); şarkı bitince ağ kısa ömürlü bir iş parçacığında çalışır (120 sn'de ≈ 0,1 sn). Kroma ve akort
  yine hesaplanır (parmak izi); bölüm bölüm ton ağla verilmez (`KeySource::Net`). Ağın olasılığı p ürünün güven
  ölçeğine taşınır (0,30 ↔ 0,35; seçici ve kütüphane aynı eşiği kullanır). Paket yoksa ton paketsiz yoldan (bgate,
  aşağıda) gelir. Paket varken ağ cevap veremezse (< 1,6 sn, > 20 dk) ton kroma yolunun yedeğinden alınır (bgate paketli
  yolda çalışmaz, maliyet için). Ağın geçici bir hatası (iş parçacığı açılamadı, tract hatası) da bilerek kalıcı
  saklanır (`KeySource::NetSkipped`, paketli sürüm): sonsuz yeniden analiz olmasın diye; şarkı paket kaldırılıp yeniden
  kurulunca ya da `key_net` sürümü artınca yeniden denenir (aynı paketi yeniden kurmak sürümü değiştirmez).
- Ton kapısı (`key::key_route`, `consensus`; ölçüm `docs/arastirma/fuzyon-olcum/SONUC-TON-2.md`, `SONUC-EDM-KAPI.md`):
  ton paketi kuruluyken dosyanın tür etiketi (`TrackInfo::genre`, `tag_meta`'nın temizlediği) EDM ise ya da tür etiketi
  yoksa ton yalnızca ağdan; etiket var ve EDM değilse aynı çözme geçişinde bgate (`BgateAudio`) ve libKeyFinder
  (`key_keyfinder`, dosyanın kendi hızı ve kanallarıyla) da çalışır ve ton üçünün uzlaşısıdır (F3: her aday tona üç
  tahminin MIREX puanları toplanır, eşitlikte ağ, bgate, libKeyFinder sırası; `KeySource::Consensus`). EDM listesi ölçüm
  betiğiyle birebir (`key::is_edm_genre`). Güven ağınkidir (ölçümde uzlaşının güveni tanımlı değildi; hangi şarkıda ton
  gösterileceği paketli yolla aynı kalır). bgate ya da libKeyFinder ton veremezse ağın tonu, ağ cevap veremezse
  `NetSkipped` (değişmedi). Paket yoksa kapı yok: bgate (paketsiz bir kapı ölçülmedi). Kapının gelişi yalnızca paketli
  ton sürümünü artırdı (`key_net` 2); eski paketli ton yenilenene kadar gösterilir (`LEGACY_SHOWN_KEY_VERSIONS`). FMAK
  testinde madmom'a göre +0,94 (GiantSteps −0,20, etiketsiz EDM'de 0).
- Davul paketi (yerel; `analysis/drum_features.rs`, `drum_net.rs`, `drum_peaks.rs`, `drums.rs`, `drum_package.rs`;
  seçim `docs/arastirma/davul-olcum/SONUC.md`, eşdeğerlik `PAKET-SONUC.md`): kullanıcı Ayarlar → Davul paketi'nden
  ADTOF'un davul ağının ONNX'ini kurarsa (ağırlıklar CC BY-NC-SA 4.0: programla gelmez, `davul-modeli/hazirla.py`
  kullanıcının bilgisayarında üretir; boyut + SHA-256 denetimli, veri klasöründe `davul-paketi/`; iş akışlarına, kuruluma
  ve depoya girmediğini `check:rules` denetler) arka plan analizi, öbür bütün parçalar güncellendikten sonra her
  kütüphane şarkısında **ayrı bir çözme geçişiyle** bas davul, trampet ve hi-hat vuruşlarını bulur: kanal ortalaması
  44,1 kHz'e, int16'ya; madmom'un ön işlemcileriyle birebir log-filtreli spektrogram (100 kare/sn, 84 bant); ağ
  4 000 karelik örtüşen pencerelerle (ısınma 412, son pencere şarkının sonuna hizalı; tract'ın GRU'su sabit uzunluk
  ister) kısa ömürlü iş parçacığında; ADTOF'un tepe seçicisi ve eşikleri. Sonuç kendi tablosunda (`drum_hits`, göç 21,
  `VERSIONS.drums`): yalnızca vuruşun karesi ve gücü. Analiz kaydına dokunulmaz; paket kurulunca yalnızca bu parça
  hesaplanır, kaldırılınca saklanan vuruşlar silinir. Davul ağında kapanan dosya kendi çökme iziyle (`davul-…`)
  atlanır. Görsel Yönetmen'e henüz bağlı değil (2. parça).
- Ton, paketsiz yolun şarkı tonu (`analysis/key_bgate.rs`): Essentia `KeyExtractor`'ın varsayılanının (HPCP + `bgate`
  profili, Faraldo 2017) saf Rust aktarımı; AGPL-3.0 kaynağından (commit `36ec3d929402`) satır satır, her adımın
  yorumunda dosya ve satır. 44,1 kHz tek kanal, 4096'lık örtüşmesiz çerçeveler (ilki −2048'de), Hann, 25–3500 Hz'te en
  güçlü 60 tayf tepesi, spektrum zarfına göre beyazlatma, 4 harmonikli 12 kutulu HPCP; çerçevelerin ortalaması en büyüğe
  bölünüp 0,2'nin altı sıfırlanır, 24 tonun profiliyle ilinti, güven ilintinin kendisi (`strength`). Akan sese uygun
  (`BgateAnalyzer::push`), durum çerçeve başına 12 sayı; aynı çözme geçişinde kanal ortalaması 44,1 kHz'e çevrilip
  (`BgateAudio`) ağa benzer biçimde akar (Ton paketi kuruluysa yalnızca ton kapısının uzlaşısında çalışır). Güven, ürünün
  gösterme ölçeğine taşınır (`key_bgate::confidence`: 0 ↔ 0, `strength` 0,85 ↔ 0,35, 1 ↔ 1; eşik ton v2'nin
  kalibrasyonundan, `docs/arastirma/ton-olcum/v2/BGATE-URUN.md`), yani bir bgate tonu ancak `strength ≥ 0,85` iken
  gösterilir; seçici ve kütüphane aynı 0,35 eşiğini kullanır. Şarkıya tek ton verdiği için bölüm tonları verilmez
  (`KeySource::Bgate`, ağ gibi). Önbellekte paketsiz ton parçasının sürümü (`cache::VERSIONS.key`, 2); eski `key.rs` tonu (sürüm 1) yenilenene
  kadar gösterilir (`cache::LEGACY_SHOWN_KEY_VERSIONS`), Camelot boşalmaz. Paketsiz GiantSteps
  46,5 → 68,0, GTZAN 50,8 → 69,3. Resmî Essentia ile aynılığı `ton_olcum bgate` ölçer (`BGATE-RUST.md`).
- Açık şarkı haritası (`analysis/map_file.rs`, biçim belgesi `SARKI-HARITASI.md`): harita JSON olarak dışa ve içe
  aktarılır; ses içermez. Eşleşme ses parmak iziyle (`analysis/fingerprint.rs`): analiz karelerinden Haitsma–Kalker
  bant bitleri (15 kare/sn, 24 bit) ve kromadan armoni bitleri (saniyede 12 bit); şarkı yeniden çözülmez. İçe
  aktarılan harita `Spectrogram::set_imported` ile analizin vuruşlarının, yapısının, koreografisinin ve tonunun önüne
  geçer (`beat_grid()`, `song_map()`, `choreography()`); önbelleğe programın analizi yazılır (`saved()`
  `analysis_*` okur). Şarkı açılınca `haritalar/` deposunda dosya damgası tutan harita varsa hemen uygulanır.
- Kinetik şarkı sözleri (`audio/lyrics.rs`, arayüz `LyricsOverlay.tsx`, `lib/lyrics.ts`): sözler şarkı açılınca bir kez
  okunur (yan `.lrc` önce; zamanlı olan seçilir), hiçbir yere yazılmaz. Çekirdek satır ve kelime zamanlarını verir
  (kelime zamanı yoksa hece sayısıyla tahmin); arayüz her karede o anki satırı ve kelimelerin durumunu saf bir
  fonksiyonla hesaplar (`lyricFrame`): satır sıradaki başlayana kadar kalır, arada yumuşakça söner; görünürlük hiçbir
  anda sıçramaz (test). Konum görsellerle aynıdır (ses aygıtının gecikmesi düşülür).
- Arayüz her ekran karesinde `visual_frame` ister; `visual_bridge` çalma konumuna (ekran ve aygıt
  gecikmesi telafi edilerek) karşılık gelen kareyi verir. Görseller ses yolundan (ses çıkışının gerçek zamanlı
  geri çağrısından) veri çekmez; iki bilinçli istisna aşağıda: MilkDrop'un ham dalgası ve "Kendi resmin" çubukları,
  çözme iş parçacığının yazdığı canlı bir kopyadan okunur (ses çıkışı o kopyaya dokunmaz).
- **Ham dalga biçimi** (`audio/waveform.rs`, komut `visual_waveform`; MilkDrop/Butterchurn için): analizde dalga
  saklanmaz (4 dakikalık şarkıda kare başına anlık görüntü onlarca MB olurdu), çalarken canlı bir kopya alınır.
  - **Kim yazar:** çözme iş parçacığı. Halka tampona yazdığı her dilimi önce seyreltip dokunuşa yazar. Bu nokta
    aygıt hızına çevrilmiş tek parça akıştır: her örneğin yeri ses çıkışının "duyulan" sayacıyla
    (`output_heard`) aynı karedir; boşluksuz geçişte şarkılar bu akışta art arda gelir. Ses çıkışının gerçek
    zamanlı geri çağrısı dokunuşa hiç dokunmaz (`ses_yolu_bellek_ayirmaz` etkilenmez). Dokunuş ekolayzerden önceki
    sesi görür.
  - **Seyreltme:** aygıt hızı 88,2 kHz ve üstündeyse [1, 2, 1]/4 süzgeçle ikiye bölünür (Nyquist yakını ≥ 30 dB
    bastırılır), sonra doğrusal ara değerle 44,1 kHz'e getirilir. Süzgeçler simetrik: gecikme yok, `j`. örnek
    akışın tam `j · hız / 44100`. karesindedir. 48 kHz'te katlanan bölge yalnız 22,05–24 kHz (görsele etkisi yok).
  - **Halka:** 4 sn (44,1 kHz'te 176 400 kare, sol/sağ `f32`, ~1,4 MB), oturum kurulurken bir kez ayrılır. Gereken:
    halka tampon (2 sn) + aygıt arabelleği (~0,1 sn) ileride, ses gecikmesi (en çok 0,4 sn) + 1024 örnek geride
    → ~2,6 sn; test `dalga_dokunusu_yeterince_uzun` denetler.
  - **Kim okur:** Tauri komut iş parçacığı (`Player::visual_waveform`): `visual_frame` ile aynı an (duyulan +
    ekran gecikmesi − ses aygıtı gecikmesi) ile biten son 1024 örnek; 3 × 1024 bayt (karışım, sol, sağ), WebAudio
    `getByteTimeDomainData` biçimi (128 = sessizlik). Her örneğe ait olduğu şarkının −14 LUFS eşitleme kazancı
    uygulanır (eşitleme kapalı olsa da; sessiz kaydedilmiş şarkıda da dalga görünsün), kırpılır. JSON yerine ham
    yanıt (`tauri::ipc::Response`, arayüzde `ArrayBuffer`).
  - **Eşzamanlama:** kısa bir `Mutex` (iki taraf da gerçek zamanlı değil; yazar bir dilimi, okuyucu 2 × 1024 örneği
    kopyalar, seyreltme kilit dışında). Çözme halka tamponda 2 sn önden gittiği için kısa bekleme sese yansımaz.
  - **Geçersiz kılma:** dokunuş oturuma aittir. Sarma, şarkı açma, aygıt değişimi yeni oturum (yeni akış, boş
    dokunuş) kurar: eski konumun örneği görünmez. Geçiş sürerken ve kör testte boş yanıt; duraklatınca ve şarkı
    bitince sessizlik (hepsi 128). Henüz yazılmamış ya da halkadan çıkmış örnek sessizliktir, eski veri değil.
- Her sahne yönetmen notunun üç katmanını kullanır:
  - Gece göğü (`sky.ts`) ve gece otoyolu (`highway.ts`): bölüm teması, ruh hâli, drop öncesi gerilim ve drop
    açılımı, ölçü başı. Doku: vuruş yoğunluğu akışı (otoyolda kıvrılmayı ve şehri), tizlerin canlılığı yıldızların
    kırpışmasını hızlandırır; yalnızca hız, parlaklık değil.
  - VU ibreleri ve spektrum: ölçerler müziği olduğu gibi gösterir; arkalarındaki ışık "sahne ışığı"dır
    (`stageLight.ts`). Rengi bölüm teması (`--aurora`), gücü ruh hâli; droptan önce hale daralır, drop'ta
    açılır, ölçü başında kabarır (yalnızca boyut). Spektrumda tepe noktaları droptan önce asılı kalır, tizler
    canlıyken çevik düşer.
  - Gece sürüşü (`DriveScene`): ön camda gece otoyolunun aynı çizimi; torpidonun ve teybin ışığı sahne ışığından,
    teybin VU ibreleri ve spektrumu tek görsel veri akışından. Kasetin makaraları çalarken döner ("animasyonları
    azalt"ta durur). Çerçeve açıkken teyp geri planda (kısık), sinema görünümünde yavaşça belirir.
  - Galeri (`shaderScene.ts`, `shaderSources.ts`, `shaderRenderer.ts`, `ShaderScene`): bulutsu, ışık tüneli,
    kaleydoskop, ipek şeritler, sarmal gökada, yağmurlu cam (gece denizi, ateşböcekleri, kum tepeleri ve kristal ağ
    29 Ekim 2026'da sahibinin kararıyla kaldırıldı). Her biri tek bir parça gölgelendiricisidir ve gece göğünün saf hesabını
    (`stepSky`) paylaşır: bölüm teması renkleri, gerilim ve açılım biçimi, vuruşlar akışı sürer. Sahnenin kodu
    yalnızca biçimi çizer; parlaklık ortak gövdedeki tek çarpandan gelir (`sceneLevel`: perde parlaklığının hız
    sınırlı, tekdüze dönüşümü; müzik ışığı en fazla %28 güçlendirir). Gölgelendiriciye anlık vuruş seviyesi gitmez.
  - Galeri görünümü ve hazır ayarlar (`sceneLook.ts`, `scenePreset.ts`, `useScenePresets`, galeri panosu
    `SceneGallery`): **hız** (0,5–2×) yalnızca hareketi ölçekler. Gölgelendiriciye akış saati yerine sahnenin kendi
    saati gider: her karede akış saatinin artışının (sarılmada modüloyla) hız katı kadar ilerler ve `foldTime` ile
    katlanır; `stepSky`'a giden süre ölçeklenmez (parlaklığın hız sınırı aynı kalır), kırpışma saati de bilerek
    ölçeklenmez (küçük ışıkların parlaklık değişimi hızlanmasın). **Palet**: bölüm teması ya da sabit özgün palet
    (`--scene-palette-<id>-low/high`); değişince görünen renklerden 1 saniyede doğrusal karışır (renk kanalı
    saniyede en fazla tam ölçek). Sabit paletlerin parlaklığı temalarınkini aşmaz (`sceneLook.test.ts`), sahne
    denetimi iki sahneyi en parlak palette ve 2× hızda da ölçer. Parlaklık parametresi yoktur: parlaklık yalnızca
    `sceneLevel`'dan gelir. Hazır ayarlar ve her sahnenin son görünümü tarayıcı deposunda (`lyraska.scenePresets`,
    `lyraska.sceneLooks`; sürümlü JSON); okunurken doğrulanır (hız sınırlanır, bilinmeyen sahne/palet atlanır,
    en fazla 50 kayıt, ad en fazla 40 karakter).
  - Parlaklığı değiştiren her değer yumuşatılır; Epilepsi güvenli modunda ayrıca yarı hızla sınırlıdır
    (`brightnessSlew`). Her sahnenin güvenli mod için kendi parlama testi var.

## Epilepsi güvenliği

Kural (proje sahibinin kararı, 24 Ekim 2026): **varsayılan modda parlama sınırı yoktur**; görseller müzikle birlikte
hızlı yanıp sönebilir, ilk açılışta ışığa duyarlılık uyarısı gösterilir (`FlashWarning`). **Epilepsi güvenli modunda**
hiçbir sahne saniyede 1'den fazla parlamaz (WCAG 2.3.1: bağıl parlaklıkta ≥ 0,1'lik iki zıt değişim, görüş alanının
~%25'i büyüklüğünde bir alanda; `lib/flash.ts` sayar); Görsel Yönetmen saniyede en fazla 1 nabız verir (varsayılan
modda her vuruş), VU'nun kırmızı ışığı 1 sn yanık kalır (varsayılanda 0,5 sn). Güvenli modun davranışı değişmez.
Tasarım tavanları (gök, otoyol, sahne ışığı ve galeri parlaklık bantları, palet geçişi) iki modda da kalır.

- **Kendi sahnelerimiz**: parlaklık tek çarpandan gelir (yukarıda); güvenli modda hız sınırlıdır. Sessiz → tam ses
  farkı parlama eşiğinin altında kalır (`check:scenes` her temada güvenli modda ölçer).
- **Güvenilmeyen sahneler için parlaklık freni** (`lib/flashGuard.ts`, saf hesap ve kanıt `lib/flashGuardMath.ts`):
  MilkDrop presetleri (butterchurn) gibi parlaklığı müzikten bağımsız sıçrayabilen, CI'da denenemeyen (kullanıcının
  kendi dosyaları) görüntüler için WebGL2 son geçişi. Sahne kendi görünmez tuvaline/dokusuna çizer; görünür tuvale
  fren çizer. Fren yalnızca güvenli modda sınırlar (`processSource`); varsayılan modda kare olduğu gibi geçer ve
  frenin durumu ona getirilir (`primeSource`): güvenli mod açılınca fren o kareden sürer. Görüntü 32×18 hücreye,
  hücre 8×8 bloğa (256×144; 1080p'de ~7,5 px) bölünür. Durum, bir
  önceki gösterilen görüntünün kendisidir: **tam çözünürlükte**, doğrusal RGB, kanal başına 16 bit (RGBA16UI,
  ping-pong; 1080p'de 2 × 16,6 MB). Her karede:
  - Ölçüm ekran kartında: her blokta girdiyle durumun piksel piksel parlaklık farkının ortalaması `ΔY_b` ve mutlak
    değerinin ortalaması `D_b` (her karede saklanan durumdan yeniden: yuvarlama birikmez).
  - Gösterilen piksel `O = P + a(b)·(X − P)`: önceki gösterilen pikselle yeni pikselin karışımı (sahnede olmayan
    renk üretilmez). Pay `a`, hücre köşelerinde seçilir (köşeye dokunan hücrelerin en küçüğü) ve blok içinde çift
    doğrusal karışır; fren devrede değilken `a = 1`, görüntü aynı geçer (8 bit renk 16 bit durumdan bit bit aynı
    döner). Parlaklaşmada da ani kararmada da aynı formül. Hücrenin payı iki payın küçüğüdür:
  - **Ortalama sınırı (parlama, kesin)**: köşe ağırlıklı `ΔY`'lerden `α_c`; her hücrenin gösterilen ortalama
    parlaklığı bir karede en çok `r·dt` değişir; hücrelerden oluşan her pencerenin ortalaması hücrelerin ağırlıklı
    ortalaması olduğundan o da. 0,1'lik bir değişim en az `0,1/r` sn sürer: saniyede ≤ `r/0,2` parlama; ekranın 8 bit
    yuvarlaması dahil ≤ `r / (2·(0,1 − 2·0,0045))`. Güvenli mod r = 0,18/sn → ≤ 0,99 (normal hız r = 0,3/sn → ≤ 1,65
    matematikte kalır; program varsayılan modda freni sınırlamak için kullanmaz).
  - **Desen sınırı (kesin)**: en kötü bloğun `D_b`'sinden `β_c`; her bloğun piksellerinin ortalama mutlak
    parlaklık değişimi bir karede en çok `r_p·dt`. Ortalaması hiç değişmeyen ince desenler (1 piksellik şerit ya da
    dama, saniyede 30 kez tersine) yalnızca ortalamayı sınırlayan frenden olduğu gibi geçerdi; dönüştürülen
    gölgelendiricilerle bu kolayca üretilebilir. Bir pikselin 0,1'lik her dönüşü ("tersine dönme") en az
    `0,1 − 2·0,0045` yol ister: her blokta piksel başına saniyede ≤ `r_p / (0,1 − 2·0,0045)` tersine dönme. Hız seçimi:
    ITU-R BT.1702 / Ofcom'a göre zararlı desen belirgin (koyu şeritler 160 cd/m²'nin altında, açıklarla farkı
    ≥ 20 cd/m², yani ~200 cd/m²'lik ekranda ≥ 0,1 bağıl parlaklık), çok şeritli ve titreyen/tersine dönendir (Harding:
    ~3 Hz ve üstü). Normal mod r_p = 0,27/sn → ≤ 2,96 tersine dönme/sn (çift olarak ≤ 1,48); güvenli mod
    r_p = 0,095/sn → ≤ 1,04/sn (kontrast ≥ 0,105 ise ≤ 1). Güvenli hız gece göğünün en hızlı parlaklık eğrisinin
    (0,0913/sn) altına indirilmedi: kendi sahnelerimizin eğrileri frenden değişmeden geçer. r_p ≤ r olduğundan desen
    sınırı ortalamanınkini de sağlar (bloğun ortalaması en çok mutlak değişimi kadar değişir); ikisi de ayrı denetlenir.
  - Sınır yereldir (her blok): BT.1702 ancak ekranın %25'ini aşan deseni yasaklar, fren ekranın küçük bir yerindekini
    de sınırlar (güvenli taraf). `dt` en çok 0,1 sn sayılır; her kare `10⁻⁵` pay düşülür (16 bit durumun yarım adımı
    7,6·10⁻⁶ ve ara değerlerin yuvarlaması).
  - Saklama: ara değerler (`ΔY_b`, `D_b`, paylar) `EXT_color_buffer_float` varsa R32F; yoksa RGBA8'de 24 bit sabit
    nokta. Durum her iki yolda RGBA16UI (WebGL2'de her zaman çizilebilir; aynı sınır). Boy değişince durum en yakın
    komşuyla yeni boya taşınır. Kurulum bir öz denetimle biter (beyaz kare siyahtan ancak `min(r, r_p)·dt` açılmalı:
    desen payı çalışmıyorsa iki katı açılır). Kurulamazsa `createFlashGuard` `{ ok: false }` döndürür: güvenli modda
    güvenilmeyen sahne hiç gösterilmez; varsayılan modda frensiz gösterilir (MilkDrop: Butterchurn'ün kopyası ayrı bir
    2D tuvalde, `milkdrop-scene__raw`; "Kendi resmin": hareketli resmin kareleri 2D tuvalde). Mod değişince geçilir.
  - Güvenli modda ilk karede (ya da `reset`) gösterilen siyahtır: sahne en çok `r_p` hızla belirir (beyaz ekran
    ~10,6 sn).
  - Ekran kartı maliyeti: beş geçiş (blok ölçümü girdiyi ve durumu bir kez okur; hücreler; köşeler; yeni durum; gösterim).
    `check:scenes`'te (SwiftShader, yazılımsal) yükleme + fren + okuma 320×180'de 8–10 ms, 512×288'de ~19 ms; önceki
    (yalnızca ortalamayı sınırlayan, blok durumlu) frenle aynı ölçümde 11 ms ve 19 ms.
  - Hizasız pencereler (önceki bilinen boşluk kapandı): her pencerenin ortalaması en çok piksellerinin mutlak
    değişimi kadar değişir, o da pencereye dokunan blokların toplamıyla sınırlıdır:
    `|Δμ_W| ≤ r_p·dt·N⁺_W/N_W` (N⁺_W: pencereye dokunan blokların piksel sayısı). WCAG penceresinde 1080p'de
    `N⁺/N ≤ 1,06`: hücrelere hizasız her pencerede saniyede ≤ 1,57 parlama (güvenli ≤ 0,55).
  - Kırmızı kanal (isteğe bağlı, `createFlashGuard(gl, { red: true })`; "Kendi resmin" hareketli arka planı):
    her blokta ortalama `|Δ(R − G − B)|` (doğrusal) da ölçülür, hücrenin payı onunla da sınırlanır (r_r = 0,09/sn,
    güvenli 0,03/sn). `320 · max(0, R − G − B)` 1-Lipschitz: pencerenin kırmızı değeri bir karede en çok
    `320 · s_r · N⁺/N` değişir (`flashGuardMath.ts` 9. adım; test: aynı parlaklıkta kırmızı ↔ gri 10 Hz).
    `primeSource`: durum frensiz o kareye gelir (varsayılan modda her karede; güvenli modda yalnızca "Kendi resmin"
    ilk gösterilirken, sabit resmin belirmesi gibi tek geçiş).
  - Bilinen sınırlar: (1) Kırmızı kanal MilkDrop'ta da açık (6 Kasım 2026, sahibinin onayı; ITU-R BT.1702-3):
    aynı parlaklıkta kırmızı ↔ başka renk titreşimi (WCAG "red flash") güvenli modda sınırlanır; bedeli kırmızı
    içeriğin daha yavaş değişmesi. Sahne denetiminin kırmızı denemesi (`lyraska-kirmizi.*`: doygun kırmızı ↔ aynı
    parlaklıkta gri, saniyede dört kez) frenli görüntüde ≤ 1 kırmızı parlama/sn ister. Kapılı PEAT ölçüsü (doygun
    olmayan renk 0) süreksizdir: doygunluk sınırında görünmez bir renk değişimi değeri sıçratabilir; fren sürekli
    (WCAG çalışma tanımı) değeri sınırlar. (2) Fren hızlı hareketi de yavaşlatır (iz bırakır): desen sınırı piksel başına çalıştığı için ince
    ve hızlı ayrıntı (keskin dalga çizgileri, ince doku) da yavaşlar; yavaş ya da yumuşak değişim (piksel başına
    saniyede `r_p`'den yavaş) değişmeden geçer. Gerçek presetlerdeki etkisi gerçek cihazda değerlendirilmeli.
  - Butterchurn kendi WebGL2 bağlamında çizer; çıktısı her karede `processSource` ile dokuya yüklenir
    (`texImage2D`). Bağlamlar arası kopya sürücüye göre işlemciden geçebilir; gerçek cihazda ölçülmeli.
- **Denetim**: `flashGuardMath` testleri (işlemcideki kaynak uygulamayla kötü niyetli girdiler: 0,5–30 Hz kare
  dalgalar, gürültü, tek bölge, kırmızı, hücre yarılarının titreşimi; bloktan ince şerit ve damanın 3–60/sn tersine
  dönmesi, hareket eden keskin doku; yavaş görüntü, yavaş kayan yumuşak doku ve gece göğünün parlaklık eğrisi
  değişmeden geçer) ve `check:scenes`'teki zamana bağlı ölçüm: `flashGuardCheck.ts` (yalnızca denetim paketinde,
  programa girmez) bilerek parlayan deseni ve bilerek tersine dönen ince deseni (512×288'de 1 piksellik şerit ve dama;
  blok 2×2 px, blok ortalaması sabit) gerçek tarayıcıda frenden geçirir, her kare ekranı okur, 4 piksel adımlı bütün
  WCAG pencerelerinde `countFlashes` ile parlamaları, her pikselde `countChanges` ile tersine dönmeleri sayar. Frensiz
  denetim saniyede ~10 parlama ve ~56 desen dönüşü görmeli (ölçüm çalışıyor), frenli her durum (güvenli mod) ≤ 1
  parlama ve ≤ 1,05 desen dönüşü. Yalnızca ortalamayı sınırlayan eski fren bu ölçümde ince şeridi saniyede
  ~35 kez tersine çevirdi.

## MilkDrop sahnesi

Galerinin son sahnesi kullanıcının kendi MilkDrop görsellerini (`.milk`, "preset") Butterchurn 3.0.0-beta.5 ile
çizer. **Lyraska hazır görsel içermez ve dağıtmaz** (lisans durumu: `LISANSLAR.md`).

```
Klasör seç (dialog) ─▶ milkdrop_set_folder ─▶ settings.json'da milkdropFolder (yalnızca yol)
                       milkdrop_list       ─▶ milkdrop::list (klasör + bir alt düzey, en çok 5000, Türkçe sıralı)
görsel seçildi ─────▶ milkdrop_load(path) ─▶ milkdrop::load: bağlantı değil, gerçek yeri klasörün içinde
                                             (en çok bir alt düzey), .milk, dosya ≤ 512 KB;
                                             UTF-8/UTF-16/Windows-1254 → parse.rs (eel.rs döngü kuralı)
                                             → shader.rs: HLSL → GLSL (wasmi kum havuzunda hlslparser.wasm)
                                             → Butterchurn JSON
MilkDropScene ─ loadPreset(json, harmanlama) ─▶ Butterchurn (eel-wasm: EEL → WebAssembly)
   her kare: visual_waveform → render({ audioLevels, elapsedTime: dt }) → görünmeyen tuval
             → flashGuard.processSource(görünmeyen tuval, dt) → görünen tuval
```

- **Çeviri Rust'ta** (`milkdrop/parse.rs`): satırlar anahtarına göre sınıflanır (ayar, `per_frame_N`,
  `per_pixel_N`, `per_frame_init_N`, `wavecode_K_*`/`wave_K_*N`, `shapecode_K_*`/`shape_K_*N`, `warp_N`/`comp_N`);
  MilkDrop 1'in eski ayar adları (`fDecay`, `nWaveMode`, `bAdditiveWaves` …) Butterchurn adlarına eşlenir. Denklemler
  (EEL) metin olarak geçer. Her zaman dört şekil ve dört dalga (Butterchurn bekler). Sınırlar: dosya 512 KB (baytlarda;
  eski kodlamadan çözülen metin üç kata kadar), 20 000 satır, sonlu sayı, ayar tablosu başına 256 ayar; bozuk girdide
  panik yok (rastgele girdi testi). Klasör yolu Windows'ta yalnızca yerel disk (`C:\…`, `\\?\C:\…`; ağ paylaşımı ve
  aygıt yolları değil). Tarama ve okuma arka plandaki iş parçacığında (`spawn_blocking`).
- **Döngü kuralı** (`milkdrop/eel.rs`): denklemler WebView'in ana iş parçacığında çalışır; eel-wasm `while`'ı
  1 048 576 turla sınırlar ama `loop(n, …)`'ı sınırlamaz, iç içe döngüler çarpılır: tek bir görsel programı
  dondurabilirdi. Çeviri bu yüzden:
  - karede ya da açılışta bir kez çalışan denklemlerde (`per_frame_init`, `per_frame`, dalga `init`/`per_frame`,
    şekil `init`) döngüye izin verir ama her `loop(A, B)`'yi `loop(min(1048576, A), B)` yapar (MilkDrop'un kendi
    sınırı) ve iç içe döngüyü reddeder;
  - karede çok kez çalışanlarda (`per_pixel`, dalga `per_point`, şekil `per_frame`: her örnek için) hiç döngüye
    izin vermez; görselde en çok 8 döngü.
  - Metin eel-wasm'ın kendisi gibi okunur (yorumlar `//`, `\\`, `/* */` ve satır sonları atılır; adlar eel-wasm'ın
    sözcük kuralıyla, büyük/küçük harf farksız): yorumdaki ya da `myloop(` gibi başka addaki döngü sayılmaz.
  - Reddedilen görsel Türkçe bir nedenle açılmaz ("…programı dondurabileceği için açılmıyor"); arayüz yazar ve bu
    oturumda bir daha denemez. Kalan risk: 1 048 576 turluk bir döngünün gövdesi çok uzunsa kare yavaşlar (donma
    değil); gerekirse aşağıdaki donma koruması devreye girer. `check:scenes` gerçek tarayıcıda `loop(2000000000, …)`
    içeren deneme presetiyle 60 kare çizer (kırpılmamış hâli zaman aşımına uğrar; elle denendi).
- **Gölgelendiriciler** (`milkdrop/shader.rs`): MilkDrop 2'nin HLSL bükme (`warp_N`) ve birleştirme (`comp_N`)
  gölgelendiricileri görsel açılırken bir kez GLSL ES 3.00'a çevrilir (sonuç bellekte saklanır: en çok 256 kayıt ve 16 MB; 64 KB sınırını aşan metin hiç saklanmaz, anahtar tür + uzunluk + özet, eşleşmede metin ayrıca karşılaştırılır):
  1. **Hazırlık**: MilkDrop'un sarmalaması (örnekleyiciler, `q1`…`q32`, `time`, `texsize` …, `GetBlur1`/`GetPixel`/
     `lum`/`tex2d` makroları; gövde `float4 lyraska_main(float2 uv)` işlevi). `milkdrop-preset-utils`'in
     `prepareShader`'ından (MIT) uyarlandı; `sampler_state` blokları, `sampler sampler_x;` kısa yazımı, takma adlı
     örnekleyiciler ve `lum` adlı değişkenler de düzeltilir.
  2. **Çeviri**: projectM'in hlslparser'ı (`src-tauri/vendor/hlslparser`, MIT; iki küçük `LYRASKA` yaması: hata
     iletisi saklanır, sayılar `strtod`/`snprintf` ile) ve küçük bir C++ köprüsü (`src-tauri/hlsl/shim.cpp`)
     wasi-sdk 30.0 ile WebAssembly'ye derlenmiştir (`src-tauri/hlsl/hlslparser.wasm`, ~150 KB, `build.sh`). Rust'ta
     saf Rust yorumlayıcı `wasmi` 2.0 çalıştırır: her çeviri yeni bir örnekte, en çok 1 milyar adım ("yakıt"; gerçek
     gölgelendiriciler ≤ 85 milyon) ve 64 MB bellek; dosya/saat/ağ yok (WASI işlevleri "desteklenmiyor" döner).
     Çeviricide sonsuz döngü, bellek taşması ya da bozuk girdi yalnızca o gölgelendiricinin çevrilememesi olur;
     program çökmez, donmaz, `unsafe` yok. Girdi en çok 64 KB, çıktı 512 KB.
  3. **Butterchurn biçimi**: çıktının başlığından Butterchurn'ün kendi tanımladıkları atılır; `rad`, `ang`,
     `uv_orig`, `hue_shader` (Butterchurn'de `main()`'in yerel değişkenleri) ve `q1`…`q32` (Butterchurn'de uniform
     makroları; presetler onlara yazabilir) her pikselde `lyraska_inputs(…)` ile genel değişkenlere kopyalanır.
     Çeviriden gelen başlık yalnızca GLSL karakterleri taşıyabilir (tırnak, `#`, `$`, ters bölü yok); arayüze
     yalnızca metin gider, Butterchurn ekran kartına derletir.
  4. **Döngü kuralı** (`milkdrop/shader_loops.rs`): gölgelendirici her pikselde çalışır; piksel başına 10⁸ turluk
     bir `for` ya da `while (true)` ekran kartını saniyelerce meşgul eder, Windows sürücüyü sıfırlar (TDR: ekran
     kararır, bütün WebGL bağlamları kaybolur). Denetim **çevirinin çıktısında** yapılır: önişlemci açılmış
     (`#define N 100000000` sayıya dönüşmüş, makroyla gizlenmiş döngü görünür), yorumlar atılmış, yazım tek
     biçimlidir; ekran kartına giden metin tam olarak denetlenen metindir. İzin: yalnızca
     `for (int|float i = SABİT; i <,<=,>,>= SABİT; i++ / i-- / i += SABİT / i -= SABİT)`; SABİT sayı ya da ilk
     değeri sayı olan, hiç değiştirilmeyen genel değişken (`static const int N = 8;`). Tur sayısı benzetilerek
     bulunur (kayan noktada ekran kartının 32 bitiyle: adım değeri değiştirmiyorsa bitmez sayılır), en çok 256
     (DirectX 9 `ps_3_0`'ın döngü sayacı da en çok 255'tir); sayaç gövdede değiştirilemez (atama, `++`, `inout`);
     iç içe en çok 2 (çağrılan işlevlerinkiler dahil), en çok 8 döngü, piksel başına en çok 1024 tur ve 16 384
     işlev çağrısı. `while`/`do` yok. Etki tahmini: gerçek presetlerdeki döngüler bulanıklaştırma çekirdeği gibi
     küçük ve sabit sınırlıdır (MilkDrop'un `ps_2_x` profilleri döngüyü açar, 512 komut sınırı uzun döngüye
     zaten izin vermez); korpusta değişken sınırlı ya da `while` döngüsü olan az sayıda gölgelendirici sade
     hâline düşer (`korpus_olcumu` nedenleri sayar).
  - Çevrilemeyen gölgelendirici atılır (öteki kalır), görsel "sade hâliyle" çalar, galeride nedeniyle birlikte
    yazılır ("Neden: …") ve günlüğe bilgi olarak düşer (`shaderError`). Çeviri ekran kartında derlenemezse
    arayüz (`milkdropShaders.ts`) Butterchurn'ün programının bağlanma durumuna bakar ve onu varsayılanla değiştirir
    (yoksa görüntü kararırdı; galeride "ekran kartında derlenemedi" yazar).
  - Ölçüm (yerel, preset depoya girmez; `shader::tests::korpus_olcumu`): projectM "Cream of the Crop"
    (9 603 preset, 15 524 gölgelendirici) bkz. ROADMAP. Gölgelendiricinin ürettiği her kare yine parlaklık
    freninden geçer; `check:scenes` bilerek çakan özgün bir gölgelendirici denemesiyle (`lyraska-golge.milk`) bunu
    ölçer.
- **Eval yok**: Butterchurn `onlyUseWASM: true` ile kurulur; JavaScript yolu (`loadJSPreset`, 8 `new Function`) hiç
  çağrılmaz. CSP: `script-src 'self' 'wasm-unsafe-eval'` (`'unsafe-eval'` yok). `check:scenes` programı bu CSP ile
  açar, sayfada dizgi değerlendirmesinin engellendiğini ve Butterchurn'ün yine çizdiğini denetler; CSP'den
  `'wasm-unsafe-eval'` çıkarılınca görsel açılmaz (elle denendi).
- **Görünmeyen tuval**: Butterchurn kendi OffscreenCanvas'ına (DOM'da değil) çizer; her karede bir 2D tuvale kopyalama
  özelliği kapatılır (`outputGl = null`). Görünen tuvale yalnızca parlaklık freni çizer (varsayılan modda kareyi olduğu gibi geçirir).
  Fren kurulamazsa varsayılan modda Butterchurn ayrı bir 2D tuvale frensiz çizer; güvenli modda sahne yerine
  açıklama görünür.
- **Ne zaman değişir** (`lib/milkdrop.ts`, saf ve test edilir): Görsel Yönetmen'in notunda yeni bölüm başlayınca ya
  da drop açılınca; iki kendiliğinden geçiş arası en az 15 sn (çalarken; bu süre dolmadan gelen bölüm başı
  ertelenir, süre dolunca ilk ölçü başında geçilir), bölüm çok uzunsa 90 sn sonra ilk ölçü başında; analiz yoksa
  90 sn'de bir. Harmanlama en az 3 sn (kendiliğinden 5 sn). Önceki/Sonraki geçmişle;
  yeni seçim yakın zamanda gösterilmemiş rastgele bir görsel. Kendiliğinden değiştirme galeriden kapatılabilir.
- **Donma koruması**: çalan görselin yolu tarayıcı deposunda işaretli durur (açılmadan önce yazılır, görsel çaldığı
  sürece kalır); başka görsele temiz geçişte, sahneden çıkınca ve sayfa kapanırken (`pagehide`, `beforeunload`)
  silinir. Program bir görsel çalarken zorla kapatılırsa işaret kalır: bir sonraki açılışta o görsel kalıcı
  **atlananlar** listesine girer (en çok 50) ve kendiliğinden ya da "Sonraki" ile hiç seçilmez. Bu oturumda açılamayan
  ya da çizerken hata veren (ör. WebAssembly tuzağı) görsel de oturum boyunca atlanır; çizim hatasında sonraki görsel
  harmanlamadan gelir. Seçilebilecek görsel kalmadıysa hiçbiri açılmaz, neden yazılır. Galerideki "Atlananları
  yeniden dene" listeyi boşaltır (kullanıcının açık seçimi).
- **Ekran kartı donması**: bir gölgelendirici ekran kartını uzun süre meşgul ederse Windows sürücüyü sıfırlar
  (TDR), WebGL bağlamları kaybolur ve sahne yeniden kurulur; yeniden kurulum aynı görseli bir daha açsaydı döngü
  sürerdi (temiz kareler kayıp sayacını sıfırlar). Bu yüzden görsel açılırken ya da açıldıktan sonraki 10 sn içinde
  (`GPU_HANG_SECONDS`) görünen tuvalin ya da Butterchurn'ün tuvalinin bağlamı kaybolursa görsel suçlanır: kalıcı
  atlananlara girer (donma işaretiyle aynı liste), galeride nedeni yazılır, yeniden kurulum sonrakini açar. 10 sn'den
  sonraki kayıp (ör. sürücü güncellemesi, uyku) görseli suçlamaz.
- "Animasyonları azalt" açıksa sahne çalışmaz, açıklama görünür. Güvenli modda fren r = 0,18/sn, r_p = 0,095/sn;
  varsayılan modda fren sınırlamaz (kare olduğu gibi geçer).
- Bağlam kaybı: görünen ya da görünmeyen tuvalin bağlamı kaybolursa sahne baştan kurulur, görsel yeniden açılır; arada
  temiz bir kare çizilmeden art arda 3 kezden fazla kaybolursa sahne bırakılır (temiz kare sayacı sıfırlar).

## Arayüz yapısı

- `PlayerScreen` yalnızca parçaları birleştirir:
  - `SceneStage`: tam pencere sahne.
  - `LiveChrome`: akıcı konumu gösteren katmanlar (`useLivePosition`); çalarken her karede yalnızca bunlar
    yeniden çizilir:
    - `NowPlaying`: büyük başlık.
    - `InfoStack`: drop sayacı, bilgi kartları, sıradaki.
    - `Dock`: şarkı haritası şeridi ve düğmeler.
  - Çekmece: kütüphane, ekolayzer, işaretleme, senkron, kör test, ayarlar. Yalnızca bir şey değişince (ses motorunun
    saniyede 4 bildirimi, kullanıcı) yeniden çizilir.
- Durum ve davranış hook'lardadır:
  - `usePlayback`: oynatıcı ve çalma sırası; `enqueue` şarkıyı çalandan hemen sonraya ya da sona ekler (karışıkta da; sıradaki değişince `set_next` yeniden bildirilir; çekirdek sıradakini aldıysa, `PlaybackStatus.takenNext`, eklenenler onun arkasına girer).
  - `useDrawer`: çekmece ve Esc.
  - `useScene`: sahne seçimi; 1–9 ve 0 tuşları, PageDown/PageUp sıradaki/önceki sahne (`SceneGallery`: üst
    çubuktaki galeri listesi).
  - `useScenePresets`: galeri sahnelerinin görünümü (hız, palet) ve hazır ayarlar.
  - `useDropToLibrary`: sürükle-bırak.
  - `useIdle`: sinema görünümü.
  - `useSongMap`: çalan şarkının haritası.
  - `useAbx`: kör test (panel kapanınca süren test duraklatılır).
- Hesaplar saf fonksiyonlardadır (`src/lib/`) ve ayrı ayrı test edilir.
- Renkler `src/styles/global.css` içindeki `:root` değişkenlerinden gelir.

## Veri ve kalıcılık

| Ne                                                  | Nerede                                                                | Sürüm/değişiklik nasıl yönetilir                                                     |
| --------------------------------------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| Kütüphane ve analiz önbelleği                       | `library.sqlite3` (yerel veri klasörü)                                | `storage.rs`: sıralı göç adımları (`user_version`); bozuksa `.bozuk-<zaman>` kenara  |
| Analiz sonuçlarının geçerliliği                     | aynı dosya, `analyses` tablosu                                        | Parça başına sürüm (`cache::VERSIONS`); yalnızca değişen parça yeniden hesaplanır    |
| Şarkı etiketlerinin okunuşu                         | aynı dosya, `tracks.tags_version`                                     | `TAGS_VERSION` (okuma kuralı değişince; şu an 2: tür ve yıl)                         |
| Şarkının türü ve yılı                               | aynı dosya, `tracks.genre`, `tracks.year` (göç 16)                    | `audio::tag_meta`; tarama yeniden okur (yeniden üretilebilir)                        |
| Çalma sırası ve konum (kaldığı yerden sürdürme)     | `oturum.json` (Roaming veri klasörü)                                  | `session_state.rs`: bölünmez yazma, `version` alanı; bozuk/yabancı sürüm boş sayılır |
| Ayarlar                                             | `settings.json`                                                       | Eksik alan varsayılanla dolar; bozuk dosyada varsayılanlar                           |
| MilkDrop klasörü                                    | `settings.json`, `milkdropFolder`                                     | Yalnızca yol; göreli ya da `..` içeren yol unutulur. `.milk` dosyaları kopyalanmaz   |
| MilkDrop donma işareti, atlananlar                  | tarayıcı deposu (`lyraska.milkdrop.*`)                                | En çok 50 yol; bozuk kayıt boş sayılır; "Atlananları yeniden dene" boşaltır          |
| İşaretler                                           | `isaretler/*.json`                                                    | Dosyada `format` alanı                                                               |
| İçe aktarılan şarkı haritaları                      | `haritalar/*.json`                                                    | Biçim sürümü (`map_file::VERSION`); şarkı dosyası değişince uygulanmaz               |
| Hata günlüğü                                        | `logs/lyraska.log` (yerel veri klasörü)                               | 1 MB'ta bir yedeklenir                                                               |
| Dinleme geçmişi                                     | `library.sqlite3`, `plays` ve `play_tracks` (göç 15)                  | Göç adımıyla; **yeniden üretilemez**; Ayarlar'dan silinir; yerel                     |
| Çalma listeleri                                     | `library.sqlite3`, `playlists` ve `playlist_entries`                  | Göç adımlarıyla; `.m3u8` ile dışa/içe aktarılır                                      |
| Söz modelinin emisyonları ve zamanlanmış sözler     | `library.sqlite3`, `lyrics_emissions` ve `lyrics_alignments` (göç 10) | Model ya da söz değişince yeniden hesaplanır (yeniden üretilebilir)                  |
| Kullanıcının sözleri                                | `sozler/` (yerel veri klasörü)                                        | Müzik dosyasına dokunulmaz; **yeniden üretilemez** (kullanıcı yazdı)                 |
| Kullanıcının kapakları ve "Kendi resmin" arka planı | `kapaklar/` (yerel veri klasörü)                                      | Müzik dosyasına dokunulmaz; **yeniden üretilemez** (kullanıcı seçti)                 |
| Söz paketi (model dosyası)                          | `soz-paketi/` (yerel veri klasörü)                                    | Boyut ve SHA-256 denetimli; yeniden kurulabilir                                      |
| Yedekler ve geri yükleme                            | seçilen dosya; `otomatik-yedekler/`, `eslesmeyenler.json` (yerel)     | Kap ve içerik sürümü; daha yeni sürümün yedeği reddedilir (aşağıda)                  |

**Kaldığı yerden sürdürme (`session_state.rs`, `oturum.json`):** çalma sırası (karışık sıra ve asıl sırası dahil) arayüzde
yaşar; çekirdek yalnızca doğrular, bölünmez yazar ve açılışta bulunamayan dosyaları o açılış için sıradan çıkarır. Sıra yalnızca sıra ya da çalan şarkı
değişince yazılır; konum ayrı küçük dosyaya (`oturum-konum.json`) duraklatınca/sürdürünce, çalarken 15 sn'de bir ve pencere
kapanırken yazılır. Konum dosyası sıra dosyasının damgasını taşır (eski konum yeni sıraya uygulanmaz); bütün yazımlar tek kilit altında sıralanır (zehirlenmiş kilit kurtarılır) (eşzamanlı yazım geçici dosyayı bozmasın); 100 000
şarkıdan büyük sıra çalan şarkıdan başlayarak kırpılır. **Bulunamayan şarkılar kayıttan silinmez** (`session_state::Kept`):
o açılışta çalınmaz, sıradan geçici çıkar ve başlıkta tek satır bilgi görünür; arayüzün yazdığı sıra açılıştakiyle aynı
kaldıkça (yalnızca çalan yer ve konum ilerler: Sonraki, Önceki, şarkı sonu, boşluksuz geçiş) çekirdek kayda eksiksiz sırayı
yazar, disk geri takılınca bir sonraki açılışta onlar yeniden sıraya gelir. Kullanıcı sırayı kendisi değiştirince (başka
liste, ekleme, karıştırma) yeni sıra olduğu gibi yazılır. Hiçbir dosya bulunamazsa (takılı olmayan disk) sürdürülmez ve
kayıt silinmez; çekirdek kapanışta
(`RunEvent::Exit` ve geri yüklemenin yeniden başlatması, `commands::shutdown_states`; ses durmadan önce) konumu tazeler.
Oturum kaydı **yedeğin kapsamında değildir** (bu bilgisayarın dosya yollarından oluşan çalma durumu): geri yükleme ona
dokunmaz, yeniden açılış eski kopyanın kapanırken yazdığı yerden sürer (`backup::restore_tests::acilis_*`). Açılışta `session_restore_track` şarkıyı **duraklatılmış** olarak
kaydedilen saniyede yükler (kendiliğinden çalmaz; konum şarkının son saniyesindeyse ya da geçersizse başa); bu arada
kullanıcı bir şarkı açtıysa ya da açmaktaysa dokunmaz (`Player::is_untouched`: oturum yok, süren geçiş yok, bu açılışta
hiç geçiş başlamadı; yükleme sürerken kullanıcı şarkı açarsa geçiş numarasından anlaşılır, `false` döner). Arayüz de
kullanıcı o arada sıra kurduysa (seçti, ekledi, karıştırdı) kayıtlı sırayı uygulamaz. Sürdürme bitmeden kayıt yazılmaz
(sürdürme kararı verilmeden eski kayıt ezilmesin); bitince kullanıcının o arada kurduğu sıra yazılır. Karışık çal
tercihi eskiden olduğu gibi tarayıcı deposundadır. Tekrar kipi yoktur (henüz özellik değil), bu yüzden kaydedilmez.
Testler: `session_state::tests`, `commands::tests::surdurme_*`, `usePlaybackResume.test.ts`. Karar ve adımlar
(`clamp_resume_start`, `begin_restore`, `finish_restore`) `session_state.rs`'tedir; komut yalnızca kilit ve iş parçacığıdır.

**Medya tuşları ve Windows medya kontrolleri (`media_keys.rs`):** `souvlaki` 0.9 (MIT; yalnızca `cfg(windows)`
bağımlılığı, `windows` 0.62 ile aynı sürüm) Windows'un SystemMediaTransportControls'ünü sarar; WinRT çağrılarının
`unsafe`'i kütüphanenin içindedir, Lyraska'nın kodunda `unsafe` yoktur. Düğme basışı (Çal, Duraklat, Sonraki,
Önceki, Durdur; klavyenin medya tuşları, ses düzeyi paneli, Bluetooth kulaklık düğmeleri) arayüze `medya-dugmesi`
olayıyla gider; çalma sırası arayüzde olduğu için Sonraki/Önceki'yi o uygular (`lib/mediaKeys.ts`: Çal çalarken,
Duraklat dururken iş yapmaz). Program→Windows yönünde çekirdek kendi iş parçacığında şarkı adı, sanatçı, albüm,
süre, kapak (şarkıya özgü geçici dosya, büyük veri klasöründe `medya/`; kapağı yoksa şeffaf yer tutucu; boş alanlar boş metin
olarak yazılır ki önceki şarkının bilgisi kalmasın) ve durumu yalnızca değişince yazar (`plan`). Yoklama yan işsiz
`Player::now_playing_snapshot`'ı okur (`status()` dinleme günlüğünü ve geçiş planını ilerletirdi). Bir düğmeye basılınca
yoklama 1,5 sn boyunca 100 ms'ye iner (`poll_wait`): panel yeni durumu hemen gösterir, Windows'un eski duruma göre gönderdiği
Çal/Duraklat boşa gitmez. Kapanışta (`RunEvent::Exit`) iş parçacığına durma iletisi gider; medya kontrolleri bırakılır,
en çok 300 ms beklenir (`Worker::stop`).
Ağ yok. Windows dışında yalnızca saf kısım (`plan`, düğme adları) derlenir ve sınanır; gerçek tuş
`docs/DOGRULAMA.md` I2'dedir. Reddedilen seçenekler: `tauri-plugin-global-shortcut` (yalnızca tuş, SMTC paneli ve
kapak yok; tuşu başka programdan çalar), `windows` ile doğrudan SMTC (aynı işi `unsafe`'le yeniden yazmak gerekirdi).

**Dinleme günlüğü (gizlilik):** Lyraska her dinlemeyi (şarkının yolu, başlangıç anı ve yerel saat farkı, duyulan
süre, nasıl bittiği ve başladığı, sıranın karışık olup olmadığı, bir önceki şarkı) yalnızca bu bilgisayarda,
`library.sqlite3` içinde saklar; ağa hiçbir şey gitmez (telemetri yok). Otomatik DJ seçimi bundan öğrenecek.
Ayarlar'daki "Dinleme geçmişini sil" düğmesi (onaydan sonra) bütün kayıtları siler; silinen içerik dosyada
kalmasın diye `secure_delete` açılır ve yazma günlüğü boşaltılır. Şarkı kütüphaneden çıkınca geçmişi silinmez, dosya
taşınırsa eski yolun geçmişi sahipsiz kalır (seçici kullanmaz). Program çökerse çalmakta olan dinleme yazılmaz.
Şarkıyı Otomatik DJ koyduysa başlangıç nedeni `AutoDj` (kod 6) yazılır: sıranın her yeri DJ işaretini taşır
(`Queue.autoDj`, kullanıcının eklediği ya da başta çalan şarkı işaretsiz), arayüz bunu açılışta (`open_track`)
ve sıradakini bildirirken (`set_next_track`) söyler; çekirdek boşluksuz/planlı geçişte ve kendi açışında bildirilen
yolun işaretine bakar (çekirdek DJ şarkısını akışa almışken araya eklenen şarkı işareti silmesin diye son 8 yol).
Setten bir şarkıya kullanıcının tıklaması `Picked`, "Önceki" `Previous` kalır. Kodlar tamsayıdır, göç ve CHECK
yoktur; okuyan tek yer şarkı başına özettir ve bilinmeyen kodu (daha yeni sürüm) satırı atlamadan sayar, kullanıcının
seçimi saymaz (`auto_dj`). Eski sürüm `start_reason`'ı hiç okumaz; yedek kodu olduğu gibi taşır.
"Sonuna kadar" tek başına "tam dinleme" değildir (son saniyelere sarıp bitirmek): tam sayılması için şarkının
yarısı (en çok 4 dk) duyulmuş olmalı. Planlı geçişle kesilen şarkı ayrı bir bitiş koduyla yazılır. "Önceki" 3 sn'den
sonra şarkıyı başa sarar (aynı dinleme sürer, sarma işaretlenir): duyulan süre bu yüzden şarkının süresini aşabilir.
Önceki şarkı bağlamı yalnızca 10 dk içinde bitmiş, farklı bir şarkıdan alınır.
**Beğen / beğenme** (Dock'taki iki düğme; `plays.feedback`): geri bildirim **dinleme başına yazılır, şarkı düzeyinde
okunur**. Çalan dinlemeye `ListenTracker` tutar ve kayıtla birlikte yazar (kısa da olsa yazılır); sonraki dinlemeye
taşınmaz. Şarkının geçerli tercihi, geri bildirimi olan en son dinlemenin değeridir: 1 beğen, -1 beğenme, 0 geri alındı
(önceki beğeniyi siler); dokunulmayan yeni dinleme (NULL) öncekini bozmaz. Şarkı çalmıyorsa komut günlükteki en son
dinlemeye yazar: o sırada kayıt yazıcı kanalından henüz geçmemiş bir dinlemeye denk gelirse (milisaniyelik pencere) bir
önceki kayda düşer; zararsızdır, tercih yine şarkıya yazılmış olur. Geçmişi silmek tercihleri (çalan dinlemenin
henüz yazılmamış olanı dahil) de siler; arayüz silme sonrası ekrandaki durumu sıfırlar.
**Kısa kayıt kuralı:** 0,5 sn'den kısa dinleme yalnızca geri bildirim 1 ya da -1 ise yazılır (0, geri alma, yazılmaz).
Böyle kayıt yalnızca tercih içindir: `verdict`'te Neutral'dır (atlama ve tam dinleme sayısını etkilemez) ve sonraki
dinlemenin önceki şarkı bağlamına girmez.

Windows'ta iki veri klasörü vardır; adları program kimliğidir (`tauri.conf.json` `identifier`; eski hesap adını
taşır, değişirse kullanıcı verisi kaybolur): gezici `%APPDATA%\io.github.gozlemesevdalisi.lyraska` (ayarlar,
işaretler, haritalar: küçük, kullanıcıya ait, **yeniden üretilemez**) ve makineye özgü
`%LOCALAPPDATA%\io.github.gozlemesevdalisi.lyraska` (kütüphane + analiz önbelleği, günlükler: büyük, yeniden
üretilebilir; silinirse müzik klasörleri yeniden eklenir). **Dikkat** (11 Kasım 2026'da belgelendi): aynı Local
klasörde kullanıcının yeniden üretilemeyen verisi de var: çalma listeleri (`library.sqlite3` içinde), dinleme geçmişi (aynı dosya, `plays`), `sozler/` ve
`kapaklar/`. Local klasörü silmek bunları da siler; bu yüzden **Ayarlar → Yedek** vardır (aşağıda). `npm run check:docs` belgelerdeki klasör adlarını
kimlikle karşılaştırır. Eski sürümlerin gezici klasöre yazdığı kütüphane ilk açılışta bir kez taşınır (`data_dirs.rs`);
taşınamazsa eski yer kullanılır.

**Yedek ve geri yükleme** (`backup/`; 11 Kasım 2026): Ayarlar'daki "Yedekle", yeniden üretilemeyen kullanıcı verisini
kullanıcının seçtiği **tek dosyaya** (`*.lyraska-yedek`) yazar; yazmak ve okumak yereldir, ağ yoktur.

| Yedeğe giren                                                           | Yedeğe girmeyen (yeniden üretilir ya da büyük)                    |
| ---------------------------------------------------------------------- | ----------------------------------------------------------------- |
| Çalma listeleri (adlar, sıra, kimlik; `playlists`, `playlist_entries`) | Şarkılar ve etiketleri (`tracks`), analiz önbelleği (`analyses`)  |
| Dinleme geçmişi ve beğeniler (`plays`, `play_tracks`)                  | Söz emisyonları ve zamanlanmış sözler (`lyrics_*`)                |
| Ayarlar (`settings.json`)                                              | Ritim ve söz model dosyaları (`soz-paketi/`), günlükler           |
| İşaretler (`isaretler/`), şarkı haritaları (`haritalar/`)              | Müzik dosyaları (depoya da yedeğe de girmez)                      |
| Kullanıcının sözleri (`sozler/`), kapaklar (`kapaklar/`)               | Geçici, gizli ve kısayol dosyalar                                 |
| Kör geçiş testinin sonuçları (`gecis-testi.json`; biçim 2)             | ABX sonucu (diske yazılmaz), `gecis-testi.json.bozuk-*` kopyaları |

Dosya biçimi (`backup/container.rs`): girdi başına ayrı sıkıştırma (deflate) ve SHA-256, sonda manifest (JSON: biçim
sürümü, şema sürümü, Lyraska sürümü, girdi listesi), manifestin kendi özeti. Veritabanından yalnızca bu tablolar,
kendi JSON biçimiyle (`veri/kullanici.json`, şema sürümünden bağımsız) ve **tek okuma işleminde** alınır: çalarken
yazılan geçmişle yarışmaz. Yazılan yedek hemen baştan sona okunup doğrulanır. Her yedek, girdilerini okuyabilen
**en eski biçimle** yazılır (`container::required_format`): biçim 1 ilk biçimdir, biçim 2 kör geçiş testinin sonuçlarını
(`testler/gecis-testi.json`) ekler. Yeni program iki biçimi de açar; biçim 1'i bilen eski program, sonuç dosyası olmayan
yeni yedeği açar, olanı girdilere bakmadan "daha yeni bir sürümüyle alınmış" diye reddeder (girdi adına gelse
"geçersiz dosya adı" derdi). Tek dosyalar (`settings.json`, `gecis-testi.json`) yalnızca yedekte varsa değişir;
yedekte yoksa mevcut dosyaya dokunulmaz: yokluk "boş" demek değildir (ayar okunamayınca yedeğe girmez, eski yedekte
geçiş testi hiç yoktur), günlerce süren dinleme eski bir yedekle sessizce silinmesin. Klasörler ise yedekteki hâline döner.

Geri yükleme **değiştirir, birleştirmez** ve **ya tamamen olur ya hiç** (`backup/restore.rs`). Çalışan programın
altındaki dosyalar değişmez: yedek doğrulanıp `geri-yukle-bekliyor.lyraska-yedek` olarak beklemeye alınır (salt okunur yedeğin kopyasından bu işaret kaldırılır), program
yeniden açılır (eski kopya kilidi bırakana kadar yeni kopya 30 sn bekler; bırakmazsa anlaşılır bir mesaj çıkar;
kapanış 10 sn'de bitmezse arayüz "kapatıp yeniden açın" der) ve `lib.rs`'te, **yalnızca tek örnek kilidi alınmışsa**
(`data_dirs::restore_allowed`; kilit dosyası açılamadıysa yedek bekler, günlüğe yazılır; yarım kalmış bir iş de
kurtarılmaz, `backup::recovery_blocked` kullanıcıya söyler ve güvenli modu yalnızca bellekte açar), hiçbir şey açılmadan
`backup::apply_pending` çalışır:
(0) önceki yarım işler kurtarılır (aşağıda; tamamlanamazsa bekleyen yedek uygulanmaz, `.askida` olarak saklanır).
Sıra kodun adım numaralarıyla aynıdır (`restore_inner`): (1) yedek yeniden doğrulanır, (2) veritabanı açılır: bozuksa
silinmez, `.bozuk-<zaman>` adıyla kenara alınır (hata mesajlarında da söylenir; `-wal`/`-shm` taşınamazsa taşınanlar
geri konur, geri konamazsa mesaj "dokunulmadı" demez), daha yeniyse hiçbir şey değişmez,
(3) **mevcut verinin otomatik yedeği** `otomatik-yedekler/`'e alınır (mevcut çalma listeleri ve geçmiş
okunamıyorsa ya da yedek alınamıyorsa geri yükleme başlamaz), (4) bütün klasörler ve yedekteki tek dosyalar (`settings.json`, `gecis-testi.json`) yan kopyalara
(`*.geri-yukleniyor`) yazılıp diske işlenir (`sync_all`, **yazma izinli tutamakla**: Windows'ta `FlushFileBuffers` salt
okunur tutamakta "erişim engellendi" der; Windows'ta klasör senkronu yok), (5) önceki işten kalan `*.onceki` park edilir
(ad değişikliği klasör eşlenerek diske işlenir) ve günlük `geri-yukleme-gunlugu.json` yazılır, (6) yan kopyalar yerine geçer (eskisi `*.onceki`; ad değiştirme geçici "erişim
engellendi"de, ör. antivirüs, 10 × 100 ms yeniden denenir; Windows'ta paylaşım/kilit ihlali 32, 33 de), (7) veritabanı tek işlemde
değişir ve işlemle birlikte günlükteki izi SQLite başlığındaki `application_id`'ye yazar, (8) **veritabanı değiştikten
sonra** yedek kapsamı dışındaki dosyalar (alt klasör, özel adlı) eski klasörden yeni klasöre taşınır (geri alma
yolunda bu dosyalar hep `*.onceki`'de kalır, silinmez), günlük silinir, `*.onceki` temizlenir (taşınamayan dosyası
olan korunur ve söylenir).
6 ya da 7 hata verirse klasörler `*.onceki`'lerinden geri döner; geri alma da başarısız olursa rapor "veriler kısmen
değişmiş olabilir" der ve otomatik yedeğin yolunu verir. Başarısız ama geri alınmış denemenin otomatik yedeği
silinir (iyi yedekleri itmesin). **Kesilme:** program 5–8 arasında kapanırsa açılışta günlüğe bakılır: veritabanı
izi okunamazsa ileri mi geri mi bilinmez, hiçbir şeye dokunulmaz (günlük `.sorunlu`, rapor otomatik yedeğin yolunu
verir). İz günlüktekiyle aynıysa DB değişmiştir: iş ileriye tamamlanır (yan kopya duruyorsa yerine konur; hedefte eski içerik
duruyor ve `.onceki` yoksa, yani ad değişimi diske yazılmadan kesildiyse, değişim yeniden yapılır; 8. adım tekrarlanır;
eski kopyalar doğrulanmış otomatik yedekte durduğu için temizlenir, taşınamayan dosyası olan korunur); değilse geriye
alınır (yan kopya hâlâ duruyorsa hedef yedekten gelemez: hedef silinmez, "toparlanamadı" denir, otomatik yedek kalır). Otomatik yedeğe girmemiş `settings.json`'un (okunamadı ya da 16 MB'tan büyük) `.onceki`'si hiçbir yolda
silinmez.
Günlük yazılmadan kesilmişse veriye dokunulmamıştır. `X` yok ve `X.onceki` varsa geri adlandırılır; ikisi de
varsa dokunulmaz ve bir kez söylenir; sonraki geri yüklemenin yolunu tutan eski bir `*.onceki` silinmez, yanına
park edilir; `.sorunlu` dosyalarının üstüne yazılmaz. Sonuç `geri-yukleme-sonucu.json`'a yazılır; ana ekran
gösterir (`RestoreNotice`): başarılı sonuç bir kez gelir, başarısız ya da yarım kalmış sonuç kullanıcı "Tamam"
diyene kadar her açılışta gelir. Ekran güvenli modu geri yüklemede yalnızca sıkılaşır (şimdi açıksa açık kalır;
yedekteki ayar JSON nesnesi değilse yerine yalnızca `{"visualSafe":true}` yazılır).
Yeniden başlatma Tauri'nin `restart`'ı değildir (o ilk açılışın argümanlarını aynen geçirir: "Birlikte aç" ile açılan
programda aynı dosya yeniden çalar ve sürdürmeyi ezerdi): yeni kopya `launch::without_launch_files` argümanlarıyla
başlatılır, sonra olay döngüsü kapanır. Oturum kaydı (`oturum.json`) yedeğe girmez ve geri yüklemede değişmez; yeniden
açılış kaldığı yerden sürer; elle açılışta "Birlikte aç" dosyası yine kazanır.
Otomatik yedekler en çok 5 tane ve 2 GB tutulur: yalnızca `Lyraska-otomatik-yedek-*` adlılar budanır (kullanıcının
oraya koyduğu dosyalara dokunulmaz), az önce alınan hiç silinmez ve saat geride olsa da en yeni sayılır; yarıda kalmış
otomatik yedeğin `.tmp`'si sonraki otomatik yedekte silinir. Yazma hatası (disk dolu) yan kopya aşamasında ortaya çıktığı için
hiçbir veri değişmeden durur; ayrı bir boş disk denetimi yoktur. Yeniden başlatmada kapanış 10 sn'de bitmezse
süreç 3 sn sonra kapatılır (kullanıcıya "yedek açılışta uygulanacak" denir; kapanış adımları iki kez çalışsa da
zararsızdır, `commands::shutdown_states` testi); yeni kopya eski kopyanın kilidini 30 sn bekler ve bu sürede
kullanıcıya bir şey göstermez.

**Başka bilgisayar:** şarkı yolları değişmiş olabilir. Yedekten gelen yol varlık denetimine `playlist_file::on_disk` ile girer: ağ yolları (UNC, `\\?\UNC`, NT yolları `\??\UNC`, `\??\GLOBALROOT`; `playlist_file::is_network_path`) hiç sorulmaz (yerel uzun yollar `\\?\C:\…` de "yok" sayılır: kabul edildi; eşlenmiş ağ sürücüsü `Z:` yerel sayılır: kabul edildi); kütüphane kilidi dosya sistemi sorgusu sırasında tutulmaz. Her yolun yanında etiket özeti (sanatçı, ad, albüm, süre)
yedeklenir ve geri yüklerken `.m3u8` içe aktarmanın kuralları (`playlist_file::resolve`) bu bilgisayarın kütüphanesine
uygulanır. **Eşlenemeyen yol özgün haliyle listede kalır** (kaybolmaz) ve `eslesmeyenler.json`'a yazılır; kütüphane
her değiştiğinde (tarama sonrası, `library/service.rs`) yeniden denenir: eşleşince çalma listesi, dinleme geçmişi
ve şarkının sözü/kapağı (`sozler/`, `kapaklar/sarki-*`; adları yolun özetidir) yeni yola taşınır.
Açık: işaretlerin (`isaretler/`) başka bilgisayarda şarkıyla eşleşmesi ayrıca sınanmadı (dosya adı yola ve etikete bağlı).

**Güvenlik:** yedek dosyasına güvenilmez. Kap boyutları sınırlıdır (manifest 32 MB, en çok 100 000 girdi, girdi 256 MB,
toplam 2 GB); girdi adı üç sabit tek dosya ya da izinli dört klasörde düz dosya adıdır (`..`, `/`, `\`, `:`, Windows aygıt adları
(CON, NUL, COM1…), büyük/küçük harf çifti yok; baştaki nokta serbest), böylece klasör dışına yazamaz; açma bildirilen boyutla sınırlıdır (zip bombası yok); her girdi SHA-256 ile
doğrulanır; Lyraska'nın daha yeni sürümünün yedeği ("Lyraska'nın daha yeni bir sürümüyle alınmış…") reddedilir.
`unwrap`/panik yoktur.

## Sürüm numarası

Depodaki sürüm (`package.json`, `Cargo.toml`, `Cargo.lock`, `package-lock.json`) bir tabandır: `0.1.0`. Test sürümü
iş akışı derlemeden önce `scripts/surum-yaz.mjs` ile yama numarasını `git rev-list --count HEAD` ile değiştirir
(ör. `0.1.944`); dört dosya aynı değeri alır, sonuç commit edilmez. Aynı commit hep aynı sürümü, main'e eklenen
her commit daha büyüğünü verir (hesap ve testi `scripts/lib/version.mjs`). Biçim sayısal `X.Y.Z`, her alan
≤ 65535 (Windows sürüm alanları 16 bit; kurulum dosyasının adı `Lyraska_<sürüm>_x64-setup.exe`).

Programda sürüm tek yerden okunur: Rust tarafında `env!("CARGO_PKG_VERSION")` (Ayarlar → Program'daki
`AppInfo`, hata günlüğü başlığı `diagnostics.rs`, söz aramasının User-Agent'ı `lyrics_online.rs`, harita ve
işaret dosyalarının `app_version`'ı), arayüzde `package.json` (vite derleme anında gömer). İkisi de yazılmış
dosyalardan derlendiği için sürüm kendiliğinden yansır; `commands.rs` testi `surum_package_json_ile_ayni`
ikisinin eşit kaldığını denetler.

## Kurallar ve onları denetleyenler

Her kural ya bir testle ya da CI'daki bir adımla denetlenir. Elle hatırlanması gereken kural yoktur.

| Kural                                                                                                                                                                                                                                                                                                                                                              | Denetleyen                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ses çıkışında bellek ayırma yok                                                                                                                                                                                                                                                                                                                                    | `audio::render` testi `ses_yolu_bellek_ayirmaz` (EQ, bas, crossfeed, bit-perfect, albüm kipi ve kapsam değişimi Parça/Albüm/Akıllı, akıllı geçiş sınırı)                                                                                                                                                                                                                                                                    |
| Ses yüksekliği ölçümü EBU R128'e uyar                                                                                                                                                                                                                                                                                                                              | `audio::loudness` testleri (EBU Tech 3341 durumları 1–6, 15–23); kanal düzeni `analysis::spectrogram` testleri                                                                                                                                                                                                                                                                                                              |
| Eşitleme ve ekolayzer kapalıyken ses bit bit aynı                                                                                                                                                                                                                                                                                                                  | `audio::render` ve `audio::normalize` testleri                                                                                                                                                                                                                                                                                                                                                                              |
| Bit-perfect'te dosyadaki tamsayılar aygıta aynen gider                                                                                                                                                                                                                                                                                                             | `audio::player` testi `bit_perfect_zinciri_…`, `output` testleri                                                                                                                                                                                                                                                                                                                                                            |
| Ses yolu ≤ −140 dB bozulma + gürültü ekler                                                                                                                                                                                                                                                                                                                         | `audio::render` testi `ses_yolu_bozulma_ve_gurultu_eklemez`                                                                                                                                                                                                                                                                                                                                                                 |
| Bas düğmesi bası yükseltir, ortaya dokunmaz, tık yok                                                                                                                                                                                                                                                                                                               | `audio::bass` testleri                                                                                                                                                                                                                                                                                                                                                                                                      |
| Bas motorunun korumaya bildirdiği pay tepeleri karşılar                                                                                                                                                                                                                                                                                                            | `audio::bass` testi `yukseltme_payi_tepeleri_karsilar`                                                                                                                                                                                                                                                                                                                                                                      |
| Ölçülen bas tepeleri gerçek artışı karşılar, gereksiz kısmaz                                                                                                                                                                                                                                                                                                       | `audio::bass` testi `olculen_bas_tepeleri_…`                                                                                                                                                                                                                                                                                                                                                                                |
| Vuruş ilk anı güçlendirir; sürekli basa ve ortaya dokunmaz                                                                                                                                                                                                                                                                                                         | `audio::punch` testleri, `audio::bass` testi `vurus_…`                                                                                                                                                                                                                                                                                                                                                                      |
| Boşluksuz geçişte yeniden örneklenen dalga sınırda kopmaz                                                                                                                                                                                                                                                                                                          | `audio::player` testi `bosluksuz_geciste_yeniden_…`                                                                                                                                                                                                                                                                                                                                                                         |
| Geçiş kapalıyken (ve albüm sırasında, bit-perfect'te) akış boşluksuz çalmayla bit bit aynı                                                                                                                                                                                                                                                                         | `audio::player` testleri `gecis_kapaliyken_…`, `albumun_sirasiyla_…`, `bit_perfect_acikken_gecis_yapilmaz`                                                                                                                                                                                                                                                                                                                  |
| Geçiş eşit güçlü, tıksız; iki şarkı da kendi eşitleme kazancıyla duyulur                                                                                                                                                                                                                                                                                           | `audio::player` testleri `gecis_acikken_…`, `geciste_iki_sarki_da_…`; `audio::crossfade`, `audio::normalize`                                                                                                                                                                                                                                                                                                                |
| Geçiş ölçüm aracı bilinen vuruş farkını ±1 ms verir; zaman tabanı kaymasız (M2, sentetik çift)                                                                                                                                                                                                                                                                     | `audio::crossfade::bench` testi `sentetik_ciftte_m2_…`; `crossfade::measure`, `player::offline` testleri                                                                                                                                                                                                                                                                                                                    |
| Planlı geçiş (çıkış/giriş noktası, varispeed) vuruş farkını %95 ≤ 10 ms tutar; geçiş kapalı/albüm sırası/başka çiftin planında akış değişmez (P4b)                                                                                                                                                                                                                 | `audio::crossfade::bench` `planli_gecis_*`; `audio::player` `planli_gecis_*`, `oynatici_planli_gecisi_…`; `crossfade::planned`                                                                                                                                                                                                                                                                                              |
| Bas takası: planlı geçişte aynı anda tek bas (toplam ≤ en yüksek tek kaynak + 1 dB), tık yok, yükseklik ≤ 1 LU, süzgeç 0 dB'de girişe eşit (P5)                                                                                                                                                                                                                    | `audio::crossfade::bench` `bas_takasi_*`; `crossfade::bass_swap`; `crossfade::measure` `esazamanli_bas_*`; `audio::player` `planli_gecis_bas_takasi_*`                                                                                                                                                                                                                                                                      |
| Kısa süreli ses yüksekliği (EBU R128 "S") Tech 3341'e uyar                                                                                                                                                                                                                                                                                                         | `audio::loudness` testi `kisa_sureli_yukseklik_…`                                                                                                                                                                                                                                                                                                                                                                           |
| Görsel dalga biçimi duyulan anla biter, sarmada eski veri yok                                                                                                                                                                                                                                                                                                      | `audio::player` testleri `dalga_bicimi_…`, `audio::waveform` testleri                                                                                                                                                                                                                                                                                                                                                       |
| Şarkı sınırında yeni şarkı ilk karesinden kendi seviyesinde                                                                                                                                                                                                                                                                                                        | `audio::normalize` testi `sessizden_yuksege_…`                                                                                                                                                                                                                                                                                                                                                                              |
| Ekolayzer koruması kazançtan önce kalkmaz, ilk kare korumalı                                                                                                                                                                                                                                                                                                       | `audio::normalize` testi `esitleme_acilinca_…`                                                                                                                                                                                                                                                                                                                                                                              |
| Sahne denetiminin sahte çekirdeği arayüzün tipleriyle aynı                                                                                                                                                                                                                                                                                                         | `src/lib/sceneCheck.test.ts` (üretilen tipe bağlı)                                                                                                                                                                                                                                                                                                                                                                          |
| Bir panelin ya da sahnenin hatası pencereyi karartmaz                                                                                                                                                                                                                                                                                                              | `ErrorBoundary` testleri, bileşen testi "hata sınırları"                                                                                                                                                                                                                                                                                                                                                                    |
| Yeniden örneklemede Nyquist üstü ≥ 140 dB bastırılır                                                                                                                                                                                                                                                                                                               | `audio::resample` testleri                                                                                                                                                                                                                                                                                                                                                                                                  |
| Windows'a özel kod (WASAPI) temiz                                                                                                                                                                                                                                                                                                                                  | Clippy, `--target x86_64-pc-windows-gnu` (yerel) ve Windows CI                                                                                                                                                                                                                                                                                                                                                              |
| Gerçek ses aygıtıyla uçtan uca çalma                                                                                                                                                                                                                                                                                                                               | `examples/ses_denemesi` (CI makinesinde aygıt yok: "ATLANDI" + uyarı; gerçek deneme proje sahibinde)                                                                                                                                                                                                                                                                                                                        |
| Kütüphane kodunda `unwrap`/`expect`/`panic!` yok                                                                                                                                                                                                                                                                                                                   | Clippy (`Cargo.toml` `[lints.clippy]`), CI'da `-D warnings`                                                                                                                                                                                                                                                                                                                                                                 |
| `unsafe` yok (tek istisna: `output/wasapi.rs` MMCSS, `// GÜVENLİK:` gerekçeli)                                                                                                                                                                                                                                                                                     | `unsafe_code = "deny"`; istisna fonksiyon düzeyinde `#[allow]` ve belgeli                                                                                                                                                                                                                                                                                                                                                   |
| Rust ↔ arayüz veri tipleri aynı                                                                                                                                                                                                                                                                                                                                    | ts-rs ile üretilir; CI "Arayüz tipleri güncel mi" adımı                                                                                                                                                                                                                                                                                                                                                                     |
| Arayüzün çağırdığı komut ve argümanlar çekirdekte var                                                                                                                                                                                                                                                                                                              | `npm run check:commands` (CI)                                                                                                                                                                                                                                                                                                                                                                                               |
| Ağ kodu yalnızca `library/lyrics_online.rs`'te, yönlendirmesiz; istemci dışarı açılmaz                                                                                                                                                                                                                                                                             | `check:rules` (`scripts/lib/network.mjs`, bütün `src-tauri`), `deny.toml` `wrappers`, `lyrics_online` testleri                                                                                                                                                                                                                                                                                                              |
| Söz aramasını (`lyrics_online`) yalnızca kullanıcının düğmesinin komutu (`commands.rs`) çağırır                                                                                                                                                                                                                                                                    | `check:rules` (`scripts/lib/network.mjs`; testleri `network.test.mjs`)                                                                                                                                                                                                                                                                                                                                                      |
| Veritabanı yapısı değişince eski dosyalar güncellenir                                                                                                                                                                                                                                                                                                              | `storage.rs` testleri (göç, eski dosya, yeni sürüm dosyası)                                                                                                                                                                                                                                                                                                                                                                 |
| Her eski sürümün dosyası yeni kurulumla aynı şemaya ulaşır                                                                                                                                                                                                                                                                                                         | `storage.rs` testleri `her_eski_dosya_…`, `surum_0_0_19_…`                                                                                                                                                                                                                                                                                                                                                                  |
| Analiz önbelleği bozuksa kütüphane açılır, şarkılar kalır                                                                                                                                                                                                                                                                                                          | `storage.rs` `analiz_tablosu_…`, `kutuphane_tablosunda_…`                                                                                                                                                                                                                                                                                                                                                                   |
| Kütüphane açılamazsa ekranda uyarı çıkar (günlükte kalmaz)                                                                                                                                                                                                                                                                                                         | Bileşen testi "kütüphane açılamazsa …"                                                                                                                                                                                                                                                                                                                                                                                      |
| Kör testte iki bölüm örnek düzeyinde hizalı ve eşit yükseklikte                                                                                                                                                                                                                                                                                                    | `audio::abx` testi `hazirlik_hizalar_ve_ses_yuksekligini_esitler`                                                                                                                                                                                                                                                                                                                                                           |
| Kör testte A/B/X geçişi aynı konumda, tıksız; başa dönüş yumuşak                                                                                                                                                                                                                                                                                                   | `audio::abx` testleri `gecis_…`, `bolum_basa_donerken_…`                                                                                                                                                                                                                                                                                                                                                                    |
| Kör test farklı kayıtları karşılaştırmaz                                                                                                                                                                                                                                                                                                                           | `audio::abx` testi `farkli_kayitlar_reddedilir`                                                                                                                                                                                                                                                                                                                                                                             |
| Eşlenmiş süzgeç kararlı, en küçük fazlı, RBJ'den Q ≤ 8'de en çok 0,05 dB, tümünde 0,1 dB kötü; tasarımın işi (nokta sayısı) bütçede                                                                                                                                                                                                                                | `audio::biquad` testleri `eslenmis_…`, `tipik_ayarlarda_…`                                                                                                                                                                                                                                                                                                                                                                  |
| Kulaklık profili Equalizer APO'nun anlamlarıyla okunur                                                                                                                                                                                                                                                                                                             | `audio::peq` testleri `apo_…`                                                                                                                                                                                                                                                                                                                                                                                               |
| Parametrik EQ karşılaştırması filtresiz ve eşit yükseklikte                                                                                                                                                                                                                                                                                                        | `audio::peq` testleri `karsilastirma_…`, `ses_yuksekligi_telafisi_…`                                                                                                                                                                                                                                                                                                                                                        |
| Parametrik EQ Equalizer APO dosyasıyla gidip gelir                                                                                                                                                                                                                                                                                                                 | `audio::peq` testleri `parametrik_apo_ile_gidip_gelir`, `ary_kapali_ekolayzer_kaydedilip_geri_yuklenir` (kapalı ana anahtar, kapalı bant ve tasarım da)                                                                                                                                                                                                                                                                     |
| Parametrik EQ'nun yükseltmesi korumaya bildirilir, ses yolunda ikinci kez kısılmaz                                                                                                                                                                                                                                                                                 | `audio::peq` testi `bildirilen_yukseltme_…`                                                                                                                                                                                                                                                                                                                                                                                 |
| Crossfeed'de orta ses bit bit aynı, yan kanal hiçbir frekansta yükselmez                                                                                                                                                                                                                                                                                           | `audio::crossfeed` testleri                                                                                                                                                                                                                                                                                                                                                                                                 |
| Crossfeed ses yolunda; ortadaki ses bütün yoldan aynen, bit-perfect'te yok                                                                                                                                                                                                                                                                                         | `audio::render` testi `crossfeed_ses_yolunda_…`                                                                                                                                                                                                                                                                                                                                                                             |
| Sözler LRC'nin bütün biçimleriyle ve Türkçe kodlamalarla okunur; gömülü sözler                                                                                                                                                                                                                                                                                     | `audio::lyrics` testleri (`kodlamalar_…`, `gomulu_sozler_okunur`)                                                                                                                                                                                                                                                                                                                                                           |
| Sözlerin görünürlüğü sıçramaz; satır sıradakine boşluksuz geçer                                                                                                                                                                                                                                                                                                    | `src/lib/lyrics.test.ts`                                                                                                                                                                                                                                                                                                                                                                                                    |
| Parmak izi aynı kaydı tanır (kayıplı, kaymış, 22 kHz), başka şarkıyı ayırır                                                                                                                                                                                                                                                                                        | `analysis::fingerprint` testleri; gerçek kodlayıcılarla `gercek_kodlayicilarla_olcum` (elle, ffmpeg)                                                                                                                                                                                                                                                                                                                        |
| Şarkı haritası dosyası doğrulanır; kötü niyetli dosya reddedilir; alanlar sabit                                                                                                                                                                                                                                                                                    | `analysis::map_file` testleri `bozuk_ve_…`, `bicim_alanlari_sabit`                                                                                                                                                                                                                                                                                                                                                          |
| İçe aktarılan harita analizin önüne geçer, önbelleğe yazılmaz, kalıcı                                                                                                                                                                                                                                                                                              | `spectrogram` testi `ice_aktarilan_…`, `player` testi `sarki_haritasi_…`                                                                                                                                                                                                                                                                                                                                                    |
| Kör test bitince önceki şarkı kaldığı yerde geri gelir, ekranda görünür                                                                                                                                                                                                                                                                                            | `audio::player` testi `kor_test_sarkiyi_durdurur_…`, bileşen testi "kör test"                                                                                                                                                                                                                                                                                                                                               |
| Kör geçiş testinde iki çizim aynı yerde, yalnızca karışım farklı (akıllı: varispeed, bas takası; karşısı düz 5 sn ya da takassız); özdeş bölümler özdeş çalar, düzey farkı ölçülür; etiket çalınan çizimle tutarlı                                                                                                                                                 | `audio::crossfade_abx` testleri `iki_cizim_…`, `bas_takasi_…`, `esitleme_ozdes_…`, `duzey_farki_…`, `etiket_calinan_…`                                                                                                                                                                                                                                                                                                      |
| Kör geçiş testinin arayüze giden durumu ipucu taşımaz (alan listesi sabit); yanıt komutla kilit dışında yazılır, ikinci yanıt yok sayılır; çiftin önden denetimi hizalanamayanın nedenini verir, kayda yazmaz; aynı şarkı / önbelleksiz / analizsiz çift kurulmaz; ilerleme 20'ye kadar özeti saklar; arayüzde sekme, körlük, 20 çift kapısı, yanıt akışı, hatalar | `commands` testleri `kor_gecis_…` (`…hazirlik_surerken_kapatilirsa_…`, `…hazirlik_basarisizsa_…`, `…sonucu_test_surerken_gosterilmez` dahil); oynatıcıda `kor_gecis_hazirligi_surerken_sarki_…`, `…_abx_…`; `results` testi `gosterilen_ozet_esik_noktalarinda_donar`; `crossfade_abx` testleri `cift_denetimi_…`, `ayni_sarki_…`, `analiz_edilmemis_…`, `ilerleme_…`; `CrossfadeAbxPanel.test.tsx`, `crossfadeAbx.test.ts` |
| Kör geçiş testinde etiket tohumla belirlenimci ve dengeli; plansız çift ayrıca kaydedilir; dosya bozulunca ya da yazma yarıda kalınca veri kaybolmaz; eş zamanlı kayıtta kayıp yok; tekrar tek sayılır; tür başına özet, öteki türün ara sonucu sızmaz; plan uygulanmadıysa çizim reddedilir                                                                       | `audio::crossfade_abx` testleri ve `results` testleri; oynatıcıda `kor_gecis_testi_sarkiyi_durdurur_…`                                                                                                                                                                                                                                                                                                                      |
| Kör test kurulamazsa çalan şarkı kesilmez                                                                                                                                                                                                                                                                                                                          | `audio::player` testi `kor_test_kurulamazsa_calan_sarki_durmaz`                                                                                                                                                                                                                                                                                                                                                             |
| Analiz hesabı değişince eski sonuçlar kullanılmaz                                                                                                                                                                                                                                                                                                                  | `cache::VERSIONS` ve önbellek testleri                                                                                                                                                                                                                                                                                                                                                                                      |
| Ritim yenilenirken şarkı çözülmez, sonuç tam analizle aynı                                                                                                                                                                                                                                                                                                         | `analysis::spectrogram` testi `eskiyen_ritim_…`                                                                                                                                                                                                                                                                                                                                                                             |
| Tonsuz eski kayıtta yalnızca ton hesaplanır, geri kalanı aynı kalır                                                                                                                                                                                                                                                                                                | `analysis::background` testi `tonsuz_eski_kayitlarda_…`, spektrum testleri                                                                                                                                                                                                                                                                                                                                                  |
| Ton 24 tonun hepsinde, akort kaymasında ve davul gürültüsünde bulunur                                                                                                                                                                                                                                                                                              | `analysis::key` testleri (sentetik akor dizileri)                                                                                                                                                                                                                                                                                                                                                                           |
| Ton paketinin girişi madmom 0.16.1'inkiyle aynı (süzgeç takımı, kare yeri, numpy'den okunan değerler, sinüs ve akor)                                                                                                                                                                                                                                               | `analysis::key_features` testleri; GTZAN/GiantSteps ölçümü `docs/arastirma/ton-olcum/v2/PAKET-SONUC.md`                                                                                                                                                                                                                                                                                                                     |
| Ton paketi yalnızca bilinen dosyayla kurulur (yanlış özet, yarım, uzun, eksik dosya reddi; kurulu pakete dokunulmaz)                                                                                                                                                                                                                                               | `analysis::key_package` testleri, `analysis::key_net` testi `bilinmeyen_model_acilmaz`                                                                                                                                                                                                                                                                                                                                      |
| Ton paketi kurulunca yalnızca ton yeniden hesaplanır, kaldırılınca eski yol; paketsizken davranış aynı                                                                                                                                                                                                                                                             | `analysis::key_package` testleri `paket_kurulunca_…`, `paketle_ton_agdan_…`                                                                                                                                                                                                                                                                                                                                                 |
| Ton kapısı: paketliyken EDM ya da etiketsizde ağ, EDM dışında uzlaşı (ölçüm betikleriyle birebir); paketsizken etiket tonu değiştirmez; yalnızca paketli ton sürümü artar                                                                                                                                                                                          | `analysis::key` testleri `ton_kapisi_…`, `edm_tur_listesi_…`, `uzlasi_olcum_betigiyle_birebir`; `analysis::spectrogram` testleri `ton_kapisi_…`, `paket_yokken_…`; `analysis::cache` testi `ton_kapisi_…`                                                                                                                                                                                                                   |
| Davul paketinin girişi madmom'unkiyle, tepe seçicisi madmom'un `NotePeakPickingProcessor`'ıyla aynı; pencereli ağ tek seferdekiyle uyuşur                                                                                                                                                                                                                          | `analysis::drum_features`, `drum_peaks`, `drum_net` testleri; MDB/ENST ölçümü `docs/arastirma/davul-olcum/PAKET-SONUC.md`                                                                                                                                                                                                                                                                                                   |
| Davul paketi yalnızca bilinen dosyayla kurulur; hazırlama betikleri aynı özeti bekler ve hatada durur                                                                                                                                                                                                                                                              | `analysis::drum_package` testleri                                                                                                                                                                                                                                                                                                                                                                                           |
| Davul paketi kuruluyken yalnızca davul parçası hesaplanır, analiz kaydı değişmez; paket yokken hiç beklenmez                                                                                                                                                                                                                                                       | `analysis::background` testi `davul_paketi_kuruluyken_…`, `analysis::drums` testleri                                                                                                                                                                                                                                                                                                                                        |
| Yerel paketler (ton, davul) iş akışlarına, kurulum dosyasına ve depoya girmez                                                                                                                                                                                                                                                                                      | `npm run check:rules` (`scripts/lib/modelPackages.mjs`, testleri `modelPackages.test.mjs`)                                                                                                                                                                                                                                                                                                                                  |
| Güveni düşük ton hiçbir yerde gösterilmez (kütüphane, bilgi kartı)                                                                                                                                                                                                                                                                                                 | `analysis::key` testleri, `library::db` testi `bpm_ve_ton_…`                                                                                                                                                                                                                                                                                                                                                                |
| Eski tek sürümlü kayıtlar göçte yeniden analiz ettirmez                                                                                                                                                                                                                                                                                                            | `storage.rs` testi `eski_analiz_kayitlari_…` (göç 5)                                                                                                                                                                                                                                                                                                                                                                        |
| Güveni düşük drop hiçbir yerde drop sayılmaz (tek eşik)                                                                                                                                                                                                                                                                                                            | `analysis::structure`, `director` testleri, bileşen testleri                                                                                                                                                                                                                                                                                                                                                                |
| Aksak ölçüde vuruşlar grup başları, ölçü başları doğru (9/8, 7/8, 5/8)                                                                                                                                                                                                                                                                                             | `analysis::meter` testleri, `analysis::structure` testi `aksak_…`                                                                                                                                                                                                                                                                                                                                                           |
| Tempo oktavı: drum and bass 170'ler, yarım tempolu trap 140, hip-hop/pop ve balad kendi temposunda                                                                                                                                                                                                                                                                 | `analysis::tempo` testleri; türlere göre ölçüm `examples/tempo_olcum.rs` (elle)                                                                                                                                                                                                                                                                                                                                             |
| Düzenli ölçüler aksak sayılmaz                                                                                                                                                                                                                                                                                                                                     | `analysis::meter` testi `duzenli_olculer_aksak_sayilmaz`                                                                                                                                                                                                                                                                                                                                                                    |
| Ölçü belirsizse ölçü başı vurgulanmaz (yönetmen, otoyol, bilgi kartı)                                                                                                                                                                                                                                                                                              | `structure` testi `olcu_basi_tutarsiz_…`, `director`, highway, bileşen testi                                                                                                                                                                                                                                                                                                                                                |
| Güvenli modda hiçbir sahne saniyede 1'den fazla parlamaz, nabız ≤ 1/sn                                                                                                                                                                                                                                                                                             | Sahne testleri (`sky`, `highway`, `stageLight`, `vu`, `director`) + `npm run check:scenes` (CI)                                                                                                                                                                                                                                                                                                                             |
| Varsayılan modda sınır yok: her vuruş nabız, parlaklık hız sınırsız, fren kareyi olduğu gibi geçirir                                                                                                                                                                                                                                                               | `director`, `sky`, `highway`, `stageLight` testleri; MilkDrop ve "Kendi resmin" bileşen testleri; `check:scenes`                                                                                                                                                                                                                                                                                                            |
| Parlama sınırı (güvenli mod) her renk temasında ve her gök manzarasında                                                                                                                                                                                                                                                                                            | `npm run check:scenes` (temaya göre renklenen sahneler, CI)                                                                                                                                                                                                                                                                                                                                                                 |
| Parlaklık freni (güvenli mod): hücre ortalaması bir karede ≤ r·dt, saniyede ≤ 1                                                                                                                                                                                                                                                                                    | `flashGuardMath` testleri + `check:scenes` zamana bağlı ölçüm (frenli ve frensiz desen, CI)                                                                                                                                                                                                                                                                                                                                 |
| Parlaklık freni (güvenli mod): ince desen (şerit, dama) blokta saniyede ≤ 1,04 kez tersine döner                                                                                                                                                                                                                                                                   | `flashGuardMath` testleri + `check:scenes` ince desen ölçümü (frenli ve frensiz, CI)                                                                                                                                                                                                                                                                                                                                        |
| Parlayan denetim deseni programa girmez                                                                                                                                                                                                                                                                                                                            | `sceneCheck` testi "programa girmez"                                                                                                                                                                                                                                                                                                                                                                                        |
| MilkDrop güvenli modda saniyede ≤ 1 parlar (preset ne olursa olsun); varsayılan modda frensiz geçer                                                                                                                                                                                                                                                                | `check:scenes` gerçek sahnede kare kare (frenli ve frensiz deneme preseti, CI); bileşen testleri                                                                                                                                                                                                                                                                                                                            |
| MilkDrop denklemleri yalnızca WebAssembly'ye derlenir, CSP'de `'unsafe-eval'` yok                                                                                                                                                                                                                                                                                  | Bileşen testi (`onlyUseWASM`), `check:scenes` (programın CSP'siyle, eval engelli)                                                                                                                                                                                                                                                                                                                                           |
| `.milk` her bölümüyle çevrilir; bozuk dosya panik yaptırmaz; sınırlar                                                                                                                                                                                                                                                                                              | `milkdrop::parse` ve `milkdrop` testleri; sahne denetimindeki JSON ayrıştırıcının çıktısıyla aynı                                                                                                                                                                                                                                                                                                                           |
| Yalnızca seçilen klasördeki `.milk` dosyaları açılır (bağlantı yok, ≤ 1 alt düzey)                                                                                                                                                                                                                                                                                 | `milkdrop` testleri `yalnizca_secilen_…`, `baglanti_ve_derin_dosyalar_acilmaz`, Windows yolu testi                                                                                                                                                                                                                                                                                                                          |
| MilkDrop denklemleri programı donduramaz (döngü kırpılır, iç içe/piksel başı yok)                                                                                                                                                                                                                                                                                  | `milkdrop::eel` ve `parse` testleri; `check:scenes` döngü denemesi (gerçek tarayıcı)                                                                                                                                                                                                                                                                                                                                        |
| Gölgelendirici çevirici programı çökertemez/donduramaz (yakıt, bellek, boyut)                                                                                                                                                                                                                                                                                      | `milkdrop::shader` testleri (sonsuz makro, derin ifade, büyük ve bozuk girdi)                                                                                                                                                                                                                                                                                                                                               |
| Çevrilen gölgelendirici ekran kartını donduramaz (sabit, kısa döngüler; while yok)                                                                                                                                                                                                                                                                                 | `milkdrop::shader_loops` testleri, `shader` testi `sinirsiz_ya_da_cok_uzun_dongu_reddedilir`                                                                                                                                                                                                                                                                                                                                |
| Çevrilen gölgelendirici gerçek tarayıcıda derlenir ve güvenli modda frenden geçer                                                                                                                                                                                                                                                                                  | `check:scenes` gölgelendirici denemesi (`data-shaders="ok"`, frenli ve frensiz parlama, CI)                                                                                                                                                                                                                                                                                                                                 |
| `hlslparser.wasm` depodaki kaynağın ta kendisi                                                                                                                                                                                                                                                                                                                     | CI "HLSL çevirici": wasi-sdk 30.0 ile yeniden derleyip baytı baytına karşılaştırır                                                                                                                                                                                                                                                                                                                                          |
| Çalarken program kapanan görsel bir daha kendiliğinden seçilmez                                                                                                                                                                                                                                                                                                    | `src/lib/milkdrop.test.ts`, bileşen testleri (işaret, atlananlar, pagehide)                                                                                                                                                                                                                                                                                                                                                 |
| Açıldıktan sonraki 10 sn içinde ekran kartını sıfırlatan görsel kalıcı atlanır                                                                                                                                                                                                                                                                                     | `src/lib/milkdrop.test.ts` (`blameContextLoss`), bileşen testleri (bağlam kaybı, iç tuval)                                                                                                                                                                                                                                                                                                                                  |
| MilkDrop geçişleri 15 sn'den sık değil, bölüm başında (erken geleni ertelenir)                                                                                                                                                                                                                                                                                     | `src/lib/milkdrop.test.ts`                                                                                                                                                                                                                                                                                                                                                                                                  |
| Yasaklı lisans yok                                                                                                                                                                                                                                                                                                                                                 | `npm run check:licenses`, `cargo deny` (CI)                                                                                                                                                                                                                                                                                                                                                                                 |
| Üçüncü taraf lisans bildirimleri pakette ve güncel                                                                                                                                                                                                                                                                                                                 | `npm run check:notices` (CI; `npm run notices` üretir)                                                                                                                                                                                                                                                                                                                                                                      |
| Depoda ses dosyası yok                                                                                                                                                                                                                                                                                                                                             | `npm run check:audio` (CI)                                                                                                                                                                                                                                                                                                                                                                                                  |
| Biçim ve lint temiz, tür hatası yok                                                                                                                                                                                                                                                                                                                                | Prettier, ESLint, `tsc`, `cargo fmt`, Clippy (CI)                                                                                                                                                                                                                                                                                                                                                                           |
| Çalarken paneller her karede yeniden çizilmez                                                                                                                                                                                                                                                                                                                      | Bileşen testi "çizim yükü" (kütüphane panelinin çizim sayısı)                                                                                                                                                                                                                                                                                                                                                               |
| Durum sorguları birikmez (yanıt gelmeden yenisi gitmez)                                                                                                                                                                                                                                                                                                            | `src/hooks/usePlayer.test.ts`, kör test paneli testleri                                                                                                                                                                                                                                                                                                                                                                     |
| İşaretler ses aygıtının gecikmesi düşülerek kaydedilir                                                                                                                                                                                                                                                                                                             | `src/hooks/useMarker.test.ts`                                                                                                                                                                                                                                                                                                                                                                                               |
| Sahne saatleri saatlerce çalınca sıçramaz (katlanır)                                                                                                                                                                                                                                                                                                               | `src/lib/sceneClock.test.ts`, sky ve highway testleri                                                                                                                                                                                                                                                                                                                                                                       |
| "Önceki" ve açılırken yapılan seçim çalma sırasını bozmaz                                                                                                                                                                                                                                                                                                          | `src/hooks/usePlayback.test.ts`                                                                                                                                                                                                                                                                                                                                                                                             |
| Etiket okuma kuralı değişince eski kayıtlar yeniden okunur                                                                                                                                                                                                                                                                                                         | `library::db` `TAGS_VERSION`, göç 4 ve tarama testleri                                                                                                                                                                                                                                                                                                                                                                      |
| Izgara uydurması 60 sn'de ≤ 2 ms kayar; değişken tempoda ve aksakta "DJ'e hazır" kapalı; artık doğru; ritim sürümü artınca şarkı çözülmez                                                                                                                                                                                                                          | `analysis::grid_fit` testleri, `analysis::cache` testi `ritim_surumu_bir_geriden_…`, `analysis::spectrogram` testi `ritim_izgara_uydurmasini_…`                                                                                                                                                                                                                                                                             |
| Tını vektörü: bilinen spektrumlarda beklenen değer; kazanç, uzunluk ve sessiz karelerden bağımsız; sessiz/kısa şarkıda yok                                                                                                                                                                                                                                         | `analysis::timbre` testleri; GTZAN karnesi `examples/tini_olcum.rs` (elle, bulutta)                                                                                                                                                                                                                                                                                                                                         |
| Dinleme günlüğü: bitiş nedeni ve duyulan süre doğru; sarma, duraklatma, kör test dinlemeyi bölmez                                                                                                                                                                                                                                                                  | `audio::player` testleri `listening_tests` (sanal çıkış) ve `listening` saf testleri                                                                                                                                                                                                                                                                                                                                        |
| Dinleme günlüğü boşluksuz ve çekirdeğin arayüzsüz geçişinde de yazılır; kilit altında DB işi yok                                                                                                                                                                                                                                                                   | `audio::player` testleri `bosluksuz_gecis_iki_…`, `cekirdegin_kendiliginden_…`; yazıcı iş parçacığı                                                                                                                                                                                                                                                                                                                         |
| Otomatik DJ'in koyduğu şarkı `AutoDj`, sete elle eklenen ve tıklanan değil (boşluksuz, planlı, çekirdeğin açışı); bilinmeyen kod sayılır, yedekte korunur                                                                                                                                                                                                          | `listening_tests` `otomatik_dj_…`, `cekirdegin_kendiliginden_actigi_dj_…`; `listening` `planli_geciste_…`, `bilinmeyen_…`; `backup` `bilinmeyen_baslangic_…`; `queue.test.ts`, `usePlayback.listening.test.ts`                                                                                                                                                                                                              |
| Tür ve yıl etiketten okunur (numara, çok türlü değer, TDAT yıl değil, özgün yıl önce); eski kayıtlar bir kez yeniden okunur                                                                                                                                                                                                                                        | `tag_meta` testleri; `tests/formats.rs` `tur_ve_yil_…`; `library::scan` `tur_ve_yil_taramada_…`; `storage` `tur_ve_yil_sutunlari_…`                                                                                                                                                                                                                                                                                         |
| Özellik kartı: eksik analiz kartı düşürmez, eskimiş parça o alanı boşaltır, dinleme birleşir; 656 şarkıda < 100 ms                                                                                                                                                                                                                                                 | `library::feature_card` testleri (`altiyuz_elli_alti_sarkida_…` süreyi ölçer)                                                                                                                                                                                                                                                                                                                                               |
| Dinleme günlüğü yılda < 1 MB, yalnızca yerel, tek komutla silinir, kütüphaneye dokunmaz                                                                                                                                                                                                                                                                            | `library::listening` `yilda_en_cok_bir_megabayt`, `sifirlama_…`; `storage` `dinleme_gunlugu_…`; `ListeningSettings`                                                                                                                                                                                                                                                                                                         |
| Sessiz seçici ön denetimi (S7 hafif): kartla verilen çift kararı planlayıcının `alignment_block`'uyla birebir aynı; GTZAN satırlarından kurulan kütüphanelerde güvenli geçiş oranı bugünkü seçiciye göre ≥ 10 puan düşer (%61 → %0, %78 → %0,7), korelasyon ≥ 0,8                                                                                                  | `library::selector::gtzan_tests`, `audio::transition_plan::tests::cift_karari_planla_ayni` (`docs/dj/S7-ON-DENETIM.md`)                                                                                                                                                                                                                                                                                                     |
| Sessiz seçici: seçilen setin enerjisi hedef eğriye ilintili (≥ 0,8), 5 ardışık şarkıda aynı sanatçı yok, aynı şarkı iki kez yok, zor çift ≤ %10, aynı tohum aynı sonuç, kilitler yerinde, her adımın Türkçe gerekçesi var, tını terimi yokken `timbre` boş                                                                                                         | `library::selector::tests` (sentetik 300 ve 40 000 şarkılık kütüphane; `kirk_bin_sarkida_…` ve `alti_yuz_elli_alti_…` süreyi iş sayısıyla denetler)                                                                                                                                                                                                                                                                         |
| Otomatik DJ katmanı: istek sınırları (şarkı ≤ 200 süreyle istekte de, tavana çarpan süre notta söylenir ve set değiştirilebilir kalır; süre ≤ 600 dk, keşif 0..1), aynı tohum aynı set, kilit korunur, kilitli adım değişmez, boş/analizsiz kütüphane Türkçe hata                                                                                                  | `library/auto_dj/tests.rs`, `AutoDjPanel.test.tsx`, `components.test.tsx`                                                                                                                                                                                                                                                                                                                                                   |
| Otomatik DJ paneli: olağan durum günlüğe hata yazılmaz; eğri önizlemesi çekirdeğin tablosuna bağlı (`DjCurveTargets.json`); "Seti çal" çekirdeğin aldığı sıradakini korur                                                                                                                                                                                          | `auto_dj/tests.rs`, `autoDj.test.ts`, `usePlayback.test.ts`                                                                                                                                                                                                                                                                                                                                                                 |
| Boşluksuz geçilemeyen şarkı sonunda sıradakini çekirdek arayüzsüz açar; çift/döngü yok                                                                                                                                                                                                                                                                             | `audio::player` testleri `bosluksuz_olmayan_gecis_…`, `siradaki_yoksa_ya_da_…`, `bosluksuz_gecisle_zaten_…`; `usePlayback` "zamanlayıcıları yavaşlamış pencere"                                                                                                                                                                                                                                                             |
| CI iş akışları gevşetilmez: hatayı yutan kalıp, süzülen test, silinen iş/komut, fork/PR'a açık yayın kapısı yok                                                                                                                                                                                                                                                    | `check:rules` (`scripts/lib/workflows.mjs`; testleri `workflows.test.mjs`)                                                                                                                                                                                                                                                                                                                                                  |

## Nasıl eklenir?

**Yeni bir Tauri komutu**

1. İşi ilgili modülde yazıp test edin (`commands.rs` ince kalır).
2. `commands.rs`'e `#[tauri::command]` fonksiyonunu, `lib.rs`'teki `generate_handler!` listesine adını ekleyin.
3. Dönen ya da alınan yeni bir yapı varsa: `#[serde(rename_all = "camelCase")]` ve
   `#[cfg_attr(test, derive(ts_rs::TS), ts(export))]` ekleyin; `cd src-tauri && cargo test` TypeScript
   karşılığını `src/lib/bindings/` altına üretir.
4. `src/lib/backend.ts`'e çağıran fonksiyonu ekleyin, yeni tipi oradan dışa verin.
5. `npm run check:commands` adların ve argümanların eşleştiğini doğrular.

**Veritabanında yeni sütun ya da tablo**

- `storage.rs`'teki `MIGRATIONS` listesinin **sonuna** yeni adım ekleyin (`ALTER TABLE …`). Eski adımları
  değiştirmeyin. Veri dönüştüren bir adımsa (ör. göç 5) onun testini yazın.
- `her_eski_dosya_…` testi, Lyraska'nın bugüne kadar bıraktığı her tür dosyanın (0.0.5'ten bu yana) yeni adımla
  birlikte yeni kurulumla aynı şemaya ulaştığını ve hiçbirinde analizlerin silinmediğini kendiliğinden denetler.
- 1. adım baştan sona `IF NOT EXISTS` kalmalıdır: sürümü 1 olan eski dosyalarda yeniden uygulanır.
- Analiz önbelleği yeniden hesaplanabilir: bir adım önbellek tablosunda takılırsa önbellek boşaltılıp yeniden
  kurulur; klasörlere ve şarkılara hiçbir koşulda dokunulmaz.

**Yeni bir sahne**

- Hareket ve parlaklığı Görsel Yönetmen'in notundan türetin; Epilepsi güvenli modunda parlaklığı yalnızca nabız
  olaylarına ve hız sınırlı değerlere bağlayın (varsayılan modda sınır yok); güvenli mod için kendi parlama testini
  yazın; `scripts/check-scenes.mjs`'e ekleyin.
  Renkleri bölüm temasından geliyorsa `themed: true` verin (parlama her temada ölçülür).
- Sahnenin yeni bir biçimi (gece göğündeki manzaralar gibi) varsa `looks` listesine ekleyin; denetim her
  biçimi derleyip çizer ve parlama sınırını (güvenli modda) ölçer.

**Analizde yeni bir hesap**

- Hesap hangi parçayı değiştiriyorsa `analysis::cache::VERSIONS`'ta **yalnızca onun** sürümünü artırın:
  - `rhythm`: vuruş, ölçü, bölüm, drop, enerji (şarkı haritası). Saklanan karelerden yeniden hesaplanır, şarkı
    çözülmez (4 dakikalık şarkıda ~50 ms). Yeni bir şarkı haritası alanı da buraya girer.
  - `loudness`, `bass`: şarkı bir kez çözülür, FFT yapılmaz; yalnızca o ölçüm yapılır.
  - `key`: ton (kroma ve tahmin). Şarkı bir kez çözülür, yalnızca uzun pencereli kroma FFT'si yapılır; bant
    kareleri ve ritim yeniden hesaplanmaz.
  - `key_net`: ton paketinin ağı ya da girişi. Paketli ton `KEY_NET_BASE + key_net` sürümüyle saklanır; beklenen
    sürüm paketin varlığına göre seçilir (`AnalysisCache::expected_key_version`), paket kurulup kaldırılınca yalnızca
    ton parçası yeniden hesaplanır. Kütüphane listesi ve özellik kartı iki yolun güncel tonunu da gösterir
    (`cache::shown_key_condition`), "analizi tam" sayımı yalnızca beklenen sürümü.
  - `drums`: davul paketinin ağı, girişi, pencerelemesi ya da tepe seçicisi. Ayrı tablodadır (`drum_hits`); yalnızca
    paket kuruluyken ve yalnızca bu parça yeniden hesaplanır (şarkı çözülür, ağ çalışır).
  - `spectrum`: yalnızca karelerin kendisi (bantlar, kanal seviyeleri, başlangıç gücü) değişirse. Bütün kütüphane
    baştan analiz edilir; çok büyük kütüphanelerde saatler sürer, kaçınılmalıdır.
- Sonuç yeni bir alansa önbellek kaydına ekleyin (gerekirse göç adımı).
