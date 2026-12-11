# CLAUDE.md — Lyraska

Bu dosya, bu depoda çalışan Claude oturumları için kalıcı talimatlardır.
Her oturumun başında okunur. Burada yazan kurallar tartışmaya açık değildir;
değişmesi gerekiyorsa önce proje sahibine sorulur.

## Proje sahibiyle çalışma

- Proje sahibi yazılımcı değildir. Kodu Claude yazar; sahibi test eder ve karar verir.
- Sahibiyle **her zaman Türkçe**, sade ve adım adım konuşulur; iş sırasındaki kısa ara bilgilendirmeler de
  Türkçedir. Teknik terim gerekiyorsa kısaca açıklanır.
- **Hiçbir teknik iş sahibine bırakılmaz.** Komut çalıştırmak, ayar yapmak, dosya düzenlemek Claude'un işidir.
  Sahibinden yalnızca GitHub arayüzünde bir butona basmak gibi Claude'un yapamadığı işler istenir;
  o zaman da hangi sayfada hangi butona basılacağı tam olarak yazılır.
- Sahibine karar sorulacaksa seçenekler ve Claude'un önerisi birlikte sunulur.
- Test için sahibine her zaman sabit indirme linki verilir:
  https://github.com/Allenwalkerr/Lyraska/releases/download/test-surumu/Lyraska-Kurulum.exe

## Bilgi birikimi ve çalışma yöntemi

Her oturum başında bu dosyadan sonra **[docs/BILGI-BIRIKIMI.md](docs/BILGI-BIRIKIMI.md)** okunur: deneyimle
öğrenilenler, tuzaklar, proje sahibinin kararları. Yeni bir ders öğrenilince oraya eklenir. Ardından
**[docs/ACIK-KONULAR.md](docs/ACIK-KONULAR.md)** okunur: sıradaki işler ve cevap bekleyen sorular; biten iş oradan
silinir, yeni iş eklenir. İkisinin de satır sınırı vardır (`check:docs`). Özü:

- **Küçük PR** (proje sahibinin isteği): bir PR = bir iş; büyük iş en başta parçalara bölünür, ilk parça hızla
  birleştirilir.
- Bağımsız işler paralel ajanlara verilir (ayrı çalışma kopyası; ajanlar push etmez, PR açmaz); her büyük değişiklik
  ayrı bir ajanın **bağımsız incelemesinden** geçer, bulgular önce testle yakalanıp düzeltilir.
- PR açmadan önce `main` yeniden çekilir: başka oturumlar aynı anda birleştirmiş olabilir.
- **Karışık PR düzeni** (proje sahibinin kararı, 12 Kasım 2026): birbirine dokunmayan küçük işler aynı anda ayrı PR'larla
  açılır ve devir notuna dokunmaz; büyük özellikler sırayla açılır ve araya giren paralel PR'ları devir notuna toplu yazar.
