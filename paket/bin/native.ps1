# PANDİK Native: pencereden bağımsız ortak kısım. launcher-native.ps1 (pencere) ve native-baslat.ps1 (oyunu başlatan) kullanır.
#
# Native = oyunun Windows'a çevrilmiş hâli (Tequila 0.7.1'in motoru, bin-native\). Port'tan ayrıdır: ayarları options-native.ini ve
# data-native\, shader'ları cache-native\ (ya da seçilen klasör), günlükleri logs\native\ içindedir. Yalnız oyun kayıtları ortaktır.

function Initialize-NativePaths([string]$Root) {
    $script:NtRoot = $Root
    $script:NtBin = Join-Path $Root 'bin-native'
    $script:NtExe = Join-Path $script:NtBin 'tequila.exe'
    $script:NtFolder = Join-Path $script:NtBin 'native'
    $script:NtGameExe = Join-Path $script:NtFolder 'tequila.exe'
    $script:NtData = Join-Path $Root 'data-native'
    $script:NtSettings = Join-Path $script:NtData '7952987A\settings.ini'
    $script:NtBindings = Join-Path $script:NtData 'bindings.ini'
    $script:NtOptPath = Join-Path $Root 'options-native.ini'
    $script:NtOptDefaultPath = Join-Path $Root 'options-native.varsayilan.ini'
    $script:NtLogs = Join-Path $Root 'logs\native'
    $script:NtEmbed = Join-Path $script:NtLogs 'ekran'
    $script:NtRunLog = Join-Path $script:NtLogs 'baslat.log'
    $script:NtShaderLog = Join-Path $script:NtLogs 'shader.log'
    $script:NtShaderStop = Join-Path $script:NtLogs 'shader-dur.txt'
}

# ---- Ayarlar ---------------------------------------------------------------------------------------------------
function Read-NativeDefs {
    $j = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'native-secenekler.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json
    $script:NtDefs = @($j.options)
    $script:NtPresets = @($j.presets)
    $script:NtInSettings = $j.in_settings
    $script:NtById = @{}
    foreach ($o in $script:NtDefs) { $script:NtById[[string]$o.id] = $o }
}

function Test-NativeOption([string]$Id, [string]$Value) {
    $d = $script:NtById[$Id]
    if (-not $d) { return $false }
    switch ([string]$d.type) {
        'bool' { return ($Value -cin '0', '1') }
        'choice' { foreach ($c in $d.choices) { if ([string]$c[0] -ceq $Value) { return $true } }; return $false }
        'number' {
            if ($Value -eq '') { return $true }
            $n = 0L
            if (-not [long]::TryParse($Value, [Globalization.NumberStyles]::AllowLeadingSign, [Globalization.CultureInfo]::InvariantCulture, [ref]$n)) { return $false }
            return ($n -ge [long]$d.min -and $n -le [long]$d.max)
        }
        'path' {
            if ($Value -eq '') { return $true }
            if ($Value -notmatch '^[A-Za-z]:\\' -or $Value.IndexOfAny([IO.Path]::GetInvalidPathChars()) -ge 0 -or $Value -match '["*?<>|]') { return $false }
            if ($Id -eq 'mfgUnlocker') { return ($Value -like '*.dll') }
            return $true
        }
    }
    return $false
}

# Dosyadaki değerler; olmayan ya da bozuk olan varsayılanıdır.
function Read-NativeOptions([string]$Path) {
    $m = [ordered]@{}
    foreach ($d in $script:NtDefs) { $m[[string]$d.id] = [string]$d.default }
    if (Test-Path -LiteralPath $Path) {
        foreach ($l in [IO.File]::ReadAllLines($Path, [Text.Encoding]::UTF8)) {
            $t = ($l -replace '(^|\s)[;#].*$', '').Trim()
            $i = $t.IndexOf('=')
            if ($i -lt 1) { continue }
            $k = $t.Substring(0, $i).Trim(); $v = $t.Substring($i + 1).Trim()
            if ($m.Contains($k) -and (Test-NativeOption $k $v)) { $m[$k] = $v }
        }
    }
    return $m
}

function Get-NativeCacheDir($Opt) {
    if ([string]$Opt['cache_dir']) { return [string]$Opt['cache_dir'] }
    return (Join-Path $script:NtRoot 'cache-native')
}

