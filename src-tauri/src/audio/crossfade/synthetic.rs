//! Geçiş ölçümü için sentetik şarkılar (yol haritası P2): vuruşları örnek düzeyinde bilinen,
//! kayıttan alınmamış sesler. Programın içinde üretilir; depoya ses dosyası girmez.
//!
//! Her şarkı üç katmandır: sürekli bir bas tonu (20–120 Hz bandında; bas çakışmasını ölçmek
//! için), her vuruşta bir "kick" (60 Hz, üstel sönümlü, tam vuruş örneğinde sıfırdan başlar) ve
//! hafif, tohumlu beyaz gürültü (ilinti ölçümünde ton ve vuruş periyodunun belirsizliğini kaldırır).
//! Vuruş `k`'nin örneği `round((ilk vuruş + k · 60 / BPM) · hız)`'dır; doğru zaman o örneğin
//! zamanıdır.

use std::f64::consts::PI;
use std::io::Write;
use std::path::Path;

use super::super::Sample;

/// Kick'in frekansı (Hz) ve sönüm süresi (saniye; genlik `e^{−t/τ}`).
const KICK_HZ: f64 = 60.0;
const KICK_DECAY_SECS: f64 = 0.08;
/// Kick bu kadar sürer (sonrası 0; sönüm burada −54 dB'nin altında).
const KICK_SECS: f64 = 0.5;

/// Bir sentetik şarkının tarifi.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticTrack {
    pub sample_rate: u32,
    /// 1 (mono) ya da 2 (stereo; iki kanal aynı).
    pub channels: u16,
    /// Uzunluk (saniye).
    pub seconds: f64,
    /// Tempo (vuruş/dakika) ve ilk vuruşun zamanı (saniye).
    pub bpm: f64,
    pub first_beat_secs: f64,
    /// Bas tonunun frekansı (Hz) ve genliği.
    pub bass_hz: f64,
    pub bass_amp: f64,
    /// Kick'in tepe genliği.
    pub kick_amp: f64,
    /// Gürültünün genliği (tekdüze, ±) ve tohumu.
    pub noise_amp: f64,
    pub seed: u64,
}

impl SyntheticTrack {
    /// Kare sayısı.
    pub fn frames(&self) -> usize {
        (self.seconds * f64::from(self.sample_rate)).round() as usize
    }

    /// Vuruşların örnekleri (şarkının içindekiler).
    pub fn beat_frames(&self) -> Vec<usize> {
        let rate = f64::from(self.sample_rate);
        let period = 60.0 / self.bpm.max(1e-6);
        let frames = self.frames();
        (0..)
            .map(|k| ((self.first_beat_secs + k as f64 * period) * rate).round())
            .take_while(|&f| f < frames as f64)
            .filter(|&f| f >= 0.0)
            .map(|f| f as usize)
            .collect()
    }

    /// Vuruşların doğru zamanları (saniye; örneğin zamanı).
    pub fn beat_times(&self) -> Vec<f64> {
        let rate = f64::from(self.sample_rate);
        self.beat_frames()
            .into_iter()
            .map(|f| f as f64 / rate)
            .collect()
    }

    /// Örnekler (kanallar iç içe).
    pub fn samples(&self) -> Vec<Sample> {
        let rate = f64::from(self.sample_rate);
        let frames = self.frames();
        let mut mono: Vec<Sample> = (0..frames)
            .map(|n| self.bass_amp * (2.0 * PI * self.bass_hz * n as f64 / rate).sin())
            .collect();
        let kick_len = (KICK_SECS * rate) as usize;
        for beat in self.beat_frames() {
            for (i, value) in mono.iter_mut().skip(beat).take(kick_len).enumerate() {
                let t = i as f64 / rate;
                *value +=
                    self.kick_amp * (2.0 * PI * KICK_HZ * t).sin() * (-t / KICK_DECAY_SECS).exp();
            }
        }
        let mut state = self.seed.wrapping_mul(2).wrapping_add(1);
        for value in &mut mono {
            *value += self.noise_amp * (2.0 * uniform(&mut state) - 1.0);
        }
        let channels = usize::from(self.channels.max(1));
        mono.iter()
            .flat_map(|&v| std::iter::repeat_n(v, channels))
            .collect()
    }

    /// 32 bit kayan noktalı WAV olarak yazar (örnekler kayıpsız, kodlayıcı dolgusu yok).
    pub fn write_wav(&self, path: &Path) -> std::io::Result<()> {
        write_wav_f32(path, self.sample_rate, self.channels, &self.samples())
    }
}

