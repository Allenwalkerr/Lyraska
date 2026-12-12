# Kalite ödünü taraması — 12 Aralık 2026

Sahibinin isteği: "kaliteden ödün verdiğimiz yer var, tamamını tara, en iyi sonucu istiyorum"; ardından "lisans sınırını
aşarak hiç yokmuş gibi" (yalnızca sahibi kullanacak, ticari değil). Bu taramada lisans **eleme ölçütü değildir**; GPL ile
birleşemeyen ağırlık ve kod yine depoya ve kuruluma girmez, sahibinin bilgisayarında yerel paket olarak çalışır (ton,
davul, söz paketleri gibi). İki tarama yapıldı (ikisi de Opus, yalnızca okuma); ana iddialar kodda ayrıca doğrulandı
(`net_rhythm.rs` tek düzenli ölçü, `transition_plan.rs` 41,7 sn tavan, dört modelde `MAX_SECS = 20*60`, `gl.ts`
1080p tavanı, `lyrics_model.rs` int8 → f32 açma, ritim small0).

## Yeni bulgular (etkisi büyükten küçüğe)

| #   | Ödün                                                                                                    | Kanıt                                                                                                   | Daha iyisi                                                                                       | Nerede                        |
| --- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ | ----------------------------- |
| 1   | Şarkı haritası modelin ölçü başlarını atıp tek düzenli ölçü kullanıyor (`net_rhythm.rs`)                | GTZAN 30 sn ölçü başı F 0,767 → 0,755 (`ritim-olcum/README.md`); köy işinde ölçü güveni yarısında < 0,5 | Modelin ölçü başlarını parça parça kullanmak; önce tam şarkıda ölçüm (Harmonix/BHX)              | bulut, program içi            |
| 2   | Planlayıcının örtüşme tavanı 41,7 sn (eski bekletme kuyruğu sınırı); planlı yol 60 sn'ye kadar akıtıyor | `transition_plan.rs:73`, `crossfade/planned.rs:20`; ~92 BPM altında 16 ölçü 8'e düşer                   | `max_overlap_secs` motorun gerçek sınırına                                                       | bulut (ses yolu: Opus)        |
| 3   | 20 dk'dan uzun şarkıda ritim, ton, davul ve söz modeli çalışmıyor                                       | dört dosyada `MAX_SECS`; modelsiz ritim GTZAN vuruş F 0,748, ölçü başı 0,445                            | Akan ya da parçalı giriş                                                                         | bulut                         |
| 4   | Drop gerçek seste hiç ölçülmedi (yalnızca sentetik: 22/38, 9 yanlış alarm)                              | `drop/README`                                                                                           | SSME 402 EDM parçası (Yadati ve ark. ISMIR 2014, CC ses) + SongFormBench "chorus" (doğrulanmadı) | bulut                         |
| 5   | Yapıda kroma + tını SSM (Ö-Y2) yok; 32 bant Foote                                                       | `belge-taramasi/ARASTIRMA-BELGELERI.md:76` "UNUTULMUŞ"; literatür Harmonix +0,10 (ölçülmedi)            | Ö-Y2, SongFormBench'te `yapi_olcum` ile                                                          | bulut                         |
| 6   | Ton kapısı EDM'yi yalnızca tür etiketinden tanıyor                                                      | `SONUC-EDM-KAPI.md`; ses kuralı ayırmıyor                                                               | Sesten tür: CLAP üzerinde sınıflayıcı (program içi) ya da Discogs-EffNet (yerel paket)           | bulut                         |
| 7   | Söz hizalamada ayırıcı olarak yalnız Spleeter denendi                                                   | `soz-hizalama/RAPOR`; MVSEP vokal SDR HTDemucs 8,24, MelBand-RoFormer 10,98 (ZFTurbo tablosu)           | RoFormer vokal + vokal etkinliği kanıtı satır atlamaya                                           | sahibinin GPU'su, yerel paket |
| 8   | Söz modeli int8 ağırlıkları açılışta f32'ye açılıyor: f32'nin bedeli, int8'in doğruluğu                 | `lyrics_model.rs:13-16` (366 MB → 1,2 GB)                                                               | Özgün fp32 ağırlıklar; 1B model (RTX 4050'ye sığar; işlemcide hız ölçülmedi)                     | bulut + sahibinin işlemcisi   |
| 9   | Ritim small0; final0 GTZAN'da vuruş 0,883 → 0,888, ölçü başı 0,767 → 0,783 (~1,6× yavaş; ikisi MIT)     | `ritim-olcum/README.md:87-88`                                                                           | 1'den sonra aynı düzenekte final0                                                                | bulut + sahibinin işlemcisi   |
| 10  | AAC: açık HE-AAC "too complex", örtük SBR yalnız çekirdek, 3+ kanal reddedilir                          | symphonia-codec-aac 0.6.1 `aac/mod.rs:91-96`                                                            | En azından anlaşılır Türkçe hata; faad2 (lisansı doğrulanmadı) ya da ffmpeg yerel paket          | bulut                         |
| 11  | Yerel paket adayları ölçülmedi: MuQ / MERT-330M tını, DrumSep MDX23C → ADTOF                            | MuQ GTZAN 85,5 (sızıntı riski; S3c)                                                                     | Sahibinin GPU'sunda S3c düzeniyle                                                                | sahibinin GPU'su              |
| 12  | Kulaklık: yalnız AutoEq ParametricEQ.txt; crossfeed birinci derece, HRTF yok                            | `headphone_package.rs:50`                                                                               | Tam eğriden kendi uydurma ya da FIR; SOFA HRTF                                                   | sahibinin kulağı              |
| 13  | Görseller 1080p piksel tavanı (`gl.ts:157`); 2560×1600'de ölçek ≈ 0,71                                  | kod                                                                                                     | Ekranın kendisi ya da kare süresine göre                                                         | sahibinin gözü                |

