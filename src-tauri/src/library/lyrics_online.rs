//! Sözü internette arama: LRCLIB (<https://lrclib.net>; ücretsiz, hesapsız, açık söz arşivi).
//!
//! **Programın ağ kodu taşıyan tek dosyası** (proje sahibinin kararı, 7 Kasım 2026; 30 Ekim'deki "program söz
//! indirmez, programa ağ kodu girmez" kararının yerine). Program internete yalnızca kullanıcı Sözler panelinde
//! "Sözü internette ara"ya basınca ve yalnızca LRCLIB'e bağlanır; giden tek şey sanatçı ve şarkı adıdır (etiket
//! yoksa dosya adından temizlenmiş arama metni). Şarkının süresi gönderilmez, burada eşleşmeyi doğrulamakta
//! kullanılır. Bulunan söz kendiliğinden kaydedilmez: Sözler panelinin taslağına konur, kullanıcı doğruysa
//! "Kaydet"e basar ve söz her zamanki yoldan geçer (`user_lyrics`, sese oturtma). Geri kalan her şey çevrimdışıdır.
//! `check:rules` ağ kodunu yalnızca bu dosyada kabul eder.
//!
//! Eşleşme (ölçüm: `docs/arastirma/sozler/lrclib/`): LRCLIB kaydının süresi şarkınınkinden en çok ±5 sn farklı
//! olmalı; süresi en yakın kayıt seçilir, aynı saniyede zamanlı (LRC) kayıt öne alınır. "Enstrümantal"
//! işaretli kayıt seçilmez, ama başka kayıt yoksa kullanıcıya söylenir.
//!
//! İstek sınırları: yalnızca HTTPS, 10 sn'lik toplam süre, yanıt en çok 2 MB, kendini tanıtan User-Agent.
//! Sertifikalar işletim sisteminin deposundan doğrulanır (Windows'ta sistem deposu).
//!
//! Ağ isteği [`search_with`]'e fonksiyon olarak verilir: eşleştirme ve sorgu kurma testlerde hazır JSON'la sınanır,
//! testler ağa çıkmaz.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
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
    #[error("LRCLIB'in yanıtı okunamadı: {0}")]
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
/// "official / lyrics / video …" sözcükleri ve `_ | ⧸ /` atılır. Betikten tek fark: `_` sözcüklerden önce
/// boşluğa çevrilir ("Official_Video" de atılsın).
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
    const NOISE: [&str; 9] = [
        "official", "lyric", "lyrics", "video", "audio", "music", "hd", "hq", "4k",
    ];
    let mut out = String::with_capacity(spaced.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if !NOISE.contains(&word.to_lowercase().as_str()) {
            out.push_str(word);
        } else {
            out.push(' ');
        }
        word.clear();
    };
    for c in spaced.chars() {
        if c.is_alphanumeric() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.trim_matches(|c| c == ' ' || c == '-').to_owned()
}

/// Baştaki "12 - " (rakamlar, isteğe bağlı boşluk, tire, boşluk); tire yoksa ad olduğu gibi kalır
/// ("1999" bir şarkı adı olabilir).
fn strip_track_number(name: &str) -> &str {
    let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == name.len() {
        return name;
    }
    match rest.trim_start().strip_prefix('-') {
        Some(after) => after.trim_start(),
        None => name,
    }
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

/// LRCLIB'in bir kaydı (yalnızca kullanılan alanlar; eksik alan boş sayılır).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub track_name: String,
    pub artist_name: String,
    pub duration: Option<f64>,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

impl Record {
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

/// Aramanın yanıtını (kayıt dizisi) okur.
pub fn parse_records(body: &str) -> Result<Vec<Record>, OnlineLyricsError> {
    serde_json::from_str(body).map_err(|e| OnlineLyricsError::Response(e.to_string()))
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

/// LRC metninden zaman etiketlerini (`[01:23.45]`) ve bilgi satırlarını (`[ar: …]`) atar.
fn strip_timestamps(lrc: &str) -> String {
    let mut lines = Vec::new();
    'lines: for line in lrc.lines() {
        let mut rest = line.trim_start();
        while let Some(inner) = rest.strip_prefix('[') {
            let Some(end) = inner.find(']') else { break };
            if !inner.starts_with(|c: char| c.is_ascii_digit()) {
                // Bilgi satırı (sanatçı, albüm …): metnin parçası değil.
                continue 'lines;
            }
            rest = inner[end + 1..].trim_start();
        }
        // Zamanı olan boş satır kıta arası olarak kalır.
        lines.push(rest.trim_end());
    }
    lines.join("\n").trim().to_owned()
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
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(TIMEOUT))
        .user_agent(USER_AGENT)
        .max_redirects(3)
        .tls_config(tls)
        .build()
        .into();
    let mut request = agent.get(SEARCH_URL);
    for (key, value) in params {
        request = request.query(*key, value);
    }
    let mut response = request.call().map_err(network_error)?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_string()
        .map_err(network_error)
}

/// ureq'in hatasını kullanıcıya gösterilecek Türkçe metne çevirir.
fn network_error(error: ureq::Error) -> OnlineLyricsError {
    use ureq::Error as E;
    match error {
        E::BodyExceedsLimit(_) => OnlineLyricsError::Response(format!(
            "yanıt {} MB'tan büyük",
            MAX_RESPONSE_BYTES / (1024 * 1024)
        )),
        E::Timeout(_) => {
            OnlineLyricsError::Network(format!("{} saniyede yanıt gelmedi", TIMEOUT.as_secs()))
        }
        E::HostNotFound => {
            OnlineLyricsError::Network("lrclib.net bulunamadı (internet bağlantısı var mı?)".into())
        }
        E::ConnectionFailed => OnlineLyricsError::Network("bağlantı kurulamadı".into()),
        E::StatusCode(code) => OnlineLyricsError::Network(format!("LRCLIB {code} hatası verdi")),
        other => OnlineLyricsError::Network(other.to_string()),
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
            codec: "flac".into(),
            sample_rate: 44_100,
            channels: 2,
            channel_layout: None,
            duration_secs: Some(200.0),
        };
        let q = TrackQuery::from_info(&info);
        assert_eq!(q.duration_secs, Some(200.0));
        assert_eq!(q.params().unwrap(), vec![("q", "A - B".to_owned())]);
    }
}
