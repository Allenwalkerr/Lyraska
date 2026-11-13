# Lyraska "Kulaklık paketi"ni hazırlar (Windows PowerShell 5.1; git, Python ya da başka program gerekmez).
#
# Ne yapar: AutoEq'in sabit bir sürümündeki (commit 7ae0f56d, 20 Temmuz 2025) yalnızca hazır kulaklık
# profillerini (8 850 "ParametricEQ.txt" dosyası, toplam ~4,3 MB) GitHub'dan indirir. Her dosyanın git özeti
# (SHA-1) GitHub'ın o sürüm için verdiği listeyle karşılaştırılır; tutmayan dosya kabul edilmez. Dosyalar
# D:\Lyraska-calisma\kulaklik-paketi\AutoEq\results altına (D: yoksa İndirilenler\Lyraska-kulaklik-paketi;
# Ton paketiyle aynı düzen) yazılır. Bilgisayarda başka hiçbir şeye dokunmaz. Yarıda kalırsa yeniden çalıştırın:
# denetimden geçmiş dosyalar yeniden inmez, dosya listesi de ilk çalıştırmada liste.json'a yazılır ve bir daha
# GitHub'dan istenmez.
#
# İnternete bu betik çıkar, Lyraska çıkmaz: program yine tamamen çevrimdışıdır. GitHub'a giden istekler:
# api.github.com'dan dosya listesi (yalnızca ilk çalıştırmada; 24 istek, GitHub kimliksiz saatte 60'a izin verir;
# sınır önce sorulur, yetmiyorsa betik hiç başlamaz) ve raw.githubusercontent.com'dan dosyaların kendisi.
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
# Listeyi almak için gereken GitHub isteği: results/ ağacı + 23 kaynak klasörü.
$ApiCalls = 24

# Betiğin kendi, ne yapılacağını söyleyen hatası (bağlantı ya da disk hatasından ayrı).
class LyraskaError : Exception { LyraskaError([string]$message) : base($message) {} }

function Stop-WithMessage([string]$message, [string]$hint) {
  Write-Host ""
  Write-Host "HATA: $message" -ForegroundColor Red
  if ($hint) { Write-Host $hint }
  Write-Host "Paket hazır değil; inen dosyalar korunur, yeniden çalıştırınca kaldığı yerden sürer."
  Read-Host "Kapatmak için Enter'a basın"
  exit 1
}

