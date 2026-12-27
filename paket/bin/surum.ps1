# PANDIK launcher: versions from GitHub (WERFESR/PANDIK-WERFESR-SHADDER releases). Dot-sourced by launcher.ps1
# and by its background jobs; run on its own (SURUM-DEGISTIR.cmd: -Menu) it is a console version picker, so a
# package switched to an older release, whose launcher has no "Surumler" page, can still come back.
# ASCII only (PowerShell 5.1).
#
# A release is installed over the package: every file of its zip is written in place, the files it replaces are
# copied first to guncelleme\yedek-<old>-<time>\, nothing else is deleted. Kept as they are: options.ini (not in
# the zip), bin\bindings.ini (the player's controls), data\, logs\, the cache, mods and downloads.
param([switch]$Menu, [string]$PackageRoot)

$script:PandikRepo = 'WERFESR/PANDIK-WERFESR-SHADDER'
$script:PandikAsset = '^PANDIK-v[0-9][0-9.]*\.zip$'
# Files of a release zip that are not written over an existing copy: the player's own.
$script:PandikKeep = @('bin/bindings.ini', 'options.ini')

function Invoke-PandikJson([string]$Url) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    return Invoke-RestMethod -Uri $Url -Headers @{ 'User-Agent' = 'PANDIK-launcher'; 'Accept' = 'application/vnd.github+json' } -TimeoutSec 20 -UseBasicParsing
}

# 'v2.3' / 'PANDIK v2.3' -> [version] 2.3; $null when there is no number.
function ConvertTo-PandikVersion([string]$Tag) {
    if ($Tag -match '(\d+)\.(\d+)(?:\.(\d+))?') {
        $p = if ($Matches[3]) { $Matches[3] } else { '0' }
        return [version]('{0}.{1}.{2}' -f $Matches[1], $Matches[2], $p)
    }
    if ($Tag -match 'v(\d+)$') { return [version]('{0}.0.0' -f $Matches[1]) }
    return $null
}

# The version this package is: SURUM.txt (written by an install), else the launcher's own number.
function Get-PandikInstalled([string]$Root, [string]$LauncherVersion) {
    $f = Join-Path $Root 'SURUM.txt'
    if (Test-Path -LiteralPath $f) {
        $t = ([IO.File]::ReadAllText($f)).Trim() -split "`r?`n" | Select-Object -First 1
        if ($t) { return $t.Trim() }
    }
    if ($LauncherVersion) { return 'v' + $LauncherVersion }
    return ''
}

# The releases with a package zip, newest first: Tag, Name, Version, Date, Pre, Url, Size, Sha256, Notes, Page.
function Get-PandikReleases {
    # (PowerShell 5.1 hands a JSON array on as one object: the pipe unrolls it.)
    $list = @((Invoke-PandikJson ("https://api.github.com/repos/{0}/releases?per_page=40" -f $script:PandikRepo)) | ForEach-Object { $_ })
    $out = foreach ($r in $list) {
        if ($r.draft) { continue }
        $asset = @($r.assets | Where-Object { [string]$_.name -match $script:PandikAsset }) | Select-Object -First 1
        if (-not $asset) { continue }
        $sha = ''
        if ($asset.PSObject.Properties['digest'] -and ([string]$asset.digest) -match '^sha256:([0-9a-fA-F]{64})$') { $sha = $Matches[1].ToLowerInvariant() }
        $date = $null
        try { $date = [datetime]::Parse([string]$r.published_at, [Globalization.CultureInfo]::InvariantCulture).ToLocalTime() } catch { }
        [pscustomobject]@{
            Tag = [string]$r.tag_name; Name = [string]$r.name; Version = (ConvertTo-PandikVersion ([string]$r.tag_name))
            Date = $date; Pre = [bool]$r.prerelease; Url = [string]$asset.browser_download_url; Size = [long]$asset.size
            Sha256 = $sha; Notes = [string]$r.body; Page = [string]$r.html_url
        }
    }
    return @($out | Sort-Object -Property @{ Expression = { $_.Version }; Descending = $true }, @{ Expression = { $_.Date }; Descending = $true })
}

# The newest stable release newer than $Installed, else $null.
function Find-PandikUpdate([object[]]$Releases, [string]$Installed) {
    $have = ConvertTo-PandikVersion $Installed
    $top = @($Releases | Where-Object { -not $_.Pre -and $_.Version }) | Select-Object -First 1
    if ($top -and (-not $have -or $top.Version -gt $have)) { return $top }
    return $null
}

