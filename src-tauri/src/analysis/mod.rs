//! Şarkı haritası analizi.
//!
//! - [`spectrogram`]: şarkının her anı için frekans bantları ve kanal seviyeleri (Faz 1).
//! - [`levels`]: VU ibreleri için sol/sağ seviyeler ve şarkıya göre 0 VU referansı.
//! - [`beats`]: vuruşlar ve tempo (BPM), spektrogramla aynı geçişte.
//! - [`grid_fit`]: vuruşlara sabit tempolu bölümler halinde ızgara uydurma, artık ve "DJ'e hazır" bayrağı.
//! - [`annotation`]: kullanıcının işaretlediği beat ve drop anları (ses içermez).
//! - [`structure`]: ölçü başları, bölümler, droplar ve enerji eğrisi.
//! - [`meter`]: aksak ölçüler (5/8, 7/8, 9/8): sekizlik ızgarası ve gruplama.
//! - [`key`]: ton tespiti (kroma, Krumhansl–Kessler profilleri, Camelot kodu, bölüm bölüm).
//! - [`key_bgate`]: Essentia `KeyExtractor`'ının (HPCP, `bgate` profili) saf Rust aktarımı; ürüne henüz bağlı değil.
//! - [`key_keyfinder`]: libKeyFinder'ın `keyOfAudio`'sunun (72 bant kroma, Sha'ath profilleri) saf Rust aktarımı;
//!   ürüne bağlı değil (ton füzyonunun üçüncü ayağı).
//! - [`key_features`], [`key_net`], [`key_package`]: "Ton paketi" (yerel, madmom'un ton ağı): madmom'la birebir
//!   giriş, ağın `tract` ile çalıştırılması, paketin kurulumu.
//! - [`drums`], [`drum_features`], [`drum_net`], [`drum_peaks`], [`drum_package`]: "Davul paketi" (yerel, ADTOF'un davul
//!   ağı): bas davul, trampet ve hi-hat vuruşları; madmom'la birebir giriş, ağın `tract` ile pencereli çalıştırılması,
//!   ADTOF'un tepe seçicisi, paketin kurulumu.
//! - [`evaluate`]: analizin doğruluğunu insan işaretlerine göre ölçme (F-ölçüsü).
//! - [`separation_eval`]: kaynak ayrıştırmanın ölçümü (SI-SDR, BSS Eval v4; SiSEC'in ölçütü).
//! - [`cache`]: analiz sonuçlarının SQLite önbelleği (yol + boyut + değiştirilme
//!   zamanı; her parçanın kendi sürümü: spektrum, ritim, ses yüksekliği, bas tepeleri).
//! - [`lyrics_align`], [`lyrics_model`], [`lyrics_text`], [`lyrics_cache`], [`lyrics_job`],
//!   [`lyrics_worker`], [`lyrics_package`]: sözleri sese oturtma (hizalama, model, metin hazırlığı,
//!   emisyon önbelleği, işin kendisi ve sonucu, arka plan iş parçacığı, söz paketinin kurulumu).
//! - [`rhythm_model`], [`rhythm_net`], [`net_rhythm`]: ritim modeli (Beat This): giriş ve çıkışın saf
//!   hesabı, modelin `tract` ile çalıştırılması, sonucundan vuruş ızgarası ve ölçü.
//! - [`timbre`]: tını vektörü v1 (32 bant karelerden sabit boyutlu tını / stil özeti; Otomatik DJ S3).
//! - [`background`]: kütüphanenin arka planda, düşük öncelikle analizi.
//!
//! Analiz şarkı çalmadan önce yapılır ve sonuç SQLite'ta saklanır; böylece
//! görseller şarkıyı "önceden bilir" ve bir şarkı yalnızca bir kez analiz edilir.

pub mod annotation;
pub mod background;
pub mod beats;
pub mod cache;
pub mod drum_features;
pub mod drum_net;
pub mod drum_package;
pub mod drum_peaks;
pub mod drums;
pub mod evaluate;
pub mod fingerprint;
pub mod grid_fit;
pub mod hpss;
pub mod key;
pub mod key_bgate;
pub mod key_features;
pub mod key_keyfinder;
pub mod key_net;
pub mod key_package;
pub mod levels;
pub mod lyrics_align;
pub mod lyrics_cache;
pub mod lyrics_job;
pub mod lyrics_model;
pub mod lyrics_package;
pub mod lyrics_text;
pub mod lyrics_worker;
pub mod map_file;
pub mod meter;
pub mod net_rhythm;
pub mod rhythm_model;
pub mod rhythm_net;
pub mod separation_eval;
pub mod spectrogram;
pub mod structure;
pub mod tempo;
pub mod timbre;

/// Analiz modülünün durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisStatus {
    /// Spektrogram ve beat takibi var; şarkı haritasının geri kalanı yolda.
    SpectrumAndBeats,
}

impl AnalysisStatus {
    /// Kullanıcıya gösterilen Türkçe durum metni.
    pub fn label(self) -> &'static str {
        match self {
            Self::SpectrumAndBeats => "spektrum ve beat takibi (şarkı haritası yolda)",
        }
    }
}

/// Analiz modülünün şu anki durumu.
pub fn status() -> AnalysisStatus {
    AnalysisStatus::SpectrumAndBeats
}
