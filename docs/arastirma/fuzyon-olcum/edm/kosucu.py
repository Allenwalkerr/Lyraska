"""EDM kapısı (ön kayıt ../ON-KAYIT-EDM-KAPI.md): parçaları indirir, tür etiketini ve ses özelliklerini çıkarır, sesi siler.

Kullanım:
  python -I kosucu.py liste <iş listesi.jsonl>
      FMAK (ton2 listesi; `sira mod 5 == 0` ayar), GS (604, ton v2 dosyaları), GSMTG (tohumlu 300, ayar)
  python -I kosucu.py kos <iş listesi.jsonl> <arşiv dizini.json> <iş klasörü> <çıktı klasörü> --isci K --no I
      sıra: GS, GSMTG, sonra FMAK `sira` sırasıyla; i. iş i mod K = I olan işçide. Biten parça atlanır.
"""
import argparse
import gzip
import hashlib
import json
import random
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "ton2"))
import ozellik  # noqa: E402

SEED = 20261211
V2 = HERE.parent.parent / "ton-olcum" / "v2" / "sonuclar"
JKU = {"gs": "https://www.cp.jku.at/datasets/giantsteps/backup/{}.LOFI.mp3",
       "gsmtg": "https://www.cp.jku.at/datasets/giantsteps/mtg_key_backup/{}.LOFI.mp3"}
MD5 = {"gs": "https://raw.githubusercontent.com/GiantSteps/giantsteps-key-dataset/master/md5/{}.LOFI.md5",
       "gsmtg": "https://raw.githubusercontent.com/GiantSteps/giantsteps-mtg-key-dataset/master/md5/{}.LOFI.md5"}
GSMTG_N = 300


def read_jsonl(p):
    op = gzip.open if str(p).endswith(".gz") else open
    with op(p, "rt", encoding="utf-8") as f:
        return [json.loads(x) for x in f if x.strip()]


def liste(a):
    jobs = []
    for r in read_jsonl(V2 / "giantsteps-madmom.jsonl"):
        jobs.append({"set": "gs", "parca": r["parca"], "bolum": "test", "beatport_turu": r["tur"]})
    ids = sorted(r["parca"] for r in read_jsonl(V2 / "mtg-madmom.jsonl"))
    random.Random(SEED).shuffle(ids)
    for p in ids[:GSMTG_N]:
        jobs.append({"set": "gsmtg", "parca": p, "bolum": "ayar"})
    fm = read_jsonl(HERE.parent / "ton2" / "sonuclar" / "fmak-liste.jsonl.gz")
    for r in sorted(fm, key=lambda r: r["sira"]):
        jobs.append({"set": "fmak", "parca": r["parca"], "kume": r["kume"], "sira": r["sira"],
                     "bolum": "ayar" if r["sira"] % 5 == 0 else "test", "electronic": "Electronic" in r["kokler"]})
    with open(a.out, "w", encoding="utf-8") as f:
        for j in jobs:
            f.write(json.dumps(j, ensure_ascii=False) + "\n")
    print(len(jobs), file=sys.stderr)


def curl(url, dst):
    subprocess.run(["curl", "-sS", "-L", "--fail", "--retry", "8", "--retry-all-errors", "-o", str(dst), url],
                   check=True)


def fetch_jku(kind, pid, dst):
    curl(JKU[kind].format(pid), dst)
    md5 = dst.with_suffix(".md5")
    curl(MD5[kind].format(pid), md5)
    want = md5.read_text().split()[0].strip().lower()
    data = dst.read_bytes()
    if hashlib.md5(data).hexdigest() != want:
        raise IOError("MD5 tutmadı")
    return hashlib.sha256(data).hexdigest(), len(data)


def kos(a):
    import fmak_kosucu  # ton2'nin indirme yolu (aralık isteği + CRC32)

    jobs = read_jsonl(a.liste)
    jobs = [j for i, j in enumerate(jobs) if i % a.isci == a.no]
    index = json.loads(Path(a.dizin).read_text())
    where = {stem: (arc, m) for arc, ms in index.items() for stem, m in ms.items()}
    out_dir = Path(a.cikti)
    out_dir.mkdir(parents=True, exist_ok=True)
    out_p = out_dir / f"ozellik.{a.no}.jsonl"
    done = set()  # bütün işçi dosyalarından (işçi sayısı koşu ortasında değişebilir)
    for q in out_dir.glob("ozellik.*.jsonl"):
        done |= {(r["set"], r["parca"]) for r in read_jsonl(q)}
    out = open(out_p, "a", encoding="utf-8")
    for j in jobs:
        if (j["set"], j["parca"]) in done:
            continue
        work = Path(a.is_) / f"{j['set']}-{j['parca']}"
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        mp3 = work / "ses.mp3"
        rec = dict(j)
        t0 = time.perf_counter()
        try:
            if j["set"] == "fmak":
                arc, m = where[j["parca"]]
                sha = fmak_kosucu.fetch(fmak_kosucu.ZENODO.format(arc + ".zip"), m, mp3)
                n = m["usize"]
            else:
                sha, n = fetch_jku(j["set"], j["parca"], mp3)
            rec.update({"sha256": sha, "bayt": n, "indirme_sn": round(time.perf_counter() - t0, 2)})
            t1 = time.perf_counter()
            rec.update(ozellik.read_genres(mp3))
            rec.update(ozellik.audio_features(mp3))
            rec["analiz_sn"] = round(time.perf_counter() - t1, 2)
        except Exception as e:  # düşen parça yazılır ve sayılır
            rec["hata"] = f"{type(e).__name__}: {e}"
        shutil.rmtree(work, ignore_errors=True)
        out.write(json.dumps(rec, ensure_ascii=False) + "\n")
        out.flush()


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("liste")
    p.add_argument("out")
    p = sub.add_parser("kos")
    for n in ("liste", "dizin", "is_", "cikti"):
        p.add_argument(n)
    p.add_argument("--isci", type=int, default=1)
    p.add_argument("--no", type=int, default=0)
    a = ap.parse_args()
    {"liste": liste, "kos": kos}[a.cmd](a)


if __name__ == "__main__":
    main()
