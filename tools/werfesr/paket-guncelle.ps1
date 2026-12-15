# -KeepBinary: only the package's scripts and texts change; bin\GTA6.exe and bin\shader-replace stay as they are
# in -Dir (a launcher update without a new build; -Exe is not needed).
param([string]$Dir, [string]$Exe, [string]$Zip, [string]$Repo, [switch]$Public, [switch]$KeepBinary)
$ErrorActionPreference = 'Stop'
$repo = $Repo
$pk = Join-Path $repo 'paket'

# Eski test komutu ve eski sema onbellegi
Remove-Item -LiteralPath (Join-Path $Dir 'TEST-ORIJINAL-GIBI.cmd') -ErrorAction SilentlyContinue
Remove-Item -LiteralPath (Join-Path $Dir 'bin\schema.cache.json') -ErrorAction SilentlyContinue

# Paket dosyalari (repo\paket); README.txt pakette BENI-OKU.txt
foreach ($f in Get-ChildItem -LiteralPath $pk -Recurse -File) {
    $rel = $f.FullName.Substring($pk.Length + 1)
    if ($rel -eq 'README.txt') { continue }
    $to = Join-Path $Dir $rel
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item -LiteralPath $f.FullName -Destination $to -Force
}
$readme = [IO.File]::ReadAllText((Join-Path $pk 'README.txt'))
if ($Public) {
    $readme = $readme.Replace('WERFESR - GTA VI (Xbox Series', 'WERFESR PUBLIC - GTA VI (Xbox Series')
}
[IO.File]::WriteAllText((Join-Path $Dir 'BENI-OKU.txt'), $readme, (New-Object Text.UTF8Encoding($false)))

# Program ve shader'lar
if ($KeepBinary) { $Exe = Join-Path $Dir 'bin\GTA6.exe' }
else {
    Copy-Item -LiteralPath $Exe -Destination (Join-Path $Dir 'bin\GTA6.exe') -Force
    $sr = Join-Path $Dir 'bin\shader-replace'
    Remove-Item -LiteralPath $sr -Recurse -Force
    Copy-Item -LiteralPath (Join-Path $repo 'target\shader-replace') -Destination $sr -Recurse
}

# Kaynak (GPL): calisan dalin commit'i
$src = Join-Path $Dir 'kaynak\werfesr-larp-kaynak.zip'
Remove-Item -LiteralPath $src -ErrorAction SilentlyContinue
$commit = (git -C $repo rev-parse --short HEAD).Trim()
git -C $repo archive --format=zip -o $src HEAD
if ($LASTEXITCODE -ne 0) { throw 'git archive' }
if ($Public) {
    $exeText = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe))
}

$hash = (Get-FileHash -LiteralPath (Join-Path $Dir 'bin\GTA6.exe')).Hash.Substring(0, 8)
$base = (git -C $repo describe --tags --match "v1.*" --abbrev=0 HEAD).Trim()
$build = "WERFESR - GTA VI paketi, $(Get-Date -Format 'yyyy-MM-dd HH:mm'). GTA6.exe $hash, kaynak commit $commit (larp, upstream $base ile birlesik)."
if ($Public) { $build = $build.Replace('WERFESR - GTA VI', 'WERFESR PUBLIC - GTA VI') + "`r`n`r`nWERFESR PUBLIC: cargo build --release -p larp --features public ile derlendi; kaynak kaynak\werfesr-larp-kaynak.zip" }
[IO.File]::WriteAllText((Join-Path $Dir 'BUILD.txt'), $build + "`r`n", (New-Object Text.UTF8Encoding($false)))

# Kisisel ya da oyundan gelen bir sey kalmasin
# options.ini pakette yok (zip ustune acilinca oyuncunun ayarlari ezilmesin): options.varsayilan.ini'den olusur.
Remove-Item -LiteralPath (Join-Path $Dir 'options.ini') -ErrorAction SilentlyContinue
foreach ($bad in 'options.ini', 'game-dir.txt', 'data', 'cache', 'logs', 'controls.ini', 'bin\winmm.dll', 'bin\turkceoyna.json', 'bin\tr-yama-karar.txt') {
    if (Test-Path -LiteralPath (Join-Path $Dir $bad)) { throw "pakette olmamali: $bad" }
}

# Zip (eskisi .eski.zip olarak kalir)
if (Test-Path -LiteralPath $Zip) { Move-Item -LiteralPath $Zip -Destination ($Zip -replace '\.zip$', '.eski.zip') -Force }
$parent = Split-Path $Dir
$name = Split-Path $Dir -Leaf
Push-Location $parent
try { tar -a -c -f $Zip $name; if ($LASTEXITCODE -ne 0) { throw 'tar' } } finally { Pop-Location }
"{0}: exe {1}, {2} dosya, zip {3:N0} MB" -f $name, $hash, (Get-ChildItem -LiteralPath $Dir -Recurse -File).Count, ((Get-Item -LiteralPath $Zip).Length / 1MB)
