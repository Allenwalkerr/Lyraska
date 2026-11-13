# Ton paketi: Rust girişinin ön kaydı (ölçümden önce yazıldı, 13 Kasım 2026)

Bu dosya, "Ton paketi"nin (madmom ton ağı, yerel paket; [`SONUC.md`](SONUC.md) öneri 2) Rust'ta yazılan girişi
ölçülmeden **önce** ayrı commit'le depoya girer. Ölçüt ve eşikler sonradan değiştirilmez; sonuç ayrı bölüm olarak
`PAKET-SONUC.md`'ye yazılır.

## Ölçülen

1. **Özellik matrisi (giriş eşitliği).** Lyraska'nın saf Rust özellik çıkarımı (`analysis/key_features.rs`: 44,1 kHz
   mono int16, 8192 örnek Hann, 5 kare/sn, 24 bant/oktav 65–2100 Hz logaritmik üçgen süzgeç takımı, log10(1 + x);
   madmom 0.16.1 `CNNKeyRecognitionProcessor`'ün ön işlemcileri) ile ton v2'nin numpy aktarımı
   (`madmom_cnn.spectrogram`, madmom'un resmî test çıktısıyla 1,4·10⁻⁷ içinde aynı) **aynı int16 girdide**
   karşılaştırılır. Girdi madmom'un kendi yükleyicisinin çağrısıdır (`ffmpeg -f s16le -ac 1 -ar 44100`).
2. **Ağın sonucu (aynı girdi).** Rust özellikleri + tract ile çalışan ONNX (ton v2'deki `madmom_onnx.py`'nin çıktısı)
   → 24 olasılık ve ton; ton v2'nin sonuç dosyalarındaki (`sonuclar/*-madmom.jsonl`) `olasilik` ve `tahmin` ile.
3. **Ürünün yolu (uçtan uca).** Programın kendi çözücüsü (`Decoder`, symphonia), kanal ortalaması, gerekirse
   44,1 kHz'e yeniden örnekleme (`audio::resample`), int16'ya yuvarlama, akan özellik çıkarımı, ağ → şarkının tonu;
   ton v2'nin `tahmin`'iyle karşılaştırılır. Bu karşılaştırmada iki yolun çözücüsü (ffmpeg ↔ symphonia) ve
   yeniden örnekleyicisi (swresample ↔ rubato) farklıdır: sayısal eşitlik beklenmez, ton beklenir.

## Veri

- **GTZAN:** ton karnesinin 837 etiketli parçası; arşiv SHA-256 `b28cc067…af057531` (Hugging Face `marsyas/gtzan`).
- **GiantSteps Key (604):** ton v2 sesleri JKU yedeğinden aldı; bu oturumun ağ kuralı o adresi (www.cp.jku.at)
  kapatıyor. Yedek kaynak: Hugging Face `ltuncay/chime-giantsteps-key`, `test` bölümü (604 parça, Beatport önizlemeleri
  44,1 kHz stereo float WAV olarak). Bu sesler ton v2'nin çözdüğü LOFI mp3'lerin başka bir çözücüyle çözülmüş
  hâlidir (çözücü ve baştaki gecikme bilinmiyor): 1. ve 2. ölçüm bu sette **aynı WAV'dan** üretilen int16 ile yapılır
  (iki yol aynı girdiyi görür); 3. ölçümün ton v2'yle karşılaştırması bu yüzden "girdi farklı" notuyla yazılır.
  GiantSteps sesi hiç alınamazsa yalnızca GTZAN raporlanır ve bu açıkça yazılır.

## Kabul (önceden yazılı)

| Ölçüm              | Ölçüt                                                                        | Eşik                                |
| ------------------ | ---------------------------------------------------------------------------- | ----------------------------------- |
| 1. Özellik matrisi | her parçada kare sayısı aynı; en büyük mutlak fark (bütün kareler, 105 bant) | **≤ 1·10⁻⁵** her parçada            |
| 2. Ağ, aynı girdi  | ton (argmax) ton v2'nin `tahmin`'iyle aynı                                   | **≥ %99,5** (GTZAN ve GS ayrı ayrı) |
|                    | 24 olasılığın en büyük farkı (jsonl 6 basamağa yuvarlı)                      | bilgi (≤ 5·10⁻⁶ beklenir)           |
| 3. Ürünün yolu     | ton ton v2'nin `tahmin`'iyle aynı                                            | **≥ %99,5** (GTZAN ve GS birlikte)  |
|                    | MIREX ağırlıklı puan (`ton_olcum degerlendir`), tam doğru, Camelot komşuluğu | bilgi (ton v2: GS 73,0, GTZAN 69,7) |

Gerekçeli tolerans: 1·10⁻⁵, özelliklerin büyüklüğüne (log10(1 + x), çoğu 0–3) göre float32'nin birkaç birimidir; numpy
yolu STFT'yi complex64'te, süzgeç çarpımını float32'de yapar, Rust yolu f64'te (CLAUDE.md: iç işlem f64) yapıp sonda
f32'ye çevirir. Fark bundan büyükse yöntemde ayrılık var demektir.

**Uyuşmayanlar** (ton ya da eşik dışı fark) parça parça listelenir: parça, iki ton, iki yolun en büyük iki olasılığı.
Ürünün yolunda uyuşmayan bir parça varsa aynı parçanın 2. ölçümdeki sonucu da yazılır (fark girişten mi, çözücüden mi).

## Ürüne bağlama kuralları (ölçümden bağımsız, yazılı)

- Paket yoksa ton bugünkü yolla (`key.rs`) bulunur; hiçbir şey değişmez (testle).
- Paket kuruluysa yalnızca ton parçası yeniden hesaplanır (spektrum, ritim, ses yüksekliği, bas eskimez).
- Güven: ağın en büyük olasılığı p. Ton v2'nin kalibrasyonu p ≥ 0,30'u önerdi; ürünün tek "gösterme" eşiği
  `KEY_CONFIDENCE_MIN` = 0,35 olduğundan p parça parça doğrusal olarak ürünün ölçeğine taşınır: p = 0,30 ↔ 0,35,
  p = 1 ↔ 1, p = 0 ↔ 0. Seçici aynı eşiği ve aynı `MusicalKey` tipini kullanır.
