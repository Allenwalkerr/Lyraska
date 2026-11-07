#!/usr/bin/env python3
"""Aşama B1: Raveform'un hazır sayılarıyla (ses yok) DJ geçiş ölçümleri ve "DJ imzası" sınaması.

Girdi: Raveform zip'i (huggingface.co/datasets/taejunkim/raveform, CC BY 4.0). Depoya girmez; yolu argüman olarak
verilir. Zip açılmadan içinden okunur. Çıktı: özet JSON (küçük, depoya girer) ve ekrana rapor.

    nice -n 19 python3 -I docs/dj/hesap/b1_raveform.py <raveform.zip> docs/dj/veri/b1-ozet.json

Tanımlar (B1-SONUCLAR.md §1'de denklemleriyle):
  Bir mix'te ardışık iki hizalı parça p (önceki) ve n (sonraki) için, Kim ve ark. 2020'nin cue tanımıyla
  (Raveform aynı yöntemle çıkarır): cue-out = p'nin temiz hizasının bittiği mix vuruşu (n girmeye başlar),
  cue-in = n'nin temiz hizasının başladığı mix vuruşu (yalnız n çalar).
  L = cue-in(n) − cue-out(p)                                  [mix vuruşu]  geçiş uzunluğu
  d32 = min(L mod 32, 32 − L mod 32)                          [vuruş]       cümle (32 vuruş) katına uzaklık
  r = matched_time_track / matched_time_mix                   [oran]        DJ'in hız değişimi (1,02 = %2 hızlı)
  BPM_mix(t) = 60 / ortanca(mix vuruş aralığı, t çevresi)     [BPM]
  kullanım = (mixout_time_track − mixin_time_track) / süre    [oran]        parçanın tek başına çalan payı
"""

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


def oku_jsonl(z, ad):
    with z.open(BAS + ad) as f:
        return [json.loads(s) for s in io.TextIOWrapper(f, encoding="utf-8") if s.strip()]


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
    """Mix vuruşlarından [t0, t1] aralığında ortanca vuruş aralığına göre BPM."""
    b = beats[(beats >= t0) & (beats <= t1)]
    if len(b) < 9:
        return math.nan
    return 60.0 / float(np.median(np.diff(b)))


def f_olcusu(tahmin, gercek, tol=0.07):
    """mir_eval tarzı vuruş F-ölçüsü (±70 ms), açgözlü eşleme."""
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


def kume_bootstrap(degerler_mix, istatistik, n=1000):
    """Mix'leri yeniden örnekleyen %95 güven aralığı (geçişler mix içinde bağımlı)."""
    mixler = [v for v in degerler_mix if len(v)]
    sonuc = []
    for _ in range(n):
        sec = RNG.integers(0, len(mixler), len(mixler))
        sonuc.append(istatistik(np.concatenate([mixler[i] for i in sec])))
    return [float(np.percentile(sonuc, 2.5)), float(np.percentile(sonuc, 97.5))]


