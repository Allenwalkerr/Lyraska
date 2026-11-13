//! Ses dosyası çözme (symphonia).
//!
//! Desteklenen biçimler: MP3, FLAC, WAV, AIFF, OGG Vorbis, AAC ve ALAC (M4A/MP4), CAF, MKV/WebM.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Serialize;
use symphonia::core::audio::Channels;
use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_ALAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS,
};
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::well_known::METADATA_ID_ID3V1;
use symphonia::core::meta::{MetadataOptions, StandardTag, StandardVisualKey, Visual};
use symphonia::core::units::{Time, TimeBase};

use super::gapless::{self, Trim};
use super::matroska;
use super::tag_meta::{clean_genres, parse_year, plausible_year};
use super::{AudioError, Sample};

/// Matroska tabanlı uzantılar (WebM dahil). Symphonia'nın Matroska okuyucusu paket süresini bilmediği
/// için sarmada hedeften sonraki ilk pakete gidiyor (Cues'lu dosyada saniyelerce ileri): bu dosyalarda
/// sarma, dosyayı baştan okuyup hedefin biraz öncesinden çözmeye başlayarak yapılır.
const MATROSKA_EXTENSIONS: &[&str] = &["mka", "mkv", "webm"];

/// Sarmada hedeften bu kadar önce başlayan paketler de çözülür. Opus'ta çözücü durumunun oturması
/// için 80 ms ön yuvarlama (RFC 7845 §4.6) + en uzun Opus paketi (120 ms); öteki kodeklerde paket
/// süresi bilinmediği için bir saniye (FLAC'ın en uzun bloğu ~0,37 sn).
const OPUS_SEEK_MARGIN_SECS: f64 = 0.2;
const SEEK_MARGIN_SECS: f64 = 1.0;

/// Kodlayıcı dolgusu çözücü tarafından atılmayan, MP4 tabanlı uzantılar.
const MP4_EXTENSIONS: &[&str] = &["m4a", "m4b", "mp4"];

/// "Dosya aç" penceresinde gösterilen uzantılar.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "wave", "aif", "aiff", "aifc", "ogg", "oga", "m4a", "m4b", "mp4", "aac",
    "caf", "mka", "webm", "opus",
];

/// Programın çözebildiği kodekler: Symphonia'nın hepsi ve Opus (libopus; `.opus` ve çoğu `.webm`).
static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut registry = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();
    registry
});

/// Kabul edilen örnekleme hızları: telefon kaydından DXD'ye (768 kHz) kadar.
const MIN_SAMPLE_RATE: u32 = 1_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
/// Kabul edilen en çok kanal (çok kanallı kayıtlar 7.1.4 vb.; üstü bozuk başlık sayılır).
const MAX_CHANNELS: usize = 32;

/// Açılan şarkının bilgileri.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TrackInfo {
    pub path: PathBuf,
    /// Dosya adı (uzantısız); etiket yoksa başlık olarak kullanılır.
    pub file_name: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    /// Tür(ler), temizlenmiş: "Pop; Rock" ([`super::tag_meta::clean_genres`]). Etiket yoksa `None`
    /// (arayüze gönderilmez).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub genre: Option<String>,
    /// Yıl (etiketteki tarihten; [`super::tag_meta::parse_year`]). Etiket yoksa `None` (gönderilmez).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub year: Option<u16>,
    /// Kodek adı (ör. "flac", "mp3").
    pub codec: String,
    pub sample_rate: u32,
    pub channels: usize,
    /// Kanalların yeri: symphonia'nın `Position` bitleri (ilk 18'i Microsoft'un WAV kanal
    /// maskesiyle aynı); çözülen kanallar bit sırasıyladır. Dosya bildirmiyorsa `None`. Yalnızca
    /// çekirdekte kullanılır (ses yüksekliğinin kanal ağırlıkları), arayüze gitmez.
    #[serde(skip)]
    pub channel_layout: Option<u64>,
    /// MP3'te symphonia'nın atladığı (CRC'si tutmayan) LAME etiketinin gecikmesi ve dolgusu çözücüde
    /// uygulanıyor ([`gapless::mp3_lame_trim`]). Önceki sürümler bu dosyanın sesini baştan ~25 ms geç,
    /// sondaki dolguyla çözüyordu: kütüphane taraması bu dosyanın eski analizini eskitir
    /// (`library::db::Library::apply_changes`). Yalnızca çekirdekte, arayüze gitmez.
    #[serde(skip)]
    pub own_mp3_trim: bool,
    /// Süre (saniye); dosya bildirmiyorsa `None`.
    pub duration_secs: Option<f64>,
}

/// Dosyanın bildirdiği kanal düzeni (symphonia `Position` bitleri); bildirmiyorsa `None`.
///
/// symphonia düzeni bildirmeyen dosyada düzeni kanal sayısından uydurur (`Position::from_count`, ilk
/// n konum; 4 kanal L R C LFE, 5 kanal L R C LFE arka sol): kanal maskesi olmayan ya da maskesi 0
/// olan WAV'da (düz PCM, kayan nokta), `chan` öbeği olmayan CAF'ta ve MP4'teki PCM'de. Uydurma
/// düzen gerçek sayılsaydı LFE sanılan kanal ses yüksekliğinden düşerdi. Biti bite aynı düzen
/// gerçekten de yazılabildiği için (CAF'ta 3.1 `DVD_10` = 0x0F, 7.1 `MPEG_7_1_A` = 0xFF; WAV'da 0x0F
/// maskesi) karar bitlere değil kaba bakılarak verilir: WAV'da maske, CAF'ta `chan` öbeğinin
/// symphonia'nın tanıdığı bir düzeni aranır ([`header_declares_layout`]). Kodeğin kendi düzeni (FLAC, Vorbis, ALAC) bildirilmiş sayılır.
fn file_channel_layout(bits: u64, declared: impl FnOnce() -> bool) -> Option<u64> {
    // Tek ve iki kanalda ağırlıklar düzenden bağımsızdır; dosyaya ayrıca bakılmaz.
    (bits.count_ones() <= 2 || declared()).then_some(bits)
}

/// Kabın kanal düzenini dosyada bildirip bildirmediği (bkz. [`file_channel_layout`]). `format` ve
/// `codec` symphonia'nın kısa adlarıdır ("wave", "caf", "isomp4"; "pcm_s16le" …).
fn header_declares_layout(path: &Path, format: &str, codec: &str, channels: usize) -> bool {
    match format {
        "wave" => wave_channel_mask(path)
            .is_some_and(|mask| mask != 0 && mask.count_ones() as usize == channels),
        "caf" => caf_declares_layout(path).unwrap_or(false),
        "isomp4" => !codec.starts_with("pcm_"),
        _ => true,
    }
}

/// Başlıkta en çok bu kadar öbeğe bakılır (bozuk dosyada sınırsız döngü olmasın).
const MAX_HEADER_CHUNKS: usize = 256;

/// WAV'ın kanal maskesi: `data`'dan önceki son `fmt ` öbeğinin (symphonia da öyle okur)
/// WAVE_FORMAT_EXTENSIBLE maskesi; uzantılı değilse 0. Okunamazsa `None`.
fn wave_channel_mask(path: &Path) -> Option<u32> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let mut mask = None;
    for _ in 0..MAX_HEADER_CHUNKS {
        let mut chunk = [0u8; 8];
        if file.read_exact(&mut chunk).is_err() {
            break;
        }
        if &chunk[0..4] == b"data" {
            break;
        }
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        // Öbekler çift uzunluğa doldurulur.
        let mut skip = i64::from(size) + i64::from(size & 1);
        if &chunk[0..4] == b"fmt " {
            // WAVE_FORMAT_EXTENSIBLE: biçim etiketi 0xFFFE, maske 20. baytta (fmt 40 bayt).
            mask = Some(0);
            if size >= 24 {
                let mut fmt = [0u8; 24];
                file.read_exact(&mut fmt).ok()?;
                skip -= 24;
                if u16::from_le_bytes([fmt[0], fmt[1]]) == 0xFFFE {
                    mask = Some(u32::from_le_bytes([fmt[20], fmt[21], fmt[22], fmt[23]]));
                }
            }
        }
        file.seek(SeekFrom::Current(skip)).ok()?;
    }
    mask
}

/// CAF'ın `chan` öbeği symphonia'nın düzene çevirebildiği bir düzen bildiriyor mu? symphonia
/// (0.6) yalnızca kanal haritasını (WAV maskesiyle aynı, ilk 18 konum) ve şu etiketleri çevirir:
/// tek kanal, stereo, kulaklık stereo, MPEG 3.0 A, 5.1 A, 7.1 A, DVD 10. Başka bir etiket (ör.
/// dörtlü, MPEG 5.0 A) ya da kanal tanımları (`Positioned` olmaz) çevrilmez: düzen kanal
/// sayısından uydurulmuş kalır. Birden çok öbek varsa çevrilebilen biri yeter (symphonia sırayla
/// uygular, çevrilemeyeni atlar). Okunamazsa `None`.
fn caf_declares_layout(path: &Path) -> Option<bool> {
    use std::io::{Read, Seek, SeekFrom};
    const USE_CHANNEL_BITMAP: u32 = 1 << 16;
    const KNOWN_TAGS: [u32; 7] = [
        (100 << 16) | 1, // tek kanal
        (101 << 16) | 2, // stereo
        (102 << 16) | 2, // kulaklık stereo
        (113 << 16) | 3, // MPEG 3.0 A: L R C
        (121 << 16) | 6, // MPEG 5.1 A: L R C LFE Ls Rs
        (126 << 16) | 8, // MPEG 7.1 A: L R C LFE Ls Rs Lc Rc
        (136 << 16) | 4, // DVD 10: L R C LFE
    ];
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 8];
    file.read_exact(&mut head).ok()?;
    if &head[0..4] != b"caff" {
        return None;
    }
    let mut declared = false;
    for _ in 0..MAX_HEADER_CHUNKS {
        let mut chunk = [0u8; 12];
        if file.read_exact(&mut chunk).is_err() {
            // Dosyanın sonu.
            break;
        }
        let size = i64::from_be_bytes([
            chunk[4], chunk[5], chunk[6], chunk[7], chunk[8], chunk[9], chunk[10], chunk[11],
        ]);
        // −1: ses verisi dosyanın sonuna kadar sürer (son öbek).
        if size < 0 {
            break;
        }
        let mut skip = size;
        if &chunk[0..4] == b"chan" && size >= 8 {
            let mut layout = [0u8; 8];
            file.read_exact(&mut layout).ok()?;
            skip -= 8;
            let tag = u32::from_be_bytes([layout[0], layout[1], layout[2], layout[3]]);
            let bitmap = u32::from_be_bytes([layout[4], layout[5], layout[6], layout[7]]);
            declared |=
                KNOWN_TAGS.contains(&tag) || (tag == USE_CHANNEL_BITMAP && bitmap >> 18 == 0);
        }
        file.seek(SeekFrom::Current(skip)).ok()?;
    }
    Some(declared)
}

/// Bir ses dosyasını parça parça 64-bit örneklere çözer.
pub struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    info: TrackInfo,
    /// Son çözülen paketin örnekleri (kanallar iç içe: L, R, L, R...).
    buffer: Vec<Sample>,
    /// Sarmadan sonra bu saniyeden önceki örnekler atılır (örnek hassasiyetinde sarma).
    /// Çözülen akışın zamanıdır (kodlayıcı dolgusu dahil).
    skip_until: Option<f64>,
    /// Boşluksuz çalma: baştaki ve sondaki kodlayıcı dolgusu (MP4/AAC).
    trim: Option<Trim>,
    /// Kaynağın örnek çözünürlüğü (bit): bit-perfect modda aygıt biçimi bundan dar olamaz.
    /// Kayan noktalı kaynak 32 sayılır; kodek bildirmiyorsa (MP3, Vorbis, AAC) `None`.
    source_bits: Option<u32>,
    /// Sarmanın yedek yolu için: dosya baştan açılır, hedefe kadar paketler çözülmeden geçilir.
    path: PathBuf,
    /// Çözücünün parametreleri (yedek yolda çözücü yeniden kurulur).
    params: AudioCodecParameters,
    /// Bu saniyeden önce başlayan paketler çözülmeden atlanır (yedek yolla sarmada).
    demux_until: Option<f64>,
    is_matroska: bool,
    /// Opus'ta sarma payı daha kısa; Matroska'da baştaki ön boşluğu çözücü atar (aşağıya bkz.).
    opus: bool,
    /// Matroska Opus: sıradaki paketin akıştaki yeri (48 kHz örnek). Matroska'daki paket zamanları
    /// milisaniyeye yuvarlanmış ve okuyucunun verdiği değer gerçeğinden 1,5 ms'ye kadar sapıyor;
    /// Opus paketinin süresi ise ilk baytından kesin bilinir. Dosyanın başından sayılır
    /// (ilk paket ön boşluk kadar eksiden başlar).
    opus_clock: Option<i64>,
    /// Çözülen kanalların yeniden sıralanması: her çıkış kanalı için tampondaki kaynak kanal. ALAC 6.1/7.1
    /// hatasının düzeltmesi ([`alac_channel_fix`]) ya da CAF kanal tanımları ([`positioned_order`]).
    channel_fix: Option<Box<[usize]>>,
    /// Opus'ta OpusHead'deki çıkış kazancının doğrusal çarpanı (RFC 7845 §5.1). symphonia'nın
    /// libopus bağdaştırıcısı kazancı hiç uygulamaz; `1.0` = kazanç yok (örneklere dokunulmaz).
    output_gain: f64,
}

