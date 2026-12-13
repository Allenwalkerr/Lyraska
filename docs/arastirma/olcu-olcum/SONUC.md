# Sonuç: şarkının tamamında ölçü başı — 12 Aralık 2026

Ön kayıt: [`ON-KAYIT.md`](ON-KAYIT.md) (ölçümden önce commit edildi). Hesap: [`karar.py`](karar.py); şarkı başına ham
sonuçlar [`bhx-2026-12-12.jsonl.gz`](bhx-2026-12-12.jsonl.gz) (ses yok).

## Karar: H1 **kabul**

SongFormBench HarmonixSet, 200 tam şarkının hepsi ölçüldü (ölçülemeyen 0). Programdaki model (Beat This small0) ve
programın yolu (`ritim_olcum`, `LYRASKA_RITIM_MODELI`).

| Küme                                    | Şarkı | Program (düzenli ölçü) | Model (ham ölçü başları) | Fark (%95 GA)              | Model iyi / kötü |
| --------------------------------------- | ----: | ---------------------: | -----------------------: | -------------------------- | ---------------: |
| **Hepsi**                               |   200 |              **0,861** |                **0,929** | **+0,068 (+0,048…+0,090)** |          60 / 54 |
| Bilgi: ölçüsü şarkı içinde değişen      |    24 |                  0,538 |                    0,849 | +0,311 (+0,262…+0,355)     |           23 / 1 |
| Bilgi: ölçüsü sabit                     |   176 |                  0,905 |                    0,940 | +0,035 (+0,018…+0,053)     |          37 / 53 |
| Bilgi: program 4'ten farklı ölçü seçmiş |    22 |                  0,608 |                    0,843 | +0,235 (+0,152…+0,312)     |           16 / 6 |

- **Hizalama denetimi geçti:** programın vuruş F ortalaması 0,958 (≥ 0,80).
- Programın seçtiği ölçü: 4 → 178, 2 → 17, 6 → 4, 3 → 1 şarkı. Harmonix'in hemen hepsi 4/4 pop; 2 ve 6 seçimleri
  çoğunlukla yanlış (4/4 şarkıda araya giren ölçü düzenli ölçüyü kaydırınca "en çok uyuşan" ölçü 2'ye kayıyor).
- Ölçü güveni < 0,5 olan şarkı 10.
- Bilgi: eşleşen vuruşlarda işaretli ortanca zaman farkı +34 ms (program işaretten geç). GTZAN'daki M1 ölçümüyle
  karşılaştırılmadı; BHX sesinin mel'den üretilmiş olmasından gelebilir. **Doğrulanmadı**, karara girmez.
- Şarkı başına analiz 13,8 sn (bulut, ritim modeli dahil).

## Okuma

Kazancın çoğu ölçüsü değişen ve yanlış ölçü seçilen şarkılardan geliyor. Ölçüsü sabit şarkılarda model ham hâliyle
53 şarkıda programdan **kötü**: düzenli ölçü modelin tek tük kaçırdığı ya da fazladan bulduğu ölçü başlarını
düzeltiyor. Bu yüzden 2. adım modeli olduğu gibi izlemez: **parça parça düzenli ölçü** kurar (ölçü ve fazı yalnızca
model art arda birkaç ölçü boyunca başka bir düzeni gösterince değişir). 2. adımın kabulü ön kayıttaki gibi: aynı 200
şarkıda programdan ≥ +0,02 (alt uç > 0) ve GTZAN ile Ballroom'da en çok 0,005 kayıp.

## 2. adım: parça parça düzenli ölçü (13 Aralık 2026)

Yöntem ve sayılar ölçümden önce `ON-KAYIT.md`'ye yazıldı (tablo ilk yöntemin; düzeltilmiş yöntem aşağıda, sonuç aynı) (α = 0,5, β = 0,05, ε = 10⁻³; hiçbir veride ayarlanmadı).
Eski ↔ yeni program aynı şarkılarda, eşli bootstrap (`karar2.py`). Vuruşlar üç sette de bit bit aynı (yalnızca ölçü
başları değişti).

| Set              | Şarkı |  Eski |  Yeni | Fark (%95 GA)          | İyileşen / kötüleşen | Kabul                          |
| ---------------- | ----: | ----: | ----: | ---------------------- | -------------------- | ------------------------------ |
| BHX (tam şarkı)  |   200 | 0,861 | 0,920 | +0,060 (+0,042…+0,079) | 52 / 13              | ≥ +0,02, alt uç > 0: **KABUL** |
| Ballroom (30 sn) |   698 | 0,976 | 0,977 | +0,001 (+0,000…+0,002) | 6 / 1                | ≥ −0,005: **KABUL**            |
| GTZAN (30 sn)    |   992 | 0,755 | 0,755 | −0,001 (−0,006…+0,005) | 61 / 63              | ≥ −0,005: **KABUL**            |

- BHX'te yeni program modelin ham ölçü başlarına (0,929) çok yaklaştı. Ölçüsü sabit şarkılarda 0,938 (eski program
  0,905, model 0,940); ölçüsü değişenlerde 0,793 (eski 0,538, model 0,849).
