//! Dinleme günlüğü: hangi şarkı ne kadar dinlendi, nasıl bitti, nasıl başladı.
//!
//! Otomatik DJ seçiminin (docs/dj/SECIM-ARASTIRMASI.md §7) örtük geri bildirimi: tam dinleme ve
//! erken atlama oranı, tekrar cezası için son çalınma, ikili karşılaştırma için "A'dan sonra B
//! dinlendi mi, atlandı mı". Yalnızca bu bilgisayarda, `library.sqlite3` içinde (`plays` ve
//! `play_tracks`, bkz. `storage` 15. adım) durur; ağa hiçbir şey gitmez. Ayarlar panelinden
//! tamamen silinir ([`Library::clear_listening`]).
//!
//! Kayıtları çalma tarafı üretir ([`crate::audio::player`]'ın dinleme izleyicisi); burada yalnızca
//! veri modeli, veritabanı işleri, şarkı başına özet ve yazıcı iş parçacığı ([`ListeningWriter`])
//! bulunur. Yazıcı, oynatıcının kilidi altında hiçbir veritabanı işi yapılmasın diye vardır:
//! oynatıcı kaydı bir kanala bırakır, yazma ayrı iş parçacığında olur.
//!
//! Şarkı kütüphaneden çıkınca geçmişi silinmez (disk bir süre takılı değilken şarkı çıkmış
//! olabilir); dosya taşınır ya da yeniden adlandırılırsa eski yolun geçmişi sahipsiz kalır ve
//! seçici onu kullanmaz (yolu `tracks`'te olmayan şarkı aday değildir).
//!
//! Boyut: bir kayıt yaklaşık 35 bayt (küçük tamsayılar; yol `play_tracks`'te bir kez). Günde 15
//! dinlemeyle yılda ~5 500 kayıt; 656 şarkılık bir kütüphanede ölçülen ≈ 0,24 MB, her dinleme ayrı
//! bir şarkıysa (5 475 ayrı, ~85 karakterlik yol: olmayacak kadar kötü durum) ≈ 0,69 MB. İkisi de 1 MB
//! altında (`yilda_en_cok_bir_megabayt` ölçer).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::db::Library;
use super::service::LibraryService;
use super::LibraryError;

/// Silmeden sonra WAL boşaltması meşgulse en çok bu kadar denenir (50 ms arayla).
const CHECKPOINT_TRIES: u32 = 5;

/// Bundan kısa (ms) duyulan kayıt yorumda nötrdür: çekirdek onu yalnızca geri bildirimli yazar.
pub const MIN_VERDICT_MS: i64 = 500;
/// Bu süreden (saniye) kısa dinlenip kullanıcı eliyle bırakılan şarkı "atlandı" sayılır
/// (araştırma §1.1: Spotify'ın atlama yığılması ilk saniyelerde).
pub const SKIP_SECS: f64 = 30.0;
/// Şarkının bu oranı dinlendiyse "tam dinlendi" sayılır (Last.fm kuralı: yarısı ya da 4 dk).
pub const FULL_FRACTION: f64 = 0.5;
/// Şarkıdan bağımsız, bu kadar saniye dinlenen "tam dinlendi" sayılır.
pub const FULL_SECS: f64 = 240.0;

/// Dinlemenin nasıl bittiği. Sayısal kodlar veritabanındadır, değiştirilmez (bkz. `storage` 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// Şarkı sonuna kadar çaldı (boşluksuz geçişle ya da kendiliğinden bitip sıradakine geçilerek).
    Completed = 1,
    /// Kullanıcı "Sonraki"ye bastı.
    Skipped = 2,
    /// Kullanıcı "Önceki"ye bastı.
    Back = 3,
    /// Kullanıcı başka bir şarkı seçti (ya da aynı şarkıyı baştan açtı).
    Replaced = 4,
    /// Kullanıcı "Durdur"a bastı.
    Stopped = 5,
    /// Program kapandı.
    Closed = 6,
    /// Çalma devam edemedi (aygıt ya da dosya hatası).
    Failed = 7,
    /// Planlı (akıllı) geçişle bitti: giden şarkı çıkış noktasında karışıma girdi, sonuna kadar
    /// çalmadı. Kullanıcı atlamadı; ne kadar dinlendiğine `verdict`'te "tam" şartıyla bakılır.
    Planned = 8,
}

impl EndReason {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            1 => Self::Completed,
            2 => Self::Skipped,
            3 => Self::Back,
            4 => Self::Replaced,
            5 => Self::Stopped,
            6 => Self::Closed,
            7 => Self::Failed,
            8 => Self::Planned,
            _ => return None,
        })
    }
}

/// Dinlemenin nasıl başladığı (bağlam: kullanıcı mı seçti, sıra mı ilerledi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartReason {
    /// Kullanıcı bu şarkıyı seçti.
    Picked = 1,
    /// Kullanıcı "Sonraki"ye basınca açıldı.
    Next = 2,
    /// Kullanıcı "Önceki"ye basınca açıldı.
    Previous = 3,
    /// Sıra kendiliğinden ilerledi (boşluksuz geçiş ya da şarkı sonunda sıradaki).
    Queue = 4,
    /// Durdurulmuş ya da bitmiş şarkı yeniden başladı (Çal).
    Resumed = 5,
    /// Şarkıyı Otomatik DJ seçti: "Seti çal" ile kurulan sıranın DJ'in koyduğu bir şarkısı, sıra
    /// kendiliğinden ilerleyince, "Sonraki"yle ya da setin başlangıcında açıldı. Kullanıcının sete
    /// elle eklediği şarkı bu değildir (`Queue`/`Next`); setten bir şarkıya kullanıcının kendisi
    /// tıklaması da değildir (`Picked`: o şarkıyı kullanıcı seçti), "Önceki" de (`Previous`).
    /// Tercih öğrenmesi (S6) bu dinlemeleri ayrı tutar: DJ'in kendi seçimi "kullanıcı bunu sevdi"
    /// diye geri beslenmesin (bkz. [`TrackListening::auto_dj`]).
    AutoDj = 6,
}

