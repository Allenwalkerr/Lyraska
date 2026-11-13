"""Hız geçişi: füzyonun kendisinin süresi (LarsNet kick kökünden başlangıç gücü + birleşim + tepe seçici), parça başına.

    python hiz_fuzyon.py <hız kökü> <fuzyon-ayar.json> <sure.jsonl>
"""

import json
import sys
import time
from pathlib import Path

import numpy as np
import soundfile as sf

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fuzyon  # noqa: E402

root, settings, times = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
for code, source in (("F4", "lk_demucs"), ("F5", "lk_karisim")):
    k = settings[code]["kick"]
    adtof = "C2" if code == "F4" else "C1"
    for act_path in sorted((root / adtof / "etkinlik").glob("*.npy")):
        t = act_path.stem
        a = np.load(act_path)
        wav = root / source / t / "kick.wav"
        w, c = time.perf_counter(), time.process_time()
        d = fuzyon.kick_strength(wav, len(a))
        fuzyon.pick(fuzyon.fuse(a[:, 0], d, k["w"], k["kip"], k["D"], k["gecikme_kare"]), k["esik"])
        wall, cpu = time.perf_counter() - w, time.process_time() - c
        with open(times, "a") as f:
            f.write(json.dumps({"asama": f"fuzyon:{code}", "parca": t, "ses": sf.info(str(wav)).duration,
                                "duvar": wall, "islem": cpu}) + "\n")
