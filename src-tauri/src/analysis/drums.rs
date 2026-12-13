//! Analizin "davul" parçası: "Davul paketi" kuruluyken şarkının bas davul (kick), trampet (snare) ve hi-hat vuruş anları
//! ve güçleri (proje sahibinin kararı, 13 Kasım 2026: "ADTOF, sonra Demucs"; davul karnesi
//! `docs/arastirma/davul-olcum/SONUC.md`). Yol: şarkı çözülür, 44,1 kHz mono'ya çevrilir ([`drum_features`]), ağ
//! çalışır ([`drum_net`]), etkinlikten ADTOF'un tepe seçicisiyle vuruşlar ([`drum_peaks`]).
//!
//! - **Ayrı parça, ayrı tablo** (`drum_hits`, göç 21): kendi sürümü [`super::cache::VERSIONS`]`.drums`. Paket kurulunca
//!   kütüphanede yalnızca bu parça hesaplanır (şarkı bir kez daha çözülür); spektrum, ritim, ton ve öbür parçalar
//!   değişmez ([`super::cache::AnalysisCache::store`] bu tabloya dokunmaz). Paket yoksa parça hiç beklenmez; kaldırılınca
//!   saklanan vuruşlar silinir ([`clear`]).
//! - **Saklanan yalnızca vuruş anı + güç:** kare numarası (100 kare/sn) ve o karenin etkinliği. Ayrılmış ses, spektrogram
//!   ya da etkinlik eğrisi saklanmaz. Tom ve zil (ADTOF'un öbür iki sınıfı) davul karnesinde ölçülmedi: saklanmaz.
//! - **Cevap veremeyen şarkı** (4 saatten uzun, ağ hatası) boş sonuçla ve [`Status::Skipped`] ile saklanır: her
//!   taramada yeniden denenmez; dosya değişince ya da sürüm artınca yeniden denenir. Açılamayan ya da çözmesi yarıda
//!   kalan dosya saklanmaz ([`DrumResult::Unreadable`]): geçici hata kalıcı atlatmasın.
//! - Görsel Yönetmen'e bağlı (2. parça, `docs/arastirma/davul-olcum/PAKET-SONUC.md` §6): oynatıcı çalan ve sıradaki
//!   şarkının saklanan vuruşlarını açılışta okur ([`load`]; `audio::player::track_analysis`), koreografi nabzın türünü
//!   onlardan seçer ([`crate::director`]). Oynatıcı bu parçayı hiç beklemez ve başlatmaz.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

use rusqlite::{params, OptionalExtension};

use super::cache::{AnalysisCache, CacheError, FileStamp, VERSIONS};
use super::drum_features::{self, DrumFeatures};
use super::drum_net::{self, Activation, DrumNet, DrumNetError, StreamRunner, WindowStream};
use super::drum_peaks::{peaks, THRESHOLDS};
use super::spectrogram::ChunkSource;
use crate::audio::resample::Converter;
use crate::audio::Sample;

/// Saklanan sınıflar ve ADTOF'un çıkışındaki yerleri (`LABELS_5`: 0 bas davul, 1 trampet, 3 hi-hat).
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const HIHAT: usize = 3;

/// Bir vuruş: ağın karesi (100 kare/sn) ve o karenin etkinliği (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumHit {
    pub frame: u32,
    pub strength: f32,
}

impl DrumHit {
    /// Vuruşun şarkıdaki zamanı (sn).
    pub fn time(self) -> f64 {
        f64::from(self.frame) / drum_features::FPS as f64
    }
}

/// Şarkının davul vuruşları (her biri zamana göre sıralı).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrumHits {
    pub kick: Vec<DrumHit>,
    pub snare: Vec<DrumHit>,
    pub hihat: Vec<DrumHit>,
}

/// Parçanın sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Ağ çalıştı.
    Done,
    /// Ağ bu şarkıya cevap veremedi (çok uzun, çözülemedi, hata); vuruş yok.
    Skipped,
}

