# PANDİK: ayar sayfaları (Grafik, Oyun, Gelişmiş) ve hazır görüntü seviyeleri. Port ve Native launcher'ı aynı dosyayı kullanır.
#
# Sayfalar, gruplar, Türkçe adlar ve seviyelerin değerleri motorun kendi şemasından gelir (`GTA6.exe schema`: sheets, levels,
# names_tr); oyundaki F10 menüsü de aynı yerden okur, yani iki yerde de aynı seviye aynı ayarlardır.
# launcher.ps1 tarafından çağrılır; onun $script: değişkenlerini kullanır.

$script:ExtraRes = @'
<Style x:Key="GroupNav" TargetType="RadioButton">
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Foreground" Value="#A1A1AA"/><Setter Property="FontSize" Value="13.5"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RadioButton">
    <Border x:Name="bd" Padding="10,8" CornerRadius="9" Background="Transparent" Margin="0,0,0,1">
      <Grid>
        <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <Rectangle x:Name="mark" Width="3" RadiusX="1.5" RadiusY="1.5" Fill="#FF6B1A" Margin="0,1,9,1" Visibility="Hidden"/>
        <ContentPresenter Grid.Column="1" VerticalAlignment="Center"/>
        <TextBlock Grid.Column="2" Text="{TemplateBinding Tag}" FontSize="11" Foreground="#FF8A3D" VerticalAlignment="Center" Margin="6,0,0,0"/>
      </Grid>
    </Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bd" Property="Background" Value="#17171A"/><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
      <Trigger Property="IsChecked" Value="True"><Setter TargetName="bd" Property="Background" Value="#1E1E22"/><Setter TargetName="mark" Property="Visibility" Value="Visible"/><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="LevelBtn" TargetType="RadioButton">
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Foreground" Value="#A1A1AA"/><Setter Property="FontSize" Value="14"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RadioButton">
    <Border x:Name="bd" Padding="6,11" CornerRadius="9" Background="Transparent" BorderBrush="Transparent" BorderThickness="1" Margin="2">
      <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
    </Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bd" Property="Background" Value="#1A1A1E"/><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
      <Trigger Property="IsChecked" Value="True"><Setter TargetName="bd" Property="Background" Value="#26262B"/><Setter TargetName="bd" Property="BorderBrush" Value="#FF6B1A"/><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
'@

$script:RowXaml = @'
<Border @NS@ Style="{DynamicResource RowCard}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="6"/><ColumnDefinition Width="*"/><ColumnDefinition Width="250"/></Grid.ColumnDefinitions>
    <Rectangle x:Name="Bar" Width="4" RadiusX="2" RadiusY="2" Fill="Transparent" HorizontalAlignment="Left" Margin="0,2,0,2"/>
    <StackPanel Grid.Column="1" Margin="14,0,22,0" VerticalAlignment="Center">
      <TextBlock x:Name="Lbl" FontSize="14.5" FontWeight="SemiBold" Foreground="#F2F2F3" TextWrapping="Wrap"/>
      <TextBlock x:Name="Abt" TextWrapping="Wrap" FontSize="12.5" Foreground="#A1A1AA" Margin="0,3,0,0"/>
      <TextBlock x:Name="Whn" TextWrapping="Wrap" FontSize="11.5" Foreground="#A1A1AA" Margin="0,5,0,0"/>
      <TextBlock x:Name="Warn" TextWrapping="Wrap" FontSize="12" Foreground="#FFB547" Margin="0,4,0,0" Visibility="Collapsed"/>
    </StackPanel>
    <ComboBox x:Name="Cmb" Grid.Column="2" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@

