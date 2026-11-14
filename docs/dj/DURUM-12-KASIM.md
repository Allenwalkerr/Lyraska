# Otomatik DJ (Faz 6–7) durum haritası — 12 Kasım 2026

Kaynak: bağımsız Opus ajanının belge + kod taraması (`origin/main` 51cdf8a). Kısaltmalar: YOL =
`docs/dj/YOL-HARITASI-TASLAK.md`, SEC = `docs/dj/SECIM-ARASTIRMASI.md`, OLC = `docs/dj/OLCUM-PROTOKOLU.md`, TAS =
`docs/arastirma/akilli-gecis/TASARIM.md`. Satır numaraları o kopyaya göredir.

## Ölçütler (M)

| Kod                      | Kabul                                                             | Durum        | Ölçüldü mü                                                                                                                    |
| ------------------------ | ----------------------------------------------------------------- | ------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| M1 ızgara zaman hatası   | sentetik ≤ 2 ms/60 sn; GTZAN ortanca (YOL:52)                     | araç main'de | sentetik ≤ 0,55 ms; GTZAN hayır                                                                                               |
| M1b "DJ'e hazır" bayrağı | GTZAN AUC ≥ 0,8; öldürme < 0,7 (YOL:53,148-152)                   | kod #261     | hayır (bulutta yapılabilir)                                                                                                   |
| M2 geçiş nesnel ölçüsü   | vuruş %95 ≤ 10 ms, bas ≤ +1 dB, ≤ 1 LU, ≤ −1 dBTP, tık yok        | #260/#266    | yalnız sentetik; gerçek çift yok (Y4)                                                                                         |
| M3 set ölçütleri         | tempo ≤ %6, sanatçı ≤ 5 ardışık, 656'da < 1 sn, 40 000'de < 60 sn | S4 #273, S7  | evet (sentetik + GTZAN satırları): süre iş sayısıyla, 5'lik pencere, güvenli geçiş %61 → %0 / %78 → %0,7 (`S7-ON-DENETIM.md`) |
| M4a kör çift tercihi     | 20 çiftte ≥ 15                                                    | yazılıyor    | hayır (sahibi)                                                                                                                |
| M4b "elle seçmiş gibi"   | 3×10'da ≥ %70                                                     | yok          | hayır (sahibi)                                                                                                                |

## Akıllı geçiş (P)

P1 #255 (kulak denemesi yok) · P2 #260 (ölçüldü) · P3a #261 (M1b yok) · P3b yok · P3c yok (cümle fazı; Raveform, Y3) ·
P4a #261 · P4b #264 (gerçek ≥ 20 EDM çifti ve %30 öldürme ölçülmedi) · P5 #265 (yalnız sentetik 12 sn; kör tercih yok)
· P6 ön çalışma #277 + ölçüm ve karar (13 Kasım, [p6-germe/SONUC.md](../arastirma/p6-germe/SONUC.md): öneri Bungee (sonradan kalite kararı; ön kayıtlı okuma Signalsmith'i seçerdi), Signalsmith ikinci aday, iki zorunlu kör tercih; Rubber Band ölçüde geride; ürüne bağlanmadı) · P7, P8 yok · düğme #287, #289.

## Otomatik DJ (F, S)

F1=S2 #271 (~12 ms Linux) · F2=S3 1. parça ölçüldü, **red** (GTZAN fault-filtered k-NN %48,6 < %60; rastgele kat %66,1; `analysis/timbre.rs`, `docs/arastirma/tini-olcum/`) → **S3b kabul** (13 Kasım: LAION-CLAP %86,6, CC0, programa girebilir; %86,6 üst sınır tahmini: GTZAN türleri modelin eğitim etiketi, sızıntısız ölçüm: **S3c**, 2023-06 sonrası Jamendo, sanatçıya göre bölme: CLAP %66,7 sınırda kabul, tam kapsamayla %75,6, alt tür %50,9 < %70 → kısmi kabul; PANNs/EffNet/MERT red; `docs/arastirma/tini-olcum/S3C-SONUC.md`); tını terimi 2. parçaya kadar 0 · F3=S4 #273 (korelasyon 0,982–0,993, zor çift %6,7) · F4 yok
(çekirdek planlıyor) · F5=S7 ön denetim yok (≥ %90 M2) · F6 dalda (`dj-panel-2`), K8 önizleme yok · S1 #269 · beğen
#272 · S5 yok · S6 yok (8 hafta).

## Kod–plan sapmaları

1. Güvenli geçiş: plan "şüphede düz geçiş", kod düğme açıkken plansız çifti boşluksuz çalıyor ("düz geçiş istemiyorum"
   kararıyla uyumlu; ROADMAP/YOL güncellenmemiş).
