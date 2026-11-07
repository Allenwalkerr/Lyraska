//! Akıllı geçiş, 1. bölüm (Faz 6): iki şarkının üst üste binmesi ve düz, eşit güçlü geçiş.
//!
//! Şarkı kendiliğinden bitip sıradaki şarkı biliniyorsa giden şarkının son N saniyesi gelenin ilk
//! N saniyesiyle üst üste çalar: giden `cos`, gelen `sin` eğrisiyle (eşit güç: ilintisiz iki şarkıda
//! toplam güç sabit kalır, ortada ikisi de −3 dB).
//!
//! Karıştırma **çözme iş parçacığında** yapılır (`player::decode_thread`), gerçek zamanlı ses iş
//! parçacığında değil: halka tampona karışmış örnekler gider. Bunun için çözme tarafı, geçiş
//! açıkken şarkının son N saniyesini halka tampona yazmadan bekletir ([`TailHold`]); şarkı bitince
//! sıradakinin başı kendi dönüştürücüsüyle aygıtın hızına çevrilir ve bu kuyrukla karıştırılır
//! ([`mix`]).
//!
//! Ses yüksekliği eşitlemesi: ses iş parçacığı her karede tek bir "çalan şarkının" kazancını
//! uygular. Karışımda "çalan şarkı" geçişin ortasında değişir; orta noktadan önce gelen şarkının
//! payı iki şarkının kazanç oranıyla (`gelen / giden`) çarpılır, sonra giden şarkının payı bu
//! orana bölünür. Ses iş parçacığı orta noktada kazancı tam bu oranla değiştirir
//! (`normalize::TrackLevels::begin_blend`): duyulan ses her iki şarkı için de kendi
//! seviyesinde, sınırda sürekli. Ayrıntılar: `docs/arastirma/akilli-gecis/TASARIM.md`.
//!
//! Geçiş yapılmayan durumlar (boşluksuz çalma aynen sürer): ayar kapalı, bit-perfect (örnekler
//! değişmeden gitmeli), aynı albümün sıradaki şarkısı ([`album_continues`]) ve elle "sonraki".

use std::collections::VecDeque;
use std::f64::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicU8, Ordering};

use super::decode::TrackInfo;
use super::Sample;

/// En uzun geçiş (saniye). Arayüz Kapalı / 2 / 5 / 10 sn sunar.
pub const MAX_SECONDS: u8 = 10;

/// Kullanıcının geçiş ayarı (saniye; 0 = kapalı). Oynatıcı boyunca aynı, kilitsiz okunur: çalan
/// şarkıda değişince bir sonraki şarkı sınırında geçerli olur.
#[derive(Debug, Default)]
pub struct CrossfadeControl {
    seconds: AtomicU8,
}

impl CrossfadeControl {
    pub fn new(seconds: u8) -> Self {
        let control = Self::default();
        control.set(seconds);
        control
    }

    /// Geçiş süresi; en çok [`MAX_SECONDS`].
    pub fn set(&self, seconds: u8) {
        self.seconds
            .store(seconds.min(MAX_SECONDS), Ordering::Relaxed);
    }

    pub fn seconds(&self) -> u8 {
        self.seconds.load(Ordering::Relaxed)
    }

    /// Geçişin uzunluğu (aygıt karesi); kapalıysa 0.
    pub fn frames(&self, sample_rate: u32) -> usize {
        usize::from(self.seconds()) * sample_rate as usize
    }
}

/// Eşit güçlü eğri: `len` karelik geçişin `index`. karesinde giden ve gelen şarkının payı.
/// Kare ortasından örneklenir: ilk karede giden ≈ 1, son karede gelen ≈ 1; her karede
/// `giden² + gelen² = 1`.
pub fn gains(index: usize, len: usize) -> (f64, f64) {
    let t = (index as f64 + 0.5) / len.max(1) as f64;
    let angle = t.clamp(0.0, 1.0) * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

/// İki şarkıyı eşit güçle karıştırıp `out`'a ekler. `outgoing`: giden şarkının son kareleri
/// (geçişin uzunluğu buradan); `incoming`: gelenin ilk kareleri (kısaysa sonrası sessizlik).
/// `switch`: "çalan şarkının" değiştiği kare (geçişin başından); `ratio`: gelen şarkının
/// eşitleme kazancı / gidenin (doğrusal). `switch`'ten önceki karelerde gelenin payı `ratio` ile
/// çarpılır, sonrakilerde gidenin payı `ratio`'ya bölünür (ses iş parçacığı o karede kazancı
/// `ratio` ile çarpar).
pub fn mix(
    outgoing: &[Sample],
    incoming: &[Sample],
    channels: usize,
    switch: usize,
    ratio: f64,
    out: &mut Vec<Sample>,
) {
    let channels = channels.max(1);
    let len = outgoing.len() / channels;
    let ratio = if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    };
    out.reserve(len * channels);
    for (index, frame) in outgoing.chunks_exact(channels).enumerate() {
        let (fade_out, fade_in) = gains(index, len);
        let (fade_out, fade_in) = if index < switch {
            (fade_out, fade_in * ratio)
        } else {
            (fade_out / ratio, fade_in)
        };
        for (channel, &value) in frame.iter().enumerate() {
            let entering = incoming
                .get(index * channels + channel)
                .copied()
                .unwrap_or(0.0);
            out.push(value * fade_out + entering * fade_in);
        }
    }
}

