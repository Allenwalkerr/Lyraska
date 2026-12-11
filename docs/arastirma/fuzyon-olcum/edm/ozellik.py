"""EDM kapısı: bir ses dosyasından tür etiketi ve sesin basit ritim özellikleri (ön kayıt ../ON-KAYIT-EDM-KAPI.md §3).

Tür etiketi Lyraska'nın okuma kuralıyla: ID3v2'nin bütün TCON çerçeveleri; ID3v1 türü yalnız başka tür yoksa
(`audio/decode.rs`); temizlik `audio/tag_meta.rs`'in `clean_genres`'inin Python aktarımı (aşağıda `clean_genres`).
Ses özellikleri (ürünün tanımına en yakın; farklar ön kayıt §3'te):
  - pencere: süre > 120 sn ise ortadaki 120 sn, değilse tamamı; mono, 22 050 Hz (ffmpeg);
  - tempo ve vuruşlar: librosa'nın dinamik programlamalı vuruş izleyicisi (Ellis 2007; `beats.rs` de DP), atlama 256;
    tempo [90, 180) aralığına katlanır;
  - ızgara: vuruş zamanlarına sabit tempolu doğru (en küçük kareler), 30 ms'den uzak vuruşlar atılıp 3 kez yeniden
    uydurulur (`grid_fit.rs`'in `INLIER_GATE_MS`); ortanca |artık| (ms) ve kapsama (uydurmaya giren / bütün vuruş);
  - vuruşta bas: 150 Hz altının (STFT 2048) log genlik akısı; vuruşlarda (±2 kare en büyük) ortalama / vuruş
    ortalarında ortalama ("dört vuruşa kick" oranı).
"""
import struct
import subprocess

import numpy as np

SR = 22050
HOP = 256
WINDOW_SN = 120.0
INLIER_MS = 30.0

ID3V1_GENRES = [
    "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop", "Jazz", "Metal", "New Age",
    "Oldies", "Other", "Pop", "R&B", "Rap", "Reggae", "Rock", "Techno", "Industrial", "Alternative", "Ska",
    "Death Metal", "Pranks", "Soundtrack", "Euro-Techno", "Ambient", "Trip-Hop", "Vocal", "Jazz+Funk", "Fusion",
    "Trance", "Classical", "Instrumental", "Acid", "House", "Game", "Sound Clip", "Gospel", "Noise",
    "Alternative Rock", "Bass", "Soul", "Punk", "Space", "Meditative", "Instrumental Pop", "Instrumental Rock",
    "Ethnic", "Gothic", "Darkwave", "Techno-Industrial", "Electronic", "Pop-Folk", "Eurodance", "Dream",
    "Southern Rock", "Comedy", "Cult", "Gangsta", "Top 40", "Christian Rap", "Pop/Funk", "Jungle",
    "Native American", "Cabaret", "New Wave", "Psychedelic", "Rave", "Showtunes", "Trailer", "Lo-Fi", "Tribal",
    "Acid Punk", "Acid Jazz", "Polka", "Retro", "Musical", "Rock & Roll", "Hard Rock",
]
PLACEHOLDERS = {"-", "?", "unknown", "<unknown>", "none", "n/a", "genre", "bilinmiyor", "bilinmeyen", "other"}
MAX_GENRES = 8
MAX_GENRE_CHARS = 48


def _fold(t):
    return "".join({"İ": "i", "I": "i", "ı": "i"}.get(c, c.lower()[:1] or c) for c in t)


def _by_number(n):
    return ID3V1_GENRES[n] if 0 <= n < len(ID3V1_GENRES) else None


def _is_placeholder(n):
    return n.lower() in PLACEHOLDERS


def _leading_reference(text):
    if not text.startswith("("):
        return None
    body = text[1:]
    end = body.find(")")
    if end < 0:
        return None
    inside = body[:end]
    if inside and inside.isascii() and inside.isdigit():
        return inside, body[end + 1:]
    if inside in ("RX", "CR"):
        return "x", body[end + 1:]
    return None


