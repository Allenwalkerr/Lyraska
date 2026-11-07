//! Sözleri sese oturtan hesap (`docs/arastirma/soz-hizalama/`, bağımsız denetimin §5 ve §10'u).
//!
//! Girdi, modelin her 20 ms'lik karede her harf için verdiği log-olasılıklar (emisyon matrisi) ve
//! hazırlanmış söz satırlarıdır (`lyrics_text`). Hesap modelden bağımsızdır; yalnızca matrise bakar.
//!
//! - **Yerleşim:** CTC Viterbi, bilinen metnin en olası yerleşimi. Harfler arasında boşluk (blank),
//!   kelimeler arasında en az bir kare kelime ayırıcısı. **Satır atlama:** yapıştırılan sözde şarkıda
//!   söylenmeyen satırlar olabilir (çeviri, yanlış satır); bir satır başına önceki en çok
//!   `MAX_SKIP` satır atlanarak da varılabilir, cezası atlanan her satır için
//!   `SKIP_PER_LABEL` × etiket + `SKIP_PER_LINE` nat (geliştirme setinde seçildi).
//! - **Güven:** ileri-geri (forward-backward) hesabıyla, satırın her harfine yerleşim anının
//!   ±`CONFIDENCE_WINDOW` sn içinde girilme olasılığı (sıcaklık `TEMPERATURE`); satırın güveni bu
//!   değerlerin ortancası. "Bu satır başka bir yere de oturabilir mi?" sorusunun cevabıdır: model
//!   satırı duymuyorsa olasılık yayılır, güven sıfıra iner. Denetimde büyük hatayı (> 1 sn) AUROC
//!   0,97 ile ayırdı; `LOW_CONFIDENCE` altı "tahmini" gösterilir.
//! - **Doğrulama:** bu kod denetimin Python yöntemiyle 113 şarkının 4165 satırında aynı yerleşimi
//!   verir (`docs/arastirma/soz-hizalama/dogrulama/`); 4 dk şarkı birkaç saniye.
//! - **Bellek:** geri izleme kare × durum başına bir bayt; ileri değerler 64 karede bir saklanır, geri
//!   geçişte bloklar yeniden hesaplanır (4 dk şarkı, 2000 harf: ~50 MB + birkaç MB).

use std::collections::HashMap;

/// Satır atlama cezası: atlanan satırın her etiketi için (nat).
pub const SKIP_PER_LABEL: f64 = 6.0;
/// Satır atlama cezası: atlanan her satır için (nat).
pub const SKIP_PER_LINE: f64 = 40.0;
/// Bir satır başına en çok kaç satır atlanarak varılabilir.
pub const MAX_SKIP: usize = 3;
/// Güven hesabının sıcaklığı (log-olasılıklar bununla çarpılır).
pub const TEMPERATURE: f64 = 0.5;
/// Güven penceresi (sn): harfe yerleşim anının bu kadar yakınında girilme olasılığı.
pub const CONFIDENCE_WINDOW: f64 = 0.3;
/// Bu güvenin altındaki satır "tahmini" (denetimde büyük hataların %80'ini yakalayan eşik).
pub const LOW_CONFIDENCE: f64 = 0.225;
/// Bu güvenin altındaki satırlar çoğunluktaysa sözler şarkıya oturmadı.
pub const UNALIGNED_CONFIDENCE: f64 = 0.5;
/// İleri değerlerin saklandığı aralık (kare).
const CHECKPOINT: usize = 64;
/// Kare × durum bütçesi: geri izleme bu kadar bayt (+%12 saklama noktası). 10 dk şarkı ve 4000
/// harf ~240 M; daha büyüğü bellek ayrılmadan reddedilir (yanlış ya da çok uzun yapıştırılan metin).
pub const MAX_CELLS: usize = 300_000_000;
// Geri izleme kodu bir bayt: 0–2 düz geçiş, 3 + k gelen k. yay (bir duruma en çok 2 × MAX_SKIP yay).
const _: () = assert!(3 + 2 * MAX_SKIP <= u8::MAX as usize);

const NEG: f64 = -1e30;

/// Modelin karelik log-olasılıkları: `frames` × `columns`, satır satır.
#[derive(Debug, Clone)]
pub struct Emissions {
    pub frames: usize,
    pub columns: usize,
    pub log_probs: Vec<f32>,
    /// Bir karenin süresi (sn).
    pub frame_secs: f64,
}

impl Emissions {
    fn at(&self, t: usize, column: usize) -> f64 {
        f64::from(self.log_probs[t * self.columns + column])
    }
}

/// Harflerin emisyon matrisindeki sütunları.
#[derive(Debug, Clone)]
pub struct Vocabulary {
    pub blank: usize,
    /// Kelime ayırıcısı (yoksa kelimeler yalnızca blank ile ayrılır).
    pub space: Option<usize>,
    pub letters: HashMap<char, usize>,
}

/// Bir kelimenin yeri (sn).
#[derive(Debug, Clone, PartialEq)]
pub struct WordTiming {
    pub start: f64,
    pub end: f64,
}

/// Bir satırın yeri ve güveni.
#[derive(Debug, Clone, PartialEq)]
pub struct LineTiming {
    pub start: f64,
    pub end: f64,
    /// Satırın kelimeleri (sözlükte harfi olmayan kelime bir önceki kelimenin sonuna oturur).
    pub words: Vec<WordTiming>,
    /// 0–1; atlanan ya da harfi olmayan satırda 0.
    pub confidence: f64,
    /// Satır şarkıda bulunamadı (atlandı); zamanı komşularından.
    pub skipped: bool,
}

impl LineTiming {
    /// Ekranda "tahmini" gösterilir.
    pub fn low_confidence(&self) -> bool {
        self.skipped || self.confidence < LOW_CONFIDENCE
    }
}

