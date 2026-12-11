# Ton füzyonu 3: EDM'yi tanıyan kapı, sonuç (11 Aralık 2026)

Ön kayıt: [`ON-KAYIT-EDM-KAPI.md`](ON-KAYIT-EDM-KAPI.md), commit **`c1e6d6b8`** (hiçbir özellik ya da puan
görülmeden). Betikler: [`edm/ozellik.py`](edm/ozellik.py) (ön kayıtla), [`edm/kosucu.py`](edm/kosucu.py) (`e22ab8c7`,
koşudan önce), [`edm/olc.py`](edm/olc.py) (`87d48e4a`, koşu sürerken, sonuç görülmeden). Eşikler
[`edm/esik.json`](edm/esik.json) test puanlarından önce commit edildi (`1e33f693`). Çıktı
[`edm/sonuclar/ozet.txt`](edm/sonuclar/ozet.txt); parça başına tür etiketi, ses özellikleri ve seslerin SHA-256'sı
`edm/sonuclar/ozellik.jsonl.gz` (yeniden üretmek: `python3 -I edm/olc.py olc`). Ses depoya girmedi; her MP3 işlenince
silindi. Ürün kodu değişmedi. Ton yöntemleri yeniden çalıştırılmadı (A, B, C önceki dosyalardan).

## 1. Kısa cevap

- **Beş kapının beşi de ön kaydın kabul kuralını geçti.** Ön kaydın seçim kuralıyla öneri: **Ka** — dosyanın tür
  etiketinde EDM varsa madmom (A), yoksa ya da etiket yoksa uzlaşı (F3). FMAK test bölümünde (gerçek karışım, %34
  Electronic) **+1,35** (+0,66…+2,04; Holm p 6·10⁻⁵), GiantSteps'te **−0,20** (−0,51…0,00).
- **Önemli şart:** Ka'nın GS sonucu "Beatport dosyaları türünü etikette taşır" varsayımına dayanır (GS önizlemeleri
  gerçekte etiketsiz; Beatport türü setin açıklamasından alındı). EDM dosyaları **etiketsizse** Ka GS'de F3'e düşer:
  −0,73 (−2,33…+0,94), kural tutmaz. Etiketsiz senaryoda da sağlam kalan aday **Kb** ("etiket yoksa madmom"): FMAK
  +0,94 (+0,35…+1,51), GS −0,20 (etiketli) / **0,00** (etiketsiz).
- **Sesten basit kural işe yaramadı:** ayar bölümünde hiçbir eşik 0,90 duyarlılığa ulaşmadı; ön kaydın yedek kuralı yalnız
  tempo bandını (115–150) bıraktı. Bu kural FMAK'ta Electronic'e %50, EDM dışına %52 "EDM" diyor (ayırmıyor); Ks'nin
  kazancı (+0,88) yalnızca parçaların yarısında uzlaşıya geçmekten geliyor.
