# PANDİK: shader analizi ve hazırlama kartı. Port ve Native launcher'ı aynı dosyayı kullanır.
#
# Oyun shader'larını açılışta ve oynarken kendisi de hazırlar; bu kart onu değiştirmez. Burada olan: ne kadarının hazır olduğunu
# söylemek ve eksikleri oyunu açmadan hazırlamak. Portta işi motorun `shaders` komutu yapar (launch.ps1 -Shaders ile, oyunun
# göreceği ayarların aynısıyla); Native'de kendi hazırlığı (bin\native.ps1).
# launcher.ps1 tarafından çağrılır; onun $script: değişkenlerini kullanır.

$script:ShaderCardXaml = @'
            <TextBlock Text="SHADER'LAR" Style="{StaticResource Sec}" Margin="2,24,0,10"/>
            <Border Style="{StaticResource Card}">
              <StackPanel>
                <Grid>
                  <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                  <Ellipse x:Name="SdDot" Width="10" Height="10" Fill="#71717A" VerticalAlignment="Top" Margin="0,6,14,0"/>
                  <StackPanel Grid.Column="1" Margin="0,0,20,0">
                    <TextBlock x:Name="SdTitle" FontSize="15" FontWeight="SemiBold" TextWrapping="Wrap"/>
                    <TextBlock x:Name="SdText" Style="{StaticResource Dim}" Margin="0,3,0,0"/>
                  </StackPanel>
                  <StackPanel Grid.Column="2" Orientation="Horizontal" VerticalAlignment="Center">
                    <Button x:Name="SdCheck" Content="Kontrol et" Style="{StaticResource CyanBtn}" Margin="0,0,8,0" ToolTip="Shader'ların durumuna yeniden bakar; hiçbir şeyi değiştirmez"/>
                    <Button x:Name="SdGo" Content="Hazırla" Style="{StaticResource PinkBtn}"/>
                    <Button x:Name="SdStop" Content="Durdur" Style="{StaticResource CyanBtn}" Visibility="Collapsed" ToolTip="Hazırlananlar kalır; sonra kaldığı yerden devam eder"/>
                  </StackPanel>
                </Grid>
                <Grid x:Name="SdRun" Margin="24,14,0,0" Visibility="Collapsed">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                  <Border Background="#0F0F12" CornerRadius="4" Height="8" VerticalAlignment="Center"><Border x:Name="SdFill" Background="{StaticResource Sunset}" CornerRadius="4" HorizontalAlignment="Left" Width="0"/></Border>
                  <TextBlock x:Name="SdPct" Grid.Column="1" FontWeight="SemiBold" Margin="14,0,0,0" MinWidth="44" TextAlignment="Right"/>
                </Grid>
              </StackPanel>
            </Border>
'@

$script:SdMode = ''          # '' | look | prepare | again : süren iş
$script:SdState = $null      # son STATE
$script:SdClosely = 'look'   # "Kontrol et" düğmesinin bakışı (Native: 'closely', tek tek)

function Format-Count($n) { return ([long]$n).ToString('N0', $script:Tr) }
function Format-Left([double]$Seconds) {
    if ($Seconds -lt 90) { return 'yaklaşık 1 dakika' }
    if ($Seconds -lt 5400) { return ('yaklaşık {0} dakika' -f [math]::Ceiling($Seconds / 60)) }
    return ('yaklaşık {0:0.#} saat' -f ($Seconds / 3600))
}

