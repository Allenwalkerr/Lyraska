//! Görsel Yönetmen: şarkıyı önceden bilen koreografi.
//!
//! Analiz bitince şarkı haritasından (vuruşlar, ölçü başları, bölümler,
//! droplar) ve spektrumdan bir koreografi kurulur. Görseller her karede o anın
//! "yönetmen notunu" ([`DirectorFrame`]) alır; üç katmandır:
//!
//! - **Atmosfer** (yavaş): bölüm, bölümün etiketi (aynı nakarat aynı tema),
//!   ruh hâli (bölüm enerjisi), sıcaklık (sakin kısım soğuk, yüksek kısım sıcak).
//! - **Ritim** (vuruşla): vuruş ve ölçü başı nabzı; **beklenti** (droptan önceki
//!   ölçülerde yavaşça yükselen gerilim) ve **boşalma** (drop anında başlayıp
//!   sönen açılım). Program dropun yerini önceden bildiği için beklentiyi
//!   kurabilir; gerçek zamanlı görselleştiriciler bunu yapamaz.
//! - **Doku** (orta hız): ayrıntı (tiz bantların canlılığı) ve hareket (vuruş
//!   yoğunluğu).
//!
//! **Ölçü güveni:** şarkı haritasının ölçüsü belirsizse ([`SongMap::bars_confident`]) ölçü başı
//! vurgusu yapılmaz; güvenli moddaki seyrek nabız da ölçü başlarından değil vuruşlardan gelir.
//!
//! **Nabız hızı:** Varsayılan modda her vuruş bir nabızdır (sınır yok; proje sahibinin kararı,
//! 24 Ekim 2026; ilk açılışta ışığa duyarlılık uyarısı gösterilir). Epilepsi güvenli modunda
//! nabız olayları arasında en az [`SAFE_PULSE_INTERVAL`] saniye vardır (saniyede en fazla 1) ve
//! ölçü başı vurgusu yoktur. Güvenli moddaki seyreltme sabit adımlıdır ([`stride`]): eşiğe yakın
//! tempoda vuruş titreşimi deseni bozmaz. Diğer bütün değerler yumuşak değişir. Güvenli modda
//! sahneler parlaklığı yalnızca bu değerlerden türetir ve kendi parlama testlerini taşır.
//!
//! **Davul** ("Davul paketi" kuruluysa ve şarkının davul parçası hesaplandıysa; plan
//! `docs/arastirma/davul-olcum/PAKET-SONUC.md` §6): davul nabzın **zamanını** değiştirmez, yalnızca
//! **türünü** seçer ([`DrumKind`]): nabız anının ±[`DRUM_WINDOW`] içinde bas davul varsa "bas davul",
//! yoksa trampet varsa "trampet", yoksa "yok". Varsayılan modda her nabız ayrı davul olayıdır ve
//! `drum_pulse` = `pulse` × vuruşun gücü; güvenli modda yalnızca seçilen güvenli nabzın türü
//! belirlenir ve `drum_pulse` `pulse`'un aynısıdır (yeni parlama kaynağı yok). Hi-hat parlaklığa
//! bağlanmaz: yalnızca varsayılan modda dokunun hareketine (`texture.motion`, hız sınırlı; arayüzde yalnızca hız
//! sürer); güvenli modda hareket davulsuz hâliyle aynıdır (güvenli modun davranışı değişmez). Davul yoksa
//! [`DirectorFrame`] davuldan önceki hâliyle bit bit aynıdır (`drum` "yok", `drum_pulse` 0).

use serde::Serialize;

use crate::analysis::beats::BeatGrid;
use crate::analysis::drums::{DrumHit, DrumHits};
use crate::analysis::structure::SongMap;

/// Epilepsi güvenli modunda: saniyede en fazla 1 nabız.
pub const SAFE_PULSE_INTERVAL: f64 = 1.0;
/// Beklentinin kurulduğu süre (ölçü): droptan önceki 8 ölçü.
const ANTICIPATION_BARS: f64 = 8.0;
/// Boşalmanın söndüğü süre (ölçü).
const RELEASE_BARS: f64 = 4.0;
/// Doku eğrilerinin çözünürlüğü (saniyede değer).
const TEXTURE_RATE: f64 = 10.0;
/// Tiz sayılan bantlar (32 bandın son 10'u: ~3 kHz üstü).
const TREBLE_FROM_BAND: usize = 22;
/// Nabız anına bu kadar yakın (saniye) davul vuruşu nabzın türünü belirler.
pub const DRUM_WINDOW: f64 = 0.030;
/// Hi-hat yoğunluğunun penceresi (saniye).
const HIHAT_WINDOW: f64 = 1.0;
/// Hi-hat yoğunluğunun harekete payı (geri kalanı başlangıç gücünden).
const HIHAT_SHARE: f64 = 0.5;
/// Hi-hat varken hareketin değişebileceği en büyük hız (tam ölçek / saniye).
pub const MOTION_SLEW_PER_SECOND: f64 = 0.5;

