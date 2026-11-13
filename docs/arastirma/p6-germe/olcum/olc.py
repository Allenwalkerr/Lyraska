"""P6 zaman germe ölçümü: ön kayıttaki (../ON-KAYIT.md) ölçüler ve koşu yöneticisi.

Kullanım (önce build.sh, sentetik.py, muzik.py):
    python3 -I olc.py <calisma_klasoru> [--is 4]
<calisma>/bin/germe_* araçlarını, <calisma>/girdi/*.f32 girdilerini kullanır; her koşunun çıktısı ölçülür ve
hemen silinir (disk dolmasın). Sonuç: <calisma>/sonuc/ham.jsonl (koşu başına bir satır) ve basarim.json.
Özet tablo ve karar: ozet.py.
"""

import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy import signal

SR = 44100
CH = 2

# Ön kayıt §1: adaylar (kod → (ikili, ayar)); §2 kontroller Python'da.
ADAYLAR = {
    "rb-r3": ("germe_rb", "r3"),
    "rb-r2": ("germe_rb", "r2"),
    "ss": ("germe_ss", "default"),
    "ss-ucuz": ("germe_ss", "cheaper"),
    "bungee": ("germe_bungee", "basic"),
    "ts": ("germe_ts", "pitch"),
    "ss-0.1.3": ("germe_ss013", "default"),  # bilgi
    # Keşif (ön kayıt dışı, karara girmez): Rubber Band'in stereo karışımlar için belgelediği ayar.
    "rb-r3-birlikte": ("germe_rb", "r3t"),
    "rb-r2-birlikte": ("germe_rb", "r2t"),
}
KESIF = ("rb-r3-birlikte", "rb-r2-birlikte")
KONTROLLER = ("vs", "pv", "ola")
BIRINCIL = (0.92, 0.94, 0.96, 0.98, 1.02, 1.04, 1.06, 1.08)
BILGI = (0.88, 0.90, 1.10, 1.12)
ORANLAR = BIRINCIL + BILGI + (1.00,)
SENTETIK = ("s1_110", "s1_440", "s1_2000", "s2_harmonik", "s3_tik", "s4_davul", "s5_stereo")
MUZIK = tuple(f"m{i:02d}" for i in range(1, 12))


# ---------------------------------------------------------------------------------------------
# Girdi / çıktı ve kontroller


def oku(p):
    x = np.fromfile(p, dtype=np.float32).astype(np.float64)
    return x.reshape(-1, CH)


def varispeed(x, T):
    """Bant sınırlı (FFT) yeniden örnekleme: süre ve perde birlikte T kadar değişir."""
    m = int(round(len(x) / T))
    return signal.resample(x, m, axis=0)


def _stft_kanal(x, n=2048, h=512):
    w = np.hanning(n)
    pad = np.concatenate([np.zeros(n), x, np.zeros(n)])
    k = 1 + (len(pad) - n) // h
    idx = np.arange(n)[None, :] + h * np.arange(k)[:, None]
    return np.fft.rfft(pad[idx] * w, axis=1), w


def _ola_sentez(frames, w, h, m, n=2048):
    out = np.zeros(h * len(frames) + n)
    norm = np.zeros_like(out)
    for i, f in enumerate(frames):
        out[i * h : i * h + n] += f * w
        norm[i * h : i * h + n] += w * w
    out /= np.maximum(norm, 1e-8)
    return out[n : n + m]


