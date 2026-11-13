# Davul karnesi: ön kayıt (13 Kasım 2026)

Bu belge **ölçümden önce** yazıldı ve ayrı bir commit'le depoya girdi. Yöntem, setler, adaylar, ölçüler, kabul eşiği ve
istatistik sonradan değiştirilmez; sapma olursa sonuç belgesinde (`SONUC.md`) "ön kayıttan sapma" başlığıyla, nedeniyle
yazılır. Ses dosyaları ve model ağırlıkları depoya girmez (yalnızca ölçümü yapan bulut makinesinin diskinde); burada
araçlar, parça adları ve sayılar durur. Ürün koduna dokunulmaz.

## 1. Soru

Görsel Yönetmen davul vuruşlarına (bas davul, trampet, zil) ayrı tepki verebilmek istiyor (ROADMAP Faz 5 "Kaynak
ayrıştırma"). Bunun için gereken ses değil, **her davul öğesinin vuruş anları** (ve zarfı). Bugün `analysis/hpss.rs`
(Fitzgerald 2010 + Driedger–Müller–Disch 2014 üç parçalı maske; modelsiz, programın içinde) var ama hiçbir yere bağlı
değil ve kalitesi davul öğeleri düzeyinde hiç ölçülmedi. Soru:

1. Lyraska'nın HPSS yolu tam şarkıda kick / snare / hi-hat vuruş anlarını ne doğrulukla buluyor?
2. Lisans yüzünden daha önce elenen ya da hiç denenmeyen hazır modeller (LarsNet, ADTOF, HTDemucs) ne kadar iyi?
3. HPSS yeterli mi; değilse hangisi, hangi dağıtım yoluyla (programın içi ya da yerel paket), ne hesap maliyetiyle?

Ana ölçü **vuruş anı doğruluğu**dur (onset F-ölçüsü); ayrıştırmanın SDR'si ikincildir ve bu ön kayıtta ölçülmez (MUSDB
ölçümü `../kaynak-ayristirma/musdb/` ayrı yürüyor).

## 2. Setler

### 2.1 MDB-Drums (birincil; kabul buna göre)