/// Bir anın yönetmen notu.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DirectorFrame {
    pub atmosphere: Atmosphere,
    pub rhythm: Rhythm,
    pub texture: Texture,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Atmosphere {
    /// Bölümün sırası.
    pub section: usize,
    /// Bölümün etiketi: benzer bölümler (ör. her nakarat) aynı temayı alır.
    pub theme: usize,
    /// Ruh hâli: 0 sakin … 1 yoğun (bölüm enerjisi, bölüm geçişlerinde yumuşak).
    pub mood: f32,
    /// Sıcaklık: 0 soğuk … 1 sıcak.
    pub warmth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Rhythm {
    /// Vuruş nabzı: vuruşta 1'e çıkar, sonra söner (0..1).
    pub pulse: f32,
    /// Ölçü başı vurgusu (0..1).
    pub accent: f32,
    /// Vuruşun içindeki yer (0..1) ve ölçünün içindeki yer (0..1).
    pub beat_phase: f32,
    pub bar_phase: f32,
    /// Droptan önceki gerilim: 0 → 1 (drop anında 1).
    pub anticipation: f32,
    /// Drop anındaki açılım: 1 → 0.
    pub release: f32,
    /// Ölçü başları güvenli mi? Değilse ölçü başı vurgusu yoktur (`accent` 0) ve sahneler
    /// `bar_phase`'e kilitlenmez (ör. otoyolun lambaları): yalnızca vuruşa tepki verilir.
    pub bars_confident: bool,
    /// Son nabzın davul türü ("Davul paketi"; paket yoksa ya da şarkının davul parçası henüz
    /// hesaplanmadıysa hep "yok").
    pub drum: DrumKind,
    /// O türün sönümü (0..1; tür "yok"sa 0). Varsayılan modda `pulse` × vuruşun gücü; güvenli modda
    /// `pulse`'un aynısı (davul yeni parlama kaynağı eklemez).
    pub drum_pulse: f32,
}

/// Nabzın davul türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DrumKind {
    /// Nabız anında bas davul ya da trampet yok (ya da davul bilgisi yok).
    #[default]
    None,
    /// Bas davul (kick).
    Kick,
    /// Trampet (snare).
    Snare,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Texture {
    /// Ayrıntı: tizlerin canlılığı (0..1, şarkıya göre).
    pub detail: f32,
    /// Hareket: vuruş yoğunluğu (0..1, şarkıya göre). Davul paketi varsa varsayılan modda hi-hat
    /// yoğunluğu da katılır (hız sınırlı); güvenli modda katılmaz.
    pub motion: f32,
}

/// Bir şarkının koreografisi.
#[derive(Debug, Clone)]
pub struct Choreography {
    beats: Vec<f64>,
    bpm: f64,
    map: SongMap,
    /// Güveni yeterli droplar: beklenti ve açılım yalnızca bunlarda (arayüzün gösterdikleri).
    drops: Vec<f64>,
    /// Nabız olayları (saniye): normal mod (her vuruş) ve güvenli mod (saniyede en fazla 1).
    pulses: Vec<f64>,
    safe_pulses: Vec<f64>,
    /// Nabızların davul türü ve vuruşun gücü (`pulses` ile aynı sırada; davul yoksa boş) ve güvenli
    /// nabızların türü (`safe_pulses` ile aynı sırada).
    pulse_drums: Vec<(DrumKind, f32)>,
    safe_pulse_drums: Vec<DrumKind>,
    /// Ölçü başı vurguları (güvenli modda yok).
    accents: Vec<f64>,
    detail: Vec<f32>,
    motion: Vec<f32>,
    /// Hi-hat'li hareket (davul paketi; hi-hat yoğunluğu şarkıda değişiyorsa): yalnızca varsayılan
    /// modda kullanılır, güvenli modda `motion` davulsuz hâliyle kalır.
    hihat_motion: Option<Vec<f32>>,
}

impl Choreography {
    /// Analiz sonuçlarından koreografiyi kurar. `bands`: kare başına
    /// `bands_per_frame` seviye (0..255); `onset`: kare başına başlangıç gücü; `drums`: şarkının
    /// davul vuruşları ("Davul paketi"; yoksa `None`).
    pub fn build(
        beats: &BeatGrid,
        map: &SongMap,
        bands: &[u8],
        bands_per_frame: usize,
        onset: &[f32],
        fps: f64,
        drums: Option<&DrumHits>,
    ) -> Self {
        // Ölçü başları yalnızca güvenliyse vurgulanır; yanlış ölçü vurgusu hiç vurgu olmamasından
        // kötüdür.
        let bars_confident = map.bars_confident();
        let anchor = map.downbeats.first().copied();
        // Varsayılan mod: her vuruş bir nabız (hız sınırı yok).
        let pulses = beats.beats.clone();
        // Güvenli mod: ölçü başları (ölçü belirsizse vuruşlar), en fazla saniyede bir.
        let safe_pulses = if bars_confident {
            stride(&map.downbeats, SAFE_PULSE_INTERVAL, anchor)
        } else {
            stride(&beats.beats, SAFE_PULSE_INTERVAL, anchor)
        };
        // Vurgu yalnızca nabız da olan ölçü başlarında: vurgular nabızların alt kümesidir.
        let accents = if bars_confident {
            map.downbeats
                .iter()
                .copied()
                .filter(|d| {
                    let i = pulses.partition_point(|&p| p < d - 1e-6);
                    pulses.get(i).is_some_and(|&p| (p - d).abs() < 1e-6)
                })
                .collect()
        } else {
            Vec::new()
        };

        let frames = (bands.len() / bands_per_frame.max(1)).min(onset.len());
        let treble: Vec<f64> = (0..frames)
            .map(|f| {
                let row = &bands[f * bands_per_frame..(f + 1) * bands_per_frame];
                let from = TREBLE_FROM_BAND.min(row.len());
                row[from..].iter().map(|&b| f64::from(b)).sum::<f64>()
                    / (row.len() - from).max(1) as f64
                    / 255.0
            })
            .collect();
        let onsets: Vec<f64> = onset.iter().take(frames).map(|&o| f64::from(o)).collect();
        let detail = normalized(&resample_mean(&treble, fps, TEXTURE_RATE, 0.3));
        let motion = normalized(&resample_mean(&onsets, fps, TEXTURE_RATE, 1.0));
        // Aramalar sıralı liste ister; bozuk ya da eski bir kayıt sırasız gelirse sıralanmış kopyası kullanılır.
        let sorted_drums = drums.filter(|d| !is_sorted(d)).map(sorted);
        let drums = sorted_drums.as_ref().or(drums);
        // Hi-hat'li hareket yalnızca varsayılan modda (güvenli modun davranışı değişmez).
        let hihat_motion = drums
            .map(|d| &d.hihat[..])
            .filter(|h| !h.is_empty())
            .and_then(|hihat| hihat_motion(&motion, hihat));
        let (pulse_drums, safe_pulse_drums) = match drums {
            Some(drums) => (
                pulses.iter().map(|&p| drum_at(drums, p)).collect(),
                safe_pulses.iter().map(|&p| drum_at(drums, p).0).collect(),
            ),
            None => (Vec::new(), Vec::new()),
        };

        Self {
            beats: beats.beats.clone(),
            bpm: beats.bpm,
            map: map.clone(),
            drops: map.confident_drops().collect(),
            pulses,
            safe_pulses,
            pulse_drums,
            safe_pulse_drums,
            accents,
            detail,
            motion,
            hihat_motion,
        }
    }

    /// Verilen anın yönetmen notu. `safe`: epilepsi güvenli modu.
    pub fn frame_at(&self, seconds: f64, safe: bool) -> DirectorFrame {
        let t = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let beat_len = 60.0 / self.bpm.max(1.0);
        let bar_len = beat_len * self.map.meter.max(1) as f64;

        // Atmosfer: bölüm ve bölüm sınırında yarım ölçülük yumuşak geçiş.
        let index = self.map.section_at(t).unwrap_or(0);
        let section = self.map.sections.get(index);
        let mut mood = f64::from(section.map_or(0.5, |s| s.energy));
        if let (Some(current), Some(next)) = (section, self.map.sections.get(index + 1)) {
            let blend =
                smoothstep(((t - (current.end - bar_len * 0.5)) / (bar_len * 0.5)).clamp(0.0, 1.0));
            mood += (f64::from(next.energy) - mood) * blend;
        }

        // Beklenti ve boşalma: en yakın (güveni yeterli) drop.
        let anticipation = self
            .drops
            .iter()
            .filter(|&&d| d >= t)
            .map(|&d| {
                let x = 1.0 - (d - t) / (ANTICIPATION_BARS * bar_len);
                smoothstep(x.clamp(0.0, 1.0)).powi(2)
            })
            .fold(0.0, f64::max);
        let release = self
            .drops
            .iter()
            .filter(|&&d| d <= t)
            .map(|&d| decay(t - d, RELEASE_BARS * bar_len / 3.0))
            .fold(0.0, f64::max);

        let (pulse_events, accent_events) = if safe {
            (&self.safe_pulses, &[][..])
        } else {
            (&self.pulses, &self.accents[..])
        };
        let last_pulse = last_index_before(pulse_events, t);
        let pulse = last_pulse.map_or(0.0, |i| decay(t - pulse_events[i], beat_len * 0.25));
        let accent = last_index_before(accent_events, t)
            .map_or(0.0, |i| decay(t - accent_events[i], beat_len * 0.5));
        let pulse_out = (pulse * (0.4 + 0.6 * mood)) as f32;
        // Davul nabzın yalnızca türünü seçer: güvenli modda sönümü nabzın aynısı (yeni parlama yok),
        // varsayılan modda nabız × vuruşun gücü (ikisi de ruh hâliyle aynı ölçekte).
        let (drum, drum_pulse) = match last_pulse {
            Some(i) if safe => match self.safe_pulse_drums.get(i).copied().unwrap_or_default() {
                DrumKind::None => (DrumKind::None, 0.0),
                kind => (kind, pulse_out),
            },
            Some(i) => match self.pulse_drums.get(i).copied() {
                Some((kind, strength)) if kind != DrumKind::None => (kind, pulse_out * strength),
                _ => (DrumKind::None, 0.0),
            },
            None => (DrumKind::None, 0.0),
        };

        let beat_index = self.beats.partition_point(|&b| b <= t);
        let beat_phase = match (
            beat_index.checked_sub(1).map(|i| self.beats[i]),
            self.beats.get(beat_index),
        ) {
            (Some(a), Some(&b)) if b > a => (t - a) / (b - a),
            _ => 0.0,
        };
        let bar_index = self.map.downbeats.partition_point(|&d| d <= t);
        let bar_phase = match (
            bar_index.checked_sub(1).map(|i| self.map.downbeats[i]),
            self.map.downbeats.get(bar_index),
        ) {
            (Some(a), Some(&b)) if b > a => (t - a) / (b - a),
            _ => 0.0,
        };

        let sample = |curve: &[f32]| {
            let i = (t * TEXTURE_RATE) as usize;
            curve.get(i).or(curve.last()).copied().unwrap_or(0.0)
        };

        DirectorFrame {
            atmosphere: Atmosphere {
                section: index,
                theme: section.map_or(0, |s| s.label),
                mood: mood as f32,
                warmth: (0.15 + 0.7 * mood + 0.15 * release) as f32,
            },
            rhythm: Rhythm {
                pulse: pulse_out,
                accent: (accent * (0.4 + 0.6 * mood)) as f32,
                beat_phase: beat_phase as f32,
                bar_phase: bar_phase as f32,
                anticipation: anticipation as f32,
                release: release as f32,
                bars_confident: self.map.bars_confident(),
                drum,
                drum_pulse,
            },
            texture: Texture {
                detail: sample(&self.detail),
                motion: sample(match (&self.hihat_motion, safe) {
                    (Some(curve), false) => curve,
                    _ => &self.motion,
                }),
            },
        }
    }
}

/// Titreşim payı (saniye): vuruş aralığı eşiğe bundan yakınsa bir sonraki adım seçilir.
const STRIDE_MARGIN: f64 = 0.02;

/// Olayları düzenli adımla seyrekleştirir: ızgaranın tipik aralığının `min_gap`'i (titreşim
/// payıyla) aşan en küçük katı adım olur ve her `adım`. olay alınır; faz `anchor`'a (ilk ölçü
/// başı) hizalanır ki ölçü başları nabza düşsün. Açgözlü seyreltme eşiğe yakın tempoda (güvenli
/// modda 120 BPM: iki vuruş tam 1 s) ±6 ms titreşimle "iki / üç vuruşta bir" arasında gidip
/// gelirdi; sabit adım bunu önler. Düzensiz ızgarada (tempo değişimi) son güvence yine [`thin`].
fn stride(events: &[f64], min_gap: f64, anchor: Option<f64>) -> Vec<f64> {
    let mut gaps: Vec<f64> = events.windows(2).map(|w| w[1] - w[0]).collect();
    if gaps.is_empty() {
        return thin(events, min_gap);
    }
    gaps.sort_by(f64::total_cmp);
    let typical = gaps[gaps.len() / 2];
    if !typical.is_finite() || typical <= 1e-3 {
        return thin(events, min_gap);
    }
    let step = ((min_gap + STRIDE_MARGIN) / typical).ceil().max(1.0) as usize;
    let anchor_index = anchor.map_or(0, |a| events.partition_point(|&e| e < a - 1e-6));
    let phase = anchor_index % step;
    let picked: Vec<f64> = events
        .iter()
        .enumerate()
        .filter(|(i, _)| i % step == phase)
        .map(|(_, &e)| e)
        .collect();
    thin(&picked, min_gap)
}

/// Olayları seyrekleştirir: bir öncekine `min_gap`'ten yakın olan atılır.
fn thin(events: &[f64], min_gap: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(events.len());
    for &e in events {
        if out.last().is_none_or(|&last| e - last >= min_gap) {
            out.push(e);
        }
    }
    out
}

/// `t` anında ya da öncesindeki son olayın sırası.
fn last_index_before(events: &[f64], t: f64) -> Option<usize> {
    events.partition_point(|&e| e <= t).checked_sub(1)
}

/// Vuruşun gücü (0..1; bozuk değer 0).
fn strength(hit: &DrumHit) -> f32 {
    if hit.strength.is_finite() {
        hit.strength.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `t`'ye ±[`DRUM_WINDOW`] içindeki en yakın vuruşun gücü (vuruşlar zamana göre sıralı).
fn nearest_hit(hits: &[DrumHit], t: f64) -> Option<f32> {
    let i = hits.partition_point(|h| h.time() < t);
    [i.checked_sub(1), Some(i)]
        .into_iter()
        .flatten()
        .filter_map(|j| hits.get(j))
        .map(|h| ((h.time() - t).abs(), h))
        .filter(|(distance, _)| *distance <= DRUM_WINDOW + 1e-9)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, h)| strength(h))
}

/// Nabız anının davul türü ve vuruşun gücü: bas davul önce, sonra trampet.
fn drum_at(drums: &DrumHits, t: f64) -> (DrumKind, f32) {
    nearest_hit(&drums.kick, t)
        .map(|s| (DrumKind::Kick, s))
        .or_else(|| nearest_hit(&drums.snare, t).map(|s| (DrumKind::Snare, s)))
        .unwrap_or((DrumKind::None, 0.0))
}

/// Hi-hat yoğunluğunun şarkı içindeki değişimi bundan küçükse (%5–%95 aralığı / %95 değeri) katkı yoktur:
/// düzenli hi-hat'te yalnızca pencere nicemlemesi kalır, yükseltilince gürültü olurdu.
const HIHAT_MIN_SPREAD: f64 = 0.2;

/// Hi-hat yoğunluğunu (1 sn'lik üçgen pencerede vuruş gücü toplamı, şarkıya göre 0..1) harekete katar;
/// sonuç hız sınırlıdır ([`MOTION_SLEW_PER_SECOND`]): hi-hat ani sıçrama yapamaz. Yoğunluk şarkı
/// boyunca pek değişmiyorsa ([`HIHAT_MIN_SPREAD`]) `None`: hareket davulsuz hâliyle kalır.
fn hihat_motion(base: &[f32], hihat: &[DrumHit]) -> Option<Vec<f32>> {
    let half = HIHAT_WINDOW / 2.0;
    let density: Vec<f64> = (0..base.len())
        .map(|i| {
            let center = i as f64 / TEXTURE_RATE;
            let lo = hihat.partition_point(|h| h.time() < center - half);
            let hi = hihat.partition_point(|h| h.time() <= center + half);
            hihat
                .get(lo..hi.max(lo))
                .unwrap_or_default()
                .iter()
                .map(|h| f64::from(strength(h)) * (1.0 - (h.time() - center).abs() / half).max(0.0))
                .sum()
        })
        .collect();
    let mut sorted_density = density.clone();
    sorted_density.sort_by(f64::total_cmp);
    let at = |p: f64| {
        sorted_density
            .get(((sorted_density.len().max(1) - 1) as f64 * p).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    if at(0.95) <= 0.0 || (at(0.95) - at(0.05)) / at(0.95) < HIHAT_MIN_SPREAD {
        return None;
    }
    let density = normalized(&density);
    let step = MOTION_SLEW_PER_SECOND / TEXTURE_RATE;
    let mut current: Option<f64> = None;
    let motion = base
        .iter()
        .zip(&density)
        .map(|(&b, &h)| {
            let goal = (1.0 - HIHAT_SHARE) * f64::from(b) + HIHAT_SHARE * f64::from(h);
            let next = current.map_or(goal, |c| c + (goal - c).clamp(-step, step));
            current = Some(next);
            next.clamp(0.0, 1.0) as f32
        })
        .collect();
    Some(motion)
}

/// Her sınıf zamana göre sıralı mı?
fn is_sorted(drums: &DrumHits) -> bool {
    [&drums.kick, &drums.snare, &drums.hihat]
        .iter()
        .all(|hits| hits.windows(2).all(|w| w[0].frame <= w[1].frame))
}

/// Sınıfları zamana göre sıralanmış kopya.
fn sorted(drums: &DrumHits) -> DrumHits {
    let mut out = drums.clone();
    for hits in [&mut out.kick, &mut out.snare, &mut out.hihat] {
        hits.sort_by_key(|h| h.frame);
    }
    out
}

/// Üstel sönme: 0 anında 1.
fn decay(elapsed: f64, time_constant: f64) -> f64 {
    if elapsed < 0.0 {
        0.0
    } else {
        (-elapsed / time_constant.max(1e-3)).exp()
    }
}

fn smoothstep(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

/// `values` (`from_rate` hızında) → `to_rate` hızında, `window` saniyelik ortalama.
fn resample_mean(values: &[f64], from_rate: f64, to_rate: f64, window: f64) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut prefix = vec![0.0];
    for v in values {
        prefix.push(prefix.last().copied().unwrap_or(0.0) + v);
    }
    let count = (values.len() as f64 / from_rate * to_rate).ceil() as usize;
    let half = (window * from_rate / 2.0).max(0.5) as usize;
    (0..count)
        .map(|i| {
            let center = (i as f64 / to_rate * from_rate) as usize;
            let lo = center.saturating_sub(half).min(values.len());
            let hi = (center + half + 1)
                .min(values.len())
                .max(lo + 1)
                .min(values.len());
            if hi <= lo {
                return 0.0;
            }
            (prefix[hi] - prefix[lo]) / (hi - lo) as f64
        })
        .collect()
}

/// Şarkının %5–%95 aralığına göre 0..1.
fn normalized(values: &[f64]) -> Vec<f32> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let Some(&last) = sorted.last() else {
        return Vec::new();
    };
    let at = |p: f64| sorted[((sorted.len() - 1) as f64 * p).round() as usize];
    let (low, high) = (
        at(0.05),
        at(0.95).max(at(0.05) + 1e-9).min(last.max(at(0.05) + 1e-9)),
    );
    values
        .iter()
        .map(|v| ((v - low) / (high - low)).clamp(0.0, 1.0) as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::structure::Section;

    /// `bpm` tempoda, `bars` ölçülük ızgara; 8. ölçüde drop; bölümler 0–8 (sakin), 8– (yoğun).
    fn song(bpm: f64, bars: usize) -> (BeatGrid, SongMap) {
        let beat = 60.0 / bpm;
        let beats: Vec<f64> = (0..bars * 4).map(|i| 1.0 + i as f64 * beat).collect();
        let downbeats: Vec<f64> = beats.iter().step_by(4).copied().collect();
        let drop = downbeats[8];
        let end = 1.0 + (bars * 4) as f64 * beat;
        let map = SongMap {
            meter: 4,
            downbeat_phase: 0,
            grouping: Vec::new(),
            meter_confidence: 1.0,
            downbeats,
            sections: vec![
                Section {
                    start: 0.0,
                    end: drop,
                    energy: 0.2,
                    label: 0,
                },
                Section {
                    start: drop,
                    end,
                    energy: 0.9,
                    label: 1,
                },
            ],
            drops: vec![drop],
            drop_confidence: vec![0.9],
            energy: vec![],
            grid_fit: Default::default(),
        };
        (
            BeatGrid {
                bpm,
                beats,
                variable_tempo: false,
            },
            map,
        )
    }

    fn choreography(bpm: f64, bars: usize) -> (Choreography, SongMap) {
        let (grid, map) = song(bpm, bars);
        let frames = ((bars * 4) as f64 * 60.0 / bpm * 60.0) as usize + 120;
        let bands: Vec<u8> = (0..frames * 32).map(|i| (i % 255) as u8).collect();
        let onset: Vec<f32> = (0..frames).map(|i| (i % 30) as f32 / 30.0).collect();
        (
            Choreography::build(&grid, &map, &bands, 32, &onset, 60.0, None),
            map,
        )
    }

    /// 60 kare/sn'de nabzın yükseliş sayısı (saniyede).
    fn pulse_rate(c: &Choreography, safe: bool, seconds: f64) -> f64 {
        pulse_rate_between(c, safe, 0.0, seconds)
    }

    /// `from`–`to` saniyeleri arasında nabzın yükseliş sayısı (saniyede).
    fn pulse_rate_between(c: &Choreography, safe: bool, from: f64, to: f64) -> f64 {
        let seconds = to - from;
        let mut previous = c.frame_at(from - 1.0 / 60.0, safe).rhythm.pulse;
        let mut rises = 0;
        for i in 0..(seconds * 60.0) as usize {
            let p = c.frame_at(from + i as f64 / 60.0, safe).rhythm.pulse;
            if p > previous + 0.2 {
                rises += 1;
            }
            previous = p;
        }
        rises as f64 / seconds
    }

    #[test]
    fn normal_modda_her_vurus_nabiz_guvenli_modda_saniyede_bir() {
        // Varsayılan mod sınırsız (proje sahibinin kararı): 240 BPM'de her vuruş nabız, saniyede 4.
        // İlk vuruş 1. saniyede: 7 saniyede 24 vuruş (≈ 3,4/sn); eski sınır (≤ 3/sn) aşılır.
        let (fast, _) = choreography(240.0, 32);
        let rate = pulse_rate(&fast, false, 7.0);
        assert!((rate - 24.0 / 7.0).abs() < 0.2, "{rate}");
        let later = pulse_rate_between(&fast, false, 2.0, 12.0);
        assert!((later - 4.0).abs() < 0.2, "{later}");
        assert_eq!(fast.pulses, fast.beats, "her vuruş bir nabız");
        // 120 BPM: her vuruşta nabız (saniyede 2).
        let (normal, _) = choreography(120.0, 32);
        assert!((pulse_rate(&normal, false, 8.0) - 2.0).abs() < 0.3);
        // Güvenli mod: saniyede en fazla 1 (yalnızca ölçü başları), ölçü vurgusu yok.
        assert!(pulse_rate(&fast, true, 7.0) <= 1.0);
        assert!(fast
            .safe_pulses
            .windows(2)
            .all(|w| w[1] - w[0] >= SAFE_PULSE_INTERVAL - 1e-9));
        assert_eq!(fast.frame_at(5.0, true).rhythm.accent, 0.0);
    }

    /// Vuruşlara ±6 ms'lik belirlenimci titreşim ekler (dinamik programlamanın gerçek çıktısı gibi).
    fn jittered(beats: &[f64]) -> Vec<f64> {
        beats
            .iter()
            .enumerate()
            .map(|(i, &b)| {
                let r = ((i as f64 * 12.9898).sin() * 43758.5453).rem_euclid(1.0);
                b + (r - 0.5) * 0.012
            })
            .collect()
    }

    fn build_with(grid: &BeatGrid, map: &SongMap) -> Choreography {
        let bars = map.downbeats.len();
        let frames = (bars as f64 * 4.0 * 60.0 / grid.bpm * 60.0) as usize + 120;
        let bands: Vec<u8> = (0..frames * 32).map(|i| (i % 255) as u8).collect();
        let onset: Vec<f32> = (0..frames).map(|i| (i % 30) as f32 / 30.0).collect();
        Choreography::build(grid, map, &bands, 32, &onset, 60.0, None)
    }

    /// Aralıkların hepsi `expected ± 0.02` ise desen düzenlidir.
    fn regular(events: &[f64], expected: f64) -> bool {
        events.len() > 4
            && events
                .windows(2)
                .all(|w| (w[1] - w[0] - expected).abs() < 0.02)
    }

    #[test]
    fn esik_yakininda_titresim_nabiz_desenini_bozmaz() {
        // 174 BPM (DnB), ±6 ms titreşim: varsayılan modda sınır yok, her vuruş bir nabız.
        let (mut grid, mut map) = song(174.0, 40);
        grid.beats = jittered(&grid.beats);
        map.downbeats = grid.beats.iter().step_by(4).copied().collect();
        let c = build_with(&grid, &map);
        assert_eq!(c.pulses, grid.beats, "her vuruş bir nabız olmalı");
        assert!(regular(&c.pulses, 60.0 / 174.0));
        // Vurgular nabızların alt kümesi.
        assert!(c.accents.iter().all(|a| c.pulses.contains(a)));
        assert!(!c.accents.is_empty());

        // Güvenli mod, ölçü belirsiz, 120 BPM: iki vuruş tam 1,000 s; titreşimle "bir/iki/üç
        // vuruşta bir" arasında gidip gelirdi. Beklenen: düzenli desen, aralık ≥ 1 s.
        let (mut grid, mut map) = song(120.0, 40);
        grid.beats = jittered(&grid.beats);
        map.meter_confidence = 0.2;
        let c = build_with(&grid, &map);
        let gaps: Vec<f64> = c.safe_pulses.windows(2).map(|w| w[1] - w[0]).collect();
        let first = gaps[0];
        assert!(
            gaps.iter()
                .all(|g| (g - first).abs() < 0.02 && *g >= SAFE_PULSE_INTERVAL - 1e-9),
            "güvenli nabız düzenli olmalı: {:?}",
            gaps.iter().take(12).collect::<Vec<_>>()
        );

        // Güvenli mod, 3/4'te 180 BPM: ölçü tam 1,000 s. Beklenen: iki ölçüde bir, düzenli.
        let (mut grid, mut map) = song(180.0, 40);
        grid.beats = jittered(&grid.beats);
        map.meter = 3;
        map.downbeats = grid.beats.iter().step_by(3).copied().collect();
        let c = build_with(&grid, &map);
        assert!(
            regular(&c.safe_pulses, 2.0),
            "güvenli nabız iki ölçüde bir olmalı: {:?}",
            c.safe_pulses
                .windows(2)
                .map(|w| w[1] - w[0])
                .take(12)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn olcu_belirsizse_olcu_basi_vurgulanmaz() {
        let (grid, mut map) = song(120.0, 32);
        let frames = (64.0 * 60.0) as usize + 120;
        let bands: Vec<u8> = (0..frames * 32).map(|i| (i % 255) as u8).collect();
        let onset: Vec<f32> = (0..frames).map(|i| (i % 30) as f32 / 30.0).collect();
        let sure = Choreography::build(&grid, &map, &bands, 32, &onset, 60.0, None);
        let downbeat = map.downbeats[4];
        assert!(sure.frame_at(downbeat + 0.01, false).rhythm.accent > 0.3);
        assert!(sure.frame_at(downbeat, false).rhythm.bars_confident);

        map.meter_confidence = 0.2;
        let unsure = Choreography::build(&grid, &map, &bands, 32, &onset, 60.0, None);
        for i in 0..600 {
            let frame = unsure.frame_at(i as f64 / 60.0 + 1.0, false);
            assert_eq!(frame.rhythm.accent, 0.0);
            assert!(!frame.rhythm.bars_confident);
        }
        // Vuruşa tepki sürer; güvenli moddaki seyrek nabız vuruşlardan gelir (saniyede ≤ 1).
        assert!(pulse_rate(&unsure, false, 8.0) > 1.5);
        let safe = pulse_rate(&unsure, true, 8.0);
        assert!(safe > 0.5 && safe <= 1.0, "{safe}");
    }

    #[test]
    fn drop_once_beklenti_sonra_bosalma() {
        let (c, map) = choreography(128.0, 24);
        let drop = map.drops[0];
        let bar = 4.0 * 60.0 / 128.0;
        let at = |t: f64| c.frame_at(t, false).rhythm;
        // 8 ölçüden önce beklenti yok; drop'a yaklaştıkça artar.
        assert_eq!(at(drop - 8.5 * bar).anticipation, 0.0);
        let rising: Vec<f32> = (0..=16)
            .map(|i| at(drop - 8.0 * bar + i as f64 * 0.5 * bar).anticipation)
            .collect();
        assert!(rising.windows(2).all(|w| w[1] >= w[0]), "{rising:?}");
        assert!(at(drop - 0.01).anticipation > 0.95);
        // Drop anında boşalma başlar, sonra söner; beklenti biter.
        assert!(at(drop).release > 0.99);
        assert!(at(drop + 2.0 * bar).release < 0.25);
        assert_eq!(at(drop + 0.1).anticipation, 0.0);
        assert_eq!(at(drop - 1.0).release, 0.0);
    }

    #[test]
    fn guveni_dusuk_dropta_beklenti_ve_bosalma_olmaz() {
        // Arayüz bu "drop"u göstermiyor (sayaç, şerit): gökyüzü de boşuna gerilmemeli.
        let (grid, mut map) = song(128.0, 24);
        map.drop_confidence = vec![0.2];
        let drop = map.drops[0];
        let frames = (24.0 * 4.0 * 60.0 / 128.0 * 60.0) as usize + 120;
        let bands: Vec<u8> = (0..frames * 32).map(|i| (i % 255) as u8).collect();
        let onset: Vec<f32> = (0..frames).map(|i| (i % 30) as f32 / 30.0).collect();
        let c = Choreography::build(&grid, &map, &bands, 32, &onset, 60.0, None);
        for t in [drop - 4.0, drop - 0.01, drop, drop + 0.5, drop + 4.0] {
            let rhythm = c.frame_at(t, false).rhythm;
            assert_eq!((rhythm.anticipation, rhythm.release), (0.0, 0.0), "{t}");
        }
    }

    #[test]
    fn atmosfer_bolume_gore_ve_yumusak() {
        let (c, map) = choreography(120.0, 24);
        let drop = map.drops[0];
        let calm = c.frame_at(drop - 4.0, false).atmosphere;
        let loud = c.frame_at(drop + 4.0, false).atmosphere;
        assert_eq!((calm.section, calm.theme), (0, 0));
        assert_eq!((loud.section, loud.theme), (1, 1));
        assert!(loud.mood > calm.mood + 0.5);
        assert!(loud.warmth > calm.warmth);
        // Bölüm geçişi ani değil: 10 ms adımlarla ruh hâli en fazla küçük adımlarla değişir.
        let moods: Vec<f32> = (0..300)
            .map(|i| {
                c.frame_at(drop - 1.5 + i as f64 * 0.01, false)
                    .atmosphere
                    .mood
            })
            .collect();
        let biggest = moods
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(biggest < 0.1, "{biggest}");
    }

    /// Davuldan önceki koddan alınan özet (14 Kasım 2026, davul bağlanmadan önceki `main`).
    const LEGACY_HASH: u64 = 10_480_657_707_971_765_217;

    /// Eski alanların (davuldan önceki `DirectorFrame`) bütün bitlerinin FNV-1a özeti: üç şarkıda,
    /// iki modda, 60 kare/sn.
    fn legacy_hash(choreographies: &[&Choreography]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |bits: u64| {
            for byte in bits.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for c in choreographies {
            for safe in [false, true] {
                for i in 0..(70 * 60) {
                    let f = c.frame_at(i as f64 / 60.0 - 0.5, safe);
                    let a = f.atmosphere;
                    feed(a.section as u64);
                    feed(a.theme as u64);
                    feed(u64::from(a.mood.to_bits()));
                    feed(u64::from(a.warmth.to_bits()));
                    let r = f.rhythm;
                    for v in [
                        r.pulse,
                        r.accent,
                        r.beat_phase,
                        r.bar_phase,
                        r.anticipation,
                        r.release,
                    ] {
                        feed(u64::from(v.to_bits()));
                    }
                    feed(u64::from(r.bars_confident));
                    feed(u64::from(f.texture.detail.to_bits()));
                    feed(u64::from(f.texture.motion.to_bits()));
                }
            }
        }
        hash
    }

    /// Bit bit karşılaştırmanın üç şarkısı: düzenli 128 BPM, titreşimli 174 BPM, ölçüsü belirsiz 120 BPM.
    fn legacy_songs() -> Vec<(BeatGrid, SongMap)> {
        let regular = song(128.0, 32);
        let (mut grid, mut map) = song(174.0, 40);
        grid.beats = jittered(&grid.beats);
        map.downbeats = grid.beats.iter().step_by(4).copied().collect();
        let (unsure_grid, mut unsure_map) = song(120.0, 32);
        unsure_map.meter_confidence = 0.2;
        vec![regular, (grid, map), (unsure_grid, unsure_map)]
    }

    #[test]
    fn davulsuz_yonetmen_notu_degismez() {
        let built: Vec<Choreography> = legacy_songs()
            .iter()
            .map(|(grid, map)| build_with(grid, map))
            .collect();
        let refs: Vec<&Choreography> = built.iter().collect();
        assert_eq!(legacy_hash(&refs), LEGACY_HASH, "özet");
        // Davul parçası boşsa (vuruş bulunamadı) da aynı; yeni alanlar nötr.
        let empty = DrumHits::default();
        let built: Vec<Choreography> = legacy_songs()
            .iter()
            .map(|(grid, map)| build_drums(grid, map, &empty))
            .collect();
        let refs: Vec<&Choreography> = built.iter().collect();
        assert_eq!(legacy_hash(&refs), LEGACY_HASH, "boş davul");
        for c in &built {
            for safe in [false, true] {
                for i in 0..(40 * 60) {
                    let r = c.frame_at(i as f64 / 60.0, safe).rhythm;
                    assert_eq!((r.drum, r.drum_pulse), (DrumKind::None, 0.0));
                }
            }
        }
    }

    fn build_drums(grid: &BeatGrid, map: &SongMap, drums: &DrumHits) -> Choreography {
        let bars = map.downbeats.len();
        let frames = (bars as f64 * 4.0 * 60.0 / grid.bpm * 60.0) as usize + 120;
        let bands: Vec<u8> = (0..frames * 32).map(|i| (i % 255) as u8).collect();
        let onset: Vec<f32> = (0..frames).map(|i| (i % 30) as f32 / 30.0).collect();
        Choreography::build(grid, map, &bands, 32, &onset, 60.0, Some(drums))
    }

    /// Zamanlardan vuruşlar (100 kare/sn'ye yuvarlanır, ADTOF'un çözünürlüğü).
    fn hits(times: impl IntoIterator<Item = f64>, strength: f32) -> Vec<DrumHit> {
        times
            .into_iter()
            .map(|t| DrumHit {
                frame: (t * 100.0).round() as u32,
                strength,
            })
            .collect()
    }

    /// Her vuruşta bas davul, her sekizlikte hi-hat (hi-hat'in gücü dalgalanır: yoğunluk değişsin).
    fn kick_and_hats(grid: &BeatGrid) -> DrumHits {
        let beat = 60.0 / grid.bpm;
        let first = grid.beats[0];
        let eighths = grid.beats.len() * 2;
        DrumHits {
            kick: hits(grid.beats.iter().copied(), 0.9),
            snare: Vec::new(),
            hihat: (0..eighths)
                .filter(|i| (i / 16) % 2 == 0 || i % 2 == 0)
                .map(|i| DrumHit {
                    frame: ((first + i as f64 * beat / 2.0) * 100.0).round() as u32,
                    strength: 0.5 + 0.4 * ((i as f32) * 0.37).sin().abs(),
                })
                .collect(),
        }
    }

    /// Bütün karede iki yönetmen notunun parlaklığa giden alanları (ritim, atmosfer, ayrıntı) aynı.
    fn same_light(a: &DirectorFrame, b: &DirectorFrame) -> bool {
        a.rhythm == b.rhythm && a.atmosphere == b.atmosphere && a.texture.detail == b.texture.detail
    }

    /// Nabzın (ya da davul nabzının) 60 kare/sn'de yükseliş anları.
    fn rises(c: &Choreography, safe: bool, to: f64, value: impl Fn(&Rhythm) -> f32) -> Vec<f64> {
        let mut previous = value(&c.frame_at(-1.0 / 60.0, safe).rhythm);
        let mut out = Vec::new();
        for i in 0..(to * 60.0) as usize {
            let t = i as f64 / 60.0;
            let v = value(&c.frame_at(t, safe).rhythm);
            if v > previous + 0.05 {
                out.push(t);
            }
            previous = v;
        }
        out
    }

    #[test]
    fn guvenli_modda_davul_yeni_parlama_eklemez_hi_hat_hicbir_seye_dokunmaz() {
        // 240 BPM (vuruş 0,25 sn): her vuruşta bas davul, her sekizlikte hi-hat.
        for (bpm, unsure) in [(240.0, false), (128.0, false), (174.0, true)] {
            let (grid, mut map) = song(bpm, 40);
            if unsure {
                map.meter_confidence = 0.2;
            }
            let drums = kick_and_hats(&grid);
            let with_hats = build_drums(&grid, &map, &drums);
            let kick_only = build_drums(
                &grid,
                &map,
                &DrumHits {
                    hihat: Vec::new(),
                    ..drums.clone()
                },
            );
            let plain = build_with(&grid, &map);
            assert!(with_hats
                .safe_pulses
                .windows(2)
                .all(|w| w[1] - w[0] >= SAFE_PULSE_INTERVAL - 1e-9));
            assert_eq!(
                with_hats.safe_pulses, plain.safe_pulses,
                "nabız zamanı aynı"
            );
            let end = 40.0 * 4.0 * 60.0 / bpm;
            for which in [
                (|r: &Rhythm| r.pulse) as fn(&Rhythm) -> f32,
                |r: &Rhythm| r.drum_pulse,
            ] {
                let up = rises(&with_hats, true, end, which);
                assert!(up.len() > 5, "{bpm}: nabız var");
                assert!(
                    up.windows(2)
                        .all(|w| w[1] - w[0] >= SAFE_PULSE_INTERVAL - 1e-9),
                    "{bpm}: nabızlar arası ≥ 1 sn: {up:?}"
                );
            }
            for i in 0..(end * 60.0) as usize {
                let t = i as f64 / 60.0;
                let a = with_hats.frame_at(t, true);
                let b = kick_only.frame_at(t, true);
                // Güvenli modda hi-hat hiçbir şeye dokunmaz: hareket dahil bütün not aynı.
                assert_eq!(a, b, "{bpm} {t}: güvenli modda hi-hat notu değiştirmemeli");
                assert!(same_light(&a, &b));
                // Davul yalnızca türü seçer: eski alanlar (hareket dahil) davulsuz notla aynı.
                let p = plain.frame_at(t, true);
                assert_eq!(
                    (
                        a.rhythm.pulse,
                        a.rhythm.accent,
                        a.rhythm.anticipation,
                        a.rhythm.release,
                        a.texture,
                    ),
                    (
                        p.rhythm.pulse,
                        p.rhythm.accent,
                        p.rhythm.anticipation,
                        p.rhythm.release,
                        p.texture,
                    )
                );
                assert_eq!(a.atmosphere, p.atmosphere);
                // Güvenli modda davul nabzı, nabzın kendisi (tür varsa).
                match a.rhythm.drum {
                    DrumKind::None => assert_eq!(a.rhythm.drum_pulse, 0.0),
                    _ => assert_eq!(a.rhythm.drum_pulse, a.rhythm.pulse),
                }
            }
            // Varsayılan modda hi-hat yalnızca hareketi değiştirir (parlaklık alanları aynı), hızı sınırlı.
            let step = MOTION_SLEW_PER_SECOND / TEXTURE_RATE + 1e-6;
            let mut motion_differs = false;
            let mut previous = with_hats.frame_at(0.0, false).texture.motion;
            for i in 0..(end * 60.0) as usize {
                let t = i as f64 / 60.0;
                let a = with_hats.frame_at(t, false);
                let b = kick_only.frame_at(t, false);
                assert!(
                    same_light(&a, &b),
                    "{bpm} {t}: hi-hat parlaklığa dokunmamalı"
                );
                let m = a.texture.motion;
                assert!(
                    (m - previous).abs() as f64 <= step,
                    "{bpm} {t}: {previous} → {m}"
                );
                previous = m;
                motion_differs |= m != b.texture.motion;
            }
            assert!(
                motion_differs,
                "{bpm}: varsayılan modda hi-hat dokuya bağlı olmalı"
            );
            // Güvenli nabızların hepsi bas davul (her vuruşta bas davul var).
            assert!(with_hats
                .safe_pulse_drums
                .iter()
                .all(|&k| k == DrumKind::Kick));
        }
    }

    #[test]
    fn ayni_anda_bas_davul_ve_trampet_bas_davul_sayilir() {
        let (grid, map) = song(120.0, 16);
        let b = &grid.beats;
        // Vuruş 0: ikisi aynı anda; 1: yalnızca trampet; 2: trampet 25 ms önce, bas davul 28 ms sonra;
        // 3: trampet 45 ms ötede (pencere dışı); 4: hiçbiri; 5: bas davul −30 ms (pencere sınırı).
        let drums = DrumHits {
            kick: hits([b[0], b[2] + 0.028, b[5] - 0.03], 0.8),
            snare: hits([b[0], b[1], b[2] - 0.025, b[3] + 0.045], 0.6),
            hihat: Vec::new(),
        };
        let c = build_drums(&grid, &map, &drums);
        let kinds: Vec<DrumKind> = c.pulse_drums.iter().take(6).map(|d| d.0).collect();
        use DrumKind::{Kick, None as No, Snare};
        assert_eq!(kinds, vec![Kick, Snare, Kick, No, No, Kick]);
        for safe in [false, true] {
            let r = c.frame_at(b[0] + 0.01, safe).rhythm;
            assert_eq!(r.drum, Kick, "safe {safe}");
        }
        let r = c.frame_at(b[1] + 0.01, false).rhythm;
        assert_eq!(r.drum, Snare);
        assert!(r.drum_pulse > 0.1 && (r.drum_pulse - 0.6 * r.pulse).abs() < 1e-6);
        let r = c.frame_at(b[3] + 0.01, false).rhythm;
        assert_eq!((r.drum, r.drum_pulse), (No, 0.0));
    }

    #[test]
    fn guvenli_modda_trampet_ve_davulsuz_nabiz_bozuk_guc_ve_sirasiz_kayit() {
        // Güvenli nabızlar (120 BPM, ölçü başları: 2 sn'de bir) sırayla trampet, bas davul yok, hiçbiri.
        let (grid, map) = song(120.0, 24);
        let safe = build_with(&grid, &map).safe_pulses;
        let kick: Vec<f64> = safe.iter().skip(1).step_by(3).copied().collect();
        let snare: Vec<f64> = safe.iter().step_by(3).copied().collect();
        let mut drums = DrumHits {
            kick: hits(kick.iter().rev().copied(), 0.8), // sırasız (bozuk/eski kayıt)
            snare: hits(snare.iter().copied(), f32::NAN), // bozuk güç
            hihat: Vec::new(),
        };
        let c = build_drums(&grid, &map, &drums);
        use DrumKind::{Kick, None as No, Snare};
        let kinds: Vec<DrumKind> = c.safe_pulse_drums.iter().take(6).copied().collect();
        assert_eq!(kinds, vec![Snare, Kick, No, Snare, Kick, No]);
        for (i, &p) in safe.iter().enumerate().take(6) {
            let r = c.frame_at(p + 0.02, true).rhythm;
            match i % 3 {
                2 => assert_eq!((r.drum, r.drum_pulse), (No, 0.0)),
                _ => assert_eq!(r.drum_pulse, r.pulse, "güvenli modda nabzın aynısı"),
            }
            // Varsayılan modda bozuk güç 0 sayılır (NaN sızmaz).
            let d = c.frame_at(p + 0.02, false).rhythm;
            assert!(d.drum_pulse.is_finite());
            if i % 3 == 0 {
                assert_eq!((d.drum, d.drum_pulse), (Snare, 0.0));
            }
        }
        // Şarkının başından önce ve sonundan sonra da tanımlı.
        assert_eq!(c.frame_at(-1.0, true).rhythm.drum, No);
        assert!(c.frame_at(1e6, false).rhythm.drum_pulse.is_finite());
        // Sıralı kayıtla aynı sonuç.
        drums.kick.sort_by_key(|h| h.frame);
        let ordered = build_drums(&grid, &map, &drums);
        assert_eq!(ordered.safe_pulse_drums, c.safe_pulse_drums);
        assert_eq!(ordered.pulse_drums.len(), c.pulse_drums.len());
    }

    #[test]
    fn duzenli_hi_hat_hareketi_degistirmez() {
        // Her sekizlikte aynı güçte hi-hat: yoğunluk değişmiyor, pencere nicemlemesi harekete gürültü
        // olarak geçmemeli; hareket davulsuz hâliyle aynı.
        let (grid, map) = song(120.0, 32);
        let beat = 60.0 / 120.0;
        let drums = DrumHits {
            hihat: hits((0..256).map(|i| grid.beats[0] + i as f64 * beat / 2.0), 0.5),
            ..DrumHits::default()
        };
        let c = build_drums(&grid, &map, &drums);
        let plain = build_with(&grid, &map);
        assert_eq!(c.motion, plain.motion);
        assert!(c.hihat_motion.is_none());
    }

    #[test]
    fn varsayilan_modda_her_davul_nabzi_ayri_olay_ve_gucle_olcekli() {
        // 240 BPM: vuruşlar sırayla bas davul (güç 1) ve trampet (güç 0,5); sınır yok, saniyede 4 olay.
        let (grid, map) = song(240.0, 32);
        let drums = DrumHits {
            kick: hits(grid.beats.iter().step_by(2).copied(), 1.0),
            snare: hits(grid.beats.iter().skip(1).step_by(2).copied(), 0.5),
            hihat: Vec::new(),
        };
        let c = build_drums(&grid, &map, &drums);
        let up = rises(&c, false, 12.0, |r| r.drum_pulse);
        let later = up.iter().filter(|&&t| (2.0..12.0).contains(&t)).count();
        assert!((later as f64 / 10.0 - 4.0).abs() < 0.2, "{later}");
        let plain = build_with(&grid, &map);
        for (i, &beat) in grid.beats.iter().enumerate().take(40) {
            let t = beat + 0.005;
            let r = c.frame_at(t, false).rhythm;
            let p = plain.frame_at(t, false).rhythm;
            assert_eq!(r.pulse, p.pulse, "nabız aynı");
            // Nabızla aynı ölçek (ruh hâli dahil), vuruşun gücüyle çarpılmış.
            assert!(r.pulse > 0.2);
            if i % 2 == 0 {
                assert_eq!(r.drum, DrumKind::Kick);
                assert!((r.drum_pulse - r.pulse).abs() < 1e-6);
            } else {
                assert_eq!(r.drum, DrumKind::Snare);
                assert!((r.drum_pulse - 0.5 * r.pulse).abs() < 1e-6, "güçle ölçekli");
            }
        }
    }

    #[test]
    fn faz_doku_ve_gecersiz_zaman() {
        let (c, _) = choreography(120.0, 16);
        let f = c.frame_at(1.25, false);
        assert!((f.rhythm.beat_phase - 0.5).abs() < 1e-6);
        assert!((f.rhythm.bar_phase - 0.125).abs() < 1e-6);
        assert!((0.0..=1.0).contains(&f.texture.detail) && (0.0..=1.0).contains(&f.texture.motion));
        let nan = c.frame_at(f64::NAN, false);
        assert_eq!(nan.rhythm.release, 0.0);
        let json = serde_json::to_value(f).unwrap();
        assert!(json["rhythm"]["beatPhase"].is_number() && json["atmosphere"]["theme"].is_number());
    }
}
