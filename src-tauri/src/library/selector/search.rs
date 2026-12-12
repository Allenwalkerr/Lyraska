//! Işın araması (araştırma §7.3): her konumda en iyi `beam_width` kısmi sıra yaşar. Tam çizge
//! kurulmaz; her konum için şarkı puanına göre bir kısa liste çıkar, durumlar yalnızca onu gezer.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::explain::{explain, Facts, Role, Transition};
use super::score::{
    self, align_traits, artist_keys, card_energy, is_discovery_candidate, pair_hardness,
    preference, repeat_penalty, tempo_relation, tempo_score, transition_block, Weights,
    QUIET_EDGE_SECS, TEMPO_PRUNE,
};
use super::{Lock, ScoreParts, SelectError, SelectedSet, SelectionRequest, SetLength, Step};
use crate::audio::transition_plan::{AlignTraits, PlanConfig};
use crate::library::feature_card::FeatureCard;

/// Işın durumu: puan, sıra, kullanılmış kayıt grupları (bit kümesi).
type Beam = (f64, Vec<usize>, Vec<u64>);

/// Her konumda durumların gezdiği kısa listenin boyu.
const SHORTLIST: usize = 600;
/// Kısa liste seçiminde şarkı puanına eklenen tohumlu oynaklık: farklı tohum farklı küme verir.
const SHORTLIST_JITTER: f64 = 0.06;
/// Bir setin en çok şarkı sayısı (kötü niyetli ya da hatalı büyük istek bellek yemesin).
pub const MAX_TRACKS: usize = 2000;
/// İki dosyanın süresi bu kadar saniyeden az farklıysa (ve sanatçı + başlık aynıysa) aynı kayıttır.
const SAME_RECORDING_SECS: f64 = 2.0;
/// Şarkının süresi bilinmiyorsa set süresi hesabında varsayılan (saniye).
const DEFAULT_DURATION_SECS: f64 = 240.0;
/// Süre isteğinde en çok bu kadar yeniden deneme (şarkı sayısı düzeltmesi).
const DURATION_RETRIES: usize = 2;
/// Bu kadar adım geriye aynı sanatçı aday olmaz (ilk kademe) ve ceza alır: M3 "5 ardışık şarkıda
/// aynı sanatçı yok" (yol haritası M3; şarkı ve kendinden önceki 4 şarkı).
const ARTIST_WINDOW: usize = 4;

/// İş sayacı (yalnızca testlerde): adım puanı ve kısa liste puanı kaç kez hesaplandı. Süre bütçesi
/// testleri duvar saatine değil buna bakar (`docs/BILGI-BIRIKIMI.md`: paralel testte süre oynar).
#[cfg(test)]
pub(super) mod work {
    use std::cell::Cell;

    thread_local! {
        static STEPS: Cell<u64> = const { Cell::new(0) };
        static SONGS: Cell<u64> = const { Cell::new(0) };
    }

    pub(super) fn step() {
        STEPS.with(|c| c.set(c.get() + 1));
    }

    pub(super) fn song() {
        SONGS.with(|c| c.set(c.get() + 1));
    }

    /// (adım puanı, kısa liste puanı) sayıları; sıfırlar.
    pub fn take() -> (u64, u64) {
        (STEPS.with(|c| c.replace(0)), SONGS.with(|c| c.replace(0)))
    }
}

/// Süreyi "6 sa 40 dk" / "45 dk" biçiminde yazar (dakikaya yuvarlanır).
fn hours_minutes(secs: f64) -> String {
    let minutes = (secs.max(0.0) / 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} dk"),
        (h, 0) => format!("{h} sa"),
        (h, m) => format!("{h} sa {m} dk"),
    }
}

/// SplitMix64 bitleri karıştırıcısı (tohumlu, kütüphanesiz rastgelelik).
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 0..1 arası kayan sayı.
fn unit(x: u64) -> f64 {
    (mix(x) >> 11) as f64 / (1u64 << 53) as f64
}

