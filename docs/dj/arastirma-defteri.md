# Araştırma defteri (Bölüm II)

Yöntem: [`../gorev/20-BOLUM-II-DJ.md`](../gorev/20-BOLUM-II-DJ.md) §7 ve depodaki tarama protokolü
([`../arastirma/genel-tarama/tarama-2/01-PROTOKOL.md`](../arastirma/genel-tarama/tarama-2/01-PROTOKOL.md)). Bu defter
protokolü, hipotez ağacını, sapmaları ve öz eleştiriyi tutar. İddialar [`iddialar.jsonl`](iddialar.jsonl)'da.

## 1. Protokol (7 Kasım 2026, 18:15 UTC; aramalardan önce yazıldı)

**Araştırma soruları.** AS1 sistem sıradaki parçayı nasıl seçiyor; AS2 geçişi nasıl kuruyor (cümle, uzunluk, EQ/bas,
süzgeç, yankı, eğri, döngü); AS3 tempo eşleme ve zaman germe; AS4 ızgara, güven ve yedek davranış; AS5 ses
yüksekliği; AS6 arayüz ve kullanıcı denetimi; AS7 bilinen zayıflıklar; AS8 ölçülmüş olan; AS9 insan DJ teknikleri ve
gerçek mix ölçümleri; AS10 değerlendirme yöntemleri ve 10 ms hedefi; AS11 lisanslar.

**Arama dizgileri.** İngilizce ("automatic DJ" transition ISMIR, "DJ mix" reverse engineering, "bass swap", rekordbox
automix, Mixxx AutoDJ, "harmonic mixing" Camelot, onset asynchrony threshold); Japonca (自動DJ 楽曲 つなぎ テンポ);
Korece (자동 DJ 믹싱 전환); Çince (自动DJ 混音 歌曲过渡); Rusça (автоматический диджей сведение треков);
Almanca (automatischer DJ Übergänge Beatmatching Bass-Swap); Fransızca ("mix DJ" automatique IRCAM Schwarz);
İspanyolca (mezcla armónica DJ transiciones frases); Türkçe (otomatik DJ geçiş harmonik miks Camelot). Topluluklar:
Mixxx sorun kayıtları, VirtualDJ ve Serato forumları, DJ TechTools, Digital DJ Tips; GitHub depoları.

**Dahil:** üretici kılavuzu ve kaynak kod; hakemli yayın; okunabilir lisanslı açık kod; birden çok kullanıcının aynı
şikâyeti; DJ eğitim kaynakları (yalnız (e), tek başına sonuç taşımaz). **Dışla:** sayı ve yöntem vermeyen pazarlama
yazısı (yalnız "var" bilgisi için), kaynaksız "liste" siteleri.

**Kaynak sınıfları.** Kitabın (a)–(e)'si; ek olarak **u** (sapma S2). Okuma derinliği `tam` / `kismi` / `ozet`.
Eski protokolün A/B/C kanıt düzeyleri şuna eşlendi: A → `okuma: tam/kismi`, B → `okuma: ozet`, C → `ÇIKARIM`.

**Veri çıkarma.** Sistem başına: seçim, geçiş, tempo, ızgara/güven, ses yüksekliği, arayüz, zayıflık, ölçülen,
lisans. Sonuç tablosu `ZANAAT-MODELI.md` §3.

## 1a. Kararlar

- **K0 (proje sahibi, 7 Kasım 2026):** "B ile başlayalım, sonra 20 DJ'i yapalım." Önce Raveform'un hazır sayılarıyla
  (ses indirmeden) B1, ardından 20 DJ'lik ses düzeyi analizi (B2, koordinatör başlatır). B0 listesi için ayrı onay
  beklenmez (sahibi yönü onayladı).

## 2. Hipotez ağacı (güven: yüksek / orta / düşük)

- **H0.** Lyraska'nın otomatik setleri kör testte insan DJ setlerinden ayırt edilemez ya da yeğlenir. _Düşük_ (kimse
  ulaşamadı [KAYNAKLI · I-040]).
  - **H1.** Seçim en büyük kaldıraçtır. _Orta_ [HİPOTEZ · I-092]
    - H1a. Stil/tını benzerliği tempo ve tondan önemli. _Orta_ (tek çalışma) [KAYNAKLI · I-030]
    - H1b. Ton yumuşak puan olmalı. _Orta_ [ÇIKARIM · I-080]
  - **H2.** Geçiş kalitesinin tabanı ızgaradır. _Orta_, Lyraska için _yüksek_ [ÇIKARIM · I-079]
    - H2a. ≤ 10 ms çoğu dinleyiciye yeter. _Orta_ [HİPOTEZ · I-088]
    - H2b. Küçük varispeed duyulmaz. _Düşük_ [HİPOTEZ · I-089]
  - **H3.** Tekrarlanan sabit kalıp tanınır; uyarlanan EQ tanınmaz. _Düşük_ [HİPOTEZ · I-091]
  - **H4.** DJ'lerin ölçülebilir imzası vardır. _Düşük_ [HİPOTEZ · I-090] → B1'den sonra _orta–yüksek_: imza var,
    büyüklüğü karıştırıcılara bağlı [ÖLÇÜLDÜ · I-108] [HİPOTEZ · I-119]

