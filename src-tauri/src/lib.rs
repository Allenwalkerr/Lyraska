//! Lyraska çekirdeği.
//!
//! Modül yapısı:
//! - [`audio`]: ses motoru (çözme, 64-bit iç işlem, WASAPI çıkışı)
//! - [`analysis`]: şarkı haritası analizi (beat, ölçü, bölümler, drop, enerji)
//! - [`director`]: Görsel Yönetmen — şarkıyı önceden bilen koreografi (atmosfer, ritim, doku)
//! - [`visual_bridge`]: analiz ve çalma zamanını arayüzdeki görsellere taşıyan köprü
//! - [`library`]: müzik kütüphanesi (SQLite, klasör tarama, arama)
//! - [`milkdrop`]: MilkDrop sahnesi için kullanıcının kendi `.milk` dosyaları (okuma, çevirme)
//! - [`storage`]: kütüphane veritabanının şeması ve sıralı göçleri
//! - [`settings`]: kalıcı kullanıcı ayarları (ekolayzer vb.)
//! - [`commands`]: arayüzün çağırabildiği Tauri komutları
//! - [`diagnostics`]: yerel hata ve çökme günlüğü
//! - [`data_dirs`]: veri klasörleri ve tek örnek kilidi; [`atomic_file`]: bölünmez dosya yazma
//! - [`launch`]: "Birlikte aç": dosya yoluyla açılış ve çalışan kopyaya iletme
//! - [`backup`]: kullanıcı verisinin yedeği ve açılışta geri yüklenmesi
//! - [`session_state`]: kaldığı yerden sürdürme; [`media_keys`]: medya tuşları

pub mod analysis;
pub mod atomic_file;
pub mod audio;
pub mod backup;
pub mod commands;
pub mod data_dirs;
pub mod diagnostics;
pub mod director;
pub mod file_manager;
pub mod headphone_package;
pub mod launch;
pub mod library;
pub mod media_keys;
pub mod milkdrop;
pub mod session_state;
pub mod settings;
pub mod storage;
pub mod visual_bridge;

use tauri::Manager;

/// Kütüphane bir taramayla değişince arayüze gönderilen olay (`src/lib/backend.ts` dinler).
pub const LIBRARY_CHANGED_EVENT: &str = "kutuphane-degisti";
/// Çekirdek, boşluksuz geçilemeyen şarkı sonunda sıradakini kendisi açtı (arayüz durumu hemen sorar).
pub const PLAYBACK_ADVANCED_EVENT: &str = "calma-ilerledi";
/// Çekirdek sıradakini açmaya çalışırken eski oturumu kapattı ama açamadı (aygıt meşgul ya da yok):
/// çalan şarkı kalmadı. Yük: açılamayan şarkının yolu; arayüz sıradakine geçer.
pub const PLAYBACK_ADVANCE_FAILED_EVENT: &str = "calma-ilerleyemedi";
/// Şarkı bittikten sonra çekirdeğin sıradakini açmadan önce arayüze tanıdığı süre: sağlıklı
/// arayüz (250 ms yoklama) kendisi açar; yavaşlamış arayüzün yerine çekirdek geçer.
const AUTO_ADVANCE_GRACE: std::time::Duration = std::time::Duration::from_millis(1500);
/// Çekirdeğin şarkı bitişini yoklama aralığı.
const AUTO_ADVANCE_POLL: std::time::Duration = std::time::Duration::from_millis(250);
/// "Birlikte aç" dosya kutusunun yoklama aralığı (boş klasör okumak ucuzdur).
const LAUNCH_POLL: std::time::Duration = std::time::Duration::from_millis(500);
/// İkinci kopyanın, bıraktığı isteğin alınmasını bekleme süresi (yoklama aralığının birkaç katı)
/// ve kontrol sıklığı.
const FORWARD_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const FORWARD_STEP: std::time::Duration = std::time::Duration::from_millis(100);
/// Bir şarkının zamansız sözü arka planda sese oturtuldu (yük: şarkının yolu).
pub const LYRICS_ALIGNED_EVENT: &str = "sozler-zamanlandi";

