//! Sözü internette arama: LRCLIB (<https://lrclib.net>; ücretsiz, hesapsız, açık söz arşivi).
//!
//! **Programın ağ kodu taşıyan tek dosyası** (proje sahibinin kararı, 7 Kasım 2026; 30 Ekim'deki "program söz
//! indirmez, programa ağ kodu girmez" kararının yerine). Program internete yalnızca kullanıcı Sözler panelinde
//! "Sözü internette ara"ya basınca ve yalnızca LRCLIB'e bağlanır. Giden: sanatçı ve şarkı adı (etiket yoksa
//! dosya adından temizlenmiş arama metni) ve her bağlantının taşıdığı bilgiler (IP adresi, programın sürümünü
//! söyleyen User-Agent). Windows sertifikayı doğrularken sertifikanın iptal edilip edilmediğini sertifika
//! yetkilisine sorabilir. Şarkının süresi gönderilmez, burada eşleşmeyi doğrulamakta kullanılır. Bulunan söz
//! kendiliğinden kaydedilmez: Sözler panelinin taslağına konur, kullanıcı doğruysa "Kaydet"e basar ve söz her
//! zamanki yoldan geçer (`user_lyrics`, sese oturtma). Geri kalan her şey çevrimdışıdır. `check:rules` ağ kodunu
//! yalnızca bu dosyada, bu modülün kullanımını yalnızca `commands.rs`'te (düğmenin komutu) kabul eder.
//!
//! Eşleşme (ölçüm: `docs/arastirma/sozler/lrclib/`): LRCLIB kaydının süresi şarkınınkinden en çok ±5 sn farklı
//! olmalı; süresi en yakın kayıt seçilir, aynı saniyede zamanlı (LRC) kayıt öne alınır. "Enstrümantal"
//! işaretli kayıt seçilmez, ama başka kayıt yoksa kullanıcıya söylenir. Bozuk bir kayıt ötekileri düşürmez.
//!
//! İstek sınırları: yalnızca HTTPS, yönlendirme izlenmez (istek lrclib.net'ten başka yere gidemez), 10 sn'lik
//! toplam süre, yanıt en çok 2 MB, kendini tanıtan User-Agent. Sertifikalar işletim sisteminin deposundan
//! doğrulanır (Windows'ta sistem deposu).
//!
//! Ağ isteği [`search_with`]'e fonksiyon olarak verilir: eşleştirme ve sorgu kurma testlerde hazır JSON'la sınanır,
//! testler ağa çıkmaz.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;

use crate::audio::decode::TrackInfo;

/// LRCLIB'in arama adresi.
pub const SEARCH_URL: &str = "https://lrclib.net/api/search";
/// Bir aramanın (bağlantı, istek, yanıtın tamamı) en uzun süresi.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// Yanıtın en büyük boyutu (bayt). Arama en çok birkaç düzine kayıt döndürür; sözlerle birlikte bile
/// birkaç yüz KB'yi geçmez.
pub const MAX_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;
/// Kaydın süresi şarkınınkinden en çok bu kadar farklı olabilir (saniye).
pub const MATCH_TOLERANCE_SECS: f64 = 5.0;
/// Zamanlı sözler (LRC) yalnızca süre farkı bu kadarsa doğrudan kullanılır (saniye; bkz. [`choose_text`]).
pub const SYNCED_TOLERANCE_SECS: f64 = 2.0;
/// İstekte programı tanıtan ad (LRCLIB istemcilerden bunu ister).
pub const USER_AGENT: &str = concat!(
    "Lyraska/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/lahmacunveayran/Lyraska)"
);

/// Arama hataları. Mesajlar doğrudan kullanıcıya gösterilir.
#[derive(Debug, Error)]
pub enum OnlineLyricsError {
    #[error("İnternete bağlanılamadı: {0}")]
    Network(String),
    #[error("LRCLIB'den gelen yanıt okunamadı: {0}")]
    Response(String),
    #[error("Şarkının süresi okunamadı; doğru sözü seçmek için süre gerekir.")]
    NoDuration,
    #[error("Aranacak bir ad yok: şarkının etiketi de dosya adı da boş.")]
    NoQuery,
}

/// Aramanın sonucu (arayüze gider).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum OnlineLyrics {
    /// Söz bulundu: `text` taslağa konacak metin (`synced`: LRC, satırları zamanlı).
    Found {
        artist: String,
        title: String,
        /// LRCLIB kaydının süresi (saniye).
        duration_secs: f64,
        text: String,
        synced: bool,
    },
    /// Arşivde yalnızca "enstrümantal" (sözsüz) işaretli kayıt var.
    Instrumental { artist: String, title: String },
    /// Süresi tutan kayıt yok.
    NotFound,
}

/// Aranan şarkı: etiketleri, dosya adı (uzantısız) ve süresi.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackQuery {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub file_stem: String,
    pub duration_secs: Option<f64>,
}

impl TrackQuery {
    /// Çözücünün okuduğu bilgiden (dosya adı zaten uzantısız).
    pub fn from_info(info: &TrackInfo) -> Self {
        Self {
            artist: info.artist.clone(),
            title: info.title.clone(),
            file_stem: info.file_name.clone(),
            duration_secs: info.duration_secs,
        }
    }