## 3. Sapmalar (olduğu anda yazıldı)

- **S1 (18:40 UTC).** Yön değişikliği (koordinatör): araştırma görev kitabının Bölüm II yöntemine taşındı; çıktı
  `docs/arastirma/akilli-gecis/dj-taramasi/` yerine `docs/dj/`; yalnız Aşama A; eski klasördeki tek dosya (protokol)
  buraya taşınıp silindi. Eski plandaki `README.md`, `90-KANIT-TABLOSU.md` ve `ONERILER.md` yerine `ZANAAT-MODELI.md`,
  `kaynaklar.json` + `iddialar.jsonl` ve `ZANAAT-MODELI.md` §7 geldi.
- **S2.** Kitabın kaynak sınıfları (a)–(e) üreticinin kılavuzunu ve kaynak kodu karşılamıyor; bunlar bir ürünün ne
  yaptığı için en güçlü kanıttır. **u** sınıfı eklendi; denetim betiği a–e ve u'yu kabul eder.
- **S3. Ağ.** github.com API (gh) bu oturumda kapalı; raw.githubusercontent.com açık (lisanslar oradan okundu).
  Springer makale sayfası giriş yönlendirmesi yaptı, PDF doğrudan indi. NIME 2021 sayfası 404; DAFx 2022 PDF'i bağlantı
  sıfırlanmasıyla inmedi (özetten, `okuma: ozet`). rekordbox kılavuzu PDF olarak okundu.
- **S4.** Görevde adı geçen "Ishizaki/Goto Mixer" bulunamadı; en yakın iki çalışma Ishizaki 2009 (KDDI) ve Hirai'nin
  MusicMixer'ı (Waseda) ayrı ayrı alındı.
- **S5 (19:20 UTC).** Proje sahibinin 7 Kasım kararı (koordinatör iletti): hukuk/lisans sınırı kaldırıldı. Veri lisansı
  sorgusu bırakıldı (kaynaklar.json'daki lisans notu yalnız bilgi); K0 veri bolluğuna göre yeniden kuruldu. Ürüne
  girecek **kod** için CLAUDE.md lisans kuralı geçerli; aynı gün o kural da değişti: AGPL serbest, yalnız ticari
  olmayan lisanslı kod programa girmez.
- **S6.** Ağır ses işleme (indirme + ölçüm) yapılmadı: başka bir ajan cargo çalıştırıyor; Aşama B başlatılmadı.

- **S7 (19:00 UTC).** MixesDB'yi başka bir tarayıcı kimliğiyle sorgulama denemesi izin sisteminde reddedildi; aşmaya
  çalışılmadı. Kayıt sayıları normal WebFetch aracıyla kategori sayfalarından okundu.
- **S8.** B1'de Kim ve ark. 2020'nin cue tanımı Raveform'un mixin/mixout değerlerine uymadı (geçişlerin %31–42'si
  negatif). Tanıdan sonra ölçü "örtüşme" (iki parçanın birlikte duyulduğu süre) olarak yeniden tanımlandı ve yalnız
  tracklist'te bitişik çiftler alındı (B1-SONUCLAR.md §1).
- **S9.** UnmixDB ile doğrulama yapılmadı: hizalamanın sesten yeniden çalıştırılmasını gerektirir (ağır iş, B2).
  Yerine üç iç doğrulama yapıldı (V1–V3).
- **S10.** Disk: Raveform zip'i 479 MB indirildi (açılmadan okundu; açık hâli 1,33 GB olurdu); disk boş alanı 21 GB.

## 4. Öz eleştiri

- Kaynakların büyük kısmı EDM; bu, Lyraska'nın kütüphanesi çoğunlukla EDM olduğu için yararlı ama taksonomiyi EDM'ye
  doğru eğiyor. Hip-hop ve Türk müziği için kanıt yok denecek kadar az.
- İnsan DJ bölümündeki somut sayıların (bas takası 4. ölçüde, ≤ 5 BPM) çoğu (e) sınıfı; gerçek mix ölçümü bunları
  yalnız dolaylı destekliyor. B1'in ilk ölçümü bu sayılar olmalı.
- Rakip tablosunda "bulamadım" çok; bunu "yok" diye okumamak gerekir.
- Bazı makaleleri araç özetinden okudum; tam metni açık olanların (Vande Veire, Kim 2020, Bittner, Ishizaki, Chen,
  Zehren, Mosaikbox) sayıları ise doğrudan PDF'ten.
