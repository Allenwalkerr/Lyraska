"""Ton füzyonu 2 (FMAK): üç ton yöntemini (A madmom, B Essentia bgate, C libKeyFinder) FMAK parçalarında çalıştırır.

Ön kayıt: ../ON-KAYIT-TON-2.md. Yöntemler ton v2'nin koşucusundan (`../../ton-olcum/v2/kosucu.py`
`make_estimator`) aynen alınır: aynı çözme, aynı hesap. Sesler Zenodo'daki FMAK arşivlerinden (kayıt 10719860)
yalnız gereken üye, HTTP aralık isteğiyle indirilir; CRC32 denetlenir, SHA-256 yazılır, parça işlenince silinir.
Ses ve model depoya girmez.

Kullanım:
  python -I fmak_kosucu.py liste <tracks.csv> <genres.csv> <fma_keys_metadata.csv> <fmakv2.csv> <liste.jsonl>
  python -I fmak_kosucu.py dizin <arşiv dizini.json>          (on arşivin üye tablosu; yalnız merkezi dizin okunur)
  python -I fmak_kosucu.py kos <liste.jsonl> <set> <arşiv dizini.json> <iş klasörü> <çıktı klasörü>
        --model key_cnn.pkl --isci K --no I [--en-cok N]   (I. işçi, K işçiden: sıradaki konumu i için i mod K = I)
"""
import argparse
import ast
import csv
import hashlib
import json
import random
import shutil
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
V2 = HERE.parent.parent / "ton-olcum" / "v2"
SEED = 20261211
ZENODO = "https://zenodo.org/records/10719860/files/{}?download=1"
ARCHIVES = ["000-019", "020-039", "040-049", "050-059", "060-069", "070-079", "080-089", "090-099", "100-109",
            "110-124"]
NOTES = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7, "G#": 8,
         "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def parse_key(text):
    tonic, mode = text.split()
    minor = {"major": False, "minor": True}[mode.lower()]
    t = NOTES[tonic]
    return {"tonik": t, "minor": minor, "ad": f"{NAMES[t]} {'minor' if minor else 'major'}"}


def curl_range(url, start, end):
    out = subprocess.run(["curl", "-sS", "-L", "--fail", "--retry", "8", "--retry-all-errors", "-r",
                          f"{start}-{end}", url], check=True, stdout=subprocess.PIPE).stdout
    if len(out) != end - start + 1:
        raise IOError(f"kısa okuma {len(out)} / {end - start + 1}")
    return out


def size_of(url):
    h = subprocess.run(["curl", "-sS", "-L", "-I", "--retry", "8", url], check=True, stdout=subprocess.PIPE,
                       text=True).stdout
    return int([x for x in h.lower().splitlines() if x.startswith("content-length")][-1].split(":")[1])


# ---------------------------------------------------------------- liste (sonuçtan bağımsız; ön kayıt §2)


def liste(a):
    r = csv.reader(open(a.tracks, encoding="utf-8"))
    h1, h2, _ = next(r), next(r), next(r)
    cols = {f"{x}.{y}": i for i, (x, y) in enumerate(zip(h1, h2))}
    g = {int(x["genre_id"]): x for x in csv.DictReader(open(a.genres, encoding="utf-8"))}
    title = {k: v["title"] for k, v in g.items()}
    v1 = {int(x["track_id"]): x["key_and_mode"] for x in csv.DictReader(open(a.v1, encoding="utf-8"))}
    v2 = {int(x["track_id"]): x["key_and_mode"] for x in csv.DictReader(open(a.v2, encoding="utf-8"))}
    assert set(v1) == set(v2)
    meta = {}
    for row in r:
        tid = int(row[0])
        if tid in v1:
            ga = ast.literal_eval(row[cols["track.genres_all"]])
            roots = sorted({title[int(g[x]["top_level"])] for x in ga})
            meta[tid] = {"kokler": roots, "lisans": row[cols["track.license"]],
                         "sure": float(row[cols["track.duration"]])}
    assert len(meta) == len(v1)
    ids = sorted(v1)
    order = ids[:]
    random.Random(SEED).shuffle(order)
    rank = {t: i for i, t in enumerate(order)}
    with open(a.out, "w", encoding="utf-8") as out:
        for t in ids:
            roots = meta[t]["kokler"]
            if not roots:
                kume = "turu-yok"
            elif "Electronic" in roots:
                kume = "elektronik"
            else:
                kume = "birincil"
            rec = {"parca": f"{t:06d}", "kume": kume, "sira": rank[t], "kokler": roots,
                   "etiket": parse_key(v1[t]), "etiket_v2": parse_key(v2[t]), **{k: meta[t][k] for k in
                                                                                 ("lisans", "sure")}}
            out.write(json.dumps(rec, ensure_ascii=False) + "\n")