try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  # .NET Framework sunucu başına varsayılan 2 bağlantı açar: paralel indirme için sınırı yükselt.
  [Net.ServicePointManager]::DefaultConnectionLimit = $Parallel
  Add-Type -AssemblyName System.Net.Http
  Add-Type -AssemblyName System.Web.Extensions

  $root = if (Test-Path "D:\") { "D:\Lyraska-calisma\kulaklik-paketi" } else { Join-Path $env:USERPROFILE "Downloads\Lyraska-kulaklik-paketi" }
  $autoEq = Join-Path $root "AutoEq"
  $results = Join-Path $autoEq "results"
  $listFile = Join-Path $root "liste.json"
  [void][IO.Directory]::CreateDirectory($results)

  $client = New-Object System.Net.Http.HttpClient
  $client.Timeout = [TimeSpan]::FromSeconds(120)
  [void]$client.DefaultRequestHeaders.UserAgent.ParseAdd("Lyraska-kulaklik-paketi")
  # PowerShell 5.1'in JSON okuyucusu büyük listelerde sınıra takılır: sınırsız okuyucu.
  $json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
  $json.MaxJsonLength = [int]::MaxValue
  $sha1 = [Security.Cryptography.SHA1]::Create()

  # GitHub API isteği. 403/429 (saatlik sınır) yeniden denenmez: denemek sınırı daha da harcar.
  function Get-Api([string]$url) {
    for ($try = 1; ; $try++) {
      $response = $null
      try { $response = $client.GetAsync($url).GetAwaiter().GetResult() }
      catch { if ($try -ge 3) { throw }; Start-Sleep -Seconds (2 * $try); continue }
      $code = [int]$response.StatusCode
      if ($code -eq 403 -or $code -eq 429) {
        throw [LyraskaError]::new("GitHub'ın saatlik sınırı doldu; bir saat sonra yeniden çalıştırın (inen dosyalar korunur).")
      }
      if ($response.IsSuccessStatusCode) { return $response.Content.ReadAsStringAsync().GetAwaiter().GetResult() }
      if ($try -ge 3) { throw [LyraskaError]::new("GitHub isteği başarısız ($code): $url") }
      Start-Sleep -Seconds (2 * $try)
    }
  }

  # GitHub'ın git ağacı: verilen ağacın girdileri (özyinelemeli ya da değil). Eksik liste kabul edilmez.
  function Get-Tree([string]$sha, [bool]$recursive) {
    $url = "https://api.github.com/repos/$Repo/git/trees/$sha"
    if ($recursive) { $url += "?recursive=1" }
    $tree = $json.DeserializeObject((Get-Api $url))
    if ($tree["sha"] -ne $sha) { throw [LyraskaError]::new("GitHub beklenmeyen bir liste verdi ($sha).") }
    if ($tree["truncated"]) { throw [LyraskaError]::new("GitHub listesi eksik geldi ($sha).") }
    return $tree["tree"]
  }

  # Git'in dosya özeti: SHA-1("blob <boyut>\0" + içerik).
  function Get-BlobSha([byte[]]$bytes) {
    $header = [Text.Encoding]::ASCII.GetBytes("blob $($bytes.Length)`0")
    $all = New-Object byte[] ($header.Length + $bytes.Length)
    [Array]::Copy($header, 0, $all, 0, $header.Length)
    [Array]::Copy($bytes, 0, $all, $header.Length, $bytes.Length)
    return [BitConverter]::ToString($sha1.ComputeHash($all)).Replace("-", "").ToLowerInvariant()
  }

  function Get-RawUrl([string]$path) {
    $parts = $path.Split("/") | ForEach-Object { [Uri]::EscapeDataString($_) }
    return "https://raw.githubusercontent.com/$Repo/$Commit/results/" + ($parts -join "/")
  }

  function Add-Item($list, [string]$relative, [string]$sha) {
    $file = Join-Path $results ($relative.Replace("/", "\"))
    # Windows'un eski yol sınırı: dosya 259, klasör 247 karakter (.NET Framework).
    if ($file.Length -gt 259 -or [IO.Path]::GetDirectoryName($file).Length -gt 247) {
      throw [LyraskaError]::new("Klasör yolu Windows için çok uzun: $file. Kullanıcı adınız çok uzunsa D: sürücüsü olan bir bilgisayarda deneyin.")
    }
    $list.Add([pscustomobject]@{ Path = $relative; Sha = $sha; File = $file })
  }

  $items = New-Object System.Collections.Generic.List[object]
  $saved = $null
  if ([IO.File]::Exists($listFile)) {
    try { $saved = $json.DeserializeObject([IO.File]::ReadAllText($listFile)) } catch { $saved = $null }
  }
  if ($saved -and $saved["commit"] -eq $Commit -and @($saved["items"]).Count -eq $Expected) {
    Write-Host "Dosya listesi önceki çalıştırmadan okunuyor (GitHub'a sorulmuyor)."
    foreach ($entry in $saved["items"]) { Add-Item $items $entry["path"] $entry["sha"] }
  } else {
    # Saatlik sınır baştan sorulur (bu istek sınırdan düşmez): yetmiyorsa hiç başlanmaz.
    $limit = $json.DeserializeObject((Get-Api "https://api.github.com/rate_limit"))
    $remaining = [int]$limit["resources"]["core"]["remaining"]
    if ($remaining -lt $ApiCalls) {
      $reset = [DateTimeOffset]::FromUnixTimeSeconds([long]$limit["resources"]["core"]["reset"]).ToLocalTime()
      throw [LyraskaError]::new("GitHub'ın saatlik sınırı doldu (kalan $remaining istek, gereken $ApiCalls); saat $($reset.ToString('HH:mm'))'dan sonra yeniden çalıştırın (inen dosyalar korunur).")
    }
    Write-Host "AutoEq'in profil listesi alınıyor (sürüm $($Commit.Substring(0, 8)))..."
    foreach ($source in (Get-Tree $ResultsTree $false)) {
      if ($source["type"] -ne "tree") { continue }
      foreach ($entry in (Get-Tree $source["sha"] $true)) {
        if ($entry["type"] -eq "blob" -and $entry["path"].EndsWith(" ParametricEQ.txt")) {
          Add-Item $items "$($source["path"])/$($entry["path"])" $entry["sha"]
        }
      }
    }
    if ($items.Count -ne $Expected) { throw [LyraskaError]::new("Listede $($items.Count) profil var, $Expected bekleniyordu.") }
    $list = @($items | ForEach-Object { @{ path = $_.Path; sha = $_.Sha } })
    [IO.File]::WriteAllText($listFile, $json.Serialize(@{ commit = $Commit; items = $list }))
  }
  if ($items.Count -ne $Expected) { throw [LyraskaError]::new("Listede $($items.Count) profil var, $Expected bekleniyordu.") }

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
      if ($null -eq $bytes) { throw [Net.Http.HttpRequestException]::new("Dosya indirilemedi: $($item.Path)") }
      if ((Get-BlobSha $bytes) -ne $item.Sha) { throw [LyraskaError]::new("Dosya bozuk geldi (özeti tutmuyor): $($item.Path)") }
      [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($item.File))
      [IO.File]::WriteAllBytes($item.File, $bytes)
      $verified++
    }
    Write-Progress -Activity "Kulaklık profilleri indiriliyor" -Status "$verified / $($items.Count)" -PercentComplete (100 * $verified / $items.Count)
  }
  Write-Progress -Activity "Kulaklık profilleri indiriliyor" -Completed

  # Son denetim: bütün dosyalar yerinde ve özetleri tutuyor.
  $bad = @($items | Where-Object { -not [IO.File]::Exists($_.File) -or (Get-BlobSha ([IO.File]::ReadAllBytes($_.File))) -ne $_.Sha })
  if ($verified -ne $Expected -or $bad.Count -ne 0) { throw [LyraskaError]::new("$($bad.Count) profil eksik ya da bozuk.") }
} catch {
  $e = $_.Exception
  while ($e.InnerException -and -not ($e -is [LyraskaError])) {
    if ($e -is [Net.Http.HttpRequestException] -or $e -is [Net.WebException] -or $e -is [UnauthorizedAccessException] -or $e -is [IO.IOException]) { break }
    $e = $e.InnerException
  }
  if ($e -is [LyraskaError]) {
    Stop-WithMessage $e.Message ""
  } elseif ($e -is [Net.Http.HttpRequestException] -or $e -is [Net.WebException] -or $e -is [Threading.Tasks.TaskCanceledException]) {
    Stop-WithMessage $e.Message "GitHub'a bağlanılamadı: internet bağlantısını denetleyip yeniden çalıştırın."
  } elseif ($e -is [UnauthorizedAccessException] -or $e -is [IO.IOException]) {
    Stop-WithMessage $e.Message "Klasöre yazılamadı ($root): disk dolu ya da salt okunur olabilir."
  } else {
    Stop-WithMessage $e.Message ""
  }
}

Write-Host ""
Write-Host "Bitti: $Expected profil indirildi ve denetlendi." -ForegroundColor Green
Write-Host "Lyraska'da Ekolayzer -> Kulaklık düzeltmesi -> 'AutoEq klasöründen kur' ile şu klasörü seçin:"
Write-Host $autoEq
Read-Host "Kapatmak için Enter'a basın"
