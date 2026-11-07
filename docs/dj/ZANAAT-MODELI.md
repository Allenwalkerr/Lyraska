# Zanaat modeli (Bölüm II, Aşama A)

Tarih: 7 Kasım 2026. Yöntem: [`../gorev/20-BOLUM-II-DJ.md`](../gorev/20-BOLUM-II-DJ.md) §7. Protokol, hipotez ağacı ve
sapmalar [`arastirma-defteri.md`](arastirma-defteri.md)'nde; bilinmeyenler ve çürütme turu
[`BILINMEYENLER.md`](BILINMEYENLER.md)'de. Her iddianın kaynağı ve güveni [`iddialar.jsonl`](iddialar.jsonl) ve
[`kaynaklar.json`](kaynaklar.json)'da; `python3 docs/dj/hesap/iddia_denetimi.py` hepsini denetler.

**İsteğin yorumu.** Proje sahibi "en iyi 20 DJ'i derinlemesine incele" dedi. Bu belge bunu üç parça olarak ele alır:
(1) **en iyi 20 DJ yazılımı ve otomatik karıştırma sistemi**, (2) **usta insan DJ'lerin geçişi nasıl kurduğu**,
(3) **otomatik DJ ve geçiş kalitesinin nasıl ölçüldüğü**. Gerçek 20 insan DJ'in tek tek analizi Aşama B'dir ve K0
kararını bekler (en sonda).

**Etiketler.** `[KAYNAKLI]` kaynağı okundu · `[HESAPLANDI]` betikle doğrulandı (`hesap/temel_hesaplar.py`) ·
`[ÇIKARIM]` benim gerekçeli çıkarımım · `[HİPOTEZ]` sınanacak. Her işaretin yanında iddia kimliği var.

## 1. Kısa sonuç

- Otomatik DJ'lerin hepsi aynı çekirdeği paylaşıyor: ölçü başına oturan giriş, cümle uzunluğunda geçiş, aynı anda
  tek bas, vokal üstüne karışmama. Farkı **parça seçimi** ve **ızgara doğruluğu** yaratıyor.
  [ÇIKARIM · I-078, I-079]
- En iyi belgelenmiş otomatik DJ (Drum and Bass için, 2018) şarkıların %90,9'unu tamamen doğru çözümledi ve dinleyiciler
  stil benzerliğiyle seçilen mix'i 18'de 17 yeğledi. [KAYNAKLI · I-030]
- Spotify'ın 2017 deneyinde kötü geçişlerin başlıca nedeni "vuruşlar hizalı değil" (%15); ton çatışması hiç
  işaretlenmedi. [KAYNAKLI · I-019]
- Gerçek DJ'ler parçaların %86'sında temposu %5'ten az oynatıyor, geçiş uzunlukları 32 vuruşun katlarında
  yığılıyor, tonu neredeyse hiç kaydırmıyor. [KAYNAKLI · I-042, I-043, I-044]
- Ticari DJ programlarının otomatik karışımı çoğunlukla basit ses geçişi; fraz hizalı otomatik geçişi belgede açıkça
  sunan azınlıkta. Apple AutoMix'in hiç ayarı yok. Lyraska'nın açıklanabilir ve düzeltilebilir geçişi boşluğu
  doldurabilir. [ÇIKARIM · I-077, I-086] (Düzeyler: 1 yayın geçişi, 2 vuruş eşzamanlı salon karışımı, 3 efekt ve
  döngülü performans [KAYNAKLI · I-051].)

## 2. Zanaat taksonomisi

Hesaplanabilirlik: **var** (bugün analizde var), **yeni** (yeni analiz gerekir), **bilinmiyor**. Güven, o satırdaki
en zayıf halkanın güvenidir.

