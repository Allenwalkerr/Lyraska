# P6 zaman germe: ölçüm sonuçları ve karar

13 Kasım 2026. Kurallar ölçümden önce yazıldı: [ON-KAYIT.md](ON-KAYIT.md) (commit `bb0d8e8`, uzak dala ölçümden önce
gönderildi). Bu belge sonuçları o kurallara göre okur. Bütün ölçümler **bulutta** (Intel Xeon 2,1 GHz, 4 çekirdek,
paylaşımlı) yapıldı; **kulakla dinlenmedi**. Sahibinin kulağı ve işlemcisi yerine geçmez (§6).

## Özet

**Öneri: Bungee Basic** (`bungee-sys`/`bungee-rs` 0.1.1, MPL-2.0). Signalsmith Stretch ikinci finalist.

| Aday                                  | Kabul (§5), parça parça                                                 | D1 (dB, düşük iyi) | İşlemci (×gerçek zaman) | Hüküm                                           |
| ------------------------------------- | ----------------------------------------------------------------------- | ------------------ | ----------------------- | ----------------------------------------------- |
| **Bungee Basic** (`bungee`)           | geçti                                                                   | 1,094              | 0,017                   | **seçilen** (iki okumada da geçen tek üst aday) |
| **Signalsmith Stretch 1.4.0** (`ss`)  | **kaldı**: D2 2,63 dB (m11, T 0,92; 88 koşunun 2'si); ortalamayla geçti | **1,078**          | 0,014                   | **ikinci finalist** (sahibinin kör testi)       |
| Signalsmith "ucuz" (`ss-ucuz`)        | geçti                                                                   | 1,200              | 0,008                   | geçti; Bungee'den %9,7 kötü                     |
| Rubber Band R3 (`rb-r3`)              | **kaldı**: D2 4,77 dB (88'in 63'ü > 2), E2 2,43 dB                      | 3,133              | 0,097                   | red (varsayılan ayarla)                         |
| Rubber Band R2 (`rb-r2`)              | **kaldı**: perde 101 sent; gecikme yayılımı 1,55 ms; D2                 | 2,313              | 0,033                   | red                                             |
| `timestretch` 0.16.0 (`ts`, saf Rust) | **kaldı**: oynama 16 ms, oran hatası 1,9·10⁻³; gecikme yayılımı 18 ms   | 2,061              | 0,034                   | red                                             |

- **Okuma sorunu (bağımsız inceleme buldu):** ön kayıt D2 (≤ 2 dB) ve E2 (≤ 1 dB) kurallarında 11 parçanın nasıl
  birleştirileceğini yazmıyor (C3'te "parça medyanlarının ortalaması" diye yazıyor). Özet betiğinin ilk hali (sonuçlardan
  önce yazıldı) her oranda parça **ortalamasını** aldı; ön kaydın harfiyen okuması her koşunun (parça × oran) kurala
  uymasıdır. İki okuma da hesaplandı (`sonuc/ozet.txt`):
  - **Parça parça** (harfiyen): geçenler Bungee ve `ss-ucuz`; D1 farkı %9,7, eşli bootstrap %95 GA [0,003; 0,244] dB,
    0'ı içermiyor ve %3'ün üstünde ⇒ **Bungee seçilir**.
  - **Parça ortalaması:** geçenler Signalsmith, Bungee, `ss-ucuz`; Signalsmith–Bungee D1 farkı %1,5 (GA [0,003; 0,033];
    %3'ün altında) ⇒ eşdeğer; C3 ve E1 geçerlilik kuralını geçemediği için (§2) tümleştirme maliyeti belirler ⇒ Signalsmith.
  - Signalsmith'in kaldığı yer gerçek bir renklenme: m11 (Runaway) %8 yavaşlatılınca 125 Hz bandında −2,63 dB bas kaybı
    (Bungee aynı yerde −1,12 dB; yeniden ölçüldü). **Bungee iki okumada da geçiyor ve D1'de Signalsmith'le eşdeğer**:
    sağlam öneri Bungee. Maliyet (C++20, Eigen, CMake ≥ 3.30) kaliteyi geçemez (CLAUDE.md "kalite kısılmaz" ilkesiyle
    aynı yönde). Karar sahibinin kör testiyle kesinleşir (§6).
- Rust sarmalayıcısının içindeki eski Signalsmith (`signalsmith-stretch` 0.1.3, C++ `c598726`) bütün ölçülerde 1.4.0 ile
  aynı çıktı: ikinci finalist gerekirse sarmalayıcı olduğu gibi kullanılabilir.
- Rubber Band'in red nedeni lisans değil, ölçü. Varsayılan `OptionChannelsApart` stereo karışımda ortayı (mono) bozuyor;
  Rubber Band'in kendi belgesi de bunu söylüyor (§3). Belgede önerilen `OptionChannelsTogether` ile (keşif, karara
  girmez) stereo düzeliyor ama D1 1,332 (Bungee'den %22 kötü) ve işlemci 0,104 (> 0,10).
- Lyraska'nın ABX'i iki germe çıktısını çoğu parçada hizalayamıyor (dalga benzerliği Bungee ↔ Signalsmith 11 parçanın
  hiçbirinde 0,5'e ulaşmıyor, en çok 0,46; G1): sahibinin kör testi **kör geçiş testi** altyapısıyla yapılmalı (§6).

## 1. Ne çalıştırıldı

- Adaylar ve sürümler ön kayıttaki gibi (`sonuc/surumler.txt`): Rubber Band `e4296ac` (4.0.0), Signalsmith Stretch
  `88061fd` (1.4.0) + Linear `7bb1c8f` (0.6.6), `signalsmith-stretch` 0.1.3 crate'i (SHA-256 `51dae6f1…`), `bungee-sys`
  0.1.1 crate'i (`45fb2d75…`; içindeki Bungee kaynağı, CMake yerine doğrudan g++ ile), `timestretch` =0.16.0.
- Akış kipi, 1024 karelik bloklar, tek iş parçacığı, g++ 13 `-O3`. Gecikme her kütüphanenin kendi API'siyle telafi
  edildi; kalan gecikme ölçüldü (A).
- 13 oran × 18 girdi (7 sentetik, 11 gerçek müzik, CC BY) × 10 aday/kontrol = **2340 koşu**, hatasız. Keşif: 2 ayar ×
  234 = 468 koşu. Kanal kanal D1: 7 aday × 88. G1: 2 oran × 11 parça × 7 çıktı.
- Betikler `olcum/` altında; ham sonuçlar `sonuc/ham.jsonl`, `kesif.jsonl`; özet `sonuc/ozet.json` ve `sonuc/ozet.txt`.

Yeniden üretmek (Linux; `g++`, `curl`, `ffmpeg`, `cargo`, Python 3 + numpy + scipy):

```text
cd docs/arastirma/p6-germe/olcum
W=/tmp/p6                                   # depo dışı çalışma klasörü (≈ 2 GB)
sh build.sh $W && python3 -I sentetik.py $W/girdi && python3 -I muzik.py $W/girdi
python3 -I olc.py $W --is 4 --basarimsiz     # ≈ 20 dk (4 çekirdek)
python3 -I olc.py $W --is 4 --kesif --basarimsiz
python3 -I benzerlik.py $W && python3 -I kanal.py $W
python3 -I basarim.py $W                     # F: 3 oturum × 5 tekrar + bellek (boş makinede)
python3 -I ozet.py $W
```

### Ön kayıttan sapmalar

1. **Başarım (F) yeniden ölçüldü.** İlk ölçümde bellek değeri ölçüm aracının kendi tamponlarını sayıyordu (tepe RSS,
   girdinin dönüştürülmesi sırasında oluşuyor). Araç anlık RSS'e (`/proc/self/statm`) geçirildi, F bütünüyle yeniden
   alındı; Rubber Band R3'ün katsayısı eşiğe çok yakın çıktığı (0,096–0,104) için, yeni sayıları görmeden, F1 **3
   oturumun medyanı** (her oturum 5 tekrarın en iyisi) olarak kayda geçirildi. İlk ölçüm `sonuc/basarim-ilk-bellek-hatali.json`.
   Sapma yalnızca R3'ün sınırdaki sonucunu etkiler: 3 oturumun medyanı 0,097 (geçti), en kötü oturum 0,099.
2. `m11` (Runaway) 36 sn'lik bir parça: 30 sn yerine 27,3 sn kesildi.
3. `ts` için akış döngüsü `timestretch::render`'ın kendi döngüsünün aynısı (aynı oturum, 1024 kare); bellek ölçülmedi.
4. Bungee `bungee-sys` 0.1.1'in içindeki kaynaktan CMake'siz derlendi (CMake 3.28 kurulu, kaynak 3.30 istiyor).
5. **D2 ve E2'de parçaların birleştirilmesi ön kayıtta yazılmamıştı** (Özet'teki "okuma sorunu"); iki okuma da
   hesaplandı, öneri ikisinde de geçen adaydan yana. Bağımsız inceleme yakaladı; ilk taslak bu belirsizliği yazmamıştı.
6. A (zamanlama): ön kayıt "kendi şablonuyla çapraz ilinti, ±60 ms" diyordu; kod patlamanın **enerji zarfının tepesini**
   ±150 ms'de arıyor (faz vokoderi gürültü patlamasının fazını değiştirdiği için dalga şablonu güvenilmez; pencere,
   telafi edilmemiş gecikmeyi kaçırmamak için genişletildi). Bütün adaylar ve kontroller aynı yöntemle ölçüldü.
7. D2 bantları: ön kayıt 50 Hz – 12 kHz diyordu; koddaki üçte bir oktav merkezleri 63 Hz – 10 kHz'i kapsıyor.
8. `olcum/basarim.py` bu oturumda satır içi çalıştırılan F adımlarının (3 oturum, medyan, ayrı bellek koşusu) betik
   hâlidir; betik biçimiyle ayrıca yeniden çalıştırılmadı.

## 2. Sonuç tablosu (birincil oranlar 0,92–1,08)

En kötü oran (A, B, D2, E2 için) ya da ortalama (C, D1, E1). `—`: ölçülmedi. Tam tablo: `sonuc/ozet.txt`.

| Ölçü                                              | rb-r3       | rb-r2            | **ss**      | ss-ucuz      | **bungee**        | ts              | ss-0.1.3    | vs (kontrol)   | pv (−)      | ola (−)      |
| ------------------------------------------------- | ----------- | ---------------- | ----------- | ------------ | ----------------- | --------------- | ----------- | -------------- | ----------- | ------------ |
| A oynama %95 / en büyük (ms, S3)                  | 0,26 / 0,35 | 0,23 / 0,25      | 0,34 / 0,37 | 0,71 / 0,72  | 0,12 / 0,14       | **16,1 / 16,9** | 0,34 / 0,37 | 0,005          | 21,4 / 23,2 | 0,45 / 0,46  |
| A oran hatası \|T_etkin/T − 1\|                   | 6·10⁻⁶      | 6·10⁻⁶           | 1·10⁻⁶      | 4·10⁻⁶       | 2·10⁻⁶            | **1,9·10⁻³**    | 1·10⁻⁶      | 6·10⁻⁷         | 1,2·10⁻³    | 6·10⁻⁶       |
| A kalan gecikme medyanı / yayılımı (ms)           | 0,04 / 0,58 | −0,07 / **1,55** | 0,03 / 0,48 | −0,02 / 0,52 | 0,03 / 0,03       | −7,6 / **18,4** | 0,03 / 0,48 | 0,00 / 0,01    | —           | —            |
| A davul (S4 kick) oynama %95 (ms, bilgi)          | 19,9        | 18,4             | 13,3        | 15,6         | 13,8              | 17,5            | 13,3        | 8,0            | 35,6        | 21,2         |
| B perde sapması en büyük (sent)                   | 0,00        | **100,9**        | 0,004       | 0,02         | 0,02              | 0,21            | 0,004       | 144 (beklenen) | 0,00        | 144          |
| B titreme (dB, bilgi)                             | 0,57        | 4,92             | 0,57        | 0,83         | 0,58              | 0,57            | 0,57        | 0,84           | 0,57        | 1,66         |
| C1 bulaşma (dB, S3, bilgi)                        | −32,1       | −10,2            | −34,0       | −35,3        | −28,4             | −36,0           | −34,0       | −39,6          | −2,1        | (ölçülemedi) |
| C2 tepe korunumu (dB, S3, bilgi)                  | −0,73       | −2,90            | −0,21       | −0,08        | −0,31             | +1,29           | −0,21       | −0,36          | −7,57       | −3,72        |
| C3 geçici gücü, en kötü oran (geçersiz ölçü)      | 0,92        | 1,08             | 0,96        | 0,96         | 0,98              | 0,99            | 0,96        | 0,99           | 0,63        | 0,95         |
| C4 başlangıç F (bilgi)                            | 0,93        | 0,90             | 0,95        | 0,95         | 0,95              | 0,88            | 0,95        | 0,95           | 0,89        | 0,95         |
| **D1 eşlenmiş log-mel uzaklık (dB)**              | 3,13        | 2,31             | **1,08**    | 1,20         | **1,09**          | 2,06            | 1,08        | 4,57           | 5,43        | 5,98         |
| D1, T < 1 / T > 1                                 | 3,16 / 3,10 | 2,47 / 2,16      | 1,21 / 0,95 | 1,29 / 1,11  | 1,21 / 0,98       | 2,25 / 1,87     | 1,21 / 0,95 | 4,68 / 4,46    | 5,43 / 5,42 | 6,40 / 5,56  |
| D1 bilgi oranları (0,88; 0,90; 1,10; 1,12)        | 3,19        | 2,87             | 1,36        | 1,42         | 1,29              | 2,48            | 1,36        | 7,01           | 5,59        | 6,01         |
| D1, T = 1,00 (germesiz taban)                     | 0,19        | 0,00             | 0,00        | 0,00         | 0,02              | 0,00            | 0,00        | 0,00           | 0,00        | 0,00         |
| D2 renklenme, en kötü oran, parça ortalaması (dB) | **2,55**    | 1,79             | 0,74        | 0,57         | 0,59              | 0,68            | 0,74        | 5,82           | 6,86        | 14,3         |
| D2 renklenme, en kötü koşu, parça parça (dB)      | **4,77**    | **2,89**         | **2,63**    | 1,50         | 1,12              | 1,29            | **2,63**    | 10,6           | 11,4        | 18,7         |
| E1 stereo ilinti hatası (geçersiz ölçü)           | 0,267       | 0,141            | 0,039       | 0,047        | 0,042             | 0,072           | 0,039       | 0,049          | 0,441       | 0,072        |
| E2 yan/orta değişimi, en kötü oran (dB)           | 0,99        | 0,40             | 0,06        | 0,04         | 0,21              | 0,31            | 0,06        | 0,00           | 5,20        | 0,92         |
| E2, en kötü koşu, parça parça (dB)                | **2,43**    | 0,88             | 0,19        | 0,15         | 0,41              | 0,72            | 0,19        | —              | —           | —            |
| E3 kanal sızıntısı (dB, bilgi)                    | −122        | −73              | −87         | −59          | −107              | −159            | −87         | −187           | −81         | −40          |
| F1 gerçek zaman katsayısı (3 oturum medyanı)      | 0,097       | 0,033            | 0,014       | 0,008        | 0,017             | 0,034           | 0,014       | —              | —           | —            |
| F2 en kötü blok (ms; blok 23,2 ms)                | 16,3        | 3,7              | 1,8         | 1,6          | 3,3               | 5,3             | 2,8         | —              | —           | —            |
| F3 bellek (MB)                                    | 4,1         | 2,3              | 1,2         | 1,1          | 0,8               | —               | 1,2         | —              | —           | —            |
| F4 API başlangıç gecikmesi (ms)                   | 46          | 23               | 120         | 140          | 0 (konum damgalı) | 0               | 120         | —              | —           | —            |

D1 oran oran (11 parçanın ortalaması, dB):

| Aday    | 0,88 | 0,90 | 0,92 | 0,94 | 0,96 | 0,98 | 1,00 | 1,02 | 1,04 | 1,06 | 1,08 | 1,10 | 1,12 |
| ------- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- |
| rb-r3   | 3,26 | 3,23 | 3,21 | 3,17 | 3,15 | 3,11 | 0,19 | 3,09 | 3,09 | 3,12 | 3,11 | 3,14 | 3,12 |
| rb-r2   | 3,16 | 3,02 | 2,84 | 2,63 | 2,36 | 2,04 | 0,00 | 1,83 | 2,07 | 2,28 | 2,45 | 2,59 | 2,71 |
| ss      | 1,66 | 1,54 | 1,41 | 1,28 | 1,15 | 0,99 | 0,00 | 0,87 | 0,93 | 0,98 | 1,03 | 1,08 | 1,14 |
| ss-ucuz | 1,64 | 1,53 | 1,45 | 1,35 | 1,25 | 1,12 | 0,00 | 1,03 | 1,09 | 1,14 | 1,19 | 1,23 | 1,28 |
| bungee  | 1,55 | 1,46 | 1,37 | 1,27 | 1,16 | 1,02 | 0,02 | 0,92 | 0,97 | 1,01 | 1,03 | 1,06 | 1,08 |
| ts      | 3,04 | 3,21 | 2,34 | 2,75 | 1,81 | 2,11 | 0,00 | 3,47 | 1,71 | 1,11 | 1,18 | 2,28 | 1,37 |
| vs      | 7,41 | 6,98 | 6,40 | 5,52 | 4,30 | 2,50 | 0,00 | 2,37 | 4,09 | 5,31 | 6,06 | 6,62 | 7,01 |

D1 parça parça (birincil oranların ortalaması, dB):

| Aday   | m01  | m02  | m03  | m04  | m05  | m06  | m07  | m08  | m09  | m10  | m11  |
| ------ | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- | ---- |
| ss     | 1,26 | 1,24 | 1,27 | 1,17 | 0,82 | 0,73 | 0,94 | 1,01 | 1,15 | 1,26 | 1,00 |
| bungee | 1,28 | 1,22 | 1,29 | 1,17 | 0,83 | 0,82 | 0,97 | 1,02 | 1,17 | 1,25 | 1,02 |
| rb-r3  | 4,08 | 3,56 | 3,69 | 2,97 | 2,55 | 2,87 | 2,91 | 2,55 | 2,89 | 3,40 | 2,98 |

Okuma:

- **Ölçülerin kendisi:** varispeed zamanlamada ve geçicide kusursuz (oynama 0,005 ms), perdeyi beklenen kadar kaydırıyor
  (±%8'de ±144 sent); düz faz vokoderi (`pv`) beklendiği gibi her yerde kötü. D1 ve D2 geçerlilik kuralını geçti
  (iki kontrol iki yönde de bütün adaylardan kötü). **C3 ve E1 geçmedi**: `ola` (eşzamansız örtüştür-topla) C3'te
  0,95–0,97 ile `rb-r3`'ten (0,92–0,93) iyi, E1'de 0,072 ile `rb-r3`'ten (0,267) iyi. Kural gereği ikisi bilgi oldu.
  (Nedeni ölçünün duyarsızlığından çok `rb-r3`'ün kendi kusuru; ama kural önceden böyle yazıldı.)
- **Signalsmith ve Bungee** (Signalsmith'in m11'deki bas kaybı dışında) her ölçüde birbirine yakın; D1'de Signalsmith T > 1'de biraz iyi (0,95 / 0,98), T < 1'de
  aynı (1,21). Bungee'nin geçici korunumu (C3, bilgi) biraz iyi (0,98 / 0,96), bulaşması biraz kötü (C1 −28 / −34 dB).
  Ön çalışmanın "Signalsmith yavaşlatırken keskin vuruşu bozuyor olabilir" işareti burada görülmedi: T = 0,92'de S3
  bulaşma −31,8 dB, zaman oynaması ≤ 0,37 ms (ön çalışma vuruşu dalga ilintisiyle arıyordu; burada enerji zarfıyla).
- **Rubber Band R3** perdede ve zamanlamada kusursuz, kanal kanal bakıldığında iyi (§3) ama varsayılan ayarla stereo
  karışımı genişletip mono toplamını bozuyor: yan/orta oranı 88 koşunun 37'sinde 1 dB'den fazla artıyor (en çok
  +2,43 dB, m02, T = 1,04; `ham.jsonl`), orta kanalın uzun süreli spektrumu 88 koşunun 63'ünde 2 dB'den fazla sapıyor
  (en çok 4,77 dB). T = 1,00'da bile işliyor (D1 0,19 dB; örnek düzeyinde SNR 39,6 dB).
- **Rubber Band R2** düşük frekansta perdeyi tutamıyor: 110 Hz sinüs T = 1,04'te 114,4 Hz çıkıyor (= varispeed),
  101 ve 128 Hz'de yan bantlarla (titreme 4,9 dB). 2 kHz'de doğru. Gecikmesi oranla değişiyor (−0,86 … +0,69 ms).
- **`timestretch`** ön çalışmadaki gibi istenen oranı tutmuyor (1,9·10⁻³ = 15 sn'de 29 ms kayma) ve gecikmesi oranla
  değişiyor (18 ms yayılım).
- **Davul (S4) satırı** bütün adaylarda 13–20 ms, varispeed'de bile 8 ms: kick'in zarf tepesiyle ölçmenin tabanı (ön
  çalışmada da görülen yanlılık); kabul S3 ile yapıldı.

## 3. Keşif (ön kayıt dışı; karara girmez)

| Ayar                              | D1 orta (dB) | D1 kanal kanal (dB) | D2 (dB) | E1    | E3 sızıntı (dB) | F1    | Kabul           |
| --------------------------------- | ------------ | ------------------- | ------- | ----- | --------------- | ----- | --------------- |
| ss                                | 1,078        | **1,093**           | 0,74    | 0,039 | −87             | 0,014 | geçti           |
| bungee                            | 1,094        | 1,166               | 0,59    | 0,042 | −107            | 0,017 | geçti           |
| ss-ucuz                           | 1,200        | 1,212               | 0,57    | 0,047 | −59             | 0,008 | geçti           |
| rb-r3 (kanallar ayrı, varsayılan) | 3,133        | 1,248               | 2,55    | 0,267 | −122            | 0,097 | kaldı (D2)      |
| rb-r3, `OptionChannelsTogether`   | 1,332        | 1,930               | 1,17    | 0,047 | −39             | 0,104 | kaldı (F1)      |
| rb-r2 (varsayılan)                | 2,313        | 1,733               | 1,79    | 0,141 | −73             | 0,033 | kaldı (B, A/F4) |
| rb-r2, `OptionChannelsTogether`   | 1,728        | 2,253               | 1,43    | 0,059 | −73             | 0,038 | kaldı (B, A/F4) |

- Rubber Band'in belgesi (`RubberBandStretcher.h`, seçenek 11): `OptionChannelsApart` "highest quality for the
  individual channels but a more diffuse stereo image, an unnatural increase in width, and generally a loss of mono
  compatibility"; `OptionChannelsTogether` "aim to maximise clarity at the centre and preserve mono compatibility …
  slightly lower fidelity for individual channel content". Ölçü ikisini de doğruluyor.
- **Hangi bakışla bakılırsa bakılsın Signalsmith önde**: orta kanalda da (1,08), kanal kanal da (1,09; Rubber Band'in en
  iyi olduğu bakış 1,25). Rubber Band'i "eşit şartlarda" kendi önerdiği ayarla da denedik; sıra değişmedi.

## 4. Karar ve öneri

1. **Ürüne Bungee Basic** (`bungee-rs` 0.1.1 + `bungee-sys` 0.1.1, MPL-2.0; ölçülen kaynak bu crate'in içindeki).
   Gerekçe: kabul kurallarını **iki okumada da** geçen ve D1'de en iyiyle eşdeğer (Signalsmith'ten %1,5 kötü, %3'ün
   altında) tek aday; renklenmesi en düşük (parça parça en kötü 1,12 dB), API gecikmesi yok (çıktı konum damgalı),
   değişken oran ve konum API'nin doğal parçası (vuruş vuruş rampa için uygun). Sonraki PR: bağımlılık + çözme tarafına
   germe; kabulü orada rampalı M2 ve Windows derlemesi.
2. **Signalsmith Stretch ikinci finalist**: D1'de en iyi (1,078) ve en ucuz, ama bir parçada %6–8 yavaşlatırken 125 Hz
   bandında 2,2–2,6 dB bas kaybı. Sahibinin kör testinde ayırt edilir ve yeğlenirse yerine geçer (§6). Bungee Windows'ta
   derlenemezse (C++20, Eigen, CMake ≥ 3.30) de yedek budur; tümleştirmesi daha kolay (C++14, yalnızca başlık).
3. **Rubber Band şimdilik eklenmez.** Lisansı engel değil (GPL-2.0-or-later → GPL-3.0); iki ayarında da ölçüde
   gerisinde ve en pahalısı. `deny.toml`'a `GPL-2.0-or-later` eklemeye gerek kalmadı.
4. **Saf Rust aday yok**: `timestretch` zamanlamayı tutmuyor; kendi uygulama gerekmiyor.
5. **Tempo aralığı:** birincil aralığın tamamında (±%8) Bungee'nin D1'i 0,92–1,37 dB; varispeed'in ±%2'deki değeri
   (2,37–2,50 dB) bunun üstünde. Bu ölçüye göre ±%2'de bile germe varispeed'den az bozuyor (varispeed'in bozması perde
   kayması; sahibi bunu K1 ile kabul etmişti). Varispeed'in yerini germenin alıp almayacağı sahibinin kör testine
   kalır; ölçü germeden yana.

## 5. Rust'a tümleştirme yolu ve lisans adımları

| Konu                   | Signalsmith (`signalsmith-stretch` 0.1.3)                                                                                   | Bungee (`bungee-sys` / `bungee-rs` 0.1.1)                                                                                                                          | Rubber Band (`rubberband` 0.1.5 / `-sys` 0.1.4)                                               |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| Lisans (crate / C++)   | MIT / MIT (Signalsmith Stretch ve Linear)                                                                                   | MPL-2.0 / MPL-2.0 (Eigen MPL-2.0, kissfft BSD-3-Clause)                                                                                                            | GPL-2.0-or-later / GPL-2.0-or-later (ya da ticari)                                            |
| `deny.toml`            | yeni lisans yok (dolaylılar: `bindgen` BSD-3, `clang-sys` Apache-2.0, `libloading` ISC — ön çalışmada `cargo metadata` ile) | yeni lisans yok                                                                                                                                                    | **`GPL-2.0-or-later` eklenir** (bu PR'da eklenmedi)                                           |
| Derleme                | `cc` (C++14) + `bindgen` (derlemede **libclang** ister)                                                                     | `cmake` crate'i (CMake ≥ 3.30), C++20, `cpp_build` sarmalayıcıları; libclang gerekmez                                                                              | `cc` (tek dosya `RubberBandSingle.cpp`, C++11) + `bindgen` (libclang)                         |
| Windows                | mingw-w64 GCC 13 ile C++ kısmı derlendi (bulut); **MSVC denenmedi**; CI ve sahibinin makinesinde LLVM gerekir (`bindgen`)   | mingw-w64 ile 14 kaynak derlendi; MSVC denenmedi; sahibinin CMake sürümü bilinmiyor                                                                                | mingw-w64 ile derlendi (crate'in Windows tanımlarıyla); MSVC denenmedi                        |
| `unsafe`               | yalnızca crate'te (FFI; `unsafe impl Send/Sync`); bizim kodda yok                                                           | yalnızca crate'te                                                                                                                                                  | yalnızca crate'te (`unsafe impl Send`)                                                        |
| Gerçek zaman uygunluğu | Rust sarmalayıcısı çağrı başına ayırmıyor; arayüz iç içe (interleaved) `f32`                                                | tanecikli API güvenli sarmalanmış (`Stretcher`); `analyse_grain`'de ölçümde kullanılan susturma (mute) sayıları yok (etkisi ölçülmedi); `Stream` kurulurken ayırır | `process`/`retrieve` her çağrıda küçük bir `Vec` ayırıyor (çözme iş parçacığında sorun değil) |
| Yaygınlık              | ≈ 192 bin indirme                                                                                                           | `bungee-sys` ≈ 4 bin, `bungee-rs` ≈ 1,7 bin                                                                                                                        | ≈ 2 bin                                                                                       |

Lisans adımları (sonraki PR, Bungee için): `Cargo.toml`'a `bungee-rs`; MPL-2.0 `deny.toml`'da zaten var, yeni lisans
gerekmez (dolaylı bağımlılıkların lisansı o PR'da `cargo deny check licenses bans sources` ile denetlenir; bu PR'da
çalıştırılmadı). `npm run notices` ile `UCUNCU-TARAF.txt` yeniden üretilir ve crate'in içindeki C++ kodunun (Bungee
MPL-2.0, Eigen MPL-2.0, kissfft BSD-3-Clause) lisans metinlerinin dosyada olduğu denetlenir (üretici crate lisansını
alır; gömülü kodun ayrı telif satırları var). MPL-2.0 dosya düzeyinde zayıf "copyleft"tir: Bungee dosyalarını
değiştirirsek değişikliği MPL altında açık tutarız; GPL-3.0 programla birleşmesi serbest (MPL-2.0 §3.3, ikincil lisans; Bungee'nin kaynak dosyalarında "Incompatible With
Secondary Licenses" bildirimi yok, `grep` ile denetlendi).
`docs/LISANSLAR.md`'ye not. Windows: CI'nın Windows işinde CMake sürümü ve MSVC C++20 derlemesi ilk PR'da görülür
(bulutta doğrulanamaz); sahibinin bilgisayarındaki CMake sürümü bilinmiyor.

Signalsmith gerekirse: `signalsmith-stretch` crate'i, yeni lisans yok (MIT; dolaylılar `bindgen` BSD-3, `clang-sys`
Apache-2.0, `libloading` ISC); derlemede libclang (Windows'ta LLVM) gerekir.

**Saf Rust aktarımı (yalnızca C++ derlemesi sorun çıkarırsa):** Bungee'nin kaynağı 14 dosya ve Eigen'e dayanıyor;
aktarımı Signalsmith'inkinden büyük. Signalsmith Stretch tek başlık (1060 satır) + Linear'ın kullanılan kısmı (`fft.h`
1366, `stft.h` 642, `linear.h` 905 satır; platform hızlandırmaları hariç) ≈ 4 bin satır C++. Aktarım orta-büyük iş (O–B);
kazancı: C++/libclang yok, iç hesap `f64` olabilir (C++ sınıfı şablonlu, crate yalnızca `f32` veriyor). Doğrulaması kolay:
bu düzenek aynı girdide iki çıktıyı karşılaştırır. Öneri: yalnızca crate Windows'ta sorun çıkarırsa.

**Gerçek zaman yolu için mimari öneri:**

- Germe **çözme iş parçacığında**, mevcut "karışım çözme tarafında" tasarımıyla (`TASARIM.md`): gelen şarkı çöz →
  aygıt hızına çevir → **ger** → `blend`; halka tampon ve gerçek zamanlı geri çağrı değişmez (ayırma, kilit yok).
- Gecikme: Bungee'de API gecikmesi yok; her çıktı parçası girdideki konumuyla damgalı. Tanecik girdinin konum
  çevresindeki bir aralığını ister (`specify_grain` → `[begin, end)`); çözücü dosyayı önden okuyabildiği için bu
  aralık **dosyanın kendisinden** verilir, `preroll` ile başlangıç girişten önceye alınır ve konumu girişten önceki
  çıktı atılır: ölçülen kalan gecikme 0,03 ms, oranlar arası yayılım 0,03 ms (A). (Signalsmith'te aynı iş `seek()` ile;
  120 ms API gecikmesi, kalan 0,03 ms, yayılım 0,48 ms.)
- Bütçe: Bungee en kötü tanecik 3,3 ms (bulut; blok 23,2 ms), katsayı 0,017. Sahibinin Ryzen'inde doğrulanır.
- Oran rampası (vuruş vuruş, Bittner) Bungee'de tanecik başına `Request.position`/`speed` ile yapılır; **burada yalnızca sabit oran
  ölçüldü**: rampalı akışta M2 vuruş farkı (gecikme telafisi dahil, `gecis_olcum`) sonraki PR'ın kabulüdür.
- `Segment.rate_ratio` konum hesabı: her çıktı parçası girdideki başlangıç ve bitiş konumunu taşıdığı için şarkı zamanı
  tam izlenir (P4b'deki zaman tabanı testi germeli segmente genişletilir).
- `f64` → `f32` dönüşümü germenin iki ucunda; özel (bit-perfect) modda germe yok (K6).

## 6. Sahibinin kör dinlemesi (DOGRULAMA)

G1 (`sonuc/benzerlik.json`, parça başına): `abx.rs`'in dalga benzerliği (eşik 0,5) iki germe çıktısı arasında 11
parçanın ortalamasıyla 0,15–0,35; **Bungee ↔ Signalsmith hiçbir parçada eşiğe ulaşmıyor** (en çok 0,46). 21 çiftin
yalnızca üçünde bir iki parça eşiği aşıyor (`ss-ucuz ↔ bungee` en çok 0,78, `ss ↔ ss-ucuz` 0,56, `rb-r2 ↔ vs` 0,71).
Faz vokoderleri fazı değiştirdiği için dalgalar örtüşmüyor; **Lyraska'nın ABX'i bu çıktıları neredeyse her zaman "aynı
kayıt değil" diye reddeder**. Bu yüzden ön kayıttaki 2. adım (ABX) bu haliyle yapılamaz. Önerilen yol:

1. Germe programa girince **kör geçiş testi**ne (`crossfade_abx`, "1"/"2", tohumlu, sonuç JSON, binom) yeni bir
   karşılaştırma türü: aynı çiftte aynı yerde **germeli hizalı geçiş ↔ varispeed'li ya da düz geçiş** (±%4 tempo
   farkı olan çiftler). 20 çift; 15/20 ve üstü "yeğleniyor" (ön kayıt §7).
2. Bungee ↔ Signalsmith (isteğe bağlı): yalnızca 1. adımda germe yeğlenip sahibi yine de bozulma duyarsa. Gizli adlı
   dosya çiftleri (`cift-01-1.wav` …) ve ayrı anahtar dosyası; tercih "1"/"2" metin dosyasına.
3. Aynı oturumda F1 sahibinin işlemcisinde (çözme iş parçacığında germe süresi).

Bulutta dinleme yapılmadı; "Bungee daha iyi duyuluyor" denmez. Nesnel ölçü yalnızca adayları daralttı.

## 7. Ölçülmeyenler

- Kulakla dinleme (hiçbiri). Sahibinin işlemcisi. MSVC derlemesi. Değişken oran (rampa). 48 kHz ve diğer hızlar
  (hepsi 44,1 kHz). Çok kanallı (> 2) ses. Gerçek şarkı çiftinde M2 (germeli geçişin vuruş farkı).
- D1 bir vekildir: Roberts ve Paliwal'ın hizalama yöntemini kullanır ama onların öğrenilmiş öznel puan modelini
  (MATLAB + ağ) değil; öznel kaliteyle ilintisi bu projede ölçülmedi.