# Şemadaki sayfalar. Eski bir motorun şemasında yoksa: "picture" ve "untested" bölümleri iki sayfa olur. Hiçbir sayfada geçmeyen
# ayar Gelişmiş'in sonuna eklenir, kaybolmaz.
function Get-Sheets {
    $sch = $script:Schema
    if ($sch.PSObject.Properties.Name -contains 'Sheets' -and $sch.Sheets) { return $sch.Sheets }
    $out = New-Object System.Collections.ArrayList
    $seen = @{}
    foreach ($s in @($sch.Raw.sheets | Where-Object { $_ })) {
        $groups = New-Object System.Collections.ArrayList
        foreach ($g in $s.groups) {
            $keys = @($g.keys | ForEach-Object { [string]$_ } | Where-Object { $sch.ByKey.ContainsKey($_) })
            foreach ($k in $keys) { $seen[$k] = $true }
            if ($keys.Count) { [void]$groups.Add([pscustomobject]@{ Name = [string]$g.tr; Keys = $keys }) }
        }
        [void]$out.Add([pscustomobject]@{ Id = [string]$s.id; Name = [string]$s.tr; About = [string]$s.about_tr; Groups = $groups })
    }
    if (-not $out.Count) {
        foreach ($p in @(@('graphics', 'Grafik', 'picture', 'Görüntü'), @('advanced', 'Gelişmiş', 'untested', 'Az denenmiş ayarlar'))) {
            $keys = @($sch.Settings | Where-Object { [string]$_.page -eq $p[2] } | ForEach-Object { [string]$_.key })
            foreach ($k in $keys) { $seen[$k] = $true }
            [void]$out.Add([pscustomobject]@{ Id = $p[0]; Name = $p[1]; About = ''; Groups = @([pscustomobject]@{ Name = $p[3]; Keys = $keys }) })
        }
    }
    $rest = @($sch.Settings | ForEach-Object { [string]$_.key } | Where-Object { -not $seen.ContainsKey($_) })
    if ($rest.Count) {
        $last = $out[$out.Count - 1]
        $last.Groups = @($last.Groups) + [pscustomobject]@{ Name = 'Diğer'; Keys = $rest }
    }
    $sch | Add-Member -NotePropertyName Sheets -NotePropertyValue @($out) -Force
    return $sch.Sheets
}

function Get-Levels { return @($script:Schema.Raw.levels | Where-Object { $_ }) }

