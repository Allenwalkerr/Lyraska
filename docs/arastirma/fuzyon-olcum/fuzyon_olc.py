"""Füzyon denetimi: depodaki parça başına ham sonuçlardan birleşim ölçümü (ön kayıt: ON-KAYIT.md).

Kullanım (depo kökünden ya da herhangi bir yerden):
    python3 -I docs/arastirma/fuzyon-olcum/fuzyon_olc.py ton|ritim|tini|saglamlik

Bağımlılıklar: Python 3.13, numpy 2.5.3, scipy 1.18.1, mir_eval 0.8.2. Ses ya da model gerekmez.
Çıktı standart çıkışa; SONUC.md'deki sayılar `sonuclar/*.txt` dosyalarındandır.
"""
import gzip
import json
import math
import sys
from pathlib import Path

import mir_eval.key
import numpy as np
from scipy import optimize, stats

HERE = Path(__file__).resolve().parent
ARAS = HERE.parent
SEED = 20261113
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]

# ---------------------------------------------------------------- ton: temel


def kidx(k):
    """(tonik, minör) → 0..23 (0..11 majör, 12..23 minör)."""
    return k["tonik"] + 12 * int(k["minor"])


def kname(i):
    return f"{NAMES[i % 12]} {'minor' if i >= 12 else 'major'}"


W = np.array([[mir_eval.key.weighted_score(kname(r), kname(e)) for e in range(24)] for r in range(24)])

# madmom sırası: i < 12 → (9 + i) mod 12 majör; i ≥ 12 → (9 + i − 12) mod 12 minör
MADMOM_TO_IDX = [((9 + i) % 12) if i < 12 else (12 + (9 + i - 12) % 12) for i in range(24)]

SAME, UP5, DOWN5, REL, PAR, OTHER = range(6)
REL_SIZE = np.array([1, 1, 1, 1, 1, 19], dtype=float)


def rel(y, k):
    """ŷ'nin aday ton k'ye göre ilişki sınıfı."""
    ty, my = y % 12, y >= 12
    tk, mk = k % 12, k >= 12
    if y == k:
        return SAME
    if my == mk and ty == (tk + 7) % 12:
        return UP5
    if my == mk and ty == (tk + 5) % 12:
        return DOWN5
    if not mk and my and ty == (tk + 9) % 12:
        return REL
    if mk and not my and ty == (tk + 3) % 12:
        return REL
    if ty == tk and my != mk:
        return PAR
    return OTHER


RELM = np.array([[rel(y, k) for k in range(24)] for y in range(24)])  # RELM[ŷ, k]


def camelot_hit(label, est):
    return RELM[est, label] in (SAME, UP5, DOWN5, REL)


TON = ARAS / "ton-olcum"
V2 = TON / "v2" / "sonuclar"
FILES = {
    "giantsteps": {
        "A": V2 / "giantsteps-madmom.jsonl",
        "B": V2 / "giantsteps-essentia-bgate.jsonl",
        "C": V2 / "giantsteps-keyfinder.jsonl",
        "D": TON / "giantsteps-2026-11-12.jsonl",
        "E1": V2 / "giantsteps-essentia-edma.jsonl",
        "E2": V2 / "giantsteps-essentia-edmm.jsonl",
    },
    "gtzan": {
        "A": V2 / "gtzan-madmom.jsonl",
        "B": V2 / "gtzan-essentia-bgate.jsonl",
        "C": V2 / "gtzan-keyfinder.jsonl",
        "D": TON / "gtzan-2026-11-12.jsonl",
        "E1": V2 / "gtzan-essentia-edma.jsonl",
        "E2": V2 / "gtzan-essentia-edmm.jsonl",
    },
}


def read_jsonl(p):
    out = {}
    for line in open(p, encoding="utf-8"):
        if line.strip():
            r = json.loads(line)
            out[r["parca"]] = r
    return out


