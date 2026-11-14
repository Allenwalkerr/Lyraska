# Sahibinin bilgisayarındaki Claude oturumu için iş tanımı (7 Kasım 2026)

> **Güncelleme (11 Kasım 2026).** Y2'deki DJ sayısı bu belgede "36", ZANAAT K0'da "20", `YOL-HARITASI-TASLAK.md`'de "8 + 12" diye geçiyor; tek sayı henüz seçilmedi. Y3–Y7, WASAPI Raw −100 dB ölçümü ve ton karnesi sesleri bu belgede yazılı değil (`arastirma/belge-taramasi/ARASTIRMA-BELGELERI.md` §5).

Bu dosya, proje sahibinin kendi bilgisayarında açılan Claude Code oturumuna verilen işi anlatır. Bulut oturumu kod,
inceleme ve PR işlerini yürütür; bu oturum yalnızca **o bilgisayarda yapılabilen ağır ölçümleri** yapar. Plan:
[YOL-HARITASI-TASLAK.md](YOL-HARITASI-TASLAK.md) §4 "Makine iş bölümü".

## Tam liste

Sahibinin bilgisayarında yapılacak **bütün** işlerin tek ve eksiksiz listesi, sırası ve adım adım tarifi
[../SAHIBIN-BILGISAYARI.md](../SAHIBIN-BILGISAYARI.md) çalışma kitabındadır (13 Kasım 2026; sahibinin tahmini:
Aralık 2026 ortası). Bu dosya o kitabın Y1, Y2 ve Y-ton işlerinin ayrıntısıdır. Oturum o kitaptaki sırayla yürür.

## Önce

1. `CLAUDE.md`, `docs/BILGI-BIRIKIMI.md`, `docs/ACIK-KONULAR.md` okunur (her oturumun kuralı). Proje sahibiyle
   Türkçe, sade konuşulur; hiçbir teknik iş sahibine bırakılmaz.
2. `git pull` ile `main` güncellenir; iş `main`'den açılan ayrı bir dalda yapılır, küçük PR'larla gönderilir
   (CLAUDE.md "Git ve yayın akışı"). Bulut oturumu aynı anda başka dallarda çalışıyor olabilir: PR açmadan önce `main`
   yeniden çekilir.

## Makine ve disk (sahibinin bildirdiği, 7 Kasım 2026)

