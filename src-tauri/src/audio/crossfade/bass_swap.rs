//! Bas takası (yol haritası P5): planlı (`Aligned`) geçişte aynı anda tek bas. Örtüşmenin
//! ortasındaki ölçü sınırında (`pencere / 2`; planlayıcı çift ölçü sayısı verir: 16/8/4) gidenin
//! bası iner, gelenin bası açılır.
//!
//! Her kaynak, bas bandını kısan **alçak raf** süzgeçlerinden geçer ([`Shelves`]): iki kat, her
//! biri `KILL_DB / 2`, orta kazanç noktası [`CORNER_HZ`]. Gerekçeler (ayrıntı:
//! `docs/arastirma/akilli-gecis/TASARIM.md` 4. bölüm):
//!
//! - **Kazanç 0 dB iken süzgeç girişe eşittir** (raf katsayılarında `b = a`; `y = x` bit bit,
//!   süzgeç belleği sıfırken). Bas + kalan toplamı bu yüzden giriş: ayrıştırma (Linkwitz–Riley)
//!   toplamı ise tüm geçiren olurdu ve süzgece girişte/çıkışta faz sıçraması (tık) yapardı.
//! - Süzgeç yalnızca geçişin penceresinde çalışır; pencerenin kenarlarında kaynak ya henüz çok
//!   küçük payla girer (gelen) ya da payı sıfıra iner (giden) ya da kazancı 0 dB'dir (gelen,
//!   takastan sonra): ses sürekli kalır. Gelenin kazancı 0 dB'ye döndükten sonra hata
//!   (`y − x`) süzgecin kutuplarıyla üstel söner (`b = a` iken homojen bir özyineleme); pencerenin
//!   ikinci yarısı bunun için yeterlidir.
//! - Kazanç, takas rampasında dB cinsinden düzgün (smoothstep) değişir; ses iş parçacığına
//!   dokunulmaz, her şey çözme iş parçacığında.
//! - **Bas eşit güç eğrisini izlemez.** Eşit güçlü karışımda kaynağın payı `cos`/`sin` ile
//!   kısılır (takasta −3 dB); bas tek kaynaktan geldiği için karışımın basında −3 dB çukur
//!   açılırdı (sentetik bas ağırlıklı çiftte kısa süreli yükseklikte 2,6 LU). Bu yüzden basın
//!   etkin olduğu kaynağın rafı payın kısılmasını bastan geri alır (`+20·log10(1/pay)`, en çok
//!   +3 dB): karışımdaki bas pencere boyunca tek kaynakla sabit düzeydedir, ≈ 500 Hz üstü eşit güçlü
//!   kalır.
//!
//! Saf hesap: dosya, kilit, oynatıcı durumu yok.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::gains;
use crate::audio::Sample;

/// Bas takasının varsayılan açıklığı: oynatıcı planlı geçişte kullanır (kullanıcı ayarı yok).
/// Testler ve ölçüm aracı geçişi açıkça seçer ([`crate::audio::crossfade::CrossfadeControl`]).
pub const DEFAULT_ENABLED: bool = true;

/// Bas bandındaki toplam kısma (dB). 30 dB: kısılan basın bıraktığı pay, öteki kaynağın
/// tam basının yanında −30 dB (eş fazlı en kötü durumda +0,27 dB) ve basın "yok" sayılacağı kadar
/// derin; 40 dB'nin kazandırdığı pay işitilmez, ama rampada süzgeç daha çok oynar.
pub const KILL_DB: f64 = 30.0;
/// Rafın orta kazanç noktası (Hz). 20–120 Hz bandında ≥ 25 dB kısma (120 Hz'de −25,4 dB),
/// 200 Hz'de −15 dB, 400 Hz'de −2,5 dB, 1 kHz'de −0,1 dB: bas ve alt orta inip kalan karışım
/// eşit güçlü kalır.
pub const CORNER_HZ: f64 = 200.0;
/// Raf kat sayısı (her biri `KILL_DB / STAGES`).
const STAGES: usize = 2;
/// Rafın eğimi (`Q`): Butterworth benzeri, tepe yok.
const SHELF_Q: f64 = FRAC_1_SQRT_2;
/// Takas rampasının süresi (saniye). Rampa takas anında (ölçü sınırında) biter: gelenin
/// ilk vuruşu (ölçü başı) tam basla girer. 60 ms: bir vuruşun (≈ 480 ms) onda biri; bir EQ
/// düğmesinin hızlı çevrilişi kadar, ama süzgecin kendi zaman sabitinden (≈ 1 ms) çok yavaş
/// (tık yok, bkz. testler).
pub const RAMP_SECS: f64 = 0.06;
/// Pencere en az rampanın bu katı olmalı (rampa ve sönüm pencereye sığsın).
const MIN_WINDOW_RAMPS: usize = 8;
/// Durum bu eşiğin altına inince sıfırlanır (denormal sayılara düşmesin).
const STATE_FLOOR: f64 = 1e-30;

