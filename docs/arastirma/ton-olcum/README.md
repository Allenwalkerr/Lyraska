# Ton karnesi: Lyraska'nın ton tespiti GiantSteps Key ve GTZAN'da

Otomatik DJ'nin seçicisi iki şarkının ton uyumunu puanlıyor (Camelot × ton güveni; `library/selector/score.rs`), ama
Lyraska'nın ton tespiti (`analysis/key.rs`) alanın ortak bir setinde hiç ölçülmedi; ton güveni eşiği 0,35 de ölçülmeden
konmuştu ([`../../dj/DURUM-12-KASIM.md`](../../dj/DURUM-12-KASIM.md), "Ölçülmeden varsayılan olanlar";
[`../../dj/YOL-HARITASI-TASLAK.md`](../../dj/YOL-HARITASI-TASLAK.md) §10 "Ton karnesi"). Bu klasör o ölçümü tutar.
**Yöntem ve kabul eşikleri ölçümden önce yazıldı ve ayrı commit'le depoya girdi**; sonuç bölümü sonra eklenir, yöntem
ve eşikler sonradan değiştirilmez. Ses dosyaları depoya girmez (yalnızca ölçümü yapan bulut makinesinin diskinde);
burada yalnızca araç, parça kimlikleri ve sayılar var.

Bu iş ürün koduna dokunmaz: ton tespitinin hiçbir sabiti sonuca bakılarak değiştirilmez. Sonuca göre çıkan öneriler
(seçicide ton ağırlığı, güven eşiği) yalnızca öneri olarak yazılır; ürüne başka bir işte, kendi ölçümüyle girer.

## Ölçülen: programın kendi yolu

Her parça programdaki gibi açılır ve analiz edilir: `Decoder::open` → `spectrogram::analyze` (şarkı açılınca çalışan
analiz hattının aynısı; kroma aynı geçişte `ChromaAnalyzer` ile toplanır) → `Spectrogram::key()`. Ölçülen ton
`KeyAnalysis.key`: şarkının tonu (15 sn'lik pencerelerin oylaması, çoğunluk yoksa bütün şarkının kroması; ayrıntı
`key.rs` başı) ve güveni. Analiz önbelleğe ve veritabanına bu tonu yazar; seçici ve özellik kartı onu okur (güveni
0,35'in altındaysa ton yok sayılır). Ritim modeli verilmez: ton ona bağlı değildir.

- **Ham cevap (ana ölçü):** güvenden bağımsız en iyi tahmin. Literatürdeki araçlar her parçaya bir ton verir; karşılaştırma
  bu yüzden ham cevapla yapılır. Tahmin yoksa (`key` boş: düz kroma, sessiz parça) cevap "X" sayılır (0 puan).
- **Gösterilen cevap (ikincil):** yalnızca güveni ≥ 0,35 olan ton (`MusicalKey::is_confident`, ürünün bugün kullandığı);
  altı "X". Kapsama (cevap verilen parça payı) ayrıca yazılır.

## Veri

### 1. GiantSteps Key (birincil; kabul buna göre)

- **Set:** Knees, Faraldo, Herrera, Vogl, Böck, Hörschläger, Le Goff, "Two data sets for tempo estimation and key
  detection in electronic dance music annotated from user corrections", ISMIR 2015 (PDF Zenodo 1414996'dan okundu).
  604 Beatport önizlemesi (çoğu 120 sn), EDM; etiket tek ton (24 sınıf), %84,6'sı minör (604'ün 511'i; etiket
  dosyalarından sayıldı). Set, Beatport'un tonu yanlış verdiği ve kullanıcıların düzelttiği parçalardan derlenmiştir:
  zor ve yanlıdır (makalenin kendi notu).
- **Ek açıklamalar:** GitHub `GiantSteps/giantsteps-key-dataset`, commit `6bcd492c825a` (19 Mart 2025),
  `annotations/key/<kimlik>.LOFI.key`. Depoda lisans dosyası yok: yalnızca yerel ölçüm; buraya yalnızca parça kimliği,
  etiket ve Lyraska'nın cevabı girer (ton bir olgudur; Ballroom işaretlerindeki uygulamanın aynısı).