/// Dizgenin FNV-1a özeti (şarkı başına sabit tohum payı).
/// Başlık karşılaştırma anahtarı: büyük-küçük harf ve Türkçe i/ı farkı yok.
fn fold_title(title: &str) -> String {
    crate::audio::tag_meta::genre_key(title.trim())
}

/// Dizgenin FNV-1a özeti (şarkı başına sabit tohum payı).
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// Bir kartın önceden hesaplanmış, konumdan bağımsız değerleri.
struct Prep<'a> {
    card: &'a FeatureCard,
    /// Sanatçı anahtarlarının numaraları (sanatçı ve albüm sanatçısı; "feat." vb. ayrılmış).
    artists: Vec<u32>,
    /// Aynı kaydın (farklı dosyalardaki) kopyaları aynı grup numarasını taşır.
    group: usize,
    energy: Option<f64>,
    preference: f64,
    repeat: f64,
    is_new: bool,
    hash: u64,
    /// Planlayıcının çift kararı için özellikler.
    traits: AlignTraits,
}

/// Aynı kaydın anahtarı: sanatçı anahtarları ve katlanmış başlık.
type RecordingKey = (Vec<u32>, String);
/// Bir kayıt anahtarına uyan dosyalar: (süre, grup numarası).
type RecordingMembers = Vec<(Option<f64>, usize)>;

/// Bir aramanın sonucu: sıra, aranan uzunluk ve o aramanın keşif adımları.
#[derive(Clone, Default)]
struct Attempt {
    path: Vec<usize>,
    n: usize,
    discovery: HashSet<usize>,
}

/// Araştırmanın tek çalışması için sabitler.
struct Solver<'a> {
    cards: &'a [FeatureCard],
    preps: Vec<Prep<'a>>,
    request: &'a SelectionRequest,
    w: &'a Weights,
    /// Eleğe girmiş (analizli, tempolu, yakın zamanda çalınmamış, reddedilmemiş) kartlar.
    eligible: Vec<usize>,
    /// Konum → sabit şarkı (başlangıç, kilitler, öncekilerden korunanlar).
    fixed: BTreeMap<usize, usize>,
    /// Kullanıcıdan gelen (başlangıç + kilit) konumlar.
    user_locked: HashSet<usize>,
    /// Konum → o konumda seçilmeyecek şarkı.
    banned: HashMap<usize, usize>,
    /// Önceki bir setten korunan adımların keşif işareti (`replace_step`).
    kept_discovery: Vec<usize>,
    n_groups: usize,
    discovery_steps: HashSet<usize>,
}

/// İki sanatçı anahtarı listesi ortak bir ad taşıyor mu.
fn shares(a: &[u32], b: &[u32]) -> bool {
    a.iter().any(|x| b.contains(x))
}

/// Aday bir aday sayılacak kadar geçerli tempoya sahip mi.
fn has_tempo(card: &FeatureCard) -> bool {
    card.bpm.is_some_and(|b| b.is_finite() && b > 0.0)
}

pub(super) fn solve(
    cards: &[FeatureCard],
    request: &SelectionRequest,
    pins: &[Lock],
    banned: &[Lock],
    kept_discovery: &[usize],
) -> Result<SelectedSet, SelectError> {
    solve_with(
        cards,
        request,
        pins,
        banned,
        kept_discovery,
        &score::WEIGHTS,
    )
}

