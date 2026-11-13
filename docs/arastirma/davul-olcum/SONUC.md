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
- **Önerim (ikinci bağımsız incelemeden sonra; karar sahibinin): kuralın hükmü.** İlk sürümde "tek model ADTOF" önermiştim;
  §3.6'daki sızıntı denetimi bu öneriyi zayıflattı: HTDemucs'un eğitim verisinde (MUSDB18) MDB'nin 12 parçası var, ama
  Demucs'un **görmediği** 11 parçada B2'nin kick üstünlüğü büyüyor (0,860 ↔ ADTOF 0,744) ve ADTOF'un snare'i 0,638'e
  düşüyor (eşiğin altı). ENST'deki "fark yok" dayanağı da geçersiz: ADTOF'un ağırlığı ENST'yi eğitimde görmüş olabilir.
- Bilgi: **HTDemucs davul kökü + ADTOF** (C2) her sınıfta, iki sette ve iki alt kümede de en yüksek (MDB 0,92 / 0,77 /
  0,86) ama birincil karşılaştırma ailesinde değildi; ayrı bir ön kayıtla, hiçbir modelin görmediği bir sette doğrulanmalı.

## 2. Düzenek (özet; ayrıntı ön kayıtta)

- **MDB-Drums** tam karışım (birincil): 23 parça, 1 308,8 sn, kick 1 539, snare 2 654, hi-hat 2 639 işaret. MIREX 2017
  bölmesiyle iki kat; ayarı olan her aday bir katta ayarlandı, öbüründe ölçüldü.
- **MDB yalnız davul** (ikincil) ve **ENST-Drums** eşlikli 64 parça, `wet_mix + accompaniment` kazanç 1 (ikincil; ayar
  MDB'nin 23 parçasından, ENST'de ayar yok): 3 653 sn, kick 6 451, snare 7 243, hi-hat 9 218 işaret.
- Ölçü: `mir_eval.onset` kuralı, ±50 ms (ikincil ±30 ms), parçalar toplanarak; %95 GA parçalar üzerinden 10 000 bootstrap;
  A1'e karşı eşli bootstrap, birincil aile {A0, B1, B2, C1} × 3 sınıf = 12 test, Holm.
