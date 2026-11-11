# Açık konular

Her oturumda `CLAUDE.md` ve `BILGI-BIRIKIMI.md`'den sonra okunur. Yalnızca **şu an açık** olanlar durur: iş bitince
satır silinir (ayrıntısı devir notunda kalır), yeni iş ya da soru gelince eklenir. Sınır 60 satır (`check:docs`).

## İş sırası (proje sahibinin kararı, 29 Ekim 2026)

Birleşmemiş işlerin kodu ve iş tanımları: `docs/arastirma/is-tanimlari/README.md` (yedek dallar).

1. **DENETIM-3 §5.2** (`docs/DENETIM-3.md`; D1-05, D1-02, D1-03 düzeldi; kalan ARY-04/07/08/18, DSP-06/07, Düşükler
   sona: sahibinin kararı 10 Kasım), sonra `docs/arastirma/plan-taramasi/README.md` öncelik listesi (yedek dallar silinmez).
2. Kaynak ayrıştırma (6 Kasım kararı: bütün modeller yalnızca sahibinin bilgisayarında, harmanlanabilir): ölçü aleti
   #226; MUSDB18-HQ'da HTDemucs, SCNet XL IHF, BS-RoFormer ve harman karşılaştırması sürüyor (SDR + başlangıç F1 +
   zarf), sonra kazananın yolu (tract ya da RTX 4050 için GPU: sahibine sorulur). HRPS (#222) klasik yedek.
3. **Otomatik DJ** (Faz 6–7; `docs/dj/`: plan `YOL-HARITASI-TASLAK.md`, seçim `SECIM-ARASTIRMASI.md`, geçiş
   `docs/arastirma/akilli-gecis/`). Akıllı geçiş P1–P5, S1 (dinleme günlüğü) ve S2 (tür/yıl etiketi, #271) birleşti. Yolda: beğen düğmesi, S4 sessiz seçici, F6 Otomatik DJ paneli (v1), P6 zaman germe ön çalışması (öneri:
   signalsmith-stretch). Sırada: S3 tını vektörü karnesi (GTZAN), P7 yankı/süzgeç. Sonra Sahneler v2 (yeni sahne önce
   seçenek + önizlemeyle sorulur), en son Faz 8 karnesi; v1.0 çıtası Faz 8'den sonra (6 Kasım).
4. En son: drop v2, karar **B** (ikisi programda, varsayılan eski, İşaretle'de yan yana; sahibinin işaretiyle seçim;
   `-yedek-drop` dalındaki `docs/arastirma/drop/DURUM.md`); önce DnB temposu (sürekli sub bas
   kick kanıtını örtüyor, `tempo.rs`) ve hip-hop drop'u; maksumda yanlış aksak (`meter.rs`).

Açık küçük işler (bulut): Opus çıkış kazancı (RFC 7845) uygulanıyor mu doğrulanacak; ton ölçümü (≥ %80) hiç
yapılmadı; CI kapıları KAP-01/KAP-04 (yolda); planlı geçiş testi yarışı (#264, #268 düzeltti) izlenir.

## Proje sahibinden beklenenler: en sona, sahibinin bilgisayarında

Sahibinin kararı (11 Kasım, `BILGI-BIRIKIMI.md`): bunlar en sonda; o zamana kadar sahibi beklenmez:

- `docs/dj/YEREL-OTURUM.md` (Y1, Y2; yalnızca D:), gerçek çiftte planlı geçiş ve bas takası (kör tercih: 20 çiftte
  < 12 ise bas takası varsayılan olmaz), Faz 8 ölçümleri, kör testler.
- DOGRULAMA: A7–A15, B6/B11 bit-perfect (sesi kısık), B12b/B12c/B12d.
- Denensin: "Sözü internette ara", "Kendi resmin" söz ayarları, ritim modeli (kütüphane bir kez yeniden analiz;
  Türk aksak/maksumda ölçü ve tempo), 5–10 Türkçe şarkıda söz hizalama (paket test sürümü sayfasında; `docs/arastirma/soz-hizalama/`).

## Ele alınmayı bekleyen geri bildirim ve bulgular

- Söz kayması (sahibi, 7 Kasım): Sean Paul – Mad Love'da satırlar kayıyor, panel "çoğu oturmadı" diyor (82 satır, çok
  tekrar eden "Watch the tempo"). Ses dosyası elimde yok.
- Güvenlik uyarıları (Scorecard): SAST, Branch-Protection ve Pinned-Dependencies (#13, #14) sonraki taramada kapanmalı;
  Code-Review, Binary-Artifacts "Won't fix"; Vulnerabilities (Linux'a özgü GTK), Fuzzing, CII-Best-Practices sonra.
- Sahne denetimi `ERR_CONNECTION_REFUSED` (3 kez): önlem `127.0.0.1` + ağ hatasında tek yeniden koşu; bir süre düşmezse kapat.
- Test kalitesi: mutasyon ayıklaması sürüyor (`AYIKLAMA.md`; sırada decode, tempo, beats).
- Genel tarama (#228): kalan ton, bölüm, sözler (`SENTEZ.md` §5); ritimde parça parça ölçü (`devlog/2026-11-07.md`).
- Kanal sırası (`iddia-denetimi/LISTE.md` 11): ALAC, FLAC maskesi, PCM CAF düzeldi; kalan sınır: ALAC/AAC CAF tanımı yok sayılır.
- Kütüphane renk düzeyi sorusu cevapsız (`docs/arastirma/kutuphane-arastirma.md`).
- Köy işi (656 şarkı; `docs/arastirma/koy-isi/`): açık: Armin, Discobitch, DnB/Skillet 2×, ölçü güveni şarkıların
  yarısında < 0,5; kapak temizliği. Söz "oturmadı" hükmü ≈ %87 doğru, eşik değişmedi.
- Drop (sahibi, 23 Ekim): sahibinin şarkılarıyla doğrulanacak (A15). Açık (öncelikli): maksumda, Türk pop'unda,
  swing'li hip-hop'ta ve breakbeat'te yanlış aksak (2+3, 3+2), tempo yarıya düşüyor (`meter.rs`).

## Unutulmuş işler (11 Kasım taraması; ayrıntı `docs/arastirma/belge-taramasi/`)

- Yedek eklendi (Ayarlar → Yedek, `MIMARI.md`; sahibi kendi bilgisayarında deneyecek: DOGRULAMA F3); günlük kullanım: medya tuşları,
  sıra ve konumun korunması, "Birlikte aç", "Sıradakine ekle" (Otomatik DJ ile paralel, sahibi 11 Kasım).
- Kör geçiş testi aracı (M4a); karneler: ton, yapı, DJ'e hazır, tını (S3). Sürüm numarası her test sürümünde artsın (sahibi 11 Kasım; nasıl yapılacağı ayrı iş); eski `mutasyon-*`/`-yedek-*`
  dallarından içeriği `main`'de olanlar silinecek.
- Faz 0 Orta bulguları: KAP-03 izin kapısı, BEL-01 indirme linki, YAY-01/02 kurulum CI'da açılmıyor, CODEOWNERS;
  `indexing_slicing` kuralı; oturum içi sarma gecikmesi (N10) hâlâ şikâyet mi.
