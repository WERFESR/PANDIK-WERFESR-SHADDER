# PANDİK Launcher Native - GTA VI'ın PC (native) sürümü. "PANDIK Launcher Native.bat" ile açılır.
#
# Görünüm, ayar sayfaları, seviyeler, tuş atama ve shader kartı Port launcher'ından gelir (launcher.ps1 -AsLibrary); burada yalnız
# Native'e özgü olan var: başlatma ayarları (native-secenekler.json), motorun hazırlama ekranı, kayıtlar ve dosyalar sayfası.
#   -SelfTest            pencere açmadan dener.   -RenderPng <klasör>  sayfaları PNG'ye çizer.   -PackageRoot <yol>  paket klasörü.
param([switch]$SelfTest, [string]$RenderPng, [string]$PackageRoot)
$ErrorActionPreference = 'Stop'
# (launcher.ps1 aynı adlı parametreleriyle bunların üstüne yazar.)
$NtAsked = @{ Test = [bool]$SelfTest; Png = $RenderPng; Root = $PackageRoot }
. (Join-Path $PSScriptRoot 'launcher.ps1') -AsLibrary -PackageRoot $NtAsked.Root
. (Join-Path $PSScriptRoot 'native.ps1')
. (Join-Path $PSScriptRoot 'native-oneri.ps1')
Initialize-NativePaths $script:Root
Read-NativeDefs
$script:LogPath = Join-Path ([IO.Path]::GetTempPath()) 'pandik-native-launcher.log'

# =====================================================================================================
#  Port launcher'ının dosyaları ve işlevleri yerine Native'inkiler
# =====================================================================================================
$script:F10Path = $script:NtSettings
$script:MsDefs = @()
$script:MsPath = Join-Path $script:NtData '7952987A\menu_style.ini'
$script:OptPath = $script:NtOptPath
$script:OptDefaultPath = $script:NtOptDefaultPath
$script:OptDefaults = [ordered]@{}
foreach ($d in $script:NtDefs) { $script:OptDefaults[[string]$d.id] = [string]$d.default }
$script:F10Links = @{}
$script:SdClosely = 'closely'
$script:ControlText['Walk'] = @{ Label = 'Yavaş yürü'; About = 'Basılı tutarken karakter koşmaz, yürür.' }

function Import-Schema {
    $p = Join-Path $script:BinDir 'native-sema.json'
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    $obj = [IO.File]::ReadAllText($p, [Text.Encoding]::UTF8) | ConvertFrom-Json
    $byKey = @{}
    foreach ($s in $obj.settings) { $byKey[[string]$s.key] = $s }
    return [pscustomobject]@{ Raw = $obj; Source = 'native'; Settings = @($obj.settings); ByKey = $byKey; Keyboard = @($obj.controls.controls)
        CtlSettings = @($obj.controls.settings | ForEach-Object { [string]$_ }); Keys = @($obj.controls.keys | ForEach-Object { [string]$_ }) }
}
function Set-CtlMode { $script:CtlMode = 'bindings'; $script:CtlPath = $script:NtBindings }
function Test-OptValue([string]$Key, [string]$Value) { return (Test-NativeOption $Key $Value) }
function Get-OptLabel([string]$Key) { $d = $script:NtById[$Key]; if ($d) { return [string]$d.label }; return $Key }
function Get-TrState { return 'none' }
function Get-GameRunning { return ((Get-NativeRunning) -eq 'game') }
function Update-FpsView { }
function Sync-RtCombo { }

# Shader kartı (shader.ps1): Native'in kendi komutu ve dosyaları.
function Get-ShaderLogPath { return $script:NtShaderLog }
function Get-ShaderStopPath { return $script:NtShaderStop }
function Get-ShaderKeepPath { return (Join-Path $script:NtLogs 'shader-durum.json') }
function Test-ShaderWork { return (Test-NativeShaderWork) }
function Get-ShaderReason([string]$Why) { return (Get-NativeReason $Why) }
function Start-ShaderProcess([string]$What) {
    return (Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -WorkingDirectory $script:Root -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $script:BinDir 'native-baslat.ps1') + '"'), '-Shaders', $What, '-PackageRoot', ('"' + $script:Root + '"')))
}

# Değişikliğin değeri, onay penceresinde yazdığı adla (başlatma ayarları da).
function Get-ChangeValue($Change, [string]$Value) {
    if ($Change.Kind -eq 'opt') { return (Get-NtValueName $script:NtById[[string]$Change.Key] $Value) }
    return (Get-ValueName $script:Schema.ByKey[[string]$Change.Key] $Value)
}
function Get-NtValueName($Def, [string]$Value) {
    switch ([string]$Def.type) {
        'bool' { return $(if ($Value -eq '1') { 'Açık' } else { 'Kapalı' }) }
        'choice' { foreach ($c in $Def.choices) { if ([string]$c[0] -ceq $Value) { return [string]$c[1] } }; return $Value }
        'number' { return $(if ($Value -eq '') { 'otomatik' } else { "$Value $($Def.unit)" }) }
        default { return $(if ($Value -eq '') { 'varsayılan' } else { $Value }) }
    }
}

# =====================================================================================================
#  Pencere
# =====================================================================================================
$script:NtKontrol = ([regex]::Match($script:MainXaml, '(?s)<TabItem Header="Kontroller".*?</TabItem>').Value).Replace('bin\bindings.ini', 'data-native\bindings.ini')
# Başarımlar sayfası da Port'unki; yalnız ayarın yeri başka.
$script:NtTrophy = [regex]::Replace([regex]::Match($script:MainXaml, '(?s)<!-- =+ 7\. BASARIMLAR =+ -->.*?</TabItem>').Value, '(?<=Text="Başarımlar"/>\s*<TextBlock Style="\{StaticResource Dim\}"[^>]*Text=")[^"]*', 'GTA VI''ın 55 kupası (PlayStation listesi). Kayıt açıkken oyunun kazandığını söylediği başarımlar burada görünür; Port''un ve Native''in kayıtları birlikte sayılır.')
$script:NtFoot = [regex]::Match($script:MainXaml, '(?s)<!-- Alt serit.*?</Border>\s*</Grid>\s*</Window>').Value -replace '(?s)</Grid>\s*</Window>$', ''
# (Alt şeritteki FPS tahmini yalnız Port'undur.)
$script:NtFoot = $script:NtFoot.Replace('<Border x:Name="FpsBarPill"', '<Border x:Name="FpsBarPill" Visibility="Collapsed"')

$script:NtXaml = @'
<Window @NS@ Title="PANDİK Native - GTA VI" Width="1240" Height="820" MinWidth="1100" MinHeight="700"
        WindowStartupLocation="CenterScreen" Background="#0C0C0E" FontFamily="Segoe UI" FontSize="13" Foreground="#F2F2F3"
        UseLayoutRounding="True" SnapsToDevicePixels="True" TextOptions.TextFormattingMode="Display">
  <Window.Resources>@RES@</Window.Resources>
  <Grid x:Name="Root" TextElement.Foreground="#F2F2F3" Background="#0C0C0E">
    <Grid.RowDefinitions><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
    <TabControl x:Name="Tabs" Grid.Row="0">
      <TabControl.Tag>
        <Border Margin="14,0,14,18" Background="#141417" BorderBrush="#1E1E22" BorderThickness="1" CornerRadius="10" Padding="14,11">
          <Grid>
            <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
            <StackPanel>
              <TextBlock x:Name="SideVer" FontWeight="Bold" FontSize="13" Foreground="#F2F2F3" TextTrimming="CharacterEllipsis"/>
              <TextBlock x:Name="SideSub" FontSize="11" Foreground="#71717A" Margin="0,2,8,0" TextTrimming="CharacterEllipsis"/>
            </StackPanel>
            <Button x:Name="BtnPkgOpen" Grid.Column="1" Content="Klasör" Style="{StaticResource LinkBtn}" VerticalAlignment="Center"/>
          </Grid>
        </Border>
      </TabControl.Tag>

      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 0 0 L 11 6.5 L 0 13 Z" Fill="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" VerticalAlignment="Center"/>
            <TextBlock Text="Oyna" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}"><Run Text="Native "/><Run Text="sürüm" Foreground="#FF6B1A"/></TextBlock>
            <TextBlock x:Name="PlayNote" Style="{StaticResource Dim}" Margin="0,6,0,0"/>
            <TextBlock x:Name="PlayTime" Style="{StaticResource Dim}" Margin="0,4,0,0" Visibility="Collapsed"/>

@SHADERS@

            <Grid Margin="0,26,0,0">
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
              <TextBlock Text="HIZLI AYARLAR" Style="{StaticResource Sec}"/>
              <Button x:Name="BtnAllSettings" Grid.Column="1" Content="Tüm ayarlar  →" Style="{StaticResource LinkBtn}" VerticalAlignment="Top"/>
            </Grid>
            <Border Style="{StaticResource Card}" Padding="20,4">
              <StackPanel>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Konsol" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Oyunun hangi Xbox gibi çalışacağı. Series S daha az ekran kartı belleği ister."/>
                    </StackPanel>
                    <Border Grid.Column="1" Style="{StaticResource SegBox}">
                      <StackPanel Orientation="Horizontal">
                        <RadioButton x:Name="QcS" Content="Series S" GroupName="qc" Tag="series-s"/>
                        <RadioButton x:Name="QcX" Content="Series X" GroupName="qc" Tag="series-x"/>
                      </StackPanel>
                    </Border>
                  </Grid>
                </Border>
                <StackPanel x:Name="QuickList"/>
              </StackPanel>
            </Border>

            <TextBlock Text="BU BİLGİSAYARA GÖRE" Style="{StaticResource Sec}" Margin="2,8,0,4"/>
            <TextBlock x:Name="OwnNote" Style="{StaticResource Dim}" Margin="2,0,0,12"/>
            <UniformGrid x:Name="OwnPanel" Columns="2"/>
            <TextBlock x:Name="OwnWarn" Foreground="{StaticResource Orange}" FontSize="12.5" TextWrapping="Wrap" Margin="2,0,0,12" Visibility="Collapsed"/>

            <TextBlock Text="TEQUILA'NIN HAZIR AYARLARI" Style="{StaticResource Sec}" Margin="2,8,0,4"/>
            <TextBlock Style="{StaticResource Dim}" Margin="2,0,0,12" Text="Motorun kendi hazır ayarları, bilgisayarına bakmaz. Karta tıkla: ne değişeceğini gösteririz, onaylarsan uygulanır ve kaydedilir. Çok düşükten çok yükseğe hazır seviyeler Ayarlar > Grafik'te."/>
            <UniformGrid x:Name="PresetPanel" Columns="3"/>

            <TextBlock Text="OYUN KAYITLARI" Style="{StaticResource Sec}" Margin="2,8,0,10"/>
            <Border Style="{StaticResource Card}">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                <StackPanel Margin="0,0,20,0">
                  <TextBlock x:Name="SaveTitle" FontSize="15" FontWeight="SemiBold" TextWrapping="Wrap"/>
                  <TextBlock x:Name="SaveText" Style="{StaticResource Dim}" Margin="0,3,0,0"/>
                </StackPanel>
                <CheckBox x:Name="SaveShared" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
              </Grid>
            </Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 0 3 L 16 3 M 0 9 L 16 9 M 0 15 L 16 15 M 5 1 L 5 5 M 11 7 L 11 11 M 7 13 L 7 17" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeStartLineCap="Round" StrokeEndLineCap="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Ayarlar" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <Grid>
          <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
          <StackPanel Margin="40,32,40,14">
            <TextBlock Style="{StaticResource PageTitle}" Text="Ayarlar"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,0" Text="Grafik, Oyun, Gelişmiş ve Kontroller oyundaki F10 menüsüyle aynı dosyalardır. Başlatma, oyun açılmadan verilen ayarlardır."/>
          </StackPanel>
          <TabControl x:Name="SetTabs" Grid.Row="1" Style="{StaticResource SubTabs}" Margin="4,0,0,0">