/// M2 ölçütlerinin sentetik çifti: giden 48 kHz stereo, 120 BPM, 55 Hz bas; gelen 44,1 kHz
/// mono, 124 BPM, 82 Hz bas (aygıt 48 kHz stereoysa gelen yeniden örneklenir ve iki kanala
/// çoğaltılır). Tepe 0,46'nın altında: iki şarkının toplamı da taşma korumasına ulaşmaz.
pub fn pair(seconds: f64) -> (SyntheticTrack, SyntheticTrack) {
    let outgoing = SyntheticTrack {
        sample_rate: 48_000,
        channels: 2,
        seconds,
        bpm: 120.0,
        first_beat_secs: 0.25,
        bass_hz: 55.0,
        bass_amp: 0.15,
        kick_amp: 0.3,
        noise_amp: 0.01,
        seed: 1,
    };
    let incoming = SyntheticTrack {
        sample_rate: 44_100,
        channels: 1,
        bpm: 124.0,
        first_beat_secs: 0.1,
        bass_hz: 82.0,
        seed: 2,
        ..outgoing.clone()
    };
    (outgoing, incoming)
}

/// [0, 1) aralığında tekdüze sözde rastgele sayı (SplitMix64; tohumlu, her makinede aynı).
fn uniform(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// 32 bit kayan noktalı (IEEE float) WAV yazar; `samples` kanalları iç içe.
pub fn write_wav_f32(
    path: &Path,
    rate: u32,
    channels: u16,
    samples: &[Sample],
) -> std::io::Result<()> {
    let data_len =
        u32::try_from(samples.len() * 4).map_err(|_| std::io::Error::other("WAV için çok uzun"))?;
    let block = channels.max(1) * 4;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 4);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&3u16.to_le_bytes()); // WAVE_FORMAT_IEEE_FLOAT
    bytes.extend_from_slice(&channels.max(1).to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    bytes.extend_from_slice(&block.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for &value in samples {
        bytes.extend_from_slice(&(value as f32).to_le_bytes());
    }
    std::fs::File::create(path)?.write_all(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decode::Decoder;
    use crate::audio::test_util::temp_path;

    #[test]
    fn vuruslar_ornek_duzeyinde_bilinir() {
        let (a, b) = pair(3.0);
        // 120 BPM, 48 kHz: tam 24 000 örnekte bir, ilki 0,25 sn.
        assert_eq!(
            a.beat_frames(),
            vec![12_000, 36_000, 60_000, 84_000, 108_000, 132_000]
        );
        // 124 BPM, 44,1 kHz: periyot 21 338,71 örnek, yuvarlanarak.
        let frames = b.beat_frames();
        assert_eq!(frames[0], 4_410);
        assert_eq!(frames[1], 25_749); // 4410 + 21338,71
        assert_eq!(
            frames[5],
            (4_410.0f64 + 5.0 * 2_646_000.0 / 124.0).round() as usize
        );
        assert_eq!(b.beat_times()[1], 25_749.0 / 44_100.0);
        // Kick tam vuruş örneğinde sıfırdan başlar: önceki örnekte yalnızca bas ve gürültü.
        let samples = a.samples();
        assert_eq!(samples.len(), 2 * 144_000);
        assert_eq!(samples[0], samples[1], "stereo kanallar aynı");
        let quiet = SyntheticTrack {
            bass_amp: 0.0,
            noise_amp: 0.0,
            ..a.clone()
        }
        .samples();
        assert_eq!(quiet[2 * 11_999], 0.0);
        assert_eq!(quiet[2 * 12_000], 0.0);
        assert!(quiet[2 * 12_001] > 0.0);
        // Aynı tohum aynı ses.
        assert_eq!(a.samples(), samples);
        assert!(samples.iter().all(|v| v.abs() <= 0.46));
    }

    #[test]
    fn kayan_noktali_wav_kayipsiz_okunur() {
        let (_, b) = pair(1.0);
        let path = temp_path("sentetik.wav");
        b.write_wav(&path).unwrap();
        let mut decoder = Decoder::open(&path).unwrap();
        assert_eq!(decoder.info().sample_rate, 44_100);
        assert_eq!(decoder.info().channels, 1);
        let mut decoded = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            decoded.extend_from_slice(chunk);
        }
        let want = b.samples();
        assert_eq!(decoded.len(), want.len());
        for (got, want) in decoded.iter().zip(&want) {
            assert!((got - want).abs() < 1e-7, "{got} != {want}");
        }
        std::fs::remove_file(path).ok();
    }
}
