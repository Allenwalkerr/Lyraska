//! Ritim modelinin ([`super::rhythm_net`]) sonucundan şarkı haritasının girdileri: vuruş ızgarası
//! (tempo, değişken tempo) ve ölçü (ölçüdeki vuruş, ilk ölçü başının yeri, güven). Saf hesap.
//!
//! Model ölçü başlarını vuruş vuruş verir; şarkı haritası ise parça parça düzenli ölçü kullanır: ölçü
//! (2–7 vuruş) ve yeri yalnızca model art arda birkaç ölçü boyunca başka bir düzen gösterince değişir
//! (Viterbi; yöntem ve sayılar ölçümden önce yazıldı: `docs/arastirma/olcu-olcum/ON-KAYIT.md`).
//! Güven, bulunan ölçü başlarının modelinkilerle uyuşmasıdır (F-ölçüsü).

use serde::{Deserialize, Serialize};

use super::beats::BeatGrid;

/// Modelin bir şarkıdaki sonucu: vuruş ve ölçü başı zamanları (sn, artan). Model çalışmadıysa
/// (şarkı çok uzun, çözülemedi) ikisi de boştur: ritim o zaman Lyraska'nın kendi analiziyle bulunur.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NetRhythm {
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Ölçünün seçilmiş hâli.
#[derive(Debug, Clone, PartialEq)]
pub struct NetMeter {
    /// Ölçüdeki vuruş: şarkıda en çok vuruşu kapsayan ölçü uzunluğu.
    pub meter: usize,
    /// İlk tam ölçünün başladığı vuruşun sırası (0..meter).
    pub downbeat_phase: usize,
    /// Modelin ölçü başlarıyla uyuşma (0..1).
    pub confidence: f32,
    /// Ölçü başlarının vuruş sırası (artan); ölçü şarkı içinde değişebilir.
    pub bar_starts: Vec<usize>,
}

/// Izgara için en az vuruş (şarkı haritası 8 vuruştan azında kurulmaz).
pub const MIN_BEATS: usize = 8;
/// Tempo değişimi aranırken şarkının bölündüğü parça (sn) ve "değişken" sayılan oran (%8; Lyraska'nın
/// kendi takipçisiyle aynı ölçüt, `beats.rs`).
const SEGMENT_SECONDS: f64 = 20.0;
const VARIABLE_TEMPO_RATIO: f64 = 1.08;
/// Akla yatkın tempo (BPM): dışındaysa (ör. ambiyans şarkıda dağınık birkaç sahte vuruş) ızgara
/// sayılmaz, Lyraska'nın kendi takipçisi kullanılır.
const MIN_BPM: f64 = 40.0;
const MAX_BPM: f64 = 250.0;
/// Aranan ölçüler.
const METERS: std::ops::RangeInclusive<usize> = 2..=7;
/// Modelin ölçü başı vuruşa taşınmıştır (`rhythm_model::pick`); eşleşme payı (sn).
const SAME_BEAT: f64 = 1e-6;
/// Parça parça ölçünün sayıları (ön kayıt; hiçbir veride ayarlanmadı): modelin ölçü başını kaçırma
/// olasılığı (α; kaçırmalar art arda gelir, işaretsiz vuruş zayıf kanıt), ölçü başı olmayan vuruşu
/// işaretleme olasılığı (β) ve ölçü değişiminin olasılığı (ε). Tek ölçülük sapmayı izlemek iki geçiş
/// (≈ 13,8 nat), görmezden gelmek ölçü başına ≈ 2,9 nat: yol ≈ 5 ölçü art arda başka düzen görünce değişir.
const MISS: f64 = 0.5;
const FALSE_MARK: f64 = 0.05;
const CHANGE: f64 = 1e-3;
/// İşaretsiz vuruş, bu kadar vuruş içinde işaretli bir ölçü başı varsa kanıttır; yoksa yansız (modelin hiç
/// ölçü başı bulmadığı sessiz giriş, çıkış ya da arada en uzun ölçü yeğlenmesin; bağımsız inceleme).
const EVIDENCE_REACH: usize = 16;

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    Some(if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    })
}

