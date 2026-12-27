# PANDİK: oyunun klasörünü elle gösterir (configure.cmd). Launcher'lar klasörü kendileri arar (oyun-bul.ps1); bulamazlarsa bu kullanılır.
#   configure.ps1            pencere açar, game_scarlett_master.exe seçilir       configure.ps1 "D:\Oyunlar\GTA6"   sormadan yazar
param([string]$Folder = '', [string]$Here = '')
$ErrorActionPreference = 'Stop'
if (-not $Here) { $Here = Split-Path -Parent $PSScriptRoot }
$exe = 'game_scarlett_master.exe'
# Oyunun kendi dosyaları: yalnız exe'nin kopyalandığı bir klasör oyunun klasörü değildir (oyun-bul.ps1 ile aynı liste).
$beside = @('MicrosoftGame.Config', 'XboxBvhBuilder.dll', 'Bink2Scarlett.dll', 'libHttpClient.GDK.dll', 'amd_fidelityfx_loader_xbox.dll')
$file = Join-Path $Here 'game-dir.txt'
$now = if (Test-Path -LiteralPath $file) { ([string](Get-Content -LiteralPath $file -TotalCount 1 -Encoding UTF8)).Trim() } else { '' }
if ($now) { Write-Host "Şu anki klasör: $now" }
if (-not $Folder) {
    Add-Type -AssemblyName System.Windows.Forms
    $d = New-Object Windows.Forms.OpenFileDialog
    $d.Title = "GTA VI'nın $exe dosyasını seç"; $d.Filter = "$exe|$exe"; $d.CheckFileExists = $true
    if ($now -and (Test-Path -LiteralPath $now)) { $d.InitialDirectory = $now }
    $top = New-Object Windows.Forms.Form -Property @{ TopMost = $true }
    $got = $d.ShowDialog($top); $top.Dispose()
    if ($got -ne 'OK') { Write-Host 'Seçilmedi, bir şey değişmedi.'; exit 2 }
    $Folder = Split-Path -Parent $d.FileName
}
$Folder = $Folder.Trim().Trim('"')
if ($Folder -like "*\$exe") { $Folder = Split-Path -Parent $Folder }
if (-not (Test-Path -LiteralPath (Join-Path $Folder $exe))) { Write-Host "$exe bu klasörde yok: $Folder" -ForegroundColor Red; exit 1 }
$missing = @($beside | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Folder $_)) })
if ($missing.Count) { Write-Host "Bu klasörde oyunun şu dosyaları yok: $($missing -join ', '). Oyunun bütün dosyalarının olduğu klasörü seç." -ForegroundColor Red; exit 1 }
$Folder = (Resolve-Path -LiteralPath $Folder).Path
$Folder | Set-Content -Encoding utf8 -LiteralPath $file
Write-Host "Kaydedildi: $Folder" -ForegroundColor Green
