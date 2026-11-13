# Lyraska "Ton paketi"ni hazırlar (Windows). Python 3.12 gerekir (python.org'dan; kurulumda "Add python.exe to
# PATH" seçili). Ne yapar: D:\Lyraska-calisma\ton-paketi altında (D: yoksa İndirilenler'de) ayrı bir Python ortamı
# kurar, sürümleri ve karmaları sabit iki paketi (numpy, onnx) yükler, madmom 0.16.1'i PyPI'dan indirip özetini
# denetler ve ton ağını ton-modeli.onnx'e çevirir. Bilgisayarda başka hiçbir şeye dokunmaz.
# Kullanım: dosyaya sağ tıklayın → "PowerShell ile çalıştır"; ya da: powershell -ExecutionPolicy Bypass -File hazirla.ps1
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = if (Test-Path "D:\") { "D:\Lyraska-calisma\ton-paketi" } else { Join-Path $env:USERPROFILE "Downloads\Lyraska-ton-paketi" }
New-Item -ItemType Directory -Force -Path $root | Out-Null
# Windows PowerShell 5.1'de de çalışsın diye ?: yerine if.
if (Get-Command py -ErrorAction SilentlyContinue) { $python = "py"; $pyArgs = @("-3.12") } else { $python = "python"; $pyArgs = @() }
$venv = Join-Path $root "python"
if (-not (Test-Path (Join-Path $venv "Scripts\python.exe"))) {
  & $python @pyArgs -m venv $venv
}
$py = Join-Path $venv "Scripts\python.exe"
& $py -m pip install -q --require-hashes --no-deps -r (Join-Path $here "gereksinim.txt")
& $py -I (Join-Path $here "hazirla.py") $root
Write-Host ""
Write-Host "Bitti. Lyraska'da Ayarlar -> Ton paketi -> 'Ton paketini ekle...' ile şu dosyayı seçin:"
Write-Host (Join-Path $root "ton-modeli.onnx")
Read-Host "Kapatmak için Enter'a basın"
