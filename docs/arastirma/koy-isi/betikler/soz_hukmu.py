"""Söz hizalamasının şarkı hükmünü soz-satirlari.csv üzerinde ölçer.

Çalıştırma (depo kökünden): python3 -I docs/arastirma/koy-isi/betikler/soz_hukmu.py [tarama]

Gerçek: şarkıdaki altyazı karşılaştırılan satırların ortanca |fark_sn|'i.
  iyi  : ortanca <= 0,5 sn
  kotu : ortanca  > 1,0 sn
  orta : arası (karışıklık tablosunda ayrı sütun)
Aynı kaydın iki biçimi (m4a / mka) tek şarkı sayılır. Ayar / sınama ayrımı dosya adının
(uzantısız) CRC32'sinin çift / tek olmasına göre deterministiktir.
"""

import collections
import csv
import itertools
import os
import statistics as st
import sys
import zlib

CSV = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "soz-satirlari.csv")


def load():
    by_file = collections.defaultdict(list)
    with open(CSV, encoding="utf-8", newline="") as fh:
        for x in csv.DictReader(fh):
            by_file[x["dosya"]].append(x)
    unique = {}
    for f, v in by_file.items():
        unique.setdefault(os.path.splitext(f)[0], v)
    songs = []
    for k, v in unique.items():
        errs = [abs(float(x["fark_sn"])) for x in v if x["fark_sn"] != ""]
        if len(errs) < 3:
            continue
        med = st.median(errs)
        truth = "iyi" if med <= 0.5 else ("kotu" if med > 1.0 else "orta")
        conf = [0.0 if x["isaret"] == "yok" else float(x["guven"]) for x in v]
        split = "ayar" if zlib.crc32(k.encode()) % 2 == 0 else "sinama"
        songs.append(
            {"ad": k, "gercek": truth, "guven": conf, "bolum": split, "dosya_hukmu": v[0]["sarki_hukmu"]}
        )
    return songs


def verdict(conf, line_t=0.5, frac=0.5, weak=0.225):
    """Programdaki kural: şüpheli satır payı > frac ise Unaligned."""
    n = len(conf)
    doubtful = sum(1 for z in conf if z < line_t)
    if doubtful / n > frac:
        return "Unaligned"
    return "Partly" if any(z < weak for z in conf) else "Good"


def table(songs, **kw):
    c = collections.Counter()
    for s in songs:
        c[(s["gercek"], verdict(s["guven"], **kw))] += 1
    return c


def show(songs, label, **kw):
    c = table(songs, **kw)
    print(f"{label} {kw}")
    for t in ("iyi", "orta", "kotu"):
        print(
            f"  gercek {t:5}: Good {c[(t,'Good')]:3}  Partly {c[(t,'Partly')]:3}  Unaligned {c[(t,'Unaligned')]:3}"
        )


def rates(songs, **kw):
    c = table(songs, **kw)
    good_total = sum(v for (t, _), v in c.items() if t == "iyi")
    bad_total = sum(v for (t, _), v in c.items() if t == "kotu")
    wrong_unaligned = c[("iyi", "Unaligned")] / max(good_total, 1)
    wrong_accept = (c[("kotu", "Good")] + c[("kotu", "Partly")]) / max(bad_total, 1)
    return wrong_unaligned, wrong_accept


if __name__ == "__main__":
    songs = load()
    print(len(songs), collections.Counter(s["gercek"] for s in songs), collections.Counter(s["bolum"] for s in songs))
    for part in ("ayar", "sinama", None):
        sub = [s for s in songs if part is None or s["bolum"] == part]
        print(f"== {part or 'hepsi'} ({len(sub)} şarkı)")
        show(sub, "mevcut kural")
    if "auc" in sys.argv[1:]:
        # Şarkı düzeyi ölçütlerin iyiyi kötüden ayırma gücü (AUC; 0,5 = şans).
        two = [s for s in songs if s["gercek"] != "orta"]
        feats = {
            "pay_guven>=0.5": lambda g: sum(z >= 0.5 for z in g) / len(g),
            "pay_guven>=0.9": lambda g: sum(z >= 0.9 for z in g) / len(g),
            "pay_guven>0": lambda g: sum(z > 0 for z in g) / len(g),
            "ortalama": lambda g: st.mean(g),
            "ortanca": lambda g: st.median(g),
        }
        for name, f in feats.items():
            a = [f(s["guven"]) for s in two if s["gercek"] == "iyi"]
            b = [f(s["guven"]) for s in two if s["gercek"] == "kotu"]
            auc = sum((x > y) + 0.5 * (x == y) for x in a for y in b) / len(a) / len(b)
            print(f"AUC {name}: {auc:.3f}")
    if "tara" in sys.argv[1:]:
        tune = [s for s in songs if s["bolum"] == "ayar"]
        test = [s for s in songs if s["bolum"] == "sinama"]
        print("== tarama (line_t, frac, weak değişmez): ayar'da iyiye Unaligned / kötüye kabul")
        res = []
        for lt, fr in itertools.product(
            [0.1, 0.225, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8], [0.5, 0.6, 0.7, 0.8, 0.9, 0.95]
        ):
            a = rates(tune, line_t=lt, frac=fr)
            b = rates(test, line_t=lt, frac=fr)
            res.append((lt, fr, a, b))
            print(f"  line_t={lt:5} frac={fr:4}  ayar: {a[0]:.2f}/{a[1]:.2f}  sinama: {b[0]:.2f}/{b[1]:.2f}")
