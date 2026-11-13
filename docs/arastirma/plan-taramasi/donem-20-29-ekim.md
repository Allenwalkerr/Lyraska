# Plan taraması: 20–29 Ekim 2026 dönemi

Bir ajan taradı (yalnızca okuma; 7 Kasım). Depo sığ klon olduğu için dönemin commit'lerine ulaşılamadı; işler devir
notlarından, bugünkü durum koddan kanıtlandı. Oturum yöneticisi ARY-05, ARY-18 ve yedek dalları ayrıca doğruladı.

## A. Uyulmamış ya da eksik kalan planlar

| #   | Ne                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Bugün ne yapılmalı                                                                         |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| A1  | **DENETIM-3 (22 Ekim, Faz 3 ses denetimi) `main`'de yok**, yalnızca `origin/ccr-a69bd749-djgi3v` dalında. §5.1 yapıldı; §5.2'nin 6–10. maddeleri 5 Kasım'da "sırada"ydı, sonra ACIK-KONULAR "ses motoru denetimi bitti" dedi ve sessizce düştü. Bugün açık (doğrulandı): **ARY-05** `peq.rs:297-304` (Equalizer APO `Preamp:` satırları toplanmıyor, sonuncusu yazıyor; `Channel:` yok sayılıyor); **ARY-18** `global.css:4798`, `:5664` tanımsız `var(--glass)` | DENETIM-3'ü `main`'e al; §5.2'yi ACIK-KONULAR'a yaz; ARY-05 ve ARY-18'i önce testle düzelt |
| A2  | **Faz 0 üçüncü puanlama bulguları karara bağlanmadı** (23 Ekim; DENETIM-FAZ0.md:390-405): KAP-01 (CI ayar gevşetmelerini — `continue-on-error`, `\|\| true`, `-D warnings` kaldırma — hiçbir kapı denetlemiyor), KAP-04 (yayımlanmış göç adımının değişmezliği denetlenmiyor), YAY-01 (CI kurulum dosyasını kurup açmıyor), CODEOWNERS yok; ses yolunda `indexing_slicing` (10.5) yapılmadı                                                                      | KAP-01 ve KAP-04 için kapı yaz; indeksleme kararını yazılı yap                             |
| A3  | **Bölüm I ölçümleri yapılmadı:** N8 (1000/5000/20 000 dosyada önce/sonra), N4+N5 (100 ve 1000 kaynak); N12 açık (`decode.rs:587` sayaçsız `continue`); N7 açık                                                                                                                                                                                                                                                                                                   | N8 ölçüm betiği; N12'ye sayaç ve günlük; FINDINGS'i kapat                                  |
| A4  | **DOGRULAMA maddesi olmayan özellikler:** `.m3u8` taşıma, "Yine de çıkar", dosya konumunu aç, şarkıya özel kapak, karışık çal, parçacıklar, ortak saat; "Bildirdikleriniz" tablosuna 22 Ekim'den beri sonuç işlenmedi                                                                                                                                                                                                                                            | Maddeleri yaz; sahibinin sonuçlarını (ör. 5 Kasım bit-perfect vızıltısı) işle              |
| A5  | **DENETIM-2 §5.2 kalanları izlenmiyor:** KUT-04 (taramada her `trackCount` değişiminde liste baştan; `useLibrary.ts:101, 129-136`), değişken tempo "≈" arayüze gelmiyor, ANL-17 (MIMARI'de yok), ANL-18 (`spectrogram.rs:843` (L+R)/2), SES-09 (`decode.rs:588`), ARA-01 kare süresi bekçisi; SES-07, SES-13, A6, A8/ANL-16/Y4, A10, A11, K12/Y8 durumu bilinmiyor                                                                                               | ACIK-KONULAR'a tek satır, sonra toplu bakım PR'ı                                           |
| A6  | **Bölüm I Faz 6 düşükleri** (gerekçe de yazılmadı): `cache.rs:577-578` sınırsız `decompress_to_vec`; AutoEq/parametrik içe aktarmada boyut sınırı yok (`commands.rs:1181, 1267`); `annotation.rs:226`; README'de ekran görüntüsü yok                                                                                                                                                                                                                             | Sınırları ekle ya da gerekçe yaz                                                           |
| A7  | **Opus çıkış kazancı (RFC 7845 OpusHead):** uygulandığını gösteren kod bulunamadı (emin değil; çözücü kendisi uyguluyor olabilir)                                                                                                                                                                                                                                                                                                                                | Çıkış kazancı sıfırdan farklı test dosyasıyla sına                                         |
| A8  | **N10 / Faz 4B oturum içi sarma:** tasarım yok; `Player::seek` oturumu yeniden kuruyor (`player/mod.rs:285-290`)                                                                                                                                                                                                                                                                                                                                                 | DJ planına (P4) bağla                                                                      |

## B. Sessizce düşen "sıradaki adım" ve açık sorular

- **B1 Yedek dallar notu yanlış** (doğrulandı): "yedek dallar birleşti, silinebilir" (2026-10-29.md:70; 2026-10-23-2.md:183)
  ama `claude/clever-euler-pmhee7-yedek-drop` (drop v2, karar B) ve `claude/clever-euler-pmhee7-yedek-sonislem` (galeri
  sahnelerine ortak son işlem zinciri) birleşmedi; `sonislem` hiçbir izleme tablosunda yok. **Silinmemeli.**
- **B2 "Sahneler yavan" geri bildirimi:** planlanan ortak son işlem zinciri ve tondan palet mevcut galeriye uygulanmadı.
- **B3 Kural ↔ kod:** CLAUDE.md "görseller ses yolundan veri çekmez" diyor; MilkDrop dalga kopyası ve "Kendi resmin"
  canlı spektrumu istisna; 23 Ekim'den beri sahibine sorulmadı.
- **B4 Sahibinin denemeleri listeden düştü:** A16 tempo, GitHub #25 ve #27 (açık), #56 (GitHub'da açık, ACIK "bitti"
  diyor), C5, C6, B9, D6, D9, E4, E5, E10, B13–B16.