/// Sıradaki şarkı aynı albümün, albüm sırasıyla sonraki şarkısı mı? Öyleyse geçiş yapılmaz:
/// kesintisiz albümler (canlı kayıtlar, konsept albümler) boşluksuz kalır. Albüm adı ve albüm
/// sanatçısı (yoksa sanatçı) aynı, (disk, şarkı numarası) artıyor (disk etiketi yoksa 1). Albüm adı
/// ya da şarkı numarası olmayan şarkıda hayır.
pub fn album_continues(current: &TrackInfo, next: &TrackInfo) -> bool {
    fn key(track: &TrackInfo) -> Option<(&str, &str)> {
        let album = track.album.as_deref().filter(|a| !a.trim().is_empty())?;
        let artist = track
            .album_artist
            .as_deref()
            .or(track.artist.as_deref())
            .unwrap_or("");
        Some((album, artist))
    }
    fn order(track: &TrackInfo) -> Option<(u32, u32)> {
        Some((track.disc_number.unwrap_or(1), track.track_number?))
    }
    match (key(current), key(next), order(current), order(next)) {
        (Some(a), Some(b), Some(x), Some(y)) => a == b && y > x,
        _ => false,
    }
}

/// Çözme tarafında şarkının sonunu bekleten kuyruk: son `keep` örnek halka tampona yazılmaz,
/// şarkı bitince sıradakiyle karıştırılmak üzere burada kalır. `keep` 0 ve kuyruk boşken
/// örnekler olduğu gibi geçer (geçiş kapalıyken akış bugünküyle aynı).
#[derive(Debug, Default)]
pub struct TailHold {
    held: VecDeque<Sample>,
}

impl TailHold {
    /// Örnekleri kuyruğa ekler; kuyrukta `keep` örnekten fazlası (en eskiler) `out`'a geçer.
    /// `keep` kanal sayısının katı olmalıdır (kuyruk hep tam karelerden oluşur).
    pub fn push(&mut self, samples: &[Sample], keep: usize, out: &mut Vec<Sample>) {
        if keep == 0 && self.held.is_empty() {
            out.extend_from_slice(samples);
            return;
        }
        self.held.extend(samples.iter().copied());
        let excess = self.held.len().saturating_sub(keep);
        out.extend(self.held.drain(..excess));
    }

    /// Kuyruktakilerin hepsini `out`'a geçirir.
    pub fn take(&mut self, out: &mut Vec<Sample>) {
        out.extend(self.held.drain(..));
    }

    /// Kuyruktaki örnek sayısı.
    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn ayar_sinirlanir_ve_kareye_cevrilir() {
        let control = CrossfadeControl::default();
        assert_eq!(control.seconds(), 0, "varsayılan kapalı");
        assert_eq!(control.frames(48_000), 0);
        control.set(5);
        assert_eq!(control.frames(48_000), 240_000);
        control.set(200);
        assert_eq!(control.seconds(), MAX_SECONDS);
        assert_eq!(CrossfadeControl::new(2).frames(44_100), 88_200);
    }

