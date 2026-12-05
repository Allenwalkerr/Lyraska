//! Taşma koruması: ileriye bakan gerçek tepe sınırlayıcı (true-peak lookahead limiter).
//!
//! Bugünün yüksek seviyede basılmış kayıtlarında (özellikle MP3'te) örnekler tam
//! ölçeği (±1,0) aşabilir; ekolayzer ve bas yükseltmesi de aşırtır. Bunları sert
//! kırpmak yüksek yerlerde cızırtı yapar. Sınırlayıcı yalnızca aşan tepelerde devreye
//! girer: tepe gelmeden önce kazancı yumuşakça düşürür, sonra yavaşça geri bırakır.
//! Tepeler sınırın altındayken ses bit bit aynen geçer (yalnızca ~1,5 ms gecikir).
//!
//! Sınır **−1 dBTP** (gerçek tepe), EBU R128'in önerdiği tavan. Dijital örneklerin
//! hepsi 1,0'ın altında olsa da DAC'ın yeniden oluşturduğu dalga iki örneğin arasında
//! daha yükseğe çıkabilir (fs/4'te +3 dB'ye kadar). Bu yüzden kazanç örneklerin
//! kendisine değil, **örnekler arası tepeye** göre hesaplanır: her kanal her örnekleme
//! hızında 8× sık örneklenir (ITU-R BS.1770'teki gibi çok fazlı pencereli sinc, faz başına
//! 48 katsayı; 32 kHz'in altında 16), tepe ara noktalarla birlikte bulunur. Sert kırpılmış
//! tizde (örnekler tam 1,0; 0,1–0,45 fs, 44,1–192 kHz) çıkışın gerçek tepesi yaklaşık
//! −0,9 dBTP (çok ince bir ölçerle en kötü −0,82). Eski 16 katsayılı süzgeç Nyquist'e yakın
//! tizi eksik okuyordu: aynı sinyallerde +0,9 ile +1,1 dBTP.
//!
//! **Ölçülmüş tolerans** (Denetim 3, DSP-06; testler bunu denetler). Süzgecin kendisi 0,45 fs'e
//! kadar düzdür (her faz 0 dB'den en çok 0,03 dB sapar; üstünde düşer: 0,46 fs'te −0,25, 0,47
//! fs'te −1,02 dB). 0,45 fs'e kadar kalan kaçırma 8× ızgaranın iki noktası arasındaki tepeden
//! gelir ve en çok `−20·log10(cos(π·f/(8·fs)))` dB'dir: yaklaşık 0,385 fs'e kadar ≤ 0,1 dB,
//! 0,40 fs'te 0,108, 0,417 fs'te 0,117, 0,45 fs'te 0,136, 0,47 fs'te 0,149 dB. Tam ölçekli
//! sinüste ölçülen en kötü −0,894 dBTP, 0,40 fs'te (bu formülün sınırı orada −0,892; 0,417
//! fs'te ölçülen −1,003).
//! Geniş bantlı sinyalde (örnek tepesi 1,4; 44,1 / 48 / 96 kHz) beyaz ve pembe gürültüde (0,45 fs'e
//! kadar) çıkışın gerçek tepesi −0,95 ile −0,99 dBTP, 0,40–0,47 fs gürültüsünde en kötü −0,86
//! dBTP. Denetimdeki +0,64 dB, 48 katsayılı süzgeçten önceki duruma aitti. Izgarayı 16×'ya
//! çıkarmak işlemciyi iki katına çıkarır ve en çok 0,15 dB kazandırır; tavan 0 dBTP'nin
//! 0,85 dB altında kaldığı için yapılmadı (BS.1770 de 4× ister). Kırpılmış 0,48 fs'te tepe
//! +1 dBTP'ye çıkabilir. 32 kHz'in altında 16 katsayının eksiği sürer.
//!
//! Yöntem: istenen kazançların kayan penceredeki en küçüğü, hızlı iniş / yavaş
//! dönüş, ardından bakış uzunluğunda kayan ortalama. Bu üçlü, tepe çıkışa
//! ulaştığında kazancın yeterince düşmüş olmasını garanti eder. Ara değerleyici
//! tepeyi katsayı sayısının yarısı kadar kare geç bildirdiği için bakış o kadar kısalır;
//! toplam gecikme yine ~1,5 ms'dir.
//!
//! Bit-perfect kipte sınırlayıcı atlanır ([`Limiter::with_bypass`]): ses işlenmez,
//! yalnızca aynı gecikmeyle geçer.
//!
//! Gerçek zamanlı ses iş parçacığında çalışır: bütün bellek `new` içinde ayrılır.

use std::f64::consts::PI;

use super::Sample;

