"""P6 ölçümü: ön kayıttaki sentetik girdiler (S1–S5). Tohumlu; 44,1 kHz, 2 kanal, 32 bit, 20 sn.

Kullanım: python3 -I sentetik.py <cikis_klasoru>
Her girdi için <ad>.f32 (başlıksız, iç içe L R) ve <ad>.json (bilinen olaylar: vuruş anları, frekanslar).
"""

import json
import sys
from pathlib import Path

import numpy as np

SR = 44100
DUR = 20.0
N = int(SR * DUR)
RNG = np.random.default_rng(20261113)


def db(x):
    return 10 ** (x / 20)


def yaz(klasor, ad, L, R, bilgi):
    x = np.stack([L, R], axis=1).astype(np.float32)
    x.tofile(klasor / f"{ad}.f32")
    (klasor / f"{ad}.json").write_text(json.dumps(bilgi, ensure_ascii=False))


def burst(n_ms=1.0):
    n = max(3, int(SR * n_ms / 1000))
    return RNG.standard_normal(n) * np.hanning(n)


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    t = np.arange(N) / SR
    fade = np.minimum(1, np.minimum(t, DUR - t) / 0.05)

    # S1 saf sinüsler
    for f in (110, 440, 2000):
        s = db(-12) * np.sin(2 * np.pi * f * t) * fade
        yaz(out, f"s1_{f}", s, s, {"tur": "sinus", "f": f})

    # S2 harmonik ton
    f0 = 196.0
    s = sum(np.sin(2 * np.pi * f0 * k * t) / k for k in range(1, 13))
    s = db(-12) * s / np.max(np.abs(s)) * fade
    yaz(out, "s2_harmonik", s, s, {"tur": "harmonik", "f": f0})

    # S3 tık dizisi: 1 ms gürültü patlaması her 0,5 sn
    L = np.zeros(N)
    b = burst(1.0)
    b = 0.5 * b / np.max(np.abs(b))
    anlar = []
    for k in range(1, int(DUR / 0.5)):
        i = int(round(k * 0.5 * SR))
        L[i : i + len(b)] += b
        anlar.append(i / SR)
    yaz(out, "s3_tik", L, L.copy(), {"tur": "tik", "anlar": anlar, "uzunluk": len(b)})

    # S4 davul döngüsü, 124 BPM, altında akor
    bpm = 124.0
    beat = 60.0 / bpm
    L = np.zeros(N)
    R = np.zeros(N)
    kick_n = int(0.25 * SR)
    tk = np.arange(kick_n) / SR
    fk = 40 + 60 * np.exp(-tk / 0.03)
    kick = np.sin(2 * np.pi * np.cumsum(fk) / SR) * np.exp(-tk / 0.12)
    kick[:40] += np.hanning(80)[:40] * 0.5
    sn_n = int(0.18 * SR)
    ts = np.arange(sn_n) / SR
    snare = (0.6 * RNG.standard_normal(sn_n) + 0.5 * np.sin(2 * np.pi * 180 * ts)) * np.exp(-ts / 0.05)
    hh_n = int(0.05 * SR)
    th = np.arange(hh_n) / SR
    hh = np.diff(RNG.standard_normal(hh_n + 1)) * np.exp(-th / 0.012) * 0.25
    kicks, snares, hats = [], [], []
    k = 0
    while (k + 1) * beat / 4 < DUR - 0.5:
        i = int(round(k * beat / 4 * SR))
        if k % 4 == 0:
            L[i : i + kick_n] += 0.7 * kick[: N - i][:kick_n]
            R[i : i + kick_n] += 0.7 * kick[: N - i][:kick_n]
            kicks.append(i / SR)
        if k % 8 == 4:
            L[i : i + sn_n] += 0.5 * snare[: N - i][:sn_n]
            R[i : i + sn_n] += 0.5 * snare[: N - i][:sn_n]
            snares.append(i / SR)
        L[i : i + hh_n] += 0.3 * hh[: N - i][:hh_n]
        R[i : i + hh_n] += 0.8 * hh[: N - i][:hh_n]
        hats.append(i / SR)
        k += 1
    pad = sum(np.sin(2 * np.pi * f * t) for f in (220.0, 277.18, 329.63)) * 0.06 * fade
    L += pad
    R += pad
    yaz(out, "s4_davul", L, R, {"tur": "davul", "kick": kicks, "snare": snares, "hat": hats, "bpm": bpm})

    # S5 stereo: sol 440, sağ 660, orta 550
    l = db(-15) * np.sin(2 * np.pi * 440 * t) * fade
    r = db(-15) * np.sin(2 * np.pi * 660 * t) * fade
    c = db(-15) * np.sin(2 * np.pi * 550 * t) * fade
    yaz(out, "s5_stereo", l + c, r + c, {"tur": "stereo", "sol": 440, "sag": 660, "orta": 550})


if __name__ == "__main__":
    main()