function Read-NativeSetting([string]$Key) {
    if (-not (Test-Path -LiteralPath $script:NtSettings)) { return '' }
    foreach ($l in [IO.File]::ReadAllLines($script:NtSettings)) { if ($l -match ('^\s*' + [regex]::Escape($Key) + '\s*=\s*(.*?)\s*$')) { return $Matches[1] } }
    return ''
}

# İşlemci profili -> (iş parçacığı, eşzamansız hesaplama)
function Get-NativeCpu($Opt, $Cpu = $null) {
    $own = @([string]$Opt['subrenderWorkers'], ([string]$Opt['asyncCompute'] -eq '1'))
    $p = [string]$Opt['cpuProfile']
    if ($p -eq 'custom') { return $own }
    if ($p -eq 'safe') { return @('5', $true) }
    if ($p -eq 'x3d') { return @('8', $false) }
    if (-not $Cpu) { try { $Cpu = @(Get-CimInstance Win32_Processor -ErrorAction Stop)[0] } catch { return @('0', $true) } }
    $t = [int]$Cpu.NumberOfLogicalProcessors; $c = [int]$Cpu.NumberOfCores
    if ($p -eq 'auto') {
        if ([string]$Cpu.Name -match 'X3D') { return @('8', $false) }
        # Verimlilik çekirdekli işlemci: iş parçacığı sayısı çekirdeğin ne kendisi ne iki katı; HT'siz Core Ultra'da kendisi.
        if (-not ([string]$Cpu.Name -match 'Intel' -and (($t -ne $c -and $t -ne 2 * $c) -or [string]$Cpu.Name -match 'Ultra'))) { return @('0', $true) }
    }
    if ($t -lt 16) { return @('5', $true) }
    return @('8', $false)
}

# İki sürümün de kullanabildiği dosya (DLSS, FSR, XeSS, Streamline, MFG Unlocker, DLSS INT8): önce bin-native, yoksa Port'unki (bin).
function Get-NativeShared([string]$Relative) {
    $own = Join-Path $script:NtBin $Relative; $port = Join-Path (Join-Path $script:NtRoot 'bin') $Relative
    if (-not (Test-Path -LiteralPath $own) -and (Test-Path -LiteralPath $port)) { return $port }
    return $own
}

# Oyunu başlatan sürece verilecek ortam.
function Get-NativeEnvironment($Opt, [string]$GameDir, $Cpu = $null) {
    $e = [ordered]@{
        LARP_ENGINE = 'native'; LARP_LOG = 'info'; NO_COLOR = '1'; LARP_RT = 'hardware'
        LARP_GAME_DIR = $GameDir; LARP_CACHE_DIR = (Get-NativeCacheDir $Opt); LARP_DATA_DIR = $script:NtData
        LARP_SHADER_REPLACE = (Join-Path $script:NtBin 'shader-replace'); LARP_MNK_BINDINGS = $script:NtBindings
        LARP_LOG_FILE = (Join-Path $script:NtLogs 'tequila.log'); LARP_MENU_LANG = 'tr'
        LARP_DLSS_PATH = (Split-Path -Parent (Get-NativeShared 'dlss\nvngx_dlss.dll')); LARP_FSR_PATH = (Split-Path -Parent (Get-NativeShared 'fsr\amd_fidelityfx_loader_dx12.dll'))
        LARP_XESS_PATH = (Split-Path -Parent (Get-NativeShared 'xess\libxess.dll'))
        LARP_CONSOLE = [string]$Opt['console']
    }
    foreach ($d in $script:NtDefs) {
        if (-not $d.PSObject.Properties['env']) { continue }
        $v = [string]$Opt[[string]$d.id]
        if ($v -eq '') { continue }
        $rule = $null
        if ($d.env.PSObject.Properties[$v]) { $rule = $d.env.PSObject.Properties[$v].Value } elseif ($d.env.PSObject.Properties['*']) { $rule = $d.env.PSObject.Properties['*'].Value }
        if ($rule) { foreach ($p in $rule.PSObject.Properties) { $e[$p.Name] = ([string]$p.Value).Replace('{0}', $v) } }
    }
    if ([string]$Opt['skipIntro'] -eq '1' -and (Read-NativeSetting 'skip_intro') -ne 'all') { $e['LARP_SKIP_INTRO'] = 'on' }
    $owned = @(); if ([string]$Opt['ultimateEdition'] -eq '1') { $owned += '9PN4LLBR8RCH' }; if ([string]$Opt['viceCityPack'] -eq '1') { $owned += '9PLVSSH8849X' }
    if ($owned.Count) { $e['LARP_OWNED'] = $owned -join ',' }
    $cpu2 = Get-NativeCpu $Opt $Cpu
    $e['LARP_SUBRENDER_WORKERS'] = $(if ($cpu2[0] -eq '0') { 'auto' } else { $cpu2[0] })
    if (-not $cpu2[1]) { $e['LARP_ASYNC_COMPUTE'] = '0' }
    if ([string]$Opt['dlssInt8'] -ne 'off') { $e['LARP_DLSS_INT8'] = [string]$Opt['dlssInt8']; $e['LARP_DLSS_INT8_DIR'] = Split-Path -Parent (Get-NativeShared 'dlss-int8\dlssg_sm86.dll') }
    $sl = Split-Path -Parent (Get-NativeShared 'streamline\sl.interposer.dll')
    $hasSl = Test-Path -LiteralPath (Join-Path $sl 'sl.interposer.dll')
    if ($hasSl) { $e['LARP_STREAMLINE_DIR'] = $sl }
    # XeSS kare üretimi MFG Unlocker ile aynı süreçte olamaz.
    $fg = Read-NativeSetting 'frame_generation'
    if ((Read-NativeSetting 'frame_generator') -eq 'xess' -and $fg -match '^([234])x$') { $e['LARP_XESS_FG'] = $Matches[1] }
    elseif ($hasSl -and [string]$Opt['useMfgUnlocker'] -eq '1') {
        $m = [string]$Opt['mfgUnlocker']; if (-not $m) { $m = Get-NativeShared 'mfg\MFGUnlocker.dll' }
        if (Test-Path -LiteralPath $m) { $e['LARP_MFG_UNLOCKER'] = $m }
    }
    return $e
}

