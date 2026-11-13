#!/usr/bin/env bash
# Yapı karnesi: All-In-One'ı `sira.txt`'in k. diliminde (konum mod n = k) çalıştırır, sonucu düzenli push eder.
# Kullanım (depo kökünden, a1_kur.sh'tan sonra): docs/arastirma/yapi-olcum/a1_calistir.sh <iş klasörü> <k> <n> <dal>
# Bütçe: 12 saat duvar saati (ön kayıt §9; kesintiden sonra kalan saniye BUTCE ile); bitmiş şarkılar kalır.
set -euo pipefail
W=${1:?}; K=${2:?}; N=${3:?}; BRANCH=${4:?}
D=$(cd "$(dirname "$0")" && pwd)
OUT="$D/sonuclar/allinone-$K.jsonl"
mkdir -p "$D/sonuclar" "$W/ses"
awk -v k="$K" -v n="$N" '(NR-1) % n == k' "$D/sira.txt" > "$W/dilim.txt"
# Dilimdeki şarkıların sesi (LFS SHA-256 denetimli).
python3 - "$W" <<'PY'
import hashlib, json, subprocess, sys, urllib.request, os
w = sys.argv[1]
want = set(l.strip() for l in open(f"{w}/dilim.txt") if l.strip())
api = "https://huggingface.co/api/datasets/ASLP-lab/SongFormBench/tree/acd574ecbf666be535b0d051b71936f6ec9956ec/data/audios/"
lfs = {}
for sub in ("HarmonixSet", "CN"):
    for x in json.load(urllib.request.urlopen(api + sub)):
        lfs[x["path"]] = x["lfs"]["oid"]
for line in open(f"{w}/SongFormBench.jsonl"):
    r = json.loads(line)
    if r["id"] not in want:
        continue
    out = os.path.join(w, "ses", r["audio_path"])
    os.makedirs(os.path.dirname(out), exist_ok=True)
    for _ in range(4):
        if os.path.exists(out) and hashlib.sha256(open(out, "rb").read()).hexdigest() == lfs[r["audio_path"]]:
            break
        subprocess.run(["curl", "-sSfL", "--retry", "4", "-o", out,
            "https://huggingface.co/datasets/ASLP-lab/SongFormBench/resolve/acd574ecbf666be535b0d051b71936f6ec9956ec/" + r["audio_path"]])
    else:
        sys.exit(f"ses indirilemedi: {r['id']}")
print("ses tamam", len(want))
PY
export OMP_NUM_THREADS=4 MKL_NUM_THREADS=4 PYTHONPATH="$D"
timeout "${BUTCE:-43200}" "$W/a1/bin/python" -W ignore "$D/allinone_olc.py" "$W/SongFormBench.jsonl" "$W/ses" "$W/dilim.txt" \
  "$W/metadata.csv" "$W/is" "$OUT" > "$W/allinone.log" 2>&1 &
RUN=$!
push() {
  git add "$OUT" && git commit -q -m "Yapı karnesi: All-In-One sonuçları ($K/$N dilimi, $(wc -l < "$OUT") kayıt)" || true
  for i in 1 2 3 4; do git push -q -u origin "HEAD:refs/heads/$BRANCH" && break; sleep $((i * 5)); done
}
while kill -0 "$RUN" 2>/dev/null; do
  sleep 1200
  [ -f "$OUT" ] && push
done
wait "$RUN" || echo "çalıştırma bitti (çıkış $?)"
push
echo "BİTTİ: $(wc -l < "$OUT") kayıt"