def main(zip_yolu, cikti):
    z = zipfile.ZipFile(zip_yolu)
    adlar = set(z.namelist())
    mixes = oku_jsonl(z, "mixes.jsonl")
    tracks = {t["id"]: t for t in oku_jsonl(z, "tracks.jsonl")}
    segs = json.loads(z.read(BAS + "structures/segments.json"))
    yapi = {s["id"]: s for s in segs}

    def track_beats(tid):
        ad = f"{BAS}beats/tracks/{tid}.beat.json"
        return np.array(json.loads(z.read(ad))["beats"]) if ad in adlar else None

    elle_onbellek = {}

    def elle_beats(key):
        if key in elle_onbellek:
            return elle_onbellek[key]
        satirlar = z.read(f"{BAS}structures/beats/{key}.beat.csv").decode().splitlines()[1:]
        t, d = [], []
        for s in satirlar:
            a = s.split(",")
            t.append(float(a[0]))
            d.append(int(a[1]))
        elle_onbellek[key] = (np.array(t), np.array(d))
        return elle_onbellek[key]

    gecisler = []  # her geçiş bir sözlük
    mix_ozet = {}
    zaman_damgasi = []  # (mixin_time_mix − tracklist dakikası) saniye
    hiz_tutarlilik = []  # r ile vuruş temposu oranının farkı (%)
    for m in mixes:
        ad = f"{BAS}alignments/{m['id']}.align.jsonl"
        if ad not in adlar:
            continue
        with z.open(ad) as f:
            hz = [json.loads(s) for s in io.TextIOWrapper(f, encoding="utf-8") if s.strip()]
        hz = [h for h in hz if h["matched_beats"] >= 32 and h["matched_time_mix"] > 0]
        hz.sort(key=lambda h: h["mixin_time_mix"])
        mbeats = np.array(json.loads(z.read(f"{BAS}beats/mixes/{m['id']}.beat.json"))["beats"])
        # Tracklist zaman damgaları: "[NN]" dakika ya da "[H:MM]"
        dakikalar = {}
        for t in m["tracklist"]:
            d = re.match(r"^\[(?:(\d+):)?(\d+)\]", t["title"])
            if d and t["id"]:
                dakikalar[t["id"]] = (int(d.group(1) or 0) * 60 + int(d.group(2))) * 60.0
        bpm_noktalari = []
        for h in hz:
            r = h["matched_time_track"] / h["matched_time_mix"]
            h["r"] = r
            h["bpm_mix"] = mix_bpm(mbeats, h["mixin_time_mix"], h["mixout_time_mix"])
            bpm_noktalari.append(((h["mixin_time_mix"] + h["mixout_time_mix"]) / 2, h["bpm_mix"]))
            if h["track_id"] in dakikalar and m["num_timestamps"] > 0:
                zaman_damgasi.append(h["mixin_time_mix"] - dakikalar[h["track_id"]])
            tb = track_beats(h["track_id"])
            if tb is not None and not math.isnan(h["bpm_mix"]):
                bt = tb[(tb >= h["mixin_time_track"]) & (tb <= h["mixout_time_track"])]
                if len(bt) > 8:
                    oran_vurus = h["bpm_mix"] / (60.0 / float(np.median(np.diff(bt))))
                    hiz_tutarlilik.append(100 * (r - oran_vurus))
        for p, n in zip(hz, hz[1:]):
            L = n["mixin_beat_mix"] - p["mixout_beat_mix"]
            g = {
                "mix": m["id"],
                "L": L,
                "L_sn": n["mixin_time_mix"] - p["mixout_time_mix"],
                "r_n": n["r"],
                "dbpm": n["bpm_mix"] - p["bpm_mix"],
                "p": p,
                "n": n,
            }
            # Orijinal tempo farkı (oktavdan bağımsız, yüzde): parçaların kendi vuruşlarından
            bp, bn = p["bpm_mix"] / p["r"], n["bpm_mix"] / n["r"]
            if bp > 0 and bn > 0:
                k = math.log2(bn / bp)
                g["orijinal_fark_yuzde"] = 100 * (2 ** abs(k - round(k)) - 1)
            gecisler.append(g)
        bn = [(t, b) for t, b in bpm_noktalari if not math.isnan(b)]
        egim = math.nan
        if len(bn) >= 5:
            tt = np.array([t for t, _ in bn]) / 3600.0
            bb = np.array([b for _, b in bn])
            egim = float(np.polyfit(tt, bb, 1)[0])
        sanatcilar = [t["title"].split("] ", 1)[-1].split(" - ")[0].strip().lower() for t in m["tracklist"]]
        mix_ozet[m["id"]] = {
            "dj": dj_adi(m["title"]),
            "baslik": m["title"],
            "sure_sa": m["duration"] / 3600.0,
            "parca_saat": len(hz) / max(m["duration"] / 3600.0, 1e-6),
            "bpm_egim": egim,
            "bpm_ort": float(np.nanmean([b for _, b in bn])) if bn else math.nan,
            "sanatci_tekil": len(set(sanatcilar)) / max(len(sanatcilar), 1),
            "turler": m.get("genres") or [],
        }

    # ---------- Genel dağılımlar ----------
    L = np.array([g["L"] for g in gecisler])
    gecerli = (L >= -64) & (L <= 512)
    G = [g for g, v in zip(gecisler, gecerli) if v]
    L = np.array([g["L"] for g in G])
    uzun = L[L >= 16]
    d32 = np.minimum(uzun % 32, 32 - uzun % 32)
    d16 = np.minimum(uzun % 16, 16 - uzun % 16)
    r_all = np.array([g["r_n"] for g in G])
    sapma = np.abs(r_all - 1) * 100
    dbpm = np.array([g["dbpm"] for g in G if not math.isnan(g["dbpm"])])
    ofark = np.array([g["orijinal_fark_yuzde"] for g in G if "orijinal_fark_yuzde" in g])

    mix_grup = defaultdict(list)
    for g in G:
        mix_grup[g["mix"]].append(g)

    def mixe_gore(fn):
        return [np.array([fn(g) for g in v], dtype=float) for v in mix_grup.values()]

    genel = {
        "gecis_toplam": len(gecisler),
        "gecis_gecerli": len(G),
        "gecis_disari": int(len(gecisler) - len(G)),
        "mix_sayisi": len(mix_grup),
        "L_ortanca_vurus": float(np.median(L)),
        "L_ortanca_gu95": kume_bootstrap(mixe_gore(lambda g: g["L"]), np.median),
        "L_ceyrekler": [float(np.percentile(L, q)) for q in (10, 25, 50, 75, 90)],
        "L_negatif_pay": float(np.mean(L < 0)),
        "L_kisa_pay_8den_az": float(np.mean(L < 8)),
        "L_ortanca_sn": float(np.median([g["L_sn"] for g in G])),
        "cumle32_pay": float(np.mean(d32 <= 2)),
        "cumle32_sans": 5 / 32,
        "cumle32_gu95": kume_bootstrap(
            [np.array([1.0 if min(g["L"] % 32, 32 - g["L"] % 32) <= 2 else 0.0 for g in v if g["L"] >= 16]) for v in mix_grup.values()],
            np.mean,
        ),
        "cumle16_pay": float(np.mean(d16 <= 1)),
        "cumle16_sans": 3 / 16,
        "hiz_degisimi_yuzde_ortanca": float(np.median(sapma)),
        "hiz_5ten_az_pay": float(np.mean(sapma < 5)),
        "hiz_10dan_az_pay": float(np.mean(sapma < 10)),
        "hiz_20den_az_pay": float(np.mean(sapma < 20)),
        "ardisik_bpm_farki_ortanca": float(np.median(np.abs(dbpm))),
        "ardisik_bpm_farki_p90": float(np.percentile(np.abs(dbpm), 90)),
        "orijinal_tempo_farki_ortanca_yuzde": float(np.median(ofark)),
        "orijinal_tempo_farki_p90_yuzde": float(np.percentile(ofark, 90)),
        "orijinal_tempo_8den_az_pay": float(np.mean(ofark < 8)),
    }
    # Kullanım biçimi
    kullan, basla = [], []
    for g in G:
        n = g["n"]
        t = tracks.get(n["track_id"])
        if t and t.get("duration"):
            kullan.append((n["mixout_time_track"] - n["mixin_time_track"]) / t["duration"])
            basla.append(n["mixin_time_track"] / t["duration"])
    genel["kullanim_ortanca"] = float(np.median(kullan))
    genel["giris_konumu_ortanca"] = float(np.median(basla))

    # ---------- Yöntem doğrulaması ----------
    dogrulama = {}
    # V1: otomatik parça vuruşları ↔ elle vuruşlar
    fler, hatalar = [], []
    for key in [s["key"] for s in segs]:
        tid = key.split(".", 1)[1]
        tb = track_beats(tid)
        if tb is None:
            continue
        et, _ = elle_beats(key)
        f, h = f_olcusu(tb, et)
        fler.append(f)
        hatalar.extend(h)
    dogrulama["V1_vurus_F_ortalama"] = float(np.mean(fler))
    dogrulama["V1_vurus_F_ortanca"] = float(np.median(fler))
    dogrulama["V1_parca"] = len(fler)
    dogrulama["V1_eslesen_hata_ortanca_ms"] = 1000 * float(np.median(hatalar))
    dogrulama["V1_eslesen_hata_p95_ms"] = 1000 * float(np.percentile(hatalar, 95))
    # V2: hizalamanın hız oranı ↔ vuruş temposu oranı
    ht = np.array(hiz_tutarlilik)
    dogrulama["V2_n"] = len(ht)
    dogrulama["V2_fark_mutlak_ortanca_yuzde"] = float(np.median(np.abs(ht)))
    dogrulama["V2_1den_az_pay"] = float(np.mean(np.abs(ht) < 1))
    # V3: cue-in ↔ tracklist zaman damgası (dakika çözünürlüğü)
    zd = np.array(zaman_damgasi)
    dogrulama["V3_n"] = len(zd)
    dogrulama["V3_fark_mutlak_ortanca_sn"] = float(np.median(np.abs(zd)))
    for w in (30, 60, 120):
        dogrulama[f"V3_{w}sn_icinde_pay"] = float(np.mean(np.abs(zd) <= w))

    # ---------- Yapı etiketli parçalarda konum ----------
    def konum(tid, t_track):
        s = yapi.get(tid)
        if not s:
            return None
        et, db = elle_beats(s["key"])
        i = int(np.argmin(np.abs(et - t_track)))
        sinirlar = np.array([x["start"] for x in s["sections"] if x["name"] not in ("start", "end")])
        etiket = None
        for x in s["sections"]:
            if x["start"] <= t_track < x["end"]:
                etiket = x["name"]
        vurus_s = 60.0 / s["average_bpm"]
        d_sinir = float(np.min(np.abs(sinirlar - t_track)) / vurus_s) if len(sinirlar) else math.nan
        # Şans: aynı parçada rastgele vuruşlarda sınıra ±1 vuruş yakınlık
        rasgele = et[RNG.integers(0, len(et), 200)]
        sans = float(np.mean([np.min(np.abs(sinirlar - x)) / vurus_s <= 1 for x in rasgele])) if len(sinirlar) else math.nan
        return {"olcu_basi": bool(db[i] == 1), "sinira_vurus": d_sinir, "etiket": etiket, "sans": sans}

    giris_k, cikis_k = [], []
    for g in G:
        k = konum(g["n"]["track_id"], g["n"]["mixin_time_track"])
        if k:
            giris_k.append(k)
        k = konum(g["p"]["track_id"], g["p"]["mixout_time_track"])
        if k:
            cikis_k.append(k)

    def konum_ozet(ks):
        return {
            "n": len(ks),
            "olcu_basi_pay": float(np.mean([k["olcu_basi"] for k in ks])),
            "olcu_basi_sans": 0.25,
            "sinira_1vurus_pay": float(np.mean([k["sinira_vurus"] <= 1 for k in ks])),
            "sinira_1vurus_sans": float(np.nanmean([k["sans"] for k in ks])),
            "etiketler": {e: round(c / len(ks), 4) for e, c in sorted(_say([k["etiket"] for k in ks]).items(), key=lambda x: -x[1])},
        }

    yapi_konum = {"cue_in_gelen": konum_ozet(giris_k), "cue_out_giden": konum_ozet(cikis_k)}

    # ---------- DJ başına özellikler ----------
    OZ = [
        ("L_ortanca_olcu", lambda gs, mo: float(np.median([g["L"] for g in gs])) / 4),
        ("cumle32_pay", lambda gs, mo: _pay([min(g["L"] % 32, 32 - g["L"] % 32) <= 2 for g in gs if g["L"] >= 16])),
        ("kisa_pay", lambda gs, mo: _pay([g["L"] < 8 for g in gs])),
        ("hiz_sapma_ortanca", lambda gs, mo: float(np.median([abs(g["r_n"] - 1) * 100 for g in gs]))),
        ("kullanim_ortanca", lambda gs, mo: _ortanca([(g["n"]["mixout_time_track"] - g["n"]["mixin_time_track"]) / tracks[g["n"]["track_id"]]["duration"] for g in gs if g["n"]["track_id"] in tracks and tracks[g["n"]["track_id"]].get("duration")])),
        ("giris_konumu_ortanca", lambda gs, mo: _ortanca([g["n"]["mixin_time_track"] / tracks[g["n"]["track_id"]]["duration"] for g in gs if g["n"]["track_id"] in tracks and tracks[g["n"]["track_id"]].get("duration")])),
        ("parca_saat", lambda gs, mo: mo["parca_saat"]),
        ("bpm_egim", lambda gs, mo: mo["bpm_egim"]),
        ("ardisik_bpm_farki", lambda gs, mo: _ortanca([abs(g["dbpm"]) for g in gs if not math.isnan(g["dbpm"])])),
        ("sanatci_tekil", lambda gs, mo: mo["sanatci_tekil"]),
        ("bpm_ort", lambda gs, mo: mo["bpm_ort"]),
    ]
    ZANAAT = [ad for ad, _ in OZ if ad != "bpm_ort"]
    satirlar = []
    for mid, gs in mix_grup.items():
        mo = mix_ozet[mid]
        if mo["dj"] is None or len(gs) < 5:
            continue
        satirlar.append({"mix": mid, "dj": mo["dj"], **{ad: fn(gs, mo) for ad, fn in OZ}})
    say = _say([s["dj"] for s in satirlar])
    secilen = sorted([d for d, c in say.items() if c >= 8])
    satirlar = [s for s in satirlar if s["dj"] in secilen]

    def matris(ozellikler):
        X = np.array([[s[o] for o in ozellikler] for s in satirlar], dtype=float)
        y = np.array([secilen.index(s["dj"]) for s in satirlar])
        tam = ~np.isnan(X).any(axis=1)
        return X[tam], y[tam]

    imza = {"dj_sayisi": len(secilen), "mix_sayisi": len(satirlar), "esik_mix": 8, "esik_gecis": 5}
    # Özellik başına: DJ-arası / DJ-içi varyans (F) ve permütasyon p, Benjamini–Hochberg
    tek = {}
    for o in [ad for ad, _ in OZ]:
        X, y = matris([o])
        x = X[:, 0]
        F = _f_orani(x, y)
        perm = np.array([_f_orani(x, RNG.permutation(y)) for _ in range(2000)])
        p = (1 + np.sum(perm >= F)) / (1 + len(perm))
        tek[o] = {"F": float(F), "p": float(p), "icc": float(_icc(x, y))}
    ps = sorted(tek.items(), key=lambda kv: kv[1]["p"])
    mm = len(ps)
    for sira, (o, v) in enumerate(ps, 1):
        v["q_bh"] = float(min(1.0, v["p"] * mm / sira))
    imza["ozellik_bazinda"] = tek

    # Çapraz doğrulamalı sınıflandırma: her DJ'den eşit sayıda mix (8), birini dışarıda bırak, en yakın merkez
    def siniflandir(ozellikler, tekrar=50, perm_say=200):
        X, y = matris(ozellikler)
        K = len(secilen)
        dogrular, nul = [], []
        for t in range(tekrar + perm_say):
            idx = np.concatenate([RNG.choice(np.where(y == k)[0], 8, replace=False) for k in range(K)])
            Xs, ys = X[idx], y[idx].copy()
            if t >= tekrar:
                ys = RNG.permutation(ys)
            # Birini dışarıda bırakan en yakın merkez (kapalı biçim). z-ölçekleme dengeli örneklemin tamamından.
            Z = (Xs - Xs.mean(0)) / (Xs.std(0) + 1e-9)
            n_k = np.bincount(ys, minlength=K).astype(float)
            C = np.array([Z[ys == k].mean(0) for k in range(K)])
            D = ((Z[:, None, :] - C[None, :, :]) ** 2).sum(2)
            kendi = (n_k[ys, None] * C[ys] - Z) / (n_k[ys, None] - 1)
            D[np.arange(len(ys)), ys] = ((Z - kendi) ** 2).sum(1)
            dogru = int((D.argmin(1) == ys).sum())
            (dogrular if t < tekrar else nul).append(dogru / len(ys))
        dogrular, nul = np.array(dogrular), np.array(nul)
        return {
            "dogruluk_ort": float(dogrular.mean()),
            "dogruluk_gu95": [float(np.percentile(dogrular, 2.5)), float(np.percentile(dogrular, 97.5))],
            "sans": 1 / K,
            "perm_nul_p95": float(np.percentile(nul, 95)),
            "p": float((1 + np.sum(nul >= dogrular.mean())) / (1 + len(nul))),
        }

    imza["siniflandirma_zanaat"] = siniflandir(ZANAAT)
    imza["siniflandirma_zanaat_tempo"] = siniflandir(ZANAAT + ["bpm_ort"])
    imza["siniflandirma_yalniz_gecis"] = siniflandir(["L_ortanca_olcu", "cumle32_pay", "kisa_pay", "hiz_sapma_ortanca"])
    imza["dj_listesi"] = {d: say[d] for d in secilen}
    imza["dj_ortancalari"] = {
        d: {o: _ortanca([s[o] for s in satirlar if s["dj"] == d]) for o in [ad for ad, _ in OZ]} for d in secilen
    }

    sonuc = {
        "veri": {"kaynak": "Raveform (CC BY 4.0)", "zip_sha256": _sha256(zip_yolu), "mix": len(mixes)},
        "genel": genel,
        "dogrulama": dogrulama,
        "yapi_konum": yapi_konum,
        "imza": imza,
    }
    with open(cikti, "w", encoding="utf-8") as f:
        json.dump(_yuvarla(sonuc), f, ensure_ascii=False, indent=1)
    print(json.dumps(_yuvarla({k: v for k, v in sonuc.items() if k != "imza"}), ensure_ascii=False, indent=1))
    print(json.dumps(_yuvarla({k: v for k, v in imza.items() if k not in ("dj_ortancalari",)}), ensure_ascii=False, indent=1))


