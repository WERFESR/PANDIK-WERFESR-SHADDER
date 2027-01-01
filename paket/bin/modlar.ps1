# PANDİK launcher: "Mod dosyaları" sayfası. İki launcher da kullanır (launcher.ps1 ve launcher-native.ps1). UTF-8 BOM'lu (Türkçe metinler).
#
# Modlar tek yerdedir: bin\mods. Port da Native de oradan yükler. Kapatılan mod bin\mods\disabled\ içine taşınır (silinmez); hiçbir sürüm
# oradakini yüklemez. Mod dosyaları oyuncunundur: pakete girmez, güncelleme onlara dokunmaz.

# Bilinen sorunlar: bizim ya da oyuncuların günlüklerinde görülenler.
$script:ModKnown = @{
    'realbrands_bysfxenzo' = 'Port günlüklerinde bu mod oyunu çökertti (bellek taşması). Kapalı kalsın.'
    'realplaces_bysfxenzo' = 'Port günlüklerinde bu mod oyunu çökertti (bellek taşması). Kapalı kalsın.'
}
$script:ModOffTail = '\.(off|kapali|kapalı|disabled|bak)$'

# Klasördeki modlar: önce açık olanlar, sonra kapalılar. On; Store: '' (yüklenen yerde), 'disabled' (alt klasör), 'suffix' (adı değiştirilmiş).
function Get-ModList([string]$Dir) {
    $out = New-Object System.Collections.ArrayList
    if (-not (Test-Path -LiteralPath $Dir)) { return @() }
    $add = { param($f, [string]$name, [bool]$on, [string]$store)
        $v = $null; try { $v = $f.VersionInfo } catch { }
        [void]$out.Add([pscustomobject]@{ Name = $name; Base = [IO.Path]::GetFileNameWithoutExtension($name); Kind = [IO.Path]::GetExtension($name).TrimStart('.').ToLowerInvariant()
            On = $on; Store = $store; Path = $f.FullName; Bytes = $f.Length; Version = $(if ($v) { ([string]$v.FileVersion).Trim() } else { '' }); About = $(if ($v) { ([string]$v.FileDescription).Trim() } else { '' }) }) }
    foreach ($f in @(Get-ChildItem -LiteralPath $Dir -File -ErrorAction SilentlyContinue)) {
        if ($f.Name -match '\.(dll|asi)$') { & $add $f $f.Name $true '' }
        elseif ($f.Name -match ('(?i)^(.+\.(?:dll|asi))' + $script:ModOffTail)) { & $add $f $Matches[1] $false 'suffix' }
    }
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $Dir 'disabled') -File -ErrorAction SilentlyContinue)) { if ($f.Name -match '\.(dll|asi)$') { & $add $f $f.Name $false 'disabled' } }
    # (Aynı modun hem açığı hem kapalısı varsa yüklenen açık olandır; kapalısı eski bir kopyadır.)
    $live = @($out | Where-Object { $_.On } | ForEach-Object { $_.Name.ToLowerInvariant() })
    return @($out | Where-Object { $_.On -or $live -notcontains $_.Name.ToLowerInvariant() } | Sort-Object @{ Expression = { -not $_.On } }, Name)
}

