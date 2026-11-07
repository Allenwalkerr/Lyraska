//! Çözme iş parçacığı: şarkıyı çözer, aygıtın biçimine çevirir ve halka tamponu dolu tutar.
//! Şarkı bitince sıradaki şarkıya boşluksuz geçer ([`super::next_track`]) ya da geçiş açıksa
//! onunla üst üste biner ([`crate::audio::crossfade`]; karıştırma burada, ses iş parçacığında
//! değil); görseller için dalga biçimi dokunuşunu da yazar.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use rtrb::Producer;

use super::next_track::{attach_blend, attach_next, open_next};
use super::session::{SharedState, DECODE_IDLE, PREFILL_SECONDS};
use crate::analysis::spectrogram::Spectrogram;
use crate::audio::crossfade::{self, album_continues, TailHold};
use crate::audio::decode::Decoder;
use crate::audio::output::{OutputMode, OutputSpec};
use crate::audio::resample::Converter;
use crate::audio::waveform::Decimator;
use crate::audio::{AudioError, Sample};

/// Çözme iş parçacığı: dosyayı çözer ve halka tamponu dolu tutar.
///
/// Tampon doluysa kısa aralıklarla bekler. Halka tampona her zaman tam kareler
/// yazılır; böylece çıkış tarafı kanalları hiçbir zaman karıştırmaz.
pub(super) fn decode_loop(
    decoder: Decoder,
    converter: Converter,
    spec: OutputSpec,
    mut producer: Producer<Sample>,
    shared: &SharedState,
    analysis: Option<Arc<Spectrogram>>,
) {
    let channels = spec.channels;
    let levels = &shared.controls.levels;
    // Bit-perfect: örnekler değişmeden gitmeli; geçiş yapılmaz (boşluksuz çalınır).
    let can_blend = matches!(spec.mode, OutputMode::Shared);
    let prefill_target = ((f64::from(spec.sample_rate) * PREFILL_SECONDS) as usize * channels)
        .min(producer.buffer().capacity() / 2);
    let mut pending: Vec<Sample> = Vec::new();
    let mut pos = 0;
    let mut pushed = 0usize;
    let mut finished = false;
    let mut decoder = decoder;
    let mut converter = converter;
    // Dönüştürücünün ilk çıkış karesinin akıştaki yeri: aynı dönüştürücüden geçen sıradaki
    // şarkının başladığı kare buradan hesaplanır.
    let mut converter_origin = 0u64;
    // Hızı ya da kanal sayısı farklı sıradaki şarkı: önceki şarkının kuyruğu yazılınca
    // kendi dönüştürücüsüyle başlar.
    let mut waiting: Option<Decoder> = None;
    // Akıllı geçiş: şarkının son saniyeleri halka tampona yazılmadan burada bekler, şarkı bitince
    // sıradakiyle karıştırılır. Geçiş kapalıyken boş kalır, örnekler olduğu gibi geçer.
    let mut tail = TailHold::default();
    // Gelen şarkı geçişin içinde bitti (geçişten kısa): dönüştürücüsü boşaltıldı, şarkı bitmiş sayılır.
    let mut exhausted = false;
    // Görseller için dalga biçimi dokunuşu: halka tampona giden akışın 44,1 kHz kopyası.
    // Akış aygıt hızında ve tek parça olduğu için her örneğin yeri, ses çıkışının "duyulan"
    // sayacıyla aynı karedir (boşluksuz geçiş dahil).
    shared.waveform.start(spec.sample_rate);
    let mut decimator = Decimator::new(spec.sample_rate);
    let mut tap: Vec<[f32; 2]> = Vec::new();

    loop {
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        // İlk şarkının ölçümü gelince hemen ses yoluna yazılır: ses çıkışı ilk sesi bunu
        // bekleyerek başlatır (sonraki şarkılarınkini oynatıcı yazar).
        if !levels.is_final(0) {
            if let Some(a) = analysis.as_ref() {
                if let Some(measured) = a.measured_loudness() {
                    levels.set_loudness(0, measured);
                } else if !levels.is_known(0) {
                    // Hızlı ölçümün ilk saniyelerden tahmini: −10 LUFS varsayımından iyidir;
                    // kesin ölçüm gelince kazanç yumuşakça düzelir (SES-04).
                    if let Some(early) = a.early_loudness() {
                        levels.set_loudness_estimate(0, early);
                    }
                }
            }
        }
        if pos == pending.len() {
            pending.clear();
            pos = 0;
            if finished {
                // Bekletilen son da tampona yazılır.
                if !tail.is_empty() {
                    tail.take(&mut pending);
                    continue;
                }
                // Önceki şarkının son örneği tampona yazıldı. Hızı ya da kanalı farklı
                // sıradaki şarkı kendi dönüştürücüsüyle hemen ardından gelir.
                let Some(next) = waiting.take() else { break };
                let first = (pushed / channels) as u64;
                let info = next.info().clone();
                let Ok(next_converter) = Converter::new(
                    info.sample_rate,
                    info.channels,
                    spec.sample_rate,
                    spec.channels,
                ) else {
                    break;
                };
                attach_next(shared, spec, info, first);
                decoder = next;
                converter = next_converter;
                converter_origin = first;
                finished = false;
                exhausted = false;
                continue;
            }
            // Geçiş açıksa şarkının son bu kadar örneği bekletilir.
            let keep = if can_blend {
                shared.controls.crossfade.frames(spec.sample_rate) * channels
            } else {
                0
            };
            let chunk = if exhausted {
                Ok(None)
            } else {
                decoder.next_chunk()
            };
            // Çözülen dilim aygıt biçimine çevrilir; şarkı bitince dönüştürücünün
            // içinde kalanlar da alınır.
            let converted = match chunk {
                Ok(Some(chunk)) => converter.process(chunk),
                Ok(None) => match open_next(shared, spec) {
                    // Akıllı geçiş: şarkının bekletilen sonu sıradakinin başıyla üst üste biner.
                    // Aynı albümün sıradaki şarkısında yapılmaz (kesintisiz albüm boşluksuz kalır).
                    Some(mut next)
                        if keep > 0
                            && !exhausted
                            && !tail.is_empty()
                            && !album_continues(decoder.info(), next.info()) =>
                    {
                        let blended = converter
                            .finish()
                            .map(|rest| tail.push(rest, usize::MAX, &mut pending))
                            .and_then(|()| {
                                let end = converter_origin + converter.input_end_frame();
                                blend(shared, spec, end, keep, &mut tail, &mut next, &mut pending)
                            });
                        match blended {
                            Ok(blended) => {
                                decoder = next;
                                converter = blended.converter;
                                converter_origin = blended.origin;
                                exhausted = blended.exhausted;
                                continue;
                            }
                            Err(error) => {
                                shared.fail(error.to_string());
                                break;
                            }
                        }
                    }
                    // Boşluksuz geçiş, aynı hız ve kanal sayısı: sıradaki şarkı aynı
                    // dönüştürücüden geçer, iki şarkı tek bir akış gibi dönüştürülür ve
                    // sınırda dalga kopmaz (#54). Önceki şarkının kuyruğu dönüştürücüde
                    // bekler; yenisi tam onun bittiği karede başlar.
                    Some(next)
                        if !exhausted
                            && converter
                                .continues(next.info().sample_rate, next.info().channels) =>
                    {
                        let first = converter_origin + converter.input_end_frame();
                        attach_next(shared, spec, next.info().clone(), first);
                        decoder = next;
                        continue;
                    }
                    next => {
                        waiting = next;
                        finished = true;
                        converter.finish()
                    }
                },
                Err(error) => {
                    shared.fail(error.to_string());
                    break;
                }
            };
            match converted {
                Ok(samples) => tail.push(samples, keep, &mut pending),
                Err(error) => {
                    shared.fail(error.to_string());
                    break;
                }
            }
            continue;
        }

        let free = producer.slots() / channels * channels;
        let n = free.min(pending.len() - pos);
        if n == 0 {
            // Tampon dolu: çalmaya başlamak için kesinlikle yeterli.
            shared.prefilled.store(true, Ordering::Release);
            std::thread::sleep(DECODE_IDLE);
            continue;
        }
        // Önce dokunuşa: dokunuş halka tampondan hiçbir zaman geride kalmaz.
        decimator.process(&pending[pos..pos + n], channels, &mut tap);
        shared.waveform.write(&tap);
        if let Ok(chunk) = producer.write_chunk_uninit(n) {
            chunk.fill_from_iter(pending[pos..pos + n].iter().copied());
        }
        pos += n;
        pushed += n;
        if pushed >= prefill_target {
            shared.prefilled.store(true, Ordering::Release);
        }
    }
    // Süzgeçlerde bekleyen son örnekler (sonrası sessizlik).
    decimator.finish(&mut tap);
    shared.waveform.write(&tap);
    shared.prefilled.store(true, Ordering::Release);
    shared.decode_done.store(true, Ordering::Release);
}