/// Ağın etkinliğinden vuruşlar.
pub fn hits_from(activations: &[drum_net::Activation]) -> DrumHits {
    let class = |c: usize| -> Vec<DrumHit> {
        let curve: Vec<f32> = activations.iter().map(|a| a[c]).collect();
        peaks(&curve, THRESHOLDS[c])
            .into_iter()
            .map(|i| DrumHit {
                frame: i as u32,
                strength: curve[i],
            })
            .collect()
    };
    DrumHits {
        kick: class(KICK),
        snare: class(SNARE),
        hihat: class(HIHAT),
    }
}

/// Bir şarkının davul analizinin sonucu.
#[derive(Debug, Clone, PartialEq)]
pub enum DrumResult {
    /// Saklanacak sonuç: ağ çalıştı ([`Status::Done`]) ya da bu şarkıya hiç cevap veremez ([`Status::Skipped`]: 4
    /// saatten uzun, ağın hatası); ikisi de aynı dosya ve sürümle yeniden denenmez.
    Done(Status, DrumHits),
    /// Dosya açılamadı ya da çözme yarıda kesildi (ağ paylaşımı koptu, disk okunamadı): **saklanmaz**. Geçici bir hata
    /// şarkıyı dosya değişene kadar kalıcı atlatmasın; arka plan analizi onu yalnızca o oturumda atlar.
    Unreadable,
    /// İş bırakıldı (`pace` `false`: program kapanıyor ya da paket kaldırıldı); saklanmaz.
    Stopped,
}

/// Akan analizin sonucu (ağın iş parçacığı dışında).
enum Outcome {
    Done(Vec<Activation>),
    /// Şarkı ağ için çok uzun (> [`drum_net::MAX_SECS`]): kalıcı.
    TooLong,
    /// Çözme ya da dönüştürme yarıda kaldı: geçici sayılır.
    Unreadable,
    Stopped,
    Failed(DrumNetError),
}

/// Ağın iş parçacığına giden iş: kareler ya da (`None`) şarkının sonu.
type Job = Option<Vec<drum_features::DrumFrame>>;
/// Onun cevabı: kareler işlendi (`None`) ya da bütün etkinlikler.
type Reply = Result<Option<Vec<Activation>>, DrumNetError>;

/// Ağın iş parçacığı: kareleri akan pencerelere ([`WindowStream`]) verir, her işten sonra cevap döner (çözme ağı
/// beklerken durur: işlemci kullanımı tek iş parçacığı kadar). Ağ ayrı iş parçacığında çalışır: tract'ın AVX
/// çekirdekleri `vzeroupper` yapmadan döner, aynı iş parçacığındaki özellik çıkarımı yavaşlardı (`drum_net`).
fn net_worker(net: &DrumNet, jobs: Receiver<Job>, replies: SyncSender<Reply>) {
    let runner = StreamRunner { net };
    let mut stream = WindowStream::new(drum_net::WINDOW, drum_net::WARMUP);
    while let Ok(job) = jobs.recv() {
        let Some(frames) = job else {
            let all = stream.finish(&mut |f| runner.window(f), &mut |f| runner.short(f));
            let _ = replies.send(all.map(Some));
            return;
        };
        let result = stream.push(&frames, &mut |f| runner.window(f));
        let failed = result.is_err();
        if replies.send(result.map(|()| None)).is_err() || failed {
            return;
        }
    }
}

/// Süresi (etiketten) kare sınırını %2'den çok aşan şarkı: çözülmeden atlanır (4 saatlik çözme ve ağ boşa gitmesin).
/// Süre bilinmiyor ya da biraz eksik yazılmışsa sınır akarken kare sayısıyla denetlenir.
fn too_long(duration_secs: Option<f64>, max_frames: usize) -> bool {
    duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .is_some_and(|d| d * drum_features::FPS as f64 > (max_frames + max_frames / 50) as f64)
}