def load_set(name):
    raw = {m: read_jsonl(p) for m, p in FILES[name].items()}
    ids = sorted(set.intersection(*[set(v) for v in raw.values()]))
    for m, v in raw.items():
        assert len(v) == len(ids), f"{name}/{m}: {len(v)} parça, ortak {len(ids)}"
    label = np.array([kidx(raw["A"][p]["etiket"]) for p in ids])
    for m, v in raw.items():
        for i, p in enumerate(ids):
            assert kidx(v[p]["etiket"]) == label[i], f"{name}/{m}/{p}: etiket farklı"
    pred = {m: np.array([kidx(v[p]["tahmin"]) for p in ids]) for m, v in raw.items()}
    conf = {m: np.array([float(v[p].get("guven", 0.0)) for p in ids]) for m, v in raw.items()}
    pa = np.zeros((len(ids), 24))
    for i, p in enumerate(ids):
        for j, x in enumerate(raw["A"][p]["olasilik"]):
            pa[i, MADMOM_TO_IDX[j]] = x
    am = pa.argmax(axis=1)
    mism = int((am != pred["A"]).sum())
    return {"ids": ids, "label": label, "pred": pred, "conf": conf, "pa": pa, "argmax_mismatch": mism}


def metrics(label, est):
    s = W[label, est]
    return {
        "mirex": 100 * s.mean(),
        "tam": 100 * (label == est).mean(),
        "camelot": 100 * np.mean([camelot_hit(l, e) for l, e in zip(label, est)]),
        "scores": s,
    }


# ---------------------------------------------------------------- ton: adaylar


def first_in(order, cands):
    for y in order:
        if y in cands:
            return y
    return min(cands)


def vote(D, methods, order_methods):
    out = []
    n = len(D["label"])
    for i in range(n):
        ys = [int(D["pred"][m][i]) for m in methods]
        cnt = {}
        for y in ys:
            cnt[y] = cnt.get(y, 0) + 1
        best = max(cnt.values())
        tied = {y for y, c in cnt.items() if c == best}
        order = [int(D["pred"][m][i]) for m in order_methods]
        out.append(first_in(order, tied))
    return np.array(out)


def consensus(D, methods):
    out = []
    for i in range(len(D["label"])):
        ys = [int(D["pred"][m][i]) for m in methods]
        tot = sum(W[y] for y in ys)  # W[ref=y, est=e]
        best = tot.max()
        tied = set(np.flatnonzero(np.isclose(tot, best)).tolist())
        out.append(first_in(ys, tied))
    return np.array(out)


def mbr_a(D):
    exp = D["pa"] @ W  # Σ_l p(l) W[l, e]
    out = []
    for i in range(len(D["label"])):
        best = exp[i].max()
        tied = set(np.flatnonzero(np.isclose(exp[i], best, rtol=0, atol=1e-12)).tolist())
        out.append(first_in([int(D["pred"]["A"][i])], tied))
    return np.array(out)


def nb_fit(D, idx, methods):
    q = {}
    for m in methods:
        med = float(np.median(D["conf"][m][idx]))
        tab = np.ones((2, 6))
        for i in idx:
            b = int(D["conf"][m][i] >= med)
            tab[b, RELM[D["pred"][m][i], D["label"][i]]] += 1
        q[m] = (med, tab / tab.sum(axis=1, keepdims=True))
    return q


def nb_predict(D, idx, q, use_a, tie_method):
    out = []
    for i in idx:
        lp = np.log(D["pa"][i] + 1e-6) if use_a else np.zeros(24)
        for m, (med, tab) in q.items():
            b = int(D["conf"][m][i] >= med)
            r = RELM[D["pred"][m][i]]  # 24 sınıf
            lp = lp + np.log(tab[b, r] / REL_SIZE[r])
        best = lp.max()
        tied = set(np.flatnonzero(np.isclose(lp, best, rtol=0, atol=1e-12)).tolist())
        out.append(first_in([int(D["pred"][tie_method][i])], tied))
    return np.array(out)


def gate_predict(D, idx, conf, low, high, t):
    return np.where(conf[idx] < t, D["pred"][low][idx], D["pred"][high][idx])


