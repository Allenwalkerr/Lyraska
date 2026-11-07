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
