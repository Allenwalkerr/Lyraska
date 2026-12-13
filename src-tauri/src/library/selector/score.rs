//! Seçicinin puan terimleri ve ağırlıkları (`docs/dj/SECIM-ARASTIRMASI.md` §7.2).
//!
//! Her terim 0..1 arası ham değer verir; 0,5 "bilgi yok / nötr"dür. Ağırlıklar [`WEIGHTS`]'te, tek yerde.
//! Saf hesaptır: veritabanına, ses yoluna ya da saate dokunmaz (şimdiki zaman dışarıdan verilir).

use super::{EnergyCurve, FeatureCard};
use crate::analysis::key::MusicalKey;
use crate::audio::transition_plan::{alignment_block, AlignTraits, PlanConfig, SafeBlock};

/// Puan ağırlıkları. Hepsi **elle seçilmiş başlangıç değeridir**, ölçülmüş değil (S5 kör testi ve S6
/// öğrenen ağırlıklar bunları sınar; araştırma §7.4). Sıra kanıta göre: şarkının hedef eğriye uyumu ve
/// tempo en ağır (Kell: tempo kaymasız, adımlar eşit; Vande Veire: tempo penceresi); ton yumuşak ve
/// düşük (EDM'de ton etiketi kaygan, Faraldo 2017; ayrıca ton güvenle çarpılır); tını terimi 0, çünkü
/// tını vektörü henüz yok (S3) ve puana katılmıyor.
#[derive(Debug, Clone, Copy)]
pub struct Weights {
    /// Tempo penceresi (oktavdan bağımsız).
    pub tempo: f64,
    /// Camelot komşuluğu × ton güveni.
    pub key: f64,
    /// Önceki şarkıyla enerji sürekliliği.
    pub energy_continuity: f64,
    /// Zor çift cezasının çarpanı. 2: bir kırılma (ör. başka tempo kümesine geçiş) hedef eğriye
    /// uyumun kazancından pahalıdır; zor sentetik kütüphanede (4 tempo kümesi, LUFS −20…−6) %10 sınırını
    /// tutturan en küçük tam sayı (1'de %13'tü).
    pub hard_pair: f64,
    /// Tını yakınlığı. **0: tını vektörü yok (S3).** Çıktıda `timbre` `None` gelir.
    pub timbre: f64,
    /// Şarkının hedef enerji eğrisine uyumu.
    pub target_fit: f64,
    /// Tercih tahmini (tam dinleme / atlama).
    pub preference: f64,
    /// Keşif adımında hiç ya da az dinlenmiş şarkıya eklenen bonus. Bilerek hedef uyumundan (0,30)
    /// büyük: keşif adımı zaten kullanıcının ayırdığı pay (%15); orada bonus enerji uyumunu geçmezse
    /// yeni şarkı yalnızca enerjisi tam oturanlar arasında seçilir ve keşif adımı adı kalırdı. Eğriden
    /// sapma yine de enerji sürekliliği ve sonraki adımlarla geri çekilir.
    pub discovery: f64,
    /// Açılış şarkısında sakin giriş, kapanışta sakin çıkış bonusu (ilk ve son için ayrı ölçüt).
    pub boundary: f64,
    /// Aynı sanatçının son birkaç adım içinde yeniden çıkması cezasının en büyüğü (en yakın adımda).
    pub artist_repeat: f64,
    /// Geçişi motorun hizalayamayacağı (planlayıcının `Safe` diyeceği) çiftin cezası (S7 hafif ön
    /// denetim, [`transition_block`]). **Ölçümle seçildi** (`docs/dj/S7-ON-DENETIM.md`): GTZAN
    /// satırlarından kurulan kütüphanelerde ayar tohumlarında taranıp koruma şartlarını geçenlerden
    /// en küçüğü; sınama tohumlarında (11–15) güvenli geçiş %61,2 → %0 (G-hepsi), %78,4 → %0,7
    /// (G-dans). Tempo terimiyle (0,25) aynı ölçekte: %2–6 farkı tam puanı silmez, ama hizalanabilir
    /// bir seçenek varken onu öne alır.
    pub safe_transition: f64,
    /// Tohumlu çeşitlilik payının genliği: **yalnızca açılış şarkısına** (konum 0; başlangıç
    /// verilmişse etkisiz) tohumdan gelen 0..1 sayının bu katı eklenir; farklı tohum ("Set öner"e
    /// yeniden basmak) başka açılışla başka set kurar, sonraki adımlar puana sadık kalır. **Ölçümle
    /// seçildi** (`docs/dj/S7-ON-DENETIM.md`, Ek 1–3): ön denetim cezası tek başına tohumların
    /// setlerini aynı bırakıyordu; her adıma eklenen pay tercihi (en çok ~0,055) boğduğu için açılışa
    /// sınırlandı. Sabit kurulumda (`gtzan_tests::cesitlilik_ve_kapsam_sabit_kurulumda`) ortak şarkı
    /// G-hepsi 1,00 → 0,56, G-dans 1,00 → 0,60. Bedeli: açılışın enerjisi eğrinin başından biraz uzak
    /// (ortalama fark 0,008 → 0,036 ve 0,002 → 0,037).
    pub variety: f64,
}

