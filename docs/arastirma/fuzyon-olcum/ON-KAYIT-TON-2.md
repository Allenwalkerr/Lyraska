# Ton füzyonu 2: EDM dışı yeni sette ön kayıt (11 Aralık 2026)

Bu belge **FMAK'in birincil kümesinde hiçbir yöntemin sonucu görülmeden ve hiçbir birleşim hesaplanmadan** yazıldı ve
ayrı commit'le kaydedildi. Sonuç `SONUC-TON-2.md`'ye sonra yazılır; buradaki set, alt küme kuralı, adaylar, ölçü,
istatistik ve kabul kuralı sonradan değiştirilmez. Sapma olursa sonuç belgesinde "Sapmalar" başlığıyla yazılır. Ürün
koduna dokunulmaz. Ses ve model dosyası depoya girmez: depoya yalnız betikler, sayılar, parça başına sonuçlar (JSONL) ve
seslerin SHA-256'sı girer.

Kaynak öneri: [`../FUZYON-DENETIMI.md`](../FUZYON-DENETIMI.md) §5 "Sıra 1'in ayrıntısı". Önceki ölçüm (aynı yöntemler,
GiantSteps ve GTZAN): [`ON-KAYIT.md`](ON-KAYIT.md), [`SONUC.md`](SONUC.md).

## 1. Set seçimi ve gerekçe

**Seçilen: FMAK** (Wong ve Hernandez, ISMIR 2023 geç gelen bildiri; Zenodo kaydı 10719860). 5 489 parça, şarkı düzeyinde
ton ve kip; sesler Free Music Archive'dan (FMA) tam parça MP3, aynı Zenodo kaydında on arşivde.

| Ölçüt            | Durum                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Lisans           | Etiketler CC BY 4.0 (Zenodo sayfası). Sesler her sanatçının seçtiği Creative Commons lisansıyla (FMA); çoğu "NonCommercial". Ses yalnız ölçüm için geçici olarak indirilir, işlenince silinir, depoya ve programa girmez; ölçüm kişisel, ticari değil.                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Ses erişimi      | Zenodo arşivleri HTTP aralık isteğine açık (denendi: `206 PARTIAL_CONTENT`). Bütün arşiv (39,3 GB) indirilmez: merkezi dizin okunur, yalnız gereken MP3 üyesi indirilir, CRC32 denetlenir. 5 489 parçanın hepsi arşivlerde var (denendi). Diskte aynı anda en çok işçi sayısı kadar MP3 durur.                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Etiket kalitesi  | Zenodo: "expert-labeled". mirdata'nın belgesi bir yerde "bir örnek iki etiketçiyle çapraz etiketlendi, uyuşma yüksek", başka bir sürümde "mutlak kulaklı, 20 yıllık tek etiketçi" diyor; uyuşma sayısı bu oturumda bulunamadı (bildirinin tam metni okunamadı). FMAKv2 (Zenodo 12759100) 218 parçanın etiketini değiştirir; değişikliklerin FMAK yazarlarınca **doğrulanmadığı** yazılı. Bu yüzden **birincil etiket v1** (`fma_keys_metadata.csv`, MD5 `d80a03bc…`), v2 (`fmakv2.csv`, MD5 `3b2d1678…`) yalnız bilgi. Etiket dağılımı: 2 812 majör, 2 677 minör; 24 tonun hepsi var.                                                                                                                              |
| EDM oranı        | FMA'nın kendi tür ağacından (`fma_metadata/tracks.csv`, `genres_all`, köke çıkılarak). Kökleri arasında **Electronic** olan 1 841 parça birincil kümeden çıkar; türü hiç olmayan 84 parça da çıkar. **Birincil küme: 3 564 parça** (211,8 saat), FMA etiketine göre EDM oranı %0. Birincil kümedeki kökler (çok köklü parça her kökünde sayılır): Rock 1 833, Folk 1 120, Pop 947, Experimental 361, Instrumental 300, International 249, Hip-Hop 208, Classical 166, Country 144, Jazz 128, Blues 85, Soul-RnB 69, Spoken 35, Old-Time / Historic 35, Easy Listening 22; tek köklü 1 790 parça; v1 ≠ v2 etiketli 171 parça. Elektronik sesli ama başka türle etiketlenmiş parça olabilir (etiket kullanıcıların). |
| madmom sızıntısı | Eğitim verisi (Korzeniowski–Widmer 2018 §3, FUZYON-DENETIMI §5): GiantSteps MTG (Beatport), yazarların 1 504 klasik parçası, McGill Billboard (ticari pop). FMA (2017) ve FMAK (2023) yok. **Kalan risk:** 1 504 klasik parçanın listesi yayımlanmadı; FMA'daki CC lisanslı klasik kayıtlarla kesişip kesişmediği denetlenemez. Bu yüzden duyarlılık: Classical kökü olmayan parçalar (bilgi, §6).                                                                                                                                                                                                                                                                                                                 |
| B sızıntısı      | bgate profilleri GiantSteps MTG'nin 600 parçasından (ton v2 SONUC, düzeltme 1). FMA yok.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| C sızıntısı      | libKeyFinder'ın profilleri Sha'ath'ın 2011 tezindeki ticari şarkılarla ayarlandı (bu oturumda tez okunmadı); FMA 2017'de yayımlandı, kesişme beklenmez, doğrulanmadı.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Başka kullanım   | S-KEY (Kong ve ark. 2025, arXiv 2501.12907, Tablo I–II) FMAKv2'nin **tamamında** (Electronic dahil) madmom için MIREX 73,1 bildirir. Bu bir tutarlılık bilgisidir (§7), kabul ölçütü değildir. Kendi kendine öğrenen o yöntemler bu ölçümde aday değildir.                                                                                                                                                                                                                                                                                                                                                                                                                                                         |

