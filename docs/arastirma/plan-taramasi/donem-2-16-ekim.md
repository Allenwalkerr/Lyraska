# Plan taraması: 2–16 Ekim 2026 dönemi

Bir ajan taradı (yalnızca okuma; 7 Kasım). Depo sığ klon; CLAUDE.md ve ROADMAP'in 2 ve 16 Ekim hâlleri ile issue durumları
GitHub'dan okundu (açık issue: 4). `README.md`'deki maddeler tekrarlanmadı.

## A. Uyulmamış ya da eksik kalan planlar

| #   | Ne                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | Bugün ne yapılmalı                                                                                                                                                                                                                      |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A1  | **Faz 1 ve 2, kalite hedefleri ölçülmeden "bitti" sayıldı** (CLAUDE.md 2 Ekim'den beri "kalite hedefleri ölçülebilir testlere bağlanır"): 60 fps ölçülmedi (`2026-10-08.md:249`), gerçek müzikte F ≥ 0,80 ölçülmedi (sonra GTZAN'da Lyraska'nın kendi takipçisi 0,748), 1 saat takılmasızlık (B7) ve aygıtta ±20 ms (E1/E2) sonuçsuz; Faz 2'nin ton ≥ %80 ve aksak isabeti ölçülmeden işaretlendi. `ROADMAP.md:16-17` "60 fps ve takılmasızlık `examples/` ile ölçülüyor" diyor: yanlış, araç yok (`ses_denemesi` ~10 sn) | ROADMAP'e "ölçülmedi, Faz 8'e devredildi" notu, `:16-17` düzeltmesi; ton ve aksak karnesi; fps ve 1 saat aracı. Sahibinin işlemcisinin dahili GPU'su doğrulanmalı                                                                       |
| A2  | **Doğrulama haftası madde madde sonuç alınmadan kapandı:** B2, B4, D3, B7, D2, E1–E5 hiç raporlanmadı; `DOGRULAMA.md:7` hâlâ "yeni özellik eklenmez" diyor (`:655` ile çelişki)                                                                                                                                                                                                                                                                                                                                           | `DOGRULAMA.md:7` güncelle; ölçülebilenleri (B4 tık, B7 1 saat, D2 fps, B2) sahibinin bilgisayarındaki oturum ölçsün; öznel olanları sahibine sor                                                                                        |
| A3  | **DENETIM.md §7'nin 6. adımı yapılmadı** ("sahibin cihazında ölçülecekler"): **K2** (analiz BLOB'ları, `library_status` süresi; "ölçülmeden indeks eklenmesin") ölçülmedi; **U2** boşluksuz olmayan geçiş arayüzün 250 ms yoklamasına bağlı (`usePlayer.ts:28, 118-122, 276-291`), Rust olay göndermiyor, `backgroundThrottling` ayarı yok: küçültülmüş pencerede 1–60 sn sessizlik olası; **U7** kütüphane yoklaması uçuştaki isteği izlemiyor. U2 ve U7 hiçbir listeye girmedi                                          | U2 (bit-perfect'te geçiş yok kararıyla önemlendi) sahibinin bilgisayarında küçültülmüş pencereyle dene; çekirdek sıradakini kendi açsın ya da olay bildirsin. K2 köy işi kütüphanesinde ölç, sonra `EXPLAIN QUERY PLAN` testiyle indeks |
| A4  | **Veritas R2 bağımsız tekrarı belgeye işlenmedi:** "kâhin bağlam +0,00 bit" fazla kesin bulundu (KSG +0,01…+0,16 bit); `VERITAS.md:566, 657` ve `ROADMAP.md:169` nitelemesiz; öneri 3 (sahibinin kayıpsız arşiviyle doğrulama) yapılmadı                                                                                                                                                                                                                                                                                  | `VERITAS.md` 8.5'e "bağımsız tekrar" bölümü; üç yeri nitele (kararı değiştirmez)                                                                                                                                                        |
| A5  | **Senkron ölçümünde bilinen sapma** (insanlar metronomda 20–50 ms önden basar; `estimateAudioDelay` ham ortanca, `sync.ts:39-62`); IAudioClock ile ±20 ms'yi ölçülebilir kılma planı düştü                                                                                                                                                                                                                                                                                                                                | Faz 8 senkron ölçümü nesnel yöntemle (mikrofon/loopback); tıklamalı kalibrasyonun sapması ölçülsün                                                                                                                                      |
| A6  | **"Görseller duyulanı gösterir" yarım:** kulaklık düzeltmesi ve crossfeed spektruma yansımıyor (`visuals.rs:173-210`); VU EQ'dan önce (`visuals.rs:70`)                                                                                                                                                                                                                                                                                                                                                                   | Kulaklık eğrisini `visual_eq_offsets`'e ekle; VU için karar yaz                                                                                                                                                                         |
| A7  | "Her alan ayrı PR" kararından sapma (#83 üç işi birleştirdi; düşük)                                                                                                                                                                                                                                                                                                                                                                                                                                                       | BILGI §2'ye ders                                                                                                                                                                                                                        |

## B. Sessizce düşen "sıradaki adım" ve açık sorular

- **GitHub issue'ları:** #25 "müzikler garip geliyor" bir aydır sahibine yeniden sorulmadı; #27 ID3v1'de ROADMAP ("onaylandı"),
  BILGI ("sahibine kalır") ve GitHub (açık) çelişiyor; #26'nın gövdesi bayat (parametrik EQ ve EBU yapıldı; kalan: hazır
  kulaklık listesi, kulaklık düzeltmesinin görsellere yansıması, VU); #56 fiilen kapandı (#212), GitHub'da açık.
- **Hazır AutoEq kulaklık listesi:** araştırma "gömmek gereksiz" dedi, ROADMAP ve #26 bekliyor gösteriyor; 7 Kasım lisans
  kararıyla sahibine yeniden sorulmalı.
- **"Şarkı haritası N / M" sayacı hiç tamamlanmıyor:** açılamayan dosya sayacı eksik bırakıyor (`background.rs:504`),
  `analysisPending` hep true, oturum boyunca 3 sn'de bir `library_status` (`useLibrary.ts:27, 169-174`); K2 ve U7 ile büyük
  kütüphanede yük. Bekleyenden "açılamayanlar" düşülmeli.
- **Analiz önbelleğinin gerçek boyutu** hiç ölçülmedi (tahmin ~1 KB/sn; sahibi "çok büyük kütüphanem var"); sahibinin
  bilgisayarında tek komutla ölçülür.
- "Önbelleği temizle"/kütüphane dışı kayıtları budama yok; "Doğruluğu ölç" önbellekten yararlanmıyor (`evaluate.rs:89-91`);
  "kütüphane yokken de bırakılanı çal" yapılmadı (konu büyük ölçüde kalktı).
- **Ton ve ölçü güveni eşiklerinin gerçek şarkıda gözden geçirilmesi** (16 Ekim): korkulan oldu (339/656), eşikler
  değişmedi (`structure.rs:124` 0,5; `musicalKey.ts:45` 0,35); Y1'den sonra yeniden değerlendir.
- Kulaklık profilinde tasarım seçimi arayüzde yok (bilinçli olabilir; "kalıcı karar" diye yazılmalı); Windows uzamsal ses
  ve WebGPU fikir havuzunda bekliyor; otoyolun güvenli moddaki parlama payı doğrulanamadı; Faz 2'de sahibinin onayı yok,
  Gece sürüşü çelişkisi; `ISARETLEME.md:8` "alt panel" bayat.

## C. Sahibinin kararları

Büyük ölçüde uygulanıyor (eşitleme varsayılan açık, bit-perfect varsayılan kapalı; parçalı analiz sürümleri; drop güveni
her yerde; varsayılan sahne gece göğü; ABX; MMCSS). Sapmalar: "her alan ayrı PR"; hazır AutoEq listesi kararı beş haftadır
asılı; "ses kalitesi gerçekten mükemmel olsun" isteğinin kabulü #25 kapanmadı.

## D. Uyulmuş olanlar (özet)

Hatalarda önce düşen test (#1–#33 denetimleri); mimari güvenceler sahibinin sırasıyla; ton ve aksak ölçü 14 Ekim planına
uydu (yalnızca kalite ölçütleri eksik); crossfeed bağlama planı tam; DENETIM §7'nin 1–5 ve 7. adımları; Veritas dürüst
raporlandı; lisans kaydı tutuldu; dönemin test değişiklikleri o tarihteki kurala uygun.
