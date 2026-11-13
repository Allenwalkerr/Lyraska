# Davul füzyonu: ön kayıt (13 Kasım 2026)

Bu belge **ölçümden önce** yazıldı ve ayrı bir commit'le depoya girdi. Setler, adaylar, ayar ızgaraları, ölçüler, karar
kuralı ve istatistik sonradan değiştirilmez; sapma olursa sonuç belgesinde (`FUZYON-SONUC.md`) "ön kayıttan sapma"
başlığıyla, nedeniyle yazılır. Ses ve model ağırlıkları depoya girmez (yalnızca sayım, süre ve SHA-256). Ürün koduna
dokunulmaz. Bu yazıldığında yalnızca setler hazırlanmış (etiket sayıları biliniyor), hiçbir model bu setlerde
çalıştırılmamıştı.

## 1. Soru

Sahibinin isteği (13 Kasım 2026): "LarsNet'ten iyi özellik alıp niteliği artırabilirsek bunu yap. Mühendisliğini kullan."
Davul karnesi ([`SONUC.md`](SONUC.md)) MDB tam karışımda ±50 ms F: ADTOF (C1) 0,85 / 0,71 / 0,85; HTDemucs + LarsNet (B2)
0,90 / 0,67 / 0,70; HTDemucs + ADTOF (C2) 0,92 / 0,77 / 0,86 (kick / snare / hi-hat). Ama iki sızıntı var: ADTOF'un
ağırlığı MDB'yi ve ENST'yi görmüş olabilir; HTDemucs MDB'nin 12 parçasını MUSDB18 eğitiminde gördü. Demucs'un görmediği 11
parçada B2 kick 0,860, C1 kick 0,744, C2 0,870 / 0,719 / 0,745. Sorular:

1. LarsNet'in güçlü yanı (kick) ADTOF'la birleştirilince kick, C2'nin üstüne çıkıyor mu?
2. Bunu hiçbir modelin eğitimde görmediği bir sette, eşit şartlarda, ayar ve ölçüm ayrı tutularak göstermek.
3. Kazanan yolun maliyeti (sahibinin işlemcisinde şarkı başına süre) kabul edilebilir mi?

## 2. Araştırma özeti (kaynaklar §9; 13 Kasım 2026'da okundu)

- **LarsNet** (Mezza ve ark. 2024): beş ayrı U-Net (kick, snare, toms, hihat, cymbals), her biri stereo STFT genliğine
  (4 096 Hann, adım 1 024, 2 048 kutu, 512 kare) sigmoid maske uygular, faz karışımınki; köklerin her biri ötekilerden
  bağımsız hesaplanır (α-Wiener kapalıyken). README ve makale girişi "stereo drum mixture" diyor: tam karışım için
  yazılmamış (tam şarkıda ne olduğu hiç ölçülmemiş). Eğitim: yalnızca StemGMD (Groove MIDI Dataset'ten, Logic Pro X'in
  on akustik kitiyle; altısı eğitimde).
- **ADTOF Frame_RNN** (`Frame_RNN_adtofAll_0`, Zehren ve ark. 2023): 100 kare/sn, beş sigmoid çıkış (etiket sırası 35, 38,
  47, 42, 49 = BD, SD, TT, HH, CY+RD), yayımlanan eşikler 0,22 / 0,24 / 0,32 / 0,22 / 0,30, madmom
  `NotePeakPickingProcessor(smooth=0, pre_avg=0,1, post_avg=0,01, pre_max=0,02, post_max=0,01, combine=0,02)`.
  Eğitim verisi kesin değil: kodda `adtofAll` senaryosu yok; en olası `all` (ADTOF-YT, ADTOF-RGW, RBMA13, ENST, MDB),
  dar seçenek `adtof-all` (yalnız ADTOF-YT + RGW). TMIDT ikisinde de yok. Slakh kodda var ama yükleyicisi kapalı
  (`dataLoader.py`, `getAllDatasets`, yorum satırı) ve yalnızca `slakh2100-acc` senaryosunda eğitimde; ağırlık
  9 Kasım 2023'te depoya girdi, Zehren'in Slakh'la eğittiği makaleden (Temmuz 2024) önce; Signals 2023'ün veri tablosunda
  Slakh yok.
