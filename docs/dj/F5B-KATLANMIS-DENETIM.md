# F5b: vuruşa katlanmış ses denetimi (6 Aralık 2026)

Bu not **ölçümden önce** yazıldı (ön kayıt). F5'in ilk yöntemi gerçek müzikte kabul edilmedi
([`M1C-IKI-ASAMALI-KAPI.md`](M1C-IKI-ASAMALI-KAPI.md) §8.1): doğru hizalı çiftlerin %36–45'inde "kaldı" dedi.

## 1. Teşhis ve yeni fikir

İlk yöntem iki şarkının zarfını zaman ekseninde ilintiliyor ve gecikmeyi `±T/2` içinde arıyordu. İki şarkının
vurmalı deseni farklıysa (birinde vurgu 1–3'te, ötekinde 2–4'te), gerçek eşleşme ±1 vuruştadır, yani aralığın
dışında. Aralığın içindeki en büyük değer kenara düşer, yarım vuruş kayması gibi görünür. Ölçülebilir pencerelerin
%26–28'inde ölçülen gecikme 100 ms'yi aştı. Bu teşhis ölçülmüş bir neden değil, en olası açıklamadır.

**Yeni fikir: zarfı vuruşa katlamak.** Flam yalnızca vuruşun **içindeki** faza bağlıdır: hangi vuruşta kick
olduğu değil, vurmalı başlangıcın vuruş anına göre nerede olduğu önemlidir. Her şarkının zarfı kendi ızgarasının
vuruş periyoduna katlanır. Böylece vuruş içi faz profili `P(φ)`, `φ ∈ [0, T)` çıkar. Desen farkı (1–3 / 2–4) katlamada
kaybolur, çünkü ikisi de `φ = 0`'a düşer. İki profilin **dairesel** çapraz ilintisi gelenin faz farkını verir. Daire
olduğu için kenar yoktur.

## 2. Yöntemler (ölçümden önce sabit)

Ortak: plan (`t_a`, `t_b`, `L`, `s`, `T`) ve dört pencere aynıdır. Zarf ortak saatte Gauss yumuşatmalıdır (σ = 2
kare, F5 ile aynı).

**Katlama.** Bir pencerede, gidenin `k`'ıncı vuruşu için `φ_j = j·T/M`, `j = 0 … M−1`, `M = 64`:

- `P_a(φ_j)` = Σ_k a(t_a + k·T + φ_j);
- `P_b(φ_j)` = Σ_k b(t_b + s·(k·T + φ_j)).

Toplam penceredeki vuruşlar üzerinden alınır. Dairesel ilinti:

    R(m) = Σ_j (P_a(j) − P̄_a)(P_b(j+m mod M) − P̄_b) / √(Σ(P_a − P̄_a)² Σ(P_b − P̄_b)²)

Tepe `m*` dairesel parabolle kesirli bulunur. Gecikme `τ = m*·T/M`, `(−T/2, T/2]` aralığına sarılır.
Ölçülebilirlik ve hüküm F5 ile aynıdır: tepe ≥ 0,3, karşıt faz (`m* + M/2`) farkı ≥ 0,1, ölçülebilir pencere ≥ 2,
en büyük `|τ|` ≤ 10 ms "geçti".

Adaylar:

| Ad  | Zarf                                                              | Eşleme                 |
| --- | ----------------------------------------------------------------- | ---------------------- |
| V1  | F5'in kendisi (100–400 Hz bant gücünün log farkı)                 | zaman ekseni, `±T/2`   |
| V2  | V1'in zarfı                                                       | vuruşa katlı, dairesel |
| V3  | alçak bant spektral akı: 30–150 Hz kutularında `Σ max(0, log(1+C· | X                      | ²)ₙ − …ₙ₋₁)` | vuruşa katlı, dairesel |
| V4  | geniş bant spektral akı: 30 Hz – 8 kHz, aynı formül               | vuruşa katlı, dairesel |

Akı kutu başınadır: sürekli bas notası akı üretmez, yalnızca başlangıçlar üretir. Bant gücünün farkında ise kutular
birbirini götürebilir. STFT F5'in penceresi ve adımıdır (48 kHz'de 2048 / 256, başka hızda ölçekli), `C = 10⁶`.

## 3. Veri ve bölme

M1c'nin çiftleri ve işaretlerden gelen gerçekleri aynen kullanılır (§3–§4, ham dosyalar
`docs/arastirma/kapi-olcum/`). Bu çiftlerin V1 sonucunu gördüm; V2–V4 için hiçbir sonuç görülmedi.

- **Geliştirme:** GTZAN çiftleri, iki şarkısı da sıralı listede çift sıradaysa (0, 2, 4 …).
- **Test:** GTZAN çiftleri, iki şarkısı da tek sıradaysa. Karışık çiftler kullanılmaz.
- **Doğrulama:** Ballroom'un bütün çiftleri.

## 4. Seçim ve kabul (önceden)

1. **Seçim, yalnızca geliştirmede:** F-b ≥ %90 olan adaylardan F-a'sı (iyi çiftte "kaldı") en düşük olan seçilir.
   F-a farkı 0,02'den küçükse F-d'si (iyi çiftte "ölçülemedi") düşük olan seçilir, o da eşitse listede önce gelen.
   Seçimden sonra parametre değişmez.
2. **Kabul**, seçilen aday için hem test kümesinin dans türlerinde (disco, hiphop, pop, reggae) hem de Ballroom'da,
   F5 §3 / M1c §5'in dört koşulu:
   - (F-a) iyi→kaldı ≤ %5;
   - (F-b) ±20 ms→kaldı ≥ %90;
   - (F-c) kötü→geçti ≤ %10;
   - (F-d) iyi→ölçülemedi ≤ %25.
3. Test kümesinin dans türlerinde 100'den az iyi çift varsa F-a ve F-d test kümesinin bütün türlerinde de raporlanır.
   Kabul yine dans türlerine göredir.
4. **Kabul edilirse:** yöntem `precheck.rs`'e kendi testleriyle girer (ayrı PR), bağımsız Opus incelemesinden geçer, sonra
   M1c §6'nın kapı ölçümü yeni denetimle yeniden yapılır. **Edilmezse:** sonuç olduğu gibi yazılır, ses denetimi ürüne
   girmez.

## 5. Sınırlar

- Aynı çiftler M1c'de kullanıldı. Bölme ve ön kayıt seçimi korur, ama V1'in yenilgisini görerek yazıldı.
- Katlama, ızgaranın örtüşmede sabit tempoda olduğunu varsayar. Pencere başına katlandığı için birikme pencereler
  arasında görülür.
- Gri bant ve işaretlerin oynaklığı M1c'deki gibi.

## 6. Sonuçlar

(ölçümden sonra yazılacak)
