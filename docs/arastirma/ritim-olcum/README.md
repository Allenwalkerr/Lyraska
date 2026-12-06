# Ritim analizinin standart setlerde ölçümü

Genel taramanın ([`../genel-tarama/SENTEZ.md`](../genel-tarama/SENTEZ.md)) iki taramasının da birinci sıraya koyduğu açık:
Lyraska'nın vuruş, ölçü başı ve tempo analizi bugüne kadar alanın ortak test setlerinde ölçülmemişti. Bu klasör o
ölçümün sonuçlarını tutar. Ses dosyaları depoya girmez (yalnızca ölçümü yapan makinede, geçici klasörde durur);
burada yalnızca araç, parça adları ve sayılar var.

## Araç

`src-tauri/examples/ritim_olcum.rs`:

```
cargo run --release --example ritim_olcum -- <ses klasörü> <işaret klasörü> <sonuç klasörü>
```

İşaretler satır başına "zaman vuruş_no" biçiminde `.beats` dosyalarıdır (`1` ölçü başı). Ölçütler:

- **Vuruş F-ölçüsü:** ±70 ms pencere, en büyük eşleştirme (mir_eval `beat.f_measure` ile aynı; `evaluate.rs`).
  Ayrıca ilk 5 sn'si atılmış hâli (mir_eval `trim_beats`, MIREX kuralı).
- **Ölçü başı F-ölçüsü:** ±70 ms.
- **Tempo:** ACC1 (±%4) ve ACC2 (±%4; ×2, ×½, ×3, ×⅓ oktav hataları dahil). Gerçek tempo işaretli vuruş
  aralıklarının ortancası.

## Ballroom (6 Kasım 2026)

- **Set:** Gouyon ve ark. 2006, 698 parça, 30 sn, sekiz dans türü. Sesler MTG-UPF'den
  (`mtg.upf.edu/ismir2004/contest/tempoContest/data1.tar.gz`). Vuruş ve ölçü başı işaretleri Krebs ve ark. 2013
  (GitHub `CPJKU/BallroomAnnotations`; depoda lisans dosyası yok, yalnızca yerel ölçüm).
- **Lyraska'nın analizi hiçbir veriyle eğitilmedi:** bu set onun için tümüyle görülmemiş.
- **Hız:** parça başına ortalama 0,18 sn (bulut makinesi, 4 çekirdek).
- **Ham sonuçlar:** [`ballroom-2026-11-06.jsonl`](ballroom-2026-11-06.jsonl) (parça başına).

| Tür                 | Parça   | Vuruş F   | Vuruş F (5 sn kırpık) | Ölçü başı F | ACC1      | ACC2      |
| ------------------- | ------- | --------- | --------------------- | ----------- | --------- | --------- |
| ChaChaCha           | 111     | 0,908     | 0,915                 | 0,422       | 0,982     | 0,982     |
| Jive                | 60      | 0,797     | 0,814                 | 0,443       | 0,583     | 1,000     |
| Quickstep           | 82      | 0,624     | 0,629                 | 0,258       | 0,110     | 0,951     |
| Rumba-American      | 7       | 0,895     | 0,898                 | 0,857       | 1,000     | 1,000     |
| Rumba-International | 51      | 0,830     | 0,828                 | 0,729       | 0,843     | 1,000     |
| Rumba-Misc          | 40      | 0,743     | 0,751                 | 0,610       | 0,718     | 1,000     |
| Samba               | 86      | 0,792     | 0,795                 | 0,551       | 0,837     | 0,965     |
| Tango               | 86      | 0,902     | 0,916                 | 0,460       | 0,977     | 0,977     |
| VienneseWaltz       | 65      | 0,704     | 0,703                 | 0,698       | 0,475     | 0,836     |
| Waltz               | 110     | 0,678     | 0,684                 | 0,587       | 0,585     | 1,000     |
| **Hepsi**           | **698** | **0,780** | **0,786**             | **0,514**   | **0,696** | **0,969** |

### Okuma

- **Tipik parçada vuruş çok iyi:** ortanca vuruş F 0,941. Ortalamayı düşüren tempo oktavı hataları.
- **Tempo oranı** (bulunan / gerçek), 698 parça:
  - doğru 471;
  - yarı 115, iki kat 68;
  - 2/3 ya da 3/2: 10;
  - üçte bir ya da üç kat: 2;
  - diğer 11;
  - tempo bulunamadı 21.

  Yani hataların büyük çoğunluğu oktav seçiminde (ACC2 0,969). En kötüsü Quickstep: ~200 BPM yarıya iniyor.

- **Ölçü başı en zayıf yer:** ortalama 0,514, ortanca 0,621. Üç zamanlı danslarda (Vals, Viyana valsi) ölçü 3
  bulunsa da tempo yarıya ya da iki katına kaçınca ölçü başı da kayıyor.
- **Yol haritası hedefi** "beat F ≥ 0,80" bu sette az farkla tutmuyor (0,780).

### Karşılaştırma (dikkatle)

