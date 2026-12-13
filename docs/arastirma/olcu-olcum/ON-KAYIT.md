# Ön kayıt: şarkının tamamında ölçü başı (kalite taraması 1. iş) — 12 Aralık 2026

Ölçüm sonucu görülmeden yazıldı. Soru: şarkı haritası modelin (Beat This small0) ölçü başlarını atıp **bütün şarkıya
tek düzenli ölçü** oturtuyor (`analysis/net_rhythm.rs`). GTZAN'ın 30 sn'lik parçalarında bu 0,767 → 0,755 kaybettirdi
(`ritim-olcum/README.md`); tam şarkıda araya giren 2/4 ölçü, köprü ya da duraklamadan sonra kayıp büyüyebilir. Kayıp
gerçekten büyükse ölçü şarkı içinde parça parça (bölüm bölüm) kurulur.

## Veri

- **Ses:** SongFormBench (HF `ASLP-lab/SongFormBench`, commit `acd574ecbf666be535b0d051b71936f6ec9956ec`), HarmonixSet
  kümesi, 200 şarkının hepsi (`docs/arastirma/yapi-olcum/ses_indir.py`; 22 050 Hz, SHA-256 denetimli). Ses depoya girmez.
- **İşaret:** Harmonix Set vuruş ve ölçü başları (`urinieto/harmonixset`, MIT, commit
  `64abeb509429e73d74559fb98e621dac866efea1`, `dataset/beats_and_downbeats/<id>.txt`: zaman, ölçüdeki vuruş, ölçü no).
  Eşleme: `BHX_<id>` ↔ `<id>.txt`; işareti olmayan şarkı raporda sayılır, atılmaz.
- **Hizalama denetimi:** BHX sesi Harmonix'in mel'inden üretilmiş olabilir (`yapi-olcum/SONUC.md`); işaretlerin bu sesle
  hizalı olduğu, programın **vuruş** F-ölçüsünün ortalaması ≥ 0,80 olmasıyla kabul edilir. Değilse ölçüm geçersizdir
  ve rapor bunu söyler (sonuç yorumlanmaz).

## Ölçüm

`cargo run --release --example ritim_olcum` (`LYRASKA_RITIM_MODELI` = `scripts/ritim-modeli.sh` çıktısı, programdaki model).
Şarkı başına:

- `olcu_basi_f`: programın şarkı haritasındaki ölçü başları (düzenli ölçü), ±70 ms.
- `olcu_basi_f_model`: modelin ham ölçü başları (düzenli ölçüye oturtulmadan), ±70 ms. Parça parça bir ölçünün
  ulaşabileceği **tavan yaklaşığıdır** (parça parça yol modelin ölçü başlarını izler).

Fark `model − program` şarkı üzerinden; %95 güven aralığı şarkı üzerinden bootstrap (10 000 örnek, tohum 12).

## Karar kuralı

- **H1 kabul:** ortalama fark ≥ +0,02 **ve** güven aralığının alt ucu > 0 → 2. adım: ölçüyü parça parça kuran yol
  yazılır. 2. adımın kabulü ayrıca: aynı 200 şarkıda programdan ≥ +0,02 (alt uç > 0) **ve** GTZAN ile Ballroom'da
  programın ölçü başı F'sinden en çok 0,005 düşük (kısa parçada bozmamalı).
- **H1 ret:** fark < +0,02 ya da alt uç ≤ 0 → tek düzenli ölçü kalır; madde kapanır, sayılar raporda.
- Bilgi (karar dışı): vuruş F (program ↔ model), ölçüsü şarkı içinde değişen şarkıların (işarette ölçü uzunluğu
  değişen) sayısı ve o alt kümedeki fark.

## 2. adımın yöntemi (ölçümden önce yazıldı, 12 Aralık 2026)