def gate_fit(D, idx, conf, low, high, grid):
    best_t, best = None, -1
    for t in grid:
        s = W[D["label"][idx], gate_predict(D, idx, conf, low, high, t)].mean()
        if s > best + 1e-12:
            best_t, best = t, s
    return best_t


def stack_features(D, idx, methods, use_a, zstats):
    feats = []
    if use_a:
        feats.append(np.log(D["pa"][idx] + 1e-6)[:, :, None])
    for m in methods:
        r = RELM[D["pred"][m][idx]]  # n × 24
        for c in (SAME, UP5, DOWN5, REL, PAR):
            feats.append((r == c).astype(float)[:, :, None])
    for m in methods:
        mu, sd = zstats[m]
        z = (D["conf"][m][idx] - mu) / sd
        same = (RELM[D["pred"][m][idx]] == SAME).astype(float)
        feats.append((same * z[:, None])[:, :, None])
    return np.concatenate(feats, axis=2)


def stack_fit(D, idx, methods, use_a, lam=1.0):
    zstats = {}
    for m in methods:
        c = D["conf"][m][idx]
        sd = float(c.std())
        zstats[m] = (float(c.mean()), sd if sd > 0 else 1.0)
    X = stack_features(D, idx, methods, use_a, zstats)
    y = D["label"][idx]
    n, _, f = X.shape

    def obj(w):
        s = X @ w
        s = s - s.max(axis=1, keepdims=True)
        lse = np.log(np.exp(s).sum(axis=1))
        nll = (lse - s[np.arange(n), y]).sum()
        p = np.exp(s - lse[:, None])
        g = (np.einsum("nk,nkf->f", p, X) - X[np.arange(n), y].sum(axis=0)) + lam * w
        return nll + 0.5 * lam * w @ w, g

    res = optimize.minimize(obj, np.zeros(f), jac=True, method="L-BFGS-B")
    return res.x, zstats


def stack_predict(D, idx, methods, use_a, model, tie_method):
    w, zstats = model
    s = stack_features(D, idx, methods, use_a, zstats) @ w
    out = []
    for j, i in enumerate(idx):
        best = s[j].max()
        tied = set(np.flatnonzero(np.isclose(s[j], best, rtol=0, atol=1e-12)).tolist())
        out.append(first_in([int(D["pred"][tie_method][i])], tied))
    return np.array(out)


GRID_A = [round(0.05 * i, 2) for i in range(13)]
GRID_B = [round(0.05 * i, 2) for i in range(20)]

PARAMLESS = {
    "F1": lambda D: vote(D, ["A", "B", "C"], ["A"]),
    "F2": lambda D: vote(D, ["A", "B", "C", "D"], ["A", "B", "C", "D"]),
    "F3": lambda D: consensus(D, ["A", "B", "C"]),
    "F4": mbr_a,
    "F8": lambda D: vote(D, ["A", "B", "C", "D", "E1", "E2"], ["A", "B", "C", "D", "E1", "E2"]),
    "G1": lambda D: vote(D, ["B", "C", "D"], ["B"]),
    "G2": lambda D: consensus(D, ["B", "C", "D"]),
}


def fit_predict(name, Dt, it, De, ie):
    """Ayar kümesi (Dt, it) ile kur, (De, ie)'de tahmin et; ikinci değer ayarın özeti."""
    if name == "F5":
        q = nb_fit(Dt, it, ["B", "C", "D"])
        return nb_predict(De, ie, q, True, "A"), "q"
    if name == "G3":
        q = nb_fit(Dt, it, ["B", "C", "D"])
        return nb_predict(De, ie, q, False, "B"), "q"
    if name == "F6":
        t = gate_fit(Dt, it, Dt["pa"].max(axis=1), "B", "A", GRID_A)
        return gate_predict(De, ie, De["pa"].max(axis=1), "B", "A", t), f"t={t}"
    if name == "G5":
        t = gate_fit(Dt, it, Dt["conf"]["B"], "C", "B", GRID_B)
        return gate_predict(De, ie, De["conf"]["B"], "C", "B", t), f"t={t}"
    if name == "F7":
        mdl = stack_fit(Dt, it, ["B", "C", "D"], True)
        return stack_predict(De, ie, ["B", "C", "D"], True, mdl, "A"), "w=" + ",".join(f"{x:.2f}" for x in mdl[0])
    if name == "G4":
        mdl = stack_fit(Dt, it, ["B", "C", "D"], False)
        return stack_predict(De, ie, ["B", "C", "D"], False, mdl, "B"), "w=" + ",".join(f"{x:.2f}" for x in mdl[0])
    raise KeyError(name)


