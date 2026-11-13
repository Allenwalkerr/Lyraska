//! İnsan işaretleri: kullanıcının şarkı çalarken tuşla işaretlediği beat ve drop anları.
//!
//! Analizin doğruluğunu gerçek müzikte ölçmek için kullanılır (hedef: beat
//! F-ölçüsü ≥ 0,80). Her şarkı için uygulama veri klasöründeki `isaretler/`
//! klasörüne bir JSON dosyası yazılır. Dosyada **ses yoktur**: yalnızca zamanlar,
//! şarkının adı/sanatçısı/süresi ve (kullanıcının kendi bilgisayarında yeniden
//! değerlendirme için) dosya yolu. Ses dosyaları telif nedeniyle hiçbir zaman
//! depoya girmez.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::evaluate::BeatEvaluation;
use super::key::MarkedKey;
use crate::audio::decode::{self, TrackInfo, TIMELINE};

/// Dosya biçiminin sürümü (alanlar değişirse artar).
pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Annotation {
    pub format: u32,
    pub app_version: String,
    pub saved_at: String,
    pub track: AnnotatedTrack,
    /// İşaretlenen vuruşlar (saniye, artan).
    pub beats: Vec<f64>,
    /// İşaretlenen droplar (saniye, artan).
    pub drops: Vec<f64>,
    /// Kullanıcının seçtiği ton (eski dosyalarda yok).
    #[serde(default)]
    pub key: Option<MarkedKey>,
    /// Son "doğruluğu ölç" sonucu.
    #[serde(default)]
    pub evaluation: Option<BeatEvaluation>,
    /// Zamanların hangi çözülen sese göre olduğu ([`TIMELINE`]); alanı olmayan eski dosya 0. Eski dosya
    /// ilk okunuşta bir kez bugünkü sese kaydırılır ([`AnnotationStore::load`]). Arayüze gerekmez.
    #[serde(default)]
    #[cfg_attr(test, ts(skip))]
    pub timeline: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AnnotatedTrack {
    /// Bu bilgisayardaki yol (yeniden değerlendirme için; başka yere gönderilmez).
    pub path: PathBuf,
    pub file_name: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration_secs: Option<f64>,
    #[cfg_attr(test, ts(type = "number | null"))]
    pub size_bytes: Option<u64>,
}

impl AnnotatedTrack {
    pub fn from_info(info: &TrackInfo) -> Self {
        Self {
            path: info.path.clone(),
            file_name: info.file_name.clone(),
            title: info.title.clone(),
            artist: info.artist.clone(),
            duration_secs: info.duration_secs,
            size_bytes: std::fs::metadata(&info.path).ok().map(|m| m.len()),
        }
    }
}

impl Annotation {
    pub fn new(
        track: AnnotatedTrack,
        beats: Vec<f64>,
        drops: Vec<f64>,
        key: Option<MarkedKey>,
    ) -> Self {
        Self {
            format: FORMAT,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            saved_at: crate::diagnostics::timestamp(),
            track,
            beats: clean_times(beats),
            drops: clean_times(drops),
            key: key.filter(|k| k.tonic < 12),
            evaluation: None,
            timeline: TIMELINE,
        }
    }

    /// Eski zaman çizgisindeki işaretler bugünkü sese: bütün zamanlara `shift_secs` eklenir. Eksiye düşen
    /// işaret atılır (0'a kırpılmaz): eski sesin baştaki kodlayıcı boşluğuna düşen dokunuşun bugünkü seste
    /// karşılığı yoktur, 0'a yığılsa şarkının başında olmayan bir vuruş uydururdu. Ölçüm sonucu kalır: işaretler
    /// de analiz de aynı kaymayla yeniden hesaplanır.
    fn shifted_to_current(mut self, shift_secs: f64) -> Self {
        let shift = |times: &[f64]| clean_times(times.iter().map(|t| t + shift_secs).collect());
        self.beats = shift(&self.beats);
        self.drops = shift(&self.drops);
        self.timeline = TIMELINE;
        self
    }
}

/// Geçersiz değerleri atar, sıralar.
fn clean_times(mut times: Vec<f64>) -> Vec<f64> {
    times.retain(|t| t.is_finite() && *t >= 0.0);
    times.sort_by(f64::total_cmp);
    times
}

/// Doğruluk ölçümü için en az bu kadar işaretli vuruş gerekir (arayüzde `MIN_EVALUATION_BEATS`).
pub const MIN_EVALUATION_BEATS: usize = 8;

/// İşaret dosyalarının klasörü. Yazmalar sıraya girer (`writes`): "doğruluğu ölç" sonucu, ölçüm
/// sürerken kaydedilen yeni işaretlerin üstüne yazılamaz (`save_evaluation`).
pub struct AnnotationStore {
    dir: Option<PathBuf>,
    writes: Mutex<()>,
}

/// Ölçüm sonucu yazılamadı.
#[derive(Debug)]
pub enum EvaluationSaveError {
    /// Ölçüm sürerken işaretler değişti; sonuç eski işaretlere ait, yazılmadı.
    MarksChanged,
    Io(std::io::Error),
}

impl AnnotationStore {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            writes: Mutex::new(()),
        }
    }

    /// Klasörü bilinmeyen depo (uygulama veri klasörü bulunamadıysa).
    pub fn unavailable() -> Self {
        Self {
            dir: None,
            writes: Mutex::new(()),
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Şarkının işaret dosyası (şarkı yolu aynı kaldıkça aynı dosya).
    pub fn file_for(&self, track_path: &Path, label: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(file_name(track_path, label)))
    }

    /// Yazar; yazılan dosyanın yolunu döndürür. Önce geçici dosyaya yazılır.
    /// Şarkının etiketi değiştiyse eski adlı dosyası kaldırılır (tek kopya kalır).
    pub fn save(&self, annotation: &Annotation) -> std::io::Result<PathBuf> {
        let _turn = self
            .writes
            .lock()
            .map_err(|_| std::io::Error::other("kilit"))?;
        self.write(annotation)
    }

    /// Ölçüm sonucunu, ölçülen işaretler hâlâ diskteyse yazar. Ölçüm birkaç saniye sürer; bu
    /// sırada kullanıcı işaretlemeyi sürdürüp kaydettiyse eski işaretler + sonuç yeni işaretlerin
    /// üstüne yazılmaz (kayıp güncelleme, DENETIM-FAZ0 ISK-03).
    pub fn save_evaluation(
        &self,
        measured: &Annotation,
        evaluation: BeatEvaluation,
    ) -> Result<Annotation, EvaluationSaveError> {
        let _turn = self
            .writes
            .lock()
            .map_err(|_| EvaluationSaveError::Io(std::io::Error::other("kilit")))?;
        let current = self
            .load_locked(&measured.track)
            .ok_or(EvaluationSaveError::MarksChanged)?;
        if current.beats != measured.beats
            || current.drops != measured.drops
            || current.key != measured.key
        {
            return Err(EvaluationSaveError::MarksChanged);
        }
        let mut updated = current;
        updated.evaluation = Some(evaluation);
        self.write(&updated).map_err(EvaluationSaveError::Io)?;
        Ok(updated)
    }

    fn write(&self, annotation: &Annotation) -> std::io::Result<PathBuf> {
        let track_path = &annotation.track.path;
        let path = self
            .file_for(track_path, &label(&annotation.track))
            .ok_or_else(|| std::io::Error::other("uygulama veri klasörü bulunamadı"))?;
        let text = serde_json::to_string_pretty(annotation).map_err(std::io::Error::other)?;
        crate::atomic_file::write(&path, text.as_bytes())?;
        for old in self.files_of(track_path) {
            if old != path {
                let _ = std::fs::remove_file(old);
            }
        }
        Ok(path)
    }

    /// Şarkının kayıtlı işaretleri (yoksa ya da okunamazsa `None`). Dosya adı etiketten
    /// gelir; etiket değiştiyse dosya, adının sonundaki şarkı yolu özetinden bulunur.
    ///
    /// Eski zaman çizgisindeki kayıt ([`TIMELINE`]) şarkının çözülen sesi o zamandan beri kaydıysa (MP3'te
    /// CRC'si tutmayan LAME etiketi) bir kez bugünkü sese kaydırılıp yazılır (yazmalarla aynı sırada, bölünmez).
    /// Şarkı açılamıyorsa karar verilemez: kayıt olduğu gibi döner, sonra yeniden denenir. Yedekten dönen eski
    /// dosya alanı taşımadığı için yine kaydırılır.
    pub fn load(&self, track: &AnnotatedTrack) -> Option<Annotation> {
        // Yazma sırası başka iş parçacığında tutuluyorsa beklenir; yalnızca kilit zehirliyse (yazan iş
        // parçacığı panikledi) sıra atlanıp kaydırmasız `find` ile okunur (gösterilen doğru, dosya eski kalır).
        match self.writes.lock() {
            Ok(_turn) => self.load_locked(track),
            Err(_) => self.find(track),
        }
    }

    /// [`Self::load`]; yazma sırası tutulurken.
    fn load_locked(&self, track: &AnnotatedTrack) -> Option<Annotation> {
        let found = self.find(track)?;
        if found.timeline >= TIMELINE {
            return Some(found);
        }
        match decode::legacy_timeline_shift(&found.track.path) {
            Ok(Some(shift)) => {
                let current = found.shifted_to_current(shift.secs);
                if let Err(e) = self.write(&current) {
                    // Gösterilen yine doğru; dosya eski kaldığı için sonraki okumada yeniden denenir.
                    crate::diagnostics::error(&format!("İşaretler yeni zamana yazılamadı: {e}"));
                }
                Some(current)
            }
            // Dosya bu düzeltmeden etkilenmiyor: zamanlar doğru, yalnızca güncel çizgiyle damgalanır ki sonraki
            // her okumada dosya yeniden açılmasın.
            Ok(None) => {
                let mut current = found;
                current.timeline = TIMELINE;
                let _ = self.write(&current);
                Some(current)
            }
            // Açılamadı (disk takılı değil, silinmiş): karar verilemez, olduğu gibi döner, sonra yeniden denenir.
            Err(_) => Some(found),
        }
    }

    fn find(&self, track: &AnnotatedTrack) -> Option<Annotation> {
        let current = self.file_for(&track.path, &label(track))?;
        read(&current)
            .filter(|a| a.track.path == track.path)
            .or_else(|| {
                self.files_of(&track.path)
                    .iter()
                    .filter_map(|p| read(p))
                    .max_by(|a, b| a.saved_at.cmp(&b.saved_at))
            })
    }

    /// Bu şarkıya ait bütün işaret dosyaları: adı şarkı yolunun özetiyle biten ve
    /// içindeki yol şarkınınki olan (özet çakışırsa başka şarkınınki karışmaz).
    fn files_of(&self, track_path: &Path) -> Vec<PathBuf> {
        let Some(entries) = self.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()) else {
            return Vec::new();
        };
        let suffix = path_suffix(track_path);
        entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(&suffix))
            })
            .filter(|p| read(p).is_some_and(|a| a.track.path == track_path))
            .collect()
    }
}

