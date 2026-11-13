#!/bin/bash
# Davul karnesinin bütün akışı (ön kayıt ON-KAYIT.md). Ses, kökler ve ağırlıklar $VERI altında; depoya girmez.
# Ağır işler sırayla çalışır (aynı anda değil). Her adım kaldığı yerden sürer.
#
#   VERI=/home/user/veri bash calistir.sh
#
# Gerekenler: $VERI/py (torch, demucs, mir_eval, soundfile), $VERI/py-tf (tensorflow, tf_keras, madmom, ADTOF'un
# bağımlılıkları), $VERI/larsnet-kod (ağırlıklar pretrained_larsnet_models/), $VERI/adtof-kod, Lyraska'nın
# `cargo build --release --example davul_olcum` çıktısı.
set -euo pipefail
VERI=${VERI:-/home/user/veri}
BURASI=$(cd "$(dirname "$0")" && pwd)
B=${DAVUL_OLCUM:-$BURASI/../../../src-tauri/target/release/examples/davul_olcum}
O=$VERI/olcum
K=$VERI/kok
SURE=$O/sure.jsonl
PY=$VERI/py/bin/python
PYTF=$VERI/py-tf/bin/python

zarf() { # <sesler.tsv> <set> <A0 kodu> <A1 kodu>
  mkdir -p "$O/$2/aday/$3/zarf" "$O/$2/aday/$4/zarf"
  while IFS=$'\t' read -r id f; do
    [ -f "$O/$2/aday/$4/zarf/$id.json" ] || "$B" zarf "$f" "$O/$2/aday/$3/zarf/$id.json" "$O/$2/aday/$4/zarf/$id.json"
  done < "$1"
}
kok_zarf() { # <LarsNet kökü> <set> <kod>
  mkdir -p "$O/$2/aday/$3/zarf"
  for d in "$1"/*/; do
    id=$(basename "$d")
    [ -f "$O/$2/aday/$3/zarf/$id.json" ] || "$B" kok-zarf "$d/kick.wav" "$d/snare.wav" "$d/hihat.wav" "$O/$2/aday/$3/zarf/$id.json"
  done
}
listele() { # <demucs kökü> → sesler.tsv biçimi
  for d in "$1"/*/; do [ -f "$d/drums.wav" ] && printf '%s\t%s\n' "$(basename "$d")" "$d/drums.wav"; done
}
adtof() { # <girdi> <aday klasörü>
  (cd "$VERI/adtof-kod" && TF_USE_LEGACY_KERAS=True PYTHONPATH="$VERI/adtof-kod" "$PYTF" "$BURASI/adtof_resmi.py" "$1" "$2" "$SURE")
}

# 1. Setler.
[ -d "$O/mdb_full/ref" ] || "$PY" -I "$BURASI/hazirla.py" mdb "$VERI/MDBDrums/MDB Drums" "$O/mdb_full" "$O/mdb_drum"
[ -d "$O/enst/ref" ] || "$PY" -I "$BURASI/hazirla.py" enst "$VERI/enst/acik/enst_drums_public" "$O/enst" "$VERI/enst/toplam"

# 2. A0, A1: Lyraska'nın kendi yolu (karışım ve yalnız davul).
for s in mdb_full mdb_drum enst; do zarf "$O/$s/sesler.tsv" "$s" A0 A1; done

# 3. HTDemucs davul kökü (B1, B2, C2'nin girişi).
"$PY" -I "$BURASI/adaylar.py" demucs "$O/mdb_full/sesler.tsv" "$K/mdb_full_demucs" "$SURE"
"$PY" -I "$BURASI/adaylar.py" demucs "$O/enst/sesler.tsv" "$K/enst_demucs" "$SURE"

# 4. B1: davul kökünde Lyraska HPSS (aynı kod). B1b: kökte HPSS'siz bantlar (bilgi).
for s in mdb_full enst; do zarf <(listele "$K/${s}_demucs") "$s" B1b B1; done

# 5. B2: davul kökü → LarsNet → kök enerjileri. Yalnız davulda LarsNet doğrudan (Demucs'suz).
"$PY" -I "$BURASI/adaylar.py" larsnet "$VERI/larsnet-kod" "$K/mdb_full_demucs" "$K/mdb_full_larsnet" "$SURE"
"$PY" -I "$BURASI/adaylar.py" larsnet "$VERI/larsnet-kod" "$K/enst_demucs" "$K/enst_larsnet" "$SURE"
"$PY" -I "$BURASI/adaylar.py" larsnet "$VERI/larsnet-kod" "$O/mdb_drum/sesler.tsv" "$K/mdb_drum_larsnet" "$SURE"
kok_zarf "$K/mdb_full_larsnet" mdb_full B2
kok_zarf "$K/enst_larsnet" enst B2
kok_zarf "$K/mdb_drum_larsnet" mdb_drum B2

# 5b. S1: Spleeter 4stems davul kökünde Lyraska HPSS (koşullu aday; Python 3.11 ortamı).
"$VERI/py-sp/bin/python" -I "$BURASI/adaylar.py" spleeter "$O/mdb_full/sesler.tsv" "$K/mdb_full_spleeter" "$SURE"
"$VERI/py-sp/bin/python" -I "$BURASI/adaylar.py" spleeter "$O/enst/sesler.tsv" "$K/enst_spleeter" "$SURE"
for s in mdb_full enst; do zarf <(listele "$K/${s}_spleeter") "$s" S1b S1; done

# 6. C1: ADTOF karışımda (ve yalnız davulda); C2: ADTOF Demucs davul kökünde.
adtof "$O/mdb_full/sesler.tsv" "$O/mdb_full/aday/C1"
adtof "$O/enst/sesler.tsv" "$O/enst/aday/C1"
adtof "$O/mdb_drum/sesler.tsv" "$O/mdb_drum/aday/C1"
adtof "$K/mdb_full_demucs" "$O/mdb_full/aday/C2"
adtof "$K/enst_demucs" "$O/enst/aday/C2"
# C1k: katlarla ayarlanmış ADTOF eşiği (bilgi).
"$VERI/py-tf/bin/python" -I "$BURASI/adtof_esik.py" "$O/mdb_full" C1 C1k
# C1h: ön kaydın yanlış okuduğu hi-hat eşiği 0,32 (bilgi).
"$VERI/py-tf/bin/python" -I "$BURASI/adtof_esik.py" "$O/mdb_full" C1 C1h --sabit kick=0.22,snare=0.24,hihat=0.32

# 7. Değerlendirme ve mir_eval denetimi.
"$B" degerlendir "$O/mdb_full" | tee "$O/mdb_full/tablo.md"
"$B" degerlendir "$O/mdb_drum" | tee "$O/mdb_drum/tablo.md"
"$B" degerlendir "$O/enst" --ayar-kaynagi "$O/mdb_full" | tee "$O/enst/tablo.md"
"$PY" -I "$BURASI/mireval_denetim.py" "$O/mdb_full" "$O/mdb_drum" "$O/enst"