Elenen adaylar: **Isophonics** (sesler ticari CD; erişilemez). **KeyFinder seti** (Sha'ath; sesler ticari; C'nin ayarı
olabilir). **Billboard** (madmom'un eğitim verisi). **GTZAN** (zaten ölçüldü; bu ölçümü doğurdu, yeniden birincil
olamaz). **GiantSteps** (EDM; kuralın ikinci şartında kullanılır).

## 2. Alt küme kuralı (tohumlu, sonuçtan bağımsız)

- Liste `ton2/fmak_kosucu.py liste` ile FMA meta verisi (`tracks.csv` SHA-256 `f73260fd…`, `genres.csv` `cbd1d1b8…`; FMA'nın
  `fma_metadata.zip`'inden) ve FMAK v1/v2 etiketlerinden yazılır (liste SHA-256 `74acb06a…`). Her parçaya tohum
  **20261211** ile `random.Random(20261211).shuffle` sırası verilir (`sira`); kümeler: `birincil` (Electronic kökü yok,
  türü var), `elektronik` (Electronic kökü var), `turu-yok`.
- **Birincil koşu:** birincil kümenin bütün parçaları `sira` sırasıyla, 4 işçi (parça i, `i mod 4` numaralı işçiye),
  `nice -n 19`. Koşu sırasında puanlara bakılmaz.
- **Süre kuralı:** birincil koşu başladıktan 5 saat sonra bitmemişse durdurulur; birincil set, `sira`'da **bütün
  parçaları denenmiş en uzun önek** olur. Önek 1 000 parçadan kısaysa hüküm verilmez ("yetersiz veri").
- **Düşen parça:** indirilemeyen ya da A, B, C'den biri hata veren parça ölçümden düşer ve sayılır. Düşen oran %2'yi
  geçerse sonuçta ayrıca yazılır (hüküm yine verilir).
- **Bilgi kümeleri** (birincil bittikten sonra, süre kalırsa; karara girmez): `elektronik` kümesinin tamamı (süre
  yetmezse `sira` öneki), sonra `turu-yok`. Bunlar yalnız §6–§7'deki bilgi satırları için.

## 3. Yöntemler (bileşenler) ve kod

Ton v2'nin ölçüm yolu **aynen**: `../ton-olcum/v2/kosucu.py`'nin `make_estimator`'ı çağrılır (aynı çözme, aynı hesap).

| Kod | Yöntem                                  | Çalışma                                                                                                                             | Güven                          |
| --- | --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ------------------------------ |
| A   | madmom AllConv ton CNN'i ("Ton paketi") | `madmom_cnn.py` (madmom 0.16.1'in numpy aktarımı); `key_cnn.pkl` madmom-0.16.1.tar.gz'den (SHA-256 `c58ba553…`, ton paketiyle aynı) | en büyük olasılık; 24 olasılık |
| B   | Essentia `KeyExtractor` bgate           | PyPI `essentia 2.1b6.dev1389`, `MonoLoader(sampleRate=44100)`                                                                       | `strength`                     |
| C   | libKeyFinder 2.2.8-10 (`941e517`)       | `keyfinder_port.py` (numpy aktarımı; resmî derlemeyle 34/34 aynı, ton v2 SONUC düzeltme 5)                                          | kosinüs farkı                  |

