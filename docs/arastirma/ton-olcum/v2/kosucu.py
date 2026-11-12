"""Ton v2 adaylarını bir sette çalıştırır ve `ton_olcum degerlendir`'in okuduğu jsonl'u yazar.

Etiketler ve türler Lyraska'nın aynı setteki sonuç dosyasından (`ton_olcum cikar`) alınır: aynı parçalar, aynı
etiketler. Puan mir_eval 0.8.2 ile yazılır (`puan`); `gosterilen` = `tahmin` (adayların "gösterme" eşiği yok).
Dosyada olan parça atlanır (kaldığı yerden sürer). Tek iş parçacığı; `analiz_sn` çözme dahil.

Kullanım:
  python -I kosucu.py <aday> <set> <lyraska.jsonl> <ses kökü> <çıktı.jsonl> [--model key_cnn.pkl]
  aday: madmom | essentia-bgate | keyfinder | essentia-edmm | essentia-edma
  set: giantsteps | mtg (ses kökü/<id>.LOFI.mp3) | gtzan (ses kökü/<tür>/<parça>.wav)
"""
import argparse
import json
import os
import sys
import time
from pathlib import Path

os.environ.setdefault("OMP_NUM_THREADS", "1")
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")

import mir_eval.key  # noqa: E402
import numpy as np  # noqa: E402

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
ESSENTIA_NOTES = {"C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3, "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7,
                  "G#": 8, "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11}


def name(tonic, minor):
    return f"{NAMES[tonic]} {'minor' if minor else 'major'}"


def camelot(tonic, minor):
    # ton_olcum.rs `camelot_number` ile aynı: minör, göreli majörünün sayısını alır; Do majör 8B
    major = (tonic + (3 if minor else 0)) % 12
    return f"{(7 * major + 7) % 12 + 1}{'A' if minor else 'B'}"


def key_json(tonic, minor):
    return {"tonik": tonic, "minor": minor, "ad": name(tonic, minor), "camelot": camelot(tonic, minor)}


def audio_path(set_name, root, rec):
    if set_name == "gtzan":
        return Path(root) / rec["tur"] / f"{rec['parca']}.wav"
    return Path(root) / f"{rec['parca']}.LOFI.mp3"


def make_estimator(aday, model):
    if aday == "madmom":
        import madmom_agirlik
        import madmom_cnn
        layers = madmom_agirlik.load(model)

        def run(path):
            p = madmom_cnn.probabilities(layers, path)
            i = int(np.argmax(p))
            return madmom_cnn.to_key(i), float(p[i]), {"olasilik": [round(float(v), 6) for v in p]}
        return run
    if aday == "keyfinder":
        import subprocess

        import keyfinder_port

        def run(path):
            # libKeyFinder dosyanın kendi örnekleme hızıyla çalışır (Mixxx de öyle verir); mono = kanal ortalaması
            raw = subprocess.run(["ffmpeg", "-v", "quiet", "-i", str(path), "-f", "f32le", "-ac", "1", "pipe:1"],
                                 check=True, stdout=subprocess.PIPE).stdout
            probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                                    "stream=sample_rate", "-of", "csv=p=0", str(path)], check=True,
                                   stdout=subprocess.PIPE, text=True).stdout
            # bazı mp3'lerde ffprobe "44100," yazar (boş ikinci alan): ilk sayı alınır
            rate = int(probe.replace(",", " ").split()[0])
            x = np.frombuffer(raw, dtype="<f4").astype(float)
            key, sc = keyfinder_port.key_of_audio(x, rate)
            top = np.sort(sc)[::-1]
            return key, float(top[0] - top[1]), {"kosinus": round(float(top[0]), 6)}
        return run
    if aday.startswith("essentia-"):
        import essentia
        import essentia.standard as es
        essentia.log.infoActive = False
        essentia.log.warningActive = False
        extractor = es.KeyExtractor(profileType=aday.split("-", 1)[1])

        def run(path):
            audio = es.MonoLoader(filename=str(path), sampleRate=44100)()
            k, scale, strength = extractor(audio)
            return (ESSENTIA_NOTES[k], scale == "minor"), float(strength), {}
        return run
    raise SystemExit(f"bilinmeyen aday {aday}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("aday")
    ap.add_argument("set")
    ap.add_argument("lyraska")
    ap.add_argument("kok")
    ap.add_argument("cikti")
    ap.add_argument("--model")
    a = ap.parse_args()
    labels = [json.loads(l) for l in open(a.lyraska, encoding="utf-8") if l.strip()]
    labels = [r for r in labels if "hata" not in r]
    done = set()
    if Path(a.cikti).exists():
        done = {json.loads(l)["parca"] for l in open(a.cikti, encoding="utf-8") if l.strip()}
    run = make_estimator(a.aday, a.model)
    with open(a.cikti, "a", encoding="utf-8") as out:
        for rec in labels:
            if rec["parca"] in done:
                continue
            base = {"set": rec["set"], "parca": rec["parca"], "tur": rec["tur"], "etiket": rec["etiket"],
                    "aday": a.aday}
            t = time.perf_counter()
            try:
                key, conf, extra = run(audio_path(a.set, a.kok, rec))
            except Exception as e:  # açılamayan parça kaydedilir, ölçümden düşer ve sayılır
                base["hata"] = f"{type(e).__name__}: {e}"
                out.write(json.dumps(base, ensure_ascii=False) + "\n")
                continue
            ref = name(rec["etiket"]["tonik"], rec["etiket"]["minor"])
            est = "X" if key is None else name(*key)
            score = mir_eval.key.weighted_score(ref, est)
            base.update({
                "tahmin": None if key is None else key_json(*key),
                "gosterilen": None if key is None else key_json(*key),
                "guven": conf,
                "puan": score,
                "puan_gosterilen": score,
                "analiz_sn": time.perf_counter() - t,
                **extra,
            })
            out.write(json.dumps(base, ensure_ascii=False) + "\n")
            out.flush()


if __name__ == "__main__":
    main()