# Sayfaların sekmeleri, ana pencerenin XAML'ındaki @SHEETS@ yerine.
function Get-SheetTabsXaml {
    $x = ''
    foreach ($s in (Get-Sheets)) {
        $levels = ''
        if ($s.Id -eq 'graphics' -and (Get-Levels).Count) {
            $levels = @'
                <Border Style="{StaticResource Card}" Padding="16,14" Margin="0,0,0,16">
                  <StackPanel>
                    <Grid Margin="4,0,4,8">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <TextBlock Text="Hazır seviye" FontSize="15" FontWeight="SemiBold"/>
                      <Button x:Name="LvConsole" Grid.Column="1" Content="Konsolun kendi görüntüsü" Style="{StaticResource LinkBtn}" VerticalAlignment="Center" ToolTip="Bütün kalite ayarlarını oyunun kendi değerine alır: seçili konsolun gerçek görüntüsü"/>
                    </Grid>
                    <Border Background="#0F0F12" BorderBrush="#232327" BorderThickness="1" CornerRadius="11" Padding="2"><UniformGrid x:Name="LvBar" Rows="1"/></Border>
                    <TextBlock x:Name="LvAbout" Style="{StaticResource Dim}" Margin="4,10,4,0"/>
                  </StackPanel>
                </Border>
'@
        }
        $x += (@'
            <TabItem Header="@NAME@" Style="{StaticResource SubTab}">
              <Grid Margin="40,16,30,8">
                <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
                <StackPanel>
@LEVELS@
                <Grid Margin="0,0,6,12">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="230"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                  <TextBlock x:Name="Sh_@ID@_Count" Style="{StaticResource Dim}" VerticalAlignment="Center" Margin="2,0,14,0"/>
                  <Grid Grid.Column="1" Margin="0,0,10,0" VerticalAlignment="Center"><TextBox x:Name="Sh_@ID@_Search" Tag="@ID@" ToolTip="Bu sayfada ayar ara"/><TextBlock x:Name="Sh_@ID@_Hint" Text="Ayar ara..." Foreground="#71717A" Margin="12,0,0,0" VerticalAlignment="Center" IsHitTestVisible="False"/></Grid>
                  <Button x:Name="Sh_@ID@_Reset" Tag="@ID@" Grid.Column="2" Content="Sayfayı sıfırla" Style="{StaticResource CyanBtn}" VerticalAlignment="Center"/>
                </Grid>
                </StackPanel>
                <Grid Grid.Row="1">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="246"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled"><StackPanel x:Name="Sh_@ID@_Nav" Margin="0,0,14,12"/></ScrollViewer>
                  <ScrollViewer x:Name="Sh_@ID@_View" Grid.Column="1" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled"><StackPanel x:Name="Sh_@ID@_List" Margin="0,0,6,16"/></ScrollViewer>
                </Grid>
              </Grid>
            </TabItem>
'@).Replace('@LEVELS@', $levels).Replace('@NAME@', (Esc $s.Name)).Replace('@ID@', $s.Id)
    }
    return $x
}

# Bir değerin Türkçe adı (şemadan); yoksa launcher'ın kendi karşılığı.
function Get-ValueName($Set, [string]$Value) {
    if ($Value -ceq 'default') { return 'Oyunun kendi değeri' }
    $names = @($Set.names_tr | Where-Object { $null -ne $_ })
    if ($names.Count -eq @($Set.choices).Count) {
        for ($i = 0; $i -lt $names.Count; $i++) { if ([string]$Set.choices[$i] -ceq $Value -and [string]$names[$i]) { return [string]$names[$i] } }
    }
    return Get-ValueGloss $Value
}

function Set-F10Items($Cmb, $Set) {
    $Cmb.Items.Clear()
    $link = Get-F10Link ([string]$Set.key)
    foreach ($v in (Get-F10Items $Set)) {
        if ($link -and -not $link.Map.Contains([string]$v)) { continue }
        $i = New-Object Windows.Controls.ComboBoxItem
        $i.Content = Get-ValueName $Set ([string]$v); $i.Tag = [string]$v; $i.ToolTip = [string]$v
        [void]$Cmb.Items.Add($i)
    }
}

# Başlatma ayarı bu satırın önüne geçiyor mu: { Text, Value } ya da $null. ($script:F10Locks: anahtar -> betik)
function Get-F10Lock([string]$Key) {
    if (-not $script:F10Locks -or -not $script:F10Locks.ContainsKey($Key)) { return $null }
    return & $script:F10Locks[$Key]
}

# Bazı ayarların başlatma dosyasında (options.ini) da karşılığı vardır ve oyun açılırken o kazanır. Böyle bir satır ikisini birden
# gösterir ve yazar: { Opt, Map (satırın değeri -> dosyadaki), Wins (dosyadaki hangi değerler kazanır; yoksa hep), Default }.
function Get-F10Link([string]$Key) {
    if ($script:F10Links -and $script:F10Links.ContainsKey($Key)) { return $script:F10Links[$Key] }
    return $null
}

# Ayarın gerçekten geçerli olacak değeri.
function Get-F10Shown([string]$Key) {
    $l = Get-F10Link $Key
    if ($l) {
        $o = [string]$script:St.OptCur[$l.Opt]
        if (-not $l.Wins -or @($l.Wins) -ccontains $o) {
            foreach ($v in @($l.Map.Keys)) { if ($v -cne 'default' -and [string]$l.Map[$v] -ceq $o) { return [string]$v } }
        }
    }
    return [string]$script:St.F10Cur[$Key]
}

function Get-F10Default([string]$Key) {
    $l = Get-F10Link $Key
    if ($l) { return [string]$l.Default }
    return 'default'
}

function Test-F10Apart([string]$Key) {
    $v = Get-F10Shown $Key
    return ($v -cne 'default' -and $v -cne (Get-F10Default $Key))
}

function Set-F10Cur([string]$Key, [string]$Value) {
    $script:St.F10Cur[$Key] = $Value
    $l = Get-F10Link $Key
    if ($l -and $l.Map.Contains($Value)) { $script:St.OptCur[$l.Opt] = [string]$l.Map[$Value]; return $true }
    return $false
}

# options.ini'deki bir ayar değişti: onu gösteren satır da yenilenir.
function Update-LinkedRows {
    if (-not $script:F10Links) { return }
    foreach ($k in @($script:F10Links.Keys)) { if ($script:F10Rows.ContainsKey($k)) { Update-F10Row $k } }
    Update-Levels
}

function New-F10Row($Set) {
    $key = [string]$Set.key
    $row = New-Xaml ($script:RowXaml.Replace('@NS@', $script:NS))
    $t = Get-SettingText $Set
    $w = Get-WhenText $Set
    $row.FindName('Lbl').Text = $t.Label
    $row.FindName('Abt').Text = $t.About
    $wt = $row.FindName('Whn'); $wt.Text = $w.Text; $wt.Foreground = $script:Win.FindResource($w.Brush)
    $cmb = $row.FindName('Cmb')
    $cmb.Tag = $key
    $row.ToolTip = New-Tooltip ("{0}`n{1}`nÖzgün adı: {2}   ({3})" -f $t.Label, $t.About, [string]$Set.label, $key)
    Set-F10Items $cmb $Set
    $cmb.Add_SelectionChanged({ param($snd, $ea)
        if ($script:Loading) { return }
        Invoke-Guard {
            $sel = $snd.SelectedItem
            if (-not $sel) { return }
            Set-F10Value ([string]$snd.Tag) ([string]$sel.Tag)
        }
    })
    $script:F10Rows[$key] = @{ Row = $row; Combo = $cmb; Bar = $row.FindName('Bar'); Warn = $row.FindName('Warn'); Set = $Set
        Search = (($t.Label + ' ' + $key + ' ' + $t.About + ' ' + [string]$Set.label).ToLower($script:Tr)) }
    return $row
}

function Set-F10Value([string]$Key, [string]$Value) {
    $both = Set-F10Cur $Key $Value
    if ($both) { Sync-Options }
    Update-F10Row $Key
    Update-Levels
    Update-Dirty
    $set = $script:Schema.ByKey[$Key]
    Set-Status ("{0}: {1} (Kaydet'e basınca yazılır)" -f (Get-SettingText $set).Label, (Get-ValueName $set $Value)) 'info'
}

function Update-F10Row([string]$Key) {
    $r = $script:F10Rows[$Key]
    if (-not $r) { return }
    $cur = Get-F10Shown $Key
    $lock = Get-F10Lock $Key
    $was = $script:Loading; $script:Loading = $true
    try {
        $ok = Select-ComboValue $r.Combo $cur
        if (-not $ok -and $Key -eq 'game_language') {
            Set-F10Items $r.Combo $r.Set
            $ok = Select-ComboValue $r.Combo $cur
        }
    } finally { $script:Loading = $was }
    $r.Combo.IsEnabled = -not $lock
    $link = Get-F10Link $Key
    $mod = ([string]$script:St.F10Cur[$Key] -cne [string]$script:St.F10Orig[$Key]) -or ($link -and [string]$script:St.OptCur[$link.Opt] -cne [string]$script:St.OptOrig[$link.Opt])
    $r.Bar.Fill = if ($mod) { $script:Win.FindResource('Pink') } else { [Windows.Media.Brushes]::Transparent }
    $warn = ''
    if (-not $ok) { $warn = "Dosyadaki değer '$cur' bu motorun seçenekleri arasında yok; bir değer seçersen düzelir." }
    if ($Key -eq 'game_language' -and $script:TrState -eq 'none') { $warn = 'Türkçe seçeneği için TR yama kurulu olmalı (Çalışma dosyaları sayfası).' }
    if ($lock) { $warn = $lock }
    if ($warn) { $r.Warn.Text = $warn; $r.Warn.Visibility = 'Visible' } else { $r.Warn.Visibility = 'Collapsed' }
}

function Sync-F10Rows { foreach ($k in @($script:F10Rows.Keys)) { Update-F10Row $k }; Update-Levels }

function Initialize-F10Lists {
    $u = $script:UI
    $script:F10Rows = @{}; $script:ShGroups = @{}; $script:ShPick = @{}
    foreach ($s in (Get-Sheets)) {
        $nav = $u["Sh_$($s.Id)_Nav"]; $list = $u["Sh_$($s.Id)_List"]
        $nav.Children.Clear(); $list.Children.Clear()
        $all = New-Object System.Collections.ArrayList
        $i = 0
        foreach ($g in $s.Groups) {
            $box = New-Object Windows.Controls.StackPanel; $box.Margin = '0,0,0,12'
            $h = New-Object Windows.Controls.TextBlock; $h.Text = $g.Name; $h.Style = $script:Win.FindResource('H1'); $h.Margin = '2,4,0,10'
            [void]$box.Children.Add($h)
            foreach ($k in $g.Keys) { [void]$box.Children.Add((New-F10Row $script:Schema.ByKey[$k])) }
            $box.Visibility = 'Collapsed'
            [void]$list.Children.Add($box)
            $rb = New-Object Windows.Controls.RadioButton
            $rb.Style = $script:Win.FindResource('GroupNav'); $rb.Content = $g.Name; $rb.GroupName = "sh_$($s.Id)"; $rb.Tag = ''
            $rb.DataContext = [pscustomobject]@{ Sheet = $s.Id; At = $i }
            $rb.Add_Checked({ param($snd, $ea) Invoke-Guard { Show-SheetGroup ([string]$snd.DataContext.Sheet) ([int]$snd.DataContext.At) } })
            [void]$nav.Children.Add($rb)
            [void]$all.Add([pscustomobject]@{ Name = $g.Name; Box = $box; Nav = $rb; Keys = @($g.Keys) })
            $i++
        }
        $script:ShGroups[$s.Id] = $all
        $script:ShPick[$s.Id] = 0
        if ($all.Count) { $all[0].Nav.IsChecked = $true }
        $u["Sh_$($s.Id)_Search"].Add_TextChanged({ param($snd, $ea) Invoke-Guard {
            $id = [string]$snd.Tag
            $script:UI["Sh_${id}_Hint"].Visibility = $(if ($snd.Text) { 'Collapsed' } else { 'Visible' })
            Show-SheetSearch $id $snd.Text } })
        $u["Sh_$($s.Id)_Reset"].Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-SheetReset ([string]$snd.Tag) } })
    }
    Initialize-Levels
    Sync-F10Rows
}