/// Programı başlatır.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    // Küçük, kullanıcıya ait veri (ayarlar, işaretler) gezici klasörde (Roaming); büyük ve yeniden
    // üretilebilir veri (kütüphane + analiz önbelleği, günlükler) makineye özgü klasörde (Local).
    // Klasörler Tauri'den önce bulunur.
    let paths = data_dirs::locate(&context.config().identifier);
    // Tek örnek: kilit her zaman Local'da. Program zaten açıksa ikinci kopya hiçbir dosyaya
    // dokunmadan (taşıma, günlük) kapanır.
    // Yedekten geri yüklemeden sonraki yeniden başlatmada eski kopya kilidi bırakırken yenisi
    // açılabilir: bekleyen geri yükleme varsa kilit kısa süre beklenir.
    let restarting = paths
        .as_ref()
        .is_some_and(|(roaming, local)| backup::restore_waiting(&[local, roaming]));
    let lock = paths.as_ref().map(|(_, local)| {
        let wait = if restarting {
            std::time::Duration::from_secs(30)
        } else {
            std::time::Duration::ZERO
        };
        data_dirs::acquire_instance_lock_waiting(local, wait)
    });
    // "Birlikte aç": komut satırındaki müzik dosyaları (doğrulanmış; bkz. launch.rs). Dosya kutusu
    // kilidin yanında, Local'da durur: ikinci kopya buraya yazar, çalışan kopya buradan okur.
    // Geri yüklemeden sonraki yeniden başlatma dosyaları taşımaz (`launch::without_launch_files`).
    let launch_files = launch::launch_files(std::env::args_os());
    let mailbox = paths
        .as_ref()
        .map(|(_, local)| launch::Mailbox::new(local.join("acma-kutusu")));
    if let Some(Err(data_dirs::LockError::AlreadyRunning)) = lock {
        // Dosyayla açılan ikinci kopya yolları çalışan kopyaya bırakıp kapanır. Kutuya yazılamazsa
        // ya da çalışan kopya kısa sürede almazsa (kapanıyor, eski sürüm) istek geri çekilir ve
        // kullanıcıya söylenir: dosya sessizce kaybolmasın. Dosyasız kopya "zaten açık" der.
        match launch::forward(mailbox.as_ref(), &launch_files, FORWARD_WAIT, FORWARD_STEP) {
            launch::Forward::Delivered => {}
            launch::Forward::Failed => forward_failed_notice(),
            // Geri yüklemeden sonraki yeniden başlatma: eski kopya 30 sn'de kapanamadı.
            launch::Forward::NoFiles if restarting => diagnostics::notice_dialog(
                "Lyraska'nın önceki kopyası hâlâ kapanmadı. Birkaç saniye bekleyip Lyraska'yı \
                 yeniden açın; geri yüklenecek yedek açılışta uygulanır, verilerinize dokunulmadı.",
                false,
            ),
            launch::Forward::NoFiles => already_running_notice(),
        }
        return;
    }
    // Eski sürümün Roaming'e yazdıkları bir kez taşınır (kilitten sonra: iki kopya aynı anda taşımaz).
    let early = paths.map(|(roaming, local)| data_dirs::DataDirs::migrate(roaming, &local));
    // Hata ve çökme günlüğü pencereden önce açılır: WebView2 ya da pencere açılamazsa Tauri
    // panikler; o çökme de günlüğe yazılır ve kullanıcıya gösterilir.
    if let Some((dirs, migration)) = &early {
        diagnostics::init(&dirs.big.join("logs"));
        log_migration(migration);
    }
    let early = early.map(|(dirs, _)| dirs);
    // Geri yükleme, sonra "Birlikte aç" alıcısı; ikisi de yalnızca kilit alındıysa (bkz. `early_start`).
    let EarlyStart {
        inbox,
        notifier: launch_notifier,
        force_visual_safe,
        ..
    } = early_start(
        early.as_ref(),
        data_dirs::restore_allowed(lock.as_ref()),
        launch_files,
        mailbox,
        LAUNCH_POLL,
    );
    let _instance = match lock {
        Some(Ok(lock)) => Some(lock),
        Some(Err(data_dirs::LockError::Io(e))) => {
            diagnostics::error(&format!("Tek örnek kilidi alınamadı: {e}"));
            None
        }
        _ => None,
    };
    // Önceki oturum yarıda kaldıysa (çökme, elektrik kesintisi) kütüphane bu açılışta tam denetlenir.
    let session_dir = early.as_ref().map(|dirs| dirs.big.clone());
    let unclean = session_dir.as_deref().is_some_and(data_dirs::begin_session);
    if unclean {
        diagnostics::info("Önceki oturum düzgün kapanmamış; kütüphane dosyası denetleniyor");
    }

    let built = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::PlayerState::default())
        .setup(move |app| {
            let (roaming, big) = match early {
                Some(dirs) => (Ok(dirs.roaming), Ok(dirs.big)),
                // İşletim sistemi klasörü bildirmediyse Tauri'ninki (aynı kural).
                None => {
                    let roaming = app.path().app_data_dir().map_err(|e| e.to_string());
                    let big = match (&roaming, app.path().app_local_data_dir()) {
                        (Ok(roaming), Ok(local)) => {
                            let (big, migration) = data_dirs::big_data_dir(roaming, &local);
                            diagnostics::init(&big.join("logs"));
                            log_migration(&migration);
                            Ok(big)
                        }
                        (Ok(roaming), Err(_)) => Ok(roaming.clone()),
                        (Err(e), _) => Err(e.clone()),
                    };
                    (roaming, big)
                }
            };
            app.manage(commands::BigDataDir(big.clone()));
            app.manage(std::sync::Arc::new(headphone_package::PackageCache::new(
                big.clone(),
            )));
            app.manage(commands::RoamingDataDir(roaming.clone()));
            // Ritim modeli (Beat This) kurulum dosyasıyla gelir; geliştirme derlemesinde yoktur.
            match app.path().resolve(
                analysis::rhythm_net::MODEL_FILE,
                tauri::path::BaseDirectory::Resource,
            ) {
                Ok(path) if path.is_file() => {
                    diagnostics::info(&format!("Ritim modeli: {}", path.display()));
                    analysis::rhythm_net::set_bundled_path(path);
                    // Model ilk şarkıyı beklemeden ayrı iş parçacığında açılır (oynatıcı açılışı
                    // beklemesin).
                    let _ = std::thread::Builder::new()
                        .name("lyraska-ritim-modeli".to_owned())
                        .spawn(|| {
                            let _ = analysis::rhythm_net::shared();
                        });
                }
                _ => {
                    diagnostics::info("Ritim modeli kurulumda yok; ritim kendi analiziyle bulunur")
                }
            }
            // Ton paketi (yerel, ticari olmayan lisanslı madmom ağı) kullanıcının veri klasöründe; kuruluysa ilk
            // istendiğinde açılır.
            if let Ok(dir) = &big {
                analysis::key_net::set_package_dir(dir.join(analysis::key_package::PACKAGE_DIR));
                // Davul paketi (yerel, ticari olmayan lisanslı ADTOF ağı) de öyle.
                analysis::drum_net::set_package_dir(dir.join(analysis::drum_package::PACKAGE_DIR));
            }
            // Kütüphane açılır açılmaz arka planda güncellenir.
            // Etiketi okunurken programı kapatan dosya her açılışta yeniden kapatmasın.
            let service = big.clone().and_then(|dir| {
                library::LibraryService::open_checked(&dir.join("library.sqlite3"), unclean)
                    .map(|service| {
                        service.with_crash_guard(analysis::background::CrashGuard::named(
                            dir.clone(),
                            "tarama",
                        ))
                    })
                    .map_err(|e| e.to_string())
            });
            match &service {
                Ok(service) => {
                    // Tarama kütüphaneyi değiştirince (ör. izlenen klasöre yeni şarkı indi)
                    // arayüz listeyi kendiliğinden tazeler.
                    let handle = app.handle().clone();
                    service.set_on_change(move || {
                        let _ = tauri::Emitter::emit(&handle, LIBRARY_CHANGED_EVENT, ());
                    });
                    if let Ok(dir) = &big {
                        service.set_backup_dir(dir.clone());
                    }
                    service.request_scan();
                    service.start_watching();
                }
                Err(error) => diagnostics::error(&format!("Kütüphane açılamadı: {error}")),
            }
            // Dinleme günlüğü: oynatıcı biten dinlemeyi kanala bırakır, ayrı iş parçacığı yazar
            // (oynatıcının kilidi altında veritabanı işi yapılmaz).
            let listening = service
                .as_ref()
                .ok()
                .and_then(|service| library::listening::ListeningWriter::start(service.clone()));
            if let Some(sender) = listening.as_ref().and_then(|writer| writer.sender()) {
                app.state::<commands::PlayerState>()
                    .set_listening_sink(sender);
            }
            app.manage(commands::ListeningState(listening));
            app.manage(commands::LibraryState::new(service));

            // "Birlikte aç". KARAR (11 Kasım 2026): dosyayla açılış, kaldığı yerden sürdürmenin önüne
            // geçer. Açılışta gelen dosyalar ve kurulum sürerken kutudan alınanlar gelen kutusunda
            // bekler; arayüz açılırken `launch_files_take` ile alır. Karar yeri `src/hooks/usePlayback.ts`
            // (açılış kararı): kutu doluysa o şarkılar çalınır, sürdürülen sıra açılmaz. Bundan sonra
            // kutudan gelen dosyada pencere öne gelir ve arayüze olay gider (`useLaunchFiles`).
            app.manage(inbox);
            let handle = app.handle().clone();
            launch_notifier.set(move || {
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
                let _ = tauri::Emitter::emit(&handle, launch::LAUNCH_FILES_EVENT, ());
            });

            // Şarkı haritası önbelleği kütüphaneyle aynı veritabanında; kütüphane arka
            // planda, düşük öncelikle analiz edilir (önce çalan, sonra sıradaki şarkı).
            let cache = big
                .clone()
                .and_then(|dir| {
                    analysis::cache::AnalysisCache::open(&dir.join("library.sqlite3"))
                        .map_err(|e| e.to_string())
                })
                .map_err(|e| diagnostics::error(&format!("Analiz önbelleği açılamadı: {e}")))
                .ok()
                .map(std::sync::Arc::new);
            let background = cache.clone().and_then(|cache| {
                // Çökme döngüsü koruması: analizi programı kapatan dosya atlanır.
                let guard = match &big {
                    Ok(dir) => analysis::background::CrashGuard::new(dir.clone()),
                    Err(_) => analysis::background::CrashGuard::disabled(),
                };
                commands::start_analysis_cache(&app.state::<commands::PlayerState>(), cache, guard)
            });
            app.manage(commands::BackgroundState(background));

            // Zamansız sözler arka planda sese oturtulur (söz paketi varsa); bitince arayüz
            // sözleri yeniden okur.
            let lyrics = match (cache, &big) {
                (Some(cache), Ok(dir)) => {
                    let handle = app.handle().clone();
                    commands::start_lyrics_worker(
                        &app.state::<commands::PlayerState>(),
                        cache,
                        dir,
                        move |path| {
                            let _ = tauri::Emitter::emit(
                                &handle,
                                LYRICS_ALIGNED_EVENT,
                                path.to_string_lossy(),
                            );
                        },
                    )
                }
                _ => None,
            };
            app.manage(commands::LyricsState(lyrics));

            // Boşluksuz geçilemeyen şarkı sonu (kanal ya da bit-perfect hız farkı): küçültülmüş
            // pencerede WebView zamanlayıcıları yavaşlar, arayüz bitişi geç görür. Çekirdek
            // sıradakini kendisi açar; arayüze olayla haber verir.
            let advance_handle = app.handle().clone();
            let _ = std::thread::Builder::new()
                .name("lyraska-sira".to_owned())
                .spawn(move || loop {
                    std::thread::sleep(AUTO_ADVANCE_POLL);
                    let advanced = advance_handle
                        .state::<commands::PlayerState>()
                        .advance_ended(AUTO_ADVANCE_GRACE);
                    match advanced {
                        audio::player::Advance::Idle => {}
                        audio::player::Advance::Started => {
                            let _ =
                                tauri::Emitter::emit(&advance_handle, PLAYBACK_ADVANCED_EVENT, ());
                        }
                        audio::player::Advance::Failed(path) => {
                            let _ = tauri::Emitter::emit(
                                &advance_handle,
                                PLAYBACK_ADVANCE_FAILED_EVENT,
                                path.to_string_lossy().into_owned(),
                            );
                        }
                    }
                });

            // Ayarlar (ekolayzer) kaldığı gibi geri yüklenir.
            let store = match &roaming {
                Ok(dir) => settings::SettingsStore::open(&dir.join("settings.json")),
                Err(_) => settings::SettingsStore::in_memory(),
            };
            commands::restore_settings(&app.state::<commands::PlayerState>(), &store);
            if force_visual_safe {
                commands::force_visual_safe(&app.state::<commands::PlayerState>());
            }
            app.manage(store);

            // Kaldığı yerden sürdürme: çalma sırası ve konum (`oturum.json`).
            app.manage(std::sync::Arc::new(match &roaming {
                Ok(dir) => session_state::SessionStore::open(&dir.join("oturum.json")),
                Err(_) => session_state::SessionStore::in_memory(),
            }));

            // Klavyedeki medya tuşları ve Windows medya kontrolleri (yalnızca Windows). Kapanışta durur.
            #[cfg(windows)]
            let media_worker = match &app.state::<commands::BigDataDir>().0 {
                Ok(dir) => media_keys::start(app.handle(), dir.join("medya")),
                Err(_) => None,
            };
            #[cfg(not(windows))]
            let media_worker = None;
            app.manage(media_keys::MediaKeys::new(media_worker));

            // İçe aktarılan şarkı haritaları: uygulama veri klasöründe, ses içermez.
            commands::set_map_store(
                &app.state::<commands::PlayerState>(),
                match &roaming {
                    Ok(dir) => analysis::map_file::MapStore::new(dir.join("haritalar")),
                    Err(_) => analysis::map_file::MapStore::unavailable(),
                },
            );

            // İnsan işaretleri (beat/drop): uygulama veri klasöründe, ses içermez.
            app.manage(match roaming {
                Ok(dir) => analysis::annotation::AnnotationStore::new(dir.join("isaretler")),
                Err(_) => analysis::annotation::AnnotationStore::unavailable(),
            });
            diagnostics::mark_started();
            Ok(())
        })
        // Sürükle-bırak sorunlarını ayırt etmek için: Windows dosyaları pencereye
        // ulaştırıyor mu? (Arayüzün bırakılanları işlediği ayrıca yazılır.)
        .on_window_event(|window, event| {
            // Pencereye dönülünce izlenemeyen kaynaklar taranır (seyrek; bkz. on_window_focus).
            // `try_state`: kurulum bitmeden gelen odak olayında kütüphane henüz yönetilmiyor olabilir.
            if let tauri::WindowEvent::Focused(true) = event {
                if let Some(library) = window.try_state::<commands::LibraryState>() {
                    library.on_window_focus();
                }
            }
            if let tauri::WindowEvent::DragDrop(drag) = event {
                match drag {
                    tauri::DragDropEvent::Enter { paths, .. } => {
                        diagnostics::info(&format!("Pencereye {} öğe sürükleniyor", paths.len()));
                    }
                    tauri::DragDropEvent::Drop { paths, .. } => {
                        diagnostics::info(&format!("Pencereye {} öğe bırakıldı", paths.len()));
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::launch_files_take,
            commands::open_track,
            commands::track_cover,
            commands::track_lyrics,
            commands::track_lyrics_text,
            commands::track_lyrics_save,
            commands::track_lyrics_clear,
            commands::lyrics_package_installed,
            commands::lyrics_package_install,
            commands::key_package_installed,
            commands::key_package_install,
            commands::key_package_uninstall,
            commands::drum_package_installed,
            commands::drum_package_install,
            commands::drum_package_uninstall,
            commands::track_lyrics_search_online,
            commands::session_load,
            commands::session_save,
            commands::session_save_position,
            commands::session_restore_track,
            commands::toggle_playback,
            commands::stop_playback,
            commands::seek_playback,
            commands::playback_status,
            commands::visual_frame,
            commands::visual_waveform,
            commands::visual_spectrum,
            commands::library_status,
            commands::library_add_folder,
            commands::library_add_dropped,
            commands::library_remove_folder,
            commands::library_rescan,
            commands::library_remove_missing,
            commands::library_search,
            commands::library_albums,
            commands::library_album_tracks,
            commands::library_artists,
            commands::library_artist_tracks,
            commands::album_cover_get,
            commands::album_cover_set,
            commands::album_cover_clear,
            commands::song_cover_get,
            commands::song_cover_set,
            commands::song_cover_clear,
            commands::playlists_list,
            commands::playlist_create,
            commands::playlist_rename,
            commands::playlist_delete,
            commands::playlist_tracks,
            commands::playlist_add,
            commands::playlist_remove,
            commands::playlist_move,
            commands::playlist_cover_get,
            commands::playlist_cover_set,
            commands::playlist_cover_clear,
            commands::reveal_track,
            commands::playlist_export,
            commands::playlist_import,
            commands::backup_create,
            commands::backup_inspect,
            commands::backup_restore,
            commands::backup_restore_report,
            commands::backup_restore_report_clear,
            commands::backup_open_auto_folder,
            commands::background_image_get,
            commands::background_image_set,
            commands::background_image_clear,
            commands::equalizer_get,
            commands::equalizer_set,
            commands::set_next_track,
            commands::listening_count,
            commands::clear_listening,
            commands::set_track_feedback,
            commands::track_feedback,
            commands::dj_suggest,
            commands::dj_replace,
            commands::log_frontend_error,
            commands::open_log,
            commands::annotation_get,
            commands::annotation_save,
            commands::annotation_evaluate,
            commands::annotation_open_folder,
            commands::song_map,
            commands::song_key,
            commands::headphone_get,
            commands::headphone_import,
            commands::headphone_set_enabled,
            commands::headphone_clear,
            commands::headphone_package_info,
            commands::headphone_package_install,
            commands::headphone_package_uninstall,
            commands::headphone_package_search,
            commands::headphone_package_apply,
            commands::parametric_get,
            commands::parametric_set,
            commands::parametric_compare,
            commands::parametric_import,
            commands::parametric_export,
            commands::song_map_export,
            commands::song_map_import,
            commands::song_map_imported,
            commands::song_map_remove,
            commands::crossfeed_get,
            commands::crossfeed_set,
            commands::visual_safe_get,
            commands::visual_safe_set,
            commands::playback_options_get,
            commands::playback_options_set,
            commands::playback_album_order,
            commands::audio_delay_get,
            commands::audio_delay_set,
            commands::calibration_track,
            commands::milkdrop_list,
            commands::milkdrop_set_folder,
            commands::milkdrop_load,
            commands::abx_start,
            commands::abx_select,
            commands::abx_pause,
            commands::abx_answer,
            commands::abx_status,
            commands::abx_stop,
            commands::crossfade_abx_check,
            commands::crossfade_abx_start,
            commands::crossfade_abx_select,
            commands::crossfade_abx_pause,
            commands::crossfade_abx_answer,
            commands::crossfade_abx_status,
            commands::crossfade_abx_stop,
            commands::crossfade_abx_overview,
        ])
        .build(context);
    let app = match built {
        Ok(app) => app,
        Err(e) => {
            // Olay döngüsü ya da bir eklenti kurulamadı (pencere ve WebView2 burada değil, `run`
            // içinde açılır; onların hatası panik olarak günlüğe ve uyarı kutusuna gider).
            let message = format!("Lyraska başlatılamadı: {e}");
            diagnostics::error(&message);
            eprintln!("{message}");
            // Konsolsuz programda kullanıcının tek izi bu kutu (neden ve günlüğün yeri).
            diagnostics::startup_failure_dialog(&message);
            std::process::exit(1);
        }
    };
    app.run(move |app, event| {
        if let tauri::RunEvent::Exit = event {
            commands::prepare_exit(app);
            if let Some(dir) = &session_dir {
                data_dirs::end_session(dir);
            }
        }
    });
}

/// Açılışın kilitten sonraki, kütüphane ve Tauri'den önceki adımlarının sonucu.
struct EarlyStart {
    /// "Birlikte aç" gelen kutusu: bu açılışın dosyaları önce, kutudan gelenler sonra.
    inbox: std::sync::Arc<launch::LaunchInbox>,
    /// Kutudan dosya gelince pencereyi öne getiren iş (Tauri kurulunca verilir).
    notifier: launch::LaunchNotifier,
    /// Kilit yokken yarım kalmış geri yükleme: güvenli mod bu açılış için yalnızca bellekte açılır.
    force_visual_safe: bool,
    /// Dosya kutusunu yoklayan iş parçacığı; kilit alınmadıysa `None` (testler bekler).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "yalnızca testler bekler; üretimde iş parçacığı ayrık kalır"
        )
    )]
    receiver: Option<std::thread::JoinHandle<()>>,
}

