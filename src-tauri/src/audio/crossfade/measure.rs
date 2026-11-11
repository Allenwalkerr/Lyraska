//! Geçiş ölçümünün çekirdeği (yol haritası P2, M2 ölçütleri): saf hesaplar. Ölçüm tezgâhı
//! ([`super::bench`]) bunları oynatıcının gerçek yolundan alınan çıktıya uygular; denklemler ve
//! eşikler `docs/dj/OLCUM-PROTOKOLU.md`'de.
//!
//! - Vuruş farkı: iki şarkının vuruşları (çıkış zamanında) örtüşme boyunca bire bir eşlenir
//!   ([`beat_offsets`]).
//! - Bas çakışması: 20–120 Hz bandında karışımın ve iki kaynağın (karışımdaki payları) enerjisi
//!   ([`band_power`], [`windowed_db`], [`bass_overlap`]).
//! - Ses yüksekliği sıçraması: kısa süreli yüksekliğin (EBU R128 "S") geçiş boyunca, geçişten
//!   önceki ve sonraki düzeyi birleştiren doğrudan en büyük sapması ([`loudness_jump`]).
//! - Gerçek tepe ([`true_peak_dbtp`]).
//! - Süreksizlik (tık): kaynağın karışımdaki payı, kaynağın tek başına çalınışından düzgün bir
//!   kazançla elde edilebiliyor mu ([`smooth_gain_residual`]).
//! - Zaman tabanı: iki dalganın arasındaki kayma ([`lag_frames`], [`sample_at`]).

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use serde::Serialize;

use crate::audio::biquad::{Biquad, State};
use crate::audio::loudness::{LoudnessMeter, SHORT_TERM_HOP_SECS, SHORT_TERM_WINDOW_SECS};
use crate::audio::Sample;

/// M2 hedefi: örtüşmedeki vuruş farkının %95'i (ms; ROADMAP).
pub const BEAT_P95_TARGET_MS: f64 = 10.0;
/// M2 hedefi: bas bandında karışım, karışımdaki en yüksek tek kaynaktan en çok bu kadar (dB) fazla.
pub const BASS_OVERLAP_TARGET_DB: f64 = 1.0;
/// M2 hedefi: kısa süreli ses yüksekliğinin geçişteki en büyük sapması (LU).
pub const LOUDNESS_JUMP_TARGET_LU: f64 = 1.0;
/// M2 hedefi: gerçek tepe (dBTP).
pub const TRUE_PEAK_TARGET_DBTP: f64 = -1.0;
/// Bas düzgünlüğü kapısı: bas takasındaki karışımın bas bandının (≤ [`BASS_SMOOTH_HZ`]) en büyük
/// üçüncü farkı, aynı geçişin eşit güçlü karışımınınkinin en çok bu katı olmalı.
pub const BASS_SMOOTH_TARGET_RATIO: f64 = 1.5;
/// Düzgünlük kapısının bas bandının üst sınırı (Hz).
pub const BASS_SMOOTH_HZ: f64 = 500.0;
/// "Tık yok" sınırı (dBFS): düzgün kazançla açıklanamayan en büyük örnek, 16 bitlik bir
/// basamağın (−90,3 dBFS) altında.
pub const CLICK_TARGET_DBFS: f64 = -90.0;

/// Bas bandı (Hz): 4. dereceden Butterworth yüksek ve alçak geçiren.
pub const BASS_LOW_HZ: f64 = 20.0;
pub const BASS_HIGH_HZ: f64 = 120.0;
/// Bas enerjisinin penceresi ve adımı (saniye).
pub const BASS_WINDOW_SECS: f64 = 0.4;
pub const BASS_HOP_SECS: f64 = 0.1;
/// Eşzamanlı bas çakışmasının alt bloğu (saniye): pencere bu bloklara bölünür ve her blokta
/// iki kaynaktan yüksek olan sayılır ([`simultaneous_bass_overlap`]). 50 ms: 50 Hz'in 2,5 dönemi;
/// bas takasının rampasından (60 ms) kısa, bas enerjisini ölçecek kadar uzun.
pub const BASS_BLOCK_SECS: f64 = 0.05;
/// İki kaynağın da bu düzeyin (dB, ortalama kare) altında kaldığı bas pencereleri sayılmaz.
pub const BASS_FLOOR_DB: f64 = -60.0;
/// Düzgün kazanç uydurmasının penceresi (kare): kazanç her pencerede doğrusal sayılır. Pencereler
/// yarım pencere kaydırılarak üst üste biner (sıçrama bir pencerenin sınırına denk gelse de
/// ötekinin ortasında kalır).
pub const RESIDUAL_WINDOW_FRAMES: usize = 32;

/// 4. dereceden Butterworth'un iki ikinci derece bölümünün Q'ları.
const BUTTERWORTH_Q: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_6];

/// Örtüşmedeki vuruş farkları (ms; işaret: gelen − giden).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeatOffsets {
    /// Eşlenen vuruş çifti sayısı.
    pub pairs: usize,
    /// Mutlak farkın en büyüğü ve %95'i (en yakın sıra).
    pub max_ms: f64,
    pub p95_ms: f64,
    /// İlk ve son çiftin işaretli farkı.
    pub first_ms: f64,
    pub last_ms: f64,
    /// İşaretli farkın yayılımı (en büyük − en küçük): germesiz (yalnızca kaydırarak) hizalamanın
    /// gideremeyeceği kayma. Kaydırmayla erişilebilecek en iyi en büyük fark bunun yarısıdır.
    pub spread_ms: f64,
    pub best_shift_max_ms: f64,
    /// İşaretli farkın vuruş başına eğimi (en küçük kareler): iki temponun periyot farkı.
    pub drift_ms_per_beat: f64,
}