/// symphonia 0.6.1, ALAC'ın 6.1 ve 7.1 düzeninde bazı kanalları yanlış düzleme yazar (ALAC'ın
/// kanal sırası C L R Ls Rs Cs LFE ve C Lc Rc L R Ls Rs LFE; symphonia'nın düzlem sırası konum
/// bitlerinin sırası). Öbür düzenler doğru. Dönen dizi her çıkış kanalı için symphonia'nın
/// tamponundaki kaynak kanalı verir: 6.1'de arka sol/sağ/orta, 7.1'de arka çift ve öndeki iç çift
/// yer değiştirir. Eşleme ffmpeg'in `alac_data.c`'siyle aynı. Kabın değil çözücünün parametrelerine
/// bakılır: düzlemler ALAC'ın kendi düzenini izler, CAF'ın düzeni ise ondan ayrı olabilir (Apple'ın
/// `AAC_6_1` etiketini symphonia çevirmez, düzeni kanal sayısından uydurur). symphonia bunu düzeltirse
/// `alac_6_1_ve_7_1_kanallari_yerinde_cozulur` testi düşer, düzeltme kaldırılır.
fn alac_channel_fix(params: &AudioCodecParameters) -> Option<&'static [usize]> {
    use symphonia::core::audio::layouts::{CHANNEL_LAYOUT_AAC_6P1, CHANNEL_LAYOUT_MPEG_7P1_B};
    const FIX_6P1: [usize; 7] = [0, 1, 2, 3, 5, 6, 4];
    const FIX_7P1: [usize; 8] = [0, 1, 2, 3, 6, 7, 4, 5];
    if params.codec != CODEC_ID_ALAC {
        return None;
    }
    match params.channels.as_ref()? {
        c if *c == CHANNEL_LAYOUT_AAC_6P1 => Some(&FIX_6P1),
        c if *c == CHANNEL_LAYOUT_MPEG_7P1_B => Some(&FIX_7P1),
        _ => None,
    }
}

/// İç içe örneklerde kanalları `fix`'e göre yeniden sıralar (bkz. [`alac_channel_fix`]).
fn reorder_channels(samples: &mut [Sample], fix: &[usize]) {
    let mut frame = [0.0; MAX_CHANNELS];
    if fix.is_empty() || fix.len() > MAX_CHANNELS {
        return;
    }
    for chunk in samples.chunks_exact_mut(fix.len()) {
        frame[..fix.len()].copy_from_slice(chunk);
        for (out, &src) in chunk.iter_mut().zip(fix) {
            *out = frame[src];
        }
    }
}

/// FLAC'ın Vorbis comment bloğunda kanal maskesini taşıyan etiket (libFLAC, ffmpeg, sox yazar).
const FLAC_MASK_TAG: &str = "WAVEFORMATEXTENSIBLE_CHANNEL_MASK";

/// Bir Vorbis comment bloğunun gövdesinden kanal maskesi etiketi. Değer "0x3f" ya da ondalık; geçersiz,
/// taşan ya da yalan söyleyen uzunlukta `None` (hiçbir zaman panik yok).
fn flac_mask_from_comment(body: &[u8]) -> Option<u32> {
    fn take<'a>(body: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = body.split_at_checked(n)?;
        *body = tail;
        Some(head)
    }
    fn read_u32(body: &mut &[u8]) -> Option<usize> {
        let bytes = take(body, 4)?;
        usize::try_from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
    }
    let mut body = body;
    let vendor = read_u32(&mut body)?;
    take(&mut body, vendor)?;
    let count = read_u32(&mut body)?;
    for _ in 0..count {
        let len = read_u32(&mut body)?;
        // UTF-8 olmayan ya da "=" içermeyen giriş aramayı bırakmaz; atlanır.
        let Ok(entry) = std::str::from_utf8(take(&mut body, len)?) else {
            continue;
        };
        let Some((key, value)) = entry.split_once('=') else {
            continue;
        };
        if key.eq_ignore_ascii_case(FLAC_MASK_TAG) {
            let value = value.trim();
            let parsed = match value
                .strip_prefix("0x")
                .or_else(|| value.strip_prefix("0X"))
            {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => value.parse(),
            };
            return parsed.ok();
        }
    }
    None
}

/// FLAC dosyasının kanal maskesi etiketi (`WAVEFORMATEXTENSIBLE_CHANNEL_MASK`); yoksa ya da okunamazsa
/// `None`. symphonia FLAC'ta düzeni kanal sayısından uydurur ve bu etiketi okumaz. FLAC belirtimine göre
/// maske varsa kanallar maskenin artan bit sırasıyla dizilir; çözülen sıra zaten budur, değişen yalnızca
/// konumların bilinmesidir. Başa eklenmiş ID3v2 atlanır; bloklar tek tek atlanır (kapak resmi okunmaz).
fn flac_channel_mask(path: &Path) -> Option<u32> {
    flac_mask_from_reader(File::open(path).ok()?)
}

/// [`flac_channel_mask`]'ın okuyucu üzerinden çalışan gövdesi (bellekteki baytlarla sınanır).
fn flac_mask_from_reader<R: std::io::Read + std::io::Seek>(mut file: R) -> Option<u32> {
    use std::io::SeekFrom;
    /// Etiket bloğu için makul üst sınır; fazlası gerçek bir etiket bloğu sayılmaz.
    const MAX_COMMENT_BLOCK: usize = 1 << 20;
    let mut head = [0u8; 10];
    file.read_exact(&mut head).ok()?;
    let start = if &head[0..3] == b"ID3" {
        // ID3v2 başlığı: 10 bayt + eşzamanlı güvenli boyut (altbilgi bayrağı varsa +10).
        let size = head[6..10]
            .iter()
            .fold(0u64, |acc, b| (acc << 7) | u64::from(b & 0x7F));
        10 + size + if head[5] & 0x10 != 0 { 10 } else { 0 }
    } else {
        0
    };
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut marker = [0u8; 4];
    file.read_exact(&mut marker).ok()?;
    if &marker != b"fLaC" {
        return None;
    }
    for _ in 0..MAX_HEADER_CHUNKS {
        let mut block = [0u8; 4];
        file.read_exact(&mut block).ok()?;
        let last = block[0] & 0x80 != 0;
        let kind = block[0] & 0x7F;
        let size = usize::try_from(u32::from_be_bytes([0, block[1], block[2], block[3]])).ok()?;
        if kind == 4 {
            if size > MAX_COMMENT_BLOCK {
                return None;
            }
            let mut body = vec![0u8; size];
            file.read_exact(&mut body).ok()?;
            return flac_mask_from_comment(&body);
        }
        if last {
            return None;
        }
        file.seek(SeekFrom::Current(i64::try_from(size).ok()?))
            .ok()?;
    }
    None
}

/// CAF'ın kanal tanımlarından (`UseChannelDescriptions`, symphonia'da `Channels::Custom`) düzen: her
/// kanal tek ve ayrı bir konumsa (konum bitleri, çıkış sırası). Dönen sıra her çıkış kanalı için
/// dosyadaki kaynak kanalı verir; çıkış, aygıtın beklediği artan konum sırasıdır (WAV maskesi gibi). Ayrık,
/// ambisonik, tekrarlı ya da birleşik konumda `None`: sıra dosyadaki gibi kalır, düzen bilinmiyor sayılır.
fn positioned_order(labels: &[symphonia::core::audio::ChannelLabel]) -> Option<(u64, Vec<usize>)> {
    use symphonia::core::audio::ChannelLabel;
    if labels.is_empty() || labels.len() > MAX_CHANNELS {
        return None;
    }
    let mut bits = 0u64;
    let mut keyed = Vec::with_capacity(labels.len());
    for (index, label) in labels.iter().enumerate() {
        let ChannelLabel::Positioned(position) = label else {
            return None;
        };
        let bit = position.bits();
        if bit.count_ones() != 1 || bits & bit != 0 {
            return None;
        }
        bits |= bit;
        keyed.push((bit, index));
    }
    keyed.sort_unstable();
    Some((bits, keyed.into_iter().map(|(_, index)| index).collect()))
}

/// Kullanıcının kaydettiği zamanların (işaretler, içe aktarılmış haritalar) hangi çözülen sese göre olduğu.
/// Dosyada `timeline` alanı olarak durur; alanı olmayan eski dosya 0'dır.
///
/// - 0: MP3'te symphonia'nın CRC'si tutmayan LAME etiketini atladığı sürümler: o dosyaların sesi baştan
///   ~25 ms geç başlıyordu ([`gapless::mp3_lame_trim`]).
/// - 1: gecikme etiketten alınıyor. Eski kayıt ilk okunuşta bir kez [`legacy_timeline_shift`] kadar kaydırılır.
pub const TIMELINE: u32 = 1;

/// Eski zaman çizgisinden bugünküne geçiş: zamanlara eklenecek kayma (saniye, eksi) ve şarkının bugünkü süresi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineShift {
    pub secs: f64,
    pub duration_secs: Option<f64>,
}

/// Zaman çizgisi 0'daki bir kaydın bu dosyada kaydırılması gerekiyor mu? Gerekmiyorsa `Ok(None)`; dosya
/// açılamıyorsa (disk takılı değil, silinmiş) hata: karar verilemez, kayıt olduğu gibi kalmalı.
pub fn legacy_timeline_shift(path: &Path) -> Result<Option<TimelineShift>, AudioError> {
    let decoder = Decoder::open(path)?;
    Ok(decoder
        .legacy_timeline_delay_secs()
        .map(|delay| TimelineShift {
            secs: -delay,
            duration_secs: decoder.info().duration_secs,
        }))
}

impl Decoder {
    /// Dosyayı açar, biçimini tanır ve çözücüyü hazırlar.
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let mut format = probe(path)?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or(AudioError::NoAudioTrack)?;
        let track_id = track.id;
        let num_frames = track.num_frames;
        // MP3'te symphonia LAME etiketinin gecikmesini bulduysa onu kendisi uygular (bkz. `trim`).
        let delay_known = track.delay.is_some();
        let start_ts = track.start_ts.get().max(0) as u64;
        let time_base = track.time_base;
        let mut params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or(AudioError::NoAudioTrack)?
            .clone();

        let is_matroska = is_matroska_file(path);
        let opus = params.codec == CODEC_ID_OPUS;
        if opus {
            // Opus her zaman 48 kHz çözülür (ön boşluk, paket süreleri de 48 kHz'de). Matroska'da
            // kabın yazdığı hız kodlayıcının giriş hızı olabiliyor (ör. 44 100): libopus onu
            // kabul etmez, şarkı hiç açılmazdı.
            params.sample_rate = Some(48_000);
        }
        // Opus'un baştaki ön boşluğu (pre-skip): Ogg'da onu çözücü değil biz atarız (boşluksuz
        // çalma dolgusu gibi, aşağıda `trim`); çözücü yalnızca ilk çözdüğü pakette attığı için
        // sarmadan sonra hesap kayardı. Matroska'da paket zamanları zaten ön boşluk kadar geriden
        // başlar; orada baştan çözerken ön boşluğu çözücü atar, sarmada ön boşluksuz çözücü kurulur.
        let decoder = if opus && !is_matroska {
            make_decoder(&params, false)?
        } else {
            make_decoder(&params, true)?
        };

