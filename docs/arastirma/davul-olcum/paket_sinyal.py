"""Davul paketi ön kaydı §2 P1'in girdisi: madmom'un ADTOF için okuduğu tek kanallı sinyal (ADTOF `mir.openMadmom`:
`SignalProcessor(num_channels=1, sample_rate=44100)`) ve madmom'un özellik matrisi (aynı zincir: 2048 çerçeve, 100
kare/sn, 12 bant/oktav 20–20 000 Hz, log10(1 + x)).

    python -I paket_sinyal.py <sesler.tsv> <çıktı klasörü>

Çıktı: `<parça>.s16` (int16 sinyal) ya da `<parça>.f32` (float32 sinyal; madmom kayan noktalı WAV'ı çevirmeden okur),
`<parça>.madmom.npy` (T × 84 float32) ve Rust aracının listesi `liste.tsv` (`davul_paket port`).
"""
import sys
from pathlib import Path

import numpy as np
from madmom.audio.filters import LogarithmicFilterbank
from madmom.audio.signal import FramedSignalProcessor, SignalProcessor
from madmom.audio.spectrogram import LogarithmicFilteredSpectrogramProcessor
from madmom.audio.stft import ShortTimeFourierTransformProcessor
from madmom.processors import SequentialProcessor


def main(tsv: Path, out: Path):
    out.mkdir(parents=True, exist_ok=True)
    sig = SignalProcessor(num_channels=1, sample_rate=44100)
    chain = SequentialProcessor((
        FramedSignalProcessor(frame_size=2048, fps=100),
        ShortTimeFourierTransformProcessor(),
        LogarithmicFilteredSpectrogramProcessor(num_channels=1, sample_rate=44100, filterbank=LogarithmicFilterbank,
                                                frame_size=2048, fps=100, num_bands=12, fmin=20, fmax=20000,
                                                norm_filters=True),
    ))
    rows = []
    for line in tsv.read_text().splitlines():
        if not line.strip():
            continue
        name, audio = line.split("\t")
        s = sig(audio)
        if s.dtype == np.int16:
            target = out / f"{name}.s16"
            np.asarray(s, dtype="<i2").tofile(target)
        elif s.dtype == np.float32:
            target = out / f"{name}.f32"
            np.asarray(s, dtype="<f4").tofile(target)
        else:
            raise SystemExit(f"{audio}: beklenmeyen tür {s.dtype}")
        assert s.ndim == 1, (audio, s.shape)
        np.save(out / f"{name}.madmom.npy", np.asarray(chain(s), dtype=np.float32))
        rows.append(f"{name}\t{target}\n")
        print(name, s.dtype, len(s))
    (out / "liste.tsv").write_text("".join(rows))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
