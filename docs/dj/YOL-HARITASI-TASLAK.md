# Akıllı Geçiş ve Otomatik DJ — bağımsız yol haritası (taslak, 7 Kasım 2026)

> **Güncelleme (11 Kasım 2026).** Bu belge 7 Kasım taslağıdır; P1–P5, F1, S1 ve S2 sonradan yapıldı (güncel durum `ROADMAP.md` Faz 6–7 ve `ACIK-KONULAR.md`). §2'deki "P1 çalışma kopyasında, incelenmedi", §3.1'deki "B1 sürüyor, `veri/` boş" ve §9'daki "İlk 10 PR" sırası artık geçmişte kaldı.

> Bağımsız planlamacı (Fable modeli) yazdı; oturumu yöneten Claude görüşünü vermedi. Oturum yöneticisinin
> denetiminde bir hesap hatası düzeltildi (germesiz hizalı geçişte tempo farkı eşiği %0,3 değil ~%0,03; §3.7, §8).
> Görev kitabının Aşama E'sindeki kesin yol haritası (`YOL-HARITASI-DJ.md`) B ve C sonuçlarından sonra yazılır.

Yazan: bağımsız planlamacı ajan (Fable). Koordinatörün görüşü verilmedi. Depo `main` @ `07dc04b` ve
"Akıllı geçiş parça 1" çalışma kopyası (`.claude/worktrees/agent-ac1b98033d408283b`) okundu.

**Kanıt işaretleri** (her önemli cümlede):

- **(D)** depoda doğruladım (dosya adıyla) · **(K)** dış kaynakta doğruladım (bu oturumda web) ·
  **(H)** bu planda elle hesapladım, betikle doğrulanmadı · **(V)** varsayım: doğrulayamadım, sınanmalı.

---

## 0. Tek sayfalık özet

1. **Önce ölç, sonra geçiş yap.** Görev kitabı ölçüm protokolünü (Aşama D) en sona koyuyor; ama Faz 6 kodu zaten
   yazılmaya başlandı (parça 1 çalışma kopyasında) **(D)**. Bu yüzden ilk iş bir **geçiş ölçüm aracı**: iki şarkı +
   geçiş planı → gerçek kodla çevrimdışı çizilen çıktı → vuruş farkı (ms), bas çakışması, LUFS sıçraması, tepe, tık.
   Her sonraki parça bu araçla kabul edilir; Faz 7'nin "çalmadan önce dinleyen DJ" (T7) de aynı aracın arka planda
   çalışan hâlidir.
2. **Izgara 2.0 ön koşuldur**, ama göründüğünden ucuz: Beat This'in 20 ms'lik kare adımı doğrusal uydurmayla
   tempoyu 10⁻⁵ hassasiyetle verir; 60 sn'lik örtüşmede kayma < 1 ms **(H, §3.3)**. Asıl risk oktav/faz hatası,
   değişken tempo ve `bpm`'in 0,1'e yuvarlanması (60 sn'de 47 ms) **(D)**. Yani iş "daha iyi model" değil,
   "uydurma + güven + yuvarlamayı kaldırma".
3. **DJ araştırmasının kalanı iki makineye bölünür:** B1 (Raveform sayıları, ses yok) bulutta sürüyor; B2 (ses
   indirme, 20 DJ) yalnızca sahibinin bilgisayarında (yt-dlp, disk, oturum ömrü). Aşama C'nin tezleri B1'den sonra
   yazılır, B2 bitince güncellenir; B2 Faz 6'yı **bloke etmez**, yalnızca varsayılanları (geçiş uzunluğu, tempo
   sınırı, bas takası anı) sayıyla değiştirir.
4. **Faz 6 sırası:** parça 1 (eşit güçlü geçiş; inceleme + PR) → ölçüm aracı → ızgara 2.0 → parça 2 (cümle hizalı,
   germesiz; küçük varispeed sahibinin onayıyla) → bas takası → parça 3 (zaman germe; Signalsmith önce) → yankı /
   süzgeç stilleri → Görsel Yönetmen. Her biri ayrı PR dizisi, her biri ölçüm aracıyla kabul.
5. **Faz 7 sırası:** özellik kartı (kütüphane çapında tablo) → tını/stil benzerliği (ölçülerek) → sessiz seçici
   (ses yoluna dokunmaz; sentetik kütüphane testleri) → geçiş planını `set_next`'e bağlama → arka plan ön denetim
   (T7) → arayüz (sahibinin görsel onayıyla) → sahibinin kör tercih testi.
6. **"En iyi" iddiasının dürüst sınırı:** dinleyici bir kişi (sahibi). "İnsan DJ'den ayırt edilemez" (H0) bu
   koşulda sınanamaz; sınanabilir olan **"basit geçişe karşı kör tercih"** ve **"elle seçmiş gibi" oranı**dır.
   Hedefler §1'de.

---

## 1. Hedef: "en iyi otomatik geçiş/DJ" ölçülebilir olarak ne demek

Dört katman; her katmanın sayısı, aracı ve nerede ölçüldüğü:

| Katman                | Ölçüt                                                                                                                                                             | Hedef                                                                                                                                                                                                                              | Araç / yer                                                                                                                                                                                                   |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **M1 Izgara**         | Eşleşen vuruşların zaman hatası: ortanca ve %95 (ms); ızgara uydurma artığı (ms); 60 sn kayma (ms)                                                                | Sentetik DAW ızgaralı sette kayma ≤ 2 ms/60 sn; GTZAN'da ortanca hata raporlanır (taban çizgisi). **12 Kasım: ortanca 11,0 ms, model 4,6 ms erken**                                                                                | `ritim_olcum` genişletilir (ms hatası eklenir); bulut                                                                                                                                                        |
| **M1b Izgara güveni** | "DJ'e hazır" bayrağı (sabit tempo, artık < eşik, ölçü güveni ≥ 0,5) iyi/kötü ızgarayı ayırıyor mu                                                                 | GTZAN'da bayrağın vuruş F ≥ 0,9 olanları seçme AUC ≥ 0,8; sahibinin 656 şarkısında oran raporlanır. **12 Kasım: bayrak 0,654 (< 0,7), sürekli artık 0,806; eşik seçimi (5 kat CV): kesinlik 0,906 < 0,92, kabul değil, eşik aynı** | `ritim_olcum`, `koy_isi`; bulut + sahibinin bilgisayarı                                                                                                                                                      |
| **M2 Geçiş (nesnel)** | Örtüşme boyunca iki kaynağın vuruş farkı (en büyük ve %95, ms); bas (20–120 Hz) çakışma; kısa süreli LUFS sıçraması; dBTP; süreksizlik (tık)                      | Vuruş farkı %95 ≤ 10 ms (ROADMAP); bas çakışmasında toplam ≤ en yüksek tek kaynak + 1 dB; LUFS sıçraması ≤ 1 LU; dBTP ≤ −1; tık yok                                                                                                | **Yeni** `examples/gecis_olcum.rs` (§3.2); sentetik çiftler bulutta, gerçek çiftler sahibinin bilgisayarında                                                                                                 |
| **M3 Set (Faz 7)**    | Seçilen çiftlerde tempo farkı (oktavdan bağımsız), ton puanı, hedef enerji eğrisine uyum (RMSE), sanatçı tekrarı, güvenli geçişe düşme oranı, her seçimde gerekçe | Tempo farkı ≤ %6 (sahibi değiştirebilir); sanatçı tekrarı 0 (ardışık ≤ 5 şarkı); gerekçe %100; 656 şarkıda plan < 1 sn, sentetik 40 000'de < 60 sn                                                                                 | Sentetik kütüphane testleri (`cargo test`); bulut. **12 Kasım:** hepsi teste bağlı (süre iş sayısıyla, 5'lik sanatçı penceresi, güvenli geçiş oranı GTZAN satırlarıyla %61 → %0; `docs/dj/S7-ON-DENETIM.md`) |
| **M4 Algı (sahibi)**  | (a) Kör çiftli tercih: aynı çift için Lyraska planı ↔ düz 5 sn geçiş; (b) "elle seçmiş gibi" evet/hayır                                                           | (a) 20 çiftte ≥ 15 tercih (binom p < 0,05); (b) 30 seçimde ≥ %70 evet                                                                                                                                                              | Programda **Kör geçiş testi** (ABX düzeneği yeniden kullanılır, §3.10); sahibinin bilgisayarı                                                                                                                |

Notlar:

- 10 ms hedefi ROADMAP'ten **(D)**; algısal temeli (19–24 ms eşiği) Aşama A'da `[HİPOTEZ]` **(D, I-088)**. Planda
  mühendislik hedefi olarak kalır; eşiğin kendisi sahibinin ABX'iyle **isteğe bağlı** sınanır, Faz 6'yı bloke etmez.
