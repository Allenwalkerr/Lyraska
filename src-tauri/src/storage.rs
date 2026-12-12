//! Kütüphane veritabanının (`library.sqlite3`) şeması ve göçleri.
//!
//! Kütüphane ([`crate::library`]) ve analiz önbelleği ([`crate::analysis::cache`]) aynı
//! dosyayı kullanır. Şema yalnızca burada, sıralı göç adımlarıyla tanımlanır:
//! `MIGRATIONS[i]` veritabanını `i` sürümünden `i + 1` sürümüne taşır. Sürüm, SQLite'ın
//! `user_version` alanında durur.
//!
//! Kurallar:
//! - Şema değişince listenin **sonuna** yeni adım eklenir (`ALTER TABLE …`, yeni tablo).
//!   Yayımlanmış adımlar asla değiştirilmez: eski kullanıcıların dosyası açılışta
//!   sırayla güncellenir, yeni kurulum bütün adımları baştan uygular.
//! - Birinci adım baştan sona `IF NOT EXISTS`'tir ve öyle kalır: 0.0.5–0.0.25 her dosyaya
//!   sürüm 1 yazıyordu ama bu adımın hepsini kurmuyordu (analiz tablosu 0.0.20'de, silme
//!   tetikleyicisi 0.0.22'de geldi). Sürümü 1 olan dosyada adım yeniden uygulanır; eksik olan
//!   kurulur.
//! - Önbellek (analizler, söz modelinin emisyonları ve hizalamaları, davul vuruşları; `CACHE_OBJECTS`) yeniden hesaplanabilir,
//!   kütüphane verisi değildir: bir adım önbellek tablosunda takılırsa ya da bir önbellek tablosu bu
//!   sürümün beklediği sütunlardan ya da silme tetikleyicisinden yoksunsa önbellek boşaltılıp
//!   yeniden kurulur (şarkılar arka planda yeniden analiz edilir). Klasörlere ve
//!   şarkılara hiçbir koşulda dokunulmaz; göç tutmazsa dosya olduğu gibi kalır.
//! - Analiz sonucunun hesabı değişirse şema değil o parçanın sürümü artırılır
//!   (`analysis::cache::VERSIONS`).
//! - Dosya daha yeni bir Lyraska sürümünce oluşturulmuşsa açılmaz (eski sürüm yeni
//!   şemayı bozabilir); kullanıcıya programı güncellemesi söylenir.

use rusqlite::{Connection, TransactionBehavior};
use thiserror::Error;

