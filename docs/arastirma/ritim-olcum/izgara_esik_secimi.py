"""M1b ikinci adım: "DJ'e hazır" eşiklerinin çapraz doğrulamayla seçimi.

Kullanım: python3 -I izgara_esik_secimi.py <modelli.jsonl> [<modelsiz.jsonl>]
Yalnızca standart kütüphane. Yöntem README'de ("M1b ikinci adım"), ölçümden önce yazıldı:
- olumlu: vuruş F ≥ 0,9; amaç kesinlik ≥ 0,92 iken en yüksek TPR;
- aile (i) eşik ızgarası (ortanca, %95, %99, ölçü güveni), aile (ii) tek puan tek eşik;
- eğitimde seçim: kesinlik ≥ 0,92, ≥ 20 hazır; en yüksek TPR, 0,01 içinde eşit; en az k, en yüksek kesinlik,
  en az hazır;
- tür × etiket tabakalı 5 kat, tohum 20261112; 2000 bootstrap; 20 tohumla tekrar; rock tutma; tür tür tutma.
"""

import json
import random
import sys
from collections import defaultdict

SEED = 20261112
BOOT = 2000
GOOD = 0.9
MIN_PREC = 0.92
MIN_READY = 20
TIE = 0.01
FAMILY_TIE = 0.02
FOLDS = 5
REPEATS = 20
HOLDOUT = "rock"
INF = float("inf")


def val(r, key):
    v = r.get(key)
    return INF if v is None else v


def gates(r):
    """Sabit koşullar (ayarlanmaz): ızgara, sabit tempo, aksak değil, tek bölüm, kapsam."""
    if not r.get("izgara_bpm_tam"):
        return False
    if r["degisken_tempo"] or r["aksak"] or r["izgara_bolum"] != 1:
        return False
    k = r.get("izgara_kapsam") or 0
    return k >= 32 and k >= 0.8 * r["vurus_sayisi"]


def rule_flag(r, med, p95, p99, meter):
    if not gates(r):
        return False
    if val(r, "izgara_artik_ortanca_ms") > med:
        return False
    if val(r, "izgara_artik_p95_ms") > p95:
        return False
    if val(r, "izgara_artik_p99_ms") > p99:
        return False
    return meter is None or (r.get("olcu_guveni") or 0) >= meter


def name_of(rule):
    fam, med, p95, p99, meter = rule
    parts = []
    for label, v in [("ortanca", med), ("%95", p95), ("%99", p99)]:
        if v != INF:
            parts.append(f"{label} ≤ {fmt(v)}")
    if meter is not None:
        parts.append(f"ölçü ≥ {fmt(meter)}")
    return f"({fam}) " + (", ".join(parts) if parts else "yalnızca sabit koşullar")


def fmt(x):
    if isinstance(x, float) and x.is_integer():
        x = int(x)
    return str(x).replace(".", ",")


def f3(x):
    return "-" if x is None else f"{x:.3f}".replace(".", ",")


def candidates():
    fam1 = []
    for med in [8, 9, 10, 11, 12, 14, INF]:
        for p95 in [20, 25, 30, 35, 40, INF]:
            for p99 in [40, 50, 60, 80, INF]:
                for meter in [0.5, None]:
                    fam1.append(("i", med, p95, p99, meter))
    fam2 = [("ii", INF, float(t), INF, None) for t in range(10, 61)]
    fam2 += [("ii", t / 2, INF, INF, None) for t in range(10, 41)]
    return fam1, fam2


def k_of(rule):
    _, med, p95, p99, meter = rule
    return sum(v != INF for v in (med, p95, p99)) + (meter is not None)


def masks(rows, rules):
    out = {}
    for rule in rules:
        m = 0
        for i, r in enumerate(rows):
            if rule_flag(r, *rule[1:]):
                m |= 1 << i
        out[rule] = m
    return out


def counts(flag, pos, scope):
    """(tp, fp, p, n) kapsam maskesinde."""
    f = flag & scope
    p = pos & scope
    tp = (f & p).bit_count()
    fp = f.bit_count() - tp
    np_ = p.bit_count()
    return tp, fp, np_, scope.bit_count() - np_


