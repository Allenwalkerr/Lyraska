# Şarkı haritası şeridi için "ödüllü, deli, dehşet" tasarım taraması

Tarih: 13 Kasım 2026 · Kapsam: alttaki şarkı haritası şeridi (seek bar) ve onun drop patlaması · Yalnızca
araştırma; kod yok. Önceki geniş tarama: [gorsel-vay-arastirma.md](gorsel-vay-arastirma.md) (sahneler ve
kütüphane). Bu belge onu tekrar etmez, şeride odaklanır.

**Doğrulama işaretleri:** **[açıldı]** sayfayı kendim açıp okudum · **[arama]** sayfa açılmadı (çoğu 403
verdi), bilgi arama sonucunun özetinden · **[doğrulanmadı]** bilgi tek ve zayıf bir kaynaktan, ya da hangi
sayfada geçtiğini bulamadım · **[çıkarım]** benim yorumum ya da tahminim, kaynakta yazmıyor.

---

## Özet (10 satır)

1. Ödül alan müzik işlerinin ortak sırrı efekt sayısı değil **zıtlık**: patlamadan önce boşluk, karanlık,
   sessizlik; patlamada her şey aynı anda.
2. EDM araştırması (Solberg ve Dibben, 2019) drop'u ölçtü: ses "U" biçiminde iner ve çıkar, bas çekilir ve
   geri gelir, yükselen ses drop'a kadar tırmanır; derinin elektrik tepkisi en çok drop'ta yükselir.
3. Lyraska'nın kozu şarkıyı **önceden bilmek**. Ritim oyunları (Thumper, Beat Saber) bu kozu "önündeki yolu
   görmek" ve "ışığı elle notaya bağlamak" olarak kullanıyor: şerit de drop'u **gelmeden** göstermeli.
4. Oyun "juice" ilkesi: güçlü bir vuruş, ~100 ms içinde aynı anda ateşlenen 5–8 küçük tepkidir (sarsıntı,
   donma, parlama, parçacık, renk); tek başına hiçbiri yetmez.
5. **Hit stop** (vuruş anında kısa donma) ve yavaşlatma, drop'u "hissedilir" yapan en ucuz araç: maliyeti
   sıfır, yalnızca saat değeriyle oynanır.
6. Şerit yatay ve ince: **anamorfik yatay ışık çizgisi**, **şok dalgası halkası** ve **renk dalgası** bu
   biçime kusursuz oturur; üstteki 180 px taşma payı patlamanın "dışarı fışkırma" alanıdır.
7. Tek parça gölgelendiricide (tek geçiş) bloom bulanıklıkla değil **analitik hâle** (uzaklığa göre sönen
   ışık) ile yapılır; iz bırakan efektler (geri besleme) ikinci bir küçük geçiş ister.
8. Şeridin tuvali tam ekranın yaklaşık dörtte biri **[çıkarım]**; önerilen efektlerin çoğu 1080p dahili ekran
   kartında 60 kare/sn'yi zorlamaz, yalnızca döngülü parçacık ve çok örnekli renk sapması dikkat ister.
9. Dört yöne ek beş yön: **sahne ışık tavanı**, **fosfor ışını (osiloskop)**, **erimiş metal**, **yerçekimi
   merceği**, **fay hattı / sismograf**.
10. Kısıt: fikir alınır, görünüm kopyalanmaz. Shadertoy kodlarının varsayılan lisansı CC BY-NC-SA'dır (ticari
    olmayan şartı) — proje kuralına göre **kod alınamaz**, yalnızca ilke; güvenli modda her efektin sakin
    bir karşılığı var.

---

## 1. Kaynaklar (45)

Her kaynakta: ne olduğu · ödül/kaynak · şeride verdiği fikir.

### 1A. Ödül siteleri: müzik ve WebGL

1. **TRACK — Little Workshop** · https://littleworkshop.fr/projects/track/ · Awwwards Site of the Day,
   Developer Award, Mobile Excellence; FWA Site of the Day; three.js öne çıkan proje **[açıldı]**. Tarayıcıda
   ve VR'da bir şarkının içinden geçilen, sürekli değişen bir ortam; Houdini'de üretilmiş geometriler, "müzik
   çaldıkça bütün öğeler rastgele" ve animasyon parçaya senkron. **Fikir:** şeridin biçimi şarkıdan doğsun ama
   her çalışta küçük rastgele farklarla "yaşasın" (tohumlu rastgelelik: aynı şarkı tanınır, aynı kare
   tekrarlanmaz).
2. **Chiara Luzzana — Dutch Digital Design** · https://dutchdigital.design/cases/chiara-luzzana · Awwwards
   SOTD + Developer + Mobile Excellence, FWA SOTD, CSS Design Awards Website of the Day **[açıldı]**. Ses
   spektrumunu temsil eden, müziğe tepki veren tek bir 3B küre. **Fikir:** tek güçlü motif; şeritte de
   "her şey" değil tek bir ana nesne (ör. tek bir ışık teli) olsun, efektler onun üstünde.
3. **ÜberViz — Airtight** · https://airtight.cc/projects/uberviz · Adobe Cutting Edge Award, FWA SOTD
   **[açıldı]**. WebGL + Web Audio + özel GLSL ile gerçek zamanlı görselleştiriciler; kulüplerde, konser
   mekânlarında ve Grammy'lerde kullanılmış. **Fikir:** web teknolojisiyle sahne kalitesi mümkün; şeridin
   gölgelendiricisi "sahne LED'i" gibi düşünülebilir.
4. **Bon Iver "i,i" Viisualiizer — Active Theory + Spotify** · https://www.awwwards.com/sites/bon-iver-visualizer
   · Awwwards SOTD, 20 Eylül 2019; yaratıcılık 8,42/10 **[açıldı]**. "Yalnızca i harflerinden yapılmış, yaşayan,
   nefes alan bir görselleştirici"; siyah-gri-beyaz palet. **Fikir:** kısıtlı palet ve tek yapı taşı; şeridin
   bütün dokusu tek bir "harf/işaret" (ör. ölçü çentiği) tekrarından kurulabilir.
5. **Pusher Music — Black Rainbow** · https://www.awwwards.com/sites/pusher-music · Awwwards Honorable Mention
   (2019), ödül değil **[açıldı]**. three.js + GLSL ile "ses-görüntü deneyimi", neredeyse tamamen siyah zemin,
   tek çelik mavisi vurgu. **Fikir:** karanlık zemin + tek vurgu rengi; drop'ta vurgu rengi "patlar".
6. **Igloo Inc — abeto** · https://www.awwwards.com/annual-awards-2024/site-of-the-year · Awwwards Site of the
   Year 2024 ve Developer Site of the Year; Webby listesinde **[arama]**. Arayüz yazıları bile WebGL'de; metin
   "glitch" efektleri gölgelendiriciyle. **Fikir:** şeridin ipucu yazıları (bölüm adı, drop sayacı) da
   gölgelendiricide bozulup toparlanabilir (drop anında kısa sinyal bozulması).
