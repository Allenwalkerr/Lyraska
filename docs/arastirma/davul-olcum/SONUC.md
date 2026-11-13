# Davul karnesi: sonuç (13 Kasım 2026)

Ön kayıt: [`ON-KAYIT.md`](ON-KAYIT.md) (commit `19fc310699dd`, ölçümden önce). Bu belge ölçümden sonra yazıldı; yöntem ve
eşikler değişmedi, sapmalar §6'da. Ürün koduna dokunulmadı. Ses, kökler ve ağırlıklar depoya girmedi; ham sonuçlar
[`sonuclar/`](sonuclar/) altında (parça başına sayımlar `sonuc.json`, tablolar `tablo.md`, süreler `sure.jsonl`).

## 1. Kısa cevap

- **Lyraska'nın HPSS yolu (`hpss.rs`) yeterli değil.** MDB tam karışımda kick 0,31, snare 0,51, hi-hat 0,61 (±50 ms
  toplanmış F); üçü de 0,70 eşiğinin altında. Kick'te HPSS'siz düz bant enerjisinden (0,61) bile kötü: kısa ve dar
  bantlı bas davul, 30–150 Hz'te ortanca süzgecin gözünde "ezgisel" kalıyor.
- **Ön kayıtlı kuralın hükmü:** kick için **HTDemucs davul kökü + LarsNet** (B2, 0,90), snare ve hi-hat için **ADTOF**
  (C1, 0,71 ve 0,85). İkisi de yerel paket (ağırlıklar ticari olmayan ya da lisansı belirsiz).
- **Önerim (kuralın dışında, gerekçeli; karar sahibinin):** üç sınıf için de **tek model ADTOF** (C1). Kick'te B2'den
  0,05 geride (0,85), ama ENST'de (bilgi) fark kayboluyor (0,82 ↔ 0,81), 100 kat küçük (5,4 MB ↔ 562 MB + Demucs) ve
  ~25 kat hızlı (gerçek zamanın 0,02 ↔ 0,48 katı).
- Bilgi: **HTDemucs davul kökü + ADTOF** (C2) her sınıfta ve iki sette de en yüksek (MDB 0,92 / 0,77 / 0,86) ama
  birincil karşılaştırma ailesinde değildi; doğrulanması ayrı bir ön kayıt ister.

## 2. Düzenek (özet; ayrıntı ön kayıtta)

- **MDB-Drums** tam karışım (birincil): 23 parça, 1 308,8 sn, kick 1 539, snare 2 654, hi-hat 2 639 işaret. MIREX 2017
  bölmesiyle iki kat; ayarı olan her aday bir katta ayarlandı, öbüründe ölçüldü.
- **MDB yalnız davul** (ikincil) ve **ENST-Drums** eşlikli 64 parça, `wet_mix + accompaniment` kazanç 1 (ikincil; ayar
  MDB'nin 23 parçasından, ENST'de ayar yok): 3 653 sn, kick 6 451, snare 7 243, hi-hat 9 218 işaret.
- Ölçü: `mir_eval.onset` kuralı, ±50 ms (ikincil ±30 ms), parçalar toplanarak; %95 GA parçalar üzerinden 10 000 bootstrap;
  A1'e karşı eşli bootstrap, birincil aile {A0, B1, B2, C1} × 3 sınıf = 12 test, Holm.
- **Değerlendirmenin birebirliği:** Rust (`examples/davul_olcum.rs`) ile mir_eval 0.8.2 üç sette 2 694 parça × sınıf ×
  aday ölçümünde **0 uyuşmazlık** (TP tam eşit, F farkı ≤ 1e-12; [`mireval_denetim.py`](mireval_denetim.py), çıktısı
  `sonuclar/mireval-denetim.txt`).
- Makine: bulut, Intel Xeon 2,30 GHz, 4 çekirdek, 15 GB; GPU yok.

