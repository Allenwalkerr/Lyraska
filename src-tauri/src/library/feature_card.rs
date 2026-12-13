//! Özellik kartı (Otomatik DJ F1): kütüphanedeki her şarkının seçicinin okuyacağı tek satırlık özeti.
//!
//! Yeni tablo yoktur; kart bir sorgudur: `tracks` (etiketler, tür, yıl), `analyses` (tempo, ton,
//! ses yüksekliği, şarkı haritası: enerji, drop, ızgara), `lyrics_alignments` (söz zamanı var mı)
//! ve dinleme günlüğünün şarkı başına özeti ([`Library::listening_summaries`]) tek geçişte birleşir.
//! Ses yoluna ve şarkı dosyalarına dokunulmaz; kareler, ölçerler ve kroma gibi büyük bloklar
//! okunmaz.
//!
//! - **Parça sürümleri:** her analiz parçası kendi sürümüne bakılarak okunur ([`VERSIONS`]). Dosyası
//!   değişmiş ya da parçası eskimiş şarkının o alanı boş (`None`) gelir; kart kütüphane listesindeki
//!   BPM/ton ile aynı kuralı izler. Analizi hiç olmayan şarkı etiket alanlarıyla yer alır.
//! - **Tempo:** ızgara uydurmasının yuvarlanmamış tempo değeri (`bpm_exact`); uydurma yoksa listedeki
//!   0,1'e yuvarlı BPM.
//! - **Drop:** yalnızca güveni yeterli olanlar ([`DROP_CONFIDENCE_MIN`]), artan sırada.
//! - **Söz zamanı (vokal vekili):** yalnızca otomatik zamanlanmış söz sayılır (hükmü "oturmadı" olmayan);
//!   kullanıcının yapıştırdığı, gömülü ya da yan `.lrc` sözleri veritabanında değildir, kartta yoktur.
//! - **Eksik:** analizi olmayan şarkının dinleme sayıları yine doludur; hiç dinlenmemişin sayıları 0.

use std::collections::HashMap;

use rusqlite::params;
use serde::Deserialize;

use super::db::Library;
use super::LibraryError;
use crate::analysis::cache::VERSIONS;
use crate::analysis::grid_fit::GridFit;
use crate::analysis::key::MusicalKey;
use crate::analysis::structure::{Section, DROP_CONFIDENCE_MIN};
use crate::audio::tag_meta::split_genres;
use crate::audio::transition_plan::{bar_beats_from_starts, bpm_rel_error, intro_regular_run};

/// Girişi ya da çıkışı "sakin" saymak için bölüm enerjisinin şarkı ortalamasına oranı üst sınırı.
const QUIET_RATIO: f32 = 0.75;

/// Güveni yeterli bir drop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardDrop {
    pub at_secs: f64,
    pub confidence: f32,
}

/// Enerji eğrisinin ve bölümlerin özeti. Enerji 0..1, saniyede bir değerdir (`SongMap::energy`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergySummary {
    /// Ortalama enerji.
    pub mean: f32,
    /// En yüksek enerji ve olduğu an (saniye).
    pub peak: f32,
    pub peak_at_secs: f64,
    /// Baştaki sakin bölümlerin toplam uzunluğu (saniye): enerjisi ortalamanın
    /// [`QUIET_RATIO`] katından düşük olan, baştan ardışık bölümler. Sakin giriş yoksa 0.
    pub intro_secs: f64,
    /// Sondaki sakin bölümlerin toplam uzunluğu (saniye); aynı kural. Sakin çıkış yoksa 0.
    pub outro_secs: f64,
}

/// Bir şarkının özellik kartı.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureCard {
    pub path: String,
    /// Etiketteki başlık, yoksa dosya adı.
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub duration_secs: Option<f64>,
    /// Türler (etiketten, temizlenmiş; karşılaştırma için [`crate::audio::tag_meta::genre_key`]).
    pub genres: Vec<String>,
    pub year: Option<u16>,
    /// Geçerli (dosyası değişmemiş, kareleri ve ritmi güncel) bir analizi var mı.
    pub analyzed: bool,
    /// Tempo (vuruş/dakika); ritim yoksa `None`.
    pub bpm: Option<f64>,
    /// Vuruş ızgarasına hizalı geçiş için güvenilir mi ([`GridFit::dj_ready`]).
    pub dj_ready: bool,
    /// Ölçü başlarının güveni (0..1).
    pub meter_confidence: Option<f32>,
    /// Ölçüdeki vuruş (`SongMap::meter`; ölçü şarkı içinde değişiyorsa en çok çalan; planlayıcı yalnızca
    /// 4/4'ü hizalar, düzensiz ölçüleri örtüşmeden kendisi kaçırır); harita yoksa `None`.
    pub meter: Option<usize>,
    /// Aksak ölçü (`SongMap::grouping` boş değil).
    pub aksak: bool,
    /// Girişte art arda düzenli (4 vuruşlu) ölçü sayısı (planlayıcının `intro_regular_run`'ı; parça
    /// parça ölçü); harita yoksa 0, sınırsızsa `usize::MAX`.
    pub intro_regular_bars: usize,
    /// Tempo ölçümünün göreli hatası ([`crate::audio::transition_plan::bpm_rel_error`]); ızgarası
    /// uydurulmamış şarkıda sonsuz (planlayıcıda "analiz eksik").
    pub bpm_rel_error: f64,
    /// Ton ve güveni. Gösterilecek kadar güvenli mi: [`MusicalKey::is_confident`].
    pub key: Option<MusicalKey>,
    /// Bütünleşik ses yüksekliği (LUFS).
    pub loudness_lufs: Option<f64>,
    pub energy: Option<EnergySummary>,
    /// Güveni yeterli droplar.
    pub drops: Vec<CardDrop>,
    /// Otomatik zamanlanmış sözü var (hükmü "oturmadı" değil): şarkıda vokal olduğunun vekili.
    pub has_lyric_timing: bool,
    /// Dinleme günlüğü: kayıt, tam dinleme, erken atlama sayısı.
    pub plays: u32,
    pub full_plays: u32,
    pub skips: u32,
    /// En son dinlemenin başlangıcı (Unix saniyesi, UTC).
    pub last_played: Option<i64>,
    /// Açık geri bildirim (1 beğen, -1 beğenme).
    pub feedback: Option<i8>,
}