# Modu açar ya da kapatır (dosya taşınır). Hedefte aynı adda bir dosya varsa o silinmez, adına .eski-<tarih> eklenir.
function Set-ModOn([string]$Dir, $Mod, [bool]$On) {
    if ($Mod.On -eq $On) { return }
    $to = if ($On) { Join-Path $Dir $Mod.Name } else { Join-Path (Join-Path $Dir 'disabled') $Mod.Name }
    [void](New-Item -ItemType Directory -Force (Split-Path -Parent $to))
    if (Test-Path -LiteralPath $to) { Move-Item -LiteralPath $to -Destination ($to + '.eski-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
    Move-Item -LiteralPath $Mod.Path -Destination $to
}

# Oyunun günlüğünden: hangi mod yüklendi. Anahtar: küçük harfle dosya adı (uzantısız); değer: 'yes', 'host' (ViceHook'a bırakıldı) ya da hata numarası.
function Get-ModRun([string]$Text) {
    $r = @{}
    foreach ($m in [regex]::Matches($Text, '(?m)(mod loaded|mod failed to load|mod left to its plugin host)[^\r\n]*?mod_name=(.+?) path=([^\r\n]*)')) {
        $e = [regex]::Match($m.Groups[3].Value, '\berror=(\d+)')
        $r[$m.Groups[2].Value.Trim('"').ToLowerInvariant()] = $(switch ($m.Groups[1].Value) { 'mod loaded' { 'yes' } 'mod failed to load' { $(if ($e.Success) { $e.Groups[1].Value } else { '0' }) } default { 'host' } })
    }
    return $r
}

function Get-ModErrorText([string]$Code) {
    switch ($Code) {
        '126' { return 'yüklenemedi: ihtiyaç duyduğu bir dosya yok (çoğu zaman ViceHook.dll)' }
        '127' { return 'yüklenemedi: ihtiyaç duyduğu dosyanın sürümü uymuyor (ViceHook''u güncelle)' }
        '193' { return 'yüklenemedi: bozuk ya da 64 bit olmayan dosya' }
        '1114' { return 'yüklenemedi: mod kendi başlangıcında durdu' }
        default { return "yüklenemedi (Windows hatası $Code)" }
    }
}

# Yüklenirken oyunu düşüren mod: günlükte "yükleniyor" yazıp gerisi gelmeyen. Yoksa ''.
function Get-ModCulprit([string]$Text) {
    $last = ''
    foreach ($m in [regex]::Matches($Text, '(?m)mods: loading (.+?)\s*$|mod loaded [^\r\n]*?mod_name=(.+?) path=|mod failed to load|mods: in place')) {
        if ($m.Groups[1].Success) { $last = $m.Groups[1].Value } else { $last = '' }
    }
    return $last
}

# Mod kontrolünün günlüğü (native-baslat.ps1 -Mods). Done: sonuna kadar vardı; Both: bizim de değiştirdiğimiz yeri değiştirenler.
function Get-ModCheck([string]$Text) {
    $r = [ordered]@{ Done = $false; Places = 0; Both = @(); By = [ordered]@{}; Run = (Get-ModRun $Text); Culprit = (Get-ModCulprit $Text); Asked = @() }
    foreach ($m in [regex]::Matches($Text, 'mods check: game\+0x([0-9a-f]+), (\d+) bytes: ([^\r\n]*)')) {
        $r.Places++
        $who = $(if ($m.Groups[3].Value -match '^([^+;]+?)\+0x') { $Matches[1] } else { '' })
        if ($who) { $r.By[$who] = 1 + [int]$r.By[$who] }
        if ($m.Groups[3].Value -match 'WE CHANGED IT TOO') { $r.Both += [pscustomobject]@{ At = $m.Groups[1].Value; Who = $who } }
    }
    if ($Text -match 'mods check: done') { $r.Done = $true }
    return [pscustomobject]$r
}

# Kontrolün oyuncuya söylenecek hali: başlık ve maddeler. $Vice: ViceHook.log.
function Format-ModCheck($C, [string]$Vice) {
    $p = New-Object System.Collections.ArrayList
    if (-not $C.Done) {
        if ($C.Culprit) { return [pscustomobject]@{ Ok = $false; Title = "$($C.Culprit) yüklenirken durdu"; Points = @('Oyun bu modla açılmaz. Aşağıdaki listeden kapat ve yeniden kontrol et.') } }
        return [pscustomobject]@{ Ok = $false; Title = 'Kontrol tamamlanamadı'; Points = @('Sebebi logs\native\mod-kontrol.log dosyasında. Bir mod kendi iş parçacığında çökmüş olabilir: modları birer birer kapatıp yeniden dene.') }
    }
    $yes = @($C.Run.Keys | Where-Object { $C.Run[$_] -in 'yes', 'host' }).Count
    $bad = @($C.Run.Keys | Where-Object { $C.Run[$_] -notin 'yes', 'host' })
    [void]$p.Add("$yes mod yüklendi" + $(if ($bad.Count) { ", $($bad.Count) mod yüklenemedi" } else { '' }) + '.')
    foreach ($b in $bad) { [void]$p.Add("${b}: $(Get-ModErrorText $C.Run[$b])") }
    if ($C.Run['vicehook'] -eq 'yes') { [void]$p.Add($(if ($Vice -match 'game image at ') { 'ViceHook oyunu tanıdı: eklentileri çalışabilir.' } else { 'ViceHook yüklendi ama oyunu tanımadı: eklentileri çalışmaz.' })) }
    if ($C.By.Count) { [void]$p.Add('Oyunun koduna bağlananlar: ' + (@($C.By.Keys | Sort-Object | ForEach-Object { "$_ ($($C.By[$_]) yer)" }) -join ', ') + '. Ötekiler ya ViceHook üzerinden ya da oyun başlayınca çalışır.') }
    if ($C.Both.Count) { [void]$p.Add("$($C.Both.Count) yerde bir mod, bizim de değiştirdiğimiz bir yeri değiştirdi ($(@($C.Both | ForEach-Object { $_.Who } | Where-Object { $_ } | Select-Object -Unique) -join ', ')). Çoğu zaman sorun olmaz; oyunda bir gariplik olursa önce buna bak.") }
    [void]$p.Add('Bu kontrol oyunu açmaz: modun oyunda ne yaptığını ancak oynarken görürsün.')
    return [pscustomobject]@{ Ok = ($bad.Count -eq 0); Title = $(if ($bad.Count) { 'Bazı modlar yüklenemedi' } else { 'Modlar Native''e yükleniyor' }); Points = $p.ToArray() }
}

# ---- Sayfa ------------------------------------------------------------------------------------------------------
$script:ModXaml = @'
      <!-- ============ MODLAR ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 1 5 L 5 5 C 4 2 8 2 7 5 L 11 5 L 11 9 C 14 8 14 12 11 11 L 11 15 L 1 15 Z" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Mod dosyaları" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Mod dosyaları"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" TextWrapping="Wrap" Text="Mod dosyalarını (.dll, .asi ve yanlarında gelenler) bin\mods klasörüne koy. Port da Native de modları oradan kendisi bulur. Kapattığın mod silinmez, bin\mods\disabled içine taşınır."/>
            <Border Style="{StaticResource Card}">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                <StackPanel Margin="0,0,20,0">
                  <TextBlock Text="Modları yükle" FontSize="15" FontWeight="SemiBold"/>
                  <TextBlock x:Name="ModMasterText" Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,3,0,0"/>
                </StackPanel>
                <CheckBox x:Name="ModMaster" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
              </Grid>
            </Border>
            <WrapPanel Margin="0,4,0,14">
              <Button x:Name="BtnModDir" Content="Mod klasörünü aç" Style="{StaticResource CyanBtn}" Margin="0,0,8,0"/>
              <Button x:Name="BtnModRefresh" Content="Yenile" Style="{StaticResource CyanBtn}" Margin="0,0,8,0"/>
              <Button x:Name="BtnModCheck" Content="Modları kontrol et" Style="{StaticResource CyanBtn}" Visibility="Collapsed" ToolTip="Modları oyuna girmeden yükler: hangisi yükleniyor, hangisi yüklenmiyor. Yaklaşık yarım dakika sürer."/>
            </WrapPanel>
            <Border x:Name="ModResult" Style="{StaticResource Card}" Visibility="Collapsed">
              <StackPanel>
                <TextBlock x:Name="ModResultTitle" FontSize="15" FontWeight="SemiBold" TextWrapping="Wrap"/>
                <TextBlock x:Name="ModResultText" Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,6,0,0"/>
              </StackPanel>
            </Border>
            <TextBlock x:Name="ModCount" Style="{StaticResource Sec}" Margin="2,10,0,8"/>
            <StackPanel x:Name="ModRows"/>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
'@
# "Mods" sayfası (PANDİK'in kendi modları) kahraman.ps1'dedir ve bundan önce durur.
$script:HasHero = Test-Path -LiteralPath (Join-Path $PSScriptRoot 'kahraman.ps1')
if ($script:HasHero) { . (Join-Path $PSScriptRoot 'kahraman.ps1'); $script:ModXaml = $script:HeroXaml + "`n" + $script:ModXaml }
$script:ModRowXaml = @'
<Border @NS@ Style="{DynamicResource RowCard}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel Margin="6,0,22,0" VerticalAlignment="Center">
      <TextBlock x:Name="N" FontSize="14.5" FontWeight="SemiBold" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="A" TextWrapping="Wrap" FontSize="12.5" Foreground="#A1A1AA" Margin="0,3,0,0"/>
      <TextBlock x:Name="W" TextWrapping="Wrap" FontSize="12" Foreground="#FFB547" Margin="0,4,0,0" Visibility="Collapsed"/>
    </StackPanel>
    <CheckBox x:Name="C" Grid.Column="1" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@
function Get-ModDir { return (Join-Path $script:BinDir 'mods') }

# Bir satırın açıklaması ve uyarısı.
function Get-ModLines($Mod, [bool]$HostOn, $Run) {
    $a = New-Object System.Collections.ArrayList
    if ($Mod.About) { [void]$a.Add($Mod.About) }
    if ($Mod.Version) { [void]$a.Add("sürüm $($Mod.Version)") }
    if ($Mod.Kind -eq 'asi') { [void]$a.Add('ViceHook eklentisi') } elseif (-not $a.Count) { [void]$a.Add('tek başına çalışan mod') }
    $w = [string]$script:ModKnown[$Mod.Base.ToLowerInvariant()]
    if ($Mod.On) {
        $was = [string]$Run[$Mod.Base.ToLowerInvariant()]
        if ($was -in 'yes', 'host') { [void]$a.Add('son oyunda yüklendi') } elseif ($was) { $w = (($w, "Son oyunda $(Get-ModErrorText $was).") | Where-Object { $_ }) -join ' ' }
        if ($Mod.Kind -eq 'asi' -and -not $HostOn) { $w = (($w, 'ViceHook.dll yok ya da kapalı: .asi modların çoğu onsuz çalışmaz.') | Where-Object { $_ }) -join ' ' }
    } else { [void]$a.Add('kapalı') }
    return [pscustomobject]@{ About = ($a.ToArray() -join '   ·   '); Warn = $w }
}

function Update-ModView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('ModRows')) { return }
    $dir = Get-ModDir
    $mods = @(Get-ModList $dir)
    $run = Get-ModRun (Get-ModLogText)
    $hostOn = [bool]@($mods | Where-Object { $_.On -and $_.Name -ieq 'ViceHook.dll' }).Count
    $was = $script:Loading; $script:Loading = $true
    try {
        $on = [string]$script:St.OptCur['mods'] -ne '0'
        $u.ModMaster.IsChecked = $on
        $u.ModMasterText.Text = Get-ModMasterText $on
        $u.ModRows.Children.Clear()
        foreach ($m in $mods) {
            $row = New-Xaml $script:ModRowXaml.Replace('@NS@', $script:NS)
            $t = Get-ModLines $m $hostOn $run
            $row.FindName('N').Text = $m.Name; $row.FindName('A').Text = $t.About
            if ($t.Warn) { $row.FindName('W').Text = $t.Warn; $row.FindName('W').Visibility = 'Visible' }
            $c = $row.FindName('C'); $c.Style = $script:Win.FindResource('Toggle'); $c.IsChecked = $m.On; $c.Tag = $m
            $c.Add_Click({ param($snd, $ea) Invoke-Guard { Switch-Mod $snd.Tag ([bool]$snd.IsChecked) } })
            if (-not $m.On) { $row.Opacity = 0.75 }
            [void]$u.ModRows.Children.Add($row)
        }
        if (-not $mods.Count) {
            $e = New-Object Windows.Controls.TextBlock; $e.Style = $script:Win.FindResource('Dim'); $e.Margin = '2,4,0,0'; $e.TextWrapping = 'Wrap'
            $e.Text = 'Klasörde mod yok. Mod klasörünü aç, dosyaları içine bırak, sonra Yenile''ye bas.'
            [void]$u.ModRows.Children.Add($e)
        }
    } finally { $script:Loading = $was }
    $n = @($mods | Where-Object { $_.On }).Count
    $u.ModCount.Text = "KLASÖRDEKİ MODLAR: $n AÇIK, $($mods.Count - $n) KAPALI"
    if ($script:HasHero) { Update-HeroView }
}

