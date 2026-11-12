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
    kuralı (yalnızca yukarı beşli) MIREX 2015 wiki tanımıyla aynıdır ve Korzeniowski–Widmer 2018 de mir_eval kullanır.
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
