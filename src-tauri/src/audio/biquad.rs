//! İkinci dereceden süzgeç (biquad): tasarım, frekans yanıtı ve devrik doğrudan biçim II ile
//! işleme. Kulaklık düzeltmesi ve parametrik ekolayzer ([`super::peq`]), bas motoru
//! ([`super::bass`]) kullanır. Hesaplar 64-bittir; tasarım dahil bellek ayırmaz (ses iş
//! parçacığında da çalışır).
//!
//! İki tasarım yöntemi vardır ([`Method`]):
//!
//! - **RBJ** ("Audio EQ Cookbook"): analog prototipin çift doğrusal dönüşümü. Equalizer APO
//!   ve AutoEq bunu kullanır; kulaklık profilleri onlarla bire bir aynı çalsın diye onların
//!   varsayılanıdır (0,49·fs altında; üstünde iki yöntem de [`Biquad::design`]'da analog eğriye
//!   uydurulur, bu yüzden RBJ'de eğri 0,49·fs'i geçerken sıçrar: sıkışmış eğriden analog eğriye). Çift doğrusal dönüşüm frekans eksenini Nyquist'e doğru sıkıştırır
//!   ("cramping"): 44,1 kHz'te 8 kHz'in üstündeki süzgeçler analog tasarımından birkaç dB,
//!   alçak geçirenler Nyquist yakınında onlarca dB sapar.
//! - **Eşlenmiş** ([`Biquad::matched`]): kutuplar analog kutupların tam karşılığıdır
//!   (z = e^{sT}: rezonansın yeri ve sönümü bozulmaz). Pay, genliğin karesinin doğrusal bir
//!   yazılışıyla bulunur (Vicanek, "Matched Second Order Digital Filters", 2016):
//!
//!   ```text
//!   |B(e^{jω})|² = B0·φ0 + B1·φ1 + B2·φ2,   φ0 = cos²(ω/2), φ1 = sin²(ω/2), φ2 = 4·φ0·φ1
//!   B0 = (b0 + b1 + b2)²,  B1 = (b0 − b1 + b2)²,  B2 = −4·b0·b2
//!   ```
//!
//!   Payda için A0, A1, A2 aynı biçimdedir. Analog genliğin karesi T(ω) verilince
//!   B·φ = T·(A·φ) denklemi B'lerde doğrusaldır: B0 DC'den, B1 Nyquist'ten, B2 ya merkez
//!   frekanstan ya da duyulur bant boyunca en küçük kareler yöntemiyle (göreli hata) çıkar.
//!   B'lerden katsayılara dönüş kapalı biçimdedir: W = (√B0 + √B1)/2, b1 = (√B0 − √B1)/2,
//!   b0 = (W + √(W² + B2))/2, b2 = −B2/(4·b0). W² + B2 = (b0 − b2)² olduğundan W² + B2 < 0 olan
//!   bir hedef ikinci dereceden gerçek bir payla yazılamaz; o aday atılır. Pay sıfırları birim
//!   çemberin dışına düşerse içeri yansıtılır (genlik aynı kalır, süzgeç en küçük fazlı olur).
//!
//!   Nyquist'e yakın süzgeçlerde üç nokta birden tutturulamayabilir; bu yüzden birkaç aday
//!   kurulur (Nyquist hedefi 1, ½, ¼ katı; B2 merkezden ya da en küçük karelerle) ve her biri
//!   seyrek bir ızgarada (20 Hz – 20 kHz arası 48 logaritmik nokta, merkez çevresinde bant
//!   genişliğine göre 17, raflarda merkezin iki oktav çevresinde 9 nokta) analog eğriye göre
//!   ölçülür; en yakını kazanır. Sapma, analog eğrinin −12 dB üstünde tam, −30 dB'ye doğru ¼
//!   ağırlıkla sayılır ([`error_weight`]). Seyrek ızgara yüksek Q'lu rafın tümseğini noktaları
//!   arasında kaçırabilir (Denetim 3, DSP-07): son söz bu yüzden sık (1 024 noktalı,
//!   logaritmik) bir doğrulamadadır, yalnızca kazanan ile RBJ arasında ve ikisi tek taramada;
//!   kazanan orada RBJ'den kötüyse (ya da kararsızsa) RBJ seçilir. Bütün adayları sık
//!   ızgarada puanlamak tasarımın işini ~3,3 kat artırırdı (20 süzgeçlik takımda 1,66 yerine
//!   5,43 sık doğrulama kadar nokta hesabı); tasarım ses iş parçacığında da çalıştığı için
//!   yapılmaz. Test `eslenmis_takimin_tasarimi_butce_icinde` bunu duvar saatiyle değil, yalnızca
//!   testte derlenen bir sayaçla hesaplanan noktaları sayarak denetler. Sonuç ölçülmüştür,
//!   kategorik değil: seçimden bağımsız 4 000 noktalı ölçerde RBJ'den Q ≤ 8'de en çok 0,05 dB
//!   (ölçülen < 0,001), Q 30'a ve 192 kHz'e kadar bütün aralıkta en çok 0,1 dB (ölçülen 0,091,
//!   `LS 15,9 kHz −18 Q12 @ 96 kHz`) kötüdür; iki ölçerin noktaları arasındaki fark kadar (test
//!   `eslenmis_bagimsiz_olcerde_rbj_den_en_cok_az_kotu`).

use std::f64::consts::PI;

use rustfft::num_complex::Complex;

use super::Sample;

/// Katsayılar (a0 = 1'e bölünmüş).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

/// Bir kanalın süzgeç belleği.
pub type State = [f64; 2];

/// Nyquist'e bu orandan yakın süzgeçler tasarlanmaz (katsayılar bozulur).
const MAX_FREQ_RATIO: f64 = 0.49;

/// Süzgeç türü (analog prototipin biçimi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Tepe/çukur.
    Peaking,
    /// Alçak raf: `freq_hz` (orta kazanç noktası) altını yükseltir/kısar.
    LowShelf,
    /// Yüksek raf: `freq_hz` (orta kazanç noktası) üstünü yükseltir/kısar.
    HighShelf,
    /// Alçak geçiren (12 dB/oktav; Q = 1/√2 Butterworth).
    LowPass,
    /// Yüksek geçiren (12 dB/oktav).
    HighPass,
    /// Bant geçiren (tepe kazancı 0 dB).
    BandPass,
    /// Çentik.
    Notch,
    /// Tüm geçiren: genliğe dokunmaz, fazı döndürür.
    AllPass,
}

impl Kind {
    /// Kazanç parametresi kullanılır mı?
    pub fn has_gain(self) -> bool {
        matches!(self, Self::Peaking | Self::LowShelf | Self::HighShelf)
    }
}

/// Tasarım yöntemi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// Çift doğrusal dönüşüm (Equalizer APO ve AutoEq ile aynı; 0,49·fs ve üstündeki süzgeçler
    /// hariç, bkz. [`Biquad::design`]).
    #[default]
    Rbj,
    /// Analog eğriye eşlenmiş (bkz. modül belgesi).
    Matched,
}

/// Bir süzgecin tanımı: türü, frekansı (Hz), kazancı (dB; yalnızca tepe ve raflarda) ve Q.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub kind: Kind,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

impl Spec {
    /// Analog prototipin `hz`'teki karmaşık yanıtı (RBJ'nin analog prototipleri: Equalizer APO
    /// ve AutoEq'in parametreleri bu eğrileri tarif eder).
    pub fn analog(&self, hz: f64) -> Complex<f64> {
        #[cfg(test)]
        work::count_analog();
        let s = Complex::new(0.0, hz / self.freq_hz);
        let a = 10f64.powf(self.gain_db / 40.0);
        let q = self.q;
        let one = Complex::new(1.0, 0.0);
        let (num, den) = match self.kind {
            Kind::Peaking => (s * s + s * (a / q) + 1.0, s * s + s / (a * q) + 1.0),
            Kind::LowShelf => {
                let k = a.sqrt() / q;
                ((s * s + s * k + a) * a, s * s * a + s * k + 1.0)
            }
            Kind::HighShelf => {
                let k = a.sqrt() / q;
                ((s * s * a + s * k + 1.0) * a, s * s + s * k + a)
            }
            Kind::LowPass => (one, s * s + s / q + 1.0),
            Kind::HighPass => (s * s, s * s + s / q + 1.0),
            Kind::BandPass => (s / q, s * s + s / q + 1.0),
            Kind::Notch => (s * s + 1.0, s * s + s / q + 1.0),
            Kind::AllPass => (s * s - s / q + 1.0, s * s + s / q + 1.0),
        };
        num / den
    }

    /// Analog prototipin `hz`'teki kazancı (dB).
    pub fn analog_db(&self, hz: f64) -> f64 {
        10.0 * self.analog(hz).norm_sqr().max(1e-300).log10()
    }

    /// Sese dokunmuyor mu? (Kazançlı türlerde kazanç ~0.)
    fn is_flat(&self) -> bool {
        self.kind.has_gain() && self.gain_db.abs() < 1e-6
    }

    /// Analog paydanın doğal frekansı (`freq_hz` katı) ve sönüm oranı ζ.
    fn pole(&self) -> (f64, f64) {
        let a = 10f64.powf(self.gain_db / 40.0);
        let zeta = 1.0 / (2.0 * self.q);
        match self.kind {
            // s² + s/(A·Q) + 1
            Kind::Peaking => (1.0, 1.0 / (2.0 * a * self.q)),
            // A·s² + (√A/Q)·s + 1  →  doğal frekans 1/√A
            Kind::LowShelf => (1.0 / a.sqrt(), zeta),
            // s² + (√A/Q)·s + A  →  doğal frekans √A
            Kind::HighShelf => (a.sqrt(), zeta),
            _ => (1.0, zeta),
        }
    }
}

