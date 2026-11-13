"""GiantSteps MTG Key (github.com/GiantSteps/giantsteps-mtg-key-dataset, commit fd7b8c5) etiketlerini
`ton_olcum cikar giantsteps`'in okuduğu biçime çevirir: <çıktı>/key/<kimlik>.LOFI.key ve <çıktı>/genre/.

Önceden yazılı süzgeç (ON-KAYIT.md): `annotations/annotations.txt`'te ton tek ve "<nota> major|minor" biçiminde
VE güven sütunu (C) 2 olan parçalar alınır (1159 parça). Öbürleri (çoklu ton, "-", güven 0/1) ölçülmez.

Kullanım: python -I mtg_etiket.py <mtg deposu> <çıktı klasörü>
"""
import re
import shutil
import sys
from pathlib import Path

repo, out = Path(sys.argv[1]), Path(sys.argv[2])
(out / "key").mkdir(parents=True, exist_ok=True)
(out / "genre").mkdir(parents=True, exist_ok=True)
n = 0
for line in (repo / "annotations/annotations.txt").read_text(encoding="utf-8").splitlines()[1:]:
    parts = line.split("\t")
    if len(parts) < 3:
        continue
    track, key, conf = parts[0].strip(), parts[1].strip(), parts[2].strip()
    m = re.fullmatch(r"([A-Ga-g][#b]?) (major|minor)", key)
    if not m or conf != "2":
        continue
    note = m.group(1)[0].upper() + m.group(1)[1:]
    (out / "key" / f"{track}.LOFI.key").write_text(f"{note} {m.group(2)}\n", encoding="utf-8")
    genre = repo / "annotations/genre" / f"{track}.LOFI.genre"
    if genre.exists():
        shutil.copy(genre, out / "genre" / genre.name)
    n += 1
print(f"{n} parça")
