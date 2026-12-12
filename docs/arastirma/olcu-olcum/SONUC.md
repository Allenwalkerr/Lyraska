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