/// [`solve`], ağırlıklar elle verilerek (testler "bozuk seçici" kurar).
pub(super) fn solve_with(
    cards: &[FeatureCard],
    request: &SelectionRequest,
    pins: &[Lock],
    banned: &[Lock],
    kept_discovery: &[usize],
    weights: &Weights,
) -> Result<SelectedSet, SelectError> {
    let wants = match request.length {
        SetLength::Tracks(k) => k > 0,
        SetLength::Seconds(t) => t.is_finite() && t > 0.0,
    };
    if !wants {
        return Err(SelectError::EmptyRequest);
    }
    let index: HashMap<&str, usize> = cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.path.as_str(), i))
        .collect();
    let lookup = |path: &str| {
        index
            .get(path)
            .copied()
            .ok_or_else(|| SelectError::UnknownTrack(path.to_owned()))
    };

    let mut fixed: BTreeMap<usize, usize> = BTreeMap::new();
    let mut user_locked = HashSet::new();
    let mut place = |position: usize, card: usize, user: bool| {
        if fixed.get(&position).is_some_and(|&c| c != card) {
            return Err(SelectError::ConflictingLocks);
        }
        fixed.insert(position, card);
        if user {
            user_locked.insert(position);
        }
        Ok(())
    };
    if let Some(start) = &request.start {
        place(0, lookup(start)?, true)?;
    }
    for lock in &request.locks {
        place(lock.position, lookup(&lock.path)?, true)?;
    }
    for pin in pins {
        place(pin.position, lookup(&pin.path)?, false)?;
    }
    let distinct: HashSet<usize> = fixed.values().copied().collect();
    if distinct.len() != fixed.len() {
        return Err(SelectError::ConflictingLocks);
    }
    let mut banned_map = HashMap::new();
    // Aday olmayan şarkının yasağı anlamsızdır (ör. havuz değişti, eski şarkı havuz dışında): atlanır.
    for b in banned {
        if let Some(&card) = index.get(b.path.as_str()) {
            banned_map.insert(b.position, card);
        }
    }

    let solver = Solver::new(
        cards,
        request,
        weights,
        fixed,
        user_locked,
        banned_map,
        kept_discovery.to_vec(),
    );
    solver.run()
}

impl<'a> Solver<'a> {
    fn new(
        cards: &'a [FeatureCard],
        request: &'a SelectionRequest,
        w: &'a Weights,
        fixed: BTreeMap<usize, usize>,
        user_locked: HashSet<usize>,
        banned: HashMap<usize, usize>,
        kept_discovery: Vec<usize>,
    ) -> Self {
        let mut names: HashMap<String, u32> = HashMap::new();
        // Aynı kayıt: (sanatçı anahtarları, katlanmış başlık) → o ada sahip (süre, grup) listesi.
        let mut recordings: HashMap<RecordingKey, RecordingMembers> = HashMap::new();
        let mut n_groups = 0;
        let preps: Vec<Prep<'a>> = cards
            .iter()
            .map(|card| {
                let mut artists: Vec<u32> = artist_keys(card)
                    .into_iter()
                    .map(|key| {
                        let next = names.len() as u32;
                        *names.entry(key).or_insert(next)
                    })
                    .collect();
                artists.sort_unstable();
                artists.dedup();
                let title = fold_title(&card.title);
                let duration = card.duration_secs.filter(|d| d.is_finite());
                let key =
                    (!artists.is_empty() && !title.is_empty()).then(|| (artists.clone(), title));
                let found = key.as_ref().and_then(|k| {
                    recordings
                        .get(k)?
                        .iter()
                        .find_map(|&(other, g)| match (other, duration) {
                            (Some(a), Some(b)) if (a - b).abs() <= SAME_RECORDING_SECS => Some(g),
                            (None, None) => Some(g),
                            _ => None,
                        })
                });
                let group = found.unwrap_or_else(|| {
                    let g = n_groups;
                    n_groups += 1;
                    if let Some(k) = key {
                        recordings.entry(k).or_default().push((duration, g));
                    }
                    g
                });
                Prep {
                    card,
                    artists,
                    group,
                    energy: card_energy(card),
                    preference: preference(card).0,
                    repeat: repeat_penalty(card, request.now),
                    is_new: is_discovery_candidate(card),
                    hash: fnv(&card.path),
                    traits: align_traits(card),
                }
            })
            .collect();
        let reserved: HashSet<usize> = fixed.values().map(|&c| preps[c].group).collect();
        let eligible = (0..cards.len())
            .filter(|&i| !reserved.contains(&preps[i].group))
            .filter(|&i| {
                let c = &cards[i];
                c.analyzed
                    && has_tempo(c)
                    && c.feedback != Some(-1)
                    && c.last_played
                        .is_none_or(|t| request.now - t >= request.recent_exclusion_secs)
            })
            .collect();
        Self {
            cards,
            preps,
            request,
            w,
            eligible,
            fixed,
            user_locked,
            banned,
            kept_discovery,
            n_groups,
            discovery_steps: HashSet::new(),
        }
    }