2. **Giderildi (S7 hafif, `docs/dj/S7-ON-DENETIM.md`):** seçici çifti planlayıcının `alignment_block`'uyla sınar, güvenli
   geçişe düşecek çift cezalı; GTZAN satırlarıyla güvenli geçiş %61,2 → %0 (G-hepsi), %78,4 → %0,7 (G-dans). Eski not:
   **Seçici–motor uyumsuz:** seçici %6 tempo farkını tam uyum sayıyor (`score.rs:57`), motor yalnız ≤ %2'de hizalıyor
   (`transition_plan.rs:37`) → %2–6 çiftleri geçişsiz çalar; S7 ve "güvenli geçişe düşme oranı" yok. Panelin
   metni dürüstleştirildi (F6 v1 incelemesi): gerekçe ≤ %2'ye "hizalanabilir", %2–6'ya "geçiş vuruşa hizalanmaz"
   der; puan aynı kaldı (tutarlılık ayrı iş, aşağıda 4. adım).
3. Planlayıcı tonu görmüyor (`PlanInput`'ta ton yok; plan KeyMap istiyordu).
4. 8 ölçülük cümle hizası ölçülmeden ürüne girdi (`transition_plan.rs:61,349-352`; plan ≥ %60 doğru faz şartı koymuştu).
5. Seçicinin ton puanı yalnız Camelot × güven (kroma ilintisi yok).
6. Zor çiftte vokal yok; tür/yıl seçicide kullanılmıyor.
7. Giderildi: sanatçı penceresi 5 ardışık şarkı (M3), testli.
   **Kapsam (S7 sonrası da):** hizaya uygun olmayan şarkılar setlere hiç girmiyor (GTZAN satırlarıyla G-hepsi 716/998);
   sahibinin kütüphanesinde "DJ'e hazır" ~%30 ise şarkıların çoğu Otomatik DJ'de çalmaz. Yol: P6 (germe) ve eşiğin Y1
   doğrulaması (`S7-ON-DENETIM.md` "Kapsam").
8. F4: plan `set_next(path, plan)` diyordu; kod `refresh_plan` ile çekirdekte yapıyor; çift başına elle düzeltme yok.
9. **Giderildi:** dinleme günlüğünde "Otomatik DJ" bağlamı (`StartReason::AutoDj` = 6, göçsüz). Sıranın her yeri DJ
   işaretini taşır (`Queue.autoDj`); arayüz açılışta ve sıradakini bildirirken söyler, çekirdek boşluksuz/planlı geçişte
   ve kendi açışında bildirilen yolun işaretine bakar. Eski sürüm bilinmeyen kodu okumaz, yedekte olduğu gibi taşır
   (testle kanıt: `bilinmeyen_baslangic_kodu_yedekte_korunur_…` eski kodda da geçer). S6 notu: `SECIM-ARASTIRMASI.md` §8.
10. Ağırlıklar: plan "tını > tempo > ton"; kodda hedef 0,30 > tempo 0,25, tını 0.
11. **Giderildi:** süreyle istenen set 200 şarkı tavanını aşıyordu (tavan yalnızca sayı isteğinde uygulanıyordu; seçicinin
    kendi tavanı 2000). Ortalama < 108 sn şarkılarla panelin 360 dk'sı, < 180 sn ile çekirdeğin 600 dk'sı 200'ü aşıyor,
    o sette "Buradan değiştir" her adımda "Set çok uzun" hatası veriyordu. Artık `SelectionRequest::max_tracks` sayı ve
    süre isteğine aynı uygulanır; set 200'de durur ve notta "600 dakika istendi; set en çok 200 şarkı olabildiği için
    6 sa 40 dk süren set kuruldu" yazar (`auto_dj/tests.rs` `sureyle_*`).

Belge çelişkileri: DJ sayısı (20/36/8+12); kör test boyu (20 vs 30 çift; M4b ↔ S5; 20 çiftte güç 0,62); K9 ve DOGRULAMA
B18/H10 eskimiş; TAS:6-9 eskimiş; ROADMAP birkaç satır eskimiş; ACIK:17 P7'yi P6'dan önce yazıyor; YOL hâlâ "taslak".

## Ölçülmeden varsayılan olanlar

Bas takası `DEFAULT_ENABLED = true` ve ayarları (200 Hz, −30 dB, 60 ms); "DJ'e hazır" eşikleri (8/20/40 ms, 32 vuruş, 0,8);
ölçü güveni ≥ 0,5; 10 ms kayma (bilinçli mühendislik hedefi); varispeed ≤ %2 (sahibinin kararı, ABX yok); tempo hata
tabanı; 8 ölçülük faz; çıkış noktası puanları; örtüşme sonrası hız; varsayılan eğri; seçici ağırlıkları, keşif %15, 90 dk,
sanatçı penceresi 3; ton güveni ≥ 0,35 (ton karnesi eşik önermedi, aşağıda); %6 tempo penceresi (B1'e dayanır ama motorla
uyumsuz). Ölçüme dayananlar: %8 tempo sınırı ve 16 ölçülük örtüşme (B1).

## Bekleyen sahibi soruları

K2 (8 DJ'den sonra dur?), ~~K5 (Rubber Band lisansı)~~ (13 Kasım: sahibi onayladı, eşit şartlarda ölçüldü, seçilmedi), K7 (tez seçimi; Aşama C yazılmadı), K8 (panel görünümü), K9 (geçiş
varsayılanı), ~~P6 kendi germe~~ (gerekmedi: Bungee ve Signalsmith kabulü geçti), §10 müzik teorisi yerleri, M1b < 0,7 çıkarsa modelin yeniden çalıştırılması.

## Sıradaki 5 adım (öneri)

1. M1 + M1b GTZAN/Ballroom ölçümü (kod yok; AUC ≥ 0,8, < 0,7 öldürme).
2. M4a kör geçiş aracı (yolda); düzeltmeler: aynı pencere, bas takası ayrı karşılaştırma, 30 çift/binom, Safe çiftler
   "atlandı".
3. F6 v1 PR'ı (main'e oturtma, K8 önizleme, ROADMAP/YOL).
4. ~~Seçici–motor tutarlılığı (S7 hafif); M3 assert'leri; "Otomatik DJ" bağlamı (yukarıda 9)~~ yapıldı.
5. ~~S3 tını vektörü + GTZAN karnesi~~ (yapıldı: red, %48,6); S3b (yerel paket gömmesi, aynı `tini_olcum degerlendir`);
   ~~ton karnesi~~ (yapıldı: red, 46,5; aşağıda); ardından P6 1. PR.