/// Akıllı geçişten sonra çözmenin sürdüğü yer.
struct Blended {
    /// Gelen şarkının dönüştürücüsü.
    converter: Converter,
    /// Gelen şarkının ilk karesinin akıştaki yeri (geçişin başı).
    origin: u64,
    /// Gelen şarkı geçişin içinde bitti.
    exhausted: bool,
}

/// Akıllı geçiş: giden şarkının bekletilen sonu (`tail`; şarkı akışta `end` karesinde biter) ile
/// gelen şarkının başı eşit güçle karıştırılır; karışımdan önceki kısım `pending`'e, karışım ve
/// gelenin devamı (sonraki geçiş için yine bekletilerek) kuyruğa yazılır.
///
/// - Uzunluk: geçiş ayarı; giden şarkıdan kalan daha kısaysa (sona yakın sarıldı, kısa şarkı) o
///   kadar. Geçiş, giden şarkının "çalan şarkı" olduğu andan önce başlamaz.
/// - Gelen şarkı kendi dönüştürücüsüyle aygıtın hızına ve kanal sayısına çevrilir.
/// - "Çalan şarkı" geçişin ortasında değişir ([`attach_blend`]); eşitleme kazanç oranı karışımın
///   içine o noktaya göre konur ([`crossfade::mix`]).
fn blend(
    shared: &SharedState,
    spec: OutputSpec,
    end: u64,
    keep: usize,
    tail: &mut TailHold,
    next: &mut Decoder,
    pending: &mut Vec<Sample>,
) -> Result<Blended, AudioError> {
    let channels = spec.channels;
    let mut held = Vec::with_capacity(tail.len());
    tail.take(&mut held);
    let held_frames = (held.len() / channels) as u64;
    let current_start = shared
        .segments
        .lock()
        .ok()
        .and_then(|segments| segments.last().map(|s| s.first_output_frame))
        .unwrap_or(0);
    let len = ((keep / channels) as u64)
        .min(held_frames)
        .min(end.saturating_sub(current_start));
    let start = end.saturating_sub(len);
    let switch = start + len / 2;
    let (before, overlap) = held.split_at((held_frames - len) as usize * channels);
    pending.extend_from_slice(before);

    let info = next.info().clone();
    let mut converter = Converter::new(
        info.sample_rate,
        info.channels,
        spec.sample_rate,
        spec.channels,
    )?;
    attach_blend(shared, spec, info.clone(), start, switch);
    let ratio = blend_ratio(shared, &info.path);

    // Gelen şarkının başı (geçiş kadar) aygıtın biçimine çevrilir.
    let mut incoming = Vec::with_capacity(overlap.len());
    let mut exhausted = false;
    while incoming.len() < overlap.len() && !shared.stop.load(Ordering::Acquire) {
        match next.next_chunk()? {
            Some(chunk) => incoming.extend_from_slice(converter.process(chunk)?),
            None => {
                incoming.extend_from_slice(converter.finish()?);
                exhausted = true;
                break;
            }
        }
    }
    let split = incoming.len().min(overlap.len());
    let mut mixed = Vec::with_capacity(overlap.len());
    crossfade::mix(
        overlap,
        &incoming[..split],
        channels,
        (switch - start) as usize,
        ratio,
        &mut mixed,
    );
    tail.push(&mixed, keep, pending);
    tail.push(&incoming[split..], keep, pending);
    Ok(Blended {
        converter,
        origin: start,
        exhausted,
    })
}

