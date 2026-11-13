//! Dinleme günlüğünün oynatıcıyla birlikte sınanması: sanal çıkışla gerçek oturum geçişleri,
//! boşluksuz geçiş ve çekirdeğin kendiliğinden geçişi. İzleyicinin kendi mantığı `listening.rs`'te
//! saf olarak sınanır; burada yalnızca oynatıcının doğru anlarda doğru konumla bağlandığı görülür.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::*;
use crate::audio::output;
use crate::audio::test_util::{temp_path, write_wav};
use crate::library::listening::{EndReason, ListenSource, OpenIntent, PlayRecord, StartReason};

/// Koşul sağlanana kadar (en fazla 10 sn) bekler.
fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// Tek kanallı, `secs` saniyelik test şarkısı (sanal çıkış ~50 kat hızlı çaldığı için 300 sn'lik
/// şarkı testin eylemleri sürerken bitmez).
fn song(name: &str, secs: u32) -> PathBuf {
    let path = temp_path(name);
    let frames = secs as usize * 8_000;
    write_wav(&path, 8_000, 1, frames, |frame, _| {
        frame as f64 / frames as f64
    });
    path
}

fn logged_player() -> (Player, Receiver<PlayRecord>) {
    let (sender, receiver) = channel();
    let mut player = Player::new();
    player.set_listening_sink(Some(sender));
    (player, receiver)
}

fn drain(receiver: &Receiver<PlayRecord>) -> Vec<PlayRecord> {
    receiver.try_iter().collect()
}

fn position(player: &mut Player) -> f64 {
    player.status().position_secs
}

fn near(heard_ms: i64, secs: f64) -> bool {
    (heard_ms as f64 / 1000.0 - secs).abs() < 0.1
}

#[test]
fn sonuna_kadar_calan_sarki_tam_dinleme_olarak_yazilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-tam.wav", 2);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    assert!(drain(&rx).is_empty(), "durum sorulmadan yoklama olmadı");
    player.status();
    let records = drain(&rx);
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.path, a.to_string_lossy());
    assert_eq!(record.end, EndReason::Completed);
    assert_eq!(record.start, StartReason::Picked);
    assert!(near(record.heard_ms, 2.0), "{}", record.heard_ms);
    assert_eq!(record.duration_ms, Some(2_000));
    assert!(!record.sought);
    // Bitmiş oturum bir daha yazılmaz.
    player.status();
    player.shutdown();
    assert!(drain(&rx).is_empty());
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}

#[test]
fn bosluksuz_gecis_iki_ayri_tam_dinleme_yazar() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-bg-a.wav", 4);
    let b = song("dinleme-bg-b.wav", 4);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.status().gapless_count == 1));
    // Geçiş yoklamada yakalanır: A tamamen duyuldu, B'nin dinlemesi başladı.
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0].path, a.to_string_lossy());
    assert_eq!(records[0].end, EndReason::Completed);
    assert_eq!(records[0].start, StartReason::Picked);
    assert!(near(records[0].heard_ms, 4.0), "{}", records[0].heard_ms);
    assert_eq!(records[1].path, b.to_string_lossy());
    assert_eq!(records[1].end, EndReason::Completed);
    assert_eq!(records[1].start, StartReason::Queue);
    assert_eq!(records[1].prev_path.as_deref(), Some(&*a.to_string_lossy()));
    assert!(near(records[1].heard_ms, 4.0), "{}", records[1].heard_ms);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn sonraki_atlama_ve_kapanis_nedenleriyle_baglami_yazar() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-atla-a.wav", 300);
    let b = song("dinleme-atla-b.wav", 300);
    let (mut player, rx) = logged_player();
    player.note_open_intent(OpenIntent::Pick, Some(ListenSource::Ordered));
    player.load(&a, true).unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    let at_skip = position(&mut player);

    player.note_open_intent(OpenIntent::Next, Some(ListenSource::Shuffled));
    player.load(&b, true).unwrap();
    let records = drain(&rx);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].end, EndReason::Skipped);
    assert_eq!(records[0].start, StartReason::Picked);
    assert_eq!(records[0].source, Some(ListenSource::Ordered));
    let heard = records[0].heard_ms as f64 / 1000.0;
    assert!(heard >= 1.0 && heard < at_skip + 3.0, "{heard} / {at_skip}");

    assert!(wait_until(|| position(&mut player) > 1.0));
    player.shutdown();
    let records = drain(&rx);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].path, b.to_string_lossy());
    assert_eq!(records[0].end, EndReason::Closed);
    assert_eq!(records[0].start, StartReason::Next);
    assert_eq!(records[0].source, Some(ListenSource::Shuffled));
    assert_eq!(records[0].prev_path.as_deref(), Some(&*a.to_string_lossy()));
    // Oynatıcı kapanınca göndericiyi bırakır: yazıcı kuyruğu boşaltıp bitebilir.
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn sarma_atlanan_kismi_saymaz_durdurma_ve_cal_ayri_dinleme_olur() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-sar.wav", 300);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    player.seek(100.0).unwrap();
    assert!(wait_until(|| position(&mut player) > 101.0));
    assert!(drain(&rx).is_empty(), "sarma dinlemeyi bitirmez");

    player.stop().unwrap();
    let records = drain(&rx);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].end, EndReason::Stopped);
    assert!(records[0].sought);
    let heard = records[0].heard_ms as f64 / 1000.0;
    // Yaklaşık 1 sn + 1 sn duyuldu; 100 saniyelik atlama sayılmadı.
    assert!((2.0..20.0).contains(&heard), "{heard}");

    // Durdurulmuş şarkı "Çal" ile yeniden başlar: yeni dinleme.
    player.play().unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    player.shutdown();
    let records = drain(&rx);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].start, StartReason::Resumed);
    assert_eq!(records[0].end, EndReason::Closed);
    assert!(!records[0].sought);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}

