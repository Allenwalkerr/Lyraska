# Yapı karnesi: sonuç (13 Kasım 2026) — TASLAK: adayların ölçümü sürüyor

Yöntem, eşikler ve karar kuralları ölçümden önce yazıldı: [`ON-KAYIT.md`](ON-KAYIT.md) (commit `e825257`). Bu dosya
yalnızca sonuçları ve önceden yazılı kurallara göre kararı verir; ön kayıttan sapmalar §6'da açıkça yazılıdır.

## 1. Özet

<!-- ÖZET -->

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

<!-- ADAYLAR -->

## 4. Drop (bilgi; kabul vermez)

<!-- DROP -->

## 5. Karar ve öneri

<!-- KARAR -->

## 6. Ön kayıttan sapmalar ve düzeltmeler

Yöntem, set, ölçüler, eşikler ve karar kuralları değişmedi. Çalıştırmada şunlar oldu (hepsi sonuç görülmeden):

1. **SongFormer'da bellek dostu dikkat (sayısal eşdeğer).** Değiştirmesiz resmî kodla 5. şarkı (BC_fed851, 287 sn)
   15 GB makinede bellekten kapandı (13,4 GB tepe); ön kayıttaki "hata" kuralı uygulansaydı ~260 sn'den uzun
   şarkıların çoğu düşecek, uzun şarkılara karşı yanlı bir alt küme kalacaktı. `transformers`'ın
   `Wav2Vec2ConformerSelfAttention`'ı aynı formülle `scaled_dot_product_attention` üzerinden hesaplatıldı
   (`songformer_olc.py --bellek-dostu`; ağırlık, girdi, son işlem aynı). Eşdeğerlik: değiştirmesiz çalıştırmanın
   bitirdiği 4 şarkının 4'ünde çıktı **birebir aynı** (bölüm sayısı, etiketler, zamanlar; `esdeger_denetim.py`).
   Bütün SongFormer sonuçları tek yapılandırmadan (bellek dostu) gelir; çalıştırma sıranın başından yeniden başladı.
2. **All-In-One iki makinede.** Bu makinede şarkı başına ~17–25 dk (8 modelli topluluk + Demucs, NATTEN'in CPU
   çekirdekleri); 12 saatte ön kaydın en az şarkı sayısına (60 BHX + 30 BC) ulaşamayacaktı. Sıra aynı kaldı,
   `sira.txt` konumlarına göre ikiye bölündü (çift konumlar bu makinede, tek konumlar ikinci bir bulut makinesinde,
   `a1_calistir.sh`); her dilime 12 saat. Bu bir **kaynak sapmasıdır** (adaya iki makine); yöntem ve sıra aynıdır.
3. **Makine kesintisi.** Ölçüm makinesi 10:24 UTC'de yeniden açıldı, iki yerel çalıştırma kapandı; ikinci makinedeki
   çalıştırma da 09:46'dan sonra durmuştu. Hepsi kaldığı yerden sürdü; yarıda kalan şarkı baştan işlendi ("hata"
   sayılmadı: kapanma bellekten değil). Bütçe temkinli hesaplandı: kesinti süresi kullanılmış sayıldı
   (SongFormer 08:04–10:25, All-In-One 0. dilim 08:12–10:25, 1. dilim 07:46–10:13 düşüldü; kalanla sürdü).
4. **Ortam notunun düzeltmesi.** Ön kayıt "demucs 4.0.1" ve "Demucs ağırlığı HF aynasından" diyordu. Kurulan sürüm
   **demucs 4.1.0**'dır ve ağırlığı kendisi yazarın Hugging Face deposundan aldı (`adefossez/HTDemucs` `cbc8a9b1`,
   `955717e8.safetensors`, SHA-256 `d9fa1413…576dd`); önceden konan ayna dosyası hiç okunmadı. Model aynı (imza
   `955717e8` = `htdemucs`). All-In-One için ayrıca NATTEN 0.17.5'te kaldırılmış eski fonksiyon adlarına ad köprüsü
   gerekti (`natten_eski_ad.py`; `natten_sina.py` NATTEN'in tanımına göre döngüyle hesaplananla karşılaştırır: fark 0).

## 7. Değerlendiricinin doğruluğu

- Birim testi `olculer_mir_eval_ve_msaf_ile_ayni` (46 durum, 19 ölçü, resmî kodla üretilmiş beklenen değerler,
  |fark| < 10⁻⁹): geçti. `cargo test --example yapi_olcum`: 4 test geçti.
- `mireval_denetim.py` (her şarkı resmî fonksiyonlarla yeniden hesaplandı):

<!-- DENETIM -->
