"""Davul ağı çalıştırıcısının (analysis/drum_net.rs, drums.rs) testleri için küçük, projenin kendi ONNX modeli (ADTOF'un
ağırlıklarından hiçbir şey içermez). Gerçek modelin (`davul-modeli/onnx_cevir.py`) giriş ve çıkış adları, şekilleri ve
işlem türleriyle: `spektrogram` [1, 1, T, 84] → `etkinlik` [1, T, 5], T değişken; Conv + ReLU + BatchNorm, iki
MaxPool 1×3 (84 → 28 → 10 bant), düzleştirme, çift yönlü GRU (`linear_before_reset=1`), Dense + sigmoid.
Hesap: evrişim ve toplu normalleştirme birim; havuzdan sonra 0. bant grubu (madmom bantları 0–5, ≈ 43–150 Hz) ve 9. grup
(bantlar 78–83, ≈ 13–20 kHz) iki GRU birimine gider: `tanh(g·(x − c))`, güncelleme kapısı neredeyse kapalı (z ≈ 0,0025),
küçük bir geri besleme (R_h = 0,2; pencere sınırının etkisi sınansın). Çıkış 0 ("bas davul") ve 3 ("hi-hat") ileri ve
geri birimlerin toplamının sigmoidi; 1, 2, 4 hep ≈ 0.
Çalıştırma: python -I uret.py [klasör] (numpy ve onnx gerekir)."""
import sys

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

out = sys.argv[1] if len(sys.argv) > 1 else "."
f32 = np.float32
H = 2  # GRU birimi (yön başına)
inits, nodes = [], []


def c(name, value):
    inits.append(numpy_helper.from_array(np.ascontiguousarray(value), name))
    return name


cur = "spektrogram"
for b in range(2):
    kernel = np.array([[[[0, 0, 0], [0, 1, 0], [0, 0, 0]]]], f32)  # birim evrişim
    nodes.append(helper.make_node("Conv", [cur, c(f"w{b}", kernel), c(f"b{b}", np.zeros(1, f32))], [f"c{b}"],
                                  kernel_shape=[3, 3], pads=[1, 1, 1, 1]))
    nodes.append(helper.make_node("Relu", [f"c{b}"], [f"r{b}"]))
    bn = [c(f"g{b}", np.ones(1, f32)), c(f"be{b}", np.zeros(1, f32)), c(f"m{b}", np.zeros(1, f32)),
          c(f"v{b}", np.array([1 - 0.001], f32))]
    nodes.append(helper.make_node("BatchNormalization", [f"r{b}", *bn], [f"n{b}"], epsilon=0.001))
    pads = [0, 0, 0, 0] if b == 0 else [0, 1, 0, 1]
    nodes.append(helper.make_node("MaxPool", [f"n{b}"], [f"p{b}"], kernel_shape=[1, 3], strides=[1, 3], pads=pads))
    cur = f"p{b}"
nodes.append(helper.make_node("Transpose", [cur], ["nhwc"], perm=[0, 2, 3, 1]))
nodes.append(helper.make_node("Reshape", ["nhwc", c("s0", np.array([1, -1, 10], np.int64))], ["flat"]))
nodes.append(helper.make_node("Transpose", ["flat"], ["x"], perm=[1, 0, 2]))

# Kapı sırası z, r, h (ONNX). Birim 0: 0. grup, kazanç 2, merkez 1,8; birim 1: 9. grup, kazanç 4, merkez 0,5.
W = np.zeros((2, 3 * H, 10), f32)
R = np.zeros((2, 3 * H, H), f32)
B = np.zeros((2, 6 * H), f32)
for d in range(2):
    B[d, 0:H] = -6.0  # z kapısı (Wb): neredeyse kapalı
    B[d, H:2 * H] = 6.0  # r kapısı: açık
    W[d, 2 * H + 0, 0], B[d, 2 * H + 0] = 2.0, -2.0 * 1.8
    W[d, 2 * H + 1, 9], B[d, 2 * H + 1] = 4.0, -4.0 * 0.5
    R[d, 2 * H:3 * H, :] = 0.2 * np.eye(H, dtype=f32)
nodes.append(helper.make_node("GRU", ["x", c("W", W), c("R", R), c("B", B)], ["y"], hidden_size=H,
                              direction="bidirectional", linear_before_reset=1))
nodes.append(helper.make_node("Transpose", ["y"], ["yt"], perm=[0, 2, 1, 3]))
nodes.append(helper.make_node("Reshape", ["yt", c("s1", np.array([0, 0, -1], np.int64))], ["h"]))
D = np.zeros((2 * H, 5), f32)
D[0, 0] = D[H + 0, 0] = 3.0
D[1, 3] = D[H + 1, 3] = 3.0
bias = np.array([0.0, -8.0, -8.0, 0.0, -8.0], f32)
nodes.append(helper.make_node("MatMul", ["h", c("D", D)], ["mm"]))
nodes.append(helper.make_node("Add", ["mm", c("Db", bias)], ["add"]))
nodes.append(helper.make_node("Sigmoid", ["add"], ["sig"]))
nodes.append(helper.make_node("Transpose", ["sig"], ["etkinlik"], perm=[1, 0, 2]))
graph = helper.make_graph(nodes, "lyraska_davul_deneme",
                          [helper.make_tensor_value_info("spektrogram", TensorProto.FLOAT, [1, 1, "T", 84])],
                          [helper.make_tensor_value_info("etkinlik", TensorProto.FLOAT, [1, "T", 5])], inits)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 18)], producer_name="lyraska")
model.ir_version = 8
onnx.checker.check_model(model)
onnx.save(model, f"{out}/deneme.onnx")
print("deneme.onnx yazıldı")