def paired(x, y, rng_seed=SEED):
    d = x - y
    rng = np.random.default_rng(rng_seed)
    idx = rng.integers(0, len(d), size=(10_000, len(d)))
    boot = d[idx].mean(axis=1)
    lo, hi = np.percentile(boot, [2.5, 97.5])
    nz = d[d != 0]
    p = stats.wilcoxon(nz, zero_method="wilcox").pvalue if len(nz) else 1.0
    return {
        "diff": 100 * d.mean(),
        "lo": 100 * lo,
        "hi": 100 * hi,
        "p": float(p),
        "win": int((d > 0).sum()),
        "loss": int((d < 0).sum()),
    }


def holm(ps):
    order = sorted(range(len(ps)), key=lambda i: ps[i])
    adj = [0.0] * len(ps)
    run = 0.0
    for r, i in enumerate(order):
        run = max(run, min(1.0, (len(ps) - r) * ps[i]))
        adj[i] = run
    return adj


def yule_q(a, b):
    n11 = int((a & b).sum())
    n00 = int((~a & ~b).sum())
    n10 = int((a & ~b).sum())
    n01 = int((~a & b).sum())
    den = n11 * n00 + n10 * n01
    q = (n11 * n00 - n10 * n01) / den if den else float("nan")
    po = (n11 + n00) / len(a)
    pa_, pb_ = a.mean(), b.mean()
    pe = pa_ * pb_ + (1 - pa_) * (1 - pb_)
    kappa = (po - pe) / (1 - pe) if pe < 1 else float("nan")
    return n11, n10, n01, n00, q, kappa