# Bir durumdan ekranda ne yazacağı: Title, Text, Dot (renk), Go (düğme), Ask (basınca önce sorulur mu), Mode.
function Get-ShaderWords($S) {
    $all = [long]$S.listed + [long]$S.more_known
    $miss = [long]$S.missing
    $game = 'Oyun, eksikleri açılışta ve oynarken kendisi de derler; şimdi hazırlarsan ilk açılış ve ilk sahneler hızlanır.'
    $o = @{ Dot = 'Orange'; Go = 'Hazırla'; Ask = $false; Mode = 'prepare'; Title = ''; Text = '' }
    if ($S.PSObject.Properties['behind'] -and $S.behind) {
        $o.Title = 'Kalan shader''lar arkada derleniyor'; $o.Go = 'Burada hazırla'
        $o.Text = 'Son oyundan sonra motor eksikleri kendisi derliyor. Burada hazırla dersen o durur, aynı iş burada görünerek sürer.'
        return $o
    }
    switch ([string]$S.state) {
        'ready' {
            $o.Dot = 'Green'; $o.Go = 'Yeniden hazırla'; $o.Ask = $true; $o.Mode = 'again'
            $o.Title = 'Hazır'
            $o.Text = "$(Format-Count $all) shader'ın hepsi hazır; oyun açılışta yalnız okuyup geçer. Yeni bir şeyle karşılaşırsa onu oynarken derler."
            if ([long]$S.refused) { $o.Text += " ($(Format-Count $S.refused) tanesini ekran kartı sürücüsü kabul etmiyor, onlar sayılmadı.)" }
        }
        'small' { $o.Title = "Neredeyse hazır: $(Format-Count $miss) shader eksik"; $o.Go = 'Eksikleri hazırla'; $o.Text = "$(Format-Count ($all - $miss)) / $(Format-Count $all) hazır. $game" }
        'not_ready' { $o.Title = "Hazır değil: $(Format-Count $miss) shader eksik"; $o.Text = "$(Format-Count ($all - $miss)) / $(Format-Count $all) hazır. $game"; $o.Dot = 'Pink' }
        'unchecked' {
            $why = if (-not $S.same_engine) { 'Motor yenilenmiş' } elseif (-not $S.same_settings) { "Shader'ları etkileyen bir ayar değişmiş" } else { '' }
            $o.Title = if ($why) { "${why}: bir kez kontrol gerek" } else { 'Kontrol tamamlanmadı: kaldığı yerden devam eder' }
            $o.Text = "Diskte $(Format-Count $S.blobs) hazır shader duruyor ve geçerli olanlar kullanılacak; Hazırla hepsini tek tek eşler, yalnız eksikleri derler. $game"
            if (-not [long]$S.blobs) { $o.Text = "Hazırla hepsine tek tek bakar, yalnız eksikleri derler. $game" }
            $o.Go = 'Kontrol et ve hazırla'
        }
        'driver' {
            $o.Dot = 'Pink'; $o.Title = 'Ekran kartı sürücüsü değişmiş: yeniden hazırlanmalı'
            $o.Text = "Shader'lar $(Format-Driver $S.made_with) sürücüsüyle hazırlanmış, şimdiki $(Format-Driver $S.driver). Yeni sürücü eskilerini kabul etmez; hazırlamazsan oyun onları oynarken derler ve takılır."
        }
        default { $o.Dot = 'Pink'; $o.Title = 'Hazır değil: henüz hiç hazırlanmamış'; $o.Text = "$(if ($all) { "Oyunun bilinen $(Format-Count $all) shader'ı" } else { "Oyunun shader'ları" }) bu bilgisayarda bir kez derlenmeli. $game" }
    }
    return $o
}

# NVIDIA sürümünü bilinen hâliyle yazar: 32.0.16.1088 -> 610.88
function Format-Driver([string]$v) {
    if ([string]$script:SdState.adapter -match 'NVIDIA' -and $v -match '^\d+\.\d+\.(\d+)\.(\d+)$') {
        $d = ($Matches[1] + $Matches[2].PadLeft(4, '0')); $d = $d.Substring($d.Length - 5)
        return ('{0}.{1}' -f $d.Substring(0, 3), $d.Substring(3))
    }
    return $v
}

function Set-ShaderView([string]$Title, [string]$Text, [string]$Dot, [double]$Percent = -1) {
    $u = $script:UI
    $u.SdTitle.Text = $Title; $u.SdText.Text = $Text; Set-Dot $u.SdDot $Dot
    $busy = [bool]$script:SdMode
    $making = $busy -and $script:SdMode -ne 'look'
    $u.SdStop.Visibility = $(if ($making) { 'Visible' } else { 'Collapsed' })
    $u.SdGo.Visibility = $(if ($making) { 'Collapsed' } else { 'Visible' })
    $u.SdCheck.Visibility = $u.SdGo.Visibility
    $u.SdGo.IsEnabled = -not $busy; $u.SdCheck.IsEnabled = -not $busy
    $u.SdRun.Visibility = $(if ($making) { 'Visible' } else { 'Collapsed' })
    if ($making) {
        $p = [math]::Max(0, [math]::Min(100, $Percent))
        $w = [double]$u.SdFill.Parent.ActualWidth
        $u.SdFill.Width = $w * $p / 100
        $u.SdPct.Text = $(if ($Percent -lt 0) { '' } else { '%{0:0}' -f [math]::Floor($p) })
    }
}

