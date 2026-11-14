# Yapı karnesi: ara sonuç (13 Kasım 2026)

Yöntem, eşikler ve karar kuralları ölçümden önce yazıldı: [`ON-KAYIT.md`](ON-KAYIT.md) (commit `e825257`). Bu dosya
yalnızca sonuçları ve önceden yazılı kurallara göre kararı verir; ön kayıttan sapmalar §6'da açıkça yazılıdır.

## 1. Özet

> **Ara sonuç.** Sahibinin kararı (13 Kasım 2026, 20:35): "yapı karnesini şimdiki sonucu ile ele alalım, ileride benim
> bilgisayara geçeceğiz, o zaman deneriz". Lyraska 300 şarkının hepsinde, adaylar `sira.txt`'in ilk kısmında ölçüldü
> (§6.5). Aşağıdaki kararlar ön kayıttaki ölçütlerle verildi ama **ara karardır**; kesin karar 300 şarkının hepsi
> sahibinin bilgisayarında aynı ön kayıtla ölçüldükten sonra verilir (§8).

- **Lyraska yeterli, kendi sınıfı düzeyinde** (ön kayıt §5, kurulumdaki ritim modelli yol, BHX 200 şarkı): HR.5F
  0,415, HR3F 0,621, PWF 0,568, Sf 0,604; dört eşik de (MSAF SF + 2D-FMC, Harmonix: 0,264 / 0,599 / 0,549 / 0,589)
  geçildi, Sf sınırda. İşlev etiketi (nakarat, giriş…) vermez; ACC uygulanmaz.
- **İki aday da öneri kuralını geçti**, iki aday da yayımlanmış sayılarını yeniden üretti. SongFormer (BHX 114 / BC 55
  şarkı) HR.5F 0,708 / 0,689: Lyraska'dan **+0,285** (BHX) ve +0,344 (BC). All-In-One (70 / 32) 0,561 (kat dışı) /
  0,566: +0,153 ve +0,225.
- **Öneri: SongFormer, yerel "Yapı paketi" olarak** (MuQ ağırlığı CC BY-NC 4.0 → programın içine giremez). Kurulu
  değilse `structure.rs` çalışır. All-In-One ikinci (BC'de aynı şarkılarda SongFormer'ın 0,111 gerisinde, CPU'da ~3 kat
  yavaş).
- Değerlendirici (`yapi_olcum degerlendir`) bütün şarkılarda resmî kodla (mir_eval 0.8.2 / msaf 0.1.80 / `cal_acc`)
  aynı sonucu veriyor (en büyük fark 3·10⁻¹⁶).

## 2. Lyraska (programın kendi yolu)

SongFormBench (BHX 200 + BC 100), 300 şarkının hepsi; hiçbir şarkı atılmadı. Ortalama, şarkı üzerinden bootstrap %95 GA.

| Yol                               | Küme    | HR.5F                   | HR3F                    | PWF                     | Sf                      | HRt.5F | HRt3F | Bölüm (tahmin / başvuru) |
| --------------------------------- | ------- | ----------------------- | ----------------------- | ----------------------- | ----------------------- | -----: | ----: | -----------------------: |
| **lyraska-modelli** (kurulumdaki) | **BHX** | **0,415** (0,391–0,437) | **0,621** (0,600–0,641) | **0,568** (0,551–0,584) | **0,604** (0,588–0,621) |  0,341 | 0,566 |               9,3 / 11,2 |
| lyraska-modelli                   | BC      | 0,339 (0,315–0,364)     | 0,563 (0,538–0,588)     | 0,612 (0,586–0,637)     | 0,652 (0,628–0,675)     |  0,217 | 0,474 |               8,9 / 12,9 |
| lyraska (modelsiz)                | BHX     | 0,375 (0,350–0,399)     | 0,624 (0,603–0,646)     | 0,565 (0,549–0,581)     | 0,600 (0,582–0,617)     |  0,290 | 0,569 |               8,9 / 11,2 |
| lyraska (modelsiz)                | BC      | 0,345 (0,320–0,371)     | 0,570 (0,543–0,596)     | 0,614 (0,589–0,639)     | 0,649 (0,623–0,674)     |  0,226 | 0,484 |               9,2 / 12,9 |

HRt: kırpılmış (ilk ve son sınır atılmış; bilgi). Ayrıntı: `sonuclar/degerlendirme-*.txt`, şarkı başına
`sonuclar/*.puan.jsonl`. Modelsiz yolda 4 şarkıda harita çıkmadı (tek bölüm sayıldı); modelli yolda 0. Süre (bulut,
şarkı başına ortanca): modelsiz 1,3 sn, modelli 21,9 sn (ritim modeli, 2 iş parçacığı; gerçek zamanın ~0,10 katı).