/// Açılış sırası (tek yer; `backup::restore_tests::acilis_*` sınar):
///
/// 1. **Bekleyen geri yükleme / yarım işin kurtarılması** ([`backup::apply_pending`]) yalnızca tek
///    örnek kilidi alındıysa (`lock_held`): veri dosyalarını değiştirmenin tek güvenli anı budur.
///    Kilit alınamadıysa (G/Ç hatası) başka bir kopya açık olabilir: veriye dokunulmaz, yedek
///    bekler; yarım iş varsa söylenir ve güvenli mod bu açılış için açılır
///    ([`backup::recovery_blocked`]).
/// 2. **"Birlikte aç" gelen kutusu**: bu açılışın dosyaları her durumda girer (kilit olsun olmasın,
///    kullanıcı o dosyayı açtı).
/// 3. **Dosya kutusunun alıcısı** yalnızca kilit alındıysa ve geri yüklemeden **sonra**: kutu
///    kilidin sahibine aittir (ikinci kopyalar ancak kilit birinde olunca iletir; kilitsiz kopya
///    dinlerse iki kopya aynı isteği kapışırdı). Geri yükleme sürerken gelen istek kutuda bekler,
///    alınmış sayılmaz: geri yükleme 5 sn'yi aşarsa ikinci kopya isteği geri çeker ve
///    "iletilemedi" der; istek hiçbir yolda sessizce kaybolmaz.
///
/// Sonra `run` kütüphaneyi ve Tauri'yi açar. Kaldığı yerden sürdürmenin kaydı (`oturum.json`,
/// `oturum-konum.json`) yedeğin kapsamında değildir (bu bilgisayarın dosya yollarından oluşan çalma
/// durumu; çalma listeleri ve ayarlar gibi kullanıcının kurduğu veri değil): geri yükleme ona
/// dokunmaz, yeniden açılış eski kopyanın kapanırken yazdığı yerden sürer. "Birlikte aç" dosyası
/// varsa yine o kazanır (`usePlayback`); geri yüklemenin kendi yeniden başlatması ilk açılışın
/// dosyalarını taşımaz (`launch::without_launch_files`).
fn early_start(
    dirs: Option<&data_dirs::DataDirs>,
    lock_held: bool,
    launch_files: Vec<std::path::PathBuf>,
    mailbox: Option<launch::Mailbox>,
    poll: std::time::Duration,
) -> EarlyStart {
    early_start_with(dirs, lock_held, launch_files, mailbox, poll, |dirs| {
        backup::apply_pending(dirs);
    })
}