function Show-SheetGroup([string]$Id, [int]$At) {
    $script:ShPick[$Id] = $At
    $u = $script:UI
    if ($u["Sh_${Id}_Search"].Text) { $u["Sh_${Id}_Search"].Text = ''; return }   # (arama silinince grup gösterilir)
    $all = $script:ShGroups[$Id]
    for ($i = 0; $i -lt $all.Count; $i++) {
        $all[$i].Box.Visibility = $(if ($i -eq $At) { 'Visible' } else { 'Collapsed' })
        foreach ($k in $all[$i].Keys) { $script:F10Rows[$k].Row.Visibility = 'Visible' }
    }
    $u["Sh_${Id}_View"].ScrollToTop()
}

function Show-SheetSearch([string]$Id, [string]$Text) {
    $q = $Text.Trim().ToLower($script:Tr)
    if (-not $q) { Show-SheetGroup $Id ([int]$script:ShPick[$Id]); return }
    foreach ($g in $script:ShGroups[$Id]) {
        $n = 0
        foreach ($k in $g.Keys) {
            $hit = $script:F10Rows[$k].Search.Contains($q)
            $script:F10Rows[$k].Row.Visibility = $(if ($hit) { 'Visible' } else { 'Collapsed' })
            if ($hit) { $n++ }
        }
        $g.Box.Visibility = $(if ($n) { 'Visible' } else { 'Collapsed' })
    }
    $script:UI["Sh_${Id}_View"].ScrollToTop()
}