function Show-ShaderState {
    $s = $script:SdState
    if (-not $s) { Set-ShaderView 'Durum bilinmiyor' 'Kontrol et''e basınca motor hazır shader''lara bakar (birkaç saniye).' 'TextMuted'; $script:UI.SdGo.Content = 'Hazırla'; return }
    $w = Get-ShaderWords $s
    $script:UI.SdGo.Content = $w.Go
    Set-ShaderView $w.Title $w.Text $w.Dot
}

# ---- Port: launch.ps1 -Shaders ------------------------------------------------------------------------------
function Get-ShaderLogPath { return (Join-Path $script:Root 'logs\shader.log') }
function Get-ShaderStopPath { return (Join-Path $script:Root 'logs\shader-dur.txt') }
function Get-ShaderKeepPath { return (Join-Path $script:Root 'logs\shader-durum.json') }

# Başka bir pencereden (ya da kapanıp açılmış bir launcher'dan) başlatılmış hazırlama sürüyor mu.
function Test-ShaderWork {
    $m = $null
    $there = [Threading.Mutex]::TryOpenExisting('Local\PANDIK-shader', [ref]$m)
    if ($m) { $m.Dispose() }
    return $there
}

function Read-ShaderLog {
    $p = Get-ShaderLogPath
    if (-not (Test-Path -LiteralPath $p)) { return '' }
    $fs = New-Object IO.FileStream $p, 'Open', 'Read', 'ReadWrite, Delete'
    try { $r = New-Object IO.StreamReader $fs, ([Text.Encoding]::UTF8); return $r.ReadToEnd() } finally { $fs.Dispose() }
}

# Günlükten: Step, Made, Of, Compiled, Files, State, Exit, Error.
function Read-ShaderProgress([string]$Text) {
    $o = @{ Step = ''; Made = 0L; Of = 0L; Compiled = 0L; Done = 0L; Work = 0L; Files = ''; Making = $null; State = $null; Exit = $null; Error = '' }
    foreach ($l in ($Text -split "`r?`n")) {
        if ($l -match '^STEP (\w+)') { $o.Step = $Matches[1] }
        elseif ($l -match '^PROGRESS (\d+)/(\d+) (\d+)(?: (\d+)/(\d+))?') {
            $o.Made = [long]$Matches[1]; $o.Of = [long]$Matches[2]; $o.Compiled = [long]$Matches[3]
            # Native işin ağırlığını da söyler: yüzde ve kalan süre ona göre; Port'ta iş, bakılan shader sayısıdır.
            if ($Matches[5]) { $o.Done = [long]$Matches[4]; $o.Work = [long]$Matches[5] } else { $o.Done = $o.Made; $o.Work = $o.Of }
        }
        elseif ($l -match '^MAKING (\d+)/(\d+)') { $o.Making = @([long]$Matches[1], [long]$Matches[2]) }
        elseif ($l -match '^FILES (\d+)/(\d+) (\d+)/(\d+)') { $o.Files = $l }
        elseif ($l -match '^STATE (\{.*\})\s*$') { try { $o.State = $Matches[1] | ConvertFrom-Json } catch { } }
        elseif ($l -match '^EXIT (-?\d+)') { $o.Exit = [int]$Matches[1] }
        elseif ($l -match '^Error: (.+)') { $o.Error = $Matches[1] }
    }
    return $o
}

# İşi yapan süreç; Native kendininkiyle değiştirir.
function Start-ShaderProcess([string]$What) {
    return (Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -WorkingDirectory $script:Root -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $script:BinDir 'launch.ps1') + '"'), '-Shaders', $What))
}

# Native'in sebepleri Türkçe söylemesi için.
function Get-ShaderReason([string]$Why) { return $Why }