    /// LRCLIB'in arama parametreleri. Etikette hem sanatçı hem ad varsa `track_name` + `artist_name` (aynı
    /// adlı başka şarkılara karışmaz); yoksa dosya adından temizlenen metin `q` olarak (dosya adı çoğu
    /// zaman "Sanatçı - Şarkı" biçimindedir; ölçümde sanatçısız adlar yanlış eşleşiyordu).
    pub fn params(&self) -> Result<Vec<(&'static str, String)>, OnlineLyricsError> {
        let tag = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        if let (Some(artist), Some(title)) = (tag(&self.artist), tag(&self.title)) {
            return Ok(vec![("track_name", title), ("artist_name", artist)]);
        }
        let cleaned = clean_file_name(&self.file_stem);
        let q = if cleaned.is_empty() {
            tag(&self.title).ok_or(OnlineLyricsError::NoQuery)?
        } else {
            cleaned
        };
        Ok(vec![("q", q)])
    }
}

/// Dosya adından (uzantısız) arama metni; ölçüm betiğinin (`docs/arastirma/sozler/lrclib/lrclib_olc.py`)
/// temizliği: baştaki sıra numarası ("01 - "), parantez içleri ("(Official Video)", "[HD]", "【MV】"),
/// "official / lyrics / video …" sözcükleri ve `_ | ⧸ /` atılır. Betikten farklar: `_` sözcüklerden önce
/// boşluğa çevrilir ("Official_Video" de atılsın); "music" ve "video" yalnızca etiket gibi geçince atılır
/// (parantez içinde ya da "Official Music Video" gibi başka bir gürültü sözcüğünün yanında): "Madonna - Music",
/// "Video Killed the Radio Star" adları kalır; sıra numarası "01. " ve "01 " biçiminde de atılır.
pub fn clean_file_name(stem: &str) -> String {
    let without_number = strip_track_number(stem);
    let without_brackets = strip_brackets(without_number);
    let spaced: String = without_brackets
        .chars()
        .map(|c| {
            if matches!(c, '_' | '|' | '⧸' | '/') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let mut kept = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        if noise(words[i]) == Noise::None {
            kept.push(words[i]);
            i += 1;
            continue;
        }
        // Yan yana gürültü sözcükleri: içlerinde güçlü olan varsa ("Official Music Video") hepsi atılır,
        // yalnızca "music"/"video" ise şarkı adının parçasıdır.
        let end = (i..words.len())
            .find(|&j| noise(words[j]) == Noise::None)
            .unwrap_or(words.len());
        if !words[i..end].iter().any(|w| noise(w) == Noise::Strong) {
            kept.extend_from_slice(&words[i..end]);
        }
        i = end;
    }
    kept.join(" ")
        .trim_matches(|c| c == ' ' || c == '-')
        .to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Noise {
    None,
    /// Tek başına da atılan ("official", "lyrics", "hd" …).
    Strong,
    /// Yalnızca güçlü bir gürültü sözcüğünün yanında atılan ("music", "video").
    Weak,
}

fn noise(word: &str) -> Noise {
    let core = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    match core.as_str() {
        "official" | "lyric" | "lyrics" | "audio" | "hd" | "hq" | "4k" => Noise::Strong,
        "music" | "video" => Noise::Weak,
        _ => Noise::None,
    }
}

/// Baştaki sıra numarası: "12 - ", "12-", "01. ", "1. ", sıfırla başlayan "01 " / "003 ". Sıfırsız sayı ve
/// boşluk ("7 Rings", "99 Luftballons"), tek başına sayı ("1999") ve "2.0" adın parçası sayılıp kalır.
fn strip_track_number(name: &str) -> &str {
    let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = name.len() - rest.len();
    if digits == 0 {
        return name;
    }
    if let Some(after) = rest.trim_start().strip_prefix('-') {
        return after.trim_start();
    }
    if digits <= 3 {
        if let Some(after) = rest.strip_prefix('.') {
            if after.starts_with(char::is_whitespace) {
                return after.trim_start();
            }
        }
    }
    if (2..=3).contains(&digits) && name.starts_with('0') && rest.starts_with(char::is_whitespace) {
        return rest.trim_start();
    }
    name
}

/// `(…)`, `[…]`, `【…】` parçalarını boşlukla değiştirir (iç içe olmayan; kapanmayan açılış kalır).
fn strip_brackets(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len());
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '(' | '[' | '【') {
            if let Some(len) = chars[i + 1..]
                .iter()
                .position(|c| matches!(c, ')' | ']' | '】'))
            {
                out.push(' ');
                i += len + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// LRCLIB'in bir kaydı (yalnızca kullanılan alanlar; eksik, `null` ya da türü yanlış alan boş sayılır).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    pub track_name: String,
    pub artist_name: String,
    pub duration: Option<f64>,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

impl Record {
    /// JSON nesnesinden alan alan okur; nesne değilse `None`.
    fn from_json(value: &serde_json::Value) -> Option<Self> {
        let object = value.as_object()?;
        let text = |key: &str| {
            object
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        };
        Some(Self {
            track_name: text("trackName").unwrap_or_default(),
            artist_name: text("artistName").unwrap_or_default(),
            duration: object.get("duration").and_then(serde_json::Value::as_f64),
            instrumental: object
                .get("instrumental")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            plain_lyrics: text("plainLyrics"),
            synced_lyrics: text("syncedLyrics"),
        })
    }

    fn plain(&self) -> Option<&str> {
        non_empty(self.plain_lyrics.as_deref())
    }
    fn synced(&self) -> Option<&str> {
        non_empty(self.synced_lyrics.as_deref())
    }
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.trim().is_empty())
}

/// Aramanın yanıtını (kayıt dizisi) okur. Kayıtlar tek tek okunur: bozuk bir kayıt (nesne olmayan, alanı
/// `null` ya da türü yanlış) ötekileri düşürmez.
pub fn parse_records(body: &str) -> Result<Vec<Record>, OnlineLyricsError> {
    let values: Vec<serde_json::Value> = serde_json::from_str(body)
        .map_err(|_| OnlineLyricsError::Response("kayıt listesi bekleniyordu".into()))?;
    Ok(values.iter().filter_map(Record::from_json).collect())
}

/// Adaylardan seçilen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick<'a> {
    Found(&'a Record),
    Instrumental(&'a Record),
    NotFound,
}

/// Şarkıya uyan kaydı seçer: süresi en çok [`MATCH_TOLERANCE_SECS`] farklı, sözü olan kayıtlardan süresi en
/// yakını (fark tam saniyeye yuvarlanır; aynı saniyede zamanlı kayıt öne). Sözü olan kayıt yoksa ama süresi
/// tutan "enstrümantal" kayıt varsa onu bildirir.
pub fn pick(records: &[Record], duration_secs: f64) -> Pick<'_> {
    let diff = |r: &Record| r.duration.map(|d| (d - duration_secs).abs());
    let near = || {
        records.iter().filter_map(|r| {
            diff(r)
                .filter(|d| *d <= MATCH_TOLERANCE_SECS)
                .map(|d| (r, d))
        })
    };
    let found = near()
        .filter(|(r, _)| !r.instrumental && (r.plain().is_some() || r.synced().is_some()))
        .min_by(|(a, da), (b, db)| {
            da.round()
                .total_cmp(&db.round())
                .then(a.synced().is_none().cmp(&b.synced().is_none()))
                .then(da.total_cmp(db))
        });
    if let Some((record, _)) = found {
        return Pick::Found(record);
    }
    near()
        .filter(|(r, _)| r.instrumental)
        .min_by(|(_, da), (_, db)| da.total_cmp(db))
        .map_or(Pick::NotFound, |(r, _)| Pick::Instrumental(r))
}

/// Taslağa konacak metin ve zamanlı olup olmadığı.
///
/// - **Söz paketi kuruluysa düz metin:** Lyraska'nın kendi modeli sözü tam bu kayda (kullanıcının dosyasına)
///   oturtur. LRCLIB'in zamanları başka bir kayda (radyo sürümü, klip, farklı baskı) göre olabilir.
/// - **Paket yoksa zamanlı metin, ama yalnızca süre farkı en çok [`SYNCED_TOLERANCE_SECS`] ise:** o zaman büyük
///   olasılıkla aynı kayıttır ve satırlar sahnede doğru anda akar. Fark büyükse (aynı şarkının başka baskısı)
///   satırlar kayardı.
/// - Öteki durumlarda düz metin. Kayıtta düz metin yoksa zamanlı metnin zaman etiketleri atılır; düz metin varsa
///   ama zamanlı yoksa o kullanılır.
pub fn choose_text(record: &Record, duration_secs: f64, package_installed: bool) -> (String, bool) {
    let close = record
        .duration
        .is_some_and(|d| (d - duration_secs).abs() <= SYNCED_TOLERANCE_SECS);
    match (record.plain(), record.synced()) {
        (_, Some(synced)) if !package_installed && close => (synced.to_owned(), true),
        (Some(plain), _) => (plain.to_owned(), false),
        (None, Some(synced)) => (strip_timestamps(synced), false),
        (None, None) => (String::new(), false),
    }
}

/// LRC metninden satır zamanlarını (`[01:23.45]`), kelime zamanlarını (`<01:23.45>`), satır başındaki bölüm
/// etiketlerini (`[Nakarat]`; arkasındaki söz kalır) ve künye satırlarını (`[ar: …]`, tek başına satır) atar.
fn strip_timestamps(lrc: &str) -> String {
    let mut lines = Vec::new();
    'lines: for line in lrc.lines() {
        let mut rest = line.trim_start();
        while let Some(inner) = rest.strip_prefix('[') {
            let Some(end) = inner.find(']') else { break };
            let tag = &inner[..end];
            let after = inner[end + 1..].trim_start();
            if !tag.starts_with(|c: char| c.is_ascii_digit())
                && tag.contains(':')
                && after.is_empty()
            {
                // Künye satırı (sanatçı, albüm, süre …): metnin parçası değil.
                continue 'lines;
            }
            rest = after;
        }
        // Zamanı olan boş satır kıta arası olarak kalır.
        lines.push(strip_word_times(rest));
    }
    lines.join("\n").trim().to_owned()
}

/// Satırdan kelime zamanlarını (`<01:23.45>`) atar; kalan boşlukları teke indirir.
fn strip_word_times(line: &str) -> String {
    let is_time = |tag: &str| {
        tag.starts_with(|c: char| c.is_ascii_digit())
            && tag.contains(':')
            && tag
                .chars()
                .all(|c| c.is_ascii_digit() || c == ':' || c == '.')
    };
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('>') {
            Some(end) if is_time(&tail[..end]) => rest = &tail[end + 1..],
            _ => {
                out.push('<');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Şarkının sözünü arar: sorguyu kurar, `fetch` ile ister (parametreleri alır, yanıtın gövdesini döndürür),
/// uyan kaydı seçer ve taslak metnini hazırlar.
pub fn search_with(
    track: &TrackQuery,
    package_installed: bool,
    fetch: impl FnOnce(&[(&'static str, String)]) -> Result<String, OnlineLyricsError>,
) -> Result<OnlineLyrics, OnlineLyricsError> {
    let duration = track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or(OnlineLyricsError::NoDuration)?;
    let params = track.params()?;
    let records = parse_records(&fetch(&params)?)?;
    Ok(match pick(&records, duration) {
        Pick::Found(record) => {
            let (text, synced) = choose_text(record, duration, package_installed);
            OnlineLyrics::Found {
                artist: record.artist_name.clone(),
                title: record.track_name.clone(),
                duration_secs: record.duration.unwrap_or(duration),
                text,
                synced,
            }
        }
        Pick::Instrumental(record) => OnlineLyrics::Instrumental {
            artist: record.artist_name.clone(),
            title: record.track_name.clone(),
        },
        Pick::NotFound => OnlineLyrics::NotFound,
    })
}

/// Şarkının sözünü LRCLIB'de arar (ağa çıkar; arayüzün iş parçacığında çağrılmaz).
pub fn search(
    track: &TrackQuery,
    package_installed: bool,
) -> Result<OnlineLyrics, OnlineLyricsError> {
    search_with(track, package_installed, fetch_lrclib)
}

/// LRCLIB'e tek GET isteği (bkz. modül belgesi: HTTPS, süre ve boyut sınırı, User-Agent).
fn fetch_lrclib(params: &[(&'static str, String)]) -> Result<String, OnlineLyricsError> {
    let mut request = agent().get(SEARCH_URL);
    for (key, value) in params {
        request = request.query(*key, value);
    }
    let mut response = request.call().map_err(network_error)?;
    check_status(response.status().as_u16())?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_vec()
        .map_err(network_error)?;
    decode_body(body)
}

/// İsteği yapan istemci: yalnızca HTTPS, yönlendirme izlenmez (3xx yanıtı [`check_status`] reddeder; istek
/// lrclib.net'ten başka bir adrese gidemez), 10 sn toplam süre, 4xx/5xx hata sayılır.
fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(TIMEOUT))
        .user_agent(USER_AGENT)
        .http_status_as_error(true)
        .max_redirects(0)
        .tls_config(tls)
        .build()
        .into()
}

/// Yalnızca başarılı (2xx) yanıt kabul edilir; yönlendirme (3xx) izlenmez, hata sayılır.
fn check_status(status: u16) -> Result<(), OnlineLyricsError> {
    match status {
        200..=299 => Ok(()),
        300..=399 => Err(OnlineLyricsError::Network(REDIRECTED.into())),
        _ => Err(OnlineLyricsError::Network(format!(
            "LRCLIB {status} hatası verdi"
        ))),
    }
}

const REDIRECTED: &str = "LRCLIB başka bir adrese yönlendirdi; güvenlik için izlenmedi";

/// Yanıtın gövdesini metne çevirir (UTF-8 değilse yanıt bozuktur, bağlantı sorunu değil).
fn decode_body(body: Vec<u8>) -> Result<String, OnlineLyricsError> {
    String::from_utf8(body).map_err(|_| OnlineLyricsError::Response("metin (UTF-8) değil".into()))
}

/// ureq'in hatasını kullanıcıya gösterilecek Türkçe metne çevirir. ureq'in İngilizce iletisi hiçbir
/// durumda kullanıcıya aktarılmaz (ayrıntı günlüğe de yazılmaz: ağ hatası programın hatası değildir).
fn network_error(error: ureq::Error) -> OnlineLyricsError {
    use ureq::Error as E;
    let network = |text: &str| OnlineLyricsError::Network(text.to_owned());
    let response = |text: &str| OnlineLyricsError::Response(text.to_owned());
    match error {
        E::StatusCode(code) => OnlineLyricsError::Network(format!("LRCLIB {code} hatası verdi")),
        E::Timeout(_) => {
            OnlineLyricsError::Network(format!("{} saniyede yanıt gelmedi", TIMEOUT.as_secs()))
        }
        E::HostNotFound => network("lrclib.net bulunamadı (internet bağlantısı var mı?)"),
        E::ConnectionFailed => network("bağlantı kurulamadı"),
        E::Io(_) => network("bağlantı koptu"),
        E::BodyStalled => network("yanıt yarıda kaldı"),
        E::TooManyRedirects | E::RedirectFailed => network(REDIRECTED),
        E::RequireHttpsOnly(_) | E::TlsRequired => network("güvenli (HTTPS) bağlantı kurulamadı"),
        E::Tls(_) | E::Pem(_) | E::Rustls(_) => network(
            "güvenli bağlantı doğrulanamadı (sertifika sorunu; bilgisayarın saati doğru mu?)",
        ),
        E::InvalidProxyUrl | E::ConnectProxyFailed(_) => {
            network("vekil sunucu (proxy) üzerinden bağlanılamadı")
        }
        E::BadUri(_) | E::Http(_) => network("istek kurulamadı"),
        E::BodyExceedsLimit(_) => OnlineLyricsError::Response(format!(
            "yanıt {} MB'tan büyük",
            MAX_RESPONSE_BYTES / (1024 * 1024)
        )),
        E::LargeResponseHeader(..) | E::Protocol(_) => response("yanıt HTTP kurallarına uymuyor"),
        _ => network("beklenmedik bir ağ sorunu"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// LRCLIB'in gerçek yanıtının biçimi (alanlar ve türler `GET /api/search`'ün döndürdüğü gibi).
    const RESPONSE: &str = r#"[
      {"id": 1, "name": "Şıkır Şıkır", "trackName": "Şıkır Şıkır", "artistName": "Gülben Ergen",
       "albumName": "Kalbimi Koydum", "duration": 226.0, "instrumental": false,
       "plainLyrics": "Uzak", "syncedLyrics": "[00:01.00] Uzak"},
      {"id": 2, "name": "Şıkır Şıkır", "trackName": "Şıkır Şıkır", "artistName": "Gülben Ergen",
       "albumName": "Kalbimi Koydum", "duration": 220.0, "instrumental": false,
       "plainLyrics": "Şıkır şıkır\nYanar yüreğim", "syncedLyrics": "[00:12.30] Şıkır şıkır\n[00:15.80] Yanar yüreğim"},
      {"id": 3, "name": "Şıkır Şıkır (Remix)", "trackName": "Şıkır Şıkır (Remix)", "artistName": "Gülben Ergen",
       "albumName": null, "duration": 219.6, "instrumental": false,
       "plainLyrics": "Remiks", "syncedLyrics": null}
    ]"#;

    fn record(duration: Option<f64>, plain: Option<&str>, synced: Option<&str>) -> Record {
        Record {
            track_name: "Şarkı".into(),
            artist_name: "Sanatçı".into(),
            duration,
            instrumental: false,
            plain_lyrics: plain.map(str::to_owned),
            synced_lyrics: synced.map(str::to_owned),
        }
    }

    fn track(artist: Option<&str>, title: Option<&str>, stem: &str) -> TrackQuery {
        TrackQuery {
            artist: artist.map(str::to_owned),
            title: title.map(str::to_owned),
            file_stem: stem.to_owned(),
            duration_secs: Some(219.0),
        }
    }

    #[test]
    fn dosya_adi_olcum_betigi_gibi_temizlenir() {
        assert_eq!(
            clean_file_name("01 - Gülben Ergen - Şıkır Şıkır (Official Video)"),
            "Gülben Ergen - Şıkır Şıkır"
        );
        assert_eq!(
            clean_file_name("Tarkan - Kuzu Kuzu [HD] 【MV】 Lyrics"),
            "Tarkan - Kuzu Kuzu"
        );
        assert_eq!(
            clean_file_name("Sezen_Aksu | Gidiyorum ⧸ Official_Video"),
            "Sezen Aksu Gidiyorum"
        );
        assert_eq!(clean_file_name("12-Music Video Audio"), "");
        // Sözcük içinde geçen gürültü sözcüğü kalır; tiresiz baştaki sayı şarkı adının parçasıdır.
        assert_eq!(clean_file_name("Musical Hdd"), "Musical Hdd");
        assert_eq!(clean_file_name("1999"), "1999");
        assert_eq!(clean_file_name("7 Rings"), "7 Rings");
        // Kapanmayan parantez metinde kalır.
        assert_eq!(clean_file_name("Ah (yarım"), "Ah (yarım");
    }

    #[test]
    fn etiket_varsa_ad_ve_sanatci_ile_aranir() {
        let params = track(Some(" Gülben Ergen "), Some("Şıkır Şıkır"), "01 - x")
            .params()
            .unwrap();
        assert_eq!(
            params,
            vec![
                ("track_name", "Şıkır Şıkır".to_owned()),
                ("artist_name", "Gülben Ergen".to_owned())
            ]
        );
    }

    #[test]
    fn etiket_eksikse_temiz_dosya_adiyla_aranir() {
        let stem = "03 - Gülben Ergen - Şıkır Şıkır (Official Video)";
        for t in [
            track(None, None, stem),
            track(None, Some("Şıkır Şıkır"), stem),
            track(Some("  "), Some("Şıkır Şıkır"), stem),
        ] {
            assert_eq!(
                t.params().unwrap(),
                vec![("q", "Gülben Ergen - Şıkır Şıkır".to_owned())]
            );
        }
        // Dosya adı temizlenince boş kalırsa etiketteki ad; o da yoksa aranacak bir şey yok.
        assert_eq!(
            track(None, Some("Şıkır"), "(Official Video)")
                .params()
                .unwrap(),
            vec![("q", "Şıkır".to_owned())]
        );
        assert!(matches!(
            track(None, None, "[HD]").params(),
            Err(OnlineLyricsError::NoQuery)
        ));
    }

    #[test]
    fn suresi_en_yakin_kayit_secilir_ayni_saniyede_zamanli_once() {
        let records = parse_records(RESPONSE).unwrap();
        // 219,4: remiks (219,6; fark 0,2 → 0) 220'den (0,6 → 1) yakın: zamanlı olmasa da o seçilir.
        assert_eq!(pick(&records, 219.4), Pick::Found(&records[2]));
        // 219,6: 219,6 (fark 0) ve 220 (0,4 → 0) aynı saniyede: zamanlı olan (220) öne alınır.
        assert_eq!(pick(&records, 219.6), Pick::Found(&records[1]));
        // 219: 219,6 (0,6 → 1) ve 220 (1) yine aynı saniyede.
        assert_eq!(pick(&records, 219.0), Pick::Found(&records[1]));
        // ±5 sn dışı seçilmez.
        assert_eq!(pick(&records, 232.0), Pick::NotFound);
        assert_eq!(pick(&records, 231.0), Pick::Found(&records[0]));
        assert_eq!(pick(&[], 219.0), Pick::NotFound);
    }

    #[test]
    fn suresiz_ve_sozsuz_kayit_secilmez() {
        let records = vec![
            record(None, Some("süresiz"), None),
            record(Some(219.0), Some("  \n"), Some("")),
            record(Some(223.0), Some("doğru"), None),
        ];
        assert_eq!(pick(&records, 219.0), Pick::Found(&records[2]));
    }

    #[test]
    fn enstrumantal_kayit_atlanir_ama_bildirilir() {
        let mut instrumental = record(Some(219.0), None, None);
        instrumental.instrumental = true;
        let lyrical = record(Some(222.0), Some("söz"), None);
        let both = vec![instrumental.clone(), lyrical];
        assert_eq!(pick(&both, 219.0), Pick::Found(&both[1]));
        let only = vec![instrumental, record(Some(300.0), Some("uzak"), None)];
        assert_eq!(pick(&only, 219.0), Pick::Instrumental(&only[0]));
    }

    #[test]
    fn taslak_metni_paket_ve_sure_farkina_gore_secilir() {
        let r = record(Some(220.0), Some("düz"), Some("[00:01.00] zamanlı"));
        // Paket kuruluysa her zaman düz metin (model bu kayda oturtur).
        assert_eq!(choose_text(&r, 220.0, true), ("düz".to_owned(), false));
        // Paket yoksa: fark ≤ 2 sn zamanlı, fazlası düz.
        assert_eq!(
            choose_text(&r, 218.0, false),
            ("[00:01.00] zamanlı".to_owned(), true)
        );
        assert_eq!(choose_text(&r, 217.9, false), ("düz".to_owned(), false));
        // Zamanlı yoksa düz; düz yoksa zamanlının etiketleri atılır.
        let plain_only = record(Some(220.0), Some("düz"), None);
        assert_eq!(
            choose_text(&plain_only, 220.0, false),
            ("düz".to_owned(), false)
        );
        let synced_only = record(
            Some(220.0),
            None,
            Some("[ar: Biri]\n[00:01.00] bir\n[00:02.00][00:09.00]iki\n[00:03.00]\n[00:04.00] üç"),
        );
        assert_eq!(
            choose_text(&synced_only, 230.0, false),
            ("bir\niki\n\nüç".to_owned(), false)
        );
        // Paket kurulu ama düz metin yoksa da zamanlı metin düze çevrilir.
        assert_eq!(
            choose_text(&synced_only, 220.0, true),
            ("bir\niki\n\nüç".to_owned(), false)
        );
    }

    #[test]
    fn arama_istegi_kurar_ve_sonucu_taslaga_hazirlar() {
        let sent = RefCell::new(Vec::new());
        let fetch = |params: &[(&'static str, String)]| {
            sent.borrow_mut().extend_from_slice(params);
            Ok(RESPONSE.to_owned())
        };
        let mut t = track(Some("Gülben Ergen"), Some("Şıkır Şıkır"), "x");
        t.duration_secs = Some(220.0);
        let found = search_with(&t, false, fetch).unwrap();
        assert_eq!(
            found,
            OnlineLyrics::Found {
                artist: "Gülben Ergen".into(),
                title: "Şıkır Şıkır".into(),
                duration_secs: 220.0,
                text: "[00:12.30] Şıkır şıkır\n[00:15.80] Yanar yüreğim".into(),
                synced: true,
            }
        );
        assert_eq!(
            sent.into_inner(),
            vec![
                ("track_name", "Şıkır Şıkır".to_owned()),
                ("artist_name", "Gülben Ergen".to_owned())
            ]
        );
        // Paket kuruluysa aynı kayıt düz metinle gelir.
        let plain = search_with(&t, true, |_: &[(&'static str, String)]| {
            Ok(RESPONSE.to_owned())
        })
        .unwrap();
        assert!(matches!(
            plain,
            OnlineLyrics::Found { ref text, synced: false, .. } if text == "Şıkır şıkır\nYanar yüreğim"
        ));
    }

    #[test]
    fn bulunamayan_enstrumantal_ve_hatali_yanit_bildirilir() {
        let t = track(Some("A"), Some("B"), "x");
        fn reply(
            body: &'static str,
        ) -> impl FnOnce(&[(&'static str, String)]) -> Result<String, OnlineLyricsError> {
            move |_| Ok(body.to_owned())
        }
        assert_eq!(
            search_with(&t, false, reply("[]")).unwrap(),
            OnlineLyrics::NotFound
        );
        assert_eq!(
            search_with(
                &t,
                false,
                reply(r#"[{"trackName":"B","artistName":"A","duration":219,"instrumental":true}]"#)
            )
            .unwrap(),
            OnlineLyrics::Instrumental {
                artist: "A".into(),
                title: "B".into()
            }
        );
        assert!(matches!(
            search_with(&t, false, reply("<html>")),
            Err(OnlineLyricsError::Response(_))
        ));
        let offline = search_with(&t, false, |_: &[(&'static str, String)]| {
            Err(OnlineLyricsError::Network("bağlantı kurulamadı".into()))
        })
        .unwrap_err();
        assert_eq!(
            offline.to_string(),
            "İnternete bağlanılamadı: bağlantı kurulamadı"
        );
    }

    #[test]
    fn suresi_bilinmeyen_sarki_icin_aga_cikilmaz() {
        let mut t = track(Some("A"), Some("B"), "x");
        for duration in [None, Some(0.0), Some(f64::NAN)] {
            t.duration_secs = duration;
            let result = search_with(
                &t,
                false,
                |_: &[(&'static str, String)]| -> Result<String, OnlineLyricsError> {
                    panic!("ağa çıkılmamalı")
                },
            );
            assert!(matches!(result, Err(OnlineLyricsError::NoDuration)));
        }
    }

    #[test]
    fn istek_sinirlari_ve_tanitim_adi() {
        assert!(SEARCH_URL.starts_with("https://lrclib.net/"));
        assert_eq!(TIMEOUT, Duration::from_secs(10));
        assert_eq!(MAX_RESPONSE_BYTES, 2 * 1024 * 1024);
        assert_eq!(
            USER_AGENT,
            format!(
                "Lyraska/{} (https://github.com/lahmacunveayran/Lyraska)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn ag_hatalari_turkce_metne_cevrilir() {
        assert_eq!(
            network_error(ureq::Error::StatusCode(503)).to_string(),
            "İnternete bağlanılamadı: LRCLIB 503 hatası verdi"
        );
        assert_eq!(
            network_error(ureq::Error::HostNotFound).to_string(),
            "İnternete bağlanılamadı: lrclib.net bulunamadı (internet bağlantısı var mı?)"
        );
        assert!(matches!(
            network_error(ureq::Error::BodyExceedsLimit(MAX_RESPONSE_BYTES)),
            OnlineLyricsError::Response(_)
        ));
    }

    #[test]
    fn istemci_yonlendirme_izlemez_yalnizca_https_ve_10_sn() {
        let agent = agent();
        let config = agent.config();
        // Yönlendirme izlenmez: istek lrclib.net'ten başka bir adrese gidemez.
        assert_eq!(config.max_redirects(), 0);
        assert!(config.https_only());
        assert_eq!(config.timeouts().global, Some(TIMEOUT));
        assert!(config.http_status_as_error());
    }

    #[test]
    fn yalnizca_basarili_yanit_kabul_edilir() {
        assert!(check_status(200).is_ok());
        for (status, text) in [
            (301, "yönlendirdi"),
            (302, "yönlendirdi"),
            (308, "yönlendirdi"),
            (404, "404"),
            (500, "500"),
            (100, "100"),
        ] {
            let error = check_status(status).unwrap_err();
            assert!(
                matches!(error, OnlineLyricsError::Network(_)),
                "{status}: {error:?}"
            );
            assert!(error.to_string().contains(text), "{status}: {error}");
        }
    }

    #[test]
    fn bozuk_kayit_obur_kayitlari_dusurmez() {
        let body = r#"[
          {"trackName": null, "artistName": "Gülben Ergen", "duration": 219, "instrumental": null,
           "plainLyrics": "Adı boş kayıt", "syncedLyrics": null},
          "kayıt değil",
          {"trackName": "Bozuk süre", "duration": "uzun", "plainLyrics": "x"},
          {"trackName": "Şıkır Şıkır", "artistName": "Gülben Ergen", "duration": 225,
           "instrumental": false, "plainLyrics": "Doğru", "syncedLyrics": null}
        ]"#;
        let records = parse_records(body).unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].track_name, "");
        assert!(!records[0].instrumental);
        assert_eq!(records[1].duration, None);
        assert_eq!(records[2].plain_lyrics.as_deref(), Some("Doğru"));
        let found = search_with(&track(Some("A"), Some("B"), "x"), true, |_| {
            Ok(body.to_owned())
        })
        .unwrap();
        assert!(matches!(found, OnlineLyrics::Found { ref text, .. } if text == "Adı boş kayıt"));
    }

    #[test]
    fn gecersiz_govde_yanit_hatasidir_baglanti_degil() {
        let not_utf8 = decode_body(vec![b'[', 0xff, 0xfe, b']']).unwrap_err();
        assert!(matches!(not_utf8, OnlineLyricsError::Response(_)));
        assert!(not_utf8
            .to_string()
            .starts_with("LRCLIB'den gelen yanıt okunamadı"));
        assert_eq!(decode_body(b"[]".to_vec()).unwrap(), "[]");
        for body in ["<html>", "{\"kayit\": 1}", ""] {
            let error = parse_records(body).unwrap_err();
            assert!(
                error
                    .to_string()
                    .starts_with("LRCLIB'den gelen yanıt okunamadı"),
                "{body}: {error}"
            );
        }
    }

    #[test]
    fn butun_ag_hatalari_turkce_ingilizce_aktarilmaz() {
        use std::io;
        let errors = vec![
            ureq::Error::StatusCode(503),
            ureq::Error::BadUri("bad uri".into()),
            ureq::Error::Io(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "reset by peer",
            )),
            ureq::Error::Timeout(ureq::Timeout::Connect),
            ureq::Error::HostNotFound,
            ureq::Error::RedirectFailed,
            ureq::Error::InvalidProxyUrl,
            ureq::Error::ConnectionFailed,
            ureq::Error::BodyExceedsLimit(MAX_RESPONSE_BYTES),
            ureq::Error::TooManyRedirects,
            ureq::Error::Tls("certificate expired"),
            ureq::Error::Rustls(rustls::Error::General("bad certificate".into())),
            ureq::Error::RequireHttpsOnly("http://lrclib.net".into()),
            ureq::Error::LargeResponseHeader(100_000, 64_000),
            ureq::Error::ConnectProxyFailed("proxy said no".into()),
            ureq::Error::TlsRequired,
            ureq::Error::Other("something else".into()),
            ureq::Error::BodyStalled,
        ];
        for error in errors {
            let english = error.to_string();
            let turkish = network_error(error).to_string();
            assert!(
                turkish.starts_with("İnternete bağlanılamadı: ")
                    || turkish.starts_with("LRCLIB'den gelen yanıt okunamadı: "),
                "{turkish}"
            );
            assert!(
                !turkish.contains(&english),
                "İngilizce aktarıldı: {turkish}"
            );
            for word in [
                "error",
                "failed",
                "timeout",
                "certificate",
                "proxy said",
                "else",
            ] {
                assert!(!turkish.to_lowercase().contains(word), "{turkish}");
            }
        }
    }

    #[test]
    fn muzik_ve_video_yalnizca_etiket_gibi_gecince_atilir() {
        assert_eq!(clean_file_name("Madonna - Music"), "Madonna - Music");
        assert_eq!(
            clean_file_name("The Buggles - Video Killed the Radio Star"),
            "The Buggles - Video Killed the Radio Star"
        );
        assert_eq!(
            clean_file_name("Tarkan - Şımarık Official Music Video"),
            "Tarkan - Şımarık"
        );
        assert_eq!(
            clean_file_name("Tarkan - Şımarık Lyric Video"),
            "Tarkan - Şımarık"
        );
        assert_eq!(
            clean_file_name("Daft Punk - Music Sounds Better (Official Audio)"),
            "Daft Punk - Music Sounds Better"
        );
    }

    #[test]
    fn noktali_ve_bosluklu_sira_numarasi_atilir() {
        assert_eq!(
            clean_file_name("01. Sezen Aksu - Gidiyorum"),
            "Sezen Aksu - Gidiyorum"
        );
        assert_eq!(clean_file_name("1. Gidiyorum"), "Gidiyorum");
        assert_eq!(
            clean_file_name("01 Sezen Aksu - Gidiyorum"),
            "Sezen Aksu - Gidiyorum"
        );
        assert_eq!(clean_file_name("003 Gidiyorum"), "Gidiyorum");
        // Sıfırsız sayı ve boşluk şarkı adının parçası olabilir.
        assert_eq!(clean_file_name("7 Rings"), "7 Rings");
        assert_eq!(clean_file_name("99 Luftballons"), "99 Luftballons");
        assert_eq!(clean_file_name("1999"), "1999");
        assert_eq!(clean_file_name("2.0"), "2.0");
    }

    #[test]
    fn zaman_etiketleri_atilir_bolum_etiketinden_sonraki_soz_kalir() {
        let lrc = "[ar: Biri]\n[Nakarat] Gel gel\n[00:01.00][Chorus] Bir\n\
                   [00:02.00]<00:02.00>Kelime <00:02.40>kelime <00:02.90> zaman\n[length: 3:40]";
        let record = record(Some(220.0), None, Some(lrc));
        assert_eq!(
            choose_text(&record, 230.0, false),
            ("Gel gel\nBir\nKelime kelime zaman".to_owned(), false)
        );
    }

    #[test]
    fn sarki_bilgisinden_sorgu_kurulur() {
        let info = TrackInfo {
            path: "/m/01 - A - B.flac".into(),
            file_name: "01 - A - B".into(),
            title: Some("B".into()),
            artist: None,
            album: None,
            album_artist: None,
            track_number: None,
            disc_number: None,
            genre: None,
            year: None,
            codec: "flac".into(),
            sample_rate: 44_100,
            channels: 2,
            channel_layout: None,
            own_mp3_trim: false,
            duration_secs: Some(200.0),
        };
        let q = TrackQuery::from_info(&info);
        assert_eq!(q.duration_secs, Some(200.0));
        assert_eq!(q.params().unwrap(), vec![("q", "A - B".to_owned())]);
    }
}
