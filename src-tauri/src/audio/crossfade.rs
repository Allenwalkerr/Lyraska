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
//! değişmeden gitmeli), albüm sırası ([`album_order`]) ve elle "sonraki".
//!
//! Bellek: bekletilen son ve gelen şarkının başı çözme iş parçacığında, ihtiyaç oldukça ayrılır
//! (gerçek zamanlı yol değil); her biri en çok [`MAX_HOLD_SAMPLES`] örnektir.
//!
//! Planlı geçiş (yol haritası P4b): planlayıcının ([`crate::audio::transition_plan`]) planı motora
//! [`planned::EnginePlan`] olarak verilir; giden şarkı planın çıkış noktasından, gelen şarkı
//! giriş noktasından (seek) ve gerekirse hız oranıyla (varispeed) örtüşme boyunca **akıtılarak**
//! karıştırılır (bekletme kuyruğu yok, bellek dilim kadar). Plan yoksa ya da `Safe` ise yukarıdaki
//! bekletmeli düz geçiş aynen çalışır. Ayrıntı: `docs/arastirma/akilli-gecis/TASARIM.md` 3. bölüm.
//!
//! Geçişin ölçümü (yol haritası P2): [`measure`] saf hesaplar, [`bench`] ölçüm tezgâhı (oynatıcının
//! gerçek yolundan çevrimdışı çalma), [`synthetic`] vuruşları bilinen sentetik şarkılar. Ses yoluna
//! dokunmazlar; protokol `docs/dj/OLCUM-PROTOKOLU.md`.

pub mod bass_swap;
pub mod bench;
pub mod echo_out;
pub mod filter_sweep;
pub mod measure;
pub mod planned;
pub mod precheck;
pub mod synthetic;

use std::collections::VecDeque;
use std::f64::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use super::decode::TrackInfo;
use super::Sample;

/// En uzun geçiş (saniye). Çekirdek 0 / 2 / 5 / 10 sn kabul eder; arayüzde yok (kullanıcıya
/// yalnızca akıllı geçiş düğmesi sunulur).
pub const MAX_SECONDS: u8 = 10;

/// Bekletilen sonun (ve geçiş için çözülen gelen şarkı başının) en çok örnek sayısı: 32 MB
/// (`f64`). 48 kHz 7.1'e ve 192 kHz stereoya 10 sn yeter; 192 kHz 7.1 gibi nadir aygıtlarda geçiş
/// bu sınıra göre kısalır (≈ 2,6 sn).
pub const MAX_HOLD_SAMPLES: usize = 4_000_000;

/// Kullanıcının geçiş ayarı (saniye; 0 = kapalı). Oynatıcı boyunca aynı, kilitsiz okunur: çalan
/// şarkıda değişince bir sonraki şarkı sınırında geçerli olur.
#[derive(Debug)]
pub struct CrossfadeControl {
    seconds: AtomicU8,
    /// Planlı geçişte bas takası ([`bass_swap`], P5). `Default` açık
    /// ([`bass_swap::DEFAULT_ENABLED`]), [`Self::new`] kapalı bırakır (planlı karışım düz eşit güçlü).
    bass_swap: AtomicBool,
    /// Yalnızca planlı geçiş (akıllı geçiş düğmesi): plan yoksa ya da `Safe` ise bekletmeli düz
    /// geçiş (P1) yapılmaz, şarkılar boşluksuz art arda çalar.
    planned_only: AtomicBool,
    /// Planlı geçişte giden şarkının çıkış efekti ([`OutroEffect`], P7); `u8` olarak.
    outro: AtomicU8,
    /// Planlı geçişte gelen şarkının hızının nasıl uygulandığı ([`TempoMatch`], P6); `u8` olarak.
    tempo: AtomicU8,
}

/// Planlı geçişte gelen şarkının hızı nasıl uygulanır (P6). Varsayılan [`TempoMatch::Varispeed`]: hangisinin
/// kalacağına sahibinin kör tercihi karar verir (`docs/arastirma/p6-germe/BAGLAMA.md`; kullanıcı ayarı henüz yok).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TempoMatch {
    /// Hız örnekleme hızına katılır: perde de aynı oranda kayar (≤ %2'de ≤ 34 sent).
    #[default]
    Varispeed,
    /// Zaman germe (Bungee): perde aynı kalır; zaman eşlemesi ve uzunluk varispeed'le aynı.
    Stretch,
}

