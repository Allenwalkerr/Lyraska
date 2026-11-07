# Plan taraması: 31 Ekim – 5 Kasım 2026 dönemi

Bir ajan taradı (yalnızca okuma; 7 Kasım). Araştırmaların bir kısmı dönem dışında yazılmış (sahneler-v2 24 Ekim, söz
hizalama 30 Ekim, genel tarama ve kaynak ayrıştırma 6 Kasım); hepsi bugüne kadar izlendi. `README.md`'deki maddeler
tekrarlanmadı.

## A. Uyulmamış ya da eksik kalan planlar

| #   | Ne                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Bugün ne yapılmalı                                                                                                                  |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| A1  | **Denetim 3 §5.2 yapılmadı**, belge yalnızca silinebilecek `origin/ccr-a69bd749-djgi3v` dalında (`donem-20-29-ekim.md` A1 ile aynı). Kodda açık: **D1-05/ARY-05** `peq.rs:297-299` (`Preamp:` toplanmıyor; `Channel:` bölümleri ayrılmıyor — denetim "L +6 / R +6 → her kanal +12 dB" ölçmüştü); **D1-02** sürüklerken ölçek her karede yeniden hesaplanıyor (`ParametricEq.tsx:207-210, 282`); **D1-03** tekerlek grafiğin her yerinde Q'yu değiştiriyor (`ParametricEq.tsx:242-251`); **ARY-18** tanımsız `var(--glass)`. ARY-04/07/08, DSP-07 doğrulanmadı | Belgeyi `main`'e al; önce D1-05 (sesi yanlış kılıyor), her biri önce düşen testle                                                   |
| A2  | **Köy işi yeniden ölçümü (Y1) modelsiz yapılırdı:** `examples/koy_isi.rs` ritim modelini yüklemiyor (model yolu yalnızca `lib.rs:108`'de kuruluyor; `ritim_olcum.rs:49`'daki `LYRASKA_RITIM_MODELI` koy_isi'nde yok). Ayrıca **ölçü güveninin tanımı değişti** (eski: pencere uyuşması `structure.rs:281-288`; yeni: modelin ölçü başlarıyla F-uyuşması `net_rhythm.rs:1-7`), eşik ikisinde 0,5: "%52 → ≤ %25" iki farklı ölçüyü karşılaştırır                                                                                                                | `koy_isi`'ne model kipi; çıktıya hangi yolun kullanıldığını yaz; iki tanımı ayrı raporla; Y1'e `tempo-dogrular.csv` karşılaştırması |
| A3  | **Söz "oturmadı" hükmü fazla temkinli; düzeltme önerisi sentezden düştü:** köy işinde 43 şarkının 9'unda yanlış alarm; tarama-1 #4 (ROC-AUC ≥ 0,90; 9/43 → ≤ 3/43) ve tarama-2 Ö-S4 önerdi, SENTEZ §5'e girmedi; eşikler değişmedi (`lyrics_align.rs:34-36`); Mad Love'da aynı hüküm                                                                                                                                                                                                                                                                          | `koy-isi/soz-satirlari.csv` ile bulutta, ses olmadan yeniden ayar                                                                   |
| A4  | **Türkçe 5–10 şarkılık söz denemesinin DOGRULAMA maddesi yok** (denetim "PR 6'dan önce madde eklenir" dedi); deneme 31 Ekim'den beri her devirde bekliyor; Ö-S3 (Türkçe set, PCO ≥ %85) yapılmadı                                                                                                                                                                                                                                                                                                                                                             | Adım adım madde; sonuçları set olarak sakla                                                                                         |
| A5  | **Söz ürün planından düşenler:** satır satır −/+ düzeltme ve anında yeniden hizalama; ilerleme yüzdesi; modeli resmî kontrol noktasından kendimiz çevirip karmayı sabitleme                                                                                                                                                                                                                                                                                                                                                                                   | ACIK-KONULAR'a; Mad Love ile birlikte                                                                                               |
| A6  | **Işığa duyarlılık önerileri düştü:** Ö-F2 (WCAG 2.2 u′v′ kırmızı; `flashGuardMath.ts:105-107` hâlâ eski formül), Ö-F3 (durağan desen sınaması), Ö-F4 (PEAT ile dış doğrulama), BT.1702 sürümsüz anılıyor                                                                                                                                                                                                                                                                                                                                                     | Ö-F3 yalnızca test; Ö-F2 sahibine (güvenli modu yalnızca sıkılaştırır)                                                              |
| A7  | **Sentez ölçütleri yumuşattı ya da attı:** Ö-S1 "1,33 → ≤ 0,40 sn" → "belirgin düşer"; Ö-T1 "GiantSteps w ≥ 0,65" → "taban çizgisinin üstü"; Ö-R3 (hedefi bir sete bağla) yok; Ö-U2 (akıllı geçiş ön koşulu: ölçü başı F ≥ 0,70, ölçü güveni ≥ 0,5) ROADMAP'te sayısız; Ö-T2 veri hijyeni yalnızca sentetik setlerde; Ö-T3 (30 şarkılık altın set) yok                                                                                                                                                                                                        | Ölçütleri SENTEZ ve ROADMAP'e sayıyla geri yaz                                                                                      |
| A8  | **Bayat belgeler:** `sahneler-v2/README.md` hâlâ Işık Ustası'nı ilk sahne öneriyor (sahibi "sıkıcı" deyip kaldırdı); DOGRULAMA G1 usePlayer testi "her seferinde düşüyor" (5 Kasım'da sahte saatle çözüldü); koy-isi ve tempo README'lerinde "ritim modeli artık birincil yol" notu yok                                                                                                                                                                                                                                                                       | Tek belge PR'ı                                                                                                                      |

