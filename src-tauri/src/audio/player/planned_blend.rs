//! Planlı geçiş (yol haritası P4b): giden şarkı planın çıkış noktasından kısılır, gelen şarkı
//! giriş noktasından (seek) ve gerekirse hız oranıyla (varispeed) açılıp örtüşme boyunca
//! **akıtılarak** karıştırılır; örtüşme bitince giden şarkının kalanı atılır, gelen şarkı çalmaya
//! kendi dönüştürücüsüyle devam eder.
//!
//! Bekletmeli düz geçişten ([`crate::audio::crossfade::TailHold`]) farkı: giden şarkının sonu
//! değil, ortasında bir pencere karıştırılır; bu yüzden hiçbir şey beklemez. Pencere başına gelince
//! gelen şarkı açılır ve giden şarkının her çözülen dilimiyle aynı uzunlukta gelen şarkı dilimi
//! çözülüp karıştırılır ([`crate::audio::crossfade::mix_range`]); bellek dilim kadardır ve halka
//! tampon beslenmeye devam eder (uzun örtüşmede de takılma riski yok).
//!
//! Çıkış efekti (P7): seçildiyse ([`OutroEffect`]) giden şarkı karışımdan ve bas takasından önce süzgeç
//! süpürmesinden ya da yankılı çıkıştan geçer; gelen şarkıya dokunulmaz. Varsayılan efekt yok.
//!
//! Hız (P6): gelen şarkının hızı varispeed ya da zaman germeyle ([`TempoMatch`]) uygulanır; zaman eşlemesi ikisinde
//! aynı, germede perde korunur. Germe dönüştürücünün içinde ([`Converter::with_tempo`]); pencere bitince de sürer.
//!
//! Gerçek zamanlı ses iş parçacığına dokunmaz: her şey çözme iş parçacığında.
//!
//! Yarım kalma: pencere başlamadan sıradaki değişirse, açılamazsa ya da albüm sırasına dönerse
//! plan bırakılır ve bekletmeli düz geçiş (ya da boşluksuz geçiş) devralır; çıkışta hiçbir örnek
//! kaybolmaz.

use super::decode_thread::blend_ratio;
use super::next_track::{attach_blend, open_next};
use super::session::SharedState;
use crate::audio::crossfade::bass_swap::BassSwap;
use crate::audio::crossfade::echo_out::EchoOut;
use crate::audio::crossfade::filter_sweep::FilterSweep;
use crate::audio::crossfade::planned::{EnginePlan, Window};
use crate::audio::crossfade::{album_order, mix_range, TailHold};
use crate::audio::crossfade::{OutroEffect, TempoMatch};
use crate::audio::decode::{Decoder, TrackInfo};
use crate::audio::output::OutputSpec;
use crate::audio::resample::Converter;
use crate::audio::{AudioError, Sample};
use std::path::PathBuf;

/// Çalan (çözülen) şarkının çıkış saatine göre yeri.
#[derive(Debug, Clone, Copy)]
pub(super) struct SongClock {
    /// Şarkının ilk karesinin dönüştürücü çıkışındaki yeri (0; boşluksuz geçişte sonrakinin başı).
    pub(super) out_start: u64,
    /// O karedeki şarkı zamanı (saniye): sarılmışsa ya da gelen şarkı giriş noktasından
    /// açıldıysa sıfırdan farklı.
    pub(super) start_secs: f64,
    /// Şarkının çalma hızı.
    pub(super) speed: f64,
}

/// Planlı geçiş: pencere başlamadan beklerken ve karışırken.
pub(super) struct PlannedBlend {
    plan: EnginePlan,
    /// Planın yapıldığı hız yolu ([`super::session::NextPlan::tempo`]).
    tempo: TempoMatch,
    /// Pencere, dönüştürücünün çıkış karesi cinsinden (başı mutlak).
    window: Window,
    to: PathBuf,
    outgoing: TrackInfo,
    channels: usize,
    mix: Option<Mix>,
}