- **B5 Crossfeed varsayılanı:** "sahibi denedikten sonra değişebilir"; sonuç yok.
- **B6 Hazır kulaklık listesi (#26):** ölçüm kaynaklarının lisansı araştırılmadı (7 Kasım kararı engeli kaldırmış olabilir).
- **B7 Küçükler:** VERITAS R2 bağımsız tekrarı; 9,5/10 için üçüncü yeniden denetim (Faz 8'e kaldı); "eşitleme üç yerde
  tekrarlanıyor" notu; yt-dlp kararı; `is-tanimlari/DEVIR-PROMPTU.md:17` hâlâ "tek ajan".

## C. Sahibinin uygulanmamış ya da yarım kararları

- **C1 Kütüphanenin açılış ekranı Gökyüzü** (BILGI, 23 Ekim): kod Şarkılar ile açılıyor (`LibraryPanel.tsx:191`), seçilen
  görünüm hatırlanmıyor (sahibine sorulmalı: kararın anlamı).
- **C2 Kütüphane 4. parça "Klasörler ve uyarılar":** ayrı görünüm yapılmadı; yerini kaynak menüsü ve sorun listesi aldı
  (bilinçli değişiklik kaydı yok).
- **C3 "Drop gösterimi tam olmamış":** drop bulma 11/38 → 22/38; drop v2 en sona bırakıldı; sahibinin A15 doğrulaması
  bekliyor.
- **C4 Tempo:** DnB/Skillet 2× sahibinin kütüphanesinde açık; ACIK "maksumda yanlış aksak öncelikli" diyor, iş sırası en
  sona koyuyor (çelişki).
- Uygulananlar: `.opus`/`.webm`, kütüphanenin yeniden tasarımı, kod imzası yok, "Kendi resmin" sözleri, Işık Ustası.

## D. Uyulmuş olanlar (özet)

FINDINGS'in eski maddeleri kodda kapanmış (KUT-05, SES-01/02/03, MAT-01, YAY-09, N11); Opus testleri; söz zamanlaması iş
tanımı; "Kendi resmin" teşhisi; tempo oktavında ayrı geliştirme/doğrulama/son sınama ve Türk müziği; büyük işlerde
bağımsız inceleme; yayın kanıtı (attestation).