Ortam: Python 3.13, numpy 2.5.5, scipy 1.18.1, mir_eval 0.8.2, essentia 2.1b6.dev1389, ffmpeg (sistem). Python `-I`.

## 4. Adaylar

Taban **A**. Tanımlar [`fuzyon_olc.py`](fuzyon_olc.py)'deki işlevlerin aynısı (o dosyadan içe aktarılır):

| Aday   | Tanım                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **F1** | Çoğunluk oyu A, B, C: en az ikisi aynı tonu diyorsa o ton, yoksa A (`vote`).                                                                                                                                                                                                                                                                                                                                                                                                            |
| **F3** | Uzlaşı, en küçük beklenen kayıp: e = argmax_e Σ_{m∈{A,B,C}} weighted_score(ŷ_m, e); eşitlikte A, B, C sırası (`consensus`).                                                                                                                                                                                                                                                                                                                                                             |
| **F4** | A'nın kendi olasılığıyla en küçük beklenen kayıp (tek model; `mbr_a`).                                                                                                                                                                                                                                                                                                                                                                                                                  |
| **K3** | "Türe göre kapı": parçanın tür etiketinde EDM varsa A, yoksa F3. Etiket kaynağı: FMA'da `genres_all` kökünde Electronic; GiantSteps Key'de **her parça EDM** (setin tanımı: Beatport'un EDM önizlemeleri). Kapının eşiği ya da ayarı yoktur; **birincil sette ayar yapılmaz**. Sonuç: birincil kümede K3 = F3 (hepsi EDM'siz), GiantSteps'te K3 = A (fark tam 0). Yani K3'ün GiantSteps şartı tanımı gereği tutar; gerçek riski etiketin yanlış olmasıdır (bilgi: §6, elektronik küme). |

Parametreli adaylar (F5–F7) bu ölçümde yoktur: önceki ölçümde GS'de geriledi ve set içi ayar gerektirir.

## 5. Ölçü, istatistik ve kabul kuralı

- **Ölçü:** MIREX ağırlıklı puan, `mir_eval.key.weighted_score(etiket, tahmin)` (mir_eval 0.8.2: yalnız yukarı beşli 0,5,
  göreli 0,3, paralel 0,2), parça ortalaması × 100. Puan her zaman etiketten ve tahminden yeniden hesaplanır.
  Bilgi: tam doğru, Camelot uyumu (aynı ton, iki yönlü beşli, göreli; ürünün `is_hit` tanımı).
- **Fark:** aday − A, parça başına puan farkının ortalaması (eşli).
- **İstatistik:** eşli bootstrap %95 GA (10 000 tekrar, tohum 20261113, yüzdelik; `fuzyon_olc.paired`); Wilcoxon işaretli
  sıra (iki yönlü, sıfır farklar atılır); **Holm** düzeltmesi birincil sette 4 aday (F1, F3, F4, K3) üstünde.
- **GiantSteps:** mevcut sonuç dosyaları yeniden kullanılır (`../ton-olcum/v2/sonuclar/giantsteps-{madmom,essentia-bgate,keyfinder}.jsonl`,
  604 parça), aynı bootstrap. **Önceden bilinen değerler** (SONUC.md): GS'de F1 − A eşli %95 GA alt sınırı −2,28, F3 −2,33,
  F4 −0,60; K3 tanımı gereği 0. Yani F1 ve F3 kuralın (b) şartını bu ölçümden önce tutmuyor; bu kural değiştirilmez.

