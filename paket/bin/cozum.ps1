# PANDIK launcher: "Logları analiz et ve ayarla". Son oyunun logunu okur, bilinen sorunları rakamlarıyla bulur ve
# her biri için çözecek ayarı önerir; launcher her öneriyi oyuncuya tek tek sorar, onaylanırsa uygular.
# launcher.ps1 tarafından dot-source edilir. UTF-8 BOM'lu (Türkçe metinler).
#
# Bir bulgu: Id, Level (warn / err / info), Title, Why (sade Türkçe, logdaki rakamlarla), Changes. Bir değişiklik:
#   @{ Kind = 'opt'; Key; Value }      options.ini
#   @{ Kind = 'f10'; Key; Value }      data\7952987A\settings.ini (oyundaki F10)
#   @{ Kind = 'off'; Path }            bin içindeki bir dosyanın adı .kapali yapılır (silinmez)
# Değişikliği olmayan bulgu yalnızca bilgidir.

$script:Inv = [Globalization.CultureInfo]::InvariantCulture

# Eşit aralıklarla gelen uzun kareler (0,15 sn ve üstü). $Frames: her birinin başladığı an, saniye. Motorun kuralıyla aynı (rhythm.rs): art arda
# 8 aralığın en az 6'sı ortancasından en çok %12 sapar. Dönen: aralık (sn) ve bu kurala uyan yer sayısı; ritim yoksa $null.
function Get-Rhythm([double[]]$Frames) {
    $found = @()
    for ($i = 8; $i -lt $Frames.Count; $i++) {
        $g = @(for ($k = $i - 7; $k -le $i; $k++) { $Frames[$k] - $Frames[$k - 1] }); $s = @($g | Sort-Object); $mid = [double]$s[4]
        if ($mid -lt 0.8 -or $mid -gt 12) { continue }
        if (@($g | Where-Object { [math]::Abs($_ / $mid - 1) -le 0.12 }).Count -ge 6) { $found += $mid }
    }
    if (-not $found.Count) { return $null }
    $s = @($found | Sort-Object)
    return [pscustomobject]@{ Every = [double]$s[[int][math]::Floor($s.Count / 2)]; Places = $found.Count }
}

