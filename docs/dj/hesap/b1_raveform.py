#!/usr/bin/env python3
"""Aşama B1: Raveform'un hazır sayılarıyla (ses yok) DJ geçiş ölçümleri ve "DJ imzası" sınaması.

Girdi: Raveform zip'i (huggingface.co/datasets/taejunkim/raveform, CC BY 4.0, SHA-256 çıktıda). Depoya girmez; yolu
argüman olarak verilir; zip açılmadan içinden okunur. Çıktı: küçük özet JSON (depoya girer) ve ekrana özet.

    nice -n 19 python3 -I docs/dj/hesap/b1_raveform.py <raveform.zip> docs/dj/veri/b1-ozet.json

Tanımlar (denklemler ve gerekçe: B1-SONUCLAR.md §1). Raveform'un hizalaması bir parçanın mix'te duyulduğu ilk ve son
vuruşu verir (mixin, mixout). Tracklist'te art arda gelen ve ikisi de hizalanmış p (önceki), n (sonraki) için:
  O = mixout_beat(p) − mixin_beat(n)              [mix vuruşu]  örtüşme: iki parçanın birlikte duyulduğu süre
  d16 = min(O mod 16, 16 − O mod 16)              [vuruş]       4 ölçülük katlara uzaklık (d32 benzer)
  r = matched_time_track / matched_time_mix       [oran]        DJ'in hız değişimi (1,02 = %2 hızlı)
  BPM_mix = 60 / ortanca(mix vuruş aralığı)       [BPM]         parçanın mix'te çaldığı aralıkta
  kullanım = (mixout_time_track − mixin_time_track) / parça süresi
"""

import hashlib
import io
import json
import math
import re
import sys
import zipfile
from collections import defaultdict

import numpy as np

RNG = np.random.default_rng(20261107)
BAS = "raveform/"
O_UST = 512  # vuruş; daha uzun örtüşme hizalama hatası sayılır


def dj_adi(baslik):
    """MixesDB başlığı 'YYYY-AA-GG - DJ @ Mekân' ya da 'YYYY-AA-GG - DJ - Program'."""
    m = re.match(r"^\d{4}(?:-[\dX]{2}){0,2} - (.+?)(?: @ | - |$)", baslik)
    if not m:
        return None
    ad = m.group(1).strip()
    if "," in ad or re.search(r"\b(b2b|B2B|vs\.?|feat\.?)\b", ad):
        return None  # ortak ya da konuklu set: tek bir DJ'e yazılamaz
    return ad


def mix_bpm(beats, t0, t1):
    b = beats[(beats >= t0) & (beats <= t1)]
    return 60.0 / float(np.median(np.diff(b))) if len(b) >= 9 else math.nan


def f_olcusu(tahmin, gercek, tol=0.07):
    """Vuruş F-ölçüsü (±70 ms, açgözlü bire bir eşleme) ve eşleşenlerin mutlak hataları (sn)."""
    if len(tahmin) == 0 or len(gercek) == 0:
        return 0.0, []
    j = np.searchsorted(gercek, tahmin)
    hatalar, kullanildi = [], set()
    for k, t in enumerate(tahmin):
        en, en_i = None, None
        for i in (j[k] - 1, j[k]):
            if 0 <= i < len(gercek) and i not in kullanildi:
                d = abs(t - gercek[i])
                if en is None or d < en:
                    en, en_i = d, i
        if en is not None and en <= tol:
            kullanildi.add(en_i)
            hatalar.append(en)
    tp = len(hatalar)
    p, r = tp / len(tahmin), tp / len(gercek)
    return (0.0 if tp == 0 else 2 * p * r / (p + r)), hatalar


def kume_bootstrap(gruplar, istatistik, n=1000):
    """Mix'leri yeniden örnekleyen %95 güven aralığı (geçişler aynı mix içinde bağımsız değil)."""
    gruplar = [g for g in gruplar if len(g)]
    sonuc = []
    for _ in range(n):
        sec = RNG.integers(0, len(gruplar), len(gruplar))
        sonuc.append(istatistik(np.concatenate([gruplar[i] for i in sec])))
    return [float(np.percentile(sonuc, 2.5)), float(np.percentile(sonuc, 97.5))]