/// [`early_start`]'ın gövdesi; geri yükleme adımı (`restore`) verilir: testler onun sırasını (alıcı
/// ondan **sonra** başlar) geri yükleme sürerken kutuya bakarak sınar.
fn early_start_with(
    dirs: Option<&data_dirs::DataDirs>,
    lock_held: bool,
    launch_files: Vec<std::path::PathBuf>,
    mailbox: Option<launch::Mailbox>,
    poll: std::time::Duration,
    restore: impl FnOnce(&data_dirs::DataDirs),
) -> EarlyStart {
    let mut force_visual_safe = false;
    if let Some(dirs) = dirs {
        if lock_held {
            restore(dirs);
        } else {
            force_visual_safe = backup::recovery_blocked(&dirs.big).is_some();
            if backup::restore_waiting(&[dirs.big.as_path()]) {
                diagnostics::error(
                    "Tek örnek kilidi alınamadığı için bekleyen geri yükleme bu açılışta uygulanmadı; \
                     kilit alınabilen ilk açılışta uygulanır.",
                );
            }
        }
    }
    let inbox = std::sync::Arc::new(launch::LaunchInbox::default());
    inbox.push(launch_files);
    let notifier = launch::LaunchNotifier::default();
    let receiver = match mailbox {
        Some(mailbox) if lock_held => {
            // Çökmüş eski kopyadan kalan istekler yeni açılışta çalmasın.
            mailbox.clear_stale();
            launch::spawn_receiver(mailbox, &inbox, notifier.clone(), poll)
                .map_err(|e| diagnostics::error(&format!("Dosya kutusu dinlenemiyor: {e}")))
                .ok()
        }
        _ => None,
    };
    EarlyStart {
        inbox,
        notifier,
        force_visual_safe,
        receiver,
    }
}