/// Karışım başladıktan sonraki durum: gelen şarkının çözücüsü, dönüştürücüsü, hazır kareler.
struct Mix {
    decoder: Decoder,
    converter: Converter,
    seek_frame: u64,
    /// Gelen şarkının aygıt biçimine çevrilmiş, henüz karışmamış kareleri (örnek, kanallar iç içe).
    ready: Vec<Sample>,
    head: usize,
    exhausted: bool,
    /// Karışan kare sayısı (pencerenin başından).
    mixed: u64,
    /// "Çalan şarkı"nın değiştiği kare (pencere başından) ve eşitleme kazanç oranı.
    switch: usize,
    ratio: f64,
    /// Pencerenin başının akıştaki yeri.
    stream_start: u64,
    /// Bas takası (P5): iki kaynağın bas rafları; `None`: kapalı ya da pencere çok kısa.
    bass: Option<BassSwap>,
    /// Giden şarkının çıkış efekti (P7); `None`: seçilmedi ya da pencere/vuruş çok kısa.
    outro: Option<Outro>,
}

/// Seçilen çıkış efektinin durumu (süzgeç ve gecikme hattı `begin`'de ayrılır).
enum Outro {
    Sweep(FilterSweep),
    Echo(EchoOut),
}

impl Outro {
    /// Seçime göre kurar. Yankının vuruşu planın vuruşundan (aygıt karesi).
    fn new(effect: OutroEffect, plan: &EnginePlan, spec: OutputSpec, len: usize) -> Option<Self> {
        match effect {
            OutroEffect::None => None,
            OutroEffect::FilterSweep => {
                FilterSweep::new(spec.sample_rate, spec.channels, len).map(Self::Sweep)
            }
            OutroEffect::EchoOut => {
                let beat = (plan.beat_secs * f64::from(spec.sample_rate)).round();
                if !(beat.is_finite() && beat >= 1.0) {
                    return None;
                }
                EchoOut::new(spec.sample_rate, spec.channels, len, beat as usize).map(Self::Echo)
            }
        }
    }

    fn process_outgoing(&mut self, block: &mut [Sample], first_index: usize) {
        match self {
            Self::Sweep(sweep) => sweep.process_outgoing(block, first_index),
            Self::Echo(echo) => echo.process_outgoing(block, first_index),
        }
    }
}

/// Pencere bitince çözmenin sürdüğü yer: gelen şarkı.
pub(super) struct Handover {
    pub(super) decoder: Decoder,
    pub(super) converter: Converter,
    /// Gelen şarkının dönüştürücüsünün ilk çıkış karesinin akıştaki yeri (= pencerenin başı).
    pub(super) stream_start: u64,
    /// Pencerenin uzunluğu (kare): dönüştürücünün bu kadar çıkış karesi karışıma harcandı.
    pub(super) len: u64,
    /// Gelen şarkının giriş noktası (şarkı karesi) ve hızı.
    pub(super) seek_frame: u64,
    pub(super) speed: f64,
    /// Karışıma girmemiş, çevrilmiş gelen şarkı örnekleri (halka tampona sırayla gider).
    pub(super) leftover: Vec<Sample>,
    /// Gelen şarkı pencerenin içinde bitti (dönüştürücüsü boşaltıldı).
    pub(super) exhausted: bool,
}

/// [`PlannedBlend::feed`]'in sonucu.
pub(super) enum Fed {
    /// Pencere sürüyor (ya da başlamadı); örnekler `out`'a yazıldı.
    Continue,
    /// Plan bırakıldı; örnekler olduğu gibi `out`'a yazıldı.
    Aborted,
    /// Pencere bitti: giden şarkının kalanı atıldı, çözme gelen şarkıyla sürer.
    Done(Box<Handover>),
}

impl PlannedBlend {
    /// Çözülen şarkı için paylaşılan plan varsa ve pencere henüz önde ise planı üstlenir.
    ///
    /// - Plan, çözülen şarkı → paylaşılan sıradaki şarkı çiftinin planı olmalı.
    /// - Pencere dönüştürücünün üreteceği kareler arasında olmalı (`produced` ilerisi): geç gelen
    ///   plan kullanılamaz, bekletmeli geçiş devam eder.
    /// - Pencere önceki karışımın sonundan ve bu şarkının "çalan şarkı" olduğu andan önce
    ///   başlamaz (kısa şarkılarda üst üste binme olmasın).
    pub(super) fn adopt(
        shared: &SharedState,
        spec: OutputSpec,
        current: &TrackInfo,
        clock: SongClock,
        converter_origin: u64,
        produced: u64,
        floor: u64,
    ) -> Option<Self> {
        let next = shared.peek_next()?;
        let (plan, tempo) = shared.next_plan_with_tempo(&current.path, &next)?;
        let relative = plan.window(clock.start_secs, clock.speed, spec.sample_rate)?;
        let start = clock.out_start + relative.start;
        if start < produced {
            return None;
        }
        let current_start = shared
            .segments
            .lock()
            .ok()
            .and_then(|segments| segments.last().map(|s| s.first_output_frame))
            .unwrap_or(0);
        if converter_origin + start < floor.max(current_start) {
            return None;
        }
        Some(Self {
            plan,
            tempo,
            window: Window {
                start,
                len: relative.len,
            },
            to: next,
            outgoing: current.clone(),
            channels: spec.channels,
            mix: None,
        })
    }

