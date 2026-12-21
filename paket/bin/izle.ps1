# Detailed logs while the game runs (options.ini detailed_logs = 1; launch.ps1 starts this hidden).
# One file per subject in logs\izleme\<start time>\, one line a second, until the game exits:
#   sistem.csv     free RAM, standby/modified lists, commit, page-file use, pages read from disk (hard faults),
#                  disk read/write and queue, CPU total / busiest core / clock
#   oyun.csv       the game: resident and private memory, CPU, disk reads/writes, page faults, threads
#   gpu.csv        nvidia-smi: load, VRAM, clocks, temperature, power, throttle reasons (NVIDIA only)
#   programlar.csv every 5 s the other programs using the most CPU and RAM
# After the exit: motor\<module>.log (the engine's log split by where each line comes from),
# takilmalar.csv (every frame over 100 ms) and rapor.txt (each hitch next to what the PC was doing then).
# Reads counters only; idle priority, so it never competes with the game.
# -Analyze <folder>: only the after-the-game step again, for a folder already written.
param([Parameter(Mandatory)][string]$PackageRoot, [int]$GamePid = 0, [string]$Analyze = '')
$ErrorActionPreference = 'Stop'
try { [System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = 'Idle' } catch { }
$inv = [Globalization.CultureInfo]::InvariantCulture
$dir = if ($Analyze) { $Analyze } else { Join-Path $PackageRoot ('logs\izleme\' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force $dir | Out-Null
if (-not $Analyze) {
function New-Counter([string]$Cat, [string]$Name, [string]$Inst = '') {
    try { $c = New-Object System.Diagnostics.PerformanceCounter($Cat, $Name, $Inst, $true); $null = $c.NextValue(); $c } catch { $null }
}
function Read-Counter($C) { if ($C) { try { return $C.NextValue() } catch { } } 0 }
function F([double]$V, [int]$D = 0) { [Math]::Round($V, $D).ToString($inv) }

$game = Get-Process -Id $GamePid -ErrorAction SilentlyContinue
if (-not $game) { exit }
$gameInst = $game.ProcessName
$cnt = @{
    free = New-Counter 'Memory' 'Available MBytes'
    standby = New-Counter 'Memory' 'Standby Cache Normal Priority Bytes'
    standbyCore = New-Counter 'Memory' 'Standby Cache Core Bytes'
    standbyRes = New-Counter 'Memory' 'Standby Cache Reserve Bytes'
    modified = New-Counter 'Memory' 'Modified Page List Bytes'
    commit = New-Counter 'Memory' '% Committed Bytes In Use'
    pagesIn = New-Counter 'Memory' 'Pages Input/sec'
    pagesOut = New-Counter 'Memory' 'Pages Output/sec'
    faults = New-Counter 'Memory' 'Page Faults/sec'
    pf = New-Counter 'Paging File' '% Usage' '_Total'
    dRead = New-Counter 'PhysicalDisk' 'Disk Read Bytes/sec' '_Total'
    dWrite = New-Counter 'PhysicalDisk' 'Disk Write Bytes/sec' '_Total'
    dQueue = New-Counter 'PhysicalDisk' 'Current Disk Queue Length' '_Total'
    dBusy = New-Counter 'PhysicalDisk' '% Idle Time' '_Total'
    cpu = New-Counter 'Processor Information' '% Processor Time' '_Total'
    clock = New-Counter 'Processor Information' '% Processor Performance' '_Total'
    gCpu = New-Counter 'Process' '% Processor Time' $gameInst
    gRead = New-Counter 'Process' 'IO Read Bytes/sec' $gameInst
    gWrite = New-Counter 'Process' 'IO Write Bytes/sec' $gameInst
    gFaults = New-Counter 'Process' 'Page Faults/sec' $gameInst
}
$cores = @()
foreach ($i in 0..([Environment]::ProcessorCount - 1)) { $c = New-Counter 'Processor' '% Processor Time' "$i"; if ($c) { $cores += $c } }
$ncpu = [Environment]::ProcessorCount

$sysCsv = Join-Path $dir 'sistem.csv'; $gameCsv = Join-Path $dir 'oyun.csv'; $progCsv = Join-Path $dir 'programlar.csv'
'utc,yerel,bos_ram_mb,bekleme_listesi_mb,degismis_liste_mb,commit_yuzde,sayfa_dosyasi_yuzde,diskten_okunan_sayfa_sn,diske_yazilan_sayfa_sn,sayfa_hatasi_sn,disk_okuma_mb_sn,disk_yazma_mb_sn,disk_kuyruk,disk_mesgul_yuzde,cpu_yuzde,en_yogun_cekirdek_yuzde,cpu_saat_yuzde' | Set-Content $sysCsv -Encoding UTF8
'utc,yerel,ram_mb,ozel_bellek_mb,cpu_yuzde,disk_okuma_mb_sn,disk_yazma_mb_sn,sayfa_hatasi_sn,is_parcacigi,tutamac' | Set-Content $gameCsv -Encoding UTF8
'utc,yerel,tur,sira,program,cpu_yuzde,ram_mb' | Set-Content $progCsv -Encoding UTF8

# GPU: nvidia-smi's own once-a-second loop, one process for the whole run.
$smi = Get-Command nvidia-smi -ErrorAction SilentlyContinue
$smiProc = $null
if ($smi) {
    try {
        $smiProc = Start-Process -FilePath $smi.Source -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $dir 'gpu.csv') -ArgumentList @(
            '--query-gpu=timestamp,utilization.gpu,utilization.memory,memory.used,memory.total,clocks.gr,clocks.mem,temperature.gpu,power.draw,clocks_throttle_reasons.active,pstate',
            '--format=csv', '-l', '1')
        try { $smiProc.PriorityClass = 'Idle' } catch { }
    } catch { }
}

$prevCpu = @{}; $tick = 0
$MB = 1MB
while ($true) {
    Start-Sleep -Milliseconds 1000
    $g = Get-Process -Id $GamePid -ErrorAction SilentlyContinue
    if (-not $g -or $g.HasExited) { break }
    $u = [DateTime]::UtcNow.ToString('HH:mm:ss'); $l = (Get-Date).ToString('HH:mm:ss')
    $busiestCore = 0; foreach ($c in $cores) { $v = Read-Counter $c; if ($v -gt $busiestCore) { $busiestCore = $v } }
    $standby = (Read-Counter $cnt.standby) + (Read-Counter $cnt.standbyCore) + (Read-Counter $cnt.standbyRes)
    $line = @($u, $l, (F (Read-Counter $cnt.free)), (F ($standby / $MB)), (F ((Read-Counter $cnt.modified) / $MB)),
        (F (Read-Counter $cnt.commit) 1), (F (Read-Counter $cnt.pf) 1), (F (Read-Counter $cnt.pagesIn)), (F (Read-Counter $cnt.pagesOut)),
        (F (Read-Counter $cnt.faults)), (F ((Read-Counter $cnt.dRead) / $MB) 1), (F ((Read-Counter $cnt.dWrite) / $MB) 1),
        (F (Read-Counter $cnt.dQueue)), (F (100 - (Read-Counter $cnt.dBusy))), (F (Read-Counter $cnt.cpu)), (F $busiestCore), (F (Read-Counter $cnt.clock))) -join ','
    Add-Content -LiteralPath $sysCsv -Value $line
    $gl = @($u, $l, (F ($g.WorkingSet64 / $MB)), (F ($g.PrivateMemorySize64 / $MB)), (F ((Read-Counter $cnt.gCpu) / $ncpu)),
        (F ((Read-Counter $cnt.gRead) / $MB) 1), (F ((Read-Counter $cnt.gWrite) / $MB) 1), (F (Read-Counter $cnt.gFaults)), $g.Threads.Count, $g.HandleCount) -join ','
    Add-Content -LiteralPath $gameCsv -Value $gl
    $tick++
    if ($tick % 5 -eq 0) {
        $now = @{}; $rows = @()
        foreach ($p in Get-Process) {
            if ($p.Id -eq $GamePid -or $p.Id -eq 0 -or $p.Id -eq 4) { continue }
            $t = 0.0; try { $t = $p.TotalProcessorTime.TotalMilliseconds } catch { continue }
            $now[$p.Id] = $t
            $d = if ($prevCpu.ContainsKey($p.Id)) { $t - $prevCpu[$p.Id] } else { 0 }
            $rows += [pscustomobject]@{ Name = $p.ProcessName; Cpu = $d / 50.0 / $ncpu; Ram = $p.WorkingSet64 / $MB }
        }
        $prevCpu = $now
        $out = @()
        $i = 1; foreach ($r in ($rows | Sort-Object Cpu -Descending | Select-Object -First 5)) { $out += "$u,$l,cpu,$i,$($r.Name),$(F $r.Cpu 1),$(F $r.Ram)"; $i++ }
        $i = 1; foreach ($r in ($rows | Sort-Object Ram -Descending | Select-Object -First 5)) { $out += "$u,$l,ram,$i,$($r.Name),$(F $r.Cpu 1),$(F $r.Ram)"; $i++ }
        Add-Content -LiteralPath $progCsv -Value $out
    }
}
if ($smiProc) { try { Stop-Process -Id $smiProc.Id -Force } catch { } }
}

# ---- after the game: split the engine log, list the hitches, line each up with the PC's state ----
# launch.ps1 appends play.log.err to play.log and deletes it: wait for that, then read play.log.
$logs = Join-Path $PackageRoot 'logs'
$src = Join-Path $logs 'play.log'
if (-not $Analyze) { foreach ($i in 1..60) { Start-Sleep -Seconds 2; if (-not (Test-Path -LiteralPath "$src.err")) { break } }; Start-Sleep -Seconds 2 }
if (Test-Path -LiteralPath "$src.err") { $src = "$src.err" }
if (-not (Test-Path -LiteralPath $src)) { exit }
try {
$motor = Join-Path $dir 'motor'; New-Item -ItemType Directory -Force $motor | Out-Null
$groups = @{}; $hitches = New-Object System.Collections.Generic.List[string]
foreach ($ln in [IO.File]::ReadLines($src)) {
    $m = [regex]::Match($ln, '^\S+Z\s+(TRACE|DEBUG|INFO|WARN|ERROR)\s+([A-Za-z0-9_:]+)')
    $key = if ($m.Success) { ((@($m.Groups[2].Value.TrimEnd(':') -split '::') | Select-Object -First 2) -join '-') -replace '[^A-Za-z0-9_-]', '' } else { 'diger' }
    if (-not $groups.ContainsKey($key)) { $groups[$key] = New-Object System.Collections.Generic.List[string] }
    $groups[$key].Add($ln)
    if ($ln -match 'hitch: frame interval' -and $ln -match 'dt_ms=([0-9.]+)') {
        $t = [regex]::Match($ln, 'T(\d\d:\d\d:\d\d)').Groups[1].Value
        $hitches.Add("$t,$($Matches[1])")
    }
}
foreach ($k in $groups.Keys) { [IO.File]::WriteAllLines((Join-Path $motor "$k.log"), $groups[$k]) }
$hitchCsv = Join-Path $dir 'takilmalar.csv'
@('utc,sure_ms') + $hitches | Set-Content $hitchCsv -Encoding UTF8

$sysCsv = Join-Path $dir 'sistem.csv'; $gameCsv = Join-Path $dir 'oyun.csv'
$sys = @{}; foreach ($r in Import-Csv $sysCsv) { $sys[$r.utc] = $r }
$gam = @{}; foreach ($r in Import-Csv $gameCsv) { $gam[$r.utc] = $r }
$rep = New-Object System.Collections.Generic.List[string]
$rep.Add("Takilmalar ve o saniyede PC (UTC saat; sistem.csv / oyun.csv ayni saniye)")
$rep.Add('')
$counts = @{ diskten = 0; ram = 0; cpu = 0; disk = 0; bilinmiyor = 0 }
foreach ($h in $hitches) {
    $t, $ms = $h -split ','
    if ([double]::Parse($ms, $inv) -lt 150) { continue }
    $ts = [TimeSpan]::Parse($t)
    $s = $null; $o = $null
    foreach ($d in 0, 1, -1, 2) { $k = ($ts + [TimeSpan]::FromSeconds($d)).ToString('hh\:mm\:ss'); if (-not $s -and $sys[$k]) { $s = $sys[$k]; $o = $gam[$k] } }
    if (-not $s) { $rep.Add("$t  $ms ms  (o saniyenin olcumu yok)"); continue }
    $why = @()
    if ([double]$s.diskten_okunan_sayfa_sn -ge 500) { $why += "RAM'den diske atilmis bellek geri okunuyor ($($s.diskten_okunan_sayfa_sn) sayfa/sn)"; $counts.diskten++ }
    if ([double]$s.bos_ram_mb -lt 400) { $why += "bos RAM $($s.bos_ram_mb) MB"; $counts.ram++ }
    if ([double]$s.en_yogun_cekirdek_yuzde -ge 98 -or [double]$s.cpu_yuzde -ge 95) { $why += "islemci dolu (toplam %$($s.cpu_yuzde), en yogun cekirdek %$($s.en_yogun_cekirdek_yuzde))"; $counts.cpu++ }
    if ([double]$s.disk_kuyruk -ge 4 -or [double]$s.disk_mesgul_yuzde -ge 90) { $why += "disk mesgul (kuyruk $($s.disk_kuyruk), %$($s.disk_mesgul_yuzde))"; $counts.disk++ }
    if (-not $why) { $why += 'PC tarafinda belirgin bir sey yok (motorun kendi isi olabilir)'; $counts.bilinmiyor++ }
    $g = if ($o) { "oyun RAM $($o.ram_mb) MB, oyun CPU %$($o.cpu_yuzde), oyun disk okuma $($o.disk_okuma_mb_sn) MB/sn" } else { '' }
    $rep.Add("$t  $ms ms  -> $($why -join '; ')  | $g")
}
$rep.Insert(1, "Ozet: diskten geri okuma $($counts.diskten), az bos RAM $($counts.ram), islemci $($counts.cpu), disk $($counts.disk), belirsiz $($counts.bilinmiyor)")
[IO.File]::WriteAllLines((Join-Path $dir 'rapor.txt'), $rep)
} catch { Set-Content -LiteralPath (Join-Path $dir 'hata.txt') -Value "$($_.Exception.Message)`n$($_.ScriptStackTrace)" }
