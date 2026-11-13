"""allin1 1.1.0'ın kullandığı eski NATTEN adları (≤ 0.15) → NATTEN 0.17'nin aynı işlemleri (yalnızca ad ve
argüman sırası)."""
from natten.functional import na1d_av, na1d_qk, na2d_av, na2d_qk


def natten1dqkrpb(query, key, rpb, kernel_size, dilation):
    return na1d_qk(query, key, kernel_size, dilation, rpb=rpb)


def natten1dav(attn, value, kernel_size, dilation):
    return na1d_av(attn, value, kernel_size, dilation)


def natten2dqkrpb(query, key, rpb, kernel_size, dilation):
    return na2d_qk(query, key, kernel_size, dilation, rpb=rpb)


def natten2dav(attn, value, kernel_size, dilation):
    return na2d_av(attn, value, kernel_size, dilation)
