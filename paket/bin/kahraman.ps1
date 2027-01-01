# PANDİK launcher: "Mods" sayfası. Şimdilik tek mod: Kahraman E. modlar.ps1 yükler, iki launcher da kullanır. UTF-8 BOM'lu (Türkçe metinler).
#
# Modun parçaları bin\kahraman\ içinde gelir ve açılana kadar hiçbir şeye dokunmaz. Pakette oyunun hiçbir dosyası yoktur: kahramanın modeli ilk
# açılışta oyuncunun kendi oyunundan hazırlanır (kahraman-arac.exe, kahraman.tarif). Oyunun klasörü yalnız okunur; sonuç bin\mods\rpf'e yazılır.
#
#   kahraman.ps1 -Hazirla -Oyun <klasör> -Mods <bin\mods>     modeli hazırlar (launcher arka planda çağırır)
#   kahraman.ps1 -Sil -Oyun <klasör> -Mods <bin\mods>         hazırlanan modeli siler
param([switch]$Hazirla, [switch]$Sil, [string]$Oyun = '', [string]$Mods = '')

$script:HeroDir = Join-Path $PSScriptRoot 'kahraman'
$script:HeroKit = @('kahraman-arac.exe', 'kahraman.tarif', 'isim.txt', 'renk.png', 'kabart.png', 'puruz.png', 'kara_e.asi', 'kara_e.luau', 'ViceHook.dll', 'ViceLuau.asi', 'vicerpf_mods.dll')
$script:HeroLook = @('kahraman-arac.exe', 'kahraman.tarif', 'isim.txt', 'renk.png', 'kabart.png', 'puruz.png')
$script:HeroNeedMB = 2500

function Get-HeroHash([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return '' }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}
function Test-HeroSame([string]$A, [string]$B) {
    if (-not (Test-Path -LiteralPath $A -PathType Leaf) -or -not (Test-Path -LiteralPath $B -PathType Leaf)) { return $false }
    if ((Get-Item -LiteralPath $A).Length -ne (Get-Item -LiteralPath $B).Length) { return $false }
    return ((Get-HeroHash $A) -eq (Get-HeroHash $B))
}

# Hazırlanan modelin kimliği: modelin parçaları ve oyunun o modelin yazıldığı dosyası. Biri değişince model yeniden hazırlanır.
function Get-HeroStamp([string]$Kit, [string]$Game) {
    $l = @($script:HeroLook | Where-Object { $_ -ne 'kahraman-arac.exe' } | ForEach-Object { Get-HeroHash (Join-Path $Kit $_) })
    $a = Join-Path $Game 'appdata0.rpf'
    $l += $(if ($Game -and (Test-Path -LiteralPath $a)) { [string](Get-Item -LiteralPath $a).Length } else { '-' })
    $s = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($s.ComputeHash([Text.Encoding]::ASCII.GetBytes($l -join ' '))) -replace '-', '') } finally { $s.Dispose() }
}
function Get-HeroMark([string]$Dir) { return (Join-Path $Dir 'vicerpf\kara_e.hazir') }
function Test-HeroReady([string]$Kit, [string]$Dir, [string]$Game) {
    $m = Get-HeroMark $Dir
    foreach ($f in 'rpf\appdata0.rpf', 'rpf\pack\q\q.rpf', 'rpf\data\ttdb\peds\ttdb_peds_0_3.ttpf') { if (-not (Test-Path -LiteralPath (Join-Path $Dir $f) -PathType Leaf)) { return $false } }
    return ((Test-Path -LiteralPath $m) -and ([IO.File]::ReadAllText($m).Trim() -eq (Get-HeroStamp $Kit $Game)))
}