impl StartReason {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            1 => Self::Picked,
            2 => Self::Next,
            3 => Self::Previous,
            4 => Self::Queue,
            5 => Self::Resumed,
            6 => Self::AutoDj,
            _ => return None,
        })
    }
}

/// Şarkının çalındığı sıranın türü (arayüzün bildiği kadar; albüm ya da çalma listesi ayrımı yok).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ListenSource {
    /// Liste sırasıyla.
    Ordered = 1,
    /// "Karışık çal" açıkken.
    Shuffled = 2,
    /// Sırasız tek şarkı ("Dosya aç", sürükle-bırak).
    Single = 3,
}

impl ListenSource {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            1 => Self::Ordered,
            2 => Self::Shuffled,
            3 => Self::Single,
            _ => return None,
        })
    }
}

/// Arayüzün şarkı açarken çekirdeğe bildirdiği niyet: çekirdek bunu bilemez ("Sonraki" ile
/// "başka şarkı seçildi" çekirdeğe aynı komut olarak gelir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum OpenIntent {
    /// Kullanıcı şarkıyı kendisi seçti.
    Pick,
    /// "Sonraki".
    Next,
    /// "Önceki".
    Previous,
    /// Arayüz sırayı kendisi ilerletti (şarkı bitti).
    Auto,
}

/// Biten bir dinleme: günlüğe tek satır.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayRecord {
    pub path: String,
    /// Bu programın bu çalışmasında bir önceki dinlenen şarkı (yoksa `None`).
    pub prev_path: Option<String>,
    /// Başlangıç anı (Unix saniyesi, UTC); yerel saat farkı yazılırken eklenir.
    pub started_at: i64,
    /// Şarkının süresi (ms); bilinmiyorsa `None`.
    pub duration_ms: Option<i64>,
    /// Gerçekten duyulan süre (ms): duraklatmalar ve sarılıp atlanan kısımlar dışında.
    pub heard_ms: i64,
    pub end: EndReason,
    pub start: StartReason,
    pub source: Option<ListenSource>,
    /// Dinlerken şarkıda sarma yapıldı mı.
    pub sought: bool,
    /// Bu dinleme sırasında kullanıcının verdiği açık geri bildirim: 1 beğen, -1 beğenme, 0 geri
    /// alındı (önceki dinlemelerdeki beğeniyi de siler); `None`: bu dinlemede dokunulmadı.
    pub feedback: Option<i8>,
}

/// Bir dinlemenin yorumu (ağırlıkları seçici belirler; ham kayıt değişmez).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Şarkı beğenilmiş sayılır: tam dinlendi.
    Full,
    /// Erken atlandı: olumsuz.
    Skip,
    /// İkisi de değil.
    Neutral,
}

/// Dinlemeyi yorumlar: şarkının yarısı (en çok 4 dakika) dinlendiyse tam sayılır, bitiş nedeni ne
/// olursa olsun; "sonuna kadar" demek tek başına yetmez (son 2 saniyeye sarıp bitirmek tam dinleme
/// değildir). İlk 30 saniyede kullanıcı eliyle bırakılan (Sonraki, Önceki, başka şarkı) atlama
/// sayılır. Durdurma, program kapanışı ve hata atlama değildir.
pub fn verdict(heard_ms: i64, duration_ms: Option<i64>, end: EndReason) -> Verdict {
    // Yarım saniyeden kısa kayıt yalnızca açık beğen/beğenme içindir; atlama ya da tam sayılmaz.
    if heard_ms < MIN_VERDICT_MS {
        return Verdict::Neutral;
    }
    let heard = heard_ms as f64 / 1000.0;
    let needed = duration_ms.filter(|&d| d > 0).map_or(FULL_SECS, |d| {
        (FULL_FRACTION * d as f64 / 1000.0).min(FULL_SECS)
    });
    if heard >= needed {
        return Verdict::Full;
    }
    let by_user = matches!(
        end,
        EndReason::Skipped | EndReason::Back | EndReason::Replaced
    );
    if by_user && heard < SKIP_SECS {
        Verdict::Skip
    } else {
        Verdict::Neutral
    }
}

