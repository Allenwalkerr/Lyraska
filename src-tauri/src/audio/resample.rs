//! Şarkıyı ses aygıtının biçimine çevirme: örnekleme hızı ve kanal sayısı.
//!
//! Windows paylaşımlı modda ses motoru aygıtın kendi hızında (genellikle 48 kHz)
//! çalışır. Şarkı başka hızdaysa (ör. 44,1 kHz) dönüştürmeyi Windows'a bırakmak
//! yerine burada, yüksek kaliteli bir FFT yeniden örnekleyiciyle (`rubato`,
//! Blackman-Harris pencereli; geçiş bandı ~20 kHz'e kadar düz) yaparız. Böylece
//! Windows ses motoru sese hiç dokunmaz.
//!
//! Tek kanallı (mono) şarkılar iki kanala çoğaltılır: Windows'un mono akışı
//! hangi hoparlöre vereceği aygıta göre değişir.
//!
//! Hız (varispeed): akıllı geçişte gelen şarkı, giden şarkının temposuna ≤ %2 oranında hızlandırılıp
//! yavaşlatılabilir ([`Converter::with_speed`]). Şarkı, hızıyla çarpılmış bir örnekleme hızında
//! okunur gibi aygıtın hızına çevrilir (perde de aynı oranda kayar). Oran tam sayı hızlarla
//! ifade edilemeyeceğinden (FFT boyutu patlar) bu durumda rubato'nun sinc ara değerleyicisi
//! (`Async`, keyfi oran) kullanılır; hız 1 iken eski FFT yolu aynen sürer.
//!
//! Zaman germe (P6, [`Converter::with_tempo`]): hız varispeed yerine germeyle uygulanabilir. Şarkı önce
//! aygıtın hızına hızsız çevrilir, sonra perdesi korunarak gerilir ([`super::stretch::StreamStretch`]). Zaman
//! eşlemesi varispeed'inkiyle aynıdır (çıkışın `i`. karesi şarkının `i · speed · rate_in / rate_out`. karesi),
//! toplam uzunluk da: yalnızca perde değişmez (`docs/arastirma/p6-germe/BAGLAMA.md`).
//!
//! Çözücü iş parçacığında çalışır (gerçek zamanlı değil); bellek ayırabilir.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, Fft, FixedAsync, FixedSync, Indexing, Resampler, SincInterpolationParameters,
    WindowFunction,
};

use std::time::{Duration, Instant};

use super::stretch::StreamStretch;
use super::{AudioError, Sample};

/// Yeniden örnekleyicinin işlediği blok (giriş karesi).
const CHUNK_FRAMES: usize = 2048;
/// Hızlı (varispeed) dönüşümde sinc süzgecinin uzunluğu: 256, rubato'nun önerdiği başlangıç;
/// otomatik kesim, pencerenin yan lobu kadar yansıma bırakır.
const SPEED_SINC_LEN: usize = 256;

/// Şarkı biçiminden aygıt biçimine dönüştürücü.
pub struct Converter {
    channels_in: usize,
    channels_out: usize,
    resampler: Option<Box<dyn Resampler<Sample>>>,
    /// Yeniden örnekleyiciye verilmeyi bekleyen (kanal çevrilmiş) giriş.
    input: Vec<Sample>,
    /// Bir bloğun çıktısı.
    block: Vec<Sample>,
    /// Çağırana verilen çıktı.
    output: Vec<Sample>,
    /// Başta atılacak gecikme karesi (yeniden örnekleyicinin gecikmesi).
    delay_left: usize,
    /// Şimdiye kadar alınan giriş ve verilen çıkış karesi (sondaki uzunluk için).
    frames_in: u64,
    frames_out: u64,
    rate_in: u32,
    /// Çıkış karesi / giriş karesi (hız dahil): `rate_out / (rate_in · speed)`.
    ratio: f64,
    /// Yeniden örnekleyicinin oranı: varispeed'de `ratio`, germede hızsız `rate_out / rate_in`.
    resample_ratio: f64,
    /// Germe (P6): yeniden örnekleyicinin çıktısı perdesi korunarak gerilir; `None`: germe yok.
    stretch: Option<StreamStretch>,
    /// Germeden geçen yeniden örnekleyici çıktısı (bir dilim).
    unstretched: Vec<Sample>,
    /// Germenin verdiği toplam kare (sondaki uzunluk için).
    stretched_out: u64,
    /// Hız uygulanıyor mu (1'den farklı)?
    sped: bool,
    /// Germeye harcanan toplam süre (F1: gerçek zaman katsayısı; [`Self::stretch_load`]).
    stretch_busy: Duration,
    /// Çıkış örnekleme hızı (germenin verdiği karenin süresi için).
    rate_out: u32,
}