/// Şarkıyı çözer, tek kanala indirir, 44,1 kHz'e çevirir, özellik çıkarımına verir; çıkan kareler parça parça ağa
/// gider (bellekte bütün şarkının kareleri tutulmaz). `pace` her çözülen parçadan önce çağrılır; `false` dönerse iş
/// bırakılır.
fn stream(
    source: &mut dyn ChunkSource,
    jobs: &SyncSender<Job>,
    replies: &Receiver<Reply>,
    pace: &mut dyn FnMut() -> bool,
) -> Outcome {
    let info = source.info().clone();
    if too_long(info.duration_secs, drum_net::MAX_FRAMES) {
        return Outcome::TooLong;
    }
    let channels = info.channels.max(1);
    let Ok(mut converter) = Converter::new(info.sample_rate, 1, drum_features::SAMPLE_RATE, 1)
    else {
        return Outcome::Unreadable;
    };
    let mut features = DrumFeatures::new(usize::MAX);
    let mut mono: Vec<Sample> = Vec::with_capacity(8192);
    let mut total = 0usize;
    // Kareleri ağa verir; ağın hatası ya da şarkının tavanı aşması iş bitirir.
    let mut send = |frames: Vec<drum_features::DrumFrame>| -> Result<(), Outcome> {
        if frames.is_empty() {
            return Ok(());
        }
        total += frames.len();
        if total > drum_net::MAX_FRAMES {
            return Err(Outcome::TooLong);
        }
        if jobs.send(Some(frames)).is_err() {
            return Err(Outcome::Failed(DrumNetError::Run("davul ağı durdu".into())));
        }
        match replies.recv() {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(Outcome::Failed(e)),
            Err(_) => Err(Outcome::Failed(DrumNetError::Run("davul ağı çöktü".into()))),
        }
    };
    loop {
        if !pace() {
            return Outcome::Stopped;
        }
        let chunk = match source.next_chunk() {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(_) => return Outcome::Unreadable,
        };
        mono.clear();
        mono.extend(
            chunk
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<Sample>() / channels as Sample),
        );
        let Ok(converted) = converter.process(&mono) else {
            return Outcome::Unreadable;
        };
        for &v in converted {
            features.add(v);
        }
        if let Err(outcome) = send(features.take_frames()) {
            return outcome;
        }
    }
    let Ok(rest) = converter.finish() else {
        return Outcome::Unreadable;
    };
    for &v in rest {
        features.add(v);
    }
    let Some(last) = features.finish() else {
        return Outcome::TooLong;
    };
    if let Err(outcome) = send(last) {
        return outcome;
    }
    if jobs.send(None).is_err() {
        return Outcome::Failed(DrumNetError::Run("davul ağı durdu".into()));
    }
    match replies.recv() {
        Ok(Ok(Some(all))) => Outcome::Done(all),
        Ok(Ok(None)) => Outcome::Failed(DrumNetError::Run("davul ağı eksik cevap verdi".into())),
        Ok(Err(e)) => Outcome::Failed(e),
        Err(_) => Outcome::Failed(DrumNetError::Run("davul ağı çöktü".into())),
    }
}

/// Bir şarkının davul parçası (bkz. [`DrumResult`]).
pub fn analyze(
    source: &mut dyn ChunkSource,
    net: &DrumNet,
    pace: &mut (dyn FnMut() -> bool + Send),
) -> DrumResult {
    // Ağ açanın önceliğinde (arka plan işinde normalin altı; `priority`).
    let level = crate::priority::current();
    let outcome = std::thread::scope(|scope| {
        let (jobs, job_inbox) = sync_channel::<Job>(1);
        let (reply_out, replies) = sync_channel::<Reply>(1);
        // İş parçacığı açılamazsa (işletim sistemi kaynağı) hata, panik olmaz.
        let worker = std::thread::Builder::new()
            .name("lyraska-davul-agi".to_owned())
            .spawn_scoped(scope, move || {
                level.apply();
                net_worker(net, job_inbox, reply_out);
            });
        let worker = match worker {
            Ok(worker) => worker,
            Err(e) => {
                return Outcome::Failed(DrumNetError::Run(format!("iş parçacığı açılamadı: {e}")))
            }
        };
        let outcome = stream(source, &jobs, &replies, pace);
        // Gönderici bırakılınca ağın iş parçacığı biter; çöktüyse (panik) hata sayılır.
        drop(jobs);
        match worker.join() {
            Ok(()) => outcome,
            Err(_) => Outcome::Failed(DrumNetError::Run("davul ağı çöktü".into())),
        }
    });
    match outcome {
        Outcome::Done(activations) => DrumResult::Done(Status::Done, hits_from(&activations)),
        Outcome::TooLong => DrumResult::Done(Status::Skipped, DrumHits::default()),
        Outcome::Unreadable => DrumResult::Unreadable,
        Outcome::Stopped => DrumResult::Stopped,
        // Ağın hatası (iş parçacığı açılamadı, tract hatası) bilerek kalıcı saklanır (ton paketinin `NetSkipped`
        // kuralı): sonsuz yeniden analiz olmasın; sürüm artınca ya da dosya değişince yeniden denenir.
        Outcome::Failed(e) => {
            crate::diagnostics::error(&format!("Davul paketi bu şarkıda çalışmadı: {e}"));
            DrumResult::Done(Status::Skipped, DrumHits::default())
        }
    }
}

