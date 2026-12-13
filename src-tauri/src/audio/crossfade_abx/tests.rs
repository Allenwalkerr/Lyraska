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
        bar_beats: Vec::new(),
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
fn germe_karsilastirmasinda_gelen_perdesini_korur_varispeedde_kayar() {
    let d = drawn("kor-gecis-germe", ComparisonKind::StretchVsVarispeed);
    let (ch, rate) = (d.channels, d.rate);
    // Aynı plan, aynı uzunluk: zaman eşlemesi iki yolda aynı (P6), yalnızca perde farklı.
    assert_eq!(d.baseline_engine, d.engine);
    assert_eq!(d.smart.len(), d.baseline.len());
    let speed = d.engine.speed;
    assert!((speed - 120.0 / 122.0).abs() < 1e-9, "{speed}");
    // Geçişten önce yalnızca giden: örnek örnek aynı.
    let head = |s: &[Sample]| window(s, ch, rate, 0.5, 3.5);
    assert_eq!(head(&d.smart), head(&d.baseline));
    // Son 3 sn (yalnızca gelen): germede bas 82 Hz'de kalır, varispeed'de 82 · hız Hz'e kayar.
    let secs = d.frames() as f64 / f64::from(rate);
    let amp = |s: &[Sample], hz: f64| fit(&window(s, ch, rate, secs - 3.0, secs), hz, rate).0;
    let (kept, shifted) = (amp(&d.smart, 82.0), amp(&d.smart, 82.0 * speed));
    assert!(kept > 5.0 * shifted, "germe: {kept} {shifted}");
    let (kept, shifted) = (amp(&d.baseline, 82.0), amp(&d.baseline, 82.0 * speed));
    assert!(shifted > 5.0 * kept, "varispeed: {shifted} {kept}");
}