| Boyut                 | Tanım                                                                   | Gözlenebilir göstergeler                                                    | Lyraska'da                                                            | Kaynak                                         | Güven  |
| --------------------- | ----------------------------------------------------------------------- | --------------------------------------------------------------------------- | --------------------------------------------------------------------- | ---------------------------------------------- | ------ |
| Seçim                 | Sıradaki parçayı tempo, ton, tını/stil ve sürpriz dengesiyle seçmek     | Ardışık tempo ve ton farkı; stil uzayında uzaklık; tekrar                   | Tempo ve ton **var**; tını/stil gömmesi **yeni**                      | [KAYNAKLI · I-026, I-030, I-017, I-039]        | orta   |
| Enerji programlama    | Set boyunca ısınma, zirve, nefes, bitiş                                 | Enerji, LUFS ve BPM'in set içindeki yörüngesi                               | Parça içi enerji ve LUFS **var**; set yörüngesi **yeni**              | [KAYNAKLI · I-032, I-063]                      | düşük  |
| Gerilim–boşalma       | Build-up ve drop'u kullanmak (ör. çift drop)                            | Drop, breakdown, build-up konumu; drop güveni                               | Drop ve güven **var** (eşik 0,6)                                      | [KAYNAKLI · I-027, I-069, I-047]               | orta   |
| Fraz bilgisi          | Girişi ve çıkışı cümle (8/16/32 ölçü) sınırına oturtmak                 | Cue'nun ölçü başında ve cümle başında olması; geçiş uzunluğu ölçü cinsinden | Ölçü başı ve güven **var**; cümle sınırı **yeni**                     | [KAYNAKLI · I-044, I-045, I-047, I-025, I-036] | yüksek |
| Geçiş repertuarı      | EQ/bas takası, süzgeç, yankılı çıkış, döngü, kesme, çift drop, stem     | Bant kazanç eğrileri, efekt kullanımı                                       | İki deste ve efekt **yok** (Faz 6)                                    | [KAYNAKLI · I-028, I-054, I-007, I-038, I-040] | orta   |
| Harmonik bilinç       | Uyumlu ton seçmek ve kuralı bilerek bozmak                              | Camelot hamlesi; kroma uzaklığı                                             | Ton **var**; yumuşak puan **yeni**                                    | [KAYNAKLI · I-022, I-019, I-057, I-058, I-043] | orta   |
| Tempo yönetimi        | Fark, rampa, ortada buluşma, yarım/çift tempo köprüsü                   | Germe oranı; rampa eğimi                                                    | Tempo ve oktav **var**; germe **yok**                                 | [KAYNAKLI · I-042, I-034, I-018, I-004]        | yüksek |
| Ses ve spektral denge | Eşit yükseklik, iki basın çakışmaması                                   | LUFS sıçraması; bas bandında örtüşme                                        | LUFS ve bas tepeleri **var**; bas maskeleme ölçüsü **yeni**           | [KAYNAKLI · I-028, I-029, I-024, I-052]        | orta   |
| Vokal yönetimi        | İki vokali uzun süre üst üste bindirmemek                               | Vokal etkinliği örtüşmesi (ölçü)                                            | Söz satır zamanları vokal vekili olarak **var** (sözü olan parçada)   | [KAYNAKLI · I-030, I-056] [ÇIKARIM · I-093]    | orta   |
| Risk ve toparlanma    | Emin olunmayan yerde güvenli geçiş                                      | Güven alanları; hata sonrası davranış                                       | Ölçü ve drop güveni **var**; insan DJ için kaynak **bulamadım**       | [KAYNAKLI · I-032, I-070]                      | düşük  |
| Mikro-zamanlama       | İki ızgaranın ms düzeyinde örtüşmesi; groove                            | Vuruş farkı (ms), kayma                                                     | İki ızgara farkı **hesaplanabilir**                                   | [KAYNAKLI · I-060, I-061] [HİPOTEZ · I-088]    | düşük  |
| Kitle okuma           | Kalabalığın tepkisine göre yön değiştirmek                              | Pist doluluğu, tepki (canlı)                                                | **Karşılığı yok**; cihaz içi vekiller (atla, kilitle, dinleme süresi) | [KAYNAKLI · I-059, I-041] [ÇIKARIM · I-083]    | düşük  |
| Parça kullanımı       | Parçanın ne kadarı, nereden nereye çalınır                              | Cue-in/cue-out konumu                                                       | Bölüm sınırları **var**                                               | [KAYNAKLI · I-045, I-018]                      | orta   |
| Türe özgü normlar     | Uzun harman (house/techno/DnB) ile kesme ağırlıklı (hip-hop/pop) ayrımı | Tür, intro/outro uzunluğu, vuruşsuz bölüm                                   | Tür etiketi **yok**; yapıdan çıkarılabilir                            | [KAYNAKLI · I-054, I-062] [ÇIKARIM · I-084]    | düşük  |

