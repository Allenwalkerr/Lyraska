#!/bin/bash
# Davul füzyonu ölçümünün bütün akışı (ön kayıt ../FUZYON-ON-KAYIT.md). Ses, kökler ve ağırlıklar $VERI altında;
# depoya girmez. Ağır işler sırayla çalışır. Her adım kaldığı yerden sürer.
#
#   VERI=/home/user/veri bash calistir.sh
#
# Gerekenler: $VERI/py (torch, demucs, mir_eval, soundfile, pretty_midi), $VERI/py-tf (tensorflow, tf_keras, madmom),
# $VERI/larsnet-kod (ağırlıklar pretrained_larsnet_models/), $VERI/adtof-kod, `slakh_hazirla.py` ve `../hazirla.py mdb`
# ile hazırlanmış $VERI/olcum/{slakh_ayar,slakh_test,mdb_full}, `cargo build --release --example davul_olcum`.
set -euo pipefail
VERI=${VERI:-/home/user/veri}
BURASI=$(cd "$(dirname "$0")" && pwd)
UST=$BURASI/..
B=${DAVUL_OLCUM:-$UST/../../../src-tauri/target/release/examples/davul_olcum}
O=$VERI/olcum
K=$VERI/kok
SURE=$O/sure-fuzyon.jsonl
PY=$VERI/py/bin/python
PYTF=$VERI/py-tf/bin/python
AILE=C1:kick,B2:kick,F1:kick,F2:kick,F3:kick,F4:kick,F5:kick,C1:snare,C1:hihat
# Demucs'un MUSDB18 eğitiminde görmediği 11 MDB parçası (SONUC.md §3.6).
GORULMEYEN="BebopJazz CoolJazz FreeJazz FunkJazz FusionJazz LatinJazz ModalJazz SwingJazz Shadows SpeedMetal Zeppelin"

adtof() { # <girdi> <aday klasörü>
  (cd "$VERI/adtof-kod" && TF_USE_LEGACY_KERAS=True PYTHONPATH="$VERI/adtof-kod" "$PYTF" "$UST/adtof_resmi.py" "$1" "$2" "$SURE")
}
kok_zarf() { # <LarsNet kökü> <set> <kod>
  mkdir -p "$O/$2/aday/$3/zarf"
  for d in "$1"/*/; do
    id=$(basename "$d")
    [ -f "$O/$2/aday/$3/zarf/$id.json" ] || "$B" kok-zarf "$d/kick.wav" "$d/snare.wav" "$d/hihat.wav" "$O/$2/aday/$3/zarf/$id.json"
  done
}
kick_listesi() { for d in "$1"/*/; do printf '%s\t%s\n' "$(basename "$d")" "$d/kick.wav"; done; }

modeller() { # <set>
  local S=$1
  "$PY" -I "$UST/adaylar.py" demucs "$O/$S/sesler.tsv" "$K/${S}_demucs" "$SURE"
  "$PY" -I "$BURASI/larsnet_kok.py" "$VERI/larsnet-kod" "$K/${S}_demucs" "$O/$S/kok/lk_demucs" "$SURE" kick,snare,hihat larsnet_demucs
  "$PY" -I "$BURASI/larsnet_kok.py" "$VERI/larsnet-kod" "$O/$S/sesler.tsv" "$O/$S/kok/lk_karisim" "$SURE" kick,snare,hihat larsnet_karisim
  kok_zarf "$O/$S/kok/lk_demucs" "$S" B2
  kok_zarf "$O/$S/kok/lk_karisim" "$S" B3
  # Disk: zarfı çıkarılan snare / hi-hat kökleri silinir (füzyon yalnızca kick kökünü kullanır).
  rm -f "$O/$S"/kok/lk_*/*/snare.wav "$O/$S"/kok/lk_*/*/hihat.wav
  adtof "$O/$S/sesler.tsv" "$O/$S/aday/C1"
  adtof "$K/${S}_demucs" "$O/$S/aday/C2"
  kick_listesi "$O/$S/kok/lk_demucs" > "$O/$S/lk_kick.tsv"
  adtof "$O/$S/lk_kick.tsv" "$O/$S/aday/_adtof_lk"
}

# 1. Modeller (ayar seti, test seti, MDB).
for S in slakh_ayar slakh_test mdb_full; do modeller "$S"; done

# 2. Ayar: yalnızca Slakh validation'dan 60 parça. B2, B3: ortak seçici (ayar-tum.json); füzyonlar: fuzyon.py.
"$B" degerlendir "$O/slakh_ayar" > "$O/slakh_ayar/tablo.md"
"$PYTF" -I "$BURASI/fuzyon.py" ayarla "$O/slakh_ayar" "$O/slakh_ayar/fuzyon-ayar.json"

# 3. Ölçüm: Slakh test (birincil), MDB 23 ve Demucs'un görmediği 11 (ikincil). Ayar değiştirilmeden taşınır.
for S in slakh_test mdb_full; do
  "$PYTF" -I "$BURASI/fuzyon.py" uygula "$O/$S" "$O/slakh_ayar/fuzyon-ayar.json"
  "$B" degerlendir "$O/$S" --ayar-kaynagi "$O/slakh_ayar" > /dev/null   # B2'nin tahminleri (F1 için)
  "$PYTF" -I "$BURASI/fuzyon.py" secim "$O/$S"
  "$B" degerlendir "$O/$S" --ayar-kaynagi "$O/slakh_ayar" --referans C2 --aile "$AILE" | tee "$O/$S/tablo.md"
done
A=$O/mdb_full_11
rm -rf "$A" && mkdir -p "$A/ref" && ln -s "$O/mdb_full/aday" "$A/aday"
for n in $GORULMEYEN; do ln -s "$O/mdb_full/ref/MusicDelta_$n.txt" "$A/ref/"; done
# Bu alt kümede B2, B3 zarfları yeniden seçilir: ayar yine Slakh'tan (aynı ayar, aynı tahmin).
"$B" degerlendir "$A" --ayar-kaynagi "$O/slakh_ayar" --referans C2 --aile "$AILE" | tee "$A/tablo.md"

# 4. Etiket denetimi: ADTOF resmî Slakh davul kökünün aynı kesitinde (yayımlanan eşikler).
D=$O/slakh_davul
if [ ! -f "$D/sesler.tsv" ]; then
  mkdir -p "$D/kesit" && cp -r "$O/slakh_test/ref" "$O/slakh_test/pencere.txt" "$D/"
  "$PY" -I "$BURASI/kesit_kes.py" "$O/slakh_test/sesler.tsv" "$VERI/slakh/test" "$D"
fi
adtof "$D/sesler.tsv" "$D/aday/C1"
"$B" degerlendir "$D" > "$D/tablo.md"

# 5. mir_eval denetimi (Rust'ın sayımları ↔ mir_eval 0.8.2).
"$PY" -I "$UST/mireval_denetim.py" "$O/slakh_test" "$O/mdb_full"