/// Germenin yükü (P6 ön kaydı F1): germeye harcanan geçen süre (duvar saati; iş parçacığı bekletilirse
/// katsayı yüksek çıkar, bütçe için temkinli yön) ve gerilen sesin süresi. Ölçüm çözme iş parçacığında,
/// dilim başına iki saat okumasıyla (ses çıkış geri çağrısında değil).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchLoad {
    pub busy_secs: f64,
    pub audio_secs: f64,
    /// Germenin hızı (gelen şarkının çalma hızı; 1,03 = %3 hızlı).
    pub speed: f64,
}

/// Bundan kısa gerilen seste katsayı germenin ısınmasıyla şişer (iptal edilen geçiş, kör testin kesiti):
/// satır "kısa ölçüm" diye işaretlenir.
const SHORT_STRETCH_SECS: f64 = 30.0;

impl StretchLoad {
    /// Günlük satırı: sahibinin işlemcisinde katsayı buradan okunur (kabul: Ryzen'de ≤ 0,2).
    pub fn log_line(&self) -> String {
        let decimal = |value: f64, digits: usize| format!("{value:.digits$}").replace('.', ",");
        let factor = if self.audio_secs > 0.0 {
            decimal(self.busy_secs / self.audio_secs, 4)
        } else {
            "—".to_owned()
        };
        let short = if self.audio_secs < SHORT_STRETCH_SECS {
            " (kısa ölçüm: ısınma katsayıyı şişirir)"
        } else {
            ""
        };
        format!(
            "Zaman germe (hız {}): {} sn ses, {} sn işlem, gerçek zaman katsayısı {factor}{short}",
            decimal(self.speed, 3),
            decimal(self.audio_secs, 1),
            decimal(self.busy_secs, 3)
        )
    }
}

impl Converter {
    pub fn new(
        rate_in: u32,
        channels_in: usize,
        rate_out: u32,
        channels_out: usize,
    ) -> Result<Self, AudioError> {
        Self::with_speed(rate_in, channels_in, rate_out, channels_out, 1.0)
    }

    /// [`Self::new`] ile aynı, ama şarkı `speed` kat hızlı çalınır (1,02: %2 hızlı ve perde ≈ 34
    /// sent yukarıda). `speed` 1'e çok yakınsa (< 1e-9) ya da geçersizse hız uygulanmaz. Çıkışın
    /// `i`. karesi şarkının `i · speed · rate_in / rate_out`. karesine denk gelir.
    pub fn with_speed(
        rate_in: u32,
        channels_in: usize,
        rate_out: u32,
        channels_out: usize,
        speed: f64,
    ) -> Result<Self, AudioError> {
        Self::with_tempo(rate_in, channels_in, rate_out, channels_out, speed, false)
    }

    /// [`Self::with_speed`] ile aynı zaman eşlemesi ve uzunluk; `stretch` ise hız varispeed yerine zaman
    /// germeyle uygulanır (perde aynı kalır). Hız 1 iken ikisi de [`Self::new`].
    pub fn with_tempo(
        rate_in: u32,
        channels_in: usize,
        rate_out: u32,
        channels_out: usize,
        speed: f64,
        stretch: bool,
    ) -> Result<Self, AudioError> {
        let speed = if speed.is_finite() && speed > 0.0 && (speed - 1.0).abs() >= 1e-9 {
            speed
        } else {
            1.0
        };
        let ratio = f64::from(rate_out) / (f64::from(rate_in) * speed);
        let stretch = if stretch && speed != 1.0 {
            Some(
                StreamStretch::new(rate_out, channels_out.max(1), speed)
                    .map_err(|e| AudioError::Output(e.to_string()))?,
            )
        } else {
            None
        };
        // Germede yeniden örnekleyici hızsızdır; hızı germe uygular.
        let resample_speed = if stretch.is_some() { 1.0 } else { speed };
        let resample_ratio = f64::from(rate_out) / (f64::from(rate_in) * resample_speed);
        let resampler: Option<Box<dyn Resampler<Sample>>> = if resample_speed != 1.0 {
            let params =
                SincInterpolationParameters::new(SPEED_SINC_LEN, WindowFunction::BlackmanHarris2);
            Some(Box::new(
                Async::<Sample>::new_sinc(
                    resample_ratio,
                    1.0,
                    &params,
                    CHUNK_FRAMES,
                    channels_out.max(1),
                    FixedAsync::Input,
                )
                .map_err(|e| AudioError::Output(format!("yeniden örnekleyici kurulamadı: {e}")))?,
            ))
        } else if rate_in == rate_out {
            None
        } else {
            Some(Box::new(
                Fft::<Sample>::new_custom(
                    rate_in as usize,
                    rate_out as usize,
                    CHUNK_FRAMES,
                    1,
                    channels_out,
                    WindowFunction::BlackmanHarris2,
                    FixedSync::Input,
                )
                .map_err(|e| AudioError::Output(format!("yeniden örnekleyici kurulamadı: {e}")))?,
            ))
        };
        let delay_left = resampler.as_ref().map_or(0, |r| r.output_delay());
        Ok(Self {
            channels_in: channels_in.max(1),
            channels_out: channels_out.max(1),
            resampler,
            input: Vec::new(),
            block: Vec::new(),
            output: Vec::new(),
            delay_left,
            frames_in: 0,
            frames_out: 0,
            rate_in,
            ratio,
            resample_ratio,
            stretch,
            unstretched: Vec::new(),
            stretched_out: 0,
            sped: speed != 1.0,
            stretch_busy: Duration::ZERO,
            rate_out,
        })
    }

