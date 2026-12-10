# Sahibinin bilgisayarında yapılacaklar: çalışma kitabı

|                  |                                                                                                    |
| ---------------- | -------------------------------------------------------------------------------------------------- |
| Hazırlanma       | 13 Kasım 2026                                                                                      |
| Hedeflenen tarih | Aralık 2026 ortası (sahibinin tahmini: "1 ay sonra falan")                                         |
| Sahibinin isteği | "Bunları iyice, tamamını kaydet ki ileride kayıp yaşamayalım"; "işlemlerin tamamını detaylıca yaz" |
| Bakımı           | Bulut oturumları: bilgisayarda yapılacak her yeni iş bu belgeye eklenir                            |
| Yürütülmesi      | Sahibinin bilgisayarındaki Claude Code oturumu (`docs/dj/YEREL-OTURUM.md`)                         |

## 1. Amaç ve kapsam

Lyraska'nın bazı işleri bulutta yapılamaz. Bunlar beş grupta toplanır:

- gerçek ses aygıtı, ekran kartı ya da kulak gerektiren denemeler;
- sahibinin müzik kütüphanesiyle yapılan ölçümler;
- ekran kartıyla (RTX 4050) hızlanan ağır model ölçümleri;
- lisansı yüzünden yalnızca sahibinin bilgisayarında kurulabilen yerel model paketleri;
- GitHub arayüzünde yalnızca sahibinin basabileceği ayar düğmeleri.

