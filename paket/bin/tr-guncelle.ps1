# The Turkish patch (turkceoyna.com) beside the program: bin\winmm.dll (or bin\winmm.dll.kapali while the
# game language is not Turkish). Started by launch.ps1 before the game.
#
# - Not installed and no decision yet: asks (Yes/No window) whether to download and install it; the
#   answer is kept in bin\tr-yama-karar.txt ("evet" or "hayir"; "hayir" = never ask, never download).
# - Installed: asks turkceoyna.com which version is out (its public game page); when newer, asks
#   before updating. "No" is kept as "atla=vX" so the same version is not asked again.
# - The archive comes from the address the page gives (must be on turkceoyna.com), is checked against
#   the SHA-256 the page gives, and its winmm.dll is put in place (old one kept as winmm.dll.eski).
# - Site not reachable and patch not installed: a winmm.dll of turkceoyna in the game's folder is used.
# Which version is here: bin\turkceoyna.json. Anything wrong: the game starts with what it has.
# Test only: environment variable WERFESR_TR_CEVAP=evet|hayir answers the questions without a window.
param([Parameter(Mandatory)] [string]$Bin, [string]$GameDir = '')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$dllOn = Join-Path $Bin 'winmm.dll'
$dllOff = Join-Path $Bin 'winmm.dll.kapali'
$stateFile = Join-Path $Bin 'turkceoyna.json'
$decFile = Join-Path $Bin 'tr-yama-karar.txt'
$page = 'https://turkceoyna.com/api/v1/games/grand-theft-auto-vi'
if ($env:WERFESR_TR_SAYFA) { $page = $env:WERFESR_TR_SAYFA }   # test only
$ua = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36'

# The patch is "here" under either name; updates go in place under the name it has.
$dll = if (Test-Path -LiteralPath $dllOn) { $dllOn } elseif (Test-Path -LiteralPath $dllOff) { $dllOff } else { $dllOn }
$installed = Test-Path -LiteralPath $dll

# TLS 1.2, and 1.3 where this .NET knows it.
try {
    $proto = [Net.SecurityProtocolType]::Tls12
    try { $proto = $proto -bor [Net.SecurityProtocolType]'Tls13' } catch { }
    [Net.ServicePointManager]::SecurityProtocol = $proto
} catch { }

function Get-Sha256([string]$Path) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant() }

function ConvertTo-Version([string]$Text) {
    $t = ($Text -replace '^[vV]', '').Trim()
    $v = $null
    if ([version]::TryParse($t, [ref]$v)) { $v } else { $null }
}

# ---- the decision file: line "evet" or "hayir", optional line "atla=vX" ----
function Read-Decision {
    $r = @{ answer = ''; skip = '' }
    if (Test-Path -LiteralPath $decFile) {
        foreach ($l in Get-Content -LiteralPath $decFile) {
            $t = $l.Trim().ToLowerInvariant()
            if ($t -eq 'evet' -or $t -eq 'hayir') { $r.answer = $t }
            elseif ($t -match '^atla\s*=\s*(.+)$') { $r.skip = ($Matches[1] -replace '^v', '').Trim() }
        }
    }
    $r
}
function Write-Decision([string]$Answer, [string]$Skip = '') {
    $lines = @($Answer)
    if ($Skip) { $lines += "atla=v$Skip" }
    Set-Content -LiteralPath $decFile -Value $lines -Encoding ASCII
}

# ---- Yes/No question: $true, $false, or $null when nobody could answer ----
function Ask-YesNo([string]$Text) {
    $env1 = $env:WERFESR_TR_CEVAP
    if ($env1) { return ($env1.Trim().ToLowerInvariant() -in 'evet', 'e', 'yes', 'y') }
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $owner = New-Object System.Windows.Forms.Form
        $owner.TopMost = $true
        $owner.ShowInTaskbar = $false
        $owner.StartPosition = 'CenterScreen'
        $owner.Opacity = 0
        $owner.Show()
        $owner.Activate()
        try {
            $res = [System.Windows.Forms.MessageBox]::Show($owner, $Text, 'WERFESR - TR yama',
                [System.Windows.Forms.MessageBoxButtons]::YesNo, [System.Windows.Forms.MessageBoxIcon]::Question)
        } finally { $owner.Close(); $owner.Dispose() }
        return ($res -eq [System.Windows.Forms.DialogResult]::Yes)
    } catch {
        Write-Host "  (pencere acilamadi: $($_.Exception.Message))"
    }
    try {
        $a = Read-Host "$Text [E/H]"
        return ($a.Trim().ToLowerInvariant() -in 'e', 'evet', 'y', 'yes')
    } catch { return $null }
}

