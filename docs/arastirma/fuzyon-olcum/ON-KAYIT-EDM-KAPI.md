# Ton füzyonu 3: EDM'yi tanıyan kapı, ön kayıt (11 Aralık 2026)

Bu belge **hiçbir kapının puanı hesaplanmadan, hiçbir parçanın ses özelliği ya da dosya tür etiketi toplanmadan**
yazıldı ve ayrı commit'le kaydedildi (önceden görülenler §8'de). Sonuç `SONUC-EDM-KAPI.md`'ye sonra yazılır; buradaki
veri, kurallar, ayar yöntemi, ölçü ve kabul kuralı sonradan değiştirilmez; sapma olursa sonuç belgesinde "Sapmalar"
başlığıyla yazılır. Ürün koduna dokunulmaz. Ses depoya girmez (her dosya işlenince silinir); depoya yalnız betikler,
sayılar ve parça başına küçük sonuçlar (`.jsonl.gz`) girer.

Kaynak: [`SONUC-TON-2.md`](SONUC-TON-2.md). K3 ("parça EDM ise madmom (A), değilse üç yöntemin uzlaşısı (F3)")
dayanıklı kabul edildi, ama yalnız EDM dışı yarısı kanıtlandı: GiantSteps'te (GS) her parça "EDM" sayıldığı için K3
orada tanımı gereği A'ydı. Burada **programın kendi elindeki bilgiyle** EDM'yi tanıyan kurallar ölçülür. Yanlış
"EDM değil" GS'de F3 − A = −0,73 kaybını geri getirir; yanlış "EDM" FMAK'taki +1,51 kazancını kaçırır.

## 1. Veri

| Set                                   | Rolü                         | Parça                                                                     | Tür bilgisi ("doğru EDM")                              |
| ------------------------------------- | ---------------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------ |
| **FMAK** (Zenodo 10719860, etiket v1) | birincil (karışık kütüphane) | `birincil` + `elektronik` kümeleri (5 400 ölçülmüş parça; %34 Electronic) | FMA'nın tür ağacında Electronic kökü (`ton2/` listesi) |
| **GS** (GiantSteps Key)               | birincil (EDM)               | 604 (ton v2'nin dosyaları)                                                | hepsi EDM (setin tanımı: Beatport'un EDM önizlemeleri) |
| **GSMTG** (GiantSteps MTG Key)        | yalnız ses kuralının ayarı   | 1 159'luk süzülmüş listeden tohumlu 300 (aşağıda)                         | hepsi EDM (Beatport)                                   |

- **Ton sonuçları yeniden hesaplanmaz.** A, B, C tahminleri ve puanları önceki dosyalardan: FMAK
  `ton2/sonuclar/fmak-{birincil,elektronik,turu-yok}-*.jsonl.gz`, GS `../ton-olcum/v2/sonuclar/giantsteps-*.jsonl`.
  F3 = `fuzyon_olc.consensus` (A, B, C). Kapı her parça için yalnız "A mı, F3 mü" seçer; puan önceki satırlardan.
- **Bölme (tohumlu, sonuçtan bağımsız):** FMAK'ta ton2 listesinin `sira` alanı (tohum 20261211 karıştırması) ile
  `sira mod 5 == 0` olan parçalar **ayar bölümü** (≈ %20), kalanlar **test bölümü**. Bütün kapılar (ayarı olmayanlar
  da) birincil ölçüde **yalnız FMAK test bölümünde** karşılaştırılır. GS'nin tamamı testtir (ayarda kullanılmaz).