- Spotify'ın 2017 ölçümünde kötü geçişin başlıca nedeni ızgara hatasıydı; ton çatışması hiç işaretlenmedi **(D, I-019)**.
  Bu yüzden M1/M2 M3'ten önce gelir.
- M4'te n = 1. Bu bir sınırdır, saklanmaz: raporda "sahibinin tercihi" denir, "dinleyiciler" denmez.

---

## 2. Bağımlılık grafı (özet)

```
P1 Parça 1 (eşit güçlü geçiş) ─ inceleme ─ PR ──────────────────────────────┐
                                                                            ├─▶ P4 Parça 2 (cümle hizalı, germesiz) ─▶ P5 Bas takası ─▶ P6 Parça 3 (zaman germe) ─▶ P7 Yankı/süzgeç ─▶ P8 Görsel Yönetmen
P2 Geçiş ölçüm aracı (sentetik çiftler) ────────────────────────────────────┤                                                    │
P3 Izgara 2.0 (uydurma, güven, yuvarlama; parça parça ölçü; cümle) ─────────┘                                                    │
                                                                                                                                 ▼
B1 Raveform sayıları (bulut) ─▶ C Tezler v1 ─▶ (varsayılanlar P4/P5'e) ─▶ B2 20 DJ ses düzeyi (sahibinin PC'si) ─▶ C v2, E yol haritası
                                                                                                                                 │
F1 Özellik kartı ─▶ F2 Tını benzerliği (ölçülerek) ─▶ F3 Sessiz seçici ─▶ F4 Geçiş planı → set_next ─▶ F5 Ön denetim (T7) ─▶ F6 Arayüz ─▶ D Sahibinin kör testi
```

Paralellik: P2, P3 ve B1 birbirinden bağımsızdır (hepsi bulutta, ama **aynı anda en çok 2 Rust ajanı**, BILGI §4
**(D)**). F1–F3 ses yoluna dokunmaz, P4–P6 ile paralel yürüyebilir. B2 yalnızca sahibinin bilgisayarında ve
ayrıştırma ölçümüyle (MUSDB) aynı anda çalıştırılmaz (ağır iş kuralı).

---

## 3. Adımlar

Her adımda: amaç · kabul · öldürme · makine · PR dilimleri · riskler · sahibine karar.

### 3.1 P1 — Akıllı geçiş parça 1'i bitirmek (çalışma kopyasında, incelenmedi)

**Durum (D):** `audio/crossfade.rs` + `decode_thread.rs` (`blend`), ayar Kapalı/2/5/10 sn, varsayılan kapalı; karışım
çözme iş parçacığında; bit-perfect'te ve albüm sırasında yapılmaz; "çalan şarkı" geçişin ortasında değişir; 497 satır
yeni test; tasarım notu `docs/arastirma/akilli-gecis/TASARIM.md`. Ses iş parçacığına iş eklenmemiş; `blend` içindeki
`Vec` ayırmaları çözme iş parçacığında (gerçek zamanlı değil) — kurala uygun **(D)**.

- **Amaç:** iki şarkıyı üst üste çalabilen motoru `main`'e almak; sonraki parçaların zemini.
- **Kabul:** bağımsız inceleme; mevcut testler aynen; CI yeşil; sahibinin kulağında tık yok (DOGRULAMA maddesi).
  İncelemecinin özellikle bakacağı yerler (benim okumamdan): (a) `blend` sırasında `shared.stop` gelirse yarım
  karışımın durumu; (b) sarma geçişin ikinci yarısındayken `next_consumed` ve `gaplessCount` tutarlılığı; (c) gelen
  şarkı geçişten kısa (`exhausted`) iken sıradaki sıradaki; (d) `album_continues` etiketsiz dosyalarda (albüm adı
  boş) yanlışlıkla "aynı albüm" demesin; (e) `TailHold` bellek üst sınırı (10 sn × 8 kanal × 192 kHz?).
- **Öldürme:** yok (temel). Ama tasarımdaki "geçiş ortasında çalan şarkı değişir" kararı P4'te şarkı zamanına bağlı
  geçişe dönüşecek; inceleme bunun yolunu kapatmadığını doğrulasın.
- **Makine:** bulut. **PR:** 1 (tek iş; zincir değil).
- **Karar:** yok. Bilgi: varsayılan kapalı kalıyor; Faz 6 bitince varsayılan sahibine sorulur.

### 3.2 P2 — Geçiş ölçüm aracı (Aşama D'nin öne alınmış çekirdeği)

- **Amaç:** her geçişi sayıyla kabul edebilmek. `examples/gecis_olcum.rs`: iki dosya + plan (cue-out, cue-in,
  uzunluk, stil) → oynatıcının gerçek yolu (sanal çıkış, `output/simulated.rs` **(D)**) → çıktı dalgası →
  (1) her kaynağın şarkı haritasındaki vuruşları çıkış zamanına taşıyıp örtüşme boyunca ikili vuruş farkı (ms);
  (2) 20–120 Hz bandında iki kaynağın ve karışımın enerjisi (bas çakışma); (3) kısa süreli LUFS (`loudness.rs` **(D)**)
  sıçraması; (4) dBTP; (5) örnek süreksizliği. Çıktı JSON (depoya yalnızca sayılar).
- **Sentetik çift üreteci:** `tests/data/` tarzı, vuruşları örnek düzeyinde bilinen iki parça (farklı BPM, farklı
  örnekleme hızı, biri mono); kodek dolgusu da sınansın (MP4 `elst`/iTunSMPB kırpması analiz zamanı ile çalma
  zamanını kaydırmamalı — **(V)** aynı `Decoder` kullanıldığı için uyumlu olmalı, araç bunu açıkça ölçer).
- **Kabul:** sentetik çiftte araç P1'in düz geçişi için vuruş farkını doğru raporlar (bilinen değerle ±1 ms); bir
  birim test CI'da (küçük çift) M2 ölçütlerini çalıştırır.