7. **Lusion v3 — Lusion** · https://www.awwwards.com/sites/lusion-v3 · Awwwards Site of the Year 2023 ve
   Developer Site of the Year **[arama]**. Müzik sitesi değil; fizik hissi veren 3B işçiliğin ölçütü. **Fikir:**
   hareketin "ağırlığı" (yay, sönüm, eylemsizlik) ucuz ama en çok fark edilen kalite işareti.
8. **Intrusion — Voices of Alice — Adoratorio Studio** · https://www.awwwards.com/inspiration/audio-reactive-visual-intrusion-voices-of-alice-2
   · Awwwards ilham öğesi (ödül bilgisi sayfada yok) **[açıldı]**. Ses oynatıcısına bağlı, gölgelendiriciyle
   çizilen sese tepkili görsel. **Fikir:** oynatıcının kendisi görselin parçası; şerit ayrı bir "çubuk"
   değil, sahnenin uzantısı.
9. **50 Years of Charts — Dept Switzerland** · https://www.awwwards.com/inspiration/webgl-timeline-songs-experience
   · Awwwards ilham öğesi **[açıldı]**; zaman çizgisinin nasıl göründüğü sayfada yazmıyor **[doğrulanmadı]**.
   Şarkıların WebGL zaman çizgisi. **Fikir:** zaman çizgisini 3B'de "içinden geçilen" bir yol gibi düşünmek.
10. **Jam3 FWA 100** · https://www.awwwards.com/sites/jam3-fwa-100 · FWA Site of the Day (Nisan 2020)
    **[arama]**. 100. FWA ödülü için yapılmış WebGL deneyimi. **Fikir:** kutlama anı = drop; "100. ödül"
    gibi tek seferlik büyük an için ayrı koreografi.
11. **Throwbacks Music — Bahaa Samir** · https://www.awwwards.com/inspiration/interactive-music-experience-this-is-spotify
    · Awwwards ilham öğesi, ödül bilgisi yok **[açıldı]**. Kaydırmaya bağlı WebGL müzik deneyimi; "boşluk
    tuşunu basılı tut" etkileşimi. **Fikir:** basılı tutunca gerilim biriktiren etkileşim; şeritte sarma
    sırasında drop'un üstünden geçerken "sürtünme" ve küçük önizleme patlaması.

### 1B. Klasik müzikli web deneyleri

12. **The Wilderness Downtown — Chris Milk, Aaron Koblin, Google** · https://docubase.mit.edu/project/the-wilderness-downtown
    · Cannes Lions 2011 Cyber Grand Prix, Grand Clio, SXSW Best of Show **[arama]**. Çocukluk evinin adresini
    yazınca sokak görüntüsünü klibe katan HTML5 müzik videosu. **Fikir:** kişisel veri = duygusal etki;
    şeritte kullanıcının kendi işaretleri (beat/drop işaretleme) patlamada "imza" gibi parlayabilir.
13. **Radiohead "House of Cards" — James Frost, Aaron Koblin** · https://www.aaronkoblin.com/project/house-of-cards/
    **[arama]**. Kamerasız, lidar nokta bulutuyla çekilmiş klip; veri açık ama **CC BY-NC-SA** (ticari değil)
    lisanslı — kullanılamaz. **Fikir:** nokta bulutu + bozulma; drop'ta şeridin noktaları dağılıp yeniden
    toplanır (veri değil, yalnızca ilke).
14. **3 Dreams of Black / ROME — Chris Milk, Google** · https://experiments.withgoogle.com/collection/chrome?tag=WebGL
    **[arama]**. Albüm için tamamen WebGL'de etkileşimli müzik videosu (Google I/O'da gösterildi). **Fikir:**
    bölümler arasında "dünya değiştirme": şeridin dokusu bölüm değişince malzeme değiştirebilir.
15. **ClubberToy — Yannis Gravezas** · https://experiments.withgoogle.com/clubbertoy · Chrome Experiment, Aralık
    2016 **[açıldı]**. "Ritimle sürülen ShaderToy"; Clubber.js müziği gölgelendirici değerlerine çeviriyor
    (eşleme ayrıntısı sayfada yok). **Fikir:** ritmi tek bir sayı değil birkaç bant ve tempo evresi olarak
    vermek — Lyraska'da bu zaten Yönetmen notunda var (`beat_phase`, `bar_phase`).
16. **Chrome Music Lab — Spectrogram** · https://experiments.withgoogle.com/music-lab **[arama]**. Frekansları
    alttan üste, zamanı soldan sağa gösteren canlı spektrogram; açık kaynak. **Fikir:** şeridin dikey ekseni
    enerji yerine "frekans dokusu" olabilir (bas altta, tiz üstte) — drop'ta bas bandı alttan taşar.
17. **Patatap — Jono Brandel, Lullatone** · https://en.wikipedia.org/wiki/Patatap · Japan Media Arts
    Festival seçkisi **[arama]**. Her tuşa bir ses ve bir şekil animasyonu; renk paleti tek vuruşta değişir.
    **Fikir:** "tek vuruş = tek, net, geometrik olay"; drop bir şekil (halka, şerit, yarık) olarak okunmalı.

### 1C. Sahne ve sanat

18. **Ryoji Ikeda — test pattern / datamatics** · https://special.ycam.jp/datamatics/en/testpattern.html ·
    YCAM 2008 **[arama]**. Sesi gerçek zamanlı barkod desenlerine çeviren, saniyede yüzlerce kareye çıkan siyah
    beyaz yerleştirme. **Fikir:** aşırı keskinlik ve kusursuz senkron tek başına "vay be" yaratır. Görünümü
    taklit edilmez; yalnızca "hassas ölçüm aleti" duygusu (bkz. yön 2). Hızlı yanıp sönme güvenli modda yasak.
19. **Max Cooper — Yearning for the Infinite** · https://maxcooper.net/yearning-for-the-infinite-barbican ·
    Barbican 2019 siparişi **[arama]**. Çok yüzeyli projeksiyon, üretken süreçler ve veri eşleme; görselleri
    matematikçi ve veri bilimciler de yapmış. **Fikir:** matematiksel güzellik (sonsuzluk, kesir boyutlu
    desenler) müziğin yapısını görünür kılar; ölçü/bölüm ızgarası bir fraktal gibi iç içe çizilebilir.
20. **Eric Prydz — HOLO** · https://mixmag.net/read/eric-prydz-unveils-stunning-new-holo-tour-footage-news
    **[arama]**. Holografik tül perdeli konser şovu; görseller DJ çalarken canlı tetikleniyor. Bir izleyici
    yorumunda "yıldızlar kayboldu, salon zifiri karanlık; drop anında şiddetli kırmızı lazerler" geçiyor —
    hangi sayfada olduğunu bulamadım **[doğrulanmadı]**. **Fikir:** drop öncesi karartma (vakum), drop'ta tek
    renkli, çizgisel, keskin ışık.
