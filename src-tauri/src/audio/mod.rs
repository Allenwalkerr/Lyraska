//! Ses motoru.
//!
//! Veri akışı:
//!
//! ```text
//! dosya ──► decode (symphonia, ayrı iş parçacığı) ──► halka tampon (f64) ──► render (+ eq) ──► output (WASAPI)
//! ```
//!
//! - [`decode`]: symphonia ile dosyayı açar ve 64-bit örneklere çözer.
//! - [`eq`]: 10 bantlı grafik ekolayzer (bantlar arası taşmayı düzelten tasarım, kilitsiz ayar).
//! - [`bass`]: bas düğmesi (raf süzgeci) ve küçük hoparlörler için psikoakustik bas.
//! - [`biquad`]: ortak ikinci dereceden süzgeçler (RBJ ve analog eğriye eşlenmiş).
//! - [`crossfeed`]: kulaklıkta hoparlörden dinler gibi (orta ses bit bit aynı, yan ses hiçbir
//!   frekansta yükselmez; ses yolunda bastan sonra).
//! - [`crossfade`]: akıllı geçiş (Faz 6, 1. bölüm): şarkı sonunda sıradakiyle eşit güçlü
//!   üst üste binme; karıştırma çözme iş parçacığında.
//! - [`transition_plan`]: akıllı geçiş planlayıcısı (P4a): iki şarkının analizinden geçiş noktaları,
//!   uzunluk ve hız oranı; saf hesap, ses yoluna dokunmaz.
//! - [`loudness`]: ses yüksekliği (EBU R128) ve gerçek tepe ölçümü (analizde).
//! - [`normalize`]: çalarken ses yüksekliği eşitlemesi ve ekolayzer için boşluk yönetimi.
//! - [`render`]: halka tampondan aygıt arabelleğini doldurur; ekolayzeri uygular,
//!   duraklatmada yumuşak geçiş yapar.
//!   Gerçek zamanlı iş parçacığında çalışır: bellek ayırmaz, kilit beklemez.
//! - [`output`]: Windows WASAPI çıkışı (paylaşımlı mod; ayarla özel mod, bit-perfect).
//! - [`player`]: yukarıdakileri bir araya getiren, arayüzün kullandığı oynatıcı.
//! - [`waveform`]: görseller (MilkDrop) için ham dalga biçimi: çözme iş parçacığının yazdığı
//!   44,1 kHz kopya; ses çıkışına dokunmaz.
//! - [`spectrum`]: "Kendi resmin" sahnesinin ince spektrum çubukları (aynı kopyadan; tek 4096
//!   örneklik Hann penceresi).
//! - [`abx`]: kör dinleme testi (iki dosyanın aynı bölümü, A/B/X; ses işlenmez).
//!
//! Bütün iç işlem [`Sample`] türüyle (64-bit) yapılır; yalnızca çıkışta aygıtın
//! biçimine (paylaşımlı modda 32-bit kayan nokta, özel modda aygıtın tamsayısı)
//! dönüştürülür.

pub mod abx;
pub mod bass;
pub mod biquad;
pub mod crossfade;
pub mod crossfade_abx;
pub mod crossfeed;
pub mod decode;
pub mod eq;
pub mod gapless;
pub mod limiter;
pub mod loudness;
pub mod lyrics;
mod matroska;
pub mod normalize;
pub mod output;
pub mod peq;
pub mod player;
pub mod punch;
pub mod render;
pub mod resample;
pub mod spectrum;
pub mod stretch;
pub mod tag_meta;
pub mod transition_plan;
pub mod waveform;

use thiserror::Error;

/// İç işlemde kullanılan örnek (sample) türü: 64-bit kayan nokta.
pub type Sample = f64;

/// Ses motoru hataları. Mesajlar doğrudan kullanıcıya gösterilir.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Dosya açılamadı: {0}")]
    Open(#[from] std::io::Error),
    #[error("Bu dosya biçimi desteklenmiyor ya da dosya bozuk: {0}")]
    Unsupported(String),
    #[error("Dosyada çalınabilir bir ses kanalı bulunamadı.")]
    NoAudioTrack,
    #[error("Şarkı çözülürken hata oluştu: {0}")]
    Decode(String),
    #[error("Bu dosyada istenen yere atlanamadı: {0}")]
    Seek(String),
    #[error("Ses çıkışı bu işletim sisteminde henüz desteklenmiyor (şimdilik yalnızca Windows).")]
    OutputUnavailable,
    #[error("Ses çıkış aygıtı bulunamadı. Hoparlör ya da kulaklık bağlı ve açık mı?")]
    NoOutputDevice,
    #[error("Ses aygıtı hatası: {0}")]
    Output(String),
    /// Özel mod (bit-perfect) açılamadı; oynatıcı paylaşımlı moda geçer.
    #[error("Bit-perfect açılamadı: {0}")]
    Exclusive(String),
    /// Kör dinleme testi kurulamadı (ör. iki dosya aynı kayıt değil).
    #[error("Kör test başlatılamadı: {0}")]
    Abx(String),
    /// Kör geçiş testinde hata (ör. çiftin planı yapılamadı, sonuç kaydedilemedi).
    #[error("Kör geçiş testi: {0}")]
    CrossfadeAbx(String),
    /// Kör test kurulamadı ve test başlarken çalan şarkıya da dönülemedi.
    #[error("{error} (Çalan şarkıya da dönülemedi: {resume})")]
    TestNoResume {
        error: Box<AudioError>,
        resume: Box<AudioError>,
    },
}