/// Şarkı haritasından kartın okuduğu alanlar; `downbeats` gibi büyük diziler atlanır.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct MapLite {
    meter: Option<usize>,
    bar_starts: Vec<usize>,
    grouping: Vec<u8>,
    meter_confidence: Option<f32>,
    sections: Vec<Section>,
    drops: Vec<f64>,
    drop_confidence: Vec<f32>,
    energy: Vec<f32>,
    grid_fit: GridFit,
}

/// Saklanan ton tahmininden (`musical_key` sütunu) kartın okuduğu alan.
#[derive(Deserialize)]
struct KeyLite {
    key: Option<MusicalKey>,
}

/// Enerji eğrisinin ve bölümlerin özeti; eğri boşsa bölümlerden, ikisi de boşsa `None`.
pub fn energy_summary(energy: &[f32], sections: &[Section]) -> Option<EnergySummary> {
    let mean = if energy.is_empty() {
        let total: f64 = sections.iter().map(|s| s.end - s.start).sum();
        if total <= 0.0 {
            return None;
        }
        (sections
            .iter()
            .map(|s| f64::from(s.energy) * (s.end - s.start))
            .sum::<f64>()
            / total) as f32
    } else {
        energy.iter().sum::<f32>() / energy.len() as f32
    };
    let (peak_at_secs, peak) = if energy.is_empty() {
        top_point(sections.iter().map(|s| (s.start.max(0.0), s.energy)))
    } else {
        top_point(energy.iter().enumerate().map(|(i, &e)| (i as f64, e)))
    }
    .unwrap_or((0.0, 0.0));
    let quiet = |s: &Section| s.energy < QUIET_RATIO * mean;
    let leading = sections.iter().take_while(|s| quiet(s)).count();
    // Hepsi sakinse (ortalama bölümlerden hesaplanmadıysa olabilir) giriş/çıkış söylenmez.
    let (intro_secs, outro_secs) = if leading == sections.len() {
        (0.0, 0.0)
    } else {
        let trailing = sections.iter().rev().take_while(|s| quiet(s)).count();
        let intro = sections[..leading].last().map_or(0.0, |s| s.end);
        let outro = sections[sections.len() - trailing..]
            .first()
            .zip(sections.last())
            .map_or(0.0, |(first, last)| last.end - first.start);
        (intro.max(0.0), outro.max(0.0))
    };
    Some(EnergySummary {
        mean,
        peak,
        peak_at_secs,
        intro_secs,
        outro_secs,
    })
}

/// En yüksek enerjili `(an, enerji)`; eşitlikte ilki.
fn top_point(points: impl Iterator<Item = (f64, f32)>) -> Option<(f64, f32)> {
    points.fold(None, |best, point| match best {
        Some((_, e)) if e >= point.1 => best,
        _ => Some(point),
    })
}

/// Güveni yeterli droplar: `drops` ile `drop_confidence` yan yana gider; güveni kayıtlı olmayan
/// drop sayılmaz (`SongMap::confident_drops` ile aynı kural).
fn confident_drops(map: &MapLite) -> Vec<CardDrop> {
    map.drops
        .iter()
        .zip(&map.drop_confidence)
        .filter(|(_, &confidence)| confidence >= DROP_CONFIDENCE_MIN)
        .map(|(&at_secs, &confidence)| CardDrop {
            at_secs,
            confidence,
        })
        .collect()
}

/// Bir kütüphane satırının ham değerleri (SQL sütunları, sırasıyla).
struct RawRow {
    path: String,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    duration_secs: Option<f64>,
    genre: Option<String>,
    year: Option<i64>,
    analyzed: bool,
    bpm: Option<f64>,
    song_map: Option<String>,
    lufs: Option<f64>,
    musical_key: Option<String>,
    lyric_verdict: Option<String>,
}