21. **Excision "Paradox" şovu — Resolume blogu** · https://www.resolume.com/blog?page=19 ("Examining the
    Executioner: Excision") **[açıldı]**. Her şarkıya özel, ona zamanlanmış video; DJ şarkıyı seçince video
    kendiliğinden yüklenir; TouchDesigner programı şarkı konumunu ve faderları okuyup ışık ve lazer
    masalarına zaman kodu üretir. **Fikir:** en iyi şovlar "döngü" değil **şarkıya özel zamanlama** kullanır —
    Lyraska bunu şarkı haritasıyla her şarkı için kendiliğinden yapabilir.
22. **Beat Saber — seviye tasarımcısı Freeek (PlayStation Blog)** · https://blog.playstation.com/2019/06/27/how-the-beat-saber-devs-make-their-game-feel-so-fun/
    **[açıldı]**. "Çoğu bölümde bloktan çok ışık olayı var"; "Digital"de 951 blok, 3000'den fazla ışık olayı;
    ışıkların çoğu sözlere elle senkron; yüksek zorlukta ayrı, daha sert ışık. **Fikir:** ışık müziğin
    **notasıdır**, süs değil; drop güven kademesine (güçlü/normal) göre ayrı ışık yoğunluğu.
23. **Beat Saber ışık olay sistemi (resmî belge)** · https://beatsaber.com/documentation/the-group-lighting-event-system/index.html
    **[arama]**. Işık grupları, sabit ve sönen olaylar. Topluluk belgesi: "bomba gelirken ışıklar
    kararmasın, görünmez olur" (https://bsmg.wiki/mapping/basic-lighting). **Fikir:** karartma bile bilgiyi
    gizlememeli; şeritte çalma konumu ve drop işareti karanlıkta bile okunur kalır.

### 1D. Oyunlar: ritim ve "juice"

24. **Thumper — Drool** · https://www.roadtovr.com/thumper-review-playstation-vr-psvr-ps4/ · The Game Awards
    2016 Best VR adayı **[arama]**. "Ritim şiddeti" türü; böcek bir yol boyunca hızla akar, yolun hemen
    önündeki kısmı sabit tutulduğu için "yol sana doğru geliyor" hissi. **Fikir:** çalma konumu sabit, şarkı
    ona doğru aksın (kaydıran şerit kipi); drop "yaklaşan bir duvar" gibi görünür.
25. **Tetris Effect — Tetsuya Mizuguchi** · https://www.pcgamer.com/japan-week-mizuguchi-on-the-magic-of-tetris-effect
    · Game Critics Awards 2018 Best VR/AR; SXSW Excellence in Musical Score; BAFTA adaylıkları **[arama]**.
    Sinestezi: her hamle bir nota, sahneler oyuncunun başarısına göre değişiyor. **Fikir:** görsel ve ses tek
    bir olaydır; şeritteki her ölçü başı küçük bir "nota ışığı" yakar.
26. **Rez Infinite — Area X** · https://uploadvr.com/first-ever-game-awards-rez-pokemon/ · The Game Awards
    2016 Best VR Game **[arama]**. Parçacıklardan kurulu, serbest uçulan bölüm; "sinestezi yolculuğu".
    **Fikir:** parçacıklar dağınıkken müzik toplandıkça biçim kazanır — build-up boyunca parçacıklar drop
    noktasında toplanır.
27. **Audiosurf** · https://igf.com/audiosurf · IGF 2008 ödülleri **[arama]** (ödül ayrıntısı
    **[doğrulanmadı]**). Şarkı önceden analiz edilir; sakin bölüm yokuş yukarı ve yavaş, yoğun bölüm yokuş aşağı
    ve trafikli bir yol olur. **Fikir:** enerji eğrisi yalnızca yükseklik değil **eğim ve hız**: yoğun bölümde
    şeridin dokusu daha hızlı akar.
28. **"Juice it or Lose it" — Martin Jonasson, Petri Purho (GDC/Nordic Game 2012)** · https://en.wikipedia.org/wiki/Game_feel
    **[arama]**. Sıradan bir tuğla kırma oyununa parlama, sarsıntı, uçan yazı, ses ve parçacık eklenince
    "anında eğlenceli" hâle gelir. Bir rehber: "tatmin edici bir vuruş ~100 ms içinde 5–8 küçük tepkidir";
    aşırısı mide bulandırır, kapatılabilir olmalı (https://eastondev.com/blog/en/posts/dev/20260521-game-feedback-feel/,
    sayısal iddialar **[doğrulanmadı]**). **Fikir:** drop'ta tek efekt değil, küçük efektlerden bir **akor**.
29. **"The Art of Screenshake" — Jan Willem Nijman (Vlambeer, 2013)** · https://www.youtube.com/watch?v=AJdEqssNZ-U
    (video açılmadı **[arama]**). Basit bir nişancı oyununa adım adım: daha büyük patlama, kalıcılık için duman,
    yavaşlatma. **Fikir:** "kalıcılık" — drop geçtikten sonra şeritte yanık izi kalsın.
30. **Masahiro Sakurai — hit stop videoları** · https://www.gonintendo.com/contents/13581-sakurai-s-latest-game-dev-video-features-8-hit-stop-techniques
    **[arama]**. Vuruş anında birkaç kare donma; doğru zamanlama vurgulanıyor; sekiz farklı hit stop tekniği.
    **Fikir:** drop'un ilk 60–120 ms'inde şeridin akışı donsun, sonra yayla fırlasın **[çıkarım: süre]**.

### 1E. Görselleştirici programlar ve DJ dalgası

31. **MilkDrop — Ryan Geiss** · https://www.geisswerks.com/milkdrop/milkdrop_preset_authoring.html **[arama]**.
    Önceki karenin bükülerek yeniden çizildiği görsel geri besleme döngüsü; kare başı ve piksel başı
    denklemler, warp ve composite gölgelendiricileri. **Fikir:** geri besleme izi; drop'ta şeridin ışığı
    "geçmiş kareler" boyunca yukarı doğru tüter.
