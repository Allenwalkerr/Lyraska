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

## Sonuç (13 Kasım 2026)

Ölçüm ön kayıt commit'inden (`5d70e78`, ölçümden önce push edildi) sonra yapıldı; ölçütler, başvuru ve setler
değiştirilmedi. Aktarımın hiçbir sabiti ölçümden sonra değiştirilmedi: ilk ölçüm kabulü verdi, düzeltme gerekmedi
(ayarlamada hiçbir parça kullanılmadı). Sesler: GS 604/604 MD5 tuttu, GTZAN arşivi SHA-256 `b28cc067…af057531`.

- **Resmî Essentia yeniden çalıştırıldı:** 1441 parçanın hepsinde ton ve güven ton v2'nin kayıtlı sonuçlarıyla
  (`../sonuclar/*-essentia-bgate.jsonl`) **birebir aynı** (güven farkı 0). Sessiz çerçeve gürültüsü sonucu etkilemiyor.
- Sonuç dosyaları: [`bgate/sonuclar/`](bgate/sonuclar/) (programın yolu: `*-bgate-rust.jsonl` ve `degerlendir`
  çıktıları; tanı: `*-bgate-rust-essentia-sesi.jsonl`). Karşılaştırma: [`bgate/karsilastir_bgate.py`](bgate/karsilastir_bgate.py).
  Rust sonuçlarının puanı `mireval_denetim.py` ile mir_eval 0.8.2'ye karşı yeniden hesaplandı: iki dosyada fark 0.

### Kabul (programın çözme yolu, ön kayıttaki üç ölçüt)

| Set (parça) |    Aynı ton (≥ %99)     | MIREX: Essentia → Rust (fark ≤ 0,5) | Güven Pearson r (≥ 0,99) | Güven farkı en büyük / ortanca | Karar     |
| ----------- | :---------------------: | :---------------------------------: | :----------------------: | :----------------------------: | --------- |
| GS (604)    | **604 / 604 (%100,00)** |      68,00 → 68,00 (**+0,00**)      |       **0,99977**        |       0,0247 / 8,9·10⁻⁵        | **KABUL** |
| GTZAN (837) | **836 / 837 (%99,88)**  |      69,21 → 69,33 (**+0,12**)      |       **1,00000**        |       0,0010 / 6,0·10⁻⁶        | **KABUL** |

`degerlendir` (programın yolu): GS ağırlıklı 68,0 (GA 64,6–71,3), tam doğru %61,3, Camelot komşuluğu %78,3; GTZAN 69,3
(66,5–72,1), %63,1, %76,8. Ton v2'deki Essentia satırıyla aynı (bugünkü `key.rs`: 46,5 / 50,8).

### Tanı: aktarımın kendisi (Essentia'nın çözdüğü örneklerde)

| Set   | Aynı ton             | MIREX fark | Güven farkı en büyük / ortanca |
| ----- | -------------------- | :--------: | :----------------------------: |
| GS    | **604 / 604 (%100)** |    0,00    |      3,8·10⁻⁵ / 1,7·10⁻⁷       |
| GTZAN | **837 / 837 (%100)** |    0,00    |      4,6·10⁻⁶ / 1,3·10⁻⁷       |

Aynı örneklerde 1441 parçanın hepsi aynı ton; güven farkı `float`–`f64` yuvarlaması düzeyinde. Programın yolundaki
farkların hepsi **çözme ve hız çevirmeden** geliyor, algoritmadan değil.

### Uyuşmayan parça ve farkların nedeni

| Parça        | Etiket  | Essentia (güven)  | Rust, programın yolu (güven) | Rust en iyi majör / minör | Neden                                                                                                                                                                                                                                                                    |
| ------------ | ------- | ----------------- | ---------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| hiphop.00044 | G majör | C majör (0,83807) | G majör (0,83798)            | 0,83798 / 0,73297         | GTZAN 22 050 Hz; hız çevirici farkı. C majör ile G majörün ilintisi programın yolunda 0,837942 / 0,837975 (fark 3·10⁻⁵), Essentia'nın sesinde 0,838073 / 0,837979: neredeyse eşit iki ton yer değiştirdi. Essentia'nın sesinde Rust da C majör der (güven farkı 4·10⁻⁷). |

- **GTZAN:** Essentia sesi libsamplerate ("kalite 1") ile 44,1 kHz'e çeviriyor, program rubato ile (`Converter`);
  çıkışlar bir örnek farklı uzunlukta (837'sinde de +1) ve süzgeçleri farklı. Güvene etkisi en çok 0,001.
- **GS:** 34 mp3'te programın çözücüsü (symphonia) FFmpeg'den 1105–1695 örnek **uzun** ses veriyor (kalan 570'inde
  uzunluk aynı). Fark büyük olasılıkla mp3'ün kodlayıcı gecikmesi ve dolgusu (1105 = 576 + 529, LAME'in bilinen
  gecikmesi): FFmpeg atıyor, symphonia bu dosyalarda atmıyor (doğrulanmadı; ayrı iş). Çerçeve ızgarası kaydığı için
  güven değişiyor (en çok 0,025, ortanca 0,0034); 34'ünde de ton aynı. Uzunluğu aynı 570 parçada güven farkı en çok
  0,0064, ortanca 8·10⁻⁵ (mp3 çözücülerinin sayısal farkı).

