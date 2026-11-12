# Ton v2: ön kayıt (ölçümden önce yazıldı, 12 Kasım 2026)

Bu dosya ölçümden **önce** ayrı commit'le depoya girer; yöntem, adaylar, eşikler ve karar kuralları sonradan
değiştirilmez. Sonuç ayrı bölüm olarak `SONUC.md`'ye yazılır. Ton karnesinin yöntemi
([`../README.md`](../README.md)) aynen geçerlidir: aynı setler, aynı ölçütler (mir_eval 0.8.2 ağırlıklı puan, tam
doğru, Camelot komşuluğu, hata dağılımı, kip tablosu, 10 000 tekrarlı bootstrap GA, güven kalibrasyonu ve eşik kuralı),
aynı araç (`ton_olcum degerlendir`). Ölçüm öncesinde hiçbir aday ölçüm setinde çalıştırılmadı; doğrulamalar
yalnızca adayların kendi birim testi sesleriyle ve GTZAN'ın etiketsiz klasik türüyle yapıldı.

## Adaylar (doğrulayıcı; sıra beklenen isabete göre)

Hiçbir adayın hiçbir parametresi değiştirilmez: hepsi yazarlarının varsayılanıyla çalışır.

|       | Aday                                                                                   | Uygulama                                                                                                    | Güven (kalibrasyon için)               | Dağıtım yolu              |
| ----- | -------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | -------------------------------------- | ------------------------- |
| **A** | madmom `CNNKeyRecognitionProcessor` (Korzeniowski–Widmer 2018, `key/2018/key_cnn.pkl`) | `madmom_cnn.py` (madmom kaynağından aktarım; madmom testlerinin resmî çıktısıyla aynı)                      | en büyük softmax olasılığı             | yerel paket (CC BY-NC-SA) |
| **B** | Essentia `KeyExtractor()` varsayılanı (profileType = `bgate`, Faraldo 2017)            | resmî kod: PyPI `essentia 2.1b6.dev1389`, `MonoLoader(sampleRate=44100)`                                    | `strength`                             | programın içi (AGPL-3.0)  |
| **C** | libKeyFinder v2.2.6 (`941e517`) `keyOfAudio`                                           | `keyfinder_port.py` (kaynaktan aktarım; libKeyFinder testleriyle aynı); dosyanın kendi örnekleme hızı, mono | en iyi iki kosinüs benzerliğinin farkı | programın içi (GPL-3.0)   |

Keşif (kabul ya da öneri vermez, yalnızca bilgi): Essentia `KeyExtractor(profileType="edmm")` ve `"edma"`.

Aşırı uyum durumu: A GSMTG'nin %80'iyle (+ Billboard, klasik) eğitildi, GS'yi görmedi; B'nin profilleri kurum içi
Beatport setinden, C'ninki Sha'ath'ın setinden çıkarıldı; **hiçbiri GS'ye göre ayarlanmadı ve burada da ayar
yapılmaz**. Bu yüzden kabul GS'de verilir. A, GSMTG'yle eğitildiği için GSMTG'de ölçülse bile bu sonuç yalnızca bilgi
olarak yazılır ("eğitim verisi").

## Veri