def ton():
    S = {s: load_set(s) for s in ("giantsteps", "gtzan")}
    for s, D in S.items():
        print(f"# {s}: {len(D['ids'])} parça; A argmax ≠ tahmin: {D['argmax_mismatch']}")
    print()

    print("## Tanılar (tam doğru üzerinden)")
    for s, D in S.items():
        L = D["label"]
        ok = {m: D["pred"][m] == L for m in "ABCD"}
        print(f"### {s}")
        print("çift | ikisi doğru | yalnız ilk | yalnız ikinci | ikisi yanlış | Yule Q | κ")
        for a_, b_ in [("A", "B"), ("A", "C"), ("A", "D"), ("B", "C"), ("B", "D"), ("C", "D")]:
            n11, n10, n01, n00, q, k = yule_q(ok[a_], ok[b_])
            print(f"{a_}-{b_} | {n11} | {n10} | {n01} | {n00} | {q:.3f} | {k:.3f}")
        sc = {m: W[L, D["pred"][m]] for m in "ABCD"}
        a_wrong = ~ok["A"]
        rescue = a_wrong & (ok["B"] | ok["C"] | ok["D"])
        print(f"A yanlış: {int(a_wrong.sum())}; bunların B/C/D'den biri doğru: {int(rescue.sum())}")
        b_wrong = ~ok["B"]
        print(f"B yanlış: {int(b_wrong.sum())}; bunların C/D'den biri doğru: {int((b_wrong & (ok['C'] | ok['D'])).sum())}")
        print(f"kâhin ABCD: {100 * np.maximum.reduce([sc[m] for m in 'ABCD']).mean():.2f}; "
              f"kâhin BCD: {100 * np.maximum.reduce([sc[m] for m in 'BCD']).mean():.2f}")
        for m in "ABCD":
            mt = metrics(L, D["pred"][m])
            print(f"tek {m}: MIREX {mt['mirex']:.2f}, tam {mt['tam']:.1f}, Camelot {mt['camelot']:.1f}")
        print()

    # Çapraz set tahminleri
    est = {s: {} for s in S}
    notes = {s: {} for s in S}
    for name, fn in PARAMLESS.items():
        for s, D in S.items():
            est[s][name] = fn(D)
    other = {"giantsteps": "gtzan", "gtzan": "giantsteps"}
    for name in ("F5", "F6", "F7", "G3", "G4", "G5"):
        for s, D in S.items():
            Dt = S[other[s]]
            e, note = fit_predict(name, Dt, np.arange(len(Dt["label"])), D, np.arange(len(D["label"])))
            est[s][name] = e
            notes[s][name] = f"ayar {other[s]}: {note}"
    for s, D in S.items():
        for m in "ABCD":
            est[s][m] = D["pred"][m]

    fam = {"1": (["F1", "F2", "F3", "F4", "F5", "F6", "F7"], "A"), "2": (["G1", "G2", "G3", "G4", "G5"], "B")}
    for f, (cands, base) in fam.items():
        print(f"## Aile {f} (taban {base})")
        res = {s: {} for s in S}
        for s, D in S.items():
            L = D["label"]
            mb = metrics(L, est[s][base])
            for c in cands:
                mc = metrics(L, est[s][c])
                pr = paired(mc["scores"], mb["scores"])
                res[s][c] = (mc, pr, mb)
        for s in S:
            adj = holm([res[s][c][1]["p"] for c in cands])
            print(f"### {s}")
            print("aday | MIREX | tam | Camelot | fark | %95 GA | kazanan/kaybeden | Wilcoxon p | Holm p | not")
            mb = res[s][cands[0]][2]
            print(f"{base} (taban) | {mb['mirex']:.2f} | {mb['tam']:.1f} | {mb['camelot']:.1f} | | | | | |")
            for c, ap in zip(cands, adj):
                mc, pr, _ = res[s][c]
                print(f"{c} | {mc['mirex']:.2f} | {mc['tam']:.1f} | {mc['camelot']:.1f} | {pr['diff']:+.2f} | "
                      f"{pr['lo']:+.2f} … {pr['hi']:+.2f} | {pr['win']}/{pr['loss']} | {pr['p']:.3g} | {ap:.3g} | "
                      f"{notes[s].get(c, 'parametresiz')}")
            print()
        print(f"### Karar (aile {f})")
        adj_gs = holm([res["giantsteps"][c][1]["p"] for c in cands])
        for c, ap in zip(cands, adj_gs):
            mg, pg, bg = res["giantsteps"][c]
            _, pz, _ = res["gtzan"][c]
            a_ = pg["diff"] >= 1.0
            b_ = pz["diff"] >= 0.0
            c_ = (mg["tam"] >= bg["tam"] - 1.0) and (mg["camelot"] >= bg["camelot"] - 1.0)
            kabul = a_ and b_ and c_
            day = kabul and pg["lo"] > 0 and ap < 0.05
            print(f"{c}: GS {pg['diff']:+.2f} ({'✓' if a_ else '✗'} ≥ +1), GTZAN {pz['diff']:+.2f} "
                  f"({'✓' if b_ else '✗'} ≥ 0), ürün koşulu {'✓' if c_ else '✗'} → "
                  f"{'DAYANIKLI KABUL' if day else ('KABUL' if kabul else 'red')}")
        print()

    print("## Keşif F8 (A, B, C, D, E1, E2 çoğunluk)")
    for s, D in S.items():
        L = D["label"]
        mc, mb = metrics(L, est[s]["F8"]), metrics(L, est[s]["A"])
        pr = paired(mc["scores"], mb["scores"])
        print(f"{s}: MIREX {mc['mirex']:.2f} (A {mb['mirex']:.2f}), fark {pr['diff']:+.2f} ({pr['lo']:+.2f} … {pr['hi']:+.2f})")
    print()

    print("## Bilgi: set içi 5 katlı çapraz doğrulama (karara girmez)")
    for s, D in S.items():
        n = len(D["label"])
        rng = np.random.default_rng(SEED)
        perm = rng.permutation(n)
        folds = np.array_split(perm, 5)
        line = []
        for name in ("F5", "F6", "F7", "G3", "G4", "G5"):
            pred = np.zeros(n, dtype=int)
            for k in range(5):
                te = np.sort(folds[k])
                tr = np.sort(np.concatenate([folds[j] for j in range(5) if j != k]))
                pred[te], _ = fit_predict(name, D, tr, D, te)
            line.append(f"{name} {metrics(D['label'], pred)['mirex']:.2f}")
        print(f"{s}: " + ", ".join(line))