        let sample_rate = params
            .sample_rate
            .ok_or_else(|| AudioError::Unsupported("örnekleme hızı bilinmiyor".to_owned()))?;
        // Bozuk başlık (ör. WAV'da 0xFFFFFFFF Hz) sınırsız bellek ayırmaya ve programın kapanmasına
        // yol açardı; kütüphanede kalan böyle bir dosya her açılışta yeniden çökertirdi
        // (DENETIM-FAZ0 ISK-02). Gerçek kayıtlar bu aralıkta.
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(AudioError::Unsupported(format!(
                "örnekleme hızı geçersiz ({sample_rate} Hz)"
            )));
        }
        let mut channel_layout = match params.channels.as_ref() {
            Some(Channels::Positioned(positions)) => file_channel_layout(positions.bits(), || {
                header_declares_layout(
                    path,
                    format.format_info().short_name,
                    decoder.codec_info().short_name,
                    positions.bits().count_ones() as usize,
                )
            }),
            _ => None,
        };
        let mut channel_fix: Option<Box<[usize]>> =
            alac_channel_fix(decoder.codec_params()).map(Box::from);
        let channels = params
            .channels
            .as_ref()
            .map(|c| c.count())
            .filter(|&c| c > 0)
            .ok_or_else(|| AudioError::Unsupported("kanal sayısı bilinmiyor".to_owned()))?;
        if channels > MAX_CHANNELS {
            return Err(AudioError::Unsupported(format!(
                "kanal sayısı desteklenmiyor ({channels})"
            )));
        }
        if params.codec == CODEC_ID_FLAC {
            // symphonia FLAC'ın kanal maskesi etiketini okumaz; çok kanalda etiketteki düzen geçer.
            // Mono ve stereoda dosya ikinci kez açılmaz.
            let mask = if channels > 2 {
                flac_channel_mask(path).filter(|&mask| {
                    mask != 0 && mask >> 18 == 0 && mask.count_ones() as usize == channels
                })
            } else {
                None
            };
            if let Some(mask) = mask {
                channel_layout = Some(u64::from(mask));
            }
        } else if decoder.codec_info().short_name.starts_with("pcm_") {
            // CAF'ın kanal tanımları: kanallar etiketlerin sırasıyla, aygıt sırasına konur.
            if let Some(Channels::Custom(labels)) = params.channels.as_ref() {
                if let Some((bits, order)) = positioned_order(labels) {
                    channel_layout = Some(bits);
                    if order.iter().enumerate().any(|(out, &src)| out != src) {
                        channel_fix = Some(order.into_boxed_slice());
                    }
                }
            }
        }

        let source_bits = match params.sample_format {
            Some(symphonia::core::audio::sample::SampleFormat::F32)
            | Some(symphonia::core::audio::sample::SampleFormat::F64) => Some(32),
            _ => params.bits_per_sample,
        };

        // Vorbis'te dolguyu çözücü atar, MP3'te de LAME etiketi sağlamsa; MP4'te bilgiyi dosyadan biz
        // okuruz. MP3'te symphonia CRC'si tutmayan LAME etiketini bütünüyle yok sayar: gecikmeyi ve dolguyu
        // FFmpeg gibi etiketten biz alırız (`gapless::mp3_lame_trim`). Etiket atlandığında symphonia'nın
        // paket zamanları 0'dan başlar ve hiçbir şey kırpılmaz; `trim` Ogg Opus'taki gibi uygulanır.
        // Yalnızca MPEG ses kabında (MP4'ün ya da Matroska'nın içindeki MP3'te dosyanın başı MPEG değil).
        let mpeg_audio = format.format_info().short_name == "mp3";
        let own_mp3_trim = (mpeg_audio && params.codec == CODEC_ID_MP3 && !delay_known)
            .then(|| gapless::mp3_lame_trim(path))
            .flatten();
        let trim = if own_mp3_trim.is_some() {
            own_mp3_trim
        } else if has_extension(path, MP4_EXTENSIONS) {
            gapless::mp4_trim(path, sample_rate)
        } else if opus && is_matroska {
            matroska_opus_trim(path, track_id, &params)
        } else if opus && !is_matroska {
            // Ogg Opus: şarkı akışın `başlangıç + ön boşluk` örneğinde başlar (yt-dlp'nin
            // WebM'den kopyaladığı dosyalarda akış sıfırdan değil, ör. 360'tan başlar).
            let pre_skip = opus_pre_skip(&params);
            Some(Trim {
                delay: start_ts + pre_skip,
                frames: num_frames.map(|n| n.saturating_sub(pre_skip)),
            })
        } else {
            None
        };
        let playable_frames = trim
            .and_then(|t| t.frames)
            .or(num_frames)
            .or_else(|| media_duration(format.as_ref(), sample_rate))
            .or_else(|| {
                is_matroska
                    .then(|| matroska_duration(path, track_id))
                    .flatten()
                    .map(|secs| (secs * f64::from(sample_rate)).round() as u64)
            });

        let mut tags = read_tags(format.as_mut(), is_matroska);
        // Matroska'da şarkı adı etiketi yoksa Segment başlığı (symphonia vermez) şarkı adıdır;
        // gerçek etiketler önceliklidir.
        if is_matroska && tags.title.is_none() {
            tags.title = matroska::segment_title(path);
        }
        let file_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        let info = TrackInfo {
            path: path.to_path_buf(),
            file_name,
            title: tags.title,
            artist: tags.artist,
            album: tags.album,
            album_artist: tags.album_artist,
            track_number: tags.track_number,
            disc_number: tags.disc_number,
            genre: clean_genres(tags.genres.iter().map(String::as_str)),
            year: tags.year.map(|(_, year)| year),
            codec: decoder.codec_info().short_name.to_owned(),
            sample_rate,
            channels,
            channel_layout,
            own_mp3_trim: own_mp3_trim.is_some(),
            duration_secs: playable_frames.map(|n| n as f64 / f64::from(sample_rate)),
        };

        Ok(Self {
            format,
            decoder,
            track_id,
            time_base,
            info,
            buffer: Vec::new(),
            skip_until: None,
            trim,
            source_bits,
            path: path.to_path_buf(),
            opus_clock: (opus && is_matroska).then(|| -(opus_pre_skip(&params) as i64)),
            channel_fix,
            output_gain: if opus {
                opus_gain_factor(opus_output_gain_q8(
                    params.extra_data.as_deref().unwrap_or(&[]),
                ))
            } else {
                1.0
            },
            params,
            demux_until: None,
            is_matroska,
            opus,
        })
    }

    /// Şarkı bilgileri.
    pub fn info(&self) -> &TrackInfo {
        &self.info
    }

    /// Eski zaman çizgisinde ([`TIMELINE`] 0) bu dosyanın sesi bugünkünden kaç saniye geç başlıyordu: MP3'te
    /// symphonia'nın atladığı LAME gecikmesi (`trim.delay` / hız, tam değer). Dosya etkilenmiyorsa `None`.
    pub fn legacy_timeline_delay_secs(&self) -> Option<f64> {
        let trim = self.trim.filter(|_| self.info.own_mp3_trim)?;
        Some(trim.delay as f64 / f64::from(self.info.sample_rate))
    }

    /// Kaynağın örnek çözünürlüğü (bit); kodek bildirmiyorsa `None`.
    pub fn source_bits(&self) -> Option<u32> {
        self.source_bits
    }

    /// Şarkıda verilen saniyeye atlar ve gerçekten atlanan kareyi döndürür.
    ///
    /// Biçimler genellikle hedefin biraz öncesine atlayabilir; aradaki fazla
    /// örnekler sonraki [`Decoder::next_chunk`] çağrılarında atılır.
    pub fn seek(&mut self, seconds: f64) -> Result<u64, AudioError> {
        let rate = f64::from(self.info.sample_rate);
        let last = self
            .info
            .duration_secs
            .map_or(f64::MAX, |d| (d - 1.0 / rate).max(0.0));
        let target = if seconds.is_finite() {
            seconds.clamp(0.0, last)
        } else {
            0.0
        };
        // Akış zamanı = şarkı zamanı + baştaki kodlayıcı dolgusu.
        let stream_target = target + self.trim.map_or(0.0, |t| t.delay as f64 / rate);
        let margin = if self.opus {
            OPUS_SEEK_MARGIN_SECS
        } else {
            SEEK_MARGIN_SECS
        };
        // Opus'ta hedefin biraz öncesine gidilir: çözücü ön yuvarlamayla oturur.
        let seek_to = if self.opus {
            (stream_target - margin).max(0.0)
        } else {
            stream_target
        };
        let seeked = if self.is_matroska {
            None
        } else {
            let time = Time::try_from_secs_f64(seek_to)
                .ok_or_else(|| AudioError::Seek("geçersiz konum".to_owned()))?;
            self.format
                .seek(
                    SeekMode::Accurate,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
                .ok()
        };
        match seeked {
            Some(_) => self.decoder.reset(),
            // Matroska ya da okuyucunun beceremediği sarma (ör. akış sıfırdan başlamıyor):
            // dosya baştan açılır; hedeften paydan daha önce başlayan paketler çözülmeden geçilir.
            None => {
                self.format = probe(&self.path)?;
                let from_start = stream_target <= margin;
                // Matroska'da baştan çözerken ön boşluğu çözücü atar; ortadan başlarken atmamalı.
                let with_pre_skip = !self.opus || (self.is_matroska && from_start);
                self.decoder = make_decoder(&self.params, with_pre_skip)?;
                self.demux_until = (!from_start).then_some(stream_target - margin);
                if self.opus_clock.is_some() {
                    self.opus_clock = Some(-(opus_pre_skip(&self.params) as i64));
                }
            }
        }
        self.skip_until = self.time_base.map(|_| stream_target);
        Ok((target * rate).round() as u64)
    }

    /// Sonraki örnek dilimini döndürür; şarkı bittiyse `None`.
    ///
    /// Bozuk tek bir paket şarkıyı durdurmaz: atlanır ve sonrakine geçilir.
    pub fn next_chunk(&mut self) -> Result<Option<&[Sample]>, AudioError> {
        loop {
            let mut packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                // Bazı biçimlerde dosya sonu G/Ç hatası olarak bildirilir.
                Err(SymphoniaError::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e.into()),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            // MP3'te kırpmayı biz yapıyorsak (`gapless::mp3_lame_trim`) symphonia'nın sondan kırpması yok sayılır:
            // Info çerçevesini tanımadığında süreyi bit hızından tahmin edip son paketi o tahmine göre kesiyor.
            if self.info.own_mp3_trim {
                packet.trim_end = Default::default();
            }
            // Çözücünün verdiği tampon paketin `pts` anından değil, kodlayıcı gecikmesi
            // kırpıldıktan sonraki (`pts + trim_start`) andan başlar: symphonia MP3'te ilk
            // paketlere eksi pts verip gecikmeyi kendisi kırpar. `pts`'ten saymak o kırpmayı
            // bir kez daha yapıyor ve her MP3'ün ilk 47 örneğini atıyordu (#73).
            let clock = self.opus_clock.map(|at| {
                self.opus_clock = Some(at + opus_packet_frames(&packet.data));
                at as f64 / 48_000.0
            });
            let packet_start = clock
                .or_else(|| {
                    self.time_base
                        .and_then(|tb| tb.calc_time(packet.pts.checked_add(packet.trim_start)?))
                        .map(|t| t.as_secs_f64())
                })
                // Matroska Opus: ilk paket ön boşluk kadar eksi zamanda başlar ve ön boşluğu
                // çözücü atar; kalan ses sıfırdan başlar (ikinci kez kırpılmasın).
                .map(|t| {
                    if self.opus && self.is_matroska {
                        t.max(0.0)
                    } else {
                        t
                    }
                });
            if let (Some(until), Some(start)) = (self.demux_until, packet_start) {
                if start < until {
                    continue;
                }
                self.demux_until = None;
            }
            match self.decoder.decode(&packet) {
                Ok(audio) => {
                    let frames = audio.frames();
                    if frames == 0 {
                        continue;
                    }
                    self.buffer.resize(audio.samples_interleaved(), 0.0);
                    audio.copy_to_slice_interleaved(&mut self.buffer);
                    if let Some(fix) = self.channel_fix.as_deref() {
                        reorder_channels(&mut self.buffer, fix);
                    }
                    if self.output_gain != 1.0 {
                        for sample in &mut self.buffer {
                            *sample *= self.output_gain;
                        }
                    }
                    // Bozuk kayan noktalı kayıtlarda NaN ya da sonsuz değer olabilir:
                    // filtrelerin belleğine girerse şarkının geri kalanı bozulur. Sessizlik say.
                    for sample in &mut self.buffer {
                        if !sample.is_finite() {
                            *sample = 0.0;
                        }
                    }

                    // Paketin çalınacak kısmı [from, to): sarma hedefinden ve baştaki
                    // dolgudan önceki örnekler, sondaki dolgu da atılır.
                    let (mut from, mut to) = (0usize, frames);
                    if let Some(start) = packet_start {
                        let rate = f64::from(self.info.sample_rate);
                        let start = (start * rate).round() as i64;
                        let delay = self.trim.map_or(0, |t| t.delay as i64);
                        let skip_to = self
                            .skip_until
                            .map_or(0, |t| (t * rate).round() as i64)
                            .max(delay);
                        from = (skip_to - start).clamp(0, frames as i64) as usize;
                        if let Some(length) = self.trim.and_then(|t| t.frames) {
                            let end = delay + length as i64;
                            if start >= end {
                                return Ok(None);
                            }
                            to = (end - start).clamp(0, frames as i64) as usize;
                        }
                        if from >= to {
                            continue;
                        }
                        self.skip_until = None;
                    }
                    let channels = self.info.channels;
                    return Ok(Some(&self.buffer[from * channels..to * channels]));
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// Kütüphane ve ekran için okunan etiketler.
#[derive(Default)]
struct Tags {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    track_number: Option<u32>,
    disc_number: Option<u32>,
    /// Ham tür değerleri (her çerçeve ayrı); temizliği [`clean_genres`] yapar.
    genres: Vec<String>,
    /// Yıl ve nereden geldiği (küçük sıra daha güvenilir: özgün çıkış, kayıt, çıkış). Aynı sırada ilk
    /// bulunan (en yeni etiket) kalır.
    year: Option<(u8, u16)>,
}

/// Yılın kaynağı: özgün çıkış yılı (remaster'ın yeni tarihine üstündür), kayıt tarihi, çıkış tarihi.
const YEAR_ORIGINAL: u8 = 0;
const YEAR_RECORDING: u8 = 1;
const YEAR_RELEASE: u8 = 2;

impl Tags {
    fn offer_year(&mut self, rank: u8, year: Option<u16>) {
        if let Some(year) = year {
            if self.year.is_none_or(|(best, _)| rank < best) {
                self.year = Some((rank, year));
            }
        }
    }
}

/// Etiketleri okur (ID3, Vorbis yorumları, MP4 vb.). Aynı etiket birden çok
/// kez varsa ilki alınır.
///
/// Eski tip ID3v1 etiketi yalnızca yeni tip etiketlerde olmayan alanlar için kullanılır
/// (30 karakterle sınırlıdır, kod sayfası belirtmez). Metni Türkçe harflerle okunur:
/// bkz. [`id3v1_text`].
fn read_tags(format: &mut dyn FormatReader, matroska: bool) -> Tags {
    let mut tags = Tags::default();
    let mut metadata = format.metadata();
    // Bütün revizyonlar: dosyanın başındaki (ID3v2) ve sonundaki (ID3v1, APE) etiketler.
    let mut revisions = Vec::new();
    revisions.extend(metadata.current().cloned());
    while metadata.pop().is_some() {
        revisions.extend(metadata.current().cloned());
    }
    // En yeni revizyon önce (eskiden yalnızca o okunuyordu); ID3v1 en sonda.
    revisions.reverse();
    revisions.sort_by_key(|r| r.info.metadata == METADATA_ID_ID3V1);
    for revision in &revisions {
        let legacy = revision.info.metadata == METADATA_ID_ID3V1;
        let text = |value: &str| {
            if legacy {
                non_empty(&id3v1_text(value))
            } else {
                non_empty(value)
            }
        };
        if matroska {
            matroska_tags(&revision.media.tags, &mut tags);
        }
        let track_tags = revision
            .per_track
            .iter()
            .flat_map(|t| t.metadata.tags.iter());
        for tag in revision.media.tags.iter().chain(track_tags) {
            match &tag.std {
                Some(StandardTag::TrackTitle(v)) if tags.title.is_none() => {
                    tags.title = text(v);
                }
                Some(StandardTag::Artist(v)) if tags.artist.is_none() => {
                    tags.artist = text(v);
                }
                Some(StandardTag::Album(v)) if tags.album.is_none() => {
                    tags.album = text(v);
                }
                Some(StandardTag::AlbumArtist(v)) if tags.album_artist.is_none() => {
                    tags.album_artist = text(v);
                }
                Some(StandardTag::TrackNumber(n)) if tags.track_number.is_none() => {
                    tags.track_number = u32::try_from(*n).ok().filter(|&n| n > 0);
                }
                Some(StandardTag::DiscNumber(n)) if tags.disc_number.is_none() => {
                    tags.disc_number = u32::try_from(*n).ok().filter(|&n| n > 0);
                }
                // Tür: bütün çerçeveler toplanır; eski tip ID3v1 türü yalnızca başka tür yoksa.
                // symphonia ID3v2 türünü ayrıştırırken "(13)(17)"yi "(17)"ye indirir; ham değer varsa o
                // kullanılır (numaralar ve çok türlü değerler `tag_meta`da çözülür). MP4 `gnre` gibi
                // ham değeri metin olmayanlar için symphonia'nın verdiği ad kalır.
                Some(StandardTag::Genre(v)) if !(legacy && !tags.genres.is_empty()) => {
                    let raw = match &tag.raw.value {
                        symphonia::core::meta::RawValue::String(raw) => raw.to_string(),
                        _ => v.to_string(),
                    };
                    tags.genres.push(raw);
                }
                _ => {}
            }
            // Yıl. ID3v2.3'ün TDAT'ı tarih değil GGAA'dır: yıl sayılmaz. ID3v1 yılı yalnızca başka
            // yıl yoksa.
            if !(legacy && tags.year.is_some()) && !tag.raw.key.eq_ignore_ascii_case("TDAT") {
                if let Some((rank, year)) = tag_year(tag.std.as_ref()) {
                    tags.offer_year(rank, Some(year));
                }
            }
        }
    }
    tags
}

/// Yıl taşıyan standart etiketin yılı ve kaynağı ([`YEAR_ORIGINAL`] …).
fn tag_year(std: Option<&StandardTag>) -> Option<(u8, u16)> {
    let from_number = |rank, y: &u16| plausible_year(*y).map(|y| (rank, y));
    let from_text = |rank, v: &str| parse_year(v).map(|y| (rank, y));
    match std? {
        StandardTag::OriginalReleaseYear(y) | StandardTag::OriginalRecordingYear(y) => {
            from_number(YEAR_ORIGINAL, y)
        }
        StandardTag::OriginalReleaseDate(v) | StandardTag::OriginalRecordingDate(v) => {
            from_text(YEAR_ORIGINAL, v)
        }
        StandardTag::RecordingYear(y) => from_number(YEAR_RECORDING, y),
        StandardTag::RecordingDate(v) => from_text(YEAR_RECORDING, v),
        StandardTag::ReleaseYear(y) => from_number(YEAR_RELEASE, y),
        StandardTag::ReleaseDate(v) => from_text(YEAR_RELEASE, v),
        _ => None,
    }
}

/// Matroska/WebM etiketleri. Etiketin düzeyi (hedefi) symphonia'nın ham adında önek olarak durur:
/// `TRACK@TITLE` şarkının, `ALBUM@TITLE` albümün adı, `PART@PART_NUMBER` disk numarasıdır. Hedefi
/// yazılmamış etiket kuralda albüm düzeyidir; ffmpeg ve yt-dlp ise şarkının etiketlerini hedefsiz yazar.
/// Bu yüzden şarkı düzeyinde sanatçı yoksa albüm düzeyindeki `ARTIST` şarkının sanatçısı sayılır.
fn matroska_tags(raw: &[symphonia::core::meta::Tag], tags: &mut Tags) {
    let number = |v: &str| {
        v.split('/')
            .next()
            .and_then(|n| n.trim().parse::<u32>().ok())
            .filter(|&n| n > 0)
    };
    let mut values: Vec<(String, String, &str)> = Vec::new();
    for tag in raw {
        if let symphonia::core::meta::RawValue::String(value) = &tag.raw.value {
            let (level, key) = tag
                .raw
                .key
                .rsplit_once('@')
                .unwrap_or(("TRACK", &tag.raw.key));
            values.push((level.to_ascii_uppercase(), key.to_ascii_uppercase(), value));
        }
    }
    let get = |levels: &[&str], keys: &[&str]| {
        values
            .iter()
            .find(|(l, k, _)| levels.contains(&l.as_str()) && keys.contains(&k.as_str()))
            .and_then(|(_, _, v)| non_empty(v))
    };
    const TRACK: &[&str] = &["TRACK", "SONG", "SUBTRACK", "PART_TRACK"];
    let track_artist = get(TRACK, &["ARTIST"]);
    let album_artist = get(&["ALBUM"], &["ALBUM_ARTIST", "ALBUMARTIST"])
        .or_else(|| get(TRACK, &["ALBUM_ARTIST", "ALBUMARTIST"]))
        .or_else(|| {
            track_artist
                .is_some()
                .then(|| get(&["ALBUM"], &["ARTIST"]))
                .flatten()
        });
    let found = Tags {
        title: get(TRACK, &["TITLE"]),
        artist: track_artist.or_else(|| get(&["ALBUM"], &["ARTIST"])),
        album: get(&["ALBUM"], &["ALBUM", "TITLE"]).or_else(|| get(TRACK, &["ALBUM"])),
        album_artist,
        track_number: get(TRACK, &["PART_NUMBER", "TRACK", "TRACKNUMBER"])
            .or_else(|| get(&["ALBUM"], &["PART_NUMBER", "TRACK", "TRACKNUMBER"]))
            .and_then(|v| number(&v)),
        disc_number: get(&["PART"], &["PART_NUMBER"])
            .or_else(|| get(&["ALBUM", "PART", "TRACK"], &["DISC", "DISCNUMBER"]))
            .and_then(|v| number(&v)),
        genres: Vec::new(),
        year: None,
    };
    tags.title = tags.title.take().or(found.title);
    tags.artist = tags.artist.take().or(found.artist);
    tags.album = tags.album.take().or(found.album);
    tags.album_artist = tags.album_artist.take().or(found.album_artist);
    tags.track_number = tags.track_number.or(found.track_number);
    tags.disc_number = tags.disc_number.or(found.disc_number);
    // Tür ve yıl: symphonia GENRE'yi tanır ama hedefli anahtarı ("ALBUM@GENRE") ve düz DATE / YEAR'ı
    // (ffmpeg ve yt-dlp'nin yazdığı) tanımaz. Aynı türü iki yoldan bulmak zararsız: yinelenen atılır.
    for (_, key, value) in &values {
        match key.as_str() {
            "GENRE" => tags.genres.push((*value).to_owned()),
            "DATE_RELEASED" | "DATE_RELEASE" => {
                tags.offer_year(YEAR_RELEASE, parse_year(value));
            }
            "DATE" | "DATE_RECORDED" | "YEAR" => {
                tags.offer_year(YEAR_RECORDING, parse_year(value));
            }
            _ => {}
        }
    }
}

/// ID3v1 metni. Etiket kod sayfası belirtmez; symphonia baytları ISO-8859-1 sayar (her
/// bayt bir karakter, geri çevrilebilir). Baytlar geçerli UTF-8 ise (bazı programlar öyle
/// yazar) UTF-8, değilse Türkçe Windows'un kod sayfası Windows-1254 olarak okunur. Bu, Batı
/// Avrupa harflerini de doğru verir; yalnızca Ð, Ý, Þ, ð, ý, þ yerine Ğ, İ, Ş, ğ, ı, ş gelir.
fn id3v1_text(latin1: &str) -> String {
    let bytes: Option<Vec<u8>> = latin1.chars().map(|c| u8::try_from(c).ok()).collect();
    let Some(bytes) = bytes else {
        return latin1.to_owned(); // zaten çözülmüş metin
    };
    match std::str::from_utf8(&bytes) {
        Ok(text) => return text.to_owned(),
        // 30 baytta kesilmiş UTF-8: son harf yarım kalmış, öncesi geçerli.
        Err(e) if e.error_len().is_none() && !bytes[..e.valid_up_to()].is_ascii() => {
            return String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned();
        }
        Err(_) => {}
    }
    bytes.iter().map(|&b| windows_1254(b)).collect()
}

/// Windows-1254 (Türkçe) kod sayfasındaki karakter.
pub(crate) fn windows_1254(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}',
        '\u{FFFD}', '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›',
        'œ', '\u{FFFD}', '\u{FFFD}', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        0xD0 => 'Ğ',
        0xDD => 'İ',
        0xDE => 'Ş',
        0xF0 => 'ğ',
        0xFD => 'ı',
        0xFE => 'ş',
        _ => char::from(byte),
    }
}

/// Çözücüyü kurar. Opus'ta `with_pre_skip` yanlışsa baştaki ön boşluk çözücüye bildirilmez
/// (ön boşluğu çağıran atar ya da akışın ortasından başlanıyordur).
fn make_decoder(
    params: &AudioCodecParameters,
    with_pre_skip: bool,
) -> Result<Box<dyn AudioDecoder>, AudioError> {
    let options = AudioDecoderOptions::default();
    if with_pre_skip || params.codec != CODEC_ID_OPUS {
        return Ok(CODECS.make_audio_decoder(params, &options)?);
    }
    let mut params = params.clone();
    if let Some(head) = params.extra_data.as_mut() {
        // OpusHead: "OpusHead", sürüm, kanal sayısı, ön boşluk (2 bayt, küçük uçlu) ...
        if head.len() >= 12 && head.starts_with(b"OpusHead") {
            let mut bytes = head.to_vec();
            bytes[10] = 0;
            bytes[11] = 0;
            *head = bytes.into_boxed_slice();
        }
    }
    Ok(CODECS.make_audio_decoder(&params, &options)?)
}

/// Opus paketinin süresi (48 kHz örnek), paketin ilk baytından (TOC, RFC 6716 §3.1).
fn opus_packet_frames(packet: &[u8]) -> i64 {
    let Some(&toc) = packet.first() else {
        return 0;
    };
    let config = toc >> 3;
    // Çerçeve süresi: SILK 10/20/40/60 ms, karma 10/20 ms, CELT 2,5/5/10/20 ms.
    let frame = match config {
        0..=11 => [480, 960, 1920, 2880][usize::from(config % 4)],
        12..=15 => [480, 960][usize::from(config % 2)],
        _ => [120, 240, 480, 960][usize::from(config % 4)],
    };
    let count = match toc & 0b11 {
        0 => 1,
        1 | 2 => 2,
        _ => packet.get(1).map_or(0, |b| i64::from(b & 0x3F)),
    };
    frame * count
}

/// Opus başlığındaki ön boşluk (48 kHz örnek); başlık yoksa 0.
fn opus_pre_skip(params: &AudioCodecParameters) -> u64 {
    params
        .extra_data
        .as_deref()
        .filter(|head| head.len() >= 12 && head.starts_with(b"OpusHead"))
        .map_or(0, |head| {
            u64::from(u16::from_le_bytes([head[10], head[11]]))
        })
}

/// OpusHead'deki çıkış kazancı (RFC 7845 §5.1: işaretli, küçük uçlu, Q7.8 dB; bayt 16-17);
/// başlık yoksa ya da kısaysa 0.
fn opus_output_gain_q8(head: &[u8]) -> i16 {
    if head.len() >= 18 && head.starts_with(b"OpusHead") {
        i16::from_le_bytes([head[16], head[17]])
    } else {
        0
    }
}

/// Q7.8 dB kazancın doğrusal çarpanı. 0 için tam 1,0 (kazancı olmayan dosyada örnekler değişmez).
fn opus_gain_factor(q8: i16) -> f64 {
    if q8 == 0 {
        1.0
    } else {
        10f64.powf(f64::from(q8) / (256.0 * 20.0))
    }
}

/// Kabın bildirdiği süre (`rate` hızında kare); bildirmiyorsa `None`.
fn media_duration(format: &dyn FormatReader, rate: u32) -> Option<u64> {
    let info = format.media_info();
    let seconds = info.time_base?.calc_duration(info.duration?)?.as_secs_f64();
    (seconds > 0.0).then(|| (seconds * f64::from(rate)).round() as u64)
}

/// Uzantı listede mi? (Büyük/küçük harf fark etmez.)
/// Matroska/WebM mı? Önce dosyanın ilk baytlarına (EBML imzası) bakılır: uzantısı elle
/// değiştirilmiş dosya (ör. yt-dlp'nin `.webm`'i `.opus` diye yeniden adlandırılmış) da doğru
/// tanınır. Okunamazsa uzantıya bakılır.
fn is_matroska_file(path: &Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    match std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)) {
        Ok(()) => magic == EBML_MAGIC,
        Err(_) => has_extension(path, MATROSKA_EXTENSIONS),
    }
}

/// EBML başlığının kimliği: her Matroska/WebM dosyası bununla başlar.
const EBML_MAGIC: [u8; 4] = [0x1A, 0x45, 0xDF, 0xA3];

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.iter().any(|m| e.eq_ignore_ascii_case(m)))
}

