# Kullanım: python slakh_indir.py <çıktı kökü> test,validation
"""Slakh2100-redux test ve validation: metadata.yaml + davul kökünün MIDI'si (aashishbishow kopyası) ve mix.flac
(DreamyWanderer kopyası). Yalnızca davullu parçaların karışımı indirilir."""
import json, sys, os, urllib.request, time
from pathlib import Path
import yaml
OUT = Path(sys.argv[1]); SPLITS = sys.argv[2].split(",")
MID = "aashishbishow/slakh2100_midi_only_redux"; MIX = "DreamyWanderer/Slakh2100-FLAC-Redux-Reduced"
def api(repo, path):
    with urllib.request.urlopen(f"https://huggingface.co/api/datasets/{repo}/tree/main/{path}") as r:
        return json.load(r)
def get(repo, path, dest):
    if dest.exists(): return
    dest.parent.mkdir(parents=True, exist_ok=True)
    for k in range(6):
        try:
            urllib.request.urlretrieve(f"https://huggingface.co/datasets/{repo}/resolve/main/{path}", dest.with_suffix(".part"))
            os.replace(dest.with_suffix(".part"), dest); return
        except Exception as e:
            print("yeniden", path, e); time.sleep(3 * (k + 1))
    raise SystemExit("indirilemedi " + path)
for split in SPLITS:
    tracks = sorted(x["path"].split("/")[-1] for x in api(MID, split) if x["type"] == "directory")
    mixes = sorted(x["path"].split("/")[-1] for x in api(MIX, f"data/{split}") if x["type"] == "directory")
    n = 0
    for t in tracks:
        get(MID, f"{split}/{t}/metadata.yaml", OUT / split / t / "metadata.yaml")
        m = yaml.safe_load((OUT / split / t / "metadata.yaml").read_text())
        drums = [s for s, v in m["stems"].items() if v.get("is_drum") and v.get("audio_rendered")]
        for s in drums:
            get(MID, f"{split}/{t}/MIDI/{s}.mid", OUT / split / t / "MIDI" / f"{s}.mid")
        if drums and t in mixes:
            get(MIX, f"data/{split}/{t}/mix.flac", OUT / split / t / "mix.flac"); n += 1
    print(split, len(tracks), "parça,", len(mixes), "karışım,", n, "davullu karışım")