impl TempoMatch {
    fn to_u8(self) -> u8 {
        match self {
            Self::Varispeed => 0,
            Self::Stretch => 1,
        }
    }

    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Stretch,
            _ => Self::Varispeed,
        }
    }
}

/// Planlı geçişte giden şarkının çıkış efekti (P7). Varsayılan [`OutroEffect::None`]: sahibinin
/// kör tercihine kadar kapalı (kullanıcı ayarı henüz yok).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutroEffect {
    /// Efekt yok: giden şarkı yalnızca eşit güçlü karışımla (ve bas takasıyla) kısılır.
    #[default]
    None,
    /// Süzgeç süpürmesi ([`filter_sweep`]): pencerenin ortasından sonuna incelerek çekilir.
    FilterSweep,
    /// Yankılı çıkış ([`echo_out`]): son çeyrekte vuruşta kesilir, son vuruşu yankılanır.
    EchoOut,
}

impl OutroEffect {
    fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::FilterSweep => 1,
            Self::EchoOut => 2,
        }
    }

    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::FilterSweep,
            2 => Self::EchoOut,
            _ => Self::None,
        }
    }
}

/// Yalnızca planlı geçiş kipinde bekletilen son (saniye). Kuyruk düz geçiş için gerekmez; planlı
/// geçişin bekletme kapısını ([`TailHold`]) açık tutar ve sıradaki geç bildirilse de şarkının
/// hemen bitmemesini sağlar. Küçük tutulur (bellek).
pub const PLANNED_ONLY_HOLD_SECONDS: u8 = 2;

/// Varsayılan: geçiş kapalı, planlı geçişte bas takası [`bass_swap::DEFAULT_ENABLED`]. Üretim
/// oynatıcıyı `Default` ile kurar (`PlayerState::default()`); bayrak orada açık olmalı.
impl Default for CrossfadeControl {
    fn default() -> Self {
        Self {
            seconds: AtomicU8::new(0),
            bass_swap: AtomicBool::new(bass_swap::DEFAULT_ENABLED),
            planned_only: AtomicBool::new(false),
            outro: AtomicU8::new(OutroEffect::None.to_u8()),
            tempo: AtomicU8::new(TempoMatch::Varispeed.to_u8()),
        }
    }
}

impl CrossfadeControl {
    /// Verilen süreyle; planlı geçişte bas takası **kapalı** (testler ve ölçüm düz eşit güçlü
    /// karışımı bu kurucuyla alır, [`Self::with_bass_swap`] ile açılır).
    pub fn new(seconds: u8) -> Self {
        Self::with_bass_swap(seconds, false)
    }

    /// `new` gibi, ama planlı geçişteki bas takası da verilen değerde (oynatıcı varsayılanı
    /// [`bass_swap::DEFAULT_ENABLED`]).
    pub fn with_bass_swap(seconds: u8, bass_swap: bool) -> Self {
        let control = Self::default();
        control.set(seconds);
        control.set_bass_swap(bass_swap);
        control
    }

    /// Planlı geçişte bas takası açık mı.
    pub fn bass_swap(&self) -> bool {
        self.bass_swap.load(Ordering::Relaxed)
    }

    /// Planlı geçişte bas takasını aç/kapat (bir sonraki planlı geçişte geçerli olur).
    pub fn set_bass_swap(&self, enabled: bool) {
        self.bass_swap.store(enabled, Ordering::Relaxed);
    }

    /// Planlı geçişte giden şarkının çıkış efekti.
    pub fn outro_effect(&self) -> OutroEffect {
        OutroEffect::from_u8(self.outro.load(Ordering::Relaxed))
    }

    /// Çıkış efektini seç (bir sonraki planlı geçişte geçerli olur).
    pub fn set_outro_effect(&self, effect: OutroEffect) {
        self.outro.store(effect.to_u8(), Ordering::Relaxed);
    }

    /// Planlı geçişte gelen şarkının hızının uygulanışı.
    pub fn tempo_match(&self) -> TempoMatch {
        TempoMatch::from_u8(self.tempo.load(Ordering::Relaxed))
    }

    /// Hızın uygulanışını seç (bir sonraki planlı geçişte geçerli olur).
    pub fn set_tempo_match(&self, tempo: TempoMatch) {
        self.tempo.store(tempo.to_u8(), Ordering::Relaxed);
    }

