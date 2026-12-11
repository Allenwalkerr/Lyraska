# Füzyon denetimi: birden çok yöntemi birleştirmek niteliği artırır mı? (13 Kasım 2026)

Proje sahibinin sorusu (13 Kasım 2026), davul için LarsNet'ten iyi özellik alma isteğinden sonra: "Bunun gibi niteliğimizi
artırabilecek şeylerde aynı şekilde mühendisliğini kullanıp kalitemizi artır. Önceden bu tarz bir kalite artırabilir
miydik?" Bu belge o soruyu cevaplar: Lyraska'da birden çok yöntemin ölçüldüğü ya da bulunduğu ama tek birinin seçildiği
her yer, birleştirmenin (füzyon / ensemble: oylama, güvene göre seçme, olasılık toplama, sınıf başına en iyi, yığma)
yayımlanmış kazancı, depodaki ham verilerle yapılan ucuz ölçümler ve bir öncelik sırası.

Ürün kodu değişmedi. Ölçümlerin ön kaydı, betiği ve sonucu: [`fuzyon-olcum/`](fuzyon-olcum/) (ön kayıt `937f690`,
ölçümden önce push edildi).

## 1. Kısa cevap

- **Ölçülen üç alanda (ton, ritim, tını) önceden yazılı kurala göre kabul alan füzyon yok.** Tek seçilen yöntem ya
  öbürlerinden açık ara iyi ve onlarla aynı yerlerde yanılıyor (ton EDM'de, iki ritim modeli), ya da ikinci yöntem ek bilgi
  taşımıyor (tını: CLAP + PANNs = CLAP).
- **Tek güçlü sinyal: EDM dışı tonda.** GTZAN'da üç ton yönteminin parametresiz uzlaşısı Ton paketini (madmom) **+4,0
  puan** geçiyor (Holm sonrası anlamlı). Ama aynı birleşim EDM'de (GiantSteps, kuralın birincil seti) −0,7. Kural
  GiantSteps'i birincil yazdığı için bu kabul değil; sahibinin kütüphanesi EDM olmadığından yeni, EDM dışı bir sette ön
  kayıtla ölçülmeye değer (§5).
- **Geriye dönük cevap:** ölçülen kanıtla "evet, daha iyi olabilirdi" denebilecek tek yer **davul** (HTDemucs davul kökü ve
  ardından ADTOF zinciri, C2, her sınıfta kuralın seçtiğinden iyi; o iş ayrı oturumda sürüyor). Tonda "EDM dışında belki"
  (yeni ölçüm gerekir). Ritim ve tınıda kanıt "hayır". Kalan alanlarda (yapı, drop, söz hizalama, kaynak ayrıştırma) ikinci
  bir ölçülmüş yöntem olmadığı için kanıt yok; ne "evet" ne "hayır" denebilir.
- **Bugün üründe hiçbir şey değişmez.** Öneri (§5, sıra 1): Essentia bgate ürüne bağlanınca, madmom'un görmediği EDM dışı
  bir sette uzlaşı (F3) için yeni ön kayıt.

## 2. Envanter

"Hata ilintisi": iki yöntemin doğru/yanlışının Yule Q'su (1 = hep aynı yerde yanılıyorlar, 0 = bağımsız). Füzyon ancak
hatalar ilintisizse (Q küçükse) ve bileşenler birbirine yakın güçteyse işe yarar.

| Alan                          | Adaylar (ölçülen puan)                                                                                                                                                               | Seçilen (üründe)                                                                 | Hata ilintisi                                                   | Ek maliyet / dağıtım                                                                                         | Parça başına ham veri                               |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------- |
| **Ton**                       | GS / GTZAN MIREX: madmom A 73,1 / 69,7; Essentia bgate B 68,0 / 69,2; libKeyFinder C 67,4 / 61,0; `key.rs` D 46,5 / 50,8; edma, edmm (keşif)                                         | Ton paketi kuruluysa A (yerel, CC BY-NC-SA), değilse D (B'nin aktarımı bekliyor) | GS: A–B 0,93, A–C 0,90, B–C 0,90; GTZAN: A–B 0,78, A–C **0,47** | B ve C'nin saf Rust aktarımı (AGPL / GPL, programa girer); her biri ≈ 0,3–0,6 sn/şarkı (Python / C++ ölçümü) | **Var** (ton v2: tahmin, güven; A'nın 24 olasılığı) |
| **Vuruş / tempo / ölçü başı** | GTZAN vuruş F: DP (`beats.rs`) 0,750; Beat This small0 0,883 (ürün, Rust 0,883); final0 0,888                                                                                        | Model; yoksa DP (zincir: model önce)                                             | small0–final0 **0,99**; DP–model 0,84                           | final0 small0'dan ≈ 1,6 kat yavaş (Python ölçümü; MIT, programa girer)                                       | Var (F, tempo, ACC); **vuruş zamanları yok**        |
| Tempo oktavı                  | `tempo.rs` (kick/snare kanıtı) ve modelin vuruş aralığı                                                                                                                              | Model varken model                                                               | ACC1 DP–model 0,75                                              | yok (ikisi de hesaplanıyor)                                                                                  | Var (ACC1)                                          |
| Aksak ölçü                    | yalnız `meter.rs`; model düzenli ölçüyle eğitildi                                                                                                                                    | `meter.rs`, modelin vuruşunu yarıya indirmiyorsa (oran ≥ 0,6)                    | ölçülmedi                                                       | –                                                                                                            | Yok (CompMusic seti hiç ölçülmedi)                  |
| Bölüm / yapı                  | yalnız Foote yeniliği (`structure.rs`); SongFormer, All-In-One literatürde (L3)                                                                                                      | Foote                                                                            | –                                                               | SongFormer yerel paket (MuQ CC BY-NC)                                                                        | Yok (yapı standart sette hiç ölçülmedi)             |
| Drop                          | v1 (programda) ve v2 (yedek dal; sentetik ölçüm)                                                                                                                                     | v1 (karar B: ikisi programda, sahibinin işaretiyle seçim)                        | ölçülmedi                                                       | v2 hazır; birleşim ucuz                                                                                      | Yok (sahibinin işareti A15 bekliyor)                |
| **Davul**                     | MDB kick / snare / hi-hat F: HPSS 0,31 / 0,51 / 0,61; HTDemucs + LarsNet (B2) 0,90 / 0,67 / 0,70; ADTOF (C1) 0,85 / 0,71 / 0,85; HTDemucs + ADTOF (C2, bilgi) **0,92 / 0,77 / 0,86** | bağlı değil; kuralın hükmü B2 kick + C1 snare/hi-hat (sınıf başına en iyi)       | ölçülmedi                                                       | hepsi yerel paket; B2 ≈ 0,48 × gerçek zaman                                                                  | Var (parça × sınıf TP/sayım); vuruş zamanları yok   |
| **Tını / benzerlik**          | fault-filtered GTZAN k-NN: CLAP %86,6; EffNet %82,1; MERT %80,3; PANNs %77,9; v1 %48,6                                                                                               | CLAP (S3b; henüz bağlı değil)                                                    | ölçüldü: CLAP + PANNs harmanı = CLAP (+5 / −5)                  | PANNs +323 MB, +2,2 sn/30 sn                                                                                 | CLAP, PANNs vektörü var; EffNet, MERT yok           |
| Söz hizalama                  | yalnız Omnilingual CTC 300M (Apache-2.0); MMS hizalayıcı (CC BY-NC) ölçülmedi                                                                                                        | Omnilingual                                                                      | –                                                               | MMS yerel paket (boyut bu oturumda doğrulanmadı)                                                             | Yok (ikinci hizalayıcı yok)                         |
| Kaynak ayrıştırma             | yalnız HTDemucs MUSDB'de ölçüldü; SCNet, BS-RoFormer, harman planda                                                                                                                  | programda yok                                                                    | –                                                               | hepsi yerel paket; GPU kararı sahibinde                                                                      | HTDemucs SDR'si var, ikinci model yok               |
| Zaman germe (P6)              | Bungee, Signalsmith, Rubber Band R2/R3, `timestretch`                                                                                                                                | Bungee (öneri; sahibinin kör tercihi bekliyor)                                   | anlamsız                                                        | iki germeyi karıştırmak faz çakışması yapar                                                                  | Var, ama füzyon uygulanamaz                         |
| Ses yüksekliği                | yalnız EBU R128 (standart, belirlenimli)                                                                                                                                             | R128                                                                             | anlamsız                                                        | –                                                                                                            | –                                                   |

## 3. Literatür (birleştirmenin yayımlanmış kazancı)

Bu oturumda birincil kaynaktan okunabilenler ayrıca belirtildi; okunamayanlar açıkça yazıldı.

| Alan              | Kaynak                                                                                                                                                       | Ne diyor                                                                                                                                                                                     | Durum                                                             |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| Vuruş             | Holzapfel, Davies, Zapata, Oliveira, Gouyon 2012, "Selective sampling for beat tracking evaluation", IEEE TASLP 20(9)                                        | Bir takipçi "kurulu"nun karşılıklı uyuşması (MMA) gerçek başarıyla ilintili: uyuşmazlık zor parçayı gösterir (güven ölçüsü olarak füzyon).                                                   | Özet okundu                                                       |
| Vuruş             | Zapata, Davies, Gómez 2014, "Multi-feature beat tracking", IEEE/ACM TASLP 22(4)                                                                              | Tek takipçi, altı başlangıç özelliği; parça başına en çok uyuşan dizi seçilir; bütün ölçülerde başvuru sistemlerinden yüksek ortalama (bir kısmı anlamlı), ama **kâhinin belirgin altında**. | Tam metnin yazı kısmı okundu; tablo sayıları PDF'ten çıkarılamadı |
| Vuruş             | Böck, Krebs, Widmer 2014, "A multi-model approach to beat tracking considering heterogeneous music styles", ISMIR                                            | Türe özel ağlar arasından seçim; Ballroom'da DBN'li çok modelli 0,910 ↔ tek model 0,887 (F).                                                                                                 | Poster / özet; tam metin okunmadı                                 |
| Ton               | ISMIR 2021, archives 2021/000004 (yazar arama özetinden: Baumann; doğrulanmadı)                                                                              | Aynı ağın birkaç örneğinin olasılıkları ortalanarak harman (ayrı algoritmaların oylaması değil).                                                                                             | Arama özeti; tam metin okunmadı                                   |
| Ton               | Faraldo ve ark. 2017, "A multi-profile method for key estimation in EDM" (AES)                                                                               | bgate'in kaynağı (birden çok profil).                                                                                                                                                        | Depo sayfası erişime kapalıydı (CSUC "Access Denied"); okunamadı  |
| Ton               | **Ayrı ton algoritmalarının oylamasıyla kazanç bildiren birincil kaynak bulunamadı** (görevde anılan Pauwels / Korzeniowski / Faraldo için de doğrulanamadı) |                                                                                                                                                                                              | Bulunamadı                                                        |
| Yapı              | Grill, Schlüter 2015, "Music boundary detection using neural networks on combined features and two-level annotations", ISMIR                                 | Mel spektrogramına öz-benzerlik gecikme matrisleri eklemek (özellik füzyonu) yalnız spektrogramdan iyi.                                                                                      | İkincil kaynak (arXiv 2008.07527) ve özet; sayılar okunmadı       |
| Kaynak ayrıştırma | Uhlich ve ark. 2017, ICASSP, "… data augmentation and network blending"                                                                                      | İleri beslemeli ağ + BLSTM çıktısının doğrusal harmanı + çok kanallı Wiener: DSD100'de o güne kadarki en iyi sonuç; artırma ≈ +0,2 dB.                                                       | Özet ve slayt; SDR tablosu okunmadı                               |
| Davul (ADT)       | Wu ve ark. 2018, "A review of automatic drum transcription", IEEE/ACM TASLP 26(9)                                                                            | NMF ve RNN yöntemlerinin karşılaştırması; füzyonla ilgili bir sonuç aramada çıkmadı.                                                                                                         | Füzyon kazancı doğrulanamadı                                      |

Okuma: literatürde füzyonun kazancı **seçim / uzlaşı** (vuruş) ve **harman** (ayrıştırma) için iyi belgelenmiş; ton
için ayrı algoritmaların oylamasının kazancını bildiren bir birincil kaynak bulunamadı. Bu oturumun ölçümü de aynı yönde:
tonda kazanç alana bağlı.

## 4. Ölçülen füzyon sonuçları (özet; ayrıntı [`fuzyon-olcum/SONUC.md`](fuzyon-olcum/SONUC.md))

| Alan  | En iyi birleşim                               | Taban    | Birincil set farkı     | İkincil set farkı                            | Hüküm                   |
| ----- | --------------------------------------------- | -------- | ---------------------- | -------------------------------------------- | ----------------------- |
| Ton   | F3 uzlaşı (A, B, C; parametresiz)             | A madmom | GS −0,73 (−2,33…+0,94) | GTZAN **+4,04** (+1,95…+6,15), Holm p 0,0003 | red (kural), sinyal var |
| Ton   | F4 madmom'un en az beklenen kaybı (tek model) | A        | GS +0,30               | GTZAN +0,82                                  | red (eşik altı)         |
| Ton   | G3–G5 (paketsiz yol: B, C, D)                 | B bgate  | GS +0,02…+0,48         | GTZAN −0,72…−1,06                            | red                     |
| Ritim | T1 tempo ortancası (DP, ürün, final0)         | ürün     | ACC1 +1,1 (p 0,071)    | –                                            | bilgi; değmez           |
| Tını  | H1 CLAP + PANNs birleştirme                   | CLAP     | ±0 (+5 / −5)           | –                                            | bilgi; kazanç yok       |

## 5. Öncelik sırası (öneri)

| Sıra | Alan                        | Beklenen kazanç (kaynak)                                                                                    | Maliyet                                                                                  | Risk                                                                            | Öneri                                                                          |
| ---- | --------------------------- | ----------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| –    | **Davul**                   | C2 zinciri kuralın seçtiğinden her sınıfta iyi (ölçülen: kick 0,92, snare 0,77, hi-hat 0,86)                | ayrı oturum                                                                              | –                                                                               | **sürüyor** (`-davul-fuzyon`)                                                  |
| 1    | Ton, EDM dışı               | GTZAN'da +4,0 (ölçülen, F3); EDM'de −0,7                                                                    | B'nin Rust aktarımı (zaten planda) + C'nin aktarımı (küçük) + EDM dışı etiketli yeni set | Yeni sette de tutmayabilir; madmom GTZAN'ı görmedi, Billboard'u gördü (aşağıda) | **sonra ölç:** B aktarılınca, yeni ön kayıtla (F3, F1, F4 ve "türe göre" kapı) |
| 2    | Kaynak ayrıştırma harmanı   | Uhlich 2017 (harman en iyi sonuç); SDR artışı burada ölçülmedi                                              | ölçüm zaten planda (MUSDB18-HQ)                                                          | düşük                                                                           | **hemen ölç** (planlı karşılaştırmaya harmanı ekle, ön kayıtla)                |
| 3    | Drop v1 + v2                | ölçülmedi; iki yöntem zaten var, "ikisi de diyorsa" güveni ucuz                                             | yok denecek kadar az                                                                     | sahibinin işareti yok                                                           | **sonra** (A15 işaretleri gelince, v1 / v2 / birleşim aynı ön kayıtla)         |
| 4    | Yapı                        | Grill–Schlüter 2015 (özellik füzyonu iyi); burada ölçülmedi                                                 | önce tek yöntemin standart sette ölçümü                                                  | orta                                                                            | **sonra** (yapı karnesi önce)                                                  |
| 5    | Söz hizalama                | literatür doğrulanmadı; iki hizalayıcının uyuşması "tahmini" satır kararına güven verebilir                 | MMS yerel paket + ölçüm                                                                  | orta                                                                            | **sonra** (söz karnesiyle birlikte)                                            |
| 6    | Ritim                       | ölçülen: iki modelin hataları aynı (Q 0,99), DP–model tavanı +0,021 F; tempo ortancası +1,1 ACC1 (anlamsız) | final0 ya da vuruş zamanlarını saklayan yeni ölçüm                                       | –                                                                               | **gerek yok** (şimdilik)                                                       |
| 7    | Tını                        | ölçülen: kazanç yok                                                                                         | –                                                                                        | –                                                                               | **gerek yok** (sızıntısız ölçümde gerekirse yeniden)                           |
| 8    | Ses yüksekliği, zaman germe | anlamsız (standart hesap / tek sinyal yolu)                                                                 | –                                                                                        | –                                                                               | **gerek yok**                                                                  |

### Sıra 1'in ayrıntısı: EDM dışı tonda yeni ön kayıt

- **Sonuç (11 Aralık 2026,** [`fuzyon-olcum/SONUC-TON-2.md`](fuzyon-olcum/SONUC-TON-2.md)**):** FMAK'ın EDM dışı 3 561
  parçasında uzlaşı (F3) madmom'u **+1,51** geçti (+0,69…+2,34). F1/F3 GiantSteps şartıyla red; **K3 "türe göre kapı"
  kabul**, ama yalnızca EDM dışı yarısı kanıtlandı: EDM'yi tanıma ayrıca ölçülmeli.
- **EDM'yi tanıma (11 Aralık,** [`fuzyon-olcum/SONUC-EDM-KAPI.md`](fuzyon-olcum/SONUC-EDM-KAPI.md)**):** dosyanın tür
  etiketiyle kapı kabul; sesten tempo kuralı ayırmıyor. Öneri: etiket yoksa madmom.
- **Bugün üründe hiçbir şey değişmez.** Ön koşul: Essentia bgate'in (B) Rust aktarımı ürüne bağlanır (ton v2'nin önerisi,
  zaten sırada). Uzlaşı C'yi de (libKeyFinder) istediği için **C'nin de ayrıca saf Rust aktarımı** gerekir (GPL-3.0,
  programa girer; algoritma küçük).
- **GTZAN sinyalinin sağlamlığı** (ön kayıt dışı, bağımsız incelemeden sonra hesaplandı; `fuzyon_olc.py saglamlik`,
  [`fuzyon-olcum/sonuclar/ton-saglamlik.txt`](fuzyon-olcum/sonuclar/ton-saglamlik.txt)): F3 − A, bütün GTZAN +4,04;
  tekrar ve bozuk parçalar çıkınca (fault-filtered bölmedeki 769 parça) **+3,94** (+1,74…+6,16, p 1,5·10⁻⁴); blues
  çıkınca **+3,03** (+0,80…+5,30, p 0,002); ikisi birden +2,82 (+0,48…+5,16). Türe göre değişken: blues +11,6, disco +9,1,
  metal +6,6, rock +4,9, caz +5,7, reggae +3,6, pop +1,4, **country −3,5, hiphop −4,0** (tür başına 79–99 parça; çoğu
  tek başına anlamsız). Kazanç birkaç türden geliyor ama tek bir türe bağlı değil.
- **madmom'un eğitim verisi** (Korzeniowski–Widmer 2018, arXiv 1808.05340 §3, bu oturumda PDF'ten okundu): GiantSteps MTG
  (%80 eğitim / %20 doğrulama), yazarların topladığı 1504 klasik parça (%81 eğitim) ve McGill Billboard (%62,5 eğitim);
  test GiantSteps Key. **GTZAN makalede hiç geçmiyor** → GTZAN'daki sonuçta madmom için eğitim sızıntısı yok. Isophonics
  ve KeyFinder seti de makalede geçmiyor (madmom için görülmemiş). Yeni sette **Billboard kullanılmaz**. KeyFinder setinde
  libKeyFinder'ın ayarlanmış olması olası (C için sızıntı; doğrulanmadı).
- **Önerilen kural:** birincil set EDM dışı ve madmom'un görmediği bir set (aday: Isophonics; KeyFinder seti C sızıntısı
  denetlenince); kabul = birincil sette F3 − A ≥ +1,0 **ve** GiantSteps'te gerilemez: eşli %95 GA'nın alt sınırı > −1,0
  (bugün −2,33, yani bugünkü sonuç bu şartı tutmuyor; bu yüzden ek aday gerekli). **Ek aday "türe göre kapı":** EDM'de
  (ör. tür etiketi ya da tını vektöründen EDM olasılığı) A, başka yerde F3; kapının ayarı birincil sette yapılmaz.
  F1 ve F4 de aday kalır.

