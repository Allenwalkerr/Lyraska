# bgate ürüne bağlanırken güven eşiği: ön kayıt (hesaptan önce yazıldı, 13 Kasım 2026)

Bu bölüm hesaptan **önce** ayrı commit'le depoya girer; kural, veri ve eşleme sonradan değiştirilmez. Sonuç aynı
dosyanın sonuna "Sonuç" bölümü olarak eklenir.

İş: "Ton paketi" kurulu değilken şarkının tonu `key.rs` (kroma + Krumhansl–Kessler) yerine `key_bgate` (Essentia
`KeyExtractor`, bgate profili; [`BGATE-RUST.md`](BGATE-RUST.md)) ile bulunur. bgate'in güveni (Essentia `strength`,
kazanan tonun ilintisi) `key.rs`'in güveninden farklı ölçekte. Ürünün tek gösterme eşiği `KEY_CONFIDENCE_MIN` = 0,35
(ton gösterilir mi, Camelot sütunu, seçicinin ton terimi `score.rs` `key_score`: ikisi de güvenliyse
`0,5 + (ham − 0,5) × en küçük güven`, ağırlık 0,12). Bu ön kayıt bgate'in `strength`'ini bu ölçeğe taşıyan eşiği
belirler. **Seçicinin ağırlıkları ve 0,35 değişmez**; yalnızca güven ölçeği eşlenir (Ton paketinin yolu, `key_net`).

## Önceden bilinenler (dürüstlük notu)

- Ton v2 aynı kuralı resmî Essentia'nın güveniyle uyguladı: GS'de t = 0,85 (kapsama %65,4, dış örnek 75,6), aynı eşik
  GTZAN'da %62,2 kapsama, 81,2 ([`SONUC.md`](SONUC.md) "Güven kalibrasyonu"). Bu sonuç biliniyor.
- Bu ön kayıttan önce Rust sonucunun değerlendirme çıktısının (`bgate/sonuclar/degerlendirme-giantsteps-bgate-rust.txt`)
  ilk 80 satırı okundu (özet, hata dağılımı, türler, **güven dilimleri**, 0,35 üstü/altı). "Eşik kuralı" ve "Dış örnek"
  bölümleri okunmadı; GTZAN çıktısı okunmadı.
- Rust ile Essentia'nın güveni parça başına neredeyse aynı (Pearson r GS 0,99977, GTZAN 1,00000; BGATE-RUST.md): sonucun
  0,85'ten farklı çıkması beklenmiyor. Kuralın yeniden uygulanmasının amacı, ürünün **kendi** hesabının güveniyle
  (programın çözme yolu) eşiğin kayıtlı olmasıdır.

## Veri

Programın çözme yolunun sonuçları (BGATE-RUST.md, kabul aldı): `bgate/sonuclar/giantsteps-bgate-rust.jsonl` (GS, 604)
ve `bgate/sonuclar/gtzan-bgate-rust.jsonl` (GTZAN, 837); güven = `guven` (= `strength`), puan = mir_eval 0.8.2 MIREX
ağırlığı. Ürün yolu aynı hesabı yapar: aynı çözücü (`Decoder`), kanalların ortalaması, 44,1 kHz değilse aynı
dönüştürücü (`audio::resample::Converter`, 8192 örneklik bloklar), `key_bgate`. Ürün yolunun bu ölçüm yoluyla aynı
sonucu verdiği bir birim testiyle gösterilir (44,1 ve 48 kHz sentetik ses; ton ve güven aynı).

## Karar kuralı (ton karnesinin kuralı, aynen; Ton paketinin 0,30'u da bununla seçildi)

`ton_olcum degerlendir` ile:

1. **Birincil set GS.** Izgara t ∈ {0; 0,05; …; 0,95}. Güveni ≥ t olan parçaların MIREX ağırlıklı puanı ≥ **74,6** ve
   kapsama ≥ **%20** olan **en küçük t** seçilir.
2. 5 katlı dış örnek doğrulaması "eşik önerilir" demeli (birleşik dış örnek puanı ≥ 74,6).
3. Kural eşik vermezse ya da dış örnek "önerilmez" derse: t = ızgarada kapsama ≥ %20 iken GS'de en yüksek puanı veren t
   (aracın yazdığı satır). Bu durum sonuçta açıkça yazılır.