Bu sette **eğitilmiş** yapay sinir ağı takipçilerinin yayımlanmış sonuçları (sekiz katlı çapraz doğrulama) vuruşta
0,938, ölçü başında 0,863. Kaynak: Böck, Krebs, Widmer 2016, ISMIR, "Joint beat and downbeat tracking with recurrent
neural networks", Tablo 3 (13 kopyası çıkarılmış Ballroom, 685 parça; birincil kaynaktan okundu, iki denetim:
[`iddia-denetimi/LISTE.md`](../iddia-denetimi/LISTE.md) 3). Beat This bu seti eğitimde kullandığı
için burada adil karşılaştırılamaz; onun için GTZAN (Beat This'in görmediği test seti) ölçülecek.

## GTZAN: Lyraska ve Beat This yan yana (6 Kasım 2026)

- **Set:** Tzanetakis ve Cook 2002, 1000 parça, 30 sn, on tür. Sesler Hugging Face `marsyas/gtzan`; vuruş ve ölçü başı
  işaretleri GitHub `TempoBeatDownbeat/gtzan_tempo_beat` (Marchand ve Peeters). Yalnızca yerel ölçüm.
  `jazz_00054` bilinen bozuk dosya (açılamıyor), 998 parça ölçüldü (bir parça işaretsiz).
- **Beat This GTZAN'ı eğitimde kullanmadı** (makalenin test seti); karşılaştırma adil. Beat This `minimal` son
  işlemle (DBN yok), pip `beat-this` 1.1.0, CPU. Ölçütler `ritim_olcum.rs` ile aynı (mir_eval); betik
  [`beatthis_olc.py`](beatthis_olc.py), tablo [`gtzan_tablo.py`](gtzan_tablo.py).
- **Ham sonuçlar:** [`gtzan-lyraska-2026-11-06.jsonl`](gtzan-lyraska-2026-11-06.jsonl),
  [`gtzan-beatthis-small0-2026-11-06.jsonl`](gtzan-beatthis-small0-2026-11-06.jsonl),
  [`gtzan-beatthis-final0-2026-11-06.jsonl`](gtzan-beatthis-final0-2026-11-06.jsonl).

| Sistem           | Vuruş F   | 5 sn kırpık | Ortanca F | Ölçü başı F | ACC1  | ACC2  | Parça başına sn |
| ---------------- | --------- | ----------- | --------- | ----------- | ----- | ----- | --------------- |
| Lyraska          | 0,748     | 0,758       | 0,936     | 0,445       | 0,670 | 0,865 | 0,12            |
| Beat This small0 | 0,883     | 0,885       | 0,991     | 0,767       | 0,811 | 0,935 | 2,90            |
| Beat This final0 | **0,888** | **0,891**   | 0,991     | **0,783**   | 0,821 | 0,941 | 4,51            |

ACC'de tempo bulunamayan parça yanlış sayılır. Süreler yüklü bulut makinesinde (4 çekirdek, başka ölçümlerle
paylaşılan), karşılaştırma içindir.

| Tür       | Lyraska F | small0 F | final0 F | Lyraska ölçü başı | small0 ölçü başı | final0 ölçü başı |
| --------- | --------- | -------- | -------- | ----------------- | ---------------- | ---------------- |
| blues     | 0,739     | 0,811    | 0,830    | 0,313             | 0,627            | 0,640            |
| classical | 0,415     | 0,642    | 0,652    | 0,226             | 0,462            | 0,508            |
| country   | 0,814     | 0,916    | 0,940    | 0,599             | 0,895            | 0,905            |
| disco     | 0,934     | 0,968    | 0,964    | 0,406             | 0,935            | 0,934            |
| hiphop    | 0,811     | 0,972    | 0,972    | 0,591             | 0,875            | 0,896            |
| jazz      | 0,565     | 0,856    | 0,866    | 0,243             | 0,698            | 0,741            |
| metal     | 0,754     | 0,888    | 0,875    | 0,427             | 0,780            | 0,766            |
| pop       | 0,825     | 0,945    | 0,952    | 0,631             | 0,912            | 0,938            |
| reggae    | 0,873     | 0,905    | 0,905    | 0,490             | 0,670            | 0,681            |
| rock      | 0,753     | 0,923    | 0,921    | 0,507             | 0,806            | 0,814            |

Tempo oranı (bulunan / gerçek, ±%4):

| Sistem           | doğru | yarı | iki kat | 3/2 | 2/3 | üç kat | üçte bir | diğer | yok |
| ---------------- | ----- | ---- | ------- | --- | --- | ------ | -------- | ----- | --- |
| Lyraska          | 669   | 88   | 98      | 5   | 11  | 8      | 0        | 55    | 64  |
| Beat This small0 | 809   | 58   | 52      | 5   | 2   | 13     | 1        | 58    | 0   |
| Beat This final0 | 819   | 54   | 55      | 3   | 4   | 11     | 0        | 52    | 0   |

### Okuma

- **Beat This her türde önde; en büyük fark ölçü başında** (0,445 → 0,78). Görsellerin ölçü başına bağlı her şeyi
  (bölüm dalgası, drop hizası) bundan yararlanır.
- **Lyraska'nın kaybı çoğunlukla tempo seçiminde:** tempo ikisinde de doğruyken vuruş F Lyraska 0,918, Beat This
  0,970. Lyraska'nın oktav hataları dengeli (88 yarı, 98 iki kat): hızlı şarkıda yarıya, yavaşta iki katına kayıyor;
  tek yönlü bir kaydırma çözmez.
- **"Yok" 64 parça Lyraska'da bilinçli:** ritim belirsizse (`MIN_RHYTHM_STRENGTH`) ızgara verilmez, görseller rastgele
  atmasın diye; bunun 37'si klasik. Ölçüde 0 sayılır.
- **small0 ≈ final0:** küçük model (8 MB) büyükten yalnızca vuruşta 0,005, ölçü başında 0,016 geride ve ~1,6 kat hızlı.
  Ritim paketi için önerilen başlangıç small0 (tract ile çalıştığı doğrulandı: ONNX çıktısı onnxruntime'la en çok
  5·10⁻⁶ farklı).
- Makaledeki GTZAN sayılarıyla karşılaştırma birincil kaynaktan yapılacak.

## Ritim modeli Lyraska'da: analize bağlı karne (7 Kasım 2026)

