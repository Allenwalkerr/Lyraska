//! Yedek dosyasının kabı: tek dosya, içinde adlı girdiler. Her girdi ayrı sıkıştırılır ve SHA-256
//! özetiyle doğrulanır; içindekilerin listesi (manifest) dosyanın **sonundadır**, böylece yazarken
//! büyük girdiler belleğe toplanmaz.
//!
//! ```text
//! "LYRYEDEK" (8) | sürüm u32 | girdi 1 | girdi 2 | … | manifest (JSON) |
//! manifest uzunluğu u64 | manifest SHA-256 (32) | "LYRYEDEK" (8)
//! ```
//!
//! Okurken hiçbir sayıya güvenilmez: manifest boyutu, girdi sayısı, girdi ve toplam boyutu
//! sınırlıdır; girdi adları yalnızca izinli klasörlerdeki düz dosya adıdır (`..`, `/`, `\`, `:`
//! yok); sıkıştırılmış veri bildirilen boyuttan fazlasına açılamaz (zip bombası yok); manifestteki
//! boyutlar dosyayı boşluksuz ve çakışmasız kaplamalıdır.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::BackupError;

const MAGIC: &[u8; 8] = b"LYRYEDEK";
/// Kabın sürümü: yalnızca kabın düzeni değişince artar.
pub const CONTAINER_VERSION: u32 = 1;
const HEADER_LEN: u64 = 8 + 4;
const FOOTER_LEN: u64 = 8 + 32 + 8;
const COMPRESSION_LEVEL: u8 = 6;

/// Manifest en çok bu kadar olabilir (girdi başına ~200 bayt).
pub const MAX_MANIFEST_BYTES: u64 = 32 * 1024 * 1024;
/// En çok girdi (yüz binlerce söz ve kapak dosyası bir kütüphane için bol bol yeter).
pub const MAX_ENTRIES: usize = 100_000;
/// Tek girdinin açılmış en büyük boyutu.
pub const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
/// Bütün girdilerin açılmış toplam boyutu.
pub const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Girdi adının en çok bayt uzunluğu.
const MAX_NAME_BYTES: usize = 200;

/// Yedekte durabilen klasörler: yeniden üretilemeyen kullanıcı verisi.
pub const FOLDERS: [&str; 4] = ["isaretler", "haritalar", "sozler", "kapaklar"];
/// Ayarlar dosyası.
pub const SETTINGS_ENTRY: &str = "ayarlar/settings.json";
/// Kör geçiş testinin sonuçları (`gecis-testi.json`, Roaming). Biçim 2'de eklendi: biçim 1'i
/// okuyan eski program bu adı tanımaz ("geçersiz dosya adı" derdi); bu girdiyi taşıyan yedek biçim
/// 2 diye yazılır ki eski program girdilere bakmadan "daha yeni sürüm" desin ([`required_format`]).
pub const CROSSFADE_TEST_ENTRY: &str = "testler/gecis-testi.json";

/// Girdileri okuyabilen en eski biçim. Yalnızca biçim 1'in girdilerini taşıyan yedek biçim 1
/// yazılır: eski program onu açabilir.
pub fn required_format<'a>(names: impl IntoIterator<Item = &'a str>) -> u32 {
    if names.into_iter().any(|n| n == CROSSFADE_TEST_ENTRY) {
        2
    } else {
        1
    }
}
/// Veritabanındaki kullanıcı verisi (çalma listeleri, dinleme geçmişi).
pub const USER_DATA_ENTRY: &str = "veri/kullanici.json";

/// Manifestteki bir girdi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInfo {
    pub name: String,
    /// Açılmış boyut.
    pub size: u64,
    /// Dosyadaki sıkıştırılmış boyut.
    pub packed: u64,
    /// Açılmış verinin SHA-256'sı (onaltılık).
    pub sha256: String,
}

/// Yedeğin künyesi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// Yedeğin içeriğinin biçim sürümü ([`super::FORMAT_VERSION`]).
    pub format: u32,
    /// Yedeği alan Lyraska'nın veritabanı şeması.
    pub schema: i64,
    /// Yedeği alan Lyraska'nın sürümü.
    pub app_version: String,
    /// Yedeğin alındığı an (Unix saniyesi).
    pub created_at: i64,
    pub entries: Vec<EntryInfo>,
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// Girdi adı geçerli mi? `klasör/dosya` ya da iki sabit tek dosya. Ad hiçbir zaman hedef
/// klasörün dışına çıkaramaz.
pub fn valid_name(name: &str) -> bool {
    if name == SETTINGS_ENTRY || name == USER_DATA_ENTRY || name == CROSSFADE_TEST_ENTRY {
        return true;
    }
    let Some((folder, file)) = name.split_once('/') else {
        return false;
    };
    FOLDERS.contains(&folder) && valid_file_name(file)
}

