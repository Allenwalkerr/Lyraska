# B1 — Raveform sayılarıyla DJ geçişleri (ses indirmeden)

Tarih: 7 Kasım 2026. Veri: Raveform (CC BY 4.0), 4.911 mix; zip'in SHA-256'sı ve bütün sayılar
[`veri/b1-ozet.json`](veri/b1-ozet.json)'da. Betik:
`nice -n 19 python3 -I docs/dj/hesap/b1_raveform.py <raveform.zip> docs/dj/veri/b1-ozet.json` (yalnız numpy; tek
süreç ~2 dk). Ham veri depoya girmez.

## 0. Kısa sonuç

- Gerçek DJ'ler parçayı çoğunlukla intro ya da buildup'tan sokuyor, gideni drop sonunda, outroda ya da cooldown'da
  çıkarıyor. İki parça ortanca **16,5 ölçü (~30 sn)** birlikte çalıyor. [ÖLÇÜLDÜ · I-098, I-103]
- Art arda parçaların özgün tempo farkı %90 durumda **%6'dan** az. Lyraska'nın %8 güvenlik kuralı ve Faz 7'nin %6
  eşiği gerçek davranışla uyuşuyor. [ÖLÇÜLDÜ · I-101] [ÇIKARIM · I-114]
- **DJ'lerin ölçülebilir bir imzası var:** 71 DJ arasında doğru DJ'i bulma oranı %24, şans %1,4. Ama imzanın çoğu
  biçim ve tempo düzeyiyle karışık; yalnız geçiş tekniğiyle oran %10. Cümle hizası DJ'ler arasında ayırt edici değil.
  [ÖLÇÜLDÜ · I-108, I-109, I-111] [ÇIKARIM · I-116]

## 1. Yöntem ve denklemler

Raveform her parçanın mix'te duyulduğu ilk ve son vuruşu verir (mixin, mixout). Tracklist'te bitişik ve ikisi de
hizalanmış p (giden), n (gelen) çifti için [ÖLÇÜLDÜ · I-097]:

| Ölçü                 | Denklem                                                                     | Birim                  |
| -------------------- | --------------------------------------------------------------------------- | ---------------------- |
| Örtüşme              | O = mixout_beat(p) − mixin_beat(n)                                          | mix vuruşu (÷4 = ölçü) |
| Cümle katına uzaklık | d_T = min(O mod T, T − O mod T), T ∈ {8, 16, 32}                            | vuruş                  |
| Cümle yığılması      | R_T = \|ortalama e^{2πi·O/T}\|, z = n·R², p ≈ e^{−z} (Rayleigh)             | —                      |
| Hız değişimi         | r = matched_time_track / matched_time_mix; sapma = \|r − 1\|·100            | %                      |
| Özgün tempo farkı    | k = log2(B_n / B_p), fark = 100·(2^{\|k − round(k)\|} − 1), B = BPM_mix / r | %                      |
| Kullanım             | (mixout_time_track − mixin_time_track) / parça süresi                       | oran                   |

Belirsizlik: geçişler aynı mix içinde bağımsız olmadığından güven aralıkları mix'leri yeniden örnekleyen bootstrap
(1.000) ile verildi.

**Yöntem değişikliği (sapma S8).** İlk denemede Kim ve ark. 2020'nin "cue-in/cue-out" tanımını uyguladım. Raveform'un
mixin/mixout değerleriyle geçişlerin %31–42'si negatif çıktı. Tanı: hizası güçlü çiftlerde iki parçanın yolu üst üste
biniyor. Yani bu değerler parçanın duyulduğu ilk ve son an. Ölçü bu yüzden "örtüşme" olarak yeniden tanımlandı.

## 2. Yöntemin doğruluğu

| Denetim                                      | Sonuç                                                                  | Kaynak            |
| -------------------------------------------- | ---------------------------------------------------------------------- | ----------------- |
| V1 otomatik vuruş ↔ elle vuruş (1.423 parça) | F ortalama 0,959; eşleşen vuruş hatası ortanca 5,8 ms, %95'lik 20,2 ms | [ÖLÇÜLDÜ · I-105] |
| V2 hizalama hız oranı ↔ vuruş temposu oranı  | fark ortanca %0,54; %74'ü %1 içinde                                    | [ÖLÇÜLDÜ · I-106] |
| V3 hizalama girişi ↔ MixesDB zaman damgası   | ortanca −58 sn; %25'i 30 sn içinde: zayıf, anlamı belirsiz             | [ÖLÇÜLDÜ · I-107] |
| UnmixDB (bilinen gerçek)                     | Yapılmadı: hizalamayı sesten yeniden çalıştırmak gerekir (B2)          | —                 |

Sonuç: vuruş ve tempo ölçüleri güvenilir. Geçişin başı ve sonu ise birkaç vuruş belirsiz (ölçü başı payı şansa
yakın) [ÖLÇÜLDÜ · I-104]. Cümle sonuçları bu yüzden alt sınır sayılmalı [HİPOTEZ · I-118].

## 3. Bütün mix'lerde ölçümler (kitabın 1–8 ölçümünden bu veriyle yapılabilenler)

