# Lyraska "Ton paketi"ni hazırlar (Windows). Python 3.12 gerekir (python.org'dan; kurulumda "Add python.exe to
# PATH" seçili). Ne yapar: D:\Lyraska-calisma\ton-paketi altında (D: yoksa İndirilenler'de) ayrı bir Python ortamı
# kurar, sürümleri ve karmaları sabit iki paketi (numpy, onnx) yükler, madmom 0.16.1'i PyPI'dan indirip özetini
# denetler ve ton ağını ton-modeli.onnx'e çevirir. Bilgisayarda başka hiçbir şeye dokunmaz.
# Kullanım: dosyaya sağ tıklayın → "PowerShell ile çalıştır"; ya da: powershell -ExecutionPolicy Bypass -File hazirla.ps1
# Dosya UTF-8 BOM'ludur: Windows PowerShell 5.1 BOM'suz dosyadaki Türkçe harfleri bozar.
# PowerShell 5.1'de $ErrorActionPreference dış programların (py, python, pip) hata koduna bakmaz: her dış çağrıdan
# sonra $LASTEXITCODE denetlenir (src/analysis/key_package.rs'teki test bunu denetler).
$ErrorActionPreference = "Stop"
$expected = "6fa7309501a89f0020bdcd4ed77c34135d0c3f5bbb4fd328f58651c2a43b6bde"

function Fail([string]$message) {
  Write-Host ""
  Write-Host "HATA: $message" -ForegroundColor Red
  Read-Host "Kapatmak için Enter'a basın"
  exit 1
}

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = if (Test-Path "D:\") { "D:\Lyraska-calisma\ton-paketi" } else { Join-Path $env:USERPROFILE "Downloads\Lyraska-ton-paketi" }
New-Item -ItemType Directory -Force -Path $root | Out-Null

# Python 3.12: önce "py -3.12" (python.org'un başlatıcısı), yoksa PATH'teki python 3.12 ise o. Yoklamalar sırasında
# "Stop" kapalı: PowerShell 5.1'de stderr'i yönlendirilen dış programın iletisi betiği durdururdu.
$ErrorActionPreference = "Continue"
$python = $null
$pyArgs = @()
if (Get-Command py -ErrorAction SilentlyContinue) {
  & py -3.12 -c "import sys" 2>$null
  if ($LASTEXITCODE -eq 0) { $python = "py"; $pyArgs = @("-3.12") }
}
if (-not $python -and (Get-Command python -ErrorAction SilentlyContinue)) {
  & python -c "import sys; sys.exit(0 if sys.version_info[:2] == (3, 12) else 1)" 2>$null
  if ($LASTEXITCODE -eq 0) { $python = "python" }
}
$ErrorActionPreference = "Stop"
if (-not $python) {
  Fail "Python 3.12 bulunamadı. python.org'dan Python 3.12'yi kurun (kurulumda 'Add python.exe to PATH' kutusunu işaretleyin), sonra bu betiği yeniden çalıştırın."
}

$venv = Join-Path $root "python"
$py = Join-Path $venv "Scripts\python.exe"
if (-not (Test-Path $py)) {
  & $python @pyArgs -m venv $venv
  if ($LASTEXITCODE -ne 0) { Fail "Python ortamı kurulamadı ($venv). Klasörü silip yeniden deneyin." }
}
& $py -m pip install -q --require-hashes --no-deps -r (Join-Path $here "gereksinim.txt")
if ($LASTEXITCODE -ne 0) { Fail "Python paketleri (numpy, onnx) yüklenemedi. İnternet bağlantısını denetleyip yeniden deneyin." }
& $py -I (Join-Path $here "hazirla.py") $root
if ($LASTEXITCODE -ne 0) { Fail "Ton paketi üretilemedi (yukarıdaki iletiye bakın). İnternet bağlantısını denetleyip yeniden deneyin." }

$onnx = Join-Path $root "ton-modeli.onnx"
if (-not (Test-Path $onnx)) { Fail "ton-modeli.onnx oluşmadı ($onnx)." }
if ((Get-FileHash -Algorithm SHA256 $onnx).Hash.ToLower() -ne $expected) {
  Fail "ton-modeli.onnx beklenen dosya değil (SHA-256 tutmadı). Dosyayı silip yeniden deneyin."
}
Write-Host ""
Write-Host "Bitti. Lyraska'da Ayarlar -> Ton paketi -> 'Ton paketini ekle...' ile şu dosyayı seçin:"
Write-Host $onnx
Read-Host "Kapatmak için Enter'a basın"
