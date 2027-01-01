# PANDİK Native: bu bilgisayara göre hazır ayarlar. Yalnız hesap yapar, pencere bilmez; launcher-native.ps1 kullanır.
# (Get-GpuTraits, Get-GpuPower: launcher.ps1. Get-NativeShared: native.ps1. Get-Levels: grafik.ps1.)
#
# Bir gerçek karenin süresi, 2026-12-27 ve 28'de Native ile ölçülen oturumlardan (RTX 3060 12 GB, Ryzen 5 5500, Series X, 2560x1440 çıkış):
#     1280x720 çizim 44,2 ms   1488x832 çizim 39,5 - 50,5 ms   1712x960 çizim 43,2 ms   2560x1440 çizim 55,3 ms   2x kare üretimi +6,5 ms
# Küçük çizimlerde kart her karede 3 - 11 ms boş bekliyor: orada sınır işlemcidir, daha küçük çizmek FPS getirmez.
# Ekran kartının işi:  30,6 + 0,65 x çıkış (milyon piksel) + 6 x çizilen (milyon piksel),  kartın gücüne bölünür.
# İşlemcinin işi:      42 ms, işlemcinin gücüne bölünür.   Kareyi ikisinden uzunu belirler; üretilen kare 1,8 x çıkış ekler.
# Başka parçalarda bu bir hesaptır. Oyuncunun kendi oturumları olunca tahmin onlarla düzeltilir (Get-NtCorrection).

# İşlemcinin oyunlardaki hızı Ryzen 5 5500'e göre (= 1.0; genel sıralama, yaklaşık).
$script:NtCpuPower = @(
    @('Ryzen.*\b9\d{3}X3D', 2.0), @('Ryzen.*\b7\d{3}X3D', 1.75), @('Ryzen.*\b5\d{3}X3D', 1.4)
    @('Ryzen AI', 1.3), @('Ryzen.*\b9\d{3}', 1.5), @('Ryzen.*\b8\d{3}', 1.25), @('Ryzen.*\b7\d{3}', 1.4), @('Ryzen.*\b5[6-9]\d{2}', 1.12), @('Ryzen.*\b5\d{3}', 1.0), @('Ryzen.*\b4\d{3}', 0.8), @('Ryzen.*\b3\d{3}', 0.85), @('Ryzen', 0.7)
    @('Core.*Ultra', 1.4), @('i[3579]-1[34][1-5]\d{2}', 1.25), @('i[3579]-1[34]\d{3}', 1.5), @('i[3579]-12\d{3}', 1.25), @('i[3579]-11\d{3}', 1.0), @('i[3579]-10\d{3}', 0.9), @('i[3579]-[89]\d{3}', 0.85), @('i[3579]-[2-7]\d{3}', 0.65)
)
function Get-CpuPower([string]$Name, [int]$Threads) {
    $p = 1.0
    foreach ($r in $script:NtCpuPower) { if ($Name -match $r[0]) { $p = [double]$r[1]; break } }
    # Dizüstü işlemciler aynı adla daha yavaş çalışır.
    if ($Name -match '\d(H|HS|HX|HK|U|P)\b') { $p *= 0.85 }
    if ($Threads -gt 0 -and $Threads -le 4) { $p *= 0.6 } elseif ($Threads -gt 0 -and $Threads -le 8) { $p *= 0.85 }
    return $p
}

# En büyük ekran. (İki kartlı dizüstünde görüntü öbür karttan çıkar: ana kartın satırı boş olur.)
function Get-NtScreen($Sys) {
    $best = @{ W = 0; H = 0; Hz = 0 }
    if ($Sys) {
        foreach ($g in @($Sys.Gpus)) {
            if ([string]$g.Mode -match '^(\d{3,5})x(\d{3,5}) @ (\d*)' -and [int]$Matches[1] * [int]$Matches[2] -gt $best.W * $best.H) { $best = @{ W = [int]$Matches[1]; H = [int]$Matches[2]; Hz = [int]('0' + $Matches[3]) } }
        }
    }
    return $best
}

$script:NtModes = [ordered]@{ 'native' = 1.0; 'ultra quality' = 0.77; 'quality' = 0.6667; 'balanced' = 0.58; 'performance' = 0.5; 'ultra performance' = 0.3333 }
$script:NtModeNames = @{ 'native' = 'tam boy'; 'ultra quality' = 'ultra kalite'; 'quality' = 'kalite'; 'balanced' = 'dengeli'; 'performance' = 'performans'; 'ultra performance' = 'ultra performans' }