impl RawRow {
    fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            path: r.get(0)?,
            title: r.get(1)?,
            artist: r.get(2)?,
            album: r.get(3)?,
            album_artist: r.get(4)?,
            duration_secs: r.get(5)?,
            genre: r.get(6)?,
            year: r.get(7)?,
            analyzed: r.get(8)?,
            bpm: r.get(9)?,
            song_map: r.get(10)?,
            lufs: r.get(11)?,
            musical_key: r.get(12)?,
            lyric_verdict: r.get(13)?,
        })
    }

    fn into_card(self) -> FeatureCard {
        // Bozuk JSON kartı düşürmez: o alanlar boş kalır.
        let map = self
            .song_map
            .as_deref()
            .and_then(|j| serde_json::from_str::<MapLite>(j).ok());
        let key = self
            .musical_key
            .as_deref()
            .and_then(|j| serde_json::from_str::<KeyLite>(j).ok())
            .and_then(|k| k.key);
        let exact = map.as_ref().map(|m| m.grid_fit.bpm_exact);
        FeatureCard {
            path: self.path,
            title: self.title,
            artist: self.artist,
            album: self.album,
            album_artist: self.album_artist,
            duration_secs: self.duration_secs,
            genres: self.genre.as_deref().map(split_genres).unwrap_or_default(),
            year: self.year.and_then(|y| u16::try_from(y).ok()),
            analyzed: self.analyzed,
            bpm: exact
                .filter(|&b| b.is_finite() && b > 0.0)
                .or(self.bpm.filter(|&b| b.is_finite() && b > 0.0)),
            dj_ready: map.as_ref().is_some_and(|m| m.grid_fit.dj_ready),
            meter_confidence: map.as_ref().and_then(|m| m.meter_confidence),
            meter: map.as_ref().and_then(|m| m.meter),
            aksak: map.as_ref().is_some_and(|m| !m.grouping.is_empty()),
            intro_regular_bars: map.as_ref().map_or(0, |m| {
                let meter = m.meter.unwrap_or(0);
                intro_regular_run(&bar_beats_from_starts(&m.bar_starts, meter), meter)
            }),
            bpm_rel_error: map
                .as_ref()
                .map_or(f64::INFINITY, |m| bpm_rel_error(&m.grid_fit)),
            key,
            loudness_lufs: self.lufs.filter(|l| l.is_finite()),
            energy: map
                .as_ref()
                .and_then(|m| energy_summary(&m.energy, &m.sections)),
            drops: map.as_ref().map(confident_drops).unwrap_or_default(),
            has_lyric_timing: matches!(
                self.lyric_verdict.as_deref(),
                Some("good" | "partlyEstimated")
            ),
            plays: 0,
            full_plays: 0,
            skips: 0,
            last_played: None,
            feedback: None,
        }
    }
}

/// Analizli sorgu: `?1`–`?3` spektrum, ritim ve ses yüksekliği sürümleri ([`crate::library::db`] ile aynı sıra).
/// Ritim ve karelerin güncelliği birleşimde, ses yüksekliği ve ton sütun başına denetlenir; ton iki yolun
/// (paketsiz, "Ton paketi") güncel sürümlerinden biriyle bulunduysa okunur
/// ([`crate::analysis::cache::shown_key_condition`]).
fn with_analysis_sql() -> String {
    let shown_key = crate::analysis::cache::shown_key_condition("a.key_version");
    format!(
        "
SELECT t.path, COALESCE(t.title, t.file_name), t.artist, t.album, t.album_artist, t.duration_secs,
       t.genre, t.year, a.path IS NOT NULL, a.bpm, a.song_map,
       CASE WHEN a.loudness_version = ?3 THEN a.loudness_lufs END,
       CASE WHEN {shown_key} THEN a.musical_key END,
       CASE WHEN json_valid(l.result) THEN json_extract(l.result, '$.verdict') END
FROM tracks t
LEFT JOIN analyses a ON a.path = t.path AND a.file_size = t.file_size AND a.modified = t.modified
    AND a.spectrum_version = ?1 AND a.rhythm_version = ?2
LEFT JOIN lyrics_alignments l ON l.path = t.path AND l.file_size = t.file_size
    AND l.modified = t.modified
ORDER BY t.sort_key"
    )
}

/// Analiz önbelleği okunamıyorsa (tablosu bozuk) yalnızca etiketler.
const WITHOUT_ANALYSIS: &str = "
SELECT t.path, COALESCE(t.title, t.file_name), t.artist, t.album, t.album_artist, t.duration_secs,
       t.genre, t.year, 0, NULL, NULL, NULL, NULL, NULL
FROM tracks t
ORDER BY t.sort_key";