### Kabul (ön kayıt §5; `lyraska-modelli`, BHX, nokta tahmini)

| Ölçü  | Eşik (MSAF SF + 2D-FMC) | Lyraska | GA alt sınırı | Hüküm                                                   |
| ----- | ----------------------: | ------: | ------------: | ------------------------------------------------------- |
| HR.5F |                   0,264 |   0,415 |         0,391 | geçti                                                   |
| HR3F  |                   0,599 |   0,621 |         0,600 | geçti                                                   |
| PWF   |                   0,549 |   0,568 |         0,551 | geçti                                                   |
| Sf    |                   0,589 |   0,604 |         0,588 | geçti, **sınırda** (GA alt sınırı eşiğin 0,001 altında) |

**Sınır kabulü: geçti. Etiket kabulü: geçti (Sf sınırda). Lyraska kendi sınıfının yayımlanmış düzeyinde.**
En belirgin fark ±0,5 sn'lik sınırda (0,415 ↔ 0,264): bölümler ölçü başlarına oturtulduğu için sınırlar ya tam isabet
ya da bir ölçü kaymış oluyor; ±3 sn'de üstünlük küçük (0,621 ↔ 0,599). Eşiklerin özgün Harmonix sesi ve özgün
etiketleriyle hesaplandığı, BHX'in düzeltilmiş etiket ve büyük olasılıkla mel'den üretilmiş ses kullandığı
unutulmamalı (ön kayıt §2).

### Ritim modeli yapıya ne kattı (bilgi; `lyraska-modelli` − `lyraska`, eşli)

| Küme | Ölçü     | Fark (eşli bootstrap %95 GA) | Wilcoxon p |
| ---- | -------- | ---------------------------- | ---------: |
| BHX  | HR.5F    | **+0,040** (+0,022 – +0,058) |    0,00011 |
| BHX  | HR3F     | −0,004 (−0,016 – +0,009)     |       0,52 |
| BHX  | PWF / Sf | +0,003 / +0,004              | 0,84 / 0,8 |
| BC   | HR.5F    | −0,006 (−0,025 – +0,013)     |       0,26 |
| BC   | HR3F     | −0,007 (−0,024 – +0,009)     |       0,58 |

Model ölçü başlarını düzelttiği için BHX'te sınırlar ±0,5 sn'de daha sık isabet ediyor; ±3 sn'de ve etiketlerde fark yok.
BC'de fark yok.

## 3. Adaylar

### 3.1 SongFormer

Bütçe (12 saat, kesintiler düşülerek) dolduğunda `sira.txt`'in ilk 170 şarkısı işlenmişti: **BHX 115, BC 55**. Bir
şarkı (BHX_0044_cameraeye) bellekten kapandı ve ön kayda göre atıldı (o sırada aynı makinede All-In-One da
çalışıyordu); değerlendirilen **BHX 114, BC 55** (asgari 60 / 30 sağlandı). Şarkı başına süre (bulut, 2 iş parçacığı,
GPU yok; `analiz_sn`): ortanca 225 sn, ortalama 244 sn (gerçek zamanın ~1,05 katı). All-In-One ile aynı 4 çekirdekli
makinede çalışılan ilk 62 şarkıda (08:04–12:52) ortanca 223 sn (çeyrekler 196–294), tek başına çalışılan sonraki 107
şarkıda 225 sn (190–283): paylaşım süreyi belirgin değiştirmedi. Tepe bellek: **13,2 GB**, yalnızca günlükte gözlendi
(`sonuclar/bellek-gunlugu.txt`: `bellek.py`'nin `ru_maxrss` satırı, bellek dostu çalıştırmanın 10:25–12:52 bölümü,
süreç bellekten öldürüldüğü anda); bitirilen şarkıların tepesi şarkı başına yazılmadı.

| Küme | Şarkı | HR.5F               | HR3F                | PWF                 | Sf                  | ACC (7 sınıf)       | Bölüm (tahmin / başvuru) |
| ---- | ----: | ------------------- | ------------------- | ------------------- | ------------------- | ------------------- | -----------------------: |
| BHX  |   114 | 0,708 (0,681–0,734) | 0,792 (0,769–0,814) | 0,801 (0,775–0,827) | 0,818 (0,797–0,840) | 0,810 (0,779–0,838) |              12,5 / 10,9 |
| BC   |    55 | 0,689 (0,645–0,731) | 0,869 (0,846–0,893) | 0,862 (0,828–0,893) | 0,875 (0,850–0,897) | 0,878 (0,845–0,906) |              13,2 / 12,9 |

