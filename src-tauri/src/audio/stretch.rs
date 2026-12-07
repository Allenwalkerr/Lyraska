//! Zaman germe (akıllı geçiş P6, 1. parça): perdeyi değiştirmeden hızı değiştirmek. Yöntem Bungee Basic
//! (`bungee-rs`, MPL-2.0; seçim ve ölçüm `docs/arastirma/p6-germe/SONUC.md`). Bu parça yalnızca kütüphanenin her
//! hedefte (Windows'ta MSVC dahil) derlenip bağlandığını ve doğru çalıştığını kanıtlar: çevrimdışı germe, testleriyle.
//! Çalmaya 2. parçada bağlandı (`TempoMatch::Stretch`, varsayılan kapalı; `Converter::with_tempo`): germe çözme iş
//! parçacığında yapılır, gerçek zamanlı geri çağrıda değil.
//!
//! Bungee "tanecik" (grain) API'si: her adımda istek (`Request`: girişteki konum, hız) verilir, Bungee girişin hangi
//! aralığını istediğini söyler (`specify_grain`), o aralık verilir (`analyse_grain`), çıktı parçası alınır
//! (`synthesise_grain`). Her çıktı parçası girişteki başlangıç ve bitiş konumuyla damgalıdır; konumu 0'dan önce olan
//! (ön ısınma, `preroll`) çıktı atılır. Bu yüzden API gecikmesi yoktur: çıktının ilk örneği girişin 0. örneğidir.
//!
//! Çalmaya bağlarken bilinmesi gerekenler (bağımsız inceleme, 6 Aralık 2026; ölçüldü):
//! - Tepe artabilir: tepesi 1,0 olan tık 1,08 hızda 1,45 (+3,2 dB). Çıktı taşma korumasından önce kırpılmamalı.
//! - Girişteki tek bir NaN ya da sonsuz örnek çıktının ≈ 104 ms'sini bozar (panik yok); giriş önceden temizlenmeli.
//! - Bungee konumun yaklaşık yarım pencere ilerisini ister (44,1 kHz'de ≈ 16 000 kare): akışta o kadar ileri bakış.
//! - Konum `i32`'dir (2³¹ kare: 44,1 kHz'de 13,5 saat, 384 kHz'de 1,55 saat). Akan germe sınıra yaklaşınca
//!   bozuk ses yerine hata verir ([`StreamStretch::push`]); konumu parça göreli tutmak gerekmedi (şarkı başına).
//! - Hız değişiminde `reset` verilmez; `speed` değiştirilip `next` çağrılır. Çıktı tamponu bir sonraki
//!   `synthesise_grain`'e kadar geçerlidir, hemen kopyalanır.
//! - Sona sessizlik verildiği için çok yavaş hızda (0,5) son birkaç ms söner; ±%8'de önemsiz, akışta hiç yok.

use super::Sample;
use bungee_rs::{OutputChunk, Request, Stretcher};