impl Library {
    /// Kütüphanedeki bütün şarkıların özellik kartları (kütüphane sırasıyla: sanatçı, albüm, disk,
    /// parça). Analiz önbelleği okunamıyorsa kartlar yalnızca etiket ve dinleme alanlarıyla gelir:
    /// kütüphane önbelleksiz de çalışır.
    pub fn feature_cards(&self) -> Result<Vec<FeatureCard>, LibraryError> {
        let mut cards = self
            .read_cards(&with_analysis_sql(), true)
            .or_else(|_| self.read_cards(WITHOUT_ANALYSIS, false))?;
        // Dinleme günlüğü okunamazsa kartlar sayısız gelir: seçici dinleme bilgisiz de çalışır.
        let listening: HashMap<String, _> = self
            .listening_summaries()
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.path.clone(), summary))
            .collect();
        for card in &mut cards {
            if let Some(summary) = listening.get(&card.path) {
                card.plays = summary.plays;
                card.full_plays = summary.full;
                card.skips = summary.skipped;
                card.last_played = Some(summary.last_played);
                card.feedback = summary.feedback;
            }
        }
        Ok(cards)
    }

    fn read_cards(&self, sql: &str, with_analysis: bool) -> Result<Vec<FeatureCard>, LibraryError> {
        let mut stmt = self.conn().prepare(sql)?;
        let rows = if with_analysis {
            stmt.query_map(
                params![VERSIONS.spectrum, VERSIONS.rhythm, VERSIONS.loudness],
                RawRow::read,
            )?
            .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], RawRow::read)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows.into_iter().map(RawRow::into_card).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::cache::FileStamp;
    use crate::analysis::grid_fit::GridFit;
    use crate::analysis::structure::SongMap;
    use crate::audio::decode::TrackInfo;
    use crate::audio::test_util::track_info;
    use crate::library::listening::{EndReason, ListenSource, PlayRecord, StartReason};

    const STAMP: FileStamp = FileStamp {
        size: 1000,
        modified: 1,
    };

    fn section(start: f64, end: f64, energy: f32) -> Section {
        Section {
            start,
            end,
            energy,
            label: 0,
        }
    }

    /// 0 = sakin giriş (30 sn), 1 = ana bölüm (120 sn), 2 = sakin çıkış (20 sn).
    fn sample_map() -> SongMap {
        let mut energy = vec![0.1_f32; 30];
        energy.extend(vec![0.8; 120]);
        energy.extend(vec![0.15; 20]);
        energy[100] = 0.95;
        SongMap {
            meter: 4,
            downbeat_phase: 0,
            grouping: Vec::new(),
            meter_confidence: 0.9,
            downbeats: (0..80).map(|i| f64::from(i) * 2.0).collect(),
            bar_starts: Vec::new(),
            sections: vec![
                section(0.0, 30.0, 0.1),
                section(30.0, 150.0, 0.8),
                section(150.0, 170.0, 0.15),
            ],
            drops: vec![30.0, 90.0, 120.0],
            drop_confidence: vec![0.9, 0.3, 0.7],
            energy,
            grid_fit: GridFit {
                bpm_exact: 127.98,
                dj_ready: true,
                ..GridFit::default()
            },
        }
    }

    fn key_json() -> String {
        let key = MusicalKey::new(9, true, 0.82);
        serde_json::json!({ "key": key, "tuning": 0.0 }).to_string()
    }

    fn info(path: &str) -> TrackInfo {
        let mut info = track_info(path);
        info.duration_secs = Some(170.0);
        info
    }

    /// Kütüphane: `/m` altında verilen şarkılar (damga [`STAMP`]).
    fn library(tracks: Vec<TrackInfo>) -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let folder = lib.add_folder("/m").unwrap();
        let upserts: Vec<_> = tracks.into_iter().map(|t| (t, STAMP)).collect();
        lib.apply_changes(folder.id, &upserts, &[]).unwrap();
        lib
    }

    /// Ham analiz kaydı: parça sürümleri sırasıyla spektrum, ritim, ses yüksekliği, bas, ton.
    struct Analysis<'a> {
        size: i64,
        versions: [i64; 5],
        bpm: Option<f64>,
        song_map: Option<&'a str>,
        lufs: Option<f64>,
        key: Option<&'a str>,
    }

    fn current() -> [i64; 5] {
        [
            VERSIONS.spectrum,
            VERSIONS.rhythm,
            VERSIONS.loudness,
            VERSIONS.bass,
            VERSIONS.key,
        ]
    }

    fn analyze(lib: &Library, path: &str, a: &Analysis<'_>) {
        lib.conn()
            .execute(
                "INSERT OR REPLACE INTO analyses
                     (path, file_size, modified, version, frames, bpm, levels, meters, onset,
                      song_map, loudness_lufs, spectrum_version, rhythm_version, loudness_version,
                      bass_version, key_version, musical_key)
                 VALUES (?1, ?2, ?3, 6, 0, ?4, x'', x'', x'', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    path,
                    a.size,
                    STAMP.modified,
                    a.bpm,
                    a.song_map,
                    a.lufs,
                    a.versions[0],
                    a.versions[1],
                    a.versions[2],
                    a.versions[3],
                    a.versions[4],
                    a.key
                ],
            )
            .unwrap();
    }

    /// Güncel sürümlü, boş analiz kaydı (testler istediği alanı doldurur).
    fn base() -> Analysis<'static> {
        Analysis {
            size: STAMP.size as i64,
            versions: current(),
            bpm: None,
            song_map: None,
            lufs: None,
            key: None,
        }
    }

    fn card<'a>(cards: &'a [FeatureCard], path: &str) -> &'a FeatureCard {
        cards.iter().find(|c| c.path == path).unwrap()
    }

    #[test]
    fn etiket_alanlari_analizsiz_sarkida_da_gelir() {
        let mut tagged = info("/m/a.flac");
        tagged.title = Some("Şarkı".into());
        tagged.artist = Some("Sanatçı".into());
        tagged.album = Some("Albüm".into());
        tagged.album_artist = Some("Albüm Sanatçısı".into());
        tagged.genre = Some("Pop; Rock".into());
        tagged.year = Some(1994);
        let lib = library(vec![tagged, info("/m/etiketsiz.flac")]);

        let cards = lib.feature_cards().unwrap();
        assert_eq!(cards.len(), 2);
        let a = card(&cards, "/m/a.flac");
        assert_eq!(a.title, "Şarkı");
        assert_eq!(a.artist.as_deref(), Some("Sanatçı"));
        assert_eq!(a.album.as_deref(), Some("Albüm"));
        assert_eq!(a.album_artist.as_deref(), Some("Albüm Sanatçısı"));
        assert_eq!(a.genres, ["Pop", "Rock"]);
        assert_eq!(a.year, Some(1994));
        assert_eq!(a.duration_secs, Some(170.0));
        // Analizsiz: ne analiz var ne alanlar; kart yine var.
        assert!(!a.analyzed);
        assert_eq!((a.bpm, a.key, a.loudness_lufs), (None, None, None));
        assert_eq!((a.energy, a.meter_confidence), (None, None));
        assert!(a.drops.is_empty() && !a.dj_ready && !a.has_lyric_timing);
        // Planlayıcının ön denetimi için: ölçü yok, ölçüm hatası sonsuz (analiz eksik).
        assert_eq!((a.meter, a.aksak), (None, false));
        assert!(a.bpm_rel_error.is_infinite());

        // Etiketsiz: başlık dosya adı, tür ve yıl yok.
        let b = card(&cards, "/m/etiketsiz.flac");
        assert_eq!(b.title, "etiketsiz");
        assert!(b.genres.is_empty());
        assert_eq!(b.year, None);
        assert_eq!(
            (b.plays, b.full_plays, b.skips, b.last_played),
            (0, 0, 0, None)
        );
    }

    #[test]
    fn analizli_sarkinin_alanlari_dolar() {
        let lib = library(vec![info("/m/a.flac")]);
        let map = serde_json::to_string(&sample_map()).unwrap();
        let key = key_json();
        analyze(
            &lib,
            "/m/a.flac",
            &Analysis {
                bpm: Some(128.0),
                song_map: Some(&map),
                lufs: Some(-9.5),
                key: Some(&key),
                ..base()
            },
        );

        let cards = lib.feature_cards().unwrap();
        let a = &cards[0];
        assert!(a.analyzed);
        // Hassas tempo (ızgara uydurması) 0,1'e yuvarlı listedeki tempoya üstündür.
        assert_eq!(a.bpm, Some(127.98));
        assert!(a.dj_ready);
        assert_eq!(a.meter_confidence, Some(0.9));
        // Planlayıcının çift kararı için ölçü, aksak ve tempo ölçüm hatası haritadan okunur.
        assert_eq!((a.meter, a.aksak), (Some(4), false));
        assert_eq!(
            a.bpm_rel_error,
            crate::audio::transition_plan::bpm_rel_error(&sample_map().grid_fit)
        );
        assert!(a.bpm_rel_error.is_finite());
        let k = a.key.unwrap();
        assert_eq!(
            (k.camelot_code(), k.is_confident()),
            ("8A".to_owned(), true)
        );
        assert!((k.confidence - 0.82).abs() < 1e-6);
        assert_eq!(a.loudness_lufs, Some(-9.5));
        // Yalnızca güveni ≥ 0,6 olan droplar (0,9 ve 0,7); 0,3 olan yok.
        assert_eq!(
            a.drops,
            [
                CardDrop {
                    at_secs: 30.0,
                    confidence: 0.9
                },
                CardDrop {
                    at_secs: 120.0,
                    confidence: 0.7
                }
            ]
        );
        let e = a.energy.unwrap();
        assert_eq!(e.peak, 0.95);
        assert_eq!(e.peak_at_secs, 100.0);
        assert_eq!(e.intro_secs, 30.0);
        assert_eq!(e.outro_secs, 20.0);
        assert!((e.mean - (30.0 * 0.1 + 119.0 * 0.8 + 0.95 + 20.0 * 0.15) / 170.0).abs() < 1e-5);
    }

    #[test]
    fn izgara_yoksa_listedeki_yuvarli_tempo_kullanilir() {
        let lib = library(vec![info("/m/a.flac")]);
        let mut map = sample_map();
        map.grid_fit = GridFit::default();
        let map = serde_json::to_string(&map).unwrap();
        analyze(
            &lib,
            "/m/a.flac",
            &Analysis {
                bpm: Some(126.4),
                song_map: Some(&map),
                ..base()
            },
        );
        let a = &lib.feature_cards().unwrap()[0];
        assert_eq!(a.bpm, Some(126.4));
        assert!(!a.dj_ready);
    }

    /// Ölçüsü şarkı içinde değişen şarkının kartında en çok çalan ölçü (planlayıcının girdisiyle aynı).
    #[test]
    fn olcusu_degisen_sarkinin_kartinda_baskin_olcu() {
        let lib = library(vec![info("/m/a.flac"), info("/m/b.flac")]);
        for (path, starts) in [("/m/a.flac", vec![0, 4, 8]), ("/m/b.flac", vec![0, 4, 7])] {
            let mut map = sample_map();
            map.bar_starts = starts;
            let map = serde_json::to_string(&map).unwrap();
            analyze(
                &lib,
                path,
                &Analysis {
                    bpm: Some(128.0),
                    song_map: Some(&map),
                    ..base()
                },
            );
        }
        let cards = lib.feature_cards().unwrap();
        let meter = |path: &str| cards.iter().find(|c| c.path == path).unwrap().meter;
        assert_eq!(meter("/m/a.flac"), Some(4));
        assert_eq!(meter("/m/b.flac"), Some(4));
        // Girişte art arda düzenli ölçü: a sınırsız (hep 4); b [4, 3, 3]: en uzun 1.
        let intro = |path: &str| {
            cards
                .iter()
                .find(|c| c.path == path)
                .unwrap()
                .intro_regular_bars
        };
        assert_eq!(intro("/m/a.flac"), usize::MAX);
        assert_eq!(intro("/m/b.flac"), 1);
    }

    #[test]
    fn eskimis_parca_ve_degisen_dosya_o_alani_bosaltir() {
        let lib = library(vec![
            info("/m/ritim-eski.flac"),
            info("/m/ses-eski.flac"),
            info("/m/ton-eski.flac"),
            info("/m/ton-keyrs.flac"),
            info("/m/degismis.flac"),
        ]);
        let map = serde_json::to_string(&sample_map()).unwrap();
        let key = key_json();
        let base = |versions: [i64; 5], size: i64| Analysis {
            size,
            versions,
            bpm: Some(128.0),
            song_map: Some(&map),
            lufs: Some(-10.0),
            key: Some(&key),
        };
        let mut old_rhythm = current();
        old_rhythm[1] -= 1;
        let mut old_loudness = current();
        old_loudness[2] -= 1;
        // Gösterilmeyen ton sürümü (0: ton parçası hesaplanamadı).
        let mut old_key = current();
        old_key[4] = 0;
        // Bgate'ten önceki paketsiz ton (key.rs, sürüm 1): yenilenene kadar gösterilir.
        let mut keyrs = current();
        keyrs[4] = crate::analysis::cache::LEGACY_SHOWN_KEY_VERSIONS[0];
        analyze(&lib, "/m/ritim-eski.flac", &base(old_rhythm, 1000));
        analyze(&lib, "/m/ses-eski.flac", &base(old_loudness, 1000));
        analyze(&lib, "/m/ton-eski.flac", &base(old_key, 1000));
        analyze(&lib, "/m/ton-keyrs.flac", &base(keyrs, 1000));
        analyze(&lib, "/m/degismis.flac", &base(current(), 999));

        let cards = lib.feature_cards().unwrap();
        // Ritim eskiyse analiz geçersiz (listedeki BPM kuralı): ritim alanları ve ton/ses de gelmez.
        let r = card(&cards, "/m/ritim-eski.flac");
        assert!(!r.analyzed);
        assert_eq!(
            (r.bpm, r.energy, r.key, r.loudness_lufs),
            (None, None, None, None)
        );
        // Ses yüksekliği eskiyse yalnızca o boş; tempo, enerji, ton var.
        let s = card(&cards, "/m/ses-eski.flac");
        assert!(s.analyzed && s.bpm.is_some() && s.energy.is_some() && s.key.is_some());
        assert_eq!(s.loudness_lufs, None);
        // Ton eskiyse yalnızca ton boş.
        let t = card(&cards, "/m/ton-eski.flac");
        assert!(t.analyzed && t.bpm.is_some() && t.loudness_lufs.is_some());
        assert_eq!(t.key, None);
        // Eski paketsiz ton: seçici güncellemeden önceki gibi onu (kendi güveniyle) görür.
        let k = card(&cards, "/m/ton-keyrs.flac");
        assert_eq!(k.key.map(|k| (k.tonic, k.minor)), Some((9, true)));
        // Dosya değişmiş (boyut tutmuyor): hiçbir analiz alanı yok.
        let d = card(&cards, "/m/degismis.flac");
        assert!(!d.analyzed);
        assert_eq!(
            (d.bpm, d.energy, d.key, d.loudness_lufs),
            (None, None, None, None)
        );
    }

    #[test]
    fn bozuk_json_karti_dusurmez() {
        let lib = library(vec![info("/m/a.flac")]);
        analyze(
            &lib,
            "/m/a.flac",
            &Analysis {
                bpm: Some(120.0),
                song_map: Some("{bozuk"),
                lufs: Some(-8.0),
                key: Some("[]"),
                ..base()
            },
        );
        lib.execute_for_test(
            "INSERT INTO lyrics_alignments
                 (path, file_size, modified, model_sha256, version, text_sha256, result)
             VALUES ('/m/a.flac', 1000, 1, 'm', 1, 't', 'bozuk')",
        );
        let a = &lib.feature_cards().unwrap()[0];
        assert!(a.analyzed);
        // Harita çözülemedi: tempo listedekine düşer, harita alanları boş; ses yüksekliği durur.
        assert_eq!((a.bpm, a.energy, a.key), (Some(120.0), None, None));
        assert_eq!(a.loudness_lufs, Some(-8.0));
        assert!(a.drops.is_empty() && !a.dj_ready && !a.has_lyric_timing);
    }

    #[test]
    fn soz_zamani_yalnizca_oturan_hizalamada_vardir() {
        let lib = library(vec![
            info("/m/iyi.flac"),
            info("/m/kismen.flac"),
            info("/m/oturmadi.flac"),
            info("/m/eski.flac"),
            info("/m/yok.flac"),
        ]);
        let align = |path: &str, verdict: &str, size: i64| {
            lib.conn()
                .execute(
                    "INSERT INTO lyrics_alignments
                         (path, file_size, modified, model_sha256, version, text_sha256, result)
                     VALUES (?1, ?2, 1, 'm', 1, 't', ?3)",
                    params![
                        path,
                        size,
                        format!("{{\"verdict\":\"{verdict}\",\"lines\":[]}}")
                    ],
                )
                .unwrap();
        };
        align("/m/iyi.flac", "good", 1000);
        align("/m/kismen.flac", "partlyEstimated", 1000);
        align("/m/oturmadi.flac", "unaligned", 1000);
        align("/m/eski.flac", "good", 999);
        let cards = lib.feature_cards().unwrap();
        let timed = |path: &str| card(&cards, path).has_lyric_timing;
        assert!(timed("/m/iyi.flac") && timed("/m/kismen.flac"));
        assert!(
            !timed("/m/oturmadi.flac"),
            "oturmayan söz vokal kanıtı değil"
        );
        assert!(!timed("/m/eski.flac"), "dosya değişmiş");
        assert!(!timed("/m/yok.flac"));
    }

    #[test]
    fn dinleme_ozeti_karta_birlesir() {
        let lib = library(vec![
            info("/m/a.flac"),
            info("/m/b.flac"),
            info("/m/c.flac"),
        ]);
        let play = |path: &str, at: i64, heard_ms: i64, end: EndReason| {
            lib.record_play(&PlayRecord {
                path: path.to_owned(),
                prev_path: None,
                started_at: at,
                duration_ms: Some(170_000),
                heard_ms,
                end,
                start: StartReason::Picked,
                source: Some(ListenSource::Ordered),
                sought: false,
                feedback: None,
            })
            .unwrap();
        };
        play("/m/a.flac", 1_700_000_000, 170_000, EndReason::Completed);
        play("/m/a.flac", 1_700_100_000, 5_000, EndReason::Skipped);
        play("/m/a.flac", 1_700_200_000, 90_000, EndReason::Completed);
        play("/m/b.flac", 1_700_050_000, 3_000, EndReason::Back);
        lib.execute_for_test(
            "UPDATE plays SET feedback = 1 WHERE track = (SELECT id FROM play_tracks WHERE path = '/m/a.flac')
             AND started_at = 1700100000",
        );

        let cards = lib.feature_cards().unwrap();
        let a = card(&cards, "/m/a.flac");
        assert_eq!((a.plays, a.full_plays, a.skips), (3, 2, 1));
        assert_eq!(a.last_played, Some(1_700_200_000));
        assert_eq!(a.feedback, Some(1));
        let b = card(&cards, "/m/b.flac");
        assert_eq!((b.plays, b.full_plays, b.skips), (1, 0, 1));
        assert_eq!(b.feedback, None);
        // Hiç dinlenmeyen: sıfırlar.
        let c = card(&cards, "/m/c.flac");
        assert_eq!(
            (c.plays, c.full_plays, c.skips, c.last_played),
            (0, 0, 0, None)
        );
        // Günlük silinince kartlar sıfırlanır; şarkılar yerinde.
        lib.clear_listening().unwrap();
        let cards = lib.feature_cards().unwrap();
        assert_eq!(cards.len(), 3);
        assert!(cards
            .iter()
            .all(|c| c.plays == 0 && c.last_played.is_none()));
    }

    #[test]
    fn analiz_tablosu_bozuksa_kartlar_etiketlerle_gelir() {
        let mut tagged = info("/m/a.flac");
        tagged.genre = Some("Jazz".into());
        let lib = library(vec![tagged]);
        lib.execute_for_test("DROP TRIGGER analyses_follow_tracks; DROP TABLE analyses;");
        let cards = lib.feature_cards().unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].genres, ["Jazz"]);
        assert!(!cards[0].analyzed && cards[0].bpm.is_none());
    }

    #[test]
    fn kartlar_kutuphane_siralidir() {
        let mut one = info("/m/z.flac");
        one.artist = Some("Ayşe".into());
        let mut two = info("/m/a.flac");
        two.artist = Some("Zeynep".into());
        let lib = library(vec![two, one]);
        let order: Vec<_> = lib
            .feature_cards()
            .unwrap()
            .into_iter()
            .map(|c| c.path)
            .collect();
        assert_eq!(order, ["/m/z.flac", "/m/a.flac"]);
    }

    #[test]
    fn enerji_ozeti_sakin_giris_ve_cikisi_bolumlerden_bulur() {
        let sections = [
            section(0.0, 16.0, 0.1),
            section(16.0, 32.0, 0.3),
            section(32.0, 100.0, 0.9),
            section(100.0, 120.0, 0.2),
        ];
        let mut energy = vec![0.5_f32; 120];
        energy[40] = 1.0;
        let e = energy_summary(&energy, &sections).unwrap();
        // Ortalama ≈ 0,504; eşik ≈ 0,378: baştaki iki bölüm sakin (32 sn), sondaki bir (20 sn).
        assert_eq!((e.intro_secs, e.outro_secs), (32.0, 20.0));
        assert_eq!((e.peak, e.peak_at_secs), (1.0, 40.0));
    }

    #[test]
    fn enerji_ozeti_giris_cikis_yoksa_sifir_ve_bos_veride_yok() {
        // Düz şarkı: hiçbir bölüm sakin değil.
        let flat = [section(0.0, 60.0, 0.5), section(60.0, 120.0, 0.5)];
        let e = energy_summary(&[0.5; 120], &flat).unwrap();
        assert_eq!(
            (e.intro_secs, e.outro_secs, e.peak_at_secs),
            (0.0, 0.0, 0.0)
        );
        // Bölüm yok: yalnızca eğriden.
        let e = energy_summary(&[0.2, 0.9, 0.9, 0.4], &[]).unwrap();
        assert_eq!((e.peak, e.peak_at_secs, e.intro_secs), (0.9, 1.0, 0.0));
        // Eğri yok: bölümlerden (süreyle ağırlıklı ortalama, tepe = en yüksek bölümün başı).
        let e = energy_summary(&[], &[section(0.0, 10.0, 0.2), section(10.0, 40.0, 0.6)]).unwrap();
        assert!((e.mean - 0.5).abs() < 1e-6);
        assert_eq!((e.peak, e.peak_at_secs), (0.6, 10.0));
        // Sessiz şarkı (ortalama 0) sakin sayılmaz.
        let silent = [section(0.0, 10.0, 0.0), section(10.0, 20.0, 0.0)];
        let e = energy_summary(&[0.0; 20], &silent).unwrap();
        assert_eq!((e.intro_secs, e.outro_secs), (0.0, 0.0));
        // Hiç veri yok.
        assert_eq!(energy_summary(&[], &[]), None);
    }

    /// Kabul ölçütü: 656 şarkılık kütüphanede kartların kurulumu < 100 ms. Şarkı haritaları gerçek
    /// boyutta (dört dakikalık şarkı: ~240 enerji değeri, ~120 ölçü başı, 12 bölüm, ızgara bölümleri),
    /// yarısının dinleme geçmişi ve söz hizalaması var. Test profili `opt-level = 1`'dir (sürümden
    /// yavaş) ve ölçüm ~12 ms çıkar (Linux, bu bilgisayar); 100 ms sınırı yavaş CI makinelerine de yer
    /// bırakır. Ölçülen süre `--nocapture` çıktısındadır.
    #[test]
    fn altiyuz_elli_alti_sarkida_kart_kurulumu_yuz_milisaniyeden_kisa() {
        const TRACKS: usize = 656;
        let mut lib = Library::open_in_memory().unwrap();
        let folder = lib.add_folder("/m").unwrap();
        let tracks: Vec<_> = (0..TRACKS)
            .map(|i| {
                let mut t = info(&format!("/m/{:03}.flac", i));
                t.artist = Some(format!("Sanatçı {}", i % 90));
                t.album = Some(format!("Albüm {}", i % 60));
                t.genre = Some(["Pop", "Rock; Pop", "Electronic"][i % 3].to_owned());
                t.year = Some(1970 + (i % 50) as u16);
                (t, STAMP)
            })
            .collect();
        lib.apply_changes(folder.id, &tracks, &[]).unwrap();

        let mut map = sample_map();
        map.energy = (0..240)
            .map(|i| 0.3 + 0.5 * ((i as f32) / 20.0).sin().abs())
            .collect();
        map.downbeats = (0..120).map(|i| f64::from(i) * 2.0).collect();
        map.sections = (0..12)
            .map(|i| {
                section(
                    f64::from(i) * 20.0,
                    f64::from(i + 1) * 20.0,
                    0.2 + 0.05 * i as f32,
                )
            })
            .collect();
        let map = serde_json::to_string(&map).unwrap();
        let key = key_json();
        for i in 0..TRACKS {
            let path = format!("/m/{i:03}.flac");
            analyze(
                &lib,
                &path,
                &Analysis {
                    bpm: Some(124.0 + (i % 20) as f64),
                    song_map: Some(&map),
                    lufs: Some(-9.0),
                    key: Some(&key),
                    ..base()
                },
            );
            if i % 2 == 0 {
                lib.record_play(&PlayRecord {
                    path,
                    prev_path: None,
                    started_at: 1_700_000_000 + i as i64,
                    duration_ms: Some(240_000),
                    heard_ms: 240_000,
                    end: EndReason::Completed,
                    start: StartReason::Queue,
                    source: Some(ListenSource::Shuffled),
                    sought: false,
                    feedback: None,
                })
                .unwrap();
            }
        }

        // Isınma (SQLite sayfaları, ifade önbelleği), sonra en iyi üç ölçümün en küçüğü.
        let cards = lib.feature_cards().unwrap();
        assert_eq!(cards.len(), TRACKS);
        assert!(cards
            .iter()
            .all(|c| c.analyzed && c.energy.is_some() && c.key.is_some()));
        assert_eq!(cards.iter().filter(|c| c.plays == 1).count(), TRACKS / 2);
        let best = (0..3)
            .map(|_| {
                let start = std::time::Instant::now();
                let cards = lib.feature_cards().unwrap();
                let elapsed = start.elapsed();
                assert_eq!(cards.len(), TRACKS);
                elapsed
            })
            .min()
            .unwrap();
        println!("656 şarkıda kart kurulumu: {best:?}");
        assert!(
            best < std::time::Duration::from_millis(100),
            "kart kurulumu {best:?}: hedef < 100 ms"
        );
    }

    #[test]
    fn eksik_harita_alanlari_none_kalir() {
        // Eski/yarım kayıt: meterConfidence yok. Harita okundu ama güven bilinmiyor: None, 0 değil.
        let lib = library(vec![info("/m/a.flac")]);
        analyze(
            &lib,
            "/m/a.flac",
            &Analysis {
                bpm: Some(120.0),
                song_map: Some("{\"energy\":[0.5,0.6]}"),
                ..base()
            },
        );
        let a = &lib.feature_cards().unwrap()[0];
        assert!(a.analyzed);
        assert_eq!(a.meter_confidence, None);
        assert_eq!(a.bpm, Some(120.0));
    }
}
