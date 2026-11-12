//! Kör geçiş testinin testleri: sentetik şarkılar (vuruşları ve bas tonları bilinen; programın
//! içinde üretilir, depoya ses girmez).

use std::path::PathBuf;

use super::results::{self, PlanKind, ResultsFile};
use super::*;
use crate::audio::crossfade::synthetic::SyntheticTrack;
use crate::audio::test_util::{fit, temp_path};
use crate::audio::transition_plan::PlanSection;

/// Giden 120 BPM (bas 55 Hz), gelen 122 BPM (bas 82 Hz): fark < %2, plan varispeed'le hizalar.
fn tracks(seconds: f64) -> (SyntheticTrack, SyntheticTrack) {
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
        bpm: 122.0,
        first_beat_secs: 0.1,
        bass_hz: 82.0,
        // Gelen daha yüksek: eşitleme bir şey yapsın.
        bass_amp: 0.25,
        seed: 2,
        ..outgoing.clone()
    };
    (outgoing, incoming)
}

/// Sentetik şarkının planlayıcı girdisi: bilinen vuruşlardan her dördüncüsü ölçü başı, tek bölüm.
fn plan_input(track: &SyntheticTrack) -> PlanInput {
    let downbeats: Vec<f64> = track.beat_times().into_iter().step_by(4).collect();
    PlanInput {
        bpm: track.bpm,
        variable_tempo: false,
        meter: 4,
        aksak: false,
        meter_confidence: 0.9,
        downbeats,
        sections: vec![PlanSection {
            start: 0.0,
            end: track.seconds,
            energy: 0.6,
        }],
        drops: vec![],
        duration_secs: track.seconds,
        lufs: None,
        dj_ready: Some(true),
        grid_residual_ms: Some(0.0),
        bpm_rel_error: 1e-5,
    }
}

/// İki şarkıyı yazar; isteği (giden, gelen) ve klasörü döndürür (oynatıcının testleri de kullanır).
pub(crate) fn request(name: &str, seconds: f64) -> (CrossfadeAbxRequest, PathBuf) {
    let (a, b) = tracks(seconds);
    let dir = temp_path(name).with_extension("");
    std::fs::create_dir_all(&dir).unwrap();
    let (pa, pb) = (dir.join("giden.wav"), dir.join("gelen.wav"));
    a.write_wav(&pa).unwrap();
    b.write_wav(&pb).unwrap();
    let side = |path: PathBuf, track: &SyntheticTrack| PairSide {
        path,
        plan_input: plan_input(track),
        loudness: None,
    };
    let request = CrossfadeAbxRequest {
        outgoing: side(pa, &a),
        incoming: side(pb, &b),
        results_path: dir.join(RESULTS_FILE_NAME),
        seed: Some(7),
        kind: ComparisonKind::SmartVsFlat,
    };
    (request, dir)
}

fn planned(request: &CrossfadeAbxRequest) -> TransitionPlan {
    let plan = plan_transition(
        &request.outgoing.plan_input,
        &request.incoming.plan_input,
        PlanConfig::default(),
    );
    assert_eq!(plan.style, TransitionStyle::Aligned, "{}", plan.reason);
    plan
}

/// Bölümün `[from, to)` saniyesinin tek kanalı.
fn window(samples: &[Sample], channels: usize, rate: u32, from: f64, to: f64) -> Vec<f64> {
    let (a, b) = (
        (from * f64::from(rate)) as usize,
        (to * f64::from(rate)) as usize,
    );
    samples
        .chunks_exact(channels)
        .skip(a)
        .take(b - a)
        .map(|f| f.iter().sum::<f64>() / channels as f64)
        .collect()
}

#[test]
fn etiket_tohumla_belirlenimci_ve_dengeli() {
    // Aynı tohum aynı etiket (kayıttan yeniden üretilebilir).
    for seed in [0, 1, 7, u64::MAX, 0xDEAD_BEEF] {
        assert_eq!(label_for_seed(seed), label_for_seed(seed));
    }
    // 10 000 ardışık tohumda iki etiket dengeli (beklenen 5 000; 4σ = 200).
    let two = (0..10_000u64)
        .filter(|&s| label_for_seed(s) == PairLabel::Two)
        .count();
    assert!((4_800..=5_200).contains(&two), "{two}");
    // 20 çiftlik ardışık tohum dizilerinde de iki etiket görünür ve dizi dönüşümlü değil.
    let labels: Vec<PairLabel> = (100..120u64).map(label_for_seed).collect();
    assert!(labels.contains(&PairLabel::One) && labels.contains(&PairLabel::Two));
    assert!(labels.windows(2).any(|w| w[0] == w[1]));
    // İşletim sisteminin tohumları birbirinden farklı.
    assert_ne!(random_seed(), random_seed());
}

