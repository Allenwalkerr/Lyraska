"""Lyraska'nın "Ton paketi"ni hazırlar: madmom 0.16.1'i PyPI'dan indirir (ya da verilen dosyayı kullanır), özetini
denetler, içinden yalnızca ton ağının dosyasını (`madmom/models/key/2018/key_cnn.pkl`) okur ve `onnx_cevir.py` ile
`ton-modeli.onnx`'e çevirir. Bu betik programın parçası değildir (program internete bağlanmaz); paketi hazırlamak
için kullanıcının bilgisayarında bir kez çalıştırılır. Çıktı depoya ve herkese açık sürüme girmez (CC BY-NC-SA 4.0).

Kullanım: python -I hazirla.py <çıktı klasörü> [madmom-0.16.1.tar.gz]
Windows'ta kolayı: hazirla.ps1 (Python ortamını kurar, bunu çalıştırır).
"""
import hashlib
import sys
import tarfile
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import onnx_cevir  # noqa: E402

# PyPI'daki madmom 0.16.1 kaynak paketi (pypi.org/project/madmom/0.16.1; BSD kod, CC BY-NC-SA 4.0 modeller).
TARBALL_URL = ("https://files.pythonhosted.org/packages/c7/a3/"
               "9f3de3e8068a3606331134d96b84c8db4f7624d6715be8ab3c1f56e6731d/madmom-0.16.1.tar.gz")
TARBALL_SHA256 = "64a86a29106e7c4e0c5f4ec96801c2d1a8492db710e4fe27e097da5517d68cb2"
TARBALL_BYTES = 20_040_947
MEMBER = "madmom-0.16.1/madmom/models/key/2018/key_cnn.pkl"
LICENSE_MEMBER = "madmom-0.16.1/madmom/models/LICENSE"


def tarball(given):
    if given:
        data = Path(given).read_bytes()
    else:
        print("madmom 0.16.1 indiriliyor (20 MB, pypi.org)…")
        with urllib.request.urlopen(TARBALL_URL, timeout=120) as r:
            data = r.read(TARBALL_BYTES + 1)
    if len(data) != TARBALL_BYTES or hashlib.sha256(data).hexdigest() != TARBALL_SHA256:
        raise SystemExit("madmom-0.16.1.tar.gz bilinen dosya değil (boyut ya da SHA-256 tutmadı)")
    return data


def member(data, name):
    import io
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        info = tar.getmember(name)
        if not info.isfile():
            raise SystemExit(f"{name} düz dosya değil")
        f = tar.extractfile(info)
        if f is None:
            raise SystemExit(f"{name} okunamadı")
        return f.read()


def main(out_dir, given=None):
    data = tarball(given)
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    onnx = onnx_cevir.convert(member(data, MEMBER))
    (out / "ton-modeli.onnx").write_bytes(onnx)
    # Lisans metni paketin yanında durur (atıf: CC BY-NC-SA 4.0 "Attribution").
    (out / "LICENSE-madmom-models.txt").write_bytes(member(data, LICENSE_MEMBER))
    print(f"Ton paketi hazır: {out / 'ton-modeli.onnx'}")
    print("Lyraska → Ayarlar → Ton paketi → \"Ton paketini ekle…\" ile bu dosyayı seçin.")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
