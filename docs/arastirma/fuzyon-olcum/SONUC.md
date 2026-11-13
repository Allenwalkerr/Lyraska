# Füzyon denetimi: sonuç (13 Kasım 2026)

Ön kayıt: [`ON-KAYIT.md`](ON-KAYIT.md), commit **`937f690`** (hiçbir birleşim hesaplanmadan push edildi). Bu belge ondan
sonra yazıldı; yöntem, adaylar, ızgaralar ve eşikler değişmedi. Betik [`fuzyon_olc.py`](fuzyon_olc.py), çıktılar
[`sonuclar/ton.txt`](sonuclar/ton.txt), [`sonuclar/ritim.txt`](sonuclar/ritim.txt), [`sonuclar/tini.txt`](sonuclar/tini.txt)
(yeniden üretmek: `python3 -I fuzyon_olc.py ton|ritim|tini`; Python 3.13, numpy 2.5.3, scipy 1.18.1, mir_eval 0.8.2).
Ses ya da model indirilmedi; yalnızca depodaki parça başına sonuçlar kullanıldı.

**Tek sapma (araç hatası, yöntem değil):** tını betiğinin ilk koşusu vektörü olmayan satırda (`jazz.00054`, bölmesi
"yok") durdu; o satırlar atlanacak biçimde düzeltildi (ön kayıttaki gibi 442 / 197 / 290 kaldı).

## 1. Ton (karar veren ölçüm)

Denetimler: 604 + 837 parçanın hepsi bütün dosyalarda var, etiketler aynı; A'nın olasılık vektörünün argmax'ı her
parçada A'nın tonu (uyuşmazlık 0). Tek yöntemlerin puanları ton v2'yle birebir (A 73,05 / 69,73; B 68,00 / 69,21).

### Hata ilintisi (füzyonun işe yarama koşulu)

| Çift | GS: Yule Q | GS: κ | GTZAN: Yule Q | GTZAN: κ |
| ---- | :--------: | :---: | :-----------: | :------: |
| A–B  |   0,931    | 0,647 |     0,775     |  0,461   |
| A–C  |   0,903    | 0,596 |     0,466     |  0,228   |
| A–D  |   0,634    | 0,223 |     0,530     |  0,218   |
| B–C  |   0,897    | 0,614 |     0,639     |  0,336   |

- **GS'de A, B, C aynı parçalarda yanılıyor** (Q 0,90–0,93): A'nın yanıldığı 194 parçanın yalnız 55'inde B, C ya da D
  doğru. B ile C de birbirine çok benziyor (Q 0,90): ikisi aynı yanlışı söyleyince oy A'nın doğrusunu eziyor.
- **GTZAN'da hatalar çok daha bağımsız** (A–C Q 0,47): A'nın yanıldığı 301 parçanın 160'ında başka biri doğru.
- Kâhin üst sınırı (parça başına en iyi bileşen; ulaşılamaz tavan): GS 81,6 (A 73,1), GTZAN 87,0 (A 69,7).

### Aile 1: Ton paketi kurulu (taban A = madmom)

Parametreli adaylarda GS sütunu yalnız GTZAN'da, GTZAN sütunu yalnız GS'de ayarlandı. Fark = aday − A, MIREX puanı
(mir_eval), parantezde eşli bootstrap %95 GA; p Wilcoxon, Holm 7 aday.