| Kod      | Aday                                                | Dağıtım yolu                 |
| -------- | --------------------------------------------------- | ---------------------------- |
| A0       | Lyraska bant enerjisi (HPSS'siz, denetim)           | P (programın kodu)           |
| A1       | **Lyraska HPSS** (`hpss.rs`, değiştirilmeden)       | P                            |
| B1       | HTDemucs drums + Lyraska HPSS                       | Y (Demucs ağırlığı belirsiz) |
| B2       | HTDemucs drums + LarsNet + ortak seçici             | Y (LarsNet CC BY-NC 4.0)     |
| C1       | ADTOF Frame_RNN, resmî Keras kodu                   | Y (CC BY-NC-SA 4.0)          |
| C2       | HTDemucs drums + ADTOF (bilgi)                      | Y                            |
| S1       | Spleeter 4stems drums + Lyraska HPSS (bilgi)        | P (MIT)                      |
| B1b, S1b | Kökte HPSS'siz bant enerjisi (ön kayıt dışı, bilgi) | Y / P                        |
| C1k      | ADTOF, katlarla ayarlanmış eşik (bilgi)             | Y                            |

## 3. Sonuçlar

### 3.1 MDB-Drums tam karışım (birincil)

±50 ms toplanmış F, %95 GA; P = kesinlik, R = duyarlık; son sütun eşleşen çiftlerde ortanca zaman farkı (tahmin − işaret).

| Aday         | Kick F (GA)             | Snare F (GA)            | Hi-hat F (GA)           | Kick ±30 | Snare ±30 | Hi-hat ±30 | Fark (ms) k/s/h |
| ------------ | ----------------------- | ----------------------- | ----------------------- | -------- | --------- | ---------- | --------------- |
| A0           | 0,606 (0,480–0,734)     | 0,474 (0,419–0,526)     | 0,598 (0,470–0,700)     | 0,570    | 0,428     | 0,577      | +3 / +7 / +7    |
| **A1 HPSS**  | 0,308 (0,227–0,396)     | 0,512 (0,477–0,546)     | 0,607 (0,473–0,713)     | 0,284    | 0,479     | 0,579      | −7 / +10 / +13  |
| B1           | 0,541 (0,432–0,632)     | 0,568 (0,506–0,626)     | 0,665 (0,537–0,762)     | 0,511    | 0,561     | 0,654      | +3 / +7 / −7    |
| **B2**       | **0,901** (0,835–0,949) | 0,668 (0,567–0,775)     | 0,703 (0,576–0,807)     | 0,892    | 0,660     | 0,692      | +10 / +3 / −3   |
| **C1 ADTOF** | 0,847 (0,731–0,949)     | **0,708** (0,596–0,835) | **0,849** (0,711–0,921) | 0,831    | 0,705     | 0,844      | −10 / −10 / −10 |
| C2 (bilgi)   | 0,920 (0,854–0,968)     | 0,772 (0,651–0,890)     | 0,864 (0,741–0,931)     | 0,903    | 0,767     | 0,860      | −10 / −10 / −10 |
| S1 (bilgi)   | 0,586 (0,460–0,701)     | 0,534 (0,474–0,591)     | 0,651 (0,519–0,749)     | 0,559    | 0,523     | 0,633      | 0 / +10 / 0     |
| B1b (bilgi)  | 0,749 (0,636–0,851)     | 0,565 (0,502–0,638)     | 0,659 (0,547–0,747)     | 0,732    | 0,554     | 0,650      | +13 / −3 / +7   |
| S1b (bilgi)  | 0,765 (0,646–0,861)     | 0,564 (0,494–0,637)     | 0,644 (0,526–0,735)     | 0,739    | 0,549     | 0,639      | +13 / +7 / +3   |
| C1k (bilgi)  | 0,847 (0,749–0,931)     | 0,735 (0,647–0,830)     | 0,846 (0,703–0,920)     | 0,835    | 0,725     | 0,841      | −10 / −10 / −10 |

Kesinlik / duyarlık (birincil aile): A1 kick 0,25 / 0,39, snare 0,42 / 0,65, hi-hat 0,47 / 0,86; B2 kick 0,88 / 0,93,
snare 0,73 / 0,62, hi-hat 0,59 / 0,87; C1 kick 0,79 / 0,91, snare 0,83 / 0,62, hi-hat 0,89 / 0,82.

**Eşli karşılaştırma, A1'e karşı (birincil aile, Holm, α = 0,05):**

| Aday − A1 | Kick ΔF (GA), p                  | Snare ΔF (GA), p                 | Hi-hat ΔF (GA), p                |
| --------- | -------------------------------- | -------------------------------- | -------------------------------- |
| A0        | +0,298 (+0,193…+0,420), 0,0001 ✔ | −0,038 (−0,081…+0,009), 0,116 ✘  | −0,009 (−0,032…+0,014), 0,385 ✘  |
| B1        | +0,233 (+0,157…+0,302), 0,0001 ✔ | +0,056 (+0,008…+0,100), 0,023 ✘  | +0,058 (+0,038…+0,087), 0,0001 ✔ |
| B2        | +0,593 (+0,503…+0,679), 0,0001 ✔ | +0,157 (+0,066…+0,252), 0,0008 ✔ | +0,096 (+0,053…+0,133), 0,0001 ✔ |
| C1        | +0,539 (+0,435…+0,645), 0,0001 ✔ | +0,196 (+0,090…+0,328), 0,0002 ✔ | +0,242 (+0,147…+0,335), 0,0002 ✔ |

✔ = Holm sonrası anlamlı, ✘ = anlamsız (B1 snare: ham p 0,023 ama Holm eşiğinin üstünde). p = 0,0001 bootstrap'ın alt
sınırıdır (10 000 örneklemenin hiçbirinde işaret değişmedi).

**ADTOF'un yayımlanmış sonucuyla tutarlılık:** C1'in üç sınıf birlikte toplanmış F'si 0,798; Zehren ve ark. 2023 Tablo 5
aynı mimari için MDB'de 0,81 veriyor (beş sınıf: tom ve zil dahil, aynı ±50 ms ve toplama). Sınıf kümesi farklı olduğu
için birebir değil, ama kurulumun ve ağırlığın doğru çalıştığını gösteriyor.

### 3.2 MDB yalnız davul (ikincil; ayrıştırmasız üst sınır)

| Aday                              | Kick  | Snare | Hi-hat |
| --------------------------------- | ----- | ----- | ------ |
| A0                                | 0,729 | 0,639 | 0,655  |
| A1 HPSS                           | 0,618 | 0,612 | 0,648  |
| B2 (LarsNet doğrudan, Demucs'suz) | 0,915 | 0,704 | 0,660  |
| C1 ADTOF                          | 0,965 | 0,799 | 0,863  |

Eşlik olmasa bile HPSS 0,70'e ulaşmıyor: sorun yalnızca eşlik değil, vuruş anını HPSS'in bant enerjisinden çıkarmak.
LarsNet asıl girdisinde (yalnız davul) hi-hat'te HPSS'ten iyi değil (+0,012, anlamsız).

### 3.3 ENST-Drums eşlikli (ikincil; ayar MDB'den, değiştirilmeden)

| Aday     | Kick (GA)           | Snare (GA)          | Hi-hat (GA)         |
| -------- | ------------------- | ------------------- | ------------------- |
| A0       | 0,645 (0,592–0,697) | 0,427 (0,389–0,465) | 0,691 (0,646–0,735) |
| A1 HPSS  | 0,382 (0,343–0,421) | 0,465 (0,433–0,497) | 0,697 (0,649–0,743) |
| B1       | 0,732 (0,679–0,779) | 0,562 (0,529–0,597) | 0,735 (0,689–0,779) |
| B2       | 0,806 (0,738–0,867) | 0,588 (0,532–0,649) | 0,769 (0,725–0,811) |
| C1 ADTOF | 0,815 (0,759–0,867) | 0,666 (0,614–0,719) | 0,819 (0,774–0,858) |
| C2       | 0,832 (0,769–0,888) | 0,710 (0,663–0,762) | 0,841 (0,798–0,879) |
| S1       | 0,690 (0,641–0,737) | 0,515 (0,483–0,548) | 0,716 (0,668–0,763) |

- Sıralama MDB'yle aynı: A1 en altta, C2 en üstte. Bir fark: kick'te B2'nin MDB'deki üstünlüğü (0,90 ↔ 0,85) ENST'de
  yok (0,81 ↔ 0,82).
- Ortak seçicinin adaylarında eşleşen çiftlerin ortanca farkı ENST'de +0,4…+22,8 ms, çoğu +10 ms'nin üstünde (MDB'de
  −6,6…+13,4): ENST'nin işaretleri MDB'ninkine göre genelde daha erken konmuş; ayar MDB'den taşındığı için ±30 ms'de
  düşüş daha büyük. ADTOF'un farkı MDB'de −10 ms, ENST'de ~0.
- ENST sayıları yayımlanmış ENST sonuçlarıyla birebir karşılaştırılmaz (eşlik düzeyi literatürde değişiyor, ön kayıt §2.2).

### 3.4 Izgaranın ucu: duyarlılık denetimi (ön kayıt dışı, bilgi)

Ön kayıtlı ızgarada bazı seçimler uçta kaldı (A1 kick ve snare δ = 2,00; birçok adayda τ = +20 ms). Hükmün ızgaraya bağlı
olup olmadığına, aynı seçici ve aynı iki katla δ 0,05…6,00 ve τ −40…+40 ms ızgarasında bakıldı
([`genis_izgara.py`](genis_izgara.py), sonuç `sonuclar/mdb_full/genis_izgara.json`):

| Aday | Kick: ön kayıt → geniş        | Snare: ön kayıt → geniş | Hi-hat: ön kayıt → geniş |
| ---- | ----------------------------- | ----------------------- | ------------------------ |
| A1   | 0,308 → 0,371 (δ 4,75 / 5,35) | 0,512 → 0,518           | 0,607 → 0,607            |
| A0   | 0,606 → 0,606                 | 0,474 → 0,470           | 0,598 → 0,598            |
| B2   | 0,901 → 0,879                 | 0,668 → 0,659           | 0,703 → 0,703            |

HPSS geniş ızgarada da üç sınıfta 0,70'in çok altında: HPSS'in hükmü ızgaraya bağlı değil. B1 ve S1'in ayarları da
çoğunlukla ızgaranın ucunda (δ = 2,00, τ = +20 ms), ama onlar geniş ızgarayla denenmedi: "B1 / S1 hiçbir sınıfta 0,70'e
ulaşmıyor" yalnızca ön kayıtlı ızgara için geçerli (kuralın seçimini etkilemez, ikisi de seçilmiyor). B2'nin küçük düşüşü kat dışı ayarın
oynamasıdır (daha geniş ızgara ayar katında daha iyi, ölçüm katında daha kötü seçebilir).

### 3.5 Hesap süresi (bu bulut makinesinde; sahibinin Ryzen'i değil)

Sesin saniyesi başına (gerçek zaman oranı; < 1 gerçek zamandan hızlı). İşlem süresi bütün iş parçacıklarının toplamı.
Ham kayıtlar: modeller `sonuclar/sure.jsonl`, Lyraska'nın aşamaları `sonuclar/sure-lyraska.jsonl` (`zarf` komutunun
zarf dosyalarına yazdığı süreler; MDB + ENST, 87 parça, 4 961,7 sn; yalnızca duvar saati ölçüldü).

| Aşama                                           | Ölçülen ses | Duvar saati | İşlem süresi | 4 dk şarkı (duvar) |
| ----------------------------------------------- | ----------- | ----------- | ------------ | ------------------ |
| Lyraska çözme + STFT (tek iş parçacığı)         | 4 962 sn    | 0,0017      | ölçülmedi    | 0,4 sn             |
| Lyraska HPSS (`hpss.rs`, tek iş parçacığı)      | 4 962 sn    | 0,0094      | ölçülmedi    | 2,3 sn             |
| HTDemucs `--two-stems drums` (torch, 4 iş p.)   | 4 962 sn    | 0,376       | 1,352        | 90 sn              |
| LarsNet, 5 U-Net (torch, 4 iş p.)               | 6 270 sn    | 0,106       | 0,387        | 25 sn              |
| Spleeter 4stems (TF 2.12)                       | 4 962 sn    | 0,116       | 0,189        | 28 sn              |
| ADTOF Frame_RNN (TF 2.21 + madmom, giriş dahil) | 11 232 sn   | 0,021       | 0,051        | 5 sn               |

Ağırlık boyutu: ADTOF 5,4 MB; LarsNet 5 × 113 MB = 562 MB; HTDemucs ayrıca (bu ölçümde indirilen `htdemucs`). B2'nin
toplamı ≈ 0,48 (Demucs + LarsNet), C1 0,021, C2 ≈ 0,40.

## 4. Hüküm (ön kayıt §6, sınıf başına)

| Sınıf  | A1 (HPSS) F ±50 | 1. koşul (≥ 0,70) | A1'i anlamlı geçenler (Holm)              | Kuralın seçtiği                                                       |
| ------ | --------------- | ----------------- | ----------------------------------------- | --------------------------------------------------------------------- |
| Kick   | 0,308           | ✘                 | B2 0,901 · C1 0,847 · A0 0,606 · B1 0,541 | **B2** (C1'den 0,054 fark ≥ 0,02)                                     |
| Snare  | 0,512           | ✘                 | C1 0,708 · B2 0,668                       | **C1** (B2'den 0,040 fark); 0,70'i zar zor geçiyor (GA alt ucu 0,596) |
| Hi-hat | 0,607           | ✘                 | C1 0,849 · B2 0,703 · B1 0,665            | **C1**                                                                |

- **HPSS hiçbir sınıfta yeterli değil.** Kural 3'e (hiç aday 0,70'e ulaşmıyor) düşen sınıf yok.
- **Aday hükümleri:**
  - A0 (bant, HPSS'siz): kick'te HPSS'ten anlamlı iyi, snare ve hi-hat'te fark yok. HPSS kick'i bozuyor.
  - B1 (Demucs + HPSS): kick ve hi-hat'te HPSS'ten anlamlı iyi, ama hiçbir sınıfta 0,70'e ulaşmıyor. Aynı kökte HPSS'siz
    bant (B1b) kick'te 0,749: kökte de HPSS kick'i bozuyor.
  - B2 (Demucs + LarsNet): kick'te en iyisi (0,90), snare ve hi-hat'te ADTOF'un gerisinde; hi-hat'te kesinlik düşük (0,59).
  - C1 (ADTOF): snare ve hi-hat'te en iyisi, kick'te ikinci; tek model, en hızlı model.
  - C2 (Demucs + ADTOF, bilgi): her sınıfta en yüksek, iki sette de. Aileye girmediği için kuralda seçilemez.
  - S1 (Spleeter + HPSS, bilgi): programın içine girebilen tek model yolu; kick ve hi-hat'te HPSS'ten iyi, snare'de fark
    yok (+0,022, p 0,35); hiçbir sınıfta 0,70 değil.

## 5. Öneri ve Görsel Yönetmen'e bağlama planı

### 5.1 Seçenekler (karar sahibinin; Claude'un önerisi ilk sırada)

1. **Önerilen: ADTOF tek başına (C1), üç sınıf.** Kuralın kick hükmünden (B2) bilerek ayrılır: B2'nin kick farkı MDB'de
   0,054 ve ENST'de yok; B2 için iki büyük model (Demucs + 562 MB LarsNet) ve ~25 kat hesap gerekir. ADTOF 0,70'i üç
   sınıfta da geçiyor (snare zar zor). Bu ayrılış ölçümden sonra verilmiş bir yargıdır, kural değil.
2. **Kuralın birebir hükmü:** kick B2 (Demucs + LarsNet), snare ve hi-hat C1 (ADTOF). En yüksek kick, en büyük maliyet.
3. **Sonra: Demucs + ADTOF (C2).** Kaynak ayrıştırma paketi (Demucs ya da kazanan ayırıcı, ROADMAP Faz 5) zaten kurulursa
   davul kökü bedavaya gelir; o zaman C2 ayrı bir ön kayıtla, bu setleri görmemiş bir sette doğrulanır.

HPSS (`hpss.rs`) Görsel Yönetmen'in davul öğesi kaynağı olarak **bağlanmaz**; modelin kurulu olmadığı bilgisayarda
Yönetmen bugünkü gibi (tam spektrumun başlangıç gücü) çalışır. HPSS'in ezgisel / bas tarafı bu ölçümde sınanmadı.

### 5.2 Rust yolu (C1 için; yapılmadı, plan)

- **Ağ:** ADTOF Frame_RNN = 2 evrişim bloğu + 3 katman çift yönlü GRU (60 birim) + 5 sigmoid çıkış, 100 kare/sn, 84 bantlık
  log-filtreli spektrogram girişi. ONNX'e `ADTOF-pytorch` portu üzerinden `torch.onnx.export` (`do_constant_folding=False`,
  SHA-256 denetimi; `BILGI-BIRIKIMI` "Beat This → ONNX") ya da Keras'tan `tf2onnx`. Çalıştırıcı tract; **tract'ın ONNX GRU
  desteği bu işte denenmedi**: ilk adım, etkinliklerin TensorFlow çıktısıyla ≤ 1e-4 farkla ve MDB'de vuruşların ≥ %99 aynı
  çıktığını göstermek. Kısa ömürlü ayrı iş parçacığı (`BILGI-BIRIKIMI` "tract'ın AVX çekirdekleri").
- **Giriş:** madmom'un `LogarithmicFilteredSpectrogram`'ının Rust aktarımı (ton v2'nin `madmom_cnn.spectrogram` şablonuyla
  aynı tür iş, `../ton-olcum/v2/SONUC.md` "Rust yolu"). Tepe seçici madmom `NotePeakPickingProcessor`'ın ayarlarıyla
  (`adtof/model/peakPicking.py`): eşikler BD 0,22, SD 0,24, HH 0,22.
- **Dağıtım:** "Davul paketi" (yerel, sahibinin bilgisayarında; SHA-256 denetimli ONNX, söz paketiyle aynı düzen). Depoya
  ve kurulum dosyasına girmez (CC BY-NC-SA 4.0).
- **Maliyet:** buluttaki TensorFlow'la gerçek zamanın 0,02 katı (4 dk şarkı ~5 sn). Sahibinin işlemcisinde ve tract'la
  ayrıca ölçülür (`BILGI-BIRIKIMI` "Hız bulutta değil, kullanıcının işlemcisinde ölçülür").

### 5.3 Görsel Yönetmen'e bağlama (ön kayıt §7'nin çerçevesi)

- **Önbellek:** yeni analiz parçası "davul" (kendi sürümü, `cache::VERSIONS`; öbür parçalar değişmez): üç sınıfın vuruş
  anları (f32 sn) ve 60 kare/sn'ye indirilmiş etkinlik zarfı (u8). Ayrılmış ses yok. Paket sonradan kurulursa yalnızca bu
  parça hesaplanır.
- **Varsayılan mod:** her kick / snare / hi-hat vuruşu ayrı olay; sınır yok (CLAUDE.md "Görsel güvenlik").
- **Güvenli mod:** toplam nabız bugünkü gibi **≤ 1/sn** (`director::SAFE_PULSE_INTERVAL`, `safe_pulses`); davul sınıfı
  yalnızca bu nabzın **hangi tür** olduğunu seçer (ör. kick nabzı / snare nabzı), yeni parlama kaynağı eklemez. Hi-hat
  yalnızca dokuya (hareket) bağlanır, parlaklığa bağlanmaz; parlaklık hız sınırlı değerlerden. Her sahnenin güvenli mod
  parlama testi aynen geçer; davul olaylı sentetik şarkıyla yeni bir test eklenir.
- **Zamanlama:** ADTOF'un vuruşları MDB'de işaretlerden ortanca 10 ms erken, ENST'de ~0: Lyraska'nın ±20 ms senkron
  hedefinin içinde; ekran/ses gecikmesi telafisi `visual_bridge`'de zaten var.

## 6. Ön kayıttan sapmalar

1. **ADTOF eşiklerinin yazımı:** ön kayıt "BD 0,22, SD 0,24, HH 0,32" dedi. Modelin etiket sırası 35, 38, 47, 42, 49
   (BD, SD, **TT**, HH, CY); yayımlanan eşikler bu sırayla 0,22, 0,24, 0,32, 0,22, 0,30. Yani HH 0,22, 0,32 tom'un. Ölçüm
   ön kaydın asıl kuralıyla ("yayımlanan eşikler, ayar yok") yapıldı; yalnızca belgedeki sayı yanlış okunmuştu.
2. **Resmî ADTOF kodu** TensorFlow 2.21'de `tf.keras.optimizers.legacy` yüzünden açılmadı; `tf_keras` paketi ve
   `TF_USE_LEGACY_KERAS=True` ile resmî kod değiştirilmeden çalıştı. madmom GitHub'dan (0.17.dev0). Port (ADTOF-pytorch)
   kullanılmadı.
3. **Spleeter (S1)** Python 3.11 ortamında 2 dakikada kuruldu (`spleeter` 2.4.2, TF 2.12.1); koşul sağlandı, ölçüldü.
4. **LarsNet** beş kökü de hesapladı; disk için yalnızca ölçülen üçü (kick, snare, hihat) yazıldı.
5. **Ön kayıt dışı eklenenler (yalnızca bilgi, kurala girmez):** B1b ve S1b (Demucs / Spleeter kökünde HPSS'siz bant
   enerjisi; `zarf` komutu iki zarfı birlikte yazdığı için ücretsiz geldi) ve §3.4'teki geniş ızgara denetimi
   ([`genis_izgara.py`](genis_izgara.py); seçicinin numpy kopyası Rust'la 207 parça × sınıf × aday karşılaştırmasında birebir aynı: [`secici_denetim.py`](secici_denetim.py),
   çıktısı `sonuclar/secici-denetim.txt`).
6. **Eşitlik bozma ayrıntısı:** ön kayıt "eşitlikte küçük |τ|" dedi; uygulamada τ sırası 0, −10, +10, −20, +20 ve önce
   gelen kazanır (aynı |τ|'da eksi önce). Hiçbir seçimde eşitlik bu sıraya kalmadı mı, denetlenmedi.
7. Demucs'un tohumu: her parçadan önce `torch.manual_seed(0)` (ön kayıttaki gibi); aynı parçanın yeniden ayrılmasıyla
   tekrarlanabilirlik denenmedi.

## 7. Kısıtlar

- MDB 23 parça (MedleyDB'nin "MusicDelta" kısa parçaları; caz ve rock ağırlıklı). GA'lar geniş (ör. C1 snare 0,60–0,84).
  Türk müziği, elektronik ve hip-hop yok; sahibinin kütüphanesinde ölçülmedi.
- ADTOF'un yayımlanan ağırlığının MDB'yi eğitimde görmediği ad benzerliğinden çıkarıldı (`adtofAll` ↔ `adtof-all`
  senaryosu); birincil kaynakta yazılı değil. Görmüşse C1/C2 MDB'de iyimser olabilir; ENST'deki sıralama aynı.
- Ortak seçici basit bir log-fark seçicisidir; LarsNet ve HPSS köklerinden daha iyi bir seçiciyle daha yüksek sonuç
  çıkabilir (bkz. §3.4). ADTOF'un seçicisi kendi eğitimiyle uyumlu.
- Hız bulutta (Xeon, AVX-512'li olabilir) ölçüldü; tract ve sahibinin Ryzen'i ölçülmedi.

## 8. Kaynaklar (13 Kasım 2026'da okundu)

- LarsNet README (lisans: "licensed under CC BY-NC 4.0"): <https://github.com/polimi-ispl/larsnet>; makale Mezza, Giampiccolo,
  Bernardini, Sarti, "Toward deep drum source separation", Pattern Recognition Letters 183 (2024) 86–91, arXiv 2312.09663v3
  (nSDR 17,7 dB StemGMD'de; CPU'da gerçek zaman oranı 0,15).
- ADTOF README (CC BY-NC-SA 4.0) ve kod: <https://github.com/MZehren/ADTOF>; Zehren, Alunno, Bientinesi, "High-Quality and
  Reproducible Automatic Drum Transcription from Crowdsourced Data", Signals 4(4) (2023) 768–787, Tablo 4–5, §4 (±50 ms,
  mir_eval, toplanmış sayımlar).
- ADTOF-pytorch: <https://github.com/xavriley/ADTOF-pytorch> (kullanılmadı; eşik ve boyut karşılaştırması için).
- MDB-Drums: <https://github.com/CarlSouthall/MDBDrums> (CC BY-NC-SA 4.0); ENST-Drums: Zenodo 21506051 (CC BY-NC-ND 4.0);
  IDMT-SMT-Drums: Zenodo 7544164; StemGMD: Zenodo 7860223 (CC BY 4.0).
- madmom modelleri: <https://github.com/CPJKU/madmom_models> (CC BY-NC-SA 4.0; davul modeli yok).
- Spleeter: PyPI `spleeter` 2.4.2 (`requires_python <3.12`).

## 9. Bağımsız denetim (13 Kasım 2026)

Ayrı bir ajan (Sonnet, salt okunur) belgeyi ham verilere karşı denetledi: bütün tabloları `sonuclar/`'dan,
Holm'u ham p'lerden, süreleri `sure.jsonl`'den yeniden hesapladı ve `davul_olcum.rs`'te eşleşme, bootstrap, p, Holm ve kat
sızıntısını okudu: **kritik bulgu yok, hüküm değişmiyor.** Düzeltilenler: Lyraska aşamalarının ve iki birebirlik
denetiminin ham kaydı depoya eklendi (`sure-lyraska.jsonl`, `mireval-denetim.txt`, `secici-denetim.txt`); ENST zaman
farkı aralığı düzeltildi; S1'in snare'de HPSS'ten iyi olmadığı yazıldı; geniş ızgaranın yalnızca A0, A1, B2'de
denendiği yazıldı.