**Hangi boyut hangi türde belirleyici?** Tek cümlelik "iyi DJ şudur" iddiası kurmuyorum (§9 madde 3).

| Tür ailesi                       | Kanıtla belirleyici görünen boyutlar                             | Kanıt düzeyi                                                                                                                           |
| -------------------------------- | ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| EDM (house, techno, trance, DnB) | Fraz bilgisi, tempo yönetimi, bas takası, seçimde stil yakınlığı | Güçlü: büyük veri setleri ve dinleme testleri [KAYNAKLI · I-042, I-044, I-030, I-047]                                                  |
| Hip-hop, pop, rock               | Kısa geçiş, kesme, vokal yönetimi                                | Zayıf: yalnız uygulayıcı kaynakları; ilgili kitap okunmadı [KAYNAKLI · I-054, I-062]                                                   |
| Aksak usullü ve Türk müziği      | 4/4 ve 8 ölçülük cümle varsayımı tutmaz                          | Kaynak **bulamadım**; Lyraska'nın aksak ölçü tespiti var, geçişte cümle hizası yalnız iki parça da 4/4 ise denenmeli [ÇIKARIM · I-084] |

## 3. En iyi 20 sistem

**Seçim ölçütü** (protokol §2): otomatik bir bileşen (sıra ya da geçiş), okunabilir yöntem bilgisi, Lyraska'ya
aktarılabilir ders, çeşitlilik. Okunamayanlar: Serato Pyro, DJ.Studio (yalnız pazarlama metni buldum), Goto'nun
"Mixer" adlı bir sistemi (bulamadım; en yakınları aşağıdaki Ishizaki 2009 ve Hirai'nin MusicMixer'ı).

### 3.1 Karşılaştırma