fn corr(x: &[Sample], y: &[Sample]) -> f64 {
    let dot: f64 = x.iter().zip(y).map(|(a, b)| a * b).sum();
    let ex: f64 = x.iter().map(|a| a * a).sum();
    let ey: f64 = y.iter().map(|a| a * a).sum();
    dot / (ex * ey).sqrt()
}

fn drawn(name: &str, kind: ComparisonKind) -> Drawings {
    let (request, dir) = request(name, 60.0);
    let plan = planned(&request);
    let d = draw(&request.outgoing, &request.incoming, &plan, kind, 48_000).unwrap();
    std::fs::remove_dir_all(dir).ok();
    d
}

#[test]
fn iki_cizim_ayni_yerde_yalnizca_karisim_farkli() {
    let d = drawn("kor-gecis-cizim", ComparisonKind::SmartVsFlat);
    let (ch, rate) = (d.channels, d.rate);
    assert_eq!(d.smart.len(), d.baseline.len());
    let secs = d.frames() as f64 / f64::from(rate);
    let mid = d.mid_frame as f64 / f64::from(rate);
    // Uzunluk akıllı örtüşme + iki yanda ROLL_SECS; geçişin ortası bölümün ortasında.
    assert!(
        (secs - (d.engine.overlap_secs + 2.0 * ROLL_SECS)).abs() < 0.01,
        "{secs} {:?}",
        d.engine
    );
    assert!((mid - secs / 2.0).abs() < 0.01);
    assert!(d.engine.overlap_secs > f64::from(FLAT_SECS));
    let speed = d.engine.speed;
    assert!((speed - 120.0 / 122.0).abs() < 1e-9, "{speed}");
    // Düz geçiş akıllının ortasında: gidenin ve gelenin aynı şarkı anları, 5 sn, normal hız.
    let (e, f) = (d.engine, d.baseline_engine);
    assert_eq!((f.overlap_secs, f.speed), (f64::from(FLAT_SECS), 1.0));
    assert!((f.out_at_secs + 2.5 - (e.out_at_secs + e.overlap_secs / 2.0)).abs() < 1e-9);
    assert!(
        (f.in_at_secs + 2.5 - (e.in_at_secs + e.overlap_secs / 2.0 * e.speed)).abs() < 1e-9,
        "{e:?} {f:?}"
    );
    // Aynı giden bölüm: iki geçişten önceki ilk 3 sn örnek örnek aynı (ilinti ~1).
    let head = |s: &[Sample]| window(s, ch, rate, 0.5, 3.5);
    assert!(corr(&head(&d.smart), &head(&d.baseline)) > 0.999);

    let amp = |s: &[Sample], from: f64, to: f64, hz: f64| {
        let w = window(s, ch, rate, from, to);
        fit(&w, hz, rate).0
    };
    // Son 3 sn (yalnızca gelen): akıllıda gelen varispeed'le çalar (bas 82 · hız Hz), düzde
    // normal hızda (82 Hz). Biri ötekinin frekansında zayıf.
    let (end_from, end_to) = (secs - 3.0, secs);
    let slow = 82.0 * speed;
    let smart_slow = amp(&d.smart, end_from, end_to, slow);
    let smart_fast = amp(&d.smart, end_from, end_to, 82.0);
    let flat_slow = amp(&d.baseline, end_from, end_to, slow);
    let flat_fast = amp(&d.baseline, end_from, end_to, 82.0);
    assert!(smart_slow > 5.0 * smart_fast, "{smart_slow} {smart_fast}");
    assert!(flat_fast > 5.0 * flat_slow, "{flat_fast} {flat_slow}");

    // Bas takası: akıllıda geçişin ilk yarısında gelenin bası kısık (−30 dB raf), düzde
    // geçişin ortasından hemen önce gelenin bası duyulur (eşit güçlü karışım).
    let smart_in_first_half = amp(
        &d.smart,
        mid - d.engine.overlap_secs / 2.0 + 1.0,
        mid - 1.0,
        slow,
    );
    let flat_in_before_mid = amp(&d.baseline, mid - 1.5, mid - 0.5, 82.0);
    assert!(
        smart_in_first_half < 0.1 * smart_slow,
        "{smart_in_first_half} {smart_slow}"
    );
    assert!(
        flat_in_before_mid > 0.3 * flat_fast,
        "{flat_in_before_mid} {flat_fast}"
    );
    // Düzde gidenin bası geçişin ortasından 3 sn sonra bitmiştir (5 sn'lik geçiş; kalan, gelenin
    // 60 Hz'lik kick'inin sızıntısı); akıllıda ortadan önceki 3 sn'de gidenin bası tam açıktır.
    let flat_out_after = amp(&d.baseline, mid + 3.0, mid + 6.0, 55.0);
    let flat_out_before = amp(&d.baseline, 0.5, 2.5, 55.0);
    assert!(flat_out_after < 0.2 * flat_out_before, "{flat_out_after}");
    let smart_out_after = amp(&d.smart, mid - 3.0, mid - 1.0, 55.0);
    assert!(smart_out_after > 0.9 * flat_out_before, "{smart_out_after}");
}