# ---- network: Invoke-* three times, then curl.exe ----
$script:NetError = ''
function Invoke-Curl([string]$Url, [string]$OutFile, [int]$MaxTime) {
    $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
    if (-not (Test-Path -LiteralPath $curl)) { $c = Get-Command curl.exe -ErrorAction SilentlyContinue; if ($c) { $curl = $c.Source } else { return $false } }
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $out = & $curl -sSL --fail --max-time $MaxTime -A $ua -o $OutFile $Url 2>&1
        if ($LASTEXITCODE -ne 0) {
            $script:NetError = "curl.exe cikis $LASTEXITCODE " + (($out | ForEach-Object { "$_" }) -join ' ')
            return $false
        }
        return (Test-Path -LiteralPath $OutFile)
    } catch { $script:NetError = "curl.exe: $($_.Exception.Message)"; return $false }
    finally { $ErrorActionPreference = $old }
}

function Get-SiteJson([string]$Url) {
    # The patch is here already: only a look for a newer one, which must not hold the game's start.
    $tries = if ($installed) { 1 } else { 3 }; $wait = if ($installed) { 6 } else { 20 }
    for ($i = 1; $i -le $tries; $i++) {
        try { return Invoke-RestMethod -Uri $Url -TimeoutSec $wait -UseBasicParsing -UserAgent $ua -Headers @{ Accept = 'application/json' } }
        catch { $script:NetError = $_.Exception.Message; if ($i -lt $tries) { Start-Sleep -Seconds 2 } }
    }
    $tmp = Join-Path $env:TEMP "turkceoyna-api-$PID.json"
    try {
        if (Invoke-Curl $Url $tmp $(if ($installed) { 6 } else { 60 })) { return (Get-Content -LiteralPath $tmp -Raw | ConvertFrom-Json) }
    } catch { $script:NetError = $_.Exception.Message }
    finally { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue }
    $null
}

function Get-SiteFile([string]$Url, [string]$OutFile) {
    for ($i = 1; $i -le 3; $i++) {
        try { Invoke-WebRequest -Uri $Url -OutFile $OutFile -TimeoutSec 300 -UseBasicParsing -UserAgent $ua; return $true }
        catch { $script:NetError = $_.Exception.Message; if ($i -lt 3) { Start-Sleep -Seconds 2 } }
    }
    Remove-Item -LiteralPath $OutFile -Force -ErrorAction SilentlyContinue
    Invoke-Curl $Url $OutFile 300
}

