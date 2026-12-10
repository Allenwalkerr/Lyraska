"""harman_set.sh'nin küçük adımları (ön kayıt: ON-KAYIT-2.md).

  kesit <tam şarkı klasörü> <kesit klasörü>      ortadan 30 sn: başlangıç n//2 − 661 500, uzunluk 1 323 000 örnek
  ortalama <çıktı klasörü> <tahmin klasörü>...   kök başına dalga ortalaması (eşit ağırlık)
  gsdr <referans klasörü> <tahmin klasörü>        ZFTurbo utils/metrics.py `sdr`: 10·log10((Σref²+eps)/(Σ(ref−tahmin)²+eps))
"""
import json, os, sys

import numpy as np
import soundfile as sf

STEMS = ["vocals", "drums", "bass", "other"]
HALF, LENGTH = 661_500, 1_323_000


def kesit(src, dst):
    os.makedirs(dst, exist_ok=True)
    n = sf.info(os.path.join(src, "mixture.wav")).frames
    start = n // 2 - HALF
    for name in ["mixture"] + STEMS:
        x, sr = sf.read(os.path.join(src, f"{name}.wav"), start=start, frames=LENGTH, dtype="float32", always_2d=True)
        assert sr == 44100 and x.shape[0] == LENGTH, (name, x.shape)
        sf.write(os.path.join(dst, f"{name}.wav"), x, sr, subtype="FLOAT")
    print(json.dumps({"kesit_baslangic": start, "sarki_ornek": n}))


def ortalama(dst, srcs):
    os.makedirs(dst, exist_ok=True)
    for name in STEMS:
        xs = [sf.read(os.path.join(s, f"{name}.wav"), dtype="float64", always_2d=True)[0] for s in srcs]
        sf.write(os.path.join(dst, f"{name}.wav"), (sum(xs) / len(xs)).astype(np.float32), 44100, subtype="FLOAT")


def gsdr(ref_dir, est_dir):
    out = {}
    for name in STEMS:
        r = sf.read(os.path.join(ref_dir, f"{name}.wav"), dtype="float64", always_2d=True)[0]
        e = sf.read(os.path.join(est_dir, f"{name}.wav"), dtype="float64", always_2d=True)[0]
        m = min(len(r), len(e))
        r, e = r[:m], e[:m]
        out[name] = float(10 * np.log10((np.sum(r**2) + 1e-8) / (np.sum((r - e) ** 2) + 1e-8)))
    print(json.dumps(out))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "kesit":
        kesit(sys.argv[2], sys.argv[3])
    elif cmd == "ortalama":
        ortalama(sys.argv[2], sys.argv[3:])
    elif cmd == "gsdr":
        gsdr(sys.argv[2], sys.argv[3])