# Bir karenin süresi (ms) ve parçaları. $OutMp: çıkış, milyon piksel.
function Get-NtFrame([double]$OutMp, [string]$Mode, [bool]$Fg, [double]$Card, [double]$Cpu) {
    $s = [double]$script:NtModes[$Mode]
    $c = (30.6 + 0.65 * $OutMp + 6.0 * $OutMp * $s * $s) / $Card
    $p = 42.0 / $Cpu
    $g = $(if ($Fg) { 1.8 * $OutMp / $Card } else { 0.0 })
    return [pscustomobject]@{ Card = $c; Cpu = $p; Made = $g; Ms = ([math]::Max($c, $p) + $g) }
}

# Oyuncunun kendi oturumları hesaptan ne kadar uzak: çarpan ve kaç oturumdan çıktığı.
function Get-NtCorrection($Rows, [double]$Card, [double]$Cpu) {
    $all = @()
    foreach ($r in @($Rows | Select-Object -Last 6)) {
        if (-not $r -or [string]$r.resolution -notmatch '^(\d+)x(\d+)$') { continue }
        $mp = [double]$Matches[1] * [double]$Matches[2] / 1e6; $num = 0.0; $min = 0.0; $n = 0
        $inv = [Globalization.CultureInfo]::InvariantCulture; $any = [Globalization.NumberStyles]::Float
        if (-not [double]::TryParse([string]$r.fps_p50, $any, $inv, [ref]$num) -or $num -lt 3) { continue }
        [void][double]::TryParse([string]$r.minutes, $any, $inv, [ref]$min); [void][int]::TryParse([string]$r.samples, [ref]$n)
        if ($min -lt 5 -or $n -lt 30 -or -not $script:NtModes.Contains([string]$r.mode) -or [string]$r.upscaler -eq 'off') { continue }
        $all += (1000.0 / $num) / (Get-NtFrame $mp ([string]$r.mode) ([string]$r.frame_generation -match '^[234]x$') $Card $Cpu).Ms
    }
    if (-not $all.Count) { return [pscustomobject]@{ By = 1.0; Of = 0 } }
    $s = @($all | Sort-Object); $m = $s[[int][math]::Floor(($s.Count - 1) / 2)]
    return [pscustomobject]@{ By = [math]::Min(1.8, [math]::Max(0.6, $m)); Of = $s.Count }
}

# Bilgisayardan okunanlar, hesapta kullanıldıkları hâlleriyle.
function Get-NtFacts($Sys, $Traits, $Opt, [string]$Resolution, $Rows) {
    $vram = [double]$Traits.VramGB; $name = [string]$Traits.Name
    $cpu = $(if ($Sys -and $Sys.Cpu) { $Sys.Cpu } else { $null })
    $threads = $(if ($cpu) { [int]$cpu.Threads } else { 12 })
    $f = @{
        Card = $name; Vram = $vram; CardPower = (Get-GpuPower $name $vram); Nvidia = [bool]$Traits.Nvidia; Rtx = [bool]$Traits.Rtx; Rtx40 = [bool]$Traits.Rtx40
        Rtx30 = ($name -match 'RTX\s*30\d{2}'); Rtx2030 = ($name -match 'RTX\s*[23]0\d{2}'); Arc = ($name -match 'Intel.*Arc')
        Cpu = $(if ($cpu) { [string]$cpu.Name } else { '' }); Threads = $threads; CpuPower = (Get-CpuPower $(if ($cpu) { [string]$cpu.Name } else { '' }) $threads)
        Ram = $(if ($Sys -and $Sys.Ram) { [double]$Sys.Ram.TotalGB } else { 16.0 })
        GameDisk = $(if ($Sys -and $Sys.GameDrive) { [string]$Sys.GameDrive.Kind } else { '' }); GameLetter = $(if ($Sys -and $Sys.GameDrive) { [string]$Sys.GameDrive.Letter } else { '' })
        CacheDisk = $(if ($Sys -and $Sys.CacheDrive) { [string]$Sys.CacheDrive.Kind } else { '' }); CacheFree = $(if ($Sys -and $Sys.CacheDrive -and $null -ne $Sys.CacheDrive.FreeGB) { [double]$Sys.CacheDrive.FreeGB } else { -1.0 })
        Screen = (Get-NtScreen $Sys); Kept = [string]$Opt['dstorageCacheGb']; Wide = ''
        Int8 = (Test-Path -LiteralPath (Get-NativeShared 'dlss-int8\dlssg_sm86.dll')); Streamline = (Test-Path -LiteralPath (Get-NativeShared 'streamline\sl.interposer.dll'))
    }
    $f.Mfg = $f.Rtx2030 -and $f.Streamline -and [string]$Opt['useMfgUnlocker'] -eq '1' -and ([string]$Opt['mfgUnlocker'] -or (Test-Path -LiteralPath (Get-NativeShared 'mfg\MFGUnlocker.dll')))
    # Geniş ekran modu açıksa oyuncunun kendi çözünürlüğü durur.
    if ([string]$Opt['ultrawide'] -eq '1' -and $Resolution -match '^(\d+)x(\d+)$' -and [double]$Matches[1] / [double]$Matches[2] -gt 1.9) { $f.Wide = $Resolution }
    $k = Get-NtCorrection $Rows $f.CardPower $f.CpuPower
    $f.By = $k.By; $f.Sessions = $k.Of
    return $f
}

