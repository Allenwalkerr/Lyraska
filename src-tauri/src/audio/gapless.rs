//! Boşluksuz çalma için kodlayıcı dolgusu (encoder delay / padding).
//!
//! Kayıplı kodlayıcılar sesin başına birkaç yüz–bin örnek sessizlik ekler,
//! sonunu da tam bloğa tamamlar. Bu dolgular atılmazsa ard arda çalınan
//! parçalar arasında (canlı albümler, kesintisiz DJ setleri) kısa bir boşluk
//! duyulur. Ogg Vorbis için bunu çözücü zaten yapar; MP3'te de çoğu zaman
//! (LAME etiketi), ama her zaman değil. MP4/M4A (AAC) için gereken bilgi dosyada
//! durur ama çözücü kullanmaz. MP4'te iki yerden okunur:
//!
//! - iTunes'un `iTunSMPB` etiketi: `" 00000000 00000840 000001CA 00000000003F31F6 ..."`
//!   (başlangıç dolgusu, son dolgu, gerçek örnek sayısı; onaltılık).
//! - Düzenleme listesi (`moov/trak/edts/elst`): ilk oynatılan kesimin başlangıcı
//!   (ses zaman ölçeğinde) ve süresi (film zaman ölçeğinde).
//!
//! MP3 ([`mp3_lame_trim`]): symphonia (0.6.1) gecikmeyi ve dolguyu ilk çerçevedeki Xing/Info
//! etiketinin LAME uzantısından alır, ama uzantının CRC'si tutmazsa uzantıyı **bütünüyle** yok sayar:
//! şarkı başta ~25 ms sessizlik ve sonda dolguyla çalar (boşluksuz albümde şarkı arası boşluk, dışarıdan
//! zamanlanmış sözlerde kayma). FFmpeg (`libavformat/mp3dec.c`, `mp3_parse_info_tag`) gecikmeyi ve dolguyu
//! CRC'ye bakmadan kullanır; CRC yalnızca ReplayGain'i ve kodlayıcı adını onaylar. Burada FFmpeg'in kuralı
//! uygulanır, yalnızca symphonia'nın atladığı dosyada (sağlam etiketi symphonia zaten uygular).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Bir dosyanın oynatılacak kısmı (örnek karesi cinsinden, çözülen akışın başından).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trim {
    /// Baştan atılacak kare sayısı.
    pub delay: u64,
    /// Gerçek ses uzunluğu (kare); bilinmiyorsa `None` (sona kadar).
    pub frames: Option<u64>,
}

/// Okunacak kutunun en büyük boyutu (bozuk dosyada belleği şişirmesin).
const MAX_BOX_READ: u64 = 16 * 1024 * 1024;

/// MP4/M4A dosyasındaki dolgu bilgisi. MP4 değilse ya da bilgi yoksa `None`.
pub fn mp4_trim(path: &Path, sample_rate: u32) -> Option<Trim> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let moov = find_top_level(&mut file, len, *b"moov")?;
    let mut info = Mp4Info::default();
    walk(&moov, &mut info, 0);
    if let Some((delay, frames)) = info.itunsmpb {
        return Some(Trim {
            delay,
            frames: (frames > 0).then_some(frames),
        });
    }
    let (media_time, segment) = info.audio_edit?;
    let media_scale = info.audio_timescale.filter(|&t| t > 0)?;
    let rate = u64::from(sample_rate);
    let delay = media_time * rate / media_scale;
    let frames = info
        .movie_timescale
        .filter(|&t| t > 0 && segment > 0)
        .map(|t| (u128::from(segment) * u128::from(rate) / u128::from(t)) as u64);
    (delay > 0 || frames.is_some()).then_some(Trim { delay, frames })
}

/// MP3'ün başından okunacak en çok bayt (ID3v2 etiketinden sonra): ilk çerçeve ve ardındakinin başlığı.
const MP3_HEAD_READ: usize = 16 * 1024;
/// Art arda en çok kaç ID3v2 etiketi atlanır (bozuk dosyada sonsuz döngü olmasın).
const MAX_ID3V2_TAGS: usize = 4;
/// MP3 çözücüsünün kendi gecikmesi (örnek): LAME etiketindeki başlangıç dolgusuna eklenir, sondaki
/// dolgudan düşülür (symphonia ve FFmpeg aynı sayıyı kullanır: 528 + 1).
const MP3_DECODER_DELAY: u32 = 528 + 1;

/// symphonia'nın uygulamadığı LAME/Info kırpması, FFmpeg'in kuralıyla. Yalnızca symphonia etiketten gecikme
/// bulamadığında (izin gecikmesi bilinmiyorsa) çağrılır; değerler symphonia'nın paket zamanlarına göredir (bkz.
/// [`info_trim`]). Kırpılacak bir şey yoksa `None`.
pub fn mp3_lame_trim(path: &Path) -> Option<Trim> {
    let head = read_mp3_head(path)?;
    let trim = info_trim(&head)?;
    Some(Trim {
        delay: trim.delay,
        // symphonia'nın sağlam etiketteki hesabı: toplam − gecikme − dolgu (taşmada 0). Dolgu bilinmiyorsa
        // (LAME uzantısı yok) FFmpeg de sona kadar çalar.
        frames: trim
            .total
            .filter(|_| trim.lame)
            .map(|t| t.saturating_sub(trim.delay + trim.padding)),
    })
}

