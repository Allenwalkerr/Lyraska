#!/usr/bin/env python3
"""Bir DJ'in B1 özelliklerinde, B1'deki bütün DJ'lerin ortancaları arasında nerede durduğu (yüzdelik).

Girdi depodaki özet: python3 -I docs/dj/hesap/b1_konum.py docs/dj/veri/b1-ozet.json "Tiësto"
Yüzdelik = o özellikte değeri bu DJ'inkinden küçük olan DJ'lerin payı (%).
"""

import json
import sys

imza = json.load(open(sys.argv[1], encoding="utf-8"))["imza"]
dj = sys.argv[2]
ort = imza["dj_ortancalari"]
if dj not in ort:
    sys.exit(f"{dj}: B1'de yok (en az 8 uygun mix gerekir)")
print(f"{dj}: {imza['dj_mix_sayisi'][dj]} mix, {len(ort)} DJ arasında")
for oz, deger in ort[dj].items():
    hepsi = [o[oz] for o in ort.values() if o[oz] is not None]
    if deger is None:
        continue
    yuzdelik = 100 * sum(v < deger for v in hepsi) / len(hepsi)
    print(f"  {oz}\t{deger}\t%{yuzdelik:.0f}")
