"""libKeyFinder Rust aktarımı ↔ resmî C++: ön kaydın ölçütü ve bilgi karşılaştırmaları (../ON-KAYIT-KEYFINDER-RUST.md).

Kullanım: python -I karsilastir.py <kosucu çıktısı.jsonl[.gz]> <fmak-birincil-keyfinder.jsonl.gz> [--n 200]
"""
import argparse
import gzip
import json
import statistics
from collections import Counter

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def key_name(key_t):
    if key_t >= 24:
        return "sessizlik"
    return f"{NAMES[(9 + key_t // 2) % 12]} {'minor' if key_t % 2 else 'major'}"


def opener(path):
    return gzip.open(path, "rt", encoding="utf-8") if path.endswith(".gz") else open(path, encoding="utf-8")


def top2(scores):
    s = sorted(range(24), key=lambda i: -scores[i])
    return s[0], s[1], scores[s[0]] - scores[s[1]]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sonuc")
    ap.add_argument("eski")
    ap.add_argument("--n", type=int, default=200)
    a = ap.parse_args()
    rows = sorted([json.loads(x) for x in opener(a.sonuc) if x.strip()], key=lambda r: r["sira"])
    failed = [r for r in rows if "hata" in r]
    ok = [r for r in rows if "hata" not in r][: a.n]
    print(f"parça: {len(ok)} ölçüldü (ilk {a.n}); düşen {len(failed)}: "
          + ", ".join(f"{r['parca']} ({r['hata']})" for r in failed))
    print(f"son ölçülen sıra: {ok[-1]['sira']}; SHA-256 füzyon 2 kaydıyla tutan: "
          f"{sum(r['sha_tutar'] for r in ok)}/{len(ok)}")
    print("hız ve kanal:", dict(Counter((r["hiz"], r["kanal"]) for r in ok)))

    # 1. Kabul: aynı ses, C++ ↔ Rust
    same = [r for r in ok if r["cpp"]["key_t"] == r["rust_ham"]["key_t"]]
    print(f"\n[KABUL] aynı seste aynı ton: {len(same)}/{len(ok)} = {100 * len(same) / len(ok):.2f} % "
          f"(ölçüt ≥ %99)")
    hops = sum(r["cpp"]["cerceve"] == r["rust_ham"]["cerceve"] for r in ok)
    print(f"çerçeve sayısı aynı: {hops}/{len(ok)}")
    rel = [max(abs(x - y) / abs(x) if x else abs(y) for x, y in zip(r["cpp"]["kroma"], r["rust_ham"]["kroma"]))
           for r in ok]
    cos = [max(abs(x - y) for x, y in zip(r["cpp"]["kosinus"], r["rust_ham"]["kosinus"])) for r in ok]
    print(f"kroma en büyük göreli fark: en çok {max(rel):.2e}, ortanca {statistics.median(rel):.2e}")
    print(f"24 benzerliğin en büyük mutlak farkı: en çok {max(cos):.2e}, ortanca {statistics.median(cos):.2e}")
    margins = [top2(r["cpp"]["kosinus"])[2] for r in ok]
    print(f"C++'ta ilk iki ton arasındaki pay: en küçük {min(margins):.2e}, ortanca {statistics.median(margins):.2e}")
    for r in ok:
        if r["cpp"]["key_t"] != r["rust_ham"]["key_t"]:
            print("  UYUŞMAYAN", r["parca"], key_name(r["cpp"]["key_t"]), key_name(r["rust_ham"]["key_t"]),
                  "pay", top2(r["cpp"]["kosinus"])[2])
    sil = sum(r["cpp"]["key_t"] == 24 for r in ok)
    print(f"sessizlik (C++): {sil}")

    # 2. Bilgi: programın çözücüsü
    dec = [r for r in ok if r["rust_cozucu"]["key_t"] == r["cpp"]["key_t"]]
    print(f"\n[BİLGİ] programın çözücüsü (symphonia) + Rust ↔ ffmpeg + C++: {len(dec)}/{len(ok)} = "
          f"{100 * len(dec) / len(ok):.2f} %")
    for r in ok:
        if r["rust_cozucu"]["key_t"] != r["cpp"]["key_t"]:
            d = r["rust_cozucu"]["ornek"] - r["ornek"]
            print("  farklı", r["parca"], key_name(r["cpp"]["key_t"]), "→", key_name(r["rust_cozucu"]["key_t"]),
                  f"C++ payı {top2(r['cpp']['kosinus'])[2]:.4f}, örnek farkı {d:+d}")
    ldiff = Counter(r["rust_cozucu"]["ornek"] - r["ornek"] for r in ok)
    print("  örnek sayısı farkı (symphonia − ffmpeg), en sık:", ldiff.most_common(5))

    # 3. Bilgi: ton füzyonu 2'nin kayıtlı C tonları (numpy aktarımı, ffmpeg -ac 1)
    old = {}
    for x in opener(a.eski):
        x = json.loads(x)
        old[x["parca"]] = x
    both = [r for r in ok if r["parca"] in old and old[r["parca"]].get("tahmin") is not None]
    def same_old(r, key_t):
        t = old[r["parca"]]["tahmin"]
        return key_t < 24 and t["tonik"] == (9 + key_t // 2) % 12 and t["minor"] == bool(key_t % 2)
    n1 = sum(same_old(r, r["cpp"]["key_t"]) for r in both)
    n2 = sum(same_old(r, r["rust_ham"]["key_t"]) for r in both)
    print(f"\n[BİLGİ] füzyon 2'nin kayıtlı C tonu ile aynı: C++ {n1}/{len(both)}, Rust {n2}/{len(both)}")
    for r in both:
        if not same_old(r, r["cpp"]["key_t"]):
            print("  farklı", r["parca"], "kayıtlı", old[r["parca"]]["tahmin"]["ad"], "C++",
                  key_name(r["cpp"]["key_t"]), f"pay {top2(r['cpp']['kosinus'])[2]:.4f}", "hız", r["hiz"])

    # 4. Hız
    dur = [r["ornek"] / r["hiz"] for r in ok]
    c = [r["cpp"]["sn"] for r in ok]
    rh = [r["rust_ham"]["keyfinder_sn"] for r in ok]
    rd = [r["rust_cozucu"]["cozme_sn"] for r in ok]
    print(f"\n[HIZ] ses süresi ortanca {statistics.median(dur):.1f} sn (toplam {sum(dur) / 60:.0f} dk)")
    print(f"  C++ (g++ -O2, FFTW): ortanca {statistics.median(c):.3f} sn, toplam {sum(c):.1f} sn")
    print(f"  Rust aktarımı: ortanca {statistics.median(rh):.3f} sn, toplam {sum(rh):.1f} sn")
    print(f"  programın çözmesi (symphonia): ortanca {statistics.median(rd):.3f} sn")


if __name__ == "__main__":
    main()