# Ana anahtar: hemen yazılır (Kaydet beklenmez), çünkü sayfadaki öteki anahtarlar da hemen geçerlidir.
function Set-ModMaster([string]$Value) {
    Set-OptNow 'mods' $Value
    if (Get-Command Sync-Options -ErrorAction SilentlyContinue) { Sync-Options }
    Set-Status $(if ($Value -eq '1') { 'Modlar bir sonraki açılışta yüklenecek.' } else { 'Modlar bir sonraki açılışta yüklenmeyecek.' }) 'ok'
}

function Switch-Mod($Mod, [bool]$On) {
    if (Get-AnyGameRunning) { Update-ModView; Set-Status 'Oyun açıkken mod açılıp kapatılamaz: önce oyunu kapat.' 'warn'; return }
    # (Kahraman iki dosyadır: anahtarı Mods sayfasındakiyle aynı işi yapar.)
    if ($script:HasHero -and $Mod.Name -ieq 'kara_e.asi') { Switch-Hero $On; return }
    try { Set-ModOn (Get-ModDir) $Mod $On } catch { Update-ModView; Set-Status "$($Mod.Name) taşınamadı: $($_.Exception.Message)" 'err'; return }
    Update-ModView
    Set-Status ("{0} {1}. Oyunun bir sonraki açılışında geçerli olur." -f $Mod.Name, $(if ($On) { 'açıldı' } else { 'kapatıldı' })) 'ok'
}