def select(rules, fmask, pos, scope):
    """Eğitim kapsamında önceden yazılan kurala göre seçim; uygun kural yoksa None."""
    ok = []
    for rule in rules:
        tp, fp, p, _ = counts(fmask[rule], pos, scope)
        ready = tp + fp
        if ready < MIN_READY:
            continue
        prec = tp / ready
        if prec < MIN_PREC:
            continue
        ok.append((tp / p, prec, ready, rule))
    if not ok:
        return None
    best = max(t for t, *_ in ok)
    tied = [c for c in ok if c[0] >= best - TIE]
    tied.sort(key=lambda c: (k_of(c[3]), -c[1], c[2]))
    return tied[0][3]


def strat_folds(rows, pos_list, seed):
    rng = random.Random(seed)
    groups = defaultdict(list)
    for i, r in enumerate(rows):
        groups[(r["tur"], pos_list[i])].append(i)
    order = []
    for key in sorted(groups):
        g = groups[key][:]
        rng.shuffle(g)
        order += g
    fold = [0] * len(rows)
    for j, i in enumerate(order):
        fold[i] = j % FOLDS
    return fold


def cross_validate(rules, fmask, pos, n, fold):
    """Dış-örnek tahmin maskesi ve kat kat seçilen kurallar."""
    full = (1 << n) - 1
    pred = 0
    chosen = []
    for k in range(FOLDS):
        test = 0
        for i in range(n):
            if fold[i] == k:
                test |= 1 << i
        train = full & ~test
        rule = select(rules, fmask, pos, train)
        chosen.append((rule, test))
        if rule is not None:
            pred |= fmask[rule] & test
    return pred, chosen


def rates(pred_list, pos_list, idx):
    tp = fp = p = 0
    for i in idx:
        if pos_list[i]:
            p += 1
            tp += pred_list[i]
        else:
            fp += pred_list[i]
    n = len(idx) - p
    ready = tp + fp
    return (
        tp / p if p else None,
        fp / n if n else None,
        tp / ready if ready else None,
        ready,
    )


def boot(pred_list, pos_list, rng):
    n = len(pred_list)
    tprs, fprs, precs = [], [], []
    for _ in range(BOOT):
        idx = [rng.randrange(n) for _ in range(n)]
        t, f, pr, _ = rates(pred_list, pos_list, idx)
        if t is not None:
            tprs.append(t)
        if f is not None:
            fprs.append(f)
        if pr is not None:
            precs.append(pr)

    def ci(v):
        v.sort()
        return v[int(0.025 * len(v))], v[min(len(v) - 1, int(0.975 * len(v)))]

    return ci(tprs), ci(fprs), ci(precs)


def auc(scored):
    pos = [s for s, y in scored if y]
    neg = [s for s, y in scored if not y]
    if not pos or not neg:
        return None
    allv = sorted(scored, key=lambda x: x[0])
    ranks = {}
    i = 0
    while i < len(allv):
        j = i
        while j < len(allv) and allv[j][0] == allv[i][0]:
            j += 1
        ranks[allv[i][0]] = (i + j + 1) / 2
        i = j
    r = sum(ranks[s] for s in pos)
    return (r - len(pos) * (len(pos) + 1) / 2) / (len(pos) * len(neg))


def score_of(rule, r):
    """Seçilen kuralın sürekli güveni: sabit koşullar geçmezse en kötü, geçerse −seçilen artık."""
    if not gates(r):
        return -INF
    _, med, p95, p99, _ = rule
    key = "izgara_artik_p95_ms" if p95 != INF or med == INF else "izgara_artik_ortanca_ms"
    return -val(r, key)


def load(path):
    rows = [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]
    return [r for r in rows if "hata" not in r]


def bits_to_list(m, n):
    return [(m >> i) & 1 for i in range(n)]