def faz_vokoder(x, T, n=2048, hs=512):
    """Olumsuz kontrol: faz kilitsiz düz faz vokoderi (analiz adımı T·hs, sentez adımı hs)."""
    m = int(round(len(x) / T))
    ha = hs * T
    y = np.zeros((m, CH))
    w = np.hanning(n)
    omega = 2 * np.pi * np.arange(n // 2 + 1) / n
    for c in range(CH):
        s = np.concatenate([np.zeros(n), x[:, c], np.zeros(2 * n)])
        k = int((len(s) - n - 1) / ha)
        pos = ha * np.arange(k)
        frames = []
        phase = None
        prev = None
        for p in pos:
            i = int(p)
            seg = s[i : i + n] * w
            X = np.fft.rfft(seg)
            ph = np.angle(X)
            if prev is None:
                phase = ph.copy()
            else:
                d = ph - prev - omega * ha
                d = (d + np.pi) % (2 * np.pi) - np.pi
                phase = phase + (omega * ha + d) * (hs / ha)
            prev = ph
            frames.append(np.fft.irfft(np.abs(X) * np.exp(1j * phase), n))
        out = np.zeros(hs * len(frames) + n)
        norm = np.zeros_like(out)
        for i, f in enumerate(frames):
            out[i * hs : i * hs + n] += f * w
            norm[i * hs : i * hs + n] += w * w
        out /= np.maximum(norm, 1e-8)
        start = int(round(n / 2 + n / (2 * T)))  # çıktı örneği o ↔ girdi o·T
        y[:, c] = out[start : start + m] if len(out) >= start + m else np.pad(out[start:], (0, start + m - len(out)))
    return y


def ola(x, T, n=2048, hs=512):
    """Olumsuz kontrol: eşzamansız örtüştür-topla."""
    m = int(round(len(x) / T))
    ha = hs * T
    y = np.zeros((m, CH))
    w = np.hanning(n)
    for c in range(CH):
        s = np.concatenate([np.zeros(n), x[:, c], np.zeros(2 * n)])
        k = int((len(s) - n - 1) / ha)
        out = np.zeros(hs * k + n)
        norm = np.zeros_like(out)
        for j in range(k):
            i = int(round(j * ha))
            out[j * hs : j * hs + n] += s[i : i + n] * w * w
            norm[j * hs : j * hs + n] += w * w
        out /= np.maximum(norm, 1e-8)
        start = int(round(n / 2 + n / (2 * T)))
        seg = out[start : start + m]
        y[:, c] = np.pad(seg, (0, m - len(seg)))
    return y


def kontrol(ad, x, T):
    return {"vs": varispeed, "pv": faz_vokoder, "ola": ola}[ad](x, T)


def ger(bin_klasor, aday, girdi, T, tekrar=1):
    """Aday aracını çalıştırır; (çıktı, aracın JSON satırı)."""
    ikili, ayar = ADAYLAR[aday]
    with tempfile.NamedTemporaryFile(suffix=".f32", delete=False) as f:
        cikis = f.name
    try:
        r = subprocess.run(
            [str(bin_klasor / ikili), ayar, f"{T:.6f}", str(girdi), cikis, str(tekrar)],
            capture_output=True,
            text=True,
            timeout=600,
        )
        if r.returncode != 0:
            raise RuntimeError(f"{aday} {T}: {r.returncode} {r.stderr[-300:]}")
        bilgi = json.loads(r.stdout.strip().splitlines()[-1])
        y = oku(cikis)
    finally:
        os.unlink(cikis)
    return y, bilgi


# ---------------------------------------------------------------------------------------------
# A. Zamanlama (S3)


def _zarf(x, ms=0.5):
    e = np.sum(x**2, axis=1) if x.ndim == 2 else x**2
    n = max(3, int(SR * ms / 1000))
    return np.convolve(e, np.hanning(n), mode="same")


def _tepe(z, i0, i1):
    i0, i1 = max(1, i0), min(len(z) - 2, i1)
    if i1 <= i0:
        return None
    i = i0 + int(np.argmax(z[i0:i1]))
    a, b, c = z[i - 1], z[i], z[i + 1]
    d = a - 2 * b + c
    return i + (0.5 * (a - c) / d if d != 0 else 0.0)


def zamanlama(x, y, T, bilgi):
    zx, zy = _zarf(x), _zarf(y)
    hata, beklenen, bulunan = [], [], []
    w = int(0.150 * SR)
    for t in bilgi["anlar"]:
        if t < 1.0 or t > len(x) / SR - 1.0:
            continue
        i = int(t * SR)
        px = _tepe(zx, i - 200, i + 200)
        e = px / T
        py = _tepe(zy, int(e) - w, int(e) + w)
        if py is None:
            continue
        beklenen.append(e)
        bulunan.append(py)
        hata.append((py - e) / SR * 1000)
    hata = np.array(hata)
    med = float(np.median(hata))
    dev = np.abs(hata - med)
    # Etkin oran: bulunan = a + b·beklenen; T_etkin = T / b.
    b = np.polyfit(np.array(beklenen), np.array(bulunan), 1)[0]
    return {
        "gecikme_ms": med,
        "oynama_p95_ms": float(np.percentile(dev, 95)),
        "oynama_max_ms": float(dev.max()),
        "oran_hatasi": float(abs(1.0 / b - 1.0)),
        "n": int(len(hata)),
        "_tepeler": bulunan,
    }


# ---------------------------------------------------------------------------------------------
# B. Perde (S1, S2)


def frekans(m, f_beklenen):
    n = len(m)
    a, b = int(0.2 * n), int(0.8 * n)
    win = SR
    fs = []
    for s in range(a, b - win, win // 2):
        seg = m[s : s + win] * np.hanning(win)
        N = 8 * win
        X = np.abs(np.fft.rfft(seg, N))
        f = np.arange(len(X)) * SR / N
        lo, hi = np.searchsorted(f, f_beklenen * 0.85), np.searchsorted(f, f_beklenen * 1.15)
        i = lo + int(np.argmax(X[lo:hi]))
        la, lb, lc = np.log(X[i - 1 : i + 2] + 1e-30)
        d = la - 2 * lb + lc
        off = 0.5 * (la - lc) / d if d != 0 else 0
        fs.append((i + off) * SR / N)
    return float(np.median(fs))


def perde(x, y, bilgi):
    f0 = bilgi["f"]
    fx = frekans(x[:, 0], f0)
    fy = frekans(y[:, 0], f0)
    sapma = 1200 * np.log2(fy / fx)
    # Titreme: 20 ms RMS zarfının dalgalanması (orta %60).
    n = len(y)
    m = y[int(0.2 * n) : int(0.8 * n), 0]
    k = int(0.02 * SR)
    r = np.sqrt(np.convolve(m**2, np.ones(k) / k, mode="valid")[::k] + 1e-20)
    rdb = 20 * np.log10(r)
    return {"perde_sent": float(sapma), "titreme_db": float(np.percentile(rdb, 95) - np.percentile(rdb, 5))}


# ---------------------------------------------------------------------------------------------
# C1, C2 geçiciler (S3)


def gecici_s3(x, y, T, tepeler):
    m = y[:, 0]
    e = m**2
    k3, k30, k60 = int(0.003 * SR), int(0.030 * SR), int(0.060 * SR)
    bul, tep = [], []
    ref_tepe = float(np.max(np.abs(x[:, 0])))
    for p in tepeler:
        i = int(round(p))
        if i - k30 < 0 or i + k60 >= len(m):
            continue
        ein = e[i - k3 : i + k3].sum()
        edis = e[i - k30 : i - k3].sum() + e[i + k3 : i + k60].sum()
        bul.append(10 * np.log10(edis / max(ein, 1e-30) + 1e-30))
        tep.append(20 * np.log10(np.max(np.abs(m[i - k3 : i + k3])) / ref_tepe + 1e-30))
    return {"bulasma_db": float(np.mean(bul)), "tepe_db": float(np.mean(tep))}


# ---------------------------------------------------------------------------------------------
# Spektrumlar (gerçek müzik)


def mel_suzgec(n=2048, bant=80, fmin=30.0, fmax=16000.0):
    def hz2mel(f):
        return 2595 * np.log10(1 + f / 700)

    def mel2hz(m):
        return 700 * (10 ** (m / 2595) - 1)

    f = np.arange(n // 2 + 1) * SR / n
    pts = mel2hz(np.linspace(hz2mel(fmin), hz2mel(fmax), bant + 2))
    F = np.zeros((bant, len(f)))
    for b in range(bant):
        lo, c, hi = pts[b], pts[b + 1], pts[b + 2]
        F[b] = np.clip(np.minimum((f - lo) / (c - lo), (hi - f) / (hi - c)), 0, None)
    return F


MEL2048 = mel_suzgec()


def guc_spektrum(m, n=2048, h=512):
    """Kare merkezleri τ_j = j·h/SR (başa ve sona n/2 dolgu)."""
    w = np.hanning(n)
    pad = np.concatenate([np.zeros(n // 2), m, np.zeros(n)])
    k = 1 + (len(m) - 1) // h
    idx = np.arange(n)[None, :] + h * np.arange(k)[:, None]
    X = np.fft.rfft(pad[idx] * w, axis=1)
    return X


def _ara_deger(S, kesir):
    """S (kare × bant), kesirli kare indisleri için doğrusal ara değer."""
    i0 = np.clip(np.floor(kesir).astype(int), 0, len(S) - 1)
    i1 = np.clip(i0 + 1, 0, len(S) - 1)
    a = (kesir - np.floor(kesir))[:, None]
    return S[i0] * (1 - a) + S[i1] * a


def _db_kirp(P):
    d = 10 * np.log10(P + 1e-20)
    return np.maximum(d, d.max(axis=1, keepdims=True) - 80)


def eslenmis(n_kare_y, T, gecikme_s, h=512, n_x=None):
    """Çıktının j. karesinin girdideki kesirli kare indisi."""
    tau = np.arange(n_kare_y) * h / SR
    return ((tau - gecikme_s) * T) * SR / h



# D2 bantları: üçte bir oktav, ön kayıttaki 50 Hz – 12 kHz. Merkezler 1000·2^(k/3), k = −13 … 10 (49,6 Hz – 10,1 kHz;
# 10 kHz bandı 11,3 kHz'e kadar). İlk sürümde k = −14'ten başlayıp `>= 50` süzgeci kullanılıyordu: 49,6 Hz merkezi
# düşüyordu (kod hatası; SONUC.md sapma 7). Son eleman (k = 11, 12,7 kHz merkezi, 11,3–14,3 kHz) yalnızca bilgi
# için "renk_genis_db"ye girer.
LTAS_MERKEZ = 1000 * 2 ** (np.arange(-13, 12) / 3)


def ltas(m):
    f, P = signal.welch(m, SR, nperseg=8192)
    out = []
    for c in LTAS_MERKEZ:
        sel = (f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))
        out.append(10 * np.log10(P[sel].mean() + 1e-30))
    return np.array(out)

def spektral(x, y, T, gecikme_s):
    mx, my = x.mean(axis=1), y.mean(axis=1)
    Px = np.abs(guc_spektrum(mx)) ** 2 @ MEL2048.T
    Py = np.abs(guc_spektrum(my)) ** 2 @ MEL2048.T
    kes = eslenmis(len(Py), T, gecikme_s)
    gecerli = (kes >= 0.5 * SR / 512) & (kes <= len(Px) - 1 - 0.5 * SR / 512)
    # sessiz kareleri atla
    enerji = Px.sum(axis=1)
    Pr = _ara_deger(Px, kes)
    er = Pr.sum(axis=1)
    gecerli &= er > enerji.max() * 1e-6
    dy, dr = _db_kirp(Py[gecerli]), _db_kirp(Pr[gecerli])
    lmd = float(np.mean(np.sqrt(np.mean((dy - dr) ** 2, axis=1))))
    # D2 renklenme: 1/3 oktav LTAS
    lx, ly = ltas(mx), ltas(my)
    return {"lmd_db": lmd, "renk_db": float(np.max(np.abs(ly[:-1] - lx[:-1]))), "renk_genis_db": float(np.max(np.abs(ly - lx)))}


# ---------------------------------------------------------------------------------------------
# C3, C4 geçici gücü (gerçek müzik)


def oss(m):
    n, h = 2048, 441
    w = np.hanning(n)
    pad = np.concatenate([np.zeros(n // 2), m, np.zeros(n)])
    k = 1 + (len(m) - 1) // h
    idx = np.arange(n)[None, :] + h * np.arange(k)[:, None]
    P = np.abs(np.fft.rfft(pad[idx] * w, axis=1)) ** 2 @ MEL2048.T
    L = np.log10(1 + 1e3 * P)  # sabit kazanç: adaylar seviyeyi korur, oranlar karşılaştırılabilir
    d = np.maximum(0, np.diff(L, axis=0)).sum(axis=1)
    return np.concatenate([[0], d])  # kare i, zaman i·10 ms


def tepe_sec(o):
    """Yerel en büyük (±50 ms) ve yerel ortalamanın 0,5·std üstü."""
    th = 0.5 * np.std(o)
    out = []
    for i in range(5, len(o) - 5):
        if o[i] == o[i - 5 : i + 6].max() and o[i] >= o[max(0, i - 30) : i + 31].mean() + th:
            out.append(i)
    return np.array(out, dtype=int)


def gecici_muzik(x, y, T, gecikme_s):
    ox, oy = oss(x.mean(axis=1)), oss(y.mean(axis=1))
    ref = tepe_sec(ox)
    ref = ref[(ref > 50) & (ref < len(ox) - 50)]
    oranlar, eslenen = [], []
    for i in ref:
        t = i * 0.01 / T + gecikme_s
        j = int(round(t / 0.01))
        if j - 3 < 0 or j + 4 > len(oy):
            continue
        oranlar.append(oy[j - 3 : j + 4].max() / max(ox[i], 1e-12))
        eslenen.append(t)
    bulunan = tepe_sec(oy) * 0.01
    # F-ölçüsü ±20 ms, açgözlü eşleme
    kul = np.zeros(len(bulunan), bool)
    tp = 0
    for t in eslenen:
        if len(bulunan) == 0:
            break
        d = np.abs(bulunan - t)
        d[kul] = np.inf
        k = int(np.argmin(d))
        if d[k] <= 0.020:
            kul[k] = True
            tp += 1
    p = tp / max(len(bulunan), 1)
    r = tp / max(len(eslenen), 1)
    f = 2 * p * r / max(p + r, 1e-12)
    return {"gecici_korunum": float(np.median(oranlar)), "onset_f": float(f), "n_onset": len(oranlar)}


# ---------------------------------------------------------------------------------------------
# E. Stereo


BANTLAR = ((0, 250), (250, 2000), (2000, 8000), (8000, 22050))


def stereo(x, y, T, gecikme_s):
    Xl, Xr = guc_spektrum(x[:, 0]), guc_spektrum(x[:, 1])
    Yl, Yr = guc_spektrum(y[:, 0]), guc_spektrum(y[:, 1])
    f = np.arange(Xl.shape[1]) * SR / 2048

    def icc(L, R):
        out = []
        for lo, hi in BANTLAR:
            s = (f >= lo) & (f < hi)
            num = np.real(np.sum(L[:, s] * np.conj(R[:, s]), axis=1))
            den = np.sqrt(np.sum(np.abs(L[:, s]) ** 2, axis=1) * np.sum(np.abs(R[:, s]) ** 2, axis=1))
            out.append(np.where(den > 1e-12, num / np.maximum(den, 1e-30), np.nan))
        return np.stack(out, axis=1)

    ix, iy = icc(Xl, Xr), icc(Yl, Yr)
    kes = eslenmis(len(iy), T, gecikme_s)
    ok = (kes >= 50) & (kes <= len(ix) - 51)
    j = np.clip(np.round(kes[ok]).astype(int), 0, len(ix) - 1)
    hata = float(np.nanmean(np.abs(iy[ok] - ix[j])))

    def ym(z):
        M, S = (z[:, 0] + z[:, 1]) / 2, (z[:, 0] - z[:, 1]) / 2
        return 10 * np.log10((S**2).sum() / max((M**2).sum(), 1e-30) + 1e-30)

    return {"icc_hata": hata, "yan_orta_db": float(ym(y) - ym(x))}


def sizinti(y, f_sol, f_sag, olcek=1.0):
    n = len(y)
    a, b = int(0.2 * n), int(0.8 * n)

    def guc(m, f0):
        X = np.abs(np.fft.rfft(m[a:b] * np.hanning(b - a))) ** 2
        f = np.arange(len(X)) * SR / (b - a)
        s = (f > f0 * olcek - 5) & (f < f0 * olcek + 5)
        return X[s].sum()

    l2r = 10 * np.log10(guc(y[:, 1], f_sol) / max(guc(y[:, 0], f_sol), 1e-30) + 1e-30)
    r2l = 10 * np.log10(guc(y[:, 0], f_sag) / max(guc(y[:, 1], f_sag), 1e-30) + 1e-30)
    return {"sizinti_db": float(max(l2r, r2l))}


# ---------------------------------------------------------------------------------------------
# Koşu


def girdi_bilgi(gk, ad):
    p = gk / f"{ad}.json"
    return json.loads(p.read_text()) if p.exists() else {}


def bir_kosu(arg):
    calisma, aday, ad, T, gecikmeler = arg
    gk = calisma / "girdi"
    x = oku(gk / f"{ad}.f32")
    bilgi = girdi_bilgi(gk, ad)
    sat = {"aday": aday, "girdi": ad, "T": T}
    try:
        if aday in KONTROLLER:
            y = kontrol(aday, x, T)
        else:
            y, arac = ger(calisma / "bin", aday, gk / f"{ad}.f32", T)
            sat["arac"] = arac
    except Exception as e:  # noqa: BLE001 — aday çökerse satıra yazılır
        sat["hata"] = str(e)
        return sat
    if not np.all(np.isfinite(y)):
        sat["hata"] = "sonlu olmayan çıktı"
        return sat
    gecikme_s = gecikmeler.get((aday, T), 0.0) / 1000.0
    try:
        if ad == "s3_tik":
            z = zamanlama(x, y, T, bilgi)
            sat.update(gecici_s3(x, y, T, z.pop("_tepeler")))
            sat.update(z)
        elif ad.startswith("s1_") or ad == "s2_harmonik":
            sat.update(perde(x, y, bilgi))
        elif ad == "s4_davul":
            z = zamanlama(x, y, T, {"anlar": bilgi["kick"]})
            z.pop("_tepeler")
            sat.update({f"davul_{k}": v for k, v in z.items()})
        elif ad == "s5_stereo":
            sat.update(sizinti(y, bilgi["sol"], bilgi["sag"], T if aday == "vs" else 1.0))
        else:
            sat.update(spektral(x, y, T, gecikme_s))
            sat.update(gecici_muzik(x, y, T, gecikme_s))
            sat.update(stereo(x, y, T, gecikme_s))
    except Exception as e:  # noqa: BLE001
        sat["hata"] = f"olcum: {e}"
    return sat


def basarim(calisma):
    """F: 60 sn stereo (m01 + m02 art arda), T 0,96 ve 1,04, 5 tekrarın en iyisi."""
    gk = calisma / "girdi"
    x = np.concatenate([oku(gk / "m01.f32"), oku(gk / "m02.f32")])[: 60 * SR].astype(np.float32)
    p = calisma / "girdi" / "bench60.f32"
    x.tofile(p)
    out = []
    for aday in ADAYLAR:
        if aday in KESIF and "--kesif" not in sys.argv:
            continue
        for T in (0.96, 1.04):
            _, arac = ger(calisma / "bin", aday, p, T, tekrar=5)
            out.append({"aday": aday, "T": T, **arac})
            print("F", aday, T, arac["rtf"], flush=True)
    return out


def main():
    calisma = Path(sys.argv[1])
    isler = int(sys.argv[sys.argv.index("--is") + 1]) if "--is" in sys.argv else 4
    sk = calisma / "sonuc"
    sk.mkdir(exist_ok=True)
    hepsi = [a for a in ADAYLAR if a not in KESIF] + list(KONTROLLER)
    if "--kesif" in sys.argv:
        hepsi = list(KESIF)
    # 1) S3 önce: gecikmeler müzik ölçülerinde kullanılır.
    gecikmeler = {}
    satirlar = []
    with ProcessPoolExecutor(isler) as ex:
        for s in ex.map(bir_kosu, [(calisma, a, "s3_tik", T, {}) for a in hepsi for T in ORANLAR]):
            satirlar.append(s)
            if "gecikme_ms" in s:
                gecikmeler[(s["aday"], s["T"])] = s["gecikme_ms"]
        isler_listesi = [
            (calisma, a, g, T, gecikmeler)
            for g in SENTETIK + MUZIK
            if g != "s3_tik"
            for a in hepsi
            for T in ORANLAR
        ]
        for i, s in enumerate(ex.map(bir_kosu, isler_listesi, chunksize=2)):
            satirlar.append(s)
            if i % 100 == 0:
                print(i, "/", len(isler_listesi), flush=True)
    with open(sk / ("kesif.jsonl" if "--kesif" in sys.argv else "ham.jsonl"), "w") as f:
        for s in satirlar:
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    if "--basarimsiz" not in sys.argv:
        (sk / "basarim.json").write_text(json.dumps(basarim(calisma), indent=1))


if __name__ == "__main__":
    main()