# Whether a zip entry's name stays inside the package (no rooted path, drive or '..').
function Test-PandikEntryName([string]$Name) {
    $n = $Name -replace '\\', '/'
    if (-not $n -or $n.StartsWith('/') -or $n -match '^[A-Za-z]:' -or $n -match '(^|/)\.\.(/|$)') { return $false }
    return $true
}

function Save-PandikDownload([string]$Url, [string]$To, [long]$Size, [long[]]$Progress) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $req = [Net.HttpWebRequest]::Create($Url)
    $req.UserAgent = 'PANDIK-launcher'
    $req.Timeout = 30000; $req.ReadWriteTimeout = 60000
    $res = $req.GetResponse()
    try {
        $in = $res.GetResponseStream()
        $out = [IO.File]::Create($To)
        try {
            if ($Progress) { $Progress[0] = 0; $Progress[1] = $Size }
            $buf = New-Object byte[] 1048576
            while (($n = $in.Read($buf, 0, $buf.Length)) -gt 0) {
                $out.Write($buf, 0, $n)
                if ($Progress) { $Progress[0] += $n }
            }
        } finally { $out.Dispose(); $in.Dispose() }
    } finally { $res.Dispose() }
}

# Downloads $Rel's zip, checks its size and SHA-256 (GitHub's digest), backs up the files it replaces and
# writes it over the package. Returns a line saying what was done. Nothing is written unless the checks pass.
function Install-PandikRelease([string]$Root, $Rel, [long[]]$Progress, [string]$Installed) {
    $prefix = 'https://github.com/{0}/releases/download/' -f $script:PandikRepo
    if (-not $Rel.Url.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { throw "unexpected download address: $($Rel.Url)" }
    if (-not $Rel.Sha256) { throw 'GitHub gives no SHA-256 for this release zip: not installed' }
    if (Get-Process -Name 'GTA6', 'tequila' -ErrorAction SilentlyContinue) { throw 'the game is running: close it first' }
    $work = Join-Path $Root 'guncelleme'
    [void](New-Item -ItemType Directory -Force -Path $work)
    $zip = Join-Path $work ($Rel.Tag + '.zip')
    $part = $zip + '.part'
    Save-PandikDownload $Rel.Url $part $Rel.Size $Progress
    $len = (Get-Item -LiteralPath $part).Length
    if ($Rel.Size -gt 0 -and $len -ne $Rel.Size) { Remove-Item -LiteralPath $part -Force; throw "download is $len bytes, the release says $($Rel.Size)" }
    $got = (Get-FileHash -LiteralPath $part -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($got -ne $Rel.Sha256) { Remove-Item -LiteralPath $part -Force; throw "checksum mismatch: $got" }
    Move-Item -LiteralPath $part -Destination $zip -Force
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $za = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $files = @($za.Entries | Where-Object { $_.Name })
        foreach ($e in $files) { if (-not (Test-PandikEntryName $e.FullName)) { throw "zip entry outside the package: $($e.FullName)" } }
        $names = @($files | ForEach-Object { ($_.FullName -replace '\\', '/').ToLowerInvariant() })
        if ($names -notcontains 'bin/gta6.exe' -or $names -notcontains 'bin/launcher.ps1') { throw 'this zip is not a PANDIK package (no bin/GTA6.exe or bin/launcher.ps1)' }
        $old = if ($Installed) { $Installed } else { 'onceki' }
        $backup = Join-Path $work ('yedek-{0}-{1}' -f ($old -replace '[^\w.\-]', '_'), (Get-Date -Format 'yyyyMMdd-HHmmss'))
        $written = 0; $kept = 0
        # First the backup of everything that will be replaced, then the writes.
        foreach ($e in $files) {
            $inPkg = $e.FullName -replace '/', '\'
            $dest = Join-Path $Root $inPkg
            if ((Test-Path -LiteralPath $dest) -and $script:PandikKeep -notcontains ($e.FullName -replace '\\', '/').ToLowerInvariant()) {
                $b = Join-Path $backup $inPkg
                [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $b))
                Copy-Item -LiteralPath $dest -Destination $b -Force
            }
        }
        $new = New-Object System.Collections.Generic.List[string]
        try {
        foreach ($e in $files) {
            $key = ($e.FullName -replace '\\', '/').ToLowerInvariant()
            $dest = Join-Path $Root ($e.FullName -replace '/', '\')
            if ($script:PandikKeep -contains $key -and (Test-Path -LiteralPath $dest)) { $kept++; continue }
            [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest))
            $tmp = $dest + '.yeni'
            if (-not (Test-Path -LiteralPath $dest)) { $new.Add($dest) }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $tmp, $true)
            Move-Item -LiteralPath $tmp -Destination $dest -Force
            $written++
        }
        } catch {
            # Half written (a locked file, a full disk): the package goes back to what it was.
            $why = $_.Exception.Message.Trim()
            $left = @(Restore-PandikBackup $Root $backup $new)
            if ($left.Count) { throw "$why; geri alinamayan dosyalar: $($left -join ', ') (yedek: $backup)" }
            throw "$why; paket eski haline getirildi"
        }
    } finally { $za.Dispose() }
    [IO.File]::WriteAllText((Join-Path $Root 'SURUM.txt'), ("{0}`r`n{1}`r`nzip sha256 {2}`r`n{3}`r`n" -f $Rel.Tag, (Get-Date -Format 'yyyy-MM-dd HH:mm'), $Rel.Sha256, $Rel.Url))
    Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue
    return ('{0}: {1} files written, {2} kept, backup {3}' -f $Rel.Tag, $written, $kept, $backup)
}

