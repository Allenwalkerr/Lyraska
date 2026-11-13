"""Hız geçişi (FUZYON-ON-KAYIT.md §5): bir aşamayı ayrı süreçte çalıştırır, sürecin toplam duvar saatini, işlem süresini
ve tepe belleğini (alt süreçlerin en büyük RSS'i) yazar. Model yükleme dahildir; parça başına süreler aşamanın kendi
`sure.jsonl` kaydında.

    python zaman.py <aşama adı> <çıktı.jsonl> -- <komut ...>
"""

import json
import resource
import subprocess
import sys
import time

name, out = sys.argv[1], sys.argv[2]
cmd = sys.argv[sys.argv.index("--") + 1 :]
w = time.perf_counter()
code = subprocess.call(cmd)
wall = time.perf_counter() - w
ru = resource.getrusage(resource.RUSAGE_CHILDREN)
with open(out, "a") as f:
    f.write(json.dumps({"asama": name, "duvar": wall, "islem": ru.ru_utime + ru.ru_stime,
                        "tepe_bellek_mb": ru.ru_maxrss / 1024, "cikis": code}) + "\n")
sys.exit(code)