/// Matroska dosyasının süresi (saniye): okuyucu bildirmediği için paketler çözülmeden baştan
/// sona okunur ve son paketin başına bir Opus çerçevesi (20 ms) eklenir. Okunamazsa `None`.
fn matroska_duration(path: &Path, track_id: u32) -> Option<f64> {
    let mut format = probe(path).ok()?;
    let time_base = format
        .tracks()
        .iter()
        .find(|t| t.id == track_id)?
        .time_base?;
    let mut last = None;
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id == track_id {
            last = Some(packet.pts);
        }
    }
    let end = time_base.calc_time(last?)?.as_secs_f64() + 0.02;
    (end > 0.0).then_some(end)
}

/// Matroska Opus'un çalınacak uzunluğu. Kodlayıcı son pakete dolgu ekler; Matroska bunu son bloğun
/// `DiscardPadding`'inde (ns) bildirir. Segment `Duration`'ı bunun için güvenilmez: milisaniyeye
/// yuvarlıdır ve dolguyu da sayar (ffmpeg'in örnek dosyasında 3,008 sn, gerçek 3,000 sn), son paketin
/// `pts`'i de en çok 1,5 ms sapar. Bu yüzden uzunluk, paketlerin kesin süreleri (ilk baytlarından,
/// [`opus_packet_frames`]) toplanıp ön boşluk ve dolgu çıkarılarak bulunur; sonuç örnek örnektir.
/// Zaman çizelgesi baştan 0'dır (ön boşluğu çözücü atar), bu yüzden `delay` 0. Dolgu yazılmamışsa
/// (ör. bazı YouTube dosyaları) `None`: eski yol (son paketin zamanı + bir çerçeve) kalır.
fn matroska_opus_trim(path: &Path, track_id: u32, params: &AudioCodecParameters) -> Option<Trim> {
    let padding_ns = matroska::last_discard_padding(path, u64::from(track_id))?;
    let mut format = probe(path).ok()?;
    let mut total = 0u64;
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id == track_id {
            total += u64::try_from(opus_packet_frames(&packet.data)).unwrap_or(0);
        }
    }
    opus_playable_frames(total, opus_pre_skip(params), padding_ns).map(|frames| Trim {
        delay: 0,
        frames: Some(frames),
    })
}

