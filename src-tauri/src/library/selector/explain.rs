//! Her adımın Türkçe gerekçesi (S-K6: açıklama hep görünür). Ham sayıları değil, dinleyicinin
//! anlayacağı cümleleri üretir: tempo farkı, ton komşuluğu, enerji hedefi, keşif, tercih.

use super::score::{
    card_energy, key_score, tempo_relation, Hardness, KeyKind, PREF_MIN_OBS, QUIET_EDGE_SECS,
    TEMPO_FULL,
};
use crate::library::feature_card::FeatureCard;

/// Adımın rolü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// Kullanıcının verdiği başlangıç şarkısı.
    Start,
    /// Kullanıcının kilitlediği şarkı.
    Locked,
    /// Seçicinin seçtiği şarkı.
    Free,
}

/// Gerekçenin okuyacağı bilgiler.
pub(super) struct Facts<'a> {
    pub prev: Option<&'a FeatureCard>,
    pub cur: &'a FeatureCard,
    pub position: usize,
    pub count: usize,
    /// Hedef eğrinin bu konumdaki değeri.
    pub target: f64,
    pub role: Role,
    pub discovery_step: bool,
    pub is_new: bool,
    pub now: i64,
    /// Aynı sanatçı kaç adım önce çaldı (varsa).
    pub same_artist_distance: Option<usize>,
    pub hardness: &'a Hardness,
}

/// Sayıyı Türkçe ondalık virgülle yazar.
fn num(x: f64, decimals: usize) -> String {
    format!("{x:.decimals$}").replace('.', ",")
}

fn tempo_piece(f: &Facts<'_>) -> Option<String> {
    let b = f.cur.bpm.filter(|b| b.is_finite() && *b > 0.0)?;
    let Some(a) = f
        .prev
        .and_then(|p| p.bpm)
        .filter(|a| a.is_finite() && *a > 0.0)
    else {
        return Some(format!("{} BPM", num(b, 0)));
    };
    let (rel, octave) = tempo_relation(Some(a), Some(b))?;
    let mut text = format!("tempo {} → {} BPM", num(a, 0), num(b, 0));
    let label = match octave {
        0 => None,
        1 => Some("iki katı".to_owned()),
        2 => Some("dört katı".to_owned()),
        -1 => Some("yarısı".to_owned()),
        -2 => Some("çeyreği".to_owned()),
        o if o > 0 => Some(format!("{} katı", 1u64 << o.min(40))),
        o => Some(format!("1/{}'i", 1u64 << (-o).min(40))),
    };
    if let Some(label) = label {
        text.push_str(&format!(" ({label}, oktav sayılmaz)"));
    }
    if rel <= TEMPO_FULL {
        text.push_str(&format!(", uyumlu (fark %{})", num(rel * 100.0, 1)));
    } else {
        text.push_str(&format!(", fark %{} (pencere dışı)", num(rel * 100.0, 1)));
    }
    Some(text)
}

fn key_piece(f: &Facts<'_>) -> Option<String> {
    let prev = f.prev?;
    let (Some(a), Some(b)) = (&prev.key, &f.cur.key) else {
        return None;
    };
    match key_score(prev, f.cur).1 {
        None => Some("ton güveni düşük, hesaba katılmadı".to_owned()),
        Some(kind) => {
            let (ca, cb) = (a.camelot_code(), b.camelot_code());
            Some(match kind {
                KeyKind::Same => format!("aynı ton ({ca})"),
                KeyKind::Relative => format!("{ca} → {cb} (göreli majör/minör)"),
                KeyKind::Neighbor => format!("{ca} → {cb} (komşu ton)"),
                KeyKind::Distant => format!("{ca} → {cb} (uzak ton)"),
            })
        }
    }
}

fn energy_piece(f: &Facts<'_>) -> Option<String> {
    let cur = card_energy(f.cur)?;
    let target = num(f.target, 2);
    Some(match f.prev.and_then(card_energy) {
        Some(prev) => format!("enerji {} → {} (hedef {target})", num(prev, 2), num(cur, 2)),
        None => format!("enerji {} (hedef {target})", num(cur, 2)),
    })
}

fn history_piece(f: &Facts<'_>) -> Option<String> {
    let card = f.cur;
    let Some(last) = card.last_played else {
        return (card.plays == 0).then(|| "hiç çalınmamış".to_owned());
    };
    let age = (f.now - last).max(0);
    let days = age / 86_400;
    Some(match days {
        _ if age < 3600 => "az önce çalındı".to_owned(),
        0 => "bugün çalmıştın".to_owned(),
        1..=6 => format!("{days} gün önce çalmıştın"),
        7..=59 => format!("{} haftadır çalmadın", days / 7),
        _ => format!("{} aydır çalmadın", days / 30),
    })
}

fn preference_piece(f: &Facts<'_>) -> Option<String> {
    let card = f.cur;
    if card.feedback == Some(1) {
        return Some("beğendiğin bir şarkı".to_owned());
    }
    let observed = card.full_plays + card.skips;
    if observed < PREF_MIN_OBS {
        return None;
    }
    let rate = f64::from(card.full_plays) / f64::from(observed);
    if rate >= 0.7 {
        Some(format!(
            "genelde sonuna kadar dinliyorsun ({} / {observed})",
            card.full_plays
        ))
    } else if rate <= 0.3 {
        Some(format!(
            "sık atlıyorsun ({} / {observed}); bu sıraya enerjisi uyduğu için seçildi",
            card.skips
        ))
    } else {
        None
    }
}

/// Adımın Türkçe gerekçesi (nokta ile biter).
pub(super) fn explain(f: &Facts<'_>) -> String {
    let mut pieces: Vec<String> = Vec::new();
    match f.role {
        Role::Start => pieces.push("Başlangıç şarkısı (senin seçtiğin)".to_owned()),
        Role::Locked => pieces.push("Kilitli şarkı (senin yerleştirdiğin)".to_owned()),
        Role::Free if f.position == 0 => pieces.push("Set açılışı".to_owned()),
        Role::Free => {}
    }
    pieces.extend(tempo_piece(f));
    pieces.extend(key_piece(f));
    pieces.extend(energy_piece(f));
    if !f.hardness.reasons.is_empty() {
        pieces.push(format!(
            "dikkat: zor geçiş ({})",
            f.hardness.reasons.join(", ")
        ));
    }
    if f.discovery_step && f.is_new {
        pieces.push(if f.cur.plays == 0 {
            "keşif: hiç çalmadığın bir şarkı".to_owned()
        } else {
            "keşif: az dinlediğin bir şarkı".to_owned()
        });
    } else {
        pieces.extend(history_piece(f));
    }
    pieces.extend(preference_piece(f));
    if let Some(distance) = f.same_artist_distance {
        pieces.push(format!(
            "uyarı: aynı sanatçı {distance} adım önce de çalmıştı"
        ));
    }
    if f.position == 0
        && f.cur
            .energy
            .is_some_and(|e| e.intro_secs >= QUIET_EDGE_SECS)
    {
        pieces.push("sakin girişi var".to_owned());
    }
    if f.position + 1 == f.count
        && f.cur
            .energy
            .is_some_and(|e| e.outro_secs >= QUIET_EDGE_SECS)
    {
        pieces.push("sakin çıkışı var (set sonu)".to_owned());
    }
    let mut text = pieces.join("; ");
    if let Some(first) = text.chars().next() {
        // İlk harf büyük: "tempo ..." → "Tempo ...".
        let upper: String = first.to_uppercase().collect();
        text.replace_range(..first.len_utf8(), &upper);
    }
    text.push('.');
    text
}
