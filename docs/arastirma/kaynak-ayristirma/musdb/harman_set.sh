#!/bin/bash
# MUSDB18-HQ ikinci tur (ön kayıt: ON-KAYIT-2.md): şarkı başına çıkar → ortadan 30 sn kesit → HTDemucs (A), SCNet XL IHF
# (B), BS-RoFormer (C) → harmanlar D (A+B+C) ve D2 (B+C) → museval (sarki_olc.py) + global SDR → JSON → sesleri sil.
# Boru hattı: sonraki şarkı arka planda indirilir; şarkı N'nin ölçümü (beş museval, tek çekirdek) şarkı N+1'in
# ayırmasıyla üst üste biner (ilk iki şarkı sıralı akışla ölçüldü; değerler aynı, yalnızca süre değişir).
# Kaldığı yerden sürer. Ana çalıştırmanın başlangıç saati $S/baslangic dosyasında; 10 saat dolunca yeni şarkı
# başlatılmaz (ön kayıt §3). Disk 5 GB'ın altındaysa durur.
# Kullanım: CALISMA=<klasör> MSST=<msst klasörü> AGIRLIK=<ağırlık klasörü> harman_set.sh [en çok şarkı sayısı]
# Çalışma klasöründe: sarkilar.txt (bayt sırasıyla), venv-sep/; betikler bu dosyanın yanında.
set -u
S="${CALISMA:?}"; D="$(cd "$(dirname "$0")" && pwd)"
M=$S/musdb; URL="https://zenodo.org/api/records/3338373/files/musdb18hq.zip/content"
PY="$S/venv-sep/bin/python"
LIMIT=${1:-50}; BUDGET=36000
mkdir -p "$M/sonuc"
[ -s "$S/baslangic" ] || date +%s > "$S/baslangic"
T0=$(cat "$S/baslangic")
mapfile -t SONGS < "$S/sarkilar.txt"

fetch() {
  local T=$1
  [ -s "$M/test/$T/other.wav" ] && [ -s "$M/test/$T/.tamam" ] && return 0
  rm -rf "$M/test/$T"
  SSL_CERT_FILE=${SSL_CERT_FILE:-/root/.ccr/ca-bundle.crt} python3 -I "$D/uzak_zip.py" cikar "$URL" "test/$T/" "$M/test/$T" > /dev/null \
    && echo ok > "$M/test/$T/.tamam" || echo "indirme hatası: $T"
}

sep() {  # sep <ad> <çıktı> ...: ayırma süresini yazar
  local name=$1 out=$2; shift 2
  local r
  r=$(AYIR_IS=4 nice -n 19 "$PY" -I "$D/ayir_model.py" "$@" "$M/kesit/$T/mixture.wav" "$out" 2>/dev/null | tail -1)
  [ -n "$r" ] || { echo "ayırma hatası: $T $name"; return 1; }
  echo "$r" > "$out.sure"
}

score() {  # score <şarkı> <kesit json> <başlangıç saati>
  local T=$1 k=$2 t_song=$3
  local E=$M/est/$1 parts="{}" c bss g sure
  "$PY" -I "$D/harman_yardim.py" ortalama "$E/D" "$E/A" "$E/B" "$E/C"
  "$PY" -I "$D/harman_yardim.py" ortalama "$E/D2" "$E/B" "$E/C"
  for c in A B C D D2; do
    bss=$(nice -n 19 "$PY" -I "$D/sarki_olc.py" "$M/kesit/$T" "$E/$c" 2>/dev/null | tail -1)
    g=$("$PY" -I "$D/harman_yardim.py" gsdr "$M/kesit/$T" "$E/$c")
    sure=$(cat "$E/$c.sure" 2>/dev/null || echo '{}')
    parts=$(python3 -I -c 'import json,sys; p=json.loads(sys.argv[1]); p[sys.argv[2]]={"bss":json.loads(sys.argv[3]) if sys.argv[3] else None,"global_sdr":json.loads(sys.argv[4]),**json.loads(sys.argv[5])}; print(json.dumps(p))' \
      "$parts" "$c" "$bss" "$g" "$sure")
  done
  python3 -I -c 'import json,sys; print(json.dumps({"sarki": sys.argv[1], "kesit": json.loads(sys.argv[2]), "toplam_sn": int(sys.argv[3]), "es_zamanli": sys.argv[5] == "1", "adaylar": json.loads(sys.argv[4])}, ensure_ascii=False))' \
    "$T" "$k" "$(( $(date +%s) - t_song ))" "$parts" "${PIPE:-1}" > "$M/sonuc/$T.json"
  echo "bitti: $T ($(( $(date +%s) - t_song )) sn)"
  rm -rf "$E" "$M/kesit/$T"
}

todo=()
for T in "${SONGS[@]}"; do [ -s "$M/sonuc/$T.json" ] || todo+=("$T"); done
done_n=$(( ${#SONGS[@]} - ${#todo[@]} ))
[ ${#todo[@]} -eq 0 ] && exit 0
fetch "${todo[0]}"
scoring=""
for i in "${!todo[@]}"; do
  T=${todo[$i]}
  [ "$done_n" -ge "$LIMIT" ] && { echo "sınır: $LIMIT şarkı"; break; }
  [ $(( $(date +%s) - T0 )) -ge $BUDGET ] && { echo "süre doldu (10 saat): yeni şarkı başlatılmadı"; break; }
  avail=$(df --output=avail -k / | tail -1)
  [ "$avail" -lt 5242880 ] && { echo "disk 5 GB'ın altında: durdu"; break; }
  next=${todo[$((i + 1))]:-}
  fetching=""
  if [ -n "$next" ]; then fetch "$next" & fetching=$!; fi
  [ -s "$M/test/$T/.tamam" ] || fetch "$T"
  t_song=$(date +%s)
  E=$M/est/$T; rm -rf "$E" "$M/kesit/$T"
  if ! k=$("$PY" -I "$D/harman_yardim.py" kesit "$M/test/$T" "$M/kesit/$T"); then
    echo "kesit hatası: $T"; [ -n "$fetching" ] && wait "$fetching"; continue
  fi
  rm -rf "$M/test/$T"
  ok=1
  sep A "$E/A" htdemucs || ok=0
  sep B "$E/B" msst scnet "$AGIRLIK/config_musdb18_scnet_xl_more_wide_v5.yaml" \
    "$AGIRLIK/model_scnet_ep_36_sdr_10.0891.ckpt" "$MSST" || ok=0
  sep C "$E/C" msst bs_roformer "$AGIRLIK/config_bs_roformer_384_8_2_485100.yaml" \
    "$AGIRLIK/model_bs_roformer_ep_17_sdr_9.6568.ckpt" "$MSST" || ok=0
  if [ $ok = 1 ]; then
    [ -n "$scoring" ] && wait "$scoring"
    score "$T" "$k" "$t_song" & scoring=$!
    done_n=$((done_n + 1))
  else
    rm -rf "$E" "$M/kesit/$T"
  fi
  [ -n "$fetching" ] && wait "$fetching"
done
[ -n "$scoring" ] && wait "$scoring"