impl Biquad {
    /// Sese dokunmayan süzgeç.
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn normalized(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
        }
    }

    /// Kazançlı süzgeçler için ortak hazırlık; etkisizse `None`.
    fn shape(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Option<(f64, f64, f64, f64)> {
        if freq_hz >= sample_rate * MAX_FREQ_RATIO || gain_db.abs() < 1e-6 {
            return None;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        Some((a, cos, sin / (2.0 * q), sin))
    }

    /// Tepe/çukur.
    pub fn peaking(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Self {
        let Some((a, cos, alpha, _)) = Self::shape(freq_hz, gain_db, q, sample_rate) else {
            return Self::IDENTITY;
        };
        Self::normalized(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// Alçak raf: `freq_hz`'in altını `gain_db` kadar yükseltir/kısar.
    pub fn low_shelf(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Self {
        let Some((a, cos, alpha, _)) = Self::shape(freq_hz, gain_db, q, sample_rate) else {
            return Self::IDENTITY;
        };
        let k = 2.0 * a.sqrt() * alpha;
        Self::normalized(
            [
                a * ((a + 1.0) - (a - 1.0) * cos + k),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - k),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + k,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - k,
            ],
        )
    }

    /// Yüksek raf: `freq_hz`'in üstünü `gain_db` kadar yükseltir/kısar.
    pub fn high_shelf(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Self {
        let Some((a, cos, alpha, _)) = Self::shape(freq_hz, gain_db, q, sample_rate) else {
            return Self::IDENTITY;
        };
        let k = 2.0 * a.sqrt() * alpha;
        Self::normalized(
            [
                a * ((a + 1.0) + (a - 1.0) * cos + k),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - k),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + k,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - k,
            ],
        )
    }

    /// Alçak geçiren (Q = 1/√2: Butterworth). Nyquist'e çok yakınsa etkisiz.
    pub fn lowpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        if freq_hz >= sample_rate * MAX_FREQ_RATIO {
            return Self::IDENTITY;
        }
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        Self::normalized(
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Yüksek geçiren (Q = 1/√2: Butterworth). Frekans Nyquist'e yakınsa oraya çekilir.
    pub fn highpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let freq_hz = freq_hz.min(sample_rate * MAX_FREQ_RATIO);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        Self::normalized(
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Bant geçiren (tepe kazancı 0 dB). Frekans Nyquist'e yakınsa oraya çekilir.
    pub fn bandpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let freq_hz = freq_hz.min(sample_rate * MAX_FREQ_RATIO);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        Self::normalized([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// Çentik. Nyquist'e çok yakınsa etkisiz.
    pub fn notch(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        if freq_hz >= sample_rate * MAX_FREQ_RATIO {
            return Self::IDENTITY;
        }
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        Self::normalized(
            [1.0, -2.0 * cos, 1.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Tüm geçiren. Nyquist'e çok yakınsa etkisiz.
    pub fn allpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        if freq_hz >= sample_rate * MAX_FREQ_RATIO {
            return Self::IDENTITY;
        }
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        Self::normalized(
            [1.0 - alpha, -2.0 * cos, 1.0 + alpha],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Tanımlanan süzgeci verilen yöntemle tasarlar. Nyquist'e yakın ya da üstündeki
    /// süzgeçler iki yöntemde de duyulur banttaki analog eğrilerine uydurulur
    /// ([`Self::beyond_nyquist`]).
    pub fn design(spec: &Spec, sample_rate: f64, method: Method) -> Self {
        if !spec.is_flat() && spec.freq_hz >= sample_rate * MAX_FREQ_RATIO {
            return Self::beyond_nyquist(spec, sample_rate);
        }
        match method {
            Method::Rbj => Self::rbj(spec, sample_rate),
            Method::Matched => Self::matched(spec, sample_rate),
        }
    }

    /// RBJ tasarımı (Equalizer APO'nun formülleri).
    pub fn rbj(spec: &Spec, sample_rate: f64) -> Self {
        let Spec {
            kind,
            freq_hz,
            gain_db,
            q,
        } = *spec;
        match kind {
            Kind::Peaking => Self::peaking(freq_hz, gain_db, q, sample_rate),
            Kind::LowShelf => Self::low_shelf(freq_hz, gain_db, q, sample_rate),
            Kind::HighShelf => Self::high_shelf(freq_hz, gain_db, q, sample_rate),
            Kind::LowPass => Self::lowpass(freq_hz, q, sample_rate),
            Kind::HighPass => Self::highpass(freq_hz, q, sample_rate),
            Kind::BandPass => Self::bandpass(freq_hz, q, sample_rate),
            Kind::Notch => Self::notch(freq_hz, q, sample_rate),
            Kind::AllPass => Self::allpass(freq_hz, q, sample_rate),
        }
    }

    /// Analog eğriye eşlenmiş tasarım (modül belgesi). Nyquist'e çok yakın ya da etkisiz
    /// süzgeçlerde RBJ ile aynıdır; Nyquist'e yakın süzgeçleri programda [`Biquad::design`]
    /// buraya getirmez, analog eğriye uydurur.
    pub fn matched(spec: &Spec, sample_rate: f64) -> Self {
        let rbj = Self::rbj(spec, sample_rate);
        if spec.is_flat() || spec.freq_hz >= sample_rate * MAX_FREQ_RATIO {
            return rbj;
        }
        let Some(grid) = Grid::new(spec, sample_rate) else {
            return rbj;
        };
        let (w_n, zeta) = spec.pole();
        let (a1, a2) = matched_poles(2.0 * PI * spec.freq_hz * w_n / sample_rate, zeta);
        let den = Power::of(1.0, a1, a2);
        let target = |w: f64| spec.analog(w * sample_rate / (2.0 * PI)).norm_sqr();
        let w0 = 2.0 * PI * spec.freq_hz / sample_rate;

        let mut best: Option<(f64, Self)> = None;
        let mut consider = |candidate: Self| {
            // Adaylar seyrek ızgarada puanlanır: tasarım ses iş parçacığında da çalışır
            // (`PeqControl::design`), aday başına sık tarama ~45 kat pahalıdır.
            let error = grid.error(&candidate);
            if error.is_finite() && best.is_none_or(|(e, _)| error < e) {
                best = Some((error, candidate));
            }
        };
        let with_poles = |b: [f64; 3]| Self {
            b0: b[0],
            b1: b[1],
            b2: b[2],
            a1,
            a2,
        };
        match spec.kind {
            Kind::AllPass => {
                // Kutupların tersleri sıfır: genlik her yerde tam 1.
                consider(with_poles([a2, a1, 1.0]));
            }
            Kind::Notch => {
                // Sıfırlar tam çentik frekansında (birim çember üzerinde); ölçek DC'ye ya da
                // Nyquist'e göre.
                let cos = w0.cos();
                let dc = (1.0 + a1 + a2) / (2.0 - 2.0 * cos);
                let nyquist = (1.0 - a1 + a2) / (2.0 + 2.0 * cos);
                for k in [dc, nyquist] {
                    consider(with_poles([k, -2.0 * cos * k, k]));
                }
            }
            Kind::HighPass => {
                // Pay k·(1 − z⁻¹)²: |B|² = 16·k²·φ1². k merkezde ya da en küçük karelerle.
                let (_, p1, _) = phi(w0);
                if p1 > 0.0 {
                    let k = (target(w0) * den.at(w0) / (16.0 * p1 * p1)).sqrt();
                    consider(with_poles([k, -2.0 * k, k]));
                }
                let (mut su, mut suu) = (0.0, 0.0);
                for i in grid.used() {
                    let u =
                        16.0 * grid.p1[i] * grid.p1[i] / (grid.target[i] * den.at_phi(&grid, i));
                    su += u;
                    suu += u * u;
                }
                if suu > 0.0 {
                    let k = (su / suu).sqrt();
                    consider(with_poles([k, -2.0 * k, k]));
                }
            }
            _ => {
                let b0_power = if spec.kind == Kind::BandPass {
                    0.0
                } else {
                    target(0.0) * den.b0
                };
                let nyquist_power = target(PI) * den.b1;
                let (p0, p1, p2) = phi(w0);
                // Bant geçirende Nyquist'te sıfır da aday (κ = 0): alçak frekanslı bant
                // geçirenin eteği Nyquist'e kadar düşmeyi sürdürür.
                const KAPPAS: [f64; 4] = [1.0, 0.5, 0.25, 0.0];
                let kappas = if spec.kind == Kind::BandPass {
                    &KAPPAS[..]
                } else {
                    &KAPPAS[..KAPPAS.len() - 1]
                };
                for &kappa in kappas {
                    let b1_power = nyquist_power * kappa;
                    // B2 en küçük karelerle (göreli hata): Σ w·(B·φ − T·D)², w = 1/(T·D)².
                    let (mut num, mut den2) = (0.0, 0.0);
                    for i in grid.used() {
                        let td = grid.target[i] * den.at_phi(&grid, i);
                        let r = td - b0_power * grid.p0[i] - b1_power * grid.p1[i];
                        let w = 1.0 / (td * td);
                        num += w * grid.p2[i] * r;
                        den2 += w * grid.p2[i] * grid.p2[i];
                    }
                    let mut options = [None, None];
                    if den2 > 0.0 {
                        options[0] = Some(num / den2);
                    }
                    if p2 > 0.0 {
                        options[1] =
                            Some((target(w0) * den.at(w0) - b0_power * p0 - b1_power * p1) / p2);
                    }
                    for b2_power in options.into_iter().flatten() {
                        if let Some(b) = factor(b0_power, b1_power, b2_power) {
                            consider(with_poles(b));
                        }
                    }
                }
            }
        }
        // Son söz sık ızgarada, yalnızca kazananla RBJ arasında (Denetim 3, DSP-07): seyrek
        // ızgara yüksek Q'lu rafın tümseğini kaçırıp RBJ'den kötü adayı seçebiliyordu.
        let Some((_, candidate)) = best else {
            return rbj;
        };
        let [candidate_error, rbj_error] =
            verification_errors(spec, [&candidate, &rbj], sample_rate);
        if candidate_error <= rbj_error + 1e-9 {
            candidate
        } else {
            rbj
        }
    }

    /// Frekansı Nyquist'e yakın ya da üstünde (f ≥ 0,49·fs) süzgeç: tasarım formülleri orada
    /// bozulur, ama analog eğrinin duyulur bantta kalan kısmı (alçak rafın bütün kazancı, yüksek
    /// rafın ve tepenin eteği) duyulur. Silinmez, sınıra çekilip başka bir eğriye de dönmez
    /// (Denetim 3, DSP-03): birkaç kutup seçeneği (kutupsuz, analog kutbun sınıra çekilmişi,
    /// sınırda) için pay, ızgarada analog eğriye en küçük kareler yöntemiyle (göreli hata)
    /// uydurulur; DC ve Nyquist değerleri serbest ya da analog eğriye sabit. Adaylardan analog
    /// eğriye en yakını seçilir. Yanıtı 0,499·fs'e kadar bir yerde analog eğrinin tepesini (ve
    /// 0 dB'yi) [`CEILING_MARGIN_DB`]'den fazla aşan aday seçilmez: duyulur bandın üstündeki sahte
    /// bir tepe taşma korumasına ve kulaklığın ön kazancına yükseltme diye girer, sesi boşuna
    /// kısardı ([`Ceiling`]). Eski davranış (etkisiz ya da sınıra
    /// çekilmiş RBJ) ve etkisiz süzgeç de adaydır: ızgarada sonuç hiçbir ayarda onlardan uzak
    /// olamaz. Bellek ayırmaz; ~0,1–0,2 ms (yalnızca ayar değişince).
    fn beyond_nyquist(spec: &Spec, sample_rate: f64) -> Self {
        let rbj = Self::rbj(spec, sample_rate);
        let Some(mut grid) = Grid::new(spec, sample_rate) else {
            return rbj;
        };
        grid.add_top(spec, sample_rate);
        let ceiling = Ceiling::new(spec, sample_rate, &grid);
        let target = |w: f64| spec.analog(w * sample_rate / (2.0 * PI)).norm_sqr();
        // Etkisiz süzgeç tavanı hiç aşmaz: her zaman geçerli bir aday.
        let mut best = (grid.error(&Self::IDENTITY), Self::IDENTITY);
        let mut consider = |candidate: Self| {
            if ceiling.excess(&grid, &candidate) > 0.0 {
                return;
            }
            let error = grid.error(&candidate);
            if error.is_finite() && error < best.0 {
                best = (error, candidate);
            }
        };
        consider(rbj);
        let (w_n, zeta) = spec.pole();
        let top = 2.0 * PI * MAX_FREQ_RATIO;
        let pole = (2.0 * PI * spec.freq_hz * w_n / sample_rate).min(top);
        let mut poles = [(0.0, 0.0); 13];
        for (i, at) in [pole, top, 0.9 * top, 0.8 * top].into_iter().enumerate() {
            for (j, damping) in [1.0, 0.7, 1.4].into_iter().enumerate() {
                poles[1 + 3 * i + j] = matched_poles(at, zeta * damping);
            }
        }
        for (a1, a2) in poles {
            let den = Power::of(1.0, a1, a2);
            let dc = target(0.0) * den.b0;
            let nyquist = target(PI) * den.b1;
            let fixed = [
                [None, None, None],
                [Some(dc), None, None],
                [Some(dc), Some(nyquist), None],
                [Some(dc), Some(0.5 * nyquist), None],
                [Some(dc), Some(0.25 * nyquist), None],
            ];
            for fixed in fixed {
                let Some([b0, b1, b2]) = grid.fit(&den, fixed) else {
                    continue;
                };
                if let Some(b) = factor(b0, b1, b2) {
                    consider(Self {
                        b0: b[0],
                        b1: b[1],
                        b2: b[2],
                        a1,
                        a2,
                    });
                }
            }
        }
        best.1
    }

    /// `w` açısal frekansındaki (radyan/örnek) karmaşık yanıt.
    pub fn response(&self, w: f64) -> Complex<f64> {
        #[cfg(test)]
        work::count_response();
        let z1 = Complex::from_polar(1.0, -w);
        let z2 = z1 * z1;
        let num = z1 * self.b1 + z2 * self.b2 + self.b0;
        let den = z1 * self.a1 + z2 * self.a2 + 1.0;
        num / den
    }

    /// `w` açısal frekansındaki (radyan/örnek) kazanç (dB).
    ///
    /// φ-tabanında hesaplanır: |B|² = B0·φ0 + B1·φ1 + B2·φ2. Kosinüslü yazılış
    /// (b0² + b1² + b2² + 2(b0b1 + b1b2)cos ω + 2b0b2 cos 2ω) alçak frekanstaki sıfırlarda
    /// (çentik, yüksek geçiren) büyük sayıların farkını alır ve birkaç dB yanılır; bu yazılışta
    /// terimler küçük frekansta da doğru kalır.
    pub fn response_db(&self, w: f64) -> f64 {
        let (p0, p1, p2) = phi(w);
        self.response_db_phi(p0, p1, p2)
    }

    fn response_db_phi(&self, p0: f64, p1: f64, p2: f64) -> f64 {
        10.0 * self.power_gain((p0, p1, p2)).log10()
    }

    /// Güç kazancı |H|² (doğrusal), φ-tabanında (`phi(w)`). Çok sayıda süzgecin toplam yanıtı
    /// taranırken φ frekans başına bir kez hesaplanır, logaritma en sonda alınır. Bellek ayırmaz.
    pub fn power_gain(&self, (p0, p1, p2): (f64, f64, f64)) -> f64 {
        #[cfg(test)]
        work::count_response();
        let num = Power::of(self.b0, self.b1, self.b2);
        let den = Power::of(1.0, self.a1, self.a2);
        let n = num.b0 * p0 + num.b1 * p1 + num.b2 * p2;
        let d = den.b0 * p0 + den.b1 * p1 + den.b2 * p2;
        n.max(1e-300) / d.max(1e-300)
    }

    /// Kararlı mı? (Kutuplar birim çemberin içinde: |a2| < 1 ve |a1| < 1 + a2.)
    pub fn is_stable(&self) -> bool {
        self.a2.abs() < 1.0 && self.a1.abs() < 1.0 + self.a2
    }

    /// Pay sıfırlarının en büyük yarıçapı (en küçük fazlıda ≤ 1).
    pub fn max_zero_radius(&self) -> f64 {
        let Self { b0, b1, b2, .. } = *self;
        if b0 == 0.0 {
            return f64::INFINITY;
        }
        let disc = b1 * b1 - 4.0 * b0 * b2;
        if disc < 0.0 {
            (b2 / b0).abs().sqrt()
        } else {
            let root = disc.sqrt();
            ((-b1 + root) / (2.0 * b0))
                .abs()
                .max(((-b1 - root) / (2.0 * b0)).abs())
        }
    }

    /// Bir örneği işler (devrik doğrudan biçim II).
    #[inline]
    pub fn process(&self, state: &mut State, x: Sample) -> Sample {
        let y = self.b0 * x + state[0];
        state[0] = self.b1 * x - self.a1 * y + state[1];
        state[1] = self.b2 * x - self.a2 * y;
        y
    }
}

/// φ0 = cos²(ω/2), φ1 = sin²(ω/2), φ2 = 4·φ0·φ1 (`w` radyan/örnek).
pub fn phi(w: f64) -> (f64, f64, f64) {
    let (sin, cos) = (w / 2.0).sin_cos();
    let (p0, p1) = (cos * cos, sin * sin);
    (p0, p1, 4.0 * p0 * p1)
}

/// Analog kutupların z = e^{sT} karşılığı: `w_n` doğal frekans (radyan/örnek), `zeta` sönüm.
fn matched_poles(w_n: f64, zeta: f64) -> (f64, f64) {
    if zeta < 1.0 {
        let r = (-zeta * w_n).exp();
        (-2.0 * r * (w_n * (1.0 - zeta * zeta).sqrt()).cos(), r * r)
    } else {
        // İki gerçek kutup; üsler negatif (taşma yok).
        let d = (zeta * zeta - 1.0).sqrt();
        let z1 = (w_n * (-zeta + d)).exp();
        let z2 = (w_n * (-zeta - d)).exp();
        (-(z1 + z2), z1 * z2)
    }
}

/// Bir ikinci dereceden polinomun genliğinin karesi φ-tabanında: B0, B1, B2.
#[derive(Debug, Clone, Copy)]
struct Power {
    b0: f64,
    b1: f64,
    b2: f64,
}

impl Power {
    fn of(c0: f64, c1: f64, c2: f64) -> Self {
        Self {
            b0: (c0 + c1 + c2).powi(2),
            b1: (c0 - c1 + c2).powi(2),
            b2: -4.0 * c0 * c2,
        }
    }

    fn at(&self, w: f64) -> f64 {
        let (p0, p1, p2) = phi(w);
        self.b0 * p0 + self.b1 * p1 + self.b2 * p2
    }

    fn at_phi(&self, grid: &Grid, i: usize) -> f64 {
        self.b0 * grid.p0[i] + self.b1 * grid.p1[i] + self.b2 * grid.p2[i]
    }
}

/// B0, B1, B2'den en küçük fazlı pay katsayıları; ikinci dereceden gerçek bir payla
/// yazılamıyorsa `None`.
fn factor(b0_power: f64, b1_power: f64, b2_power: f64) -> Option<[f64; 3]> {
    if b0_power < 0.0 || b1_power < 0.0 || !b2_power.is_finite() {
        return None;
    }
    let (r0, r1) = (b0_power.sqrt(), b1_power.sqrt());
    let w = 0.5 * (r0 + r1);
    let mut disc = w * w + b2_power;
    if disc < -1e-12 * (w * w).max(1e-300) {
        return None;
    }
    disc = disc.max(0.0);
    let b0 = 0.5 * (w + disc.sqrt());
    if b0 <= 0.0 || !b0.is_finite() {
        return None;
    }
    Some(min_phase([b0, 0.5 * (r0 - r1), -b2_power / (4.0 * b0)]))
}

/// Birim çemberin dışındaki gerçek sıfırları içeri yansıtır (|1 − z·e^{−jω}| = |z|·|1 − e^{−jω}/z|:
/// genlik değişmez). Karmaşık eşlenik sıfırlar [`factor`]'de zaten içeridedir.
fn min_phase(b: [f64; 3]) -> [f64; 3] {
    let [b0, b1, b2] = b;
    let disc = b1 * b1 - 4.0 * b0 * b2;
    if disc < 0.0 || b0 == 0.0 || b2 == 0.0 {
        return b;
    }
    let root = disc.sqrt();
    let mut zeros = [(-b1 + root) / (2.0 * b0), (-b1 - root) / (2.0 * b0)];
    let mut gain = b0;
    for z in &mut zeros {
        if z.abs() > 1.0 {
            gain *= z.abs();
            *z = 1.0 / *z;
        }
    }
    [
        gain,
        -gain * (zeros[0] + zeros[1]),
        gain * zeros[0] * zeros[1],
    ]
}

/// Doğrulama noktası sayısı (20 Hz – 20 kHz, logaritmik).
const VERIFY_POINTS: usize = 1024;

/// Süzgeçlerin analog eğriden en büyük (ağırlıklı, [`error_weight`]) sapması (dB), sık
/// logaritmik ızgarada; analog eğri nokta başına bir kez hesaplanır. Kararsız süzgecin sapması
/// sonsuzdur (asla seçilmez). Bellek ayırmaz.
fn verification_errors<const N: usize>(
    spec: &Spec,
    filters: [&Biquad; N],
    sample_rate: f64,
) -> [f64; N] {
    let mut worst = filters.map(|f| if f.is_stable() { 0.0 } else { f64::INFINITY });
    let high = (sample_rate / 2.0 * 0.999).min(20_000.0);
    for i in 0..VERIFY_POINTS {
        let hz = 20.0 * (high / 20.0).powf(i as f64 / (VERIFY_POINTS - 1) as f64);
        let reference = spec.analog_db(hz);
        if reference <= FLOOR_DB {
            continue;
        }
        let (p0, p1, p2) = phi(2.0 * PI * hz / sample_rate);
        let weight = error_weight(reference);
        for (e, filter) in worst.iter_mut().zip(filters) {
            *e = e.max((filter.response_db_phi(p0, p1, p2) - reference).abs() * weight);
        }
    }
    worst
}

/// Adayların ölçüldüğü frekans ızgarası: 20 Hz – 20 kHz (ya da 0,49·fs) arası 48 logaritmik
/// nokta, merkezin çevresinde bant genişliğine göre sık 17 nokta (dar tepeler kaçmasın) ve
/// raflarda merkezin iki oktav çevresinde 9 nokta (raf tümsekleri kaçmasın).
struct Grid {
    len: usize,
    reference_db: [f64; GRID_MAX],
    weight: [f64; GRID_MAX],
    target: [f64; GRID_MAX],
    p0: [f64; GRID_MAX],
    p1: [f64; GRID_MAX],
    p2: [f64; GRID_MAX],
}

const GRID_LOG: usize = 48;
const GRID_NEAR: usize = 17;
const GRID_SHELF: usize = 9;
/// Nyquist'in ötesindeki süzgeçte bandın üst oktavına ([`Grid::add_top`]).
const GRID_TOP: usize = 48;
const GRID_MAX: usize = GRID_LOG + GRID_NEAR + GRID_SHELF + GRID_TOP;
/// Analog eğrinin bu düzeyin altındaki kısmı ölçülmez (söndürme bölgesinde dB farkı anlamsız).
const FLOOR_DB: f64 = -30.0;

/// Sapmanın ağırlığı: analog eğri −12 dB'nin üstündeyse 1, −30 dB'ye doğru ¼'e iner (derin
/// eteklerdeki sapma geçiş bandındakinden çok daha az duyulur).
pub fn error_weight(reference_db: f64) -> f64 {
    ((reference_db - FLOOR_DB) / 18.0).clamp(0.25, 1.0)
}

impl Grid {
    fn new(spec: &Spec, sample_rate: f64) -> Option<Self> {
        let low = 20.0;
        let high = (sample_rate * MAX_FREQ_RATIO).min(20_000.0);
        if high <= low * 1.01 {
            return None;
        }
        let mut grid = Self {
            len: 0,
            reference_db: [0.0; GRID_MAX],
            weight: [0.0; GRID_MAX],
            target: [0.0; GRID_MAX],
            p0: [0.0; GRID_MAX],
            p1: [0.0; GRID_MAX],
            p2: [0.0; GRID_MAX],
        };
        let ratio = high / low;
        for i in 0..GRID_LOG {
            grid.push(
                spec,
                sample_rate,
                low * ratio.powf(i as f64 / (GRID_LOG - 1) as f64),
            );
        }
        let mut near = |count: usize, step: f64| {
            for j in 0..count {
                let octaves = (j as f64 - (count / 2) as f64) * step;
                let hz = spec.freq_hz * 2f64.powf(octaves);
                if (low..=high).contains(&hz) {
                    grid.push(spec, sample_rate, hz);
                }
            }
        };
        near(GRID_NEAR, 0.25 / spec.q.max(1e-3));
        if matches!(spec.kind, Kind::LowShelf | Kind::HighShelf) {
            near(GRID_SHELF, 0.5);
        }
        Some(grid)
    }

    /// Merkezi bandın dışında (Nyquist'in ötesinde) kalan süzgecin duyulur banttaki eğrisi en çok
    /// üst oktavda değişir: orada sık noktalar (dar tepenin eteği noktalar arasında kaçmasın).
    /// Düşük hızlarda (fs < 40,8 kHz) 0,49·fs ile Nyquist arası da duyulur: üst oktav oraya uzar.
    fn add_top(&mut self, spec: &Spec, sample_rate: f64) {
        let high = (sample_rate * CEILING_TOP_RATIO).min(20_000.0);
        for i in 0..GRID_TOP {
            let octaves = (i as f64 + 1.0) / GRID_TOP as f64 - 1.0;
            self.push(spec, sample_rate, high * 2f64.powf(octaves));
        }
    }

    fn push(&mut self, spec: &Spec, sample_rate: f64, hz: f64) {
        let i = self.len;
        if i >= GRID_MAX {
            return;
        }
        let w = 2.0 * PI * hz / sample_rate;
        let t = spec.analog(hz).norm_sqr();
        let (p0, p1, p2) = phi(w);
        self.reference_db[i] = 10.0 * t.max(1e-300).log10();
        self.weight[i] = error_weight(self.reference_db[i]);
        self.target[i] = t;
        self.p0[i] = p0;
        self.p1[i] = p1;
        self.p2[i] = p2;
        self.len += 1;
    }

    /// Ölçüme giren noktalar (analog eğri söndürme bölgesinde değil).
    fn used(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.len).filter(|&i| self.reference_db[i] > FLOOR_DB)
    }

    /// Payın genlik karesi (B0, B1, B2), `den` paydasıyla analog eğriye en küçük kareler
    /// yöntemiyle (göreli hata: Σ (B·φ / (T·D) − 1)²); `fixed`'te verilenler sabit tutulur.
    /// Denklem çözülemezse `None`.
    fn fit(&self, den: &Power, fixed: [Option<f64>; 3]) -> Option<[f64; 3]> {
        let mut m = [[0.0; 3]; 3];
        let mut r = [0.0; 3];
        for i in self.used() {
            let td = self.target[i] * den.at_phi(self, i);
            if td <= 0.0 || !td.is_finite() {
                continue;
            }
            let u = [self.p0[i] / td, self.p1[i] / td, self.p2[i] / td];
            let rest = 1.0
                - fixed
                    .iter()
                    .zip(u)
                    .map(|(v, u)| v.map_or(0.0, |v| v * u))
                    .sum::<f64>();
            for (row, uj) in m.iter_mut().zip(u) {
                for (cell, uk) in row.iter_mut().zip(u) {
                    *cell += uj * uk;
                }
            }
            for (rj, uj) in r.iter_mut().zip(u) {
                *rj += uj * rest;
            }
        }
        // Serbest bilinmeyenlerin normal denklemleri (en çok 3×3): kısmi pivotlu Gauss.
        let mut free = [0usize; 3];
        let mut n = 0;
        for (j, v) in fixed.iter().enumerate() {
            if v.is_none() {
                free[n] = j;
                n += 1;
            }
        }
        let mut a = [[0.0; 4]; 3];
        for (row, &j) in a.iter_mut().zip(&free[..n]) {
            for (cell, &k) in row.iter_mut().zip(&free[..n]) {
                *cell = m[j][k];
            }
            row[3] = r[j];
        }
        let scale = (0..n).map(|i| a[i][i].abs()).fold(0.0, f64::max);
        for col in 0..n {
            let pivot = (col..n).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
            if a[pivot][col].abs() <= 1e-12 * scale {
                return None;
            }
            a.swap(col, pivot);
            for row in col + 1..n {
                let f = a[row][col] / a[col][col];
                let pivot_row = a[col];
                for (cell, p) in a[row].iter_mut().zip(pivot_row).skip(col) {
                    *cell -= f * p;
                }
            }
        }
        let mut solved = [0.0; 3];
        for row in (0..n).rev() {
            let known: f64 = (row + 1..n).map(|k| a[row][k] * solved[k]).sum();
            solved[row] = (a[row][3] - known) / a[row][row];
        }
        let mut out = [0.0; 3];
        for (j, (o, v)) in out.iter_mut().zip(fixed).enumerate() {
            *o = v.unwrap_or(0.0);
            if let Some(slot) = free[..n].iter().position(|&f| f == j) {
                *o = solved[slot];
            }
        }
        out.iter().all(|v| v.is_finite()).then_some(out)
    }

    /// Adayın analog eğriden en büyük (ağırlıklı) sapması (dB).
    fn error(&self, candidate: &Biquad) -> f64 {
        if !candidate.is_stable() {
            return f64::INFINITY;
        }
        self.used()
            .map(|i| {
                let error = candidate.response_db_phi(self.p0[i], self.p1[i], self.p2[i])
                    - self.reference_db[i];
                error.abs() * self.weight[i]
            })
            .fold(0.0, f64::max)
    }
}

/// Uydurulan süzgecin yanıtı denetim noktalarında analog eğrinin tepesini en fazla bu kadar
/// aşabilir (dB). Noktaların arasında (Q 30'luk dar tepede) biraz daha: toplam < 1 dB.
const CEILING_MARGIN_DB: f64 = 0.5;
/// Tavanın denetlendiği üst sınır (Nyquist'in hemen altı).
const CEILING_TOP_RATIO: f64 = 0.499;
const CEILING_POINTS: usize = 48;

/// Nyquist'in ötesindeki süzgecin yanıtına üstten sınır: 0 Hz'ten 0,499·fs'e kadar analog
/// eğrinin tepesi (en az 0 dB) + [`CEILING_MARGIN_DB`]. Izgaranın noktalarında ve duyulur bandın
/// üstünde (20 kHz – 0,499·fs; taşma korumasının tepe taraması burayı da görür) sık noktalarda
/// denetlenir. Analog eğrinin kendisi bu aralıkta sınırın altındadır.
struct Ceiling {
    limit_db: f64,
    len: usize,
    phi: [(f64, f64, f64); CEILING_POINTS],
}

impl Ceiling {
    fn new(spec: &Spec, sample_rate: f64, grid: &Grid) -> Self {
        let low = 20_000.0f64.min(sample_rate * CEILING_TOP_RATIO);
        let high = sample_rate * CEILING_TOP_RATIO;
        let mut ceiling = Self {
            limit_db: 0.0,
            len: 0,
            phi: [(0.0, 0.0, 0.0); CEILING_POINTS],
        };
        let mut peak_db = spec.analog_db(0.0).max(0.0);
        for &db in &grid.reference_db[..grid.len] {
            peak_db = peak_db.max(db);
        }
        if high > low {
            for (i, phi_i) in ceiling.phi.iter_mut().enumerate() {
                let hz = low * (high / low).powf(i as f64 / (CEILING_POINTS - 1) as f64);
                peak_db = peak_db.max(spec.analog_db(hz));
                *phi_i = phi(2.0 * PI * hz / sample_rate);
            }
            ceiling.len = CEILING_POINTS;
        }
        ceiling.limit_db = peak_db + CEILING_MARGIN_DB;
        ceiling
    }

    /// Adayın tavanı en çok ne kadar aştığı (dB, ≥ 0): bandın üstündeki noktalarda ve `grid`'in
    /// bütün noktalarında (duyulur bantta da sahte tepe olmasın).
    fn excess(&self, grid: &Grid, candidate: &Biquad) -> f64 {
        let band = (0..grid.len).map(|i| (grid.p0[i], grid.p1[i], grid.p2[i]));
        self.phi[..self.len]
            .iter()
            .copied()
            .chain(band)
            .map(|p| candidate.response_db_phi(p.0, p.1, p.2) - self.limit_db)
            .fold(0.0, f64::max)
    }
}

/// Tasarımın iş sayacı, yalnızca testte derlenir (programda yoktur, ses yoluna maliyeti sıfır):
/// analog eğrinin ([`Spec::analog`]) ve süzgeç yanıtının ([`Biquad::power_gain`],
/// [`Biquad::response`]) kaç noktada hesaplandığı. Tasarımın süresini bu iki hesap belirler;
/// süre bütçesi testi duvar saati yerine bu sayıyı ölçer (belirlenimci, makinenin yükünden
/// bağımsız). İş parçacığına yereldir: paralel testler birbirinin sayısına karışmaz; `const`
/// ilkli `Cell` bellek ayırmaz.
#[cfg(test)]
mod work {
    use std::cell::Cell;

    thread_local! {
        static ANALOG: Cell<u64> = const { Cell::new(0) };
        static RESPONSE: Cell<u64> = const { Cell::new(0) };
    }

    pub(super) fn count_analog() {
        ANALOG.with(|c| c.set(c.get() + 1));
    }

    pub(super) fn count_response() {
        RESPONSE.with(|c| c.set(c.get() + 1));
    }

    /// Bu iş parçacığında son çağrıdan beri sayılanlar (analog, yanıt); sayaçlar sıfırlanır.
    pub(super) fn take() -> (u64, u64) {
        (
            ANALOG.with(|c| c.replace(0)),
            RESPONSE.with(|c| c.replace(0)),
        )
    }
}

/// Çok küçük (denormal) değerleri sıfırlar: işlemci denormal sayılarda çok yavaşlar.
#[inline]
pub fn flush(state: &mut State) {
    for value in state.iter_mut() {
        if value.abs() < 1e-200 {
            *value = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn db_at(filter: &Biquad, hz: f64) -> f64 {
        filter.response_db(2.0 * PI * hz / RATE)
    }

    #[test]
    fn tasarimlar_beklenen_egriyi_verir() {
        // Raf payları: RBJ rafı ön bükmeli çift doğrusal dönüşümle analog rafın aynısıdır,
        // sapmalar analog formülden (Ω = tan(ω/2)/tan(ω0/2)) bulunur ve ölçülenle aynıdır.
        // Ölçülen sapmalar sırasıyla 0,0172; 1,8e-11 (köşede kazanç her Q için tam A, sapma
        // yalnızca f64 yuvarlaması); 7,2e-5; 0,0038; 2,7e-6 dB. Paylar bunun 2,9; 545; 14; 5,3
        // ve 37 katı. Eski paylar (0,3; 0,2; 0,05; 0,5; 0,05) RBJ'nin `2·√A·α` terimini `2·A·α`
        // yazan bozmayı ve alçak rafın köşesini %2 kaydıran bozmayı kaçırırdı.
        let shelf = Biquad::low_shelf(100.0, 9.0, 0.707, RATE);
        assert!((db_at(&shelf, 20.0) - 9.0).abs() < 0.05);
        assert!((db_at(&shelf, 100.0) - 4.5).abs() < 1e-8, "köşede yarısı");
        assert!(db_at(&shelf, 2000.0).abs() < 1e-3);
        let high = Biquad::high_shelf(8000.0, -6.0, 0.707, RATE);
        assert!((db_at(&high, 20_000.0) + 6.0).abs() < 0.02);
        assert!(db_at(&high, 200.0).abs() < 1e-4);
        let peak = Biquad::peaking(1000.0, 6.0, 1.0, RATE);
        assert!((db_at(&peak, 1000.0) - 6.0).abs() < 1e-9);
        let low = Biquad::lowpass(120.0, std::f64::consts::FRAC_1_SQRT_2, RATE);
        assert!(db_at(&low, 20.0).abs() < 0.05);
        assert!(
            (db_at(&low, 120.0) + 3.01).abs() < 0.05,
            "Butterworth köşesi −3 dB"
        );
        assert!(db_at(&low, 1200.0) < -39.0, "on katında −40 dB");
        let high = Biquad::highpass(120.0, std::f64::consts::FRAC_1_SQRT_2, RATE);
        assert!(db_at(&high, 2000.0).abs() < 0.05);
        assert!(db_at(&high, 12.0) < -39.0);
    }

    #[test]
    fn etkisiz_tasarimlar_sese_dokunmaz() {
        assert_eq!(Biquad::low_shelf(100.0, 0.0, 0.7, RATE), Biquad::IDENTITY);
        assert_eq!(Biquad::peaking(30_000.0, 6.0, 1.0, RATE), Biquad::IDENTITY);
        assert_eq!(Biquad::lowpass(24_000.0, 0.7, RATE), Biquad::IDENTITY);
        let mut state = [0.0; 2];
        assert_eq!(Biquad::IDENTITY.process(&mut state, 0.123), 0.123);
        let flat = Spec {
            kind: Kind::Peaking,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 1.0,
        };
        assert_eq!(Biquad::matched(&flat, RATE), Biquad::IDENTITY);
    }

    #[test]
    fn isleme_tasarlanan_kazanci_verir() {
        let filter = Biquad::peaking(1000.0, 6.0, 1.0, RATE);
        let mut state = [0.0; 2];
        let w = 2.0 * PI * 1000.0 / RATE;
        let mut peak: f64 = 0.0;
        for i in 0..48_000 {
            let y = filter.process(&mut state, (w * f64::from(i)).sin());
            if i > 24_000 {
                peak = peak.max(y.abs());
            }
        }
        assert!((20.0 * peak.log10() - 6.0).abs() < 0.01, "{peak}");
    }

    /// Equalizer APO'nun formülleri (BP, NO, AP): elle hesaplanmış katsayılar.
    #[test]
    fn rbj_equalizer_apo_ile_ayni() {
        let w0 = 2.0 * PI * 1000.0 / RATE;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * 2.0);
        let a0 = 1.0 + alpha;
        let expect = |f: Biquad, b: [f64; 3]| {
            let got = [f.b0, f.b1, f.b2, f.a1, f.a2];
            let want = [
                b[0] / a0,
                b[1] / a0,
                b[2] / a0,
                -2.0 * cos / a0,
                (1.0 - alpha) / a0,
            ];
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() < 1e-15, "{got:?} != {want:?}");
            }
        };
        expect(Biquad::bandpass(1000.0, 2.0, RATE), [alpha, 0.0, -alpha]);
        expect(Biquad::notch(1000.0, 2.0, RATE), [1.0, -2.0 * cos, 1.0]);
        expect(
            Biquad::allpass(1000.0, 2.0, RATE),
            [1.0 - alpha, -2.0 * cos, 1.0 + alpha],
        );
    }

    /// Tepe ve raf süzgeçlerinin Q'su. Köşe ve merkez noktaları (raf G/2, tepe G) Q'dan
    /// bağımsızdır; Q'yu yalnızca eğrinin eteği gösterir. Beklenen değerler RBJ Audio EQ
    /// Cookbook'un formüllerinden (α = sin ω0/(2Q), Equalizer APO'nun da kullandığı biçim),
    /// ürün kodundan bağımsız bir Python betiğiyle hesaplandı; denetimin NumPy ile bulduğu
    /// değerlerle (LS 50/200 Hz, PK 500 Hz/2 kHz) aynı. Analog prototip için de aynı noktalar.
    /// Pay 0,001 dB: değerler dört ondalıkla yazıldı (yuvarlama ≤ 5·10⁻⁵ dB); Q %40 kayınca
    /// bu noktalar 0,36–1,2 dB oynar.
    #[test]
    fn tepe_ve_raf_suzgecinin_q_su_cookbook_ile_ayni() {
        let check = |what: &str, got: f64, want: f64| {
            assert!(
                (got - want).abs() < 1e-3,
                "{what}: {got:.4} != {want:.4} dB"
            );
        };
        let shelf = Biquad::low_shelf(100.0, 9.0, 0.707, RATE);
        check("LS 50 Hz", db_at(&shelf, 50.0), 8.3901);
        check("LS 200 Hz", db_at(&shelf, 200.0), 0.6098);
        let peak = Biquad::peaking(1000.0, 6.0, 1.0, RATE);
        check("PK 500 Hz", db_at(&peak, 500.0), 1.8794);
        check("PK 2 kHz", db_at(&peak, 2000.0), 1.8660);
        let high = Biquad::high_shelf(8000.0, -6.0, 0.707, RATE);
        check("HS 4 kHz", db_at(&high, 4000.0), -0.2850);
        check("HS 16 kHz", db_at(&high, 16_000.0), -5.9209);

        // Analog prototip (eşlenmiş tasarımın ve ekrandaki eğrinin hedefi). Tepe, logaritmik
        // eksende merkezine göre simetriktir: 500 Hz ve 2 kHz aynı.
        let spec = |kind, freq_hz, gain_db, q| Spec {
            kind,
            freq_hz,
            gain_db,
            q,
        };
        let shelf = spec(Kind::LowShelf, 100.0, 9.0, 0.707);
        check("analog LS 50 Hz", shelf.analog_db(50.0), 8.3901);
        check("analog LS 200 Hz", shelf.analog_db(200.0), 0.6099);
        let peak = spec(Kind::Peaking, 1000.0, 6.0, 1.0);
        check("analog PK 500 Hz", peak.analog_db(500.0), 1.8838);
        check("analog PK 2 kHz", peak.analog_db(2000.0), 1.8838);
        let high = spec(Kind::HighShelf, 8000.0, -6.0, 0.707);
        check("analog HS 4 kHz", high.analog_db(4000.0), -0.3768);
        check("analog HS 16 kHz", high.analog_db(16_000.0), -5.6232);
    }

    /// Analog prototipin (`Spec::analog`) kendisi, sekiz tür için: değerler H(s)'in kapalı
    /// biçiminden el hesabıdır (s = j·f/f0, A = 10^(G/40)), koddan bağımsız.
    /// - Tepe: f0'da (s = j) pay ve payda yalnızca s·A/Q ve s/(A·Q) kalır, |H| = A² → tam G dB.
    ///   Logaritmik eksende simetrik: |H(f0·r)| = |H(f0/r)|.
    /// - Alçak raf: DC'de H = A·A/1 = A² → G; f0'da |H| = A·|(A−1) + jk| / |(1−A) + jk| = A → G/2.
    ///   Yüksek raf: çok yüksek frekansta G, f0'da G/2 (aynı hesap, aynalı).
    /// - Alçak/yüksek geçiren: f0'da |H| = Q; Q = 1/√2 (Butterworth) → −3,0103 dB. Geçirme bandında 0 dB.
    /// - Bant geçiren: f0'da 0 dB; −3 dB noktaları f0·(√(1 + 1/(4Q²)) ± 1/(2Q)) (bant genişliği f0/Q).
    /// - Çentik: f0'da sıfır. Tüm geçiren: her frekansta |H| = 1, f0'da faz 180°.
    #[test]
    fn analog_prototip_kapali_bicimle_ayni() {
        let spec = |kind, freq_hz, gain_db, q| Spec {
            kind,
            freq_hz,
            gain_db,
            q,
        };
        let close = |what: &str, got: f64, want: f64| {
            assert!(
                (got - want).abs() < 1e-9,
                "{what}: {got:.6} != {want:.6} dB"
            );
        };
        let butterworth_corner = 20.0 * std::f64::consts::FRAC_1_SQRT_2.log10();
        assert!((butterworth_corner + 3.0103).abs() < 1e-4);

        for (gain, q) in [(6.0, 1.0), (-9.5, 0.4), (12.0, 4.3)] {
            let peak = spec(Kind::Peaking, 1000.0, gain, q);
            close("tepe f0", peak.analog_db(1000.0), gain);
            for r in [1.3, 2.0, 7.0] {
                close(
                    "tepe simetri",
                    peak.analog_db(1000.0 * r),
                    peak.analog_db(1000.0 / r),
                );
            }
            let low = spec(Kind::LowShelf, 200.0, gain, q);
            close("alçak raf DC", low.analog_db(0.0), gain);
            close("alçak raf f0", low.analog_db(200.0), gain / 2.0);
            let high = spec(Kind::HighShelf, 5000.0, gain, q);
            close("yüksek raf f0", high.analog_db(5000.0), gain / 2.0);
            assert!((high.analog_db(5e9) - gain).abs() < 1e-6, "yüksek raf ∞");
        }

        let q = std::f64::consts::FRAC_1_SQRT_2;
        let lp = spec(Kind::LowPass, 3000.0, 0.0, q);
        close("alçak geçiren f0", lp.analog_db(3000.0), butterworth_corner);
        close("alçak geçiren DC", lp.analog_db(0.0), 0.0);
        let hp = spec(Kind::HighPass, 3000.0, 0.0, q);
        close(
            "yüksek geçiren f0",
            hp.analog_db(3000.0),
            butterworth_corner,
        );
        assert!(hp.analog_db(3e9).abs() < 1e-6, "yüksek geçiren ∞");
        for q in [0.5, 2.0, 7.0] {
            close(
                "Q'lu alçak geçiren f0",
                spec(Kind::LowPass, 100.0, 0.0, q).analog_db(100.0),
                20.0 * q.log10(),
            );
            let bp = spec(Kind::BandPass, 1000.0, 0.0, q);
            close("bant geçiren f0", bp.analog_db(1000.0), 0.0);
            let half = 1.0 / (2.0 * q);
            let root = (1.0 + half * half).sqrt();
            close(
                "bant geçiren alt köşe",
                bp.analog_db(1000.0 * (root - half)),
                butterworth_corner,
            );
            close(
                "bant geçiren üst köşe",
                bp.analog_db(1000.0 * (root + half)),
                butterworth_corner,
            );
            assert!(
                spec(Kind::Notch, 1000.0, 0.0, q).analog_db(1000.0) < -200.0,
                "çentik f0"
            );
            close(
                "çentik DC",
                spec(Kind::Notch, 1000.0, 0.0, q).analog_db(0.0),
                0.0,
            );
            let all = spec(Kind::AllPass, 1000.0, 0.0, q);
            for hz in [0.0, 10.0, 999.0, 1000.0, 1001.0, 50_000.0] {
                close("tüm geçiren", all.analog_db(hz), 0.0);
            }
            assert!(
                (all.analog(1000.0).arg().abs() - std::f64::consts::PI).abs() < 1e-9,
                "tüm geçiren faz"
            );
        }
    }

    const KINDS: [Kind; 8] = [
        Kind::Peaking,
        Kind::LowShelf,
        Kind::HighShelf,
        Kind::LowPass,
        Kind::HighPass,
        Kind::BandPass,
        Kind::Notch,
        Kind::AllPass,
    ];

    /// Geniş bir ayar ızgarası: her tür, 20 Hz – 0,45·fs, Q 0,3–8, kazanç ±18 dB.
    fn cases(rate: f64) -> Vec<Spec> {
        let mut out = Vec::new();
        for kind in KINDS {
            for i in 0..31 {
                let freq_hz = 20.0 * 1000f64.powf(f64::from(i) / 30.0);
                if freq_hz > 0.45 * rate {
                    continue;
                }
                for q in [0.3, 0.5, 0.707, 1.0, 2.0, 4.0, 8.0] {
                    let gains: &[f64] = if kind.has_gain() {
                        &[-18.0, -12.0, -6.0, -1.0, 1.0, 6.0, 12.0, 18.0]
                    } else {
                        &[0.0]
                    };
                    for &gain_db in gains {
                        out.push(Spec {
                            kind,
                            freq_hz,
                            gain_db,
                            q,
                        });
                    }
                }
            }
        }
        out
    }

    /// Analog eğriden en büyük sapma (dB, ağırlıklı), sık ızgarada (1000 nokta, 20 Hz – 20 kHz).
    fn dense_error(spec: &Spec, filter: &Biquad, rate: f64) -> f64 {
        dense_error_to(spec, filter, rate, 20_000.0)
    }

    /// Tasarım ölçütüyle aynı ağırlıkla ([`error_weight`]).
    fn dense_error_to(spec: &Spec, filter: &Biquad, rate: f64, top_hz: f64) -> f64 {
        let high = (rate / 2.0 * 0.999).min(top_hz);
        (0..1000)
            .map(|i| 20.0 * (high / 20.0).powf(f64::from(i) / 999.0))
            .filter(|&hz| spec.analog_db(hz) > FLOOR_DB)
            .map(|hz| {
                let reference = spec.analog_db(hz);
                (filter.response_db(2.0 * PI * hz / rate) - reference).abs()
                    * error_weight(reference)
            })
            .fold(0.0, f64::max)
    }

    /// Q ≤ 8'de eşlenmiş tasarımın RBJ'den kötü olabileceği pay (dB). Son karar 1 024 noktalı
    /// doğrulamada verilir, buradaki ölçer 1 000 noktalıdır; iki ölçerin farkı bu payın içinde
    /// kalır. Daha geniş aralık (Q 30'a, 192 kHz'e kadar; pay 0,1 dB) ve seçimden bağımsız 4 000
    /// noktalı ölçer: `eslenmis_bagimsiz_olcerde_rbj_den_en_cok_az_kotu`.
    const RBJ_MARGIN_DB: f64 = 0.05;

    /// Sık doğrulama kararsız adayı asla seçtirmez (eski seyrek ızgaranın güvenlik ağı):
    /// kararsız süzgecin sapması sonsuz sayılır.
    #[test]
    fn dogrulama_kararsiz_adaya_sonsuz_verir() {
        let spec = Spec {
            kind: Kind::Peaking,
            freq_hz: 1_000.0,
            gain_db: 6.0,
            q: 1.0,
        };
        let rate = 48_000.0;
        let stable = Biquad::rbj(&spec, rate);
        // Kutbu birim çemberin dışında (a2 > 1): genliği sonlu, ama süzgeç patlar.
        let unstable = Biquad {
            a1: -1.9,
            a2: 1.05,
            ..stable
        };
        assert!(!unstable.is_stable());
        let [e_unstable, e_stable] = verification_errors(&spec, [&unstable, &stable], rate);
        assert!(e_unstable.is_infinite(), "kararsız aday {e_unstable} dB");
        assert!(
            e_stable.is_finite() && e_stable < 1.0,
            "kararlı aday {e_stable} dB"
        );
    }

    /// Takım başına tasarım süresinin bütçesi (Denetim 3 DSP-07 düzeltmesinin incelemesi).
    /// Parametrik takım ses iş parçacığında tasarlanır (`PeqControl::design`, `begin_block`;
    /// bant sürüklenirken ≤ 30 ms'de bir en çok 20 süzgeç). Bütün adayları sık ızgarada
    /// puanlamak tasarımı birkaç kat pahalandırmıştı. Süre duvar saatiyle ölçülmez: paralel
    /// testlerin yükü iki ölçümü farklı anlarda farklı etkiler (CI'da düzeltilmiş tasarım "3,8
    /// sık doğrulama" ölçülüp düştü). Ölçülen iştir: tasarımın süresini belirleyen iki hesabın,
    /// analog eğrinin ve süzgeç yanıtının kaç noktada yapıldığı ([`work`]; belirlenimci, yükten
    /// bağımsız). Birim, tek süzgeçlik sık doğrulama ([`verification_errors`]: 1 024 analog +
    /// 1 024 yanıt). 20 süzgeçte bu tasarım 1,66 birim (68 089 nokta: seyrek ızgarada adaylar +
    /// kazanan ile RBJ'nin tek ortak sık taraması), bütün adayları sık puanlayan sürüm 5,43 birim
    /// (222 569 nokta); duvar saatiyle oranlar yaklaşık aynıydı (1,4 ve 5,2). Bütçe 3 birim:
    /// ikisinin arasında, ikisine de ~1,8 kat uzak (geometrik ortaları 3,0).
    #[test]
    fn eslenmis_takimin_tasarimi_butce_icinde() {
        let rate = 48_000.0;
        let kinds = [
            Kind::Peaking,
            Kind::LowShelf,
            Kind::HighShelf,
            Kind::Peaking,
            Kind::Notch,
        ];
        let set: Vec<Spec> = (0..20)
            .map(|i| Spec {
                kind: kinds[i % kinds.len()],
                freq_hz: 30.0 * 600f64.powf(i as f64 / 19.0),
                gain_db: if i % 2 == 0 { 6.0 } else { -9.0 },
                q: [0.7, 1.4, 4.0, 8.0][i % 4],
            })
            .collect();
        // Sayaç doğrulamanın bütün noktalarını görüyor mu (tepede analog eğri hiçbir yerde
        // −30 dB'nin altında değil): birim tam 1 024 + 1 024.
        work::take();
        let rbj = Biquad::rbj(&set[0], rate);
        std::hint::black_box(verification_errors(&set[0], [&rbj], rate));
        assert_eq!(work::take(), (VERIFY_POINTS as u64, VERIFY_POINTS as u64));

        const BUDGET_UNITS: f64 = 3.0;
        for spec in &set {
            std::hint::black_box(Biquad::matched(spec, rate));
        }
        let (analog, response) = work::take();
        // Birim: tek süzgeçlik sık doğrulama (VERIFY_POINTS analog + VERIFY_POINTS yanıt).
        let unit = (2 * VERIFY_POINTS * set.len()) as f64;
        let ratio = (analog + response) as f64 / unit;
        println!("20 süzgeç: analog {analog}, yanıt {response} nokta; {ratio:.2} sık doğrulama");
        assert!(
            ratio <= BUDGET_UNITS,
            "eşlenmiş takım {ratio:.2} sık doğrulama kadar iş yapıyor (analog {analog}, yanıt \
             {response} nokta), bütçe {BUDGET_UNITS}"
        );
    }

    /// DSP-07 (Denetim 3): yüksek Q'lu rafın tümseği seyrek ızgaranın noktaları arasında kalır;
    /// eskiden seçim yalnızca orada yapılıyordu ve RBJ yerine 7 dB kötü aday seçiliyordu
    /// (`HS 8,7 kHz +12 Q8`: 14,4 dB, RBJ 7,1 dB). Artık kazanan sık ızgarada RBJ ile
    /// karşılaştırılır ve RBJ'ye düşer.
    #[test]
    fn eslenmis_yuksek_q_rafta_rbj_den_kotu_degil() {
        for (kind, freq_hz, gain_db, q, rate) in [
            (Kind::HighShelf, 8_700.0, 12.0, 8.0, 48_000.0),
            (Kind::LowShelf, 6_300.0, 18.0, 8.0, 48_000.0),
        ] {
            let spec = Spec {
                kind,
                freq_hz,
                gain_db,
                q,
            };
            let matched = dense_error(&spec, &Biquad::matched(&spec, rate), rate);
            let rbj = dense_error(&spec, &Biquad::rbj(&spec, rate), rate);
            println!("{spec:?} @ {rate}: eşlenmiş {matched:.2} dB, RBJ {rbj:.2} dB");
            assert!(
                matched <= rbj + RBJ_MARGIN_DB,
                "{spec:?} @ {rate}: eşlenmiş {matched:.2} dB, RBJ {rbj:.2} dB"
            );
        }
    }

    /// Eşlenmiş tasarım her ayarda kararlı, en küçük fazlı ve RBJ'den en çok [`RBJ_MARGIN_DB`]
    /// kötü; ortalamada analog eğriye RBJ'den çok daha yakın.
    #[test]
    fn eslenmis_tasarim_analog_egriye_rbj_den_yakin() {
        let mut worse: Vec<(f64, String)> = Vec::new();
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for kind in KINDS {
                let (mut sum_rbj, mut sum_matched, mut n) = (0.0, 0.0, 0.0);
                for spec in cases(rate).into_iter().filter(|s| s.kind == kind) {
                    let matched = Biquad::matched(&spec, rate);
                    let rbj = Biquad::rbj(&spec, rate);
                    assert!(matched.is_stable(), "{spec:?} @ {rate}");
                    // Tüm geçirenin sıfırları tanım gereği kutupların tersidir (çemberin dışında).
                    assert!(
                        kind == Kind::AllPass || matched.max_zero_radius() <= 1.0 + 1e-9,
                        "{spec:?} @ {rate}: en küçük fazlı değil"
                    );
                    let (e_m, e_r) = (
                        dense_error(&spec, &matched, rate),
                        dense_error(&spec, &rbj, rate),
                    );
                    if e_m > e_r + RBJ_MARGIN_DB {
                        worse.push((
                            e_m - e_r,
                            format!("{spec:?} @ {rate}: eşlenmiş {e_m:.2} dB, RBJ {e_r:.2} dB"),
                        ));
                    }
                    sum_rbj += e_r;
                    sum_matched += e_m;
                    n += 1.0;
                }
                let (avg_r, avg_m) = (sum_rbj / n, sum_matched / n);
                assert!(
                    avg_m < avg_r * 0.7 || (avg_m < 0.05 && kind == Kind::AllPass),
                    "{kind:?} @ {rate}: ortalama eşlenmiş {avg_m:.3} dB, RBJ {avg_r:.3} dB"
                );
            }
        }
        worse.sort_by(|a, b| b.0.total_cmp(&a.0));
        assert!(
            worse.is_empty(),
            "{} ayarda eşlenmiş RBJ'den > {RBJ_MARGIN_DB} dB kötü; en kötü 5: {:#?}",
            worse.len(),
            worse.iter().take(5).map(|w| &w.1).collect::<Vec<_>>()
        );
    }

    /// Duyulur bantta sık kullanılan ayarlarda (f ≤ 10 kHz, Q ≤ 4, ±12 dB) eşlenmiş tasarım
    /// 44,1 kHz'te bile analog eğriden en fazla ~2,5 dB, ortalamada 0,3 dB'den az sapar; RBJ
    /// aynı ayarlarda 27 dB'ye kadar sapar (alçak geçiren, Nyquist yakını).
    #[test]
    fn tipik_ayarlarda_eslenmis_tasarimin_sapmasi_kucuk() {
        let rate = 44_100.0;
        let typical: Vec<Spec> = cases(rate)
            .into_iter()
            .filter(|s| s.freq_hz <= 10_000.0 && s.q <= 4.0 && s.gain_db.abs() <= 12.0)
            .collect();
        let errors: Vec<(f64, Spec)> = typical
            .iter()
            .map(|s| (dense_error(s, &Biquad::matched(s, rate), rate), *s))
            .collect();
        let (worst, worst_spec) =
            errors
                .iter()
                .copied()
                .fold((0.0, typical[0]), |a, b| if b.0 > a.0 { b } else { a });
        let mean = errors.iter().map(|e| e.0).sum::<f64>() / errors.len() as f64;
        assert!(worst < 2.5, "en kötü {worst:.2} dB: {worst_spec:?}");
        assert!(mean < 0.3, "ortalama {mean:.3} dB");
        // Orta frekanslı (≤ 2 kHz, Q ≥ 0,7) süzgeçler 10 kHz'e kadar analogla aynı. (Daha geniş
        // süzgeçlerin ve bant geçirenin eteği Nyquist yakınında biraz sapar: analog eğri
        // Nyquist'ten sonra da sürer, ikinci dereceden sayısal süzgeç orada durur.)
        let mid: Vec<(f64, Spec)> = typical
            .iter()
            .filter(|s| s.freq_hz <= 2000.0 && s.q >= 0.7 && s.kind != Kind::BandPass)
            .map(|s| {
                (
                    dense_error_to(s, &Biquad::matched(s, rate), rate, 10_000.0),
                    *s,
                )
            })
            .collect();
        let mid_worst = mid
            .iter()
            .copied()
            .fold((0.0, typical[0]), |a, b| if b.0 > a.0 { b } else { a });
        let mid_mean = mid.iter().map(|e| e.0).sum::<f64>() / mid.len() as f64;
        assert!(
            mid_worst.0 < 0.2 && mid_mean < 0.02,
            "orta frekanslarda en kötü {:.3} dB ({:?}), ortalama {mid_mean:.4} dB",
            mid_worst.0,
            mid_worst.1
        );
    }

    /// Tasarımın seçim ölçütünden (seyrek ızgara + 1 024 noktalı doğrulama) bağımsız ölçer: 4 000
    /// logaritmik nokta, 20 Hz – 20 kHz (ya da Nyquist'in hemen altı), aynı ağırlık. İki
    /// süzgecin sapması birlikte (analog eğri nokta başına bir kez).
    fn independent_errors(spec: &Spec, filters: [&Biquad; 2], rate: f64) -> [f64; 2] {
        const POINTS: usize = 4_000;
        let high = (rate / 2.0 * 0.999).min(20_000.0);
        let mut worst = [0.0f64; 2];
        for i in 0..POINTS {
            let hz = 20.0 * (high / 20.0).powf(i as f64 / (POINTS - 1) as f64);
            let reference = spec.analog_db(hz);
            if reference <= FLOOR_DB {
                continue;
            }
            let w = 2.0 * PI * hz / rate;
            for (e, filter) in worst.iter_mut().zip(filters) {
                *e = e.max((filter.response_db(w) - reference).abs() * error_weight(reference));
            }
        }
        worst
    }

    /// Belgedeki "RBJ'den en çok … kötü" iddiası (Denetim 3, DSP-07 incelemesi): seçimin kendi
    /// ölçütünden bağımsız 4 000 noktalı ızgarada, geniş ayar taramasında (35 960 ayar: sekiz
    /// tür, 20 Hz – 0,49·fs, Q 0,3–30, ±18 dB, 44,1–192 kHz). Seçim 1 024 noktada yapıldığından
    /// iki ölçer arasındaki fark kadar kötü olabilir. Ölçülen: Q ≤ 8'de hiç (0,000 dB), bütün
    /// aralıkta en çok 0,091 dB (`LS 15,9 kHz −18 dB Q12 @ 96 kHz`). İddia: Q ≤ 8'de ≤ 0,05 dB,
    /// tümünde ≤ 0,1 dB. Hızlar ayrı iş parçacıklarında (test süresi).
    #[test]
    fn eslenmis_bagimsiz_olcerde_rbj_den_en_cok_az_kotu() {
        let results: Vec<SweepResult> = std::thread::scope(|scope| {
            let handles: Vec<_> = [44_100.0, 48_000.0, 96_000.0, 192_000.0]
                .map(|rate| scope.spawn(move || sweep_against_rbj(rate)))
                .into_iter()
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("tarama iş parçacığı"))
                .collect()
        });
        let count: usize = results.iter().map(|r| r.0).sum();
        let pick = |f: fn(&SweepResult) -> &(f64, String)| {
            results
                .iter()
                .map(f)
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .cloned()
                .unwrap_or_default()
        };
        let (worst_low_q, worst_all) = (pick(|r| &r.1), pick(|r| &r.2));
        println!(
            "{count} ayar; Q ≤ 8 en kötü {}; tümü en kötü {}",
            worst_low_q.1, worst_all.1
        );
        assert!(worst_low_q.0 <= 0.05, "Q ≤ 8: {}", worst_low_q.1);
        assert!(worst_all.0 <= 0.1, "tümü: {}", worst_all.1);
    }

    /// Ayar sayısı, Q ≤ 8'de ve tümünde en kötü fazla (dB, açıklama).
    type SweepResult = (usize, (f64, String), (f64, String));

    /// Bir hızdaki tarama: ayar sayısı, Q ≤ 8'de ve tümünde eşlenmişin RBJ'den en büyük fazlası.
    fn sweep_against_rbj(rate: f64) -> SweepResult {
        let (mut worst_low_q, mut worst_all) = ((0.0f64, String::new()), (0.0f64, String::new()));
        let mut count = 0;
        for kind in KINDS {
            for i in 0..31 {
                let freq_hz = 20.0 * 1000f64.powf(f64::from(i) / 30.0);
                if freq_hz >= MAX_FREQ_RATIO * rate {
                    continue;
                }
                for q in [0.3, 0.5, 0.707, 1.0, 2.0, 4.0, 8.0, 12.0, 16.0, 30.0] {
                    let gains: &[f64] = if kind.has_gain() {
                        &[-18.0, -12.0, -6.0, -1.0, 1.0, 6.0, 12.0, 18.0]
                    } else {
                        &[0.0]
                    };
                    for &gain_db in gains {
                        let spec = Spec {
                            kind,
                            freq_hz,
                            gain_db,
                            q,
                        };
                        count += 1;
                        let (matched, rbj) =
                            (Biquad::matched(&spec, rate), Biquad::rbj(&spec, rate));
                        let [e_m, e_r] = independent_errors(&spec, [&matched, &rbj], rate);
                        let excess = e_m - e_r;
                        let label = format!("{spec:?} @ {rate}: {excess:+.3} dB");
                        if excess > worst_all.0 {
                            worst_all = (excess, label.clone());
                        }
                        if q <= 8.0 && excess > worst_low_q.0 {
                            worst_low_q = (excess, label);
                        }
                    }
                }
            }
        }
        (count, worst_low_q, worst_all)
    }

    /// Belgedeki tablo: `cargo test --lib biquad::tests::dogruluk_tablosu -- --ignored --nocapture`.
    #[test]
    #[ignore = "belgedeki tabloyu üretir; sınama değil"]
    fn dogruluk_tablosu() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            println!("{rate} Hz: tür, RBJ ortalama / en kötü, eşlenmiş ortalama / en kötü (dB)");
            for kind in KINDS {
                let errors: Vec<(f64, f64)> = cases(rate)
                    .into_iter()
                    .filter(|s| s.kind == kind)
                    .map(|s| {
                        (
                            dense_error(&s, &Biquad::rbj(&s, rate), rate),
                            dense_error(&s, &Biquad::matched(&s, rate), rate),
                        )
                    })
                    .collect();
                let n = errors.len() as f64;
                let mean = |f: fn(&(f64, f64)) -> f64| errors.iter().map(f).sum::<f64>() / n;
                let worst = |f: fn(&(f64, f64)) -> f64| errors.iter().map(f).fold(0.0, f64::max);
                println!(
                    "  {kind:?}: {:.3} / {:.2}   {:.3} / {:.2}",
                    mean(|e| e.0),
                    worst(|e| e.0),
                    mean(|e| e.1),
                    worst(|e| e.1)
                );
            }
        }
    }

    #[test]
    fn eslenmis_tum_geciren_genlige_dokunmaz() {
        let spec = Spec {
            kind: Kind::AllPass,
            freq_hz: 3000.0,
            gain_db: 0.0,
            q: 0.9,
        };
        let filter = Biquad::matched(&spec, RATE);
        for hz in [20.0, 300.0, 3000.0, 15_000.0, 23_000.0] {
            assert!(db_at(&filter, hz).abs() < 1e-9);
        }
    }

    #[test]
    fn eslenmis_sesi_hesaplanan_egriyle_isler() {
        let spec = Spec {
            kind: Kind::HighShelf,
            freq_hz: 9000.0,
            gain_db: 6.0,
            q: 0.8,
        };
        let filter = Biquad::matched(&spec, 44_100.0);
        for hz in [1000.0, 9000.0, 16_000.0] {
            let w = 2.0 * PI * hz / 44_100.0;
            let mut state = [0.0; 2];
            let mut peak: f64 = 0.0;
            for i in 0..44_100 {
                let y = filter.process(&mut state, (w * f64::from(i)).sin());
                if i > 22_050 {
                    peak = peak.max(y.abs());
                }
            }
            let measured = 20.0 * peak.log10();
            assert!(
                (measured - filter.response_db(w)).abs() < 0.02,
                "{hz} Hz: {measured} != {}",
                filter.response_db(w)
            );
        }
        // Ve analog eğriye yakın: 16 kHz'te RBJ'nin sapması eşlenmişinkinden büyük.
        let rbj = Biquad::rbj(&spec, 44_100.0);
        let at = |f: &Biquad| {
            (f.response_db(2.0 * PI * 16_000.0 / 44_100.0) - spec.analog_db(16_000.0)).abs()
        };
        assert!(at(&filter) < at(&rbj), "{} !< {}", at(&filter), at(&rbj));
    }

    /// Nyquist'e yakın ya da üstündeki (f ≥ 0,49·fs) süzgeçler silinmez, sınıra çekilip başka bir
    /// eğriye de dönmez: duyulur bantta analog eğrileri çalınır (Denetim 3, DSP-03). Önce raf ve
    /// tepe sesten tamamen siliniyor, yüksek geçiren 16 kHz'te analogdaki −6,6 yerine −46,6 dB
    /// kesiyordu; ekran ise analog eğriyi gösteriyordu.
    #[test]
    fn nyquist_yakinindaki_suzgec_analog_egrisini_calar() {
        let spec = |kind, freq_hz, gain_db, q| Spec {
            kind,
            freq_hz,
            gain_db,
            q,
        };
        // Denetimin örnekleri: ayar, hız, ölçülen frekanslar.
        let examples = [
            (
                spec(Kind::LowShelf, 24_000.0, 6.0, 0.707),
                48_000.0,
                [1000.0, 16_000.0],
            ),
            (
                spec(Kind::HighShelf, 22_000.0, 12.0, 0.707),
                44_100.0,
                [16_000.0, 20_000.0],
            ),
            (
                spec(Kind::Peaking, 22_000.0, 12.0, 0.5),
                44_100.0,
                [8000.0, 16_000.0],
            ),
            (
                spec(Kind::HighPass, 22_000.0, 0.0, 0.707),
                44_100.0,
                [10_000.0, 16_000.0],
            ),
        ];
        for method in [Method::Rbj, Method::Matched] {
            for (spec, rate, probes) in examples {
                let filter = Biquad::design(&spec, rate, method);
                for hz in probes {
                    let got = filter.response_db(2.0 * PI * hz / rate);
                    let want = spec.analog_db(hz);
                    assert!(
                        (got - want).abs() < 1.0,
                        "{spec:?} {method:?} @ {rate}, {hz} Hz: {got:.2} dB, analog {want:.2} dB"
                    );
                }
            }
        }
        // Geniş tarama: her tür, sınırdan programın üst sınırına (24 kHz) kadar, Q 0,3–8, ±18 dB.
        // Sonuç kararlı, en küçük fazlı ve duyulur bantta analog eğriye silmekten (ya da sınıra
        // çekmekten) her zaman yakın; 44,1/48 kHz'te Q ≤ 2 ve ±12 dB'lik ayarlarda en fazla 1 dB
        // sapar. 16/32 kHz'te (ör. Bluetooth kulaklık) 0,49·fs ile Nyquist arası da duyulur ve
        // ölçülür (inceleme: `PK 16 928 Hz +24 Q8 @32k` 0,49·fs üstünde uydurulmuyordu).
        for (spec, rate) in [
            (spec(Kind::Peaking, 16_928.0, 24.0, 8.0), 32_000.0),
            (spec(Kind::Peaking, 8648.0, 24.0, 30.0), 16_000.0),
        ] {
            let error = dense_error(&spec, &Biquad::design(&spec, rate, Method::Matched), rate);
            let before = dense_error(&spec, &Biquad::IDENTITY, rate);
            assert!(
                error <= before,
                "{spec:?} @ {rate}: {error:.2} dB, eskisi {before:.2} dB"
            );
        }
        let mut worst = (0.0, spec(Kind::Peaking, 0.0, 0.0, 1.0), 0.0);
        for rate in [16_000.0, 32_000.0, 44_100.0, 48_000.0] {
            for kind in KINDS {
                for i in 0..=8 {
                    let low = rate * MAX_FREQ_RATIO;
                    let freq_hz = low + (24_000.0 - low) * f64::from(i) / 8.0;
                    for q in [0.3, 0.5, 0.707, 1.0, 2.0, 4.0, 8.0] {
                        let gains: &[f64] = if kind.has_gain() {
                            &[-18.0, -12.0, -6.0, -1.0, 1.0, 6.0, 12.0, 18.0]
                        } else {
                            &[0.0]
                        };
                        for &gain_db in gains {
                            let spec = spec(kind, freq_hz, gain_db, q);
                            let old = Biquad::rbj(&spec, rate);
                            for method in [Method::Rbj, Method::Matched] {
                                let filter = Biquad::design(&spec, rate, method);
                                assert!(filter.is_stable(), "{spec:?} @ {rate}");
                                assert!(
                                    kind == Kind::AllPass || filter.max_zero_radius() <= 1.0 + 1e-9,
                                    "{spec:?} @ {rate}: en küçük fazlı değil"
                                );
                                let error = dense_error(&spec, &filter, rate);
                                let before = dense_error(&spec, &old, rate);
                                assert!(
                                    error <= before + 1e-6,
                                    "{spec:?} @ {rate}: {error:.2} dB, eskisi {before:.2} dB"
                                );
                                let typical = q <= 2.0 && gain_db.abs() <= 12.0 && rate > 40_000.0;
                                if typical && error > worst.0 {
                                    worst = (error, spec, rate);
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            worst.0 < 1.0,
            "en kötü {:.2} dB: {:?} @ {}",
            worst.0,
            worst.1,
            worst.2
        );
    }

    /// Nyquist'e yakın süzgecin uydurulmuş hâli duyulur bandın üstünde (20 kHz – 0,49·fs) analog
    /// eğride olmayan bir tepe yapmaz: taşma koruması ve kulaklığın ön kazancı tepeyi bu aralıkta
    /// da tarar, sahte tepe sesi boşuna kısardı (inceleme: `LS 23 528 Hz −24 dB Q30 @48k`
    /// 23,5 kHz'te +21,7 dB). Programın bütün aralığında (Q ≤ 30, ±30 dB) tepe, analog eğrinin
    /// tepesinden (ve 0 dB'den) en fazla 1 dB yüksek.
    #[test]
    fn nyquist_yakinindaki_suzgec_sahte_tepe_yapmaz() {
        let mut worst = (f64::NEG_INFINITY, None);
        for rate in [32_000.0, 44_100.0, 48_000.0] {
            let top = 0.499 * rate;
            let freqs: Vec<f64> = std::iter::once(0.0)
                .chain((0..=3000).map(|i| (top / 1.0f64).powf(f64::from(i) / 3000.0)))
                .collect();
            for kind in KINDS {
                for i in 0..=12 {
                    let low = rate * MAX_FREQ_RATIO;
                    let freq_hz = low + (24_000.0f64.max(low) - low) * f64::from(i) / 12.0;
                    for q in [0.3, 0.707, 2.0, 4.0, 8.0, 15.0, 30.0] {
                        let gains: &[f64] = if kind.has_gain() {
                            &[-30.0, -24.0, -12.0, -6.0, 6.0, 12.0, 24.0, 30.0]
                        } else {
                            &[0.0]
                        };
                        for &gain_db in gains {
                            let spec = Spec {
                                kind,
                                freq_hz,
                                gain_db,
                                q,
                            };
                            let analog = freqs
                                .iter()
                                .map(|&hz| spec.analog_db(hz))
                                .fold(0.0, f64::max);
                            for method in [Method::Rbj, Method::Matched] {
                                let filter = Biquad::design(&spec, rate, method);
                                let peak = freqs
                                    .iter()
                                    .map(|&hz| filter.response_db(2.0 * PI * hz / rate))
                                    .fold(f64::NEG_INFINITY, f64::max);
                                if peak - analog > worst.0 {
                                    worst =
                                        (peak - analog, Some((spec, rate, method, peak, analog)));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            worst.0 <= 1.0,
            "tepe analogdan {:.2} dB yüksek: {:?}",
            worst.0,
            worst.1
        );
    }

    /// Eşlenmiş çentik hiçbir frekansta sesi yükseltmez. Kaynak analog prototip (RBJ):
    /// H(s) = (s² + 1)/(s² + s/Q + 1); s = jΩ'da pay 1 − Ω², payda (1 − Ω²) + jΩ/Q. Gerçek
    /// kısımlar aynı, paydaya yalnızca sanal kısım eklenir, dolayısıyla her frekansta |H| ≤ 1,
    /// uçlarda (DC, sonsuz) tam 1. Tasarımın iki ölçek adayı (DC'de 1, Nyquist'te 1) ikisi de bu
    /// sınırı korumalı; yanlış ölçeklenen aday seçilirse bütün bant yükselir (mutasyon testi:
    /// 44,1 kHz, 18 531 Hz, Q 1,5'te 1 kHz +2,95 dB).
    ///
    /// Genlik, ürünün φ-tabanlı `response_db`'sinden bağımsız olarak, katsayılardan doğrudan
    /// karmaşık sayıyla hesaplanır. Pay 0,001 dB (|H|² ≤ 10^0,0001). Gerekçe: kutupları z = e^{sT}
    /// ile eşlenmiş sayısal çentik iki ucu birden tam 1'e oturtamaz; Nyquist'e göre ölçeklenen
    /// aday DC'de 1'i çok az aşabilir (bu ızgarada en çok |H|² − 1 = 1,4·10⁻⁷, 6·10⁻⁷ dB:
    /// 96 kHz, 55,7 Hz, Q 4). 0,001 dB duyulmaz ve yanlış ölçeğin etkisinin (44,1 kHz'te
    /// +0,9 … +3 dB) çok altındadır.
    #[test]
    fn eslenmis_centik_hicbir_frekansta_yukseltmez() {
        let magnitude_sqr = |filter: &Biquad, w: f64| {
            let z1 = Complex::from_polar(1.0, -w);
            let z2 = z1 * z1;
            let num = Complex::new(filter.b0, 0.0) + z1 * filter.b1 + z2 * filter.b2;
            let den = Complex::new(1.0, 0.0) + z1 * filter.a1 + z2 * filter.a2;
            num.norm_sqr() / den.norm_sqr()
        };
        let notch = |freq_hz, q| Spec {
            kind: Kind::Notch,
            freq_hz,
            gain_db: 0.0,
            q,
        };

        // Mutasyon testinin bulduğu ayar: 1 kHz'te analog çentik ≈ 0 dB (−0,01 dB).
        let rate = 44_100.0;
        let spec = notch(18_531.0, 1.5);
        let filter = Biquad::matched(&spec, rate);
        let at_1k = 10.0 * magnitude_sqr(&filter, 2.0 * PI * 1000.0 / rate).log10();
        assert!(
            (at_1k - spec.analog_db(1000.0)).abs() < 0.05,
            "1 kHz: {at_1k:.4} dB, analog {:.4} dB",
            spec.analog_db(1000.0)
        );

        let mut worst = (f64::NEG_INFINITY, None);
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let top: f64 = 0.45 * rate;
            for i in 0..=120 {
                let freq_hz = 20.0 * (top / 20.0).powf(f64::from(i) / 120.0);
                for q in [0.3, 0.5, 0.707, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 15.0, 30.0] {
                    let filter = Biquad::matched(&notch(freq_hz, q), rate);
                    for k in 0..=2000 {
                        let w = PI * f64::from(k) / 2000.0;
                        let gain = magnitude_sqr(&filter, w);
                        if gain > worst.0 {
                            worst = (gain, Some((rate, freq_hz, q, w * rate / (2.0 * PI))));
                        }
                    }
                }
            }
        }
        assert!(
            worst.0 <= 10f64.powf(0.001 / 10.0),
            "çentik {:+.4} dB yükseltiyor (|H|² − 1 = {:e}; hız, f0, Q, Hz): {:?}",
            10.0 * worst.0.log10(),
            worst.0 - 1.0,
            worst.1
        );
    }

    #[test]
    fn karmasik_yanit_genlikle_tutarli() {
        let filter = Biquad::peaking(2000.0, -5.0, 1.4, RATE);
        for hz in [50.0, 2000.0, 9000.0] {
            let w = 2.0 * PI * hz / RATE;
            let from_complex = 10.0 * filter.response(w).norm_sqr().log10();
            assert!((from_complex - filter.response_db(w)).abs() < 1e-9);
        }
    }

    /// Bozma taramasının kaçırdığı (6 Kasım): katsayı testi yalnızca Q = 2'deydi ve orada
    /// α = sin ω0 / (2·Q) ile sin ω0 / (2 + Q) aynı sayıdır. Q = 0,7 ve 5'te de cookbook ile aynı.
    #[test]
    fn rbj_q_nun_her_degerinde_cookbook_ile_ayni() {
        for q in [0.7, 5.0] {
            let w0 = 2.0 * PI * 1000.0 / RATE;
            let (sin, cos) = w0.sin_cos();
            let alpha = sin / (2.0 * q);
            let a0 = 1.0 + alpha;
            let expect = |f: Biquad, b: [f64; 3]| {
                let got = [f.b0, f.b1, f.b2, f.a1, f.a2];
                let want = [
                    b[0] / a0,
                    b[1] / a0,
                    b[2] / a0,
                    -2.0 * cos / a0,
                    (1.0 - alpha) / a0,
                ];
                for (g, w) in got.iter().zip(want) {
                    assert!((g - w).abs() < 1e-15, "Q {q}: {got:?} != {want:?}");
                }
            };
            expect(
                Biquad::highpass(1000.0, q, RATE),
                [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            );
            expect(Biquad::bandpass(1000.0, q, RATE), [alpha, 0.0, -alpha]);
            expect(Biquad::notch(1000.0, q, RATE), [1.0, -2.0 * cos, 1.0]);
            expect(
                Biquad::allpass(1000.0, q, RATE),
                [1.0 - alpha, -2.0 * cos, 1.0 + alpha],
            );
        }
    }

    /// Nyquist'in ötesindeki (0,49·fs ve üstü) frekans: geçirenler sınıra çekilir, çentik, tüm
    /// geçiren ve kazançlı süzgeçler (eşlenmiş tasarım dahil) etkisizdir.
    #[test]
    fn nyquist_otesindeki_frekans_sinira_cekilir_ya_da_etkisiz() {
        let top = MAX_FREQ_RATIO * RATE;
        for f in [0.6 * RATE, 0.9 * RATE, 1.5 * RATE] {
            assert_eq!(
                Biquad::highpass(f, 0.7, RATE),
                Biquad::highpass(top, 0.7, RATE)
            );
            assert_eq!(
                Biquad::bandpass(f, 0.7, RATE),
                Biquad::bandpass(top, 0.7, RATE)
            );
            assert_eq!(Biquad::notch(f, 0.7, RATE), Biquad::IDENTITY);
            assert_eq!(Biquad::allpass(f, 0.7, RATE), Biquad::IDENTITY);
            let peak = Spec {
                kind: Kind::Peaking,
                freq_hz: f,
                gain_db: 6.0,
                q: 1.0,
            };
            assert_eq!(Biquad::matched(&peak, RATE), Biquad::IDENTITY, "{f}");
        }
        // Sınırın altında süzgeç tasarlanır.
        assert_ne!(Biquad::notch(0.48 * RATE, 0.7, RATE), Biquad::IDENTITY);
        assert_ne!(
            Biquad::highpass(0.48 * RATE, 0.7, RATE),
            Biquad::highpass(top, 0.7, RATE)
        );
    }

    /// Kararlılık üçgeni, el hesabı: kutuplar z² + a1·z + a2 = 0'ın kökleri.
    #[test]
    fn kararlilik_ucgeni_el_hesabiyla() {
        let f = |a1: f64, a2: f64| Biquad {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1,
            a2,
        };
        assert!(f(0.0, 0.5).is_stable(), "±j0,707");
        assert!(f(1.5, 0.6).is_stable(), "−0,75 ± j0,194: |z| = 0,775");
        assert!(f(-1.9, 0.95).is_stable(), "0,95 ± j0,22: |z| = 0,975");
        assert!(!f(1.7, 0.6).is_stable(), "−0,5 ve −1,2");
        assert!(!f(0.0, 1.0).is_stable(), "±j: birim çemberde");
        assert!(!f(0.0, -1.0).is_stable(), "±1: birim çemberde");
        assert!(!f(-2.1, 1.2).is_stable(), "|z|² = 1,2");
    }

    /// Pay sıfırlarının en büyük yarıçapı, el hesabı: sıfırlar b0·z² + b1·z + b2 = 0'ın kökleri.
    #[test]
    fn pay_sifirlarinin_yaricapi_el_hesabiyla() {
        let radius = |b0: f64, b1: f64, b2: f64| {
            Biquad {
                b0,
                b1,
                b2,
                a1: 0.0,
                a2: 0.0,
            }
            .max_zero_radius()
        };
        let close = |got: f64, want: f64| assert!((got - want).abs() < 1e-12, "{got} != {want}");
        close(radius(1.0, -2.5, 1.0), 2.0); // 2 ve 0,5
        close(radius(1.0, 3.0, 2.0), 2.0); // −1 ve −2
        close(radius(2.0, -1.0, 0.0), 0.5); // 0,5 ve 0
        close(radius(1.0, 0.0, 0.81), 0.9); // ±j0,9
        assert!(radius(0.0, 1.0, 1.0).is_infinite());
    }

    /// En küçük fazlı pay: birim çemberin dışındaki gerçek sıfır içeri yansır (z → 1/z), kazanç
    /// |z| ile çarpılır; genlik her frekansta aynı kalır. El hesabı: 1 − 2,5 z⁻¹ + z⁻²'nin sıfırları
    /// 2 ve 0,5 → 2·(1 − 0,5 z⁻¹)² = 2 − 2 z⁻¹ + 0,5 z⁻².
    #[test]
    fn en_kucuk_faz_disaridaki_sifiri_yansitir_genlik_ayni() {
        let b = [1.0, -2.5, 1.0];
        let m = min_phase(b);
        assert_eq!(m, [2.0, -2.0, 0.5]);
        let filter = |b: [f64; 3]| Biquad {
            b0: b[0],
            b1: b[1],
            b2: b[2],
            a1: 0.0,
            a2: 0.0,
        };
        for w in [0.0, 0.3, 1.0, 2.0, PI] {
            let (x, y) = (filter(b).response(w).norm(), filter(m).response(w).norm());
            assert!((x - y).abs() < 1e-12, "ω {w}: {x} != {y}");
        }
        // İki sıfır da dışarıda (−2 ve −4): 1 + 6 z⁻¹ + 8 z⁻² → 8·(1 + 0,75 z⁻¹ + 0,125 z⁻²).
        assert_eq!(min_phase([1.0, 6.0, 8.0]), [8.0, 6.0, 1.0]);
        // Sıfırlar içeride (0,7 ve 0,3), karmaşık (±j0,9) ya da b2 = 0: değişmez.
        for (g, w) in min_phase([1.0, -1.0, 0.21]).iter().zip([1.0, -1.0, 0.21]) {
            assert!((g - w).abs() < 1e-15, "{g} != {w}");
        }
        assert_eq!(min_phase([1.0, 0.0, 0.81]), [1.0, 0.0, 0.81]);
        assert_eq!(min_phase([1.0, -3.0, 0.0]), [1.0, -3.0, 0.0]);
    }

    /// Denormal temizleme: 1e-200'den küçük değerler sıfırlanır, gerisi aynen kalır.
    #[test]
    fn denormal_degerler_sifirlanir() {
        let mut state: State = [1e-300, -1e-250];
        flush(&mut state);
        assert_eq!(state, [0.0, 0.0]);
        let mut state: State = [1e-100, -0.5];
        flush(&mut state);
        assert_eq!(state, [1e-100, -0.5]);
    }
}