## 6. Geriye dönük hüküm: "Önceden bu tarz bir kalite artırabilir miydik?"

- **Davul: büyük olasılıkla evet** (ölçülen kanıt). Davul karnesinde HTDemucs + ADTOF zinciri (C2) yalnızca "bilgi"
  adayıydı, ama iki sette ve sızıntısız alt kümede her sınıfta en iyisi. Birleşim birincil aileye en baştan konsaydı
  kuralın hükmü o olabilirdi. Şimdi ayrı oturumda ölçülüyor.
- **Ton: EDM'de hayır, EDM dışında belki** (ölçülen kanıt). Ton v2'de madmom'u seçmek EDM'de doğruydu; birleşim orada
  kazanç vermezdi. GTZAN'daki +4,0 ise o gün ölçülmemişti (ton v2 "A + B birleşimi ölçülmedi" diye yazmıştı); yeni bir
  setle doğrulanırsa sahibinin kütüphanesinde kazanç olabilirdi.
- **Ritim: hayır** (ölçülen kanıt). Beat This small0'ı seçmek doğruydu; final0 ya da DP ile birleşim tavanı küçük.
- **Tını: hayır** (ölçülen kanıt, bilgi düzeyinde). CLAP'i tek başına seçmek doğruydu.
- **Yapı, drop, aksak, söz, kaynak ayrıştırma: kanıt yok.** Bu alanlarda ikinci bir yöntem hiç ölçülmedi; birleşimin
  işe yarayıp yaramayacağı bilinmiyor.