# Bu paketin iki sürümünden biri açık mı (mod dosyaları kilitlidir).
function Get-AnyGameRunning {
    if (Get-GameRunning) { return $true }
    foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='tequila.exe' OR Name='GTA6.exe'" -ErrorAction SilentlyContinue)) {
        if ($p.ExecutablePath -and $p.ExecutablePath.StartsWith($script:Root.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) -and [string]$p.CommandLine -notmatch '^("[^"]*"|\S+)\s+(shaders|schema)\b') { return $true }
    }
    return $false
}

function Register-ModEvents {
    $u = $script:UI
    $u.ModMaster.Add_Click({ param($snd, $ea) Invoke-Guard { Set-ModMaster $(if ($snd.IsChecked) { '1' } else { '0' }); Update-ModView } })
    $u.BtnModDir.Add_Click({ param($snd, $ea) Invoke-Guard { [void](New-Item -ItemType Directory -Force (Get-ModDir)); Start-Process explorer.exe ('"' + (Get-ModDir) + '"') } })
    $u.BtnModRefresh.Add_Click({ param($snd, $ea) Invoke-Guard { Update-ModView } })
    if ($script:HasHero) { Register-HeroEvents }
}

# Kendini deneme (iki launcher da çağırır). $T: { param(ad, doğru mu) }.
function Test-Mods([scriptblock]$T) {
    $d = Join-Path ([IO.Path]::GetTempPath()) ('pandik-mod-' + [guid]::NewGuid().ToString('N')); [void](New-Item -ItemType Directory -Force (Join-Path $d 'disabled'))
    try {
        foreach ($n in 'ViceHook.dll', 'a.asi', 'b.asi.kapali', 'b.ini', 'readme.txt', 'c.dll.off', 'disabled\d.asi', 'disabled\a.asi') { [IO.File]::WriteAllText((Join-Path $d $n), $n) }
        $l = @(Get-ModList $d)
        & $T 'modlar: açıklar önce, eski kopya sayılmaz' ((($l | ForEach-Object { "$($_.Name)=$($_.On)" }) -join ' ') -eq 'a.asi=True ViceHook.dll=True b.asi=False c.dll=False d.asi=False')
        Set-ModOn $d $l[0] $false
        & $T 'mod kapanınca disabled''a gider, oradaki eski kopya silinmez' (-not (Test-Path (Join-Path $d 'a.asi')) -and [IO.File]::ReadAllText((Join-Path $d 'disabled\a.asi')) -eq 'a.asi' -and @(Get-ChildItem -LiteralPath (Join-Path $d 'disabled') -Filter 'a.asi.eski-*').Count -eq 1)
        foreach ($n in 'b.asi', 'd.asi', 'a.asi') { Set-ModOn $d (@(Get-ModList $d) | Where-Object { $_.Name -eq $n } | Select-Object -First 1) $true }
        & $T 'mod açılınca yerine döner' ((@(Get-ModList $d | Where-Object { $_.On } | ForEach-Object { $_.Name }) -join ' ') -eq 'a.asi b.asi d.asi ViceHook.dll' -and (Test-Path (Join-Path $d 'b.ini')))
        & $T 'olmayan klasör boş listedir' (@(Get-ModList (Join-Path $d 'yok')).Count -eq 0)
        $log = "2026-12-28T00:00:01Z  INFO tequila_pc::mods: mods: loading ViceHook.dll`r`n2026-12-28T00:00:01Z  INFO tequila_pc::mods: mod loaded mod_name=ViceHook path=D:\x y\ViceHook.dll`r`n2026-12-28T00:00:01Z  INFO tequila_pc::mods: mod left to its plugin host mod_name=a b path=D:\x y\a b.asi host=D:\x`r`n2026-12-28T00:00:02Z  INFO tequila_pc::mods: mods: loading c.dll`r`n2026-12-28T00:00:02Z  WARN tequila_pc::mods: mod failed to load: a DLL it depends on was not found mod_name=c path=D:\x y\c.dll error=126`r`n"
        $r = Get-ModRun $log
        & $T 'günlükten yüklenenler' ($r['vicehook'] -eq 'yes' -and $r['a b'] -eq 'host' -and $r['c'] -eq '126' -and (Get-ModErrorText '126') -match 'ViceHook')
        & $T 'yüklenirken düşüren mod' ((Get-ModCulprit $log) -eq '' -and (Get-ModCulprit ($log + "x mods: loading kotu mod.dll`r`n")) -eq 'kotu mod.dll')
        $chk = Get-ModCheck ($log + "x mods check: game+0x4504480, 5 bytes: ViceHook.dll+0x1234`r`nx mods check: game+0x10, 5 bytes: TAMED.asi+0x1; WE CHANGED IT TOO`r`nx mods check: game+0x20, 2 bytes: other instructions, no jump`r`nx mods check: done; the game does not begin places=3 ours_too=1 seconds=9`r`n")
        & $T 'mod kontrolü okunur' ($chk.Done -and $chk.Places -eq 3 -and $chk.Both.Count -eq 1 -and $chk.Both[0].Who -eq 'TAMED.asi' -and $chk.By['ViceHook.dll'] -eq 1)
        $f = Format-ModCheck $chk 'game image at 00007FF'
        & $T 'mod kontrolü anlatılır' (-not $f.Ok -and (($f.Points -join ' ') -match '2 mod yüklendi, 1 mod yüklenemedi') -and (($f.Points -join ' ') -match 'TAMED\.asi') -and (($f.Points -join ' ') -match 'tanıdı.*ViceHook\.dll \(1 yer\)') -and ((Format-ModCheck $chk '').Points -join ' ') -match 'tanımadı' -and (Format-ModCheck (Get-ModCheck 'x mods: loading kotu.dll') '').Title -match 'kotu\.dll')
        $line = Get-ModLines ([pscustomobject]@{ Name = 'x.asi'; Base = 'x'; Kind = 'asi'; On = $true; Version = '1.2'; About = '' }) $false @{ x = '126' }
        & $T 'satır uyarısı' ($line.About -eq 'sürüm 1.2   ·   ViceHook eklentisi' -and $line.Warn -match 'dosya yok' -and $line.Warn -match 'ViceHook\.dll yok')
    } finally { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
    if ($script:HasHero) { Test-Hero $T } else { & $T 'kahraman.ps1 pakette' $false }
}