function Get-NativeArguments($Opt, [string]$GameExe) {
    $a = @('run', ('"' + $GameExe + '"'), '--execute', '--console', [string]$Opt['console'])
    if ([string]$Opt['streamBudget']) { $a += '--stream-budget', [string]$Opt['streamBudget'] }
    if ([string]$Opt['cardBudget']) { $a += '--card-budget', [string]$Opt['cardBudget'] }
    if ([string]$Opt['skipIntro'] -eq '1') { $a += '--', '-skipToIIS' }
    return $a
}

# Paketteki motor dosyalarından eksik olanlar (yoksa oyun hiç açılmaz).
function Get-NativeMissing {
    return @(@('tequila.exe', 'shader-replace', 'D3D12\D3D12Core.dll', 'SDL3.dll') | Where-Object { -not (Test-Path -LiteralPath (Join-Path $script:NtBin $_)) })
}

# ---- Süreçler --------------------------------------------------------------------------------------------------
# 'game': oyunun kendisi; 'shaders': launcher'ın shader işi; 'behind': son oyundan kalan arka plan derlemesi; '': hiçbiri.
function Get-NativeRunning {
    $was = ''
    try {
        foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='tequila.exe'" -ErrorAction Stop)) {
            if (-not $p.ExecutablePath -or $p.ExecutablePath -ine $script:NtGameExe) { continue }
            # Derleyen yardımcı da oyunun programıdır; onu hazırlayan süreç başlatır ve penceresi olmaz.
            $up = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)" -ErrorAction SilentlyContinue
            if ($up -and [string]$up.CommandLine -match '(?i)tequila\.exe"?\s+(native-|shaders)') { $was = $(if ($Matches[1] -eq 'shaders') { 'shaders' } else { 'behind' }); continue }
            return 'game'
        }
    } catch { }
    return $was
}