/// 1: klasörler, şarkılar, analiz önbelleği; şarkı silinince analizi de silinir.
const V1: &str = "
CREATE TABLE IF NOT EXISTS folders (
    id   INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS tracks (
    id            INTEGER PRIMARY KEY,
    folder_id     INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
    path          TEXT NOT NULL UNIQUE,
    file_name     TEXT NOT NULL,
    title         TEXT,
    artist        TEXT,
    album         TEXT,
    album_artist  TEXT,
    track_number  INTEGER,
    disc_number   INTEGER,
    duration_secs REAL,
    codec         TEXT NOT NULL,
    sample_rate   INTEGER NOT NULL,
    channels      INTEGER NOT NULL,
    file_size     INTEGER NOT NULL,
    modified      INTEGER NOT NULL,
    sort_key      TEXT NOT NULL,
    search        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS tracks_folder ON tracks(folder_id);
CREATE INDEX IF NOT EXISTS tracks_sort ON tracks(sort_key);
CREATE TABLE IF NOT EXISTS analyses (
    path      TEXT PRIMARY KEY,
    file_size INTEGER NOT NULL,
    modified  INTEGER NOT NULL,
    version   INTEGER NOT NULL,
    frames    INTEGER NOT NULL,
    bpm       REAL,
    levels    BLOB NOT NULL,
    meters    BLOB NOT NULL,
    onset     BLOB NOT NULL,
    beats     TEXT,
    song_map  TEXT
);
CREATE TRIGGER IF NOT EXISTS analyses_follow_tracks AFTER DELETE ON tracks
BEGIN DELETE FROM analyses WHERE path = old.path; END;
";

/// 2: analize ses yüksekliği (EBU R128, LUFS) ve gerçek tepe (dBTP).
const V2: &str = "
ALTER TABLE analyses ADD COLUMN loudness_lufs REAL;
ALTER TABLE analyses ADD COLUMN true_peak_dbtp REAL;
";

/// 3: analize bas tepeleri (bas düğmesinin şarkının tepesini ne kadar yükselttiği; JSON).
const V3: &str = "
ALTER TABLE analyses ADD COLUMN bass_peaks TEXT;
";

/// 4: şarkıların etiket okuma sürümü ([`crate::library::db::TAGS_VERSION`]). Eski tip (ID3v1)
/// etiketler Türkçe harflerle okunmaya başladı: etiketi eksik ya da harfleri bozuk görünen
/// (Ş, Ğ, İ yerine Þ, Ð, Ý) MP3'ler bir sonraki taramada yeniden okunur; diğerleri ve analiz
/// önbelleği olduğu gibi kalır.
const V4: &str = "
ALTER TABLE tracks ADD COLUMN tags_version INTEGER NOT NULL DEFAULT 1;
UPDATE tracks SET tags_version = 0
 WHERE lower(path) LIKE '%.mp3'
   AND (title IS NULL OR artist IS NULL OR album IS NULL
        OR title GLOB '*[ÐÝÞðýþ]*' OR artist GLOB '*[ÐÝÞðýþ]*'
        OR album GLOB '*[ÐÝÞðýþ]*' OR album_artist GLOB '*[ÐÝÞðýþ]*');
";

/// 5: analiz parçalarının ayrı sürümleri ([`crate::analysis::cache::VERSIONS`]) ve şarkının
/// örnekleme hızı (ritim saklanan karelerden yeniden hesaplanırken vuruş gecikmesi için).
/// Eski tek sürümlü kayıtlar parçalara çevrilir; o sürümde geçerli olan parça geçerli kalır:
/// kareler ve ritim sürüm 2'den, ses yüksekliği 3'ten, bas tepeleri (27 dB'ye kadar) 5'ten
/// beri değişmedi. Böylece bu göç hiçbir şarkıyı yeniden analiz ettirmez.
const V5: &str = "
ALTER TABLE analyses ADD COLUMN spectrum_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE analyses ADD COLUMN rhythm_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE analyses ADD COLUMN loudness_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE analyses ADD COLUMN bass_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE analyses ADD COLUMN sample_rate INTEGER;
UPDATE analyses SET
    spectrum_version = CASE WHEN version >= 2 THEN 1 ELSE 0 END,
    rhythm_version = CASE WHEN version >= 2 THEN 1 ELSE 0 END,
    loudness_version = CASE WHEN version >= 3 THEN 1 ELSE 0 END,
    bass_version = CASE WHEN version >= 5 THEN 1 ELSE 0 END,
    sample_rate = (SELECT t.sample_rate FROM tracks t WHERE t.path = analyses.path);
";

/// 6: analizi kütüphaneden çıkan şarkıyla birlikte silen tetikleyici. 0.0.20–0.0.21'in
/// dosyalarında yoktu ve 0.0.26–0.0.34'ün göçü (sürümü 1 olan dosyada 1. adımı atladığı için)
/// kurmamıştı: çıkarılan şarkıların analizi dosyada kalıyordu. Yalnızca eksikse kurulur.
const V6: &str = "
CREATE TRIGGER IF NOT EXISTS analyses_follow_tracks AFTER DELETE ON tracks
BEGIN DELETE FROM analyses WHERE path = old.path; END;
";

/// 7: ton analizi ([`crate::analysis::key`]): saniye başına kroma (sıkıştırılmış), tahmin
/// (JSON), kütüphane listesi için Camelot kodu (güveni yeterliyse) ve parçanın sürümü. Eski
/// kayıtlarda ton yoktur (sürüm 0): kütüphane arka planda bir kez çözülür; spektrum ve ritim
/// yeniden hesaplanmaz.
const V7: &str = "
ALTER TABLE analyses ADD COLUMN chroma BLOB;
ALTER TABLE analyses ADD COLUMN musical_key TEXT;
ALTER TABLE analyses ADD COLUMN camelot TEXT;
ALTER TABLE analyses ADD COLUMN key_version INTEGER NOT NULL DEFAULT 0;
";

/// 8: kullanıcının çalma listeleri. Şarkılar yoluyla tutulur (kimlikle değil): disk bir süre
/// takılı değilken şarkı kütüphaneden çıksa da listede kalır, geri gelince yine çalar. Liste
/// silinince şarkı sırası da silinir; kapak dosyası `kapaklar/` altında (bkz. `library::covers`).
/// Kimlik yeniden kullanılmaz (AUTOINCREMENT): silinen listenin kapağı yeni listeye geçmesin.
const V8: &str = "
CREATE TABLE IF NOT EXISTS playlists (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    created  INTEGER NOT NULL,
    modified INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS playlist_entries (
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    path        TEXT NOT NULL,
    PRIMARY KEY (playlist_id, position)
);
";

/// 9: söz modelinin emisyonları ([`crate::analysis::lyrics_cache`]): yalnızca sese bağlı, söz
/// düzeltilince model yeniden çalışmasın. Anahtar yol + damga + modelin SHA-256'sı + hesap sürümü;
/// `columns` sütun 1'den başlayarak sütunların harfleri (ayırıcı boşluk), `model_letters` modelin
/// bütün harfleri, `data` sıkıştırılmış f16.
/// Şarkı kütüphaneden çıkınca kaydı da silinir.
const V9: &str = "
CREATE TABLE IF NOT EXISTS lyrics_emissions (
    path          TEXT PRIMARY KEY,
    file_size     INTEGER NOT NULL,
    modified      INTEGER NOT NULL,
    model_sha256  TEXT NOT NULL,
    version       INTEGER NOT NULL,
    frames        INTEGER NOT NULL,
    frame_secs    REAL NOT NULL,
    columns       TEXT NOT NULL,
    model_letters TEXT NOT NULL,
    data          BLOB NOT NULL
);
CREATE TRIGGER IF NOT EXISTS lyrics_emissions_follow_tracks AFTER DELETE ON tracks
BEGIN DELETE FROM lyrics_emissions WHERE path = old.path; END;
";

/// 10: otomatik zamanlanan sözler ([`crate::analysis::lyrics_job`]): şarkı başına son metnin
/// hizalaması (JSON). Anahtar yol + damga + modelin SHA-256'sı + hesap sürümü + metnin SHA-256'sı.
/// Şarkı kütüphaneden çıkınca kaydı da silinir.
const V10: &str = "
CREATE TABLE IF NOT EXISTS lyrics_alignments (
    path         TEXT PRIMARY KEY,
    file_size    INTEGER NOT NULL,
    modified     INTEGER NOT NULL,
    model_sha256 TEXT NOT NULL,
    version      INTEGER NOT NULL,
    text_sha256  TEXT NOT NULL,
    result       TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS lyrics_alignments_follow_tracks AFTER DELETE ON tracks
BEGIN DELETE FROM lyrics_alignments WHERE path = old.path; END;
";

/// 11: çok kanallı şarkıların ses yüksekliği yeniden ölçülür. Kanal ağırlıkları artık kanalın
/// yerinden gelir (BS.1770-5, `audio::loudness::channel_weights`); eskiden kanal sayısından
/// veriliyordu ve 5.0'da çevre kanalları 1,0 sayılıyordu (EBU Tech 3341 durum 6: −23,39 LUFS).
/// Tek ve iki kanallı seste ağırlıklar aynı kaldı (tek kanal 2,0; iki kanal 1,0 ve 1,0): onların
/// kaydı geçerlidir. Bu yüzden parçanın sürümü (`analysis::cache::VERSIONS.loudness`) artırılmadı
/// (bütün kütüphane yeniden çözülürdü); yalnızca kütüphanede ikiden çok kanallı görünen şarkıların
/// ses yüksekliği sürümü 0 yapılır, arka plan analizi yalnızca onları yeniden çözer (kareler, ritim,
/// bas, ton yeniden hesaplanmaz). Çok kanallıların bir kısmında da sonuç aynıdır (5.1 0x3F ve 0x60F,
/// L R C); kanal düzeni önbellekte tutulmadığı için ayırt edilemez, hepsi bir kez yeniden ölçülür. Bilinen sınır: kütüphanede olmayan çok kanallı bir dosyanın eski
/// kaydı (kanal sayısı önbellekte tutulmaz) eski ağırlıkla kalır, dosya değişince yenilenir.
const V11: &str = "
UPDATE analyses SET loudness_version = 0
 WHERE loudness_version != 0
   AND path IN (SELECT path FROM tracks WHERE channels > 2);
";

/// 12: ritim modelinin ([`crate::analysis::rhythm_net`]) vuruş ve ölçü başları (JSON) ve parçanın
/// sürümü. Eski kayıtlarda yoktur (sürüm 0): model kurulumdaysa kütüphane arka planda bir kez
/// çözülür, kareler yeniden hesaplanmaz; model yoksa bu parça beklenmez.
const V12: &str = "
ALTER TABLE analyses ADD COLUMN net_beats TEXT;
ALTER TABLE analyses ADD COLUMN net_version INTEGER NOT NULL DEFAULT 0;
";

/// 13: 6.1 ve 7.1 kanallı ALAC şarkıların ses yüksekliği yeniden ölçülür. symphonia bu iki düzende
/// bazı kanalları yanlış yere yazıyordu (`audio::decode::alac_channel_fix`); kanal ağırlığı yerden
/// geldiği için ölçüm etkilenmişti. Öbür parçalar (kareler, ritim, bas, ton) kanalları yere bakmadan
/// karıştırır, değişmez. V11 gibi yalnızca bu şarkıların ses yüksekliği sürümü 0 yapılır; V11'deki sınır
/// burada da geçerli: kütüphanede olmayan böyle bir dosyanın eski kaydı dosya değişene kadar kalır.
const V13: &str = "
UPDATE analyses SET loudness_version = 0
 WHERE loudness_version != 0
   AND path IN (SELECT path FROM tracks WHERE codec = 'alac' AND channels IN (7, 8));
";

/// 14: Matroska/WebM şarkıların etiketi yeniden okunur. Artık Segment başlığı (etiket yoksa şarkı
/// adı) okunuyor ve Opus'un sondaki dolgusu süreden çıkarılıyor (`audio::decode`, `audio::matroska`).
/// Hangi `.opus`'un aslında Matroska olduğu (elle yeniden adlandırılmış yt-dlp dosyaları) veritabanından
/// anlaşılmaz; bu yüzden tüm `.opus` dosyaları da bir kez yeniden okunur (yalnızca etiket; analiz
/// önbelleği ve öbür şarkılar olduğu gibi kalır). [`crate::library::db::TAGS_VERSION`] artırılmaz:
/// yeni okunan kayıtlar zaten güncel kuralla yazılır, bütün kütüphane yeniden okunmasın.
const V14: &str = "
UPDATE tracks SET tags_version = 0
 WHERE lower(path) LIKE '%.webm' OR lower(path) LIKE '%.mka'
    OR lower(path) LIKE '%.mkv' OR lower(path) LIKE '%.opus';
";

/// 15: dinleme günlüğü ([`crate::library::listening`]). Önbellek değil, kullanıcının verisi:
/// bozulan analiz önbelleğiyle birlikte boşaltılmaz (`CACHE_OBJECTS`'te yok). Şarkılar yoluyla
/// tutulur, `tracks` tablosuna bağlanmaz (çalma listeleriyle aynı kural, bkz. V8): şarkı kütüphaneden
/// çıksa da geçmişi durur, disk geri takılınca sürer; dosya taşınır ya da adı değişirse eski yolun
/// geçmişi sahipsiz kalır (seçici yalnızca `tracks`'te bulunan yolları kullanır). Yol her kayıtta
/// yinelenmesin diye `play_tracks`'te bir kez durur (yılda < 1 MB hedefi); `plays` yalnızca küçük
/// tamsayılar taşır. `play_tracks.path` için dizin yoktur (ikinci yol kopyası dosyayı ~%40
/// şişirirdi): yazma tek iş parçacığında ve nadirdir (şarkı başına bir kez), birkaç bin satırı
/// taramak milisaniyedir. Kodlar `library::listening` içindeki enum'lardır: `end_reason` 1 sonuna kadar,
/// 2 atlandı (Sonraki), 3 geri (Önceki), 4 başka şarkı seçildi, 5 durduruldu, 6 program kapandı,
/// 7 hata, 8 planlı geçişle bitti; `start_reason` 1 seçildi, 2 Sonraki, 3 Önceki, 4 sıra kendiliğinden ilerledi,
/// 5 durmuş şarkı yeniden başladı, 6 Otomatik DJ'in koyduğu şarkı (sonradan, göçsüz eklendi: sütun tamsayı, CHECK
/// yok; okuyan bilinmeyen kodu sayar, atlamaz); `source` 1 sıralı, 2 karışık, 3 tek şarkı (NULL: bilinmiyor).
/// `tz_offset` yerel saatin UTC'den farkı (dakika; kayıt anının kuralıyla, yaz saati dahil).
/// `feedback` açık beğen (1) / beğenme (-1); NULL: hiç sorulmadı. Dock'taki beğen / beğenme düğmeleri
/// yazar; 0: geri alındı (şarkının önceki beğenisini siler).
const V15: &str = "
CREATE TABLE IF NOT EXISTS play_tracks (
    id   INTEGER PRIMARY KEY,
    path TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS plays (
    id           INTEGER PRIMARY KEY,
    track        INTEGER NOT NULL REFERENCES play_tracks(id),
    prev_track   INTEGER REFERENCES play_tracks(id),
    started_at   INTEGER NOT NULL,
    tz_offset    INTEGER NOT NULL,
    duration_ms  INTEGER,
    heard_ms     INTEGER NOT NULL,
    end_reason   INTEGER NOT NULL,
    start_reason INTEGER NOT NULL,
    source       INTEGER,
    sought       INTEGER NOT NULL DEFAULT 0,
    feedback     INTEGER
);
";

/// 16: şarkının türü ve yılı (etiketten; [`crate::audio::tag_meta`]). `genre` temizlenmiş, ";" ile ayrılmış
/// türler ("Pop; Rock"), `year` dört haneli yıl; etiket yoksa NULL. Eski satırlarda boştur:
/// [`crate::library::db::TAGS_VERSION`] 2 olduğundan bir sonraki taramada bütün şarkıların yalnızca
/// etiketleri yeniden okunur (dosyalara ve analiz önbelleğine dokunulmaz).
const V16: &str = "
ALTER TABLE tracks ADD COLUMN genre TEXT;
ALTER TABLE tracks ADD COLUMN year INTEGER;
";

/// 17: çok kanallı FLAC ve PCM CAF şarkıların ses yüksekliği yeniden ölçülür. FLAC'ın kanal maskesi etiketi ve
/// CAF'ın kanal tanımları artık okunuyor (`audio::decode::flac_channel_mask`, `positioned_order`); kanal
/// ağırlığı yerden geldiği için bu dosyaların ölçümü değişebilir (ör. LFE'li 4 kanal). V13 gibi yalnızca bu
/// şarkıların ses yüksekliği sürümü 0 yapılır
/// (CAF'ta yalnızca PCM kodekleri: kanal tanımları yalnızca onlarda okunur, ALAC'ınkiler yok sayılır); kareler, ritim, bas ve ton kanalları yere bakmadan
/// karıştırır, değişmez. Sınır V11'deki gibi: kütüphanede olmayan dosyanın eski kaydı dosya değişene kadar kalır.
const V17: &str = "
UPDATE analyses SET loudness_version = 0
 WHERE loudness_version != 0
   AND path IN (SELECT path FROM tracks
                 WHERE channels > 2
                   AND (codec = 'flac' OR (substr(codec, 1, 4) = 'pcm_' AND lower(path) LIKE '%.caf')));
";

/// 18: Opus şarkıların ses yüksekliği yeniden ölçülür. OpusHead'deki çıkış kazancı artık uygulanıyor
/// (`audio::decode::opus_gain_factor`, RFC 7845 §5.1); kazancı sıfırdan farklı dosyaların ölçümü
/// değişir. Kazancı olmayan dosyada çıktı bit bit aynıdır, ama kazancın hangi dosyada olduğu
/// veritabanından anlaşılmaz; bu yüzden V13 gibi bütün Opus şarkıların ses yüksekliği sürümü 0 yapılır
/// (kodek adı `opus` ya da uzantı `.opus` / `.webm` / `.mka` / `.mkv`: Matroska'da kodek adına
/// güvenilmez, elle yeniden adlandırılmış dosyalar V14'te de böyleydi). Kareler, ritim, bas ve ton
/// kazançtan etkilenmez, değişmez. Sınır V11'deki gibi: kütüphanede olmayan dosyanın eski kaydı
/// dosya değişene kadar kalır.
const V18: &str = "
UPDATE analyses SET loudness_version = 0
 WHERE loudness_version != 0
   AND path IN (SELECT path FROM tracks
                 WHERE codec = 'opus'
                    OR lower(path) LIKE '%.opus' OR lower(path) LIKE '%.webm'
                    OR lower(path) LIKE '%.mka'  OR lower(path) LIKE '%.mkv');
";

/// 19: MP3 şarkıların etiketi yeniden okunur. symphonia CRC'si tutmayan LAME etiketini yok saydığı için bu
/// dosyalar baştan ~25 ms geç ve sondaki dolguyla çözülüyordu; artık gecikme ve dolgu FFmpeg gibi etiketten
/// alınıyor (`audio::gapless::mp3_lame_trim`). Hangi dosyanın etkilendiği veritabanından anlaşılmaz, ama dosyanın
/// başını okumak ucuzdur: yeniden okumada çözücü bunu söyler (`TrackInfo::own_mp3_trim`) ve yalnızca o dosyaların
/// analizi eskitilir, süreleri düzelir (`library::db::Library::apply_changes`). Spektrum sürümü artırılmaz: bütün
/// kütüphane yeniden analiz edilmesin. [`crate::library::db::TAGS_VERSION`] de artırılmaz (V14 gibi). Sınır
/// V11'deki gibi: kütüphanede olmayan dosyanın eski kaydı dosya değişene kadar kalır.
const V19: &str = "
UPDATE tracks SET tags_version = 0 WHERE lower(path) LIKE '%.mp3';
";

/// 20: analiz kaydının çözülen sesinin zaman çizgisi ([`crate::audio::decode::TIMELINE`]). MP3'te symphonia'nın
/// CRC'si tutmayan LAME etiketini atladığı dosyalar baştan kaymış sesten analiz edilmişti; bu kayıtlar artık eski
/// zaman çizgisinde (0) sayılır ve dosya gerçekten etkileniyorsa yeniden analiz edilir (kütüphanede göç 19'un
/// yeniden okuması, dışında [`crate::audio::player`] çalınca). Yeni analiz güncel sürümü (`TIMELINE`) yazar; bu
/// sütun olmadan ileride bir etiket göçü bu dosyaları her seferinde yeniden sildirirdi (yalnızca `timeline`
/// eskiyse eskitiliyor). Var olan kayıtlar 0 alır.
const V20: &str = "
ALTER TABLE analyses ADD COLUMN timeline INTEGER NOT NULL DEFAULT 0;
";

/// 21: "Davul paketi"nin vuruşları ([`crate::analysis::drums`]): şarkı başına bas davul, trampet ve hi-hat vuruşlarının
/// karesi ve gücü (deflate'li ikili), parçanın sürümü ve sonucu (0 tamam, 1 ağ cevap veremedi). Analiz kaydından ayrı
/// tablo: analiz kaydının yeniden yazılması bunu silmez, paket kurulunca öbür parçalar eskimez. Şarkı kütüphaneden
/// çıkınca kaydı da silinir.
const V21: &str = "
CREATE TABLE IF NOT EXISTS drum_hits (
    path      TEXT PRIMARY KEY,
    file_size INTEGER NOT NULL,
    modified  INTEGER NOT NULL,
    version   INTEGER NOT NULL,
    status    INTEGER NOT NULL,
    hits      BLOB NOT NULL
);
CREATE TRIGGER IF NOT EXISTS drum_hits_follow_tracks AFTER DELETE ON tracks
BEGIN DELETE FROM drum_hits WHERE path = old.path; END;
";

/// Sıralı göç adımları (bkz. modül belgesi). Yalnızca sona eklenir.
const MIGRATIONS: &[&str] = &[
    V1, V2, V3, V4, V5, V6, V7, V8, V9, V10, V11, V12, V13, V14, V15, V16, V17, V18, V19, V20, V21,
];

/// Bu sürümün bildiği en yeni şema.
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("Kütüphane veritabanı hatası: {0}")]
    Database(#[from] rusqlite::Error),
    #[error(
        "Kütüphane dosyası Lyraska'nın daha yeni bir sürümüyle oluşturulmuş (şema {found}, \
         bu sürüm en fazla {supported}). Lütfen programı güncelleyin."
    )]
    Newer { found: i64, supported: i64 },
}

/// Göçün sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migrated {
    /// Dosyanın açılıştaki şema sürümü.
    pub from: i64,
    /// Analiz önbelleği şemaya uymadığı için boşaltılıp yeniden kuruldu. Kütüphaneye
    /// dokunulmadı; şarkılar arka planda yeniden analiz edilir.
    pub cache_rebuilt: bool,
}

/// Veritabanını bu sürümün şemasına getirir. Aynı dosyayı aynı anda açan bağlantılar
/// (kütüphane ve önbellek) sırayla bekler; her adım bir kez uygulanır.
pub fn migrate(conn: &mut Connection) -> Result<Migrated, SchemaError> {
    let migrated = apply(conn, MIGRATIONS)?;
    if migrated.from != SCHEMA_VERSION {
        crate::diagnostics::info(&format!(
            "Kütüphane dosyası güncellendi: şema {} → {SCHEMA_VERSION}",
            migrated.from
        ));
    }
    if migrated.cache_rebuilt {
        crate::diagnostics::info(
            "Analiz önbelleği şemaya uymuyordu: boşaltılıp yeniden kuruldu (kütüphaneye \
             dokunulmadı, şarkılar yeniden analiz edilecek)",
        );
    }
    Ok(migrated)
}

fn apply(conn: &mut Connection, steps: &[&str]) -> Result<Migrated, SchemaError> {
    // Yazma kilidi baştan alınır: iki bağlantı aynı anda sürümü okuyup aynı adımı
    // iki kez uygulamaya çalışmaz. Bir hata olursa işlem bütünüyle geri alınır.
    let mut tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = steps.len() as i64;
    if found > supported {
        return Err(SchemaError::Newer { found, supported });
    }
    // Sürüm 1, 1. adımın tamamlandığını garanti etmez (bkz. modül belgesi).
    let start = if found <= 1 {
        0
    } else {
        usize::try_from(found).unwrap_or(0)
    };
    let mut cache_rebuilt = false;
    let attempt = {
        let savepoint = tx.savepoint()?;
        let result = run(&savepoint, &steps[start..]);
        if result.is_ok() {
            savepoint.commit()?;
        }
        // Tutmadıysa `savepoint` bırakılırken adımların yaptığı her şey geri alınır.
        result
    };
    if let Err(error) = attempt {
        if !is_schema_mismatch(&error) {
            return Err(error.into());
        }
        // Bir adım, dosyanın sürümünün söylediği biçimde olmayan bir tabloda takıldı. Takılan
        // önbellekse, önbellek o sürümdeki biçimiyle boş kurulup adımlar yeniden denenir.
        // Kütüphane tablosundaysa yine tutmaz ve işlem geri alınır: dosyaya dokunulmaz.
        rebuild_cache(&tx, &steps[..start])?;
        run(&tx, &steps[start..])?;
        cache_rebuilt = true;
    }
    // Sürüm güncel görünse de önbellek tablosu eksik ya da bir sütunu yoksa yeniden kurulur.
    if !cache_complete(&tx, steps)? {
        rebuild_cache(&tx, steps)?;
        cache_rebuilt = true;
    }
    if found != supported {
        tx.pragma_update(None, "user_version", supported)?;
    }
    tx.commit()?;
    Ok(Migrated {
        from: found,
        cache_rebuilt,
    })
}

fn run(conn: &Connection, steps: &[&str]) -> rusqlite::Result<()> {
    steps.iter().try_for_each(|step| conn.execute_batch(step))
}

/// Hata, şemanın beklenenden farklı olmasından mı ("no such table", "duplicate column name")?
/// Kilit, disk ve bozulma hataları değildir: onlarda önbelleğe dokunulmaz.
fn is_schema_mismatch(error: &rusqlite::Error) -> bool {
    match error {
        rusqlite::Error::SqliteFailure(e, _) | rusqlite::Error::SqlInputError { error: e, .. } => {
            e.extended_code == rusqlite::ffi::SQLITE_ERROR
        }
        _ => false,
    }
}

/// `steps` adımları boş bir bellek veritabanında uygulanmış hali: bir sürümün beklediği biçim.
fn shape_after(steps: &[&str]) -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    run(&conn, steps)?;
    Ok(conn)
}