/// Çalınacak örnek sayısı: paketlerin toplamı − ön boşluk − dolgu (ns → 48 kHz örnek). Dolgu
/// geçersizse (≤ 0, ya da bozuk dosyadaki dev değer: toplamı aşar) `None`; çağıran eski yola düşer.
fn opus_playable_frames(total: u64, pre_skip: u64, padding_ns: i64) -> Option<u64> {
    let padding_ns = u128::try_from(padding_ns).ok().filter(|&p| p > 0)?;
    // u128: dev bir `DiscardPadding` 64 bitte taşardı.
    let padding = u64::try_from(padding_ns * 48_000 / 1_000_000_000).ok()?;
    let frames = total.checked_sub(pre_skip)?.checked_sub(padding)?;
    (frames > 0).then_some(frames)
}

/// Dosyayı açar ve biçimini tanır (ses çözülmez).
fn probe(path: &Path) -> Result<Box<dyn FormatReader>, AudioError> {
    let file = File::open(path)?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| match e {
            SymphoniaError::IoError(io) => AudioError::Unsupported(io.to_string()),
            other => AudioError::from(other),
        })
}

/// Şarkıya gömülü sözler (ID3 USLT, Vorbis `LYRICS`, MP4 `©lyr`); yoksa `None`. Ses çözülmez.
/// Metin olduğu gibi döner (zamanlı sözler çoğunlukla LRC biçimindedir: [`super::lyrics`]).
pub fn read_lyrics(path: &Path) -> Result<Option<String>, AudioError> {
    let mut format = probe(path)?;
    let mut metadata = format.metadata();
    let mut revisions = Vec::new();
    revisions.extend(metadata.current().cloned());
    while metadata.pop().is_some() {
        revisions.extend(metadata.current().cloned());
    }
    revisions.reverse();
    Ok(revisions.iter().find_map(|revision| {
        let track_tags = revision
            .per_track
            .iter()
            .flat_map(|t| t.metadata.tags.iter());
        revision
            .media
            .tags
            .iter()
            .chain(track_tags)
            .find_map(|tag| match &tag.std {
                Some(StandardTag::Lyrics(text)) => non_empty(text),
                _ => None,
            })
    }))
}

/// Şarkının içindeki kapak resmi.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    /// Resmin türü, verinin kendisinden tanınır (ör. "image/jpeg").
    pub media_type: &'static str,
    pub data: Vec<u8>,
}

/// Bu boyuttan büyük kapak gösterilmez: arayüze taşınması pahalı, ekranda farkı yok.
pub(crate) const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;

impl Cover {
    /// Arayüzde doğrudan gösterilebilen `data:` adresi.
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.media_type, base64(&self.data))
    }
}

/// Şarkının kapağı: önce dosyanın içindeki resim ([`embedded_cover`]), yoksa yanındaki resim
/// dosyası ([`sidecar_cover`]). İçine kapak gömülemeyen biçimler (ör. `.webm`) ve kapağı ayrı
/// indirilen şarkılar da böylece kapak alır.
pub fn read_cover(path: &Path) -> Result<Option<Cover>, AudioError> {
    match embedded_cover(path)? {
        Some(cover) => Ok(Some(cover)),
        None => Ok(sidecar_cover(path)),
    }
}

/// Şarkıyla aynı adı taşıyan resimler ("Şarkı.opus" → "Şarkı.jpg"), sonra klasörün kapağı.
const SIDECAR_EXTENSIONS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];
const FOLDER_COVERS: [&str; 4] = ["cover", "folder", "front", "album"];

/// Şarkının yanındaki kapak resmi: önce aynı adlı resim ("Şarkı.jpg" ya da yt-dlp'nin
/// "Şarkı.opus.webp" adı), sonra klasördeki `cover`, `folder`, `front` ya da `album` resmi. Yalnızca gerçekten resim olan ve çok büyük olmayan dosya.
pub fn sidecar_cover(path: &Path) -> Option<Cover> {
    let dir = path.parent()?;
    let stem = path.file_stem()?;
    let file_name = path.file_name()?;
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut add = |name: &std::ffi::OsStr| {
        for ext in SIDECAR_EXTENSIONS {
            // Adın kendisinde nokta olabilir ("Şarkı (ft. X)"): uzantı değiştirilmez, eklenir.
            // Windows'ta büyük/küçük harf fark etmez; öteki sistemlerde iki yazılış denenir.
            for ext in [ext.to_owned(), ext.to_ascii_uppercase()] {
                let mut file = name.to_os_string();
                file.push(".");
                file.push(ext);
                candidates.push(dir.join(file));
            }
        }
    };
    add(stem);
    // yt-dlp kapağı dosyanın tam adına uzantı ekleyerek yazar ("Şarkı.opus.webp").
    add(file_name);
    for name in FOLDER_COVERS {
        add(std::ffi::OsStr::new(name));
    }
    candidates.into_iter().find_map(|candidate| {
        let size = std::fs::metadata(&candidate).ok()?.len();
        if !candidate.is_file() || size > MAX_COVER_BYTES as u64 {
            return None;
        }
        let data = std::fs::read(&candidate).ok()?;
        let media_type = image_type(&data)?;
        Some(Cover { media_type, data })
    })
}

/// Dosyanın içindeki kapak resmini okur (ID3, FLAC, MP4, Vorbis, Opus…): ön kapak öncelikli,
/// yoksa ilk resim. Ses çözülmez. Resim olmayan ya da çok büyük veri atlanır.
pub fn embedded_cover(path: &Path) -> Result<Option<Cover>, AudioError> {
    let mut format = probe(path)?;
    let mut metadata = format.metadata();
    let Some(revision) = metadata.skip_to_latest() else {
        return Ok(None);
    };
    let rank = |visual: &Visual| match visual.usage {
        Some(StandardVisualKey::FrontCover) => 0,
        None | Some(StandardVisualKey::OtherIcon) => 1,
        Some(_) => 2,
    };
    let best = revision
        .media
        .visuals
        .iter()
        .chain(
            revision
                .per_track
                .iter()
                .flat_map(|t| t.metadata.visuals.iter()),
        )
        .filter_map(|v| {
            let media_type = image_type(&v.data).filter(|_| v.data.len() <= MAX_COVER_BYTES)?;
            Some((rank(v), media_type, v))
        })
        .min_by_key(|(rank, _, _)| *rank);
    Ok(best.map(|(_, media_type, visual)| Cover {
        media_type,
        data: visual.data.to_vec(),
    }))
}