Beat This small0 artık Lyraska'nın içinde (`analysis/rhythm_net.rs`, tract) ve kurulum dosyasıyla geliyor. Ölçülen,
programın kendisi: `ritim_olcum` modelle tam analizi çalıştırır (`LYRASKA_RITIM_MODELI`; vuruşlar ve tempo modelden,
ölçü modelin ölçü başlarıyla en çok uyuşan düzenli ölçü, aksak ölçü yalnızca modelin vuruşunu yarıya indirmiyorsa).

- **Rust + tract = Python:** modelin kendisi (`ritim_olcum`'un ilk sürümü, analizden önce) GTZAN'ın 998 parçasının
  hepsinde Python'daki Beat This small0 ile vuruş ve ölçü başı F'si birebir aynı verdi.
- **Ham sonuçlar:** [`gtzan-lyraska-modelli-2026-11-07.jsonl`](gtzan-lyraska-modelli-2026-11-07.jsonl),
  [`ballroom-lyraska-modelli-2026-11-07.jsonl`](ballroom-lyraska-modelli-2026-11-07.jsonl). `olcu_basi_f_model`:
  modelin kendi ölçü başları (düzenli ölçüye oturtulmadan).

### GTZAN (Beat This'in görmediği set)

| Sistem                        | Vuruş F   | 5 sn kırpık | Ölçü başı F | ACC1      | ACC2      | Parça başına sn |
| ----------------------------- | --------- | ----------- | ----------- | --------- | --------- | --------------- |
| Lyraska eski (6 Kasım)        | 0,748     | 0,758       | 0,445       | 0,670     | 0,865     | 0,12            |
| Beat This small0 (Python)     | 0,883     | 0,885       | 0,767       | 0,811     | 0,935     | 2,90            |
| **Lyraska modelli (7 Kasım)** | **0,883** | **0,885**   | **0,755**   | **0,826** | **0,944** | 3,35            |

| Tür       | Eski F | Modelli F | Eski ölçü başı | Modelli ölçü başı |
| --------- | ------ | --------- | -------------- | ----------------- |
| blues     | 0,739  | 0,816     | 0,313          | 0,630             |
| classical | 0,415  | 0,644     | 0,226          | 0,419             |
| country   | 0,814  | 0,916     | 0,599          | 0,874             |
| disco     | 0,934  | 0,968     | 0,406          | 0,936             |
| hiphop    | 0,811  | 0,972     | 0,591          | 0,864             |
| jazz      | 0,565  | 0,853     | 0,243          | 0,687             |
| metal     | 0,754  | 0,888     | 0,427          | 0,756             |
| pop       | 0,825  | 0,945     | 0,631          | 0,908             |
| reggae    | 0,873  | 0,905     | 0,490          | 0,661             |
| rock      | 0,753  | 0,923     | 0,507          | 0,808             |

- Tempo oranı (bulunan / gerçek): doğru 824 (eski 669), yarı 58 (88), iki kat 48 (98), yok 1 (64).
- **Ölçü başı 0,767 → 0,755:** program şarkı haritasında düzenli ölçü kullanır (vuruşun ölçüdeki yeri tek bir
  başlangıçtan sayılır); modelin ölçü başları şarkı ortasında kayınca düzenli ölçü birini kaçırır. 2/4 seçilen
  215 parça bunun izi (dörtlükte iki başlangıcı da yakalar). Modelin kendi ölçü başları saklanıyor; şarkı haritasının
  parça parça ölçüye geçmesi ayrı iş.
- **Aksak ölçü:** model varken de aranır (model düzenli ölçülerle eğitildi). İlk denemede GTZAN'da (aksak şarkı
  yok) 28 şarkıda yanlış aksak bulundu: grup başları modelin vuruşunun 0,40–0,54 katı hızındaydı (iki vuruş bir
  "grup"); sentetik 9/8, 7/8, 5/8 davullarda oran 0,80–0,88. Aksak artık yalnızca oran ≥ 0,6 ise kabul ediliyor;
  28'in 27'si elendi (vuruş F 0,874 → 0,883, ölçü başı 0,744 → 0,755). Gerçek Türk aksak şarkıları bu sette yok:
  sahibinin kütüphanesinde denenecek.
- Hız: parça başına 3,35 sn (bulut, 4 çekirdek, model 2 iş parçacığı; çözme ve kareler dahil). 4 dakikalık şarkıda
  ~15 sn; arka planda tek çekirdekle çalışır.

### Ballroom (Beat This bu seti eğitimde gördü: adil karşılaştırma değil)

| Tür                 | Parça   | Vuruş F (eski → modelli) | Ölçü başı F       | ACC1              | ACC2              |
| ------------------- | ------- | ------------------------ | ----------------- | ----------------- | ----------------- |
| ChaChaCha           | 111     | 0,908 → 0,977            | 0,422 → 0,982     | 0,982 → 1,000     | 0,982 → 1,000     |
| Jive                | 60      | 0,797 → 0,985            | 0,443 → 0,989     | 0,583 → 1,000     | 1,000 → 1,000     |
| Quickstep           | 82      | 0,624 → 0,986            | 0,258 → 0,988     | 0,110 → 1,000     | 0,951 → 1,000     |
| Rumba-American      | 7       | 0,895 → 0,970            | 0,857 → 0,959     | 1,000 → 1,000     | 1,000 → 1,000     |
| Rumba-International | 51      | 0,830 → 0,980            | 0,729 → 0,976     | 0,843 → 1,000     | 1,000 → 1,000     |
| Rumba-Misc          | 40      | 0,743 → 0,955            | 0,610 → 0,961     | 0,700 → 1,000     | 0,975 → 1,000     |
| Samba               | 86      | 0,792 → 0,977            | 0,551 → 0,975     | 0,837 → 1,000     | 0,965 → 1,000     |
| Tango               | 86      | 0,902 → 0,991            | 0,460 → 0,986     | 0,977 → 1,000     | 0,977 → 1,000     |
| VienneseWaltz       | 65      | 0,704 → 0,988            | 0,698 → 0,986     | 0,446 → 1,000     | 0,785 → 1,000     |
| Waltz               | 110     | 0,678 → 0,951            | 0,587 → 0,946     | 0,500 → 0,991     | 0,855 → 0,991     |
| **Hepsi**           | **698** | **0,780 → 0,976**        | **0,514 → 0,976** | **0,675 → 0,999** | **0,940 → 0,999** |