/// Örtüşme boyunca iki şarkının vuruş farkı. `outgoing`, `incoming`: vuruşlar (çıkış zamanı,
/// saniye; artan sırada); yalnızca `[from, to]` içindekiler sayılır.
///
/// Eşleme bire birdir (DJ'in vuruşları üst üste koyması gibi): birbirine en yakın iki vuruş
/// çapadır, oradan iki yöne ardışık vuruşlar sırayla eşlenir. Tempolar farklıysa fark çiftten
/// çifte doğrusal büyür (periyot farkı kadar); en yakın komşuya göre ölçmek bu kaymayı yarım
/// periyotta "sarardı".
pub fn beat_offsets(outgoing: &[f64], incoming: &[f64], from: f64, to: f64) -> Option<BeatOffsets> {
    let inside = |beats: &[f64]| -> Vec<f64> {
        beats
            .iter()
            .copied()
            .filter(|t| t.is_finite() && (from..=to).contains(t))
            .collect()
    };
    let (a, b) = (inside(outgoing), inside(incoming));
    let mut anchor: Option<(usize, usize, f64)> = None;
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            let d = (y - x).abs();
            if anchor.is_none_or(|(_, _, best)| d < best) {
                anchor = Some((i, j, d));
            }
        }
    }
    let (i0, j0, _) = anchor?;
    let back = i0.min(j0);
    let forward = (a.len() - i0).min(b.len() - j0);
    let signed: Vec<f64> = (0..back + forward)
        .map(|k| (b[j0 - back + k] - a[i0 - back + k]) * 1000.0)
        .collect();
    let mut magnitudes: Vec<f64> = signed.iter().map(|d| d.abs()).collect();
    magnitudes.sort_by(f64::total_cmp);
    let n = signed.len();
    let rank = ((0.95 * n as f64).ceil() as usize).clamp(1, n) - 1;
    let lowest = signed.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = signed.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let spread = highest - lowest;
    let drift = if n >= 2 {
        let mean_k = (n - 1) as f64 / 2.0;
        let mean_d = signed.iter().sum::<f64>() / n as f64;
        let (mut num, mut den) = (0.0, 0.0);
        for (k, d) in signed.iter().enumerate() {
            num += (k as f64 - mean_k) * (d - mean_d);
            den += (k as f64 - mean_k).powi(2);
        }
        num / den
    } else {
        0.0
    };
    Some(BeatOffsets {
        pairs: n,
        max_ms: magnitudes[n - 1],
        p95_ms: magnitudes[rank],
        first_ms: signed[0],
        last_ms: signed[n - 1],
        spread_ms: spread,
        best_shift_max_ms: spread / 2.0,
        drift_ms_per_beat: drift,
    })
}

/// Kanalları iç içe sesin kare başına bant gücü: her kanal 4. dereceden Butterworth yüksek
/// (`low` Hz) ve alçak (`high` Hz) geçirenden geçer; kanalların karesinin ortalaması.
pub fn band_power(
    samples: &[Sample],
    channels: usize,
    sample_rate: u32,
    low: f64,
    high: f64,
) -> Vec<f64> {
    let channels = channels.max(1);
    let rate = f64::from(sample_rate.max(1));
    let stages: Vec<Biquad> = BUTTERWORTH_Q
        .iter()
        .map(|&q| Biquad::highpass(low, q, rate))
        .chain(
            BUTTERWORTH_Q
                .iter()
                .map(|&q| Biquad::lowpass(high, q, rate)),
        )
        .collect();
    let mut states: Vec<Vec<State>> = vec![vec![[0.0; 2]; stages.len()]; channels];
    samples
        .chunks_exact(channels)
        .map(|frame| {
            let mut sum = 0.0;
            for (&x, state) in frame.iter().zip(states.iter_mut()) {
                let y = stages
                    .iter()
                    .zip(state.iter_mut())
                    .fold(x, |v, (stage, s)| stage.process(s, v));
                sum += y * y;
            }
            sum / channels as f64
        })
        .collect()
}

/// Kare başına gücün pencere ortalaması (dB): `i`. değer `[i·hop, i·hop + window)` karesi.
pub fn windowed_db(power: &[f64], window: usize, hop: usize) -> Vec<f64> {
    let (window, hop) = (window.max(1), hop.max(1));
    if power.len() < window {
        return Vec::new();
    }
    (0..=(power.len() - window) / hop)
        .map(|i| {
            let slice = &power[i * hop..i * hop + window];
            db(slice.iter().sum::<f64>() / window as f64)
        })
        .collect()
}

/// Güç oranını dB'ye çevirir (0 → −∞ yerine −300).
fn db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

/// Genliği dBFS'e çevirir (0 → −240).
pub fn dbfs(amplitude: f64) -> f64 {
    20.0 * amplitude.abs().max(1e-12).log10()
}

/// Bas çakışması: karışımın bas enerjisi, karışımdaki iki kaynaktan yüksek olanın ne kadar
/// üstünde (dB). İlintisiz iki eşit bas en çok +3 dB, aynı fazda iki eşit bas +6 dB; bas takası
/// (aynı anda tek bas) ≈ 0 dB.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BassOverlap {
    /// Sayılan pencere sayısı.
    pub windows: usize,
    /// En kötü pencerede karışım − en yüksek tek kaynak (dB).
    pub worst_db: f64,
    /// En kötü pencerenin başı (örtüşmenin başından, saniye) ve oradaki enerjiler (dB).
    pub worst_at_secs: f64,
    pub mix_db: f64,
    pub outgoing_db: f64,
    pub incoming_db: f64,
}