# Son oyunun logundan sayılar. Dünyaya giriş: ilk shader takılması ya da 3000'den fazla çizimli ilk FPS satırı.
function Get-LogMetrics([string]$Text) {
    $m = [ordered]@{
        Entry = $null; WorldSec = 0.0; Stalls = 0; StallMs = 0.0; Hitches = 0; BigHitches = 0; Fps = @(); FpsMedian = 0.0
        Floor1Phys = $null; Kept = $null; Int8 = $false; Mfg = $false; Generator = ''; Multiplier = 0
        Disk112 = $false; NrUs = $null; NrOn = $false; NrInterrupted = $false; Lines = 0; Sys = @(); DeviceSec = 0.0; Rhythm = $null; RhythmSaid = $false; RhythmLooks = 0; RhythmBy = @{}
    }
    if (-not $Text) { return [pscustomobject]$m }
    $lines = $Text -split "`r?`n"
    $m.Lines = $lines.Count
    $last = $null; $devFrom = $null; $long = New-Object 'Collections.Generic.List[double]'
    $tsRe = [regex]'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?)Z'
    foreach ($ln in $lines) {
        $tm = $tsRe.Match($ln)
        if ($tm.Success) { try { $last = [datetime]::Parse($tm.Groups[1].Value, $script:Inv) } catch { } }
        if ($null -eq $m.Entry -and $last) {
            if ($ln -match 'stall on draw/dispatch') { $m.Entry = $last }
            elseif ($ln -match 'larp_gpu::host: [\d.]+ fps.*?, (\d+) draws/frame' -and [int]$Matches[1] -gt 3000) { $m.Entry = $last }
        }
        # Ekran kartı sürücüsünün açılması: iki satırın arasında yalnız sürücü çalışır.
        if (-not $m.DeviceSec) {
            if ($ln -match 'NVIDIA driver profile') { $devFrom = $last }
            elseif ($devFrom -and $last -and $ln -match 'selected hardware adapter') { $m.DeviceSec = ($last - $devFrom).TotalSeconds; $devFrom = $null }
        }
        if ($ln -match 'memory floor reached.*tier=1 .*avail_phys_mb=(\d+)' -and $null -eq $m.Floor1Phys) { $m.Floor1Phys = [int]$Matches[1] }
        if ($ln -match 'startup queue drained.*kept_preloaded=(\d+)') { $m.Kept = [int]$Matches[1] }
        if ($ln -match 'DLSS INT8: DLL loaded') { $m.Int8 = $true }
        if ($ln -match 'MFG Unlocker: (external )?DLL loaded') { $m.Mfg = $true }
        if ($ln -match 'DLSS frame generation: on, (\d) generated') { $m.Generator = 'dlss'; $m.Multiplier = 1 + [int]$Matches[1] }
        if ($ln -match 'XeSS frame generation: [\d.]+ presents a second' -and $m.Generator -ne 'dlss') { $m.Generator = 'xess' }
        if ($ln -match 'os error 112') { $m.Disk112 = $true }
        if ($ln -match 'hitch rhythm: the long frames come evenly') { $m.RhythmSaid = $true }
        if ($ln -match 'hitch rhythm: this ran inside .*?module=(.+?) seen=(\d+) looks=(\d+)') { $m.RhythmBy[$Matches[1].Trim('"')] = [int]$Matches[2]; $m.RhythmLooks = [int]$Matches[3] }
        if ($ln -match 'hitch rhythm: no mod ran inside .*?looks=(\d+)') { $m.RhythmLooks = [int]$Matches[1] }
        if ($ln -match 'DLSS neural rendering: the first frame was evaluated') { $m.NrOn = $true }
        if ($ln -match 'DLSS neural rendering: GPU timing .*gpu_eval_us=([\d.]+)') { $m.NrUs = [double]::Parse($Matches[1], $script:Inv) }
        if ($ln -match 'Previous NR session was interrupted') { $m.NrInterrupted = $true }
        if ($ln -match 'system: PC state' -and $ln -match 'free_ram_mb=(\d+) game_ram_mb=(\d+) game_page_faults=(\d+) pc_cpu=(\d+) game_cpu=(\d+) busiest=(.*?) busiest_cpu=(\d+) biggest=(.*?) biggest_ram_mb=(\d+)') {
            $m.Sys += [pscustomobject]@{ Free = [int]$Matches[1]; Game = [int]$Matches[2]; Faults = [long]$Matches[3]; Pc = [int]$Matches[4]; GameCpu = [int]$Matches[5]
                Busiest = $Matches[6].Trim(); BusiestCpu = [int]$Matches[7]; Biggest = $Matches[8].Trim(); BiggestMb = [int]$Matches[9]; InWorld = [bool]$m.Entry }
        }
        if ($null -eq $m.Entry) { continue }
        if ($ln -match 'stall on draw/dispatch ms=(\d+)') { $m.Stalls++; $m.StallMs += [double]$Matches[1] }
        if ($ln -match 'hitch: frame interval exceeded threshold dt_ms=([\d.]+)') {
            $d = [double]::Parse($Matches[1], $script:Inv)
            if ($d -gt 100) { $m.Hitches++ }
            if ($d -gt 500) { $m.BigHitches++ }
            if ($d -ge 150 -and $last) { $long.Add($last.TimeOfDay.TotalSeconds + 86400 * ($last.Date - $m.Entry.Date).Days - $d / 1000) }
        }
        if ($ln -match 'larp_gpu::host: ([\d.]+) fps, ') { $m.Fps += [double]::Parse($Matches[1], $script:Inv) }
    }
    if ($m.Entry -and $last) { $m.WorldSec = [math]::Max(0, ($last - $m.Entry).TotalSeconds) }
    $m.Rhythm = Get-Rhythm $long.ToArray()
    if ($m.Fps.Count) { $s = @($m.Fps | Sort-Object); $m.FpsMedian = $s[[int][math]::Floor($s.Count / 2)] }
    return [pscustomobject]$m
}