# ---------------------------------------------------------------- ritim


def ritim():
    R = ARAS / "ritim-olcum"
    files = {
        "R0": R / "gtzan-lyraska-2026-11-06.jsonl",
        "R1": R / "gtzan-lyraska-modelli-2026-11-07.jsonl",
        "small0": R / "gtzan-beatthis-small0-2026-11-06.jsonl",
        "final0": R / "gtzan-beatthis-final0-2026-11-06.jsonl",
    }

    def norm(n):
        return n.replace(".wav", "")

    raw = {}
    for k, p in files.items():
        raw[k] = {norm(json.loads(l)["sarki"]): json.loads(l) for l in open(p) if l.strip()}
    ids = sorted(set.intersection(*[set(v) for v in raw.values()]))
    keep, dropped = [], 0
    for i in ids:
        g = [raw[k][i].get("gercek_bpm") for k in raw]
        if any(x is None for x in g) or max(g) - min(g) > 0.5:
            dropped += 1
            continue
        keep.append(i)
    print(f"ortak {len(ids)}, atılan (gerçek tempo yok ya da farklı) {dropped}, kalan {len(keep)}")

    def acc(bpm, true, mults):
        if bpm is None or not bpm:
            return False
        return any(abs(bpm * m / true - 1) <= 0.04 for m in mults)

    M1, M2 = [1.0], [1.0, 2.0, 0.5, 3.0, 1 / 3]
    true = np.array([raw["R1"][i]["gercek_bpm"] for i in keep])
    mism = 0
    for k in raw:
        for i in keep:
            r = raw[k][i]
            a1 = acc(r.get("bpm"), r["gercek_bpm"], M1)
            if a1 != bool(r.get("acc1")):
                mism += 1
    print(f"ACC1 yeniden hesap ↔ dosya uyuşmazlığı: {mism}")

    F = {k: np.array([raw[k][i]["vurus_f"] or 0.0 for i in keep]) for k in raw}
    A1 = {k: np.array([acc(raw[k][i].get("bpm"), true[j], M1) for j, i in enumerate(keep)]) for k in raw}
    for k in raw:
        print(f"{k}: vuruş F {F[k].mean():.3f}, ACC1 {A1[k].mean():.3f}")
    for a, b in [("R0", "R1"), ("small0", "final0"), ("R1", "final0")]:
        orc = np.maximum(F[a], F[b]).mean()
        n11, n10, n01, n00, q, kap = yule_q(F[a] >= 0.9, F[b] >= 0.9)
        m11, m10, m01, m00, qa, _ = yule_q(A1[a], A1[b])
        print(f"{a}-{b}: kâhin F {orc:.3f}; F≥0,9: {n11}/{n10}/{n01}/{n00} Q {q:.3f}; "
              f"ACC1 ikisi de yanlış {m00} ({100 * m00 / len(keep):.1f}%), Q {qa:.3f}")

    def t1(i):
        vals = [raw[k][i].get("bpm") for k in ("R0", "R1", "final0")]
        vals = [v for v in vals if v]
        if len(vals) == 3:
            return float(np.median(vals))
        return raw["R1"][i].get("bpm") or (vals[0] if vals else None)

    def t2(i):
        return raw["R1"][i].get("bpm") or raw["R0"][i].get("bpm")

    for nm, fn in (("T1 ortanca(R0, R1, final0)", t1), ("T2 R1, yoksa R0", t2)):
        a1 = np.array([acc(fn(i), true[j], M1) for j, i in enumerate(keep)])
        a2 = np.array([acc(fn(i), true[j], M2) for j, i in enumerate(keep)])
        b = int((a1 & ~A1["R1"]).sum())
        c = int((~a1 & A1["R1"]).sum())
        p = stats.binomtest(b, b + c, 0.5).pvalue if b + c else 1.0
        print(f"{nm}: ACC1 {a1.mean():.3f}, ACC2 {a2.mean():.3f}; R1'e karşı kazanan {b} / kaybeden {c}, McNemar p {p:.3g}")