/// Vuruş aralıklarının ortancası (sn).
fn median_interval(beats: &[f64]) -> Option<f64> {
    let mut intervals: Vec<f64> = beats.windows(2).map(|w| w[1] - w[0]).collect();
    median(&mut intervals).filter(|&i| i > 0.0)
}

impl NetRhythm {
    /// Vuruş ızgarası: tempo 0,2–2 sn'lik vuruş aralıklarının ortancasından (0,1 BPM'e yuvarlı); 20 sn'lik
    /// parçaların (ilk vuruştan sayılır) ortanca aralıkları birbirinden %8'den çok ayrılıyorsa tempo
    /// değişken. Tempo 40–250 BPM dışındaysa ızgara yok.
    pub fn grid(&self) -> Option<BeatGrid> {
        if self.beats.len() < MIN_BEATS {
            return None;
        }
        // Ortanca, 0,2–2 sn arasındaki aralıklardan (`evaluate::interval_bpm`, ölçümlerle aynı): model
        // zaman zaman fazladan sık vuruş verir (GTZAN metal_00019: tüm aralıklarla 375, böyle 214 BPM).
        let bpm = super::evaluate::interval_bpm(&self.beats)?;
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return None;
        }
        let first = self.beats[0];
        let mut segments: Vec<f64> = Vec::new();
        let mut start = 0;
        while start < self.beats.len() {
            // Parçanın sırası zamandan: vuruşsuz bir boşluk parçaları kaydırmaz.
            let k = ((self.beats[start] - first) / SEGMENT_SECONDS).floor();
            let limit = first + SEGMENT_SECONDS * (k + 1.0);
            let end = self.beats[start..]
                .iter()
                .position(|&b| b >= limit)
                .map_or(self.beats.len(), |p| start + p);
            if end - start >= 4 {
                if let Some(i) = median_interval(&self.beats[start..end]) {
                    segments.push(i);
                }
            }
            start = end.max(start + 1);
        }
        let (lo, hi) = segments
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(lo, hi), &s| {
                (lo.min(s), hi.max(s))
            });
        let variable_tempo = segments.len() >= 2 && hi / lo > VARIABLE_TEMPO_RATIO;
        Some(BeatGrid {
            bpm,
            beats: self.beats.clone(),
            variable_tempo,
        })
    }

    /// Modelin ölçü başlarına en olası parça parça düzenli ölçü (Viterbi). 4/4'ü 2/4'e bölmez: fazladan
    /// ölçü başları işaretsiz kalır. Eşitlikte (pratikte olmaz: işaretler yeri belirler) son vuruştaki durum
    /// küçük ölçü ve küçük yer, öncül küçük ölçü. Ölçü başı ikiden azsa 4/4, güven 0.
    pub fn meter(&self) -> NetMeter {
        let n = self.beats.len();
        let marked: Vec<bool> = self
            .beats
            .iter()
            .map(|&b| has_near(&self.downbeats, b))
            .collect();
        let total = marked.iter().filter(|&&m| m).count();
        if total < 2 {
            return NetMeter {
                meter: 4,
                downbeat_phase: 0,
                confidence: 0.0,
                bar_starts: (0..n).step_by(4).collect(),
            };
        }
        let path = viterbi(&marked);
        let bar_starts: Vec<usize> = (0..n).filter(|&i| path[i].1 == 0).collect();
        // En çok vuruşu kapsayan ölçü (eşitlikte küçüğü).
        let mut covered = [0usize; 8];
        for &(m, _) in &path {
            covered[m] += 1;
        }
        let meter = METERS
            .fold((4, 0), |best, m| {
                if covered[m] > best.1 {
                    (m, covered[m])
                } else {
                    best
                }
            })
            .0;
        let hits = bar_starts.iter().filter(|&&i| marked[i]).count();
        let confidence = 2.0 * hits as f64 / (bar_starts.len() + total) as f64;
        NetMeter {
            meter,
            downbeat_phase: bar_starts.first().map_or(0, |&i| i % meter),
            confidence: confidence as f32,
            bar_starts,
        }
    }
}

