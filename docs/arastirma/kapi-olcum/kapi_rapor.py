"""M1c raporu: `kapi_olcum ciftler` çıktısından §5 (ses denetimi) ve §6 (kapı) tabloları.

Yöntem ve önceden yazılı kabul: docs/dj/M1C-IKI-ASAMALI-KAPI.md. Kullanım:

    python3 -I kapi_rapor.py <gtzan ciftler.jsonl> <ballroom ciftler.jsonl>

Yalnızca standart kütüphane; deterministik (tohum 20261206).
"""

import json
import random
import sys

SEED = 20261206
BOOT = 2000
DANCE = {"disco", "hiphop", "pop", "reggae"}


def load(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def label(p):
    """§4: iyi / kötü / gri."""
    if not p["izgara_dogru"]:
        return "kotu"
    d, k = p["delta_ms"], p["kayma_ms"]
    if d is None:
        return "kotu"
    k = 0.0 if k is None else k
    if abs(d) <= 10 and abs(k) <= 10:
        return "iyi"
    if abs(d) > 20 or abs(k) > 20:
        return "kotu"
    return "gri"


def verdict(p, shift):
    return next(v["hukum"] for v in p["denetim"] if v["kaydirma_ms"] == shift)


def song_rule(c, rule):
    if not c["sabit"]:
        return False
    if rule == "K3":
        return True
    if rule == "K0":
        return c["dj_hazir"]
    if rule == "K1":
        return c["ortanca"] <= 10 and c["olcu"] >= 0.5
    if rule == "K2":
        return c["ortanca"] <= 12 and c["p95"] <= 30 and c["p99"] <= 60 and c["olcu"] >= 0.5
    raise ValueError(rule)


def admitted(p, rule, audio):
    ok = song_rule(p["a_kosul"], rule) and song_rule(p["b_kosul"], rule)
    return ok and (not audio or verdict(p, 0.0) != "kaldi")


def rate(xs):
    return sum(xs) / len(xs) if xs else float("nan")


def f5_metrics(pairs):
    good = [p for p in pairs if label(p) == "iyi"]
    bad = [p for p in pairs if label(p) == "kotu"]
    passed = [p for p in pairs if verdict(p, 0.0) == "gecti"]
    catches = [verdict(p, s) == "kaldi" for p in passed for s in (20.0, -20.0)]
    return {
        "cift": len(pairs),
        "iyi": len(good),
        "kotu": len(bad),
        "gri": len(pairs) - len(good) - len(bad),
        "F-a iyi→kaldı": rate([verdict(p, 0.0) == "kaldi" for p in good]),
        "F-b ±20→kaldı": rate(catches),
        "F-c kötü→geçti": rate([verdict(p, 0.0) == "gecti" for p in bad]),
        "kötü→ölçülemedi": rate([verdict(p, 0.0) == "olculemedi" for p in bad]),
        "F-d iyi→ölçülemedi": rate([verdict(p, 0.0) == "olculemedi" for p in good]),
    }


def f5_ok(m):
    return (
        m["F-a iyi→kaldı"] <= 0.05
        and m["F-b ±20→kaldı"] >= 0.90
        and m["F-c kötü→geçti"] <= 0.10
        and m["F-d iyi→ölçülemedi"] <= 0.25
    )


def agreement(pairs):
    diffs = []
    for p in pairs:
        if label(p) == "gri" or not p["izgara_dogru"] or p["delta_ms"] is None:
            continue
        v = next(v for v in p["denetim"] if v["kaydirma_ms"] == 0.0)
        if v["ortanca_gecikme_ms"] is not None and v["hukum"] != "olculemedi":
            diffs.append(abs(v["ortanca_gecikme_ms"] - p["delta_ms"]))
    diffs.sort()
    if not diffs:
        return None
    return diffs[len(diffs) // 2], diffs[int(0.9 * (len(diffs) - 1))], len(diffs)


def gate_stats(pairs, rule, audio):
    adm = [p for p in pairs if admitted(p, rule, audio)]
    labels = [label(p) for p in adm]
    good, bad, gray = labels.count("iyi"), labels.count("kotu"), labels.count("gri")
    prec = good / (good + bad) if good + bad else float("nan")
    cons = good / (good + bad + gray) if adm else float("nan")
    return len(adm) / len(pairs), prec, cons, len(adm)


def bootstrap_precision(pairs, rule, audio, rng):
    by_a = {}
    for p in pairs:
        by_a.setdefault(p["a"], []).append(p)
    keys = sorted(by_a)
    vals = []
    for _ in range(BOOT):
        sample = [p for k in (rng.choice(keys) for _ in keys) for p in by_a[k]]
        _, prec, _, _ = gate_stats(sample, rule, audio)
        if prec == prec:
            vals.append(prec)
    vals.sort()
    return vals[int(0.025 * (len(vals) - 1))], vals[int(0.975 * (len(vals) - 1))]


def fmt(x):
    return "-" if x != x else f"{x:.3f}"


def main():
    gtzan, ballroom = load(sys.argv[1]), load(sys.argv[2])
    sets = {"GTZAN dans": [p for p in gtzan if p["tur_a"] in DANCE and p["tur_b"] in DANCE]}
    sets["GTZAN hepsi"] = gtzan
    sets["Ballroom"] = ballroom
    print("## §5 ses denetimi\n")
    f5 = {}
    for name, pairs in sets.items():
        m = f5_metrics(pairs)
        f5[name] = f5_ok(m)
        print(f"{name}: " + ", ".join(f"{k} {fmt(v) if isinstance(v, float) else v}" for k, v in m.items()))
        print(f"  uyum |ölçülen − Δ| (ortanca, %90, n): {agreement(pairs)}; kabul: {f5[name]}")
    audio_ok = f5["GTZAN dans"] and f5["Ballroom"]
    print(f"\nSes denetimi kabul (GTZAN dans ve Ballroom): {audio_ok}\n")
    print("## §6 kapı\n")
    print("| Set | Kural | Ses | Kapsam | Kesinlik [%95 GA] | Temkinli | Geçen |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    table = {}
    for name in ("GTZAN hepsi", "Ballroom"):
        pairs = sets[name]
        rng = random.Random(SEED)
        for rule in ("K0", "K1", "K2", "K3"):
            for audio in (False, True):
                cov, prec, cons, n = gate_stats(pairs, rule, audio)
                lo, hi = bootstrap_precision(pairs, rule, audio, rng)
                table[(name, rule, audio)] = (cov, prec, lo)
                print(
                    f"| {name} | {rule} | {'evet' if audio else 'hayır'} | {fmt(cov)} | "
                    f"{fmt(prec)} [{fmt(lo)}–{fmt(hi)}] | {fmt(cons)} | {n} |"
                )
    # Karar kuralı (§6).
    order = ["K0", "K1", "K2", "K3"]
    candidates = [(r, a) for r in order for a in ((False, True) if audio_ok else (False,))]
    fit = [c for c in candidates if table[("GTZAN hepsi", *c)][1] >= 0.95]
    print()
    if not fit:
        print("Karar: GTZAN'da kesinliği ≥ 0,95 olan aday yok → K0 kalır.")
        return
    best = max(fit, key=lambda c: table[("GTZAN hepsi", *c)][0])
    # Kapsam farkı < 0,02 ise daha sıkı olan.
    best_cov = table[("GTZAN hepsi", *best)][0]
    tight = [c for c in fit if best_cov - table[("GTZAN hepsi", *c)][0] < 0.02]
    chosen = min(tight, key=lambda c: (order.index(c[0]), c[1]))
    cov_b, prec_b, lo_b = table[("Ballroom", *chosen)]
    k0_cov = table[("Ballroom", "K0", False)][0]
    ok = prec_b >= 0.95 and lo_b >= 0.90 and cov_b > k0_cov
    print(
        f"Seçilen (GTZAN): {chosen[0]}, ses denetimi {'evet' if chosen[1] else 'hayır'}. "
        f"Ballroom: kesinlik {fmt(prec_b)}, GA alt {fmt(lo_b)}, kapsam {fmt(cov_b)} (K0 tek başına {fmt(k0_cov)}). "
        f"Doğrulama: {'TUTTU' if ok else 'TUTMADI → K0 kalır'}"
    )


if __name__ == "__main__":
    main()
