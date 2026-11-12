"""mir_eval'in ton puanı tablosu: 24 × 24 = 576 (etiket, tahmin) çifti.

Sıra: etiket dış döngü, tahmin iç döngü; ton numarası 0…11 majör (Do = 0), 12…23 minör (do = 12).
Her çift bir karakter: T = 1, 5 = 0,5, 3 = 0,3, 2 = 0,2, 0 = 0. Çıktı `ton_olcum.rs` testindeki
`MIREVAL_TABLE` sabitidir.

Kullanım: python -I mireval_tablo.py   (mir_eval 0.8.2)
"""
import mir_eval.key

NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
CODE = {1.0: "T", 0.5: "5", 0.3: "3", 0.2: "2", 0.0: "0"}


def name(k):
    return f"{NAMES[k % 12]} {'minor' if k >= 12 else 'major'}"


print(mir_eval.__version__)
print("".join(CODE[mir_eval.key.weighted_score(name(r), name(e))] for r in range(24) for e in range(24)))