    /// İstenen uzunluk, sınırlanmadan: sayı isteğinde sayı; süre isteğinde ortalama süreyle kestirim.
    fn raw_length(&self) -> usize {
        match self.request.length {
            SetLength::Tracks(k) => k,
            SetLength::Seconds(t) => (t / self.average_duration()).round().max(1.0) as usize,
        }
    }

    /// İsteğin şarkı tavanı (sayı ya da süre isteği fark etmez), mutlak tavanı aşmaz.
    fn max_tracks(&self) -> usize {
        self.request.max_tracks.clamp(1, MAX_TRACKS)
    }

    /// Sete sığabilecek en çok şarkı: uygun adaylar + sabitler, tavanı aşmaz.
    fn capacity(&self) -> usize {
        (self.eligible.len() + self.fixed.len()).min(self.max_tracks())
    }

    /// Uzunluğu kilitlerin son konumuyla alttan, kütüphane ve tavanla üstten sınırlar.
    fn clamp_length(&self, n: usize) -> usize {
        // Süre isteğinde kilitler uzunluğu belirler; sayı isteğinde kilit dışarıda kalırsa hata verilir.
        let floor = match self.request.length {
            SetLength::Seconds(_) => self.fixed.keys().next_back().map_or(0, |&p| p + 1),
            SetLength::Tracks(_) => 0,
        };
        n.max(floor).min(self.capacity()).max(1)
    }

    fn average_duration(&self) -> f64 {
        let (sum, count) = self
            .eligible
            .iter()
            .chain(self.fixed.values())
            .filter_map(|&i| self.cards[i].duration_secs)
            .filter(|d| d.is_finite() && *d > 0.0)
            .fold((0.0, 0usize), |(s, n), d| (s + d, n + 1));
        if count == 0 {
            DEFAULT_DURATION_SECS
        } else {
            sum / count as f64
        }
    }

    /// `n` şarkılık arama; aday yetmeyip sıra kısa kalırsa eğri gerçek uzunluğa göre yeniden aranır.
    fn search_fit(&mut self, n: usize) -> Attempt {
        let mut n = n;
        let mut attempt = Attempt::default();
        for _ in 0..3 {
            let path = self.search(n);
            attempt = Attempt {
                path,
                n,
                discovery: self.discovery_steps.clone(),
            };
            if attempt.path.len() >= n || attempt.path.is_empty() {
                break;
            }
            n = attempt.path.len();
        }
        attempt
    }

    fn run(mut self) -> Result<SelectedSet, SelectError> {
        let raw = self.raw_length();
        if self.eligible.is_empty() && self.fixed.len() < raw.min(self.max_tracks()) {
            return Err(SelectError::NoCandidates);
        }
        let n = self.clamp_length(raw);
        if let Some((&pos, _)) = self.fixed.iter().find(|(&p, _)| p >= n) {
            return Err(SelectError::LockOutOfRange(pos));
        }
        let mut best = self.search_fit(n);
        if let SetLength::Seconds(target) = self.request.length {
            // Süreler eşit olmadığından şarkı sayısı bir iki kez düzeltilir; hedefe en yakın sonuç kalır.
            let avg = self.average_duration();
            let mut last = best.clone();
            for _ in 0..DURATION_RETRIES {
                let total = self.duration(&last.path);
                if (total - target).abs() <= avg / 2.0 || total <= 0.0 {
                    break;
                }
                let next =
                    self.clamp_length(((last.n as f64) * target / total).round().max(1.0) as usize);
                if next == last.n {
                    break;
                }
                last = self.search_fit(next);
                if (self.duration(&last.path) - target).abs()
                    < (self.duration(&best.path) - target).abs()
                {
                    best = last.clone();
                }
            }
        }
        // Keşif adımları, seçilen denemeyle birlikte tutulur (son deneme olmayabilir).
        self.discovery_steps = best.discovery.clone();
        Ok(self.finish(&best.path, best.n, raw))
    }