/// Eski kütüphanenin taşınmasının sonucu: Roaming'de kalındıysa hata kaydında görünsün.
fn log_migration(migration: &data_dirs::Migration) {
    match migration {
        data_dirs::Migration::NotNeeded => {}
        data_dirs::Migration::Moved => {
            diagnostics::info("Kütüphane ve günlükler makineye özgü klasöre (Local) taşındı");
        }
        data_dirs::Migration::KeptInRoaming(reason) => diagnostics::error(&format!(
            "Kütüphane Local klasörüne taşınamadı, Roaming'de kalıyor: {reason}"
        )),
    }
}

/// Program zaten açıkken dosyayla başlatıldı ama dosya çalışan kopyaya iletilemedi (kutuya
/// yazılamadı ya da alınmadı): kullanıcıya kısa bir not (Windows).
fn forward_failed_notice() {
    diagnostics::notice_dialog(
        "Lyraska zaten açık; dosya iletilemedi. Açık Lyraska penceresine geçip dosyayı oradan açın.",
        false,
    );
}

/// Program zaten açıkken dosyasız ikinci kez başlatılınca: kullanıcıya kısa bir not (Windows).
fn already_running_notice() {
    diagnostics::notice_dialog(
        "Lyraska zaten açık. Görev çubuğundaki Lyraska penceresine geçin.",
        false,
    );
}