/// Bir şarkının dinleme özeti (seçicinin okuduğu).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackListening {
    pub path: String,
    /// Günlükteki dinleme sayısı.
    pub plays: u32,
    /// Bunların kaçı tam dinleme ([`Verdict::Full`]).
    pub full: u32,
    /// Bunların kaçı erken atlama ([`Verdict::Skip`]).
    pub skipped: u32,
    /// Toplam duyulan süre (ms).
    pub heard_ms: i64,
    /// En son dinlemenin başlangıcı (Unix saniyesi, UTC).
    pub last_played: i64,
    /// En son açık geri bildirim (1 beğen, -1 beğenme); hiç yoksa `None`.
    pub feedback: Option<i8>,
    /// Dinlemelerden kaçını kullanıcı değil Otomatik DJ başlattı ([`StartReason::AutoDj`]).
    /// Bilinmeyen başlangıç kodu (daha yeni bir sürümün yazdığı) da buraya sayılır: kullanıcının
    /// kendi seçimi olduğu bilinmeyen dinleme tercih öğrenmesine (S6) karışmasın. Bu dinlemeler
    /// `plays`, `full`, `skipped` ve son çalınmaya da girer (tekrar cezası ve özellik kartı onları
    /// sayar); bugünkü seçici bu alanı kullanmaz.
    pub auto_dj: u32,
}

