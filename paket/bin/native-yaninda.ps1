# native-baslat.ps1 başlatır (gizli): oyunun kendisi açılana kadar bekler, sonra yanında çalışacakları açar.
#   detailedLogs   izle.ps1: saniyede bir RAM, disk, işlemci, ekran kartı (logs\native\izleme)
#   ownTrainer     trainer-calistir.ps1: oyuncunun trainer.ini'de seçtiği enjektör (logs\trainer.log)
param([Parameter(Mandatory)][string]$PackageRoot, [int]$StarterPid = 0)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'native.ps1')
Initialize-NativePaths $PackageRoot
Read-NativeDefs
try {
    # Motor önce shader hazırlar; ilk seferde bu uzun sürebilir. Başlatan kapanırsa oyun da açılmayacaktır.
    while ((Get-NativeRunning) -ne 'game') {
        if (-not (Get-Process -Id $StarterPid -ErrorAction SilentlyContinue)) { return }
        Start-Sleep -Seconds 3
    }
    $opt = Read-NativeOptions $script:NtOptPath
    $side = { param([string]$Script, [string[]]$More)
        Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $PSScriptRoot $Script) + '"'), '-PackageRoot', ('"' + $script:NtRoot + '"'), '-GamePid', $script:NtGamePid) + $More) | Out-Null }
    if ([string]$opt['detailedLogs'] -eq '1') { & $side 'izle.ps1' @('-EngineLog', ('"' + (Join-Path $script:NtLogs 'tequila-native.log') + '"'), '-OutRoot', ('"' + (Join-Path $script:NtLogs 'izleme') + '"')) }
    if ([string]$opt['ownTrainer'] -eq '1') { & $side 'trainer-calistir.ps1' @('-GameName', 'tequila.exe') }
} catch {
    [IO.File]::AppendAllText((Join-Path $script:NtLogs 'yaninda.log'), "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')  $($_.Exception.Message)`r`n")
}