H1 kabul edildi (`SONUC.md`). 2. adımın yöntemi ve bütün sayıları **BHX, GTZAN ve Ballroom sonucu görülmeden** burada
sabitlendi; ölçümden sonra değiştirilmez. Değişirse yeni ön kayıt yazılır ve iki sonuç da raporlanır.

- **Model:** vuruş başına gizli durum `(ölçü m ∈ 2..7, ölçüdeki yer p ∈ 0..m)`; Viterbi ile en olası yol. Ölçü içinde
  `p → p+1` bedelsiz. Ölçü sonunda `(m, m−1) → (m', 0)`: `m' = m` bedelsiz, `m' ≠ m` bedeli `ln ε`. Başlangıç eşit.
  Ölçü başı = yolun `p = 0` olduğu vuruşlar.
- **Gözlem:** vuruşun modelce ölçü başı işaretli olup olmadığı. `p = 0`: işaretli `ln(1−α)`, işaretsiz `ln α`;
  `p ≠ 0`: işaretli `ln β`, işaretsiz `ln(1−β)`.
- **Sayılar:** `α = 0,5` (modelin kaçırdığı ölçü başları art arda gelir, ör. arada; işaretsiz vuruş zayıf kanıttır),
  `β = 0,05`, `ε = 10⁻³`. El hesabı: tek ölçülük sapmayı izlemek iki geçiş (13,8 nat), görmezden gelmek ölçü başına
  ≈ 3,6 nat; yol yalnızca ≈ 4 ölçü art arda başka düzen görünce değişir. Bu sayılar hiçbir veride ayarlanmadı.
- **Eşitlikte** küçük ölçü ve erken yer (bugünkü kural).
- **Ölçü (`meter`):** en çok vuruşu kapsayan ölçü uzunluğu; **güven:** bulunan ölçü başlarının modelinkilerle F'si
  (bugünkü tanım). Aksak yol ve modelsiz yol değişmez.
- **Kabul:** yukarıdaki kural (BHX 200'de programdan ≥ +0,02, alt uç > 0; GTZAN ve Ballroom'da ≤ 0,005 kayıp).
  Bilgi: şarkı başına ölçü değişimi sayısı (sabit ölçülü şarkılarda değişim yapılan şarkı oranı).

## 2. adımın düzeltmesi (bağımsız incelemeden sonra, yeniden ölçümden önce yazıldı, 13 Aralık 2026)

Bağımsız inceleme yukarıdaki yöntemde bir kusur buldu (sentetik testle gösterildi, ölçüm sonucundan değil): işaretsiz
vuruş ölçü başında `ln α`, başka yerde `ln(1−β)` aldığı için **hiç işaret olmayan** uzun bölümde (sessiz giriş, çıkış,
ambiyans ara) en uzun ölçü (7) yeğleniyor; ≈ 100 vuruşluk işaretsiz giriş ya da çıkış 7'lik ölçüye dönüyor. 30 sn'lik
setler bunu gösteremez; BHX'in tam şarkılarında etkilemiş olabilir. Ayrıca yukarıdaki el hesabı yanlıştı: tek ölçülük
sapmayı görmezden gelmenin bedeli ölçü başına ≈ 2,9 nat (3,6 değil); yol ≈ 5 ölçü art arda başka düzen görünce değişir.

- **Düzeltme:** işaretsiz bir vuruş, ±16 vuruş içinde modelin işaretlediği bir ölçü başı varsa kanıttır (eski
  gözlem); yoksa **yansızdır** (her durumda 0). 16, en uzun ölçünün (7) iki katından büyük ilk 4'ün katı; veride
  ayarlanmadı. Öbür her şey (α, β, ε, durumlar, eşitlik kuralı) aynı.
- **Kabul aynı** (BHX ≥ +0,02 ve alt uç > 0; GTZAN ve Ballroom ≤ 0,005 kayıp), eski programa karşı; üç set yeniden
  ölçülür. İlk yöntemin sonuçları da `SONUC.md`'de kalır (ikisi birlikte raporlanır).