function Reset-F10Page([string]$Id) {
    $n = 0
    foreach ($g in $script:ShGroups[$Id]) {
        foreach ($k in $g.Keys) {
            $d = Get-F10Default $k
            if (Test-F10Apart $k) { $n++ } elseif ([string]$script:St.F10Cur[$k] -ceq 'default') { continue }
            [void](Set-F10Cur $k $d)
        }
    }
    Sync-Options; Sync-F10Rows; Update-Dirty
    return $n
}

function Invoke-SheetReset([string]$Id) {
    $name = @(Get-Sheets | Where-Object { $_.Id -eq $Id })[0].Name
    $r = Show-Dialog "$name sayfasını sıfırla" 'Bu sayfadaki bütün ayarlar oyunun kendi değerine döner. Kaydet''e basana kadar dosyaya yazılmaz.' @() @('Sıfırla', 'Vazgeç')
    if ($r -eq 0) { $n = Reset-F10Page $Id; Set-Status "$name sayfasında $n ayar oyunun kendi değerine alındı (Kaydet'e basınca yazılır)." 'info' }
}

# ---- Hazır seviyeler ------------------------------------------------------------------------------------------
# Seviyenin bu motorda olan ve başlatma ayarının önüne geçmediği anahtarları.
function Get-LevelKeys {
    $l = @(Get-Levels)
    if (-not $l.Count) { return @() }
    return @($l[0].values.PSObject.Properties.Name | Where-Object { $script:Schema.ByKey.ContainsKey($_) -and -not (Get-F10Lock $_) })
}

