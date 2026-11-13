# Davul paketi: eşdeğerlik sonucu (13 Kasım 2026)

Ön kayıt: [`PAKET-ON-KAYIT.md`](PAKET-ON-KAYIT.md) (commit `a8adfd3`, ölçümden önce). Bu belge ölçümden sonra yazıldı;
ölçüt ve eşikler değişmedi, sapmalar §5'te. Ses, ağırlık ve ONNX depoya girmedi; sayılar
[`sonuclar/paket/`](sonuclar/paket/) altında (`mdb.json`, `enst.json`: parça başına özellik ve etkinlik farkı, sınıf
başına eşleşme ve F, uyuşmayan her vuruş; `onnx-keras-mdb.json`; `sure-P2.jsonl`).

## 1. Kısa cevap

- **Lyraska'nın kendi yolu resmî ADTOF'la aynı vuruşları veriyor.** Ön kayıtlı bütün ölçütler iki sette de tuttu.
- Pencereler olmadan (P1t) Rust + tract resmî TensorFlow'la **vuruş vuruş aynı** (%100 eşleşme, F farkı 0); kalan tek
  fark ağı 40 sn'lik pencerelerle çalıştırmaktan (P1: eşleşme ≥ %99,59, F farkı ≤ 0,0016). Programın kendi çözme yolu
  (P2) ve 48 kHz'ten yeniden örnekleme (P3) bunu pek değiştirmiyor (≥ %99,29, ≤ 0,0016).
- Hız (bulut, Intel Xeon 2,1 GHz, AVX-512, tek iş parçacığı): ürünün yolu gerçek zamanın **0,026–0,029 katı** (4 dk şarkı
  ≈ 7 sn; çözme + özellik + ağ + tepe). Bellek: 72 sn'lik şarkıda en çok 196 MB (bütün süreç). Sahibinin Ryzen'inde
  ölçülmedi (DOGRULAMA I5).

## 2. Düzenek

- Setler davul karnesinin aynısı ([`hazirla.py`](hazirla.py)): **MDB-Drums** tam karışım 23 parça (1 308,8 sn; ses
  özeti karnedekiyle aynı, `59b2ea11…891ec`), **ENST-Drums** `wet_mix` + `accompaniment` 64 parça (3 653,0 sn, float32).
- **R** (referans): ADTOF commit `b3968fb3`, TensorFlow 2.18.1 + `tf_keras` 2.18, madmom 0.17.dev0 (GitHub `27f032e8`),
  [`adtof_resmi.py`](adtof_resmi.py) değiştirilmeden. R'nin F'si karnenin C1'iyle aynı çıktı (MDB 0,847 / 0,708 / 0,849;
  ENST 0,815 / 0,666 / 0,819): kurulum doğru.
- **P1, P1t:** madmom'un `SignalProcessor` çıktısı ([`paket_sinyal.py`](paket_sinyal.py)) → `examples/davul_paket.rs port`;
  **P2:** `davul_paket urun` (`drums::analyze`'ın aynısı); **P3:** `davul_paket 48k` (programın `Converter`'ıyla 48 kHz
  float WAV) → `urun`. Karşılaştırma [`paket_karsilastir.py`](paket_karsilastir.py) (mir_eval 0.8.2 `match_events`).
- Model: `davul-modeli.onnx` (`src-tauri/davul-modeli/onnx_cevir.py`, SHA-256 `6aa77154…ba82cc87`, 1 803 570 bayt),
  tract 0.23.9; pencere 4 000 kare, ısınma 412.

## 3. Sonuçlar

### 3.1 Giriş ve ağ

| Ölçüm                                    | MDB         | ENST      | Eşik       |
| ---------------------------------------- | ----------- | --------- | ---------- |
| 1. Özellik: kare sayısı aynı             | 23 / 23     | 64 / 64   | hepsi      |
| 1. Özellik: en büyük fark (84 bant)      | 4,77·10⁻⁷   | 4,77·10⁻⁷ | ≤ 1·10⁻⁵ ✔ |
| 2. Etkinlik P1 ↔ R, en büyük             | 0,169       | 0,281     | bilgi      |
| Etkinlik P1t ↔ R (pencere yok), en büyük | 2,98·10⁻⁶   | 3,37·10⁻⁵ | bilgi      |
| 6. Etkinlik P1t ↔ P1 (pencere etkisi)    | 0,169       | 0,281     | bilgi      |
| ONNX (onnxruntime) ↔ Keras, en büyük     | 2,71·10⁻⁶   | ölçülmedi | bilgi      |
| `tf2onnx` 1.17 ONNX ↔ elle yazılan ONNX  | 0 (bit bit) | ölçülmedi | bilgi      |

Etkinlik farkının tamamı pencereden: pencere yokken tract'ın ağı TensorFlow'unkiyle 3·10⁻⁵ içinde. Pencere sınırında
GRU'nun durumu sıfırdan başlıyor; 412 karelik ısınma çoğu yerde yetiyor, bazı karelerde etkinlik 0,28'e kadar oynuyor (hangi seste,
incelenmedi).

