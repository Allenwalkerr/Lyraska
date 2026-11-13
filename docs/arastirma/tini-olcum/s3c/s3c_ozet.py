"""S3c: `tini_olcum degerlendir` çıktılarından ön kayıttaki ek raporlar (Holm "eşiğin üstünde", şansa göre düzeltme,
GTZAN farkı). Yeni bir ölçüm yapmaz; yalnız çıktılardaki sayıları birleştirir.

    python -I s3c_ozet.py <ad>=<jamendo degerlendirme.txt>[,<gtzan degerlendirme.txt>] ...
"""

import json
import sys

from scipy.stats import binom


def ozet_oku(yol):
    with open(yol, encoding="utf-8") as f:
        for satir in f:
            if satir.startswith("OZET "):
                return json.loads(satir[5:])
    raise SystemExit(f"{yol}: OZET satırı yok")


def main():
    satirlar = []
    for arg in sys.argv[1:]:
        ad, yollar = arg.split("=", 1)
        yollar = yollar.split(",")
        j = ozet_oku(yollar[0])["oklid"]["A"]
        n = sum(sum(r) for r in j["karisiklik"])
        dogru = sum(j["karisiklik"][i][i] for i in range(len(j["karisiklik"])))
        sans = 1 / len(j["turler"])
        g = ozet_oku(yollar[1])["oklid"]["A"] if len(yollar) > 1 else None
        satirlar.append((ad, j, n, dogru, sans, g))
    # Holm: tek yönlü kesin binom, H0: isabet <= 0,60; yalnız aday satırları (adı '_' ile başlamayan).
    adaylar = sorted((r for r in satirlar if not r[0].startswith("_")),
                     key=lambda r: binom.sf(r[3] - 1, r[2], 0.60))
    m = len(adaylar)
    gecti = True
    for i, (ad, _j, n, dogru, _s, _g) in enumerate(adaylar):
        p = binom.sf(dogru - 1, n, 0.60)
        esik = 0.05 / (m - i)
        gecti = gecti and p < esik
        print(f"Holm {ad}: {dogru}/{n} p = {p:.2e} (eşik {esik:.4f}) → {'dayanıklı' if gecti else 'dayanıklı değil'}")
    print()
    print("ad | Jamendo A | şansa göre | k | GTZAN A | GTZAN şansa göre | Δ (puan) | Δ şansa göre (puan)")
    for ad, j, n, dogru, sans, g in satirlar:
        a = j["isabet"]
        duz = (a - sans) / (1 - sans)
        s = f"{ad} | {a:.4f} ({j['ga'][0]:.4f}–{j['ga'][1]:.4f}) | {duz:.4f} | {j['k']}"
        if g:
            gs = 1 / len(g["turler"])
            gd = (g["isabet"] - gs) / (1 - gs)
            s += f" | {g['isabet']:.4f} | {gd:.4f} | {100 * (g['isabet'] - a):+.1f} | {100 * (gd - duz):+.1f}"
        print(s)


if __name__ == "__main__":
    main()