/// Vuruş başına en olası `(ölçü, ölçüdeki yer)` yolu (ön kayıttaki gizli Markov modeli).
fn viterbi(marked: &[bool]) -> Vec<(usize, usize)> {
    let states: Vec<(usize, usize)> = METERS.flat_map(|m| (0..m).map(move |p| (m, p))).collect();
    let index = |m: usize, p: usize| states.iter().position(|&s| s == (m, p)).unwrap_or(0);
    let (hit, miss) = ((1.0 - MISS).ln(), MISS.ln());
    let (false_mark, quiet) = (FALSE_MARK.ln(), (1.0 - FALSE_MARK).ln());
    let change = CHANGE.ln();
    // İşaretsiz vuruşun yakınında (±EVIDENCE_REACH) işaret var mı.
    let mut near = vec![false; marked.len()];
    for (i, _) in marked.iter().enumerate().filter(|(_, &m)| m) {
        let lo = i.saturating_sub(EVIDENCE_REACH);
        let hi = (i + EVIDENCE_REACH).min(marked.len() - 1);
        near[lo..=hi].iter_mut().for_each(|n| *n = true);
    }
    let emit = |i: usize, p: usize| match (p == 0, marked[i], near[i]) {
        (_, false, false) => 0.0,
        (true, true, _) => hit,
        (true, false, _) => miss,
        (false, true, _) => false_mark,
        (false, false, _) => quiet,
    };
    // Her durumun öncülü: ölçü içinde bir önceki yer; ölçü başında herhangi bir ölçünün son yeri.
    let ends: Vec<usize> = METERS.map(|m| index(m, m - 1)).collect();
    let mut score: Vec<f64> = states.iter().map(|&(_, p)| emit(0, p)).collect();
    let mut back: Vec<Vec<u8>> = Vec::with_capacity(marked.len());
    back.push(vec![0; states.len()]);
    for i in 1..marked.len() {
        let mut next = vec![f64::NEG_INFINITY; states.len()];
        let mut from = vec![0u8; states.len()];
        for (s, &(m, p)) in states.iter().enumerate() {
            let (best, arg) = if p > 0 {
                let prev = index(m, p - 1);
                (score[prev], prev)
            } else {
                ends.iter().fold((f64::NEG_INFINITY, 0), |best, &e| {
                    let cost = if states[e].0 == m { 0.0 } else { change };
                    let v = score[e] + cost;
                    if v > best.0 + 1e-12 {
                        (v, e)
                    } else {
                        best
                    }
                })
            };
            next[s] = best + emit(i, p);
            from[s] = arg as u8;
        }
        score = next;
        back.push(from);
    }
    let mut state = (0..states.len()).fold(0, |best, s| {
        if score[s] > score[best] + 1e-12 {
            s
        } else {
            best
        }
    });
    let mut path = vec![(0, 0); marked.len()];
    for i in (0..marked.len()).rev() {
        path[i] = states[state];
        state = usize::from(back[i][state]);
    }
    path
}

/// `downbeats`'te `b`'ye [`SAME_BEAT`]'ten yakın bir ölçü başı var mı. Sıralıysa (modelin ve önbelleğin
/// sonucu) ikili aramayla: uzun şarkıda (4 saat ≈ 30 000 vuruş) vuruş × ölçü başı tarama olmasın.
fn has_near(downbeats: &[f64], b: f64) -> bool {
    if !downbeats.is_sorted() {
        return downbeats.iter().any(|d| (d - b).abs() <= SAME_BEAT);
    }
    // `(d − b).abs() ≤ S` ⇔ `−S ≤ d − b ≤ S`; `d − b` d'yle birlikte artar.
    let first = downbeats.partition_point(|d| d - b < -SAME_BEAT);
    downbeats.get(first).is_some_and(|d| d - b <= SAME_BEAT)
}