/// Geçişte gelen şarkının eşitleme kazancının gidenin kazancına oranı (doğrusal). Gelen şarkının
/// ölçümü sıradakinin analizinden seviye tablosuna yazılır (analiz bitmediyse erken tahmin, o da
/// yoksa tipik kayıt varsayımı; ölçüm sonradan gelince ses iş parçacığı yumuşakça düzeltir). Oran
/// tabloya da yazılır: ses iş parçacığı "çalan şarkı" değişirken kazancı tam bununla çarpar.
fn blend_ratio(shared: &SharedState, path: &Path) -> f64 {
    let levels = &shared.controls.levels;
    let incoming = levels.count().saturating_sub(1);
    let outgoing = incoming.saturating_sub(1);
    if let Some(analysis) = shared.next_analysis_for(path) {
        match analysis.measured_loudness() {
            Some(measured) => levels.set_loudness(incoming, measured),
            None => {
                if let Some(early) = analysis.early_loudness() {
                    levels.set_loudness_estimate(incoming, early);
                }
            }
        }
        if let Some(peaks) = analysis.bass_peaks() {
            levels.set_bass_peaks(incoming, &peaks);
        }
    }
    let normalize = shared.controls.loudness.enabled();
    let gain_db = |index| levels.level(index, normalize).gain_db;
    levels.set_blend_ratio(
        incoming,
        10f64.powf((gain_db(incoming) - gain_db(outgoing)) / 20.0),
    );
    levels.blend_ratio(incoming)
}
