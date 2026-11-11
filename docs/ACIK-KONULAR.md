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
   `docs/arastirma/akilli-gecis/`). Akıllı geçiş P1–P5 ve S1 (dinleme günlüğü) birleşti; S2 (tür/yıl etiketi) açık PR
   #271. Yolda: beğen düğmesi, S4 sessiz seçici, F6 Otomatik DJ paneli (v1), P6 zaman germe ön çalışması (öneri:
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
- Güvenlik uyarıları (Scorecard): SAST (CodeQL eklendi), Branch-Protection (sahibinin kuralı) ve Pinned-Dependencies
  (#13, #14: söz hizalama betiğinin `pip install`'ları karmalı istek dosyasından) bir sonraki taramada kapanmalı;
  Code-Review, Binary-Artifacts "Won't fix"; Maintained zamanla kapanır; Vulnerabilities (Linux'a özgü GTK), Fuzzing,
  CII-Best-Practices sonra.
- Sahne denetimi yavaş Windows CI'da ara sıra düşüyor (`ERR_CONNECTION_REFUSED`, iki kez; #220'den beri adres yazıyor).
- Test kalitesi: mutasyon ayıklaması sürüyor (`AYIKLAMA.md`; bitti: biquad, bass, structure, abx, lyrics_text,
  gapless, lyrics_align; sırada decode, tempo, beats); eskimiş 4 yedek dal sahibine soruluyor.
- Genel tarama (#228): ritim ölçülü (`ritim-olcum/`); kalan ton, bölüm, sözler (`SENTEZ.md` §5); ritimde açık:
  parça parça ölçü, küçük bulgular (`devlog/2026-11-07.md`).
- Kanal sırası (`iddia-denetimi/LISTE.md` 11): ALAC düzeldi; kalan iki nadir (yolda): FLAC kanal maskesi etiketi
  okunmuyor, CAF `Custom` kanal düzeni yok sayılıyor (`decode.rs`).
- Kütüphane renk düzeyi sorusu cevapsız (`docs/arastirma/kutuphane-arastirma.md`). Veri: çalma listeleri, `sozler/`, `kapaklar/` Local klasörde önbellekle yan yana; yedek yok (`MIMARI.md`).
- Köy işi (656 şarkı, 1 Kasım; `examples/koy_isi.rs`; kapak temizliği de açık): yarım tempo düzeldi (#171, #173);
  açık: Armin, Discobitch, DnB/Skillet 2×, ölçü güveni şarkıların yarısında < 0,5. Söz "oturmadı" hükmü ölçüldü
  (≈ %87 doğru; eşik gevşetmek yanlış kabulü artırıyor, değişmedi). Sayılar `docs/arastirma/koy-isi/`.
- Drop (sahibi, 23 Ekim): sentetik ölçümle iyileşti (`docs/arastirma/drop/`), sahibinin şarkılarıyla doğrulanacak
  (A15). "Dubstep 128" üretilemedi. Açık (öncelikli): maksumda, Türk pop'unda, swing'li hip-hop'ta ve breakbeat'te
  yanlış aksak (2+3, 3+2) bulunuyor, tempo yarıya düşüyor (`meter.rs`).
