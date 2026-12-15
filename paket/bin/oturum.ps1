# Play sessions and the frame-rate estimate. ASCII only: dot-sourced by launch.ps1 (after the game
# ends) and by launcher.ps1 (at its start, and for its estimate).
#
# logs\play.log is written anew at each launch, so a summary of each one is kept in
# logs\oturumlar.csv: when it began and ended, the console, the picture settings it ran with, and the
# frame rate measured in play (the program logs one line every 5 seconds; lines with fewer than 1500
# draws are menus and loading and are left out). The launcher shows the play time from it and bases
# its frame-rate estimate on what this PC measured.

$script:SessionInv = [Globalization.CultureInfo]::InvariantCulture
$script:SessionColumns = @('start', 'end', 'minutes', 'console', 'output', 'render', 'upscaler', 'upscaler_mode',
    'frame_generation', 'frame_generator', 'frame_rate', 'quality', 'samples', 'fps_p10', 'fps_p50', 'fps_p90',
    'frame_ms', 'frame_ms_p90', 'gpu_ms', 'gpu_ms_p90', 'ended', 'exit', 'gpu', 'cpu', 'threads')

function ConvertTo-SessionNumber($Value) {
    $d = 0.0
    if ($null -ne $Value -and [double]::TryParse([string]$Value, [Globalization.NumberStyles]::Float, $script:SessionInv, [ref]$d)) { return $d }
    return 0.0
}

function Format-SessionNumber([double]$Value) { return $Value.ToString('0.###', $script:SessionInv) }

function Get-SessionQuantile([double[]]$Sorted, [double]$P) {
    if (-not $Sorted -or $Sorted.Count -eq 0) { return 0.0 }
    return $Sorted[[int][math]::Floor($P * ($Sorted.Count - 1))]
}

# How much the GPU's work grows with the quality settings (1 = all medium or the title's own). Rough
# weights; the frame rate itself comes from what was measured.
$script:QualityWeights = @{
    directional_shadow_quality = @(0.94, 1.0, 1.07, 1.14)
    local_shadow_quality = @(0.96, 1.0, 1.05, 1.10)
    global_illumination_quality = @(0.93, 1.0, 1.08, 1.16)
    reflection_quality = @(0.96, 1.0, 1.05, 1.10)
    volumetrics_quality = @(0.95, 1.0, 1.06, 1.12)
    particle_quality = @(0.98, 1.0, 1.02, 1.05)
    water_quality = @(0.98, 1.0, 1.03, 1.06)
    mirror_quality = @(0.99, 1.0, 1.02, 1.04)
    rt_directional_shadows = @(0.97, 1.0, 1.05, 1.10)
}
function Get-QualityIndex($Settings) {
    $q = 1.0
    foreach ($k in $script:QualityWeights.Keys) {
        $v = [string]$Settings[$k]
        $i = [array]::IndexOf(@('low', 'medium', 'high', 'ultra'), $v)
        if ($i -ge 0) { $q *= $script:QualityWeights[$k][$i] }
    }
    # larp v1.3.0: object_detail_distance (before: lod_scale)
    $lod = ConvertTo-SessionNumber $(if ($Settings['object_detail_distance']) { $Settings['object_detail_distance'] } else { $Settings['lod_scale'] })
    if ($lod -gt 0) { $q *= [math]::Min(1.6, [math]::Max(0.7, 1 + 0.15 * ($lod - 1))) }
    return [math]::Round($q, 4)
}

# Width x height of the picture the title draws before upscaling, as a number of pixels.
function Get-RenderPixels([string]$Output, [string]$Upscaler, [string]$Mode, [string]$Scaling) {
    $w = 1920; $h = 1080
    if ($Output -match '^(\d+)x(\d+)$') { $w = [int]$Matches[1]; $h = [int]$Matches[2] }
    $s = 2.0 / 3.0
    if ($Upscaler -in 'dlss', 'fsr', 'dittosr') {
        $s = switch ($Mode) { 'native' { 1.0 } 'ultra quality' { 0.77 } 'quality' { 0.667 } 'balanced' { 0.58 } 'performance' { 0.5 } 'ultra performance' { 0.333 } default { 0.667 } }
    } elseif ($Scaling -match '^(\d+)/(\d+)$') { $s = [double]$Matches[1] / [double]$Matches[2] }
    return [double]($w * $s) * ($h * $s)
}