#[test]
fn duraklatma_dinleme_suresini_bolmez_ve_ayri_kayit_yazmaz() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-duraklat.wav", 300);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    player.pause();
    let paused_at = position(&mut player);
    std::thread::sleep(Duration::from_millis(60));
    player.play().unwrap();
    assert!(wait_until(|| position(&mut player) > paused_at + 1.0));
    assert!(drain(&rx).is_empty());
    let at_close = position(&mut player);
    player.shutdown();
    let records = drain(&rx);
    assert_eq!(records.len(), 1, "{records:?}");
    let heard = records[0].heard_ms as f64 / 1000.0;
    // Duraklatma konumu ilerletmez, bu yüzden duyulan süre kapanıştaki konuma yakın kalır.
    assert!(
        heard >= paused_at + 1.0 - 0.2 && heard <= at_close + 3.0,
        "{heard} / {paused_at} / {at_close}"
    );
    assert_eq!(records[0].start, StartReason::Picked);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}

#[test]
fn cekirdegin_kendiliginden_gecisi_arayuz_olmadan_kaydedilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-oto-a.wav", 2);
    let b = temp_path("dinleme-oto-b.wav");
    // 3 kanal: stereo akışa eklenemez, boşluksuz geçilmez (oturum biter, çekirdek açar).
    write_wav(&b, 8_000, 3, 16_000, |frame, _| frame as f64 / 16_000.0);
    let (sender, rx) = channel();
    let player = Mutex::new(Player::new());
    {
        let mut p = player.lock().unwrap();
        p.set_listening_sink(Some(sender));
        p.load(&a, true).unwrap();
        p.set_next(Some(b.clone()));
    }
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Started);
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    player.lock().unwrap().status();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0].path, a.to_string_lossy());
    assert_eq!(records[0].end, EndReason::Completed);
    assert_eq!(records[0].start, StartReason::Picked);
    assert_eq!(records[1].path, b.to_string_lossy());
    assert_eq!(records[1].end, EndReason::Completed);
    assert_eq!(records[1].start, StartReason::Queue);
    assert_eq!(records[1].prev_path.as_deref(), Some(&*a.to_string_lossy()));
    assert!(near(records[1].heard_ms, 2.0), "{}", records[1].heard_ms);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn biten_sarkiyi_yeniden_calmak_ilkini_tamamlar_yenisini_baslatir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-tekrar.wav", 2);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    // Durum sorulmadan Çal'a basıldı: biten dinleme geçişte yakalanır.
    player.play().unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0].end, EndReason::Completed);
    assert_eq!(records[0].start, StartReason::Picked);
    assert_eq!(records[1].end, EndReason::Completed);
    assert_eq!(records[1].start, StartReason::Resumed);
    // Aynı şarkı "kendisinden sonra" gelmiş sayılmaz.
    assert_eq!(records[1].prev_path, None);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}

#[test]
fn gonderici_yokken_oynatici_aynen_calisir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-yok.wav", 2);
    let mut player = Player::new();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    player.shutdown();
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}

