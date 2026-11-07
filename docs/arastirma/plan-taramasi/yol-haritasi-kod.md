# Plan taraması: yol haritası ↔ kod tutarlılığı (7 Kasım 2026)

Bir ajan `ROADMAP.md`, `CLAUDE.md`, `MIMARI.md`, `DOGRULAMA.md`, `ACIK-KONULAR.md`'yi kodla karşılaştırdı (yalnızca okuma;
HEAD `1df1549`). "Yapıldı" işaretli maddelerin çekirdeği kodda var; sorunlar bayat açıklamalar, belgeye girmemiş işler,
ölçülmeyen kalite hedefleri ve geride kalan DOGRULAMA/ACIK-KONULAR.

## A. Belge "yapıldı" diyor, kod farklı

1. "Altı hazır ayar" (`ROADMAP.md:249-250`): kodda 4 (`scenePreset.ts:22-55`); "Sakin deniz" yok.
2. "15+ özgün sahne" (`:188`): bugün 12 özgün sahne (+ MilkDrop); `:202` "16. sahne" bayat.
3. "MilkDrop'ta her kare parlaklık freninden geçer (≤ 1,65)" (`:207-208`): fren 24 Ekim kararıyla yalnızca güvenli modda
   (`MilkDropScene.tsx:466-468`); DOGRULAMA E10 aynı yanlış beklentiyi veriyor.
4. Gece sürüşü maddesi kendisiyle çelişiyor (`:116` "onayladı", `:119` "görüş bekleniyor").
5. "CI her push'ta" (`:24`): yalnızca `main`'e push, PR ve elle (`ci.yml:10-14`).
6. Takvim bayat (Faz 1–3 tarihleri).

## B. Kodda var, belgede yok ya da bayat

1. **Albüm modu** (#253) ROADMAP, MIMARI, DOGRULAMA'da yok; ACIK-KONULAR hâlâ "sorulacak".
2. **Ritim modeli analize bağlı**; ROADMAP `:365-369` "sırada"; MIMARI'de `rhythm_net`/"Beat This" ve `net` analiz parçası yok.
3. **Söz oturtma** tamamı kodda; ROADMAP `:242-243` üç parçayı yapılmamış gösteriyor.
4. ROADMAP'te anılmayan birleşmiş işler: WASAPI Raw (MIMARI'de de yok), ALAC 6.1/7.1, EBU çok kanal ağırlıkları, ABX gücü.
5. **Faz 6–7, 7 Kasım kararlarıyla güncel değil** (düz geçiş ürün değil, ≤ %2 tempo eşitleme, bit-perfect'te geçiş yok);
   `docs/dj/YOL-HARITASI-TASLAK.md`'ye bağlantı yok.
6. MIMARI: galeride kaldırılmış dört sahne; iş parçacıkları tablosunda klasör izleme, söz işçisi, ritim modeli yok; veri
   tablosunda `sozler/`, `kapaklar/`, `soz-paketi/`, çalma listeleri, söz zamanlamaları yok.
7. Küçükler: CLAUDE.md ağacında `tests/data/ritim-modeli/`; README denetim listesinde ritim modeli ve HLSL; sürüm
   numarası 31 Ekim'den beri 0.0.99 (~300 commit), DOGRULAMA sürüm numarasıyla yönlendiriyor.

## C. Ölçülmeyen ya da CI dışında kalan hedefler

`ROADMAP.md:16` "F-ölçüsü, 60 fps ve takılmasızlık yerel araçlarla ölçülüyor" diyor; yalnızca F-ölçüsü için doğru.

| Hedef                                                                                     | CI                                                                                 | Elle                                               | Durum                                   |
| ----------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- | -------------------------------------------------- | --------------------------------------- |
| Beat F ≥ 0,80                                                                             | Sentetik davul; model yalnızca "açılıyor mu"                                       | `ritim_olcum`: GTZAN 0,883 (model), modelsiz 0,748 | Elle; sahibinin işaretleriyle ölçülmedi |
| Senkron ±20 ms                                                                            | Dolaylı: sentetik vuruş hatası, gecikme aritmetiği, `check:scenes` söz p99 ≤ 20 ms | Gerçek aygıtla uçtan uca hiç (E1/E2 sonuçsuz)      | Aygıt gecikmesi ölçülmedi               |
| 1080p dahili GPU'da 60 fps                                                                | Yok                                                                                | Hiç; araç yok                                      | Ölçülmüyor                              |
| 1 saat sıfır takılma                                                                      | Kısa oynatıcı testleri; `ses_denemesi` 1,5 sn                                      | B7 sonuçsuz                                        | Ölçülmüyor                              |
| Ton isabeti ≥ %80                                                                         | Sentetik akorlar                                                                   | Hiç                                                | Ölçülmüyor                              |
| Süzgeç tablosu, parmak izi BER, MilkDrop gölgelendirici oranı, drop 22/38, mutasyon puanı | `#[ignore]` ya da yok                                                              | Elle                                               | CI dışında                              |

Not: sahibinin bilgisayarının (Ryzen 7 7435HS) dahili GPU'su olup olmadığı doğrulanmadı; "dahili GPU'da 60 fps" hedefi o
makinede bu tanımla ölçülemeyebilir.

## D. Kural ↔ denetim boşlukları

1. MIMARI "elle hatırlanacak kural yok" diyor; denetimsiz kurallar: `commands.rs` ince kalır (örnek `commands.rs:976-990`),
   "görseller ses yolundan veri çekmez", "yalnızca o parçanın sürümü artar", renkler yalnızca `:root`'tan
   (`LyricSky.tsx:251`, `ArtistGrid.tsx:31-34`), kalite hedefleri.
2. **`ses_yolu_bellek_ayirmaz` albüm kazancı dalını kapsamıyor** (`render.rs:413-596`, `album_gains` boş; `normalize.rs:262-270, 374`);
   CLAUDE.md "ses yoluna eklenen her işlem bu testin kapsamına alınır".
3. "Panic yok" dizin taşmasını kapsamıyor: `indexing_slicing` açılmamış, `clippy.toml`'daki test istisnası ölü.
4. MIMARI kural tablosunda olmayan ama denetimi olanlar: albüm kapsamı, Raw kararı, ritim modeli SHA-256/tract, model girdisinin
   Python'la aynılığı, ALAC kanal sırası, klasör izleme.
5. MIMARI'de anılan 55 Rust testinin hepsi var ve konusuna uyuyor (ikisi sınama değil, elle ölçüm).

## E. DOGRULAMA ve ACIK-KONULAR

- DOGRULAMA: kendisiyle çelişen ve bayat yerler (`:7-8`/`:655`, `:14`, `:3`); E10 fren yanılgısı; B6 ❌ (5 Kasım vızıltı)
  tabloda yok; kapanan maddeler yalnızca A0, A2, D1 (+ genel ✅'ler); maddesi olmayan özellikler: kütüphane sayfaları,
  "Kendi resmin" sahnesi, söz yapıştırma/düzenleme, söz paketi ve otomatik oturtma, albüm modu, ışığa duyarlılık uyarısı,
  MilkDrop kırmızı freni.
- ACIK-KONULAR: albüm modu bitti; DJ maddesine `docs/dj/` bağlantısı ve süren işler; "Sözü internette ara" ve söz ayarları
  DOGRULAMA'da yok; A16, B17, D13, E11–E13 sonuçları listede yok; "yanlış aksak" maddesi modelli/modelsiz yolu ayırmıyor;
  `test-kalitesi/README.md:67-68` bayat.
