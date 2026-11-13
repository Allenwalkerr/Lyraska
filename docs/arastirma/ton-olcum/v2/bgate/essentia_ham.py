"""Tanı (ön kayıt ../BGATE-RUST.md): Essentia `MonoLoader(sampleRate=44100)`'ın çözdüğü örnekleri f32 dosyasına yazar.

`ton_olcum bgate-ham <klasör>` Rust aktarımını bu örneklerde çalıştırır; böylece aktarımın kendisi çözücüden ayrılır.
Kullanım: python -I essentia_ham.py <set: giantsteps|gtzan> <ses kökü> <çıktı klasörü> <parça kimliği>...
(gtzan kimliği "tür.no": ses kökü/<tür>/<tür>.<no>.wav). Ses dosyaları yalnızca yerel diskte kalır.
"""
import sys
from pathlib import Path

import essentia
import essentia.standard as es

essentia.log.infoActive = False
essentia.log.warningActive = False


def main():
    set_name, root, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    for track in sys.argv[4:]:
        if set_name == "gtzan":
            path = root / track.split(".")[0] / f"{track}.wav"
        else:
            path = root / f"{track}.LOFI.mp3"
        audio = es.MonoLoader(filename=str(path), sampleRate=44100)()
        audio.astype("<f4").tofile(out / f"{track}.f32")


if __name__ == "__main__":
    main()