ACC'de tempo bulunamayan parça yanlış sayılır (bu yüzden eski ACC1 yukarıdaki ilk tablodan biraz düşük).

## Vuruş zaman hatası ve ızgara güveni (M1, M1b; akıllı geçiş P3a)

`ritim_olcum` (aynı komut, `LYRASKA_RITIM_MODELI` ile modelli) artık her şarkı için şunları da yazar (`sonuclar.jsonl`) ve
`rapor.md`'ye ikinci bir tablo ekler (tür başına ve HEPSİ):

- **Vuruş zaman hatası (M1):** eşleşen vuruşlarda (±70 ms, F-ölçüsüyle aynı eşleştirme) `tahmin − gerçek`, ms:
  `vurus_ms_ortanca` (ortanca |hata|), `vurus_ms_p95` (%95 |hata|), `vurus_ms_isaretli_ortanca` ve
  `vurus_ms_isaretli_ortalama`. İşaretli değerler modelin **sistematik kaymasını** gösterir (sıfırdan belirgin farklıysa
  model hep geç/erken işaretliyor; P3a'dan sonra ızgaraya sabit bir telafi eklenir). Tablo sütunları şarkı
  ortancalarının ortancasıdır.
- **Izgara güveni (M1b):** `izgara_artik_ortanca_ms`, `izgara_artik_p95_ms` (uydurma artığı, `analysis::grid_fit`),
  `izgara_bpm_tam` (yuvarlanmamış tempo) ve `dj_hazir` bayrağı. Rapordaki iki AUC'de olumlu sınıf **vuruş F ≥ 0,9**
  şarkılardır: "AUC bayrak" ikili bayrağın (0/1), "AUC −artık %95" sürekli puanın (artığı küçük olan daha güvenilir).
  Kabul (yol haritası M1b): AUC ≥ 0,8; < 0,7 ise güven modelin kendi aktivasyon tepesinden alınır (P3a öldürme koşulu).
  Izgarası kurulamayan şarkı en kötü puanı alır. **M1b (AUC ≥ 0,8) GTZAN ölçümüyle doğrulanacak; P3a PR'ı
  doğrulamaz** (birim testindeki sentetik AUC totolojiktir, yalnızca yönü sınar). Bayrak ayrıca en az 32 vuruş,
  girişin ≥ %80'i uydurmada ve %99 artık ≤ 40 ms ister (vuruşların %1'inden azı kayıksa bilinçli görmez).

Çalıştırma (bulutta; sesler ve işaretler depoya girmez), GTZAN için örnek:

```
LYRASKA_RITIM_MODELI=<model.onnx> cargo run --release --example ritim_olcum -- <gtzan sesleri> <gtzan işaretleri> <sonuç klasörü>
```

Ballroom için aynı komut. 11 Kasım 2026: kod yazıldı ve sentetik olarak sınandı. **12 Kasım 2026: GTZAN'da ölçüldü**
(aşağıda); Ballroom ölçülmedi (kabul ölçütü GTZAN'da; ritim modeli Ballroom'u eğitimde gördü).

### GTZAN'da M1 ve M1b (12 Kasım 2026)

**Önceden yazılan tanımlar** (ölçümden önce, [`izgara_guven.py`](izgara_guven.py) başında):

- **İyi ızgara (birincil, yol haritası M1b):** vuruş F ≥ 0,9 (±70 ms). **İkincil:** uydurulmuş ızgaranın kendi
  vuruşlarının (bölümlerden `anchor + k·60/bpm`) F'si ≥ 0,9; DJ'in kullandığı şey ızgaranın kendisi.
- Izgarası kurulamayan şarkı: bayrak 0, artık +∞. AUC: Mann–Whitney (eşitlikte yarım). %95 GA: 2000 bootstrap,
  tohum 20261112, yüzdelik aralığı.
- **Karar kuralı:** bayrağın AUC'si ≥ 0,8 kabul; 0,7–0,8 sınırda; < 0,7 öldürme yolu (yol haritası §3.3: güven
  modelin aktivasyon tepesinden). Kod değişmez; karar ana oturumda.