- **Öldürme:** yok; araçtır.
- **Makine:** bulut (araç ve sentetik); gerçek çiftler sahibinin bilgisayarında (§4).
- **PR:** 2 (araç + sentetik üreteç; `OLCUM-PROTOKOLU.md` v0 belgesi aynı PR'da).
- **Risk:** analiz zaman tabanı ile çalma zaman tabanı farkı (ön boşluk, yeniden örnekleme gecikmesi `resample.rs`).
  Araç bunu ilk ölçtüğü şeydir; fark varsa P3'ten önce düzeltilir.
- **Karar:** yok.

### 3.3 P3 — Izgara 2.0 (analiz; ses yolu riski yok)

**Bugün (D):** vuruşlar modelden (Beat This small0, 50 kare/sn = 20 ms adım, `rhythm_model.rs`) ya da Lyraska'nın
takipçisinden (60 kare/sn = 16,7 ms); `BeatGrid.bpm` 0,1'e yuvarlı (`beats.rs:221`, `net_rhythm.rs::grid`);
`variable_tempo` 20 sn'lik parçalarda %8 ölçütüyle; ölçü düzenli tek başlangıçlı (`SongMap.downbeat_phase`), modelin
ölçü başları saklanıyor ama parça parça ölçü yok (`ritim-olcum/README.md` "Sırada") **(D)**. Sahibinin kütüphanesinde
ölçü güveni 339/656'da < 0,5 — **model öncesi** ölçüm **(D, koy-isi)**; model sonrası sayı yok **(V)**.

**Hesap (H):** kare adımının getirdiği hata tekdüze ±10 ms ⇒ σ ≈ 5,8 ms. N vuruşa doğrusal uydurmada tempo
eğiminin belirsizliği σ·√(12/(N(N²−1))): N = 400 (3 dk, 128 BPM) için 0,0025 ms/vuruş ⇒ 60 sn'de (128 vuruş)
**0,3 ms**; N = 100 (30 sn'lik sabit bölüm) için 2,6 ms. Faz belirsizliği ≈ 2σ/√N ≈ 0,6 ms. Sonuç: **kare adımı
sorun değil**; sorun yuvarlama (47 ms/60 sn **(D, I-071)**), yanlış oktav/faz, gerçekten değişen tempo ve modelin
olası sistematik kayması (**V**: Beat This işaretleri fiziksel başlangıçtan sabit bir miktar kaymış olabilir; GTZAN
eşleşen vuruşlarda ortalama işaretli fark ölçülünce anlaşılır).

Parçalar:

- **P3a Uydurma ve güven.** Vuruş listesine parça parça (sabit tempolu bölümler) en küçük kareler ızgarası; `bpm`
  dahili olarak yuvarlanmaz (gösterim 0,1 kalır); artık (ms, ortanca ve %95) ve "DJ'e hazır" bayrağı şarkı
  haritasına girer (`SongMap` yeni alanlar; `serde(default)`); yalnızca ritim sürümü artar (kareler ve `net_beats`
  önbellekten, şarkı çözülmez **(D, cache VERSIONS)**). Kabul: M1 (sentetik kayma ≤ 2 ms/60 sn), M1b (AUC ≥ 0,8). **M1b GTZAN ölçümüyle doğrulanacak, P3a PR'ı doğrulamaz** (birim testindeki sentetik AUC totolojiktir).
  Öldürme: artık tabanlı bayrak GTZAN'da iyi/kötüyü ayıramazsa (AUC < 0,7) güven modelin kendi aktivasyon
  tepesinden alınır (model çıkışı saklanıyor mu? **(V)** yalnızca zamanlar saklanıyor görünüyor; gerekirse `net_beats`'e
  tepe değeri eklenir, net sürümü artar — kütüphane çapında model yeniden çalışır: sahibinin bilgisayarında ~2–3 saat
  arka planda **(H:** 656 × ~15 sn)).
- **P3a GTZAN ölçümü (12 Kasım 2026; `ritim-olcum/README.md`):** M1 ortanca |hata| 11,0 ms [GA 10,0–11,0], model
  işaretlerden 4,6 ms erken. M1b bayrak AUC **0,654** [0,630–0,679] (TPR 0,39, FPR 0,08, kesinlik 0,93): önceden
  yazılan kurala göre **öldürme yolu**. Ama sürekli −artık %95 AUC 0,806 [0,775–0,836]: artık ayırıyor, ikili eşikler
  (8/20 ms) çok sıkı. Öneri: önce eşiği gevşetmek ya da güveni sürekli vermek (yalnızca ritim sürümü), olmazsa
  aktivasyon tepesi. Ürün eşiği değişmedi; karar ana oturumda.
- **P3a eşik seçimi (12 Kasım 2026, ön kayıtlı; `ritim-olcum/README.md` "M1b ikinci adım"):** kesinlik ≥ 0,92'yi
  koruyup TPR'yi artırmak için iki aile (eşik ızgarası; tek puan tek eşik), tür × etiket tabakalı 5 kat. Dış örnek:
  aile (i) TPR 0,560 [0,524–0,596], kesinlik **0,906** [0,878–0,932]; aile (ii) 0,510 / 0,914; bugünkü 0,391 / 0,928.
  Kesinlik koşulu tutmadı: **kabul değil, ürün eşiği değişmedi**, (b) yolu tetiklenmedi (sürekli güven AUC 0,830).
  Hiphop dışarıdayken öteki türlerde 0,92 kesinlikli kural yok: kesinlik tür karışımına bağlı.
- **P3a durumu (11 Kasım 2026): kodu yapıldı; GTZAN AUC ölçümü bekliyor (12 Kasım'da yapıldı, yukarıda).** `analysis/grid_fit.rs`: sabit tempolu
  bölümlere (değişken tempoda 20 sn'lik pencerelere) en küçük kareler uydurması, `SongMap.grid_fit` (`bpm_exact`,
  `residual_median_ms`, `residual_p95_ms`, `dj_ready`, `segments`); ritim sürümü 10. Sentetik M1: ±10 ms tekdüze gürültü
  ve 20 ms / 16,7 ms adımına yuvarlanmış vuruşlarda, %6 kaçan ve %9 fazla vuruşla 60. saniyede kayma ≤ 0,55 ms (bütün
  vuruşlarda ≤ 1,3 ms). Bayrak eşikleri (ortanca ≤ 8 ms, %95 ≤ 20 ms) kare adımından türetilmiş ilk tahmin; `ritim_olcum`
  artık ms vuruş hatası (ortanca, %95, işaretli: modelin sistematik kayması) ve bayrağın / −artık %95'in AUC'sini yazıyor
  (vuruş F ≥ 0,9 olumlu). Bekleyen: GTZAN/Ballroom'da çalıştırmak (bulut), AUC < 0,7 ise öldürme koşulu.
- **P3b Parça parça ölçü.** Modelin ölçü başlarını düzenli ölçüye zorlamadan bölüm bölüm faz; GTZAN ölçü başı F'si
  programda ≥ 0,767 (modelin kendi değeri) hedef **(D)**; aksak yolu dokunulmaz.
- **P3c Cümle (8 ölçü) fazı.** Ölçü başlarından 8 ölçülük cümle fazı: bölüm sınırları (`structure.rs` Foote
  yeniliği **(D)**) ve enerji değişimleriyle en çok uyuşan faz. Kabul: Raveform'un elle işaretli 1 423 parçasının
  **indirilebilen** alt kümesinde cümle sınırı isabeti (±1 ölçü) — taban çizgisi önce ölçülür; hedef taban + ölçüm
  sonrası konur, ama ≥ %60 doğru faz altında cümle hizası ürüne girmez (yalnızca bölüm sınırı kullanılır).
  Raveform sesleri bağlantı olarak veriliyor, ses yok **(D, I-048)**; indirme sahibinin bilgisayarında (§4).
- **Makine:** P3a/P3b bulut (GTZAN/Ballroom sesleri daha önce bulutta ölçüldü **(D)**; yeniden indirme gerekir —
  oturum silinir). P3c ölçümü sahibinin bilgisayarında.
- **PR:** P3a 2 (uydurma+güven; `ritim_olcum`'a ms hatası ve AUC), P3b 1–2, P3c 2 (hesap + ölçüm raporu).
- **Risk:** ritim sürümünü artırmak kütüphane BPM'lerini geçici siler sanılabilir — 7 Kasım incelemesi bunu
  yaşadı **(D, devlog)**; ritim karelerden hızlı (4 dk'da ~50 ms **(D, ROADMAP)**) ama yine de sahibine "ilk açılışta
  birkaç dakika" denir.
- **Karar:** yok (analiz işi). Bilgi olarak: Türk aksak/maksum denemesi hâlâ sahibinde bekliyor **(D, ACIK-KONULAR)**.

### 3.4 B1 — Raveform sayıları (sürüyor, başka ajan)

**Durum (D):** `docs/dj/hesap/b1_raveform.py` yazılmış (geçiş uzunluğu L, 32 vuruş katına uzaklık d32, hız oranı
r, mix BPM, kullanım oranı; mix'leri yeniden örnekleyen bootstrap); `docs/dj/veri/` boş; `B0-VERI.md` ve
`B1-SONUCLAR.md` henüz yok. Raveform 4 902 mix, 56 873 parça bağlantısı, ses yok, CC BY 4.0 **(K, TISMIR özeti;
D, I-047/48)**.

- **Amaç:** Faz 6'nın varsayılanlarını sayıya bağlamak ve "DJ imzası var mı" sorusunu ucuza cevaplamak.
- **Bu plan için B1'den istenen somut çıktılar:** (1) geçiş uzunluğu dağılımı ölçü cinsinden, türe (mix etiketi
  varsa) ve DJ'e göre, %95 GA; (2) cue-in'in parçanın başından uzaklığı ve cue-out'un sondan uzaklığı (parça payı ve
  ölçü); (3) hız oranı r dağılımı: |r−1| ≤ %2, %5, %8 payları — **Faz 6'nın %8 sınırı ve varispeed kararı buradan**;
  (4) ardışık parçalar arası BPM farkının (oktav düzeltilmiş) dağılımı — Faz 7'nin %6'sı buradan; (5) DJ başına ≥ 5
  mix olanlarda imza: çapraz doğrulamalı sınıflandırıcı (şans + GA) — dürüstçe; (6) Raveform'un vuruş işaretleriyle
  Lyraska ızgarası karşılaştırması **yapılamaz** (ses yok) — B2'ye kalır.
- **Kabul:** `B1-SONUCLAR.md` bu altı maddeyle, her sayı betikle; iddialar `iddialar.jsonl`'a `[ÖLÇÜLDÜ]`.
- **Öldürme (B2'yi şekillendirir):** DJ başına yeterli mix (≥ 5) olan DJ sayısı < 8 ise imza sorusu B2'ye
  ertelenir ve B2'nin DJ listesi veri bolluğuna göre kurulur; imza sınıflandırıcısı şansın 10 puan üstüne çıkmıyorsa
  B2'nin amacı "imza" değil "evrenseller + türe özgü normlar" olur (sahibine söylenir, 20 DJ yine de istenirse yapılır).
- **Makine:** bulut (479 MB zip **(D, ZANAAT §9)**; ses yok). **PR:** 1 (belge + betik + küçük özet JSON).
- **Karar:** K0 verildi **(D)**; yeni karar yok.

### 3.5 C — Tezler v1 (B1'den hemen sonra; B2'yi beklemez)

- **Amaç:** `SENTEZ-TEZLERI.md`: en az 8 tez, her biri öldürme ölçütü ve en ucuz çürütme deneyiyle (kitap §9 C).
  Bu plandan doğan adaylar: T1 küresel set yolu (F3), T2 gerilim bütçesi (drop güveni var **(D)**), T3 sürekli
  harmonik uzaklık (kroma saklanıyor: `analyses.chroma` **(D)**), T7 çalmadan önce dinleyen DJ (P2 aracı), T8
  groove korunumu (ızgara artığı), T9 açıklanabilir DJ (F3). T5 zevk öğrenimi ve T6 stem karışımı sonraya.
- **Kabul/öldürme:** her tezin kendi ölçütü; tez seçimi sahibine seçenek + öneriyle (kitap onay kapısı).
- **Makine:** bulut, belge. **PR:** 1.
- **Karar (sahibine):** hangi tezler Faz 6–7'ye girer; önerim T1, T2, T3, T7, T9 (ses riski düşük, veri var).

### 3.6 B0 + B2 — 20 DJ ses düzeyi (yalnızca sahibinin bilgisayarında)

- **Amaç:** gerçek geçişlerde EQ/fader yörüngesi (bas takası anı), tempo rampası, geçiş uzunluğu, ses yüksekliği
  sıçraması — Aşama A'nın (e) sınıfı sayılarını (bas 4. ölçüde, ≤ 5 BPM) ölçümle değiştirmek **(D, BILINMEYENLER)**.
- **Yöntem:** Raveform/MixesDB bağlantıları + tracklist; kayıt yalnızca sahibinin bilgisayarında (`D:\LyraskaVeri`
  **(D)**); mix–parça hizalaması için parça sesi gerekir (Kim 2020 yöntemi **(D, I-042)**) — parça sesi yoksa
  yalnızca mix düzeyi (vuruş, BPM yörüngesi, alt bant enerjisi) ölçülür ve profilde yazılır. EQ kestirimi için
  `mir-aidj/transition-analysis` (LICENSE yok **(D, K-04)**): yöntem okunur, kod kendi yazılır (Python, `docs/dj/hesap/`).
- **Sıra:** B0 listesi (veri erişimine göre; Türkiye/Doğu Akdeniz ≥ 2 isim; kitabın ölçütleri) → ilk **8 DJ × 5 set**
  (≈ 60 saat ses **(H)**) → ara rapor → kalan 12 DJ ve set sayısı 10'a tamamlama.
- **Kabul:** DJ başına en çok iki sayfalık profil; her ölçüm birim + GA; veri sürümü ve sağlama toplamı; imza
  sınıflandırıcısı çapraz doğrulamalı.
- **Öldürme / durma kuralı:** 8 DJ'den sonra (a) evrensellerin GA'ları çakışıyor ve (b) imza sınıflandırıcısı şans
  - 10 puanı aşmıyorsa, kalan 12 DJ **sahibine sorulur** (sahibi "sonra 20 DJ" dedi **(D)**; durmak onun kararı).
- **Makine:** sahibinin bilgisayarı; yt-dlp orada (`--js-runtimes node`, 429 tuzağı **(D, BILGI §4)**). Bulutta
  yapılmaz: YouTube/SoundCloud erişimi **(V)** kapalı, disk 39 GB ve oturum silinir. Ağır CPU işi (ayrıştırma
  ölçümü) ile aynı anda çalıştırılmaz; indirme ağ-bağımlı olduğu için ayrıştırma ölçümünün yanında sürebilir.
- **PR:** 3–5 (B0 listesi; 8 DJ ara raporu; 20 DJ; `DJ-PROFILLERI.md`; `MATEMATIK.md`).
- **Risk:** disk — sahibinin D: sürücüsünde boş alan bilinmiyor **(V)**; 200 saat ses 128 kbps'te ≈ 11,5 GB **(H)**,
  kayıpsız ise çok daha fazla. İndirme hızı/limitleri bilinmiyor **(V)**: ilk gece yalnızca 5 set indirilip ölçülür.
- **Karar (sahibine):** (1) D: boş alanı; (2) 8 DJ'de durma kuralı kabul mü; (3) yerel oturumu ne zaman açacağı.

### 3.7 P4 — Parça 2: vuruş ve cümle hizalı geçiş (zaman germe yok)

- **Amaç:** geçiş noktası "son N saniye" yerine şarkı haritasından: gidenin son cümlelerinden birinin başı (S),
  gelenin ilk cümle başı (giriş), uzunluk ölçü cinsinden (B1 varsayılanı; yoksa 16 vuruş = 4 ölçü düz, 8 ölçü
  hizalı **(V)** B1'e kadar). Giden `S`'ten sonra kısılır, gelen `next.seek(cue_in)`; `Segment.start_frame` buna göre
  (TASARIM "2. bölüm" ile uyumlu **(D)**).
- **Planlayıcı saf Rust'ta** (`audio/transition_plan.rs` ya da yeni `dj/` modülü; ses yolu dışında): girdiler iki
  `SongMap` + `BeatGrid` + `KeyMap` + LUFS; çıktı `TransitionPlan {style, out_at, in_at, bars, varispeed}`.
  **Güvenlik kuralı** (ROADMAP **(D)**): tempo farkı > %8 (B1 sıkılaştırabilir), `variable_tempo`, "DJ'e hazır"
  bayrağı yok, ölçü güveni < 0,5 ya da aksak ölçü ⇒ `Düz` (P1'in eşit güçlü geçişi, kısa). Cümle hizası yalnızca iki
  parça da 4/4 ve güvenliyse (Aşama A çürütme turu 2 **(D)**).
- **Küçük varispeed (karar):** tempo farkı ≤ %2 ise gelen şarkı mevcut yeniden örnekleyiciyle (`rubato`, **(D)**)
  hızı değiştirilerek hizalanır (perde ≤ 34 sent kayar). DJ'ler parçaların %86'sında ≤ %5 oynatıyor **(D, I-042)**.
  Sahibinin onayı olmadan açılmaz; ayarla kapatılabilir.
- **Kabul:** sentetik çiftlerde M2 (vuruş farkı %95 ≤ 10 ms örtüşme boyunca; varispeed'li ve varispeed'siz); P1
  testleri aynen; sahibinin 656 şarkısından ardışık ≥ 20 EDM çiftinde `gecis_olcum` ile M2 raporu (sahibinin
  bilgisayarında); güvenli geçişe düşme oranı raporlanır.
- **Öldürme:** sahibinin EDM çiftlerinin ≥ %30'u güvenlik kuralına takılıyorsa P3'e geri dönülür (bayrak ya da
  eşik yanlış); varispeed'siz hizalı geçişlerde 10 ms tutmuyorsa (30 sn örtüşmede tempo farkı > ~%0,03 olan çiftlerde
  kaçınılmaz **(H:** 0,3 BPM/128 × 30 sn ≈ 70 ms; 10 ms için 10/30 000 ≈ %0,033; düzeltme: taslakta "%0,3" yazıyordu,
  on kat hatalıydı)) hizalı geçiş uzunluğu tempo farkına göre otomatik kısalır (uzunluk ≤
  10 ms / (|Δtempo|/tempo)).
- **P4a yapıldı (11 Kasım 2026):** saf planlayıcı `audio/transition_plan.rs` (ses yok, motor bağlı değil); kurallar ve
  eşik gerekçeleri `docs/arastirma/akilli-gecis/TASARIM.md` "2. bölüm: planlayıcı". Motor bağlantısı P4b.
- **P4a-2 yapıldı (11 Kasım 2026):** planlayıcı P3a'ya bağlandı: tempo `grid_fit.bpm_exact`, `dj_ready == false` ya da
  eski kayıt (`grid_fit` varsayılan) ⇒ `Safe`; varispeed sonrası kalan fark için tempo ölçüm hatası payı (artık %95 ve
  vuruş sayısından, tabanı 1e-5): örtüşme ≤ 10 ms / (Δ + e_giden + e_gelen); formül TASARIM "2. bölüm".
- **P4b yapıldı (11 Kasım 2026):** planlayıcı motora bağlandı (TASARIM "3. bölüm"): çıkış noktasından kısılma, giriş
  noktasından açılma (seek), varispeed (`Converter::with_speed`), akıtılan karışım (`player/planned_blend.rs`); plan
  `Player::status` içinde yapılır, geçiş ayarı > 0 iken; `Safe` ya da plan yoksa P1 aynen. Hız örtüşmeden sonra oranla
  kalır (karar, gerekçe TASARIM 3. bölüm). Sentetik ölçüm (OLCUM-PROTOKOLU §4.4): 124 ↔ 126 BPM varispeed'li planlı
  geçişte vuruş farkı %95 0,015 ms (varispeed'siz 177 ms); yükseklik 1,006 LU ve tepe −0,992 dBTP sentetik
  eş fazlı davuldan hedefin hemen dışında (P5 bas takası). Sahibinin bilgisayarında gerçek çift ölçümü açık.
- **Makine:** bulut (kod, sentetik); sahibinin bilgisayarı (gerçek çiftler, kulak).
- **PR:** 4–5: (1) planlayıcı + testler (ses yok); (2) motor: S'ten kuyruk + giriş noktasından açma; (3) varispeed
  (onay sonrası); (4) şarkı çifti başına elle düzeltme + "geçişi dinle" önizlemesi (ayrı oturumda aynı `blend`);
  (5) belgeler/DOGRULAMA.
- **Risk:** sarma geçişin içine düşünce konum hesabı; gelen şarkının analizi henüz bitmemişse plan yok ⇒ düz geçiş
  (zaten `next_analysis` düzeneği var **(D)**).
- **Karar (sahibine):** varispeed ≤ %2 serbest mi (önerim: evet, ayarla kapatılabilir; nedeni: zaman germe
  olmadan 10 ms'yi ancak böyle tutar).

### 3.8 P5 — Bas takası (ilk geçiş stili)

- **Amaç:** aynı anda tek bas: geçişin belirli ölçüsünde gidenin bası iner, gelenin bası açılır (uygulayıcı kuralı 4. ölçü **(D, I-054)**; B2 ölçerse onun sayısı). Çözme tarafında her kaynağa alçak/yüksek raf ya da kesim
  (`biquad.rs` var **(D)**), `crossfade::mix`'in yerine süzgeçli karıştırıcı (TASARIM "açık" maddesi **(D)**).
- **Kabul:** M2 bas çakışma ölçütü (toplam ≤ en yüksek tek kaynak + 1 dB, 20–120 Hz); tık yok; LUFS sıçraması ≤ 1 LU.
- **P5 yapıldı (11 Kasım 2026):** planlı (`Aligned`) geçişte bas takası (`crossfade/bass_swap.rs`; TASARIM 4. bölüm):
  örtüşmenin ortasındaki ölçü sınırında 60 ms'lik takas, iki katlı alçak raf (200 Hz, −30 dB; ayrıştırma değil raf:
  0 dB'de girişe bit bit eşit), basın etkin yanı eşit güç eğrisinin kısışını geri alır. Sentetik ölçüm (OLCUM-PROTOKOLU
  §4.5, üç çift): eşzamanlı bas çakışması 3,6…3,9 → 0,09…0,10 dB; yükseklik sıçraması 0,80…1,006 → 0,13…0,40 LU; tepe
  −0,992…−1,666 → −1,78…−3,72 dBTP; tık ≥ −111 dBFS; vuruş farkı değişmedi (%95 ≤ 0,02 ms). Çekirdek bayrağı
  `CrossfadeControl::bass_swap` (oynatıcıda açık, kullanıcı ayarı yok). Açık: sahibinin kör testi (öldürme ölçütü),
  gerçek şarkı çiftleri, işlemci maliyeti.
- **Öldürme:** sahibinin kör tercihinde bas takası düz geçişe karşı 20 çiftte < 12 ise varsayılan olmaz (seçenek kalır).
- **Makine:** bulut; dinleme sahibinde. **PR:** 2. **Karar:** hangi stiller ilk sürümde (önerim: Düz, Cümle hizalı,
  Bas takası; yankı ve süzgeç sonra).

### 3.9 P6 — Parça 3: perdeyi bozmadan tempo eşitleme

- **Ön çalışma yapıldı (11 Kasım 2026, **(V)**, bulutta, sentetik ses):** [GERME-ON-CALISMA.md](../arastirma/akilli-gecis/GERME-ON-CALISMA.md).
  `signalsmith-stretch` tempoyu tam tutuyor ve perdeyi korur, en ucuzu (≈ 0,015× gerçek zaman), ≈ 120 ms sabit gecikme;
  `wsola` vuruşu 6–17 ms oynatır; `timestretch` (saf Rust) "perde korunur" kipinde tempoyu %0,1–0,2 yuvarlar. Öneri: PR 1'de
  Signalsmith (dev-bağımlılık olarak ölçüldü, program bağımlılığı değil). Windows derlemesi ve kör test açık.
- **Ölçüm ve karar (13 Kasım 2026, **(D)**, bulut, ön kayıtlı):** [p6-germe/SONUC.md](../arastirma/p6-germe/SONUC.md)
  (kurallar önce: [ON-KAYIT.md](../arastirma/p6-germe/ON-KAYIT.md)). Rubber Band R3/R2 (sahibinin onayıyla, K5),
  Signalsmith, Bungee, `timestretch`; 11 açık lisanslı gerçek parça + sentetik, ±%2–8. Ön kayıtlı kural (sonuçlardan
  önce yazılan parça ortalaması okuması) Signalsmith'i seçerdi (Bungee'yle eşdeğer, maliyet). **Öneri Bungee**
  (MPL-2.0), sonradan verilmiş kalite kararı: Signalsmith bir parçada yavaşlatırken 125 Hz'de 2,6 dB bas kaybediyor,
  Bungee hiçbir koşuda 1,12 dB'i geçmiyor; spektral uzaklıkta ikisi eşdeğer (%1,5). Bağlama PR'ının kabulü: MSVC'de
  derleme ve bağlama (Bungee statik CRT zorluyor). Rubber Band R3 varsayılanla stereo ortayı bozuyor, "kanallar
  birlikte" ayarıyla da %22 kötü ve en pahalısı (0,10×). Sahibinin iki zorunlu kör tercihi: Bungee ↔ Signalsmith
  (gizli adlı dosyalar; ABX hizalayamıyor) ve germe ↔ varispeed (kör geçiş testi), ±%4'te. Kulakla dinleme yok.

- **Adaylar (K):** `signalsmith-stretch` 0.1.3 (Rust sarmalayıcı; C++ kodunu `cc`/`bindgen` ile derler; MIT) ve
  `ssstretch` 0.1.0 (`cxx`, C++14). **Saf Rust portu bulamadım (K).** Rubber Band: GPL-2.0-or-later ya da ticari
  **(D, I-066)**; Rust bağlayıcısının varlığını ve lisansını **doğrulayamadım (K/V)**; `deny.toml`'da GPL-2.0-or-later
  yok ⇒ sahibinin onayı gerekir **(D)**.
- **Üçüncü seçenek (öneri):** ihtiyaç küçük (ortada buluşmayla parça başına ≈ %3,9 **(D, I-074)**). Bu aralıkta
  kendi saf Rust uygulaması (WSOLA ya da faz kilitli vokoder) C++ bağımlılığından kurtarır; ama kalite kanıtsız.
  Karar ölçümle: üçü (Signalsmith, kendi, varispeed) sahibinin Kör test aracında ±%4 germeyle 10 şarkıda.
- **Kabul:** (a) M2 vuruş farkı germeli akışta da ≤ 10 ms (gecikme telafisi dahil); (b) sahibinin ABX'inde
  seçilen yöntem ±%4'te varispeed'den kötü **ayırt edilemiyor** ya da yeğleniyor; (c) CPU: sahibinin Ryzen'inde
  çözme iş parçacığında gerçek zamanın ≤ 0,2 katı (bulutta değil, kullanıcının işlemcisinde ölçülür **(D, BILGI §5)**).
- **Öldürme:** ABX'te germe varispeed'den açıkça kötüyse ürün ≤ %2 varispeed + >%2'de düz geçişle kalır; Rubber
  Band yalnızca Signalsmith ölçülebilir biçimde kötüyse ve sahibi lisansı onaylarsa.
- **Makine:** bulut (derleme; `x86_64-pc-windows-gnu` clippy'de C++ derlemesi mingw ister — **(V)** CI'da
  Windows işi MSVC ile derler, orada sorun beklemiyorum); dinleme ve CPU ölçümü sahibinde.
- **PR:** 3–4: (1) bağımlılık + `UCUNCU-TARAF.txt` + rampa (Bittner vuruş vuruş **(D, I-018)**, hedef tempo ortada
  buluşma); (2) çözme tarafına germe + `Segment.rate_ratio` eğrisi; (3) ABX karşılaştırma düzeneği; (4) seçim.
- **Karar (sahibine):** Rubber Band lisansı (yalnızca gerekirse); kendi uygulamaya emek harcansın mı (önerim:
  önce Signalsmith; kendi uygulama yalnızca derleme sorunu çıkarsa).

### 3.10 P7 — Yankılı çıkış, süzgeç süpürmesi, stil çeşitlemesi · P8 — Görsel Yönetmen

- P7: yankı/gecikme hattı (yeni DSP, çözme tarafı), süzgeç süpürmesi (biquad); stiller olasılıklı sırayla (kalıp
  tanınmasın **(D, I-091)**). Kabul: M2; sahibinin tercihi. PR: 2–3.
- P8: `VisualFrame.director`'a geçiş bilgisi (giden/gelen, ilerleme); sahneler nabzı gelenin ızgarasından alır;
  güvenli mod davranışı değişmez. Kabul: `check:scenes` zamanlama denetimi; görsel iş ⇒ önizleme + sahibinin onayı.
  PR: 2.
- **Sahibinin kör geçiş testi düzeneği** (M4a) burada programa girer: Kör test panelinde "Geçiş" sekmesi; aynı
  çiftin iki çizimi (A: plan, B: düz) rastgele; sonuç yerel JSON; `abx.rs`'in hizalama ve eşit yükseklik düzeneği
  yeniden kullanılır **(D)**. PR: 2.

### 3.11 Faz 7 — Otomatik DJ

- **F1 Özellik kartı (PR 2).** Kütüphane çapında bellek içi tablo: yol, süre, sanatçı/albüm, hassas BPM + DJ'e hazır
  bayrağı, ton + güven (Camelot `analyses.camelot` **(D)**), LUFS, enerji özeti (ortalama, tepe anı, giriş/çıkış
  uzunluğu bölümlerden), drop ve güveni, vokal vekili (söz zamanı var mı), son çalınma. Kaynak: `analyses` tablosu
  (`song_map` JSON **(D)**); yeni tablo gerekmez, görünüm/sorgu yeter; 656 şarkıda < 100 ms **(V)**. Tür etiketi
  kütüphanede yok **(D, ZANAAT §2)**: ID3/Vorbis `genre`'yi tarama okusun (küçük PR, `tags_version` artar).
  **F1/K10 yapıldı (11 Kasım 2026, S2):** tür ve yıl `tracks.genre`/`tracks.year` (göç 16, `TAGS_VERSION` 2; bütün
  kütüphanenin yalnızca etiketleri bir kez yeniden okunur); `library/feature_card.rs` kartı tek sorguda kurar.
  656 sentetik şarkıda ~12 ms **(V, Linux, test profili)**; Windows'ta ölçülmedi. Söz zamanı yalnızca otomatik
  zamanlanan sözlerden (kullanıcının, gömülü ve `.lrc` sözleri DB'de değildir); tüketici F3/S4.
- **F2 Tını/stil benzerliği (PR 2).** Aşama A'nın en güçlü hipotezi: stil yakınlığı tempo ve tondan önemli
  **(D, I-030, tek çalışma)**. Saklanan 32 bant karelerden (çözmeden) bant ortalaması/varyansı + kroma özeti ⇒ küçük
  vektör; yeni önbellek parçası (kendi sürümü). **Ölçüm:** GTZAN'da k-NN tür isabeti ≥ %60 (10 tür, şans %10)
  **(V hedef)**; altındaysa gömme ürüne girmez, seçici tempo+ton+enerjiyle kalır.
- **F3 Sessiz seçici (PR 3).** Saf Rust, ses yoluna dokunmaz. Girdi: başlangıç (şarkı/albüm/liste/kütüphane
  parçası), süre, ruh hâli eğrisi (ısınma→zirve→iniş; B1'den kanıt yoksa `[HİPOTEZ]` olarak etiketli). Puan:
  tempo uzaklığı (oktavdan bağımsız), ton **yumuşak** puanı (Camelot komşuluğu + kroma ilintisi), tını uzaklığı,
  hedef enerjiye uyum, cezalar (sanatçı tekrarı, yakın zamanda çalınan, güvenli geçişe düşecek çift). Arama: ışın
  araması; adaylar tempo penceresiyle budanır (40 000'de de birkaç yüz aday **(H)**). Her seçimde Türkçe gerekçe
  ("124 BPM, 8A → 9A, enerji yükseliyor"). Testler sentetik kütüphaneyle: M3.
- **F4 Geçiş planı → `set_next` (PR 1–2).** TASARIM'ın "4. bölüm"ü **(D)**: `set_next(path, plan)`; arayüz sırası
  (`usePlayback.ts` `upcoming` **(D)**) planı taşır.
- **F5 Ön denetim, T7 (PR 2).** Planlanan her geçiş arka planda `gecis_olcum` çekirdeğiyle çizilip M2'ye bakılır;
  eşik altıysa plan değişir ya da düz geçişe düşer. Düşük öncelikli iş parçacığı; çalan şarkıya ≥ 60 sn kala hazır.
- **F6 Arayüz (PR 2–3).** Çekmecede "Otomatik DJ": başlat, süre/ruh hâli, sıradakiler ve gerekçeler, atla/kilitle/
  değiştir, çift başına geçiş düzeltme. Görsel karar: sahibine önizleme ile (genel yetki geri alındı **(D)**).
  **v1 yapıldı (11 Kasım):** çekmecede "Otomatik DJ" paneli; seçenekler (sayı/süre, beş eğri önizlemeli, keşif %0–30),
  "Set öner", satır başına "Neden?" / kilitle / değiştir, set notları, "Seti çal" (mevcut sıra ve geçiş yolu). Henüz
  yok: çift başına geçiş düzeltme, ruh hâli, planlı geçiş önizlemesi (F4/F5 sonrası). Başlangıç seçimi (seçici, çalan
  şarkı ya da kütüphaneden bir şarkı) 10 Aralık'ta eklendi. Görünüm
  sahibine önizleme ile gösterilecek (K8).
- **D Sahibinin testi.** M4b: 3 set × 10 seçim "elle seçmiş gibi" evet/hayır; M4a kör çift tercihi 20 çift.
- **Öldürme (Faz 7):** M4b < %50 ise ağırlık ayarından önce F2 sorgulanır (tını yok mu, yanlış mı); M4a'da düz
  geçiş yeğleniyorsa P4–P6'ya dönülür, Faz 7 arayüzü beklemez.
- **Çıkış modu (zorunlu karar, kitap §9 E):** karışım yalnızca paylaşımlı yolda; özel (bit-perfect) modda Otomatik
  DJ sırayı seçer ama geçişler ardışık boşluksuzdur (P1 zaten böyle **(D)**). Önerim bu; dither tartışması açılmaz.

### 3.12 E — Çok yıllık program (`YOL-HARITASI-DJ.md`) ve ROADMAP uzlaştırma

Bu belge E'nin tohumudur. E, B2 ve P4 ölçümleri geldikten sonra yazılır; o zaman ROADMAP Faz 6–7 maddeleri
sayılarla güncellenir (sahibinin onayıyla; `ROADMAP.md` onaysız değişmez **(D)**).

---

## 4. Makine iş bölümü

### Bulut (bu oturum tipi; 4 çekirdek, 15 GB, GPU yok, ~39 GB disk, oturum silinir)

Uygun: bütün Rust/TS kodu ve testleri (P1–P8, F1–F6), sentetik çiftler, GTZAN/Ballroom ölçümleri (sesler yeniden
indirilir; ~1,5 GB **(V)**), B1 (Raveform zip, 479 MB), belgeler, bağımsız incelemeler.
Kurallar: `df -h /` uzun işten önce; `CARGO_TARGET_DIR` ortak, en çok 2 Rust ajanı; `cargo`, PyTorch, indirme
aynı anda değil; yarım iş yedek dala.

### Sahibinin bilgisayarı (Windows, Ryzen 7 7435HS, 32 GB, RTX 4050; yerel Claude oturumu)

Uygun ve **yalnızca orada yapılabilenler:** gerçek kütüphane (656 şarkı), gerçek ses aygıtı, yt-dlp, dinleme testleri,
kullanıcı işlemcisinde hız ölçümü. GPU bu işte gerekmez (DJ işleri CPU'dur; GPU yalnızca Faz 5 ayrıştırma için).
Kurallar: en çok 4 çekirdek (`-j 4`, `RUST_TEST_THREADS=4`); ağır işler sıralı; veri `D:\LyraskaVeri`; depoya
yalnızca sayılar.

**Yerel oturuma verilecek iş listesi** (her biri kendi başına bir oturum; bağlam depodaki belgelerle taşınır):

| #   | İş                                                                                                                  | Ön koşul                         | Çıktı (depoya)                                                         |
| --- | ------------------------------------------------------------------------------------------------------------------- | -------------------------------- | ---------------------------------------------------------------------- |
| Y1  | Kütüphanenin model sonrası yeniden analizi; `koy_isi` ile ölçü güveni, DJ'e hazır oranı, Türk aksak/maksum denetimi | P3a birleşti                     | `docs/arastirma/koy-isi/` yeni jsonl + özet                            |
| Y2  | B0 listesi için veri keşfi (hangi DJ'nin kaç seti indirilebiliyor) ve ilk 8 DJ × 5 set indirme + ölçüm              | B1 bitti; D: boş alanı           | `docs/dj/B0-VERI.md`, `docs/dj/veri/*.json`, `DJ-PROFILLERI.md` taslak |
| Y3  | Raveform'un işaretli parçalarından indirilebilenlerle cümle fazı ölçümü (P3c)                                       | P3c hesabı birleşti              | `docs/arastirma/ritim-olcum/raveform-cumle-*.jsonl`                    |
| Y4  | `gecis_olcum` ile sahibinin kütüphanesinden ≥ 20 EDM çiftinde M2 raporu (P4 kabulü)                                 | P2 + P4 birleşti                 | `docs/arastirma/akilli-gecis/olcum-*.json`                             |
| Y5  | Kör geçiş testi (M4a) ve "elle seçmiş gibi" (M4b) oturumları; sonuç JSON                                            | P5/P8 testi, F6                  | `docs/dj/veri/dinleme-*.json`, `OLCUM-PROTOKOLU.md`'ye sonuç           |
| Y6  | Zaman germe ABX'i (±%4; Signalsmith / kendi / varispeed) ve CPU süresi                                              | P6 düzeneği                      | `docs/arastirma/akilli-gecis/germe-abx.md`                             |
| Y7  | B2'nin kalanı (12 DJ, set sayısı 10'a)                                                                              | Y2 ara raporu + sahibinin kararı | `DJ-PROFILLERI.md` tam                                                 |

Yerel oturuma verilen her iş için koordinatör önce depoya **tam komutu ve beklenen çıktı dosyasını** yazar
(`docs/arastirma/is-tanimlari/` düzeni **(D)**); sahibine yalnızca "yerel oturumu aç, şu cümleyi yapıştır" düşer.

---

## 5. Sahibine sorulacak kararlar (toplu; her biri seçenek + öneri ile sorulur)

| #   | Karar                                                    | Önerim                                              | Ne zaman          |
| --- | -------------------------------------------------------- | --------------------------------------------------- | ----------------- |
| K1  | Küçük varispeed (≤ %2, perde ≤ 34 sent) serbest mi       | **Karar (7 Kasım): evet**; büyükte zaman germe de   | P4 başlamadan     |
| K2  | 8 DJ'den sonra imza yoksa 20'de ısrar mı                 | Ara raporla sor; veri bolluğuna göre                | Y2 ara raporu     |
| K3  | D: sürücüsünde boş alan ve indirme için gece saatleri    | **D: 194 GB boş; C: kullanılmaz** (7 Kasım)         | Y2'den önce       |
| K4  | İlk sürümde geçiş stilleri                               | **Karar (11 Kasım)**: düz, cümle hizalı, bas takası | P5'ten önce       |
| K5  | Rubber Band lisansı (`deny.toml` GPL-2.0-or-later)       | **Karar (13 Kasım): izin**; ölçüldü, seçilmedi      | kapandı           |
| K6  | Çıkış modu: özel modda karışım yok                       | **Karar (7 Kasım): evet** — sıralar, karıştırmaz    | Faz 7 başında (E) |
| K7  | Tezler (Aşama C) seçimi                                  | T1, T2, T3, T7, T9                                  | C v1              |
| K8  | Otomatik DJ arayüzünün yeri ve görünümü                  | Çekmecede panel; önizleme ile                       | F6                |
| K9  | Faz 6 bitince geçişin varsayılanı (kapalı mı, 8 ölçü mü) | Sahibinin kör testinden sonra                       | P8                |
| K10 | Tür etiketini taramada okumak                            | Evet (küçük PR)                                     | F1                |

---

## 6. Riskler (en önemli beş)

1. **Zaman tabanı uyumsuzluğu** (analiz ↔ çalma; kodek dolgusu, yeniden örnekleme gecikmesi): P2 aracının ilk
   ölçtüğü şey; bulunursa her şeyi etkiler, erken bulunur.
2. **Güvenlik kuralı fazla sık devreye girer** (kütüphanede ölçü güveni düşük olanlar çoktu — model öncesi **(D)**):
   Y1 model sonrası sayıyı verir; P4'ün öldürme ölçütü bunu yakalar.
3. **C++ bağımlılığı** (Signalsmith): derleme CI'da ve sahibinin makinesinde (VS Build Tools var **(D)**) sorun
   çıkarabilir; yedek: saf Rust uygulaması ya da varispeed'le kalma.
4. **B2'nin süresi ve diski** bilinmiyor **(V)**: ilk gece 5 setle ölçülür, sonra plan yapılır ("yavaş demeden
   önce aşama aşama ölç" **(D, BILGI §5)**).
5. **n = 1 dinleyici:** sonuçlar sahibinin zevkine uyar, genellemez; raporlarda açıkça yazılır. "Çığır açtık"
   denmez; "sahibinin kör testinde düz geçişe karşı x/20" denir.

---

## 7. Neyi bilmiyorum (iddia sınıflaması)

**Depoda doğruladım (D):** P1'in tasarımı ve dosyaları; ROADMAP Faz 6–7 maddeleri ve 10 ms / %8 / %6 sayıları;
ritim modelinin 50 kare/sn adımı; `bpm`'in 0,1'e yuvarlanması ve 47 ms hesabı (I-071); GTZAN/Ballroom sayıları;
kütüphanede ölçü güveni 339/656 (model öncesi); `analyses` tablosunun alanları (song_map, chroma, camelot, LUFS,
net_beats); kaynaklar ve iddialar (I-019, I-030, I-042, I-044, I-054, I-066, I-074, I-088, I-091); B1 betiğinin
tanımları; makine kuralları (4 çekirdek, 2 Rust ajanı, yt-dlp tuzakları); sahibinin 6–7 Kasım kararları.

**Dış kaynakta doğruladım (K):** `signalsmith-stretch` 0.1.3 ve `ssstretch` 0.1.0 C++ sarmalayıcılarıdır, saf
Rust portu bulunamadı; Raveform'un boyutu (4 902 mix, 56 873 parça, 1 423 işaretli) ve CC BY 4.0.

**Hesapladım, betiksiz (H):** doğrusal uydurmanın tempo/faz belirsizliği (§3.3); 0,3 BPM farkının 30 sn'de ~70 ms
kayması; 200 saat sesin 128 kbps'te ~11,5 GB; B2'nin ilk aşamasının ~60 saat ses olması. Bunlar P3a'nın betiğiyle
doğrulanmadan belgeye `[HESAPLANDI]` olarak girmez.

**Varsayım (V), sınanacak:** Beat This işaretlerinin fiziksel başlangıca göre sistematik kayması (ölçülecek);
model çıkış tepesinin saklanıp saklanmadığı; GTZAN'da tını k-NN hedefi (%60); Raveform mix/parça bağlantılarının
yt-dlp ile indirilebilirliği ve hızı; sahibinin diskinde boş alan; bulutun YouTube/SoundCloud erişimi; Rubber Band
Rust bağlayıcısının varlığı/lisansı; Windows CI'da C++ derlemesinin sorunsuzluğu; analiz ↔ çalma zaman tabanının
bugün uyumlu olduğu; özellik kartının 656 şarkıda < 100 ms sürmesi; model sonrası ölçü güveni dağılımı.

**Bulamadım:** gerçek DJ setlerinde set boyu enerji kurgusunun hakemli ölçümü (Aşama A da bulamadı **(D)**); hip-hop,
pop ve Türk müziği geçişleri için ölçülmüş veri; 10 ms'nin aynı tını iki kick için algısal eşiği.

---

## 8. Mevcut planlardan ayrıştığım yerler ve nedenleri

| Mevcut plan                                                                                | Benim önerim                                                                                 | Neden                                                                                                                                                |
| ------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Görev kitabı: A–D ürün koduna dokunmaz; D (ölçüm) C'den sonra                              | Ölçüm aracı (P2) **şimdi**, `examples/` altında; D protokolü onunla birlikte v0              | Faz 6 kodu zaten yazılıyor; ölçülmeden kabul edilen geçiş projenin "önce ölç" dersine aykırı                                                         |
| Görev kitabı: C (tezler) B'nin tamamından sonra                                            | C v1 B1'den sonra, v2 B2'den sonra                                                           | B2 aylar sürebilir; tezlerin çoğu B1 ve mevcut analizle sınanabilir                                                                                  |
| Kitap §9 E sırası: ölçüm → ızgara 2.0 → özellik kartı → sessiz seçici → iki deck → esnetme | İki deck (P1) öne geçti (fiilen); gerisi aynı; özellik kartı ve seçici P4–P6 ile **paralel** | P1 sahibinin isteğiyle başladı; F1–F3 ses yoluna dokunmaz, beklemesi gerekmez                                                                        |
| ROADMAP Faz 6: tempo farkı > %8 ⇒ hizalama yok                                             | Eşik B1 verisiyle belirlenir; küçük varispeed (≤ %2) + germe "ortada buluşma"                | DJ'ler %86'da ≤ %5 oynatıyor (I-042); %8 keyfi; ayrıca germesiz 10 ms, 30 sn örtüşmede ancak ≤ ~%0,03 farkta tutar (H; taslaktaki "%0,3" düzeltildi) |
| ROADMAP Faz 7: BPM ≤ %6 ve Camelot kuralı                                                  | Tempo oktavdan bağımsız uzaklık; ton **yumuşak puan**; tını benzerliği (ölçülerek) eklenir   | Aşama A I-080, I-030, I-019; kullanıcı ayarlayabilir kalır                                                                                           |
| ROADMAP Faz 6: "Rubber Band GPL ⇒ ikinci seçenek"                                          | Signalsmith (MIT) önce; Rubber Band yalnızca ölçüm gerektirirse; üçüncü aday saf Rust        | Lisans teknik olarak uyumlu (GPL-2.0-or-later), ama C++ bağımlılığı ve `deny.toml` değişikliği gerekçesiz eklenmez                                   |
| ROADMAP Faz 7 kalite hedefi: "elle seçmiş gibi" oranı (sayısız)                            | M4a 20 çiftte ≥ 15 ve M4b ≥ %70; n = 1 açıkça yazılır                                        | Sayı yoksa "iyileşti" denmez (6 Kasım kararı)                                                                                                        |
| Aşama A §7 "Parça 3 emek büyük"                                                            | Aynı; ek: germe ancak varispeed yetmezse değer; önce ABX                                     | İhtiyaç ≈ %4; küçük oranlarda varispeed duyulmayabilir (I-089, hipotez) — ölçülmeden büyük iş yapılmaz                                               |
| Sahibi: "sonra 20 DJ"                                                                      | 20 hedef kalır; 8 DJ ara raporunda durma kuralı **sahibine sorulur**                         | Kitabın "sayı amaç değil" ilkesi; karar sahibinin                                                                                                    |
| TASARIM: geçişin ortasında "çalan şarkı" değişir                                           | P4'te değişim anı şarkı zamanına (cue) bağlanır; P1 bunu kapatmamalı                         | Cümle hizalı geçişte "çalan" gelenin ilk ölçü başıdır; görseller ve drop sayacı buna göre                                                            |

---

## 9. İlk 10 PR (önerilen sıra)

1. P1 inceleme bulguları + PR (eşit güçlü geçiş).
2. P2 `gecis_olcum` + sentetik çift üreteci + `OLCUM-PROTOKOLU.md` v0.
3. B1 `B0-VERI.md`/`B1-SONUCLAR.md` (başka ajan; belge).
4. P3a ızgara uydurma, hassas BPM, DJ'e hazır bayrağı + `ritim_olcum` ms hatası/AUC.
5. P3b parça parça ölçü.
6. C v1 `SENTEZ-TEZLERI.md` (sahibine tez seçimi, K7).
7. P4-1 planlayıcı (saf, testli).
8. P4-2 motor: cue'dan geçiş (K1 cevabına göre varispeed ayrı PR).
9. F1 özellik kartı + tür etiketi (K10).
10. P5 bas takası.

Yerel oturum bu arada Y1 (model sonrası kütüphane sayıları) ve Y2'nin ilk gecesini (5 set) yapar.

## 10. Ek (7 Kasım 2026): müzik teorisi işleri yol haritasına bağlanır

Sahibi hatırlattı: ROADMAP fikir havuzundaki, 6 Kasım'da beğendiği müzik teorisi işleri (makam ve usul, armonik
gerilim, her özelliğe karne) bu planda yoktu. Yerleri (oturum yöneticisinin önerisi, sahibinin onayına sunuldu):

- **Ton karnesi** (F1'den önce): Lyraska'nın ton tespiti standart bir sette ölçülür (ör. GiantSteps Key; en iyi
  araçlar 74,6–79,6 puan, I-030). Otomatik DJ ton uyumuna ancak bu sayıyla güvenir; ton sert kural değil yumuşak puan
  kalır (DJ'ler tonu parçaların yalnızca %2,5'inde kaydırıyor, I-042; Spotify ölçümünde ton çatışması kötü geçiş
  nedeni olarak işaretlenmedi, I-019).
  **Ölçüldü (12 Kasım 2026, [`../arastirma/ton-olcum/README.md`](../arastirma/ton-olcum/README.md)):** GiantSteps
  46,5 (GA 43,2–49,8), GTZAN 50,8; önceden yazılı kabul (≥ 59,30) red. Güven eşiği önerilmedi; öneri: seçicide ton
  ağırlığı düşürülsün, ton tespiti ayrı işte iyileştirilip aynı protokolle ölçülsün.
- **Makam** (F1–F3 ile birlikte, araştırma önce): Batı majör/minör kalıbı Hicaz, Uşşak gibi makamlarda yanlış ton
  verir; Türkçe şarkılarda ton uyumu puanı makam bilinmeden kullanılmaz ya da düşük güvenle kullanılır. CompMusic
  (MTG-UPF) Türk makam veri setleriyle ölçülür; yalnızca yerelde.
- **Armonik gerilim** (P4'ten sonra): akor ve gerilim eğrisi çıkarılır; iki yere bağlanır: (1) Görsel Yönetmen
  gerilimde toplanır, çözülmede (kadans) açılır; (2) geçişin giriş/çıkış noktası seçiminde çözülme anları aday olur
  (hipotez: çözülmede başlayan geçiş daha doğal duyulur; P2 aracı ve sahibinin kör testiyle sınanır).

## 11. Ek (7 Kasım 2026): derin DJ analizi — sahibinin hedefi

Sahibi: "Lyraska şarkıları öylesine analiz etsin ki kütüphaneden kendi kendine bu işi profesyonel seviyede yapabilsin."
F1'deki kart, bugünkü analizden okunan sığ bir özet; hedef için her şarkıya kütüphane taranırken arka planda bir
**DJ kartı** çıkarılır. Her alan analizin ayrı bir parçasıdır (kendi önbellek sürümü; CLAUDE.md analiz kuralı) ve
kendi karnesiyle gelir: sayı yoksa ürüne girmez.

| Alan                                                 | Bugün                                                           | Yapılacak                                                                                                                      |
| ---------------------------------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Vuruş ızgarası + "DJ'e hazır" güveni                 | Var (ritim modeli; güven ölçümü model öncesi, Y1 yeniden ölçer) | Izgara 2.0 (P3)                                                                                                                |
| Cümle yapısı (8/16/32 ölçü), giriş/çıkış pencereleri | Bölümler ve drop var; cümle fazı yok                            | Cümle fazı; şarkı başına aday giriş ve çıkış noktaları (B1: gelen intro/buildup'tan girer, giden drop/outro/cooldown'da çıkar) |
| Katman enerjisi (bas, davul, vokal)                  | Bas tepeleri var; HPSS (`hpss.rs`) yazılı ama bağlı değil       | Bas takası ve vokal çakışmasını önlemek için katman zarfları; HPSS önce, gerekirse ayrıştırma modeli (yerel paket, ölçülerek)  |
| Vokal var/yok zaman çizgisi                          | Söz zamanı olan şarkılarda dolaylı                              | Vokal etkinliği (ayrıştırmadan ya da söz zamanından); iki vokal üst üste binmez                                                |
| Ton, makam, akor ve armonik gerilim                  | Ton (Batı kalıbı) var; karne 46,5 (red)                         | §10: ton karnesi, makam, akor/gerilim                                                                                          |
| Enerji eğrisi ve "ruh hâli"                          | Enerji eğrisi var                                               | Set kurgusu için şarkı başına enerji imzası (giriş, zirve, çıkış)                                                              |
| Tını/stil benzerliği                                 | Yok                                                             | F2; ölçülerek (GTZAN k-NN); gerekirse açık bir ses gömme modeli (lisansına göre programda ya da yerel pakette)                 |
| Tür                                                  | Kütüphanede yok                                                 | Etiketten okuma (F1) + tını sınıflaması                                                                                        |

**DJ bilgisi:** geçiş stilinin seçimi (uzunluk, bas takası, yankı, tempo esnekliği) B1/B2'de ölçülen gerçek DJ
davranışından türe göre öncül olarak alınır; kurallar elle uydurulmaz, veriyle ayarlanır ve kaynağı iddia defterinde
durur. **Kendini sınama:** her planlanan geçiş çalmadan önce arka planda ölçülür (F5); kötüyse plan değişir.
**Hız:** ağır analiz (ayrıştırma modeli gibi) düşük öncelikle, bilgisayar boştayken ve bir kez yapılır, sonucu
önbellekte kalır; süresi sahibinin bilgisayarında ölçülmeden söz verilmez.
