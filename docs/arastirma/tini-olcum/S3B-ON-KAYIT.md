# S3b ön kaydı: gömme adayları, tanımlar, karar kuralı (12 Kasım 2026)

Bu belge **ölçümden önce** yazıldı ve ayrı commit'le depoya girdi. GTZAN parçalarından tek bir gömme çıkarılmadan
yazıldı; boru hatları yalnız sentetik sesle (30 sn sinüs + gürültü) denendi. Sonradan değiştirilmez; sonuç
`S3B-SONUC.md`'ye yazılır. Araştırma ve aday gerekçesi: [`S3B-ARASTIRMA.md`](S3B-ARASTIRMA.md).

## Değişmeyenler (S3'ten aynen)

- Set, bölme, araç: GTZAN (HF `marsyas/gtzan` `data/genres.tar.gz`, SHA-256 `b28cc067…af057531`), fault-filtered
  listeler (`coreyker/dnn-mgr`; `2b04966c…`, `f8fbee7c…`, `09cafa6a…`), `tini_olcum degerlendir` (k ∈ {1, 3, 5, 7,
  9, 11, 15, 21} doğrulamada; standartlaştırma başvuru kümesinden; son ölçüm başvuru = eğitim + doğrulama, test 290;
  bootstrap 10 000). Test hiçbir seçime girmez.
- **Kabul (her aday için ayrı):** A'nın test isabeti, standartlaştırılmış Öklid, nokta tahmini **≥ %60**; %95 GA
  alt sınırı %60'ın altındaysa "sınırda kabul". Kosinüs ve B (rastgele 10 kat) bilgi.
- Eşik ve protokol değişmez; adaylar için ayrı ağırlıklandırma, öğrenilmiş uzaklık, PCA vb. **yoktur**.

## Adaylar (4; başka aday ölçülmez)

Seçim gerekçesi: en az ikisi programa girebilecek lisanslı (araştırmada FF'de en güçlü beklenti denetimli müzik
gömmelerinde, ama onların hepsi NC; programa girebilenlerde en güçlü iki aday PANNs ve CLAP), ikisi yerel paket
(denetimli müzik: Discogs-EffNet; öz-denetimli müzik: MERT, MARBLE'ın FF'deki referans modeli). Hesap bütçesi: 4
çekirdekli bulut makinesi, GPU yok; MuQ (~300 M) ve MERT-330M bu yüzden yok.

| Kod | Model                                                       | Ağırlık dosyası, SHA-256                                                                                                           | Lisans sınıfı              |
| --- | ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| P1  | PANNs CNN14 (`panns_inference` 0.1.1)                       | Zenodo 3987831 `Cnn14_mAP=0.431.pth`, `0dc499e4…000e34b31`                                                                         | programda (CC-BY-4.0)      |
| P2  | LAION-CLAP HTSAT-base, music_audioset                       | HF `lukewys/laion_clap` `music_audioset_epoch_15_esc_90.14.pt`, `fae3e9c087f2909c28a09dc31c8dfcdacbc42ba44c70e972b58c1bd1caf6dedd` | programda (CC0-1.0)        |
| Y1  | Essentia Discogs-EffNet (essentia-tensorflow 2.1b6.dev1389) | `discogs-effnet-bs64-1.pb`, `3ed9af50d5367c0b9c795b294b00e7599e4943244f4cbd376869f3bfc87721b1`                                     | yerel paket (CC BY-NC-SA)  |
| Y2  | MERT-v1-95M (HF commit `12af15fe`)                          | `pytorch_model.bin`, `a2b8b747f72c06e0595aeae41ae5473f4364938c6b39b2c58be38c48e6bd3fcd`; `config.json` `ea2627c4…`                 | yerel paket (CC-BY-NC-4.0) |

Tam özetler: P1 `0dc499e40e9761ef5ea061ffc77697697f277f6a960894903df3ada000e34b31`; Y2 `config.json`
`ea2627c4c7825cd66f3c944b6b966331604c35928174e0100cd4a82829424e32`, `preprocessor_config.json`
`cc5a5e4a5d3b1a758a5ed984b2eaa15bb0522d811d44a9eed82bfca4baa0dc8f`.

## Gömmelerin tanımı ([`gomme_cikar.py`](gomme_cikar.py), bu commit'teki hâliyle)

Ortak: ses `librosa.load(sr = modelin hızı, mono)` (librosa 0.11, soxr_hq yeniden örnekleme); bütün 30 sn parça;
float32; jsonl'a 6 ondalıkla.

- **P1 PANNs:** 32 kHz; `AudioTagging.inference` bütün parçayı tek seferde alır; gömme = modelin `embedding`
  çıkışı (fc1 + ReLU; zaman ortalaması + maksimumu havuzlanmış öznitelikten), **2048** boyut.