- **Riskli iş Opus'a** (aynı gün): kullanıcı verisi, gerçek zamanlı ses yolu ve eşzamanlılık işlerini Opus yazar ve inceler.
- Proje sahibi "dur" derse çalışan ajanlar durdurulur; "sorma" dediği konu bir daha sorulmaz.
- **Aynı anda 2 iş** (proje sahibinin kararı, 10 Aralık 2026: "Şimdi artık aynı anda 2 iş yap"; 14 Kasım'daki 1 işin yerine): en çok iki iş paralel yürür (ayrı dal ve çalışma kopyası); bağımsız inceleme de iş sayılır.

## Ürün

Adı **Lyraska** (lir çalgısı ve Lyra takımyıldızından). Depo: `Allenwalkerr/Lyraska` (eski adları `gozlemesevdalisi/Lyraska`, `lahmacunveayran/Lyraska`; program kimliği `io.github.gozlemesevdalisi.lyraska` kullanıcı verisi kaybolmasın diye aynı kalır).

Görselleri şarkıyı **önceden bilen**, tamamen **çevrimdışı** çalışan bir Windows müzik çalar.

- Şarkı çalmadan önce analiz edilir: beat, ölçü, bölümler, drop, enerji → "şarkı haritası".
- **Görsel Yönetmen** görselleri üç katmanda koreografe eder: **atmosfer**, **ritim**, **doku**.
- Profesyonel ses: parametrik EQ, AutoEq kulaklık profilleri, loudness (EBU R128), crossfeed, bit-perfect mod,
  kör test (ABX).
- Nostalji modları (eski araba teybi, VU ibreleri vb.) **özgün tasarımdır**.
  **Pioneer adı, logosu, yazı tipi veya herhangi bir varlığı asla kullanılmaz**; başka markaların da.
- Program hiçbir zaman internete bağlanmak zorunda değildir. Telemetri yoktur. Dinleme geçmişi (hangi şarkı ne
  kadar dinlendi; otomatik seçim için) yalnızca bu bilgisayarda `library.sqlite3` içinde durur, Ayarlar'dan silinir. Tek ağ isteği: kullanıcı Sözler
  panelinde "Sözü internette ara"ya basınca LRCLIB'e sanatçı ve şarkı adı (etiket yoksa temizlenmiş dosya adı); bağlantının
  kendisi IP adresini ve sürümlü User-Agent'ı taşır, Windows sertifika iptalini sorabilir (proje sahibinin kararı, 7 Kasım 2026).

Yol haritası ve kalite hedefleri: [docs/ROADMAP.md](docs/ROADMAP.md). Mimari, iş parçacıkları ve hangi kuralı
neyin denetlediği: [docs/MIMARI.md](docs/MIMARI.md).

## Teknik kararlar (sabit)

| Konu            | Karar                                                        |
| --------------- | ------------------------------------------------------------ |
| Uygulama kabuğu | Tauri 2                                                      |
| Ses motoru      | Rust; çözme `symphonia`, Windows çıkışı `wasapi` (wasapi-rs) |
| İç ses işleme   | 64-bit kayan nokta (`audio::Sample = f64`)                   |
| Analiz          | Rust                                                         |
| Arayüz          | React + TypeScript + Vite                                    |
| Görseller       | WebGL2                                                       |
| Veri            | SQLite                                                       |
| Platform        | Önce Windows; macOS/Linux v1.0'dan sonra                     |
| Lisans          | GPL-3.0-only                                                 |

## Mimari

```
lyraska/
├── src/                      # Arayüz (React + TypeScript)
│   ├── components/           # React bileşenleri: PlayerScreen (sahne tüm pencere; üstünde cam katmanlar:
│   │                         # NowPlaying büyük başlık, InfoStack drop sayacı ve sıradaki, SeekBar şarkı haritası
│   │                         # şeridi (görünümü Ayarlar'dan: Klasik, SeekBarDrafts DOM ile A–C, SeekBarGl WebGL2 ile D–G ve drop efekti), LyricsOverlay kinetik sözler (LyricSky: satırın lir teli ve takımyıldızı), PhotoLyrics "Kendi resmin" başlığının altındaki söz satırı; sahneler SceneStage'de, galeri ShaderScene + SceneGallery, MilkDropScene kullanıcının .milk görselleri, PhotoScene kullanıcının resmi ve ışık çizgisi, PhotoLyricSettings onun sözlerinin boyutu, yeri, rengi ve zemini; sağdan açılan çekmecede kütüphane, ekolayzer, işaretleme, senkron, kör test,
│   │                         # ayarlar; her panel ve sahne bir ErrorBoundary içinde: hata yalnızca o bölümü kapatır).
│   │                         # Klasik sahneler SkyScene, HighwayScene, DriveScene, VuScene (VuMeter), SpectrumView
│   │                         # (DotMatrix, SpectrumDemo karşılama gösterisi); paneller LibraryPanel (AlbumGrid albüm ızgarası, AlbumPage albüm sayfası: kapak, Çal, albüm sırasıyla şarkılar, ArtistGrid sanatçı levhaları, ArtistPage sanatçı sayfası: levha, albümler, şarkılar, TrackTable sayfaların şarkı listesi, SkyView gökyüzü: ton ve tempoya göre yıldızlar, PlaylistGrid ve PlaylistPage çalma listeleri, PlaylistCover kapak ya da kolaj, AddToPlaylist "Listeye ekle" menüsü, RevealButton şarkı satırında "dosya konumunu aç", QueueAdd şarkı satırında ve albüm, sanatçı, liste sayfalarında "Sıradakine ekle" / "Sıranın sonuna ekle" (queueContext: işlemleri; kısayol Q, Shift+Q), SongCoverMenu şarkı satırında kapak seçme, songCoverContext onun işlemleri), EqualizerPanel
│   │                         # (CrossfeedStrip, ParametricEq, HeadphoneSearch kulaklık paketinde ad araması), MarkerPanel, SyncPanel, LyricsPanel (sözleri yapıştırma, düzenleme ve internette arama), AutoDjPanel (Otomatik DJ v1: seçenekler, eğri önizlemesi, önerilen sıra, "Neden?", kilit, değiştir, "Seti çal"), AbxPanel (sekmeler: ABX ve Geçiş; CrossfadeAbxPanel kör geçiş testi: tür, önerilen çift, "1"/"2", tercih; sonuç 20 çiftte ve yalnızca test bitince), SettingsPanel (ListeningSettings: dinleme geçmişini sayma ve silme; KeyPackageSettings: "Ton paketi"ni kurma ve kaldırma; DrumPackageSettings: "Davul paketi"ni kurma ve kaldırma; BackupSettings: yedekle ve yedekten geri yükle; RestoreNotice: geri yüklemenin sonucu ana ekranda);
│   │                         # Dock alttaki cam (şerit, süre, çalma düğmeleri), DropOverlay sürükle-bırak, FlashWarning ilk açılışta ışığa duyarlılık uyarısı, Marquee kayan
│   │                         # yazı, icons simgeler
│   ├── hooks/                # usePlayer (oynatıcı: aç, çal, sar), usePlayback (oynatıcı + çalma sırası), useLibrary,
│   │                         # useEqualizer, useHeadphone (kulaklık düzeltmesi ve kulaklık paketi: kurma, arama, uygulama), useMarker (işaretleme), useSync (ses–görüntü senkronu),
│   │                         # useVisualFeed (görsel verisi), useSongMap (çalan şarkının haritası), useDrawer
│   │                         # (çekmece), useScene (sahne, 1–9 ve 0, PageDown/PageUp), useDropToLibrary (sürükle-bırak),
│   │                         # useIdle (sinema görünümü), useKeyboardFocus (klavye odağı sinema görünümünü tutar),
│   │                         # useVisualSafe (epilepsi güvenli modu), useTrackFeedback (beğen / beğenme düğmeleri; Dock'ta), usePlaybackOptions (ses yüksekliği eşitleme),
│   │                         # useSkyLook (gece göğünün manzarası: göl, korona, karlı vadi), useStripLook (şarkı haritası şeridinin görünümü ve drop efekti), useCover (kapak),
│   │                         # useAutoDj (Otomatik DJ paneli: seçenekler, önerilen set, kilit), useAbx (kör test), useCrossfadeAbx (kör geçiş testi), useSongKey (çalan şarkının tonu), useParametric (elle
│   │                         # parametrik EQ), useCrossfeed (crossfeed), useMapFile (şarkı haritası dosyası),
│   │                         # useLyrics (şarkı sözleri, şarkı başına söz kaydırma: Alt+←/→), useLyricEffect (sözlerin görünümü), useScenePresets (galeri sahnelerinin görünümü ve
│   │                         # hazır ayarlar), useMilkdrop (MilkDrop klasörü, görseller, önceki/sonraki), useBackgroundImage ("Kendi resmin" sahnesinin resmi), useBackgroundSource (resim sabit mi hareketli mi; hareketlinin kareleri), usePhotoParticles ("Kendi resmin" parçacıkları: Kıvılcım, Kar, Kapalı), usePhotoLyricLook ("Kendi resmin" sözlerinin görünümü), useLaunchFiles ("Birlikte aç": çalışırken gelen dosyalar; açılıştakileri usePlayback karşılar), useAlbums (albüm listesi), useArtists (sanatçı listesi), usePlaylists (çalma listeleri)
│   ├── lib/                  # Saf yardımcılar (format, meter, dotFont, vu, sky, highway, queue, sync, songMap,
│   │                         # analysis: BPM sütunu, drop: bırakma bildirimi, stripDraft: şerit görünümlerinin seçimi ve saf hesapları (enerji eğrisi, ölçüler, drop güven kademesi, bölüm adı tahmini), stripLight: WebGL2 şeritlerinin ışığı (güvenli modda hız sınırlı; drop patlaması, gerilim, vuruş donması, Dock darbesi), stripShaders: onların gölgelendiricileri (neon, 3B dalga, yıldız tozu, aurora; ışık patlaması, şimşek, süpernova), stripRenderer: çizici, eq: ekolayzer bantları,
│   │                         # timeline, cover, abx, stageLight, musicalKey, parametric, crossfeed, mapFile, lyrics, lyricMotion: sözlerin hareketi (yay, ışık cephesi, lir teli, meteor, takımyıldız),
│   │                         # clock: akıcı oynatma saati, crossfadeAbx: kör geçiş testinin metinleri, yansız adlar ve sıradan önerilen çiftler, onlineLyrics: internette arama sonucunun notu, marks: işaret hesapları, autoDj: Otomatik DJ seçenekleri, eğri önizlemesi, çekirdeğe giden istek, scene: sahne listesi,
│   │                         # sceneClock: sahne iç saatleri, virtual: uzun listede görünen satırlar, menuSide: açılır menünün panele sığdığı yan, librarySort: kütüphane sıralaması ve ton adı, printCover: kapağı olmayan albümün baskı kapağı, albumCovers: kapak sırası ve önbelleği, artistPlate: sanatçı adından yıldız atlası levhası, skyMap: gökyüzünde şarkının yeri, photoScene: "Kendi resmin" sahnesinin çubukları ve parlama sınırı (parlaklık ve kırmızı; hareketli arka planın zarfı ve payları), photoMeasure: onun ölçümü ayrı iş parçacığında (photoMeasure.worker.ts, işi photoMeasureJob.ts), photoLyricLook: "Kendi resmin" sözlerinin görünümü ve yazıyla 7:1 karşıtlık için zemin, photoParticles: çizgiden doğan parçacıklar (Kıvılcım yukarı, Kar aşağı; tohumlu, sabit havuz), animatedImage: hareketli arka planı tanıma, WebView'da çözme, kare zamanı, spectrumBars: ham dalgadan ince spektrum, listeningEvents: dinleme geçmişi silinince gönderilen olay, launchBatch: "Birlikte aç" toplama penceresi (ilk parti sırayı değiştirir, sonrakiler sona eklenir), mediaKeys: medya düğmesinin işi (Çal çalarken iş yapmaz), sessionResume: oturum kaydı ile çalma sırası arasında dönüşüm, headphonePackage: kulaklık paketinin kaynak etiketi ve kurulum bilgisi, drumPreview: davulun sahnelere örnek tepkisi (geliştirme bayrağı `lyraska.davulTaslak`; gece göğü, gece otoyolu; güvenli modda yok)),
│   │                         # usePrefersReducedMotion ("animasyonları azalt"), browserGuard (sürümde F5, sağ tık
│   │                         # menüsü, geri gibi tarayıcı davranışlarını kapatır), Rust köprüsü (backend.ts; veri tipleri
│   │                         # bindings/ altında Rust'tan üretilir, elle düzenlenmez), arayüz hatalarını günlüğe yazma
│   │                         # (errorReporting.ts), parlama sayacı (flash.ts), WebGL2 çizimi (gl.ts ortak;
│   │                         # skyRenderer.ts, highwayRenderer.ts; galeri: shaderScene.ts, shaderSources.ts
│   │                         # gölgelendiriciler, shaderRenderer.ts, sceneLook.ts hız ve palet, scenePreset.ts hazır
│   │                         # ayarlar; milkdrop.ts MilkDrop geçiş zamanı ve ses verisi; milkdropShaders.ts ekran
│   │                         # kartında derlenemeyen MilkDrop gölgelendiricisini varsayılanla değiştirir), WebGL2
│   │                         # açılamazsa gece göğü için 2D yedek çizim (skyFallback.ts), parlaklık freni:
│   │                         # güvenilmeyen sahnelerin (MilkDrop) son geçişi, yalnızca güvenli modda sınırlar, bölge parlaklığı karede ≤ r·dt, blok
│   │                         # piksellerinin ortalama mutlak değişimi ≤ r_p·dt (ince desen), durum tam çözünürlükte
│   │                         # 16 bit (flashGuard.ts; saf hesap ve kanıt flashGuardMath.ts; flashGuardCheck.ts
│   │                         # yalnızca check:scenes'in parlayan ve tersine dönen deseni, programa girmez)
│   └── styles/               # CSS; renkler :root değişkenlerinde
├── src-tauri/                # Rust çekirdeği
│   ├── src/
│   │   ├── lib.rs            # Tauri kurulumu, komut kaydı
│   │   ├── commands.rs       # Arayüzün çağırdığı ince Tauri komutları
│   │   ├── audio/            # Ses motoru
│   │   │   ├── decode.rs     #   symphonia ile çözme → f64 örnekler (ALAC 6.1/7.1 kanal sırası düzeltmesi, FLAC kanal maskesi etiketi, PCM CAF kanal tanımları), etiketler (WebM: Segment başlığı etiket yoksa şarkı adı), Matroska Opus'un sondaki dolgusu (DiscardPadding), Opus çıkış kazancı (OpusHead, RFC 7845 §5.1; symphonia'nın bağdaştırıcısı uygulamaz, çözme girişinde bir kez çarpılır), kapak resmi, gömülü sözler
│   │   │   ├── lyrics.rs     #   şarkı sözleri: kullanıcının düzenlediği, yan .lrc ya da gömülü; LRC, kelime zamanları, Türkçe kodlamalar
│   │   │   ├── tag_meta.rs   #   etiketten tür ve yıl (saf metin): ID3v1 tür numaraları, "(13)", çok türlü değerler (";", "/", NUL), büyük-küçük harf ve boşluk temizliği, "2019-03-05" / "05.03.2019" gibi tarihlerden yıl
│   │   │   ├── matroska.rs   #   Matroska/WebM'den symphonia'nın vermediği iki bilgi: Segment başlığı ve son bloğun DiscardPadding'i (dosya yalnızca gereken yerlerden okunur)
│   │   │   ├── gapless.rs    #   boşluksuz çalma: MP4/AAC kodlayıcı dolgusu (iTunSMPB, elst); MP3'te symphonia'nın CRC'si tutmayınca atladığı LAME gecikmesi ve dolgusu (FFmpeg'in kuralı, yalnızca dosyanın başı okunur)
│   │   │   ├── eq.rs         #   10 bant ekolayzer: taşma düzeltmeli tasarım, kilitsiz ayar, yumuşak geçiş
│   │   │   ├── bass.rs       #   bas düğmesi (raf, 0–18 dB), derinlik (alt oktav), küçük hoparlör bası, bas tepesi ölçümü
│   │   │   ├── punch.rs      #   vuruş: davulun ilk anını güçlendiren dinamik bas rafı (sürekli bas aynen kalır)
│   │   │   ├── biquad.rs     #   ikinci dereceden süzgeçler: sekiz tür; RBJ ve analog eğriye eşlenmiş tasarım
│   │   │   ├── crossfade.rs  #   akıllı geçiş (Faz 6, 1. bölüm): eşit güçlü üst üste binme, albüm sırası kuralı, şarkı sonunu bekleten kuyruk (karıştırma çözme iş parçacığında); hız eşleme türü (`TempoMatch`: varispeed ya da germe)
│   │   │   ├── transition_plan.rs # akıllı geçiş planlayıcısı (P4a, saf hesap; motora P4b'de bağlandı): iki şarkının özetinden (`PlanInput`) geçiş türü (güvenli / hizalı), giden şarkıda cümle başı, gelende giriş, ölçü, varispeed oranı ve Türkçe gerekçe
│   │   │   │                 #   crossfade/: geçişin ölçümü (P2): measure.rs vuruş farkı, bas çakışması, LUFS sıçraması, tepe, tık; bench.rs ölçüm tezgâhı; synthetic.rs vuruşları bilinen sentetik şarkılar; planned.rs planlı geçişin saf kısmı (P4b): motor planı, pencere, hıza göre ölçekleme; bass_swap.rs bas takası (P5): planlı geçişte alçak raf süzgeçleri, takas zamanlaması; filter_sweep.rs süzgeç süpürmesi (P7, 1. parça): giden şarkıda ortadan sona yüksek geçiren süpürme (TPT SVF, 24 dB/oktav); echo_out.rs yankılı çıkış (P7, 2. parça): son çeyrekte vuruşta kesme, son vuruşun basız, azalan yankıları; ikisi planlı geçişte `OutroEffect` ile seçilir (P7, 3. parça; varsayılan kapalı, kullanıcı ayarı yok); precheck.rs geçiş ön denetimi (F5, 1. parça; henüz bağlı değil): planın üst üste koyduğu iki bölümde kick'lerin sesten hizası (100–400 Hz başlangıç zarfı, pencere başına çapraz ilinti, ≤ 10 ms)
│   │   │   ├── crossfeed.rs  #   crossfeed: orta/yan biçimi, orta ses bit bit aynı, yan ses hiçbir frekansta yükselmez
│   │   │   ├── loudness.rs   #   EBU R128 ses yüksekliği (LUFS) ve gerçek tepe (dBTP) ölçümü
│   │   │   ├── normalize.rs  #   çalarken eşitleme (−14 LUFS) ve ekolayzerin boşluğa göre taşma koruması
│   │   │   ├── peq.rs        #   kulaklık düzeltmesi (AutoEq/Equalizer APO) ve elle parametrik EQ; A/B eşit yükseklikte
│   │   │   ├── resample.rs   #   şarkıyı aygıtın hızına çevirme (rubato FFT, yüksek kalite), mono → stereo; planlı geçişte hız varispeed ya da germe (`with_tempo`)
│   │   │   ├── limiter.rs    #   taşma koruması: ileriye bakan gerçek tepe sınırlayıcı (−1 dBTP, 8× ara değer)
│   │   │   ├── render.rs     #   gerçek zamanlı doldurma, ekolayzer, bas, crossfeed, eşitleme, taşma koruması, duraklatma geçişi
│   │   │   ├── output.rs     #   çıkış soyutlaması, özel mod tamsayı biçimi; output/wasapi.rs = Windows WASAPI
│   │   │   │                 #   (paylaşımlı; ayarla özel mod = bit-perfect), output/simulated.rs = testlerde
│   │   │   │                 #   aygıtsız sanal çıkış
│   │   │   ├── abx.rs        #   kör dinleme testi: iki sürümü hizalama, ses yüksekliği eşitleme, işlemsiz A/B/X
│   │   │   ├── crossfade_abx.rs # kör geçiş testi (M4a): akıllı geçiş (plan + bas takası) aynı yerde ya düz 5 sn geçişle ya bas takasısız planla, ya da aynı plan çıkış efektli (süzgeç, yankı; P7) ve efektsiz, ya da gelen şarkı germeli ve varispeed'li (P6; hız 1 olan çift bu türde hazırlanmaz) karşılaştırılır (tür kayda yazılır); çevrimdışı çalmayla çizilir, geçişin ortasına göre aynı uzunlukta kesilir, kazanç verilmeden (özdeş bölümler özdeş kalır; farklı bölümün düzey farkı kayda) "1"/"2" diye tohumlu rastgele dinletilir, dosya işi oynatıcının kilidi dışında; results.rs yerel sonuç JSON'u (bozuk dosya kenara alınır, yazma tek sırada), tür başına özet (ilk yanıtlarla çift sayısı, binom p, tekrarlar, tanıdıklık; tür başına eşikler bilgi); pair.rs komutların işi (çiftin iki yanı önbellekten, önden denetim, ilerleme; arayüze ipucu gitmez)
│   │   │   ├── waveform.rs   #   görseller (MilkDrop) için ham dalga: çözme iş parçacığının yazdığı 44,1 kHz kopya,
│   │   │   │                 #   önceden ayrılmış 4 sn halka; komut iş parçacığı duyulan ana kadarki 1024 örneği okur
│   │   │   ├── stretch.rs    #   zaman germe (P6; çalmaya `TempoMatch` ayarıyla bağlı, varsayılan kapalı; yöntem ve sonuç `docs/arastirma/p6-germe/BAGLAMA.md`): Bungee Basic, akan germe (`StreamStretch`: tanecik girişini bekler, parça boyundan bağımsız) ve onun üstünde çevrimdışı germe; perde aynı, gecikmesiz (konum damgalı çıktı, ön ısınma ve NaN konumlu parçalar atılır)
│   │   │   ├── spectrum.rs   #   "Kendi resmin" çubukları: aynı kopyadan 200 çubuk, 20 Hz – 2 kHz doğrusal, 4096 örnek Hann, doğrusal genlik
│   │   │   └── player/       #   oynatıcı: mod.rs genel yüz (Player, durum özeti); session.rs oturum, iş parçacıkları,
│   │   │                     #   halka tampon (rtrb), paylaşılan durum; decode_thread.rs çözme iş parçacığı;
│   │   │                     #   next_track.rs boşluksuz geçiş, planlı geçişin planını yapma (`refresh_plan`); planned_blend.rs planlı geçiş (P4b): çıkış noktası, giriş noktasına arama, hız, akıtılan karışım;
│   │   │                     #   auto_advance.rs boşluksuz olmayan şarkı sonunda çekirdeğin sıradakini arayüzsüz
│   │   │                     #   açması (ayrı iş parçacığı, `lyraska-sira`); transition.rs oturum geçişi (kilit dışında hazırlık,
│   │   │                     #   aygıt değişimi); normalization.rs eşitleme (−14 LUFS); bit_perfect.rs özel mod
│   │   │                     #   kararı, sinyal yolu; controls.rs EQ, kulaklık, crossfeed ayarları; track_analysis.rs
│   │   │                     #   çalan/sıradaki şarkının analizi ve önbellekteki davul vuruşları; song_maps.rs harita dışa/içe aktarma; visuals.rs
│   │   │                     #   görsel verisi, dalga, ince spektrum; blind_test.rs kör test; crossfade_blind.rs kör geçiş testi (aynı dönüş noktası); listening.rs dinleme günlüğünün çalma tarafı (geçişleri ve
│   │   │                     #   boşluksuz geçişleri izler, biten dinlemeyi kanala bırakır; DB'ye yazmaz); offline.rs çevrimdışı çalma (ölçüm araçları); tests.rs ve listening_tests.rs testler
│   │   ├── library/          # Müzik kütüphanesi (SQLite, uygulama veri klasöründe)
│   │   │   ├── db.rs         #   kaynak (klasör ya da tek şarkı) ve şarkı tabloları, Türkçe arama, BPM
│   │   │   ├── scan.rs       #   paralel etiket okuma, değişmeyeni atlama, silineni çıkarma
│   │   │   ├── playlist_file.rs # çalma listesini taşıma: .m3u8 yazma/okuma, şarkıyı yol/etiket/dosya adıyla bulma
│   │   │   ├── playlists.rs  #   çalma listeleri: ad, sıra (yolla; aynı şarkı iki kez olabilir), kolaj için albümler
│   │   │   ├── covers.rs     #   kullanıcının albüme ve çalma listesine seçtiği kapaklar, "Kendi resmin" arka planı (hareketli resim en çok 600 kare / 50 milyon piksel; veri klasöründe `kapaklar/`; müzik dosyalarına dokunulmaz)
│   │   │   ├── auto_dj.rs    #   Otomatik DJ paneli için çekirdek katmanı (F6 v1, durumsuz): istek doğrulama, tohum ve saat, seçici çıktısını şarkı bilgisiyle (ad, sanatçı, BPM, Camelot) zenginleştirme, anlaşılır Türkçe hatalar (boş kütüphane, analiz bitmedi); komutlar `dj_suggest`, `dj_replace`
│   │   │   ├── feature_card.rs #  özellik kartı (Otomatik DJ F1): şarkı başına tek satır; etiket, tür, yıl, hassas BPM + DJ'e hazır, ton + güven, LUFS, enerji özeti, drop, söz zamanı var mı, dinleme sayıları; yeni tablo yok, tek sorgu (analiz önbelleğinin büyük blokları okunmaz)
│   │   │   ├── selector/     #   sessiz seçici v1 (Otomatik DJ S4; saf hesap, ses yoluna ve veritabanına dokunmaz): `mod.rs` istek, çıktı, hedef enerji eğrisi (düz / yükselen / dalga / zirve ortada / yükselen tek tepe), `select_set` ve `replace_step` (sıradakini değiştir); `score.rs` puan terimleri ve tek yerde ağırlıklar (tempo oktavdan bağımsız, Camelot × ton güveni, enerji sürekliliği, zor çift cezası, tercih, hedefe uyum, tekrar, sanatçı, keşif; tını terimi 0: S3 yok); `search.rs` ışın araması (genişlik 32, konum başına kısa liste, kilitler, tohumlu keşif adımları); `explain.rs` her adımın Türkçe gerekçesi (geçişin hizalanıp hizalanmayacağı planlayıcının kararıyla); ön denetim (S7 hafif): çift planlayıcının `alignment_block`'uyla kartın alanlarından sınanır, güvenli geçişe düşecek çift cezalı; `tests.rs` sentetik kütüphane testleri (M3: 5 ardışık şarkıda sanatçı yok, iş sayısıyla süre bütçesi); `gtzan_tests.rs` GTZAN satırlarından gerçekçi kütüphanede güvenli geçiş oranı
│   │   │   ├── listening.rs  #   dinleme günlüğü (`plays`: süre, bitiş nedeni, bağlam (Otomatik DJ'in koyduğu şarkı ayrı), saat; yalnızca yerel, Ayarlar'dan silinir; yazıcı iş parçacığı `lyraska-dinleme`)
│   │   │   ├── user_lyrics.rs #  kullanıcının yapıştırıp düzenlediği sözler (veri klasöründe `sozler/`; müzik dosyasına dokunulmaz; her zaman önce)
│   │   │   ├── lyrics_online.rs # sözü internette arama: programın ağa çıkan tek dosyası; yalnızca "Sözü internette ara"yla, yalnızca LRCLIB (sanatçı + ad ya da temiz dosya adı), yönlendirmesiz, yalnızca commands.rs çağırır, süre ±5 sn eşleşme, bulunan taslağa (kaydı kullanıcı yapar)
│   │   │   ├── service.rs    #   arka plan taraması; komutların kullandığı katman
│   │   │   └── watch.rs      #   klasör izleme (notify): eklenen/silinen şarkıda yalnızca o alt klasör taranır (2 sn
│   │   │                     #   sessizlik; yazılan dosya bitene kadar beklenir); kaybolan kök 2 dk'da bir aranır, 30 dk'da bir izleme yenileme + tam tarama
│   │   ├── data_dirs.rs      # veri klasörleri (Roaming küçük, Local büyük; eskiyi bir kez taşır), tek örnek kilidi
│   │   ├── atomic_file.rs    # bölünmez dosya yazma (geçici dosya + sync_all + ad değiştirme): ayarlar, işaretler
│   │   ├── backup/           # Kullanıcı verisinin yedeği ve geri yüklemesi (Ayarlar → Yedek): mod.rs yedek alma ve doğrulama; restore.rs açılışta geri yükleme (`apply_pending`: ya tamamen ya hiç, günlük, kesilme kurtarması, öncesinde otomatik yedek), ayrıntı MIMARI.md; container.rs tek dosya kabı (girdi başına deflate + SHA-256, sonda manifest, boyut sınırları, yol kaçışı ve zip bombası reddi); userdata.rs çalma listeleri ve dinleme geçmişi (tek okuma işleminde dışa, tek işlemde içe; yollar etiketle eşlenir, eşlenemeyen kalır ve kütüphane taranınca yeniden denenir); tests.rs ve restore_tests.rs (kesilme ve hata enjeksiyonu)
│   │   ├── launch.rs         # "Birlikte aç": komut satırındaki dosyanın doğrulanması, çalışan kopyaya iletme (yerel dosya kutusu `acma-kutusu/`), arayüzün alacağı gelen kutusu
│   │   ├── file_manager.rs   # dosya gezginini açma (günlük, işaret klasörü); Windows'ta dosyayı seçili gösterir
│   │   ├── headphone_package.rs # "Kulaklık paketi": AutoEq'in hazır profilleri (yerel paket; lisansı belirsiz veri, depoya ve kurulum dosyasına girmez, program indirmez): AutoEq klasöründen ya da JSON paketten kurulum (sürüm, sınırlar, profil denetimi), Türkçe duyarlı ad araması, AutoEq'in kaynak önceliği ve hedef eğrisi, `peq`'in içe aktarma yoluyla uygulama
│   │   ├── milkdrop/         # MilkDrop sahnesi: kullanıcının .milk klasörü (listeleme, yalnızca o klasörden açma);
│   │   │                     # parse.rs: .milk → Butterchurn JSON (program preset içermez); shader.rs: HLSL → GLSL
│   │   │                     # (hlslparser.wasm, wasmi kum havuzu: yakıt + bellek sınırı); shader_loops.rs: GLSL
│   │   │                     # döngü kuralı (yalnızca sabit sınırlı for, ≤ 256 tur, iç içe ≤ 2; ekran kartı donmasın);
│   │   │                     # eel.rs: döngü kuralı (loop MilkDrop sınırına kırpılır, iç içe/piksel başına döngü yok)
│   │   ├── storage.rs        # library.sqlite3 şeması ve sıralı göçleri (kütüphane + analiz önbelleği)
│   │   ├── diagnostics.rs    # Yerel hata ve çökme günlüğü (logs/lyraska.log; gerçek zamanlı yoldan çağrılmaz)
│   │   ├── session_state.rs  # Kaldığı yerden sürdürme: çalma sırası, çalan şarkı ve konum oturum dosyasında (doğrulama, silinmiş dosyayı ayıklama, bölünmez yazma, kapanışta konum tazeleme); sıranın kendisi arayüzde yaşar
│   │   ├── media_keys.rs     # Klavyedeki medya tuşları ve Windows sistem medya kontrolleri (SMTC, souvlaki kütüphanesi, yalnızca Windows): düğme basışı arayüze olay, çalan şarkı panele; saf kısım (ne zaman yazılır) her yerde sınanır
│   │   ├── settings.rs       # Kalıcı ayarlar (settings.json; ekolayzer, kulaklık, parametrik EQ, crossfeed, eşitleme, güvenli mod, ses gecikmesi)
│   │   ├── analysis/         # Şarkı haritası: beat, ölçü, bölüm, drop, enerji, ton
│   │   │   ├── spectrogram.rs #  şarkı açılınca arka planda spektrum (60 kare/sn, 32 bant), seviyeler, LUFS, bas tepeleri
│   │   │   ├── levels.rs     #   sol/sağ RMS ve tepe; şarkıya göre 0 VU referansı
│   │   │   ├── lyrics_align.rs # sözleri sese oturtma: CTC Viterbi (satır atlamalı), ileri-geri satır güveni, şarkı hükmü; girdi modelin emisyonları
│   │   │   ├── lyrics_cache.rs # söz modelinin emisyonlarının önbelleği: yalnızca gereken sütunlar (temel alfabe + sözün harfleri), f16, sıkıştırılmış; söz düzeltilince model yeniden çalışmaz
│   │   │   ├── lyrics_job.rs #   sözleri zamanlama işi: önbellekten ya da modelle (model yalnızca gerekince açılır), sonucun saklanması (göç 10), ekranda gösterim ("tahmini" satırlar)
│   │   │   ├── lyrics_worker.rs # onun arka plan iş parçacığı: söz kaydedilince ya da zamansız söz gösterilince; düşük öncelik, boşta modeli bırakma, başarısızı yinelememe, çökme koruması (şarkı ve model dosyası), kapanışta en çok 50 ms; söz paketi veri klasöründe `soz-paketi/`
│   │   │   ├── lyrics_package.rs # "Söz paketi"nin kurulumu: kullanıcının indirdiği model dosyası (boyut + SHA-256 denetimli) `soz-paketi/`'ne kopyalanır, harf listesi programın içinden yazılır
│   │   │   ├── lyrics_model.rs # söz modelinin emisyonları: "Söz paketi" (SHA-256 denetimli), tract (saf Rust ONNX), tamsayı çarpımları açılışta ondalıklı, 30/20 sn pencere, çekirdeklerin yarısı (≤ 4) iş parçacığı, 16 kHz mono çözme
│   │   │   ├── lyrics_text.rs #  sese hizalanacak sözün hazırlığı: başlıklar, "[Nakarat]", "(x2)", rakamlar yazıyla, Türkçe küçük harf
│   │   │   ├── annotation.rs #   kullanıcının işaretlediği beat/drop anları (JSON, ses içermez)
│   │   │   ├── map_file.rs   #   açık şarkı haritası biçimi (dışa/içe aktarma, doğrulama, kayma, içe aktarılanların deposu)
│   │   │   ├── fingerprint.rs #  ses parmak izi (analiz karelerinden bant bitleri + kroma): aynı kaydı tanır
│   │   │   ├── hpss.rs       #   vurmalı/ezgisel/kalan ayrıştırma (ortanca süzgeç, β = 2 paylı ikili maske, modelsiz): bas, kick, snare, zil zarfı; henüz bağlı değil (davul karnesi: vuruş anında yetersiz, kick 0,31; davul öğeleri için bağlanmaz)
│   │   │   ├── evaluate.rs   #   analizi işaretlere göre ölçme (F-ölçüsü, parmak gecikmesi, vuruş zaman hatası, AUC)
│   │   │   ├── grid_fit.rs   #   vuruş ızgarası uydurma (akıllı geçiş P3a): sabit tempolu bölümlere en küçük kareler, yuvarlanmamış tempo, artık (ms), "DJ'e hazır" bayrağı; yalnızca ritim parçası
│   │   │   ├── separation_eval.rs # kaynak ayrıştırmanın ölçümü: SI-SDR ve BSS Eval v4 (SDR, ISR, SIR, SAR; museval ile aynı)
│   │   │   ├── beats.rs      #   başlangıç gücü, tempo ve vuruşlar (dinamik programlama)
│   │   │   ├── structure.rs  #   ölçü başları ve ölçü güveni, bölümler (Foote yeniliği), droplar, enerji eğrisi
│   │   │   ├── tempo.rs      #   tempo oktavı (yarısı / iki katı): kick/snare vuruş arasında mı, yarım tempo hissi, boş aralar
│   │   │   ├── timbre.rs     #   tını vektörü v1 (Otomatik DJ S3, saf hesap): 32 bant karelerden 107 boyut (göreli bant ortalaması, sapma, kepstrum, eğim, akı, bant arası ilinti), standartlaştırılmış uzaklık; seçiciye bağlı değil (GTZAN karnesi %48,6 < %60)
│   │   │   ├── meter.rs      #   aksak ölçü (5/8, 7/8, 9/8): sekizlik ızgarası, gruplama, grup başı vuruşlar
│   │   │   ├── rhythm_model.rs # ritim modelinin (Beat This, MIT) girişi ve çıkışı: log-mel (22 050 Hz, 50 kare/sn, 128 Slaney mel), 30 sn parçalar, logitten vuruş ve ölçü başı; Python koduyla birebir
│   │   │   ├── rhythm_net.rs #   ritim modelini tract ile çalıştırma: SHA-256 denetimli dosya, 30 sn parçalar kısa ömürlü iş parçacıklarında, vuruş ve ölçü başı zamanları
│   │   │   ├── net_rhythm.rs #   modelin sonucundan vuruş ızgarası (tempo, değişken tempo) ve ölçü (modelin ölçü başlarıyla en çok uyuşan düzenli ölçü, güven)
│   │   │   ├── key.rs        #   ton tespiti: kroma (hep saklanır: parmak izi, bölüm tonları), akort, Krumhansl–Kessler, Camelot; şarkının tonunu bulan yol (paketsiz = bgate, paket = ton kapısı: tür etiketi EDM ya da yoksa ton paketi, EDM dışıysa ağ + bgate + libKeyFinder uzlaşısı; kroma = yedek)
│   │   │   ├── key_bgate.rs  #   paketsiz yolun şarkı tonu: Essentia KeyExtractor'ın (HPCP, bgate profili; AGPL-3.0) saf Rust aktarımı: 4096'lık çerçeveler, tayf tepeleri, beyazlatma, 12 kutulu HPCP, profil ilintisi; güven ürün ölçeğine eşlenir (strength 0,85 ↔ 0,35); ölçüm `ton_olcum bgate`
│   │   │   ├── key_keyfinder.rs # libKeyFinder'ın (`keyOfAudio`, GPL-3.0) saf Rust aktarımı: süzgeç + seyreltme, 16 384'lük Blackman FFT, 72 bant tayf çekirdeği, Sha'ath profilleriyle kosinüs; ton füzyonunun üçüncü ayağı, yalnızca uzlaşıda çalışır (ton paketi kurulu ve etiket EDM dışı); ölçüm `ton_olcum keyfinder-ham`
│   │   │   ├── key_features.rs # "Ton paketi"nin girişi, madmom 0.16.1'le birebir (saf hesap): 44,1 kHz mono int16, 8192 Hann, 5 kare/sn, 105 bantlık log üçgen süzgeç (24/oktav, 65–2100 Hz), log10(1 + x); akan
│   │   │   ├── key_net.rs    #   ton paketinin ağı (madmom ton CNN'i, ONNX + tract, SHA-256 denetimli): 24 olasılık → ton, güven ölçeği (p 0,30 ↔ 0,35); paket klasörü, çalışırken yeniden açma
│   │   │   ├── key_package.rs #  "Ton paketi"nin kurulumu ve kaldırılması (Söz paketi kalıbı; boyut + SHA-256, veri klasöründe `ton-paketi/`; ağırlıklar CC BY-NC-SA, yalnızca kullanıcının bilgisayarında)
│   │   │   ├── drum_features.rs # "Davul paketi"nin girişi, madmom'la birebir (saf hesap): 44,1 kHz mono int16, 2048 Hann, 100 kare/sn, 84 bantlık log üçgen süzgeç (12/oktav, 20 Hz – 20 kHz), log10(1 + x); akan
│   │   │   ├── drum_net.rs   #   davul paketinin ağı (ADTOF Frame_RNN, ONNX + tract, SHA-256 denetimli): 5 sınıfın etkinliği, 4 000 karelik örtüşen pencereler (ısınma 412; GRU sabit uzunluk ister), kısa ömürlü iş parçacığı
│   │   │   ├── drum_peaks.rs #   ADTOF'un tepe seçicisi (madmom NotePeakPickingProcessor birebir; eşikler bas davul 0,22, trampet 0,24, hi-hat 0,22)
│   │   │   ├── drums.rs      #   analizin "davul" parçası: bas davul, trampet, hi-hat vuruş anı + güç; kendi tablosu (`drum_hits`, göç 21) ve sürümü; çalan ve sıradaki şarkınınki önbellekten Görsel Yönetmen'e gider (`track_analysis.rs`, beklenmez)
│   │   │   ├── drum_package.rs # "Davul paketi"nin kurulumu ve kaldırılması (ton paketi kalıbı; boyut + SHA-256, `sync_all`, veri klasöründe `davul-paketi/`; ağırlıklar CC BY-NC-SA, yalnızca kullanıcının bilgisayarında, yedeğe girmez)
│   │   │   ├── cache.rs      #   analiz önbelleği (SQLite; yol + boyut + değişme zamanı; parça sürümleri; ton sürümü ton paketine göre)
│   │   │   └── background.rs #   kütüphanenin arka plan analizi (düşük öncelik; çalan → sıradaki → geri kalan; davul paketi kuruluysa en son davul parçası)
│   │   ├── director/         # Görsel Yönetmen: şarkı haritasından koreografi (atmosfer, ritim, doku),
│   │   │                     # drop beklentisi/açılımı; nabız: varsayılan modda her vuruş, güvenli modda ≤ 1/sn;
│   │   │                     # davul paketi varsa nabzın türü (±30 ms bas davul / trampet; zamanı değişmez), hi-hat yalnızca dokuya (hız sınırlı)
│   │   └── visual_bridge/    # Çalma zamanı + analiz → görseller (VisualFrame); gecikme telafisi (ekran +
│   │                         # ses aygıtı), calibration.rs: senkron ölçümü için tıklama kaydı
│   ├── examples/             # ses_denemesi.rs: gerçek ses aygıtıyla uçtan uca deneme; drop_olcum.rs: drop ölçümü;
│   │                         # tempo_olcum.rs: türlere göre tempo (oktav) ölçümü; soz_hizalama.rs: sözleri sese
│   │                         # oturtmayı uçtan uca deneme ve model hız ölçümü; koy_isi.rs: kütüphanenin
│   │                         # gözetimsiz ölçümü (analiz, ses yolu, sözler; şarkı başına ayrı süreç, kaldığı yerden);
│   │                         # ritim_olcum.rs: ritim analizinin standart setlerde ölçümü (vuruş, ölçü başı, tempo)
│   │                         # kulaklik_paketi.rs: AutoEq klasöründen tek JSON kulaklık paketi üretme (geliştirici aracı; paket depoya ve herkese açık yere girmez)
│   │                         # gecis_olcum.rs: akıllı geçişin ölçümü (M2: vuruş farkı, bas, LUFS, dBTP, tık, zaman tabanı)
│   │                         # ton_olcum.rs: ton karnesi (GiantSteps Key ve GTZAN; MIREX puanı, güven kalibrasyonu; ton paketinin girişi ve ürün yolu; bgate ve libKeyFinder aktarımlarının ölçümü)
│   │                         # tini_olcum.rs: tını vektörünün GTZAN karnesi (k-NN tür isabeti, fault-filtered bölme, bootstrap)
│   │                         # gomme_tract.rs: ses gömme modelinin (ONNX) tract'la çalıştırılması (S3b: Python ile eşitlik, hız)
│   │                         # davul_olcum.rs: davul karnesi (HPSS ve modellerin kick/snare/hi-hat vuruş anı F-ölçüsü; mir_eval.onset birebir)
│   │                         # davul_paket.rs: davul paketinin eşdeğerlik ölçümü (madmom'un sinyaliyle port, ürünün yolu, 48 kHz)
│   │                         # yapi_olcum.rs: yapı karnesi (SongFormBench; bölüm sınırı HR.5F/HR3F, etiket PWF/Sf; mir_eval ile birebir)
│   │                         # kapi_olcum.rs: "DJ'e hazır" bayrağı ve geçiş ön denetimi gerçek şarkı çiftlerinde (M1c; işaretlerden gerçek gecikme)
│   │                         # katli_olcum.rs: ses denetiminin vuruşa katlanmış adayları aynı çiftlerde (F5b; spektral akı zarfları)
│   │                         # kor_germe.rs: P6 Test 1, Bungee ↔ Signalsmith kör tercih dosyalarını hazırlama ve puanlama (sahibinin bilgisayarında)
│   ├── tests/                # Gerçek kodek testleri (formats.rs) ve sentetik test verisi (data/; data/milkdrop/
│   │                         # projenin özgün, bilerek parlayan deneme preseti; data/soz-modeli/ söz modeli
│   │                         # çalıştırıcısının küçük, özgün deneme modelleri; data/ton-modeli/ ton ağının deneme modeli;
│   │                         # data/davul-modeli/ davul ağının deneme modeli)
│   ├── hlsl/                 # MilkDrop gölgelendirici çeviricisi: shim.cpp köprüsü, build.sh (wasi-sdk 30.0;
│   │                         # CI baytı baytına aynı derlendiğini denetler), hlslparser.wasm, lisanslar/
│   ├── kulaklik-paketi/      # hazirla.ps1: kulaklık paketini sahibinin bilgisayarında hazırlar (AutoEq'in sabit commit'inden
│   │                         # yalnızca ParametricEQ.txt, git özetiyle; programa girmez, paket herkese açık yere konmaz)
│   ├── ritim-modeli/         # ritim modelinin (Beat This small0, MIT) ONNX'e çevrilmesi: onnx_cevir.py, karmalı
│   │                         # gereksinim.txt, LICENSE; model dosyası depoya girmez (CI scripts/ritim-modeli.sh ile üretir)
│   ├── ton-modeli/           # ton paketinin hazırlanması: onnx_cevir.py (madmom key_cnn.pkl → ONNX, kısıtlı pickle okuyucu,
│   │                         # iki SHA-256), hazirla.py / hazirla.ps1 (madmom 0.16.1'i PyPI'dan indirip çevirir; kullanıcının
│   │                         # bilgisayarında), karmalı gereksinim.txt, LICENSE; model dosyası depoya ve kuruluma asla girmez
│   ├── davul-modeli/         # davul paketinin hazırlanması: onnx_cevir.py (ADTOF'un Keras ağırlıkları, TensorFlow'suz tensor bundle
│   │                         # okuyucusu → elle kurulan ONNX, üç SHA-256), hazirla.py / hazirla.ps1 (ağırlıkları sabit commit'ten
│   │                         # indirip çevirir; kullanıcının bilgisayarında), karmalı gereksinim.txt, LICENSE; model depoya ve kuruluma asla girmez
│   ├── soz-modeli/           # söz modelinin harf listesi (tokens.txt, programa gömülür; bayt bayt aynı kalır) ve
│   │                         # LICENSE (Omnilingual ASR, Apache-2.0); model dosyasının kendisi depoya girmez
│   ├── bungee-lisanslar/     # zaman germenin (bungee-sys içindeki Bungee, Eigen, KISS FFT) lisans metinleri; `npm run notices` okur
│   ├── vendor/hlslparser/    # projectM'in hlslparser'ı (MIT, 349b7cc2db31; LYRASKA işaretli iki küçük yama)
│   ├── windows/hooks.nsh     # NSIS kurulum kancaları: "Birlikte aç" kaydı (varsayılan çaları değiştirmeden), kaldırınca temizlik
│   ├── tauri.conf.json       # Pencere, güvenlik, Windows NSIS kurulum ayarları
│   ├── tauri.ritim.conf.json # kurulum derlemesinde ritim modelini kaynak olarak ekler (CI ve test sürümü)
│   └── deny.toml             # cargo-deny lisans kuralları
├── scripts/                  # Yardımcı betikler (npm lisans denetimi, depoda ses dosyası denetimi, sahne denetimi,
│                             # komut sözleşmesi denetimi, üçüncü taraf lisans bildirimlerini üretme)
├── docs/
│   ├── ROADMAP.md            # Yol haritası
│   ├── MIMARI.md             # Mimari ve kuralları denetleyen testler
│   ├── ISARETLEME.md         # İşaretleme aracı kılavuzu (proje sahibi için)
│   ├── SARKI-HARITASI.md     # Açık şarkı haritası biçimi (sürüm 1) ve ses parmak izi
│   ├── gorsel/               # Sahne görüntüleri; serit-taslak/: şarkı haritası şeridinin taslak görüntüleri ve teşhisi (geçici); davul-taslak/: davulun örnek tepkisinin kayıtları (geçici)
│   ├── DOGRULAMA.md          # Gerçek cihazda denenecekler listesi ve proje sahibinin bildirdiği sonuçlar
│   ├── SAHIBIN-BILGISAYARI.md # Sahibinin bilgisayarında yapılacak bütün işlerin çalışma kitabı (sıra, adımlar, durum)
│   ├── BILGI-BIRIKIMI.md     # "İkinci beyin": oturumlardan öğrenilenler, tuzaklar, sahibinin kararları (her oturumda okunur)
│   ├── ACIK-KONULAR.md       # Sıradaki işler ve cevap bekleyen sorular (her oturumda okunur; biten silinir)
│   ├── DENETIM.md            # Kalite denetimi (16 Ekim 2026): sağlık, matematik doğrulaması, bulgular, öncelik sırası
│   ├── DENETIM-2.md          # İkinci denetim (16 Ekim 2026): düzeltmelerin yeniden denetimi + altı bağımsız denetçi
│   │                         # (tam raporlar ve doğrulama betikleri denetim-2/ altında)
│   ├── DENETIM-3.md          # Üçüncü denetim (22 Ekim 2026): Faz 3 ses yolu (DSP, gerçek zaman, arayüz, testler);
│   │                         # bulgular ve öncelik sırası, raporlar ve kanıt testleri denetim-3/ altında
│   ├── LISANSLAR.md          # Dışarıdan alınan varlıklar (yazı tipleri vb.) ve lisansları
│   ├── VERITAS.md            # Kayıplı dosyaları kanıtla iyileştirme araştırması (yol haritasında Faz 3, Retriever); betikleri arastirma/veritas/
│   └── devlog/               # Oturum devir notları (Türkçe)
└── .github/                  # CI, test sürümü yayını, hata kaydı formu
```

Kurallar:

- Ağır iş (çözme, DSP, analiz) **Rust'ta** yapılır; arayüz yalnızca gösterir ve komut gönderir.
- `commands.rs` ince kalır: iş ilgili modülde yapılır, komut yalnızca veriyi arayüze uygun biçime çevirir.
- Rust → arayüz veri yapıları `#[serde(rename_all = "camelCase")]` ve
  `#[cfg_attr(test, derive(ts_rs::TS), ts(export))]` kullanır. TypeScript karşılıkları `cargo test` ile
  `src/lib/bindings/` altına **üretilir**, elle yazılmaz; `src/lib/backend.ts` onları dışa verir. CI üretilenin
  depodakiyle aynı olduğunu, `npm run check:commands` komut adlarının ve argümanlarının eşleştiğini denetler.
- Veritabanı yapısı yalnızca `storage.rs`'teki sıralı göç adımlarıyla değişir (listenin sonuna eklenir).
- Ses çıkış geri çağrısında (real-time thread) **bellek ayırma, kilit bekleme, dosya/ağ erişimi ve panic yoktur**.
- Yeni modüller ilgili klasörün altında alt modül olarak açılır (ör. `audio/decode.rs`).
- Görseller ses yolundan veri çekmez: şarkı önceden analiz edilir (`analysis`), görseller çalma
  konumuna karşılık gelen analiz karesini `visual_bridge` üzerinden okur.
- Analiz sonuçları önbellekte (`analysis/cache.rs`) saklanır. Analiz altı parçadır ve her birinin kendi sürümü
  vardır (`cache::VERSIONS`): spektrum (kareler), ritim (beat, ölçü, bölüm, drop, enerji), ses yüksekliği, bas
  tepeleri, ton, ritim modelinin vuruş ve ölçü başları (yalnızca model kurulumdaysa; ritim onu kullanır). Bir hesabı
  değiştiren iş **yalnızca o parçanın** sürümünü artırır; kütüphanede yalnızca o parça yeniden
  hesaplanır (ritim karelerden, şarkı çözülmeden). Bütün kütüphaneyi baştan analiz ettiren spektrum sürümü yalnızca
  karelerin kendisi değişince artırılır.
- Sahneler hareket ve parlaklığı Görsel Yönetmen'in notundan (`VisualFrame.director`) türetir. Epilepsi güvenli
  modunda parlaklığı yalnızca nabız olaylarına ve hız sınırlı değerlere bağlar ve o mod için kendi parlama
  testini taşır; varsayılan modda parlaklığa sınır konmaz.
- Oynatıcı akışları (aç, sar, durdur, şarkı sonu) birim testlerinde sanal çıkışla sınanır; gerçek
  aygıt davranışı `examples/ses_denemesi.rs` ile denenir.

## Komutlar

Hepsi depo kökünde çalıştırılır.

| İş                             | Komut                                                                                                                                  |
| ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| Bağımlılıkları kur             | `npm ci`                                                                                                                               |
| Programı geliştirme modunda aç | `npm run tauri dev`                                                                                                                    |
| Yalnızca arayüz (tarayıcıda)   | `npm run dev`                                                                                                                          |
| Arayüz testleri                | `npm test`                                                                                                                             |
| Arayüz lint / tür / biçim      | `npm run lint`, `npm run typecheck`, `npm run format:check`                                                                            |
| Bütün arayüz denetimleri       | `npm run check` (biçim, lint, tür, testler, `check:*`; push öncesi tek komut)                                                          |
| Biçimlendir                    | `npm run format` ve `cd src-tauri && cargo fmt`                                                                                        |
| Rust testleri                  | `cd src-tauri && cargo test` (arayüz veri tiplerini de `src/lib/bindings/`'e üretir)                                                   |
| Komut sözleşmesi               | `npm run check:commands` (arayüzün çağrıları ↔ çekirdeğin komutları)                                                                   |
| Belgeler ve kurallar           | `npm run check:docs` (CLAUDE.md ağacı, klasör adları, linkler), `npm run check:rules` (unsafe, atlanan test, uzak adres, CSP, izinler) |
| Rust lint                      | `cd src-tauri && cargo clippy --all-targets -- -D warnings`                                                                            |
| Lisans denetimi                | `npm run check:licenses` ve `cd src-tauri && cargo deny check licenses bans sources`                                                   |
| Depoda ses dosyası yok mu      | `npm run check:audio` (telif: yalnızca `src-tauri/tests/data/` sentetik sesleri)                                                       |
| Lisans bildirimleri            | `npm run notices` üretir (`public/lisanslar/UCUNCU-TARAF.txt`), `npm run check:notices` CI'da denetler                                 |
| Sahneler gerçek tarayıcıda     | `npm run check:scenes` (önce `npm run build`; CI'da Windows Edge)                                                                      |
| Windows'a özel kodu denetle    | `cd src-tauri && cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` (bkz. not)                                  |
| Gerçek ses aygıtıyla deneme    | `cd src-tauri && cargo run --example ses_denemesi`                                                                                     |
| HLSL çeviricisini derle        | `sh src-tauri/hlsl/build.sh` (önce `fetch-wasi-sdk.sh`; bkz. dosya başı); çıktı commit edilir                                          |
| Kurulum dosyası (Windows)      | `npm run tauri build`                                                                                                                  |

Not: Rust derlemesi için önce `npm run build` ile `dist/` oluşturulmuş olmalıdır.
Windows'a özel kodun (WASAPI) Linux'tan denetimi için bir kez `rustup target add x86_64-pc-windows-gnu` ve
`apt-get install gcc-mingw-w64-x86-64` gerekir; CI'daki Windows işi de aynı denetimi Windows'ta yapar.
Linux'ta Tauri derlemek için `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf` gerekir.

## Kod standartları

Genel:

- Kod tanımlayıcıları (değişken, fonksiyon, tür adları) **İngilizce**; yorumlar, belgeler,
  commit mesajları ve kullanıcıya görünen metinler **Türkçe**.
- Çevredeki kodun üslubuna uyulur. Gereksiz soyutlama yapılmaz; ihtiyaç doğunca eklenir.
- Uyarısız derleme zorunludur: CI'da lint uyarıları hata sayılır.

Rust:

- `cargo fmt` ve `cargo clippy -D warnings` temiz olmalı.
- `unsafe` yasaktır (`unsafe_code = "deny"`). WASAPI gibi zorunlu bir durumda yalnızca ilgili modülde,
  `// GÜVENLİK:` yorumuyla gerekçelendirilerek ve proje sahibine bildirilerek açılır.
- Kütüphane kodunda `unwrap()`/`expect()`/`panic!` yerine hata türleri döndürülür (testler hariç). Clippy
  denetler (`unwrap_used`, `expect_used`, `panic`); sürüm derlemesi panikte kapanır (`panic = "abort"`).
- Ses çıkış yolunun bellek ayırmadığını `audio::render` testi `ses_yolu_bellek_ayirmaz` ölçer; ses yoluna
  eklenen her işlem bu testin kapsamına alınır.
- İç ses işleme `f64`'tür; dönüşüm yalnızca çözme girişinde ve aygıt çıkışında yapılır.

TypeScript / React:

- `strict` TypeScript; `any` kullanılmaz.
- Fonksiyon bileşenleri ve hook'lar. Hesaplama mantığı saf fonksiyonlara ayrılır ve test edilir.
- Renkler ve tema değerleri `src/styles/global.css` içindeki `:root` değişkenlerinden gelir.
- Prettier biçimi (satır genişliği 100) zorunludur.

Görsel güvenlik (zorunlu):

- **Işığa duyarlılık** (proje sahibinin kararı, 24 Ekim 2026): varsayılan modda parlama sınırı yoktur; görseller
  müzikle birlikte hızlı yanıp sönebilir. İlk açılışta ışığa duyarlılık uyarısı gösterilir (`FlashWarning`).
- **Epilepsi güvenli modu** (Ayarlar) açıkken saniyede en fazla 1 nabız/parlama, parlaklık yavaş değişir; ani
  tam ekran beyaz/kırmızı geçiş yoktur. Sahneler ve karşılama gösterisi buna uyar ve her sahne güvenli modda
  kendi parlama testini taşır. Güvenli modun davranışı değiştirilmez (tek istisna, sahibinin onayı 6 Kasım 2026:
  güvenli modda MilkDrop'ta kırmızı parlama freni açılır; güvenli modu yalnızca sıkılaştırır, ITU-R BT.1702-3).
- İşletim sistemindeki "animasyonları azalt" tercihine (`prefers-reduced-motion`) uyulur.

## Test kuralları

- Her yeni işlev testleriyle birlikte gelir. Hata düzeltmelerinde önce hatayı yakalayan test yazılır.
- Rust: birim testleri ilgili modülde `#[cfg(test)] mod tests` içinde. Ses/analiz algoritmaları için
  bilinen sonuçlu küçük ses örnekleriyle testler (Faz 1'den itibaren `src-tauri/tests/` ve test verisi).
- TypeScript: Vitest + Testing Library; dosya adı `*.test.ts(x)`.
- Kalite hedefleri ölçülebilir testlere bağlanır: beat F-ölçüsü ≥ 0,80; senkron ±20 ms;
  1080p dahili GPU'da 60 fps; 1 saat çalmada sıfır takılma.
- Push'tan önce yerelde şunlar temiz olmalı: biçim, lint, tür denetimi, testler, lisans denetimi ve `check:*`
  kapıları. Arayüz tarafının hepsi tek komutta: `npm run check`; Rust tarafı için README'deki "Checks" listesi
  (CI'nın çalıştırdığının aynısı; `check:docs` CI'nın her `check:*` betiğini çalıştırdığını denetler).

## Lisans kuralları

- Proje lisansı **GPL-3.0-only** (`LICENSE`). Yeni kaynak dosyalarına lisans başlığı gerekmez.
- **"En iyi sonuç" ilkesi** (proje sahibinin kararı, 7 Kasım 2026: "bütün kaynaklardan her şeyiyle yararlanalım;
  kimseye satılmayacak, kimseyle paylaşılmayacak"): her açık kaynak proje, makale, kod ve veri **incelenir**, çalışma
  mantığı öğrenilir ve Lyraska ona göre yapılır; lisansı ne olursa olsun okumak ve fikrini almak serbesttir.
- **AGPL serbest** (aynı karar): AGPL-3.0 kod GPL-3.0 ile birleştirilebilir (GPL-3.0 §13); masaüstü programda ek
  yükü yoktur. Depoya ve programa girebilir.
- **Ticari kullanımı yasaklayan** (NonCommercial, SSPL, BUSL, Commons Clause, Elastic, PolyForm Noncommercial vb.)
  kod programın içine derlenmez ve depoya girmez: GPL "herkes satabilir" der, bunlar "satamazsın" der; aynı
  programda ikisi birden sağlanamaz (yasal çelişki, tercih değil). Böyle bir şey gerekirse ya çalışma mantığından
  Lyraska'nın kendi kodu yazılır ya da aşağıdaki gibi yerel pakette kullanılır.
- **Yerel model paketleri** (proje sahibinin kararı, 6 Kasım 2026): Lyraska ticari olmayacak, yalnızca sahibinin
  kişisel kullanımı için. Yapay zekâ model ağırlıkları ve veri setleri ticari olmayan ya da araştırma lisanslı olabilir
  (ör. MUSDB18 ile eğitilmiş ayrıştırma modelleri; ölçüm için MUSDB18-HQ). Bunlar **yalnızca sahibinin
  bilgisayarında** kurulur: depoya, kurulum dosyasına ve herkese açık sürüme asla girmez; program onları ayrı bir
  paket olarak bulursa kullanır, yoksa lisansı temiz yolla çalışır. Lisansı hiç yazılmamış ya da belirsiz modeller
  de yerel pakette kullanılabilir; en iyi sonuç için modeller harmanlanabilir (ensemble). İkisi de sahibinin
  kararıdır (6 Kasım 2026, "o kuralı kaldır, en iyi şekilde olacak şekilde yapacağız"). Yerel kalma şartı aynen sürer.
- **Lisans yüzünden kalite kısılmaz** (proje sahibinin kararı, 12 Kasım 2026: "Lisanslı programlardan dolayı kaliteyi
  kısma, bunu sakın unutma"): bir iş için yöntem ya da model seçilirken lisans **eleme ölçütü değildir**; ölçümle en
  iyi sonucu veren seçilir. Lisans yalnızca dağıtım yolunu belirler: GPL-3.0 ile uyumluysa programın içinde, değilse
  (ticari olmayan, araştırma lisanslı, belirsiz) sahibinin bilgisayarında yerel pakette. "Lisansı temiz ama daha kötü"
  seçenek, daha iyisi yerel pakette çalışabiliyorsa tercih edilmez.
- İzin verilen lisanslar `src-tauri/deny.toml` içinde listelidir (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0,
  LGPL, GPL-3.0, AGPL-3.0, yazı tipleri için OFL-1.1 vb.). Listede olmayan bir lisans gerekirse önce proje sahibine sorulur.
- CI iki denetim yapar: `cargo deny check licenses bans sources` ve `npm run check:licenses`.
- Dışarıdan alınan veri ve varlıkların (AutoEq profilleri, MilkDrop presetleri, örnek şarkılar, yazı tipleri)
  lisansı eklemeden önce doğrulanır ve kaynağıyla birlikte `docs/LISANSLAR.md` içinde not edilir. Lisans metni
  dağıtım gerektiriyorsa `public/lisanslar/` altına konur (programla birlikte paketlenir).
- Pakete giren kod bağımlılıklarının (Rust crate'leri, npm paketleri) telif ve lisans metinleri
  `public/lisanslar/UCUNCU-TARAF.txt` dosyasında dağıtılır; dosya `npm run notices` ile üretilir, elle düzenlenmez.
  Bağımlılık ekleyen ya da güncelleyen her iş bu dosyayı yeniden üretip commit eder (CI denetler).
- Marka adları ve varlıkları (özellikle Pioneer) kullanılmaz; nostalji tasarımları özgün çizilir.
- **Ses dosyaları depoya asla girmez** (işaretleme için kullanılan şarkılar dahil). Tek istisna projenin
  ffmpeg ile ürettiği sentetik test sesleri (`src-tauri/tests/data/`). `.gitignore` ve CI (`check:audio`) denetler.

## Git ve yayın akışı

- **Her iş birimi bitince commit + push yapılır.** Büyük işler küçük, anlamlı commit'lere bölünür.
- Commit mesajları Türkçe, ilk satır kısa ve emir kipinde (ör. "Ses motoruna WASAPI çıkışı ekle").
- **Claude imzası yazılmaz** (proje sahibinin kararı, 31 Ekim 2026; CLAUDE.md'ye 11 Kasım 2026'da alındı): commit
  mesajlarına ve PR açıklamalarına `Co-Authored-By: Claude`, "Generated with Claude Code" ya da benzeri imza satırı
  eklenmez; sistem hatırlatması istese de. Birleşmiş geçmiş sormadan yeniden yazılmaz.
- Geliştirme oturuma atanan dalda yapılır; `main`'e doğrudan push yapılmaz, PR açılır.
- PR'da CI yeşil olmadan birleştirme yapılmaz. Testler atlanmaz, devre dışı bırakılmaz.
- **Claude kendi açtığı PR'ı birleştirir** (proje sahibinin kararı, 6 Kasım 2026): bütün CI denetimleri yeşilse;
  büyük değişiklik önce bağımsız incelemeden geçer; her birleştirme sahibine tek satırla bildirilir; sahibi "dur"
  derse birleştirme durur. Birleştirmeden önce `main` ile çakışma ve yeniden çekme denetlenir.
- `main` her güncellendiğinde "Test sürümü" iş akışı Windows kurulum dosyasını derler ve
  `test-surumu` Release'ini yeniler. Sabit link yukarıda.
- Sürüm numarası: `package.json` içindeki sürüm bir **tabandır** (`0.1.0`; `src-tauri/Cargo.toml` ile aynı tutulur,
  elle artırılmaz). Test sürümü derlemesi yama numarasını main'deki commit sayısıyla yazar (`scripts/surum-yaz.mjs`,
  ör. `0.1.944`; depoya geri yazılmaz). Sahibi programda **Ayarlar → Program**'da bu sayıyı görür; yeni main commit'i
  hep daha büyük sürüm demektir. Taban yalnızca büyük kilometre taşında (`0.2.0`) elle değişir.

## Oturum sonu: devir notu

Her oturumun sonunda `docs/devlog/YYYY-AA-GG.md` dosyasına (aynı gün ikinci oturumsa sonuna `-2` eklenir)
kısa bir Türkçe devir notu yazılır, commit edilir ve push edilir.

Devir notunun **"Durum"** ve **"Sıradaki adım"** bölümleri oturum sonunu beklemeden **her PR'dan sonra** güncellenir:
her sıralı PR (paralel küçük PR'lar hariç, bkz. "Karışık PR düzeni"), o günün devir notundaki bu iki bölümü kendi içinde günceller (CI durumu, açık PR'lar, biten iş artık
"Sıradaki adım"da durmaz). Bir PR birleştikten sonra değişen durum bir sonraki PR'da yazılır.

Şablon:

```markdown
# Devir notu — GG Ay YYYY

## Bu oturumda yapılanlar

- ...

## Durum

- CI: yeşil / kırmızı (neden)
- Açık PR'lar: ...

## Sıradaki adım

- ...

## Notlar / açık sorular

- ...
```
