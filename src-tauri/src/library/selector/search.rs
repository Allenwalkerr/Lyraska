//! Işın araması (araştırma §7.3): her konumda en iyi `beam_width` kısmi sıra yaşar. Tam çizge
//! kurulmaz; her konum için şarkı puanına göre bir kısa liste çıkar, durumlar yalnızca onu gezer.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::explain::{explain, Facts, Role};
use super::score::{
    self, artist_key, card_energy, is_discovery_candidate, pair_hardness, preference,
    repeat_penalty, tempo_relation, tempo_score, QUIET_EDGE_SECS, TEMPO_PRUNE, WEIGHTS,
};
use super::{Lock, ScoreParts, SelectError, SelectedSet, SelectionRequest, SetLength, Step};
use crate::library::feature_card::FeatureCard;

/// Her konumda durumların gezdiği kısa listenin boyu.
const SHORTLIST: usize = 600;
/// Kısa liste seçiminde şarkı puanına eklenen tohumlu oynaklık: farklı tohum farklı küme verir.
const SHORTLIST_JITTER: f64 = 0.15;
/// Şarkının süresi bilinmiyorsa set süresi hesabında varsayılan (saniye).
const DEFAULT_DURATION_SECS: f64 = 240.0;
/// Süre isteğinde en çok bu kadar yeniden deneme (şarkı sayısı düzeltmesi).
const DURATION_RETRIES: usize = 2;
/// Yan yana en çok bu kadar adım geriye aynı sanatçıya ceza verilir.
const ARTIST_WINDOW: usize = 3;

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
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// Bir kartın önceden hesaplanmış, konumdan bağımsız değerleri.
struct Prep<'a> {
    card: &'a FeatureCard,
    artist: Option<u32>,
    energy: Option<f64>,
    preference: f64,
    repeat: f64,
    is_new: bool,
    hash: u64,
}

/// Araştırmanın tek çalışması için sabitler.
struct Solver<'a> {
    cards: &'a [FeatureCard],
    preps: Vec<Prep<'a>>,
    request: &'a SelectionRequest,
    /// Eleğe girmiş (analizli, tempolu, yakın zamanda çalınmamış, reddedilmemiş) kartlar.
    eligible: Vec<usize>,
    /// Konum → sabit şarkı (başlangıç, kilitler, öncekilerden korunanlar).
    fixed: BTreeMap<usize, usize>,
    /// Kullanıcıdan gelen (başlangıç + kilit) konumlar.
    user_locked: HashSet<usize>,
    /// Konum → o konumda seçilmeyecek şarkı.
    banned: HashMap<usize, usize>,
    discovery_steps: HashSet<usize>,
}

pub(super) fn solve(
    cards: &[FeatureCard],
    request: &SelectionRequest,
    pins: &[Lock],
    banned: &[Lock],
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
    for b in banned {
        banned_map.insert(b.position, lookup(&b.path)?);
    }

    let solver = Solver::new(cards, request, fixed, user_locked, banned_map);
    solver.run()
}

impl<'a> Solver<'a> {
    fn new(
        cards: &'a [FeatureCard],
        request: &'a SelectionRequest,
        fixed: BTreeMap<usize, usize>,
        user_locked: HashSet<usize>,
        banned: HashMap<usize, usize>,
    ) -> Self {
        let mut artists: HashMap<String, u32> = HashMap::new();
        let preps: Vec<Prep<'a>> = cards
            .iter()
            .map(|card| {
                let artist = artist_key(card).map(|key| {
                    let next = artists.len() as u32;
                    *artists.entry(key).or_insert(next)
                });
                Prep {
                    card,
                    artist,
                    energy: card_energy(card),
                    preference: preference(card).0,
                    repeat: repeat_penalty(card, request.now),
                    is_new: is_discovery_candidate(card),
                    hash: fnv(&card.path),
                }
            })
            .collect();
        let reserved: HashSet<usize> = fixed.values().copied().collect();
        let eligible = (0..cards.len())
            .filter(|i| !reserved.contains(i))
            .filter(|&i| {
                let c = &cards[i];
                c.analyzed
                    && c.bpm.is_some()
                    && c.feedback != Some(-1)
                    && c.last_played
                        .is_none_or(|t| request.now - t >= request.recent_exclusion_secs)
            })
            .collect();
        Self {
            cards,
            preps,
            request,
            eligible,
            fixed,
            user_locked,
            banned,
            discovery_steps: HashSet::new(),
        }
    }