/// Dosyanın ID3v2 etiket(ler)inden sonraki ilk [`MP3_HEAD_READ`] baytı.
fn read_mp3_head(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let mut start = 0u64;
    for _ in 0..MAX_ID3V2_TAGS {
        let mut header = [0u8; 10];
        file.seek(SeekFrom::Start(start)).ok()?;
        if file.read_exact(&mut header).is_err() || &header[..3] != b"ID3" {
            break;
        }
        start += id3v2_len(&header)?;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut head = Vec::with_capacity(MP3_HEAD_READ);
    file.take(MP3_HEAD_READ as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

/// ID3v2 etiketinin başlıkla (ve varsa altbilgiyle) birlikte uzunluğu; boyut "syncsafe" değilse `None`. Altbilgi
/// atlanmasa da sonuç değişmezdi ("3DI", sürüm, bayrak, 0x80'den küçük boyut baytları: içinde çerçeve eşlemesi
/// olamaz, ilk çerçeve aranırken çöp diye geçilir); yine de doğru uzunluk okunur.
fn id3v2_len(header: &[u8; 10]) -> Option<u64> {
    if header[6..10].iter().any(|&b| b >= 0x80) {
        return None;
    }
    let size = header[6..10]
        .iter()
        .fold(0u64, |acc, &b| (acc << 7) | u64::from(b));
    let footer = if header[5] & 0x10 != 0 { 10 } else { 0 };
    Some(10 + size + footer)
}

/// MPEG ses çerçevesi başlığının gereken kısmı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MpegHeader {
    /// 3: MPEG-1, 2: MPEG-2, 0: MPEG-2.5.
    version: u8,
    mono: bool,
    sample_rate: u32,
    /// Başlığın ardından 16 bitlik CRC var mı (koruma biti 0)?
    has_crc: bool,
    /// Çerçevenin bayt uzunluğu (başlık dahil).
    frame_len: usize,
}

/// Dört baytlık MPEG-1/2/2.5 Layer III başlığı; başka katman ya da geçersiz alan `None`.
fn mpeg_layer3_header(bytes: &[u8]) -> Option<MpegHeader> {
    let b = bytes.get(..4)?;
    if b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
        return None;
    }
    let version = (b[1] >> 3) & 3;
    // Layer III'ün kodu 01.
    if version == 1 || (b[1] >> 1) & 3 != 1 {
        return None;
    }
    let bitrate_index = usize::from(b[2] >> 4);
    let rate_index = usize::from((b[2] >> 2) & 3);
    if bitrate_index == 0 || bitrate_index == 15 || rate_index == 3 {
        return None;
    }
    const MPEG1_KBPS: [u32; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const MPEG2_KBPS: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    const RATES: [u32; 3] = [44_100, 48_000, 32_000];
    let (kbps, sample_rate, coefficient) = match version {
        3 => (MPEG1_KBPS[bitrate_index], RATES[rate_index], 144),
        2 => (MPEG2_KBPS[bitrate_index], RATES[rate_index] / 2, 72),
        _ => (MPEG2_KBPS[bitrate_index], RATES[rate_index] / 4, 72),
    };
    let padding = usize::from((b[2] >> 1) & 1);
    let frame_len = (coefficient * kbps * 1000 / sample_rate) as usize + padding;
    Some(MpegHeader {
        version,
        mono: b[3] >> 6 == 3,
        sample_rate,
        has_crc: b[1] & 1 == 0,
        frame_len,
    })
}

/// İlk çerçevedeki Xing/Info etiketinden FFmpeg'in kırpması, symphonia'nın paket zamanlarının biriminde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InfoTrim {
    /// Baştan atılacak örnek: LAME'in başlangıç dolgusu + 529, symphonia etiket çerçevesini ses paketi
    /// saydıysa bir çerçevelik örnek daha.
    delay: u64,
    /// Sondan atılacak örnek: LAME'in son dolgusu − 529 (eksiye düşmez).
    padding: u64,
    /// Akışın toplam örneği (Xing çerçeve sayısı × çerçeve başına örnek, ses sayılan etiket çerçevesi dahil);
    /// sayı yazılmamışsa `None`.
    total: Option<u64>,
    /// LAME uzantısı (kodlayıcı adı "LAME", "Lavf", "Lavc") bulundu mu? Yoksa yalnızca etiket çerçevesi atılır.
    lame: bool,
}

/// Dosyanın başındaki (ID3v2'den sonraki) baytlardan FFmpeg'in kırpması.
///
/// İlk çerçeve symphonia'nın yaptığı gibi bulunur: ilk geçerli Layer III başlığı, ardından gelen çerçevenin
/// başlığı ona benziyorsa (sürüm, hız, kanal; dosya orada bitiyorsa denetlenmez). İlk çerçeve Xing/Info etiketi
/// değilse `None`. FFmpeg (`mp3_parse_info_tag`) etiketi yan bilgiye bakmadan tanır, çerçeveyi atar ve LAME
/// uzantısından başlangıç dolgusu + 529, son dolgu − 529 alır (symphonia'yla aynı hesap). symphonia (0.6.1,
/// `is_maybe_info_tag`) ise yan bilgisi sıfır olmayan etiketi tanımaz: çerçeveyi ses paketi diye çözer ve paket
/// zamanları onu da sayar; o durumda gecikmeye ve toplama bir çerçeve eklenir. Yan bilgi sıfır ve LAME uzantısı
/// yoksa symphonia FFmpeg'le zaten aynıdır: `None`.
fn info_trim(head: &[u8]) -> Option<InfoTrim> {
    let (at, header) = first_layer3_frame(head)?;
    let frame = head.get(at..)?;
    let frame = &frame[..header.frame_len.min(frame.len())];
    // Etiket yan bilginin hemen ardından başlar (başlıktaki CRC hesaba katılmaz; symphonia ve FFmpeg de).
    let side_info = match (header.version == 3, header.mono) {
        (true, true) => 17,
        (true, false) => 32,
        (false, true) => 9,
        (false, false) => 17,
    };
    let tag = frame.get(4 + side_info..)?;
    let id = tag.get(..4)?;
    if id != b"Xing" && id != b"Info" {
        return None;
    }
    // symphonia'nın denetimi: başlıktan (ve varsa CRC'den) sonra etikete kadar yan bilgi sıfır olmalı.
    let header_len = if header.has_crc { 6 } else { 4 };
    let decoded_as_audio = frame
        .get(header_len..4 + side_info)
        .is_some_and(|side| side.iter().any(|&b| b != 0));
    let frame_samples: u64 = if header.version == 3 { 1152 } else { 576 };
    let extra = if decoded_as_audio { frame_samples } else { 0 };
    let flags = u32::from_be_bytes(tag.get(4..8)?.try_into().ok()?);
    let total = if flags & 1 != 0 {
        let count = u32::from_be_bytes(tag.get(8..12)?.try_into().ok()?);
        Some(u64::from(count) * frame_samples + extra)
    } else {
        None
    };
    // Çerçeve sayısı (4), bayt sayısı (4), içindekiler tablosu (100), nitelik (4): bayrağı olan yazılır.
    let skipped: usize = [(1, 4), (2, 4), (4, 100), (8, 4)]
        .iter()
        .filter(|(bit, _)| flags & bit != 0)
        .map(|(_, len)| len)
        .sum();
    // LAME uzantısı: kodlayıcı adı (9), sürüm (1), alçak geçiren (1), tepe (4), iki kazanç (2 + 2),
    // bayraklar (1), bit hızı (1), sonra 24 bitlik gecikme (12) ve dolgu (12).
    let lame = tag.get(8 + skipped..).and_then(|ext| {
        let encoder = ext.get(..4)?;
        if encoder != b"LAME" && encoder != b"Lavf" && encoder != b"Lavc" {
            return None;
        }
        let field = ext.get(21..24)?;
        let value = u32::from_be_bytes([0, field[0], field[1], field[2]]);
        let delay = (value >> 12) + MP3_DECODER_DELAY;
        let padding = (value & 0xFFF).saturating_sub(MP3_DECODER_DELAY);
        Some((u64::from(delay), u64::from(padding)))
    });
    if lame.is_none() && !decoded_as_audio {
        return None;
    }
    let (delay, padding) = lame.unwrap_or((0, 0));
    Some(InfoTrim {
        delay: extra + delay,
        padding,
        total,
        lame: lame.is_some(),
    })
}

/// İlk geçerli Layer III çerçevesi (yeri ve başlığı): ardından gelen çerçevenin başlığı da ona benzemeli
/// (symphonia'nın `read_mpeg_frame_strict` kuralı). Arada kalan çöp baytlar atlanır.
fn first_layer3_frame(head: &[u8]) -> Option<(usize, MpegHeader)> {
    let mut at = 0;
    while at + 4 <= head.len() {
        if head[at] == 0xFF && head[at + 1] & 0xE0 == 0xE0 {
            if let Some(header) = mpeg_layer3_header(&head[at..]) {
                let next = at + header.frame_len;
                let similar = match head.get(next..next + 4) {
                    Some(bytes) => mpeg_layer3_header(bytes).is_some_and(|n| {
                        n.version == header.version
                            && n.sample_rate == header.sample_rate
                            && n.mono == header.mono
                    }),
                    // Dosya (ya da okunan baş) orada bitiyor: symphonia da denetleyemez.
                    None => next >= head.len(),
                };
                if similar {
                    return Some((at, header));
                }
            }
        }
        at += 1;
    }
    None
}

/// `iTunSMPB` metnini okur: (başlangıç dolgusu, gerçek örnek sayısı).
pub fn parse_itunsmpb(text: &str) -> Option<(u64, u64)> {
    let fields: Vec<u64> = text
        .split_whitespace()
        .take(4)
        .map(|w| u64::from_str_radix(w, 16).ok())
        .collect::<Option<_>>()?;
    match fields[..] {
        [_, delay, _, frames] => Some((delay, frames)),
        _ => None,
    }
}

#[derive(Default)]
struct Mp4Info {
    movie_timescale: Option<u64>,
    /// Ses izinin zaman ölçeği ve düzenleme listesi (son okunan ses izi).
    audio_timescale: Option<u64>,
    audio_edit: Option<(u64, u64)>,
    itunsmpb: Option<(u64, u64)>,
}

/// Üst düzey kutular arasında `kind` olanı bulup içeriğini okur (mdat atlanır).
fn find_top_level(file: &mut File, len: u64, kind: [u8; 4]) -> Option<Vec<u8>> {
    let mut offset = 0u64;
    while offset + 8 <= len {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut header = [0u8; 16];
        file.read_exact(&mut header[..8]).ok()?;
        let mut size = u64::from(u32::from_be_bytes(header[..4].try_into().ok()?));
        let mut header_len = 8;
        if size == 1 {
            file.read_exact(&mut header[8..16]).ok()?;
            size = u64::from_be_bytes(header[8..16].try_into().ok()?);
            header_len = 16;
        } else if size == 0 {
            size = len - offset;
        }
        if size < header_len {
            return None;
        }
        if header[4..8] == kind {
            let body = size - header_len;
            if body > MAX_BOX_READ {
                return None;
            }
            let mut data = vec![0u8; body as usize];
            file.read_exact(&mut data).ok()?;
            return Some(data);
        }
        offset = offset.checked_add(size)?;
    }
    None
}

/// Bellekteki kutuları dolaşır.
fn walk(data: &[u8], info: &mut Mp4Info, depth: usize) {
    if depth > 8 {
        return;
    }
    let mut offset = 0usize;
    // Bir `trak` içindeki bilgiler yalnızca ses iziyse alınır.
    while let Some((kind, body, next)) = next_box(data, offset) {
        match &kind {
            b"trak" => {
                let mut track = Mp4Info::default();
                let mut is_audio = false;
                walk_track(body, &mut track, &mut is_audio, depth + 1);
                if is_audio && info.audio_timescale.is_none() {
                    info.audio_timescale = track.audio_timescale;
                    info.audio_edit = track.audio_edit;
                }
            }
            b"mvhd" => info.movie_timescale = header_timescale(body),
            b"udta" | b"ilst" => walk(body, info, depth + 1),
            b"meta" => walk(body.get(4..).unwrap_or_default(), info, depth + 1),
            b"----" => {
                if let Some(value) = itunes_freeform(body, "iTunSMPB") {
                    info.itunsmpb = parse_itunsmpb(&value);
                }
            }
            _ => {}
        }
        offset = next;
    }
}

fn walk_track(data: &[u8], track: &mut Mp4Info, is_audio: &mut bool, depth: usize) {
    if depth > 8 {
        return;
    }
    let mut offset = 0usize;
    while let Some((kind, body, next)) = next_box(data, offset) {
        match &kind {
            b"mdia" | b"edts" => walk_track(body, track, is_audio, depth + 1),
            b"mdhd" => track.audio_timescale = header_timescale(body),
            b"hdlr" => *is_audio |= body.get(8..12) == Some(b"soun"),
            b"elst" => track.audio_edit = first_edit(body),
            _ => {}
        }
        offset = next;
    }
}

/// (tür, içerik, sonraki kutunun yeri).
fn next_box(data: &[u8], offset: usize) -> Option<([u8; 4], &[u8], usize)> {
    let header = data.get(offset..offset + 8)?;
    let mut size = u32::from_be_bytes(header[..4].try_into().ok()?) as u64;
    let kind: [u8; 4] = header[4..8].try_into().ok()?;
    let mut header_len = 8usize;
    if size == 1 {
        size = u64::from_be_bytes(data.get(offset + 8..offset + 16)?.try_into().ok()?);
        header_len = 16;
    } else if size == 0 {
        size = (data.len() - offset) as u64;
    }
    let end = offset.checked_add(usize::try_from(size).ok()?)?;
    if size < header_len as u64 || end > data.len() {
        return None;
    }
    Some((kind, &data[offset + header_len..end], end))
}

/// `mvhd`/`mdhd` kutusundan zaman ölçeği.
fn header_timescale(body: &[u8]) -> Option<u64> {
    let at = if *body.first()? == 1 { 20 } else { 12 };
    Some(u64::from(u32::from_be_bytes(
        body.get(at..at + 4)?.try_into().ok()?,
    )))
}

/// Düzenleme listesindeki ilk oynatılan kesim: (başlangıç, süre).
fn first_edit(body: &[u8]) -> Option<(u64, u64)> {
    let version = *body.first()?;
    let count = u32::from_be_bytes(body.get(4..8)?.try_into().ok()?) as usize;
    let entry = if version == 1 { 20 } else { 12 };
    for i in 0..count.min(64) {
        let at = 8 + i * entry;
        let e = body.get(at..at + entry)?;
        let (duration, media_time) = if version == 1 {
            (
                u64::from_be_bytes(e[..8].try_into().ok()?),
                i64::from_be_bytes(e[8..16].try_into().ok()?),
            )
        } else {
            (
                u64::from(u32::from_be_bytes(e[..4].try_into().ok()?)),
                i64::from(i32::from_be_bytes(e[4..8].try_into().ok()?)),
            )
        };
        // −1: boş kesim (sessizlik); atla.
        if media_time >= 0 {
            return Some((media_time as u64, duration));
        }
    }
    None
}

/// iTunes serbest biçimli etiket (`----`: mean/name/data) adı eşleşirse değeri.
fn itunes_freeform(body: &[u8], wanted: &str) -> Option<String> {
    let mut offset = 0usize;
    let mut name = None;
    let mut value = None;
    while let Some((kind, inner, next)) = next_box(body, offset) {
        match &kind {
            b"name" => {
                name = inner
                    .get(4..)
                    .map(|b| String::from_utf8_lossy(b).into_owned())
            }
            b"data" => {
                value = inner
                    .get(8..)
                    .map(|b| String::from_utf8_lossy(b).into_owned())
            }
            _ => {}
        }
        offset = next;
    }
    (name.as_deref() == Some(wanted)).then_some(value).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn itunsmpb_okunur() {
        let text = " 00000000 00000840 000001CA 00000000003F31F6 00000000 00000000";
        assert_eq!(parse_itunsmpb(text), Some((0x840, 0x3F31F6)));
        assert_eq!(parse_itunsmpb("bozuk"), None);
        assert_eq!(parse_itunsmpb(" 0 1"), None);
    }

    /// Bir MP4 kutusu: boyut + tür + içerik.
    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn duzenleme_listesinden_dolgu() {
        // moov: mvhd (ölçek 1000), ses izi: elst (3000 ms, başlangıç 1024), mdhd (22050), hdlr soun.
        let mut mvhd = vec![0u8; 100];
        mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        let mut elst = vec![0, 0, 0, 0, 0, 0, 0, 1];
        elst.extend_from_slice(&3000u32.to_be_bytes());
        elst.extend_from_slice(&1024i32.to_be_bytes());
        elst.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        let mut mdhd = vec![0u8; 24];
        mdhd[12..16].copy_from_slice(&22_050u32.to_be_bytes());
        let mut hdlr = vec![0u8; 24];
        hdlr[8..12].copy_from_slice(b"soun");
        let mdia = [boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr)].concat();
        let trak = [
            boxed(b"edts", &boxed(b"elst", &elst)),
            boxed(b"mdia", &mdia),
        ]
        .concat();
        let moov = [boxed(b"mvhd", &mvhd), boxed(b"trak", &trak)].concat();
        let file = [
            boxed(b"ftyp", b"M4A \0\0\0\0"),
            boxed(b"mdat", &[0; 50]),
            boxed(b"moov", &moov),
        ]
        .concat();

        let path = crate::audio::test_util::temp_path("dolgu.m4a");
        std::fs::write(&path, file).unwrap();
        assert_eq!(
            mp4_trim(&path, 22_050),
            Some(Trim {
                delay: 1024,
                frames: Some(66_150)
            })
        );
        // Farklı örnekleme hızında oranlanır.
        assert_eq!(mp4_trim(&path, 44_100).unwrap().delay, 2048);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn mp4_olmayan_ya_da_bozuk_dosya() {
        let path = crate::audio::test_util::temp_path("bozuk.m4a");
        std::fs::write(&path, b"bu bir mp4 degil").unwrap();
        assert_eq!(mp4_trim(&path, 44_100), None);
        std::fs::write(&path, [0, 0, 0, 3, b'm', b'o', b'o', b'v']).unwrap();
        assert_eq!(mp4_trim(&path, 44_100), None);
        std::fs::remove_file(path).ok();
    }

    /// Bozma taramasının kaçırdığı (6 Kasım; tarama yalnızca `--lib` testleriyle): `iTunSMPB` etiketinin
    /// dosyanın içinden (udta/meta/ilst/----) okunması hiç sınanmıyordu.
    fn freeform(name: &str, value: &str) -> Vec<u8> {
        let mut mean = vec![0u8; 4];
        mean.extend_from_slice(b"com.apple.iTunes");
        let mut name_body = vec![0u8; 4];
        name_body.extend_from_slice(name.as_bytes());
        let mut data = vec![0, 0, 0, 1, 0, 0, 0, 0];
        data.extend_from_slice(value.as_bytes());
        boxed(
            b"----",
            &[
                boxed(b"mean", &mean),
                boxed(b"name", &name_body),
                boxed(b"data", &data),
            ]
            .concat(),
        )
    }

    /// `ilst` içeriğini `udta/meta` içine koyar (meta'nın 4 baytlık sürüm/bayrak alanıyla).
    fn udta(ilst: &[u8]) -> Vec<u8> {
        let mut meta = vec![0u8; 4];
        meta.extend_from_slice(&boxed(b"ilst", ilst));
        boxed(b"udta", &boxed(b"meta", &meta))
    }

    /// Ses izi: elst (başlangıç, süre ms), mdhd ölçeği, hdlr soun.
    fn audio_trak(edits: &[(u32, i32)], scale: u32) -> Vec<u8> {
        let mut elst = vec![0, 0, 0, 0];
        elst.extend_from_slice(&(edits.len() as u32).to_be_bytes());
        for &(duration, media_time) in edits {
            elst.extend_from_slice(&duration.to_be_bytes());
            elst.extend_from_slice(&media_time.to_be_bytes());
            elst.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        }
        let mut mdhd = vec![0u8; 24];
        mdhd[12..16].copy_from_slice(&scale.to_be_bytes());
        let mut hdlr = vec![0u8; 24];
        hdlr[8..12].copy_from_slice(b"soun");
        boxed(
            b"trak",
            &[
                boxed(b"edts", &boxed(b"elst", &elst)),
                boxed(
                    b"mdia",
                    &[boxed(b"mdhd", &mdhd), boxed(b"hdlr", &hdlr)].concat(),
                ),
            ]
            .concat(),
        )
    }

    fn mvhd(scale: u32) -> Vec<u8> {
        let mut body = vec![0u8; 100];
        body[12..16].copy_from_slice(&scale.to_be_bytes());
        boxed(b"mvhd", &body)
    }

    fn trim_of(moov: &[u8], rate: u32) -> Option<Trim> {
        let file = [boxed(b"ftyp", b"M4A \0\0\0\0"), boxed(b"moov", moov)].concat();
        let path = crate::audio::test_util::temp_path("dolgu-etiket.m4a");
        std::fs::write(&path, file).unwrap();
        let trim = mp4_trim(&path, rate);
        std::fs::remove_file(path).ok();
        trim
    }

    const SMPB: &str = " 00000000 00000840 000001CA 00000000003F31F6 00000000 00000000";

    #[test]
    fn itunsmpb_dosyadan_okunur_ve_duzenleme_listesinin_onune_gecer() {
        let trak = audio_trak(&[(3000, 1024)], 22_050);
        let tags = [
            freeform("Encoding Params", "vers"),
            freeform("iTunSMPB", SMPB),
        ]
        .concat();
        let moov = [mvhd(1000), trak.clone(), udta(&tags)].concat();
        let want = Some(Trim {
            delay: 0x840,
            frames: Some(0x3F31F6),
        });
        assert_eq!(trim_of(&moov, 22_050), want);
        // Etiket örnek sayısıdır: hızdan bağımsız.
        assert_eq!(trim_of(&moov, 44_100), want);
        // Başka adlı etiket sayılmaz: düzenleme listesi kullanılır.
        let other = [mvhd(1000), trak.clone(), udta(&freeform("iTunNORM", SMPB))].concat();
        assert_eq!(
            trim_of(&other, 22_050),
            Some(Trim {
                delay: 1024,
                frames: Some(66_150)
            })
        );
        // Etiketteki örnek sayısı 0: uzunluk bilinmiyor.
        let zero = " 00000000 00000840 000001CA 0000000000000000";
        let moov = [mvhd(1000), trak, udta(&freeform("iTunSMPB", zero))].concat();
        assert_eq!(
            trim_of(&moov, 22_050),
            Some(Trim {
                delay: 0x840,
                frames: None
            })
        );
    }

    #[test]
    fn duzenleme_listesinin_bos_kesimi_atlanir_sifirlar_dolgu_sayilmaz() {
        // İlk kesim boş (−1): ikinci kesim (başlangıç 2112, 2 sn) kullanılır.
        let moov = [mvhd(1000), audio_trak(&[(500, -1), (2000, 2112)], 44_100)].concat();
        assert_eq!(
            trim_of(&moov, 44_100),
            Some(Trim {
                delay: 2112,
                frames: Some(88_200)
            })
        );
        // Başlangıç 0 ama süre biliniyor: yalnızca uzunluk.
        let moov = [mvhd(1000), audio_trak(&[(1000, 0)], 44_100)].concat();
        assert_eq!(
            trim_of(&moov, 44_100),
            Some(Trim {
                delay: 0,
                frames: Some(44_100)
            })
        );
        // Başlangıç 0, film ölçeği 0 ya da süre 0: bilgi yok.
        let moov = [mvhd(0), audio_trak(&[(1000, 0)], 44_100)].concat();
        assert_eq!(trim_of(&moov, 44_100), None);
        let moov = [mvhd(1000), audio_trak(&[(0, 0)], 44_100)].concat();
        assert_eq!(trim_of(&moov, 44_100), None);
    }

    #[test]
    fn kutu_boyu_64_bit_ya_da_sona_kadar() {
        // udta 64 bitlik boyla (size = 1, ardından 8 baytlık boy).
        let inner = udta(&freeform("iTunSMPB", SMPB))[8..].to_vec();
        let mut big = 1u32.to_be_bytes().to_vec();
        big.extend_from_slice(b"udta");
        big.extend_from_slice(&((inner.len() + 16) as u64).to_be_bytes());
        big.extend_from_slice(&inner);
        let moov = [mvhd(1000), big].concat();
        assert_eq!(trim_of(&moov, 44_100).map(|t| t.delay), Some(0x840));
        // Son kutu boyu 0: dosyanın (kutunun) sonuna kadar.
        let mut open = 0u32.to_be_bytes().to_vec();
        open.extend_from_slice(b"udta");
        open.extend_from_slice(&inner);
        let moov = [mvhd(1000), open].concat();
        assert_eq!(trim_of(&moov, 44_100).map(|t| t.delay), Some(0x840));
    }

    #[test]
    fn cok_derin_ic_ice_kutu_okunmaz() {
        // Etiket `depth` kat udta içinde: 8 kata kadar okunur, daha derini (bozuk ya da kötü niyetli dosya)
        // dolaşılmaz.
        let nested = |depth: usize| {
            let mut b = udta(&freeform("iTunSMPB", SMPB));
            for _ in 1..depth {
                b = boxed(b"udta", &b);
            }
            [mvhd(1000), b].concat()
        };
        // udta → meta → ilst → ---- : etiket `depth + 2`. düzeyde dolaşılır.
        assert!(trim_of(&nested(6), 44_100).is_some());
        assert_eq!(trim_of(&nested(7), 44_100), None);
        assert_eq!(trim_of(&nested(20), 44_100), None);
    }

    /// Bir Layer III Info çerçevesi ve ardından aynı türden ikinci çerçevenin başlığı. `side`: yan bilginin son
    /// baytı (0 değilse symphonia etiketi tanımaz); `count`: Xing'in çerçeve sayısı; LAME uzantısının kodlayıcı adı
    /// `encoder`, gecikme/dolgu alanı `start`/`end` (12'şer bit).
    #[allow(
        clippy::too_many_arguments,
        reason = "deneme yardımcısı: tek çağrı yerinde okunur"
    )]
    fn tag_frame(
        header: [u8; 4],
        side: u8,
        count: u32,
        flags: u32,
        encoder: &[u8; 4],
        start: u32,
        end: u32,
    ) -> Vec<u8> {
        let parsed = mpeg_layer3_header(&header).unwrap();
        let side_len = match (parsed.version == 3, parsed.mono) {
            (true, true) => 17,
            (true, false) => 32,
            (false, true) => 9,
            (false, false) => 17,
        };
        let mut frame = header.to_vec();
        if parsed.has_crc {
            frame.extend_from_slice(&[0xC1, 0xC2]);
        }
        frame.resize(4 + side_len, 0);
        frame[4 + side_len - 1] = side;
        frame.extend_from_slice(b"Info");
        frame.extend_from_slice(&flags.to_be_bytes());
        for (bit, n) in [(1, 4), (2, 4), (4, 100), (8, 4)] {
            if flags & bit != 0 {
                if bit == 1 {
                    frame.extend_from_slice(&count.to_be_bytes());
                } else {
                    frame.extend(std::iter::repeat_n(0x11, n));
                }
            }
        }
        frame.extend_from_slice(encoder);
        frame.extend_from_slice(b"3.100");
        frame.extend_from_slice(&[0; 12]);
        let value = (start << 12) | end;
        frame.extend_from_slice(&value.to_be_bytes()[1..]);
        // CRC'si bilerek yanlış: bu yol yalnızca symphonia'nın atladığı etiketleri okur.
        frame.extend_from_slice(&[0xAB; 12]);
        frame.resize(parsed.frame_len, 0);
        frame.extend_from_slice(&header);
        frame
    }

    /// MPEG-1 44,1 kHz Info çerçevesi (yan bilgi sıfır, 21 çerçeve: 24 192 örnek).
    fn info_frame(
        kbps_index: u8,
        mono: bool,
        flags: u32,
        encoder: &[u8; 4],
        start: u32,
        end: u32,
    ) -> Vec<u8> {
        let header = [0xFF, 0xFB, kbps_index << 4, if mono { 0xC0 } else { 0x00 }];
        tag_frame(header, 0, 21, flags, encoder, start, end)
    }

    /// (gecikme, dolgu)
    fn lame_delay_padding(head: &[u8]) -> Option<(u64, u64)> {
        info_trim(head).map(|t| (t.delay, t.padding))
    }

    const ALL: u32 = 0xF;

    #[test]
    fn lame_etiketinden_gecikme_ve_dolgu_ffmpeg_gibi_okunur() {
        // FFmpeg: başlangıç = 576 + 529; son = toplam − 1 566 + 529 (symphonia'nın biriminde dolgu 1 037).
        let head = info_frame(9, true, ALL, b"LAME", 576, 1566);
        assert_eq!(lame_delay_padding(&head), Some((1_105, 1_037)));
        // Stereo (yan bilgi 32 bayt) ve FFmpeg'in kodlayıcı adları.
        for encoder in [b"LAME", b"Lavf", b"Lavc"] {
            let head = info_frame(9, false, ALL, encoder, 576, 1566);
            assert_eq!(lame_delay_padding(&head), Some((1_105, 1_037)));
        }
    }

    #[test]
    fn lame_uc_degerleri() {
        // Gecikme 0: yalnızca çözücünün 529 örneği. Dolgu 529'dan küçükse sondan bir şey atılmaz.
        assert_eq!(
            lame_delay_padding(&info_frame(9, true, ALL, b"LAME", 0, 100)),
            Some((529, 0))
        );
        // En büyük alanlar (12 bit).
        assert_eq!(
            lame_delay_padding(&info_frame(9, true, ALL, b"LAME", 4095, 4095)),
            Some((4_624, 3_566))
        );
    }

    #[test]
    fn xing_alanlari_eksikse_uzanti_dogru_yerden_okunur() {
        // Yalnızca çerçeve sayısı (içindekiler tablosu yok): uzantı 100 bayt önde başlar.
        let head = info_frame(9, true, 0x1, b"LAME", 576, 1566);
        assert_eq!(lame_delay_padding(&head), Some((1_105, 1_037)));
        let head = info_frame(9, true, 0x0, b"LAME", 10, 600);
        assert_eq!(lame_delay_padding(&head), Some((539, 71)));
    }

    #[test]
    fn lame_olmayan_ya_da_sigmayan_etiket_okunmaz() {
        // Başka kodlayıcının uzantısı (FFmpeg de kullanmaz).
        assert_eq!(
            lame_delay_padding(&info_frame(9, true, ALL, b"GOGO", 576, 1566)),
            None
        );
        // 32 kb/sn'lik çerçeve (104 bayt) uzantıyı taşıyamaz: çerçevenin dışı okunmaz.
        assert_eq!(
            lame_delay_padding(&info_frame(1, true, ALL, b"LAME", 576, 1566)),
            None
        );
        // Etiketsiz ilk çerçeve.
        let mut plain = info_frame(9, true, ALL, b"LAME", 576, 1566);
        plain[21..25].copy_from_slice(b"Abcd");
        assert_eq!(lame_delay_padding(&plain), None);
        // Boş, kısa ya da MPEG olmayan baş.
        assert_eq!(lame_delay_padding(&[]), None);
        assert_eq!(lame_delay_padding(&[0xFF, 0xFB]), None);
        assert_eq!(lame_delay_padding(b"RIFF....WAVEfmt "), None);
    }

    #[test]
    fn ilk_cerceveden_once_cop_atlanir_benzemeyen_sahte_baslik_atlanir() {
        // Çöp + sahte başlık (ardından benzer başlık gelmiyor) + gerçek Info çerçevesi.
        let mut head = vec![0x00, 0x12, 0xFF, 0xFB, 0x90, 0xC0, 0x55, 0x66];
        head.extend(std::iter::repeat_n(0x00, 500));
        head.extend(info_frame(9, true, ALL, b"LAME", 576, 1566));
        assert_eq!(lame_delay_padding(&head), Some((1_105, 1_037)));
    }

    #[test]
    fn id3v2_atlanip_dosyadan_okunur_ve_uzunluk_toplamdan_dusulur() {
        let path = crate::audio::test_util::temp_path("lame.mp3");
        let mono = [0xFF, 0xFB, 0x90, 0xC0];
        let write = |frame: Vec<u8>| {
            // İki ID3v2 etiketi (biri altbilgili) ve ardından Info çerçevesi.
            let mut data = b"ID3\x04\x00\x00\x00\x00\x01\x00".to_vec();
            data.extend(std::iter::repeat_n(0, 128));
            data.extend_from_slice(b"ID3\x04\x00\x10\x00\x00\x00\x05");
            data.extend_from_slice(&[0; 5]);
            data.extend_from_slice(b"3DI\x04\x00\x10\x00\x00\x00\x05");
            data.extend(frame);
            std::fs::write(&path, &data).unwrap();
            data
        };
        write(tag_frame(mono, 0, 21, ALL, b"LAME", 576, 1566));
        // 21 × 1 152 − 1 105 − 1 037 = 22 050 (FFmpeg'in sayısı).
        let trim = |delay, frames| Some(Trim { delay, frames });
        assert_eq!(mp3_lame_trim(&path), trim(1_105, Some(22_050)));
        // Çerçeve sayısı yoksa sona kadar çalınır (FFmpeg de sondaki dolguyu bilemez).
        write(tag_frame(mono, 0, 21, ALL & !1, b"LAME", 576, 1566));
        assert_eq!(mp3_lame_trim(&path), trim(1_105, None));
        // Gecikme + dolgu (2 142) dosyadan uzun (birkaç çerçevelik dosya): symphonia gibi 0, taşma yok.
        write(tag_frame(mono, 0, 1, ALL, b"LAME", 576, 1566));
        assert_eq!(mp3_lame_trim(&path), trim(1_105, Some(0)));
        write(tag_frame(mono, 0, 2, ALL, b"LAME", 576, 1566));
        assert_eq!(mp3_lame_trim(&path), trim(1_105, Some(162)));
        // "syncsafe" olmayan boyut: dosya okunmaz.
        let mut data = write(tag_frame(mono, 0, 21, ALL, b"LAME", 576, 1566));
        data[6] = 0x80;
        std::fs::write(&path, &data).unwrap();
        assert_eq!(mp3_lame_trim(&path), None);
        assert_eq!(mp3_lame_trim(&path.with_extension("yok")), None);
    }

    #[test]
    fn yan_bilgisi_bos_olmayan_etiket_cercevesi_ses_sayildigi_icin_bir_cerceve_daha_atilir() {
        // symphonia bu çerçeveyi ses paketi diye çözer (zamanlar onu sayar); FFmpeg atar.
        let mono = [0xFF, 0xFB, 0x90, 0xC0];
        let head = tag_frame(mono, 0x01, 21, ALL, b"LAME", 576, 1566);
        let trim = info_trim(&head).unwrap();
        assert_eq!((trim.delay, trim.padding), (1_152 + 1_105, 1_037));
        assert_eq!(trim.total, Some(22 * 1_152));
        // LAME uzantısı olmasa da etiket çerçevesi atılır; dolgu bilinmez (FFmpeg de sona kadar çalar).
        let trim = info_trim(&tag_frame(mono, 0x01, 21, ALL, b"GOGO", 576, 1566)).unwrap();
        assert_eq!((trim.delay, trim.padding, trim.lame), (1_152, 0, false));
        // Yan bilgi sıfır, LAME yok: symphonia FFmpeg'le zaten aynı.
        assert_eq!(
            info_trim(&tag_frame(mono, 0, 21, ALL, b"GOGO", 576, 1566)),
            None
        );
        // MPEG-2 (22,05 kHz, çerçevede 576 örnek, yan bilgi 9 bayt).
        let mpeg2 = [0xFF, 0xF3, 0x80, 0xC0];
        let trim = info_trim(&tag_frame(mpeg2, 0x01, 10, ALL, b"LAME", 576, 1566)).unwrap();
        assert_eq!((trim.delay, trim.total), (576 + 1_105, Some(11 * 576)));
        let trim = info_trim(&tag_frame(mpeg2, 0, 10, ALL, b"LAME", 576, 1566)).unwrap();
        assert_eq!((trim.delay, trim.total), (1_105, Some(10 * 576)));
        // Korumalı başlık (CRC baytları yan bilgi sayılmaz; symphonia gibi).
        let crc = [0xFF, 0xFA, 0x90, 0xC0];
        let trim = info_trim(&tag_frame(crc, 0, 21, ALL, b"LAME", 576, 1566)).unwrap();
        assert_eq!(trim.delay, 1_105);
    }

    #[test]
    fn mpeg_basligi_cerceve_uzunlugu() {
        // MPEG-1 128 kb/sn 44,1 kHz: 144 × 128 000 / 44 100 = 417 (+1 dolgu biti).
        assert_eq!(
            mpeg_layer3_header(&[0xFF, 0xFB, 0x90, 0xC0])
                .unwrap()
                .frame_len,
            417
        );
        assert_eq!(
            mpeg_layer3_header(&[0xFF, 0xFB, 0x92, 0xC0])
                .unwrap()
                .frame_len,
            418
        );
        // MPEG-2 64 kb/sn 22,05 kHz: 72 × 64 000 / 22 050 = 208.
        let mpeg2 = mpeg_layer3_header(&[0xFF, 0xF3, 0x80, 0x00]).unwrap();
        assert_eq!(
            (mpeg2.version, mpeg2.sample_rate, mpeg2.frame_len),
            (2, 22_050, 208)
        );
        // Layer II, ayrılmış sürüm, geçersiz hız ve bit hızı reddedilir.
        for bad in [
            [0xFF, 0xFD, 0x90, 0],
            [0xFF, 0xEB, 0x90, 0],
            [0xFF, 0xFB, 0x9C, 0],
            [0xFF, 0xFB, 0xF0, 0],
            [0xFF, 0xFB, 0x00, 0],
        ] {
            assert_eq!(mpeg_layer3_header(&bad), None, "{bad:x?}");
        }
    }
}
