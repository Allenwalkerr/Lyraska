# Açık konular

Her oturumda `CLAUDE.md` ve `BILGI-BIRIKIMI.md`'den sonra okunur. Yalnızca **şu an açık** olanlar durur: iş bitince
satır silinir (ayrıntısı devir notunda kalır), yeni iş ya da soru gelince eklenir. Sınır 60 satır (`check:docs`).

## İş sırası (proje sahibinin kararı, 29 Ekim 2026)

Birleşmemiş işlerin kodu ve iş tanımları: `docs/arastirma/is-tanimlari/README.md` (yedek dallar).

1. Sözleri sese otomatik hizalama: hepsi birleşti (`docs/arastirma/soz-hizalama/`), paket test sürümü sayfasında
   → sahibinin 5–10 Türkçe şarkı denemesi.
2. **DENETIM-3 §5.2** (`docs/DENETIM-3.md`, D1-05, D1-02, D1-03 düzeldi; kalan ARY-04/07/08/18,
   DSP-06/07, Düşükler sona: sahibinin kararı 10 Kasım), sonra `docs/arastirma/plan-taramasi/README.md` öncelik listesi (yedek dallar silinmez).
3. Kaynak ayrıştırma (6 Kasım kararı: bütün modeller yalnızca sahibinin bilgisayarında, harmanlanabilir): ölçü aleti
   #226; MUSDB18-HQ'da HTDemucs, SCNet XL IHF, BS-RoFormer ve harman karşılaştırması sürüyor (SDR + başlangıç F1 +
   zarf), sonra kazananın yolu (tract ya da RTX 4050 için GPU: sahibine sorulur). HRPS (#222) klasik yedek.
4. Otomatik DJ (Faz 6–7; görev kitabı Bölüm II, `docs/dj/`: plan `YOL-HARITASI-TASLAK.md`, seçim
   `SECIM-ARASTIRMASI.md`, akıllı geçiş P1 `docs/arastirma/akilli-gecis/`; sahibinin bilgisayarında `YEREL-OTURUM.md`
   Y1/Y2), sonra Sahneler v2 (sahibi kaynak taraması yapıyor; yeni sahne önce seçenek + önizlemeyle
   sorulur), en son Faz 8 gerçek bilgisayar karnesi; v1.0 çıtası Faz 8'den sonra (sahibinin kararı, 6 Kasım).
5. En son: drop v2, karar **B** (ikisi programda, varsayılan eski, İşaretle'de yan yana; sahibinin işaretiyle seçim;
   `-yedek-drop` dalındaki `docs/arastirma/drop/DURUM.md`); önce DnB temposu (sürekli sub bas
   kick kanıtını örtüyor, `tempo.rs`) ve hip-hop drop'u; maksumda yanlış aksak (`meter.rs`).

## Proje sahibinden beklenenler

- Denensin: "Sözü internette ara" (doğru şarkının sözü mü), "Kendi resmin" söz ayarları (okunur mu).
- Sahibinin bilgisayarında yerel Claude oturumunu açması (`docs/dj/YEREL-OTURUM.md`; yalnızca D:).
- Ritim modeli (test sürümü): kütüphane bir kez yeniden analiz edilir; Türk aksak/maksumda ölçü ve tempo doğru mu.
- Bit-perfect yeniden denensin (DOGRULAMA B6, B11; sesi kısık): zamanlama artık ölçülüyor (5 Kasım, vızıltı).
- DOGRULAMA A7–A11 sonuçları (0.0.64) ve A12 (0.0.65: `.opus`/`.webm`); A13–A14 klasör izleme (0.0.72); A15 drop
  kendi şarkılarında (0.0.73).

## Ele alınmayı bekleyen geri bildirim ve bulgular

- Söz kayması (sahibi, 7 Kasım): Sean Paul – Mad Love'da satırlar kayıyor, panel "çoğu oturmadı" diyor (82 satır, çok
  tekrar eden "Watch the tempo"). Ses dosyası elimde yok.
- Güvenlik uyarıları (Scorecard): SAST (CodeQL eklendi), Branch-Protection (sahibinin kuralı) ve Pinned-Dependencies
  (#13, #14: söz hizalama betiğinin `pip install`'ları karmalı istek dosyasından) bir sonraki taramada kapanmalı;
  Code-Review ve Binary-Artifacts sahibi "Won't fix" ile kapattı; Maintained zamanla kapanır; Vulnerabilities
  (Linux'a özgü GTK bağımlılığı), Fuzzing, CII-Best-Practices sonra.
- Sahne denetiminin ara sıra düşmesi (yavaş Windows CI): `ERR_CONNECTION_REFUSED` (iki kez; #220'den beri adres yazıyor).
- Test kalitesi: mutasyon ayıklaması sürüyor (`AYIKLAMA.md`; bitti: biquad, bass, structure, abx, lyrics_text,
  gapless, lyrics_align; sırada decode, tempo, beats); eskimiş 4 yedek dal sahibine soruluyor.
- Genel tarama (#228): ritim standart setlerde ölçülü (`ritim-olcum/`); kalan ton, bölüm, sözler (`SENTEZ.md` §5).
  Ritimde açık: parça parça ölçü, incelemenin küçük bulguları (`devlog/2026-11-07.md`).
- Kütüphane taslakları: Gökyüzü onaylandı ("fena olmuş"); kapak ve sanatçı levhalarının renk düzeyi soruldu, cevap
  yok. Araştırma `docs/arastirma/kutuphane-arastirma.md`.
- Kanal sırası (`iddia-denetimi/LISTE.md` 11): ALAC 6.1/7.1 düzeltildi (7 Kasım); kalan iki nadir açık: symphonia
  FLAC'ın kanal maskesi etiketini okumuyor, CAF'ın kanal tanımlı (`Custom`) düzenini Lyraska yok sayıyor (`decode.rs`).
- Veri (11 Kasım): çalma listeleri, `sozler/`, `kapaklar/` Local klasörde önbellekle yan yana; Ayarlar → Yedek eklendi (`MIMARI.md`). Açık: sahibi kendi bilgisayarında yedek alıp geri yükleyecek (DOGRULAMA F3); şarkı başına söz/kapak yolun özetiyle adlandığı için başka bilgisayarda yalnızca yol eşleşince taşınır.
- Köy işi (656 şarkı, 1 Kasım; `examples/koy_isi.rs`; kapak temizliği de açık): yarım tempo düzeldi (#171, #173);
  açık: Armin, Discobitch, DnB/Skillet
  2× (vuruş arası oranı 0,5–0,73), ölçü güveni şarkıların yarısında < 0,5, söz "oturmadı" hükmü ölçüldü: 68'in 59'u kötü,
  6'sı iyi; eşik gevşetmek yanlış kabulü artırıyor, değişmedi. Veriler ve sayılar `docs/arastirma/koy-isi/`.
- Drop (sahibi, 23 Ekim): sentetik ölçümle iyileşti (`docs/arastirma/drop/`), sahibinin şarkılarıyla doğrulanacak
  (A15). "Dubstep 128" üretilemedi. Açık (öncelikli): maksumda, Türk pop'unda, swing'li hip-hop'ta ve breakbeat'te
  yanlış aksak (2+3, 3+2) bulunuyor, tempo yarıya düşüyor (`meter.rs`).
