# Füzyon denetimi: ön kayıt (13 Kasım 2026)

Bu belge **hiçbir füzyon sonucu hesaplanmadan** yazıldı ve ayrı commit'le push edildi. Sonuç [`SONUC.md`](SONUC.md)'ye
sonra yazılır; buradaki yöntem, adaylar, ızgaralar, eşikler ve kurallar sonradan değiştirilmez. Sapma olursa sonuç
belgesinde "sapma" diye yazılır. Ürün koduna dokunulmaz; ses ve model dosyası indirilmez, depoya girmez.

Kullanılan yalnızca depoda **zaten duran** parça başına ham sonuçlardır. Tek tek yöntemlerin puanları önceden
yayımlandı ve biliniyor (ton v2, ritim karnesi, S3b); birleşimlerin hiçbiri hesaplanmadı. Hata ilintisi tanıları da
(aşağıda "Tanılar") bu commit'ten sonra hesaplanır.

Ortam: Python 3.13, numpy 2.5.3, scipy 1.18.1, mir_eval 0.8.2 (`pip install mir_eval==0.8.2`). Tohum 20261113.

## 1. Ton (karar veren ölçüm)

### Veri

| Kod | Yöntem                       | GiantSteps (604)                                | GTZAN (837)                        | Güven alanı                      |
| --- | ---------------------------- | ----------------------------------------------- | ---------------------------------- | -------------------------------- |
| A   | madmom AllConv (Ton paketi)  | `ton-olcum/v2/sonuclar/giantsteps-madmom.jsonl` | `…/gtzan-madmom.jsonl`             | `olasilik` (24 softmax), `guven` |
| B   | Essentia bgate               | `…/giantsteps-essentia-bgate.jsonl`             | `…/gtzan-essentia-bgate.jsonl`     | `guven` (Essentia strength)      |
| C   | libKeyFinder                 | `…/giantsteps-keyfinder.jsonl`                  | `…/gtzan-keyfinder.jsonl`          | `guven` (kosinüs farkı)          |
| D   | Lyraska `key.rs` (bugün)     | `ton-olcum/giantsteps-2026-11-12.jsonl`         | `ton-olcum/gtzan-2026-11-12.jsonl` | `guven`                          |
| E1  | Essentia edma (yalnız keşif) | `…/giantsteps-essentia-edma.jsonl`              | `…/gtzan-essentia-edma.jsonl`      | –                                |
| E2  | Essentia edmm (yalnız keşif) | `…/giantsteps-essentia-edmm.jsonl`              | `…/gtzan-essentia-edmm.jsonl`      | –                                |

- Parçalar `parca` alanıyla eşlenir; her parçada bütün dosyaların `etiket`'i aynı olmalı, değilse betik durur.
- A'nın `olasilik` sırası madmom'unkidir (La'dan başlayarak 12 majör, sonra 12 minör: indeks i < 12 → tonik (9 + i) mod 12
  majör; i ≥ 12 → tonik (9 + i − 12) mod 12 minör). Betik her parçada argmax'ın A'nın `tahmin`'i olduğunu denetler
  (eşitlikte uyuşmazlık sayılır ve yazılır). Olasılıklar 6 basamağa yuvarlanmış; log alınırken 1·10⁻⁶ eklenir.
- **Ürünün Ton paketi = A:** Rust yolu ton v2'yle GS'de 604/604, GTZAN'da 836/837 aynı ton
  ([`../ton-olcum/v2/PAKET-SONUC.md`](../ton-olcum/v2/PAKET-SONUC.md)); bu yüzden A'nın dosyası kullanılır.
- MTG (GSMTG) kullanılmaz: A'nın eğitim verisi ve B'nin profillerinin kaynağı (sızıntı).

### Ölçüt

MIREX ağırlıklı puan, `mir_eval.key.weighted_score(etiket, tahmin)` (yalnızca yukarı beşli 0,5), parça ortalaması × 100.
Ek: tam doğru oranı; Camelot komşuluğu (aynı ton, iki yönlü beşli, göreli; ürünün `is_hit` tanımı).

