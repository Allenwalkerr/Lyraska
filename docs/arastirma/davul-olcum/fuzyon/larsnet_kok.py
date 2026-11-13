"""LarsNet'i (resmî sınıf, varsayılan, α-Wiener yok) kök başına süre ölçerek çalıştırır (FUZYON-ON-KAYIT.md §4).

    python larsnet_kok.py <larsnet kodu> <girdi> <çıktı kökü> <sure.jsonl> <kökler, ör. kick,snare,hihat> <aşama adı>

<girdi>: sesler.tsv ya da Demucs çıktı kökü (<parça>/drums.wav). Yalnızca istenen köklerin U-Net'i çalışır (LarsNet'in
`separate`'i her kökü ayrı U-Net'le, birbirinden bağımsız hesaplar; α-Wiener kapalıyken bir kökün çıktısı ötekilere bağlı
değildir). Çıktı <çıktı kökü>/<parça>/<kök>.wav; süre kök başına `sure.jsonl`'e.
"""

import json
import os
import resource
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
        for d in sorted(p for p in source.iterdir() if p.is_dir() and not p.name.startswith("_")):  # _gecici: Demucs
            yield d.name, d / "drums.wav"


def main(code: Path, source: Path, out: Path, times: Path, stems, stage: str):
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
        if all((folder / f"{s}.wav").exists() for s in stems) or (folder / ".tamam").exists():
            continue  # .tamam: kökler yazıldı; zarfı çıkarılan snare / hi-hat diskten silinmiş olabilir
        x, sr = sf.read(str(audio), dtype="float32", always_2d=True)
        assert sr == model.sr, (audio, sr)
        x = torch.from_numpy(x.T.copy())
        if x.shape[0] == 1:
            x = x.repeat(2, 1)
        folder.mkdir(parents=True, exist_ok=True)
        for stem in stems:
            w, c = time.perf_counter(), time.process_time()
            with torch.no_grad():
                y, _ = model.models[stem](x)
            wall, cpu = time.perf_counter() - w, time.process_time() - c
            sf.write(str(folder / f"{stem}.wav"), y.squeeze(0).cpu().numpy().T, model.sr)
            with open(times, "a") as f:
                f.write(json.dumps({"asama": f"{stage}:{stem}", "parca": name, "ses": x.shape[1] / sr, "duvar": wall,
                                    "islem": cpu, "tepe_bellek_mb": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024}) + "\n")
        (folder / ".tamam").touch()


if __name__ == "__main__":
    if len(sys.argv) != 7:
        raise SystemExit(__doc__)
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve(),
         Path(sys.argv[4]).resolve(), sys.argv[5].split(","), sys.argv[6])