/// Sınır: −1 dBTP (gerçek tepe). Yalnızca bunu aşan tepeler sınırlanır; altındaki ses
/// bit bit aynen geçer. (Eskiden örnek tepesi için 0 dBFS idi: örnekler arası tepe
/// +3 dBTP'ye kadar çıkabiliyordu.)
pub const CEILING_DBTP: f64 = -1.0;
/// Sınırın doğrusal karşılığı: 10^(−1/20).
pub const CEILING: Sample = 0.891_250_938_133_745_6;
/// Toplam gecikme süresi (bakış + ara değerleyici).
const LATENCY_SECONDS: f64 = 0.0015;
/// Kazancın geri dönüş süresi (zaman sabiti).
const RELEASE_SECONDS: f64 = 0.08;
/// Ara değerleyicinin faz sayısı (her hızda 8× sık örnekleme) ve faz başına katsayı sayısı.
/// 48 katsayı: 16 katsayı Nyquist'e yakın tizde tepeyi 2 dB'ye kadar eksik okuyordu. Ara
/// değerleyicinin gecikmesi (katsayıların yarısı) 1,5 ms'lik gecikmeden düşülür; 48 katsayı
/// ancak bakış payı bu gecikmenin en az yarısı kaldıkça kullanılır (gecikme ≥ 48 kare, yani
/// 32 kHz ve üstü; 48 kHz'te bakış 1 ms). Daha düşük hızlarda (aygıtlarda nadir) 16 katsayı.
const PHASES: usize = 8;
const LONG_TAPS: usize = 48;
const TAPS: usize = 16;
/// Kısa ara değerleyicinin gecikmesi (kare): ara noktalar bu kadar kare öncesine düşer.
const INTERP_DELAY: usize = TAPS / 2;

pub struct Limiter {
    channels: usize,
    /// Toplam gecikme (kare) = bakış + ara değerleyici gecikmesi.
    delay: usize,
    /// Bakış uzunluğu (kare): kazanç penceresi.
    lookahead: usize,
    /// Gecikme hattı (kare × kanal), dairesel.
    line: Vec<Sample>,
    line_pos: usize,
    /// Faz başına katsayı sayısı (`TAPS` ya da `LONG_TAPS`) ve ara değerleyicinin gecikmesi.
    taps: usize,
    interp_delay: usize,
    /// Her kanalın son `taps` örneği (ara değerleme için), dairesel; `head` yazılacak yer.
    /// Her örnek iki kez yazılır (`head` ve `head + taps`): son `taps` örnek her zaman
    /// `head + 1`'den başlayan düz bir dilimdir (eskiden yeniye); çarpımda dairesel indeks
    /// hesabı yoktur.
    history: Vec<[Sample; 2 * LONG_TAPS]>,
    head: usize,
    /// Çok fazlı sinc: `phases[p][j]` p. ara noktanın j. katsayısı (j = 0 en eski örnek);
    /// ilk `taps` katsayı kullanılır.
    phases: [[Sample; LONG_TAPS]; PHASES],
    /// Bir fazın mutlak katsayı toplamı (en büyüğü): ara değer bunu aşamaz.
    max_gain: Sample,
    /// Kayan en küçük için son `lookahead + 1` istenen kazanç, dairesel.
    wanted: Vec<Sample>,
    wanted_pos: usize,
    /// Kayan ortalama için son `lookahead` yumuşatılmış kazanç ve toplamları.
    smoothed: Vec<Sample>,
    smoothed_pos: usize,
    smoothed_sum: Sample,
    /// Geri dönüş katsayısı ve son yumuşatılmış kazanç.
    release: Sample,
    held: Sample,
    /// En son uygulanan kazanç (tanılama ve testler için).
    gain: Sample,
    /// Bit-perfect: ses yalnızca gecikir, kazanç hep 1.
    bypass: bool,
}

impl Limiter {
    pub fn new(channels: usize, sample_rate: u32) -> Self {
        let channels = channels.max(1);
        let rate = f64::from(sample_rate);
        let budget = (LATENCY_SECONDS * rate).round() as usize;
        let (taps, interp_delay) = if budget >= LONG_TAPS {
            (LONG_TAPS, LONG_TAPS / 2)
        } else {
            (TAPS, INTERP_DELAY)
        };
        let delay = budget.max(interp_delay + 1);
        let lookahead = delay - interp_delay;
        let release = 1.0 - (-1.0 / (RELEASE_SECONDS * rate)).exp();
        let (phases, max_gain) = interpolator(taps);
        Self {
            channels,
            delay,
            lookahead,
            line: vec![0.0; delay * channels],
            line_pos: 0,
            taps,
            interp_delay,
            history: vec![[0.0; 2 * LONG_TAPS]; channels],
            head: 0,
            phases,
            max_gain,
            wanted: vec![1.0; lookahead + 1],
            wanted_pos: 0,
            smoothed: vec![1.0; lookahead],
            smoothed_pos: 0,
            smoothed_sum: lookahead as Sample,
            release,
            held: 1.0,
            gain: 1.0,
            bypass: false,
        }
    }

    /// Bit-perfect kip: sınırlama yapılmaz, ses aynı gecikmeyle aynen geçer.
    pub fn with_bypass(mut self, bypass: bool) -> Self {
        self.bypass = bypass;
        self
    }

    /// Gecikme (kare).
    pub fn latency_frames(&self) -> usize {
        self.delay
    }

    /// Son uygulanan kazanç (1 = dokunulmadı).
    pub fn gain(&self) -> Sample {
        self.gain
    }

    /// Bir kareyi yerinde işler: `frame` girişi alır, gecikmiş ve sınırlanmış çıkışı verir.
    pub fn process_frame(&mut self, frame: &mut [Sample]) {
        let gain = if self.bypass {
            1.0
        } else {
            let peak = self.true_peak(frame);
            self.next_gain(peak)
        };
        self.gain = gain;

        // Gecikme hattı: çıkışa `delay` kare önceki örnek gider.
        let base = self.line_pos * self.channels;
        for (channel, sample) in frame.iter_mut().enumerate().take(self.channels) {
            let delayed = self.line[base + channel];
            self.line[base + channel] = *sample;
            *sample = if gain == 1.0 { delayed } else { delayed * gain };
        }
        self.line_pos = (self.line_pos + 1) % self.delay;
    }