| #   | Sistem                                     | Sıradakini seçme                                    | Geçiş kurgusu                                                               | Tempo eşleme                                               | Izgara ve güven                                                                | Kaynak                                                |
| --- | ------------------------------------------ | --------------------------------------------------- | --------------------------------------------------------------------------- | ---------------------------------------------------------- | ------------------------------------------------------------------------------ | ----------------------------------------------------- |
| 1   | rekordbox                                  | Liste sırası ya da rastgele                         | Kılavuzda anlatım bulamadım                                                 | Kılavuzda bulamadım                                        | BPM/ızgara (sabit ya da dinamik), fraz, vokal analizi; ızgara 1 ms adımla elle | [KAYNAKLI · I-006]                                    |
| 2   | Serato DJ Pro                              | Kasa sırası (Autoplay)                              | Otomatik crossfade yok (forum)                                              | Pitch 'n Time eklentisi (karışımda değil, perde kilidinde) | —                                                                              | [KAYNAKLI · I-011, I-012]                             |
| 3   | Traktor Pro                                | Liste sırası (Cruise)                               | Ayarlanabilir sabit crossfade                                               | Resmî belgede yok                                          | —                                                                              | [KAYNAKLI · I-009, I-012]                             |
| 4   | VirtualDJ                                  | Liste sırası                                        | Smart (intro/outro'ya göre, 4–8 sn), Fade, kesme; çift başına elle düzeltme | Yakın tempoda vuruş eşleme; sonra BPM'i tutma              | POI işaretleri                                                                 | [KAYNAKLI · I-004, I-005]                             |
| 5   | djay Pro                                   | Liste ya da "Matching Songs" (YZ)                   | Filter, Echo, Tremolo, Riser, Neural Mix; süre ölçü ya da saniye            | Automatic, Sync, Sync + Tempo Blend                        | Yöntem yayımlanmamış (ML)                                                      | [KAYNAKLI · I-007, I-008]                             |
| 6   | Engine DJ                                  | Liste ("Play as Playlist")                          | Ayarlı crossfade                                                            | Belge bulamadım                                            | —                                                                              | [KAYNAKLI · I-010]                                    |
| 7   | Cross DJ                                   | —                                                   | Masaüstünde automix belgesi bulamadım                                       | Senkron var (elle)                                         | Ton tespiti, uyumlu parçayı vurgulama                                          | [KAYNAKLI · I-021]                                    |
| 8   | Mixed In Key + Mashup                      | Camelot hamleleri ve Energy Level önerir            | (analiz aracı)                                                              | Mashup: otomatik vuruş eşleme                              | Ton tespiti GiantSteps'te 74,6                                                 | [KAYNAKLI · I-022, I-023, I-058]                      |
| 9   | Mixxx (açık kaynak)                        | Rastgele, çalınmamışı yeğler                        | 5 kip; intro/outro işareti yoksa 10 sn sabit; crossfader sürme              | Auto DJ kendisi senkron açmaz                              | Kullanıcı ızgarası                                                             | [KAYNAKLI · I-001, I-002, I-003]                      |
| 10  | Liquidsoap (radyo, açık kaynak)            | Betikle                                             | Ses düzeyine göre tam geçiş ya da yalnız sönüm                              | Yok                                                        | Yok                                                                            | [KAYNAKLI · I-024]                                    |
| 11  | Vande Veire ve De Bie (DnB)                | Ton süzgeci → stil uzayı → vokal → ritim benzerliği | Çift drop, yuvarlanan, rahat; 16/32 ölçü; bas ve tiz takası                 | 175 BPM'e HPSS'li germe                                    | Tam eşit aralıklı özel ızgara; güven ölçüsü yok                                | [KAYNAKLI · I-025, I-026, I-027, I-028, I-029, I-031] |
| 12  | Apple Music AutoMix                        | Kullanıcının kuyruğu                                | YZ ile; uyumsuzsa basit geçiş ya da boşluk kırpma                           | Zaman germe + vuruş eşleme                                 | Yayımlanmamış                                                                  | [KAYNAKLI · I-013, I-014]                             |
| 13  | Spotify (AI DJ, Mix)                       | AI DJ: kişiselleştirme + sesli açıklama             | Mix: otomatik ya da Fade/Rise, EQ ve efekt eğrileri                         | Belge bulamadım                                            | BPM ve Camelot gösterimi                                                       | [KAYNAKLI · I-015, I-095]                             |
| 14  | Pacemaker                                  | YZ ile uyumlu parça (pazarlama)                     | Otomatik geçiş                                                              | —                                                          | —                                                                              | [KAYNAKLI · I-020]                                    |
| 15  | Bittner ve ark. 2017 (Spotify araştırması) | Tempo, ton, tınıda en kısa Hamilton yolu            | Ölçü başında; tını/kroma/yükseklik/vokal/sınır maliyeti; sabit n vuruş      | Vuruş vuruş doğrusal tempo rampası                         | Izgara hatası ana darboğaz                                                     | [KAYNAKLI · I-016, I-017, I-018, I-019]               |
| 16  | Ishizaki ve ark. 2009                      | İçerik benzerliği                                   | Crossfade                                                                   | Ortada buluşma; yarım/çift tempo ile en küçük germe        | BeatRoot                                                                       | [KAYNAKLI · I-034]                                    |
| 17  | Hirai ve ark. MusicMixer                   | Vuruş + kroma konu benzerliği                       | Benzer bölümde karışım                                                      | —                                                          | —                                                                              | [KAYNAKLI · I-035]                                    |
| 18  | Zehren ve ark. (cue tespiti)               | —                                                   | Röportaj kurallı geçiş noktası                                              | —                                                          | 4 ölçülük dönem                                                                | [KAYNAKLI · I-036]                                    |
| 19  | Chen ve ark. DJtransGAN                    | —                                                   | Öğrenilen EQ + fader, 8 ölçü                                                | —                                                          | —                                                                              | [KAYNAKLI · I-037]                                    |
| 20  | Mosaikbox (ISMIR 2024)                     | Stil, ritim, ton (perde kaydırmalı)                 | Uyumsuz stemi çıkararak                                                     | —                                                          | BeatNet üstüne sabit ızgara uydurma                                            | [KAYNAKLI · I-038]                                    |

Ek okunanlar (20'ye girmedi): DJ-MC sırayı pekiştirmeli öğrenmeyle kurar [KAYNAKLI · I-041]; DJ-AI (Sabancı, 2025)
Camelot + ±2 BPM ile çizge sırası ve üretken geçiş [KAYNAKLI · I-039]; Princeton tezi gözetimli geçiş öğrenimi
[KAYNAKLI · I-096]; TIME 2025 derlemesi alanın açık sorunlarını sayar [KAYNAKLI · I-040].

### 3.2 Bilinen zayıflıklar ve şikâyetler

- Mixxx: Auto DJ'nin vuruş eşlemesi yıllardır istenen ve ana senkron işine bağlı kalan bir konu.
  [KAYNAKLI · I-002]
- Apple AutoMix: ayar yok, geçişler bazen tuhaf, tempo ve ezgi eşlemesi her zaman tutmuyor; kendi yüklediğin
  parçada çalışmıyor. [KAYNAKLI · I-013, I-014]
- Vande Veire: sabit EQ kalıbı, güven ölçüsü yok, basit ton ve vokal tespiti. [KAYNAKLI · I-032]
- DJtransGAN: deneyimli dinleyiciler parça eşleşmesini ve cue seçimini eleştirdi. [KAYNAKLI · I-037]
- Genel: kural tabanlı geçişler tekrarlandıkça tanınıyor. [KAYNAKLI · I-040]

## 4. Usta insan DJ'ler geçişi nasıl kurar

Bu bölümün önemli kısmı uygulayıcı kaynaklarından (sınıf e) geliyor; (e) tek başına sonuç taşımadığı için her maddeyi
mümkünse gerçek mix ölçümüyle eşledim.

- **Cümle eşleme.** Uygulayıcılar cümleyi 8 ölçü sayar, girişi cümle başına koyar [KAYNAKLI · I-054]. Gerçek mix
  ölçümü bunu destekliyor: geçiş uzunlukları 32 vuruşun (8 ölçü) katlarında yığılıyor, en sık bölüm uzunluğu 16 ölçü
  [KAYNAKLI · I-044, I-047]. Farklı DJ'lerin aynı parçadaki cue noktalarının %86'sı 16 ölçü içinde
  [KAYNAKLI · I-045]. Süre karşılığı: 128 BPM'de 16 ölçü 30 sn [HESAPLANDI · I-076].
- **Bas takası.** 8 ölçülük geçişin 4. ölçüsünde gidenin bası iner, gelenin bası açılır; amaç iki kick ve iki basın
  birlikte çalmaması [KAYNAKLI · I-054, I-055]. Otomatik bir uygulaması: girişte gelenin bası ve tizi kesik, takasla
  ikisi birden yer değiştirir [KAYNAKLI · I-028]. Gerçek geçişlerin bant eğrileri ölçülebiliyor (sayısal sonuçlarını
  tam metin açılmadığı için okuyamadım) [KAYNAKLI · I-052, I-053].
- **Tempo.** Gerçek mix'lerde parçaların %86,1'i %5'ten, %94,5'i %10'dan az oynatılıyor [KAYNAKLI · I-042]; bir
  uygulayıcı kaynağı en çok 5 BPM fark öneriyor [KAYNAKLI · I-055]. Dinleyici rahatsızlığı ±%10 civarında
  başlıyor ve yavaşlatmaya daha duyarlı [KAYNAKLI · I-034].
- **Ton.** Uygulayıcı kuralı: aynı kod, ±1, A↔B güvenli; +2 enerji artışı; −5 riskli [KAYNAKLI · I-022]. Yarım ton
  karşılıkları: +1 = beşli, +2 = tam ton [HESAPLANDI · I-075]. Ama ton tespiti en iyi araçta bile kusurlu, küratörler
  ton çatışmasını işaretlemedi, deneyimli bir DJ tonu "araç, kural değil" sayıyor
  [KAYNAKLI · I-058, I-019, I-057]. DJ'ler tonu neredeyse hiç kaydırmıyor (%2,5) [KAYNAKLI · I-043].
- **Ne zaman karıştırmamalı.** Uzun karışım ton çatışmasını belirginleştirir [KAYNAKLI · I-057]; iki vokal 4–8 ölçüden
  uzun üst üste binmemeli [KAYNAKLI · I-056]; uzun karışım bölgesi olmayan parçada (hip-hop, pop) uçtan uca,
  sönümleme ya da dur–başla seçilir [KAYNAKLI · I-054].
- **Enerji ve set kurgusu.** Gerçek DJ setlerinde set boyu enerji ölçen hakemli bir çalışma **bulamadım**; elimdeki
  tek sayı gayriresmî bir tracklist analizi [KAYNAKLI · I-063]. Otomatik DJ'nin yazarları da set kurgusunu basite
  indirgediklerini söylüyor [KAYNAKLI · I-032].
- **Kitle okuma.** DJ'ler kalabalıktan çok çeşitli bilgi topluyor ve kalabalığa denetim veren teknolojiye kuşkulu
  [KAYNAKLI · I-059].
- **Kaynak kitaplar.** Butler, Brewster ve Broughton, Katz: varlıkları doğrulandı, içerikleri okunmadı
  [KAYNAKLI · I-062].

## 5. Kalite nasıl ölçülmüş

| Çalışma                 | Yöntem                                                                                                                      | Sonuç                                      | Kaynak                                  |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ | --------------------------------------- |
| Vande Veire 2018        | 18 tür hayranı, iki mix'ten hangisi iyi (çift karşılaştırma) + 1–5 puan; işaretçi bip sesleriyle dinleyerek vuruş doğruluğu | 17/18 tercih; vuruş %98,2                  | [KAYNAKLI · I-030]                      |
| Bittner 2017            | 4 küratör, 48 çift, İyi/Orta/Kötü + neden listesi; A-B testi (%10 kullanıcı)                                                | %64 İyi; kötünün başlıca nedeni ızgara     | [KAYNAKLI · I-016, I-019]               |
| Chen 2022               | 188 kişilik çevrimiçi test; tercih, akıcılık (1–5), uyum (1–3); tutarsız katılımcı elendi; Wilcoxon                         | İnsan en iyi; GAN, doğrusal, kural farksız | [KAYNAKLI · I-037]                      |
| Mosaikbox 2024          | 30 katılımcı; düzeltilmiş Wilcoxon                                                                                          | Stem çıkarma anlamlı iyi                   | [KAYNAKLI · I-038]                      |
| Ishizaki 2009           | 96 denek, tempo yavaş yavaş değişirken rahatsızlık anını bildirme                                                           | Eşik ~±%10–20                              | [KAYNAKLI · I-034]                      |
| Zehren 2020             | Uzman etiketli 134 parça; kesinlik/duyarlılık; yanlış pozitiflerin uzmanca dinlenmesi                                       | Kesinlik %86                               | [KAYNAKLI · I-036]                      |
| Kim 2020–2022, Raveform | Gerçek mix'e hizalama; geçiş yeniden kurulum hatası                                                                         | Tempo, cue, geçiş istatistikleri           | [KAYNAKLI · I-042, I-052, I-053, I-047] |
| UnmixDB                 | Bilinen gerçekli yapay mix'ler: yöntemi doğrulamak için                                                                     | —                                          | [KAYNAKLI · I-050]                      |

**Faz 6'nın "≤ 10 ms" hedefi.** Çok enstrümanlı groove'da kick/snare için fark eşiği ≈19–24 ms
[KAYNAKLI · I-060]; iki farklı sesin sırası ~20 ms'de ayırt ediliyor [KAYNAKLI · I-061]. 10 ms bu eşiklerin altında;
ama iki benzer kick'in üst üste binmesinde eşik daha düşük olabilir, bu ölçülmeli [HİPOTEZ · I-088]. Önerdiğim nesnel
ölçü: üst üste binme boyunca iki ızgaranın vuruş farkının en büyüğü ve %95'liği (ms), yanında ölçü başı kayması (vuruş
cinsinden). Hedefin ne kadar sıkı olduğunu sayı gösteriyor: 128 BPM'de yalnız 0,1 BPM fark 60 sn'de ≈47 ms kayma
yapar [HESAPLANDI · I-071].

## 6. Lisanslar (ürüne kod olarak girme açısından)

| Kod                     | Lisans                        | Ürüne girer mi                                                      | Kaynak                    |
| ----------------------- | ----------------------------- | ------------------------------------------------------------------- | ------------------------- |
| Vande Veire otomatik DJ | AGPLv3                        | Evet (7 Kasım 2026'dan beri AGPL serbest, CLAUDE.md); fikir kaynağı | [KAYNAKLI · I-033]        |
| Mixxx                   | GPL-2.0-or-later              | Kod kopyalanmaz; fikir                                              | [KAYNAKLI · I-001]        |
| Signalsmith Stretch     | MIT; Rust sarmalayıcısı MIT   | Evet                                                                | [KAYNAKLI · I-064, I-065] |
| Rubber Band             | GPL-2.0-or-later ya da ticari | Teknik olarak uyumlu; `deny.toml`'a eklemek sahibin onayı ister     | [KAYNAKLI · I-066, I-067] |
| DJtransGAN              | MIT kod; eğitim verisi yok    | Gerek yok                                                           | [KAYNAKLI · I-037]        |
| Raveform                | Kod MIT, veri CC BY 4.0       | Veri ölçüm için (depoya yalnız sayı)                                | [KAYNAKLI · I-048]        |

## 7. Lyraska için doğrudan dersler (Faz 6 parça 2–4, Faz 7)

Emek ve risk benim tahminimdir (ÇIKARIM).

1. **Önce ızgara 2.0.** Bugünkü vuruş listesine parça başına sabit ızgara uydur, uydurma artığını (ms) güven yap;
   BPM'in 0,1'e yuvarlanması germe oranında kullanılmasın. Emek orta, ses riski yok (yalnız analiz).
   [ÇIKARIM · I-079, I-081] [KAYNAKLI · I-068, I-031]
2. **Parça 2 (germesiz geçiş).** Uzun örtüşme ancak tempolar neredeyse eşitse 10 ms'yi tutar; germesiz stiller kısa
   örtüşmeli bas takası, ölçü başında kesme, yankılı çıkış ve küçük varispeed (mevcut yeniden örnekleyiciyle) olmalı.
   Cümle hizası: giden parçanın son cümlesi, gelenin ilk cümlesi; aday noktalar son %25 / ilk %20 ile sınırlanabilir.
   Emek orta, risk orta. [ÇIKARIM · I-082] [HESAPLANDI · I-072, I-073] [KAYNAKLI · I-018] [HİPOTEZ · I-089]
3. **Parça 3 (zaman germe).** İhtiyaç küçük (%8'lik sınır, ortada buluşmayla parça başı ≈%3,9); Signalsmith Stretch
   (MIT, en iyi aralığı 0,75–1,5×) önce; Rubber Band R3 daha kaliteli ama ağır ve lisans onayı ister. İkisi Lyraska'nın
   Kör test aracıyla gerçek şarkılarda karşılaştırılsın; rampa Bittner'in vuruş vuruş formülüyle, hedef tempo
   Ishizaki'nin ortada buluşmasıyla. Emek büyük, risk orta (C++ derleme bağımlılığı).
   [ÇIKARIM · I-087] [HESAPLANDI · I-074] [KAYNAKLI · I-064, I-065, I-066, I-034, I-018]
4. **Ses ve vokal.** Bas takasıyla aynı anda tek bas; LUFS zaten var. Vokal çakışmasını sözü olan parçada söz satır
   zamanlarından anla. Emek küçük, risk düşük. [KAYNAKLI · I-028] [ÇIKARIM · I-093]
5. **Parça 4 / Faz 7 (sıra).** Ton yumuşak puan; tempo oktavdan bağımsız uzaklık; set düzeyinde yol araması (Hamilton
   yolu gibi); seçim gerekçesi görünür; kullanıcı çift başına düzeltebilir. Stil/tını benzerliği en büyük kaldıraç
   olabilir. Emek büyük, risk düşük (ses yoluna dokunmaz). [ÇIKARIM · I-080, I-086] [KAYNAKLI · I-017, I-026]
   [HİPOTEZ · I-092]
6. **Kalıbı tekrar ettirme.** Geçiş stillerini olasılıklı sırayla değiştir (çift drop ardışık değil); uzun vadede
   gerçek mix eğrilerinden uyarlanmış EQ. [KAYNAKLI · I-027, I-040] [HİPOTEZ · I-091]

## 8. Kitabın §8 girdilerinin doğrulanması

| §8 girdisi                                | Sonuç                                                                                  | Kaynak                                  |
| ----------------------------------------- | -------------------------------------------------------------------------------------- | --------------------------------------- |
| Raveform                                  | Doğrulandı: veri CC BY 4.0, kod MIT, ses yok, vuruş ve hizalama sayıları var           | [KAYNAKLI · I-047, I-048]               |
| UnmixDB                                   | Doğrulandı: CC parçalı yapay mix'ler, üretim kodu MIT                                  | [KAYNAKLI · I-050]                      |
| Kim ve ark. 2020 verisi                   | Kamuya açık değil; DAFx 2022 veri seti metaveri + YouTube indirici, LICENSE yok        | [KAYNAKLI · I-094, I-049]               |
| transition-analysis, NIME 2021, DAFx 2022 | Var; NIME sayfası ve DAFx PDF açılamadı, sonuçlar özetten                              | [KAYNAKLI · I-052, I-053]               |
| Signalsmith Stretch                       | Doğrulandı (MIT, 0,75–1,5×); yeni bir sarmalayıcı daha var (signalsmith-stretch 0.1.3) | [KAYNAKLI · I-064, I-065]               |
| Rubber Band SPDX                          | GPL-2.0-or-later ya da ticari; deny.toml'da yok                                        | [KAYNAKLI · I-066, I-067]               |
| beats.rs 0,1 BPM ve 47 ms                 | Aritmetik doğru; satır artık 221                                                       | [KAYNAKLI · I-068] [HESAPLANDI · I-071] |
| Ton tespiti ~%67–77                       | Kaynak bulundu: GiantSteps'te araçlar 44,85–79,55                                      | [KAYNAKLI · I-058]                      |

## 9. Aşama A özeti ve K0 kararı (proje sahibine)

**Bulunanlar.** DJ zanaatının ölçülebilir çekirdeği (cümle, tempo, bas, ton, vokal) iyi belgelenmiş; otomatik
sistemlerin zayıf yeri ızgara ve seçim. Set boyu enerji kurgusu ve kitle okuma için güçlü kaynak yok.

**K0 sorusu: 20 DJ'in setlerini tek tek ölçelim mi?** 7 Kasım kararıyla lisans engeli kalktı. Veri bol: Raveform 4.902
mix'in ses bağlantısını, vuruşlarını ve mix–parça hizalamalarını hazır veriyor; kayıtlar çalışma makinesinde ölçülüp
depoya yalnız sayı girer. [ÇIKARIM · I-085] Asıl soru maliyet ve "her DJ'in ölçülebilir bir imzası var mı?"
[HİPOTEZ · I-090].

| Seçenek                                  | Ne yapılır                                                                                                                                                                            | Maliyet                                                | Ne kazanılır                                                          |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ | --------------------------------------------------------------------- |
| A. Tam 20 DJ                             | Her DJ için ≥10 uzun set indirilir, ölçülür (geçiş, tempo, EQ, ton, enerji)                                                                                                           | Yüksek: yüzlerce saat ses indirme ve ölçüm, ağır işlem | DJ profilleri; ama imzalar ayırt edilemeyebilir                       |
| B. Önce veri seti, sonra 8–12 DJ (öneri) | 1) Raveform'un hazır sayılarıyla (ses indirmeden; ~479 MB'lık sayı ve metin dosyası) DJ başına geçiş uzunluğu, konumu, tempo; 2) ayrım varsa en çeşitli 8–12 DJ için ses düzeyi ölçüm | Orta; 1. adım hafif                                    | Evrensel kurallar + imzanın gerçek olup olmadığı ucuzca anlaşılır     |
| C. DJ analizini atla                     | Yayımlanmış sayılarla doğrudan Faz 6'ya                                                                                                                                               | Düşük                                                  | Hız; ama Faz 7'nin "elle seçmiş gibi" hedefi için kendi verimiz olmaz |

**Önerim: B.** İlk adım hiç ses dosyası indirmeden yapılabilir ve "her DJ'in imzası var mı" sorusunu ucuzca cevaplar; imza
yoksa 20 DJ'lik pahalı analize gerek kalmaz. Ağır ses işleme başka iş bitince başlar.

**Karar (proje sahibi, 7 Kasım 2026): B → sonra 20 DJ.** "B ile başlayalım, sonra 20 DJ'i yapalım." Aşama B'nin
veri keşfi [`B0-VERI.md`](B0-VERI.md), Raveform sayılarıyla ilk ölçüm [`B1-SONUCLAR.md`](B1-SONUCLAR.md).