/// Symphonia'nın İngilizce iç mesajını kullanıcıya anlaşılır bir nedene çevirir.
fn unsupported_reason(what: &str) -> String {
    if what.contains("codec") {
        "bu ses kodeği desteklenmiyor".to_owned()
    } else {
        what.to_owned()
    }
}

impl From<symphonia::core::errors::Error> for AudioError {
    fn from(error: symphonia::core::errors::Error) -> Self {
        use symphonia::core::errors::Error as E;
        match error {
            E::IoError(e) => AudioError::Decode(e.to_string()),
            E::Unsupported(what) => AudioError::Unsupported(unsupported_reason(what)),
            other => AudioError::Decode(other.to_string()),
        }
    }
}

/// Ses motorunun durumu (karşılama ekranındaki durum satırı için).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineStatus {
    /// Çalmaya hazır (Windows, WASAPI).
    Ready,
    /// Bu platformda ses çıkışı henüz yok.
    OutputUnavailable,
}

impl EngineStatus {
    /// Kullanıcıya gösterilen Türkçe durum metni.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "hazır (WASAPI)",
            Self::OutputUnavailable => "bu sistemde çıkış yok",
        }
    }
}

/// Ses motorunun şu anki durumu.
pub fn status() -> EngineStatus {
    if output::is_available() {
        EngineStatus::Ready
    } else {
        EngineStatus::OutputUnavailable
    }
}

#[cfg(test)]
pub(crate) mod test_util;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desteklenmeyen_kodek_turkce_nedenle_gosterilir() {
        let codec = AudioError::from(symphonia::core::errors::Error::Unsupported(
            "core (codec): unsupported audio codec",
        ));
        assert_eq!(
            codec.to_string(),
            "Bu dosya biçimi desteklenmiyor ya da dosya bozuk: bu ses kodeği desteklenmiyor"
        );
        let other = AudioError::from(symphonia::core::errors::Error::Unsupported("başka neden"));
        assert!(other.to_string().ends_with("başka neden"));
    }

    #[test]
    fn ic_islem_64_bit() {
        assert_eq!(std::mem::size_of::<Sample>(), 8);
    }
}

/// Çalma seçenekleri (kalıcı ayar). Yeni alanlar eklendiğinde eski ayar dosyaları
/// varsayılanla tamamlanır.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PlaybackOptions {
    /// Ses yüksekliği eşitlemesi (EBU R128): bütün şarkılar aynı yükseklikte çalar,
    /// ekolayzere yer açılır. Proje sahibinin kararıyla varsayılan açık.
    pub normalize: bool,
    /// Bit-perfect: aygıt özel modda, şarkının kendi hızında açılır; ses hiç işlenmez
    /// (ekolayzer, kulaklık düzeltmesi, eşitleme devre dışı). Proje sahibinin kararıyla
    /// varsayılan kapalı.
    pub bit_perfect: bool,
    /// Eşitlemenin kapsamı: şarkı şarkı, albüm albüm ya da akıllı (proje sahibinin seçimi,
    /// 7 Kasım 2026: varsayılan akıllı).
    pub loudness_scope: LoudnessScope,
    /// Geçiş (saniye; 0 = kapalı): şarkı kendiliğinden bitince son saniyeleri sıradakinin ilk
    /// saniyeleriyle üst üste çalar (eşit güçlü geçiş). Çekirdek 0 / 2 / 5 / 10 sn kabul eder (en
    /// çok 10); arayüzde yok (düz geçiş kullanıcıya sunulmaz; kullanıcıya yalnızca akıllı geçiş
    /// düğmesi, smartTransition, sunulur). Varsayılan kapalı: boşluksuz çalma aynen sürer.
    /// Bit-perfect'te ve albüm sırasında geçiş yapılmaz.
    pub crossfade_secs: u8,
    /// Akıllı geçiş (kullanıcının düğmesi): iki şarkı tempo ve cümle olarak hizalanabiliyorsa
    /// planlı geçiş (DJ gibi, bas takasıyla) yapılır; hizalanamıyorsa (plan yok, analiz bitmedi,
    /// `Safe`) düz eşit güçlü karışım **yapılmaz**, şarkılar boşluksuz art arda çalar. Albüm
    /// sırasında ve bit-perfect'te geçiş yok. Varsayılan kapalı (eski ayar dosyalarında da).
    pub smart_transition: bool,
}

impl Default for PlaybackOptions {
    fn default() -> Self {
        Self {
            normalize: true,
            bit_perfect: false,
            loudness_scope: LoudnessScope::Smart,
            crossfade_secs: 0,
            smart_transition: false,
        }
    }
}

/// Ses yüksekliği eşitlemesinin kapsamı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum LoudnessScope {
    /// Her şarkı kendi yüksekliğinden hedefe (karışık çalmaya uygun).
    Track,
    /// Albümün bütün şarkıları albümün kazancıyla: şarkılar arasındaki fark korunur.
    Album,
    /// Albüm sırasıyla çalınırken albüm, karışık çalarken şarkı (arayüz bağlamı bildirir).
    /// Ayar dosyasındaki bilinmeyen değer de bu sayılır (öteki ses ayarları bozulmasın).
    #[default]
    #[serde(other)]
    Smart,
}