# Yükleyiciyi (vicerpf_mods.dll) kahramandan başka kullanan var mı: kurulu başka bir model modu ya da elle konmuş bir arşiv.
function Test-HeroLoaderShared([string]$Dir) {
    $own = @('appdata0.rpf', 'pack/q/q.rpf', 'data/ttdb/peds/ttdb_peds_0_3.ttpf')
    $r = Join-Path $Dir 'rpf'
    if (Test-Path -LiteralPath $r) {
        $n = (Get-Item -LiteralPath $r).FullName.TrimEnd('\').Length + 1
        foreach ($f in @(Get-ChildItem -LiteralPath $r -Recurse -File -ErrorAction SilentlyContinue)) { if ($own -notcontains $f.FullName.Substring($n).Replace('\', '/')) { return $true } }
        # (Bağlantılı bir klasörün içi eski Windows'ta taranmaz; bilinen dosya dışında bir şey aramak için ayrıca bakılır.)
        foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $r 'data') -Recurse -File -ErrorAction SilentlyContinue)) { if ($f.Name -ne 'ttdb_peds_0_3.ttpf') { return $true } }
    }
    $j = Join-Path $Dir 'vicerpf\mods.json'
    if (Test-Path -LiteralPath $j) { try { if (@(([IO.File]::ReadAllText($j) | ConvertFrom-Json).mods | Where-Object { $_.name -ne 'kara_e' }).Count) { return $true } } catch { return $true } }
    return $false
}

# Durum: Kit (parçalar pakette), On, Half (yalnız biri yerinde), Old (yerindekiler pakettekilerden başka), Ready, Warn.
function Get-HeroState([string]$Kit, [string]$Dir, [string]$Game) {
    $asi = Join-Path $Dir 'kara_e.asi'; $lua = Join-Path $Dir 'scripts\kara_e.luau'
    $a = Test-Path -LiteralPath $asi -PathType Leaf; $l = Test-Path -LiteralPath $lua -PathType Leaf
    $r = [ordered]@{ Missing = @($script:HeroKit | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Kit $_) -PathType Leaf) }); On = ($a -and $l); Half = ($a -xor $l); Old = $false; Ready = (Test-HeroReady $Kit $Dir $Game); Warn = '' }
    $r.Kit = (@($r.Missing).Count -eq 0)
    if ($r.On -and $r.Kit) { $r.Old = -not ((Test-HeroSame $asi (Join-Path $Kit 'kara_e.asi')) -and (Test-HeroSame $lua (Join-Path $Kit 'kara_e.luau'))) }
    if ($r.On) {
        foreach ($f in 'ViceHook.dll', 'ViceLuau.asi', 'vicerpf_mods.dll') { if (-not (Test-Path -LiteralPath (Join-Path $Dir $f) -PathType Leaf)) { $r.Warn = "$f yok ya da kapalı: kahraman onsuz gelmez. Kapatıp yeniden açarsan yerine konur."; break } }
    }
    return [pscustomobject]$r
}

# Bir dosyayı mods klasöründen kaldırır. Pakettekiyle aynıysa silinir (aslı pakette durur); değiştirilmişse bin\mods\disabled'a taşınır.
function Remove-HeroFile([string]$Kit, [string]$Dir, [string]$Rel) {
    $p = Join-Path $Dir $Rel
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { return }
    $n = Split-Path -Leaf $Rel
    if (Test-HeroSame $p (Join-Path $Kit $n)) { Remove-Item -LiteralPath $p -Force; return }
    Move-HeroAside $Dir $p
}
function Move-HeroAside([string]$Dir, [string]$Path) {
    $d = Join-Path $Dir 'disabled'; [void](New-Item -ItemType Directory -Force $d)
    $to = Join-Path $d (Split-Path -Leaf $Path)
    if (Test-Path -LiteralPath $to) { $to += '.eski-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff') }
    Move-Item -LiteralPath $Path -Destination $to
}

# Açar: yalnız eksik olanı koyar. Oyuncunun kendi ViceHook'una dokunulmaz. Söylenecekleri döndürür.
function Enable-Hero([string]$Kit, [string]$Dir) {
    $say = New-Object System.Collections.ArrayList
    [void](New-Item -ItemType Directory -Force (Join-Path $Dir 'scripts'))
    foreach ($f in 'ViceHook.dll', 'ViceLuau.asi') {
        $to = Join-Path $Dir $f; $off = Join-Path $Dir "disabled\$f"
        if (Test-Path -LiteralPath $to -PathType Leaf) { continue }
        if (Test-Path -LiteralPath $off -PathType Leaf) { Move-Item -LiteralPath $off -Destination $to; [void]$say.Add("kapalı duran $f geri açıldı") }
        else { Copy-Item -LiteralPath (Join-Path $Kit $f) -Destination $to }
    }
    # Yükleyicinin bizdeki hali Native'de de çalışır; başka bir kopya varsa o silinmez, disabled'a taşınır.
    $own = Join-Path $Kit 'vicerpf_mods.dll'; $to = Join-Path $Dir 'vicerpf_mods.dll'
    if ((Test-Path -LiteralPath $to -PathType Leaf) -and -not (Test-HeroSame $to $own)) { Move-HeroAside $Dir $to; [void]$say.Add('eski vicerpf_mods.dll disabled klasörüne alındı') }
    if (-not (Test-Path -LiteralPath $to -PathType Leaf)) { Copy-Item -LiteralPath $own -Destination $to }
    foreach ($x in @(@('kara_e.luau', 'scripts\kara_e.luau'), @('kara_e.asi', 'kara_e.asi'))) {
        $p = Join-Path $Dir $x[1]
        if ((Test-Path -LiteralPath $p -PathType Leaf) -and -not (Test-HeroSame $p (Join-Path $Kit $x[0]))) { Move-HeroAside $Dir $p }
        Copy-Item -LiteralPath (Join-Path $Kit $x[0]) -Destination $p -Force
    }
    return $say.ToArray()
}