pub const WEIGHTS: Weights = Weights {
    tempo: 0.25,
    key: 0.12,
    energy_continuity: 0.13,
    hard_pair: 2.0,
    timbre: 0.0,
    target_fit: 0.30,
    preference: 0.12,
    discovery: 0.35,
    boundary: 0.08,
    artist_repeat: 0.25,
    safe_transition: 0.2,
    variety: 0.5,
};

/// Bu orana kadar tempo farkı "tam uyumlu" sayılır (DJ'lerin pitch penceresi, YOL §3.2).
pub const TEMPO_FULL: f64 = 0.06;
/// Adaylar budanırken izin verilen en büyük (oktav sonrası) tempo farkı.
pub const TEMPO_PRUNE: f64 = 0.15;
/// Tempo puanı pencerenin dışında bu ölçekte üstel düşer (0,11 fark → ~0,37).
const TEMPO_DECAY: f64 = 0.05;
/// Enerji farkı bu değerde süreklilik puanı 0 olur.
const ENERGY_JUMP: f64 = 0.4;
/// Hedef eğriden bu kadar sapan şarkının uyum puanı 0 olur.
const FIT_SPAN: f64 = 0.4;
/// Tercih tahmini için gereken en az gözlem (tam + atlama); altında nötr.
pub const PREF_MIN_OBS: u32 = 3;
/// Bu kadar dinlemenin altı "yeni" (keşif adayı) sayılır.
pub const DISCOVERY_MAX_PLAYS: u32 = 3;
/// Ölçü güveni bunun altındaysa çift zordur.
const METER_LOW: f32 = 0.5;
/// LUFS sıçraması bunu aşarsa çift zordur (LU).
const LUFS_JUMP: f64 = 6.0;
/// Açılış/kapanışta sakin giriş ya da çıkış sayılan en kısa süre (saniye).
pub const QUIET_EDGE_SECS: f64 = 8.0;

/// İki tempo arasındaki bağıl fark, oktav (yarı/iki kat) sayılmadan; ve kaç oktav kaydığı
/// (`b ≈ a·2^octave`). Biri bilinmiyorsa `None`.
pub fn tempo_relation(a: Option<f64>, b: Option<f64>) -> Option<(f64, i32)> {
    let (a, b) = (a?, b?);
    if !(a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0) {
        return None;
    }
    let d = (b / a).ln();
    let octave = (d / std::f64::consts::LN_2).round();
    let folded = d - octave * std::f64::consts::LN_2;
    Some((folded.abs().exp() - 1.0, octave as i32))
}

/// Tempo puanı: pencerenin içinde tam, dışında hızla düşer; bilgi yoksa nötr.
pub fn tempo_score(relation: Option<(f64, i32)>) -> f64 {
    match relation {
        None => 0.5,
        Some((rel, _)) if rel <= TEMPO_FULL => 1.0,
        Some((rel, _)) => (-(rel - TEMPO_FULL) / TEMPO_DECAY).exp(),
    }
}

/// Camelot çarkındaki ilişki.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Same,
    /// Aynı sayı, öbür harf (göreli majör/minör).
    Relative,
    /// Aynı harf, sayı ±1.
    Neighbor,
    Distant,
}

/// Camelot yakınlığı (0..1) ve türü. Güvenden bağımsız ham uyum.
pub fn camelot_score(a: &MusicalKey, b: &MusicalKey) -> (f64, KeyKind) {
    let diff = i32::from(a.camelot) - i32::from(b.camelot);
    let ring = diff.rem_euclid(12);
    let distance = ring.min(12 - ring);
    let same_letter = a.minor == b.minor;
    let score = match (same_letter, distance) {
        (true, 0) => 1.0,
        (true, 1) => 0.85,
        (true, 2) => 0.5,
        (true, 3) => 0.25,
        (false, 0) => 0.9,
        (false, 1) => 0.45,
        (false, 2) => 0.2,
        _ => 0.0,
    };
    let kind = match (same_letter, distance) {
        (true, 0) => KeyKind::Same,
        (false, 0) => KeyKind::Relative,
        (true, 1) => KeyKind::Neighbor,
        _ => KeyKind::Distant,
    };
    (score, kind)
}