    /// Aygıta gidecek kanal sayısı: mono iki kanala çoğaltılır, diğerleri aynen.
    pub fn output_channels(channels_in: usize) -> usize {
        if channels_in == 1 {
            2
        } else {
            channels_in
        }
    }

    /// Sıradaki şarkı bu dönüştürücüden kesintisiz geçebilir mi (aynı hız ve kanal sayısı)?
    /// Geçebiliyorsa iki şarkı tek bir akış gibi dönüştürülür: sınırda dalga kopmaz. Hızlı
    /// (varispeed) dönüştürücü bir sonraki şarkıya geçmez: o şarkı kendi hızında çalınır.
    pub fn continues(&self, rate_in: u32, channels_in: usize) -> bool {
        !self.sped && self.rate_in == rate_in && self.channels_in == channels_in.max(1)
    }

    /// Şimdiye kadar verilen girişin aygıt hızındaki uzunluğu (kare, dönüştürücünün ilk
    /// çıkış karesinden). Sıradaki şarkı aynı dönüştürücüden geçerse çıkışta tam bu karede
    /// başlar (yeniden örnekleyicinin gecikmesi başta atıldığı için çıkış girişle hizalıdır).
    pub fn input_end_frame(&self) -> u64 {
        if self.resampler.is_none() && self.stretch.is_none() {
            return self.frames_in;
        }
        (self.frames_in as f64 * self.ratio).round() as u64
    }

    /// Bir dilim şarkı örneğini dönüştürür; hazır çıktıyı döndürür (boş olabilir).
    pub fn process(&mut self, chunk: &[Sample]) -> Result<&[Sample], AudioError> {
        self.output.clear();
        let frames = chunk.len() / self.channels_in;
        self.frames_in += frames as u64;
        if self.resampler.is_none() {
            map_channels(chunk, self.channels_in, self.channels_out, &mut self.output);
            self.frames_out += frames as u64;
        } else {
            map_channels(chunk, self.channels_in, self.channels_out, &mut self.input);
            self.run_blocks(false)?;
        }
        self.run_stretch(false)?;
        Ok(&self.output)
    }

    /// Şarkı bitince kalan örnekleri verir. Toplam uzunluk giriş süresine denk gelir.
    pub fn finish(&mut self) -> Result<&[Sample], AudioError> {
        self.output.clear();
        if self.resampler.is_some() {
            self.run_blocks(true)?;
        }
        self.run_stretch(true)?;
        Ok(&self.output)
    }

    /// Germe açıksa `output`'taki (yeniden örneklenmiş) dilimi gerer ve yerine koyar. Sonda toplam uzunluk
    /// varispeed'inkine (`round(frames_in · ratio)`) eşitlenir: eksik kalan sessizlikle tamamlanır, fazlası atılır.
    fn run_stretch(&mut self, flush: bool) -> Result<(), AudioError> {
        if self.stretch.is_none() {
            return Ok(());
        }
        let started = Instant::now();
        let result = self.stretch_chunk(flush);
        self.stretch_busy += started.elapsed();
        result
    }