### Hız (parça başına, tek çekirdek, aynı bulut makinesi; Intel Xeon 2,1 GHz)

| Set (süre)        | Çözme | 44,1 kHz'e çevirme | **bgate** | Bugünkü `key.rs` (kroma + ton, dosyanın kendi hızında) | Resmî Essentia (çözme dahil) |
| ----------------- | :---: | :----------------: | :-------: | :----------------------------------------------------: | :--------------------------: |
| GS (119,6 sn mp3) | 0,167 |   0,026 (kopya)    | **0,120** |                         0,081                          |            0,298             |
| GTZAN (30 sn wav) | 0,004 |       0,013        | **0,026** |               0,011 (22 050 Hz örnekler)               |            0,288             |

bgate, `key.rs`'in kromasından ~1,5 kat yavaş (GS), şarkının bir dakikası için ~0,06 sn. `key.rs`'in süresi yalnızca
`ChromaAnalyzer` + ton (tam analizden ayrı); aynı koşuda verdiği tonlar ton karnesindekilerle 1441/1441 aynı.

### Kalan (sonraki PR)

- **Yapıldı (13 Kasım 2026, [`BGATE-URUN.md`](BGATE-URUN.md)): eşik 0,85, ürünün paketsiz yolu.** Ürüne bağlama: tam analiz geçişinde `BgateAnalyzer::push` (durum 12 sayı; 44,1 kHz değilse dönüştürücüyle),
  önbellekte yalnız ton parçasının sürümü; seçicinin ton ağırlığı ve güven eşiği yeni güvene göre (ton v2: eşik 0,85).
- symphonia'nın bazı mp3'lerde kodlayıcı gecikmesini atmaması (tonu değiştirmedi; başka analizler için ayrıca bakılmalı).

### Testlerin bozma denemesi (13 Kasım 2026, bağımsız incelemeden sonra)

İnceleme, üç sentetik akorun (temiz harmonikler, çerçevede < 60 tepe, hepsi eşiğin çok üstünde, 40–3000 Hz arası)
aktarımdaki 28 bozmadan 11'ini yakalamadığını buldu. Eklenenler, hepsi resmî Essentia'nın çıktısıyla
([`bgate/ref_sentetik.py`](bgate/ref_sentetik.py), [`bgate/ref_birim.py`](bgate/ref_birim.py); ses dosyası yok):

- **Zor karışım** (dördüncü başvuru): 14 notalı iki akor, 8 harmonik, her kısmi sesin %3 kaymış 0,02 katı eşi,
  tohumlu gürültü; çerçevede 60 tepe sınırına ulaşır, 27,5 Hz'ten 3,49 kHz'e kısmi sesler. Ton, güven ve
  **eşikten önceki** ortalama HPCP (12 kutunun hepsi, sınır 10⁻⁵) karşılaştırılır; önceki testler eşik sonrası HPCP'ye
  baktığı için 0,2'nin altındaki kutulardaki farkı göremiyordu.
- **`SpectralPeaks` birim başvurusu:** elle kurulmuş iki spektrum (58 tepe: 32 Hz, 3–3,5 kHz, 0,0003–0,0005 genlik;
  62 tepe: sıralamanın 60. ve 61.'si eşit genlikte).
- **`SpectralWhitening` birim başvurusu:** düz spektrumda zarfa göre +6, −6, −35, −45 dB tepeler, biri 3450 Hz'te.
- **Kip eşitliği:** `prefers_major` ayrı işlev oldu (`key.cpp` 371–385); eşitlikte minör.

| Bozma                       | Sonuç                                        |
| --------------------------- | -------------------------------------------- |
| beyazlatma eşiği −30 → −40  | yakalandı (beyazlatma)                       |
| beyazlatma sınırı ×1,2 → ×1 | yakalandı (beyazlatma)                       |
| −200 → −100                 | yakalandı (beyazlatma)                       |
| zarfın son noktası          | **kaçtı** — etkisiz kod (aşağıda)            |
| en çok tepe 60 → 40         | yakalandı (tepeler)                          |
| tepe eşiği 10⁻⁴ → 10⁻³      | yakalandı (tepeler)                          |
| alt frekans 25 → 40 Hz      | yakalandı (tepeler, Essentia başvurusu)      |
| üst frekans 3500 → 3000 Hz  | yakalandı (tepeler, Essentia başvurusu)      |
| eşitlikte majör             | yakalandı (kip eşitliği)                     |
| eşit genlikte ters sıralama | yakalandı (tepeler)                          |
| `lin2db` sınırı −100 → −120 | **kaçtı** — bu zincirde gözlenemez (aşağıda) |

Kaçan ikisi KeyExtractor ayarlarında sonucu değiştiremez:

- **Zarfın son noktası** (4200 Hz): yalnızca 4100–4200 Hz arasındaki tepelerin ara değerinde kullanılır, ama
  4100 Hz'in üstündeki tepenin düzeyi zarfa bakılmadan aynen kalır (`spectralwhitening.cpp` 135–139) ve tepeler zaten
  3500 Hz'te biter.
- **`lin2db` sessizlik sınırı:** yalnızca 10⁻¹⁰'un altındaki değeri etkiler. Tepeler 10⁻⁴ eşiğinin üstündedir (düzey
  > −80 dB); zarf o sınıra inerse (−200 ya da −240 dB) tepe zarfın üstünde kalır ve iki durumda da düzeyi 0 olur.