- **Ses:** aynı deponun `audio_dl.sh` betiğinin birincil adresi (`https://www.cp.jku.at/datasets/giantsteps/backup/`,
  JKU'nun yedeği; ikinci adres Beatport'un kendisi), her dosya deponun `md5/` klasöründeki MD5 ile denetlenir. Sesler
  Beatport'un telifli önizlemeleridir: yalnızca bulut diskinde, ölçüm için; depoya ve programa girmez.
- **Kullanılmayan:** GiantSteps+ (Zenodo 1095691, CC BY-SA 4.0; Faraldo'nun 600 parçalık yeniden etiketlemesi) kip
  adları ("dorian", "phrygian"), "other" ve ton değişimleri içeriyor; onu 24 sınıfa indirmek sonuca bakmadan
  verilemeyecek kararlar ister ve literatürdeki sayılar asıl 604'lük setle verilmiştir. Bu yüzden ölçülmez.

### 2. GTZAN (ikincil; bilgi)

- **Ses:** Tzanetakis–Cook 2002; Hugging Face `marsyas/gtzan` `data/genres.tar.gz` (SHA-256 `b28cc067…af057531`;
  ritim ve tını ölçümleriyle aynı dosya). Yalnızca bulut diskinde. Açılamayan parça (bilinen: `jazz.00054`) atılır ve
  sayısı raporlanır.
- **Ek açıklamalar:** GitHub `alexanderlerch/gtzan_key`, commit `c6dc7fe8d694` (25 Haziran 2025), **MIT lisanslı**.
  `gtzan_key/genres/<tür>/<tür>.<no>.lerch.txt`: 0…11 majör, 12…23 minör, **La'dan başlayarak** (0 = La majör,
  3 = Do majör, 12 = la minör); −1 "ton değişimi / bilinmiyor". −1 ve boş etiket ölçüme girmez. Klasik türün 100
  parçasının hepsi −1 (klasik ölçülmez); etiketli parça 837 (blues 98, country 99, disco 98, hiphop 81, caz 79, metal 93,
  pop 94, reggae 97, rock 98). Etiketlerin yayın kaynağı depoda yazmıyor (README boş); doğrulanmadı.
- GTZAN'da bu etiket setiyle yayımlanmış ve birincil kaynaktan okunmuş bir sayı elimizde yok: kabul eşiği konmaz,
  sonuç bilgi olarak yazılır (Lyraska'nın EDM dışında da aynı düzeyde olup olmadığı; sahibinin kütüphanesi EDM değil).

## Ölçütler

- **MIREX ağırlıklı puan** (mir_eval 0.8.2 `key.weighted_score` ile aynı kurallar): aynı ton 1; aynı kipte tahmin
  etiketin **yukarı** beşlisi (7 yarım ton üstü) 0,5; göreli (majör etikete 9 yarım ton üstü minör, minör etikete 3 yarım
  ton üstü majör) 0,3; paralel (aynı tonik, öteki kip) 0,2; başka 0; "X" 0. Parça ortalaması × 100.
  - **mir_eval ile birebir aynılık iki yoldan gösterilir:** (a) `ton_olcum.rs`'in birim testi 24 × 24 = 576 ton
    çiftinin hepsinde puanı mir_eval'in ürettiği tabloyla karşılaştırır (tablo [`mireval_tablo.py`](mireval_tablo.py)
    ile üretilir ve testte sabit olarak durur); (b) [`mireval_denetim.py`](mireval_denetim.py) sonuç jsonl'undaki her
    parçanın puanını mir_eval'le yeniden hesaplar ve aracın yazdığıyla karşılaştırır.
  - Not: Knees 2015'in Tablo 5'i "MIREX-style"dır; beşliyi tek yönlü sayıp saymadığını makale yazmıyor. mir_eval'in
    kuralının (yalnızca yukarı beşli) MIREX 2015 wiki tanımıyla aynı olduğu **doğrulanamadı** (music-ir.org'un
    sertifikasının süresi dolmuş, sayfa açılmadı). **Düzeltme (12 Kasım 2026, bağımsız inceleme sonrası; yöntem ve
    eşik değişmedi):** ilk sürümde "Korzeniowski–Widmer 2018 de mir_eval kullanır" yazıyordu; yanlış. Makale (§3.2,
    arXiv 1808.05340, PDF okundu) beşliyi **iki yönlü** tanımlıyor ("the fifth of the target (or vice versa)") ve
    mir_eval adını geçirmiyor. Bu yüzden iki yönlü beşliyle puan da bilgi olarak yazılır (aşağıda); kabul mir_eval
    kuralıyla kalır.