/// Aynı pencerelerdeki bas enerjilerinden (dB; [`windowed_db`]) bas çakışması. Yalnızca
/// `windows` aralığındaki pencereler ve iki kaynaktan en az biri [`BASS_FLOOR_DB`]'nin
/// üstündeyken sayılır. `hop_secs`: pencere adımı (raporda zaman için).
pub fn bass_overlap(
    mix: &[f64],
    outgoing: &[f64],
    incoming: &[f64],
    windows: std::ops::Range<usize>,
    hop_secs: f64,
) -> Option<BassOverlap> {
    let first = windows.start;
    let mut worst: Option<BassOverlap> = None;
    let mut counted = 0;
    for i in windows {
        let (Some(&m), Some(&o), Some(&g)) = (mix.get(i), outgoing.get(i), incoming.get(i)) else {
            break;
        };
        let loudest = o.max(g);
        if loudest < BASS_FLOOR_DB {
            continue;
        }
        counted += 1;
        let excess = m - loudest;
        if worst.as_ref().is_none_or(|w| excess > w.worst_db) {
            worst = Some(BassOverlap {
                windows: 0,
                worst_db: excess,
                worst_at_secs: (i - first) as f64 * hop_secs,
                mix_db: m,
                outgoing_db: o,
                incoming_db: g,
            });
        }
    }
    worst.map(|w| BassOverlap {
        windows: counted,
        ..w
    })
}

/// Karışım çıkışının bas bandında (≤ [`BASS_SMOOTH_HZ`], 4. derece Butterworth, kanal ortalaması)
/// en büyük üçüncü fark. Düzgün bas sinyalinde çok küçüktür, ani sıçramada (rampasız kazanç,
/// atlanan örnek) büyür. Süzgeçten bağımsızdır: kazancı ya da süzgeci bilmez, yalnızca çıkışa bakar.
pub fn bass_third_difference(samples: &[Sample], channels: usize, sample_rate: u32) -> f64 {
    let rate = f64::from(sample_rate.max(1));
    let stages: Vec<Biquad> = BUTTERWORTH_Q
        .iter()
        .map(|&q| Biquad::lowpass(BASS_SMOOTH_HZ, q, rate))
        .collect();
    let mut states = vec![[0.0; 2]; stages.len()];
    let low: Vec<f64> = mono(samples, channels)
        .into_iter()
        .map(|x| {
            stages
                .iter()
                .zip(states.iter_mut())
                .fold(x, |v, (stage, s)| stage.process(s, v))
        })
        .collect();
    // Süzgecin soğuk açılış geçici durumu sayılmasın (ilk 0,5 sn @ 48 kHz).
    low.windows(4)
        .skip(24_000)
        .map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs())
        .fold(0.0, f64::max)
}

/// Eşzamanlı bas çakışması: [`bass_overlap`] karışımı pencere ortalamasındaki en yüksek tek
/// kaynakla karşılaştırır; bas takasında giden ve gelenin basları **art arda** (aynı anda değil)
/// geldiği için, takasın ortasındaki pencerede ikisinin yarım pencerelik enerjisi toplanır ve
/// karışım tek kaynağın +3 dB'sine çıkar (aynı anda iki bas yokken). Burada pencere `block`
/// karelik alt bloklara bölünür ve paydada her bloğun **o bloktaki en yüksek tek kaynağı**
/// ortalanır: art arda gelen kaynaklar bloklarda ayrılır (0 dB), aynı anda gelenler ayrılmaz
/// (ilintisiz eşit iki bas +3 dB, eş fazlı +6 dB). Girdiler kare başına bant güçleridir
/// ([`band_power`]); `windows` pencere sırasıdır (başlangıç `i · hop`).
pub fn simultaneous_bass_overlap(
    mix: &[f64],
    outgoing: &[f64],
    incoming: &[f64],
    (window, hop, block): (usize, usize, usize),
    windows: std::ops::Range<usize>,
    hop_secs: f64,
) -> Option<BassOverlap> {
    let (window, hop, block) = (window.max(1), hop.max(1), block.clamp(1, window.max(1)));
    let first = windows.start;
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    let mut worst: Option<BassOverlap> = None;
    let mut counted = 0;
    for i in windows {
        let (from, to) = (i * hop, i * hop + window);
        if to > mix.len() || to > outgoing.len() || to > incoming.len() {
            break;
        }
        let (m, o, g) = (&mix[from..to], &outgoing[from..to], &incoming[from..to]);
        let (mean_o, mean_g) = (db(mean(o)), db(mean(g)));
        if mean_o.max(mean_g) < BASS_FLOOR_DB {
            continue;
        }
        counted += 1;
        let loudest: f64 = o
            .chunks(block)
            .zip(g.chunks(block))
            .map(|(o, g)| mean(o).max(mean(g)) * o.len() as f64)
            .sum::<f64>()
            / window as f64;
        let excess = db(mean(m)) - db(loudest);
        if worst.as_ref().is_none_or(|w| excess > w.worst_db) {
            worst = Some(BassOverlap {
                windows: 0,
                worst_db: excess,
                worst_at_secs: (i - first) as f64 * hop_secs,
                mix_db: db(mean(m)),
                outgoing_db: mean_o,
                incoming_db: mean_g,
            });
        }
    }
    worst.map(|w| BassOverlap {
        windows: counted,
        ..w
    })
}

