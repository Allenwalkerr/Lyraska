# S3c sonucu: sızıntıdan arınmış tını ölçümü (13 Kasım 2026)

Yöntem, veri, eşikler ve karar kuralı ölçümden önce yazıldı: [`S3C-ON-KAYIT.md`](S3C-ON-KAYIT.md), commit
**`fbfbcf2`** (commit 07:09:36 UTC, aynı komutla uzak dala gönderildi; bulut diskindeki dosyaların oluşma zamanları:
bölüm analizi `bolumler.jsonl` 07:39:45, ilk gömme dosyası `clap.jsonl` 07:43:36; sonuç commit'i 10:51). Ölçüm o commit'teki betiklerle ve
`tini_olcum` ile yapıldı; eşik, bölme, adaylar ve protokol değişmedi. Ön kayıtta olmayan her sayı aşağıda **"ön
kayıtsız, bilgi"** diye ayrıca işaretli ve karara girmedi.

## Kısa sonuç

- **GTZAN'daki %86,6 bu veride tekrarlanmadı** (farkın ne kadarının sızıntıdan geldiği ayrılamaz; aşağıda). Yeni (2023-06 sonrası) Jamendo parçalarında, sanatçıya göre
  bölmeyle CLAP **%66,7** (%95 GA 59,4–73,3; 8 tür, şans %12,5). Eşiği (%60) nokta tahminiyle geçiyor ama GA alt
  sınırı %60'ın altında (**sınırda kabul**) ve 4 adaylı Holm testini geçemiyor (p = 0,039 > 0,0125).
- **Diğer üç aday eşiği tutmadı:** PANNs %59,4, EffNet %49,4, MERT %47,2. GTZAN'da CLAP'e yakın olan EffNet ve
  MERT burada 17–19 puan geride.
- **Alt tür ölçütü (≥ %70) hiçbir adayda tutmadı:** CLAP %50,9 (GA 44,2–57,7; şans %7,9), EffNet %55,1. Kurala göre
  CLAP için **kısmi kabul**: tür düzeyinde yakınlık var, alt tür düzeyinde kanıtlanmadı (ön kayıtsız bilgi: tam
  kapsama pencereleriyle %62,0, yine %70'in altında).
- **Pencere tanımı sonucu değiştiriyor:** tam kapsama (`w1-tam`, şarkı başına ortalama 19,2 pencere) **%75,6**;
  ortadaki 30 sn %66,1. Kısaltılmış tanımların hiçbiri ön kayıttaki "yeterli" ölçütünü tutmadı → öneri **tam
  kapsama**.
- **fp16 (bütün ağırlıklar) ön kayıttaki ölçütü tutmadı:** isabet düşmedi ama tract'ta bir parçada kosinüs 0,9486
  (ölçüt ≥ 0,9999). Teşhis (ön kayıtsız): bozulmanın tamamı STFT/mel ön ucunun fp16'ya yuvarlanmasından; ön uç fp32
  kalınca (geri kalan fp16) 560 parçada en düşük kosinüs 0,9999953, tahminler birebir aynı, ~150 MB.
- **Ürün önerisi (önceden yazılı kural):** programa girebilenlerden kabul alan tek aday CLAP → **CLAP programa
  önerilir**; yerel paket (EffNet, MERT) kabul almadı → önerilmez. Ama tını teriminin ağırlığı yalnız ölçümle (S5 /
  M4b) belirlenir; sahibinin kütüphanesindeki alt tür ölçümü hâlâ gerekli.

## Veri ve tarih kanıtı

Seçim, kesim tarihleri ve elenen koleksiyonlar ön kayıtta ayrıntılı. Özet:

| Konu              | Değer                                                                                                                                                                                                                                |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Kaynak            | HF `amaai-lab/JamendoMaxCaps` commit `13090d78` meta verisi (Jamendo API alanları), ses parçanın kendi Jamendo `audiodownload` adresinden                                                                                            |
| Modellerin kesimi | CLAP 2023-04-08, EffNet dosyası 2023-05-16, MERT 2023-03-19, PANNs 2020-08-17 (HF/Zenodo/sunucu tarihleri) → **kesim 2023-05-31**                                                                                                    |
| Tarih kanıtı      | `releasedate` 2023-06-01 … 2024-01-06 **ve** Jamendo kimliği > 2034001 (bu meta veri dosyalarında kesimden önce tarihli bütün parçalardan sonra yüklendi)                                                                            |
| İndirme           | 710 / 710 parça (hata yok, 3,3 GB, yalnız bulut diskinde); SHA-256'lar [`s3c/sonuclar/mp3-sha256.tsv`](s3c/sonuclar/mp3-sha256.tsv)                                                                                                  |
| Ana set           | 8 tür × 70 = 560 parça, 331 sanatçı; sanatçıya göre bölme eğitim 241 / doğrulama 139 / **test 180** (tür başına 20–25)                                                                                                               |
| Alt tür seti      | 12 alt tür × 18 = 216 parça, 152 sanatçı; sanatçı dışarıda en yakın komşu                                                                                                                                                            |
| Sınırlar          | yalnız **enstrümantal**, çoğu bağımsız/kütüphane müziği; etiketler **sanatçının** girdiği etiketler; aynı kaydın 2023'ten önce başka platformda yayımlanmış olması dışlanamaz; sanatçı örtüşmesi için aşağıda "Sapmalar ve sınırlar" |
| Kopya denetimi    | farklı iki parça arasında CLAP ham kosinüsü ≥ 0,995 olan çift **yok** (farklı sanatçılar arasında en yüksek 0,941)                                                                                                                   |

Not: ana oturumun önerdiği Jamendo API yolu (`datebetween`, `tags`) `client_id` istiyor (anahtarsız istek "Invalid
Client Id" döndü). JamendoMaxCaps aynı API yanıtlarını sakladığı için anahtar gerekmedi; ses Jamendo'nun kendi
sunucusundan anahtarsız indi.

## Sonuç tablosu (ana set, test 180 parça; karar sütunu: Öklid)

| Aday                       | Lisans sınıfı | **A Öklid (k)**           | A kosinüs | B rastgele 10 kat | 4 başka bölme (Öklid)     | Alt tür komşu (şans %7,9) | Karar                          |
| -------------------------- | ------------- | ------------------------- | --------- | ----------------- | ------------------------- | ------------------------- | ------------------------------ |
| **P2 CLAP music_audioset** | programda     | **%66,7** (59,4–73,3) (3) | %69,4     | %70,2             | 66,9 · 71,4 · 65,2 · 72,6 | **%50,9** (44,2–57,7)     | **sınırda kabul, kısmi kabul** |
| P1 PANNs CNN14             | programda     | %59,4 (52,2–66,7) (21)    | %69,4     | %61,3             | 60,2 · 65,0 · 52,2 · 61,9 | %34,3 (27,7–41,2)         | red (59,4 < 60)                |
| Y1 Discogs-EffNet          | yerel paket   | %49,4 (42,2–56,7) (5)     | %65,0     | %61,4             | 52,4 · 64,1 · 50,7 · 57,1 | %55,1 (48,4–61,6)         | red                            |
| Y2 MERT-v1-95M, katman 7   | yerel paket   | %47,2 (40,0–54,4) (15)    | %56,7     | %49,8             | 41,6 · 51,0 · 44,3 · 53,6 | %39,4 (33,1–46,1)         | red                            |
| _S3 v1 (kendi vektörümüz)_ | programda     | _%33,3 (26,7–40,0) (9)_   | _%41,7_   | _%38,2_           | 33,7 · 32,0 · 35,3 · 39,3 | _%20,8_                   | –                              |
| _MFCC referansı_           | –             | _%35,0 (28,3–42,2) (15)_  | _%32,2_   | _%35,9_           | 30,7 · 36,4 · 32,3 · 31,6 | _%27,3_                   | –                              |

Parantez: %95 bootstrap GA (ana: parça, 10 000; alt tür: sanatçı kümeli). "4 başka bölme" ön kayıttaki
sağlamlık denetimi (`--tohum 1…4`, test 166–206 parça; yalnız bilgi). Ham çıktılar
[`s3c/sonuclar/`](s3c/sonuclar/): `d-*.txt` (`degerlendir`, yanlış tahmin edilen her test parçası dahil),
`k-*.txt` (`komsu`), `e-*.txt` (eşli), [`ozet.txt`](s3c/sonuclar/ozet.txt) (Holm ve GTZAN farkı). CLAP vektörleri
(4 anlamlı basamak; yuvarlanmışla bütün sayılar aynı çıktı):
[`jamendo-clap-w0.jsonl.gz`](s3c/sonuclar/jamendo-clap-w0.jsonl.gz) **ana tablonun** CLAP'i (WAV kesit,
`gomme_cikar.py`, %66,7; pencere betiğinin `w0-orta30`'u %66,1 ayrı ve depoda değil),
[`jamendo-clap-w1-tam.jsonl.gz`](s3c/sonuclar/jamendo-clap-w1-tam.jsonl.gz) pencere betiğinin `w1-tam`'ı (ana set).
Bunlar çoğu BY-NC-ND lisanslı parçaların gömmeleridir (ses değil, sesten geri üretilemez; yalnız ölçümün
yeniden üretimi için). Diğer adayların vektörleri depoya konmadı.

### Önceden yazılı karar kuralının uygulanması

1. **Kabul (nokta ≥ %60):** yalnız CLAP (%66,7). GA alt sınırı 59,4 → **sınırda kabul**. PANNs 59,4 (107/180;
   eşiğin 1 parça altında), EffNet ve MERT açıkça altında.
2. **Holm "eşiğin üstünde"** (tek yönlü kesin binom, H₀ ≤ 0,60, n = 180): CLAP 120/180 p = 0,039 (eşik 0,0125) →
   **dayanıklı değil**; Holm'un ilk basamağı geçilemediği için diğerleri de değil (PANNs p = 0,59, EffNet 0,998, MERT
   1,00). Yani CLAP'in kabulü 4 denemeye karşı sağlam değil. **Güç:** gerçek isabet %66,7 olsa bile n = 180'de Holm'un
   ilk basamağını (α = 0,0125, kritik 124/180) geçme olasılığı ~%29, tek test (α = 0,05, kritik 120/180) ~%54; %80
   güç için ~520 (α = 0,0125) ya da ~350 (α = 0,05) test parçası gerekir. "Holm'u geçemedi" "CLAP zayıf" demek
   değil; ters yönde de kanıt zayıf (tek test p = 0,039). 4 başka bölmenin dördünde de %65–73 çıkması (yalnız bilgi)
   sonucun **bölmenin seçimine karşı** sağlam olduğunu gösterir; bölmeler aynı 560 parçayı paylaştığı için örneklem
   şansına karşı değil. Ön kayıtsız bilgi: `w1-tam`'ın aynı 4 bölmesi 74,7 · 73,8 · 69,2 · 77,4.
3. **v1'e karşı eşli** (McNemar, Holm 4): CLAP +33,3 puan (eşli GA +24,4…+42,2; 75/15; p = 9,2·10⁻¹¹), PANNs +26,1
   (p = 2,3·10⁻⁸), MERT +13,9 (p = 1,9·10⁻³), EffNet +16,1 (p = 1,1·10⁻³): **dördü de anlamlı iyi**.
4. **Alt tür (≥ %70):** CLAP %50,9 → tutmadı → CLAP için **kısmi kabul**. Bilgi: alt türde EffNet − CLAP = +4,2
   (sanatçı kümeli eşli GA −4,1…+12,1; McNemar p = 0,36, anlamlı değil); CLAP − PANNs +16,7 (p = 3,4·10⁻⁵), CLAP −
   MERT +11,6 (p = 8,8·10⁻³).
5. **Ürün önerisi:** (1) programa girebilenlerden kabul alan yalnız CLAP → **CLAP önerilir**. (2) Yerel paket kabul
   almadı (EffNet − CLAP = −17,2 puan, p = 1,5·10⁻⁵; MERT − CLAP = −19,4, p = 1,6·10⁻⁵) → **yerel paket önerilmez**.
   Bilgi: CLAP − PANNs = +7,2 (eşli GA +0,6…+13,9; p = 0,053).

**Karar: S3c'de CLAP sınırda ve kısmi kabul.** S3b'nin önerisi (CLAP, programda) değişmiyor, ama gerekçesi
zayıfladı: "tür düzeyinde, yeni kayıtlarda %67 (tam kapsamayla %76)", alt türde %51.

## Tür başına isabet ve karışıklık (CLAP, A, Öklid)

| Tür        | CLAP `w0` | CLAP `w1-tam` | PANNs | EffNet | MERT | v1   | Test |
| ---------- | --------- | ------------- | ----- | ------ | ---- | ---- | ---- |
| ambient    | 0,70      | 0,78          | 0,57  | 0,74   | 0,52 | 0,30 | 23   |
| classical  | 0,80      | 0,95          | 0,70  | 0,65   | 0,60 | 0,70 | 20   |
| electronic | 0,68      | 0,91          | 0,68  | 0,45   | 0,05 | 0,41 | 22   |
| funk       | 0,52      | 0,67          | 0,62  | 0,29   | 0,81 | 0,43 | 21   |
| hiphop     | 0,74      | 0,87          | 0,61  | 0,74   | 0,57 | 0,00 | 23   |
| jazz       | 0,64      | 0,52          | 0,60  | 0,40   | 0,60 | 0,36 | 25   |
| rock       | 0,86      | 0,86          | 0,81  | 0,57   | 0,62 | 0,48 | 21   |
| world      | 0,44      | 0,56          | 0,24  | 0,16   | 0,08 | 0,08 | 25   |

CLAP `w0` karışıklığı (satır gerçek, sütun tahmin; funk rock electronic ambient classical hiphop jazz world):
funk → hiphop 5, electronic 3; world'ün 25 parçası 7 türe dağılıyor (yalnız 11'i doğru); jazz → ambient 3,
classical 3. "World" tek bir tını değil (Latin, Afrika, Orta Doğu, tribal perküsyon bir arada); en zor tür. Alt
türde en iyi hardrock 0,83, darkambient 0,67; en kötü futurebass 0,22, trap 0,33, symphonic 0,39 (neoclassical ile
karışıyor).

## GTZAN ile fark ("sızıntı payı" tahmini, yalnız betimleyici)

| Aday   | GTZAN A | Jamendo A | Δ (puan) | Δ şansa göre düzeltilmiş | "Fazla düşüş" (Δ − Δ_MFCC) |
| ------ | ------- | --------- | -------- | ------------------------ | -------------------------- |
| CLAP   | %86,6   | %66,7     | +19,9    | +23,2                    | +13,5                      |
| PANNs  | %77,9   | %59,4     | +18,5    | +21,8                    | +12,1                      |
| EffNet | %82,1   | %49,4     | +32,6    | +37,9                    | +26,2                      |
| MERT   | %80,3   | %47,2     | +33,1    | +38,5                    | +26,7                      |
| v1     | %48,6   | %33,3     | +15,3    | +19,1                    | +8,9                       |
| MFCC   | %41,4   | %35,0     | +6,4     | +9,2                     | 0                          |

Şansa göre düzeltme: (isabet − şans) / (1 − şans); GTZAN 10 tür, Jamendo 8 tür. **Okurken:** iki set türleri,
etiketleyeni (GTZAN tek kişi, Jamendo sanatçının kendisi), ses türü (Jamendo yalnız enstrümantal, çoğu kütüphane
müziği) ve kayıt dönemi bakımından farklı; düşüşün ne kadarı kayıt sızıntısından, ne kadarı verinin zorluğundan
geldiği bu ölçümle **ayrılamaz**. Gözlenen: önceden eğitilmemiş MFCC'nin düşüşü 6 puan, gömmelerinki 18–33 puan;
GTZAN'da en çok kazanan EffNet ve MERT en çok kaybediyor, CLAP ve PANNs (AudioSet'li) en az. Bu, "GTZAN sayıları
şişikti" yorumuyla **uyumlu**, kanıtı değil. Sıralama da değişti: GTZAN'da EffNet ve MERT CLAP'e 4–6 puan
yakındı; burada 17–19 puan geride.