## B. Sessizce düşen "sıradaki adım"lar

- **B2** "Bu bilgisayarda programı çalıştır, WASAPI/ses_denemesi, sahnelerin akıcılığı; sonuçlar DOGRULAMA G": G'de yalnızca
  G1–G2; 5 Kasım bit-perfect sonucu yazılmadı.
- **B3** "Işık tüneli" eşiği sınırda (sapma 0,0096–0,0118, eşik 0,01; dört denemenin birinde düşüyordu;
  `check-scenes.mjs:847`); sonra anılmadı.
- **B4** Olaylı özel modda konum ~10 ms erken olabilir; USB DAC yolu ölçülemedi; senkron ölçümüne bağlanmadı.
- **B5** Köy işinin izlenmeyen bulguları: polka "boom-chick" 2×, gerçek sesli olumlu test yok, eşik payı 0,04,
  `!drums_between` önerisi, "Dubstep 128" için sahibinden şarkı adı; model birincil yol olduğundan bu kurallar yalnızca
  model yokken çalışır (`net_rhythm.rs:13-15`) — yazılmadı.
- **B6–B8** (düşük): söz modeli belleği için f16; tract'a `movq` hata kaydı; hata avı "denetlenmeyen şüpheler"; WebGPU
  çelişkisi (tarama-1 "yokla", Ö-G4 "geçme"); AutoEq hazır listesi kararı; ABX'te Clopper–Pearson aralığı; analiz süresi
  ve duraklatma görünürlüğü (Ö-U3).

## C. Sahibinin uygulanmamış kararları

- **C1 "Söz zamanlaması arka planda, düşük öncelik"** (30 Ekim): söz modeli çekirdeklerin yarısıyla (≤ 4) ve normal
  işletim sistemi önceliğiyle çalışıyor (`lyrics_model.rs:54-56`); denetim "1 iş parçacığı + `THREAD_MODE_BACKGROUND`"
  demişti. Ritim modelinde 7 Kasım'da 1 çekirdeğe indirildi, sözde yapılmadı.
- **C2** "Yeni modelde önce VNNI'siz işlemcide ölç": ritim modeline uygulanmadı (`README.md` A3).
- **C3** "Sahneler v2 yeni bir fikirle sahibine sorularak başlar": belge reddedilmiş fikri öneriyor (A8).

## D. Uyulmuş olanlar (özet)

Windows söz hızı (ölçüt önce yazıldı, uyuşma %98,96); emisyon önbelleği, söz işi, iş parçacığı ve pakette bağımsız
inceleme; denetimin dört zorunlu parçası kodda; hata avı 24/24; ses motoru RTS-03, D1-01, DSP-01/02/03, RTS-01, #56; eşit
nabız ve üç vuruşta iki; 4 çekirdek kuralı; mevcut test değişikliklerinde sahibinin onayı (31 Ekim, 1 ve 5 Kasım);
bit-perfect vızıltısı ölçülerek düzeltildi; SENTEZ #1, #2, #8 ve ABX gücü.