### 3.2 Vuruşlar (±1 kare eşleşme; F ±50 ms, parçalar toplanarak)

Eşleşme = eşleşen / max(|R|, |P|); parantezde eşleşen / toplam. F_R: R'nin işaretlere göre F'si.

| Set  | Sınıf  | F_R    | P1 eşleşme             | P1 ΔF  | P1t     | P2 eşleşme             | P2 ΔF  | P3 eşleşme | P3 ΔF  |
| ---- | ------ | ------ | ---------------------- | ------ | ------- | ---------------------- | ------ | ---------- | ------ |
| MDB  | kick   | 0,8470 | %99,72 (1 780 / 1 785) | 0,0016 | %100, 0 | %99,72 (1 780 / 1 785) | 0,0016 | %99,66     | 0,0014 |
| MDB  | snare  | 0,7080 | %99,95 (1 955 / 1 956) | 0,0002 | %100, 0 | %99,95 (1 955 / 1 956) | 0,0002 | %99,95     | 0,0002 |
| MDB  | hi-hat | 0,8486 | %99,79 (2 426 / 2 431) | 0,0009 | %100, 0 | %99,79 (2 426 / 2 431) | 0,0009 | %99,79     | 0,0009 |
| ENST | kick   | 0,8149 | %99,83 (5 267 / 5 276) | 0,0003 | %100, 0 | %99,47 (5 256 / 5 284) | 0,0009 | %99,51     | 0,0009 |
| ENST | snare  | 0,6658 | %99,59 (4 084 / 4 101) | 0,0009 | %100, 0 | %99,34 (4 072 / 4 099) | 0,0001 | %99,34     | 0,0002 |
| ENST | hi-hat | 0,8189 | %99,59 (8 200 / 8 234) | 0,0002 | %100, 0 | %99,31 (8 188 / 8 245) | 0,0005 | %99,29     | 0,0006 |

Kabul (ön kayıt §4): P1 ve P2'de eşleşme ≥ %99 ✔ (en düşük %99,31), |ΔF| ≤ 0,005 ✔ (en büyük 0,0016). P3 bilgi.

**Uyuşmayanlar** (`*.json` → `uyusmayanlar`, parça / sınıf / hangi yolda / zaman): P1'de MDB 12, ENST 62 vuruş. Hepsi
pencere sınırının birkaç saniyesinde (sınıra uzaklık ortanca MDB 3,2 sn, ENST 1,8 sn; en çok 17,6 sn) ve etkinliği eşiğe
yakın vuruşlar (eşiğe uzaklık ortanca 0,06): örneğin `BebopJazz` 37,75 sn trampet, `salsa` 32,96–40,90 sn hi-hat (ilk
pencere sınırı 31,8–35,9 sn). P2'de ENST'deki fazlalık (141) büyük olasılıkla programın int16'ya yuvarlamasından (madmom float
WAV'ı çevirmeden okur); bu ayrıca ölçülmedi.

### 3.3 Hız ve bellek (bulut)

| Yol                                   | Ses        | Duvar saati | Oran (duvar / ses) | En kötü parça |
| ------------------------------------- | ---------- | ----------- | ------------------ | ------------- |
| P2, MDB (23)                          | 1 308,8 sn | 33,9 sn     | 0,026              | 0,035         |
| P2, ENST (64)                         | 3 653,0 sn | 107,1 sn    | 0,029              | 0,042         |
| R (TensorFlow, madmom; 87, çok iş p.) | 4 961,7 sn | —           | 0,035              | —             |

P2 tek iş parçacığı (tract), plan kurma dahil. **Plan notu (bağımsız inceleme):** resmî ADTOF şarkıyı
`limitInputSize` = 60 000 kareye (10 dk) kadar tek parçada, ötesini ısınma 412'yle pencereler; Lyraska 4 000 karelik
pencereyle (ön kayıtta yazılı, ΔF ≤ 0,0016). 4 000 karelik plan bir kez kurulup paylaşılır, ama **pencereden kısa (≤ 40
sn) her şarkı için kendi uzunluğunda yeni bir tract planı kurulur**; bu kurma süresi yukarıdaki sürelerin içindedir, ayrı
ölçülmedi. Kısa şarkılar çoksa ilk iyileştirme adayı (ör. birkaç sabit uzunluğa yuvarlayıp sona hizalamak). 72 sn'lik ENST parçasında
sürecin en büyük belleği 196 MB. Program arka planda bunun yarısı hızla çalışır (zamanın yarısı bekleme). Sahibinin
Ryzen 7 7435HS'inde (AVX2, VNNI yok) ölçülmedi: DOGRULAMA I5.

## 4. Ne yapıldı, ne yapılmadı

- Ürüne bağlandı: Ayarlar → Davul paketi, arka planda yalnızca davul parçası (`drum_hits`, `VERSIONS.drums`), kaldırınca
  silinir. Görsel Yönetmen'e bağlanmadı (§6).
