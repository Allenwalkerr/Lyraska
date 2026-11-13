"""Etiket denetimi için resmî Slakh davul kökünden (`TrackNNNNN/davul.flac`) test kesitlerinin aynısını keser.

    python kesit_kes.py <slakh_test/sesler.tsv> <slakh/test> <çıktı kökü>

Kesit başı `slakh_hazirla.py`'deki kuralla yeniden hesaplanır (karışımın süresinden; kök ile karışım aynı uzunlukta olmalı).
"""

import sys
from pathlib import Path

import soundfile as sf

START, LENGTH = 30.0, 60.0

sounds, root, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
lines = []
for line in sounds.read_text().splitlines():
    name = line.split("\t")[0]
    mix, stem = sf.info(str(root / name / "mix.flac")), root / name / "davul.flac"
    x, sr = sf.read(str(stem), dtype="float32", always_2d=True)
    assert sr == 44100 and abs(len(x) / sr - mix.duration) < 0.05, (name, len(x) / sr, mix.duration)
    start = START if mix.duration >= START + LENGTH else max(0.0, mix.duration - LENGTH)
    a = int(round(start * sr))
    wav = (out / "kesit" / f"{name}.wav").resolve()
    sf.write(str(wav), x[a : a + int(LENGTH * sr)].mean(axis=1), sr, subtype="FLOAT")
    lines.append(f"{name}\t{wav}\n")
(out / "sesler.tsv").write_text("".join(lines))
print(out, len(lines), "kesit")
