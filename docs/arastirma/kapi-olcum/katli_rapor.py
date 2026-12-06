"""F5b raporu: `katli_olcum katli` çıktısından seçim (geliştirme) ve kabul (test dans, Ballroom).

Yöntem ve önceden yazılı kabul: docs/dj/F5B-KATLANMIS-DENETIM.md §3–§4. Kullanım:

    python3 -I katli_rapor.py <gtzan katli.jsonl> <gtzan şarkı adları.txt> <ballroom katli.jsonl>

Şarkı adları: `kapi_olcum sarkilar`'ın analiz ettiği bütün GTZAN şarkıları, satır başına bir ad (sıralı listedeki
yeri bölmeyi belirler). Yalnızca standart kütüphane.
"""

import json
import sys

DANCE = {"disco", "hiphop", "pop", "reggae"}
METHODS = ["V1", "V2", "V3", "V4"]
SHIFTS = [0, 1, 2]  # δ = 0, +20, −20 ms


def load(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def label(p):
    """M1c §4: iyi / kötü / gri."""
    if not p["izgara_dogru"] or p["delta_ms"] is None:
        return "kotu"
    d, k = p["delta_ms"], p["kayma_ms"] or 0.0
    if abs(d) <= 10 and abs(k) <= 10:
        return "iyi"
    if abs(d) > 20 or abs(k) > 20:
        return "kotu"
    return "gri"


def rate(xs):
    return sum(xs) / len(xs) if xs else float("nan")


def metrics(pairs, m):
    v = lambda p, i: p["yontemler"][m][i]
    good = [p for p in pairs if label(p) == "iyi"]
    bad = [p for p in pairs if label(p) == "kotu"]
    passed = [p for p in pairs if v(p, 0) == "gecti"]
    return {
        "iyi": len(good),
        "kotu": len(bad),
        "F-a": rate([v(p, 0) == "kaldi" for p in good]),
        "F-b": rate([v(p, i) == "kaldi" for p in passed for i in (1, 2)]),
        "F-c": rate([v(p, 0) == "gecti" for p in bad]),
        "F-d": rate([v(p, 0) == "olculemedi" for p in good]),
        "kötü→ölçülemedi": rate([v(p, 0) == "olculemedi" for p in bad]),
    }


def accepted(x):
    return x["F-a"] <= 0.05 and x["F-b"] >= 0.90 and x["F-c"] <= 0.10 and x["F-d"] <= 0.25


def fmt(x):
    if isinstance(x, int):
        return str(x)
    return "-" if x != x else f"{100 * x:.1f}"


def table(title, pairs):
    print(f"\n### {title} ({len(pairs)} çift)\n")
    print("| Yöntem | iyi | kötü | F-a % | F-b % | F-c % | F-d % | kötü→ölçülemedi % |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    out = {}
    for m in METHODS:
        x = metrics(pairs, m)
        out[m] = x
        print(f"| {m} | " + " | ".join(fmt(v) for v in x.values()) + " |")
    return out


def main():
    gtzan, names_path, ballroom = load(sys.argv[1]), sys.argv[2], load(sys.argv[3])
    with open(names_path, encoding="utf-8") as f:
        order = {n.strip(): i for i, n in enumerate(sorted(l.strip() for l in f if l.strip()))}
    parity = lambda n: order[n] % 2
    dev = [p for p in gtzan if parity(p["a"]) == 0 and parity(p["b"]) == 0]
    test = [p for p in gtzan if parity(p["a"]) == 1 and parity(p["b"]) == 1]
    test_dance = [p for p in test if p["tur_a"] in DANCE and p["tur_b"] in DANCE]

    d = table("Geliştirme (GTZAN, çift sıradaki şarkılar)", dev)
    eligible = [m for m in METHODS if d[m]["F-b"] >= 0.90]
    if not eligible:
        print("\nSeçim: F-b ≥ %90 olan aday yok → kabul edilmedi.")
        return
    best_fa = min(d[m]["F-a"] for m in eligible)
    near = [m for m in eligible if d[m]["F-a"] - best_fa < 0.02]
    best_fd = min(d[m]["F-d"] for m in near)
    chosen = next(m for m in near if d[m]["F-d"] == best_fd)
    print(f"\nSeçilen (yalnız geliştirmeden): {chosen}")

    t = table("Test, dans türleri (GTZAN, tek sıradaki şarkılar)", test_dance)
    if t[chosen]["iyi"] < 100:
        table("Test, bütün türler (bilgi; kabul dans türlerine göre)", test)
    b = table("Doğrulama: Ballroom", ballroom)
    ok_t, ok_b = accepted(t[chosen]), accepted(b[chosen])
    print(
        f"\nKabul ({chosen}): test dans {'TUTTU' if ok_t else 'TUTMADI'}, "
        f"Ballroom {'TUTTU' if ok_b else 'TUTMADI'} → {'KABUL' if ok_t and ok_b else 'KABUL EDİLMEDİ'}"
    )


if __name__ == "__main__":
    main()