- Ölçülmedi: sahibinin bilgisayarında hız; sahibinin kütüphanesi (Türk müziği, elektronik, hip-hop); pencere boyu ve
  ısınma payının başka değerleri (ön kayıtta tek değer vardı; pencere etkisini küçültmek ayrı bir iş, §6).

## 5. Ön kayıttan ve iş tanımından sapmalar

1. **Dönüşüm `tf2onnx` yerine elle** (iş tanımı "Keras ağırlığı → tf2onnx → ONNX" diyordu; ön kayıt yazılırken yol
   zaten elle yazılan ONNX'ti): `onnx_cevir.py` Keras'ın ağırlık dosyasını TensorFlow'suz okur ve ağı ONNX düğümleriyle
   kurar (ton paketinin kalıbı). Gerekçe: sahibinin bilgisayarında TensorFlow (~600 MB, Windows'ta karmalı gereksinim)
   gerekmez; katlama olmadığı için çıktı her makinede bayt bayt aynı (onnx 1.22 ve 1.23'te aynı SHA-256; BILGI-BIRIKIMI
   "ONNX dönüşümünü SHA-256 ile denetleyeceksen sabit katlamayı kapat"). `tf2onnx` 1.17.0 aynı Keras modelinden çevrildi:
   onnxruntime'da elle yazılanla **bit bit aynı** çıktı (MDB 23 parça; [`paket_onnx.py`](paket_onnx.py)).
2. Ön kayıttan önce, geliştirme sırasında rastgele girişte bir ONNX ↔ Keras denetimi yapıldı (T = 37, 500, 3 000 kare;
   fark ≤ 1·10⁻⁶); kabul ölçütlerine girmedi.
3. ENST'de R float32 WAV'ı okur (madmom int16'ya çevirmez); P1 aynı float sinyali int16 ölçeğinde (×32767) aldı (ön
   kayıt §2'deki tanım).

## 6. 2. parçanın planı: Görsel Yönetmen'e bağlama (yazılı; bu işte uygulanmadı)

Karnenin §5.3 çerçevesi; ayrı, küçük PR, önce testler.

1. **Veri yolu.** `drums::load` çalan ve sıradaki şarkı için (önbellekte varsa) `Spectrogram`'ın yanında taşınır
   (`Option<Arc<DrumHits>>`); paket yoksa ya da şarkı henüz hesaplanmadıysa `None`: Yönetmen bugünkü gibi çalışır. Çalan
   şarkının davul parçası yoksa oynatıcı beklemez; arka planda çalan şarkıyı öne almak ayrı karar (Ryzen'deki süre
   bilinince).
2. **Nabzın türü.** `Choreography::build` davul vuruşlarını alır; `Rhythm`'e `drum` (son nabzın türü: yok / bas davul /
   trampet) ve `drum_pulse` (o türün sönümü) eklenir. Nabzın **zamanı** bugünkü gibi vuruş ızgarasından (`pulses`); davul
   yalnızca nabzın **türünü** seçer: nabız anının ±30 ms'sinde bas davul varsa "bas davul", yoksa trampet varsa
   "trampet", yoksa "yok".
3. **Varsayılan mod:** sınır yok (CLAUDE.md "Görsel güvenlik"): her bas davul ve trampet vuruşu ayrı olay olabilir
   (`drum_pulse`, vuruşun gücüyle ölçekli).
4. **Güvenli mod:** toplam nabız bugünkü gibi **≤ 1/sn** (`SAFE_PULSE_INTERVAL`, `safe_pulses`); davul yalnızca seçilen
   güvenli nabzın türünü belirler, yeni parlama kaynağı eklemez (`drum_pulse` = `pulse`). **Hi-hat parlaklığa
   bağlanmaz:** yalnızca dokuya (`texture.motion`, hız sınırlı). Parlaklık hız sınırlı değerlerden.
5. **Testler:** paket yokken `DirectorFrame` bugünküyle bit bit aynı; güvenli modda davul olaylı sentetik şarkıda (her
   8'likte hi-hat, her vuruşta bas davul) nabızlar arası ≥ 1 sn ve hi-hat'in parlaklığa etkisi yok; her sahnenin güvenli
   mod parlama testi aynen geçer (`check:scenes`); bas davul ile trampetin aynı andaki nabzı "bas davul".
6. **Arayüz:** `bindings/` yeniden üretilir; hangi sahnenin davula nasıl tepki vereceği görsel karardır, önizleme
   videosuyla sahibine sorulur (BILGI-BIRIKIMI §7).
7. **Pencere etkisi** (bu ölçümün tek fark kaynağı): ısınmayı uzatmak (ör. 1 000 kare) ya da pencereyi büyütmek ayrı,
   ön kayıtlı bir denemeyle; maliyet (süre, bellek) ve eşleşme birlikte ölçülür.