@SHEETS@
            @KONTROL@
            <TabItem Header="Başlatma" Style="{StaticResource SubTab}">
              <Grid Margin="40,16,30,8">
                <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
                <Grid Margin="0,0,6,12">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                  <TextBlock x:Name="NtCount" Style="{StaticResource Dim}" VerticalAlignment="Center" Margin="2,0,14,0"/>
                  <Button x:Name="NtReset" Grid.Column="1" Content="Sayfayı sıfırla" Style="{StaticResource CyanBtn}"/>
                </Grid>
                <Grid Grid.Row="1">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="246"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <StackPanel x:Name="NtNav" Margin="0,0,14,12"/>
                  <ScrollViewer x:Name="NtView" Grid.Column="1" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled"><StackPanel x:Name="NtList" Margin="0,0,6,16"/></ScrollViewer>
                </Grid>
              </Grid>
            </TabItem>
          </TabControl>
        </Grid>
      </TabItem>

      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 1 3 L 6 3 L 8 5 L 15 5 L 15 14 L 1 14 Z" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Dosyalar" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Dosyalar"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" Text="Native sürümün parçaları ve nerede durdukları. Port'un dosyalarına dokunmaz."/>
            <Border Style="{StaticResource Card}"><StackPanel>
              <TextBlock Text="MOTORUN DOSYALARI" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
              <Grid x:Name="FileGrid"><Grid.ColumnDefinitions><ColumnDefinition Width="230"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions></Grid>
            </StackPanel></Border>
            <Border Style="{StaticResource Card}"><StackPanel>
              <TextBlock Text="KLASÖRLER" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
              <Grid x:Name="PlaceGrid"><Grid.ColumnDefinitions><ColumnDefinition Width="230"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions></Grid>
              <WrapPanel Margin="0,12,0,0">
                <Button x:Name="BtnDataDir" Content="Kayıt ve ayar klasörü" Style="{StaticResource CyanBtn}" Margin="0,0,8,0"/>
                <Button x:Name="BtnCacheDir" Content="Shader klasörü" Style="{StaticResource CyanBtn}" Margin="0,0,8,0"/>
                <Button x:Name="BtnKeepDir" Content="Kayıt yedekleri" Style="{StaticResource CyanBtn}"/>
              </WrapPanel>
            </StackPanel></Border>
            <Border Style="{StaticResource Card}"><StackPanel>
              <TextBlock Text="KİM YAPTI" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
              <TextBlock Style="{StaticResource Dim}" Text="Native motor Tequila 0.7.1'dir (recompdev). O da Darner (TrustNo1), LarpSandwich Native (MochaMishu) ve Hustler (CoinTosser) projelerinden parçalar taşır. Hepsi GPL-3.0 lisanslıdır; lisanslar bin-native\licenses içinde. PANDİK'in eklediği: Türkçe menüler, F4 ve F10'un yeni görünümü, hazır seviyeler, shader analizi ve bu launcher."/>
            </StackPanel></Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 0.8 1 L 15.2 1 L 15.2 15 L 0.8 15 Z M 3.5 5 L 6.5 8 L 3.5 11 M 8.5 11 L 12.5 11" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" StrokeStartLineCap="Round" StrokeEndLineCap="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Günlük" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <Grid Margin="40,32,40,22">
          <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
          <Grid Margin="0,0,0,14">
            <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
            <StackPanel>
              <TextBlock Style="{StaticResource PageTitle}" Text="Günlük"/>
              <TextBlock x:Name="PkgText" Style="{StaticResource Dim}" Margin="0,6,0,0" TextTrimming="CharacterEllipsis"/>
            </StackPanel>
            <Button x:Name="BtnLogDir" Grid.Column="1" Content="Klasörü aç" Style="{StaticResource CyanBtn}" VerticalAlignment="Center" Margin="0,0,8,0"/>
            <Button x:Name="BtnLogRefresh" Grid.Column="2" Content="Yenile" Style="{StaticResource CyanBtn}" VerticalAlignment="Center" Margin="0,0,8,0"/>
            <Button x:Name="BtnLogs" Grid.Column="3" Content="Logları topla" Style="{StaticResource PinkBtn}" VerticalAlignment="Center" ToolTip="Son oyunun günlükleri, ayarlar ve sistem raporu masaüstüne tek zip olur. Kayıtlar girmez."/>
          </Grid>
          <TextBox x:Name="LogView" Grid.Row="1" Style="{StaticResource LogBox}" MinHeight="160"/>
        </Grid>
      </TabItem>

@TROPHY@
@MODS@
    </TabControl>

    @FOOT@

    <!-- Oyun açılırken: motorun hazırlığı burada görünür -->
    <Grid x:Name="StartView" Grid.RowSpan="2" Background="#F20C0C0E" Visibility="Collapsed">
      <Border Background="#141417" BorderBrush="#26262B" BorderThickness="1" CornerRadius="16" Padding="34,30" Width="620" VerticalAlignment="Center" HorizontalAlignment="Center">
        <StackPanel>
          <TextBlock x:Name="StTitle" FontSize="24" FontWeight="Bold" Foreground="White" TextWrapping="Wrap"/>
          <TextBlock x:Name="StText" Style="{StaticResource Dim}" FontSize="13.5" Margin="0,8,0,0"/>
          <TextBlock x:Name="StStep" FontSize="14" FontWeight="SemiBold" Margin="0,22,0,8" TextWrapping="Wrap"/>
          <Border Background="#0B0B0D" CornerRadius="5" Height="10"><Border x:Name="StFill" Background="{StaticResource Sunset}" CornerRadius="5" HorizontalAlignment="Left" Width="0"/></Border>
          <TextBlock x:Name="StCount" Style="{StaticResource Dim}" Margin="0,10,0,0"/>
          <TextBlock x:Name="StDoing" Style="{StaticResource Dim}" Margin="0,4,0,0"/>
          <StackPanel Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,24,0,0">
            <Button x:Name="StQuit" Content="Vazgeç" Style="{StaticResource CyanBtn}" Margin="0,0,8,0"/>
            <Button x:Name="StPlay" Content="Şimdi oyna" Style="{StaticResource PinkBtn}" Visibility="Collapsed"/>
          </StackPanel>
        </StackPanel>
      </Border>
    </Grid>
  </Grid>
</Window>
'@

# ---- Başlatma ayarlarının satırları -----------------------------------------------------------------------------
$script:NtRowXaml = @'
<Border @NS@ Style="{DynamicResource @STYLE@}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="6"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <Rectangle x:Name="Bar" Width="4" RadiusX="2" RadiusY="2" Fill="Transparent" HorizontalAlignment="Left" Margin="0,2,0,2"/>
    <StackPanel Grid.Column="1" Margin="@PAD@,0,22,0" VerticalAlignment="Center">
      <TextBlock x:Name="Lbl" FontSize="14.5" FontWeight="SemiBold" Foreground="#F2F2F3" TextWrapping="Wrap"/>
      <TextBlock x:Name="Abt" TextWrapping="Wrap" FontSize="12.5" Foreground="#A1A1AA" Margin="0,3,0,0"/>
      <TextBlock x:Name="Warn" TextWrapping="Wrap" FontSize="12" Foreground="#FFB547" Margin="0,4,0,0" Visibility="Collapsed"/>
    </StackPanel>
    <Grid x:Name="Box" Grid.Column="2" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@
$script:NtRows = @{}   # ayar -> satırları (aynı ayar hem hızlı ayarlarda hem listede olabilir)

function New-NtRow($Def, [switch]$Quick) {
    $id = [string]$Def.id
    $row = New-Xaml $script:NtRowXaml.Replace('@NS@', $script:NS).Replace('@STYLE@', $(if ($Quick) { 'QRow' } else { 'RowCard' })).Replace('@PAD@', $(if ($Quick) { '0' } else { '14' }))
    if ($Quick) { $row.Child.ColumnDefinitions[0].Width = '0' }
    $row.FindName('Lbl').Text = [string]$Def.label
    $row.FindName('Abt').Text = [string]$Def.hint
    $box = $row.FindName('Box')
    $r = @{ Row = $row; Bar = $row.FindName('Bar'); Warn = $row.FindName('Warn'); Def = $Def; Control = $null }
    switch ([string]$Def.type) {
        'bool' {
            $c = New-Object Windows.Controls.CheckBox; $c.Style = $script:Win.FindResource('Toggle'); $c.Tag = $id
            $c.Add_Click({ param($snd, $ea) Invoke-Guard { Set-NtOption ([string]$snd.Tag) $(if ($snd.IsChecked) { '1' } else { '0' }) } })
        }
        'choice' {
            $c = New-Object Windows.Controls.ComboBox; $c.Width = 250; $c.Tag = $id
            foreach ($x in $Def.choices) { $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = [string]$x[1]; $i.Tag = [string]$x[0]; [void]$c.Items.Add($i) }
            $c.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading -or -not $snd.SelectedItem) { return }
                Invoke-Guard { Set-NtOption ([string]$snd.Tag) ([string]$snd.SelectedItem.Tag) } })
        }
        default {
            $c = New-Object Windows.Controls.TextBox; $c.Tag = $id; $c.Width = $(if ([string]$Def.type -eq 'path') { 330 } else { 120 })
            $c.Add_TextChanged({ param($snd, $ea) if ($script:Loading) { return } Invoke-Guard { Set-NtOption ([string]$snd.Tag) $snd.Text.Trim() -Typing } })
        }
    }
    if ([string]$Def.type -in 'number', 'path') {
        $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'
        [void]$sp.Children.Add($c)
        if ([string]$Def.type -eq 'number') {
            $t = New-Object Windows.Controls.TextBlock; $t.Text = [string]$Def.unit; $t.Margin = '10,0,0,0'; $t.Width = 24; $t.VerticalAlignment = 'Center'; $t.Foreground = $script:Win.FindResource('TextDim')
            [void]$sp.Children.Add($t)
        } else {
            $b = New-Object Windows.Controls.Button; $b.Style = $script:Win.FindResource('CyanBtn'); $b.Content = 'Seç'; $b.Margin = '8,0,0,0'; $b.Tag = $id
            $b.Add_Click({ param($snd, $ea) Invoke-Guard { Select-NtPath ([string]$snd.Tag) } })
            [void]$sp.Children.Add($b)
        }
        [void]$box.Children.Add($sp)
    } else { [void]$box.Children.Add($c) }
    $r.Control = $c
    if (-not $script:NtRows.ContainsKey($id)) { $script:NtRows[$id] = New-Object System.Collections.ArrayList }
    [void]$script:NtRows[$id].Add($r)
    return $row
}