| Aday                    | GS fark             | GS tam / Camelot | GS Holm p | GTZAN fark                 | GTZAN Holm p | Karar |
| ----------------------- | ------------------- | :--------------: | :-------: | -------------------------- | :----------: | ----- |
| A (taban)               | 73,05               |   67,9 / 82,9    |           | 69,73                      |              |       |
| F1 çoğunluk A, B, C     | −0,75 (−2,28…+0,83) |   66,2 / 82,9    |     1     | **+2,86** (+1,06…+4,71)    |  **0,0075**  | red   |
| F2 çoğunluk A, B, C, D  | −0,91 (−2,55…+0,70) |   65,7 / 83,4    |     1     | +1,92 (+0,02…+3,84)        |    0,119     | red   |
| F3 uzlaşı (en az kayıp) | −0,73 (−2,33…+0,94) |   65,6 / 83,3    |     1     | **+4,04** (+1,95…+6,15)    |  **0,0003**  | red   |
| F4 A'nın en az kaybı    | +0,30 (−0,60…+1,27) |   67,9 / 82,9    |     1     | +0,82 (−0,08…+1,80)        |    0,332     | red   |
| F5 naif Bayes           | −1,49 (−3,69…+0,63) |   64,9 / 82,9    |     1     | +2,70 (+0,24…+5,11)        |    0,087     | red   |
| F6 kapı (A < t → B)     | −1,19 (t = 0,50)    |   66,6 / 82,3    |   0,85    | 0,00 (GS'de t = 0 seçildi) |      1       | red   |
| F7 yığma (19 ağırlık)   | −1,51 (−3,21…+0,13) |   65,9 / 82,1    |   0,85    | +0,97 (−0,85…+2,74)        |    0,463     | red   |

**Hüküm (önceden yazılı kural): hiçbir aday kabul almadı.** Kuralın (a) şartı (GS'de ≥ +1,0) hiçbirinde tutmadı; F4
dışındakiler GS'de A'nın altında. F4 iki sette de küçük artı veriyor (+0,30 / +0,82; tam doğru ve Camelot aynı), eşiğin
altında ve anlamsız.

### Aile 2: Ton paketi kurulu değil (taban B = Essentia bgate)

| Aday                | GS fark             | GTZAN fark          | Karar |
| ------------------- | ------------------- | ------------------- | ----- |
| G1 çoğunluk B, C, D | −0,50 (−2,12…+1,19) | −1,95 (−3,69…−0,29) | red   |
| G2 uzlaşı           | −0,60 (−2,53…+1,42) | −4,15 (−6,34…−1,98) | red   |
| G3 naif Bayes       | +0,02 (−1,94…+2,05) | −1,06 (−3,11…+1,02) | red   |
| G4 yığma            | +0,46 (−1,13…+2,09) | −1,58 (−3,76…+0,61) | red   |
| G5 kapı (B < t → C) | +0,48 (t = 0,80)    | −0,72 (t = 0,85)    | red   |

**Hüküm: hiçbiri kabul almadı.** C ve D, B'den belirgin zayıf (GTZAN'da C 61,0, D 50,8); zayıf bileşenler güçlüyü
düzeltmiyor, bozuyor.

### Keşif ve bilgi (karara girmez)

- F8 (A, B, C, D, edma, edmm çoğunluk): GS −2,37 (−4,27…−0,48), GTZAN +2,38 (+0,10…+4,65). Aynı desen.
- Set içi 5 katlı çapraz doğrulama: GS F5 72,0 / F6 72,8 / F7 72,1 (hepsi A'nın 73,05'inin altında); GTZAN F7 **74,05**,
  F5 72,2. Yani set içinde ayarlanan yığma GTZAN'da A'yı +4,3 geçiyor, ama GS'de ayarlanınca GTZAN'a taşınmıyor (+0,97).

### Okuma

- **Füzyonun kazancı alana bağlı.** EDM'de (GS) madmom açık ara en iyi ve öbürleri onunla aynı yerlerde yanılıyor:
  birleştirmenin düzeltecek yeri yok, oy onu bozuyor. EDM dışında (GTZAN) hatalar daha bağımsız ve parametresiz uzlaşı
  (F3) madmom'u **+4,0 puan** geçiyor (Holm sonrası anlamlı, tam doğru +2,9, Camelot +3,2).
- Ön kayıtta GS birincil olduğu için bu bir **kabul değildir** ve sonradan kabule çevrilmez. Ama sahibinin kütüphanesi EDM
  değil; GTZAN sinyali ölçmeye değer: yeni, EDM dışı, etiketli bir sette (ne A'nın ne B'nin eğitiminde olmayan) F3, F1 ve
  F4 için yeni ön kayıt (öneri [`../FUZYON-DENETIMI.md`](../FUZYON-DENETIMI.md) §5).
- **Sağlamlık** (ön kayıt dışı, bağımsız incelemeden sonra; `fuzyon_olc.py saglamlik`,
  [`sonuclar/ton-saglamlik.txt`](sonuclar/ton-saglamlik.txt)): tekrar ve bozuk parçalar çıkınca (769) +3,94
  (+1,74…+6,16); blues çıkınca +3,03 (p 0,002); türe göre blues +11,6, disco +9,1, metal +6,6, country −3,5, hiphop −4,0.
  madmom GTZAN'ı eğitimde görmedi (Korzeniowski–Widmer 2018 §3; ayrıntı denetim raporu §5).

## 2. Ritim (tanı ve keşif; karar yok)

GTZAN, 989 parça (ortak 999; gerçek tempo yok ya da dosyalar arasında > 0,5 BPM farklı: 10). ACC1'in yeniden hesabı
dosyalardaki `acc1` ile her parçada aynı (uyuşmazlık 0).

| Sistem                    | Vuruş F | ACC1  |
| ------------------------- | :-----: | :---: |
| R0 Lyraska modelsiz (DP)  |  0,750  | 0,673 |
| R1 Lyraska modelli (ürün) |  0,883  | 0,827 |
| Beat This small0          |  0,883  | 0,812 |
| Beat This final0          |  0,888  | 0,822 |

| Çift          | Kâhin F (parça başına en iyisi) | F ≥ 0,9 Yule Q | ACC1: ikisi de yanlış | ACC1 Yule Q |
| ------------- | :-----------------------------: | :------------: | :-------------------: | :---------: |
| R0–R1         |              0,904              |     0,843      |      120 (%12,1)      |    0,754    |
| small0–final0 |              0,902              |     0,987      |      140 (%14,2)      |    0,970    |
| R1–final0     |              0,903              |     0,986      |      130 (%13,1)      |    0,963    |

- **İki model neredeyse aynı yerlerde yanılıyor** (Q 0,99): small0 + final0 harmanının tavanı 0,902 (final0 0,888).
- DP ile model daha bağımsız (Q 0,84), ama DP çok zayıf: parça başına kusursuz seçicinin bile tavanı +0,021 F.
- Tempo keşfi: T1 = {R0, R1, final0} tempolarının ortancası ACC1 0,827 → **0,838** (+21 / −10 parça, McNemar p 0,071);
  ACC2 0,944 → 0,947. Bedeli final0'ı da çalıştırmak. T2 (R1, yoksa R0) = R1 (denetim).
- Vuruş düzeyinde füzyon (çoklu ajan, MMA seçimi) vuruş zamanları saklanmadığı için ölçülemedi.

## 3. Tını (bilgi; test kümesi S3b'de görülmüştü)

Yeniden üretim tuttu: Python aktarımı CLAP k = 9, 251/290 (%86,6); PANNs k = 7, 226/290 (%77,9) — S3b'yle birebir.

| Aday                        | k   | Test isabeti      | CLAP'e karşı (+/−) | McNemar p |
| --------------------------- | --- | ----------------- | :----------------: | :-------: |
| CLAP (S3b'nin seçtiği)      | 9   | %86,6 (251/290)   |                    |           |
| H1 birleştirme CLAP + PANNs | 7   | %86,6 (82,4–90,3) |      +5 / −5       |     1     |
| H2 geç füzyon               | 9   | %83,1 (78,6–87,2) |      +6 / −16      |   0,053   |

Harmanlama kazanç vermiyor; S3b'nin "yerel paket ve harman önerilmez" hükmüyle uyumlu. (Bu set görüldüğü için hüküm
bilgi düzeyinde; S3b'nin önerdiği sızıntısız ölçümde gerekirse yeniden denenir.)

## 4. Ölçülemeyenler

- Ton: sahibinin kütüphanesi (etiket yok), GSMTG (A ve B'nin eğitim verisi), bölüm bölüm ton.
- Ritim: vuruş zamanı düzeyinde birleşim (zamanlar saklanmadı); ölçü başında birleşim (modelin ölçü başları ile düzenli
  ölçü arasında seçim) için parça başına iki F var ama karar kuralı yazılmadı, bakılmadı.
- Tını: EffNet ve MERT vektörleri depoda yok (yeniden çıkarım gerekir); sızıntısız veri yok.
- Davul: ayrı oturumda sürüyor (`-davul-fuzyon`); parça başına sayımlar `davul-olcum/sonuclar/*/sonuc.json`'da var ama
  vuruş zamanları yok, vuruş düzeyinde birleşim oradan hesaplanamaz.