## Pencere tanımı (CLAP, ana set, tam şarkı, int16 bir kez)

| Tanım          | Pencere/şarkı (ort · %90) | A Öklid (k)               | `w1-tam`'a göre eşli fark (GA) | McNemar p | Holm (4)         | Yeterli?          |
| -------------- | ------------------------- | ------------------------- | ------------------------------ | --------- | ---------------- | ----------------- |
| `w1-tam`       | 19,2 · 34                 | **%75,6** (68,9–81,7) (5) | –                              | –         | –                | başvuru           |
| `w3-rastgele3` | 3 · 3                     | %70,6 (63,9–77,2) (9)     | −5,0 (−9,4…−1,1); 3/12         | 0,035     | anlamlı değil    | hayır (−5,0 < −2) |
| `w2-bolum`     | 6,0 · 8                   | %69,4 (62,8–76,1) (3)     | −6,1 (−11,7…−0,6); 7/18        | 0,043     | anlamlı değil    | hayır (−6,1 < −2) |
| `w0-orta30`    | 3 · 3                     | %66,1 (58,9–73,3) (3)     | −9,4 (−15,6…−3,3); 8/25        | 0,0046    | **anlamlı kötü** | hayır             |
| `w4-orta1`     | 1 · 1                     | %62,8 (55,6–70,0) (5)     | −12,8 (−19,4…−6,1); 8/31       | 0,0003    | **anlamlı kötü** | hayır             |