function Select-NtPath([string]$Id) {
    if ($Id -eq 'mfgUnlocker') {
        $d = New-Object Windows.Forms.OpenFileDialog; $d.Filter = 'MFG Unlocker (*.dll)|*.dll'
        if ($d.ShowDialog() -eq 'OK') { Set-NtOption $Id $d.FileName; Update-NtRow $Id }
        return
    }
    $d = New-Object Windows.Forms.FolderBrowserDialog; $d.Description = "Shader klasörünü seç (SSD iyi olur, yaklaşık 4 GB). Eski klasörün içini taşımazsan shader'lar yeniden hazırlanır."
    if ($d.ShowDialog() -eq 'OK' -and $d.SelectedPath) { Set-NtOption $Id $d.SelectedPath.TrimEnd('\'); Update-NtRow $Id }
}

function Set-NtOption([string]$Id, [string]$Value, [switch]$Typing) {
    $d = $script:NtById[$Id]
    if (-not (Test-NativeOption $Id $Value)) {
        $script:St.Invalid[[string]$d.label] = $true
        $why = if ([string]$d.type -eq 'number') { "Boş ya da $($d.min) ile $($d.max) arasında bir sayı olmalı." } elseif ($Id -eq 'mfgUnlocker') { 'Boş ya da bir .dll dosyasının tam yolu olmalı.' } else { 'Boş ya da tam bir klasör yolu olmalı (D:\klasör gibi).' }
        foreach ($r in $script:NtRows[$Id]) { $r.Warn.Text = $why; $r.Warn.Visibility = 'Visible' }
        return
    }
    $script:St.Invalid.Remove([string]$d.label)
    $script:St.OptCur[$Id] = $Value
    Update-NtRow $Id -Typing:$Typing
    if ($Id -in 'cpuProfile') { Update-NtRow 'subrenderWorkers'; Update-NtRow 'asyncCompute' }
    if ($Id -eq 'console') { Update-Levels }
    if ($Id -eq 'shared_saves') { Update-NtSaves }
    Update-NtCount; Update-Dirty
    Set-Status ("{0}: {1} (Kaydet'e basınca yazılır)" -f [string]$d.label, (Get-NtValueName $d $Value)) 'info'
}

function Update-NtRow([string]$Id, [switch]$Typing) {
    if (-not $script:NtRows.ContainsKey($Id)) { return }
    $v = [string]$script:St.OptCur[$Id]
    $note = ''
    if ($Id -in 'subrenderWorkers', 'asyncCompute' -and [string]$script:St.OptCur['cpuProfile'] -ne 'custom') { $note = 'İşlemci profili seçili: bu ayarı o belirliyor.' }
    if ($Id -eq 'asyncCompute' -and -not $note -and [int]$script:St.OptCur['subrenderWorkers'] -gt 5) { $note = 'Kayıt iş parçacığı 5''ten fazla: oyun bunu kendisi kapatır.' }
    $was = $script:Loading; $script:Loading = $true
    try {
        foreach ($r in $script:NtRows[$Id]) {
            switch ([string]$r.Def.type) {
                'bool' { $r.Control.IsChecked = ($v -eq '1') }
                'choice' { [void](Select-ComboValue $r.Control $v) }
                default { if (-not $Typing) { $r.Control.Text = $v } }
            }
            $r.Bar.Fill = if ($v -cne [string]$script:St.OptOrig[$Id]) { $script:Win.FindResource('Pink') } else { [Windows.Media.Brushes]::Transparent }
            if ($note) { $r.Warn.Text = $note; $r.Warn.Visibility = 'Visible' } else { $r.Warn.Visibility = 'Collapsed' }
        }
    } finally { $script:Loading = $was }
}

function Update-NtCount {
    foreach ($g in $script:NtGroups) {
        $n = @($g.Ids | Where-Object { [string]$script:St.OptCur[$_] -cne [string]$script:OptDefaults[$_] }).Count
        $g.Nav.Tag = $(if ($n) { "$n" } else { '' })
    }
    $all = @($script:NtDefs | Where-Object { [string]$script:St.OptCur[[string]$_.id] -cne [string]$_.default }).Count
    $script:UI.NtCount.Text = "$($script:NtDefs.Count) ayar, $(if ($all) { "$all tanesi değiştirilmiş" } else { 'hepsi varsayılan' }). Oyunun bir sonraki açılışında geçerli olur."
}

# launcher.ps1'in "paket ayarlarını ekrana koy" işlevi: burada bütün başlatma ayarları.
function Sync-Options {
    if (-not $script:NtRows.Count) { return }
    foreach ($id in @($script:NtRows.Keys)) { Update-NtRow $id }
    $u = $script:UI
    $was = $script:Loading; $script:Loading = $true
    try {
        $x = [string]$script:St.OptCur['console'] -eq 'series-x'
        $u.QcX.IsChecked = $x; $u.QcS.IsChecked = -not $x
        $u.SaveShared.IsChecked = ([string]$script:St.OptCur['shared_saves'] -eq '1')
    } finally { $script:Loading = $was }
    Update-NtCount
}

function Initialize-NtOptions {
    $u = $script:UI
    $script:NtRows = @{}; $script:NtGroups = @()
    $at = 0
    foreach ($name in @($script:NtDefs | ForEach-Object { [string]$_.group } | Select-Object -Unique)) {
        $box = New-Object Windows.Controls.StackPanel; $box.Visibility = 'Collapsed'
        $h = New-Object Windows.Controls.TextBlock; $h.Text = $name; $h.Style = $script:Win.FindResource('H1'); $h.Margin = '2,4,0,10'
        [void]$box.Children.Add($h)
        $defs = @($script:NtDefs | Where-Object { [string]$_.group -ceq $name })
        foreach ($d in $defs) { [void]$box.Children.Add((New-NtRow $d)) }
        [void]$u.NtList.Children.Add($box)
        $rb = New-Object Windows.Controls.RadioButton; $rb.Style = $script:Win.FindResource('GroupNav'); $rb.Content = $name; $rb.GroupName = 'nt'; $rb.Tag = ''; $rb.DataContext = $at
        $rb.Add_Checked({ param($snd, $ea) Invoke-Guard {
            for ($i = 0; $i -lt $script:NtGroups.Count; $i++) { $script:NtGroups[$i].Box.Visibility = $(if ($i -eq [int]$snd.DataContext) { 'Visible' } else { 'Collapsed' }) }
            $script:UI.NtView.ScrollToTop() } })
        [void]$u.NtNav.Children.Add($rb)
        $script:NtGroups += [pscustomobject]@{ Box = $box; Nav = $rb; Ids = @($defs | ForEach-Object { [string]$_.id }) }
        $at++
    }
    $script:NtGroups[0].Nav.IsChecked = $true
    foreach ($id in 'useMfgUnlocker', 'skipIntro', 'perfOverlay') { [void]$u.QuickList.Children.Add((New-NtRow $script:NtById[$id] -Quick)) }
    $u.QuickList.Children[$u.QuickList.Children.Count - 1].BorderThickness = '0'
}

# ---- Hazır ayarlar, kayıtlar, dosyalar ----------------------------------------------------------------------------
function Get-Presets($Traits, $Sys = $null) {
    foreach ($p in $script:NtPresets) {
        $f = [ordered]@{}; foreach ($k in $p.ini.PSObject.Properties) { $f[$k.Name] = [string]$k.Value }
        $o = [ordered]@{}; foreach ($k in $p.launch.PSObject.Properties) { $o[$k.Name] = [string]$k.Value }
        [pscustomobject]@{ Id = [string]$p.id; Title = [string]$p.label; Desc = [string]$p.about; Detail = [string]$p.about; F10 = $f; Opt = $o }
    }
}
# Bu bilgisayara göre olanlar (native-oneri.ps1); analiz bitmeden boş.
function Get-OwnPresets {
    if (-not $script:Sys -or -not $script:Sys.MainGpu) { return @() }
    $script:NtFacts = Get-NtFacts $script:Sys (Get-GpuTraits $script:Sys) $script:St.OptCur ([string]$script:St.F10Cur['resolution']) (Read-NativeSessions)
    return @(Get-NtOwnPresets $script:NtFacts)
}
# Karta basılınca hesap o anki ayarlarla yeniden yapılır.
function Get-PresetPlan([string]$Id) {
    $script:Presets = @(@(Get-OwnPresets) + @(Get-Presets $null))
    $p = $script:Presets | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
    return @{ Preset = $p; Result = (Resolve-Preset $p $script:Schema $script:St.F10Cur $script:St.OptCur) }
}
function Update-Presets {
    $u = $script:UI
    $own = @(Get-OwnPresets); $base = @(Get-Presets $null)
    $script:Presets = @($own + $base)
    $u.PresetPanel.Children.Clear(); $u.OwnPanel.Children.Clear()
    if ($own.Count) {
        $f = $script:NtFacts
        $u.OwnNote.Text = "$($own[0].Plan.Reasons -join ' ') $(if ($f.Sessions) { "FPS tahminleri kendi son $($f.Sessions) oturumuna göre düzeltildi." } else { 'FPS tahminleri bir RTX 3060 ile ölçülenden hesaplandı; ilk 5 dakikalık oyundan sonra senin ölçümlerinle düzelir.' }) Kalabalık ve ağaçlık yerlerde yaklaşık beşte bir düşer."
        $n = @(Get-NtNotes $f); $u.OwnWarn.Text = ($n -join "`n"); $u.OwnWarn.Visibility = $(if ($n.Count) { 'Visible' } else { 'Collapsed' })
    } else {
        $u.OwnNote.Text = $(if ($script:AnaBusy -or -not $script:AnaPS) { 'Bilgisayarın inceleniyor: ekran kartı, işlemci, bellek, diskler ve ekran...' } else { 'Ekran kartı okunamadı; bilgisayara göre ayar çıkarılamıyor.' })
        $u.OwnWarn.Visibility = 'Collapsed'
    }
    foreach ($p in $script:Presets) {
        $mine = $null -ne $p.PSObject.Properties['Plan']
        $sp = New-Object Windows.Controls.StackPanel
        $t = New-Object Windows.Controls.TextBlock; $t.Text = $p.Title; $t.FontSize = 17; $t.FontWeight = 'Bold'; $t.Foreground = [Windows.Media.Brushes]::White
        $a = New-Object Windows.Controls.TextBlock; $a.Text = $p.Desc; $a.Style = $script:Win.FindResource('Dim'); $a.Margin = '0,8,0,0'
        [void]$sp.Children.Add($t)
        if ($mine) { $l = New-Object Windows.Controls.TextBlock; $l.Text = $p.Line; $l.FontSize = 12.5; $l.FontWeight = 'SemiBold'; $l.TextWrapping = 'Wrap'; $l.Margin = '0,6,0,0'; $l.Foreground = $script:Win.FindResource('Orange'); [void]$sp.Children.Add($l); $a.Margin = '0,6,0,0' }
        [void]$sp.Children.Add($a)
        $b = New-Object Windows.Controls.Button; $b.Style = $script:Win.FindResource('PresetBtn'); $b.Content = $sp; $b.Tag = $p.Id; $b.Margin = '0,0,14,14'
        $b.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-PresetFlow ([string]$snd.Tag) } })
        [void]$(if ($mine) { $u.OwnPanel } else { $u.PresetPanel }).Children.Add($b)
    }
}

# Bilgisayarın incelenmesi arkada sürer (birkaç saniye), pencere beklemez.
function Start-Analysis {
    Update-NtFiles
    if ($script:AnaBusy) { return }
    $script:AnaBusy = $true
    $ps = [powershell]::Create()
    [void]$ps.AddScript('function Get-SystemInfo {' + ${function:Get-SystemInfo}.ToString() + "}`nGet-SystemInfo -Root `$args[0] -CacheDir `$args[1]").AddArgument($script:Root).AddArgument((Get-NativeCacheDir $script:St.OptOrig))
    $script:AnaPS = $ps; $script:AnaAsync = $ps.BeginInvoke()
    $script:AnaTimer = New-Object Windows.Threading.DispatcherTimer; $script:AnaTimer.Interval = [TimeSpan]::FromMilliseconds(400)
    $script:AnaTimer.Add_Tick({ if ($script:AnaAsync.IsCompleted) { $script:AnaTimer.Stop(); Invoke-Guard { Complete-Analysis } } })
    $script:AnaTimer.Start()
}
function Complete-Analysis {
    try { $script:Sys = $script:AnaPS.EndInvoke($script:AnaAsync) | Select-Object -Last 1 } catch { Write-Log ('analiz hatasi: ' + $_.Exception.Message) }
    try { $script:AnaPS.Dispose() } catch { }
    $script:AnaBusy = $false
    Update-Presets
    # Yeni kurulum: oyuncunun daha hiç ayarı yok, bu bilgisayarınki bir kez kendiliğinden yazılır. Eski ayarlara dokunulmaz.
    if ($script:NtNew -and (Set-NtFirstRun)) {
        Sync-F10Rows; Sync-Options; Update-Levels; Update-Dirty
        if (Save-All) { Set-Status 'Bilgisayarın incelendi, sana en uygun ayarlar kendiliğinden yapıldı. Dilediğini değiştirebilirsin.' 'ok' }
    }
}
function Set-NtFirstRun {
    $script:NtNew = $false
    # (Analiz birkaç saniye sürer: bu arada kendisi bir şey seçtiyse, kaydettiyse ya da oyunu açtıysa karışılmaz.)
    # (İlk ayar dosyasını launcher az önce kendisi yazdı: hâlâ oysa oyuncunun ayarı yok demektir.)
    $his = (Test-Path -LiteralPath $script:OptPath) -and [IO.File]::ReadAllText($script:OptPath) -cne $script:NtFirstOpt
    if ((Get-Changes).Count -gt 0 -or $his -or (Test-Path -LiteralPath $script:NtSettings) -or (Get-GameRunning)) { return $false }
    $p = $script:Presets | Where-Object { $_.Id -eq 'auto' } | Select-Object -First 1
    if (-not $p) { return $false }
    foreach ($c in (Resolve-Preset $p $script:Schema $script:St.F10Cur $script:St.OptCur).Changes) { if ($c.Kind -eq 'f10') { $script:St.F10Cur[$c.Key] = $c.New } else { $script:St.OptCur[$c.Key] = $c.New } }
    return $true
}

function Update-NtSaves {
    $u = $script:UI
    $tp = Get-SaveTime (Join-Path $script:Root 'data\7952987A\saves'); $tn = Get-SaveTime (Join-Path $script:NtData '7952987A\saves')
    $when = { param($t) if ($t -eq [datetime]::MinValue) { 'henüz yok' } else { $t.ToLocalTime().ToString('d MMMM HH:mm', $script:Tr) } }
    $on = [string]$script:St.OptCur['shared_saves'] -eq '1'
    $u.SaveTitle.Text = if (-not $on) { 'Kayıtlar ayrı' } elseif ($tp -eq [datetime]::MinValue -and $tn -eq $tp) { 'Henüz kayıt yok' } elseif ($tp -eq $tn) { 'Kayıtlar ortak ve aynı' } elseif ($tn -gt $tp) { 'En yeni kayıt Native''de' } else { 'En yeni kayıt Port''ta' }
    $u.SaveText.Text = ("Port: {0}   ·   Native: {1}. {2}" -f (& $when $tp), (& $when $tn), $(if ($on) { 'Hangisini açarsan aç, önce en yeni kayıt ikisine de konur; yerinden kalkan yedeklenir. Kaldığın yerden devam edersin.' } else { 'Port ile Native birbirinin ilerlemesini görmez.' }))
}

function Update-NtFiles {
    $u = $script:UI
    foreach ($g in $u.FileGrid, $u.PlaceGrid) { $g.Children.Clear(); $g.RowDefinitions.Clear() }
    $parts = @(
        @('Motor', 'tequila.exe', $true, 'oyunu PC''ye çeviren program'), @('Direct3D 12', 'D3D12\D3D12Core.dll', $true, 'Microsoft''un güncel çalışma dosyası')
        @('DLSS', 'dlss\nvngx_dlss.dll', $false, 'NVIDIA görüntü büyütme'), @('Ray Reconstruction', 'dlss\nvngx_dlssd.dll', $false, 'DLSS''in ışın izleme temizliği')
        @('DLSS kare üretimi', 'streamline\sl.interposer.dll', $false, 'NVIDIA Streamline'), @('MFG Unlocker', 'mfg\MFGUnlocker.dll', $false, '3x ve 4x kare üretimi')
        @('DLSS INT8', 'dlss-int8\dlssg_sm86.dll', $false, 'RTX 20 ve 30 için'), @('FSR', 'fsr\amd_fidelityfx_loader_dx12.dll', $false, 'AMD görüntü büyütme ve kare üretimi')
        @('XeSS', 'xess\libxess.dll', $false, 'Intel görüntü büyütme'), @('Kollar', 'SDL3.dll', $true, 'oyun kolu desteği'))
    foreach ($p in $parts) {
        $there = Test-Path -LiteralPath $(if ($p[1] -match '^(dlss|fsr|xess|streamline|mfg|dlss-int8)\\') { Get-NativeShared $p[1] } else { Join-Path $script:NtBin $p[1] })
        Add-InfoRow $u.FileGrid $p[0] $(if ($there) { "var   ·   $($p[3])" } elseif ($p[2]) { "YOK: bu olmadan oyun açılmaz ($($p[1]))" } else { "yok   ·   $($p[3])" }) $(if ($there) { 'TextMain' } elseif ($p[2]) { 'Pink' } else { 'TextDim' })
    }
    $pack = Join-Path $script:NtFolder 'render.pack'
    $has = Test-Path -LiteralPath $pack
    Add-InfoRow $u.FileGrid 'Çevrilmiş shader paketi' $(if ($has) { 'var ({0:N1} GB)   ·   bu bilgisayarda, senin oyun dosyalarından yapıldı' -f ((Get-Item -LiteralPath $pack).Length / 1GB) } else { 'henüz yapılmadı   ·   ilk hazırlamada yapılır (1 GB)' }) $(if ($has) { 'TextMain' } else { 'Orange' })
    $cache = Get-NativeCacheDir $script:St.OptCur
    foreach ($p in @(@('Motor', $script:NtBin), @('Ayarlar ve kayıtlar', $script:NtData), @('Shader''lar', $cache), @('Günlükler', $script:NtLogs), @('Kayıt yedekleri', (Join-Path $script:Root 'data\kayit-yedek')))) { Add-InfoRow $u.PlaceGrid $p[0] $p[1] }
}

function Update-LogView {
    $u = $script:UI
    $p = @((Join-Path $script:NtLogs 'tequila-native.log'), $script:NtRunLog) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $p) { $u.LogView.Text = 'Henüz günlük yok: oyun bir kez açılınca oluşur.'; return }
    # Günlük birkaç MB olabilir: yalnız sonu.
    $fs = New-Object IO.FileStream $p, 'Open', 'Read', 'ReadWrite, Delete'
    try {
        if ($fs.Length -gt 200KB) { [void]$fs.Seek(-200KB, 'End') }
        $text = (New-Object IO.StreamReader $fs, ([Text.Encoding]::UTF8)).ReadToEnd()
    } finally { $fs.Dispose() }
    $lines = $text -split "`r?`n"
    $u.LogView.Text = ("{0}`r`n`r`n{1}" -f $p, ($lines[([math]::Max(0, $lines.Count - 400))..($lines.Count - 1)] -join "`r`n"))
    $u.LogView.ScrollToEnd()
}

