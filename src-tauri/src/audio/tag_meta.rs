//! Etiketlerden tür ve yıl (saf metin işleri; dosya okumaz).
//!
//! Etiket biçimleri aynı bilgiyi çok farklı yazar: ID3v1 tür numarası ("13"), ID3v2.3 "(13)Pop",
//! birden çok tür ("Pop;Rock", "Pop/Rock", NUL ile ayrılmış), "2019-03-05", "20190305",
//! "05.03.2019" gibi tarihler. Burası hepsini tek biçime çevirir: tür "Pop; Rock" (büyük-küçük
//! harf ve boşluk temiz, yinelenen yok), yıl tek sayı. Okuma kuralı değişince
//! [`crate::library::db::TAGS_VERSION`] artırılır.

/// ID3v1'in standart 80 türü (0–79). Numarayla yazılmış türü ada çevirir; Winamp'ın eklediği
/// numaralar (80+) ve 255 ("türsüz") atılır.
const ID3V1_GENRES: [&str; 80] = [
    "Blues",
    "Classic Rock",
    "Country",
    "Dance",
    "Disco",
    "Funk",
    "Grunge",
    "Hip-Hop",
    "Jazz",
    "Metal",
    "New Age",
    "Oldies",
    "Other",
    "Pop",
    "R&B",
    "Rap",
    "Reggae",
    "Rock",
    "Techno",
    "Industrial",
    "Alternative",
    "Ska",
    "Death Metal",
    "Pranks",
    "Soundtrack",
    "Euro-Techno",
    "Ambient",
    "Trip-Hop",
    "Vocal",
    "Jazz+Funk",
    "Fusion",
    "Trance",
    "Classical",
    "Instrumental",
    "Acid",
    "House",
    "Game",
    "Sound Clip",
    "Gospel",
    "Noise",
    "Alternative Rock",
    "Bass",
    "Soul",
    "Punk",
    "Space",
    "Meditative",
    "Instrumental Pop",
    "Instrumental Rock",
    "Ethnic",
    "Gothic",
    "Darkwave",
    "Techno-Industrial",
    "Electronic",
    "Pop-Folk",
    "Eurodance",
    "Dream",
    "Southern Rock",
    "Comedy",
    "Cult",
    "Gangsta",
    "Top 40",
    "Christian Rap",
    "Pop/Funk",
    "Jungle",
    "Native American",
    "Cabaret",
    "New Wave",
    "Psychedelic",
    "Rave",
    "Showtunes",
    "Trailer",
    "Lo-Fi",
    "Tribal",
    "Acid Punk",
    "Acid Jazz",
    "Polka",
    "Retro",
    "Musical",
    "Rock & Roll",
    "Hard Rock",
];

/// Saklanan çok türlü metnin ayırıcısı ("Pop; Rock").
pub const GENRE_SEPARATOR: &str = "; ";
/// Bir şarkıda tutulan en çok tür (bozuk etiket bütün türleri sıralamasın).
const MAX_GENRES: usize = 8;
/// Bundan uzun metin tür değildir (yorum yazılmıştır).
const MAX_GENRE_CHARS: usize = 48;
/// Bilgi taşımayan değerler (küçük harfle).
const PLACEHOLDERS: &[&str] = &[
    "-",
    "?",
    "unknown",
    "<unknown>",
    "none",
    "n/a",
    "genre",
    "bilinmiyor",
    "bilinmeyen",
    // ID3v1 #12: bilgi taşımaz.
    "other",
];

/// Ham tür değerlerini (her etiket çerçevesi ayrı bir değer) tek, temiz metne çevirir:
/// numaralar ad olur, çok türlü değerler ayrılır, yinelenenler atılır. Tür yoksa `None`.
pub fn clean_genres<'a>(raw: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut genres: Vec<String> = Vec::new();
    let mut add = |name: String| {
        let key = fold(&name);
        if genres.len() < MAX_GENRES && !genres.iter().any(|g| fold(g) == key) {
            genres.push(name);
        }
    };
    for value in raw {
        for piece in value.split([';', '\0', '\n', '\r']) {
            for part in split_slash(piece.trim()) {
                // ID3v2.3: "((" gerçek bir "(" demektir; öteki "(13)" ya da "(13)(14)Ad" numara önekidir.
                let mut rest = part.as_str();
                let escaped;
                if let Some(literal) = rest.strip_prefix("((") {
                    escaped = format!("({literal}");
                    rest = &escaped;
                } else {
                    while let Some((inside, after)) = leading_reference(rest) {
                        if let Some(name) = inside
                            .parse::<usize>()
                            .ok()
                            .and_then(genre_by_number)
                            .filter(|n| !is_placeholder(n))
                        {
                            add(name.to_owned());
                        }
                        rest = after.trim_start();
                    }
                }
                if let Some(name) = clean_name(rest) {
                    add(name);
                }
            }
        }
    }
    (!genres.is_empty()).then(|| genres.join(GENRE_SEPARATOR))
}

