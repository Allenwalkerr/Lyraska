"""Yapı karnesi: SongFormer'ın özgün dikkatli ve bellek dostu (SDPA) çalıştırmalarının çıktısını karşılaştırır.

Kullanım: python esdeger_denetim.py <özgün.jsonl> <bellek-dostu.jsonl>
"""
import json
import sys

a = {json.loads(l)["parca"]: json.loads(l) for l in open(sys.argv[1]) if l.strip()}
b = {json.loads(l)["parca"]: json.loads(l) for l in open(sys.argv[2]) if l.strip()}
for k in [k for k in a if k in b and "msa" in a[k] and "msa" in b[k]]:
    ma, mb = a[k]["msa"], b[k]["msa"]
    same = len(ma) == len(mb) and all(x[1] == y[1] for x, y in zip(ma, mb))
    gap = max(abs(x[0] - y[0]) for x, y in zip(ma, mb)) if same else float("nan")
    print(f"{k}: {'aynı' if same else 'FARKLI'} ({len(ma) - 1} bölüm, en büyük zaman farkı {gap:.3g} sn)")