# The pictures shown for each frame of the title (1 = no frame generation) and why it is less than
# asked, if it is. $Hw: Rtx40 (RTX 40 or 50), Rtx50, DittoSR (its folder there).
function Get-FrameGenMultiplier($Settings, $Hw) {
    $fg = [string]$Settings['frame_generation']
    $n = 1
    if ($fg -match '^([2-6])x$') { $n = [int]$Matches[1] } else { return @{ N = 1; Note = '' } }
    $up = [string]$Settings['upscaler']
    if ($up -notin 'dlss', 'fsr', 'dittosr') { return @{ N = 1; Note = 'needs-upscaler' } }
    $gen = [string]$Settings['frame_generator']
    $max = 2; $note = ''
    switch ($gen) {
        'mvfg' { $max = 6 }
        'fsr' { $max = 2 }
        'ditto' { if (-not $Hw.DittoSR) { return @{ N = 1; Note = 'no-dittosr' } }; $max = 2 }
        'dlss' {
            # MFG Unlocker (bin\mfg, options.ini mfg_unlocker = 1) opens DLSS frame generation up to 4x on RTX 20/30/40.
            if (-not $Hw.Rtx40 -and -not $Hw.Mfg) { return @{ N = 1; Note = 'no-dlss-fg' } }
            $max = if ($Hw.Rtx50 -or $Hw.Mfg) { 4 } else { 2 }
        }
        default { $max = if ($Hw.Rtx50) { 4 } else { 2 } }
    }
    if ($n -gt $max) { $note = "max-$max"; $n = $max }
    return @{ N = $n; Note = $note }
}

# ---- reading a play.log ------------------------------------------------------------------------------
function Read-PlaySession([string]$LogPath) {
    if (-not (Test-Path -LiteralPath $LogPath)) { return $null }
    $fs = [IO.File]::Open($LogPath, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try { $text = (New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8)).ReadToEnd() } finally { $fs.Close() }
    $text = [regex]::Replace($text, '\x1b\[[0-9;]*m', '')
    $ts = [regex]::Matches($text, '(?m)^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z)')
    if ($ts.Count -lt 2) { return $null }
    $start = [DateTimeOffset]::Parse($ts[0].Groups[1].Value, $script:SessionInv).UtcDateTime
    $end = [DateTimeOffset]::Parse($ts[$ts.Count - 1].Groups[1].Value, $script:SessionInv).UtcDateTime

    $set = @{}
    $m = [regex]::Match($text, '(?m)^settings\s+.*?options set: ([^\r\n]*)')
    if ($m.Success) {
        foreach ($part in ($m.Groups[1].Value -replace '; fixed by the environment: ', ', ') -split ', ') {
            if ($part -match '^\s*([a-z_0-9]+)=(.*?)(\s+\(LARP_[A-Z_]+\))?\s*$') { $set[$Matches[1]] = $Matches[2].Trim() }
        }
    }
    $console = if ($text -match '(?m)^console\s+Xbox Series (X|S)') { $Matches[1] } else { '' }
    $output = if ($text -match '(?m)^resolution\s+the title''s output size this run: (\d+x\d+)') { $Matches[1] } elseif ($set['resolution']) { $set['resolution'] } else { '1920x1080' }
    $render = ''
    $rm = [regex]::Matches($text, 'feature made render=(\d+x\d+)')
    if ($rm.Count -gt 0) { $render = $rm[$rm.Count - 1].Groups[1].Value }
    elseif ($text -match 'max_render=(\d+x\d+)') { $render = $Matches[1] }

    $fps = New-Object 'System.Collections.Generic.List[double]'
    $fms = New-Object 'System.Collections.Generic.List[double]'
    $gms = New-Object 'System.Collections.Generic.List[double]'
    $pat = '(?m)^\S+Z\s+INFO\s+larp_gpu::host:\s+([\d.]+) fps, ([\d.]+) ms/frame \([^\r\n]*?; ([\d.]+) ms on the GPU[^\r\n]*?\), (\d+) draws/frame'
    foreach ($x in [regex]::Matches($text, $pat)) {
        if ([int]$x.Groups[4].Value -lt 1500) { continue }
        $fps.Add((ConvertTo-SessionNumber $x.Groups[1].Value)); $fms.Add((ConvertTo-SessionNumber $x.Groups[2].Value))
        $g = ConvertTo-SessionNumber $x.Groups[3].Value
        if ($g -gt 0) { $gms.Add($g) }
    }
    $f = $fps.ToArray(); [array]::Sort($f)
    $t = $fms.ToArray(); [array]::Sort($t)
    $g = $gms.ToArray(); [array]::Sort($g)
    $upscaler = if ($set['upscaler']) { $set['upscaler'] } else { 'default' }
    return [pscustomobject][ordered]@{
        start = $start.ToString('yyyy-MM-ddTHH:mm:ssZ', $script:SessionInv)
        end = $end.ToString('yyyy-MM-ddTHH:mm:ssZ', $script:SessionInv)
        minutes = Format-SessionNumber ([math]::Round(($end - $start).TotalMinutes, 1))
        console = $console; output = $output; render = $render; upscaler = $upscaler
        upscaler_mode = [string]$set['upscaler_mode']; frame_generation = [string]$set['frame_generation']
        frame_generator = [string]$set['frame_generator']
        frame_rate = $(if ($set['frame_rate']) { $set['frame_rate'] } else { '30' })
        quality = Format-SessionNumber (Get-QualityIndex $set)
        samples = [string]$f.Count
        fps_p10 = Format-SessionNumber (Get-SessionQuantile $f 0.1)
        fps_p50 = Format-SessionNumber (Get-SessionQuantile $f 0.5)
        fps_p90 = Format-SessionNumber (Get-SessionQuantile $f 0.9)
        frame_ms = Format-SessionNumber (Get-SessionQuantile $t 0.5)
        frame_ms_p90 = Format-SessionNumber (Get-SessionQuantile $t 0.9)
        gpu_ms = Format-SessionNumber (Get-SessionQuantile $g 0.5)
        gpu_ms_p90 = Format-SessionNumber (Get-SessionQuantile $g 0.9)
        ended = $(if ($text -match 'lifecycle[^\r\n]*title: ending') { 'normal' } else { 'yarim' })
        exit = ''; gpu = ''; cpu = ''; threads = ''
    }
}

