# Lyraska "Kulaklık paketi"ni hazırlar (Windows PowerShell 5.1; git, Python ya da başka program gerekmez).
#
# Ne yapar: AutoEq'in sabit bir sürümündeki (commit 7ae0f56d, 20 Temmuz 2025) yalnızca hazır kulaklık
# profillerini (8 850 "ParametricEQ.txt" dosyası, toplam ~4,3 MB) GitHub'dan indirir. Her dosyanın git özeti
# (SHA-1) GitHub'ın o sürüm için verdiği listeyle karşılaştırılır; tutmayan dosya kabul edilmez. Dosyalar
# D:\Lyraska-kulaklik\AutoEq\results altına (D: yoksa İndirilenler\Lyraska-kulaklik) yazılır. Bilgisayarda
# başka hiçbir şeye dokunmaz. Yarıda kalırsa yeniden çalıştırın: denetimden geçmiş dosyalar yeniden inmez.
#
# İnternete bu betik çıkar, Lyraska çıkmaz: program yine tamamen çevrimdışıdır. GitHub'a giden istekler:
# api.github.com'dan dosya listesi (sürüm başına ~25 istek; GitHub saatte 60'a izin verir) ve
# raw.githubusercontent.com'dan dosyaların kendisi.
#
# Kullanım: dosyaya sağ tıklayın → "PowerShell ile çalıştır"; ya da: powershell -ExecutionPolicy Bypass -File hazirla.ps1
# Bitince Lyraska'da Ekolayzer → Kulaklık düzeltmesi → "AutoEq klasöründen kur" ile betiğin yazdığı
# AutoEq klasörünü seçin.
#
# Lisans: AutoEq'in kodu MIT; profillerin üretildiği ölçümlerin kullanım izni belirsizdir. Bu yüzden
# profiller yalnızca bu bilgisayarda kullanılır: test-surumu Release'ine ya da herkese açık hiçbir yere
# konmaz (docs/LISANSLAR.md, "Kulaklık paketi").
#
# Dış program çağrılmaz (her şey .NET ile); bu yüzden $LASTEXITCODE denetlenecek bir çağrı yoktur. Her
# hata betiği durdurur ($ErrorActionPreference = "Stop") ve "Bitti" yalnızca bütün dosyalar denetimden
# geçince yazılır.

$ErrorActionPreference = "Stop"
$Repo = "jaakkopasanen/AutoEq"
$Commit = "7ae0f56d53074872b028649617a22bbb4232feb7"
# O commit'teki results/ klasörünün git ağacı ve içindeki ParametricEQ.txt sayısı.
$ResultsTree = "db8b31aace0a77d61ba0510ccc7d10c032fb265b"
$Expected = 8850
$Parallel = 16

function Stop-WithMessage([string]$message) {
  Write-Host ""
  Write-Host "HATA: $message" -ForegroundColor Red
  Write-Host "Hiçbir şey kurulmadı. İnternet bağlantısını denetleyip betiği yeniden çalıştırın."
  Read-Host "Kapatmak için Enter'a basın"
  exit 1
}

