# S3b araştırması: önceden eğitilmiş ses gömmeleri (12 Kasım 2026)

S3'ün kendi vektörü (v1, 107 boyut) fault-filtered GTZAN k-NN'de %48,6 aldı, önceden yazılı eşik %60'tı (red,
[`README.md`](README.md)). Bu belge S3b için literatürü toplar: hangi gömme bu bölmede ne almış, lisansı ne, Rust'ta
(`tract`) nasıl çalışır. **Burada "beklenen" diye yazılan hiçbir sayı ölçüm değildir**; ölçüm ön kayıttan
([`S3B-ON-KAYIT.md`](S3B-ON-KAYIT.md)) sonra yapıldı ve sonucu orada.

Yöntem: iki bağımsız araştırma ajanı (sonuçlar; lisans + tract) birincil kaynakları açtı (arXiv PDF metni, GitHub
LICENSE dosyaları, HF API `cardData.license`, Zenodo API, tract'ın kaynak ağacı). Ana oturum dört temel iddiayı
ayrıca kendisi açıp okudu (✔︎✔︎ işaretli). Çince ve Japonca aramalar birincil kaynakla doğrulanabilir yeni sayı
getirmedi; Rusça, Almanca, Korece, Türkçe forumlar ve Papers with Code **taranmadı** (eksik).

Kısaltmalar: **FF** fault-filtered bölme (Kereliuk, Sturm, Larsen 2015; 443/197/290), **R10** rastgele 10 kat
(sanatçı sızıntılı).

## 1. Yayımlanmış GTZAN sonuçları

| Model                                           | GTZAN                                                     | Bölme                       | Sınıflandırıcı                      | Kaynak (tablo)                                                   | Durum                   |
| ----------------------------------------------- | --------------------------------------------------------- | --------------------------- | ----------------------------------- | ---------------------------------------------------------------- | ----------------------- |
| MFCC (20, Δ, ΔΔ; ort. + sapma)                  | 44,8                                                      | FF                          | lineer / MLP-512 ızgarası           | JukeMIR, arXiv:2107.05677, Tablo 3                               | doğrulandı              |
| MFCC 120 boyut                                  | 53,44                                                     | FF                          | SVM                                 | Pons & Serra, arXiv:1805.00237 §4.1                              | doğrulandı              |
| Rastgele ağırlıklı CNN                          | 59,65                                                     | FF                          | SVM                                 | aynı                                                             | doğrulandı              |
| **Sanatçı etiketli CNN (3 tür)**                | **k-NN 66,6 / 69,7 / 67,6**; lineer 67,2 / 69,9 / 70,7    | FF                          | **k-NN (k = 20)** ve lineer softmax | Park ve ark. 2018, arXiv:1710.06648, Tablo 2–3                   | ✔︎✔︎ doğrulandı           |
| MusiCNN                                         | 79,0 / 73,5                                               | FF                          | sonda / MARBLE MLP-512              | 2107.05677 T3 / 2306.10548 T3                                    | doğrulandı              |
| MusiCNN (MSD) / VGGish / OpenL3                 | 77,24 / 77,58 / 74,65                                     | FF                          | PCA-128 + SVM                       | arXiv:1909.06654                                                 | doğrulandı              |
| CLMR                                            | 68,6 / 65,2                                               | FF                          | sonda / MARBLE                      | 2107.05677 T3 / 2306.10548 T3                                    | doğrulandı              |
| Jukebox-5B (JukeMIR)                            | 79,7 / 77,9                                               | FF                          | sonda / MARBLE                      | aynı                                                             | doğrulandı              |
| MULE                                            | 73,5                                                      | FF                          | lineer                              | arXiv:2210.03799, Tablo 2                                        | doğrulandı              |
| MERT-v1-95M / v1-330M (MARBLE)                  | 74,8 / 77,6                                               | FF                          | MLP-512                             | arXiv:2306.10548, Tablo 3                                        | doğrulandı              |
| MERT-95M (kendi makalesi) / 330M                | 78,6 / 79,3                                               | FF                          | MLP-512                             | arXiv:2306.00107, Tablo 1, Ek B                                  | doğrulandı              |
| MuQ                                             | 85,5 ± 0,9                                                | FF                          | lineer sonda                        | arXiv:2501.01108, Tablo 1, Ek I                                  | doğrulandı              |
| PANNs CNN14: dondurulmuş + 1 katman / ince ayar | 82,7 / 91,5                                               | R10                         | yazdığı gibi                        | arXiv:1912.10211, Tablo XVII                                     | doğrulandı              |
| HEAR: PANNs / wav2vec2 / OpenL3                 | 86,0 / 78,0 / 87,9                                        | R10                         | sığ MLP                             | arXiv:2203.03022 (HEAR, "artist-conditional split kullanılmadı") | doğrulandı              |
| MS CLAP 2022: dondurulmuş / sıfır atış          | 79,3 / 25,2                                               | R10                         | sonda / sıfır atış                  | arXiv:2206.04769, Tablo 1 ve 6                                   | doğrulandı              |
| LAION-CLAP music_audioset                       | 71                                                        | ?                           | sıfır atış                          | yalnız github.com/LAION-AI/CLAP README (makalede GTZAN yok)      | yalnız README           |
| X-ARES: Dasheng / wav2vec2 / BEATs / CED        | MLP 85,1 / 63,0 / ~84 / ~86; k-NN 75,8 / 30,3 / ~66 / ~87 | 10 kat (sızıntılı olabilir) | MLP ve **k-NN (k = 10, kosinüs)**   | arXiv:2505.16369, Şekil 2–3; github.com/jimbozhang/xares         | doğrulandı (≈ şekilden) |
| Discogs-EffNet, MAEST                           | GTZAN sonucu yok                                          | –                           | –                                   | arXiv:2304.12257, 2309.16418 tarandı                             | bulunamadı              |

- **MARBLE FF bölmesini kullanıyor (✔︎✔︎):** arXiv:2306.10548 s. 7 §3.1: _"we utilise the "fail-filtered" split as
  described in [24] for GTZAN. The filtered dataset comprises 930 audio tracks"_ ([24] = Kereliuk ve ark. 2015).
  Ajan ayrıca HF `m-a-p/GTZAN` listelerini indirip bizim listelerle karşılaştırdı: doğrulama ve test birebir aynı,
  eğitimde yalnız bozuk `jazz.00054` eksik (bizde de atılıyor). Yani MARBLE/MERT/MuQ sayıları **bizim bölmemizle
  doğrudan karşılaştırılabilir**, ama sınıflandırıcıları farklı (MLP/lineer sonda; bizde k-NN).
- **Lineer sonda ↔ k-NN farkı:** FF'de doğrudan kanıt tek kaynak (Park ve ark. 2018, ✔︎✔︎): denetimli müzik
  gömmelerinde k-NN lineerden 0,3–3,1 puan düşük. FF olmayan X-ARES'te fark modele çok bağlı: ses olayı modellerinde
  küçük (CED +1, ATST −6, Dasheng −9), öz-denetimli konuşma modellerinde çok büyük (wav2vec2, HuBERT, data2vec −27…−34).
- **Sızıntının büyüklüğü:** R10 → FF düşüşü sıfırdan eğitilen ağda ~35 puan (Kereliuk ve ark., arXiv:1507.04761
  Tablo I), önceden eğitilmiş gömmede daha az (OpenL3 87,9 → 74,65; sınıflandırıcılar farklı). Bizim v1'de 18 puan.

## 2. Lisans ve dağıtım sınıfı

Kural (CLAUDE.md "Lisans kuralları"): ağırlığı ticari olmayan (NC) model programa ve depoya girmez, yalnız
sahibinin bilgisayarında **yerel pakette**; MIT/Apache/BSD/CC0/CC-BY ağırlık programa girebilir. CC BY 4.0, FSF'nin
lisans listesine göre "compatible with all versions of the GNU GPL" (gnu.org/licenses/license-list.html#ccby);
atıf `docs/LISANSLAR.md` ve `public/lisanslar/`'a yazılır.

| Model                                                           | Kod                        | Ağırlık                                                                                   | Sınıf                      | Giriş                         | Gömme                 |
| --------------------------------------------------------------- | -------------------------- | ----------------------------------------------------------------------------------------- | -------------------------- | ----------------------------- | --------------------- |
| **PANNs CNN14** (`Cnn14_mAP=0.431.pth`)                         | MIT                        | **CC-BY-4.0** (Zenodo 3987831 lisans alanı ✔︎✔︎)                                            | **programda** (atıf)       | 32 kHz, 64 mel, 1024/320      | 2048                  |
| **LAION-CLAP** music_audioset                                   | CC0                        | **CC0-1.0** (HF `lukewys/laion_clap` ✔︎✔︎); eğitim verisi yayımlanmamış                     | **programda**              | 48 kHz, 10 sn                 | 512                   |
| **Essentia Discogs-EffNet**                                     | Essentia AGPL              | **CC BY-NC-SA 4.0** (essentia.upf.edu/models/LICENSE; başlıkta ND çelişkisi, ikisi de NC) | **yerel paket**            | 16 kHz, 96 mel, 128 kare yama | 1280                  |
| **MERT-v1-95M / 330M**                                          | (kartta yok)               | **CC-BY-NC-4.0** (HF kartı)                                                               | **yerel paket**            | 24 kHz                        | 13 × 768              |
| MuQ / MuQ-MuLan                                                 | MIT                        | CC-BY-NC-4.0 (`LICENSE_weights`)                                                          | yerel paket                | 24 kHz                        | –                     |
| Essentia MAEST / MusiCNN / VGGish / OpenL3 (Essentia sürümleri) | AGPL                       | CC BY-NC-SA 4.0                                                                           | yerel paket                | 16 kHz                        | 768 / 200 / 128 / 512 |
| Orijinal musicnn (jordipons)                                    | ISC                        | ayrı lisans yok (ISC kapsamında sayılabilir: çıkarım)                                     | programda (dikkatle)       | 16 kHz                        | 200                   |
| OpenL3 (marl)                                                   | MIT                        | CC-BY-4.0 (README)                                                                        | programda                  | 48 kHz                        | 512 / 6144            |
| VGGish (tensorflow/models)                                      | Apache-2.0                 | Apache-2.0                                                                                | programda                  | 16 kHz                        | 128                   |
| EfficientAT mn10_as                                             | MIT                        | MIT (Releases)                                                                            | programda; 4,9 M parametre | 32 kHz                        | –                     |
| Dasheng-base                                                    | Apache-2.0                 | Apache-2.0                                                                                | programda; 86 M            | 16 kHz                        | 768                   |
| AST, BEATs, PaSST, MusicFM (FMA)                                | BSD-3 / MIT / Apache / MIT | aynı (BEATs ağırlığı ayrıca anılmamış)                                                    | programda                  | 16–32 kHz                     | –                     |
| Microsoft CLAP                                                  | MIT                        | çelişkili: Zenodo CC-BY-3.0-US, HF MS-PL (FSF: GPL ile uyumsuz)                           | programda değil            | 44,1 kHz                      | 1024                  |
| M2D                                                             | NTT değerlendirme lisansı  | ticari değil, feshedilebilir, "remotely disable"                                          | kullanılamaz               | –                             | –                     |

## 3. Rust'ta çalıştırma yolu (`tract`)

- tract 0.23.x ONNX'te STFT/DFT, MelWeightMatrix, pencereler, LayerNormalization, Gelu, Conv (grup dahil), Einsum
  ve (com.microsoft) Attention işlemlerini kayıtlı tutuyor (ajan tract main 8df660c kaynağından okudu). DFT
  kullanılırsa ≥ 0.23.8 (inverse + onesided düzeltmesi). Projede `tract-onnx = "=0.23.9"`.
- **Emsal:** Beat This (transformer, opset 17) tract'ta fark ≤ 5·10⁻⁶ ile çalıştı (`analysis/rhythm_net.rs`,
  [`../ritim-olcum/README.md`](../ritim-olcum/README.md)); wav2vec2 ailesinden 300 M'lik söz modeli de tract'ta
  (`analysis/lyrics_model.rs`). Bu yüzden MERT-95M (HuBERT yapısı) büyük olasılıkla çalışır (denenmedi).
- **PANNs CNN14:** STFT'yi torchlibrosa DFT çekirdekli `Conv1d` ile yapar; geri kalan Conv2d, BatchNorm, ReLU,
  havuzlama, MatMul. Hepsi tract'ta var; tract'ta çalıştırıldığı yayımlanmış örnek bulunamadı (ölçümde denendi,
  sonuç ön kayıtta).
- Dersler (BILGI-BIRIKIMI): dışa aktarmada `eval()`, SHA denetimi için `do_constant_folding=False`; model kısa
  ömürlü ayrı iş parçacığında (AVX `vzeroupper`); hız VNNI'siz işlemcide ölçülür.

## 4. Beklenen isabet aralığı (fault-filtered, k-NN) — beklenti, ölçüm değil

| Gömme türü                                             | FF'de sonda sonucu (kaynaklı) | k-NN için beklenti | Dayanak                                                          |
| ------------------------------------------------------ | ----------------------------- | ------------------ | ---------------------------------------------------------------- |
| El yapımı / MFCC                                       | 45–53                         | %40–52             | bizim 41,4 ve 48,6 bu aralıkta                                   |
| Müzik için denetimli (MusiCNN, VGGish, OpenL3, EffNet) | 71–79                         | %62–75             | Park ve ark.: k-NN lineerden 0–3 puan düşük                      |
| Ses olayı için denetimli (PANNs)                       | FF'de yok (R10 82,7–86)       | %55–72             | R10 → FF düşüşü (OpenL3'te ~13 puan) + X-ARES ses modelleri      |
| Karşıtlıklı ses–metin (CLAP)                           | FF'de yok (R10 79,3, MS CLAP) | %55–72             | zayıf dayanak                                                    |
| Öz-denetimli müzik (MERT, MuQ)                         | MERT 74,8–78,6, MuQ 85,5      | %45–75             | X-ARES'te öz-denetimlide k-NN kaybı büyük; katman seçimine bağlı |

Not: Modellerin eğitim verisi (AudioSet/YouTube, Discogs/YouTube, MERT'in internet müziği, CLAP'in müzik seti)
GTZAN'ın ticari kayıtlarını içeriyor olabilir; **doğrulanamadı**. Bu bir sızıntı olasılığıdır; sonuç okunurken
akılda tutulur (ürün için sorun değil: ürün de aynı modeli kullanır).