# Undoes a half-written install: every file of the backup back in its place, the files that were not there
# before gone. Gives back the files that could not be restored.
function Restore-PandikBackup([string]$Root, [string]$Backup, [string[]]$New) {
    foreach ($n in $New) { foreach ($p in $n, ($n + '.yeni')) { if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue } } }
    if (-not (Test-Path -LiteralPath $Backup)) { return }
    $base = (Get-Item -LiteralPath $Backup).FullName.TrimEnd('\') + '\'
    foreach ($f in Get-ChildItem -LiteralPath $Backup -Recurse -File) {
        $rel = $f.FullName.Substring($base.Length)
        $dest = Join-Path $Root $rel
        try {
            Remove-Item -LiteralPath ($dest + '.yeni') -Force -ErrorAction SilentlyContinue
            Copy-Item -LiteralPath $f.FullName -Destination $dest -Force -ErrorAction Stop
        } catch {
            # Locked but never replaced: it is the old file still.
            $same = $false; try { $same = (Get-FileHash -LiteralPath $dest).Hash -eq (Get-FileHash -LiteralPath $f.FullName).Hash } catch { }
            if (-not $same) { $rel }
        }
    }
}

# Console picker for SURUM-DEGISTIR.cmd.
function Invoke-PandikMenu([string]$Root) {
    $installed = Get-PandikInstalled $Root ''
    Write-Host ''
    Write-Host '  PANDIK - surum degistir' -ForegroundColor Cyan
    Write-Host ("  Kurulu: {0}" -f $(if ($installed) { $installed } else { 'bilinmiyor' }))
    Write-Host '  GitHub surumleri okunuyor...'
    $rels = @(Get-PandikReleases)
    if (-not $rels.Count) { Write-Host '  Surum bulunamadi.'; return }
    for ($i = 0; $i -lt $rels.Count; $i++) {
        $r = $rels[$i]
        $mark = if ($installed -and $r.Tag -eq $installed) { '  (kurulu)' } else { '' }
        Write-Host ("  [{0}] {1}  {2:dd.MM.yyyy}  {3:N0} MB{4}" -f ($i + 1), $r.Tag, $r.Date, ($r.Size / 1MB), $mark)
    }
    $pick = Read-Host '  Hangi surum? (numara, bos = cik)'
    if (-not $pick) { return }
    $n = 0
    if (-not [int]::TryParse($pick, [ref]$n) -or $n -lt 1 -or $n -gt $rels.Count) { Write-Host '  Gecersiz secim.'; return }
    $r = $rels[$n - 1]
    Write-Host ("  {0} indiriliyor ({1:N0} MB)..." -f $r.Tag, ($r.Size / 1MB))
    $p = [long[]]@(0, 0)
    Write-Host ('  ' + (Install-PandikRelease $Root $r $p $installed))
    Write-Host '  Tamam. Launcher''i yeniden ac.' -ForegroundColor Green
}

if ($Menu) {
    $ErrorActionPreference = 'Stop'
    if (-not $PackageRoot) { $PackageRoot = Split-Path -Parent $PSScriptRoot }
    try { Invoke-PandikMenu ([IO.Path]::GetFullPath($PackageRoot).TrimEnd('\')) }
    catch { Write-Host ('  Hata: ' + $_.Exception.Message) -ForegroundColor Red }
    Read-Host '  Kapatmak icin Enter' | Out-Null
}