def _say(xs):
    c = defaultdict(int)
    for x in xs:
        c[x] += 1
    return dict(c)


def _pay(xs):
    return float(np.mean(xs)) if len(xs) else math.nan


def _ortanca(xs):
    xs = [x for x in xs if not (isinstance(x, float) and math.isnan(x))]
    return float(np.median(xs)) if xs else math.nan


def _f_orani(x, y):
    gruplar = [x[y == k] for k in np.unique(y)]
    m = x.mean()
    ara = sum(len(g) * (g.mean() - m) ** 2 for g in gruplar) / (len(gruplar) - 1)
    ic = sum(((g - g.mean()) ** 2).sum() for g in gruplar) / (len(x) - len(gruplar))
    return ara / ic if ic > 0 else math.inf


def _icc(x, y):
    """ICC(1): DJ-arası varyansın toplam içindeki payı (tek yönlü ANOVA)."""
    gruplar = [x[y == k] for k in np.unique(y)]
    k = len(gruplar)
    n0 = (len(x) - sum(len(g) ** 2 for g in gruplar) / len(x)) / (k - 1)
    m = x.mean()
    msb = sum(len(g) * (g.mean() - m) ** 2 for g in gruplar) / (k - 1)
    msw = sum(((g - g.mean()) ** 2).sum() for g in gruplar) / (len(x) - k)
    return (msb - msw) / (msb + (n0 - 1) * msw)


def _sha256(yol):
    import hashlib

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
