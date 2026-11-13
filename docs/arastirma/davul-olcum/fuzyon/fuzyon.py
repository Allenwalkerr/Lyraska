"""Füzyon adaylarının vuruşlarını üretir (FUZYON-ON-KAYIT.md §4); ayar yalnızca ayar setinde (Slakh validation).

    python fuzyon.py ayarla <ayar kökü> <ayar.json>
    python fuzyon.py uygula <set kökü> <ayar.json>
    python fuzyon.py secim  <set kökü>             # F1: kick B2'nin tahmininden, snare/hi-hat C1'den

Bir set kökünde gerekenler (çalıştır.sh hazırlar): `ref/`, `pencere.txt` (varsa), ADTOF etkinlikleri
`aday/C1/etkinlik/<parça>.npy` (karışım), `aday/C2/etkinlik/` (HTDemucs davul kökü), `aday/_adtof_lk/etkinlik/`
(HTDemucs → LarsNet kick kökü), yayımlanan eşikli vuruşlar `aday/C1/vurus/`, `aday/C2/vurus/`; LarsNet kick kökleri
`kok/lk_demucs/<parça>/kick.wav` (HTDemucs → LarsNet) ve `kok/lk_karisim/<parça>/kick.wav` (LarsNet doğrudan karışımda).

Kick füzyonu (F2, F4, F5): ADTOF'un kick etkinliği a[k] (100 kare/sn) ile LarsNet kick kökünün başlangıç gücü s[k]:
  E[k] = Σ|STFT|² (2 048 Hann, kare k'nin ortası k·441. örnek; ADTOF'un kare düzeni), L = ln(1 + E / (0,01·Ē)),
  d[k] = max(0, L[k] − L[k−1]), s[k] = min(1, d[k + ℓ] / D);
  füzyon "toplam": w·a + (1 − w)·s, "max": max(w·a, (1 − w)·s); vuruşlar ADTOF'un tepe seçicisiyle (madmom
  NotePeakPickingProcessor, ADTOF'un parametreleri), eşik θ.
Izgara: w ∈ {1,0; 0,9; …; 0,0}, kip ∈ {toplam, max}, D ∈ {2, 4, 8}, ℓ ∈ {0, −1, +1} kare, θ ∈ {0,10; 0,12; …; 0,88}
(ADTOF'un kendi ızgarası). Ölçüt: ayar setinde ±50 ms toplanmış F (pencere içinde); eşitlikte ızgaradaki ilk sıra
(önce ℓ = 0, büyük w, toplam, küçük D, küçük θ). w = 1 saf ADTOF'tur (eşiği ayarlanmış): kontrol C1k / C2k de aynı θ
ızgarasıyla, sınıf başına ayarlanır. F3: ADTOF'un HTDemucs → LarsNet kick kökündeki kick etkinliği, θ ayarlı.
"""

import json
import sys
from pathlib import Path

import madmom
import mir_eval
import numpy as np
import soundfile as sf

CLASSES = ["kick", "snare", "hihat"]
ADTOF_COLUMN = {"kick": 0, "snare": 1, "hihat": 3}  # LABELS_5 = 35, 38, 47, 42, 49
THRESHOLDS = [round(0.10 + 0.02 * i, 2) for i in range(40)]
WEIGHTS = [round(1.0 - 0.1 * i, 1) for i in range(11)]
MODES = ["toplam", "max"]
SCALES = [2.0, 4.0, 8.0]
LAGS = [0, -1, 1]
WINDOW = 0.05
HOP, FFT = 441, 2048


def load_refs(root: Path):
    window = None
    if (root / "pencere.txt").exists():
        a, b = map(float, (root / "pencere.txt").read_text().split())
        window = (a, b)
    refs = {}
    for f in sorted((root / "ref").glob("*.txt")):
        r = {c: [] for c in CLASSES}
        for line in f.read_text().splitlines():
            if line.strip():
                t, c = line.split()[:2]
                if c in r:
                    r[c].append(float(t))
        refs[f.stem] = {c: clip(np.array(sorted(v)), window) for c, v in r.items()}
    return refs, window