    /// Germenin yükü; germe yoksa `None`.
    pub fn stretch_load(&self) -> Option<StretchLoad> {
        self.stretch.as_ref()?;
        Some(StretchLoad {
            busy_secs: self.stretch_busy.as_secs_f64(),
            audio_secs: self.stretched_out as f64 / f64::from(self.rate_out.max(1)),
            // Germede yeniden örnekleyici hızsız: hız iki oranın bölümü.
            speed: self.resample_ratio / self.ratio,
        })
    }

    /// Bırakılırken günlüğe yazılacak satır: yalnızca germe ses verdiyse.
    fn drop_log_line(&self) -> Option<String> {
        self.stretch_load()
            .filter(|l| l.audio_secs > 0.0)
            .map(|l| l.log_line())
    }

    fn stretch_chunk(&mut self, flush: bool) -> Result<(), AudioError> {
        let Some(stretch) = self.stretch.as_mut() else {
            return Ok(());
        };
        let channels = self.channels_out;
        // Boşaltılmış germeye boş dilim: çıktı yok (varispeed'deki gibi; çözme döngüsü pencerede biten
        // şarkının dönüştürücüsünü ikinci kez boşaltır). Boş olmayan dilim aşağıda hata verir.
        if stretch.is_finished() && self.output.is_empty() {
            return Ok(());
        }
        std::mem::swap(&mut self.output, &mut self.unstretched);
        self.output.clear();
        stretch
            .push(&self.unstretched)
            .map_err(|e| AudioError::Output(e.to_string()))?;
        self.unstretched.clear();
        if flush {
            stretch.finish();
        }
        stretch.pull(&mut self.output);
        let mut frames = (self.output.len() / channels) as u64;
        if flush {
            let expected = (self.frames_in as f64 * self.ratio).round() as u64;
            let total = self.stretched_out + frames;
            if total > expected {
                let keep = frames.saturating_sub(total - expected);
                self.output.truncate(keep as usize * channels);
                frames = keep;
            } else {
                self.output.resize(
                    self.output.len() + (expected - total) as usize * channels,
                    0.0,
                );
                frames += expected - total;
            }
        }
        self.stretched_out += frames;
        Ok(())
    }

    fn run_blocks(&mut self, flush: bool) -> Result<(), AudioError> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        let channels = self.channels_out;
        let expected_total = (self.frames_in as f64 * self.resample_ratio).round() as u64;
        loop {
            let need = resampler.input_frames_next();
            let available = self.input.len() / channels;
            let partial = if available >= need {
                None
            } else if flush && (available > 0 || self.frames_out < expected_total) {
                Some(available)
            } else {
                break;
            };

            // Kısmi blokta giriş tamponu yine tam blok boyunda olmalı.
            self.input
                .resize(self.input.len().max(need * channels), 0.0);
            self.block
                .resize(resampler.output_frames_max() * channels, 0.0);
            let input = InterleavedSlice::new(&self.input[..need * channels], channels, need)
                .map_err(|e| AudioError::Output(e.to_string()))?;
            let capacity = self.block.len() / channels;
            let mut output = InterleavedSlice::new_mut(&mut self.block, channels, capacity)
                .map_err(|e| AudioError::Output(e.to_string()))?;
            let indexing = partial.map(|n| Indexing::new().partial_len(n));
            let (_, written) = resampler
                .process_into_buffer(&input, &mut output, indexing.as_ref())
                .map_err(|e| AudioError::Output(e.to_string()))?;

            let consumed = partial.unwrap_or(need);
            self.input.drain(..consumed * channels);
            if partial.is_some() {
                self.input.clear();
            }

            let mut produced = &self.block[..written * channels];
            let skip = self.delay_left.min(written);
            self.delay_left -= skip;
            produced = &produced[skip * channels..];
            if flush {
                // Sonda giriş süresinden uzun çıktı verme (yeniden örnekleyicinin kuyruğu).
                let room = expected_total.saturating_sub(self.frames_out) as usize;
                produced = &produced[..produced.len().min(room * channels)];
            }
            self.frames_out += (produced.len() / channels) as u64;
            self.output.extend_from_slice(produced);
            if flush && self.frames_out >= expected_total {
                break;
            }
        }
        Ok(())
    }
}

/// Kanal çevirme: mono → stereo çoğaltma; kanal sayısı aynıysa kopyalama.
fn map_channels(input: &[Sample], from: usize, to: usize, out: &mut Vec<Sample>) {
    if from == to {
        out.extend_from_slice(input);
        return;
    }
    for frame in input.chunks_exact(from) {
        for channel in 0..to {
            out.push(frame[channel.min(from - 1)]);
        }
    }
}

