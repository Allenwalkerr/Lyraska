"""ADTOF Frame_RNN (`adtofAll_0`) resmî kodla (Keras/TensorFlow + madmom; ön kayıt §4, C1/C2).

    TF_USE_LEGACY_KERAS=True PYTHONPATH=<ADTOF kodu> python adtof_resmi.py <girdi> <aday klasörü> <sure.jsonl>

<girdi>: sesler.tsv ya da Demucs çıktı kökü (<parça>/drums.wav). Resmî `predictFolder`'ın döngüsü parça parça
(`Model.predict` + `PeakPicking`, yayımlanan eşikler `hparams["peakThreshold"]`); çıktılar
`<aday>/vurus/<parça>.txt` (BD 35 → kick, SD 38 → snare, HH 42 → hihat) ve modelin çıktısı `<aday>/etkinlik/<parça>.npy`
(100 kare/sn; bilgi amaçlı eşik ayarı için). `tf_keras` gerekir: depo `tf.keras.optimizers.legacy` kullanıyor.
"""

import json
import os
import sys
import time
from pathlib import Path

PITCH_TO_CLASS = {35: "kick", 38: "snare", 42: "hihat"}


def tracks_from(source: Path):
    if source.is_file():
        for line in source.read_text().splitlines():
            if line.strip():
                name, path = line.split("\t")
                yield name, Path(path)
    else:
        for d in sorted(p for p in source.iterdir() if p.is_dir() and not p.name.startswith("_")):  # _gecici: Demucs
            yield d.name, d / "drums.wav"


def main(source: Path, out: Path, times: Path):
    import numpy as np
    import soundfile as sf
    from adtof.io.textReader import TextReader  # noqa: F401  (resmî paketin yüklendiğini denetler)
    from adtof.model.dataLoader import DataLoader
    from adtof.model.model import Model
    from adtof.model.peakPicking import PeakPicking

    model, hparams = Model.modelFactory(modelName="Frame_RNN", scenario="adtofAll", fold=0)
    assert model.weightLoadedFlag, "ağırlık yüklenmedi"
    pp = PeakPicking()
    pp.setParameters(**hparams)
    labels = hparams["labels"]
    (out / "vurus").mkdir(parents=True, exist_ok=True)
    (out / "etkinlik").mkdir(parents=True, exist_ok=True)
    for name, audio in tracks_from(source):
        target = out / "vurus" / f"{name}.txt"
        if target.exists():
            continue
        w, c = time.perf_counter(), time.process_time()
        dl = DataLoader(str(audio), crossValidation=False)
        tracks = list(dl.getGen(training=False, **hparams)())
        assert len(tracks) == 1, (audio, len(tracks))
        y = model.predict(tracks[0], **hparams)
        found = pp.predict([y], **hparams)[0]
        wall, cpu = time.perf_counter() - w, time.process_time() - c
        np.save(out / "etkinlik" / f"{name}.npy", y)
        lines = []
        for pitch, onsets in found.items():
            if int(pitch) in PITCH_TO_CLASS:
                lines += [(float(t), PITCH_TO_CLASS[int(pitch)]) for t in onsets]
        lines.sort()
        target.write_text("".join(f"{t!r}\t{k}\n" for t, k in lines))
        with open(times, "a") as f:
            f.write(json.dumps({"asama": "adtof", "parca": name, "ses": sf.info(str(audio)).duration,
                                "duvar": wall, "islem": cpu, "etiketler": [int(l) for l in labels]}) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    os.chdir(Path(__import__("adtof").__file__).parent)  # config.CHECKPOINT_DIR göreli: "models"
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve())
