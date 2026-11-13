# P6 zaman germe: ön kayıt (ölçümden önce yazıldı)

13 Kasım 2026. Bu belge **ölçüm yapılmadan önce** ayrı bir commit olarak depoya girer; sonuçlar ayrı belgede
(`SONUC.md`) bu kurallara göre okunur. Ölçümden sonra bu belgede kural değişmez; değişmesi gereken bir şey
çıkarsa SONUC.md'de "ön kayıttan sapma" diye gerekçesiyle yazılır.

Bağlam: akıllı geçiş tempo farkı ≤ %2'de varispeed (perde kayar, sahibinin kararı K1) ile hizalıyor; daha büyük farkta
perdeyi bozmayan zaman germe (P6) gerekiyor. Otomatik DJ'de "hizaya uygun olmayan" şarkıların setlere girememesinin de
çözüm yolu bu (`docs/dj/DURUM-12-KASIM.md`, sapma 7). Önceki ön çalışma (PR #277,
[GERME-ON-CALISMA.md](../akilli-gecis/GERME-ON-CALISMA.md)) yalnızca sentetik sesle ve Rubber Band'siz yapıldı;
sahibi 13 Kasım'da Rubber Band'i onayladı: "eşit şartlarda ölçülsün". Bu PR yalnızca **ölçüm ve karar**dır; ürüne
bağlama sonraki PR'dır.

## 1. Adaylar (sürümler sabit)

Hepsi **akış (gerçek zamanlı) kipinde**, 1024 karelik bloklarla, tek iş parçacığında çalıştırılır: Lyraska'da germe
çözme iş parçacığında, blok blok yapılacak (`TASARIM.md` "Karıştırma çözme tarafında"). Rubber Band'in çevrimdışı
"study" kipi (bütün dosyayı önce okur) bu kullanım için uygun olmadığı için ölçülmez.

| Kod       | Kütüphane, sürüm                                                                                                                        | Lisans           | Ayar                                                             |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------- | ---------------- | ---------------------------------------------------------------- |
| `rb-r3`   | Rubber Band 4.0.0 (`e4296ac`), tek dosya derlemesi `single/RubberBandSingle.cpp` (yerleşik FFT; `rubberband-sys` 0.1.4 de böyle derler) | GPL-2.0-or-later | `OptionProcessRealTime \| OptionEngineFiner`, gerisi varsayılan  |
| `rb-r2`   | aynı                                                                                                                                    | GPL-2.0-or-later | `OptionProcessRealTime \| OptionEngineFaster`, gerisi varsayılan |
| `ss`      | Signalsmith Stretch 1.4.0 (`88061fd`) + Signalsmith Linear 0.6.6                                                                        | MIT              | `presetDefault(kanal, hız)`                                      |
| `ss-ucuz` | aynı                                                                                                                                    | MIT              | `presetCheaper(kanal, hız)`                                      |
| `bungee`  | Bungee Basic (`bungee-sys` 0.1.1'in içindeki kaynak; sürümü SONUC.md'ye yazılır)                                                        | MPL-2.0          | `Stretcher<Basic>`, tanecikli döngü, sabit `speed`               |
| `ts`      | `timestretch` 0.16.0 (saf Rust, crates.io)                                                                                              | MIT              | perde korunur kipi, varsayılan ayar (ön çalışmadaki gibi)        |

Bilgi için (karara girmez): `ss-0.1.3` = Rust sarmalayıcısı `signalsmith-stretch` 0.1.3'ün içindeki C++ sürümü
(`c598726`, Haziran 2025), aynı CLI ile. Ürüne bağlanacak olan bu olabileceği için 1.4.0'dan farkı raporlanır.

Gecikme telafisi: her CLI kütüphanenin kendi API'siyle başlangıç gecikmesini telafi eder (Rubber Band
`getPreferredStartPad` / `getStartDelay`; Signalsmith `inputLatency` / `outputLatency` ve `seek`; Bungee `preroll`;
`timestretch` kendi bildirdiği gecikme). Kalan gecikme **ölçülür** (bkz. A).