/// Gerilen dönüştürücü bırakılınca (şarkı bitti, sonrakine geçildi, oturum kapandı) yükü günlüğe tek satır
/// yazılır (F1). Dönüştürücü yalnızca çözme ve çevrimdışı iş parçacıklarında yaşar; ses çıkış geri çağrısına
/// girmez. Günlük açık değilse (testler) yazma yok sayılır.
impl Drop for Converter {
    fn drop(&mut self) {
        if let Some(line) = self.drop_log_line() {
            crate::diagnostics::info(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::fit;
    use std::f64::consts::PI;

    fn sine(freq: f64, rate: u32, frames: usize) -> Vec<Sample> {
        (0..frames)
            .map(|i| (2.0 * PI * freq * i as f64 / f64::from(rate)).sin() * 0.5)
            .collect()
    }

    fn convert_all(converter: &mut Converter, input: &[Sample], chunk: usize) -> Vec<Sample> {
        let mut out = Vec::new();
        for piece in input.chunks(chunk) {
            out.extend_from_slice(converter.process(piece).unwrap());
        }
        out.extend_from_slice(converter.finish().unwrap());
        out
    }

    #[test]
    fn ayni_hizda_dokunmaz_mono_ikiye_cogalir() {
        let mut same = Converter::new(44_100, 2, 44_100, 2).unwrap();
        let input: Vec<Sample> = (0..100).map(|i| i as f64 / 100.0).collect();
        assert_eq!(convert_all(&mut same, &input, 33), input);

        let mut mono = Converter::new(48_000, 1, 48_000, 2).unwrap();
        let out = convert_all(&mut mono, &[0.1, 0.2, 0.3], 2);
        assert_eq!(out, vec![0.1, 0.1, 0.2, 0.2, 0.3, 0.3]);
        assert_eq!(Converter::output_channels(1), 2);
        assert_eq!(Converter::output_channels(6), 6);
    }

    #[test]
    fn yuksek_kaliteli_donusum_ton_ve_tizi_korur() {
        for (from, to) in [
            (44_100, 48_000),
            (48_000, 44_100),
            (96_000, 48_000),
            (22_050, 48_000),
        ] {
            for freq in [1000.0, 10_000.0, 19_000.0] {
                if freq > f64::from(from.min(to)) * 0.45 {
                    continue;
                }
                let input = sine(freq, from, from as usize * 2);
                let mut converter = Converter::new(from, 1, to, 1).unwrap();
                let out = convert_all(&mut converter, &input, 1000);
                // Süre korunur.
                let expected =
                    (input.len() as f64 * f64::from(to) / f64::from(from)).round() as usize;
                assert_eq!(out.len(), expected, "{from}→{to}");
                // Kenarları bırakıp ortayı ölç: frekans (ton) aynı, genlik aynı, bozulma yok.
                let middle = &out[to as usize / 4..out.len() - to as usize / 4];
                let (amplitude, noise_db) = fit(middle, freq, to);
                let loss_db = 20.0 * (amplitude / 0.5).log10();
                assert!(
                    loss_db.abs() < 0.1,
                    "{from}→{to} {freq} Hz: {loss_db:.3} dB"
                );
                assert!(
                    noise_db < -100.0,
                    "{from}→{to} {freq} Hz: bozulma {noise_db:.1} dB"
                );
            }
        }
    }

    #[test]
    fn yeni_hizin_siniri_ustundeki_tonlar_bastirilir() {
        // 48 kHz'teki 23 kHz ton, 44,1 kHz'e inerken (sınır 22,05 kHz) duyulabilir bir
        // yansımaya (21,1 kHz) dönüşmemeli; sınırın altındaki 20 kHz ise yerinde kalmalı.
        let (from, to) = (48_000u32, 44_100u32);
        let rms_db = |signal: &[Sample]| {
            let mean = signal.iter().map(|x| x * x).sum::<f64>() / signal.len() as f64;
            10.0 * mean.log10()
        };
        let reference = rms_db(&sine(1000.0, from, from as usize));
        for (freq, keep) in [(23_000.0, false), (20_000.0, true)] {
            let input = sine(freq, from, from as usize * 2);
            let mut converter = Converter::new(from, 1, to, 1).unwrap();
            let out = convert_all(&mut converter, &input, 1000);
            let middle = &out[to as usize / 4..out.len() - to as usize / 4];
            let level = rms_db(middle) - reference;
            if keep {
                assert!(level.abs() < 0.1, "{freq} Hz: {level:.2} dB");
            } else {
                assert!(level < -MIN_ALIAS_REJECTION_DB, "{freq} Hz: {level:.1} dB");
            }
        }
    }

    /// Sınırın üstündeki tonların en az bu kadar bastırılması beklenir (dB).
    const MIN_ALIAS_REJECTION_DB: f64 = 140.0;

    #[test]
    fn gecikme_telafi_edilir() {
        // 0,5. saniyedeki tek darbe çıkışta da 0,5. saniyede olmalı (konum ve senkron için).
        let (from, to) = (44_100u32, 48_000u32);
        let mut input = vec![0.0; from as usize];
        input[from as usize / 2] = 1.0;
        let mut converter = Converter::new(from, 1, to, 1).unwrap();
        let out = convert_all(&mut converter, &input, 777);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        assert!(
            (peak as i64 - to as i64 / 2).abs() <= 1,
            "darbe {peak}. örnekte"
        );
    }

    #[test]
    fn hizli_donusum_sureyi_tonu_ve_konumu_hiz_kadar_kaydirir() {
        for (from, to, speed) in [
            (44_100u32, 48_000u32, 1.02),
            (48_000, 48_000, 0.98),
            (44_100, 44_100, 1.0163),
        ] {
            let freq = 2000.0;
            let input = sine(freq, from, from as usize * 3);
            let mut converter = Converter::with_speed(from, 1, to, 1, speed).unwrap();
            let out = convert_all(&mut converter, &input, 1000);
            let ratio = f64::from(to) / (f64::from(from) * speed);
            let expected = (input.len() as f64 * ratio).round() as usize;
            assert_eq!(out.len(), expected, "{from}→{to} ×{speed}: süre");
            // Ton hız kadar kayar: perde = frekans × hız.
            let middle = &out[to as usize / 2..out.len() - to as usize / 2];
            let (amplitude, noise_db) = fit(middle, freq * speed, to);
            assert!(
                (20.0 * (amplitude / 0.5).log10()).abs() < 0.1,
                "{from}→{to} ×{speed}: genlik {amplitude}"
            );
            assert!(
                noise_db < -90.0,
                "{from}→{to} ×{speed}: bozulma {noise_db:.1} dB"
            );
        }
    }

    #[test]
    fn hizli_donusumde_darbe_hiza_gore_yerinde() {
        // Girişte 1,5. saniyedeki darbe çıkışta 1,5 / hız saniyesinde (konum şarkı zamanı kalır).
        let (from, to, speed) = (44_100u32, 48_000u32, 1.02);
        let mut input = vec![0.0; from as usize * 3];
        input[from as usize * 3 / 2] = 1.0;
        let mut converter = Converter::with_speed(from, 1, to, 1, speed).unwrap();
        let out = convert_all(&mut converter, &input, 777);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let want = 1.5 / speed * f64::from(to);
        assert!(
            (peak as f64 - want).abs() <= 1.5,
            "darbe {peak}, beklenen {want}"
        );
        assert_eq!(converter.input_end_frame(), out.len() as u64);
    }

    #[test]
    fn hizli_donusturucu_sonrakine_gecmez_hiz_bir_eski_yolu_kullanir() {
        let plain = Converter::with_speed(44_100, 2, 48_000, 2, 1.0).unwrap();
        assert!(plain.continues(44_100, 2));
        let sped = Converter::with_speed(44_100, 2, 48_000, 2, 1.01).unwrap();
        assert!(!sped.continues(44_100, 2));
        // Geçersiz hız yok sayılır.
        assert!(Converter::with_speed(44_100, 2, 48_000, 2, f64::NAN)
            .unwrap()
            .continues(44_100, 2));
        // Hız 1 iken çıktı `new` ile bit bit aynı.
        let input = sine(500.0, 44_100, 20_000);
        let a = convert_all(
            &mut Converter::new(44_100, 1, 48_000, 1).unwrap(),
            &input,
            999,
        );
        let b = convert_all(
            &mut Converter::with_speed(44_100, 1, 48_000, 1, 1.0).unwrap(),
            &input,
            999,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn germeli_donusum_sureyi_hiz_kadar_kaydirir_tonu_korur() {
        for (from, to, speed) in [
            (44_100u32, 48_000u32, 1.02),
            (48_000, 48_000, 0.98),
            (44_100, 44_100, 1.0163),
        ] {
            let freq = 2000.0;
            let input = sine(freq, from, from as usize * 3);
            let mut converter = Converter::with_tempo(from, 1, to, 1, speed, true).unwrap();
            let out = convert_all(&mut converter, &input, 1000);
            // Süre varispeed'inkiyle aynı (zaman eşlemesi aynı).
            let mut varispeed = Converter::with_speed(from, 1, to, 1, speed).unwrap();
            let reference = convert_all(&mut varispeed, &input, 1000);
            assert_eq!(out.len(), reference.len(), "{from}→{to} ×{speed}: süre");
            assert_eq!(converter.input_end_frame(), out.len() as u64);
            // Ton korunur: perde kaymaz (varispeed'de frekans × hız olurdu).
            let middle = &out[to as usize / 2..out.len() - to as usize / 2];
            let (kept, noise_db) = fit(middle, freq, to);
            let (shifted, _) = fit(middle, freq * speed, to);
            // Germe saydam değil: sinüste kalan ≈ −49 … −51 dB (varispeed'de < −90 dB); bozulma sınırı.
            assert!(
                noise_db < -45.0,
                "{from}→{to} ×{speed}: kalan {noise_db:.1} dB"
            );
            assert!(
                (20.0 * (kept / 0.5).log10()).abs() < 1.0,
                "{from}→{to} ×{speed}: genlik {kept}"
            );
            assert!(shifted < 0.1 * kept, "{from}→{to} ×{speed}: perde kaymış");
        }
    }

    #[test]
    fn germeli_donusumde_darbe_hiza_gore_yerinde_parca_boyundan_bagimsiz() {
        // Girişte 1,5. saniyedeki darbe çıkışta 1,5 / hız saniyesinde (varispeed'deki yer; gecikme yok).
        let (from, to, speed) = (44_100u32, 48_000u32, 1.02);
        let mut input = vec![0.0; from as usize * 3];
        for (k, v) in input[from as usize * 3 / 2..][..32].iter_mut().enumerate() {
            *v = (1.0 - k as f64 / 32.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
        }
        let run = |chunk: usize| {
            let mut converter = Converter::with_tempo(from, 1, to, 1, speed, true).unwrap();
            let out = convert_all(&mut converter, &input, chunk);
            assert_eq!(converter.input_end_frame(), out.len() as u64);
            out
        };
        let out = run(777);
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let want = 1.5 / speed * f64::from(to);
        let error_ms = (peak as f64 - want) / f64::from(to) * 1000.0;
        assert!(
            error_ms.abs() < 0.6,
            "darbe {peak}, beklenen {want} ({error_ms} ms)"
        );
        for chunk in [1usize, 4_096, 50_000] {
            assert_eq!(run(chunk), out, "parça {chunk}");
        }
    }

    #[test]
    fn ikinci_bosaltma_ve_sonraki_bos_islem_hata_vermez() {
        // Çözme döngüsü pencerede biten şarkının dönüştürücüsünü ikinci kez boşaltır; varispeed'de bu boş
        // çıktıdır, germede de öyle olmalı (hata çalmayı durdurur).
        let input: Vec<Sample> = (0..4_000).map(|i| (i as f64 * 0.05).sin() * 0.3).collect();
        for stretch in [false, true] {
            let mut c = Converter::with_tempo(44_100, 1, 48_000, 2, 1.02, stretch).unwrap();
            c.process(&input).unwrap();
            c.finish().unwrap();
            assert!(
                c.finish().unwrap().is_empty(),
                "germe {stretch}: ikinci boşaltma"
            );
            assert!(
                c.process(&[]).unwrap().is_empty(),
                "germe {stretch}: boş işlem"
            );
        }
    }

    #[test]
    fn germeli_donusturucu_sonrakine_gecmez_hiz_bir_ve_kapaliyken_eski_yol() {
        let stretched = Converter::with_tempo(44_100, 2, 48_000, 2, 1.01, true).unwrap();
        assert!(!stretched.continues(44_100, 2));
        let input = sine(500.0, 44_100, 20_000);
        let plain = convert_all(
            &mut Converter::new(44_100, 1, 48_000, 1).unwrap(),
            &input,
            999,
        );
        // Hız 1: germe kurulmaz, `new` ile bit bit aynı (ve sonrakine geçer).
        let mut one = Converter::with_tempo(44_100, 1, 48_000, 1, 1.0, true).unwrap();
        assert!(one.continues(44_100, 1));
        assert_eq!(convert_all(&mut one, &input, 999), plain);
        // Germe kapalı: `with_speed` ile bit bit aynı.
        let a = convert_all(
            &mut Converter::with_tempo(44_100, 1, 48_000, 1, 1.01, false).unwrap(),
            &input,
            999,
        );
        let b = convert_all(
            &mut Converter::with_speed(44_100, 1, 48_000, 1, 1.01).unwrap(),
            &input,
            999,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn germenin_yuku_olculur_varispeedde_olcu_yok() {
        // F1 (P6 ön kaydı): germenin gerçek zaman katsayısı = germeye harcanan süre / gerilen sesin süresi.
        let input = sine(1000.0, 48_000, 48_000 * 2);
        let mut stretched = Converter::with_tempo(48_000, 1, 48_000, 1, 1.03, true).unwrap();
        let out = convert_all(&mut stretched, &input, 1024);
        let load = stretched.stretch_load().unwrap();
        // Ses süresi: germenin verdiği kare (sondaki eşitlemeyle) = çıktının tamamı.
        assert!(
            (load.audio_secs - out.len() as f64 / 48_000.0).abs() < 1e-9,
            "{load:?}"
        );
        assert!(
            load.busy_secs > 0.0 && load.busy_secs.is_finite(),
            "{load:?}"
        );
        let line = load.log_line();
        assert!(line.starts_with("Zaman germe (hız 1,030): "), "{line}");
        assert!(line.contains("sn ses"), "{line}");
        assert!(line.contains("gerçek zaman katsayısı"), "{line}");
        // Varispeed ve hızsız dönüştürücüde germe yok: ölçü de yok.
        let mut varispeed = Converter::with_speed(48_000, 1, 48_000, 1, 1.03).unwrap();
        convert_all(&mut varispeed, &input, 1024);
        assert_eq!(varispeed.stretch_load(), None);
        let mut plain = Converter::with_tempo(48_000, 1, 48_000, 1, 1.0, true).unwrap();
        convert_all(&mut plain, &input, 1024);
        assert_eq!(plain.stretch_load(), None);
    }

    #[test]
    fn germe_yuku_satiri_katsayiyi_ve_sureleri_yazar() {
        let line = StretchLoad {
            busy_secs: 2.5,
            audio_secs: 250.0,
            speed: 1.03,
        }
        .log_line();
        assert_eq!(
            line,
            "Zaman germe (hız 1,030): 250,0 sn ses, 2,500 sn işlem, gerçek zaman katsayısı 0,0100"
        );
        let short = StretchLoad {
            busy_secs: 1.0,
            audio_secs: 3.0,
            speed: 0.97,
        };
        assert!(short
            .log_line()
            .ends_with("(kısa ölçüm: ısınma katsayıyı şişirir)"));
        let empty = StretchLoad {
            busy_secs: 0.0,
            audio_secs: 0.0,
            speed: 1.0,
        };
        assert!(
            empty.log_line().contains("katsayısı —"),
            "{}",
            empty.log_line()
        );
    }

    #[test]
    fn germeli_donusturucu_birakilinca_yalnizca_ses_verdiyse_satir_yazar() {
        // İşlenmemiş germeli dönüştürücü: satır yok.
        let fresh = Converter::with_tempo(48_000, 1, 48_000, 1, 1.03, true).unwrap();
        assert_eq!(fresh.drop_log_line(), None);
        // Yarıda bırakılan (iptal edilen geçiş, `finish` yok): verdiği kadarı sayılır, hız doğru.
        let input = sine(1000.0, 48_000, 48_000);
        let mut half = Converter::with_tempo(44_100, 1, 48_000, 1, 1.03, true).unwrap();
        let mut given = 0usize;
        for chunk in input.chunks(1024) {
            given += half.process(chunk).unwrap().len();
        }
        let load = half.stretch_load().unwrap();
        assert!(
            (load.audio_secs - given as f64 / 48_000.0).abs() < 1e-9,
            "{load:?}"
        );
        assert!((load.speed - 1.03).abs() < 1e-12, "{load:?}");
        assert!(given > 0 && half.drop_log_line().is_some());
        // Germesiz: satır yok.
        let mut plain = Converter::with_speed(48_000, 1, 48_000, 1, 1.03).unwrap();
        plain.process(&input).unwrap();
        assert_eq!(plain.drop_log_line(), None);
    }
}
