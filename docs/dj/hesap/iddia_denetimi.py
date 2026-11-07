#!/usr/bin/env python3
"""Bölüm II iddia defterinin mekanik denetimi (görev kitabı §7, "Mekanik denetim").

Denetlenenler:
  1. iddialar.jsonl: her satır geçerli JSON; kimlik I-NNN ve tekil; etiket beş etiketten biri; güven yüksek/orta/düşük.
  2. KAYNAKLI: en az bir kaynak; her kaynak kaynaklar.json'da var.
  3. ÖLÇÜLDÜ ve HESAPLANDI: `betik` alanı var ve dosya var. HESAPLANDI'da `denklem` de var ve betik burada
     hatasız çalışır. ÖLÇÜLDÜ'de `veri` (veri seti sürümü / SHA-256) zorunludur; ham veri depoda olmadığı için betik
     burada çalıştırılmaz.
  4. ÇIKARIM: `gerekce` ve dayanak (iddia ya da kaynak) var. HİPOTEZ: `sinama` (nasıl sınanacağı) var.
  5. Dayanak iddiaları var; bir iddia kendine dayanmaz.
  6. Kaynak sınıfı kuralı (§7.3): yalnız (e) sınıfı kaynağa dayanan KAYNAKLI iddianın güveni "düşük" olmalı;
     yalnız özetinden okunan kaynaklara dayanan iddia "yüksek" olamaz.
  7. kaynaklar.json: kimlikler tekil, sınıf a–e ya da u; her kaynak en az bir iddiada kullanılıyor.
  8. docs/dj/*.md: metindeki her [ETİKET · I-NNN] işareti defterde var ve etiketi aynı; defterdeki her iddia en az bir
     belgede anılıyor.

Çalıştırma (depo kökünden): python3 docs/dj/hesap/iddia_denetimi.py — sorun varsa listeleyip 1 ile çıkar.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

DJ = Path(__file__).resolve().parent.parent
ROOT = DJ.parent.parent
ETIKETLER = {"KAYNAKLI", "ÖLÇÜLDÜ", "HESAPLANDI", "ÇIKARIM", "HİPOTEZ"}
GUVENLER = {"yüksek", "orta", "düşük"}
SINIFLAR = {"a", "b", "c", "d", "e", "u"}
ISARET = re.compile(r"\[(KAYNAKLI|ÖLÇÜLDÜ|HESAPLANDI|ÇIKARIM|HİPOTEZ) · (I-\d{3}(?:, I-\d{3})*)\]")

sorunlar: list[str] = []


def sorun(metin: str) -> None:
    sorunlar.append(metin)


# --- Kaynaklar ---
kaynak_dosyasi = json.loads((DJ / "kaynaklar.json").read_text(encoding="utf-8"))
kaynaklar: dict[str, dict] = {}
for k in kaynak_dosyasi["kaynaklar"]:
    kid = k.get("id", "")
    if not re.fullmatch(r"K-\d{2,3}", kid):
        sorun(f"kaynak kimliği biçimsiz: {kid!r}")
    if kid in kaynaklar:
        sorun(f"kaynak kimliği iki kez: {kid}")
    if k.get("sinif") not in SINIFLAR:
        sorun(f"{kid}: sınıf a–e ya da u olmalı, {k.get('sinif')!r}")
    for alan in ("baslik", "baglanti", "erisim", "okuma"):
        if not k.get(alan):
            sorun(f"{kid}: '{alan}' boş")
    if k.get("okuma") not in {"tam", "kismi", "ozet"}:
        sorun(f"{kid}: okuma tam/kismi/ozet olmalı")
    kaynaklar[kid] = k

# --- İddialar ---
iddialar: dict[str, dict] = {}
for no, satir in enumerate((DJ / "iddialar.jsonl").read_text(encoding="utf-8").splitlines(), 1):
    if not satir.strip():
        continue
    try:
        i = json.loads(satir)
    except json.JSONDecodeError as hata:
        sorun(f"iddialar.jsonl:{no}: geçersiz JSON ({hata})")
        continue
    iid = i.get("id", "")
    if not re.fullmatch(r"I-\d{3}", iid):
        sorun(f"iddialar.jsonl:{no}: kimlik biçimsiz {iid!r}")
    if iid in iddialar:
        sorun(f"{iid}: iki kez tanımlı")
    iddialar[iid] = i

kullanilan_kaynaklar: set[str] = set()
calisan_betikler: dict[str, bool] = {}

for iid, i in iddialar.items():
    etiket = i.get("etiket")
    if not i.get("metin"):
        sorun(f"{iid}: metin boş")
    if etiket not in ETIKETLER:
        sorun(f"{iid}: etiketsiz ya da bilinmeyen etiket {etiket!r}")
        continue
    if i.get("guven") not in GUVENLER:
        sorun(f"{iid}: güven yüksek/orta/düşük olmalı")
    ks = i.get("kaynaklar", [])
    for k in ks:
        if k not in kaynaklar:
            sorun(f"{iid}: bilinmeyen kaynak {k}")
        kullanilan_kaynaklar.add(k)
    dayanak = i.get("dayanak", [])
    for d in dayanak:
        if d == iid:
            sorun(f"{iid}: kendine dayanıyor")
    if etiket == "KAYNAKLI":
        if not ks:
            sorun(f"{iid}: KAYNAKLI ama kaynak yok")
        elif all(kaynaklar.get(k, {}).get("sinif") == "e" for k in ks) and i.get("guven") != "düşük":
            sorun(f"{iid}: yalnız (e) sınıfı kaynağa dayanıyor, güven 'düşük' olmalı (§7.3)")
        elif all(kaynaklar.get(k, {}).get("okuma") == "ozet" for k in ks) and i.get("guven") == "yüksek":
            if not all(kaynaklar.get(k, {}).get("sinif") == "b" for k in ks):  # kitabın yalnız varlığı
                sorun(f"{iid}: yalnız özetten okunan kaynağa dayanıyor, güven 'yüksek' olamaz")
    if etiket in {"ÖLÇÜLDÜ", "HESAPLANDI"}:
        betik = i.get("betik")
        if not betik:
            sorun(f"{iid}: {etiket} ama betik yok")
        elif not (ROOT / betik).is_file():
            sorun(f"{iid}: betik bulunamadı: {betik}")
        elif etiket == "HESAPLANDI":
            calisan_betikler.setdefault(betik, False)
        if etiket == "HESAPLANDI" and not i.get("denklem"):
            sorun(f"{iid}: HESAPLANDI ama denklem yok")
        if etiket == "ÖLÇÜLDÜ" and not i.get("veri"):
            sorun(f"{iid}: ÖLÇÜLDÜ ama veri sürümü yok")
    if etiket == "ÇIKARIM":
        if not i.get("gerekce"):
            sorun(f"{iid}: ÇIKARIM ama gerekçe yok")
        if not dayanak and not ks:
            sorun(f"{iid}: ÇIKARIM ama dayandığı iddia ya da kaynak yok")
    if etiket == "HİPOTEZ" and not i.get("sinama"):
        sorun(f"{iid}: HİPOTEZ ama nasıl sınanacağı yazılmamış")

for iid, i in iddialar.items():
    for d in i.get("dayanak", []):
        if d not in iddialar:
            sorun(f"{iid}: dayanak iddia yok: {d}")

for kid in kaynaklar:
    if kid not in kullanilan_kaynaklar:
        sorun(f"{kid}: hiçbir iddiada kullanılmıyor")

# Betikler gerçekten çalışıp tutuyor mu?
for betik in calisan_betikler:
    sonuc = subprocess.run([sys.executable, "-I", str(ROOT / betik)], capture_output=True, text=True)
    if sonuc.returncode != 0:
        sorun(f"betik başarısız: {betik}\n{sonuc.stderr.strip()}")

# --- Belgeler ---
anilan: set[str] = set()
for md in sorted(DJ.glob("*.md")):
    metin = md.read_text(encoding="utf-8")
    for m in ISARET.finditer(metin):
        etiket = m.group(1)
        for iid in m.group(2).split(", "):
            anilan.add(iid)
            if iid not in iddialar:
                sorun(f"{md.name}: defterde olmayan iddia {iid}")
            elif iddialar[iid].get("etiket") != etiket:
                sorun(f"{md.name}: {iid} belgede [{etiket}], defterde [{iddialar[iid].get('etiket')}]")
for iid in iddialar:
    if iid not in anilan:
        sorun(f"{iid}: hiçbir belgede anılmıyor")

if sorunlar:
    print(f"İddia denetimi: {len(sorunlar)} sorun")
    for s in sorunlar:
        print(" -", s)
    sys.exit(1)

sayac: dict[str, int] = {}
for i in iddialar.values():
    sayac[i["etiket"]] = sayac.get(i["etiket"], 0) + 1
ozet = ", ".join(f"{e} {n}" for e, n in sorted(sayac.items()))
print(f"İddia denetimi temiz: {len(iddialar)} iddia ({ozet}), {len(kaynaklar)} kaynak, betikler çalıştı.")