# Ekrana göre çıkışlar, büyükten küçüğe: boyut, adı, Series X ve Series S ile tam boy ve büyütmeli çizimin istediği kart belleği (GB).
function Get-NtOutputs($F) {
    if ($F.Wide) { $n = $F.Wide -split 'x'; return @(@{ Out = $F.Wide; Mp = [double]$n[0] * [double]$n[1] / 1e6; Name = $F.Wide; Full = 11.5; Up = 9.5 }) }
    $ten = ($F.Screen.H -gt 0 -and $F.Screen.W / $F.Screen.H -lt 1.7)
    $all = @(
        @{ Out = '3840x2160'; Mp = 8.294; Name = '4K'; Full = 15.5; Up = 11.5 }
        @{ Out = $(if ($ten) { '2560x1600' } else { '2560x1440' }); Mp = $(if ($ten) { 4.096 } else { 3.686 }); Name = '1440p'; Full = 11.5; Up = 7.5 }
        @{ Out = $(if ($ten) { '1920x1200' } else { '1920x1080' }); Mp = $(if ($ten) { 2.304 } else { 2.074 }); Name = '1080p'; Full = 7.5; Up = 0.0 }
    )
    # 1080p ekranda 1440p çıkış da denenir: ekrana sığdırılınca kenarlar daha temiz durur.
    if ($F.Screen.H -ge 2000) { return $all }
    return @($all[1], $all[2])
}

# Görüntü boyu. $Want: auto (dengeli), smooth (en akıcı), picture (en iyi görüntü), response (en az gecikme).
function Get-NtPicture($F, [string]$Want) {
    $fgAble = $Want -in 'auto', 'smooth'
    $tries = @()
    foreach ($o in (Get-NtOutputs $F)) {
        foreach ($m in 'native', 'quality', 'balanced', 'performance') {
            # Performans kipi yalnız 4K çıkışta temiz durur; altında dengeli son basamaktır.
            if ($m -eq 'performance' -and $o.Mp -lt 8 -and $F.CardPower -ge 0.6) { continue }
            if ($F.Vram -gt 0 -and $F.Vram -lt $(if ($m -eq 'native') { $o.Full } else { $o.Up })) { continue }
            $plain = Get-NtFrame $o.Mp $m $false $F.CardPower $F.CpuPower
            # 55 gerçek FPS'yi geçen bilgisayara ara kare gerekmez.
            $fg = $fgAble -and (1000.0 / ($plain.Ms * $F.By)) -lt 55
            $t = Get-NtFrame $o.Mp $m $fg $F.CardPower $F.CpuPower
            $tries += [pscustomobject]@{ Out = $o.Out; Name = $o.Name; Mp = $o.Mp; Mode = $m; Fg = $fg; Ms = $t.Ms * $F.By; Fps = 1000.0 / ($t.Ms * $F.By); CardBound = ($t.Card -gt $t.Cpu * 1.02) }
        }
    }
    $pick = $null
    switch ($Want) {
        # Önce ekranın kendi boyunda 30 gerçek FPS; olmazsa 18'in altına inmeyen en büyük görüntü.
        'auto' {
            $pick = $tries | Where-Object { $_.Out -eq $tries[0].Out -and $_.Mode -in 'native', 'quality' -and $_.Fps -ge 30 } | Select-Object -First 1
            if (-not $pick) { $pick = $tries | Where-Object { $_.Fps -ge 18 } | Select-Object -First 1 }
        }
        'picture' { $pick = $tries | Where-Object { $_.Mode -in 'native', 'quality' -and $_.Fps -ge 17 } | Select-Object -First 1 }
    }
    # En akıcı ve en az gecikme, bir de hedefine yetişemeyen bilgisayar: en kısa kareye %3 yakın olanların en büyüğü. İşlemcinin
    # sınırladığı yerde daha da küçültmek boşuna bulanıklaştırır.
    if (-not $pick) { $least = ($tries | Measure-Object Ms -Minimum).Minimum; $pick = $tries | Where-Object { $_.Ms -le $least * 1.03 } | Select-Object -First 1 }
    return $pick
}

