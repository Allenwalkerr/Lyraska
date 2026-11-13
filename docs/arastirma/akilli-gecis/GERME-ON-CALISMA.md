# Zaman germe (P6) — ön çalışma

> **Sonraki ölçüm (13 Kasım 2026):** Rubber Band ve Bungee eklendi, gerçek müzikle ve ön kayıtla ölçüldü; karar
> [p6-germe/SONUC.md](../p6-germe/SONUC.md) (öneri Bungee; Signalsmith ikinci). Bu belgedeki "Signalsmith yavaşlatırken keskin vuruşu bozuyor olabilir"
> işareti orada görülmedi (enerji zarfıyla ölçüldü).

11 Kasım 2026. Yol haritası §3.9 (P6, perdeyi bozmadan tempo eşitleme) için ölçüme dayalı ön çalışma. **Programa
hiçbir şey bağlanmadı**; ses yoluna, oynatıcıya, `deny.toml`'a ve `UCUNCU-TARAF.txt`'a dokunulmadı. Ölçümler bulutta,
sentetik seslerle yapıldı: **sahibinin kulağı ve işlemcisi yerine geçmez** (kabul ölçütü (b) ve (c) sahibinde).

## 1. Adaylar

Kaynak: crates.io API'si (11 Kasım 2026) ve indirilen kaynak paketleri. "Doğrulamadım" yazan yer bakılmamıştır.

| Aday                                                               | Sürüm, son güncelleme | Lisans (crate / dosya)                                                  | Dil, yapı                                                                                 | `deny.toml`'da | Durum                                                                                                                        |
| ------------------------------------------------------------------ | --------------------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | -------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `signalsmith-stretch`                                              | 0.1.3, 18 Eyl 2025    | MIT; `LICENSE.md` ve C++ `LICENSE.txt` MIT                              | C++14 (`cc`) + `bindgen` (derleme sırasında libclang gerekir)                             | MIT var        | Ölçüldü. 187 bin indirme. Sarmalayıcı `unsafe impl Send/Sync` der.                                                           |
| `wsola`                                                            | 0.3.0, 24 Eki 2026    | MIT (yalnızca crate meta verisi; kaynakta ayrı dosya yok, README "MIT") | Saf Rust, tek bağımlılık `thiserror`                                                      | MIT var        | Ölçüldü. Konuşma için ayarlı (README). 18 bin indirme.                                                                       |
| `timestretch` (+ `timestretch-core`)                               | 0.16.0, 29 Eki 2026   | MIT (`LICENSE` ana pakette; `-core` pakette dosya yok, meta MIT)        | Saf Rust ("mostly safe"), `rustfft` kullanır; macOS için isteğe bağlı Accelerate (kapalı) | MIT var        | Ölçüldü. 41 bin indirme. Çok genç API (0.16, sürüm başına kırıcı değişiklik: "eski profiller kaldırıldı").                   |
| `ssstretch`                                                        | 0.1.0, 1 Mar 2025     | MIT                                                                     | Signalsmith'in `cxx` sarmalayıcısı, C++14                                                 | MIT var        | Ölçülmedi: aynı C++ kodu, başka sarmalayıcı, 8,7 bin indirme; `signalsmith-stretch`'e üstünlüğü yok.                         |
| `bungee-rs` / `bungee-sys`                                         | 0.1.1, 2025           | MPL-2.0 (ikisi de)                                                      | Bungee (C++) bağlayıcısı                                                                  | MPL-2.0 var    | Ölçülmedi. Bungee'nin kendi lisansını ve kalitesini doğrulamadım.                                                            |
| `rubberband` / `rubberband-sys`                                    | 0.1.5, 18 Eyl 2026    | **GPL-2.0-or-later**                                                    | Rubber Band bağlayıcısı                                                                   | **Yok**        | **Kurulmadı, ölçülmedi** (karar K5, sahibinin onayı gerekir). Yalnızca not.                                                  |
| `pitch_shift`, `phase_vocoder`, `pvoc`, `libsonic`, `ness_stretch` | çeşitli               | MIT (`pitch_shift`) / diğerlerini doğrulamadım                          | Saf Rust                                                                                  | —              | Ölçülmedi. `libsonic` konuşma için; `ness_stretch` aşırı germe (paulstretch) içindir, müzik tempo eşitleme için uygun değil. |