impl Library {
    /// Biten bir dinlemeyi günlüğe yazar ve satırın numarasını verir. Yerel saat farkı (yaz saati
    /// dahil) kayıt anında veritabanının `localtime` kuralıyla bulunur.
    pub fn record_play(&self, record: &PlayRecord) -> Result<i64, LibraryError> {
        let conn = self.conn();
        let tx = conn.unchecked_transaction()?;
        let track = path_id(&tx, &record.path)?;
        let prev = match &record.prev_path {
            Some(path) => Some(path_id(&tx, path)?),
            None => None,
        };
        let offset_minutes: i64 = tx.query_row(
            "SELECT (CAST(strftime('%s', ?1, 'unixepoch', 'localtime') AS INTEGER) - ?1) / 60",
            [record.started_at],
            |row| row.get(0),
        )?;
        tx.execute(
            "INSERT INTO plays (track, prev_track, started_at, tz_offset, duration_ms, heard_ms,
                                end_reason, start_reason, source, sought, feedback)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                track,
                prev,
                record.started_at,
                offset_minutes,
                record.duration_ms,
                record.heard_ms.max(0),
                record.end.code(),
                record.start.code(),
                record.source.map(ListenSource::code),
                i64::from(record.sought),
                record.feedback.map(|f| i64::from(f.signum())),
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Günlükteki dinleme sayısı.
    pub fn listening_count(&self) -> Result<u64, LibraryError> {
        let count: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM plays", [], |row| row.get(0))?;
        Ok(count.max(0) as u64)
    }

    /// Bütün dinleme geçmişini siler. Silinen içerik dosyada boş sayfalarda kalmasın diye
    /// `secure_delete` açılır ve yazma günlüğü (WAL) boşaltılır.
    pub fn clear_listening(&self) -> Result<(), LibraryError> {
        let conn = self.conn();
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
        let result = (|| -> Result<(), rusqlite::Error> {
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM plays", [])?;
            tx.execute("DELETE FROM play_tracks", [])?;
            tx.commit()
        })();
        // Hata olsa da ayar eski hâline döner.
        let restore = conn.execute_batch("PRAGMA secure_delete = OFF;");
        result?;
        restore?;
        // Başka bir bağlantı (analiz önbelleği, tarama) o anda okuyorsa boşaltma "meşgul" döner: kısa
        // aralıkla birkaç kez denenir. Olmazsa kayıtlar silinmiştir (tablolar boş, sayfalar sıfırlandı);
        // yalnızca WAL dosyasındaki eski kopya bir sonraki otomatik boşaltmada gider.
        for attempt in 0..CHECKPOINT_TRIES {
            // Bellek içi veritabanında satır dönmez; hata yoksayılır.
            let busy = conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap_or(0);
            if busy == 0 {
                return Ok(());
            }
            if attempt + 1 < CHECKPOINT_TRIES {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        crate::diagnostics::info(
            "Dinleme geçmişi silindi; yazma günlüğü (WAL) meşguldü, eski kopya bir sonraki otomatik boşaltmada temizlenecek",
        );
        Ok(())
    }

    /// Şarkının son açık geri bildirimi (1 beğen, -1 beğenme): zamana göre en son dinlemenin
    /// kararı geçerlidir, geri alınmışsa (0) ya da hiç verilmemişse `None`. Tercih şarkı düzeyinde
    /// okunur ama dinleme başına yazılır: yeni dinleme dokunulmadıkça öncekini bozmaz.
    pub fn track_feedback(&self, path: &str) -> Result<Option<i8>, LibraryError> {
        let value: Option<i64> = self
            .conn()
            .query_row(
                "SELECT p.feedback FROM plays p JOIN play_tracks t ON t.id = p.track
                 WHERE t.path = ?1 AND p.feedback IS NOT NULL
                 ORDER BY p.started_at DESC, p.id DESC LIMIT 1",
                [path],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.map(|v| v.signum() as i8).filter(|&v| v != 0))
    }

    /// Şarkının günlükteki en son dinlemesine geri bildirim yazar (şarkı şu an çalmıyorsa: dinleme
    /// çoktan kayda geçmiştir). Günlükte hiç dinlemesi yoksa `false`.
    pub fn set_last_feedback(&self, path: &str, value: i8) -> Result<bool, LibraryError> {
        let changed = self.conn().execute(
            "UPDATE plays SET feedback = ?2 WHERE id = (
                 SELECT p.id FROM plays p JOIN play_tracks t ON t.id = p.track
                 WHERE t.path = ?1 ORDER BY p.started_at DESC, p.id DESC LIMIT 1)",
            params![path, i64::from(value.signum())],
        )?;
        Ok(changed > 0)
    }

    /// Şarkı başına dinleme özeti: çalınma, tam dinleme, atlama, toplam süre, son çalınma.
    /// Yalnızca en az bir dinlemesi olan şarkılar gelir; sırası yola göre.
    pub fn listening_summaries(&self) -> Result<Vec<TrackListening>, LibraryError> {
        let mut stmt = self.conn().prepare(
            "SELECT t.path, p.started_at, p.duration_ms, p.heard_ms, p.end_reason, p.feedback,
                    p.start_reason
             FROM plays p JOIN play_tracks t ON t.id = p.track
             ORDER BY t.path, p.started_at, p.id",
        )?;
        let mut rows = stmt.query([])?;
        let mut out: Vec<TrackListening> = Vec::new();
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            let started_at: i64 = row.get(1)?;
            let duration_ms: Option<i64> = row.get(2)?;
            let heard_ms: i64 = row.get(3)?;
            let end = EndReason::from_code(row.get(4)?).unwrap_or(EndReason::Replaced);
            let feedback: Option<i64> = row.get(5)?;
            // Bilinmeyen kod (gelecek sürüm) hata değildir: satır sayılır, kullanıcının seçimi
            // sayılmaz (bitiş nedenindeki gibi güvenli varsayım).
            let by_dj = !matches!(
                StartReason::from_code(row.get(6)?),
                Some(
                    StartReason::Picked
                        | StartReason::Next
                        | StartReason::Previous
                        | StartReason::Queue
                        | StartReason::Resumed
                )
            );
            if out.last().is_none_or(|last| last.path != path) {
                out.push(TrackListening {
                    path,
                    plays: 0,
                    full: 0,
                    skipped: 0,
                    heard_ms: 0,
                    last_played: i64::MIN,
                    feedback: None,
                    auto_dj: 0,
                });
            }
            let Some(entry) = out.last_mut() else {
                continue;
            };
            entry.plays += 1;
            entry.auto_dj += u32::from(by_dj);
            entry.heard_ms += heard_ms;
            entry.last_played = entry.last_played.max(started_at);
            match verdict(heard_ms, duration_ms, end) {
                Verdict::Full => entry.full += 1,
                Verdict::Skip => entry.skipped += 1,
                Verdict::Neutral => {}
            }
            if let Some(feedback) = feedback {
                // Sıra zamana göre: en son dinlemenin kararı geçerli; 0 (geri alındı) beğeniyi siler.
                entry.feedback = match feedback.signum() {
                    0 => None,
                    sign => Some(sign as i8),
                };
            }
        }
        Ok(out)
    }
}

/// Yolun `play_tracks` numarası; yoksa eklenir.
fn path_id(conn: &rusqlite::Connection, path: &str) -> Result<i64, rusqlite::Error> {
    if let Some(id) = conn
        .query_row("SELECT id FROM play_tracks WHERE path = ?1", [path], |r| {
            r.get(0)
        })
        .optional()?
    {
        return Ok(id);
    }
    conn.execute("INSERT INTO play_tracks (path) VALUES (?1)", [path])?;
    Ok(conn.last_insert_rowid())
}

/// Kapanışta yazıcının kuyruğu boşaltması için en çok beklenen süre.
const FINISH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Dinleme kayıtlarını oynatıcıdan alıp veritabanına yazan iş parçacığı. Oynatıcı yalnızca
/// [`Self::sender`]'a bırakır (kilit altında bekleme yok); kapanışta [`Self::finish`] kuyruğu
/// boşaltır.
pub struct ListeningWriter {
    sender: Mutex<Option<Sender<PlayRecord>>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl ListeningWriter {
    /// Yazıcıyı başlatır; iş parçacığı açılamazsa `None` (günlük tutulmaz, çalma etkilenmez).
    pub fn start(service: LibraryService) -> Option<Self> {
        let (sender, receiver): (Sender<PlayRecord>, Receiver<PlayRecord>) = channel();
        let handle = std::thread::Builder::new()
            .name("lyraska-dinleme".to_owned())
            .spawn(move || {
                // Kanal kapanınca (finish) kalan kayıtlar yazılır, sonra çıkılır.
                for record in receiver {
                    if let Err(error) = service.record_play(&record) {
                        crate::diagnostics::error(&format!(
                            "Dinleme günlüğüne yazılamadı: {error}"
                        ));
                    }
                }
            })
            .ok()?;
        Some(Self {
            sender: Mutex::new(Some(sender)),
            handle: Mutex::new(Some(handle)),
        })
    }

    /// Oynatıcıya verilecek gönderici; yazıcı bittiyse `None`.
    pub fn sender(&self) -> Option<Sender<PlayRecord>> {
        self.sender.lock().ok()?.clone()
    }

    /// Kuyruktaki kayıtları yazdırır ve iş parçacığını bitirir (program kapanırken). Oynatıcının
    /// elindeki gönderici de kapanmış olmalı: önce oynatıcı kapatılır (`stop_on_exit`).
    pub fn finish(&self) {
        if let Ok(mut sender) = self.sender.lock() {
            sender.take();
        }
        let handle = self.handle.lock().ok().and_then(|mut h| h.take());
        let Some(handle) = handle else {
            return;
        };
        // Oynatıcının göndericisi hâlâ açıksa (kilit bozulduysa) kapanış sonsuza dek beklemesin.
        let deadline = std::time::Instant::now() + FINISH_TIMEOUT;
        while !handle.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if handle.is_finished() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(path: &str, heard_ms: i64, end: EndReason) -> PlayRecord {
        PlayRecord {
            path: path.to_owned(),
            prev_path: None,
            started_at: 1_700_000_000,
            duration_ms: Some(200_000),
            heard_ms,
            end,
            start: StartReason::Picked,
            source: Some(ListenSource::Ordered),
            sought: false,
            feedback: None,
        }
    }

    #[test]
    fn kodlar_gidis_donus_ayni() {
        for code in 1..=8 {
            assert_eq!(EndReason::from_code(code).unwrap().code(), code);
        }
        for code in 1..=6 {
            assert_eq!(StartReason::from_code(code).unwrap().code(), code);
        }
        for code in 1..=3 {
            assert_eq!(ListenSource::from_code(code).unwrap().code(), code);
        }
        assert!(EndReason::from_code(0).is_none());
        assert!(EndReason::from_code(9).is_none());
        // Yeni kod sona eklendi, eskiler yerinde (veritabanındaki kayıtlar aynı anlamı taşır).
        assert_eq!(StartReason::from_code(6), Some(StartReason::AutoDj));
        assert_eq!(StartReason::from_code(4), Some(StartReason::Queue));
        assert!(StartReason::from_code(0).is_none());
        assert!(StartReason::from_code(7).is_none());
        assert!(ListenSource::from_code(4).is_none());
    }

    #[test]
    fn yorum_tam_atlama_ve_notr() {
        let long = Some(200_000);
        // Sonuna kadar ama yalnızca sonu dinlendi (son 2 sn'ye sarıldı): tam değil.
        assert_eq!(verdict(2_000, long, EndReason::Completed), Verdict::Neutral);
        assert_eq!(verdict(100_000, long, EndReason::Completed), Verdict::Full);
        // Planlı geçişte giden şarkı aynı süre şartıyla değerlendirilir.
        assert_eq!(verdict(2_000, long, EndReason::Planned), Verdict::Neutral);
        assert_eq!(verdict(150_000, long, EndReason::Planned), Verdict::Full);
        // Uzun şarkıda eşik 4 dakikayı aşmaz.
        assert_eq!(
            verdict(240_000, Some(900_000), EndReason::Completed),
            Verdict::Full
        );
        // Yarısı: tam. Yarıdan azı ve 30 sn üstü: nötr.
        assert_eq!(verdict(100_000, long, EndReason::Skipped), Verdict::Full);
        assert_eq!(verdict(99_000, long, EndReason::Skipped), Verdict::Neutral);
        // İlk 30 sn içinde kullanıcı eliyle bırakmak atlamadır; 30 sn'de değil.
        for end in [EndReason::Skipped, EndReason::Back, EndReason::Replaced] {
            assert_eq!(verdict(29_000, long, end), Verdict::Skip);
            assert_eq!(verdict(30_000, long, end), Verdict::Neutral);
        }
        // Durdurma, kapanış ve hata atlama sayılmaz.
        for end in [EndReason::Stopped, EndReason::Closed, EndReason::Failed] {
            assert_eq!(verdict(2_000, long, end), Verdict::Neutral);
        }
        // Süre bilinmiyorsa yalnızca 4 dakika kuralı tam yapar.
        assert_eq!(verdict(239_000, None, EndReason::Stopped), Verdict::Neutral);
        assert_eq!(verdict(240_000, None, EndReason::Stopped), Verdict::Full);
        // Çok kısa şarkı sonuna kadar dinlenince tam (30 sn'den kısa olsa da).
        assert_eq!(
            verdict(10_000, Some(10_000), EndReason::Completed),
            Verdict::Full
        );
    }

    #[test]
    fn kayit_yazilir_ve_ozet_sayar() {
        let library = Library::open_in_memory().unwrap();
        assert_eq!(library.listening_count().unwrap(), 0);
        assert!(library.listening_summaries().unwrap().is_empty());

        let mut first = record("D:/Müzik/a.flac", 200_000, EndReason::Completed);
        first.started_at = 1_700_000_000;
        library.record_play(&first).unwrap();
        let mut skipped = record("D:/Müzik/a.flac", 5_000, EndReason::Skipped);
        skipped.started_at = 1_700_001_000;
        skipped.prev_path = Some("D:/Müzik/b.flac".to_owned());
        library.record_play(&skipped).unwrap();
        let mut neutral = record("D:/Müzik/a.flac", 60_000, EndReason::Stopped);
        neutral.started_at = 1_700_000_500;
        library.record_play(&neutral).unwrap();
        library
            .record_play(&record("D:/Müzik/b.flac", 120_000, EndReason::Back))
            .unwrap();

        assert_eq!(library.listening_count().unwrap(), 4);
        let summaries = library.listening_summaries().unwrap();
        assert_eq!(summaries.len(), 2);
        assert_eq!(
            summaries[0],
            TrackListening {
                path: "D:/Müzik/a.flac".to_owned(),
                plays: 3,
                full: 1,
                skipped: 1,
                heard_ms: 265_000,
                last_played: 1_700_001_000,
                feedback: None,
                auto_dj: 0,
            }
        );
        assert_eq!(summaries[1].path, "D:/Müzik/b.flac");
        assert_eq!((summaries[1].plays, summaries[1].full), (1, 1));
        // Yol bir kez saklanır (b.flac hem şarkı hem önceki şarkı olarak).
        assert_eq!(
            library.count_for_test("SELECT COUNT(*) FROM play_tracks"),
            2
        );
        // Önceki şarkı kaydedildi.
        assert_eq!(
            library.count_for_test(
                "SELECT COUNT(*) FROM plays p JOIN play_tracks t ON t.id = p.prev_track
                 WHERE t.path = 'D:/Müzik/b.flac'"
            ),
            1
        );
    }

    #[test]
    fn alanlar_oldugu_gibi_saklanir() {
        let library = Library::open_in_memory().unwrap();
        let mut full = record("x.flac", 123_456, EndReason::Closed);
        full.duration_ms = None;
        full.start = StartReason::Queue;
        full.source = None;
        full.sought = true;
        let id = library.record_play(&full).unwrap();
        let column = |name: &str| -> Option<i64> {
            library
                .conn()
                .query_row(
                    &format!("SELECT {name} FROM plays WHERE id = ?1"),
                    [id],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!(column("started_at"), Some(1_700_000_000));
        assert_eq!(column("duration_ms"), None);
        assert_eq!(column("heard_ms"), Some(123_456));
        assert_eq!(column("end_reason"), Some(EndReason::Closed.code()));
        assert_eq!(column("start_reason"), Some(StartReason::Queue.code()));
        assert_eq!(column("source"), None);
        assert_eq!(column("sought"), Some(1));
        assert_eq!(column("feedback"), None, "açık geri bildirim yazılmaz");
        // Yerel saat farkı gerçek bir saat dilimi farkıdır (−12 … +14 saat).
        let offset = column("tz_offset").unwrap();
        assert!((-12 * 60..=14 * 60).contains(&offset), "{offset}");
    }

    #[test]
    fn negatif_sure_sifira_kirpilir() {
        let library = Library::open_in_memory().unwrap();
        library
            .record_play(&record("x.flac", -5, EndReason::Closed))
            .unwrap();
        assert_eq!(library.count_for_test("SELECT heard_ms FROM plays"), 0);
    }

    #[test]
    fn sifirlama_butun_gecmisi_siler_kutuphaneye_dokunmaz() {
        let library = Library::open_in_memory().unwrap();
        let folder = library.add_folder("/muzik").unwrap();
        library.execute_for_test(&format!(
            "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                 file_size, modified, sort_key, search)
             VALUES ({}, '/muzik/a.flac', 'a', 'flac', 44100, 2, 1, 1, '', '')",
            folder.id
        ));
        for _ in 0..3 {
            library
                .record_play(&record("/muzik/a.flac", 1_000, EndReason::Skipped))
                .unwrap();
        }
        assert_eq!(library.listening_count().unwrap(), 3);
        library.clear_listening().unwrap();
        assert_eq!(library.listening_count().unwrap(), 0);
        assert_eq!(
            library.count_for_test("SELECT COUNT(*) FROM play_tracks"),
            0
        );
        assert!(library.listening_summaries().unwrap().is_empty());
        assert_eq!(library.count_for_test("SELECT COUNT(*) FROM tracks"), 1);
        // Sıfırlamadan sonra yazmak sürer.
        library
            .record_play(&record("/muzik/a.flac", 1_000, EndReason::Completed))
            .unwrap();
        assert_eq!(library.listening_count().unwrap(), 1);
    }

    #[test]
    fn sifirlama_silinen_yolu_dosyada_birakmaz() {
        let dir = std::env::temp_dir().join(format!("lyraska-sil-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.sqlite3");
        let _ = std::fs::remove_file(&file);
        let library = Library::open(&file).unwrap();
        let secret = "D:/Gizli Klasör/benzersiz-yol-ZQXJ-7731.flac";
        library
            .record_play(&record(secret, 5_000, EndReason::Skipped))
            .unwrap();
        // Silmeden önce yol gerçekten dosyalarda (WAL'da ya da ana dosyada).
        let contains = |name: &str| {
            std::fs::read(dir.join(name))
                .map(|bytes| {
                    bytes
                        .windows(secret.len())
                        .any(|window| window == secret.as_bytes())
                })
                .unwrap_or(false)
        };
        assert!(contains("library.sqlite3") || contains("library.sqlite3-wal"));
        library.clear_listening().unwrap();
        assert!(!contains("library.sqlite3"), "ana dosyada kaldı");
        assert!(!contains("library.sqlite3-wal"), "WAL'da kaldı");
        drop(library);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sarki_kutuphaneden_cikinca_gecmisi_kalir() {
        let library = Library::open_in_memory().unwrap();
        let folder = library.add_folder("/muzik").unwrap();
        library.execute_for_test(&format!(
            "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                 file_size, modified, sort_key, search)
             VALUES ({}, '/muzik/a.flac', 'a', 'flac', 44100, 2, 1, 1, '', '')",
            folder.id
        ));
        library
            .record_play(&record("/muzik/a.flac", 200_000, EndReason::Completed))
            .unwrap();
        library.execute_for_test("DELETE FROM tracks");
        let summaries = library.listening_summaries().unwrap();
        assert_eq!(summaries.len(), 1, "geçmiş şarkıyla birlikte silinmez");
        assert_eq!(summaries[0].full, 1);
    }

    #[test]
    fn yazici_kayitlari_yazar_ve_kapanista_kuyrugu_bosaltir() {
        let service = LibraryService::new(Library::open_in_memory().unwrap());
        let writer = ListeningWriter::start(service.clone()).unwrap();
        let sender = writer.sender().unwrap();
        for i in 0..50 {
            sender
                .send(record(&format!("/m/{i}.flac"), 1_000, EndReason::Skipped))
                .unwrap();
        }
        drop(sender);
        writer.finish();
        assert_eq!(service.listening_count().unwrap(), 50);
        // Kapanmış yazıcı yeni gönderici vermez.
        assert!(writer.sender().is_none());
    }

    /// Oynatıcının göndericisi hiç kapanmazsa (kilidi bozulan oynatıcı: yazıcı takılı kalır) kapanış
    /// sonsuza dek beklemez: en çok [`FINISH_TIMEOUT`] bekleyip döner; o ana kadar gelenler yazılmıştır.
    #[test]
    fn kapanis_takilan_yaziciyi_sinirli_bekler() {
        use crate::audio::test_util::join_within;
        let service = LibraryService::new(Library::open_in_memory().unwrap());
        let writer = ListeningWriter::start(service.clone()).unwrap();
        let stuck = writer.sender().unwrap();
        stuck
            .send(record("/m/a.flac", 1_000, EndReason::Skipped))
            .unwrap();
        let closing = std::thread::spawn(move || {
            let started = std::time::Instant::now();
            writer.finish();
            started.elapsed()
        });
        let took = join_within(closing, FINISH_TIMEOUT * 3);
        assert!(took >= FINISH_TIMEOUT, "erken döndü: {took:?}");
        assert_eq!(service.listening_count().unwrap(), 1);
        drop(stuck);
    }

    /// Bir yıllık günlüğün dosyada kapladığı bayt: günde 15 dinleme, `distinct` farklı şarkı,
    /// Windows tarzı uzun yollar, her kayıtta önceki şarkı da var.
    fn year_of_listening_bytes(distinct: usize) -> i64 {
        let dir =
            std::env::temp_dir().join(format!("lyraska-gunluk-{}-{distinct}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.sqlite3");
        let _ = std::fs::remove_file(&file);
        let library = Library::open(&file).unwrap();
        let empty_pages: i64 = library.count_for_test("PRAGMA page_count");
        let page_size: i64 = library.count_for_test("PRAGMA page_size");
        let long_path = |i: usize| {
            let i = i % distinct;
            format!(
                "D:\\Müzik\\Sanatçı Adı {}\\Albüm Adı Biraz Uzun {}\\{:02} - Şarkı Adı {i}.flac",
                i % 300,
                i % 700,
                i % 17
            )
        };
        for day in 0..365usize {
            for k in 0..15usize {
                let n = day * 15 + k;
                // Dağılım düz değil, kuyruklu (favoriler çok): sıra sayısını karıştırarak seç.
                let song = (n * 7919) % distinct;
                let prev = (n.max(1) * 7919 - 7919) % distinct;
                let mut r = record(&long_path(song), 187_000 + n as i64, EndReason::Completed);
                r.started_at = 1_700_000_000 + (n as i64) * 600;
                r.prev_path = (k > 0).then(|| long_path(prev));
                library.record_play(&r).unwrap();
            }
        }
        assert_eq!(library.listening_count().unwrap(), 365 * 15);
        library
            .conn()
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .unwrap();
        let pages: i64 = library.count_for_test("PRAGMA page_count");
        drop(library);
        let _ = std::fs::remove_dir_all(&dir);
        (pages - empty_pages) * page_size
    }

    /// SECIM-ARASTIRMASI S1 kabul ölçütü: günde ~15 dinlemeyle yılda < 1 MB. Sahibinin 656
    /// şarkılık kütüphanesi ve olmayacak kadar kötü durum (her dinleme ayrı bir şarkı).
    #[test]
    fn yilda_en_cok_bir_megabayt() {
        let typical = year_of_listening_bytes(656);
        assert!(typical < 500_000, "656 şarkılık kütüphane: {typical} bayt");
        let worst = year_of_listening_bytes(365 * 15);
        println!("yıllık günlük: 656 şarkı {typical} bayt, 5 475 ayrı şarkı {worst} bayt");
        assert!(worst < 1_000_000, "5 475 ayrı şarkı: {worst} bayt");
    }

    #[test]
    fn geri_bildirim_kayda_yazilir_ozete_ve_okumaya_gelir() {
        let library = Library::open_in_memory().unwrap();
        let mut liked = record("a.flac", 200_000, EndReason::Completed);
        liked.feedback = Some(1);
        let id = library.record_play(&liked).unwrap();
        let stored: Option<i64> = library
            .conn()
            .query_row("SELECT feedback FROM plays WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, Some(1));
        assert_eq!(library.track_feedback("a.flac").unwrap(), Some(1));
        assert_eq!(library.track_feedback("yok.flac").unwrap(), None);
        assert_eq!(library.listening_summaries().unwrap()[0].feedback, Some(1));
    }

    #[test]
    fn dokunulmayan_yeni_dinleme_begeniyi_bozmaz_geri_alma_siler() {
        let library = Library::open_in_memory().unwrap();
        let mut first = record("a.flac", 200_000, EndReason::Completed);
        first.started_at = 1_000;
        first.feedback = Some(-1);
        library.record_play(&first).unwrap();
        let mut second = record("a.flac", 100_000, EndReason::Stopped);
        second.started_at = 2_000;
        library.record_play(&second).unwrap();
        assert_eq!(library.track_feedback("a.flac").unwrap(), Some(-1));
        assert_eq!(library.listening_summaries().unwrap()[0].feedback, Some(-1));
        // Üçüncü dinlemede geri alınır: şarkının tercihi kalmaz.
        let mut third = record("a.flac", 100_000, EndReason::Stopped);
        third.started_at = 3_000;
        third.feedback = Some(0);
        library.record_play(&third).unwrap();
        assert_eq!(library.track_feedback("a.flac").unwrap(), None);
        assert_eq!(library.listening_summaries().unwrap()[0].feedback, None);
    }

    #[test]
    fn calmayan_sarkida_en_son_kayda_yazilir() {
        let library = Library::open_in_memory().unwrap();
        assert!(!library.set_last_feedback("a.flac", 1).unwrap());
        let mut old = record("a.flac", 200_000, EndReason::Completed);
        old.started_at = 1_000;
        library.record_play(&old).unwrap();
        let mut recent = record("a.flac", 200_000, EndReason::Completed);
        recent.started_at = 2_000;
        let recent_id = library.record_play(&recent).unwrap();
        assert!(library.set_last_feedback("a.flac", 1).unwrap());
        let on_recent: Option<i64> = library
            .conn()
            .query_row(
                "SELECT feedback FROM plays WHERE id = ?1",
                [recent_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(on_recent, Some(1));
        assert_eq!(
            library.count_for_test("SELECT COUNT(*) FROM plays WHERE feedback IS NOT NULL"),
            1
        );
        assert!(library.set_last_feedback("a.flac", 0).unwrap());
        assert_eq!(library.track_feedback("a.flac").unwrap(), None);
    }

    #[test]
    fn gecmisi_silmek_geri_bildirimi_de_goturur() {
        let library = Library::open_in_memory().unwrap();
        let mut liked = record("a.flac", 200_000, EndReason::Completed);
        liked.feedback = Some(1);
        library.record_play(&liked).unwrap();
        library.clear_listening().unwrap();
        assert_eq!(library.track_feedback("a.flac").unwrap(), None);
        assert!(library.listening_summaries().unwrap().is_empty());
    }

    #[test]
    fn kisa_begenilen_dinleme_atlama_sayilmaz_ama_tercih_kalir() {
        let library = Library::open_in_memory().unwrap();
        let mut short = record("a.flac", 200, EndReason::Skipped);
        short.feedback = Some(1);
        library.record_play(&short).unwrap();
        let summary = &library.listening_summaries().unwrap()[0];
        assert_eq!((summary.skipped, summary.full), (0, 0));
        assert_eq!(summary.feedback, Some(1));
        assert_eq!(
            verdict(200, Some(200_000), EndReason::Skipped),
            Verdict::Neutral
        );
        // 0,5 sn ve üstü erken atlama yine atlamadır.
        assert_eq!(
            verdict(500, Some(200_000), EndReason::Skipped),
            Verdict::Skip
        );
    }

    #[test]
    fn otomatik_dj_kodu_yazilir_sayilir_ve_ayri_tutulur() {
        let library = Library::open_in_memory().unwrap();
        let mut picked = record("a.flac", 200_000, EndReason::Completed);
        picked.started_at = 1_000;
        library.record_play(&picked).unwrap();
        let mut by_dj = record("a.flac", 5_000, EndReason::Skipped);
        by_dj.started_at = 2_000;
        by_dj.start = StartReason::AutoDj;
        let id = library.record_play(&by_dj).unwrap();
        let code: i64 = library
            .conn()
            .query_row("SELECT start_reason FROM plays WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(code, 6, "veritabanındaki kod sabittir");
        let summary = &library.listening_summaries().unwrap()[0];
        // DJ'in başlattığı dinleme sayılara girer (tekrar cezası, özellik kartı), ayrıca işaretlenir.
        assert_eq!(
            (
                summary.plays,
                summary.full,
                summary.skipped,
                summary.auto_dj
            ),
            (2, 1, 1, 1)
        );
        assert_eq!(summary.last_played, 2_000);
    }

    #[test]
    fn bilinmeyen_baslangic_kodu_atlanmaz_kullanicinin_secimi_sayilmaz() {
        let library = Library::open_in_memory().unwrap();
        library
            .record_play(&record("a.flac", 200_000, EndReason::Completed))
            .unwrap();
        // Daha yeni bir sürümün yazdığı, bu programın bilmediği kodlar (ve sıfır).
        for code in [0, 7, 99] {
            library.execute_for_test(&format!(
                "INSERT INTO plays (track, started_at, tz_offset, duration_ms, heard_ms,
                                    end_reason, start_reason)
                 VALUES ((SELECT id FROM play_tracks WHERE path = 'a.flac'), 5, 0, 200000,
                         200000, 1, {code})"
            ));
        }
        let summary = &library.listening_summaries().unwrap()[0];
        assert_eq!((summary.plays, summary.full), (4, 4));
        assert_eq!(summary.auto_dj, 3, "bilinmeyen kod tercihe karışmaz");
        assert_eq!(library.listening_count().unwrap(), 4);
    }
}