/// Şarkının bütünü için hüküm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Satırların hepsi güvenli.
    Good,
    /// Bazı satırlar tahmini.
    PartlyEstimated,
    /// Satırların çoğu oturmadı: sözler bu şarkıya ait olmayabilir ya da kayıt çok zor (denetim
    /// setindeki doğru sözlü 113 şarkının 4'ünde: hepsinde hizalama gerçekten bozuktu).
    Unaligned,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alignment {
    pub lines: Vec<LineTiming>,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AlignError {
    #[error("sözde modelin tanıdığı harf yok")]
    NoLetters,
    #[error("ses sözü taşıyamayacak kadar kısa")]
    TooShort,
    #[error("emisyon matrisi bozuk")]
    BadEmissions,
    #[error("ses ya da söz hizalanamayacak kadar uzun")]
    TooLong,
}

/// Etiket dizisi: harfler ve ayırıcılar; her kelimenin ve satırın etiket aralığı.
struct Labels {
    columns: Vec<usize>,
    /// Kelimenin ilk ve son etiketi (harfi olmayan kelimede `None`), satır satır.
    words: Vec<Vec<Option<(usize, usize)>>>,
    /// Satırın ilk ve son etiketi.
    lines: Vec<Option<(usize, usize)>>,
}

fn build_labels(lines: &[Vec<String>], vocab: &Vocabulary) -> Labels {
    let mut columns = Vec::new();
    let mut words_out = Vec::with_capacity(lines.len());
    let mut lines_out = Vec::with_capacity(lines.len());
    for line in lines {
        let mut first = None;
        let mut words = Vec::with_capacity(line.len());
        for word in line {
            let letters: Vec<usize> = word
                .chars()
                .filter_map(|c| vocab.letters.get(&c).copied())
                .collect();
            if letters.is_empty() {
                words.push(None);
                continue;
            }
            if let (false, Some(space)) = (columns.is_empty(), vocab.space) {
                columns.push(space);
            }
            let start = columns.len();
            first.get_or_insert(start);
            columns.extend(letters);
            words.push(Some((start, columns.len() - 1)));
        }
        lines_out.push(first.map(|a| (a, columns.len() - 1)));
        words_out.push(words);
    }
    Labels {
        columns,
        words: words_out,
        lines: lines_out,
    }
}

/// CTC durumları: çift durum blank, tek durum `(s - 1) / 2` etiketi.
struct States {
    emit: Vec<usize>,
    /// s - 2'den doğrudan gelinebilir mi (iki ardışık etiket farklıysa).
    skip_ok: Vec<bool>,
}

fn states(labels: &[usize], blank: usize) -> States {
    let count = 2 * labels.len() + 1;
    let mut emit = vec![blank; count];
    let mut skip_ok = vec![false; count];
    for (i, &label) in labels.iter().enumerate() {
        emit[2 * i + 1] = label;
        if i > 0 && labels[i - 1] != label {
            skip_ok[2 * i + 1] = true;
        }
    }
    States { emit, skip_ok }
}

fn log_add(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    if lo <= NEG {
        hi
    } else {
        hi + (lo - hi).exp().ln_1p()
    }
}

/// Satır atlama yayları ve başlangıç/bitiş cezaları.
struct Arcs {
    /// Hedef durum → (kaynak durum, ceza).
    incoming: HashMap<usize, Vec<(usize, f64)>>,
    start_penalty: Vec<f64>,
    end_penalty: Vec<f64>,
}

fn skip_arcs(labels: &Labels, state_count: usize) -> Arcs {
    let mut start_penalty = vec![f64::INFINITY; state_count];
    let mut end_penalty = vec![f64::INFINITY; state_count];
    start_penalty[0] = 0.0;
    start_penalty[1] = 0.0;
    end_penalty[state_count - 1] = 0.0;
    end_penalty[state_count - 2] = 0.0;
    let real: Vec<(usize, usize)> = labels.lines.iter().flatten().copied().collect();
    let penalty: Vec<f64> = real
        .iter()
        .map(|&(a, b)| SKIP_PER_LABEL * (b - a + 1) as f64 + SKIP_PER_LINE)
        .collect();
    let skipped = |from: usize, to: usize| -> f64 { penalty[from..to].iter().sum() };
    let mut incoming: HashMap<usize, Vec<(usize, f64)>> = HashMap::new();
    for (j, &(a, b)) in real.iter().enumerate() {
        for k in 1..=MAX_SKIP {
            if j > k {
                // Önceki k satır atlanarak: (j - k - 1). satırın sonundan bu satırın ilk harfine.
                let (_, prev_end) = real[j - k - 1];
                for source in [2 * prev_end + 1, 2 * prev_end + 2] {
                    incoming
                        .entry(2 * a + 1)
                        .or_default()
                        .push((source, skipped(j - k, j)));
                }
            } else if j == k {
                // Baştaki k satır atlanarak başlanır.
                let p = skipped(0, j);
                start_penalty[2 * a + 1] = start_penalty[2 * a + 1].min(p);
                start_penalty[2 * a] = start_penalty[2 * a].min(p);
            }
        }
        let after = real.len() - 1 - j;
        if (1..=MAX_SKIP).contains(&after) {
            let p = skipped(j + 1, real.len());
            end_penalty[2 * b + 1] = end_penalty[2 * b + 1].min(p);
            end_penalty[2 * b + 2] = end_penalty[2 * b + 2].min(p);
        }
    }
    Arcs {
        incoming,
        start_penalty,
        end_penalty,
    }
}

/// Satır atlamalı Viterbi: her karenin durumu.
fn viterbi(em: &Emissions, st: &States, arcs: &Arcs) -> Result<Vec<usize>, AlignError> {
    let s_count = st.emit.len();
    let t_count = em.frames;
    // Geri izleme: 0 aynı durum, 1 s-1, 2 s-2, 3+k gelen k. yay.
    let mut back = vec![0u8; t_count * s_count];
    let mut d: Vec<f64> = (0..s_count)
        .map(|s| {
            if arcs.start_penalty[s].is_finite() {
                em.at(0, st.emit[s]) - arcs.start_penalty[s]
            } else {
                NEG
            }
        })
        .collect();
    let mut next = vec![NEG; s_count];
    let mut targets: Vec<(&usize, &Vec<(usize, f64)>)> = arcs.incoming.iter().collect();
    targets.sort_by_key(|(t, _)| **t);
    for t in 1..t_count {
        let row = &mut back[t * s_count..(t + 1) * s_count];
        for s in 0..s_count {
            let mut best = d[s];
            let mut code = 0u8;
            if s >= 1 && d[s - 1] > best {
                best = d[s - 1];
                code = 1;
            }
            if s >= 2 && st.skip_ok[s] && d[s - 2] > best {
                best = d[s - 2];
                code = 2;
            }
            next[s] = best;
            row[s] = code;
        }
        for (&target, sources) in &targets {
            for (k, &(source, penalty)) in sources.iter().enumerate() {
                let v = d[source] - penalty;
                if v > next[target] {
                    next[target] = v;
                    row[target] = 3 + k as u8;
                }
            }
        }
        for s in 0..s_count {
            d[s] = if next[s] <= NEG {
                NEG
            } else {
                next[s] + em.at(t, st.emit[s])
            };
        }
    }
    let (mut s, best) = (0..s_count)
        .filter(|&s| arcs.end_penalty[s].is_finite())
        .map(|s| (s, d[s] - arcs.end_penalty[s]))
        .fold(
            (s_count - 1, NEG),
            |acc, x| if x.1 > acc.1 { x } else { acc },
        );
    if best <= NEG / 2.0 {
        return Err(AlignError::TooShort);
    }
    let mut path = vec![0; t_count];
    for t in (0..t_count).rev() {
        path[t] = s;
        if t == 0 {
            break;
        }
        s = match back[t * s_count + s] {
            0 => s,
            1 => s - 1,
            2 => s - 2,
            code => arcs.incoming[&s][usize::from(code - 3)].0,
        };
    }
    Ok(path)
}

/// Her etikete girme olasılığının, `first[i]` çevresindeki ±`window` karelik toplamı (düz CTC,
/// sıcaklıkla). İleri değerler `CHECKPOINT` karede bir saklanır.
fn entry_mass(em: &Emissions, st: &States, first: &[usize], window: usize) -> Vec<f64> {
    let s_count = st.emit.len();
    let t_count = em.frames;
    let emit = |t: usize, s: usize| TEMPERATURE * em.at(t, st.emit[s]);
    let step = |prev: &[f64], t: usize, out: &mut [f64]| {
        for s in 0..s_count {
            let mut v = prev[s];
            if s >= 1 {
                v = log_add(v, prev[s - 1]);
            }
            if s >= 2 && st.skip_ok[s] {
                v = log_add(v, prev[s - 2]);
            }
            out[s] = v + emit(t, s);
        }
    };
    // İleri geçiş: saklama noktaları.
    let mut alpha = vec![NEG; s_count];
    alpha[0] = emit(0, 0);
    if s_count > 1 {
        alpha[1] = emit(0, 1);
    }
    let mut checkpoints: Vec<Vec<f64>> = vec![alpha.clone()];
    let mut next = vec![NEG; s_count];
    for t in 1..t_count {
        step(&alpha, t, &mut next);
        std::mem::swap(&mut alpha, &mut next);
        if t % CHECKPOINT == 0 {
            checkpoints.push(alpha.clone());
        }
    }
    let z = log_add(alpha[s_count - 1], alpha[s_count - 2]);
    let mut mass = vec![0.0; first.len()];
    // Karede penceresi bu kareyi içeren etiketler: first sıralıdır.
    let labels_near = |t: usize| -> (usize, usize) {
        let lo = first.partition_point(|&f| f.saturating_add(window) < t);
        let hi = first.partition_point(|&f| f <= t.saturating_add(window));
        (lo, hi)
    };
    let mut beta = vec![NEG; s_count];
    beta[s_count - 1] = 0.0;
    beta[s_count - 2] = 0.0;
    let mut next_beta = vec![NEG; s_count];
    // Geri geçiş: bloğun ileri değerleri saklama noktasından yeniden hesaplanır.
    let mut block: Vec<Vec<f64>> = Vec::new();
    let mut block_start = usize::MAX;
    for t in (1..t_count).rev() {
        let need = t - 1;
        if need < block_start || block.is_empty() {
            block_start = need / CHECKPOINT * CHECKPOINT;
            block.clear();
            block.push(checkpoints[need / CHECKPOINT].clone());
            let end = (block_start + CHECKPOINT).min(t_count);
            for u in block_start + 1..end {
                let mut row = vec![NEG; s_count];
                step(&block[u - block_start - 1], u, &mut row);
                block.push(row);
            }
        }
        let prev = &block[need - block_start];
        let (lo, hi) = labels_near(t);
        for (i, m) in mass.iter_mut().enumerate().take(hi).skip(lo) {
            let s = 2 * i + 1;
            let mut v = prev[s - 1];
            if s >= 2 && st.skip_ok[s] {
                v = log_add(v, prev[s - 2]);
            }
            let p = v + emit(t, s) + beta[s] - z;
            if p > -700.0 {
                *m += p.exp();
            }
        }
        for s in 0..s_count {
            let mut v = beta[s] + emit(t, s);
            if s + 1 < s_count {
                v = log_add(v, beta[s + 1] + emit(t, s + 1));
            }
            if s + 2 < s_count && st.skip_ok[s + 2] {
                v = log_add(v, beta[s + 2] + emit(t, s + 2));
            }
            next_beta[s] = v;
        }
        std::mem::swap(&mut beta, &mut next_beta);
    }
    // İlk karede başlanan ilk etiket.
    let (lo, hi) = labels_near(0);
    if lo == 0 && hi > 0 {
        let p = checkpoints[0][1] + beta[1] - z;
        if p > -700.0 {
            mass[0] += p.exp();
        }
    }
    mass
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// Sözleri sese oturtur. `lines`: satır satır söylenen kelimeler (`lyrics_text::AlignLine::words`).
pub fn align(
    em: &Emissions,
    vocab: &Vocabulary,
    lines: &[Vec<String>],
) -> Result<Alignment, AlignError> {
    if em.columns == 0
        || em.frames.checked_mul(em.columns) != Some(em.log_probs.len())
        || !em.frame_secs.is_finite()
        || em.frame_secs <= 0.0
        || vocab.blank >= em.columns
        || vocab.space.is_some_and(|s| s >= em.columns)
        || vocab.letters.values().any(|&c| c >= em.columns)
        || em.log_probs.iter().any(|v| !v.is_finite())
    {
        return Err(AlignError::BadEmissions);
    }
    let labels = build_labels(lines, vocab);
    if labels.columns.is_empty() {
        return Err(AlignError::NoLetters);
    }
    // Her etiket en az bir kare; ardışık aynı etiketlerin arasına bir blank. (Düz CTC'ye göre: satır
    // atlayarak sığabilecek sözü de reddeder; saniyede 50 harf sınırı gerçek şarkıda aşılmaz.)
    let repeats = labels.columns.windows(2).filter(|w| w[0] == w[1]).count();
    if em.frames < labels.columns.len() + repeats {
        return Err(AlignError::TooShort);
    }
    let state_count = 2 * labels.columns.len() + 1;
    if em.frames.saturating_mul(state_count) > MAX_CELLS {
        return Err(AlignError::TooLong);
    }
    let st = states(&labels.columns, vocab.blank);
    let arcs = skip_arcs(&labels, st.emit.len());
    let path = viterbi(em, &st, &arcs)?;

    // Etiketin ilk ve son karesi; yolda olmayan etiket bir sonrakinin ilk karesine oturur.
    let label_count = labels.columns.len();
    let mut first = vec![usize::MAX; label_count];
    let mut last = vec![usize::MAX; label_count];
    for (t, &s) in path.iter().enumerate() {
        if s % 2 == 1 {
            let i = s / 2;
            if first[i] == usize::MAX {
                first[i] = t;
            }
            last[i] = t;
        }
    }
    let placed: Vec<bool> = first.iter().map(|&f| f != usize::MAX).collect();
    let mut following = em.frames;
    for i in (0..label_count).rev() {
        if placed[i] {
            following = first[i];
        } else {
            first[i] = following.min(em.frames - 1);
            last[i] = first[i];
        }
    }

    let window = ((CONFIDENCE_WINDOW / em.frame_secs) as usize).min(em.frames);
    let mass = entry_mass(em, &st, &first, window);

    let secs = |frame: usize| frame as f64 * em.frame_secs;
    let mut out: Vec<LineTiming> = Vec::with_capacity(lines.len());
    for (line, words) in labels.lines.iter().zip(&labels.words) {
        match *line {
            Some((a, b)) => {
                let skipped = !placed[a..=b].iter().any(|&p| p);
                let mut values: Vec<f64> = mass[a..=b].iter().map(|m| m.min(1.0)).collect();
                let confidence = if skipped { 0.0 } else { median(&mut values) };
                let start = secs(first[a]);
                let mut word_out = Vec::with_capacity(words.len());
                let mut cursor = start;
                for word in words {
                    let timing = match *word {
                        Some((wa, wb)) => WordTiming {
                            start: secs(first[wa]),
                            end: secs(last[wb] + 1).max(secs(first[wa])),
                        },
                        None => WordTiming {
                            start: cursor,
                            end: cursor,
                        },
                    };
                    cursor = timing.end;
                    word_out.push(timing);
                }
                out.push(LineTiming {
                    start,
                    end: secs(last[b] + 1).max(start),
                    words: word_out,
                    confidence,
                    skipped,
                });
            }
            None => out.push(LineTiming {
                start: 0.0,
                end: 0.0,
                words: vec![
                    WordTiming {
                        start: 0.0,
                        end: 0.0
                    };
                    words.len()
                ],
                confidence: 0.0,
                skipped: true,
            }),
        }
    }
    // Atlanan ya da harfi olmayan satır sıfır uzunlukta: önceki satırın sonunda, sonraki yerleşen
    // satırın başını geçmeden (satırların sırası ve zamanları hiç geri gitmez).
    let mut previous_end: f64 = 0.0;
    for j in 0..out.len() {
        if out[j].skipped {
            let next_start = out[j + 1..]
                .iter()
                .find(|l| !l.skipped)
                .map_or(secs(em.frames), |l| l.start);
            let at = previous_end.min(next_start);
            out[j].start = at;
            out[j].end = at;
            for word in &mut out[j].words {
                *word = WordTiming { start: at, end: at };
            }
        }
        previous_end = out[j].end;
    }

    // Hüküm yalnızca harfi olan satırlardan (modelin alfabesinde olmayan çeviri satırı sayılmaz).
    // Şarkı düzeyindeki eşik 0,5: denetimin yanlış söz denemesindeki ölçü (`guven_esik.py`).
    let lettered: Vec<&LineTiming> = out
        .iter()
        .zip(&labels.lines)
        .filter(|(_, range)| range.is_some())
        .map(|(line, _)| line)
        .collect();
    let n = lettered.len().max(1) as f64;
    let weak = lettered.iter().filter(|l| l.low_confidence()).count();
    let doubtful = lettered
        .iter()
        .filter(|l| l.skipped || l.confidence < UNALIGNED_CONFIDENCE)
        .count();
    let verdict = if doubtful as f64 / n > 0.5 {
        Verdict::Unaligned
    } else if weak > 0 {
        Verdict::PartlyEstimated
    } else {
        Verdict::Good
    };
    Ok(Alignment {
        lines: out,
        verdict,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzışğüöç'";
    const DT: f64 = 0.02;

    fn vocab() -> Vocabulary {
        Vocabulary {
            blank: 0,
            space: Some(1),
            letters: LETTERS
                .chars()
                .enumerate()
                .map(|(i, c)| (c, i + 2))
                .collect(),
        }
    }

    fn columns() -> usize {
        LETTERS.chars().count() + 2
    }

    /// Kare kare ne duyulduğu: `Some(sütun)` net duyulan harf, `None` hiçbir şey (eşit olasılık).
    fn emissions(frames: &[Option<usize>]) -> Emissions {
        let c = columns();
        let mut log_probs = Vec::with_capacity(frames.len() * c);
        for frame in frames {
            for col in 0..c {
                // CTC modelleri sivridir: duyulmayan harfin olasılığı ~1e-7 (log ≈ −16).
                let p = match frame {
                    Some(target) if *target == col => 1.0 - 1e-7 * (c - 1) as f64,
                    Some(_) => 1e-7,
                    None => 1.0 / c as f64,
                };
                log_probs.push(p.ln() as f32);
            }
        }
        Emissions {
            frames: frames.len(),
            columns: c,
            log_probs,
            frame_secs: DT,
        }
    }

    /// Bir şarkı: (başlangıç karesi, satır) çiftleri; her harf 4 kare, harf arası 1 kare blank,
    /// kelime arası 2 kare ayırıcı, geri kalan sessizlik (blank).
    fn song(total: usize, lines: &[(usize, &str)]) -> (Vec<Option<usize>>, Vec<usize>) {
        let v = vocab();
        let mut frames = vec![Some(0); total];
        let mut starts = Vec::new();
        for &(at, text) in lines {
            starts.push(at);
            let mut t = at;
            for (wi, word) in text.split(' ').enumerate() {
                if wi > 0 {
                    frames[t] = Some(1);
                    frames[t + 1] = Some(1);
                    t += 2;
                }
                for ch in word.chars() {
                    for _ in 0..4 {
                        frames[t] = Some(v.letters[&ch]);
                        t += 1;
                    }
                    frames[t] = Some(0);
                    t += 1;
                }
            }
        }
        (frames, starts)
    }

    fn words(lines: &[&str]) -> Vec<Vec<String>> {
        lines
            .iter()
            .map(|l| l.split(' ').map(str::to_string).collect())
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= DT + 1e-9
    }

    #[test]
    fn satirlar_dogru_yere_oturur_ve_guvenli() {
        let (frames, starts) = song(
            600,
            &[(50, "gel bana"), (200, "kal burada"), (400, "ışık söndü")],
        );
        let a = align(
            &emissions(&frames),
            &vocab(),
            &words(&["gel bana", "kal burada", "ışık söndü"]),
        )
        .expect("hizalanır");
        for (line, start) in a.lines.iter().zip(&starts) {
            assert!(
                close(line.start, *start as f64 * DT),
                "{} != {}",
                line.start,
                *start as f64 * DT
            );
            assert!(line.confidence > 0.9, "güven {}", line.confidence);
            assert!(!line.skipped && !line.low_confidence());
        }
        // İkinci kelime: 3 harf × 5 kare + 2 kare ayırıcı sonra.
        assert!(close(a.lines[0].words[1].start, (50 + 15 + 2) as f64 * DT));
        assert!(a.lines[0].words[0].end <= a.lines[0].words[1].start + 1e-9);
        assert_eq!(a.verdict, Verdict::Good);
    }

    #[test]
    fn soylenmeyen_satir_atlanir() {
        // Yapıştırılan sözde şarkıda olmayan bir satır (çeviri) var.
        let (frames, starts) = song(
            700,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        let lyrics = words(&["gel bana", "come to me now", "kal burada", "ışık söndü"]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(a.lines[1].skipped && a.lines[1].low_confidence());
        for (i, start) in [(0, starts[0]), (2, starts[1]), (3, starts[2])] {
            assert!(
                close(a.lines[i].start, start as f64 * DT),
                "satır {i}: {}",
                a.lines[i].start
            );
            assert!(!a.lines[i].skipped && a.lines[i].confidence > 0.9);
        }
        assert_eq!(a.verdict, Verdict::PartlyEstimated);
    }

    #[test]
    fn bastaki_ve_sondaki_satir_da_atlanabilir() {
        let (frames, starts) = song(500, &[(100, "kal burada")]);
        let lyrics = words(&["verse one", "kal burada", "outro end"]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(a.lines[0].skipped && a.lines[2].skipped);
        assert!(close(a.lines[1].start, starts[0] as f64 * DT));
    }

    #[test]
    fn duyulmayan_satirin_guveni_duser() {
        // İkinci satırın yeri gürültü: model orada hiçbir şey duymuyor.
        let (mut frames, _) = song(
            700,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        for f in frames.iter_mut().take(320).skip(220) {
            *f = None;
        }
        let a = align(
            &emissions(&frames),
            &vocab(),
            &words(&["gel bana", "kal burada", "ışık söndü"]),
        )
        .expect("hizalanır");
        assert!(
            a.lines[1].low_confidence(),
            "güven {}",
            a.lines[1].confidence
        );
        assert!(a.lines[0].confidence > 0.9 && a.lines[2].confidence > 0.9);
    }

    #[test]
    fn yanlis_sarkinin_sozu_fark_edilir() {
        let (frames, _) = song(
            900,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        // Sese hiç uymayan söz (şarkıda olmayan harfler): her yerleşim aynı kötülükte, olasılık
        // yayılır. Gerçek modelle ölçüm: denetimde 20 yanlış sözün 19'u bu hükmü aldı.
        let other = words(&["ciğ moy hit", "pof tiz coj", "hoj vic myt", "zoy fit poç"]);
        let a = align(&emissions(&frames), &vocab(), &other).expect("hizalanır");
        assert_eq!(a.verdict, Verdict::Unaligned);
    }

    #[test]
    fn ayni_harf_ardisik_ve_bilinmeyen_kelime() {
        // "aa": iki ayrı a (arada blank). "@@" sözlükte yok: önceki kelimenin sonuna oturur.
        let (frames, starts) = song(300, &[(40, "saat")]);
        let lyrics = vec![vec!["saat".to_string(), "@@".to_string()]];
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(close(a.lines[0].start, starts[0] as f64 * DT));
        assert_eq!(a.lines[0].words[1].start, a.lines[0].words[0].end);
    }

    #[test]
    fn hatali_girdiler() {
        let (frames, _) = song(100, &[(10, "ab")]);
        let em = emissions(&frames);
        assert_eq!(
            align(&em, &vocab(), &[vec!["@".into()]]),
            Err(AlignError::NoLetters)
        );
        assert_eq!(align(&em, &vocab(), &[]), Err(AlignError::NoLetters));
        let short = emissions(&frames[..3]);
        assert_eq!(
            align(&short, &vocab(), &words(&["abcdef"])),
            Err(AlignError::TooShort)
        );
        let mut bad = em.clone();
        bad.log_probs[5] = f32::NAN;
        assert_eq!(
            align(&bad, &vocab(), &words(&["ab"])),
            Err(AlignError::BadEmissions)
        );
        let mut bad = em.clone();
        bad.log_probs.pop();
        assert_eq!(
            align(&bad, &vocab(), &words(&["ab"])),
            Err(AlignError::BadEmissions)
        );
        let mut wide = vocab();
        wide.letters.insert('ж', 999);
        assert_eq!(
            align(&em, &wide, &words(&["ab"])),
            Err(AlignError::BadEmissions)
        );
    }

    /// Saklama noktasız, tam matrisli ileri-geri: `entry_mass`ın blok yeniden hesabını sınar.
    fn entry_mass_full(em: &Emissions, st: &States, first: &[usize], window: usize) -> Vec<f64> {
        let s_count = st.emit.len();
        let e = |t: usize, s: usize| TEMPERATURE * em.at(t, st.emit[s]);
        let mut alpha = vec![vec![NEG; s_count]; em.frames];
        alpha[0][0] = e(0, 0);
        alpha[0][1] = e(0, 1);
        for t in 1..em.frames {
            for s in 0..s_count {
                let mut v = alpha[t - 1][s];
                if s >= 1 {
                    v = log_add(v, alpha[t - 1][s - 1]);
                }
                if s >= 2 && st.skip_ok[s] {
                    v = log_add(v, alpha[t - 1][s - 2]);
                }
                alpha[t][s] = v + e(t, s);
            }
        }
        let mut beta = vec![vec![NEG; s_count]; em.frames];
        let last = em.frames - 1;
        beta[last][s_count - 1] = 0.0;
        beta[last][s_count - 2] = 0.0;
        for t in (0..last).rev() {
            for s in 0..s_count {
                let mut v = beta[t + 1][s] + e(t + 1, s);
                if s + 1 < s_count {
                    v = log_add(v, beta[t + 1][s + 1] + e(t + 1, s + 1));
                }
                if s + 2 < s_count && st.skip_ok[s + 2] {
                    v = log_add(v, beta[t + 1][s + 2] + e(t + 1, s + 2));
                }
                beta[t][s] = v;
            }
        }
        let z = log_add(alpha[last][s_count - 1], alpha[last][s_count - 2]);
        first
            .iter()
            .enumerate()
            .map(|(i, &f)| {
                let s = 2 * i + 1;
                (f.saturating_sub(window)..=(f + window).min(last))
                    .map(|t| {
                        let into = if t == 0 {
                            if s == 1 {
                                0.0
                            } else {
                                NEG
                            }
                        } else {
                            let mut v = alpha[t - 1][s - 1];
                            if s >= 2 && st.skip_ok[s] {
                                v = log_add(v, alpha[t - 1][s - 2]);
                            }
                            v
                        };
                        let p = into + e(t, s) + beta[t][s] - z;
                        if p > -700.0 {
                            p.exp()
                        } else {
                            0.0
                        }
                    })
                    .sum()
            })
            .collect()
    }

    #[test]
    fn saklama_noktali_hesap_tam_hesapla_ayni() {
        // Birkaç blok (CHECKPOINT = 64) ve gürültülü bölge.
        let (mut frames, _) = song(400, &[(30, "gel bana"), (150, "kal"), (260, "ışık")]);
        for f in frames.iter_mut().take(200).skip(140) {
            *f = None;
        }
        let em = emissions(&frames);
        let labels = build_labels(&words(&["gel bana", "kal", "ışık"]), &vocab());
        let st = states(&labels.columns, 0);
        // Etiketlere kendi yerleri: Viterbi'nin bulduğu.
        let arcs = skip_arcs(&labels, st.emit.len());
        let path = viterbi(&em, &st, &arcs).expect("yol");
        let mut first = vec![usize::MAX; labels.columns.len()];
        for (t, &s) in path.iter().enumerate() {
            if s % 2 == 1 && first[s / 2] == usize::MAX {
                first[s / 2] = t;
            }
        }
        let window = 15;
        let fast = entry_mass(&em, &st, &first, window);
        let full = entry_mass_full(&em, &st, &first, window);
        for (a, b) in fast.iter().zip(&full) {
            assert!((a - b).abs() < 1e-9, "{a} != {b}");
        }
        assert!(fast.iter().any(|&m| m > 0.9) && fast.iter().any(|&m| m < 0.5));
    }

    // Bağımsız incelemenin karşı örnekleri (önce eski kodda düştüler).

    #[test]
    fn atlanan_ve_harfsiz_satirlar_sirayi_bozmaz() {
        // Söylenmeyen satır (atlanır) ve sözlükte harfi olmayan satır (Kiril) art arda.
        let (frames, _) = song(
            700,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        let lyrics = words(&[
            "gel bana",
            "come to me now",
            "привет мир",
            "kal burada",
            "ışık söndü",
        ]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(a.lines[1].skipped);
        for (i, w) in a.lines.windows(2).enumerate() {
            assert!(
                w[1].start + 1e-9 >= w[0].start,
                "satır {} başı ({}) öncekinin başından ({}) önce",
                i + 1,
                w[1].start,
                w[0].start
            );
            assert!(
                w[0].end <= w[1].start + 1e-9,
                "satır {i} sonu ({}) sonrakinin başından ({}) sonra",
                w[0].end,
                w[1].start
            );
        }
    }

    #[test]
    fn sondaki_atlanan_satir_oncekiyle_cakismaz() {
        // Son satır söylenmiyor; şarkı son satırın bittiği karede bitiyor.
        let (frames, _) = song(110, &[(50, "gel bana")]);
        let n = frames.iter().rposition(|f| *f != Some(0)).unwrap() + 1;
        let lyrics = words(&["gel bana", "outro end"]);
        let a = align(&emissions(&frames[..n]), &vocab(), &lyrics).expect("hizalanır");
        assert!(a.lines[1].skipped);
        assert!(
            a.lines[1].start + 1e-9 >= a.lines[0].end,
            "atlanan son satır ({}) önceki satırın içinde (sonu {})",
            a.lines[1].start,
            a.lines[0].end
        );
    }

    #[test]
    fn harfsiz_satirin_kelimeleri_kaybolmaz() {
        let (frames, _) = song(300, &[(40, "gel bana")]);
        let lyrics = words(&["gel bana", "привет мир"]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert_eq!(
            a.lines[1].words.len(),
            2,
            "girişteki her kelimenin bir zamanı olmalı"
        );
    }

    #[test]
    fn harfsiz_satirlar_sarkiyi_oturmadi_saydirmaz() {
        // Bütün söylenen satırlar net oturuyor; aradaki çeviri satırları modelin alfabesinde yok.
        let (frames, _) = song(
            700,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        let lyrics = words(&[
            "gel bana",
            "иди ко мне",
            "kal burada",
            "останься здесь",
            "ışık söndü",
            "свет погас",
            "ночь",
        ]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(a
            .lines
            .iter()
            .filter(|l| !l.skipped) // kelimeler artık korunduğu için harfsiz satır `skipped` ile ayrılır
            .all(|l| l.confidence > 0.9));
        assert_ne!(a.verdict, Verdict::Unaligned);
    }

    #[test]
    fn cok_kucuk_kare_suresi_panik_yapmaz() {
        let (frames, _) = song(200, &[(40, "gel bana")]);
        let mut em = emissions(&frames);
        em.frame_secs = 1e-30;
        let a = align(&em, &vocab(), &words(&["gel bana"])).expect("hizalanır");
        // Pencere bütün şarkıyı kapsar: her harfe bir kez girilir, güven 1.
        assert!(
            a.lines[0].confidence > 0.99,
            "güven {}",
            a.lines[0].confidence
        );
    }

    #[test]
    fn boyut_carpimi_tasmaz() {
        let em = Emissions {
            frames: usize::MAX / 2 + 1,
            columns: 2,
            log_probs: vec![],
            frame_secs: DT,
        };
        let v = Vocabulary {
            blank: 0,
            space: None,
            letters: [('a', 1)].into_iter().collect(),
        };
        assert_eq!(
            align(&em, &v, &words(&["a"])),
            Err(AlignError::BadEmissions)
        );
    }

    #[test]
    fn cok_uzun_girdi_bellek_ayirmadan_reddedilir() {
        // 2 saat ses × 4000 harf: bütçeyi aşar, matris ayrılmadan hata döner.
        let frames = 360_000;
        let em = Emissions {
            frames,
            columns: 3,
            log_probs: vec![-1.0; frames * 3],
            frame_secs: DT,
        };
        let v = Vocabulary {
            blank: 0,
            space: Some(1),
            letters: [('a', 2)].into_iter().collect(),
        };
        let line = vec!["a".repeat(4000)];
        assert_eq!(align(&em, &v, &[line]), Err(AlignError::TooLong));
    }

    // Tam taramanın ayıklaması, 3. bölüm (`docs/arastirma/test-kalitesi/AYIKLAMA.md`): kaçan
    // mutantların gösterdiği açıklar, el hesabıyla.

    /// Kelime ayırıcısı olmayan sözlük (kelimeler yalnızca blank ile ayrılır).
    fn vocab_without_space() -> Vocabulary {
        Vocabulary {
            space: None,
            ..vocab()
        }
    }

    #[test]
    fn log_toplami_el_hesabiyla() {
        // ln(0,25 + 0,75) = 0; argümanların sırası sonucu değiştirmez.
        assert!(log_add(0.25f64.ln(), 0.75f64.ln()).abs() < 1e-12);
        assert!(log_add(0.75f64.ln(), 0.25f64.ln()).abs() < 1e-12);
        // Büyük fark taşmaz: büyüğün yanında e^−1000 sıfırdır (küçükten başlanırsa e^1000 = ∞ olurdu).
        assert_eq!(log_add(0.0, -1000.0), 0.0);
        assert_eq!(log_add(-1000.0, 0.0), 0.0);
        // NEG "olasılık sıfır" demektir.
        assert_eq!(log_add(-3.0, NEG), -3.0);
        assert_eq!(log_add(NEG, -3.0), -3.0);
    }

    #[test]
    fn ctc_durumlari_el_hesabiyla() {
        // "saat": s a a t → 9 durum; tek durumlar harf. s − 2'den gelmek (araya blank koymadan) yalnızca
        // önceki harf farklıysa serbest: s→a (durum 3) ve a→t (durum 7); a→a (durum 5) değil.
        let v = vocab();
        let labels: Vec<usize> = "saat".chars().map(|c| v.letters[&c]).collect();
        let st = states(&labels, v.blank);
        let (s, a, t) = (labels[0], labels[1], labels[3]);
        assert_eq!(st.emit, vec![0, s, 0, a, 0, a, 0, t, 0]);
        assert_eq!(
            st.skip_ok,
            vec![false, false, false, true, false, false, false, true, false]
        );
    }

    #[test]
    fn atlama_yaylari_ve_cezalari_el_hesabiyla() {
        const INF: f64 = f64::INFINITY;
        // Ayırıcısız dört satır: "a" | "bc" | "d" | "e" → etiketler 0 | 1–2 | 3 | 4, 11 durum.
        // Satır cezası 6 × etiket + 40: 46, 52, 46, 46.
        let labels = build_labels(&words(&["a", "bc", "d", "e"]), &vocab_without_space());
        assert_eq!(
            labels.lines,
            vec![Some((0, 0)), Some((1, 2)), Some((3, 3)), Some((4, 4))]
        );
        let arcs = skip_arcs(&labels, 11);
        // Başta atlanan satırlar: 1. satıra 46, 2.'ye 46 + 52, 3.'ye 46 + 52 + 46 (ilk harfi ya da
        // önündeki blank).
        assert_eq!(
            arcs.start_penalty,
            vec![0.0, 0.0, 46.0, 46.0, INF, INF, 98.0, 98.0, 144.0, 144.0, INF]
        );
        // Sonda atlananlar: 0. satırdan sonra 52 + 46 + 46, 1.'den sonra 46 + 46, 2.'den sonra 46
        // (son harfi ya da arkasındaki blank).
        assert_eq!(
            arcs.end_penalty,
            vec![INF, 144.0, 144.0, INF, INF, 92.0, 92.0, 46.0, 46.0, 0.0, 0.0]
        );
        // Ortada atlanan: 2. satıra 0.'nın sonundan (1. atlanır, 52); 3. satıra 1.'nin sonundan
        // (2. atlanır, 46) ve 0.'nın sonundan (1. ve 2. atlanır, 98). Kaynak: son harf, arkasındaki blank.
        let expected: HashMap<usize, Vec<(usize, f64)>> = [
            (7, vec![(1, 52.0), (2, 52.0)]),
            (9, vec![(5, 46.0), (6, 46.0), (1, 98.0), (2, 98.0)]),
        ]
        .into_iter()
        .collect();
        assert_eq!(arcs.incoming, expected);

        // İki tek harfli satır: "a" | "b", 5 durum. Son satırın son iki durumunun cezası 0 kalır.
        let labels = build_labels(&words(&["a", "b"]), &vocab_without_space());
        let arcs = skip_arcs(&labels, 5);
        assert_eq!(arcs.start_penalty, vec![0.0, 0.0, 46.0, 46.0, INF]);
        assert_eq!(arcs.end_penalty, vec![INF, 46.0, 46.0, 0.0, 0.0]);
        assert!(arcs.incoming.is_empty());
    }

    #[test]
    fn ortanca_el_hesabiyla() {
        assert_eq!(median(&mut []), 0.0);
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        // Çift sayıda: ortadaki ikisinin ortalaması.
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
    }

    #[test]
    fn iki_satir_birden_atlanir() {
        // Yapıştırılan sözde art arda iki satır şarkıda yok: atlama yayı iki satır geriden gelir.
        let (frames, starts) = song(
            700,
            &[(50, "gel bana"), (250, "kal burada"), (450, "ışık söndü")],
        );
        let lyrics = words(&[
            "gel bana",
            "come to me",
            "now please",
            "kal burada",
            "ışık söndü",
        ]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(a.lines[1].skipped && a.lines[2].skipped);
        for (i, start) in [(0, starts[0]), (3, starts[1]), (4, starts[2])] {
            assert!(!a.lines[i].skipped, "satır {i} atlandı");
            assert!(
                close(a.lines[i].start, start as f64 * DT),
                "satır {i}: {}",
                a.lines[i].start
            );
        }
        // "gel bana": 3 + 4 harf × 5 kare + 2 kare ayırıcı = 37 kare; son harfin son karesi 85.
        assert!(close(a.lines[0].end, 86.0 * DT), "{}", a.lines[0].end);
    }

    #[test]
    fn sesin_karsi_cikmadigi_ilk_ve_son_satir_atlanmaz() {
        // İlk ve son satırın yeri belirsiz (model bir şey seçemiyor): oraya oturmak sessizlikten
        // pahalı değil, atlamanın cezası var. Satır atlanmaz (güveni ayrı konu).
        let (mut frames, starts) = song(600, &[(80, "kal burada"), (250, "ışık söndü")]);
        for f in frames.iter_mut().take(60) {
            *f = None;
        }
        for f in frames.iter_mut().take(540).skip(460) {
            *f = None;
        }
        let lyrics = words(&["gel", "kal burada", "ışık söndü", "su"]);
        let a = align(&emissions(&frames), &vocab(), &lyrics).expect("hizalanır");
        assert!(!a.lines[0].skipped, "ilk satır atlandı");
        assert!(!a.lines[3].skipped, "son satır atlandı");
        assert!(a.lines[0].end <= 60.0 * DT + 1e-9 && a.lines[3].start >= 460.0 * DT - 1e-9);
        assert!(close(a.lines[1].start, starts[0] as f64 * DT));
        assert!(close(a.lines[2].start, starts[1] as f64 * DT));
    }

    #[test]
    fn kenar_karelerde_saklama_noktali_hesap_tam_hesapla_ayni() {
        let v = vocab();
        let check = |frames: &[Option<usize>], lyrics: &[&str], first: Option<Vec<usize>>| {
            let em = emissions(frames);
            let labels = build_labels(&words(lyrics), &v);
            let st = states(&labels.columns, v.blank);
            let first = first.unwrap_or_else(|| {
                let arcs = skip_arcs(&labels, st.emit.len());
                let path = viterbi(&em, &st, &arcs).expect("yol");
                let mut first = vec![usize::MAX; labels.columns.len()];
                for (t, &s) in path.iter().enumerate() {
                    if s % 2 == 1 && first[s / 2] == usize::MAX {
                        first[s / 2] = t;
                    }
                }
                first
            });
            let fast = entry_mass(&em, &st, &first, 5);
            let full = entry_mass_full(&em, &st, &first, 5);
            for (i, (a, b)) in fast.iter().zip(&full).enumerate() {
                assert!((a - b).abs() < 1e-9, "{lyrics:?} etiket {i}: {a} != {b}");
            }
            fast
        };
        // Şarkı ilk karede başlar, son harfin son karesinde biter (önünde ve arkasında sessizlik yok);
        // "saat"te aynı harf art arda (aradaki blank atlanamaz).
        let (frames, _) = song(200, &[(0, "saat kal"), (100, "ışık")]);
        let n = frames.iter().rposition(|f| *f != Some(0)).expect("harf") + 1;
        let mass = check(&frames[..n], &["saat kal", "ışık"], None);
        assert!(mass[0] > 0.9, "ilk karede girilen harf: {}", mass[0]);
        assert!(mass[mass.len() - 1] > 0.9, "son karede biten harf");
        // Baştaki 30 kare belirsiz: ilk harfe ilk karede de girilebilir, ama penceresi (25–35) ilk
        // kareyi içermez; o olasılık sayılmaz.
        let (mut frames, _) = song(80, &[(30, "gel")]);
        for f in frames.iter_mut().take(30) {
            *f = None;
        }
        check(&frames, &["gel"], Some(vec![30, 35, 40]));
    }

    #[test]
    fn kelimenin_ve_satirin_sonu_son_harfin_bittigi_kare() {
        let (frames, _) = song(300, &[(50, "gel bana")]);
        let a = align(&emissions(&frames), &vocab(), &words(&["gel bana"])).expect("hizalanır");
        let line = &a.lines[0];
        // "gel" 50–64 (l'nin son karesi 63), ayırıcı 65–66, "bana" 67–86 (a'nın son karesi 85).
        let exact = |x: f64, frame: usize| (x - frame as f64 * DT).abs() < 1e-9;
        assert!(exact(line.words[0].start, 50) && exact(line.words[0].end, 64));
        assert!(exact(line.words[1].start, 67) && exact(line.words[1].end, 86));
        assert!(exact(line.start, 50) && exact(line.end, 86));
    }

    #[test]
    fn satirlarin_tam_yarisi_supheliyse_sozler_oturmadi_sayilmaz() {
        // İki satırın biri atlanıyor: şüpheli satırlar yarıda, çoğunlukta değil.
        let (frames, _) = song(300, &[(50, "gel bana")]);
        let a = align(
            &emissions(&frames),
            &vocab(),
            &words(&["gel bana", "outro end"]),
        )
        .expect("hizalanır");
        assert!(!a.lines[0].skipped && a.lines[1].skipped);
        assert_eq!(a.verdict, Verdict::PartlyEstimated);
    }

    #[test]
    fn hatali_kare_suresi_ve_sozluk_sutunlari_reddedilir() {
        let (frames, _) = song(100, &[(10, "ab")]);
        let em = emissions(&frames);
        let ab = words(&["ab"]);
        for secs in [0.0, -DT, f64::NAN, f64::INFINITY] {
            let bad = Emissions {
                frame_secs: secs,
                ..em.clone()
            };
            assert_eq!(
                align(&bad, &vocab(), &ab),
                Err(AlignError::BadEmissions),
                "kare süresi {secs}"
            );
        }
        let bad_blank = Vocabulary {
            blank: columns(),
            ..vocab()
        };
        assert_eq!(align(&em, &bad_blank, &ab), Err(AlignError::BadEmissions));
        let bad_space = Vocabulary {
            space: Some(columns()),
            ..vocab()
        };
        assert_eq!(align(&em, &bad_space, &ab), Err(AlignError::BadEmissions));
    }

    #[test]
    fn en_kisa_ses_harf_ve_tekrar_sayisi_kadar() {
        let v = vocab();
        let (a, b) = (Some(v.letters[&'a']), Some(v.letters[&'b']));
        // Farklı iki harf: iki kare yeter (aralarında blank gerekmez).
        let r = align(&emissions(&[a, b]), &v, &words(&["ab"])).expect("iki kare yeter");
        assert!((r.lines[0].end - 2.0 * DT).abs() < 1e-9);
        // Aynı harf art arda: arada bir blank kare gerekir.
        assert_eq!(
            align(&emissions(&[a, a]), &v, &words(&["aa"])),
            Err(AlignError::TooShort)
        );
        assert!(align(&emissions(&[a, Some(0), a]), &v, &words(&["aa"])).is_ok());
        // Sınır bütün sözü sayar: "aa" + ayırıcı + "b" 5 kare ister; ikinci satır atlanarak 4 kareye
        // sığabilirdi, yine de reddedilir.
        assert_eq!(
            align(
                &emissions(&[a, Some(0), a, Some(0)]),
                &v,
                &words(&["aa", "b"])
            ),
            Err(AlignError::TooShort)
        );
    }

    #[test]
    fn bellek_butcesi_durum_sayisiyla_hesaplanir() {
        // 1000 harf → 2001 durum; 150 000 kare × 2001 = 300 150 000 > MAX_CELLS (300 000 000). Durum
        // sayısı 2 × harf (2000) sayılsaydı tam sınıra (300 000 000) düşer, geçerdi.
        let frames = 150_000;
        let em = Emissions {
            frames,
            columns: 3,
            log_probs: vec![-1.0; frames * 3],
            frame_secs: DT,
        };
        let v = Vocabulary {
            blank: 0,
            space: Some(1),
            letters: [('a', 2)].into_iter().collect(),
        };
        assert_eq!(
            align(&em, &v, &[vec!["a".repeat(1000)]]),
            Err(AlignError::TooLong)
        );
    }
}