def _split_slash(piece):
    key = _fold(piece)
    for g in ID3V1_GENRES:
        if "/" in g and _fold(g) == key:
            return [g]
    return piece.split("/")


def _capitalize_words(text):
    turkish = any(c in "çğıöşüÇĞİÖŞÜ" for c in text)
    out, start = [], True
    for c in text:
        if start:
            out.append("İ" if (c == "i" and turkish) else ("I" if c == "ı" else c.upper()))
        else:
            out.append(c)
        start = c in " -"
    return "".join(out)


def _clean_name(text):
    name = "".join(c for c in " ".join(text.split()) if not (ord(c) < 32 or 127 <= ord(c) < 160))
    if not name or len(name) > MAX_GENRE_CHARS:
        return None
    if name.isascii() and name.isdigit():
        g = _by_number(int(name))
        return g if g and not _is_placeholder(g) else None
    if _is_placeholder(name):
        return None
    if any(c.isalpha() for c in name) and name == name.lower():
        return _capitalize_words(name)
    return name


def clean_genres(raw):
    """`tag_meta.rs` `clean_genres`'in aktarımı: tür listesi ya da None."""
    genres = []

    def add(n):
        if len(genres) < MAX_GENRES and all(_fold(g) != _fold(n) for g in genres):
            genres.append(n)

    for value in raw:
        for piece in value.replace("\0", ";").replace("\n", ";").replace("\r", ";").split(";"):
            for part in _split_slash(piece.strip()):
                rest = part
                if rest.startswith("(("):
                    rest = "(" + rest[2:]
                else:
                    while (ref := _leading_reference(rest)) is not None:
                        inside, after = ref
                        if inside.isdigit():
                            g = _by_number(int(inside))
                            if g and not _is_placeholder(g):
                                add(g)
                        rest = after.lstrip()
                n = _clean_name(rest)
                if n:
                    add(n)
    return genres or None


def read_genres(path):
    """Dosyanın ham tür değerleri (ID3v2 TCON'ların hepsi; ID3v1 yalnız başkası yoksa) ve temizlenmiş türler."""
    import mutagen.id3

    raw = []
    try:
        tags = mutagen.id3.ID3(path, load_v1=False)
        for fr in tags.getall("TCON"):
            raw.extend(str(x) for x in fr.text)
    except mutagen.id3.ID3NoHeaderError:
        pass
    except Exception as e:  # bozuk etiket: program da okuyamaz, tür yok sayılır
        raw_err = f"{type(e).__name__}"
        return {"ham": [], "v1": None, "tur": None, "etiket_hatasi": raw_err}
    v1 = None
    with open(path, "rb") as f:
        f.seek(0, 2)
        if f.tell() >= 128:
            f.seek(-128, 2)
            tail = f.read(128)
            if tail[:3] == b"TAG":
                v1 = tail[127]
    cleaned = clean_genres(raw)
    if cleaned is None and v1 is not None:
        g = _by_number(v1)
        cleaned = clean_genres([g]) if g else None
    return {"ham": raw, "v1": v1, "tur": cleaned}


def self_test():
    """Ön kayıt §6.3: `tag_meta.rs`'in birim testlerindeki örnekler."""
    def one(x):
        g = clean_genres([x])
        return None if g is None else "; ".join(g)

    cases = {"13": "Pop", "(13)": "Pop", "(17)Rock": "Rock", "(13)(17)": "Pop; Rock", "(7)Özel Ad": "Hip-Hop; Özel Ad",
             "(79)": "Hard Rock", "Pop;Rock": "Pop; Rock", "Pop / Rock": "Pop; Rock", "Pop\0Rock\0Jazz": "Pop; Rock; Jazz",
             "  Hip   Hop ": "Hip Hop", "hip-hop": "Hip-Hop", "türk halk müziği": "Türk Halk Müziği", "R&B": "R&B",
             "DnB": "DnB", "a" * 49: None}
    for raw in ("255", "(255)", "80", "(RX)", "(CR)", "", "  ", "-", "Unknown", "<unknown>"):
        cases[raw] = None
    bad = [(k, one(k), v) for k, v in cases.items() if one(k) != v]
    multi = [("; ".join(clean_genres(["Electronic", "House", "electronic"])), "Electronic; House"),
             ("; ".join(clean_genres(["POP", "pop", "Pop"])), "POP"), ("; ".join(clean_genres(["KLASİK", "klasik"])), "KLASİK"),
             (len(clean_genres([";".join(f"Tür{i}" for i in range(20))])), MAX_GENRES)]
    bad += [m for m in multi if m[0] != m[1]]
    edm = {"Drum & Bass": True, "Electronic": True, "Tech House": True, "Dancehall": False, "Electroacoustic": False,
           "Rock": False, "Ambient": False, "Indie-Dance / Nu-Disco": True, "hip-hop": False}
    bad += [(k, is_edm_genre(k), v) for k, v in edm.items() if is_edm_genre(k) != v]
    return bad