**KABUL** (aday X için, ikisi birden):

- (a) birincil FMAK kümesinde X − A ≥ **+1,00** puan (nokta tahmini);
- (b) GiantSteps'te X − A'nın eşli %95 GA'sının alt sınırı **> −1,00** ("gerilemez").

**Dayanıklı kabul:** KABUL + birincil kümede eşli %95 GA'nın alt sınırı > 0 + Holm düzeltilmiş Wilcoxon p < 0,05.

Birden çok kabul çıkarsa öneri: önce dayanıklılar; içlerinde birincil farkı en büyük olan; farklar 0,5 puandan yakınsa daha az bileşenli olan (F4 tek model; F1, F3, K3 üç yöntem). Kabul çıkmazsa "bu veride
kazanç yok" yazılır; aday ya da eşik sonradan eklenip kabule çevrilmez.

**Ürüne bağlama değil:** kabul çıkarsa bile bu yalnız ölçümdür; ürün planı FUZYON-DENETIMI §7'deki gibi ayrı iştir
(K3 için ürünün tür etiketinden EDM'yi nasıl tanıyacağı ayrıca tasarlanır).

## 6. Bilgi (karara girmez)

- GTZAN satırları (önceki ölçümden, aynı dosyalar): F1, F3, F4 farkları; K3 GTZAN'da tanımsız (GTZAN'da EDM türü yok:
  K3 = F3).
- Birincil kümede duyarlılık: FMAKv2 etiketleriyle; v1 ≠ v2 parçalar çıkınca; **Classical kökü olan parçalar çıkınca**
  (madmom'un klasik eğitim verisiyle olası kesişme); tek köklü parçalar; kök başına F3 − A (çok köklü parça her kökünde).
- Tanılar: A, B, C çiftlerinde Yule Q ve κ (tam doğru), "A yanlışken B ya da C doğru" sayısı, kâhin üst sınırı.
- Elektronik küme (süre kalırsa): A, B, C ve F1, F3, F4 farkları; K3 burada A'ya eşittir: F3 − A, kapının o parçalarda
  vazgeçtiği (ya da kaçındığı) farktır.

## 7. Tutarlılık denetimleri (sonuçtan önce yazıldı)

1. Her ses MP3'ünün CRC32'si arşivin merkezi dizinindekiyle aynı; SHA-256'lar `ses` JSONL'unda.
2. A'nın 24 olasılığının argmax'ı her parçada A'nın tonu (`fuzyon_olc.load_set`'teki denetim).
3. Dosyadaki `puan` mir_eval'le yeniden hesaplanandan farklı değil (fark 0 beklenir).
4. `fuzyon_olc.py`'nin işlevleri bu betiğe içe aktarılınca GS'de önceki SONUC'taki F1, F3, F4 sayıları (−0,75 / −0,73 /
   +0,30 ve GA'ları) birebir çıkar.
5. Bilgi: elektronik ve türsüz kümeler de koşulursa, A'nın **FMAKv2 etiketleriyle bütün 5 489 parçadaki** MIREX puanı
   S-KEY'in bildirdiği 73,1 ile karşılaştırılır (S-KEY madmom'u GS'de 71,0 bulmuş, biz 73,05: uygulama farkı olası; bu
   yüzden yalnız bilgi, eşik yok).

## 8. Betikler

- [`ton2/fmak_kosucu.py`](ton2/fmak_kosucu.py): `liste`, `dizin` (arşivlerin merkezi dizini), `kos` (indir → A, B, C →
  sil). Bu ön kayıtla birlikte yazıldı; birincil kümede çalıştırılmadı. Yalnız türü olmayan kümeden 3 parçada (birincil
  değil, karara girmez; o 3 parçanın tahminleri görüldü) boru hattı denendi: parça başına ≈ 3,3 sn hesap + ≈ 2–6 sn
  indirme.
- `ton2/fmak_olc.py` (sonra yazılır): sonuç JSONL'larını okur, yukarıdaki hesapları yapar; `fuzyon_olc.py`'yi içe aktarır.
- Sonuç JSONL'ları `ton2/sonuclar/` altına sıkıştırılmış (`.jsonl.gz`); özet `ton2/sonuclar/ozet.txt`.