    /// Yalnızca planlı geçiş kipi açık mı (akıllı geçiş düğmesi).
    pub fn planned_only(&self) -> bool {
        self.planned_only.load(Ordering::Relaxed)
    }

    /// Yalnızca planlı geçiş kipini aç/kapat (bir sonraki şarkı sınırında geçerli olur).
    pub fn set_planned_only(&self, enabled: bool) {
        self.planned_only.store(enabled, Ordering::Relaxed);
    }

    /// Geçiş herhangi bir biçimde açık mı (düz süre ya da yalnızca planlı kip).
    pub fn active(&self) -> bool {
        self.snapshot().active()
    }

    /// Süre ve kip birlikte, tek okumada. Aynı karar için ikisini ayrı ayrı okumak yarışır: ayar
    /// iki okumanın arasında değişirse bekletilen sonun uzunluğu bir ayara, düz geçiş kararı
    /// ötekine göre olur.
    pub fn snapshot(&self) -> CrossfadeSettings {
        CrossfadeSettings {
            seconds: self.seconds(),
            planned_only: self.planned_only(),
        }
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
        self.snapshot().frames(sample_rate)
    }

    /// Bekletilecek kare sayısı: geçişin uzunluğu, bellek sınırıyla ([`MAX_HOLD_SAMPLES`]).
    pub fn hold_frames(&self, sample_rate: u32, channels: usize) -> usize {
        self.snapshot().hold_frames(sample_rate, channels)
    }
}

/// Geçiş ayarının bir anki değeri ([`CrossfadeControl::snapshot`]): çözme iş parçacığı bir turda
/// verdiği bütün kararları (bekletilen son, düz geçiş) bu tek değerden verir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSettings {
    /// Düz geçiş süresi (saniye; 0 = kapalı).
    pub seconds: u8,
    /// Yalnızca planlı geçiş kipi (akıllı geçiş düğmesi).
    pub planned_only: bool,
}

impl CrossfadeSettings {
    /// Geçiş herhangi bir biçimde açık mı (düz süre ya da yalnızca planlı kip).
    pub fn active(self) -> bool {
        self.seconds > 0 || self.planned_only
    }

    /// Bekletmeli düz eşit güçlü geçişin (P1) süresi (saniye): akıllı geçiş kipinde ya da süre
    /// 0 iken 0. Bekletilen son bundan uzun olabilir (akıllı geçiş kipinde
    /// [`PLANNED_ONLY_HOLD_SECONDS`]); düz geçiş kararı bekletilen sona değil buna bakar.
    pub fn flat_seconds(self) -> u8 {
        if self.planned_only {
            0
        } else {
            self.seconds
        }
    }

    /// Geçişin uzunluğu (aygıt karesi); kapalıysa 0.
    pub fn frames(self, sample_rate: u32) -> usize {
        let seconds = if self.planned_only {
            self.seconds.max(PLANNED_ONLY_HOLD_SECONDS)
        } else {
            self.seconds
        };
        usize::from(seconds) * sample_rate as usize
    }

    /// Bekletilecek kare sayısı: geçişin uzunluğu, bellek sınırıyla ([`MAX_HOLD_SAMPLES`]).
    pub fn hold_frames(self, sample_rate: u32, channels: usize) -> usize {
        if channels == 0 {
            return 0;
        }
        self.frames(sample_rate).min(MAX_HOLD_SAMPLES / channels)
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
    let start = out.len();
    out.extend_from_slice(outgoing);
    mix_in_place(&mut out[start..], incoming, channels, switch, ratio);
}

/// [`mix`] ile aynı, ama karışım giden şarkının örneklerinin yerine yazılır (kopya yok).
pub fn mix_in_place(
    outgoing: &mut [Sample],
    incoming: &[Sample],
    channels: usize,
    switch: usize,
    ratio: f64,
) {
    let len = outgoing.len() / channels.max(1);
    mix_range(outgoing, incoming, channels, 0, len, switch, ratio);
}

/// Geçişin bir parçasını karıştırır (planlı geçişte akıtılarak): `outgoing`, `len` karelik
/// geçişin `offset`. karesinden başlayan dilimdir; eğri ve `switch` geçişin başından sayılır.
/// `incoming` aynı dilime denk gelen gelen şarkı karesidir (kısaysa sonrası sessizlik). Parçalara
/// bölünmüş karışım, tek parçalı [`mix_in_place`] ile bit bit aynıdır.
pub fn mix_range(
    outgoing: &mut [Sample],
    incoming: &[Sample],
    channels: usize,
    offset: usize,
    len: usize,
    switch: usize,
    ratio: f64,
) {
    let channels = channels.max(1);
    let ratio = if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    };
    for (local, frame) in outgoing.chunks_exact_mut(channels).enumerate() {
        let index = offset + local;
        let (fade_out, fade_in) = gains(index, len);
        let (fade_out, fade_in) = if index < switch {
            (fade_out, fade_in * ratio)
        } else {
            (fade_out / ratio, fade_in)
        };
        for (channel, value) in frame.iter_mut().enumerate() {
            let entering = incoming
                .get(local * channels + channel)
                .copied()
                .unwrap_or(0.0);
            *value = *value * fade_out + entering * fade_in;
        }
    }
}

