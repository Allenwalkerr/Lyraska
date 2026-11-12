# S7 hafif: seçici geçişin motorca yapılabilirliğini bilsin (12 Kasım 2026)

Sorun (`DURUM-12-KASIM.md` §2 sapma 2): seçici %6'ya kadar tempo farkını tam uyum sayıyor, planlayıcı
(`audio/transition_plan.rs`) yalnızca ≤ %2'de, iki şarkı da "DJ'e hazır", 4/4 ve ölçüsü güvenilirken hizalıyor. Otomatik
DJ setlerinde kaç geçişin `Safe`'e (hizasız) düştüğü hiç ölçülmedi. Bu not **ölçümden önce** yazıldı; sonuçlar sonda.

## Yöntem (ölçümden önce)

**Veri.** Sentetik kütüphane testleri (%90 "hazır") gerçeği temsil etmez: GTZAN'da "hazır" oranı ~%30 (M1b). Bu yüzden
M1b'nin modelli GTZAN koşusunun satırları (`docs/arastirma/ritim-olcum/gtzan-izgara-modelli-2026-11-12.jsonl`, 998
parça; ürün modelle geliyor) şarkı başına **olduğu gibi** alınır; şarkılar sentetik karttır:

- Gerçek (satırdan): yuvarlanmamış tempo (`izgara_bpm_tam`; yoksa tempo yuvarlı `bpm`, ölçüm hatası ∞ = planlayıcıda
  "analiz eksik"), "DJ'e hazır" (`dj_hazir`), ölçü (`olcu`), aksak, değişken tempo, ölçü güveni, uydurma artığının %95'i.