/// Windows'ta da güvenli düz dosya adı. Baştaki nokta serbesttir (".38 Special" gibi gerçek
/// adlar vardır); `.`, `..`, sondaki nokta ya da boşluk ve Windows'un ayrılmış aygıt adları
/// (CON, NUL, COM1, LPT1… `nul.txt` dahil) değildir.
pub fn valid_file_name(file: &str) -> bool {
    !file.is_empty()
        && file.len() <= MAX_NAME_BYTES
        && file != "."
        && file != ".."
        && !file.ends_with(['.', ' '])
        && !reserved_device_name(file)
        && !file.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
}

/// Windows aygıt adı (uzantı ve büyük/küçük harf fark etmez): bu adlı dosya oluşturulamaz.
fn reserved_device_name(file: &str) -> bool {
    let stem = file
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        })
}

fn read_error(error: io::Error) -> BackupError {
    BackupError::Io(format!("Yedek dosyası okunamadı: {error}"))
}

fn write_error(error: io::Error) -> BackupError {
    BackupError::Io(format!("Yedek yazılamadı: {error}"))
}

/// Yedek dosyasını yazar. Önce `<hedef>.tmp`'ye yazılır, bitince hedefe çevrilir: yarım dosya
/// kalmaz.
pub struct Writer {
    file: File,
    temp: PathBuf,
    dest: PathBuf,
    entries: Vec<EntryInfo>,
    names: HashSet<String>,
    total: u64,
}

impl Writer {
    pub fn create(dest: &Path) -> Result<Self, BackupError> {
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(write_error)?;
        }
        let mut temp_name = dest.as_os_str().to_owned();
        temp_name.push(".tmp");
        let temp = PathBuf::from(temp_name);
        let mut file = File::create(&temp).map_err(write_error)?;
        let header = (|| {
            file.write_all(MAGIC)?;
            file.write_all(&CONTAINER_VERSION.to_le_bytes())
        })();
        let writer = Self {
            file,
            temp,
            dest: dest.to_path_buf(),
            entries: Vec::new(),
            names: HashSet::new(),
            total: 0,
        };
        // Hata olursa `Drop` geçici dosyayı siler.
        header.map_err(write_error)?;
        Ok(writer)
    }

    /// Bir girdi ekler (sıkıştırır, özetini alır).
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<(), BackupError> {
        if !valid_name(name) || !self.names.insert(name.to_lowercase()) {
            return Err(BackupError::Invalid(format!("Geçersiz girdi adı: {name}")));
        }
        let size = data.len() as u64;
        self.total += size;
        if self.entries.len() >= MAX_ENTRIES
            || size > MAX_ENTRY_BYTES
            || self.total > MAX_TOTAL_BYTES
        {
            return Err(BackupError::TooLarge);
        }
        let packed = miniz_oxide::deflate::compress_to_vec(data, COMPRESSION_LEVEL);
        self.file.write_all(&packed).map_err(write_error)?;
        self.entries.push(EntryInfo {
            name: name.to_owned(),
            size,
            packed: packed.len() as u64,
            sha256: sha256_hex(data),
        });
        Ok(())
    }

    /// Manifesti yazıp dosyayı bitirir.
    pub fn finish(
        mut self,
        schema: i64,
        app_version: &str,
        created_at: i64,
    ) -> Result<(), BackupError> {
        let manifest = Manifest {
            format: required_format(self.entries.iter().map(|e| e.name.as_str())),
            schema,
            app_version: app_version.to_owned(),
            created_at,
            entries: std::mem::take(&mut self.entries),
        };
        self.write_footer(&manifest)?;
        std::fs::rename(&self.temp, &self.dest).map_err(write_error)
    }

    fn write_footer(&mut self, manifest: &Manifest) -> Result<(), BackupError> {
        let json = serde_json::to_vec(manifest).map_err(|e| BackupError::Invalid(e.to_string()))?;
        if json.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(BackupError::TooLarge);
        }
        (|| {
            self.file.write_all(&json)?;
            self.file.write_all(&(json.len() as u64).to_le_bytes())?;
            self.file.write_all(&Sha256::digest(&json))?;
            self.file.write_all(MAGIC)?;
            self.file.sync_all()
        })()
        .map_err(write_error)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // `finish` çağrılmadan düşerse (hata) yarım dosya kalmasın; bitmişse zaten yeniden adlanmış
        // olduğundan silinecek bir şey yoktur.
        let _ = std::fs::remove_file(&self.temp);
    }
}

/// Doğrulanmış bir yedek dosyası.
pub struct Reader {
    file: File,
    manifest: Manifest,
    /// Girdilerin dosyadaki başlangıç konumları (manifest sırasıyla).
    offsets: Vec<u64>,
}

