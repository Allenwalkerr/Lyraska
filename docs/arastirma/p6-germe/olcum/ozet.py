"""P6 zaman germe ölçümü: ham sonuçlardan ön kayıttaki (../ON-KAYIT.md §5–6) kabul ve seçim.

Kullanım: python3 -I ozet.py <calisma_klasoru>
Okur: <calisma>/sonuc/ham.jsonl, basarim.json (varsa), benzerlik.json (varsa).
Yazar: <calisma>/sonuc/ozet.json ve stdout'a Markdown tabloları.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from olc import BILGI, BIRINCIL, MUZIK  # noqa: E402

ADAY = ("rb-r3", "rb-r2", "ss", "ss-ucuz", "bungee", "ts")
BILGI_ADAY = ("ss-0.1.3",)
KESIF = ("rb-r3-birlikte", "rb-r2-birlikte")
KONTROL = ("vs", "pv", "ola")
PERDE = ("s1_110", "s1_440", "s1_2000", "s2_harmonik")
TOHUM = 20261113


def yukle(calisma):
    R = [json.loads(s) for s in open(calisma / "sonuc" / "ham.jsonl")]
    kp = calisma / "sonuc" / "kesif.jsonl"
    if kp.exists():  # keşif adayları (ön kayıt dışı): tabloya girer, seçime girmez
        R += [json.loads(s) for s in open(kp)]
    idx = {(r["aday"], r["girdi"], r["T"]): r for r in R}
    rp = calisma / "sonuc" / "renk.jsonl"
    if rp.exists():  # D2 düzeltilmiş bantlarla (renk.py; SONUC.md sapma 7): ilk koşunun renk_db'sinin yerine geçer
        for s in open(rp):
            d = json.loads(s)
            r = idx.get((d["aday"], d["girdi"], d["T"]))
            if r is not None:
                r["renk_db_ilk"] = r.get("renk_db")
                r["renk_db"], r["renk_genis_db"] = d["renk_db"], d["renk_genis_db"]
    return R, idx


def deger(idx, a, g, T, k):
    r = idx.get((a, g, T))
    return np.nan if r is None or k not in r else r[k]


def muzik_ort(idx, a, Ts, k):
    return float(np.nanmean([deger(idx, a, g, T, k) for g in MUZIK for T in Ts]))


def parca_ort(idx, a, Ts, k):
    """Parça başına (oranlar üzerinden) ortalama: bootstrap için."""
    return np.array([np.nanmean([deger(idx, a, g, T, k) for T in Ts]) for g in MUZIK])


def main():
    calisma = Path(sys.argv[1])
    R, idx = yukle(calisma)
    hatalar = [r for r in R if "hata" in r]
    bas_p = calisma / "sonuc" / "basarim.json"
    basarim = json.loads(bas_p.read_text()) if bas_p.exists() else []
    hepsi = ADAY + BILGI_ADAY + KESIF + KONTROL
    alt, ust = [T for T in BIRINCIL if T < 1], [T for T in BIRINCIL if T > 1]

    # Geçerlilik kuralı (§2): pv ve ola, iki yönde de bütün adaylardan kötü mü?
    yon = {"lmd_db": +1, "renk_db": +1, "gecici_korunum": -1, "icc_hata": +1}
    gecerlilik = {}
    for k, s in yon.items():
        ok = True
        ayrinti = {}
        for ad, Ts in (("T<1", alt), ("T>1", ust)):
            ad_v = {a: muzik_ort(idx, a, Ts, k) for a in ADAY + ("pv", "ola")}
            en_kotu_aday = max(ad_v[a] * s for a in ADAY) * s
            kontrol_iyi = min(ad_v["pv"] * s, ad_v["ola"] * s) * s
            iyi = (kontrol_iyi > en_kotu_aday) if s > 0 else (kontrol_iyi < en_kotu_aday)
            ayrinti[ad] = {"en_kotu_aday": en_kotu_aday, "kontrollerin_iyisi": kontrol_iyi, "gecerli": bool(iyi)}
            ok &= bool(iyi)
        gecerlilik[k] = {"gecerli": ok, **ayrinti}

    # Aday başına özet (birincil oranlar).
    tablo = {}
    for a in hepsi:
        z = [deger(idx, a, "s3_tik", T, "gecikme_ms") for T in BIRINCIL]
        perde = [abs(deger(idx, a, g, T, "perde_sent")) for g in PERDE for T in BIRINCIL]
        c3_T = [np.nanmean([deger(idx, a, g, T, "gecici_korunum") for g in MUZIK]) for T in BIRINCIL]
        d2_T = [np.nanmean([deger(idx, a, g, T, "renk_db") for g in MUZIK]) for T in BIRINCIL]
        e2_T = [np.nanmean([abs(deger(idx, a, g, T, "yan_orta_db")) for g in MUZIK]) for T in BIRINCIL]
        f1 = [b["rtf"] for b in basarim if b["aday"] == a]
        tablo[a] = {
            "A_oynama_p95_ms": float(np.nanmax([deger(idx, a, "s3_tik", T, "oynama_p95_ms") for T in BIRINCIL])),
            "A_oynama_max_ms": float(np.nanmax([deger(idx, a, "s3_tik", T, "oynama_max_ms") for T in BIRINCIL])),
            "A_oran_hatasi": float(np.nanmax([deger(idx, a, "s3_tik", T, "oran_hatasi") for T in BIRINCIL])),
            "A_gecikme_ort_ms": float(np.nanmedian(z)),
            "A_gecikme_yayilim_ms": float(np.nanmax(z) - np.nanmin(z)),
            "A_davul_oynama_p95_ms": float(
                np.nanmax([deger(idx, a, "s4_davul", T, "davul_oynama_p95_ms") for T in BIRINCIL])
            ),
            "B_perde_max_sent": float(np.nanmax(perde)),
            "B_titreme_max_db": float(
                np.nanmax([deger(idx, a, g, T, "titreme_db") for g in PERDE for T in BIRINCIL])
            ),
            "C1_bulasma_db": float(np.nanmean([deger(idx, a, "s3_tik", T, "bulasma_db") for T in BIRINCIL])),
            "C2_tepe_db": float(np.nanmean([deger(idx, a, "s3_tik", T, "tepe_db") for T in BIRINCIL])),
            "C3_gecici_min_T": float(np.nanmin(c3_T)),
            "C3_gecici_ort": float(np.nanmean(c3_T)),
            "C4_onset_f": muzik_ort(idx, a, BIRINCIL, "onset_f"),
            "D1_lmd_db": muzik_ort(idx, a, BIRINCIL, "lmd_db"),
            "D1_lmd_T<1": muzik_ort(idx, a, alt, "lmd_db"),
            "D1_lmd_T>1": muzik_ort(idx, a, ust, "lmd_db"),
            "D1_lmd_bilgi": muzik_ort(idx, a, BILGI, "lmd_db"),
            "D1_lmd_T1": muzik_ort(idx, a, (1.0,), "lmd_db"),
            "D2_renk_max_T_db": float(np.nanmax(d2_T)),
            "D2_renk_max_parca_db": float(
                np.nanmax([deger(idx, a, g, T, "renk_db") for g in MUZIK for T in BIRINCIL])
            ),
            "D2_genis_max_parca_db": float(
                np.nanmax([deger(idx, a, g, T, "renk_genis_db") for g in MUZIK for T in BIRINCIL])
            ),
            "E1_icc_hata": muzik_ort(idx, a, BIRINCIL, "icc_hata"),
            "E2_yan_orta_max_T_db": float(np.nanmax(e2_T)),
            "E2_yan_orta_max_parca_db": float(
                np.nanmax([abs(deger(idx, a, g, T, "yan_orta_db")) for g in MUZIK for T in BIRINCIL])
            ),
            "E3_sizinti_db": float(np.nanmax([deger(idx, a, "s5_stereo", T, "sizinti_db") for T in BIRINCIL])),
            "F1_rtf": float(max(f1)) if f1 else None,
            "F2_en_kotu_blok_ms": float(max(b["en_kotu_blok_ms"] for b in basarim if b["aday"] == a))
            if f1
            else None,
            "F3_bellek_mb": max((b["bellek_mb"] for b in basarim if b["aday"] == a and b["bellek_mb"] is not None), default=None),
            "F4_api_gecikme_ms": float(basarim[[b["aday"] for b in basarim].index(a)]["gecikme_ms"]) if f1 else None,
        }

    # Kabul (§5) ve seçim (§6). Ön kayıt D2 ve E2'de parçaların nasıl birleştirileceğini yazmıyor (C3'te yazıyor):
    # iki okuma da hesaplanır. "parca_ortalamasi": her oranda 11 parçanın ortalaması (bu betiğin ilk hali, sonuçlardan
    # önce yazıldı); "parca_parca": her koşu (parça × oran) ayrı ayrı kurala uyar (ön kaydın harfiyen okuması).
    def karar(okuma):
        d2k = "D2_renk_max_T_db" if okuma == "parca_ortalamasi" else "D2_renk_max_parca_db"
        e2k = "E2_yan_orta_max_T_db" if okuma == "parca_ortalamasi" else "E2_yan_orta_max_parca_db"
        # Kabul (§5); geçersiz ölçü eleme için kullanılmaz.
        kural = {
            "A": lambda t: t["A_oynama_p95_ms"] <= 5 and t["A_oynama_max_ms"] <= 10 and t["A_oran_hatasi"] <= 2e-4,
            "A/F4": lambda t: t["A_gecikme_yayilim_ms"] <= 1,
            "B": lambda t: t["B_perde_max_sent"] <= 5,
            "C3": lambda t: t["C3_gecici_min_T"] >= 0.75,
            "D2": lambda t: t[d2k] <= 2,
            "E2": lambda t: t[e2k] <= 1,
            "F1": lambda t: t["F1_rtf"] is not None and t["F1_rtf"] <= 0.10,
        }
        olcu_gecerli = {"C3": gecerlilik["gecici_korunum"]["gecerli"], "D2": gecerlilik["renk_db"]["gecerli"]}
        kabul = {}
        for a in ADAY + BILGI_ADAY + KESIF:
            k = {}
            for ad, f in kural.items():
                if ad in olcu_gecerli and not olcu_gecerli[ad]:
                    k[ad] = "geçersiz ölçü (bilgi)"
                    continue
                k[ad] = "geçti" if f(tablo[a]) else "KALDI"
            kabul[a] = k
        gecen = [a for a in ADAY if all(v != "KALDI" for v in kabul[a].values())]

        # Seçim (§6).
        secim = {"gecenler": gecen}
        sira_olcu = [m for m in ("lmd_db", "gecici_korunum", "icc_hata") if gecerlilik[m]["gecerli"]]
        secim["kullanilan_olculer"] = sira_olcu
        if len(gecen) >= 1 and sira_olcu:
            birincil = sira_olcu[0]
            s = -1 if birincil == "gecici_korunum" else 1
            sira = sorted(gecen, key=lambda a: s * muzik_ort(idx, a, BIRINCIL, birincil))
            secim["sira"] = sira
            adimlar = []
            if len(sira) >= 2:
                a1, a2 = sira[0], sira[1]
                rng = np.random.default_rng(TOHUM)
                for m in sira_olcu:
                    s = -1 if m == "gecici_korunum" else 1
                    x1, x2 = parca_ort(idx, a1, BIRINCIL, m), parca_ort(idx, a2, BIRINCIL, m)
                    d = s * (x2 - x1)  # > 0: a1 daha iyi
                    bs = np.array([d[rng.integers(0, len(d), len(d))].mean() for _ in range(10000)])
                    lo, hi = np.percentile(bs, [2.5, 97.5])
                    goreli = float(d.mean() / abs(x1.mean()))
                    ayrisiyor = (lo > 0 or hi < 0) and abs(goreli) >= 0.03
                    adimlar.append(
                        {
                            "olcu": m,
                            "a1": a1,
                            "a2": a2,
                            "a1_ort": float(x1.mean()),
                            "a2_ort": float(x2.mean()),
                            "fark_ort": float(d.mean()),
                            "ga95": [float(lo), float(hi)],
                            "goreli": goreli,
                            "ayrisiyor": bool(ayrisiyor),
                        }
                    )
                    if ayrisiyor:
                        secim["secilen"] = a1 if d.mean() > 0 else a2
                        break
                else:
                    secim["secilen"] = None  # eşdeğer: tümleştirme maliyeti belirler (elle, SONUC.md)
            else:
                secim["secilen"] = sira[0]
            secim["adimlar"] = adimlar

        return kabul, secim

    kararlar = {o: karar(o) for o in ("parca_ortalamasi", "parca_parca")}
    kabul, secim = kararlar["parca_ortalamasi"]

    ben_p = calisma / "sonuc" / "benzerlik.json"
    out = {
        "gecerlilik": gecerlilik,
        "tablo": tablo,
        "kabul": kabul,
        "secim": secim,
        "kararlar": {o: {"kabul": k, "secim": sc} for o, (k, sc) in kararlar.items()},
        "hatalar": hatalar,
        "benzerlik": json.loads(ben_p.read_text()) if ben_p.exists() else None,
    }
    (calisma / "sonuc" / "ozet.json").write_text(json.dumps(out, indent=1, ensure_ascii=False))

    # Ekrana kısa tablolar.
    print(f"hatalı koşu: {len(hatalar)}")
    for h in hatalar[:10]:
        print("  ", h["aday"], h["girdi"], h["T"], h["hata"][:120])
    print("\n## Geçerlilik")
    for k, v in gecerlilik.items():
        print(k, v)
    anahtar = list(next(iter(tablo.values())).keys())
    print("\n## Tablo")
    print("| ölçü | " + " | ".join(hepsi) + " |")
    for k in anahtar:
        hucre = []
        for a in hepsi:
            v = tablo[a][k]
            hucre.append("—" if v is None or (isinstance(v, float) and np.isnan(v)) else f"{v:.4g}")
        print(f"| {k} | " + " | ".join(hucre) + " |")
    for o, (kb, sc) in kararlar.items():
        print(f"\n## Kabul ({o})")
        for a, k in kb.items():
            print(a, k)
        print(f"\n## Seçim ({o})")
        print(json.dumps(sc, indent=1, ensure_ascii=False))
    # Oran oran D1 ve C3 (SONUC.md için)
    print("\n## D1 oran oran (müzik ortalaması)")
    Ts = sorted(BIRINCIL + BILGI + (1.0,))
    print("| aday | " + " | ".join(f"{T:.2f}" for T in Ts) + " |")
    for a in hepsi:
        print(f"| {a} | " + " | ".join(f"{muzik_ort(idx, a, (T,), 'lmd_db'):.2f}" for T in Ts) + " |")
    print("\n## C3 oran oran")
    for a in hepsi:
        print(f"| {a} | " + " | ".join(f"{muzik_ort(idx, a, (T,), 'gecici_korunum'):.3f}" for T in Ts) + " |")
    print("\n## D1 parça parça (birincil ortalama)")
    print("| aday | " + " | ".join(MUZIK) + " |")
    for a in hepsi:
        print(f"| {a} | " + " | ".join(f"{v:.2f}" for v in parca_ort(idx, a, BIRINCIL, "lmd_db")) + " |")


if __name__ == "__main__":
    main()
