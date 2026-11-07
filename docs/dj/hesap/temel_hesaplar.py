#!/usr/bin/env python3
"""Aşama A'daki [HESAPLANDI] iddialarının bağımsız doğrulaması (iddialar.jsonl, `betik` alanı).

Her işlev bir denklemi hesaplar; altta `assert` ile iddiadaki sayı denetlenir. Yalnızca standart kütüphane.
Çalıştırma: `python3 docs/dj/hesap/temel_hesaplar.py` (sessiz biterse bütün iddialar tutuyor).
"""

import math


def faz_kaymasi_sn(bpm: float, fark_bpm: float, sure_sn: float) -> float:
    """İki parça farklı tempoda üst üste çalarsa T saniye sonra vuruşlar arasındaki zaman farkı.

    A'nın vuruş aralığı 60/a, B'ninki 60/b. T sürede B, T*b/60 vuruş ilerler; A'nın ızgarasına göre kayma
    T * |b - a| / b saniyedir. b ≈ a için T * |Δ| / bpm.
    """
    return sure_sn * abs(fark_bpm) / (bpm + fark_bpm)


def en_uzun_ortusme_sn(oran_farki: float, esik_sn: float = 0.010) -> float:
    """Germe yapılmadan vuruş farkının eşik altında kaldığı en uzun üst üste binme (oran farkı: 0.005 = %0,5)."""
    return esik_sn / oran_farki


def olcu_suresi_sn(bpm: float, olcu: int, vurus_olcu: int = 4) -> float:
    return olcu * vurus_olcu * 60.0 / bpm


def varispeed_yarim_ton(oran: float) -> float:
    """Perde kilitsiz hızlandırmada (plak gibi) perde kayması: 12 * log2(r)."""
    return 12.0 * math.log2(oran)


def ishizaki_rahatsizlik(f: float, a: float = 0.765, b: float = 1.000) -> float:
    """Ishizaki ve ark. 2009, denklem 1: f>1 için a(f−1), f<1 için b(1/f−1)."""
    if f > 1:
        return a * (f - 1)
    if f < 1:
        return b * (1 / f - 1)
    return 0.0


def camelot_yarim_ton(adim: int) -> int:
    """Camelot tekerleğinde aynı harfte +1 adım = beşli yukarı = +7 yarım ton (mod 12)."""
    return (7 * adim) % 12


# I-071: 128 BPM'de 0,1 BPM fark, 60 sn üst üste binme → ~46,9 ms (kitabın §8 iddiası 47 ms).
k = faz_kaymasi_sn(128.0, 0.1, 60.0)
assert abs(k - 0.0468) < 0.0005, k

# I-072: ≤ 10 ms için en uzun ortak süre; 16 ölçü (128 BPM) için izin verilen oran farkı.
assert abs(en_uzun_ortusme_sn(0.005) - 2.0) < 1e-9
assert abs(en_uzun_ortusme_sn(0.001) - 10.0) < 1e-9
t16 = olcu_suresi_sn(128.0, 16)
assert abs(t16 - 30.0) < 1e-9
izin = 0.010 / t16  # oran farkı
assert abs(izin * 100 - 0.0333) < 0.001  # yüzde
assert abs(izin * 128.0 - 0.0427) < 0.001  # BPM

# I-073: varispeed perde kayması.
assert abs(varispeed_yarim_ton(1.01) - 0.172) < 0.001
assert abs(varispeed_yarim_ton(1.02) - 0.343) < 0.001
assert abs(varispeed_yarim_ton(1.08) - 1.332) < 0.001

# I-074: Ishizaki rahatsızlık işlevi ve ortada buluşma.
assert abs(ishizaki_rahatsizlik(1.08) - 0.0612) < 1e-4
assert abs(ishizaki_rahatsizlik(0.92) - 0.0870) < 1e-3
orta = math.sqrt(1.08)  # iki parça geometrik ortada buluşursa her biri bu oranla gerilir
assert abs((orta - 1) * 100 - 3.92) < 0.01

# I-075: Camelot adımlarının yarım ton karşılığı.
assert camelot_yarim_ton(1) == 7  # beşli
assert camelot_yarim_ton(2) == 2  # tam ton ("Energy Boost" +2)
assert camelot_yarim_ton(-5) == 1  # −5 adım = +1 yarım ton (Mixed In Key'in riskli hamlesi)

# I-076: ölçü → saniye.
assert abs(olcu_suresi_sn(128.0, 8) - 15.0) < 1e-9
assert abs(olcu_suresi_sn(128.0, 32) - 60.0) < 1e-9
assert abs(olcu_suresi_sn(174.0, 16) - 22.07) < 0.01