impl Reader {
    /// Dosyayı açar; kabı ve manifesti doğrular (girdilerin içi okunmaz).
    pub fn open(path: &Path) -> Result<Self, BackupError> {
        let mut file = File::open(path).map_err(read_error)?;
        let len = file.metadata().map_err(read_error)?.len();
        if len < HEADER_LEN + FOOTER_LEN {
            return Err(BackupError::NotBackup);
        }
        let mut head = [0u8; HEADER_LEN as usize];
        file.read_exact(&mut head).map_err(read_error)?;
        if &head[..8] != MAGIC {
            return Err(BackupError::NotBackup);
        }
        let version = u32::from_le_bytes([head[8], head[9], head[10], head[11]]);
        if version > CONTAINER_VERSION {
            return Err(BackupError::Newer(
                "daha yeni bir Lyraska sürümü".to_owned(),
            ));
        }
        file.seek(SeekFrom::Start(len - FOOTER_LEN))
            .map_err(read_error)?;
        let mut foot = [0u8; FOOTER_LEN as usize];
        file.read_exact(&mut foot).map_err(read_error)?;
        if &foot[40..] != MAGIC {
            return Err(BackupError::Corrupt);
        }
        let mut length = [0u8; 8];
        length.copy_from_slice(&foot[..8]);
        let manifest_len = u64::from_le_bytes(length);
        if manifest_len > MAX_MANIFEST_BYTES || manifest_len > len - HEADER_LEN - FOOTER_LEN {
            return Err(BackupError::Corrupt);
        }
        let manifest_start = len - FOOTER_LEN - manifest_len;
        file.seek(SeekFrom::Start(manifest_start))
            .map_err(read_error)?;
        let mut json = vec![0u8; manifest_len as usize];
        file.read_exact(&mut json).map_err(read_error)?;
        if Sha256::digest(&json).as_slice() != &foot[8..40] {
            return Err(BackupError::Corrupt);
        }
        let manifest: Manifest = serde_json::from_slice(&json).map_err(|_| BackupError::Corrupt)?;
        if manifest.format > super::FORMAT_VERSION {
            return Err(BackupError::Newer(format!(
                "Lyraska {}",
                manifest.app_version
            )));
        }
        let offsets = validate(&manifest, manifest_start)?;
        Ok(Self {
            file,
            manifest,
            offsets,
        })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Girdinin açılmış verisi; boyutu ve özeti manifestle tutmuyorsa hata.
    pub fn read(&mut self, index: usize) -> Result<Vec<u8>, BackupError> {
        let entry = self
            .manifest
            .entries
            .get(index)
            .ok_or(BackupError::Corrupt)?
            .clone();
        self.file
            .seek(SeekFrom::Start(self.offsets[index]))
            .map_err(read_error)?;
        let mut packed = vec![0u8; entry.packed as usize];
        self.file.read_exact(&mut packed).map_err(read_error)?;
        // Sınır bildirilen boyut: bundan fazlasına açılmaya çalışan veri reddedilir.
        let data = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, entry.size as usize)
            .map_err(|_| BackupError::Corrupt)?;
        if data.len() as u64 != entry.size || sha256_hex(&data) != entry.sha256 {
            return Err(BackupError::Corrupt);
        }
        Ok(data)
    }

    /// Adı `name` olan girdiyi okur.
    pub fn read_named(&mut self, name: &str) -> Result<Option<Vec<u8>>, BackupError> {
        match self.manifest.entries.iter().position(|e| e.name == name) {
            Some(index) => self.read(index).map(Some),
            None => Ok(None),
        }
    }
}

/// Manifestin kendi içinde tutarlı olduğunu ve dosyayı boşluksuz kapladığını denetler; girdilerin
/// başlangıç konumlarını döndürür.
fn validate(manifest: &Manifest, manifest_start: u64) -> Result<Vec<u64>, BackupError> {
    if manifest.entries.len() > MAX_ENTRIES {
        return Err(BackupError::TooLarge);
    }
    let mut names = HashSet::new();
    let mut offsets = Vec::with_capacity(manifest.entries.len());
    let (mut at, mut total) = (HEADER_LEN, 0u64);
    for entry in &manifest.entries {
        if !valid_name(&entry.name) || !names.insert(entry.name.to_lowercase()) {
            return Err(BackupError::Invalid(format!(
                "Yedekte geçersiz bir dosya adı var: {}",
                entry.name.chars().take(60).collect::<String>()
            )));
        }
        if entry.size > MAX_ENTRY_BYTES
            || entry.packed > MAX_ENTRY_BYTES + MAX_ENTRY_BYTES / 8 + 1024
        {
            return Err(BackupError::TooLarge);
        }
        total = total.checked_add(entry.size).ok_or(BackupError::TooLarge)?;
        if total > MAX_TOTAL_BYTES {
            return Err(BackupError::TooLarge);
        }
        if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(BackupError::Corrupt);
        }
        offsets.push(at);
        at = at.checked_add(entry.packed).ok_or(BackupError::Corrupt)?;
    }
    if at != manifest_start {
        return Err(BackupError::Corrupt);
    }
    Ok(offsets)
}