# Bir hazır ayar: başlatma ayarları (Opt), F10 ayarları (F10), nedenler ve tahmin.
function Get-NtPlan($F, [string]$Want) {
    $x = ($F.Vram -ge 9.5 -and $F.CardPower -ge 0.6); $low = ($F.Vram -gt 0 -and $F.Vram -le 6.5)
    $on = { param($c) if ($c) { '1' } else { '0' } }
    $p = Get-NtPicture $F $Want
    $ssd = ($F.GameDisk -eq 'SSD')
    # Kare üreten: RTX 40/50 kendi DLSS'i; RTX 30 INT8 paketiyle; RTX 20/30 MFG Unlocker ile; öbürleri FSR.
    $int8 = $F.Rtx2030 -and $F.Int8
    $gen = $(if ($F.Streamline -and ($F.Rtx40 -or ($F.Rtx30 -and $F.Int8) -or $F.Mfg)) { 'dlss' } else { 'fsr' })
    $opt = [ordered]@{
        console = $(if ($x) { 'series-x' } else { 'series-s' })
        dlssInt8 = $(if ($int8) { 'auto-precision' } else { 'off' })
        streamBudget = ''; cardBudget = ''; keptMipsMb = ''
        directReads = (& $on ($ssd -and $F.Ram -lt 24)); cardReserve = (& $on ($F.Vram -ge 3 -and $F.Vram -le 12.5))
        textureKeep = '1'; finerTextures = (& $on ($F.Vram -ge 9.5)); driveTextures = (& $on $ssd); worldLoader = (& $on ($F.Threads -le 12)); aniso16 = (& $on (-not $low))
        cpuProfile = 'auto'; abovePriority = (& $on ($F.Threads -le 12))
    }
    # Yer varsa gidilen yol önceden netleşir ve sahne geç gelmez. (Az yerde oyuncunun kendi seçimi durur.)
    if (Test-NativeRoomy $F.Vram $F.Ram) { foreach ($k in 'texturesAround', 'worldLoader', 'softArrival', 'smoothLoading') { $opt[$k] = '1' } }
    if ($F.Rtx30 -and $F.Int8) { $opt['useMfgUnlocker'] = '0' }
    # Açılmış dokuların diskteki yeri: motor kendiliğinden yalnız 40 GB'tan fazla boş yer varken tutar. Daha azında sınırlı bir pay; oyuncunun yazdığı durur.
    $share = 0
    if ($F.Kept -eq '' -and $F.CacheDisk -eq 'SSD' -and $F.CacheFree -ge 16 -and $F.CacheFree -lt 48) { $share = [int][math]::Min(16, [math]::Floor(($F.CacheFree - 6) * 0.6)); $opt['dstorageCacheGb'] = "$share" }

    $f10 = [ordered]@{ resolution = $p.Out; upscaler = $(if ($F.Rtx) { 'dlss' } elseif ($F.Arc) { 'xess' } else { 'fsr' }); upscaler_mode = $p.Mode; upscaler_sharpening = 'default'
        frame_generation = $(if ($p.Fg) { '2x' } else { 'off' }); frame_generator = $gen; reflex = $(if ($Want -eq 'response' -and $F.Nvidia) { 'boost' } else { 'on' })
        frame_warp = 'off'; neural_rendering = 'off'; ray_reconstruction = 'off'; motion_blur = 'off'; mip_bias = $(if ($low) { 'off' } else { 'stable' })
        dlss_preset = $(if ($F.Rtx -and -not $F.Rtx40) { 'k' } else { 'default' }) }
    # Kalite: konsolun kendi değerleri; güçlü kartta Yüksek; en akıcıda Orta, küçük kartta Düşük.
    $level = ''
    if ($Want -eq 'smooth') { $level = $(if ($F.CardPower -lt 0.8 -or $low) { 'low' } else { 'medium' }) }
    elseif ($Want -in 'auto', 'picture' -and $F.Vram -ge 11 -and $F.CardPower -ge 2.0 -and $p.Fps * 0.85 -ge $(if ($Want -eq 'auto') { 30 } else { 24 })) { $level = 'high' }
    $values = @(Get-Levels | Where-Object { [string]$_.id -eq $level }) | Select-Object -First 1
    foreach ($k in (Get-LevelKeys)) { $f10[$k] = $(if ($values) { [string]$values.values.$k } else { 'default' }) }
    if (-not $values) {
        if ($x -and $F.Vram -ge 11) { $f10['texture_quality'] = 'high'; $f10['decal_quality'] = 'high'; foreach ($k in 'ped_max_texture_quality', 'ped_prop_max_texture_quality', 'vehicle_max_texture_quality') { $f10[$k] = 'ultra' } }
        elseif ($low) { $f10['texture_detail'] = '1 level down' }
    }
    if ($level -eq 'high') { $p.Fps *= 0.85 }

    $why = New-Object System.Collections.ArrayList
    $size = "$($p.Name) $($script:NtModeNames[$p.Mode])"
    [void]$why.Add(("{0}{1}: {2} ayarları{3}." -f $(if ($F.Card) { $F.Card } else { 'Ekran kartı tanınmadı' }), $(if ($F.Vram) { ', {0:N0} GB' -f $F.Vram } else { '' }), $(if ($x) { 'Series X' } else { 'Series S' }), $(if ($x) { '' } elseif ($F.Vram -and $F.Vram -lt 9.5) { '; Series X''in dokuları bu belleğe sığmaz' } else { '' })))
    [void]$why.Add($(if ($p.CardBound) { "Bu boyda sınır ekran kartı." } else { "Bu boyda sınır işlemci ($($F.Cpu -replace '\s+\d+-Core Processor|\(R\)|\(TM\)|\s+CPU.*$', '')): daha küçük çizmek FPS getirmez, yalnız bulanıklaştırır." }))
    [void]$why.Add(("Disk ve bellek: oyun {0}, {1:N0} GB RAM{2}." -f $(switch ($F.GameDisk) { 'SSD' { "SSD'de" } 'HDD' { "sabit diskte" } default { 'diski bilinmiyor' } }), $F.Ram, $(if ($opt['directReads'] -eq '1') { '; oyun dosyaları Windows önbelleğini doldurmadan okunur' } else { '' })))
    return [pscustomobject]@{ Want = $Want; Opt = $opt; F10 = $f10; Fps = [int][math]::Round($p.Fps); Fg = [bool]$p.Fg; Size = $size; Level = $level; Pick = $p; Reasons = $why.ToArray() }
}

