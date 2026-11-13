"""Ton paketinin mp3 ek denetimi: aynı mp3 dosyalarında madmom yolu (ffmpeg → int16 → numpy madmom aktarımı), ton v2
biçiminde jsonl. Kullanım: python -I paket_mp3.py <key_cnn.pkl> <giantsteps-madmom.jsonl> <mp3 klasörü> <çıktı.jsonl>"""
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import madmom_agirlik, madmom_cnn
import numpy as np
NAMES = ["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"]
layers = madmom_agirlik.load(sys.argv[1])
ref = {json.loads(l)["parca"]: json.loads(l) for l in open(sys.argv[2])}
with open(sys.argv[4], "w") as out:
    for mp3 in sorted(Path(sys.argv[3]).glob("*.mp3")):
        r = dict(ref[mp3.stem])
        p = madmom_cnn.probabilities(layers, mp3)
        t, m = madmom_cnn.to_key(int(np.argmax(p)))
        r["tahmin"] = {"tonik": t, "minor": m, "ad": f"{NAMES[t]} {'minor' if m else 'major'}"}
        r["olasilik"] = [round(float(v), 6) for v in p]
        r["guven"] = float(np.max(p))
        out.write(json.dumps(r) + "\n")
