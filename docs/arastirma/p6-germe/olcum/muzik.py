"""P6 ölçümü: ön kayıttaki açık lisanslı gerçek müzik parçalarını indirir ve 30 sn'lik bölümleri keser.

Kullanım: python3 -I muzik.py <cikis_klasoru>
Ses dosyaları DEPOYA GİRMEZ (yalnızca çalışma klasöründe). İlk indirmede SHA-256'lar muzik.json'a değil
<cikis>/muzik-sha256.json'a yazılır; muzik.json'daki "sha256" doluysa denetlenir.
Gerekenler: curl, ffmpeg.
"""

import hashlib
import json
import subprocess
import sys
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
SR = 44100


def main():
    out = Path(sys.argv[1])
    (out / "kaynak").mkdir(parents=True, exist_ok=True)
    liste = json.loads((HERE / "muzik.json").read_text())
    shas = {}
    for p in liste:
        src = out / "kaynak" / f"{p['kod']}.mp3"
        if not src.exists():
            url = urllib.parse.quote(p["url"], safe=":/()")
            subprocess.run(["curl", "-sSfL", "-A", "lyraska-arastirma", "-e", f"https://{p['kaynak']}/", "-o", str(src), url], check=True)
        h = hashlib.sha256(src.read_bytes()).hexdigest()
        shas[p["kod"]] = h
        if p.get("sha256") and p["sha256"] != h:
            raise SystemExit(f"{p['kod']}: SHA-256 uyuşmuyor")
        dur = float(
            subprocess.run(
                ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(src)],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
        )
        start = dur * (0.25 if dur < 90 else 0.4)
        f32 = out / f"{p['kod']}.f32"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-ss", f"{start:.3f}", "-t", "30", "-i", str(src),
             "-ac", "2", "-ar", str(SR), "-f", "f32le", str(f32)],
            check=True,
        )
        print(p["kod"], f"{dur:.1f} sn, başlangıç {start:.1f} sn", h[:12])
    (out / "muzik-sha256.json").write_text(json.dumps(shas, indent=1))


if __name__ == "__main__":
    main()