/// Dosyayı açıp analiz eder (arka plan analizi). Dosya açılamazsa [`DrumResult::Unreadable`].
pub fn analyze_file(
    path: &Path,
    net: &DrumNet,
    pace: &mut (dyn FnMut() -> bool + Send),
) -> DrumResult {
    match crate::audio::decode::Decoder::open(path) {
        Ok(mut decoder) => analyze(&mut decoder, net, pace),
        Err(_) => DrumResult::Unreadable,
    }
}

/// Saklama biçimi: her sınıf için (kick, snare, hi-hat sırasıyla) vuruş sayısı (u32), sonra her vuruşun karesi (u32)
/// ve gücü (f32); hepsi küçük endian, deflate'li.
fn encode(hits: &DrumHits) -> Vec<u8> {
    let mut raw = Vec::new();
    for class in [&hits.kick, &hits.snare, &hits.hihat] {
        raw.extend_from_slice(&(class.len() as u32).to_le_bytes());
        for hit in class {
            raw.extend_from_slice(&hit.frame.to_le_bytes());
            raw.extend_from_slice(&hit.strength.to_le_bytes());
        }
    }
    miniz_oxide::deflate::compress_to_vec(&raw, 6)
}

/// [`encode`]'un tersi; bozuksa `None`.
fn decode(data: &[u8]) -> Option<DrumHits> {
    let raw = miniz_oxide::inflate::decompress_to_vec(data).ok()?;
    let mut at = 0usize;
    let mut word = || -> Option<[u8; 4]> {
        let bytes = raw.get(at..at + 4)?;
        at += 4;
        bytes.try_into().ok()
    };
    let mut classes: [Vec<DrumHit>; 3] = Default::default();
    for class in &mut classes {
        let count = u32::from_le_bytes(word()?) as usize;
        if count > drum_net::MAX_FRAMES {
            return None;
        }
        for _ in 0..count {
            let frame = u32::from_le_bytes(word()?);
            let strength = f32::from_le_bytes(word()?);
            class.push(DrumHit { frame, strength });
        }
    }
    if at != raw.len() {
        return None;
    }
    let [kick, snare, hihat] = classes;
    Some(DrumHits { kick, snare, hihat })
}

/// 20 dk sınırlı sürüm: tamamlanmış sonucu bugünküyle aynı (akan pencereler, `drum_net::WindowStream`), atlanmışı
/// (çok uzun şarkı ya da ağ hatası) yeniden denenir.
const VERSION_20_MIN: i64 = 1;
/// 20 dk sınırının kalktığı sürüm. Eski sürümün sonucu yalnızca bugünkü sürüm bu iken geçerli: model, giriş ya da tepe
/// seçici değişip sürüm artınca eski sonuç da yenilenir.
const VERSION_STREAMING: i64 = 2;

/// Kayıt (`drum_hits d`) güncel mi: bugünkü sürüm (`v` parametresi, değeri `current`) ya da, bugünkü sürüm
/// [`VERSION_STREAMING`] iken, 20 dk sınırlı sürümün tamamlanmış sonucu.
fn current_sql(v: &str, current: i64) -> String {
    if current == VERSION_STREAMING {
        format!("(d.version = {v} OR (d.version = {VERSION_20_MIN} AND d.status = 0))")
    } else {
        format!("(d.version = {v})")
    }
}