Bu belge bu işlerin **tek ve eksiksiz listesidir**. Her işin ayrıntılı tarifi ya burada ya da bağlantı verilen maddededir
(çoğu `docs/DOGRULAMA.md`'de). Bir işin aracı henüz yazılmadıysa bu, açıkça "Araç hazır değil" diye belirtilir.

Sahibinin kararı (11 Kasım 2026, `BILGI-BIRIKIMI.md`): bu işler en sona bırakılır. O güne kadar bulut oturumu sahibini
beklemeden çalışır.

## 2. Değişmez kurallar

1. **Disk:** yalnızca `D:` kullanılır. Çalışma klasörü `D:\Lyraska-calisma\`; Rust derlemesi için
   `CARGO_TARGET_DIR=D:\Lyraska-calisma\target`. `C:` kullanılmaz. Bir araç `C:`'ye yazmak zorundaysa önce sahibine
   sorulur.
2. **Ağır işler sırayla çalışır:** derleme, model ve ses ölçümü aynı anda çalışmaz. Bilgisayar sahibinin günlük
   bilgisayarıdır: en çok 4 çekirdek kullanılır (`-j 4`, `RUST_TEST_THREADS=4`), uzun işler düşük öncelikle çalışır.
3. **Depoya ses, model ağırlığı ve kişisel veri girmez.** Depoya yalnızca betikler, sayılar ve özet tablolar girer.
   Yerel paketler (Ton, Davul, Kulaklık, Söz, ileride Yapı) depoya, kurulum dosyasına ya da herkese açık bir yere asla
   konmaz.
4. **Uydurma yok.** Ölçülmeyen sayı yazılmaz; varsayım "varsayım" diye yazılır. Buluttaki süreler bu bilgisayara
   aktarılmaz, burada yeniden ölçülür (`BILGI-BIRIKIMI.md`: "hız bulutta değil kullanıcının işlemcisinde ölçülür").
5. **Ön kayıt:** ölçümler, bulutta yazılmış ön kayıtlarına göre yapılır; ölçüt, set ve eşik sonradan değişmez.
   Sapma olursa sonuç belgesine yazılır.
6. **Sahibine teknik iş bırakılmaz.** Komutları Claude çalıştırır. Sahibinden yalnızca kulakla tercih, gözle
   değerlendirme ve düğme onayı istenir; hangi pencerede neye basılacağı tam olarak söylenir.
7. **PowerShell betikleri** (Windows PowerShell 5.1) şu kurallara uyar: UTF-8 BOM, `$ErrorActionPreference = "Stop"`,
   her dış komuttan sonra `$LASTEXITCODE` denetimi, "Bitti" yalnızca SHA-256 denetimi geçtikten sonra.

## 3. Özet tablo

Durum: `[ ]` yapılmadı, `[x]` yapıldı (sonucu belirtilen yere yazılır). Süre sütunu yalnızca ölçülmüş değeri verir;
ölçülmemişse "ölçülmedi" yazar.

| No    | İş                                        | Tür     | Ön koşul     | Bilinen süre / boyut                                        | Ayrıntı                            | Durum |
| ----- | ----------------------------------------- | ------- | ------------ | ----------------------------------------------------------- | ---------------------------------- | ----- |
| SB-01 | Hazırlık ve araç denetimi                 | Kurulum | —            | ölçülmedi                                                   | §4.1                               | [ ]   |
| SB-02 | Test sürümünü kurmak                      | Kurulum | SB-01        | ölçülmedi                                                   | §4.1, DOGRULAMA "Nasıl kullanılır" | [ ]   |
| SB-03 | Paketsiz ton (bgate) denemesi             | Deneme  | SB-02        | bulutta şarkı başına 0,15–0,27 sn ek                        | DOGRULAMA I6                       | [ ]   |
| SB-04 | Ton paketi                                | Paket   | SB-03        | çıktı 2,7 MB                                                | §4.2, DOGRULAMA I4, YEREL-OTURUM   | [ ]   |
| SB-05 | Kulaklık paketi                           | Paket   | SB-02        | 8 850 dosya, ~4,3 MB; bulutta 51 sn                         | DOGRULAMA C4b                      | [ ]   |
| SB-06 | Davul paketi ve görsel tepki              | Paket   | SB-02        | indirme 5,4 MB, çıktı 1,8 MB                                | DOGRULAMA I5                       | [ ]   |
| SB-07 | Söz paketi ve söz hizalama                | Paket   | SB-02        | 366 MB                                                      | DOGRULAMA H5                       | [ ]   |
| SB-08 | Y1: kütüphaneyi ritim modeliyle ölçmek    | Ölçüm   | SB-02        | tavan: 1000 şarkıda bütün analiz ≤ 2 saat (hedef)           | YEREL-OTURUM Y1                    | [ ]   |
| SB-09 | Yapı karnesinin 300 şarkısı               | Ölçüm   | SB-01        | bulutta ortanca 225 sn/şarkı (CPU); 13,2 GB yalnız günlükte | §4.3, DOGRULAMA I8                 | [ ]   |
| SB-10 | Kaynak ayrıştırma: GPU yolu kararı        | Karar   | SB-01        | ölçülmedi                                                   | §4.3                               | [ ]   |
| SB-11 | Davul F4 ikinci set, HTDemucs tract hızı  | Ölçüm   | SB-06        | bulutta Demucs 98 sn / 4 dk şarkı (PyTorch)                 | §4.3                               | [ ]   |
| SB-12 | Tını: "aynı alt tür" ölçütü               | Ölçüm   | SB-08        | ölçülmedi                                                   | §4.3                               | [ ]   |
| SB-13 | Y2: DJ mixleri                            | Ölçüm   | SB-01        | ölçülmedi                                                   | YEREL-OTURUM Y2                    | [ ]   |
| SB-14 | Faz 8 ölçümleri                           | Ölçüm   | araç yok     | —                                                           | §4.3                               | [ ]   |
| SB-15 | Kör geçiş testi                           | Kulak   | SB-08        | 20–30 çift + 3 × 20 çift                                    | DOGRULAMA I3                       | [ ]   |
| SB-16 | Akıllı geçiş ve bas takası                | Kulak   | SB-08        | 20 çift                                                     | DOGRULAMA B18, H10                 | [ ]   |
| SB-17 | Zaman germe (iki kör test)                | Kulak   | germe üründe | 2 × 20 çift                                                 | DOGRULAMA H13                      | [ ]   |
| SB-18 | ABX kör testi                             | Kulak   | SB-02        | ölçülmedi                                                   | DOGRULAMA B9                       | [ ]   |
| SB-19 | Günlük kullanım denemeleri                | Deneme  | SB-02        | —                                                           | §4.5                               | [ ]   |
| SB-20 | Şarkı haritası şeridinin akıcılığı        | Deneme  | SB-02        | bulutta: patlamada tam ekran sahnenin 1,5–2,2 katı yük      | DOGRULAMA I7                       | [ ]   |
| SB-21 | Açık geri bildirimler (drop, söz kayması) | Bilgi   | SB-02        | —                                                           | §4.5                               | [ ]   |
| SB-22 | GitHub: fork PR onay ayarı                | Düğme   | —            | —                                                           | §4.6                               | [ ]   |
| SB-23 | GitHub: dört dal silme                    | Düğme   | —            | —                                                           | §4.6                               | [ ]   |

## 4. İşlerin tarifi

Her iş aynı başlıkları taşır: **Amaç**, **Ön koşul**, **Adımlar**, **Beklenen sonuç**, **Bildirilecek**. Ayrıntısı
başka belgede olan işlerde orası esastır; burada yalnızca yürütme sırası ve eksik bilgiler yazılır.

### 4.1 Hazırlık (SB-01, SB-02)

- **Amaç:** ölçüm ve derleme ortamını `D:`'de kurmak; programın güncel test sürümünü yüklemek.
- **Adımlar:**
  1. `D:`'deki boş alan denetlenir (7 Kasım'da 194 GB boştu).
  2. `nvidia-smi` çalıştırılır; RTX 4050 ve sürücü görünmeli.
  3. Kurulu araçlar denetlenir, eksik olan kurulur: git, Rust (rustup), Python 3.12, ffmpeg, yt-dlp, Node.js (deponun
     sürümü). Yönetici onayı gerekirse sahibine hangi pencerede neye basacağı söylenir.
  4. Depo `git pull` ile güncellenir; iş `main`'den açılan ayrı bir dalda yapılır.
  5. Test sürümü kurulur: <https://github.com/Allenwalkerr/Lyraska/releases/download/test-surumu/Lyraska-Kurulum.exe>.
     Windows "bilinmeyen yayımcı" derse **Ek bilgi → Yine de çalıştır**.
  6. **Ayarlar → Program**'daki sürüm numarası (`0.1.N`) not edilir; bütün sonuçlar bu numarayla yazılır.
- **Beklenen sonuç:** araçların sürümleri ve `D:`'deki boş alan, oturumun ilk notuna yazılmış olur.

### 4.2 Yerel paketler (SB-03 – SB-07)

Sıra önemlidir. **SB-03 (paketsiz ton) Ton paketinden önce denenir**: paket kurulunca ton artık paketten gelir ve
paketsiz yol görülemez.

- **SB-03, paketsiz ton (bgate):** DOGRULAMA I6. Kütüphane tonları bir kez yeniden bulur; tonu bilinen 5–10 şarkı
  karşılaştırılır.
- **SB-04, Ton paketi:** `src-tauri\ton-modeli\hazirla.ps1` çalıştırılır. Betik madmom 0.16.1'i indirir, çevirir ve
  `D:\Lyraska-calisma\ton-paketi\ton-modeli.onnx`'i üretir; iki SHA-256'yı denetler. Sonra **Ayarlar → Ton paketi →
  Ton paketini ekle…** ile o dosya seçilir. Denenecekler DOGRULAMA I4'te. Lisans: CC BY-NC-SA 4.0, yalnızca bu
  bilgisayarda.
- **SB-05, Kulaklık paketi:** `src-tauri\kulaklik-paketi\hazirla.ps1` çalıştırılır. Betik AutoEq'in sabit commit'inden
  (`7ae0f56d…`) yalnızca hazır profilleri indirir ve `D:\Lyraska-calisma\kulaklik-paketi\AutoEq` klasörünü üretir.
  Sonra **Ekolayzer → Kulaklık düzeltmesi → AutoEq klasöründen kur** ile o klasör seçilir. Denenecekler DOGRULAMA C4b'de.
  Betik GitHub'ın saatlik sınırına takılırsa bir saat sonra kaldığı yerden sürer.
- **SB-06, Davul paketi:** `src-tauri\davul-modeli\hazirla.ps1` çalıştırılır (Python 3.12 gerekir, TensorFlow gerekmez).
  Betik `D:\Lyraska-calisma\davul-paketi\davul-modeli.onnx`'i üretir. Sonra **Ayarlar → Davul paketi → Davul paketini
  ekle…** ile o dosya seçilir. Denenecekler DOGRULAMA I5'te. Kütüphanenin davul analizinin süresi bu bilgisayarda
  ölçülür.
  - Görsel tepki (14 Kasım 2026): vuruşlar Görsel Yönetmen'e bağlandı (nabzın türü). Sahneler davula tepki vermez
    (sahibinin kararı); Davul paketi kuruluysa varsayılan modda zil yoğunluğu gök, yol ve sahne ışığının hızını biraz
    değiştirir (sahibinin kararı: açık kalsın); güvenli modda hiçbir şey değişmez. Denenecekler DOGRULAMA I5'te;
    örnek tepkilerin kayıtları `docs/gorsel/davul-taslak/`.
  - Kalite karşılaştırması: `docs/arastirma/davul-olcum/FUZYON-SONUC.md`.
  - Varsayılan ADTOF'tur. "Yüksek kalite" seçeneği (Demucs → ADTOF, Slakh'ta kick 0,953'e karşı 0,914) henüz
    programa bağlanamıyor: HTDemucs'un ONNX dışa aktarımı başarısız.
- **SB-07, Söz paketi:** test sürümü sayfasından Söz paketi indirilir (366 MB). Sözler panelinde **Söz paketini ekle…**
  ile kurulur. DOGRULAMA H5'e göre en az 5–10 Türkçe şarkıda denenir; kaç satırın kaydığı şarkı şarkı yazılır
  (`docs/arastirma/soz-hizalama/`).
- **Bildirilecek (hepsi için):** "Durum: kurulu" yazıp yazmadığı; betiğin son satırı ("Bitti" ya da kırmızı HATA ve
  altındaki açıklama); ilgili DOGRULAMA maddesinin sonuçları.

### 4.3 Ağır ölçümler (SB-08 – SB-14)

Bu ölçümler **sırayla** yapılır. Önce SB-08 gelir, çünkü kör testler ve tını ölçümü kütüphanenin yeni analizine dayanır.

**SB-08, Y1: kütüphaneyi ritim modeliyle yeniden ölçmek.** Tarif `docs/dj/YEREL-OTURUM.md` Y1'dedir; başlatıcı
`docs/arastirma/koy-isi/betikler/koy-isi.ps1 -RitimModeli <ritim-modeli.onnx>`. Aynı ölçümle iki açık kapanır:

- ritim modelinin bu işlemcideki hızı (şarkı başına saniye, gerçek zaman katı);
- Türk aksak ve maksum şarkılarda, model öncesi ve sonrası ölçü ve tempo, şarkı şarkı.

**SB-09, yapı karnesinin 300 şarkısı ve SongFormer'ın hızı ve belleği.**

- **Amaç:** bulutta yarıda kalan ölçümü tamamlamak ve kesin kararı vermek. Bulutta ekran kartı yoktu; sahibinin
  kararıyla (13 Kasım, 20:35) ölçüm ara sonuçla kapandı.
- **Ara sonuç** (`docs/arastirma/yapi-olcum/SONUC.md`): Lyraska (BHX 200) HR.5F 0,415; SongFormer (BHX 114 / BC 55)
  0,708 / 0,689, Lyraska'dan +0,285; All-In-One (BHX 70 / BC 32) 0,561 / 0,566. Aynı 32 BC şarkısında SongFormer 0,677,
  All-In-One 0,566. Ara karar: SongFormer, yerel "Yapı paketi" olarak.
- **Ön koşul:** SB-01. Ön kayıt `e825257`; sıra `sira.txt`'teki önceden karıştırılmış sıra. Ön kayıttaki 12 saatlik
  bütçe burada uygulanmaz (sapma, `SONUC.md` §6.6); ara karar ile 300 şarkılık karar ayrılırsa **300 şarkılık karar
  geçerlidir**, eşikler ve karar kuralı (§5–§7) aynen uygulanır.
- **Adımlar:** DOGRULAMA I8 ve `SONUC.md` §8. Klasör `D:\Lyraska-calisma\yapi-olcum\` (ses ~2,5 GB, ağırlıklar ~2,8 GB;
  depoya girmez).
  1. `ses_indir.py` ile 300 şarkının sesi indirilir (küme dosyası ve her ses SHA-256 ile denetlenir).
  2. SongFormer **işlemcide** çalıştırılır (`songformer_calistir.py`; birincil plan). 300 şarkının hepsi **aynı
     aygıtta** ölçülür; şarkı başına süre ve tepe bellek yazılır. Kapanma nedeni (bellek ya da başka) ayrı kaydedilir;
     aynı şarkı ikinci kez düşerse betik durur.
  3. Uzun bir şarkıda (BC_fed851) özgün dikkat ile bellek dostu dikkatin logitleri karşılaştırılır
     (`songformer_olc.py --logit`, `esdeger_denetim.py --logit`).
  4. All-In-One WSL2'de çalıştırılır (`a1_kur.sh`, `a1_calistir.sh`).
  5. `yapi_olcum degerlendir` ve `karsilastir.py` ile sonuçlar; kesin karar `SONUC.md`'ye yazılır.
  6. BHX_0044 (bulutta bellekten düşen) yeniden denenir; sonucu "bilgi" olarak yazılır.
- **İsteğe bağlı:** RTX 4050 (6 GB) 420 sn'lik pencereye büyük olasılıkla yetmez. Denenir ve yeterse GPU sonucu 300
  şarkıda baştan ölçülür, ayrı raporlanır.
- **Beklenen sonuç:** kesin hüküm. Ardından SongFormer'ı yerel "Yapı paketi" olarak bağlama kararı sahibine sorulur
  (ölçüt: bu bilgisayarda süre ve bellek kabul edilebilir mi). MuQ ağırlığı CC BY-NC: paket yalnız bu bilgisayarda.
- **Bulut ölçümü:** ortanca 225 sn/şarkı (2 iş parçacığı, CPU); 13,2 GB yalnızca bellekten öldürülen süreçlerin
  günlüğünde gözlendi, biten şarkıların belleği yazılmadı.

**SB-10, kaynak ayrıştırma.** MUSDB18-HQ'da HTDemucs, SCNet XL IHF, BS-RoFormer ve bunların harmanı karşılaştırılıyor
(ACIK-KONULAR İş sırası 2). Kazanan model için iki yol var: tract ile işlemcide ya da RTX 4050 ile GPU'da. Bu karar
sahibine sorulur ve hız bu bilgisayarda ölçülür. **Araç hazır değil:** karşılaştırma bulutta bitince buraya adım
adım eklenir.

**SB-11, davul F4 ve HTDemucs hızı.** F4 (Demucs → ADTOF + LarsNet kick) Slakh'ta kick'te +0,013 kazandırdı;
ön kayıttaki çıta +0,02 idi. Gerçek kayıtlarda kazanç daha büyük: MDB 23'te +0,019, MDB 11'de +0,031
(`FUZYON-SONUC.md`). Yapılacak iki ölçüm:

- yeni bir ön kayıtla ikinci bir set;
- HTDemucs'un tract'ta hızı (STFT dışarıda).

**Araç hazır değil:** ön kayıt bulutta yazılınca buraya eklenir.

**SB-12, tını: "aynı alt tür" ölçütü.** S3c, CLAP tını vektörünü seçiciye bağlamayı dört koşula bağladı
(`docs/arastirma/tini-olcum/S3C-SONUC.md`); bunlardan biri sahibinin kütüphanesinde ölçülecek. **Araç hazır değil.**
Ayrıca CLAP'ın kurulum boyutu (~150 MB) sahibine sorulacak.

**SB-13, Y2: DJ mixleri.** Tarif `docs/dj/YEREL-OTURUM.md` Y2'de. Önce DJ sayısı seçilmeli: belgelerde 36, 20 ve
8 + 12 olmak üzere üç farklı sayı geçiyor.

**SB-14, Faz 8 ölçümleri.** Yol haritasındaki Faz 8 karnesi. **Araç hazır değil:** yazıldıkça buraya eklenir.

### 4.4 Kulakla yapılan testler (SB-15 – SB-18)

Genel koşul: kulaklıkla, sessiz bir yerde, sahibinin kendi şarkılarıyla; bir oturumda en çok 10–15 çift, sonra ara.

- **SB-15, kör geçiş testi:** DOGRULAMA I3. **Kör test → Geçiş** sekmesinde iki test yapılır:
  - **Akıllı ↔ düz:** bir türde 20–30 çift;
  - **Bas takaslı ↔ takassız:** 20 çift.
  - **Süzgeçli ↔ süzgeçsiz çıkış** ve **Yankılı ↔ yankısız çıkış:** 20'şer çift (efektler bu sonuca göre açılır).

  Sonuç yalnızca test bitince görünür. Sonuç dosyası
  `%APPDATA%\io.github.gozlemesevdalisi.lyraska\gecis-testi.json`; depoya yalnızca sayılar girer.

- **SB-16, akıllı geçiş ve bas takası:** DOGRULAMA B18 ve H10. Karar kuralı: 20 çiftte 12'den az tercih edilirse bas
  takası varsayılan olmaz.
- **SB-17, zaman germe:** DOGRULAMA H13. İki zorunlu kör test, ±%4 tempoda:
  - Bungee ↔ Signalsmith, 20 çift: araç `src-tauri/examples/kor_germe.rs`. Sahibinin seçtiği 10 şarkı tek bir klasöre
    kopyalanır (ör. `D:\Lyraska-calisma\germe-sarkilar`), sonra `cd src-tauri` ve
    `cargo run --release --example kor_germe -- hazirla D:\Lyraska-calisma\germe-sarkilar D:\Lyraska-calisma\test1`.
    Sahibi `test1`'deki çiftleri dinleyip `cevaplar.txt`'yi doldurur (`anahtar.json` açılmaz), sonra
    `cargo run --release --example kor_germe -- degerlendir D:\Lyraska-calisma\test1`; çıktı
    `docs/arastirma/p6-germe/kor-dinleme-sonuc.md`'ye yazılır (şarkı adları ve ses dosyaları depoya girmez);
  - germe ↔ varispeed, 20 çift: programda (Kör test → Geçiş, "Germeli ↔ varispeed").

  Eşik: 20'de 15. Bunun altındaki sonuç "fark gösterilemedi" demektir, "fark yok" değil.

- **SB-18, ABX:** DOGRULAMA B9.

### 4.5 Günlük kullanım denemeleri ve açık geri bildirimler (SB-19 – SB-21)

DOGRULAMA'nın şu maddeleri henüz denenmedi ya da sonuçları madde madde yazılmadı:

- **A7–A17:** kütüphane; A15 drop doğruluğu sahibinin şarkılarıyla.
- **B6, B11:** bit-perfect; sesi kısık başlanır.
- **B12b–B12e:** küçültülmüş pencere, aygıt meşgul, dinleme geçmişi, beğen düğmesi; ayrıca **B17** (Windows ses
  iyileştirmeleri / Raw).
- **D13, D14:** "Kendi resmin" çubukları, Otomatik DJ paneli.
- **E10–E13:** MilkDrop, sözler.
- **F3:** yedek ve geri yükleme.
- **H1–H12, I1, I2:** son haftalarda eklenenler, kaldığı yerden sürdürme, medya tuşları.
- **SB-20, I7:** şarkı haritası şeridinin sekiz görünümü. En önemlisi Neon, 3B dalga, Yıldız tozu ve Aurora'nın bu
  ekran kartında akıcı olup olmadığı. Tutmazsa ilk önlem şeridin piksel oranını 1'e indirmek.

**SB-21, açık geri bildirimler:**

- **Drop:** 656 şarkıda gösterilen drop sayısının ortancası 2; 9 drop gösteren bir şarkı var. Şarkının adı istenir.
  Olası neden tempo iki katı olabilir, ama doğrulanmadı.
- **Söz kayması:** Sean Paul – Mad Love'da satırlar kayıyor ("Watch the tempo" tekrarı, 82 satır). Ses dosyası
  yalnızca sahibinde.

Her denemenin sonucu DOGRULAMA'daki "Bildirdikleriniz" tablosuna madde numarasıyla yazılır (✅ / ❌ ve bir cümle).
Hata olursa **Ayarlar → Hata günlüğü**'ndeki `lyraska.log` eklenir.

### 4.6 GitHub'da sahibinin basacağı düğmeler (SB-22, SB-23)

Bu iki iş 11 Kasım devir notunda (`docs/devlog/2026-11-11.md`, "Sıradaki adım") sahibine bırakıldı. Nedenleri ve
hangi dalların silineceği o notta ayrıntılı yazılı değil. O gün önce ikisinin hâlâ gerekli olup olmadığı denetlenir;
gerekliyse hangi sayfada hangi düğmeye basılacağı adım adım yazılır.

- **SB-22, fork PR onay ayarı:** deponun **Settings → Actions** ayarlarından biri. Yalnızca depo sahibi değiştirebilir.
- **SB-23, dört dal silme:** silinmesi gereken dört dal. Dal silme bulut oturumunda yapılamadığı için sahibine
  kalmıştı.

## 5. Sonuçların kaydı

- Her işin sonucu ilgili sonuç belgesine ya da DOGRULAMA "Bildirdikleriniz" tablosuna yazılır. Ardından bu belgedeki
  satırı `[x]` olur ve yanına tarih ve sürüm numarası eklenir.
- Ölçüm sonuçları küçük PR'larla `main`'e girer; ses, model ve kişisel dosyalar girmez.
- Biten iş `docs/ACIK-KONULAR.md`'den silinir; ayrıntı o günün devir notunda kalır.

## 6. Bu belgenin bakımı

- Bulutta yeni bir iş "sahibinin bilgisayarında" diye ertelenirse aynı PR'da bu belgeye satır eklenir: özet tabloya
  ve §4'e, aynı başlıklarla.
- Aracı yazılan bir işin "Araç hazır değil" notu, aracın PR'ında adım adım tarifle değiştirilir.
- Bir madde başka bir belgeye bağlanıyorsa bağlantının hedefi aynı PR'da denetlenir (`npm run check:docs`).
