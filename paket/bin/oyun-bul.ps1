# Finds the game's folder (the one holding game_scarlett_master.exe) when game-dir.txt is missing or names
# a folder without the game, and writes it to game-dir.txt. Started by launch.ps1, so a fresh package
# needs no configure.cmd. Looks first beside the package (its own folder, its parent and their
# subfolders), then on each fixed drive, a few folders deep, skipping Windows' own folders. Prints the
# folder found, or nothing when there is none.
param([Parameter(Mandatory)] [string]$Here)
$ErrorActionPreference = 'Stop'
$name = 'game_scarlett_master.exe'
$skip = @('windows', '$recycle.bin', 'system volume information', 'programdata', 'appdata', 'recovery',
    'perflogs', 'msocache', 'config.msi', 'node_modules', '.git', 'windowsapps', 'winsxs')

# The title's own files beside the exe: a folder holding the exe alone (copied into Downloads, say) is not
# the game's, the title reads its identity from MicrosoftGame.Config and binds these DLLs.
$companions = @('MicrosoftGame.Config', 'XboxBvhBuilder.dll', 'Bink2Scarlett.dll', 'libHttpClient.GDK.dll', 'amd_fidelityfx_loader_xbox.dll')

function Test-Game([string]$Dir) {
    $f = Join-Path $Dir $name
    # The title is far bigger than any stub that may share its name.
    if (-not ((Test-Path -LiteralPath $f) -and ((Get-Item -LiteralPath $f).Length -gt 50MB))) { return $false }
    foreach ($c in $companions) { if (-not (Test-Path -LiteralPath (Join-Path $Dir $c))) { return $false } }
    $true
}

# Breadth first under $Root, at most $Depth folders down; the first folder holding the game wins.
function Find-Under([string]$Root, [int]$Depth) {
    $level = @($Root)
    for ($d = 0; $d -le $Depth -and $level.Count; $d++) {
        foreach ($dir in $level) { if (Test-Game $dir) { return $dir } }
        if ($d -eq $Depth) { break }
        $next = New-Object System.Collections.Generic.List[string]
        foreach ($dir in $level) {
            try {
                foreach ($sub in [IO.Directory]::EnumerateDirectories($dir)) {
                    if ($skip -notcontains ([IO.Path]::GetFileName($sub)).ToLowerInvariant()) { $next.Add($sub) }
                }
            } catch { }
        }
        $level = $next.ToArray()
    }
    $null
}

Write-Host 'Oyun klasoru araniyor (game_scarlett_master.exe)...'
$found = $null
$parent = Split-Path -Parent $Here
foreach ($root in @($Here, $parent) | Where-Object { $_ } | Select-Object -Unique) {
    $found = Find-Under $root 2
    if ($found) { break }
}
if (-not $found) {
    $drives = [IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' -and $_.IsReady }
    foreach ($drive in $drives) {
        $found = Find-Under $drive.RootDirectory.FullName 4
        if ($found) { break }
    }
}
if (-not $found) {
    Write-Host 'Oyun klasoru bulunamadi: configure.cmd ile elle yaz.'
    return $null
}
$found = (Resolve-Path -LiteralPath $found).Path
$found | Set-Content -Encoding utf8 (Join-Path $Here 'game-dir.txt')
Write-Host "Oyun klasoru bulundu ve kaydedildi: $found"
$found