/// Şarkının saklanan davul parçası (dosya değişmemiş ve sürüm güncelse). Bozuk kayıt `None` (yeniden hesaplanır).
pub fn load(
    cache: &AnalysisCache,
    path: &Path,
    stamp: FileStamp,
) -> Result<Option<(Status, DrumHits)>, CacheError> {
    let conn = cache.lock()?;
    let row: Option<(i64, Vec<u8>)> = conn
        .query_row(
            &format!(
                "SELECT status, hits FROM drum_hits d
                 WHERE path = ?1 AND file_size = ?2 AND modified = ?3 AND {}",
                current_sql("?4", VERSIONS.drums)
            ),
            params![
                path.to_string_lossy(),
                stamp.size as i64,
                stamp.modified,
                VERSIONS.drums
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(status, data)| {
        let status = match status {
            0 => Status::Done,
            1 => Status::Skipped,
            _ => return None,
        };
        Some((status, decode(&data)?))
    }))
}

/// Saklanan davul kayıtlarının değişim sayacı: her [`store`] ve [`clear`] sonrası artar. Oynatıcı çalan ve sıradaki
/// şarkının vuruşlarını açılışta bir kez okur; sayaç değişince yeniden okur (şarkı çalarken biten davul analizi gelsin,
/// paket kaldırılınca gitsin). Süreç geneli tek sayaç: başka bir şarkının kaydı yalnızca gereksiz bir okuma yaptırır.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Davul kayıtlarının şu anki değişim sayısı ([`GENERATION`]).
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Davul parçasını saklar (aynı yolun eski kaydının yerini alır).
pub fn store(
    cache: &AnalysisCache,
    path: &Path,
    stamp: FileStamp,
    status: Status,
    hits: &DrumHits,
) -> Result<(), CacheError> {
    let status = match status {
        Status::Done => 0i64,
        Status::Skipped => 1,
    };
    cache.lock()?.execute(
        "INSERT OR REPLACE INTO drum_hits (path, file_size, modified, version, status, hits)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            path.to_string_lossy(),
            stamp.size as i64,
            stamp.modified,
            VERSIONS.drums,
            status,
            encode(hits)
        ],
    )?;
    GENERATION.fetch_add(1, Ordering::AcqRel);
    Ok(())
}

/// Saklanan bütün davul vuruşlarını siler (paket kaldırılınca: ticari olmayan modelin çıktısı paketsiz kalmasın ve
/// yeniden kurulunca baştan hesaplansın).
pub fn clear(cache: &AnalysisCache) -> Result<(), CacheError> {
    cache.lock()?.execute("DELETE FROM drum_hits", [])?;
    GENERATION.fetch_add(1, Ordering::AcqRel);
    Ok(())
}

