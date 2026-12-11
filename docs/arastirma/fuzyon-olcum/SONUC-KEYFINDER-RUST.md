# libKeyFinder'ın Rust aktarımı: sonuç (11 Aralık 2026)

Ön kayıt: [`ON-KAYIT-KEYFINDER-RUST.md`](ON-KAYIT-KEYFINDER-RUST.md) (ölçümden önce ayrı commit'le girdi). Ölçüt, başvuru ve
parçalar değiştirilmedi; aktarımın hiçbir sabiti ölçümden sonra değiştirilmedi (ilk ölçüm kabulü verdi, düzeltme
gerekmedi).

**Hüküm: kabul.** Aynı seste resmî C++ libKeyFinder ile Rust aktarımı **200/200 (%100)** parçada aynı tonu verdi
(ölçüt ≥ %99).

## Ne ölçüldü

- Başvuru: `mixxxdj/libkeyfinder` `941e517`, FFTW 3.3.10, `g++ -O2`; sürücü [`keyfinder/surucu.cpp`](keyfinder/surucu.cpp)
  (`progressiveChromagram` → `finalChromagram` → `keyOfChromagram`; her parçada `keyOfAudio` ile aynı ton olduğu
  denetlendi, hiçbirinde ayrılmadı).
- Aktarım: `src-tauri/src/analysis/key_keyfinder.rs`, `ton_olcum keyfinder-ham` (ham f32) ve `ton_olcum keyfinder`
  (programın çözücüsü).
- Parçalar: FMAK birincil kümesinin sabit tohumlu sırasından ilk 200 (indirilemeyen yok; SHA-256'ların hepsi ton
  füzyonu 2'nin kaydıyla aynı). 197'si 44,1 kHz, 3'ü 48 kHz (`071584`, `021302`, `104386`), hepsi stereo; toplam 711 dk.
  Koşucu [`keyfinder/kosucu.py`](keyfinder/kosucu.py), karşılaştırma [`keyfinder/karsilastir.py`](keyfinder/karsilastir.py),
  ham sonuçlar ve özet [`keyfinder/sonuclar/`](keyfinder/sonuclar/). Sesler işlendikçe silindi.

## Sonuçlar

| Karşılaştırma                                                        | Aynı ton         |
| -------------------------------------------------------------------- | ---------------- |
| **Kabul:** aynı ses (ffmpeg f32), C++ ↔ Rust                         | **200/200**      |
| Bilgi: programın çözücüsü (symphonia) + Rust ↔ ffmpeg + C++          | 200/200          |
| Bilgi: ton füzyonu 2'nin kayıtlı C tonu (numpy aktarımı) ↔ C++, Rust | 200/200, 200/200 |

- Çerçeve sayısı 200/200 aynı. 72 bantlık ortalama kromanın en büyük göreli farkı 5,6·10⁻¹⁵ (ortanca 6,8·10⁻¹⁶); 24
  kosinüs benzerliğinin en büyük mutlak farkı 6,7·10⁻¹⁶. Yani fark yalnızca FFT yuvarlaması (FFTW ↔ rustfft).
- En dar karar: `083728`, C++'ta ilk iki ton arasındaki pay 1,9·10⁻⁵ (ortanca 7,9·10⁻³); üç yolda da aynı ton
  (Sol majör). Payın yuvarlama farkından ~10¹⁰ kat büyük olması, uyuşmazlığın neden hiç çıkmadığını açıklar.
- Sessizlik: hiçbir parçada.
- Uyuşmayan parça yok; inceleme gerekmedi.
- Çözücü farkı: 54 parçada symphonia ffmpeg'den 1152 örnek (bir MP3 karesi) kısa ses verdi (146'sında aynı uzunluk);
  ton hiçbirinde değişmedi.
- Ton füzyonu 2'nin kayıtlı C tonları (numpy aktarımı, ffmpeg'in `-ac 1` karışımı, 48 kHz'te ondalıklı seyreltilmiş
  hız) bu 200 parçada resmî C++'la tamamen aynı: o ölçümdeki C ayağının sayıları resmî kodun sayılarıdır.

## Hız (bilgi; çözme hariç, parça başına)

| Uygulama                                                                 | Ortanca | 200 parça toplamı |
| ------------------------------------------------------------------------ | ------- | ----------------- |
| C++ libKeyFinder (`g++ -O2`, FFTW)                                       | 0,40 sn | 88,7 sn           |
| Rust aktarımı (cargo `test` profili, opt-level 1; sürüm derlemesi değil) | 0,48 sn | 109,0 sn          |
| Programın çözmesi (symphonia, aynı profil)                               | 0,61 sn | –                 |

Ortanca parça 3,5 dk. Üç süreç paralel koştu (4 çekirdekli bulut makinesi). Sürüm derlemesi (opt-level 3, LTO) ölçülmedi
(disk); Rust aktarımı ondan da hızlı olmalı.

## Aktarımla ilgili notlar

- Aktarım kütüphanenin tek çağrılık yolunu (`keyOfAudio`) verir: sondaki `örnek mod kat` örnek atılır (C++
  `finalChromagram`'da bu artanı süzer ama hiçbir yere eklemez), başlangıcı sesin içinde kalan her çerçeve sıfır
  dolguyla analiz edilir. Akan arayüz (`KeyFinderAnalyzer::push`) parçalamadan bağımsız olarak aynı sonucu verir.
- Mixxx sesi parça parça `progressiveChromagram`'a verir; C++ her parçada süzgecin belleğini sıfırladığı için Mixxx'in
  sonucu `keyOfAudio`'dan biraz ayrılabilir. Ton füzyonunun ölçtüğü yöntem `keyOfAudio`'dur; aktarılan da odur.
- Tamsayı bölmeleri C++'taki gibi: seyreltme katı `⌊(hız / 2) / 2173,09⌋` ve yeni hız `hız / kat` (48 kHz'te 4363 Hz).
- C++'ın istisna attığı yerlerde (sonlu olmayan örnek, desteklenmeyen hız) aktarım hata döndürür; panik yok.
