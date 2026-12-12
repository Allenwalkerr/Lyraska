# Gözden kaçan plan ve yöntem taraması (7 Kasım 2026)

> **Güncelleme (11 Kasım 2026).** Bu tarama 7 Kasım durumunu anlatır. Sonradan kapananlar: A1 (düz geçiş düğmeleri; düz geçiş zaten kullanıcıya sunulmuyor), öncelik 1 (Equalizer APO `Preamp:`, #257), 5 (U2, #263), 6 (bellek testi, #261). Güncel iş sırası `docs/ACIK-KONULAR.md`'dedir.

Neden: DJ araştırmasının yöntem belgesi (`docs/gorev/20-BOLUM-II-DJ.md`) vardı ama işe başlarken atlanmıştı. Proje
sahibi, 6–7 Kasım işlerinde de buna benzer, önceden yazılmış ama uyulmamış plan olup olmadığını sordu. Bir ajan bütün
belgeleri taradı (yalnızca okuma, her bulgu dosya:satır ile); oturum yöneticisi iki bulguyu ayrıca doğruladı (A1
arayüz düğmeleri, A10 "tek ajan" kuralı). Sohbet kayıtları depoda olmadığından "sahibine soruldu mu" türü sorular
yalnızca belgelerden cevaplandı.

## Bütün proje: öncelik sırası (7 Kasım 2026, dört dönem taramasının birleşimi)

Ayrıntılar: [2–16 Ekim](donem-2-16-ekim.md), [20–29 Ekim](donem-20-29-ekim.md),
[31 Ekim – 5 Kasım](donem-31-ekim-5-kasim.md), [yol haritası ↔ kod](yol-haritasi-kod.md); 6–7 Kasım bu dosyanın
aşağısında. Yeni oturum bu listeden başlar.

1. **Ses hatası, açık:** Equalizer APO dosyası okumada `Preamp:` toplanmıyor ve `Channel:` bölümleri ayrılmıyor (D1-05/ARY-05,
   `peq.rs:297-304`; denetimde kanal başına +12 dB'e varan hata). DENETIM-3 belgesi yalnızca silinebilecek
   `origin/ccr-a69bd749-djgi3v` dalında: `main`'e alınır, §5.2 (D1-02, D1-03, ARY-04/07/08/18, DSP-07) izlemeye girer.
2. **Yedek dallar silinmesin:** `claude/clever-euler-pmhee7-yedek-drop` ve `…-yedek-sonislem` birleşmedi (notlar yanlışlıkla
   "birleşti, silinebilir" diyor).
3. **Köy işi yeniden ölçümü (Y1) için araç:** `koy_isi` ritim modelini yüklemiyor; ölçü güveninin tanımı değişti.
4. **Ölçülmeyen kalite hedefleri:** 60 fps, 1 saat sıfır takılma, aygıtta ±20 ms senkron, ton ≥ %80; `ROADMAP.md:16-17`
   yanlış iddia. Ölçüm araçları (çoğu sahibinin bilgisayarında) ve karneler.
5. **U2:** bit-perfect'te boşluksuz olmayan geçiş arayüzün yoklamasına bağlı; küçültülmüş pencerede sessizlik riski
   (bit-perfect'te geçiş yok kararıyla önemlendi). K2 ve sonsuz analiz yoklaması ile büyük kütüphane yükü.
6. **Bellek ayırma testi albüm kazancı dalını kapsamıyor** (`render.rs:413-596`); `indexing_slicing` açık değil.
7. **Söz:** "oturmadı" hükmü fazla temkinli (eşikler `soz-satirlari.csv` ile bulutta yeniden ayarlanabilir); ~~söz modeli
   "düşük öncelik" kararına uymuyor (≤ 4 iş parçacığı, normal öncelik)~~ (12 Aralık: söz ve arka plan analizi Windows'ta
   normalin altında, `priority.rs`; "oturmadı" eşiği 11 Kasım'da ölçüldü, değişmedi); satır satır düzeltme yok; Türkçe deneme maddesi yok.
8. ~~**CI kapıları:** KAP-01 (CI ayar gevşetmeleri denetlenmiyor), KAP-04 (göç adımının değişmezliği).~~ İkisi de kapandı
   (KAP-04: 12 Aralık 2026, `storage` testi `yayimlanmis_goc_adimlari_degismez`).
9. **Belgeler:** ROADMAP (albüm modu, ritim modeli, söz oturtma, Faz 6–7 kararları, hazır ayar ve sahne sayıları, MilkDrop
   freni), MIMARI (iş parçacıkları, veri, galeri, `net`), DOGRULAMA (eksik maddeler, sonuç tablosu, E10, `:7`), ACIK-KONULAR,
   FINDINGS.json, VERITAS niteleme, sahneler-v2 (reddedilen Işık Ustası), `DEVIR-PROMPTU` "tek ajan".
10. **Sahibine sorulacaklar:** #25 "müzikler garip geliyor", #27 ID3v1 çelişkisi, hazır AutoEq listesi, kütüphanenin açılış
    ekranı (Gökyüzü kararı uygulanmamış), "görseller ses yolundan veri çekmez" kuralının MilkDrop/canlı spektrum istisnası,
    Faz 0 üçüncü puanlama bulguları, Ö-F2 (güvenli modda kırmızı ölçüsü); #56 GitHub'da kapatılmalı.

## A. Uyulmamış ya da eksik kalan önceki planlar (önem sırasıyla)

| #   | Ne                                                                                                                                                                                                                                                                                                                                                                               | Ne yapılacak                                                                                                                                      |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| A1  | Akıllı geçiş parça 1 (birleşmedi): düz geçiş Ayarlar'da kullanıcıya sunuluyordu (sahibinin "düz geçiş istemiyorum" kuralı); bit-perfect'te geçiş yok kararı sahibine sorulmadı (kitap §9 E); oturum içi sarma (N10, Bölüm I Faz 4B) anılmadı; ROADMAP'ten iki sapma (çözme tarafında karışım; saniye, ölçü değil) yazılmadı; kabul ölçütleri (inceleme, CI, DOGRULAMA) yok       | Arayüz düğmeleri kaldırılıyor; sapmalar TASARIM.md'ye; çıkış modu kararı verildi (BILGI: bit-perfect'te geçiş yok); N10 P4 planına; inceleme + PR |
| A2  | 7 Kasım'da dört mevcut test/denetim sahibinin kayıtlı onayı olmadan değişti: `storage.rs` göç testi, `soz_zamanlamasi_iki_kez_kapattiysa…`, `check:scenes` "uzun satır" eşiği (16 px → söz yerinin %90'ı) ve `lit` eşiği                                                                                                                                                         | Onaylandı (7 Kasım; gerekçeler BILGI §7)                                                                                                          |
| A3  | Ritim modeli (#243–#245): hız sahibinin işlemcisinde ölçülmedi (BILGI kuralı); eşik ve iyileşme aynı GTZAN'da (veri hijyeni), Türk müziği sette yok; SENTEZ ölçütlerinden %95 güven aralığı, SMC/Harmonix/GiantSteps, "ölçü güveni < 0,5 oranı %52 → ≤ %25" eksik; plan "model + Lyraska DP" idi, uygulama yalnızca model; şarkı şarkı döküm yok; MIMARI ve ROADMAP güncel değil | Hız ve Türk müziği `docs/dj/YEREL-OTURUM.md` Y1'e eklendi; kalanı ayrı iş                                                                         |
| A4  | Kök neden: görev kitabı #213'te arşivlenince Bölüm II'ye ROADMAP ve ACIK-KONULAR'dan bağlantı kalmadı; `FINDINGS.json` ve `GATES.md` 20 Ekim'den beri güncel değil                                                                                                                                                                                                               | ROADMAP Faz 6–7 ve ACIK-KONULAR'a bağlantı; FINDINGS güncellemesi (aşağıda D)                                                                     |
| A5  | Görsel işler: #248'de bağımsız inceleme ve önizleme kaydı yok; #249'da önizleme kaydı yok (emin değil); #248 ve #249 ikişer işi tek PR'da birleştirdi                                                                                                                                                                                                                            | Görsel işlerde önizleme kuralına dönülür                                                                                                          |
| A6  | WASAPI Raw (#231): SENTEZ'in "giriş–çıkış farkı ≤ −100 dB (sahibinin bilgisayarında)" ölçütü ölçülmedi, planlanmadı                                                                                                                                                                                                                                                              | Yerel oturum işine eklenecek                                                                                                                      |
| A7  | DOGRULAMA.md 7 Kasım işleri için güncellenmedi (ritim modeli/Türk aksağı, albüm modu, söz arama, söz ayarları, ALAC 6.1/7.1); E5 eski                                                                                                                                                                                                                                            | Adım adım maddeler yazılacak                                                                                                                      |
| A8  | Albüm modu: SENTEZ "AES TD1008 birincil kaynaktan okunacak" dedi, okunmadı; ACIK-KONULAR, MIMARI, ROADMAP güncel değil                                                                                                                                                                                                                                                           | TD1008 okunup yöntemle karşılaştırılacak; belgeler                                                                                                |
| A9  | MUSDB tablosunda Mel-RoFormer ve klasik yol (HRPS) "sırada" listesinden düştü                                                                                                                                                                                                                                                                                                    | Listeye geri                                                                                                                                      |
| A10 | "Aynı anda tek ajan" kuralı (BILGI) ile CLAUDE.md'nin paralel ajanı çelişiyordu                                                                                                                                                                                                                                                                                                  | Sahibinin "limit mesele değil" sözüyle güncellendi; ağır işler yine aynı anda çalışmaz                                                            |
| A11 | DJ B1, B0 onayı beklenmeden başladı (Claude'un yorumu: "B ile başlayalım" yönü onaylıyor); UnmixDB doğrulaması B2'ye kaldı (belgelenmiş sapma S9)                                                                                                                                                                                                                                | B2'de UnmixDB                                                                                                                                     |
| A12 | Bayat belgeler: devlog "K0/AGPL bekleniyor"; "AMLL AGPL: yalnızca fikir"; `sozler/lrclib/README.md` "programa bir şey eklenmedi"; `test-kalitesi/README.md` iki madde; `is-tanimlari/README.md` üç satır (drop-v2, soz-zamanlamasi, kendi-resmin-tepki)                                                                                                                          | Tek belge PR'ında düzeltilecek                                                                                                                    |

## B. Uyulmuş olanlar (özet)

Bulut devir istemi; test kalitesi açık işleri (#201–#210); MilkDrop kırmızı freni (≤ 1/sn, ölçüm 0,00/sn); ABX gücü;
ritim paketi 2'de bağımsız inceleme, sürüm kuralı, kısa ömürlü iş parçacığı, F ≥ 0,80; MUSDB HTDemucs yayımlanan
sonuçla 0,04 dB içinde; iddia denetimi (iki bağımsız denetim); ALAC (önce düşen test, inceleme); LRCLIB (sahibinin
kararı, tek ağ dosyası, `check:rules`, inceleme); albüm modu (sahibine soruldu, inceleme); mutasyon ayıklaması;
küçük düzeltmelerde önce düşen test; DJ Aşama A (§7 etiketleri, denetim, K0).

## C. Yarım kalmış ya da başlanmamış onaylı planlar

- Akıllı geçiş P1'in bitişi, P2–P8 (`docs/dj/YOL-HARITASI-TASLAK.md`), Faz 4B / N10 oturum içi sarma, BPM'in 0,1'e
  yuvarlanması.
- Sahibinin bilgisayarında Y1 ve Y2 (`docs/dj/YEREL-OTURUM.md`); DJ Aşama B2, C, D, E.
- SENTEZ §5'in kalanı: #4 (SMC, Harmonix, GiantSteps; ton, bölüm, söz karneleri), #6 (söz kayması, Mad Love), #7
  (aksak önseli), #9 (ton), #10 (metamorfik/fuzz testleri analizde), #11 (güvenli modda planlanmış parlaklık; sahibinin
  onayı), #12 (GPU yolu), §6 birincil kaynak listesi.
- MUSDB: SCNet XL IHF, BS-RoFormer, harman, başlangıç F1 ve zarf ölçüleri (ZFTurbo izni 7 Kasım "her kaynaktan
  yararlan" kararıyla verilmiş sayılır).
- Test kalitesi açık iş 3 (CI'da sınanmayan kalite hedefleri) ve 9 (TST-06, TST-07b/c, TST-08); kaçan bozmalarda
  decode, tempo, beats.
- Ritim: parça parça ölçü; üç ayrı kilit bulgusu. Drop v2 (karar B), DnB temposu, maksumda yanlış aksak; sahibinin
  5–10 Türkçe şarkılık söz denemesi; FLAC kanal maskesi, CAF `Custom`, WebM başlığı, Opus dolgusu; kütüphane renk
  sorusu; Sahneler v2.

## D. `docs/gorev/FINDINGS.json` maddelerinin bugünkü durumu

Dosya 20 Ekim'den beri güncel değil; "açık" görünen 14 maddenin çoğu 22 Ekim'de ve #105'te kapandı.

| Madde      | Dosyada     | Bugün                                                  | Kanıt                                          |
| ---------- | ----------- | ------------------------------------------------------ | ---------------------------------------------- |
| KUT-01     | awaiting_ci | Kapandı                                                | `scan.rs:230-231, 371`; testler `:649`, `:710` |
| KUT-07     | awaiting_ci | Kapandı                                                | `scan.rs:649-795`                              |
| SES-05     | awaiting_ci | Kapandı                                                | `decode.rs:45-49`; testler                     |
| N1         | awaiting_ci | Kapandı                                                | `player/tests.rs:163`                          |
| N2         | awaiting_ci | Kapandı                                                | `service.rs:695-716`                           |
| N3         | awaiting_ci | Kapandı                                                | `service.rs:421-428`                           |
| N4         | awaiting_ci | Kısmen (her dosya ayrı kaynak; arayüzde gruplanıyor)   | `service.rs:430`                               |
| N5         | awaiting_ci | Konusu kalktı (çip listesi yok)                        | `LibraryPanel.tsx:746`                         |
| MAT-03     | deferred    | Kapandı                                                | `peq.rs:64-67`                                 |
| MAT-08     | deferred    | Açık görünüyor (düşük; ölçülmedi)                      | `loudness.rs:34, 160-180`                      |
| ARA-01     | deferred    | Kapandı (kare süresi bekçisi hariç)                    | `useVisualFeed.ts:59-60, 127`                  |
| ARA-03     | deferred    | Kapandı                                                | `LibraryPanel.tsx:388-391`                     |
| ARA-04     | deferred    | Kapandı                                                | `PlayerScreen.tsx:463-505`                     |
| LATER-LIST | deferred    | Çoğu kapandı; kalan KUT-04, ANL-17, ARA-01 bekçisi     | `devlog 2026-10-22.md:131-132`                 |
| N7         | verified    | Açık                                                   | `scan.rs:579-582`                              |
| N8         | verified    | Açık, ölçülmedi                                        | `service.rs:400-438`                           |
| N12        | verified    | Açık                                                   | `decode.rs:587`                                |
| SES-03     | decided     | Çelişki: "şimdi değil" diyor, MMCSS 22 Ekim'de eklendi | `devlog 2026-10-22.md:55-58`                   |