**Yeniden üretme:** depo `927daa0` (`ritim_olcum`'a ızgara ve bayrak bileşenleri eklendi; ürün kodu aynı), ritim
modeli `scripts/ritim-modeli.sh` (ONNX SHA-256 `5e63d01b…`), sesler HF `marsyas/gtzan` `data/genres.tar.gz` (SHA-256
`b28cc067…`, `tür.NNNNN.wav` → `gtzan_tür_NNNNN.wav` adlandırıldı), işaretler `TempoBeatDownbeat/gtzan_tempo_beat`
`fd9cafde`. Modelli koşu iki süreçte (türler ikiye bölündü; model 2 iş parçacığı), sonuçlar birleştirildi. Tablolar:
`python3 -I izgara_guven.py <jsonl>`. 998 parça (`jazz_00054` açılmıyor; bir parça işaretsiz).
**Ham sonuçlar:** [`gtzan-izgara-modelli-2026-11-12.jsonl`](gtzan-izgara-modelli-2026-11-12.jsonl),
[`gtzan-izgara-modelsiz-2026-11-12.jsonl`](gtzan-izgara-modelsiz-2026-11-12.jsonl). Bayrağın bileşenlerinin
kopyası (eşik karşılaştırması için) kodun bayrağıyla modellide 995/998, modelsizde 998/998 uyuşuyor.

#### M1: vuruş zaman hatası (eşleşen vuruşlar, şarkı başına değerin dağılımı, ms)

| Ölçüt                       | Modelli: ortanca [%95 GA] | Ç1–Ç3      | Modelsiz: ortanca [%95 GA] | Ç1–Ç3      |
| --------------------------- | ------------------------- | ---------- | -------------------------- | ---------- |
| Vuruşlar: ortanca \|hata\|  | **11,0** [10,0–11,0]      | 8,0–16,0   | 9,6 [9,2–10,0]             | 6,7–14,4   |
| Vuruşlar: %95 \|hata\|      | 29,0 [28,0–30,0]          | 21,0–44,0  | 28,1 [26,9–29,8]           | 18,8–41,6  |
| Vuruşlar: işaretli ortalama | **−4,6** [−5,1 – −4,0]    | −9,8 – 1,0 | −3,0 [−3,4 – −2,5]         | −7,4 – 1,8 |
| Izgara: ortanca \|hata\|    | 12,0 [11,4–12,6]          | 7,3–19,8   | 11,5 [10,7–12,6]           | 6,7–21,5   |
| Izgara: %95 \|hata\|        | 30,2 [27,3–33,2]          | 16,0–53,3  | 29,9 [27,1–33,2]           | 15,9–56,2  |
| Uydurma artığı ortanca      | 10,0 [9,2–10,7]           | 6,0–17,3   | 11,0 [10,3–12,0]           | 5,8–22,2   |
| Uydurma artığı %95          | 28,6 [26,1–33,4]          | 16,1–73,5  | 44,8 [39,3–48,4]           | 19,6–99,7  |

n: modelli 996 (vuruş), 927 (ızgara); modelsiz 922 ve 861 (ızgarası/isabeti olmayan şarkı dışarıda). Vuruş F ≥ 0,9
olan 727 şarkıda (modelli) vuruş ortancası 10,0 ms, ızgara 10,6 ms.

- **Ortanca hata ~10–11 ms**, kare adımının tek başına getirdiğinden (5 ms) iki kat: farkın bir kısmı işaretlerin
  kendi oynaklığı (GTZAN işaretleri elle). Taban çizgisi bu.
- **Sistematik kayma:** model işaretlerden ortalama **4,6 ms erken** (GA sıfırı içermiyor; türe göre −0,8 ile
  −13,8 ms, en büyük klasik). İşaretlerin kendi kayması bilinmediği için ızgaraya sabit telafi önerilmez; iki şarkı
  aynı modelle hizalanacağı için ortak kayma geçişte birbirini götürür.
- **60 sn kayma** GTZAN'da ölçülemez (30 sn parçalar); sentetik sonuç (≤ 0,55 ms) geçerli kalır.

#### M1b: "DJ'e hazır" bayrağı

| Puan (birincil tanım)                  | Modelli AUC [%95 GA]    | Modelsiz AUC [%95 GA] |
| -------------------------------------- | ----------------------- | --------------------- |
| **Bayrak (0/1, kodun eşikleri)**       | **0,654** [0,630–0,679] | 0,578 [0,561–0,596]   |
| −artık %95 (sürekli)                   | **0,806** [0,775–0,836] | 0,836 [0,809–0,860]   |
| −artık ortanca (sürekli)               | 0,807 [0,774–0,839]     | 0,837 [0,812–0,862]   |
| Bayrak, ikincil tanım (ızgara F ≥ 0,9) | 0,699 [0,676–0,721]     | 0,587 [0,569–0,605]   |
| −artık %95, ikincil tanım              | 0,898 [0,877–0,918]     | 0,871 [0,849–0,892]   |

Olumlu: modelli 727/998, modelsiz 540/998 (ikincilde 621 ve 496).

**Kodun eşiklerinin işletme noktası** (modelli, birincil): hazır 305/998, **TPR 0,389, FPR 0,081, kesinlik 0,928**.
Modelsiz: hazır 110, TPR 0,181, FPR 0,026, kesinlik 0,891. İkili bayrağın AUC'si tek noktanın dengeli doğruluğudur,
(TPR + 1 − FPR)/2: bayrak az yanlış "hazır" der ama iyi ızgaraların %61'ini kaçırır.

Eşik karşılaştırması (modelli, birincil; koşullar kodla aynı, yalnızca adı geçen değişir):

| Eşik takımı                         | Hazır | TPR   | FPR   | Kesinlik | AUC (tek nokta) |
| ----------------------------------- | ----- | ----- | ----- | -------- | --------------- |
| kod: 8/20/40 ms, 32 vuruş, ölçü 0,5 | 308   | 0,392 | 0,085 | 0,925    | 0,654           |
| ölçü güveni koşulu yok              | 310   | 0,392 | 0,092 | 0,919    | 0,650           |
| %99 koşulu yok                      | 309   | 0,393 | 0,085 | 0,926    | 0,654           |
| sıkı: 6/15/30                       | 175   | 0,232 | 0,022 | 0,966    | 0,605           |
| gevşek: 10/25/50                    | 395   | 0,501 | 0,114 | 0,922    | 0,693           |
| gevşek: 12/30/60                    | 455   | 0,571 | 0,148 | 0,912    | 0,712           |
| yalnızca tek bölüm + kapsam         | 879   | 0,975 | 0,627 | 0,807    | 0,674           |

(Kopyanın sayımı kodunkinden 3 fazla: 308 / 305.) Yalnızca −artık %95 eşiği (başka koşul yok), modelli: ≤ 15 ms
TPR 0,248 / FPR 0,026; ≤ 20 ms 0,406 / 0,092; ≤ 25 ms 0,517 / 0,133; ≤ 30 ms 0,593 / 0,177; ≤ 40 ms 0,657 / 0,236.

Tür kırılımı (modelli, birincil; her türde ~100 parça, tür içi GA geniş):

| Tür       | Olumlu | Hazır | TPR   | FPR   | AUC bayrak | AUC −artık %95 | Ortanca \|hata\| ms | İşaretli ort. ms |
| --------- | ------ | ----- | ----- | ----- | ---------- | -------------- | ------------------- | ---------------- |
| blues     | 62     | 5     | 0,081 | 0,000 | 0,540      | 0,732          | 14,2                | −2,7             |
| classical | 20     | 0     | 0,000 | 0,000 | 0,500      | 0,724          | 23,0                | −13,8            |
| country   | 79     | 31    | 0,342 | 0,190 | 0,576      | 0,624          | 9,0                 | −0,8             |
| disco     | 94     | 45    | 0,457 | 0,333 | 0,562      | 0,613          | 8,0                 | −4,0             |
| hiphop    | 93     | 78    | 0,828 | 0,143 | 0,843      | 0,957          | 9,0                 | −6,1             |
| jazz      | 65     | 0     | 0,000 | 0,000 | 0,500      | 0,835          | 14,0                | −7,0             |
| metal     | 71     | 11    | 0,127 | 0,069 | 0,529      | 0,616          | 10,2                | −1,1             |
| pop       | 89     | 82    | 0,876 | 0,364 | 0,756      | 0,863          | 7,0                 | −3,6             |
| reggae    | 73     | 34    | 0,370 | 0,269 | 0,550      | 0,596          | 10,0                | −0,9             |
| rock      | 81     | 19    | 0,210 | 0,105 | 0,552      | 0,765          | 10,5                | −4,8             |

Tür içi FPR küçük olumsuz sayılarından (disco 6, pop 11 olumsuz) gelir; dikkatle okunmalı.

#### Okuma ve karar

- **Önceden yazılan kurala göre: bayrak AUC 0,654 < 0,7 → öldürme yolu.** GA'nın üst ucu da 0,7'nin altında.
- **Ama artığın kendisi ayırıyor:** sürekli −artık %95 AUC 0,806 (GA alt ucu 0,775: sınırda), ikincil tanımda 0,898.
  Yani "artık tabanlı güven" ayırt edemiyor değil; ikili bayrağın **eşikleri çok sıkı**: kare adımından türetilen
  8 ms ortanca eşiği, gerçek veride iyi şarkıların (vuruş F ≥ 0,9) artık ortancasının ortancasına (modelli 8,4 ms)
  denk: iyi şarkıların %54'ü bu koşula takılıyor. Bayrağı kapatan
  koşul neredeyse her zaman artık; ölçü güveni ve %99 koşulu sonucu değiştirmiyor; kapsam GTZAN'ın 30 sn'sinde de
  sorun değil.
- Plandaki öldürme yolu (aktivasyon tepesi) **ölçülmedi**: model çıkışının tepe değeri saklanmıyor; denemek `net_beats`
  sürümünü artırıp kütüphanede modeli yeniden çalıştırmayı gerektirir.
- **Öneri (ürün eşiği değişmedi; karar ana oturumda):** (a) önce ucuz yol: güveni sürekli artıktan (%95) vermek ve
  "hazır" eşiğini istenen yanlış hazır oranına göre seçmek; örn. 10/25/50 (TPR 0,50, FPR 0,11, kesinlik 0,92) ya da
  12/30/60 (0,57 / 0,15 / 0,91). Yalnızca ritim sürümü artar, model yeniden çalışmaz. (b) Bu da hedefi karşılamazsa
  plandaki aktivasyon tepesi. DJ için pahalı hata yanlış "hazır" (kesinlik); bugünkü eşik onu 0,93'te tutuyor.
- **Modelsiz yol** bayrakta daha kötü (0,578; yalnızca 110 hazır), sürekli artıkta biraz daha iyi (0,836): modelsizde
  iyi şarkı az, kalanlar kolay şarkılar.
- Sınırlar: GTZAN 30 sn parçalar (60 sn kayma ve uzun şarkıdaki değişken tempo görülmez); işaretlerin kendi hatası
  ölçüye karışır; "iyi"nin tanımı vuruş F'si (oktav hatası olan ama düzgün ızgara olumsuz sayılır).

### M1b ikinci adım: eşik seçimi çapraz doğrulamayla (12 Kasım 2026)

#### Yöntem (ölçümden önce yazıldı; betik [`izgara_esik_secimi.py`](izgara_esik_secimi.py))

- **Veri:** yukarıdaki modelli koşunun 998 şarkısı (`gtzan-izgara-modelli-2026-11-12.jsonl`; ürün modelle geliyor).
  Bayrağın bütün girdileri (artık ortanca, %95, %99, kapsam, vuruş sayısı, ölçü güveni, bölüm sayısı, değişken tempo,
  aksak) satırda var; bayrak bunlardan saf bir işlev (kodun eşikleriyle kopya 997/998 uyuşuyor). Yeni ses koşusu
  yok. Modelsiz koşu yalnızca seçilen kuralın ikincil raporu (seçimde kullanılmaz).
- **Olumlu:** vuruş F ≥ 0,9 (birincil tanım, değişmedi).
- **Amaç:** kesinlik ≥ 0,92'yi koruyup TPR'yi en çoğa çıkarmak. Gerekçe: yanlış "hazır" = vuruşa hizalanmış ama
  kayan geçiş, duyulur hata; kaçırılan "hazır" yalnızca güvenli (hizasız) geçişe düşer.
- **Sabit koşullar (iki ailede de, ayarlanmaz):** ızgara var, sabit tempo, aksak değil, tek bölüm, kapsam ≥ 32 vuruş
  ve girişin ≥ %80'i. GTZAN'ın 30 sn'si kapsam eşiğini sınayamaz (her parça ~60 vuruş), bu yüzden ayarlanmaz.
- **Aile (i), eşik ızgarası:** ortanca ∈ {8, 9, 10, 11, 12, 14, yok}, %95 ∈ {20, 25, 30, 35, 40, yok},
  %99 ∈ {40, 50, 60, 80, yok} ms, ölçü güveni ∈ {0,5, yok}: 420 kural. Parametre sayısı k = "yok" olmayan eşik sayısı
  (bugünkü kural k = 4).
- **Aile (ii), tek puan tek eşik (k = 1):** yalnızca artık %95 ≤ t (t = 10…60 ms, 1 ms adım) ya da yalnızca artık
  ortanca ≤ t (t = 5…20 ms, 0,5 ms adım); ölçü güveni koşulu yok.
- **Eğitim kısmında seçim:** eğitim kesinliği ≥ 0,92 ve en az 20 "hazır" olan kurallar arasında en yüksek eğitim
  TPR'si; TPR'si en iyiden en çok 0,01 düşük olanlar "eşit" sayılır, onlardan en az k'lı, sonra en yüksek kesinlikli,
  sonra en az "hazır" diyen seçilir.
- **Dış örnek:** tür × olumlu/olumsuz tabakalı 5 katlı çapraz doğrulama (tohum 20261112). Her katta kural eğitim
  kısmında (4/5) seçilir, test kısmında (1/5) uygulanır; her şarkı bir kez test edilir. Rapor: birleştirilmiş dış-örnek
  TPR, FPR, kesinlik ve 2000 bootstrap %95 GA (şarkılar yeniden örneklenir, tohum 20261112); kat kat sayılar; kat
  atamasının oynaklığı için 20 farklı tohumla tekrar (ortalama ve en küçük–en büyük).
- **Aile seçimi (karmaşıklık cezası):** önce iki aile ayrı ayrı çapraz doğrulanır. İkisi de dış-örnek kesinlik
  ≥ 0,92 verirse ve (i)'nin dış-örnek TPR'si (ii)'ninkini 0,02'den fazla geçmiyorsa (ii) seçilir; (ii) kesinliği
  tutturamıyorsa (i). Seçilen ailenin son eşikleri bütün 998 şarkıda aynı seçim kuralıyla belirlenir.
- **Tutma denetimi:** `rock` (81 olumlu, 19 olumsuz; hiphop/pop dışı, kütüphanelerde yaygın) tümüyle dışarıda;
  kural öteki 9 türde seçilir, rock'ta ölçülür. İkincil: her tür için aynısı (türü dışarıda bırak).
- **Sürekli güven:** seçilen kuralın puanı (sabit koşullar geçmezse en kötü, geçerse −seçilen artık) bütün setin
  AUC'si ve bootstrap GA'sı (puanın biçimi ayarlanmaz, eşik içermez).
- **Kabul (önceden):** dış-örnek kesinlik ≥ 0,92 **ve** dış-örnek TPR'nin GA alt ucu > 0,389 (bugünkü işletme
  noktası). Sürekli güvenin AUC'si ≥ 0,8 ise M1b **kabul**, 0,7–0,8 **sınırda**, < 0,7 plandaki (b) yolu (modelin
  aktivasyon tepesi; yalnızca raporlanır, yapılmaz). Kabul ya da sınırda ise kural ürüne girer, yalnızca ritim
  sürümü artar.

