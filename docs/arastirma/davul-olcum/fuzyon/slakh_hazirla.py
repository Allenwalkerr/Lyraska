"""Füzyon ölçümünün Slakh2100-redux setlerini hazırlar (ön kayıt FUZYON-ON-KAYIT.md §2.1; ses depoya girmez).

    python slakh_hazirla.py <slakh kökü> <instrumentsMapping.py> <çıktı: slakh_test> <çıktı: slakh_ayar>

<slakh kökü>/{test,validation}/TrackNNNNN/{mix.flac, metadata.yaml, MIDI/Sxx.mid}. Her parçadan tek kesit: [30, 90) sn
(parça 90 sn'den kısaysa son 60 sn). Etiket: davul kökünün MIDI'si (pretty_midi, hızı > 0 olan nota başları) → ADTOF'un
`SLAKH2100_MIDI[kit]` (bilinmeyen nota olduğu gibi geçer, ADTOF'un `removeIfUnknown=False`'u) → `MIDI_REDUCED_3`
(35 kick, 38 snare, 42 hi-hat; gerisi ölçülmez). Kesitte "seq" notası (tek notanın bir kalıp çaldığı, eşlemesi demet olan
nota) varsa parça dışlanır: vuruşların zamanı bilinmez. Aynı sınıfta, son tutulan etiketten 20 ms'den yakın etiket
birleştirilir (ilk tutulur; katmanlı notalar, ör. trampet + el çırpma; madmom'un `combine` değeri, ADTOF'unkiyle aynı). Değerlendirme penceresi kesitin [0,5; 59,5) sn'si (`pencere.txt`):
kesitin kesik kenarları bütün adaylarda aynı biçimde dışarıda kalır.

Çıktı kökü: `ref/<parça>.txt` (`zaman\tsinif`), `sesler.tsv` (`parça\tkesit.wav`), `katlar.tsv` (ayar setinde sırayla
A/B; yalnızca araç gereği), `pencere.txt`, `dislanan.tsv`, `kesit/<parça>.wav` (mono 44,1 kHz, 32 bit kayan nokta).
"""

import sys
from pathlib import Path

import numpy as np
import pretty_midi
import soundfile as sf
import yaml

START, LENGTH, EDGE = 30.0, 60.0, 0.5
MERGE = 0.02
TUNING_COUNT = 60
REDUCED_TO_CLASS = {35: "kick", 38: "snare", 42: "hihat"}


def load_mappings(path: Path):
    def update(a, b):  # adtof.config.update: A önceliklidir
        for k, v in b.items():
            if k not in a:
                a[k] = v
        return a

    ns = {"update": update}
    exec(path.read_text().replace("from adtof.config import update", ""), ns)  # yalnızca sözlük tanımları
    return ns["SLAKH2100_MIDI"], ns["MIDI_REDUCED_3"]


def track_events(track: Path, kits, reduced):
    meta = yaml.safe_load((track / "metadata.yaml").read_text())
    drums = [(s, v) for s, v in meta["stems"].items() if v.get("is_drum") and v.get("audio_rendered")]
    assert len(drums) == 1, (track, drums)
    stem, info = drums[0]
    kit = kits[info["plugin_name"]]
    midi = pretty_midi.PrettyMIDI(str(track / "MIDI" / f"{stem}.mid"))
    events, seq = [], []
    for inst in midi.instruments:
        for note in inst.notes:
            if note.velocity <= 0:
                continue
            gm = kit.get(note.pitch, note.pitch)
            if isinstance(gm, tuple):
                seq.append(note.start)
                continue
            red = reduced.get(gm)
            if red in REDUCED_TO_CLASS:
                events.append((note.start, REDUCED_TO_CLASS[red]))
    return events, seq, info["plugin_name"]


def prepare(tracks, out: Path, kits, reduced, limit=None):
    (out / "ref").mkdir(parents=True, exist_ok=True)
    (out / "kesit").mkdir(parents=True, exist_ok=True)
    sounds, folds, excluded, kept = [], [], [], 0
    for track in tracks:
        if limit is not None and kept >= limit:
            break
        info = sf.info(str(track / "mix.flac"))
        start = START if info.duration >= START + LENGTH else max(0.0, info.duration - LENGTH)
        events, seq, kit = track_events(track, kits, reduced)
        seq_in = [t for t in seq if start <= t < start + LENGTH]
        if seq_in:
            excluded.append(f"{track.name}\t{kit}\tseq notası {len(seq_in)}\n")
            continue
        x, sr = sf.read(str(track / "mix.flac"), dtype="float32", always_2d=True)
        assert sr == 44100, (track, sr)
        a = int(round(start * sr))
        clip = x[a : a + int(LENGTH * sr)].mean(axis=1)
        wav = (out / "kesit" / f"{track.name}.wav").resolve()
        sf.write(str(wav), clip, sr, subtype="FLOAT")
        ref, last = [], {}
        for t, c in sorted((t - start, c) for t, c in events if start + EDGE <= t < start + LENGTH - EDGE):
            if c in last and t - last[c] < MERGE:
                continue
            last[c] = t
            ref.append((t, c))
        (out / "ref" / f"{track.name}.txt").write_text("".join(f"{t:.6f}\t{c}\n" for t, c in ref))
        sounds.append(f"{track.name}\t{wav}\n")
        folds.append(f"{track.name}\t{'AB'[kept % 2]}\n")
        kept += 1
    (out / "sesler.tsv").write_text("".join(sounds))
    (out / "katlar.tsv").write_text("".join(folds))
    (out / "pencere.txt").write_text(f"{EDGE}\t{LENGTH - EDGE}\n")
    (out / "dislanan.tsv").write_text("".join(excluded))
    counts = {c: 0 for c in REDUCED_TO_CLASS.values()}
    for f in (out / "ref").glob("*.txt"):
        for line in f.read_text().splitlines():
            counts[line.split("\t")[1]] += 1
    print(out, kept, "parça,", len(excluded), "dışlandı,", counts)


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit(__doc__)
    root, mapping, test_out, tuning_out = map(Path, sys.argv[1:])
    kits, reduced = load_mappings(mapping)
    prepare(sorted((root / "test").glob("Track*")), test_out, kits, reduced)
    prepare(sorted((root / "validation").glob("Track*")), tuning_out, kits, reduced, limit=TUNING_COUNT)
