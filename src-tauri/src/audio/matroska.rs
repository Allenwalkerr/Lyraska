//! Matroska/WebM'den symphonia'nın dışarı vermediği iki bilgi: Segment başlığı (`Info/Title`) ve
//! son sesli bloğun `DiscardPadding`'i.
//!
//! Symphonia'nın okuyucusu ikisini de ayrıştırır ama atar. Burada dosya yalnızca gereken yerlerden
//! okunur: üst düzey öğeler boyutlarına bakılarak atlanır (YouTube dosyalarında yüzlerce küme
//! vardır; yalnızca sonuncusunun içine girilir). Boyutu bilinmeyen (canlı akış) küme yalnızca
//! sonuncusu olabilir. Bozuk ya da beklenmedik yapıda hep `None` döner, hata vermez.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const ID_SEGMENT: u32 = 0x1853_8067;
const ID_INFO: u32 = 0x1549_A966;
const ID_TITLE: u32 = 0x7BA9;
const ID_CLUSTER: u32 = 0x1F43_B675;
const ID_BLOCK_GROUP: u32 = 0xA0;
const ID_BLOCK: u32 = 0xA1;
const ID_SIMPLE_BLOCK: u32 = 0xA3;
const ID_DISCARD_PADDING: u32 = 0x75A2;
/// Boyutu bilinmeyen kümeyi bitiren üst düzey öğeler (sonraki küme, Info, Cues, Tags, Chapters,
/// Attachments, Tracks, SeekHead).
const LEVEL_ONE: [u32; 8] = [
    ID_CLUSTER,
    ID_INFO,
    0x1C53_BB6B,
    0x1254_C367,
    0x1043_A770,
    0x1941_A469,
    0x1654_AE6B,
    0x114D_9B74,
];

/// Başlık metni ve gezinti için üst sınırlar (bozuk dosya belleği şişirmesin, sonsuz dönmesin).
const MAX_TITLE_BYTES: u64 = 4096;
const MAX_ELEMENTS: usize = 2_000_000;

struct Header {
    id: u32,
    /// Yük boyutu; `None` = bilinmiyor (yalnızca canlı akışlarda).
    size: Option<u64>,
    /// Yükün dosyadaki başı.
    data: u64,
}

impl Header {
    fn end(&self) -> u64 {
        self.size.map_or(u64::MAX, |s| self.data.saturating_add(s))
    }
}

/// EBML değişken uzunluklu sayısı: (değer, bayt sayısı, bütün değer bitleri 1 mi).
/// `keep_marker`: öğe kimliklerinde uzunluk işareti değerin parçasıdır, boyutlarda değildir.
fn vint(r: &mut impl Read, keep_marker: bool) -> Option<(u64, u32, bool)> {
    let mut first = [0u8; 1];
    r.read_exact(&mut first).ok()?;
    let len = first[0].leading_zeros() + 1;
    if len > 8 {
        return None;
    }
    let marker = 1u64 << (8 - len);
    let mut value = u64::from(first[0]);
    if !keep_marker {
        value &= marker - 1;
    }
    let mask = (marker - 1) as u8;
    let mut ones = first[0] & mask == mask;
    for _ in 1..len {
        let mut b = [0u8; 1];
        r.read_exact(&mut b).ok()?;
        ones &= b[0] == 0xFF;
        value = (value << 8) | u64::from(b[0]);
    }
    Some((value, len, ones))
}

fn header<R: Read + Seek>(r: &mut R) -> Option<Header> {
    let (id, id_len, _) = vint(r, true)?;
    if id_len > 4 {
        return None;
    }
    let (size, _, unknown) = vint(r, false)?;
    let data = r.stream_position().ok()?;
    Some(Header {
        id: id as u32,
        size: (!unknown).then_some(size),
        data,
    })
}

/// Segment'in yükünün başı ve sonu.
fn segment<R: Read + Seek>(r: &mut R) -> Option<(u64, u64)> {
    let ebml = header(r)?;
    r.seek(SeekFrom::Start(ebml.end())).ok()?;
    let seg = header(r)?;
    (seg.id == ID_SEGMENT).then(|| (seg.data, seg.end()))
}

/// Segment başlığı (`Info/Title`); yoksa ya da boşsa `None`. Şarkı adı etiketi yoksa şarkı adı
/// olarak kullanılır (ffmpeg `-metadata title=` ve yt-dlp videonun başlığını buraya yazar).
pub(crate) fn segment_title(path: &Path) -> Option<String> {
    let mut r = BufReader::new(File::open(path).ok()?);
    let (start, end) = segment(&mut r)?;
    r.seek(SeekFrom::Start(start)).ok()?;
    for _ in 0..MAX_ELEMENTS {
        if r.stream_position().ok()? >= end {
            return None;
        }
        let h = header(&mut r)?;
        match h.id {
            ID_INFO => {
                let info_end = h.end().min(end);
                for _ in 0..MAX_ELEMENTS {
                    if r.stream_position().ok()? >= info_end {
                        break;
                    }
                    let c = header(&mut r)?;
                    let size = c.size?;
                    if c.id == ID_TITLE {
                        if size > MAX_TITLE_BYTES {
                            return None;
                        }
                        let mut bytes = vec![0u8; size as usize];
                        r.read_exact(&mut bytes).ok()?;
                        let text = String::from_utf8_lossy(&bytes);
                        let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                        return (!text.is_empty()).then(|| text.to_owned());
                    }
                    r.seek(SeekFrom::Start(c.end())).ok()?;
                }
                return None;
            }
            // Info kümelerden önce gelir; kümeye varıldıysa yoktur.
            ID_CLUSTER => return None,
            _ => {
                r.seek(SeekFrom::Start(h.end())).ok()?;
            }
        }
    }
    None
}