- **P2 CLAP:** 48 kHz; README'deki gibi int16'ya nicemle-geri; füzyonsuz modelin girişi 10 sn (480 000 örnek):
  parça ≥ 30 sn ise [0, 10), [10, 20), [20, 30) sn, 10–30 sn arasıysa baştan sona eşit aralıklı 3 pencere, 10 sn'den
  kısaysa sıfırla doldurulmuş 1 pencere. Her pencerenin 512 boyutlu ses gömmesi L2 ile birim yapılır, pencereler
  ortalanır: **512** boyut (rastgele kırpma yok; belirlenimli). Ağırlık `weights_only=True` ile okunur, katı
  yüklenir (`load_ckpt`'nin pickle açması yerine; aynı ad düzeltmeleri).
- **Y1 Discogs-EffNet:** 16 kHz; Essentia'nın resmî `TensorflowPredictEffnetDiscogs(output="PartitionedCall:1")`
  (varsayılan: yama 128 kare, adım 62, son eksik yama atılır); yama başına 1280 boyut, yamalar üzerinden ortalama:
  **1280** boyut.
- **Y2 MERT:** 24 kHz; Wav2Vec2FeatureExtractor'ın sıfır ortalama / birim varyans normalleştirmesi; transformers
  `HubertModel` deponun `config.json`'ıyla (uzak kod çalıştırılmaz; deponun `modeling_MERT.py`'si bu yapılandırmada
  HubertModel'in aynısı: CQT, deepnorm, attention_relax kapalı), `weights_only` + katı yükleme; `eval()`.
  13 gizli durumun (giriş katmanı 0 + 12 transformer katmanı) her birinin zaman ortalaması, **768** boyut, 13 ayrı
  dosya (`-katman-00…12`).
  - **Katman seçimi (testi görmeden):** `tini_olcum dogrula <katman-00> … <katman-12>` (bu commit'te eklendi):
    başvuru = eğitim, sorgu = doğrulama, Öklid, aynı k ızgarası; en yüksek doğrulama isabetli katman seçilir,
    eşitlikte küçük katman numarası. Yalnız seçilen katman `degerlendir`'e girer; diğer 12 katmanın test sayısı
    hesaplanmaz.

## Karar kuralı ve çoklu karşılaştırma

Dört aday denendiği için şans eseri %60'ı aşma olasılığı tek adaydan büyüktür. Seçilen yol: **önceden yazılı kabul
ölçütü (nokta tahmini ≥ %60) her aday için aynen uygulanır** (S3 ile aynı ölçü, eşik değişmez) ve buna iki önceden
yazılı ek rapor eklenir; ikisi de kabulü geri almaz, yalnız sağlamlığını etiketler:

1. **Holm düzeltmeli "eşiğin üstünde" testi:** her aday için tek yönlü kesin binom testi, H₀: gerçek isabet ≤ 0,60
   (n = 290, p = P(X ≥ isabet sayısı | Bin(290; 0,60))); 4 aday üzerinden Holm, α = 0,05. Geçen kabul "çoklu
   denemeye dayanıklı kabul" diye yazılır. (Hesap: tek başına p < 0,05 için ≥ 189/290 = %65,2 gerekir; Holm'un ilk
   basamağında p < 0,0125 için ≥ 194/290 = %66,9.) Gerekçe: nokta tahmini kuralı S3'ten devralındı ve değişmez; Holm
   yalnız, 4 denemenin kabulü şansa bağlamadığını göstermek için.
2. **v1'e karşı eşli test:** her adayın seçilen tanımı `tini_olcum karsilastir <aday> tam oklid <v1> tam oklid`
   (aynı 290 test parçası; eşli bootstrap GA, McNemar kesin p); 4 karşılaştırma üzerinden Holm, α = 0,05.

**Ürün önerisi (önceden yazılı sıra):**

1. Programa girebilen adaylardan (P1, P2) kabul alan varsa, nokta tahmini en yüksek olan **programa önerilir**
   (eşitlikte şarkı başına daha hızlı olan).
2. Yerel paket adaylarından (Y1, Y2) biri kabul alır ve 1. adımda önerilen adaydan eşli testte (`karsilastir`,
   McNemar, 2 karşılaştırma üzerinden Holm, α = 0,05) **anlamlı iyiyse**, "yerel pakette isteğe bağlı" önerilir;
   değilse yerel paket önerilmez (lisans ve kurulum yükü boşuna).
3. P1 ve P2 kabul almaz, Y1 ya da Y2 alırsa: nokta tahmini en yüksek olan yerel paket önerilir; paket kurulu değilse
   ürünün tını terimi 0 kalır.
4. Hiçbiri kabul almazsa: **red**, tını terimi 0; neden ve sonraki en güçlü yol yazılır.

## Ek bilgiler (karara girmez)

- **Lineer sonda** ([`sonda.py`](sonda.py)): eğitimden standartlaştırma, lojistik regresyon, C ∈ {0,001 … 10}
  doğrulamada, eğitim + doğrulama ile yeniden, test bir kez. MARBLE/MERT'in sonda sayılarıyla bağ kurmak için.
- **Hız:** her aday, 30 sn sentetik seste 5 tekrarın ortancası (yükleme ve yeniden örnekleme hariç); tek çekirdek
  (`taskset -c 0`, `ESIK_IS=1`) ve 4 çekirdek (`ESIK_IS=4`). Bulut işlemcisi; sahibinin Ryzen'inde ayrıca ölçülmeli.
- **Rust/tract eşitliği:** programa önerilen aday (yoksa en iyi aday) ONNX'e dışa aktarılır (`eval()`,
  `do_constant_folding=False`), tract 0.23.9 ile çalıştırılıp PyTorch çıktısıyla küçük örnekte (sentetik + birkaç
  parça) karşılaştırılır: en büyük mutlak fark ve kosinüs (hedef ≥ 0,9999). Olmazsa engel kanıtıyla yazılır.
- **Sızıntı uyarısı:** modellerin eğitim verisinde GTZAN kayıtları olabilir (doğrulanamadı); sonuçta not edilir.