def report_cv(title, rules, rows, fmask, pos, pos_list, rng):
    n = len(rows)
    fold = strat_folds(rows, pos_list, SEED)
    pred, chosen = cross_validate(rules, fmask, pos, n, fold)
    pl = bits_to_list(pred, n)
    tpr, fpr, prec, ready = rates(pl, pos_list, range(n))
    (tl, th), (fl, fh), (pl_, ph) = boot(pl, pos_list, rng)
    print(f"### {title}\n")
    print(
        f"Dış örnek (birleştirilmiş, {n} şarkı): hazır {ready}, TPR **{f3(tpr)}** [{f3(tl)}–{f3(th)}], "
        f"FPR {f3(fpr)} [{f3(fl)}–{f3(fh)}], kesinlik **{f3(prec)}** [{f3(pl_)}–{f3(ph)}]\n"
    )
    print("| Kat | Eğitimde seçilen | Test TPR | Test FPR | Test kesinlik | Test hazır |")
    print("|---|---|---|---|---|---|")
    for k, (rule, test) in enumerate(chosen):
        idx = [i for i in range(n) if (test >> i) & 1]
        t, f, p, rd = rates(pl, pos_list, idx)
        print(f"| {k + 1} | {name_of(rule) if rule else 'uygun kural yok'} | {f3(t)} | {f3(f)} | {f3(p)} | {rd} |")
    # Kat atamasının oynaklığı.
    reps = []
    for s in range(REPEATS):
        fo = strat_folds(rows, pos_list, SEED + 1 + s)
        pr, _ = cross_validate(rules, fmask, pos, n, fo)
        reps.append(rates(bits_to_list(pr, n), pos_list, range(n)))
    ts = [r[0] for r in reps]
    ps = [r[2] for r in reps if r[2] is not None]
    print(
        f"\n{REPEATS} farklı kat tohumu: TPR ortalama {f3(sum(ts) / len(ts))} ({f3(min(ts))}–{f3(max(ts))}), "
        f"kesinlik ortalama {f3(sum(ps) / len(ps))} ({f3(min(ps))}–{f3(max(ps))})\n"
    )
    return tpr, prec, (tl, th)


