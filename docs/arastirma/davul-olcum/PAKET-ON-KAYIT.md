# Davul paketi: Rust + tract yolunun ön kaydı (ölçümden önce yazıldı, 13 Kasım 2026)

Bu dosya, "Davul paketi"nin (ADTOF `Frame_RNN_adtofAll_0`, yerel paket; [`SONUC.md`](SONUC.md) §5, sahibinin kararı
"ADTOF, sonra Demucs") Rust'ta yazılan yolu ölçülmeden **önce** ayrı commit'le depoya girer. Ölçüt ve eşikler sonradan
değiştirilmez; sonuç [`PAKET-SONUC.md`](PAKET-SONUC.md)'ye yazılır, sapma olursa orada "ön kayıttan sapma" başlığıyla.
Ses, ağırlık ve ONNX depoya girmez (bulut makinesinin diskinde); burada araçlar, parça adları ve sayılar durur.

## 1. Soru

Lyraska'nın kendi kodu (giriş `analysis/drum_features.rs`, ağ `analysis/drum_net.rs` + tract 0.23.9, tepe seçici
`analysis/drum_peaks.rs`) TensorFlow'daki resmî ADTOF'la (davul karnesinin C1'i: `adtof_resmi.py`, ADTOF commit
`b3968fb3`, madmom 0.17.dev0, TF 2.18 + `tf_keras`) **aynı vuruşları** veriyor mu? Programın kendi çözme yolu
(symphonia + rubato) bunu ne kadar değiştiriyor? Bu bir eşdeğerlik ölçümüdür; ADTOF'un doğruluğu karnede ölçüldü
(burada yalnızca iki yolun F farkı).

## 2. Yollar

| Kod | Yol                                                                                                                    |
| --- | ---------------------------------------------------------------------------------------------------------------------- |
| R   | **Referans:** resmî ADTOF (`Model.predict` + `PeakPicking`, yayımlanan eşikler), etkinlik ve vuruşlar.                 |
| P1  | **Port, aynı girdi:** madmom'un `SignalProcessor`'ının verdiği tek kanallı sinyal (MDB int16, ENST float32) dosyaya    |
|     | yazılır; Rust onu okuyup özellik → ONNX (`davul-modeli.onnx`, `onnx_cevir.py`) + tract, 4 000 karelik pencereler       |
|     | (ısınma 412) → tepe seçici.                                                                                            |
| P1t | P1'in pencere yerine şarkının tamamını tek seferde (kendi uzunluğuyla) çalıştıran hâli (bilgi: pencere etkisi).        |
| P2  | **Ürünün yolu:** `Decoder` (symphonia), kanal ortalaması (f64), `Converter` (rubato; 44,1 kHz'te dönüşüm yok),         |
|     | int16'ya yuvarlama, akan özellik çıkarımı, pencereli ağ, tepe seçici (`drums::analyze`'ın aynısı).                     |
| P3  | **Yeniden örnekleme:** her ses önce programın kendi `Converter`'ıyla 48 kHz'e çevrilip 32 bit float WAV yazılır, sonra |
|     | P2 (48 → 44,1 kHz rubato). Bilgi; kabul kuralına girmez.                                                               |

Ayrıca **ONNX ↔ Keras** (bilgi): elle yazılan ONNX'in (onnxruntime) resmî Keras ağıyla (`predict_on_batch`) aynı
girişte farkı; `tf2onnx` 1.17.0'ın aynı Keras modelinden ürettiği ONNX ile elle yazılanın farkı.

## 3. Setler

Davul karnesinin setleri, aynı hazırlıkla ([`hazirla.py`](hazirla.py)): **MDB-Drums** tam karışım (23 parça, 44,1 kHz
stereo int16) ve **ENST-Drums** `wet_mix` + `accompaniment` (64 parça, kazanç 1, float32 WAV). ENST arşivi bu oturumda
indirilemez ya da açılamazsa ENST ölçülmez ve "ölçülmedi" yazılır. Sınıflar kick (35), snare (38), hi-hat (42).