32. **Plane9** · https://betanews.com/article/plane9-is-a-fun-music-visualizer-and-screensaver **[arama]**.
    Arka plan, ön plan ve son işlem sahnelerini çalışırken birleştiren (on binlerce bileşim), geçiş sahneleri
    olan görselleştirici; 2016'dan beri güncellenmiyor. **Fikir:** katmanlı kurgu — atmosfer/ritim/doku
    katmanları ayrı seçilip birleşebilir (Yönetmen'in üç katmanıyla aynı fikir).
33. **Magic Music Visuals** · https://magicmusicvisuals.com/ **[arama]**. Modül bağlamalı, sahneli VJ ve klip
    yazılımı; "global parametreler" bütün sahneleri birlikte sürer. **Fikir:** tek bir "drop gerilimi" değeri
    bütün efektleri birlikte sürsün; efektler ayrı ayrı tetiklenmesin.
34. **DJ yazılımlarında renkli dalga (genel ilke; Serato belgesi)** · https://support.serato.com/hc/en-us/articles/224969307-Main-Waveform-Display
    **[arama]**. Dalga frekansa göre renklenir: kırmızı bas, yeşil orta, mavi tiz; ayrıca üç bandı üst üste
    gösteren görünüm. **Fikir:** renk = içerik bilgisi; şeritte bölüm rengine ek olarak bas yoğunluğu sıcak,
    tiz yoğunluğu soğuk bir ışıltı olabilir. (Görünüm kopyalanmaz; yalnızca "renk bilgi taşır" ilkesi.)
35. **SoundCloud — zamanlı yorumlar** · https://developers.soundcloud.com/blog/rich-media-using-timed-comments
    **[arama]**. Yorumlar dalganın üstünde, zamanına denk gelen yatay konumda; "Wave Raid" deneyi bu zaman
    damgalarıyla görsel sürer. **Fikir:** şeridin üstünde olaylar (drop, nakarat, kullanıcı işareti) yerinde
    duran küçük nesneler; çalma konumu onlara çarptığında olay "çalışır".

### 1F. Bilim: drop neden etkiler?

36. **Solberg ve Dibben (2019), Music Perception 36(4)** · https://eprints.whiterose.ac.uk/145911/ **[açıldı,
    PDF]**. 24 dinleyici; drop bölümleri deri iletkenliğinde anlamlı olarak daha yüksek tepki verdi. Drop
    parçalarının ortak özellikleri: **U biçimli ses düzeyi** (breakdown'da ani düşüş, build-up'ta tırmanış,
    drop'ta en yüksek), frekans aralığında büyük değişim, **bas ve kick'in ani çekilip geri gelmesi**,
    drop'a doğru **yükselen**, drop'u inen bir sesle işaretleyen efektler. **Fikir:** görsel de aynı U'yu
    çizsin: breakdown'da şerit söner ve incelir, build-up'ta gerilir ve tırmanır, drop'ta taşar.
37. **Kent Üniversitesi — "Building the anticipation" (Javadi ve ark.)** · https://kar.kent.ac.uk/106400/2/Building%20the%20anticipation_Javadi_AAM.pdf
    **[arama]**. Build-up'ta gerilim artıyor, EEG'de build-up ve drop'ta farklı beyin bölgeleri etkin; ama
    "daha çok gerilim daha çok zevk demek değil" bulgusu da var. **Fikir:** gerilimi abartmak değil,
    **doğru anda bırakmak** önemli; Lyraska drop anını bildiği için bırakışı kare kare doğru yapabilir.

### 1G. Teknikler

38. **LearnOpenGL — Physically Based Bloom** · https://learnopengl.com/Guest-Articles/2022/Phys.-Based-Bloom
    **[açıldı]**. Eşiksiz bloom: 5–6 kademe küçültme (13 örnekli çekirdek), 3×3 çadır süzgeçle büyütme ve
    toplama, sonuç `mix(sahne, bloom, ~0,04)`; büyük çekirdekten "on kat daha hızlı". **Fikir:** gerçek bloom
    çok geçişlidir; şeritte ya küçük bir zincir ya da analitik hâle (bkz. 3. bölüm).
39. **Jorge Jimenez — Next Generation Post Processing in Call of Duty: Advanced Warfare (SIGGRAPH 2014)** ·
    https://www.iryoku.com/next-generation-post-processing-in-call-of-duty-advanced-warfare/ **[arama]**.
    Piramit biçimli bloom süzgeci; zamansal kararlılık ve "ateş böceği" (tek parlak piksel titremesi)
    bastırma. **Fikir:** parlak kıvılcımların titrememesi; güvenli modda da önemli.
40. **Masaki Kawase — Subtle Anamorphic Lens Effects (SIGGRAPH 2015)** · https://www.siliconstudio.co.jp/rd/presentations/files/siggraph2015/08_SubtleAnamorphicLensEffects_S2015_Kawase_EN.pdf
    **[arama]**. Anamorfik merceğin imzası: yatay ışık çizgileri, yatay basık bokeh, yatay renk sapması.
    **Fikir:** şerit zaten yatay; drop'un ışığı tüm genişliğe yayılan ince bir yatay çizgi olur.
41. **Bridson, Hourihan, Nordenstam — Curl-Noise for Procedural Fluid Flow (SIGGRAPH 2007)** ·
    https://doi.org/10.1145/1239451.1239497 **[arama]**. Gürültünün rotasyoneli (curl) ile sıkışmayan, gerçek
    sıvı gibi görünen hız alanı; simülasyonsuz, ucuz. **Fikir:** şeridin üstünde tüten duman/ışık
    parçacıkları sıvı gibi kıvrılsın; drop'ta alan şiddetlenir.
42. **Inigo Quilez — Distance functions** · https://iquilezles.org/articles/distfunctions/ ve
    https://iquilezles.org/articles/raymarchingdf/ **[arama]**. İşaretli uzaklık fonksiyonları (SDF), yumuşak
    birleştirme (smin), ışın yürütme. **Fikir:** şeridin bütün şekilleri (tel, halka, drop işareti) SDF ile;
    hâle ve parlama SDF'ten bedavaya çıkar.
43. **Geeks3D — 2D Shockwave Post Processing Filter (GLSL)** · https://geeks3d.com/20091116/shader-library-2d-shockwave-post-processing-filter-glsl
    **[açıldı]**. Merkezden genişleyen halka: halkanın içindeki pikselin örnek noktası merkez yönünde
    `fark · (1 − |fark·x|^y)` kadar itilir. **Fikir:** drop şok dalgasının doğrudan tarifi (3. bölüm, efekt 2).
44. **WebGL2 GPU parçacıkları (transform feedback) — gpfault** · https://gpfault.net/posts/webgl2-particles.txt.html
    **[arama]**. WebGL2'de hesaplama gölgelendiricisi yok; parçacık durumu transform feedback ya da çift
    doku (ping-pong) ile GPU'da güncellenir. Codrops'un parçacık dersi de FBO parçacıkları kullanıyor
    (https://tympanus.net/codrops/2023/12/19/creating-audio-reactive-visuals-with-dynamic-particles-in-three-js/,
    sayfa 403 verdi **[arama]**). **Fikir:** binlerce parçacık gerekiyorsa ayrı geçiş; yüzlercesi tek geçişte
    yeter.
45. **Shadertoy (SIGGRAPH 2013, Jeremias-Vila ve Quilez)** · https://history.siggraph.org/experience/shadertoy-live-coding-for-reactive-shaders-by-jeremias-vila-and-quilez
    **[arama]**. Müziğe, videoya, kameraya tepki veren canlı kodlanan gölgelendiriciler; ses frekansları
    gölgelendiriciye doku olarak verilir. **Lisans uyarısı:** Shadertoy'daki kodların varsayılan lisansı CC
    BY-NC-SA 3.0'dır (https://godotshaders.com/shader-license/shadertoy_port/ **[arama]**) — ticari olmayan
    şartı proje kuralına aykırı; **hiçbir Shadertoy kodu kopyalanmaz**, yalnızca fikir. (En beğenilenler
    listesini sayfa 403 verdiği için doğrulayamadım.)

Ek olarak taranıp kullanılmayanlar: Codrops Shader Park dersi
(https://tympanus.net/codrops/2023/02/07/audio-reactive-shaders-with-three-js-and-shader-park/), Codrops GSAP'lı
3B görselleştirici (https://tympanus.net/codrops/?p=95714), Codrops bozulma efektleri
(https://tympanus.net/codrops/2018/04/10/webgl-distortion-hover-effects/) **[arama]**: hepsi "küre/parçacık +
ses seviyesi" kalıbında; şeride yeni bir şey katmıyor.

---

## 2. "Vay be" etkisinin ortak ilkeleri (10)

1. **Önceden göster, sonra ver (beklenti → bırakış).** Thumper yolu önünde gösterir, Beat Saber ışığı nota
   gibi yazar, Rez dağınık parçacıkları müzik toplandıkça birleştirir. Şeritte: build-up boyunca çalma
   konumundan drop'a doğru yanan bir **fitil**; fitil drop'a tam drop anında varır.
2. **Patlamadan önce vakum.** Solberg ve Dibben'in U biçimi; HOLO'da (doğrulanmadı) karanlıktan sonra kırmızı
   lazer. Şeritte: drop'tan önceki son yarım ölçüde renk doygunluğu düşer, tel incelir, hâle içe çekilir;
   drop'ta hepsi birden geri gelir. Zıtlık, mutlak parlaklıktan güçlüdür.
3. **Akor gibi tepki: aynı anda 5–8 küçük olay.** Juice it or Lose it: parlama + sarsıntı + parçacık + renk +
   biçim aynı ~100 ms'de. Şeritte drop = halka + yatay ışık çizgisi + kıvılcım + renk dalgası + hafif sarsıntı
   - kısa donma.
4. **Zamanla oyna.** Sakurai'nin hit stop'u, Nijman'ın yavaşlatması. Şeritte: drop'tan hemen önce akış
   yavaşlar (nefes tutma), drop'ta 1–2 kare donar, sonra yayla fırlar.
5. **Kademe ve tasarruf.** Beat Saber zorluğa göre ayrı ışık yazar; rehberler "her adıma sarsıntı koyma"
   diyor. Şeritte: güçlü drop tam akor, normal drop yarım akor, ölçü başı yalnızca küçük nota ışığı. Her şey
   patlarsa hiçbir şey patlamaz.
6. **Biçimi müzik versin.** Audiosurf'te yolun eğimi şarkıdan, TRACK'te ortam şarkıdan. Şeritte enerji
   eğrisi yalnızca yükseklik değil; akış hızı, doku sıklığı ve sıcaklık da enerjiden.
7. **Işık gerçek ışık gibi davransın.** Bloom (LearnOpenGL, Jimenez), anamorfik çizgi (Kawase): parlak şey
   çevresine taşar, beyaza doğru yanar (renk değil ton eşleme). Şeritte: drop ışığının çekirdeği beyaza
   yakın, kenarı bölüm renginde.
8. **Fiziksel his.** Curl gürültüsü (Bridson) sıvı gibi, parçacıklara yerçekimi ve sürtünme, yaylı hareket
   (Lusion'un işçiliği). Şeritte: kıvılcımlar yukarı fırlayıp yavaşlar ve düşer; tel yay gibi titreşip söner.
9. **Tek motif, kusursuz işçilik.** Bon Iver'in yalnızca "i"leri, Chiara Luzzana'nın tek küresi, Ikeda'nın
   siyah-beyazı. Şeritte dört yön de kalabalıklaşmaya meyilli **[çıkarım]**: bir ana motif seçilip efektler
   onun dilinde konuşmalı (neon yönünde her şey ışık tüpü, aurora yönünde her şey perde).
10. **Kalıcılık ve hafıza.** MilkDrop'un geri beslemesi, Nijman'ın dumanı, SoundCloud'un yerinde duran
    yorumları. Şeritte: geçilen drop'un yerinde hafif bir **yanık izi** ya da kor kalır; şarkının "olmuş"
    kısmı "olacak" kısmından görsel olarak ayrışır.

---

## 3. Drop patlaması için efekt fikirleri (12)

Varsayımlar **[çıkarım]**: şeridin tuvali yaklaşık 1920 × 250 CSS pikseli (şerit + üstte 180 px taşma payı;
`GL_OVERFLOW` değerinden), yani tam 1080p'nin ~%23'ü. Arkadaki sahne de aynı ekran kartını kullanıyor; şeride
kare başına ~1–2 ms pay düşer. Maliyet kademeleri piksel başı ek işleme göre: **düşük** (birkaç düzine
işlem; hiç zorlamaz), **orta** (yüzlerce; sorun olmaz ama ölçülmeli), **yüksek** (döngü veya çok örnek;
sınırlanmazsa zorlayabilir). Tek parça gölgelendiricide önceki kare yok; ekrandaki görüntüyü "bozmak" yerine
şekil fonksiyonuna verilen koordinat bozulur (alan bükme). Hepsi şarkı haritasındaki drop zamanına ve
Yönetmen'in `anticipation`/`release` değerlerine bağlanır; drop'un güçlü/normal kademesi genliği belirler.

**Güvenli mod ortak kuralı:** parlaklık artışı hız sınırlı (`stripLight.ts` mantığı), saniyede ≤ 1 nabız;
aşağıdaki her efektte ayrıca bir cümle var. "Animasyonları azalt" açıkken sarsıntı, donma, yavaşlatma ve
hızlı hareket kapanır.

### E1. Emme ve patlama (implosion → explosion)

- **Görünen:** drop'tan önceki son ölçüde şeridin dokusu, ışığı ve parçacıkları drop noktasına doğru
  çekilir (karadelik gibi); drop'ta her şey aynı noktadan dışarı fırlar.
- **His:** nefes tutma ve bırakma; "bir şey geliyor" duygusu kesinleşir.
- **Nasıl:** `uv' = uv + yön(uv→drop) · çekim(t)`; `çekim` build-up'ın son ölçüsünde `pow(ilerleme, 3)` ile
  artar, drop'ta işaret değiştirip (dışa itme) üstel olarak söner. Tek bir vektör toplama.
- **Maliyet:** düşük.
- **Güvenli mod:** yalnızca biçim hareket eder, parlaklık değişmez; çekim genliği yarıya iner.

### E2. Şok dalgası halkası ve kırılma

- **Görünen:** drop noktasından genişleyen bir halka; halkanın içinden geçen tel ve doku cam arkasından
  bakılıyormuş gibi bükülür; halka şeridin üstündeki taşma payına da taşar (yarım daire).
- **His:** ses dalgasının "görünür" olması; fiziksel çarpma.
- **Nasıl:** Geeks3D formülü (kaynak 43): `d = uzunluk(uv − merkez)`, `fark = d − yarıçap(t)`;
  `|fark| < genişlik` ise `uv += normalize(uv − merkez) · fark · (1 − |fark·x|^y)`. Şerit en-boy oranı
  düzeltilmeli (yatayda elips değil daire görünsün). Halkanın kendisine ince bir parlak kenar eklenebilir.
- **Maliyet:** düşük (bir uzaklık, bir `pow`).
- **Güvenli mod:** halkanın parlak kenarı çizilmez, yalnızca kırılma kalır ve halka yavaş (≥ 1 sn) genişler.

### E3. Anamorfik yatay ışık çizgisi

- **Görünen:** drop anında drop noktasından sola ve sağa, şeridin bütün genişliğine yayılan ince, mavimsi
  beyaz bir ışık çizgisi; ortası kalın ve beyaz, uçları incelir ve bölüm rengine döner.
- **His:** sinema; "ekran yarıldı".
- **Nasıl:** bulanıklık gerekmez, analitik: `ışık = exp(−|dy|·k_y) · exp(−|dx|·k_x(t))`; `k_x` drop'ta
  büyükten küçüğe iner (çizgi uzar), sonra genlik söner. İkinci, daha geniş ve sönük bir kopya hâle verir.
  Ton eşleme (ör. `1 − exp(−x)`) ile çekirdek beyaza "yanar".
- **Maliyet:** düşük.
- **Güvenli mod:** çizgi patlamaz; ~1 sn'de açılır, tepe parlaklığı sınırlı, tekrar en erken 1 sn sonra.

### E4. Hit stop ve yavaşlatma (zaman bükme)

- **Görünen:** build-up'ın son yarım ölçüsünde şeridin akışı, kıvılcımlar ve dalga yavaşlar (%100 → %30);
  drop anında 60–120 ms tamamen donar; sonra %150 hızla fırlayıp yayla normale döner.
- **His:** "zaman durdu" — drop'un ağırlığı. Oyunlarda vuruşu hissettiren ana araç.
- **Nasıl:** gölgelendiriciye giden sahne saati (`uTime`) gerçek saatten ayrılır: `sahneSaati += dt ·
hız(t)`; hız eğrisi şarkı haritasındaki drop zamanından CPU'da hesaplanır. **Ses ve çalma konumu asla
  donmaz**; yalnızca dokunun saati. Gölgelendiriciye maliyeti yok.
- **Maliyet:** sıfır.
- **Güvenli mod:** donma ve fırlama kapanır, yalnızca hafif yavaşlama kalır; "animasyonları azalt"ta tamamen
  kapalı.

### E5. Renk dalgası: gri vakumdan renk seline

- **Görünen:** drop'tan önceki son ölçüde şeridin rengi grileşir (doygunluk düşer); drop'ta drop noktasından
  iki yana doğru bir **renk cephesi** ilerler, geçtiği yer bölümün renginde, hatta biraz fazla doygun yanar.
- **His:** siyah-beyaz filmin renklenmesi; nakaratın "açılması".
- **Nasıl:** `doygunluk = mix(0,15, 1,3, smoothstep(cephe − w, cephe, |x − x_drop|))`; cephe konumu
  `hız · (t − t_drop)`. Rengi luma ile gri arasında karıştırmak tek satır.
- **Maliyet:** düşük.
- **Güvenli mod:** cephe yavaş ilerler, aşırı doygunluk yok; parlaklık değişmez, yalnızca renk değişir (en
  güvenli efektlerden biri).

### E6. Kıvılcım fışkırması (tek geçişte parçacık)

- **Görünen:** drop noktasından yukarı doğru yüzlerce kıvılcım fışkırır, taşma payında yavaşlar, döner,
  söner; birkaçı yerçekimiyle şeride geri düşüp küçük kor bırakır.
- **His:** maddi patlama; havai fişek.
- **Nasıl (iki yol):**
  1. **Analitik:** her parçacığın yolu kapalı formülle: `p(t) = p0 + v·t + ½·g·t²`, `v` tohumlu rastgele
     (`hash(i)`). Piksel, sınırlı bir döngüyle (ör. 48 parçacık, sabit sınırlı `for`) uzaklığa göre parlak
     nokta toplar. Hesap yalnızca drop'tan sonraki ~1,5 sn ve drop'un çevresindeki kutuda yapılır; kutu dışında
     döngü hiç çalışmaz.
  2. **Izgara hücresi:** ekran hücrelere bölünür, her hücrede en fazla bir kıvılcım; piksel yalnızca kendi ve
     komşu hücrelere bakar (3×3 = 9 deneme). Döngü sabit küçük, binlerce kıvılcım görünür.
- **Maliyet:** yol 1 orta–yüksek (döngü × kutudaki piksel), yol 2 orta. Kutu sınırı şart.
- **Güvenli mod:** kıvılcım sayısı ve parlaklığı düşer, yavaş süzülen kar/toz gibi davranır; ani beyaz
  noktalar yok.

### E7. Renk sapması (kromatik ayrışma) darbesi

- **Görünen:** drop anında şeridin ışıklı kenarları kırmızı, yeşil ve mavi olarak drop noktasından dışa doğru
  ayrışır, 200–300 ms'de yeniden birleşir.
- **His:** "mercek zorlandı", sinyal taşıyor; dijital şiddet.
- **Nasıl:** ışık alanı üç kez, merkezden dışa doğru üç farklı ölçekte değerlendirilir: `R = alan(uv·(1+s))`,
  `G = alan(uv)`, `B = alan(uv·(1−s))`. Pahalı olduğu için yalnızca **hâle/parlama terimine** uygulanır, ana
  şekle değil; `s` drop'ta tepe yapıp üstel söner.
- **Maliyet:** orta (ışık terimi 3×); bütün sahneye uygulanırsa yüksek.
- **Güvenli mod:** kapalı (hızlı renk ayrışması kırmızı parlamayı tetikleyebilir).

### E8. Sarsıntı ve yaylı esneme (squash & stretch)

- **Görünen:** drop'ta şerit kısa bir an dikeyde basılır (squash), sonra taşma payına doğru uzar (stretch)
  ve sönümlü bir yayla oturur; aynı anda birkaç piksellik sarsıntı.
- **His:** darbe gövdeye iniyor; "yere çarptı".
- **Nasıl:** sarsıntı için oyunlarda yaygın "travma" modeli: `ofset = maks · travma² · gürültü(t·f)`, travma
  drop'ta 1'e çıkar, doğrusal azalır **[çıkarım: kaynak açılmadı]**. Esneme `ölçekY = 1 + A·e^(−ζt)·sin(ωt)`.
  İkisi de yalnızca `uv`'ye eklenir. Sarsıntı yalnızca şeridi ve taşma payını oynatır, arayüz yazılarını
  değil (okunabilirlik).
- **Maliyet:** sıfıra yakın.
- **Güvenli mod:** sarsıntı kapalı, yalnızca yumuşak esneme; "animasyonları azalt"ta ikisi de kapalı.

### E9. Fitil ve geri sayım (beklentinin kendisi)

- **Görünen:** build-up başladığında çalma konumundan sıradaki drop'a doğru şeridin üstünde yanan bir fitil
  belirir; kıvılcım saçarak drop'a ilerler, hızı müzikle (ölçü başlarında küçük sıçramalar) artar; drop
  noktasına **tam drop anında** varır ve patlamayı tetikler.
- **His:** kaçınılmazlık; izleyen kişi drop'u "bekler", geldiğinde zihni hazırdır (en büyük "vay be"
  çoğu zaman beklenen şeyin tam zamanında gelmesidir).
- **Nasıl:** fitil ucunun konumu `x = mix(x_baş, x_drop, eğri(ilerleme))`; tek bir SDF çizgi parçası + ucuna
  E6'nın küçük bir kopyası. Build-up başlangıcı şarkı haritasındaki bölüm ve drop zamanlarından.
- **Maliyet:** düşük.
- **Güvenli mod:** fitil yanar ama kıvılcım saçmaz; sabit, yumuşak bir ışık olarak ilerler.

### E10. Fay çatlağı ve kor

- **Görünen:** drop'ta şeridin yüzeyi drop noktasından iki yana çatlar; çatlakların içinden sıcak ışık
  (kor, magma) sızar; çatlaklar birkaç saniyede kararır ama iz olarak kalır.
- **His:** zemin yarıldı; drop gerçekten bir şeyi kırdı. Kalıcılık ilkesi (ilke 10).
- **Nasıl:** 2B Voronoi (hücre gürültüsü) kenar uzaklığı: `kenar = F2 − F1`; çatlak `kenar < eşik(t, x)`,
  eşik drop noktasından uzaklaştıkça zamanla açılır. Kor rengi siyah cisim ışıması eğrisinden (koyu kırmızı →
  turuncu → sarı-beyaz), sıcaklık zamanla düşer.
- **Maliyet:** orta (3×3 hücre araması).
- **Güvenli mod:** çatlak yavaş açılır, kor sönük kalır; parlaklık tepe yapmaz.

### E11. Işık hâlesi ve "yanma" (tek geçişte bloom)

- **Görünen:** drop'ta şeridin teli bir an aşırı parlak yanar; çevresine geniş, yumuşak bir hâle yayılır,
  hâle taşma payında yukarı doğru tüter.
- **His:** gerçek ışık; sahne LED'i.
- **Nasıl:** bulanıklık yerine SDF'ten analitik hâle: `ışık = A / (1 + (d/r)²)` ya da `exp(−d/r)`; iki ya da
  üç farklı `r` toplanır (dar çekirdek + geniş hâle). Sonuçta ton eşleme. Gerçek bloom istenirse
  LearnOpenGL zinciri (kaynak 38) şerit boyutunda 4–5 küçük geçiş — tek geçişin dışına çıkar ama küçük
  dokularda ucuzdur.
- **Maliyet:** analitik düşük; çok geçişli zincir orta.
- **Güvenli mod:** hâle sabit tutulur, drop'ta yalnızca yavaşça (≥ 1 sn) genişler.

### E12. Geri besleme izi (duman/ışık kuyruğu)

- **Görünen:** drop'tan sonra şeridin ışığı yukarı doğru, sıvı gibi kıvrılarak tüten bir iz bırakır
  (MilkDrop'un geri beslemesi gibi ama şeride sınırlı).
- **His:** sahnede duman makinesi; patlamanın "havada kalması".
- **Nasıl:** tek geçiş yetmez: şerit boyutunda iki dokuyla çift tampon (ping-pong). Her karede önceki doku
  curl gürültüsüyle (kaynak 41) hafifçe yukarı kaydırılıp `×0,95` söndürülerek okunur, üstüne yeni kare
  eklenir. Doku yarım çözünürlükte tutulursa ucuz.
- **Maliyet:** orta (bir ek geçiş, bir doku okuma; şerit küçük olduğu için tam ekrandan ~4× ucuz
  **[çıkarım]**).
- **Güvenli mod:** iz kısa ve sönük; parlak iz birikmez (sönüm katsayısı daha düşük).

**Önerilen drop "akoru" [çıkarım]:** güçlü drop = E9 (fitil) → E1 (emme) + E4 (yavaşlama) → drop anında E4
(donma) + E2 (halka) + E3 (yatay çizgi) + E6 (kıvılcım) + E5 (renk dalgası) + E8 (esneme) → sonrasında E10
ya da E12 (iz). Normal drop = E2 + E5 + küçük E6. Ölçü başı = yalnızca telde küçük bir nota ışığı.

---

## 4. Dört yönün dışında yeni yönler (5)

Mevcut: neon ışık, 3B canlı dalga, yıldız tozu, aurora. Aşağıdakiler bunlardan biçim olarak ayrışır.

### Y1. Sahne ışık tavanı

- **Tarif:** şeridin üstündeki 180 px taşma payında, şeridin bütün genişliği boyunca dizilmiş görünmez
  "ışık başlıkları" var; her biri yukarıdan aşağı (ya da şeritten yukarı) hacimli bir ışık konisi atar.
  Sakin bölümde birkaç koni yavaşça salınır; build-up'ta koniler drop noktasına doğru döner ve toplanır;
  drop'ta hepsi birden yelpaze gibi açılır, ölçü başlarında yön değiştirir. Koni renkleri bölüm renginden.
- **Neden çarpıcı:** festival sahnesinin dili (Beat Saber'ın "bloktan çok ışık olayı", Excision ve HOLO'nun
  şarkıya özel ışığı) ama 60 px'lik bir şeritte; izleyen kişi ekranın altında küçük bir konser görür.
  Koniler analitik (açıya göre `smoothstep` + uzaklığa göre sönüm), sis için düşük frekanslı gürültü: ucuz.
- **Güvenli mod:** koniler yavaş döner, toplu yanıp sönme yok, drop'ta açılma ≥ 1 sn sürer.

### Y2. Fosfor ışını (osiloskop)

- **Tarif:** şerit eski bir ölçüm aletinin ekranı: koyu yeşil ya da kehribar fosfor, ince ızgara, ekranı
  tarayan tek bir parlak ışın. Enerji eğrisi ışının çizdiği iz; geçilen kısım fosfor gibi yavaş söner
  (kalıcılık), gelecek kısım soluk bir "öngörü izi". Drop'ta ışın aşırı yüklenir: iz kalınlaşır, yatayda
  taşar, kısa süre Lissajous düğümleri çizer, sonra toparlanır.
- **Neden çarpıcı:** Lyraska'nın nostalji çizgisine (VU ibreleri, araba teybi) uyar; Ikeda'nın "hassas
  alet" duygusunu taklit etmeden verir; tek renkle bile çok güzel görünür (ilke 9). Işının çekirdek/hâle
  ayrımı tam SDF + analitik hâle işi: ucuz. Tasarım özgün çizilir, hiçbir cihaz markası ya da modeli
  andırılmaz.
- **Güvenli mod:** ışın parlaklığı sabit, aşırı yük yalnızca kalınlık ve biçim olarak görünür.

### Y3. Erimiş metal / döküm

- **Tarif:** şeridin içi bir döküm kanalı; enerji eğrisi kanaldaki erimiş metalin yüksekliği. Sakin bölüm
  koyu kızıl ve ağır akar, yoğun bölüm turuncu-sarı ve hızlı; build-up'ta metal ısınır (renk sıcaklığı
  beyaza tırmanır, yüzeyde ısı titremesi artar); drop'ta metal sıçrar: damlalar taşma payına fırlar,
  soğuyup karararak düşer, kanalın kenarında kor kalır.
- **Neden çarpıcı:** siyah cisim ışıması renkleri gözün "sıcak" diye okuduğu fiziksel bir palet; ısınma
  build-up'ın doğal görsel karşılığı (U biçimi). Malzeme hissi güçlü; diğer dört yönün hepsi "ışık", bu
  "madde".
- **Güvenli mod:** sıcaklık yavaş değişir, sıçrama yok, yalnızca yüzey dalgalanması.

### Y4. Yerçekimi merceği

- **Tarif:** şeridin arkasında ince bir ızgara ya da yıldız alanı; her drop bir "kütle". Drop'lar uzaktayken
  hafif, yaklaştıkça artan bir bükülme yaratır: ızgara ve tel drop'un çevresinde kıvrılır (kütleçekim
  merceği). Çalma konumu drop'a yaklaştıkça "düşer" gibi hızlanır; drop anında kütle bir ışık halkası
  saçarak buharlaşır ve ızgara düzelir (E2'nin doğal hâli).
- **Neden çarpıcı:** şarkıyı önceden bilmek doğrudan görünür: gelecek drop'lar şeridi **şimdiden** büker.
  Güçlü drop daha büyük kütle — kademe kendiliğinden okunur. Teknik olarak yalnızca alan bükme (drop
  başına `1/d²` sapma): drop sayısı az olduğu için ucuz.
- **Güvenli mod:** bükülme kalır (bilgi taşıyor), drop'taki ışık halkası çizilmez, düzelme yavaş.

### Y5. Fay hattı / sismograf

- **Tarif:** şerit bir yer kesiti: katmanlar (bölümler) farklı tonlarda kayaç; enerji eğrisi üstte bir
  sismograf iğnesinin çizdiği titrek çizgi. Ölçü başlarında iğne küçük sıçrar. Build-up'ta derinden bir
  uğultu: katmanlar mikroskobik titrer, iğnenin genliği artar. Drop'ta deprem: fay çatlağı (E10) yüzeyi
  yarar, katmanlar kayar, iğne kâğıdın dışına taşar.
- **Neden çarpıcı:** "bas hissi" doğrudan "yer sarsıntısı"na eşlenir; drop gerçekten fiziksel bir olay gibi
  okunur. Kalıcılık: geçilen drop'ların yerinde çatlak izi kalır, şarkının harita gibi okunması güçlenir.
- **Güvenli mod:** sarsıntı yok, iğne genliği sınırlı, çatlak yavaş açılır.

---

## 5. Kısıtlar

- **Marka yok:** hiçbir marka adı, logosu, yazı tipi, renk düzeni ya da cihaz görünümü kopyalanmaz;
  özellikle Pioneer ve onun ürünleri, ayrıca bu belgede adı geçen hiçbir şirket, sanatçı ya da oyunun
  görünümü. Yukarıdaki kaynaklardan yalnızca **ilke** alınır (beklenti, zıtlık, zaman bükme, kademe). DJ
  yazılımlarından yalnızca "renk frekans bilgisi taşır" genel ilkesi.
- **Lisans:** Shadertoy kodları (varsayılan CC BY-NC-SA 3.0), "House of Cards" verisi (CC BY-NC-SA) ve ticari
  olmayan lisanslı her şey proje kuralına göre alınamaz. Bütün gölgelendirici kodu sıfırdan, özgün yazılır.
  Formüller (şok dalgası, curl gürültüsü, SDF, bloom zinciri) genel matematik bilgisidir; kod kopyalanmaz.
- **Çevrimdışı:** uzak kaynak, CDN, yazı tipi indirme yok. Bütün dokular gölgelendiricide üretilir
  (gürültü, Voronoi, SDF); gerekirse küçük dokular programla birlikte paketlenir.
- **Epilepsi güvenli modu:** saniyede ≤ 1 parlama; parlaklık hız sınırlı. Her efektin güvenli mod
  karşılığı 3. ve 4. bölümde. Genel yol: güvenli modda drop **parlaklık** ile değil **biçim, renk tonu ve
  hareket** ile anlatılır (E1, E2'nin kırılması, E5, Y4'ün bükülmesi parlaklık değiştirmeden çalışır).
  Kırmızıya kayan hızlı değişim (E7) güvenli modda tamamen kapalı.
- **Animasyonları azalt:** sarsıntı (E8), donma/yavaşlatma (E4), hızlı akış kapanır; şerit durağan ama
  bilgili kalır.
- **Okunabilirlik:** çalma konumu, drop işareti ve sarma her efekt sırasında okunur kalır (Beat Saber
  topluluğunun "karartma bilgiyi gizlemesin" uyarısı); sarsıntı arayüz yazılarına uygulanmaz.
- **Performans [çıkarım]:** şerit tuvali tam ekranın ~%23'ü; düşük ve orta maliyetli efektler 1080p dahili
  ekran kartında rahat sığar. Döngülü parçacık (E6 yol 1) ve üç örnekli renk sapması (E7) mutlaka bir
  sınır kutusuyla ve yalnızca drop'tan sonraki birkaç saniyede çalışmalı; geri besleme (E12) ve gerçek
  bloom zinciri (E11) ek geçiş ister. Bunlar ölçülmeden birleştirilmemeli (`check:scenes` kare süreleri).