- **Değerlendirmenin birebirliği:** Rust (`examples/davul_olcum.rs`) ile mir_eval 0.8.2 üç sette, ±50 ms'de 2 763 parça ×
  sınıf × aday ölçümünde (TP tam eşit, parça F'si ≤ 1e-12) ve ±30 ms'de 72 toplanmış F'de **0 uyuşmazlık**
  ([`mireval_denetim.py`](mireval_denetim.py), çıktısı `sonuclar/mireval-denetim.txt`; ±30 ms'nin parça başına sayımı
  `sonuc.json`'da tutulmadığı için orada yalnızca toplanmış F denetlendi).
- Makine: bulut, Intel Xeon 2,30 GHz, 4 çekirdek, 15 GB; GPU yok.

| Kod      | Aday                                                       | Dağıtım yolu                 |
| -------- | ---------------------------------------------------------- | ---------------------------- |
| A0       | Lyraska bant enerjisi (HPSS'siz, denetim)                  | P (programın kodu)           |
| A1       | **Lyraska HPSS** (`hpss.rs`, değiştirilmeden)              | P                            |
| B1       | HTDemucs drums + Lyraska HPSS                              | Y (Demucs ağırlığı belirsiz) |
| B2       | HTDemucs drums + LarsNet + ortak seçici                    | Y (LarsNet CC BY-NC 4.0)     |
| C1       | ADTOF Frame_RNN, resmî Keras kodu                          | Y (CC BY-NC-SA 4.0)          |
| C2       | HTDemucs drums + ADTOF (bilgi)                             | Y                            |
| S1       | Spleeter 4stems drums + Lyraska HPSS (bilgi)               | P (MIT)                      |
| B1b, S1b | Kökte HPSS'siz bant enerjisi (ön kayıt dışı, bilgi)        | Y / P                        |
| C1k      | ADTOF, katlarla ayarlanmış eşik (bilgi)                    | Y                            |
| C1h      | ADTOF, hi-hat eşiği 0,32 (ön kaydın yanlış okuması; bilgi) | Y                            |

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
| C1h (bilgi)  | 0,847 (0,731–0,949)     | 0,708 (0,596–0,835)     | 0,845 (0,693–0,925)     | 0,831    | 0,705     | 0,841      | −10 / −10 / −10 |

C1k'nin katlarla seçtiği eşikler `sonuclar/mdb_full/C1k-esikler.json`'da (kick 0,30 / 0,32, snare 0,14 / 0,10, hi-hat
0,24 / 0,18; A / B katları için). C1h yalnızca hi-hat'te yayımlanan eşikten ayrılır (0,32): 0,849 → 0,845, hüküm aynı.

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
  yok (0,81 ↔ 0,82). Ama ADTOF'un ağırlığı ENST'yi eğitimde görmüş olabilir (§3.6): bu fark ADTOF lehine iyimser olabilir.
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

### 3.6 Eğitim verisi sızıntısı (ön kayıt dışı; ikinci bağımsız incelemenin bulgusu)

**HTDemucs ↔ MDB.** HTDemucs MUSDB18-HQ'nun eğitim bölümüyle eğitildi. Zenodo 3338373'teki resmî `musdb18hq.zip`'in
içerik listesinde (13 Kasım 2026'da uzak okumayla alındı) `train/` altında 13 "Music Delta" parçası var; 12'si MDB'nin 23
parçasında: 80sRock, Beatles, Britpop, Country1, Disco, Gospel, Grunge, Hendrix, Punk, Reggae, Rock, Rockabilly
(Country2 MDB'de yok). Demucs'u kullanan adaylar (B1, B1b, B2, C2) bu 12 parçanın davul kökünü eğitimde görmüş.
Toplanmış F, ±50 ms ([`sonuclar/mdb_full/musdb-alt-kume.json`](sonuclar/mdb_full/musdb-alt-kume.json)):

| Aday     | Görülen 12: kick / snare / hi-hat | Görülmeyen 11: kick / snare / hi-hat |
| -------- | --------------------------------- | ------------------------------------ |
| A0       | 0,752 / 0,404 / 0,735             | 0,497 / 0,505 / 0,478                |
| A1 HPSS  | 0,351 / 0,465 / 0,747             | 0,276 / 0,535 / 0,491                |
| B1       | 0,504 / 0,575 / 0,806             | 0,564 / 0,564 / 0,543                |
| B2       | 0,952 / 0,706 / 0,854             | **0,860** / 0,652 / 0,566            |
| C1 ADTOF | 0,983 / 0,895 / 0,923             | 0,744 / 0,638 / 0,730                |
| C2       | 0,980 / 0,918 / 0,946             | **0,870** / **0,719** / **0,745**    |

- İki grup türle çakışıyor: görülen 12'si rock / pop, görülmeyen 11'i caz ağırlıklı (BebopJazz, CoolJazz, FreeJazz, FunkJazz,
  FusionJazz, LatinJazz, ModalJazz, SwingJazz, Shadows, SpeedMetal, Zeppelin). Demucs'suz yöntemler de (A0, C1) görülen
  grupta çok daha iyi: farkın büyük kısmı tür / zorluk, sızıntının payı bu düzenekle ayrılamaz.
- Hükmü etkileyen yönü: görülmeyen 11'de B2'nin kick'i ADTOF'tan **daha çok** önde (+0,116; görülen 12'de −0,031). Sızıntı
  B2'yi şişirseydi tersi beklenirdi: kuralın kick hükmü (B2) bu alt kümede güçleniyor. ADTOF'un snare'i görülmeyen grupta
  0,638 (eşiğin altı); toplamda 0,70'i kolay yarı sayesinde geçiyor.
- C2 iki alt kümede de her sınıfta en yüksek; görülmeyen 11'de üç sınıfta da kuralın seçtiğinden (B2 kick, C1 snare ve
  hi-hat) iyi.

**ADTOF ↔ MDB ve ENST.** Yayımlanan ağırlığın adı `Frame_RNN_adtofAll_0`; `adtofAll` senaryosu kodda tanımlı değil, yalnızca
çıkarım defterinde geçiyor (commit `079d8f1`, "Update to version 2"). Koddaki `adtof-all` senaryosu yalnızca ADTOF-YT +
ADTOF-RGW ile, `all` senaryosu ise bunlara ek olarak **MDB'yi ve ENST'yi** (`mdb_full_mix`, `mdb_drum_solo`, `enst_wet`,
`enst_sum`) eğitime alıyor (`dataLoader.py`). Hangisiyle eğitildiği birincil kaynakta yazılı değil: **sızıntı doğrulanamadı**.
Zayıf bir kanıt: `_0` sonekinin 0. kat olduğu varsayılırsa ve senaryo `all` ise, ağ 1. ve 2. katları görmüş, 0. katı
görmemiş olur (Vogl ve ark.'nın bölmesi, `splits.py`). Üç sınıf toplanmış F ([`sonuclar/adtof-katlar.json`](sonuclar/adtof-katlar.json)):

| Set (kat 0 / 1 / 2) | C1 ADTOF              | B2 (ADTOF yok)        | C1 − B2                  |
| ------------------- | --------------------- | --------------------- | ------------------------ |
| MDB (7 / 8 / 8)     | 0,804 / 0,808 / 0,773 | 0,717 / 0,734 / 0,771 | +0,087 / +0,074 / +0,002 |
| ENST (21 / 22 / 21) | 0,659 / 0,829 / 0,828 | 0,603 / 0,787 / 0,795 | +0,056 / +0,042 / +0,033 |

Görülmemiş olması gereken 0. katta ADTOF'un öbür adaylara üstünlüğü daha küçük değil; ENST'nin 0. katı bütün adaylarda
düşük (o kat daha zor). Bu, sızıntıya karşı zayıf bir işarettir, kanıt değildir.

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
  - C2 (Demucs + ADTOF, bilgi): her sınıfta en yüksek, iki sette ve iki alt kümede de (§3.6). Aileye girmediği için
    kuralda seçilemez.
  - S1 (Spleeter + HPSS, bilgi): programın içine girebilen tek model yolu; kick ve hi-hat'te HPSS'ten iyi, snare'de fark
    yok (+0,022, p 0,35); hiçbir sınıfta 0,70 değil.

## 5. Öneri ve Görsel Yönetmen'e bağlama planı

### 5.1 Seçenekler (karar sahibinin; Claude'un önerisi ilk sırada)

İlk sürümde 1. öneri "ADTOF tek başına"ydı; ikinci bağımsız incelemenin bulduğu sızıntı denetimiyle (§3.6) değişti.

1. **Önerilen: kuralın birebir hükmü.** Kick B2 (HTDemucs davul kökü + LarsNet), snare ve hi-hat C1 (ADTOF). Kanıt bunu
   destekliyor: Demucs'un görmediği 11 parçada B2'nin kick farkı büyüyor (0,860 ↔ 0,744). Maliyet: Demucs + LarsNet + ADTOF,
   gerçek zamanın ≈ 0,50 katı (4 dk şarkı ~2 dk, arka planda, bir kez), ağırlıklar ≈ 562 MB + HTDemucs + 5,4 MB.
2. **Ucuz yol: ADTOF tek başına (C1).** 100 kat küçük, ~25 kat hızlı (0,02), tek model. Ama kick'te görülmeyen grupta 0,744
   ve snare 0,638 (eşiğin altı); ENST'deki "kick farkı yok" dayanağı ADTOF'un ENST'yi görmüş olabilmesi yüzünden geçersiz.
3. **Sonra, doğrulanırsa en iyisi: Demucs + ADTOF (C2).** Her alt kümede en yüksek ve LarsNet'i gerektirmez (1. seçenekten
   ucuz: ≈ 0,40). Ama birincil ailede değildi: ayrı bir ön kayıtla, ne HTDemucs'un ne ADTOF'un eğitiminde olan, eşlikli ve
   davul işaretli bir sette doğrulanmalı (böyle bir setin adı ve lisansı bu işte aranmadı). Kaynak ayrıştırma paketi
   (ROADMAP Faz 5) zaten kurulursa davul kökü ortak olur.

HPSS (`hpss.rs`) Görsel Yönetmen'in davul öğesi kaynağı olarak **bağlanmaz**; modelin kurulu olmadığı bilgisayarda
Yönetmen bugünkü gibi (tam spektrumun başlangıç gücü) çalışır. HPSS'in ezgisel / bas tarafı bu ölçümde sınanmadı.

### 5.2 Rust yolu (yapılmadı, plan)

- **ADTOF ağı:** Frame_RNN = 2 evrişim bloğu + 3 katman çift yönlü GRU (60 birim) + 5 sigmoid çıkış, 100 kare/sn, 84 bantlık
  log-filtreli spektrogram girişi. ONNX'e **önce Keras'tan `tf2onnx`** (resmî ağırlık); `ADTOF-pytorch` portu ikinci seçenek,
  çünkü README'si ağırlık çevirisinin birebir olmadığını söylüyor (F'de ~0,2 puan). `do_constant_folding`'in karşılığı
  kapatılır, SHA-256 denetlenir (`BILGI-BIRIKIMI` "Beat This → ONNX").
- **tract (0.23.9, kaynak kodda okundu):** ONNX GRU var (`tract-onnx/src/ops/rec/gru.rs`; çift yönlü, `linear_before_reset`
  destekli: Keras'ın `reset_after=True`'su buna karşılık gelir). Asıl sınır `rec/common.rs`: `sequence_lens` girdisi varsa
  sabit, tek tip ve tam boy olmalı ("Non constant seq_len is not supported"). Dönüşümde bu girdi verilmez ya da sabit
  pencere boyu kullanılır. Bu işte çalıştırılmadı: ilk adım, etkinliklerin TensorFlow çıktısıyla ≤ 1e-4 farkla ve MDB'de
  vuruşların ≥ %99 aynı çıktığını göstermek. Kısa ömürlü ayrı iş parçacığı (`BILGI-BIRIKIMI` "tract'ın AVX çekirdekleri").
- **1. seçenek için ek iş:** LarsNet (beş U-Net, STFT genliği üzerinde maske) ve HTDemucs'un ONNX'e çevrilip tract'ta
  çalıştırılması; ikisi de bu işte denenmedi. HTDemucs'un (transformer + STFT / iSTFT) dönüşümü kaynak ayrıştırma işinin
  (ROADMAP Faz 5) ortak sorunudur.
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
8. **İkinci bağımsız incelemeden sonra eklenenler (bilgi, kurala girmez):** C1h (hi-hat eşiği 0,32), C1k eşiklerinin
   kaydı, §3.6'daki iki sızıntı denetimi ve ±30 ms'nin mir_eval denetimi. Öbür adayların sayıları yeniden değerlendirmede
   birebir aynı kaldı (`sonuc.json`'da yalnızca C1h satırları eklendi).

## 7. Kısıtlar

- MDB 23 parça (MedleyDB'nin "MusicDelta" kısa parçaları; caz ve rock ağırlıklı). GA'lar geniş (ör. C1 snare 0,60–0,84).
  Türk müziği, elektronik ve hip-hop yok; sahibinin kütüphanesinde ölçülmedi.
- **Sızıntı (§3.6):** HTDemucs MDB'nin 12 parçasını eğitimde gördü (doğrulandı); ADTOF'un ağırlığı MDB'yi ve ENST'yi görmüş
  olabilir (doğrulanamadı; kat denetimi zayıf bir karşı işaret). Bu yüzden ENST, ADTOF için bağımsız bir doğrulama değildir.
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
- MUSDB18-HQ içerik listesi: Zenodo 3338373, `musdb18hq.zip` (uzak okumayla, `../kaynak-ayristirma/musdb/uzak_zip.py`).
- tract-onnx 0.23.9 kaynağı: `src/ops/rec/gru.rs`, `src/ops/rec/common.rs` (crates.io).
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

## 10. İkinci bağımsız inceleme (13 Kasım 2026, Opus, başka oturum)

Sayıları, Holm'u, karar tablosunu, mir_eval eşleşmesini (3 000 rastgele durumda 0 uyuşmazlık) ve ön kaydı sağlam buldu; kod ve
kurallar temiz. Belgede düzeltme istedi; her iddia bu oturumda yeniden doğrulandı ve işlendi:

1. ADTOF'un `all` senaryosu ENST'yi de içeriyor, `adtofAll` kodda yok (doğrulandı, `079d8f1`): ENST güvencesi kaldırıldı,
   kat denetimi zayıf kanıt olarak yazıldı (§3.6; sayılar yeniden hesaplandı, aynı).
2. HTDemucs'un MUSDB18 eğitiminde MDB'nin 12 parçası (doğrulandı, resmî Zenodo arşivinin listesinden): alt küme tablosu
   (§3.6; sayılar yeniden hesaplandı, incelemeninkiyle aynı).
3. "Yalnız ADTOF" önerisinin dayanağı zayıfladı: öneri kuralın hükmüne çevrildi (§1, §5.1).
4. C1k eşikleri kaydedildi; hi-hat 0,32 ile ölçüldü (C1h).
5. ONNX için önce `tf2onnx` (§5.2).
6. tract'ın GRU desteği ve `seq_len` sınırı kaynakta okundu (§5.2).
7. Ölçüm setleri ve modeller `docs/LISANSLAR.md`'ye yazıldı.
8. mir_eval denetimi ±30 ms'yi de kapsıyor (toplanmış F).
