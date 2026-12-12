"""Ön kaydın 2. adım kabulü (ON-KAYIT.md): eski program ↔ parça parça ölçülü program, ölçü başı F'si, eşli bootstrap.

Kullanım: python karar2.py <set adı> <eski sonuclar.jsonl> <yeni sonuclar.jsonl> [bhx]
`bhx` verilirse kabul ≥ +0,02 ve alt uç > 0; verilmezse (GTZAN, Ballroom) ortalama fark ≥ −0,005.
"""
import json
import random
import statistics
import sys


def load(path):
    rows = {}
    for line in open(path, encoding="utf-8"):
        if line.strip():
            r = json.loads(line)
            if "hata" not in r and r.get("olcu_basi_f") is not None:
                rows[r["sarki"]] = r
    return rows


def boot(diffs, n=10_000, seed=12):
    rng = random.Random(seed)
    means = sorted(statistics.fmean(rng.choices(diffs, k=len(diffs))) for _ in range(n))
    return means[int(0.025 * n)], means[int(0.975 * n) - 1]


def tr(x):
    return f"{x:.4f}".replace(".", ",")


name, old_path, new_path = sys.argv[1:4]
bhx = len(sys.argv) > 4 and sys.argv[4] == "bhx"
old, new = load(old_path), load(new_path)
common = sorted(set(old) & set(new))
print(f"{name}: eşli {len(common)} şarkı (eski {len(old)}, yeni {len(new)})")
diffs = [new[s]["olcu_basi_f"] - old[s]["olcu_basi_f"] for s in common]
lo, hi = boot(diffs)
mean = statistics.fmean(diffs)
print(
    f"ölçü başı F: eski {tr(statistics.fmean(old[s]['olcu_basi_f'] for s in common))}, "
    f"yeni {tr(statistics.fmean(new[s]['olcu_basi_f'] for s in common))}, fark {tr(mean)} (GA {tr(lo)}…{tr(hi)}); "
    f"iyileşen {sum(d > 0.005 for d in diffs)}, kötüleşen {sum(d < -0.005 for d in diffs)}"
)
beat = [new[s]["vurus_f"] - old[s]["vurus_f"] for s in common]
print(f"vuruş F farkı (değişmemeli): en büyük |fark| {max(map(abs, beat)):.6f}")
changes = [new[s].get("olcu_degisimi", 0) for s in common]
print(
    f"bilgi: ölçüsü şarkı içinde değişen (yeni) {sum(c > 0 for c in changes)} şarkı; "
    f"değişim sayısı ortancası (değişenlerde) {statistics.median([c for c in changes if c > 0] or [0])}"
)
if bhx:
    ok = mean >= 0.02 and lo > 0
    print("kabul (≥ +0,02 ve alt uç > 0):", "KABUL" if ok else "RET")
else:
    ok = mean >= -0.005
    print("kabul (fark ≥ −0,005):", "KABUL" if ok else "RET")