/// Tablonun sütunları (ad, tür); tablo yoksa boş.
fn columns(conn: &Connection, table: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare("SELECT name, type FROM pragma_table_info(?1)")?;
    let rows = stmt.query_map([table], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Yeniden hesaplanabilir önbellek tabloları ve onları kütüphaneye bağlayan silme tetikleyicileri:
/// analizler ve söz modelinin emisyonları. Kütüphane verisi değildir; şemaya uymazsa boşaltılıp
/// yeniden kurulur.
const CACHE_OBJECTS: &[(&str, &str)] = &[
    ("analyses", "analyses_follow_tracks"),
    ("lyrics_emissions", "lyrics_emissions_follow_tracks"),
    ("lyrics_alignments", "lyrics_alignments_follow_tracks"),
    ("drum_hits", "drum_hits_follow_tracks"),
];

/// Nesne (tablo ya da tetikleyici) var mı?
fn exists(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = ?1)",
        [name],
        |r| r.get(0),
    )
}

/// Önbellek tablolarında `steps`'in kurduğu bütün sütunlar ve tetikleyiciler var mı?
fn cache_complete(conn: &Connection, steps: &[&str]) -> rusqlite::Result<bool> {
    let shape = shape_after(steps)?;
    for &(table, trigger) in CACHE_OBJECTS {
        let expected = columns(&shape, table)?;
        let found = columns(conn, table)?;
        if !expected.iter().all(|column| found.contains(column))
            || (exists(&shape, trigger)? && !exists(conn, trigger)?)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Önbelleği (tablolar ve silme tetikleyicileri) boşaltıp `steps` adımlarının kurduğu biçimde
/// yeniden kurar. Kütüphane tablolarına dokunmaz.
fn rebuild_cache(conn: &Connection, steps: &[&str]) -> rusqlite::Result<()> {
    let shape = shape_after(steps)?;
    for &(table, trigger) in CACHE_OBJECTS {
        let mut stmt = shape.prepare(
            "SELECT sql FROM sqlite_master
             WHERE (tbl_name = ?1 OR name = ?2) AND sql IS NOT NULL
             ORDER BY type != 'table'",
        )?;
        let objects: Vec<String> = stmt
            .query_map([table, trigger], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        conn.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS {trigger}; DROP TABLE IF EXISTS {table};"
        ))?;
        objects.iter().try_for_each(|sql| conn.execute_batch(sql))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(conn: &Connection) -> i64 {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    fn tables(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        stmt.query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    /// Yayımlanmış göç adımlarının SHA-256 özetleri (`MIGRATIONS[i]`'nin metni, sırayla). Bir adım kullanıcıların
    /// dosyasında bir kez çalışır ve sürüm numarası ilerler: sonradan değiştirilen adım eski dosyalarda hiç çalışmaz,
    /// yeni kurulumla eski kurulumun şeması sessizce ayrışır (Faz 0 KAP-04). Bu liste **değiştirilmez**; yeni adımın
    /// özeti yalnızca sona eklenir (test eksik özeti yazar). Düzeltme gerekiyorsa yeni bir adım yazılır.
    const PUBLISHED_MIGRATIONS: &[&str] = &[
        "b474c4b2b8c9742d6d9c330aa21a4b8c643fcec98cbbeda58504afbafe47ff96",
        "5862161e6004f50b32903a13370d0deb952e2d8dcd433758c46838f53df33f3b",
        "1eab37a0a12ed7d77bb84c844bf08989072f30b39b8a93ad79f4087f7757ad2c",
        "aa3fe4b96157ec25ae088f7d3eb0572429fc49e4e2155150d08380b45d530d30",
        "377bdc5bf9239a16ff330834829d608c74d532c5b8dcc960a017e6191b809960",
        "0abb64fc3e04c6f4a42ebb32e90a0de01c716ed9f8fcbd5744b95ddfc97d75f8",
        "15937d75a36d194a234b502046e23247e19662d3c8e3293abe66cc5eb21b6ca0",
        "9e69bd9273d40c869f2d05307294332fb46c34ee1a3ad61a0d90bde782fdb252",
        "ca41595c3b39418b53ab32ddf3ca076bb05a9a638948af960c9a3a09bdeea90d",
        "07922d7eb59aa3d7f2456d24e7ae98371cca093bb8a2c8b04aaf7b3e9cd9be89",
        "78d0375e2ca4c5a54821d0a563ff444be4097cee8bd5f84374673a621e451820",
        "09e349fb90f583c7f36a0fd5a12cce1ee0b84a581cf4849593af3d8f97330a22",
        "2d417fee7643ded3bc69cbde7a9cc84c3a7dfb24170dc947d58959d1856a2067",
        "c5ca8411d8f91c458714476016c5c5b9f19fc6632f322c7d0ed28a7503e2801c",
        "e60f12cefcd6f023a1e76205770e68186a1c217ce3fc37465a63d942591d592f",
        "86bbacf8faebcb306ba6ade78366c0d0885b3cc37b865a9de766adeb94940657",
        "8dc510354515a41302f540ad13ce424840bfb5432e7951ffb9da162c6f7fa0fd",
        "0a2b835753be70cc738e6f4c8e70ac457224ecc14869fba1bf1c8381bb0f875d",
        "1072948d6af737c31ed75eb1c13ffb69ac252773121bf5c648a83097010e632d",
        "ca8015f6c4c307ccffc44c03b86e57ad7eb60ad491c19a9b01e4d3591db8491e",
        "dff35dd9c62c7e3ce7e71afd731460593678f1613bd1fd4b4593172c9f0d2373",
    ];

    /// Satır sonundan bağımsız (Windows'ta CRLF'li çekilen kaynak aynı özeti versin).
    fn sha256_hex(text: &str) -> String {
        use sha2::Digest;
        sha2::Sha256::digest(text.replace("\r\n", "\n").as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn yayimlanmis_goc_adimlari_degismez() {
        for (i, expected) in PUBLISHED_MIGRATIONS.iter().enumerate() {
            let actual = MIGRATIONS.get(i).map(|step| sha256_hex(step));
            assert_eq!(
                actual.as_deref(),
                Some(*expected),
                "V{} yayımlandı, değiştirilemez ve silinemez: düzeltme için yeni bir göç adımı ekleyin",
                i + 1
            );
        }
        let unlisted: Vec<String> = MIGRATIONS[PUBLISHED_MIGRATIONS.len().min(MIGRATIONS.len())..]
            .iter()
            .map(|step| format!("\"{}\",", sha256_hex(step)))
            .collect();
        assert!(
            unlisted.is_empty(),
            "Yeni göç adımı: özetini PUBLISHED_MIGRATIONS'ın sonuna ekleyin:\n{}",
            unlisted.join("\n")
        );
    }

    #[test]
    fn yeni_dosya_en_son_semaya_kurulur() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(version(&conn), SCHEMA_VERSION);
        // V8: çalma listeleri; `sqlite_sequence` listelerin AUTOINCREMENT sayacı (SQLite'ın kendi tablosu).
        // V9: söz modelinin emisyonları. V10: otomatik zamanlanan sözler. V15: dinleme günlüğü. V19: davul vuruşları.
        assert_eq!(
            tables(&conn),
            [
                "analyses",
                "drum_hits",
                "folders",
                "lyrics_alignments",
                "lyrics_emissions",
                "play_tracks",
                "playlist_entries",
                "playlists",
                "plays",
                "sqlite_sequence",
                "tracks"
            ]
        );
    }

    #[test]
    fn surum_yazilmamis_eski_dosya_verisini_korur() {
        // İlk sürümler şemayı (1. adım) kurup `user_version`'ı hep 0 bırakıyordu.
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(V1).unwrap();
        conn.execute("INSERT INTO folders (path) VALUES ('C:/Müzik')", [])
            .unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(version(&conn), SCHEMA_VERSION);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM folders", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn adimlar_sirayla_ve_bir_kez_uygulanir() {
        let steps = [
            V1,
            "ALTER TABLE analyses ADD COLUMN loudness REAL;",
            "CREATE TABLE notes (id INTEGER PRIMARY KEY);",
        ];
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &steps[..1]).unwrap();
        conn.execute("INSERT INTO folders (path) VALUES ('C:/Müzik')", [])
            .unwrap();
        // Program güncellenir: yalnızca yeni adımlar uygulanır, veri yerinde kalır.
        apply(&mut conn, &steps).unwrap();
        assert_eq!(version(&conn), 3);
        conn.execute(
            "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters, \
             onset, loudness) VALUES ('a', 1, 1, 1, 1, x'', x'', x'', -14.0)",
            [],
        )
        .unwrap();
        // Yeniden açmak hiçbir şeyi ikinci kez uygulamaz (ALTER ikinci kez hata verirdi).
        apply(&mut conn, &steps).unwrap();
        assert_eq!(tables(&conn), ["analyses", "folders", "notes", "tracks"]);
    }

    #[test]
    fn etiketi_bozuk_gorunen_mp3ler_yeniden_okunmak_uzere_isaretlenir() {
        // 0.0.32'nin veritabanı (3. adım): ID3v1 etiketleri Latin-1 okunmuştu.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..3]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        let rows = [
            (
                "C:/Müzik/bozuk.mp3",
                Some("Þarký"),
                Some("Sanatçı"),
                Some("Albüm"),
            ),
            ("C:/Müzik/etiketsiz.MP3", None, None, None),
            (
                "C:/Müzik/saglam.mp3",
                Some("Şarkı"),
                Some("Sanatçı"),
                Some("Albüm"),
            ),
            ("C:/Müzik/kayipsiz.flac", None, None, None),
        ];
        for (path, title, artist, album) in rows {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, title, artist, album, codec,
                     sample_rate, channels, file_size, modified, sort_key, search)
                 VALUES (1, ?1, 'ad', ?2, ?3, ?4, 'mp3', 44100, 2, 1, 1, '', '')",
                rusqlite::params![path, title, artist, album],
            )
            .unwrap();
        }
        // Yalnızca bu adım (sonrakiler, ör. 19, MP3'leri de işaretler).
        apply(&mut conn, &MIGRATIONS[..4]).unwrap();
        let mut stmt = conn
            .prepare("SELECT path FROM tracks WHERE tags_version = 0 ORDER BY path")
            .unwrap();
        let stale: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(stale, ["C:/Müzik/bozuk.mp3", "C:/Müzik/etiketsiz.MP3"]);
    }

    #[test]
    fn matroska_sarkilar_yeniden_okunmak_uzere_isaretlenir() {
        // 13. adımın veritabanı: WebM'in Segment başlığı ve Opus dolgusu o zaman okunmuyordu.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..13]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        for path in [
            "C:/Müzik/a.webm",
            "C:/Müzik/b.WEBM",
            "C:/Müzik/c.opus",
            "C:/Müzik/d.mka",
            "C:/Müzik/e.mp3",
            "C:/Müzik/f.flac",
        ] {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, title, codec, sample_rate,
                     channels, file_size, modified, sort_key, search)
                 VALUES (1, ?1, 'ad', 'Şarkı', 'opus', 48000, 2, 1, 1, '', '')",
                rusqlite::params![path],
            )
            .unwrap();
        }
        // Yalnızca bu adım (sonrakiler, ör. 19, MP3'leri de işaretler).
        apply(&mut conn, &MIGRATIONS[..14]).unwrap();
        let mut stmt = conn
            .prepare("SELECT path FROM tracks WHERE tags_version = 0 ORDER BY path")
            .unwrap();
        let stale: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            stale,
            [
                "C:/Müzik/a.webm",
                "C:/Müzik/b.WEBM",
                "C:/Müzik/c.opus",
                "C:/Müzik/d.mka"
            ]
        );
    }

    #[test]
    fn eski_analiz_kayitlari_parca_surumlerine_cevrilir_yeniden_analiz_gerekmez() {
        // 0.0.33'ün veritabanı (4. adım): tek sürümlü analiz kayıtları.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..4]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                 file_size, modified, sort_key, search)
             VALUES (1, 'C:/Müzik/v5.flac', 'v5', 'flac', 48000, 2, 1, 1, '', '')",
            [],
        )
        .unwrap();
        for (path, version) in [
            ("C:/Müzik/v1.flac", 1),
            ("C:/Müzik/v3.flac", 3),
            ("C:/Müzik/v4.flac", 4),
            ("C:/Müzik/v5.flac", 5),
        ] {
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset) VALUES (?1, 1, 1, ?2, 0, x'', x'', x'')",
                rusqlite::params![path, version],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT path, spectrum_version, rhythm_version, loudness_version, bass_version,
                        sample_rate
                 FROM analyses ORDER BY path",
            )
            .unwrap();
        let rows: Vec<(String, i64, i64, i64, i64, Option<i64>)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // Göç, eski kayıtları parçaların ilk sürümüne (1) çevirir; 0: yeniden hesaplanır.
        assert_eq!(
            rows,
            [
                ("C:/Müzik/v1.flac".to_owned(), 0, 0, 0, 0, None),
                ("C:/Müzik/v3.flac".to_owned(), 1, 1, 1, 0, None),
                ("C:/Müzik/v4.flac".to_owned(), 1, 1, 1, 0, None),
                ("C:/Müzik/v5.flac".to_owned(), 1, 1, 1, 1, Some(48_000)),
            ]
        );
    }

    #[test]
    fn cok_kanalli_sarkilarin_ses_yuksekligi_yeniden_olculur() {
        // 10. adımın veritabanı: her şarkının analizi güncel (ses yüksekliği sürüm 1).
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..10]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        for (path, channels) in [("mono", 1), ("stereo", 2), ("lcr", 3), ("5.1", 6)] {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                     file_size, modified, sort_key, search)
                 VALUES (1, ?1, ?1, 'flac', 48000, ?2, 1, 1, '', '')",
                rusqlite::params![path, channels],
            )
            .unwrap();
        }
        // "disarida": kütüphanede değil (kanal sayısı bilinmiyor); "hic": hiç ölçülmemiş.
        for (path, loudness) in [
            ("mono", 1),
            ("stereo", 1),
            ("lcr", 1),
            ("5.1", 1),
            ("disarida", 1),
            ("hic", 0),
        ] {
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', 2, 9, ?2, 1, 1)",
                rusqlite::params![path, loudness],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        assert_eq!(version(&conn), SCHEMA_VERSION);
        let mut stmt = conn
            .prepare(
                "SELECT path, spectrum_version, rhythm_version, loudness_version, bass_version,
                        key_version
                 FROM analyses ORDER BY path",
            )
            .unwrap();
        let rows: Vec<(String, i64, i64, i64, i64, i64)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // Yalnızca ikiden çok kanallıların ses yüksekliği yeniden ölçülür (0); başka parçaya ve
        // tek/iki kanallılara dokunulmaz.
        let row = |path: &str, loudness| (path.to_owned(), 2, 9, loudness, 1, 1);
        assert_eq!(
            rows,
            [
                row("5.1", 0),
                row("disarida", 1),
                row("hic", 0),
                row("lcr", 0),
                row("mono", 1),
                row("stereo", 1),
            ]
        );
    }

    #[test]
    fn alac_6_1_ve_7_1_sarkilarin_ses_yuksekligi_yeniden_olculur() {
        // 12. adımın veritabanı: her şarkının ses yüksekliği güncel (sürüm 1).
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..12]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        let tracks = [
            ("alac-6.1", "alac", 7),
            ("alac-7.1", "alac", 8),
            ("alac-5.1", "alac", 6),
            ("flac-7.1", "flac", 8),
        ];
        for (path, codec, channels) in tracks {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                     file_size, modified, sort_key, search)
                 VALUES (1, ?1, ?1, ?2, 48000, ?3, 1, 1, '', '')",
                rusqlite::params![path, codec, channels],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', 2, 9, 1, 1, 1)",
                rusqlite::params![path],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        let rows: Vec<(String, i64, i64)> = conn
            .prepare("SELECT path, loudness_version, rhythm_version FROM analyses ORDER BY path")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // 7 ve 8 kanallı ALAC yeniden ölçülür (göç 13); 5.1 ALAC'a dokunulmaz. Çok kanallı FLAC'ı göç 17
        // sıfırlar (FLAC maskesi etiketi; kendi testi aşağıda), 13 değil.
        let row = |path: &str, loudness| (path.to_owned(), loudness, 9);
        assert_eq!(
            rows,
            [
                row("alac-5.1", 1),
                row("alac-6.1", 0),
                row("alac-7.1", 0),
                row("flac-7.1", 0)
            ]
        );
    }

    #[test]
    fn cok_kanalli_flac_ve_caf_sarkilarin_ses_yuksekligi_yeniden_olculur() {
        // 16. adımın veritabanı: her şarkının ses yüksekliği güncel (sürüm 1).
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..16]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        let tracks = [
            ("flac-4", "flac", 4),
            ("flac-2", "flac", 2),
            ("wav-6.WAV", "pcm_s16le", 6),
            ("kanal.CAF", "pcm_s16le", 4),
            ("alac-6", "alac", 6),
            ("alac.caf", "alac", 6),
        ];
        for (path, codec, channels) in tracks {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                     file_size, modified, sort_key, search)
                 VALUES (1, ?1, ?1, ?2, 48000, ?3, 1, 1, '', '')",
                rusqlite::params![path, codec, channels],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', 2, 9, 1, 1, 1)",
                rusqlite::params![path],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        let rows: Vec<(String, i64, i64)> = conn
            .prepare("SELECT path, loudness_version, rhythm_version FROM analyses ORDER BY path")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // Yalnızca ikiden çok kanallı FLAC ve PCM CAF yeniden ölçülür; diğerlerine ve öbür parçalara dokunulmaz.
        let row = |path: &str, loudness| (path.to_owned(), loudness, 9);
        assert_eq!(
            rows,
            [
                row("alac-6", 1),
                row("alac.caf", 1),
                row("flac-2", 1),
                row("flac-4", 0),
                row("kanal.CAF", 0),
                row("wav-6.WAV", 1)
            ]
        );
    }

    #[test]
    fn opus_sarkilarin_ses_yuksekligi_yeniden_olculur() {
        // 17. adımın veritabanı: her şarkının ses yüksekliği güncel (sürüm 1).
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..17]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        let tracks = [
            ("a.opus", "opus"),
            ("b.WEBM", "opus"),
            ("c.mka", "vorbis"),
            ("d.ogg", "opus"),
            ("e.mp3", "mp3"),
            ("f.ogg", "vorbis"),
        ];
        for (path, codec) in tracks {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                     file_size, modified, sort_key, search)
                 VALUES (1, ?1, ?1, ?2, 48000, 2, 1, 1, '', '')",
                rusqlite::params![path, codec],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', 2, 9, 1, 1, 1)",
                rusqlite::params![path],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        let rows: Vec<(String, i64, i64)> = conn
            .prepare("SELECT path, loudness_version, rhythm_version FROM analyses ORDER BY path")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // Opus (kodek ya da uzantı) yeniden ölçülür; diğerlerine ve öbür parçalara dokunulmaz.
        let row = |path: &str, loudness| (path.to_owned(), loudness, 9);
        assert_eq!(
            rows,
            [
                row("a.opus", 0),
                row("b.WEBM", 0),
                row("c.mka", 0),
                row("d.ogg", 0),
                row("e.mp3", 1),
                row("f.ogg", 1)
            ]
        );
    }

    #[test]
    fn mp3_sarkilarin_etiketi_yeniden_okunur_analize_dokunulmaz() {
        // 18. adımın veritabanı: etiketler güncel (sürüm 2), analizler güncel.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..18]).unwrap();
        conn.execute("INSERT INTO folders (id, path) VALUES (1, 'C:/Müzik')", [])
            .unwrap();
        for path in ["a.mp3", "b.MP3", "c.flac", "d.mp3.flac", "e.m4a"] {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                     file_size, modified, sort_key, search, tags_version)
                 VALUES (1, ?1, ?1, 'mp3', 44100, 2, 1, 1, '', '', 2)",
                [path],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                     key_version)
                 VALUES (?1, 1, 1, 6, 0, x'', x'', x'', 2, 10, 1, 1, 1)",
                [path],
            )
            .unwrap();
        }
        migrate(&mut conn).unwrap();
        let rows: Vec<(String, i64, i64)> = conn
            .prepare(
                "SELECT t.path, t.tags_version, a.spectrum_version FROM tracks t
                 JOIN analyses a ON a.path = t.path ORDER BY t.path",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        // Yalnızca .mp3 uzantılılar yeniden okunur; analizi eskitmek yeniden okumanın işi (çözücü söyler).
        let row = |path: &str, tags| (path.to_owned(), tags, 2);
        assert_eq!(
            rows,
            [
                row("a.mp3", 0),
                row("b.MP3", 0),
                row("c.flac", 2),
                row("d.mp3.flac", 2),
                row("e.m4a", 2)
            ]
        );
    }

    /// 0.0.5–0.0.25'in kütüphane şeması (`library/db.rs`, `SCHEMA`), değiştirilmeden alındı.
    /// Bu sürümler veritabanını her açılışta bunu çalıştırıp `user_version`'a 1 yazardı.
    const LEGACY_LIBRARY: &str = "
