//! Ses yüksekliği eşitlemesi (−14 LUFS): analizi biten şarkıların ölçümü oturumun seviye
//! tablosuna yazılır (boşluksuz geçişle eklenenler dahil); çalan şarkının eşitleme kazancı
//! ve tepesine kalan boşluk ekolayzerin taşma korumasına verilir.

use std::time::Instant;

use super::Player;
use crate::audio::normalize::TrackLevel;

impl Player {
    /// Analizi biten şarkıların ses yüksekliğini oturumun seviye tablosuna yazar
    /// (boşluksuz geçişle eklenen şarkılar dahil). Durum sorgusunda ve her görsel
    /// karede çağrılır; ses iş parçacığı yeni kazancı şarkının sınırından itibaren uygular.
    pub(super) fn sync_levels(&self) {
        // Sıradaki şarkının albüm değeri önceden bulunur: akıllı geçişte çözme iş parçacığı gelen
        // şarkının kazancını karışıma katarken onu `AlbumGains`'ten okur (önbelleğe erişimi yok).
        if self.loudness.album_active() {
            if let Some(next) = &self.next_path {
                self.find_album(next);
            }
        }
        let Some(session) = &self.session else {
            return;
        };
        let levels = &session.shared.controls.levels;
        levels.set_album_mode(self.loudness.album_active());
        // Çalan şarkının sırası bölümler kilitlenmeden önce (`now_playing_index` de aynı kilidi alır).
        let playing = session.shared.now_playing_index();
        let Ok(segments) = session.shared.segments.lock() else {
            return;
        };
        for (index, segment) in segments.iter().enumerate() {
            // Albüm değeri çalan ve sıradaki şarkılar için sorulur, ama yalnızca henüz başlamamış
            // şarkıya yazılır: çalan şarkının kazancı ortasında değişmez (bulunan değer saklanır,
            // sarınca ya da yeniden açılınca ilk örnekten kullanılır). Pencerenin dışındaki ve henüz
            // eklenmemiş şarkılar (`is_known` değil) sorulmaz.
            let current_or_later = playing.is_some_and(|now| index >= now);
            if levels.album_mode()
                && current_or_later
                && levels.is_known(index)
                && !levels.has_album_loudness(index)
            {
                let apply = playing.is_some_and(|now| index > now);
                self.sync_album(index, &segment.info.path, apply);
            }
            let known = levels.is_final(index);
            let bass_known = levels.has_bass_peaks(index);
            if known && bass_known {
                continue;
            }
            let Some(spectrogram) = self
                .analysis_for(&segment.info.path)
                .map(|a| &a.spectrogram)
            else {
                continue;
            };
            if !known {
                if let Some(measured) = spectrogram.measured_loudness() {
                    levels.set_loudness(index, measured);
                } else if !levels.is_known(index) {
                    if let Some(early) = spectrogram.early_loudness() {
                        levels.set_loudness_estimate(index, early);
                    }
                }
            }
            // Bas tepeleri tam analizle gelir: koruma o an yumuşakça gevşer.
            if !bass_known {
                if let Some(peaks) = spectrogram.bass_peaks() {
                    levels.set_bass_peaks(index, &peaks);
                }
            }
        }
    }

    /// `index`. şarkının albüm değerini bulur ([`Self::find_album`]; `apply`: yazar da). Bulunan
    /// değer depoda kalır: sonraki oturumlar (sarma, yeniden açma) onu ilk örnekten kullanır.
    fn sync_album(&self, index: usize, path: &std::path::Path, apply: bool) {
        let Some(session) = &self.session else {
            return;
        };
        if let (true, Some(album)) = (apply, self.find_album(path)) {
            session
                .shared
                .controls
                .levels
                .set_album_loudness(index, album);
        }
    }

    /// Şarkının albüm değeri: bulunmuşsa depodan, değilse önbelleğe sorarak (bulunamayan
    /// [`crate::audio::normalize::ALBUM_RETRY`] sonra yeniden sorulur). Bulunan değer depoda kalır.
    fn find_album(&self, path: &std::path::Path) -> Option<crate::audio::loudness::Loudness> {
        if let Some(album) = self.album_gains.get(path) {
            return Some(album);
        }
        let now = Instant::now();
        let cache = self.analysis_context.cache.as_ref()?;
        if !self.album_gains.due(path, now) {
            return None;
        }
        let found = cache.album_loudness(path).ok().flatten();
        self.album_gains.put(path, found, now);
        found
    }

    /// Çalma sırası bir albümün sırası mı (akıllı kapsam için; arayüz bildirir). Kazanç çalan
    /// şarkıda yumuşakça yeni hedefe gider.
    pub fn set_album_in_order(&self, on: bool) {
        self.loudness.set_album_in_order(on);
        self.sync_levels();
    }

    /// Çalan şarkının eşitlemeden sonra tepesine kalan boşluk (dB): ekolayzer bu kadar
    /// yükseltirken sesi kısmaz. Şarkı yoksa ya da ölçülmediyse 0.
    pub fn headroom_db(&self) -> f64 {
        self.current_level().map_or(0.0, |level| level.headroom_db)
    }

    /// Çalan şarkının eşitleme kazancı ve boşluğu.
    pub(super) fn current_level(&self) -> Option<TrackLevel> {
        let session = self.session.as_ref()?;
        self.sync_levels();
        let index = session.shared.now_playing_index()?;
        let levels = &session.shared.controls.levels;
        levels
            .is_known(index)
            .then(|| levels.level(index, self.loudness.enabled()))
    }
}
