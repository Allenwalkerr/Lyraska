#!/usr/bin/env python3
"""B0: aday DJ'lerin Raveform'daki mix ve geçiş sayısı (başlıkta DJ adı geçen mix'ler; ortak setler dahil).

    python3 -I docs/dj/hesap/b0_sayim.py <raveform.zip>
"""

import io
import json
import re
import sys
import zipfile

ADAYLAR = [
    "Jeff Mills", "Carl Cox", "Sven Väth", "Richie Hawtin", "Charlotte de Witte", "Laurent Garnier", "Dixon",
    "John Digweed", "Armin van Buuren", "Andy C", "Ben UFO", "Gilles Peterson", "Black Coffee", "Honey Dijon",
    "Jazzy Jeff", "A-Trak", "Larry Levan", "David Guetta", "Barış K", "Ferhat Albayrak",
    # Proje sahibinin eklediği DJ'ler (7 Kasım 2026)
    "Mahmut Orhan", "Tiësto", "Kygo", "Avicii", "Sick Individuals", "Da Tweekaz", "Blasterjaxx", "Alan Walker",
    # İkinci ekleme (7 Kasım 2026) ve acid/trance adayları
    "Dimitri Vegas & Like Mike", "KSHMR", "Paul Oakenfold", "Ferry Corsten", "Markus Schulz", "Aly & Fila",
    "Above & Beyond", "Paul van Dyk", "DJ Pierre", "Josh Wink", "Chris Liberator", "D.A.V.E. The Drummer", "Tanith",
    "Hardfloor", "Lawrence Lee",
]

z = zipfile.ZipFile(sys.argv[1])
with z.open("raveform/mixes.jsonl") as f:
    mixes = [json.loads(s) for s in io.TextIOWrapper(f, encoding="utf-8") if s.strip()]
for ad in ADAYLAR:
    desen = re.compile(r"(^|- |, |& )" + re.escape(ad) + r"( @| -|,| &|$)")
    ms = [m for m in mixes if desen.search(m["title"])]
    print(f"{ad}\t{len(ms)}\t{sum(m['num_available_transitions'] for m in ms)}")