def clip(times, window):
    times = np.asarray(times, dtype=float)
    if window is None:
        return times
    return times[(times >= window[0]) & (times < window[1])]


_PICKERS = {}


def pick(activation, threshold):
    p = _PICKERS.get(threshold)
    if p is None:  # adtof/model/peakPicking.py, setParameters
        p = madmom.features.notes.NotePeakPickingProcessor(
            threshold=threshold, smooth=0, pre_avg=0.1, post_avg=0.01, pre_max=0.02, post_max=0.01, combine=0.02, fps=100)
        _PICKERS[threshold] = p
    found = p.process(np.reshape(np.asarray(activation, dtype=float), (-1, 1)))
    return np.array([t for t, _ in found], dtype=float)


def kick_strength(wav: Path, n_frames: int):
    x, sr = sf.read(str(wav), dtype="float64", always_2d=True)
    assert sr == 44100, (wav, sr)
    x = x.mean(axis=1)
    pad = np.concatenate([np.zeros(FFT // 2), x, np.zeros(FFT)])
    win = np.hanning(FFT + 1)[:-1]  # periyodik Hann
    idx = np.arange(n_frames)[:, None] * HOP + np.arange(FFT)[None, :]
    idx = np.minimum(idx, len(pad) - 1)
    energy = (np.abs(np.fft.rfft(pad[idx] * win, axis=1)) ** 2).sum(axis=1)
    mean = energy.mean()
    if not mean > 0:
        return np.zeros(n_frames)
    log = np.log1p(energy / (0.01 * mean))
    d = np.zeros(n_frames)
    d[1:] = np.maximum(0.0, np.diff(log))
    return d


def shift(d, lag):
    if lag == 0:
        return d
    out = np.zeros_like(d)
    if lag > 0:
        out[:-lag] = d[lag:]
    else:
        out[-lag:] = d[:lag]
    return out


def fuse(a, d, w, mode, scale, lag):
    s = np.minimum(1.0, shift(d, lag) / scale)
    if mode == "toplam":
        return w * a + (1.0 - w) * s
    return np.maximum(w * a, (1.0 - w) * s)


def pooled_f(refs, estimates, cls):
    tp = n_est = n_ref = 0
    for t, r in refs.items():
        e = estimates[t]
        tp += len(mir_eval.util.match_events(r[cls], e, WINDOW))
        n_est += len(e)
        n_ref += len(r[cls])
    return 2.0 * tp / (n_est + n_ref) if n_est + n_ref else 0.0


def activations(root: Path, code: str, tracks):
    return {t: np.load(root / "aday" / code / "etkinlik" / f"{t}.npy") for t in tracks}


def strengths(root: Path, source: str, acts):
    out = {}
    cache = root / "aday" / f"_guc_{source}"
    cache.mkdir(parents=True, exist_ok=True)
    for t, a in acts.items():
        f = cache / f"{t}.npy"
        if not f.exists():
            np.save(f, kick_strength(root / "kok" / source / t / "kick.wav", len(a)))
        out[t] = np.load(f)
        assert len(out[t]) == len(a)
    return out


def tune_threshold(refs, window, acts, cls):
    best = (-1.0, None)
    for th in THRESHOLDS:
        est = {t: clip(pick(acts[t][:, ADTOF_COLUMN[cls]], th), window) for t in refs}
        f = pooled_f(refs, est, cls)
        if f > best[0]:
            best = (f, th)
    return {"esik": best[1], "ayar_F": best[0]}


def tune_fusion(refs, window, acts, strength):
    best = (-1.0, None)
    for lag in LAGS:
        for w in WEIGHTS:
            for mode in MODES:
                for scale in SCALES:
                    if w == 1.0 and (lag, mode, scale) != (0, "toplam", 2.0):
                        continue  # w = 1'de s'nin etkisi yok: tek kez
                    fused = {t: fuse(acts[t][:, 0], strength[t], w, mode, scale, lag) for t in refs}
                    for th in THRESHOLDS:
                        est = {t: clip(pick(fused[t], th), window) for t in refs}
                        f = pooled_f(refs, est, "kick")
                        if f > best[0]:
                            best = (f, {"w": w, "kip": mode, "D": scale, "gecikme_kare": lag, "esik": th})
    return {**best[1], "ayar_F": best[0]}


def read_vurus(path: Path):
    out = {c: [] for c in CLASSES}
    for line in path.read_text().splitlines():
        if line.strip():
            t, c = line.split()[:2]
            if c in out:
                out[c].append(float(t))
    return out


def write_vurus(path: Path, marks):
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = sorted((float(t), c) for c in CLASSES for t in marks[c])
    path.write_text("".join(f"{t!r}\t{c}\n" for t, c in lines))


def tune(root: Path, out: Path):
    refs, window = load_refs(root)
    tracks = list(refs)
    a1, a2, a3 = (activations(root, c, tracks) for c in ("C1", "C2", "_adtof_lk"))
    settings = {
        "C1k": {c: tune_threshold(refs, window, a1, c) for c in CLASSES},
        "C2k": {c: tune_threshold(refs, window, a2, c) for c in CLASSES},
        "F3": {"kick": tune_threshold(refs, window, a3, "kick")},
        "F2": {"kick": tune_fusion(refs, window, a1, strengths(root, "lk_demucs", a1))},
        "F4": {"kick": tune_fusion(refs, window, a2, strengths(root, "lk_demucs", a2))},
        "F5": {"kick": tune_fusion(refs, window, a1, strengths(root, "lk_karisim", a1))},
    }
    out.write_text(json.dumps(settings, indent=1))
    print(json.dumps(settings, indent=1))


def apply(root: Path, settings_path: Path):
    s = json.loads(settings_path.read_text())
    refs, _ = load_refs(root)
    tracks = list(refs)
    acts = {c: activations(root, c, tracks) for c in ("C1", "C2", "_adtof_lk")}
    base = {c: {t: read_vurus(root / "aday" / c / "vurus" / f"{t}.txt") for t in tracks} for c in ("C1", "C2")}
    source = {"F2": ("C1", "lk_demucs"), "F4": ("C2", "lk_demucs"), "F5": ("C1", "lk_karisim")}
    power = {k: strengths(root, v[1], acts[v[0]]) for k, v in source.items()}
    for t in tracks:
        for code, adtof in (("C1k", "C1"), ("C2k", "C2")):
            marks = {c: pick(acts[adtof][t][:, ADTOF_COLUMN[c]], s[code][c]["esik"]) for c in CLASSES}
            write_vurus(root / "aday" / code / "vurus" / f"{t}.txt", marks)
        marks = dict(base["C1"][t])
        marks["kick"] = pick(acts["_adtof_lk"][t][:, 0], s["F3"]["kick"]["esik"])
        write_vurus(root / "aday" / "F3" / "vurus" / f"{t}.txt", marks)
        for code, (adtof, _) in source.items():
            k = s[code]["kick"]
            marks = dict(base[adtof][t])
            marks["kick"] = pick(fuse(acts[adtof][t][:, 0], power[code][t], k["w"], k["kip"], k["D"], k["gecikme_kare"]),
                                 k["esik"])
            write_vurus(root / "aday" / code / "vurus" / f"{t}.txt", marks)
    print(root, len(tracks), "parça: C1k, C2k, F2, F3, F4, F5")


def selection(root: Path):
    refs, _ = load_refs(root)
    for t in refs:
        marks = read_vurus(root / "aday" / "C1" / "vurus" / f"{t}.txt")
        marks["kick"] = read_vurus(root / "aday" / "B2" / "tahmin" / f"{t}.txt")["kick"]
        write_vurus(root / "aday" / "F1" / "vurus" / f"{t}.txt", marks)
    print(root, len(refs), "parça: F1")


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "ayarla":
        tune(Path(sys.argv[2]), Path(sys.argv[3]))
    elif len(sys.argv) == 4 and sys.argv[1] == "uygula":
        apply(Path(sys.argv[2]), Path(sys.argv[3]))
    elif len(sys.argv) == 3 and sys.argv[1] == "secim":
        selection(Path(sys.argv[2]))
    else:
        raise SystemExit(__doc__)