/// Gelen şarkıya göre geçişin uzunluğu (kare). Gelen şarkı geçiş için çözülürken bittiyse
/// (`exhausted`; `incoming_frames` bütün uzunluğu) geçiş onun yarısını geçmez: kısa şarkının
/// girişi ve sıradakine çıkışı üst üste binmez, "çalan şarkı" şarkının içinde değişir.
pub fn overlap_for_incoming(len: usize, incoming_frames: usize, exhausted: bool) -> usize {
    if exhausted {
        len.min(incoming_frames / 2)
    } else {
        len
    }
}

/// Geçiş yapılmayacak albüm sırası mı? Kesintisiz albümler (canlı kayıtlar, konsept albümler)
/// boşluksuz kalır. Önce çalma sırasının bilgisi: arayüz sıranın bir albümün sırası olduğunu
/// bildirdiyse (`queue_in_album_order`, `LoudnessControl::album_in_order`; albüm eşitlemesiyle aynı
/// bilgi) aynı albümden ardışık her şarkı albüm sırasıdır (tekrar açıkken sondan başa dönüş de).
/// Bildirmediyse (karışık sıra, çalma listesi içinde bir albüm) şarkı çiftine bakılır
/// ([`album_continues`]). İki durumda da şarkıların albüm adı aynı ve boş olmamalı: etiketsiz
/// dosyalar hiçbir zaman aynı albüm sayılmaz.
pub fn album_order(queue_in_album_order: bool, current: &TrackInfo, next: &TrackInfo) -> bool {
    match (album_key(current), album_key(next)) {
        (Some(a), Some(b)) if a == b => queue_in_album_order || album_continues(current, next),
        _ => false,
    }
}

/// Albüm adı (boş değilse) ve albüm sanatçısı (yoksa sanatçı): albüm sayfalarındaki gibi.
fn album_key(track: &TrackInfo) -> Option<(&str, &str)> {
    let album = track.album.as_deref().filter(|a| !a.trim().is_empty())?;
    let artist = track
        .album_artist
        .as_deref()
        .or(track.artist.as_deref())
        .unwrap_or("");
    Some((album, artist))
}

