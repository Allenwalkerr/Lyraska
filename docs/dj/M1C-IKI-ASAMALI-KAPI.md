# M1c: iki aşamalı kapı, "DJ'e hazır" bayrağı ve sesle ön denetim gerçek şarkı çiftlerinde (6 Aralık 2026)

Bu not **ölçümden önce** yazıldı (ön kayıt). Sonuçlar sonda, olduğu gibi. Ölçüm F5'in 2. parçasını
([`F5-ON-DENETIM.md`](F5-ON-DENETIM.md) §3) ve M1b'nin açık kararını
([`ritim-olcum/README.md`](../arastirma/ritim-olcum/README.md), "M1b ikinci adım") birlikte yapar.

## 1. Neden birlikte

M1b ızgaranın güvenini **şarkı başına** ölçtü: bugünkü bayrak az yanlış "hazır" der (kesinlik 0,93), ama iyi
ızgaraların %61'ini kaçırır. Gevşetince kesinlik 0,92'nin altına iner. Kütüphanenin büyük kısmı bu yüzden hizalı
geçişe giremiyor. Ama iki soru açık kaldı:

1. **Birim yanlış.** Hizalı geçişi bozan şey şarkının bütün ızgarası değil, **örtüşmedeki iki ızgaranın farkıdır**:
   gidenin son 8 ölçüsü ile gelenin ilk 8 ölçüsü. Şarkı başına "vuruş F ≥ 0,9" bunun vekilidir (±70 ms pencere).
   Doğru etiket, çiftin örtüşmesinde iki şarkının gerçek vuruşlarının çalma saatindeki farkıdır.
2. **Tek kapı yanlış.** F5'ten beri ikinci bir kapı var: plan çalmadan önce sesle denetlenir. Kapı ardışık olunca
   bayrağın tek başına 0,93 kesinlik taşıması gerekmez. Bayrak geniş bir ön süzgeç olur, sesle denetim kesin kapı.
   Bayrak gevşer, kütüphanenin daha büyük kısmı hizalı geçişe girer. Ancak ses denetimi gerçekten yakalıyorsa.
   Bu ölçülmeden bayrak gevşetilmez.

## 2. Veri

- **Seçim seti: GTZAN** (998 parça, 10 tür, 30 sn; M1/M1b'deki dosyalar ve işaretler: `ritim-olcum/README.md`
  "Yeniden üretme"). Ritim modeli GTZAN'ı eğitimde görmedi.
- **Doğrulama seti: Ballroom** (698 parça, 8 dans türü, 30 sn; Krebs ve ark. işaretleri). Bağımsız, ama ritim modeli
  bu seti eğitimde gördü: ızgaralar burada iyimser. Ses denetimi hiçbir veriyle eğitilmedi; onun için tam bağımsız.
- Ses dosyaları ve model depoya girmez. Analiz ürünün yolu: ritim modeliyle (`LYRASKA_RITIM_MODELI`).

## 3. Çiftler ve geometri

- Izgarası olan (`bpm_exact > 0`) her A şarkısı için, aynı setten tempo oranı `|bpm_A / bpm_B − 1| ≤ 0,02` olan
  (planlayıcının varispeed sınırı) B ≠ A adaylarından en çok 3 tanesi tohumlu rastgele seçilir (tohum 20261206).
  Sıralı çift (A giden, B gelen). Set içi çiftler.
- Örtüşme `N = 32` vuruş (8 ölçü). Sığmazsa 16; o da sığmazsa çift atılır (sayısı raporlanır).
- A: son ızgara bölümünde, şarkı sonundan 0,3 sn önce biten son ızgara vuruşundan `N` vuruş geri: `t_a`.
- B: ilk ızgara bölümünde, 0,5 sn'den sonraki ilk ızgara vuruşu: `t_b`.
- Hız `s = p_B / p_A` (`p` ızgara periyodu), örtüşme `L = N · p_A`, vuruş süresi `T = p_A`. Motorun eşlemesiyle aynı:
  çalma anı `t`'de B'nin şarkı zamanı `t_b + s·t`.

## 4. Gerçek (işaretlerden)

A'nın ızgara vuruşu `k` için `e_A,k` = ızgara vuruşu − en yakın işaretli vuruş (±70 ms içinde; yoksa eşleşmedi);
B için aynısı `e_B,k`. Çalma saatinde gelenin gidene göre gecikmesi (artı: gelen geç):

    Δ_k = e_A,k − e_B,k / s