/// Verinin resim türü (ilk baytlarından; etiketteki tür bilgisine güvenilmez).
pub(crate) fn image_type(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if data.len() > 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Base64 (RFC 4648, dolgulu).
fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bytes = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= chunk.len() {
                char::from(ALPHABET[((n >> shift) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn opus_calinacak_uzunluk_dolguyu_ve_dev_degeri_dogru_isler() {
        // 151 paket × 960 − 312 ön boşluk − 648 örnek (13,5 ms) = 144 000.
        assert_eq!(
            super::opus_playable_frames(144_960, 312, 13_500_000),
            Some(144_000)
        );
        // Geçersiz dolgu: panik yok, eski yola düşülür.
        for bad in [i64::MAX, 0, -5, 1_000_000_000_000] {
            assert_eq!(
                super::opus_playable_frames(144_960, 312, bad),
                None,
                "{bad}"
            );
        }
    }

    use super::*;
    use crate::audio::test_util::{sine, temp_path, write_wav};

    /// RFC 6716 §3.1, Tablo 2: TOC baytının üst 5 biti (config) kipi, bant genişliğini ve çerçeve
    /// süresini verir; alt 2 bit (c) paketteki çerçeve sayısını (0: 1, 1 ve 2: 2, 3: ikinci baytın alt
    /// 6 biti, M). Beklenen süreler tablodan (ms) 48 kHz örneğe çevrildi: 2,5 ms = 120 örnek.
    #[test]
    fn opus_paket_suresi_rfc_6716_tablosuyla_ayni() {
        // config → çerçeve süresi (ms), RFC 6716 Tablo 2.
        let table_ms: [f64; 32] = [
            10.0, 20.0, 40.0, 60.0, // 0–3: SILK NB
            10.0, 20.0, 40.0, 60.0, // 4–7: SILK MB
            10.0, 20.0, 40.0, 60.0, // 8–11: SILK WB
            10.0, 20.0, // 12–13: Hybrid SWB
            10.0, 20.0, // 14–15: Hybrid FB
            2.5, 5.0, 10.0, 20.0, // 16–19: CELT NB
            2.5, 5.0, 10.0, 20.0, // 20–23: CELT WB
            2.5, 5.0, 10.0, 20.0, // 24–27: CELT SWB
            2.5, 5.0, 10.0, 20.0, // 28–31: CELT FB
        ];
        for (config, ms) in table_ms.iter().enumerate() {
            let frame = (ms * 48.0) as i64;
            let toc = (config as u8) << 3;
            for stereo in [0u8, 0b100] {
                let toc = toc | stereo; // s biti süreyi değiştirmez
                assert_eq!(opus_packet_frames(&[toc]), frame, "config {config}, c=0");
                assert_eq!(
                    opus_packet_frames(&[toc | 1]),
                    2 * frame,
                    "config {config}, c=1"
                );
                assert_eq!(
                    opus_packet_frames(&[toc | 2]),
                    2 * frame,
                    "config {config}, c=2"
                );
                // c=3: ikinci bayt v p M(6 bit); v ve p biti sayıyı değiştirmez.
                for (byte, m) in [(5u8, 5), (0b1100_0011, 3), (0x30, 48), (0, 0)] {
                    assert_eq!(
                        opus_packet_frames(&[toc | 3, byte]),
                        m * frame,
                        "config {config}, c=3, M={m}"
                    );
                }
                // c=3 ama ikinci bayt yok: bozuk paket, süre 0.
                assert_eq!(opus_packet_frames(&[toc | 3]), 0);
            }
        }
        assert_eq!(opus_packet_frames(&[]), 0, "boş paket");
    }

    /// RFC 7845 §5.1: "OpusHead" (8 bayt), sürüm (1), kanal sayısı (1), ön boşluk (2 bayt, küçük
    /// sonlu, 48 kHz örnek). Kısa ya da imzası yanlış başlıkta ön boşluk yok sayılır.
    #[test]
    fn opus_on_boslugu_rfc_7845_basligindan_okunur() {
        let head = |bytes: &[u8]| {
            let mut params = AudioCodecParameters::new();
            params.extra_data = Some(bytes.to_vec().into_boxed_slice());
            params
        };
        let mut good = b"OpusHead".to_vec();
        good.extend_from_slice(&[1, 2, 0x38, 0x01, 0x80, 0xBB, 0, 0, 0, 0, 0]);
        assert_eq!(
            opus_pre_skip(&head(&good)),
            312,
            "0x0138 = 312 (libopus'un varsayılanı)"
        );
        assert_eq!(opus_pre_skip(&head(&good[..12])), 312, "tam 12 bayt yeter");
        assert_eq!(opus_pre_skip(&head(&good[..11])), 0, "kısa başlık");
        let mut wrong = good.clone();
        wrong[0] = b'X';
        assert_eq!(opus_pre_skip(&head(&wrong)), 0, "imza yanlış");
        assert_eq!(opus_pre_skip(&AudioCodecParameters::new()), 0, "başlık yok");
    }

    fn mkv_tags(pairs: &[(&str, &str)]) -> Tags {
        let raw: Vec<symphonia::core::meta::Tag> = pairs
            .iter()
            .map(|(k, v)| symphonia::core::meta::Tag::new_from_parts(*k, *v, None))
            .collect();
        let mut tags = Tags::default();
        matroska_tags(&raw, &mut tags);
        tags
    }

    #[test]
    fn matroska_etiket_duzeyleri_dogru_eslenir() {
        // ffmpeg / yt-dlp: hedefsiz yazar, okuyucu albüm düzeyi sayar.
        let ffmpeg = mkv_tags(&[
            ("ALBUM@ARTIST", "Sanatçı"),
            ("ALBUM@ALBUM", "Albüm"),
            ("ALBUM@ALBUM_ARTIST", "Albüm Sanatçısı"),
            ("ALBUM@PART_NUMBER", "3/9"),
            ("ALBUM@DISC", "1/2"),
        ]);
        assert_eq!(ffmpeg.artist.as_deref(), Some("Sanatçı"));
        assert_eq!(ffmpeg.album.as_deref(), Some("Albüm"));
        assert_eq!(ffmpeg.album_artist.as_deref(), Some("Albüm Sanatçısı"));
        assert_eq!(
            (ffmpeg.track_number, ffmpeg.disc_number),
            (Some(3), Some(1))
        );
        assert_eq!(ffmpeg.title, None);
        // Düzeyleri doğru yazılmış dosya (mkvmerge, Picard): albümün adı şarkının adı olmaz,
        // albüm sanatçısı şarkının sanatçısı olmaz, disk numarası parça numarası olmaz.
        let proper = mkv_tags(&[
            ("ALBUM@TITLE", "Albüm"),
            ("ALBUM@ARTIST", "Albüm Sanatçısı"),
            ("PART@PART_NUMBER", "2"),
            ("TRACK@TITLE", "Şarkı"),
            ("TRACK@ARTIST", "Sanatçı"),
            ("TRACK@PART_NUMBER", "7"),
        ]);
        assert_eq!(proper.title.as_deref(), Some("Şarkı"));
        assert_eq!(proper.artist.as_deref(), Some("Sanatçı"));
        assert_eq!(proper.album.as_deref(), Some("Albüm"));
        assert_eq!(proper.album_artist.as_deref(), Some("Albüm Sanatçısı"));
        assert_eq!(
            (proper.track_number, proper.disc_number),
            (Some(7), Some(2))
        );
    }

    /// Apple "Core Audio Format Specification" biçiminde CAF yazar: `caff`, sürüm 1, bayrak 0;
    /// ardından öbekler (dört harfli tür, 64 bit büyük sonlu boy, içerik).
    fn write_caf(path: &std::path::Path, chunks: &[(&[u8; 4], i64, Vec<u8>)]) {
        let mut bytes = b"caff".to_vec();
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&0u16.to_be_bytes());
        for (kind, size, body) in chunks {
            bytes.extend_from_slice(*kind);
            bytes.extend_from_slice(&size.to_be_bytes());
            bytes.extend_from_slice(body);
        }
        std::fs::write(path, bytes).unwrap();
    }

    /// `chan` öbeğinin içeriği: düzen etiketi, kanal haritası, kanal tanımı sayısı (0).
    fn caf_chan(tag: u32, bitmap: u32) -> (&'static [u8; 4], i64, Vec<u8>) {
        let mut body = tag.to_be_bytes().to_vec();
        body.extend_from_slice(&bitmap.to_be_bytes());
        body.extend_from_slice(&0u32.to_be_bytes());
        (b"chan", 12, body)
    }

    fn caf_layout(chunks: &[(&[u8; 4], i64, Vec<u8>)]) -> Option<bool> {
        let path = temp_path("duzen.caf");
        write_caf(&path, chunks);
        caf_declares_layout(&path)
    }

    #[test]
    fn caf_kanal_duzeni_apple_etiketleriyle_taninir() {
        // Beklenen değerler Apple'ın CoreAudioBaseTypes.h başlığındaki `kAudioChannelLayoutTag_*`
        // sabitleri (onaltılık yazımla); symphonia 0.6.1 (symphonia-format-caf, chunks.rs) bunlardan
        // yalnızca ilk yedisini ve kanal haritasını düzene çevirir.
        let desc = (b"desc", 32, vec![0u8; 32]);
        let data_to_end = (b"data", -1, vec![0u8; 16]);
        let known = [
            (0x0064_0001, "Mono"),
            (0x0065_0002, "Stereo"),
            (0x0066_0002, "StereoHeadphones"),
            (0x0071_0003, "MPEG_3_0_A"),
            (0x0079_0006, "MPEG_5_1_A"),
            (0x007E_0008, "MPEG_7_1_A"),
            (0x0088_0004, "DVD_10"),
        ];
        let unknown = [
            (0x0000_0000, "UseChannelDescriptions"),
            (0x006C_0004, "Quadraphonic"),
            (0x0075_0005, "MPEG_5_0_A"),
            (0x0067_0002, "MatrixStereo"),
        ];
        let cases = known.iter().map(|&(t, n)| (t, n, true));
        for (tag, name, expected) in cases.chain(unknown.iter().map(|&(t, n)| (t, n, false))) {
            let got = caf_layout(&[desc.clone(), caf_chan(tag, 0), data_to_end.clone()]);
            assert_eq!(got, Some(expected), "{name} (0x{tag:08X})");
        }

        // UseChannelBitmap = 0x0001_0000: harita WAV maskesiyle aynı; symphonia ilk 18 konumu tanır.
        const BITMAP: u32 = 0x0001_0000;
        for (bitmap, expected) in [
            (0x0000_003F, true),  // 5.1
            (1 << 17, true),      // 18. konum: arka üst sağ
            (1 << 18, false),     // tanımsız konum
            (0x8000_003F, false), // en üst bit
        ] {
            let got = caf_layout(&[desc.clone(), caf_chan(BITMAP, bitmap), data_to_end.clone()]);
            assert_eq!(got, Some(expected), "kanal haritası 0x{bitmap:08X}");
        }

        let stereo = caf_chan(0x0065_0002, 0);
        let quad = caf_chan(0x006C_0004, 0);
        // Boyu 0 olan öbek (ör. boş `free`) dosyanın sonu değildir: arkasındaki `chan` okunur.
        assert_eq!(
            caf_layout(&[desc.clone(), (b"free", 0, Vec::new()), stereo.clone()]),
            Some(true)
        );
        // Boy −1: ses verisi dosyanın sonuna kadar sürer, arkası öbek değildir.
        assert_eq!(
            caf_layout(&[desc.clone(), data_to_end.clone(), stereo.clone()]),
            Some(false)
        );
        // Başka türden bir öbeğin içeriği düzen etiketine benzese de düzen sayılmaz.
        let mut lookalike = stereo.clone();
        lookalike.0 = b"info";
        assert_eq!(caf_layout(&[desc.clone(), lookalike]), Some(false));
        // Birden çok `chan`: çevrilebilen biri yeter, sırası önemsiz.
        assert_eq!(caf_layout(&[quad.clone(), stereo.clone()]), Some(true));
        assert_eq!(caf_layout(&[stereo.clone(), quad.clone()]), Some(true));
        // `chan` yok: düzen bildirilmemiş.
        assert_eq!(
            caf_layout(&[desc.clone(), data_to_end.clone()]),
            Some(false)
        );
        // CAF değil ya da başlık yarım: okunamadı.
        let path = temp_path("caf-degil.caf");
        std::fs::write(&path, b"RIFF\0\0\0\0WAVE").unwrap();
        assert_eq!(caf_declares_layout(&path), None);
        std::fs::write(&path, b"caf").unwrap();
        assert_eq!(caf_declares_layout(&path), None);
    }

    /// 32 bit kayan noktalı mono WAV (biçim 3) yazar: bozuk dosyaları taklit etmek için.
    fn write_float_wav(path: &std::path::Path, samples: &[f32]) {
        let data_len = (samples.len() * 4) as u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8_000u32.to_le_bytes());
        bytes.extend_from_slice(&32_000u32.to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&32u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn gecersiz_ornekleme_hizi_reddedilir_cokmez() {
        // Hata (ISK-02, doğrulama turu): örnekleme hızı alanı 0xFFFFFFFF olan bir WAV, analizde
        // gigabaytlarca bellek ayırmaya ve programın kapanmasına yol açıyordu.
        for rate in [u32::MAX, 0, 500] {
            let path = temp_path("bozuk-hiz.wav");
            let mut bytes = Vec::new();
            bytes.extend_from_slice(b"RIFF");
            bytes.extend_from_slice(&(36u32 + 8).to_le_bytes());
            bytes.extend_from_slice(b"WAVEfmt ");
            bytes.extend_from_slice(&16u32.to_le_bytes());
            bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
            bytes.extend_from_slice(&1u16.to_le_bytes());
            bytes.extend_from_slice(&rate.to_le_bytes());
            bytes.extend_from_slice(&rate.wrapping_mul(2).to_le_bytes());
            bytes.extend_from_slice(&2u16.to_le_bytes());
            bytes.extend_from_slice(&16u16.to_le_bytes());
            bytes.extend_from_slice(b"data");
            bytes.extend_from_slice(&8u32.to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
            std::fs::write(&path, bytes).unwrap();
            let result = Decoder::open(&path);
            assert!(result.is_err(), "{rate} Hz kabul edilmemeli");
        }
    }

    #[test]
    fn bozuk_sayilar_sessizlige_cevrilir() {
        // Bozuk bir kayıt: araya NaN ve sonsuz değerler karışmış.
        let path = temp_path("bozuk-float.wav");
        let mut samples = vec![0.25f32; 4_000];
        samples[100] = f32::NAN;
        samples[200] = f32::INFINITY;
        samples[300] = f32::NEG_INFINITY;
        write_float_wav(&path, &samples);
        let mut decoder = Decoder::open(&path).unwrap();
        let mut decoded = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            decoded.extend_from_slice(chunk);
        }
        assert_eq!(decoded.len(), samples.len());
        assert!(
            decoded.iter().all(|s| s.is_finite()),
            "geçersiz sayı kalmamalı"
        );
        assert_eq!(decoded[100], 0.0);
        assert_eq!(decoded[200], 0.0);
        assert_eq!(decoded[300], 0.0);
        assert!((decoded[101] - 0.25).abs() < 1e-6);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn wav_dosyasini_dogru_cozer() {
        let path = temp_path("cozme.wav");
        let frames = 22_050; // 0,5 saniye
        write_wav(&path, 44_100, 2, frames, |frame, channel| {
            sine(440.0, 44_100, frame) * if channel == 0 { 0.5 } else { -0.5 }
        });

        let mut decoder = Decoder::open(&path).unwrap();
        let info = decoder.info().clone();
        assert_eq!(info.sample_rate, 44_100);
        assert_eq!(info.channels, 2);
        assert_eq!(info.file_name, "cozme");
        assert!((info.duration_secs.unwrap() - 0.5).abs() < 1e-6);

        let mut samples = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            samples.extend_from_slice(chunk);
        }
        assert_eq!(samples.len(), frames * 2);

        // 16 bit'lik nicemleme hatası payıyla karşılaştır.
        for frame in [0, 1, 100, 12_345, frames - 1] {
            let expected = sine(440.0, 44_100, frame) * 0.5;
            assert!((samples[frame * 2] - expected).abs() < 1e-4, "kare {frame}");
            assert!(
                (samples[frame * 2 + 1] + expected).abs() < 1e-4,
                "kare {frame}"
            );
        }
        std::fs::remove_file(path).ok();
    }

    /// ALAC 6.1 ve 7.1: her kanal kendi yerinde çözülür. Dosyalarda k. kanal (ffmpeg'in ve
    /// symphonia'nın sırası: sol, sağ, orta, LFE, arka sol, arka sağ, sonra arka orta ya da öndeki
    /// iç çift) sabit k/16 değeri taşır (tests/data/README.md). symphonia 0.6.1 bu iki düzende
    /// arka ve iç kanalları yanlış düzleme yazıyor (iddia denetimi 11); ffmpeg doğru çözüyor.
    #[test]
    fn alac_6_1_ve_7_1_kanallari_yerinde_cozulur() {
        for (name, channels, layout) in [
            ("kanal-6-1.m4a", 7, 0x13F_u64), // FL FR FC LFE RL RR RC
            ("kanal-7-1.m4a", 8, 0xFF_u64),  // FL FR FC LFE RL RR FLC FRC
        ] {
            let mut decoder = Decoder::open(&fixture_named(name)).unwrap();
            assert_eq!(decoder.info().channels, channels, "{name}");
            assert_eq!(decoder.info().channel_layout, Some(layout), "{name}");
            let chunk = decoder.next_chunk().unwrap().unwrap().to_vec();
            assert!(chunk.len() >= channels * 10, "{name}");
            for frame in chunk.chunks_exact(channels).take(10) {
                let expected: Vec<f64> = (1..=channels).map(|k| k as f64 / 16.0).collect();
                assert_eq!(frame, expected.as_slice(), "{name}");
            }
        }
        // CAF'ta kabın düzeni çözücününkinden ayrı: Apple'ın yazdığı `AAC_6_1` etiketini symphonia
        // çevirmez, kap düzeni kanal sayısından uydurur. Çözücünün düzlemleri yine ALAC'ın 6.1
        // düzenindedir; düzeltme kaba değil çözücüye bakmalı.
        let mut decoder = Decoder::open(&fixture_named("kanal-6-1.caf")).unwrap();
        assert_eq!(decoder.info().channels, 7);
        let chunk = decoder.next_chunk().unwrap().unwrap().to_vec();
        let expected: Vec<f64> = (1..=7).map(|k| k as f64 / 16.0).collect();
        for frame in chunk.chunks_exact(7).take(10) {
            assert_eq!(frame, expected.as_slice(), "kanal-6-1.caf");
        }
    }

    /// FLAC'ın kanal düzeni `WAVEFORMATEXTENSIBLE_CHANNEL_MASK` etiketinden gelir (iddia denetimi 11).
    /// symphonia etiketi okumaz, düzeni kanal sayısından uydurur (4 kanal = dörtlü). Dosyalarda k. kanal
    /// sabit k/16 taşır; kanallar dosyadaki sırayla (maskenin artan bit sırası) çözülür, düzen etiketten gelir.
    #[test]
    fn flac_kanal_maskesi_etiketten_okunur() {
        for (name, channels, layout) in [
            ("kanal-4-lfe.flac", 4, 0x0F_u64),    // FL FR FC LFE
            ("kanal-5-1-yan.flac", 6, 0x60F_u64), // FL FR FC LFE SL SR
        ] {
            let mut decoder = Decoder::open(&fixture_named(name)).unwrap();
            assert_eq!(decoder.info().channels, channels, "{name}");
            assert_eq!(decoder.info().channel_layout, Some(layout), "{name}");
            let chunk = decoder.next_chunk().unwrap().unwrap().to_vec();
            let expected: Vec<f64> = (1..=channels).map(|k| k as f64 / 16.0).collect();
            for frame in chunk.chunks_exact(channels).take(10) {
                assert_eq!(frame, expected.as_slice(), "{name}");
            }
        }
    }

    /// FLAC maske etiketinin ayrıştırılması: bozuk ya da çelişen değerde yok sayılır, panik yok.
    #[test]
    fn flac_maske_etiketi_bozuk_degerde_yok_sayilir() {
        let comment = |entries: &[&str]| -> Vec<u8> {
            let mut body = Vec::new();
            body.extend(5u32.to_le_bytes());
            body.extend(b"vendr");
            body.extend((entries.len() as u32).to_le_bytes());
            for e in entries {
                body.extend((e.len() as u32).to_le_bytes());
                body.extend(e.as_bytes());
            }
            body
        };
        let mask = |entries: &[&str]| flac_mask_from_comment(&comment(entries));
        assert_eq!(
            mask(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x60f"]),
            Some(0x60F)
        );
        assert_eq!(
            mask(&["waveformatextensible_channel_mask=0X3F"]),
            Some(0x3F)
        );
        assert_eq!(
            mask(&["TITLE=x", "WAVEFORMATEXTENSIBLE_CHANNEL_MASK=63"]),
            Some(0x3F)
        );
        assert_eq!(mask(&["TITLE=x"]), None);
        assert_eq!(mask(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x"]), None);
        assert_eq!(mask(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=zzz"]), None);
        assert_eq!(
            mask(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0xFFFFFFFFFFFF"]),
            None
        );
        // Yalan söyleyen uzunluklar.
        let mut lying = comment(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3f"]);
        lying[13..17].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(flac_mask_from_comment(&lying), None);
        let mut lying = comment(&["A=b"]);
        lying[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(flac_mask_from_comment(&lying), None);
        // Maskeden önce gelen UTF-8 olmayan ya da "=" içermeyen giriş aramayı bırakmaz.
        let mut raw = Vec::new();
        raw.extend(1u32.to_le_bytes());
        raw.push(b'v');
        raw.extend(3u32.to_le_bytes());
        let entries: [&[u8]; 3] = [
            b"TITLE=Caf\xE9",
            b"noequals",
            b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3f",
        ];
        for e in entries {
            raw.extend((e.len() as u32).to_le_bytes());
            raw.extend(e);
        }
        assert_eq!(flac_mask_from_comment(&raw), Some(0x3F));
        assert_eq!(flac_mask_from_comment(&[]), None);
        assert_eq!(flac_mask_from_comment(&[1, 2, 3]), None);
    }

    /// Bellekteki baytlardan FLAC başlığı: isteğe bağlı ID3v2, "fLaC", verilen bloklar (tür, son mu, gövde).
    fn flac_bytes(id3: Option<(u8, usize)>, blocks: &[(u8, bool, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some((flags, size)) = id3 {
            out.extend(b"ID3\x04\x00");
            out.push(flags);
            // Eşzamanlı güvenli boyut: 7 bit/bayt.
            out.extend([
                (size >> 21) as u8 & 0x7F,
                (size >> 14) as u8 & 0x7F,
                (size >> 7) as u8 & 0x7F,
                size as u8 & 0x7F,
            ]);
            out.extend(vec![0u8; size + if flags & 0x10 != 0 { 10 } else { 0 }]);
        }
        out.extend(b"fLaC");
        for (kind, last, body) in blocks {
            out.push(kind | if *last { 0x80 } else { 0 });
            out.extend(&(body.len() as u32).to_be_bytes()[1..]);
            out.extend(body);
        }
        out
    }

    fn vorbis_body(entries: &[&str]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend(1u32.to_le_bytes());
        body.push(b'v');
        body.extend((entries.len() as u32).to_le_bytes());
        for e in entries {
            body.extend((e.len() as u32).to_le_bytes());
            body.extend(e.as_bytes());
        }
        body
    }

    #[test]
    fn flac_maske_okuyucusu_bellekteki_baytlarla() {
        let read = |bytes: Vec<u8>| flac_mask_from_reader(std::io::Cursor::new(bytes));
        let mask = vorbis_body(&["WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3f"]);
        let info = (0u8, false, vec![0u8; 34]);
        let comment = (4u8, true, mask.clone());
        // Düz zincir: STREAMINFO, sonra etiket bloğu.
        assert_eq!(
            read(flac_bytes(None, &[info.clone(), comment.clone()])),
            Some(0x3F)
        );
        // ID3v2 önekli (altbilgi bayrağı yok / var).
        assert_eq!(
            read(flac_bytes(Some((0, 300)), &[info.clone(), comment.clone()])),
            Some(0x3F)
        );
        assert_eq!(
            read(flac_bytes(
                Some((0x10, 5)),
                &[info.clone(), comment.clone()]
            )),
            Some(0x3F)
        );
        // `last` bayrağıyla biten, etiketsiz zincir.
        assert_eq!(read(flac_bytes(None, &[(0, true, vec![0u8; 34])])), None);
        // 1 MiB'tan büyük etiket bloğu yok sayılır.
        let mut huge = mask.clone();
        huge.resize((1 << 20) + 1, 0);
        assert_eq!(
            read(flac_bytes(None, &[info.clone(), (4, true, huge)])),
            None
        );
        // Kesik dosya: işaret, blok başlığı, blok gövdesi.
        let full = flac_bytes(None, &[info.clone(), comment.clone()]);
        for cut in [0, 3, 4, 6, 8, 20, full.len() - 1] {
            assert_eq!(read(full[..cut].to_vec()), None, "cut {cut}");
        }
        // FLAC değil.
        assert_eq!(read(b"RIFF0000WAVEfmt ".to_vec()), None);
    }

    /// CAF `chan` öbeği kanalları tek tek tanımlıyorsa (`UseChannelDescriptions`) her kanal etiketinin
    /// yerine konur (iddia denetimi 11). Dosyada kanallar LFE, orta, sağ, sol sırasıyla ve k. kanal
    /// k/16 taşır; çözülen sıra aygıtın sırası (sol, sağ, orta, LFE) olmalı.
    #[test]
    fn caf_kanal_tanimlari_yerine_konur() {
        let mut decoder = Decoder::open(&fixture_named("kanal-4-tanimli.caf")).unwrap();
        assert_eq!(decoder.info().channels, 4);
        assert_eq!(decoder.info().channel_layout, Some(0x0F));
        let chunk = decoder.next_chunk().unwrap().unwrap().to_vec();
        assert!(chunk.len() >= 40);
        for frame in chunk.chunks_exact(4).take(10) {
            assert_eq!(
                frame,
                [4.0 / 16.0, 3.0 / 16.0, 2.0 / 16.0, 1.0 / 16.0],
                "kare"
            );
        }
    }

    /// Etiketlerden düzen çıkarma: yalnızca hepsi tek ve ayrı konumsa; yoksa dosya sırası kalır.
    #[test]
    fn kanal_etiketlerinden_yerlesim() {
        use symphonia::core::audio::{ChannelLabel as L, Position as P};
        let pos = |p: P| L::Positioned(p);
        let (bits, order) = positioned_order(&[
            pos(P::LFE1),
            pos(P::FRONT_CENTER),
            pos(P::FRONT_RIGHT),
            pos(P::FRONT_LEFT),
        ])
        .unwrap();
        assert_eq!(bits, 0x0F);
        assert_eq!(order, vec![3, 2, 1, 0]);
        let (bits, order) = positioned_order(&[pos(P::FRONT_LEFT), pos(P::FRONT_RIGHT)]).unwrap();
        assert_eq!((bits, order), (0x3, vec![0, 1]));
        // Aynı konum iki kez, ayrık kanal, birleşik konum, boş liste: bilinmiyor.
        assert!(positioned_order(&[pos(P::FRONT_LEFT), pos(P::FRONT_LEFT)]).is_none());
        assert!(positioned_order(&[pos(P::FRONT_LEFT), L::Discrete(0)]).is_none());
        assert!(positioned_order(&[pos(P::FRONT_LEFT | P::FRONT_RIGHT)]).is_none());
        assert!(positioned_order(&[]).is_none());
    }

    #[test]
    fn sarma_ornek_hassasiyetinde_calisir() {
        let path = temp_path("sarma.wav");
        let rate = 8_000;
        let frames = 24_000; // 3 saniye
                             // Her kare kendi sırasını taşır: kaç saniyeye atlandığı örnekten okunabilir.
        write_wav(&path, rate, 1, frames, |frame, _| {
            frame as f64 / frames as f64
        });

        let mut decoder = Decoder::open(&path).unwrap();
        let landed = decoder.seek(1.25).unwrap();
        assert_eq!(landed, 10_000);

        let mut samples = Vec::new();
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            samples.extend_from_slice(chunk);
        }
        // Atlanan noktadan sona kadar tam olarak kalan örnekler gelir.
        assert_eq!(samples.len(), frames - 10_000);
        assert!(
            (samples[0] - 10_000.0 / frames as f64).abs() < 1e-4,
            "ilk örnek {}",
            samples[0]
        );

        // Sona taşan ve negatif konumlar sınırlanır.
        assert!(decoder.seek(99.0).unwrap() < frames as u64);
        assert_eq!(decoder.seek(-5.0).unwrap(), 0);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn olmayan_dosya_acma_hatasi_verir() {
        let error = Decoder::open(Path::new("/olmayan/klasor/sarki.mp3"))
            .err()
            .unwrap();
        assert!(matches!(error, AudioError::Open(_)));
    }

    #[test]
    fn ses_olmayan_dosya_desteklenmiyor_hatasi_verir() {
        let path = temp_path("metin.mp3");
        std::fs::write(&path, b"bu bir ses dosyasi degil".repeat(100)).unwrap();
        let error = Decoder::open(&path).err().unwrap();
        assert!(matches!(error, AudioError::Unsupported(_)), "{error:?}");
        std::fs::remove_file(path).ok();
    }

    /// Kapak testleri için küçük "resimler" (yalnızca ilk baytları gerçek; tür bunlardan tanınır).
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR-kapak";
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
    const WEBP: &[u8] = b"RIFF\x10\x00\x00\x00WEBPVP8 kapak";

    fn fixture_named(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(name)
    }

    fn fixture(ext: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(format!("uc-uc-ton.{ext}"))
    }

    /// Resimli ID3v2.3 etiketi (APIC çerçeveleri: tür, MIME, veri).
    fn id3_with_pictures(pictures: &[(u8, &str, &[u8])]) -> Vec<u8> {
        let mut frames = Vec::new();
        for (kind, mime, data) in pictures {
            let mut body = vec![0u8]; // metin kodlaması: ISO-8859-1
            body.extend_from_slice(mime.as_bytes());
            body.push(0);
            body.push(*kind);
            body.push(0); // açıklama yok
            body.extend_from_slice(data);
            frames.extend_from_slice(b"APIC");
            frames.extend_from_slice(&(body.len() as u32).to_be_bytes());
            frames.extend_from_slice(&[0, 0]);
            frames.extend_from_slice(&body);
        }
        let size = frames.len() as u32;
        let mut tag = b"ID3\x03\x00\x00".to_vec();
        tag.extend([21, 14, 7, 0].map(|shift| ((size >> shift) & 0x7f) as u8));
        tag.extend(frames);
        tag
    }

    /// Test MP3'ünün kendi etiketini resimli etiketle değiştirir (ses aynen kalır).
    fn mp3_with_pictures(pictures: &[(u8, &str, &[u8])]) -> PathBuf {
        let original = std::fs::read(fixture("mp3")).unwrap();
        assert_eq!(&original[..3], b"ID3");
        let old = original[6..10]
            .iter()
            .fold(0usize, |size, &b| (size << 7) | usize::from(b & 0x7f));
        let mut bytes = id3_with_pictures(pictures);
        bytes.extend_from_slice(&original[10 + old..]);
        let path = temp_path("kapakli.mp3");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Test FLAC'ına ön kapaklı bir PICTURE bloğu ekler (STREAMINFO'nun ardına).
    fn flac_with_cover(data: &[u8]) -> PathBuf {
        let original = std::fs::read(fixture("flac")).unwrap();
        assert_eq!(&original[..4], b"fLaC");
        let header = original[4];
        let end = 8 + u32::from_be_bytes([0, original[5], original[6], original[7]]) as usize;
        let mut body = Vec::new();
        body.extend_from_slice(&3u32.to_be_bytes()); // ön kapak
        body.extend_from_slice(&9u32.to_be_bytes());
        body.extend_from_slice(b"image/png");
        body.extend_from_slice(&0u32.to_be_bytes()); // açıklama yok
        for value in [1u32, 1, 32, 0] {
            body.extend_from_slice(&value.to_be_bytes());
        }
        body.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
        let mut bytes = b"fLaC".to_vec();
        bytes.push(header & 0x7f); // STREAMINFO artık son blok değil
        bytes.extend_from_slice(&original[5..end]);
        bytes.push(6 | (header & 0x80)); // PICTURE; STREAMINFO sondaysa artık o son
        bytes.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        bytes.extend(body);
        bytes.extend_from_slice(&original[end..]);
        let path = temp_path("kapakli.flac");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn kapak_okunur_on_kapak_oncelikli() {
        // Önce "diğer" (JPEG), sonra ön kapak (PNG): ön kapak seçilir.
        let path = mp3_with_pictures(&[(0, "image/jpeg", JPEG), (3, "image/png", PNG)]);
        let cover = read_cover(&path).unwrap().unwrap();
        assert_eq!(cover.media_type, "image/png");
        assert_eq!(cover.data, PNG);
        // Ses yine çözülür (etiket değişti, ses aynı).
        assert!(Decoder::open(&path).is_ok());
        std::fs::remove_file(path).ok();

        // Etiketteki tür yanlış olsa da veriden tanınır.
        let path = mp3_with_pictures(&[(3, "image/jpg", JPEG)]);
        assert_eq!(read_cover(&path).unwrap().unwrap().media_type, "image/jpeg");
        std::fs::remove_file(path).ok();

        let path = flac_with_cover(PNG);
        let cover = read_cover(&path).unwrap().unwrap();
        assert_eq!(
            (cover.media_type, cover.data.as_slice()),
            ("image/png", PNG)
        );
        assert!(Decoder::open(&path).is_ok());
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn eski_tip_etiketi_de_olan_mp3_kapagi_okunur() {
        // Hata avı raporu (A2, yalnızca kod okunarak): baştaki ID3v2'de kapak, sondaki ID3v1'de
        // (resimsiz) ad olan MP3'te kapağın bulunmadığı iddia edildi. Denendi: kapak
        // bulunuyor. Test bu davranışı korur.
        let tagged = mp3_with_pictures(&[(3, "image/png", PNG)]);
        let path = append_id3v1(
            std::fs::read(&tagged).unwrap(),
            b"Gece",
            b"Lyraska",
            b"Deneme",
        );
        std::fs::remove_file(tagged).ok();
        let cover = read_cover(&path).unwrap().unwrap();
        assert_eq!(
            (cover.media_type, cover.data.as_slice()),
            ("image/png", PNG)
        );
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn uzantisi_opus_yapilmis_webm_webm_gibi_cozulur() {
        // yt-dlp'nin .webm dosyası elle .opus diye yeniden adlandırılınca içi hâlâ Matroska'dır;
        // uzantıya bakılsaydı ön boşluk iki kez atılır, sarma yanlış yere düşerdi.
        let renamed = temp_path("yeniden-adli.opus");
        std::fs::copy(fixture("webm"), &renamed).unwrap();
        let decode_all = |path: &Path| {
            let mut decoder = Decoder::open(path).unwrap();
            let mut out = Vec::new();
            while let Some(chunk) = decoder.next_chunk().unwrap() {
                out.extend_from_slice(chunk);
            }
            (decoder.info().duration_secs, out)
        };
        let (dur_webm, webm) = decode_all(&fixture("webm"));
        let (dur_renamed, renamed_samples) = decode_all(&renamed);
        assert_eq!(dur_renamed, dur_webm);
        assert_eq!(renamed_samples.len(), webm.len());
        assert!(renamed_samples == webm, "örnekler aynı olmalı");
        assert!(is_matroska_file(&renamed));
        assert!(!is_matroska_file(&fixture("opus")));
        std::fs::remove_file(renamed).ok();
    }

    #[test]
    fn opus_icine_gomulu_kapak_okunur() {
        // yt-dlp --embed-thumbnail'in yaptığı gibi: OpusTags içinde METADATA_BLOCK_PICTURE.
        let cover = read_cover(&fixture_named("kapakli.opus")).unwrap().unwrap();
        assert_eq!(cover.media_type, "image/png");
    }

    #[test]
    fn kapak_yoksa_yanindaki_resim_okunur() {
        let dir = temp_path("yan-kapak");
        std::fs::create_dir_all(&dir).unwrap();
        // Adında nokta olan şarkı: "Şarkı (ft. X).opus" → "Şarkı (ft. X).jpg".
        let song = dir.join("Şarkı (ft. X).opus");
        std::fs::copy(fixture("ogg"), &song).unwrap();
        assert_eq!(read_cover(&song).unwrap(), None);

        // Klasörün kapağı...
        std::fs::write(dir.join("cover.png"), PNG).unwrap();
        assert_eq!(read_cover(&song).unwrap().unwrap().data, PNG);
        // ...ama şarkıyla aynı adlı resim önce gelir.
        std::fs::write(dir.join("Şarkı (ft. X).jpg"), JPEG).unwrap();
        let cover = read_cover(&song).unwrap().unwrap();
        assert_eq!(
            (cover.media_type, cover.data.as_slice()),
            ("image/jpeg", JPEG)
        );
        // yt-dlp'nin adlandırması da tanınır ("Şarkı (ft. X).opus.webp").
        std::fs::remove_file(dir.join("Şarkı (ft. X).jpg")).unwrap();
        std::fs::write(dir.join("Şarkı (ft. X).opus.webp"), WEBP).unwrap();
        assert_eq!(read_cover(&song).unwrap().unwrap().media_type, "image/webp");
        std::fs::remove_file(dir.join("Şarkı (ft. X).opus.webp")).unwrap();
        std::fs::write(dir.join("Şarkı (ft. X).jpg"), JPEG).unwrap();
        // Resim olmayan dosya atlanır.
        std::fs::write(dir.join("Şarkı (ft. X).jpg"), b"resim degil").unwrap();
        assert_eq!(read_cover(&song).unwrap().unwrap().data, PNG);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn kapak_yoksa_ya_da_resim_degilse_bos() {
        for ext in ["mp3", "flac", "ogg", "m4a"] {
            assert_eq!(read_cover(&fixture(ext)).unwrap(), None, "{ext}");
        }
        let path = mp3_with_pictures(&[(3, "image/png", b"resim degil")]);
        assert_eq!(read_cover(&path).unwrap(), None);
        std::fs::remove_file(path).ok();
    }

    /// Test MP3'ünün ID3v2 etiketini atar, sonuna verilen 30 baytlık alanlarla eski tip
    /// (ID3v1) etiket ekler: başlık, sanatçı, albüm.
    fn mp3_with_id3v1(title: &[u8], artist: &[u8], album: &[u8]) -> PathBuf {
        let original = std::fs::read(fixture("mp3")).unwrap();
        let old = original[6..10]
            .iter()
            .fold(0usize, |size, &b| (size << 7) | usize::from(b & 0x7f));
        append_id3v1(original[10 + old..].to_vec(), title, artist, album)
    }

    fn append_id3v1(mut bytes: Vec<u8>, title: &[u8], artist: &[u8], album: &[u8]) -> PathBuf {
        let field = |text: &[u8]| {
            let mut out = [0u8; 30];
            out[..text.len()].copy_from_slice(text);
            out
        };
        bytes.extend_from_slice(b"TAG");
        bytes.extend_from_slice(&field(title));
        bytes.extend_from_slice(&field(artist));
        bytes.extend_from_slice(&field(album));
        bytes.extend_from_slice(b"2026");
        bytes.extend_from_slice(&[0u8; 30]); // yorum
        bytes.push(255); // tür yok
        let path = temp_path("id3v1.mp3");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn yalnizca_eski_tip_etiketli_mp3_adi_okunur() {
        // #27: yalnızca ID3v1 taşıyan MP3'lerde listede dosya adı görünüyordu.
        let path = mp3_with_id3v1(b"Gece Yolu", b"Lyraska Test", b"Deneme");
        let info = Decoder::open(&path).unwrap().info().clone();
        assert_eq!(info.title.as_deref(), Some("Gece Yolu"));
        assert_eq!(info.artist.as_deref(), Some("Lyraska Test"));
        assert_eq!(info.album.as_deref(), Some("Deneme"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn eski_tip_etiketteki_turkce_harfler_dogru_okunur() {
        // ID3v1 kod sayfası belirtmez; Türkçe Windows'ta yazılanlar Windows-1254'tür.
        // "Şarkı Ğİ" → Ş 0xDE, ı 0xFD, Ğ 0xD0, İ 0xDD (Latin-1 okunsa "Þarký ÐÝ" olurdu).
        let path = mp3_with_id3v1(
            b"\xDEark\xFD \xD0\xDD",
            b"\xC7a\xF0r\xFD \xD6z\xFC\xFE",
            "Deneme".as_bytes(),
        );
        let info = Decoder::open(&path).unwrap().info().clone();
        assert_eq!(info.title.as_deref(), Some("Şarkı Ğİ"));
        assert_eq!(info.artist.as_deref(), Some("Çağrı Özüş"));
        std::fs::remove_file(path).ok();

        // Bazı programlar ID3v1'e UTF-8 yazar: o da doğru okunur; 30 baytta yarım kalan
        // son harf atılır.
        let path = mp3_with_id3v1("Gökyüzü".as_bytes(), b"Lyraska", b"");
        let info = Decoder::open(&path).unwrap().info().clone();
        assert_eq!(info.title.as_deref(), Some("Gökyüzü"));
        std::fs::remove_file(path).ok();
        let long = "Çok uzun bir şarkı adı ğğğğ".as_bytes();
        let path = mp3_with_id3v1(&long[..30], b"Lyraska", b"");
        let info = Decoder::open(&path).unwrap().info().clone();
        assert_eq!(info.title.as_deref(), Some("Çok uzun bir şarkı adı ğ"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn yeni_tip_etiket_eski_tipten_onceliklidir() {
        // Hem ID3v2 ("Üç Ton") hem ID3v1 ("Kisa") olan dosyada ID3v2 okunur; ID3v1 yalnızca
        // ID3v2'de olmayan alanı (burada yok) tamamlar.
        let original = std::fs::read(fixture("mp3")).unwrap();
        let path = append_id3v1(original, b"Kisa", b"Baska", b"Eski");
        let info = Decoder::open(&path).unwrap().info().clone();
        assert_eq!(info.title.as_deref(), Some("Üç Ton"));
        assert_eq!(info.artist.as_deref(), Some("Lyraska Test"));
        assert_eq!(info.album.as_deref(), Some("Deneme Albümü"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn windows_1254_turkce_ve_bati_harfleri() {
        assert_eq!(id3v1_text("\u{DE}\u{FD}\u{D0}\u{DD}\u{F0}\u{FE}"), "ŞıĞİğş");
        // Diğer Batı Avrupa harfleri ve noktalama Windows-1252 ile aynı.
        assert_eq!(id3v1_text("Caf\u{E9} \u{80}5 \u{93}a\u{94}"), "Café €5 “a”");
        // Zaten Unicode olan metin (ID3v1 değilse) olduğu gibi kalır.
        assert_eq!(id3v1_text("Şarkı"), "Şarkı");
    }

    #[test]
    fn kapak_data_adresi_olur() {
        let cover = Cover {
            media_type: "image/png",
            data: b"foobar".to_vec(),
        };
        assert_eq!(cover.data_url(), "data:image/png;base64,Zm9vYmFy");
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(input.as_bytes()), expected);
        }
        assert_eq!(base64(&[0xFB, 0xFF, 0xBF]), "+/+/");
    }

    /// Fixture'ın bütün örneklerinin en büyük mutlak değeri.
    fn peak_of(name: &str) -> f64 {
        let mut decoder = Decoder::open(&fixture_named(name)).unwrap();
        let mut peak = 0.0f64;
        while let Some(chunk) = decoder.next_chunk().unwrap() {
            peak = chunk.iter().fold(peak, |p, s| p.max(s.abs()));
        }
        peak
    }

    #[test]
    fn opus_cikis_kazanci_ogg_ve_matroskada_uygulanir() {
        // RFC 7845 §5.1: OpusHead'deki çıkış kazancını (Q7.8 dB) çözücü uygulamak zorundadır.
        // Üç dosya yalnızca başlıktaki kazançta ayrılır (0, +6 dB, -6 dB).
        for ext in ["opus", "webm"] {
            let base = peak_of(&format!("kazanc-0.{ext}"));
            let up = peak_of(&format!("kazanc-arti6.{ext}"));
            let down = peak_of(&format!("kazanc-eksi6.{ext}"));
            assert!(base > 0.02, "{ext}: temel dosya sessiz değil");
            let db = |a: f64| 20.0 * (a / base).log10();
            assert!(
                (db(up) - 6.0).abs() < 0.05,
                "{ext}: +6 dB beklenirdi, {:.3}",
                db(up)
            );
            assert!(
                (db(down) + 6.0).abs() < 0.05,
                "{ext}: -6 dB beklenirdi, {:.3}",
                db(down)
            );
        }
    }

    #[test]
    fn opus_cikis_kazanci_basliktan_okunur() {
        let mut head = b"OpusHead".to_vec();
        head.extend_from_slice(&[1, 2, 0x38, 0x01, 0x80, 0xBB, 0, 0]);
        head.extend_from_slice(&1536i16.to_le_bytes());
        head.push(0);
        assert_eq!(opus_output_gain_q8(&head), 1536);
        assert_eq!(opus_output_gain_q8(&head[..17]), 0, "kısa başlık");
        head[16..18].copy_from_slice(&(-1536i16).to_le_bytes());
        assert_eq!(opus_output_gain_q8(&head), -1536);
        head[0] = b'X';
        assert_eq!(opus_output_gain_q8(&head), 0, "imza yanlış");
        assert_eq!(opus_output_gain_q8(&[]), 0);
    }

    #[test]
    fn opus_cikis_kazanci_carpani_dogru_ve_sifirda_tam_birdir() {
        assert!(
            opus_gain_factor(0) == 1.0,
            "0 dB: çarpan tam 1 (örnekler bit bit aynı kalır)"
        );
        assert!(
            (opus_gain_factor(1536) - 1.995_262_314_968_879_6).abs() < 1e-12,
            "+6 dB"
        );
        assert!(
            (opus_gain_factor(-1536) - 0.501_187_233_627_272_3).abs() < 1e-12,
            "-6 dB"
        );
        assert!(
            (opus_gain_factor(256) - 10f64.powf(1.0 / 20.0)).abs() < 1e-12,
            "1 dB = 256"
        );
    }
}