#[test]
fn duraklatma_bosluksuz_siniri_once_yakalar_yeni_sarkinin_suresi_kaybolmaz() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-dur-a.wav", 4);
    let b = song("dinleme-dur-b.wav", 300);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    // Yoklama (durum sorgusu) yapılmadan sınır geçilir ve B'de 1 sn'den fazla çalınır.
    let on_b = |player: &Player| {
        player.session.as_ref().is_some_and(|s| {
            s.shared.now_playing_index() == Some(1)
                && s.shared.now_playing().is_some_and(|(_, secs)| secs > 1.0)
        })
    };
    assert!(wait_until(|| on_b(&player)));
    player.pause();
    player.shutdown();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0].path, a.to_string_lossy());
    assert_eq!(records[1].path, b.to_string_lossy());
    assert!(
        records[1].heard_ms >= 1_000,
        "B'nin duyulan süresi kayboldu: {}",
        records[1].heard_ms
    );
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn sarki_hizi_aygit_hizindan_farkliyken_gecen_sarkinin_suresi_dogru() {
    // 22 050 Hz şarkılar 48 kHz sanal aygıtta çalar (oran 0,459…): geçen şarkının duyulan aralığı
    // aygıt karelerinden şarkı saniyesine doğru çevrilmeli.
    output::simulated::set_device_rate(Some(48_000));
    let make = |name: &str| {
        let path = temp_path(name);
        write_wav(&path, 22_050, 1, 22_050 * 4, |frame, _| {
            frame as f64 / 88_200.0
        });
        path
    };
    let (a, b) = (make("dinleme-oran-a.wav"), make("dinleme-oran-b.wav"));
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    player.set_next(Some(b.clone()));
    assert!(wait_until(|| player.status().gapless_count == 1));
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    for record in &records {
        assert_eq!(record.end, EndReason::Completed);
        assert!(near(record.heard_ms, 4.0), "{}", record.heard_ms);
    }
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

#[test]
fn geri_bildirim_calan_dinlemenin_kaydina_yazilir_sonrakine_gecmez() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-begen-a.wav", 300);
    let b = song("dinleme-begen-b.wav", 300);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    assert!(player.set_listening_feedback(&a, 1));
    assert_eq!(player.listening_feedback(&a), Some(1));
    // Çalmayan şarkıya yazılamaz.
    assert!(!player.set_listening_feedback(&b, 1));

    player.load(&b, true).unwrap();
    assert!(wait_until(|| position(&mut player) > 1.0));
    assert_eq!(player.listening_feedback(&b), None);
    player.shutdown();
    let records = drain(&rx);
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(records[0].feedback, Some(1));
    assert_eq!(records[1].feedback, None);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Sapma 9: Otomatik DJ setinin şarkıları boşluksuz geçişle duyulunca `AutoDj`, kullanıcının araya
/// eklediği şarkı `Queue` yazılır; ilk şarkıyı kullanıcı seçti (`Picked`). Sıradaki her şarkı
/// arayüzün yaptığı gibi bir öncekinin duyulmasından sonra bildirilir.
#[test]
fn otomatik_dj_seti_bosluksuz_geciste_dj_ve_araya_eklenen_ayri_yazilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-dj-a.wav", 20);
    let b = song("dinleme-dj-b.wav", 20);
    let x = song("dinleme-dj-x.wav", 20);
    let c = song("dinleme-dj-c.wav", 3);
    let (mut player, rx) = logged_player();
    player.note_open_context(OpenIntent::Pick, Some(ListenSource::Ordered), false);
    player.load(&a, true).unwrap();
    player.set_next_from(Some(b.clone()), true);
    assert!(wait_until(|| player.status().gapless_count == 1));
    // Kullanıcı "Sıradakine ekle" ile DJ setinin arasına kendi şarkısını koydu.
    player.set_next_from(Some(x.clone()), false);
    assert!(wait_until(|| player.status().gapless_count == 2));
    player.set_next_from(Some(c.clone()), true);
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    let records = drain(&rx);
    let got: Vec<_> = records
        .iter()
        .map(|r| (r.path.clone(), r.start, r.end))
        .collect();
    let text = |p: &PathBuf| p.to_string_lossy().into_owned();
    assert_eq!(
        got,
        vec![
            (text(&a), StartReason::Picked, EndReason::Completed),
            (text(&b), StartReason::AutoDj, EndReason::Completed),
            (text(&x), StartReason::Queue, EndReason::Completed),
            (text(&c), StartReason::AutoDj, EndReason::Completed),
        ]
    );
    output::simulated::set_device_rate(None);
    for path in [a, b, x, c] {
        std::fs::remove_file(path).ok();
    }
}