- **Izgara yanlış:** iki şarkıdan birinde örtüşmedeki ızgara vuruşlarının %80'inden azı eşleşiyor, ya da ızgara
  temposu işaretlerin temposundan (işaretli aralıkların ortancası) %4'ten fazla farklı (oktav hatası).
- `Δ_çift` = `Δ_k`'ların ortancası. Kayma = son 8 `Δ_k`'nın ortancası − ilk 8'inin ortancası.
- **İyi çift:** ızgara doğru, `|Δ_çift| ≤ 10 ms` ve `|kayma| ≤ 10 ms` (M2'nin hedefi).
- **Kötü çift:** ızgara yanlış, ya da `|Δ_çift| > 20 ms`, ya da `|kayma| > 20 ms` (groove eşiği 19–24 ms, I-088).
- **Gri:** arası. İşaretlerin kendi oynaklığı (elle; ~10 ms) bu bandı belirsiz kılar. Ana sayımdan çıkarılır;
  temkinli sayımda kötü sayılır. İkisi de raporlanır.

## 5. Ses denetimi (F5)

- Her şarkının kick zarfı bir kez bütün sesten çıkarılır (`precheck::kick_envelope`). Çift `check_envelopes` ile
  §3'ün planıyla denetlenir. Kod donmuştur (`precheck.rs`, #352). Eşikler değişmez.
- **Yapay kaydırma:** aynı çift, gelen `δ = +20` ve `−20` ms kaydırılarak yeniden denetlenir (`t_b' = t_b − δ·s`).
  İşaretlerden bağımsız. Ses denetiminin kendi tutarlılığını sınar.
- **F5 kabulü** (F5 §3'ü bu ölçümle somutlaştırır). Ayrı ayrı GTZAN'ın dans türlerinde (disco, hiphop, pop,
  reggae) ve Ballroom'da, dördü de tutmalı:
  - (F-a) İyi çiftlerde "kaldı" oranı ≤ %5.
  - (F-b) δ = 0'da "geçti" diyen çiftlerde, δ = ±20 ms'de "kaldı" oranı ≥ %90 (iki yön birlikte sayılır).
  - (F-c) Kötü çiftlerde "geçti" oranı ≤ %10. Ürünün kuralında "ölçülemedi" planı bırakmaz (§4 F5). Bu yüzden
    "ölçülemedi" oranı ayrıca raporlanır.
  - (F-d) İyi çiftlerde "ölçülemedi" oranı ≤ %25. Ölçemeyen denetim kapı olamaz.
- Yalnızca raporlanır: "geçti" ve "kaldı" çiftlerinde ölçülen gecikme ile `Δ_çift` arasındaki fark (ortanca, %90).

## 6. Kapı (M1b'nin kararı)

Çift kapıdan geçer = iki şarkı da şarkı kuralını sağlar **ve** (ses denetimiyle birlikte) hüküm "kaldı" değildir.
Ürünün kuralı: "ölçülemedi" planı bırakmaz. Şarkı kuralları önceden sabit, bu veriden ayarlanmaz:

| Kural | Şarkı koşulu                                                                                    |
| ----- | ----------------------------------------------------------------------------------------------- |
| K0    | bugünkü bayrak (8/20/40 ms, ölçü ≥ 0,5, sabit koşullar)                                         |
| K1    | M1b aile (i)'nin bütün sette seçtiği: ortanca ≤ 10 ms, ölçü ≥ 0,5, sabit koşullar               |
| K2    | 12/30/60 ms, ölçü ≥ 0,5, sabit koşullar                                                         |
| K3    | yalnızca sabit koşullar (ızgara var, sabit tempo, aksak değil, tek bölüm, kapsam ≥ 32 ve ≥ %80) |

Her kural iki biçimde ölçülür: tek başına ve ses denetimiyle. Ölçülenler:

- **Kapsam:** kapıdan geçen çift / bütün çiftler.
- **Kesinlik:** iyi / (iyi + kötü), kapıdan geçenlerde. Temkinli kesinlik: gri kötü sayılır.
- **GA:** 2000 bootstrap (A şarkıları yeniden örneklenir, çiftleriyle; tohum 20261206), %95.

**Karar kuralı (önceden):**

1. Ses denetimi §5'in dört koşulunu iki sette de tutarsa ses denetimli biçimler adaydır. Tutmazsa yalnızca tek başına
   biçimler adaydır ve ses denetimi ürüne bağlanmaz.
2. GTZAN'da kesinliği ≥ 0,95 olan adaylardan kapsamı en büyük olan seçilir. Kapsam farkı 0,02'den küçükse daha sıkı
   olan seçilir (K0 en sıkı, K3 en gevşek).
3. **Doğrulama:** seçilen aday Ballroom'da kesinlik ≥ 0,95 ve GA alt ucu ≥ 0,90 vermeli. Kapsamı da K0'ın tek
   başına kapsamından büyük olmalı. Tutarsa ürüne girer: bayrağın eşikleri değişir (ritim sürümü artar), ses
   denetimi seçildiyse F5'in 3. parçası bağlanır. Tutmazsa K0 kalır ve sonuç olduğu gibi yazılır.

0,95 neden: bugün şarkı başına kesinlik 0,93. Çiftte iki şarkı da doğru olmalı; bağımsız sayılırsa bugünkü kapının
çift kesinliği ~0,86 olur. 0,95 bugünkünden sıkı bir çift hedefidir.

## 7. Sınırlar (önceden bilinen)

- 30 sn parçalar: uzun şarkıdaki ızgara kayması ve giriş/çıkış bölümleri (çoğu zaman kick'siz) görülmez. Gerçek
  geçişte A'nın sonu ve B'nin başı daha seyrek ritimlidir. "Ölçülemedi" oranı ürünlerde daha yüksek olabilir.
- İşaretler elle yapıldı: `Δ` ~10 ms oynak. Gri bant bunun için.
- Set içi çiftler: türler karışmaz (GTZAN'da hiphop–hiphop gibi). Ürünün kütüphanesi karışıktır.
- Ballroom'da model iyimser (eğitimde gördü).

## 8. Sonuçlar (6 Aralık 2026)

**Yeniden üretme:** dal `claude/zen-shannon-tcg0hq-m1c`, `cargo run --release --example kapi_olcum` (önce `sarkilar`, sonra
`ciftler`; ritim modeli SHA-256 denetimli), sonra
`python3 -I docs/arastirma/kapi-olcum/kapi_rapor.py <gtzan> <ballroom>`. Ham çiftler:
[`gtzan-ciftler-2026-12-06.jsonl`](../arastirma/kapi-olcum/gtzan-ciftler-2026-12-06.jsonl),
[`ballroom-ciftler-2026-12-06.jsonl`](../arastirma/kapi-olcum/ballroom-ciftler-2026-12-06.jsonl). Bayrak GTZAN'da
997 şarkının 997'sinde M1b'deki koşuyla aynı (305 hazır); Ballroom'da 266/698 hazır. Çiftler: GTZAN 2 744 (27'si
sığmadı), Ballroom 2 041. GTZAN'da `jazz_00054` açılmıyor, `classical_00080`'in haritası yok, `reggae_00086` işaretsiz.

### 8.1 Ses denetimi (F5): kabul edilmedi

| Set         | Çift | İyi / kötü / gri | F-a iyi→kaldı (≤ %5) | F-b ±20 ms→kaldı (≥ %90) | F-c kötü→geçti (≤ %10) | F-d iyi→ölçülemedi (≤ %25) |
| ----------- | ---- | ---------------- | -------------------- | ------------------------ | ---------------------- | -------------------------- |
| GTZAN dans  | 581  | 171 / 252 / 158  | **%38,6**            | %95,2                    | %9,1                   | **%36,3**                  |
| GTZAN hepsi | 2744 | 386 / 1942 / 416 | **%35,8**            | %96,0                    | %2,5                   | **%49,0**                  |
| Ballroom    | 2041 | 495 / 1098 / 448 | **%45,1**            | %92,8                    | %2,6                   | **%38,4**                  |

Ölçülen gecikme ile işaretlerden gelen `Δ` arasındaki fark: ortanca ~12 ms, %90'ı 170–240 ms. Ölçülebilir
pencerelerin %26–28'inde ölçülen gecikme 100 ms'yi aşıyor, çoğu `±T/2` sınırında (yarım vuruş).

**Okuma.** Denetim yapay kaydırmayı yakalıyor (F-b) ve kötü çiftlerin azını geçiriyor (F-c). Ama doğru hizalı çiftlerin
üçte birinden fazlasında "kaldı" diyor ve yarısına yakınında ölçemiyor. Ürüne girse iyi geçişlerin büyük kısmını
gereksiz yere düz geçişe düşürürdü. Olası neden (ölçülmedi, sonraki işin hipotezi): 100–400 Hz bandı gerçek müzikte
trampetin gövdesini de içeriyor ve iki şarkının vurmalı deseni farklı (birinde kick 1–3'te, ötekinde vurgu 2–4'te).
`±T/2` içinde ilinti, desen farkını yarım vuruş kayması sanıyor. §5.1'deki uyarı (bant benim sentetik kick'ime
göre seçildi) gerçek çıktı. **Karar (önceden yazılan kurala göre): ses denetimi ürüne bağlanmaz.**

### 8.2 Kapı (M1b): bugünkü bayrak kalır, ama çift kesinliği hedefin altında

| Set      | Kural | Kapsam | Kesinlik [%95 GA]       | Temkinli |
| -------- | ----- | ------ | ----------------------- | -------- |
| GTZAN    | K0    | 0,126  | **0,770** [0,705–0,830] | 0,545    |
| GTZAN    | K1    | 0,281  | 0,543 [0,487–0,593]     | 0,369    |
| GTZAN    | K2    | 0,272  | 0,526 [0,474–0,577]     | 0,361    |
| GTZAN    | K3    | 0,915  | 0,181 [0,161–0,202]     | 0,152    |
| Ballroom | K0    | 0,210  | **0,870** [0,825–0,909] | 0,624    |
| Ballroom | K1    | 0,459  | 0,664 [0,620–0,703]     | 0,451    |
| Ballroom | K2    | 0,382  | 0,706 [0,660–0,752]     | 0,474    |
| Ballroom | K3    | 1,000  | 0,311 [0,279–0,342]     | 0,243    |

(Ses denetimli biçimler de raporda var; kabul edilmediği için aday değiller.)

**Karar: GTZAN'da kesinliği ≥ 0,95 olan aday yok; K0 kalır, ürün eşiği değişmez.** Bayrağı gevşetmek (K1, K2)
çift kesinliğini belirgin düşürüyor: şarkı başına ölçülen M1b'deki küçük düşüş (0,93 → 0,91), çiftte iki şarkı
birlikte istendiği için büyüyor.

**Asıl bulgu: bugünkü bayrağın kendisi de çiftte 0,95'e ulaşmıyor** (GTZAN 0,77, Ballroom 0,87). Kötü K0 çiftlerinin
nedeni (GTZAN 345 / Ballroom 428 çift):

| Neden                             | GTZAN                           | Ballroom |
| --------------------------------- | ------------------------------- | -------- |
| iyi                               | 188                             | 267      |
| gri (10–20 ms)                    | 101                             | 121      |
| ızgara yanlış                     | 33 (23'ü tempo oktavı ≠ işaret) | 1        |
| sabit fark > 20 ms                | 17                              | 15       |
| kayma > 20 ms (örtüşmede birikme) | 6                               | 24       |

Sınırlar: gri bant (~%30) işaretlerin oynaklığı yüzünden belirsiz; ana kesinlik onu dışarıda bırakır. GTZAN'daki
"ızgara yanlış"ın çoğu (33'ün 23'ü) ızgaranın işaretlerin iki katı ya da yarısı tempoda olması: vuruşlar yine kick'e oturuyorsa
flam duyulmaz, ama ölçü ve cümle hizası yanlış olur. Bu etiket ön kayıtta "kötü" sayıldı, öyle bırakıldı.

### 8.3 Ne demek, sırada ne var

- Hizalı geçişlerin ~%13–23'ü bugün 20 ms'den büyük vuruş farkı, birikmiş kayma ya da yanlış tempo oktavıyla çalıyor olabilir (gri
  bant dahil edilmeden). Sesle denetim bunu yakalamanın yolu, ama bugünkü yöntem gerçek müzikte işlemiyor.
- Sırada (yeni ön kayıtla, bu verinin aynısını yeniden kullanarak değil): ses denetiminin vurmalı desen farkına
  dayanıklı hâli. Adaylar: yalnızca kick bandı ama sub-bastan arındırılmış başlangıç (ör. 40–100 Hz'de sürekli bası
  bastıran yüksek geçiren türev), arama aralığını tam vuruşa genişletip ölçü düzeyinde (1–3 / 2–4) ilinti, ya da
  davul paketinin bas davul vuruşlarını kullanmak. Seçim önce GTZAN'ın bir kısmında, kabul kalan kısımda ve Ballroom'da.
- Tempo oktavı: ızgara ile tempo oktavı ayrı denetlenmeli (ölçü/cümle hizasını bozuyor).
