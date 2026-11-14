"""Yapı karnesi: SongFormBench'in 300 sesini indirir ve her birini LFS SHA-256'sıyla denetler (sabit commit).

Kullanım: python ses_indir.py <hedef klasör>   (ör. D:\\Lyraska-calisma\\yapi-olcum\\ses)
Sesler telifli şarkılardır: yalnızca ölçüm için, depoya girmez. Bitmiş ve doğru dosya yeniden indirilmez.
"""
import hashlib
import json
import os
import sys
import urllib.request

REV = "acd574ecbf666be535b0d051b71936f6ec9956ec"
BENCH_SHA256 = "a58ee6409152dab54a8bf160665b366944c1e139b2be269165862f0b75668bce"
BASE = "https://huggingface.co/datasets/ASLP-lab/SongFormBench"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fetch_verified(url, out, want, download=urllib.request.urlretrieve, tries=4):
    """Dosya yoksa ya da SHA-256'sı tutmazsa en çok `tries` kez indirir; her indirmeden sonra denetler."""
    if os.path.exists(out) and sha256(out) == want:
        return True
    for _ in range(tries):
        try:
            download(url, out)
        except OSError as e:
            print("indirme hatası:", url, e, file=sys.stderr)
            continue
        if os.path.exists(out) and sha256(out) == want:
            return True
    return False


def verify_bench(path):
    if sha256(path) != BENCH_SHA256:
        sys.exit(f"{path}: SHA-256 tutmuyor (beklenen {BENCH_SHA256})")


def check_complete(lfs, rows):
    """Hugging Face ağaç listesi her sesi kapsamalı (sayfalanırsa eksik kalabilir)."""
    missing = [r["audio_path"] for r in rows if r["audio_path"] not in lfs]
    if missing:
        sys.exit(f"LFS listesinde {len(missing)} ses yok (ör. {missing[0]}); liste sayfalanmış olabilir")


def list_lfs():
    lfs = {}
    for sub in ("HarmonixSet", "CN"):
        url = f"{BASE.replace('/datasets/', '/api/datasets/')}/tree/{REV}/data/audios/{sub}"
        while url:
            with urllib.request.urlopen(url) as r:
                for x in json.load(r):
                    lfs[x["path"]] = x["lfs"]["oid"]
                link = r.headers.get("Link", "")
            url = next(
                (p.split(";")[0].strip(" <>") for p in link.split(",") if 'rel="next"' in p),
                None,
            )
    return lfs


def main():
    root = sys.argv[1]
    os.makedirs(root, exist_ok=True)
    bench = os.path.join(root, "SongFormBench.jsonl")
    if not os.path.exists(bench) or sha256(bench) != BENCH_SHA256:
        urllib.request.urlretrieve(f"{BASE}/resolve/{REV}/data/SongFormBench.jsonl", bench)
    verify_bench(bench)
    rows = [json.loads(line) for line in open(bench, encoding="utf-8") if line.strip()]
    lfs = list_lfs()
    check_complete(lfs, rows)
    bad = 0
    for r in rows:
        rel = r["audio_path"]
        out = os.path.join(root, *rel.split("/"))
        os.makedirs(os.path.dirname(out), exist_ok=True)
        if not fetch_verified(f"{BASE}/resolve/{REV}/{rel}", out, lfs[rel]):
            bad += 1
            print("indirilemedi:", rel, file=sys.stderr)
    print(f"ses tamam: {len(rows) - bad} / {len(rows)}")
    if bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