#[cfg(test)]
mod tests {
    /// İkili arama doğrusal taramayla aynı karar verir (sınırda, eşitlikte, sırasız girdide).
    #[test]
    fn yakin_olcu_basi_aramasi_taramayla_ayni() {
        let mut state = 7u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..200 {
            let mut downbeats: Vec<f64> = (0..20)
                .map(|_| (next() * 40.0 * 50.0).round() / 50.0)
                .collect();
            downbeats.sort_by(f64::total_cmp);
            for _ in 0..50 {
                let b = (next() * 40.0 * 50.0).round() / 50.0
                    + [0.0, SAME_BEAT, -SAME_BEAT][(next() * 3.0) as usize % 3];
                let linear = downbeats.iter().any(|d| (d - b).abs() <= SAME_BEAT);
                assert_eq!(has_near(&downbeats, b), linear, "{b} {downbeats:?}");
                let mut shuffled = downbeats.clone();
                shuffled.reverse();
                assert_eq!(has_near(&shuffled, b), linear);
            }
        }
    }

    use super::*;

    fn beats(n: usize, interval: f64) -> Vec<f64> {
        (0..n).map(|i| 0.3 + i as f64 * interval).collect()
    }

    #[test]
    fn tempo_ortanca_araliktan_ve_sabit() {
        let b = beats(100, 0.5);
        let net = NetRhythm {
            beats: b.clone(),
            downbeats: Vec::new(),
        };
        let grid = net.grid().expect("ızgara");
        assert_eq!(grid.bpm, 120.0);
        assert_eq!(grid.beats, b);
        assert!(!grid.variable_tempo);
        // Bir aykırı aralık ortancayı değiştirmez.
        let mut odd = b;
        odd.insert(50, odd[49] + 0.1);
        let grid = NetRhythm {
            beats: odd,
            downbeats: Vec::new(),
        }
        .grid()
        .expect("ızgara");
        assert_eq!(grid.bpm, 120.0);
    }

    #[test]
    fn fazladan_sik_vuruslar_tempoyu_bozmaz() {
        // 140 BPM (0,4286 sn); vuruşların %40'ından 0,1 sn sonra sahte vuruş. Bütün aralıkların
        // ortancası 0,3286 sn (183 BPM) olurdu; 0,1 sn'lik aralıklar atılınca 0,4286 sn.
        let mut b = Vec::new();
        for i in 0..60 {
            let t = 0.3 + i as f64 * 60.0 / 140.0;
            b.push(t);
            if i % 5 == 1 || i % 5 == 3 {
                b.push(t + 0.1);
            }
        }
        let grid = NetRhythm {
            beats: b,
            downbeats: Vec::new(),
        }
        .grid()
        .expect("ızgara");
        assert!((grid.bpm - 140.0).abs() < 0.2, "{}", grid.bpm);
    }

    #[test]
    fn tempo_degisince_degisken() {
        // 40 sn 120 BPM, sonra 40 sn 100 BPM (oran 1,2 > 1,08).
        let mut b = beats(80, 0.5);
        let last = *b.last().unwrap();
        b.extend((1..=67).map(|i| last + i as f64 * 0.6));
        let grid = NetRhythm {
            beats: b,
            downbeats: Vec::new(),
        }
        .grid()
        .expect("ızgara");
        assert!(grid.variable_tempo);
        // %5'lik oynama değişken sayılmaz.
        let mut b = beats(80, 0.5);
        let last = *b.last().unwrap();
        b.extend((1..=76).map(|i| last + i as f64 * 0.525));
        assert!(
            !NetRhythm {
                beats: b,
                downbeats: Vec::new()
            }
            .grid()
            .unwrap()
            .variable_tempo
        );
    }

