@echo off
rem The launcher script is UTF-8 with a BOM, which tells Windows PowerShell its encoding. A copy that lost the BOM
rem (an unzip tool, an editor) is given it back here, when its bytes are valid UTF-8; anything else is left alone.
set "WERFESR_LAUNCHER_PS1=%~dp0bin\launcher.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command "try { $f = $env:WERFESR_LAUNCHER_PS1; $b = [IO.File]::ReadAllBytes($f); if (-not ($b.Length -ge 3 -and $b[0] -eq 0xEF -and $b[1] -eq 0xBB -and $b[2] -eq 0xBF)) { $t = (New-Object Text.UTF8Encoding($false, $true)).GetString($b); [IO.File]::WriteAllText($f, $t, (New-Object Text.UTF8Encoding($true))) } } catch { }"
powershell -NoProfile -ExecutionPolicy Bypass -STA -WindowStyle Hidden -File "%~dp0bin\launcher.ps1"