/// Geçiş boyunca kısa süreli ses yüksekliği (LUFS, LU).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessJump {
    /// Geçişin başında biten (yalnızca giden) ve geçişin sonundan 3 sn sonra biten (yalnızca
    /// gelen) pencerenin yüksekliği.
    pub before_lufs: f64,
    pub after_lufs: f64,
    /// Aradaki pencerelerin en küçüğü ve en büyüğü.
    pub min_lufs: f64,
    pub max_lufs: f64,
    /// Pencerelerin, `before`'dan `after`'a giden doğrudan en büyük sapması (LU): geçişin
    /// getirdiği tümsek ya da çukur. İki şarkının düzey farkı (`after − before`) sayılmaz.
    pub max_deviation_lu: f64,
}

/// Kısa süreli yükseklik dizisinden ([`crate::audio::loudness::short_term_loudness`]; dizi
/// sesin başında başlar) geçişin `[from, to]` (saniye) sıçraması: penceresi geçişle kesişen
/// her pencere (bitişi `from` ile `to + 3 sn` arası) sayılır. Uçlardaki pencere yoksa `None`.
pub fn loudness_jump(series: &[f64], from: f64, to: f64) -> Option<LoudnessJump> {
    let end_of = |i: usize| SHORT_TERM_WINDOW_SECS + i as f64 * SHORT_TERM_HOP_SECS;
    let index = |secs: f64| (secs - SHORT_TERM_WINDOW_SECS) / SHORT_TERM_HOP_SECS;
    let first = (index(from) - 1e-9).max(0.0).ceil() as usize;
    let last = (index(to + SHORT_TERM_WINDOW_SECS) + 1e-9).floor();
    // Dizi geçişten 3 sn sonrasına yetmiyorsa "sonra" penceresi geçişin içinde kalır ve sıçrama
    // küçük çıkar: kırpılmaz, ölçüm yok.
    // Dizi geçişten 3 sn sonrasına yetmiyorsa "sonra" penceresi geçişin içinde kalır ve sıçrama
    // küçük çıkar: kırpılmaz, ölçüm yok.
    if last < 0.0 || last >= series.len() as f64 {
        return None;
    }
    let last = last as usize;
    if last <= first || end_of(first) > from + SHORT_TERM_HOP_SECS {
        return None;
    }
    let (before, after) = (series[first], series[last]);
    if !before.is_finite() || !after.is_finite() {
        return None;
    }
    let (mut min, mut max, mut deviation) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
    for (i, &value) in series.iter().enumerate().take(last + 1).skip(first) {
        if !value.is_finite() {
            continue;
        }
        let line = before + (after - before) * (i - first) as f64 / (last - first) as f64;
        min = min.min(value);
        max = max.max(value);
        deviation = deviation.max((value - line).abs());
    }
    Some(LoudnessJump {
        before_lufs: before,
        after_lufs: after,
        min_lufs: min,
        max_lufs: max,
        max_deviation_lu: deviation,
    })
}

/// Gerçek tepe (dBTP; BS.1770, `loudness::LoudnessMeter` ile aynı); sessizlikte `None`.
pub fn true_peak_dbtp(samples: &[Sample], channels: usize, sample_rate: u32) -> Option<f64> {
    let channels = channels.max(1);
    let mut meter = LoudnessMeter::new(sample_rate, channels);
    samples.chunks_exact(channels).for_each(|f| meter.add(f));
    meter.finish().map(|l| l.true_peak_dbtp)
}

/// `signal`'ın `reference`'tan düzgün bir kazançla elde edilemeyen en büyük örneği (mutlak).
/// İkisi aynı uzunlukta, kanalları iç içe. Her [`RESIDUAL_WINDOW_FRAMES`] karelik pencerede kazanç
/// doğrusal (`a + b·u`, bütün kanallara aynı) sayılır ve en küçük kareler ile uydurulur; geriye
/// kalan fark atlanan, yinelenen ya da kaymış örneği, kazançtaki ani sıçramayı yakalar (geçişin
/// eşit güçlü eğrisi, eşitlemenin oran değişimi ve açılışın doğrusal geçişi pencere içinde
/// doğrusaldır). Pencereler yarım pencere kaydırılır (üst üste biner). Kaynağı sessiz pencerede
/// `signal`'ın kendisi kalır.
pub fn smooth_gain_residual(
    signal: &[Sample],
    reference: &[Sample],
    channels: usize,
    window: usize,
) -> f64 {
    let channels = channels.max(1);
    let len = signal.len().min(reference.len()) / channels;
    let window = window.max(2);
    let hop = (window / 2).max(1);
    let mut worst = 0.0f64;
    let mut start = 0;
    while start < len {
        let end = (start + window).min(len);
        let center = (start + end - 1) as f64 / 2.0;
        let (mut sxx, mut sux, mut suu, mut sxy, mut suy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for n in start..end {
            let u = n as f64 - center;
            for c in 0..channels {
                let (x, y) = (reference[n * channels + c], signal[n * channels + c]);
                sxx += x * x;
                sux += u * x * x;
                suu += u * u * x * x;
                sxy += x * y;
                suy += u * x * y;
            }
        }
        let det = sxx * suu - sux * sux;
        let (a, b) = if sxx <= 1e-24 {
            (0.0, 0.0)
        } else if det <= 1e-12 * sxx * suu {
            (sxy / sxx, 0.0)
        } else {
            ((sxy * suu - suy * sux) / det, (sxx * suy - sux * sxy) / det)
        };
        for n in start..end {
            let gain = a + b * (n as f64 - center);
            for c in 0..channels {
                let i = n * channels + c;
                worst = worst.max((signal[i] - gain * reference[i]).abs());
            }
        }
        if end >= len {
            break;
        }
        start += hop;
    }
    worst
}

/// Kanalları iç içe sesin tek kanala indirgenmiş hâli (kanalların ortalaması).
pub fn mono(samples: &[Sample], channels: usize) -> Vec<Sample> {
    let channels = channels.max(1);
    samples
        .chunks_exact(channels)
        .map(|f| f.iter().sum::<f64>() / channels as f64)
        .collect()
}

/// `samples`'ın kesirli `position` örneğindeki değeri (dört noktalı Hermite / Catmull-Rom; ara
/// değer sıfır fazlıdır, kayma eklemez). Dizinin dışı 0.
pub fn sample_at(samples: &[Sample], position: f64) -> Sample {
    if !position.is_finite() {
        return 0.0;
    }
    let base = position.floor();
    let t = position - base;
    let at = |k: f64| {
        let i = base + k;
        if i < 0.0 || i >= samples.len() as f64 {
            0.0
        } else {
            samples[i as usize]
        }
    };
    let (p0, p1, p2, p3) = (at(-1.0), at(0.0), at(1.0), at(2.0));
    p1 + 0.5
        * t
        * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
}

/// İki dalganın arasındaki kayma.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lag {
    /// `signal[n] ≈ reference[n − frames]` (kesirli; pozitif: `signal` geride).
    pub frames: f64,
    /// Tepedeki normalize ilinti (1: aynı biçim).
    pub correlation: f64,
}