try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  Add-Type -AssemblyName System.Net.Http
  Add-Type -AssemblyName System.Web.Extensions

  $root = if (Test-Path "D:\") { "D:\Lyraska-kulaklik" } else { Join-Path $env:USERPROFILE "Downloads\Lyraska-kulaklik" }
  $autoEq = Join-Path $root "AutoEq"
  $results = Join-Path $autoEq "results"
  [void][IO.Directory]::CreateDirectory($results)

  $client = New-Object System.Net.Http.HttpClient
  $client.Timeout = [TimeSpan]::FromSeconds(60)
  [void]$client.DefaultRequestHeaders.UserAgent.ParseAdd("Lyraska-kulaklik-paketi")
  # PowerShell 5.1'in JSON okuyucusu büyük listelerde sınıra takılır: sınırsız okuyucu.
  $json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
  $json.MaxJsonLength = [int]::MaxValue
  $sha1 = [Security.Cryptography.SHA1]::Create()

  function Get-Text([string]$url) {
    for ($try = 1; ; $try++) {
      try { return $client.GetStringAsync($url).GetAwaiter().GetResult() }
      catch { if ($try -ge 3) { throw "İndirilemedi: $url ($($_.Exception.Message))" }; Start-Sleep -Seconds (2 * $try) }
    }
  }

  # GitHub'ın git ağacı: verilen ağacın girdileri (özyinelemeli ya da değil). Eksik liste kabul edilmez.
  function Get-Tree([string]$sha, [bool]$recursive) {
    $url = "https://api.github.com/repos/$Repo/git/trees/$sha"
    if ($recursive) { $url += "?recursive=1" }
    $tree = $json.DeserializeObject((Get-Text $url))
    if ($tree["sha"] -ne $sha) { throw "GitHub beklenmeyen bir liste verdi ($sha)." }
    if ($tree["truncated"]) { throw "GitHub listesi eksik geldi ($sha)." }
    return $tree["tree"]
  }

  # Git'in dosya özeti: SHA-1("blob <boyut>\0" + içerik).
  function Get-BlobSha([byte[]]$bytes) {
    $header = [Text.Encoding]::ASCII.GetBytes("blob $($bytes.Length)`0")
    $all = New-Object byte[] ($header.Length + $bytes.Length)
    [Array]::Copy($header, 0, $all, 0, $header.Length)
    [Array]::Copy($bytes, 0, $all, $header.Length, $bytes.Length)
    return (($sha1.ComputeHash($all) | ForEach-Object { $_.ToString("x2") }) -join "")
  }

  function Get-RawUrl([string]$path) {
    $parts = $path.Split("/") | ForEach-Object { [Uri]::EscapeDataString($_) }
    return "https://raw.githubusercontent.com/$Repo/$Commit/results/" + ($parts -join "/")
  }

  Write-Host "AutoEq'in profil listesi alınıyor (sürüm $($Commit.Substring(0, 8)))..."
  $items = New-Object System.Collections.Generic.List[object]
  foreach ($source in (Get-Tree $ResultsTree $false)) {
    if ($source["type"] -ne "tree") { continue }
    foreach ($entry in (Get-Tree $source["sha"] $true)) {
      if ($entry["type"] -eq "blob" -and $entry["path"].EndsWith(" ParametricEQ.txt")) {
        $relative = "$($source["path"])/$($entry["path"])"
        $file = Join-Path $results ($relative.Replace("/", "\"))
        # Windows'un eski yol sınırı: dosya 259, klasör 247 karakter (.NET Framework).
        if ($file.Length -gt 259 -or [IO.Path]::GetDirectoryName($file).Length -gt 247) {
          throw "Klasör yolu Windows için çok uzun: $file"
        }
        $items.Add([pscustomobject]@{ Path = $relative; Sha = $entry["sha"]; File = $file })
      }
    }
  }
  if ($items.Count -ne $Expected) { throw "Listede $($items.Count) profil var, $Expected bekleniyordu." }

  # Önceki çalıştırmadan kalan, denetimden geçen dosyalar yeniden inmez.
  $todo = New-Object System.Collections.Generic.List[object]
  foreach ($item in $items) {
    $ok = [IO.File]::Exists($item.File) -and ((Get-BlobSha ([IO.File]::ReadAllBytes($item.File))) -eq $item.Sha)
    if (-not $ok) { $todo.Add($item) }
  }
  Write-Host "$($items.Count) profil; indirilecek: $($todo.Count)."

  $verified = $items.Count - $todo.Count
  for ($i = 0; $i -lt $todo.Count; $i += $Parallel) {
    $batch = @($todo.GetRange($i, [Math]::Min($Parallel, $todo.Count - $i)))
    $tasks = @($batch | ForEach-Object { $client.GetByteArrayAsync((Get-RawUrl $_.Path)) })
    for ($k = 0; $k -lt $batch.Count; $k++) {
      $item = $batch[$k]
      $bytes = $null
      try { $bytes = $tasks[$k].GetAwaiter().GetResult() } catch { $bytes = $null }
      # Başarısız ya da özeti tutmayan dosya iki kez daha tek başına denenir.
      for ($try = 1; ($null -eq $bytes -or (Get-BlobSha $bytes) -ne $item.Sha) -and $try -le 2; $try++) {
        Start-Sleep -Seconds (2 * $try)
        try { $bytes = $client.GetByteArrayAsync((Get-RawUrl $item.Path)).GetAwaiter().GetResult() } catch { $bytes = $null }
      }
      if ($null -eq $bytes -or (Get-BlobSha $bytes) -ne $item.Sha) { throw "Dosya indirilemedi ya da bozuk geldi: $($item.Path)" }
      [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item.File))
      [IO.File]::WriteAllBytes($item.File, $bytes)
      $verified++
    }
    Write-Progress -Activity "Kulaklık profilleri indiriliyor" -Status "$verified / $($items.Count)" -PercentComplete (100 * $verified / $items.Count)
  }
  Write-Progress -Activity "Kulaklık profilleri indiriliyor" -Completed

  # Son denetim: bütün dosyalar yerinde ve özetleri tutuyor.
  $bad = @($items | Where-Object { -not [IO.File]::Exists($_.File) -or (Get-BlobSha ([IO.File]::ReadAllBytes($_.File))) -ne $_.Sha })
  if ($verified -ne $Expected -or $bad.Count -ne 0) { throw "$($bad.Count) profil eksik ya da bozuk." }
} catch {
  Stop-WithMessage $_.Exception.Message
}

Write-Host ""
Write-Host "Bitti: $Expected profil indirildi ve denetlendi." -ForegroundColor Green
Write-Host "Lyraska'da Ekolayzer -> Kulaklık düzeltmesi -> 'AutoEq klasöründen kur' ile şu klasörü seçin:"
Write-Host $autoEq
Read-Host "Kapatmak için Enter'a basın"