# Ayarlar hangi seviyenin aynısı; hiçbiri değilse seviye sayısı (Özel).
function Get-LevelNow {
    $levels = @(Get-Levels); $keys = @(Get-LevelKeys)
    if ($keys.Count) {
        for ($i = 0; $i -lt $levels.Count; $i++) {
            $same = $true
            foreach ($k in $keys) { if ([string]$script:St.F10Cur[$k] -cne [string]$levels[$i].values.$k) { $same = $false; break } }
            if ($same) { return $i }
        }
    }
    return $levels.Count
}

function Get-OwnLevelPath { return (Join-Path (Split-Path -Parent $script:F10Path) 'grafik-ozel.ini') }

function Save-OwnLevel {
    $o = "; Kendi grafik ayarların. Hazır bir seviye seçilince buraya yazılır, Özel seçilince geri gelir.`r`n"
    foreach ($k in (Get-LevelKeys)) { $o += "$k = $($script:St.F10Cur[$k])`r`n" }
    $p = Get-OwnLevelPath
    $d = Split-Path -Parent $p
    if (-not (Test-Path -LiteralPath $d)) { [void](New-Item -ItemType Directory -Force $d) }
    [IO.File]::WriteAllText($p, $o, (New-Object Text.UTF8Encoding($false)))
}

function Read-OwnLevel {
    $m = [ordered]@{}
    $p = Get-OwnLevelPath
    if (-not (Test-Path -LiteralPath $p)) { return $m }
    $keys = @(Get-LevelKeys)
    foreach ($e in (Get-IniEntries (Read-IniFile $p).Lines)) {
        if ($keys -ccontains $e.Key -and (Test-F10Value $script:Schema $e.Key $e.Value)) { $m[$e.Key] = $e.Value }
    }
    return $m
}

# Değerleri verir; kaç ayarın değiştiğini döndürür.
function Set-LevelValues($Values) {
    $apart = @(Get-LevelKeys | Where-Object { [string]$script:St.F10Cur[$_] -cne 'default' }).Count
    if ((Get-LevelNow) -eq (Get-Levels).Count -and $apart) { Save-OwnLevel }
    $n = 0
    foreach ($k in @($Values.Keys)) {
        $v = [string]$Values[$k]
        if (-not (Test-F10Value $script:Schema $k $v)) { Write-Log "seviye: $k = $v bu motorda yok"; continue }
        if ([string]$script:St.F10Cur[$k] -cne $v) { $script:St.F10Cur[$k] = $v; $n++ }
    }
    Sync-F10Rows; Update-Dirty
    if ($script:UI.ContainsKey('QcRt')) { Sync-RtCombo }
    return $n
}

function Set-Level([int]$At) {
    $levels = @(Get-Levels)
    $now = Get-LevelNow
    if ($At -lt $levels.Count) {
        $v = [ordered]@{}
        foreach ($k in (Get-LevelKeys)) { $v[$k] = [string]$levels[$At].values.$k }
        $n = Set-LevelValues $v
        Set-Status ("Görüntü seviyesi: {0}. {1}" -f [string]$levels[$At].tr, $(if ($n) { "$n ayar değişti (Kaydet'e basınca yazılır)." } else { 'Zaten açık.' })) 'info'
        return
    }
    $own = Read-OwnLevel
    if ($now -eq $levels.Count -or -not $own.Count) {
        Update-Levels
        Set-Status 'Özel: aşağıdaki ayarları istediğin gibi değiştir.' 'info'
        return
    }
    $n = Set-LevelValues $own
    Set-Status "Özel: kendi ayarların geri geldi, $n ayar değişti (Kaydet'e basınca yazılır)." 'info'
}

