# Doğrulama listesi (gerçek cihazda)

Bu liste, **proje sahibinin bilgisayarında henüz denenmemiş** her özelliği içerir. Otomatik testler bunları
sanal ses aygıtıyla ve ekran kartsız tarayıcıyla sınıyor; gerçek kulaklık, hoparlör, ekran kartı ve gerçek
şarkılarla nasıl davrandığını yalnızca siz görebilirsiniz.

**Doğrulama haftası kapandı** (22 Ekim 2026, proje sahibinin kararı): yeni özellik eklemek artık sonuç beklemez.
Liste, gerçek cihazda denenecekler için kılavuz olarak kalır; yeni özellikler son bölümde (H) toplanır. Sahibinin
bilgisayarında yapılacak denemeler en sona bırakılır. Bütün işlerin sırası ve listesi (paketler, ağır ölçümler, kör
testler dahil): [SAHIBIN-BILGISAYARI.md](SAHIBIN-BILGISAYARI.md).

## Nasıl kullanılır

1. Test sürümünü kurun: https://github.com/Allenwalkerr/Lyraska/releases/download/test-surumu/Lyraska-Kurulum.exe
   Windows "bilinmeyen yayımcı" derse **Ek bilgi → Yine de çalıştır**.
2. **Ayarlar** (sağ üstteki dişli) → **Program** bölümünde sürüm yazar (`0.1.N`; N, main'deki commit sayısıdır ve her test sürümünde artar; indirme sayfasının başlığında da aynı sürüm vardır). Maddelerdeki "0.0.x" sürümleri eski numaralamadır (0.0.99 son eskiydi); `0.1.N` hepsinden yenidir.
3. Maddeleri sırayla deneyin. Her madde için bana yalnızca şunu yazmanız yeterli:
   - madde numarası ve **✅ oldu** ya da **❌ olmadı**,
   - olmadıysa ne gördüğünüzü bir cümleyle (ekran görüntüsü varsa çok iyi).
4. Bir şey ters giderse **Ayarlar → Hata günlüğü** düğmesine basın; açılan klasördeki `lyraska.log` dosyasını
   gönderin. Şarkıların kendisini içermez; ama program olaylarının yanında şarkı dosyalarının adı ve klasör yolu
   (Windows kullanıcı adınız dahil) geçebilir. İsterseniz göndermeden önce Not Defteri ile açıp bakın.

Hepsini bir günde yapmanız gerekmez. En önemlileri **kalın** yazılı: önce onları deneyin.

---

## A. Kütüphane

**A0. Eski kütüphane yedeğiniz açılıyor (#49, 0.0.35)**

- Nasıl:
  1. Lyraska'yı kapatın.
  2. Dosya Gezgini'nin adres çubuğuna `%LOCALAPPDATA%\io.github.gozlemesevdalisi.lyraska` yazıp Enter'a basın
     (0.0.51'den beri kütüphane bu "yerel" klasörde durur).
  3. Şimdiki `library.sqlite3` dosyasının adını `library.sqlite3.yeni` yapın. Yanında `library.sqlite3-wal` ya da
     `library.sqlite3-shm` varsa onların da sonuna `.yeni` ekleyin (bunlar şimdiki kütüphanenin parçalarıdır; eski
     dosyayla karışmamalı).
  4. Yedeğiniz `library.sqlite3.bak` dosyasını bu klasöre taşıyın ve adını `library.sqlite3` yapın. Yedek eski
     sürümlerde `%APPDATA%\io.github.gozlemesevdalisi.lyraska` klasöründe durur (adres çubuğuna yazıp açabilirsiniz).
  5. Lyraska'yı açın.
- Neye bakılır:
  - "Kütüphane açılamadı" uyarısı çıkmaz.
  - **Kütüphane** panelinde eski klasörleriniz ve şarkılarınız görünür.
  - Şarkılar arka planda analiz edilir: BPM sütunu yavaş yavaş dolar.
- Bilmeniz gereken: yedeği aldıktan sonra yeni kütüphaneye eklediğiniz klasörler yedekte yok; onları yeniden
  eklersiniz.
- Olmadıysa: ekrandaki uyarının "Neden:" satırını ve hata günlüğünü gönderin. Geri dönmek için Lyraska'yı kapatıp
  `.yeni` dosyalarının adını eski haline getirin.

**A1. Eski kütüphane yeniden analiz edilmiyor (0.0.34–0.0.36)**

- Nasıl: Yeni sürümü kurduktan sonra programı açın, **Kütüphane** panelinin altındaki "Şarkı haritası: X / Y şarkı
  analiz edildi" satırına bakın. 10 dakika sonra bir daha bakın.
- Neye bakılır:
  - Sayı bir süre düşebilir (drop güveni için şarkı haritaları yenileniyor), ama **dakikalar içinde** yeniden
    dolmalı. Şarkı başına milisaniyeler sürüyor; büyük kütüphanede en fazla 1–2 saat.
  - Bu sırada bilgisayar yavaşlamamalı, müzik takılmamalı.
  - BPM sütunu dolu kalmalı ya da kısa sürede yeniden dolmalı.
- Olmadıysa: kaç şarkınız olduğunu ve sayının ne kadar sürede dolduğunu yazın.

**A2. Pencereye sürükle-bırak (#29)**

- Nasıl: Dosya Gezgini'nden bir MP3, bir FLAC ve bir M4A şarkıyı Lyraska penceresine sürükleyin.
- Neye bakılır: sürüklerken pencerenin kenarında turuncu kesikli çerçeve ve "Bırakın: …" yazısı; bırakınca şarkılar
  kütüphaneye eklenir ve ilki çalar; altta kısa bir bildirim çıkar.
- Ayrıca: bir klasörü bırakın (kütüphaneye eklenir, taranır); bir `.txt` ya da `.wma` bırakın (anlaşılır bir "bu tür
  desteklenmiyor" mesajı).
- Olmadıysa: hata günlüğünü gönderin; içinde "Pencereye … öğe bırakıldı" satırı olup olmadığı nedeni gösterir.
- 0.0.62'de arayüzün izinleri daraltıldı (yalnızca olay dinleme ve dosya seçme penceresi): bu deneme 0.0.62 ile
  yeniden yapılmalı. Ekolayzer ve şarkı haritasını "Dosyaya kaydet" de denensin (kaydetme penceresini artık çekirdek
  açıyor).

**A3. Tek şarkı eklemek hızlı (0.0.33)**

- Nasıl: **Kütüphane → Şarkı ekle** ile kütüphanede olmayan bir şarkı seçin.
- Neye bakılır: şarkı birkaç saniye içinde listede görünür. Bütün kütüphanenin yeniden taranmasını beklemezsiniz
  ("Taranıyor…" yazısı kısa sürer).

**A4. Eski tip etiketli MP3'lerde Türkçe adlar (#27, 0.0.33)**

- Nasıl: Eskiden listede **dosya adıyla** ya da **bozuk harflerle** (Þ, Ý, Ð, ý, þ) görünen MP3'leriniz varsa
  programı açın. Açılıştaki taramada bu şarkıların etiketleri kendiliğinden bir kez yeniden okunur. Gerekirse
  **Kütüphane** panelinde "Şarkı ekle"nin yanındaki **dönen oklar** düğmesine (Kütüphaneyi yeniden tara) basın.
- Neye bakılır: tarama bitince şarkı adı, sanatçı ve albüm doğru Türkçe harflerle (Ş, İ, Ğ, ı, ş, ğ) görünür.

**A5. Üst klasör eklemek analizleri silmiyor (0.0.33)**

- Nasıl: Kütüphanede alt klasör varken (ör. `D:\Müzik\Pop`) üst klasörü (`D:\Müzik`) ekleyin.
- Neye bakılır: Pop'taki şarkıların BPM'leri kaybolmaz; "analiz edildi" sayısı düşmez.

**A6. Türkçe arama**

- Nasıl: Arama kutusuna Türkçe harfsiz yazın (ör. "gulumse", "sarki").
- Neye bakılır: "Gülümse", "Şarkı" gibi adlar bulunur.

**A7. Açılamayan dosya sürüklenince dürüst mesaj (0.0.64)**

- Hazırlık (açılamayan bir dosya): Masaüstünde sağ tık → Yeni → Metin Belgesi; içine birkaç kelime yazıp kaydedin
  ve adını `bozuk.mp3` yapın (Windows "uzantı değişsin mi" diye sorarsa **Evet**). Dosya uzantıları
  görünmüyorsa: Dosya Gezgini → Görünüm → Göster → **Dosya adı uzantıları**.
- Nasıl: `bozuk.mp3`'ü ve gerçek bir MP3'ü birlikte seçip Lyraska penceresine sürükleyin.
- Neye bakılır:
  - Gerçek MP3 kütüphaneye eklenir ve çalar.
  - `bozuk.mp3` için "Bu dosya biçimi desteklenmiyor ya da dosya bozuk ..." gibi, nedenini söyleyen bir uyarı çıkar;
    **"eklendi" denmez** ve Kütüphane panelinde o dosya için boş bir kutucuk oluşmaz.
  - (0.0.64'te `.webm` ve `.opus` da açılamıyordu; 0.0.65'ten beri açılır, bkz. A12.)
- Olmadıysa: ekrandaki mesajı ve hata günlüğünü gönderin.

**A8. Açılamayan dosya, çalan müziği susturmuyor (0.0.64)**

- Nasıl: Bir şarkı çalarken **Dosya aç** ile A7'deki `bozuk.mp3`'ü açmayı deneyin.
- Neye bakılır: hata mesajı görünür ama çalan şarkı **kesilmeden** çalmaya devam eder.

**A9. Klasördeki şarkılar bir anda kaybolursa kütüphane silinmiyor (KUT-01, 0.0.64)**

- Nasıl:
  1. Bir deneme klasörüne en az 5 şarkı koyup Lyraska'ya ekleyin; analizlerin bitmesini bekleyin.
  2. Lyraska'yı kapatın. Klasörün içindeki **bütün şarkıları** başka bir yere (ör. Masaüstü) taşıyın; klasör boş kalsın.
  3. Lyraska'yı açın.
- Neye bakılır: şarkılar **kütüphaneden silinmez**; panelde "kütüphanedeki X şarkı bulunamadı (disk takılı
  değil, ağ paylaşımı bağlı değil ya da klasör taşınmış olabilir); şarkılar kütüphaneden çıkarılmadı." uyarısı görünür.
- Sonra: şarkıları klasöre geri koyup **Yeniden tara**'ya basın; uyarı kaybolur ve analizler yerindedir.

**A10. Çok sayıda kutucuk listeyi ekrandan itmiyor (0.0.64)**

- Nasıl: **Şarkı ekle** ile bir seferde 30'dan fazla şarkı seçin (ya da 30'dan fazla şarkıyı pencereye sürükleyin).
- Neye bakılır: Kütüphane panelindeki kutucuk alanı belli bir yüksekliği aşınca kendi içinde kayar; şarkı listesi
  ekrandan kaybolmaz.

**A11. Bozuk kütüphane dosyası kenara alınıyor (KUT-02, 0.0.64; isteğe bağlı)**

- Nasıl:
  1. Lyraska'yı kapatın.
  2. Dosya Gezgini'nin adres çubuğuna `%LOCALAPPDATA%\io.github.gozlemesevdalisi.lyraska` yazıp Enter'a basın.
  3. **Önce yedek alın:** `library.sqlite3` dosyasını başka bir klasöre kopyalayın.
  4. Orijinal `library.sqlite3` dosyasını Not Defteri ile açıp içeriğini silin, "deneme" yazıp kaydedin.
  5. Lyraska'yı açın.
- Neye bakılır: program açılır, kütüphane boştur; aynı klasörde `library.sqlite3.bozuk-...` adlı bir dosya
  oluşmuştur (bozuk dosya silinmeden saklanmıştır).
- Geri dönmek için: Lyraska'yı kapatın, yeni `library.sqlite3` dosyasını silin, kopyaladığınız yedeği yerine koyun.

**A12. `.opus` ve `.webm` şarkılar çalıyor (0.0.65)**

- Nasıl: YouTube'dan indirdiğiniz (ör. yt-dlp ile) bir `.webm` ya da `.opus` dosyasını pencereye sürükleyin; bir
  tane de **Dosya aç** ile açın. Şarkının ortasına tıklayıp sarın.
- Neye bakılır: şarkı çalar, süresi görünür, sarınca tıkladığınız yerden devam eder; birkaç saniye içinde BPM ve
  şarkı haritası gelir. `.webm`'de şarkı adı etiketi yoksa dosyanın içindeki başlık (Segment başlığı) şarkı adı olur
  (0.0.65'te dosya adı görünürdü; #267'den sonra düzeldi, bu sürümde denenmedi); sanatçı ve albüm etiketleri varsa
  görünür.
- Olmadıysa: dosyanın adını, ekrandaki mesajı ve hata günlüğünü gönderin.

**A13. Klasöre sonradan eklenen şarkı kendiliğinden görünüyor (0.0.72)**

- Nasıl: Lyraska açıkken, kütüphanedeki bir klasöre (ör. `D:\DLP`) yt-dlp ile bir şarkı indirin ya da Dosya
  Gezgini'nden bir şarkı kopyalayın. Sonra o klasörden bir şarkıyı silin (Geri Dönüşüm Kutusu'na atmak yeter).
- Neye bakılır: **Yeniden tara**'ya basmadan ve programı kapatıp açmadan, yeni şarkı birkaç saniye içinde listede
  görünür; silinen şarkı birkaç saniye içinde listeden kalkar.
- Olmadıysa: klasörün yerini (yerel disk mi, USB mi, ağ sürücüsü mü) ve hata günlüğünü gönderin.

**A14. Kütüphanedeki USB bellek güvenle çıkarılabiliyor (0.0.72)**

- Nasıl: Bir USB belleği (ya da harici diski) kütüphaneye klasör olarak ekleyin. Lyraska açıkken (şarkı çalmıyorken)
  ekranın sağ altındaki USB simgesine tıklayıp **Donanımı güvenle kaldır**'ı seçin ve belleği çıkarın. Belleği iki
  dakikadan uzun çıkarık bırakın, başka bir bilgisayarda içine bir şarkı ekleyin, sonra yeniden takın.
- Neye bakılır: Windows "Donanım güvenle kaldırılabilir" der; "Bu aygıt şu anda kullanılıyor" uyarısı **çıkmaz**.
  Bellek çıkarıkken şarkıları listeden **silinmez**. Yeniden takınca en geç birkaç dakikada, **Yeniden tara**'ya
  basmadan, başka bilgisayarda eklenen şarkı listede görünür.
- Olmadıysa: hangi adımda olmadığını (uyarı mı çıktı, şarkılar mı silindi, yeni şarkı mı gelmedi) ve hata günlüğünü
  gönderin.

**A15. Drop doğru yerde (0.0.73)**

- Nasıl: Dropu belli olan (NCS gibi) 5–10 şarkı açın; her birinde **İşaretle** panelinde şarkıyı dinlerken drop
  anlarında `D`'ye basın (kılavuz: `docs/ISARETLEME.md`). Panel programın bulduğuyla karşılaştırır.
- Neye bakılır: paneldeki şarkı haritası şeridinde ▼ (programın dropu) ile ▲ (sizin işaretiniz) üst üste; drop
  sayacı gerçek drop anında sıfırlanıyor; dropu olmayan sakin şarkıda ▼ yok.
- Olmadıysa: hangi şarkıda, hangi saniyede (erken mi, geç mi, hiç mi) olduğunu yazın; işaret dosyalarınızı
  gönderin (İşaretle panelindeki **İşaret klasörünü aç** düğmesi). İçlerinde ses yoktur, yalnızca zamanlar vardır.

**A16. Tempo (BPM) yarım ya da iki kat değil (0.0.90)**

- Nasıl: Kütüphanede (BPM sütunu) bir drum and bass (170'ler), bir trap ya da dubstep (140), bir hip-hop (85–95),
  bir yavaş balad (60–72) ve birkaç Türkçe pop/arabesk şarkıya bakın (ritim bir kez yeniden hesaplanır; birkaç
  dakika sürebilir).
- Neye bakılır: BPM şarkının hissettirdiği hızda; DnB 87, dubstep 70 ya da Türkçe pop 190 gibi yarısı/iki katı yok.
- Olmadıysa: şarkının adını ve görünen BPM'i yazın ("dubstep 128" çıkan şarkının adı da istenir).

**A17. Sıradakine ekle / Sıranın sonuna ekle (bu sürüm)**

- Nasıl: Kütüphanede bir albümü çalmaya başlayın, çekmeceyi yeniden açın (Kütüphane düğmesi). Şarkı satırının
  üstüne gelin: adın sonunda iki küçük düğme çıkar (üç satırlı simgeler). Birincisi **Sıradakine ekle**, ikincisi
  **Sıranın sonuna ekle**. Satırı seçip `Q` (sıradakine) ve `Shift+Q` (sona) tuşlarını da deneyin. Albüm, sanatçı ve
  çalma listesi sayfalarındaki **+ Sıraya ekle** menüsü sayfadaki bütün şarkıları ekler. Aynı şarkıyı iki kez
  ekleyebilirsiniz. **Karışık çal** açıkken de deneyin.
- Neye bakılır: eklenince listenin üstünde kısa bir yazı çıkar ("Sıradakine eklendi: …"). Çalan şarkı kesilmez.
  **Sıradakine ekle** denen şarkı çalandan hemen sonra, karışık çal açıkken de, çalar (alttaki sıra sayacı 1 büyür);
  **Sona ekle** denen şarkı sıranın en sonunda çalar. Şarkılar arasında boşluksuz geçiş bozulmaz. Hiçbir şey çalmıyorken
  eklerseniz eklenen şarkı(lar) hemen çalmaya başlar.
  Akıllı geçiş açıkken şarkının son saniyelerinde de ekleyin. Karışık çal kapalıyken eklenen şarkılar, sonra karışık
  çal açılırsa yeniden karışır (eklediğiniz sıra korunmaz).
- Olmadıysa: hangi düğmeye bastığınızı, karışık çal açık mıydı ve ne çaldığını yazın.

## B. Çalma ve ses

**B1. Ses kalitesi (#25)**

- Nasıl: İyi bildiğiniz birkaç şarkıyı (MP3 ve FLAC) kulaklıkla dinleyin. **Ayarlar → Sesin yolu** satırına bakın.
- Neye bakılır: ses doğal; cızırtı, boğukluk, hız/ton farkı, kesilme yok. Gariplik varsa türünü ve "Sesin yolu"
  satırında yazanı bildirin.

**B2. Ses yüksekliği eşitleme (0.0.28; geçiş #55, 0.0.38)**

- Nasıl: Çok yüksek kaydedilmiş bir şarkı (yeni bir pop) ile sessiz kaydedilmiş bir şarkıyı (eski bir kayıt)
  kütüphaneden **sırayla** çalın: önce sessiz olan, sonra yüksek olan. **Ayarlar → Ses yüksekliği eşitleme**'yi
  kapatıp açarak karşılaştırın.
- Neye bakılır: açıkken iki şarkı yaklaşık aynı yükseklikte çalar. Yüksek şarkının ilk anı patlamaz ya da ezik
  çalmaz; geçişte ani sıçrama olmaz.

**B3. Duraklatma, sarma ve şarkı değiştirirken "tık" yok (0.0.23)**

- Nasıl: Çalarken **Boşluk** ile duraklatıp devam edin; ← → ile sarın; şeride tıklayın; sonraki şarkıya geçin.
- Neye bakılır: hiçbirinde "tık" ya da "pat" sesi yok; ses yumuşakça kısılıp açılıyor.

**B4. Boşluksuz geçiş (tık düzeltmesi #54, 0.0.38)**

- Nasıl: Şarkıların birbirine bağlı olduğu bir albüm (canlı kayıt ya da kesintisiz bir albüm) çalın. CD'den
  alınmış (44,1 kHz) bir albüm en iyisi: Windows'taki çoğu aygıt 48 kHz'te çalışır, o zaman şarkı dönüştürülür.
- Neye bakılır: şarkılar arasında boşluk ya da tık yok; ses sınırda kesintisiz sürer.

**B5. Kulaklık çıkarılınca (0.0.23)**

- Nasıl: Çalarken kulaklığı çıkarın, sonra **Çal**'a basın; kulaklığı geri takıp yine deneyin.
- Neye bakılır: program çökmez; Çal'a basınca o anki aygıtta kalınan yerden sürer.

**B6. Bit-perfect (özel mod, 0.0.28)**

- Önce: kulaklığı çıkarın ya da sesi kısın (özel modda Windows ses düzeyi çalışmayabilir).
- Nasıl: **Ayarlar → Bit-perfect** açın, bir FLAC çalın.
- Neye bakılır: "Sesin yolu" satırında "bit-perfect (özel mod, … bit)" yazar; diğer programların sesi duyulmaz. Açılamazsa
  nedeni yazar ve ses normal yoldan çalar. Denedikten sonra kapatın.
- Sonuç (5 Kasım 2026, sahibi): şarkı yerine "uyarı sesi gibi" vızıltı. Neden: yoklamalı özel mod Realtek'te
  arabelleği boşaltmıyordu; artık açılışta ölçülüp olaylı moda geçiliyor (Realtek'te 44,1/48/96 kHz 24 bit hız
  1,00). Yeniden denenecek: şarkı normal çalar; duraklat, sar ve şarkı sonu (B11) da denenir.
- Bilinen ve kabul edilen (5 Kasım 2026, sahibinin kararı): başlarken, sarınca ve duraklatıp sürdürürken ses 10 ms'de
  yumuşakça açılıp kapanır (tık olmasın); arada her örnek aynen gider. Ayarlar'daki yazıda da yazar.

**B7. Uzun çalma, takılma yok**

- Nasıl: Bir saat boyunca kütüphaneden çalın (başka işler yaparken de olur).
- Neye bakılır: ses hiç takılmaz; **Ayarlar → Sesin yolu** altında "Kesinti: 0".

**B8. "Önceki" ve çalma sırası (#51, #52, 0.0.37)**

- Nasıl: Kütüphanede bir albümün ikinci şarkısına çift tıklayın; ilk 3 saniye içinde **Önceki**'ye basın. Sonra bir
  şarkı açılırken (hemen) başka bir şarkıya çift tıklayın.
- Neye bakılır: "Önceki"de ilk şarkı çalar, altta "1 / …" yazar ve şarkı bitince ikinciye geçer. İkinci denemede son
  çift tıkladığınız şarkı çalar ve sıra yazısı ona göredir.

**B9. Kör test (ABX, 0.0.40)**

- Önce: aynı şarkının iki sürümü gerekir, ör. bir FLAC ve ondan yapılmış bir MP3 (ya da iki farklı MP3: 128 ve
  320 kbps). İkisi aynı kayıttan olmalı.
- Nasıl: çekmecede **Kör test** sekmesini açın. **A** ve **B** satırlarındaki **Seç** ile iki dosyayı seçin;
  **Testi başlat**. Kulaklıkla **A**, **B** ve **X**'i istediğiniz kadar dinleyin, **X = A** ya da **X = B** deyin.
  16 deneme sürer; istediğiniz an **Testi bitir** ile çıkabilirsiniz.
- Neye bakılır:
  - A, B ve X arasında geçerken ses **aynı yerden** sürer; tık ya da boşluk yok, ses yüksekliği sıçramaz.
  - Bölümün sonunda ses yumuşakça başa döner.
  - Üstte "seviye farkı … dB eşitlendi · kayma … ms düzeltildi" yazabilir; bu normaldir.
  - Sonunda kaç doğru yaptığınız ve bunun şansla çıkma olasılığı yazar.
  - Test bitince ya da **Testi bitir**'e basınca önceden çalan şarkı kaldığı yerde (duraklatılmış) geri gelir.
  - İki farklı şarkı seçerseniz "aynı kayda benzemiyor" der, test başlamaz; çalan şarkı kesilmez.
- Bildirin: hangi iki dosyayla denediniz ve sonuç (ör. "FLAC – MP3 320: 16'da 9, ayırt edilemedi").

**B10. Bozuk dosya sırayı durdurmuyor (#74, 0.0.46)**

- Önce: kütüphanedeki bir klasöre uzantısı `.mp3` olan ama ses olmayan bir dosya koyun (ör. bir metin dosyasını
  `bozuk.mp3` diye kopyalayın) ve kütüphaneyi yeniletin.
- Nasıl: o klasörde `bozuk.mp3`'ten önceki şarkıyı çalın, sonuna kadar bekleyin (ya da **Sonraki**'ye basın).
- Neye bakılır: bozuk dosya atlanır, bir sonraki şarkı çalar; **Önceki/Sonraki** düğmeleri açık kalır. Bozuk
  dosyaya elle tıklarsanız hata mesajı çıkar ama sıra yine çalışır.

**B11. Özel modda şarkı sonu (#79, 0.0.46)**

- Nasıl: **Ayarlar → Bit-perfect** açıkken bir şarkıyı sonuna kadar dinleyin; **Sesin yolu** satırında "özel mod"
  yazmalı.
- Neye bakılır: şarkının son saniyesi bir kez çalar, tekrar etmez, sonda tık ya da hırıltı yok; sonraki şarkı
  başlar.

**B12. 24 bit şarkı, 16 bit aygıt (#79, 0.0.46)**

- Önce: 24 bit bir FLAC gerekir (çoğu yüksek çözünürlüklü indirme). Ses aygıtı Windows'ta 16 bit'e ayarlı olsun
  (Ses ayarları → aygıt özellikleri → Gelişmiş → "16 bit, 44100 Hz").
- Nasıl: Bit-perfect açıkken şarkıyı çalın; **Ayarlar → Sesin yolu**'na bakın.
- Neye bakılır: program özel modu açmaz; "şarkı 24 bit, aygıt özel modda en çok 16 bit kabul ediyor; bit-perfect
  yerine paylaşımlı yol kullanıldı" benzeri bir açıklama yazar. Ses normal çalar.

**B12b. Küçültülmüş pencerede şarkılar arası sessizlik (DENETIM U2)**

- Önce: farklı örnekleme hızlı iki FLAC (ör. 44,1 kHz ve 96 kHz) ya da kanal sayısı farklı iki şarkı; ikisi de
  kısa olabilir ama her biri en az 1 dk olsun. **Ayarlar → Bit-perfect** açık.
- Nasıl: iki şarkıyı art arda sıraya koyup ilkini çalın, hemen **pencereyi küçültün** ve en az 5 dk bekleyin
  (tek şarkı 5 dk'dan kısaysa listeyi tekrarlayan 3-4 şarkıyla uzatın). Bir şarkıdan ötekine geçişte ses aralarını
  telefon kronometresiyle ölçün; sonra pencereyi açıp sıranın doğru yerde olduğuna ve "Sıradaki"nin güncellendiğine
  bakın.
- Neye bakılır: şarkılar arasındaki sessizlik **yaklaşık 2 saniye** (bitiş + 1,5 sn bekleme + aygıt açılışı) olmalı,
  eskisi gibi 1 dakikaya varmamalı. Pencere açıkken (küçültülmeden) geçiş eskisi gibi hızlı kalmalı ve şarkı iki kez
  başlamamalı. Süreyi ve (varsa) şarkının başında tekrar/kesinti duyup duymadığınızı yazın.

**B12c. Bit-perfect'te aygıt meşgulken şarkı geçişi (DENETIM U2)**

- Önce: B12b'deki gibi farklı örnekleme hızlı iki FLAC, art arda sırada; **Bit-perfect** açık. İlk şarkı bitmeden
  başka bir programı (ör. özel modu isteyen bir çalar) aygıtı özel modda tutacak biçimde açın.
- Nasıl: ilk şarkının bitmesini bekleyin; pencere açık da olsun, küçültülmüş de olsun deneyin.
- Neye bakılır: ses bir kesinti sonrası paylaşımlı yoldan sürer ("başka bir program" açıklaması Sesin yolu'nda
  yazar). Aygıt hiç açılamıyorsa program takılmaz: açılamayan şarkıyı atlayıp sıradakini dener, hata yazısı çıkar,
  "Sonraki" ve **Çal** çalışmaya devam eder. Ne olduğunu ve kaç saniye sessizlik olduğunu yazın.

**B12d. Dinleme geçmişi (otomatik DJ seçimi S1)**

- Nasıl: birkaç şarkıyı farklı biçimde dinleyin: biri sonuna kadar, biri ilk 10 saniyede **Sonraki**, biri ortada
  **Durdur**; bir kez de pencereyi küçültüp şarkının kendiliğinden bir sonrakine geçmesini bekleyin. Sonra
  **Ayarlar → Dinleme geçmişi**'ne bakın; **Dinleme geçmişini sil**'e basıp onay sorusunu görün ve onaylayın.
- Neye bakılır: kayıt sayısı dinlediğiniz şarkı sayısı kadar artar (0,5 sn'den kısa açılışlar sayılmaz); silince
  sayı 0 olur ve program çalmaya devam eder. Geçmiş yalnızca bilgisayarınızda durur, hiçbir yere gönderilmez.
  Sayının doğru olup olmadığını ve silmenin çalışıp çalışmadığını yazın.

**B12e. Beğen / beğenme düğmesi (S1; B12d'deki dinleme geçmişi maddesine ek)**

- Nasıl: bir şarkı çalarken çalma düğmelerinin yanındaki başparmak düğmelerinden **Beğen**'e basın; düğme renklenir.
  Aynı düğmeye tekrar basın (geri alınır), sonra **Beğenme**'ye basın, başka şarkıya geçip geri dönün. Sinema
  görünümünde (boşta) düğmeler diğer düğmelerle birlikte gizlenir.
- Neye bakılır: yalnızca seçilen düğme renkli kalır; şarkıya geri dönünce son seçiminiz görünür; başka şarkıya
  taşınmaz. Şimdilik yalnızca kaydedilir (otomatik DJ henüz yok). **Dinleme geçmişini sil** seçimleri de siler.

**B13. Kulaklık takınca ses kulaklığa geçer (SES-01, 0.0.52)**

- Nasıl: hoparlörden şarkı çalarken 3,5 mm kulaklık takın (ya da Bluetooth kulaklık bağlayın). Sonra kulaklığı
  çıkarın.
- Neye bakılır: 1 saniye içinde ses kulaklıktan sürer; şarkı kaldığı yerden devam eder, durmaz, baştan başlamaz.
  Kulaklığı çıkarınca ses hoparlöre döner; **Çal**'a basmak gerekmez. **Sesin yolu** satırında yeni aygıtın adı
  yazar. Hiç aygıt kalmazsa (tek aygıt çıkarıldı) hata yazısı çıkar; aygıt gelince **Çal** ile sürer.

**B14. Şarkı değiştirirken görseller donmuyor (SES-02, 0.0.52)**

- Nasıl: görseller açıkken şarkı çalarken başka şarkıya tıklayın ve ilerleme çubuğunda ileri geri sarın; mümkünse
  yavaş bir diskteki (USB bellek, ağ paylaşımı) şarkıyla da deneyin.
- Neye bakılır: tıkladığınız anda görsel sahne akmaya devam eder (donup atlamaz); yeni şarkı birkaç yüz ms'de
  başlar. Çok kısa aralıklarla iki şarkıya art arda tıklarsanız son tıkladığınız çalar.

**B15. İlk ses gecikmesi (SES-04, 0.0.52)**

- Nasıl: **Ayarlar → Ses yüksekliği eşitleme** açıkken daha önce hiç çalmadığınız (analizi yapılmamış) uzun bir
  şarkıyı açın.
- Neye bakılır: ses en geç ~0,2 sn'de başlar (önceki sürümde 0,6 sn'ye kadar sessizlik vardı); ilk saniyelerde
  seviye duyulur biçimde sıçramaz (yavaş, hafif bir düzelme olabilir).

**B16. Ağır yükte takılma yok (SES-03, 0.0.52)**

- Nasıl: büyük bir klasör yeni eklenmişken (arka plan analizi sürerken; Ayarlar'da "analiz ediliyor" sayısı
  düşerken) şarkı çalın, bu arada tarayıcıda video açın.
- Neye bakılır: ses takılmaz; **Ayarlar → Program** altındaki takılma sayacı 0 kalır. (Ses iş parçacığı artık
  Windows'un "Pro Audio" önceliğinde.)

**B17. Windows ses iyileştirmeleri Lyraska'nın sesine dokunmuyor (Raw modu, 0.0.99'dan sonra)**

- Nasıl: Windows'ta **Ayarlar → Sistem → Ses → (hoparlörünüz ya da kulaklığınız) → Ses iyileştirmeleri**'ni açın
  (varsa "Ses yüksekliği eşitleme" de). Lyraska'da bir şarkıyı **paylaşımlı modda** (bit-perfect kapalı) çalın,
  sonra **Ayarlar → Hata günlüğü**'nü açın.
- Neye bakılır: günlükte "Paylaşımlı ses Raw modda: Windows ses iyileştirmeleri uygulanmıyor" satırı görünür ve ses
  iyileştirmeleri açıkken de kapalıyken de aynı duyulur. Günlükte "sürücü Raw modu desteklemiyor" yazıyorsa ses
  kartı sürücüsü bu modu sunmuyor demektir; o zaman iyileştirmeleri Windows'tan kapatmak gerekir.

**B18. Akıllı geçiş: planlı geçiş ve bas takası (düğme, K9 kör testi)**

- Önce: kütüphanede tempoları birbirine yakın (en çok %8 fark) dans/elektronik iki üç şarkı; analizleri bitmiş olsun
  (kütüphane ilerlemesi sönmüş). **Ayarlar → Ses → Akıllı geçiş** başta **Kapalı** görünür; **Açık** yapın.
- Nasıl: o şarkıları karışık sırada çalın, şarkı kendiliğinden bitsin (elle "Sonraki" geçiş yapmaz). Sonra aynı
  şarkıları **Kapalı** ile bir kez daha çalın. Ayrıca: bir albümü sırasıyla ve **Bit-perfect** açıkken çalın.
- Neye bakılır: Açıkken hizalanabilen çiftlerde şarkılar vuruşu tutturup birbirine geçer; geçişin ortasında bas bir
  şarkıdan ötekine devrilir (iki bas üst üste binmez), ses zıplamaz. Hizalanamayan çiftte (tempo çok farklı, ritmi
  belirsiz) karışım olmaz, şarkılar boşluksuz art arda çalar; hiçbir yerde düz eşit güçlü solma duyulmaz. Albüm sırasında
  ve bit-perfect'te geçiş yok. Kapalıyken eskisi gibi boşluksuz. Hangisini beğendiğinizi (Açık / Kapalı) yazın:
  varsayılan buna göre belirlenecek.

## C. Ekolayzer ve bas

**C1. Bas ve Derinlik (0.0.29)**

- Nasıl: Kulaklıkla **Ekolayzer**'ı açın; büyük **Bas** sürgüsünü 0'dan 18'e getirin; **Derinlik**'i %0'dan %100'e.
- Neye bakılır: bas belirgin artar, ses bozulmaz ve kısılmaz; Derinlik'le bas notalarının altında gümbürtü eklenir.

**C2. Vuruş (0.0.31)**

- Nasıl: Davullu bir şarkıda **Ekolayzer → Vuruş** sürgüsünü %0'dan %100'e getirin. **Kulüp** hazır ayarını deneyin
  (vuruş %70).
- Neye bakılır: davul vuruşunun ilk anı "göğse çarpar"; bas gitar ve uzun bas notaları şişmez.

**C3. Küçük hoparlör bası (0.0.29)**

- Nasıl: Dizüstü bilgisayarın kendi hoparlöründe **Küçük hoparlör** hazır ayarını seçin; **Küçük hoparlör bası**
  anahtarını açıp kapatın.
- Neye bakılır: açıkken bas hissi belirgin artar (hoparlör çalamadığı derin bas yerine harmoniklerini çalar).

**C4. Kulaklık düzeltmesi (AutoEq)**

- Nasıl: autoeq.app'ten kulaklığınızın "Equalizer APO" (ParametricEQ.txt) dosyasını indirin; **Ekolayzer →
  Kulaklık profili** ile yükleyin; açıp kapatın.
- Neye bakılır: profil adı görünür; açıkken ses dengesi değişir; kapalıyken eski hâline döner.
- 0.0.53'ten beri Equalizer APO'nun bütün süzgeç türleri okunur (REW gibi programların dosyaları da): LS/HS, eğimli
  raflar ("LSC 6 dB"), "BW Oct", LP, HP, BP, NO, AP. Elinizde böyle bir dosya varsa yükleyin; Equalizer APO'da
  nasıl duyuluyorsa Lyraska'da da öyle duyulmalı. Okunamayan satır olursa hangi satır olduğu yazar.

**C4b. Hazır kulaklık listesi (kulaklık paketi, 13 Kasım 2026)**

- Önce paketi hazırlayın (bir kez; başka program gerekmez): tarayıcıda
  <https://github.com/Allenwalkerr/Lyraska/raw/main/src-tauri/kulaklik-paketi/hazirla.ps1> adresini açın,
  **Ctrl+S** ile kaydedin. Kaydettiğiniz `hazirla.ps1`'e sağ tıklayın → **PowerShell ile çalıştır** (Windows 11'de bu
  seçenek sağ tık menüsünde **Daha fazla seçenek göster**'in altında olabilir). Betik AutoEq'in yalnızca hazır
  profillerini indirir (8 850 dosya, ~4,3 MB; Claude'un makinesinde curl ile 16 paralel indirmede 51 sn sürdü,
  PowerShell'de ve sizin bağlantınızda süre farklı olabilir), her dosyayı denetler ve sonunda yeşil **Bitti** ile
  `D:\Lyraska-calisma\kulaklik-paketi\AutoEq` klasörünü gösterir (D: yoksa İndirilenler\Lyraska-kulaklik-paketi;
  Ton paketiyle aynı düzen). Kırmızı **HATA** çıkarsa paket hazır değildir; ne yapılacağı altında yazar (ör. "GitHub'ın
  saatlik sınırı doldu; bir saat sonra yeniden çalıştırın"). Yeniden çalıştırınca kaldığı yerden sürer: inen dosyalar ve
  dosya listesi (`liste.json`) yeniden istenmez. İsterseniz bilgisayarınızdaki Claude oturumuna "kulaklık paketini
  hazırla" demeniz yeter. (AutoEq'in tamamını ZIP olarak indirmek gerekmez: o sürümde depo açılınca 1,15 GB.)
- Nasıl: Lyraska → **Ekolayzer → Kulaklık düzeltmesi** → **AutoEq klasöründen kur** → betiğin gösterdiği `AutoEq`
  klasörünü seçin. "Kulaklık paketi kuruldu: 8.850 profil" yazar. **Kulaklığını ara** kutusuna modelinizi yazın (ör.
  "hd650", "Sennheiser HD 650", "beyer dt 770", "b&o"), listeden seçin (fare ya da ↓ ve Enter).
- Neye bakılır: aynı kulaklığın birden çok ölçümü kaynağıyla ayrı satırda ("oratory1990 / Harman kulak üstü 2018 ·
  önerilen"); seçince profil adı görünür, düzeltme açılır ve ses C4'te elle yüklediğinizle aynıdır. **Paketi yenile**
  aynı kurulumu yeniden yapar; **Paketi kaldır** onay ister, aramayı kapatır, uygulanmış düzeltme kalır. Paket kurulu
  değilken elle yükleme eskisi gibi çalışır. Program internete bağlanmaz (indirmeyi betik yapar).
- **Bu paket test-surumu Release'ine ya da herhangi bir herkese açık yere asla konmaz** (ölçüm verisinin lisansı
  belirsiz; yalnızca bu bilgisayarda kullanılır). `npm run check:rules` iş akışlarında ve kurulum ayarlarında paketin
  adı geçerse durdurur.

**C5. Parametrik ekolayzer (0.0.53)**

- Nasıl: **Ekolayzer** panelinin üstünde **Parametrik**'i seçin. Grafikteki numaralı yuvarlakları sürükleyin
  (sağa-sola frekans, yukarı-aşağı kazanç; Shift basılıyken ince ayar). Fare tekerleği seçili bandın Q'sunu
  (genişliğini) değiştirir; boş bir yere çift tıklamak bant ekler. Alttaki kutulara değer de yazabilirsiniz ("2,5k",
  "−3,5").
- Neye bakılır:
  - Ses sürüklerken tıksız değişir; eğri duyduğunuzu gösterir.
  - **A/B karşılaştır** ekolayzersiz dinletir ama ses yüksekliği aynı kalır (yüksek olan daha iyi gelir yanılgısı
    olmasın).
  - **Dosyaya kaydet** ile kaydedilen dosya Equalizer APO'da aynı duyulur (tasarım "Equalizer APO ile aynı"
    seçiliyken bire bir).
  - Programı kapatıp açınca ayarlar yerinde.
- Bildirin: kullanması rahat mı, eksik bir şey var mı?

**C6. Crossfeed (0.0.54)**

- Nasıl: kulaklıkla dinleyin. **Ekolayzer** panelinde kulaklık düzeltmesinin altındaki **Crossfeed**'i açın; dört
  hazır ayarı (Hafif, Orta, Güçlü, Hoparlör gibi) sırayla deneyin. Sesleri sola-sağa sert ayrılmış eski bir kayıt
  (ör. 60'ların stereo kayıtları) farkı en iyi gösterir.
- Neye bakılır:
  - Ses "kafanın içinden" önünüze, hoparlörden dinler gibi çıkmalı; yalnız bir kulakta çalan çalgılar artık
    öbür kulakta da hafifçe duyulmalı.
  - **Vokal ve bas aynı kalmalı** (ne inceltmeli ne şişirmeli); açıp kapatınca ortadaki ses değişmemeli.
  - Açıp kapatırken ve hazır ayar değiştirirken tık olmamalı.
  - Hoparlörle dinlerken kapalı tutun (hoparlör zaten bunu yapar).
- Bildirin: hangi hazır ayar size en doğal geldi, varsayılan o olsun mu?

## D. Görseller

**D1. Kuzey ışıklarının manzaraları (#30, 0.0.30)**

- Nasıl: **Gece göğü** sahnesinde (1 tuşu) bir şarkı çalın; **Ayarlar → Gece göğü**'nde **Göl**, **Korona** ve
  **Karlı vadi**'yi sırayla deneyin.
- Neye bakılır ve bildirin: hangisini en çok beğendiniz, hangisi varsayılan olsun, kalmasını istemediğiniz var mı?
  Işıklar göz kamaştırıcı ama rahatsız edici olmamalı.

**D2. Akıcılık (0.0.33)**

- Nasıl: Büyük kütüphaneyle bir şarkı çalarken **Kütüphane** panelini açık bırakın; sahneleri 1–5 tuşlarıyla
  değiştirin.
- Neye bakılır: görüntü takılmadan akar (saniyede 60 kare); panel açıkken de kapalıyken de aynı.

**D3. Drop sayacı, şeritteki DROP ve gökyüzünün gerilmesi (0.0.36, 0.0.39)**

- Nasıl: Belirgin drop'u olan bir elektronik şarkı çalın; drop'tan 30 saniye önce sağ altta "Drop yaklaşıyor"
  sayacı çıkmalı. Sonra drop'u olmayan sakin bir şarkı çalın.
- Neye bakılır: sayaç gerçek drop'ta sıfıra iner; alttaki şeritte o noktada "DROP" yazar; gökyüzü drop'a doğru
  gerilir ve drop'ta açılır. Sakin şarkıda ve "drop olmayan" yerlerde üçü de olmaz (hepsi aynı droplara bakar).
  Yanlış yerde çıkan ya da gerçek drop'ta çıkmayan drop'u şarkı adı ve saniyesiyle bildirin.

**D4. Albüm kapakları (0.0.32)**

- Nasıl: İçinde kapak resmi olan şarkılar çalın (çoğu MP3, FLAC, M4A'da vardır).
- Neye bakılır: kapak büyük başlığın solunda ve "Sıradaki" kartında görünür. Kapağı olmayan şarkıda albüm adından
  özgün renkli bir kapak.

**D5. Arayüzün renkleri bölüme uyuyor (0.0.32)**

- Nasıl: Nakaratı belirgin bir şarkıyı **Gece göğü**'nde çalın.
- Neye bakılır: nakarata geçince gökyüzüyle birlikte sürgülerin ve ışıkların rengi 2–3 saniyede yumuşakça değişir;
  ani parlama yok.

**D6. Diğer sahneler ve Görsel Yönetmen (VU ve spektrum 0.0.41)**

- Nasıl: **Gece otoyolu** (2), **VU ibreleri** (3), **Spektrum** (4) sahnelerinde drop'lu bir şarkı çalın.
- Neye bakılır: otoyolda çizgiler vuruşla, lambalar ölçü başıyla akar; drop'tan önce ufka çekilip drop'ta açılır.
  VU ibreleri ve spektrum sesle birlikte oynar.
- VU ve spektrumda ölçerlerin arkasında hafif bir ışık halesi var: rengi alttaki şeritte o bölümün rengi; sakin
  bölümde kısık, yoğun bölümde canlı. Drop'tan önce hale daralır (spektrumda tepe noktaları havada asılı kalır),
  drop'ta açılır. Değişimler yumuşak olmalı; ani parlama yok.

**D7. Epilepsi güvenli modu ve "animasyonları azalt"**

- Nasıl: **Ayarlar → Epilepsi güvenli modu**'nu açın. Ayrıca Windows'ta **Ayarlar → Erişilebilirlik → Görsel
  efektler → Animasyon efektleri**'ni kapatıp programı yeniden açın.
- Neye bakılır: güvenli modda görüntü belirgin biçimde sakinleşir, ekranda "Güvenli mod" yazar; animasyonlar
  kapalıyken hareket azalır. Hiçbir durumda ani tam ekran parlama yok.

**D8. Sinema görünümü**

- Nasıl: Çalarken fareye ve klavyeye birkaç saniye dokunmayın.
- Neye bakılır: düğmeler ve yazılar çekilir, yalnızca sahne kalır; fare kıpırdayınca geri gelir.

**D9. Gece sürüşü (0.0.44)**

- Nasıl: Üstteki **Gece sürüşü** düğmesine (ya da 5 tuşuna) basın, bir şarkı çalın; fareye birkaç saniye dokunmayın
  (sinema görünümü).
- Neye bakılır: ön camdan gece otoyolu (çizgiler vuruşla, lambalar ölçü başıyla); torpidoda teyp: kasetin
  makaraları çalarken döner, nokta matris ekranda sanatçı ve şarkı adı kayar, altında spektrum; iki VU ibresi sesle
  oynar; çal düğmesinin halkası yanar. Teyp, düğmeler ve başlık görünürken kısık durur, sinema görünümünde yavaşça
  belirir. Hiçbir yerde marka adı ya da logosu yok. Ani parlama yok.
- Bildirin: beğendiniz mi, değişmesini istediğiniz bir şey var mı (renk, teybin boyutu, kaset)?

**D10. Hızlı tempoda nabız düzenli (#80, 0.0.47)**

- Nasıl: 170–180 BPM bir şarkı (drum and bass ya da hızlı bir rock) çalın; **Gece göğü** ya da **Gece otoyolu**
  sahnesinde bir dakika izleyin. Sonra **Ayarlar → Epilepsi güvenli modu**'nu açıp aynı şarkıyı izleyin.
- Neye bakılır: nabız düzenli; "bir hızlı bir yavaş" diye gidip gelmiyor (iki vuruşta bir atar). Güvenli modda
  saniyede en çok bir kez, yine düzenli.

**D11. Bluetooth'ta şarkı geçişi (#80, 0.0.47)**

- Nasıl: Bluetooth kulaklıkla **Ayarlar → Ses gecikmesi**'ni ölçün ya da 200 ms yapın. Kütüphaneden art arda iki
  şarkı çalın, ilkinin bitişini izleyin.
- Neye bakılır: ilk şarkının son vuruşları görsellerde görünür; ikinci şarkı başlarken görseller donup
  beklemez, kulağınıza gelenle birlikte geçer.

**D12. Işık Ustası (0.0.96)** — sahibinin kararıyla kaldırıldı (30 Ekim, 0.0.99); denenmesi gerekmez.

**D13. "Kendi resmin" çubukları orijinal kadar canlı (0.0.98; yumuşak tavan 0.0.99)**

- Nasıl: "Kendi resmin" sahnesinde Flying High'ı (ya da başka bir şarkıyı) çalın; YouTube'daki orijinalle aynı
  saniyelere bakın.
- Neye bakılır: orta ve sağdaki çubuklar da oynuyor (eskiden yalnız soldaki bas); çubuklar sesle aynı anda; bas en
  yüksek yerde ekranın ortasını aşmıyor; bas ağırlıklı şarkıda (trap, rap) bas çubukları tepede donmuyor. Çubuk rengi
  saf ve canlı (kızıl-pembe resimde saf kırmızı); mavi ya da yeşil bir resimle de bir kez bakın.
- Bildirin: fazla mı uzun, hâlâ pasif mi.

**D14. Otomatik DJ paneli, ilk sürüm (F6 v1)**

- Nasıl: kütüphanenizde şarkıların analizi bitmişken sağ çekmecede "Otomatik DJ" sekmesini açın; "Set öner"e basın
  (önce varsayılanlarla: 12 şarkı, yükselen tek tepe, keşif %15), sonra "Seti çal". Bir de bir şarkı çalarken
  "Çalan şarkıdan başla"yı deneyin; ayrıca bir adımı "Kilitle" deyip "Yeniden öner"e, başka bir adımda "Buradan değiştir"e basın.
- Neye bakılır: (1) her şarkının "Neden?" açıklaması anlaşılır ve doğru mu (tempo, ton, enerji, keşif sözleri
  duyduğunuzla uyuşuyor mu); (2) geçişler hoş mu (tempo ve ton yakışıyor mu, "zor geçiş" rozetli çiftler gerçekten
  zor mu); (3) aynı sanatçı art arda ya da çok yakın geliyor mu; (4) kilitli şarkı yerinden oynamıyor, "Buradan değiştir"
  o adımı ve sonraki kilitsiz adımları yeniden kuruyor mu; (5) büyük kütüphanede "Hazırlanıyor…" kısa sürüyor, pencere
  donmuyor mu; (6) analizi bitmemiş kütüphanede mesaj anlaşılır mı; (7) "Seti çal" setin sırasıyla çalıyor, ilk
  şarkıyı açıyor, çekmece kapanıyor mu. Tını henüz karşılaştırılmıyor: set notunda yazar, eksiklik sayılmaz.
  Gerekçede "hizalanabilir tempo" (fark ≤ %2) ile "yakın tempo, geçiş vuruşa hizalanmaz" (%2–6) ayrımı duyduğunuzla
  uyuşuyor mu.
  Kısa şarkılı bir klasörünüz varsa (ör. 1,5 dakikalık şarkılar) "Süre"yi 360 dk yapıp "Set öner"e basın: set 200
  şarkıda durmalı, notta istenen dakika ve setin gerçek süresi yazmalı; o sette "Buradan değiştir" hata vermemeli.
- Bildirin: hangi açıklama anlaşılmadı, hangi geçiş kötüydü, sanatçı tekrarı oldu mu, kaç saniye beklediniz.

## E. Senkron ve işaretleme

**E1. Kablolu kulaklıkta senkron (0.0.21)**

- Nasıl: Kablolu kulaklıkla bir şarkı çalın; **Senkron** panelindeki vuruş göstergesine bakın.
- Neye bakılır: nokta her vuruşta, vuruşu duyduğunuz anda kenara değer. Önde ya da geride kalıyorsa bildirin.

**E2. Bluetooth kulaklıkta ölçüm (0.0.21)**

- Nasıl: Bluetooth kulaklıkla **Senkron → Ölçümü başlat**; her tıklamada **Boşluk**'a basın.
- Neye bakılır: sonunda "ses yaklaşık … ms geç duyuluyor" yazar (genelde 150–250 ms); sonra şarkıda nokta vuruşla
  birlikte olur.

**E3. İşaretleme ve doğruluk (0.0.33 düzeltmesiyle)**

- Nasıl: Bir şarkıda **İşaretle → İşaretlemeye başla**; 30–60 saniye her vuruşta **Boşluk**, drop'ta **D**; sonra
  **Doğruluğu ölç**. Bluetooth kullanıyorsanız önce E2'yi yapın. Ayrıntılar: [ISARETLEME.md](ISARETLEME.md).
- Neye bakılır: "Gecikme düzeltilince" doğruluğu %80 ve üstü hedef. Sonucu ve şarkının türünü bildirin.

**E4. Ton (Camelot, 0.0.42)**

- Nasıl: Kütüphanede birkaç dakika bekleyin (yeni sürümde şarkılar bir kez daha arka planda çözülür; bu sırada
  müzik takılmamalı). **Ton** sütununa bakın. Tonunu bildiğiniz birkaç şarkı çalın; sağ alttaki bilgi kartında
  "8A · La minör" gibi bir yazı çıkar. **İşaretle** sekmesinde **Ton** listesinden doğru tonu seçip (birkaç beat de
  işaretleyip) **Doğruluğu ölç**'e basın.
- Neye bakılır: tonu bildiğiniz şarkılarda "aynı ton", "komşu ton" ya da "paralel ton" (✓) çıkmalı. Ton değiştiren
  bir şarkıda o bölüme gelince bilgi kartı vurgulu olarak bölümün tonunu gösterir. Yalnızca davul ya da konuşma
  olan kayıtlarda ton boş kalır ("—").
- Bildirin: şarkı adı, sizin bildiğiniz ton ve programın yazdığı ton (✓ olmayanlar en değerlisi).

**E5. Aksak ölçü (0.0.43)**

- Nasıl: Aksak usullü birkaç şarkı çalın (ör. 9/8 roman havası, 7/8 ya da 5/8 bir halk şarkısı). Kütüphanedeki
  şarkıların ritmi arka planda saniyeler içinde yenilenir (şarkılar yeniden çözülmez).
- Neye bakılır: sağ alttaki bilgi kartında "9/8 (2+2+2+3)" gibi ölçü yazar. **Gece otoyolu**'nda sokak lambaları
  ölçü başlarında geçer; **Senkron** panelindeki vuruş noktası uzun ve kısa vuruşlara uyar. Düz 4/4 şarkılar
  "4/4" kalmalı. Ölçüsü belirsiz bir şarkıda ölçü hiç yazmaz; bu bilerek yapıldı.
- Bildirin: aksak olduğunu bildiğiniz şarkıda programın yazdığı ölçü (ya da hiç yazmaması) ve şarkının adı.

**E6. Şarkı haritası dosyası (0.0.55)**

- Nasıl: Analizi bitmiş bir şarkıda **İşaretle** panelinin altındaki **Şarkı haritası dosyası → Haritayı dışa
  aktar**. Aynı şarkının başka bir dosyasını (ör. FLAC'ının yanında MP3'ünü) açın ve **Harita içe aktar** ile o
  dosyayı seçin. Sonra başka bir şarkıya aynı haritayı içe aktarmayı deneyin.
- Neye bakılır: aynı şarkının öteki dosyasında "İçe aktarılan harita kullanılıyor · benzerlik %…" yazar; başka
  şarkıda "Bu harita bu şarkıya ait değil" der ve hiçbir şey değişmez. Bir şarkıyı işaretleyip (vuruş, drop, ton)
  dışa aktarırsanız dosyada sizin işaretleriniz olur. **Kaldır** programın kendi analizine döner.
- Bildirin: benzerlik yüzdeleri (aynı şarkının MP3/FLAC'ında ve başka şarkıda) ve yanlış eşleşme olursa iki şarkının
  adı.

**E7. Kinetik şarkı sözleri (0.0.56)**

- Nasıl: Sözlerini bildiğiniz bir şarkının yanına aynı adla bir `.lrc` dosyası koyun (ör. `Gülümse.mp3` →
  `Gülümse.lrc`; LRC dosyaları birçok söz programında ve sitede bulunur) ya da içine sözleri gömülü bir şarkı çalın.
- Neye bakılır: söylenen satır sahnenin üstünde kelime kelime belirir; söylenen kelime renkli, sıradakiler soluk;
  Türkçe harfler (ş, ğ, ı, İ) bozuk değil; sözler sesle aynı anda (Bluetooth kulaklıkta da, **Senkron** ayarı
  yapıldıysa). **Ayarlar → Şarkı sözleri** ile kapanır ve kapalı kalır.
- Bildirin: sözler erken ya da geç kalıyorsa ne kadar; bozuk görünen harf varsa dosyanın nereden geldiği.

**E8. Galerideki yeni sahneler (0.0.57)**

- Nasıl: üst çubukta **Galeri**'ye tıklayın; sekiz sahne: **Bulutsu**, **Işık tüneli**, **Kaleydoskop**,
  **İpek şeritler**, **Sarmal gökada**, **Yağmurlu cam**, **Kendi resmin**, **MilkDrop** (Kum tepeleri, Kristal ağ,
  Gece denizi ve Ateşböcekleri sahibinin isteğiyle 29 Ekim'de kaldırıldı). Klavyeden 6–9 ve 0; **PageDown/PageUp** bütün sahneleri sırayla gezer.
- Neye bakılır: her sahne müzikle akar (vuruşta hızlanır), bölüm değişince renkler yavaşça değişir, droptan önce
  toplanıp drop'ta açılır; hiçbirinde ani parlama yok. Tam ekranda akıcı mı (takılma, ısınma)?
- Bildirin: beğendiğiniz ve beğenmediğiniz sahneler; takılan sahne varsa bilgisayarın ekran kartı.

**E9. Galeride görünüm ve hazır ayarlar (0.0.58)**

- Nasıl: bir şarkı çalarken **Galeri**'den bir sahne seçin (ör. **Bulutsu**) ve **Galeri**'yi yeniden açın.
  Listenin altında **Görünüm** var: **Hız** kaydırıcısını sağa sola çekin, renk düğmelerinden birini seçin
  (**Bölüm teması**, **Buz**, **Kor**, **Orman**, **Gül**). Sonra **Hazır ayarlar**'dan birine tıklayın (ör.
  **Buzlu gökada**, **Kor ateşi**). Beğendiğiniz bir görünümde **Kaydet**'e basın, bir ad yazıp yine **Kaydet**;
  kendi ayarınız listede belirir, yanındaki **×** ile silinir. Programı kapatıp açın.
- Neye bakılır: hız yalnızca hareketi hızlandırır ya da yavaşlatır, ışık parlamaz ve sönmez; renk değişince renkler
  bir saniyede yumuşakça geçer (ani renk değişimi yok). Hazır ayar sahneyi ve görünümü birlikte değiştirir. Kapatıp
  açınca her sahnenin son görünümü ve kaydettiğiniz ayarlar yerinde.
- Bildirin: beğenmediğiniz paletler ya da hız aralığı (çok yavaş/çok hızlı); kaydettiğiniz ayar kaybolduysa.

**E10. MilkDrop sahnesi: kendi .milk görselleriniz (0.0.60; gölgelendiriciler 0.0.63)**

- Önce: Lyraska hazır MilkDrop görseli içermez (yazarları lisans vermediği için dağıtamıyoruz). Bilgisayarınızda
  `.milk` dosyaları olan bir klasör gerekir; örneğin eski bir Winamp kurulumundaki
  `Plugins\Milkdrop2\presets` klasörü ya da kendi indirdiğiniz bir preset paketi. Dosyalar kopyalanmaz, program
  yalnızca klasörün yerini hatırlar.
- Nasıl: **Galeri**'den en alttaki **MilkDrop**'u seçin (ya da **PageUp**). Ekranın ortasındaki **Klasör seç**'e
  basın ve `.milk` dosyalarının olduğu klasörü seçin (bir alt klasördekiler de listelenir). Bir şarkı çalın. Sonra
  **Galeri**'yi yeniden açın: altta **MilkDrop** bölümü var; **Önceki** / **Sonraki** ile görseller arasında gezin,
  **Müzikle kendiliğinden değiştir** kutusunu açıp kapatın. **Ayarlar**'da epilepsi güvenli modunu açıp kapatın.
- Neye bakılır:
  - Görsel siyahtan birkaç saniyede yavaşça belirir; müziğe (bas, vuruşlar) tepki verir.
  - **Hiçbir görselde ani parlama ya da hızlı yanıp sönme yok**: parlaklık freni her karede devrede. Çok sert yanıp
    sönmesi bilinen bir görselde bile ekran ancak yumuşakça aydınlanıp kararmalı (hareket izli, biraz bulanık
    görünebilir; bu frenin işidir). Güvenli modda bu daha da yavaş.
  - Görsel değişimi her zaman birkaç saniyelik yumuşak bir geçişle olur; kendiliğinden değişim yalnızca şarkıda yeni
    bir bölüm başlayınca ya da drop'ta, en sık 15 saniyede bir.
  - 0.0.63'den beri gölgelendiriciler (görselin renklerini, bulanıklığını, dokusunu veren küçük programlar) de
    çalışır: çoğu görsel MilkDrop'taki hâline çok daha yakın görünmeli (renkli, dokulu, katmanlı). Gölgelendiricili
    bir görsel ilk açılışta yarım saniyeye kadar geç gelebilir (çeviri), ikinci açılışta hemen gelir.
  - Az sayıda görselin altında "Gölgelendiricisi çevrilemedi, sade hâliyle çalıyor" yazar: bunlar sade görünür.
    Hiçbir görselde ekran kararıp öyle kalmamalı. Açılamayan bir görselde neden yazılır ve sonrakine geçilir;
    iç içe ya da piksel başına döngü içeren görseller "programı dondurabileceği için açılmıyor" diye atlanır.
  - Program hiçbir görselde donmamalı. Donarsa (görev yöneticisinden kapatmanız gerekirse) bir sonraki açılışta
    galeride "… önceki açılışta çalarken program kapandı; atlananlara eklendi" yazmalı ve o görsel bir daha
    kendiliğinden gelmemeli; **Atlananları yeniden dene** ile geri gelir. Programı normal kapatınca hiçbir görsel
    atlanmamalı.
  - Programı kapatıp açınca seçtiğiniz klasör hatırlanır.
  - Akıcı mı (tam ekranda takılma, ısınma)? Görev yöneticisinde ekran kartı kullanımı ne kadar?
- Bildirin: kullandığınız preset paketinin adı; açılmayan, "çevrilemedi" yazan, kararan ya da MilkDrop'takinden çok
  farklı görünen görsellerin adları (hata günlüğünde "MilkDrop görseli sade çalıyor" satırları nedenini yazar); parlama ya da
  yanıp sönme gördüyseniz (görselin adıyla, hemen); takılma ya da donma varsa görselin adı ve bilgisayarın ekran
  kartı.

**E11. Sözler tam zamanında (0.0.91)**

- Nasıl: Yanında zamanlı `.lrc` dosyası olan (ya da sözleri gömülü), iyi bildiğiniz bir şarkıyı çalın; kablolu
  kulaklıkla, sonra Bluetooth kulaklıkla (önce **Senkron → Ölçümü başlat**).
- Neye bakılır: her kelime, şarkıcı onu söylediği anda renklenmeli; satır, söylenmeye başlamadan hemen önce belirmeli.
  Önceki sürüme göre sözler biraz daha erken (yaklaşık 0,1 sn) gelir: artık geride kalmamalı. Sarınca ve
  duraklatıp sürdürünce de doğru yerden devam etmeli.
- Bildirin: sözler hep geride ya da hep önde mi (bütün şarkılarda mı, yalnızca bir şarkıda mı: tek şarkıdaysa çoğu
  zaman `.lrc` dosyasının kendi hatasıdır); şarkının adı.

**E12. Şarkı başına söz kaydırma (0.0.92)**

- Nasıl: Sözleri hep biraz erken ya da geç gelen bir şarkıda, çalarken **Alt+→** (sözler 50 ms daha geç) ya da
  **Alt+←** (daha erken) basın; sözlerin üstünde kısa bir not ("Sözler: +0,15 sn (daha geç)") çıkar. Aynı ayar
  **Ayarlar → Şarkı sözleri → Bu şarkının sözleri** satırında − / + / Sıfırla ile de yapılır.
- Neye bakılır: birkaç basışta sözler tam oturmalı; başka bir şarkıya geçince o şarkının kendi ayarı (genelde 0)
  gelmeli; programı kapatıp açınca ayar hatırlanmalı. Düz ←/→ eskisi gibi 5 sn sarar, Alt'lı olanlar sarmaz.
- Bildirin: kısayol çalışmıyorsa ya da başka bir şey yapıyorsa (ör. sayfa değişiyor).

**E13. "Kendi resmin" sözleri (0.0.93)**

- Nasıl: Zamanlı sözü olan bir şarkıyı "Kendi resmin" sahnesinde çalın; fareyi kıpırdatın, sonra bırakın.
- Neye bakılır: sözler çubuk çizgisinin üstünde, sanatçı adının altında tek satır; söylenen kelime çubuk renginde
  ışıldar ve tam söylendiği anda yanar. Fare kıpırdarken (düğmeler görünürken) aynı söz satırı ekranın üst ortasına
  geçer (alttaki büyük başlıkla çakışmasın); başlık ve saat yalnızca sinema görünümünde gelir. Uzun satır önce küçülür, sığmazsa söylendikçe kayar. Epilepsi güvenli modunda
  ışıltı yok, kelimeler yavaşça belirir.
- Bildirin: söz satırı başka bir şeyin üstüne biniyor mu; ışıltı yeterince görünür mü (daha belirgin olsun mu).

## F. Hata günlüğü

**F1. Hata günlüğü açılıyor**

- Nasıl: **Ayarlar → Hata günlüğü**.
- Neye bakılır: Dosya Gezgini açılır ve `lyraska.log` seçili görünür (kullanıcı adınızda boşluk olsa da).

**F2. Lisanslar (#76)**

- Nasıl: **Ayarlar → Lisanslar → Üçüncü taraf lisans bildirimleri**.
- Neye bakılır: panelin içinde uzun bir metin açılır (kütüphane adları, telif satırları, lisans metinleri);
  kaydırılabilir. Windows **Uygulamalar** listesinde Lyraska'nın yayımcısı "Lyraska" yazar (0.0.48 ve sonrası).

---

**F3. Yedek ve geri yükleme (11 Kasım 2026; sürüm numarası yayınlanınca yazılır)**

- Nasıl: **Ayarlar → Yedek → Yedekle**'ye basın, masaüstüne kaydedin (ad `Lyraska-yedek-<bugünün tarihi>.lyraska-yedek`).
  Sonra Lyraska'da bir çalma listesini silin ve bir şarkının sözünü değiştirin. **Yedekten geri yükle**'ye basıp
  dosyayı seçin; çıkan özeti (kaç çalma listesi, dinleme kaydı, söz, kapak) okuyup "Evet, geri yükle" deyin.
- Neye bakılır: Lyraska kendiliğinden kapanıp yeniden açılır (birkaç saniye); silinen çalma listesi geri gelmiş,
  söz yedekteki haline dönmüş; açılışta ekranın üstünde "Yedek geri yüklendi: …" kartı ve "Otomatik yedekler
  klasörünü aç" düğmesi çıkar. Ayarlar (ekolayzer, güvenli mod) yedekteki gibi.
- Ek deneme: yedek dosyasının adını `.zip` yapıp ya da Not Defteri'yle açıp kaydetmek dosyayı bozar; geri yüklemeyi
  denerseniz Lyraska "bozuk ya da elle değiştirilmiş" demeli ve hiçbir şey değiştirmemeli.
- Başka bilgisayar (varsa): yedeği oraya taşıyın, müzik klasörlerini ekleyin, geri yükleyin. Çalma listelerindeki
  şarkılar sanatçı ve adla bulunmalı; bulunamayanlar listede kalmalı, klasörü sonradan ekleyince eşleşmeli.
- Kesilme denemesi: geri yüklemeyi başlatıp Lyraska kapanıp yeniden açılırken (birkaç saniye) **Görev
  Yöneticisi'nden Lyraska'yı sonlandırın** (ya da bilgisayarın fişini çekmeden önce yedeğinizi başka yere kopyalayın).
  Sonra Lyraska'yı açın. Beklenen: ekranın üstünde ya "geri yükleme tamamlandı" ya da "geri alındı, hiçbir şey
  kaybolmadı" kartı; çalma listeleriniz, sözleriniz ve ayarlarınız ya hep eski ya hep yeni (yarısı eski yarısı yeni
  değil). `...\io.github.gozlemesevdalisi.lyraska` klasörlerinde `.onceki` ile biten bir şey kaldıysa kartta adı yazar.
- Yeniden başlatma: "Evet, geri yükle"den sonra Lyraska kapanıp açılırken ekranda bir şey görünmeyebilir (yeni kopya
  eskisinin kapanmasını en çok 30 sn bekler). Birkaç saniyeden uzun sürerse ve açılmazsa söyleyin; kapanış takılırsa
  Lyraska "kapanıyor, yedek açılışta uygulanacak" der ve kendiliğinden kapanır, siz yeniden açarsınız.
- Ağ yolu: yedek dosyası bir ağ paylaşımındaysa (`\\sunucu\paylasim\...`) seçip geri yüklemeyi deneyin; Lyraska
  dosyayı okuyabilir, ama yedeğin içindeki şarkı yolları ağ yolu ise bu yollar hiç denenmez (bulunamayan sayılır,
  listede kalır). Ağ yolu yüzünden pencere donmamalı.
- Güvenli mod: Epilepsi güvenli modunu açıp, kapalıyken alınmış eski bir yedeği geri yükleyin; mod açık kalmalı.
- Kör geçiş testi (12 Kasım 2026): birkaç çift yanıtladıktan sonra **Yedekle**; onay özetinde "kör geçiş testi
  sonuçları" yazmalı. Birkaç çift daha yanıtlayıp yedeği geri yükleyin: **Kör test → Geçiş**'te çift sayısı yedeği
  aldığınız andaki sayıya dönmeli. Bu işten önce alınmış bir yedeği geri yüklemek geçiş testi sonuçlarını silmemeli.
- Bildirin: yedek alma/geri yükleme ne kadar sürdü, eksik kalan bir şey oldu mu.

## G. Geliştirme bilgisayarında Claude'un ölçtükleri

31 Ekim 2026'dan beri Claude proje sahibinin bilgisayarında da çalışıyor (AMD Ryzen 7 7435HS, 8 çekirdek / 16 iş
parçacığı, 32 GB, RTX 4050, Windows 11 Pro). Burada sizden bir şey beklenmez; bu bilgisayarda ölçülenler yazılır.

**G1. Geliştirme ortamı (31 Ekim)**

- Kuruldu: Node.js 22.22.0, Visual Studio 2022 Build Tools (C++), CMake 4.4 (Opus çözücüsünün derlemesi ister),
  Rust 1.97.0. Depoda `core.autocrlf=false` ve `.gitattributes` (LF): Windows'taki Git dosyaları CRLF'ye
  çeviriyordu, biçim denetimi 358 dosyada düşüyordu.
- `cargo test`: 718 test geçti (4'ü gerekçeli atlanan). `npm run check`: biçim, lint, tür, `check:*` temiz;
  `check:rules` ve `check:docs` Windows yollarında (`\`) yanlış alarm veriyordu, `check:notices` Git Bash'in tar'ıyla
  çalışmıyordu; düzeltildi.
- 776 arayüz testinden biri Windows'ta her seferinde düşüyordu (düzeldi: 5 Kasım, `90986d7`, kısa sorgular sahte
  saatle): `usePlayer.test.ts` "çekirdek ölçüm anını bildirince…" (fark 3,9 ms, sınır 3 ms). Neden: Windows'ta Node'un zamanlayıcısı 2 ms istenen beklemeyi ~15,6 ms'de
  yapıyor (ölçüldü); test "kısa sorgu 2 ms" varsayıyordu. Programın hatası değildi; Linux CI'da geçiyordu.

**G2. Söz modelinin hızı (31 Ekim)**

- İlk ölçüm: 4 dakikalık ses **3709 sn** (bulutta 113 sn). Neden: model kütüphanesinin (tract) AVX2 tamsayı çarpım
  kodu bu işlemcide saniyede ~1,2 milyar işlem yapıyor; ondalıklı kodu ~99 milyar. Ayrıntı ve tablo:
  `docs/arastirma/soz-hizalama/README.md` ("Windows'ta hız").
- Düzeltmeden sonra: aynı ses **91 sn** (4 iş parçacığı), açılışta en çok 2,8 GB bellek.
- Doğruluk: eski yolla aynı konuşma kaydında harflerin %98,96'sı aynı, 6 satırın başlangıcı birebir aynı.

---

## H. Son haftalarda eklenenler (11 Kasım 2026'da yazıldı)

Bu maddeler koddaki düğme ve yazılara bakılarak yazıldı; henüz hiçbiri gerçek cihazda denenmedi. Sürüm numarası uzun süre
0.0.99'da kaldığı için "hangi sürümde" yazılmadı: **en son test sürümünü** kurun. Bu bölüm de "sahibinin
bilgisayarında denenecekler, en sona" grubundadır; acele gerekmez.

**H1. Albümler, Sanatçılar ve Listeler sayfaları**

- Nasıl: **Kütüphane**'yi açın; üstteki **Şarkılar / Albümler / Sanatçılar / Gökyüzü / Listeler** düğmelerinden
  (Ctrl+1…5) Albümler'e geçin, bir albüme tıklayın. Sonra Sanatçılar'da bir sanatçıya tıklayın.
- Neye bakılır: albüm sayfasında büyük kapak, ad, sanatçı, **Çal** (albüm sırasıyla) ve **Karışık çal**; şarkıya çift
  tıklayınca o şarkıdan başlar. Sanatçı sayfasında yıldız atlası levhası, albümleri ve şarkıları görünür. Bir şarkı
  satırındaki dosya simgesi (**Dosya konumunu aç**) Dosya Gezgini'nde o dosyayı seçili gösterir. "← " düğmesi ızgaraya
  döner, **Esc** önce aramayı sonra açık sayfayı kapatır.
- Olmadıysa: hangi sayfada, ne yazdığını (ekran görüntüsüyle) yazın.

**H2. Gökyüzü görünümü**

- Nasıl: Kütüphane → **Gökyüzü**.
- Neye bakılır: şarkılar yıldız olarak görünür (konum ve renk şarkının tonuna ve temposuna göre); üzerine gelince
  künye çıkar, tıklayınca şarkı çalar. Hareket ve parlama yoktur. Henüz analizi bitmemiş şarkılar eksik olabilir.
- Olmadıysa: kaç şarkınız olduğunu ve neyin görünmediğini yazın.

**H3. Çalma listeleri ve .m3u8**

- Nasıl: Kütüphane → **Listeler** → **Yeni liste**, adını yazın. Bir albüm/sanatçı sayfasında ya da şarkı listesinde
  **+ Listeye ekle** ile şarkı ekleyin (aynı şarkı iki kez eklenebilir). Listenin sayfasında **Çal** ve **Karışık çal**'ı
  deneyin; menüden **Başka bilgisayara aktar (.m3u8)…** ile dosya kaydedin, sonra **Listeler → İçe aktar** ile aynı
  dosyayı geri alın.
- Neye bakılır: liste kapanıp açılınca ve program yeniden başlayınca duruyor. İçe aktarmada "12 şarkının 10 tanesi
  bulundu" gibi bir özet çıkar; bulunamayanlar listelenir. Başka bilgisayara götürdüyseniz şarkılar o bilgisayarın
  kütüphanesinde varsa bulunur.
- Olmadıysa: özet yazısını ve hata günlüğünü gönderin.

**H4. Kapak seçme (albüm, liste, şarkı)**

- Nasıl: Bir albüm ya da liste sayfasında menüden **Kapak seç…**; bir resim seçin. Şarkı satırındaki kapak menüsünden
  bir şarkıya özel kapak seçin, sonra aynı menüden kaldırın.
- Neye bakılır: seçtiğiniz kapak ızgarada ve sayfada görünür, program yeniden başlayınca durur; kaldırınca şarkının
  kendi kapağına dönülür. Müzik dosyasına dokunulmaz (kapak Lyraska'nın klasöründe saklanır). Kapağı olmayan albüm için
  baskı kapak çizilir.
- Olmadıysa: resmin türünü (jpg/png) ve ne gördüğünüzü yazın.

**H5. Söz paketi ve sözlerin sese kendiliğinden oturması**

- Nasıl: önce test sürümü sayfasından **Söz paketi** dosyasını (366 MB) indirin. Sözler panelinde zamansız bir söz
  yapıştırıp **Kaydet**'e basın (ya da zamansız sözlü bir şarkı açın); panelde **Söz paketini ekle…** düğmesi çıkarsa
  dosyayı seçin.
- Neye bakılır: "Söz paketi eklendi" yazar; sözler şarkıya oturtulurken panelde "arka planda; birkaç dakika sürebilir"
  yazar, bitince "kendiliğinden oturtuldu". Emin olunmayan satırlar **soluk ve tahmini** gösterilir. Sözlerin çoğu
  şarkıya uymuyorsa (başka şarkının sözü) panel bunu söyler. Sözü düzeltip kaydedince yeniden denenir. Kaç şarkıda,
  kaç satırın yanlış kaydığını yazın (en az 5–10 Türkçe şarkı).
- Olmadıysa: panelin yazdığı mesajı ve hata günlüğünü gönderin. Paket olmadan program çalışmaya devam etmeli.

**H6. Sözü internette ara**

- Nasıl: bir şarkı çalarken Sözler panelinde **Sözü internette ara**'ya basın (düğmenin üstüne gelince ne gönderildiği
  yazar).
- Neye bakılır: yalnızca bu düğmeye basınca internete çıkılır (LRCLIB). Bulunursa söz kutuya **kaydedilmeden**
  konur ve "LRCLIB'de bulundu … Doğruysa Kaydet'e basın" yazar; bulunamazsa "Bu şarkının sözü bulunamadı". Kutuda
  değişiklik varsa önce onay sorar. Bağlantı olmadan basarsanız anlaşılır bir hata çıkmalı.
- Olmadıysa: şarkının adını ve çıkan yazıyı gönderin.

**H7. Ritim modeli (Beat This) ve Türk aksağı**

- Nasıl: kurulum dosyasıyla gelen ritim modeli, şarkılar yeniden analiz edilince kullanılır (kütüphaneyi bir kez
  yeniden analiz ettirmeniz gerekebilir). 9/8, 7/8 gibi Türk aksak ölçülü ve maksum şarkılar açın.
- Neye bakılır: BPM sütunu ve şeritteki ölçü başları şarkıyla uyumlu mu; aksak şarkıda ölçü sayısı tutarlı mı. Bu
  madde bilgisayarınızın hızını da ölçer: kütüphane analizi çok yavaşladıysa yazın.
- Olmadıysa: şarkı adı ve gördüğünüz BPM ile gerçek tempoyu yazın. (Modelin açıkça kullanıldığını gösteren bir yazı
  arayüzde aramadım; doğrulamadım.)

**H8. Ses yüksekliği kapsamı: Akıllı / Albüm / Parça**

- Nasıl: **Ayarlar → Ses yüksekliği eşitleme** açıkken Akıllı, Albüm ve Parça seçeneklerini deneyin; önce bir albümü
  sırasıyla, sonra karışık çalın.
- Neye bakılır: **Akıllı** albümü sırasıyla çalarken albümün şarkıları arasındaki ses farkını korur (tek kazanç),
  karışık çalarken her şarkıyı ayrı ayarlar. **Albüm** karışık çalarken de albüm kazancını kullanır. **Parça** her
  şarkıyı aynı yüksekliğe getirir. Şarkı geçerken yükseklik sıçramamalı.
- Olmadıysa: hangi kapsamda hangi iki şarkı arasında fark duyduğunuzu yazın.

**H9. "Kendi resmin" sözlerinin ayarları**

- Nasıl: sahne olarak **Kendi resmin**'i seçin, bir resim verin, sözlü bir şarkı çalın. Sahne ayarlarında **Boyut**,
  **Yer** (Başlığın altında / Üstte; üstteyse yükseklik), **Renk** (hazır renkler ve özel renk) ve **Zemin**
  (Otomatik / Kapalı) seçeneklerini deneyin.
- Neye bakılır: söz yazısı ayarlara göre değişir; Otomatik zemin yazının arkasını resmin o bölgesine göre
  koyulaştırır, açık renkli resimde de okunur. Ayarlar program yeniden açılınca durur.
- Olmadıysa: resmi (açık/koyu) ve hangi ayarda okunmadığını yazın.

**H10. Planlı geçiş ve bas takası (arayüzde düğmesi yok)**

- Durum: sahibinin kararıyla (7 Kasım) "düz geçiş" kullanıcıya sunulmaz; planlı geçiş ve bas takası motorda var ama
  Ayarlar'da açan bir düğme **bulamadım** (geçiş süresi ayarı kodda var, varsayılan 0 = kapalı). Bu yüzden elle denemek
  mümkün değil; doğrulamadım.
- Ne zaman denenecek: gerçek şarkı çiftlerinde `examples/gecis_olcum.rs` ile ve kör tercihle (20 çiftte 12'den azsa
  bas takası varsayılan olmaz); `docs/dj/YEREL-OTURUM.md` ve `ACIK-KONULAR.md`'ye bakın.

**H11. Tür ve yıl etiketi**

- Durum: şarkıların tür ve yıl etiketi kütüphane veritabanına okunuyor (Otomatik DJ'in seçimi için), ama arayüzde
  görünmüyor (şarkı listesinde sütun aramadım). Şu an elle denenecek bir şey yok; kütüphaneyi yeniden tarayınca
  program hata vermeden çalışmalı, hepsi bu. Doğrulamadım.

**H12. Birlikte aç (dosyayla açılış)**

Bu madde yalnızca Windows'ta kurulum dosyasıyla denenir. `.mp4` ve `.webm` dosyalarının "Birlikte aç" listesinde
Lyraska **olmaması** doğrudur (video kapları bilerek kayıtta yok; sürükle-bırak ve Dosya aç yine çalar). Geliştirme
bilgisayarında (Linux) kurulum kancaları (`hooks.nsh`) makensis 3.09 ile derlendi (Tauri şablonunun tanımları elle verilerek); kayıt defteri
yazımı çalıştırılmadı. Yol doğrulaması ve dosya kutusu testlerle sınandı. Hiçbiri gerçek Windows'ta denenmedi.

1. Test sürümünü kurun. Bir `.flac` ya da `.mp3` dosyasına sağ tıklayın → "Birlikte aç": listede **Lyraska** görünmeli
   (başka çaların listesi ve varsayılan çalar değişmemiş olmalı: çift tıklayınca eski çaları açmaya devam etmeli).
2. Listeden Lyraska'yı seçin: program açılıp o şarkıyı çalmalı (önceki oturumdan kalan sıra ya da şarkı değil).
3. "Birlikte aç → Başka uygulama seç → Lyraska → Her zaman" derseniz çift tıklama da Lyraska'da açmalı.
4. Lyraska açıkken (hatta küçültülmüşken) başka bir şarkıya "Birlikte aç → Lyraska" yapın: yeni pencere açılmamalı,
   çalışan Lyraska şarkıyı çalmalı ve pencere öne gelmeli. **Bilinen sınır:** Windows'un ön plan kilidi yüzünden
   pencere bazen öne gelmez, yalnızca görev çubuğunda yanıp söner (`unsafe` açılmadığı için bunu aşan çağrı yok);
   bu hata sayılmaz ama ne sıklıkla olduğunu yazın.
   **Çoklu seçim:** Explorer'da 10 dosyayı birlikte seçip "Birlikte aç → Lyraska" yapın. Windows her dosya için ayrı
   bir Lyraska süreci başlatır. Beklenen: ilk gelen dosya çalar, yaklaşık 1,5 sn içinde gelen diğerleri sıranın
   SONUNA eklenir (sıra "1 / 10" gibi görünür); yalnızca sonuncusu çalıyorsa hata. Birkaç saniye sonra başka bir
   dosya açarsanız o sırayı değiştirir. Lyraska kapalıyken aynı 10 dosyayla açmak da aynı sonucu vermeli.
   Kaldığı yerden sürdürme kaydı varken dosyayla açarsanız eski oturum DEĞİL, açtığınız dosya çalmalı.
5. Ağ yolundaki bir dosyayla (`\\sunucu\paylaşım\a.flac`) açmayı deneyin: hiçbir şey çalmamalı, program takılmamalı.
6. "Birlikte aç" listesinde Lyraska **iki kez** görünmemeli (ProgID ve Applications kaydı tek girdi vermeli).
   Windows Ayarlar → Uygulamalar → Varsayılan uygulamalar'da Lyraska görünmeli.
7. Lyraska'yı kaldırın (Ayarlar → Uygulamalar). Sonra aynı dosyada sağ tık → "Birlikte aç": Lyraska listede
   **olmamalı**; `regedit`te `HKCU\Software\Classes\Lyraska.Audio` ve `HKCU\Software\RegisteredApplications\Lyraska`
   kalmamalı. Yeni sürüme güncellemede de ilişkilendirme bozulmamalı.

---

**H13. Zaman germe (P6): iki kör tercih ve işlemci (Test 2 programda, 7 Aralık 2026)**

- Durum: bulutta ölçülüp **Bungee** önerildi, Signalsmith Stretch ikinci aday (`docs/arastirma/p6-germe/SONUC.md`);
  hiçbiri kulakla dinlenmedi. Germe planlı geçişe bağlandı (varsayılan kapalı) ve Test 2 programda. Test 1'in aracı
  hazır (`kor_germe`). İki test de **zorunlu**, kendi şarkılarınızla.
- **Test 1, Bungee ↔ Signalsmith (hangisi programda kalacak):** size gizli adlı dosya çiftleri verilir (`cift-01-1.wav`,
  `cift-01-2.wav` …; hangisinin hangisi olduğu ayrı, kapalı bir dosyada). 10 şarkı × 2 tempo = 20 çift; her çiftte
  hangisini daha temiz bulduğunuzu "1" ya da "2" diye yazarsınız. Lyraska'nın ABX'i bu iş için kullanılamaz: iki germe
  çıktısını "aynı kayıt değil" diye reddeder (ölçüldü). Dosyaları `src-tauri/examples/kor_germe.rs` hazırlar ve puanlar
  (komutlar SAHIBIN-BILGISAYARI SB-17'de; iki dosyanın ses yüksekliği eşittir).
- **Test 2, germe ↔ varispeed (germe ürüne girecek mi):** **Kör test → Geçiş** sekmesinde **"Germeli ↔ varispeed"**
  türüyle, temposu farklı 20 şarkı çiftinde "1" ya da "2" (biri germeli hizalı geçiş, öbürü aynı yerde varispeed'li hizalı
  geçiş). Bu tür germenin sınırıyla en çok %4 tempo farkını hizalar (varispeed %2; ölçüm `arastirma/p6-germe/BAGLAMA.md`
  §7). Temposu %1–4 farklı çift seçin, mümkünse %3–4 (şartname ≈ %4): farkı %1'den az olan çift reddedilir (germe ile
  varispeed arasındaki fark duyulmaz).
- Neye bakılır: bir yöntem 20'de 15 ve üstü yeğlenirse "yeğleniyor" sayılır (rastlantıyla olasılığı %2). Test 1'de
  Signalsmith yeğlenirse programa o girer; Test 2'de germe 20'de 5 ve altıysa (varispeed yeğleniyor) germe ürüne girmez
  (yol haritası P6 öldürme maddesi; program sonuçta böyle yazar). 15'in altı "fark gösterilemedi" demektir, "fark yok" değil: gerçek tercih %70 olsa bile 20 çiftte 15'e
  ulaşma şansı yalnızca %42'dir. O durumda bulutta ölçülen seçim kalır.
- Germe süresi (F1): germeli geçişle gelen şarkı bitip sonrakine geçtikten (ya da durdurduktan) sonra **Ayarlar →
  Program → Hata günlüğü** düğmesi dosya gezgininde `lyraska.log`'u gösterir; onu açın. "Zaman germe (hız …): … gerçek
  zaman katsayısı …" satırı görünür (kör testin germeli çizimleri de yazar; "kısa ölçüm" işaretli satırlar sayılmaz).
  Katsayı ≤ 0,2 olmalı (Ryzen).
- Olmadıysa: sonucu ve duyduğunuz bozulmayı (ör. "zil sesleri bulanık", "vokal yankılı", "bas zayıfladı") yazın.

## I. Günlük kullanım

**I1. Kapatıp açınca kaldığı yerden**

- Nasıl: bir albümü ya da listeyi çalın (karışık da deneyin), şarkının ortasına sarın, programı kapatıp yeniden açın.
- Neye bakılır: aynı şarkı **duraklatılmış** olarak yaklaşık kaldığı saniyede yüklenir (kendiliğinden çalmaz); "3 / 10"
  gibi sıra yerinde; Sonraki ve Önceki sıradan devam eder; karışık çalıyorsanız sıra aynı. Çal'a basınca kaldığı yerden çalar.
- Ayrıca: harici diskteki bir albümle kapatıp diski çıkararak açın: program açılır, sürdürmez, başlıkta "Kayıt korundu"
  yazar. Başka şarkı açmadan diski takıp programı yeniden açarsanız kaldığı yerden sürer; başka bir şarkı açarsanız
  kayıt yenisiyle değişir (beklenen).
- Ayrıca: kapatmadan önce o albümden bir dosyayı başka klasöre taşıyıp açın: program açılır, o şarkı bu açılışta
  sıradan çıkar ve başlıkta tek satır bilgi görünür. Sırayı değiştirmeden (yalnızca Sonraki/Önceki) kapatın, dosyayı geri
  taşıyıp açın: şarkı yeniden sırada olmalı. Sırayı kendiniz değiştirirseniz (başka liste, ekleme) eksik şarkı kayıttan
  düşer (beklenen).
- Ayrıca: program açılırken (sürdürme yüklenirken) hemen başka bir şarkıya tıklayın: tıkladığınız şarkı çalmalı, sıra da
  onunki olmalı (eski şarkı ya da eski sıra geri gelmemeli). Görev yöneticisinden programı sonlandırırsanız en çok son 15 sn kaybolur.
- Bildirin: kaldığı konum ne kadar şaştı; açılış yavaşladı mı.

**I2. Medya tuşları ve Windows ses paneli**

- Nasıl: bir şarkı çalarken başka bir programa geçin (Lyraska arka planda), klavyedeki Çal/Duraklat, Sonraki, Önceki
  tuşlarına basın. Sonra Windows'un ses düzeyi paneline (hoparlör simgesine tıklayınca) ya da kilit ekranına bakın.
- Neye bakılır: tuşlar Lyraska'yı yönetir (başka bir programın çalmasını değil); panelde şarkı adı, sanatçı ve kapak
  görünür, panelin düğmeleri de çalışır; şarkı değişince panel güncellenir. Küçültülmüşken Sonraki'ye basınca
  sıradaki şarkıya geçer.
- Ayrıca: Lyraska küçültülmüşken tuşlar çalışıyor mu; sanatçısı ya da kapağı olmayan bir şarkıya geçince panelde
  önceki şarkının sanatçısı/kapağı kalıyor mu (kalmamalı, kapak boş görünür); panelin ilerleme çubuğundan sarma ve
  hızlı ileri/geri (5 sn) çalışıyor mu; programda duraklatıp hemen panelin Çal düğmesine basınca çalıyor mu (tek basış
  yetmeli).
- Bildirin: panelde kapak ya da ad eksik mi; başka bir müzik programı açıksa tuş hangisine gidiyor.

**I3. Kör geçiş testi (M4a; yol haritasında Y5)**

- Önce: kütüphanenin analizi bitmiş olsun (aynı türden, temposu yakın şarkılar en iyisi: ör. EDM). Kulaklıkla, sessiz
  bir yerde; bir oturumda en çok 10–15 çift, sonra ara verin.
- Nasıl: çekmecede **Kör test** → **Geçiş** sekmesi. **Karşılaştırma**'dan önce **Akıllı ↔ düz**'ü seçin. Önerilen
  çiftlerden birine (çalma sırasındaki ardışık iki şarkı) ya da **Giden** / **Gelen** listelerinden iki şarkıya basın;
  "hizalanabiliyor" yazınca **Çifti hazırla**. **1** ve **2**'yi istediğiniz kadar dinleyin (ikisi de aynı yerde
  geçer), isterseniz "tanıyor muydunuz"u işaretleyin, beğendiğinizi seçin, **Sonraki çift**.
- Hedef: bu türde **20–30 çift**; sonra aynısını **Bas takaslı ↔ takassız** ile **20 çift**; sonra **Süzgeçli ↔
  süzgeçsiz çıkış** ve **Yankılı ↔ yankısız çıkış** ile **20'şer çift** (6 Aralık 2026; iki efekt programda
  varsayılan kapalı, 20 çiftte 12'den az tercih edilen açılmaz). Sonuç ancak bir türde
  20 çift dolunca ve **Testi bitir**'e basınca görünür (test sürerken bilerek gösterilmez; "Sonuç hazır" yazar).
- Neye bakılır: "1" ile "2" arasında yazı, renk ya da süre farkı görünmemeli; çiftin hazırlanması birkaç saniye
  sürer, program donmamalı; **Testi bitir** ile çalan şarkı kaldığı yerde duraklatılmış geri gelmeli. Hizalanamayan
  çiftte nedeni (ör. "tempo farkı %10") yazmalı ve çift kurulmamalı.
- Bildirin: her tür için sonuç ekranındaki sayıları (çift, tercih, olasılık, düzey ipucu, tekrar); sonuç dosyası
  `%APPDATA%\io.github.gozlemesevdalisi.lyraska\gecis-testi.json` (yalnızca sayılar depoya girer).

**I4. Ton paketi (13 Kasım 2026)**

- Önce paketi hazırlayın (bir kez; Python 3.12 gerekir): depodaki `src-tauri\ton-modeli\hazirla.ps1` dosyasına sağ
  tıklayın → **PowerShell ile çalıştır** (Windows 11'de sağ tık menüsünde **Daha fazla seçenek göster**'in altında
  olabilir). Betik `D:\Lyraska-calisma\ton-paketi\` altına `ton-modeli.onnx` (2,7 MB)
  yazar ve yolunu gösterir. İsterseniz bilgisayarınızdaki Claude oturumuna "ton paketini hazırla" demeniz yeter.
- Nasıl: Lyraska → **Ayarlar** → **Ton paketi** → **Ton paketini ekle…** → o dosyayı seçin. "Durum: kurulu" yazmalı.
  Başka bir dosya seçerseniz "ton paketi değil" demeli ve hiçbir şey değişmemeli.
- Neye bakılır: (1) Kurulumdan sonra kütüphane arka planda tonları yeniden bulur (yalnızca ton; BPM, görseller,
  ses yüksekliği değişmez); bitene kadar eski tonlar görünür. (2) Tonunu bildiğiniz 5–10 şarkının tonu (Kütüphane
  listesindeki Camelot kodu ya da çalan şarkının bilgisi) öncekinden daha doğru mu. (3) **Otomatik DJ**: önerilen
  setteki ardışık şarkıların tonları uyumlu mu ("Neden?"de ton satırı). (4) **Ton paketini kaldır** → tonlar
  yeniden eski yolla bulunur.
- Bildirin: hangi şarkılarda tonun değiştiği ve hangisinin doğru olduğu (şarkı adı, eski ton, yeni ton);
  kütüphanenin yeniden ton bulması yaklaşık ne kadar sürdü.

**I5. Davul paketi (13 Kasım 2026)**

- Önce paketi hazırlayın (bir kez; Python 3.12 gerekir, TensorFlow gerekmez): depodaki
  `src-tauri\davul-modeli\hazirla.ps1` dosyasına sağ tıklayın → **PowerShell ile çalıştır**. Betik ADTOF'un ağırlıklarını
  GitHub'dan indirir (5,4 MB) ve `D:\Lyraska-calisma\davul-paketi\` altına `davul-modeli.onnx` (1,8 MB) yazar, yolunu
  gösterir; en sonda "Bitti" yazmalı. İsterseniz bilgisayarınızdaki Claude oturumuna "davul paketini hazırla" demeniz yeter.
- Nasıl: Lyraska → **Ayarlar** → **Davul paketi** → **Davul paketini ekle…** → o dosyayı seçin. "Durum: kurulu" yazmalı.
  Ton paketinin dosyasını ya da başka bir dosyayı seçerseniz "davul paketi değil" demeli ve hiçbir şey değişmemeli.
- Neye bakılır: (1) Kurulumdan sonra program açık dururken kütüphane arka planda davul vuruşlarını bulur; bu sırada
  çalan şarkıda takılma olmamalı, BPM, ton ve görseller değişmemeli (bu sürümde vuruşlar henüz görsellere bağlı değil,
  yalnızca hesaplanıp saklanıyor). (2) Hız: Görev Yöneticisi'nde Lyraska'nın işlemci kullanımı ve kütüphanenin bitmesi
  ne kadar sürdü (bulutta şarkı başına birkaç saniye ölçüldü; sizin Ryzen'inizde ölçülmedi). Bitince günlüğe
  (Ayarlar → **Hata günlüğü**) "Davul paketi: kütüphanenin davul vuruşları güncel" satırı yazılır. (3) **Davul paketini
  kaldır** → onay sorar; "Evet, kaldır" sonrası "kurulu değil" yazmalı.
- Bildirin: kütüphanenin şarkı sayısı ve davul analizinin yaklaşık süresi; takılma ya da hata iletisi olduysa ne zaman.
- **Görsel tepki (14 Kasım 2026, 2. parça):** davul vuruşları Görsel Yönetmen'e bağlandı (nabzın türü: bas davul /
  trampet). Sahneler davula tepki vermez (sizin kararınız, 14 Kasım: "Hiçbiri şimdilik"); Davul paketi kuruluysa
  varsayılan modda zil (hi-hat) yoğunluğu gök, yol ve sahne ışığının **hızını** biraz değiştirir (sizin kararınız:
  açık kalsın; parlaklık değişmez); Epilepsi güvenli modunda hiçbir şey değişmez. Örnek tepkilerin kayıtları
  `docs/gorsel/davul-taslak/` altında (gece göğü: bas davulda ışıklar nefes alır, trampette yıldızlar çakar; gece
  otoyolu: bas davulda lambalar parlar, trampette orta çizgi parıldar); test sürümünde açılmaz.
- Neye bakılır (hız): davullu bir şarkıda zilin sık çaldığı bölümde gök ve yol biraz hızlanıyor mu, sakin bölümde
  yavaşlıyor mu; güvenli mod açıkken fark olmamalı. **İlk çalışta etki olmayabilir:** davul analizi şarkı çalarken
  biterse etki ancak şarkı yeniden açılınca gelir; şarkıyı yeniden açın. Bildirin: hız değişimi rahatsız ediyor mu.

**I6. Paketsiz ton bgate'e geçti (13 Kasım 2026)**

- Ne değişti: "Ton paketi" **kurulu değilken** şarkının tonu artık `key.rs`'in eski kroma yolundan değil, Essentia
  bgate yönteminden gelir (ölçümde GiantSteps 46,5 → 68,0; `docs/arastirma/ton-olcum/v2/BGATE-URUN.md`). Ton paketi
  kuruluysa önceki gibi madmom'un ağından gelir; bir şey değişmez.
- Neye bakılır: (1) Bu sürüme geçince kütüphane arka planda tonları **bir kez yeniden bulur** (yalnızca ton; BPM,
  görseller, ses yüksekliği, bas değişmez). Bitene kadar eski tonlar görünmeye devam eder, yeni ton gelince yerini
  alır; Camelot kodları boşalmamalı. (2) Tonunu bildiğiniz 5–10 Türkçe/yabancı şarkının tonu (Camelot kodu ya da
  çalan şarkı bilgisi) öncekinden daha doğru mu. (3) Önceden bazı şarkılarda görünen "bölüm tonu" (ton değişimi)
  etiketleri artık görünmez: bgate şarkıya tek ton verir.
- Bildirin: hangi şarkılarda ton değişti, hangisi doğru (şarkı adı, eski ton, yeni ton); yeniden ton bulma yaklaşık
  ne kadar sürdü (bulutta ölçülen: şarkı başına ≈ 0,15–0,27 sn ek).

**I7. Şarkı haritası şeridinin görünümleri (13 Kasım 2026)**

- Ne değişti: Ayarlar → Şarkı haritası şeridi'nden sekiz görünüm seçilir (Klasik, Enerji dalgası, Lir teli, Cümle
  cetveli, Neon, 3B dalga, Yıldız tozu, Aurora); son dördünde drop efekti de seçilir (Işık patlaması, Şimşek,
  Süpernova). Varsayılan Klasik.
- Neye bakılır: (1) Neon, 3B dalga, Yıldız tozu ve Aurora'da sahne ve şerit birlikte akıcı mı (takılma, yavaşlama;
  bulutta ölçülen yük drop anında tam ekran bir sahnenin 1,5–2 katı). (2) Drop'a yaklaşırken fitil, drop anında efekt
  görünüyor mu. (3) Epilepsi güvenli modu açıkken yanıp sönme yok, ışık yavaş değişiyor mu. (4) Bilgisayar uykudan
  uyanınca şerit boş kalmıyor mu (boş kalırsa Klasik şerit görünmeli). (5) Şeride tıklayıp sürükleyince ve ←/→ ile
  sarma çalışıyor mu.
- Bildirin: hangi görünümde takılma oldu (sahne adıyla), hangisini kullanmak istiyorsunuz.

**I8. Yapı karnesinin 300 şarkısı ve SongFormer'ın hızı/belleği (13 Kasım 2026)**

- Ne zaman: sahibinin bilgisayarına geçince (sahibinin tahmini: Aralık 2026 ortası). Acele yok.
- Neden: bulutta GPU olmadığı için yapı karnesi **ara sonuçla** kapandı (Lyraska 300 şarkıda, SongFormer 170,
  All-In-One 102; `docs/arastirma/yapi-olcum/SONUC.md`). Kesin karar, ikisi de **300 şarkının hepsinde** aynı ön kayıtla
  (`docs/arastirma/yapi-olcum/ON-KAYIT.md`, commit `e825257`) ölçülünce verilir: SongFormer yerel "Yapı paketi" olsun mu.
- Betik: tek tıklık PowerShell betiği **henüz yok; yapı paketi işinde gelecek** (PowerShell 5.1: UTF-8 BOM,
  `$ErrorActionPreference = "Stop"`, her komuttan sonra `$LASTEXITCODE` denetimi, "Bitti" yalnız denetimden sonra). O
  zamana kadar bilgisayardaki Claude oturumuna "yapı karnesini tamamla" demeniz yeter; Claude `SONUC.md` §8'deki
  adımları yapar (var olan parçalar: `ses_indir.py`, `songformer_calistir.py` + `songformer_olc.py`, WSL2'de `a1_kur.sh` /
  `a1_calistir.sh`, `yapi_olcum degerlendir`, `karsilastir.py`, `esdeger_denetim.py --logit`). Ön kayıttaki 12 saatlik
  bütçe burada uygulanmaz (300 şarkının hepsi); ara kararla ayrılırsa 300 şarkılık karar geçerlidir (`SONUC.md` §6.6).
- Klasör: `D:\Lyraska-calisma\yapi-olcum\` (C: kullanılmaz). Ses ~2,5 GB, model ağırlıkları ~2,8 GB; hiçbiri depoya
  girmez.
- Neye bakılır: (1) SongFormer **işlemcide** (birincil plan; buluttaki sonuçlar da işlemcideydi, 300 şarkı tek aygıtta
  ölçülür): şarkı başına süre ve tepe bellek (bulutta 2 iş parçacığıyla ortanca 225 sn; 13,2 GB yalnızca günlükte
  gözlendi). (2) RTX 4050 ile isteğe bağlı deneme: 6 GB 420 sn'lik pencereye büyük olasılıkla yetmez; yeterse GPU sonucu
  300 şarkıda baştan ölçülür ve ayrı raporlanır. (3) Uzun bir şarkıda (BC_fed851) özgün dikkat ile bellek dostu dikkatin
  logitlerindeki en büyük fark. (4) All-In-One'ın süresi (bulutta ~10 dk/şarkı). (5) 300 şarkıda sonucun ara sonuçla
  aynı yönde olup olmadığı.
- Bildirin: Claude'un yazdığı sonuç tablosunu (`SONUC.md`'deki kesin karar bölümü) ve ölçüm sırasında bilgisayarın
  yavaşlayıp yavaşlamadığını.

---

## Bildirdikleriniz

Sonuçları bana yazdıkça buraya işlenir.

**Doğrulama haftası 22 Ekim 2026'da proje sahibinin kararıyla kapandı** (0.0.52 "iyiydi"). Liste gerçek cihaz
denemeleri için kılavuz olarak kalır; yeni sürümlerde yeni maddeler eklenir.

| Madde                | Sonuç                                                   | Not                                                                                                                                     |
| -------------------- | ------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| — (0.0.33'te)        | ❌ Kütüphane hiç açılmıyordu: `no such table: analyses` | #49. 0.0.5–0.0.19'un kütüphane dosyası 0.0.28'den beri açılmıyordu. 0.0.35'te düzeltildi (testli); A0 ile sizin yedeğinizle denenecek.  |
| A0 (0.0.35)          | ✅ Oldu: eski yedek geri konunca kütüphane açıldı       | #49 kapandı (14 Ekim).                                                                                                                  |
| — (0.0.39)           | ✅ Denendi, sorun çıkmadı                               | 15 Ekim. Hangi maddelerin denendiği yazılmadı; madde madde sonuçlar gelince tabloya ayrı ayrı işlenecek.                                |
| Faz 1 (A2, D1 dahil) | ✅ "Faz 1 tamam"                                        | 16 Ekim. Sürükle-bırak (#29) ve kuzey ışıkları (#30) kapandı. Gece göğünün varsayılan manzarası aynı kaldı; değişsin isterseniz yazın.  |
| — (0.0.52)           | ✅ "Denedim iyiydi"                                     | 22 Ekim. DENETIM-2 düzeltmelerinin sürümü (#89, #90). Hangi maddelerin denendiği yazılmadı; B13–B16 madde madde gelince ayrı işlenecek. |
| — (0.0.59)           | ✅ "Test ettim. İyi."                                   | 22 Ekim. Şarkı haritası dosyası, kinetik sözler, galeri ve hazır ayarların sürümü (E6–E9). Hangi maddelerin denendiği yazılmadı.        |