/// Süzgeç hangi kaynağın.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Outgoing,
    Incoming,
}

/// Takasın zamanlaması: pencere içindeki kare numarasından (`0 … len`) raf kazancı (dB).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Schedule {
    /// Pencerenin uzunluğu ve takas karesi (rampa burada biter).
    len: usize,
    swap: usize,
    ramp: usize,
}

impl Schedule {
    /// `len` karelik pencere için zamanlama; pencere rampanın 8 katından kısaysa `None`
    /// (takas yapılmaz).
    pub fn new(sample_rate: u32, len: usize) -> Option<Self> {
        let ramp = (RAMP_SECS * f64::from(sample_rate)).round() as usize;
        (ramp >= 1 && len >= MIN_WINDOW_RAMPS * ramp).then_some(Self {
            len,
            swap: len / 2,
            ramp,
        })
    }

    /// Takas karesi (pencerenin başından): rampa burada biter, gelenin bası tam açıktır.
    pub fn swap_frame(&self) -> usize {
        self.swap
    }

    /// Rampanın karesi cinsinden uzunluğu.
    pub fn ramp_frames(&self) -> usize {
        self.ramp
    }

    /// Takasın ilerlemesi: takasa kadar 0, rampada 0 → 1 (smoothstep), sonra 1.
    pub fn progress(&self, index: usize) -> f64 {
        if index >= self.swap {
            1.0
        } else if index + self.ramp <= self.swap {
            0.0
        } else {
            let t = (index + self.ramp - self.swap) as f64 / self.ramp as f64;
            t * t * (3.0 - 2.0 * t)
        }
    }

    /// Kaynağın bas rafının kazancı (dB). Basın etkin olduğu yanda (giden: takasa kadar, gelen:
    /// takastan sonra) eşit güçlü payın kısılmasını geri alır (`0 … +3,01 dB`; pencerenin
    /// sonunda gelende 0 dB'ye iner: pencere sonunda ham akışa tık yok); öteki yanda [`KILL_DB`]
    /// kısar. Takas rampasında ikisi arasında dB cinsinden düzgün geçer.
    pub fn gain_db(&self, role: Role, index: usize) -> f64 {
        let s = self.progress(index);
        let (fade_out, fade_in) = gains(index, self.len);
        // Payın kısılmasını geri alan kazanç (pay ≤ 1 ⇒ ≥ 0 dB).
        let restore = |fade: f64| -20.0 * fade.max(1e-6).log10();
        match role {
            Role::Outgoing if s >= 1.0 => -KILL_DB,
            Role::Outgoing => (1.0 - s) * restore(fade_out) - s * KILL_DB,
            Role::Incoming if s <= 0.0 => -KILL_DB,
            Role::Incoming => s * restore(fade_in) - (1.0 - s) * KILL_DB,
        }
    }

    /// Pencerenin uzunluğu.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Bir alçak raf katının katsayıları (`a0 = 1`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Coefficients {
    b: [f64; 3],
    a: [f64; 2],
}

impl Coefficients {
    /// RBJ alçak raf (`biquad::Biquad::low_shelf` ile aynı denklemler). Kazanç tam 0 ise `b = a`
    /// (`b0 = 1`): süzgeç girişe eşittir ve hata özyinelemesi homojen kalır.
    fn low_shelf(gain_db: f64, sample_rate: f64) -> Self {
        let w0 = 2.0 * PI * CORNER_HZ / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * SHELF_Q);
        let a = 10f64.powf(gain_db / 40.0);
        let k = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos + k;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos) / a0;
        let a2 = ((a + 1.0) + (a - 1.0) * cos - k) / a0;
        if gain_db == 0.0 {
            return Self {
                b: [1.0, a1, a2],
                a: [a1, a2],
            };
        }
        Self {
            b: [
                a * ((a + 1.0) - (a - 1.0) * cos + k) / a0,
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos) / a0,
                a * ((a + 1.0) - (a - 1.0) * cos - k) / a0,
            ],
            a: [a1, a2],
        }
    }
}