- Southall, Wu, Lerch, Hockman, "MDB Drums – An Annotated Subset of MedleyDB for Automatic Drum Transcription", ISMIR
  2017 (geç kalan demo). GitHub `CarlSouthall/MDBDrums` (13 Kasım 2026'da `master`, sığ kopya). **Lisans: CC BY-NC-SA 4.0**
  (README: "The audio and annotation files are published under a Creative Commons Attribution-NonCommercial-ShareAlike
  4.0"): yalnızca yerel ölçüm; depoya yalnızca parça adı ve sayılar girer.
- 23 parça (MedleyDB "MusicDelta" serisi), her biri tam karışım (`audio/full_mix`), yalnız davul (`audio/drum_only`) ve
  çok kanallı; 44,1 kHz stereo, toplam 1 308,8 sn (21,8 dk). Tam karışım dosyalarının SHA-256'larının SHA-256'sı
  (`sha256sum full_mix/*.wav | sha256sum`): `59b2ea110355b07fee5d2e606c9a010932e54255ce5f4f9deb06e25a660891ec`.
- Ek açıklama `annotations/class/*_class.txt`: satır başına zaman (sn) ve sınıf. Sınıf sayıları (23 parça): KD 1 539,
  SD 2 654, HH 2 639, CY 1 002, TT 90, OT 70. **Ölçülen üç sınıf:** kick = `KD`, snare = `SD`, hi-hat = `HH` (açık ve
  kapalı birlikte; MDB'nin sınıf dosyası zaten öyle). TT, CY, OT ölçülmez.
- **İki kat (fold):** MIREX 2017 davul transkripsiyonu bölmesi (depodaki `MIREX2017.md`). Kat A = MIREX "Training Set"
  12 parça (80sRock, BebopJazz, Britpop, CoolJazz, Disco, FunkJazz, FusionJazz, Reggae, Rock, Rockabilly, Shadows,
  Zeppelin; belgede "Zepplin" yazımı, dosya adı `Zeppelin`), kat B = "Test Set" 11 parça (Beatles, Country1, FreeJazz,
  Gospel, Grunge, Hendrix, LatinJazz, ModalJazz, Punk, SpeedMetal, SwingJazz). Ayarı olan her aday (§4) bir katta ayarlanır,
  öbüründe ölçülür; iki yön birleştirilince **23 parçanın her biri, kendisini görmemiş bir ayarla** ölçülmüş olur.
- **Koşul:** birincil `full_mix` (Görsel Yönetmen şarkının kendisini görür). İkincil `drum_only` (ayrıştırmasız üst sınır;
  LarsNet'in asıl girişi), kabul kuralına girmez.

### 2.2 ENST-Drums (ikincil; bilgi, kabul kuralına girmez)

- Gillet, Richard, "ENST-Drums: an extensive audio-visual database for drum signals processing", ISMIR 2006. Zenodo
  21506051 (`enst_drums_v1_1.tar.zst`, 9,6 GB), **CC BY-NC-ND 4.0**, araştırma amaçlı: yalnızca yerel ölçüm.
- Yalnızca eşlikli ("minus-one") parçalar: davulun `wet_mix` kaydı + `accompaniment`, **kazanç 1 ile düz toplam** (stereo,
  44,1 kHz). Literatürde eşlik düzeyi değişiyor (ör. ADTOF'un `enst_sum`'u önceden hazırlanmış dosya); bu yüzden sayılar
  yayımlanmış ENST sayılarıyla birebir karşılaştırılmaz.
- Sınıf eşlemesi ADTOF'un `instrumentsMapping.py`'sindeki `ENST_MIDI` + `MIDI_REDUCED_3`: kick = `bd`; snare = `sd`, `sd-`,
  `rs`, `cs`; hi-hat = `chh`, `ohh`. Gerisi ölçülmez.
- **Ayar ENST'de yapılmaz:** ayarlı adaylar MDB'nin 23 parçasının hepsiyle ayarlanır (aynı ızgara, aynı ölçüt) ve ENST'ye
  değiştirilmeden uygulanır (setler arası genelleme).
- Arşiv bu oturumda indirilemez ya da açılamazsa ENST ölçülmez ve sonuçta "ölçülmedi" yazılır.

### 2.3 Değerlendirilip kullanılmayanlar

- **IDMT-SMT-Drums** (Zenodo 7544164, CC BY-NC-ND 4.0, 287 MB): yalnız davul (eşliksiz), kısa döngüler; Görsel
  Yönetmen'in sorusuna (tam şarkı) uymuyor.
- **StemGMD** (Zenodo 7860223, CC BY 4.0, 187 GB): yalnız davul, sentetik; LarsNet onunla eğitildi (yanlı olur), boyutu
  bu makinenin diskini aşar.
- **ADTOF-RGW / ADTOF-YT** (Zenodo 10084510, istek üzerine; yalnızca mel spektrogram, ses yok): Lyraska'nın kendi
  spektrumuyla ölçülemez. **RBMA13**: ses ve ek açıklama tek bir birincil kaynaktan bulunamadı.
- **madmom'un davul modeli:** yok. `CPJKU/madmom_models` (CC BY-NC-SA 4.0) yalnızca beats, chords, chroma, downbeats,
  key, notes, onsets, patterns içeriyor (13 Kasım 2026'da listelendi); Vogl ve ark.'nın davul ağları madmom'a girmedi.

## 3. Ölçüler

- **Ana ölçü:** sınıf başına (kick, snare, hi-hat ayrı ayrı) onset F-ölçüsü, **±50 ms**, `mir_eval.onset` kuralıyla
  (her tahmin ve her işaret en çok bir kez eşlenir; en büyük eşleşme, `mir_eval.util.match_events`). Parçalar arasında
  **toplanmış sayımlarla** (bütün parçaların TP, FP, FN toplamından tek F; Zehren ve ark. 2023 §4'teki gibi). Kesinlik ve
  duyarlık da yazılır.
- **İkincil:** aynı hesap **±30 ms** (Lyraska'nın senkron hedefi ±20 ms'e daha yakın); parça başına F'lerin ortalaması
  (mir_eval'in parça başına `f_measure`'ı); eşleşen çiftlerde ortanca zaman farkı (tahmin − işaret, ms; görüntü
  gecikmesi için).
- **Uygulama:** değerlendirme Rust'ta (`examples/davul_olcum.rs`). Birebirliği bir Python betiği denetler: aynı tahmin
  dosyalarıyla `mir_eval.onset.f_measure` (mir_eval 0.8.2) parça ve sınıf başına; TP sayıları **tam eşit**, F farkı
  ≤ 1e-12 olmalı. Tutmazsa sonuç yazılmadan önce Rust düzeltilir.

## 4. Adaylar

Ortak ön işlem: ses programdaki gibi açılır (`audio::decode::Decoder`), kanalların ortalaması mono, 44,1 kHz'te
2 048 noktalı Hann penceresi, 60 kare/sn; k. karenin penceresi `spectrogram.rs`'in `frame_end(k)` örneğinde biter (şarkı
açılınca çalışan analizin kare düzeni). Kare zamanı pencerenin ortası.

| Kod | Aday                                    | Ne yapılır                                                                                                                                                                                                           | Lisans → dağıtım yolu                                                               |
| --- | --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| A0  | Lyraska bant (HPSS'siz, denetim)        | Ham genliğin kick (30–150 Hz), snare (150–5 000 Hz), hi-hat (5–12 kHz) bant enerjisi (`hpss.rs`'in bantları) → ortak vuruş seçici                                                                                    | Programın kodu → **P**                                                              |
| A1  | **Lyraska HPSS**                        | `analysis::hpss::Hpss` (değiştirilmeden) → `HpssFrame.kick / snare / hihat` → ortak vuruş seçici                                                                                                                     | Programın kodu → **P**                                                              |
| B1  | HTDemucs drums + Lyraska HPSS           | Demucs 4 (`htdemucs`, resmî `demucs` paketi, `--two-stems drums`, varsayılan ayar; `demucs.separate.main` öncesi `torch.manual_seed(0)`, çünkü Demucs'un rastgele kaydırması tohumsuz) → davul kökü → A1'in aynısı   | Demucs kodu MIT, `htdemucs` ağırlığı lisansı belirsiz (`BILGI-BIRIKIMI` §6) → **Y** |
| B2  | HTDemucs drums + **LarsNet** + vuruş    | B1'in davul kökü → LarsNet (resmî `polimi-ispl/larsnet` `separate.py`, varsayılan, α-Wiener yok) → `kick`, `snare`, `hihat` kökleri → her kökün tüm bant enerjisi → ortak vuruş seçici                               | Ağırlık **CC BY-NC 4.0** (README), kodda lisans dosyası yok → **Y**                 |
| C1  | **ADTOF** Frame_RNN (`adtofAll_0`)      | Resmî `MZehren/ADTOF` (Keras/TensorFlow + madmom) karışımın kendisiyle, yayımlanan eşikler (BD 0,22, SD 0,24, HH 0,32), ayar yok. Resmî kod bu makinede kurulamazsa `xavriley/ADTOF-pytorch` (README: ~−0,2 F puanı) | Depo içeriği **CC BY-NC-SA 4.0** (README) → **Y**                                   |
| C2  | HTDemucs drums + ADTOF (ikincil, bilgi) | B1'in davul kökü → C1                                                                                                                                                                                                | **Y**                                                                               |
| S1  | Spleeter 4stems drums + HPSS (koşullu)  | Yalnızca `spleeter` bu makinede 30 dakikada kurulabilirse; kurulamazsa "ölçülmedi"                                                                                                                                   | Kod ve ağırlık MIT (JOSS makalesi) → **P**                                          |

- Ağırlık özetleri (SHA-256; LarsNet README'deki Google Drive bağlantısı, 539 739 454 baytlık zip):
  - LarsNet `kick`: `ed821b6a69b1ef0413ac9ef7958ac9a37e5f4f056e66f0191496bf903ac2628d`
  - LarsNet `snare`: `78bd75001ff6c52b23de6245cecd1606adbd45348e0216f6d8c116553013e4fd`
  - LarsNet `hihat`: `ac004ac24a26e77f6d39671ed8ba45c3f476e956900d469ebb402386dad11dd7`
  - ADTOF `Frame_RNN_adtofAll_0.data-00000-of-00001`: `ff611129cb4a4d30722a54251e893341a58a016a40c419ab1e3786fc77a04779`
  - ADTOF `Frame_RNN_adtofAll_0.index`: `3fe35e421c448c395984168cd3aa1f979def902df784b6766291e55bb9aa069f`
  - ADTOF-pytorch `adtof_frame_rnn_pytorch_weights.pth`: `1bc986e596ec47ba0b44916f87cd4a39f0b2bec23596df3fb5d0e87749217320`
    Kod sürümleri: LarsNet `17d631fd18e7`, ADTOF `b3968fb332f6`, ADTOF-pytorch `85c192e78f71`.
- **ADTOF ve MDB sızıntısı:** Zehren ve ark. 2023 (Signals 4(4), Tablo 5) "All five" ile "ADTOF-RGW, ADTOF-YT" modelleri
  MDB'de aynı 0,81'i veriyor; yayımlanan ağırlığın adı `adtofAll` ve kodda `adtof-all` senaryosu yalnızca ADTOF-YT +
  ADTOF-RGW (F70) ile eğitiyor (`dataLoader.py`). Ad benzerliğinden yayımlanan modelin MDB'yi **görmediği** sonucu
  çıkıyor; ama ağırlığın hangi senaryoyla eğitildiği birincil kaynakta yazılı değil: doğrulanamadı, sonuçta da böyle yazılır.
- **LarsNet** davul karışımı için eğitildi (StemGMD); tam şarkıya doğrudan verilmez, önce davul kökü ayrılır (B2).
  Yayımlanmış vuruş anı sonucu yok (makale yalnızca nSDR veriyor: StemGMD'de ortalama 17,7 dB).

### 4.1 Ortak vuruş seçici (A0, A1, B1, B2, S1)

Kare başına enerji `E[n]` (sınıf başına). Ölçek bağımsız log sıkıştırma ve pozitif fark:

- `L[n] = ln(1 + E[n] / (0,01 · Ē))`, `Ē` = parçadaki `E`'nin ortalaması (sessiz parça: vuruş yok).
- `d[n] = max(0, L[n] − L[n−1])`.
- Kare `n` vuruştur ⇔ `d[n] = max(d[n−3 … n+3])`, `d[n] ≥ ortalama(d[n−10 … n+10]) + δ` ve önceki vuruştan en az 3 kare
  (50 ms) sonra. Zaman = kare ortası + `τ`.
- **Ayarlanan iki değer (sınıf başına):** `δ ∈ {0,05; 0,10; …; 2,00}` (40 değer), `τ ∈ {−20; −10; 0; +10; +20}` ms. Ölçüt:
  ayar katında ±50 ms toplanmış F; eşitlikte küçük `|τ|`, sonra küçük `δ`. Izgara ve ölçüt bütün adaylarda aynı.
- ADTOF kendi tepe seçicisini kullanır (madmom `NotePeakPickingProcessor`, yayımlanan eşikler); C1'e ek olarak bilgi
  amaçlı "katlarla ayarlanmış eşik" (aynı 2 kat, eşik 0,10…0,88 adım 0,02, ADTOF'un kendi ızgarası) de yazılır, kabul
  kuralında yayımlanan eşikli sürüm kullanılır.

## 5. İstatistik

- **Güven aralığı:** parçalar üzerinden bootstrap (10 000 yeniden örnekleme, tohum `0xDA7_0123`), toplanmış F her
  örneklemede yeniden hesaplanır; %95 yüzdelik aralığı.
- **Eşli karşılaştırma:** her aday A1'e (HPSS) karşı, sınıf başına: aynı yeniden örneklemelerle `ΔF = F_aday − F_A1`;
  %95 aralığı ve iki yönlü p = 2 · min(P(ΔF* ≤ 0), P(ΔF* ≥ 0)) (en az 1/10 000).
- **Çoklu karşılaştırma:** birincil karşılaştırma ailesi = {A0, B1, B2, C1} × {kick, snare, hi-hat} = 12 test, Holm–Bonferroni,
  α = 0,05. C2, S1, `drum_only` ve ENST bilgi amaçlıdır, aileye girmez.
- **Hesap süresi:** her aşamanın duvar saati ve işlemci süresi, sesin saniyesi başına (gerçek zaman oranı), bu makinede
  (4 çekirdek, bulut; sahibinin Ryzen'i değil: `BILGI-BIRIKIMI` "Hız bulutta değil, kullanıcının işlemcisinde ölçülür").
  Ağır işler aynı anda çalıştırılmaz.

## 6. Kabul ve karar kuralı (sınıf başına ayrı)

Eşik dayanağı: Zehren ve ark. 2023 Tablo 5, MDB'de bütün sınıflar toplanmış F: yalnızca küçük kamu setleriyle
(RBMA, ENST, MDB) eğitilmiş model 0,74; aynısının TMIDT ön eğitimli hâli (Vogl ve ark. 2018 yöntemi) 0,75; büyük
kitle verisiyle 0,81. 0,70, "küçük veriyle eğitilmiş derin model" düzeyinin biraz altıdır: Görsel Yönetmen'in ana
nabzı için bundan kötüsü (her üç vuruştan biri yanlış ya da eksik) gözle fark edilir sayılır.

1. **HPSS yeterli** (sınıf c için) ⇔ A1'in MDB `full_mix` ±50 ms toplanmış F'si ≥ **0,70** **ve** en iyi aday A1'i
   **anlamlı** (Holm sonrası) ve **≥ 0,05** farkla geçmiyor.
2. Değilse önerilen aday: A1'i anlamlı geçenlerin en yüksek F'lisi. Aralarında fark < 0,02 ise sırayla: programın içine
   girebilen (P) yerel paketten (Y) önce, sonra daha az işlemci süresi.
3. Hiçbir aday 0,70'e ulaşmıyorsa o sınıf için "henüz yeterli yöntem yok" yazılır; en iyisi yine raporlanır.
4. Karar yalnızca öneridir: Görsel Yönetmen'e bağlama ayrı bir iştir (kendi ön kaydı ve güvenli mod testiyle).

## 7. Görsel Yönetmen'e bağlama planının çerçevesi (karardan bağımsız, önceden yazılı)

- Ayrılmış ses saklanmaz; yalnızca kare başına türetilmiş zarf ve vuruş anları, analiz önbelleğinde **yeni bir parça**
  olarak (kendi sürümüyle, `cache::VERSIONS`; ötekilerin sürümü değişmez).
- Güvenli modda nabız sınırı aynen geçerli: davul vuruşları ayrı olaylar olsa da toplam nabız **≤ 1/sn**, parlaklık hız
  sınırlı; varsayılan mod sınırsız (CLAUDE.md "Görsel güvenlik"). Davul olayları yeni bir parlama kaynağı değil, mevcut
  nabız bütçesinin içinden seçilir.
- Model gerekiyorsa Rust yolu tract (ONNX); dönüşüm `do_constant_folding=False`, SHA-256 denetimi, ayrı kısa ömürlü iş
  parçacığı (`BILGI-BIRIKIMI` "Beat This → ONNX", "tract'ın AVX çekirdekleri").