4. GTZAN'da aynı t ile (`--esik t`) kapsama ve puan yazılır: **bilgi**, t'yi değiştirmez.

74,6 hedefi katı (mir_eval) kuralla ≈ 1,5 puan fazla zordur (SONUC.md düzeltme 2); iki yolun eşiği aynı anlamı taşısın
diye (Ton paketinin 0,30'u da bu hedefle seçildi) aynen kullanılır.

## Eşleme (önceden seçildi; `key_net::confidence` ile aynı biçim)

`s` = `strength`, 0..1'e kırpılır; `t` = kuralın eşiği:

- `s ≤ t`: güven = `s × 0,35 / t`
- `s > t`: güven = `0,35 + (s − t) × 0,65 / (1 − t)`

Yani 0 ↔ 0, t ↔ 0,35, 1 ↔ 1; sıra korunur. Ürünün "güven ≥ 0,35"i iki yolda da "kuralın eşiği" demek olur.

## Bilgi (karar vermez)

- `key.rs`'in 0,35'teki kapsaması ve puanı (ton karnesi dosyaları `../degerlendirme-giantsteps.txt`, `-gtzan.txt`) ile
  bgate'in t'deki kapsaması ve puanı; gösterilen Camelot'ların ne kadarının komşu ya da doğru olduğu.
- bgate'te `key.rs`'inkiyle aynı kapsamayı veren eşik (ızgaradan).

## Sonuç (13 Kasım 2026)

Hesap ön kayıt commit'inden (`0324db5`, hesaptan önce push edildi) sonra yapıldı; kural, veri ve eşleme
değiştirilmedi. `ton_olcum degerlendir`, BGATE-RUST.md'nin ürün yolu sonuç dosyalarında.

### Eşik (ön kayıttaki kural, birincil set GS)

| t ızgarası | Kapsama  | Ağırlıklı puan (≥ t) |
| ---------- | -------- | -------------------- |
| 0,80       | 81,1     | 74,2                 |
| **0,85**   | **61,8** | **76,8**             |
| 0,90       | 31,3     | 81,4                 |

Kuralı (puan ≥ 74,6, kapsama ≥ %20) sağlayan en küçük t = **0,85**. 5 katlı dış örnek: birleşik 393 parça
(kapsama %65,1), ağırlıklı puan **75,7** (71,9–79,4) ≥ 74,6 → **"eşik önerilir"**. Kural istisnasına (madde 3)
düşülmedi. Bu, ton v2'nin resmî Essentia ile bulduğu 0,85 ile aynı (BGATE-RUST.md: iki yolun güveni r ≥ 0,9998).

GTZAN'da aynı t = 0,85 (bilgi): kapsama %62,2, ağırlıklı puan **81,2** (78,2–84,0). Tutuyor.

### Eşleme (ürüne giren değer)

`BGATE_STRENGTH_GATE = 0,85`. Güven = `key_bgate::confidence(strength)`, `key_net::confidence` ile aynı biçim
(0 ↔ 0, 0,85 ↔ 0,35, 1 ↔ 1). Yani bir bgate tonu ürünün eşiğini (`KEY_CONFIDENCE_MIN` = 0,35) ancak
`strength ≥ 0,85` iken geçer: gösterilir, Camelot sütununa çıkar, seçicinin ton terimine girer. Seçicinin
ağırlığı (0,12) ve 0,35 değişmedi; yalnızca ölçek eşlendi.

### Bilgi (karar vermez)

- **Kapsama / doğruluk, bugünkü eşikte:** `key.rs` 0,35'te GS kapsama %79,6 / puan 49,1; GTZAN %68,9 / 58,4.
  bgate 0,85'te GS kapsama %61,8 (bütüne %61,8) / gösterilenin puanı 76,8; GTZAN %62,2 / 81,2. bgate daha az ton
  gösterir ama gösterdiği çok daha doğru.
- **`key.rs` kapsamasına denk eşik:** bgate ızgarada %79,6 kapsamayı t ≈ 0,80'de verir (kapsama %81,1, puan 74,2):
  key.rs'in gösterdiği kadar tonu, 49,1 yerine 74,2 doğrulukla. Eşik yine de 0,85: kural doğruluğu hedefler.