# ---------------------------------------------------------------- EDM tür listesi (ön kayıt §2)

EDM_SUBSTRINGS = ("house", "techno", "trance", "electro", "edm", "dnb", "drumandbass", "drumnbass", "drumbass",
                  "jungle", "dubstep", "breakbeat", "breaks", "hardstyle", "harddance", "dance", "rave", "idm",
                  "glitch", "ukgarage", "2step", "bigroom", "futurebass")
EDM_EXCLUDE = ("dancehall", "electroacoustic")


def is_edm_genre(name):
    key = "".join(c for c in _fold(name) if c.isascii() and c.isalnum())
    if any(x in key for x in EDM_EXCLUDE):
        return False
    return any(x in key for x in EDM_SUBSTRINGS)


def tag_decision(genres):
    """True (EDM), False (EDM değil) ya da None (tür etiketi yok)."""
    if not genres:
        return None
    return any(is_edm_genre(g) for g in genres)


# ---------------------------------------------------------------- ses özellikleri


def probe_duration(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
                         check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    return float(out)


def decode_window(path):
    dur = probe_duration(path)
    args = ["ffmpeg", "-v", "error", "-nostdin"]
    if dur > WINDOW_SN:
        args += ["-ss", f"{dur / 2 - WINDOW_SN / 2:.3f}", "-t", f"{WINDOW_SN:.3f}"]
    args += ["-i", str(path), "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"]
    raw = subprocess.run(args, check=True, stdout=subprocess.PIPE).stdout
    return np.frombuffer(raw, dtype="<f4").astype(np.float64), dur


def grid_fit(times):
    """Sabit tempolu ızgara (`grid_fit.rs`'e yakın): vuruş numarası aralıkların ortanca periyoda oranından
    (eksik vuruş numarayı atlatır, periyodun 0,65'inden kısa aralıktaki vuruş fazladan sayılıp atılır), doğru en küçük
    karelerle; 30 ms'den uzak vuruşlar atılıp yeniden uydurulur (4 tur). (ortanca |artık| ms, kapsama)."""
    times = np.asarray(times, float)
    if len(times) < 8:
        return float("inf"), 0.0
    ibi = np.diff(times)
    ok = ibi[(ibi >= 0.2) & (ibi <= 2.0)]
    if len(ok) < 6:
        return float("inf"), 0.0
    period = float(np.median(ok))
    ks, ts = [0.0], [times[0]]
    for t in times[1:]:
        gap = t - ts[-1]
        if gap < 0.65 * period:
            continue  # fazladan vuruş
        ks.append(ks[-1] + max(1.0, round(gap / period)))
        ts.append(t)
    k, ts = np.array(ks), np.array(ts)
    n = len(times)
    keep = np.ones(len(ts), bool)
    res = np.zeros(len(ts))
    for _ in range(4):
        if keep.sum() < 8:
            return float("inf"), float(keep.sum() / n)
        b, a = np.polyfit(k[keep], ts[keep], 1)
        res = np.abs(ts - (a + b * k)) * 1000.0
        keep = res <= INLIER_MS
    if keep.sum() < 8:
        return float("inf"), float(keep.sum() / n)
    return float(np.median(res[keep])), float(keep.sum() / n)


SEGMENT_SN = 20.0


def audio_features(path):
    import librosa

    y, dur = decode_window(path)
    y = y.astype(np.float32)
    env = librosa.onset.onset_strength(y=y, sr=SR, hop_length=HOP)
    tempo, beats = librosa.beat.beat_track(onset_envelope=env, sr=SR, hop_length=HOP, units="frames")
    tempo = float(np.atleast_1d(tempo)[0])
    t = tempo
    if t > 0:
        while t < 90.0:
            t *= 2.0
        while t >= 180.0:
            t /= 2.0
    # DP'nin vuruşu sabit (kareye yuvarlı) periyotla yürür, gerçek periyottan kayınca sıçrar, bazen faz değiştirir
    # (vuruş arasına geçer). Izgaranın düzgünlüğünü müziğin kendisinden ölçmek için her vuruş ±50 ms içindeki
    # başlangıç gücü tepesine oturtulur; uydurma 20 sn'lik bölümlerde ayrı yapılır (`grid_fit.rs`'in değişken
    # tempo bölümleri gibi; faz sıçraması bölümler arasında affedilir).
    w = int(round(0.05 * SR / HOP))
    beats = np.array([max(0, b - w) + int(np.argmax(env[max(0, b - w): b + w + 1])) for b in beats], int)
    times = np.asarray(librosa.frames_to_time(beats, sr=SR, hop_length=HOP), float)
    S = np.abs(librosa.stft(y, n_fft=2048, hop_length=HOP))
    freqs = librosa.fft_frequencies(sr=SR, n_fft=2048)
    low = np.log1p(100.0 * S[(freqs > 0) & (freqs <= 150.0)])
    flux = np.concatenate([[0.0], np.maximum(0.0, np.diff(low, axis=1)).sum(axis=0)])

    def peak(fr):
        lo, hi = max(0, fr - 2), min(len(flux), fr + 3)
        return float(flux[lo:hi].max()) if hi > lo else 0.0

    resids, kicks, inl, tot = [], [], 0, 0
    seg_len = len(y) / SR
    for s0 in np.arange(0.0, max(seg_len - SEGMENT_SN / 2, 0.0) + 1e-9, SEGMENT_SN):
        m = (times >= s0) & (times < s0 + SEGMENT_SN)
        tb, fb = times[m], beats[m]
        tot += len(tb)
        r, c = grid_fit(tb)
        inl += int(round(c * len(tb)))
        if np.isfinite(r):
            resids.append(r)
        if len(fb) >= 4:
            on = np.mean([peak(x) for x in fb])
            off = np.mean([peak(x) for x in ((fb[:-1] + fb[1:]) // 2)])
            lo_, hi_ = min(on, off), max(on, off)
            kicks.append(hi_ / lo_ if lo_ > 0 else 10.0)
    return {"sure": dur, "tempo_ham": tempo, "tempo": t, "vurus": int(len(beats)),
            "izgara_ms": float(np.median(resids)) if resids else float("inf"),
            "kapsama": inl / tot if tot else 0.0, "kick_orani": float(np.median(kicks)) if kicks else 0.0}


def audio_decision(f, r_max, k_min):
    """Ses kuralı (ön kayıt §3): 115 ≤ tempo ≤ 150, ızgara ortancası ≤ r_max ms, kapsama ≥ 0,8, kick oranı ≥ k_min."""
    return bool(115.0 <= f["tempo"] <= 150.0 and f["izgara_ms"] <= r_max and f["kapsama"] >= 0.8
                and f["kick_orani"] >= k_min)


if __name__ == "__main__":
    import json
    import sys
    import time

    for p in sys.argv[1:]:
        t0 = time.perf_counter()
        g = read_genres(p)
        f = audio_features(p)
        print(json.dumps({"dosya": p, **g, **f, "sn": round(time.perf_counter() - t0, 2)}, ensure_ascii=False))