## Ton karnesi (12 Kasım 2026)

`docs/arastirma/ton-olcum/README.md` (yöntem önce, `afb7d74`): GiantSteps Key MIREX ağırlıklı puan **46,5** (GA
43,2–49,8; tam doğru %33,8; Camelot komşuluğu %56,1) → önceden yazılı kabul (≥ 59,30, KeyFinder) **red**. GTZAN 50,8.
Asıl hata minörü majör sanmak (GiantSteps minörlerinin %41'i). Güven eşiği kuralı (≥ t'de puan ≥ 74,6, kapsama ≥ %20)
hiçbir t vermedi: yeni eşik önerilmez. Öneri (uygulanmadı): seçicide ton ağırlığı düşürülsün ama 0'a değil (çift düzeyinde ton bilgi taşıyor: "komşu" bulunan çiftin %43,7'si gerçekten komşu, "komşu değil" bulunanın %16,9'u); iyileştirme ayrı iş.

## Ton paketi (13 Kasım 2026)

Madmom ton ağı yerel "Ton paketi" olarak ürüne bağlandı (`analysis/key_features.rs`, `key_net.rs`, `key_package.rs`;
Ayarlar → Ton paketi). Giriş Rust'ta madmom'la birebir: aynı int16'da özellik farkı ≤ 4,8·10⁻⁷, ton GTZAN 837/837,
GiantSteps 604/604; ürünün kendi çözme yoluyla 1440/1441 aynı ton, puan GiantSteps 73,0, GTZAN 69,8
(`docs/arastirma/ton-olcum/v2/PAKET-SONUC.md`). Güven p 0,30 ↔ ürünün 0,35'i; seçici aynı eşikle okur. Seçicinin ton
ağırlığı yeni tonla henüz yeniden ölçülmedi.

## Yapı karnesi (13 Kasım 2026; ara sonuç)

`docs/arastirma/yapi-olcum/` (ön kayıt önce, `e825257`): SongFormBench (Harmonix'ten 200 + Çince 100 şarkı),
mir_eval/msaf ölçüleri. Lyraska'nın kurulumdaki yolu (ritim modelli) BHX'te HR.5F 0,415, HR3F 0,621, PWF 0,568, Sf 0,604
→ eşikler (MSAF SF + 2D-FMC, Harmonix 0,264 / 0,599 / 0,549 / 0,589) **kabul** (Sf sınırda); işlev etiketi yok.
SongFormer (yayımlanmış sayıları yeniden üretti) HR.5F 0,708 / BC 0,689, Lyraska'dan +0,285; All-In-One +0,153. İkisi de
öneri kuralını geçti; **öneri SongFormer, yerel "Yapı paketi"** (MuQ ağırlığı CC BY-NC). DJ için: cümle başı bölüm
sınırına dayandığından ±0,5 sn'de doğru sınır 0,42 → 0,71; "nakarattan çık" gibi kurallar işlev etiketi ister.
Paketin ONNX/Rust yolu ve sahibinin bilgisayarında hız ayrı iş (`SONUC.md` §5).