/// Bir kaynağın bas rafları: kanal başına [`STAGES`] kat, devrik doğrudan biçim II.
#[derive(Debug, Clone)]
pub struct Shelves {
    sample_rate: f64,
    channels: usize,
    /// `[kanal][kat]` bellek.
    states: Vec<[[f64; 2]; STAGES]>,
    /// Son kullanılan kazanç (dB) ve katsayıları.
    gain_db: f64,
    coefficients: Coefficients,
}

impl Shelves {
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let rate = f64::from(sample_rate.max(1));
        Self {
            sample_rate: rate,
            channels: channels.max(1),
            states: vec![[[0.0; 2]; STAGES]; channels.max(1)],
            gain_db: 0.0,
            coefficients: Coefficients::low_shelf(0.0, rate),
        }
    }

    /// Bellek sıfır mı (kazanç 0 dB iken süzgeç girişe eşit ve atlanabilir).
    fn is_quiet(&self) -> bool {
        self.states.iter().flatten().flatten().all(|&s| s == 0.0)
    }

    /// `block`'u (kanallar iç içe) yerinde işler. `first_index`: bloğun ilk karesinin pencerede
    /// yeri; `gain_db(i)`: o karedeki rafın toplam kazancı (dB).
    pub fn process(
        &mut self,
        block: &mut [Sample],
        first_index: usize,
        gain_db: impl Fn(usize) -> f64,
    ) {
        let channels = self.channels;
        for (local, frame) in block.chunks_exact_mut(channels).enumerate() {
            let gain = gain_db(first_index + local);
            if gain != self.gain_db {
                self.gain_db = gain;
                self.coefficients = Coefficients::low_shelf(gain / STAGES as f64, self.sample_rate);
            }
            if gain == 0.0 && self.is_quiet() {
                continue;
            }
            let Coefficients { b, a } = self.coefficients;
            for (value, stages) in frame.iter_mut().zip(self.states.iter_mut()) {
                let mut x = *value;
                for state in stages.iter_mut() {
                    let y = b[0] * x + state[0];
                    state[0] = b[1] * x - a[0] * y + state[1];
                    state[1] = b[2] * x - a[1] * y;
                    x = y;
                }
                *value = x;
            }
            if gain == 0.0 {
                // Hata söner; denormal sayılara inmesin.
                for state in self.states.iter_mut().flatten() {
                    for s in state.iter_mut() {
                        if s.abs() < STATE_FLOOR {
                            *s = 0.0;
                        }
                    }
                }
            }
        }
    }
}

/// Planlı geçişin bas takası: iki kaynağın rafları ve zamanlama.
#[derive(Debug, Clone)]
pub struct BassSwap {
    schedule: Schedule,
    outgoing: Shelves,
    incoming: Shelves,
}

impl BassSwap {
    /// `len` karelik pencere için; pencere çok kısaysa `None`.
    pub fn new(sample_rate: u32, channels: usize, len: usize) -> Option<Self> {
        Some(Self {
            schedule: Schedule::new(sample_rate, len)?,
            outgoing: Shelves::new(sample_rate, channels),
            incoming: Shelves::new(sample_rate, channels),
        })
    }

    pub fn schedule(&self) -> &Schedule {
        &self.schedule
    }

    /// Giden şarkının penceredeki bir dilimini işler (`first_index`: dilimin ilk karesinin
    /// pencere başından yeri).
    pub fn process_outgoing(&mut self, block: &mut [Sample], first_index: usize) {
        let schedule = self.schedule;
        self.outgoing
            .process(block, first_index, |i| schedule.gain_db(Role::Outgoing, i));
    }