**Ödün olmadığı ölçülenler:** varispeed sinc ara değerleyicisi (rubato 5.0.1, ×1,02; en kötü yan ton −103,5 dB, büyük
ayar fark vermiyor); sınırlayıcı pratikte yalnız eşitleme kapalı + sıcak masterda çalışır (IMD ölçülmedi, düşük
öncelik); görsellere 60 Hz veri ileri tahminle telafi ediliyor. Beat This ve ton yolu (madmom + kapı, GS 73,0) alanın
en iyisinde: daha iyisi bulunamadı (2026 ritim karşılaştırması arXiv 2605.12287; S-KEY 72,1, arXiv 2501.12907).

**Zaten sırada olanlar:** kaynak ayrıştırma MUSDB ikinci tur; davul C2 (HTDemucs + ADTOF); SongFormer yerel yapı
paketi (+0,285 HR.5F); CLAP tını; germe varsayılanı (H13); Otomatik DJ'in ölçülmemiş varsayılanları
(`docs/dj/DURUM-12-KASIM.md`); makam/aksak (Ö-M3); DnB tempo oktavı.

## İş sırası (her biri bir PR; aynı anda tek iş)

1. Parça parça ölçü (1): önce ön kayıtla tam şarkıda ölçü başı ölçümü, sonra haritaya bağlama (yalnız ritim sürümü).
2. Örtüşme tavanı (2).
3. 20 dk tavanı (3).
4. Drop'u gerçek veride ölçmek (4).
5. Ö-Y2 (5).
6. CLAP tam hassasiyet + sesten tür (6; ACIK 3c ile birlikte).
7. Ritim final0 (9).
8. Söz: fp32 ve 1B, RoFormer vokal (7, 8).
9. AAC sınırları (10).
10. Sonra: MuQ/MERT, DrumSep, AutoEq tam eğri, HRTF, görsel tavanı (11–13).

## Kaynaklar

Beat This https://github.com/CPJKU/beat_this · ritim karşılaştırması https://arxiv.org/html/2605.12287 · SongFormer
https://github.com/ASLP-lab/SongFormer · ZFTurbo modelleri https://github.com/ZFTurbo/Music-Source-Separation-Training ·
Omnilingual ASR https://github.com/facebookresearch/omnilingual-asr · MuQ https://github.com/tencent-ailab/MuQ ve
https://arxiv.org/html/2501.01108 · ADTOF https://github.com/MZehren/ADTOF · drop seti
https://archives.ismir.net/ismir2014/paper/000297.pdf · söz hizalama en iyi sonucu https://arxiv.org/pdf/2306.07744