# ---------------------------------------------------------------- tını


def tini():
    T = ARAS / "tini-olcum"

    def load(p):
        rows = [json.loads(l) for l in gzip.open(p, "rt") if l.strip()]
        return {r["parca"]: r for r in rows}

    clap, panns = load(T / "gtzan-clap-2026-11-13.jsonl.gz"), load(T / "gtzan-panns-2026-11-13.jsonl.gz")
    print(f"CLAP {len(clap)} parça, PANNs {len(panns)}; bölmeler {sorted({r['bolme'] for r in clap.values()})}")
    # dosya sırası (kararlı sıra); vektörü olmayan (açılamayan jazz.00054) ve bölme dışı ("yok") parçalar atılır
    ids = [p for p in clap if p in panns and "vektor" in clap[p] and "vektor" in panns[p]]
    ids = [p for p in ids if clap[p]["bolme"] in ("egitim", "dogrulama", "test")]
    assert all(clap[p]["bolme"] == panns[p]["bolme"] and clap[p]["tur"] == panns[p]["tur"] for p in ids)
    genres = sorted({clap[p]["tur"] for p in ids})
    gi = {g: i for i, g in enumerate(genres)}
    split = np.array([clap[p]["bolme"] for p in ids])
    y = np.array([gi[clap[p]["tur"]] for p in ids])
    X = {"clap": np.array([clap[p]["vektor"] for p in ids]), "panns": np.array([panns[p]["vektor"] for p in ids])}
    tr_name = [s for s in set(split) if s.startswith("egit")][0]
    va_name = [s for s in set(split) if s.startswith("dogru")][0]
    te_name = [s for s in set(split) if s.startswith("test")][0]
    tr, va, te = (np.flatnonzero(split == n) for n in (tr_name, va_name, te_name))
    print(f"eğitim {len(tr)}, doğrulama {len(va)}, test {len(te)}")
    KS = [1, 3, 5, 7, 9, 11, 15, 21]

    def z(ref, q, v):
        mu = v[ref].mean(axis=0)
        sd = v[ref].std(axis=0)
        sd[sd == 0] = np.inf
        return (v[ref] - mu) / sd, (v[q] - mu) / sd

    def dist_eu(ref, q, v):
        a, b = z(ref, q, v)
        return np.sqrt(((b[:, None, :] - a[None, :, :]) ** 2).sum(axis=2))

    def knn(dist, ref, k):
        out = []
        for row in dist:
            order = np.argsort(row, kind="stable")[:k]
            votes = np.zeros(len(genres))
            first = np.full(len(genres), np.inf)
            for rank, j in enumerate(order):
                g = y[ref[j]]
                votes[g] += 1
                first[g] = min(first[g], rank)
            best = votes.max()
            tied = np.flatnonzero(votes == best)
            out.append(tied[np.argmin(first[tied])])
        return np.array(out)

    def run(distfn):
        dv = distfn(tr, va)
        accs = [(knn(dv, tr, k) == y[va]).mean() for k in KS]
        k = KS[int(np.argmax(accs))]
        ref = np.concatenate([tr, va])
        pred = knn(distfn(ref, te), ref, k)
        return k, pred == y[te]

    def eu(name):
        return lambda r, q: dist_eu(r, q, X[name])

    def concat(r, q):
        parts = []
        for name in ("clap", "panns"):
            a, b = z(r, q, X[name])
            s = 1 / math.sqrt(X[name].shape[1])
            parts.append((a * s, b * s))
        a = np.concatenate([p[0] for p in parts], axis=1)
        b = np.concatenate([p[1] for p in parts], axis=1)
        return np.sqrt(((b[:, None, :] - a[None, :, :]) ** 2).sum(axis=2))

    def late(r, q):
        tot = 0
        for name in ("clap", "panns"):
            dref = dist_eu(r, r, X[name])
            med = np.median(dref[np.triu_indices(len(r), 1)])
            tot = tot + dist_eu(r, q, X[name]) / med
        return tot

    base = {}
    for name in ("clap", "panns"):
        k, ok = run(eu(name))
        base[name] = ok
        print(f"{name}: k={k}, test {int(ok.sum())}/{len(ok)} = {100 * ok.mean():.1f}%")
    want = {"clap": (251, 290), "panns": (226, 290)}
    if any(int(base[n].sum()) != want[n][0] for n in want):
        print("YENİDEN ÜRETİM TUTMADI: füzyon hesaplanmadı (ön kayıt §3)")
        return
    for nm, fn in (("H1 birleştirme", concat), ("H2 geç füzyon", late)):
        k, ok = run(fn)
        b = int((ok & ~base["clap"]).sum())
        c = int((~ok & base["clap"]).sum())
        p = stats.binomtest(b, b + c, 0.5).pvalue if b + c else 1.0
        rng = np.random.default_rng(SEED)
        bs = ok[rng.integers(0, len(ok), size=(10_000, len(ok)))].mean(axis=1)
        lo, hi = np.percentile(bs, [2.5, 97.5])
        print(f"{nm}: k={k}, test {int(ok.sum())}/{len(ok)} = {100 * ok.mean():.1f}% "
              f"(%95 GA {100 * lo:.1f}–{100 * hi:.1f}); CLAP'e karşı +{b}/−{c}, McNemar p {p:.3g}")