    #[test]
    fn bosluktan_sonra_da_tempo_degisimi_gorulur() {
        // Bağımsız incelemenin karşı örneği: 15 sn 120 BPM, 25 sn boşluk, 40 sn 120 BPM, 40 sn 100 BPM.
        let mut b: Vec<f64> = (0..30).map(|i| i as f64 * 0.5).collect();
        b.extend((0..80).map(|i| 40.0 + i as f64 * 0.5));
        b.extend((0..67).map(|i| 80.0 + i as f64 * 0.6));
        let grid = NetRhythm {
            beats: b,
            downbeats: Vec::new(),
        }
        .grid()
        .expect("ızgara");
        assert!(grid.variable_tempo);
    }

    #[test]
    fn akla_yatkin_olmayan_tempoda_izgara_yok() {
        // Beş dakikaya dağılmış on "vuruş": 2 BPM.
        let sparse = NetRhythm {
            beats: beats(10, 30.0),
            downbeats: Vec::new(),
        };
        assert!(sparse.grid().is_none());
        for (interval, ok) in [
            (60.0 / 39.0, false),
            (60.0 / 41.0, true),
            (0.24, true),
            (0.23, false),
        ] {
            let net = NetRhythm {
                beats: beats(20, interval),
                downbeats: Vec::new(),
            };
            assert_eq!(net.grid().is_some(), ok, "aralık {interval}");
        }
    }

    #[test]
    fn az_vurusta_izgara_yok() {
        let net = NetRhythm {
            beats: beats(MIN_BEATS - 1, 0.5),
            downbeats: Vec::new(),
        };
        assert!(net.grid().is_none());
        assert!(NetRhythm {
            beats: beats(MIN_BEATS, 0.5),
            downbeats: Vec::new()
        }
        .grid()
        .is_some());
    }

    fn with_downbeats(n: usize, every: usize, phase: usize) -> NetRhythm {
        let b = beats(n, 0.5);
        let d = (phase..n).step_by(every).map(|i| b[i]).collect();
        NetRhythm {
            beats: b,
            downbeats: d,
        }
    }

