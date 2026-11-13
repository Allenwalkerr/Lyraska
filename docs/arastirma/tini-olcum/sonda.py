"""S3b ek bilgisi: fault-filtered bölmede lineer sonda (lojistik regresyon). Kabul kararına GİRMEZ (karar k-NN'le).

Ön kayıttaki tanım: standartlaştırma eğitim kümesinden; çok sınıflı lojistik regresyon (lbfgs, L2), C ∈ {0,001,
0,01, 0,1, 1, 10} doğrulama isabetiyle seçilir (eşitlikte küçük C); sonra eğitim + doğrulama ile (standartlaştırma
da onlardan) yeniden eğitilip 290 test parçasında bir kez ölçülür. Vektörsüz parça atlanır.

    python -I sonda.py <sonuç.jsonl>
"""

import json
import sys

import numpy as np
from sklearn.linear_model import LogisticRegression

CS = [0.001, 0.01, 0.1, 1.0, 10.0]


def oku(yol):
    satirlar = [json.loads(s) for s in open(yol, encoding="utf-8") if s.strip()]
    satirlar = [s for s in satirlar if "vektor" in s]
    turler = sorted({s["tur"] for s in satirlar})

    def al(b):
        ss = [s for s in satirlar if s["bolme"] == b]
        return np.array([s["vektor"] for s in ss], float), np.array([turler.index(s["tur"]) for s in ss])

    return al("egitim"), al("dogrulama"), al("test")


def egit_olc(xa, ya, xb, yb, c):
    mu, sd = xa.mean(0), xa.std(0)
    sd[sd == 0] = 1.0
    m = LogisticRegression(C=c, max_iter=5000)
    m.fit((xa - mu) / sd, ya)
    return float((m.predict((xb - mu) / sd) == yb).mean())


def main():
    (xe, ye), (xd, yd), (xt, yt) = oku(sys.argv[1])
    dogr = [egit_olc(xe, ye, xd, yd, c) for c in CS]
    c = CS[int(np.argmax(dogr))]  # argmax ilk en büyüğü verir: eşitlikte küçük C
    test = egit_olc(np.vstack([xe, xd]), np.concatenate([ye, yd]), xt, yt, c)
    print(
        json.dumps(
            {"dosya": sys.argv[1], "dogrulama": dict(zip(map(str, CS), dogr)), "C": c, "test": test},
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main()