#[test]
fn bas_takasi_karsilastirmasinda_yalnizca_bas_takasi_farkli() {
    let d = drawn("kor-gecis-bas", ComparisonKind::BassSwapVsNoSwap);
    let (ch, rate) = (d.channels, d.rate);
    assert_eq!(d.baseline_engine, d.engine);
    assert_eq!(d.smart.len(), d.baseline.len());
    let secs = d.frames() as f64 / f64::from(rate);
    let mid = d.mid_frame as f64 / f64::from(rate);
    let part = |s: &[Sample], from: f64, to: f64| window(s, ch, rate, from, to);
    // Geçişten önce ve sonra iki çizim aynı (aynı plan, aynı hız; raf yalnızca örtüşmede).
    assert!(corr(&part(&d.smart, 0.5, 3.5), &part(&d.baseline, 0.5, 3.5)) > 0.999);
    let tail = (secs - 3.0, secs);
    assert!(
        corr(
            &part(&d.smart, tail.0, tail.1),
            &part(&d.baseline, tail.0, tail.1)
        ) > 0.99
    );
    // Örtüşmenin ilk yarısında gelenin bası: bas takasında kısık, takassızda duyulur.
    let slow = 82.0 * d.engine.speed;
    let first_half = (mid - d.engine.overlap_secs / 2.0 + 1.0, mid - 1.0);
    let amp = |s: &[Sample]| fit(&part(s, first_half.0, first_half.1), slow, rate).0;
    let full = fit(&part(&d.smart, tail.0, tail.1), slow, rate).0;
    assert!(amp(&d.smart) < 0.1 * full, "{} {full}", amp(&d.smart));
    assert!(amp(&d.baseline) > 0.3 * full, "{} {full}", amp(&d.baseline));
}

#[test]
fn ses_yukseklikleri_esitlenir_ve_etiketler_dogru_yere() {
    let mut d = drawn("kor-gecis-esit", ComparisonKind::SmartVsFlat);
    // Sentetik çiftte iki çizim zaten yakın yükseklikte: düz çizim 6 dB kısılır ki eşitlemenin
    // gerçekten iş yaptığı görülsün (eşitleme kapatılınca bu test düşer).
    for x in &mut d.baseline {
        *x *= 0.5;
    }
    let lufs = |s: &[Sample]| abx::loudness(s, d.channels, d.rate).unwrap();
    let before = lufs(&d.smart) - lufs(&d.baseline);
    assert!(before > 5.0, "{before}");
    for smart_label in [PairLabel::One, PairLabel::Two] {
        let (clips, smart_minus_baseline) = label_clips(&d, smart_label);
        assert!((smart_minus_baseline - before).abs() < 1e-9);
        // Eşitlemeden sonra fark < 0,1 dB (ölçümle).
        let after = lufs(&clips.a) - lufs(&clips.b);
        assert!(after.abs() < 0.1, "önce {before} sonra {after}");
        assert_eq!(clips.frames, d.frames());
        // "1" (A bölümü) gerçekten etiketin çizimi: ilinti ~1 (yalnızca ölçek farkı).
        let (one, two) = match smart_label {
            PairLabel::One => (&d.smart, &d.baseline),
            PairLabel::Two => (&d.baseline, &d.smart),
        };
        assert!(corr(&clips.a, one) > 0.999);
        assert!(corr(&clips.b, two) > 0.999);
        assert!(corr(&clips.a, two) < 0.9);
    }
}