def main():
    rows = load(sys.argv[1])
    n = len(rows)
    pos_list = [r["vurus_f"] >= GOOD for r in rows]
    pos = sum(1 << i for i, y in enumerate(pos_list) if y)
    fam1, fam2 = candidates()
    fmask = masks(rows, fam1 + fam2)
    rng = random.Random(SEED)
    print(f"# M1b eşik seçimi: {n} şarkı, olumlu {sum(pos_list)}\n")
    full = (1 << n) - 1
    cur = ("i", 8, 20, 40, 0.5)
    tp, fp, p, nn = counts(fmask[cur], pos, full)
    print(
        f"Bugünkü kural (kopya, kod değerleriyle): hazır {tp + fp}, TPR {f3(tp / p)}, FPR {f3(fp / nn)}, "
        f"kesinlik {f3(tp / (tp + fp))}; kodun bayrağıyla uyuşma "
        f"{sum(1 for i, r in enumerate(rows) if bool((fmask[cur] >> i) & 1) == bool(r['dj_hazir']))}/{n}"
    )
    # Bugünkü kural bu veriden seçilmedi: sayıları zaten dış örnek; GA karşılaştırma için.
    (tl, th), (fl, fh), (pl_, ph) = boot(bits_to_list(fmask[cur], n), pos_list, random.Random(SEED))
    print(f"GA: TPR [{f3(tl)}–{f3(th)}], FPR [{f3(fl)}–{f3(fh)}], kesinlik [{f3(pl_)}–{f3(ph)}]\n")
    print("## Çapraz doğrulama (5 kat, tür × etiket tabakalı)\n")
    r1 = report_cv("Aile (i): eşik ızgarası", fam1, rows, fmask, pos, pos_list, rng)
    r2 = report_cv("Aile (ii): tek puan tek eşik", fam2, rows, fmask, pos, pos_list, rng)
    ok1 = r1[1] is not None and r1[1] >= MIN_PREC
    ok2 = r2[1] is not None and r2[1] >= MIN_PREC
    if ok2 and (not ok1 or r1[0] - r2[0] <= FAMILY_TIE):
        fam_name, fam, cv = "ii", fam2, r2
    else:
        fam_name, fam, cv = "i", fam1, r1
    final = select(fam, fmask, pos, full)
    print(f"## Seçim\n\nSeçilen aile: ({fam_name}). Bütün setteki seçim: **{name_of(final)}**")
    tp, fp, p, nn = counts(fmask[final], pos, full)
    print(
        f"Bütün sette (örnek içi, bilgi için): hazır {tp + fp}, TPR {f3(tp / p)}, FPR {f3(fp / nn)}, "
        f"kesinlik {f3(tp / (tp + fp))}\n"
    )
    sc = [(score_of(final, r), y) for r, y in zip(rows, pos_list)]
    a = auc(sc)
    vals = []
    for _ in range(BOOT):
        s = [sc[rng.randrange(n)] for _ in range(n)]
        v = auc(s)
        if v is not None:
            vals.append(v)
    vals.sort()
    alo, ahi = vals[int(0.025 * len(vals))], vals[int(0.975 * len(vals))]
    print(f"Sürekli güven (sabit koşullar + −seçilen artık) AUC **{f3(a)}** [{f3(alo)}–{f3(ahi)}]")
    accept_rule = cv[1] is not None and cv[1] >= MIN_PREC and cv[2][0] > 0.389
    tier = "≥ 0,8" if a >= 0.8 else "0,7–0,8" if a >= 0.7 else "< 0,7: öldürme yolu (b)"
    verdict = ("kabul" if a >= 0.8 else "sınırda") if accept_rule and a >= 0.7 else "kabul değil"
    print(
        f"\nKural ölçütü: dış-örnek kesinlik {f3(cv[1])} (≥ 0,92?), TPR GA alt ucu {f3(cv[2][0])} (> 0,389?) → "
        f"{'tutuyor' if accept_rule else 'tutmuyor'}; sürekli güven AUC kademesi {tier} → M1b ikinci adım: "
        f"**{verdict}**\n"
    )

    # Tür kırılımı (dış-örnek tahminiyle, seçilen aile).
    fold = strat_folds(rows, pos_list, SEED)
    pred, _ = cross_validate(fam, fmask, pos, n, fold)
    pl = bits_to_list(pred, n)
    cur_l = bits_to_list(fmask[cur], n)
    print("## Tür kırılımı (dış-örnek, seçilen aile; bugünkü kural yanında)\n")
    print("| Tür | Olumlu | Olumsuz | Hazır (bugün → yeni) | TPR (bugün → yeni) | FPR (bugün → yeni) | Kesinlik (yeni) |")
    print("|---|---|---|---|---|---|---|")
    genres = sorted({r["tur"] for r in rows})
    for g in genres:
        idx = [i for i, r in enumerate(rows) if r["tur"] == g]
        t0, f0, _, d0 = rates(cur_l, pos_list, idx)
        t1, f1, p1, d1 = rates(pl, pos_list, idx)
        npos = sum(pos_list[i] for i in idx)
        print(
            f"| {g} | {npos} | {len(idx) - npos} | {d0} → {d1} | {f3(t0)} → {f3(t1)} | {f3(f0)} → {f3(f1)} | {f3(p1)} |"
        )

    # Tutma: önce rock (birincil), sonra her tür.
    print("\n## Türü dışarıda bırakma (seçim öteki 9 türde, ölçüm dışarıdaki türde)\n")
    print("| Dışarıdaki tür | Seçilen | Hazır | TPR (bugünkü kural) | TPR | FPR | Kesinlik |")
    print("|---|---|---|---|---|---|---|")
    for g in [HOLDOUT] + [x for x in genres if x != HOLDOUT]:
        out = sum(1 << i for i, r in enumerate(rows) if r["tur"] == g)
        rule = select(fam, fmask, pos, full & ~out)
        idx = [i for i, r in enumerate(rows) if r["tur"] == g]
        pl_g = bits_to_list(fmask[rule], n) if rule else [0] * n
        t, f, p, d = rates(pl_g, pos_list, idx)
        t0, *_ = rates(cur_l, pos_list, idx)
        mark = "**" if g == HOLDOUT else ""
        print(
            f"| {mark}{g}{mark} | {name_of(rule) if rule else '-'} | {d} | {f3(t0)} | {f3(t)} | {f3(f)} | {f3(p)} |"
        )

    if len(sys.argv) > 2:
        rows2 = load(sys.argv[2])
        pl2 = [rule_flag(r, *final[1:]) for r in rows2]
        cl2 = [rule_flag(r, *cur[1:]) for r in rows2]
        pos2 = [r["vurus_f"] >= GOOD for r in rows2]
        t0, f0, p0, d0 = rates(cl2, pos2, range(len(rows2)))
        t1, f1, p1, d1 = rates(pl2, pos2, range(len(rows2)))
        print(
            f"\n## Modelsiz koşu (ikincil, seçimde kullanılmadı; {len(rows2)} şarkı)\n\n"
            f"Bugünkü kural: hazır {d0}, TPR {f3(t0)}, FPR {f3(f0)}, kesinlik {f3(p0)}. "
            f"Seçilen kural: hazır {d1}, TPR {f3(t1)}, FPR {f3(f1)}, kesinlik {f3(p1)}."
        )


if __name__ == "__main__":
    main()