/// Ton puanı: ham uyum, iki tonun küçük güveniyle nötre (0,5) çekilir; güven yoksa etki sıfır.
/// İkinci değer tonların hesaba katılıp katılmadığıdır (katıldıysa ilişkinin türü).
pub fn key_score(a: &FeatureCard, b: &FeatureCard) -> (f64, Option<KeyKind>) {
    match (&a.key, &b.key) {
        (Some(ka), Some(kb)) if ka.is_confident() && kb.is_confident() => {
            let (raw, kind) = camelot_score(ka, kb);
            let confidence = f64::from(ka.confidence.min(kb.confidence));
            (0.5 + (raw - 0.5) * confidence, Some(kind))
        }
        _ => (0.5, None),
    }
}

/// Önceki şarkıyla enerji sürekliliği: fark küçüldükçe 1; enerji bilinmiyorsa nötr.
pub fn energy_continuity(a: Option<f64>, b: Option<f64>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => (1.0 - (a - b).abs() / ENERGY_JUMP).max(0.0),
        _ => 0.5,
    }
}

/// Şarkının hedef enerjiye uyumu; enerji bilinmiyorsa nötr.
pub fn target_fit(energy: Option<f64>, target: f64) -> f64 {
    energy.map_or(0.5, |e| (1.0 - (e - target).abs() / FIT_SPAN).max(0.0))
}

/// Ortalama enerji (0..1), kartta yoksa `None`.
pub fn card_energy(card: &FeatureCard) -> Option<f64> {
    card.energy
        .as_ref()
        .map(|e| f64::from(e.mean))
        .filter(|e| e.is_finite())
}

/// Hedef eğrinin değeri; konum 0..1.
pub fn curve_target(curve: EnergyCurve, position: f64) -> f64 {
    let x = position.clamp(0.0, 1.0);
    match curve {
        EnergyCurve::Flat => 0.55,
        EnergyCurve::Rising => 0.25 + 0.65 * x,
        EnergyCurve::Wave => 0.55 - 0.30 * (4.0 * std::f64::consts::PI * x).cos(),
        EnergyCurve::PeakMiddle => 0.25 + 0.65 * (std::f64::consts::PI * x).sin(),
        EnergyCurve::SinglePeak => {
            if x < 0.75 {
                0.25 + 0.65 * (x / 0.75)
            } else {
                0.90 - 0.50 * ((x - 0.75) / 0.25)
            }
        }
    }
}

/// Tercih tahmini (0..1) ve gerçek bir gözlemden gelip gelmediği. Beta(1,1) önsel: tam dinleme oranı
/// `(tam + 1) / (tam + atlama + 2)`; gözlem azsa nötr; açık beğeni yukarı çeker.
pub fn preference(card: &FeatureCard) -> (f64, bool) {
    let observed = card.full_plays + card.skips;
    let enough = observed >= PREF_MIN_OBS;
    let mut value = if enough {
        (f64::from(card.full_plays) + 1.0) / (f64::from(observed) + 2.0)
    } else {
        0.5
    };
    if card.feedback == Some(1) {
        value = (value + 0.3).min(1.0);
    }
    (value, enough || card.feedback == Some(1))
}

/// Son çalınmaya göre tekrar cezası (≥ 0): kısa ölçek saatler (üstel ömür 12 sa), uzun ölçek haftalar
/// (14 gün). Araştırma §1.3: iki ölçekli ceza.
pub fn repeat_penalty(card: &FeatureCard, now: i64) -> f64 {
    let Some(last) = card.last_played else {
        return 0.0;
    };
    let age = (now - last).max(0) as f64;
    0.25 * (-age / (12.0 * 3600.0)).exp() + 0.10 * (-age / (14.0 * 86_400.0)).exp()
}

/// Keşif adayı: yeterince dinlenmemiş ve "bir daha çalma" denmemiş.
pub fn is_discovery_candidate(card: &FeatureCard) -> bool {
    card.plays < DISCOVERY_MAX_PLAYS && card.feedback != Some(-1)
}

/// Kartın planlayıcıya göre özellikleri ([`AlignTraits`]). Kartta değişken tempo yok: ızgarası
/// değişken tempolu (ya da aksak, ölçü güveni düşük) şarkı hiçbir zaman "DJ'e hazır" değildir
/// (`grid_fit::assess`) ve planlayıcı hazır bayrağına ondan önce bakar; karar ve nedeni aynı çıkar.
/// Tempo yoksa ya da ızgara uydurulmamışsa (ölçüm hatası sonsuz) analiz eksik sayılır: planlayıcı da
/// yuvarlı tempoya düşmez.
pub fn align_traits(card: &FeatureCard) -> AlignTraits {
    let bpm = card
        .bpm
        .filter(|b| b.is_finite() && *b > 0.0)
        .unwrap_or(0.0);
    AlignTraits {
        bpm,
        complete: bpm > 0.0
            && card.bpm_rel_error.is_finite()
            && card.duration_secs.is_some_and(|d| d.is_finite() && d > 0.0)
            && card.meter.is_some(),
        dj_ready: Some(card.dj_ready),
        variable_tempo: false,
        aksak: card.aksak,
        meter: card.meter.unwrap_or(0),
        meter_confidence: card.meter_confidence.unwrap_or(0.0),
        bpm_rel_error: card.bpm_rel_error,
        intro_regular_bars: card.intro_regular_bars,
    }
}