    /// Pencerenin bittiği kare (dönüştürücü çıkışında, mutlak).
    pub(super) fn window_end(&self) -> u64 {
        self.window.start + self.window.len
    }

    /// Karışım başladı mı (gelen şarkı açıldı)?
    pub(super) fn started(&self) -> bool {
        self.mix.is_some()
    }

    /// Dönüştürücünün `produced`. çıkış karesinden başlayan `samples` karesini işler: pencereden
    /// önceki kareler bekletme kuyruğundan (`tail`, `keep` örnek) geçer, penceredekiler gelen
    /// şarkıyla karışmış olarak `out`'a yazılır; pencerenin sonundan sonrası atılır. Pencere
    /// başına gelince gelen şarkı açılır; **başarılırsa** kuyruk `out`'a boşaltılır, başarısız
    /// olursa kuyruk dokunulmadan kalır ve bekletmeli düz geçiş (P1) tam kuyrukla devralır.
    #[allow(
        clippy::too_many_arguments,
        reason = "çözme iş parçacığının tek çağrı noktası; bağlamı paketlemek yeni bir yapı gerektirir"
    )]
    pub(super) fn feed(
        &mut self,
        shared: &SharedState,
        spec: OutputSpec,
        converter_origin: u64,
        produced: u64,
        samples: &[Sample],
        tail: &mut TailHold,
        keep: usize,
        out: &mut Vec<Sample>,
    ) -> Result<Fed, AudioError> {
        let channels = self.channels;
        let frames = samples.len() / channels;
        let end = self.window_end();
        // 1. Pencereden önceki kareler.
        let pre = self
            .window
            .start
            .saturating_sub(produced)
            .min(frames as u64) as usize;
        tail.push(&samples[..pre * channels], keep, out);
        let mut done = pre;
        // 2. Penceredeki kareler.
        while done < frames && produced + (done as u64) < end {
            if self.mix.is_none() {
                match self.begin(shared, spec, converter_origin + self.window.start)? {
                    Some(mix) => {
                        // Bekletilenler pencereden öncedir: sırayla `out`'a gider.
                        tail.take(out);
                        self.mix = Some(mix);
                    }
                    None => {
                        tail.push(&samples[done * channels..frames * channels], keep, out);
                        return Ok(Fed::Aborted);
                    }
                }
            }
            let take = ((end - produced - done as u64) as usize).min(frames - done);
            let Some(mix) = self.mix.as_mut() else {
                return Err(AudioError::Decode("planlı geçiş durumu bozuk".to_owned()));
            };
            let from = out.len();
            out.extend_from_slice(&samples[done * channels..(done + take) * channels]);
            mix.mix_into(&mut out[from..], channels, self.window.len as usize)?;
            done += take;
        }
        // 3. Pencere bitti mi?
        if produced + (done as u64) < end {
            return Ok(Fed::Continue);
        }
        let Some(mix) = self.mix.take() else {
            // Pencere uzunluğu sıfır olamaz (EnginePlan::window); yine de bozulmasın.
            return Ok(Fed::Aborted);
        };
        Ok(Fed::Done(Box::new(
            mix.finish(self.window.len, self.plan.speed),
        )))
    }

    /// Pencerenin başına gelindi: gelen şarkıyı açar, giriş noktasına sarar, oturuma ekler.
    /// Başlayamazsa (sıradaki değişti, açılamadı, albüm sırası) `None`; sıradaki geri konur.
    fn begin(
        &self,
        shared: &SharedState,
        spec: OutputSpec,
        stream_start: u64,
    ) -> Result<Option<Mix>, AudioError> {
        if shared.peek_next().as_deref() != Some(self.to.as_path()) {
            return Ok(None);
        }
        let Some(mut decoder) = open_next(shared, spec) else {
            return Ok(None);
        };
        let info = decoder.info().clone();
        // Plan üstlenildikten sonra geçiş (düğme) kapatılmış olabilir: boşluksuz.
        if !shared.controls.crossfade.active()
            || album_order(
                shared.controls.loudness.album_in_order(),
                &self.outgoing,
                &info,
            )
        {
            shared.give_back_next(info.path);
            return Ok(None);
        }
        let seek_frame = match decoder.seek(self.plan.in_at_secs) {
            Ok(frame) => frame,
            Err(_) => {
                shared.give_back_next(info.path);
                return Ok(None);
            }
        };
        // Hız varispeed ya da germeyle (P6), planın yapıldığı yolla; zaman eşlemesi ve uzunluk ikisinde
        // aynı.
        let converter = Converter::with_tempo(
            info.sample_rate,
            info.channels,
            spec.sample_rate,
            spec.channels,
            self.plan.speed,
            self.tempo == TempoMatch::Stretch,
        )?;
        let len = self.window.len;
        let switch_frame = stream_start + len / 2;
        attach_blend(
            shared,
            spec,
            info.clone(),
            stream_start,
            switch_frame,
            seek_frame,
            self.plan.speed,
        );
        let ratio = blend_ratio(shared, &info.path);
        let bass = if shared.controls.crossfade.bass_swap() {
            BassSwap::new(spec.sample_rate, spec.channels, len as usize)
        } else {
            None
        };
        let outro = Outro::new(
            shared.controls.crossfade.outro_effect(),
            &self.plan,
            spec,
            len as usize,
        );
        Ok(Some(Mix {
            decoder,
            converter,
            seek_frame,
            ready: Vec::new(),
            head: 0,
            exhausted: false,
            mixed: 0,
            switch: (len / 2) as usize,
            ratio,
            stream_start,
            bass,
            outro,
        }))
    }
}