- **Hüküm:** "EDM'de madmom, başka yerde uzlaşı" kapısı **programın elindeki tür etiketiyle** uygulanabilir. Öneri
  (Claude'un, ön kaydın seçiminden ayrı): ürüne bağlanırsa **Kb** (bilinmiyorsa madmom) — Ka'dan 0,41 puan az kazandırır
  ama etiketsiz EDM kütüphanesinde kaybettirmez; Ka'nın üstünlüğü doğrulanmamış bir varsayıma bağlı.

## 2. Denetimler (ön kayıt §6)

| Denetim                                                      | Sonuç                                                                  |
| ------------------------------------------------------------ | ---------------------------------------------------------------------- |
| 1. FMAK CRC32, GS / GSMTG MD5                                | 6 392 / 6 393 parçada tuttu; 1 FMAK parçası ffmpeg'de açılmadı (düştü) |
| 2. Her yerde A → fark 0; her yerde F3 → SONUC-TON-2 ile aynı | FMAK birincil +1,51 (+0,69…+2,34), GS −0,73 (−2,33…+0,94): birebir     |
| 3. `clean_genres` aktarımı = `tag_meta.rs` testleri          | Uyuşmazlık 0 (EDM listesi örnekleri dahil)                             |

Ayar (yalnız ayar bölümü; [`edm/esik.json`](edm/esik.json)): olumlu GSMTG 300, olumsuz FMAK ayar `birincil` 711.
En duyarlı eşik r\* = ∞, c\* = 0, k\* = 1,00 (yani yalnız tempo bandı): duyarlılık 0,787, özgüllük 0,488. GSMTG'nin
64 "EDM değil"inin tempoları 90–115 (44) ve 150–180 (20): DnB, oktav hatası, yavaş house.

## 3. Birincil ölçü

FMAK test bölümü: 4 318 parça (birincil 2 850 + elektronik 1 468), A 67,29. GS: 604 parça, A 73,05. Fark = aday − A
(eşli), %95 GA eşli bootstrap (10 000, tohum 20261113); p Wilcoxon, Holm 5 aday.

| Aday | Kural (A'yı seçer)                          | FMAK test fark (%95 GA) | Holm p   | GS fark (%95 GA)    | A seçme: FMAK EDM dışı / Electronic / GS | Hüküm |
| ---- | ------------------------------------------- | ----------------------- | -------- | ------------------- | ---------------------------------------- | ----- |
| Ka   | etiket EDM; etiket yok → F3                 | **+1,35** (+0,66…+2,04) | 6,4·10⁻⁵ | −0,20 (−0,51…0,00)  | %1,1 / %46,0 / %93,0                     | KABUL |
| Kb   | etiket EDM; etiket yok → A                  | +0,94 (+0,35…+1,51)     | 1,0·10⁻³ | −0,20 (−0,51…0,00)  | %21,8 / %68,9 / %93,0                    | KABUL |
| Ks   | ses kuralı EDM                              | +0,88 (+0,38…+1,40)     | 4,8·10⁻⁴ | −0,18 (−0,83…+0,46) | %52,4 / %50,1 / %86,3                    | KABUL |
| Kc   | etiket varsa etiket, yoksa ses              | +1,31 (+0,68…+1,94)     | 4,8·10⁻⁵ | −0,20 (−0,51…0,00)  | %12,6 / %57,1 / %93,0                    | KABUL |
| Kd   | F3 yalnız etiket "EDM değil" ve ses "değil" | +0,48 (+0,09…+0,88)     | 6,8·10⁻³ | 0,00                | %61,9 / %84,5 / %97,4                    | KABUL |

Seçim (ön kayıt §5): en büyük fark Ka; 0,30 içinde Kc (+1,31); daha basit olan **Ka**.

## 4. Bilgi (karara girmez)

- **Kâhin etiket ve üst sınır** (aynı test bölümü): K3 (FMA'nın Electronic kökü) +1,25; her yerde F3 +1,42. Ka kâhin
  etiketten bile biraz iyi: FMA'nın Electronic kökündeki parçaların yarısının dosya etiketi EDM değil (ambient, lounge vb.),
  oralarda uzlaşı kazandırıyor (SONUC-TON-2'de elektronik kümede F3 − A +0,98).
- **Dosya etiketi (FMAK test):** EDM 705, EDM değil 2 686, yok 927 (%21). Electronic kökünde 675 / 456 / 337; EDM
  dışında 30 / 2 230 / 590. Etiket "EDM" dediğinde %96 Electronic kökünde.
- **GS'nin Beatport türü:** 562 EDM, 42 EDM değil (minimal, chill-out, pop rock, hip-hop, dj-tools, reggae dub, funk r&b).
- **Kümelere göre** (FMAK test): birincil Ka +1,92, Kb +1,45, Ks +1,31, Kc +1,79, Kd +0,97; elektronik Ka +0,25, Kb −0,07,
  Ks +0,03, Kc +0,38, **Kd −0,48** (−0,97…−0,01).
- **FMAK tamamı** (ayar bölümü dahil, 5 399): Ka +1,16 (+0,54…+1,78), Kb +0,86 (+0,34…+1,39).
- **Etiketsiz GS senaryosu:** Ka −0,73 (−2,33…+0,94, kural tutmaz), Kb 0,00, Ks −0,18 (−0,83…+0,46), Kc −0,18, Kd 0,00.
- `turu-yok` kümesi (84): bütün farkların GA'sı sıfırı içeriyor.

## 5. Okuma

- Kazancın büyük kısmı EDM dışında kalıyor ve dosya etiketi EDM dışını çok iyi ayırıyor (EDM dışında yanlış "EDM" %1).
  Etiket EDM'yi kaçırdığında kaybın sınırlı olmasının nedeni: FMA'nın elektronik parçalarında uzlaşı zaten
  kaybettirmiyor; kayıp yalnız Beatport tarzı EDM'de (GS) ve orada etiket (varsayım gereği) EDM diyor.
- Asıl risk etiketsiz EDM dosyalarıdır. Ka bunlarda uzlaşıya geçer ve GS'deki kaybı geri getirir; Kb geçmez. Sahibinin
  kütüphanesinde etiketsiz dosya oranı bilinmiyor (FMAK'ta %21); Kb bu yüzden daha temkinli.
- Ses kuralı, tempo bandına indirgenince EDM'yi ayırmıyor; ızgara düzgünlüğü ve "vuruşta bas" bu prototipte GSMTG'yi
  FMAK'ın EDM dışından ayıramadı. Daha iyi bir ses tanıyıcı (davul paketinin bas davulu, ritim modelinin ızgarası) ayrı
  bir ön kayıtla ölçülebilir; bugünkü kanıtla gerek yok (Kb ses kullanmıyor).
- Ürüne bağlama için ön koşullar değişmedi: B (bgate) ürüne bağlı, C (libKeyFinder) aktarımı ayrı iş.

## 6. Sapmalar

1. **İşçi sayısı koşu ortasında değişti** (06:56 UTC): Zenodo indirmesi yavaşlayınca (parça başına 10–13 sn) 6 işçi
   durduruldu, `kosucu.py` biten parçaları bütün işçi dosyalarından okuyacak biçimde değişti, 12 işçiyle sürdürüldü.
   Yarım kalan parça yoktu (her satır parça bitince yazılır; iş klasörü temizlendi), birleştirmede çift kayıt yok
   (betik denetler). Hesap değişmedi. Koşu 05:23–07:21 UTC (≈ 2 sa), 6 saat sınırının içinde; bütün küme denendi.
2. **Ayar şartı tutmadı:** hiçbir eşik 0,90 duyarlılığa ulaşmadı; ön kaydın yedek kuralı uygulandı (en büyük duyarlılık).
   Sonuç: ses kuralı yalnız tempo bandı. Kural önceden yazılı olduğu için sapma değil, ama beklenmedik.
3. Ka'nın seçimi ön kaydın kuralıdır; Kb önerisi Claude'un sonuç görüldükten sonraki yorumudur (etiketsiz senaryo ön
   kayıtta bilgi satırı olarak tanımlıydı).