# Son oyunun logu: launcher'dan açılınca logs\play.log; launch.ps1 elle açılınca motorun satırları play.log.err'de.
function Read-PlayLogs([string]$Root) {
    $read = { param($p) try { $fs = [IO.File]::Open($p, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite); try { (New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8)).ReadToEnd() } finally { $fs.Close() } } catch { '' } }
    $log = Join-Path $Root 'logs\play.log'; $err = $log + '.err'
    $t = if (Test-Path -LiteralPath $log) { & $read $log } else { '' }
    if ((Test-Path -LiteralPath $err) -and (-not (Test-Path -LiteralPath $log) -or (Get-Item -LiteralPath $err).LastWriteTime -ge (Get-Item -LiteralPath $log).LastWriteTime.AddMinutes(-2))) { $t += "`n" + (& $read $err) }
    return [regex]::Replace($t, '\x1b\[[0-9;]*m', '')
}

# Sayıların tek satırlık özeti (diyaloğun başı).
function Format-LogSummary($M) {
    if (-not $M.Lines) { return 'Henüz log yok: oyunu bir kez launcher''dan açıp oyna, sonra tekrar bas.' }
    if (-not $M.Entry) { return 'Son oyunda dünyaya girilmemiş (menüde kapanmış): oyunun içinde biraz oynayıp kapat, sonra tekrar bas.' }
    $min = $M.WorldSec / 60
    return ("Son oyun: dünyada {0:0.#} dakika, FPS ortanca {1:0.#}, 0,1 saniyeyi aşan takılma {2}, shader takılması {3} (toplam {4:0.#} sn)." -f $min, $M.FpsMedian, $M.Hitches, $M.Stalls, ($M.StallMs / 1000))
}

