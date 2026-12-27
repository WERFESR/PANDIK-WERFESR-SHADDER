@echo off
rem PANDIK launcher: the port (the Xbox Series version of the game, run by our engine)
rem The scripts are UTF-8 with a BOM, which tells Windows PowerShell their encoding. A copy that lost the BOM (an unzip
rem tool, an editor) is given it back here, when its bytes are valid UTF-8; anything else is left alone.
set "PANDIK_BIN=%~dp0bin"
powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command "foreach ($f in [IO.Directory]::GetFiles($env:PANDIK_BIN, '*.ps1')) { try { $b = [IO.File]::ReadAllBytes($f); if (-not ($b.Length -ge 3 -and $b[0] -eq 0xEF -and $b[1] -eq 0xBB -and $b[2] -eq 0xBF)) { $t = (New-Object Text.UTF8Encoding($false, $true)).GetString($b); [IO.File]::WriteAllText($f, $t, (New-Object Text.UTF8Encoding($true))) } } catch { } }"
start "" powershell -NoProfile -ExecutionPolicy Bypass -STA -WindowStyle Hidden -File "%~dp0bin\launcher.ps1"