/// `signal`'ın `reference`'a göre kayması: `±max_lag` kare içinde çapraz ilintinin tepesi (FFT
/// ile), komşularına uydurulan parabolle kesirli. İkisi tek kanal, aynı hızda. Biri sessizse
/// `None`.
pub fn lag_frames(signal: &[Sample], reference: &[Sample], max_lag: usize) -> Option<Lag> {
    let n = signal.len().min(reference.len());
    let energy = |x: &[Sample]| x[..n].iter().map(|v| v * v).sum::<f64>();
    let (es, er) = (energy(signal), energy(reference));
    if n == 0 || es <= 0.0 || er <= 0.0 {
        return None;
    }
    let size = (2 * n).next_power_of_two();
    let mut planner = FftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(size);
    let inverse = planner.plan_fft_inverse(size);
    let spectrum = |x: &[Sample]| {
        let mut buffer: Vec<Complex<f64>> = x[..n].iter().map(|&v| Complex::new(v, 0.0)).collect();
        buffer.resize(size, Complex::new(0.0, 0.0));
        forward.process(&mut buffer);
        buffer
    };
    let (s, r) = (spectrum(signal), spectrum(reference));
    let mut cross: Vec<Complex<f64>> = s.iter().zip(&r).map(|(a, b)| a * b.conj()).collect();
    inverse.process(&mut cross);
    let max_lag = max_lag.min(n - 1) as i64;
    let value = |lag: i64| cross[lag.rem_euclid(size as i64) as usize].re / size as f64;
    let best = (-max_lag..=max_lag).max_by(|&x, &y| value(x).total_cmp(&value(y)))?;
    let peak = value(best);
    let offset = if best > -max_lag && best < max_lag {
        let (left, right) = (value(best - 1), value(best + 1));
        let curve = left - 2.0 * peak + right;
        if curve < 0.0 {
            0.5 * (left - right) / curve
        } else {
            0.0
        }
    } else {
        0.0
    };
    Some(Lag {
        frames: best as f64 + offset,
        correlation: peak / (es * er).sqrt(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn vuruslar_bire_bir_eslenir_fark_dogrusal_buyur() {
        // Giden 120 BPM (0,5 sn), gelen 124 BPM (60/124 sn); gelenin ilk vuruşu gidenin
        // ilkinden 30 ms sonra. Bire bir eşlemede fark her çiftte periyot farkı kadar azalır.
        let a: Vec<f64> = (0..10).map(|k| 10.0 + 0.5 * k as f64).collect();
        let period = 60.0 / 124.0;
        let b: Vec<f64> = (0..10).map(|k| 10.03 + period * k as f64).collect();
        let r = beat_offsets(&a, &b, 10.0, 14.6).unwrap();
        let step = (period - 0.5) * 1000.0; // −16,13 ms
                                            // [10, 14,6]: gidenin 10, gelenin 10 vuruşu (sonuncusu 14,385). Çapa 3. çift
                                            // (30 − 2·16,13 = −2,26 ms); eşleme oradan iki yöne, bütün çiftler.
        assert_eq!(r.pairs, 10);
        assert!((r.first_ms - 30.0).abs() < 1e-9);
        assert!((r.last_ms - (30.0 + 9.0 * step)).abs() < 1e-9);
        assert!((r.max_ms - (30.0 + 9.0 * step).abs()).abs() < 1e-9);
        assert!((r.drift_ms_per_beat - step).abs() < 1e-9);
        assert!((r.spread_ms - 9.0 * step.abs()).abs() < 1e-9);
        assert!((r.best_shift_max_ms - 4.5 * step.abs()).abs() < 1e-9);
        // %95, 10 çiftte en yakın sıra: 10. (en büyük).
        assert_eq!(r.p95_ms, r.max_ms);
        // Pencere dışı vuruşlar sayılmaz; biri boşsa ölçüm yok.
        let r = beat_offsets(&a, &b, 11.9, 13.1).unwrap();
        assert_eq!(r.pairs, 3);
        assert!(beat_offsets(&a, &[], 10.0, 14.0).is_none());
        // Aynı tempoda sabit fark: kayma ve yayılım 0, %95 sabit farkın kendisi.
        let c: Vec<f64> = a.iter().map(|t| t - 0.004).collect();
        let r = beat_offsets(&a, &c, 0.0, 100.0).unwrap();
        assert_eq!(r.pairs, 10);
        assert!((r.p95_ms - 4.0).abs() < 1e-9 && r.spread_ms.abs() < 1e-9);
    }

    #[test]
    fn capa_en_yakin_cift_iki_yone_eslenir() {
        // Gelen bir vuruş eksik başlıyor: çapa (2. giden, 1. gelen), eşleme ondan iki yöne.
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [2.001, 3.003, 4.005];
        let r = beat_offsets(&a, &b, 0.0, 10.0).unwrap();
        assert_eq!(r.pairs, 3);
        assert!((r.first_ms - 1.0).abs() < 1e-9 && (r.last_ms - 5.0).abs() < 1e-9);
        assert!((r.p95_ms - 5.0).abs() < 1e-9);
    }

    fn tone(freq: f64, rate: u32, secs: f64, amp: f64) -> Vec<f64> {
        (0..(secs * f64::from(rate)) as usize)
            .flat_map(|n| {
                let v = amp * (2.0 * PI * freq * n as f64 / f64::from(rate)).sin();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn bas_bandi_bas_tonunu_gecirir_ustunu_keser() {
        let rate = 48_000;
        let level = |freq: f64| {
            let p = band_power(
                &tone(freq, rate, 1.0, 1.0),
                2,
                rate,
                BASS_LOW_HZ,
                BASS_HIGH_HZ,
            );
            // Süzgeç oturduktan sonraki yarım saniye; tam ölçekli sinüsün gücü 0,5 (−3 dB).
            db(p[24_000..].iter().sum::<f64>() / 24_000.0) + 3.01
        };
        assert!(level(55.0).abs() < 0.3, "{}", level(55.0));
        assert!(level(82.0).abs() < 0.3);
        // Kesim frekanslarında −3 dB (Butterworth).
        assert!((level(120.0) + 3.0).abs() < 0.4, "{}", level(120.0));
        assert!(level(1_000.0) < -70.0, "{}", level(1_000.0));
        assert!(level(8.0) < -25.0, "{}", level(8.0));
        let windows = windowed_db(&[1.0; 10], 4, 3);
        assert_eq!(windows.len(), 3);
        assert!(windows.iter().all(|v| v.abs() < 1e-12));
    }

    /// Bas takası: ilk yarıda yalnızca giden, ikinci yarıda yalnızca gelen. Eski ölçü (pencere
    /// ortalaması) takasın ortasındaki pencerede +3 dB der; eşzamanlı ölçü 0 dB der. Aynı anda iki
    /// bas varsa eşzamanlı ölçü de +3 dB der.
    #[test]
    fn esazamanli_bas_olcusu_art_arda_gelen_baslari_cakisma_saymaz() {
        let rate = 48_000u32;
        let secs = 8.0;
        let a = tone(55.0, rate, secs, 0.3);
        let b = tone(82.0, rate, secs, 0.3);
        let half = a.len() / 2;
        // Takas: giden ilk yarıda, gelen ikinci yarıda (keskin).
        let out: Vec<f64> = a
            .iter()
            .enumerate()
            .map(|(i, x)| if i < half { *x } else { 0.0 })
            .collect();
        let inc: Vec<f64> = b
            .iter()
            .enumerate()
            .map(|(i, x)| if i < half { 0.0 } else { *x })
            .collect();
        let mix: Vec<f64> = out.iter().zip(&inc).map(|(x, y)| x + y).collect();
        let sizes = (
            (BASS_WINDOW_SECS * 48_000.0) as usize,
            (BASS_HOP_SECS * 48_000.0) as usize,
            (BASS_BLOCK_SECS * 48_000.0) as usize,
        );
        let power = |x: &[f64]| band_power(x, 2, rate, BASS_LOW_HZ, BASS_HIGH_HZ);
        let (pm, po, pg) = (power(&mix), power(&out), power(&inc));
        let windows = 5..((pm.len() - sizes.0) / sizes.1 - 5);
        let old = bass_overlap(
            &windowed_db(&pm, sizes.0, sizes.1),
            &windowed_db(&po, sizes.0, sizes.1),
            &windowed_db(&pg, sizes.0, sizes.1),
            windows.clone(),
            BASS_HOP_SECS,
        )
        .unwrap();
        assert!(
            old.worst_db > 2.5,
            "eski ölçü takası çakışma sayar: {old:?}"
        );
        let new = simultaneous_bass_overlap(&pm, &po, &pg, sizes, windows.clone(), BASS_HOP_SECS)
            .unwrap();
        assert!(new.worst_db < 0.3, "{new:?}");
        // Aynı anda iki bas: eşzamanlı ölçü de +3 dB (kuramda 55 ve 82 Hz ilintisiz).
        let both: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
        let (pb, pa, pc) = (power(&both), power(&a), power(&b));
        let simultaneous =
            simultaneous_bass_overlap(&pb, &pa, &pc, sizes, windows, BASS_HOP_SECS).unwrap();
        assert!(
            (simultaneous.worst_db - 3.0).abs() < 0.4,
            "{simultaneous:?}"
        );
    }

    /// Dönüşümlü baslar: giden ve gelenin kick'leri sırayla gelir (`offset` kadar kayık).
    /// 250 ms kayıkta (kick 80 ms sönümlü) art arda sayılır; 20 ms kayık (flam) aynı bloğa düşer
    /// ve çakışma olarak yakalanır. Bloğun sınırı: 50 ms'den kısa kayık çakışma, uzunu değil.
    #[test]
    fn esazamanli_bas_olcusu_donusumlu_kicklerde_bloklara_gore_ayirir() {
        let rate = 48_000u32;
        let kick = |offset_secs: f64| -> (Vec<f64>, Vec<f64>) {
            let frames = (8.0 * f64::from(rate)) as usize;
            let (mut a, mut b) = (vec![0.0; frames * 2], vec![0.0; frames * 2]);
            for beat in 0..16 {
                for (target, shift) in [(&mut a, 0.0), (&mut b, offset_secs)] {
                    let start = ((f64::from(beat) * 0.5 + shift) * f64::from(rate)) as usize;
                    for n in 0..(0.4 * f64::from(rate)) as usize {
                        let t = n as f64 / f64::from(rate);
                        let v = 0.5 * (-t / 0.08).exp() * (2.0 * PI * 60.0 * t).sin();
                        if let Some(slot) = target.get_mut((start + n) * 2) {
                            *slot = v;
                            target[(start + n) * 2 + 1] = v;
                        }
                    }
                }
            }
            (a, b)
        };
        let sizes = (
            (BASS_WINDOW_SECS * 48_000.0) as usize,
            (BASS_HOP_SECS * 48_000.0) as usize,
            (BASS_BLOCK_SECS * 48_000.0) as usize,
        );
        let worst = |offset: f64| {
            let (a, b) = kick(offset);
            let mix: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
            let power = |x: &[f64]| band_power(x, 2, rate, BASS_LOW_HZ, BASS_HIGH_HZ);
            let (pm, pa, pb) = (power(&mix), power(&a), power(&b));
            let windows = 5..((pm.len() - sizes.0) / sizes.1 - 5);
            simultaneous_bass_overlap(&pm, &pa, &pb, sizes, windows, BASS_HOP_SECS)
                .unwrap()
                .worst_db
        };
        let (alternating, flam) = (worst(0.25), worst(0.02));
        eprintln!("dönüşümlü 250 ms kayık: {alternating:.2} dB, flam 20 ms: {flam:.2} dB");
        assert!(alternating < 0.5, "{alternating}");
        assert!(flam > 2.0, "{flam}");
    }

    #[test]
    fn ilintisiz_iki_esit_bas_uc_db_cakisir() {
        // Eşit güçte, farklı frekansta iki bas: karışım tek kaynaktan +3,01 dB.
        let rate = 48_000;
        let a = tone(55.0, rate, 2.0, 0.3);
        let b = tone(82.0, rate, 2.0, 0.3);
        let mix: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
        let window = (BASS_WINDOW_SECS * 48_000.0) as usize;
        let hop = (BASS_HOP_SECS * 48_000.0) as usize;
        let series = |x: &[f64]| {
            windowed_db(
                &band_power(x, 2, rate, BASS_LOW_HZ, BASS_HIGH_HZ),
                window,
                hop,
            )
        };
        let (m, o, g) = (series(&mix), series(&a), series(&b));
        let r = bass_overlap(&m, &o, &g, 5..m.len(), BASS_HOP_SECS).unwrap();
        assert_eq!(r.windows, m.len() - 5);
        // 400 ms'de 27 Hz'lik fark tam dönmez: çapraz terim ±0,15 dB'ye kadar.
        assert!((r.worst_db - 3.01).abs() < 0.2, "{}", r.worst_db);
        // Aynı fazda aynı bas: +6,02 dB. Tek bas (takas): 0 dB.
        let same: Vec<f64> = a.iter().map(|x| 2.0 * x).collect();
        let r = bass_overlap(&series(&same), &o, &o, 5..m.len(), BASS_HOP_SECS).unwrap();
        assert!((r.worst_db - 6.02).abs() < 0.05);
        let silent = vec![0.0; a.len()];
        let r = bass_overlap(&o, &o, &series(&silent), 5..m.len(), BASS_HOP_SECS).unwrap();
        assert!(r.worst_db.abs() < 1e-9);
        // İki kaynak da sessizse pencere sayılmaz.
        let quiet = series(&silent);
        assert!(bass_overlap(&quiet, &quiet, &quiet, 0..quiet.len(), BASS_HOP_SECS).is_none());
    }

    #[test]
    fn yukseklik_sicramasi_dogrudan_sapma() {
        // Pencere bitişleri 3,0; 3,1; … sn. Geçiş [5, 7]: sayılan pencereler bitişi 5 ile 10 sn
        // arası (20…70). Önce −14, sonra −20; arada doğrusal, 45. pencerede +2 LU tümsek.
        let series: Vec<f64> = (0..100)
            .map(|i| {
                let base = if i <= 20 {
                    -14.0
                } else if i >= 70 {
                    -20.0
                } else {
                    -14.0 - 6.0 * f64::from(i - 20) / 50.0
                };
                base + if i == 45 { 2.0 } else { 0.0 }
            })
            .collect();
        let r = loudness_jump(&series, 5.0, 7.0).unwrap();
        assert_eq!(r.before_lufs, -14.0);
        assert_eq!(r.after_lufs, -20.0);
        assert!((r.max_deviation_lu - 2.0).abs() < 1e-9);
        assert!((r.max_lufs + 14.0).abs() < 1e-9 && (r.min_lufs + 20.0).abs() < 1e-9);
        // Geçişten önce 3 sn yoksa ya da dizi geçişten 3 sn sonrasına yetmiyorsa ölçüm yok
        // (dizi kırpılıp "sonra" penceresi geçişin içine çekilmez: sıçrama küçük çıkardı).
        assert!(loudness_jump(&series, 2.0, 4.0).is_none());
        assert!(loudness_jump(&series[..30], 5.0, 7.0).is_none());
        assert!(loudness_jump(&series[..20], 5.0, 7.0).is_none());
        // Son pencere tam yetiyorsa (indeks 70) ölçüm var.
        assert!(loudness_jump(&series[..71], 5.0, 7.0).is_some());
        assert!(loudness_jump(&series[..70], 5.0, 7.0).is_none());
    }

    #[test]
    fn duzgun_kazanc_artigi_atlanan_ornegi_yakalar() {
        let rate = 48_000;
        let reference = tone(55.0, rate, 0.5, 0.3);
        // Eşit güçlü iniş: pencere içinde doğrusal sayılır, artık yok denecek kadar küçük.
        let len = reference.len() / 2;
        let faded: Vec<f64> = reference
            .iter()
            .enumerate()
            .map(|(i, v)| v * (((i / 2) as f64 + 0.5) / len as f64 * PI / 2.0).cos())
            .collect();
        let r = smooth_gain_residual(&faded, &reference, 2, RESIDUAL_WINDOW_FRAMES);
        assert!(dbfs(r) < -120.0, "{}", dbfs(r));
        // Kazançta ani 1 dB sıçrama: yakalanır.
        let mut step = faded.clone();
        step.iter_mut().skip(2 * 10_005).for_each(|v| *v *= 1.122);
        let r = smooth_gain_residual(&step, &reference, 2, RESIDUAL_WINDOW_FRAMES);
        assert!(dbfs(r) > -70.0, "{}", dbfs(r));
        // Sıçrama tam pencere sınırında (kare 10 016 = 313 · 32): ayrık pencerelerde her iki
        // yan da sabit kazançla uyar ve kaçardı; yarım kaydırmalı pencereler yakalar.
        assert_eq!(10_016 % RESIDUAL_WINDOW_FRAMES, 0);
        let mut edge = faded.clone();
        edge.iter_mut().skip(2 * 10_016).for_each(|v| *v *= 1.122);
        let r = smooth_gain_residual(&edge, &reference, 2, RESIDUAL_WINDOW_FRAMES);
        assert!(dbfs(r) > -70.0, "{}", dbfs(r));
        // Bir kare atlanmış: sıfır geçişlerinde örnekler arası fark (55 Hz'te ~2·10⁻³) kalır.
        // Düzgün sinüste kayma tepelerde kazançla kısmen açıklanır; kaymayı asıl `lag_frames`
        // ölçer.
        let mut dropped = faded.clone();
        dropped.drain(2 * 10_000..2 * 10_001);
        dropped.extend([0.0, 0.0]);
        let r = smooth_gain_residual(&dropped, &reference, 2, RESIDUAL_WINDOW_FRAMES);
        assert!(dbfs(r) > -70.0, "{}", dbfs(r));
        // Kaynak sessizken sinyalin kendisi.
        let r = smooth_gain_residual(&[0.0, 0.25], &[0.0, 0.0], 1, 32);
        assert_eq!(r, 0.25);
    }

    #[test]
    fn kayma_kesirli_ve_isaretli_bulunur() {
        // Tohumlu gürültü; sinyal 7 kare geride.
        let mut state = 12_345u64;
        let noise: Vec<f64> = (0..4_000)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (state >> 11) as f64 / (1u64 << 53) as f64 - 0.5
            })
            .collect();
        let delayed: Vec<f64> = (0..4_000)
            .map(|n| if n >= 7 { noise[n - 7] } else { 0.0 })
            .collect();
        let lag = lag_frames(&delayed, &noise, 50).unwrap();
        assert!((lag.frames - 7.0).abs() < 0.05, "{:?}", lag);
        assert!(lag.correlation > 0.99);
        let lag = lag_frames(&noise, &delayed, 50).unwrap();
        assert!((lag.frames + 7.0).abs() < 0.05);
        // Kesirli: düşük frekanslı sinüste 0,3 kare kayma.
        let wave = |shift: f64| -> Vec<f64> {
            (0..4_000)
                .map(|n| (2.0 * PI * 0.01 * (n as f64 - shift)).sin())
                .collect()
        };
        let lag = lag_frames(&wave(0.3), &wave(0.0), 20).unwrap();
        assert!((lag.frames - 0.3).abs() < 0.02, "{:?}", lag);
        assert!(lag_frames(&[0.0; 10], &noise[..10], 3).is_none());
    }

    #[test]
    fn ara_deger_dogrusal_ve_kubik_seyi_tam_verir() {
        let linear: Vec<f64> = (0..10).map(|i| 2.0 * i as f64 + 1.0).collect();
        assert!((sample_at(&linear, 3.25) - 7.5).abs() < 1e-12);
        assert_eq!(sample_at(&linear, 4.0), 9.0);
        assert_eq!(sample_at(&linear, -3.0), 0.0);
        assert_eq!(sample_at(&linear, 20.0), 0.0);
        assert_eq!(sample_at(&linear, f64::NAN), 0.0);
        // Düşük frekanslı sinüste ara değer hatası küçük.
        let wave: Vec<f64> = (0..100).map(|n| (0.05 * n as f64).sin()).collect();
        assert!((sample_at(&wave, 40.5) - (0.05 * 40.5f64).sin()).abs() < 1e-5);
        assert_eq!(mono(&[1.0, 3.0, -1.0, 1.0], 2), vec![2.0, 0.0]);
    }

    #[test]
    fn gercek_tepe_olculur() {
        let peak = true_peak_dbtp(&tone(997.0, 48_000, 1.0, 0.5), 2, 48_000).unwrap();
        assert!((peak - dbfs(0.5)).abs() < 0.1, "{peak}");
        assert!(true_peak_dbtp(&[0.0; 960], 2, 48_000).is_none());
    }
}