def rayleigh(x, periyot):
    """Dairesel yığılma: R = |ortalama e^{2πi x/T}|, z = nR², p ≈ e^{−z} (büyük n)."""
    if len(x) == 0:
        return {"R": math.nan, "p": math.nan}
    R = abs(np.mean(np.exp(2j * np.pi * np.asarray(x) / periyot)))
    z = len(x) * R * R
    return {"R": float(R), "z": float(z), "p": float(math.exp(-z))}


def cumle_payi(o, periyot, tol=2):
    o = np.asarray(o)
    d = np.minimum(o % periyot, periyot - o % periyot)
    return float(np.mean(d <= tol)) if len(o) else math.nan


def main(zip_yolu, cikti):
    z = zipfile.ZipFile(zip_yolu)
    adlar = set(z.namelist())

    def jsonl(ad):
        with z.open(BAS + ad) as f:
            return [json.loads(s) for s in io.TextIOWrapper(f, encoding="utf-8") if s.strip()]

    mixes = jsonl("mixes.jsonl")
    tracks = {t["id"]: t for t in jsonl("tracks.jsonl")}
    segs = json.loads(z.read(BAS + "structures/segments.json"))
    yapi = {s["id"]: s for s in segs}
    elle_onbellek = {}

    def track_beats(tid):
        ad = f"{BAS}beats/tracks/{tid}.beat.json"
        return np.array(json.loads(z.read(ad))["beats"]) if ad in adlar else None

    def elle_beats(key):
        if key not in elle_onbellek:
            t, d = [], []
            for s in z.read(f"{BAS}structures/beats/{key}.beat.csv").decode().splitlines()[1:]:
                a = s.split(",")
                t.append(float(a[0]))
                d.append(int(a[1]))
            elle_onbellek[key] = (np.array(t), np.array(d))
        return elle_onbellek[key]

    G, mix_ozet = [], {}
    zaman_damgasi, hiz_tutarlilik = [], []
    cift_toplam = cift_bitisik = 0
    for m in mixes:
        ad = f"{BAS}alignments/{m['id']}.align.jsonl"
        if ad not in adlar:
            continue
        with z.open(ad) as f:
            hz = [json.loads(s) for s in io.TextIOWrapper(f, encoding="utf-8") if s.strip()]
        hz = [h for h in hz if h["matched_beats"] >= 32 and h["matched_time_mix"] > 0]
        hz.sort(key=lambda h: h["mixin_time_mix"])
        mbeats = np.array(json.loads(z.read(f"{BAS}beats/mixes/{m['id']}.beat.json"))["beats"])
        sira, dakika = {}, {}
        for i, t in enumerate(m["tracklist"]):
            if t["id"] and t["id"] not in sira:
                sira[t["id"]] = i
            d = re.match(r"^\[(?:(\d+):)?(\d+)\]", t["title"])
            if d and t["id"]:
                dakika[t["id"]] = (int(d.group(1) or 0) * 60 + int(d.group(2))) * 60.0
        noktalar = []
        for h in hz:
            h["r"] = h["matched_time_track"] / h["matched_time_mix"]
            h["bpm_mix"] = mix_bpm(mbeats, h["mixin_time_mix"], h["mixout_time_mix"])
            noktalar.append(((h["mixin_time_mix"] + h["mixout_time_mix"]) / 2, h["bpm_mix"]))
            if h["track_id"] in dakika:
                zaman_damgasi.append(h["mixin_time_mix"] - dakika[h["track_id"]])
            tb = track_beats(h["track_id"])
            if tb is not None and not math.isnan(h["bpm_mix"]):
                bt = tb[(tb >= h["mixin_time_track"]) & (tb <= h["mixout_time_track"])]
                if len(bt) > 8:
                    hiz_tutarlilik.append(100 * (h["r"] - h["bpm_mix"] / (60.0 / float(np.median(np.diff(bt))))))
        for p, n in zip(hz, hz[1:]):
            cift_toplam += 1
            if sira.get(n["track_id"], -9) != sira.get(p["track_id"], -99) + 1:
                continue  # arada tanınmamış parça olabilir: komşu değil
            cift_bitisik += 1
            g = {
                "mix": m["id"],
                "O": p["mixout_beat_mix"] - n["mixin_beat_mix"],
                "O_sn": p["mixout_time_mix"] - n["mixin_time_mix"],
                "r_n": n["r"],
                "dbpm": n["bpm_mix"] - p["bpm_mix"],
                "p": p,
                "n": n,
            }
            bp, bn = p["bpm_mix"] / p["r"], n["bpm_mix"] / n["r"]
            if bp > 0 and bn > 0:
                k = math.log2(bn / bp)
                g["orijinal_fark_yuzde"] = 100 * (2 ** abs(k - round(k)) - 1)
            G.append(g)
        bn_ = [(t, b) for t, b in noktalar if not math.isnan(b)]
        egim = float(np.polyfit(np.array([t for t, _ in bn_]) / 3600.0, [b for _, b in bn_], 1)[0]) if len(bn_) >= 5 else math.nan
        sanatci = [t["title"].split("] ", 1)[-1].split(" - ")[0].strip().lower() for t in m["tracklist"]]
        mix_ozet[m["id"]] = {
            "dj": dj_adi(m["title"]),
            "kulup": " @ " in m["title"],
            "parca_saat": len(hz) / max(m["duration"] / 3600.0, 1e-6),
            "bpm_egim": egim,
            "bpm_ort": float(np.mean([b for _, b in bn_])) if bn_ else math.nan,
            "sanatci_tekil": len(set(sanatci)) / max(len(sanatci), 1),
        }

    # ---------- Genel dağılımlar ----------
    O = np.array([g["O"] for g in G])
    harman = [g for g in G if 0 < g["O"] <= O_UST]
    Oh = np.array([g["O"] for g in harman])
    Oc = Oh[Oh >= 16]
    mixe = defaultdict(list)
    for g in G:
        mixe[g["mix"]].append(g)

    def gruplu(fn, kosul=lambda g: True):
        return [np.array([fn(g) for g in v if kosul(g)], dtype=float) for v in mixe.values()]

    sapma = np.array([abs(g["r_n"] - 1) * 100 for g in G])
    dbpm = np.array([abs(g["dbpm"]) for g in G if not math.isnan(g["dbpm"])])
    ofark = np.array([g["orijinal_fark_yuzde"] for g in G if "orijinal_fark_yuzde" in g])
    kullan, giris = [], []
    for g in G:
        t = tracks.get(g["n"]["track_id"])
        if t and t.get("duration"):
            kullan.append((g["n"]["mixout_time_track"] - g["n"]["mixin_time_track"]) / t["duration"])
            giris.append(g["n"]["mixin_time_track"] / t["duration"])
    genel = {
        "mix_sayisi": len(mixe),
        "cift_hizali_ardisik": cift_toplam,
        "cift_tracklistte_bitisik": cift_bitisik,
        "ortusme_pozitif_pay": float(np.mean(O > 0)),
        "ortusme_ust_sinir_disi_pay": float(np.mean(O > O_UST)),
        "O_harman_n": len(Oh),
        "O_harman_ortanca_vurus": float(np.median(Oh)),
        "O_harman_ortanca_gu95": kume_bootstrap(gruplu(lambda g: g["O"], lambda g: 0 < g["O"] <= O_UST), np.median),
        "O_harman_ceyrekler_vurus": [float(np.percentile(Oh, q)) for q in (10, 25, 50, 75, 90)],
        "O_harman_ortanca_sn": float(np.median([g["O_sn"] for g in harman])),
        "cumle_n_O16ustu": len(Oc),
        "kalan32_histogram": np.bincount((Oc % 32).astype(int), minlength=32).tolist(),
        "cumle16_pay_tol2": cumle_payi(Oc, 16),
        "cumle16_sans": 5 / 16,
        "cumle16_gu95": kume_bootstrap(
            gruplu(lambda g: cumle_payi([g["O"]], 16), lambda g: 16 <= g["O"] <= O_UST), np.mean
        ),
        "cumle32_pay_tol2": cumle_payi(Oc, 32),
        "cumle32_sans": 5 / 32,
        "rayleigh_16": rayleigh(Oc, 16),
        "rayleigh_32": rayleigh(Oc, 32),
        "rayleigh_8": rayleigh(Oc, 8),
        "hiz_sapma_ortanca_yuzde": float(np.median(sapma)),
        "hiz_5ten_az_pay": float(np.mean(sapma < 5)),
        "hiz_10dan_az_pay": float(np.mean(sapma < 10)),
        "hiz_20den_az_pay": float(np.mean(sapma < 20)),
        "ardisik_mix_bpm_farki_ortanca": float(np.median(dbpm)),
        "ardisik_mix_bpm_farki_p90": float(np.percentile(dbpm, 90)),
        "orijinal_tempo_farki_ortanca_yuzde": float(np.median(ofark)),
        "orijinal_tempo_farki_p90_yuzde": float(np.percentile(ofark, 90)),
        "orijinal_tempo_8den_az_pay": float(np.mean(ofark < 8)),
        "kullanim_ortanca": float(np.median(kullan)),
        "giris_konumu_ortanca": float(np.median(giris)),
    }

    # ---------- Yöntem doğrulaması ----------
    dogrulama = {}
    fler, hatalar = [], []
    for s in segs:
        tb = track_beats(s["id"])
        if tb is None:
            continue
        f, h = f_olcusu(tb, elle_beats(s["key"])[0])
        fler.append(f)
        hatalar.extend(h)
    dogrulama["V1_parca"] = len(fler)
    dogrulama["V1_vurus_F_ortalama"] = float(np.mean(fler))
    dogrulama["V1_vurus_F_ortanca"] = float(np.median(fler))
    dogrulama["V1_F_090_alti_pay"] = float(np.mean(np.array(fler) < 0.9))
    dogrulama["V1_eslesen_hata_ortanca_ms"] = 1000 * float(np.median(hatalar))
    dogrulama["V1_eslesen_hata_p95_ms"] = 1000 * float(np.percentile(hatalar, 95))
    ht = np.abs(np.array(hiz_tutarlilik))
    dogrulama["V2_n"] = len(ht)
    dogrulama["V2_fark_mutlak_ortanca_yuzde"] = float(np.median(ht))
    dogrulama["V2_1den_az_pay"] = float(np.mean(ht < 1))
    zd = np.array(zaman_damgasi)
    dogrulama["V3_n"] = len(zd)
    dogrulama["V3_fark_ortanca_sn"] = float(np.median(zd))
    dogrulama["V3_fark_mutlak_ortanca_sn"] = float(np.median(np.abs(zd)))
    for w in (30, 60, 120):
        dogrulama[f"V3_{w}sn_icinde_pay"] = float(np.mean(np.abs(zd) <= w))

    # ---------- Elle yapı etiketli parçalarda giriş ve çıkış konumu ----------
    def konum(tid, t_track):
        s = yapi.get(tid)
        if not s:
            return None
        et, db = elle_beats(s["key"])
        i = int(np.argmin(np.abs(et - t_track)))
        sinir = np.array([x["start"] for x in s["sections"] if x["name"] not in ("start", "end")])
        etiket = next((x["name"] for x in s["sections"] if x["start"] <= t_track < x["end"]), None)
        v = 60.0 / s["average_bpm"]
        if not len(sinir):
            return None
        rasgele = et[RNG.integers(0, len(et), 200)]
        return {
            "olcu_basi": bool(db[i] == 1),
            "sinir_1": float(np.min(np.abs(sinir - t_track))) / v <= 1,
            "sans": float(np.mean([np.min(np.abs(sinir - x)) / v <= 1 for x in rasgele])),
            "etiket": etiket,
        }

    def konum_ozet(ks):
        ks = [k for k in ks if k]
        say = defaultdict(int)
        for k in ks:
            say[k["etiket"]] += 1
        return {
            "n": len(ks),
            "olcu_basi_pay": float(np.mean([k["olcu_basi"] for k in ks])),
            "olcu_basi_sans": 0.25,
            "sinira_1vurus_pay": float(np.mean([k["sinir_1"] for k in ks])),
            "sinira_1vurus_sans": float(np.mean([k["sans"] for k in ks])),
            "etiketler": {e: c / len(ks) for e, c in sorted(say.items(), key=lambda x: -x[1])},
        }

    yapi_konum = {
        "gelen_giris": konum_ozet([konum(g["n"]["track_id"], g["n"]["mixin_time_track"]) for g in G]),
        "giden_cikis": konum_ozet([konum(g["p"]["track_id"], g["p"]["mixout_time_track"]) for g in G]),
    }

    # ---------- DJ imzası ----------
    def sure(g):
        t = tracks.get(g["n"]["track_id"])
        return t["duration"] if t and t.get("duration") else None

    OZ = {
        "O_ortanca_olcu": lambda gs, mo: _ortanca([g["O"] / 4 for g in gs if 0 < g["O"] <= O_UST]),
        "harman_pay": lambda gs, mo: float(np.mean([g["O"] > 0 for g in gs])),
        "cumle16_pay": lambda gs, mo: cumle_payi([g["O"] for g in gs if 16 <= g["O"] <= O_UST], 16),
        "hiz_sapma_ortanca": lambda gs, mo: float(np.median([abs(g["r_n"] - 1) * 100 for g in gs])),
        "kullanim_ortanca": lambda gs, mo: _ortanca([(g["n"]["mixout_time_track"] - g["n"]["mixin_time_track"]) / sure(g) for g in gs if sure(g)]),
        "giris_konumu_ortanca": lambda gs, mo: _ortanca([g["n"]["mixin_time_track"] / sure(g) for g in gs if sure(g)]),
        "parca_saat": lambda gs, mo: mo["parca_saat"],
        "bpm_egim": lambda gs, mo: mo["bpm_egim"],
        "ardisik_bpm_farki": lambda gs, mo: _ortanca([abs(g["dbpm"]) for g in gs if not math.isnan(g["dbpm"])]),
        "sanatci_tekil": lambda gs, mo: mo["sanatci_tekil"],
        "bpm_ort": lambda gs, mo: mo["bpm_ort"],
    }
    GECIS = ["O_ortanca_olcu", "harman_pay", "cumle16_pay", "hiz_sapma_ortanca"]
    ZANAAT = [o for o in OZ if o != "bpm_ort"]
    satir = []
    for mid, gs in mixe.items():
        mo = mix_ozet[mid]
        if mo["dj"] and len(gs) >= 5:
            satir.append({"dj": mo["dj"], "kulup": mo["kulup"], **{o: fn(gs, mo) for o, fn in OZ.items()}})
    say = defaultdict(int)
    for s in satir:
        say[s["dj"]] += 1
    secilen = sorted(d for d, c in say.items() if c >= 8)
    satir = [s for s in satir if s["dj"] in secilen]

    def matris(oz, yalniz_kulup=False):
        sat = [s for s in satir if s["kulup"] or not yalniz_kulup]
        X = np.array([[s[o] for o in oz] for s in sat], dtype=float)
        y = np.array([secilen.index(s["dj"]) for s in sat])
        tam = ~np.isnan(X).any(axis=1)
        return X[tam], y[tam]

    imza = {"dj_esik_mix": 8, "mix_esik_gecis": 5, "dj_sayisi": len(secilen), "mix_sayisi": len(satir)}
    tek = {}
    for o in OZ:
        X, y = matris([o])
        F = _f_orani(X[:, 0], y)
        nul = np.array([_f_orani(X[:, 0], RNG.permutation(y)) for _ in range(2000)])
        tek[o] = {"F": float(F), "p": float((1 + np.sum(nul >= F)) / (1 + len(nul))), "icc": float(_icc(X[:, 0], y))}
    for sira_no, (o, v) in enumerate(sorted(tek.items(), key=lambda kv: kv[1]["p"]), 1):
        v["q_bh"] = float(min(1.0, v["p"] * len(tek) / sira_no))
    imza["ozellik_bazinda"] = tek

    def siniflandir(oz, yalniz_kulup=False, tekrar=50, perm_say=200, her_dj=8):
        """Her DJ'den eşit sayıda mix; birini dışarıda bırakan en yakın merkez (kapalı biçim); permütasyon sıfırı."""
        X, y = matris(oz, yalniz_kulup)
        yeterli = [k for k in range(len(secilen)) if (y == k).sum() >= her_dj]
        tut = np.isin(y, yeterli)
        X, y = X[tut], np.array([yeterli.index(v) for v in y[tut]])
        K = len(yeterli)
        if K < 3:
            return {"dj_sayisi": K, "not": "yetersiz"}
        dogru, nul = [], []
        for t in range(tekrar + perm_say):
            idx = np.concatenate([RNG.choice(np.where(y == k)[0], her_dj, replace=False) for k in range(K)])
            Xs, ys = X[idx], y[idx].copy()
            if t >= tekrar:
                ys = RNG.permutation(ys)
            Zs = (Xs - Xs.mean(0)) / (Xs.std(0) + 1e-9)
            n_k = np.bincount(ys, minlength=K).astype(float)
            C = np.array([Zs[ys == k].mean(0) for k in range(K)])
            D = ((Zs[:, None, :] - C[None, :, :]) ** 2).sum(2)
            kendi = (n_k[ys, None] * C[ys] - Zs) / (n_k[ys, None] - 1)
            D[np.arange(len(ys)), ys] = ((Zs - kendi) ** 2).sum(1)
            (dogru if t < tekrar else nul).append(float(np.mean(D.argmin(1) == ys)))
        dogru, nul = np.array(dogru), np.array(nul)
        return {
            "dj_sayisi": K,
            "dogruluk_ort": float(dogru.mean()),
            "dogruluk_gu95": [float(np.percentile(dogru, 2.5)), float(np.percentile(dogru, 97.5))],
            "sans": 1 / K,
            "perm_nul_p95": float(np.percentile(nul, 95)),
            "p": float((1 + np.sum(nul >= dogru.mean())) / (1 + len(nul))),
        }

    imza["sinif_zanaat"] = siniflandir(ZANAAT)
    imza["sinif_zanaat_tempo"] = siniflandir(ZANAAT + ["bpm_ort"])
    imza["sinif_yalniz_gecis"] = siniflandir(GECIS)
    imza["kulup_kaydi_mix"] = int(sum(s["kulup"] for s in satir))
    imza["sinif_kulup_zanaat"] = siniflandir(ZANAAT, yalniz_kulup=True)
    imza["sinif_kulup_yalniz_gecis"] = siniflandir(GECIS, yalniz_kulup=True)
    imza["dj_mix_sayisi"] = {d: say[d] for d in secilen}
    imza["dj_ortancalari"] = {d: {o: _ortanca([s[o] for s in satir if s["dj"] == d]) for o in OZ} for d in secilen}

    sonuc = {
        "veri": {"kaynak": "Raveform, huggingface.co/datasets/taejunkim/raveform (CC BY 4.0)", "zip_sha256": _sha256(zip_yolu), "mix": len(mixes)},
        "genel": genel,
        "dogrulama": dogrulama,
        "yapi_konum": yapi_konum,
        "imza": imza,
    }
    with open(cikti, "w", encoding="utf-8") as f:
        json.dump(_yuvarla(sonuc), f, ensure_ascii=False, indent=1)
    kisa = {k: v for k, v in sonuc.items() if k != "imza"}
    kisa["imza"] = {k: v for k, v in imza.items() if k not in ("dj_ortancalari", "dj_mix_sayisi")}
    print(json.dumps(_yuvarla(kisa), ensure_ascii=False))


