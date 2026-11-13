# Ton v2: araştırma (12 Kasım 2026)

Ton karnesi ([`../README.md`](../README.md)) Lyraska'nın `key.rs`'ini reddetti: GiantSteps Key'de MIREX ağırlıklı puan
46,5, önceden yazılı eşik 59,30 (KeyFinder). Bu belge eşiği dürüstçe geçebilecek yöntemleri birincil kaynaktan toplar.
Her sayının yanında kaynağı ve tablosu var; açılamayan kaynak "doğrulanamadı" diye yazıldı. PDF'ler arXiv, UPF
(Faraldo), ISMIR arşivi ve Sha'ath'ın tezinden indirildi; depolar `git clone` ile okundu (ses ve ağırlık depoya girmez).

Kısaltmalar: **GS** = GiantSteps Key (604 parça, test), **GSMTG** = GiantSteps MTG Key (1486 parça; ayrı parçalar),
**W** = MIREX ağırlıklı puan, **Tam** = tam doğru (%).

## 1. Yayımlanmış sonuçlar (GS)

| Yöntem                                        |    W     |   Tam    | Eğitim / ayar verisi (GS ile çakışma)                                                               | Kod lisansı             | Ağırlık / profil lisansı                                          | Kaynak                                          |
| --------------------------------------------- | :------: | :------: | --------------------------------------------------------------------------------------------------- | ----------------------- | ----------------------------------------------------------------- | ----------------------------------------------- |
| Rekordbox v3.2.2                              |  79,55   |  71,85   | ticari                                                                                              | –                       | –                                                                 | Knees vd. ISMIR 2015, Tablo 5 ¹                 |
| Mixed In Key (2015)                           |  74,60   |  67,22   | ticari                                                                                              | –                       | –                                                                 | Knees 2015, Tablo 5 ¹                           |
| **madmom AllConv** (Korzeniowski–Widmer 2018) | **74,6** | **67,9** | GSMTG'nin tek tonlu, yüksek güvenli 1077 parçasının %80'i + Billboard + 1504 klasik; GS yalnız test | BSD (madmom)            | **CC BY-NC-SA 4.0** (madmom_models)                               | arXiv 1808.05340, Tablo 2 ¹                     |
| CK1 CNN (Korzeniowski–Widmer 2017)            |   74,3   |   67,9   | GSMTG ("distinct from the ones in the GS dataset")                                                  | –                       | –                                                                 | arXiv 1706.02921, Tablo I ¹                     |
| Mixed In Key 7                                |   74,2   |   67,2   | ticari                                                                                              | –                       | –                                                                 | Faraldo vd. AES 2017, Tablo 2 ¹                 |
| **Essentia bgate** (Faraldo 2017)             | **72,5** | **64,1** | **GSMTG'nin** 600 parçası (tezdeki "BP" seti = GSMTG; düzeltme, SONUC.md); GS'ye dokunmuyor         | **AGPL-3.0** (Essentia) | profil Essentia'nın içinde (AGPL)                                 | Faraldo vd. AES 2017, Tablo 1–2 ¹               |
| S-KEY (Deezer, 1 M şarkı, öz-denetimli)       |   72,1   |    –     | etiketsiz Deezer şarkıları; GS yok                                                                  | MIT                     | "yalnız ticari olmayan araştırma"                                 | arXiv 2501.12907, Tablo II                      |
| Essentia edmm (+sw +dc) (Faraldo 2016)        |   72,0   |   64,2   | Sha'ath'ın 1000'lik setinden 925 EDM parçası; GS bağımsız                                           | AGPL-3.0                | AGPL                                                              | Faraldo vd. ECIR 2016, Tablo 2 ¹                |
| MusicFM FM7 (ince ayarlı)                     |   71,5   |    –     | HookTheory; GS yalnız test                                                                          | MIT / Apache-2.0        | MIT (yayımlanan FMA/MSD sürümleri; FM7'nin kendisi yayımlanmamış) | arXiv 2311.03318, Tablo 1                       |
| madmom, S-KEY yazarlarının yeniden ölçümü     |   71,0   |    –     | (aynı model)                                                                                        |                         |                                                                   | arXiv 2501.12907, Tablo II ¹                    |
| **libKeyFinder** (güncel sürüm, 2017)         | **69,9** | **60,4** | Sha'ath'ın kendi seti; GS bağımsız                                                                  | **GPL-3.0**             | profil kodda (GPL)                                                | Faraldo 2017, Tablo 2 (dipnot 9) ¹              |
| Essentia edma (Faraldo 2016)                  |   67,3   |   58,1   | Sha'ath seti                                                                                        | AGPL-3.0                | AGPL                                                              | Faraldo 2016 Tablo 2; Faraldo 2017 Tablo 1      |
| MERT-v0-public (yoklama)                      |   67,3   |    –     | GSMTG 1077 (eğitim + doğrulama)                                                                     | Apache-2.0              | CC BY-NC 4.0                                                      | arXiv 2306.10548 (MARBLE), Tablo 3              |
| JukeMIR (Jukebox 5B yoklama)                  |   66,7   |    –     | GSMTG                                                                                               | MIT                     | Jukebox "noncommercial"                                           | arXiv 2107.05677, Tablo 3                       |
| KeyFinder (2015, varsayılan ayar)             |  59,30   |  45,36   |                                                                                                     | GPL-3.0                 |                                                                   | Knees 2015, Tablo 5 ¹ (önceden yazılı eşik)     |
| QM Key (Vamp)                                 |  52,90   |  39,40   |                                                                                                     | GPL                     |                                                                   | Knees 2015, Tablo 5 ¹                           |
| Temperley profili (HPCP)                      |   47,6   |    –     |                                                                                                     |                         |                                                                   | Faraldo 2016, Tablo 1                           |
| Lyraska `key.rs` (bugün)                      | **46,5** | **33,8** | –                                                                                                   | GPL-3.0                 | KK profili                                                        | [`../README.md`](../README.md) (ölçüldü)        |
| Beatport'un kendi etiketi                     |  46,37   |  29,14   |                                                                                                     |                         |                                                                   | Knees 2015, Tablo 5 ¹                           |
| Essentia (2015 varsayılanı)                   |  44,85   |  30,46   |                                                                                                     | AGPL-3.0                |                                                                   | Knees 2015 Tablo 5 ¹; Faraldo 2017 "essnt" 44,8 |
| Schreiber–Müller 2019 DeepSquare              |    –     |   58,5   | %80 LMD Key + %80 GSMTG                                                                             | CC BY 3.0 (makale)      | –                                                                 | arXiv 1903.10839, Tablo 4b                      |

¹ Bu oturumda PDF'in metninden ayrıca okunup satır satır teyit edildi (Knees Tablo 5; Korzeniowski 2018 Tablo 2 ve
eğitim cümlesi "We only use excerpts labelled with a single key and a high confidence (1077 pieces) … For testing, we
use the GiantSteps Key Dataset"; Korzeniowski 2017 Tablo I "GS CK1 GSMTG 74.3 67.9"; Faraldo 2017 Tablo 1 "mirex .448
.673 .720 .725", Tablo 2 "mirex .699 .742 .725"; Faraldo 2016 edmm satırları; S-KEY Tablo II madmom "71.0"). Öbür satırlar
bir araştırma ajanının birincil kaynaktan okuduğudur (alıntılar ajan raporunda), ben ayrıca açmadım.

Notlar:

- Düzeltme (13 Kasım 2026): Korzeniowski–Widmer'in 74,6'sı iki yönlü beşli sayan (mir_eval'den gevşek) kuralla verilmiş;
  madmom'un bu işteki sonucu aynı kuralla makalenin Tablo 2 satırını birebir veriyor (SONUC.md, "Düzeltmeler" 2). Tablodaki
  öbür sayıların kuralı kaynaklarında yazmıyor; karşılaştırmalar bu yüzden ±1,5 puan belirsizlik taşır.
- Faraldo 2016 Tablo 2'de kf'nin puanı hem Beatles hem GS sütununda 59,3: dizgi hatası olabilir. Korzeniowski 2017,
  edm* profillerini yeniden çalıştırınca daha düşük buldu (EDMM GS'de 70,1; "changes in the library … worsened the
  results"). Yani Essentia profillerinin bugünkü sürümdeki puanı makaledekinden farklı olabilir: **ölçülmeli**.
- Faraldo 2017 Tablo 1'de bgate Beatport puanı .734, Tablo 2'de .741 (makalenin kendi içinde tutarsız).
- KeyFinder'ın 2015'teki sürümü (59,30) ile 2017'deki "güncel" sürümü (69,9) arasında 10 puan var; bugünkü
  libKeyFinder 2.2.8-10 (`941e517`; ilk yazımda yanlışlıkla "v2.2.6") hangisine yakın, **ölçülmeli**.
- S-KEY ve STONE'un Deezer ağırlıkları ticari olmayan araştırma lisanslı; STONE'un deposunda lisans dosyası yok.
- MusicFM'in GS'deki 71,5'i HookTheory ile eğitilmiş, yayımlanmamış bir sürümün (FM7); yayımlanan ağırlıkların ton
  başlığı yok (ince ayar gerekir).

## 2. Doğrulanamayanlar

- **MIREX Audio Key Detection 2015–2021 sonuç sayfaları:** music-ir.org'un sertifikası süresi dolmuş (TLS reddedildi;
  doğrulamayı kapatmak kurallara aykırı), web arşivi bu ortamdan açılmadı. Tek ikincil bilgi: JukeMIR Tablo 3,
  Jiang–Xia–Carlton'ın MIREX 2019 gönderisine GS'de 75,8 yazıyor (kaynağı açılamadı).
- Faraldo'nun doktora tezi, Faraldo 2017 Şekil 5'teki braw sayıları. (madmom 2018 modelinin parametre sayısı makalede
  yok; ağırlık dosyasından sayıldı: 666 561, §4.)
- NNLS-chroma / Chordino, tonal centroid, Gómez 2006 HPCP'si için GS'de bildirilmiş ton puanı bulunamadı.
- Çince (Zhihu/CSDN), Japonca, Korece, Rusça, Almanca forumlarda birincil kaynağa bağlanan yeni bir GS puanı
  bulunamadı; forum sayıları birincil kaynak olmadığı için tabloya girmez.

## 3. Lyraska neden geride: hata analizinden çıkan

Ton karnesinin hata dağılımı: GS'nin 511 minör parçasının 212'si (%41) majör bulundu; 100'ü paralel. Faraldo 2017
bunu EDM'in tınısına bağlar: zengin tayflı sentezleyiciler tonun 5. harmoniğini (majör üçlü) güçlendirir, kip
"majöre kayar" (s. 3, Şekil 3). Bgate profili bu yüzden minör adayı ayrıca "kapılar" (kurum içi 600 parçadan medyan
profil, belirsiz minör için ikinci profil). Korzeniowski'nin CNN'i kipi veriden öğrenir; libKeyFinder ise 72 bantlık
(6 oktav) kromayı oktav ağırlıklı profille karşılaştırır (oktavları ayrı tutması minör üçlünün bas oktavını korur).
Lyraska'nın `key.rs`'i Krumhansl–Kessler profiliyle 12 bantlık kroma kullanır: Faraldo 2016'da KK/Temperley
profilleri GS'de 47–49'da kalır, Lyraska'nın 46,5'i bununla uyumlu.

## 4. Adaylar ve dağıtım yolu

| Aday                                         | Beklenen GS (yayın)        | Dağıtım yolu (CLAUDE.md "Lisans kuralları")                                        | Rust yolu                                                                                                                                                               | Boyut / hız                                              |
| -------------------------------------------- | -------------------------- | ---------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| **A. madmom AllConv**                        | 74,6 (71,0 bağımsız ölçüm) | ağırlık CC BY-NC-SA → **yerel paket** (söz paketi gibi; depoya ve kuruluma girmez) | ağ küçük ve basit (9 evrişim, BN, ELU, havuz; 2,67 MB): tract + ONNX ya da saf Rust; giriş log-filtreli spektrogram (8192 çerçeve, 5 kare/sn, 105 bant) Rust'ta yazılır | 2,67 MB (666 561 parametre, ağırlık dosyasından sayıldı) |
| **B. Essentia KeyExtractor, bgate**          | 72,5                       | AGPL-3.0 → **programın içine** (CLAUDE.md: AGPL serbest)                           | HPCP + profil: saf Rust aktarımı (Essentia C++'ı bağlamak `unsafe` FFI ister, kural dışı)                                                                               | –                                                        |
| **C. libKeyFinder 2.2.8-10**                 | 69,9 (2017) / 59,30 (2015) | GPL-3.0 → **programın içine**                                                      | 1625 satır C++; saf Rust aktarımı kolay (FIR, FFT, 72 bant çekirdek, kosinüs)                                                                                           | –                                                        |
| Keşif: Essentia edmm, edma                   | 72,0 / 67,3                | AGPL                                                                               | B ile aynı                                                                                                                                                              | –                                                        |
| Elenen: S-KEY, STONE, MERT, Jukebox, MusicFM | 66–72                      | yerel paket                                                                        | büyük ağlar (MERT 95M, Jukebox 5B) ya da GS'de madmom'un gerisinde                                                                                                      | –                                                        |

**Ortam kısıtı (dürüst not):** Bu bulut makinesinde dışarıdan alınmış kodu derlemek/çalıştırmak (libKeyFinder'ı
`cmake` ile, madmom'u Python'da) ortamın güvenlik denetimince engellendi (yalnızca bu oturumda: bağımsız inceleme
oturumunda üç resmî kod da çalıştı ve aktarımlarla aynı tonları verdi; sayılar SONUC.md "Düzeltmeler" 5). Bu yüzden:

- **A** madmom'un kaynak kodundan satır satır aktarılan numpy karşılığıyla ölçülür (`madmom_cnn.py`; ağırlıklar
  `madmom_agirlik.py`'nin kısıtlı pickle okuyucusuyla, madmom kodu çalıştırılmadan açılır). Doğrulama: madmom'un kendi
  birim testindeki resmî çıktılar (`tests/data/activations/sample.key_cnn.npz`, `sample2.key_cnn.npz`): 24 olasılığın en
  büyük farkı 1,6·10⁻⁸ ve 1,4·10⁻⁷, argmax aynı (madmom testinin ölçütü `np.allclose`). Bu aktarım aynı zamanda Rust
  aktarımının şablonudur.
- **C** libKeyFinder'ın kaynak kodundan satır satır aktarılan numpy karşılığıyla ölçülür (`keyfinder_port.py`).
  Doğrulama: libKeyFinder'ın kendi birim testleri: alçak geçiren süzgecin 81 Fisher katsayısı (`lowpassfiltertest.cpp`,
  göreli fark < 10⁻⁶), La–Do–Mi üçlüsü → la minör (`keyfindertest.cpp` BasicUseCase), 10 sn + 4 örnek → 44 100 örnek
  ve 11 atlama (ProgressiveUseCase), sessizlik → SILENCE.
- **B** resmî kodla ölçülür: PyPI'daki Essentia tekeri (`essentia 2.1b6.dev1389`, cp313 manylinux).

Ön kayıt: [`ON-KAYIT.md`](ON-KAYIT.md).
Sonuç: [`SONUC.md`](SONUC.md).
