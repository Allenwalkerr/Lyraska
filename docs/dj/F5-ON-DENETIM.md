# F5: geçiş ön denetimi, "çalmadan önce dinleyen DJ" (T7) (6 Aralık 2026)

Sahibinin isteği (6 Aralık): "Ne olursa olsun üst düzey profesyonel müthiş olacak. Gereken bütün denklemler,
mühendislikler, matematik yapılacak." Bu not **yöntem ve kabul ölçütleri ölçümden önce** yazıldı. Sonuçlar sonda,
olduğu gibi.

## 1. Sorun

Planlayıcı (`audio/transition_plan.rs`) geçişi **analizin** vuruş ızgarasına göre hizalar. Ama ızgara yanlış olabilir:
yarım vuruş kayması (kick yerine snare'e oturmuş ızgara), ızgaranın şarkı ortasında kayması ya da tempo ölçümünün
küçük hatası. O zaman motor planı kusursuz uygular, ama iki şarkının kick'leri üst üste binmez. Sonuç "at nalı" sesi
(flam) olur. DJ'in kulağının ilk yakaladığı hata budur ve "dandik geçiş"in kendisidir.

Hiçbir mevcut denetim bunu yakalamaz:

- Motor testleri planın uygulandığını sınar.
- Planlayıcı ızgaranın kendi tutarlılığını (`dj_ready`, artık) sınar.
- İkisi de sesin kendisine bakmaz.

F5 sese bakar. Bir DJ'in kulaklıkla yaptığı işi sayısal olarak yapar: iki şarkının, planın onları üst üste koyacağı
bölümünü dinler ve vuruşların gerçekten çakışıp çakışmadığını ölçer.

## 2. Yöntem

**Girdi.** Plan: gidende çıkış anı `t_a`, gelende giriş anı `t_b`, örtüşme `L` (çalma saniyesi), gelenin hızı `s`,
vuruş süresi `T`. Gidenin `[t_a, t_a + L]` bölümü ve gelenin `[t_b, t_b + s·L]` bölümü kendi hızlarında çözülür.

**Başlangıç zarfı (kick bandı).** Her şarkı tek kanala indirilir. Kısa süreli Fourier dönüşümü uygulanır: Hann
penceresi, `N = 2048`, adım `h = 256` (48 kHz'de 5,3 ms). Bant 40–160 Hz'dir. DJ vuruşu kick'ten eşler; bas çizgisi ve
vokal bu bandın dışında kalır ya da yavaş değişir. Her karede bandın log-gücü şöyledir:

    E[n] = ln(1 + C · Σ_k |X[n,k]|² / Σ_k 1),  C = 10⁶

Başlangıç gücü yarım dalga doğrultulmuş farktır (yükselen enerji):

    O[n] = max(0, E[n] − E[n−1])

Zarf, ortalaması çıkarılıp birim enerjiye bölünerek normalleştirilir.

**Zaman tabanı.** Gelenin zarfı şarkı zamanındadır. Çalma zamanına doğrusal ara değerle çevrilir:
`O_b'(t) = O_b(s·t)`. Böylece iki zarf aynı çalma saatindedir. Bu, motorun varispeed'iyle aynı eşlemedir.

**Gecikme.** Örtüşme `K = 4` eşit pencereye bölünür. Her pencerede normalleştirilmiş çapraz ilinti hesaplanır:

    R_k(τ) = Σ_t a(t) · b(t + τ) / √(Σ a² · Σ b²),   |τ| ≤ T/2

`τ*_k`, `R_k`'nın en büyüğüdür. Kesirli kısmı komşu üç noktadan parabolle bulunur (ara değer hatası adımın çeyreğinden
küçük, ≈ 1,3 ms). Pencerenin aynı zarfı (`h ⋆ x`) iki yana da uygulandığı için tepe yeri korunur:
`(h⋆a) ⋆ (h⋆b) = (h⋆h) ⋆ (a⋆b)` ve `h⋆h` simetriktir. Gecikmeyi aramak için `±T/2` yeter: bütün vuruş kayması
ritimden ayırt edilemez. Onu ölçü ve cümle hizası (planlayıcı) çözer.

**Güven.** Ritmi zayıf bölümde (ör. kick'siz giriş) ilinti anlamsızdır. Pencere ancak şu iki koşulda "ölçülebilir"
sayılır:

- iki zarfın da kick bandında gücü var (bandın ortalama log-gücü sessizlik eşiğinin üstünde);
- tepe belirgin: `R_k(τ*) ≥ 0,3` ve `R_k(τ*) − R_k(τ* ± T/2) ≥ 0,1` (ters faz, yani yarım vuruş kayması, tepeden
  belirgin düşük).

**Hüküm.**

- **Geçti:** ölçülebilir pencere sayısı ≥ 2 ve hepsinde `|τ*_k| ≤ 10 ms`. 10 ms, M2'nin vuruş farkı hedefidir
  (ROADMAP: ±10 ms'de flam duyulmaz).
- **Kaldı:** en az bir ölçülebilir pencerede `|τ*_k| > 10 ms`.
- **Ölçülemedi:** ölçülebilir pencere sayısı < 2 (ritimsiz bölüm). Hizalama sesle doğrulanamaz. Ürünün kararı (§4)
  bunu "kaldı"dan ayırır.

Kayma (drift) ayrıca raporlanır: `τ*_K − τ*_1`. Tempo ölçüm hatası örtüşmede birikirse son pencerenin gecikmesi büyür
ve hüküm zaten "kaldı" olur. Kayma yalnızca açıklama içindir.

## 3. Kabul ölçütleri (önceden)

**Sentetik** (bulutta, `crossfade::synthetic`; vuruşlar bilinir; 48 kHz; 120 ve 128 BPM; gürültü ve bas açık):

1. Doğru hizada (gelen kendi ızgarasının tam yerinde) hüküm "geçti", `max |τ*| ≤ 2 ms`. Hız oranı 1 ve 0,98–1,02'de
   aynı.
2. Gelen 15, 25, 40 ms ve yarım vuruş kaydırılınca hüküm "kaldı". Ölçülen gecikme gerçeğinden ≤ 2 ms farklı
   (yarım vuruşta yalnızca hüküm).
3. Tempo hatası birikince (planın hızı gerçeğinden %0,5 farklı, 16 sn örtüşmede sona doğru ≈ 80 ms kayma) hüküm
   "kaldı", kayma ≥ 25 ms.
4. Kick'siz (yalnızca bas ve gürültü) bölümde hüküm "ölçülemedi"; hiçbir zaman "kaldı" değil.
5. Süre: 30 sn'lik örtüşmede denetim, test profilinde bulut makinesinde ≤ 1 sn (ürün sürüm derlemesinde çok daha
   hızlı; çözme dahil değil).

**Gerçek müzik** (2. parça, ürüne bağlamadan önce): açık lisanslı ya da ölçüm setlerindeki (GTZAN, Ballroom; ses
dosyaları depoya girmez) parçalarda, aynı parçanın kendi kendine hizası (giden = gelen, aynı yer) "geçti" ya da
"ölçülemedi" olmalı. Yapay 20 ms kayma ise "kaldı" olmalı. Kabul: dans türlerinde (disco, hiphop, pop, reggae)
doğru hizada yanlış "kaldı" oranı ≤ %5, 20 ms kaymada yakalama ≥ %90. Tutmazsa eşikler ürüne girmez; sonuç olduğu gibi
yazılır.

## 4. Ürüne bağlama (3. parça; ölçüm geçince)

- Plan yapılınca (`next_track.rs` `refresh_plan`) denetim **ayrı, düşük öncelikli bir iş parçacığında** çalışır. Ses
  iş parçacığına ve oynatıcı kilidine dokunmaz. Plan genelde çalan şarkının başında yapılır, yani dakikalar kalır.
- Hüküm "kaldı" ise plan bırakılır: geçiş güvenli düz geçiş olur, bir kötü hizalı geçiş hiç çalmaz. Gerekçe ("vuruşlar
  sesle doğrulanamadı: 23 ms kayma") panelde görünür.
- "Ölçülemedi": plan kalır (planlayıcının ızgara kapıları zaten geçmiş). Ritimsiz bölümde flam da duyulmaz.
- Denetim pencere başına kadar bitmediyse plan kullanılmaz (önce güvenlik).

## 5. Sonuçlar

### 5.1 Sentetik (1. parça, 6 Aralık; bunlar **geliştirme testleri** oldu, bağımsız kabul değil)

Yöntem sentetik testlere bakılarak üç kez değişti. Bu yüzden sentetik ölçütler artık kabul sayılmaz; kabul, yöntem
donduktan sonra §3'teki gerçek müzik ölçümüdür.

1. **Yumuşatma eklendi.** Başlangıç zarfı tek karelik iğnelerden oluşur. İki şarkının kare ızgarası farklıysa
   (44,1 / 48 kHz) iğneler kesirli kayar ve ilinti çöker (128 BPM, 44,1 kHz: tepe 0,25 < 0,3). Ortak saatte iki zarfa
   aynı Gauss çekirdeği uygulanır (σ = 2 kare ≈ 10,7 ms). Simetrik çekirdek tepenin yerini korur:
   `(g⋆a) ⋆ (g⋆b) = (g⋆g) ⋆ (a⋆b)`.
2. **Test sesi gerçekçi kick'e geçti.** `crossfade::synthetic`'in kick'i saf 60 Hz sinüstür. Altındaki 55 Hz bas ters
   fazda başlayınca kick'in ilk ~50 ms'sini söndürür. Bu, iki şarkının bas fazı farklıyken ≈ 8,5 ms sabit sapma
   üretti. Gerçek kick'in perdesi hızla iner ve başında tık vardır. Denetimin testleri artık bunu üretir: 150 → 50 Hz,
   30 ms, 2 ms'lik tık, vuruş arasında hi-hat, 55 Hz sürekli bas.
3. **Bant 40–160 Hz'den 100–400 Hz'e taşındı.** Gerçekçi kick'te de 40–160 Hz bandı bas fazına bağlıdır. 7 × 7 faz
   çiftinde (120 BPM 48 kHz, 128 BPM 44,1 kHz; 98 çift) sonuçlar:

   | Bant       | En büyük hata | %95        | Ortanca |
   | ---------- | ------------- | ---------- | ------- |
   | 40–160 Hz  | 151 ms        | ölçülemedi | 2,0 ms  |
   | 60–250 Hz  | 4,4 ms        | 2,7 ms     | 0,7 ms  |
   | 40–400 Hz  | 152 ms        | 7,6 ms     | 1,8 ms  |
   | 100–400 Hz | 0,58 ms       | 0,55 ms    | 0,41 ms |

   Fiziksel gerekçe: sürekli sub-bas < 90 Hz'de yaşar ve kick'in gövdesiyle vuru yapar. Kick'in zamanını vuruşu
   (100–200 Hz) ve tıkı belirler. **Uyarı:** bant benim ürettiğim kick'le seçildi (perdesi 150 Hz'den başlıyor); kendi
   test sesine uydurma riski var. Gerçek müzik ölçümü bunu sınar.

4. **Kick'siz ölçüt düzeltildi.** Yalnızca hi-hat varken denetim hi-hat'lerin hizasını doğru ölçtü ("geçti"). Bu
   doğrudur, kayık hi-hat de flam yapar. Ölçüt §3'teki asıl amaca göre yazıldı: vurmalı hiç yokken "ölçülemedi",
   yalnızca hi-hat varken hizalı geçişe hiçbir zaman "kaldı" yok.

Son durumda geçenler (`precheck.rs` testleri):

- doğru hizada hata ≤ 2 ms (hız 1, 0,98, 1,02; 44,1 / 48 kHz) ve 5 × 5 bas fazında ≤ 1 ms;
- 15, 25, 40 ms ve yarım vuruş kaymasında "kaldı", ölçülen gecikme gerçeğinden ≤ 2 ms farklı;
- %0,5 tempo hatasında "kaldı", kayma ≥ 25 ms;
- vurmalısız bölümde "ölçülemedi";
- 30 sn'lik örtüşme test profilinde ≤ 1 sn.

Ürüne henüz bağlı değil.

### 5.2 Gerçek müzik (2. parça, 6 Aralık): kabul edilmedi

Ölçüm [`M1C-IKI-ASAMALI-KAPI.md`](M1C-IKI-ASAMALI-KAPI.md) §5'te somutlaştırıldı ve §8.1'de: GTZAN ve Ballroom çiftlerinde
doğru hizalı çiftlerin %36–45'inde "kaldı", %36–49'unda "ölçülemedi" (kabul ≤ %5 ve ≤ %25). Yapay 20 ms kaymayı
yakalıyor (%93–96). Ürüne bağlanmaz; yeni yöntem yeni ön kayıtla.
