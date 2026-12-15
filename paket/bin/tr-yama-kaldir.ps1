# Removes the Turkish patch: bin\winmm.dll (and .kapali, .eski), its state and decision files, and
# sets `language = turkce` back to `default` in data\7952987A\settings.ini (rest of the file kept
# byte for byte). The next start asks about the patch again. Started by TR-YAMA-KALDIR.bat.
param([string]$Bin = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $Bin

# A GTA6 process running from this package's bin folder (another install elsewhere does not matter).
$binFull = [IO.Path]::GetFullPath($Bin).TrimEnd('\') + '\'
$running = @(Get-Process -Name 'GTA6' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($binFull, [StringComparison]::OrdinalIgnoreCase) })
if ($running.Count) {
    Write-Host 'GTA6 calisiyor: once oyunu kapat, sonra bunu tekrar calistir.'
    exit 1
}

try {
    foreach ($n in 'winmm.dll', 'winmm.dll.kapali', 'winmm.dll.eski', 'turkceoyna.json', 'tr-yama-karar.txt') {
        $f = Join-Path $Bin $n
        if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }
    }

    $ini = Join-Path $here 'data\7952987A\settings.ini'
    if (Test-Path -LiteralPath $ini) {
        $enc = [Text.Encoding]::GetEncoding(28591)
        $text = $enc.GetString([IO.File]::ReadAllBytes($ini))
        $new = [regex]::Replace($text, '(?im)^([ \t]*language[ \t]*=[ \t]*)turkce(?=[ \t]*(?:[;\r\n]|$))', '${1}default')
        if ($new -ne $text) { [IO.File]::WriteAllBytes($ini, $enc.GetBytes($new)) }
    }
} catch {
    Write-Host "TR yama kaldirilamadi: $($_.Exception.Message)"
    exit 1
}
Write-Host 'TR yama kaldirildi. Oyunu bir dahaki acista tekrar sorulacak.'
