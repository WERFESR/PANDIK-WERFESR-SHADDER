# Backup of the port: every branch and tag of this repository as one git bundle (the whole history, one
# file), plus the notes beside the repository (gta6-port\*.md, *.ps1, *.py), into a folder on another disk.
# Keeps the last 5 of each. Restore: git clone <file>.bundle larp   (then: git -C larp branch -a)
#
#   powershell -ExecutionPolicy Bypass -File tools\werfesr\yedekle.ps1 [-To <folder>]
param([string]$To = (Join-Path $env:USERPROFILE 'Documents\gta6-port-yedek'))
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8   # git's paths are UTF-8 (the folder name has Turkish letters)
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$port = Split-Path -Parent $repo
New-Item -ItemType Directory -Force $To | Out-Null
$stamp = Get-Date -Format 'yyyy-MM-dd_HHmm'

$dirty = @(git -C $repo worktree list --porcelain | Where-Object { $_ -like 'worktree *' } | ForEach-Object {
    $w = $_.Substring(9); if (@(git -C $w status --porcelain).Count) { $w } })
if ($dirty.Count) { Write-Warning ("kaydedilmemis degisiklik var (bundle'a girmez): " + ($dirty -join ', ')) }

$bundle = Join-Path $To "larp-$stamp.bundle"
# git writes its progress to stderr: run it outside 'Stop' (PowerShell 5.1 turns that into an error)
$ErrorActionPreference = 'Continue'
git -C $repo bundle create $bundle --branches --tags HEAD 2>$null | Out-Null
$made = $LASTEXITCODE
git -C $repo bundle verify $bundle 2>$null | Out-Null
$ok = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8   # git's paths are UTF-8 (the folder name has Turkish letters)
if ($made -ne 0) { throw 'git bundle create basarisiz' }
if ($ok -ne 0) { throw 'git bundle verify basarisiz' }

$notes = @(Get-ChildItem -LiteralPath $port -File | Where-Object { $_.Extension -in '.md', '.ps1', '.py', '.cmd' })
$zip = Join-Path $To "notlar-$stamp.zip"
if ($notes.Count) { Compress-Archive -LiteralPath ($notes.FullName) -DestinationPath $zip -Force }

foreach ($pat in 'larp-*.bundle', 'notlar-*.zip') {
    Get-ChildItem -LiteralPath $To -Filter $pat | Sort-Object Name -Descending | Select-Object -Skip 5 | Remove-Item -Force
}
$b = Get-Item $bundle
'yedek: {0} ({1:0.0} MB, {2} dal, {3} etiket){4}' -f $b.FullName, ($b.Length / 1MB), @(git -C $repo branch --format '%(refname)').Count, @(git -C $repo tag).Count,
    $(if ($notes.Count) { "; notlar: $zip ($($notes.Count) dosya)" } else { '' })