#### Sonuç (12 Kasım 2026)

Çıktı: `python3 -I izgara_esik_secimi.py gtzan-izgara-modelli-2026-11-12.jsonl gtzan-izgara-modelsiz-2026-11-12.jsonl`
(2 sn, deterministik). Bugünkü kural bu veriden seçilmediği için sayıları zaten dış örnek.

| Kural                                 | Hazır | TPR [%95 GA]            | FPR [%95 GA]        | Kesinlik [%95 GA]       |
| ------------------------------------- | ----- | ----------------------- | ------------------- | ----------------------- |
| Bugünkü (8/20/40 ms, ölçü 0,5)        | 306   | 0,391 [0,357–0,428]     | 0,081 [0,050–0,116] | **0,928** [0,897–0,955] |
| Aile (i), 5 kat dış örnek             | 449   | **0,560** [0,524–0,596] | 0,155 [0,115–0,200] | **0,906** [0,878–0,932] |
| Aile (ii), 5 kat dış örnek            | 406   | 0,510 [0,474–0,548]     | 0,129 [0,090–0,172] | 0,914 [0,885–0,940]     |
| 20 kat tohumu, (i): ortalama (aralık) |       | 0,526 (0,431–0,582)     |                     | 0,912 (0,894–0,922)     |
| 20 kat tohumu, (ii)                   |       | 0,488 (0,465–0,521)     |                     | 0,914 (0,907–0,922)     |