- **Tam doğru oranı.**
- **Camelot komşuluğu oranı:** aynı ton, Camelot çarkında aynı harfle bir yan (iki yönlü beşli) ya da aynı sayı öteki
  harf (göreli). Ürünün kendi tanımı: `key::key_relation(..).is_hit()`. DJ için "uyumlu geçiş" sayılan ilişki budur.
- **Hata dağılımı:** doğru / beşli (yukarı) / göreli / paralel / başka; "başka"nın içinden **aşağı beşli** (MIREX
  0 puan, Camelot'ta komşu) ayrıca yazılır.
- **Majör/minör karışıklığı:** etiket kipi × tahmin kipi 2 × 2 tablo.
- **Güven aralığı:** parça üzerinden 10 000 tekrarlı bootstrap, yüzdelik %95 aralık, sabit tohum; ağırlıklı puan, tam
  doğru ve Camelot oranı için.
- **Süre:** parça başına analiz süresi (bilgi).

## Önceden yazılı kabul (GiantSteps, ham cevap, 604 parça)

Literatür (Knees 2015, Tablo 5; birincil kaynaktan okundu), MIREX ağırlıklı puan: Beatport 46,37; Essentia 44,85;
QM-Key 52,90; **KeyFinder 59,30**; Mixed-In-Key 74,60; Rekordbox 79,55. Korzeniowski ve Widmer 2018 (ISMIR, "Genre-agnostic
key classification with convolutional neural networks", Tablo 2): CNN 74,6 (tam doğru %67,9).

Essentia, QM-Key ve KeyFinder Lyraska'nın sınıfındadır: kroma + ton profili ilintisi, öğrenmesiz. KeyFinder bu sınıfın
bu sette bilinen en iyisidir; Mixed-In-Key, Rekordbox ve CNN EDM'e göre ayarlanmış ya da eğitilmiş yöntemlerdir.

- **Kabul:** ağırlıklı puan (nokta tahmini) **≥ 59,30** (KeyFinder düzeyi): Lyraska kendi sınıfının en iyisi kadar
  iyidir; ton uyumu seçicide yumuşak puan olarak (güvenle çarpılarak) kalır. %95 GA'nın alt sınırı 59,30'un altındaysa
  "sınırda kabul" yazılır.
- **Red:** < 59,30: Lyraska kendi sınıfının en iyisinin gerisindedir. Öneri: seçicide ton ağırlığı düşürülür (ya da
  aşağıdaki kalibrasyon kuralı bir eşik verirse yalnız o eşiğin üstündeki tonlar kullanılır); ton tespitini iyileştirme
  (EDM profilleri, ton CNN'i yerel pakette) ayrı iş olarak, aynı protokolle ölçülür.
- Sonuç 74,6'yı (eğitilmiş araçların düzeyi) geçse de geçmese de yeri yazılır; kabulü değiştirmez.

## Güven kalibrasyonu (önceden yazılı)

1. **Doğruluk eğrisi:** güven eşit genişlikte on dilime bölünür ([0; 0,1), [0,1; 0,2), …, [0,9; 1]); her dilimde
   parça sayısı, tam doğru, ağırlıklı puan, Camelot oranı. Ayrıca bugünkü eşiğin (0,35) üstü ve altı, GA'larıyla.
   GiantSteps ve GTZAN ayrı ayrı.
2. **Eşik önerisi kuralı:** aday eşikler t ∈ {0; 0,05; 0,10; …; 0,95}. Önerilen eşik, **güveni ≥ t olan parçalarda
   ağırlıklı puanı ≥ 74,6 olan ve bu parçaların payı (kapsama) ≥ %20 olan en küçük t**dir. Gerekçe: Lyraska "eminim"
   dediği parçalarda en iyi araçların bütün setteki düzeyinde olmalı (CNN 74,6, Mixed-In-Key 74,60); kapsama şartı,
   tonun seçicide hiç işlememesine yol açacak (ya da birkaç parçaya dayanan gürültülü) bir eşiği eler. Hiçbir t kuralı
   sağlamıyorsa "eşik önerilmez".
3. **Dış örnek doğrulaması (katlamalı):** GiantSteps sabit tohumla rastgele 5 kata bölünür. Her katta kural yalnızca öteki
   4 katla uygulanır (t_k), t_k o katın parçalarında denenir. Bütün katların sınanan parçaları birleştirilip ağırlıklı
   puan, kapsama ve bootstrap GA'sı yazılır. Kural bir katta eşik bulamazsa o katta hiçbir parça seçilmez.
4. **Karar:** bütün GiantSteps'te kural bir t verir **ve** dış örnekteki birleşik ağırlıklı puan (nokta) ≥ 74,6 ise t
   önerilir; dış örnekte tutmuyorsa "önerilmez (eşik eğitim verisine uyuyor)". Aynı t GTZAN'da da denenir ve sonucu
   yazılır (alan değişince tutuyor mu; bilgi, kararı değiştirmez; tutmuyorsa öneri "EDM'de geçerli" diye sınırlanır).
5. Bugünkü 0,35 için ayrıca: üstünde ve altında tam doğru, ağırlıklı puan ve kapsama.

## Araç

`src-tauri/examples/ton_olcum.rs`:

```
cargo run --release --example ton_olcum -- cikar giantsteps <ses klasörü> <etiket klasörü> <sonuç.jsonl>
cargo run --release --example ton_olcum -- cikar gtzan <genres klasörü> <gtzan_key/genres klasörü> <sonuç.jsonl>
cargo run --release --example ton_olcum -- degerlendir <sonuç.jsonl>
```

`cikar` her parçayı programın analiziyle açar ve satır başına bir parça yazar (kimlik, tür, etiket, tahmin, güven,
akort, süre); dosyada olan parça atlanır (kaldığı yerden sürer). `degerlendir` yukarıdaki ölçütleri, GA'ları,
kalibrasyon tablosunu, eşik kuralını ve katlamalı doğrulamayı yazar. Saf hesapların (MIREX puanı ve sınıfı, etiket
okuma, Camelot, eşik kuralı) birim testleri örneğin içindedir ve `cargo test` ile çalışır (`Cargo.toml`'da örneğe
`test = true`).

## Sonuç (12 Kasım 2026)

Ölçüm yukarıdaki yöntemle, yöntem commit'inden (`afb7d74`) sonra yapıldı; yöntem ve eşikler değiştirilmedi.
GiantSteps'in 604 sesinin hepsi md5 denetiminden geçti ve açıldı; GTZAN'ın etiketli 837 parçasının hepsi açıldı
(`jazz.00054` etiketsiz olduğu için zaten ölçüme girmiyordu). Analiz süresi parça başına 0,79 sn (GiantSteps, 120 sn
mp3) ve 0,11 sn (GTZAN, 30 sn wav); tek iş parçacığı, bulut makinesi, tam analiz dahil.

- **Kesik analiz:** çözmesi yarıda kesilen (`Spectrogram::is_truncated`) parça iki sette de 0 (kayıtta `kesik` alanı;
  inceleme sonrası eklendi, iki set yeniden çıkarıldı ve süre dışında her alan ilk çıkarımla aynı çıktı).
- **Ham sonuçlar:** [`giantsteps-2026-11-12.jsonl`](giantsteps-2026-11-12.jsonl),
  [`gtzan-2026-11-12.jsonl`](gtzan-2026-11-12.jsonl) (parça başına etiket, tahmin, güven, akort, MIREX sınıfı ve puanı).
  Değerlendirme çıktıları (tür tablosu, eşik ızgarası, katlar):
  [`degerlendirme-giantsteps.txt`](degerlendirme-giantsteps.txt), [`degerlendirme-gtzan.txt`](degerlendirme-gtzan.txt).
- **mir_eval denetimi:** `mireval_denetim.py` iki dosyada her parçanın puanını mir_eval 0.8.2 ile yeniden hesapladı:
  fark 0 (GiantSteps 46,49; GTZAN 50,81). Birim testi 576 çiftin hepsinde aynı.

| Set (parça)      | Cevap                     | Ağırlıklı puan       | Tam doğru        | Camelot komşuluğu | Kapsama |
| ---------------- | ------------------------- | -------------------- | ---------------- | ----------------- | ------- |
| GiantSteps (604) | **ham (ana ölçü)**        | **46,5** (43,2–49,8) | 33,8 (30,0–37,7) | 56,1 (52,2–60,1)  | %100    |
| GiantSteps       | gösterilen (güven ≥ 0,35) | 39,1 (35,8–42,4)     | 28,1 (24,7–31,8) | 46,5 (42,5–50,5)  | %79,6   |
| GTZAN (837)      | ham                       | 50,8 (48,0–53,6)     | 37,2 (33,9–40,5) | 62,4 (59,1–65,7)  | %100    |
| GTZAN            | gösterilen                | 40,3 (37,4–43,3)     | 30,1 (27,0–33,2) | 47,1 (43,7–50,4)  | %68,9   |

Yüzde; parantez içi %95 bootstrap GA. "Gösterilen"de cevapsız parça 0 sayılır (MIREX "X").

Literatürle (GiantSteps, Knees 2015 Tablo 5): Essentia 44,85 ≤ **Lyraska 46,5** ≈ Beatport 46,37 < QM-Key 52,90 <
KeyFinder 59,30 < Mixed-In-Key 74,60 < Rekordbox 79,55.

### Karar: **red** (önceden yazılı eşik 59,30; Lyraska 46,5, GA'nın üst sınırı bile 49,8)

Lyraska kendi sınıfının (kroma + profil) en iyisinin 13 puan gerisinde; Essentia düzeyinde.

**İki yönlü beşliyle (bilgi, Korzeniowski–Widmer'in tanımı):** GiantSteps 47,4 (44,1–50,7), GTZAN 51,9 (49,1–54,6);
güven eşiği ızgarasında en yüksek GiantSteps 65,1 (t = 0,90; kapsama şartıyla 58,7, t = 0,75), GTZAN 69,6 (t = 0,95;
kapsama şartıyla 65,6, t = 0,85). Karar değişmez: iki yönlü sayımla da 59,30'un ve 74,6'nın altında.

### Hata dağılımı (ham)

| Sınıf          | GiantSteps  | GTZAN       |
| -------------- | ----------- | ----------- |
| doğru          | 204 (%33,8) | 311 (%37,2) |
| beşli (yukarı) | 94 (%15,6)  | 151 (%18,0) |
| göreli         | 30 (%5,0)   | 42 (%5,0)   |
| paralel        | 104 (%17,2) | 131 (%15,7) |
| başka          | 172 (%28,5) | 202 (%24,1) |
| (aşağı beşli)  | 11          | 18          |

Kip karışıklığı (satır etiket, sütun tahmin):

| Etiket           | → majör | → minör |
| ---------------- | ------- | ------- |
| GiantSteps majör | 67      | 26      |
| GiantSteps minör | **212** | 299     |
| GTZAN majör      | 283     | 78      |
| GTZAN minör      | **219** | 257     |

**Asıl hata minörü majör sanmak:** GiantSteps'in 511 minör parçasının 212'si (%41) majör bulundu; bunların 100'ü paralel
(aynı tonik), 28'i göreli, 84'ü başka. GTZAN'da da minörlerin %46'sı majör. Tam doğrunun düşüklüğü büyük ölçüde buradan.
Bu, KK profillerinin EDM'deki minör / modal (dorian, phrygian) parçalarda zayıf kaldığı bilgisiyle uyumlu (Faraldo 2017;
[`../genel-tarama/tarama-2/13-TON-DUYGU-TUR.md`](../genel-tarama/tarama-2/13-TON-DUYGU-TUR.md)) ama nedeni bu işte
ayrıca ölçülmedi. Türe göre GTZAN: country 68,8, reggae 68,2, pop 67,2, rock 62,6; blues 21,1, hiphop 29,3 (tam tablo
değerlendirme dosyalarında).

### Güven kalibrasyonu

| Güven   | GiantSteps parça | tam doğru | ağırlıklı | GTZAN parça | tam doğru | ağırlıklı |
| ------- | ---------------- | --------- | --------- | ----------- | --------- | --------- |
| 0,0–0,1 | 55               | 18,2      | 26,4      | 87          | 18,4      | 25,1      |
| 0,1–0,2 | 11               | 27,3      | 30,9      | 53          | 18,9      | 26,8      |
| 0,2–0,3 | 34               | 32,4      | 41,2      | 74          | 29,7      | 45,4      |
| 0,3–0,4 | 55               | 30,9      | 43,1      | 77          | 27,3      | 41,7      |
| 0,4–0,5 | 98               | 26,5      | 40,4      | 83          | 41,0      | 54,3      |
| 0,5–0,6 | 91               | 26,4      | 44,5      | 106         | 45,3      | 59,7      |
| 0,6–0,7 | 79               | 36,7      | 50,6      | 60          | 45,0      | 59,5      |
| 0,7–0,8 | 54               | 42,6      | 58,1      | 75          | 34,7      | 53,9      |
| 0,8–0,9 | 57               | 38,6      | 49,3      | 69          | 36,2      | 52,9      |
| 0,9–1,0 | 70               | 55,7      | 65,1      | 153         | 53,6      | 67,1      |

Bugünkü eşik 0,35 (ham cevap, %95 GA):

| Küme         | GiantSteps parça | ağırlıklı        | tam doğru        | GTZAN parça | ağırlıklı        | tam doğru        |
| ------------ | ---------------- | ---------------- | ---------------- | ----------- | ---------------- | ---------------- |
| güven ≥ 0,35 | 481 (%79,6)      | 49,1 (45,4–52,8) | 35,3 (31,2–39,7) | 577 (%68,9) | 58,4 (55,2–61,6) | 43,7 (39,7–47,7) |
| güven < 0,35 | 123 (%20,4)      | 36,3 (28,9–43,7) | 27,6 (19,5–35,8) | 260 (%31,1) | 33,9 (29,1–38,7) | 22,7 (17,7–27,7) |

- Güven doğrulukla **birlikte artıyor ama zayıf ve düzensiz**: en üst dilimde (0,9–1) bile tam doğru %55,7 / %53,6;
  GiantSteps'te 0,4–0,6 dilimleri 0,2–0,4'ten iyi değil. 0,35 eşiği GTZAN'da iki kümeyi hem ağırlıklı puanda hem tam
  doğruda ayırıyor (GA'lar örtüşmüyor). GiantSteps'te ağırlıklı puanda ayırıyor (45,4–52,8 ile 28,9–43,7, örtüşmüyor),
  tam doğruda ayıramıyor (31,2–39,7 ile 19,5–35,8, örtüşüyor).
- **Eşik kuralı:** hiçbir t'de ağırlıklı puan 74,6'ya ulaşmadı (GiantSteps'te en yüksek 65,1, t = 0,90, kapsama %11,6;
  GTZAN'da en yüksek 69,6, t = 0,95, kapsama %12,7). 5 katın hiçbirinde eğitimde eşik çıkmadı. Kurala göre **eşik
  önerilmez**.

### Öneri (ürüne uygulanmadı; seçici başka oturumda değişiyor)

1. **Seçicide ton ağırlığı düşürülsün** (bugün 0,12; ne kadar düşürüleceği bu ölçümle belirlenmez, seçicinin kendi
   ölçümüyle). **0'a indirilmesi önerilmez:** seçici tonu çift düzeyinde kullanıyor ve orada ton bilgi taşıyor (aşağıdaki
   tablo). Düşürme gerekçesi: parça düzeyinde tam doğru %34, en güvenli dilimde bile %56; eşik kuralı hiçbir güven
   düzeyinde "en iyi araçlar kadar güvenilir" bir alt küme bulamadı; güven iyi kalibre değil.

   **Çift düzeyi ton uyumu** (inceleme sonrası eklendi; araç `degerlendir` çıktısında): tahmini olan bütün parça
   çiftlerinde, bulunan iki ton Camelot komşusuysa etiketlerin de komşu olma oranı.

   | Set, cevap             | "Komşu" bulunan çift | gerçekten komşu | "Komşu değil" bulunan | gerçekten komşu | Taban | Kat  |
   | ---------------------- | -------------------- | --------------- | --------------------- | --------------- | ----- | ---- |
   | GiantSteps, ham        | 32 794               | %43,7           | 149 312               | %16,9           | %21,7 | 2,59 |
   | GiantSteps, gösterilen | 20 723               | %46,0           | 94 717                | %16,0           | %21,4 | 2,87 |
   | GTZAN, ham             | 66 878               | %41,7           | 282 988               | %13,6           | %18,9 | 3,08 |
   | GTZAN, gösterilen      | 32 111               | %46,6           | 134 065               | %12,3           | %18,9 | 3,80 |

   Yani "uyumlu" denen çiftlerin yarısından azı gerçekten uyumlu, ama bu oran rastgele çiftin ~2 katı ve "uyumsuz"
   denenin 2,6–3,8 katı: ton terimi zayıf ama sıfır olmayan bir sinyal. Çiftler bağımsız değildir (aynı parça birçok
   çiftte); bu oranlara GA verilmedi.

2. **Güven eşiği önerilmez:** önceden yazılı kural hiçbir t vermedi. 0,35 olduğu gibi kalır (gösterim için); yeni bir
   değer bu ölçümle gerekçelendirilemez.
3. **Ton tespitini iyileştirme ayrı iş:** önce minör→majör hatası (EDM/modal profiller, Temperley; ya da yerel pakette ton
   CNN'i). Aynı araç, aynı setler, aynı kabul (≥ 59,30) ile ölçülür; GiantSteps'e göre ayarlanırsa kabul GTZAN'da ya da
   GiantSteps MTG Key gibi ayrı bir sette verilmelidir (aşırı uyum).

Ölçülmeyenler: sahibinin kütüphanesi (Türkçe / makam şarkıları), bölüm bölüm ton, kroma ilintisiyle yumuşak puan.

## Ton v2 (12 Kasım 2026, ayrı ön kayıtla)

Reddin ardından üç aday aynı araç ve aynı protokolle, ölçümden önce yazılmış ayrı bir ön kayıtla ölçüldü:
[`v2/ON-KAYIT.md`](v2/ON-KAYIT.md), sonuç [`v2/SONUC.md`](v2/SONUC.md). GS'de madmom AllConv 73,0, Essentia bgate 68,0,
libKeyFinder 67,4: üçü de 59,30'u geçti (bu bölümün kendi yöntemi ve eşiği değişmedi). Not (13 Kasım 2026): kalibrasyon
hedefi 74,6, iki yönlü beşli sayan (mir_eval'den gevşek) kuralla yayımlanmış bir sayıdır; bu işin kuralıyla aynı düzey
≈ 1,5 puan daha düşüktür, yani hedef biraz fazla zordur (ayrıntı `v2/SONUC.md`, "Düzeltmeler" 2). Kural değiştirilmedi.