- **GSMTG ayar örneği:** `../ton-olcum/v2/sonuclar/mtg-madmom.jsonl`'daki 1 159 parça numarası sıralanır,
  `random.Random(20261211).shuffle`, ilk 300. Yalnız ses özelliği için indirilir; ton puanı kullanılmaz (madmom GSMTG'nin
  %80'iyle eğitildi, puanı yanlı olurdu).
- **Sesler:** FMAK, ton2 koşucusunun yoluyla (Zenodo arşivinden HTTP aralık isteği, CRC32 denetimi); GS ve GSMTG JKU
  yedeğinden (`www.cp.jku.at/datasets/giantsteps/{backup,mtg_key_backup}/<id>.LOFI.mp3`), MD5 deponun `md5/`
  dosyasıyla denetlenir. Her ses işlenince silinir.
- **Düşen parça:** indirilemeyen ya da özelliği çıkarılamayan parça düşer ve sayılır; ses kuralı gerektirmeyen kapılar
  için de aynı parçalar düşer (bütün kapılar aynı parçalarda karşılaştırılır).

## 2. Dosyanın tür etiketi ve EDM listesi

- **Okuma (ürünün yolu):** ID3v2'nin bütün `TCON` çerçeveleri; ID3v1 türü yalnız başka tür yoksa (`audio/decode.rs`).
  Temizlik `audio/tag_meta.rs` `clean_genres`'in Python aktarımı (`edm/ozellik.py`: numara → ad, "(13)", ";" "/" NUL
  ayırıcıları, "Other", "Unknown" gibi yer tutucular atılır). Temiz tür yoksa **etiket yok**.