    #[test]
    fn olcu_ve_baslangic_modelin_olcu_baslarindan() {
        for (every, phase) in [(4, 0), (4, 3), (3, 1), (2, 1), (5, 2), (7, 6), (6, 0)] {
            let m = with_downbeats(84, every, phase).meter();
            assert_eq!(
                (m.meter, m.downbeat_phase),
                (every, phase),
                "{every}/{phase}"
            );
            assert!((m.confidence - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn olcu_guveni_uyusmayla_duser() {
        // 4/4, ölçü başlarının dörtte biri bir vuruş kaymış: el hesabı. 84 vuruş, 21 ölçü başı; 16'sı
        // yerinde, 5'i kayık. Seçilen 4/0: tahmin 21, isabet 16 → F = 32/42.
        let mut net = with_downbeats(84, 4, 0);
        for k in [1usize, 5, 9, 13, 17] {
            net.downbeats[k] = net.beats[4 * k + 1];
        }
        let m = net.meter();
        assert_eq!((m.meter, m.downbeat_phase), (4, 0));
        assert!(
            (m.confidence - 32.0 / 42.0).abs() < 1e-6,
            "{}",
            m.confidence
        );
    }

    /// Ölçü uzunlukları verilen (her ölçü bir uzunluk) model sonucu: 0,5 sn aralıklı vuruşlar,
    /// her ölçünün ilk vuruşu işaretli. Dönen ikincisi ölçü başlarının vuruş sırası.
    fn with_bars(lengths: &[usize]) -> (NetRhythm, Vec<usize>) {
        let n: usize = lengths.iter().sum();
        let b = beats(n, 0.5);
        let mut starts = Vec::new();
        let mut at = 0;
        for &len in lengths {
            starts.push(at);
            at += len;
        }
        let d = starts.iter().map(|&i| b[i]).collect();
        (
            NetRhythm {
                beats: b,
                downbeats: d,
            },
            starts,
        )
    }

    #[test]
    fn olcu_sarki_icinde_degisince_izlenir() {
        // 24 ölçü 4/4, sonra 16 ölçü 3/4, sonra yine 12 ölçü 4/4.
        let lengths: Vec<usize> = [vec![4; 24], vec![3; 16], vec![4; 12]].concat();
        let (net, starts) = with_bars(&lengths);
        let m = net.meter();
        assert_eq!(m.bar_starts, starts);
        assert_eq!(m.meter, 4, "en çok vuruşu 4'lük ölçüler kapsar");
        assert!((m.confidence - 1.0).abs() < 1e-6);
    }

    #[test]
    fn araya_giren_iki_vurusluk_olcu_izlenir() {
        // 4/4'te tek bir 2/4 ölçü: sonraki bütün ölçü başları iki vuruş kayar.
        let lengths: Vec<usize> = [vec![4; 20], vec![2], vec![4; 20]].concat();
        let (net, starts) = with_bars(&lengths);
        assert_eq!(net.meter().bar_starts, starts);
    }

    #[test]
    fn kisa_sapma_gormezden_gelinir() {
        // 4/4; modelin ölçü başları iki ölçü boyunca bir vuruş kaymış, sonra yerine dönmüş: düzen
        // değişmez (iki ölçülük kanıt geçiş bedelini karşılamaz).
        let (mut net, starts) = with_bars(&[4; 40]);
        for k in [20usize, 21] {
            net.downbeats[k] = net.beats[4 * k + 1];
        }
        let m = net.meter();
        assert_eq!(m.bar_starts, starts);
        assert_eq!((m.meter, m.downbeat_phase), (4, 0));
    }

    #[test]
    fn isaretsiz_uzun_arada_olcu_korunur() {
        // 4/4; ortada 64 vuruş (16 ölçü) modelin hiç ölçü başı işaretlemediği bir ara: ölçü ve yer korunur
        // (işaretsiz vuruş zayıf kanıt; büyük ölçüye kaymaz).
        let (mut net, starts) = with_bars(&[4; 48]);
        net.downbeats
            .retain(|&t| !(t >= net.beats[64] && t < net.beats[128]));
        let m = net.meter();
        assert_eq!(m.bar_starts, starts);
    }

    /// Modelin hiç ölçü başı işaretlemediği uzun giriş, çıkış ya da ara (sessizlik, ambiyans): kanıt yok,
    /// ölçü korunur (bağımsız inceleme: işaretsiz vuruşlar en uzun ölçüyü yeğletiyordu, ≈ 100 vuruşta 7'ye
    /// kayıyordu).
    #[test]
    fn isaretsiz_uzun_giris_ve_cikista_olcu_korunur() {
        // Giriş: ilk 160 vuruş işaretsiz; çıkış: son 160 vuruş işaretsiz; ara: ortada 320 vuruş.
        for (from, to) in [(0usize, 160usize), (480, 640), (160, 480)] {
            let (mut net, starts) = with_bars(&[4; 160]);
            let (lo, hi) = (net.beats[from], net.beats[to - 1]);
            net.downbeats.retain(|&t| t < lo || t > hi);
            let m = net.meter();
            assert_eq!(m.bar_starts, starts, "işaretsiz {from}..{to}");
            assert_eq!(m.meter, 4);
        }
        // Yalnızca iki ölçü başı: eski kuraldaki gibi 4.
        let (mut net, _) = with_bars(&[4; 100]);
        net.downbeats = vec![net.beats[0], net.beats[4]];
        assert_eq!(net.meter().meter, 4);
    }

    #[test]
    fn olcu_basi_yoksa_dort_ve_guven_sifir() {
        let net = NetRhythm {
            beats: beats(40, 0.5),
            downbeats: vec![0.3],
        };
        let m = net.meter();
        assert_eq!((m.meter, m.downbeat_phase, m.confidence), (4, 0, 0.0));
        assert_eq!(m.bar_starts, (0..40).step_by(4).collect::<Vec<_>>());
    }
}
