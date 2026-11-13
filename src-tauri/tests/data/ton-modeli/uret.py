"""Ton ağı çalıştırıcısının (analysis/key_net.rs) testleri için küçük, projenin kendi ONNX modeli (madmom'un
ağırlıklarından hiçbir şey içermez). Gerçek modelin (madmom ton ağı, `ton-modeli/onnx_cevir.py`) giriş ve çıkış
adları ve şekilleriyle: `spektrogram` [1, 1, T, 105] → `olasilik` [1, 24], T değişken.
Hesap: zamanda üç kez 2'lik en büyük havuz (gerçek ağ gibi T/8; 8 kareden kısa girişte zaman kalmaz), zaman
ortalaması, bant → sınıf ağırlığı, softmax. Ağırlık: her bant, orta kutusunun perde sınıfının **minör** tonuna 6
(madmom sınıf sırası: 12 = la minör … 23 = sol♯ minör); en güçlü bandın minör tonu kazanır.
Çalıştırma: python -I uret.py [klasör] (numpy, onnx ve onnxruntime gerekir)."""
import math
import sys

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

out = sys.argv[1] if len(sys.argv) > 1 else "."

# Bantların orta kutuları: key_features.rs'in süzgeç takımı (madmom LogarithmicFilterbank) aynı kuralla.
sr, n = 44100, 8192
bins = np.arange(n // 2) * (sr / n)
left = math.floor(math.log2(65 / 440) * 24)
right = math.ceil(math.log2(2100 / 440) * 24)
freqs = [440 * 2 ** (k / 24) for k in range(left, right)]
freqs = [f for f in freqs if 65 <= f <= 2100]
idx = []
for f in freqs:
    i = min(max(int(np.searchsorted(bins, f)), 1), len(bins) - 1)
    idx.append(i - 1 if f - bins[i - 1] < bins[i] - f else i)
idx = sorted(set(idx))
centers = [idx[b + 1] if idx[b + 2] - idx[b] >= 2 else idx[b] for b in range(len(idx) - 2)]
assert len(centers) == 105, len(centers)

W = np.zeros((105, 24), np.float32)
for b, c in enumerate(centers):
    midi = 69 + 12 * math.log2(bins[c] / 440)
    pitch = int(round(midi)) % 12  # 0 = Do
    W[b, 12 + (pitch - 9) % 12] = 6.0

nodes = [
    helper.make_node("MaxPool", ["spektrogram"], ["p1"], kernel_shape=[2, 1], strides=[2, 1]),
    helper.make_node("MaxPool", ["p1"], ["p2"], kernel_shape=[2, 1], strides=[2, 1]),
    helper.make_node("MaxPool", ["p2"], ["p3"], kernel_shape=[2, 1], strides=[2, 1]),
    helper.make_node("ReduceMean", ["p3", "ax"], ["m"], keepdims=0),
    helper.make_node("Reshape", ["m", "shape"], ["v"]),
    helper.make_node("MatMul", ["v", "W"], ["logit"]),
    helper.make_node("Softmax", ["logit"], ["olasilik"], axis=1),
]
g = helper.make_graph(
    nodes, "ton-deneme",
    [helper.make_tensor_value_info("spektrogram", TensorProto.FLOAT, [1, 1, "T", 105])],
    [helper.make_tensor_value_info("olasilik", TensorProto.FLOAT, [1, 24])],
    [numpy_helper.from_array(W, "W"), numpy_helper.from_array(np.array([2], np.int64), "ax"),
     numpy_helper.from_array(np.array([1, 105], np.int64), "shape")])
m = helper.make_model(g, opset_imports=[helper.make_opsetid("", 18)], producer_name="lyraska-test")
m.ir_version = 8
onnx.checker.check_model(m)
onnx.save(m, f"{out}/deneme.onnx")

import onnxruntime as ort  # noqa: E402

s = ort.InferenceSession(f"{out}/deneme.onnx", providers=["CPUExecutionProvider"])
x = np.zeros((1, 1, 16, 105), np.float32)
x[0, 0, :, 50] = 1
p = s.run(None, {"spektrogram": x})[0]
print(p.shape, int(np.argmax(p)), float(p.sum()))