CREATE TABLE IF NOT EXISTS folders (
    id   INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS tracks (
    id            INTEGER PRIMARY KEY,
    folder_id     INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
    path          TEXT NOT NULL UNIQUE,
    file_name     TEXT NOT NULL,
    title         TEXT,
    artist        TEXT,
    album         TEXT,
    album_artist  TEXT,
    track_number  INTEGER,
    disc_number   INTEGER,
    duration_secs REAL,
    codec         TEXT NOT NULL,
    sample_rate   INTEGER NOT NULL,
    channels      INTEGER NOT NULL,
    file_size     INTEGER NOT NULL,
    modified      INTEGER NOT NULL,
    sort_key      TEXT NOT NULL,
    search        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS tracks_folder ON tracks(folder_id);
CREATE INDEX IF NOT EXISTS tracks_sort ON tracks(sort_key);
";

    /// 0.0.20–0.0.25'in analiz önbelleği şeması (`analysis/cache.rs`, `SCHEMA`), değiştirilmeden.
    const LEGACY_CACHE: &str = "
CREATE TABLE IF NOT EXISTS analyses (
    path      TEXT PRIMARY KEY,
    file_size INTEGER NOT NULL,
    modified  INTEGER NOT NULL,
    version   INTEGER NOT NULL,
    frames    INTEGER NOT NULL,
    bpm       REAL,
    levels    BLOB NOT NULL,
    meters    BLOB NOT NULL,
    onset     BLOB NOT NULL,
    beats     TEXT,
    song_map  TEXT
);
";

    /// 0.0.22–0.0.25'in eklediği silme tetikleyicisi (`library/db.rs`), değiştirilmeden.
    const LEGACY_TRIGGER: &str =
        "CREATE TRIGGER IF NOT EXISTS analyses_follow_tracks AFTER DELETE ON tracks
             BEGIN DELETE FROM analyses WHERE path = old.path; END;";

    /// 0.0.5–0.0.25'in açılışı: `Library::init` (0.0.20'den sonra önbellek tablosu, 0.0.22'den
    /// sonra tetikleyici) ve sabit `user_version = 1`.
    fn open_like_legacy(conn: &Connection, cache: bool, trigger: bool) {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;",
        )
        .unwrap();
        conn.execute_batch(LEGACY_LIBRARY).unwrap();
        if cache {
            conn.execute_batch(LEGACY_CACHE).unwrap();
        }
        if trigger {
            conn.execute_batch(LEGACY_TRIGGER).unwrap();
        }
        conn.pragma_update(None, "user_version", 1).unwrap();
    }

    /// Şemanın özeti: nesneler (tür, ad, tablo) ve tabloların sütunları (ad, tür, NOT NULL,
    /// varsayılan, birincil anahtar). İki dosya aynı özeti veriyorsa aynı sorguları kaldırır.
    fn shape(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare(
                "SELECT type, name, tbl_name FROM sqlite_master
                 WHERE name NOT LIKE 'sqlite%' ORDER BY type, name",
            )
            .unwrap();
        let objects: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut out = Vec::new();
        for (kind, name, table) in objects {
            out.push(format!("{kind} {name} ({table})"));
            if kind == "table" {
                let mut columns = conn
                    .prepare(
                        "SELECT name, type, \"notnull\", dflt_value, pk
                         FROM pragma_table_info(?1) ORDER BY name",
                    )
                    .unwrap();
                let rows = columns
                    .query_map([&name], |r| {
                        Ok(format!(
                            "  {} {} notnull={} default={:?} pk={}",
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            r.get::<_, i64>(4)?,
                        ))
                    })
                    .unwrap();
                out.extend(rows.map(Result::unwrap));
            }
        }
        out
    }

    /// Lyraska'nın bugüne kadar bıraktığı her tür dosya (hangi sürümlerin bıraktığıyla).
    fn every_past_file() -> Vec<(String, Connection)> {
        let mut files = Vec::new();
        let legacy = |cache, trigger| {
            let conn = Connection::open_in_memory().unwrap();
            open_like_legacy(&conn, cache, trigger);
            conn
        };
        files.push(("0.0.5–0.0.19".to_owned(), legacy(false, false)));
        files.push(("0.0.20–0.0.21".to_owned(), legacy(true, false)));
        files.push(("0.0.22–0.0.25".to_owned(), legacy(true, true)));
        // 0.0.26'dan beri sıralı göçler: n adımlık şema.
        for n in 1..=MIGRATIONS.len() {
            let mut conn = Connection::open_in_memory().unwrap();
            apply(&mut conn, &MIGRATIONS[..n]).unwrap();
            files.push((format!("şema {n}"), conn));
        }
        // 0.0.20–0.0.21'in dosyası, 1. adımı atlayan eski göçle (0.0.28–0.0.34) güncellenmiş:
        // analizler yerinde ama silme tetikleyicisi hiç kurulmamış.
        for n in 2..=5 {
            let conn = legacy(true, false);
            for step in &MIGRATIONS[1..n] {
                conn.execute_batch(step).unwrap();
            }
            conn.pragma_update(None, "user_version", n as i64).unwrap();
            files.push((format!("0.0.20–0.0.21 → şema {n}"), conn));
        }
        files
    }

    #[test]
    fn her_eski_dosya_yeni_kurulumla_ayni_semaya_ulasir() {
        let mut fresh = Connection::open_in_memory().unwrap();
        migrate(&mut fresh).unwrap();
        let expected = shape(&fresh);
        for (name, mut conn) in every_past_file() {
            let migrated = match migrate(&mut conn) {
                Ok(migrated) => migrated,
                Err(error) => panic!("{name}: {error}"),
            };
            assert_eq!(version(&conn), SCHEMA_VERSION, "{name}");
            assert_eq!(shape(&conn), expected, "{name}");
            // Olağan yükseltme analizleri asla silmez (büyük kütüphanede saatlerce sürerdi).
            assert!(!migrated.cache_rebuilt, "{name}");
        }
    }

    fn add_track(conn: &Connection, path: &str) {
        conn.execute(
            "INSERT OR IGNORE INTO folders (id, path) VALUES (1, 'C:/Müzik')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tracks (folder_id, path, file_name, codec, sample_rate, channels,
                 file_size, modified, sort_key, search)
             VALUES (1, ?1, 'ad', 'flac', 44100, 2, 1, 1, '', '')",
            [path],
        )
        .unwrap();
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn analiz_tablosu_kayipsa_kutuphane_acilir_onbellek_yeniden_kurulur() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        let expected = shape(&conn);
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute_batch("DROP TRIGGER analyses_follow_tracks; DROP TABLE analyses;")
            .unwrap();
        let migrated = migrate(&mut conn).unwrap();
        assert!(migrated.cache_rebuilt);
        assert_eq!(shape(&conn), expected);
        assert_eq!(count(&conn, "tracks"), 1);
    }

    #[test]
    fn adim_onbellekte_takilirsa_onbellek_yeniden_kurulur_sarkilar_kalir() {
        // Şema 2'de olduğu söylenen dosyanın önbelleğinde 3. adımın sütunu zaten var:
        // 3. adım "duplicate column name" ile takılır.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..2]).unwrap();
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute_batch(
            "ALTER TABLE analyses ADD COLUMN bass_peaks TEXT;
             INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                 onset) VALUES ('C:/Müzik/a.flac', 1, 1, 2, 0, x'', x'', x'');",
        )
        .unwrap();
        let migrated = migrate(&mut conn).unwrap();
        assert!(migrated.cache_rebuilt);
        assert_eq!(version(&conn), SCHEMA_VERSION);
        assert_eq!(count(&conn, "tracks"), 1);
        assert_eq!(count(&conn, "analyses"), 0);
        let mut fresh = Connection::open_in_memory().unwrap();
        migrate(&mut fresh).unwrap();
        assert_eq!(shape(&conn), shape(&fresh));
    }

    #[test]
    fn kutuphane_tablosunda_takilirsa_dosyaya_dokunulmaz() {
        // Şarkı tablosunda 4. adımın sütunu zaten var: önbelleği yeniden kurmak da çözmez.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..3]).unwrap();
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute_batch(
            "ALTER TABLE tracks ADD COLUMN tags_version INTEGER NOT NULL DEFAULT 1;
             INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                 onset) VALUES ('C:/Müzik/a.flac', 1, 1, 3, 0, x'', x'', x'');",
        )
        .unwrap();
        let before = shape(&conn);
        let error = migrate(&mut conn).unwrap_err();
        assert!(error.to_string().contains("duplicate column"), "{error}");
        // Hiçbir şey değişmedi: sürüm, şema, şarkı ve analiz yerinde.
        assert_eq!(version(&conn), 3);
        assert_eq!(shape(&conn), before);
        assert_eq!(count(&conn, "tracks"), 1);
        assert_eq!(count(&conn, "analyses"), 1);
    }

    #[test]
    fn yalnizca_sema_hatasi_onbellegi_yeniden_kurdurur() {
        let failure = |code| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
        assert!(is_schema_mismatch(&failure(rusqlite::ffi::SQLITE_ERROR)));
        // Hatanın yeri bilinen SQL hatası da (rusqlite bunu ayrı türde döndürebilir).
        assert!(is_schema_mismatch(&rusqlite::Error::SqlInputError {
            error: rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
            msg: "no such table: analyses".to_owned(),
            sql: "ALTER TABLE analyses ADD COLUMN x".to_owned(),
            offset: 12,
        }));
        // Kilit, disk ve bozulma: analizler silinmez, hata kullanıcıya gösterilir.
        for code in [
            rusqlite::ffi::SQLITE_BUSY,
            rusqlite::ffi::SQLITE_LOCKED,
            rusqlite::ffi::SQLITE_FULL,
            rusqlite::ffi::SQLITE_IOERR,
            rusqlite::ffi::SQLITE_CORRUPT,
            rusqlite::ffi::SQLITE_READONLY,
        ] {
            assert!(!is_schema_mismatch(&failure(code)), "{code}");
        }
    }

    /// 0.0.19'un yazdığı gibi bir kütüphane dosyası: bir klasör, iki şarkı, analiz tablosu yok.
    fn write_legacy_library(path: &std::path::Path, cache: bool, trigger: bool) {
        let conn = Connection::open(path).unwrap();
        open_like_legacy(&conn, cache, trigger);
        conn.execute("INSERT INTO folders (path) VALUES ('C:/Müzik')", [])
            .unwrap();
        // 0.0.19'un `apply_changes`'indeki sütunlar.
        for (path, title, artist, size) in [
            (
                "C:/Müzik/gece.flac",
                "Gece Yarısı",
                "Işıl Ağaoğlu",
                41_234_567_i64,
            ),
            ("C:/Müzik/şafak.mp3", "Şafak", "Çağrı Öztürk", 9_876_543),
        ] {
            conn.execute(
                "INSERT INTO tracks (folder_id, path, file_name, title, artist, album, album_artist,
                     track_number, disc_number, duration_secs, codec, sample_rate, channels,
                     file_size, modified, sort_key, search)
                 VALUES (1, ?1, ?2, ?2, ?3, 'Lyra', NULL, 1, NULL, 245.5, 'FLAC', 44100, 2,
                     ?4, 1700000000, ?2, lower(?2 || ' ' || ?3))",
                rusqlite::params![path, title, artist, size],
            )
            .unwrap();
        }
    }

    #[test]
    fn surum_0_0_19_kutuphanesi_veri_kaybetmeden_acilir() {
        // Proje sahibinin 0.0.33'te gördüğü hata: "no such table: analyses".
        let path = crate::audio::test_util::temp_path("library.sqlite3");
        write_legacy_library(&path, false, false);

        // Programın açılışı (lib.rs): önce kütüphane, sonra analiz önbelleği.
        let library = crate::library::db::Library::open(&path).unwrap();
        let cache = crate::analysis::cache::AnalysisCache::open(&path).unwrap();

        let folders: Vec<String> = library
            .folders()
            .unwrap()
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(folders, ["C:/Müzik"]);
        let tracks = library.search("", 100).unwrap();
        let summary: Vec<_> = tracks
            .iter()
            .map(|t| {
                (
                    t.path.as_str(),
                    t.title.as_str(),
                    t.artist.as_deref(),
                    t.duration_secs,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "C:/Müzik/gece.flac",
                    "Gece Yarısı",
                    Some("Işıl Ağaoğlu"),
                    Some(245.5)
                ),
                (
                    "C:/Müzik/şafak.mp3",
                    "Şafak",
                    Some("Çağrı Öztürk"),
                    Some(245.5)
                ),
            ]
        );
        // Analiz önbelleği çalışır: iki şarkı da analiz sırasına girer.
        assert_eq!(cache.pending_library_tracks(10).unwrap().len(), 2);
        // Kütüphaneden çıkan şarkının analizi de silinir (tetikleyici kuruldu).
        cache
            .lock_for_test()
            .execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                     onset) VALUES ('C:/Müzik/gece.flac', 1, 1, 0, 0, x'', x'', x'')",
                [],
            )
            .unwrap();
        library.remove_folder(1).unwrap();
        let left: i64 = cache
            .lock_for_test()
            .query_row("SELECT COUNT(*) FROM analyses", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn surum_0_0_25_kutuphanesinin_analizleri_korunur() {
        // 0.0.23–0.0.25: analizler (sürüm 2) kütüphaneyle aynı dosyada.
        let path = crate::audio::test_util::temp_path("library.sqlite3");
        write_legacy_library(&path, true, true);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute(
                "INSERT INTO analyses (path, file_size, modified, version, frames, bpm, levels,
                     meters, onset, beats, song_map)
                 VALUES ('C:/Müzik/gece.flac', 41234567, 1700000000, 2, 3, 128.0, x'0102',
                     x'0304', x'0506', '{}', '{}')",
                [],
            )
            .unwrap();
        }
        let library = crate::library::db::Library::open(&path).unwrap();
        assert_eq!(library.search("", 100).unwrap().len(), 2);
        drop(library);
        let conn = Connection::open(&path).unwrap();
        let row: (i64, Option<f64>, Vec<u8>, i64) = conn
            .query_row(
                "SELECT frames, bpm, levels, spectrum_version FROM analyses
                 WHERE path = 'C:/Müzik/gece.flac'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        // Kareler geçerli sayılır: şarkı baştan analiz edilmez.
        assert_eq!(row, (3, Some(128.0), vec![1, 2], 1));
    }

    #[test]
    fn daha_yeni_surumun_dosyasi_acilmaz() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        let error = migrate(&mut conn).unwrap_err();
        assert!(matches!(error, SchemaError::Newer { .. }), "{error}");
        assert!(error.to_string().contains("güncelleyin"));
        // Dosyaya dokunulmaz.
        assert_eq!(version(&conn), SCHEMA_VERSION + 1);
    }

    #[test]
    fn ayni_dosyayi_iki_baglanti_birlikte_acabilir() {
        let dir = std::env::temp_dir().join(format!("lyraska-sema-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.sqlite3");
        let _ = std::fs::remove_file(&path);
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let mut conn = Connection::open(&path).unwrap();
                    conn.busy_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                    migrate(&mut conn).unwrap();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let conn = Connection::open(&path).unwrap();
        assert_eq!(version(&conn), SCHEMA_VERSION);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn dinleme_gunlugu_eski_dosyaya_eklenir_kutuphane_ve_analizlere_dokunmaz() {
        // 14. adımın veritabanı: şarkı ve analizi var, günlük tabloları yok.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..14]).unwrap();
        assert!(!exists(&conn, "plays").unwrap());
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute(
            "INSERT INTO analyses (path, file_size, modified, version, frames, levels, meters,
                 onset, spectrum_version, rhythm_version, loudness_version, bass_version,
                 key_version)
             VALUES ('C:/Müzik/a.flac', 1, 1, 6, 0, x'', x'', x'', 2, 9, 1, 1, 1)",
            [],
        )
        .unwrap();
        let migrated = migrate(&mut conn).unwrap();
        assert_eq!(version(&conn), SCHEMA_VERSION);
        assert!(!migrated.cache_rebuilt);
        assert_eq!(count(&conn, "tracks"), 1);
        assert_eq!(count(&conn, "analyses"), 1);
        assert_eq!(count(&conn, "plays"), 0);
        assert_eq!(count(&conn, "play_tracks"), 0);
        // Sütunlar belgelenen gibi.
        let names: Vec<String> = columns(&conn, "plays")
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            names,
            [
                "id",
                "track",
                "prev_track",
                "started_at",
                "tz_offset",
                "duration_ms",
                "heard_ms",
                "end_reason",
                "start_reason",
                "source",
                "sought",
                "feedback"
            ]
        );
    }

    #[test]
    fn dinleme_gunlugu_onbellek_yeniden_kurulurken_silinmez() {
        // Günlük kullanıcının verisidir, önbellek değil: bozulan analiz tablosunun yeniden
        // kurulması geçmişi götürmemeli.
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO play_tracks (id, path) VALUES (1, 'C:/Müzik/a.flac');
             INSERT INTO plays (track, started_at, tz_offset, heard_ms, end_reason, start_reason)
             VALUES (1, 1700000000, 180, 1000, 1, 1);
             DROP TRIGGER analyses_follow_tracks; DROP TABLE analyses;",
        )
        .unwrap();
        let migrated = migrate(&mut conn).unwrap();
        assert!(migrated.cache_rebuilt);
        assert_eq!(count(&conn, "plays"), 1);
        assert_eq!(count(&conn, "play_tracks"), 1);
    }

    #[test]
    fn dinleme_gunlugu_sarki_silinince_silinmez() {
        // Şarkılar yoluyla tutulur ve `tracks`'e bağlı değildir (bkz. 15. adım).
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute_batch(
            "INSERT INTO play_tracks (id, path) VALUES (1, 'C:/Müzik/a.flac');
             INSERT INTO plays (track, started_at, tz_offset, heard_ms, end_reason, start_reason)
             VALUES (1, 1700000000, 180, 1000, 1, 1);
             DELETE FROM tracks;",
        )
        .unwrap();
        assert_eq!(count(&conn, "plays"), 1);
    }

    #[test]
    fn tur_ve_yil_sutunlari_eski_dosyaya_eklenir_ve_veri_korunur() {
        // 15. adımın veritabanı: şarkılar ve dinleme günlüğü var, tür ve yıl yok.
        let mut conn = Connection::open_in_memory().unwrap();
        apply(&mut conn, &MIGRATIONS[..15]).unwrap();
        add_track(&conn, "C:/Müzik/a.flac");
        conn.execute_batch(
            "INSERT INTO play_tracks (id, path) VALUES (1, 'C:/Müzik/a.flac');
             INSERT INTO plays (track, started_at, tz_offset, heard_ms, end_reason, start_reason)
             VALUES (1, 1700000000, 180, 1000, 1, 1);",
        )
        .unwrap();
        assert!(!columns(&conn, "tracks")
            .unwrap()
            .iter()
            .any(|(name, _)| name == "genre" || name == "year"));

        let migrated = migrate(&mut conn).unwrap();
        assert_eq!(migrated.from, 15);
        assert!(!migrated.cache_rebuilt);
        assert_eq!(version(&conn), SCHEMA_VERSION);
        let found = columns(&conn, "tracks").unwrap();
        assert!(found.contains(&("genre".to_owned(), "TEXT".to_owned())));
        assert!(found.contains(&("year".to_owned(), "INTEGER".to_owned())));
        // Eski satır yerinde, tür ve yıl boş; günlüğe dokunulmadı.
        let row: (String, Option<String>, Option<i64>, i64) = conn
            .query_row(
                "SELECT path, genre, year, tags_version FROM tracks",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(row, ("C:/Müzik/a.flac".to_owned(), None, None, 1));
        assert_eq!(count(&conn, "plays"), 1);
    }
}