Holm sırası: `w4` p = 2,9·10⁻⁴ < 0,0125 ve `w0` 4,6·10⁻³ < 0,0167 anlamlı; `w3` 0,035 > 0,025'te durur (`w2` de
anlamlı değil). Ön kayıttaki "yeterli" (fark ≥ −2 puan **ve** anlamlı kötü değil) hiçbir kısa tanımda yok →
**öneri `w1-tam`**. Notlar: `w2-bolum` 56 parçada (%10) şarkı haritası çıkmadığı için `w0`'a düştü (ritmi
olmayan ambient/klasik; bulutta ritim modeli kurulu değil, DSP vuruşları kullanıldı); 172 parçada 8'den çok bölüm
vardı. `w0-orta30` (mp3'ten doğrudan, bir nicemleme) ana tablodaki CLAP'le (WAV kesit, iki nicemleme) aynı sayıyı
verdi: %66,1 ↔ %66,7, eşli fark −0,6 (3/4 parça, p = 1,0): **tek nicemleme sonucu değiştirmiyor** (S3b'nin açık
notu).

**Ön kayıtsız, bilgi:** alt tür setinde `w1-tam` ile komşu oranı **%62,0** (aşağıda "Ek bilgiler"); %70'in yine altında.

### Hesap maliyeti (tract, tek çekirdek, 10 sn pencere)

Pencere süresi: S3b'de 0,58 sn; bu makinede (Intel Xeon 2,1 GHz) yeniden ölçüldü: **0,513 sn** (10 tekrarın ortancası,
`taskset -c 0`). Bu **yalnız ağın çalışmasıdır**: mp3/FLAC çözme ve 48 kHz'e çevirme dahil değil ve ölçülmedi (pencere betiğindeki şarkı başına ortanca 3,56 sn
yalnız bir şarkının bütün tekil pencerelerinin, beş tanım birlikte ~30 pencere, 4 iş parçacıklı PyTorch gömmesidir). Şarkı başına
pencere sayısı bu setten (ortalama süre 197 sn, ortanca 163 sn). 4 çekirdek sütunu **doğrusal ölçekleme
varsayımıdır** (ölçülmedi); hiçbir süre sahibinin Ryzen'inde ölçülmedi.