    /// Süre isteğinde şarkı sayısı; sayı isteğinde istenen sayı.
    fn initial_length(&self) -> usize {
        let last_fixed = self.fixed.keys().next_back().map_or(0, |&p| p + 1);
        match self.request.length {
            SetLength::Tracks(k) => k,
            SetLength::Seconds(t) => {
                let avg = self.average_duration();
                ((t / avg).round() as usize).max(1).max(last_fixed)
            }
        }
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

    fn run(mut self) -> Result<SelectedSet, SelectError> {
        let mut n = self.initial_length();
        if let Some((&pos, _)) = self.fixed.iter().find(|(&p, _)| p >= n) {
            return Err(SelectError::LockOutOfRange(pos));
        }
        if self.eligible.is_empty() && self.fixed.len() < n {
            return Err(SelectError::NoCandidates);
        }
        let mut path = self.search(n);
        if let SetLength::Seconds(target) = self.request.length {
            // Süreler eşit olmadığından şarkı sayısı bir iki kez düzeltilir; hedefe en yakın sonuç kalır.
            let avg = self.average_duration();
            let mut best = (self.duration(&path), path.clone(), n);
            for _ in 0..DURATION_RETRIES {
                let total = self.duration(&path);
                if (total - target).abs() <= avg / 2.0 || total <= 0.0 {
                    break;
                }
                let last_fixed = self.fixed.keys().next_back().map_or(0, |&p| p + 1);
                let next = (((n as f64) * target / total).round() as usize)
                    .max(1)
                    .max(last_fixed);
                if next == n {
                    break;
                }
                n = next;
                path = self.search(n);
                let total = self.duration(&path);
                if (total - target).abs() < (best.0 - target).abs() {
                    best = (total, path.clone(), n);
                }
            }
            (_, path, n) = best;
        }
        Ok(self.finish(&path, n))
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
    }

    /// Şarkının konumdan bağımsız-çift olmayan payı: hedefe uyum, tercih, tekrar, keşif, sınır bonusu.
    fn song_part(&self, cur: usize, i: usize, n: usize, parts: &mut ScoreParts) {
        let p = &self.preps[cur];
        let target = self.request.curve.target(Self::fraction(i, n));
        parts.target_fit = WEIGHTS.target_fit * score::target_fit(p.energy, target);
        parts.preference = WEIGHTS.preference * p.preference;
        parts.repeat = -p.repeat;
        if self.discovery_steps.contains(&i) && p.is_new {
            parts.discovery = WEIGHTS.discovery;
        }
        let card = p.card;
        let quiet_in = card.energy.is_some_and(|e| e.intro_secs >= QUIET_EDGE_SECS);
        let quiet_out = card.energy.is_some_and(|e| e.outro_secs >= QUIET_EDGE_SECS);
        if (i == 0 && quiet_in) || (i + 1 == n && quiet_out) {
            parts.boundary = WEIGHTS.boundary;
        }
    }

    /// Bir adımın bütün puanı: `history` o ana kadarki sıra, `cur` eklenen şarkı.
    fn step_parts(&self, history: &[usize], cur: usize, i: usize, n: usize) -> ScoreParts {
        let mut parts = ScoreParts::default();
        self.song_part(cur, i, n, &mut parts);
        let p = &self.preps[cur];
        if let Some(&prev) = history.last() {
            let q = &self.preps[prev];
            parts.tempo = WEIGHTS.tempo * tempo_score(tempo_relation(q.card.bpm, p.card.bpm));
            parts.key = WEIGHTS.key * score::key_score(q.card, p.card).0;
            parts.energy_continuity =
                WEIGHTS.energy_continuity * score::energy_continuity(q.energy, p.energy);
            parts.hard_pair = -pair_hardness(q.card, p.card).penalty;
        }
        if let Some(artist) = p.artist {
            if let Some(distance) = history
                .iter()
                .rev()
                .take(ARTIST_WINDOW)
                .position(|&h| self.preps[h].artist == Some(artist))
            {
                parts.artist = -WEIGHTS.artist_repeat / (distance + 1) as f64;
            }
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
            + parts.boundary;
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
        let mut beam: Vec<(f64, Vec<usize>)> = vec![(0.0, Vec::new())];
        for i in 0..n {
            let fixed = self.fixed.get(&i).copied();
            let mut next: Vec<(f64, usize, usize)> = Vec::new();
            // Kademeler: 0 normal; 1 tempo budaması ve kısa liste yok; 2 ayrıca sanatçı art arda serbest.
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
                for (s, (score, path)) in beam.iter().enumerate() {
                    let prev = path.last().map(|&p| &self.preps[p]);
                    for &c in &list {
                        if fixed.is_none() {
                            if path.contains(&c) {
                                continue;
                            }
                            let cand = &self.preps[c];
                            if let Some(prev) = prev {
                                if level < 2 && cand.artist.is_some() && cand.artist == prev.artist
                                {
                                    continue;
                                }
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
                    (score, path)
                })
                .collect();
        }
        beam.into_iter()
            .next()
            .map(|(_, path)| path)
            .unwrap_or_default()
    }

    /// Yolu açıklamalı sete çevirir.
    fn finish(&self, path: &[usize], requested: usize) -> SelectedSet {
        let n = requested.max(1);
        let mut steps = Vec::with_capacity(path.len());
        let mut hard_pairs = 0;
        for (i, &c) in path.iter().enumerate() {
            let parts = self.step_parts(&path[..i], c, i, n);
            let prev = i.checked_sub(1).map(|j| &self.cards[path[j]]);
            let card = &self.cards[c];
            let hardness = prev.map(|p| pair_hardness(p, card)).unwrap_or_default();
            let hard = !hardness.reasons.is_empty();
            hard_pairs += usize::from(hard);
            let locked = self.user_locked.contains(&i);
            let role = if locked && i == 0 && self.request.start.is_some() {
                Role::Start
            } else if locked {
                Role::Locked
            } else {
                Role::Free
            };
            let discovery = self.discovery_steps.contains(&i) && self.preps[c].is_new;
            let same_artist = self.preps[c].artist.and_then(|a| {
                path[..i]
                    .iter()
                    .rev()
                    .take(ARTIST_WINDOW)
                    .position(|&h| self.preps[h].artist == Some(a))
                    .map(|d| d + 1)
            });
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
            };
            steps.push(Step {
                position: i,
                path: card.path.clone(),
                explanation: explain(&facts),
                parts,
                hard_pair: hard,
                discovery,
                locked,
            });
        }
        let mut notes = vec![
            "Tını benzerliği henüz yok (tını vektörü S3'te gelecek); seçimde kullanılmadı."
                .to_owned(),
        ];
        if matches!(self.request.length, SetLength::Tracks(_)) && path.len() < requested {
            notes.push(format!(
                "Kütüphane yetmedi: {requested} yerine {} şarkılık set kuruldu.",
                path.len()
            ));
        }
        SelectedSet {
            total_secs: self.duration(path),
            hard_pairs,
            steps,
            notes,
        }
    }
}
