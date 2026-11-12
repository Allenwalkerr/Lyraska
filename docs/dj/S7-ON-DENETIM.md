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

## Sonuçlar

(ölçümden sonra doldurulacak)