/// "/" ayırıcıdır ("Pop/Rock" -> Pop, Rock); tek istisna ID3v1'in "/" içeren standart adıdır
/// ("Pop/Funk", numara 62): numarayla da metinle de aynı sonucu versin diye bölünmez ve standart
/// yazımıyla döner. Kural bilerek basittir: başka her "/" ayırıcı sayılır.
fn split_slash(piece: &str) -> Vec<String> {
    let key = fold(piece);
    if let Some(standard) = ID3V1_GENRES
        .iter()
        .find(|g| g.contains('/') && fold(g) == key)
    {
        return vec![(*standard).to_owned()];
    }
    piece.split('/').map(str::to_owned).collect()
}

fn is_placeholder(name: &str) -> bool {
    PLACEHOLDERS.contains(&name.to_lowercase().as_str())
}

/// Saklanan metni türlere ayırır (`clean_genres` çıktısı).
pub fn split_genres(stored: &str) -> Vec<String> {
    stored
        .split(';')
        .map(str::trim)
        .filter(|g| !g.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Türleri karşılaştırmak için anahtar: büyük-küçük harf ve Türkçe noktalı i farkı yok.
pub fn genre_key(genre: &str) -> String {
    fold(genre)
}

fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'İ' => 'i',
            'I' | 'ı' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        })
        .collect()
}

fn genre_by_number(n: usize) -> Option<&'static str> {
    ID3V1_GENRES.get(n).copied()
}

/// "(13)Pop" -> ("13", "Pop"); "(RX)" ve "(CR)" (remix, cover) numara sayılmaz ama atılır.
fn leading_reference(text: &str) -> Option<(&str, &str)> {
    let body = text.strip_prefix('(')?;
    let end = body.find(')')?;
    let inside = &body[..end];
    if !inside.is_empty() && inside.bytes().all(|b| b.is_ascii_digit()) {
        return Some((inside, &body[end + 1..]));
    }
    matches!(inside, "RX" | "CR").then(|| ("x", &body[end + 1..]))
}

/// Tek bir tür adı: numara ise ada çevrilir; boşluk ve büyük-küçük harf düzeltilir.
fn clean_name(text: &str) -> Option<String> {
    let name: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if name.is_empty() || name.chars().count() > MAX_GENRE_CHARS {
        return None;
    }
    if name.bytes().all(|b| b.is_ascii_digit()) {
        // Yalnızca numara ("13"): ID3v1 adı; tanınmayan numara (255, 80+) bilgi değildir.
        return name
            .parse::<usize>()
            .ok()
            .and_then(genre_by_number)
            .filter(|n| !is_placeholder(n))
            .map(str::to_owned);
    }
    if is_placeholder(&name) {
        return None;
    }
    if name.chars().any(char::is_alphabetic) && name == name.to_lowercase() {
        return Some(capitalize_words(&name));
    }
    Some(name)
}

/// "hip-hop" -> "Hip-Hop", "türk halk müziği" -> "Türk Halk Müziği". Metinde Türkçeye özgü harf (ç ğ ı ö ş ü,
/// büyükleri ve İ dahil) varsa baş harf Türkçe kuralıyla büyür (i -> İ, ı -> I: "İstanbul"), yoksa
/// İngilizce kuralıyla (i -> I: "Indie"); İngilizce tür adları kütüphanede çoktur.
fn capitalize_words(text: &str) -> String {
    let turkish = text.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c));
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if start {
            // Türkçe: i -> İ, ı -> I (İstanbul, Irak).
            match c {
                'i' if turkish => out.push('İ'),
                'ı' => out.push('I'),
                c => out.extend(c.to_uppercase()),
            }
        } else {
            out.push(c);
        }
        start = c == ' ' || c == '-';
    }
    out
}

/// En küçük ve en büyük kabul edilen yıl.
const MIN_YEAR: u16 = 1000;
const MAX_YEAR: u16 = 2100;