1. **Geçiş süresi ve konumu.**
   - Örtüşme ortanca 66 vuruş [ÖLÇÜLDÜ · I-098].
   - Cümle izi var ama zayıf: 32'ye göre kalan 0 ve 16'da yığılıyor [ÖLÇÜLDÜ · I-099]. Kim 2020 aynı yığılmayı
     histogramda görmüştü [KAYNAKLI · I-044].
   - Giriş bölümü intro/buildup, çıkış drop/outro/cooldown [ÖLÇÜLDÜ · I-103]; giriş bölüm sınırına şansın 5 katı yakın
     [ÖLÇÜLDÜ · I-104].
2. **Tempo.**
   - DJ hız değişimi %93,4'te %5'ten az [ÖLÇÜLDÜ · I-100]; Kim 2020'de %86,1 [KAYNAKLI · I-042].
   - Ardışık parçaların özgün tempo farkı ortanca %1,6 [ÖLÇÜLDÜ · I-101].
   - Set boyu BPM eğimi DJ'e göre değişiyor (bkz. §4).
3. **EQ/fader yörüngesi:** bu veriyle yapılamaz (ses gerekir) → B2.
4. **Harmonik hareket:** Raveform ton vermiyor → B2.
5. **Enerji yörüngesi:** ses gerekir → B2.
6. **Parça kullanımı:** gelen parçanın ortanca %69'u duyuluyor, parçaya %10'undan giriliyor [ÖLÇÜLDÜ · I-102].
   Üç parçanın aynı anda çaldığı anlar mixin/mixout tanımıyla ölçülemiyor.
7. **Çeşitlilik:** mix başına tekil sanatçı oranı DJ'den DJ'e değişiyor (ICC 0,34, `veri/b1-ozet.json`).
8. **Ses seviyesi ve spektral çakışma:** ses gerekir → B2.

## 4. "DJ'lerin ayırt edilebilir imzası var mı?"

| Sınama                                       | Doğruluk           | Şans  | Permütasyon sıfırı %95 | Kaynak            |
| -------------------------------------------- | ------------------ | ----- | ---------------------- | ----------------- |
| 10 zanaat özelliği, 71 DJ                    | %24,1 (%21,7–26,4) | %1,4  | %2,8                   | [ÖLÇÜLDÜ · I-108] |
| Yalnız 4 geçiş özelliği                      | %9,9               | %1,4  | %2,7                   | [ÖLÇÜLDÜ · I-109] |
| + ortalama BPM                               | %29,7              | %1,4  | %2,6                   | [ÖLÇÜLDÜ · I-109] |
| Yalnız kulüp kayıtları, 9 DJ: zanaat / geçiş | %43,8 / %27,0      | %11,1 | %18,1                  | [ÖLÇÜLDÜ · I-110] |

Yöntem: her DJ'den rastgele 8 mix, birini dışarıda bırakan en yakın merkez, 50 tekrar; aynı işlem etiketler
karıştırılarak 200 kez (permütasyon sıfırı). Özellik başına DJ-içi/DJ-arası ayrım (ICC) [ÖLÇÜLDÜ · I-111]:

- örtüşme, harman payı ve hız sapması yaklaşık 0,5;
- ortalama BPM 0,89 (tür etkisi);
- cümle payı ≈ 0.

DJ'ler arasındaki yayılım geniş: ortanca örtüşme 2,5–41 ölçü [ÖLÇÜLDÜ · I-112].

**Yorum.** İmza gerçek ve kulüp kayıtlarında da sürüyor. Ama bir kısmı kayıt türünden (bazı DJ'lerde hız sapması
≈ %0: stüdyoda kurulmuş program mix'i olabilir) ve tracklist kalitesinden gelebilir
[ÖLÇÜLDÜ · I-113] [HİPOTEZ · I-119]. Arketipler için uygun eksenler örtüşme uzunluğu, harman payı ve hız esnekliği;
cümle hizası herkesin uyduğu bir kural gibi [ÇIKARIM · I-116].

## 5. Lyraska'ya etkisi

- Varsayılan geçiş: ~16 ölçü örtüşme, 4/8 ölçülük ızgarada [ÇIKARIM · I-114].
- Cue seçiminde öncelik: gelen için intro → buildup, giden için drop sonu → outro → cooldown [ÇIKARIM · I-115].
- Ayarlanabilir "stil" kaydırıcıları: uzun ↔ kısa örtüşme, harmanlı ↔ kesmeli, sabit ↔ esnek tempo
  [ÇIKARIM · I-116].

## 6. B2'ye devir

B0 listesindeki DJ'lerin yalnız 6'sında Raveform'da 8+ mix var; B2 ses ve parça indirmesi gerektirir
[ÇIKARIM · I-117]. Önerilen sıra:

1. Raveform'daki B0 DJ'leri (Armin van Buuren, John Digweed, David Guetta, Sven Väth, Carl Cox, Laurent Garnier):
   hizalama hazır olduğu için yalnız mix sesi gerekir; EQ, ton ve enerji eklenir.
2. Ötekiler: MixesDB bağlantıları ve parçaların sesleri.

Bilinmeyenler ve çürütme turu: [`BILINMEYENLER.md`](BILINMEYENLER.md) §3–4.