# Port ile aynı zip (iki sürümün günlükleri de içindedir): işlev Port'un dosyalarıyla çağrılır.
function Export-NtLogs([string]$OutDir = '') {
    $keep = @($script:OptPath, $script:F10Path, $script:CtlPath, $script:MsPath, $script:CtlMode)
    try {
        $script:OptPath = Join-Path $script:Root 'options.ini'; $script:F10Path = Join-Path $script:Root 'data\7952987A\settings.ini'
        $script:CtlPath = Join-Path $script:BinDir 'bindings.ini'; $script:MsPath = Join-Path $script:Root 'data\7952987A\menu_style.ini'
        if (-not $script:Sys) { $script:Sys = Get-SystemInfo -Root $script:Root -CacheDir (Get-NativeCacheDir $script:St.OptOrig) }
        return (Export-Logs $OutDir)
    } finally { $script:OptPath, $script:F10Path, $script:CtlPath, $script:MsPath, $script:CtlMode = $keep }
}

function Update-NtPlayTime {
    $t = Get-NativePlayText (Read-NativeSessions)
    $script:UI.PlayTime.Text = $t; $script:UI.PlayTime.Visibility = $(if ($t) { 'Visible' } else { 'Collapsed' })
}

function Update-GameState {
    $u = $script:UI
    $run = $false
    try { $run = Get-GameRunning } catch { }
    $script:GameRunning = $run
    $c = if ($run) { 'Pink' } else { 'Green' }
    $u.GamePillText.Text = $(if ($run) { 'Oyun açık' } else { 'Oyun kapalı' }); $u.GamePillText.Foreground = $script:Win.FindResource($c); $u.GamePill.BorderBrush = $script:Win.FindResource($c)
    $u.BtnPlay.IsEnabled = -not $run; $u.BtnPlayText.Text = $(if ($run) { 'Oyun açık' } else { 'Oyna' })
    if ($run) { $u.PlayNote.Text = 'Oyun şu an açık. Buradaki değişiklikler bir sonraki açılışta geçerli olur; oyun içinde F10 kullan.' }
    elseif (@(Get-NativeMissing).Count) { $u.PlayNote.Text = "Eksik dosya var: $((Get-NativeMissing) -join ', '). Paketi yeniden çıkar." }
    else { $u.PlayNote.Text = 'Oyunun Windows''a çevrilmiş hâli. Port''tan ayrı çalışır: kendi ayarları ve shader''ları var, kayıtların ortak.' }
}

# =====================================================================================================
#  Oyunu başlatma
# =====================================================================================================
# ---- Modlar sayfası (modlar.ps1) ----------------------------------------------------------------------------------
function Get-ModLogText($Since = $null) {
    $p = Join-Path $script:NtLogs 'tequila-native.log'
    if ((Test-Path -LiteralPath $p) -and (-not $Since -or (Get-Item -LiteralPath $p).LastWriteTime -ge $Since)) { return (Read-SharedText $p) }
    return ''
}
function Get-ModMasterText([bool]$On) {
    if (-not $On) { return 'Kapalı: Native hiçbir modu yüklemez.' }
    return 'Native, Port ile aynı klasördeki açık modları kendisi yükler. Modların çoğu Port için yazıldı; Native''de her biri çalışmayabilir. Oyun açılmazsa launcher hangi modda kaldığını söyler.'
}

# "Modları kontrol et": oyunun programı modları yükleyip oyunu başlatmadan kapanır.
function Start-ModCheck {
    if ($script:McProc) { return }
    if (Get-AnyGameRunning) { Set-Status 'Oyun açıkken modlara bakılamaz: önce oyunu kapat.' 'warn'; return }
    if (Test-ShaderWork) { Set-Status 'Shader''lar hazırlanıyor: bitince ya da durdurunca tekrar bas.' 'warn'; return }
    if (-not (Test-Path -LiteralPath $script:NtGameExe)) { Set-Status 'Native daha hiç açılmamış: önce oyunu bir kez aç, sonra modlara bakılabilir.' 'warn'; return }
    Remove-Item -LiteralPath $script:NtModLog -Force -ErrorAction SilentlyContinue
    $script:McProc = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -WorkingDirectory $script:Root -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $script:BinDir 'native-baslat.ps1') + '"'), '-Mods', '-PackageRoot', ('"' + $script:Root + '"'))
    $null = $script:McProc.Handle
    $script:UI.BtnModCheck.IsEnabled = $false; $script:UI.BtnModCheck.Content = 'Kontrol ediliyor'
    Set-Status 'Modlara bakılıyor: oyuna girmeden yükleniyorlar, yaklaşık yarım dakika sürer.' 'info'
    if (-not $script:McTimer) {
        $script:McTimer = New-Object Windows.Threading.DispatcherTimer; $script:McTimer.Interval = [TimeSpan]::FromMilliseconds(700)
        $script:McTimer.Add_Tick({ Invoke-Guard { if ($script:McProc -and $script:McProc.HasExited) { Stop-ModCheck } } })
    }
    $script:McTimer.Start()
}

function Stop-ModCheck {
    $script:McTimer.Stop(); $script:McProc = $null
    $u = $script:UI
    $u.BtnModCheck.IsEnabled = $true; $u.BtnModCheck.Content = 'Modları kontrol et'
    $log = if (Test-Path -LiteralPath $script:NtModLog) { Read-SharedText $script:NtModLog } else { '' }
    $vice = Join-Path (Get-ModDir) 'ViceHook.log'
    $r = Format-ModCheck (Get-ModCheck $log) $(if (Test-Path -LiteralPath $vice) { Read-SharedText $vice } else { '' })
    $u.ModResultTitle.Text = $r.Title; $u.ModResultText.Text = ($r.Points -join "`n"); $u.ModResult.Visibility = 'Visible'
    Update-ModView
    Set-Status $r.Title $(if ($r.Ok) { 'ok' } else { 'warn' })
}

# Oyun modları yüklerken ya da hemen ardından kapandıysa: hangi mod ('' belli değil), yoksa $null.
function Get-ModFailure([string]$Log) {
    if ($Log -notmatch 'mods: loading ' -or $Log -match 'the game begins') { return $null }
    return (Get-ModCulprit $Log)
}

function Start-Game([string]$Variant) {
    if (Get-GameRunning) { Update-GameState; Set-Status 'Oyun zaten açık.' 'warn'; return }
    if (@(Get-NativeMissing).Count) { Set-Status "Başlatılamaz, eksik dosya var: $((Get-NativeMissing) -join ', ')" 'err'; return }
    if (Test-ShaderWork) {
        if ($script:SdMode -ne 'look') {
            $r = Show-Dialog 'Shader''lar hazırlanıyor' 'Oyun ile hazırlama aynı anda çalışamaz. Hazırlananlar kalır; kalanı oyun açılırken derler ya da sonra buradan devam edersin.' @() @('Durdur ve oyna', 'Vazgeç')
            if ($r -ne 0) { return }
        }
        if (-not (Stop-ShaderWork 60)) { Set-Status 'Hazırlama henüz durmadı; birkaç saniye sonra tekrar bas.' 'warn'; return }
    }
    $ch = Get-Changes
    if ($ch.Count -gt 0) {
        $r = Show-Dialog 'Kaydedilmemiş değişiklikler' ("{0} değişiklik henüz kaydedilmedi. Önce kaydedip başlatalım mı?" -f $ch.Count) @() @('Kaydet ve başlat', 'Kaydetmeden başlat', 'Vazgeç')
        if ($r -eq 0) { if (-not (Save-All)) { return } } elseif ($r -ne 1) { return }
    }
    Clear-NativeScreen
    Remove-Item -LiteralPath $script:NtRunLog -Force -ErrorAction SilentlyContinue
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"' + (Join-Path $script:BinDir 'native-baslat.ps1') + '"'), '-Screen', '-PackageRoot', ('"' + $script:Root + '"'))
    if ($Variant -eq 'nomods') { $a += '-NoMods' }
    $script:StBegan = Get-Date
    $script:StProc = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -WorkingDirectory $script:Root -ArgumentList $a
    $null = $script:StProc.Handle
    $script:StGameAt = $null; $script:StQuitAt = $null; $script:StTicks = 0
    Set-StartScreen $null
    $script:UI.StartView.Visibility = 'Visible'
    if (-not $script:StTimer) {
        $script:StTimer = New-Object Windows.Threading.DispatcherTimer; $script:StTimer.Interval = [TimeSpan]::FromMilliseconds(300)
        $script:StTimer.Add_Tick({ Invoke-Guard { Step-StartScreen } })
    }
    $script:StTimer.Start()
}

# Motorun yazdığı durum ekrana; yoksa "açılıyor".
function Set-StartScreen($S) {
    $u = $script:UI
    $w = [double]$u.StFill.Parent.ActualWidth
    if (-not $S -or $S.begins) {
        $u.StTitle.Text = 'Oyun açılıyor'; $u.StText.Text = 'Oyunun penceresi gelince launcher kendini kapatır.'
        $u.StStep.Text = ''; $u.StCount.Text = ''; $u.StDoing.Text = ''; $u.StFill.Width = $(if ($S) { $w } else { 0 }); $u.StPlay.Visibility = 'Collapsed'
        return
    }
    $u.StTitle.Text = 'Oyun hazırlanıyor'
    $first = ([string]$S.playLabel -eq 'Start classic')
    $u.StText.Text = if ($first) { 'Yalnız ilk seferde: oyunun shader''ları senin oyun dosyalarından PC''ye çevriliyor. Yarım saat ya da daha uzun sürebilir; hepsi bu bilgisayarda kalır.' }
        else { 'Eksik shader''lar oyundan önce derleniyor ki oynarken takılmasın. Şimdi oyna dersen kalanı oyun kapanınca derlenir.' }
    $u.StStep.Text = ConvertTo-NativeTurkish ([string]$S.stepLine)
    $u.StCount.Text = ConvertTo-NativeTurkish ([string]$S.countLine)
    $u.StDoing.Text = ConvertTo-NativeTurkish ([string]$S.doingLine)
    $u.StFill.Width = $w * [math]::Max(0, [math]::Min(100, [double]$S.percent)) / 100
    # (İlk çevirme bitmeden oynanamaz: motorun önerisi klasik sürümdür, onun yerine Port var.)
    $u.StPlay.Visibility = $(if ($S.canPlayNow -and -not $first) { 'Visible' } else { 'Collapsed' })
}

function Step-StartScreen {
    $script:StTicks++
    $s = Read-NativeScreen
    Set-StartScreen $s
    if ($script:StProc.HasExited) { Stop-StartScreen; return }
    $log = if (Test-Path -LiteralPath $script:NtRunLog) { Read-SharedText $script:NtRunLog } else { '' }
    # Motor Native'i açamadığında kendi eski sürümüne geçer; onun yerine Port var, o yüzden durdurulur.
    if ($log -match '(?m)^engine\s+native: not used: (.+)$') {
        $why = Get-NativeReason $Matches[1].Trim()
        Stop-NtEngine; Stop-StartScreen $why
        return
    }
    if ($script:StQuitAt) { if (((Get-Date) - $script:StQuitAt).TotalSeconds -gt 12) { Stop-NtEngine; Stop-StartScreen }; return }
    if ($s) { $script:StGameAt = $null; return }
    if ($script:StTicks % 4) { return }
    if ((Get-NativeRunning) -eq 'game') {
        if (-not $script:StGameAt) { $script:StGameAt = Get-Date }
        elseif (((Get-Date) - $script:StGameAt).TotalSeconds -ge 6 -and (Test-ModsIn ((Get-Date) - $script:StGameAt).TotalSeconds)) { $script:StTimer.Stop(); $script:ClosingForGame = $true; $script:Win.Close() }
    }
}

# Modlar açıkken pencere, oyun gerçekten başlayana kadar bekler: modla açılamazsa söyleyecek biri kalsın (en çok 2 dakika).
function Test-ModsIn([double]$Seconds) {
    if ($Seconds -gt 120 -or [string]$script:St.OptOrig['mods'] -eq '0' -or -not @(Get-ModList (Get-ModDir) | Where-Object { $_.On }).Count) { return $true }
    return ((Get-ModLogText $script:StBegan) -match 'the game begins')
}

function Read-SharedText([string]$Path) {
    $fs = New-Object IO.FileStream $Path, 'Open', 'Read', 'ReadWrite, Delete'
    try { return (New-Object IO.StreamReader $fs, ([Text.Encoding]::UTF8)).ReadToEnd() } finally { $fs.Dispose() }
}

# Başlatmayı bitirir: ekranı kaldırır, bir sebep varsa söyler.
function Stop-StartScreen([string]$Why = '') {
    $script:StTimer.Stop()
    $script:UI.StartView.Visibility = 'Collapsed'
    $quit = [bool]$script:StQuitAt
    if (-not $Why -and -not $quit) {
        $log = if (Test-Path -LiteralPath $script:NtRunLog) { Read-SharedText $script:NtRunLog } else { '' }
        if ($log -match '(?m)^Error: (.+)$') { $Why = Get-NativeReason $Matches[1].Trim() }
        elseif ($log -match '(?m)^EXIT 0\s*$') { $Why = '' }
        else {
            $err = if (Test-Path -LiteralPath ($script:NtRunLog + '.err')) { Read-SharedText ($script:NtRunLog + '.err') } else { '' }
            $Why = 'Motor beklenmedik şekilde kapandı.' + $(if ($err -match '(?m)^Error: (.+)$') { ' Söylediği: ' + (Get-NativeReason $Matches[1].Trim()).TrimEnd('.') + '.' } else { '' }) + ' Ayrıntısı Günlük sayfasında; sürerse oradaki Logları topla ile zip''i gönder.'
        }
    }
    Update-GameState; Update-NtPlayTime; Update-ModView
    # Modlar yüklenirken kapandıysa sebebi büyük ihtimalle bellidir: o modu kapatıp ya da modsuz yeniden denenir.
    $mod = $(if ($quit) { $null } else { Get-ModFailure (Get-ModLogText $script:StBegan) })
    if ($null -ne $mod) {
        Set-Status 'Oyun modlarla açılamadı.' 'err'
        $one = @(Get-ModList (Get-ModDir) | Where-Object { $_.On -and $mod -and $_.Name -ieq $mod })
        $say = $(if ($one.Count) { "$mod yüklenirken oyun kapandı." } else { 'Modlar yüklendikten hemen sonra oyun kapandı; hangisinin yaptığı belli değil. Modsuz açılırsa modları Mod dosyaları sayfasından birer birer dene.' })
        $b = @($(if ($one.Count) { "$mod kapat ve yeniden aç" }), 'Bu sefer modsuz aç', 'Vazgeç' | Where-Object { $_ })
        $r = $b[(Show-Dialog 'Oyun modlarla açılamadı' $say @() $b)]
        if ($one.Count -and $r -eq $b[0]) { Set-ModOn (Get-ModDir) $one[0] $false; Update-ModView; Start-Game '' } elseif ($r -eq 'Bu sefer modsuz aç') { Start-Game 'nomods' }
        return
    }
    if ($Why) { Set-Status 'Oyun açılamadı.' 'err'; [void](Show-Dialog 'Oyun açılamadı' $Why @() @('Tamam')) }
    else { Set-Status $(if ($quit) { 'Başlatma iptal edildi. Hazırlananlar kaldı.' } else { 'Oyun kapandı.' }) 'info' }
}

