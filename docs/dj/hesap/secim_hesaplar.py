#!/usr/bin/env python3
"""Şarkı seçimi ve set kurgusu araştırmasının (SECIM-ARASTIRMASI.md) sayısal iddiaları.

Her fonksiyon bir [HESAPLANDI] iddiasını üretir; betik iddiaları yazdırır ve değerleri doğrular
(assert). Yalnızca standart kütüphane kullanır. Çalıştırma: python3 -I docs/dj/hesap/secim_hesaplar.py
"""

from __future__ import annotations

import math
from fractions import Fraction


def binom_pmf(n: int, k: int, p: float) -> float:
    return math.comb(n, k) * p**k * (1 - p) ** (n - k)


def binom_sf(n: int, k: int, p: float) -> float:
    """P(X >= k)."""
    return sum(binom_pmf(n, i, p) for i in range(k, n + 1))


def critical_count(n: int, alpha: float = 0.05) -> int:
    """Tek yönlü binom testinde (H0: p = 0,5) reddetme sınırı: P(X >= c | 0,5) <= alpha olan en küçük c."""
    for c in range(n + 1):
        if binom_sf(n, c, 0.5) <= alpha:
            return c
    return n + 1


def power(n: int, p1: float, alpha: float = 0.05) -> float:
    return binom_sf(n, critical_count(n, alpha), p1)


def n_for_power(p1: float, target: float = 0.8, alpha: float = 0.05) -> int:
    n = 1
    while power(n, p1, alpha) < target:
        n += 1
    return n


def beta_interval_width(k_success: int, k_total: int, mass: float = 0.95) -> float:
    """Beta(1 + k_success, 1 + k_total - k_success) sonsalının %95 merkezî aralığının genişliği.

    Kapalı biçim yerine ince ızgarada sayısal entegrasyon (standart kütüphane).
    """
    a = 1 + k_success
    b = 1 + k_total - k_success
    steps = 20000
    xs = [(i + 0.5) / steps for i in range(steps)]
    dens = [x ** (a - 1) * (1 - x) ** (b - 1) for x in xs]
    total = sum(dens)
    cum = 0.0
    lo = hi = None
    for x, d in zip(xs, dens):
        cum += d / total
        if lo is None and cum >= (1 - mass) / 2:
            lo = x
        if hi is None and cum >= 1 - (1 - mass) / 2:
            hi = x
            break
    assert lo is not None and hi is not None
    return hi - lo


def main() -> None:
    print("# Kör çift testi: tek dinleyici, her çiftte 'A mı B mi' (binom, H0 p = 0,5, tek yönlü α = 0,05)")
    for n in (10, 20, 30, 40):
        c = critical_count(n)
        print(
            f"n={n:2d} çift: en az {c} tercih gerekir (P(X>={c}|0,5)={binom_sf(n, c, 0.5):.3f}); "
            f"güç p=0,75'te {power(n, 0.75):.2f}, p=0,65'te {power(n, 0.65):.2f}"
        )
    print(f"%80 güç için gereken çift sayısı: p=0,75 → {n_for_power(0.75)}, p=0,65 → {n_for_power(0.65)}")
    # I-152: 20 çiftte sınır 15/20; güç p=0,75'te ≈ 0,62; %80 güç için 23 çift
    assert critical_count(20) == 15
    assert abs(power(20, 0.75) - 0.617) < 0.005
    assert n_for_power(0.75) == 23
    assert n_for_power(0.65) == 69

    print()
    print("# Şarkı başına 'tam dinlendi mi' oranından tercih öğrenme (Beta(1,1) öncülü, %95 aralık genişliği)")
    for k in (3, 5, 10, 20, 40):
        w = beta_interval_width(round(0.7 * k), k)
        print(f"{k:2d} dinlemede (7/10 oranıyla) %95 aralık genişliği ≈ {w:.2f}")
    # I-153: 10 dinlemede aralık ≈ 0,5 genişliğinde; 40 dinlemede ≈ 0,27
    assert abs(beta_interval_width(7, 10) - 0.50) < 0.02
    assert abs(beta_interval_width(28, 40) - 0.27) < 0.02

    print()
    print("# Dinleme bütçesi: 656 şarkı, varsayılan ortalama 4,5 dk (kütüphanedeki gerçek ortalama ölçülmeli)")
    tracks, avg_min, daily_min = 656, 4.5, 60
    hours_once = tracks * avg_min / 60
    plays_per_day = daily_min / avg_min
    days_per_pass = tracks / plays_per_day
    print(
        f"Her şarkıyı bir kez dinlemek {hours_once:.1f} saat; günde {daily_min} dk dinleyen biri günde "
        f"{plays_per_day:.1f} şarkı duyar, kütüphaneyi {days_per_pass:.0f} günde bir kez tarar; "
        f"şarkı başına 10 gözlem ≈ {10 * days_per_pass / 365:.1f} yıl"
    )
    # I-154
    assert abs(hours_once - 49.2) < 0.1
    assert round(days_per_pass) == 49
    assert abs(10 * days_per_pass / 365 - 1.35) < 0.01

    print()
    print("# Arama uzayı")
    for n in (656, 40_000):
        edges = n * (n - 1)
        print(f"N={n}: yönlü çift (kenar) sayısı {edges:,}")
    beam, n, length = 32, 40_000, 60
    print(f"Işın araması (genişlik {beam}, {length} şarkılık set, N={n}): en çok {beam * n * length:,} aday puanlama")
    # I-155
    assert 656 * 655 == 429_680
    assert 40_000 * 39_999 == 1_599_960_000
    assert beam * n * length == 76_800_000

    print()
    print("# 'Tam dinleme' eşiği: Last.fm kuralı (yarısı ya da 4 dk, hangisi önceyse)")
    for dur in (3, 4, 6, 10):
        thr = min(dur / 2, 4)
        print(f"{dur} dk şarkı → {thr:g} dk'da sayılır")
    assert min(10 / 2, 4) == 4 and min(3 / 2, 4) == 1.5

    print()
    print("# Mixxx Auto DJ: en az ve en çok çalınan %15 dışlanır")
    excluded = Fraction(15, 100) * 656
    print(f"656 şarkıda alt %15 ≈ {float(excluded):.0f} şarkı")
    assert round(float(excluded)) == 98

    print()
    print("Hesaplar tutarlı.")


if __name__ == "__main__":
    main()