    fn duration(&self, path: &[usize]) -> f64 {
        path.iter()
            .filter_map(|&i| self.cards[i].duration_secs)
            .filter(|d| d.is_finite())
            .sum()
    }

    /// Konumun set içindeki yeri (0..1).
    fn fraction(i: usize, n: usize) -> f64 {
        if n > 1 {
            i as f64 / (n - 1) as f64
        } else {
            0.0
        }
    }

    /// Keşif adımlarını tohumla seçer: serbest konumların `exploration` oranı, ilk konum hariç.
    fn pick_discovery(&mut self, n: usize) {
        let mut free: Vec<usize> = (1..n).filter(|p| !self.fixed.contains_key(p)).collect();
        free.sort_by_key(|&p| mix(self.request.seed ^ 0xD15C ^ (p as u64).rotate_left(17)));
        let want = (self.request.exploration.clamp(0.0, 1.0) * free.len() as f64).round() as usize;
        free.truncate(want);
        self.discovery_steps = free.into_iter().collect();
        self.discovery_steps
            .extend(self.kept_discovery.iter().copied());
    }

    /// Şarkının konumdan bağımsız-çift olmayan payı: hedefe uyum, tercih, tekrar, keşif, sınır bonusu.
    fn song_part(&self, cur: usize, i: usize, n: usize, parts: &mut ScoreParts) {
        let p = &self.preps[cur];
        let target = self.request.curve.target(Self::fraction(i, n));
        parts.target_fit = self.w.target_fit * score::target_fit(p.energy, target);
        parts.preference = self.w.preference * p.preference;
        parts.repeat = -p.repeat;
        if self.discovery_steps.contains(&i) && p.is_new {
            parts.discovery = self.w.discovery;
        }
        let card = p.card;
        let quiet_in = card.energy.is_some_and(|e| e.intro_secs >= QUIET_EDGE_SECS);
        let quiet_out = card.energy.is_some_and(|e| e.outro_secs >= QUIET_EDGE_SECS);
        if (i == 0 && quiet_in) || (i + 1 == n && quiet_out) {
            parts.boundary = self.w.boundary;
        }
    }

    /// Bir adımın bütün puanı: `history` o ana kadarki sıra, `cur` eklenen şarkı.
    fn step_parts(&self, history: &[usize], cur: usize, i: usize, n: usize) -> ScoreParts {
        #[cfg(test)]
        work::step();
        let mut parts = ScoreParts::default();
        self.song_part(cur, i, n, &mut parts);
        let p = &self.preps[cur];
        if let Some(&prev) = history.last() {
            let q = &self.preps[prev];
            parts.tempo = self.w.tempo * tempo_score(tempo_relation(q.card.bpm, p.card.bpm));
            parts.key = self.w.key * score::key_score(q.card, p.card).0;
            parts.energy_continuity =
                self.w.energy_continuity * score::energy_continuity(q.energy, p.energy);
            parts.hard_pair = -self.w.hard_pair * pair_hardness(q.card, p.card).penalty;
            if self.w.safe_transition != 0.0 && transition_block(&q.traits, &p.traits).is_some() {
                parts.transition = -self.w.safe_transition;
            }
        }
        if let Some(distance) = history
            .iter()
            .rev()
            .take(ARTIST_WINDOW)
            .position(|&h| shares(&self.preps[h].artists, &p.artists))
        {
            parts.artist = -self.w.artist_repeat / (distance + 1) as f64;
        }
        if self.w.variety != 0.0 && i == 0 {
            parts.variety =
                self.w.variety * unit(self.request.seed ^ p.hash ^ 0x5EED ^ (i as u64) << 40);
        }
        parts.total = parts.tempo
            + parts.key
            + parts.energy_continuity
            + parts.hard_pair
            + parts.preference
            + parts.target_fit
            + parts.repeat
            + parts.artist
            + parts.discovery
            + parts.boundary
            + parts.transition
            + parts.variety;
        parts
    }