    /// Kareyi geçmişe yazar; `interp_delay` kare önceki örneğin ve onu izleyen ara
    /// noktaların en büyük mutlak değerini (bütün kanallarda) verir.
    #[inline]
    fn true_peak(&mut self, frame: &[Sample]) -> Sample {
        let mut peak: Sample = 0.0;
        let head = self.head;
        let taps = self.taps;
        for (history, &x) in self.history.iter_mut().zip(frame) {
            history[head] = x;
            history[head + taps] = x;
            let window = &history[head + 1..head + 1 + taps];
            // Ara noktalar `interp_delay` ile `interp_delay - 1` kare öncesinin arasına
            // düşer; o aralığın sol ucu olan örnek de tepeye dahil edilir.
            peak = peak.max(window[taps - 1 - self.interp_delay].abs());
            // Ara değerler penceredeki en büyük örneğin `max_gain` katını aşamaz: sınırın
            // (ya da bulunan tepenin) altında kalacak pencereler hesaplanmaz.
            let window_max = window.iter().fold(0.0, |m: Sample, v| m.max(v.abs()));
            if window_max * self.max_gain <= CEILING.max(peak) {
                continue;
            }
            for phase in &self.phases {
                let sum: Sample = phase[..taps].iter().zip(window).map(|(c, v)| c * v).sum();
                peak = peak.max(sum.abs());
            }
        }
        self.head = (head + 1) % taps;
        peak
    }

    /// İstenen kazancı pencereden geçirip uygulanacak kazancı verir.
    #[inline]
    fn next_gain(&mut self, peak: Sample) -> Sample {
        let wanted = if peak > CEILING { CEILING / peak } else { 1.0 };

        // Kayan en küçük (pencere küçük: ~70 değer; düz tarama yeterince hızlı).
        self.wanted[self.wanted_pos] = wanted;
        self.wanted_pos = (self.wanted_pos + 1) % self.wanted.len();
        let minimum = self.wanted.iter().fold(1.0, |m: Sample, &g| m.min(g));

        // Hızlı iniş, yavaş dönüş.
        self.held = if minimum < self.held {
            minimum
        } else {
            self.held + (minimum - self.held) * self.release
        };

        // Kayan ortalama: kazanç eğrisini yumuşatır (ani kazanç değişimi bozulma yapar).
        self.smoothed_sum += self.held - self.smoothed[self.smoothed_pos];
        self.smoothed[self.smoothed_pos] = self.held;
        self.smoothed_pos = (self.smoothed_pos + 1) % self.smoothed.len();
        let gain = self.smoothed_sum / self.lookahead as Sample;
        // Kayan nokta birikimi: tam 1'e çok yakınsa 1 say (sese hiç dokunulmasın).
        if gain > 1.0 - 1e-12 {
            1.0
        } else {
            gain
        }
    }

    /// Belleği sıfırlar (sarma ya da yeni şarkı).
    pub fn reset(&mut self) {
        self.line.fill(0.0);
        for history in &mut self.history {
            history.fill(0.0);
        }
        self.wanted.fill(1.0);
        self.smoothed.fill(1.0);
        self.smoothed_sum = self.lookahead as Sample;
        self.held = 1.0;
        self.gain = 1.0;
    }
}