**Yeniden üretme denetimi (ön kayıt §4, ±0,03):** BHX HR.5F 0,708 ↔ yayımlanmış 0,696–0,703, HR3F 0,792 ↔
0,780–0,784, ACC 0,810 ↔ 0,795–0,807; BC HR.5F 0,689 ↔ 0,675–0,690, HR3F 0,869 ↔ 0,851–0,856. **Hepsi aralığın
±0,03'ü içinde: yeniden üretildi** (alt küme, CPU ve bellek dostu dikkatle).

**Eşli karşılaştırma** (SongFormer − `lyraska-modelli`, aynı şarkılar; `sonuclar/karsilastirma-songformer.md`):

| Küme | Ölçü  | Şarkı | Lyraska | SongFormer | Fark (eşli bootstrap %95 GA) | Wilcoxon p | İşaret (+/−) |
| ---- | ----- | ----: | ------: | ---------: | ---------------------------- | ---------: | -----------: |
| BHX  | HR.5F |   114 |   0,423 |      0,708 | **+0,285** (+0,253 – +0,320) |    1·10⁻¹⁹ |        109/5 |
| BHX  | HR3F  |   114 |   0,615 |      0,792 | **+0,177** (+0,147 – +0,208) |  4,6·10⁻¹⁶ |        98/14 |
| BHX  | PWF   |   114 |   0,578 |      0,801 | +0,223 (+0,196 – +0,251)     |  2,6·10⁻¹⁹ |        108/6 |
| BHX  | Sf    |   114 |   0,608 |      0,818 | +0,210 (+0,181 – +0,240)     |    2·10⁻¹⁹ |        106/8 |
| BC   | HR.5F |    55 |   0,345 |      0,689 | +0,344 (+0,293 – +0,395)     |  2,4·10⁻¹⁰ |         52/3 |
| BC   | HR3F  |    55 |   0,573 |      0,869 | +0,297 (+0,257 – +0,337)     |  1,6·10⁻¹⁰ |         52/3 |
| BC   | PWF   |    55 |   0,622 |      0,862 | +0,239 (+0,201 – +0,279)     |  2,4·10⁻¹⁰ |         53/2 |
| BC   | Sf    |    55 |   0,661 |      0,875 | +0,214 (+0,180 – +0,249)     |  1,4·10⁻¹⁰ |         53/2 |