- AMD Ryzen 7 7435HS (8 çekirdek / 16 iş parçacığı), 32 GB bellek, NVIDIA RTX 4050 (dizüstü), Windows.
- **Disk: yalnızca `D:` kullanılır (194 GB boş). `C:` kullanılmaz** (sahibinin kararı). İndirmeler, ara veriler,
  Python ortamı ve Rust derleme klasörü `D:` üstünde olur: örneğin `D:\Lyraska-calisma\` altında; derlemede
  `CARGO_TARGET_DIR=D:\Lyraska-calisma\target`. Depo `C:`'deyse yerinde bırakılır, yalnızca büyük çıktılar `D:`'ye
  yönlendirilir; araç kurulumu `C:`'ye yazmak zorundaysa önce sahibine söylenir.
- İlk iş: `D:`'deki boş alanı, `nvidia-smi`'yi ve kurulu araçları (git, Rust, Python, ffmpeg, yt-dlp) denetle; eksik
  olanı kur (yönetici onayı gerekirse sahibine hangi pencerede neye basacağı tam olarak söylenir).

## Kurallar

- **Ağır işler aynı anda çalışmaz** (cargo, PyTorch, ses ölçümü sırayla). Bilgisayar sahibinin günlük bilgisayarı:
  uzun işler `nice`/düşük öncelikle ve mümkünse sahibi kullanmıyorken.
- **Ses dosyaları ve indirilen mixler depoya asla girmez** (depo GitHub'da herkese açık); depoya yalnızca betikler
  ve çıkarılmış sayılar/özet tablolar girer.
- DJ araştırması görev kitabı Bölüm II §7 yöntemine uyar: her iddia etiketli (`docs/dj/iddialar.jsonl`), kaynaklar
  `docs/dj/kaynaklar.json`'da, `python -I docs/dj/hesap/iddia_denetimi.py` temiz geçer; her aşama sonunda
  "Bilmediklerim" ve çürütme turu. Lisans/hukuk sınırı yok (sahibinin kararı), ama ödeme duvarı, DRM ve hesap
  girişi aşılmaz.
- Uydurma yok: ölçülmeyen sayı yazılmaz; varsayım "varsayım" diye yazılır.

## İşler (sırasıyla)

### Y1 — Ritim modeliyle kütüphanenin yeniden ölçümü

**Nasıl çalıştırılır** (`koy_isi` artık ritim modelini de kullanır; ayrıntı `docs/arastirma/koy-isi/README.md`
"Ritim modeliyle ölçüm"): `betikler/koy-isi.ps1 -RitimModeli <kurulu programın klasöründeki ritim-modeli.onnx>`
(verilmezse kurulu programın klasöründe aranır; bulunamazsa uyarır, çünkü modelsiz ölçmek bu işin amacı değildir).
Model ayrı sonuç klasörüne (`sonuc-model`) yazılır; her satırda `ritim_yolu` (`model` / `klasik`) ve
`olcu_guveni_tanimi` vardır. Ölçü güveni iki tanımla hesaplanır (model yolunda modelin ölçü başlarıyla uyuşma, klasikte
pencere uyuşması; eşik ikisinde 0,5): önce/sonra karşılaştırmasında sayılar tanım adıyla birlikte verilir, aksak ölçüde
(`aksak_ayrim_payi`) üçüncü bir tanım vardır. Model verildiği halde açılamazsa araç hata verip durur. Ölçümden sonra
`ritim_yolu = klasik` kalan şarkıların sayısına bakılır (model ızgara kuramadıysa).

1 Kasım "köy işi" ölçümünde 656 şarkının 339'unda ölçü güveni 0,5'in altındaydı; ritim modeli (Beat This) programa
ondan sonra girdi. Aynı araçla (`src-tauri/examples/koy_isi.rs`, başlatıcı
`docs/arastirma/koy-isi/betikler/koy-isi.ps1`; ayrıntı `docs/arastirma/koy-isi/README.md`) kütüphane modelle yeniden
ölçülür; sonuç yeni bir `sonuclar-*.jsonl` ve kısa bir karşılaştırma (önce / sonra: ölçü güveni dağılımı, tempo,
drop) olarak `docs/arastirma/koy-isi/`'ne yazılır; `docs/dj/iddialar.jsonl`'deki I-070'e güncel sayı eklenir.
Akıllı geçişin "ızgara 2.0" işi bu sayıya göre planlanır. Aynı ölçümde iki eksik kapanır (plan taraması
7 Kasım, A3): (1) ritim modelinin **hızı sahibinin işlemcisinde** (şarkı başına sn, gerçek zaman katı; BILGI "hız
bulutta değil kullanıcının işlemcisinde ölçülür"; tarama-2 Ö-U3 tavanı: 1000 şarkıda bütün analiz ≤ 2 saat);
(2) **Türk müziği**: kütüphanedeki Türkçe/aksak şarkılarda model öncesi/sonrası ölçü ve tempo, şarkı şarkı
"düzelen / bozulan" dökümüyle.

### Y2 — 36 DJ: mixleri indirip ses düzeyinde ölçmek (Aşama B2)

Sahibinin kararı: önce Raveform sayılarıyla B1 (bulutta), **sonra DJ'ler** (sahibinin eklemeleriyle liste 36 DJ). Başlamadan önce `main`'de
`docs/dj/B0-VERI.md` (36 DJ'lik liste, veri sayıları, erişim yolları; "az veri" işaretliler dahil) ve `docs/dj/B1-SONUCLAR.md` olmalı; yoksa bulut oturumunun
işi bitmemiştir, Y1'le devam edilir. Ölçümler görev kitabı B2 ve `YOL-HARITASI-TASLAK.md` §3.6'ya göre; her DJ için
mümkünse ≥ 10 uzun kayıt; indirmeler `D:`'de. Sonuçlar `docs/dj/B2-SONUCLAR.md` ve iddia defterine.

### Y-ton — Ton paketini hazırlamak ve kurmak (13 Kasım 2026)

Sahibi "ton paketini hazırla" derse: `git pull`, sonra `powershell -ExecutionPolicy Bypass -File
src-tauri\ton-modeli\hazirla.ps1` (Python 3.12 yoksa önce kurulur; yönetici onayı gerekirse sahibine hangi pencerede
neye basacağı söylenir). Betik `D:\Lyraska-calisma\ton-paketi\ton-modeli.onnx`'i üretir ve iki SHA-256'yı denetler
(madmom 0.16.1 ve çıkan dosya `6fa73095…`). Dosya depoya asla girmez (CC BY-NC-SA 4.0). Sahibine yalnızca "Ayarlar →
Ton paketi → Ton paketini ekle… → bu dosyayı seçin" söylenir; sonra DOGRULAMA I4.

### Y3 ve sonrası

Gerçek şarkı çiftlerinde geçiş ölçümü, dinleme testleri, zaman germe karşılaştırması: araçları bulut oturumunda
yazıldıkça bu dosyaya eklenir.