    /// Konumun kısa listesi: şarkı puanı + tohumlu oynaklığa göre en iyi `SHORTLIST` aday.
    fn shortlist(&self, i: usize, n: usize) -> Vec<usize> {
        let usable = |c: &&usize| self.banned.get(&i) != Some(*c);
        if self.eligible.len() <= SHORTLIST {
            return self.eligible.iter().filter(usable).copied().collect();
        }
        let mut keyed: Vec<(f64, usize)> = self
            .eligible
            .iter()
            .filter(usable)
            .map(|&c| {
                #[cfg(test)]
                work::song();
                let mut parts = ScoreParts::default();
                self.song_part(c, i, n, &mut parts);
                let song = parts.target_fit
                    + parts.preference
                    + parts.repeat
                    + parts.discovery
                    + parts.boundary;
                let jitter = unit(self.request.seed ^ self.preps[c].hash ^ (i as u64) << 40);
                (song + SHORTLIST_JITTER * jitter, c)
            })
            .collect();
        let cut = SHORTLIST.min(keyed.len());
        if cut < keyed.len() {
            keyed.select_nth_unstable_by(cut, |a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            keyed.truncate(cut);
        }
        keyed.into_iter().map(|(_, c)| c).collect()
    }

    /// Işın araması. Kütüphane yetmezse sıra istenenden kısa kalır.
    fn search(&mut self, n: usize) -> Vec<usize> {
        self.pick_discovery(n);
        let width = self.request.beam_width.max(1);
        let words = self.n_groups.div_ceil(64).max(1);
        let mut beam: Vec<Beam> = vec![(0.0, Vec::new(), vec![0u64; words])];
        for i in 0..n {
            let fixed = self.fixed.get(&i).copied();
            let mut next: Vec<(f64, usize, usize)> = Vec::new();
            // Kademeler: 0 normal (sanatçı son 4 adımda yok); 1 tempo budaması ve kısa liste yok,
            // sanatçı yalnızca art arda yasak (pencerenin kalanı cezalı); 2 ayrıca sanatçı serbest.
            for level in 0..3 {
                let list = match fixed {
                    Some(c) => vec![c],
                    None if level == 0 => self.shortlist(i, n),
                    None => self
                        .eligible
                        .iter()
                        .filter(|&&c| self.banned.get(&i) != Some(&c))
                        .copied()
                        .collect(),
                };
                let artist_window = if level == 0 { ARTIST_WINDOW } else { 1 };
                for (s, (score, path, used)) in beam.iter().enumerate() {
                    let prev = path.last().map(|&p| &self.preps[p]);
                    for &c in &list {
                        if fixed.is_none() {
                            let cand = &self.preps[c];
                            if used[cand.group / 64] >> (cand.group % 64) & 1 == 1 {
                                continue;
                            }
                            if level < 2
                                && path
                                    .iter()
                                    .rev()
                                    .take(artist_window)
                                    .any(|&h| shares(&cand.artists, &self.preps[h].artists))
                            {
                                continue;
                            }
                            if let Some(prev) = prev {
                                if level == 0
                                    && tempo_relation(prev.card.bpm, cand.card.bpm)
                                        .is_some_and(|(rel, _)| rel > TEMPO_PRUNE)
                                {
                                    continue;
                                }
                            }
                        }
                        let total = self.step_parts(path, c, i, n).total;
                        next.push((score + total, s, c));
                    }
                }
                if !next.is_empty() || fixed.is_some() {
                    break;
                }
            }
            if next.is_empty() {
                break;
            }
            next.sort_unstable_by(|a, b| {
                b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
            });
            next.truncate(width);
            beam = next
                .into_iter()
                .map(|(score, s, c)| {
                    let mut path = beam[s].1.clone();
                    path.push(c);
                    let mut used = beam[s].2.clone();
                    let group = self.preps[c].group;
                    used[group / 64] |= 1 << (group % 64);
                    (score, path, used)
                })
                .collect();
        }
        beam.into_iter()
            .next()
            .map(|(_, path, _)| path)
            .unwrap_or_default()
    }

    /// Yolu açıklamalı sete çevirir.
    fn finish(&self, path: &[usize], n: usize, raw: usize) -> SelectedSet {
        let n = n.max(1);
        let mut steps = Vec::with_capacity(path.len());
        let mut hard_pairs = 0;
        let mut safe_transitions = 0;
        for (i, &c) in path.iter().enumerate() {
            let parts = self.step_parts(&path[..i], c, i, n);
            let prev = i.checked_sub(1).map(|j| &self.cards[path[j]]);
            let card = &self.cards[c];
            let hardness = prev.map(|p| pair_hardness(p, card)).unwrap_or_default();
            let hard = !hardness.reasons.is_empty();
            hard_pairs += usize::from(hard);
            let block = i
                .checked_sub(1)
                .and_then(|j| transition_block(&self.preps[path[j]].traits, &self.preps[c].traits));
            safe_transitions += usize::from(i > 0 && block.is_some());
            let locked = self.user_locked.contains(&i);
            let role = if locked && i == 0 && self.request.start.is_some() {
                Role::Start
            } else if locked {
                Role::Locked
            } else {
                Role::Free
            };
            let discovery = self.discovery_steps.contains(&i) && self.preps[c].is_new;
            let same_artist = path[..i]
                .iter()
                .rev()
                .take(ARTIST_WINDOW)
                .position(|&h| shares(&self.preps[h].artists, &self.preps[c].artists))
                .map(|d| d + 1);
            let facts = Facts {
                prev,
                cur: card,
                position: i,
                count: n,
                target: self.request.curve.target(Self::fraction(i, n)),
                role,
                discovery_step: self.discovery_steps.contains(&i),
                is_new: self.preps[c].is_new,
                now: self.request.now,
                same_artist_distance: same_artist,
                hardness: &hardness,
                transition: match (i.checked_sub(1), block) {
                    (None, _) => Transition::First,
                    (Some(_), None) => Transition::Aligned,
                    (Some(j), Some(b)) => Transition::Safe {
                        cause: b.cause,
                        reason: b.reason(
                            &self.preps[path[j]].traits,
                            &self.preps[c].traits,
                            PlanConfig::default(),
                        ),
                    },
                },
            };
            steps.push(Step {
                position: i,
                path: card.path.clone(),
                explanation: explain(&facts),
                parts,
                hard_pair: hard,
                safe_transition: i > 0 && block.is_some(),
                discovery,
                locked,
            });
        }
        let mut notes = vec![
            "Şarkıların tınısı (ses rengi) henüz karşılaştırılmıyor; seçim tempo, ton ve enerjiye göre."
                .to_owned(),
        ];
        let requested = raw.min(self.max_tracks());
        let pool = self.request.pool_name.as_deref().unwrap_or("Kütüphane");
        match self.request.length {
            SetLength::Tracks(_) if path.len() < requested => notes.push(format!(
                "{pool} yetmedi: {requested} yerine {} şarkılık set kuruldu.",
                path.len()
            )),
            // Süre, şarkı tavanından fazlasını istedi ve set tavanda durdu: dürüstçe söylenir.
            SetLength::Seconds(target)
                if raw > self.max_tracks() && path.len() >= self.max_tracks() =>
            {
                notes.push(format!(
                    "{} dakika istendi; set en çok {} şarkı olabildiği için {} süren set kuruldu.",
                    (target / 60.0).round(),
                    self.max_tracks(),
                    hours_minutes(self.duration(path))
                ));
            }
            // Süre isteğinde uygun şarkı bitti: set istenenden kısa kaldı (eskiden sessizdi). Yalnızca
            // adaylar gerçekten tükenince: arama istenenden kısa döndü ya da bütün uygun şarkılar sette.
            // Süre düzeltmesinin daha az şarkıda kalması "yetmedi" değildir (bağımsız inceleme).
            SetLength::Seconds(target)
                if (path.len() < n || path.len() >= self.capacity())
                    && self.duration(path) < target - self.average_duration() / 2.0 =>
            {
                notes.push(format!(
                    "{pool} yetmedi: {} dakika yerine {} süren set kuruldu.",
                    (target / 60.0).round(),
                    hours_minutes(self.duration(path))
                ));
            }
            _ => {}
        }
        SelectedSet {
            total_secs: self.duration(path),
            hard_pairs,
            safe_transitions,
            steps,
            notes,
        }
    }
}