- **Ders:** yöntem seçilirken birleşim aday listesine baştan girmedi (ton v2 ve davul karnesinde "ölçülmedi" ya da
  "bilgi"). Bundan sonra her karnede birleşim de ön kayıtlı aday sayılır (BILGI-BIRIKIMI §2).

## 7. Kabul çıkarsa ürüne bağlama planı (yapılmadı; ayrı PR)

Bu denetimde kabul çıkmadı. Aşağıdaki plan, EDM dışı yeni ön kayıtta tonda birleşim (F3 ya da benzeri) kabul alırsa
uygulanacak yoldur:

1. **Ön koşul:** B'nin (Essentia `KeyExtractor` + bgate) ve C'nin (libKeyFinder) saf Rust aktarımı, her biri sonuç
   dosyalarındaki tonlarla ≥ %99 aynı (ton v2 SONUC "Rust yolu"). İkisi de programın içine girer (AGPL-3.0 / GPL-3.0).
2. **Önbellek:** yalnızca ton parçasının sürümü artar (`cache::VERSIONS`); ton sürümü bugün olduğu gibi Ton paketinin
   kurulu olup olmamasına göre ayrılır. Kroma çözme geçişinde toplanıyor; HPCP ve KeyFinder'ın spektrumu da aynı geçişte
   hesaplanırsa ton değişince şarkı yeniden çözülür: o PR bunu ölçüp yazar.
3. **Durumlar:** Ton paketi kurulu → F3 (A, B, C uzlaşısı); kurulu değil → B tek başına (aile 2'de birleşim kazanç vermedi).
   Ton paketinin kaldırılması / kurulması ton sürümünü değiştirir; kütüphanede yalnız ton yeniden hesaplanır.
4. **Güven:** seçicinin ton güveni bugün tek yöntemden (`is_confident`, 0,35). Birleşimde güven ya kazanan tona oy veren
   yöntemlerin sayısı ya da A'nın olasılığı olur; hangisi, kalibrasyon ölçümüyle (ton karnesinin kuralı) seçilir.
5. **Hız:** B + C ek olarak ≈ 0,3 + 0,6 sn/şarkı (Python / C++ ölçümü; Rust'ta ayrıca ölçülür); arka plan analizinde
   kabul edilebilir mi, sahibinin Ryzen'inde ölçülür.
6. **Test:** üç yöntemin tonu verildiğinde uzlaşının saf fonksiyonu birim testiyle (24 × 24 MIREX tablosu, eşitlik
   kuralı); ürün yolunun GS ve GTZAN'da `fuzyon_olc.py`'nin F3 sonuçlarıyla ≥ %99,5 aynı tonu verdiği gösterilir.
