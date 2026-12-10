# MUSDB18-HQ, ikinci tur: SCNet XL IHF, BS-RoFormer ve harman — ön kayıt (10 Aralık 2026)

Bu belge **ölçümden önce** yazıldı ve ayrı bir commit'le depoya girdi. Adaylar, set, ölçü, istatistik, karar kuralı ve
tutarlılık denetimi sonradan değiştirilmez; sapma olursa sonuç belgesinde (`SONUC-2.md`) "Sapmalar" başlığıyla,
nedeniyle yazılır. Ses dosyaları ve model ağırlıkları depoya girmez (yalnızca sayılar, betikler, JSONL, SHA-256).

Bu yazıldığında hiçbir aday MUSDB şarkısında çalıştırılmamıştı. Yalnızca hız için iki deneme yapıldı (sentetik gürültü,
SDR'si ölçülmedi; §6).

## 1. Soru

`README.md`'deki 7 Kasım ölçümü yalnızca HTDemucs'u kapsıyor. Sıradaki iş (README "Sırada" 1; `FUZYON-DENETIMI.md` §5
sıra 2): alanın güncel en iyi açık ağırlıklarından ikisi ve üçünün harmanı aynı düzenekte HTDemucs'u geçiyor mu? Davul kökü
ayrıca önemli: Görsel Yönetmen ve davul paketi (HTDemucs + ADTOF zinciri, `davul-olcum/FUZYON-SONUC.md`) onu kullanıyor.

## 2. Adaylar

Lisans eleme ölçütü değildir (CLAUDE.md "Lisans yüzünden kalite kısılmaz"); hepsi yalnızca sahibinin bilgisayarında, yerel
pakette düşünülür. Kod: ZFTurbo/Music-Source-Separation-Training (MIT), commit `0c0ab10441bface6ec9668fa4a1fda2d85ce1627`
(9 Aralık 2026). Ağırlıkların adresleri o commit'teki `docs/pretrained_models.md`'den.

| Ad  | Aday                                     | Dosya ve adres                                                                                                                          | SHA-256                                                            |
| --- | ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| A   | HTDemucs (taban)                         | `955717e8-8726e21a.th`, https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/955717e8-8726e21a.th (demucs 4.0.1 `htdemucs`)         | `8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4` |
| B   | SCNet XL IHF                             | `model_scnet_ep_36_sdr_10.0891.ckpt`, https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.15/…           | `ac25975f0f5704f3d1a3c3c251505b7a0f417a22eafe82773440ee4f7e14b74f` |
|     | yapılandırması                           | `config_musdb18_scnet_xl_more_wide_v5.yaml` (aynı sürüm)                                                                                | `54ddcb8aeeae85c8d0e148741e7d87b0fbd38bd21cffa5d59ba124fe1e672f40` |
| C   | BS-RoFormer (dim 384, derinlik 8)        | `model_bs_roformer_ep_17_sdr_9.6568.ckpt`, https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.12/…      | `3e9daecd70aaed5b5a0d1f861cc4d77eaa45afb3fc6301b1cf32c1be0f5868fb` |
|     | yapılandırması                           | `config_bs_roformer_384_8_2_485100.yaml` (aynı sürüm)                                                                                   | `d8afb980318d0c08b9c2e24a7adc00d4f3150320c127a7e4de861800d1321939` |
| D   | Harman: ortalama                         | A, B, C'nin kök başına dalga ortalaması (eşit ağırlık, örnek örnek)                                                                     | –                                                                  |
| E   | Harman: kök başına en iyi model          | her kök için A, B, C'den biri; seçim **birini dışarıda bırak**: şarkı _i_ için, öbür şarkılarda o kökte ortalama SDR'si en yüksek model | –                                                                  |
| D2  | Harman: B ve C ortalaması (yalnız bilgi) | hükme girmez                                                                                                                            | –                                                                  |
| E\* | Kâhin kök seçimi (yalnız bilgi)          | kök başına seçim bütün test şarkılarına bakarak (test sızıntılı); hükme girmez                                                          | –                                                                  |

**BS-RoFormer'ın seçimi:** depodaki tabloda dört kökü (vokal, davul, bas, diğer) birlikte veren tek BS-RoFormer ağırlığı
bu (`Multi-stem models (MUSDB18HQ)` bölümü, "MUSDB test avg: 9.65 (bass: 8.48, drums: 11.61 vocals: 11.08 other: 7.44)").
Öbür BS-RoFormer'lar (viperx `ep_317`, `ep_937`) yalnızca vokal / diğer verir. Bu yüzden "en iyi 4 kök" seçimi
tektir; seçenek yok.

**Çalıştırma** ([`ayir_model.py`](ayir_model.py)): A, Demucs 4.0.1 CLI'nin varsayılan yolu (karışımı normalleme,
`shifts=1`, `overlap=0.25`, `split=True`), rastgele kaydırma `random.seed(0)` ile tohumlu (7 Kasım ölçümü tohumsuzdu).
B ve C, MSST'nin `inference.py` yolu: `get_model_from_config`, `utils.model_utils.demix`, yapılandırmanın `chunk_size`
(485 100), `num_overlap` (B 4, C 2), `batch_size`, `normalize` (ikisinde de yok), TTA yok. Hepsi CPU'da float32
(yayımlanmış sonuçlar büyük olasılıkla GPU'da karışık hassasiyetle; fark beklenmiyor ama kısıt olarak yazılır). Çıktılar
float32 WAV, kırpma yok. Torch 2.6.0+cpu, `nice -n 19`.

## 3. Set

- MUSDB18-HQ test bölümü, 50 şarkı (Zenodo 3338373; şarkı şarkı [`uzak_zip.py`](uzak_zip.py)). Şarkı adları bayt
  sırasıyla (`LC_ALL=C sort`) dizilir; liste SHA-256'sı `8829ddf4c7015dee5290b6e4b093bb4cb4d941d1ab15fae8c0b41e7c20a7f9a0`
  (adlar satır satır, sonda satır sonu). İlk üçü: AM Contra - Heart Peripheral, Al James - Schoolboy Facination,
  Angels In Amplifiers - I'm Alright.
- **Kesit (alt küme kuralı, §6'daki hız yüzünden):** her şarkının ortasından **30 sn**: başlangıç örneği
  `n // 2 − 661 500` (n karışımın örnek sayısı), uzunluk 1 323 000 örnek. Karışım ve dört referans kök aynı kesitle kesilir;
  her model yalnızca bu kesiti görür (kesitin dışından bağlam yok, her model kendi kenar işlemini yapar; bütün adaylar için
  aynı).
- **Zaman sınırlı durma:** şarkılar yukarıdaki sırayla işlenir. Ana çalıştırma başladıktan **10 saat** sonra yeni şarkı
  başlatılmaz; o ana kadar bütün adayları ölçülmüş şarkılar setin kendisidir. Durma kuralı yalnızca saate bağlı (sonuçlara
  bakılmaz). Set 50'den küçük kalırsa sonuçta yazılır.
- İlk iki şarkı süre ölçümü içindir (§6) ve setin parçasıdır; onların SDR'sine, set bitmeden bakılmaz.

## 4. Ölçü

- **BSS Eval v4**, museval 0.4.1, SiSEC 2018 ayarı (1 sn pencere, adım 1 sn), [`sarki_olc.py`](sarki_olc.py) değişmeden.
  Şarkı başına kök SDR'si = pencerelerin ortancası (NaN'lar atlanır). museval v4'te bir kökün SDR'si yalnızca o kökün
  tahmini ve referanslarıyla hesaplanır; bu yüzden E'nin kök değerleri, seçilen modelin aynı kökteki değerinin aynısıdır
  (ayrıca çalıştırılmaz).
- **Birincil ölçüt:** şarkı başına dört kökün SDR ortalaması ("4 kök ortalaması"). Şarkılar arasında **ortanca** (SiSEC
  geleneği) ve **ortalama** ikisi de raporlanır; karar eşli farkların ortalamasına göre (§5).
- **Davul kökü:** aynı yöntemle ayrı bir aile (§5).
- **Ek ölçü (tutarlılık için):** ZFTurbo'nun `utils/metrics.py` `sdr` tanımı ("global SDR": bütün kesit ve kanallar
  üstünde `10·log10(Σref² / Σ(ref−tahmin)²)`, eps 1e-8), kök başına şarkılar arası ortalama.
