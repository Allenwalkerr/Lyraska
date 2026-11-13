# Kullanım: python slakh_resmi.py <kopya kökü>
"""Resmî slakh2100_flac_redux.tar.gz'yi (HF'deki aynısı; MD5 Zenodo'nunkiyle denetlenir) akıtarak okur:
test ve validation parçalarının mix.flac, metadata.yaml, davul MIDI'si kopyalarla bayt bayt karşılaştırılır (SHA-256);
test parçalarının davul kökü (stems/Sxx.flac) kaydedilir. Çıktı: <kopya kökü>/resmi-denetim.json"""
import hashlib, json, sys, tarfile, time, urllib.request
from pathlib import Path
import yaml
URL = "https://huggingface.co/datasets/projectlosangeles/Slakh2100/resolve/main/slakh2100_flac_redux.tar.gz"
ZENODO_MD5 = "f4b71b6c45ac9b506f59788456b3f0c4"
TOTAL = 104322767708
ROOT = Path(sys.argv[1])
class Stream:
    def __init__(self): self.pos = 0; self.md5 = hashlib.md5(); self.r = None; self.open()
    def open(self):
        for k in range(30):
            try:
                req = urllib.request.Request(URL, headers={"Range": f"bytes={self.pos}-"})
                self.r = urllib.request.urlopen(req, timeout=60); return
            except Exception as e:
                print("açılamadı", self.pos, e, flush=True); time.sleep(min(60, 5 * (k + 1)))
        raise SystemExit("akış açılamadı")
    def read(self, n=-1):
        for k in range(30):
            try:
                b = self.r.read(n)
                if not b and self.pos < TOTAL:
                    raise IOError("erken bitti")
                self.pos += len(b); self.md5.update(b); return b
            except Exception as e:
                print("koptu", self.pos, e, flush=True); time.sleep(5); self.open()
        raise SystemExit("akış koptu")
want = {}
for split in ("test", "validation"):
    for meta in sorted((ROOT / split).glob("Track*/metadata.yaml")):
        m = yaml.safe_load(meta.read_text())
        drum = [s for s, v in m["stems"].items() if v.get("is_drum") and v.get("audio_rendered")][0]
        t = meta.parent.name
        base = f"slakh2100_flac_redux/{split}/{t}/"
        want[base + "mix.flac"] = (meta.parent / "mix.flac", None)
        want[base + "metadata.yaml"] = (meta, None)
        want[base + f"MIDI/{drum}.mid"] = (meta.parent / "MIDI" / f"{drum}.mid", None)
        if split == "test":
            want[base + f"stems/{drum}.flac"] = (None, meta.parent / "davul.flac")
res = {"esit": 0, "farkli": [], "kaydedilen": 0}
s = Stream(); t0 = time.time()
with tarfile.open(fileobj=s, mode="r|gz") as tf:
    for ti in tf:
        if ti.name in want and ti.isfile():
            data = tf.extractfile(ti).read()
            local, save = want.pop(ti.name)
            if local is not None:
                if hashlib.sha256(local.read_bytes()).digest() == hashlib.sha256(data).digest(): res["esit"] += 1
                else: res["farkli"].append(ti.name)
            if save is not None:
                save.write_bytes(data); res["kaydedilen"] += 1
        if ti.name.endswith("mix.flac") and res["esit"] % 50 == 0:
            print(f"{s.pos/1e9:.1f} GB, {time.time()-t0:.0f} sn, eşit {res['esit']}, farklı {len(res['farkli'])}, kalan {len(want)}", flush=True)
while s.read(1 << 20): pass
res["md5"] = s.md5.hexdigest(); res["md5_zenodo_ile_ayni"] = res["md5"] == ZENODO_MD5
res["bulunamayan"] = sorted(want); res["bayt"] = s.pos
(ROOT / "resmi-denetim.json").write_text(json.dumps(res, indent=1))
print(json.dumps({k: v for k, v in res.items() if k != "bulunamayan"}), len(res["bulunamayan"]))
