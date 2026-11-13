"""`lyrics_align::skip_arcs`'ın bozmaları (7 Kasım 2026, 3. bölüm): hangi küçük söz hangisini ayırır?

`skip_arcs` saf Python'a satır satır çevrildi; tam taramanın kaçan 23 bozması tek tek uygulanır ve 1–6 satırlık,
satırı 1–5 etiketli bütün küçük sözlerde (kelime ayırıcılı ve ayırıcısız sözlük) sonuç (gelen yaylar, başlangıç ve
bitiş cezaları) bozmasızla karşılaştırılır. Çıktı: hiçbir sözde ayrılamayanlar (eşdeğer adayları) ve hepsini ayıran
en küçük söz takımı (açgözlü seçim). Test `atlama_yaylari_ve_cezalari_el_hesabiyla` bu takımı kullanır.

Kullanım: python3 -I atlama_yaylari.py
"""
import itertools

INF = float("inf")
MAX_SKIP = 3

# Bozmanın adı: satır:sütun ve işleç (cargo-mutants'ın listesindeki gibi).
MUTANTS = ["219:39+", "219:39/", "219:48*", "228:45", "230:38-", "230:38*", "232:50", "234:25", "237:33", "237:37-",
           "237:37*", "237:60", "237:64-", "237:64*", "238:56+", "238:56/", "241:32+", "241:32/", "244:27", "244:31",
           "244:52", "244:56", "245:52"]


def skip_arcs(real, state_count, m=None):
    """`real`: harfi olan satırların (ilk, son) etiketi. Rust'taki panik (dizin dışı) "PANİK" döner."""
    sp = [INF] * state_count
    ep = [INF] * state_count
    sp[0] = sp[1] = 0
    ep[state_count - 1] = ep[state_count - 2] = 0

    def line_penalty(a, b):
        if m == "219:39+":
            return 6 + (b - a + 1) + 40
        if m == "219:39/":
            return 6 / (b - a + 1) + 40
        if m == "219:48*":
            return 6 * (b - a * 1) + 40
        return 6 * (b - a + 1) + 40

    penalty = [line_penalty(a, b) for a, b in real]
    skipped = lambda lo, hi: sum(penalty[lo:hi])
    ok = lambda *ix: all(i is not None and 0 <= i < state_count for i in ix)
    incoming = {}
    for j, (a, b) in enumerate(real):
        for k in range(1, MAX_SKIP + 1):
            if j > k:
                prev_end = real[j - k - 1][1]
                first = 2 * prev_end * 1 if m == "228:45" else 2 * prev_end + 1
                target = {"230:38-": 2 * a - 1, "230:38*": 2 * a * 1}.get(m, 2 * a + 1)
                for source in [first, 2 * prev_end + 2]:
                    p = skipped(j // k, j) if m == "232:50" else skipped(j - k, j)
                    incoming.setdefault(target, []).append((source, p))
            elif (j != k) if m == "234:25" else (j == k):
                p = skipped(0, j)
                left = {"237:33": 2 // a + 1 if a else None, "237:37-": 2 * a - 1, "237:37*": 2 * a * 1}.get(m, 2 * a + 1)
                right = {"237:60": 2 + a + 1, "237:64-": 2 * a - 1, "237:64*": 2 * a * 1}.get(m, 2 * a + 1)
                if not ok(left, right):
                    return "PANİK"
                sp[left] = min(sp[right], p)
                right = {"238:56+": 2 + a, "238:56/": 2 // a if a else None}.get(m, 2 * a)
                if not ok(right):
                    return "PANİK"
                sp[2 * a] = min(sp[right], p)
        after = {"241:32+": len(real) + 1 - j, "241:32/": len(real) // 1 - j}.get(m, len(real) - 1 - j)
        if 1 <= after <= MAX_SKIP:
            p = skipped(j + 1, len(real))
            left = {"244:27": 2 + b + 1, "244:31": 2 * b * 1}.get(m, 2 * b + 1)
            right = {"244:52": 2 + b + 1, "244:56": 2 * b * 1}.get(m, 2 * b + 1)
            right2 = {"245:52": 2 + b + 2}.get(m, 2 * b + 2)
            if not ok(left, right, right2, 2 * b + 2):
                return "PANİK"
            ep[left] = min(ep[right], p)
            ep[2 * b + 2] = min(ep[right2], p)
    return sorted((t, tuple(v)) for t, v in incoming.items()), sp, ep


def lyrics(lengths, space):
    """Satır uzunluklarından (etiket) satır aralıkları ve durum sayısı; ayırıcı satırlar arasında bir etiket."""
    real, pos = [], 0
    for i, n in enumerate(lengths):
        pos += 1 if i > 0 and space else 0
        real.append((pos, pos + n - 1))
        pos += n
    return real, 2 * pos + 1


def killed(lengths, space):
    real, count = lyrics(lengths, space)
    base = skip_arcs(real, count)
    return {m for m in MUTANTS if skip_arcs(real, count, m) != base}


if __name__ == "__main__":
    table = {(lengths, space): killed(lengths, space)
             for space in (True, False) for n in range(1, 7) for lengths in itertools.product(range(1, 6), repeat=n)}
    union = set().union(*table.values())
    print("hiçbir sözde ayrılmayan:", [m for m in MUTANTS if m not in union])
    rest = set(union)
    while rest:
        best = max(table, key=lambda c: (len(table[c] & rest), -len(c[0]), -sum(c[0])))
        print("satır uzunlukları", best[0], "ayırıcılı" if best[1] else "ayırıcısız", sorted(table[best] & rest))
        rest -= table[best]