function Set-ConsoleLevel {
    $v = [ordered]@{}
    foreach ($k in (Get-LevelKeys)) { $v[$k] = 'default' }
    $n = Set-LevelValues $v
    Set-Status ("Konsolun kendi görüntüsü: {0}" -f $(if ($n) { "$n ayar oyunun kendi değerine döndü (Kaydet'e basınca yazılır)." } else { 'zaten öyle.' })) 'info'
}

# Kartın kendi belleği (GB); bilinmiyorsa 0.
function Get-CardGb {
    if ($script:Sys -and $script:Sys.MainGpu -and $script:Sys.MainGpu.VramBytes) { return [double]$script:Sys.MainGpu.VramBytes / 1GB }
    if ($null -eq $script:CardGb) {
        $script:CardGb = 0.0
        foreach ($p in @(Get-ItemProperty -Path 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\[0-9]*' -Name 'HardwareInformation.qwMemorySize' -ErrorAction SilentlyContinue)) {
            $q = $p.'HardwareInformation.qwMemorySize'
            if ($q -is [byte[]]) { $q = [BitConverter]::ToUInt64(([byte[]]($q + (New-Object byte[] 8))), 0) }
            if ([double]$q / 1GB -gt $script:CardGb) { $script:CardGb = [double]$q / 1GB }
        }
    }
    return $script:CardGb
}

# Bir seviyenin sorusu: başlığı, açıklaması ve ne olacağı. Değişecek bir şey yoksa boş. $At: seviye, seviye sayısı (Özel) ya da -1 (konsolun kendisi).
function Get-LevelQuestion([int]$At) {
    $levels = @(Get-Levels); $keys = @(Get-LevelKeys); $now = Get-LevelNow
    $to = [ordered]@{}
    if ($At -lt 0) { foreach ($k in $keys) { $to[$k] = 'default' } }
    elseif ($At -lt $levels.Count) { foreach ($k in $keys) { $to[$k] = [string]$levels[$At].values.$k } }
    elseif ($now -ne $levels.Count) { $to = Read-OwnLevel }
    $n = @($to.Keys | Where-Object { [string]$script:St.F10Cur[$_] -cne [string]$to[$_] }).Count
    if (-not $n) { return $null }
    $points = @("$n ayar değişir. Kaydet'e basınca yazılır; Geri al ile vazgeçebilirsin.")
    if ($At -lt 0) { $title = 'Konsolun görüntüsüne dönülsün mü?'; $text = 'Bütün kalite ayarları, seçtiğin konsoldaki değerine döner.' }
    elseif ($At -lt $levels.Count) {
        $title = "$([string]$levels[$At].tr) uygulansın mı?"; $text = [string]$levels[$At].about_tr
        $needs = [double]$levels[$At].needs_gb; $card = Get-CardGb
        if ($needs -and $card -and ($card + 0.6) -lt $needs) { $points += ('Dikkat: kartında {0:N0} GB bellek var, bu seviye {1:N0} GB ister. FPS çok düşebilir, oyun kapanabilir.' -f $card, $needs) }
    }
    else { $title = 'Kendi ayarların geri gelsin mi?'; $text = 'Bir seviye seçmeden önceki grafik ayarların geri yüklenir.' }
    if ($now -eq $levels.Count -and $At -ne $levels.Count -and @($keys | Where-Object { [string]$script:St.F10Cur[$_] -cne 'default' }).Count) { $points += "Şu anki ayarların saklanır: Özel'e basınca geri gelir." }
    return [pscustomobject]@{ Title = $title; Text = $text; Points = $points }
}

# Bir seviyeye basıldı: önce sorulur.
function Request-Level([int]$At) {
    $q = Get-LevelQuestion $At
    if ($q -and (Show-Dialog $q.Title $q.Text $q.Points @('Evet, uygula', 'Vazgeç')) -ne 0) {
        Update-Levels
        Set-Status 'Vazgeçildi, hiçbir ayar değişmedi.' 'info'
        return
    }
    if ($At -lt 0) { Set-ConsoleLevel } else { Set-Level $At }
}

function New-LevelContent([string]$Name, [int]$Lit) {
    $sp = New-Object Windows.Controls.StackPanel
    $bars = New-Object Windows.Controls.StackPanel; $bars.Orientation = 'Horizontal'; $bars.HorizontalAlignment = 'Center'; $bars.Height = 16; $bars.Margin = '0,0,0,7'
    for ($i = 0; $i -lt 5; $i++) {
        $r = New-Object Windows.Shapes.Rectangle
        $r.Width = 5; $r.Height = 4 + 3 * $i; $r.RadiusX = 1.5; $r.RadiusY = 1.5; $r.Margin = '1.5,0,1.5,0'; $r.VerticalAlignment = 'Bottom'
        $r.Fill = $script:Win.FindResource($(if ($Lit -lt 0) { 'Orange' } elseif ($i -le $Lit) { 'Accent' } else { 'Purple' }))
        if ($Lit -lt 0) { $r.Height = @(9, 14, 6, 12, 8)[$i] }
        [void]$bars.Children.Add($r)
    }
    $t = New-Object Windows.Controls.TextBlock; $t.Text = $Name; $t.HorizontalAlignment = 'Center'
    [void]$sp.Children.Add($bars); [void]$sp.Children.Add($t)
    return $sp
}

function Initialize-Levels {
    $u = $script:UI
    if (-not $u.ContainsKey('LvBar')) { return }
    $u.LvBar.Children.Clear()
    $names = @(Get-Levels | ForEach-Object { [string]$_.tr }) + 'Özel'
    for ($i = 0; $i -lt $names.Count; $i++) {
        $rb = New-Object Windows.Controls.RadioButton
        $rb.Style = $script:Win.FindResource('LevelBtn'); $rb.GroupName = 'lv'; $rb.Tag = $i
        $rb.Content = New-LevelContent $names[$i] $(if ($i -eq $names.Count - 1) { -1 } else { $i })
        $rb.Add_Click({ param($snd, $ea) Invoke-Guard { Request-Level ([int]$snd.Tag) } })
        [void]$u.LvBar.Children.Add($rb)
    }
    $u.LvConsole.Add_Click({ param($snd, $ea) Invoke-Guard { Request-Level (-1) } })
}

# Seçili seviye, açıklaması, grupların yanındaki "kaç ayar oyunun değerinde değil" sayıları.
function Update-Levels {
    $u = $script:UI
    if (-not $script:ShGroups) { return }
    foreach ($id in @($script:ShGroups.Keys)) {
        $all = 0; $set = 0
        foreach ($g in $script:ShGroups[$id]) {
            $n = @($g.Keys | Where-Object { Test-F10Apart $_ }).Count
            $g.Nav.Tag = $(if ($n) { "$n" } else { '' })
            $all += $g.Keys.Count; $set += $n
        }
        $u["Sh_${id}_Count"].Text = "$all ayar, $(if ($set) { "$set tanesi değiştirilmiş" } else { 'hepsi oyunun kendi değerinde' })."
    }
    if (-not $u.ContainsKey('LvBar') -or -not $u.LvBar.Children.Count) { return }
    $levels = @(Get-Levels); $now = Get-LevelNow
    $u.LvBar.Children[$now].IsChecked = $true
    if ($now -lt $levels.Count) { $u.LvAbout.Text = [string]$levels[$now].about_tr; return }
    $apart = @(Get-LevelKeys | Where-Object { [string]$script:St.F10Cur[$_] -cne 'default' }).Count
    $con = "Xbox Series $(if ([string]$script:St.OptCur['console'] -in 'x', 'series-x') { 'X' } else { 'S' })"
    $u.LvAbout.Text = if ($apart) { "Kendi seçimin: $apart kalite ayarı değiştirilmiş, gerisi $con değerinde." } else { "Bütün kalite ayarları oyunun kendi değerinde: gerçek $con görüntüsü." }
}