Not: `signalsmith-stretch`'in `bindgen` (BSD-3-Clause), `clang-sys` (Apache-2.0), `libloading` (ISC), `dasp` (MIT OR
Apache-2.0) vb. dolaylı bağımlılıkları var; hepsi `deny.toml` izin listesindeki lisanslarda
(`cargo metadata` ile baktım). `cargo deny` bu bulut makinesinde kurulu değil, çalıştırmadım (**doğrulamadım**); `npm run
check:licenses` geçti. Bunlar yalnızca `[dev-dependencies]`'te olduğu için programa derlenmez, `UCUNCU-TARAF.txt`'a girmez;
kütüphane PR'ında sürüm bağımlılığı olursa o dosya yeniden üretilmelidir.

Derleme ortamı: Linux (bulut) `clang` 18 ve `libclang-18` kurulu, `signalsmith-stretch` derlendi (~13 sn, release).
**Windows MSVC ve `x86_64-pc-windows-gnu` derlemesini doğrulamadım.** `signalsmith-stretch` Windows'ta libclang ister
(`bindgen`); GitHub Windows koşucularında LLVM'in kurulu olduğunu biliyorum ama bu projenin CI'sında denemedim. Saf Rust
adaylarda (`wsola`, `timestretch`) C++ ve libclang sorunu yoktur.

## 2. Ölçüm düzeneği

`docs/arastirma/akilli-gecis/germe-olcum/` (ayrı, **workspace dışı** küçük paket; bağımlılıkları `signalsmith-stretch`,
`wsola`, `timestretch` (varsayılan özellikler kapalı); ana pakete ve CI'a girmez, çünkü C++/bindgen derlemesi Windows CI'ı
libclang yoksa kırar). Girdi `audio::crossfade::synthetic` (SyntheticTrack: 55 Hz bas, 60 Hz
kick, tohumlu gürültü; 124 BPM, 40 sn, mono 44,1 kHz), ölçü `audio::crossfade::measure` (`beat_offsets`, `lag_frames`,
`sample_at`). Karşılaştırma tabanı **varispeed** (Hermite yeniden örnekleme).

