"""P6 ölçümü F (başarım): 3 oturum × (5 tekrarın en iyisi), medyan; bellek ayrı tek koşuyla. Makine boşken çalıştırın.

Kullanım: python3 -I basarim.py <calisma_klasoru> [--kesif]   → <calisma>/sonuc/basarim.json, basarim-oturumlar.json
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import olc  # noqa: E402


def main():
    calisma = Path(sys.argv[1])
    oturumlar = []
    for k in range(3):
        for r in olc.basarim(calisma):
            r["oturum"] = k
            oturumlar.append(r)
    g = defaultdict(list)
    for r in oturumlar:
        g[(r["aday"], r["T"])].append(r)
    med = []
    for (a, T), v in g.items():
        m = {"aday": a, "T": T}
        for k in ("rtf", "en_kotu_blok_ms", "gecikme_ms"):
            m[k] = float(np.median([y[k] for y in v]))
        m["rtf_oturumlar"] = [y["rtf"] for y in v]
        _, tek = olc.ger(calisma / "bin", a, calisma / "girdi" / "bench60.f32", T, tekrar=1)
        m["bellek_mb"] = tek["bellek_mb"] if tek["bellek_mb"] >= 0 else None
        med.append(m)
    sk = calisma / "sonuc"
    (sk / "basarim-oturumlar.json").write_text(json.dumps(oturumlar, indent=1))
    (sk / "basarim.json").write_text(json.dumps(med, indent=1))


if __name__ == "__main__":
    main()