    /// Gelen şarkının dilimi.
    pub fn process_incoming(&mut self, block: &mut [Sample], first_index: usize) {
        let schedule = self.schedule;
        self.incoming
            .process(block, first_index, |i| schedule.gain_db(Role::Incoming, i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(freq: f64, frames: usize, amp: f64) -> Vec<Sample> {
        (0..frames)
            .map(|n| amp * (2.0 * PI * freq * n as f64 / f64::from(RATE)).sin())
            .collect()
    }

    /// Tek kanallı sinyali 0 dB'den `-db`'ye sabit kısmayla süzer; kararlı durumdaki genlik oranı.
    fn steady_gain_db(freq: f64, db: f64) -> f64 {
        let frames = 48_000;
        let mut x = sine(freq, frames, 0.5);
        let mut shelves = Shelves::new(RATE, 1);
        shelves.process(&mut x, 0, |_| db);
        let tail = &x[frames / 2..];
        let peak = tail.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        20.0 * (peak / 0.5).log10()
    }

    #[test]
    fn kazanc_sifirken_siizgec_girise_bit_bit_esittir() {
        let x: Vec<Sample> = (0..10_000)
            .map(|n| 0.4 * ((n as f64) * 0.013).sin() + 0.2 * ((n as f64) * 0.71).cos())
            .collect();
        let mut y = x.clone();
        let mut shelves = Shelves::new(RATE, 1);
        shelves.process(&mut y, 0, |_| 0.0);
        assert_eq!(x, y);
    }

    #[test]
    fn raf_bas_bandini_kisar_ustunu_birakir() {
        // 20–120 Hz'de ≥ 25 dB, 1 kHz üstünde ≤ 0,15 dB.
        for hz in [20.0, 40.0, 60.0, 80.0, 100.0, 120.0] {
            let db = steady_gain_db(hz, -KILL_DB);
            assert!(db < -25.0, "{hz} Hz: {db} dB");
            assert!(db > -KILL_DB - 0.5, "{hz} Hz: {db} dB");
        }
        for hz in [1_000.0, 4_000.0, 12_000.0] {
            let db = steady_gain_db(hz, -KILL_DB);
            assert!(db > -0.15, "{hz} Hz: {db} dB");
        }
        // Raf bas bandının üstünde de etkili: 200 Hz'de ≈ −15 dB, 400 Hz'de ≈ −2,5 dB (ölçüldü).
        let (d200, d400) = (
            steady_gain_db(200.0, -KILL_DB),
            steady_gain_db(400.0, -KILL_DB),
        );
        eprintln!(
            "200 Hz {d200:.2} dB, 400 Hz {d400:.2} dB, 120 Hz {:.2}",
            steady_gain_db(120.0, -KILL_DB)
        );
        assert!((-15.5..-14.5).contains(&d200), "{d200}");
        assert!((-3.0..-2.0).contains(&d400), "{d400}");
        // Kısma 0 dB'ye yakın tutulunca ses değişmez.
        assert!(steady_gain_db(60.0, -0.01).abs() < 0.01);
    }

    #[test]
    fn zamanlama_takasta_biter_ve_giden_ile_gelen_tamamlayicidir() {
        let len = 20 * RATE as usize;
        let s = Schedule::new(RATE, len).unwrap();
        assert_eq!(s.swap_frame(), len / 2);
        assert_eq!(
            s.ramp_frames(),
            (RAMP_SECS * f64::from(RATE)).round() as usize
        );
        let out = |i| s.gain_db(Role::Outgoing, i);
        let inc = |i| s.gain_db(Role::Incoming, i);
        let (swap, ramp) = (s.swap_frame(), s.ramp_frames());
        // Başlangıçta giden 0 dB (pay ≈ 1, geri alınacak bir şey yok), gelen kısık.
        assert!(out(0).abs() < 1e-6, "{}", out(0));
        assert_eq!(inc(0), -KILL_DB);
        // Takasa kadar giden payın kısılmasını geri alır (0 … +3,01 dB, tekdüze artar), gelen kısık.
        let mut previous = out(0);
        for i in (0..swap - ramp).step_by(997) {
            assert!(
                out(i) >= previous - 1e-9 && out(i) < 3.02,
                "i = {i}: {}",
                out(i)
            );
            assert_eq!(inc(i), -KILL_DB);
            previous = out(i);
        }
        // Takasta ve sonrasında giden kısık; gelen payı geri alır ve pencere sonunda 0 dB'ye iner.
        assert_eq!(out(swap), -KILL_DB);
        assert!((inc(swap) - 3.0103).abs() < 0.01, "{}", inc(swap));
        let mut previous = inc(swap);
        for i in (swap..len).step_by(997) {
            assert_eq!(out(i), -KILL_DB);
            assert!(
                inc(i) <= previous + 1e-9 && inc(i) >= 0.0,
                "i = {i}: {}",
                inc(i)
            );
            previous = inc(i);
        }
        assert!(inc(len - 1).abs() < 1e-6, "{}", inc(len - 1));
        // Rampada ikisi de düzgün: adım başına değişim sınırlı (smoothstep'in en dik yeri).
        let steep = 1.6 * (KILL_DB + 3.02) / ramp as f64;
        for i in swap - ramp..swap {
            assert!((out(i + 1) - out(i)).abs() < steep, "giden i = {i}");
            assert!((inc(i + 1) - inc(i)).abs() < steep, "gelen i = {i}");
        }
        // Çok kısa pencerede takas yok.
        assert!(Schedule::new(RATE, 7 * ramp).is_none());
        assert!(Schedule::new(RATE, 8 * ramp).is_some());
    }

    /// Üçüncü fark: düzgün (bant sınırlı bas) sinyalde çok küçük, ani sıçramada büyük.
    fn third_difference(v: &[Sample]) -> f64 {
        // İlk 0,5 sn atlanır: süzgecin soğuk açılış geçici durumu (gelen kaynak pencerede payı ≈ 0
        // ile girer, duyulmaz) takas rampasıyla karışmasın.
        v[RATE as usize / 2..]
            .windows(4)
            .map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs())
            .fold(0.0f64, f64::max)
    }

    /// Yalnızca bas içeren sinyal (55 + 90 Hz): yüksek frekanslı bileşen üçüncü farkı bastırmasın.
    fn bass_only(len: usize) -> Vec<Sample> {
        sine(55.0, len, 0.3)
            .iter()
            .zip(sine(90.0, len, 0.2))
            .map(|(a, b)| a + b)
            .collect()
    }

    /// Rampa boyunca süzgeçten çıkan basta süreksizlik (tık) yok: üçüncü fark girişinkinin 1,5
    /// katını (kazanç en çok +3 dB) geçmez. **Aynı sinyal ve düzenekle** rampasız (anlık) kazanç
    /// sıçraması bu eşiği çok aşar (dişi: bkz. `tik_denetimi_ani_sicramayi_yakalar`).
    #[test]
    fn rampada_tik_yok() {
        let len = 4 * RATE as usize;
        let schedule = Schedule::new(RATE, len).unwrap();
        let x = bass_only(len);
        let before = third_difference(&x);
        for role in [Role::Outgoing, Role::Incoming] {
            let mut y = x.clone();
            let mut shelves = Shelves::new(RATE, 1);
            shelves.process(&mut y, 0, |i| schedule.gain_db(role, i));
            let after = third_difference(&y);
            assert!(after < before * 1.5, "{role:?}: {after} > 1,5 · {before}");
        }
    }

    /// Tık denetiminin dişi: aynı sinyal ve düzenek, ama kazanç takasta bir karede sıçrıyor
    /// (rampa yok). Üçüncü fark girişinkinin yüzlerce katına çıkar.
    #[test]
    fn tik_denetimi_ani_sicramayi_yakalar() {
        let len = 4 * RATE as usize;
        let schedule = Schedule::new(RATE, len).unwrap();
        let x = bass_only(len);
        let before = third_difference(&x);
        for role in [Role::Outgoing, Role::Incoming] {
            let mut y = x.clone();
            let mut shelves = Shelves::new(RATE, 1);
            let swap = schedule.swap_frame();
            // Aynı iki uç kazanç (takas öncesi / sonrası), arada rampa yok.
            let (low, high) = (schedule.gain_db(role, 0), schedule.gain_db(role, len - 1));
            shelves.process(&mut y, 0, |i| if i < swap { low } else { high });
            let after = third_difference(&y);
            eprintln!("{role:?}: anlık sıçrama {after:.3e}, giriş {before:.3e}");
            assert!(after > 20.0 * before, "{role:?}: {after} vs {before}");
        }
    }

    /// Gelen kaynak pencerenin sonunda girişe iner: ham akışa geçerken tık yok. Takastan sonra
    /// raf payın kısılmasını geri alır (`+20·log10(1/sin)`, 3 dB → 0 dB); son karede pay ≈ 1
    /// olduğundan fark −170 dBFS civarındadır ve düzgün (ikinci dereceden) sıfıra gider.
    #[test]
    fn gelen_kaynak_pencere_sonunda_girise_iner() {
        let len = 12 * RATE as usize;
        let schedule = Schedule::new(RATE, len).unwrap();
        let x: Vec<Sample> = sine(55.0, len, 0.4)
            .iter()
            .zip(sine(900.0, len, 0.3))
            .map(|(a, b)| a + b)
            .collect();
        let mut y = x.clone();
        let mut shelves = Shelves::new(RATE, 1);
        shelves.process(&mut y, 0, |i| schedule.gain_db(Role::Incoming, i));
        let error = |from: usize, to: usize| {
            x[from..to]
                .iter()
                .zip(&y[from..to])
                .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()))
        };
        // Son karelerde hata 1e-7 nin (−140 dBFS) altında; sondan 1 sn önce 1e-3 mertebesinde (iner).
        assert!(error(len - 5, len) < 1e-7, "{}", error(len - 5, len));
        assert!(error(len - RATE as usize, len - RATE as usize + 100) > 1e-5);
        // Hata son saniyelerde tekdüze azalır (10 sn aralıklarla en büyük hata).
        let steps: Vec<f64> = (0..4)
            .map(|k| error(len - (4 - k) * RATE as usize, len - (3 - k) * RATE as usize))
            .collect();
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
        // Takastan önce bas gerçekten kısık (900 Hz geçer, 55 Hz −30 dB).
        let early = &y[RATE as usize..2 * RATE as usize];
        let peak = early.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        assert!(peak < 0.31 + 0.4 * 0.04, "{peak}");
    }

