"""P6 4. parça, kabul K5 (BAGLAMA.md §6): gerçek müzikte germeli ve varispeed'li planlı geçiş.

SONUC'un 11 CC BY parçasından ardışık 10 çift (m01 → m02 …), açık planla (giden 20. sn'den, gelen 5. sn'den, 8 sn
örtüşme, bas takası), hız 1/1,05 · 0,96 · 1,04 · 1,05; her biri germe ve varispeed ile. Geçiş oynatıcının gerçek yolundan
çalınır (`gecis_olcum`). Ses depoya girmez; çıktı yalnızca sayılardır.

Kullanım: python3 -I gecis_k5.py <gecis_olcum ikilisi> <muzik.py çıkış klasörü> <çıkış.jsonl>
          python3 -I gecis_k5.py <ikili> <klasör> <çıkış.jsonl> --dosyalar a.mp3 b.mp3 …
İkincisi başka parçalarla aynı ölçüm (ör. sahibinin istediği NCS parçaları, 10 Aralık 2026): klasördeki dosyalar verilen
sırayla ardışık çift olur.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

# 1/1,05: simetrik %5 (0,95 %5,26'dır; BAGLAMA §6 düzeltme).
SPEEDS = [1 / 1.05, 0.96, 1.04, 1.05]
MODES = ["stretch", "varispeed"]
CUE_OUT = 20.0
CUE_IN = 5.0
OVERLAP = 8.0


def main():
    tool, music, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    if "--dosyalar" in sys.argv:
        songs = [music / name for name in sys.argv[sys.argv.index("--dosyalar") + 1 :]]
    else:
        songs = [music / "kaynak" / f"m{i:02d}.mp3" for i in range(1, 12)]
    for s in songs:
        if not s.exists():
            raise SystemExit(f"yok: {s} (önce muzik.py)")
    done = set()
    if out.exists():
        for line in out.read_text().splitlines():
            r = json.loads(line)
            done.add((r["giden"], r["gelen"], r["hiz"], r["yol"]))
    with tempfile.TemporaryDirectory() as tmp:
        for a, b in zip(songs, songs[1:]):
            for speed in SPEEDS:
                for mode in MODES:
                    key = (a.stem, b.stem, speed, mode)
                    if key in done:
                        continue
                    plan = {
                        "lengthSecs": 8,
                        "style": "bassSwap",
                        "cueOutSecs": CUE_OUT,
                        "cueInSecs": CUE_IN,
                        "overlapSecs": OVERLAP,
                        "varispeed": speed,
                        "tempo": mode,
                    }
                    plan_path = Path(tmp) / "plan.json"
                    report_path = Path(tmp) / "rapor.json"
                    plan_path.write_text(json.dumps(plan))
                    subprocess.run(
                        [str(tool), str(a), str(b), "--plan", str(plan_path), "--cikti", str(report_path)],
                        check=True,
                        capture_output=True,
                    )
                    rep = json.loads(report_path.read_text())
                    inc = rep["timeBase"]["incoming"]
                    row = {
                        "giden": a.stem,
                        "gelen": b.stem,
                        "hiz": speed,
                        "yol": mode,
                        "harmanlandi": rep["blended"],
                        "zarf": inc.get("playbackVsDecodedEnvelope"),
                        "dalga": inc.get("playbackVsDecoded"),
                        "tepe_dbtp": rep["truePeak"].get("renderDbtp"),
                        "tik": rep.get("click"),
                        "hukum": rep["verdict"],
                        "uyarilar": rep.get("warnings", []),
                    }
                    with out.open("a") as f:
                        f.write(json.dumps(row, ensure_ascii=False) + "\n")
                    z = row["zarf"] or {}
                    print(f"{a.stem}→{b.stem} {speed} {mode}: zarf {z.get('ms')} ms ilinti {z.get('correlation')}", flush=True)


if __name__ == "__main__":
    main()
