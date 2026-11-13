# Yapı karnesi: ön kayıt (ölçümden önce yazıldı, 13 Kasım 2026)

Bu dosya ölçümden **önce** ayrı commit'le depoya girer; set, ölçüler, adaylar, eşikler ve karar kuralları sonradan
değiştirilmez. Sonuç ayrı dosyaya (`SONUC.md`) yazılır. Ölçüm öncesinde hiçbir yöntem ölçüm setinde çalıştırılmadı:
değerlendirici yalnızca elle kurulmuş ve rastgele üretilmiş aralıklarla (`mireval_vektor.py`), adayların hızı yalnızca
kümenin dışındaki sentetik bir sesle (210 sn, ton + pembe gürültü) denendi.

Bu iş ürün koduna dokunmaz: `analysis/structure.rs`'in hiçbir sabiti sonuca bakılarak değiştirilmez. Çıkan öneri ürüne
başka bir işte, kendi ölçümüyle girer. Ses ve model ağırlıkları depoya girmez (yalnızca bulut makinesinin diskinde).

## 1. Neyi ölçüyoruz

Lyraska'nın yapısı `SongMap` (`analysis/structure.rs`): ölçü başına özelliklerle (32 bant seviyesi, ses yüksekliği, bas)
Foote yeniliği (dama tahtası çekirdeği, yarı genişlik 4 ölçü, en kısa bölüm 4 ölçü) → **bölüm sınırları**; bölümlerin
ortalama özelliğinden açgözlü kümeleme → **bölüm etiketi** (0, 1, 2…: "benzer bölüm aynı etiket"; işlev adı yok);
ayrıca **droplar** ve güvenleri.

Alanın ölçüleriyle karşılığı:

| Lyraska çıktısı                 | Standart ölçü (mir_eval 0.8.2, msaf 0.1.80)                           | Bu karnede                                       |
| ------------------------------- | --------------------------------------------------------------------- | ------------------------------------------------ |
| Bölüm sınırları                 | `segment.detection` hit rate F: **HR.5F** (±0,5 sn), **HR3F** (±3 sn) | **birincil** (kabul)                             |
| Bölüm etiketi (kümeleme)        | `segment.pairwise` (**PWF**), `segment.nce` (**Sf**; So, Su)          | **birincil** (kabul)                             |
| İşlev adı (intro/verse/chorus…) | ACC (SongFormer `calc_acc`: etiketi doğru zaman payı)                 | **uygulanmaz** (Lyraska vermez); adaylarda bilgi |
| Drop                            | Standart set ve ölçü yok                                              | bilgi (aşağıda §8)                               |

Ölçülen iki yol:

- **`lyraska-modelli` (birincil):** kurulumdaki yol. Ritim modeli (Beat This small0, `scripts/ritim-modeli.sh` ile
  üretilen, `rhythm_net::MODEL_SHA256` denetimli ONNX) vuruşları ve ölçüyü verir; bölümler ölçü başlarından kurulur.
  Test sürümü ve CI kurulumu modeli içerir (`tauri.ritim.conf.json`).
- **`lyraska` (bilgi):** model yokken çalışan yol (aynı kod, modelsiz vuruş ve ölçü).

Her şarkı programın kendi analiziyle açılır: `Decoder::open` → `spectrogram::analyze_source_with` (şarkı açılınca çalışan
hattın aynısı; ritim modeli iki iş parçacığıyla, `ritim_olcum` gibi) → `Spectrogram::song_map()`. Tahmin:
`[(bölüm başı, "L<etiket>"), …, (son bölümün sonu, "end")]`. Harita çıkmazsa (vuruş < 8) program bölüm göstermez: bütün
şarkı tek bölüm sayılır (cezalı, atılmaz).

## 2. Veri

**SongFormBench** (Hao, Yuan ve ark., "SongFormer: Scaling Music Structure Analysis with Heterogeneous Supervision",
arXiv 2510.02797, PDF okundu): Hugging Face `ASLP-lab/SongFormBench`, commit `acd574ecbf66`, etiketler **CC BY 4.0**.
`data/SongFormBench.jsonl` SHA-256 `a58ee640…5668bce`. Sesler aynı depodan, her dosya LFS SHA-256'sıyla denetlendi
(300/300).

