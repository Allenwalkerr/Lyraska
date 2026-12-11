"""libKeyFinder'ın Rust aktarımının eşdeğerlik ölçümü (ön kayıt: ../ON-KAYIT-KEYFINDER-RUST.md).

FMAK birincil kümesinin sabit tohumlu sırasından (`sira`) ilk parçalar: MP3 ton füzyonu 2'nin koşucusunun yöntemiyle
indirilir (`../ton2/fmak_kosucu.py`: HTTP aralık isteği, CRC32), `ffmpeg -f f32le` ile kendi hızında ve kanal sayısında
bir kez çözülür ve aynı örnekler (1) resmî C++ libKeyFinder sürücüsüne (`surucu.cpp`), (2) Rust aktarımına
(`ton_olcum keyfinder-ham`) verilir; ayrıca (3) aynı MP3 programın çözücüsüyle (`ton_olcum keyfinder`) ölçülür. Ses
işlenince silinir; depoya girmez.

Kullanım:
  python -I kosucu.py <liste.jsonl> <arşiv dizini.json> <fmak-birincil-ses.jsonl.gz> <surucu> <ton_olcum>
         <iş klasörü> <çıktı.jsonl> [--en-cok N] [--isci K]
"""
import argparse
import gzip
import json
import shutil
import subprocess
import sys
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "ton2"))
import fmak_kosucu  # noqa: E402  (indirme: aynı yöntem)


def cpp(driver, f32, channels, rate):
    out = subprocess.run([driver, str(f32), str(channels), str(rate)], check=True, stdout=subprocess.PIPE,
                         text=True).stdout.split()
    return {"key_t": int(out[0]), "cerceve": int(out[1]), "kroma": [float(x) for x in out[2:74]],
            "kosinus": [float(x) for x in out[74:98]], "sn": float(out[98])}


def rust(cmd):
    return json.loads(subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True).stdout)


def one(job):
    r, where, sha_ref, a = job
    parca = r["parca"]
    rec = {"parca": parca, "sira": r["sira"], "tur": "+".join(r["kokler"]), "etiket": r["etiket"]}
    work = Path(a.is_) / f"k{parca}"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    try:
        if parca not in where:
            raise IOError("arşivde yok")
        arc, m = where[parca]
        mp3 = work / f"{parca}.mp3"
        sha = fmak_kosucu.fetch(fmak_kosucu.ZENODO.format(arc + ".zip"), m, mp3)
        rec["sha256"] = sha
        rec["sha_tutar"] = sha_ref.get(parca) == sha
        probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                                "stream=sample_rate,channels", "-of", "json", str(mp3)], check=True,
                               stdout=subprocess.PIPE, text=True).stdout
        st = json.loads(probe)["streams"][0]
        rate, channels = int(st["sample_rate"]), int(st["channels"])
        f32 = work / f"{parca}.f32"
        with open(f32, "wb") as out:
            subprocess.run(["ffmpeg", "-v", "quiet", "-i", str(mp3), "-f", "f32le", "pipe:1"], check=True,
                           stdout=out)
        rec["hiz"], rec["kanal"] = rate, channels
        rec["ornek"] = f32.stat().st_size // 4 // channels
        rec["cpp"] = cpp(a.surucu, f32, channels, rate)
        rec["rust_ham"] = rust([a.ton_olcum, "keyfinder-ham", str(f32), str(rate), str(channels), parca])
        rec["rust_cozucu"] = rust([a.ton_olcum, "keyfinder", str(mp3), parca])
    except Exception as e:  # yazılır, ölçümden düşer ve sayılır
        rec["hata"] = f"{type(e).__name__}: {e}"
    shutil.rmtree(work, ignore_errors=True)
    return rec


def main():
    ap = argparse.ArgumentParser()
    for n in ("liste", "dizin", "ses", "surucu", "ton_olcum", "is_", "cikti"):
        ap.add_argument(n)
    ap.add_argument("--en-cok", type=int, default=200)
    ap.add_argument("--isci", type=int, default=3)
    a = ap.parse_args()
    rows = [json.loads(x) for x in open(a.liste, encoding="utf-8") if x.strip()]
    rows = sorted([r for r in rows if r["kume"] == "birincil"], key=lambda r: r["sira"])[: a.en_cok]
    index = json.loads(Path(a.dizin).read_text())
    where = {stem: (arc, m) for arc, ms in index.items() for stem, m in ms.items()}
    sha_ref = {}
    for x in gzip.open(a.ses, "rt", encoding="utf-8"):
        x = json.loads(x)
        if "sha256" in x:
            sha_ref[x["parca"]] = x["sha256"]
    done = set()
    out = Path(a.cikti)
    if out.exists():
        done = {json.loads(x)["parca"] for x in open(out, encoding="utf-8") if x.strip()}
    todo = [r for r in rows if r["parca"] not in done]
    t0 = time.time()
    with open(out, "a", encoding="utf-8") as f, ProcessPoolExecutor(a.isci) as pool:
        jobs = [(r, {r["parca"]: where[r["parca"]]} if r["parca"] in where else {}, sha_ref, a) for r in todo]
        for i, rec in enumerate(pool.map(one, jobs)):
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            print(i + 1, len(todo), rec["parca"], rec.get("hata", ""), f"{time.time() - t0:.0f} sn",
                  file=sys.stderr)


if __name__ == "__main__":
    main()