    #[test]
    fn egri_esit_guclu_ve_uclarda_tam() {
        let len = 1000;
        for index in 0..len {
            let (a, b) = gains(index, len);
            assert!((a * a + b * b - 1.0).abs() < 1e-12);
            assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b));
        }
        let (first_out, first_in) = gains(0, len);
        assert!(first_out > 0.999_99 && first_in < 0.002);
        let (last_out, last_in) = gains(len - 1, len);
        assert!(last_in > 0.999_99 && last_out < 0.002);
        // Ortada ikisi de −3 dB.
        let (a, b) = gains(len / 2, len);
        assert!((a - b).abs() < 0.002);
        assert!((20.0 * a.log10() + 3.01).abs() < 0.02);
        // Eğri tekdüze: giden hep azalır, gelen hep artar.
        for index in 1..len {
            assert!(gains(index, len).0 < gains(index - 1, len).0);
            assert!(gains(index, len).1 > gains(index - 1, len).1);
        }
    }

    #[test]
    fn karisim_orani_cagan_sarkiya_gore_dagitir() {
        // İki kanal, 4 kare; giden hep 1, gelen hep 0,5. Orta nokta 2. kare, oran 2.
        let outgoing = [1.0; 8];
        let incoming = [0.5; 8];
        let mut out = Vec::new();
        mix(&outgoing, &incoming, 2, 2, 2.0, &mut out);
        assert_eq!(out.len(), 8);
        for index in 0..4 {
            let (a, b) = gains(index, 4);
            let expected = if index < 2 {
                a + 0.5 * b * 2.0
            } else {
                a / 2.0 + 0.5 * b
            };
            assert!((out[index * 2] - expected).abs() < 1e-12, "kare {index}");
            assert_eq!(out[index * 2], out[index * 2 + 1]);
        }
        // Ses iş parçacığı orta noktadan önce gidenin, sonra gelenin kazancını uygular (gelen =
        // 2 × giden): iki şarkı da duyulan seviyede sürekli.
        let heard: Vec<f64> = (0..4)
            .map(|i| out[i * 2] * if i < 2 { 1.0 } else { 2.0 })
            .collect();
        for (index, value) in heard.iter().enumerate() {
            let (a, b) = gains(index, 4);
            assert!((value - (a + 0.5 * 2.0 * b)).abs() < 1e-12);
        }
    }

    #[test]
    fn kisa_gelen_sarkinin_ardi_sessizlik_gecersiz_oran_bir() {
        let outgoing = [1.0; 6];
        let incoming = [0.25; 2];
        let mut out = Vec::new();
        mix(&outgoing, &incoming, 1, 3, f64::NAN, &mut out);
        assert_eq!(out.len(), 6);
        for (index, value) in out.iter().enumerate() {
            let (a, b) = gains(index, 6);
            let entering = if index < 2 { 0.25 } else { 0.0 };
            assert!((value - (a + entering * b)).abs() < 1e-12);
        }
    }

    fn track(
        album: Option<&str>,
        artist: Option<&str>,
        disc: Option<u32>,
        n: Option<u32>,
    ) -> TrackInfo {
        TrackInfo {
            path: PathBuf::from("x.flac"),
            file_name: "x".into(),
            title: None,
            artist: artist.map(Into::into),
            album: album.map(Into::into),
            album_artist: None,
            track_number: n,
            disc_number: disc,
            codec: "flac".into(),
            sample_rate: 44_100,
            channels: 2,
            channel_layout: None,
            duration_secs: None,
        }
    }

    #[test]
    fn albumun_sirasiyla_sonraki_sarkisi_taninir() {
        let one = track(Some("Albüm"), Some("Sanatçı"), None, Some(1));
        let two = track(Some("Albüm"), Some("Sanatçı"), None, Some(2));
        let five = track(Some("Albüm"), Some("Sanatçı"), None, Some(5));
        assert!(album_continues(&one, &two));
        assert!(
            album_continues(&one, &five),
            "atlanmış şarkı da albüm sırası"
        );
        assert!(!album_continues(&two, &one), "geriye doğru sıra değil");
        assert!(
            !album_continues(&two, &two),
            "aynı şarkı art arda albüm sırası değil"
        );
        // İkinci disk: numara baştan başlar ama sıra sürer.
        let disc2 = track(Some("Albüm"), Some("Sanatçı"), Some(2), Some(1));
        let last = track(Some("Albüm"), Some("Sanatçı"), Some(1), Some(12));
        assert!(album_continues(&last, &disc2));
        // Albüm sanatçısı sanatçının önüne geçer (derlemelerde şarkı sanatçısı değişir).
        let mut a = track(Some("Derleme"), Some("A"), None, Some(1));
        let mut b = track(Some("Derleme"), Some("B"), None, Some(2));
        assert!(!album_continues(&a, &b));
        a.album_artist = Some("Çeşitli".into());
        b.album_artist = Some("Çeşitli".into());
        assert!(album_continues(&a, &b));
        // Başka albüm, albüm adı ya da numarası olmayan şarkı: geçiş yapılır.
        let other = track(Some("Başka"), Some("Sanatçı"), None, Some(2));
        assert!(!album_continues(&one, &other));
        assert!(!album_continues(
            &track(None, None, None, Some(1)),
            &track(None, None, None, Some(2))
        ));
        assert!(!album_continues(
            &one,
            &track(Some("Albüm"), Some("Sanatçı"), None, None)
        ));
        assert!(!album_continues(
            &track(Some(" "), None, None, Some(1)),
            &track(Some(" "), None, None, Some(2))
        ));
    }

    #[test]
    fn kuyruk_sonu_bekletir_kapaliyken_aynen_gecirir() {
        let mut hold = TailHold::default();
        let mut out = Vec::new();
        hold.push(&[1.0, 2.0, 3.0], 0, &mut out);
        assert_eq!(out, [1.0, 2.0, 3.0]);
        assert!(hold.is_empty());
        out.clear();
        hold.push(&[1.0, 2.0, 3.0, 4.0], 6, &mut out);
        assert!(out.is_empty());
        hold.push(&[5.0, 6.0, 7.0, 8.0], 6, &mut out);
        assert_eq!(out, [1.0, 2.0]);
        assert_eq!(hold.len(), 6);
        // Ayar kapanınca bekleyenler sırayla, yenilerden önce gider.
        hold.push(&[9.0], 0, &mut out);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        hold.push(&[10.0, 11.0], 4, &mut out);
        let mut rest = Vec::new();
        hold.take(&mut rest);
        assert_eq!(rest, [10.0, 11.0]);
        assert!(hold.is_empty());
    }
}
