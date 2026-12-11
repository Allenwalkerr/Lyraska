# Ton füzyonu 2: EDM dışı yeni sette sonuç (11 Aralık 2026)

Ön kayıt: [`ON-KAYIT-TON-2.md`](ON-KAYIT-TON-2.md), commit **`e1adfdf4`** (birincil kümede hiçbir sonuç görülmeden).
Betikler ayrı commit'lerde: [`ton2/fmak_kosucu.py`](ton2/fmak_kosucu.py) (`c98c0802`, koşudan önce),
[`ton2/fmak_olc.py`](ton2/fmak_olc.py) (`711d3a72`, birincil koşu sürerken, sonuç görülmeden). Çıktı
[`ton2/sonuclar/ozet.txt`](ton2/sonuclar/ozet.txt); parça başına sonuçlar ve seslerin SHA-256'sı
`ton2/sonuclar/*.jsonl.gz` (yeniden üretmek: `python3 -I ton2/fmak_olc.py olc`). Ses ve model dosyası depoya girmedi;
her MP3 işlenince silindi. Ürün kodu değişmedi.

## 1. Kısa cevap

- **Set: FMAK** (Free Music Archive'ın ton etiketleri, etiket v1; FMA'nın tür ağacında Electronic kökü olmayan
  **3 564** parça; 3 561'i ölçüldü). madmom, bgate ve libKeyFinder'ın eğitim / ayar verisinde yok (ön kayıt §1).
- **Uzlaşı (F3) bu yeni EDM dışı sette de madmom'u geçiyor: +1,51 puan** (+0,69…+2,34; Holm p 9,3·10⁻⁵). Çoğunluk oyu (F1)
  +1,35. GTZAN'daki sinyal (+4,04) yeni sette **daha küçük ama gerçek**.
- **Kural hükmü:** F1 ve F3 **red** (GiantSteps şartı tutmuyor, alt sınır −2,28 / −2,33; bu ölçümden önce biliniyordu).
  F4 **red** (−0,06). **K3 "türe göre kapı" (EDM etiketliyse madmom, değilse uzlaşı): DAYANIKLI KABUL.**
- **Kabulün sınırı (açıkça):** K3'ün GiantSteps şartı **tanımı gereği** tutar (GS'deki her parça EDM sayılır → K3 = A,
  fark tam 0). Bu ölçüm K3'ün EDM dışındaki kazancını kanıtlar; EDM'yi doğru tanıyıp tanımadığını sınamaz. Üründe tür
  etiketi yanlış ya da boşsa EDM parçası uzlaşıya düşer; orada GS'deki −0,73 kaybı beklenir.

## 2. Denetimler (ön kayıt §7)

| Denetim                                                    | Sonuç                                                                                                                                                  |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1. MP3'ün CRC32'si arşivin merkezi diziniyle aynı; SHA-256 | Bütün indirilen parçalarda tuttu; SHA-256 eksik 0 (`fmak-*-ses.jsonl.gz`)                                                                              |
| 2. A'nın 24 olasılığının argmax'ı = A'nın tonu             | Uyuşmazlık 0 (üç kümede)                                                                                                                               |
| 3. Dosyadaki `puan` = mir_eval'in yeniden hesabı           | Uyuşmazlık 0                                                                                                                                           |
| 4. `fuzyon_olc.py`'nin işlevleriyle GS F1, F3, F4          | −0,75 (−2,28…+0,83), −0,73 (−2,33…+0,94), +0,30 (−0,60…+1,27): önceki SONUC'la birebir                                                                 |
| 5. A, FMAKv2 etiketleriyle (bilgi; S-KEY Tablo II: 73,1)   | 5 484 / 5 489 parçada **71,10**. S-KEY'den 2,0 düşük; S-KEY madmom'u GS'de de 71,0 bulmuştu (biz 73,05): uygulama farkı yönleri tutarsız, açıklanamadı |

Düşen parçalar (ön kayıt §2, sınır %2): birincil 3 (2'sini Essentia açamadı, 1'inde indirme sunucudan beklenenden uzun
yanıt döndü) = %0,08; elektronik 2 (indirme); türsüz 0.

## 3. Birincil küme (FMAK, Electronic kökü yok, 3 561 parça, etiket v1)

| Yöntem           | MIREX | Tam doğru | Camelot |
| ---------------- | :---: | :-------: | :-----: |
| A madmom (taban) | 66,03 |   60,2    |  77,9   |
| B Essentia bgate | 65,88 |   60,0    |  77,1   |
| C libKeyFinder   | 60,74 |   51,9    |  73,7   |

Fark = aday − A (eşli, parça başına MIREX); %95 GA eşli bootstrap (10 000, tohum 20261113); p Wilcoxon, Holm 4 aday.

| Aday | FMAK fark (%95 GA)      | Kazanan / kaybeden |  Holm p  | Tam / Camelot | GS fark (%95 GA)        | GTZAN fark (bilgi)  | Hüküm               |
| ---- | ----------------------- | :----------------: | :------: | :-----------: | ----------------------- | ------------------- | ------------------- |
| F1   | **+1,35** (+0,60…+2,10) |      200/147       | 4,4·10⁻⁴ |  61,6 / 78,1  | −0,75 (**−2,28**…+0,83) | +2,86 (+1,06…+4,71) | red (GS)            |
| F3   | **+1,51** (+0,69…+2,34) |      242/201       | 9,3·10⁻⁵ |  61,2 / 77,8  | −0,73 (**−2,33**…+0,94) | +4,04 (+1,95…+6,15) | red (GS)            |
| F4   | −0,06 (−0,56…+0,47)     |       78/120       |   0,97   |  59,1 / 77,5  | +0,30 (−0,60…+1,27)     | +0,82 (−0,08…+1,80) | red (FMAK)          |
| K3   | **+1,51** (+0,69…+2,34) |      242/201       | 9,3·10⁻⁵ |  61,2 / 77,8  | 0,00 (tanımı gereği)    | +4,04 (= F3)        | **dayanıklı kabul** |