- **HTDemucs** (`htdemucs`, Rouard ve ark. 2023): MUSDB18-HQ + şirket içi 3 500 şarkılık setten seçilen 800 şarkı. Slakh,
  MedleyDB (MUSDB18 dışında) ya da başka set adı geçmiyor; iç setin içeriği bilinmiyor.
- **Spleeter**: Deezer'ın iç setleri (bu ölçümde aday değil).
- **Füzyon literatürü:** Wu ve ark. 2018 (TASLP derlemesi) ezgisel içeriği bastıran ön işlemlerin "kayda değer" kazanç
  vermediğini yazıyor. Ishizuka ve ark. 2021 ayrılmış davulda (Spleeter) hi-hat'in bozulduğunu bildiriyor. Riley ve Dixon
  2024 (ISMIR LBD) Demucs → ADTOF vuruşları + ayrı bir davul kökü ayırıcıyla sınıf ve hız: kural tabanlı geç füzyon.
  ADT modellerinin **etkinlik düzeyinde** birleştirildiği birincil bir kaynak bulunamadı. Buradaki F2/F4/F5 bu yüzden
  bilinen bir yöntemin tekrarı değil, mühendislik denemesidir; aynı ölçüt ve ayarla kontrolüne (eşiği ayarlanmış ADTOF)
  karşı sınanır.

## 3. Setler

### 3.1 Slakh2100-redux test (birincil; karar buna göre)

- Manilow ve ark., "Cutting Music Source Separation Some Slakh", WASPAA 2019. Zenodo 4599666 (**CC BY 4.0**,
  `slakh2100_flac_redux.tar.gz`, 104 322 767 708 bayt, MD5 `f4b71b6c45ac9b506f59788456b3f0c4`). Lakh MIDI'den
  örnek tabanlı sanal çalgılarla (Kontakt) çizilmiş, otomatik karıştırılmış parçalar; mono, 44,1 kHz.