function Get-NtFpsText($Plan) {
    if ($Plan.Fg) { return ('yaklaşık {0} gerçek FPS, ekranda {1}' -f $Plan.Fps, (2 * $Plan.Fps)) }
    return ('yaklaşık {0} FPS' -f $Plan.Fps)
}

# Oyuncunun bilmesi gerekenler: ayarla düzelmeyen şeyler.
function Get-NtNotes($F) {
    $n = @()
    if ($F.GameDisk -eq 'HDD') { $n += "Oyun sabit diskte ($($F.GameLetter):). Geç gelen dokuların ve takılmaların en büyük nedeni budur; SSD'ye taşımak her ayardan çok fark eder." }
    if ($F.Ram -lt 15) { $n += ('RAM {0:N0} GB: oyun 16 GB ister, takılma beklenir.' -f $F.Ram) }
    if ($F.CacheDisk -eq 'HDD') { $n += 'Shader klasörü sabit diskte: SSD''ye almak açılışı hızlandırır (Ayarlar > Başlatma > PANDİK).' }
    if ($F.CacheFree -ge 0 -and $F.CacheFree -lt 6) { $n += ('Shader klasörünün diskinde yalnız {0:N0} GB yer kaldı.' -f $F.CacheFree) }
    return $n
}

# Launcher'ın kartları.
function Get-NtOwnPresets($F) {
    $about = [ordered]@{
        auto = @('Önerilen', 'Akıcılığı bozmadan sığan en iyi görüntü. Nereden başlayacağını bilmiyorsan bu.')
        picture = @('En iyi görüntü', 'Kare üretimi yok, her kare oyunun kendi çizdiği. Durağan ve temiz; hızlı sürüşte daha az akıcı.')
        smooth = @('En akıcı', 'Kareleri en çok bu verir: 2x kare üretimi, gölge ve ışık bir kademe sade.')
        response = @('En az gecikme', 'Tuşa basınca en çabuk karşılık: kare üretimi yok, Reflex en yüksekte.')
    }
    foreach ($id in $about.Keys) {
        $p = Get-NtPlan $F $id; $a = $about[$id]
        $detail = "$($a[1]) $($p.Size), $(Get-NtFpsText $p). $($p.Reasons -join ' ')"
        [pscustomobject]@{ Id = $id; Title = $a[0]; Desc = $a[1]; Line = "$($p.Size)  ·  $(Get-NtFpsText $p)"; Detail = $detail; F10 = $p.F10; Opt = $p.Opt; Plan = $p }
    }
}
