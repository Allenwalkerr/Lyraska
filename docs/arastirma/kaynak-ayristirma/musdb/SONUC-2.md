# MUSDB18-HQ, ikinci tur: ara sonuç (16 / 50 şarkı) — 10 Aralık 2026

**Bu bir ara sonuçtur, kesin hüküm değildir.** Proje sahibi ölçümü 16. şarkıdan sonra durdurdu ("şimdilik yeter, bu
verilerle hareket et; benim bilgisayarımdan yine bakacağız"). Ön kayıttaki ([`ON-KAYIT-2.md`](ON-KAYIT-2.md)) set
50 şarkı ya da 10 saatlik süre sınırıydı; ölçüm yaklaşık 4,3 saatte, sahibinin kararıyla durdu.

## Sapmalar

- **Set:** ön kayıttaki sıradan ilk 16 şarkı (AM Contra … Girls Under Glass). Durma, sahibinin kararıyla; sonuçlara
  bakılarak verilmedi (sonuçlar durduktan sonra hesaplandı). 16 şarkıyla istatistik zayıftır.
- **Kesit:** ön kayıttaki gibi, şarkı başına ortadan 30 sn (tam şarkı değil).

Şarkı başına satırlar: [`harman-2026-12-10.jsonl`](harman-2026-12-10.jsonl). Tablolar `harman_analiz.py`'nin
çıktısıdır (değiştirilmeden).

## Sayılar (BSS Eval v4 SDR, dB; şarkılar arası ortanca / ortalama)

| Aday                      | Vokal         | Davul         | Bas          | Diğer       | 4 kök ortalaması |
| ------------------------- | ------------- | ------------- | ------------ | ----------- | ---------------- |
| A HTDemucs (şu anki)      | 10,35 / 9,34  | 9,96 / 8,60   | 10,02 / 8,96 | 6,30 / 6,00 | 8,18 / 8,22      |
| B SCNet XL IHF            | 13,04 / 12,52 | 11,22 / 11,04 | 8,38 / 7,83  | 7,64 / 7,11 | 9,79 / 9,62      |
| C BS-RoFormer             | 13,03 / 12,50 | 11,15 / 10,72 | 8,24 / 8,59  | 7,28 / 7,55 | 9,18 / 9,84      |
| D Harman ortalama (A+B+C) | 12,93 / 12,26 | 11,11 / 10,93 | 8,93 / 8,81  | 7,79 / 7,48 | 9,75 / 9,87      |
| E Kök başına en iyi (LOO) | 12,91 / 12,38 | 11,22 / 11,04 | 7,04 / 6,82  | 7,17 / 6,76 | 8,88 / 9,25      |
| D2 Harman B+C (bilgi)     | 13,41 / 12,96 | 11,37 / 11,31 | 7,97 / 8,32  | 7,86 / 7,57 | 9,63 / 10,04     |
| E\* Kâhin seçimi (bilgi)  | 13,04 / 12,52 | 11,22 / 11,04 | 10,02 / 8,96 | 7,28 / 7,55 | 9,46 / 10,02     |

### Ön kayıt kuralıyla (16 şarkıda)

- **4 kök ortalaması:** SCNet XL IHF (B − A +1,40 dB, GA +0,42…+2,12, Holm p 0,023) ve BS-RoFormer (C − A +1,62 dB,
  GA +1,13…+2,13, Holm p 0,0002) HTDemucs'tan **iyi**. Tek model şampiyonu S = BS-RoFormer. Harmanlar ondan iyi
  **gösterilemedi** (D − C +0,03 dB; E − C −0,59 dB).
- **Davul:** B − A +2,44 dB, C − A +2,12 dB (ikisi de iyi, Holm p 0,0002). Şampiyon SCNet XL IHF; harman ondan iyi
  gösterilemedi.
- **Bas:** iki yeni model de basta HTDemucs'tan kötü (ortalama 7,83 ve 8,59, HTDemucs 8,96); kâhin seçimi basta
  HTDemucs'u seçiyor. Bilgi; kurala girmez.

### Tutarlılık denetimleri

- **T1 tutmadı:** B ve C'nin global SDR'si ZFTurbo'nun yayımladığı tam şarkı sayılarından bir kökte 1 dB'den fazla
  uzak (B'de bas 7,46'ya karşı 9,23; C'de bas 8,07'ye karşı 8,48, vokal +1,4), ve B > C sırası bu 16 şarkıda ters
  (9,63'e karşı 9,69). Olası nedenler: 30 sn kesit, 50 yerine 16 şarkı. Neden aranmadı; sonuç bu yüzden **işaretli**.
- **T2:** HTDemucs'un kesit ortancası 7 Kasım tam şarkı ortancasına davul, bas ve diğerde ±1 dB içinde; vokalde
  +1,03 (sınırda tutmaz). Düzenek bozulmamış görünüyor; kesit etkisi vokalde büyük.

## Süre (CPU, 4 iş parçacığı, nice 19; 30 sn kesit başına)

HTDemucs ~69 sn, SCNet XL IHF ~456 sn, BS-RoFormer ~269 sn (ortanca). Yeni modeller HTDemucs'tan 4–7 kat yavaş.

## Ne anlama geliyor (geçici)

Görünen yön: yeni modeller vokal, davul ve "diğer"de HTDemucs'tan açıkça iyi, basta değil. Davul için en iyi aday
SCNet XL IHF. Kesin karar için ölçüm kalan 34 şarkıyla (tercihen tam şarkıyla, sahibinin bilgisayarında GPU'yla)
tamamlanmalı. Kaldığı yerden sürer: `harman_set.sh` biten şarkıları atlar.
