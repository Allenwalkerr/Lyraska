"""S3c: gömme dosyasına (tür klasörü `hepsi`) seçimdeki türü, alt türü, bölmeyi ve sanatçıyı ekler.

Gömme betikleri (`gomme_cikar.py`, `mfcc_cikar.py`, `tini_olcum cikar`, `pencere_clap.py`) bütün kesitleri tek
klasörden okur; ölçüm dosyaları seçimden burada türetilir:

- `<önek>-ana.jsonl`: ana set (tür = üst tür, bölme = sanatçıya göre), `tini_olcum degerlendir` ile.
- `<önek>-alt.jsonl`: alt tür seti (tür = alt tür, sanatçı), `tini_olcum komsu` ile.
- `--tohum t` (t ≥ 1): ana setin başka bir sanatçı bölmesiyle (yalnız bilgi; ön kayıttaki sağlamlık denetimi).

    python -I s3c_birlestir.py <gömme.jsonl> <secim.jsonl> <önek> [--tohum t]
"""

import hashlib
import json
import sys


def bolme(artist_id, tohum):
    anahtar = "s3c-bolme" if tohum == 0 else f"s3c-bolme-{tohum}"
    u = int(hashlib.sha256(f"{anahtar}|{artist_id}".encode("utf-8")).hexdigest()[:8], 16) / 2**32
    return "test" if u < 0.30 else ("dogrulama" if u < 0.50 else "egitim")


def main():
    gomme, secim_yolu, onek = sys.argv[1:4]
    tohum = int(sys.argv[sys.argv.index("--tohum") + 1]) if "--tohum" in sys.argv else 0
    with open(secim_yolu, encoding="utf-8") as f:
        secim = {p["parca"]: p for p in map(json.loads, filter(str.strip, f))}
    with open(gomme, encoding="utf-8") as f:
        satirlar = {d["parca"]: d for d in map(json.loads, filter(str.strip, f))}
    eksik = sorted(set(secim) - set(satirlar))
    if eksik:
        print(f"gömmesi olmayan {len(eksik)} parça: {eksik[:10]}", file=sys.stderr)
    ek = "" if tohum == 0 else f"-tohum{tohum}"
    setler = (("ana", "tur"),) if tohum else (("ana", "tur"), ("alt", "alt"))
    for ad, alan in setler:
        with open(f"{onek}-{ad}{ek}.jsonl", "w", encoding="utf-8") as f:
            # Seçim sırasıyla (parça kimliği): iki dosyanın satırları her zaman aynı sırada.
            for pid in sorted(secim, key=lambda p: int(secim[p]["id"])):
                p = secim[pid]
                if ad not in p["set"] or pid not in satirlar:
                    continue
                d = dict(satirlar[pid])
                d.update(tur=p[alan], bolme=bolme(p["artist_id"], tohum), sanatci=p["artist_id"])
                f.write(json.dumps(d, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
