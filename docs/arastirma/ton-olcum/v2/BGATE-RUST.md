# Essentia bgate'in Rust aktarımı: ön kayıt (ölçümden önce yazıldı, 13 Kasım 2026)

Bu bölüm ölçümden **önce** ayrı commit'le depoya girer; kabul ölçütleri, başvuru ve setler sonradan değiştirilmez.
Sonuç aynı dosyanın sonuna, "Sonuç" bölümü olarak eklenir. Ton v2'nin sonucu ([`SONUC.md`](SONUC.md)) programın
içindeki varsayılan ton tespiti için Essentia `KeyExtractor`'ın bgate profilini önerdi (GS 68,0; GTZAN 69,2; bugünkü
`key.rs` 46,5 / 50,8). Bu iş o algoritmanın saf Rust aktarımının resmî Essentia ile aynı sonucu verdiğini gösterir.
Ürünün ton yoluna bağlanmaz (o ayrı PR: önbellekte ton parçasının sürümü).

## Başvuru (resmî Essentia)

- PyPI `essentia 2.1b6.dev1389` (ton v2'deki teker; AGPL-3.0). Kaynak: `MTG/essentia` commit `36ec3d929402`
  (`v2.1_beta5`'ten sonraki 1389. commit, sürüm adı bu sayıdan üretilir: `setup.py`'deki `git describe`). Aktarım bu
  commit'in kaynağından yapılır; tonla ilgili dosyalar (`keyextractor`, `key`, `hpcp`, `spectralwhitening`,
  `spectralpeaks`, `peakdetection`, `spectrum`, `windowing`, `framecutter`) bu commit ile bugünkü `master` (`23ae7bad`)
  arasında değişmedi.
- Çağrı ton v2'nin koşucusundakiyle aynı ([`kosucu.py`](kosucu.py)): `es.MonoLoader(filename, sampleRate=44100)()` →
  `es.KeyExtractor(profileType="bgate")` (diğer her şey varsayılan: çerçeve 4096, adım 4096, Hann, tepe eşiği 0,0001,
  en çok 60 tepe, 25–3500 Hz, HPCP 12 kutu, kosinüs ağırlık, 4 harmonik, akort 440 Hz, pcp eşiği 0,2, ortalama ayar
  düzeltmesi açık, `usePolyphony` ve `useThreeChords` kapalı). Ton = (tonik, kip), güven = `strength`.
- Resmî Essentia bu işte aynı seslerle **yeniden çalıştırılır**; ton v2'nin kayıtlı sonuçlarıyla (`sonuclar/`) aynı
  olup olmadığı da yazılır (Essentia sessiz çerçeveye tohumsuz gürültü ekler: tekrar edilebilirlik denetimi).

## Rust aktarımı (ölçülen)

`src-tauri/src/analysis/key_bgate.rs`, `ton_olcum bgate` alt komutuyla. Ses **programın kendi çözme yoluyla** açılır:
`Decoder::open` → kanalların ortalaması (Essentia `MonoMixer` "mix") → 44,1 kHz değilse programın dönüştürücüsüyle
(`audio::resample::Converter`) 44,1 kHz → `key_bgate`. Hesap `f64` (Essentia `float`).

## Veri

Ton v2'deki ve ton karnesindeki setler, aynı parçalar ve etiketler ([`../README.md`](../README.md)):

1. **GiantSteps Key (GS), 604 parça**: JKU yedeğinden, her dosya deponun MD5'iyle denetlenir.
2. **GTZAN, 837 etiketli parça**: `marsyas/gtzan` `genres.tar.gz`, SHA-256 `b28cc067…af057531` denetlenir; sesler
   22 050 Hz (iki yolda da 44,1 kHz'e çevrilir: Essentia libsamplerate "kalite 1", Lyraska rubato).

GSMTG bu işte ölçülmez.

## Kabul ölçütleri (her set ayrı; hepsi sağlanmalı)

Rust aktarımı (programın çözme yolu) ile resmî Essentia, aynı parçalarda:

1. **Aynı ton** (tonik + kip) oranı **≥ %99** (GS'de en çok 6, GTZAN'da en çok 8 farklı parça).
2. **MIREX ağırlıklı puanı farkı ≤ 0,5 puan** (mir_eval 0.8.2 kuralı, `ton_olcum degerlendir`; mutlak fark).
3. **Güven ilintisi:** parça başına `strength` değerlerinin Pearson ilintisi **r ≥ 0,99**; en büyük ve ortanca mutlak
   fark da yazılır.

Uyuşmayan her parça tek tek yazılır: iki tonun ilk iki korelasyonu (ne kadar yakındı), çözme farkı mı algoritma
farkı mı (aşağıdaki tanı ile).

## Tanı (kabul vermez)

Aktarımın kendisini çözücüden ayırmak için: Essentia'nın `MonoLoader` çıktısı (float32) dosyaya yazılır ve Rust
aktarımı **aynı örneklerde** çalıştırılır (`ton_olcum bgate-ham`). Burada beklenen fark yalnızca `float`–`f64` yuvarlama
farkıdır. Ayrıca birkaç parçada çerçeve başına HPCP, Essentia'nın standart algoritmalarıyla (`FrameCutter` →
`Windowing` → `Spectrum` → `SpectralPeaks` → `SpectralWhitening` → `HPCP`) karşılaştırılır.

## Kabul tutmazsa

Neden bulunur ve aktarım düzeltilir; **ölçüt değiştirilmez**. Düzeltme aynı setlerde yeniden doğrulanacağı için,
nedeni bulmakta incelenen parçalar (kimlikleriyle) sonuçta yazılır. Aktarımın hiçbir sabiti sonuca bakılarak
"ayarlanmaz": tek doğru Essentia'nın kaynak kodudur; düzeltme yalnızca koda aykırı bir aktarım hatasını giderir.

## Hız (bilgi)

Parça başına süre, tek iş parçacığı, aynı makine: (a) çözme + bgate, (b) yalnızca bgate (çözülmüş örnekler
üzerinde), (c) aynı örnekler üzerinde bugünkü `key.rs` kroması (`ChromaAnalyzer`) + tonu. Resmî Essentia'nın süresi de
(C++ tekeri, çözme dahil) yazılır.