# ---- download, check, put in place ($true when installed) ----
function Install-Patch($Archive, [string]$Version, [string]$Target) {
    $work = Join-Path $env:TEMP "turkceoyna-$Version-$PID"
    New-Item -ItemType Directory -Force $work | Out-Null
    try {
        $zip = Join-Path $work 'yama.zip'
        Write-Host "  indiriliyor: $($Archive.url) ($($Archive.fileSize))"
        if (-not (Get-SiteFile $Archive.url $zip)) { throw "indirilemedi: $script:NetError" }
        $hash = Get-Sha256 $zip
        if ($hash -ne $Archive.sha256.ToLowerInvariant()) {
            throw "indirilen dosyanin SHA-256'si sitenin verdigi degil ($hash)"
        }
        Write-Host '  dogrulandi (SHA-256), aciliyor'
        $out = Join-Path $work 'acilan'
        Expand-Archive -LiteralPath $zip -DestinationPath $out -Force
        $new = Get-ChildItem -LiteralPath $out -Recurse -Filter 'winmm.dll' | Select-Object -First 1
        if (-not $new) { throw 'arsivde winmm.dll yok' }
        $head = [IO.File]::ReadAllBytes($new.FullName)[0..1]
        if ($head[0] -ne 0x4D -or $head[1] -ne 0x5A) { throw 'arsivdeki winmm.dll bir program dosyasi degil' }
        if (Test-Path -LiteralPath $Target) { Copy-Item -LiteralPath $Target -Destination "$dllOn.eski" -Force }
        Copy-Item -LiteralPath $new.FullName -Destination $Target -Force
        [pscustomobject]@{ version = "v$Version"; sha256 = (Get-Sha256 $Target); archiveSha256 = $hash; updated = (Get-Date).ToString('s') } |
            ConvertTo-Json | Set-Content -LiteralPath $stateFile -Encoding UTF8
        return $true
    } catch {
        Write-Host "  TR yama kurulamadi: $($_.Exception.Message)"
        return $false
    } finally {
        Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# ---- a turkceoyna winmm.dll already in the game's folder ----
function Install-Local([string]$Target) {
    if (-not $GameDir) { return $false }
    $src = Join-Path $GameDir 'winmm.dll'
    if (-not (Test-Path -LiteralPath $src)) { return $false }
    try {
        $b = [IO.File]::ReadAllBytes($src)
        if ($b.Length -lt 2 -or $b[0] -ne 0x4D -or $b[1] -ne 0x5A) { return $false }
        $txt = [Text.Encoding]::GetEncoding(28591).GetString($b)
        if ($txt.IndexOf('turkceoyna', [StringComparison]::OrdinalIgnoreCase) -lt 0) { return $false }
        Copy-Item -LiteralPath $src -Destination $Target -Force
        [pscustomobject]@{ version = 'bilinmiyor'; sha256 = (Get-Sha256 $Target); updated = (Get-Date).ToString('s') } |
            ConvertTo-Json | Set-Content -LiteralPath $stateFile -Encoding UTF8
        Write-Host "TR yama: turkceoyna.com'a ulasilamadi; oyun klasorundeki TR yama kullanildi ($src), surum bilinmiyor."
        return $true
    } catch { return $false }
}

# ================= main =================
$dec = Read-Decision

if (-not $installed -and $dec.answer -eq 'hayir') {
    Write-Host "TR yama: kurulu degil (istenmedi; TR-YAMA-KUR.bat ile sonra kurulur)."
    return
}

if (-not $installed -and $dec.answer -ne 'evet') {
    $a = Ask-YesNo 'Turkce altyazi (turkceoyna.com TR yama) indirilip kurulsun mu?'
    if ($null -eq $a) { Write-Host 'TR yama: soru cevaplanamadi, bu acilista kurulmadi.'; return }
    if ($a) { Write-Decision 'evet'; $dec = Read-Decision }
    else { Write-Decision 'hayir'; Write-Host 'TR yama: kurulmayacak (tekrar sorulmaz).'; return }
}

# current version: the state file, when its hash is the DLL's
$current = $null
if ($installed -and (Test-Path -LiteralPath $stateFile)) {
    try {
        $state = Get-Content -LiteralPath $stateFile -Raw | ConvertFrom-Json
        if ($state.sha256 -eq (Get-Sha256 $dll)) { $current = ConvertTo-Version $state.version }
    } catch { }
}
$currentText = if ($current) { "v$current" } elseif ($installed) { 'bilinmiyor' } else { 'kurulu degil' }

$game = Get-SiteJson $page
if (-not $game) {
    Write-Host "TR yama: $currentText (turkceoyna.com'a ulasilamadi: $script:NetError)"
    if (-not $installed -and (Install-Local $dll)) { return }
    return
}
$latest = ConvertTo-Version $game.patch.version
$archive = @($game.patch.downloads) | Where-Object { $_.kind -eq 'archive' } | Select-Object -First 1
if (-not $latest -or -not $archive -or -not $archive.url -or $archive.sha256 -notmatch '^[0-9a-fA-F]{64}$') {
    Write-Host "TR yama: $currentText (sitenin cevabi anlasilmadi, guncelleme bakilmadi)"
    if (-not $installed) { $null = Install-Local $dll }
    return
}
if ($current -and $current -ge $latest) {
    Write-Host "TR yama: v$current, guncel."
    return
}
if (-not ([uri]$archive.url).Host.EndsWith('turkceoyna.com')) {
    Write-Host "TR yama: indirme adresi turkceoyna.com degil ($($archive.url)), guncellenmedi."
    return
}

if ($installed) {
    if ($dec.skip -and $dec.skip -eq "$latest") {
        Write-Host "TR yama: $currentText, yeni surum v$latest atlandi (daha once Hayir denildi)."
        return
    }
    $a = Ask-YesNo "TR yamanin yeni surumu var ($currentText -> v$latest). Guncellensin mi?"
    if ($null -eq $a) { Write-Host "TR yama: $currentText, soru cevaplanamadi, guncellenmedi."; return }
    if (-not $a) {
        Write-Decision 'evet' "$latest"
        Write-Host "TR yama: $currentText, v$latest atlandi."
        return
    }
}

Write-Host ''
Write-Host "==== TR yama kuruluyor: $currentText -> v$latest ===="
if (Install-Patch $archive "$latest" $dll) {
    Write-Host "==== TR yama kuruldu: v$latest ===="
    if ($dec.skip) { Write-Decision 'evet' }
} else {
    if (-not $installed -and (Install-Local $dll)) { return }
    Write-Host '  Oyun eldeki yamayla (ya da yamasiz) aciliyor.'
}
Write-Host ''