# Bulgular, en önemliden. $Opt: options.ini değerleri; $F10: settings.ini değerleri; $Sys: sistem analizi (olabilir $null); $Text: log.
function Get-LogFindings([string]$Bin, $M, [hashtable]$Opt, [hashtable]$F10, $Sys, [string]$Text) {
    $out = New-Object System.Collections.ArrayList
    $add = { param($id, $lv, $t, $w, $ch) [void]$out.Add([pscustomobject]@{ Id = $id; Level = $lv; Title = $t; Why = $w; Changes = @($ch) }) }
    $o = { param($k) [string]$Opt[$k] }
    $perMin = if ($M.WorldSec -ge 30) { $M.Hitches / ($M.WorldSec / 60) } else { 0 }
    $ramGB = if ($Sys -and $Sys.Ram) { [double]$Sys.Ram.TotalGB } else { 0 }

    # 0. Ekran kartı sürücüsü geç açıldı (iyi bir açılışta 1-6 sn): NVIDIA'nın kendi shader önbelleği şişmiş.
    if ($M.DeviceSec -ge 20) {
        $dx = 0.0; $dxDir = Join-Path $env:LOCALAPPDATA 'NVIDIA\DXCache'; $moved = ''
        # Klasör bir bağlantıyla başka diske taşınmış olabilir (HDD'deyse okuma dakikalar sürer).
        try { $li = Get-Item -LiteralPath $dxDir -ErrorAction Stop; if ($li.LinkType) { $moved = " Klasör şu an bir bağlantıyla {0} yoluna yönlendirilmiş; orası HDD ise okuma çok uzun sürer." -f (@($li.Target)[0]) } } catch { }
        try { $dx = [double](Get-ChildItem -LiteralPath $dxDir -File -ErrorAction Stop | Measure-Object Length -Sum).Sum / 1GB } catch { }
        $size = if ($dx -ge 1) { " (şu an {0:0.#} GB)" -f $dx } else { '' }
        & $add 'dxcache' 'warn' 'Ekran kartı sürücüsü çok geç açıldı' ("Oyun açılırken NVIDIA sürücüsü {0:0} saniye bekletti (normali birkaç saniye). Sürücü büyük ihtimalle kendi shader önbelleğini{1} baştan sona okudu; bu sırada RAM doluyor ve motor daha az boş RAM ile başlıyor.{2} Çözüm: oyun kapalıyken %LOCALAPPDATA%\NVIDIA\DXCache klasörünün içini boşalt. Sürücü onu yeniden oluşturur; sonraki ilk açılışta shader'lar bir kez yeniden hazırlanabilir. (Bu otomatik yapılmaz.)" -f $M.DeviceSec, $size, $moved) @()
    }
    # 0b. Eşit aralıklarla gelen takılma: biri oyunun iş parçacığında düzenli bir iş yapıyor. Motor birkaçına bakıp kimin çalıştığını yazar.
    if ($M.Rhythm -and ($M.Rhythm.Places -ge 5 -or $M.RhythmSaid)) {
        $run = if (Get-Command Get-ModRun -ErrorAction SilentlyContinue) { Get-ModRun $Text } else { @{} }
        $mods = @($run.Keys | Where-Object { $run[$_] -in 'yes', 'host' } | Sort-Object)
        $dir = if ($Bin) { Join-Path $Bin 'mods' } else { '' }
        $half = [math]::Max(2, [math]::Ceiling($M.RhythmLooks / 2))
        # (ViceHook ötekileri çalıştıran moddur: her birinin altında görünür, tek başına suçlanmaz.)
        $by = @($M.RhythmBy.Keys | Where-Object { $M.RhythmBy[$_] -ge $half -and $_ -ine 'ViceHook.dll' -and $mods -contains [IO.Path]::GetFileNameWithoutExtension($_).ToLowerInvariant() } | Sort-Object { -$M.RhythmBy[$_] })
        $why = "Son oyunda her {0:0.0} saniyede bir, saat gibi düzenli gelen uzun takılmalar var. Rastgele takılmanın çok sebebi olur; böyle düzenli olanı, oyunun içinde belli aralıkla iş yapan bir şey yapar ve bu çoğu zaman bir moddur." -f $M.Rhythm.Every
        $ch = @()
        if ($by.Count) {
            $why += " Motor bu takılmaların {0} tanesine o anda baktı; {1} tanesinde oyunun içinde {2} çalışıyordu. Çözüm: bu modu kapatıp tekrar oyna; takılma geçmezse Mod dosyaları sayfasından geri aç." -f $M.RhythmLooks, $M.RhythmBy[$by[0]], $by[0]
            $f = if ($dir) { Join-Path $dir $by[0] } else { '' }
            if ($f -and (Test-Path -LiteralPath $f)) { $ch += @{ Kind = 'off'; Path = $f } }
        } elseif ($mods.Count) {
            $why += " Yüklü modlar: {0}. Hangisi olduğu bu logdan belli değil. Mod dosyaları sayfasında 'Modları yükle' anahtarını kapatıp bir kez oyna: takılma geçerse modları birer birer geri aç." -f ($mods -join ', ')
        } else { $why += " Bu oyunda yüklü mod yoktu; Logları topla ile zip'i gönder ki sebebine bakılsın." }
        & $add 'ritim' 'warn' ("Her {0:0.0} saniyede bir takılma" -f $M.Rhythm.Every) $why $ch
    }
    # 1. Boş RAM azken dünyada çizilen pipeline'lar önceden hazırlanmadı: oyun içinde shader takılması.
    if ($null -ne $M.Floor1Phys -and (& $o 'drawn_preload_low_ram') -ne '1' -and ($M.Stalls -ge 15 -or ($null -ne $M.Kept -and $M.Kept -lt 1000))) {
        $why = "Oyun açılırken sadece {0} MB boş RAM vardı. Motor, dünyada çizilecek pipeline'ları önceden hazırlamak için en az 2048 MB boş RAM istiyor; şart tutmayınca bu adımı atladı" -f $M.Floor1Phys
        if ($null -ne $M.Kept) { $why += (" (hazırlanan: {0})" -f $M.Kept) }
        $why += (". O pipeline'lar oyun içinde ilk görüldükleri anda yapıldı: {0} shader takılması, toplam {1:0.#} saniye. Çözüm: 'RAM azken de oyun içi takılmayı önle' ayarı. Bellek aynı kadar kullanılır, sadece önceden." -f $M.Stalls, ($M.StallMs / 1000))
        & $add 'lowram' 'warn' 'RAM az olduğu için oyun içinde shader takılması' $why @(@{ Kind = 'opt'; Key = 'drawn_preload_low_ram'; Value = '1' })
    }
    # 1b. Aynı sorun ama ayar zaten açık (logdaki oyun ayar açılmadan önce oynanmış olabilir).
    if ($M.Stalls -ge 15 -and (& $o 'drawn_preload_low_ram') -eq '1' -and $null -ne $M.Floor1Phys -and ($null -eq $M.Kept -or $M.Kept -lt 1000)) {
        & $add 'lowram-on' 'info' 'Shader takılmasının ayarı zaten açık' ("Logdaki oyunda {0} shader takılması var ama 'RAM azken de oyun içi takılmayı önle' ayarı şu an açık. Bu oyun büyük ihtimalle ayar açılmadan önce oynandı: bir oyun daha oynayıp tekrar bak." -f $M.Stalls) @()
    }
    # 2. Ekran kartı belleği doluyor (8-10 GB kart): 8 GB VRAM paketi ve boştaki tamponları bırak.
    $vram = [regex]::Matches($Text, "the card's own in use (\d+) MB of a budget of (\d+) MB")
    if ($vram.Count -ge 5) {
        $full = @($vram | Where-Object { [double]$_.Groups[1].Value -ge 0.93 * [double]$_.Groups[2].Value }).Count
        $budget = [int]$vram[$vram.Count - 1].Groups[2].Value
        if ($full -ge [math]::Max(3, [int]($vram.Count / 4)) -and $budget -le 10500) {
            $ch = @()
            if ((& $o 'vram_pack') -ne '1') { $ch += @{ Kind = 'opt'; Key = 'vram_pack'; Value = '1' } }
            if ((& $o 'trim_list_buffers') -ne '1') { $ch += @{ Kind = 'opt'; Key = 'trim_list_buffers'; Value = '1' } }
            if ((& $o 'grow_counts_copies') -ne '1') { $ch += @{ Kind = 'opt'; Key = 'grow_counts_copies'; Value = '1' } }
            if ($ch.Count) {
                & $add 'vram' 'warn' 'Ekran kartı belleği doluyor' ("Son oyunda ekran kartı belleği ({0} MB) ölçümlerin {1}/{2}'inde %93'ün üstündeydi. Dolunca dokular inip çıkar ve oyun takılır. Çözüm: 8 GB VRAM paketi, boştaki çizim tamponlarını bırak ve doku belleği taşmasını önle ayarları." -f $budget, $full, $vram.Count) $ch
            }
        }
    }
    # 3. DLSS INT8 ya da MFG Unlocker ile kare üretimi ve shader dışı çok takılma: XeSS 3x dene.
    if (($M.Int8 -or $M.Mfg) -and $M.WorldSec -ge 60 -and $M.Stalls -lt 15 -and $perMin -ge 15) {
        $what = if ($M.Int8) { 'DLSS INT8' } else { 'MFG Unlocker' }
        $ch = @()
        if ((& $o 'dlss_int8') -eq '1') { $ch += @{ Kind = 'opt'; Key = 'dlss_int8'; Value = '0' } }
        if ((& $o 'mfg_unlocker') -eq '1') { $ch += @{ Kind = 'opt'; Key = 'mfg_unlocker'; Value = '0' } }
        $ch += @{ Kind = 'f10'; Key = 'frame_generator'; Value = 'xess' }
        if ([string]$F10['frame_generation'] -notin '2x', '3x', '4x') { $ch += @{ Kind = 'f10'; Key = 'frame_generation'; Value = '3x' } }
        & $add 'fg' 'warn' ("{0} ile kare üretimi takılıyor" -f $what) ("Son oyunda dakikada {0:0} kez 0,1 saniyeyi aşan takılma oldu; shader takılması değil. RTX 20/30 kartlarda DLSS kare üretimi {1} ile yazılımla taklit ediliyor ve kare süreleri dalgalanıyor. Çözüm: XeSS kare üretimi (her kartta çalışır, ek dosya gerekmez). RTX 3060 ölçümü: XeSS 3x ile ekranda 54-56 FPS, takılmasız." -f $perMin, $what) $ch
    }
    # 4. FrameWarp eklentisi (Uplift'in yanında gelir): her pipeline'ı çok yavaşlatıyor.
    if ($Bin -and (Test-Path -LiteralPath $Bin)) {
        $fw = @(Get-ChildItem -LiteralPath $Bin -File -Filter '*.addon64' -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'FrameWarp' })
        if ($fw.Count) {
            $ch = @($fw | ForEach-Object { @{ Kind = 'off'; Path = $_.FullName } })
            & $add 'framewarp' 'err' 'FrameWarp eklentisi açık' ("bin klasöründe {0} var. Bu ReShade eklentisi her shader'ın hazırlanmasını yaklaşık 100 kat yavaşlatıyor; bir ölçümde oyun 2 FPS'e düştü. DLSS 5 Uplift onsuz da çalışır. Çözüm: dosyanın adı .kapali yapılır (silinmez)." -f (($fw | ForEach-Object Name) -join ', ')) $ch
        }
    }
    # 5. Yerleşik DLSS 5 çok ağır: model boyutunu küçült.
    if ((& $o 'neural_rendering') -eq '1' -and $null -ne $M.NrUs) {
        $sc = 1.0; [void][double]::TryParse((& $o 'neural_rendering_scale'), [Globalization.NumberStyles]::Float, $script:Inv, [ref]$sc)
        $ms = $M.NrUs / 1000
        $to = if ($ms -ge 25 -and $sc -ge 0.75) { '0.5' } elseif ($ms -ge 15 -and $sc -ge 0.5 -and $sc -lt 0.75) { '0.25' } else { '' }
        if ($to) {
            & $add 'nr' 'warn' 'Yerleşik DLSS 5 ekran kartını çok yoruyor' ("DLSS 5 her karede {0:0} ms ekran kartı süresi harcıyor (model boyutu %{1:0}). Bu, FPS'in büyük kısmını yiyor. Çözüm: model boyutunu %{2:0}'ye indir; görüntü biraz yumuşar, FPS belirgin artar (RTX 3060: %100'de 39 ms, %50'de 12 ms)." -f $ms, ($sc * 100), ([double]::Parse($to, $script:Inv) * 100)) @(@{ Kind = 'opt'; Key = 'neural_rendering_scale'; Value = $to })
        }
    }
    # 5b. RAM'i az bilgisayarda oyun dosyaları Windows'un önbelleğinden okununca oyunun belleği diske gider: uzun donmalar.
    if ($ramGB -gt 0 -and $ramGB -lt 24 -and $M.WorldSec -ge 60 -and $M.BigHitches -ge 2 -and (& $o 'direct_reads') -ne '1') {
        & $add 'dosyaoku' 'warn' 'Oyun dosyaları RAM''i dolduruyor' ("Son oyunda yarım saniyeyi aşan {0} donma var ve bilgisayarda {1:0} GB RAM var. Oyun gezerken diskten sürekli okur; bu dosyalar RAM'i doldurunca Windows oyunun kendi belleğini diske atar ve oyun onu beklerken donar. Çözüm: 'Oyun dosyalarını RAM'i doldurmadan oku' ayarı. Görüntü değişmez." -f $M.BigHitches, $ramGB) @(@{ Kind = 'opt'; Key = 'direct_reads'; Value = '1' })
    }
    # 6. RAM az ve hafıza tasarrufu kapalı (16-24 GB).
    if ($null -ne $M.Floor1Phys -and $M.Floor1Phys -lt 1500 -and $ramGB -gt 0 -and $ramGB -le 24.5 -and (& $o 'memory_saver') -ne '1') {
        & $add 'memsaver' 'warn' 'RAM sıkışıyor' ("Bilgisayarda {0:0} GB RAM var ve oyun açılırken boş RAM {1} MB'a inmişti. Çözüm: 'Hafıza tasarrufu': ekran kartının sistem RAM'inde tuttuğu boştaki kopyalar daha erken bırakılır." -f $ramGB, $M.Floor1Phys) @(@{ Kind = 'opt'; Key = 'memory_saver'; Value = '1' })
    }
    # 6b. Sistem gözcüsü (LARP_SYSTEM_LOG): dünyadayken RAM ya da başka bir programın işlemci kullanımı.
    $world = @($M.Sys | Where-Object { $_.InWorld })
    if ($world.Count -ge 3 -and $perMin -ge 15) {
        $low = @($world | Where-Object { $_.Free -lt 700 })
        $busy = @($world | Where-Object { $_.Pc -ge 90 -and $_.BusiestCpu -ge 15 })
        if ($low.Count -ge [math]::Max(2, [int]($world.Count / 3))) {
            $minFree = ($world | Measure-Object Free -Minimum).Minimum
            $big = @($world | Group-Object Biggest | Sort-Object Count -Descending)[0].Name
            $ch = @(); if ((& $o 'ram_protect') -ne '1') { $ch += @{ Kind = 'opt'; Key = 'ram_protect'; Value = '1' } }
            & $add 'ramsys' 'warn' 'Oyun sırasında RAM doldu' ("Dünyadayken boş RAM {0} MB'a kadar indi (ölçümlerin {1}/{2}'inde 700 MB'ın altında); oyun en çok bunu beklerken takıldı. O sırada RAM'i en çok kullanan program: {3}. Çözüm (deneysel): 'Oyunun RAM'ini koru': RAM sıkışınca Windows önce arka plandaki programların belleğini diske atar." -f $minFree, $low.Count, $world.Count, $big) $ch
        } elseif ($busy.Count -ge [math]::Max(2, [int]($world.Count / 3))) {
            $top = @($busy | Group-Object Busiest | Sort-Object Count -Descending)[0]
            $pct = [int](($top.Group | Measure-Object BusiestCpu -Average).Average)
            $ch = @(); if ((& $o 'above_normal_priority') -ne '1') { $ch += @{ Kind = 'opt'; Key = 'above_normal_priority'; Value = '1' } }
            & $add 'cpusys' 'warn' 'Oyun sırasında işlemci doluydu' ("Dünyadayken işlemci %90'ın üstündeydi ve '{0}' işlemcinin ortalama %{1}'ini kullanıyordu; oyun işlemci beklerken takıldı. {2}" -f $top.Name, $pct, $(if ($ch.Count) { "Çözüm: oyunu 'normalin üstü' öncelikte başlatmak." } else { "Oyun zaten normalin üstü öncelikte çalışıyor." })) $ch
        }
    }
    # 7. Disk doldu: kaydedilemeyen çeviri ve pipeline'lar her açılışta baştan yapılır.
    if ($M.Disk112) {
        & $add 'disk' 'err' 'Önbellek diski doldu' 'Son oyunda motor shader önbelleğine yazamadı ("Diskte yeterli yer yok"). Kaydedilemeyenler her açılışta baştan hazırlanır; açılış uzar, oyun içinde takılma olur. Çözüm: önbellek diskinde en az 10 GB boş yer aç ya da Paket ayarlarından önbelleği boş bir SSD''ye taşı. (Bu otomatik yapılamaz.)' @()
    }
    # 8. DLSS 5 güvenlik kilidi.
    if ($M.NrInterrupted) {
        & $add 'nrlock' 'info' 'DLSS 5 bu açılışta kapalı kaldı' 'Bir önceki oyun DLSS 5 açıkken kapanmadan bitmiş (çökme ya da zorla kapatma). Ekran kartı kilitlenmesin diye DLSS 5 bir kereliğine kapalı açıldı. Bir sonraki açılışta normal çalışır; tekrar ederse DLSS 5''i kapat.' @()
    }
    return $out.ToArray()
}

# Bir değişikliğin oyuncuya gösterilecek hali.
function Format-LogChange($C) {
    switch ($C.Kind) {
        'opt' { return ("options.ini: {0} = {1}" -f $C.Key, $C.Value) }
        'f10' { return ("Oyun ayarı (F10): {0} = {1}" -f $C.Key, $C.Value) }
        'off' { return ("{0} -> {0}.kapali" -f (Split-Path $C.Path -Leaf)) }
    }
    return ''
}
