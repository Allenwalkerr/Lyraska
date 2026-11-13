"""Etiket denetimi için resmî Slakh davul kökünden (`TrackNNNNN/davul.flac`) test kesitlerinin aynısını keser.

    python kesit_kes.py <slakh_test/sesler.tsv> <slakh/test> <çıktı kökü>

Kesit başı `slakh_hazirla.py`'deki kuralla kökün süresinden yeniden hesaplanır (Slakh'ta kök ve karışım aynı uzunlukta;
karışım doğrulamadan sonra disk için silindi). Hizanın sağlaması: kök kesiti ile karışım kesitinin (`<parça>` sesler.tsv'de)
ilintisi gecikme 0'da, ±0,5 sn içindeki 10 ms adımlı gecikmelerin hepsinden yüksek olmalı; tutmayan parça yazılır.
"""

import sys
from pathlib import Path

import numpy as np
import soundfile as sf

START, LENGTH = 30.0, 60.0

sounds, root, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
lines = []
for line in sounds.read_text().splitlines():
    name, mix_clip = line.split("\t")
    x, sr = sf.read(str(root / name / "davul.flac"), dtype="float32", always_2d=True)
    assert sr == 44100, (name, sr)
    duration = len(x) / sr
    start = START if duration >= START + LENGTH else max(0.0, duration - LENGTH)
    a = int(round(start * sr))
    clip = x[a : a + int(LENGTH * sr)].mean(axis=1)
    m, _ = sf.read(mix_clip, dtype="float32")
    n = min(len(m), len(clip)) - 2 * 22050
    corr = {lag: float(np.dot(clip[22050 : 22050 + n], m[22050 + lag : 22050 + lag + n])) for lag in range(-22050, 22051, 441)}
    if max(corr, key=corr.get) != 0:
        print("HİZA TUTMUYOR", name, max(corr, key=corr.get))
    wav = (out / "kesit" / f"{name}.wav").resolve()
    sf.write(str(wav), clip, sr, subtype="FLOAT")
    lines.append(f"{name}\t{wav}\n")
(out / "sesler.tsv").write_text("".join(lines))
print(out, len(lines), "kesit")