/// Germe hatası.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StretchError {
    #[error("zaman germe başlatılamadı: {0}")]
    Init(&'static str),
    #[error("zaman germenin girdisi geçersiz: {0}")]
    Input(&'static str),
}

/// Kabul edilen hız aralığı. Geçişte kullanılan ±%8 ölçüldü (SONUC.md); dışı reddedilir.
pub const MIN_SPEED: f64 = 0.5;
pub const MAX_SPEED: f64 = 2.0;

/// Kabul edilen örnekleme hızı. Bungee adım boyunu `log2(hız) − 6` ile bulur: 64 Hz altı ve aşırı hız C++ tarafında
/// süreci çökertir (bağımsız inceleme, 6 Aralık 2026). Aralık bugünkü ses aygıtlarını kapsar.
pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 768_000;

/// Bir çıktı parçasının en çok kare sayısı için yer (Bungee kendi tamponunu döndürür; bu yalnızca başlangıç).
const OUTPUT_PLACEHOLDER: usize = 8;

/// Okunan giriş bu kadar kareyi geçince tamponun başından atılır (kaydırma seyrek olsun).
const DRAIN_FRAMES: usize = 1 << 15;

/// Giriş bittikten sonra çıktı vermeyen tanecik sınırı (ön ısınma 3 tanecik; sonsuz döngüye karşı).
const MAX_IDLE_GRAINS: usize = 64;

/// Akan germe: giriş (kanallar iç içe) parça parça eklenir ([`push`](Self::push)), gerilmiş çıktı parça parça
/// alınır ([`pull`](Self::pull)). Sabit hız; çıktının `k`. karesi girişin `k · speed` konumundadır (gecikme yok).
///
/// Bungee bir taneciği hesaplamak için girişin bir aralığını ister (konumun yaklaşık yarım pencere ilerisine kadar);
/// o aralık henüz eklenmediyse ve giriş bitmediyse tanecik bekletilir: çıktı her zaman girişin gerçek değerleriyle
/// hesaplanır, parça boyu sonucu değiştirmez. Bellek kuruluşta ayrılır; girişin okunan başı atılır.
pub struct StreamStretch {
    stretcher: Stretcher,
    request: Request,
    channels: usize,
    /// Henüz atılmamış giriş (kanallar iç içe); ilk karesi akışın `base`. karesi.
    input: Vec<Sample>,
    base: usize,
    /// Eklenen toplam kare.
    pushed: usize,
    finished: bool,
    /// Girişi beklenen tanecik (aralığı `specify_grain`'den).
    pending: Option<(isize, isize)>,
    grain: Vec<f32>,
    placeholder: Vec<f32>,
    idle_grains: usize,
    done: bool,
    /// Eklenebilecek en çok kare (Bungee'nin `i32` konumu ve ileri bakışı için pay bırakılmış).
    max_frames: usize,
}

impl StreamStretch {
    /// `channels` kanallı, `sample_rate` hızındaki sesi `speed` hızında gerer.
    pub fn new(sample_rate: u32, channels: usize, speed: f64) -> Result<Self, StretchError> {
        if channels == 0 {
            return Err(StretchError::Input("kanal sayısı sıfır"));
        }
        if !(MIN_SPEED..=MAX_SPEED).contains(&speed) {
            return Err(StretchError::Input("hız aralık dışında"));
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(StretchError::Input("örnekleme hızı aralık dışında"));
        }
        let mut stretcher =
            Stretcher::new(sample_rate as usize, channels).map_err(StretchError::Init)?;
        let mut request = Request {
            position: 0.0,
            speed,
            pitch: 1.0,
            reset: true,
        };
        stretcher.preroll(&mut request);
        let max_input = stretcher.max_input_frame_count();
        Ok(Self {
            stretcher,
            request,
            channels,
            input: Vec::with_capacity((2 * max_input + DRAIN_FRAMES) * channels),
            base: 0,
            pushed: 0,
            finished: false,
            pending: None,
            grain: Vec::with_capacity(max_input * channels),
            placeholder: vec![0.0; OUTPUT_PLACEHOLDER * channels],
            idle_grains: 0,
            done: false,
            max_frames: (i32::MAX as usize).saturating_sub(4 * max_input),
        })
    }

    /// Girişe kare ekler (kanallar iç içe). Sonlu olmayan örnek 0 olur (Bungee'de tek NaN ≈ 104 ms bozar).
    pub fn push(&mut self, samples: &[Sample]) -> Result<(), StretchError> {
        if self.finished {
            return Err(StretchError::Input("giriş bittikten sonra ekleme"));
        }
        if !samples.len().is_multiple_of(self.channels) {
            return Err(StretchError::Input(
                "örnek sayısı kanal sayısına bölünmüyor",
            ));
        }
        if self.pushed + samples.len() / self.channels > self.max_frames {
            return Err(StretchError::Input(
                "akış Bungee'nin konum sınırını aşıyor (2³¹ kare)",
            ));
        }
        self.input
            .extend(samples.iter().map(|&v| if v.is_finite() { v } else { 0.0 }));
        self.pushed += samples.len() / self.channels;
        Ok(())
    }

    /// Giriş bitti: kalan tanecikler girişin sonundan sonrası sessizlik sayılarak hesaplanır.
    pub fn finish(&mut self) {
        self.finished = true;
    }

    /// Giriş bitti mi ([`Self::finish`] çağrıldı mı)?
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Bütün çıktı verildi mi (giriş bittikten sonra)?
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Girişin yettiği kadar çıktı hesaplar ve `out`'un sonuna ekler (kanallar iç içe).
    pub fn pull(&mut self, out: &mut Vec<Sample>) {
        let channels = self.channels;
        while !self.done {
            let (begin, end) = match self.pending.take() {
                Some(range) => range,
                None => {
                    let chunk = self.stretcher.specify_grain(&self.request);
                    (chunk.begin, chunk.end)
                }
            };
            if !self.finished && end > self.pushed as isize {
                self.pending = Some((begin, end));
                return;
            }
            let len = usize::try_from(end - begin).unwrap_or(0);
            self.grain.clear();
            self.grain.resize(len * channels, 0.0);
            for i in 0..len {
                let at = begin + i as isize;
                if at < self.base as isize || at >= self.pushed as isize {
                    continue;
                }
                let frame = (at as usize - self.base) * channels;
                for c in 0..channels {
                    self.grain[c * len + i] = self.input[frame + c] as f32;
                }
            }
            self.stretcher.analyse_grain(&mut self.grain, len);
            let mut output = OutputChunk::new(&mut self.placeholder, OUTPUT_PLACEHOLDER);
            self.stretcher.synthesise_grain(&mut output);
            let mut emitted = 0usize;
            if let [Some(first), Some(after)] = output.request {
                let n = output.frame_count;
                for f in 0..n {
                    // Karenin girişteki konumu: parçanın iki ucu arasında doğrusal. Ön ısınmanın ilk parçalarında
                    // konum NaN'dır (geçersiz tanecik): onlar da atılır; NaN karşılaştırması yanlış verdiği için açıkça.
                    let at =
                        first.position + (after.position - first.position) * f as f64 / n as f64;
                    if at.is_nan() || at < 0.0 {
                        continue;
                    }
                    if self.finished && at >= self.pushed as f64 {
                        self.done = true;
                        break;
                    }
                    for c in 0..channels {
                        let value = output
                            .data
                            .get(c * output.channel_stride + f)
                            .copied()
                            .unwrap_or(0.0);
                        out.push(Sample::from(value));
                    }
                    emitted += 1;
                }
            }
            self.stretcher.next(&mut self.request);
            if self.finished {
                self.idle_grains = if emitted == 0 {
                    self.idle_grains + 1
                } else {
                    0
                };
                if self.idle_grains > MAX_IDLE_GRAINS || self.pushed == 0 {
                    self.done = true;
                }
            }
            // Tanecik başları artar (hız > 0): bu taneciğin başından öncesi bir daha istenmez.
            let keep_from = usize::try_from(begin).unwrap_or(0).min(self.pushed);
            if keep_from >= self.base + DRAIN_FRAMES {
                self.input.drain(..(keep_from - self.base) * channels);
                self.base = keep_from;
            }
        }
    }
}

/// Tek kanallı ya da çok kanallı (her kanal ayrı dizi, eşit uzunlukta) sesi `speed` hızında çalınmış gibi gerer:
/// çıktı uzunluğu `round(n / speed)` kare, perde aynı. Çevrimdışı (bütün giriş elde); [`StreamStretch`] ile.
pub fn stretch(
    channels: &[Vec<Sample>],
    sample_rate: u32,
    speed: f64,
) -> Result<Vec<Vec<Sample>>, StretchError> {
    let count = channels.len();
    let frames = channels.first().map_or(0, Vec::len);
    if count == 0 || channels.iter().any(|c| c.len() != frames) {
        return Err(StretchError::Input("kanallar boş ya da uzunlukları farklı"));
    }
    let mut stream = StreamStretch::new(sample_rate, count, speed)?;
    let target = (frames as f64 / speed).round() as usize;
    if target == 0 {
        return Ok(vec![Vec::new(); count]);
    }
    let interleaved: Vec<Sample> = (0..frames)
        .flat_map(|f| channels.iter().map(move |c| c[f]))
        .collect();
    stream.push(&interleaved)?;
    stream.finish();
    let mut out = Vec::with_capacity((target + 1) * count);
    stream.pull(&mut out);
    let mut result: Vec<Vec<Sample>> = (0..count)
        .map(|c| out.iter().skip(c).step_by(count).copied().collect())
        .collect();
    for channel in &mut result {
        channel.resize(target, 0.0);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const RATE: u32 = 44_100;

    fn sine(freq: f64, secs: f64) -> Vec<Sample> {
        (0..(secs * f64::from(RATE)) as usize)
            .map(|n| 0.5 * (2.0 * PI * freq * n as f64 / f64::from(RATE)).sin())
            .collect()
    }

    /// Sıfır geçişlerinden frekans (orta bölümde; uçlardaki geçiş bölgesi hariç).
    fn frequency(x: &[Sample]) -> f64 {
        let (from, to) = (x.len() / 4, 3 * x.len() / 4);
        let crossings: Vec<f64> = (from..to - 1)
            .filter(|&i| x[i] <= 0.0 && x[i + 1] > 0.0)
            .map(|i| i as f64 + x[i] / (x[i] - x[i + 1]))
            .collect();
        let periods = (crossings.len() - 1) as f64;
        f64::from(RATE) * periods / (crossings[crossings.len() - 1] - crossings[0])
    }

    fn rms(x: &[Sample]) -> f64 {
        (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
    }

    /// İlk sürümün (#355) çevrimdışı germesi, değiştirilmeden: akan germenin bit bit ona eşit olduğu sınanır.
    fn stretch_reference(
        channels: &[Vec<Sample>],
        sample_rate: u32,
        speed: f64,
    ) -> Vec<Vec<Sample>> {
        let count = channels.len();
        let frames = channels[0].len();
        let target = (frames as f64 / speed).round() as usize;
        let mut out: Vec<Vec<Sample>> = vec![Vec::with_capacity(target); count];
        let mut stretcher = Stretcher::new(sample_rate as usize, count).unwrap();
        let mut request = Request {
            position: 0.0,
            speed,
            pitch: 1.0,
            reset: true,
        };
        stretcher.preroll(&mut request);
        let mut input: Vec<f32> = Vec::new();
        let mut placeholder = vec![0.0f32; OUTPUT_PLACEHOLDER * count];
        let mut guard = 0usize;
        while out[0].len() < target && guard <= 2 * target + 64 {
            guard += 1;
            let chunk = stretcher.specify_grain(&request);
            let len = chunk.len();
            input.clear();
            input.resize(len * count, 0.0);
            for (c, channel) in channels.iter().enumerate() {
                for i in 0..len {
                    let at = chunk.begin + i as isize;
                    if at >= 0 && (at as usize) < frames {
                        input[c * len + i] = channel[at as usize] as f32;
                    }
                }
            }
            stretcher.analyse_grain(&mut input, len);
            let mut output = OutputChunk::new(&mut placeholder, OUTPUT_PLACEHOLDER);
            stretcher.synthesise_grain(&mut output);
            if let [Some(first), Some(after)] = output.request {
                let n = output.frame_count;
                for f in 0..n {
                    let at =
                        first.position + (after.position - first.position) * f as f64 / n as f64;
                    if at.is_nan() || at < 0.0 || out[0].len() >= target {
                        continue;
                    }
                    for (c, channel) in out.iter_mut().enumerate() {
                        channel.push(Sample::from(output.data[c * output.channel_stride + f]));
                    }
                }
            }
            stretcher.next(&mut request);
        }
        for channel in &mut out {
            channel.resize(target, 0.0);
        }
        out
    }

    fn interleave(left: &[Sample], right: &[Sample]) -> Vec<Sample> {
        left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect()
    }

    #[test]
    fn akan_germe_ilk_surumle_bit_bit_ayni() {
        let left = sine(440.0, 2.0);
        let right: Vec<Sample> = sine(3_000.0, 2.0).iter().map(|v| 0.5 * v).collect();
        for speed in [0.92, 1.04, 1.08] {
            let expected = stretch_reference(&[left.clone(), right.clone()], RATE, speed);
            let got = stretch(&[left.clone(), right.clone()], RATE, speed).unwrap();
            assert_eq!(got, expected, "{speed}");
        }
    }

    #[test]
    fn parca_boyu_sonucu_degistirmez_girdi_beklenir() {
        let left = sine(440.0, 2.0);
        let right = sine(1_000.0, 2.0);
        let all = interleave(&left, &right);
        let run = |chunk: usize| {
            let mut stream = StreamStretch::new(RATE, 2, 1.04).unwrap();
            let mut out = Vec::new();
            for part in all.chunks(2 * chunk) {
                stream.push(part).unwrap();
                // Her eklemeden sonra çekmek: tanecik girişini beklemezse sonuç farklı çıkardı.
                stream.pull(&mut out);
            }
            stream.finish();
            stream.pull(&mut out);
            assert!(stream.is_done());
            out
        };
        let whole = run(all.len());
        for chunk in [1usize, 333, 4_096, 20_000] {
            assert_eq!(run(chunk), whole, "parça {chunk}");
        }
        // Uzunluk ≈ n / hız (bir taneciğin adımı içinde).
        let frames = whole.len() / 2;
        let expected = left.len() as f64 / 1.04;
        assert!(
            (frames as f64 - expected).abs() <= 1_024.0,
            "{frames} / {expected}"
        );
    }

    #[test]
    fn sonlu_olmayan_giris_temizlenir() {
        let mut x = sine(440.0, 1.0);
        x[1_000] = f64::NAN;
        x[2_000] = f64::INFINITY;
        let out = stretch(&[x], RATE, 1.04).unwrap();
        assert!(out[0].iter().all(|v| v.is_finite()));
    }

    #[test]
    fn akan_germe_hatali_kullanimi_reddeder() {
        assert!(StreamStretch::new(RATE, 0, 1.0).is_err());
        let mut stream = StreamStretch::new(RATE, 2, 1.0).unwrap();
        assert!(stream.push(&[0.0; 3]).is_err());
        stream.finish();
        assert!(stream.push(&[0.0; 2]).is_err());
        let mut out = Vec::new();
        stream.pull(&mut out);
        assert!(stream.is_done());
        assert!(out.is_empty());
    }

    #[test]
    fn akan_germe_konum_sinirinda_hata_verir() {
        // Bungee konumu `i32` taşır; sınırı aşan giriş bozuk ses yerine hata. Sınır payı ileri bakıştan büyük.
        let mut stream = StreamStretch::new(RATE, 2, 1.02).unwrap();
        let limit = stream.max_frames;
        assert!(limit < i32::MAX as usize && limit > 1 << 30, "{limit}");
        stream.max_frames = 1_000;
        assert!(stream.push(&[0.0; 2 * 1_000]).is_ok());
        assert_eq!(
            stream.push(&[0.0; 2]),
            Err(StretchError::Input(
                "akış Bungee'nin konum sınırını aşıyor (2³¹ kare)"
            ))
        );
    }

    #[test]
    fn germe_uzunlugu_degistirir_perdeyi_korur() {
        let input = sine(440.0, 2.0);
        for speed in [0.92, 0.96, 1.04, 1.08] {
            let out = stretch(std::slice::from_ref(&input), RATE, speed).unwrap();
            let expected = (input.len() as f64 / speed).round() as usize;
            assert_eq!(out[0].len(), expected, "{speed}");
            let f = frequency(&out[0]);
            // Varispeed perdeyi `speed` oranında kaydırırdı (%4'te 17,6 Hz); germe ±%0,5 içinde tutmalı.
            assert!((f / 440.0 - 1.0).abs() < 0.005, "{speed}: {f} Hz");
            // Ses yüksekliği korunur (orta bölüm, ±1 dB).
            let mid = &out[0][out[0].len() / 4..3 * out[0].len() / 4];
            let ratio_db = 20.0 * (rms(mid) / rms(&input)).log10();
            assert!(ratio_db.abs() < 1.0, "{speed}: {ratio_db} dB");
        }
    }

    #[test]
    fn germe_gecikmesizdir_ilk_kare_girisin_basidir() {
        // Girişin 0,5 sn'sinde tek bir tık; 1,04 hızda çıktıda 0,5 / 1,04 sn'de olmalı (konum damgası, gecikme yok).
        let mut input = vec![0.0; RATE as usize * 2];
        let click = RATE as usize / 2;
        for (k, v) in input[click..click + 32].iter_mut().enumerate() {
            *v = (1.0 - k as f64 / 32.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
        }
        let speed = 1.04;
        let out = stretch(&[input], RATE, speed).unwrap();
        let peak = out[0]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let expected = click as f64 / speed;
        let error_ms = (peak as f64 - expected) / f64::from(RATE) * 1000.0;
        assert!(error_ms.abs() < 0.5, "tık {error_ms} ms kaymış");
    }

    /// Gecikmesizlik yalnızca bir hızda değil: örnekleme hızları × hızlar × tık konumları (baş, orta, son).
    #[test]
    fn gecikmesizlik_hiz_ve_konumdan_bagimsiz() {
        for rate in [44_100u32, 48_000, 96_000] {
            let n = rate as usize;
            for speed in [0.5, 0.92, 1.08, 2.0] {
                for at in [100usize, n / 2, n - 200] {
                    let mut input = vec![0.0; n];
                    for (k, v) in input[at..at + 32].iter_mut().enumerate() {
                        *v = (1.0 - k as f64 / 32.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
                    }
                    let out = stretch(&[input], rate, speed).unwrap();
                    let peak = out[0]
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                        .unwrap()
                        .0;
                    let error_ms = (peak as f64 - at as f64 / speed) / f64::from(rate) * 1000.0;
                    assert!(
                        error_ms.abs() < 0.6,
                        "{rate} Hz, {speed}×, {at}: {error_ms} ms"
                    );
                }
            }
        }
    }

    #[test]
    fn ozdes_kanallar_ozdes_kalir() {
        let x = sine(440.0, 1.0);
        let out = stretch(&vec![x; 6], RATE, 0.96).unwrap();
        for channel in &out[1..] {
            assert_eq!(channel, &out[0]);
        }
    }

    #[test]
    fn stereo_kanallar_ayri_kalir() {
        let left = sine(440.0, 1.0);
        let right = vec![0.0; left.len()];
        let out = stretch(&[left, right], RATE, 0.96).unwrap();
        assert_eq!(out.len(), 2);
        assert!(rms(&out[0]) > 0.2);
        assert!(rms(&out[1]) < 1e-3, "sağ kanala sızma: {}", rms(&out[1]));
    }

    /// Bağımsız incelemenin bulgusu: Bungee adım boyunu `log2(hız) − 6` ile bulur; 64 Hz altında ve çok büyük hızda
    /// C++ tarafında süreç çöküyordu (SIGSEGV, bellek tükenmesi). Rust yakalayamaz; giriş reddedilmeli.
    #[test]
    fn gecersiz_ornekleme_hizi_reddedilir() {
        let x = vec![0.0; 4_000];
        for rate in [1, 32, 63, 7_999, 768_001, 3_000_000_000] {
            assert!(
                stretch(std::slice::from_ref(&x), rate, 1.04).is_err(),
                "{rate} Hz"
            );
        }
        for rate in [MIN_SAMPLE_RATE, 44_100, 192_000, MAX_SAMPLE_RATE] {
            assert!(
                stretch(std::slice::from_ref(&x), rate, 1.04).is_ok(),
                "{rate} Hz"
            );
        }
    }

    #[test]
    fn gecersiz_girdi_reddedilir() {
        assert!(stretch(&[], RATE, 1.0).is_err());
        assert!(stretch(&[vec![0.0; 10], vec![0.0; 9]], RATE, 1.0).is_err());
        assert!(stretch(&[vec![0.0; 10]], RATE, 3.0).is_err());
        assert!(stretch(&[vec![0.0; 10]], 0, 1.0).is_err());
        assert_eq!(
            stretch(&[Vec::new()], RATE, 1.0).unwrap(),
            vec![Vec::<Sample>::new()]
        );
    }
}