- **BHX** (birincil, kabul): HarmonixSet'ten 200 şarkı; etiketler uzmanlarca yeniden düzeltilmiş (makale §III-B).
  Etiket 8 sınıf (intro, verse, pre-chorus, chorus, bridge, inst, outro, silence); değerlendirmede `pre-chorus` →
  `verse` (resmî betiğin `--prechorus2what verse`'ü, yayımlanmış sayıların kuralı).
- **BC** (ikincil, bilgi + adayların genelleme denetimi): 100 Çince pop şarkısı.

**Ses notu.** HarmonixSet'in sesi dağıtılmaz (yalnızca mel spektrogram ve YouTube adresi; Harmonix README). BHX sesleri
22 050 Hz mono WAV; SongFormBench README'si bunları resmî Harmonix mel'lerinden BigVGAN ile yeniden üretme yolunu
veriyor. Seslerin **mel'den üretilmiş (vocoder) olması büyük olasılık; doğrulanamadı**. Bütün yöntemler aynı sesi alır;
ama Lyraska'nın 32 bandının 11 kHz'in üstü boştur ve özellikleri tam bant için tasarlanmıştır: sonuç bu kısıtla
yorumlanır. BC sesleri MP3 (kaynağı yazmıyor).

**Kullanılmayan setler (neden):** tam HarmonixSet (ses YouTube'dan indirilmeli; bu işte indirme yapılmaz), SALAMI
(etiket açık; sesin yalnızca Internet Archive kısmı açık, ölçeği bu işin bütçesini aşar), RWC-Pop (ses satın alınır),
Beatles/Isophonics (ticari ses).

**Eğitim sızıntısı:**

- SongFormer: BHX ve BC eğitimde yok (makale §III-B: "audio fingerprint comparison … no overlap").
- All-In-One: HarmonixSet'in 912 şarkısıyla 8 katlı çapraz doğrulama; varsayılan `harmonix-all` 8 katın birleşimi,
  yani **BHX'in her şarkısını 8 modelin 6'sı eğitimde gördü**. BHX'te ayrıca "kat dışı" çalıştırma yapılır: şarkının
  test katındaki tek model (allin1 `HarmonixDataset`: kat = sıralı 912 kimlikte sıra mod 8; yazarların 912 dosyanın
  hepsine sahip olduğu **varsayımdır**, doğrulanamadı). BC'de All-In-One temizdir.

## 3. Ölçüler ve değerlendirici

Ölçüler SongFormer'ın resmî betiğinin (`evaluation/eval_infer_results.py`, Hugging Face Space `ASLP-lab/SongFormer`
commit `e5665266`) yaptığının aynısıdır: msaf `eval.compute_results(ann, est, bins=11, weight=0.58)` ve `cal_acc`.

- **HR.5F, HR3F:** `mir_eval.segment.detection(window, trim=False)` (yayımlanmış sayılar böyle). Kırpılmış hâli
  (`trim=True`; ilk ve son sınır atılır, bu sınırlar her yöntemde bedava isabettir) bilgi olarak yazılır. HR.5P ve
  HR.5R bilgi.
- **PWF** (`segment.pairwise`, 0,1 sn kare), **Sf** (`segment.nce`, `marginal=False`; So ve Su bilgi). İkisi de etiketi
  yalnızca bölümleme olarak okur (adın kendisi önemsizdir), bu yüzden Lyraska'nın kümeleme etiketine uygulanır.
- **ACC** (adaylarda bilgi): `cal_acc`, 3 basamağa yuvarlanmış zamanlarla.
- Resmî betik hata veren şarkıyı (ör. süresi 0 olan bölüm) atlar; burada da atılır ve sayısı yazılır.
- Şarkı ortalaması; şarkı üzerinden 10 000 tekrarlı yüzdelik bootstrap %95 GA (tohum 20261113).

**Değerlendirici:** `src-tauri/examples/yapi_olcum.rs degerlendir` (Rust). mir_eval / msaf / `cal_acc` ile birebir
aynılık iki yoldan gösterilir:

1. Birim testi `olculer_mir_eval_ve_msaf_ile_ayni`: 46 durumda (6 elle kurulmuş: tam pencere sınırı, ön nakarat,
   kısa/uzun tahmin, açgözlü eşleştirmenin yanıldığı düzen, mir_eval'in reddettiği sıfır süreli bölüm; 40 tohumlu
   rastgele) 19 ölçünün hepsi resmî kodun çıktısıyla |fark| < 10⁻⁹. Beklenen değerler `mireval_vektor.py` ile resmî
   kodla üretilir ve testte sabittir.
2. `mireval_denetim.py`: ölçümden sonra her yöntemin her şarkısını resmî fonksiyonlarla yeniden hesaplar ve aracın
   yazdığıyla karşılaştırır (en büyük fark yazılır; 10⁻⁹'u aşan şarkı sayısı 0 olmalı).

## 4. Adaylar (resmî kodla)

| Aday           | Kod / ağırlık                                                                                                                                                                                                                                                                             | Çalıştırma                                                                                                                                                                                                                                                                                                                                 | Çıktının çevrilmesi                                                               |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------- |
| **SongFormer** | Kod CC BY 4.0 (README "Our code is released under CC-BY-4.0"); SongFormer ağırlığı CC BY 4.0 (HF model kartı); MuQ-large-msd-iter ağırlığı **CC BY-NC 4.0** (MuQ `LICENSE_weights`, HF kartı), MuQ kodu MIT; MusicFM-MSD ağırlığı MIT (HF `minzwon/MusicFM` kartı), kodu MIT + Apache-2.0 | Space `e5665266`'nın `infer/infer.py`'si; **tek değişiklik** aygıt (`cuda` → `cpu`; `songformer_olc.py`), pencere 420 sn, kural tabanlı son işlem açık (varsayılan); ağırlıklar `ckpts/md5sum.txt` ile denetlendi                                                                                                                          | Çıktının 8 sınıfı aynen (`pre-chorus` → `verse` değerlendirmede)                  |
| **All-In-One** | Kod MIT (allin1 1.1.0, PyPI); ağırlık MIT (HF `taejunkim/allinone` kartı, `379e5fd0`); girdisi Demucs `htdemucs` ile ayrılmış 4 ses: Demucs kodu MIT, **ağırlığın lisansı belli değil** (Demucs README; MUSDB araştırma şartı)                                                            | `allin1.analyze` varsayılanı (`harmonix-all`); BHX'te ek olarak kat dışı tek model. Demucs ağırlığı `dl.fbaipublicfiles.com`'dan (bu ortamdan kapalı) değil, HF aynası `anchor-flux/demucs-htdemucs`'tan; SHA-256 öneki `8726e21a` Demucs'un kendi adlandırmasıyla (`955717e8-8726e21a.th`) ve indirirken yaptığı önek denetimiyle aynıdır | SongFormer makalesinin kuralı: `start`/`end` → `silence`, `break`/`solo` → `inst` |

**Çalışma ortamı (hesabı değiştirmeyen uyumluluk düzeltmeleri):** SongFormer: Python 3.11, torch 2.4.0, Space'in
`requirements.txt` sürümleri (eğitim/arayüz paketleri hariç), msaf için `scipy.inf = np.inf` (resmî `infer.py`'nin
kendi yaması). All-In-One: torch 2.5.1 (CPU), natten 0.17.5 kaynaktan derlendi (CPU; `natten/utils/testing.py`'de
yalnızca GPU'ya ait Triton bayrağı `torch.cuda.is_available()` ile korunur: aygıtsız makinede içe aktarma hatası
verir), madmom 0.16.1 (PyPI; Python 3.11 için tek satır `collections` → `collections.abc`), numpy 1.23.5, scipy 1.10.1,
librosa 0.10.1, demucs 4.0.1.

Yayımlanmış sayılar (SongFormer makalesi Tablo II; aynı set, aynı betik) **yeniden üretme denetimi** içindir (bilgi):
SongFormer BHX HR.5F 0,696–0,703 / HR3F 0,780–0,784 (yayımlanan ağırlığın Tablo II'nin hangi satırı olduğu yazmıyor),
BC 0,675–0,690 / 0,851–0,856; All-In-One BHX 0,596 / 0,730, BC 0,563 / 0,771. Ölçülen nokta tahmini yayımlanmış aralığa
**±0,03** içindeyse "yeniden üretildi", değilse fark ve olası nedeni yazılır (ses farkı, CPU, sızıntı).

## 5. Kabul (Lyraska, `lyraska-modelli`, BHX, nokta tahmini)

Eşik, Lyraska'nın sınıfındaki (öğrenmesiz yenilik + kümeleme, kestirilmiş vuruşla) yöntemin bu veri ailesinde
yayımlanmış sonucudur: HarmonixSet makalesi (Nieto ve ark., ISMIR 2019, §4.3, PDF okundu) MSAF'ın "en iyi çalışan"
iki yöntemini kullanır: sınır için **Structural Features** (Serrà 2014), etiket için **2D-FMC**, CQT, MSAF varsayılanları;
şarkı başına sonuçlar depoda (`urinieto/harmonixset` `results/segmentation/korz_beats.csv`, Korzeniowski vuruşları:
gerçek kullanımdaki gibi kestirilmiş vuruş). 912 şarkının ortalaması (CSV'den hesaplandı):

| Ölçü  | Eşik (MSAF SF + 2D-FMC, Korzeniowski vuruşu, Harmonix 912) | Aynı CSV'de BHX'in 200 şarkısı (bilgi) |
| ----- | ---------------------------------------------------------- | -------------------------------------- |
| HR.5F | **0,264**                                                  | 0,286                                  |
| HR3F  | **0,599**                                                  | 0,607                                  |
| PWF   | **0,549**                                                  | 0,548                                  |
| Sf    | **0,589**                                                  | 0,589                                  |

(Eşikler 912 şarkıdan alınır, 200'lük alt küme sayısından değil: alt küme seçimi sonuca bakılmadan yapılmış olsa da
yayımlanmış ölçü bütün settir. CSV'nin özgün etiketleri ve özgün sesi kullandığı, BHX'in ise düzeltilmiş etiket ve
büyük olasılıkla mel'den üretilmiş ses kullandığı not edilir.)

- **Sınır kabulü:** HR.5F ≥ 0,264 **ve** HR3F ≥ 0,599.
- **Etiket kabulü:** PWF ≥ 0,549 **ve** Sf ≥ 0,589.
- **Lyraska "kendi sınıfı düzeyinde"** = iki kabul birden. Bir ölçünün %95 GA'sının alt sınırı eşiğin altındaysa o
  ölçü için "sınırda" yazılır.
- Yer göstermek için (kabulü değiştirmez): All-In-One 0,596 ve SongFormer 0,696 (BHX HR.5F, yayımlanmış).
- BC'de aynı eşikler yalnızca bilgi olarak denenir (eşikler Harmonix'ten).

## 6. Eşli karşılaştırma (`karsilastir.py`)

Aynı şarkılarda (iki yöntemin de değerlendirebildiği), şarkı başına fark (aday − `lyraska-modelli`): ortalama fark,
10 000 tekrarlı eşli bootstrap %95 GA (tohum 20261113), Wilcoxon işaretli sıralar (iki yönlü, sıfırlar atılır;
scipy `wilcoxon`) ve işaret testi.

- **Doğrulayıcı aile:** 2 aday × 2 ölçü (HR.5F, HR3F) × BHX = 4 test → Bonferroni **α = 0,05 / 4 = 0,0125**.
  BHX'te All-In-One **kat dışı** çalıştırmayla karşılaştırılır (`harmonix-all` BHX'te eğitim verisini gördüğünden
  bilgi).
- **"Eşli üstünlük":** ortalama fark > 0, eşli bootstrap GA'nın alt sınırı > 0 **ve** Wilcoxon p < 0,0125.
- Bilgi (karar vermez, p yazılır): PWF, Sf ve BC'deki bütün farklar; `lyraska-modelli` − `lyraska`.

## 7. Karar ve ürüne öneri kuralı

Bir aday **"yapı paketine aday"** olur, ancak hepsi sağlanırsa:

1. BHX'te HR.5F **ve** HR3F'de `lyraska-modelli`'ye eşli üstünlük;
2. BC'de HR.5F ve HR3F eşli ortalama farkı > 0 (genelleme; All-In-One için `harmonix-all`);
3. BHX'te HR.5F ortalama farkı **≥ 0,10**. Gerekçe: pratik anlam eşiği; makalenin "substantially outperforming"
   dediği SongFormer–LinkSeg farkı 0,073'tür (0,703 − 0,630), 0,10 bundan büyüktür ve sınıf eşiğiyle (0,264)
   denetimli düzey (0,596) arasındaki açığın üçte birinden azdır.

İki aday da geçerse BC'de HR.5F'i yüksek olan (eşitse BHX'te yüksek olan) önerilir. Dağıtım yolu lisanstan çıkar
(CLAUDE.md "Lisans yüzünden kalite kısılmaz"): ağırlıklardan biri ticari olmayan ya da lisansı belirsizse (MuQ
CC BY-NC; Demucs belirsiz) **yerel paket** ("Yapı paketi", söz paketi gibi sahibinin bilgisayarında); kurulu değilse
programın içindeki `structure.rs` çalışır.

Lyraska için karar:

- Kabul edildiyse (§5) ve aday yoksa: "yeterli; kendi sınıfı düzeyinde"; ürün değişmez.
- Kabul edildiyse ve aday varsa: programın içindeki yol kalır, aday yerel paket olarak önerilir.
- Kabul edilmediyse: hangi ölçüde geride kaldığı yazılır; aday varsa yerel paket, yoksa programın içi için iyileştirme
  yolu (ayrı iş, aynı protokolle ölçülür) önerilir.

## 8. Drop (bilgi; kabul vermez)

Standart bir drop seti olmadığından yalnızca betimleme: güvenli dropların (güven ≥ 0,6, `DROP_CONFIDENCE_MIN`)
şarkı başına sayısı, dropu olan şarkı payı ve başvurudaki iç sınırlara / **nakarat girişlerine** (önceki bölüm nakarat
değilken başlayan nakarat) ±0,5 ve ±3 sn içinde olanların payı. Nakarat girişi dropun vekili değildir (EDM dışı pop'ta
drop çoğu zaman yoktur); sayılar yalnızca Görsel Yönetmen ve Otomatik DJ yorumuna girdi olur.

## 9. Sıra, bütçe ve süre

- Lyraska'nın iki yolu bütün 300 şarkıda çalışır.
- Adaylar şarkıları `sira.txt`'teki önceden yazılı sırayla işler (300 kimlik, `random.Random(20261113).shuffle`); her
  aday için **en çok 12 saat duvar saati** (bulut makinesi, 4 çekirdek, GPU yok; iki aday aynı anda çalışabilir). Süre
  dolunca bitmiş şarkılarla değerlendirilir; karşılaştırma tamamlanan şarkıların kesişiminde yapılır.
- Bir aday bir şarkıda hata verirse (bellek yetmemesi dahil: makine 15 GB) şarkı kayda hatayla yazılır, o adayın
  sonucundan atılır ve sayısı yazılır; eşli karşılaştırma iki yöntemin de değerlendirdiği şarkılarda yapılır.
- Doğrulayıcı test ve öneri için en az **60 BHX** ve **30 BC** şarkısı gerekir; azsa o adayın sonucu yalnızca bilgidir
  ("bütçe yetmedi").
- Şarkı başına süre (`analiz_sn`) bilgi olarak yazılır (bulut CPU'su; sahibinin işlemcisini temsil etmez).

## 10. Rust yolu ve hesap maliyeti (ölçümden sonra, öneri çıkan aday için)

Bu işte ağ ONNX'e çevrilmez; yalnızca yol değerlendirilir ve yazılır: parametre sayısı, şarkı başına CPU süresi
(ölçülen), ONNX'e çevrilebilirlik (ritim modelinin `tract` yolu emsal), ön işlemenin (MuQ/MusicFM mel ve normalizasyon;
All-In-One'da Demucs) Rust'ta karşılığı. Çevirme ve `tract` eşitlik kanıtı ayrı iştir.
