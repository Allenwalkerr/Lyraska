"""Ön kaydın (ON-KAYIT.md) karar hesabı: program ↔ modelin ham ölçü başı F'si, eşli bootstrap.

Kullanım: python karar.py <sonuclar.jsonl> [<isaret klasörü>]
İşaret klasörü verilirse ölçüsü şarkı içinde değişen şarkılar (işarette ölçü uzunluğu değişen) ayrıca raporlanır.
"""
import json
import os
import random
import statistics
import sys
from collections import Counter

rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
bad = [r for r in rows if "hata" in r or r.get("olcu_basi_f_model") is None or r.get("olcu_basi_f") is None]
ok = [r for r in rows if r not in bad]


def boot(diffs, n=10_000, seed=12):
    rng = random.Random(seed)
    means = sorted(statistics.fmean(rng.choices(diffs, k=len(diffs))) for _ in range(n))
    return means[int(0.025 * n)], means[int(0.975 * n) - 1]


def tr(x):
    return f"{x:.3f}".replace(".", ",")


def report(name, sel):
    if not sel:
        print(f"{name}: şarkı yok")
        return
    prog = [r["olcu_basi_f"] for r in sel]
    model = [r["olcu_basi_f_model"] for r in sel]
    diffs = [m - p for m, p in zip(model, prog)]
    lo, hi = boot(diffs)
    mean = statistics.fmean(diffs)
    print(
        f"{name}: {len(sel)} şarkı; program {tr(statistics.fmean(prog))}, model {tr(statistics.fmean(model))}, "
        f"fark {tr(mean)} (GA {tr(lo)}…{tr(hi)}); model daha iyi {sum(d > 0.005 for d in diffs)}, "
        f"kötü {sum(d < -0.005 for d in diffs)}"
    )
    return mean, lo


print(f"ölçülen {len(ok)} / {len(rows)}; ölçülemeyen {len(bad)}")
beat = statistics.fmean(r["vurus_f"] for r in ok)
print(f"vuruş F ortalaması {tr(beat)} (hizalama denetimi ≥ 0,80: {'geçti' if beat >= 0.80 else 'GEÇMEDİ, ölçüm geçersiz'})")
print("programın seçtiği ölçü:", dict(sorted(Counter(r.get("olcu") for r in ok).items(), key=lambda kv: str(kv[0]))))
mean, lo = report("Hepsi", ok)
print("H1 (fark ≥ +0,02 ve alt uç > 0):", "KABUL" if mean >= 0.02 and lo > 0 else "RET")

if len(sys.argv) > 2:
    changing = set()
    for r in ok:
        path = os.path.join(sys.argv[2], os.path.splitext(r["sarki"])[0] + ".beats")
        lengths, count = [], 0
        for line in open(path):
            pos = int(line.split()[1])
            if pos == 1 and count:
                lengths.append(count)
                count = 0
            count += 1
        if len(set(lengths[1:-1])) > 1:  # ilk ve son (yarım) ölçü sayılmaz
            changing.add(r["sarki"])
    report("Bilgi: ölçüsü değişen", [r for r in ok if r["sarki"] in changing])
    report("Bilgi: ölçüsü sabit", [r for r in ok if r["sarki"] not in changing])
    report("Bilgi: program 4'ten farklı ölçü seçmiş", [r for r in ok if r.get("olcu") != 4])