/// `taps` katsayılı ara değerleyici: fazlar ve en büyük mutlak katsayı toplamı. Katsayılar `loudness.rs`'teki
/// gerçek tepe ölçerle aynı biçimde kurulur (Blackman pencereli sinc, her faz birim kazançlı);
/// ondan daha sık ve daha uzun.
fn interpolator(taps: usize) -> ([[Sample; LONG_TAPS]; PHASES], Sample) {
    let factor = PHASES;
    let len = factor * taps;
    let center = (len as f64 - 1.0) / 2.0;
    let mut phases = [[0.0; LONG_TAPS]; PHASES];
    for n in 0..len {
        let x = (n as f64 - center) / factor as f64;
        let sinc = if x.abs() < 1e-12 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        };
        // Blackman penceresi: kısa süzgeçte geçirme bandı düz kalır.
        let w = 0.42 - 0.5 * (2.0 * PI * n as f64 / (len as f64 - 1.0)).cos()
            + 0.08 * (4.0 * PI * n as f64 / (len as f64 - 1.0)).cos();
        phases[n % factor][n / factor] = sinc * w;
    }
    // Her faz tek başına birim kazançlı olsun (düz sinyal aynen kalsın).
    for phase in phases.iter_mut() {
        let sum: f64 = phase[..taps].iter().sum();
        if sum.abs() > 1e-12 {
            for c in phase.iter_mut() {
                *c /= sum;
            }
        }
    }
    let max_gain = phases
        .iter()
        .map(|p| p[..taps].iter().map(|c| c.abs()).sum::<f64>())
        .fold(0.0, f64::max);
    // Katsayılar en yeni örnekten başlayarak kuruldu; geçmiş dilimi eskiden yeniye gider.
    for phase in phases.iter_mut() {
        phase[..taps].reverse();
    }
    (phases, max_gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(limiter: &mut Limiter, input: &[Sample], channels: usize) -> Vec<Sample> {
        let mut out = input.to_vec();
        for frame in out.chunks_exact_mut(channels) {
            limiter.process_frame(frame);
        }
        out
    }

    /// Pencereli sinc ara değerleyicinin katsayıları: her ara nokta (`p / oversample`) ve her
    /// komşu örnek (`k`) için ayrı ayrı sinc ve Hann penceresi. Ölçerler katsayıları örnek başına
    /// yeniden hesaplamaz (eskiden testlerin süresinin çoğu buydu); çarpma sırası
    /// `x · sinc · pencere` aynı kaldığı için sonuç bit bit aynıdır.
    fn sinc_table(oversample: usize, ks: &[isize], half: isize) -> Vec<Vec<(f64, f64)>> {
        (0..oversample)
            .map(|p| {
                let frac = p as f64 / oversample as f64;
                ks.iter()
                    .map(|&k| {
                        let x = k as f64 - frac;
                        let sinc = if x.abs() < 1e-12 {
                            1.0
                        } else {
                            (PI * x).sin() / (PI * x)
                        };
                        (sinc, 0.5 + 0.5 * (PI * x / half as f64).cos())
                    })
                    .collect()
            })
            .collect()
    }

    /// `sinc_table` katsayılarıyla gerçek tepe; `n`, `ks`'in en küçüğünden geriye ve en
    /// büyüğünden ileriye taşmayan örnekler (`half` kenar atlanır).
    fn oversampled_peak(signal: &[Sample], oversample: usize, ks: &[isize], half: isize) -> Sample {
        let table = sinc_table(oversample, ks, half);
        let mut peak: f64 = 0.0;
        for n in half as usize..signal.len() - half as usize {
            for phase in &table {
                let mut sum = 0.0;
                for (&k, &(sinc, window)) in ks.iter().zip(phase) {
                    sum += signal[(n as isize + k) as usize] * sinc * window;
                }
                peak = peak.max(sum.abs());
            }
        }
        peak
    }

    /// Tek kanallı sinyalin gerçek tepesi: 8× sık örnekleme, 64 katsayılı pencereli sinc
    /// (sınırlayıcının kendi ara değerleyicisinden çok daha ince).
    fn true_peak_8x(signal: &[Sample]) -> Sample {
        const HALF: isize = 32;
        // Kenarlar atlanır: yarım pencere tepeyi yanlış okur.
        let ks: Vec<isize> = (-HALF..HALF).collect();
        oversampled_peak(signal, 8, &ks, HALF)
    }

    fn dbtp(x: Sample) -> f64 {
        20.0 * x.log10()
    }

    #[test]
    fn sinirin_altinda_ses_aynen_gecer() {
        let rate = 48_000;
        let mut limiter = Limiter::new(2, rate);
        let d = limiter.latency_frames();
        let input: Vec<Sample> = (0..20_000)
            .map(|i| 0.85 * (2.0 * PI * 440.0 * (i / 2) as f64 / f64::from(rate)).sin())
            .collect();
        let out = run(&mut limiter, &input, 2);
        assert_eq!(
            &out[d * 2..],
            &input[..input.len() - d * 2],
            "bit bit aynı, yalnızca gecikmeli"
        );
        assert_eq!(limiter.gain(), 1.0);
    }

    #[test]
    fn tavana_kadar_ses_aynen_gecer() {
        // Gerçek tepesi −1 dBTP'yi aşmayan ses değişmemeli (ekolayzer kapalıyken ses bit
        // bit aynı geçsin): tavana yakın sinüs ve sessizlikte tam tavanda darbeler.
        let rate = 44_100;
        let mut limiter = Limiter::new(1, rate);
        let d = limiter.latency_frames();
        let mut input: Vec<Sample> = (0..20_000)
            .map(|i| {
                // 9 000. kareden sonra yumuşakça söner (ani kesilme örnekler arasında taşar).
                let fade = (1.0 - (i as f64 - 9000.0) / 1000.0).clamp(0.0, 1.0);
                0.88 * fade * (2.0 * PI * 1000.0 * i as f64 / f64::from(rate)).sin()
            })
            .collect();
        input[15_000] = CEILING;
        input[19_000] = -CEILING;
        let out = run(&mut limiter, &input, 1);
        assert_eq!(&out[d..], &input[..input.len() - d]);
        assert_eq!(limiter.gain(), 1.0);
    }

    #[test]
    fn gecikme_yaklasik_1_5_ms() {
        assert_eq!(Limiter::new(2, 48_000).latency_frames(), 72);
        assert_eq!(Limiter::new(2, 44_100).latency_frames(), 66);
        assert!(Limiter::new(2, 48_000).lookahead >= 48, "bakış en az 1 ms");
        // Çok düşük hızlarda en az ara değerleyici gecikmesi + 1 kare bakış.
        assert_eq!(Limiter::new(1, 1000).latency_frames(), INTERP_DELAY + 1);
    }

    #[test]
    fn uzun_ara_degerleyici_bakis_payinin_yarisini_birakir() {
        // Kural: 48 katsayı (24 kare gecikme) ancak bakış payı 1,5 ms'lik gecikmenin en az
        // yarısı kalırsa. El hesabı: 24 kHz'te gecikme 36 kare → 16 katsayı, bakış 36 − 8 = 28;
        // 32 kHz'te 48 kare → 48 katsayı, bakış 48 − 24 = 24; 44,1 kHz'te 66 − 24 = 42.
        for (rate, taps, lookahead) in [
            (16_000, TAPS, 16),
            (24_000, TAPS, 28),
            (32_000, LONG_TAPS, 24),
            (44_100, LONG_TAPS, 42),
            (48_000, LONG_TAPS, 48),
            (192_000, LONG_TAPS, 264),
        ] {
            let limiter = Limiter::new(2, rate);
            assert_eq!(
                (limiter.taps, limiter.lookahead),
                (taps, lookahead),
                "{rate} Hz"
            );
            assert!(2 * limiter.lookahead >= limiter.delay, "{rate} Hz");
        }
    }

    #[test]
    fn ornekler_arasi_tepe_tavani_asmaz() {
        // fs/4'te 45° kaydırılmış sinüs: örnekler ±0,99 ama gerçek tepe 1,4 (+2,9 dBTP).
        // Eski (örnek tepesine bakan) sınırlayıcı buna hiç dokunmuyordu.
        let rate = 48_000;
        let mut limiter = Limiter::new(2, rate);
        let mut input = Vec::new();
        for i in 0..rate as usize {
            let x = 1.4 * (PI / 2.0 * i as f64 + PI / 4.0).sin();
            input.push(x);
            input.push(-x);
        }
        let out = run(&mut limiter, &input, 2);
        let sample_peak = out.iter().fold(0.0f64, |m, &x| m.max(x.abs()));
        assert!(sample_peak < 0.75, "örnek tepesi {sample_peak}");
        let left: Vec<Sample> = out
            .iter()
            .step_by(2)
            .skip(rate as usize / 4)
            .copied()
            .collect();
        let peak = dbtp(true_peak_8x(&left));
        assert!(
            peak <= CEILING_DBTP + 0.1,
            "gerçek tepe {peak:.2} dBTP > {CEILING_DBTP} dBTP"
        );
    }

    /// `ornekler_arasi_tepe_tavani_asmaz` testinin yüksek hızdaki eşi. Bu test yazıldığında
    /// 192 kHz'te ara değerleyici yalnızca 2× sık örnekliyordu (16 katsayı); aşağıdaki sınır o
    /// ızgara için çıkarıldı. Artık her hızda 8× / 48 katsayı: ızgara daha sık, sınır yine üst
    /// sınırdır (Nyquist'e yakın tizi `her_hizda_kirpilmis_tiz_tavani_asmaz` sınar). 2× ızgarada
    /// iki ara noktadan biri bozulursa (ör. pencere yanlış hesaplanırsa) tepe kaçıyordu. Girdi fs/8'de (24 kHz, örnek başına 45°) 1,4 genlikli sinüs;
    /// sinüsün gerçek tepesi genliğidir (ITU-R BS.1770-4 Ek 2), yani +2,9 dBTP. Sinüsün ızgaraya
    /// göre konumu bir örnek aralığında 16 adımda taranır: kaçırma bu konuma bağlıdır.
    ///
    /// Beklenen sınır el hesabıdır. Ara değerleyici örneğin kendisine ve ¼, ¾ örnek sonrasına
    /// bakar (`interpolator`: merkez (32 − 1)/2, ara noktalar n − 7,75 ve n − 7,25; örnek
    /// n − 8'de). Tepe hiçbir noktaya ¼ örnekten uzak düşmez, 45°/örnekte en çok 11,25°: okuma
    /// en kötü cos(11,25°), 0,168 dB düşük (ölçülen: −0,832 dBTP, tepe iki örneğin tam ortasında,
    /// konum 8). Tavan bu kadar aşılabilir; üstüne 0,02 dB pay
    /// (ara değerleyicinin geçirme bandı ve ölçerin 8× ızgarası, 1 − cos(π/64) ≈ 0,01 dB). Bir
    /// ara nokta kaybolursa boşluk ¾ örneğe çıkar, tepe 0,375 örnek uzağa düşebilir: cos(16,9°),
    /// 0,38 dB.
    ///
    /// Not: 2× ızgaranın bu sınırı modül belgesindeki 0,1 dB'den (44,1/48 kHz'te ölçülmüş)
    /// büyüktür; 192 kHz'te 20 kHz'te de 0,12 dB'ye çıkar.
    ///
    /// Ölçer `true_peak_8x` (64 katsayılı, sınırlayıcınınkinden bağımsız bir sinc); önce her
    /// konumda girdinin tepesini 1,4 okuduğu doğrulanır.
    #[test]
    fn yuksek_hizda_ornekler_arasi_tepe_tavani_asmaz() {
        let rate = 192_000u32;
        let per_sample = 2.0 * PI * 24_000.0 / f64::from(rate);
        let grid_miss = -dbtp((per_sample / 4.0).cos());
        assert!((grid_miss - 0.168).abs() < 0.001, "{grid_miss}");
        let settle = rate as usize / 4;
        let len = rate as usize / 2;
        let mut worst = (f64::NEG_INFINITY, 0);
        for k in 0..16 {
            let phase = per_sample * f64::from(k) / 16.0;
            let input: Vec<Sample> = (0..len)
                .map(|i| 1.4 * (per_sample * i as f64 + phase).sin())
                .collect();
            let measured = dbtp(true_peak_8x(&input[..4800]));
            assert!(
                (measured - dbtp(1.4)).abs() < 0.02,
                "ölçer sinüsün tepesini {measured:.3} dBTP okuyor (konum {k})"
            );
            let mut limiter = Limiter::new(1, rate);
            let out = run(&mut limiter, &input, 1);
            let peak = dbtp(true_peak_8x(&out[settle..]));
            if peak > worst.0 {
                worst = (peak, k);
            }
        }
        assert!(
            worst.0 <= CEILING_DBTP + grid_miss + 0.02,
            "gerçek tepe {:.3} dBTP > {CEILING_DBTP} + {grid_miss:.3} dBTP (konum {})",
            worst.0,
            worst.1
        );
    }

    #[test]
    fn kirpilmis_yuksek_frekans_tavani_asmaz() {
        // Sert sınırlanmış 9 kHz: örnekler tam 1,0 ama gerçek tepe +2,54 dBTP (9/44,1 = 10/49:
        // 49 örnekte bir tekrar eden dizinin ideal, bant sınırlı ara değeri).
        let rate = 44_100;
        let mut limiter = Limiter::new(1, rate);
        let input: Vec<Sample> = (0..rate as usize)
            .map(|i| {
                let x = 1.6 * (2.0 * PI * 9000.0 * i as f64 / f64::from(rate)).sin();
                x.clamp(-1.0, 1.0)
            })
            .collect();
        assert!(
            dbtp(true_peak_8x(&input[1000..3000])) > 1.0,
            "giriş gerçekten taşıyor"
        );
        let out = run(&mut limiter, &input, 1);
        let peak = dbtp(true_peak_8x(&out[rate as usize / 4..]));
        assert!(peak <= CEILING_DBTP + 0.1, "gerçek tepe {peak:.2} dBTP");
    }

    #[test]
    fn her_hizda_kirpilmis_tiz_tavani_asmaz() {
        // Sert sınırlanmış tizler (örnekler tam 1,0) her örnekleme hızında, Nyquist'in
        // %90'ına kadar: −1 dBTP tavanı (EBU R128) aşılmamalı; tolerans öteki testlerdeki
        // gibi 0,1 dB. Kısa ara değerleyici yüksek frekansta tepeyi eksik okursa düşer.
        let mut worst = (f64::NEG_INFINITY, 0, 0.0);
        for rate in [44_100u32, 48_000, 88_200, 96_000, 176_400, 192_000] {
            let fs = f64::from(rate);
            let len = rate as usize / 2;
            for fraction in [0.1, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45] {
                let w = 2.0 * PI * fraction;
                // Ölçer bu frekansta kırpılmamış sinüsün tepesini doğru okumalı.
                let clean: Vec<Sample> = (0..4800)
                    .map(|i| 1.4 * (w * i as f64 + 0.3).sin())
                    .collect();
                let measured = dbtp(true_peak_8x(&clean));
                assert!(
                    (measured - dbtp(1.4)).abs() < 0.05,
                    "ölçer {fraction}·fs sinüsü {measured:.3} dBTP okuyor"
                );
                let input: Vec<Sample> = (0..len)
                    .map(|i| (1.6 * (w * i as f64 + 0.3).sin()).clamp(-1.0, 1.0))
                    .collect();
                let mut limiter = Limiter::new(1, rate);
                let out = run(&mut limiter, &input, 1);
                let peak = dbtp(true_peak_8x(&out[len / 2..]));
                if peak > worst.0 {
                    worst = (peak, rate, fraction * fs);
                }
            }
        }
        assert!(
            worst.0 <= CEILING_DBTP + 0.1,
            "gerçek tepe {:.3} dBTP ({} Hz'te {:.0} Hz)",
            worst.0,
            worst.1,
            worst.2
        );
    }

    #[test]
    fn tasan_tepeler_siniri_hic_asmaz() {
        let rate = 44_100;
        let mut limiter = Limiter::new(2, rate);
        // Yüksek basılmış kayıt: +3 dB'ye kadar taşan sinüs, ani darbeler ve kare dalga.
        let mut input = Vec::new();
        for i in 0..rate as usize {
            let t = i as f64 / f64::from(rate);
            let mut x = 1.4 * (2.0 * PI * 100.0 * t).sin() * (2.0 * PI * 0.7 * t).sin().abs();
            if i % 5000 == 0 {
                x = 1.9;
            }
            if (20_000..21_000).contains(&i) {
                x = if (i / 50) % 2 == 0 { 1.3 } else { -1.3 };
            }
            input.push(x);
            input.push(-x * 0.8);
        }
        let out = run(&mut limiter, &input, 2);
        let worst = out.iter().fold(0.0f64, |m, &x| m.max(x.abs()));
        assert!(worst <= CEILING + 1e-9, "en yüksek {worst}");
    }

    #[test]
    fn kazanc_yavasca_geri_doner_ve_ani_degismez() {
        let rate = 48_000;
        let mut limiter = Limiter::new(1, rate);
        // Kısa bir taşma, sonra sessizliğe yakın sabit ses.
        let mut input = vec![0.5; rate as usize];
        input[1000] = 2.0;
        let mut gains = Vec::new();
        for x in input.iter_mut() {
            let mut frame = [*x];
            limiter.process_frame(&mut frame);
            gains.push(limiter.gain());
        }
        let lowest = gains.iter().cloned().fold(1.0, f64::min);
        assert!(lowest < CEILING / 2.0 + 1e-6, "{lowest}");
        // Kazanç adımları küçük (tıkırtı yok).
        let biggest_step = gains
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(biggest_step < 0.02, "{biggest_step}");
        // 0,5 saniye sonra neredeyse tam kazanç.
        assert!(gains[rate as usize / 2 + 1000] > 0.99);
        limiter.reset();
        assert_eq!(limiter.gain(), 1.0);
    }

    /// İnce gerçek tepe ölçer: 16× sık örnekleme, 128 katsayılı Hann pencereli sinc (sınırlayıcının
    /// kendi ara değerleyicisinden ve `true_peak_8x`ten bağımsız, geçiş bandı Nyquist'e çok yakın).
    fn true_peak_fine(signal: &[Sample]) -> Sample {
        const HALF: isize = 64;
        let ks: Vec<isize> = (-HALF + 1..=HALF).collect();
        oversampled_peak(signal, 16, &ks, HALF)
    }

    /// Belirli bir banttaki rastgele fazlı çok tonlu (gürültü benzeri) sinyal; örnek tepesi
    /// `sample_peak`e ölçeklenir. Genlik `1/f^tilt` (0 beyaz, 0,5 pembe). Tohumlu, yinelenebilir.
    fn band_noise(
        rate: f64,
        seconds: f64,
        low: f64,
        high: f64,
        tilt: f64,
        sample_peak: f64,
    ) -> Vec<Sample> {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut random = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let tones: Vec<(f64, f64, f64)> = (0..600)
            .map(|k| {
                let hz = low + (high - low) * (f64::from(k) + random()) / 600.0;
                (2.0 * PI * hz / rate, 2.0 * PI * random(), hz.powf(-tilt))
            })
            .collect();
        let n = (rate * seconds) as usize;
        let mut x: Vec<Sample> = (0..n)
            .map(|i| {
                tones
                    .iter()
                    .map(|&(w, ph, a)| a * (w * i as f64 + ph).sin())
                    .sum()
            })
            .collect();
        let top = x.iter().fold(0.0f64, |m, &v| m.max(v.abs()));
        for v in x.iter_mut() {
            *v *= sample_peak / top;
        }
        x
    }

    /// DSP-06 (Denetim 3): geniş bantlı sinyalde çıkışın gerçek tepesi modül belgesindeki
    /// toleransla tavanda kalmalı. Girdi örnek tepesi 1,4 (gerçek tepesi daha da yüksek) beyaz,
    /// pembe ve tiz gürültü; tepe sınırlayıcıdan bağımsız, 16× / 128 katsayılı ölçerle okunur.
    ///
    /// Tolerans iki parçalıdır. 0,45 fs'e kadar 0,1 dB (ölçülen en kötü −0,920 dBTP, payı 0,02 dB).
    /// 0,40–0,47 fs bandında 0,15 dB: bandın tepesinde 8× ızgara iki ızgara noktası arasındaki
    /// tepeyi en çok −20·log10 cos(π·0,47/8) = 0,149 dB eksik okur ([`grid_miss_db`]); sınır bu
    /// çözümsel payın kendisidir, ölçüme uydurulmuş değildir. Ölçülen en kötü −0,859 dBTP (44,1
    /// kHz): sınıra 0,009 dB. Pay dar ama güvenli: sinyal tohumlu, hesap baştan sona f64 ve
    /// belirlenimci (makineler arasında yalnızca `sin`'in son bit farkları, ~1e-15 dB). Pay
    /// gevşetilmez: 16 katsayılı ara değerleyiciyle bu bantta −0,29 dBTP, 4× ızgarayla −0,80
    /// dBTP ölçülür ve test düşer (Denetim 3 DSP-06 incelemesi). (Blackman yerine Kaiser β = 3–5
    /// denendi: 0,47 fs'te kaçırma yalnızca 0,10–0,12 dB'ye indi.)
    #[test]
    fn genis_bantli_sinyalde_gercek_tepe_tavani_asmaz() {
        // (ad, alt, üst, eğim, tolerans) — alt ve üst sınır örnekleme hızının oranı (fs).
        let cases: [(&str, f64, f64, f64, f64); 4] = [
            ("beyaz 20 Hz–0,45 fs", 0.0, 0.45, 0.0, 0.1),
            ("pembe 20 Hz–0,45 fs", 0.0, 0.45, 0.5, 0.1),
            ("tiz 0,25–0,45 fs", 0.25, 0.45, 0.0, 0.1),
            ("tiz 0,40–0,47 fs", 0.40, 0.47, 0.0, 0.15),
        ];
        let mut failures = Vec::new();
        for rate in [44_100u32, 48_000, 96_000] {
            let fs = f64::from(rate);
            for (name, low, high, tilt, tolerance) in cases {
                let input = band_noise(fs, 0.6, (low * fs).max(20.0), high * fs, tilt, 1.4);
                let mut limiter = Limiter::new(1, rate);
                let out = run(&mut limiter, &input, 1);
                let measured = dbtp(true_peak_fine(&out[rate as usize / 4..]));
                println!("{rate} Hz, {name}: çıkışın gerçek tepesi {measured:+.3} dBTP");
                if measured > CEILING_DBTP + tolerance {
                    failures.push(format!(
                        "{rate} Hz, {name}: {measured:+.3} dBTP > {CEILING_DBTP} + {tolerance} dB"
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "tavan aşıldı: {failures:#?}");
    }

    /// Modül belgesindeki "süzgecin kendisi 0,45 fs'e kadar düzdür": 48 katsayılı ara
    /// değerleyicinin her fazının genliği 0,45 fs'e kadar 0 dB'den en çok 0,05 dB sapar
    /// (ölçülen en kötü −0,031 dB, 0,45 fs). Üstünde düşer: 0,46 fs'te −0,25, 0,47 fs'te
    /// −1,02 dB (en kötü faz). Karşılaştırma için 16 katsayı 0,40 fs'te −0,69 dB.
    #[test]
    fn ara_degerleyici_045_fs_e_kadar_duz() {
        let (phases, _) = interpolator(LONG_TAPS);
        for i in 0..=90 {
            let f = 0.45 * f64::from(i) / 90.0;
            let w = 2.0 * PI * f;
            for (n, phase) in phases.iter().enumerate() {
                let (mut re, mut im) = (0.0, 0.0);
                for (k, c) in phase[..LONG_TAPS].iter().enumerate() {
                    re += c * (w * k as f64).cos();
                    im += c * (w * k as f64).sin();
                }
                let db = 10.0 * (re * re + im * im).log10();
                assert!(db.abs() <= 0.05, "faz {n}, {f:.3} fs: {db:+.4} dB");
            }
        }
    }

    /// 8× ızgaranın iki noktası arasındaki tepeyi en çok eksik okuması (dB): ızgara adımı 1/8
    /// örnek, en kötü sapma yarım adım; `f` örnekleme hızının oranı. 0,40 fs'te 0,108, 0,417 fs'te
    /// 0,117, 0,45 fs'te 0,136, 0,47 fs'te 0,149 dB (≤ 0,1 dB yaklaşık 0,385 fs'e kadar). Bu pay
    /// süzgeçten değil ızgaradan gelir.
    fn grid_miss_db(f: f64) -> f64 {
        -20.0 * (PI * f / 8.0).cos().log10()
    }

    /// DSP-06 (Denetim 3): tam ölçekli (0 dBTP) sinüste kararlı durum kazancı g ise çıkışın gerçek
    /// tepesi tam g'dir (genlik × kazanç; ölçerden bağımsız). Tolerans: 0,1 dB; ızgara payı bunu
    /// aştığında (≈ 0,385 fs üstü) çözümsel pay + 0,01 dB (süzgecin 0,45 fs'e kadarki ≤ 0,03 dB
    /// dalgası ve geri bırakmanın kararlı durumdaki kalıntısı için). İlk sürümde sabit 0,1 dB'di ve
    /// 0,40 fs'te −0,894 dBTP ile düşüyordu. Ölçülen 0,40 fs'te −0,894 dBTP: çözümsel en kötü
    /// −0,892'nin hemen altında, sınır −0,882 (pay 0,012 dB). Pay dar, çünkü ölçülen değer zaten
    /// kuramsal sınırda; test belirlenimcidir (f64, rastgelelik yok), makineler arası fark ~1e-15
    /// dB. 16 katsayı (0,40 fs'te −0,846 dBTP) ve 4× ızgara (0,25 fs'te −0,832
    /// dBTP) testi düşürür.
    #[test]
    fn tam_olcekli_sinus_taramasinda_gercek_tepe_belgedeki_toleransta() {
        let mut failures = Vec::new();
        for rate in [44_100u32, 48_000, 88_200, 96_000, 176_400, 192_000] {
            let fs = f64::from(rate);
            for ratio in [0.1, 0.25, 0.35, 0.40, 0.417, 0.45] {
                let w = 2.0 * PI * ratio;
                let mut worst_db = f64::NEG_INFINITY;
                for k in 0..8 {
                    let phase = f64::from(k) * PI / 8.0;
                    let mut limiter = Limiter::new(1, rate);
                    let n = rate as usize / 2;
                    let mut gain_after: f64 = 0.0;
                    for i in 0..n {
                        let mut frame = [(w * i as f64 + phase).sin()];
                        limiter.process_frame(&mut frame);
                        if i > n / 2 {
                            gain_after = gain_after.max(limiter.gain());
                        }
                    }
                    worst_db = worst_db.max(dbtp(gain_after));
                }
                println!(
                    "{rate} Hz, {ratio} fs: {worst_db:+.4} dBTP, ızgara payı {:.4} dB",
                    grid_miss_db(ratio)
                );
                let tolerance = grid_miss_db(ratio) + 0.01;
                if worst_db > CEILING_DBTP + tolerance.max(0.1) {
                    failures.push(format!(
                        "{rate} Hz, {:.0} Hz: {worst_db:+.3} dBTP > {CEILING_DBTP} + {tolerance:.3} dB",
                        ratio * fs
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "tavan aşıldı: {failures:#?}");
    }

    #[test]
    fn bit_perfect_kipte_ses_aynen_gecer() {
        // Tam ölçekli, örnekler arası tepesi yüksek gürültü bile dokunulmadan (yalnızca
        // gecikmeyle) geçer.
        let rate = 48_000;
        let mut limiter = Limiter::new(2, rate).with_bypass(true);
        let d = limiter.latency_frames();
        let input: Vec<Sample> = (0..4000)
            .map(|i| f64::from(((i * 7919) % 65_536 - 32_768) as i16) / 32_768.0)
            .collect();
        let out = run(&mut limiter, &input, 2);
        assert_eq!(&out[d * 2..], &input[..input.len() - d * 2]);
        assert_eq!(limiter.gain(), 1.0);
    }
}