- SIR ve SAR kaydedilir, karara girmez.

## 5. İstatistik ve karar kuralı

- Her karşılaştırma eşli: aynı şarkılarda iki adayın farkı.
- **%95 güven aralığı:** şarkılar üzerinde eşli bootstrap, ortalama farkın yüzdelik aralığı, 10 000 yeniden örnek,
  tohum 20261210 (numpy `default_rng`).
- **Wilcoxon** işaretli sıra testi, iki yönlü (scipy `wilcoxon`, `zero_method="wilcox"`).
- **Holm** düzeltmesi her aile içinde (α = 0,05).
- **S** = A, B, C arasında 4 kök ortalamasının şarkılar arası ortalaması en yüksek olan (tek model şampiyonu);
  **S_d** = davulda aynısı.
- **Aile 1 (birincil, 4 kök ortalaması):** B − A, C − A, D − S, E − S. (S, A ise D − A ve E − A.)
- **Aile 2 (davul SDR'si):** B − A, C − A, D − S_d, E − S_d.
- **"X, Y'den iyi"** ancak üçü birden tutarsa: ortalama fark ≥ **+0,20 dB**, bootstrap GA'nın alt sınırı > 0, Holm
  sonrası Wilcoxon p < 0,05. Tutmazsa "iyi olduğu gösterilemedi".
- **Hüküm (genel):** D ya da E, S'den iyiyse kazanan ikisinden ortalaması yüksek olan harmandır; değilse kazanan S'dir
  (S, A değilse ve B − A ya da C − A kuralı tutmuyorsa "HTDemucs'tan iyi olduğu gösterilemedi" diye yazılır, sıralama
  bilgi olarak verilir).
- **Hüküm (davul):** aynı kural aile 2'yle; "davul kökü için önerilen kaynak".
- D2 ve E\* yalnızca bilgi; kurala girmez. Vokal, bas, diğer kök tabloları bilgi.

## 6. Hız ve alt küme gerekçesi (ölçümden önce, sentetik girişle)

Bu makinede (4 çekirdek, 15 GB, GPU yok), 4 iş parçacığı, `nice -n 19`, 11 sn'lik (485 100 örnek) tek parça, rastgele
gürültü: B'nin ileri geçişi ~26 sn, C'ninki ~35 sn. Yapılandırmaların örtüşmesiyle (B 4 kat, C 2 kat) ve kenar dolgusuyla
B ≈ sesin ~10 katı, C ≈ ~6,5 katı, A ≈ 0,85 katı (30 sn gürültüde 25,6 sn). MUSDB testi 3,46 saat ses: tam şarkılarla yalnız
ayırma ~60 saat sürerdi. Görevin sınırı ~10 saat. Bu yüzden §3'teki kesit kuralı: 30 sn × 50 şarkı ≈ 25 dk ses; kenar
dolgusuyla şarkı başına tahmini ~12–13 dk, 50 şarkı ~10–11 saat; durma kuralı aşmayı keser. Sabit sıra ve saat sınırı
sonuçtan bağımsızdır. Kesitle şarkı sayısını korumak, ilk N tam şarkıdan (~9 şarkı) istatistik için daha güçlü seçildi.

Ana çalıştırmadan önce ilk iki şarkıyla gerçek süre ölçülür ve sonuçta yazılır (kural değişmez).

## 7. Yayımlanmış sonuçla tutarlılık denetimi

Birincil kaynaklar (10 Aralık 2026'da okundu):

- **ZFTurbo tablosu** (`docs/pretrained_models.md`, commit yukarıda; ölçü `utils/metrics.py` `sdr`, `valid.py`'de
  şarkılar arası ortalama; tam şarkı): B "MUSDB test avg: 10.08 (bass: 9.23, drums: 11.81 vocals: 11.42 other: 7.88)";
  C "9.65 (bass: 8.48, drums: 11.61 vocals: 11.08 other: 7.44)".
- **HTDemucs** (Rouard ve ark., arXiv 2211.08553, Tablo 1; README'de alıntılandı): davul 10,05, bas 9,78, diğer 6,42,
  vokal 8,93 (museval, tam şarkı). Kendi 7 Kasım ölçümümüz: 10,07 / 9,76 / 6,46 / 8,89 (ortanca).
- **SCNet makalesi** (Tong ve ark., arXiv 2401.13276, Tablo 2, museval, ek verisiz): SCNet 9,00 (davul 10,51, bas 8,82,
  diğer 6,76, vokal 9,89), SCNet-large 9,69. **Başka ağırlıklar** (XL IHF, ZFTurbo'nun eğitimi); yalnız bilgi.
- **BS-RoFormer makalesi** (Lu ve ark., arXiv 2309.02612, Tablo 2, "median SDR across the median SDRs over all 1 second
  chunks"): L=6, OA, yalnız MUSDB18HQ ile 9,80 ortalama. **Başka ağırlıklar** (ByteDance; burada L=8, ZFTurbo); yalnız bilgi.

Denetimler (kesit kuralı yüzünden tam şarkı sayılarıyla bire bir değil; toleranslar buna göre geniş):

- **T1:** B ve C'nin global SDR'si (kesitlerde, kök başına ortalama) ZFTurbo tablosuna her kökte **±1,0 dB** içinde ve
  dört kök ortalamasında B > C sırası yayımlanmışla aynı.
- **T2:** A'nın kesit ortancaları, aynı şarkılarda 7 Kasım tam şarkı ortancalarına her kökte ±1,0 dB içinde (kesit etkisi
  bilgisi; düzeneğin bozulmadığını gösterir).
- Tutmazsa sonuçta "tutarsız" diye yazılır, nedeni aranır; hüküm yine raporlanır ama işaretlenir.

## 8. Akış ve dosyalar

- [`ayir_model.py`](ayir_model.py) (ayırma), [`harman_set.sh`](harman_set.sh) (çıkar → kesit → A, B, C → D, D2 →
  museval + global SDR → JSONL → sesleri sil; kaldığı yerden sürer), [`harman_analiz.py`](harman_analiz.py) (§5).
- Şarkı başına satırlar: `harman-2026-12-10.jsonl` (her satır bir şarkı, bütün adayların kök değerleri ve süreler).
- Ayrılmış sesler ölçümden hemen sonra silinir; `df -h /` 5 GB'ın altına düşerse durulur.