def _ortanca(xs):
    xs = [x for x in xs if x is not None and not (isinstance(x, float) and math.isnan(x))]
    return float(np.median(xs)) if xs else math.nan


def _f_orani(x, y):
    gruplar = [x[y == k] for k in np.unique(y)]
    m = x.mean()
    ara = sum(len(g) * (g.mean() - m) ** 2 for g in gruplar) / (len(gruplar) - 1)
    ic = sum(((g - g.mean()) ** 2).sum() for g in gruplar) / (len(x) - len(gruplar))
    return ara / ic if ic > 0 else math.inf


def _icc(x, y):
    """ICC(1): tek yönlü ANOVA; DJ-arası varyansın toplam varyanstaki payı."""
    gruplar = [x[y == k] for k in np.unique(y)]
    k = len(gruplar)
    n0 = (len(x) - sum(len(g) ** 2 for g in gruplar) / len(x)) / (k - 1)
    m = x.mean()
    msb = sum(len(g) * (g.mean() - m) ** 2 for g in gruplar) / (k - 1)
    msw = sum(((g - g.mean()) ** 2).sum() for g in gruplar) / (len(x) - k)
    return (msb - msw) / (msb + (n0 - 1) * msw)


def _sha256(yol):
    h = hashlib.sha256()
    with open(yol, "rb") as f:
        for parca in iter(lambda: f.read(1 << 20), b""):
            h.update(parca)
    return h.hexdigest()


def _yuvarla(o):
    if isinstance(o, float):
        return None if math.isnan(o) else round(o, 4)
    if isinstance(o, dict):
        return {k: _yuvarla(v) for k, v in o.items()}
    if isinstance(o, list):
        return [_yuvarla(v) for v in o]
    return o


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