(Lyraska'nın bu 114 BHX şarkısındaki ortalaması 0,423 / 0,615; 200 şarkının hepsinde 0,415 / 0,621: alt küme temsilî.)

**Öneri kuralı (§7):** (1) BHX'te HR.5F ve HR3F'de eşli üstünlük: ikisinde de fark > 0, GA alt sınırı > 0,
p < 0,0125 → **sağlandı**; (2) BC'de iki fark > 0 → **sağlandı**; (3) BHX HR.5F farkı 0,285 ≥ 0,10 →
**sağlandı**. **SongFormer "yapı paketine aday".**

### 3.2 All-In-One

İki makinede (§6), her dilime 12 saat: işlenen **BHX 70, BC 32** (asgari sağlandı), hata yok. Şarkı başına süre (bulut; 0. dilimin ilk 19 kaydı 2, gerisi 4
iş parçacığı): `harmonix-all` ortanca 647 sn (Demucs ayrıştırması + 8 modelin birleşimi; NATTEN'in CPU çekirdekleri),
kat dışı tek model (Demucs önbellekten) ortanca 69 sn.

| Yapılandırma                          | Küme | Şarkı | HR.5F               | HR3F                | PWF                 | Sf                  | ACC (7 sınıf)       |
| ------------------------------------- | ---- | ----: | ------------------- | ------------------- | ------------------- | ------------------- | ------------------- |
| `allinone-katdisi` (BHX, doğrulayıcı) | BHX  |    70 | 0,561 (0,524–0,598) | 0,703 (0,669–0,736) | 0,743 (0,705–0,780) | 0,749 (0,716–0,783) | 0,736 (0,689–0,780) |
| `allinone` (`harmonix-all`, bilgi)    | BHX  |    70 | 0,580 (0,544–0,616) | 0,717 (0,686–0,748) | 0,747 (0,712–0,782) | 0,753 (0,720–0,786) | 0,745 (0,703–0,785) |
| `allinone` (`harmonix-all`)           | BC   |    32 | 0,566 (0,508–0,624) | 0,778 (0,737–0,818) | 0,766 (0,718–0,815) | 0,798 (0,758–0,837) | 0,791 (0,729–0,844) |

**Yeniden üretme denetimi (±0,03):** BHX `harmonix-all` 0,580 / 0,717 ↔ yayımlanmış 0,596 / 0,730; BC 0,566 / 0,778 ↔
0,563 / 0,771: **yeniden üretildi.** (ACC bilgi: BHX 0,745 ↔ 0,740; BC 0,791 ↔ 0,834, −0,043: **±0,03'ün dışında**; ACC ön kaydın yeniden
üretme listesinde yok. Olası nedenler: BC'de 32 şarkılık alt küme (GA 0,729–0,844, yayımlanmış değer aralığın içinde),
etiket eşlemesinin ayrıntısı (makale `start`/`end` → `silence`, `break`/`solo` → `inst` diyor; yazarların ayrıca birleştirme
yapıp yapmadığı yazmıyor) ve CPU.) Eğitim verisini görmüş
`harmonix-all` ile kat dışı model arasındaki fark küçük (HR.5F 0,580 ↔ 0,561): sızıntı sayıları belirgin şişirmiyor.

**Eşli karşılaştırma** (`sonuclar/karsilastirma-allinone.md`; aday − `lyraska-modelli`):

| Küme | Yapılandırma | Ölçü  | Şarkı | Lyraska | All-In-One | Fark (eşli bootstrap %95 GA) | Wilcoxon p |
| ---- | ------------ | ----- | ----: | ------: | ---------: | ---------------------------- | ---------: |
| BHX  | kat dışı     | HR.5F |    70 |   0,409 |      0,561 | **+0,153** (+0,111 – +0,194) |   1,3·10⁻⁸ |
| BHX  | kat dışı     | HR3F  |    70 |   0,620 |      0,703 | **+0,083** (+0,044 – +0,122) |   2,7·10⁻⁴ |
| BHX  | kat dışı     | PWF   |    70 |   0,591 |      0,743 | +0,152 (+0,113 – +0,190)     |   7,5·10⁻⁹ |
| BHX  | kat dışı     | Sf    |    70 |   0,618 |      0,749 | +0,132 (+0,094 – +0,170)     |   6,9·10⁻⁸ |
| BC   | harmonix-all | HR.5F |    32 |   0,341 |      0,566 | +0,225 (+0,156 – +0,288)     |   1,1·10⁻⁵ |
| BC   | harmonix-all | HR3F  |    32 |   0,576 |      0,778 | +0,202 (+0,143 – +0,256)     |   6,9·10⁻⁷ |

**Öneri kuralı:** (1) BHX'te HR.5F ve HR3F'de eşli üstünlük (p < 0,0125, GA alt sınırı > 0) → **sağlandı**; (2) BC'de
iki fark > 0 → **sağlandı**; (3) BHX HR.5F farkı 0,153 ≥ 0,10 → **sağlandı**. **All-In-One de "yapı paketine aday".**

### 3.3 İki aday arasında (§7: BC'de HR.5F'i yüksek olan)

Birincil karşılaştırma ikisinin de ölçtüğü aynı şarkılarda (`sonuclar/karsilastirma-songformer-allinone.md`): **BC'de
aynı 32 şarkıda HR.5F SongFormer 0,677 ↔ All-In-One 0,566**, fark **+0,111** (+0,062 – +0,160), HR3F +0,100. Bilgi:
BHX'te 69 ortak şarkıda kat dışı modele göre HR.5F +0,149, HR3F +0,096; tek başına bakılınca BC HR.5F SongFormer 0,689
(55 şarkı) ↔ All-In-One 0,566 (32 şarkı). **Seçilen: SongFormer.**

## 4. Drop (bilgi; kabul vermez)

`lyraska-modelli`, güvenli droplar (güven ≥ 0,6). "Sınır": başvurudaki iç bölüm sınırı; "nakarat girişi": önceki bölüm
nakarat değilken başlayan nakarat.

| Küme | Dropu olan şarkı | Drop / şarkı | Sınıra ±0,5 sn | Sınıra ±3 sn | Nakarat girişine ±0,5 sn | Nakarat girişine ±3 sn |
| ---- | ---------------: | -----------: | -------------: | -----------: | -----------------------: | ---------------------: |
| BHX  |        121 / 200 |         1,13 |          %46,5 |        %73,9 |                    %17,3 |                  %32,3 |
| BC   |         59 / 100 |         1,00 |          %25,0 |        %60,0 |                     %8,0 |                  %21,0 |

Okuma: dropların dörtte üçü (BHX) bir bölüm sınırının ±3 sn'sinde, yani "büyük bir şey değişiyor" anını çoğu zaman
yakalıyor; ama nakarat girişleriyle örtüşmesi düşük (üçte bir). Pop setinde drop vekili olmadığından bu bir hata oranı
değildir; yalnızca drop'un "nakarat geldi" bilgisi taşımadığını söyler. Görsel Yönetmen'in nakarat açılımı ya da
Otomatik DJ'in "nakarattan çık" kuralı için işlev etiketi gerekir; bunu Lyraska vermez, SongFormer verir (§3).

## 5. Karar ve öneri (ara karar)

**Lyraska (§7 ilk madde):** kabul edildi ve öneri çıkan aday var → **programın içindeki yol kalır** (`structure.rs`
değişmez), aday **yerel paket** olarak önerilir.

**Dağıtım yolu (lisans → yer; CLAUDE.md "Lisans yüzünden kalite kısılmaz"):**

| Aday       | Kod                | Ağırlıklar                                                                            | Yol                                       |
| ---------- | ------------------ | ------------------------------------------------------------------------------------- | ----------------------------------------- |
| SongFormer | CC BY 4.0 (README) | SongFormer CC BY 4.0; **MuQ-large-msd-iter CC BY-NC 4.0**; MusicFM-MSD MIT (HF kartı) | **yerel paket** ("Yapı paketi")           |
| All-In-One | MIT                | 8 kat modeli MIT; **Demucs htdemucs: lisansı belirsiz** (Demucs README, MUSDB)        | yerel paket (önerilmez: daha kötü, yavaş) |

**Rust'ta çalıştırma yolu ve maliyet (SongFormer; değerlendirme, ölçülmedi):**

- Boyut: MuQ-large ~333 M parametre (1,33 GB fp32), MusicFM ~329 M (1,32 GB), SongFormer başlığı ~26 M (104 MB):
  toplam ~690 M, ~2,8 GB. Ölçülen hız (bulut CPU, 2 iş parçacığı, PyTorch): şarkı başına ortanca 225 sn (gerçek zamanın
  ~1 katı), tepe bellek 13,2 GB (bellek dostu dikkatle; yalnızca günlükte gözlendi, §3.1). 1000 şarkılık kütüphanenin arka plan analizi bu hızla ~60
  saat CPU. Sahibinin bilgisayarındaki hız ayrıca ölçülmeli (bulut ≠ ev işlemcisi; BILGI-BIRIKIMI "hız bulutta değil").
- ONNX: iki kodlayıcı da `transformers`'ın `Wav2Vec2Conformer`'ı (döner konum gömmesi), başlık 4 katmanlı Transformer;
  standart işlemlerle ONNX'e çevrilebilir görünüyor (denenmedi). Ön işleme (MuQ ve MusicFM'in mel spektrogramı ve
  normalizasyonu, 24 kHz) ritim modelindeki gibi Rust'ta birebir yazılır.
- **Asıl engel bellek:** 420 sn'lik pencerede dikkat matrisi T × T (T ≈ 10 500; 16 baş, fp32 ≈ 7 GB/katman).
  `tract`'ta bellek dostu dikkat yok; pencereyi kısaltmak hesabı değiştirir (makale §IV-E: kısa pencere ACC'yi
  düşürüyor). Yol: dikkati parçalı hesaplayan bir ONNX grafiği (kendi eşdeğerlik kanıtıyla, burada SDPA'nın yaptığı
  gibi) ya da ONNX Runtime (`ort`; bellek dostu dikkat ve GPU: sahibinin RTX 4050'si). Karar ayrı işte, ölçümle.
- All-In-One karşılaştırma için: ağların kendisi küçük (kat başına 1,4 MB) ama komşuluk dikkati (NATTEN) ONNX'te standart
  değil ve girdisi Demucs ayrıştırması (84 MB, CPU'da şarkı başına dakikalar).

**Görsel Yönetmen ve Otomatik DJ için önemi:**

- Bölüm sınırının ±0,5 sn'de doğru bulunma oranı 0,42 → 0,71 (BHX, aynı şarkılar): atmosfer katmanının bölüm geçişleri ve
  Otomatik DJ'in cümle başı seçimi (planlayıcının giden şarkıda cümle başı; bugün ölçü başı + bölüm sınırından) iki kata
  yakın daha sık doğru anda olur.
- İşlev etiketi (giriş, kıta, nakarat, köprü, çıkış; ACC 0,81 / 0,88) bugün hiç yok: "nakaratta açıl", "intro'dan gir,
  outro'da çık" gibi davranışlar ancak paketle mümkün. Lyraska'nın dropları nakarat girişleriyle zayıf örtüşüyor (§4).

**Sıradaki işler (öneri; bu işte yapılmadı):**

1. "Yapı paketi" (SongFormer, yerel): ONNX'e çevirme, Rust ön işlemesi, `tract`/`ort` ile PyTorch'a eşdeğerlik kanıtı ve
   sahibinin bilgisayarında hız/bellek ölçümü; ayrı ön kayıtla.
2. Görsel Yönetmen ve seçici/planlayıcı için `SongMap.sections`'a işlev etiketi alanı (paket kuruluysa dolar).
3. Programın içindeki yol: etiketler (PWF/Sf) eşiğin üstünde, ±3 sn sınır eşiğe yakın; Ö-Y2 (kroma + tını benzerlik
   matrisi) aynı protokolle (`yapi_olcum`) ölçülerek denenebilir.

## 6. Ön kayıttan sapmalar ve düzeltmeler

Yöntem, set, ölçüler, eşikler ve karar kuralları değişmedi. Çalıştırmada şunlar oldu (hepsi sonuç görülmeden):

1. **SongFormer'da bellek dostu dikkat (sayısal eşdeğer).** Değiştirmesiz resmî kodla 5. şarkı (BC_fed851, 287 sn)
   15 GB makinede bellekten kapandı (13,4 GB tepe; günlükte gözlendi, `sonuclar/bellek-gunlugu.txt`); ön kayıttaki "hata" kuralı uygulansaydı ~260 sn'den uzun
   şarkıların çoğu düşecek, uzun şarkılara karşı yanlı bir alt küme kalacaktı. `transformers`'ın
   `Wav2Vec2ConformerSelfAttention`'ı aynı formülle `scaled_dot_product_attention` üzerinden hesaplatıldı
   (`songformer_olc.py --bellek-dostu`; ağırlık, girdi, son işlem aynı). Eşdeğerlik: değiştirmesiz çalıştırmanın
   bitirdiği 4 şarkının 4'ünde çıktı **birebir aynı** (bölüm sayısı, etiketler, zamanlar; `esdeger_denetim.py`).
   Bütün SongFormer sonuçları tek yapılandırmadan (bellek dostu) gelir; çalıştırma sıranın başından yeniden başladı.
2. **All-In-One iki makinede.** Bu makinede şarkı başına ~17–25 dk (8 modelli topluluk + Demucs, NATTEN'in CPU
   çekirdekleri); 12 saatte ön kaydın en az şarkı sayısına (60 BHX + 30 BC) ulaşamayacaktı. Sıra aynı kaldı,
   `sira.txt` konumlarına göre ikiye bölündü (çift konumlar bu makinede, tek konumlar ikinci bir bulut makinesinde,
   `a1_calistir.sh`); her dilime 12 saat. Bu bir **kaynak sapmasıdır** (adaya iki makine); yöntem ve sıra aynıdır.
3. **Kesintiler.** Ölçüm makinesi iki kez yeniden açıldı (10:24 ve ~14:00–15:22 UTC); alt makinelerdeki çalıştırmalar
   aracın 2 saatlik arka plan sınırında birkaç kez kesildi. Hepsi kaldığı yerden sürdü (betikler bitmiş şarkıyı
   atlar); yarıda kalan şarkı baştan işlendi ve "hata" sayılmadı (kapanma bellekten değil). Bütçe temkinli hesaplandı:
   kesintiye kadar geçen süre kullanılmış, makinenin kapalı kaldığı süre sayılmadı. SongFormer 08:04–10:25,
   10:25–13:57, 15:27–21:31 (toplam 12 sa); All-In-One 0. dilim bu makinede 08:12–12:52 (bellek çakışmasıyla durdu,
   aşağıda), sonra üçüncü makinede kalan bütçeyle 21:46'ya kadar; 1. dilim 07:46–10:13, ~10:28–12:28, 15:50–23:23.
   Kayıtlar: `sonuclar/kesinti.txt`.
   Ayrıca 12:52'de bu makinede SongFormer ve All-In-One aynı anda belleği aştı; SongFormer'ın o sırada işlediği
   şarkı (BHX_0044_cameraeye) ön kayıt §9'a göre "hata" olarak atıldı, All-In-One'ın o dilimi başka makineye taşındı.
4. **Ortam notunun düzeltmesi.** Ön kayıt "demucs 4.0.1" ve "Demucs ağırlığı HF aynasından" diyordu. Kurulan sürüm
   **demucs 4.1.0**'dır ve ağırlığı kendisi yazarın Hugging Face deposundan aldı (`adefossez/HTDemucs` `cbc8a9b1`,
   `955717e8.safetensors`, SHA-256 `d9fa1413…576dd`); önceden konan ayna dosyası hiç okunmadı. Model aynı (imza
   `955717e8` = `htdemucs`). All-In-One için ayrıca NATTEN 0.17.5'te kaldırılmış eski fonksiyon adlarına ad köprüsü
   gerekti (`natten_eski_ad.py`; `natten_sina.py` NATTEN'in tanımına göre döngüyle hesaplananla karşılaştırır: fark 0).

5. **Ölçümün durdurulması (sahibinin kararı).** Sahibi 13 Kasım 2026 20:35'te şunu dedi: "yapı karnesini şimdiki
   sonucu ile ele alalım, ileride benim bilgisayara geçeceğiz, o zaman deneriz". Bu yüzden sonuç **ara sonuçtur**;
   kesin karar sahibinin bilgisayarında 300 şarkının hepsiyle verilecek (§8; sahibinin tahmini: Aralık 2026 ortası).
   Bulutta GPU yok; adaylar işlemciyle şarkı başına dakikalar sürüyor
   (SongFormer ortanca 225 sn, All-In-One 647 sn). Sahibi 20:35'te şimdiki sonuçla yetinmeye karar verdi; karar
   sonuçlara bakılarak verilmedi (karşılaştırmalar o sırada yapılmamıştı). Ölçümler ön kayıttaki 12 saatlik bütçenin
   sonunda durdu (SongFormer 21:31, All-In-One 21:46 ve 23:23; kararın iletisi bu oturuma 23:47'de ulaştı, arada plan
   değiştirilmedi). İşlenen şarkılar önceden tohumla karıştırılmış sıranın başıdır, yani alt küme sonuca bakılarak
   seçilmedi: SongFormer `sira.txt`'in **ilk 170** şarkısı (1'i bellekten atıldı); All-In-One **ilk 86** şarkının
   hepsi ve 87.–118. konumlar arasındaki 1. dilim şarkıları (16 şarkı; toplam 102). Eşli karşılaştırmalar yalnızca iki yolun
   da ölçtüğü aynı şarkılarda yapıldı (`karsilastir.py`). Ön kayıt §9'un asgari sayıları (60 BHX + 30 BC) iki adayda da
   sağlandı; güven aralıkları 300 şarkıya göre daha geniştir.

6. **300 şarkıya tamamlama: 12 saatlik bütçe kalkıyor (sahibinin kararı).** Ön kayıt §9 her adaya 12 saat veriyordu;
   sahibinin bilgisayarında 300 şarkının hepsi ölçülecek (§8), yani bu bütçe kuralı orada uygulanmaz. Karar sahibinindir ve
   ara sonuç görüldükten sonra verilmiştir. Bunun yanlılık doğurmaması için kural şimdiden sabitlenir: **ara karar ile
   300 şarkılık karar ayrılırsa 300 şarkılık karar geçerlidir**; ölçütler (§5 eşikleri), eşli testler (§6 ailesi,
   Bonferroni α = 0,0125) ve öneri kuralı (§7) aynen uygulanır, hiçbiri 300 şarkılık sonuca bakılarak değiştirilmez.

## 7. Değerlendiricinin doğruluğu

- Birim testi `olculer_mir_eval_ve_msaf_ile_ayni` (46 durum, 19 ölçü, resmî kodla üretilmiş beklenen değerler,
  |fark| < 10⁻⁹): geçti. `cargo test --example yapi_olcum`: 4 test geçti.
- `mireval_denetim.py` (her şarkı resmî fonksiyonlarla yeniden hesaplandı):

  | Yöntem           | Şarkı | En büyük fark | 10⁻⁹'u aşan |
  | ---------------- | ----: | ------------: | ----------: |
  | lyraska          |   300 |     2,2·10⁻¹⁶ |           0 |
  | lyraska-modelli  |   300 |     3,3·10⁻¹⁶ |           0 |
  | songformer       |   169 |     1,1·10⁻¹⁶ |           0 |
  | allinone         |   102 |     1,1·10⁻¹⁶ |           0 |
  | allinone-katdisi |    70 |     2,2·10⁻¹⁶ |           0 |

Ham çıktılar (`sonuclar/*.jsonl`) yalnızca şarkı kimliği, bölüm zamanları ve etiketleri taşır; ses yoktur.

## 8. Sahibinin bilgisayarında tamamlama (kesin karar için; DOGRULAMA I8)

Ön kayıt (`ON-KAYIT.md`, `e825257`) **aynen** geçerlidir: aynı set (SongFormBench `acd574ec`), aynı sıra (`sira.txt`),
aynı ölçüler, eşikler, eşli testler ve öneri kuralı. Betikler bitmiş şarkıları atlar; buluttaki sonuçlar
(`sonuclar/*.jsonl`) yerinde kalır, kalan şarkılar eklenir. Bütün veriler **`D:\Lyraska-calisma\yapi-olcum\`**
altında (C: kullanılmaz). İşi bilgisayardaki Claude oturumu yapar; sahibinin "yapı karnesini tamamla" demesi yeter.

1. Ses (bir kez, ~2,5 GB): `python docs\arastirma\yapi-olcum\ses_indir.py D:\Lyraska-calisma\yapi-olcum\ses`
   ("ses tamam: 300 / 300" yazmalı; her dosya SHA-256 denetimli).
2. Lyraska: bulutta 300/300 bitti, yeniden gerekmez. İstenirse aynı araçla Windows'ta da çalıştırılır
   (`cargo run --release --example yapi_olcum -- cikar …`, `LYRASKA_RITIM_MODELI` ritim modelini gösterir) ve buluttaki
   çıktıyla karşılaştırılır.
3. SongFormer (Python 3.11, Space `e5665266` kodu, `ckpts/md5sum.txt` denetimli ağırlıklar,
   `D:\Lyraska-calisma\yapi-olcum\songformer\`). **Aynı aygıt kuralı:** bulut sonuçları işlemcide (CPU) ölçüldü; 300
   şarkının hepsi tek aygıtta olmalı. **Birincil plan CPU:** kalan 130 şarkı işlemcide, `songformer_calistir.py <bütçe sn>
songformer_olc.py … sonuclar\songformer.jsonl 8 --bellek-dostu` (kapanma nedeni çıkış koduyla kayda yazılır).
   Tahmin (ölçülmedi): Ryzen 7 7435HS'de 1–2 dk/şarkı, ~3–5 saat. GPU (`--gpu`) denenirse RTX 4050'nin 6 GB'ı 420 sn'lik
   pencereye büyük olasılıkla yetmez; denenip yeterse 300 şarkı GPU'da **baştan** ölçülür ve **ayrı raporlanır**
   (CPU ve GPU sonuçları karıştırılmaz).
   (a) **Özgün dikkatle eşdeğerlik (uzun şarkıda, logit düzeyinde):** 32 GB'lık makinede uzun bir şarkı (ör. BC_fed851,
   287 sn; buluttaki ilk kapanma) hem özgün dikkatle hem `--bellek-dostu` ile `--logit <klasör>` seçeneğiyle çalıştırılır;
   `esdeger_denetim.py --logit <özgün> <bellek-dostu>` işlev ve sınır logitlerindeki en büyük farkı yazar, çıktı düzeyi de
   karşılaştırılır. Bulutta yalnızca 4 kısa şarkıda çıktı düzeyinde gösterilebildi (özgün dikkat uzun şarkıda belleğe
   sığmadı).
   (b) BHX_0044_cameraeye (bulutta bellek çakışmasıyla düştü) yeniden denenir; sonucu **bilgi** olarak yazılır, ara
   sonuçtaki "atıldı" kaydı değişmez.
4. All-In-One (kalan ~198 şarkı): NATTEN Windows'ta derlenmiyor; **WSL2 (Ubuntu)** içinde `a1_kur.sh` ve
   `a1_calistir.sh <iş> 0 2 …` / `… 1 2 …` (iş klasörü `/mnt/d/Lyraska-calisma/yapi-olcum/a1`). İşlemcide şarkı başına
   ~10 dk (bulutta 4 iş parçacığıyla ölçülen), 198 şarkı ~1,5 gün; CUDA'lı NATTEN ile çok daha kısa (**denenmedi**).
5. Değerlendirme: `yapi_olcum degerlendir` (her yöntem), `mireval_denetim.py` (fark 0 olmalı), `karsilastir.py`
   (aynı şarkılar), `esdeger_denetim.py` (yeni CPU çalıştırmasının ilk şarkıları buluttaki CPU çıktısıyla karşılaştırılır: platform
   farkı). Kesin karar §7 kuralıyla bu dosyaya ayrı bölüm olarak yazılır; ara kararla ayrılırsa kesin karar geçerlidir
   (§6.6).