/// Sayı olarak yazılmış yıl makul mü ([`MIN_YEAR`]–[`MAX_YEAR`])?
pub fn plausible_year(year: u16) -> Option<u16> {
    (MIN_YEAR..=MAX_YEAR).contains(&year).then_some(year)
}

fn valid_month(two: &str) -> bool {
    two.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
}

fn valid_day(two: &str) -> bool {
    two.parse::<u8>().is_ok_and(|d| (1..=31).contains(&d))
}

/// Tarih metninden yılı çıkarır: "2019", "2019-03-05", "20190305", "05.03.2019", "2019/03".
/// Tek başına numara ya da yıl gibi görünmeyen metin (ör. "0000", "1") `None`.
pub fn parse_year(text: &str) -> Option<u16> {
    let plausible = |digits: &str| digits.parse::<u16>().ok().and_then(plausible_year);
    let mut run = String::new();
    let mut found = None;
    let mut chars = text.chars().chain(std::iter::once(' '));
    while found.is_none() {
        let Some(c) = chars.next() else { break };
        if c.is_ascii_digit() {
            run.push(c);
            continue;
        }
        found = match run.len() {
            4 => plausible(&run),
            // YYYYAA / AAYYYY ve YYYYAAGG / GGAAYYYY: ay ve gün geçerli olan sıra kazanır.
            6 => {
                if valid_month(&run[4..6]) {
                    plausible(&run[..4])
                } else if valid_month(&run[..2]) {
                    plausible(&run[2..])
                } else {
                    None
                }
            }
            8 => {
                if valid_month(&run[4..6]) && valid_day(&run[6..]) {
                    plausible(&run[..4])
                } else if valid_month(&run[2..4]) && valid_day(&run[..2]) {
                    plausible(&run[4..])
                } else {
                    None
                }
            }
            _ => None,
        };
        run.clear();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(raw: &str) -> Option<String> {
        clean_genres([raw])
    }

    #[test]
    fn id3v1_numaralari_ada_cevrilir() {
        assert_eq!(one("13").as_deref(), Some("Pop"));
        assert_eq!(one("(13)").as_deref(), Some("Pop"));
        assert_eq!(one("(17)Rock").as_deref(), Some("Rock"));
        assert_eq!(one("(13)(17)").as_deref(), Some("Pop; Rock"));
        assert_eq!(one("(7)Özel Ad").as_deref(), Some("Hip-Hop; Özel Ad"));
        assert_eq!(one("(79)").as_deref(), Some("Hard Rock"));
        assert_eq!(ID3V1_GENRES[79], "Hard Rock");
    }

    #[test]
    fn tanimsiz_numara_ve_bos_degerler_tur_degildir() {
        for raw in [
            "255",
            "(255)",
            "80",
            "(RX)",
            "(CR)",
            "",
            "  ",
            "-",
            "Unknown",
            "<unknown>",
        ] {
            assert_eq!(one(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn birden_cok_tur_ayrilir() {
        assert_eq!(one("Pop;Rock").as_deref(), Some("Pop; Rock"));
        assert_eq!(one("Pop / Rock").as_deref(), Some("Pop; Rock"));
        assert_eq!(one("Pop\0Rock\0Jazz").as_deref(), Some("Pop; Rock; Jazz"));
        // Vorbis'te her tür ayrı GENRE satırı olabilir.
        assert_eq!(
            clean_genres(["Electronic", "House", "electronic"]).as_deref(),
            Some("Electronic; House")
        );
    }

    #[test]
    fn bosluk_ve_buyuk_kucuk_harf_temizlenir() {
        assert_eq!(one("  Hip   Hop ").as_deref(), Some("Hip Hop"));
        assert_eq!(one("hip-hop").as_deref(), Some("Hip-Hop"));
        assert_eq!(one("türk halk müziği").as_deref(), Some("Türk Halk Müziği"));
        // Karışık harf olduğu gibi kalır (R&B, EDM, DnB yanlışlıkla bozulmaz).
        assert_eq!(one("R&B").as_deref(), Some("R&B"));
        assert_eq!(one("DnB").as_deref(), Some("DnB"));
        // Aynı tür farklı yazımla bir kez.
        assert_eq!(clean_genres(["POP", "pop", "Pop"]).as_deref(), Some("POP"));
        assert_eq!(
            clean_genres(["KLASİK", "klasik"]).as_deref(),
            Some("KLASİK")
        );
    }

    #[test]
    fn asiri_uzun_metin_ve_cok_tur_sinirlanir() {
        assert_eq!(one(&"a".repeat(MAX_GENRE_CHARS + 1)), None);
        let many: Vec<String> = (0..20).map(|i| format!("Tür{i}")).collect();
        let joined = many.join(";");
        let out = one(&joined).unwrap();
        assert_eq!(split_genres(&out).len(), MAX_GENRES);
    }

    #[test]
    fn saklanan_metin_turlere_ayrilir_ve_anahtar_harf_duyarsizdir() {
        assert_eq!(split_genres("Pop; Rock"), ["Pop", "Rock"]);
        assert!(split_genres("").is_empty());
        assert_eq!(genre_key("KLASİK"), genre_key("Klasik"));
        assert_eq!(genre_key("POP"), genre_key("pop"));
    }

    #[test]
    fn yil_her_tarih_bicimindan_okunur() {
        assert_eq!(parse_year("2019"), Some(2019));
        assert_eq!(parse_year(" 1994 "), Some(1994));
        assert_eq!(parse_year("2019-03-05"), Some(2019));
        assert_eq!(parse_year("2019-03-05T10:20:30"), Some(2019));
        assert_eq!(parse_year("20190305"), Some(2019));
        assert_eq!(parse_year("201903"), Some(2019));
        assert_eq!(parse_year("05.03.2019"), Some(2019));
        assert_eq!(parse_year("05/03/2019"), Some(2019));
        assert_eq!(parse_year("05032019"), Some(2019));
        assert_eq!(parse_year("2019/2020"), Some(2019));
        assert_eq!(parse_year("Mart 1987"), Some(1987));
    }

    #[test]
    fn yil_olmayan_metin_yil_sayilmaz() {
        for raw in [
            "", "0", "0000", "1", "12", "123", "99999", "abcd", "0503", "3000", "1/2",
        ] {
            assert_eq!(parse_year(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn cift_parantez_gercek_parantezdir() {
        // ID3v2.3: "((" gerçek bir "(" demektir, numara öneki değil.
        assert_eq!(one("((Pop)").as_deref(), Some("(Pop)"));
        assert_eq!(one("((13)").as_deref(), Some("(13)"));
    }

    #[test]
    fn yil_sekiz_ve_alti_haneli_tarihte_dogru_sirayla_okunur() {
        assert_eq!(parse_year("12031999"), Some(1999));
        assert_eq!(parse_year("19990312"), Some(1999));
        assert_eq!(parse_year("31121999"), Some(1999));
        assert_eq!(parse_year("121999"), Some(1999));
        assert_eq!(parse_year("199912"), Some(1999));
        // İkisi de olmuyorsa yıl yok (ay 13, gün 99).
        assert_eq!(parse_year("99991399"), None);
    }

    #[test]
    fn turkce_bas_harf_noktali_i_olur() {
        assert_eq!(one("istanbul müziği").as_deref(), Some("İstanbul Müziği"));
        assert_eq!(one("ırak").as_deref(), Some("Irak"));
        assert_eq!(one("hip-hop").as_deref(), Some("Hip-Hop"));
        assert_eq!(one("türk halk müziği").as_deref(), Some("Türk Halk Müziği"));
        // Türkçeye özgü harf yoksa İngilizce kuralı: i -> I.
        assert_eq!(one("indie").as_deref(), Some("Indie"));
        assert_eq!(one("indie pop").as_deref(), Some("Indie Pop"));
    }

    #[test]
    fn other_bilgi_tasimaz() {
        assert_eq!(one("12"), None);
        assert_eq!(one("(12)"), None);
        assert_eq!(one("Other"), None);
        assert_eq!(one("(12)Rock").as_deref(), Some("Rock"));
    }

    #[test]
    fn egik_cizgi_numarayla_ve_metinle_ayni_sonucu_verir() {
        // ID3v1'in standart adı "Pop/Funk" bölünmez; numarayla da metinle de aynı.
        assert_eq!(one("62").as_deref(), Some("Pop/Funk"));
        assert_eq!(one("Pop/Funk").as_deref(), Some("Pop/Funk"));
        assert_eq!(one("pop/funk").as_deref(), Some("Pop/Funk"));
        // Başka metinde "/" ayırıcıdır.
        assert_eq!(one("Pop/Rock").as_deref(), Some("Pop; Rock"));
        assert_eq!(one("Soul/Pop/Funk").as_deref(), Some("Soul; Pop; Funk"));
    }
}
