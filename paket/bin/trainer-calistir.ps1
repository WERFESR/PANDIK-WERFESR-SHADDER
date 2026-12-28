# Started (hidden) by launch.ps1 right after the game: waits the delay of trainer.ini while the game runs, then
# starts the player's injector. Writes what it did to logs\trainer.log. Never in the way of the game.
param([string]$PackageRoot, [int]$GamePid, [string]$GameName = 'GTA6.exe')
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'trainer.ps1')
$log = Join-Path $PackageRoot 'logs\trainer.log'
function Write-TrainerLog([string]$Text) {
    try { [IO.File]::AppendAllText($log, ('{0}  {1}{2}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Text, [Environment]::NewLine), [Text.Encoding]::UTF8) } catch { }
}
try {
    $c = Read-TrainerConfig $PackageRoot
    if ($c['enabled'] -ne '1') { return }
    $bad = @(Test-TrainerConfig $c)
    if ($bad.Count) { Write-TrainerLog ('baslatilmadi: ' + ($bad -join ' ')); return }
    $delay = [int]$c['delay']
    Write-TrainerLog ("oyun acildi (pid {0}); enjektor {1} sn sonra: {2}" -f $GamePid, $delay, $c['injector'])
    $until = (Get-Date).AddSeconds($delay)
    while ((Get-Date) -lt $until) {
        if (-not (Get-Process -Id $GamePid -ErrorAction SilentlyContinue)) { Write-TrainerLog 'oyun beklerken kapandi; enjektor baslatilmadi'; return }
        Start-Sleep -Seconds 1
    }
    # ProcessStartInfo, not Start-Process: Start-Process reads -FilePath as a wildcard pattern, so a folder
    # name with [ ] in it (as some downloads have) gave "file not found".
    $si = New-Object System.Diagnostics.ProcessStartInfo
    $si.FileName = $c['injector']
    $si.WorkingDirectory = [IO.Path]::GetDirectoryName($c['injector'])
    $si.UseShellExecute = $true
    $args_ = Expand-TrainerArgs $c $GamePid $GameName
    if ($args_) { $si.Arguments = $args_ }
    if ($c['admin'] -eq '1') { $si.Verb = 'runas' }
    $p = [System.Diagnostics.Process]::Start($si)
    Write-TrainerLog ("enjektor baslatildi (pid {0}){1}{2}" -f $p.Id, $(if ($args_) { ', komut satiri: ' + $args_ } else { '' }), $(if ($c['admin'] -eq '1') { ', yonetici' } else { '' }))
} catch {
    Write-TrainerLog ('hata: ' + $_.Exception.Message)
}
