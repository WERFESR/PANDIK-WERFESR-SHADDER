# PANDİK Native'i başlatır ya da shader'larını hazırlar (pencere: launcher-native.ps1). Kendi başına da çalışır.
#
#   native-baslat.ps1                        oyunu açar, kapanana kadar bekler (logs\native\baslat.log)
#   native-baslat.ps1 -Shaders look          shader'ların durumu; prepare: eksikleri hazırlar; again: hepsini yeniden; closely: tek tek bakar
#   native-baslat.ps1 -Mods                  modlara bakar: oyuna girmeden yükler, neyi değiştirdiklerini yazar (logs\native\mod-kontrol.log)
#   native-baslat.ps1 -NoMods                oyunu bu seferlik modsuz açar
#   native-baslat.ps1 -Screen                hazırlama ekranını motor değil launcher gösterir (logs\native\ekran)
#   native-baslat.ps1 -Show                  hiçbir şeyi başlatmaz, verilecek ortamı ve komutu yazar
param([ValidateSet('', 'look', 'closely', 'prepare', 'again')][string]$Shaders = '', [switch]$Mods, [switch]$NoMods, [switch]$Screen, [switch]$Show, [string]$PackageRoot = '')
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'native.ps1')
if (-not $PackageRoot) { $PackageRoot = Split-Path -Parent $PSScriptRoot }
Initialize-NativePaths ([IO.Path]::GetFullPath($PackageRoot).TrimEnd('\'))
Read-NativeDefs
[void](New-Item -ItemType Directory -Force $script:NtLogs, (Split-Path -Parent $script:NtSettings))
$log = if ($Shaders) { $script:NtShaderLog } elseif ($Mods) { Join-Path $script:NtLogs 'mod-kontrol-baslat.log' } else { $script:NtRunLog }
function Write-Line([string]$t) { Write-Host $t; if (-not $Show) { [IO.File]::AppendAllText($log, $t + "`r`n", (New-Object Text.UTF8Encoding($false))) } }

# Motoru çalıştırır; çıktısı günlüğe eklenir. Dönen: çıkış kodu.
function Invoke-Engine([string[]]$Arguments, [string]$Priority = '', [int]$MaxSeconds = 0) {
    $err = $log + '.err'
    Remove-Item -LiteralPath $err -Force -ErrorAction SilentlyContinue
    $i = New-Object Diagnostics.ProcessStartInfo
    $i.FileName = $script:NtExe; $i.Arguments = $Arguments -join ' '; $i.WorkingDirectory = $script:NtBin
    $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
    $i.StandardOutputEncoding = [Text.Encoding]::UTF8; $i.StandardErrorEncoding = [Text.Encoding]::UTF8
    $p = [Diagnostics.Process]::Start($i)
    if ($Priority) { try { $p.PriorityClass = $Priority } catch { } }
    $errAll = $p.StandardError.ReadToEndAsync()
    if ($MaxSeconds -and -not $p.WaitForExit(1000 * $MaxSeconds)) { try { $p.Kill() } catch { }; return -1 }
    while ($null -ne ($l = $p.StandardOutput.ReadLine())) { if ($l.Trim()) { Write-Line $l } }
    $p.WaitForExit()
    try { [IO.File]::WriteAllText($err, $errAll.Result, (New-Object Text.UTF8Encoding($false))) } catch { }
    return $p.ExitCode
}

# Modlara bakış: oyunun kendi programı her şeyi hazırlar, modları yükler, değiştirdikleri yerleri yazar ve oyunu başlatmadan kapanır. Kayıtlara ve
# ayarlara dokunmasın diye boş bir veri klasörüyle.
function Invoke-ModCheck($Around) {
    if (-not (Test-Path -LiteralPath $script:NtGameExe)) { throw 'Native daha hiç açılmamış: önce oyunu bir kez aç, sonra modlara bakılabilir.' }
    if (-not (Test-Path -LiteralPath (Join-Path $script:NtRoot 'bin\mods'))) { throw 'bin\mods klasörü yok: bakılacak mod da yok.' }
    $data = Join-Path $script:NtLogs 'mod-kontrol-veri'
    if (Test-Path -LiteralPath $data) { Remove-Item -LiteralPath $data -Recurse -Force }
    [void](New-Item -ItemType Directory -Force $data)
    Remove-Item -LiteralPath $script:NtModLog -Force -ErrorAction SilentlyContinue
    foreach ($k in 'LARP_ENGINE', 'LARP_DISCORD', 'LARP_MFG_UNLOCKER', 'LARP_ACHIEVEMENTS') { Remove-Item "env:$k" -ErrorAction SilentlyContinue }
    $env:LARP_DATA_DIR = $data; $env:LARP_LOG_FILE = $script:NtModLog; $env:LARP_MODS_CHECK = '1'; $env:LARP_PC_RENDER_PREPARE = '0'
    $i = New-Object Diagnostics.ProcessStartInfo
    $i.FileName = $script:NtGameExe; $i.WorkingDirectory = $script:NtFolder; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($i)
    try { if ($p.WaitForExit(150000)) { return $p.ExitCode }; Write-Line 'MODLAR sure doldu'; $p.Kill(); [void]$p.WaitForExit(10000); return -1 }
    finally { for ($n = 0; $n -lt 10 -and (Test-Path -LiteralPath $data); $n++) { try { Remove-Item -LiteralPath $data -Recurse -Force -ErrorAction Stop } catch { Start-Sleep -Milliseconds 300 } } }
}

try {
    if (-not $Show) { [IO.File]::WriteAllText($log, "PANDIK Native  $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')`r`n") }
    $missing = @(Get-NativeMissing)
    if ($missing.Count) { throw "bin-native eksik: $($missing -join ', '). Paketi eksiksiz çıkardığından emin ol." }

    # Oyunun klasörü: Port ile aynı dosya (game-dir.txt).
    $file = Join-Path $script:NtRoot 'game-dir.txt'
    $gameDir = if (Test-Path -LiteralPath $file) { ([string](Get-Content -LiteralPath $file -TotalCount 1 -Encoding UTF8)).Trim() } else { '' }
    if (-not $gameDir -or -not (Test-Path -LiteralPath (Join-Path $gameDir 'game_scarlett_master.exe'))) {
        $gameDir = & (Join-Path $PSScriptRoot 'oyun-bul.ps1') -Here $script:NtRoot | Select-Object -Last 1
        if (-not $gameDir) { throw 'Oyunun klasörü bulunamadı: configure.cmd ile yaz.' }
    }
    $gameExe = Join-Path $gameDir 'game_scarlett_master.exe'

    if (-not (Test-Path -LiteralPath $script:NtOptPath) -and (Test-Path -LiteralPath $script:NtOptDefaultPath) -and -not $Show) { $m = Get-NativeMemory; New-NativeOptions $script:NtOptDefaultPath $script:NtOptPath $m.Card $m.Ram }
    $opt = Read-NativeOptions $script:NtOptPath
    if ($NoMods) { $opt['mods'] = '0' } elseif ($Mods) { $opt['mods'] = '1' }
    $around = Get-NativeEnvironment $opt $gameDir
    $arguments = @(Get-NativeArguments $opt $gameExe)
    if ($Show) {
        foreach ($k in $around.Keys) { Write-Host "$k=$($around[$k])" }
        Write-Host "KOMUT $($script:NtExe) $($arguments -join ' ')"
        exit 0
    }
    [void](New-Item -ItemType Directory -Force $around['LARP_CACHE_DIR'])

    # Yalnız buradaki değişkenler: açıldığı kabuktan bir şey taşınmaz.
    Get-ChildItem env:LARP_*, env:TEQUILA_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "env:$($_.Name)" }
    foreach ($k in $around.Keys) { Set-Item "env:$k" ([string]$around[$k]) }

    if ($Shaders) {
        Remove-Item env:LARP_MODS_DIR, env:LARP_MODS_HOME -ErrorAction SilentlyContinue   # (shader işinde mod işi yok)
        $a = @('shaders', ('"' + $gameExe + '"'), '--stop', ('"' + $script:NtShaderStop + '"'))
        if ($Shaders -eq 'closely') { $a += '--closely' }
        if ($Shaders -in 'prepare', 'again') { $a += '--prepare' }
        if ($Shaders -eq 'again') { $a += '--again' }
        $code = Invoke-Engine $a 'BelowNormal'
        Write-Line "EXIT $code"
        exit $code
    }

    if ((Get-NativeRunning) -eq 'game') { throw 'Oyun zaten açık.' }
    if ($Mods) { $code = Invoke-ModCheck $around; Write-Line "EXIT $code"; exit $code }
    if (Test-PortGame) { throw 'Port sürümü açık. İkisi aynı anda çalışmaz: önce onu kapat.' }
    # Port'un süren shader hazırlaması da durur (yaptıkları kalır): ekran kartı ve işlemci oyuna kalsın.
    $work = $null
    if ([Threading.Mutex]::TryOpenExisting('Local\PANDIK-shader', [ref]$work)) { $work.Dispose(); [IO.File]::WriteAllText((Join-Path $script:NtRoot 'logs\shader-dur.txt'), 'dur') }
    # Süren bir hazırlama durur (yaptıkları kalır); oyun ile aynı anda çalışamaz.
    if (Test-NativeShaderWork) {
        [IO.File]::WriteAllText($script:NtShaderStop, 'dur')
        for ($i = 0; $i -lt 300 -and (Test-NativeShaderWork); $i++) { Start-Sleep -Milliseconds 200 }
        if (Test-NativeShaderWork) { throw 'Shader hazırlama durmadı; biraz sonra tekrar dene.' }
    }
    Remove-Item -LiteralPath $script:NtShaderStop -Force -ErrorAction SilentlyContinue
    try {
        $was = Invoke-SharedSaves $script:NtRoot
        if ($was) { Write-Line "KAYIT en yeni kayitlar $was tarafindaydi, ikisi de guncellendi" }
    } catch { Write-Line "KAYIT esitlenemedi: $($_.Exception.Message)" }

    # Türkçe yama: Port'taki gibi önce güncellemesine bakılır, sonra motorun aradığı yere konur (ya da oradan kalkar).
    try {
        $tr = [string]$opt['trPatch'] -eq '1'
        if ($tr) { & (Join-Path $PSScriptRoot 'tr-guncelle.ps1') -Bin $PSScriptRoot -GameDir $gameDir }
        $was = Set-NativeTurkish $tr
        if ($tr -or $was -ne 'kapali') { Write-Line "TR-YAMA $was" }
    } catch { Write-Line "TR-YAMA hata: $($_.Exception.Message)" }

    # NVIDIA sürücüsündeki oyun profili (tequila.exe adına). 2: yönetici izni ister; oyun onsuz da çalışır.
    $gpu = ''; try { $gpu = (@(Get-CimInstance Win32_VideoController -ErrorAction Stop) | ForEach-Object { $_.Name }) -join ', ' } catch { }
    if ($gpu -match 'NVIDIA') { $n = Invoke-Engine @('nvprofile') '' 20; Write-Line "NVPROFILE $n" }

    Clear-NativeScreen
    if ($Screen) { [void](New-Item -ItemType Directory -Force $script:NtEmbed); $env:TEQUILA_NATIVE_EMBED_DIR = $script:NtEmbed }
    if ([string]$opt['achievements'] -eq '1') { try { if (Import-PortAchievements) { Write-Line "BASARIM Port'un listesi alindi" } } catch { Write-Line "BASARIM alinamadi: $($_.Exception.Message)" } }
    # Oyun açılınca yanında çalışacaklar (ayrıntılı günlükler, oyuncunun kendi trainer'ı) için bekleyen yardımcı.
    if ([string]$opt['detailedLogs'] -eq '1' -or [string]$opt['ownTrainer'] -eq '1') {
        try {
            Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $PSScriptRoot 'native-yaninda.ps1') + '"'), '-PackageRoot', ('"' + $script:NtRoot + '"'), '-StarterPid', $PID) | Out-Null
        } catch { Write-Line "YARDIMCI baslatilamadi: $($_.Exception.Message)" }
    }
    $code = Invoke-Engine $arguments
    Clear-NativeScreen
    try { $s = Add-NativeSession; if ($s) { Write-Line "OTURUM $($s.minutes) dk, ortanca $($s.fps_p50) FPS, 500 ms ustu $($s.long_500ms)" } } catch { Write-Line "OTURUM yazilamadi: $($_.Exception.Message)" }
    Write-Line "EXIT $code"
    exit $code
} catch {
    Write-Line "Error: $($_.Exception.Message)"
    if (-not $Show) { Write-Line 'EXIT 1' }
    exit 1
}