/// Çekirdek DJ şarkısını akışa almışken (duyulmadan) kullanıcı araya şarkı ekler: arayüz yeni
/// sıradakini bildirir, alınmış DJ şarkısı yine `AutoDj` yazılır, eklenen `Queue`.
#[test]
fn otomatik_dj_sarkisi_alinmisken_araya_eklenen_isareti_bozmaz() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-djal-a.wav", 20);
    let b = song("dinleme-djal-b.wav", 20);
    let x = song("dinleme-djal-x.wav", 3);
    let (mut player, rx) = logged_player();
    player.load(&a, true).unwrap();
    player.set_next_from(Some(b.clone()), true);
    assert!(wait_until(
        || player.status().taken_next.as_deref() == Some(b.as_path())
    ));
    player.set_next_from(Some(x.clone()), false);
    assert!(wait_until(|| player.state() == PlaybackState::Ended));
    player.status();
    let records = drain(&rx);
    let got: Vec<_> = records.iter().map(|r| (r.path.clone(), r.start)).collect();
    assert_eq!(
        got,
        vec![
            (a.to_string_lossy().into_owned(), StartReason::Picked),
            (b.to_string_lossy().into_owned(), StartReason::AutoDj),
            (x.to_string_lossy().into_owned(), StartReason::Queue),
        ]
    );
    output::simulated::set_device_rate(None);
    for path in [a, b, x] {
        std::fs::remove_file(path).ok();
    }
}

/// Boşluksuz geçilemeyen DJ şarkısını çekirdek kendisi açar (arayüz uyurken): `AutoDj`. Aynı yol
/// sonra işaretsiz bildirilirse (kullanıcının sırası) işaret kalkar.
#[test]
fn cekirdegin_kendiliginden_actigi_dj_sarkisi_otomatik_dj_yazilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-djoto-a.wav", 2);
    let b = temp_path("dinleme-djoto-b.wav");
    // 3 kanal: stereo akışa eklenemez, boşluksuz geçilmez (oturum biter, çekirdek açar).
    write_wav(&b, 8_000, 3, 16_000, |frame, _| frame as f64 / 16_000.0);
    let (sender, rx) = channel();
    let player = Mutex::new(Player::new());
    {
        let mut p = player.lock().unwrap();
        p.set_listening_sink(Some(sender));
        p.load(&a, true).unwrap();
        p.set_next_from(Some(b.clone()), true);
    }
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Started);
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    // Bitmiş B'den sonra yine B, bu kez kullanıcının sırasından (işaretsiz).
    player.lock().unwrap().set_next_from(Some(b.clone()), false);
    assert_eq!(advance_ended(&player, Duration::ZERO), Advance::Started);
    assert!(wait_until(
        || player.lock().unwrap().state() == PlaybackState::Ended
    ));
    player.lock().unwrap().status();
    let records = drain(&rx);
    let starts: Vec<_> = records.iter().map(|r| r.start).collect();
    assert_eq!(
        starts,
        vec![StartReason::Picked, StartReason::AutoDj, StartReason::Queue],
        "{records:?}"
    );
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
    std::fs::remove_file(b).ok();
}

/// Arayüzün açtığı DJ şarkısı: "Sonraki" ve sıranın ilerlemesi `AutoDj`; kullanıcının setten bir
/// şarkıya tıklaması `Picked`, "Önceki" `Previous`; işaretsiz "Sonraki" `Next`.
#[test]
fn arayuzun_actigi_dj_sarkisi_niyete_gore_yazilir() {
    output::simulated::set_device_rate(Some(48_000));
    let a = song("dinleme-djac-a.wav", 300);
    let (mut player, rx) = logged_player();
    let cases = [
        (OpenIntent::Next, true, StartReason::AutoDj),
        (OpenIntent::Auto, true, StartReason::AutoDj),
        (OpenIntent::Pick, true, StartReason::Picked),
        (OpenIntent::Previous, true, StartReason::Previous),
        (OpenIntent::Next, false, StartReason::Next),
        (OpenIntent::Auto, false, StartReason::Queue),
    ];
    for (intent, auto_dj, _) in cases {
        player.note_open_context(intent, Some(ListenSource::Ordered), auto_dj);
        // Her açılış bir öncekini bitirir; aynı şarkı olsa da yeni dinleme başlar.
        player.load(&a, true).unwrap();
        assert!(wait_until(|| position(&mut player) > 0.6));
    }
    player.shutdown();
    let starts: Vec<_> = drain(&rx).iter().map(|r| r.start).collect();
    let expected: Vec<_> = cases.iter().map(|c| c.2).collect();
    assert_eq!(starts, expected);
    output::simulated::set_device_rate(None);
    std::fs::remove_file(a).ok();
}
