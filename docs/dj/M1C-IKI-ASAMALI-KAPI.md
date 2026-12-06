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

## 8. Sonuçlar

(ölçümden sonra yazılacak)