/// Sıradaki şarkı aynı albümün, albüm sırasıyla sonraki şarkısı mı? Öyleyse geçiş yapılmaz:
/// kesintisiz albümler (canlı kayıtlar, konsept albümler) boşluksuz kalır. Albüm adı ve albüm
/// sanatçısı (yoksa sanatçı) aynı, (disk, şarkı numarası) artıyor (disk etiketi yoksa 1). Albüm adı
/// ya da şarkı numarası olmayan şarkıda hayır.
pub fn album_continues(current: &TrackInfo, next: &TrackInfo) -> bool {
    fn order(track: &TrackInfo) -> Option<(u32, u32)> {
        Some((track.disc_number.unwrap_or(1), track.track_number?))
    }
    match (
        album_key(current),
        album_key(next),
        order(current),
        order(next),
    ) {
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

    /// Akıllı geçiş, kuyruğun yerinde: kuyruktaki son `frames` kare gelen şarkının başıyla
    /// ([`mix_in_place`]; `switch`, `ratio` orada) karıştırılır ve kuyrukta kalır, öncesi `out`'a
    /// geçer. Kopya yok: bellek kuyruğun kendisi ve gelen şarkının başı kadardır.
    pub fn blend_last(
        &mut self,
        frames: usize,
        channels: usize,
        incoming: &[Sample],
        switch: usize,
        ratio: f64,
        out: &mut Vec<Sample>,
    ) {
        let overlap = frames.saturating_mul(channels).min(self.held.len());
        let before = self.held.len() - overlap;
        out.extend(self.held.drain(..before));
        mix_in_place(
            self.held.make_contiguous(),
            incoming,
            channels,
            switch,
            ratio,
        );
    }

    /// Kuyruğun başından en çok `samples` örneği `out`'a geçirir (sıradaki şarkı beklenirken
    /// bekletilen son azar azar çalınır). `samples` kanal sayısının katı olmalıdır.
    pub fn release(&mut self, samples: usize, out: &mut Vec<Sample>) {
        let samples = samples.min(self.held.len());
        out.extend(self.held.drain(..samples));
    }

    /// Kuyruktakilerin hepsini `out`'a geçirir.
    pub fn take(&mut self, out: &mut Vec<Sample>) {
        out.extend(self.held.drain(..));
    }

    /// Kuyruk boşken ayrılmış belleği `keep` örneğe kadar bırakır (geçiş kapatılınca; açıkken
    /// her şarkının sonu için yine gerektiğinden tutulur).
    pub fn trim(&mut self, keep: usize) {
        if self.held.is_empty() {
            self.held.shrink_to(keep);
        }
    }

    /// Kuyruğun ayırdığı bellek (örnek).
    pub fn capacity(&self) -> usize {
        self.held.capacity()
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
    fn akilli_gecis_kipinde_duz_gecis_suresi_sifir_bekletme_iki_saniye() {
        let control = CrossfadeControl::new(0);
        control.set_planned_only(true);
        let fade = control.snapshot();
        assert_eq!(
            fade,
            CrossfadeSettings {
                seconds: 0,
                planned_only: true
            }
        );
        assert!(fade.active());
        // Kuyruk planlı geçiş için 2 sn bekletilir, ama düz geçiş yoktur.
        assert_eq!(fade.frames(8_000), 16_000);
        assert_eq!(fade.flat_seconds(), 0);
        // Düz süre verilse de akıllı geçiş kipinde düz geçiş yapılmaz.
        control.set(5);
        assert_eq!(control.snapshot().flat_seconds(), 0);
        assert_eq!(control.frames(8_000), 40_000);
        control.set_planned_only(false);
        assert_eq!(control.snapshot().flat_seconds(), 5);
        control.set(0);
        assert!(!control.active());
        assert_eq!(control.snapshot().flat_seconds(), 0);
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
            genre: None,
            year: None,
            codec: "flac".into(),
            sample_rate: 44_100,
            channels: 2,
            channel_layout: None,
            own_mp3_trim: false,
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

    #[test]
    fn albumun_sirasi_once_siranin_bilgisinden_etiketsizde_hic_denmez() {
        let one = track(Some("Albüm"), Some("Sanatçı"), None, Some(1));
        let two = track(Some("Albüm"), Some("Sanatçı"), None, Some(2));
        let other = track(Some("Başka"), Some("Sanatçı"), None, Some(1));
        // Sıra albüm sırasıysa (arayüz bildirir; `LoudnessControl::album_in_order`) aynı albümün
        // her ardışık şarkısı albüm sırasıdır: tekrar açıkken sondan başa dönüş de.
        assert!(album_order(true, &one, &two));
        assert!(album_order(true, &two, &one), "tekrar: son → ilk");
        // Sıra bilgisi yoksa (karışık sıra, çalma listesi) şarkı çiftine bakılır.
        assert!(album_order(false, &one, &two));
        assert!(!album_order(false, &two, &one));
        assert!(!album_order(true, &one, &other), "başka albüm hiçbir zaman");
        // Etiketsiz dosyalar (albüm adı yok ya da boş) aynı albüm sayılmaz: sıra bilgisi
        // yanlışlıkla açık olsa da geçiş yapılır.
        for (a, b) in [(None, None), (Some(""), Some("")), (Some("  "), Some("  "))] {
            let x = track(a, None, None, Some(1));
            let y = track(b, None, None, Some(2));
            assert!(!album_order(false, &x, &y), "{a:?}");
            assert!(!album_order(true, &x, &y), "{a:?}");
        }
        let untagged = track(None, Some("Sanatçı"), None, None);
        assert!(!album_order(true, &one, &untagged));
        assert!(!album_order(true, &untagged, &one));
    }

    #[test]
    fn bekletme_bellegi_sinirli_olagan_aygitta_tam_sure() {
        let control = CrossfadeControl::new(MAX_SECONDS);
        // Olağan aygıtlarda (48 kHz stereo, 192 kHz stereo, 48 kHz 7.1) tam 10 sn.
        assert_eq!(control.hold_frames(48_000, 2), 480_000);
        assert_eq!(control.hold_frames(192_000, 2), 1_920_000);
        assert_eq!(control.hold_frames(48_000, 8), 480_000);
        // 192 kHz 7.1: 10 sn 15,4 milyon örnek (123 MB) olurdu; sınır uygulanır.
        let frames = control.hold_frames(192_000, 8);
        assert!(frames * 8 <= MAX_HOLD_SAMPLES);
        assert!(frames < 1_920_000 && frames > 192_000, "{frames}");
        assert_eq!(MAX_HOLD_SAMPLES * std::mem::size_of::<Sample>(), 32_000_000);
        assert_eq!(CrossfadeControl::default().hold_frames(192_000, 8), 0);
        assert_eq!(control.hold_frames(48_000, 0), 0);
    }

    #[test]
    fn kisa_gelen_sarkida_gecis_yarisina_kisalir() {
        // Gelen şarkı geçişten kısaysa (çözülürken bitti) geçiş onun yarısını geçmez: şarkının
        // girişi ve sıradakine çıkışı üst üste binmez.
        assert_eq!(overlap_for_incoming(8_000, 4_000, true), 2_000);
        assert_eq!(overlap_for_incoming(8_000, 8_001, true), 4_000);
        assert_eq!(overlap_for_incoming(8_000, 0, true), 0);
        // Bitmediyse (en az geçiş kadar uzun) geçiş aynen.
        assert_eq!(overlap_for_incoming(8_000, 8_000, false), 8_000);
        assert_eq!(overlap_for_incoming(8_000, 20_000, true), 8_000);
    }

    #[test]
    fn kuyrugun_sonu_yerinde_karisir_oncesi_gecer() {
        let mut hold = TailHold::default();
        let mut out = Vec::new();
        let samples: Vec<Sample> = (0..12).map(f64::from).collect();
        hold.push(&samples, 12, &mut out);
        assert!(out.is_empty());
        let incoming = [0.5, -0.5, 0.25, -0.25, 1.0, -1.0];
        hold.blend_last(3, 2, &incoming, 1, 2.0, &mut out);
        assert_eq!(out, samples[..6], "geçişten önceki kareler aynen");
        let mut expected = Vec::new();
        mix(&samples[6..], &incoming, 2, 1, 2.0, &mut expected);
        let mut rest = Vec::new();
        hold.take(&mut rest);
        assert_eq!(rest, expected);
        // Kuyruktan uzun istenirse kuyruğun hepsi karışır.
        let mut hold = TailHold::default();
        hold.push(&samples[..4], 4, &mut out);
        let mut before = Vec::new();
        hold.blend_last(10, 2, &[], 0, 1.0, &mut before);
        assert!(before.is_empty());
        assert_eq!(hold.len(), 4);
    }

    #[test]
    fn gecis_kapatilinca_kuyrugun_bellegi_birakilir() {
        let mut hold = TailHold::default();
        let mut out = Vec::new();
        hold.push(&vec![0.0; 100_000], 80_000, &mut out);
        assert!(hold.capacity() >= 80_000);
        hold.trim(0);
        assert!(hold.capacity() >= 80_000, "doluyken dokunulmaz");
        hold.take(&mut out);
        hold.trim(0);
        assert_eq!(hold.capacity(), 0);
    }

    #[test]
    fn kuyruk_bastan_azar_azar_birakilir() {
        let mut hold = TailHold::default();
        let mut out = Vec::new();
        hold.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 6, &mut out);
        hold.release(2, &mut out);
        assert_eq!(out, [1.0, 2.0]);
        hold.release(10, &mut out);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert!(hold.is_empty());
    }

    #[test]
    fn yerinde_karisim_kopyali_karisimla_ayni() {
        let outgoing: Vec<Sample> = (0..10).map(|i| f64::from(i) * 0.1).collect();
        let incoming = [0.3, -0.2, 0.1, 0.4];
        let mut copied = Vec::new();
        mix(&outgoing, &incoming, 2, 2, 1.7, &mut copied);
        let mut in_place = outgoing.clone();
        mix_in_place(&mut in_place, &incoming, 2, 2, 1.7);
        assert_eq!(copied, in_place);
    }
}