#[test]
fn germe_karsilastirmasi_hizi_ayni_ciftte_reddedilir_kayda_yazmaz() {
    // Hız 1'de germe ile varispeed aynı sesi verir; %1'in altındaki hız farkında perde kayması
    // (≤ 17 sent) müzikte zor duyulur ve çift germenin bozulmasını işlenmemiş sesle ölçerdi.
    // Çift "plan yok" sayılmaz, kayda yazılmaz.
    let (mut request, dir) = request("kor-gecis-germe-hiz", 60.0);
    request.kind = ComparisonKind::StretchVsVarispeed;
    let mut plan = planned(&request);
    for ratio in [1.0, 1.0002, 0.9998, 1.009, 0.991] {
        plan.varispeed_ratio = ratio;
        let error = CrossfadeAbx::prepare_with_plan(&request, &plan)
            .err()
            .unwrap_or_else(|| panic!("{ratio}: reddedilmedi"));
        assert!(error.to_string().contains("%1"), "{ratio}: {error}");
        assert!(!request.results_path.exists(), "{ratio}");
    }
    // Öteki türler aynı planla hazırlanır.
    request.kind = ComparisonKind::BassSwapVsNoSwap;
    assert!(CrossfadeAbx::prepare_with_plan(&request, &plan).is_ok());
    std::fs::remove_dir_all(dir).ok();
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
fn cikis_efekti_karsilastirmasinda_yalnizca_giden_sarkinin_sonu_farkli() {
    for (name, kind) in [
        ("kor-gecis-suzgec", ComparisonKind::SweepVsPlain),
        ("kor-gecis-yanki", ComparisonKind::EchoVsPlain),
    ] {
        let d = drawn(name, kind);
        let (ch, rate) = (d.channels, d.rate);
        assert_eq!(d.baseline_engine, d.engine, "{kind:?}");
        assert_eq!(d.smart.len(), d.baseline.len(), "{kind:?}");
        let secs = d.frames() as f64 / f64::from(rate);
        let mid = d.mid_frame as f64 / f64::from(rate);
        let overlap = d.engine.overlap_secs;
        let part = |s: &[Sample], from: f64, to: f64| window(s, ch, rate, from, to);
        let rms = |s: &[Sample]| (s.iter().map(|x| x * x).sum::<f64>() / s.len() as f64).sqrt();
        let difference = |from: f64, to: f64| {
            let (a, b) = (part(&d.smart, from, to), part(&d.baseline, from, to));
            let diff: Vec<Sample> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
            rms(&diff) / rms(&b)
        };
        // İki çizim de bas takaslı (oynatıcının varsayılanı); efekt başlamadan önce örnek örnek aynı:
        // geçişten önce ve örtüşmenin ilk çeyreğinde.
        assert!(difference(0.5, 3.5) < 1e-6, "{kind:?} giriş");
        let start = mid - overlap / 2.0;
        assert!(
            difference(start, start + overlap / 4.0) < 1e-6,
            "{kind:?} ilk çeyrek"
        );
        // Örtüşmenin son çeyreğinde giden şarkı farklı çekilir. Fark küçüktür: sentetik gidenin
        // gücü bastadır ve bas takası onu ikinci yarıda zaten almıştır; efektin kendisi
        // `filter_sweep`/`echo_out` ve oynatıcının testlerinde ölçülür. Burada ölçülen, efektin
        // akıllı çizime girdiği ve yalnızca orada olduğu: aynı yerlerden binlerce kat büyük (ölçülen
        // süzgeçte ≈ 0,005, yankıda ≈ 0,009).
        let late = difference(mid + overlap / 4.0, mid + overlap / 2.0 - 0.1);
        assert!(late > 2e-3, "{kind:?} son çeyrek etkisiz: {late}");
        // Geçişten sonra (yalnızca gelen) aynı.
        assert!(difference(secs - 3.0, secs) < 1e-3, "{kind:?} çıkış");
    }
}

#[test]
fn duzey_farki_olculur_kazanc_uygulanmaz_etiketler_dogru_yere() {
    let mut d = drawn("kor-gecis-esit", ComparisonKind::SmartVsFlat);
    // Gerçek çiftte düzey farkı küçük (yalnızca karışım yöntemi): ölçülür, eşiğin altında.
    let natural = differing_level_db(&d);
    assert!(natural.abs() < 3.0, "{natural}");
    // Düz çizim 6 dB kısılır: fark ölçülür ve kayda gider, çizimlere kazanç verilmez.
    for x in &mut d.baseline {
        *x *= 0.5;
    }
    let six = 20.0 * 2f64.log10();
    for smart_label in [PairLabel::One, PairLabel::Two] {
        let (clips, smart_minus_baseline) = label_clips(&d, smart_label);
        // LUFS kapısı yüzünden tam 6,02 değil.
        assert!(
            (smart_minus_baseline - six).abs() < 0.1,
            "{smart_minus_baseline}"
        );
        let one_minus_two = match smart_label {
            PairLabel::One => smart_minus_baseline,
            PairLabel::Two => -smart_minus_baseline,
        };
        assert_eq!(clips.level_diff_db, one_minus_two);
        assert_eq!(clips.frames, d.frames());
        // "1" (A bölümü) örnek örnek etiketin çizimi.
        let (one, two) = match smart_label {
            PairLabel::One => (&d.smart, &d.baseline),
            PairLabel::Two => (&d.baseline, &d.smart),
        };
        assert!(clips.a[..] == one[..] && clips.b[..] == two[..]);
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
        // Farklı çiftler (aynı çiftin tekrarı tek sayılır).
        r.incoming = PathBuf::from(format!("/m/gelen-{i}.flac"));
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

    // Özet hazırlıkta okunur (kilit dışında): dosya yazıldıktan sonra yeniden hazırla.
    let mut test = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    let status = test.status();
    assert!(status.active && !status.answered && status.playing.is_none());
    assert_eq!(status.recorded_pairs, 19);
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
    test.answer_after(flat, Some(true), 33.5).unwrap();
    // İkinci yanıt yok sayılır.
    test.answer_after(smart, None, 40.0).unwrap();
    let status = test.status();
    assert!(status.answered);
    assert_eq!(status.recorded_pairs, 20);
    assert_eq!(status.kind, ComparisonKind::SmartVsFlat);
    // Test sürerken özet yok (20. çiftte bile); test kapanınca ilerlemede görünür.
    assert!(pair::overview(&request.results_path, true)
        .summary
        .is_none());
    let summary = pair::overview(&request.results_path, false)
        .summary
        .unwrap();
    let flat_kind = &summary.kinds[0];
    assert_eq!(flat_kind.kind, ComparisonKind::SmartVsFlat);
    assert_eq!((flat_kind.pairs, flat_kind.smart_preferred), (20, 19));
    assert_eq!(flat_kind.p_value, crate::audio::abx::binomial_tail(19, 20));
    // Öteki tür (5 çift) dinleyiciye giden özette yok: ara sonucu görünmez.
    assert_eq!(summary.kinds.len(), 1);
    assert_eq!(flat_kind.familiar, 1);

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
    assert_eq!(last.familiar, Some(true));
    // Bütün özet (ölçüm için) iki türü de verir.
    let full = summary_of(&request.results_path).unwrap();
    // Dinleyiciye giden özet 20'de donmuş, bir sonraki eşik 30; ölçüm özeti donmaz.
    assert_eq!(summary.kinds[0].next_reveal, Some(30));
    assert_eq!(
        full.kinds[0],
        KindSummary {
            next_reveal: None,
            ..summary.kinds[0].clone()
        }
    );
    assert_eq!((full.kinds[1].pairs, full.kinds[1].smart_preferred), (5, 5));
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
    assert!(test.answer_after(PairLabel::One, None, 1.0).is_err());
    assert!(!test.status().answered);
    std::fs::remove_dir_all(dir).ok();
}

// --- İnceleme bulgularının testleri (önce düşen) ---

#[test]
fn ozet_yalnizca_yirmiye_ulasan_turu_gosterir() {
    let (request, dir) = request("kor-gecis-sizinti", 60.0);
    let plan = planned(&request);
    let prepared = CrossfadeAbx::prepare_with_plan(&request, &plan).unwrap();
    let mut prior = ResultsFile::default();
    for i in 0..19u64 {
        let mut r = prepared.record.clone();
        r.incoming = PathBuf::from(format!("/m/gelen-{i}.flac"));
        r.preference = r.smart_label;
        prior.trials.push(r.clone());
        if i < 5 {
            prior.trials.push(PairRecord {
                kind: ComparisonKind::BassSwapVsNoSwap,
                ..r
            });
        }
    }
    crate::atomic_file::write(&request.results_path, &serde_json::to_vec(&prior).unwrap()).unwrap();
    let mut test = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    test.answer_after(PairLabel::One, None, 3.0).unwrap();
    let summary = pair::overview(&request.results_path, false)
        .summary
        .unwrap();
    // Bas takası türü 5 çiftte: sayısı ve p değeri dinleyiciye gitmez.
    assert_eq!(summary.kinds.len(), 1, "{summary:?}");
    assert_eq!(summary.kinds[0].kind, ComparisonKind::SmartVsFlat);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn esitleme_ozdes_bolumleri_ozdes_birakir() {
    let d = drawn("kor-gecis-ozdes", ComparisonKind::SmartVsFlat);
    let ch = d.channels;
    // İki çizimin örnek örnek aynı olduğu baş bölüm.
    let same = d
        .smart
        .chunks_exact(ch)
        .zip(d.baseline.chunks_exact(ch))
        .take_while(|(a, b)| a == b)
        .count();
    assert!(same > d.rate as usize, "baş bölüm aynı olmalı: {same}");
    for label in [PairLabel::One, PairLabel::Two] {
        let (clips, _) = label_clips(&d, label);
        assert!(
            clips.a[..same * ch] == clips.b[..same * ch],
            "eşitlemeden sonra da örnek örnek aynı kalmalı"
        );
    }
}

#[test]
fn baslatma_sonuc_dosyasini_okumaz() {
    let (request, dir) = request("kor-gecis-kilit", 60.0);
    let plan = planned(&request);
    let prepared = CrossfadeAbx::prepare_with_plan(&request, &plan).unwrap();
    // Hazırlıktan sonra dosya okunamaz hale gelir: kurulum (oynatıcının kilidi altında) okumaz.
    std::fs::create_dir_all(request.results_path.join("ic")).unwrap();
    let test = prepared.start().unwrap();
    assert!(test.status().notice.is_none());
    std::fs::remove_dir_all(dir).ok();
}

/// Karıştırıcının `label` seçiliyken çaldığı (döngü ve geçiş kısmalarından uzak) orta bölüm.
fn mixed(clips: &Clips, label: PairLabel) -> Vec<Sample> {
    let mut mixer = crate::audio::abx::Mixer::new(clips.clone());
    let mut out = vec![0.0; clips.frames * clips.channels];
    mixer.fill(&mut out, label.source());
    let edge = (clips.rate as usize / 10) * clips.channels;
    out[edge..out.len() - edge].to_vec()
}

#[test]
fn etiket_calinan_cizimle_ve_kayitla_tutarli() {
    let (mut request, dir) = request("kor-gecis-etiket", 60.0);
    let plan = planned(&request);
    let d = draw(
        &request.outgoing,
        &request.incoming,
        &plan,
        request.kind,
        48_000,
    )
    .unwrap();
    // Akıllının "1"de ve "2"de olduğu iki tohum.
    let seeds: Vec<u64> = [PairLabel::One, PairLabel::Two]
        .iter()
        .map(|&l| (0..).find(|&s| label_for_seed(s) == l).unwrap())
        .collect();
    for seed in seeds {
        request.seed = Some(seed);
        let prepared = CrossfadeAbx::prepare_with_plan(&request, &plan).unwrap();
        let smart = prepared.smart_label();
        let other = match smart {
            PairLabel::One => PairLabel::Two,
            PairLabel::Two => PairLabel::One,
        };
        // Karıştırıcı akıllının etiketiyle örnek örnek akıllı çizimi, ötekiyle karşı çizimi çalar.
        let edge = (d.rate as usize / 10) * d.channels;
        let inner = |s: &[Sample]| s[edge..s.len() - edge].to_vec();
        assert!(
            mixed(&prepared.clips, smart) == inner(&d.smart),
            "{smart:?}"
        );
        assert!(
            mixed(&prepared.clips, other) == inner(&d.baseline),
            "{other:?}"
        );
        // Çalıcı seçilen etiketin bölümünü çalar.
        let mut test = prepared.start().unwrap();
        test.select(smart);
        assert_eq!(test.playback.selected_source(), smart.source());
        test.select(other);
        assert_eq!(test.playback.selected_source(), other.source());
        // Akıllıyı çalan etiket seçilince kayıt "akıllı tercih edildi" der.
        test.answer_after(smart, None, 1.0).unwrap();
        let file = results::read(&request.results_path).unwrap();
        let last = file.trials.last().unwrap();
        assert_eq!(last.seed, seed);
        assert!(last.smart_preferred());
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn yanit_kilit_disinda_yazilir_ikinci_yanit_alinmaz() {
    let (request, dir) = request("kor-gecis-ayrik", 60.0);
    let plan = planned(&request);
    let mut test = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    // İlk adım dosyaya dokunmaz; yazma sürerken gelen ikinci yanıt alınmaz.
    let first = test
        .begin_answer_after(PairLabel::One, Some(false), 2.0)
        .unwrap();
    assert!(!request.results_path.exists());
    assert!(test.begin_answer_after(PairLabel::Two, None, 2.5).is_none());
    assert!(!test.status().answered);
    let written = first.write();
    test.finish_answer(written).unwrap();
    assert!(test.status().answered);
    assert!(test.begin_answer_after(PairLabel::Two, None, 3.0).is_none());
    let file = results::read(&request.results_path).unwrap();
    assert_eq!(file.trials.len(), 1);
    assert_eq!(file.trials[0].preference, PairLabel::One);
    assert_eq!(file.trials[0].familiar, Some(false));

    // Yazılamazsa çift yeniden yanıtlanabilir; başka çiftin yanıtı bu çifte uygulanmaz.
    let mut other = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    let pending = other.begin_answer_after(PairLabel::Two, None, 1.0).unwrap();
    crate::atomic_file::fault::fail_next_after(10);
    assert!(other.finish_answer(pending.write()).is_err());
    assert!(!other.status().answered);
    let stale = test.begin_answer_after(PairLabel::One, None, 1.0);
    assert!(stale.is_none());
    let retry = other.begin_answer_after(PairLabel::Two, None, 1.5).unwrap();
    let mut third = CrossfadeAbx::prepare_with_plan(&request, &plan)
        .unwrap()
        .start()
        .unwrap();
    third.finish_answer(retry.write()).unwrap();
    assert!(!third.status().answered, "başka çiftin yanıtı");
    assert_eq!(
        results::read(&request.results_path).unwrap().trials.len(),
        2
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn plan_uygulanmadiysa_cizim_reddedilir() {
    let rate = 48_000;
    let seg = |first_output_frame: u64, start_frame: u64| OfflineSegment {
        path: PathBuf::new(),
        sample_rate: rate,
        first_output_frame,
        start_frame,
        rate_ratio: 1.0,
    };
    let engine = EnginePlan {
        out_at_secs: 10.0,
        in_at_secs: 2.0,
        overlap_secs: 20.0,
        speed: 1.0,
        beat_secs: 0.5,
    };
    let first = seg(0, 0);
    // Gelen giriş noktası gidenin çıkış karesine (480 000) düşmeli.
    for (offset, ok) in [(0, true), (2, true), (3, false), (480, false)] {
        let next = seg(480_000 + offset, 96_000);
        assert_eq!(
            check_plan_applied(&first, &next, &engine).is_ok(),
            ok,
            "{offset}"
        );
    }
}

// --- Arayüz komutlarının işi (`pair.rs`) ---

#[test]
fn cift_denetimi_hizalanani_ve_nedenini_verir() {
    let (request, dir) = request("kor-gecis-denetim", 60.0);
    let check = pair::check_sides(&request.outgoing, &request.incoming, request.kind);
    assert_eq!(
        check,
        pair::PairCheck {
            alignable: true,
            reason: None
        }
    );
    // Tempo farkı %10: hizalanamaz, neden anlaşılır ve planlayıcının ön eki tekrar etmez.
    let mut far = request.incoming.clone();
    far.plan_input.bpm = 132.0;
    let check = pair::check_sides(&request.outgoing, &far, request.kind);
    assert!(!check.alignable);
    let reason = check.reason.unwrap();
    assert!(reason.contains("hizalanamıyor"), "{reason}");
    assert!(reason.contains("tempo farkı"), "{reason}");
    assert!(!reason.contains("Kısa güvenli geçiş"), "{reason}");
    // Denetim sonuç dosyasına yazmaz ("atlandı" yalnızca kurulmaya çalışılan çiftte).
    assert!(!request.results_path.exists());
    std::fs::remove_dir_all(dir).ok();
}

/// Gelen şarkıyı verilen tempoyla yazar (giden 120 BPM kalır).
fn with_incoming_bpm(request: &mut CrossfadeAbxRequest, dir: &std::path::Path, bpm: f64) {
    let (_, mut track) = tracks(request.outgoing.plan_input.duration_secs);
    track.bpm = bpm;
    let path = dir.join(format!("gelen-{bpm}.wav"));
    track.write_wav(&path).unwrap();
    request.incoming = PairSide {
        path,
        plan_input: plan_input(&track),
        loudness: None,
    };
}

#[test]
fn cift_denetimi_ture_gore_planlar_germe_yuzde_dorde_kadar() {
    let (mut request, dir) = request("kor-gecis-denetim-tur", 60.0);
    let germe = ComparisonKind::StretchVsVarispeed;
    // %3,5 (124,2 / 120): varispeed'in sınırı (%2) dışında, germeninki (%4) içinde. Yalnızca germe
    // türü hizalar; öbür türler oynatıcının varsayılanıyla planlar.
    with_incoming_bpm(&mut request, &dir, 124.2);
    for kind in [
        ComparisonKind::SmartVsFlat,
        ComparisonKind::BassSwapVsNoSwap,
        ComparisonKind::SweepVsPlain,
        ComparisonKind::EchoVsPlain,
    ] {
        let check = pair::check_sides(&request.outgoing, &request.incoming, kind);
        assert!(!check.alignable, "{kind:?}");
        assert!(check.reason.unwrap().contains("tempo farkı"));
    }
    let check = pair::check_sides(&request.outgoing, &request.incoming, germe);
    assert_eq!(
        check,
        pair::PairCheck {
            alignable: true,
            reason: None
        }
    );
    // %4'ü aşan (125 / 120 = %4,17) germe türünde de hizalanmaz.
    let mut far = request.incoming.clone();
    far.plan_input.bpm = 125.0;
    let check = pair::check_sides(&request.outgoing, &far, germe);
    assert!(!check.alignable && check.reason.unwrap().contains("tempo farkı"));
    // %0,5: hizalanır ama germe ile varispeed farkı duyulmaz; denetim hazırlıkla aynı nedeni verir.
    let mut near = request.incoming.clone();
    near.plan_input.bpm = 120.6;
    let check = pair::check_sides(&request.outgoing, &near, germe);
    assert!(!check.alignable);
    assert_eq!(check.reason.as_deref(), Some(TOO_CLOSE_FOR_STRETCH));
    assert!(TOO_CLOSE_FOR_STRETCH.contains("%1–4"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn germe_turu_yuzde_uc_bucuk_farkli_cifti_hazirlar_oteki_tur_atlar() {
    let (mut request, dir) = request("kor-gecis-germe-genis", 60.0);
    with_incoming_bpm(&mut request, &dir, 124.2);
    // Varsayılan tür bu çifti planlayamaz: "plan yok" olarak kaydedilir.
    let error = CrossfadeAbx::prepare(&request).err().unwrap().to_string();
    assert!(error.contains("planı yapılamadı"), "{error}");
    // Germe türü aynı çifti %3,5 hızla hazırlar (hazırlık ile önden denetim aynı ayarla planlar).
    request.kind = ComparisonKind::StretchVsVarispeed;
    let prepared = CrossfadeAbx::prepare(&request).unwrap();
    let speed = prepared.record.plan.varispeed;
    // Gelen gidenin temposuna yavaşlatılır.
    assert!((speed - 120.0 / 124.2).abs() < 0.002, "{speed}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ayni_sarki_ya_da_onbellek_yoksa_cift_kurulmaz() {
    let (request, dir) = request("kor-gecis-ayni", 60.0);
    let path = &request.outgoing.path;
    let same = pair::sides(path, path, None, None).unwrap_err().to_string();
    assert!(same.contains("aynı olamaz"), "{same}");
    let no_cache = pair::sides(path, &request.incoming.path, None, None)
        .unwrap_err()
        .to_string();
    assert!(no_cache.contains("Analiz önbelleği"), "{no_cache}");
    let check = pair::check_pair(path, path, request.kind, None, None);
    assert!(!check.alignable && check.reason.unwrap().contains("aynı olamaz"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn analiz_edilmemis_sarki_nedeniyle_reddedilir() {
    let (request, dir) = request("kor-gecis-analizsiz", 60.0);
    let cache = crate::analysis::cache::AnalysisCache::open_in_memory().unwrap();
    let check = pair::check_pair(
        &request.outgoing.path,
        &request.incoming.path,
        request.kind,
        Some(&cache),
        None,
    );
    assert!(!check.alignable);
    assert!(
        check.reason.as_deref().unwrap().contains("analiz edilmedi"),
        "{check:?}"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn ilerleme_sayilari_verir_ozeti_yirmiye_kadar_saklar() {
    let (request, dir) = request("kor-gecis-ilerleme", 60.0);
    // Dosya yokken: sıfır, not yok.
    let empty = pair::overview(&request.results_path, false);
    assert!(empty.kinds.iter().all(|k| k.pairs == 0));
    assert_eq!(empty.kinds.len(), ComparisonKind::ALL.len());
    assert!(empty.summary.is_none() && empty.notice.is_none() && !empty.summary_held);
    assert_eq!(empty.reveal_pairs, 20);

    let prepared = CrossfadeAbx::prepare_with_plan(&request, &planned(&request)).unwrap();
    let mut file = ResultsFile::default();
    for i in 0..20u64 {
        let mut r = prepared.record.clone();
        r.incoming = PathBuf::from(format!("/m/gelen-{i}.flac"));
        if i < 19 {
            file.trials.push(PairRecord {
                kind: ComparisonKind::BassSwapVsNoSwap,
                ..r.clone()
            });
        }
        file.trials.push(r);
    }
    crate::atomic_file::write(&request.results_path, &serde_json::to_vec(&file).unwrap()).unwrap();
    let overview = pair::overview(&request.results_path, false);
    let count = |kind| {
        overview
            .kinds
            .iter()
            .find(|k| k.kind == kind)
            .unwrap()
            .pairs
    };
    assert_eq!(count(ComparisonKind::SmartVsFlat), 20);
    assert_eq!(count(ComparisonKind::BassSwapVsNoSwap), 19);
    assert!(!overview.summary_held);
    // Test kuruluyken özet verilmez, yalnızca tutulduğu söylenir.
    let held = pair::overview(&request.results_path, true);
    assert!(held.summary.is_none() && held.summary_held);
    assert_eq!(held.kinds, overview.kinds);
    let summary = overview.summary.unwrap();
    // 19 çiftlik tür özette yok.
    assert_eq!(summary.kinds.len(), 1);
    assert_eq!(summary.kinds[0].kind, ComparisonKind::SmartVsFlat);

    // Bozuk dosya: sayılar sıfır, not dolu (hata değil).
    std::fs::write(&request.results_path, b"bozuk").unwrap();
    let broken = pair::overview(&request.results_path, false);
    assert!(broken.notice.is_some() && broken.summary.is_none());
    std::fs::remove_dir_all(dir).ok();
}

/// Her tür iki çizimi yalnızca kendi farkıyla ayırır: başka bir boyut da ayrışırsa dinleyicinin
/// tercihi o türün özelliğine yazılamaz (ör. germe türünde karşı çizim bas takasını bırakırsa
/// tercih germeden mi bas takasından mı, bilinemez).
#[test]
fn her_tur_iki_cizimi_yalnizca_kendi_farkiyla_ayirir() {
    let smart = EnginePlan {
        out_at_secs: 60.0,
        in_at_secs: 8.0,
        overlap_secs: 16.0,
        speed: 1.02,
        beat_secs: 0.5,
    };
    for kind in ComparisonKind::ALL {
        let [(se, ss), (be, bs)] = kind.draw_styles(smart);
        assert_eq!(se, smart, "{kind:?}: akıllı çizim planın kendisi");
        assert!(ss.bass_swap, "{kind:?}: akıllı çizimde bas takası açık");
        let mut differs = Vec::new();
        if se != be {
            differs.push("plan");
        }
        if ss.bass_swap != bs.bass_swap {
            differs.push("bas takası");
        }
        if ss.outro != bs.outro {
            differs.push("çıkış efekti");
        }
        if ss.tempo != bs.tempo {
            differs.push("hız yolu");
        }
        let expected: &[&str] = match kind {
            // Düz geçiş, bilerek bütün akıllı geçişe karşı: plan ve bas takası birlikte.
            ComparisonKind::SmartVsFlat => &["plan", "bas takası"],
            ComparisonKind::BassSwapVsNoSwap => &["bas takası"],
            ComparisonKind::SweepVsPlain | ComparisonKind::EchoVsPlain => &["çıkış efekti"],
            ComparisonKind::StretchVsVarispeed => &["hız yolu"],
        };
        assert_eq!(differs, expected, "{kind:?}");
        assert_eq!(
            bs.tempo,
            TempoMatch::Varispeed,
            "{kind:?}: karşı çizim oynatıcının varsayılanı"
        );
        assert_eq!(
            bs.outro,
            OutroEffect::None,
            "{kind:?}: karşı çizim efektsiz"
        );
    }
}

#[test]
fn germe_turu_en_az_yuzde_bir_hiz_farki_ister_iki_yonde_de() {
    let engine = |speed| EnginePlan {
        out_at_secs: 60.0,
        in_at_secs: 8.0,
        overlap_secs: 16.0,
        speed,
        beat_secs: 0.5,
    };
    let kind = ComparisonKind::StretchVsVarispeed;
    // Sınır iki yönde aynı: hızlanma 1,01, yavaşlama 1/1,01 (perde kayması ikisinde de 17,2 sent).
    for speed in [1.01, 1.0 / 1.01, 1.02, 0.98] {
        assert!(kind.differs(&engine(speed)), "{speed}");
    }
    for speed in [1.0, 1.0001, 1.0099, 1.0 / 1.0099, 0.991] {
        assert!(!kind.differs(&engine(speed)), "{speed}");
    }
    // Öteki türler hız farkına bakmaz.
    for other in ComparisonKind::ALL.into_iter().filter(|k| *k != kind) {
        assert!(other.differs(&engine(1.0)), "{other:?}");
    }
}