function Get-MainHardware {
    $r = @{ Gpu = ''; Cpu = ''; Threads = '' }
    try {
        $g = @(Get-CimInstance Win32_VideoController -ErrorAction Stop | Where-Object { [string]$_.Name -notmatch 'Basic|Remote|Virtual|Parsec|Meta|Mirage|Indirect' })
        $main = $g | Sort-Object @{ Expression = { if ([string]$_.Name -match 'NVIDIA|GeForce|AMD|Radeon') { 1 } else { 0 } }; Descending = $true } | Select-Object -First 1
        if ($main) { $r.Gpu = [string]$main.Name }
        $c = @(Get-CimInstance Win32_Processor -ErrorAction Stop)
        if ($c.Count) { $r.Cpu = ([string]$c[0].Name).Trim(); $r.Threads = [string](($c | Measure-Object NumberOfLogicalProcessors -Sum).Sum) }
    } catch { }
    return $r
}

# ---- logs\oturumlar.csv -------------------------------------------------------------------------------
function Read-SessionHistory([string]$Root) {
    $p = Join-Path $Root 'logs\oturumlar.csv'
    if (-not (Test-Path -LiteralPath $p)) { return @() }
    try { return @(Import-Csv -LiteralPath $p -Encoding UTF8 | Where-Object { $_.start }) } catch { return @() }
}

# Adds (or replaces, by its start) the session in logs\play.log. -Hardware fills in the GPU and CPU
# (launch.ps1 passes it; the launcher passes what its analysis found). Skips a log it already read.
# launch.ps1 appends the game's stderr (logs\play.log.err, every INFO line: frame rates, frame generation) to
# play.log when the game ends. When its window was closed first that never happens: play.log keeps only the
# summary and the session's frame rates are missing. Put it right here (the game is not running then).
function Complete-PlayLog([string]$Root) {
    $log = Join-Path $Root 'logs\play.log'
    $err = $log + '.err'
    if (-not (Test-Path -LiteralPath $err)) { return $false }
    try {
        $bytes = [IO.File]::ReadAllBytes($err)
        $fs = New-Object IO.FileStream($log, [IO.FileMode]::Append, [IO.FileAccess]::Write, [IO.FileShare]::Read)
        try { $fs.Write($bytes, 0, $bytes.Length) } finally { $fs.Close() }
        Remove-Item -LiteralPath $err
        return $true
    } catch { return $false }
}