Bir aday bulutta derlenemez ya da çalışmazsa SONUC.md'de "ölçülmedi (neden)" yazılır; yerine başka aday eklenmez.

## 2. Kontroller (ölçülerin işe yaradığını göstermek için)

| Kod      | Ne                                                                   | Beklenen                                            |
| -------- | -------------------------------------------------------------------- | --------------------------------------------------- |
| `vs`     | varispeed (bant sınırlı sinc yeniden örnekleme; perde T kadar kayar) | zamanlama ve geçici en iyi; perde 1200·log2(T) sent |
| `pv`     | düz faz vokoderi (faz kilidi yok; 2048 / 512, Hann), numpy           | **olumsuz kontrol**: "fazlılık", geçici bulanması   |
| `ola`    | eşzamansız örtüştür-topla (2048 / 512, Hann), numpy                  | **olumsuz kontrol**: faz sönümü, geçici ikilenmesi  |
| T = 1,00 | her aday germesiz                                                    | ölçü tabanı (ideal 0)                               |

**Ölçü geçerliliği kuralı:** bir kalite ölçüsü (D1, D2, C3, E1) kararda ancak `pv` ve `ola` o ölçüde birincil
oranların her iki yönünde de (T < 1 ve T > 1) **bütün adaylardan kötü** çıkarsa kullanılır. Çıkmazsa o ölçü yalnızca
bilgi olarak raporlanır ve seçim kuralında bir sonrakine geçilir.

## 3. Girdiler