#[test]
fn plan_yapilamayan_cift_dinletilmez_ayrica_kaydedilir() {
    let (mut request, dir) = request("kor-gecis-plansiz", 20.0);
    // Gelenin temposu çok farklı: planlayıcı Safe verir.
    request.incoming.plan_input.bpm = 90.0;
    let error = CrossfadeAbx::prepare(&request).err().unwrap();
    let message = error.to_string();
    assert!(message.contains("planı yapılamadı"), "{message}");
    let file = results::read(&request.results_path).unwrap();
    assert!(file.trials.is_empty());
    assert_eq!(file.skipped.len(), 1);
    assert_eq!(file.skipped[0].outgoing, request.outgoing.path);
    assert!(!file.skipped[0].reason.is_empty());
    assert_eq!(results::summarize(&file).skipped, 1);
    assert!(results::summarize(&file).kinds.iter().all(|k| k.pairs == 0));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn yanit_kaydedilir_tohum_ve_etiket_yazilir_ozet_yirmide() {
    let (request, dir) = request("kor-gecis-yanit", 60.0);
    let plan = planned(&request);
    // Dosyada 19 çift var (hepsi akıllı tercih edilmiş).
    let mut prior = ResultsFile::default();
    let prepared = CrossfadeAbx::prepare_with_plan(&request, &plan).unwrap();
    assert_eq!(prepared.smart_label(), label_for_seed(7));
    for i in 0..19 {
        let mut r = prepared.record.clone();
        r.preference = r.smart_label;
        r.recorded_at = i;
        prior.trials.push(r.clone());
        // Öteki türün kayıtları bu türün sayısına girmez.
        if i < 5 {
            prior.trials.push(PairRecord {
                kind: ComparisonKind::BassSwapVsNoSwap,
                ..r
            });
        }
    }
    crate::atomic_file::write(&request.results_path, &serde_json::to_vec(&prior).unwrap()).unwrap();

    let mut test = prepared.start().unwrap();
    let status = test.status();
    assert!(status.active && !status.answered && status.playing.is_none());
    assert_eq!(status.recorded_pairs, 19);
    assert!(status.summary.is_none(), "20 çiftten önce özet görünmez");
    assert!((status.mid_secs - status.clip_secs / 2.0).abs() < 0.01);
    test.select(PairLabel::Two);
    assert_eq!(test.status().playing, Some(PairLabel::Two));
    test.pause();
    assert_eq!(test.status().playing, None);

    let smart = label_for_seed(7);
    let flat = match smart {
        PairLabel::One => PairLabel::Two,
        PairLabel::Two => PairLabel::One,
    };
    test.answer_after(flat, 33.5).unwrap();
    // İkinci yanıt yok sayılır.
    test.answer_after(smart, 40.0).unwrap();
    let status = test.status();
    assert!(status.answered);
    assert_eq!(status.recorded_pairs, 20);
    assert_eq!(status.kind, ComparisonKind::SmartVsFlat);
    let summary = status.summary.unwrap();
    let flat_kind = &summary.kinds[0];
    assert_eq!(flat_kind.kind, ComparisonKind::SmartVsFlat);
    assert_eq!((flat_kind.pairs, flat_kind.smart_preferred), (20, 19));
    assert_eq!(flat_kind.p_value, crate::audio::abx::binomial_tail(19, 20));
    assert_eq!(
        (summary.kinds[1].pairs, summary.kinds[1].smart_preferred),
        (5, 5)
    );

    let file = results::read(&request.results_path).unwrap();
    assert_eq!(file.trials.len(), 25);
    let last = file.trials.last().unwrap();
    assert_eq!(last.seed, 7);
    assert_eq!(last.smart_label, smart);
    assert_eq!(last.preference, flat);
    assert!(!last.smart_preferred());
    assert_eq!(last.decision_secs, 33.5);
    assert_eq!(last.plan.kind, PlanKind::Aligned);
    assert_eq!(last.plan.overlap_secs, plan.overlap_secs);
    assert!(last.bass_swap);
    assert_eq!(last.kind, ComparisonKind::SmartVsFlat);
    assert_eq!(last.baseline_overlap_secs, f64::from(FLAT_SECS));
    assert!(last.recorded_at > 0);
    assert_eq!(summary_of(&request.results_path).unwrap(), summary);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn kayit_yazilamazsa_cift_yanitlanmamis_kalir() {
    let (mut request, dir) = request("kor-gecis-yazilamaz", 60.0);
    let plan = planned(&request);
    // Sonuç dosyasının yerinde bir klasör: yazma başarısız olur.
    request.results_path = dir.join("klasor");
    std::fs::create_dir_all(request.results_path.join("ic")).unwrap();
    let mut test = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    assert!(test.status().notice.is_some());
    assert!(test.answer_after(PairLabel::One, 1.0).is_err());
    assert!(!test.status().answered);
    std::fs::remove_dir_all(dir).ok();
}