# ---------------------------------------------------------------- ton: sağlamlık (ön kayıt dışı, inceleme sonrası)


def saglamlik():
    """GTZAN'da F3 − A farkının alt kümelere dayanıklılığı (bilgi; karara girmez)."""
    D = load_set("gtzan")
    L = D["label"]
    f3 = consensus(D, ["A", "B", "C"])
    sa, sf = W[L, D["pred"]["A"]], W[L, f3]
    tur = np.array([p.split(".")[0] for p in D["ids"]])
    bolme = {
        json.loads(l)["parca"]: json.loads(l)["bolme"]
        for l in gzip.open(ARAS / "tini-olcum" / "gtzan-clap-2026-11-13.jsonl.gz", "rt")
        if l.strip()
    }
    ff = np.array([bolme.get(p) in ("egitim", "dogrulama", "test") for p in D["ids"]])

    def line(name, mask):
        pr = paired(sf[mask], sa[mask])
        print(f"{name}: {int(mask.sum())} parça, F3 − A {pr['diff']:+.2f} ({pr['lo']:+.2f} … {pr['hi']:+.2f}), "
              f"{pr['win']}/{pr['loss']}, Wilcoxon p {pr['p']:.3g}")

    line("hepsi", np.ones(len(L), bool))
    line("fault-filtered (tekrar ve bozuk parçalar çıkınca)", ff)
    line("blues hariç", tur != "blues")
    line("fault-filtered ve blues hariç", ff & (tur != "blues"))
    for g in sorted(set(tur)):
        line(f"tür {g}", tur == g)


if __name__ == "__main__":
    {"ton": ton, "ritim": ritim, "tini": tini, "saglamlik": saglamlik}[sys.argv[1]]()