# Kapatır: öteki modların kullandığı hiçbir şeye dokunmaz. Hazırlanan model yerinde kalır, yeniden açmak anlıktır.
function Disable-Hero([string]$Kit, [string]$Dir) {
    Remove-HeroFile $Kit $Dir 'kara_e.asi'
    Remove-HeroFile $Kit $Dir 'scripts\kara_e.luau'
    if (-not (Test-HeroLoaderShared $Dir) -and (Test-HeroSame (Join-Path $Dir 'vicerpf_mods.dll') (Join-Path $Kit 'vicerpf_mods.dll'))) { Remove-Item -LiteralPath (Join-Path $Dir 'vicerpf_mods.dll') -Force }
    $others = @(Get-ChildItem -LiteralPath $Dir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '\.asi$' -and $_.Name -ne 'ViceLuau.asi' }).Count + @(Get-ChildItem -LiteralPath (Join-Path $Dir 'scripts') -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '\.(lua|luau|js|cs)$' }).Count
    if (-not $others) { foreach ($f in 'ViceLuau.asi', 'ViceHook.dll') { if (Test-HeroSame (Join-Path $Dir $f) (Join-Path $Kit $f)) { Remove-Item -LiteralPath (Join-Path $Dir $f) -Force } } }
}

# ---- Arka plandaki iş ---------------------------------------------------------------------------------------------
function Invoke-HeroTool([string]$Kit, [string[]]$Arg, [string]$Log) {
    $q = @('--names', (Join-Path $Kit 'isim.txt')) + $Arg | ForEach-Object { if ($_ -match '\s') { '"' + $_.TrimEnd('\') + '"' } else { $_ } }
    $i = New-Object Diagnostics.ProcessStartInfo (Join-Path $Kit 'kahraman-arac.exe'), ($q -join ' ')
    $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardError = $true; $i.RedirectStandardOutput = $true
    $i.StandardErrorEncoding = [Text.Encoding]::UTF8; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
    $p = [Diagnostics.Process]::Start($i)
    try { $p.PriorityClass = 'BelowNormal' } catch { }
    $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEnd(); $p.WaitForExit()
    Add-Content -LiteralPath $Log -Encoding UTF8 -Value ("> " + ($Arg -join ' ') + "`r`n" + $e + $o.Result + "çıkış $($p.ExitCode)")
    if ($p.ExitCode -ne 0) { $m = @(($e -split "`r?`n") | Where-Object { $_ -match '^error' })[0]; throw $(if ($m) { $m } else { "araç $($p.ExitCode) ile bitti" }) }
}
function Invoke-HeroPrepare([string]$Kit, [string]$Dir, [string]$Game) {
    $log = Join-Path $Dir 'vicerpf\kara_e.log'; $work = Join-Path $Dir 'vicerpf\kara_e-is'
    [void](New-Item -ItemType Directory -Force (Join-Path $Dir 'vicerpf'))
    Set-Content -LiteralPath $log -Encoding UTF8 -Value ("Kahraman E, " + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'))
    Remove-Item -LiteralPath (Get-HeroMark $Dir) -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    try {
        $k = { param($n) Join-Path $Kit $n }
        Invoke-HeroTool $Kit @('ped', 'own', $Game, 'cs_ricardo_diaz', 'kara_e', '-o', (Join-Path $work 'kara_e'), '--recipe', (& $k 'kahraman.tarif'), '--picture', (& $k 'renk.png'), '--bumps', (& $k 'kabart.png'), '--shine', (& $k 'puruz.png')) $log
        Invoke-HeroTool $Kit @('ped', 'install', $Game, (Join-Path $work 'kara_e'), '--mods', $Dir) $log
        [IO.File]::WriteAllText((Get-HeroMark $Dir), (Get-HeroStamp $Kit $Game))
        if (-not (Test-HeroReady $Kit $Dir $Game)) { throw 'hazırlanan dosyalar yerinde değil' }
    } finally { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
}
function Invoke-HeroDelete([string]$Kit, [string]$Dir, [string]$Game) {
    $log = Join-Path $Dir 'vicerpf\kara_e.log'
    Invoke-HeroTool $Kit @('mod', 'uninstall', $Game, 'kara_e', '--mods', $Dir) $log
    Remove-Item -LiteralPath (Get-HeroMark $Dir) -Force -ErrorAction SilentlyContinue
}
if ($Hazirla -or $Sil) {
    $ErrorActionPreference = 'Stop'
    try { if ($Hazirla) { Invoke-HeroPrepare $script:HeroDir $Mods $Oyun } else { Invoke-HeroDelete $script:HeroDir $Mods $Oyun }; exit 0 }
    catch { Add-Content -LiteralPath (Join-Path $Mods 'vicerpf\kara_e.log') -Encoding UTF8 -Value ('HATA: ' + $_.Exception.Message); exit 1 }
}

# Aracın hatasının oyuncuya söylenecek hali.
function Get-HeroError([string]$Log) {
    $t = @(($Log -split "`r?`n") | Where-Object { $_ -match '^(HATA: |error)' }) | Select-Object -Last 1
    if ($Log -match 'another one than the recipe was made for|is not known: use another donor|lacks a bone|No such|is not in ') { return 'Oyunun sürümü bu modun beklediği sürüm değil (1.0.2.1 gerekir) ya da oyun klasöründe eksik dosya var.' }
    if ($Log -match 'os error 112|not enough space|disk') { return 'Diskte yer kalmadı.' }
    return $(if ($t) { $t -replace '^HATA: ', '' } else { 'Sebebi bin\mods\vicerpf\kara_e.log dosyasında.' })
}

# ---- Sayfa --------------------------------------------------------------------------------------------------------
$script:HeroKeys = @(
    @('N', 'kahraman ol / eski haline dön (ölümsüzsün)'), @('T', 'uçuş: W A S D yön, SHIFT hızlı, SPACE yukarı, CTRL aşağı'), @('ALT + W', 'yerde süper hız'),
    @('Z', 'göz ışını (basılı tut)'), @('Y', 'dondurucu nefes (basılı tut)'), @('O', 'duvarların arkasındaki insanları gör'),
    @('Sol tık', 'yumruk: insanları ve arabaları savurur'), @('Sol tık (basılı)', 'karşındakini tut, baktığın yere fırlat'), @('+ Sağ tık', 'tutarken atışın gücünü ayarla'))
$script:HeroXaml = @'
      <!-- ============ MODS ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 8 1 L 10 6 L 15 6 L 11 9.5 L 12.5 15 L 8 11.8 L 3.5 15 L 5 9.5 L 1 6 L 6 6 Z" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Mods" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Mods"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" TextWrapping="Wrap" Text="PANDİK'in kendi modları. Hepsi kapalı gelir; kapalıyken oyuna hiçbir şey eklenmez. Kendi koyduğun modlar için Mod dosyaları sayfasını kullan."/>
            <Border Style="{StaticResource Card}">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                <Border Width="196" Height="290" CornerRadius="10" Margin="0,0,24,0" VerticalAlignment="Top" Background="#1E1E22"><Border.Child><Image x:Name="HeroPic" Stretch="UniformToFill" HorizontalAlignment="Center" VerticalAlignment="Center"/></Border.Child></Border>
                <StackPanel Grid.Column="1">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel Margin="0,0,20,0">
                      <TextBlock Text="Kahraman E" FontSize="21" FontWeight="Bold"/>
                      <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,4,0,0" Text="Oyunda N tuşuyla siyah pelerinli kahramana dönüşürsün: uçuş, göz ışını, dondurucu nefes, süper hız, tutup fırlatma. Pelerin kendi kumaş fiziğiyle savrulur."/>
                    </StackPanel>
                    <CheckBox x:Name="HeroSwitch" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Top" Margin="0,4,0,0"/>
                  </Grid>
                  <TextBlock x:Name="HeroNote" FontSize="13.5" FontWeight="SemiBold" TextWrapping="Wrap" Margin="0,14,0,0"/>
                  <ProgressBar x:Name="HeroBar" Height="5" Margin="0,10,0,0" IsIndeterminate="False" Foreground="#FF6B1A" Background="#2A2A2F" BorderThickness="0" Visibility="Collapsed"/>
                  <TextBlock x:Name="HeroWarn" FontSize="12.5" Foreground="#FFB547" TextWrapping="Wrap" Margin="0,8,0,0" Visibility="Collapsed"/>
                  <WrapPanel Margin="0,14,0,0">
                    <Button x:Name="BtnHeroRenew" Content="Yeni sürümünü kur" Style="{StaticResource CyanBtn}" Margin="0,0,8,0" Visibility="Collapsed"/>
                    <Button x:Name="BtnHeroDelete" Content="Hazırlananı sil (1 GB açılır)" Style="{StaticResource CyanBtn}" Visibility="Collapsed"/>
                  </WrapPanel>
                </StackPanel>
              </Grid>
            </Border>
            <TextBlock Style="{StaticResource Sec}" Margin="2,18,0,8" Text="TUŞLAR"/>
            <Border Style="{StaticResource Card}"><StackPanel x:Name="HeroKeyRows"/></Border>
            <TextBlock Style="{StaticResource Sec}" Margin="2,18,0,8" Text="BİLMEN GEREKENLER"/>
            <Border Style="{StaticResource Card}">
              <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" LineHeight="20" Text="İlk açışta model senin oyunundan hazırlanır: yarım dakika ile birkaç dakika sürer, paketin olduğu diskte 2,5 GB boş yer ister, sonunda 1 GB kaplar. Oyunun klasörü yalnız okunur, içine bir şey yazılmaz.&#x0a;Oyunda denendiği yer Native sürümüdür. Port'ta yüklenir ama oyunda denenmedi.&#x0a;Görev sırasında kapalı tutman iyi olur: kahraman ölümsüzdür ve görevlerin kendi sahnelerini bozabilir.&#x0a;Modun yükleyicileri ViceHook ve vicerpf'tir (MIT, Ethan Aldrich). Lisansları bin\kahraman\lisanslar içinde."/>
            </Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
'@
$script:HeroKeyXaml = @'
<Grid @NS@ Margin="0,5,0,5"><Grid.ColumnDefinitions><ColumnDefinition Width="150"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
  <Border Background="#1E1E22" BorderBrush="#33333A" BorderThickness="1" CornerRadius="5" Padding="9,3" HorizontalAlignment="Left"><TextBlock x:Name="K" FontSize="12.5" FontWeight="SemiBold"/></Border>
  <TextBlock x:Name="T" Grid.Column="1" FontSize="13" Foreground="#A1A1AA" TextWrapping="Wrap" VerticalAlignment="Center"/></Grid>
'@
function Get-HeroGame {
    $f = Join-Path $script:Root 'game-dir.txt'
    if (Test-Path -LiteralPath $f) {
        $g = ([string](Get-Content -LiteralPath $f -TotalCount 1 -Encoding UTF8)).Trim([char]0xFEFF).Trim()
        if ($g -and (Test-Path -LiteralPath (Join-Path $g 'appdata0.rpf'))) { return $g }
    }
    return ''
}

# Durum satırı ve uyarısı.
function Get-HeroLines($S, [bool]$Busy, [string]$Game, [bool]$ModsOn) {
    $w = ''
    if ($Busy) { return [pscustomobject]@{ Note = 'Hazırlanıyor: kahramanın modeli kendi oyunundan yapılıyor. Launcher açık kalsın.'; Warn = ''; Colour = 'Accent' } }
    if (-not $S.Kit) { return [pscustomobject]@{ Note = 'Kurulamaz: pakette eksik dosya var.'; Warn = 'Eksik: ' + (@($S.Missing) -join ', ') + '. Paketi yeniden çıkar; virüs programı silmiş de olabilir.'; Colour = 'Orange' } }
    if ($S.On -and $S.Ready) { $n = 'Açık. Oyuna girince N tuşuna bas.'; $c = 'Green' }
    elseif ($S.On) { $n = 'Güçleri açık, görünüşü hazır değil.'; $c = 'Orange'; $w = 'Oyun ya da mod güncellenmiş: kapatıp yeniden açarsan model yeniden hazırlanır.' }
    elseif ($S.Ready) { $n = 'Kapalı. Modeli hazır, açmak anlıktır.'; $c = 'TextDim' }
    else { $n = 'Kapalı.'; $c = 'TextDim'; if (-not $Game) { $w = 'Oyunun klasörü henüz bilinmiyor: önce oyunu bir kez başlat ya da klasörünü seç, sonra buraya dön.' } }
    if ($S.Half) { $w = 'Yarım kalmış: açıp kapatırsan düzelir.' }
    if ($S.Old) { $w = 'Bu paketle modun yeni bir sürümü geldi (ya da dosyalarını sen değiştirdin; seninkiler silinmez, disabled klasörüne alınır).' }
    if ($S.On -and $S.Warn) { $w = $S.Warn }
    if ($S.On -and -not $ModsOn) { $w = 'Mod dosyaları sayfasındaki "Modları yükle" kapalı: o açılmadan kahraman gelmez.' }
    return [pscustomobject]@{ Note = $n; Warn = $w; Colour = $c }
}

function Update-HeroView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('HeroSwitch')) { return }
    $game = Get-HeroGame; $busy = [bool]$script:HeroProc
    $s = Get-HeroState $script:HeroDir (Get-ModDir) $game
    $t = Get-HeroLines $s $busy $game ([string]$script:St.OptCur['mods'] -ne '0')
    $was = $script:Loading; $script:Loading = $true
    try {
        $u.HeroSwitch.IsChecked = ($s.On -or ($busy -and $script:HeroWant)); $u.HeroSwitch.IsEnabled = (-not $busy -and ($s.Kit -or $s.On -or $s.Half))
        $u.HeroNote.Text = $t.Note; $u.HeroNote.Foreground = $script:Win.FindResource($t.Colour)
        $u.HeroWarn.Text = $t.Warn; $u.HeroWarn.Visibility = $(if ($t.Warn) { 'Visible' } else { 'Collapsed' })
        $u.HeroBar.Visibility = $(if ($busy) { 'Visible' } else { 'Collapsed' }); $u.HeroBar.IsIndeterminate = $busy
        $u.BtnHeroRenew.Visibility = $(if ($s.Old -and $s.Kit -and -not $busy) { 'Visible' } else { 'Collapsed' })
        $u.BtnHeroDelete.Visibility = $(if (-not $s.On -and $s.Ready -and $s.Kit -and -not $busy) { 'Visible' } else { 'Collapsed' })
    } finally { $script:Loading = $was }
}

function Start-HeroWork([string]$What) {
    $d = Get-ModDir; [void](New-Item -ItemType Directory -Force $d)
    $q = { param($x) '"' + $x.TrimEnd('\') + '"' }
    $script:HeroJob = $What
    $script:HeroProc = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -PassThru -WorkingDirectory $script:Root -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (& $q (Join-Path $script:BinDir 'kahraman.ps1')), $What, '-Oyun', (& $q (Get-HeroGame)), '-Mods', (& $q $d))
    $null = $script:HeroProc.Handle
    if (-not $script:HeroTimer) {
        $script:HeroTimer = New-Object Windows.Threading.DispatcherTimer; $script:HeroTimer.Interval = [TimeSpan]::FromMilliseconds(500)
        $script:HeroTimer.Add_Tick({ Invoke-Guard { if ($script:HeroProc -and $script:HeroProc.HasExited) { Stop-HeroWork } } })
    }
    $script:HeroTimer.Start(); Update-HeroView
}

function Stop-HeroWork {
    $script:HeroTimer.Stop(); $code = $script:HeroProc.ExitCode; $script:HeroProc = $null
    $log = Join-Path (Get-ModDir) 'vicerpf\kara_e.log'
    $why = $(if ($code -ne 0) { Get-HeroError $(if (Test-Path -LiteralPath $log) { [IO.File]::ReadAllText($log) } else { '' }) } else { '' })
    if ($script:HeroJob -eq '-Sil') {
        Update-ModView; Set-Status $(if ($code -eq 0) { 'Kahramanın hazırlanan modeli silindi. Açarsan yeniden hazırlanır.' } else { "Silinemedi: $why" }) $(if ($code -eq 0) { 'ok' } else { 'err' }); return
    }
    if ($code -ne 0) { Update-ModView; Set-Status "Kahraman hazırlanamadı, mod kapalı kaldı. $why" 'err'; return }
    Complete-HeroOn
}

function Complete-HeroOn {
    # (Hazırlık sürerken oyun açılmış olabilir: dosyaları kilitlidir.)
    if (Get-AnyGameRunning) { Update-ModView; Set-Status 'Model hazır. Oyun açık olduğu için mod açılmadı: oyunu kapatınca anahtarı yeniden çevir.' 'warn'; return }
    $say = @(Enable-Hero $script:HeroDir (Get-ModDir))
    Update-ModView
    Set-Status ('Kahraman açıldı: oyunun bir sonraki açılışında N tuşuna bas.' + $(if ($say.Count) { ' (' + ($say -join '; ') + ')' } else { '' })) 'ok'
}

function Switch-Hero([bool]$On) {
    if ($script:HeroProc) { Update-HeroView; return }
    if (Get-AnyGameRunning) { Update-ModView; Set-Status 'Oyun açıkken mod açılıp kapatılamaz: önce oyunu kapat.' 'warn'; return }
    $d = Get-ModDir
    if (-not $On) { Disable-Hero $script:HeroDir $d; Update-ModView; Set-Status 'Kahraman kapatıldı. Oyunun bir sonraki açılışında yok.' 'ok'; return }
    $game = Get-HeroGame
    if (-not $game) { Update-HeroView; Set-Status 'Oyunun klasörü bilinmiyor: önce oyunu bir kez başlat, sonra kahramanı aç.' 'warn'; return }
    if (Test-HeroReady $script:HeroDir $d $game) { Complete-HeroOn; return }
    $free = 0; try { $free = [math]::Floor((New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($script:Root))).AvailableFreeSpace / 1MB) } catch { $free = $script:HeroNeedMB }
    if ($free -lt $script:HeroNeedMB) { Update-HeroView; Set-Status ("Yer yetmiyor: modeli hazırlamak için {0:N1} GB boş yer gerekir, {1:N1} GB var." -f ($script:HeroNeedMB / 1024), ($free / 1024)) 'warn'; return }
    $script:HeroWant = $true; Start-HeroWork '-Hazirla'
    Set-Status 'Kahraman hazırlanıyor. Bu sırada launcher''ı kapatma.' 'info'
}

function Register-HeroEvents {
    $u = $script:UI
    if (-not $u.ContainsKey('HeroSwitch')) { return }
    $pic = Join-Path $script:HeroDir 'kapak.jpg'
    if (Test-Path -LiteralPath $pic) { try { $b = New-Object Windows.Media.Imaging.BitmapImage; $b.BeginInit(); $b.CacheOption = 'OnLoad'; $b.UriSource = New-Object Uri $pic; $b.EndInit(); $b.Freeze(); $u.HeroPic.Source = $b } catch { } }
    foreach ($k in $script:HeroKeys) { $r = New-Xaml $script:HeroKeyXaml.Replace('@NS@', $script:NS); $r.FindName('K').Text = $k[0]; $r.FindName('T').Text = $k[1]; [void]$u.HeroKeyRows.Children.Add($r) }
    $u.HeroSwitch.Add_Click({ param($snd, $ea) Invoke-Guard { Switch-Hero ([bool]$snd.IsChecked) } })
    $u.BtnHeroRenew.Add_Click({ param($snd, $ea) Invoke-Guard { Switch-Hero $true } })
    $u.BtnHeroDelete.Add_Click({ param($snd, $ea) Invoke-Guard { if (Get-AnyGameRunning) { Set-Status 'Oyun açıkken silinemez: önce oyunu kapat.' 'warn'; return }; $script:HeroWant = $false; Start-HeroWork '-Sil' } })
}

# Kendini deneme (modlar.ps1'in Test-Mods'u çağırır). Kurgu bir paket ve klasörle: oyuna, araca ve oyuncunun modlarına dokunmaz.
function Test-Hero([scriptblock]$T) {
    $d = Join-Path ([IO.Path]::GetTempPath()) ('pandik-kahraman-' + [guid]::NewGuid().ToString('N')); $kit = Join-Path $d 'kit'; $m = Join-Path $d 'mods'; $g = Join-Path $d 'oyun'
    foreach ($x in $kit, "$m\scripts", "$m\disabled", "$m\vicerpf", "$m\rpf\pack\q", "$m\rpf\data\ttdb\peds", $g) { [void](New-Item -ItemType Directory -Force $x) }
    try {
        foreach ($n in $script:HeroKit) { [IO.File]::WriteAllText((Join-Path $kit $n), "paket $n") }
        [IO.File]::WriteAllText("$g\appdata0.rpf", 'oyun')
        $names = { (@(Get-ChildItem -LiteralPath $m -Recurse -File | Where-Object { $_.FullName -notmatch '\\(rpf|vicerpf)\\' } | ForEach-Object { $_.FullName.Substring($m.Length + 1) } | Sort-Object) -join ' ') }
        $s = Get-HeroState $kit $m $g
        & $T 'kahraman: temiz paket kapalıdır' ($s.Kit -and -not $s.On -and -not $s.Half -and -not $s.Ready -and (& $names) -eq '')
        $say = @(Enable-Hero $kit $m)
        & $T 'kahraman: açınca yerine konur' ($say.Count -eq 0 -and (& $names) -eq 'kara_e.asi scripts\kara_e.luau ViceHook.dll ViceLuau.asi vicerpf_mods.dll' -and (Get-HeroState $kit $m $g).On)
        Disable-Hero $kit $m
        & $T 'kahraman: kapatınca iz kalmaz' ((& $names) -eq '')
        # Oyuncunun kendi modları ve ViceHook'u
        [IO.File]::WriteAllText("$m\ViceHook.dll", 'oyuncununki'); [IO.File]::WriteAllText("$m\baska.asi", 'b'); [IO.File]::WriteAllText("$m\scripts\baska.luau", 'b'); [IO.File]::WriteAllText("$m\vicerpf_mods.dll", 'resmi'); [IO.File]::WriteAllText("$m\disabled\ViceLuau.asi", 'kapalı duran')
        $say = @(Enable-Hero $kit $m)
        & $T 'kahraman: oyuncunun ViceHook''u kalır, kapalı eklenti açılır' ([IO.File]::ReadAllText("$m\ViceHook.dll") -eq 'oyuncununki' -and [IO.File]::ReadAllText("$m\ViceLuau.asi") -eq 'kapalı duran' -and $say.Count -eq 2)
        & $T 'kahraman: başka yükleyici silinmez' ([IO.File]::ReadAllText("$m\disabled\vicerpf_mods.dll") -eq 'resmi' -and [IO.File]::ReadAllText("$m\vicerpf_mods.dll") -eq 'paket vicerpf_mods.dll')
        [IO.File]::WriteAllText("$m\scripts\kara_e.luau", 'oyuncunun ayarı')
        $s = Get-HeroState $kit $m $g
        & $T 'kahraman: değişen dosya fark edilir' ($s.On -and $s.Old)
        Disable-Hero $kit $m
        & $T 'kahraman: kapatınca öteki modlar ve değiştirdiği dosya kalır' ((& $names) -eq 'baska.asi disabled\kara_e.luau disabled\vicerpf_mods.dll scripts\baska.luau ViceHook.dll ViceLuau.asi' -and [IO.File]::ReadAllText("$m\disabled\kara_e.luau") -eq 'oyuncunun ayarı')
        # Hazırlanan model
        foreach ($f in 'rpf\appdata0.rpf', 'rpf\pack\q\q.rpf', 'rpf\data\ttdb\peds\ttdb_peds_0_3.ttpf') { [IO.File]::WriteAllText((Join-Path $m $f), 'x') }
        [IO.File]::WriteAllText((Get-HeroMark $m), (Get-HeroStamp $kit $g))
        $ready = Test-HeroReady $kit $m $g; [IO.File]::WriteAllText("$g\appdata0.rpf", 'oyun güncellendi')
        & $T 'kahraman: oyun güncellenince model yeniden hazırlanır' ($ready -and -not (Test-HeroReady $kit $m $g))
        $alone = Test-HeroLoaderShared $m; [IO.File]::WriteAllText("$m\vicerpf\mods.json", '{"mods":[{"name":"kara_e"},{"name":"araba"}]}'); $two = Test-HeroLoaderShared $m
        Remove-Item "$m\vicerpf\mods.json"; [IO.File]::WriteAllText("$m\rpf\update.rpf", 'x')
        & $T 'kahraman: yükleyiciyi başkası da kullanıyor mu' (-not $alone -and $two -and (Test-HeroLoaderShared $m))
        [void](Enable-Hero $kit $m); Disable-Hero $kit $m
        & $T 'kahraman: başkasının kullandığı yükleyici kalır' (Test-Path -LiteralPath "$m\vicerpf_mods.dll")
        Remove-Item "$kit\kahraman.tarif"; $s = Get-HeroState $kit $m $g
        & $T 'kahraman: eksik parça söylenir' (-not $s.Kit -and (Get-HeroLines $s $false $g $true).Warn -match 'kahraman\.tarif')
        $on = [pscustomobject]@{ Kit = $true; Missing = @(); On = $true; Half = $false; Old = $false; Ready = $true; Warn = '' }
        & $T 'kahraman: durum sözleri' ((Get-HeroLines $on $false 'x' $true).Note -match '^Açık' -and (Get-HeroLines $on $false 'x' $false).Warn -match 'Modları yükle' -and (Get-HeroLines $on $true 'x' $true).Note -match '^Hazırlanıyor')
        & $T 'kahraman: hata sözleri' ((Get-HeroError "HATA: error: the game's model is another one than the recipe was made for") -match '1\.0\.2\.1' -and (Get-HeroError "x`r`nHATA: garip") -eq 'garip')
    } finally { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
}
