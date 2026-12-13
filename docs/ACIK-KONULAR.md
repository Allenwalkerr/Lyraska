# Açık konular

Her oturumda `CLAUDE.md` ve `BILGI-BIRIKIMI.md`'den sonra okunur. Yalnızca **şu an açık** olanlar durur: iş bitince
satır silinir (ayrıntısı devir notunda kalır), yeni iş ya da soru gelince eklenir. Sınır 60 satır (`check:docs`).

## İş sırası (proje sahibinin kararı, 29 Ekim 2026)

Birleşmemiş işlerin kodu ve iş tanımları: `docs/arastirma/is-tanimlari/README.md` (yedek dallar).

0. **Kalite ödünü taraması** (12 Aralık; lisans eleme ölçütü değil; [`RAPOR.md`](arastirma/kalite-taramasi/RAPOR.md)): (parça parça ölçü,
   planlayıcının düzensiz ölçüden kaçınması ve 60 sn örtüşme tavanı bitti; ritim ve davul modellerinin 20 dk tavanı 4 saate çıktı; ton bilerek kalır: saatlik sette tek ton anlamsız, paketsiz ton sınırsız; söz modelinin tavanı 1 saat) hizalamanın bellek bütçesi (`MAX_CELLS`: 1 saatte ~830 harf) → drop gerçek veride → Ö-Y2 → CLAP + sesten tür → ritim final0 → söz fp32/1B/RoFormer → AAC.
1. **DENETIM-3 §5.2** (`docs/DENETIM-3.md`; D1-05, D1-02, D1-03, ARY-04, ARY-07/08/18 ve DSP-06/07 düzeldi; kalan
   Düşükler sona: sahibinin kararı 10 Kasım), sonra `docs/arastirma/plan-taramasi/README.md` öncelik listesi (yedek dallar silinmez).
2. Kaynak ayrıştırma (6 Kasım kararı: modeller yalnızca sahibinin bilgisayarında, harmanlanabilir): MUSDB18-HQ ikinci tur
   sahibinin kararıyla 16/50 şarkıda durdu (`musdb/SONUC-2.md`: SCNet ve BS-RoFormer HTDemucs'tan iyi, basta değil; harman
   üstün değil); kalan 34 şarkı sahibinin GPU'sunda, sonra başlangıç F1 + zarf, kazananın yolu. HRPS (#222) klasik yedek.
   Davul (13 Kasım, sahibi: "ADTOF, sonra Demucs"; LarsNet yok): Davul paketi 1. parça (üretim, paket, önbellek) ve 2. parça (Görsel Yönetmen'e bağlama, `davul-olcum/PAKET-SONUC.md` §6) yapıldı; sahne tepkisi: sahibi "Hiçbiri şimdilik" (örnekler `lyraska.davulTaslak` bayrağında,
   `docs/gorsel/davul-taslak/`). Açık küçük: 1. parçadan kalan sınırsız açma. HTDemucs + ADTOF ölçüldü (`davul-olcum/FUZYON-SONUC.md`); sonra F4 (Demucs→ADTOF + LarsNet kick) yeni ön kayıtla ikinci sette ve HTDemucs'u tract'ta çalıştırma (STFT dışarıda).