### İlişki sınıfı

Bir tahmin ŷ'nin aday ton k'ye göre sınıfı `rel(ŷ, k)`: **aynı**; **yukarı beşli** (aynı kip, ŷ = k + 7); **aşağı beşli**
(aynı kip, ŷ = k + 5); **göreli** (k majörse ŷ = k + 9 minör, k minörse ŷ = k + 3 majör); **paralel** (aynı tonik, öbür
kip); **başka** (kalan 19 ton).

### Aileler ve adaylar

**Aile 1 — Ton paketi kurulu (taban A).** Bileşenler A, B, C, D.

| Aday | Tanım                                                                                                                                                                                                                                                                                                                                                 | Parametre           |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------- |
| F1   | Çoğunluk oyu A, B, C: en az ikisi aynı tonu diyorsa o ton, yoksa A.                                                                                                                                                                                                                                                                                   | yok                 |
| F2   | Çoğunluk oyu A, B, C, D: en çok oyu alan ton; eşitlikte A'nın tonu eşitlerin içindeyse A, değilse sıra B, C, D.                                                                                                                                                                                                                                       | yok                 |
| F3   | Uzlaşı (Camelot/MIREX farkında oy, en küçük beklenen kayıp): e = argmax_e Σ_{m∈{A,B,C}} weighted_score(ŷ_m, e) (her yöntemin tahmini "olası gerçek" sayılır; e 24 tonun hepsi). Eşitlikte A, B, C'nin tahmini sırasıyla, sonra küçük indeks.                                                                                                          | yok                 |
| F4   | A'nın kendi olasılığıyla en küçük beklenen kayıp (füzyon değil, çözme): e = argmax_e Σ_l p_A(l) · weighted_score(l, e). Eşitlikte A'nın argmax'ı.                                                                                                                                                                                                     | yok                 |
| F5   | Naif Bayes: P(k) ∝ p_A(k) · Π_{m∈{B,C,D}} q_m(rel(ŷ_m, k), b_m) / n(rel), n(rel) sınıftaki ton sayısı (aynı, beşliler, göreli, paralel 1'er; başka 19). q_m: ayar kümesinde gerçek etikete göre ilişki sınıfı sıklığı; güven ayar kümesinin ortancasında ikiye bölünür (b_m ∈ {alt, üst}); Laplace +1 (6 sınıf). Eşitlikte A.                         | q (ayar kümesinden) |
| F6   | Kapı: p_A(argmax) < t ise B'nin tonu, değilse A. t ∈ {0; 0,05; …; 0,60}; ayar kümesinde MIREX puanını en büyük yapan, eşitlikte küçük t.                                                                                                                                                                                                              | t                   |
| F7   | Yığma (koşullu logit, 24 aday ton üstünde softmax): s(k) = w₀·ln(p_A(k) + 10⁻⁶) + Σ_{m∈{B,C,D}} Σ_{r∈5 sınıf (başka hariç)} w_{m,r}·[rel(ŷ_m, k) = r] + Σ_m v_m·[ŷ_m = k]·z_m (z_m: ayar kümesinin ortalaması ve sapmasıyla standartlaştırılmış güven). 19 ağırlık; amaç NLL + ½·λ·‖w‖², λ = 1 (sabit), L-BFGS, sıfırdan. Tahmin argmax, eşitlikte A. | 19 ağırlık          |

**Aile 2 — Ton paketi kurulu değil (taban B; ürünün paketsiz yolunun hedefi, B'nin Rust aktarımı yapılınca).** Bileşenler B, C, D.

| Aday | Tanım                                                                                                               | Parametre |
| ---- | ------------------------------------------------------------------------------------------------------------------- | --------- |
| G1   | Çoğunluk oyu B, C, D; yoksa B.                                                                                      | yok       |
| G2   | F3'ün aynısı B, C, D ile; eşitlikte B, C, D sırası.                                                                 | yok       |
| G3   | F5'in aynısı, p_A yerine düz önsel (1/24), m ∈ {B, C, D}; eşitlikte B.                                              | q         |
| G4   | F7'nin aynısı, w₀ terimi yok (18 ağırlık); eşitlikte B.                                                             | 18        |
| G5   | Kapı: B'nin güveni < t ise C'nin tonu, değilse B. t ∈ {0; 0,05; …; 0,95}; ayar kümesinde en iyi, eşitlikte küçük t. | t         |

**Keşif (karara girmez):** F8 = A, B, C, D, E1, E2 çoğunluk oyu (eşitlikte F2'deki gibi A önce).

### Sızıntısız ayar: çapraz set

- Parametresiz adaylar (F1–F4, F8, G1, G2) iki sette doğrudan ölçülür.
- Parametreli adaylar (F5–F7, G3–G5): **GS sonucu yalnızca GTZAN'da ayarlanmış** modelle, **GTZAN sonucu yalnızca GS'de
  ayarlanmış** modelle hesaplanır. Ölçülen setin hiçbir bilgisi ayara girmez.
- Bilgi (karara girmez): her setin kendi içinde 5 katlı çapraz doğrulama (rastgele kat, tohum 20261113).

### Karar kuralı

Fark = aday − taban, parça başına MIREX puanı farkının ortalaması × 100 (eşli, aynı parçalar).

- **KABUL (aile 1):** (a) GS'de fark ≥ **+1,00** puan (nokta tahmini; A 73,05); (b) GTZAN'da fark ≥ **0,00** (nokta;
  "gerilemez"); (c) ürün koşulu: GS'de tam doğru ve Camelot komşuluğu A'nınkinden en çok 1,0 puan düşük.
- **Dayanıklı kabul:** KABUL + GS'de eşli bootstrap %95 GA'sının alt sınırı > 0 + Wilcoxon (iki yönlü, sıfır farklar
  atılır) p'si aile içinde **Holm** düzeltmesiyle < 0,05 (aile 1: 7 aday, aile 2: 5 aday). GTZAN'ın Holm'u bilgi olarak.
- **Aile 2:** aynı kural, taban B (GS 68,00), adaylar G1–G5.
- Birden çok kabul çıkarsa öneri: önce dayanıklı olanlar; içlerinde GS farkı en büyük olan; 0,5 puandan yakınsa daha az
  parametreli / daha az bileşenli olan.
- Eşli bootstrap: 10 000 tekrar, tohum 20261113, yüzdelik %95 aralık. Puanlar her zaman etiket ve tahminden mir_eval ile
  yeniden hesaplanır (dosyadaki `puan` alanına güvenilmez).
- Kabul çıkmazsa sonuç "füzyon bu verilerle kazanç vermiyor" diye yazılır; ızgara ya da aday sonradan eklenip kabule
  çevrilmez (yeni aday ancak yeni ön kayıtla ve yeni veriyle).

### Tanılar (bilgi; füzyonun işe yarama koşulu)

İki sette, A, B, C, D'nin her çifti için: ikisi de doğru / yalnız biri / ikisi de yanlış (tam doğru), Yule'un Q'su ve
Cohen'in κ'sı (doğru/yanlış üzerinden); "A yanlışken B, C ya da D'nin doğru olduğu" parça sayısı; **kâhin üst sınırı**
(parça başına bileşenlerin en yüksek puanı; ulaşılamaz tavan, yalnız tanı). Aile 2 için aynısı B, C, D ile.

## 2. Ritim (yalnız tanı ve keşif; karar yok)

Vuruş zamanları saklanmadığı için **vuruş düzeyinde füzyon (ör. çoklu ajan, MMA seçimi) bu verilerle ölçülemez**;
burada yalnız tanı ve tempo düzeyinde keşif.

- Veri (GTZAN, `ritim-olcum/`): `gtzan-lyraska-2026-11-06.jsonl` (modelsiz DP, "R0"), `gtzan-lyraska-modelli-2026-11-07.jsonl`
  (ürünün modelli yolu, "R1"), `gtzan-beatthis-small0-2026-11-06.jsonl`, `gtzan-beatthis-final0-2026-11-06.jsonl` (Python).
  `sarki` ile eşlenir; `gercek_bpm`'i olmayan ya da dosyalarda farklı olan parça atılır ve sayılır.
- ACC1: |bpm/gerçek − 1| ≤ 0,04 (dosyalardaki `acc1` ile her parçada aynı olduğu önce denetlenir; tempo yoksa yanlış).
  ACC2: aynı, bpm × {1, 2, ½, 3, ⅓} için.
- Tanı: R0–R1 ve small0–final0 çiftlerinde vuruş F'si için parça başına kâhin ortalaması (max), F ≥ 0,9 doğru/yanlış
  üzerinden Yule Q; ACC1 için ikisi de yanlış oranı ve Yule Q.
- Keşif (karar yok): **T1** tempo = {R0, R1, final0} tempolarının ortancası (eksik tempo atılır; ikisi kalırsa R1'in);
  **T2** = {R0, R1} — R1 yoksa R0, varsa R1 (bugünkü ürün davranışının alt sınırı, denetim). ACC1/ACC2 ve R1'e karşı
  McNemar kesin testi (bilgi).

## 3. Tını (yalnız bilgi; test kümesi S3b'de görüldü, kabule çevrilmez)

S3b sonucu ([`../tini-olcum/S3B-SONUC.md`](../tini-olcum/S3B-SONUC.md)) harmanlamayı "yeni veriyle ön kayıtla" diye
erteledi; bu ölçüm o kuralı **değiştirmez**: sonuç yalnız "harmanlama ölçmeye değer mi" sorusuna bilgi verir.

- Veri: `tini-olcum/gtzan-clap-2026-11-13.jsonl.gz`, `gtzan-panns-2026-11-13.jsonl.gz` (`bolme` alanı fault-filtered).
- Protokol `tini_olcum degerlendir` A'nın aynısı (README "Değerlendirme"): başvuru kümesinin ortalama/sapmasıyla
  z-puanı, Öklid, k-NN çoğunluk oyu (eşitlikte en yakın komşusu daha yakın olan; tam eşitlikte kararlı sıra), k ∈ {1, 3,
  5, 7, 9, 11, 15, 21} doğrulamada seçilir (eşitlikte küçük k), son ölçüm başvuru = eğitim + doğrulama, test 290.
- **Önce yeniden üretim denetimi:** Python aktarımı CLAP için k = 9 ve 251/290, PANNs için k = 7 ve 226/290 vermeli;
  vermezse füzyon hesaplanmaz ve neden yazılır.
- Adaylar: **H1** birleştirme: iki z-puanlı vektör, her blok 1/√boyut ile çarpılıp yan yana (bloklar eşit ağırlıklı).
  **H2** geç füzyon: iki Öklid uzaklığı, her biri başvuru kümesi içi uzaklıkların ortancasına bölünüp toplanır.
  Ölçüt: test isabeti, %95 bootstrap GA, CLAP'e karşı McNemar kesin. Karar yok.

## 4. Diğer alanlar

Davul füzyonu ayrı oturumda sürüyor (dal `-davul-fuzyon`); burada ölçülmez, yalnız tabloya "sürüyor" diye girer.
Yapı, drop, aksak ölçü, söz hizalama ve kaynak ayrıştırmada ikinci bir ölçülmüş yöntemin parça başına sonucu depoda
yok: yeni ölçüm gerekir, burada yalnız literatür ve maliyet yazılır.

## 5. Betik

[`fuzyon_olc.py`](fuzyon_olc.py) (bu ön kayıttan sonra yazılır): `python3 -I fuzyon_olc.py ton|ritim|tini`; çıktılar
`sonuclar/` altına metin olarak.