/// Davul parçası eksik ya da eski olan kütüphane şarkıları ve kütüphanedeki damgaları (en fazla `limit`). Yalnızca
/// paket kuruluyken çağrılır. Kütüphane tablosu yoksa boş.
pub fn pending_library_tracks(
    cache: &AnalysisCache,
    limit: usize,
) -> Result<Vec<(PathBuf, FileStamp)>, CacheError> {
    let conn = cache.lock()?;
    let has_tracks: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'tracks'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)?;
    if !has_tracks {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT t.path, t.file_size, t.modified FROM tracks t
         LEFT JOIN drum_hits d ON d.path = t.path AND d.file_size = t.file_size
             AND d.modified = t.modified AND {}
         WHERE d.path IS NULL
         ORDER BY t.sort_key
         LIMIT ?2",
        current_sql("?1", VERSIONS.drums)
    ))?;
    let rows = stmt.query_map(params![VERSIONS.drums, limit as i64], |r| {
        Ok((
            PathBuf::from(r.get::<_, String>(0)?),
            FileStamp {
                size: r.get::<_, i64>(1)? as u64,
                modified: r.get(2)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::drum_net::tests::test_model;
    use crate::audio::decode::Decoder;
    use crate::audio::test_util::{temp_path, write_wav};

    fn sample_hits() -> DrumHits {
        DrumHits {
            kick: vec![
                DrumHit {
                    frame: 12,
                    strength: 0.91,
                },
                DrumHit {
                    frame: 62,
                    strength: 0.5,
                },
            ],
            snare: vec![],
            hihat: vec![DrumHit {
                frame: 119_999,
                strength: 0.25,
            }],
        }
    }

    #[test]
    fn saklama_bicimi_geri_okunur_bozugu_reddeder() {
        let hits = sample_hits();
        let data = encode(&hits);
        assert_eq!(decode(&data), Some(hits.clone()));
        assert_eq!(
            decode(&encode(&DrumHits::default())),
            Some(DrumHits::default())
        );
        assert_eq!(decode(b"bozuk"), None);
        // Fazladan bayt ya da eksik vuruş.
        let mut raw = miniz_oxide::inflate::decompress_to_vec(&data).unwrap();
        raw.push(0);
        assert_eq!(
            decode(&miniz_oxide::deflate::compress_to_vec(&raw, 6)),
            None
        );
        raw.truncate(raw.len() - 5);
        assert_eq!(
            decode(&miniz_oxide::deflate::compress_to_vec(&raw, 6)),
            None
        );
        assert!((hits.kick[1].time() - 0.62).abs() < 1e-12);
    }

    #[test]
    fn etkinlikten_siniflara_ayri_esiklerle() {
        // 0,25 (kayan ortalama 0,25 / 12 ≈ 0,021): bas davul ve hi-hat (eşik 0,22) geçer, trampet (0,24) geçmez; tom ve
        // zil saklanmaz.
        let mut act = vec![[0.0f32; drum_net::CLASSES]; 50];
        act[20] = [0.25; drum_net::CLASSES];
        act[40][2] = 0.9;
        act[40][4] = 0.9;
        let hits = hits_from(&act);
        assert_eq!(
            hits.kick,
            [DrumHit {
                frame: 20,
                strength: 0.25
            }]
        );
        assert!(hits.snare.is_empty());
        assert_eq!(hits.hihat.len(), 1);
    }

    #[test]
    fn onbellek_damga_surum_ve_temizlik() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("C:/Müzik/davul.flac");
        let stamp = FileStamp {
            size: 10,
            modified: 20,
        };
        assert_eq!(load(&cache, path, stamp).unwrap(), None);
        store(&cache, path, stamp, Status::Done, &sample_hits()).unwrap();
        assert_eq!(
            load(&cache, path, stamp).unwrap(),
            Some((Status::Done, sample_hits()))
        );
        // Dosya değişti: kayıt geçersiz.
        let newer = FileStamp {
            modified: 21,
            ..stamp
        };
        assert_eq!(load(&cache, path, newer).unwrap(), None);
        // 20 dk sınırlı sürümün (1) tamamlanmış sonucu geçerli (akan pencereler aynı sonucu verir): kütüphane
        // yeniden analiz edilmez.
        cache
            .lock_for_test()
            .execute("UPDATE drum_hits SET version = 1", [])
            .unwrap();
        assert_eq!(
            load(&cache, path, stamp).unwrap(),
            Some((Status::Done, sample_hits()))
        );
        // Aynı sürümün atlanan sonucu (çok uzun şarkı ya da ağ hatası) yeniden denenir.
        cache
            .lock_for_test()
            .execute(
                "UPDATE drum_hits SET status = 1, hits = ?1",
                [encode(&DrumHits::default())],
            )
            .unwrap();
        assert_eq!(load(&cache, path, stamp).unwrap(), None);
        assert_eq!(VERSIONS.drums, VERSION_STREAMING);
        // Sürüm bir daha artınca eski sürümün sonucu da yenilenir.
        assert!(current_sql("?4", 2).contains("d.status = 0"));
        assert_eq!(current_sql("?4", 3), "(d.version = ?4)");
        // Sürüm eskidi: geçersiz.
        cache
            .lock_for_test()
            .execute("UPDATE drum_hits SET version = 0, status = 0", [])
            .unwrap();
        assert_eq!(load(&cache, path, stamp).unwrap(), None);
        store(&cache, path, stamp, Status::Skipped, &DrumHits::default()).unwrap();
        assert_eq!(
            load(&cache, path, stamp).unwrap(),
            Some((Status::Skipped, DrumHits::default()))
        );
        clear(&cache).unwrap();
        assert_eq!(load(&cache, path, stamp).unwrap(), None);
    }

    /// Analizin öbür parçaları davul tablosundan bağımsız: `store` davul kaydına dokunmaz, davul kaydı da analiz
    /// kaydını eskitmez.
    #[test]
    fn analiz_kaydi_ve_davul_kaydi_birbirine_dokunmaz() {
        let cache = AnalysisCache::open_in_memory().unwrap();
        let path = Path::new("/muzik/a.wav");
        let stamp = FileStamp {
            size: 1,
            modified: 2,
        };
        store(&cache, path, stamp, Status::Done, &sample_hits()).unwrap();
        let saved = crate::analysis::spectrogram::SavedAnalysis {
            levels: vec![0; crate::analysis::spectrogram::BANDS],
            meters: vec![0; crate::analysis::levels::VALUES_PER_FRAME],
            onset: vec![0.0],
            beats: None,
            song_map: None,
            loudness: None,
            bass_peaks: None,
            key: None,
            sample_rate: Some(44_100),
            net: None,
        };
        cache.store(path, stamp, &saved).unwrap();
        assert_eq!(
            load(&cache, path, stamp).unwrap(),
            Some((Status::Done, sample_hits()))
        );
        clear(&cache).unwrap();
        assert!(cache.load(path, stamp).unwrap().is_some());
    }

    /// Uçtan uca (deneme modeliyle): 48 kHz stereo şarkı, 100 Hz'lik kısa (30 ms) bas darbeleri ve geniş bantlı 20 ms'lik tıslamalar.
    /// Deneme modeli düşük bandın enerjisini "bas davul", yüksek bandınkini "hi-hat" sayar (bkz. `uret.py`); vuruşlar
    /// darbelerin başına (±3 kare: 2048 örneklik pencerenin ortası darbenin içine girince) düşer.
    #[test]
    fn sesten_vurus_anlarina_deneme_modeliyle() {
        let path = temp_path("davul-sarki").with_extension("wav");
        let rate = 48_000;
        let kicks = [0.5, 1.0, 1.5, 2.0];
        let hats = [0.75, 1.25, 1.75];
        write_wav(&path, rate, 2, (2.6 * f64::from(rate)) as usize, |i, _| {
            let t = i as f64 / f64::from(rate);
            // Örnek numarasından karıştırılmış sayı: beyaz gürültü.
            let h = (i as u64 ^ 0x9E37_79B9_7F4A_7C15)
                .wrapping_mul(0xBF58_476D_1CE4_E5B9)
                .rotate_left(31)
                .wrapping_mul(0x94D0_49BB_1331_11EB);
            let white = ((h >> 33) as f64 / f64::from(1u32 << 31)) - 0.5;
            let mut x = 0.0;
            for &k in &kicks {
                if (k..k + 0.03).contains(&t) {
                    x += 0.8 * (2.0 * std::f64::consts::PI * 100.0 * (t - k)).sin();
                }
            }
            for &h in &hats {
                if (h..h + 0.02).contains(&t) {
                    x += 0.6 * white;
                }
            }
            x
        });
        let net = test_model();
        let mut decoder = Decoder::open(&path).unwrap();
        let mut go = || true;
        let DrumResult::Done(status, hits) = analyze(&mut decoder, &net, &mut go) else {
            panic!("sonuç yok");
        };
        assert_eq!(status, Status::Done);
        let near = |hits: &[DrumHit], at: &[f64]| {
            hits.len() == at.len()
                && hits
                    .iter()
                    .zip(at)
                    .all(|(h, &t)| (0.0..=0.03 + 1e-9).contains(&(h.time() - t)))
        };
        assert!(near(&hits.kick, &kicks), "bas davul {:?}", hits.kick);
        assert!(near(&hits.hihat, &hats), "hi-hat {:?}", hits.hihat);
        assert!(hits.kick.iter().all(|h| (0.0..=1.0).contains(&h.strength)));
        // İş bırakılırsa sonuç yok (saklanmaz).
        let mut decoder = Decoder::open(&path).unwrap();
        let mut stop = || false;
        assert_eq!(analyze(&mut decoder, &net, &mut stop), DrumResult::Stopped);
    }

    /// Etiketteki süresi sınırı açıkça aşan şarkı çözülmeden atlanır; sınırın içindeki ya da süresi bilinmeyen çözülür.
    #[test]
    fn suresi_siniri_asan_sarki_cozulmez() {
        let max = drum_net::MAX_FRAMES;
        let secs = |frames: usize| Some(frames as f64 / drum_features::FPS as f64);
        assert!(!too_long(None, max));
        assert!(!too_long(Some(f64::NAN), max));
        assert!(!too_long(secs(max), max));
        assert!(!too_long(secs(max + max / 50), max));
        assert!(too_long(secs(max + max / 50 + 1), max));
        assert!(too_long(secs(2 * max), max));
    }

    /// Akan analiz (pencereler çözerken), bütün şarkının kareleriyle tek seferde çalışan ağla aynı vuruşları verir:
    /// birden çok pencereli (95 sn = 9 500 kare) şarkıda da.
    #[test]
    fn akan_analiz_tek_seferliyle_ayni() {
        let path = temp_path("davul-uzun").with_extension("wav");
        let rate = 22_050;
        write_wav(&path, rate, 1, 95 * rate as usize, |i, _| {
            let t = i as f64 / f64::from(rate);
            let beat = t % 0.5;
            if beat < 0.03 {
                0.8 * (2.0 * std::f64::consts::PI * 100.0 * beat).sin()
            } else {
                0.05 * (2.0 * std::f64::consts::PI * 3000.0 * t).sin() * (t * 0.7).sin()
            }
        });
        let net = test_model();
        let mut decoder = Decoder::open(&path).unwrap();
        let mut go = || true;
        let DrumResult::Done(Status::Done, streamed) = analyze(&mut decoder, &net, &mut go) else {
            panic!("sonuç yok");
        };
        // Eski yol: bütün kareler, sonra ağ.
        let mut decoder = Decoder::open(&path).unwrap();
        let channels = decoder.info().channels.max(1);
        let mut converter = Converter::new(rate, 1, drum_features::SAMPLE_RATE, 1).unwrap();
        let mut features = DrumFeatures::new(usize::MAX);
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            let mono: Vec<Sample> = chunk
                .chunks_exact(channels)
                .map(|f| f.iter().sum::<Sample>() / channels as Sample)
                .collect();
            for &v in converter.process(&mono).unwrap() {
                features.add(v);
            }
        }
        for &v in converter.finish().unwrap() {
            features.add(v);
        }
        let frames = features.finish().unwrap();
        assert!(frames.len() > 2 * drum_net::WINDOW, "{} kare", frames.len());
        let activations = net.activations(&frames, &mut || true).unwrap().unwrap();
        assert_eq!(streamed, hits_from(&activations));
        assert!(!streamed.kick.is_empty());
        std::fs::remove_file(path).ok();
    }

    /// Çözme ortasında hata veren kaynak (ağ kopması, okunamayan disk).
    struct Kopan {
        decoder: Decoder,
        remaining: usize,
    }

    impl ChunkSource for Kopan {
        fn info(&self) -> &crate::audio::decode::TrackInfo {
            self.decoder.info()
        }

        fn next_chunk(&mut self) -> Result<Option<&[Sample]>, crate::audio::AudioError> {
            if self.remaining == 0 {
                return Err(crate::audio::AudioError::Decode(
                    "ağ paylaşımı koptu".to_owned(),
                ));
            }
            self.remaining -= 1;
            self.decoder.next_chunk()
        }
    }

    /// Geçici çözme hatası kalıcı "cevap veremedi" kaydı bırakmaz: sonuç `Unreadable` (saklanmaz, yalnızca o oturumda
    /// atlanır, sonraki açılışta yeniden denenir).
    #[test]
    fn yarida_kalan_cozme_kalici_atlatmaz() {
        let path = temp_path("davul-kopan").with_extension("wav");
        write_wav(&path, 44_100, 1, 44_100 * 3, |i, _| {
            0.3 * (i as f64 * 0.01).sin()
        });
        let net = test_model();
        let mut go = || true;
        let mut source = Kopan {
            decoder: Decoder::open(&path).unwrap(),
            remaining: 2,
        };
        assert_eq!(analyze(&mut source, &net, &mut go), DrumResult::Unreadable);
    }

    #[test]
    fn acilamayan_dosya_atlanir() {
        let net = test_model();
        let mut go = || true;
        assert_eq!(
            analyze_file(&temp_path("davul-yok").with_extension("wav"), &net, &mut go),
            DrumResult::Unreadable
        );
    }
}