Katlarda seçilen kurallar: (i) beş katın dördünde "ortanca ≤ 10 ms" (bir katta ek olarak %95 ≤ 25), birinde
"%95 ≤ 30"; (ii) dört katta "%95 ≤ 23–24 ms", birinde "ortanca ≤ 10". Test kesinliği katlarda 0,867–0,937.
Bütün sette seçim (i) "ortanca ≤ 10 ms, ölçü güveni ≥ 0,5" (sabit koşullar ayrıca); örnek içi kesinlik 0,922,
dış örnekte 0,906. Bu kuralın sürekli güveninin (sabit koşullar + −artık ortanca) AUC'si **0,830** [0,798–0,859].

**Karar: kabul değil, ürün eşiği değişmedi.** Önceden yazılan kural ölçütünün TPR yarısı tutuyor (GA alt ucu
0,524 > 0,389), kesinlik yarısı tutmuyor: iki ailenin de dış-örnek kesinliği 0,92'nin altında (0,906 ve 0,914; 20
tohumun hiçbirinde 0,922'yi aşmıyor). Sürekli güvenin AUC'si ≥ 0,8 kademesinde, ama karar iki koşulu birden istiyordu.
Neden: eğitimde 0,92 sınırına dayanarak seçilen eşik, görülmemiş şarkıda o sınırın altına iner (seçim iyimserliği);
bugünkü kural sınırdan uzakta durduğu için 0,928'i koruyor. Bugünkü ile aile (i)'nin kesinlik GA'ları üst üste
biniyor: fark anlamlı değil, ama önceden yazılan eşik bir nokta değeriydi.