3. **Otomatik DJ** (Faz 6–7; `docs/dj/`: plan `YOL-HARITASI-TASLAK.md`, seçim `SECIM-ARASTIRMASI.md`, geçiş
   `docs/arastirma/akilli-gecis/`). Akıllı geçiş P1–P5, S1, S2, beğen düğmesi, S4 sessiz seçici ve P6
   ön çalışması (#277, öneri Signalsmith Stretch) birleşti. Akıllı geçiş düğmesi (#287) ve F6 Otomatik DJ paneli v1 (#292) birleşti. P7 yankı/süzgeç yapıldı (`OutroEffect`, varsayılan kapalı; kör geçiş testinde iki türü var, varsayılan sahibinin tercihine göre, SB-15; bağımsız inceleme 6 Aralık: kritik bulgu yok). F5 ses denetimi gerçek müzikte kabul edilmedi, ürüne bağlanmaz (M1c, F5b). P6 Bungee birleşti (#355, akan germe #358); çalmaya bağlandı (`TempoMatch`, varsayılan varispeed; bağımsız inceleme yapıldı); kör testte "Germeli ↔ varispeed" türü var (sahibinin Test 2'si, DOGRULAMA H13; bağımsız inceleme 7 Aralık); 4. parça: germe ayarında %4'e kadar hizalama (#365; BAGLAMA §7, %5 ölçümde tutmadı). **12 Aralık taraması, sıra** (sahibi: "kaliteden ödün yok, başla bitir"): (a) ~~albüm, liste, tür, yıl, klasörden set~~ yapıldı; (b) ton uyumu uyarısı ve planlayıcının tonu görmesi; (c) tını CLAP tam hassasiyet (fp32, kurulumda; dört koşul S3C-SONUC, 4. koşul sahibinin kütüphanesi); (d) geçişte LUFS ölçümü; (e) çift başına elle ayar ve "geçişi dinle"; P8 önizlemeyle. Sonra Sahneler v2 (yeni sahne önce
   seçenek + önizlemeyle sorulur), en son Faz 8 karnesi; v1.0 çıtası Faz 8'den sonra (6 Kasım).
4. En son: drop v2, karar **B** (ikisi programda, varsayılan eski, İşaretle'de yan yana; sahibinin işaretiyle seçim;
   `-yedek-drop` dalındaki `docs/arastirma/drop/DURUM.md`); önce DnB temposu (sürekli sub bas
   kick kanıtını örtüyor, `tempo.rs`) ve hip-hop drop'u; maksumda yanlış aksak (`meter.rs`).

Açık küçük işler (bulut): M1b/M1c sonrası (6 Aralık, `docs/dj/M1C-IKI-ASAMALI-KAPI.md`: bayrak kalır, çift kesinliği 0,77 / 0,87 < 0,95; ses denetimi gerçek müzikte kabul edilmedi): F5b (vuruşa katlı) da kabul edilmedi, sesle 10 ms hassasiyet bu yöntemlerle yok (`docs/dj/F5B-KATLANMIS-DENETIM.md`); Bungee çalmaya bağlandı (P6 2. parça; tempo oktavı ertelendi, etkisi küçük); ses denetimi için davul paketinin bas davul zarfı sahibinin bilgisayarında; ton ölçümü (≥ %80) hiç yapılmadı. **Ton oylaması EDM dışında ölçüldü** (11 Aralık, `arastirma/fuzyon-olcum/SONUC-TON-2.md`): uzlaşı FMAK'ta (EDM dışı) +1,5 kazandırdı; "EDM ise madmom, değilse uzlaşı" kapısı kabul. EDM'yi tanıma ölçüldü (`SONUC-EDM-KAPI.md`): dosyanın tür etiketiyle kapı kabul (FMAK +0,9…+1,4, GS −0,2); öneri "etiket yoksa madmom" (Kb), ses kuralı ayırmıyor. Kapı Kb ürüne bağlandı (`key::key_route`, libKeyFinder yalnızca uzlaşıda; Türkçe "Elektronik"/"Tekno" de EDM, ölçülmedi; paketli ton sürümü `key_net` 3); açık: uzlaşının güveni (şimdilik ağınki), paketsiz kapı ölçülmedi (bgate kalır).

## Proje sahibinden beklenenler: en sona, sahibinin bilgisayarında

Sahibinin kararı (11 Kasım, `BILGI-BIRIKIMI.md`): bunlar en sonda; o zamana kadar sahibi beklenmez:

- `docs/dj/YEREL-OTURUM.md` (Y1, Y2; yalnızca D:), gerçek çiftte planlı geçiş ve bas takası (kör tercih: 20 çiftte
  < 12 ise bas takası varsayılan olmaz), Faz 8 ölçümleri, kör testler.
- DOGRULAMA: A7–A15, B6/B11 bit-perfect (sesi kısık), B12b/B12c/B12d. Yapı: SongFormer'ı yerel "Yapı paketi" olarak bağlama kararı, sahibinin bilgisayarına geçince (sahibinin tahmini: Aralık 2026 ortası) hız/bellek ve 300 şarkı ölçüldükten sonra (DOGRULAMA I8; ara sonuç `yapi-olcum/SONUC.md`).
- Denensin: Davul paketi (I5), "Sözü internette ara", "Kendi resmin" söz ayarları, ritim modeli (kütüphane bir kez yeniden analiz;
  Türk aksak/maksumda ölçü ve tempo), 5–10 Türkçe şarkıda söz hizalama (paket test sürümü sayfasında; `docs/arastirma/soz-hizalama/`).

## Ele alınmayı bekleyen geri bildirim ve bulgular

- Söz kayması (sahibi, 7 Kasım): Sean Paul – Mad Love'da satırlar kayıyor, panel "çoğu oturmadı" diyor (82 satır, çok
  tekrar eden "Watch the tempo"). Ses dosyası elimde yok.
- Güvenlik uyarıları (Scorecard): SAST, Branch-Protection ve Pinned-Dependencies (#13, #14) sonraki taramada kapanmalı;
  Code-Review, Binary-Artifacts "Won't fix"; Vulnerabilities (Linux'a özgü GTK), Fuzzing, CII-Best-Practices sonra.
- Sahne denetimi `ERR_CONNECTION_REFUSED` (3 kez): önlem `127.0.0.1` + ağ hatasında tek yeniden koşu; bir süre düşmezse kapat.
- Test kalitesi: mutasyon ayıklaması sürüyor (`AYIKLAMA.md`; sırada decode, tempo, beats).
- Kanal sırası (`iddia-denetimi/LISTE.md` 11): ALAC, FLAC maskesi, PCM CAF düzeldi; kalan sınır: ALAC/AAC CAF tanımı yok sayılır. Kütüphane renk düzeyi sorusu cevapsız (`docs/arastirma/kutuphane-arastirma.md`).
- Köy işi (656 şarkı; `docs/arastirma/koy-isi/`): açık: Armin, Discobitch, DnB/Skillet 2×, ölçü güveni şarkıların
  yarısında < 0,5; kapak temizliği. Söz "oturmadı" hükmü ≈ %87 doğru, eşik değişmedi.
- Drop (sahibi, 23 Ekim): sahibinin şarkılarıyla doğrulanacak (A15). Açık (öncelikli): maksumda, Türk pop'unda,
  swing'li hip-hop'ta ve breakbeat'te yanlış aksak (2+3, 3+2), tempo yarıya düşüyor (`meter.rs`).

## Unutulmuş işler (11 Kasım taraması; ayrıntı `docs/arastirma/belge-taramasi/`)

- Yedek (#298), medya tuşları ve sürdürme (#291), "Birlikte aç" (#297), "Sıradakine ekle" (#281) birleşti; sahibi kendi
  bilgisayarında dener (DOGRULAMA F3, H, I). Kör geçiş testi (M4a): çekirdek ve "Geçiş" sekmesi yapıldı; sahibi dener (DOGRULAMA I3).
- Karneler: ton, yapı, DJ'e hazır, tını (S3). Eski `mutasyon-*`/`-yedek-*` dallarından içeriği `main`'de olanlar silinecek.
- Faz 0 Orta bulguları: KAP-03 izin kapısı, BEL-01 indirme linki, YAY-01/02 kurulum CI'da açılmıyor, CODEOWNERS;
  `indexing_slicing` kuralı; oturum içi sarma gecikmesi (N10) hâlâ şikâyet mi.