- **Kopyalar:** resmî arşiv tek parça gzip tar (rastgele erişim yok; bu makinede 3,6–22 MB/sn). Parça parça erişim için
  Hugging Face'teki iki kopya kullanıldı: karışımlar `DreamyWanderer/Slakh2100-FLAC-Redux-Reduced` (`data/test/…/mix.flac`;
  kartı "cc-by-nc-sa-4.0" diyor, asıl lisans resmî kaydınki), metadata ve MIDI `aashishbishow/slakh2100_midi_only_redux`.
  **Doğrulama:** resmî arşiv (HF'deki `projectlosangeles/Slakh2100` kopyası) akıtılarak okunur, akışın MD5'i Zenodo'nunkiyle
  karşılaştırılır ve kullanılan her dosya (mix.flac, metadata.yaml, davul MIDI'si) bayt bayt karşılaştırılır. Tek bir fark
  bile çıkarsa resmî dosya kullanılır ve o parçalarda ölçüm baştan yapılır.
- **Seçim:** `test` bölümünün 151 parçasının hepsi (hepsinde tek, çizilmiş davul kökü var). Her parçadan tek kesit: [30, 90) sn
  (parça 90 sn'den kısaysa son 60 sn); bütün adaylar aynı kesiti görür. Değerlendirme penceresi kesitin [0,5; 59,5) sn'si
  (kesik kenarın yarattığı yapay başlangıç sayılmasın).
- **Etiket:** davul kökünün MIDI'si (`MIDI/Sxx.mid`, kökü çizen dosyanın kendisi; slakh-utils README). Nota başı (hız > 0)
  → ADTOF'un `SLAKH2100_MIDI[kit]` tablosu (Slakh'ın kitleri General MIDI değil; bilinmeyen nota olduğu gibi geçer, ADTOF'un
  `removeIfUnknown=False`'u) → `MIDI_REDUCED_3` (35, 36 kick; 37, 38, 39, 40 snare; 42, 44, 46 hi-hat). Aynı sınıfta, son
  tutulan etiketten 20 ms'den yakın etiket birleştirilir (katmanlı notalar, ör. trampet + el çırpma; madmom'un `combine`
  değeri). **Dışlama:** kesitte "seq" notası (tek notanın bir kalıp çaldığı, tabloda demetle eşlenen nota) olan parça
  dışlanır, çünkü kalıbın vuruş zamanları bilinmiyor: 15 parça (funk_kit, pop_kit, street_knowledge_kit). Kalan **136 parça,
  136 dk; kick 9 480, snare 8 659, hi-hat 21 375** etiket. Kitler (151 içinde): ar_modern_sparkle 26, ar_modern_white 23,
  stadium 22, session 22, street_knowledge 21, funk 15, pop 13, garage 9.
- SHA-256: kullanılan 136 `mix.flac`'ın (`sha256sum test/<parça>/mix.flac` satırlarının, parça sırasıyla) SHA-256'sı
  `ed47c68bfe23fef7828331609813f5b07b4e12e79a94c2c9119a569e030af8c4`; etiket dosyalarının birleşiminin
  `f4a5ff1a545f1ea04deb9bee21ac17f2f669f60a7a2f95c47bf5d0c196bbd5c3`. Hazırlayan betik [`fuzyon/slakh_hazirla.py`](fuzyon/slakh_hazirla.py).
- **Etiket denetimi (bilgi, karara girmez):** resmî arşivden test parçalarının davul kökü (`stems/Sxx.flac`) çıkarılır;
  aynı kesitte ADTOF (yayımlanan eşikler) ölçülür. Etiketler doğruysa ayrıştırmasız davulda F yüksek olmalı; kick ya da
  snare'de < 0,80 çıkarsa etiket kuralı şüpheli sayılır ve sonuçta bu açıkça yazılır (ölçüm yine raporlanır). Eşleşen
  çiftlerin ortanca zaman farkı da yazılır (MIDI ile çizilmiş ses arasındaki kayma).

**Sızıntı denetimi (Slakh test):**

| Model    | Eğitim verisi                              | Slakh'ı görmüş olabilir mi                                                                                                                                                            |
| -------- | ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ADTOF    | `all` ya da `adtof-all` (kesin değil)      | İkisinde de yok; Slakh yükleyicisi kodda kapalı; ağırlık Slakh'lı makaleden önce. **Ses sızıntısı yok** (kesinlik: yüksek ama "doğrulanamadı", çünkü `adtofAll` kodda tanımlı değil). |
| HTDemucs | MUSDB18-HQ + iç 800 şarkı                  | Makalede yok. İç setin içeriği bilinmiyor: **doğrulanamadı**, belirti yok.                                                                                                            |
| LarsNet  | StemGMD (Groove MIDI, Logic Pro X kitleri) | Yok. Slakh'ın kitleri Kontakt'ın; MIDI kaynağı (Lakh) farklı.                                                                                                                         |

Kalan risk **beste düzeyinde**: Slakh'ın şarkıları Lakh MIDI'deki pop şarkıları; ADTOF-RGW / YT'de aynı şarkıların gerçek
kaydı olabilir (davul partisi benzer, ses farklı). Ölçülmedi; ses sızıntısı değildir.

### 3.2 Ayar seti: Slakh2100-redux validation

`validation` bölümünden parça numarası sırasıyla, aynı dışlama kuralını geçen **ilk 60 parça** (2'si dışlandı), aynı kesit
ve pencere: 60 dk; kick 4 456, snare 3 557, hi-hat 9 137. Mix SHA-256 listesinin SHA-256'sı
`046ee0b20589e95bb6241bca9c82927f2bf3b66547f1d2e59a8bf948acc15802`, etiketlerinki
`7e082307d3ba132cbe4f133e58a7265faec680f8fbc8346d4b0e1e8344166bf9`. **Bütün ayarlar (§4.2) yalnızca bu sette yapılır**;
test ve MDB setlerine değiştirilmeden taşınır. Slakh-redux'ün bölmesi aynı MIDI'nin iki bölümde olmamasını sağlar (Zenodo
kaydı: yinelenen MIDI'li parçalar `omitted`'a alındı; o klasör kullanılmaz).

### 3.3 İkincil setler (bilgi; karara girmez)

- **MDB-Drums tam karışım**, 23 parça, önceki karnenin aynısı (full_mix SHA'larının SHA'sı
  `59b2ea110355b07fee5d2e606c9a010932e54255ce5f4f9deb06e25a660891ec`), ayar Slakh'tan (MDB'de ayar yok). İki alt küme:
  23'ün hepsi ve **Demucs'un görmediği 11** (BebopJazz, CoolJazz, FreeJazz, FunkJazz, FusionJazz, LatinJazz, ModalJazz,
  SwingJazz, Shadows, SpeedMetal, Zeppelin). Sızıntı: ADTOF `all` ile eğitildiyse MDB'nin hepsini görmüş olabilir
  (doğrulanamadı); 11'de HTDemucs temiz.
- **ENST-Drums kullanılmaz:** ADTOF'un `all` senaryosu ENST'yi içeriyor (bağımsız değil) ve arşiv 9,6 GB (disk sınırlı).
- **Değerlendirilip reddedilen:** STAR Drums (Weber ve ark. 2025, TISMIR; Zenodo 15690078, BSD-3, ~181 GB): eşlikler
  MUSDB18'den, test bölümünün 31 parçasından 27'si MUSDB18 **eğitim** bölümünde (HTDemucs görmüş), 13'ü Music Delta
  (12'si MDB'de). E-GMD (yalnız davul, StemGMD ile aynı MIDI kaynağı), A2MD (ses üçüncü tarafın, lisansı yok), IDMT-SMT-Drums
  (yalnız davul). Kendi çok kanallı kayıttan etiket üretmek: elle işaretli doğrulama alt kümesi bu oturumda yapılamaz
  (dinleyemiyorum); Slakh'ın MIDI'si kökü çizen dosya olduğu için daha güvenilir.

## 4. Adaylar

### 4.1 Liste

Ortak giriş: kesit (mono, 44,1 kHz). Demucs ve LarsNet'in mono girişi iki kanala çoğaltılır (paketlerin kendi davranışı).

| Kod      | Aday                                                                                                                         | Kick'in kaynağı     | Snare / hi-hat   |
| -------- | ---------------------------------------------------------------------------------------------------------------------------- | ------------------- | ---------------- |
| C1       | ADTOF karışımda, yayımlanan eşikler                                                                                          | ADTOF(karışım)      | ADTOF(karışım)   |
| **C2**   | **Taban:** HTDemucs davul kökü → ADTOF, yayımlanan eşikler                                                                   | ADTOF(Demucs)       | ADTOF(Demucs)    |
| B2       | HTDemucs → LarsNet (kick, snare, hihat kökleri) → ortak seçici (`davul_olcum.rs`, önceki karnenin aynısı)                    | LarsNet(Demucs)     | LarsNet(Demucs)  |
| F1       | **Sınıf başına seçim** (önceki karnenin kural hükmü): kick B2, snare ve hi-hat C1                                            | B2                  | C1               |
| F2       | Kick'te **etkinlik füzyonu**: ADTOF(karışım) kick etkinliği ⊕ LarsNet(Demucs) kick kökünün başlangıç gücü                    | füzyon              | C1               |
| F3       | ADTOF'u LarsNet(Demucs) **kick köküne** uygulama; kick etkinliği, eşik ayarlı                                                | ADTOF(LarsNet kick) | C1               |
| F4       | F2'nin C2 üzerindeki hâli: ADTOF(Demucs) kick ⊕ LarsNet(Demucs) kick                                                         | füzyon              | C2               |
| F5       | **Ucuz füzyon:** ADTOF(karışım) kick ⊕ LarsNet'in doğrudan karışımdaki kick kökü (Demucs'suz)                                | füzyon              | C1               |
| C1k, C2k | Kontrol: C1 / C2, eşikler sınıf başına ayar setinde ayarlanmış (F2–F5'in kazancının eşik ayarından gelmediğini sınamak için) | ADTOF, ayarlı       | ADTOF, ayarlı    |
| B3       | Bilgi: LarsNet doğrudan karışımda → ortak seçici                                                                             | LarsNet(karışım)    | LarsNet(karışım) |

F5'in gerekçesi: LarsNet'in tek U-Net'i (kick) Demucs'un ~1/20'si maliyetinde; karışımda LarsNet'in kick maskesi bas
gitarı da geçirebilir, ama füzyonda yalnızca ADTOF'un kick etkinliğini desteklemesi gerekiyor. Ölçülmeden bilinmiyor.

### 4.2 Ayarlar (yalnızca Slakh ayar setinde, §3.2)

- **Füzyon (F2, F4, F5):** ADTOF'un kick etkinliği `a[k]` (100 kare/sn) ve LarsNet kick kökünden başlangıç gücü: kare k'nin
  ortası k·441. örnek, 2 048 periyodik Hann, `E[k] = Σ|X|²`, `L = ln(1 + E / (0,01·Ē))`, `d[k] = max(0, L[k] − L[k−1])`,
  `s[k] = min(1, d[k + ℓ] / D)`. Birleşim "toplam" `w·a + (1 − w)·s` ya da "max" `max(w·a, (1 − w)·s)`; vuruşlar ADTOF'un
  tepe seçicisiyle (madmom, ADTOF'un parametreleri), eşik θ. Izgara: w ∈ {1,0; 0,9; …; 0,0}, kip ∈ {toplam, max},
  D ∈ {2, 4, 8}, ℓ ∈ {0, −1, +1} kare, θ ∈ {0,10; 0,12; …; 0,88} (ADTOF'un kendi ızgarası, `np.arange(0.1, 0.9, 0.02)`).
  w = 1 saf ADTOF'tur. Ölçüt: ayar setinde ±50 ms toplanmış kick F'si (pencere içinde); eşitlikte ızgaradaki ilk sıra
  (önce ℓ = 0, büyük w, toplam, küçük D, küçük θ). Kod [`fuzyon/fuzyon.py`](fuzyon/fuzyon.py).
- **F3, C1k, C2k:** yalnızca θ, aynı ızgara ve ölçüt (C1k, C2k sınıf başına).
- **B2, B3:** önceki karnenin ortak seçicisi (δ ∈ {0,05 … 2,00}, τ ∈ {−20 … +20} ms, sınıf başına); ayar setinin 60
  parçasının hepsiyle (`ayar-tum.json`, `--ayar-kaynagi`).
- C1, C2: ayarsız (yayımlanan eşikler).

## 5. Ölçüler

- **Ana:** sınıf başına ±50 ms toplanmış F (`mir_eval.onset` kuralı, en büyük birebir eşleşme;
  `examples/davul_olcum.rs`'in `match_events` aktarımı, önceki karnede mir_eval 0.8.2'yle 0 uyuşmazlık). **İkincil:** ±30 ms,
  kesinlik ve duyarlık, eşleşen çiftlerde ortanca zaman farkı. Bu sette de Rust'ın sayımları mir_eval'le yeniden denetlenir
  ([`mireval_denetim.py`](mireval_denetim.py); TP tam eşit, parça F'si ≤ 1e-12); tutmazsa sonuç yazılmadan Rust düzeltilir.
- **Hız:** ayrı bir geçişte, ölçümden sonra, başka ağır iş yokken: Slakh testinin ilk 10 parçasının **tam uzunlukta**
  karışımı; her aşama (HTDemucs, LarsNet'in her kökü ayrı, ADTOF'un girişi + ağı, füzyonun kendisi) duvar saati, işlem
  süresi ve tepe bellek; "4 dakikalık şarkı başına saniye" olarak (süreye oranla).

## 6. İstatistik

- %95 GA: parçalar üzerinden bootstrap, 10 000 yeniden örnekleme, tohum `0xDA7_0123` (önceki karnenin aynısı).
- Eşli karşılaştırma **C2'ye karşı**: aynı yeniden örneklemelerle ΔF, iki yönlü p = 2·min(P(ΔF* ≤ 0), P(ΔF* ≥ 0)).
- **Birincil aile (Holm–Bonferroni, α = 0,05), 9 test:** kick'te {C1, B2, F1, F2, F3, F4, F5} − C2 ve snare, hi-hat'te
  C1 − C2. (F1, F2, F3, F5'in snare / hi-hat'i C1'inkiyle, F4'ünkü C2'ninkiyle aynıdır; ayrı test edilmez.) Kontroller,
  B3, MDB ve etiket denetimi aile dışıdır.

## 7. Karar kuralı (Slakh test, ±50 ms)

1. Aday X ∈ {B2, F1, F2, F3, F4, F5} **C2'nin yerine seçilir** ⇔ hepsi:
   a. kick'te ΔF(X − C2) ≥ **+0,02** ve Holm sonrası anlamlı;
   b. snare ve hi-hat'te ΔF(X − C2) ≥ **−0,005** (nokta tahmini);
   c. **kontrol koşulu** (yalnızca ayarlı adaylar): kick'te X, aynı ADTOF girişinin eşiği ayarlanmış kontrolünü en az
   **+0,01** geçer (F2, F5 → C1k; F3, F4 → C2k). Geçmezse kazanç "LarsNet'ten değil, eşik ayarından" sayılır;
   d. hız sınırının altında (§8).
2. Birden çok aday seçilebiliyorsa: kick F'si en yüksek olan; ilk ikisi arasındaki fark < 0,01 ise daha ucuzu.
3. Hiçbiri seçilemiyorsa **C2 kalır** (C2 hız sınırının altındaysa; değilse C1).
4. **Ucuz yol notu** (bilgi): seçilenle F5 ya da C1 arasındaki fark her sınıfta < 0,02 ise "ucuz yol neredeyse aynı"
   yazılır (karar sahibinin).
5. Karar öneridir; Görsel Yönetmen'e bağlama ayrı iştir (önceki karnenin §7 çerçevesi: yeni analiz parçası, güvenli modda
   toplam nabız ≤ 1/sn, davul olayları yeni parlama kaynağı değil).

## 8. Hız sınırı

- Sınır: **4 dakikalık şarkı başına 120 sn** (gerçek zamanın 0,5 katı), bu bulut makinesinde PyTorch / TensorFlow ile
  ölçülen toplam (bütün aşamalar), **katsayı 1,0** ile sahibinin Ryzen 7 7435HS'sine taşınmış sayılır.
- Gerekçe: analiz arka planda ve şarkı başına bir kez yapılır (önbellek); 2 dakika, bir albümün gece boyunca hesaplanmasına
  izin verir, ama bütün kütüphane (ör. 2 000 şarkı) ~3 gün sürer: bu yüzden "yüksek kalite" seçeneği olarak düşünülür,
  varsayılan değil. Katsayı 1,0: Ryzen'in 8 çekirdeği bu makinenin 4 çekirdeğinin ~2 katı iş yapar, ama üründe çalışacak
  tract PyTorch'un oneDNN'inden genelde yavaştır (`BILGI-BIRIKIMI`: "Hız bulutta değil, kullanıcının işlemcisinde ölçülür";
  söz modelinde tract + VNNI'siz işlemci 33 kat fark yarattı). İkisi kabaca birbirini götürür; asıl sayı Ryzen'de tract'la
  ölçülmeden kesin değildir ve sonuçta böyle yazılır.

## 9. Kaynaklar

- LarsNet: <https://github.com/polimi-ispl/larsnet> (`17d631fd18e7`; ağırlık zip'i 539 739 454 bayt, kick / snare / hihat
  SHA-256 önceki karnedekiyle aynı: `ed821b6a…`, `78bd7500…`, `ac004ac2…`; toms `69911298…`, cymbals `889804c4…`); Mezza,
  Giampiccolo, Bernardini, Sarti, Pattern Recognition Letters 183 (2024), arXiv 2312.09663. `unet.py` (n_fft 4 096,
  adım 1 024), `config.yaml`.
- ADTOF: <https://github.com/MZehren/ADTOF> (`b3968fb332f6`); `adtof/model/dataLoader.py` (senaryolar, Slakh yükleyicisi),
  `adtof/model/hyperparameters.py` (eşikler), `adtof/model/peakPicking.py`, `adtof/ressources/instrumentsMapping.py`
  (`SLAKH2100_MIDI`, `MIDI_REDUCED_3`); Zehren, Alunno, Bientinesi, Signals 4(4) (2023); Zehren ve ark., arXiv 2407.19823 (2024).
- HTDemucs: Rouard, Massa, Défossez, ICASSP 2023, arXiv 2211.08553; <https://github.com/facebookresearch/demucs> README.
- Slakh: Zenodo 4599666; <https://github.com/ethman/slakh-utils> README; HF kopyaları §3.1'de.
- STAR Drums: Weber, Uhle, Müller, Lang, TISMIR 8(1) (2025), doi 10.5334/tismir.244; Zenodo 15690078.
- Wu ve ark., "A Review of Automatic Drum Transcription", IEEE/ACM TASLP 26(9) (2018); Ishizuka ve ark., Signals (2021),
  arXiv 2105.05791; Riley, Dixon, ISMIR 2024 LBD, arXiv 2509.24853.