| Tanım               | Şarkı başına (0,58 / 0,513 sn) | 656 şarkı        | 40 000 şarkı, tek çekirdek       | 40 000 şarkı, 4 çekirdek (kaba) |
| ------------------- | ------------------------------ | ---------------- | -------------------------------- | ------------------------------- |
| `w4-orta1`          | 0,58 / 0,51 sn                 | 6 dk             | 6,4 / 5,7 saat                   | ~1,5 saat                       |
| `w0`, `w3` (3)      | 1,74 / 1,54 sn                 | 17–19 dk         | 19,3 / 17,1 saat                 | ~4,5 saat                       |
| `w2-bolum` (6,0)    | 3,48 / 3,08 sn                 | 34–38 dk         | 38,7 / 34,2 saat                 | ~9 saat                         |
| **`w1-tam` (19,2)** | **11,1 / 9,9 sn**              | **1,8–2,0 saat** | **124 / 110 saat (4,6–5,2 gün)** | **~28–31 saat**                 |

Sahibinin kütüphanesinde şarkılar bu setten uzunsa (4 dk ≈ 24 pencere) `w1-tam` orantılı artar. Bu, bir kerelik arka
plan analizi (yeni şarkı eklendikçe yalnız o şarkı); süreler sahibinin Ryzen'inde ölçülmeli. Ara yol için ölçüm
önerisi (yapılmadı): örtüşmesiz yerine örneklemeli tam kapsama (ör. her 20 sn'den bir pencere, ~10 pencere) ön
kayıtla `w1-tam`'a karşı sınanabilir.

## fp16

| Deneme                                                 | A Öklid (k)           | fp32'ye göre eşli             | PyTorch kosinüsü (560 parça)                           | tract kosinüsü (sentetik + 3)              | Boyut (ses kolu)  |
| ------------------------------------------------------ | --------------------- | ----------------------------- | ------------------------------------------------------ | ------------------------------------------ | ----------------- |
| fp32 (`w0`, bu betik)                                  | %66,1 (58,9–73,3) (3) | –                             | –                                                      | –                                          | 295,2 MB          |
| **fp16, bütün ağırlıklar (ön kayıttaki)**              | %68,3 (61,7–75,0) (7) | +2,2 (−3,3…+7,2); p = 0,54    | en düşük **0,697**, ortanca 0,99998; 184 parça < 0,999 | **0,9486** (j2034072), diğerleri ≥ 0,99999 | 147,9 MB          |
| _Karma: STFT/mel fp32, geri kalanı fp16 (ön kayıtsız)_ | _%66,1 (3)_           | _0,0; tahminler birebir aynı_ | _en düşük 0,9999953, ortanca 0,9999992_                | _≥ 0,9999969 (dördü)_                      | _~150 MB (hesap)_ |

- **Ön kayıttaki ölçüt:** (i) isabet en çok 1 puan düşük ✓, (ii) McNemar anlamlı değil ✓, (iii) tract kosinüsü ≥
  0,9999 ✗ → **fp16 (bütün ağırlıklar) red.** İsabetin düşmemesi yanıltıcı: gömme parçaların üçte birinde ciddi
  değişiyor (kosinüs 0,70'e kadar), yani komşuluklar değişiyor; aynı isabet farklı komşularla geliyor.
- **Teşhis (ön kayıtsız):** yalnız ön ucu (STFT'nin 2 × 513 × 1024 çekirdeği ve 513 × 64 mel matrisi) fp16'ya
  çevirmek bozulmanın tamamını veriyor (en kötü 3 parçada kosinüs 0,734 / 0,685 / 0,740, bütün ağırlıklarla aynı);
  bn0 ya da geri kalan ses kolu tek başına ≥ 0,999998. STFT çekirdeğinin fp16 hatası 2,4·10⁻⁴ (≈ −72 dB); olası
  açıklama (doğrulanmadı): bu hata boş bantlara (mp3'ün ~16 kHz üstü kesimi) sızıyor ve log-mel'de o bantları
  büyütüyor. GTZAN'da (22 kHz, 11 kHz üstü boş) ölçülmedi.
- **Öneri (2. parça için):** **karma saklama**: STFT/mel ön ucu fp32 (1,08 M sayı, 4,3 MB; zaten modelden bağımsız,
  analitik olarak da üretilebilir), geri kalan 72,6 M sayı fp16 → toplam ~150 MB (fp32 295 MB), hesap f32. Bu
  ön kayıtsız bulunduğu için 2. parçada ön kayıtla yeniden doğrulanır (aynı üç ölçüt, yeni ya da tüm set).
- tract fp32 ↔ PyTorch: en büyük fark ≤ 2,8·10⁻⁷, kosinüs 1,0000000 (4 girdi); ONNX SHA-256 **`ac692de2…e1e3de90`**,
  S3b'dekiyle bayt bayt aynı (başka makinede yeniden üretim doğrulandı).

## Etiket denetimi (50 parça; dinleyerek değil)

[`s3c/sonuclar/etiket-denetimi.jsonl`](s3c/sonuclar/etiket-denetimi.jsonl), sha256("s3c-denetim|parça") sırasıyla ilk 50.

| Kanıt                                | Sonuç                                                                                                                                                                |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| (a) meta verinin kendi içinde (elle) | **40 tutarlı, 8 şüpheli, 2 çelişkili** (%80 / %16 / %4)                                                                                                              |
| (b) sanatçı tutarlılığı              | sanatçının diğer parçalarında aynı üst türden etiket payı: ortanca 0,11, ortalama 0,29 (46 parça); ≤ 20 başka parçalı sanatçıda 0,38, > 20 parçalı 22 sanatçıda 0,18 |
| (c) AST (AudioSet etiketleyicisi)    | ilk tür sınıfı etiketle uyuşan **25/50**, ilk ikide 29/50                                                                                                            |

- **Şüpheli:** no. 3 (smoothjazz ama "Christmas Simphony", synth), 12 (electronic ama piyano + yaylı, "scary"), 17
  (ambient ama gitar + perküsyon), 18 (jazz ama flüt + obua), 28 ve 48 (aynı sanatçının "Stomp Corporate Percussion"
  stok perküsyonu "tribal/world"), 35 ("afro house" → world), 42 (poprock ama akustik gitar "old castle").
  **Çelişkili:** 38 (electronic ama adı "Optimistic Summer Pop", elektro gitar), 46 (jazz ama adı "Heart Type
  Beat": hip-hop altyapı terimi).
- (b) düşük çünkü sanatçıların çoğu **kütüphane müziği üreticisi** (6'sının 100'den çok başka parçası var) ve
  her parçayı ayrı türle etiketliyor; bu, sanatçı tutarlılığının bu sette etiket kalitesinin iyi bir ölçüsü
  olmadığını gösteriyor, etiketin yanlış olduğunu değil.
- (c) AST'nin kendisi bu müzikte zayıf bir yargıç: klasik/ambient'i çoğu zaman "New-age", lo-fi hip-hop'u
  "Electronic music" diyor. AST'ye göre uyuşmazlıkların çoğu bu iki türden.
- **Okuma:** etiketlerin ~%80'i kendi içinde tutarlı; ~%20'si şüpheli/çelişkili. Bu gürültü ana setteki isabetin
  tavanını düşürür (etiketler %80 doğruysa %100 isabet ölçülemez); %66,7'nin bir kısmı model değil etiket hatası.
  Ne kadarı olduğu dinlemeden söylenemez.

## Ek bilgiler (ön kayıtta yazılı, kararı değiştirmez)

- **MERT katmanı:** Jamendo doğrulamasında `dogrula` katman 6'yı seçerdi (6 ve 7 eşit %53,2, eşitlikte küçük
  numara); ön kayda göre katman 7 kullanıldı. [`s3c/sonuclar/mert-dogrula.txt`](s3c/sonuclar/mert-dogrula.txt).
- **Kosinüs:** EffNet'te Öklid'den 15,6, PANNs'te 10,0, MERT'te 9,5 puan iyi; CLAP'te 2,8. Ana ölçü Öklid
  (S3'ten beri değişmez); ürünün uzaklığı CLAP için Öklid'le sorun değil.
- **Alt tür, `w1-tam` (ön kayıtsız; ana sette olmayan 150 alt tür parçası aynı `pencere_clap.py` ile, seçimin bu
  parçalara "ana" işareti konmuş bir kopyasıyla işlendi):** sanatçı dışarıda komşu **%62,0** (sanatçı kümeli GA
  55,8–68,3), aynı yoldan `w0` %50,9; eşli fark +11,1 (GA +4,5…+17,7; 41/17; McNemar p = 2,2·10⁻³). Ön kayıtlı
  ölçüm değil; %70'e yine ulaşmıyor. [`s3c/sonuclar/k-alt-w1-bilgi.txt`](s3c/sonuclar/k-alt-w1-bilgi.txt).

## Sapmalar ve sınırlar

- Oturum bir kez kesildi (bulut çalışanı yeniden başladı; fp16 teşhisinden sonra). Bütün ara dosyalar diskteydi;
  hiçbir ölçüm yeniden başlatılmadı ya da tekrarlanmadı.
- `etiket_denetimi.py` ön kayıt commit'inden sonra değişmedi; `s3c_ozet.py` (yalnız çıktıları birleştiren özet)
  ölçümden sonra eklendi.
- Pencere karşılaştırması yalnız CLAP'te ve yalnız ana sette; diğer adaylar ve alt tür seti `w0`'la ölçüldü.
- **Sanatçı örtüşmesi (inceleme sonrası, ön kayıtsız):** MTG-Jamendo'nun `raw_30s.tsv`'si (55 701 parça; GitHub
  `MTG/mtg-jamendo-dataset`, `ARTIST_ID` Jamendo'nun sanatçı kimliği) ile karşılaştırıldı: ana setin 331 sanatçısından
  **54'ü** (%16) MTG-Jamendo'da da var; ana sette 78, testte **27** parça; alt tür setinde 26 sanatçı, 34 parça. Parçalar
  2023-06 sonrası olduğundan MTG-Jamendo'da (2019) değil, ama aynı sanatçının eski parçaları eğitim verisinde olabilir.
  MERT-v1'in ve CLAP'in müzik eğitim verisinde MTG-Jamendo'nun olup olmadığı **belirsiz** (yayımlanmadı). CLAP `w0`:
  örtüşen sanatçıların test parçaları 20/27 = %74,1, diğerleri 100/153 = %65,4; `w1-tam` 21/27 = %77,8 ve 115/153 =
  %75,2. Örtüşmeyenlerde de eşik (%60) ve pencere sonucu aynı kalıyor → **karar değişmiyor**.
- Ölçülmeyenler: sözlü şarkılar (set enstrümantal), sahibinin kütüphanesi (Türkçe, anime vb.), Ryzen hızı,
  44,1/48 kHz FLAC kaynak (burada mp3), ritim modeliyle bölümler, seçicide tını ağırlığı.

## Öneri ve sonraki adımlar

1. **Tını vektörü: CLAP kalır** (programda, CC0). Ama "kanıtlanmış tını yakınlığı" değil, "yeni kayıtlarda tür
   düzeyinde sınırda kabul" düzeyinde: seçicide tını teriminin ağırlığı **küçük başlatılıp S5 kör testiyle**
   belirlenmeli; tek başına sıralama ölçütü olmamalı.
2. **2. parçanın pencere tanımı: `w1-tam`** (örtüşmesiz bütün 10 sn pencereler, ortalama). Maliyet bir kerelik
   arka plan işi (40 000 şarkıda tek çekirdek ~4,6–5,2 gün; yeni şarkı başına ~10–11 sn).
3. **Ağırlık saklama: karma fp16** (STFT/mel fp32), ~150 MB; 2. parçada ön kayıtla doğrulanır. fp16'nın tamamı
   önerilmez.
4. **Sahibinin kütüphanesinde alt tür ölçümü** (planın ideali, 100 şarkı) hâlâ gerekli: burada alt tür %51 çıktı;
   gerçek kütüphane sözlü ve daha çeşitli.
5. Yerel paket (EffNet, MERT) önerilmez; harmanlama ancak yeni veriyle ön kayıtla.