# ---------------------------------------------------------------- arşiv dizini


def central_directory(url):
    size = size_of(url)
    tail = curl_range(url, max(0, size - 65_536 - 22), size - 1)
    i = tail.rfind(b"PK\x05\x06")
    if i < 0:
        raise IOError("merkezi dizin sonu yok")
    n, cd_size, cd_off = struct.unpack("<HII", tail[i + 10: i + 20])
    if cd_off == 0xFFFFFFFF or n == 0xFFFF or cd_size == 0xFFFFFFFF:  # ZIP64
        j = tail.rfind(b"PK\x06\x07")
        (z64_off,) = struct.unpack("<Q", tail[j + 8: j + 16])
        z = curl_range(url, z64_off, z64_off + 55)
        assert z[:4] == b"PK\x06\x06"
        n, cd_size, cd_off = struct.unpack("<QQQ", z[32:56])
    cd = curl_range(url, cd_off, cd_off + cd_size - 1)
    members, p = {}, 0
    for _ in range(n):
        assert cd[p: p + 4] == b"PK\x01\x02"
        (method, crc, csize, usize, nlen, xlen, clen) = struct.unpack("<HxxxxIIIHHH", cd[p + 10: p + 34])
        (loff,) = struct.unpack("<I", cd[p + 42: p + 46])
        name = cd[p + 46: p + 46 + nlen].decode("utf-8")
        extra = cd[p + 46 + nlen: p + 46 + nlen + xlen]
        q = 0
        while q + 4 <= len(extra):  # ZIP64 ek alanı
            hid, hlen = struct.unpack("<HH", extra[q: q + 4])
            if hid == 1:
                vals = list(struct.unpack("<" + "Q" * (hlen // 8), extra[q + 4: q + 4 + hlen]))
                if usize == 0xFFFFFFFF:
                    usize = vals.pop(0)
                if csize == 0xFFFFFFFF:
                    csize = vals.pop(0)
                if loff == 0xFFFFFFFF:
                    loff = vals.pop(0)
            q += 4 + hlen
        p += 46 + nlen + xlen + clen
        if name.endswith(".mp3"):
            members[Path(name).stem] = {"ad": name, "yontem": method, "crc": crc, "csize": csize, "usize": usize,
                                        "loff": loff}
    return members


def dizin(a):
    out = {}
    for arc in ARCHIVES:
        out[arc] = central_directory(ZENODO.format(arc + ".zip"))
        print(arc, len(out[arc]), file=sys.stderr)
    Path(a.out).write_text(json.dumps(out))


def fetch(url, m, dst):
    head = curl_range(url, m["loff"], m["loff"] + 29)
    assert head[:4] == b"PK\x03\x04"
    nlen, xlen = struct.unpack("<HH", head[26:30])
    start = m["loff"] + 30 + nlen + xlen
    data = curl_range(url, start, start + m["csize"] - 1) if m["csize"] else b""
    if m["yontem"] == 8:
        data = zlib.decompressobj(-15).decompress(data)
    elif m["yontem"] != 0:
        raise IOError(f"sıkıştırma {m['yontem']}")
    if len(data) != m["usize"] or zlib.crc32(data) != m["crc"]:
        raise IOError("CRC ya da boyut tutmadı")
    dst.write_bytes(data)
    return hashlib.sha256(data).hexdigest()


# ---------------------------------------------------------------- koşu


def kos(a):
    sys.path.insert(0, str(V2))
    import kosucu  # noqa: E402  (ton v2'nin koşucusu: aynı tahmin ediciler)
    import mir_eval.key  # noqa: E402

    rows = [json.loads(x) for x in open(a.liste, encoding="utf-8") if x.strip()]
    rows = sorted([r for r in rows if r["kume"] == a.set], key=lambda r: r["sira"])
    if a.en_cok:
        rows = rows[: a.en_cok]
    rows = [r for i, r in enumerate(rows) if i % a.isci == a.no]
    index = json.loads(Path(a.dizin).read_text())
    where = {stem: (arc, m) for arc, ms in index.items() for stem, m in ms.items()}
    est = {k: kosucu.make_estimator(k, a.model) for k in ("madmom", "essentia-bgate", "keyfinder")}
    outdir = Path(a.cikti)
    outdir.mkdir(parents=True, exist_ok=True)
    files = {k: outdir / f"fmak-{a.set}-{k}.{a.no}.jsonl" for k in est}
    files["ses"] = outdir / f"fmak-{a.set}-ses.{a.no}.jsonl"
    done = set()
    if files["ses"].exists():
        done = {json.loads(x)["parca"] for x in open(files["ses"], encoding="utf-8") if x.strip()}
    outs = {k: open(p, "a", encoding="utf-8") for k, p in files.items()}
    for r in rows:
        if r["parca"] in done:
            continue
        work = Path(a.is_) / f"p{r['parca']}"
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True)
        mp3 = work / f"{r['parca']}.mp3"
        rec = {"set": f"fmak-{a.set}", "parca": r["parca"], "tur": "+".join(r["kokler"]), "etiket": r["etiket"]}
        t0 = time.perf_counter()
        try:
            if r["parca"] not in where:
                raise IOError("arşivde yok")
            arc, m = where[r["parca"]]
            sha = fetch(ZENODO.format(arc + ".zip"), m, mp3)
            ses = {**rec, "arsiv": arc, "sha256": sha, "bayt": m["usize"], "indirme_sn": time.perf_counter() - t0}
        except Exception as e:  # indirilemeyen parça yazılır, ölçümden düşer ve sayılır
            ses = {**rec, "hata": f"{type(e).__name__}: {e}"}
        if "hata" not in ses:
            ref = r["etiket"]["ad"]
            for k, run in est.items():
                base = {**rec, "aday": k}
                t = time.perf_counter()
                try:
                    key, conf, extra = run(mp3)
                    estn = "X" if key is None else kosucu.name(*key)
                    base.update({"tahmin": None if key is None else kosucu.key_json(*key), "guven": conf,
                                 "puan": mir_eval.key.weighted_score(ref, estn),
                                 "analiz_sn": time.perf_counter() - t, **extra})
                except Exception as e:
                    base["hata"] = f"{type(e).__name__}: {e}"
                outs[k].write(json.dumps(base, ensure_ascii=False) + "\n")
                outs[k].flush()
        shutil.rmtree(work, ignore_errors=True)
        outs["ses"].write(json.dumps(ses, ensure_ascii=False) + "\n")
        outs["ses"].flush()


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("liste")
    for n in ("tracks", "genres", "v1", "v2", "out"):
        p.add_argument(n)
    p = sub.add_parser("dizin")
    p.add_argument("out")
    p = sub.add_parser("kos")
    for n in ("liste", "set", "dizin", "is_", "cikti"):
        p.add_argument(n)
    p.add_argument("--model", required=True)
    p.add_argument("--isci", type=int, default=1)
    p.add_argument("--no", type=int, default=0)
    p.add_argument("--en-cok", type=int, default=0, help="sıradaki ilk N parça (0 = hepsi)")
    a = ap.parse_args()
    {"liste": liste, "dizin": dizin, "kos": kos}[a.cmd](a)


if __name__ == "__main__":
    main()