fn read(path: &Path) -> Option<Annotation> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Dosya adında gösterilecek ad: "Sanatçı - Başlık" ya da dosya adı.
pub fn label(track: &AnnotatedTrack) -> String {
    match (&track.artist, &track.title) {
        (Some(artist), Some(title)) => format!("{artist} - {title}"),
        (None, Some(title)) => title.clone(),
        _ => track.file_name.clone(),
    }
}

/// Windows'ta geçerli, okunur ve şarkı yoluna göre benzersiz dosya adı.
fn file_name(track_path: &Path, label: &str) -> String {
    let safe: String = label
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    let safe = if safe.is_empty() { "sarki" } else { safe };
    format!("{safe}{}", path_suffix(track_path))
}

/// Dosya adının şarkı yolundan gelen sonu: ".1a2b3c4d.json".
fn path_suffix(track_path: &Path) -> String {
    format!(
        ".{:08x}.json",
        fnv1a(track_path.to_string_lossy().as_bytes()) as u32
    )
}

pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_util::temp_path;

    fn track(path: &str) -> AnnotatedTrack {
        AnnotatedTrack {
            path: PathBuf::from(path),
            file_name: "01 Gece".into(),
            title: Some("Gece: Otoyol?".into()),
            artist: Some("Lyra".into()),
            duration_secs: Some(200.0),
            size_bytes: None,
        }
    }

    #[test]
    fn dosya_adi_gecerli_ve_benzersiz() {
        let a = file_name(Path::new("C:\\Müzik\\a.mp3"), "Lyra - Gece: Otoyol?");
        assert!(a.starts_with("Lyra - Gece_ Otoyol_."), "{a}");
        assert!(a.ends_with(".json"));
        let b = file_name(Path::new("C:\\Müzik\\b.mp3"), "Lyra - Gece: Otoyol?");
        assert_ne!(a, b, "aynı adlı farklı dosyalar karışmaz");
        assert!(file_name(Path::new("x"), "  ...  ").starts_with("sarki."));
        assert_eq!(label(&track("x")), "Lyra - Gece: Otoyol?");
    }

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(name)
    }

    /// Eski sürümün (zaman çizgisi 0, `timeline` alanı yok) yazdığı işaret dosyası.
    fn write_legacy(store: &AnnotationStore, track: AnnotatedTrack, beats: &[f64], drops: &[f64]) {
        let annotation = Annotation::new(track, beats.to_vec(), drops.to_vec(), None);
        let mut value = serde_json::to_value(&annotation).unwrap();
        value.as_object_mut().unwrap().remove("timeline");
        let path = store
            .file_for(&annotation.track.path, &label(&annotation.track))
            .unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    }

    fn on_disk(store: &AnnotationStore, track: &AnnotatedTrack) -> serde_json::Value {
        let path = store.file_for(&track.path, &label(track)).unwrap();
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// CRC'si bozuk LAME etiketli MP3'te eski sürüm sesi 1 105 örnek (44,1 kHz) geç çözüyordu.
    const LEGACY_DELAY: f64 = 1_105.0 / 44_100.0;

    #[test]
    fn eski_surumun_isaretleri_etkilenen_mp3te_bir_kez_geri_kaydirilir() {
        let dir = temp_path("isaretler-zaman").with_extension("");
        let store = AnnotationStore::new(dir.clone());
        let mut song = track("x");
        song.path = fixture("lame-gecikme-crc-bozuk.mp3");
        // 0,01 sn'deki vuruş eski sesin baştaki boşluğundaydı: bugünkü seste yeri yok, atılır.
        write_legacy(&store, song.clone(), &[0.01, 0.2, 0.4], &[0.3]);
        let loaded = store.load(&song).unwrap();
        let expected = |times: &[f64]| times.iter().map(|t| t - LEGACY_DELAY).collect::<Vec<_>>();
        assert_eq!(loaded.beats, expected(&[0.2, 0.4]));
        assert_eq!(loaded.drops, expected(&[0.3]));
        assert_eq!(loaded.timeline, crate::audio::decode::TIMELINE);
        // Diske bölünmez yazıldı; ikinci okuma bir daha kaydırmaz.
        assert_eq!(on_disk(&store, &song)["timeline"], 1);
        assert_eq!(store.load(&song), Some(loaded.clone()));
        assert_eq!(store.load(&song), Some(loaded));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn yazma_kilidi_zehirlenmisse_yukleme_kaydirmadan_okur() {
        // Yazma sırasını tutan bir iş parçacığı panikleyip kilidi zehirlerse `load`, kaydırma yapmadan `find`
        // ile okur: panik ya da sonsuz bekleme olmadan geçerli bir işaret döner. (Kilit yalnızca başka bir iş
        // parçacığında tutuluyorsa `load` onu bekler; `std::Mutex` yeniden girişli değildir, aynı iş
        // parçacığında ikinci kilit kilitlenmeye yol açardı.)
        let dir = temp_path("isaretler-kilit").with_extension("");
        let store = std::sync::Arc::new(AnnotationStore::new(dir.clone()));
        let mut song = track("x");
        song.path = fixture("lame-gecikme-crc-bozuk.mp3");
        write_legacy(&store, song.clone(), &[0.2, 0.4], &[]);
        let poison = std::sync::Arc::clone(&store);
        let _ = std::thread::spawn(move || {
            let _held = poison.writes.lock().unwrap();
            panic!("kilidi zehirle");
        })
        .join();
        let loaded = store.load(&song).unwrap();
        assert_eq!(
            loaded.beats,
            [0.2, 0.4],
            "zehirli kilitte kaydırmadan okundu"
        );
        assert_eq!(
            loaded.timeline, 0,
            "kilitsiz yol diske yazmaz, çizgi eski kalır"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn etkilenmeyen_ya_da_acilamayan_sarkinin_eski_isaretlerine_dokunulmaz() {
        let dir = temp_path("isaretler-zaman-yok").with_extension("");
        let store = AnnotationStore::new(dir.clone());
        // Etkilenmeyen ama açılabilen dosyalar: sağlam LAME etiketi (symphonia zaten kırpıyordu), etiketsiz MP3,
        // ve hiç MP3 olmayan biçimler (M4A, Opus). Zamanlar değişmez; yalnızca güncel çizgiyle damgalanır ki
        // sonraki her okumada dosya yeniden açılmasın. (M4A/Opus: `legacy_timeline_delay_secs` bayrağa bakmadan
        // bütün dosyalara uygulansaydı M4A'nın MP4 gecikmesi zamanları kaydırırdı; bu test onu yakalar.)
        for name in [
            "lame-gecikme.mp3",
            "lame-gecikme-etiketsiz.mp3",
            "uc-uc-ton.m4a",
            "uc-uc-ton.opus",
        ] {
            let mut song = track("x");
            song.path = fixture(name);
            write_legacy(&store, song.clone(), &[0.01, 0.2], &[0.3]);
            let loaded = store.load(&song).unwrap();
            assert_eq!(loaded.beats, [0.01, 0.2], "{name}");
            assert_eq!(loaded.drops, [0.3], "{name}");
            assert_eq!(loaded.timeline, crate::audio::decode::TIMELINE, "{name}");
            assert_eq!(on_disk(&store, &song)["timeline"], 1, "{name}: damgalandı");
        }
        // Açılamayan dosya: karar verilemez, olduğu gibi kalır (dosyaya yazılmaz, sonra yeniden denenir).
        let mut gone = track("x");
        gone.path = fixture("yok.mp3");
        write_legacy(&store, gone.clone(), &[0.01, 0.2], &[0.3]);
        let loaded = store.load(&gone).unwrap();
        assert_eq!(
            (loaded.beats.as_slice(), loaded.timeline),
            ([0.01, 0.2].as_slice(), 0)
        );
        assert!(
            on_disk(&store, &gone).get("timeline").is_none(),
            "yazılmadı"
        );
        // Bugünkü sürümün kaydı etkilenen dosyada da olduğu gibi kalır.
        let mut song = track("x");
        song.path = fixture("lame-gecikme-crc-bozuk.mp3");
        let current = Annotation::new(song.clone(), vec![0.01, 0.2], vec![], None);
        store.save(&current).unwrap();
        assert_eq!(store.load(&song), Some(current));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn kaydeder_ve_geri_okur() {
        let dir = temp_path("isaretler").with_extension("");
        let store = AnnotationStore::new(dir.clone());
        let annotation = Annotation::new(
            track("C:\\Müzik\\gece.flac"),
            vec![2.0, 1.5, f64::NAN, -1.0, 2.5],
            vec![30.0],
            Some(MarkedKey {
                tonic: 9,
                minor: true,
            }),
        );
        assert_eq!(annotation.beats, vec![1.5, 2.0, 2.5], "sıralı ve temiz");
        let path = store.save(&annotation).unwrap();
        assert!(path.starts_with(&dir));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("\"beats\"") && text.contains("\"appVersion\""),
            "{text}"
        );
        assert_eq!(store.load(&annotation.track), Some(annotation.clone()));
        assert_eq!(store.load(&track("C:\\Müzik\\yok.flac")), None);
        assert!(AnnotationStore::unavailable().save(&annotation).is_err());

        // Tonsuz eski dosyalar da okunur.
        let mut old = serde_json::to_value(&annotation).unwrap();
        old.as_object_mut().unwrap().remove("key");
        let old: Annotation = serde_json::from_value(old).unwrap();
        assert_eq!(old.key, None);
        assert_eq!(old.beats, annotation.beats);
    }

    fn evaluation() -> BeatEvaluation {
        serde_json::from_value(serde_json::json!({
            "fMeasure": 0.9, "tapOffsetMs": 12.0, "fMeasureAligned": 0.95,
            "detectedBpm": 120.0, "markedBpm": 120.0, "detectedCount": 8, "markedCount": 8
        }))
        .unwrap()
    }

    #[test]
    fn olcum_surerken_kaydedilen_isaretler_ezilmez() {
        // Hata (ISK-03): ölçüm başlarken okunan işaretler (A) + sonuç, ölçüm sürerken kaydedilen
        // yeni işaretlerin (B) üstüne yazılıyordu.
        let store = AnnotationStore::new(temp_path("isaret-yaris").with_extension(""));
        let measured = Annotation::new(track("C:\\Müzik\\a.flac"), vec![1.0, 2.0], vec![], None);
        store.save(&measured).unwrap();
        let newer = Annotation::new(measured.track.clone(), vec![1.0, 2.0, 3.0], vec![], None);
        store.save(&newer).unwrap();

        assert!(matches!(
            store.save_evaluation(&measured, evaluation()),
            Err(EvaluationSaveError::MarksChanged)
        ));
        let on_disk = store.load(&measured.track).unwrap();
        assert_eq!(on_disk.beats, vec![1.0, 2.0, 3.0], "yeni işaretler yerinde");
        assert_eq!(on_disk.evaluation, None);

        // İşaretler değişmediyse sonuç yazılır.
        let saved = store.save_evaluation(&newer, evaluation()).unwrap();
        assert_eq!(saved.beats, newer.beats);
        assert_eq!(
            store.load(&newer.track).unwrap().evaluation,
            Some(evaluation())
        );
    }

    #[test]
    fn etiket_degisse_de_isaretler_bulunur() {
        // Dosya adı etiketten gelir; etiket değişince (yeniden etiketleme, ID3v1
        // etiketlerinin okunmaya başlanması) kayıtlı işaretler kaybolmamalı.
        let dir = temp_path("isaretler-etiket").with_extension("");
        let store = AnnotationStore::new(dir.clone());
        let before = track("C:\\Müzik\\gece.flac");
        store
            .save(&Annotation::new(
                before.clone(),
                vec![1.0, 1.5],
                vec![],
                None,
            ))
            .unwrap();

        let after = AnnotatedTrack {
            title: None,
            artist: None,
            ..before
        };
        let loaded = store.load(&after).expect("etiket değişince de bulunmalı");
        assert_eq!(loaded.beats, vec![1.0, 1.5]);

        // Yeni kayıt yeni ada yazılır, eski dosya kalmaz (iki kopya karışmasın).
        store
            .save(&Annotation::new(
                after.clone(),
                vec![1.0, 1.5, 2.0],
                vec![],
                None,
            ))
            .unwrap();
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(files.len(), 1, "{files:?}");
        assert_eq!(store.load(&after).unwrap().beats.len(), 3);

        // Aynı özetli başka şarkının dosyası karıştırılmaz.
        let other = AnnotatedTrack {
            path: PathBuf::from("C:\\Müzik\\baska.flac"),
            ..after
        };
        assert_eq!(store.load(&other), None);
    }
}