- **Bilgi:** BHX'te ölçüsü şarkı içinde değişen 24 şarkının 23'ünde değişim bulundu. Etiketi sabit ölçülü 176 şarkının
  43'ünde de değişim var; bu şarkılarda F 0,749 → 0,885 (çoğu vuruş takibindeki kaymadan sonra ölçü başını yeniden
  yakalamak). Ballroom'da 7, GTZAN'da 98 şarkıda değişim.
- **Yan etki (planlayıcı):** ölçüsü şarkı içinde değişen şarkı artık "4/4 değil" sayılır, geçişi güvenli olur
  (cümle sayımı eşit aralıklı ölçü ister). BHX'te DJ'e hazır, etiketi sabit 91 şarkının 14'ü bu yüzden hizalı geçişten
  çıktı (önceden hizalanıyordu ama ölçü başları kısmen yanlıştı). **Giderildi (sonraki PR):** planlayıcı yalnızca örtüşmenin
  düştüğü ölçülerin düzenli olmasını istesin.
- Ham sonuçlar: `bhx-parcali-2026-12-13.jsonl.gz`, `ballroom-{eski,parcali}-2026-12-13.jsonl.gz`,
  `gtzan-{eski,parcali}-2026-12-13.jsonl.gz` (GTZAN'da 6 parçanın işaretinde ölçü başı yok, 1 parça okunamadı; ikisinde de dışarıda).

### Bağımsız inceleme ve düzeltilmiş yöntem

- İnceleme ilk yöntemde bir kusur buldu: modelin hiç ölçü başı işaretlemediği ≈ 100 vuruştan uzun giriş, çıkış ya da
  arada en uzun ölçü (7) yeğleniyordu (sentetik testle gösterildi). Düzeltme yeniden ölçümden önce ön kayda yazıldı:
  işaretsiz vuruş, ±16 vuruşta işaret yoksa yansız. Üç set yeniden ölçüldü: **şarkı başına sonuçlar birebir aynı**
  (BHX, Ballroom ve GTZAN'da değişen şarkı 0); bu setlerde böyle uzun işaretsiz bölüm yok. Kabul aynı.
- **Ön kayıttan sapma:** eşitlik kuralı "küçük ölçü ve erken yer" yazılmıştı; kod son vuruşta küçük ölçü ve küçük yeri
  seçer. İşaretler yeri belirlediği için eşitlik pratikte olmaz; kod yorumu düzeltildi.
- **GTZAN'da kabul ortalamaya göre** (−0,0005 ≥ −0,005; ön kayıttaki kural). Güven aralığının alt ucu (−0,0058) eşiğin
  biraz altında: "kayıp yok" istatistiksel olarak gösterilmedi, yalnızca ortalama kayıp eşiğin çok altında.
- Eski BHX sonucu (`bhx-2026-12-12.jsonl.gz`) karşılaştırmanın "eski" yanıdır. Düzeltilmiş yöntemin ham sonuçları:
  `{bhx,ballroom,gtzan}-parcali-duzeltme-2026-12-13.jsonl.gz`.
- İncelemenin öbür bulguları: planlayıcının bütün şarkıya bakması (ayrı iş, `ACIK-KONULAR` 0); arayüzdeki ölçü etiketi
  ölçü değişince "4/4, değişen"; açık harita biçiminde `downbeats` asıl kaynak (`SARKI-HARITASI.md`); ilk ölçü başından
  önceki ve sondaki yarım ölçü komşu ölçünün uzunluğuyla sayılır (belgelendi, kabul edildi).
