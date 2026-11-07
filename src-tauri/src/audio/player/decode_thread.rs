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
use crate::audio::crossfade::{album_order, overlap_for_incoming, TailHold};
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
    // Son karışımın bittiği kare: sonraki geçiş bundan önce başlamaz (kısa şarkının girişi ve
    // çıkışı üst üste binmez).
    let mut mixed_until = 0u64;
    // Çözücü dosyanın sonuna vardı (sıradaki beklenirken yeniden okunmaz).
    let mut ended = false;
    // Sıradaki beklenirken halka tamponda en az bu kadar örnek tutulur (bekletilen son azar azar
    // çalınır; ses kesilmez).
    let low_water = (f64::from(spec.sample_rate) * HOLD_LOW_WATER_SECONDS) as usize * channels;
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
            recycle(&mut pending);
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
                ended = false;
                continue;
            }
            // Geçiş açıksa şarkının son bu kadar örneği bekletilir.
            let keep = hold_samples(shared, spec);
            if keep == 0 {
                // Geçiş kapatıldı: kuyruk boşalınca belleği bırakılır.
                tail.trim(0);
            }
            let chunk = if exhausted || ended {
                Ok(None)
            } else {
                decoder.next_chunk()
            };
            if matches!(chunk, Ok(None)) {
                ended = true;
            }
            // Çözülen dilim aygıt biçimine çevrilir; şarkı bitince dönüştürücünün
            // içinde kalanlar da alınır.
            let converted = match chunk {
                Ok(Some(chunk)) => converter.process(chunk),
                Ok(None) => match open_next(shared, spec) {
                    // Akıllı geçiş: şarkının bekletilen sonu sıradakinin başıyla üst üste biner.
                    // Albüm sırasında yapılmaz (kesintisiz albüm boşluksuz kalır). Geçişten kısa
                    // şarkının ardından da yapılır (dönüştürücüsü zaten boşaltıldı; yeniden
                    // boşaltmak bir şey vermez).
                    Some(mut next)
                        if keep > 0
                            && !tail.is_empty()
                            && !album_order(
                                shared.controls.loudness.album_in_order(),
                                decoder.info(),
                                next.info(),
                            ) =>
                    {
                        let blended = converter
                            .finish()
                            .map(|rest| tail.push(rest, usize::MAX, &mut pending))
                            .and_then(|()| {
                                let end = converter_origin + converter.input_end_frame();
                                let at = Overlap {
                                    end,
                                    floor: mixed_until,
                                    keep,
                                };
                                blend(shared, spec, at, &mut tail, &mut next, &mut pending)
                            });
                        match blended {
                            Ok(blended) => {
                                decoder = next;
                                converter = blended.converter;
                                converter_origin = blended.origin;
                                exhausted = blended.exhausted;
                                mixed_until = blended.mixed_until;
                                ended = false;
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
                        ended = false;
                        continue;
                    }
                    // Sıradaki henüz bildirilmedi ama şarkının sonu bekletiliyor (geçiş açık):
                    // şarkı hemen bitirilmez. Arayüz sıradakini ancak önceki sınır duyulunca
                    // bildirir; çözme o an duyulanın N + 2 sn önündedir, kısa şarkıda bildirim
                    // gelmeden dosyanın sonuna varır (albüm sırasında da). Bekletilen son, halka
                    // tampon boşalmasın diye azar azar çalınır; sıradaki bu arada gelirse kalan
                    // kuyrukla geçiş (ya da boşluksuz geçiş) yapılır. Kuyruk biterse şarkı biter.
                    // Geçiş kapalıyken kuyruk boştur: akış bugünküyle aynı.
                    None if keep > 0 && !tail.is_empty() => {
                        // Bekletilen dışında çözülecek bir şey yok: ön dolum beklenmesin.
                        shared.prefilled.store(true, Ordering::Release);
                        let used = producer.buffer().capacity() - producer.slots();
                        let room = low_water.saturating_sub(used) / channels * channels;
                        if room == 0 {
                            std::thread::sleep(DECODE_IDLE);
                        } else {
                            tail.release(room, &mut pending);
                        }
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

/// Sıradaki şarkı beklenirken halka tamponda tutulan ses (saniye): çözme iş parçacığının
/// uyanma aralığından ([`DECODE_IDLE`]) ve aygıt arabelleğinden (~100 ms) çok uzun.
const HOLD_LOW_WATER_SECONDS: f64 = 0.5;

/// Çözülen dilimlerin tamponu bundan büyük kalmaz (örnek; 512 KB): geçişte bir kez saniyelerce
/// büyür, sonra oturum boyunca tutulmaz.
pub(super) const PENDING_KEEP: usize = 1 << 16;

/// Halka tampona yazılmış dilimlerin tamponunu yeniden kullanıma hazırlar; geçişte büyüdüyse
/// fazlasını bırakır (çözme iş parçacığında; ses yolunda değil).
pub(super) fn recycle(pending: &mut Vec<Sample>) {
    pending.clear();
    if pending.capacity() > PENDING_KEEP {
        pending.shrink_to(PENDING_KEEP);
    }
}

/// Geçiş açıksa şarkının sonunda bekletilecek örnek sayısı: geçişin uzunluğu, bellek sınırıyla
/// ([`crate::audio::crossfade::MAX_HOLD_SAMPLES`]). Bit-perfect'te 0: örnekler değişmeden gitmeli,
/// geçiş yapılmaz (boşluksuz çalınır).
pub(super) fn hold_samples(shared: &SharedState, spec: OutputSpec) -> usize {
    if !matches!(spec.mode, OutputMode::Shared) {
        return 0;
    }
    shared
        .controls
        .crossfade
        .hold_frames(spec.sample_rate, spec.channels)
        * spec.channels
}

/// Akıllı geçişten sonra çözmenin sürdüğü yer.
struct Blended {
    /// Gelen şarkının dönüştürücüsü.
    converter: Converter,
    /// Gelen şarkının ilk karesinin akıştaki yeri (geçişin başı).
    origin: u64,
    /// Gelen şarkı geçişin içinde bitti.
    exhausted: bool,
    /// Karışımın bittiği kare.
    mixed_until: u64,
}

/// Geçişin yeri: giden şarkı akışta `end` karesinde biter; geçiş `floor` karesinden önce
/// başlamaz (önceki karışımın sonu); en çok `keep` örnek (geçişin ayarı, bellek sınırıyla).
struct Overlap {
    end: u64,
    floor: u64,
    keep: usize,
}

/// Akıllı geçiş: giden şarkının bekletilen sonu (`tail`) ile gelen şarkının başı eşit güçle
/// karıştırılır; karışımdan önceki kısım `pending`'e, karışım ve gelenin devamı (sonraki geçiş için
/// yine bekletilerek) kuyruğa yazılır.
///
/// - Uzunluk: geçiş ayarı; giden şarkıdan kalan daha kısaysa (sona yakın sarıldı, kısa şarkı) o
///   kadar. Geçiş, giden şarkının "çalan şarkı" olduğu andan ve önceki karışımın sonundan önce
///   başlamaz. Gelen şarkı geçişten kısaysa geçiş onun yarısına kısalır
///   ([`overlap_for_incoming`]): "çalan şarkı" gelen şarkının içinde değişir, sonraki geçiş onun
///   kalanında yapılır.
/// - Gelen şarkı kendi dönüştürücüsüyle aygıtın hızına ve kanal sayısına çevrilir.
/// - "Çalan şarkı" geçişin ortasında değişir ([`attach_blend`]); eşitleme kazanç oranı karışımın
///   içine o noktaya göre konur ([`crate::audio::crossfade::mix_in_place`]). Geçecek kare
///   kalmadıysa sıradaki boşluksuz eklenir ([`attach_next`]).
fn blend(
    shared: &SharedState,
    spec: OutputSpec,
    at: Overlap,
    tail: &mut TailHold,
    next: &mut Decoder,
    pending: &mut Vec<Sample>,
) -> Result<Blended, AudioError> {
    let channels = spec.channels;
    let Overlap { end, floor, keep } = at;
    let held_frames = (tail.len() / channels) as u64;
    let current_start = shared
        .segments
        .lock()
        .ok()
        .and_then(|segments| segments.last().map(|s| s.first_output_frame))
        .unwrap_or(0);
    let wanted = ((keep / channels) as u64)
        .min(held_frames)
        .min(end.saturating_sub(current_start.max(floor))) as usize;

    let info = next.info().clone();
    let mut converter = Converter::new(
        info.sample_rate,
        info.channels,
        spec.sample_rate,
        spec.channels,
    )?;
    // Gelen şarkının başı (geçiş kadar) aygıtın biçimine çevrilir.
    let mut incoming = Vec::with_capacity(wanted * channels);
    let mut exhausted = false;
    while incoming.len() < wanted * channels && !shared.stop.load(Ordering::Acquire) {
        match next.next_chunk()? {
            Some(chunk) => incoming.extend_from_slice(converter.process(chunk)?),
            None => {
                incoming.extend_from_slice(converter.finish()?);
                exhausted = true;
                break;
            }
        }
    }
    let len = overlap_for_incoming(wanted, incoming.len() / channels, exhausted);
    if len == 0 {
        // Karışacak kare yok: sıradaki tam giden şarkının bittiği karede, boşluksuz başlar.
        tail.take(pending);
        attach_next(shared, spec, info, end);
        tail.push(&incoming, keep, pending);
        return Ok(Blended {
            converter,
            origin: end,
            exhausted,
            mixed_until: end,
        });
    }
    let start = end - len as u64;
    let switch = start + (len / 2) as u64;
    attach_blend(shared, spec, info.clone(), start, switch);
    let ratio = blend_ratio(shared, &info.path);
    let split = (len * channels).min(incoming.len());
    tail.blend_last(len, channels, &incoming[..split], len / 2, ratio, pending);
    tail.push(&incoming[split..], keep, pending);
    Ok(Blended {
        converter,
        origin: start,
        exhausted,
        mixed_until: end,
    })
}

/// Geçişte gelen şarkının eşitleme kazancının gidenin kazancına oranı (doğrusal), iki şarkının da
/// o an uygulanan kapsamındaki kazancıyla (şarkı ya da albüm; `TrackLevels::level`). Gelen şarkının
/// ölçümü sıradakinin analizinden seviye tablosuna yazılır (analiz bitmediyse erken tahmin, o da
/// yoksa tipik kayıt varsayımı; ölçüm sonradan gelince ses iş parçacığı yumuşakça düzeltir);
/// albüm kazancı uygulanıyorsa albüm değeri de (oynatıcı sıradakininkini önceden bulur,
/// `AlbumGains`). Oran tabloya da yazılır: ses iş parçacığı "çalan şarkı" değişirken kazancı tam
/// bununla çarpar.
fn blend_ratio(shared: &SharedState, path: &Path) -> f64 {
    let levels = &shared.controls.levels;
    let incoming = levels.count().saturating_sub(1);
    let outgoing = incoming.saturating_sub(1);
    if levels.album_mode() {
        if let Some(album) = shared.controls.album_gains.get(path) {
            levels.set_album_loudness(incoming, album);
        }
    }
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