function Update-SessionHistory([string]$Root, [string]$ExitCode = '', $Hardware = $null) {
    $logs = Join-Path $Root 'logs'
    $log = Join-Path $logs 'play.log'
    if (-not $ExitCode) { [void](Complete-PlayLog $Root) }
    if (-not (Test-Path -LiteralPath $log)) { return }
    $fi = Get-Item -LiteralPath $log
    $mark = Join-Path $logs 'oturumlar.son'
    $stamp = '{0}|{1}' -f $fi.Length, $fi.LastWriteTimeUtc.Ticks
    if (-not $ExitCode -and (Test-Path -LiteralPath $mark) -and ([IO.File]::ReadAllText($mark).Trim() -eq $stamp)) { return }
    $s = Read-PlaySession $log
    if (-not $s) { return }
    $rows = @(Read-SessionHistory $Root)
    $old = $rows | Where-Object { $_.start -eq $s.start } | Select-Object -First 1
    if ($old) {
        if (-not $ExitCode) { $s.exit = [string]$old.exit }
        if (-not $Hardware) { $s.gpu = [string]$old.gpu; $s.cpu = [string]$old.cpu; $s.threads = [string]$old.threads }
    }
    if ($ExitCode) { $s.exit = $ExitCode }
    if ($Hardware) { $s.gpu = [string]$Hardware.Gpu; $s.cpu = [string]$Hardware.Cpu; $s.threads = [string]$Hardware.Threads }
    $keep = @($rows | Where-Object { $_.start -ne $s.start }) + @($s) | Sort-Object start | Select-Object -Last 2000
    $csv = @($keep | Select-Object -Property $script:SessionColumns | ConvertTo-Csv -NoTypeInformation)
    $tmp = Join-Path $logs 'oturumlar.csv.tmp'
    [IO.File]::WriteAllLines($tmp, [string[]]$csv, (New-Object Text.UTF8Encoding($false)))
    Move-Item -LiteralPath $tmp -Destination (Join-Path $logs 'oturumlar.csv') -Force
    [IO.File]::WriteAllText($mark, $stamp)
}

# ---- frame-rate estimate ------------------------------------------------------------------------------
# Relative time of the emulation's CPU work (Ryzen 5 5500 = 1) and of the GPU's (RTX 3060 = 1): only for a
# PC with no session of its own, or a part changed since the measurement.
function Get-CpuFactor([string]$Name, [int]$Threads) {
    $f = 1.0; $known = $true
    if ($Name -match 'Ryzen\s+(?:\d\s+)?(?:PRO\s+)?(\d)(\d)\d\d\w*') {
        $gen = [int]$Matches[1]; $x3d = ($Name -match 'X3D')
        $f = switch ($gen) { 1 { 1.5 } 2 { 1.45 } 3 { 1.2 } 4 { 1.2 } 5 { if ($x3d) { 0.85 } elseif ($Name -match '5500|5600G|5700G') { 1.0 } else { 0.93 } } 7 { if ($x3d) { 0.65 } else { 0.75 } } 8 { 0.8 } 9 { if ($x3d) { 0.6 } else { 0.7 } } default { 1.0 } }
    } elseif ($Name -match 'Core\(TM\)\s+i\d-(\d{4,5})|Core\s+i\d-(\d{4,5})') {
        $num = if ($Matches[1]) { $Matches[1] } else { $Matches[2] }
        $gen = if ($num.Length -eq 5) { [int]$num.Substring(0, 2) } else { [int]$num.Substring(0, 1) }
        $f = if ($gen -ge 13) { 0.75 } elseif ($gen -eq 12) { 0.82 } elseif ($gen -eq 11) { 1.0 } elseif ($gen -eq 10) { 1.1 } elseif ($gen -ge 8) { 1.2 } else { 1.5 }
    } elseif ($Name -match 'Core.*Ultra') { $f = 0.8 }
    elseif ($Name -match 'Ryzen\s+AI') { $f = 0.8 }
    else { $known = $false }
    if ($Threads -gt 0 -and $Threads -lt 8) { $f *= 1.3 } elseif ($Threads -gt 0 -and $Threads -lt 12) { $f *= 1.1 }
    return @{ F = $f; Known = $known }
}

