# Bilmediklerim, yanılabileceğim yerler ve çürütme turu (Aşama A)

Tarih: 7 Kasım 2026. Etiketler ve kimlikler [`iddialar.jsonl`](iddialar.jsonl)'dadır.

## 1. Bilmediklerim ve yanılabileceğim yerler

| Konu                                                                       | Neden bilmiyorum / nerede yanılabilirim                                                                                  | Etkisi                                                                       | Nasıl kapanır                                                          |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Ticari yazılımların iç yöntemi (Apple AutoMix, djay Automix AI, rekordbox) | Yöntem yayımlanmamış; yalnız kılavuz ve basın okudum. "Belgede bulamadım" = "yok" değil [KAYNAKLI · I-006, I-008, I-013] | Rakip tablosunda yanlış "yok"                                                | Gerekirse programlar denenip gözlenir                                  |
| Gerçek geçişlerin EQ sayıları                                              | NIME 2021 ve DAFx 2022'nin tam metnini açamadım [KAYNAKLI · I-052, I-053]                                                | Bas takası zamanlaması uygulayıcı kaynağına (e) dayanıyor [KAYNAKLI · I-054] | Tam metni yeniden dene ya da Raveform hizalamalarıyla kendimiz ölçeriz |
| Geçiş uzunluğunun ortalaması                                               | Kim 2020 yalnız histogram veriyor, Raveform vermiyor [KAYNAKLI · I-044, I-047]                                           | Varsayılan uzunluğu (16 mı 32 ölçü mü) kanıtla seçemiyorum                   | Raveform hizalamalarından hesaplanır (B1)                              |
| Set boyu enerji kurgusu                                                    | Hakemli ölçüm bulamadım; tek sayı gayriresmî [KAYNAKLI · I-063]                                                          | Faz 7'nin "ısınma → zirve → iniş" kuralı kanıtsız                            | B1'de set başına enerji ve BPM yörüngesi                               |
| Kitle okumanın yerini ne tutar                                             | Hiç ölçüm yok [ÇIKARIM · I-083]                                                                                          | Faz 7 kişiselleştirmesi tahmin                                               | Cihaz içi atla/kilitle deneyi                                          |
| 10 ms yeterli mi                                                           | Groove eşiği 19–24 ms ama aynı kick'ler için bilinmiyor [HİPOTEZ · I-088]                                                | Hedef gereğinden gevşek ya da sıkı olabilir                                  | ABX deneyi                                                             |
| Varispeed fark edilir mi                                                   | Ölçülmedi [HİPOTEZ · I-089]                                                                                              | Parça 2'nin tasarımı                                                         | ABX deneyi                                                             |
| Hip-hop, pop, Türk müziği                                                  | Bu türlerde geçiş ölçen veri bulamadım; kitaplar okunmadı [KAYNAKLI · I-062] [ÇIKARIM · I-084]                           | Sahibin kütüphanesinin EDM dışı kısmı                                        | Sahibin kendi parçalarında deneme; kaynak arama sürer                  |
| Kaynak okuma derinliği                                                     | Bazı makaleleri araç özetinden okudum (kaynaklar.json'da `okuma: ozet`)                                                  | O satırların güveni en çok "orta"                                            | Tam metin                                                              |
| Spotify Mix ve Apple'ın teknik ayrıntısı                                   | Basın anlatımı; Spotify'ın geçiş yöntemi belgesini bulamadım [KAYNAKLI · I-015, I-095]                                   | Rakip karşılaştırması                                                        | —                                                                      |

## 2. Çürütme turu (en güçlü 5 sonuç)

Her sonucu çürütmeye çalıştım; sonuç ve güncel güven aşağıda.

1. **"Otomatik geçişlerin ana darboğazı ızgara."** [ÇIKARIM · I-079]
   _Karşı kanıt:_ Bittner'in sayısı 2017 vuruş takipçilerinden; bugünkü modeller Raveform'da vuruş F1 0,991'e ulaşıyor
   [KAYNAKLI · I-047]; DJtransGAN'da deneyimli dinleyiciler ızgarayı değil eşleşmeyi ve cue'yu eleştirdi
   [KAYNAKLI · I-037]. _Ama:_ Lyraska'nın kendi kütüphanesinde ölçü güveni parçaların yarısında 0,5'in altında
   [KAYNAKLI · I-070]. _Sonuç:_ genel iddia **zayıfladı** (iyi modelle darboğaz seçime kayıyor); Lyraska için **çürütülemedi**.
2. **"Geçiş uzunlukları cümle (32 vuruş) katlarında."** [KAYNAKLI · I-044]
   _Karşı kanıt:_ veri 1001Tracklists'in EDM ağırlıklı mix'leri; hizalama tekno gibi türlerde kötü çalışıyor
   [KAYNAKLI · I-046]; Zehren'in kuralı 4 ölçülük dönem [KAYNAKLI · I-036]. _Sonuç:_ EDM için **çürütülemedi**, bütün
   türler için **genellenemez**: cümle hizası yalnız 4/4 ve yüksek ölçü güveninde denenmeli.
3. **"Ton sert süzgeç değil yumuşak puan olmalı."** [ÇIKARIM · I-080]
   _Karşı kanıt:_ Vande Veire sert süzgeç kullandı ve iyi sonuç aldı [KAYNAKLI · I-026]; ama onun dinleyicileri de
   bazı geçişlerde kötü harmoniden yakındı [KAYNAKLI · I-032]; Bittner'in çiftleri ≤ 5 BPM dans parçalarıydı, ton
   çatışmasının hiç işaretlenmemesi seçilmiş örneklemden olabilir [KAYNAKLI · I-019]. _Sonuç:_ **çürütülemedi**, güven
   orta; puanın ağırlığı Aşama D'de dinleyerek ayarlanmalı.
4. **"Seçim, geçiş efektinden büyük kaldıraç."** [HİPOTEZ · I-092]
   _Karşı kanıt:_ tek çalışma, 18 DnB hayranı [KAYNAKLI · I-030]; ritim benzerliği farkı anlamsız çıktı.
   DJtransGAN'da yöntemler arası fark da anlamsızdı, bu ancak dolaylı destek. _Sonuç:_ **hipotez olarak kalır.**
5. **"20 DJ için veri bol."** [ÇIKARIM · I-085]
   _Karşı kanıt:_ Raveform EDM ve MixesDB'deki mix'lerden; hip-hop, turntablism ya da Türkiye sahnesi için aynı yoğunlukta
   veri olmayabilir; tracklist'i belli olmayan mix'te hizalama yapılamaz [KAYNAKLI · I-048]. _Sonuç:_ EDM DJ'leri
   için **çürütülemedi**; tür çeşitliliği hedefi için **açık** (B0'da DJ başına sayılmalı).

## 3. Aşama B1: bilmediklerim ve yanılabileceğim yerler

| Konu                       | Neden bilmiyorum / nerede yanılabilirim                                                                   | Etkisi                                              | Nasıl kapanır                           |
| -------------------------- | --------------------------------------------------------------------------------------------------------- | --------------------------------------------------- | --------------------------------------- |
| Geçişin kesin başı ve sonu | Hizalama uçları birkaç vuruş belirsiz; ölçü başı payı şansa yakın [ÖLÇÜLDÜ · I-104]                       | Cümle yığılması küçük görünebilir [HİPOTEZ · I-118] | B2'de kazanç eğrisiyle uç kestirimi     |
| Örtüşmesiz %46             | O ≤ 0 çiftler kesme mi, yoksa hizalamanın geçişte parçayı kaybetmesi mi, ayıramıyorum [ÖLÇÜLDÜ · I-098]   | "Kesme payı" ölçülemedi                             | Sesli inceleme (B2)                     |
| Zaman damgası doğrulaması  | MixesDB damgasının neyi işaretlediği belirsiz [ÖLÇÜLDÜ · I-107]                                           | Dış doğrulama zayıf                                 | UnmixDB'de bilinen gerçekle sınama (B2) |
| İmzanın kaynağı            | Kayıt türü, dönem ve tracklist kalitesi karıştırıcı [HİPOTEZ · I-119]                                     | İmza büyüklüğü abartılmış olabilir                  | Karıştırıcılı model                     |
| DJ adının ayrıştırılması   | Başlıktan; ortak setler dışlandı, adaşlar ayrılmadı                                                       | Küçük etiket hatası                                 | Elle denetim                            |
| Tür kapsamı                | Raveform EDM ağırlıklı; B0'daki hip-hop, disko ve Türkiye isimleri yok denecek kadar az [ÖLÇÜLDÜ · I-121] | B1 sonuçları EDM'ye özgü                            | B2                                      |
| Ton, EQ, enerji            | Bu veride yok                                                                                             | Kitabın 3, 4, 5, 8 numaralı ölçümleri yapılmadı     | B2                                      |

## 4. Aşama B1 çürütme turu

1. **"DJ'lerin imzası var."** [ÖLÇÜLDÜ · I-108]
   _Karşı kanıt:_ imza biçim ve tempo düzeyinden gelebilir. _Sınama:_ yalnız kulüp kayıtlarında imza sürdü
   [ÖLÇÜLDÜ · I-110]; tempo düzeyi çıkarılınca da şansın 17 katı. Ama bazı DJ'lerde hız sapması ≈ 0, bu stüdyoda kurulmuş
   kayıt izlenimi veriyor [ÖLÇÜLDÜ · I-113]. _Sonuç:_ **çürütülemedi**; büyüklüğü karıştırıcılar denetlenince
   küçülebilir.
2. **"Cümle hizası evrensel, ayırt edici değil."** [ÇIKARIM · I-116]
   _Karşı kanıt:_ cümle payının ICC'si ≈ 0, ama bu ölçümün kendisi gürültülü olduğu için de olabilir; gürültülü ölçü
   her DJ'i aynı gösterir [ÖLÇÜLDÜ · I-104]. _Sonuç:_ **kısmen çürütüldü**. "Ayırt edici değil" bu veriyle
   söylenemez, yalnız "bu çözünürlükte ayrım görünmüyor" denebilir.
3. **"Örtüşme ortanca ~16 ölçü."** [ÖLÇÜLDÜ · I-098]
   _Karşı kanıt:_ uçların belirsizliği her iki yöne birkaç vuruş ekler; bu, 66 vuruşta en çok ±%10'luk bir hatadır;
   örtüşmesiz çiftler dışarıda. _Sonuç:_ **çürütülemedi** (harmanlı geçişler için).
4. **"%8 kuralı gerçek geçişlerin %94'ünü kapsar."** [ÇIKARIM · I-114]
   _Karşı kanıt:_ özgün tempo B = BPM_mix / r hesaplandı; r ve BPM_mix'in hatası (V2 ortanca %0,54) farkı birkaç onda
   bir oynatır, %8 eşiğinde bu küçük [ÖLÇÜLDÜ · I-106]. _Sonuç:_ **çürütülemedi** (EDM için).
