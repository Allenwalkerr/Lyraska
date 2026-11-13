# Ton paketi: Rust girişinin ölçümü (13 Kasım 2026)

Ölçüm, ön kayıt commit'inden (`35fe63e`, [`PAKET-ON-KAYIT.md`](PAKET-ON-KAYIT.md); ölçümden önce push edildi) sonra
yapıldı. Ölçüt ve eşikler değiştirilmedi. Ham sonuçlar [`sonuclar/`](sonuclar/) altında (`*-ton-paketi*.jsonl`,
`degerlendirme-*-ton-paketi.txt`); araçlar `examples/ton_olcum.rs` (`ozellik`, `ag`, `paket`) ve
[`paket_karsilastir.py`](paket_karsilastir.py). Ses depoya girmez.

## Veri

- **GTZAN:** 837 parça (arşiv SHA-256 `b28cc067…`, ton karnesiyle aynı; Hugging Face `marsyas/gtzan`).
- **GiantSteps Key (604):** JKU yedeği bu oturumda kapalıydı (ön kayıtta yazılı). Yedek kaynak Hugging Face
  `ltuncay/chime-giantsteps-key` `test` bölümü: 604 parçanın 604'ü, her WAV yansının manifestindeki SHA-256 ile tuttu.
  Bu WAV'lar ton v2'nin çözdüğü LOFI mp3'lerin başka bir çözücüyle çözülmüş hâli (44,1 kHz stereo float, 120 sn).
- **GiantSteps MTG (GSMTG):** ses kaynağı (JKU) kapalı, Hugging Face'te yansısı bulunamadı: **ölçülmedi**. (Ton v2'de
  de A için GSMTG yalnızca bilgiydi: madmom'un eğitim verisi.)
- Tek sapma (araç, yöntem değil): GiantSteps parça parça işlenirken oturumun disk payı doldu, 6 yığının (15, 16, 18–21)
  WAV'ları bozuk yazıldı (SHA tutmadı). O yığınların bütün kayıtları silindi ve aynı araçla yeniden işlendi; sonda
  604/604 WAV'ın SHA'sı tuttu, her parça bir kez sayıldı.

## Sonuç

| Ölçüm                              | Ölçüt (önceden yazılı)        | GTZAN (837)                  | GiantSteps (604)     | Karar     |
| ---------------------------------- | ----------------------------- | ---------------------------- | -------------------- | --------- |
| 1. Özellik matrisi (aynı int16)    | her parçada en büyük ≤ 1e-5   | **4,8·10⁻⁷**; aşan 0         | **4,8·10⁻⁷**; aşan 0 | **KABUL** |
|                                    | kare sayısı aynı              | 837/837                      | 604/604              |           |
| 2. Ağ, aynı girdi (Rust + tract)   | ton v2 `tahmin`'iyle ≥ %99,5  | **837/837 (%100)**           | **604/604 (%100)**   | **KABUL** |
|                                    | olasılık farkı (bilgi)        | ≤ 1,0·10⁻⁶ (jsonl 6 basamak) | –                    |           |
|                                    | numpy ağıyla aynı int16 (ek)  | 837/837; fark ≤ 6,6·10⁻⁷     | 604/604              |           |
| 3. Ürünün yolu (symphonia, rubato) | ton v2'yle ≥ %99,5 (birlikte) | 836/837 (%99,88)             | 604/604 (%100)       | **KABUL** |
|                                    |                               | 1440/1441 = **%99,93**       |                      |           |