1. **GS** (birincil, kabul): ton karnesindeki 604 parça; ses JKU yedeğinden, 604'ünün hepsi deponun MD5'iyle denetlendi.
2. **GSMTG** (ikinci EDM seti; B ve C için genelleme denetimi): `GiantSteps/giantsteps-mtg-key-dataset` `fd7b8c5`;
   ses aynı deponun `audio_dl.sh`'ındaki JKU yedeği (`mtg_key_backup/`), MD5 denetimli. Önceden yazılı süzgeç
   (`mtg_etiket.py`): `annotations.txt`'te tek ton, "<nota> major|minor" biçimi ve güven sütunu 2 → **1159 parça**
   (Korzeniowski 2018'in "single key and a high confidence" süzgecine denk; onun sayısı 1077, fark nedeni yazmıyor).
   MD5'i tutmayan ya da açılmayan parça atılır ve sayısı yazılır. Taban (Lyraska `key.rs`) bu sette de aynı araçla
   (`ton_olcum cikar giantsteps`) ölçülür.
3. **GTZAN** (EDM dışı; bilgi + "kötüleşmeme" denetimi): ton karnesindeki 837 etiketli parça.

## Kabul (her aday için ayrı; GS, ham cevap)

- **Kabul:** ağırlıklı puan (nokta) **≥ 59,30** (KeyFinder 2015, Knees Tablo 5). %95 GA'nın alt sınırı 59,30'un
  altındaysa "sınırda kabul".
- Eşik değişmez. 74,6 (en iyi akademik) ve 79,55 (Rekordbox) yalnızca yer göstermek için yazılır.

## Eşli karşılaştırma (taban: bugünkü `key.rs`, aynı parçalar)

`karsilastir.py`: parça başına puan farkı (aday − taban), 10 000 tekrarlı eşli bootstrap %95 GA (tohum 20261112),
Wilcoxon işaretli sıralar (iki yönlü, sıfırlar atılır) ve işaret testi.

- **Çoklu karşılaştırma:** üç doğrulayıcı aday → Bonferroni, α = 0,05 / 3 = 0,0167. Keşif adayları için p yazılır ama
  karar vermez.
- **"Eşli üstünlük":** ortalama fark > 0, eşli bootstrap GA'nın alt sınırı > 0 **ve** Wilcoxon p < 0,0167.

## Ürüne öneri kuralı

Bir aday **"ürüne aday"** olur, ancak hepsi sağlanırsa:

1. GS'de kabul (≥ 59,30);
2. GS'de `key.rs`'e eşli üstünlük;
3. GTZAN'da `key.rs`'ten kötü değil: eşli ortalama fark (nokta) ≥ 0;
4. B ve C için GSMTG'de `key.rs`'e eşli ortalama fark (nokta) > 0 (A için GSMTG bilgi).

Ürüne aday olanlar arasında:

- **Programın içindeki varsayılan ton tespiti:** B ve C'den GS puanı yüksek olan (eşitse GTZAN'ı yüksek olan).
- **Yerel paket:** A ürüne adaysa ve GS'de programın içindeki seçilenden **≥ 3 puan** yüksekse, "Ton paketi" (söz
  paketi gibi, sahibinin bilgisayarında) olarak önerilir; kurulu değilse programın içindeki yöntem çalışır.
- Hiçbiri ürüne aday değilse: dürüstçe "geçen yok" ve sıradaki en güçlü yol yazılır.

## Güven kalibrasyonu

Ton karnesinin önceden yazılı kalibrasyon kuralı (dilimler, eşik ızgarası t ∈ {0; 0,05; …; 0,95}, hedef 74,6,
kapsama ≥ %20, 5 katlı dış örnek) her adayın kendi güven ölçüsüyle aynen uygulanır (`ton_olcum degerlendir`). Güven
ölçüleri farklı ölçekte olduğu için adaylar arasında eşik karşılaştırılmaz. (`degerlendir`'in "gösterilen" satırındaki
0,35 eşiği `key.rs`'in güvenine aittir; adaylarda anlamsızdır, yorumlanmaz.)

## Süre

`analiz_sn`: parça başına çözme + analiz, tek iş parçacığı (OMP/BLAS 1), bulut makinesi. A ve C numpy aktarımı
olduğundan süreleri Rust'taki süreyi temsil etmez; yalnızca bilgi.

## Rust yolu kanıtı (ölçümden sonra, ürüne aday olan(lar) için)

- Programın içine girecek aday için: çekirdek hesabın Rust aktarımı küçük bir örnekte, Python aktarımıyla
  aynı sonucu verdiğinin gösterilmesi (aynı girdide aynı ton; sayısal fark yazılır).
- A için: ağın ONNX'e çevrilip `tract` ile (ritim modelinin yolu) çalıştırılması ve numpy çıktısıyla sayısal eşitlik
  (en büyük olasılık farkı yazılır). Ağırlık ve ONNX dosyası depoya girmez.
