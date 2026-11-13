#!/bin/bash
# Hız geçişi (FUZYON-ON-KAYIT.md §5): Slakh testinin ilk 10 parçası tam uzunlukta, her aşama ayrı süreçte, sırayla,
# başka ağır iş yokken. Çıktı $VERI/olcum/hiz/ (parça başına süreler sure.jsonl, süreç başına zaman.jsonl).
set -euo pipefail
VERI=${VERI:-/home/user/veri}
BURASI=$(cd "$(dirname "$0")" && pwd)
UST=$BURASI/..
H=$VERI/olcum/hiz
PY=$VERI/py/bin/python
PYTF=$VERI/py-tf/bin/python
mkdir -p "$H"
head -10 "$VERI/olcum/slakh_test/sesler.tsv" | cut -f1 | while read -r t; do printf '%s\t%s\n' "$t" "$VERI/slakh/test/$t/mix.flac"; done > "$H/sesler.tsv"
Z() { "$PY" -I "$BURASI/zaman.py" "$1" "$H/zaman.jsonl" -- "${@:2}"; }
adtof() { (cd "$VERI/adtof-kod" && TF_USE_LEGACY_KERAS=True PYTHONPATH="$VERI/adtof-kod" Z "$1" "$PYTF" "$UST/adtof_resmi.py" "$2" "$3" "$H/sure.jsonl"); }
Z demucs "$PY" -I "$UST/adaylar.py" demucs "$H/sesler.tsv" "$H/demucs" "$H/sure.jsonl"
Z larsnet_demucs "$PY" -I "$BURASI/larsnet_kok.py" "$VERI/larsnet-kod" "$H/demucs" "$H/lk_demucs" "$H/sure.jsonl" kick,snare,hihat larsnet_demucs
Z larsnet_karisim "$PY" -I "$BURASI/larsnet_kok.py" "$VERI/larsnet-kod" "$H/sesler.tsv" "$H/lk_karisim" "$H/sure.jsonl" kick larsnet_karisim
adtof adtof_karisim "$H/sesler.tsv" "$H/C1"
adtof adtof_demucs "$H/demucs" "$H/C2"
for d in "$H/lk_demucs"/*/; do printf '%s\t%s\n' "$(basename "$d")" "$d/kick.wav"; done > "$H/lk_kick.tsv"
adtof adtof_lk "$H/lk_kick.tsv" "$H/F3"
Z fuzyon "$PYTF" -I "$BURASI/hiz_fuzyon.py" "$H" "$VERI/olcum/slakh_ayar/fuzyon-ayar.json" "$H/sure.jsonl"
