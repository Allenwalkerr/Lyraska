"""Yapı karnesi: SongFormBench'in 300 sesini indirir ve her birini LFS SHA-256'sıyla denetler (sabit commit).

Kullanım: python ses_indir.py <hedef klasör>   (ör. D:\\Lyraska-calisma\\yapi-karnesi\\ses)
Sesler telifli şarkılardır: yalnızca ölçüm için, depoya girmez. Bitmiş ve doğru dosya yeniden indirilmez.
"""
import hashlib
import json
import os
import sys
import urllib.request

REV = "acd574ecbf666be535b0d051b71936f6ec9956ec"
BASE = "https://huggingface.co/datasets/ASLP-lab/SongFormBench"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def main():
    root = sys.argv[1]
    bench = os.path.join(root, "SongFormBench.jsonl")
    if not os.path.exists(bench):
        urllib.request.urlretrieve(f"{BASE}/resolve/{REV}/data/SongFormBench.jsonl", bench)
    lfs = {}
    for sub in ("HarmonixSet", "CN"):
        with urllib.request.urlopen(f"{BASE.replace('/datasets/', '/api/datasets/')}/tree/{REV}/data/audios/{sub}") as r:
            for x in json.load(r):
                lfs[x["path"]] = x["lfs"]["oid"]
    bad = 0
    for line in open(bench, encoding="utf-8"):
        rel = json.loads(line)["audio_path"]
        out = os.path.join(root, *rel.split("/"))
        os.makedirs(os.path.dirname(out), exist_ok=True)
        for _ in range(4):
            if os.path.exists(out) and sha256(out) == lfs[rel]:
                break
            urllib.request.urlretrieve(f"{BASE}/resolve/{REV}/{rel}", out)
        else:
            bad += 1
            print("indirilemedi:", rel, file=sys.stderr)
    print(f"ses tamam: {len(lfs) - bad} / {len(lfs)}")


if __name__ == "__main__":
    main()
