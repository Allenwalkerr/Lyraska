"""Yapı karnesi: `songformer_olc.py`'yi bütçe içinde çalıştırır, kapanırsa çıkış koduyla yeniden başlatır.

Çocuk süreç bir şarkıda kapanırsa (ör. bellekten öldürülme) çıkış kodu bir sonraki başlatmaya
`SONGFORMER_ONCEKI_CIKIS` ile verilir; `songformer_olc.py` yarıda kalan şarkıyı nedeniyle kayda yazar (`crash_decision`).
Çocuk 0 ile biterse (bütün şarkılar tamam) ya da bütçe dolarsa durur. Bütçe dolunca çocuk sonlandırılır; yarıda kalan
şarkının işareti kalır ve sonraki başlatmada (neden bilinmediği için) baştan denenir.

Kullanım (SongFormer'ın `src/SongFormer` klasöründen): python songformer_calistir.py <bütçe sn> <songformer_olc.py> <onun argümanları…>
"""

import os
import subprocess
import sys
import time


def main():
    budget, script, args = float(sys.argv[1]), sys.argv[2], sys.argv[3:]
    end = time.time() + budget
    previous = None
    while time.time() < end:
        env = dict(os.environ)
        env.pop("SONGFORMER_ONCEKI_CIKIS", None)
        if previous is not None:
            env["SONGFORMER_ONCEKI_CIKIS"] = str(previous)
        child = subprocess.Popen([sys.executable, "-W", "ignore", script, *args], env=env)
        try:
            code = child.wait(timeout=max(1.0, end - time.time()))
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            print("bütçe doldu", file=sys.stderr)
            return
        if code == 0:
            print("bitti", file=sys.stderr)
            return
        print(f"çocuk süreç {code} ile kapandı; yeniden başlatılıyor", file=sys.stderr)
        previous = code
        time.sleep(5)
    print("bütçe doldu", file=sys.stderr)


if __name__ == "__main__":
    main()