Tek kabul K3 olduğu için ön kaydın seçim sırası gerekmedi.

### Tanılar (bilgi)

- Hata ilintisi (tam doğru, Yule Q): A–B **0,933**, A–C 0,805, B–C 0,879. A ile B burada da çok benzer yanılıyor (GS'deki
  gibi); C daha bağımsız. A'nın yanıldığı 1 416 parçanın 412'sinde B ya da C doğru. Kâhin üst sınırı 76,57 (A 66,03).
- Hatalar GTZAN'dakinden (A–C 0,47) daha ilintili; kazancın GTZAN'dan küçük çıkması bununla uyumlu.

### Duyarlılık (bilgi, karara girmez; F3 − A)

| Alt küme                                               | Parça | A     | F3 − A (%95 GA)     |
| ------------------------------------------------------ | :---: | ----- | ------------------- |
| FMAKv2 etiketleri                                      | 3 561 | 70,70 | +1,29 (+0,47…+2,12) |
| v1 ≠ v2 parçalar çıkınca                               | 3 390 | 69,33 | +1,55 (+0,68…+2,42) |
| Classical kökü çıkınca (madmom'un klasik verisi riski) | 3 395 | 65,90 | +1,55 (+0,69…+2,42) |
| Tek köklü parçalar                                     | 1 788 | 65,73 | +1,49 (+0,30…+2,70) |

Kök başına (çok köklü parça her kökünde; çoğu tek başına anlamsız): Rock +1,94 (1 832), Folk +1,28 (1 120), Pop +1,27
(946), Experimental +3,16 (361), Instrumental +4,57 (300), International +1,77 (248), Hip-Hop +3,01 (206), Classical +0,72
(166), Country +3,06 (144), Jazz −1,56 (128), Blues +1,76 (85), Soul-RnB −3,62 (69), Old-Time / Historic −11,43 (35),
Spoken +2,00 (35), Easy Listening −8,18 (22). Kazanç büyük köklerin hepsinde artı yönde; küçük köklerde eksiler var.

### Elektronik küme (bilgi; 1 839 parça; K3 burada = A)

A 69,36, B 65,60, C 65,60. F1 − A +0,20 (−0,99…+1,36), **F3 − A +0,98** (−0,24…+2,20), F4 − A +0,23. Yani FMA'nın
elektronik etiketli parçalarında uzlaşı kaybettirmiyor; kayıp yalnız Beatport tarzı EDM'de (GiantSteps, −0,73) görüldü.
Kapı bu parçalarda belki küçük bir kazançtan vazgeçiyor (anlamsız).

## 4. Okuma

- GTZAN'daki sinyal, madmom'un görmediği, tür etiketli, 4 kat büyük bir EDM dışı sette **tekrarlandı** (+1,51; GTZAN'da
  +4,04). Kural önceden yazıldığı gibi uygulandı: tek başına uzlaşı GiantSteps yüzünden red, kapılı uzlaşı kabul.
- K3'ün kabulü "EDM'de madmom, başka yerde uzlaşı" tasarımının **EDM dışı yarısını** kanıtlar. Ürüne bağlanırsa asıl soru
  EDM'nin nasıl tanınacağıdır (dosyanın tür etiketi, ya da tını vektöründen EDM olasılığı); o tanıyıcının doğruluğu
  ayrıca ölçülmelidir: yanlış "EDM değil" kararı GS'deki kaybı (−0,73) getirir, yanlış "EDM" kararı yalnız kazançtan
  vazgeçirir.
- Ön koşullar FUZYON-DENETIMI §7'deki gibi aynen sürüyor: B (bgate) ve C'nin (libKeyFinder) saf Rust aktarımı.

## 5. Sapmalar

1. **Konteyner yeniden başladı** (birincil koşu sürerken, ≈ 00:45 UTC): dört işçi parça ortasında durdu. Her işçide, ses
   kaydı (`ses` satırı) yazılmamış yarım parçaların yöntem satırları (toplam 3 satır) silindi; ham dosyaların yedeği
   tutuldu; aynı kodla, biten parçaları atlayarak sürdürüldü. Yarım parçalar baştan işlendi. Süre kuralı etkilenmedi:
   birincil koşu ilk başlangıçtan (00:05:43 UTC) 2 saat sonra (02:05) bitti, 5 saat sınırının içinde; bütün küme
   denendi, önek kuralı gerekmedi.
2. **Ön kayıt dışı bilgi (bakılınca eklendi):** FMAKv2'nin değiştirdiği 171 birincil parçada v2 etiketi **madmom'un
   tahminiyle 166'sında aynı** (v1 ile 0'ında); B ile 140, C ile 112. v2'nin değişiklikleri A'ya doğru yanlı görünüyor
   (nasıl yapıldığı yazılı değil). Bu, v1'i birincil seçmenin (ön kayıt §1) doğru olduğunu gösterir ve tutarlılık 5'teki
   farkın bir kısmını açıklayabilir; karara girmez.
3. Türsüz kümenin 3 parçası ön kayıttan önce boru hattı denemesinde işlenmişti; bilgi koşusunda aynı kodla yeniden
   işlendi (deneme sonuçları kullanılmadı).