/// `a → b` geçişini motorun planlayıcısı vuruşa hizalayamayacaksa nedeni (ürünün varsayılan ayarıyla:
/// hız eşitleme açık). Planlayıcının kendi kararıdır ([`alignment_block`]); `None` çiftin hizalı
/// planlanabileceğini söyler (giden şarkıda cümle başı bulunması şartıyla).
pub fn transition_block(a: &AlignTraits, b: &AlignTraits) -> Option<SafeBlock> {
    alignment_block(a, b, PlanConfig::default())
}

/// Çiftin zorluğu: neden listesi ve toplam ceza (≥ 0). Zor çift yasak değildir, cezalıdır (araştırma
/// §3.2: DJ'ler bilerek kırar, ama kırılma istenen yerde olmalı).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hardness {
    pub penalty: f64,
    pub reasons: Vec<&'static str>,
}

/// `a → b` geçişinin zorluğu. Bilinmeyen alan (ör. ölçü güveni yok) zorluk sayılmaz, ama
/// `dj_ready` kapalıysa sayılır (bilinmeyen = hazır değil).
pub fn pair_hardness(a: &FeatureCard, b: &FeatureCard) -> Hardness {
    let mut hard = Hardness::default();
    if matches!(tempo_relation(a.bpm, b.bpm), Some((rel, _)) if rel > TEMPO_FULL) {
        hard.penalty += 0.10;
        hard.reasons.push("tempo farkı %6'dan büyük");
    }
    if a.meter_confidence.is_some_and(|c| c < METER_LOW)
        || b.meter_confidence.is_some_and(|c| c < METER_LOW)
    {
        hard.penalty += 0.30;
        hard.reasons.push("ölçü güveni düşük");
    }
    if !a.dj_ready || !b.dj_ready {
        hard.penalty += 0.25;
        hard.reasons.push("vuruş ızgarası DJ'e hazır değil");
    }
    if let (Some(x), Some(y)) = (a.loudness_lufs, b.loudness_lufs) {
        let jump = (x - y).abs();
        if jump > LUFS_JUMP {
            hard.penalty += (0.10 + 0.05 * (jump - LUFS_JUMP)).min(0.30);
            hard.reasons.push("ses yüksekliği sıçraması");
        }
    }
    hard
}

/// Çift zor mu (en az bir neden var).
pub fn is_hard_pair(a: &FeatureCard, b: &FeatureCard) -> bool {
    !pair_hardness(a, b).reasons.is_empty()
}

/// Sanatçı adlarını ayıran ifadeler (ad küçük harfe katlandıktan ve iki yanına boşluk konduktan sonra).
const SEPARATORS: [&str; 14] = [
    " feat. ",
    " feat ",
    "(feat. ",
    "[feat. ",
    " ft. ",
    " ft ",
    "(ft. ",
    " featuring ",
    " & ",
    ",",
    ";",
    " ve ",
    " and ",
    " x ",
];

/// Karttaki sanatçı anahtarları: şarkı sanatçısı ve albüm sanatçısı; "feat./ft./&/,/ve/x" ile ayrılan
/// her ad ayrı anahtar; büyük-küçük harf ve Türkçe i/ı/İ/I farkı yok, baştaki "the" atılır. İki
/// şarkıda ortak anahtar varsa "aynı sanatçı" sayılır.
pub fn artist_keys(card: &FeatureCard) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for name in [card.artist.as_deref(), card.album_artist.as_deref()]
        .into_iter()
        .flatten()
    {
        let mut text = format!(" {} ", crate::audio::tag_meta::genre_key(name.trim()));
        for separator in SEPARATORS {
            text = text.replace(separator, "\u{1}");
        }
        for part in text.split('\u{1}') {
            let part = part.trim_matches(|c: char| c.is_whitespace() || "()[]".contains(c));
            let part = part.strip_prefix("the ").unwrap_or(part).trim();
            if !part.is_empty() && !keys.iter().any(|k| k == part) {
                keys.push(part.to_owned());
            }
        }
    }
    keys
}
