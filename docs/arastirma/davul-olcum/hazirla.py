"""Davul karnesinin setlerini hazırlar (ön kayıt §2; ses depoya girmez).

Her set için bir kök klasör: `ref/<parça>.txt` (satır: `zaman\tkick|snare|hihat`), `sesler.tsv` (`parça\tses yolu`) ve
MDB'de `katlar.tsv` (`parça\tA|B`, MIREX 2017 bölmesi).

    python hazirla.py mdb  "<MDB Drums klasörü>" <kök_tam_karisim> <kök_yalniz_davul>
    python hazirla.py enst <enst_drums_public> <kök> <toplam seslerin klasörü>
"""

import sys
from pathlib import Path

# MIREX 2017 davul transkripsiyonu bölmesi (MDBDrums deposundaki MIREX2017.md; "Zepplin" yazımı dosyada "Zeppelin").
MIREX_TRAIN = [
    "80sRock", "BebopJazz", "Britpop", "CoolJazz", "Disco", "FunkJazz", "FusionJazz", "Reggae", "Rock",
    "Rockabilly", "Shadows", "Zeppelin",
]
MIREX_TEST = [
    "Beatles", "Country1", "FreeJazz", "Gospel", "Grunge", "Hendrix", "LatinJazz", "ModalJazz", "Punk",
    "SpeedMetal", "SwingJazz",
]
MDB_CLASSES = {"KD": "kick", "SD": "snare", "HH": "hihat"}
# ADTOF instrumentsMapping.py: ENST_MIDI + MIDI_REDUCED_3.
ENST_CLASSES = {
    "bd": "kick",
    "sd": "snare", "sd-": "snare", "rs": "snare", "cs": "snare",
    "chh": "hihat", "ohh": "hihat",
}


def write_ref(path: Path, events):
    path.parent.mkdir(parents=True, exist_ok=True)
    events = sorted(events)
    path.write_text("".join(f"{t:.6f}\t{c}\n" for t, c in events))


def mdb(src: Path, out_full: Path, out_drum: Path):
    assert len(MIREX_TRAIN) + len(MIREX_TEST) == 23
    for out, folder, suffix in ((out_full, "full_mix", "MIX"), (out_drum, "drum_only", "Drum")):
        out.mkdir(parents=True, exist_ok=True)
        sounds, folds = [], []
        for name in MIREX_TRAIN + MIREX_TEST:
            track = f"MusicDelta_{name}"
            audio = src / "audio" / folder / f"{track}_{suffix}.wav"
            ann = src / "annotations" / "class" / f"{track}_class.txt"
            assert audio.exists(), audio
            events = []
            for line in ann.read_text().splitlines():
                parts = line.split()
                if len(parts) >= 2 and parts[1] in MDB_CLASSES:
                    events.append((float(parts[0]), MDB_CLASSES[parts[1]]))
            write_ref(out / "ref" / f"{track}.txt", events)
            sounds.append(f"{track}\t{audio}\n")
            folds.append(f"{track}\t{'A' if name in MIREX_TRAIN else 'B'}\n")
        (out / "sesler.tsv").write_text("".join(sounds))
        (out / "katlar.tsv").write_text("".join(folds))
        print(out, len(sounds), "parça")


def enst(src: Path, out: Path, mix_dir: Path):
    import numpy as np
    import soundfile as sf

    out.mkdir(parents=True, exist_ok=True)
    mix_dir.mkdir(parents=True, exist_ok=True)
    sounds = []
    for drummer in sorted(src.glob("drummer_*")):
        for wet in sorted((drummer / "audio" / "wet_mix").glob("*.wav")):
            if "minus-one" not in wet.name:
                continue
            acc = drummer / "audio" / "accompaniment" / wet.name
            ann = drummer / "annotation" / (wet.stem + ".txt")
            assert acc.exists() and ann.exists(), wet
            track = f"{drummer.name}_{wet.stem}".replace("'", "")
            a, ra = sf.read(wet, dtype="float64", always_2d=True)
            b, rb = sf.read(acc, dtype="float64", always_2d=True)
            assert ra == rb == 44100, (wet, ra, rb)
            # Kanal sayısı farklıysa mono olan iki kanala çoğaltılır; uzunluk uzun olana sıfırla tamamlanır.
            ch = max(a.shape[1], b.shape[1])
            a = np.repeat(a, ch // a.shape[1], axis=1)
            b = np.repeat(b, ch // b.shape[1], axis=1)
            n = max(len(a), len(b))
            mix = np.zeros((n, ch))
            mix[: len(a)] += a  # kazanç 1 (ön kayıt §2.2)
            mix[: len(b)] += b
            dst = (mix_dir / f"{track}.wav").resolve()
            sf.write(dst, mix.astype(np.float32), 44100, subtype="FLOAT")
            events = []
            for line in ann.read_text().splitlines():
                parts = line.split()
                if len(parts) >= 2 and parts[1] in ENST_CLASSES:
                    events.append((float(parts[0]), ENST_CLASSES[parts[1]]))
            write_ref(out / "ref" / f"{track}.txt", events)
            sounds.append(f"{track}\t{dst}\n")
    (out / "sesler.tsv").write_text("".join(sounds))
    print(out, len(sounds), "parça")


if __name__ == "__main__":
    if sys.argv[1] == "mdb":
        mdb(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    elif sys.argv[1] == "enst":
        enst(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    else:
        raise SystemExit(__doc__)