## 4. Ölçüler ve kabul (önceden yazılı)

Vuruş eşleştirmesi: aynı sınıfta iki yolun vuruşları birebir, **±1 kare** (±10 ms) içinde (mir_eval'in eşleştirme
kuralı, pencere 0,0105 sn). Eşleşme oranı = eşleşen / max(|R|, |P|), bütün parçalar ve sınıflar toplanarak, sette.
F: karnenin kuralı (±50 ms, mir_eval onset, parçalar toplanarak) R ve P için ayrı; fark |F_P − F_R| sınıf başına.

| Ölçüm                         | Ölçüt                                                                           | Eşik (her sette)          |
| ----------------------------- | ------------------------------------------------------------------------------- | ------------------------- |
| 1. Özellik (P1 girdisi)       | her parçada kare sayısı aynı; en büyük mutlak fark (bütün kareler, 84 bant)     | **≤ 1·10⁻⁵** her parçada  |
| 2. Etkinlik (P1 ↔ R)          | en büyük mutlak fark, parça başına                                              | bilgi (≤ 1·10⁻⁴ beklenir) |
| 3. Vuruş eşleşmesi (P1 ↔ R)   | ±1 kare eşleşme oranı, üç sınıf ayrı ayrı                                       | **≥ %99**                 |
| 4. F farkı (P1 ↔ R)           | \|F_P1 − F_R\|, üç sınıf                                                        | **≤ 0,005**               |
| 5. Ürünün yolu (P2 ↔ R)       | ±1 kare eşleşme oranı ve \|F_P2 − F_R\|, üç sınıf                               | **≥ %99** ve **≤ 0,005**  |
| 6. Pencere etkisi (P1 ↔ P1t)  | en büyük etkinlik farkı, ±1 kare eşleşme oranı                                  | bilgi                     |
| 7. Yeniden örnekleme (P3 ↔ R) | ±1 kare eşleşme oranı, \|F_P3 − F_R\|                                           | bilgi                     |
| 8. Hız                        | P2'nin şarkı başına duvar saati (çözme + özellik + ağ + tepe), tek iş parçacığı | bilgi                     |

Gerekçeler: 1·10⁻⁵ ton paketiyle aynı (madmom STFT'yi complex64'te, süzgeç çarpımını float32'de yapar; Rust f64'te
yapıp sonda f32'ye çevirir). %99 ve 0,005 çağıranın (davul karnesinin) ayırt ettiği en küçük farkların çok altında
(karnede adaylar arası farklar ≥ 0,02). Etkinlik farkı eşik değil: tract'ın GRU'su ve TensorFlow'unki farklı sırada
toplar, pencere sınırında GRU'nun başlangıç durumu farklıdır; asıl ölçüt vuruşlardır. P2'de madmom'un kanal ortalaması
int16'ya **keserken** (`astype`), program **yuvarlar** (ffmpeg kuralı): en çok 1 LSB fark beklenir; ENST'de madmom float
sinyali doğrudan kullanır, program int16'ya yuvarlar.

**Uyuşmayanlar** parça parça listelenir (parça, sınıf, eşleşmeyen vuruşların zamanı ve iki yolun o karedeki etkinliği):
fark eşiğe yakın etkinlikten mi, pencere sınırından mı, çözmeden mi.

## 5. Ürüne bağlama kuralları (ölçümden bağımsız, yazılı)

- Paket yoksa davul analizi yapılmaz; programın hiçbir davranışı değişmez (testle).
- Paket kuruluysa yalnızca davul parçası hesaplanır (kendi tablosu `drum_hits`, kendi sürümü `VERSIONS.drums`);
  spektrum, ritim, ses yüksekliği, bas, ton eskimez (testle). Paket kaldırılınca saklanan vuruşlar silinir.
- Saklanan yalnızca vuruş anı (kare) ve güç (o karenin etkinliği); ayrılmış ses ya da etkinlik eğrisi saklanmaz.
- Görsel Yönetmen'e bağlama bu işte yok (2. parça; plan `PAKET-SONUC.md`).