- **Vuruş zaman hatası:** her beklenen vuruş anı `t/T` çevresinde ±120 ms'de çıkış, kick şablonuyla (FFT çapraz
  ilinti, kesirli tepe) hizalanır. Raporlanan: sabit **gecikme** (hataların medyanı), **oynama** (medyandan sapmanın
  %95'i ve en büyüğü; telafi edilemeyen kısım), `beat_offsets` ile vuruş başına **kayma** (ms/vuruş), ilk ve son saniye
  atılır. M2 hedefi vuruş farkı ≤ 10 ms; burada "oynama" bunun karşılığıdır (sabit gecikme telafi edilebilir).
- **Keskin vuruş (a2):** kick/bas yok, 3 ms geniş bantlı gürültü patlaması; hizalama dalga biçimiyle değil enerji
  zarfıyla (faz vokoderi gürültünün fazını değiştirir).
- **Perde:** 110 Hz ve 440 Hz sinüs, 20 sn; orta %40'taki sıfır geçişlerinden frekans, sapma = 1200·log2(f_çıkış/f_girdi).
- **İşlemci:** 60 sn stereo 48 kHz, 3 tekrarın en iyisi, tek iş parçacığı, release (`opt-level = 3`). **Bulut makinesi,
  paylaşımlı (ölçüm sırasında yük ortalaması ≈ 5, başka ajanlar çalışıyordu): mutlak değerler gürültülü.** Sahibinin
  Ryzen'inde tekrar ölçülmeli (kabul (c)).
- Ölçüm hattının kendisi: varispeed'de ölçülen perde sapması analitik değerle (1200·log2 T) 0,01 sent içinde eşit,
  yani frekans ölçümü doğru. Varispeed'in kick şablonuyla ±1–2 ms'lik "gecikmesi" ölçüm yanlılığıdır (kick'in 60 Hz'i
  ±%6 kayıyor, şablon eşleşmiyor); keskin vuruşta (a2) 0,01 ms. Yani kick testinin ölçüm tabanı ≈ ±2 ms.

### Nasıl çalıştırılır

CI bu paketi **derlemez**. Elle, depo kökünden (libclang gerekir: Debian'da `libclang-dev`, Windows'ta LLVM):

```text
cd docs/arastirma/akilli-gecis/germe-olcum
cargo run --release -- [vurus] [tik] [perde] [cpu]     # argümansız hepsi
```

Derleme release'te ≈ 15–35 sn (bulut). Hepsini çalıştırmak ≈ 2 dakika (çoğu `wsola`/`timestretch` CPU turları);
`perde` tek başına birkaç saniye. **Hep `--release`**: debug'da aday kütüphaneler optimize edilmez ve ölçüm dakikalarca
sürer. Derleme klasörü `target/` depoya girmez (`.gitignore`); diski dar makinede `CARGO_TARGET_DIR` ile ayrı bir yere
verip işin bitince silin. `Cargo.lock` tekrarlanabilirlik için depoda. `lyraska_lib/` ana paketin `biquad.rs`,
`crossfade/measure.rs` ve `synthetic.rs` dosyalarını `#[path]` ile aynen alan sarmalayıcıdır (ana paket derlenmez).

## 3. Sonuçlar

### 3.1 Vuruş zaman hatası (kick, sentetik; T > 1 hızlı/kısa)

"Etkin T" = girdi / çıktı uzunluğu (istenen T'ye ne kadar uyulduğu). Oynama p95 / en büyük (ms); gecikme medyan (ms).

| Aday                        | T    | Etkin T | Gecikme ms | Oynama p95 | Oynama en büyük | Kayma ms/vuruş |
| --------------------------- | ---- | ------- | ---------- | ---------- | --------------- | -------------- |
| varispeed (taban)           | 0,96 | 0,9600  | +1,29      | 0,19       | 0,19            | 0,000          |
| varispeed (taban)           | 1,04 | 1,0400  | −1,20      | 0,39       | 0,40            | 0,000          |
| signalsmith                 | 0,94 | 0,9400  | +113,6     | 7,95       | 8,54            | +0,017         |
| signalsmith                 | 0,96 | 0,9600  | +113,5     | 8,08       | 8,32            | +0,004         |
| signalsmith                 | 0,98 | 0,9800  | +113,4     | 7,38       | 8,31            | −0,019         |
| signalsmith                 | 1,02 | 1,0200  | +112,0     | 7,95       | 8,00            | −0,006         |
| signalsmith                 | 1,04 | 1,0400  | +113,8     | 8,31       | 8,82            | −0,006         |
| signalsmith                 | 1,06 | 1,0600  | +113,3     | 7,73       | 8,35            | −0,001         |
| wsola                       | 0,96 | 0,9599  | −3,1       | 8,79       | 9,27            | −0,014         |
| wsola                       | 1,04 | 1,0397  | +1,95      | 6,10       | 9,83            | +0,034         |
| wsola                       | 1,06 | 1,0599  | +3,6       | 8,08       | 8,35            | +0,006         |
| timestretch (perde korunur) | 0,94 | 0,9412  | −26,6      | 24,2       | 25,9            | −0,643         |
| timestretch (perde korunur) | 0,96 | 0,9606  | −12,9      | 11,9       | 12,8            | −0,315         |
| timestretch (perde korunur) | 0,98 | 0,9808  | −17,7      | 15,8       | 16,9            | −0,424         |
| timestretch (perde korunur) | 1,02 | 1,0220  | −38,0      | 34,0       | 35,3            | −0,908         |
| timestretch (perde korunur) | 1,04 | 1,0407  | −12,4      | 11,0       | 11,2            | −0,291         |
| timestretch (perde korunur) | 1,06 | 1,0600  | −1,2       | 1,04       | 1,18            | −0,018         |
| timestretch (süre korunur)  | 0,94 | 0,9400  | +0,57      | 0,64       | 0,69            | 0,000          |
| timestretch (süre korunur)  | 1,04 | 1,0400  | −0,32      | 0,49       | 0,53            | 0,000          |
| timestretch (süre korunur)  | 1,06 | 1,0600  | −0,44      | 0,65       | 0,71            | 0,000          |

(Tam tablo: 0,94–1,06, yedi tempo; yukarıdakiler örnek satırlardır. T = 1,00'da hepsi 0,26 ms oynama, `signalsmith`
gecikmesi 120 ms.)

Okuma:

- **Signalsmith:** tempo tam tutuyor (etkin T = istenen), kayma ≈ 0. Sabit **gecikme ≈ 114–120 ms**
  (`input_latency` 2646 + `output_latency` 2646 örnek = 120 ms, 44,1 kHz); programda öncül (pre-roll, `seek`) ya da
  zaman kaydırma ile telafi edilir, ölçüm bunu sabit bir kayma olarak görüyor. **Oynama ≈ 8 ms** sınırda
  (10 ms hedefi) ama kick'in 60 Hz'i zarf kaydırması üzerinden ölçülüyor: tek başına yorumlanmamalı; keskin vuruşta
  (3.2) T>1'de 0,5–1 ms.
- **WSOLA (`wsola`):** tempo tutuyor (sapma ≤ %0,02), gecikme küçük (−5…+4 ms), ama **oynama 6–14 ms**: algoritma
  her çerçevenin yerini ±`search_ms` (12 ms) kaydırarak uyduruyor, vuruşlar bu pencere kadar oynar. 10 ms kabul
  ölçütünü keskin vuruşta aşıyor (3.2). Saf WSOLA bu haliyle ritim hizası için uygun değil; vuruş çapalı bir WSOLA
  (arama penceresini vuruşta daraltan) gerekir.
- **`timestretch`, perde korunur kipi:** **istenen tempoyu tutmuyor** — çerçeve atlama adımına yuvarlıyor (1,02 → 1,0220,
  0,98 → 0,9808, 0,94 → 0,9412; %0,1–0,2 sapma). 15 sn'lik karışmada bu 15–40 ms'ye kayar (ölçülen en büyük hata 35 ms,
  kayma −0,9 ms/vuruş). Gerçekleşen oran `report.parameters` ile bildirilir, yani planlayıcı gerçekleşebilir oranı
  seçerse hata sıfırlanır; ama o zaman kullanılabilir tempo ızgarası seyrektir (sıçramalı) ve "ortada buluşma" tam
  tutmaz.
- **`timestretch`, süre korunur kipi (`PreserveDuration`):** süre/tempo tam (≤ 0,7 ms oynama) ama perde **−0,1…−3,3
  sent** sapıyor (110 Hz sinüs). Bu, ±%6'da bile 3,3 sent: varispeed'in 100 sent'ine göre 30 kat az. Sahibin kulağında
  ayırt edilir mi bilinmiyor (literatürde sürekli tonda birkaç sent eşik olarak anılır; doğrulamadım, bu proje için ölçmedim).

### 3.2 Keskin vuruşta (3 ms gürültü patlaması, zarf hizalamasıyla)

| Aday                        | T    | Gecikme ms | Oynama p95 | Oynama en büyük | Eşlenen çift   |
| --------------------------- | ---- | ---------- | ---------- | --------------- | -------------- |
| signalsmith                 | 0,96 | —          | —          | —               | ölçülemedi     |
| signalsmith                 | 0,98 | +120,0     | —          | —               | 1 (güvenilmez) |
| signalsmith                 | 1,02 | +119,3     | 0,50       | 0,71            | 78             |
| signalsmith                 | 1,04 | +118,1     | 0,79       | 1,02            | 78             |
| wsola                       | 0,96 | −2,6       | 10,3       | 12,5            | 79             |
| wsola                       | 0,98 | −5,8       | 14,0       | 16,9            | 79             |
| wsola                       | 1,02 | +4,0       | 10,1       | 10,5            | 78             |
| wsola                       | 1,04 | +4,6       | 12,5       | 14,1            | 78             |
| timestretch (perde korunur) | 0,96 | −13,1      | 12,0       | 12,3            | 79             |
| timestretch (perde korunur) | 1,02 | −37,8      | 33,6       | 35,4            | 78             |
| timestretch (süre korunur)  | 1,04 | +0,0       | 0,04       | 0,09            | 78             |

- **Signalsmith, T < 1 (yavaşlatma):** vuruş zarfı eşleşmedi (ilinti < 0,3): keskin gürültü patlaması yavaşlatılırken
  faz vokoderi çerçeveyi tekrar ettiği için patlama bozuluyor/çiftleniyor. Zamanlama hatası olduğunu söylemiyorum
  (ölçüm eşleştirme yapamadı), ama **sorun işareti**: kulakla (hi-hat, snare) denenmeli. T > 1'de (hızlandırma) iyi
  (≤ 1 ms). Kesin ayrım için ayrı bir ölçü (onset dedektörü) gerekir; yapılmadı.
- **WSOLA:** keskin vuruşta oynama 10–17 ms: 10 ms kabul ölçütünü aşıyor.
- **Not:** `timestretch` "süre korunur" keskin vuruşta ≤ 0,1 ms; ama bu kip tempoyu perdeyle birlikte kaydırır
  (perde sapması 3.3'te).

### 3.3 Perde sapması (sent; + yukarı)

| Aday                        | T         | 110 Hz  | 440 Hz  | Varispeed (beklenen) |
| --------------------------- | --------- | ------- | ------- | -------------------- |
| varispeed (taban)           | 0,94      | −107,12 | −107,12 | −107,12              |
| varispeed (taban)           | 0,98      | −34,98  | −34,98  | −34,98               |
| varispeed (taban)           | 1,02      | +34,28  | +34,28  | +34,28               |
| varispeed (taban)           | 1,04      | +67,90  | +67,90  | +67,90               |
| varispeed (taban)           | 1,06      | +100,88 | +100,88 | +100,88              |
| signalsmith                 | 0,94…1,06 | ≤ 0,00  | ≤ 0,00  | —                    |
| wsola                       | 0,94…1,06 | ±0,02   | ±0,01   | —                    |
| timestretch (perde korunur) | 0,94…1,06 | 0,00    | 0,00    | —                    |
| timestretch (süre korunur)  | 0,94      | −2,17   | −2,17   | —                    |
| timestretch (süre korunur)  | 0,98      | −1,49   | −1,49   | —                    |
| timestretch (süre korunur)  | 1,02      | −3,32   | −3,32   | —                    |
| timestretch (süre korunur)  | 1,04      | −1,08   | −1,08   | —                    |
| timestretch (süre korunur)  | 1,06      | −0,07   | −0,07   | —                    |

Üç aday da saf sinüsü sent'in yüzde biri içinde korur (varispeed ±%4'te ±68 sent, ±%2'de ±34 sent; bir yarım ses 100
sent). **Sentetik sinüs, gerçek müzik değildir**: karmaşık, çok sesli ve vurmalı içerikte ayrışma (faz vokoderinin
"çınlama", transient bulanıklığı) bu sayılarda görünmez. Bu ölçü yalnızca "temel frekans korunuyor" der, kaliteyi
ölçmez.

### 3.4 İşlemci (60 sn stereo 48 kHz; bulut, yük ≈ 5, tek iş parçacığı)

| Aday                        | T 0,96: sn | gerçek zamanın katı | T 1,04: sn | gerçek zamanın katı |
| --------------------------- | ---------- | ------------------- | ---------- | ------------------- |
| varispeed (taban)           | 0,129      | 0,0021              | 0,123      | 0,0020              |
| signalsmith                 | 0,929      | 0,0155              | 0,846      | 0,0141              |
| timestretch (perde korunur) | 2,451      | 0,0408              | 2,331      | 0,0389              |
| timestretch (süre korunur)  | 2,363      | 0,0394              | 2,235      | 0,0372              |
| wsola                       | 4,557      | 0,0759              | 4,257      | 0,0709              |

Hepsi kabul ölçütü (c) olan **0,2 katının altında** (en pahalısı `wsola` 0,076); en ucuz gerçek germe `signalsmith`
(≈ 0,015). Bulutta ölçüldü; sahibinin Ryzen'inde farklı olacak, ama 3 kat yavaş makinede bile üç aday da 0,2'nin altında
kalır (bu çıkarım, ölçüm değil).

Dikkat: bu ölçüm yalnızca germenin kendisidir; çözme, yeniden örnekleme, f64↔f32 dönüşümü ve akış tamponları hariç.
Üç aday da `f32` çalışır; Lyraska'nın iç hesabı `f64` (CLAUDE.md "iç ses işleme"): çözme tarafında dönüşüm gerekir ve
germe çıktısı bir kez `f32` kesinliğine iner (planlı karışımda ses yoluna girmeden önce; ses yolu zaten çıkışta
f32/tamsayıya iner, ama bit-perfect kipte germeli geçiş zaten bit-perfect değildir).

## 4. Öneri

1. **PR 1'de bağımlılık olarak `signalsmith-stretch` 0.1.3.** Gerekçe: tempoyu tam tutuyor (tek aday ki hem tam oran hem
   perde korunuyor), kayma sıfır, en ucuz (0,015), MIT, çok indirilmiş (187 bin; kalite hakkında ölçmediğim bir iddia yok, kör test belirler).
   Bedelleri: (i) C++ derlemesi + `bindgen` → Windows CI'da libclang, mingw clippy'de C++ derleyicisi (**doğrulamadım**);
   (ii) ≈ 120 ms sabit gecikme: karışım planı bunu giriş noktasına eklemeli (`Segment` zamanlaması + görsel köprü
   `rate_ratio` zaman tabanı testi bunu yakalar); (iii) T < 1 keskin vuruşta bozulma işareti (3.2): sahibinin kör
   testi yapılmadan "yavaşlatma" yönünü ürüne açma; yalnızca hızlandırma (gelen şarkıyı hızlandır) ya da ortada buluşma
   ile her iki şarkının payı küçük (≤ %2) tutulabilir.
2. **`timestretch` ikinci aday olarak ölçümde kalsın, PR 1'e girmesin.** Saf Rust (C++ derleme riski yok), ama "perde
   korunur" kipi tempoyu %0,1–0,2 yuvarlıyor (planlı hizayı bozar), "süre korunur" kipi tam tempoda ≤ 3,3 sent perde
   kayması bırakıyor. İlginç bir kaçış: planlayıcı gerçekleşebilir tempoyu seçer ya da 3 sent perde sapması duyulmuyorsa
   "süre korunur" kullanılır. Ancak kütüphane çok genç ve API'si kararsız (0.16, kırıcı değişiklikler).
3. **Kendi WSOLA/faz kilitli vokoder uygulaması şimdilik gerekmiyor.** `wsola` vuruş oynamasıyla 10 ms ölçütünü aşıyor;
   kendi uygulama ancak `signalsmith-stretch` Windows'ta derlenmezse ya da kör testte yetersizse gündeme gelir. Bu, yol
   haritasının önceki önerisiyle (önce Signalsmith) aynı.
4. **Rubber Band (GPL-2.0-or-later) kurulmadı**; K5 gereği yalnızca Signalsmith ölçülebilir kötüyse ve sahibi lisansı
   onaylarsa. Bu ön çalışma Signalsmith'in kötü olduğunu göstermiyor (tek zayıf işaret: T < 1 keskin vuruş, doğrulanmamış).

## 5. Açık sorular ve kalanlar

- **Sahibinin kör testi** (Y6): varispeed / Signalsmith / (isteğe bağlı) `timestretch` süre korunur ±%4'te, özellikle
  hi-hat'li ve vokalli şarkıda yavaşlatma yönü. Düzenek PR 3 işi.
- **Windows derlemesi** (MSVC CI ve mingw clippy): `signalsmith-stretch` için libclang/`bindgen` ve C++ derleyicisi; ilk
  bağımlılık PR'ında CI'da görülecek. `cargo deny check licenses bans sources` bu makinede çalışmadı (kurulu değil).
- **Gerçek müzik:** burada yalnızca sentetik ses var. M2 vuruş farkı ölçüsü germeli akışta (gecikme telafisi dahil)
  gerçek şarkılarla (`gecis_olcum.rs`) PR 2'de ölçülmeli. Ses dosyası depoya girmez; sahibinin makinesinde.
- **Gecikme telafisi:** Signalsmith ≈ 120 ms; öncül (`seek`) ile ne kadar kısalır, ölçülmedi.
- **CPU:** sahibinin Ryzen'inde, çözme iş parçacığında, çözme + yeniden örnekleme + germe birlikte (bu sayılar yalnızca germe).
- **Mono sentetik, stereo gerçek:** ölçüm mono vuruşla, CPU stereo ile yapıldı. Stereo görüntü korunumu (faz
  vokoderinde kanallar arası faz kayması) ölçülmedi.
- **Yöntem sınırı:** kick testinde ölçüm tabanı ±2 ms (varispeed satırları); 10 ms ölçütünün altında yorumlamak için
  keskin-vuruş (a2) satırlarına bakılmalı. Signalsmith'in kick'te 8 ms "oynaması" gerçek vuruş kayması mı, 60 Hz zarf
  kayması mı, ayrılmadı.