**Oranlar.** `T` = tempo çarpanı (çıktı süresi = girdi süresi / T). Birincil: 0,92 · 0,94 · 0,96 · 0,98 · 1,02 · 1,04 ·
1,06 · 1,08 (%2–8; B1'de DJ çiftlerinin %93,8'i %8'in altında, `TASARIM.md`; ortada buluşmada şarkı başına ≈ %4).
Bilgi (karara girmez): 0,88 · 0,90 · 1,10 · 1,12. Taban: 1,00.

**Sentetik** (tohumlu, 44,1 kHz, 32 bit kayan nokta, 20 sn; betik `olcum/sentetik.py`; depoya girmez, üretilir):

- S1 saf sinüsler 110, 440, 2000 Hz (−12 dBFS, ayrı dosyalar, iki kanal aynı).
- S2 harmonik ton: f0 = 196 Hz, 12 harmonik, genlik 1/k.
- S3 tık dizisi: 1 ms Hann pencereli geniş bantlı gürültü patlaması, her 0,5 sn (120 BPM); vuruş anları bilinir.
- S4 davul döngüsü: sentetik kick, snare, kapalı hi-hat (16'lık, sağa kaydırılmış), altında sürekli akor; 124 BPM.
- S5 stereo: sol kanalda yalnız 440 Hz, sağda yalnız 660 Hz, ortada (iki kanalda aynı) 550 Hz.

**Gerçek müzik** (açık lisanslı; yalnızca bulutta indirilir, **depoya girmez**; liste, kaynak ve SHA-256
`olcum/muzik.json`'da). Her parçadan 30 sn, başlangıç = süre × 0,4 (90 sn'den kısa parçada × 0,25), stereo 44,1 kHz:

| Kod | Parça (sanatçı)                           | Tür / neden                     | Lisans    |
| --- | ----------------------------------------- | ------------------------------- | --------- |
| m01 | EDM Detection Mode (Kevin MacLeod)        | EDM 128 BPM, ana kullanım       | CC BY 4.0 |
| m02 | Brain Dance (Kevin MacLeod)               | dans 124 BPM                    | CC BY 4.0 |
| m03 | Disco Medusae (Kevin MacLeod)             | disko/funk, hi-hat, bas         | CC BY 4.0 |
| m04 | Rocket Power (Kevin MacLeod)              | rock, gitar, org                | CC BY 4.0 |
| m05 | Night in Venice (Kevin MacLeod)           | caz, saksafon                   | CC BY 4.0 |
| m06 | Porch Swing Days - faster (Kevin MacLeod) | akustik gitar, ses              | CC BY 4.0 |
| m07 | The Entertainer (Kevin MacLeod)           | piyano solo (vuruş + uzun nota) | CC BY 4.0 |
| m08 | Hall of the Mountain King (Kevin MacLeod) | orkestra                        | CC BY 4.0 |
| m09 | Desert City (Kevin MacLeod)               | Orta Doğu, santur, perküsyon    | CC BY 4.0 |
| m10 | Sunshine (feat Andres Franco) (Funnywico) | pop, vokal, 120 BPM             | CC BY 3.0 |
| m11 | Runaway (gpunkz)                          | vokal, 105 BPM                  | CC BY 3.0 |

Kaynaklar: incompetech.com (sayfalarda `creativecommons.org/licenses/by/4.0/`), ccmixter.org (API'nin `license_url`
alanı `by/3.0`). Parçalar MP3'tür (kayıplı); bütün adaylara aynı çözülmüş giriş verildiği için karşılaştırmayı
etkilemez.

## 4. Ölçüler

Hepsi `olcum/olc.py` (numpy, scipy) ile; her aday × oran × girdi için. "Eşlenmiş zaman": çıktıdaki τ anı girdide
τ·T anına karşılık gelir (kalan gecikme çıkarıldıktan sonra).

**A. Zamanlama** (S3; S4 bilgi). Çıktıda her patlamanın yeri, kendi şablonuyla (girdideki patlama) ±60 ms'de çapraz
ilintinin tepesi (kesirli). Hata = bulunan − beklenen (t_girdi / T). Raporlanan: kalan gecikme (hataların medyanı,
ms), oynama (|hata − medyan|'ın %95'i ve en büyüğü, ms), etkin oran (bulunan anların beklenene regresyonunun eğimi;
|T_etkin/T − 1|). İlk ve son 1 sn atılır.

**B. Perde** (S1, S2). Orta %60'ta 1 sn'lik Hann pencereleri, 8 kat sıfır dolgulu FFT, tepe çevresinde parabolik ara
değer; medyan frekans → sapma = 1200·log2(f_çıktı / f_girdi) sent. Ek (bilgi): S1'de 20 ms RMS zarfının dalgalanması
(%95 − %5, dB; "titreme").

**C. Geçiciler.**

- C1 (S3) bulaşma: patlama anının ±3 ms'si dışında, [−30, −3] ms ve [+3, +60] ms pencerelerindeki enerjinin ±3 ms
  içindekine oranı (dB; düşük iyi; girdide ve `vs`'de −∞'a yakın).
- C2 (S3) tepe korunumu: çıktıdaki patlama tepesinin girdidekine oranı (dB; 0 ideal).
- C3 (gerçek müzik) **geçici gücü korunumu**: log-mel (80 bant) spektral akı başlangıç gücü (10 ms adım); girdide
  tepe seçimiyle başlangıçlar; her başlangıç için çıktıda eşlenmiş zamanın ±30 ms'sindeki en büyük güç / girdideki
  güç. Parça başına medyan; 1 ideal.
- C4 (gerçek müzik, bilgi) başlangıç F-ölçüsü (±20 ms) girdi başlangıçları (eşlenmiş) ile çıktıda bulunanlar.

**D. Spektral bozulma** (gerçek müzik; orta kanal (L+R)/2).

- D1 (**birincil kalite ölçüsü**) eşlenmiş log-mel spektral uzaklık (dB): STFT 2048 / 512 Hann, 80 mel bant
  30 Hz – 16 kHz, güç dB'de, her karede en büyüğün −80 dB altı kırpılır. Çıktının τ anındaki kare, girdinin τ·T anına
  doğrusal ara değerle getirilmiş spektrumuyla karşılaştırılır; kare başına bantlar üzerinden RMS fark, sonra karelerin
  ortalaması. Hizalama yöntemi Roberts ve Paliwal'ın zaman germe nesnel ölçüsünde en iyi çıkan yoldur ("interpolation
  of the reference magnitude spectrum to the length of the test magnitude spectrum", [arXiv:2006.06153](https://arxiv.org/abs/2006.06153),
  JASA 2021). Düşük iyi.
- D2 renklenme: uzun süreli ortalama spektrum farkı, üçte bir oktav bantları 50 Hz – 12 kHz, en büyük |Δ| (dB).

**E. Stereo ve faz** (gerçek müzik; S5).

- E1 stereo görüntü hatası: kare başına (2048) dört bantta (< 250 Hz, 250 Hz – 2 kHz, 2 – 8 kHz, > 8 kHz) kanallar
  arası ilinti katsayısı `Re Σ L·R̄ / √(Σ|L|²·Σ|R|²)`; çıktı ile eşlenmiş girdi arasındaki mutlak farkın ortalaması
  (0 ideal).
- E2 yan/orta enerji oranının değişimi (dB, bütün parça; 0 ideal).
- E3 (S5) kanal sızıntısı: sağ kanaldaki 440 Hz enerjisinin sol kanaldakine oranı (dB; −∞ ideal), ve tersi 660 Hz.

**F. Başarım.** 60 sn stereo 44,1 kHz (gerçek müzik parçaları art arda), 1024 karelik bloklar, T = 0,96 ve 1,04,
5 tekrarın en iyisi, tek iş parçacığı, `-O3` (C++) / `--release` (Rust):

- F1 gerçek zaman katsayısı (işlem süresi / ses süresi).
- F2 en kötü blok süresi (ms) ve blok süresine oranı (23,2 ms).
- F3 en yüksek bellek (`getrusage` `ru_maxrss`, giriş ve çıkış tamponları çıkarılmış; MB).
- F4 API'nin bildirdiği başlangıç gecikmesi (ms) ve A'daki ölçülen kalan gecikmenin oranlar arasındaki yayılımı.

**Bilgi (karara girmez):** G1 ABX'e uygunluk: iki adayın aynı T'deki çıktıları arasında `abx.rs`'in kullandığı
normalleştirilmiş çapraz ilinti benzerliği (eşik `MIN_SIMILARITY` = 0,5); sahibinin ABX'inde iki germe çıktısı
karşılaştırılabilir mi, ölçülür.

Bulut makinesi paylaşımlıdır: F'nin mutlak değerleri sahibinin Ryzen 7 7435HS'inde yeniden ölçülür (DOGRULAMA).

## 5. Kabul kuralı (adayın elenmesi; birincil oranların hepsinde)

| Ölçü | Kural                                                             | Gerekçe                                                                                                           |
| ---- | ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| A    | oynama %95 ≤ 5 ms ve en büyük ≤ 10 ms; \|T_etkin/T − 1\| ≤ 2·10⁻⁴ | M2 vuruş farkı hedefi 10 ms; 2·10⁻⁴, 15 sn örtüşmede 3 ms kaymadır                                                |
| A/F4 | kalan gecikmenin oranlar arası yayılımı ≤ 1 ms                    | sabit gecikme telafi edilir, oranla değişen edilemez                                                              |
| B    | \|sapma\| ≤ 5 sent (S1 üç frekans, S2)                            | saf tonda ayırt etme eşiği ≈ 5–10 sent (HyperPhysics/Rossing; yaklaşık); varispeed %2'de 34 sent zaten kabul (K1) |
| C3   | parça medyanlarının ortalaması ≥ 0,75                             | vuruşun gücünün dörtte birinden fazlası kaybolmasın; olumsuz kontroller bunun altında kalmalı (geçerlilik)        |
| D2   | ≤ 2 dB                                                            | geniş bantta ≈ 1 dB seviye farkı duyulabilir; germe tınıyı boyamamalı                                             |
| E2   | \|Δ\| ≤ 1 dB                                                      | stereo genişliği belirgin değişmesin                                                                              |
| F1   | ≤ 0,10 (bulut)                                                    | sahibinin kabulü Ryzen'de ≤ 0,2 (`YOL-HARITASI-TASLAK.md` §3.9 (c)); bulutta 2 kat pay                            |

Bir ölçü §2'deki geçerlilik kuralını sağlamazsa o satır eleme için de kullanılmaz (bilgi olur).

## 6. Seçim kuralı

1. §5'i geçen adaylar D1'e göre sıralanır (birincil oranlar ve 11 parça üzerinden ortalama).
2. İlk iki aday arasındaki D1 farkı için eşli bootstrap (parçalar yeniden örneklenir, 10 000 kez, tohum 20261113):
   %95 güven aralığı 0'ı içermiyor **ve** göreli fark ≥ %3 ise birinci seçilir.
3. Değilse ikisi **eşdeğer** sayılır; sırayla C3 (yüksek iyi), E1 (düşük iyi) aynı kuralla (bootstrap, %3) bakılır;
   yine eşdeğerse tümleştirme maliyeti (F1, derleme, `unsafe`'in yeri) belirler. Lisans eleme ölçütü değildir
   (CLAUDE.md "lisans yüzünden kalite kısılmaz"); GPL-2.0-or-later, MIT ve MPL-2.0 programa girebilir.
4. Nesnel ölçüm **son karar değildir**: seçilen ve (geçtiyse) ikinci aday sahibinin kör dinlemesine (§7) gider; sahibi
   ayırt edip ikinciyi yeğlerse ikinci seçilir.
5. Hiçbir aday §5'i geçemezse ürüne bağlanmaz; SONUC.md hangi ölçünün neden düştüğünü yazar ve kendi uygulama (vuruş
   çapalı WSOLA / faz kilitli vokoder) sorusu sahibine gider.

Ön kayıt dışı her deneme (başka ayar, başka blok boyu) SONUC.md'de **"keşif"** diye ayrı yazılır ve karara girmez.

## 7. Sahibinin kör dinlemesi (bulutta yapılamaz; DOGRULAMA maddesi)

Bulutta kulak yok; nesnel ölçüler yalnızca adayları daraltır. Sahibinin bilgisayarında:

1. Yerel betik (`olcum/kor-dinleme.py`, sonraki adımda yazılır) sahibinin kendi 10 şarkısından 20 sn'lik parçaları
   T = 0,96 ve 1,04'te finalistlerle ve `vs` (varispeed) ile germe; dosya adları gizli ("cift-01-1.wav",
   "cift-01-2.wav"), anahtar ayrı dosyada.
2. **ABX (ayırt etme)**: Lyraska Kör test paneli (`abx.rs`; ses yükseklikleri eşitlenir, örnek düzeyinde hizalanır)
   ile finalist 1 ↔ finalist 2, 16 deneme. G1 benzerliği 0,5'in altındaysa ABX hizalayamaz; o zaman yalnızca 2. adım.
3. **Kör tercih**: her çiftte "1" ya da "2" (20 çift: 10 şarkı × 2 oran, sıra ve yer tohumlu rastgele); tek yönlü binom.
   15/20 ve üstü (p ≈ 0,021) "yeğleniyor", altı "fark yok" sayılır; fark yoksa §6'nın nesnel seçimi kalır.
4. Ayrıca `vs` ile en iyi germe (±%4'te) kör tercih: germe varispeed'den açıkça kötüyse (varispeed ≥ 15/20 yeğlenirse)
   yol haritasının öldürme maddesi işler (P6 §3.9: ürün ≤ %2 varispeed + > %2'de düz geçişle kalır).
5. Aynı oturumda F1 (gerçek zaman katsayısı) sahibinin işlemcisinde ölçülür.

Sonuç `docs/arastirma/p6-germe/kor-dinleme-sonuc.md`'ye; ses dosyaları depoya girmez.