/// `track` parçasının son bloğunun `DiscardPadding`'i (nanosaniye): akışın sonundan atılacak süre,
/// Opus'ta kodlayıcının son pakete eklediği dolgu. Son blok `BlockGroup` değilse ya da dolgu
/// yazılmamışsa `None`.
pub(crate) fn last_discard_padding(path: &Path, track: u64) -> Option<i64> {
    let mut r = BufReader::new(File::open(path).ok()?);
    let (start, end) = segment(&mut r)?;
    r.seek(SeekFrom::Start(start)).ok()?;
    // Son kümenin (yük başı, yük sonu).
    let mut last_cluster = None;
    for _ in 0..MAX_ELEMENTS {
        if r.stream_position().ok()? >= end {
            break;
        }
        let Some(h) = header(&mut r) else { break };
        // Boyutu bilinmeyen öğeyi atlayıp sonrasına güvenle geçilemez (canlı akış kaydında birden
        // çok bilinmeyen boyutlu küme olabilir; sonuncusu yanlış seçilirdi): dolgu bilinmiyor sayılır.
        h.size?;
        if h.id == ID_CLUSTER {
            last_cluster = Some((h.data, h.end().min(end)));
        }
        r.seek(SeekFrom::Start(h.end().min(end))).ok()?;
    }
    let (cluster, cluster_end) = last_cluster?;
    r.seek(SeekFrom::Start(cluster)).ok()?;
    let mut padding = None;
    for _ in 0..MAX_ELEMENTS {
        if r.stream_position().ok()? >= cluster_end {
            break;
        }
        let Some(h) = header(&mut r) else { break };
        // Boyutu bilinmeyen kümeyi sonraki üst düzey öğe bitirir.
        if LEVEL_ONE.contains(&h.id) {
            break;
        }
        let element_end = h.end().min(cluster_end);
        match h.id {
            ID_SIMPLE_BLOCK => {
                if vint(&mut r, false).is_some_and(|(n, _, _)| n == track) {
                    padding = None;
                }
            }
            ID_BLOCK_GROUP => {
                let (mut block_track, mut pad) = (None, None);
                while r.stream_position().ok()? < element_end {
                    let c = header(&mut r)?;
                    let size = c.size?;
                    match c.id {
                        ID_BLOCK => block_track = vint(&mut r, false).map(|(n, _, _)| n),
                        ID_DISCARD_PADDING if (1..=8).contains(&size) => {
                            let mut bytes = [0u8; 8];
                            let n = size as usize;
                            r.read_exact(&mut bytes[8 - n..]).ok()?;
                            // İşaretli tamsayı: yüksek bit doluysa işaret genişletilir.
                            if bytes[8 - n] & 0x80 != 0 {
                                bytes[..8 - n].fill(0xFF);
                            }
                            pad = Some(i64::from_be_bytes(bytes));
                        }
                        _ => {}
                    }
                    r.seek(SeekFrom::Start(c.end())).ok()?;
                }
                if block_track == Some(track) {
                    padding = pad;
                }
            }
            _ => {}
        }
        r.seek(SeekFrom::Start(element_end)).ok()?;
    }
    padding
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test: başarısızlık testi düşürür")]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Tek baytlık boyutlu öğe (yükler 127 baytı geçmez).
    fn element(id: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.push(0x80 | payload.len() as u8);
        out.extend_from_slice(payload);
        out
    }

    /// Küme: zaman damgası + çocuklar; `unknown` ise boyutu bilinmiyor (canlı akış gibi).
    fn cluster(children: &[Vec<u8>], unknown: bool) -> Vec<u8> {
        let mut body = element(&[0xE7], &[0]);
        for c in children {
            body.extend_from_slice(c);
        }
        let mut out = vec![0x1F, 0x43, 0xB6, 0x75];
        if unknown {
            out.push(0xFF);
        } else {
            out.extend_from_slice(&[0x40 | (body.len() >> 8) as u8, body.len() as u8]);
        }
        out.extend_from_slice(&body);
        out
    }

    fn block_group(track: u8, padding: Option<&[u8]>) -> Vec<u8> {
        let mut body = element(&[0xA1], &[0x80 | track, 0, 0, 0, 1, 2, 3]);
        if let Some(p) = padding {
            body.extend(element(&[0x75, 0xA2], p));
        }
        element(&[0xA0], &body)
    }

    fn simple_block(track: u8) -> Vec<u8> {
        element(&[0xA3], &[0x80 | track, 0, 0, 0, 1, 2, 3])
    }

    /// Küçük bir WebM yazar; Segment boyutu bilinmiyor.
    fn webm(name: &str, title: Option<&str>, clusters: &[Vec<u8>]) -> PathBuf {
        let mut info = element(&[0x2A, 0xD7, 0xB1], &[0x0F, 0x42, 0x40]);
        if let Some(t) = title {
            info.extend(element(&[0x7B, 0xA9], t.as_bytes()));
        }
        let mut file = element(&[0x1A, 0x45, 0xDF, 0xA3], &element(&[0x42, 0x82], b"webm"));
        file.extend_from_slice(&[0x18, 0x53, 0x80, 0x67, 0xFF]);
        file.extend(element(&[0xEC], &[0, 0]));
        file.extend(element(&[0x15, 0x49, 0xA9, 0x66], &info));
        for c in clusters {
            file.extend_from_slice(c);
        }
        let path =
            std::env::temp_dir().join(format!("lyraska-mkv-{}-{name}.webm", std::process::id()));
        std::fs::write(&path, file).unwrap();
        path
    }

    #[test]
    fn segment_basligi_okunur_bos_ya_da_yoksa_none() {
        let blocks = [cluster(&[simple_block(1)], false)];
        let a = webm("a", Some("Şarkı"), &blocks);
        assert_eq!(segment_title(&a).as_deref(), Some("Şarkı"));
        let b = webm("b", Some("  "), &blocks);
        assert_eq!(segment_title(&b), None);
        let c = webm("c", None, &blocks);
        assert_eq!(segment_title(&c), None);
        for p in [a, b, c] {
            std::fs::remove_file(p).ok();
        }
    }

    #[test]
    fn son_blogun_dolgusu_okunur_yalniz_son_kume_ve_dogru_parca() {
        // 13 500 000 ns (648 örnek) = 0xCD_FE_60; ilk kümedeki dolgu sayılmaz.
        let first = cluster(&[block_group(1, Some(&[0x01]))], false);
        let last = cluster(
            &[
                simple_block(1),
                block_group(2, Some(&[0x05])),
                block_group(1, Some(&[0x00, 0xCD, 0xFE, 0x60])),
            ],
            false,
        );
        let path = webm("son", Some("x"), &[first, last]);
        assert_eq!(last_discard_padding(&path, 1), Some(13_500_000));
        assert_eq!(last_discard_padding(&path, 2), Some(5));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn dolgu_yoksa_ya_da_son_blok_dolgusuzsa_none() {
        let no_group = webm("yok", None, &[cluster(&[simple_block(1)], false)]);
        assert_eq!(last_discard_padding(&no_group, 1), None);
        // Son blok dolgusuz: önceki bloğun dolgusu geçerli sayılmaz.
        let tail = webm(
            "kuyruk",
            None,
            &[cluster(
                &[block_group(1, Some(&[0x07])), simple_block(1)],
                false,
            )],
        );
        assert_eq!(last_discard_padding(&tail, 1), None);
        for p in [no_group, tail] {
            std::fs::remove_file(p).ok();
        }
    }

    #[test]
    fn negatif_dolgu_isaret_genisler_ve_boyutsuz_kume_okunur() {
        let negative = webm(
            "neg",
            None,
            &[cluster(&[block_group(1, Some(&[0xFF, 0xFE]))], false)],
        );
        assert_eq!(last_discard_padding(&negative, 1), Some(-2));
        let two_live = webm(
            "canli2",
            None,
            &[
                cluster(&[block_group(1, Some(&[0x09]))], true),
                cluster(&[block_group(1, Some(&[0x0A]))], true),
            ],
        );
        // Bilinmeyen boyutlu kümeden sonrası güvenle gezilemez: yanlış dolgu yerine `None`.
        assert_eq!(last_discard_padding(&two_live, 1), None);
        std::fs::remove_file(two_live).ok();
        let live = webm(
            "canli",
            None,
            &[cluster(&[block_group(1, Some(&[0x09]))], true)],
        );
        assert_eq!(last_discard_padding(&live, 1), None);
        for p in [negative, live] {
            std::fs::remove_file(p).ok();
        }
    }

    #[test]
    fn bozuk_dosya_none_verir_cokmez() {
        let path =
            std::env::temp_dir().join(format!("lyraska-mkv-bozuk-{}.webm", std::process::id()));
        std::fs::write(&path, [0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42]).unwrap();
        assert_eq!(segment_title(&path), None);
        assert_eq!(last_discard_padding(&path, 1), None);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn gercek_webm_dosyasinda_dolgu_ve_baslik_vardir() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/uc-uc-ton.webm");
        assert_eq!(segment_title(&path).as_deref(), Some("Üç Ton"));
        // ffmpeg: 648 örnek = 13,5 ms.
        assert_eq!(last_discard_padding(&path, 1), Some(13_500_000));
    }
}