function Start-ShaderWork([string]$Mode, [string]$What = $Mode) {
    if ($script:SdMode) { return }
    if (Get-GameRunning) { if ($Mode -ne 'look') { Set-Status 'Oyun açıkken hazırlanamaz: önce oyunu kapat.' 'warn' }; return }
    if ($Mode -ne 'look' -and (Get-Changes).Count) {
        $r = Show-Dialog 'Önce kaydedelim' 'Kaydedilmemiş değişiklikler var. Shader''lar kaydedilmiş ayarlara göre hazırlanır.' @() @('Kaydet ve hazırla', 'Vazgeç')
        if ($r -ne 0 -or -not (Save-All)) { return }
    }
    [void](New-Item -ItemType Directory -Force (Split-Path -Parent (Get-ShaderLogPath)))
    Remove-Item -LiteralPath (Get-ShaderStopPath), (Get-ShaderLogPath) -Force -ErrorAction SilentlyContinue
    $script:SdProc = Start-ShaderProcess $What
    $null = $script:SdProc.Handle
    Watch-ShaderWork $Mode
}

function Watch-ShaderWork([string]$Mode) {
    $script:SdMode = $Mode
    $script:SdFrom = $null
    if ($Mode -eq 'look') { Set-ShaderView 'Shader''lara bakılıyor...' 'Motor hazır olanları sayıyor (birkaç saniye).' 'TextMuted' }
    else { Set-ShaderView 'Hazırlanıyor...' 'Başlıyor.' 'Orange' 0 }
    if (-not $script:SdTimer) {
        $script:SdTimer = New-Object Windows.Threading.DispatcherTimer
        $script:SdTimer.Interval = [TimeSpan]::FromMilliseconds(700)
        $script:SdTimer.Add_Tick({ Invoke-Guard { Step-ShaderWork } })
    }
    $script:SdTimer.Start()
}

function Step-ShaderWork {
    $p = Read-ShaderProgress (Read-ShaderLog)
    $over = ($null -ne $p.Exit) -or $(if ($script:SdProc) { $script:SdProc.HasExited } else { -not (Test-ShaderWork) })
    if (-not $over) {
        if ($script:SdMode -ne 'look') { Show-ShaderProgress $p }
        return
    }
    $script:SdTimer.Stop()
    $was = $script:SdMode; $script:SdMode = ''; $script:SdProc = $null
    if ($p.State) {
        $script:SdState = $p.State
        try { [IO.File]::WriteAllText((Get-ShaderKeepPath), ($p.State | ConvertTo-Json -Compress), (New-Object Text.UTF8Encoding($false))) } catch { }
        Show-ShaderState
        if ($was -ne 'look') {
            if ($p.State.ended -eq $false) { Set-Status 'Shader hazırlama durduruldu. Hazırlananlar kaldı; Hazırla''ya basınca kaldığı yerden devam eder.' 'warn' }
            else { Set-Status "Shader'lar hazır." 'ok' }
        }
        return
    }
    $why = Get-ShaderReason $(if ($p.Error) { $p.Error } else { Read-ShaderError })
    Write-Log "shader ($was): $why"
    Set-ShaderView 'Shader''lara bakılamadı' ("Oyun yine de açılır ve kendisi hazırlar. Sebep: {0}" -f $why) 'Pink'
}

function Read-ShaderError {
    $e = (Get-ShaderLogPath) + '.err'
    $l = if (Test-Path -LiteralPath $e) { @(Get-Content -LiteralPath $e -Tail 30 -Encoding UTF8 | Where-Object { $_ -match '^Error: |ERROR' }) } else { @() }
    if ($l.Count) { return ($l[-1] -replace '^Error: ', '') }
    return 'motor yanıt vermeden kapandı (logs\shader.log)'
}