$script:GpuTable = @(
    @('RTX\s*5090', 0.3), @('RTX\s*5080', 0.4), @('RTX\s*5070\s*Ti', 0.45), @('RTX\s*5070', 0.55), @('RTX\s*5060\s*Ti', 0.75), @('RTX\s*5060', 0.8),
    @('RTX\s*4090', 0.33), @('RTX\s*4080', 0.42), @('RTX\s*4070\s*Ti', 0.55), @('RTX\s*4070', 0.65), @('RTX\s*4060\s*Ti', 0.8), @('RTX\s*4060', 0.9),
    @('RTX\s*3090', 0.55), @('RTX\s*3080', 0.6), @('RTX\s*3070\s*Ti', 0.7), @('RTX\s*3070', 0.75), @('RTX\s*3060\s*Ti', 0.85), @('RTX\s*3060', 1.0), @('RTX\s*3050', 1.45),
    @('RTX\s*2080', 0.85), @('RTX\s*2070', 1.0), @('RTX\s*2060', 1.2), @('GTX\s*1660', 1.6), @('GTX\s*1650', 2.2), @('GTX\s*1080', 1.1), @('GTX\s*1070', 1.35), @('GTX\s*1060', 1.9),
    @('RX\s*9070', 0.5), @('RX\s*9060', 0.8), @('RX\s*79\d\d', 0.45), @('RX\s*78\d\d', 0.6), @('RX\s*77\d\d', 0.7), @('RX\s*76\d\d', 0.95),
    @('RX\s*69\d\d', 0.55), @('RX\s*68\d\d', 0.62), @('RX\s*67\d\d', 0.8), @('RX\s*66\d\d', 0.95), @('RX\s*65\d\d', 1.9),
    @('RX\s*57\d\d', 1.05), @('RX\s*56\d\d', 1.25), @('RX\s*5[89]0', 1.9), @('Arc.*A770', 1.0), @('Arc.*A750', 1.1), @('Arc.*B580', 0.9)
)
function Get-GpuFactor([string]$Name, [double]$VramGB) {
    foreach ($e in $script:GpuTable) { if ($Name -match $e[0]) { return @{ F = [double]$e[1]; Known = $true } } }
    if ($Name -match 'Intel.*(UHD|Iris|Graphics)|Radeon\(TM\) Graphics|Radeon Graphics|Vega \d') { return @{ F = 5.0; Known = $true } }
    $f = if ($VramGB -ge 12) { 0.8 } elseif ($VramGB -ge 8) { 1.0 } elseif ($VramGB -ge 6) { 1.3 } else { 2.0 }
    return @{ F = $f; Known = $false }
}

# What the estimate stands on when this PC has no session: one measured on an RTX 3060 / Ryzen 5 5500
# (WERFESR's PC, 2026-12-06, two hours in the city, Series S, DLSS performance, FSR 2x).
$script:ReferenceSession = [pscustomobject]@{
    start = '2026-12-06T21:25:33Z'; minutes = '124.8'; console = 'S'; output = '1920x1080'; render = '960x544'
    upscaler = 'dlss'; upscaler_mode = 'performance'; frame_generation = '2x'; frame_generator = 'fsr'; frame_rate = '60'
    quality = '0.941'; samples = '912'; fps_p10 = '13.6'; fps_p50 = '18.1'; fps_p90 = '24.3'; frame_ms = '55.1'; frame_ms_p90 = '73.4'
    gpu_ms = '6.7'; gpu_ms_p90 = '20.1'; gpu = 'NVIDIA GeForce RTX 3060'; cpu = 'AMD Ryzen 5 5500'; threads = '12'; reference = $true
}

function Get-SessionSignature($Row) {
    $v = foreach ($x in @($Row.console, $Row.output, $Row.upscaler, $Row.upscaler_mode, $Row.frame_generation, $Row.frame_generator, $Row.frame_rate, $Row.quality)) {
        if ([string]::IsNullOrEmpty([string]$x)) { 'default' } else { [string]$x }
    }
    return ($v -join '|')
}