# Bu paketin Port'u açık mı (shader hazırlayan ya da şema yazan süreç oyun değildir).
function Test-PortGame {
    $port = Join-Path $script:NtRoot 'bin\GTA6.exe'
    return [bool]@(Get-CimInstance Win32_Process -Filter "Name='GTA6.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.ExecutablePath -ieq $port -and [string]$_.CommandLine -notmatch '^("[^"]*"|\S+)\s+(shaders|schema)\b' }).Count
}

function Test-NativeShaderWork {
    $m = $null
    $there = [Threading.Mutex]::TryOpenExisting('Local\PANDIK-native-shader', [ref]$m)
    if ($m) { $m.Dispose() }
    return ($there -or (Get-NativeRunning) -eq 'shaders')   # (yalnız bakan iş kilidi almaz)
}

# Port açılırken: Native'in arkada süren derlemesi (son oyunundan kalan ya da launcher'ınki) durur; yaptıkları kalır.
function Stop-NativeWork {
    if (Test-NativeShaderWork) { [IO.File]::WriteAllText($script:NtShaderStop, 'dur') }
    if ((Get-NativeRunning) -notin 'shaders', 'behind') { return $false }
    [IO.File]::WriteAllText((Join-Path $script:NtFolder 'preparing.stop'), '')
    for ($i = 0; $i -lt 60 -and (Get-NativeRunning) -in 'shaders', 'behind'; $i++) { Start-Sleep -Milliseconds 500 }
    return $true
}

# ---- Oyun kayıtları: Port ile ortak ------------------------------------------------------------------------------
function Get-SaveTime([string]$Saves) {
    if (-not (Test-Path -LiteralPath $Saves)) { return [datetime]::MinValue }
    $t = [datetime]::MinValue
    foreach ($f in [IO.Directory]::EnumerateFiles($Saves, '*', 'AllDirectories')) { $w = [IO.File]::GetLastWriteTimeUtc($f); if ($w -gt $t) { $t = $w } }
    return $t
}

# Bir klasörü dosyaların tarihleriyle kopyalar.
function Copy-Tree([string]$From, [string]$To) {
    [void][IO.Directory]::CreateDirectory($To)
    foreach ($d in [IO.Directory]::EnumerateDirectories($From, '*', 'AllDirectories')) { [void][IO.Directory]::CreateDirectory((Join-Path $To $d.Substring($From.Length).TrimStart('\'))) }
    $n = 0
    foreach ($f in [IO.Directory]::EnumerateFiles($From, '*', 'AllDirectories')) {
        $t = Join-Path $To $f.Substring($From.Length).TrimStart('\')
        [IO.File]::Copy($f, $t, $true)
        if ((New-Object IO.FileInfo $t).Length -ne (New-Object IO.FileInfo $f).Length) { throw "eksik kopyalandı: $f" }
        [IO.File]::SetLastWriteTimeUtc($t, [IO.File]::GetLastWriteTimeUtc($f)); $n++
    }
    return $n
}

# İki sürümün kayıtlarından en yenisini ikisine de koyar; yerinden kalkan, data\kayit-yedek içine taşınır (son 6 yedek kalır).
# Dönen: 'port' (Port'takiler Native'e geçti), 'native' (tersi), '' (yapılacak bir şey yoktu).
function Sync-NativeSaves([string]$Root) {
    $port = Join-Path $Root 'data\7952987A\saves'; $native = Join-Path $Root 'data-native\7952987A\saves'
    $tp = Get-SaveTime $port; $tn = Get-SaveTime $native
    if ($tp -eq $tn) { return '' }   # (ikisi de yoksa da)
    if ($tp -gt $tn) { $from = $port; $to = $native; $was = 'port'; $old = 'native' } else { $from = $native; $to = $port; $was = 'native'; $old = 'port' }
    $new = $to + '.yeni'
    if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force }
    [void](Copy-Tree $from $new)
    if (Test-Path -LiteralPath $to) {
        $keep = Join-Path $Root 'data\kayit-yedek'
        [void](New-Item -ItemType Directory -Force $keep)
        [IO.Directory]::Move($to, (Join-Path $keep ('{0:yyyyMMdd-HHmmss}-{1}' -f (Get-Date), $old)))
        $all = @(Get-ChildItem -LiteralPath $keep -Directory | Where-Object { $_.Name -match '^\d{8}-\d{6}-(port|native)$' } | Sort-Object Name)
        for ($i = 0; $i -lt $all.Count - 6; $i++) { Remove-Item -LiteralPath $all[$i].FullName -Recurse -Force }
    }
    [IO.Directory]::Move($new, $to)
    return $was
}

# Başlatmadan önce, iki sürümden de çağrılır: Native hiç kurulmamışsa ya da ortaklık kapalıysa bir şey yapmaz.
function Invoke-SharedSaves([string]$Root) {
    if (-not (Test-Path -LiteralPath (Join-Path $Root 'data-native'))) { return '' }
    Initialize-NativePaths $Root
    # Biri açıkken dokunulmaz: açık olan kendi kayıtlarını yazıyor.
    if ((Get-NativeRunning) -eq 'game' -or (Test-PortGame)) { return '' }
    if (-not $script:NtDefs) { Read-NativeDefs }
    if ([string](Read-NativeOptions $script:NtOptPath)['shared_saves'] -ne '1') { return '' }
    return (Sync-NativeSaves $Root)
}

# ---- Motorun ekranı (hazırlama sırasında yazdığı state.json) -------------------------------------------------------
function ConvertTo-NativeTurkish([string]$t) {
    $words = [ordered]@{
        "Converting the game's shaders" = "oyunun shader'ları PC'ye çevriliyor"; 'Building pipelines' = "shader'lar ekran kartı için derleniyor"
        'Getting started' = 'Başlıyor'; 'Reading what is already made' = 'Hazır olanlara bakılıyor'; 'Counting' = 'Sayılıyor'; 'Done' = 'Bitti'
        'The game is starting' = 'Oyun açılıyor'; 'Next: building pipelines. You can leave those for later and play.' = 'Sırada derleme var; onu sonraya bırakıp oynayabilirsin.'
        'Making pipelines. A slow one can take seconds.' = 'Derleniyor; bazıları birkaç saniye sürer.'; 'less than a minute left' = 'bir dakikadan az kaldı'
    }
    foreach ($k in $words.Keys) { $t = $t.Replace($k, $words[$k]) }
    $t = [regex]::Replace($t, 'Step (\d+) of (\d+)', '$1. adım / $2')
    $t = [regex]::Replace($t, '\(([\d:]+) in this step\)', '($1)')
    $t = [regex]::Replace($t, '([\d,]+) of ([\d,]+) pipelines', { param($m) ($m.Groups[1].Value + ' / ' + $m.Groups[2].Value).Replace(',', '.') })
    $t = [regex]::Replace($t, 'about a minute left( in this step)?', 'yaklaşık bir dakika kaldı')
    $t = [regex]::Replace($t, 'about (\d+) min(ute)?s? left( in this step)?', 'yaklaşık $1 dakika kaldı')
    $t = [regex]::Replace($t, 'Still working: no new count for (\d+) s\. Large pipelines take a while\.', 'Çalışıyor: büyük bir shader $1 saniyedir derleniyor.')
    $t = [regex]::Replace($t, '(\d+) %', '%$1')
    return $t
}

function Read-NativeScreen {
    $p = Join-Path $script:NtEmbed 'state.json'
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    try {
        $fs = New-Object IO.FileStream $p, 'Open', 'Read', 'ReadWrite, Delete'
        try { $r = New-Object IO.StreamReader $fs, ([Text.Encoding]::UTF8); return ($r.ReadToEnd() | ConvertFrom-Json) } finally { $fs.Dispose() }
    } catch { return $null }
}

function Send-NativeAction([string]$What) {
    [void](New-Item -ItemType Directory -Force $script:NtEmbed)
    $tmp = Join-Path $script:NtEmbed 'action.tmp'
    [IO.File]::WriteAllText($tmp, $What)
    Move-Item -LiteralPath $tmp -Destination (Join-Path $script:NtEmbed 'action.txt') -Force
}

function Clear-NativeScreen {
    foreach ($n in 'state.json', 'state.tmp', 'action.txt', 'action.tmp') { Remove-Item -LiteralPath (Join-Path $script:NtEmbed $n) -Force -ErrorAction SilentlyContinue }
}

# Motorun bir cümlesi (hata ya da red sebebi) Türkçe; bilinmeyen olduğu gibi kalır.
function Get-NativeReason([string]$t) {
    if ($t -match 'another version of the game') { return 'Oyunun bu sürümü desteklenmiyor. Native yalnız 1.0.2.1 sürümünün exe''siyle çalışır.' }
    if ($t -match 'graphics card|lacks |makes no Direct3D') { return "Ekran kartın Native'in istediklerinin hepsini desteklemiyor ($t). Port sürümü çalışır." }
    if ($t -match 'free|room|disk') { return "Diskte yer yetmiyor: $t" }
    if ($t -match 'game is running') { return 'Oyun zaten açık.' }
    if ($t -match 'by another process') { return "Shader'lar başka bir pencerede hazırlanıyor." }
    return $t
}