# Bizim başlattığımız motoru ve yardımcılarını kapatır (yalnız bu paketin programları).
function Stop-NtEngine {
    foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='tequila.exe' OR Name='tequila-native.exe'" -ErrorAction SilentlyContinue)) {
        if ($p.ExecutablePath -and $p.ExecutablePath.StartsWith($script:NtBin + '\', [StringComparison]::OrdinalIgnoreCase)) { try { Stop-Process -Id $p.ProcessId -Force -ErrorAction Stop } catch { } }
    }
    Clear-NativeScreen
}

# =====================================================================================================
#  Pencereyi kur
# =====================================================================================================
function Build-MainWindow {
    $xaml = $script:NtXaml.Replace('@SHEETS@', (Get-SheetTabsXaml)).Replace('@SHADERS@', $script:ShaderCardXaml).Replace('@KONTROL@', $script:NtKontrol).Replace('@FOOT@', $script:NtFoot).Replace('@TROPHY@', $script:NtTrophy).Replace('@MODS@', $script:ModXaml).Replace('@NS@', $script:NS).Replace('@RES@', (Get-FullResources))
    $script:Win = New-Xaml $xaml
    $w = $script:Win
    $ui = @{}
    foreach ($m in [regex]::Matches($xaml, 'x:Name="(\w+)"')) { $n = $m.Groups[1].Value; $e = $w.FindName($n); if ($e) { $ui[$n] = $e } }
    $script:UI = $ui
    $script:Loading = $false; $script:GameRunning = $false; $script:ClosingForGame = $false; $script:TrState = 'none'

    $ui.PkgText.Text = "Günlükler: $script:NtLogs"
    $ui.SideVer.Text = "PANDİK $script:LauncherVersion Native"
    $ui.SideSub.Text = 'Tequila 0.7.1 motoru'
    $ui.FootText.Text = "PANDİK $script:LauncherVersion Native   ·   made by WERFESR"

    Initialize-F10Lists
    Initialize-ShaderCard
    Initialize-ControlLists
    Initialize-NtOptions
    Update-Presets
    Sync-Options
    Update-NtSaves
    Update-NtFiles
    Update-GameState
    Update-NtPlayTime
    Update-Dirty

    Register-ControlEvents
    if ($script:HasMods) {
        Register-ModEvents; $ui.BtnModCheck.Visibility = 'Visible'
        $ui.BtnModCheck.Add_Click({ param($snd, $ea) Invoke-Guard { Start-ModCheck } })
    }
    foreach ($rb in 'QcS', 'QcX') { $ui[$rb].Add_Checked({ param($snd, $ea) if ($script:Loading) { return } Invoke-Guard { Set-NtOption 'console' ([string]$snd.Tag) } }) }
    $ui.SaveShared.Add_Click({ param($snd, $ea) Invoke-Guard { Set-NtOption 'shared_saves' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.BtnAllSettings.Add_Click({ param($snd, $ea) $script:UI.Tabs.SelectedIndex = 1 })
    $ui.NtReset.Add_Click({ param($snd, $ea) Invoke-Guard {
        if ((Show-Dialog 'Başlatma ayarlarını sıfırla' 'Bu sayfadaki bütün ayarlar varsayılana döner. Kaydet''e basana kadar dosyaya yazılmaz.' @() @('Sıfırla', 'Vazgeç')) -ne 0) { return }
        foreach ($d in $script:NtDefs) { if ([string]$d.id -ne 'cache_dir') { $script:St.OptCur[[string]$d.id] = [string]$d.default } }
        $script:St.Invalid = @{}; Sync-Options; Update-Levels; Update-Dirty
        Set-Status 'Başlatma ayarları varsayılana alındı; shader klasörü değişmedi (Kaydet''e basınca yazılır).' 'info' } })
    $ui.BtnSave.Add_Click({ param($snd, $ea) Invoke-Guard { [void](Save-All); Sync-Options; Update-NtSaves; Update-NtFiles } })
    $ui.BtnRevert.Add_Click({ param($snd, $ea) Invoke-Guard { Undo-All; Update-NtSaves } })
    $ui.BtnPlay.Add_Click({ param($snd, $ea) Invoke-Guard { Start-Game '' } })
    $ui.StPlay.Add_Click({ param($snd, $ea) Invoke-Guard { Send-NativeAction 'play'; $snd.Visibility = 'Collapsed' } })
    $ui.StQuit.Add_Click({ param($snd, $ea) Invoke-Guard { Send-NativeAction 'quit'; $script:StQuitAt = Get-Date; $script:UI.StTitle.Text = 'Durduruluyor'
        # (Hazırlama ekranı daha açılmadıysa söyleyecek kimse yoktur.)
        if (-not (Read-NativeScreen)) { Stop-NtEngine } } })
    $open = { param([string]$d) if (Test-Path -LiteralPath $d) { Start-Process explorer.exe ('"' + $d + '"') } else { Set-Status "Klasör henüz yok: $d" 'warn' } }
    $script:NtOpen = $open
    $ui.BtnPkgOpen.Add_Click({ param($snd, $ea) Invoke-Guard { & $script:NtOpen $script:Root } })
    $ui.BtnDataDir.Add_Click({ param($snd, $ea) Invoke-Guard { & $script:NtOpen $script:NtData } })
    $ui.BtnCacheDir.Add_Click({ param($snd, $ea) Invoke-Guard { & $script:NtOpen (Get-NativeCacheDir $script:St.OptOrig) } })
    $ui.BtnKeepDir.Add_Click({ param($snd, $ea) Invoke-Guard { & $script:NtOpen (Join-Path $script:Root 'data\kayit-yedek') } })
    $ui.BtnLogDir.Add_Click({ param($snd, $ea) Invoke-Guard { & $script:NtOpen $script:NtLogs } })
    $ui.BtnLogs.Add_Click({ param($snd, $ea) Invoke-Guard {
        $r = Export-NtLogs
        Set-Status ("Loglar masaüstüne kaydedildi: {0} ({1} dosya)." -f (Split-Path $r.Path -Leaf), $r.Count) 'ok'
        try { Start-Process explorer.exe ('/select,"' + $r.Path + '"') } catch { } } })
    $ui.BtnLogRefresh.Add_Click({ param($snd, $ea) Invoke-Guard { Update-LogView } })
    $ui.Tabs.Add_SelectionChanged({ param($snd, $ea) if ($ea.OriginalSource -ne $snd) { return }
        Invoke-Guard { if ($snd.SelectedIndex -eq 3) { Update-LogView } elseif ($snd.SelectedIndex -eq 2) { Update-NtFiles } elseif ($snd.SelectedIndex -eq 4) { Update-TrophyView } elseif ($snd.SelectedIndex -in 5, 6) { Update-ModView } } })

    $w.Add_PreviewKeyDown({ param($snd, $ea)
        if ($ea.Key -eq 'S' -and ([Windows.Input.Keyboard]::Modifiers -band [Windows.Input.ModifierKeys]::Control)) { $ea.Handled = $true; Invoke-Guard { [void](Save-All); Sync-Options } } })
    $w.Add_Closing({ param($snd, $ea)
        if ($script:ClosingForGame) { return }
        if ($script:UI.StartView.Visibility -eq 'Visible') {
            $r = Show-Dialog 'Oyun hazırlanıyor' 'Pencereyi kapatırsan hazırlama arkada sürer ve oyun bitince kendiliğinden açılır.' @() @('Arkada sürsün', 'Başlatmayı iptal et', 'Vazgeç')
            if ($r -eq 1) { Send-NativeAction 'quit'; Start-Sleep -Milliseconds 800; Stop-NtEngine } elseif ($r -ne 0) { $ea.Cancel = $true; return }
        }
        if ($script:SdMode -and $script:SdMode -ne 'look') {
            $r = Show-Dialog 'Shader''lar hazırlanıyor' 'Pencereyi kapatınca hazırlama arkada sürebilir; launcher''ı yeniden açınca kaldığı yeri gösterir.' @() @('Arkada sürsün', 'Durdur', 'Vazgeç')
            if ($r -eq 1) { [void](Stop-ShaderWork) } elseif ($r -ne 0) { $ea.Cancel = $true; return }
        }
        $ch = Get-Changes
        if ($ch.Count -gt 0) {
            $r = Show-Dialog 'Kaydedilmemiş değişiklikler' ("{0} değişiklik kaydedilmedi. Ne yapalım?" -f $ch.Count) @() @('Kaydet ve çık', 'Kaydetmeden çık', 'Vazgeç')
            if ($r -eq 0) { if (-not (Save-All)) { $ea.Cancel = $true } } elseif ($r -ne 1) { $ea.Cancel = $true }
        } })
    return $w
}

function Invoke-NtRender([string]$OutDir) {
    [void](New-Item -ItemType Directory -Force $OutDir)
    $w = Build-MainWindow
    $u = $script:UI; $root = $w.Content
    $script:SdState = '{"state":"small","listed":104000,"ready":101300,"missing":2700,"more_known":0,"refused":0,"blobs":101300,"behind":false,"adapter":"NVIDIA GeForce RTX 3060","driver":"32.0.16.1088","made_with":"32.0.16.1088","same_driver":true,"same_engine":true,"same_settings":true}' | ConvertFrom-Json
    Show-ShaderState
    $script:Sys = Get-SystemInfo -Root $script:Root -CacheDir (Get-NativeCacheDir $script:St.OptOrig); Update-Presets
    $pages = @(@(0, -1, 'oyna'), @(0, -1, 'oyna-uzun'))
    $n = $u.SetTabs.Items.Count
    for ($i = 0; $i -lt $n; $i++) { $pages += , @(1, $i, ('ayarlar-' + (@(Get-Sheets | ForEach-Object { $_.Id }) + 'kontroller', 'baslatma')[$i])) }
    $pages += @(@(2, -1, 'dosyalar'), @(3, -1, 'gunluk'), @(4, -1, 'basarimlar'), @(5, -1, 'mods'), @(6, -1, 'mod-dosyalari'))
    foreach ($pg in $pages) {
        $u.Tabs.SelectedIndex = $pg[0]; if ($pg[1] -ge 0) { $u.SetTabs.SelectedIndex = $pg[1] }
        if ($pg[0] -eq 3) { Update-LogView } elseif ($pg[0] -eq 4) { Update-TrophyView } elseif ($pg[0] -in 5, 6) { Update-ModView }
        Save-Png $root (Join-Path $OutDir "native-$($pg[2]).png") 1240 $(if ($pg[2] -like '*uzun') { 1500 } else { 820 })
    }
    $u.Tabs.SelectedIndex = 1; $u.SetTabs.SelectedIndex = $n - 1
    for ($i = 1; $i -lt $script:NtGroups.Count; $i++) { $script:NtGroups[$i].Nav.IsChecked = $true; Save-Png $root (Join-Path $OutDir "native-baslatma-$i.png") 1240 820 }
    $u.Tabs.SelectedIndex = 0; $u.StartView.Visibility = 'Visible'
    $s = '{"stepLine":"Step 2 of 2: Building pipelines  (7:05 in this step)","countLine":"7,000 of 99,000 pipelines  (12 %)  about 24 min left","doingLine":"Making pipelines. A slow one can take seconds.","percent":12,"canPlayNow":true,"playLabel":"Play now","begins":false}' | ConvertFrom-Json
    Save-Png $root (Join-Path $OutDir 'native-hazirlaniyor.png') 1240 820
    Set-StartScreen $s
    Save-Png $root (Join-Path $OutDir 'native-hazirlaniyor.png') 1240 820
    Write-Host "$OutDir : $(@(Get-ChildItem -LiteralPath $OutDir -Filter 'native-*.png').Count) resim"
}

# =====================================================================================================
#  Deneme (-SelfTest)
# =====================================================================================================
function Invoke-NtSelfTest {
    $script:NtOk = 0; $script:NtBad = 0
    function T([string]$Name, [bool]$Is) { if ($Is) { $script:NtOk++ } else { $script:NtBad++; Write-Host "HATA  $Name" } }
    # Ayar listesi: varsayılanlar geçerli, adlar tek, ortam kuralları düzgün.
    if ($script:HasMods) {
        Test-Mods { param($n, $is) T $n $is }
        $ml = "x mods: loading a.dll`r`nx mod loaded mod_name=a path=D:\a.dll`r`nx mods: loading b.dll`r`n"
        T 'modla açılamayan oyun' ((Get-ModFailure $ml) -eq 'b.dll' -and (Get-ModFailure ($ml + "x mods: in place count=2`r`n")) -eq '' -and $null -eq (Get-ModFailure ($ml + 'x everything is in place; the game begins')) -and $null -eq (Get-ModFailure 'x started'))
    } else { T 'modlar.ps1 pakette' $false }
    T 'ayar adları tek' ($script:NtById.Count -eq $script:NtDefs.Count)
    foreach ($d in $script:NtDefs) {
        T "varsayılan geçerli: $($d.id)" (Test-NativeOption ([string]$d.id) ([string]$d.default))
        T "Türkçe ad ve açıklama: $($d.id)" ([bool][string]$d.label -and [bool][string]$d.hint -and [bool][string]$d.group)
    }
    T 'bozuk değer reddedilir' (-not (Test-NativeOption 'vsync' 'on') -and -not (Test-NativeOption 'streamBudget' '12x') -and -not (Test-NativeOption 'dsHapticsGainDb' '25') -and -not (Test-NativeOption 'mfgUnlocker' 'C:\x.exe') -and -not (Test-NativeOption 'yok' '1'))
    T 'eksi ve boş sayı' ((Test-NativeOption 'dsHapticsGainDb' '-24') -and (Test-NativeOption 'streamBudget' ''))
    # Hazır ayarlar ve seviyeler: her anahtar ve değer şemada.
    # Bu bilgisayara göre olanlar: farklı bilgisayarlarda hangi görüntüyü seçtikleri, her değerin geçerliliği.
    $pc = { param([string]$Gpu, [double]$Gb, [string]$Cpu, [int]$Th, [double]$Ram, [string]$Disk, [string]$Mode, $Rows = @(), [double]$Free = 100)
        $g = [pscustomobject]@{ Name = $Gpu; Vendor = $(if ($Gpu -match 'NVIDIA') { 'NVIDIA' } elseif ($Gpu -match 'AMD') { 'AMD' } else { 'Intel' }); VramBytes = $Gb * 1GB; Mode = $Mode }
        $y = [pscustomobject]@{ Gpus = @($g); MainGpu = $g; Cpu = [pscustomobject]@{ Name = $Cpu; Threads = $Th }; Ram = [pscustomobject]@{ TotalGB = $Ram }
            GameDrive = [pscustomobject]@{ Kind = $Disk; Letter = 'D' }; CacheDrive = [pscustomobject]@{ Kind = 'SSD'; FreeGB = $Free } }
        $f = Get-NtFacts $y (Get-GpuTraits $y) (Copy-Map $script:OptDefaults) '' $Rows
        $m = @{}; foreach ($x in @(Get-NtOwnPresets $f)) { $m[$x.Id] = $x }; $m['facts'] = $f; return $m }
    $rows = @([pscustomobject]@{ resolution = '2560x1440'; upscaler = 'dlss'; mode = 'balanced'; frame_generation = '2x'; minutes = '23.4'; samples = '152'; fps_p50 = '19.8' }
        [pscustomobject]@{ resolution = '2560x1440'; upscaler = 'dlss'; mode = 'native'; frame_generation = 'off'; minutes = '28.3'; samples = '289'; fps_p50 = '19.1' }
        [pscustomobject]@{ resolution = '2560x1440'; upscaler = 'dlss'; mode = 'native'; frame_generation = 'off'; minutes = '2'; samples = '289'; fps_p50 = '60' })
    $pcs = [ordered]@{
        mid = (& $pc 'NVIDIA GeForce RTX 3060' 11.9 'AMD Ryzen 5 5500' 12 15.9 'SSD' '1920x1080 @ 239 Hz' $rows 22)
        ti = (& $pc 'NVIDIA GeForce RTX 3060 Ti' 8 'AMD Ryzen 5 5600X 6-Core Processor' 12 16 'SSD' '1920x1080 @ 144 Hz')
        top = (& $pc 'NVIDIA GeForce RTX 4090' 24 'AMD Ryzen 7 7800X3D 8-Core Processor' 16 32 'SSD' '3840x2160 @ 120 Hz')
        amd = (& $pc 'AMD Radeon RX 6700 XT' 12 '12th Gen Intel(R) Core(TM) i5-12400F' 12 32 'SSD' '2560x1440 @ 165 Hz')
        old = (& $pc 'NVIDIA GeForce GTX 1650' 4 'Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz' 6 8 'HDD' '1920x1080 @ 60 Hz')
        arc = (& $pc 'Intel(R) Arc(TM) B580 Graphics' 12 'AMD Ryzen 5 7600' 12 32 'SSD' '2560x1600 @ 120 Hz') }
    foreach ($n in $pcs.Keys) {
        foreach ($w in 'auto', 'picture', 'smooth', 'response') {
            $p = $pcs[$n][$w]; $r = Resolve-Preset $p $script:Schema (Copy-Map $script:St.F10Orig) (Copy-Map $script:St.OptOrig)
            T "bu PC: $n $w atlanan yok ($(@($r.Skipped | ForEach-Object { $_.Key + '=' + $_.Value }) -join ', '))" ($r.Skipped.Count -eq 0 -and $p.Plan.Fps -ge 5 -and [bool]$p.Line)
            T "bu PC: $n $w denenmemiş ayarı açmaz" (@('ramProtect', 'modelsAround', 'lightProbes', 'textureLine', 'textureRecord', 'fgShadowMotion', 'modsKeepJobs', 'cache_dir' | Where-Object { $p.Opt.Contains($_) }).Count -eq 0)
        }
        T "bu PC: $n en akıcı en az otomatik kadar hızlı" ($pcs[$n].smooth.Plan.Pick.Ms -le $pcs[$n].auto.Plan.Pick.Ms + 0.01 -and $pcs[$n].picture.F10['frame_generation'] -eq 'off' -and $pcs[$n].response.F10['frame_generation'] -eq 'off')
    }
    $m = $pcs.mid; $k = $m.facts
    $four = { param($o) (@($script:NtSmart | ForEach-Object { if ($o.Contains($_)) { [string]$o[$_] } else { '-' } }) -join '') }
    T 'bu PC: dünya ve dokular yetişsin (10 GB kart, 16 GB RAM)' ((& $four $m.auto.Opt) -eq '1111' -and (& $four $pcs.top.auto.Opt) -eq '1111' -and (& $four $pcs.ti.auto.Opt) -eq '1-11' -and (& $four $pcs.old.auto.Opt) -eq '1-01')
    T "bu PC: ölçülen oturumlar tahmini düzeltir ($($k.By))" ($k.Sessions -eq 2 -and [math]::Abs($k.By - 1) -lt 0.12)
    T "bu PC: 3060 ($($m.auto.Line) / $($m.picture.Line) / $($m.smooth.Line) / $($m.response.Line))" ($m.auto.F10['resolution'] -eq '2560x1440' -and $m.auto.F10['upscaler_mode'] -eq 'quality' -and $m.auto.F10['frame_generation'] -eq '2x' -and $m.picture.F10['upscaler_mode'] -eq 'native' -and [math]::Abs($m.picture.Plan.Fps - 19) -le 2 -and $m.auto.Opt['console'] -eq 'series-x' -and $m.response.F10['reflex'] -eq 'boost')
    T 'bu PC: 22 GB boş yere 9 GB pay' ($m.auto.Opt['dstorageCacheGb'] -eq '9' -and -not $pcs.ti.auto.Opt.Contains('dstorageCacheGb'))
    T "bu PC: 8 GB kart Series S ($($pcs.ti.auto.Line))" ($pcs.ti.auto.Opt['console'] -eq 'series-s' -and $pcs.ti.auto.Opt['finerTextures'] -eq '0' -and $pcs.ti.picture.Plan.Pick.Mode -ne 'native' -or $pcs.ti.picture.Plan.Pick.Name -eq '1080p')
    T "bu PC: 4090 4K ($($pcs.top.auto.Line))" ($pcs.top.auto.F10['resolution'] -eq '3840x2160' -and $pcs.top.auto.F10['frame_generator'] -eq $(if ($pcs.top.facts.Streamline) { 'dlss' } else { 'fsr' }) -and $pcs.top.auto.Opt['dlssInt8'] -eq 'off')
    T "bu PC: AMD ve Arc ($($pcs.amd.auto.Line) / $($pcs.arc.auto.Line))" ($pcs.amd.auto.F10['upscaler'] -eq 'fsr' -and $pcs.amd.auto.F10['frame_generator'] -eq 'fsr' -and $pcs.arc.auto.F10['upscaler'] -eq 'xess' -and $pcs.arc.auto.F10['resolution'] -eq '2560x1600')
    T "bu PC: eski bilgisayar ($($pcs.old.auto.Line))" ($pcs.old.auto.F10['resolution'] -eq '1920x1080' -and $pcs.old.auto.Opt['directReads'] -eq '0' -and $pcs.old.auto.Opt['driveTextures'] -eq '0' -and @(Get-NtNotes $pcs.old.facts).Count -eq 2)
    T 'bu PC: işlemci gücü' ((Get-CpuPower 'AMD Ryzen 7 9800X3D 8-Core Processor' 16) -eq 2.0 -and (Get-CpuPower 'AMD Ryzen 5 5500' 12) -eq 1.0 -and (Get-CpuPower 'Intel(R) Core(TM) i7-13700K' 24) -eq 1.5 -and (Get-CpuPower 'Intel(R) Core(TM) i5-13400F' 16) -eq 1.25 -and (Get-CpuPower 'bilinmeyen' 0) -eq 1.0)
    $keepSys = $script:Sys; $script:Sys = $null; T 'bu PC: analiz yokken kart yok' (@(Get-OwnPresets).Count -eq 0); $script:Sys = $keepSys
    foreach ($p in @(Get-Presets $null)) {
        $r = Resolve-Preset $p $script:Schema (Copy-Map $script:St.F10Orig) (Copy-Map $script:St.OptOrig)
        T "hazır ayar $($p.Id): atlanan yok ($(@($r.Skipped | ForEach-Object { $_.Key + '=' + $_.Value }) -join ', '))" ($r.Skipped.Count -eq 0)
    }
    $lv = @(Get-Levels); T 'beş seviye' ($lv.Count -eq 5)
    foreach ($l in $lv) { $bad = @($l.values.PSObject.Properties | Where-Object { $script:Schema.ByKey.ContainsKey($_.Name) -and -not (Test-F10Value $script:Schema $_.Name ([string]$_.Value)) }); T "seviye $($l.id)" ($bad.Count -eq 0) }
    $in = @(Get-Sheets | ForEach-Object { $_.Groups } | ForEach-Object { $_.Keys }); T 'her ayar bir sayfada, bir kez' ($in.Count -eq $script:Schema.Settings.Count -and @($in | Select-Object -Unique).Count -eq $in.Count)
    T 'Türkçe adı olmayan ayar yok' (@($script:Schema.Settings | Where-Object { -not [string]$_.label_tr }).Count -eq 0)
    T 'Türkçe adı olmayan tuş yok' (@($script:Schema.Keyboard | Where-Object { -not $script:ControlText.ContainsKey([string]$_.key) }).Count -eq 0)
    foreach ($k in $script:NtInSettings.PSObject.Properties) { T "ayar dosyasında duran: $($k.Value)" ($script:Schema.ByKey.ContainsKey([string]$k.Value)) }
    # Ortam ve komut.
    $o = [ordered]@{}; foreach ($k in $script:OptDefaults.Keys) { $o[$k] = $script:OptDefaults[$k] }
    $cpu = [pscustomobject]@{ Name = 'AMD Ryzen 5 5500'; NumberOfCores = 6; NumberOfLogicalProcessors = 12 }
    $e = Get-NativeEnvironment $o 'X:\oyun' $cpu
    T 'varsayılan ortam' ($e['LARP_ENGINE'] -eq 'native' -and $e['LARP_CONSOLE'] -eq 'series-x' -and $e['LARP_SUBRENDER_WORKERS'] -eq 'auto' -and -not $e.Contains('LARP_ASYNC_COMPUTE') -and -not $e.Contains('LARP_VSYNC') -and -not $e.Contains('LARP_OWNED') -and $e['LARP_WEATHER_FIX'] -eq '1')
    # (Çözünürlük dosyadan okunmaz: motor onu yalnız bu değişkenden alır.)
    $rs = [string](Read-NativeSetting 'resolution'); T 'çözünürlük motora gider' ([string]$e['LARP_RESOLUTION'] -eq $(if ($rs -match '^\d+x\d+$') { $rs } else { '' }))
    # (Korumalar motorda açık durur, cam yalnız istenince.)
    $tg = [ordered]@{}; foreach ($k in $o.Keys) { $tg[$k] = $o[$k] }; $tg['titleGuards'] = '0'; $tg['waterGlass'] = '1'; $te = Get-NativeEnvironment $tg 'X:\oyun' $cpu
    T 'çökme korumaları ve su altı camı' ($te['LARP_TITLE_GUARDS'] -eq '0' -and $te['LARP_WATER_GLASS'] -eq '1' -and -not $e.Contains('LARP_TITLE_GUARDS') -and -not $e.Contains('LARP_WATER_GLASS'))
    # (Geç gelen dokular ve parçalar: hiçbiri istenmeden motora gitmez.)
    $tx = [ordered]@{}; foreach ($k in $o.Keys) { $tx[$k] = $o[$k] }; foreach ($k in 'textureKeep', 'texturesAround', 'finerTextures', 'driveTextures', 'worldLoader', 'modelsAround', 'softArrival', 'smoothLoading', 'aniso16', 'lightProbes', 'fgShadowMotion', 'textureLine', 'textureRecord') { $tx[$k] = '1' }; $xe = Get-NativeEnvironment $tx 'X:\oyun' $cpu
    $late = [ordered]@{ LARP_TEXTURE_KEEP = '15'; LARP_TEXTURES_AROUND = '200'; LARP_FINER_TEXTURES = '1'; LARP_FAST_DRIVE_TEXTURES = '1'; LARP_READ_HELPERS = '2'; LARP_WORLD_LOADER = 'late'; LARP_NEAR_DETAIL = '1'; LARP_MODELS_AROUND = '1'; LARP_FADE_IN = '1'; LARP_TREE_CHANGE = '1'; LARP_PC_TEXTURE_FADE = '1'; LARP_PC_STREAM_POOL = '1'; LARP_PC_HAND_OVER = '1'; LARP_ANISO_ALL = '1'; LARP_LIGHT_PROBES = '1'; LARP_FG_SHADOW_MOTION = '1'; LARP_TEXTURE_LINE = '1'; LARP_TEXTURE_RECORD = (Join-Path $script:NtLogs 'doku-kayit.jsonl') }
    T 'geç gelen dokular ve gölge ayarları' (@($late.Keys | Where-Object { [string]$xe[$_] -cne $late[$_] -or $e.Contains($_) }).Count -eq 0)
    $pn = [ordered]@{}; foreach ($k in $o.Keys) { $pn[$k] = $o[$k] }; $pn['pipelinesNear'] = '0'; $pe = Get-NativeEnvironment $pn 'X:\oyun' $cpu
    T 'gölgelendiriciler önceden okunur, kapatılabilir' ([string]$o['pipelinesNear'] -eq '1' -and -not $e.Contains('LARP_PIPELINES_NEAR') -and $pe['LARP_PIPELINES_NEAR'] -eq '0')
    $qr = [ordered]@{}; foreach ($k in $o.Keys) { $qr[$k] = $o[$k] }; $qr['quickReads'] = '0'; $qe = Get-NativeEnvironment $qr 'X:\oyun' $cpu
    T 'disk beklenmeden okunur, kapatılabilir' ([string]$o['quickReads'] -eq '1' -and -not $e.Contains('LARP_READ_RUNS') -and -not $e.Contains('LARP_STORE_PATIENCE') -and $qe['LARP_READ_RUNS'] -eq '0' -and $qe['LARP_STORE_PATIENCE'] -eq '0')
    # (Modlar: Port'un klasörü ve çalışma klasörü; kapalıyken hiçbiri.)
    $mo = [ordered]@{}; foreach ($k in $o.Keys) { $mo[$k] = $o[$k] }; $mo['mods'] = '0'; $mo['modsKeepJobs'] = '1'; $me = Get-NativeEnvironment $mo 'X:\oyun' $cpu
    $hasMods = Test-Path -LiteralPath (Join-Path $script:Root 'bin\mods')
    T 'modların ortamı' ($me['LARP_NO_MODS'] -eq '1' -and $me['LARP_MODS_KEEP_JOB_HOOKS'] -eq '1' -and -not $me.Contains('LARP_MODS_DIR') -and -not $e.Contains('LARP_NO_MODS') -and -not $e.Contains('LARP_MODS_KEEP_JOB_HOOKS') -and $e.Contains('LARP_MODS_DIR') -eq $hasMods -and (-not $hasMods -or $e['LARP_MODS_HOME'] -eq $script:Root))
    # (Sayı yazılmadıkça motorun 40 GB boş yer şartı durur.)
    $dc = [ordered]@{}; foreach ($k in $o.Keys) { $dc[$k] = $o[$k] }; $dc['dstorageCacheGb'] = '9'; $de = Get-NativeEnvironment $dc 'X:\oyun' $cpu
    T 'doku önbelleği' ($de['LARP_DSTORAGE_CACHE_GB'] -eq '9' -and $de['LARP_KEEP_MIN_FREE_MB'] -eq '6144' -and -not $e.Contains('LARP_DSTORAGE_CACHE_GB') -and -not $e.Contains('LARP_KEEP_MIN_FREE_MB'))
    foreach ($k in 'dlssPreset', 'mipBias') { T "ortam F10'un önüne geçmez: $k" (-not $e.Contains(@{ dlssPreset = 'LARP_DLSS_PRESET'; mipBias = 'LARP_MIP_BIAS' }[$k])) }
    $o['vsync'] = '1'; $o['allowTearing'] = '0'; $o['ultimateEdition'] = '1'; $o['viceCityPack'] = '1'; $o['streamBudget'] = '2500'; $o['cpuProfile'] = 'x3d'; $o['dlssInt8'] = 'm-perf'; $o['dsLightbar'] = 'red'; $o['skipIntro'] = '0'; $o['console'] = 'series-s'
    $e = Get-NativeEnvironment $o 'X:\oyun' $cpu
    T 'seçilen ortam' ($e['LARP_VSYNC'] -eq '1' -and $e['LARP_NO_TEARING'] -eq '1' -and $e['LARP_OWNED'] -eq '9PN4LLBR8RCH,9PLVSSH8849X' -and $e['LARP_STREAM_BUDGET_MB'] -eq '2500' -and $e['LARP_SUBRENDER_WORKERS'] -eq '8' -and $e['LARP_ASYNC_COMPUTE'] -eq '0' -and $e['LARP_DLSS_INT8'] -eq 'm-perf' -and $e['LARP_DS_LIGHTBAR'] -eq 'red' -and -not $e.Contains('LARP_SKIP_INTRO'))
    $o['useMfgUnlocker'] = '0'
    foreach ($c in @(@('NVIDIA GeForce RTX 3060', $true), @('NVIDIA GeForce RTX 4070', $false), @('AMD Radeon RX 6700 XT', $false))) {
        $has = (Get-NativeEnvironment $o 'X:\oyun' $cpu @('Parsec Virtual Display Adapter', $c[0])).Contains('LARP_DLSS_INT8_FG')
        T "INT8 kare üretir: $($c[0])" ($has -eq ($c[1] -and (Test-Path -LiteralPath (Get-NativeShared 'streamline\sl.interposer.dll')) -and (Read-NativeSetting 'frame_generator') -ne 'xess'))
    }
    T 'komut' (((Get-NativeArguments $o 'X:\o y\g.exe') -join ' ') -ceq 'run "X:\o y\g.exe" --execute --console series-s --stream-budget 2500')
    $p = @{ cpuProfile = 'auto'; subrenderWorkers = '6'; asyncCompute = '1' }
    T 'işlemci: X3D' ((Get-NativeCpu $p ([pscustomobject]@{ Name = 'AMD Ryzen 7 7800X3D'; NumberOfCores = 8; NumberOfLogicalProcessors = 16 }))[0] -eq '8')
    T 'işlemci: P+E' ((Get-NativeCpu $p ([pscustomobject]@{ Name = 'Intel(R) Core(TM) i5-13600K'; NumberOfCores = 14; NumberOfLogicalProcessors = 20 }))[0] -eq '8')
    T 'işlemci: küçük P+E' ((Get-NativeCpu $p ([pscustomobject]@{ Name = 'Intel(R) Core(TM) i5-1235U'; NumberOfCores = 10; NumberOfLogicalProcessors = 12 }))[0] -eq '5')
    T 'işlemci: düz' ((Get-NativeCpu $p $cpu)[0] -eq '0')
    # Motorun cümleleri.
    T 'çeviri' ((ConvertTo-NativeTurkish 'Step 2 of 2: Building pipelines  (7:05 in this step)') -ceq '2. adım / 2: shader''lar ekran kartı için derleniyor  (7:05)')
    T 'çeviri: sayı' ((ConvertTo-NativeTurkish '7,000 of 99,000 pipelines  (12 %)  about 24 min left in this step') -ceq '7.000 / 99.000  (%12)  yaklaşık 24 dakika kaldı')
    # Kayıtlar: en yeni ikisine de geçer, yerinden kalkan yedeklenir, sonra yapılacak iş kalmaz.
    $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-deneme-' + $PID)
    try {
        $a = "$t\data\7952987A\saves\p\v1"; $b = "$t\data-native\7952987A\saves\p\v2"
        [void](New-Item -ItemType Directory -Force $a, $b); [IO.File]::WriteAllText("$a\0", 'eski'); [IO.File]::WriteAllText("$b\0", 'yeni'); [void](New-Item -ItemType Directory "$b\bos")
        [IO.File]::SetLastWriteTimeUtc("$a\0", [datetime]'2026-01-01'); [IO.File]::SetLastWriteTimeUtc("$b\0", [datetime]'2026-01-02')
        T 'kayıt: Native daha yeni' ((Sync-NativeSaves $t) -eq 'native')
        T 'kayıt: Port''a geçti' ((Test-Path "$t\data\7952987A\saves\p\v2\0") -and (Test-Path "$t\data\7952987A\saves\p\v2\bos") -and -not (Test-Path "$t\data\7952987A\saves\p\v1"))
        T 'kayıt: yedeklendi' (@(Get-ChildItem "$t\data\kayit-yedek\*-port\p\v1\0").Count -eq 1)
        T 'kayıt: ikinci kez iş yok' ((Sync-NativeSaves $t) -eq '')
        [IO.File]::WriteAllText("$t\data\7952987A\saves\p\v2\1", 'ileri')
        T 'kayıt: Port ilerleyince tersi' ((Sync-NativeSaves $t) -eq 'port' -and (Test-Path "$t\data-native\7952987A\saves\p\v2\1"))
        [IO.File]::WriteAllText("$t\data\homestead-owned.tsv", 'port'); [IO.File]::WriteAllText("$t\data-native\homestead-owned.tsv", 'native')
        [IO.File]::SetLastWriteTimeUtc("$t\data\homestead-owned.tsv", (Get-Date).ToUniversalTime().AddMinutes(-5))
        [IO.File]::WriteAllText("$t\data\homestead-ledger.tsv", 'defter'); [IO.File]::WriteAllText("$t\data\homestead-layout.lock", '')
        T 'kayıt: modların kayıtları, yenisi ikisine' ((Sync-ModRecords $t) -eq 2 -and [IO.File]::ReadAllText("$t\data\homestead-owned.tsv") -eq 'native' -and [IO.File]::ReadAllText("$t\data-native\homestead-ledger.tsv") -eq 'defter')
        T 'kayıt: modların kilidi geçmez, eskisi yedekte' (-not (Test-Path "$t\data-native\homestead-layout.lock") -and @(Get-ChildItem "$t\data\kayit-yedek\mod-kayitlari" -Filter '*-port-homestead-owned.tsv').Count -eq 1 -and (Sync-ModRecords $t) -eq 0)
        Remove-Item -LiteralPath "$t\data" -Recurse -Force
        T 'kayıt: Port hiç yoksa' ((Sync-NativeSaves $t) -eq 'native' -and (Test-Path "$t\data\7952987A\saves\p\v2\1"))
    } finally { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
    # Ortak dosyalar: önce bin-native, yoksa bin; ikisinde de yoksa bin-native'deki yeri.
    $keep = $script:NtRoot, $script:NtBin; $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-ortak-' + $PID)
    try {
        $script:NtRoot = $t; $script:NtBin = "$t\bin-native"
        T 'ortak dosya: hiçbiri yok' ((Get-NativeShared 'dlss\a.dll') -eq "$t\bin-native\dlss\a.dll")
        [void](New-Item -ItemType Directory -Force "$t\bin\dlss", "$t\bin-native\dlss"); [IO.File]::WriteAllText("$t\bin\dlss\a.dll", 'x')
        T 'ortak dosya: Port''unki' ((Get-NativeShared 'dlss\a.dll') -eq "$t\bin\dlss\a.dll")
        [IO.File]::WriteAllText("$t\bin-native\dlss\a.dll", 'x')
        T 'ortak dosya: önce kendisininki' ((Get-NativeShared 'dlss\a.dll') -eq "$t\bin-native\dlss\a.dll")
    } finally { $script:NtRoot, $script:NtBin = $keep; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
    # İlk ayar dosyası: küçük kart Series S ile başlar.
    $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-ilk-' + $PID + '.ini')
    try {
        $is = { param($gb) New-NativeOptions $script:NtOptDefaultPath $t $gb; [string](Read-NativeOptions $t)['console'] }
        $of = { param($gb, $ram) New-NativeOptions $script:NtOptDefaultPath $t $gb $ram; $x = Read-NativeOptions $t; (@($script:NtSmart | ForEach-Object { [string]$x[$_] }) -join '') }
        T 'ilk ayar: 10 GB kart ve 16 GB RAM ile dokular yetişir' ((& $of 11.7 15.9) -eq '1111' -and (& $of 9.8 31.8) -eq '1111' -and (& $of 8 32) -eq '0000' -and (& $of 11.7 7.9) -eq '0000' -and (& $of 0 0) -eq '0000')
        $mem = Get-NativeMemory; T "ilk ayar: bu PC'nin belleği okunur ($([math]::Round($mem.Card, 1)) ve $([math]::Round($mem.Ram, 1)) GB)" ($mem.Card -ge 0 -and $mem.Ram -gt 1)
        T 'ilk ayar: kart belleğine göre konsol' ((& $is 8) -eq 'series-s' -and (& $is 11.7) -eq 'series-x' -and (& $is 0) -eq 'series-x')
    } finally { Remove-Item -LiteralPath $t -Force -ErrorAction SilentlyContinue }
    # Türkçe yama, Discord numarası, oturumlar: küçük bir paket klasöründe.
    $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-parca-' + $PID); $keep = $script:NtRoot
    try {
        [void](New-Item -ItemType Directory -Force "$t\bin", "$t\bin-native", "$t\logs\native", "$t\data-native\7952987A"); Initialize-NativePaths $t
        T 'yama kurulu değil' ((Set-NativeTurkish $true) -eq 'yok' -and (Set-NativeTurkish $false) -eq 'kapali')
        [IO.File]::WriteAllText("$t\bin\winmm.dll.kapali", 'yama 1')
        T 'yama Port''tan gelir' ((Set-NativeTurkish $true) -eq 'acik' -and [IO.File]::ReadAllText("$t\bin-native\winmm.dll") -eq 'yama 1')
        [IO.File]::WriteAllText("$t\bin\winmm.dll.kapali", 'yama 2')
        T 'yama yenilenir' ((Set-NativeTurkish $true) -eq 'acik' -and [IO.File]::ReadAllText("$t\bin-native\winmm.dll") -eq 'yama 2')
        T 'yama kalkar' ((Set-NativeTurkish $false) -eq 'kapali' -and -not (Test-Path "$t\bin-native\winmm.dll") -and (Test-Path "$t\bin\winmm.dll.kapali"))
        [IO.File]::WriteAllText("$t\bin-native\winmm.dll", 'oyuncunun')
        T 'başkasının dosyasına dokunulmaz' ((Set-NativeTurkish $true) -eq 'baska' -and (Set-NativeTurkish $false) -eq 'baska' -and [IO.File]::ReadAllText("$t\bin-native\winmm.dll") -eq 'oyuncunun')
        $cpu = [pscustomobject]@{ Name = 'x'; NumberOfCores = 6; NumberOfLogicalProcessors = 12 }
        $o = [ordered]@{}; foreach ($d in $script:NtDefs) { $o[[string]$d.id] = [string]$d.default }
        $e = Get-NativeEnvironment $o 'C:\x' $cpu @(); T 'yeni ayarlar kapalıyken ortamda yok' (-not @($e.Keys | Where-Object { $_ -match 'DISCORD|DIRECT|WORKING_SET|RESERVE|STICKY|HOST_NAME' }).Count)
        foreach ($k in 'discord', 'directReads', 'ramProtect', 'cardReserve', 'stickyKeys', 'trPatch') { $o[$k] = '1' }
        $e = Get-NativeEnvironment $o 'C:\x' $cpu @(); T 'Discord numarasız açılmaz' (-not $e.Contains('LARP_DISCORD') -and $e['LARP_DSTORAGE_DIRECT'] -eq '1' -and $e['LARP_WORKING_SET_MIN_MB'] -eq 'auto' -and $e['LARP_CARD_RESERVE'] -eq 'auto' -and $e['LARP_STICKY_KEYS_GUARD'] -eq '1' -and $e['LARP_HOST_NAME'] -eq 'GTA6.exe')
        T 'DLSS 5 dosyası yok' (-not $e.Contains('LARP_DLSSNR_PATH')); [void](New-Item -ItemType Directory -Force "$t\bin\dlss-nr-compat"); [IO.File]::WriteAllText("$t\bin\dlss-nr-compat\nvngx_dlssnr.dll", 'x')
        $e = Get-NativeEnvironment $o 'C:\x' $cpu @(); T 'DLSS 5 dosyası Port''tan' ($e['LARP_DLSSNR_PATH'] -eq "$t\bin\dlss-nr-compat")
        [IO.File]::WriteAllText("$t\options.ini", "discord_app_id = 123456789012345678`r`n")
        $e = Get-NativeEnvironment $o 'C:\x' $cpu @(); T 'Discord numarası Port''tan' ($e['LARP_DISCORD'] -eq '1' -and $e['LARP_DISCORD_APP_ID'] -eq '123456789012345678')
        $o['discordAppId'] = '1111111111111111111'; $e = Get-NativeEnvironment $o 'C:\x' $cpu @(); T 'Discord numarası kendisininki' ($e['LARP_DISCORD_APP_ID'] -eq '1111111111111111111' -and (Test-NativeOption 'discordAppId' '1111111111111111111') -and -not (Test-NativeOption 'discordAppId' '12'))
        $log = @('2026-12-27T19:00:00.1Z  INFO larp_gpu::host: 60.0 fps, 16.7 ms/frame, 12 draws/frame', '2026-12-27T19:00:01.1Z  INFO tequila_pc::render::frames: long frame 5: 9000.0 ms, usual 16.7')
        T 'başarım yok' (-not (Import-PortAchievements) -and (Get-AchievementRecords $t).Count -eq 0)
        [void](New-Item -ItemType Directory -Force "$t\data\7952987A"); [IO.File]::WriteAllText("$t\data\7952987A\basarimlar.txt", "1`t100`t1797796325`n13`t9`t1797796326`n")
        T 'başarımlar Port''tan gelir' ((Import-PortAchievements) -and [IO.File]::ReadAllText("$t\data-native\7952987A\achievements.txt").StartsWith('1'))
        [IO.File]::WriteAllText("$t\data-native\7952987A\achievements.json", '{ "schema": 1, "entries": { "1": { "percent": 100, "unlocked_at": null, "imported": true }, "2": { "percent": 100, "unlocked_at": 1797900000, "imported": false }, "13": { "percent": 12, "unlocked_at": null, "imported": false } } }')
        $a = Get-AchievementRecords $t; T 'başarımlar birlikte' (-not (Import-PortAchievements) -and $a['1'].Unlocked -eq 1797796325 -and $a['2'].Unlocked -eq 1797900000 -and $a['13'].Percent -eq 12 -and -not $a['13'].Unlocked)
        T 'yalnız menü oturum değildir' ($null -eq (Add-NativeSession))
        [IO.File]::WriteAllLines("$t\logs\native\tequila-native.log", [string[]]$log); T 'oyuna girilmeyen oturum yazılmaz' ($null -eq (Add-NativeSession))
        foreach ($f in 18, 20, 22) { $log += "2026-12-27T19:30:0$($f % 10).1Z  INFO larp_gpu::host: $f.5 fps, 50.0 ms/frame, 9000 draws/frame" }
        $log += '2026-12-27T19:31:30.1Z  INFO tequila_pc::render::frames: long frame 9: 812.4 ms, usual 50.0'
        [IO.File]::WriteAllLines("$t\logs\native\tequila-native.log", [string[]]$log); $s = Add-NativeSession
        T 'oturum okunur' ($s.minutes -eq '31.5' -and $s.fps_p50 -eq '20.5' -and $s.long_500ms -eq '1' -and $s.longest_ms -eq '812')
        T 'aynı oturum bir kez yazılır' ($null -eq (Add-NativeSession) -and @(Read-NativeSessions).Count -eq 1)
        T 'oturum satırı' ((Get-NativePlayText (Read-NativeSessions)) -like 'Toplam 32 dakika, 1 oturum. Son oturum *20,5 FPS, yarım saniyeyi geçen 1 takılma.' -and (Get-NativePlayText @()) -eq '')
    } finally { Initialize-NativePaths $keep; Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
    # Günlük zip'i: Native'in dosyaları içinde, ayar yolları yerine döner.
    $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-zip-' + $PID); [void](New-Item -ItemType Directory -Force $t)
    try {
        $z = Export-NtLogs $t
        $zip = [IO.Compression.ZipFile]::OpenRead($z.Path); try { $in = @($zip.Entries | ForEach-Object { $_.FullName }) } finally { $zip.Dispose() }
        T "günlük zip'i ($($in -join ', '))" (($in -contains 'sistem.txt') -and ($in -contains 'native/options-native.ini' -or -not (Test-Path -LiteralPath $script:NtOptPath)) -and @($in | Select-Object -Unique).Count -eq $in.Count -and $script:OptPath -eq $script:NtOptPath)
    } finally { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
    # Pencere kurulur, ayar değişir, geri alınır.
    [void](Build-MainWindow)
    T 'bütün başlatma ayarları ekranda' (@($script:NtDefs | Where-Object { -not $script:NtRows.ContainsKey([string]$_.id) }).Count -eq 0)
    T 'bütün F10 ayarları ekranda' ($script:F10Rows.Count -eq $script:Schema.Settings.Count)
    Set-NtOption 'vsync' '1'; T 'değişiklik sayılır' ((Get-Changes).Opt -contains 'vsync' -or [string]$script:St.OptOrig['vsync'] -eq '1')
    Set-NtOption 'streamBudget' 'abc'; T 'bozuk değer kaydettirmez' ($script:St.Invalid.Count -eq 1); Set-NtOption 'streamBudget' ''; T 'düzelince geçer' ($script:St.Invalid.Count -eq 0)
    foreach ($i in 0..4) { Set-Level $i; T "seviye seçimi $i" ((Get-LevelNow) -eq $i) }
    $q = @(-1..5 | ForEach-Object { Get-LevelQuestion $_ })
    T 'seviye sormadan uygulanmaz' ((Get-LevelNow) -eq 4 -and $null -eq (Get-LevelQuestion 4) -and (Get-LevelQuestion 3).Title -eq 'Yüksek uygulansın mı?' -and $q.Count -ge 5)
    $script:CardGb = 11.7; $w = @((Get-LevelQuestion 0).Points).Count; Set-Level 0
    T 'küçük karta uyarı' (@((Get-LevelQuestion 4).Points).Count -eq $w + 1 -and @((Get-LevelQuestion 3).Points).Count -eq $w); $script:CardGb = $null
    $script:UI.Tabs.SelectedIndex = 4; Update-TrophyView; T 'başarımlar sayfası' ($script:UI.TrophyList.Children.Count -eq 55 -and ($script:UI.TrophyRaw.Text -like '*Başlatma > PANDİK*' -or [string]$script:St.OptCur['achievements'] -eq '1') -and $script:NtTrophy -like '*birlikte sayılır*')
    Undo-All; T 'geri al' ((Get-Changes).Count -eq 0)
    # İlk açılış: önerilen ayar yalnız oyuncunun hiç ayarı yokken, bir kez.
    $keep = $script:OptPath, $script:NtSettings, $script:Presets, $script:St.OptOrig, $script:St.OptCur; $script:Presets = @($pcs.top.auto)
    T 'ilk açılış: dosyası olana karışmaz' (-not (Set-NtFirstRun) -or -not (Test-Path -LiteralPath $keep[0]))
    Undo-All; $script:OptPath = 'X:\yok.ini'; $script:NtSettings = 'X:\yok2.ini'; $script:St.OptOrig = Copy-Map $script:OptDefaults; $script:St.OptCur = Copy-Map $script:OptDefaults
    T 'ilk açılış: önerilen seçilir' ((Set-NtFirstRun) -and [string]$script:St.F10Cur['resolution'] -eq '3840x2160' -and [string]$script:St.OptCur['textureKeep'] -eq '1' -and $script:NtNew -eq $false)
    # (Dosyayı launcher'ın kendisi yazdıysa da seçilir; oyuncu değiştirdiyse seçilmez.)
    $t = Join-Path ([IO.Path]::GetTempPath()) ('pandik-native-yeni-' + $PID + '.ini'); $keepFirst = $script:NtFirstOpt
    try {
        Undo-All; $script:OptPath = $t; New-NativeOptions $script:NtOptDefaultPath $t 11.7 15.9; $script:NtFirstOpt = [IO.File]::ReadAllText($t)
        $a = Set-NtFirstRun; Undo-All; [IO.File]::AppendAllText($t, "vsync = 1`r`n"); $b = Set-NtFirstRun
        T 'ilk açılış: kendi yazdığı dosya engel olmaz, oyuncununki olur' ($a -and -not $b)
    } finally { $script:OptPath = 'X:\yok.ini'; $script:NtFirstOpt = $keepFirst; Remove-Item -LiteralPath $t -Force -ErrorAction SilentlyContinue }
    Undo-All; $script:St.OptCur['vsync'] = $(if ([string]$script:St.OptOrig['vsync'] -eq '1') { '0' } else { '1' }); T 'ilk açılış: oyuncu bir şey seçtiyse karışmaz' (-not (Set-NtFirstRun))
    $script:OptPath, $script:NtSettings, $script:Presets, $script:St.OptOrig, $script:St.OptCur = $keep; Undo-All
    foreach ($s in 'nothing', 'driver', 'unchecked', 'not_ready', 'small', 'ready') {
        $script:SdState = [pscustomobject]@{ state = $s; listed = 10; ready = 5; missing = 5; more_known = 0; refused = 0; blobs = 5; behind = $false; adapter = 'NVIDIA X'; driver = '32.0.16.1088'; made_with = '32.0.15.9999'; same_engine = $true; same_settings = $true }
        $w = Get-ShaderWords $script:SdState; T "shader durumu $s" ([bool]$w.Title -and [bool]$w.Text -and ($w.Ask -eq ($s -eq 'ready')))
    }
    $r = Read-ShaderProgress "STEP make`nPROGRESS 10/100 3 25/50`nMAKING 5/9"
    T 'shader günlüğü' ($r.Made -eq 10 -and $r.Of -eq 100 -and $r.Compiled -eq 3 -and $r.Done -eq 25 -and $r.Work -eq 50 -and $r.Making[1] -eq 9)
    Write-Host "Native deneme: $script:NtOk geçti, $script:NtBad kaldı"
    return $script:NtBad
}

# =====================================================================================================
#  Başlat
# =====================================================================================================
$script:Schema = Import-Schema
if (-not $script:Schema) {
    [void][Windows.MessageBox]::Show("bin\native-sema.json yok ya da okunamadı.`nPaketi eksiksiz çıkardığından emin ol.", 'PANDİK Native', 'OK', 'Error')
    exit 1
}
Initialize-KeyCanon; Set-CtlMode
$script:NtNew = -not (Test-Path -LiteralPath $script:OptPath) -and -not (Test-Path -LiteralPath $script:NtSettings)
if (-not (Test-Path -LiteralPath $script:OptPath) -and (Test-Path -LiteralPath $script:OptDefaultPath)) { try { $m = Get-NativeMemory; New-NativeOptions $script:OptDefaultPath $script:OptPath $m.Card $m.Ram; $script:NtFirstOpt = [IO.File]::ReadAllText($script:OptPath) } catch { Write-Log "options-native.ini olusturulamadi: $($_.Exception.Message)" } }
Initialize-State
if ($NtAsked.Test) { exit (Invoke-NtSelfTest) }
if ($NtAsked.Png) { Invoke-NtRender $NtAsked.Png; exit 0 }

[void](Build-MainWindow)
try { [Windows.Threading.Dispatcher]::CurrentDispatcher.add_UnhandledException({ param($snd, $ea) Write-Log ('Yakalanmamış hata: ' + $ea.Exception.Message); $ea.Handled = $true }) } catch { }
$script:Win.Add_ContentRendered({ Invoke-Guard { Start-ShaderCheck; Start-Analysis; Update-Presets } })
$gameTimer = New-Object Windows.Threading.DispatcherTimer
$gameTimer.Interval = [TimeSpan]::FromSeconds(3)
$gameTimer.Add_Tick({ Invoke-Guard { if ($script:UI.StartView.Visibility -ne 'Visible') { Update-GameState } } })
$gameTimer.Start()
[void]$script:Win.ShowDialog()
$gameTimer.Stop()
