# Kendi trainer'in: the player's own injector (and its DLL), started by the package once the game runs.
# Settings in trainer.ini beside options.ini (the player's file: never in a zip). The launcher's Calisma
# dosyalari page writes it; launch.ps1 starts bin\trainer-calistir.ps1, which waits for the game and starts
# the injector. The package never injects anything itself: it only starts the program the player picked.
#
# Dot-sourced by the launcher and by trainer-calistir.ps1: functions only, no top-level variables.

# trainer.ini: key = value, ; or # starts a comment line. Values are kept as written (paths).
function Get-TrainerDefaults {
    return [ordered]@{ enabled = '0'; injector = ''; dll = ''; args = ''; delay = '90'; admin = '0' }
}

function Read-TrainerConfig([string]$Root) {
    $c = Get-TrainerDefaults
    $p = Join-Path $Root 'trainer.ini'
    if (-not (Test-Path -LiteralPath $p)) { return $c }
    foreach ($line in [IO.File]::ReadAllLines($p)) {
        $t = $line.Trim()
        if (-not $t -or $t.StartsWith(';') -or $t.StartsWith('#')) { continue }
        $i = $t.IndexOf('=')
        if ($i -lt 1) { continue }
        $k = $t.Substring(0, $i).Trim().ToLowerInvariant()
        if ($c.Contains($k)) { $c[$k] = $t.Substring($i + 1).Trim() }
    }
    return $c
}

function Write-TrainerConfig([string]$Root, $Config) {
    $lines = @(
        '; Kendi trainer''in: PANDIK launcher > Calisma dosyalari yazar.',
        '; enabled: 1 oyun acilinca enjektor baslatilir. injector: enjektorun .exe yolu. dll: secilen trainer DLL''i',
        ';   (enjektor komut satirindan aliyorsa args icinde {dll} olarak verilir). args: enjektore verilecek komut',
        ';   satiri; {dll} DLL''in tirnakli yolu, {pid} oyunun islem numarasi, {process} GTA6.exe. delay: oyun acildiktan',
        ';   kac saniye sonra (5-600). admin: 1 enjektor yonetici olarak baslar (Windows onay sorar).'
    )
    foreach ($k in (Get-TrainerDefaults).Keys) { $lines += ('{0} = {1}' -f $k, [string]$Config[$k]) }
    $p = Join-Path $Root 'trainer.ini'
    [IO.File]::WriteAllLines($p, [string[]]$lines, (New-Object Text.UTF8Encoding($false)))
}

# What is wrong with the settings, in Turkish; empty when the injector can be started.
function Test-TrainerConfig($Config) {
    $bad = @()
    $inj = [string]$Config['injector']
    if (-not $inj) { $bad += 'Enjektör seçilmedi.' }
    elseif (-not (Test-Path -LiteralPath $inj -PathType Leaf)) { $bad += ("Enjektör bulunamadı: {0}" -f $inj) }
    elseif ([IO.Path]::GetExtension($inj) -notin '.exe', '.bat', '.cmd') { $bad += 'Enjektör bir .exe (ya da .bat/.cmd) olmalı.' }
    $dll = [string]$Config['dll']
    if ($dll -and -not (Test-Path -LiteralPath $dll -PathType Leaf)) { $bad += ("Trainer DLL'i bulunamadı: {0}" -f $dll) }
    elseif ($dll -and [IO.Path]::GetExtension($dll) -ne '.dll') { $bad += 'Trainer dosyası bir .dll olmalı.' }
    $d = 0
    if (-not [int]::TryParse([string]$Config['delay'], [ref]$d) -or $d -lt 5 -or $d -gt 600) { $bad += 'Bekleme 5 ile 600 saniye arası olmalı.' }
    if ([string]$Config['enabled'] -notin '0', '1') { $bad += 'enabled 0 ya da 1 olmalı.' }
    if ([string]$Config['admin'] -notin '0', '1') { $bad += 'admin 0 ya da 1 olmalı.' }
    return $bad
}

# The injector's command line: {dll} (quoted path), {pid}, {process}.
function Expand-TrainerArgs($Config, [int]$GamePid, [string]$GameName = 'GTA6.exe') {
    $a = [string]$Config['args']
    $dll = [string]$Config['dll']
    $a = $a.Replace('{dll}', ('"' + $dll + '"')).Replace('{pid}', [string]$GamePid).Replace('{process}', $GameName)
    return $a.Trim()
}