    /// Takastan sonra gelen kaynak, payın kısılmasını bastan geri alır; hata hiç tık değildir
    /// (kazanç düzgün 3 dB'den 0'a iner).
    #[test]
    fn takastan_sonra_gelenin_basi_kisilan_payi_geri_alir() {
        let len = 12 * RATE as usize;
        let schedule = Schedule::new(RATE, len).unwrap();
        let x = sine(55.0, len, 0.4);
        let mut y = x.clone();
        let mut shelves = Shelves::new(RATE, 1);
        shelves.process(&mut y, 0, |i| schedule.gain_db(Role::Incoming, i));
        // Takastan hemen sonra (rampa söndükten sonra) bas ≈ +3 dB.
        let at = schedule.swap_frame() + RATE as usize / 5;
        let peak = y[at..at + 4_000].iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let expected = 0.4 * 10f64.powf(schedule.gain_db(Role::Incoming, at + 2_000) / 20.0);
        assert!((peak / expected - 1.0).abs() < 0.05, "{peak} vs {expected}");
    }

    /// Bas + kalan toplamı: iki kaynak kendi payıyla topladığında (kısma 0 dB, giden) bas bir
    /// kaynaktan gelir; takastan sonra basta yalnızca gelen var.
    #[test]
    fn takastan_sonra_giden_basi_gelen_basina_gore_kisiktir() {
        let len = 12 * RATE as usize;
        let mut swap = BassSwap::new(RATE, 1, len).unwrap();
        let bass = sine(55.0, len, 0.5);
        let (mut out, mut inc) = (bass.clone(), bass.clone());
        swap.process_outgoing(&mut out, 0);
        swap.process_incoming(&mut inc, 0);
        let peak = |v: &[Sample]| v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let half = len / 2;
        let before = (RATE as usize)..(RATE as usize * 3);
        let after = (half + RATE as usize)..(half + RATE as usize * 3);
        // Takastan önce giden tam, gelen −30 dB; sonra tersi.
        assert!(peak(&out[before.clone()]) > 0.49);
        assert!(peak(&inc[before]) < 0.5 * 0.04);
        assert!(peak(&out[after.clone()]) < 0.5 * 0.04);
        assert!(peak(&inc[after]) > 0.49);
    }

    #[test]
    fn bloklara_bolunmus_islem_tek_parcayla_ayni() {
        let len = 6 * RATE as usize;
        let x: Vec<Sample> = (0..len * 2)
            .map(|n| 0.3 * ((n as f64) * 0.0123).sin() + 0.1 * ((n as f64) * 0.9).cos())
            .collect();
        let mut whole = x.clone();
        let mut a = BassSwap::new(RATE, 2, len).unwrap();
        a.process_outgoing(&mut whole, 0);
        let mut parts = x.clone();
        let mut b = BassSwap::new(RATE, 2, len).unwrap();
        let mut done = 0;
        for size in [1_000usize, 777, 4_096, 123, 50_000] {
            let frames = size.min(len - done);
            b.process_outgoing(&mut parts[done * 2..(done + frames) * 2], done);
            done += frames;
        }
        b.process_outgoing(&mut parts[done * 2..], done);
        assert_eq!(whole, parts);
    }
}
