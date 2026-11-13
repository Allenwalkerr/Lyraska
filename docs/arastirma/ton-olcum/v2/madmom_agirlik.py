"""madmom'un ton modeli dosyasını (`models/key/2018/key_cnn.pkl`, CC BY-NC-SA 4.0) madmom'u çalıştırmadan açar.

Dosya bir pickle'dır; olağan `pickle.load` içindeki sınıfları içe aktarıp çalıştırır. Burada kısıtlı bir okuyucu
kullanılır: yalnızca numpy dizisi kurucuları gerçek kod; madmom sınıfları durumunu saklayan boş bir kaba, etkinleştirme
işlevleri adlarına dönüşür; başka her ad reddedilir. Çıktı: katmanların listesi (tür, parametreler) — ağın numpy
karşılığı `madmom_cnn.py`'dedir.

Kullanım: python -I madmom_agirlik.py <key_cnn.pkl>   (katmanları yazar)
"""
import pickle
import sys

import numpy as np

MADMOM_CLASSES = {
    ("madmom.ml.nn", "NeuralNetwork"),
    ("madmom.ml.nn.layers", "PadLayer"),
    ("madmom.ml.nn.layers", "ConvolutionalLayer"),
    ("madmom.ml.nn.layers", "BatchNormLayer"),
    ("madmom.ml.nn.layers", "MaxPoolLayer"),
    ("madmom.ml.nn.layers", "AverageLayer"),
}
ACTIVATIONS = {("madmom.ml.nn.activations", "linear"), ("madmom.ml.nn.activations", "elu")}
NUMPY = {
    ("numpy.core.multiarray", "_reconstruct"): np.core.multiarray._reconstruct,
    ("numpy", "ndarray"): np.ndarray,
    ("numpy", "dtype"): np.dtype,
}


class Stub:
    """madmom nesnesinin yerine: yalnız durumunu tutar."""

    kind = "?"

    def __setstate__(self, state):
        self.__dict__.update(state)

    def __repr__(self):
        return f"{self.kind}({', '.join(sorted(self.__dict__))})"


class Activation(str):
    pass


def stub_class(name):
    return type(name, (Stub,), {"kind": name})


class SafeUnpickler(pickle.Unpickler):
    def find_class(self, module, name):
        if (module, name) in NUMPY:
            return NUMPY[(module, name)]
        if (module, name) in MADMOM_CLASSES:
            return stub_class(name)
        if (module, name) in ACTIVATIONS:
            return Activation(name)
        raise pickle.UnpicklingError(f"izin verilmeyen ad: {module}.{name}")


def load(path):
    with open(path, "rb") as f:
        net = SafeUnpickler(f, encoding="latin1").load()
    return net.layers


if __name__ == "__main__":
    for layer in load(sys.argv[1]):
        desc = {k: (v.shape if isinstance(v, np.ndarray) else v) for k, v in vars(layer).items()}
        print(layer.kind, desc)