function Show-ShaderProgress($p) {
    if ($p.Step -eq 'programs' -and $p.Making) {
        $script:SdFrom = Update-ShaderRate $script:SdFrom $p.Making[0]
        Set-ShaderView 'Hazırlanıyor: 1. adım / 2' "Oyunun shader'ları PC'ye çevriliyor (yalnız ilk seferde)$(Get-ShaderLeft $script:SdFrom ($p.Making[1] - $p.Making[0])). Durdurursan çevrilenler kalır." 'Orange' (100.0 * $p.Making[0] / [math]::Max(1, $p.Making[1]))
        return
    }
    if ($p.Step -eq 'programs') {
        $t = 'Oyunun dosyalarında shader''lar aranıyor (yalnız ilk seferde).'
        $pc = -1
        if ($p.Files -match '^FILES (\d+)/(\d+) (\d+)/(\d+)') { $t += " $(Format-Count $Matches[3]) / $(Format-Count $Matches[4]) bulundu."; $pc = 100.0 * [long]$Matches[1] / [math]::Max(1, [long]$Matches[2]) }
        Set-ShaderView 'Hazırlanıyor: 1. adım' $t 'Orange' $pc
        return
    }
    if (-not $p.Of) { Set-ShaderView 'Hazırlanıyor...' 'Motor listeyi okuyor.' 'Orange' 0; return }
    $script:SdFrom = Update-ShaderRate $script:SdFrom $p.Done
    $t = "$(Format-Count $p.Made) / $(Format-Count $p.Of) hazır, şimdi $(Format-Count $p.Compiled) tanesi derlendi$(Get-ShaderLeft $script:SdFrom ($p.Work - $p.Done)). Bilgisayarı bu sırada kullanabilirsin."
    Set-ShaderView 'Hazırlanıyor' $t 'Orange' (100.0 * $p.Done / [math]::Max(1, $p.Work))
}

# İşin hızı: her on saniyede bir ölçülür, eskisiyle yumuşatılır (açılıştaki okuma hızı yanıltmasın).
function Update-ShaderRate($From, [long]$Done) {
    $now = Get-Date
    if (-not $From -or $Done -lt $From.Made) { return @{ At = $now; Made = $Done; Rate = 0.0 } }
    $s = ($now - $From.At).TotalSeconds
    if ($s -lt 10) { return $From }
    $r = ($Done - $From.Made) / $s
    return @{ At = $now; Made = $Done; Rate = $(if ($From.Rate) { 0.6 * $From.Rate + 0.4 * $r } else { $r }) }
}

function Get-ShaderLeft($From, [long]$Left) {
    if (-not $From -or $From.Rate -le 0.5) { return '' }
    return (', kalan ' + (Format-Left ($Left / $From.Rate)))
}

function Stop-ShaderWork([int]$WaitSeconds = 0) {
    [IO.File]::WriteAllText((Get-ShaderStopPath), 'dur')
    if ($script:SdMode) { $script:UI.SdText.Text = 'Durduruluyor: başlanmış shader''lar bitiriliyor.' }
    $until = (Get-Date).AddSeconds($WaitSeconds)
    while ($WaitSeconds -and (Test-ShaderWork) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 200 }
    return -not (Test-ShaderWork)
}

function Invoke-ShaderButton {
    $w = if ($script:SdState) { Get-ShaderWords $script:SdState } else { @{ Mode = 'prepare'; Ask = $false } }
    if ($w.Ask) {
        $r = Show-Dialog "Shader'lar zaten hazır" "Devam edersen hepsi baştan derlenir. Bu işlem uzundur: bilgisayarına göre yarım saatten birkaç saate kadar sürebilir ve işlemciyi meşgul eder. Oyunda bir sorun yoksa gerek yok; istediğin an Durdur'a basabilirsin.`n`nHepsi yeniden hazırlansın mı?" @() @('Evet, yeniden hazırla', 'Vazgeç')
        if ($r -ne 0) { return }
    }
    Start-ShaderWork $w.Mode
}

function Initialize-ShaderCard {
    $u = $script:UI
    $u.SdGo.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-ShaderButton } })
    $u.SdCheck.Add_Click({ param($snd, $ea) Invoke-Guard { Start-ShaderWork 'look' $script:SdClosely } })
    $u.SdStop.Add_Click({ param($snd, $ea) Invoke-Guard { [void](Stop-ShaderWork) } })
    try { $k = Get-ShaderKeepPath; if (Test-Path -LiteralPath $k) { $script:SdState = [IO.File]::ReadAllText($k) | ConvertFrom-Json } } catch { }
    Show-ShaderState
}

# Pencere açılınca: süren bir hazırlama varsa ona bağlanır, yoksa duruma bakar.
function Start-ShaderCheck {
    if (Test-ShaderWork) { $script:SdProc = $null; Watch-ShaderWork 'prepare'; return }
    Start-ShaderWork 'look'
}
