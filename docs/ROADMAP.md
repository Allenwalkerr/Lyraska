# Lyraska — Yol haritası

Görselleri şarkıyı önceden bilen, tamamen çevrimdışı çalışan Windows müzik çalar.
**Çıkış (v1.0): Faz 8 bittikten sonra** (proje sahibinin kararı, 6 Kasım 2026; önce Faz 7'nin sonuydu): sıra Faz 7 →
Sahneler v2 → Faz 8 (gerçek bilgisayar karnesi, en son). v1.0'ın ölçülebilir çıtası Faz 8'den sonra yazılır.

## Kalite hedefleri

| Hedef                  | Ölçüt                            |
| ---------------------- | -------------------------------- |
| Beat tespiti doğruluğu | F-ölçüsü en az **0,80**          |
| Ses–görüntü senkronu   | **±20 ms**                       |
| Görsel akıcılık        | 1080p, dahili GPU'da **60 fps**  |
| Kararlılık             | 1 saat çalmada **sıfır takılma** |

Bugünkü durum (plan taraması, 7 Kasım 2026: `docs/arastirma/plan-taramasi/yol-haritasi-kod.md` C):

- **F-ölçüsü:** elle, `examples/ritim_olcum.rs` ile standart setlerde (GTZAN'da ritim modeliyle 0,883, modelsiz yol
  0,748); CI'da yalnızca sentetik kayıtlar. Sahibinin işaretli şarkılarıyla hiç ölçülmedi.
- **Ton isabeti (≥ %80):** sahibinin şarkılarıyla hiç ölçülmedi. Standart setlerde (Camelot komşuluğu; ton karnesi ve
  ton v2, `docs/arastirma/ton-olcum/`): programın kendi yolu GiantSteps %56, GTZAN %62; "Ton paketi" (yerel, madmom
  ağı; 13 Kasım 2026) GiantSteps %83, GTZAN %78.
- **Bölüm yapısı (karne, ara sonuç, 13 Kasım 2026; `docs/arastirma/yapi-olcum/`):** SongFormBench-BHX'te programın kendi yolu
  sınır HR.5F 0,415 / HR3F 0,621, etiket PWF 0,568 / Sf 0,604: kendi sınıfının (MSAF) yayımlanmış düzeyinde, işlev etiketi
  yok. SongFormer (yerel "Yapı paketi" önerisi; yapılmadı) aynı şarkılarda HR.5F 0,708, işlev etiketi ACC 0,81.
- **Senkron:** CI programın kendi payını sınar (sentetik vuruş hatası, gecikme telafisinin hesabı, `check:scenes` söz
  saati p99 ≤ 20 ms); gerçek aygıtla uçtan uca **hiç ölçülmedi**.
- **60 fps ve 1 saat sıfır takılma:** **ölçülmüyor**, bunu yapan araç yok (`ses_denemesi` birkaç saniye çalar). Faz 1
  ve 2 bu hedefler ölçülmeden kapandı; ölçüm Faz 8'e devredildi (sahibinin bilgisayarında). Sahibinin işlemcisinin
  (Ryzen 7 7435HS) dahili GPU'su olup olmadığı doğrulanmadı; değilse "dahili GPU'da 60 fps" o makinede bu tanımla
  ölçülemez.

Testlerin kendisi mutasyonla ölçülür: kod bilerek bozulur, testler düşmeli.

## Faz 0 — Temel (5–11 Ekim 2026)

- [x] Tauri 2 + React + TypeScript iskeleti; Rust tarafı ses motoru, analiz ve görsel köprüsü modüllerine ayrılmış
- [x] Karşılama ekranı (eski araba teybi ekranı havasında, özgün tasarım)
- [x] CI: her PR'da, `main`'e her push'ta ve elle: Rust + TypeScript testleri, lint, lisans denetimi
- [x] Windows kurulum dosyası ve sabit "test-surumu" indirme linki
- [x] CLAUDE.md, README, Türkçe hata kaydı formu

## Faz 1 — Çalan program, v0.1 (12 Ekim – 8 Kasım 2026) — tamamlandı

Proje sahibi, 16 Ekim 2026: "Faz 1 tamam."

- [x] Ses motoru: symphonia ile çözme, 64-bit iç işlem, kilitsiz halka tampon, WASAPI çıkışı
- [x] Dosya aç, çal/duraklat (yumuşak geçişli), durdur; sürükle-bırak; konum ve takılma sayacı
- [x] Sarma (ilerleme çubuğu, ←/→); önceden analiz edilen gerçek spektrum (60 kare/sn, 32 bant)
- [x] Müzik kütüphanesi (SQLite): klasör tarama, etiketler, Türkçe duyarlı arama; çalma sırası, önceki/sonraki, otomatik geçiş
      (0.0.35: 0.0.5–0.0.25'in kütüphane dosyaları 0.0.28'den beri açılmıyordu, düzeltildi; analiz önbelleği bozuksa
      kütüphane yine açılır, açılamazsa ekranda uyarı çıkar)
- [x] 10 bantlı ekolayzer (sürgüler gerçekten duyulan eğri; bozulma koruması; hazır ayarlar; ayarlar kalıcı)
- [x] Şarkılar arası boşluksuz geçiş (AAC kodlayıcı dolgusu dahil); yerel hata/çökme günlüğü ve "Hata günlüğü" düğmesi
- [x] 3 sahne: nokta matris spektrum, VU ibreleri, "Gece göğü" (WebGL2 gölgelendirici: kuzey ışıkları ve Lyra takımyıldızı).
      0.0.22: sahneler CI'da Windows Edge ile denetlenir; WebGL2 açılamazsa neden hata günlüğüne yazılır ve gece
      göğü 2D yedek çizimle (Lyra dahil) görünür. Proje sahibinde ışıklar görünüyor (#24 kapandı)
- [x] Kuzey ışıklarını göz kamaştırıcı ve estetik yapmak (proje sahibinin isteği) ([#30](https://github.com/Allenwalkerr/Lyraska/issues/30)). 0.0.30: perdeler yeniden çizildi
      (katlanma, ince ışınlar, alttan yeşil üstte mor, dört derinlik, Vega'nın ışık çizgileri); üç manzara
      (göl, korona, karlı vadi) Ayarlar'da. Proje sahibi onayladı (16 Ekim; #30 kapandı)
- [x] Gerçek albüm kapakları (0.0.32): şarkının içindeki kapak büyük başlığın yanında ve sıradaki şarkı kartında;
      yoksa albüm adından özgün renk kapağı. Arayüzün vurgu renkleri çalan bölümün temasına yumuşakça geçer.
      Her panel ve sahne bir hata sınırı içinde: hata yalnızca o bölümü kapatır
- [x] Sürükle-bırak sorunu ([#29](https://github.com/Allenwalkerr/Lyraska/issues/29)). 0.0.23: bırakılan şarkılar
      kütüphaneye eklenir ve çalar, sürüklerken pencerede vurgu, desteklenmeyen türde anlaşılır mesaj. Proje sahibi
      onayladı (16 Ekim; #29 kapandı)
- [x] Yalnızca ID3v1 etiketli MP3'lerde başlık/sanatçı okunması
      ([#27](https://github.com/Allenwalkerr/Lyraska/issues/27)). 0.0.33: Türkçe harfler (Windows-1254) ve
      UTF-8 doğru okunur; kütüphanedeki etkilenmiş kayıtlar bir sonraki taramada kendiliğinden düzelir.
      Faz 1 ile onaylandı (16 Ekim)

## Faz 2 — Görsel Yönetmen, v0.2 (9 Kasım – 20 Aralık 2026)

- [x] İşaretleme aracı: şarkı çalarken beat (Boşluk) ve drop (D) işaretleme, doğruluk ölçümü (F-ölçüsü)
- [x] Şarkı haritası analizi: beat (tempo ve vuruşlar), ölçü başı (4/4–3/4), bölümler, drop, enerji — gerçek
      şarkılarda doğruluk işaretleme aracıyla ölçülecek. 0.0.36: her drop'un güveni (bas dönüşü, enerji artışı,
      bölüm sınırı, sürme); drop sayacı yalnızca güveni yüksek droplar için. 0.0.39: aynı kural her yerde (şeritteki
      DROP, işaretleme, Görsel Yönetmen'in beklentisi ve açılımı). 0.0.73: drop anı basın döndüğü kareye oturur, rulo erkene çekmez,
      davulun dönüşü, sakin girişten sonra grup, sıkıştırılmış kayıt; ayar için kullanılmamış sentetik sette 11/38 → 22/38
      (`docs/arastirma/drop/`)
- [x] Şarkı haritası önbelleği (0.0.20): analiz sonuçları (spektrum, beat, ölçü başı, bölümler, drop, enerji)
      SQLite'ta; anahtar yol + boyut + değiştirilme zamanı + analiz sürümü (algoritma değişince kendiliğinden yeniden
      hesaplanır). Kütüphane arka planda, düşük öncelikle analiz edilir (önce çalan, sonra sıradaki, sonra geri
      kalan); kütüphane listesinde BPM sütunu. 0.0.34: analiz sürümü dört parçaya ayrıldı (spektrum, ritim, ses
      yüksekliği, bas tepeleri); bir parça değişince yalnızca o yeniden hesaplanır, ritim şarkı çözülmeden
      karelerden (4 dakikalık şarkıda ~50 ms; tam analiz ~2,5 sn)
- [x] Gecikme telafisi ve kalibrasyon (0.0.21): verinin ekrana ulaşma süresi her karede ölçülüp telafi edilir; ses
      aygıtının ek gecikmesi (ör. Bluetooth) "Senkron" sekmesinde ayarlanır ya da tıklama kaydıyla ölçülür; vuruş
      göstergesiyle gözle denetlenir. Gerçek aygıtlarda ±20 ms hedefinin ölçümü proje sahibinin denemesiyle
- [x] Koreografi: atmosfer, ritim ve doku katmanları — Görsel Yönetmen çekirdeği hazır (0.0.17); gece göğü
      bağlandı (0.0.18: bölüm teması, drop öncesi gerilim, drop açılımı, ölçü başı dalgası); gece otoyolu
      bağlandı (0.0.19). 0.0.41: VU ve spektrum sahneleri "sahne ışığı"yla bağlandı (hale bölüm renginde, ruh
      hâliyle güçlenir, droptan önce daralır, drop'ta açılır; spektrumda tepe noktaları droptan önce asılı
      kalır); doku katmanı bütün sahnelerde (vuruş yoğunluğu akışı, tizlerin canlılığı kırpışmayı ve tepe
      noktalarını hızlandırır)
- [x] "Gece otoyolu" sahnesi (0.0.19): şerit çizgileri vuruşlara, sokak lambaları ölçü başlarına kilitli; ufuk
      parıltısı bölüm temasıyla renklenir; drop öncesi ufka çekilir, drop'ta yükselir ve yol iki kat hızlanır
- [x] ~~Epilepsi güvenli modu (0.0.18)~~: proje sahibinin kararıyla (11 Aralık 2026) güvenli mod, ilk açılıştaki
      ışığa duyarlılık uyarısı ve parlaklık freni bütünüyle kaldırıldı; görsellere parlama sınırı konmaz
- [x] Yeni arayüz "Sahne" (0.0.25): sahne tüm pencereyi kaplar, yazı ve düğmeler cam katmanlarda; büyük şarkı
      adı; şarkı haritası şeridi (bölümler gökyüzünün o bölümdeki renginde, enerji, drop'lar); drop geri sayımı;
      sıradaki şarkı; kütüphane ve paneller sağdan açılan çekmecede; fare durunca sinema görünümü; 1–5 tuşları
      sahne seçer; Inter yazı tipi (OFL-1.1)
- [x] **Ton tespiti (Camelot)** (0.0.42): şarkının tonu (ör. "La minör") ve Camelot kodu (ör. 8A), güven
      değeriyle. Kütüphanede "Ton" sütunu, çalarken bilgi kartında (ton değişen bölümde o bölümün tonu, vurgulu);
      işaretleme aracında ton seçimi ve "Doğruluğu ölç"te karşılaştırma. Akıllı Geçiş (Faz 6) ve Otomatik DJ
      (Faz 7) ton uyumunu buradan alır. Gerçek şarkılarda isabet proje sahibinin işaretleriyle ölçülecek.
  - Yöntem: kroma (12 perde sınıfı; tepe frekansları parabolle inceltilir, akort kayması bulunur) + Krumhansl–
    Kessler ton profilleriyle ilinti; şarkının tonu 15 sn'lik pencerelerin oylamasıyla. Yapay zekâ modeli
    gerekirse önce kod ve ağırlık lisansı doğrulanır.
  - Kroma, saklanan 32 bant kareden çıkmaz (perde çözünürlüğü yetmez): yeni bir analiz parçası olur, kendi sürümüyle
    (`analysis::cache::VERSIONS`). Eklenince kütüphane bir kez çözülür; spektrum ve ritim yeniden hesaplanmaz.
  - Güven düşükse (atonal, perküsyon, ton değiştiren şarkı) ton gösterilmez; şarkı içinde ton değişiyorsa bölüm
    bölüm.
  - Kalite hedefi: işaretli şarkılarda ton isabeti (aynı ton ya da Camelot komşusu) ≥ %80; işaretleme aracına ton
    girişi eklenir.
  - **Ton paketi** (13 Kasım 2026; yerel paket, proje sahibinin kararı): madmom'un ton ağı (Korzeniowski–Widmer 2018;
    ağırlıklar CC BY-NC-SA 4.0, programla gelmez) Ayarlar'dan kurulursa ton onunla bulunur; girişi Rust'ta, madmom'la
    birebir (`analysis/key_features.rs`). Paket kurulunca yalnızca ton parçası yeniden hesaplanır. Ölçüm ve kabul:
    `docs/arastirma/ton-olcum/v2/PAKET-ON-KAYIT.md`, `PAKET-SONUC.md`. Sırada: programın içindeki yolun Essentia
    bgate aktarımıyla güçlenmesi (ton v2 öneri 1).
- [x] **Aksak ölçü desteği** (0.0.43): 5/8, 7/8, 9/8 ve Türk müziğinin aksak usulleri (ör. 9/8 = 2+2+2+3, 7/8 =
      2+2+3); bilgi kartında "9/8 (2+2+2+3)". Gerçek aksak şarkılarda isabet proje sahibinin işaretleriyle
      ölçülecek.
  - Ölçü sekizlik ızgarasında puanlanır: düzenli (2+2+2+2, 2+2+2, 3+3) ve aksak gruplamaların (dönüşleriyle) her
    başlangıç konumu vurguyla (başlangıç gücü + bas vuruşu) ilintilenir. Aksak açıkça daha uygunsa şarkının
    vuruşları grup başları olur (9/8'de ölçüde 4 uzun-kısa vuruş), ölçü başları ızgaradan gelir.
  - **Güven düşükse ölçü vurgusu kapanır:** görseller ölçü başını vurgulamaz (lamba, dalga), yalnızca vuruşa tepki
    verir; bilgi kartında ölçü yazmaz. Yanlış ölçü vurgusu, hiç vurgu olmamasından kötüdür. Düzenli ölçüde güven,
    8 ölçülük pencerelerde aynı ölçü başı konumunun kazanma payından.
  - Yalnızca ritim parçasının sürümü artar: kütüphane çözülmeden yenilenir.
  - Kalite hedefi: işaretli aksak şarkılarda ölçü başı isabeti; test verisi sentetik 9/8 ve 7/8 davul kayıtları.
- [x] "Gece sürüşü" nostalji modu (0.0.44): ön camdan gece otoyolu (aynı çizim), torpidoda
      özgün tasarım teyp: makaraları dönen kaset, kayan şarkı adı ve spektrumlu nokta matris ekran, ışık halkalı
      düğmeler, arkadan aydınlatmalı VU ibreleri. Işıklar Görsel Yönetmen'in sahne ışığından; sinema görünümünde
      tam belirir. Hiçbir markanın adı, logosu ya da yazı tipi kullanılmaz. Proje sahibinin görüşü bekleniyor
      (DOGRULAMA D9; daha önceki "onayladı" notu kaynaksızdı)

## Faz 3 — Profesyonel ses, v0.3 (21 Aralık 2026 – 17 Ocak 2027)

- [x] Yüksek kaliteli yeniden örnekleme (aygıtın hızına, Windows'a bırakmadan), taşma koruması, sinyal yolu göstergesi (öne alındı: 0.0.12).
      "Müzikler garip geliyor" bildiriminin proje sahibince doğrulanması bekliyor
      ([#25](https://github.com/Allenwalkerr/Lyraska/issues/25))
- [x] Parametrik EQ (0.0.53; motor ve elle ayar arayüzü).
      Ekolayzerle ilgili kalan işler tek yerde: [#26](https://github.com/Allenwalkerr/Lyraska/issues/26)
  - [x] Süzgeç çekirdeği (0.0.53; proje sahibi, 16 Ekim 2026: "en üst düzey mühendislik, en üst düzey matematik"):
        sekiz tür (tepe, raflar, alçak/yüksek/bant geçiren, çentik, tüm geçiren); RBJ'nin yanında analog eğriye
        eşlenmiş tasarım (44,1 kHz'te ortalama sapma tepe süzgecinde 0,70 → 0,16 dB, alçak geçirende 3,97 → 0,16 dB;
        RBJ'den Q ≤ 8'de en çok 0,05 dB, Q 30'a kadar 0,1 dB kötü; yüksek Q'lu raflarda RBJ'ye düşer). Kulaklık profilleri Equalizer APO'nun kaynak kodundaki anlamlarla okunur
        (LS/HS köşe frekansı, Q'suz rafta S = 0,9, eğim, BW Oct, LP/HP/BP/NO/AP)
  - [x] Elle ayar arayüzü (0.0.53): Ekolayzer panelinde "Parametrik" görünümü; grafikte sürüklenen bantlar (Shift
        ince ayar, tekerlek Q, çift tıklama bant ekler), klavye, sayısal kutular, sekiz tür, bant aç/kapa, Equalizer
        APO dosyası yükleme/kaydetme, eşit ses yüksekliğinde A/B karşılaştırma, tasarım seçimi (analog eğriye sadık /
        Equalizer APO ile aynı)
- [x] AutoEq kulaklık profilleri: ParametricEQ.txt içe aktarma (öne alındı: 0.0.13). Hazır profil listesi (#26,
      13 Kasım 2026): "Kulaklık paketi" yerel paket olarak (ölçüm verisinin lisansı belirsiz; depoya ve kurulum
      dosyasına girmez), Ekolayzer'de ada göre arama, kaynak etiketi, tek tıkla uygulama
- [x] EBU R128 loudness (0.0.28, öne alındı; proje sahibi, 8 Ekim 2026: "bas dedin mi gerçekten hissedilsin"):
      şarkılar −14 LUFS'e getirilir (varsayılan açık, yükseltme gerçek tepeyi −1 dBTP'de tutar); ekolayzer sesi
      kısmadan yükseltebilir (eşitlemenin açtığı boşluk kullanılır); yeni hazır ayarlar "Bas", "Derin bas",
      "Küçük hoparlör". Bas raf filtresi gerekmedi: sürgüler zaten duyulan eğri, sorun ön kazançtaydı
- [x] Bas motoru (0.0.29; proje sahibi: "bas dedin mi gerçekten o bas hissedilsin", "bas deli dehşet olsun"):
      ekolayzerin üstünde büyük "Bas" düğmesi (100 Hz raf, 0–18 dB; 12 üstü kulüp düzeyi), "Derinlik" (bas
      notalarının bir oktav altı), küçük hoparlör bası (dizüstünde çalınamayan alt bas yerine harmonikleri) ve
      şarkının ölçülen bas tepelerine göre akıllı taşma koruması (bas yükselince ses gereksiz kısılmaz).
      Hazır ayarlar: Bas, Derin bas, Kulüp, Küçük hoparlör. 0.0.31: "Vuruş" (proje sahibinin seçimi: davul
      vuruşunun ilk anı 8 dB'ye kadar güçlenir, bas şişmez)
- [x] Crossfeed (0.0.54; çekirdek 0.0.53): kulaklıkta hoparlörden dinler gibi. Orta ses (vokal, bas, davul) bit bit
      aynı, yan kanal hiçbir frekansta yükselmez, kulaklar arası seviye ve zaman farkı hedefte. Ekolayzer panelinde
      kulaklık düzeltmesinin altında: aç/kapa, dört hazır ayar (Hafif, Orta, Güçlü, Hoparlör gibi), gelişmiş ayar
      (kesim 300–1200 Hz, seviye 1–15 dB), iki kulağın eğrisi ve zaman farkı. Ses yolunda bastan sonra; bit-perfect'te
      atlanır; ayar kalıcı
- [x] Retriever: sıkıştırılmış (MP3 vb.) sesi iyileştirme — **araştırıldı, MP3 için kapıdan geçmedi** (kapandı,
      22 Ekim 2026). İki bağımsız araştırma (R1 klasik yöntemler, R2 öğrenmeli önsel) duyulur iyileşme bulamadı ve
      nedenini ölçtü; programa kod girmedi. Kör test (ABX) bu çalışmadan programa kaldı. Yeniden açılması yeni bir
      bilgi kaynağı ister (aynı şarkının ikinci kopyası ya da kayıpsız referans); AAC için aynı deney ayrıca yapılmadan
      karar verilmez
  - Araştırma ve ölçüm: [VERITAS.md](VERITAS.md) (14 Ekim 2026). MP3 her katsayı için gerçek değerin hangi aralıkta
    (kutu) olduğunu kesin olarak taşır; gerçek LAME 3.100 ile doğru kutu kuralı (adj43 + bant kuralı) kapsama %100.
  - R1 sonucu (gerçek dalga biçimi, algısal ölçü): kutulara sadık klasik yöntemler SNR'ı 0,2–1,3 dB artırıyor ama
    duyulur bir iyileşme vermiyor; algısal kayıp tizdeki deliklerde ve onları dolduracak bilgi bit akışında yok.
    Klasik yol kapıdan geçmedi, ürüne alınmaz.
  - [x] Kör dinleme aracı (ABX, 0.0.40, proje sahibinin kararı): çekmecede **Kör test**. Aynı şarkının iki sürümü
        örnek düzeyinde hizalanır, ses yükseklikleri eşitlenir, işlenmeden çalınır; A/B/X aynı konumda tıksız
        değişir, sonuç binom sınamasıyla en sonda verilir.
  - R2 sonucu (15–16 Ekim 2026, öğrenmeli önsel; VERITAS.md bölüm 8): kutularla sınırlanmış öğrenilmiş model de
    kapıdan geçmedi (en iyi +0,006 MOS; örnekleyen yöntemler ortalamada çözücüden kötü). Nedeni ölçüldü: deliklerin
    ince yapısı hakkında bit akışı ve bağlam ≈ 0,1 bit taşıyor, komşu granüllerin gerçek değeri bile bilgi eklemiyor;
    duyulur kazanç için doğru seviye ve ≥ 0,5 bit yapı gerekiyor. **MP3 kolu kapandı**; yeniden açılması için yeni bir
    bilgi kaynağı gerekir (aynı şarkının ikinci kopyası ya da kayıpsız referans). AAC için ayrı karar.
- [x] Bit-perfect mod (0.0.28, öne alındı): WASAPI özel mod, ayar olarak, varsayılan kapalı (proje sahibinin
      kararı). Şarkı kendi hızında, aygıtın en yüksek tamsayı biçiminde (32 → 24 → 16 bit) çalar; örneklerin bit bit
      aynı çıktığı uçtan uca testli. Aygıt desteklemezse ya da başka program tutuyorsa normal yola geçilir, nedeni
      yazılır
- [x] Ses kalitesi ölçülebilir testlerde (0.0.28): bütün ses yolu (kulaklık düzeltmesi + ekolayzer + eşitleme +
      çıkış) en fazla −140 dB bozulma ve gürültü ekler (ölçülen −152 dB); yeniden örneklemede Nyquist üstü tonlar
      ≥ 140 dB bastırılır (ölçülen −195 dB)

## Sürekli: mimari güvenceler

- [x] (0.0.26) Rust ↔ arayüz veri tipleri üretiliyor (ts-rs) ve CI'da denetleniyor; komut sözleşmesi denetimi;
      ses yolunda bellek ayırma testi; Clippy ile unwrap/expect/panic yasağı; veritabanı göçleri (`storage.rs`);
      ana ekran hook'lara ayrıldı; `docs/MIMARI.md`

## Faz 4 — Görsel kütüphane, kütüphane ve şarkı sözleri (18 Ocak – 28 Şubat 2027)

- [x] Özgün sahneler (0.0.57'de 15; bugün 13: beş klasik, galeride altı, "Kendi resmin" ve MilkDrop): beş klasik sahneye on sahnelik galeri eklendi: gece denizi, bulutsu, ışık tüneli,
      ateşböcekleri, kaleydoskop, ipek şeritler, sarmal gökada, kum tepeleri, yağmurlu cam, kristal ağ. Ortak
      gölgelendirici çatısı: sahne yalnızca biçimi çizer, parlaklık gece göğünün
      hız sınırlı hesabından tek çarpanla gelir; her sahne gerçek tarayıcıda parlama sınırıyla denetlenir.
      Klavye: 1–9, 0; PageDown/PageUp. Proje sahibinin kararıyla (29 Ekim 2026) Kum tepeleri, Kristal ağ (0.0.85),
      Gece denizi ve Ateşböcekleri (0.0.86) kaldırıldı; galeride altı sahne kaldı (bulutsu, ışık tüneli, kaleydoskop,
      ipek şeritler, sarmal gökada, yağmurlu cam). VU ve Gece sürüşü yeni sahneler gelince kalkacak
- [x] **"Kendi resmin" sahnesi** (24 Ekim 2026): kullanıcının resmi (sabit ya da hareketli) ve Nightcore
      videolarındaki ince ışık çizgisi; çizginin rengi resmin baskın renginin en yakın saf tonu, çubuklar ham
      dalgadan ince spektrum (0.0.98: orijinal ölçeğinde ×1,4; 0.0.99: bas tepede donmasın diye yumuşak tavan);
      parçacıklar (Kıvılcım, Kar, Kapalı); başlığın altında söylenen kelimesi ışıldayan söz satırı
- ~~**Işık Ustası**~~ (sahneler v2'nin ilk sahnesi, 0.0.96): proje sahibi beğenmedi ("sıkıcı"), 0.0.99'da kaldırıldı
  (30 Ekim 2026); kodu yedek dalda `claude/eloquent-shannon-0eigyf-yedek-isik-ustasi`
- **Sahneler v2** Faz 7'den sonraya alındı (proje sahibinin kararı, 6 Kasım 2026): aşağıda kendi bölümünde.
- [x] Butterchurn / MilkDrop desteği (0.0.60): galerinin sahnesi **MilkDrop**, kullanıcının **kendi** `.milk`
      görsellerini Butterchurn 3.0.0-beta.5 (MIT) ile çizer; **Lyraska hazır görsel içermez** (yaygın paketlerin
      yazarları lisans vermemiş). Klasör seçilir ve hatırlanır; `.milk` Rust'ta Butterchurn biçimine çevrilir
      (MilkDrop 1 ve 2 anahtarları, dalgalar, şekiller, denklemler; Türkçe/Batı Windows kodlaması; boyut ve satır
      sınırı). Denklemler yalnızca WebAssembly'ye derlenir (CSP'de yalnızca `'wasm-unsafe-eval'`, `'unsafe-eval'`
      yok). Parlaklık freni 11 Aralık 2026'da güvenli modla birlikte kaldırıldı (sahibinin kararı); "animasyonları
      azalt"ta sahne çalışmaz. Görsel değişimi bölüm başında ya da drop'ta, en sık
      15 sn'de bir, en az 3 sn harmanlanarak; Önceki/Sonraki elle. **Donma koruması**: `loop` MilkDrop'un sınırına
      (1 048 576 tur) kırpılır, iç içe ya da piksel başına döngülü görsel açılmaz; çalarken program kapanan görsel
      kalıcı olarak atlanır. Temeli (0.0.59): Rust'ta ham dalga biçimi (`visual_waveform`)
  - [x] MilkDrop 2 gölgelendiricilerinin (HLSL) GLSL'e çevrilmesi (0.0.63): projectM'in hlslparser'ı (MIT)
        WebAssembly'ye derlendi ve Rust'ta `wasmi` kum havuzunda çalışır (yakıt ve bellek sınırı, `unsafe` ve
        `eval` yok); hazırlık ve Butterchurn biçimi `milkdrop/shader.rs`'te. projectM'in 9 603 presetlik "Cream of
        the Crop" setinde (yalnızca yerel ölçüm, depoya girmez) 15 524 gölgelendiricinin 15 442'si (%99,5)
        çevriliyor, 15 317'si (%98,7) gerçek tarayıcıda (Chromium) derleniyor; çevrilemeyen ya da ekran kartında
        derlenemeyen gölgelendirici atılır, görsel "sade hâliyle" çalar. CI ikili dosyanın kaynağından baytı baytına
        aynı derlendiğini denetler
  - [ ] Kalan gölgelendirici farkları (yerel ölçümde ~%1,3): HLSL `all()`/`any()`, `bool` üzerinde `saturate`,
        `tex3D`'nin iki bileşenli koordinatı; çevrilen ama derlenmeyenlerde dizi ilk değeri eksik öğeli,
        gölgelendiricinin uniform'a (`texsize`, `rand_preset`, `time`) ya da `uv_orig`'e yazması, GLSL'de ayrılmış
        adlar (`sample`)
  - [ ] İsteğe bağlı: lisansı tek tek doğrulanmış birkaç preset programla gelsin (ör. MIT lisanslı küçük setler)
        — proje sahibinin kararı
- [x] Kinetik şarkı sözleri (0.0.56): sözler yalnızca kullanıcının kendi dosyalarından (şarkının yanındaki `.lrc` ya
      da şarkıya gömülü sözler: ID3 USLT, Vorbis `LYRICS`, MP4 `©lyr`); program söz dağıtmaz. ~~Program söz
      indirmez~~: 7 Kasım 2026 kararıyla kullanıcı Sözler panelinde "Sözü internette ara"ya basınca söz LRCLIB'de
      aranır (sanatçı ve ad, etiket yoksa temizlenmiş dosya adı; bağlantının IP adresi ve User-Agent'ı; Windows
      sertifika iptal denetimi); bulunan taslağa konur, kullanıcı kaydeder (`library/lyrics_online.rs`).
      LRC: satır ve kelime zamanları ("enhanced LRC"), `[offset:]`, aynı zamandaki satır çeviri olarak; UTF-8, UTF-16 ve
      Windows-1254 (eski Türkçe `.lrc` dosyaları). Kelime zamanı yoksa hece sayısıyla tahmin. Sahnede söylenen satır
      kelime kelime belirir (parlaklık değişmez, "animasyonları azalt"ta hareket yok), sıradaki satır soluk; ses
      aygıtının gecikmesi düşülür. Ayarlar > Şarkı sözleri: aç/kapa
  - [x] Sözler sesle aynı karede (0.0.91; `docs/arastirma/sozler/`): programın kendi payı ölçülüp düzeltildi (söz
        saati 40 ms geçten bir kare içine); şarkı başına söz kaydırma (Alt+←/→)
  - [x] Söz düzenleme: kullanıcı bulduğu düz metni Lyraska'da yapıştırıp düzenler (0.0.95 kayıt, 0.0.97 Sözler
        paneli); Lyraska'nın veri klasöründe saklanır, müzik dosyasına dokunulmaz, her zaman önce gelir
  - [ ] **Sözleri sese otomatik oturtma** (proje sahibinin isteği, 30 Ekim 2026; elle zamanlamanın yerine): iki
        irdeleme (biri bağımsız denetim) `docs/arastirma/soz-hizalama/`. Omnilingual ASR CTC 300M (Apache-2.0) ile
        zorlanmış hizalama, vokal ayrıştırmasız; model ayrı "Söz paketi" dosyası; emin olunmayan satır soluk ve
        "tahmini". Altı parça: sözün hazırlığı ✅, hizalayıcı ✅, model çalıştırıcı ✅, arka plan işi ✅, arayüz ✅
        (#159–#167); kalan: proje sahibinin 5–10 Türkçe şarkıyla denemesi
- [x] **Kütüphane sayfaları**: albüm ızgarası ve albüm sayfası, sanatçı levhaları ve sanatçı sayfası, gökyüzü
      görünümü (ton ve tempoya göre yıldızlar), çalma listeleri (kapak ya da kolaj; `.m3u8` ile taşıma); albüme,
      çalma listesine ve şarkıya kullanıcının seçtiği kapak; klasör izleme (yeni ve silinen şarkılar kendiliğinden)
- [x] Preset sistemi (0.0.58): galerinin her sahnesinde **Görünüm**: hız (0,5–2×; yalnızca hareket, parlaklık
      değişmez) ve renk paleti (bölüm teması ya da özgün Buz, Kor, Orman, Gül paletleri; geçiş 1 saniyede karışarak,
      parlaklıkları temalardan yüksek değil). **Hazır ayarlar**: sahne ve görünümü tek tıkla kurar; altı hazır ayar
      programla geliyordu; sahneler kaldırılınca bugün dört (Kor ateşi, Hızlı tünel, Gül bahçesi, Buzlu gökada), kullanıcı kendi ayarını adıyla kaydedip siler (en fazla 50; tarayıcı
      deposunda, okunurken doğrulanır). Her sahnenin son görünümü hatırlanır
- ~~Kod imzalama~~ (Windows "bilinmeyen yayımcı" uyarısının kalkması): proje sahibinin kararı, **kod imzası
  olmayacak** (devir notu 23 Ekim 2026). Seçeneklerin araştırması (SignPath Foundation, Certum, Microsoft Store)
  karar değişirse diye 22 Ekim devir notunda
- [x] **Açık şarkı haritası formatı** (0.0.55; plan, 9 Ekim 2026): Lyraska'nın şarkı haritası (vuruşlar, ölçü
      başları, bölümler, droplar ve güvenleri, enerji, ton) belgelenmiş, sürümlü bir JSON biçiminde dışa ve içe
      aktarılır. Biçim belgesi: [SARKI-HARITASI.md](SARKI-HARITASI.md). İşaretleme panelinde **Şarkı haritası
      dosyası**: dışa aktar, içe aktar (benzerlik ve kayma yazılır), kaldır.
  - **Ses ve şarkı sözü içermez** (telif): yalnızca zamanlar ve sayılar. İşaretleme dosyaları gibi.
  - **Ses parmak iziyle eşleşir:** dosya adı ya da etiket değil, sesin kendisinden çıkarılan kısa bir parmak izi.
    Aynı kaydın farklı biçimleri (MP3/FLAC) ve farklı adları eşleşir; farklı kayıtlar (canlı, remaster) eşleşmez.
    Parmak izi programda, çevrimdışı hesaplanır. **Kendi yöntemimiz, dış kütüphane yok** (lisans sorunu yok):
    analiz karelerinden Haitsma–Kalker bant bitleri + kromadan armoni bitleri; şarkı yeniden çözülmez. Ölçülen:
    MP3 64 kbps'te bile bit hata oranı 0,044 (eşik 0,30); aynı davul ve tempoda başka şarkıyı kroma ayırır.
  - **Topluluk paylaşır:** insanların düzelttiği haritalar (ör. işaretleme aracıyla) dosya olarak paylaşılır; içe
    aktarılan harita programın analizinin önüne geçer. İsteğe bağlı bir topluluk deposu ileride düşünülebilir;
    program **hiçbir zaman internete bağlanmak zorunda değildir**, telemetri yoktur. Paylaşılan harita ses
    içermediği için kayıt sahibinin hakkına dokunmaz.
  - Biçim belgesi (`docs/SARKI-HARITASI.md`) ve şema sürümü; daha yeni sürümün dosyası anlaşılır hatayla
    reddedilir. Kötü niyetli dosyaya karşı sınırlar (boyut, sayılar, değer aralıkları, sıra) ve testler.
  - İçe aktarılan harita analiz önbelleğine yazılmaz; kaldırılınca programın analizi geri gelir; şarkı dosyası
    değişirse uygulanmaz. Bulunan kayma (başka baskının başına eklenmiş sessizlik) zamanlara uygulanır.

## Faz 5 — Büyüme

- [ ] **Kaynak ayrıştırma** (proje sahibinin seçimi, 22 Ekim 2026): şarkı arka plan analizinde davul, bas, vokal ve
      diğerlerine ayrılır; Görsel Yönetmen her birine ayrı tepki verir (davul vuruşu, bas titreşimi, vokalin girişi;
      sözler vokalle). Yalnızca türetilen zarf ve başlangıç verisi saklanır, ayrılmış ses asla. 6 Kasım 2026
      kararıyla bütün modeller (ticari olmayan, araştırma lisanslı ya da lisansı belirsiz) yalnızca sahibinin
      bilgisayarında yerel paket olarak kullanılabilir ve harmanlanabilir. Ölçü aleti (#226, BSS Eval v4) hazır;
      MUSDB18-HQ'da HTDemucs, SCNet, BS-RoFormer karşılaştırmasının ara sonucu 16/50 şarkıda (`musdb/SONUC-2.md`);
      kalanı sahibinin bilgisayarında. Klasik yedek: HRPS (#222).
      **Davul karnesi** (13 Kasım 2026, `docs/arastirma/davul-olcum/`): davul öğelerinin vuruş anında `hpss.rs` yetersiz
      (MDB-Drums tam karışım ±50 ms F: kick 0,31, snare 0,51, hi-hat 0,61; eşik 0,70); ADTOF (yerel paket) 0,85 / 0,71 /
      0,85, HTDemucs + LarsNet kick 0,90. Sahibinin kararı (13 Kasım 2026): önce ADTOF yerel "Davul paketi" olarak bağlanır
      (yapılıyor), ardından HTDemucs + ADTOF ve LarsNet'in kick gücünü birleştiren füzyon eğitimde görülmemiş sette ön
      kayıtla ölçülür (yapılıyor); kabul çıkan "yüksek kalite" seçeneği olur.
      Sözlerin sese oturtulması buna bağlı değil (ölçüldü: ayrıştırma Türkçe setlerde fark getirmiyor)
- [x] **Yedekle / geri yükle** (#298, 12 Kasım 2026): çalma listeleri, dinleme geçmişi, ayarlar, işaretler,
      şarkı haritaları, `sozler/` ve `kapaklar/` tek dosyaya; geri yüklemeden önce mevcut verinin otomatik yedeği
- [x] **Günlük kullanım** (sahibinin kararı, 11 Kasım 2026): "Sıradakine ekle" / "Sıranın sonuna ekle" (#281),
      "Birlikte aç" (#297: yalnızca listeye girer, varsayılanı değiştirmez); medya tuşları ve kaldığı yerden sürdürme aşağıda
- [x] Kapatıp açınca kaldığı yerden (çalma sırası, çalan şarkı, konum; şarkı duraklatılmış yüklenir): `oturum.json`
- [x] Klavyedeki medya tuşları ve Windows sistem medya kontrolleri (SMTC: şarkı adı, kapak, düğmeler; `souvlaki`)
- [ ] **Kulaklıkta uzamsal ses** (sahibinin isteği, 12 Kasım 2026; Otomatik DJ'den sonra). İnternette "7D / 8D ses"
      diye geçen şey bir standart değil, kulaklıkta sesi kafanın etrafında döndüren bir efektin adı. İki ayrı iş:
  - [ ] **Kulaklıkta 5.1 / 7.1 (binaural, HRTF):** çok kanallı dosyalar kulaklıkta her kanal kendi yönünden
        (önden, yandan, arkadan) geliyormuş gibi çalar. Bunun için ölçülmüş kulak yanıtı (HRTF) verisi gerekir;
        lisansı eklemeden önce doğrulanır ve `docs/LISANSLAR.md`'ye yazılır (adaylar ör. MIT KEMAR, SADIE II).
        Ses yolunda `f64`, bellek ayırmadan; stereo dosyaya dokunmaz; bit-perfect modda kapalı. Kabul ölçütü
        yazılmadan kod yazılmaz: kör testte (ABX) yön ayırt etme ve sahibinin tercihi.
  - [ ] **"Dönen ses" efekti (8D benzeri):** isteğe bağlı, varsayılan kapalı eğlence modu; ses yavaşça kafanın
        etrafında döner (hız ve genişlik ayarlı). Orta ses ve bas düzeyi korunur (bas tek kulağa kaymaz), taşma
        koruması ve ses yüksekliği eşitlemesi geçerli. Bit-perfect modda kapalı.
- [ ] Sistem sesi modu (bilgisayarda çalan her sesi görselleştirme)
- [ ] Video dışa aktarma
- [ ] Oda ışıkları entegrasyonu
- [ ] Yapay zekâ destekli analiz (kısmen: ritim modeli Beat This analizde, söz modeli söz oturtmada; kalan kaynak
      ayrıştırma, Faz 5)

## Faz 6 — Akıllı Geçiş

Şarkıları ve sırayı kullanıcı seçer; Lyraska yalnızca aralarındaki geçişi yapar. Ayrıntılı plan ve ölçütler:
[`docs/dj/YOL-HARITASI-TASLAK.md`](dj/YOL-HARITASI-TASLAK.md) (görev kitabı Bölüm II, `docs/gorev/20-BOLUM-II-DJ.md`;
DJ araştırması `docs/dj/`). Sahibinin kararları (7 Kasım 2026): **düz geçiş istenmiyor** (yalnızca motorun zemini,
kullanıcıya özellik olarak sunulmaz); tempo farkı ≤ %2'de küçük tempo eşitleme serbest, büyükte perdeyi bozmayan
germe; **bit-perfect modda geçiş yok** (sıra seçilir, şarkılar boşluksuz art arda).

- [x] Geçiş motoru, parça 1 (#255): iki şarkı çözme tarafında eşit güçle üst üste; geçiş kapalıyken boşluksuz çalma
      bit bit aynı; albüm sırasında ve bit-perfect'te geçiş yok. ROADMAP'ten iki bilinçli sapma (karışım çıkışta
      değil çözme tarafında; uzunluk şimdilik saniye): `docs/arastirma/akilli-gecis/TASARIM.md`. Arayüzde düğme yok.
- [x] Geçiş ölçüm aracı (P2, #257–#266): vuruş farkı, bas çakışması, LUFS sıçraması, tepe, tık
      (`examples/gecis_olcum.rs`, `audio/crossfade/`); sentetik çiftlerle.
- [x] Vuruş ızgarası uydurma (P3a, `analysis/grid_fit.rs`): kod yapıldı; GTZAN AUC ölçümü (M1b) bekliyor.
- [x] Planlayıcı (P4a) ve motora bağlanması (P4b, #264): cümle ve vuruş hizalı geçiş, varispeed, germesiz;
      şüphede güvenli geçiş. Çekirdek boşluksuz geçilemeyen şarkı sonunda sıradakini kendisi açar (#263).
- [x] Bas takası (P5, #265): planlı geçişte alçak raf takası. Gerçek şarkı çiftinde kör tercih ölçülmedi (sahibinin
      bilgisayarında, en sonda). Ayarlar'da "Akıllı geçiş" düğmesi (#287, #289): açıkken plansız çift düz karışmaz,
      boşluksuz çalar ("düz geçiş istemiyorum" kararı). Kör geçiş testi (M4a) yapıldı: çekirdek
      (`audio/crossfade_abx.rs`) ve arayüzü (Kör test panelinde "Geçiş" sekmesi); sahibinin 20–30 çiftlik denemesi
      bekliyor (DOGRULAMA I3). Sırada: P6 zaman germe (ön
      çalışma #277, öneri Signalsmith Stretch), P7 yankı/süzgeç, P8 Görsel Yönetmen. Ayrıntılı durum:
      [`docs/dj/DURUM-12-KASIM.md`](dj/DURUM-12-KASIM.md).

- [x] (P1, #255) İki desteli çalma: iki şarkı ayrı çözülür ve karıştırılır (parça 1'de çözme tarafında); tempo eşitleme ses iş
      parçacığında değil çözme tarafında yapılır; boşluksuz çalma ayrı mod olarak bozulmadan kalır
- [x] (P4a/P4b, #264) Geçiş planlayıcı: giden şarkının son cümlesi ile gelenin ilk cümlesi (8/16/32 ölçü) hizalanır; geçiş
      uzunluğu ölçü cinsinden
- [ ] Ses yüksekliği eşitleme (EBU R128; altyapı var: geçişte iki şarkı kendi Parça/Albüm/Akıllı kazancıyla, #253 ve
      #255) ve ton uyumu uyarısı (engellemez)
- [ ] Güvenlik kuralı (eşik DJ ölçümüyle belirlenir; Raveform'da DJ'ler tempoyu %93,4 durumda %5'ten az oynatıyor,
      ardışık çiftlerin %93,8'inde fark %8'den az): tempo farkı eşikten büyükse, tempo şarkı içinde değişiyorsa ya da beat
      güveni düşükse hizalama yapılmaz, kısa güvenli geçiş kullanılır
- [ ] Perdeyi bozmadan tempo eşitleme: ölçüldü (P6, #323, `docs/arastirma/p6-germe/SONUC.md`): öneri Bungee
      (MPL-2.0), yedek Signalsmith Stretch (MIT); Rubber Band ve `timestretch` ölçüde geride. Çözme iş
      parçacığına bağlandı (`TempoMatch`, varsayılan varispeed; `BAGLAMA.md` §4). Sırada: kör geçiş testine
      "germe ↔ varispeed" türü ve sahibinin iki kör testi (DOGRULAMA H13)
- [ ] Geçiş stilleri: crossfade, bas takası, yankılı çıkış (Kısmen: üçü ve süzgeç süpürmesi motorda var, bas takası
      varsayılan açık; çıkış efektinin kullanıcı seçimi yok, kör geçiş testinde sahibinin tercihini bekliyor)
- [ ] Kullanıcı kontrolü: şarkı çifti başına geçiş noktası, stil ve uzunluk ayarı; "geçişi dinle" önizlemesi
- [ ] Görsel Yönetmen geçişi de koreografe eder
- Kalite hedefi: üst üste binme boyunca iki şarkının vuruşları arasındaki fark en fazla 10 ms (%95); bas çakışması,
  ses yüksekliği sıçraması ve tık sınırlı (ölçüm aracı `examples/gecis_olcum.rs`, yol haritası P2); şüphede kısa
  güvenli geçişe düşülür

## Faz 7 — Otomatik DJ (plan, 9 Ekim 2026)

Faz 6'da sırayı kullanıcı seçer; burada **sırayı program seçer**, geçişi Akıllı Geçiş yapar. Sahibinin hedefi (7 Kasım
2026): kütüphaneden kendi kendine, profesyonel DJ düzeyinde set. Araştırma ve mimari önerisi:
[`docs/dj/SECIM-ARASTIRMASI.md`](dj/SECIM-ARASTIRMASI.md) (en güçlü kanıt tını/stil benzerliği; "ısınma → zirve → iniş"
için ölçülmüş kanıt bulunamadı, kullanıcının seçtiği hedef olur).

Durum (13 Kasım 2026; 12 Aralık'ta güncellendi): S1 dinleme günlüğü (#269: yerel, silinebilir; seçim kararları S-K1…S-K6,
`docs/dj/SECIM-ARASTIRMASI.md` §8), S2 tür/yıl etiketi (#271), beğen düğmesi (#272), S4 sessiz seçici (#273), F6
Otomatik DJ paneli v1 (#292; dinleme günlüğünde "Otomatik DJ" bağlamı #318, süreyle istenen sette 200 şarkı tavanı
#314) ve seçici–motor tutarlılığı (S7 hafif) yapıldı. Ton: Ton paketi (madmom, yerel, #322) ve paketsiz yol için
bgate'in Rust aktarımı (#326; sonra paketsiz yolun tonu oldu, ton kapısı #379, #383). Tını: S3b/S3c ölçüldü (#321, #327): CLAP sızıntısız sette %66,7,
şarkının tamamıyla %75,6 → seçiciye bağlama dört koşulla (S3C-SONUC.md). M1b ölçüldü (bayrak AUC 0,654 < 0,7;
eşik aynı). Sırada (12 Aralık taraması): albüm, çalma listesi ya da kütüphanenin bir kısmından başlama; ton uyumu
uyarısı ve planlayıcının tonu görmesi; tını (CLAP, tam hassasiyet) dört koşulla; sahibinin kör testleri (M4a, M4b). Ölçülmeden varsayılan olan eşikler ve kod–plan sapmaları:
[`docs/dj/DURUM-12-KASIM.md`](dj/DURUM-12-KASIM.md).

- [ ] Kullanıcı bir başlangıç (şarkı, albüm, çalma listesi ya da kütüphanenin bir kısmı) ve isteğe bağlı süre ya da
      ruh hâli seçer; program sıradaki şarkıyı seçmeye başlar. (Kısmen: panelde çalan şarkıdan başlama, şarkı sayısı ya
      da süre ve hedef enerji eğrisi var; albüm, çalma listesi ya da kütüphanenin bir kısmıyla başlama çekirdekte var (havuz: albüm, sanatçı,
      liste, tür, yıl, klasör), panelde seçimi sırada.)
- [x] Seçim ölçütleri, şarkı haritasından (çevrimdışı; S4 #273, `library/selector/`):
  - **BPM:** sıradaki şarkının temposu yakın (varsayılan en fazla %6 fark; yarım/çift tempo da sayılır).
  - **Ton:** Camelot tekerleğinde aynı, komşu ya da paralel ton (Faz 2 ton tespiti; güveni düşük ton hesaba katılmaz).
  - **Enerji eğrisi:** set boyunca ısınma → zirve → iniş; ani enerji düşüşü ve tekrar eden sanatçı önlenir.
- [x] Açıklanabilir (F6 v1 #292: "Neden?", "Kilitle", "Buradan değiştir"): her seçimin nedeni görünür ("124 BPM, 8A → 9A, enerji yükseliyor"); kullanıcı şarkıyı
      atlatabilir, kilitleyebilir, sıradakini değiştirebilir.
- [ ] Geçişler Faz 6'nın güvenlik kurallarıyla: şüphede kısa güvenli geçiş. Drop güveni düşük şarkıda drop'a göre hizalama
      yapılmaz. (Kısmen: seçici çifti planlayıcının hizalama kuralıyla sınar, güvenli geçişe düşecek çifti cezalandırır
      — S7 hafif; düğme açıkken planlanamayan çift boşluksuz çalar, sahibinin "düz geçiş istemiyorum" kararı.)
- [ ] Kalite hedefi: proje sahibinin dinleme denemesinde "elle seçmiş gibi" bulunan geçiş oranı; ölçütler ve
      ağırlıklar ayarlanabilir, testlerde sentetik kütüphaneyle sınanır.

## Sahneler v2 (Faz 7'den sonra; proje sahibinin kararı, 6 Kasım 2026)

Kaynak taramasını proje sahibi yapıyor; iş, tarama ve Faz 7 bitince başlar.

- [ ] **Sahneler v2**: yeni sahne fikirleri önce proje sahibine seçenek ve önizleme videosuyla gösterilir
      (`docs/arastirma/sahneler-v2/`); hazır olanlar gelince VU ve Gece sürüşü kaldırılır

## Faz 8 — Gerçek bilgisayar karnesi (en son; proje sahibinin kararı, 6 Kasım 2026)

- [ ] Kalite hedeflerinin ("1080p dahili GPU'da 60 fps", "1 saat çalmada sıfır takılma", senkron ±20 ms) sahibinin
      bilgisayarında tek tıkla ölçülmesi: programın içinde ölçüm ekranı ve rapor dosyası (internet gerekmez);
      sahibine yalnızca "çalıştır, dosyayı gönder" düşer

## Çıkış — v1.0 (Faz 8'den sonra)

- [ ] **v1.0 çıtası** Faz 8'den sonra yazılır: her karnenin (ritim, ton, bölüm, sözler, ayrıştırma, gerçek
      bilgisayar) geçmesi gereken sayı
- [ ] Son bağımsız denetim (ses, analiz, görseller, kurulum), proje sahibinin gerçek cihaz denemeleri
      (`docs/DOGRULAMA.md`) ve v1.0 yayımı
- macOS ve Linux sürümü olmayacak: program yalnızca Windows için (proje sahibinin kararı, 12 Aralık 2026)

## Bekleyen kararlar (proje sahibinde)

- ~~**Ses iş parçacığına Windows ses önceliği (MMCSS, "Pro Audio")**~~: proje sahibi kararı Claude'a bıraktı
  (22 Ekim 2026); 0.0.52'de yalnızca `output/wasapi.rs` içinde `// GÜVENLİK:` gerekçeli tek `unsafe` çağrıyla
  eklendi (DENETIM-2 bölüm 5.3).
- **Ekolayzerde sıradaki iş** ([#26](https://github.com/Allenwalkerr/Lyraska/issues/26)): hazır kulaklık
  listesi yerel "Kulaklık paketi" olarak geldi (13 Kasım 2026); sahibinin gerçek paketle denemesi bekleniyor
  (DOGRULAMA C4b). Elle parametrik EQ arayüzü 0.0.53'te geldi.
- **Retriever / Veritas** ([VERITAS.md](VERITAS.md)): yol haritasında kapandı (22 Ekim 2026; "araştırıldı, MP3 için
  kapıdan geçmedi"). Açık kalan tek seçenek: AAC için aynı deneyin yapılıp yapılmayacağı (öneri: şimdilik hayır;
  MP3 sonucu beklentiyi düşürüyor). Kör test (ABX) "320 kbps ile FLAC'ı ayırabiliyor muyum?" sorusunu kulakla
  cevaplamak için programda.
- **Fikir havuzu** (aşağıda): hangilerinin yol haritasına gireceği.

## Fikir havuzu (karar bekliyor)

Proje sahibinin sorularından doğan öneriler. Her birinin lisansı (kod **ve** model ağırlıkları) ayrıca
doğrulanır: kod GPL-3.0 ile uyumlu olmalı; ticari olmayan ya da araştırma lisanslı ağırlıklar yalnızca sahibinin
bilgisayarında yerel paket olarak kullanılır (6 Kasım 2026, `CLAUDE.md` "Yerel model paketleri").

- ~~**Kaynak ayrıştırma**~~: proje sahibi seçti (22 Ekim 2026), Faz 5'e alındı.
- ~~**Yapay zekâ ile beat tespiti**~~: sahibi seçti (7 Kasım 2026). Beat This (JKU Linz, ISMIR 2024; kod ve
  ağırlıklar MIT) GTZAN'da Lyraska'dan belirgin iyi (vuruş F 0,748 → 0,883, ölçü başı 0,445 → 0,767;
  `docs/arastirma/ritim-olcum/`). Küçük model (small0, 8 MB) **kurulum dosyasına gömülü** gelir: CI derlerken
  indirir, SHA-256 ile denetler, programa koyar; depoya girmez, program onu indirmez. Giriş/çıkış Rust'ta
  (#238), tract ile çalıştırma ve analize bağlama (#243–#245) bitti.
- **Her özelliğe bir karne** (6 Kasım 2026, sahibi beğendi): ritim için Ballroom ve GTZAN, ayrıştırma için
  MUSDB18-HQ başladı; ton, bölüm ve sözler için de standart set ya da işaretli küçük set. Sayı yoksa "iyileşti"
  denmez.
- **Makam ve usul** (6 Kasım 2026, sahibi beğendi): ton tespiti Batı majör/minör kalıplarıyla (Krumhansl–Kessler)
  çalışıyor, Hicaz ya da Uşşak şarkısında yanlış ton verir (koma aralıkları; Arel-Ezgi-Uzdilek 24 perde). Makam
  tespiti ve makama uygun gösterim; aksak usuller zaten var. Doğru cevap için akademisyenden yardım istenmez
  (sahibinin kararı): CompMusic (MTG-UPF) Türk makam veri setleri, lisansı tek tek bakılarak, yalnızca yerelde.
- **Armonik gerilim → Görsel Yönetmen'in nefesi** (6 Kasım 2026, sahibi beğendi): müzikteki duygunun çoğu
  beklenti ve çözülmeden doğar (Huron, _Sweet Anticipation_, 2006). Akor ve armonik gerilim (Lerdahl, _Tonal Pitch
  Space_) çıkarılır; görseller gerilim yükselirken toplanır, kadansta açılır (bugün yalnızca drop beklentisi var).
- **Kulak eğitimi modu** (6 Kasım 2026; öneri: şimdilik yol haritasına alınmaz, ayrı bir ürün gibi): ekolayzer ve
  kör testle "hangi bant yükseltildi?" (Harman "How to Listen" örneği).
- **Windows uzamsal ses** (Spatial Audio API): kullanıcı Windows Sonic ya da satın aldığı bir uzamsal
  ses eklentisini açtıysa Lyraska bunu bilinçli kullanır. Dolby'nin kendi teknolojileri kapalı kaynak ve
  ücretli olduğundan GPL-3.0 programa doğrudan eklenemez.
- **WebGPU**: WebGL2'den sonraki nesil; daha karmaşık sahneler için (WebView2 desteği olgunlaşınca).
