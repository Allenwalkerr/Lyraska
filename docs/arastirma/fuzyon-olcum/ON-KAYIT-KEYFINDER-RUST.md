# libKeyFinder'ın Rust aktarımı: ön kayıt (ölçümden önce yazıldı, 11 Aralık 2026)

Bu belge ölçümden **önce** ayrı commit'le depoya girer; kabul ölçütü, başvuru ve parçalar sonradan değiştirilmez.
Sonuç ayrı dosyada: [`SONUC-KEYFINDER-RUST.md`](SONUC-KEYFINDER-RUST.md).

Ton füzyonu 2'de ([`SONUC-TON-2.md`](SONUC-TON-2.md), [`../FUZYON-DENETIMI.md`](../FUZYON-DENETIMI.md) §5) "EDM ise
madmom, değilse üç yöntemin uzlaşısı" kapısı kabul edildi. Uzlaşının C ayağı libKeyFinder'dır; o ölçümlerde C, kaynağın
numpy aktarımıyla (`../ton-olcum/v2/keyfinder_port.py`) hesaplandı. Bu iş algoritmanın saf Rust aktarımını
(`src-tauri/src/analysis/key_keyfinder.rs`) yazar ve resmî C++ kodla aynı sonucu verdiğini gösterir. Ürüne bağlanmaz.

## Başvuru (resmî C++ libKeyFinder)

- `mixxxdj/libkeyfinder` commit `941e517` (`git describe`: `2.2.8-10-g941e517`; ton v2'nin ve ton füzyonu 2'nin
  aktardığı sürüm). GPL-3.0, Ibrahim Sha'ath. Kaynak geçici klasöre alınır, depoya girmez.
- Kütüphanenin bütün `src/*.cpp` dosyaları FFTW 3.3.10 (Ubuntu `libfftw3-dev`) ile `g++ -O2` derlenir; küçük bir sürücü
  `AudioData`'yı doldurur, `progressiveChromagram` → `finalChromagram` → `keyOfChromagram` çağırır (Mixxx'in yolu; aynı
  seste `keyOfAudio` ile aynı ton verdiği her parçada sürücü tarafından denetlenir) ve tonu, 72 bantlık ortalama
  kromayı ve 24 kosinüs benzerliğini yazar. Parametreler kütüphanenin varsayılanıdır (değiştirilecek ayarı yoktur).

## Rust aktarımı (ölçülen)

`analysis::key_keyfinder`, `ton_olcum keyfinder-ham` alt komutuyla. Hesap `f64` (C++ `double`); FFT `rustfft`
(C++ FFTW). Ayarlanacak sabit yoktur: tek doğru kaynak koddur.

## Veri

FMAK (FMA, Zenodo kaydı 10719860), ton füzyonu 2'nin **birincil** kümesi (Electronic'siz). Parçalar ton füzyonu 2'nin
listesindeki (`ton2/sonuclar/fmak-liste.jsonl.gz`) sabit tohumlu sıradan (`sira`, tohum 20261211) **ilk 200**
parçadır; indirilemeyen ya da çözülemeyen parça atlanır, sıradaki alınır ve sayısı yazılır. Her MP3 ton füzyonu 2'nin
koşucusunun yöntemiyle (HTTP aralık isteği, CRC32) indirilir, SHA-256'sı füzyon 2'nin kaydıyla (`fmak-birincil-ses`)
karşılaştırılır, işlenince silinir. Ses depoya asla girmez.

**Aynı ses:** MP3 bir kez `ffmpeg -f f32le` ile kendi hızında ve kanal sayısında çözülür (karışım yok); bu örnekler
**aynen** iki uygulamaya verilir (tek kanala indirgeme ikisinin de kendi işidir: `reduceToMono`).

## Kabul ölçütü

1. **Aynı ton** (24 ton + sessizlik; tonik + kip) oranı aynı seste **≥ %99** (200 parçada en çok 2 farklı).

Bilgi (kabul vermez): 72 kroma değerinin en büyük göreli farkı; kazanan kosinüs benzerliğinin en büyük mutlak farkı;
ilk iki tonun arasındaki pay (fark çıkan parçada ne kadar yakındı). Uyuşmayan her parça tek tek yazılır.

## Ek karşılaştırmalar (bilgi; kabul vermez)

- Ton füzyonu 2'nin kayıtlı C tonları (`ton2/sonuclar/fmak-birincil-keyfinder.jsonl.gz`; numpy aktarımı, ses
  `ffmpeg -ac 1` ile tek kanala ffmpeg'in karışımıyla indirilmişti): aynı parçalarda aynı ton oranı.
- Programın çözme yolu: aynı MP3 programın çözücüsüyle (`Decoder`) açılıp Rust aktarımına verilir; resmî C++'la aynı
  ton oranı (çözücü farkı; `ton_olcum keyfinder`).
- Hız: parça başına süre (tek iş parçacığı, aynı makine; derleme profili yazılır): Rust aktarımı ve C++ sürücüsü
  (çözme hariç).

## Kabul tutmazsa

Neden bulunur ve aktarım düzeltilir; **ölçüt değiştirilmez**. Düzeltme yalnızca koda aykırı bir aktarım hatasını
giderir; incelenen parçalar kimlikleriyle sonuçta yazılır ve düzeltmeden sonra 200 parçanın hepsi yeniden ölçülür.