impl Mix {
    /// Gelen şarkıdan `outgoing` kadar kare çözüp çevirir ve [`mix_range`] ile karıştırır.
    fn mix_into(
        &mut self,
        outgoing: &mut [Sample],
        channels: usize,
        window_len: usize,
    ) -> Result<(), AudioError> {
        let frames = outgoing.len() / channels;
        while (self.ready.len() - self.head) / channels < frames && !self.exhausted {
            match self.decoder.next_chunk()? {
                Some(chunk) => self.ready.extend_from_slice(self.converter.process(chunk)?),
                None => {
                    self.ready.extend_from_slice(self.converter.finish()?);
                    self.exhausted = true;
                }
            }
        }
        let available = ((self.ready.len() - self.head) / channels).min(frames);
        let first = self.mixed as usize;
        if let Some(outro) = self.outro.as_mut() {
            // Çıkış efekti yalnızca giden şarkıya, bas takasından önce.
            outro.process_outgoing(outgoing, first);
        }
        if let Some(bass) = self.bass.as_mut() {
            // Bas takası: her kaynağın bası kendi rafından geçer; sonra eşit güçlü karışım.
            bass.process_outgoing(outgoing, first);
            bass.process_incoming(
                &mut self.ready[self.head..self.head + available * channels],
                first,
            );
        }
        let incoming = &self.ready[self.head..self.head + available * channels];
        mix_range(
            outgoing,
            incoming,
            channels,
            self.mixed as usize,
            window_len,
            self.switch,
            self.ratio,
        );
        self.head += available * channels;
        self.mixed += frames as u64;
        // Okunan başı zaman zaman at (bellek dilim kadar kalsın).
        if self.head > (1 << 16) && self.head * 2 > self.ready.len() {
            self.ready.drain(..self.head);
            self.head = 0;
        }
        Ok(())
    }

    fn finish(self, len: u64, speed: f64) -> Handover {
        Handover {
            leftover: self.ready[self.head..].to_vec(),
            decoder: self.decoder,
            converter: self.converter,
            stream_start: self.stream_start,
            len,
            seek_frame: self.seek_frame,
            speed,
            exhausted: self.exhausted,
        }
    }
}