- **FMAK:** dosyanın kendi ID3 etiketi (programın gördüğü). FMA'nın `genres_all` alanı **etiket olarak kullanılmaz**;
  o yalnız "doğru EDM" bilgisidir (sanatçının FMA'ya yüklerken seçtiği tür ağacı; dosya etiketiyle aynı olmak zorunda değil).
- **GS:** önizleme dosyalarında tür etiketi yok (bir dosyada denendi: yalnız `TFLT`). Dosya etiketi yerine setin
  Beatport türü (`annotations/genre`, sonuç dosyalarındaki `tur`) kullanılır. Gerekçe: Beatport'tan satın alınan dosyalar
  mağazanın türünü `TCON`'a yazar; bu varsayımdır, burada doğrulanmadı. **Bilgi satırı:** GS dosyaları etiketsiz olsaydı
  (önizlemeler gerçekte öyle) her kapının sonucu ayrıca yazılır.
- **EDM listesi (sabit):** türün anahtarı = küçük harf, yalnız ASCII harf ve rakam ("Drum & Bass" → `drumbass`). Anahtar
  şunlardan birini **içeriyorsa** EDM: `house, techno, trance, electro, edm, dnb, drumandbass, drumnbass, drumbass,
jungle, dubstep, breakbeat, breaks, hardstyle, harddance, dance, rave, idm, glitch, ukgarage, 2step, bigroom,
futurebass`; şunları içeriyorsa **EDM değil**: `dancehall, electroacoustic`. Parçanın türlerinden biri EDM ise etiket
  kararı "EDM", türleri var ama hiçbiri EDM değilse "EDM değil". Ambient, chill-out, downtempo, trip-hop, chiptune,
  "minimal" listede **yok** (bilinçli: kapının amacı madmom'un güçlü olduğu Beatport tarzı dans müziği).

## 3. Sesten basit kural (`edm/ozellik.py`)

Özellikler (ürünün hesabına en yakın Python tanımı):

| Özellik       | Tanım                                                                                                                                                                                                                                                                 | Üründeki karşılığı ve fark                                                                                                      |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Pencere       | süre > 120 sn ise ortadaki 120 sn, değilse tamamı; mono 22 050 Hz (ffmpeg)                                                                                                                                                                                            | ürün bütün şarkıyı analiz eder; GS / GSMTG önizlemeleri 120 sn olduğu için uzunluk eşitlendi                                    |
| Tempo         | librosa 1.0.1 `beat_track` (Ellis DP), atlama 256; [90, 180) aralığına katlanır                                                                                                                                                                                       | `beats.rs` DP (60 kare/sn) + `tempo.rs` oktav kuralı; kurulumda ritim modeli (Beat This) varsa onun vuruşları. Oktav kuralı yok |
| Izgara artığı | her DP vuruşu ±50 ms içindeki başlangıç gücü tepesine oturtulur; 20 sn'lik bölümlerde vuruş numarası aralık / ortanca periyottan (0,65 periyottan kısa aralık fazladan vuruş), doğru en küçük karelerle, 30 ms dışı atılıp 4 tur; bölüm ortancalarının ortancası (ms) | `grid_fit.rs` (bölümler, 30 ms kapısı, 0,65); ürün model vuruşunu oturtmaz, eşikleri (8 / 20 / 40 ms) farklı                    |
| Kapsama       | uydurmaya giren vuruş / bütün vuruş                                                                                                                                                                                                                                   | `grid_fit.rs` kapsama (0,8)                                                                                                     |
| Vuruşta bas   | 150 Hz altının (STFT 2048) log genlik akısı; bölüm başına vuruşlarda (±2 kare en büyük) ve vuruş ortalarında ortalama, büyüğün küçüğe oranı (faz sıçramasından bağımsız); bölümlerin ortancası                                                                        | üründe yok; aynı spektrogramdan hesaplanabilir (`spectrogram.rs` 32 bant) ya da davul paketinin bas davulundan                  |

**Kural:** EDM ⇔ 115 ≤ tempo ≤ 150 **ve** ızgara artığı ≤ r\* **ve** kapsama ≥ c\* **ve** vuruşta bas ≥ k\*.

**Ayar (yalnız ayar bölümünde):** olumlu = GSMTG'nin 300 parçası; olumsuz = FMAK ayar bölümünün `birincil` parçaları
(Electronic kökü yok). FMAK ayar bölümünün `elektronik` parçaları ayarda kullanılmaz (FMA'nın Electronic'i ambient,
chiptune gibi madmom'un üstün olmadığı türleri de içerir). Izgara: r\* ∈ {2,0; 2,5; …; 15,0; ∞} ms, c\* ∈ {0; 0,5; 0,6;
0,7; 0,8; 0,9}, k\* ∈ {1,00; 1,05; …; 3,00}. **Seçim:** duyarlılık ≥ 0,90 olanlar içinde özgüllüğü en büyük; eşitlikte
duyarlılığı büyük; yine eşitse ızgara sırasında ilk (r\* küçükten, c\* büyükten, k\* büyükten). Hiçbiri 0,90'a ulaşmazsa
duyarlılığı en büyük, eşitlikte özgüllüğü en büyük. Ayarda ton puanı kullanılmaz. Seçilen eşikler `edm/esik.json`'a
yazılır ve test puanları hesaplanmadan commit edilir.

## 4. Adaylar (5; Holm 5 üstünde)

Taban **A** (madmom). "Etiket" = §2'nin kararı (EDM / EDM değil / yok); "ses" = §3'ün kuralı.

| Aday   | A'yı seçer (F3'ü değil)                                                                         |
| ------ | ----------------------------------------------------------------------------------------------- |
| **Ka** | etiket EDM; etiket yok → **F3** ("bilinmiyor → EDM değil")                                      |
| **Kb** | etiket EDM; etiket yok → **A** ("bilinmiyor → madmom")                                          |
| **Ks** | ses EDM (etikete bakmaz)                                                                        |
| **Kc** | etiket varsa etiket EDM; etiket yoksa ses EDM                                                   |
| **Kd** | en temkinli: F3 yalnız etiket var ve EDM değil **ve** ses de EDM değil ise; başka her durumda A |

Bilgi (karara girmez): K3 (FMA'nın Electronic kökü, "kâhin etiket") ve her zaman F3, aynı test bölümünde.

## 5. Ölçü, istatistik ve kabul kuralı

- **Ölçü:** MIREX ağırlıklı puan (`mir_eval.key.weighted_score`, 0.8.2), parça ortalaması × 100. **Fark:** aday − A
  (eşli). **GA:** eşli bootstrap %95 (10 000, tohum 20261113, `fuzyon_olc.paired`). **p:** Wilcoxon (iki yönlü, sıfır
  farklar atılır), **Holm** 5 aday üstünde, FMAK test bölümünde.
- **KABUL** (aday X; hepsi birden):
  1. GS'de X − A'nın %95 GA alt sınırı **> −1,00**;
  2. FMAK test bölümünde (birincil + elektronik birlikte, gerçek karışım) X − A **> 0** ve %95 GA alt sınırı **> 0**;
  3. aynı farkın Holm düzeltilmiş Wilcoxon p'si **< 0,05**.
- **Birden çok kabul:** FMAK farkı en büyük olan; farklar 0,30 puandan yakınsa daha basit olan (sıra: Ka, Kb < Ks < Kc
  < Kd). Kabul çıkmazsa "programın elindeki bilgiyle EDM kapısı bu veride kazanç vermiyor" yazılır; aday ya da eşik
  sonradan eklenip kabule çevrilmez.
- **Bilgi:** her kuralın EDM tanıma duyarlılığı ve özgüllüğü (FMAK test: doğru = Electronic kökü; GS: hepsi EDM; GSMTG
  ayar örneği), etiketin bulunma oranı; FMAK'ın tamamında (ayar bölümü dahil) ayarsız kapılar; GS etiketsiz senaryosu;
  `turu-yok` kümesi; FMAK'ta birincil ve elektronik kümeler ayrı ayrı.

## 6. Tutarlılık denetimleri

1. FMAK MP3'lerinin CRC32'si arşivin merkezi diziniyle, GS / GSMTG MP3'lerinin MD5'i deponun `md5/` dosyasıyla aynı.
2. A ve F3 puanları `ton2/fmak_olc.py`'nin yüklemesiyle aynı: kapı her yerde A dediğinde fark tam 0, her yerde F3
   dediğinde FMAK birincil kümede SONUC-TON-2'deki +1,51 ve GS'de −0,73 çıkar.
3. `clean_genres` aktarımı `tag_meta.rs`'in birim testlerindeki örneklerle aynı sonucu verir (betikte denetlenir).

## 7. Betikler ve süre

- `edm/ozellik.py` (bu ön kayıtla): tür etiketi okuma, EDM listesi, ses özellikleri, ses kuralı.
- `edm/kosucu.py` (sonra, koşudan önce): iş listesi, indirme → etiket + özellik → silme; `edm/olc.py` (sonra): ayar,
  eşik dosyası, kapılar, istatistik. Sonuçlar `edm/sonuclar/`.
- **Süre kuralı:** koşu 6 saatte bitmezse durdurulur; FMAK'ta `sira` sırasına göre bütün parçaları denenmiş en uzun önek
  kullanılır (GS ve GSMTG önce koşulur). FMAK test bölümünde 1 000 parçadan az kalırsa hüküm verilmez.

## 8. Ön kayıttan önce görülenler (açıkça)

- GS'nin Beatport tür dağılımı (sonuç dosyalarındaki `tur` sayımı; puanlara bakılmadı): 42 / 604 parçanın türü (minimal,
  chill-out, pop rock, hip-hop, dj-tools, reggae dub, funk r&b) yukarıdaki listede EDM sayılmaz.
- FMAK'tan 25 rastgele parçanın ID3 türü (boru hattı denemesi; ton puanına bakılmadı): çoğunda tür var, FMA kökünden
  farklı olabiliyor (ör. Electronic kökünde "Lounge", "Country").
- Ses özellikleri tek bir GS ve tek bir GSMTG parçasında denendi (DP'nin faz sıçraması bu denemede görüldü; ızgara bu
  yüzden 20 sn'lik bölümlerde ve oturtulmuş vuruşla uydurulur). Eşik seçmeye yetecek veri görülmedi.