Ürünün yolunun puanları (mir_eval tek yönlü beşli, `ton_olcum degerlendir`; ton v2'nin aynı ölçüsüyle):

| Set        | Ağırlıklı puan       | Tam doğru | Camelot komşuluğu | Gösterilen (güven ≥ 0,35) kapsama | Ton v2 (numpy, ffmpeg)  |
| ---------- | -------------------- | :-------: | :---------------: | :-------------------------------: | ----------------------- |
| GiantSteps | **73,0** (69,8–76,3) |   67,9    |       82,9        |               %93,0               | 73,0 (69,7–76,2), %93,0 |
| GTZAN      | **69,8** (67,0–72,6) |   64,2    |       77,9        |               %90,7               | 69,7 (66,9–72,5), %90,7 |

Puanlar ton v2'nin GA'sı içinde. Kapsamanın aynı çıkması güven ölçeğinin (p 0,30 ↔ ürünün 0,35'i) doğru taşındığını
gösterir: ton v2'nin kalibrasyonu p ≥ 0,30'da GiantSteps %93,0, GTZAN %90,7 kapsama bulmuştu. Not: madmom'un makaledeki
74,6'sı iki yönlü beşliyle hesaplanır; buradaki bütün puanlar mir_eval'in tek yönlü kuralıyla (GTZAN'da iki yönlü
kuralla 72,2, `degerlendirme-gtzan-ton-paketi.txt`).

## Ek denetimler (ön kayıt dışı; ana oturumun isteği)

- **Yansının kimlikleri ve etiketleri:** yansı manifestindeki 604 parça kimliği ton v2'nin 604'üyle aynı küme, 604'ünün
  etiketi (`targets.key`) ton v2'nin etiketiyle aynı ton.
- **mp3 çözücüsü:** yansı WAV olduğu için GiantSteps'teki 3. ölçüm programın mp3 çözücüsünü (symphonia) sınamaz; GTZAN
  da WAV'dır (orada sınanan yeniden örnekleme). Bu yüzden iki yığının 46 parçası ffmpeg/libmp3lame ile 128 kb/sn mp3'e
  kodlandı ve **aynı mp3'te** madmom'un yolu (ffmpeg çözme → int16 → numpy aktarımı, [`paket_mp3.py`](paket_mp3.py))
  ile programın yolu (`ton_olcum paket`: symphonia çözme) karşılaştırıldı: **46/46 aynı ton**; ton v2'nin asıl LOFI
  mp3'lerdeki tahminiyle de 46/46 (`sonuclar/giantsteps-ton-paketi-mp3.jsonl`). Asıl Beatport mp3'leri burada yok.

## Uyuşmayan

| Set   | Parça        | Ürünün yolu          | Ton v2                 | Neden                                                                                                                                                                                                                                |
| ----- | ------------ | -------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| GTZAN | hiphop.00028 | do minör (p ≈ 0,427) | do majör (p = 0,42704) | Ton v2'de iki ton neredeyse eşit (do majör 0,42704, do minör 0,42699; fark 4,6·10⁻⁵). Aynı int16'da (2. ölçüm) Rust tonu ton v2'yle aynı: ayrım girişten, 22,05 → 44,1 kHz'e yeniden örnekleyicinin farkından (rubato ↔ swresample). |

## Süre (bilgi; bulut makinesi, tek iş parçacığı, release)

- Ağ (tract, plan kurma dahil): 120 sn'lik parçada ortalama **0,11 sn**.
- Özellik çıkarımı: 837 GTZAN parçası (30 sn) toplam 8 sn.
- Ürünün bütün analizi (çözme, spektrum, ritim, ses yüksekliği, kroma, ton paketi): GiantSteps 0,79 sn, GTZAN 0,30 sn.

## Bozma tablosu (birim testleri hangi hatayı yakalıyor)

Her bozma ayrı uygulanıp ilgili testler çalıştırıldı (`cargo test --lib`, ayrı çalışma kopyası).

| #   | Bozma                                                | Sonuç                                                       |
| --- | ---------------------------------------------------- | ----------------------------------------------------------- |
| 0   | Hann paydası N (madmom N − 1)                        | yakalandı (numpy değerleri)                                 |
| 1   | pencere /32767 yok                                   | yakalandı                                                   |
| 2   | frekans → kutu: hep üstteki                          | yakalandı (süzgeç takımı, akor, numpy değerleri)            |
| 3   | tekrar eden kutular atılmıyor                        | yakalandı (bant sayısı, sinüs, numpy)                       |
| 4   | dar süzgeç kuralı (`stop − start < 2`) yok           | **kaçtı: eşdeğer** (tekil sıralı kutularda hiç tetiklenmez) |
| 5   | pencere karenin başından (ortası değil)              | yakalandı (kare yeri, numpy)                                |
| 6   | kare sayısı taban (madmom tavan)                     | yakalandı                                                   |
| 7   | log10 yerine ln                                      | yakalandı                                                   |
| 8   | int16: yarımda sıfırdan uzağa (ffmpeg çifte)         | yakalandı                                                   |
| 9   | sınıf sırası Do'dan (madmom La'dan)                  | yakalandı                                                   |
| 10  | güven ölçeksiz (p doğrudan)                          | yakalandı                                                   |
| 11  | modelin özeti denetlenmiyor                          | yakalandı                                                   |
| 12  | kısa giriş sınırı yok                                | yakalandı                                                   |
| 13  | ağın sonucu kullanılmıyor                            | yakalandı                                                   |
| 14  | ağın cevap veremediği şarkı kroma sürümüyle saklanır | yakalandı (sonsuz yeniden analiz)                           |
| 15  | önbellek hep paketsiz sürüm yazar                    | yakalandı                                                   |
| 16  | beklenen sürüm paketi görmez                         | yakalandı                                                   |
| 17  | kurulumda özet denetimi yok                          | yakalandı                                                   |
| 18  | kurulum doğrudan hedefe yazar (geçici dosyasız)      | yakalandı                                                   |
| 19  | ağla bulunan şarkıda bölüm tonları görünür           | yakalandı                                                   |
| 20  | albüm sorgusu kullanılmayan parametre bağlar         | yakalandı (bağımsız incelemenin bulgusu, testle)            |
| 21  | 20 dk'yı aşan şarkıda yeniden örnekleme sürer        | **kaçtı**: yalnızca boşa işlemci; testi > 20 dk ses ister   |

## Kalan

- GSMTG ölçülemedi (ses kaynağı yok).
- Sahibinin kütüphanesinde (Türkçe, makam) ölçülmedi: DOGRULAMA I4.
- Seçicinin ton ağırlığı yeni tonla yeniden ölçülmedi (ton v2 öneri 4; ayrı iş).
- Programın içindeki paketsiz yolun güçlenmesi (Essentia bgate aktarımı, ton v2 öneri 1) ayrı iş.
