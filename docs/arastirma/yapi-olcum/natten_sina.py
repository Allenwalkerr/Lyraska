# allin1 için NATTEN ad köprüsünün (natten_eski_ad.py) sınaması. Elle (döngüyle) komşuluk dikkati: NATTEN'in tanımı (Hassani 2023): genişleme d'de dizi d alt diziye ayrılır,
# her konumun penceresi K komşu, kenarda pencere içeri kaydırılır; rpb[h, (j-i)/d + K-1].
import torch, sys
sys.path.insert(0, sys.argv[1])
from natten_eski_ad import natten1dqkrpb, natten1dav, natten2dqkrpb
torch.manual_seed(0)
def window(i, L, K, d):
    g = i % d; idx = list(range(g, L, d)); n = len(idx); p = idx.index(i)
    start = min(max(p - K // 2, 0), n - K)
    return idx[start:start + K]
B, H, L, D, K = 1, 2, 23, 4, 5
worst = 0
for d in (1, 2, 3):
    q, k, v = torch.randn(B, H, L, D), torch.randn(B, H, L, D), torch.randn(B, H, L, D)
    rpb = torch.randn(H, 2 * K - 1)
    a = natten1dqkrpb(q, k, rpb, K, d)
    ref = torch.zeros_like(a)
    for h in range(H):
        for i in range(L):
            for n, j in enumerate(window(i, L, K, d)):
                ref[0, h, i, n] = (q[0, h, i] * k[0, h, j]).sum() + rpb[h, (j - i) // d + K - 1]
    worst = max(worst, (a - ref).abs().max().item())
    p = a.softmax(-1)
    o = natten1dav(p, v, K, d)
    oref = torch.zeros_like(o)
    for h in range(H):
        for i in range(L):
            for n, j in enumerate(window(i, L, K, d)):
                oref[0, h, i] += p[0, h, i, n] * v[0, h, j]
    worst = max(worst, (o - oref).abs().max().item())
# 2B: aynı tanım iki eksende (satır ve sütun ayrı pencereler; rpb [h, 2K-1, 2K-1]).
Hh, W = 7, 9
q, k = torch.randn(1, 2, Hh, W, D), torch.randn(1, 2, Hh, W, D)
rpb = torch.randn(2, 2 * 3 - 1, 2 * 3 - 1)
a = natten2dqkrpb(q, k, rpb, 3, 1)
ref = torch.zeros_like(a)
for h in range(2):
    for x in range(Hh):
        for y in range(W):
            n = 0
            for xx in window(x, Hh, 3, 1):
                for yy in window(y, W, 3, 1):
                    ref[0, h, x, y, n] = (q[0, h, x, y] * k[0, h, xx, yy]).sum() + rpb[h, xx - x + 2, yy - y + 2]
                    n += 1
worst = max(worst, (a - ref).abs().max().item())
print("en büyük fark", worst)
