"""Sonuç jsonl'undaki her parçanın MIREX puanını mir_eval'le yeniden hesaplar ve `ton_olcum`'un
yazdığı `puan` ile karşılaştırır (ham ve gösterilen cevap). Fark varsa parçayı yazar ve 1 ile çıkar.

Kullanım: python -I mireval_denetim.py <sonuç.jsonl>   (mir_eval 0.8.2)
"""
import json
import sys

import mir_eval.key

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def name(tonic, minor):
    return f"{NAMES[tonic]} {'minor' if minor else 'major'}"


bad = 0
n = 0
total = 0.0
for line in open(sys.argv[1], encoding="utf-8"):
    r = json.loads(line)
    if "hata" in r or r.get("etiket") is None:
        continue
    ref = name(r["etiket"]["tonik"], r["etiket"]["minor"])
    for field, est_key in (("puan", "tahmin"), ("puan_gosterilen", "gosterilen")):
        est = r.get(est_key)
        est_name = "X" if est is None else name(est["tonik"], est["minor"])
        want = mir_eval.key.weighted_score(ref, est_name)
        if abs(want - r[field]) > 1e-12:
            bad += 1
            print(f"FARK {r['parca']} {field}: mir_eval {want}, ton_olcum {r[field]} ({ref} / {est_name})")
    n += 1
    total += mir_eval.key.weighted_score(ref, "X" if r.get("tahmin") is None else name(r["tahmin"]["tonik"], r["tahmin"]["minor"]))
print(f"{n} parça, mir_eval ağırlıklı puan (ham) {100 * total / max(n, 1):.2f}, fark {bad}")
sys.exit(1 if bad else 0)