# $Settings: the picture settings as they would be (settings.ini, unsaved changes too); $Cap: the frame-rate
# cap (options.ini frame_rate); $Console: X or S; $Hw: Gpu, Cpu, Threads, VramGB, Rtx40, Rtx50, DittoSR,
# Hz (0 = not known; $null fields = this PC not analysed yet); $History: logs\oturumlar.csv rows.
function Get-FpsEstimate($Settings, [string]$Cap, [string]$Console, $Hw, $History) {
    $out = [string]$Settings['resolution']; if ($out -notmatch '^\d+x\d+$') { $out = '1920x1080' }
    $up = [string]$Settings['upscaler']; if (-not $up) { $up = 'default' }
    $mode = [string]$Settings['upscaler_mode']
    $px = Get-RenderPixels $out $up $mode ([string]$Settings['scaling_mode'])
    $q = Get-QualityIndex $Settings
    $fg = Get-FrameGenMultiplier $Settings $Hw
    $capN = ConvertTo-SessionNumber $Cap; if ($capN -le 0) { $capN = 60 }
    $target = [pscustomobject]@{ console = $Console; output = $out; upscaler = $up; upscaler_mode = $mode
        frame_generation = [string]$Settings['frame_generation']; frame_generator = [string]$Settings['frame_generator']
        frame_rate = [string][int]$capN; quality = Format-SessionNumber $q }

    # The base: a session of this PC with at least 2 minutes of play; the same settings, else the same
    # console, else any; the newest first. None: the reference session.
    $rows = @($History | Where-Object { (ConvertTo-SessionNumber $_.samples) -ge 24 -and (ConvertTo-SessionNumber $_.fps_p50) -gt 0 })
    if ($Hw -and $Hw.Gpu) { $same = @($rows | Where-Object { -not $_.gpu -or $_.gpu -eq $Hw.Gpu }); if ($same.Count) { $rows = $same } }
    $sig = Get-SessionSignature $target
    $base = $rows | Where-Object { (Get-SessionSignature $_) -eq $sig } | Sort-Object start | Select-Object -Last 1
    $basis = 'measured'
    if (-not $base) { $base = $rows | Where-Object { $_.console -eq $Console } | Sort-Object start | Select-Object -Last 1; $basis = 'scaled' }
    if (-not $base) { $base = $rows | Sort-Object start | Select-Object -Last 1; $basis = 'scaled' }
    if (-not $base) { $base = $script:ReferenceSession; $basis = 'reference' }

    # Hardware: the base's against this PC's (only when both are known).
    $cf = 1.0; $gf = 1.0; $hwKnown = $true
    $bGpu = [string]$base.gpu; $bCpu = [string]$base.cpu
    if ($Hw -and $Hw.Gpu -and $bGpu -and $Hw.Gpu -ne $bGpu) {
        $a = Get-GpuFactor $Hw.Gpu ([double]$Hw.VramGB); $b = Get-GpuFactor $bGpu 0
        $gf = $a.F / $b.F; if (-not $a.Known) { $hwKnown = $false }
    }
    if ($Hw -and $Hw.Cpu -and $bCpu -and $Hw.Cpu -ne $bCpu) {
        $a = Get-CpuFactor $Hw.Cpu ([int](ConvertTo-SessionNumber $Hw.Threads)); $b = Get-CpuFactor $bCpu ([int](ConvertTo-SessionNumber $base.threads))
        $cf = $a.F / $b.F; if (-not $a.Known) { $hwKnown = $false }
    }
    if ($basis -eq 'reference' -and -not ($Hw -and $Hw.Gpu)) { $hwKnown = $false }
    # Series X against S (no measurement of both): the title does more on X.
    $cc = 1.0; $gc = 1.0
    if ($base.console -and $Console -and $base.console -ne $Console) {
        if ($Console -eq 'X') { $cc = 1.1; $gc = 1.3 } else { $cc = 1 / 1.1; $gc = 1 / 1.3 }
    }
    $bPx = 0.0
    if ([string]$base.render -match '^(\d+)x(\d+)$') { $bPx = [double]$Matches[1] * [double]$Matches[2] }
    else { $bPx = Get-RenderPixels ([string]$base.output) ([string]$base.upscaler) ([string]$base.upscaler_mode) '' }
    $bQ = ConvertTo-SessionNumber $base.quality; if ($bQ -le 0) { $bQ = 1 }
    $bFg = (Get-FrameGenMultiplier @{ frame_generation = $base.frame_generation; upscaler = $base.upscaler; frame_generator = $base.frame_generator } @{ Rtx40 = $true; Rtx50 = $true; DittoSR = $true }).N
    $outPx = 2073600.0; if ($out -match '^(\d+)x(\d+)$') { $outPx = [double]$Matches[1] * [double]$Matches[2] }
    $bOutPx = 2073600.0; if ([string]$base.output -match '^(\d+)x(\d+)$') { $bOutPx = [double]$Matches[1] * [double]$Matches[2] }
    # Frame generation's own GPU work: about 0.6 ms a generated picture at 1080p.
    $fgCost = 0.6 * ($fg.N - 1) * $outPx / 2073600.0 - 0.6 * ($bFg - 1) * $bOutPx / 2073600.0
    $pxRatio = [math]::Pow([math]::Max(0.05, $px / [math]::Max(1.0, $bPx)), 0.9)
    $qRatio = $q / $bQ

    # A frame takes the longer of the CPU's part (the emulation) and the GPU's: in the middle of play
    # (median) and in its heaviest tenth.
    $kOf = {
        param([double]$T, [double]$G)
        if ($T -le 0) { return 1.0 }
        if ($G -le 0) { $G = $T * 0.3 }
        $C = if ($G -lt 0.75 * $T) { $T } else { 0.7 * $T }
        # More detail draws more too: a little more CPU work (at most a fifth).
        $C2 = $C * $cf * $cc * [math]::Min(1.2, [math]::Max(0.9, 1 + 0.12 * ($qRatio - 1)))
        $G2 = [math]::Max(0.1, $G * $gf * $gc * $pxRatio * $qRatio + $fgCost)
        return @{ K = $T / [math]::Max($C2, $G2); Gpu = ($G2 -gt $C2) }
    }
    $mid = & $kOf (ConvertTo-SessionNumber $base.frame_ms) (ConvertTo-SessionNumber $base.gpu_ms)
    $heavy = & $kOf (ConvertTo-SessionNumber $base.frame_ms_p90) (ConvertTo-SessionNumber $base.gpu_ms_p90)
    $bCap = ConvertTo-SessionNumber $base.frame_rate; if ($bCap -le 0) { $bCap = 60 }
    $lo = [math]::Min($capN, (ConvertTo-SessionNumber $base.fps_p10) * $heavy.K)
    $md = [math]::Min($capN, (ConvertTo-SessionNumber $base.fps_p50) * $mid.K)
    $hi = [math]::Min($capN, (ConvertTo-SessionNumber $base.fps_p90) * $mid.K)
    $lo = [math]::Min($lo, $md); $hi = [math]::Max($hi, $md)
    return [pscustomobject]@{
        TitleLo = $lo; TitleMid = $md; TitleHi = $hi
        ShowLo = $lo * $fg.N; ShowMid = $md * $fg.N; ShowHi = $hi * $fg.N
        FgN = $fg.N; FgNote = $fg.Note; Cap = $capN; CapBound = ($hi -ge $capN - 0.5)
        GpuBound = [bool]$mid.Gpu; GpuBoundHeavy = [bool]$heavy.Gpu; Basis = $basis; HwKnown = $hwKnown; Base = $base
        Hz = $(if ($Hw -and $Hw.Hz) { [int]$Hw.Hz } else { 0 })
    }
}

# Play time from the sessions: all of them, the last 7 days, the last one.
function Get-PlaytimeSummary($History, [DateTime]$NowUtc) {
    $rows = @($History | Where-Object { $_.start })
    $total = 0.0; $week = 0.0; $today = 0.0
    $todayLocal = $NowUtc.ToLocalTime().Date
    foreach ($r in $rows) {
        $m = ConvertTo-SessionNumber $r.minutes
        $total += $m
        $s = [DateTimeOffset]::Parse($r.start, $script:SessionInv).UtcDateTime
        if (($NowUtc - $s).TotalDays -le 7) { $week += $m }
        if ($s.ToLocalTime().Date -eq $todayLocal) { $today += $m }
    }
    $last = $rows | Sort-Object start | Select-Object -Last 1
    $first = $rows | Sort-Object start | Select-Object -First 1
    return [pscustomobject]@{ Count = $rows.Count; TotalMin = $total; WeekMin = $week; TodayMin = $today; Last = $last; First = $first }
}