- Sentetik (tohumlu): süre 180–300 sn (GTZAN 30 sn'dir; 16 ölçülük geçiş sığmaz), ölçü başları tempoya göre düzenli,
  dört bölüm (giriş, drop, gövde, çıkış), enerji 0,1–0,95, ton ve güveni, LUFS −9 ± 3, sanatçı (`n / 6` ad), dinleme
  geçmişi yok. Tempo ölçüm hatası `bpm_rel_error`, satırın artığıyla tam şarkı boyunca tek bölümlü ızgaradan hesaplanır
  (varsayım: 30 sn'deki artık bütün şarkıda aynı).
- İki kütüphane: **G-hepsi** (998) ve **G-dans** (disco, hiphop, pop, reggae: 398; Otomatik DJ'in asıl işi).

**Setler.** 30 şarkı, dört eğri (yükselen tek tepe, yükselen, dalga, zirve ortada); **ayar tohumları 1–5**, **sınama
tohumları 6–10** (ağırlık yalnızca ayar tohumlarında seçilir). Kütüphane başına bölüm başına 20 set × 29 = 580 çift.

**Sonuç.** Her ardışık çift, ürünün kendisiyle aynı çağrıyla planlanır: `plan_transition(giden, gelen,
PlanConfig::default())`. `Aligned` / `Safe` sayılır; `Safe`'in nedeni planlayıcının sırasıyla ilk takılan kural: analiz
eksik, DJ'e hazır değil, değişken tempo, aksak, 4/4 değil, ölçü güveni, tempo farkı > %8, kayma (%2–8: varispeed yok,
10 ms bütçesi en kısa 4 ölçüye de yetmez), geometri (kurallar geçti ama cümle başı ya da süre yok). Kıyas: kütüphanenin
**rastgele çiftlerinde** hizalı oranı (kütüphanenin izin verdiği) ve hizalanabilir şarkı oranı.

Ölçütler: `Safe` oranı ve nedenleri; set başına hedef eğri korelasyonu (en küçük, ortalama); zor çift oranı
(`pair_hardness`); tempo farkı ≤ %6 olan çift oranı (M3); 5 ardışık şarkıda aynı sanatçı sayısı.

## Tasarım ve ağırlık seçimi (ölçümden önce)

Seçenek (b): planlayıcının çift kararını veren saf yüklem (`transition_plan::alignment_block`, planlayıcının kendisi de
onu kullanır; büyük diziler gerekmez) kartın alanlarıyla çağrılır; `Safe` çıkacak çifte `−w_safe` ceza. (a) ayrıca
gerekmez: (b) ≤ %2 ile %2–6 ayrımını zaten içerir; tempo terimi ve M3'ün %6 penceresi değişmez.

**Ağırlık seçimi:** adaylar {0; 0,1; 0,2; 0,3; 0,5; 0,8; 1,2}. Ayar tohumlarında koruma şartlarını geçen adaylar arasında
iki kütüphanenin ortalama `Safe` oranı en düşük olana 2 yüzde puanından yakın olan **en küçük** ağırlık seçilir.
Koruma şartları: iki G kütüphanesinde her setin korelasyonu ≥ 0,8; G'lerde zor çift oranı ağırlık 0'dakinden büyük değil;
mevcut S4 testleri (300 şarkı korelasyon ≥ 0,8, zor çift ≤ %10, zor kütüphane ≤ %10) geçer.

## Kabul ölçütü (önceden)

Sınama tohumlarında, iki G kütüphanesinde ayrı ayrı:

1. `Safe` oranı bugünkü seçiciye (aynı tohum ve eğri) göre **en az 10 yüzde puanı** düşer ve set başına eşleştirilmiş
   işaret testinde (`Safe` sayısı azalan set ↔ artan set, eşitler atılır) tek yönlü p < 0,01.
2. Her setin hedef eğri korelasyonu ≥ 0,8 (S4 kabulü).
3. Zor çift oranı artmaz; mevcut S4 sentetik testleri (≤ %10) geçer.
4. M3: tempo ≤ %6 çift oranı en çok 2 puan düşer; 5 ardışık şarkıda sanatçı tekrarı 0; 40 000 şarkıda süre bütçesi
   (iş sayısıyla) tutar.

Tutmazsa ağırlık ürüne girmez; sonuç olduğu gibi yazılır.

## Ek: çeşitlilik koruması (ilk taramadan sonra, sınama tohumlarına bakılmadan)

İlk tarama (ayar tohumları) cezanın **tohumlar arası çeşitliliği** düşürdüğünü gösterdi: mevcut test
`buyuk_kutuphanede_kisa_liste_dalinda_determinizm_ve_kilit` düştü (iki tohum aynı seti verdi); 1500 şarkılık sentetik
kütüphanede iki tohumun setlerinde ortak şarkı oranı 0,23 → 0,95. "Set öner"e yeniden basınca başka set gelmesi
ürünün özelliğidir; önceki koruma şartları bunu kapsamıyordu. Bu yüzden **sonradan** eklendi:

- Tohumlu çeşitlilik payı `v` (her adımda şarkıya `v × tohumdan 0..1`); adaylar {0; 0,03; 0,06; 0,1; 0,15}.
- Yeni koruma: ayar tohumlarında tohumlar arası ortak şarkı oranı bugünkü seçicininkinden (w = 0, v = 0) büyük değil:
  G-hepsi, G-dans ve sentetik 1500'lük kütüphanede (sentetik 300'lük küçük kütüphanede bugünkü 0,77 zaten yüksek, o da
  aşılmaz).
- Seçim: koruma şartlarını geçen (w, v) çiftlerinden, iki G kütüphanesinin ortalama `Safe` oranı en düşüğe 2 puandan
  yakın olanlar arasında en küçük w, sonra en küçük v. M3 sanatçı penceresi (5 ardışık şarkı) taramadan önce koda
  alınır; tarama o kodla yapılır.

## Ek 2: çeşitlilik payının biçimi (sınama tohumları bir kez görüldükten sonra)

Kurala göre seçilen w = 0,2, v = 0,1 sınama tohumlarında kabulü geçti, ama mevcut test
`sevilen_sarki_buyuk_kutuphanede_kisa_listeye_girer` düştü: her adımdaki 0..0,1'lik pay, tercih teriminin en büyük
katkısından (0,12 × 0,45 ≈ 0,055) büyük; eşit şarkılar arasında beğenilen şarkı artık seçilmiyor. Bu yüzden payın
biçimi değişir: **yalnızca açılış şarkısına** (konum 0; başlangıç verilmişse etkisiz) `v_open × tohumdan 0..1`; sonraki
adımlar puana sadık kalır, çeşitlilik açılıştan yayılır. Adaylar v_open ∈ {0,1; 0,2; 0,3; 0,5}, w ∈ {0,2; 0,3}; seçim
kuralı ve koruma şartları Ek 1'deki gibi, ayrıca mevcut testlerin hepsi geçer. Sınama tohumları (6–10) görüldüğü için
son kabul **yeni tohumlarla (11–15)** yapılır; 6–10'un sonucu da raporlanır.

## Sonuçlar (12 Kasım 2026)

Komut: `cd src-tauri && cargo test --lib selector::gtzan_tests -- --nocapture` (tarama: `LYRASKA_S7_TARAMA=1`).
"Bugünkü" = S7 terimleri kapalı (w = 0, v = 0), sanatçı penceresi yeni; gerçekten eski kodla (sanatçı penceresi 3, cezalı)
ilk taramada ayar tohumlarında G-hepsi %59,5, G-dans %79,3 güvenli geçiş ölçüldü (aynı düzey).

**Ön denetim = planlayıcı:** iki kütüphanede 20 000'er rastgele çiftte kartla verilen karar planlayıcının kendi
kararıyla (neden dahil) birebir aynı; "kurallar geçti ama plan güvenli" (geometri) 0. Rastgele çiftte hizalı oran
G-hepsi %0,6, G-dans %2,4; hizaya uygun şarkı (hazır + 4/4 + ölçü güveni) %28,3 ve %56,4.

**Son kabul, sınama tohumları 11–15** (kütüphane başına 20 set × 29 = 580 çift):

| Kütüphane | Seçici  | Güvenli geçiş       | Nedenler                     | Korelasyon en küçük / ort. | Zor çift | Tempo ≤ %6 | 5'lik pencerede sanatçı | Tohumlar arası ortak |
| --------- | ------- | ------------------- | ---------------------------- | -------------------------- | -------- | ---------- | ----------------------- | -------------------- |
| G-hepsi   | bugünkü | 355/580 = **%61,2** | %2–8 kayma 310, 4/4 değil 45 | 0,992 / 0,994              | %0       | %100       | 0                       | 1,00                 |
| G-hepsi   | S7      | 0/580 = **%0**      | —                            | 0,967 / 0,984              | %0       | %100       | 0                       | 0,60                 |
| G-dans    | bugünkü | 455/580 = **%78,4** | %2–8 kayma 425, 4/4 değil 30 | 0,992 / 0,995              | %0       | %100       | 0                       | 1,00                 |
| G-dans    | S7      | 4/580 = **%0,7**    | %2–8 kayma 4                 | 0,964 / 0,981              | %0       | %100       | 0                       | 0,77                 |

İşaret testi: iki kütüphanede 20 set iyileşti, 0 kötüleşti, p = 9,5·10⁻⁷. İlk sınama tohumları (6–10): G-hepsi %0, G-dans
%0,5. **Kabul ölçütü 1–4 tuttu.** Bugünkü seçici "hazır olmayan" şarkıları zaten eliyordu (zor çift cezası); kalan
kaybın nedeni %2–6 tempo penceresi ve kartın ölçüyü bilmemesiydi (hazır ama 2/4 ya da 3/4 şarkılar).

**Seçilen ağırlıklar:** `safe_transition = 0,2`, `variety = 0,5` (yalnızca açılış). Sentetik S4 kütüphaneleri: korelasyon
en küçük 0,941 (≥ 0,8), zor çift 0/290, zor kütüphane 9/90 (%10, sınırda), LUFS sıçraması 6/90.

Tablodaki "tohumlar arası ortak" sütunu aynı eğrinin beş sınama tohumu arasındadır; çeşitliliğin sabit ölçümü aşağıda.

## Ek 3: inceleme sonrası (12 Kasım 2026, bağımsız Opus incelemesi)

**Çeşitlilik ölçümü kuruluma bağlı çıktı.** Ek 1'deki "1500'lük sentetikte ortak şarkı 0,21 → 0,60" sayısını üreten
kurulum (20 şarkı, tohum 1–10, geçici test) kodda kalmamıştı; inceleyen kendi kurulumuyla ters yön buldu. Ölçüm artık
**sabit kurulumla** testtedir (`gtzan_tests::cesitlilik_ve_kapsam_sabit_kurulumda`: varsayılan eğri, 30 şarkı, tohum
1–10). Bu kurulumla:

| Kütüphane     | Seçici  | Ortak şarkı | Farklı şarkı (10 set) | Hizaya uygun: kütüphane / seçilen | Açılış enerji farkı |
| ------------- | ------- | ----------- | --------------------- | --------------------------------- | ------------------- |
| G-hepsi       | bugünkü | 1,00        | 30                    | %28,3 / %100                      | 0,008               |
| G-hepsi       | S7      | 0,56        | 84                    | %28,3 / %100                      | 0,036               |
| G-dans        | bugünkü | 1,00        | 30                    | %56,4 / %100                      | 0,002               |
| G-dans        | S7      | 0,60        | 69                    | %56,4 / %100                      | 0,037               |
| sentetik 300  | bugünkü | 0,84        | 44                    | %78,0 / %100                      | 0,009               |
| sentetik 300  | S7      | 0,55        | 74                    | %78,0 / %100                      | 0,062               |
| sentetik 1500 | bugünkü | 0,79        | 52                    | %80,3 / %100                      | 0,004               |
| sentetik 1500 | S7      | 0,31        | 117                   | %80,3 / %100                      | 0,016               |

- Ek 1 koruması belgedeki (eski) kurulumda tutmamıştı; sabit kurulumda dört kütüphanede de tutuyor. Yani sonuç kurulum
  bağımlıdır. **Karar** (Claude'un, sahibinin "vizyon kararları" yetkisiyle): S7 ağırlıkları kalır, çünkü gerçek
  dağılımlı G kütüphanelerinde çeşitlilik ve kapsam iyileşiyor (bugünkü seçici G'lerde her tohumda aynı seti veriyordu).
  Yeni ağırlık araması yapılmadı.
- **Sonradan eklenen regresyon denetimi:** G-hepsi ve G-dans'ta S7'nin ortak şarkı oranı bugünkünden **küçük** olmalı
  (eşitlik yetmez: çeşitlilik payı 0 iken ceza tek başına 1,00'de bırakıyor; bozmayla sınandı).
- **Bilinen bedel:** açılışa 0,5'lik pay açılış şarkısının enerjisini eğrinin başından biraz uzaklaştırıyor (yukarıdaki
  son sütun); inceleme ayrıca beğenilen şarkının nadiren açılış olduğunu gördü (ölçmedim). Alternatif, sonraki iş: pay
  yerine "önceki önerinin şarkılarına ceza".
- **Planlayıcının gerekçe metni:** inceleme eski/yeni `plan_transition`'ı 400 000 rastgele çiftte karşılaştırdı: tür,
  noktalar, ölçü, örtüşme ve oran aynı; metin 105 çiftte değişti. Durum: 16 ölçü kaymadan engellenir, 8 ve 4 ölçüde cümle
  başı yoktur. Eski metin "…10 ms'den fazla kayar" diyordu (yanlış: kısa seçenekler kaymıyordu); yeni metin "uygun cümle
  başı bulunamadı". Test: `uzun_secenek_kayip_kisada_cumle_basi_yoksa_gerekce_dogru`.
- **Gerekçe:** ≤ %2 ama tempo ölçümünün payı yüzünden kayan çift artık "tempo ölçümü yeterince kesin değil, geçiş vuruşa
  hizalanmaz" der (önce yalnızca "yakın tempo").
- **Bütçe testi:** sınır kodun sabitlerinden hesaplanıyordu (kısa liste 600 → 5000 bozması geçti); artık sabit sayı.

## Kapsam

Hizaya uygun olmayan şarkılar (G-hepsi 716/998, G-dans 174/399) setlere **hiç girmiyor**: seçilenlerin %100'ü hizaya
uygun (yukarıdaki tablo). Bu S7'den önce de böyleydi (zor çift cezası). Sahibinin kütüphanesinde "DJ'e hazır" oranı
GTZAN'daki gibi ~%30 ise şarkıların çoğu Otomatik DJ'de çalmaz. Plandaki çözüm yolları: P6 (perdeyi bozmadan zaman germe:
hizalanamayan çiftler de planlanır) ve "DJ'e hazır" eşiğinin Y1 doğrulaması (M1b: bugünkü eşik kesinlik 0,93, TPR 0,39).

## Sınırlar

- GTZAN 30 sn parçalar; süre (180–300 sn), ölçü başları ve bölümler sentetik.
- Tempo ölçüm hatası (`bpm_rel_error`) 30 sn'lik artıkla ama 180–300 sn'lik tek bölüm üzerinden hesaplandı: gerçek 30 sn
  uydurmasınınkinden ~20 kat küçük. Ölçüm hatası yüzünden kayan çiftler bu yüzden az görünebilir; **etkisi ölçülmedi**.
- Ön denetim cümle başı ve süreye bakmaz (tam uzunluklu sentetik şarkıda ölçülen payı 0; gerçek şarkıda ölçülmedi).
- Sahibinin kütüphanesinin tür karışımı farklı. Gerçek setlerde M2 (vuruş ≤ 10 ms) ölçülmedi.
- Yan bulgu: M3 sanatçı penceresi (5 ardışık) tek başına zor sentetik kütüphanede zor çifti 6/90'dan 12/90'a çıkarıyor
  (14 sanatçı, 72 şarkı, 4 tempo kümesi); S7 terimleriyle 9/90.