Tür kırılımı (dış örnek, aile (i); bugünkü kural → yeni; her türde ~100 parça, küçük olumsuz sayıları dikkatle):

| Tür       | Olumlu | Olumsuz | Hazır   | TPR           | FPR           | Kesinlik (yeni) |
| --------- | ------ | ------- | ------- | ------------- | ------------- | --------------- |
| blues     | 62     | 38      | 5 → 12  | 0,081 → 0,194 | 0,000 → 0,000 | 1,000           |
| classical | 20     | 80      | 0 → 0   | 0,000 → 0,000 | 0,000 → 0,000 | -               |
| country   | 79     | 21      | 31 → 48 | 0,342 → 0,506 | 0,190 → 0,381 | 0,833           |
| disco     | 94     | 6       | 46 → 70 | 0,468 → 0,713 | 0,333 → 0,500 | 0,957           |
| hiphop    | 93     | 7       | 78 → 90 | 0,828 → 0,957 | 0,143 → 0,143 | 0,989           |
| jazz      | 65     | 34      | 0 → 14  | 0,000 → 0,200 | 0,000 → 0,029 | 0,929           |
| metal     | 71     | 29      | 11 → 23 | 0,127 → 0,268 | 0,069 → 0,138 | 0,826           |
| pop       | 89     | 11      | 82 → 92 | 0,876 → 0,966 | 0,364 → 0,545 | 0,935           |
| reggae    | 73     | 26      | 34 → 64 | 0,370 → 0,644 | 0,269 → 0,654 | 0,734           |
| rock      | 81     | 19      | 19 → 36 | 0,210 → 0,420 | 0,105 → 0,105 | 0,944           |

Yanlış "hazır"ın çoğu reggae (17), country (8), metal (4) ve pop'tan (6) geliyor: gevşeyen eşik bu türlerde kesinliği
düşürüyor.

**Tutma denetimi:** rock dışarıdayken öteki 9 türde seçilen "ortanca ≤ 10, %99 ≤ 80, ölçü ≥ 0,5" rock'ta hazır 34,
TPR 0,395 (bugünkü 0,210), FPR 0,105, kesinlik 0,941: rock'ta genelliyor. İkincil (her tür sırayla dışarıda):
seçilen kural türden türe değişiyor (ortanca 8–14 ms ya da yalnızca %95 ≤ 20); reggae dışarıdayken kesinlik 0,788, country dışarıdayken 0,817;
**hiphop dışarıdayken öteki dokuz türde kesinliği 0,92'yi tutan, en az 20 "hazır" diyen kural hiç yok** (hiphop
setin en temiz olumlu kaynağı). Yani 0,92 kesinlik tür karışımına bağlı; sahibinin kütüphanesinin karışımı farklı.

**Modelsiz koşu** (seçimde kullanılmadı): bugünkü kural hazır 110, kesinlik 0,891; seçilen kural hazır 306, TPR 0,457,
kesinlik 0,807. Modelsiz yolda gevşetmek açıkça kötü.

**Ne yapılmadı / sırada (karar ana oturumda):** öldürme yolu (b) tetiklenmedi (sürekli AUC ≥ 0,7), yapılmadı. Seçenekler:
(1) bugünkü eşikler kalır (kesinlik 0,93, TPR 0,39); (2) yeni bir ön kayıtla eğitimde paylı hedef (ör. eğitim
kesinliği ≥ 0,94) denenir; ancak aynı 998 şarkıda ikinci bakış olur, bağımsız bir sette (sahibinin kütüphanesi ya da
Ballroom dışı başka bir set) doğrulanmalı; (3) ikili bayrak yerine sürekli güveni (artık ortancası, AUC 0,830)
planlayıcıya ve seçiciye vermek: eşik kararı geçişin türüne göre (hizalı geçiş sıkı, zor çift cezası yumuşak) verilir.

**Devamı (6 Aralık 2026):** seçenek (3)'ün yerine çift düzeyinde ön kayıtlı ölçüm yapıldı:
[`docs/dj/M1C-IKI-ASAMALI-KAPI.md`](../../dj/M1C-IKI-ASAMALI-KAPI.md). Bugünkü eşikler kalır.

## Sırada

1. Sahibinin bilgisayarında: kütüphanenin yeniden analizi (model ilk açılışta arka planda bütün şarkılarda bir kez
   çalışır) ve Türk aksak / maksum şarkılarında ölçünün denetimi.
2. Şarkı haritasında parça parça ölçü (modelin ölçü başlarını düzenli ölçüye oturtmadan); tempo oktavı (`tempo.rs`)
   modelsiz yolda kalır.
