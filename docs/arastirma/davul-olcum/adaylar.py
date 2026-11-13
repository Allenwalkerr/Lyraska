"""Davul karnesinin model adaylarını resmî kodlarıyla çalıştırır (ön kayıt §4; ses ve ağırlık depoya girmez).

    python adaylar.py demucs  <sesler.tsv> <çıktı kökü> <sure.jsonl>
        HTDemucs (`demucs` paketi, `-n htdemucs --two-stems drums`, her parçadan önce torch.manual_seed(0)) →
        <çıktı kökü>/<parça>/drums.wav
    python adaylar.py spleeter <sesler.tsv> <çıktı kökü> <sure.jsonl>
        Spleeter 4stems (resmî `spleeter` paketi, Python 3.11 ortamı) → <çıktı kökü>/<parça>/drums.wav
    python adaylar.py larsnet <larsnet kod klasörü> <girdi> <çıktı kökü> <sure.jsonl>
        <girdi>: sesler.tsv (yalnız davul sesi) ya da Demucs çıktı kökü (<parça>/drums.wav). Resmî LarsNet sınıfı,
        varsayılan (α-Wiener yok); beş kökün hepsi hesaplanır, kick, snare, hihat yazılır → <çıktı kökü>/<parça>/{kick,snare,hihat}.wav

Süre: duvar saati ve işlem süresi (bütün iş parçacıkları), sesin süresiyle birlikte `sure.jsonl`'e satır satır.
"""

import json
import shutil
import os
import sys
import time
from pathlib import Path


def tracks_from(source: Path):
    if source.is_file():
        for line in source.read_text().splitlines():
            if line.strip():
                name, path = line.split("\t")
                yield name, Path(path)
    else:
        for d in sorted(p for p in source.iterdir() if p.is_dir()):
            yield d.name, d / "drums.wav"


def log(path: Path, record):
    with open(path, "a") as f:
        f.write(json.dumps(record) + "\n")


def run_demucs(sounds: Path, out: Path, times: Path):
    import soundfile as sf
    import torch
    import demucs.separate

    torch.set_num_threads(4)
    out.mkdir(parents=True, exist_ok=True)
    for name, audio in tracks_from(sounds):
        target = out / name / "drums.wav"
        if target.exists():
            continue
        torch.manual_seed(0)
        w, c = time.perf_counter(), time.process_time()
        demucs.separate.main([
            "-n", "htdemucs", "--two-stems", "drums", "-o", str(out / "_gecici"),
            "--filename", "{track}/{stem}.{ext}", str(audio),
        ])
        wall, cpu = time.perf_counter() - w, time.process_time() - c
        produced = out / "_gecici" / "htdemucs" / audio.stem / "drums.wav"
        target.parent.mkdir(parents=True, exist_ok=True)
        os.replace(produced, target)
        shutil.rmtree(produced.parent)  # no_drums.wav (disk)
        log(times, {"asama": "demucs", "parca": name, "ses": sf.info(str(audio)).duration, "duvar": wall, "islem": cpu})


def run_spleeter(sounds: Path, out: Path, times: Path):
    import soundfile as sf
    from spleeter.separator import Separator

    separator = Separator("spleeter:4stems")
    out.mkdir(parents=True, exist_ok=True)
    for name, audio in tracks_from(sounds):
        target = out / name / "drums.wav"
        if target.exists():
            continue
        x, sr = sf.read(str(audio), dtype="float32", always_2d=True)
        assert sr == 44100, (audio, sr)
        w, c = time.perf_counter(), time.process_time()
        stems = separator.separate(x)
        wall, cpu = time.perf_counter() - w, time.process_time() - c
        target.parent.mkdir(parents=True, exist_ok=True)
        sf.write(str(target), stems["drums"], sr)
        log(times, {"asama": "spleeter", "parca": name, "ses": len(x) / sr, "duvar": wall, "islem": cpu})


def run_larsnet(code: Path, source: Path, out: Path, times: Path):
    import soundfile as sf
    import torch

    torch.set_num_threads(4)
    sys.path.insert(0, str(code))
    cwd = os.getcwd()
    os.chdir(code)  # config.yaml'daki ağırlık yolları göreli
    from larsnet import LarsNet

    model = LarsNet(wiener_filter=False, device="cpu", config="config.yaml")
    os.chdir(cwd)
    for name, audio in tracks_from(source):
        folder = out / name
        if (folder / "hihat.wav").exists():
            continue
        x, sr = sf.read(str(audio), dtype="float32", always_2d=True)
        assert sr == model.sr, (audio, sr)
        x = torch.from_numpy(x.T.copy())
        if x.shape[0] == 1:
            x = x.repeat(2, 1)
        w, c = time.perf_counter(), time.process_time()
        stems = model(x)
        wall, cpu = time.perf_counter() - w, time.process_time() - c
        folder.mkdir(parents=True, exist_ok=True)
        for stem, wave in stems.items():
            if stem in ("kick", "snare", "hihat"):  # toms ve cymbals ölçülmez (disk)
                sf.write(str(folder / f"{stem}.wav"), wave.cpu().numpy().T, model.sr)
        log(times, {"asama": "larsnet", "parca": name, "ses": x.shape[1] / sr, "duvar": wall, "islem": cpu})


if __name__ == "__main__":
    if sys.argv[1] == "demucs":
        run_demucs(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    elif sys.argv[1] == "spleeter":
        run_spleeter(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    elif sys.argv[1] == "larsnet":
        run_larsnet(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]), Path(sys.argv[5]))
    else:
        raise SystemExit(__doc__)
