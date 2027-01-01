# PANDIK - GTA VI baslatici (Windows PowerShell 5.1 + WPF). made by WERFESR
#
# Paketin bin\ klasorunde durur; paket klasoru = bunun ustu. WERFESR-LAUNCHER.cmd ile acilir.
#   -SelfTest          pencere acmadan INI okuma/yazma, sema, hazir ayar ve sistem analizini dener.
#   -RenderPng <klasor> pencereyi gostermeden her sekmeyi PNG'ye cizer.
#   -PackageRoot <yol> paket klasorunu elle ver (test icin).
# Dosya UTF-8 BOM'lu kaydedilir: Turkce harfler (c g i o s u) PowerShell 5.1'de dogru okunur.
param(
    [switch]$SelfTest,
    [string]$RenderPng,
    [string]$PackageRoot,
    [switch]$AsLibrary   # yalnız işlevler ve görünüm: launcher-native.ps1 böyle yükler
)
$ErrorActionPreference = 'Stop'
$script:LauncherVersion = '3.4'

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

if (-not $PackageRoot) { $PackageRoot = Split-Path -Parent $PSScriptRoot }
$script:Root = [IO.Path]::GetFullPath($PackageRoot).TrimEnd('\')
$script:BinDir = Join-Path $script:Root 'bin'
$script:F10Path = Join-Path $script:Root 'data\7952987A\settings.ini'
$script:CtlPath = Join-Path $script:Root 'data\7952987A\controls.ini'
# Oyundaki F10'un baslangic ayarlari (yeni gorunum): data\7952987A\menu_style.ini, `anahtar = deger`.
$script:MsPath = Join-Path $script:Root 'data\7952987A\menu_style.ini'
$script:OptPath = Join-Path $script:Root 'options.ini'
# options.ini pakette gelmez (zip üstüne açılınca ayarlar ezilmesin): yoksa options.varsayilan.ini'den oluşur.
$script:OptDefaultPath = Join-Path $script:Root 'options.varsayilan.ini'
$script:LogPath = Join-Path ([IO.Path]::GetTempPath()) 'werfesr-launcher.log'
$script:Inv = [Globalization.CultureInfo]::InvariantCulture
$script:Tr = [Globalization.CultureInfo]::GetCultureInfo('tr-TR')
# Oturumlar, oynama süresi ve FPS tahmini: bin\oturum.ps1 (launch.ps1 ile ortak).
$script:HasSessions = $false
$script:History = @()
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'oturum.ps1')) { . (Join-Path $PSScriptRoot 'oturum.ps1'); $script:HasSessions = $true }
# Çalışma dosyaları sayfası (MFG Unlocker, DLSS 5, Streamline): bin\calisma.ps1.
$script:HasRuntimes = $false
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'calisma.ps1')) { . (Join-Path $PSScriptRoot 'calisma.ps1'); $script:HasRuntimes = $true }
# Sürümler sayfası ve güncelleme bildirimi (GitHub: WERFESR/PANDIK-WERFESR-SHADDER): bin\surum.ps1.
$script:HasVersions = $false
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'surum.ps1')) { . (Join-Path $PSScriptRoot 'surum.ps1'); $script:HasVersions = $true }
$script:Releases = @(); $script:PandikUpdate = $null
# PC kurulumu > "Logları analiz et ve ayarla": bin\cozum.ps1.
$script:HasCozum = $false
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'cozum.ps1')) { . (Join-Path $PSScriptRoot 'cozum.ps1'); $script:HasCozum = $true }
# Başarımlar sayfası: bin\basarim.ps1 (kupa listesi, oyunun gönderdiği kayıtlar).
$script:HasTrophies = $false
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'basarim.ps1')) { . (Join-Path $PSScriptRoot 'basarim.ps1'); $script:HasTrophies = $true }
# Modlar sayfası: bin\modlar.ps1 (iki launcher da kullanır; modların kendisi bin\mods'tadır).
$script:HasMods = $false; $script:ModXaml = ''
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'modlar.ps1')) { . (Join-Path $PSScriptRoot 'modlar.ps1'); $script:HasMods = $true }
# Ayar sayfaları ve hazır görüntü seviyeleri: bin\grafik.ps1. Shader analizi ve hazırlama: bin\shader.ps1. (İkisini native launcher da kullanır.)
$script:HasTrainer = $false
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'trainer.ps1')) { . (Join-Path $PSScriptRoot 'trainer.ps1'); $script:HasTrainer = $true }

function Write-Log([string]$Text) {
    try { Add-Content -LiteralPath $script:LogPath -Value ('{0:yyyy-MM-dd HH:mm:ss}  {1}' -f (Get-Date), $Text) -Encoding UTF8 } catch { }
}

# =====================================================================================================
#  INI okuma / yazma (yorumlari ve satir sonunu korur)
# =====================================================================================================
function Read-IniFile([string]$Path) {
    $o = [ordered]@{
        Path = $Path; Lines = (New-Object 'System.Collections.Generic.List[string]')
        Eol = "`r`n"; Bom = $false; FinalEol = $true; Exists = $false
    }
    if (Test-Path -LiteralPath $Path) {
        $bytes = [IO.File]::ReadAllBytes($Path)
        $o.Exists = $true
        $start = 0
        if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) { $o.Bom = $true; $start = 3 }
        $text = [Text.Encoding]::UTF8.GetString($bytes, $start, $bytes.Length - $start)
        if ($text.Contains("`r`n")) { $o.Eol = "`r`n" } elseif ($text.Contains("`n")) { $o.Eol = "`n" }
        $o.FinalEol = ($text.Length -eq 0) -or $text.EndsWith("`n")
        if ($text.Length -gt 0) {
            $parts = [regex]::Split($text, '\r?\n')
            $n = $parts.Count
            if ($text.EndsWith("`n")) { $n-- }
            for ($i = 0; $i -lt $n; $i++) { $o.Lines.Add([string]$parts[$i]) }
        }
    }
    return $o
}

function Write-IniFile($Ini) {
    $text = ($Ini.Lines -join $Ini.Eol)
    if ($Ini.FinalEol -and $Ini.Lines.Count -gt 0) { $text += $Ini.Eol }
    $body = (New-Object Text.UTF8Encoding($false)).GetBytes($text)
    $bytes = $body
    if ($Ini.Bom) { $bytes = [byte[]](0xEF, 0xBB, 0xBF) + $body }
    $dir = Split-Path -Parent $Ini.Path
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { [void](New-Item -ItemType Directory -Path $dir -Force) }
    $tmp = $Ini.Path + '.tmp'
    [IO.File]::WriteAllBytes($tmp, $bytes)
    [IO.File]::Copy($tmp, $Ini.Path, $true)
    Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
}

# Satirlari tarar: her anahtar satiri icin {Index, Section, Key, Value}. Bolumden once = '' bolumu.
function Get-IniEntries($Lines) {
    $sec = ''
    $out = New-Object System.Collections.ArrayList
    for ($i = 0; $i -lt $Lines.Count; $i++) {
        $l = $Lines[$i]
        $t = $l.Trim()
        if ($t -eq '' -or $t.StartsWith(';') -or $t.StartsWith('#')) { continue }
        if ($t -match '^\[(.+)\]$') { $sec = $Matches[1].Trim(); continue }
        $m = [regex]::Match($l, '^\s*([^=\s][^=]*?)\s*=\s*(.*?)\s*$')
        if ($m.Success) {
            [void]$out.Add([pscustomobject]@{ Index = $i; Section = $sec; Key = $m.Groups[1].Value; Value = $m.Groups[2].Value })
        }
    }
    return , $out
}

function Get-IniValue($Ini, [string]$Key, [string]$Section = '', [switch]$AnySection) {
    foreach ($e in (Get-IniEntries $Ini.Lines)) {
        if ($e.Key -ceq $Key -and ($AnySection -or $e.Section -ieq $Section)) { return $e.Value }
    }
    return $null
}

# Anahtarin satiri varsa yalniz degerini degistirir; yoksa bolumun sonuna ekler (bolum yoksa olusturur).
# Dondurur: dosya degisti mi.
function Set-IniValue($Ini, [string]$Key, [string]$Value, [string]$Section = '', [switch]$AnySection) {
    $lines = $Ini.Lines
    $entries = Get-IniEntries $lines
    $hit = $null
    foreach ($e in $entries) {
        if ($e.Key -ceq $Key -and ($AnySection -or $e.Section -ieq $Section)) { $hit = $e; break }
    }
    if ($hit) {
        $m = [regex]::Match($lines[$hit.Index], '^(\s*[^=]*?=\s*)(.*?)(\s*)$')
        $left = $m.Groups[1].Value
        if ($Value -ne '' -and $left -notmatch '\s$') { $left += ' ' }
        $new = $left + $Value
        if ($new -ceq $lines[$hit.Index]) { return $false }
        $lines[$hit.Index] = $new
        return $true
    }
    $newLine = if ($Value -eq '') { "$Key = " } else { "$Key = $Value" }
    # bolumun satir araligi
    $headers = New-Object System.Collections.ArrayList
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].Trim() -match '^\[(.+)\]$') { [void]$headers.Add([pscustomobject]@{ Index = $i; Name = $Matches[1].Trim() }) }
    }
    if ($Section -eq '') {
        if ($headers.Count -eq 0) {
            $last = $lines.Count - 1
            while ($last -ge 0 -and $lines[$last].Trim() -eq '') { $last-- }
            $lines.Insert($last + 1, $newLine)
        } else {
            $lastEntry = -1
            foreach ($e in $entries) { if ($e.Section -eq '') { $lastEntry = $e.Index } }
            if ($lastEntry -ge 0) { $lines.Insert($lastEntry + 1, $newLine) }
            else { $lines.Insert(0, $newLine); $lines.Insert(1, '') }
        }
        return $true
    }
    $h = $null
    foreach ($x in $headers) { if ($x.Name -ieq $Section) { $h = $x; break } }
    if (-not $h) {
        $last = $lines.Count - 1
        while ($last -ge 0 -and $lines[$last].Trim() -eq '') { $last-- }
        $insertAt = $last + 1
        $add = New-Object System.Collections.ArrayList
        if ($lines.Count -gt 0) { [void]$add.Add('') }
        [void]$add.Add("[$Section]")
        [void]$add.Add($newLine)
        $lines.InsertRange($insertAt, [string[]]$add.ToArray())
        return $true
    }
    $lastEntry = -1
    foreach ($e in $entries) { if ($e.Section -ieq $Section) { $lastEntry = $e.Index } }
    if ($lastEntry -ge 0) { $lines.Insert($lastEntry + 1, $newLine) } else { $lines.Insert($h.Index + 1, $newLine) }
    return $true
}

$script:BackedUp = @{}
function Backup-Once([string]$Path) {
    if ((Test-Path -LiteralPath $Path) -and -not $script:BackedUp.ContainsKey($Path)) {
        try { Copy-Item -LiteralPath $Path -Destination ($Path + '.launcher-yedek') -Force } catch { }
        $script:BackedUp[$Path] = $true
    }
}

# =====================================================================================================
#  Sema (GTA6.exe schema)
# =====================================================================================================
function Import-Schema {
    $exe = Join-Path $script:BinDir 'GTA6.exe'
    $cache = Join-Path $script:BinDir 'schema.cache.json'
    $json = $null
    $src = ''
    if (Test-Path -LiteralPath $exe) {
        try {
            $psi = New-Object Diagnostics.ProcessStartInfo
            $psi.FileName = $exe
            $psi.Arguments = 'schema'
            $psi.WorkingDirectory = $script:BinDir
            $psi.UseShellExecute = $false
            $psi.CreateNoWindow = $true
            $psi.RedirectStandardOutput = $true
            $psi.RedirectStandardError = $true
            $psi.StandardOutputEncoding = [Text.Encoding]::UTF8
            $p = [Diagnostics.Process]::Start($psi)
            $outTask = $p.StandardOutput.ReadToEndAsync()
            $errTask = $p.StandardError.ReadToEndAsync()
            if (-not $p.WaitForExit(20000)) { try { $p.Kill() } catch { } }
            else {
                $txt = $outTask.Result
                # the base's engine writes a log line before the JSON: the JSON is the line that starts with '{'.
                $line = if ($txt) { @($txt -split "`r?`n" | Where-Object { $_.TrimStart().StartsWith('{') })[0] } else { $null }
                if ($p.ExitCode -eq 0 -and $line) { $json = $line; $src = 'GTA6.exe schema' }
            }
        } catch { Write-Log "schema calistirilamadi: $($_.Exception.Message)" }
    }
    $obj = $null
    if ($json) {
        try { $obj = $json | ConvertFrom-Json } catch { $obj = $null }
        if ($obj -and $obj.settings) {
            try { [IO.File]::WriteAllText($cache, $json, (New-Object Text.UTF8Encoding($false))) } catch { }
        }
    }
    if (-not ($obj -and $obj.settings) -and (Test-Path -LiteralPath $cache)) {
        try {
            $obj = ([IO.File]::ReadAllText($cache, [Text.Encoding]::UTF8)) | ConvertFrom-Json
            $src = 'bin\schema.cache.json (son basarili okuma)'
        } catch { $obj = $null }
    }
    if (-not ($obj -and $obj.settings)) { return $null }
    $byKey = @{}
    foreach ($s in $obj.settings) { $byKey[[string]$s.key] = $s }
    return [pscustomobject]@{
        Raw = $obj; Source = $src
        Settings = @($obj.settings)
        ByKey = $byKey
        Keyboard = @($obj.controls.controls)
        CtlSettings = @($obj.controls.settings | ForEach-Object { [string]$_ })
        Keys = @($obj.controls.keys | ForEach-Object { [string]$_ })
    }
}

# Tus adlarinin kucuk harf -> semadaki yazilis tablosu (dosyadaki SHIFT / shift'i Shift'e cevirir)
$script:KeyCanon = @{}
function Initialize-KeyCanon {
    $script:KeyCanon = @{}
    foreach ($k in $script:Schema.Keys) { $script:KeyCanon[$k.ToLowerInvariant()] = $k }
}

# Turkce etiket | aciklama (sema Ingilizce; kullaniciya Turkce gosterilir)
$script:SettingText = @{}
@'
resolution|Çözünürlük|Oyunun çıkış (pencere) boyutu. Düşürmek FPS kazandırır; ekranının çözünürlüğünü geçme.
frame_rate|Kare hızı sınırı (oyun içi)|Oyunun hedeflediği saniyedeki kare sayısı. Paket ayarlarındaki kare hızı (options.ini) bunun önüne geçer.
upscaler|Görüntü yükseltici|Görüntüyü düşük çözünürlükte çizip büyütür: NVIDIA DLSS, AMD FSR (destekleyen AMD kartlarda FSR 4, yoksa FSR 3.1) ya da DittoSR (larp.exe yanındaki dittosr klasörü). off = oyunun kendi yöntemi (çıkışın üçte ikisinde çizer).
upscaler_mode|Yükseltici modu|Çizim boyutu: native %100 (yalnız kenar yumuşatma), ultra quality %77, quality %67, balanced %58, performance %50, ultra performance %33. Düşük mod daha çok FPS, daha az netlik verir.
upscaler_sharpening|Yükseltici keskinliği|Yükseltilen görüntünün keskinliği (FSR'nin ya da NVIDIA Image Scaling'in). DittoSR kendi dittosr.ini dosyasındaki sharpness değerini kullanır. Oyunun kendi keskinleştirmesi yükselticiyle birlikte çalışmaz.
frame_generation|Kare üretimi|Oyunun kareleri arasına ara kare üretir (2x - 4x; FSR ve DittoSR bir tane üretir). DLSS, FSR ya da DittoSR yükseltici gerekir. FPS artar, gecikme biraz artabilir.
frame_generator|Kare üretici|Ara kareleri kimin üreteceği: NVIDIA DLSS (RTX 40 ve üstü), AMD FSR, MVFG, ditto ya da katmanın kendi üreticisi (her kartta, 4x'e kadar). Hepsi her yükseltici ile çalışır.
reflex|NVIDIA Reflex|Giriş gecikmesini azaltır (yalnız NVIDIA). boost kartı en yüksek saatte tutar, daha çok güç harcar.
language|Menü dili|Menülerin, performans panelinin ve danışmanın dili (oyunun kendi dili değil; onu "Oyun dili" belirler). Hemen etkili olur.
game_language|Oyun dili|Oyunun kendi dili (metinler, altyazılar). Türkçe, TR yama kuruluyken seçilebilir (Çalışma dosyaları'ndan kurulur); başka dil seçersen yama kendini kapatır. Yeniden başlatınca etkili.
hdr|HDR10 çıkışı|Windows HDR modundaki ekranda görüntüyü HDR10 olarak verir; oyun kendi HDR görüntüsünü çizer. Kapalıyken SDR.
hdr_paper_white|HDR beyaz parlaklığı (nit)|HDR10 çıkışta HUD ve menüler gibi SDR kısımların parlaklığı. Hemen etkili olur.
hdr_peak_nits|HDR en yüksek parlaklık (nit)|Oyuna söylenen ekranın en yüksek parlaklığı; HDR ton eşlemesi buna göre yapılır. Varsayılan, ekranın bildirdiği değer.
fov_third_on_foot|Görüş açısı: üçüncü kişi, yaya|Yürürken karakterin arkasındaki görüşün genişliği (16:9'da yatay derece). Varsayılan oyunun kendi değeri (yaklaşık 79). Yalnız oyun sürümü 1.0.2.1.
fov_third_vehicle|Görüş açısı: üçüncü kişi, araç|Araçtayken arkadan görüşün genişliği (16:9'da yatay derece). Varsayılan oyunun kendi değeri. Yalnız oyun sürümü 1.0.2.1.
fov_first_on_foot|Görüş açısı: birinci kişi, yaya|Birinci kişi görünümünde yürürken görüşün genişliği (yatay derece). Varsayılan oyunun kendi değeri. Yalnız oyun sürümü 1.0.2.1.
fov_first_vehicle|Görüş açısı: birinci kişi, araç|Birinci kişi görünümünde araçta görüşün genişliği (yatay derece). Varsayılan oyunun kendi değeri. Yalnız oyun sürümü 1.0.2.1.
vignette|Vinyet (kenar kararması)|Görüntünün köşe ve kenarlarındaki kararma; nişan alırken ve hızlı giderken de. Kapalı onu kaldırır. Yalnız oyun sürümü 1.0.2.1.
film_grain|Film greni|Deneysel: oyunun görüntüye eklediği kumlanma. Kapalı onu kaldırır; oyunda henüz doğrulanmadı. Yalnız oyun sürümü 1.0.2.1.
lens_flares|Lens parlamaları|Deneysel: parlak ışıkların ve güneşin mercekte bıraktığı parlamalar. Kapalı onları kaldırır; oyunda henüz doğrulanmadı. Yalnız oyun sürümü 1.0.2.1.
weather_fix|Hava durumu düzeltmesi|Deneysel: oyunun takılı kalan havasını düzeltir (süresi geçmiş hava, görevlerin bıraktığı kilitler, hikâye bölümünün mevsimi). Hava yine oyunun kendi takvimiyle yavaş değişir. Yalnız oyun sürümü 1.0.2.1.
hud_placement|HUD yerleşimi|Geniş (ultrawide) çıkışta radarın deneysel yerleşimi: centered ortada, screen edges ekran kenarlarında.
hud_scale|HUD boyutu|Radarın deneysel boyutu (sol altta sabit).
exposure|Pozlama (EV)|Bitmiş görüntünün parlaklığını EV cinsinden anında kaydırır (-2.0 ile +2.0). Oyunu yeniden başlatmadan çalışır.
nvapi_cvv|NVAPI CPU'dan görülebilir VRAM (CVV)|Resizable BAR / genişletilmiş BAR1 (256 MiB üstü) olan NVIDIA kartlarda, D3D12 GPU_UPLOAD yokken (RTX 20 ya da 24H2 öncesi Windows 10/11'deki RTX 30/40/50) kullanılan isteğe bağlı özellik. Varsayılan kapalı; bir sonraki açılışta etkili.
first_person|Birinci kişi görünümü|Karakterin gözünden görünüm, yürürken ve sürerken (F7 de değiştirir). Yalnız oyun sürümü 1.0.2.1.
texture_detail|Doku detayı|Akıtılan dokuları 1-2 seviye düşürür; her seviye yakın dokuların bellek kullanımını yaklaşık dörtte üç azaltır. Ekran kartı belleği dolanlar için.
scaling_mode|Çizim ölçeği (oyunun kendi)|Oyunun kendi çizim boyutu (çıkışın kesri). DLSS/FSR açıkken yükseltici modunun boyutu kullanılır.
taa|Zamansal kenar yumuşatma (TAA)|0 kapalı, 0'dan büyük açık (1 oyunun varsayılanı).
motion_blur|Hareket bulanıklığı|Oyunun hareket bulanıklığı efekti.
motion_blur_limit|Hareket bulanıklığı sınırı|Bulanıklığın en uzun hali (oyunun varsayılanı 16).
motion_blur_scale|Hareket bulanıklığı şiddeti|Bulanıklık uzunluğunun çarpanı (varsayılan 1).
gamma|Gama|Görüntünün gama değeri. Oyunun varsayılanı 15 (gama 2,4).
sync_interval|Eşzamanlama aralığı (VSync)|Bir karenin kaç ekran yenilemesi boyunca gösterileceği; kare hızı sınırı 0 iken kare hızını belirler.
desired_fps|İstenen kare hızı|Oyunun kare hızı sınırının yanında tuttuğu bir değer; kodda okuyan bir yer bulunamadı.
directional_shadow_quality|Güneş gölge kalitesi|Güneşin gölgelerinin kalitesi.
global_illumination_quality|Global aydınlatma kalitesi|Global aydınlatmanın kalitesi.
graphics_quality_preset|Grafik kalite ön ayarı|Oyunun grafik ön ayar numarası; okuyan bir yer bulunamadı.
lighting_quality|Aydınlatma kalitesi|Aydınlatmanın kalitesi.
local_shadow_quality|Yerel gölge kalitesi|Yerel ışıkların gölgelerinin kalitesi.
mirror_quality|Ayna kalitesi|Ayna yansımalarının kalitesi.
particle_quality|Parçacık kalitesi|Parçacık efektlerinin kalitesi.
reflection_quality|Yansıma kalitesi|Yansımaların kalitesi.
subsurface_scatter_quality|Cilt altı ışık saçılımı|Cilt gibi yüzeylerdeki ışık saçılımının kalitesi.
tessellation|Tessellation|Yüzeyleri ayrıntılandırma seviyesi.
texture_quality|Doku kalitesi|Doku kalitesi; okuyan bir yer bulunamadı.
volumetrics_quality|Hacimsel efekt kalitesi|Sis ve ışık hüzmeleri gibi hacimsel efektlerin kalitesi.
water_quality|Su kalitesi|Suyun kalitesi.
async_compute_enabled|Eşzamansız hesaplama|Oyunun eşzamansız hesaplama kuyruğunda iş çalıştırmasına izin verir.
alpha_transmission|İnce yüzeylerden ışık geçişi|Yaprak ve kumaş gibi ince yüzeylerden geçen ışığın kalitesi.
bvh_quality|Işın izleme yapı kalitesi|Işın izleme yapılarının kalitesi.
damage_models_enabled|Hasar modelleri|Araç ve nesnelerin hasar modelleri.
decal_quality|Çıkartma (decal) kalitesi|Yüzeylerdeki iz ve çıkartmaların kalitesi.
decoration_resolution_shift|Dekorasyon doku kaydırması|Dekorasyon dokularının çözünürlüğü; 2'nin kuvveti kadar aşağı kaydırır.
deepsurface_quality|Derin yüzey kalitesi|Kar, çamur, kum gibi şekil değiştiren yüzeylerin kalitesi.
directional_screen_space_shadow_quality|Güneş ekran-uzayı gölgeleri|Güneşin ekran-uzayı gölgelerinin kalitesi.
fur_display_quality|Tüy kalitesi|Tüylerin kalitesi.
grass_lod|Çim detay mesafesi|Çim detayının mesafe ölçeği.
hair_gpu_memory_budget|Saç bellek bütçesi|Saçlar için ekran kartı bellek bütçesi.
hair_simulation_quality|Saç simülasyon kalitesi|Saç simülasyonunun kalitesi.
lod_scale|Objelerin belirme mesafesi|Objelerin ne kadar uzaktan yüklendiği. Gözünün önünde beliriyorlarsa 1.25 ya da 1.5 yap. FPS'i biraz düşürür, biraz daha RAM ve kart belleği ister.
tex_lod_scale_global|Doku mesafesi: tümü|Bütün dokuların detay mesafe ölçeği.
tex_lod_scale_mat_high|Doku mesafesi: yüksek malzeme|Yüksek detaylı malzemelerin doku mesafe ölçeği.
tex_lod_scale_mat_med|Doku mesafesi: orta malzeme|Orta detaylı malzemelerin doku mesafe ölçeği.
tex_lod_scale_mat_low|Doku mesafesi: düşük malzeme|Düşük detaylı malzemelerin doku mesafe ölçeği.
tex_lod_scale_buildings|Doku mesafesi: binalar|Binaların doku mesafe ölçeği.
tex_lod_scale_objects|Doku mesafesi: nesneler|Nesnelerin doku mesafe ölçeği.
tex_lod_scale_hd|Doku mesafesi: HD modeller|Yüksek detaylı modellerin doku mesafe ölçeği.
tex_lod_scale_orphan_hd|Doku mesafesi: tek başına HD|Üst modeli olmayan yüksek detaylı modellerin doku mesafe ölçeği.
tex_lod_scale_lod|Doku mesafesi: uzak modeller|Uzak modellerin doku mesafe ölçeği.
tex_lod_scale_slod1|Doku mesafesi: çok uzak 1|Çok uzak modellerin doku mesafe ölçeği, seviye 1.
tex_lod_scale_slod2|Doku mesafesi: çok uzak 2|Çok uzak modellerin doku mesafe ölçeği, seviye 2.
tex_lod_scale_slod3|Doku mesafesi: çok uzak 3|Çok uzak modellerin doku mesafe ölçeği, seviye 3.
tex_lod_scale_slod4|Doku mesafesi: çok uzak 4|Çok uzak modellerin doku mesafe ölçeği, seviye 4.
small_cull_threshold|Küçük nesneleri gizleme|Ekranda bu boyuttan küçük kalan nesneler çizilmez. 0.5 yaparsan küçük objeler daha uzaktan görünür, büyük değer daha çok FPS verir.
ground_cache|Zemin netliği (önbellek)|Çizilmiş zemin için ekran kartında ayrılan yer. Küçükse oyun yolu ve toprağı bilerek bulanıklaştırır. Büyük, yaklaşık 80 MB daha ister. Dokunmazsan kartına göre seçilir.
max_tex_upgrades_per_frame|Kare başına doku yükseltme|Doku akıtıcısının bir karede yapabileceği en çok doku detay yükseltmesi.
texture_streaming_quality|Doku akıtma kalitesi|Doku akıtmanın kalitesi.
lens_flares_screen_res_div_exponent|Lens parlaması çözünürlüğü|Lens parlamalarının çözünürlüğü; ekranın 2'nin kuvvetine bölümü.
ped_max_texture_quality|İnsan doku sınırı|İnsanlar için en yüksek doku kalitesi.
ped_prop_max_texture_quality|İnsan eşyaları doku sınırı|İnsanların üstündeki eşyalar için en yüksek doku kalitesi.
pom_quality|Paralaks oklüzyon kalitesi|Paralaks oklüzyon haritalamanın kalitesi.
rt_directional_shadows|Işın izlemeli güneş gölgeleri|Güneşin ışın izlemeli gölgeleri.
rt_local_shadows|Işın izlemeli yerel gölgeler|Yerel ışıkların ışın izlemeli gölgeleri.
rt_lod_light_shadows|Işın izlemeli uzak ışıklar|Uzak ışıkların ışın izlemeli gölgeleri.
rt_dynamic_shadows|Işın izlemeli hareketli gölgeler|Hareketli nesnelerin ışın izlemeli gölgeleri.
shadow_alpha_shadow_quality|Yarı saydam gölge kalitesi|Yarı saydam yüzeylerin gölgelerinin kalitesi.
shadow_alpha_tinted_shadows|Renkli yarı saydam gölgeler|Yarı saydam yüzeylerin renkli gölgeleri.
shadow_grass_shadows|Çim gölgeleri|Çim gölgelerinin kalitesi.
shadow_long_shadows|Uzun gölgeler|Uzun gölgeler.
shadow_particle_shadows|Parçacık gölgeleri|Parçacıkların gölgeleri.
shadow_soft_shadows|Yumuşak gölgeler|Yumuşak gölgelerin kalitesi.
sharpen_intensity|Keskinleştirme gücü (gelişmiş)|İleri bölümün ikinci bir keskinleştirme gücü; okuyan bir yer bulunamadı.
ssro_sample_count|Ekran-uzayı örnek sayısı|Ekran-uzayı yansıma ve oklüzyon örnek sayısı.
transfer_queues_enabled|Aktarım kuyrukları|Oyunun aktarım kuyruklarını kullanmasına izin verir.
tree_quality|Ağaç kalitesi|Ağaçların kalitesi.
tree_tessellation_enabled|Ağaç tessellation|Ağaçların ayrıntılandırılması.
imposter_quality|Imposter kalitesi|Uzak nesnelerin düz vekillerinin (imposter) kalitesi.
vehicle_lod_bias|Araç detay kayması|Araçların detay kayması.
vehicle_max_texture_quality|Araç doku sınırı|Araçlar için en yüksek doku kalitesi.
vehicle_hd_count|Yüksek detaylı araç sayısı|Aynı anda yüksek detayda gösterilen araç sayısı.
volumetrics_lighting_quality|Hacimsel aydınlatma kalitesi|Hacimsel efektlerin aydınlatmasının kalitesi.
volumetrics_raymarch_resolution_unclamped|Hacimsel tam çözünürlük|Hacimsel efektlerin ışın yürütmesini sınırsız çözünürlükte yapar.
water_lighting_quality|Su aydınlatma kalitesi|Suyun aydınlatmasının kalitesi.
water_reflection_res_x|Su yansıması genişliği|Su yansımasının genişliği.
water_reflection_res_y|Su yansıması yüksekliği|Su yansımasının yüksekliği.
water_reflection_ssr|Su ekran-uzayı yansıması|Sudaki ekran-uzayı yansımalar.
water_simulation_quality|Su simülasyon kalitesi|Su simülasyonunun kalitesi.
water_surface_wave_sim_quality|Su dalga simülasyonu|Su yüzeyi dalga simülasyonunun kalitesi.
water_tessellation_quality|Su tessellation|Suyun ayrıntılandırılması.
weapon_max_texture_quality|Silah doku sınırı|Silahlar için en yüksek doku kalitesi.
world_height_shadow_quality|Yükseklik haritası gölgeleri|Dünya yükseklik haritası gölgelerinin kalitesi.
map_msaa|Harita çoklu örnekleme|Haritanın çoklu örneklemesi (MSAA).
vrs_enabled|Değişken hızlı gölgeleme (VRS)|Değişken hızlı gölgeleme.
timecycle_quality|Günün saati efekt kalitesi|Günün saatine bağlı efektlerin kalitesi.
display_mode|Pencere modu|Çerçevesiz (borderless): bütün ekranı kaplar, Alt+Tab anında. Pencereli: taşınabilir pencere. Oyunda Alt+Enter ikisi arasında geçer.
upscaler_sharpener|Keskinleştirici|Büyütülen görüntüyü hangi yöntemin keskinleştireceği: RCAS (AMD, motorun seçtiği), NIS (NVIDIA) ya da CAS.
ray_reconstruction|DLSS Ray Reconstruction|Ray tracing gölge ve yansımalarındaki gürültüyü DLSS temizler. Ekran kartını yorar, 8 GB kartlarda açma.
neural_rendering_scale|DLSS 5 model boyutu|Yerleşik DLSS 5 modelinin çalıştığı boyut. Küçüldükçe çok hızlanır: %50 işin yaklaşık dörtte biri.
neural_rendering|DLSS 5 (yerleşik)|DLSS 5 motorun içinden çalışır (MFG ve ReShade olmadan). DLSS büyütme açık olmalı; RTX 20/30/40'ta bin\dlss-nr-compat dosyası gerekir. Deneysel.
frame_warp|Frame Warp (Reflex 2)|Son anda kamerayı kaydırıp gecikmeyi azaltan deneysel NVIDIA özelliği. Varsayılan kapalı.
depth_of_field|Alan derinliği|Arka planı ve uzağı bulanıklaştıran sinema etkisi. Kapatınca uzak her yer net görünür.
first_person_fov|Birinci şahıs görüş açısı|Birinci şahıs kamerada yatay görüş açısı (16:9'da derece). game: oyunun kendi değeri.
aim_vignette|Nişan karartması|Nişan alırken ekran kenarlarının kararması.
dark_edges|Kenar karartması|Görüntünün köşelerinin hafif kararması (lens etkisi).
heat_haze|Sıcak hava dalgalanması|Sıcak yüzeylerin ve egzozun üstündeki titreşim etkisi.
draw_scale|Çizim mesafesi|Nesnelerin ne kadar uzağa kadar ayrıntılı çizileceği. Düşürmek işlemciyi rahatlatır, FPS artar.
crowd_density|Kalabalık yoğunluğu|Sokaklardaki yaya sayısı. Düşürmek işlemciyi rahatlatır (motorun 6 GB ayarı %85).
traffic_density|Trafik yoğunluğu|Yollardaki araç sayısı. Düşürmek işlemciyi rahatlatır (motorun 6 GB ayarı %85).
panel_scale|Panel boyutu|F9 performans panelinin ve F10 menüsünün büyüklüğü.
manual_mip_bias|Doku seviye kayması|Elle eklenen doku seviye kayması (0'ın altı daha keskin, üstü daha bulanık).
'@ -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object {
    $p = $_.Split('|')
    if ($p.Count -ge 3) { $script:SettingText[$p[0]] = @{ Label = $p[1]; About = $p[2] } }
}

# Kontrol etiketleri (sema Ingilizce): anahtar | etiket | aciklama
$script:ControlText = @{}
@'
move_up|İleri yürü / Gaz|Yürürken ileri gider, araçta gaz verir.
move_down|Geri yürü / Fren|Yürürken geri gider, araçta fren ve geri vites.
move_left|Sola / Direksiyon sola|Yürürken sola kayar, araçta sola döner.
move_right|Sağa / Direksiyon sağa|Yürürken sağa kayar, araçta sağa döner.
sprint|Koş / El freni (A)|Xbox A: yürürken koşar, araçta el freni, menülerde onaylar.
jump|Zıpla / Yakın dövüş (X)|Xbox X: yürürken zıplar, tırmanır, yumruk atar; araçta silah değiştirir.
reload|Şarjör / İptal (B)|Xbox B: silahı doldurur, yakın dövüş / iptal, menülerde geri.
enter_vehicle|Araca bin / Kaçır (Y)|Xbox Y: araca biner, aracı kaçırır ya da araçtan iner.
interact|Etkileşim (D-pad Sağ)|Bağlama göre etkileşim; D-pad Sağ'ı da çalıştırır.
weapon_wheel|Silah çarkı (LB)|Sol tampon: basılı tut, silah / eşya çarkı açılır.
cover|Siper / Araçta ateş (RB)|Sağ tampon: yürürken siper alır, araçta ateş eder.
crouch|Eğil / Korna (LS)|Sol çubuğa basma: yürürken eğilir (gizlilik), araçta korna.
look_behind|Arkana bak (RS)|Sağ çubuğa basma: arkaya bakar (fare orta tuşu da RS'yi tetikler).
focus|Odak / Özel (LS+RS)|LS ve RS'ye aynı anda basar (CapsLock, Mouse4, Mouse5 ya da herhangi bir tuş).
menu|Duraklat / Menü (Start)|Duraklatma menüsünü açar.
view|Kamera / Görünüm (Back)|Kamera mesafesini ya da görünüm kipini değiştirir.
dpad_up|D-pad Yukarı (Telefon)|D-pad Yukarı: telefon / menüde yukarı.
dpad_down|D-pad Aşağı|D-pad Aşağı: karakter değiştirir / menüde aşağı.
dpad_left|D-pad Sol|D-pad Sol: bağlam eylemi / menüde sol.
dpad_right|D-pad Sağ|D-pad Sağ: etkileşim / menüde sağ.
shoot_key|Ateş yedeği (RT)|RT için klavye yedeği (sol fare tuşu her zaman ateş eder / gaz verir).
aim_key|Nişan yedeği (LT)|LT için klavye yedeği (sağ fare tuşu her zaman nişan alır / fren yapar).
handbrake|Sürüş el freni (A)|keyboard_driving = 1 iken araç el freni (Otomatik Sürüş için Sinematik Kamerada X'e yol verir).
right_stick_mouse|Fare -> sağ çubuk|LARP_MOUSE_CAMERA=direct iken basılı tut: fareyle 360 derece sağ çubuğu döndürür (mini oyunlar).
walk|Yürü (basılı tut)|Basılı tutarken karakter koşmak yerine yürür. Varsayılan: atanmamış (none).
horn|Korna (araçta)|Araçtayken korna çalar. Varsayılan: atanmamış (none).
radio_wheel|Radyo / araç menüsü (araçta)|Araçtayken radyo istasyonu çarkını ya da araç menüsünü açar. Varsayılan: atanmamış (none).
headlights|Farlar (araçta)|Araçtayken farları açıp kapatır. Varsayılan: atanmamış (none).
left_stick_drag|Bulmaca: sol çubuğu sürükle (basılı)|Sol çubuklu bulmacalarda tuşa basılı tutup fareyi oynat; bırakınca çubuk ortalanır. Klasik PC: Mouse4.
right_stick_drag|Bulmaca: sağ çubuğu sürükle (R simgesi)|Bulmacada R çubuk simgesi çıkınca R ya da Mouse5'e basılı tutup fareyi oynat; bırakınca çubuk ortalanır.
flight_throttle_up|Uçak: gaz / yüksel|Sadece pilot koltuğunda: uçakta gaz, helikopterde yükselme (sağ tetik). Varsayılan: atanmamış (Klasik PC: W, Num+).
flight_throttle_down|Uçak: fren / alçal|Sadece pilot koltuğunda: uçakta fren / geri, helikopterde alçalma (sol tetik). Varsayılan: atanmamış (Klasik PC: S, Num-).
flight_yaw_left|Uçak: sola dön (X)|Sadece pilot koltuğunda: dümen sola. Varsayılan: atanmamış (Klasik PC: A, Num7).
flight_yaw_right|Uçak: sağa dön (B)|Sadece pilot koltuğunda: dümen sağa. Varsayılan: atanmamış (Klasik PC: D, Num9).
flight_pitch_down|Uçak: burun aşağı|Sadece pilot koltuğunda: sol çubuk ileri. Varsayılan: atanmamış (Klasik PC: Num8, I).
flight_pitch_up|Uçak: burun yukarı|Sadece pilot koltuğunda: sol çubuk geri (kalkış / tırmanma). Varsayılan: atanmamış (Klasik PC: Num5, K).
flight_roll_left|Uçak: sola yatış|Sadece pilot koltuğunda: sol çubuk sola. Varsayılan: atanmamış (Klasik PC: Num4, J).
flight_roll_right|Uçak: sağa yatış|Sadece pilot koltuğunda: sol çubuk sağa. Varsayılan: atanmamış (Klasik PC: Num6, L).
flight_fire|Uçak: ateş (RB)|Sadece pilot koltuğunda: uçağın silahlarıyla ateş. Varsayılan: atanmamış (Klasik PC: Space, Num0).
flight_gear|Uçak: iniş takımı (L3)|Sadece pilot koltuğunda: iniş takımını aç/kapa. Varsayılan: atanmamış (Klasik PC: G).
MoveUp|İleri / gaz (sol çubuk yukarı)|Yürürken ileri; KeyboardDriving açıkken araçta gaz.
MoveDown|Geri / fren (sol çubuk aşağı)|Yürürken geri; KeyboardDriving açıkken araçta fren ve geri vites.
MoveLeft|Sola / direksiyon sola|Sol çubuk sola.
MoveRight|Sağa / direksiyon sağa|Sol çubuk sağa.
Sprint|Otomatik koşu (isteğe bağlı)|Yürürken basılı tutunca SprintMode'a göre koşturur. Varsayılan boş: koşu A'da (Shift).
RT|Ateş / sağ tetik (RT)|O basılıyken yarım RT. Araçta gaz.
LT|Nişan / sol tetik (LT)|U basılıyken yarım LT. Araçta fren.
A|Koşu / onay (A)|Xbox A: koşma, hızlı yüzme, menüde onay.
B|Şarjör / geri (B)|Xbox B: şarjör değiştir, menüde geri.
X|Zıplama / yakın dövüş (X)|Xbox X: zıplama, tırmanma, tekneyle zıplama.
Y|Araca bin / in (Y)|Xbox Y.
LB|Silah çarkı (LB)|Xbox sol omuz tuşu.
RB|Siper / araçtan ateş (RB)|Xbox sağ omuz tuşu.
LS|Eğilme / vites (L3)|Sol çubuğa basma.
RS|Arkaya bak (R3)|Sağ çubuğa basma.
Focus|Odak / özel (L3+R3)|İki çubuğa birlikte basma.
Menu|Duraklat / menü (Start)|Oyunun duraklatma menüsü.
View|Kamera / harita (View)|Kamera görünümü; basılı tutunca harita.
DpadUp|Yön tuşu yukarı (telefon)|D-pad yukarı.
DpadDown|Yön tuşu aşağı|D-pad aşağı.
DpadLeft|Yön tuşu sola|D-pad sola.
DpadRight|Yön tuşu sağa / etkileşim|D-pad sağa.
Horn|Korna|Araçta korna.
Handbrake|El freni (A)|Araç sürerken el freni.
AircraftYawLeft|Uçak: sola dön (X)|Sadece pilot koltuğunda: dümen sola.
AircraftYawRight|Uçak: sağa dön (B)|Sadece pilot koltuğunda: dümen sağa.
AircraftPitchForward|Uçak: burun aşağı|Sadece pilot koltuğunda.
AircraftPitchBack|Uçak: burun yukarı|Sadece pilot koltuğunda (kalkış / tırmanma).
AircraftGear|Uçak: iniş takımı (L3)|Sadece pilot koltuğunda.
Headlights|Araç farları|Farları aç / kapa.
QuickThrow|Hızlı fırlatma / patlatma|Bombayı hızlı fırlat ya da patlat.
SwitchShoulder|Omuz değiştir (nişanda)|Nişan alırken kamerayı diğer omza alır.
Dive|Dalış (yüzerken)|Yüzerken suya dal.
VehicleAim|Araçtan nişan|Araç kullanırken camdan nişan al.
RightStickMouse|Fare -> sağ çubuk|Basılı tutunca fare sağ çubuğu çevirir (kilit açma, olta gibi mini oyunlar).
LookUp|Sağ çubuk yukarı (mini oyun)|Tuşla sağ çubuğu yukarı iter; fare yine bakar.
LookDown|Sağ çubuk aşağı (mini oyun)|Tuşla sağ çubuğu aşağı iter.
LookLeft|Sağ çubuk sola (mini oyun)|Tuşla sağ çubuğu sola iter.
LookRight|Sağ çubuk sağa (mini oyun)|Tuşla sağ çubuğu sağa iter.
'@ -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object {
    $p = $_.Split('|')
    if ($p.Count -ge 3) { $script:ControlText[$p[0]] = @{ Label = $p[1]; About = $p[2] } }
}

# larp v1.3.0 ayarlarin bir kismina yeni ad verdi (eski adlar dosyada okunur, yeni adla kaydedilir):
# yeni ad -> eski ad, Turkce metin eski addan bulunur.
$script:RenamedKeys = @{
    'object_detail_distance' = 'lod_scale'
    'texture_distance_all' = 'tex_lod_scale_global'
    'texture_distance_high_mat' = 'tex_lod_scale_mat_high'
    'texture_distance_medium_mat' = 'tex_lod_scale_mat_med'
    'texture_distance_low_mat' = 'tex_lod_scale_mat_low'
    'texture_distance_buildings' = 'tex_lod_scale_buildings'
    'texture_distance_objects' = 'tex_lod_scale_objects'
    'texture_distance_hd_models' = 'tex_lod_scale_hd'
    'texture_distance_lone_hd' = 'tex_lod_scale_orphan_hd'
    'texture_distance_distant' = 'tex_lod_scale_lod'
    'texture_distance_far_1' = 'tex_lod_scale_slod1'
    'texture_distance_far_2' = 'tex_lod_scale_slod2'
    'texture_distance_far_3' = 'tex_lod_scale_slod3'
    'texture_distance_far_4' = 'tex_lod_scale_slod4'
    'texture_upgrades_a_frame' = 'max_tex_upgrades_per_frame'
    'decoration_texture_shift' = 'decoration_resolution_shift'
    'texture_level_bias' = 'manual_mip_bias'
    'people_texture_limit' = 'ped_max_texture_quality'
    'people_props_texture_limit' = 'ped_prop_max_texture_quality'
    'vehicle_texture_limit' = 'vehicle_max_texture_quality'
    'weapon_texture_limit' = 'weapon_max_texture_quality'
}
foreach ($k in @($script:RenamedKeys.Keys)) {
    $old = $script:RenamedKeys[$k]
    if (-not $script:SettingText.ContainsKey($k) -and $script:SettingText.ContainsKey($old)) { $script:SettingText[$k] = $script:SettingText[$old] }
}

function Get-SettingText($Set) {
    if ($Set.PSObject.Properties['label_tr'] -and [string]$Set.label_tr) { return @{ Label = [string]$Set.label_tr; About = [string]$Set.about_tr } }
    $t = $script:SettingText[[string]$Set.key]
    if ($t) { return $t }
    $old = $script:RenamedKeys[[string]$Set.key]
    if ($old -and $script:SettingText[$old]) { return $script:SettingText[$old] }
    return @{ Label = [string]$Set.label; About = [string]$Set.about }
}

# when: now | reset | start: nedeni  ->  (metin, renk anahtari)
function Get-WhenText($Set) {
    $w = [string]$Set.when
    if ($w -eq 'now') { return @{ Text = 'Hemen etkili (oyun açıkken)'; Brush = 'Cyan' } }
    if ($w -eq 'reset') { return @{ Text = 'Görüntü sıfırlanınca etkili (en güvenlisi: oyunu yeniden başlat)'; Brush = 'Orange' } }
    $why = ''
    if ($w -like 'start*') {
        if ([string]$Set.key -eq 'resolution') { $why = ' - pencere ve çizim hedefleri başlangıçta bir kez bu boyutta kurulur' }
        elseif ([string]$Set.key -eq 'game_language') { $why = ' - oyun dilini yalnız başlangıçta okur' }
        else { $why = ' - ' + ($w -replace '^start:\s*', '') }
    }
    return @{ Text = ('Yeniden başlatınca etkili' + $why); Brush = 'Pink' }
}

function Get-ValueGloss([string]$Value) {
    switch -CaseSensitive ($Value) {
        'default' { return 'default (oyunun kendi değeri)' }
        'off' { return 'off (kapalı)' }
        'on' { return 'on (açık)' }
        default { return $Value }
    }
}

function Test-F10Value($Schema, [string]$Key, [string]$Value) {
    $s = $Schema.ByKey[$Key]
    if (-not $s) { return $false }
    if ($Value -ceq 'default') { return $true }
    foreach ($c in $s.choices) { if ([string]$c -ceq $Value) { return $true } }
    return $false
}

# =====================================================================================================
#  Durum: dosyalardan oku
# =====================================================================================================
function Copy-Map($m) { $c = [ordered]@{}; foreach ($k in @($m.Keys)) { $c[$k] = $m[$k] }; return $c }

function Split-Keys([string]$s) {
    if (-not $s) { return @() }
    $out = @()
    foreach ($x in $s.Split(',')) {
        $t = $x.Trim()
        if ($t -eq '' -or $t -ieq 'none') { continue }
        $c = $script:KeyCanon[$t.ToLowerInvariant()]
        $out += $(if ($c) { $c } else { $t })
    }
    return $out
}
function Join-Keys($arr) { return (@($arr) -join ', ') }

$script:OptDefaults = [ordered]@{
    auto_setup = '0'; frame_rate = '60'; stream_budget = 'tier'; mouse_keyboard = '1'; mouse_sensitivity = 'default'
    mouse_invert_y = '0'; tr_patch_update = '1'; werfesr_menu = '1'; cache_dir = 'default'; fullscreen = '1'
    button_prompts = 'auto'; rt_sun_shadow_floor = '1'; range_allocator_fix = '1'; title_watchdog = '1'; mip_bias = 'off'; coop = 'off'; mfg_unlocker = '0'; console = 's'; anisotropy16 = '0'; ray_reconstruction = '0'; fg_low_latency = '0'; fast_inflate = '0'; cold_skip = '0'; short_pipeline_wait = '0'; dlss_preset = 'default'; recording_threads = 'default'; skip_intro = '0'; keep_world_load = '0'; quad_prewarm = '0'; pipeline_frame_wait = '0'; audio_lock = '0'; fast_first_compile = '0'; cvv = '0'; no_tearing = '0'; dxcache_warm = '0'; dlss_int8 = '0'; vram_pack = '0'; copy_slab_reuse = '0'; rt_compact = '0'; visual_fixes = '0'; driver_check = '0'; neural_rendering = '0'; neural_rendering_scale = '0.5'; drawn_preload_low_ram = '0'; ram_protect = '0'; achievements = '0'; detailed_logs = '0'; stability_guards = '0'; ram_v115 = '0'; ram_lean = '0'; ram_prefetch = '0'; window_fence = '0'; hair_snapshot = '0'; gpu_times = '0'; hitch_stacks = '0'; texture_budget = 'tier'; pso_prebind = '0'; recent_pipelines = '0'; fresh_writes = '0'; ssd_heap = '0'; direct_reads = '0'; hand_shaders = '0'; free_copies = '0'; fast_textures = '0'; texture_keep = '0'; textures_around = '0'; finer_textures = '0'; drive_textures = '0'; quick_reads = '1'; world_loader = '0'; soft_arrival = '0'; light_probes = '0'; mods = '1'; crash_catch = '1'; title_guards = '1'; title_heap_high = '0'; water_glass = '0'; cpu_patch = '1'; card_reserve = '0'; known_variants = '0'; direct_writes = '0'; amd_fixes = '0'; sticky_keys_guard = '0'; pipeline_pin = '0'; driver_cache_ssd = '0'; xess_free_base = '0'; memory_saver = '0'; grow_counts_copies = '0'; trim_list_buffers = '0'; fps_cap_keep = '0'; discord = '0'; discord_app_id = ''; inflate_cache = '0'; dstorage_staging = 'default'
    shadder_tier = 'auto'; card_budget = 'tier'; kept_mips_mb = 'tier'; arena_keep_mb = 'tier'; anisotropy = 'tier'; rt_minimize_memory = 'tier'; rt_positions_mb = 'tier'; rt_fast_trace = 'tier'; dstorage_cache_gb = 'default'; fma_split = '1'; hair_tile_shadows = '1'; weather_fix = '1'; lazy_pipelines = '0'; parachute_guard = '1'; async_compute = '1'; perf_overlay_start = '0'; hide_pipeline_banner = '0'; gpu_crash_diag = '0'; above_normal_priority = '1'; vsync = '0'; fg_fps_cap = 'off'; ultrawide = 'auto'
}

function Read-F10Values($Schema) {
    $ini = Read-IniFile $script:F10Path
    $m = [ordered]@{}
    foreach ($s in $Schema.Settings) {
        $v = Get-IniValue $ini ([string]$s.key) '' -AnySection
        $m[[string]$s.key] = if ($null -eq $v -or $v -eq '') { 'default' } else { $v }
    }
    return $m
}

$script:CtlSetDefaults = [ordered]@{ sensitivity = '1.0'; invert_y = '0'; wheel_invert = '0'; vehicle_auto_center = '0'; keyboard_driving = '0' }

function Format-CtlSens([double]$v) { return $v.ToString('0.0##', $script:Inv) }

# WERFESR: motorun kontrolleri bin\bindings.ini'de (sema: controls.file = bindings; F10 > Controls da oraya
# yazar). O zaman Kontroller sekmesi bu dosyayi okur/yazar; ayarlar motorun adlariyla: hassasiyet carpani
# AimSensitivity'ye (1.0 = 0.0015 radyan/sayim), invert_y InvertY'ye. wheel_invert'in karsiligi yok, yazilmaz.
$script:CtlMode = 'controls'
# WERFESR: bu motorun hic okumadigi eski larp anahtarlari (launch.ps1'in yazdigi ortam degiskenleri motorun
# kodunda yok). Motor bindings.ini kullaniyorsa (sema) bu ayarlar launcher'da gosterilmez; options.ini'de durur.
$script:DeadOnEngine = @('skip_intro', 'keep_world_load', 'quad_prewarm', 'pipeline_frame_wait', 'audio_lock', 'fast_first_compile', 'cvv', 'dstorage_staging', 'short_pipeline_wait', 'rt_sun_shadow_floor', 'range_allocator_fix', 'title_watchdog', 'no_tearing')
function Test-DeadOnEngine([string]$Key) { return ($script:CtlMode -eq 'bindings' -and $script:DeadOnEngine -contains $Key) }
$script:BindSetMap = [ordered]@{ sensitivity = 'AimSensitivity'; invert_y = 'InvertY'; vehicle_auto_center = 'VehicleAutoCenter'; keyboard_driving = 'KeyboardDriving' }
$script:AimBase = 0.0015
function Set-CtlMode {
    $c = if ($script:Schema) { $script:Schema.Raw.controls } else { $null }
    if ($c -and ($c.PSObject.Properties.Name -contains 'file') -and [string]$c.file -eq 'bindings') {
        $script:CtlMode = 'bindings'
        $script:CtlPath = Join-Path $script:BinDir 'bindings.ini'
    } else { $script:CtlMode = 'controls' }
}

# controls.ini (paketin kokunde, bolumsuz): `kontrol = TUS1, TUS2` ya da `none`; satir yoksa varsayilan
function Read-ControlValues($Schema) {
    $ini = Read-IniFile $script:CtlPath
    $kb = [ordered]@{}; $set = [ordered]@{}
    foreach ($c in $Schema.Keyboard) {
        $v = Get-IniValue $ini ([string]$c.key) ''
        if ($null -eq $v) { $keys = Split-Keys ([string]$c.default) } else { $keys = Split-Keys $v }
        $kb[[string]$c.key] = Join-Keys $keys
    }
    foreach ($k in $script:CtlSetDefaults.Keys) {
        if ($script:CtlMode -eq 'bindings') {
            $v = $null
            if ($script:BindSetMap.Contains($k)) { $v = Get-IniValue $ini ([string]$script:BindSetMap[$k]) '' }
            if ($k -eq 'sensitivity' -and $v) {
                $d = 0.0
                $v = if ([double]::TryParse($v, [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d) -and $d -gt 0) { Format-CtlSens ([math]::Round($d / $script:AimBase, 3)) } else { $null }
            }
        } else { $v = Get-IniValue $ini $k '' }
        if ($null -eq $v -or $v -eq '') { $v = $script:CtlSetDefaults[$k] }
        if ($k -eq 'vehicle_auto_center') {
            switch ($v.ToLowerInvariant()) { 'on' { $v = '1' } 'true' { $v = '1' } 'off' { $v = '0' } 'false' { $v = '0' } 'auto' { $v = 'auto' } }
        }
        if ($k -eq 'sensitivity') {
            $d = 0.0
            if ([double]::TryParse($v, [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d)) { $v = Format-CtlSens $d }
        }
        $set[$k] = $v
    }
    return @{ Kb = $kb; Set = $set }
}

function Test-CtlSetting([string]$Key, [string]$Value) {
    switch ($Key) {
        'sensitivity' {
            $d = 0.0
            if ($Value -notmatch '^[0-9]+(\.[0-9]+)?$') { return $false }
            if (-not [double]::TryParse($Value, [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d)) { return $false }
            return ($d -ge 0.1 -and $d -le 5.0)
        }
        'vehicle_auto_center' { return $Value -in '0', '1', 'auto' }
        'invert_y' { return $Value -in '0', '1' }
        'wheel_invert' { return $Value -in '0', '1' }
        'keyboard_driving' { return $Value -in '0', '1' }
    }
    return $false
}

$script:MsDefs = @(
    @{ Key = 'perf_overlay'; Label = 'Performans paneli açık başlasın (F9)'; About = 'F9 performans paneli oyun açılırken gösterilir; F9 yine açıp kapatır.'; Default = '0'; Values = @(@('0', 'Kapalı'), @('1', 'Açık')) }
    @{ Key = 'advisor'; Label = 'Açılış önerileri (advisor)'; About = 'Açılışta shader yığını ve RAM hızı gibi kontrolleri yapıp loga ve konsola öneri yazar.'; Default = '1'; Values = @(@('1', 'Açık'), @('0', 'Kapalı')) }
    @{ Key = 'stretch'; Label = 'Görüntüyü pencereye ger'; About = 'Açıkken görüntü pencerenin tamamını doldurur (oran bozulabilir); kapalıyken oran korunur, kenarda siyah bant kalır.'; Default = '0'; Values = @(@('0', 'Kapalı'), @('1', 'Açık')) }
    @{ Key = 'card_budget'; Label = 'Ekran kartı bellek sınırı (VRAM)'; About = 'Programın esas aldığı ekran kartı belleği, sistemin söylediğinden düşükse. VRAM dolup takılıyorsa düşür.'; Default = ''; Values = @(@('', 'Varsayılan'), @('4096', '4096 MB'), @('6144', '6144 MB'), @('8192', '8192 MB'), @('10240', '10240 MB'), @('12288', '12288 MB')) }
    @{ Key = 'ds_triggers'; Label = 'DualSense uyarlanabilir tetikler'; About = 'Oyunun tetik efektlerini ve tetik titreşimini DualSense kola gönderir (sadece DualSense).'; Default = '0'; Values = @(@('0', 'Kapalı'), @('1', 'Açık')) }
)

# menu_style.ini: oyunun yazdigi gibi `anahtar = deger`, siralı; varsayilan deger satir olarak yazilmaz.
function Read-MsFile {
    $m = [ordered]@{}
    if (Test-Path -LiteralPath $script:MsPath) {
        foreach ($line in [IO.File]::ReadAllLines($script:MsPath)) {
            $i = $line.IndexOf('=')
            if ($i -lt 1) { continue }
            $k = $line.Substring(0, $i).Trim(); $v = $line.Substring($i + 1).Trim()
            if ($k -and $v) { $m[$k] = $v }
        }
    }
    return $m
}
function Read-MsValues {
    $file = Read-MsFile
    $m = [ordered]@{}
    foreach ($d in $script:MsDefs) { $m[$d.Key] = if ($file.Contains($d.Key)) { [string]$file[$d.Key] } else { [string]$d.Default } }
    return $m
}
function Save-MenuStyle {
    $st = $script:St
    $changed = @($st.MsCur.Keys | Where-Object { [string]$st.MsCur[$_] -cne [string]$st.MsOrig[$_] })
    if ($changed.Count -eq 0) { return 0 }
    $file = Read-MsFile
    if (Test-Path -LiteralPath $script:MsPath) { Backup-Once $script:MsPath }
    foreach ($k in $changed) {
        $d = $script:MsDefs | Where-Object { $_.Key -ceq $k } | Select-Object -First 1
        $v = [string]$st.MsCur[$k]
        if (-not $d -or -not ($d.Values | Where-Object { $_[0] -ceq $v })) { throw "Geçersiz değer yazılmadı: $k = $v" }
        if ($v -ceq [string]$d.Default -or $v -eq '') { $file.Remove($k) } else { $file[$k] = $v }
    }
    New-Item -ItemType Directory -Force (Split-Path $script:MsPath) | Out-Null
    $text = (@($file.Keys | Sort-Object -CaseSensitive | ForEach-Object { "$_ = $($file[$_])" }) -join "`n")
    if ($text) { $text += "`n" }
    [IO.File]::WriteAllText($script:MsPath, $text, (New-Object Text.UTF8Encoding($false)))
    foreach ($k in $changed) { $st.MsOrig[$k] = $st.MsCur[$k] }
    return $changed.Count
}

function Read-OptValues {
    $ini = Read-IniFile $script:OptPath
    $m = [ordered]@{}
    foreach ($k in $script:OptDefaults.Keys) {
        # Elle yazılmış satır sonu açıklaması değerin parçası değil (launch.ps1 de böyle okur).
        $v = ([string](Get-IniValue $ini $k '') -replace '(^|\s)[;#].*$', '').Trim()
        $m[$k] = if ($v -eq '') { $script:OptDefaults[$k] } else { $v }
    }
    return $m
}

# coop: a port, when one is written, is 1-65535.
function Test-CoopPort([string]$Value) {
    if ($Value -match ':([0-9]{1,5})$' -and $Value -notmatch '^join:[^:]+$') { $p = [int]$Matches[1]; return ($p -ge 1 -and $p -le 65535) }
    return $true
}

# coop as the launcher shows it: mode (off/host/join/echo), address, port.
function Split-Coop([string]$Value) {
    $r = @{ Mode = 'off'; Address = ''; Port = '7777' }
    if ($Value -eq 'echo') { $r.Mode = 'echo' }
    elseif ($Value -match '^host(:([0-9]+))?$') { $r.Mode = 'host'; if ($Matches[2]) { $r.Port = $Matches[2] } }
    elseif ($Value -match '^join:([^:]+)(:([0-9]+))?$') { $r.Mode = 'join'; $r.Address = $Matches[1]; if ($Matches[3]) { $r.Port = $Matches[3] } }
    return $r
}
function Join-Coop([string]$Mode, [string]$Address, [string]$Port) {
    $port = $Port.Trim(); $suffix = if ($port -and $port -ne '7777') { ':' + $port } else { '' }
    switch ($Mode) {
        'host' { return 'host' + $suffix }
        'join' { return 'join:' + $Address.Trim() + $suffix }
        'echo' { return 'echo' }
        default { return 'off' }
    }
}

# Ayarlar > Paket ayarlari > PERFORMANS VE TAKILMA: upstream larp switches the program already reads (launch.ps1 maps
# each key to its LARP_ variable). Built from this table; all off by default.
# Motor: the base launcher's own settings (launch.ps1 maps each to what that launcher gives the
# engine). Grouped as the base's launcher groups them; 'tier' = the base's value for the card's memory.
$script:ShOptDefs = @(
    @{ Sec = 'KADEME' }
    @{ Key = 'shadder_tier'; Title = 'Ekran kartı kademesi'; Text = 'Motorun bellek ve ray tracing değerlerini seçtiği kademe. Otomatik: kartın belleğine göre.'; Values = @(@('auto', 'Otomatik (kartına göre)'), @('6gb_smooth', '6 GB - akıcı'), @('6gb_max_fps', '6 GB - en yüksek FPS'), @('8gb_high', '8-12 GB - yüksek'), @('16gb_ultra', '16 GB+ - ultra')) }
    @{ Sec = 'BELLEK VE AKIŞ' }
    @{ Key = 'texture_budget'; Title = 'Doku bütçesi'; Text = 'Kademe: dokular doku bütçesiyle birlikte kısılır (8-12 GB kademesinde Series X dokuları 1855 yerine 952 MB alır, uzak ve orta mesafe çamurlu kalır). Konsolun değeri: dokular konsoldaki kadar yer alır (Series X 1855, Series S 1029 MB). 10 GB ve üstü kartlar için (LARP_STREAM_TEXTURES).'; Values = @(@('tier', 'Kademe'), @('console', 'Konsolun değeri')) }
    @{ Key = 'card_budget'; Title = 'Kart bellek bütçesi'; Text = 'Programın esas aldığı ekran kartı belleği (--card-budget). 6 GB kademesi 4800 MB; diğerleri sistemin değeri.'; Values = @(@('tier', 'Kademe'), @('default', 'Sistemin değeri'), @('4096', '4096 MB'), @('4700', '4700 MB'), @('4800', '4800 MB'), @('6144', '6144 MB'), @('8192', '8192 MB')) }
    @{ Key = 'kept_mips_mb'; Title = 'Kullanılmayan doku önbelleği'; Text = 'Ekranda olmayan mip dokularına ayrılan bellek (LARP_KEPT_MIPS_MB). Küçükse bellek rahatlar, büyükse dokular geri gelirken daha az yükleme olur.'; Values = @(@('tier', 'Kademe'), @('default', 'Programın kendi'), @('128', '128 MB'), @('256', '256 MB'), @('512', '512 MB')) }
    @{ Key = 'arena_keep_mb'; Title = 'Yükleme alanı tutma'; Text = 'Doku yükleme alanından boşta tutulan bellek (LARP_ARENA_KEEP).'; Values = @(@('tier', 'Kademe (256 MB)'), @('128', '128 MB'), @('256', '256 MB'), @('512', '512 MB')) }
    @{ Key = 'dstorage_cache_gb'; Title = 'Doku önbelleği boyutu (disk)'; Text = 'Açılmış dokuların diskte tutulduğu önbelleğin en büyük boyutu (LARP_DSTORAGE_CACHE_GB).'; Values = @(@('default', 'Programın kendi'), @('16', '16 GB'), @('32', '32 GB'), @('64', '64 GB'), @('128', '128 GB')) }
    @{ Sec = 'DOKU' }
    @{ Key = 'anisotropy'; Title = 'Anizotropik filtre'; Text = 'Eğik açıdan görülen yüzeylerin netliği (LARP_ANISOTROPY). 6 GB kademesi 8x, diğerleri 16x.'; Values = @(@('tier', 'Kademe'), @('1', 'Oyunun kendi'), @('2', '2x'), @('4', '4x'), @('8', '8x'), @('16', '16x')) }
    @{ Sec = 'RAY TRACING' }
    @{ Key = 'rt_minimize_memory'; Title = 'RT belleğini küçült'; Text = 'Ray tracing yapılarını daha az belleğe sığdırır (LARP_RT_MINIMIZE_MEMORY). 6 GB kademesinde açık.'; Values = @(@('tier', 'Kademe'), @('auto', 'Programa bırak'), @('on', 'Açık'), @('off', 'Kapalı')) }
    @{ Key = 'rt_positions_mb'; Title = 'RT konum havuzu'; Text = 'Ray tracing için ayrılan konum belleği (LARP_RT_POSITIONS_MB). 6 GB: 256, 8-12 GB: 384, 16 GB+: 512.'; Values = @(@('tier', 'Kademe'), @('192', '192 MB'), @('256', '256 MB'), @('384', '384 MB'), @('512', '512 MB')) }
    @{ Key = 'rt_fast_trace'; Title = 'Hızlı RT izleme'; Text = 'Ray tracing ışınlarının hızlı yolu (LARP_RT_FAST_TRACE). 16 GB+ kademesinde hepsi.'; Values = @(@('tier', 'Kademe'), @('auto', 'Programa bırak'), @('off', 'Kapalı'), @('all', 'Hepsi')) }
    @{ Sec = 'DÜZELTMELER' }
    @{ Key = 'fma_split'; Title = 'FMA bölme düzeltmesi'; Text = 'Shader''lardaki çarp-topla işlemini bölerek bazı ışık ve gölge bozukluklarını düzeltir (LARP_FMA_SPLIT). Varsayılan: açık.'; Check = $true }
    @{ Key = 'hair_tile_shadows'; Title = 'Saç gölgesi düzeltmesi'; Text = 'Saçların kare kare gölgesini düzeltir (LARP_HAIR_TILE_SHADOWS). Varsayılan: açık.'; Check = $true }
    @{ Key = 'weather_fix'; Title = 'Takılan hava düzeltmesi'; Text = 'Oyunun hep aynı havada kalmasını düzeltir (LARP_WEATHER_FIX). Varsayılan: açık.'; Check = $true }
    @{ Key = 'parachute_guard'; Title = 'Paraşüt çökme koruması'; Text = 'Paraşüt açılırken olan çökmeye karşı koruma. Varsayılan: açık.'; Check = $true }
    @{ Sec = 'PERFORMANS' }
    @{ Key = 'async_compute'; Title = 'Eşzamanlı hesaplama (async compute)'; Text = 'Oyunun hesaplama işlerini ayrı kuyrukta yürütür. Sorun olursa kapat. Varsayılan: açık.'; Check = $true }
    @{ Key = 'lazy_pipelines'; Title = 'Tembel pipeline derleme'; Text = 'Açılıştaki derlemeyi kısaltır, eksikler oyun sırasında yapılır (LARP_LAZY_PIPELINES). Takılma artabilir. Varsayılan: kapalı.'; Check = $true }
    @{ Key = 'above_normal_priority'; Title = 'Oyun yüksek öncelikte çalışsın'; Text = 'Oyunun işlemci önceliği normalin üstünde. Varsayılan: açık.'; Check = $true }
    @{ Key = 'vsync'; Title = 'Dikey senkron (VSync)'; Text = 'Ekran yırtılmasını kesin önler ama gecikme ekler (LARP_VSYNC).'; Check = $true }
    @{ Key = 'fg_fps_cap'; Title = 'Kare üretimi FPS sınırı'; Text = 'Kare üretimiyle ekrana giden FPS''in sınırı (LARP_FG_FPS_CAP).'; Values = @(@('off', 'Sınırsız'), @('60', '60'), @('90', '90'), @('120', '120'), @('144', '144'), @('165', '165')) }
    @{ Sec = 'EKRAN VE TANILAMA' }
    @{ Key = 'ultrawide'; Title = 'Geniş ekran (16:10) yamaları'; Text = 'Otomatik: ekran 16:10 ise açık (LARP_ULTRAWIDE).'; Values = @(@('auto', 'Otomatik'), @('1', 'Açık'), @('0', 'Kapalı')) }
    @{ Key = 'perf_overlay_start'; Title = 'Performans paneli açık başlasın'; Text = 'F9 paneli oyun açılırken gösterilir.'; Check = $true }
    @{ Key = 'hide_pipeline_banner'; Title = 'Derleme yazısını gizle'; Text = 'Üstteki "pipeline derleniyor" yazısı görünmez; derleme yine sürer.'; Check = $true }
    @{ Key = 'gpu_crash_diag'; Title = 'Ekran kartı çökme tanılaması'; Text = 'Ekran kartı çökmelerinde ayrıntılı bilgi toplar (LARP_D3D12_DRED). Biraz yavaşlatır, yalnız çökme araştırırken aç.'; Check = $true }
)

function Initialize-ShOpts {
    $u = $script:UI
    foreach ($d in $script:ShOptDefs) {
        if ($d.Sec) {
            $h = New-Object Windows.Controls.TextBlock; $h.Text = $d.Sec; $h.Style = $script:Win.FindResource('Sec'); $h.Margin = '0,18,0,4'
            [void]$u.ShOpts.Children.Add($h); continue
        }
        if ($d.Check) {
            $cb = New-Object Windows.Controls.CheckBox
            $cb.Content = $d.Title; $cb.Tag = $d.Key; $cb.Margin = '0,10,0,0'
            $cb.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt ([string]$snd.Tag) $(if ($snd.IsChecked) { '1' } else { '0' }) } })
            [void]$u.ShOpts.Children.Add($cb)
        } else {
            $t = New-Object Windows.Controls.TextBlock; $t.Text = $d.Title; $t.FontWeight = 'SemiBold'; $t.Margin = '0,12,0,0'
            [void]$u.ShOpts.Children.Add($t)
            $cmb = New-Object Windows.Controls.ComboBox; $cmb.Tag = $d.Key; $cmb.Width = 300; $cmb.HorizontalAlignment = 'Left'; $cmb.Margin = '0,6,0,0'
            foreach ($v in $d.Values) { $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $v[1]; $i.Tag = $v[0]; [void]$cmb.Items.Add($i) }
            $cmb.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
                Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt ([string]$snd.Tag) ([string]$sel.Tag) } } })
            [void]$u.ShOpts.Children.Add($cmb)
        }
        $tb = New-Object Windows.Controls.TextBlock
        $tb.Text = $d.Text; $tb.TextWrapping = 'Wrap'; $tb.Margin = $(if ($d.Check) { '34,4,0,0' } else { '0,4,0,0' })
        $tb.Style = $script:Win.FindResource('Dim')
        [void]$u.ShOpts.Children.Add($tb)
    }
    if ($script:St -and $script:St.OptCur) {
        $was = $script:Loading; $script:Loading = $true
        try { Sync-ShOpts $script:St.OptCur } finally { $script:Loading = $was }
    }
}

function Sync-ShOpts($o) {
    foreach ($c in $script:UI.ShOpts.Children) {
        if ($c -is [Windows.Controls.CheckBox]) { $c.IsChecked = ($o[[string]$c.Tag] -eq '1') }
        elseif ($c -is [Windows.Controls.ComboBox]) { [void](Select-ComboValue $c ([string]$o[[string]$c.Tag])) }
    }
}

$script:PerfOptDefs = @(
    @{ Key = 'skip_intro'; Title = 'Açılış videosunu atla'; Text = 'Oyun açılırken baştaki uzun video atlanır, doğrudan menüye gelinir (LARP_SKIP_INTRO).' }
    @{ Key = 'keep_world_load'; Title = 'Dünya yüklenirken hazırlananları tut'; Text = 'Dünya yüklenirken yapılan pipeline''lar atılmaz; dünyaya girişteki ilk saniyelerin takılması azalır (LARP_KEEP_WORLD_LOAD, larp v1.4''te varsayılan açık). Biraz RAM ister; Windows''un boş belleği 4 GB''ın altına inince kendiliğinden durur.' }
    @{ Key = 'quad_prewarm'; Title = 'Belirme efektlerini önceden hazırla'; Text = 'Nesnelerin yavaşça belirme (fade-in) halleri ilk görüldükleri anda değil, açılışta hazırlanır (LARP_QUAD_PREWARM). Açılış uzar, RAM kullanımı artar; 16 GB RAM''de dikkat.' }
    @{ Key = 'pipeline_frame_wait'; Title = 'Araç sürerken shader takılmasını azalt'; Text = 'Hazırlanmakta olan bir shader için her karede en çok 8 ms beklenir; sonra gelen uzun takılma yerine küçük, yayılmış bekleme (LARP_PIPELINE_WAIT_MS=8).' }
    @{ Key = 'audio_lock'; Title = 'Uzun oyunlarda ses takılmasını önle'; Text = 'Sesin belleği RAM''de kilitli tutulur (en çok 1 GB); saatlerce oynayınca sesin kesilip takılması önlenir (LARP_AUDIO_LOCK).' }
    @{ Key = 'fast_first_compile'; Title = 'İlk açılışta shader derlemesi tam hızda'; Text = 'İlk açılıştaki uzun shader derlemesi düşük öncelik yerine normal öncelikte çalışır: daha çabuk biter, ama o sırada bilgisayar daha yavaş tepki verir (LARP_PIPELINE_HOLD_PRIORITY=normal).' }
    @{ Key = 'cvv'; Title = 'RTX 20 / Windows 10: CPU''dan erişilen VRAM'; Text = 'Windows''un GPU yükleme belleği olmayan sistemlerde (RTX 20 serisi, Windows 10) NVIDIA''nın CPU''dan görünen video belleği kullanılır. Resizable BAR açık olmalı (LARP_CVV). RTX 30/40/50 + Windows 11''de gerek yok.' }
    @{ Key = 'dxcache_warm'; Title = 'Oyun içi uzun shader donmasını önle (NVIDIA)'; Text = 'NVIDIA sürücüsü kendi shader önbelleğini ilk yeni shader derlenirken yüklüyor; VODKA''nın ölçümünde bu oyunun ortasında 4-12 saniyelik donmaya yol açıyordu. Açılınca bu yükleme oyun başlarken arka planda yapılır (LARP_DXCACHE_WARM, VODKA 0.7.6).' }
    @{ Key = 'vram_pack'; Title = '8 GB VRAM paketi (VODKA 0.7.7)'; Text = 'Akan geometri kendi bellek yığınlarında tutulur; 10 GB altı kartlarda bellek yığınları 64 yerine 32 MB olur ve daha çabuk boşalır; ekran kartı belleği dolunca kullanılmayan parçalar 2 sn yerine 0,5 sn''de geri verilir; doku bütçesi sınırı aşınca küçülür (LARP_VRAM_PACK). 8-10 GB kartlar için.' }
    @{ Key = 'copy_slab_reuse'; Title = 'Kopya belleğini yeniden kullan (VODKA 0.7.7)'; Text = 'Oyunun küçük GPU kopyaları için ayrılan bellek parçaları, kopya bitince ekran kartında sıfırlanıp yeniden kullanılır; birkaç uzun ömürlü kopya artık koca bir yığını tutmaz. VODKA''nın 8 GB kartta ölçümünde kopyaların tepe belleği 1.194 MB''tan 746 MB''a indi (LARP_COPY_SLAB_REUSE). Deneysel.' }
    @{ Key = 'rt_compact'; Title = 'Ray tracing yapılarını sıkıştır (VODKA 0.7.7)'; Text = 'Oyunun hazır gelen ray tracing yapıları kurulduktan sonra ekran kartında sıkıştırılmış bir kopyaya taşınır; aynı görüntü daha az bellek. VODKA''nın 8 GB kartta ölçümünde ray tracing belleğinin tepesi 729 MB''tan 391 MB''a indi (LARP_RT_COMPACT). Deneysel; ray tracing kapalıyken etkisi yok.' }
    @{ Key = 'visual_fixes'; Title = 'Görüntü düzeltmeleri (VODKA 0.8)'; Text = 'Uzaktaki sokak lambaları yeniden ışık verir (ışık profilleri küp dizisi olarak okunur); güneşli zeminde çıkan siyah 16x16 kareler düzelir (güneş gölgesi örnekleri konsoldaki gibi yuvarlanır, karo bayrakları tam paketlenir). Sadece ilgili birkaç shader yeniden çevrilir (LARP_CUBE_ARRAYS, LARP_ROUNDED_POINT_SAMPLES, LARP_SUN_TILE_PACK).' }
    @{ Key = 'driver_check'; Title = 'Sürücü değişince shader''ları baştan hazırla'; Text = 'Ekran kartı sürücüsü güncellenince eski shader''lar geçersiz olur. Açıkken motor bunu oyun açılırken fark eder ve hepsini oynamadan önce derler; kapalıyken her biri oynarken derlenir ve o an takılır. Ana sayfadaki Shader''ları hazırla düğmesi aynı işi oyunu açmadan yapar (LARP_DRIVER_CHECK).' }
    @{ Key = 'window_fence'; Title = 'Gece uzak pencereler titremesin (VODKA 0.9)'; Text = 'Geceleri uzaktaki bina pencereleri bembeyaz kalıyor veya yanıp sönüyorsa aç. Ekran kartı, pencereleri çizmeden önce hangilerinin görüneceği hesabının bitmesini bekler. Sadece bu çizimlere dokunur (LARP_WINDOW_FENCE). Deneysel.' }
    @{ Key = 'hair_snapshot'; Title = 'Saçlar bir an griye dönmesin (VODKA 0.9)'; Text = 'Karakterlerin saçı bir anlığına gri parlıyorsa aç; en çok 30 FPS''te olur. Oyun saç renklerinin yerine bir sonraki karenin renklerini yazmadan önce motor onları hemen kopyalar (LARP_HAIR_SNAPSHOT). Deneysel.' }
    @{ Key = 'neural_rendering'; Title = 'DLSS 5 yerleşik (VODKA, MFG ve ReShade olmadan)'; Text = 'DLSS 5 doğrudan motorun içinden çalışır: MFG Unlocker ve ReShade (Uplift) gerekmez, oyunda F10 > Picture > DLSS 5 (built-in) ile açılıp kapanır. DLSS büyütme açık olmalı. RTX 20/30/40 kartlar için bin\dlss-nr-compat\nvngx_dlssnr.dll gerekir (openNR 310.9.16; DLSS 5 indirmesiyle veya Uplift ile gelen dosya, oyun açılırken kendiliğinden kopyalanır). Uplift ile aynı anda açma (LARP_NEURAL_RENDERING). Deneysel.' }
    @{ Key = 'stability_guards'; Title = 'Çökme ve donma korumaları (SHADDER v11.5)'; Text = 'Oyunun kodunda 7 koruma: kalabalık NPC sahnesinde dolan kayıt havuzları, araç havuzu sonsuz döngüsü ve yarışı, silinmiş nesneye erişim, uzun oyunda kayıt taşması, takılı kalan iş parçacıkları. Her yer yazılmadan önce baytlarıyla kontrol edilir (LARP_STABILITY_GUARDS).' }
    @{ Key = 'xess_free_base'; Title = 'XeSS: oyunu daha az beklet (deneysel)'; Text = 'XeSS kare üretimi ürettiği kareleri eşit aralıkla göstermek için oyunu bekletiyor. Açıkken bu bekleme %25 kısalır: gerçek FPS artar, tuşlar daha çabuk tepki verir; kare aralıkları biraz daha az eşit olur. Ekran kartı %100 doluysa kazancı olmaz (LARP_XESS_FG_SLOT_PERCENT).' }
    @{ Key = 'ram_lean'; Title = 'Tekrarlı kopyaları RAM''de tutma'; Text = 'Birbirinin aynı olan grafik ayarları ekran kartı sürücüsünde tek kopya tutulur (SHADDER v11.5) ve ~190 MB''lık gölgelendirici dosyası RAM''e kopyalanmaz, gerektikçe önbellek dosyasından okunur; boşalan yükleme alanının 256 değil 64 MB''ı elde tutulur. Motorun boşta tuttuğu bellek de Windows''a geri verilir. RAM 24 GB altındaysa daha önce hiç kullanılmamış gölge ayarları açılışta değil gerektiğinde yüklenir. Görüntü ve ayarlar aynı kalır (LARP_PSO_SHARE, LARP_MAP_SHADERS, LARP_HEAP_REST, LARP_PC_HEAP_LEAN, LARP_PRELOAD_NO_DEPTH).' }
    @{ Key = 'ram_prefetch'; Title = 'Diske atılan belleği önceden geri yükle'; Text = 'RAM sıkışınca Windows oyunun belleğinin bir kısmını sayfa dosyasına yazar; oyun onu geri isteyince diski bekler ve takılır (sayfa dosyası HDD''deyse yarım-bir buçuk saniye). Açıkken bu bellek, 1 GB''tan fazla boş RAM varken arka planda önceden geri okunur. Görüntü ve oyunun belleği değişmez. Deneysel (LARP_RAM_PREFETCH).' }
    @{ Key = 'ram_v115'; Title = 'RAM tasarrufu (SHADDER v11.5)'; Text = 'Oyunun 6 GB''lık bellek blokları peşin değil kullanıldıkça ayrılır (Windows''un bellek yetmedi hatasını önler) ve açılmış veri tamponu 192 MB yerine 48 MB olur. 16 GB RAM için (LARP_XMEM_LAZY_COMMIT).' }
    @{ Key = 'detailed_logs'; Title = 'Ayrıntılı loglar (takılma avı)'; Text = 'Oyun açıkken saniyede bir boş RAM, diskten geri okunan bellek, disk, işlemci, ekran kartı ve en çok kaynak kullanan programları ayrı dosyalara yazar (logs\izleme). Oyundan sonra her takılmayı o saniyede PC''nin ne yaptığıyla eşleştirip rapor.txt yazar. Düşük öncelikte çalışır.' }
    @{ Key = 'gpu_times'; Title = 'Ekran kartı süre ölçümü (FPS avı)'; Text = 'Ekran kartının her karede hangi işe kaç milisaniye harcadığını 5 saniyede bir loga yazar (LARP_CARD_TIMES). FPS''i neyin düşürdüğünü bulmak içindir. Açıkken FPS biraz düşer, ölçümden sonra kapat.' }
    @{ Key = 'pso_prebind'; Title = 'Shader hatlarını açılışta sürücüye tanıt (deneysel)'; Text = 'Her shader hattı açılışta bir kez sürücüye verilir (LARP_PSO_PREBIND). Ölçüm (23.12.2026, 16 GB RAM): oyun yaklaşık 1,2 GB fazla bellek istedi, sürüşteki donmalar geçmedi. 16 GB RAM''de kapalı kalsın; 32 GB ve üstünde denenebilir.' }
    @{ Key = 'recent_pipelines'; Title = 'Yalnızca son oyunlarda kullanılan shader''ları hazırla'; Text = 'Oyun, bugüne kadar gezdiğin her yerin shader hattını menüde RAM''e yükler ve bu liste hep büyür (ölçümde 4.354 hat, bir oyunda kullanılan yaklaşık 1.500). Açıkken yalnızca son üç oyunda çizilenler yüklenir; 16 GB RAM''de yaklaşık 1 GB yer açılır ve takılmalar azalır. Hiçbir şey silinmez, eksik kalan hat görüldüğü an önbellekten gelir. İlk üç oyunda liste toplanır, sonra devreye girer. Görüntü değişmez (LARP_DRAWN_RUNS).' }
    @{ Key = 'fresh_writes'; Title = 'Üstüne yazılacak belleği diskten geri okuma'; Text = 'Oyun şehir verisini daha önce kullandığı belleğe yazar. O bellek diske atılmışsa Windows, birazdan silinecek eski içeriği önce diskten geri okur ve veri geç gelir. Açıkken bu boş okuma atlanır; dokular ve binalar daha erken gelir. 16 GB RAM''li bilgisayarlar için. Görüntü değişmez (LARP_FRESH_WRITES).' }
    @{ Key = 'ssd_heap'; Title = 'RAM taşınca HDD yerine SSD kullan'; Text = 'RAM yetmeyince Windows oyunun belleğini sayfa dosyasına yazar; o dosya HDD''deyse her parça 10-20 ms bekletir ve oyun takılır. Açıkken oyunun en büyük üç bellek bloğu (2,3 GB) önbellek klasörünün SSD''sindeki geçici bir dosyaya bağlanır. Dosya yalnızca kullanıldığı kadar yer tutar, SSD''de en az 1,5 GB boş bırakılır, dosya oyun kapanınca kendiliğinden silinir. Yer yoksa, SSD yoksa ya da sayfa dosyası zaten SSD''deyse hiçbir şey değişmez. Görüntü değişmez (LARP_SSD_HEAP).' }
    @{ Key = 'direct_reads'; Title = 'Oyun dosyalarını RAM''i doldurmadan oku (donma önleyici)'; Text = 'Oyun gezerken diskten saniyede 60-100 MB okur. Normalde bunların hepsi önce Windows''un dosya önbelleğine girer; RAM doluysa Windows yer açmak için oyunun kendi belleğini diske atar, sonra geri ister ve oyun donar. Açıkken dosyalar konsoldaki gibi önbelleğe girmeden okunur. Ölçüm (25.12.2026, 16 GB RAM, aynı yol): 8 donma / 3,6 sn yerine 1-3 donma / 0,2-0,5 sn. Oyun HDD''deyse kendiliğinden eski yolla okunur. Görüntü değişmez (LARP_DSTORAGE_DIRECT).' }
    @{ Key = 'hand_shaders'; Title = 'Elle yazılmış hızlı shader''lar'; Text = 'Oyunun sis, dolaylı ışık ve yansıma hesaplarından sekizi, aynı sonucu daha az işle veren elle yazılmış sürümleriyle çalışır (Coroq projesinden). Ölçüm (26.12.2026, RTX 3060, sabit kamera): bu sekizi karede 5,6-7,4 ms yerine 4,5 ms sürüyor; kartın toplam işi en çok 1 ms azalıyor. Görüntü değişmez (LARP_HAND_SHADERS).' }
    @{ Key = 'free_copies'; Title = 'Dokuları beklemeden kopyala'; Text = 'Gezerken yüklenen dokular, kartın ikinci kuyruğundaki ilgisiz işlerin bitmesi beklenmeden kopyalanır; yalnız henüz hiçbir işin okuyamayacağı dokularda. Ölçüm (26.12.2026, RTX 3060, sürüş, dörder tur): kart karede 7,9 ms yerine 5,3 ms boş duruyor, kare ortalama 1 ms kısaldı. Görüntü değişmez (LARP_FREE_COPIES).' }
    @{ Key = 'fast_textures'; Title = 'Dokular daha çabuk netleşsin'; Text = 'Araçla giderken yolun ve binaların bir süre bulanık kalmasına karşı. Oyun bir karede en çok 5 dokuyu netleştirir; bu sayı konsolun 30 FPS''ine göredir, 15-20 FPS''te yetişmez. Açıkken sayı FPS''e ve ekran kartındaki boş belleğe göre kendiliğinden artar, bellek daralınca oyunun kendi sayısına döner. Dokular oyunun istediği sırayla okunur ve karta kareye bölünerek yüklenir. Zemin ayrıca, dokusu geç geldiğinde yeniden çizilir (oyun onu bulanık haliyle bırakıyordu) ve daha büyük bir önbellek alır (yaklaşık 80 MB). F10''da elle verdiğin "kare başına doku yükseltme" değeri her zaman önce gelir. 10 GB ve üstü kartlar içindir; oyun içinde ne kazandırdığı daha ölçülmedi (LARP_FAST_TEXTURES).' }
    @{ Key = 'texture_keep'; Title = 'Dokuları elde tut (15 sn)'; Text = 'Oyun, yarım saniye ekranda görünmeyen dokunun net halini bellekte yer olsa da atar; kamerayı çevirince diskten yeniden okur ve o şey bir süre bulanık kalır. Açıkken yer oldukça 15 saniye tutar. Oyunun doku havuzu, ekran kartı ya da RAM daralınca kendiliğinden oyunun süresine döner. Oyun içinde ne kazandırdığı daha ölçülmedi (LARP_TEXTURE_KEEP).' }
    @{ Key = 'textures_around'; Title = 'Çevreyi önceden netleştir (120 m)'; Text = 'Oyun ağaçların ve binaların net dokusunu ancak onlar ekrana girince ister; kamerayı çevirince önce kaba hali görünür, sonra netleşir. Açıkken çevredeki 120 metre, hangi yöne bakarsan bak önceden netleşir. 54 km/sa üstünde gidilen yöne bakar: 220 ile 260 metre ilerisi, arabanın iki saniye sonra olacağı yere göre hazırlanır. Ekran kartı, RAM (2 GB altı) ya da disk zorlanınca mesafe kendiliğinden kısalır. Biraz daha fazla ekran kartı belleği ve disk okuması ister. Oyun içinde ne kazandırdığı daha ölçülmedi (LARP_TEXTURES_AROUND).' }
    @{ Key = 'finer_textures'; Title = 'Dokuları ekrandaki boyuta göre yükle'; Text = 'DLSS, FSR ve XeSS ile oyun görüntüyü küçük çizer ve dokuları da o küçük boya göre yükler; büyütülünce zemin bulanık kalır. Açıkken dokular ekrandaki boya göre yüklenir, en çok bir kademe daha net. Yalnız bellek bolken çalışır; 10 GB ve üstü kartlar için. Oyun içinde ne kazandırdığı daha ölçülmedi (LARP_FINER_TEXTURES).' }
    @{ Key = 'drive_textures'; Title = 'Hızlı sürerken de netleştir'; Text = 'Oyun 100 km/sa üstünde küçük şeylerin dokusunu hiç, büyüklerinkini yarım netleştirir. Açıkken okuma yetiştiği sürece hepsi netleşir, yetişmediğinde en az yarısı; net olan da geri alınmaz. Okuma sırası uzayınca iki yardımcı iş parçacığı devreye girer. Oyun SSD''deyken aç. Oyun içinde ne kazandırdığı daha ölçülmedi (LARP_FAST_DRIVE_TEXTURES, LARP_READ_HELPERS).' }
    @{ Key = 'quick_reads'; Title = 'Diski beklemeden oku'; Text = 'Yan yana duran doku parçaları tek seferde okunur, disk aynı sürede daha çok veri verir. Önbelleğin diski takılırsa en çok 25 ms beklenir, sonra doku oyunun kendi diskinden alınır. Hızlı sürerken dokuların saniyelerce gelmemesi bundandı. Kapalıyken eskisi gibi okur (LARP_READ_RUNS, LARP_STORE_PATIENCE).' }
    @{ Key = 'world_loader'; Title = 'Sahnedeki şeyler geç gelmesin'; Text = 'Ağaçları, araba parçalarını ve binaları sahneye koyan iş parçacığı oyunda en düşük öncelikle çalışır; işlemci doluyken sırası gelmez ve parçalar sonradan belirir. Açıkken yalnız geç kaldığında öncelik alır. Yakındaki küçük şeylerin bir anlığına kaybolup geri gelmesini de önler. 12 iş parçacığı ve altı işlemciler için; FPS''i çok az düşürebilir (LARP_WORLD_LOADER, LARP_NEAR_DETAIL).' }
    @{ Key = 'soft_arrival'; Title = 'Yüklenenler yumuşak gelsin'; Text = 'Oyun diskten yeni gelen evi, duvarı ve eşyayı tek karede ekrana koyar; hepsi birden belirmiş gibi görünür. Açıkken her biri yaklaşık 0,3 saniyede belirir, süre FPS''e göre değişmez. Ağaçlarda uzak görüntü, ağacın kendisi tam gelene kadar arkada kalır. Yüklemeyi hızlandırmaz, gelişini yumuşatır (LARP_FADE_IN, LARP_TREE_CHANGE).' }
    @{ Key = 'light_probes'; Title = 'Araba altı gölgesi karıncalanmasın'; Text = 'Araba altındaki ve köşelerdeki yumuşak gölge, ekranı karelere bölüp her kareden bir ölçüm alarak hesaplanır. DLSS, FSR ya da XeSS oyunu küçük çizdirince ölçüm sayısı dörtte bire kadar düşer, gölge koyulaşıp karıncalanır. Açıkken ölçüm tam boydaki sıklığa çıkar. Performans, dengeli ve kalite kipinde ekran kartına biraz iş ekler (RTX 3060''ta kare başına yaklaşık 1,5 ile 4 ms, hesapla); tam boyda hiçbir şey değişmez (LARP_LIGHT_PROBES).' }
    @{ Key = 'crash_catch'; Title = 'Kesin çökmeleri yakala'; Text = 'Oyunun kapanacağı kesin olan üç yerde (dolan çizim kayıtları, modeli olmayan nesne, türü bulunamayan dosya kaydı) oyun kapanmak yerine o parçayı atlar. O yere hiç gelinmezse hiçbir şey değişmez. Varsayılan: açık (LARP_RECORD_POOL_CATCH, LARP_MODEL_NONE_GUARD, LARP_ENTRY_TYPE_GUARD).'; Check = $true }
    @{ Key = 'title_guards'; Title = 'Yeni çökme korumaları'; Text = 'Oyunun kendi kodundaki on yer daha korunur: uzun duraklatmadan dönüş, çok kalabalık sahneler, üst üste binen iş kuyrukları, sınırı olmayan iç mekan, parçası olmayan nesne, menü sayfası geçişi, kaybolan görev nesnesi, "Game Init" ekranındaki erken istek, patlamada sayısı taşan parçacık ve çökünce kapanmayan pencere (15 saniyede kapanır). O yerlere hiç gelinmezse hiçbir şey değişmez. Varsayılan: açık (LARP_TITLE_GUARDS).'; Check = $true }
    @{ Key = 'title_heap_high'; Title = 'Çizim verisini kartta tut (174 MB)'; Text = 'Her karenin okuduğu 174 MB''lık çizim verisi, kart belleği dolunca Windows''un RAM''e taşıyacağı en son şey olur. RAM''e taşınınca orada kalıp FPS''i düşürüyordu. Kart belleği dolmadıkça fark etmez; 6-12 GB kartlar içindir (LARP_RESIDENCY_TITLE_HEAP).' }
    @{ Key = 'water_glass'; Title = 'Su altından bakınca camlar siyah olmasın'; Text = 'Kamera suyun altındayken oyun pencere ve araba camlarını siyah çizer; konsolda da böyledir. Açıkken camın arkası görünür. Başka hiçbir yerde görüntü değişmez (LARP_WATER_GLASS).' }
    @{ Key = 'cpu_patch'; Title = 'Intel işlemci hızlandırması'; Text = 'Oyun, konsol işlemcisinin Intel''de olmayan birkaç komutunu sürekli çalıştırır; her biri hata verip taklit edilir. Açıkken bu komutlar ilk hatada yerinde değiştirilir ve bir daha hata vermez. O komutları tanıyan işlemcilerde (Ryzen) hiçbir şey değişmez. Varsayılan: açık (LARP_CONSOLE_INSN_PATCH).'; Check = $true }
    @{ Key = 'card_reserve'; Title = 'Ekran kartı belleğini oyuna ayır (3-12 GB kartlar)'; Text = 'Windows''a, kart belleğinin ayrılabilir kısmının oyunda kalması istenir. Arkada tarayıcı veya Discord açıkken oyunun dokuları karttan RAM''e daha zor atılır; özellikle 8 GB kartlar içindir. Windows bunu bir istek olarak alır, belleği artırmaz (LARP_CARD_RESERVE).' }
    @{ Key = 'known_variants'; Title = 'Oyunda ilk kez çıkan shader''ları önceden hazırla'; Text = 'Oyunun yalnızca gezerken oluşturduğu yaklaşık 600 shader hattı bilinen bir listeden açılışta hazırlanır; ilk göründükleri anda takılma olmaz. Açtıktan sonraki ilk açılış bir kez biraz uzun sürer. Yeni kurulumda ikinci açılıştan itibaren işler (LARP_KNOWN_VARIANTS).' }
    @{ Key = 'direct_writes'; Title = 'Veriyi doğrudan ekran kartına yaz (Resizable BAR)'; Text = 'İşlemcinin karta gönderdiği veri kopya kuyruğunda beklemeden doğrudan kart belleğine yazılır. Resizable BAR açık olmalı ve Windows 11 24H2 veya üstü gerekir; yoksa eski yol kullanılır. Deneysel (LARP_HEAP_DIRECT, LARP_OBJECT_DIRECT).' }
    @{ Key = 'amd_fixes'; Title = 'AMD kart düzeltmeleri'; Text = 'AMD sürücüsünün yanlış derlediği görülen iki shader biçimi başka türlü yazılır: güneş ışığının kaybolması ve RX 6000''de ilk ara sahnede çökme. Yalnız AMD kartlarda çalışır; açınca shader''lar bir kez yeniden çevrilir. Bizde AMD kart olmadığı için kendimiz deneyemedik (LARP_AMD_PLAIN_BRANCHES, LARP_HEAP_NONUNIFORM).' }
    @{ Key = 'sticky_keys_guard'; Title = 'Shift''e çok basınca Windows sorusu çıkmasın'; Text = 'Koşarken Shift''e beş kez basınca Windows "Yapışkan Tuşlar" sorusunu açıp klavyeyi alır. Açıkken oyun penceresi öndeyken bu kısayollar bekletilir, oyundan çıkınca veya başka pencereye geçince geri konur. Yapışkan Tuşlar''ı gerçekten kullananlarda dokunulmaz (LARP_STICKY_KEYS_GUARD).' }
    @{ Key = 'pipeline_pin'; Title = 'Sürüş takılmalarını önle (shader hatlarını RAM''de tut)'; Text = 'RAM dolunca Windows, ekran kartı sürücüsünün shader kayıtlarını diske atıyor; şehirde o shader''a sıra gelince oyun diski bekleyip takılıyor. Açıkken her hat menüde bir kez sürücüye verilir, sonra kullanılırken gereken küçük kısım (ölçümde 7.000 hat için yaklaşık 140 MB) bulunup RAM''e kilitlenir. Menüde bir kez, yaklaşık 5 saniye sürer. Görüntü değişmez (LARP_PSO_PIN).' }
    @{ Key = 'driver_cache_ssd'; Title = 'NVIDIA''nın shader deposunu SSD''de tut'; Text = 'NVIDIA sürücüsü bu oyunun shader''larını AppData''daki kendi klasöründe tutar. O klasör HDD''deyse oyunun açılması 4 dakikayı bulabilir ve sürüşte her yeni shader diski bekletir. Açıkken yalnızca bu oyun için SSD''deki bir klasör kullanılır (AppData\LocalLow veya oyunun önbellek klasörü, boş yere bakılarak). Eski dosyalar silinmez ve taşınmaz, diğer oyunlar etkilenmez. Klasör zaten SSD''deyse hiçbir şey değişmez. SSD''de hazır depo yoksa ilk açılış uzun sürebilir (LARP_DRIVER_CACHE_HOME).' }
    @{ Key = 'hitch_stacks'; Title = 'Donma ölçümü (donma avı)'; Text = 'Bir kare 110 ms''yi geçince oyunun o anda neyi beklediğini logs\takilma-yigin.log dosyasına yazar (LARP_HITCH_STACKS). Donmaların sebebini bulmak içindir. Ağırdır: kendisi de donma ekler, normal oyunda açma.' }
    @{ Key = 'achievements'; Title = 'Başarımları kaydet'; Text = 'Oyun bir başarım kazandığında Xbox''a gönderdiği kaydı yakalar ve Başarımlar sayfasına yazar (data\7952987A\basarimlar.txt). Oyunun gönderdiği hiçbir şey değiştirilmez (LARP_ACHIEVEMENTS).' }
    @{ Key = 'ram_protect'; Title = 'Oyunun RAM''ini koru (arka planda program açıkken)'; Text = 'RAM dolunca Windows önce oyunun belleğini diske atıyordu; oyun o belleği geri beklerken yarım saniyelik, bazen saniyelerce donmalar oluyordu. Açıkken oyunun RAM''deki belleğine bir taban konur (RAM''in %45''i, 2-8 GB): sıkışınca Windows önce arka planda bekleyen programların (tarayıcı, Discord) belleğini diske atar. Programları kapatmana gerek kalmaz; onlara dönünce bir an geç açılabilirler (LARP_WORKING_SET_MIN_MB). Deneysel: etkisi henüz ölçümle kanıtlanmadı.' }
    @{ Key = 'drawn_preload_low_ram'; Title = 'RAM azken de oyun içi takılmayı önle'; Text = 'Dünyada daha önce çizilen ~4.000 pipeline, boş RAM 2 GB''ın altında olsa da oyun başlarken hazırlanır (yalnızca sayfa dosyasında 2 GB yer şartı kalır). Kapalıyken boş RAM azsa bu adım atlanıyor, o pipeline''lar oyun içinde ilk görüldükleri anda yapılıp takılma yapıyordu (bir ölçümde 946 MB boş RAM: 229 takılma, 46 saniye). Bellek yine aynı kadar kullanılır, sadece önceden (LARP_PRELOAD_DRAWN_PHYS_MB). Arka planda çok program açık oynayanlar için.' }
    @{ Key = 'memory_saver'; Title = 'Hafıza tasarrufu (16-24 GB RAM)'; Text = 'Ekran kartının sistem RAM''inde tuttuğu boştaki kopyalar 10 sn yerine 5 sn sonra (RAM azken 5 yerine 3 sn) bırakılır; 16 GB RAM''de bilgisayar daha az sıkışır. 32 GB ve üstünde gerek yok (vodka-rdna #233, LARP_MEMORY_SAVER).' }
    @{ Key = 'grow_counts_copies'; Title = 'Doku belleği taşmasını önle'; Text = 'Doku belleği büyürken o karede yapılan kopyalar da hesaba katılır; ikisi aynı boş yeri alıp ekran kartı belleğini sınırın üstüne çıkarmaz (vodka-rdna #249, LARP_GROW_COUNTS_COPIES).' }
    @{ Key = 'trim_list_buffers'; Title = 'Boştaki çizim tamponlarını bırak'; Text = 'Ekran kartı belleği dolduğunda 5 sn''dir kullanılmayan çizim tamponları serbest bırakılır, 16''şar 16''şar (vodka-rdna #260, LARP_TRIM_LIST_BUFFERS). 8 GB ve altı kartlarda işe yarar.' }
    @{ Key = 'fps_cap_keep'; Title = 'FPS sınırını koru'; Text = 'F10''da seçtiğin kare hızı sınırı (30, 40, 45...) oyun sonradan 60 istese de korunur; ara sahnedeki 30 FPS yine çalışır (vodka-rdna #251, LARP_FPS_CAP_KEEP).' }
    @{ Key = 'discord'; Title = 'Discord''da "GTA 6 oynuyor" görün'; Text = 'Discord''da oynuyor durumu ve altında oyundan okunan bilgi görünür: Jason/Lucia, araç sürüyor / yürüyor, hız, aranma yıldızı, oyun saati, nakit. Sadece bilgisayardaki Discord uygulamasıyla konuşur. options.ini''de discord_app_id = kendi Discord uygulamanın kimliği (discord.com/developers) gerekir (LARP_DISCORD).' }
    @{ Key = 'inflate_cache'; Title = 'Yakınlaştırma ve nişan takılmasını azalt'; Text = 'Açılmış oyun verisi RAM''de tutulur; kamera yakınlaşıp uzaklaşırken aynı veri yeniden açılmaz (VODKA 0.6.2: en yavaş yakınlaştırma karesi 62.8 ms''den 45.1 ms''ye). 16 GB RAM''de 192 MB kullanır, 15 GB altında çalışmaz. Program 14 Aralık ve sonrası.' }
    @{ Key = 'no_tearing'; Title = 'Yırtılmayı engelle'; Text = 'Ekranda yatay yırtılma çizgisi görürsen aç (LARP_NO_TEARING).' }
)

function Test-OptValue([string]$Key, [string]$Value) {
    switch ($Key) {
        'frame_rate' { return $Value -in '20', '30', '40', '60' }
        'stream_budget' { return $Value -ceq 'default' -or $Value -ceq 'tier' -or $Value -match '^[1-9][0-9]{2,5}$' }
        { $_ -in 'card_budget', 'kept_mips_mb', 'arena_keep_mb', 'rt_positions_mb' } { return $Value -ceq 'tier' -or $Value -ceq 'default' -or $Value -match '^[1-9][0-9]{2,5}$' }
        'shadder_tier' { return $Value -cin 'auto', '6gb_smooth', '6gb_max_fps', '8gb_high', '16gb_ultra' }
        'anisotropy' { return $Value -cin 'tier', '1', '2', '4', '8', '16' }
        'rt_minimize_memory' { return $Value -cin 'tier', 'auto', 'on', 'off' }
        'rt_fast_trace' { return $Value -cin 'tier', 'auto', 'off', 'all' }
        'dstorage_cache_gb' { return $Value -ceq 'default' -or $Value -match '^[1-9][0-9]{0,3}$' }
        { $_ -in 'fma_split', 'hair_tile_shadows', 'weather_fix', 'lazy_pipelines', 'parachute_guard', 'async_compute', 'perf_overlay_start', 'hide_pipeline_banner', 'gpu_crash_diag', 'above_normal_priority', 'vsync' } { return $Value -in '0', '1' }
        'fg_fps_cap' { return $Value -ceq 'off' -or $Value -match '^[1-9][0-9]{1,2}$' }
        'ultrawide' { return $Value -cin 'auto', '0', '1' }
        'mouse_keyboard' { return $Value -in '0', '1' }
        'auto_setup' { return $Value -in '0', '1' }
        'mouse_invert_y' { return $Value -in '0', '1' }
        'tr_patch_update' { return $Value -in '0', '1' }
        'werfesr_menu' { return $Value -in '0', '1' }
        'fullscreen' { return $Value -in '0', '1' }
        'button_prompts' { return $Value -in 'auto', 'live', 'keys', 'xbox', 'playstation' }
        'rt_sun_shadow_floor' { return $Value -in '0', '1' }
        'range_allocator_fix' { return $Value -in '0', '1' }
        'title_watchdog' { return $Value -in '0', '1' }
        'mip_bias' { return $Value -in 'off', 'auto', 'auto-soft' }
        'dlss_preset' { return $Value -cin 'default', 'K', 'M' }
        'recording_threads' { return $Value -cin 'default', 'auto', '5', '6', '7', '8' }
        'skip_intro' { return $Value -in '0', '1' }
        'keep_world_load' { return $Value -in '0', '1' }
        'quad_prewarm' { return $Value -in '0', '1' }
        'pipeline_frame_wait' { return $Value -in '0', '1' }
        'audio_lock' { return $Value -in '0', '1' }
        'fast_first_compile' { return $Value -in '0', '1' }
        'cvv' { return $Value -in '0', '1' }
        'dxcache_warm' { return $Value -in '0', '1' }
        'dlss_int8' { return $Value -in '0', '1' }
        'memory_saver' { return $Value -in '0', '1' }
        'vram_pack' { return $Value -in '0', '1' }
        'copy_slab_reuse' { return $Value -in '0', '1' }
        'rt_compact' { return $Value -in '0', '1' }
        'visual_fixes' { return $Value -in '0', '1' }
        'driver_check' { return $Value -in '0', '1' }
        'neural_rendering' { return $Value -in '0', '1' }
        'drawn_preload_low_ram' { return $Value -in '0', '1' }
        'ram_protect' { return $Value -in '0', '1' }
        'achievements' { return $Value -in '0', '1' }
        'detailed_logs' { return $Value -in '0', '1' }
        'gpu_times' { return $Value -in '0', '1' }
        'hitch_stacks' { return $Value -in '0', '1' }
        'pso_prebind' { return $Value -in '0', '1' }
        'recent_pipelines' { return $Value -in '0', '1' }
        'fresh_writes' { return $Value -in '0', '1' }
        'ssd_heap' { return $Value -in '0', '1' }
        'direct_reads' { return $Value -in '0', '1' }
        'hand_shaders' { return $Value -in '0', '1' }
        'free_copies' { return $Value -in '0', '1' }
        'fast_textures' { return $Value -in '0', '1' }
        'texture_keep' { return $Value -in '0', '1' }
        'textures_around' { return $Value -in '0', '1' }
        'finer_textures' { return $Value -in '0', '1' }
        'drive_textures' { return $Value -in '0', '1' }
        'quick_reads' { return $Value -in '0', '1' }
        'world_loader' { return $Value -in '0', '1' }
        'light_probes' { return $Value -in '0', '1' }
        'soft_arrival' { return $Value -in '0', '1' }
        'mods' { return $Value -in '0', '1' }
        'crash_catch' { return $Value -in '0', '1' }
        'title_guards' { return $Value -in '0', '1' }
        'title_heap_high' { return $Value -in '0', '1' }
        'water_glass' { return $Value -in '0', '1' }
        'cpu_patch' { return $Value -in '0', '1' }
        'card_reserve' { return $Value -in '0', '1' }
        'known_variants' { return $Value -in '0', '1' }
        'direct_writes' { return $Value -in '0', '1' }
        'amd_fixes' { return $Value -in '0', '1' }
        'sticky_keys_guard' { return $Value -in '0', '1' }
        'pipeline_pin' { return $Value -in '0', '1' }
        'driver_cache_ssd' { return $Value -in '0', '1' }
        'texture_budget' { return $Value -cin 'tier', 'console' }
        'stability_guards' { return $Value -in '0', '1' }
        'ram_v115' { return $Value -in '0', '1' }
        'ram_lean' { return $Value -in '0', '1' }
        'ram_prefetch' { return $Value -in '0', '1' }
        'window_fence' { return $Value -in '0', '1' }
        'hair_snapshot' { return $Value -in '0', '1' }
        'xess_free_base' { return $Value -in '0', '1' }
        'neural_rendering_scale' { return $Value -cin '1', '0.75', '0.5', '0.25' }
        'grow_counts_copies' { return $Value -in '0', '1' }
        'trim_list_buffers' { return $Value -in '0', '1' }
        'fps_cap_keep' { return $Value -in '0', '1' }
        'discord' { return $Value -in '0', '1' }
        'discord_app_id' { return $Value -eq '' -or $Value -match '^\d{15,21}$' }
        'no_tearing' { return $Value -in '0', '1' }
        'inflate_cache' { return $Value -in '0', '1' }
        'dstorage_staging' { return $Value -cin 'default', '64', '128', '256' }
        'mfg_unlocker' { return $Value -in '0', '1' }
        'console' { return $Value -in 's', 'x' }
        'anisotropy16' { return $Value -in '0', '1' }
        'fg_low_latency' { return $Value -in '0', '1' }
        'fast_inflate' { return $Value -in '0', '1' }
        'cold_skip' { return $Value -in '0', '1' }
        'short_pipeline_wait' { return $Value -in '0', '1' }
        'ray_reconstruction' { return $Value -in '0', '1' }
        'coop' { return $Value -cmatch '^(off|echo|host(:[0-9]{1,5})?|join:[A-Za-z0-9][A-Za-z0-9.-]*(:[0-9]{1,5})?)$' -and (Test-CoopPort $Value) }
        'mouse_sensitivity' {
            if ($Value -ceq 'default') { return $true }
            if ($Value -notmatch '^0?\.[0-9]+$') { return $false }
            $d = 0.0
            if (-not [double]::TryParse($Value, [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d)) { return $false }
            return ($d -gt 0 -and $d -le 0.05)
        }
        'cache_dir' {
            if ($Value -ceq 'default') { return $true }
            if ($Value -notmatch '^([A-Za-z]:\\|\\\\)') { return $false }
            return ($Value.IndexOfAny([IO.Path]::GetInvalidPathChars()) -lt 0 -and $Value -notmatch '[*?"<>|]')
        }
    }
    return $false
}

function Initialize-State {
    $sch = $script:Schema
    $script:St = @{}
    $script:St.F10Orig = Read-F10Values $sch
    $script:St.F10Cur = Copy-Map $script:St.F10Orig
    $c = Read-ControlValues $sch
    $script:St.KbOrig = $c.Kb; $script:St.KbCur = Copy-Map $c.Kb
    $script:St.CsOrig = $c.Set; $script:St.CsCur = Copy-Map $c.Set
    $script:St.OptOrig = Read-OptValues
    $script:St.OptCur = Copy-Map $script:St.OptOrig
    $script:St.MsOrig = Read-MsValues
    $script:St.MsCur = Copy-Map $script:St.MsOrig
    $script:St.Invalid = @{}
}

function Get-Changes {
    $st = $script:St
    $f10 = @($st.F10Cur.Keys | Where-Object { [string]$st.F10Cur[$_] -cne [string]$st.F10Orig[$_] })
    $kb = @($st.KbCur.Keys | Where-Object { [string]$st.KbCur[$_] -cne [string]$st.KbOrig[$_] })
    $cs = @($st.CsCur.Keys | Where-Object { [string]$st.CsCur[$_] -cne [string]$st.CsOrig[$_] })
    $opt = @($st.OptCur.Keys | Where-Object { [string]$st.OptCur[$_] -cne [string]$st.OptOrig[$_] })
    $ms = @($st.MsCur.Keys | Where-Object { [string]$st.MsCur[$_] -cne [string]$st.MsOrig[$_] })
    return [pscustomobject]@{ F10 = $f10; Kb = $kb; Cs = $cs; Opt = $opt; Ms = $ms
        Count = ($f10.Count + $kb.Count + $cs.Count + $opt.Count + $ms.Count) }
}

# ---- yazma ---------------------------------------------------------------------------------------
function Save-F10 {
    $st = $script:St
    $changed = @($st.F10Cur.Keys | Where-Object { [string]$st.F10Cur[$_] -cne [string]$st.F10Orig[$_] })
    if ($changed.Count -eq 0) { return 0 }
    foreach ($k in $changed) {
        if (-not (Test-F10Value $script:Schema $k ([string]$st.F10Cur[$k]))) { throw "Geçersiz değer yazılmadı: $k = $($st.F10Cur[$k])" }
    }
    $ini = Read-IniFile $script:F10Path
    if (-not $ini.Exists) {
        $ini.Bom = $false; $ini.FinalEol = $true
        foreach ($l in @('; WERFESR başlatıcısı tarafından oluşturuldu: oyunun grafik ayarları.', '', '[picture]', '', '[untested]')) { $ini.Lines.Add($l) }
    } else { Backup-Once $script:F10Path }
    $n = 0
    foreach ($k in $changed) {
        $sec = [string]$script:Schema.ByKey[$k].page
        [void](Set-IniValue $ini $k ([string]$st.F10Cur[$k]) $sec -AnySection)
        $n++
    }
    Write-IniFile $ini
    foreach ($k in $changed) { $st.F10Orig[$k] = $st.F10Cur[$k] }
    return $n
}

function Save-Controls {
    $st = $script:St
    $kb = @($st.KbCur.Keys | Where-Object { [string]$st.KbCur[$_] -cne [string]$st.KbOrig[$_] })
    $cs = @($st.CsCur.Keys | Where-Object { [string]$st.CsCur[$_] -cne [string]$st.CsOrig[$_] })
    if ($kb.Count + $cs.Count -eq 0) { return 0 }
    $allKeys = $script:Schema.Keys
    foreach ($k in $kb) {
        foreach ($x in (Split-Keys ([string]$st.KbCur[$k]))) {
            if ($x -cnotin $allKeys) { throw "Geçersiz tuş yazılmadı: $k = $x" }
        }
    }
    foreach ($k in $cs) {
        if (-not (Test-CtlSetting $k ([string]$st.CsCur[$k]))) { throw "Geçersiz değer yazılmadı: $k = $($st.CsCur[$k])" }
    }
    $ini = Read-IniFile $script:CtlPath
    $hash = if ($script:CtlMode -eq 'bindings') { '#' } else { ';' }
    if (-not $ini.Exists) {
        $ini.Bom = $false; $ini.FinalEol = $true
        $ini.Lines.Add("$hash Kontroller: WERFESR başlatıcısı ya da oyundaki F10 menüsü yazar. Satırı olmayan ayar varsayılandır.")
    } else { Backup-Once $script:CtlPath }
    $n = 0
    foreach ($k in $kb) {
        $v = Join-Keys (Split-Keys ([string]$st.KbCur[$k]))
        if ($v -eq '') { $v = 'none' }
        [void](Set-IniValue $ini $k $v ''); $n++
    }
    foreach ($k in $cs) {
        if ($script:CtlMode -eq 'bindings') {
            if (-not $script:BindSetMap.Contains($k)) { continue }
            $v = [string]$st.CsCur[$k]
            if ($k -eq 'sensitivity') { $v = ([double]::Parse($v, $script:Inv) * $script:AimBase).ToString('0.######', $script:Inv) }
            [void](Set-IniValue $ini ([string]$script:BindSetMap[$k]) $v ''); $n++
        } else { [void](Set-IniValue $ini $k ([string]$st.CsCur[$k]) ''); $n++ }
    }
    Write-IniFile $ini
    foreach ($k in $kb) { $st.KbOrig[$k] = $st.KbCur[$k] }
    foreach ($k in $cs) { $st.CsOrig[$k] = $st.CsCur[$k] }
    return $n
}

function Save-Options {
    $st = $script:St
    $changed = @($st.OptCur.Keys | Where-Object { [string]$st.OptCur[$_] -cne [string]$st.OptOrig[$_] })
    if ($changed.Count -eq 0) { return 0 }
    foreach ($k in $changed) {
        if (-not (Test-OptValue $k ([string]$st.OptCur[$k]))) { throw "Geçersiz değer yazılmadı: $k = $($st.OptCur[$k])" }
    }
    $ini = Read-IniFile $script:OptPath
    if ($ini.Exists) { Backup-Once $script:OptPath }
    foreach ($k in $changed) { [void](Set-IniValue $ini $k ([string]$st.OptCur[$k]) '') }
    Write-IniFile $ini
    foreach ($k in $changed) { $st.OptOrig[$k] = $st.OptCur[$k] }
    return $changed.Count
}

# =====================================================================================================
#  TR yama durumu, oyun calisiyor mu
# =====================================================================================================
function Get-TrState {
    if (Test-Path -LiteralPath (Join-Path $script:BinDir 'winmm.dll')) { return 'on' }
    if (Test-Path -LiteralPath (Join-Path $script:BinDir 'winmm.dll.kapali')) { return 'off' }
    return 'none'
}

function Get-GameRunning {
    try {
        $bin = $script:BinDir.TrimEnd('\') + '\'
        foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='GTA6.exe'" -ErrorAction Stop)) {
            if ([string]$p.CommandLine -match '^("[^"]*"|\S+)\s+(shaders|schema)\b') { continue }   # shader hazırlama ve şema: oyun değil
            if ($p.ExecutablePath -and $p.ExecutablePath.StartsWith($bin, [StringComparison]::OrdinalIgnoreCase)) { return $true }
        }
    } catch { }
    return $false
}

# Oyun klasoru: oyunun exe'si var mi, bir klasor olmayan bir yeri gosteren bir baglanti mi (junction ya da
# symlink; hedefi takili olmayan bir diskte, silinmis). Kirik ttdb baglantilari gri dokulara ve FPS dususune
# yol acmisti. Sadece klasorlere bakar (milisaniyeler); saglam bir baglantinin icine girmez.
function Test-GameFiles([string]$GameDir) {
    $r = [ordered]@{ Ran = $false; GameDir = $GameDir; Exists = $false; ExeOk = $false; Missing = @(); Dirs = 0; Broken = @() }
    if (-not $GameDir) { return [pscustomobject]$r }
    $r.Ran = $true
    if (-not [IO.Directory]::Exists($GameDir)) { return [pscustomobject]$r }
    $r.Exists = $true
    $r.ExeOk = [IO.File]::Exists((Join-Path $GameDir 'game_scarlett_master.exe'))
    # Exe'nin yaninda oyunun kendi dosyalari: bunlar yoksa klasor yanlis (ornegin exe tek basina Indirilenler'de
    # duruyor); oyun kimligini okuyamaz, DLL'leri baglanmaz ve 1-2 saniyede kapanir.
    if ($r.ExeOk) { $r.Missing = @('MicrosoftGame.Config', 'XboxBvhBuilder.dll', 'Bink2Scarlett.dll', 'libHttpClient.GDK.dll', 'amd_fidelityfx_loader_xbox.dll' | Where-Object { -not [IO.File]::Exists((Join-Path $GameDir $_)) }) }
    $broken = New-Object System.Collections.ArrayList
    $q = New-Object System.Collections.Queue
    $q.Enqueue($GameDir)
    while ($q.Count -gt 0 -and $r.Dirs -lt 20000) {
        $d = [string]$q.Dequeue()
        $subs = @()
        try { $subs = [IO.Directory]::GetDirectories($d) } catch { continue }
        foreach ($sub in $subs) {
            $r.Dirs++
            $attr = [IO.FileAttributes]::Normal
            try { $attr = [IO.File]::GetAttributes($sub) } catch { }
            if (($attr -band [IO.FileAttributes]::ReparsePoint) -eq 0) { $q.Enqueue($sub); continue }
            $ok = $false
            try { [void][IO.Directory]::GetDirectories($sub); $ok = $true } catch { }
            if ($ok) { continue }
            $target = ''
            try { $target = [string](@((Get-Item -LiteralPath $sub -Force -ErrorAction Stop).Target) | Select-Object -First 1) } catch { }
            [void]$broken.Add([pscustomobject]@{ Path = $sub.Substring($GameDir.TrimEnd('\').Length).TrimStart('\'); Target = $target })
        }
    }
    $r.Broken = $broken.ToArray()
    return [pscustomobject]$r
}

# =====================================================================================================
#  Sistem analizi (arka plan runspace'inde de calisir: kendi icinde eksiksiz)
# =====================================================================================================
function Get-SystemInfo {
    param([string]$Root, [string]$CacheDir = 'default')
    $ErrorActionPreference = 'SilentlyContinue'

    function Get-DriveKind([string]$Path) {
        $o = [ordered]@{ Path = $Path; Letter = ''; Kind = 'Bilinmiyor'; Detail = ''; FreeGB = $null; SizeGB = $null }
        if (-not $Path) { return [pscustomobject]$o }
        if ($Path.StartsWith('\\')) { $o.Kind = 'Ağ sürücüsü'; return [pscustomobject]$o }
        if ($Path -match '^([A-Za-z]):') {
            $l = $Matches[1].ToUpper()
            $o.Letter = $l
            try {
                $di = New-Object IO.DriveInfo $l
                if ($di.IsReady) { $o.FreeGB = [math]::Round($di.AvailableFreeSpace / 1GB, 1); $o.SizeGB = [math]::Round($di.TotalSize / 1GB, 1) }
                if ($di.DriveType -eq 'Network') { $o.Kind = 'Ağ sürücüsü'; return [pscustomobject]$o }
                if ($di.DriveType -eq 'Removable') { $o.Kind = 'Çıkarılabilir'; }
            } catch { }
            try {
                $part = Get-Partition -DriveLetter $l -ErrorAction Stop
                $pd = Get-PhysicalDisk -ErrorAction Stop | Where-Object { [string]$_.DeviceId -eq [string]$part.DiskNumber } | Select-Object -First 1
                if ($pd) {
                    $media = [string]$pd.MediaType
                    $bus = [string]$pd.BusType
                    $o.Detail = ("{0} ({1})" -f $pd.FriendlyName, $bus)
                    if ($media -eq 'SSD') { $o.Kind = 'SSD' }
                    elseif ($media -eq 'HDD') { $o.Kind = 'HDD' }
                    elseif ($bus -eq 'NVMe') { $o.Kind = 'SSD' }
                    elseif ($bus -eq 'USB') { $o.Kind = 'USB / harici' }
                    else { $o.Kind = 'Bilinmiyor' }
                }
            } catch { }
        }
        return [pscustomobject]$o
    }

    $r = [ordered]@{}
    # ---- ekran kartlari
    $base = 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    $regMem = @{}
    try {
        foreach ($k in Get-ChildItem -Path $base -ErrorAction Stop) {
            if ($k.PSChildName -notmatch '^\d{4}$') { continue }
            $p = Get-ItemProperty -Path $k.PSPath
            $q = $p.'HardwareInformation.qwMemorySize'
            $desc = [string]$p.DriverDesc
            if ($null -eq $q -or -not $desc) { continue }
            if ($q -is [byte[]]) { $q = [BitConverter]::ToUInt64(([byte[]]($q + (New-Object byte[] 8))), 0) }
            $regMem[$desc] = [double]$q
        }
    } catch { }
    $gpus = @()
    foreach ($vc in @(Get-CimInstance Win32_VideoController)) {
        $name = [string]$vc.Name
        $vram = $null; $src = ''
        if ($regMem.ContainsKey($name) -and $regMem[$name] -gt 0) { $vram = $regMem[$name]; $src = 'kayıt defteri (qwMemorySize)' }
        elseif ($vc.AdapterRAM) { $vram = [double]$vc.AdapterRAM; $src = 'WMI (4 GB ile sınırlı olabilir)' }
        $vendor = 'Diğer'
        if ($name -match 'NVIDIA|GeForce|Quadro|RTX|GTX') { $vendor = 'NVIDIA' }
        elseif ($name -match 'AMD|Radeon|ATI') { $vendor = 'AMD' }
        elseif ($name -match 'Intel') { $vendor = 'Intel' }
        $gpus += [pscustomobject]@{ Name = $name; Vendor = $vendor; Driver = [string]$vc.DriverVersion; VramBytes = $vram; VramSource = $src
            Mode = ("{0}x{1} @ {2} Hz" -f $vc.CurrentHorizontalResolution, $vc.CurrentVerticalResolution, $vc.CurrentRefreshRate) }
    }
    $r.Gpus = $gpus
    $cand = @($gpus | Where-Object { $_.Name -notmatch 'Basic|Remote|Virtual|Parsec|Meta|Mirage|Indirect' })
    if ($cand.Count -eq 0) { $cand = $gpus }
    $main = $cand | Sort-Object -Property @{ Expression = { if ($_.Vendor -in 'NVIDIA', 'AMD') { 1 } else { 0 } }; Descending = $true }, @{ Expression = { [double]$_.VramBytes }; Descending = $true } | Select-Object -First 1
    # ---- nvidia-smi
    $smiRows = @(); $smiPath = ''
    $cmd = Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue
    if ($cmd) { $smiPath = $cmd.Source }
    if (-not $smiPath) {
        foreach ($c in @("$env:SystemRoot\System32\nvidia-smi.exe", "$env:ProgramFiles\NVIDIA Corporation\NVSMI\nvidia-smi.exe")) { if (Test-Path -LiteralPath $c) { $smiPath = $c; break } }
    }
    if ($smiPath) {
        try {
            $psi = New-Object Diagnostics.ProcessStartInfo
            $psi.FileName = $smiPath
            $psi.Arguments = '--query-gpu=name,memory.total,memory.used,driver_version,temperature.gpu,power.limit --format=csv,noheader,nounits'
            $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
            $p = [Diagnostics.Process]::Start($psi)
            $t = $p.StandardOutput.ReadToEndAsync()
            if ($p.WaitForExit(8000)) {
                foreach ($line in ($t.Result -split '\r?\n')) {
                    if (-not $line.Trim()) { continue }
                    $f = $line.Split(',') | ForEach-Object { $_.Trim() }
                    if ($f.Count -ge 4) {
                        $smiRows += [pscustomobject]@{ Name = $f[0]; MemTotalMB = $f[1]; MemUsedMB = $f[2]; Driver = $f[3]
                            TempC = $(if ($f.Count -gt 4) { $f[4] } else { '' }); PowerW = $(if ($f.Count -gt 5) { $f[5] } else { '' }) }
                    }
                }
            } else { try { $p.Kill() } catch { } }
        } catch { }
    }
    $r.Smi = $smiRows; $r.SmiPath = $smiPath
    # ---- NVIDIA shader yigini (surucu ayari 0x001ABC0F): GTA6.exe nv-profile okur (yonetici gerekmez)
    $r.NvHeap = $null
    $gexe = Join-Path $Root 'bin\GTA6.exe'
    if ($smiPath -and (Test-Path -LiteralPath $gexe)) {
        try {
            $psi = New-Object Diagnostics.ProcessStartInfo
            $psi.FileName = $gexe; $psi.Arguments = 'nv-profile --lang en'; $psi.WorkingDirectory = (Split-Path $gexe)
            $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
            $p = [Diagnostics.Process]::Start($psi)
            $t = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync()
            if ($p.WaitForExit(10000)) {
                $line = (($t.Result + "`n" + $e.Result) -split '\r?\n') | Where-Object { $_ -match '^GTA6\.exe:' } | Select-Object -First 1
                if ($line) {
                    $mb = 0
                    if ($line -match 'not set') { $mb = 512 } elseif ($line -match '(\d{3,5})\s*MiB') { $mb = [int]$Matches[1] }
                    $r.NvHeap = [pscustomobject]@{ Mb = $mb; Line = [string]$line }
                }
            } else { try { $p.Kill() } catch { } }
        } catch { }
    }
    # NVIDIA ise nvidia-smi bellegi daha dogru olabilir: ana kartta kayit defteri yoksa onu kullan
    if ($main -and $smiRows.Count -gt 0 -and $main.Vendor -eq 'NVIDIA') {
        $mm = $smiRows | Where-Object { $_.Name -eq $main.Name } | Select-Object -First 1
        if (-not $mm) { $mm = $smiRows | Select-Object -First 1 }
        $mb = 0.0
        if ($mm -and [double]::TryParse($mm.MemTotalMB, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$mb) -and $mb -gt 0) {
            if (-not $main.VramBytes -or $main.VramBytes -le 4.1GB) { $main.VramBytes = $mb * 1MB; $main.VramSource = 'nvidia-smi' }
        }
    }
    $r.MainGpu = $main
    # ---- islemci
    $cpus = @(Get-CimInstance Win32_Processor)
    if ($cpus.Count -gt 0) {
        $r.Cpu = [pscustomobject]@{
            Name = ([string]$cpus[0].Name).Trim()
            Cores = ($cpus | Measure-Object NumberOfCores -Sum).Sum
            Threads = ($cpus | Measure-Object NumberOfLogicalProcessors -Sum).Sum
            MaxMHz = $cpus[0].MaxClockSpeed
        }
    }
    # ---- bellek, sayfa dosyasi, isletim sistemi
    $os = Get-CimInstance Win32_OperatingSystem
    if ($os) {
        $r.Ram = [pscustomobject]@{ TotalGB = [math]::Round($os.TotalVisibleMemorySize / 1MB, 1); FreeGB = [math]::Round($os.FreePhysicalMemory / 1MB, 1)
            VirtTotalGB = [math]::Round($os.TotalVirtualMemorySize / 1MB, 1); VirtFreeGB = [math]::Round($os.FreeVirtualMemory / 1MB, 1) }
        $r.Os = ('{0} (derleme {1})' -f $os.Caption, $os.BuildNumber)
    }
    $pf = @()
    foreach ($x in @(Get-CimInstance Win32_PageFileUsage)) {
        $pf += [pscustomobject]@{ Name = [string]$x.Name; AllocMB = $x.AllocatedBaseSize; UsedMB = $x.CurrentUsage; PeakMB = $x.PeakUsage }
    }
    $r.PageFiles = $pf
    $r.PageAuto = [bool](Get-CimInstance Win32_ComputerSystem).AutomaticManagedPagefile
    # ---- oyun klasoru ve cache diski
    $gdFile = Join-Path $Root 'game-dir.txt'
    $gameDir = ''
    if (Test-Path -LiteralPath $gdFile) {
        $first = Get-Content -LiteralPath $gdFile -TotalCount 1 -Encoding UTF8
        if ($first) { $gameDir = ([string]$first).Trim([char]0xFEFF).Trim() }
    }
    $r.GameDir = $gameDir
    $r.GameDrive = if ($gameDir) { Get-DriveKind $gameDir } else { $null }
    $cacheResolved = if ($CacheDir -and $CacheDir -ne 'default') { $CacheDir } else { Join-Path $Root 'cache' }
    $r.CacheDir = $cacheResolved
    $r.CacheDrive = Get-DriveKind $cacheResolved
    $r.PackageDrive = Get-DriveKind $Root
    $r.GameCheck = $null
    if (Get-Command Test-GameFiles -ErrorAction SilentlyContinue) { $r.GameCheck = Test-GameFiles $gameDir }
    return [pscustomobject]$r
}

function Format-GB($bytes) {
    if ($null -eq $bytes -or $bytes -le 0) { return 'okunamadı' }
    return ('{0:N1} GB' -f ($bytes / 1GB))
}

function Get-DriveText($d) {
    if (-not $d) { return 'oyun klasörü bilinmiyor' }
    $t = ''
    if ($d.Letter) { $t = "$($d.Letter): - " }
    $t += $d.Kind
    if ($null -ne $d.FreeGB) { $t += (" - {0:N0} GB boş / {1:N0} GB" -f $d.FreeGB, $d.SizeGB) }
    return $t
}

function Format-SystemReport($Sys) {
    $L = New-Object System.Collections.ArrayList
    if (-not $Sys) { return @('Sistem analizi yok.') }
    foreach ($g in $Sys.Gpus) {
        [void]$L.Add(("Ekran kartı: {0}  |  VRAM {1}  |  sürücü {2}  |  {3}" -f $g.Name, (Format-GB $g.VramBytes), $g.Driver, $g.VramSource))
    }
    foreach ($s in $Sys.Smi) {
        [void]$L.Add(("nvidia-smi: {0}  |  bellek {1} MB (kullanılan {2} MB)  |  sürücü {3}  |  {4} C" -f $s.Name, $s.MemTotalMB, $s.MemUsedMB, $s.Driver, $s.TempC))
    }
    if ($Sys.Cpu) { [void]$L.Add(("İşlemci: {0}  |  {1} çekirdek / {2} iş parçacığı  |  {3} MHz" -f $Sys.Cpu.Name, $Sys.Cpu.Cores, $Sys.Cpu.Threads, $Sys.Cpu.MaxMHz)) }
    if ($Sys.Ram) { [void]$L.Add(("RAM: toplam {0:N1} GB, boş {1:N1} GB" -f $Sys.Ram.TotalGB, $Sys.Ram.FreeGB)) }
    foreach ($p in $Sys.PageFiles) { [void]$L.Add(("Sayfa dosyası: {0}  |  ayrılan {1} MB, kullanılan {2} MB" -f $p.Name, $p.AllocMB, $p.UsedMB)) }
    if ($Sys.PageFiles.Count -eq 0) { [void]$L.Add('Sayfa dosyası: yok') }
    [void]$L.Add(("Oyun klasörü: {0}  |  {1}" -f $(if ($Sys.GameDir) { $Sys.GameDir } else { '(game-dir.txt yok)' }), (Get-DriveText $Sys.GameDrive)))
    [void]$L.Add(("Cache klasörü: {0}  |  {1}" -f $Sys.CacheDir, (Get-DriveText $Sys.CacheDrive)))
    $gc = $Sys.GameCheck
    if ($gc -and $gc.Exists) {
        if (@($gc.Broken).Count -eq 0) { [void]$L.Add(("Oyun dosyaları: kırık bağlantı yok ({0} klasör), oyunun exe'si {1}{2}" -f $gc.Dirs, $(if ($gc.ExeOk) { 'var' } else { 'YOK' }), $(if (@($gc.Missing).Count) { ', EKSIK: ' + (@($gc.Missing) -join ', ') + ' (klasor yanlis)' } else { '' }))) }
        foreach ($b in @($gc.Broken)) { [void]$L.Add(("Oyun dosyaları: KIRIK BAĞLANTI {0} -> {1}" -f $b.Path, $(if ($b.Target) { $b.Target } else { '(hedef okunamadı)' }))) }
    } elseif ($gc -and $gc.Ran) { [void]$L.Add("Oyun dosyaları: oyun klasörü yok: $($gc.GameDir)") }
    if ($Sys.Os) { [void]$L.Add("Windows: $($Sys.Os)") }
    return $L.ToArray()
}

# =====================================================================================================
#  Hazir ayarlar ve oneri
# =====================================================================================================
function Get-GpuTraits($Sys) {
    $t = @{ Name = ''; Nvidia = $false; Rtx = $false; Rtx40 = $false; Amd = $false; VramGB = 0.0; Known = $false }
    if ($Sys -and $Sys.MainGpu) {
        $g = $Sys.MainGpu
        $t.Name = [string]$g.Name; $t.Known = $true
        $t.Nvidia = ($g.Vendor -eq 'NVIDIA'); $t.Amd = ($g.Vendor -eq 'AMD')
        $t.Rtx = ($g.Name -match 'RTX')
        $t.Rtx40 = ($g.Name -match 'RTX\s*[A-Za-z ]*\s*(4|5)\d{3}')
        if ($g.VramBytes) { $t.VramGB = [math]::Round([double]$g.VramBytes / 1GB, 1) }
    }
    return $t
}

# ---- Ray tracing kalitesi: oyunun RT ayarlarini (F10) birlikte ayarlayan hazir secenekler -------------------------------
$script:RtKeys = @('rt_directional_shadows', 'rt_local_shadows', 'rt_lod_light_shadows', 'rt_dynamic_shadows', 'bvh_quality')
$script:RtPresets = [ordered]@{
    # Lamba gölgeleri (rt_local_shadows) medium ve üstünde 32 kanallı kartlarda (RTX 30 ...) kare kare
    # bozulabiliyordu; oyunun kendi Series S değeri low. Yalnız Yüksek ve Ultra yükseltir.
    low    = @{ Label = 'Düşük (en çok FPS)'; Values = @('medium', 'low', 'off', 'on', 'low') }
    medium = @{ Label = 'Orta'; Values = @('medium', 'low', 'on', 'on', 'medium') }
    high   = @{ Label = 'Yüksek'; Values = @('high', 'medium', 'on', 'on', 'high') }
    ultra  = @{ Label = 'Ultra'; Values = @('ultra', 'high', 'on', 'on', 'ultra') }
    console = @{ Label = 'Konsol (oyunun kendi)'; Values = @('default', 'default', 'default', 'default', 'default') }
}

# ---- Bu bilgisayara göre otomatik ayar ("auto") --------------------------------------------------------------------------
# Kartın gücü RTX 3060'a göre (3060 = 1.0; oyunlardaki genel sıralama, yaklaşık). Adı tanınmayan kart belleğinden tahmin edilir.
$script:GpuPower = @(
    @('RTX\s*5090', 4.2), @('RTX\s*4090', 3.3), @('RTX\s*5080', 2.8), @('RTX\s*4080', 2.5), @('RTX\s*5070\s*Ti', 2.5), @('RTX\s*4070\s*Ti', 2.0), @('RTX\s*5070', 2.0)
    @('RTX\s*4070\s*S', 1.9), @('RTX\s*4070', 1.65), @('RTX\s*5060\s*Ti', 1.5), @('RTX\s*4060\s*Ti', 1.35), @('RTX\s*5060', 1.3), @('RTX\s*4060', 1.1), @('RTX\s*(5050|4050)', 0.85)
    @('RTX\s*3090', 1.95), @('RTX\s*3080', 1.75), @('RTX\s*3070\s*Ti', 1.45), @('RTX\s*3070', 1.35), @('RTX\s*3060\s*Ti', 1.25), @('RTX\s*3060', 1.0), @('RTX\s*3050', 0.65)
    @('RTX\s*2080\s*Ti', 1.35), @('RTX\s*2080', 1.1), @('RTX\s*2070', 0.95), @('RTX\s*2060', 0.8), @('GTX\s*1080\s*Ti', 0.95), @('GTX\s*1080', 0.75), @('GTX\s*(1070|1660)', 0.6), @('GTX', 0.4)
    @('RX\s*9070\s*XT', 2.4), @('RX\s*9070', 2.1), @('RX\s*9060', 1.3), @('RX\s*7900\s*XTX', 2.7), @('RX\s*7900\s*XT', 2.3), @('RX\s*7900', 1.9), @('RX\s*7800', 1.7), @('RX\s*7700', 1.45), @('RX\s*7600', 1.05)
    @('RX\s*69\d0', 1.9), @('RX\s*6800\s*XT', 1.8), @('RX\s*6800', 1.55), @('RX\s*67\d0', 1.2), @('RX\s*66\d0\s*XT', 1.0), @('RX\s*66\d0', 0.85), @('RX\s*6[45]\d0', 0.4), @('RX\s*5700', 0.9), @('RX\s*5[56]\d0', 0.6)
    @('Arc.*B5[78]0', 1.0), @('Arc.*A7[57]0', 0.9), @('Arc', 0.4)
)
function Get-GpuPower([string]$Name, [double]$VramGB) {
    $p = 0.0
    foreach ($r in $script:GpuPower) { if ($Name -match $r[0]) { $p = [double]$r[1]; break } }
    if ($p -le 0) { $p = if ($VramGB -ge 15) { 1.5 } elseif ($VramGB -ge 11) { 1.0 } elseif ($VramGB -ge 7.5) { 0.8 } else { 0.4 } }
    if ($Name -match 'Laptop|Mobile|Max-Q') { $p *= 0.75 }
    return $p
}

# Bir gerçek karenin süresi (ms), 2x kare üretimi açıkken: RTX 3060 ile Vice City'de ölçülen noktalar (Series X ayarları,
# 2026-12-24): 960p çizim 56 ms (18 FPS), 1440p çizim ~79 ms. Arası düz çizgi, kartın gücüne bölünür; işlemci yüzünden
# 22 ms'nin altına inmez. Kaba tahmindir: ağaçlık yerlerde 3060 14 FPS'ye indi.
function Get-AutoFrameMs([double]$Pixels, [double]$Power) { return [math]::Max(22.0, (36.8 + 10.7 * $Pixels / 921600.0) / $Power) }

# Görüntü: şehirde 17 gerçek FPS'nin altına inmeyen en büyük boyut, kare üretimi onu ekranda ikiye katlar. Sistem: RAM, ekran kartı
# belleği, işlemci ve disklere göre yeni tasarruf ayarları (hiçbiri görüntüyü değiştirmez; bizim 16 GB'lık bilgisayarda denendi).
function Get-AutoPlan($Sys, $Traits, [bool]$Wide10 = $false) {
    $why = New-Object System.Collections.ArrayList
    $vram = [double]$Traits.VramGB
    $power = Get-GpuPower ([string]$Traits.Name) $vram
    $ram = if ($Sys -and $Sys.Ram) { [double]$Sys.Ram.TotalGB } else { 16.0 }
    $threads = if ($Sys -and ($Sys.PSObject.Properties.Name -contains 'Cpu') -and $Sys.Cpu) { [int]$Sys.Cpu.Threads } else { 12 }
    # boyutlar: çıkış, çizilen genişlik x yükseklik (kalite modu 2/3), gereken bellek
    $sizes = @(
        @{ Out = '3840x2160'; W = 2560; H = 1440; Room = 11.5; Name = '4K' }
        @{ Out = $(if ($Wide10) { '2560x1600' } else { '2560x1440' }); W = 1707; H = $(if ($Wide10) { 1067 } else { 960 }); Room = 9.5; Name = '1440p' }
        @{ Out = $(if ($Wide10) { '1920x1200' } else { '1920x1080' }); W = 1280; H = $(if ($Wide10) { 800 } else { 720 }); Room = 0; Name = '1080p' }
    )
    $pick = $null
    foreach ($s in $sizes) {
        $ms = Get-AutoFrameMs ($s.W * $s.H) $power
        if ($vram -ge $s.Room -and (1000.0 / $ms) -ge 17.0) { $pick = $s; break }
    }
    $mode = 'quality'
    if (-not $pick) {
        # 1080p'yi kalite modunda kaldıramayan kart: aynı çıkış, daha küçük çizim
        $pick = $sizes[2]; $mode = if ($power -ge 0.6) { 'balanced' } else { 'performance' }
    }
    $f = @{ quality = 1.0; balanced = 0.757; performance = 0.5625 }[$mode]
    $ms = Get-AutoFrameMs ($pick.W * $pick.H * $f) $power
    $fps = [math]::Round(1000.0 / $ms)
    $low = ($vram -gt 0 -and $vram -le 6.5)
    $strong = ($power -ge 2.3 -and $vram -ge 15)
    $console = if ($low -or $power -lt 0.6) { 's' } else { 'x' }
    $rtx30 = ([string]$Traits.Name -match 'RTX\s*30\d{2}')
    $int8 = ($rtx30 -and (Test-Path -LiteralPath (Join-Path $script:BinDir 'dlss-int8\dlssg_sm86.dll')))
    $few = ($ram -lt 24); $on = { param($c) if ($c) { '1' } else { '0' } }
    $gen = if ($fps -lt 55) { '2x' } else { 'off' }
    $opt = [ordered]@{
        frame_rate = '60'; console = $console; shadder_tier = 'auto'
        stream_budget = 'tier'; card_budget = 'tier'; kept_mips_mb = 'tier'; arena_keep_mb = 'tier'; anisotropy = 'tier'; rt_minimize_memory = 'tier'; rt_positions_mb = 'tier'; rt_fast_trace = 'tier'
        texture_budget = $(if ($vram -ge 9.5) { 'console' } else { 'tier' })
        dlss_preset = $(if ($Traits.Rtx -and -not $Traits.Rtx40) { 'K' } else { 'default' }); dlss_int8 = (& $on $int8)
        mip_bias = $(if ($low) { 'off' } else { 'auto' }); anisotropy16 = (& $on (-not $low)); ray_reconstruction = '0'; fg_low_latency = '1'; fps_cap_keep = '1'; visual_fixes = '1'
        # 5 iş parçacığı oyunun kendi sayısı: ekran kartının ikinci kuyruğunu açık tutar (RTX 3060 + 6 çekirdekte +%8-11)
        recording_threads = $(if ($Traits.Nvidia -and $threads -le 12) { '5' } else { 'default' })
        # RAM
        ram_lean = (& $on ($ram -lt 31)); memory_saver = (& $on $few); recent_pipelines = (& $on $few); fresh_writes = (& $on $few)
        ssd_heap = (& $on $few); direct_reads = (& $on $few); pipeline_pin = (& $on ($few -and $ram -ge 14)); drawn_preload_low_ram = (& $on ($few -and $ram -ge 14))
        driver_cache_ssd = (& $on $Traits.Nvidia)
        # İkisi de yalnız NVIDIA kartta ölçüldü
        hand_shaders = (& $on $Traits.Nvidia); free_copies = (& $on $Traits.Nvidia)
        known_variants = '1'; amd_fixes = (& $on ([string]$Traits.Name -match 'AMD|Radeon'))
        # Ekran kartı belleği
        vram_pack = (& $on ($vram -le 12.5)); rt_compact = (& $on ($vram -le 12.5)); grow_counts_copies = (& $on ($vram -le 12.5)); trim_list_buffers = (& $on ($vram -le 12.5)); card_reserve = (& $on ($vram -ge 3 -and $vram -le 12.5)); title_heap_high = (& $on ($vram -ge 3 -and $vram -le 12.5))
    }
    $f10 = [ordered]@{ resolution = $pick.Out; display_mode = 'borderless'; upscaler = $(if ($Traits.Rtx) { 'dlss' } else { 'fsr' }); upscaler_mode = $mode; upscaler_sharpening = 'default'
        frame_generation = $gen; frame_generator = $(if ($Traits.Rtx40 -or $int8) { 'dlss' } else { 'fsr' }); reflex = $(if ($Traits.Nvidia) { 'on' } else { 'off' })
        texture_detail = $(if ($low) { '1 level down' } else { 'full' }); motion_blur = 'off' }
    if ($strong) { foreach ($k in 'global_illumination_quality', 'reflection_quality', 'particle_quality', 'water_quality', 'directional_shadow_quality') { $f10[$k] = 'high' } }
    $gpuText = if ($Traits.Known) { "$($Traits.Name)$(if ($vram -gt 0) { ', {0:N0} GB' -f $vram })" } else { 'Ekran kartı henüz tanınmadı' }
    [void]$why.Add(("{0}: {1} çıkış, {2} modu, Series {3} ayarları{4}." -f $gpuText, $pick.Name, $(@{ quality = 'kalite'; balanced = 'dengeli'; performance = 'performans' }[$mode]), $console.ToUpper(), $(if ($strong) { ', ışık/yansıma/su/gölge yüksek' } else { '' })))
    [void]$why.Add(("Tahmini gerçek FPS şehirde {0} civarı{1}. Kaba tahmindir; ağaçlık yerlerde biraz düşer." -f $fps, $(if ($gen -eq '2x') { ', 2x kare üretimi ekranda yaklaşık ikiye katlar' } else { '' })))
    if ($few) { [void]$why.Add(("RAM {0:N0} GB: oyunun belleğini azaltan ve takılmayı önleyen yeni ayarlar açılır (görüntü aynı kalır)." -f $ram)) }
    elseif ($ram -lt 31) { [void]$why.Add(("RAM {0:N0} GB: tekrarlı kopyalar RAM'de tutulmaz." -f $ram)) }
    if ($vram -gt 0 -and $vram -le 12.5) { [void]$why.Add('Ekran kartı belleği tasarrufu açılır; dokulara yer kalır.') }
    return [pscustomobject]@{ Opt = $opt; F10 = $f10; Reasons = $why.ToArray(); Fps = $fps; Power = $power }
}

# İlk açılış: options.ini yeni oluştuysa (auto_setup = 1) analiz bitince bu bilgisayarın ayarı bir kez kendiliğinden yazılır.
# Eski kurulumlarda bu satır yoktur; oyuncunun kendi seçtiği ayarlara dokunulmaz.
function Set-FirstRunAuto {
    if ([string]$script:St.OptCur['auto_setup'] -ne '1' -or -not $script:Sys -or -not $script:Sys.MainGpu) { return $false }
    $p = $script:Presets | Where-Object { $_.Id -eq 'auto' } | Select-Object -First 1
    if (-not $p) { return $false }
    $res = Resolve-Preset $p $script:Schema $script:St.F10Cur $script:St.OptCur
    foreach ($c in $res.Changes) { if ($c.Kind -eq 'f10') { $script:St.F10Cur[$c.Key] = $c.New } else { $script:St.OptCur[$c.Key] = $c.New } }
    $script:St.OptCur['auto_setup'] = '0'
    return $true
}

function Get-Presets($Traits, $Sys = $null) {
    $up = if ($Traits.Rtx) { 'dlss' } else { 'fsr' }
    # MFG Unlocker (Calisma dosyalari) downloaded and on: DLSS frame generation on RTX 30/20 too.
    $mfg = $script:St -and [string]$script:St.OptCur['mfg_unlocker'] -eq '1' -and (Test-Path -LiteralPath (Join-Path $script:BinDir 'mfg\MFGUnlocker.dll'))
    # DLSS INT8 (bin\dlss-int8) gives RTX 30 DLSS frame generation without MFG Unlocker, as MFG does for the presets.
    $mfg = $mfg -or ($script:St -and [string]$script:St.OptCur['dlss_int8'] -eq '1' -and (Test-Path -LiteralPath (Join-Path $script:BinDir 'dlss-int8\dlssg_sm86.dll')))
    $fg = if ($Traits.Rtx40 -or $mfg) { 'dlss' } else { 'fsr' }
    $rf = if ($Traits.Nvidia) { 'on' } else { 'off' }
    $lowVram = ($Traits.VramGB -gt 0 -and $Traits.VramGB -le 6)
    $tex = if ($lowVram) { '1 level down' } else { 'full' }
    $upName = if ($Traits.Rtx) { 'NVIDIA DLSS (kartın RTX)' } else { 'AMD FSR (kartında DLSS yok, FSR her kartta çalışır)' }
    $fgName = if ($Traits.Rtx40) { 'DLSS kare üretimi (RTX 40/50)' } elseif ($mfg) { 'DLSS kare üretimi (MFG Unlocker açık)' } else { 'FSR kare üretimi (kartın DLSS kare üretimini desteklemiyor; MFG Unlocker ile açılır)' }
    $common = "Yükseltici: $upName. Kare üretici: $fgName. "
    # Patates'in kıstığı, çizilen nesne sayısını belirleyen ayarlar: öbür hazır ayarlarda oyunun kendi değerine döner.
    $drawsDefault = [ordered]@{ object_detail_distance = 'default'; small_cull_threshold = 'default'; vehicle_lod_bias = 'default'; vehicle_hd_count = 'default'
        grass_lod = 'default'; tree_quality = 'default'; imposter_quality = 'default'; shadow_long_shadows = 'default'; decoration_texture_shift = 'default' }
    $texQ = if ($lowVram) { 'medium' } else { 'high' }
    $list = @(
        [pscustomobject]@{ Id = 'smart'; Title = 'En iyi görüntü, en yüksek FPS'
            Desc = 'Ekran kartının boşta kalan gücünü görüntüye verir: yükseltici kalite modunda, dokular, ışık, yansıma, su ve efektler yüksek. FPS''i belirleyen ayarlara (mesafe, gölge, ayna) dokunmaz.'
            Detail = $common + 'Kartın gücünü netliğe ve efektlere verir: görüntü kalite modunda (%67 boyutta) çizilir, dokular yüksek, küresel aydınlatma, yansıma, parçacık ve su yüksek, hacimsel efektler orta. Çizilen nesne sayısını artıran ayarlar (nesne mesafesi, gölgeler, aynalar) orta/düşük kalır, kare üretimi 2x açık. FPS en fazla birkaç kare düşer; ağır sahnelerde ekran kartı zayıfsa daha çok. Kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60' }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'quality'; upscaler_sharpening = '0.3'; frame_generation = '2x'; frame_generator = $fg
                reflex = $rf; texture_detail = $tex; texture_quality = $texQ; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'medium'; local_shadow_quality = 'medium'; global_illumination_quality = 'high'
                reflection_quality = 'high'; volumetrics_quality = 'medium'; particle_quality = 'high'; water_quality = 'high'; mirror_quality = 'low' } }
        [pscustomobject]@{ Id = 'natural'; Title = 'Doğal görüntü (vodka öncesi)'
            Desc = 'Yapay zekâ yumuşatması olmadan, eski hamlığında net görüntü: yükseltici kalite modunda, FSR kare üretimi 2x, ışık ve yansıma yüksek, uzaktaki dokular net. FPS çok düşmez.'
            Detail = $common.Replace($fgName, 'FSR kare üretimi (doğal görüntü için DLSS yerine)') + 'Vodka ve MFG gelmeden önceki görüntü: DLSS kalite modunda (%67 boyutta) çizilir; ara kareleri FSR üretir (DLSS kare üretiminin yapay zekâ ara kareleri, düşük FPS''te görüntüyü boyanmış gibi yumuşatıyordu), MFG kilidi kapanır. RTX 20/30 kartlarda DLSS modeli K (daha az yumuşatma; larp v1.4''ün bu kartlardaki varsayılanı). Küresel aydınlatma, yansıma, parçacık ve su yüksek, güneş gölgesi ve hacimsel efektler orta. Çamur görüntüye karşı: doku akışı yüksek, uzak dokular bir kademe uzağa kadar net, uzak nesne modelleri iyi, 16x filtre ve net dokular açık; bunlar ekran kartı belleği kullanır, FPS''i neredeyse etkilemez. Kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60'; mfg_unlocker = '0'; dlss_preset = $(if ($Traits.Rtx -and -not $Traits.Rtx40) { 'K' } else { 'default' }) }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'quality'; upscaler_sharpening = '0.3'; frame_generation = '2x'; frame_generator = 'fsr'
                reflex = $rf; texture_detail = $tex; texture_quality = $texQ; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'medium'; local_shadow_quality = 'medium'; global_illumination_quality = 'high'
                reflection_quality = 'high'; volumetrics_quality = 'medium'; particle_quality = 'high'; water_quality = 'high'; mirror_quality = 'low'
                texture_streaming_quality = $(if ($lowVram) { 'default' } else { 'high' }); imposter_quality = 'high'
                texture_distance_distant = $(if ($lowVram) { 'default' } else { '3' }) } }
        [pscustomobject]@{ Id = 'console'; Title = 'Konsol birebir (Xbox)'
            Desc = 'Xbox''ta nasıl görünüyorsa öyle: oyunun kendi görüntü büyütücüsü ve kenar yumuşatması, bütün grafik ayarları oyunun seçtiği Series S/X değerinde, DLSS, kare üretimi ve PC eklemeleri kapalı, 30 FPS.'
            Detail = 'Portun eklediği her şey kapanır, oyun konsolda ne seçiyorsa o çizilir: oyunun kendi büyütücüsü (çıkışın 2/3''ünde çizip kendi TAA''sıyla büyütür) ve keskinleştirmesi, hareket bulanıklığı açık (oyunun kendi değeri), gölge, ışık, yansıma, ray tracing, mesafe ve doku ayarları Series S ya da X profilinin kendi değerleri. DLSS, FSR, kare üretimi, MFG kilidi, 16x filtre, net dokular ve Ray Reconstruction kapalı; kare hızı konsoldaki gibi 30. Yalnız portun hata düzeltmeleri açık kalır (güneş gölgesindeki siyah kareler gibi, konsolda olmayan bozukluklar). Konsol profilini (Series S / X) Oyna sayfasından seçin: X daha yüksek ayarlar demek.'
            Opt = [ordered]@{ frame_rate = '30'; mfg_unlocker = '0'; dlss_preset = 'default' }
            F10 = [ordered]@{ upscaler = 'off'; upscaler_mode = 'default'; upscaler_sharpening = 'default'; frame_generation = 'off'
                reflex = $rf; texture_detail = 'full'; texture_quality = 'default'; motion_blur = 'default'; taa = 'default'
                directional_shadow_quality = 'default'; local_shadow_quality = 'default'; global_illumination_quality = 'default'
                reflection_quality = 'default'; volumetrics_quality = 'default'; particle_quality = 'default'; water_quality = 'default'; mirror_quality = 'default'
                texture_streaming_quality = 'default'; texture_distance_distant = 'default'; texture_upgrades_a_frame = 'default'; pom_quality = 'default'
                vehicle_texture_limit = 'default'; weapon_texture_limit = 'default'; scaling_mode = 'default' } }
        [pscustomobject]@{ Id = 'fps'; Title = 'En yüksek FPS'
            Desc = 'Yükseltici performans modunda, kare üretimi 2x, gölge ve efektler orta. En akıcı oyun; netlik biraz düşer.'
            Detail = $common + 'Oyun görüntüyü yarı çözünürlükte çizip büyütür (en çok FPS), araya kare üretilir, hareket bulanıklığı kapanır; gölge, yansıma ve hacimsel efektler orta/düşük olur. Belleği az kullanır, takılmayı azaltır. Kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60' }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'performance'; upscaler_sharpening = '0.3'; frame_generation = '2x'; frame_generator = $fg
                reflex = $rf; texture_detail = $tex; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'medium'; local_shadow_quality = 'medium'; global_illumination_quality = 'medium'
                reflection_quality = 'medium'; volumetrics_quality = 'low'; particle_quality = 'medium'; water_quality = 'medium'; mirror_quality = 'low' } }
        [pscustomobject]@{ Id = 'balanced'; Title = 'Dengeli'
            Desc = 'Yükseltici dengeli modda, kare üretimi 2x, güneş gölgeleri yüksek, diğer efektler orta. Çoğu bilgisayar için iyi başlangıç.'
            Detail = $common + 'Görüntü dengeli modda (%58 boyutta) çizilip büyütülür: FPS ile netlik arasında orta yol. Kare üretimi 2x, güneş gölgeleri yüksek, diğer efektler orta. Kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60' }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'balanced'; upscaler_sharpening = '0.3'; frame_generation = '2x'; frame_generator = $fg
                reflex = $rf; texture_detail = $tex; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'high'; local_shadow_quality = 'medium'; global_illumination_quality = 'medium'
                reflection_quality = 'medium'; volumetrics_quality = 'medium'; particle_quality = 'medium'; water_quality = 'medium'; mirror_quality = 'medium' } }
        [pscustomobject]@{ Id = 'quality'; Title = 'Görüntü kalitesi'
            Desc = 'Yükseltici kalite modunda, kare üretimi kapalı, tam doku, yüksek gölge ve yansıma, hareket bulanıklığı açık. Güçlü bilgisayarlar için.'
            Detail = $common + 'Görüntü kalite modunda (%67 boyutta) çizilir: en net görüntü. Kare üretimi kapatılır (ara kare sanal görüntü artefaktı olmasın), dokular tam, gölge/yansıma/su/efektler yüksek, hareket bulanıklığı açık. FPS belirgin düşer; kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60' }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'quality'; upscaler_sharpening = '0.2'; frame_generation = 'off'
                reflex = $rf; texture_detail = 'full'; motion_blur = 'on'; taa = '1'
                directional_shadow_quality = 'high'; local_shadow_quality = 'high'; global_illumination_quality = 'high'
                reflection_quality = 'high'; volumetrics_quality = 'high'; particle_quality = 'high'; water_quality = 'high'; mirror_quality = 'high' } }
        [pscustomobject]@{ Id = 'weak'; Title = 'Zayıf bilgisayar'
            Desc = '720p çıkış, 30 FPS sınırı, dokular 2 seviye düşük, gölge ve efektler en düşük, kare üretimi kapalı. Takılmayı en aza indirir.'
            Detail = $common + 'Çıkış çözünürlüğü 1280x720 olur, yükseltici kalite modunda çalışır; dokular 2 seviye düşürülür (ekran kartı belleğini çok rahatlatır), bütün gölge/yansıma/su/efektler en düşük olur, kare üretimi ve Reflex kapalı. Kare hızı 30 ile sabitlenir: akıcılıktan çok takılmasızlık hedeflenir.'
            Opt = [ordered]@{ frame_rate = '30' }
            F10 = [ordered]@{ resolution = '1280x720'; upscaler = $up; upscaler_mode = 'quality'; upscaler_sharpening = '0.4'; frame_generation = 'off'
                reflex = 'off'; texture_detail = '2 levels down'; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'low'; local_shadow_quality = 'low'; global_illumination_quality = 'low'
                reflection_quality = 'low'; volumetrics_quality = 'low'; particle_quality = 'low'; water_quality = 'low'; mirror_quality = 'low' } }
        [pscustomobject]@{ Id = 'potato'; Title = 'Patates'
            Desc = 'Her şey en düşükte, tek amaç FPS: uzaktaki ve küçük nesneler çizilmez, araçlar sade, gölgeler kısa. Görüntü çirkinleşir; kalabalık sahnelerde en çok FPS kazandıran ayar.'
            Detail = $common + 'Bu portta FPS''i ekrana çizilen nesne sayısı belirliyor (işlemci). Patates bu sayıyı kısar: ayrıntılı nesnelerin mesafesi en kısaya (0.25), küçük nesneler hiç çizilmez, araçlar en sade modelde, çim ve ağaçlar en düşük, uzun gölgeler kapalı, bütün gölge, yansıma, su ve efektler en düşük, dokular bir seviye düşük. Yükseltici performans modunda, kare üretimi 2x açık. Bu ayarların bir kısmı oyunda henüz denenmedi (F10''un denenmemiş bölümü): bir tur oynayıp launcher''ın ölçtüğü FPS''e bak. Öbür hazır ayarlardan biri bunları geri alır. Kare hızı sınırı 60.'
            Opt = [ordered]@{ frame_rate = '60' }
            F10 = [ordered]@{ upscaler = $up; upscaler_mode = 'performance'; upscaler_sharpening = '0.4'; frame_generation = '2x'; frame_generator = $fg
                reflex = $rf; texture_detail = '1 level down'; texture_quality = 'low'; motion_blur = 'off'; taa = '1'
                directional_shadow_quality = 'low'; local_shadow_quality = 'low'; global_illumination_quality = 'low'
                reflection_quality = 'low'; volumetrics_quality = 'low'; particle_quality = 'low'; water_quality = 'low'; mirror_quality = 'low'
                object_detail_distance = '0.25'; small_cull_threshold = '4'; vehicle_lod_bias = '1'; vehicle_hd_count = '1'; grass_lod = '0.25'
                tree_quality = 'low'; imposter_quality = 'low'; shadow_long_shadows = 'off'; decoration_texture_shift = '2' } }
    )
    # the base's own presets (its launcher's 'Performance Presets', values from its Program.cs ApplyPreset and
    # SyncSettingsIni). Their engine settings go through options.ini (shadder_tier: launch.ps1 gives what the base's
    # launcher gives); their picture settings are F10's. Their frame generator is DLSS (with a DLSS INT8 package we
    # do not ship): here DLSS where it can generate (RTX 40/50, or MFG Unlocker on), else FSR, as our presets do.
    $shScreen16x10 = $false
    try { Add-Type -AssemblyName System.Windows.Forms; $sb = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $shScreen16x10 = ($sb.Height -gt 0 -and [math]::Abs($sb.Width / $sb.Height - 1.6) -lt 0.05) } catch { }
    $shUp = if ($Traits.Nvidia) { 'dlss' } else { $up }
    $shRf = if ($Traits.Nvidia) { 'boost' } else { 'off' }
    $shConsole = [ordered]@{ bvh_quality = 'low'; rt_local_shadows = 'low'; rt_directional_shadows = 'default'; rt_lod_light_shadows = 'default'; rt_dynamic_shadows = 'default'
        grass_lod = '0.75'; small_cull_threshold = '1'; shadow_grass_shadows = 'low'; shadow_particle_shadows = 'off'; tree_tessellation_enabled = 'off'
        water_tessellation_quality = 'low'; volumetrics_lighting_quality = 'low'; volumetrics_raymarch_resolution_unclamped = 'off'; deepsurface_quality = 'low'
        fur_display_quality = 'low'; hair_gpu_memory_budget = 'low' }
    $shMaxFps = [ordered]@{ bvh_quality = 'low'; rt_local_shadows = 'low'; rt_directional_shadows = 'low'; rt_lod_light_shadows = 'off'; rt_dynamic_shadows = 'off'
        grass_lod = '0.5'; small_cull_threshold = '2'; shadow_grass_shadows = 'low'; shadow_particle_shadows = 'off'; shadow_long_shadows = 'off'
        tree_tessellation_enabled = 'off'; water_tessellation_quality = 'low'; water_simulation_quality = 'low'; volumetrics_quality = 'low'
        volumetrics_lighting_quality = 'low'; volumetrics_raymarch_resolution_unclamped = 'off'; deepsurface_quality = 'low'; fur_display_quality = 'low'
        hair_gpu_memory_budget = 'low'; hair_simulation_quality = 'low'; pom_quality = 'low' }
    $shStock = [ordered]@{ bvh_quality = 'default'; rt_local_shadows = 'default'; rt_directional_shadows = 'default'; rt_lod_light_shadows = 'default'; rt_dynamic_shadows = 'default' }
    $shTierOpt = [ordered]@{ stream_budget = 'tier'; card_budget = 'tier'; kept_mips_mb = 'tier'; arena_keep_mb = 'tier'; anisotropy = 'tier'; rt_minimize_memory = 'tier'; rt_positions_mb = 'tier'; rt_fast_trace = 'tier' }
    $shDefs = @(
        @{ Id = 'sh6s'; Tier = '6gb_smooth'; Title = 'WERFESR: 6 GB akıcı'; Res = $(if ($shScreen16x10) { '1920x1200' } else { '1920x1080' }); Mode = 'quality'; Sharp = '0.3'; Tex = '1 level down'; Draw = '100%'; Crowd = '85%'; Console = 's'; Preset = 'default'; Look = $shConsole
            Desc = 'Motorun 6 GB önerisi: Series S, DLSS kalite, 2x kare üretimi, doku bütçesi 1850 / kart 4800 MB, dokular bir kademe düşük, 8x filtre, kalabalık ve trafik %85.' }
        @{ Id = 'sh6f'; Tier = '6gb_max_fps'; Title = 'WERFESR: 6 GB en yüksek FPS'; Res = $(if ($shScreen16x10) { '1680x1050' } else { '1920x1080' }); Mode = $(if ($shScreen16x10) { 'quality' } else { 'balanced' }); Sharp = '0.3'; Tex = '1 level down'; Draw = '80%'; Crowd = '75%'; Console = 's'; Preset = 'default'; Look = $shMaxFps
            Desc = 'Motorun en yüksek FPS ayarı: Series S, DLSS dengeli, çizim mesafesi %80, kalabalık ve trafik %75, gölge ve çimler hafif, RT gölgeleri düşük.' }
        @{ Id = 'sh8'; Tier = '8gb_high'; Title = 'WERFESR: 8-12 GB yüksek'; Res = $(if ($shScreen16x10) { '1920x1200' } else { '1920x1080' }); Mode = 'quality'; Sharp = '0.3'; Tex = 'full'; Draw = '100%'; Crowd = '100%'; Console = 'x'; Preset = 'default'; Look = $shConsole
            Desc = 'Motorun 8-12 GB ayarı: Series X görüntüsü, DLSS kalite, 2x kare üretimi, doku bütçesi 3200 MB, tam doku, 16x filtre, kalabalık ve trafik %100.' }
        @{ Id = 'sh16'; Tier = '16gb_ultra'; Title = 'WERFESR: 16 GB+ ultra'; Res = $(if ($shScreen16x10) { '2560x1600' } else { '2560x1440' }); Mode = 'quality'; Sharp = '0.2'; Tex = 'full'; Draw = '100%'; Crowd = '100%'; Console = 'x'; Preset = 'K'; Look = $shStock
            Desc = 'Motorun 16 GB+ ayarı (RTX 4080-5090): 1440p/1600p, Series X''in kendi ultra görüntüsü, DLSS modeli K, sınırsız doku bütçesi, tam donanım RT.' }
    )
    foreach ($d in $shDefs) {
        $f10 = [ordered]@{ resolution = $d.Res; display_mode = 'borderless'; upscaler = $shUp; upscaler_mode = $d.Mode; upscaler_sharpening = $d.Sharp; upscaler_sharpener = 'rcas'
            frame_generation = '2x'; frame_generator = $fg; reflex = $shRf; texture_detail = $d.Tex; motion_blur = 'off'
            depth_of_field = 'on'; vignette = 'on'; aim_vignette = 'on'; dark_edges = 'on'; heat_haze = 'on'
            draw_scale = $d.Draw; crowd_density = $d.Crowd; traffic_density = $d.Crowd }
        foreach ($k in $d.Look.Keys) { $f10[$k] = $d.Look[$k] }
        $opt = [ordered]@{ frame_rate = '60'; console = $d.Console; shadder_tier = $d.Tier; dlss_preset = $d.Preset }
        foreach ($k in $shTierOpt.Keys) { $opt[$k] = $shTierOpt[$k] }
        $list += [pscustomobject]@{ Id = $d.Id; Title = $d.Title; Desc = $d.Desc
            Detail = $common + $d.Desc + ' Bellek ve RT değerleri Motor sekmesinde "Kademe" olarak görünür.'
            Opt = $opt; F10 = $f10 }
    }
    # The consoles' own pictures: every graphics value the title's own for that console, at the console's own render and
    # output sizes (Series S 1280x720 to 1920x1080, the others 2560x1440 to 3840x2160), the console's texture budget. The
    # game is the Xbox one: a PS5 draws what a Series X draws, a PS5 Pro the same with ray-traced shadows and an AI upscaler.
    # At 4K on a 1080p screen each pixel is the mean of four.
    $own = [ordered]@{ resolution = '3840x2160'; display_mode = 'borderless'; upscaler = $up; upscaler_mode = 'quality'; upscaler_sharpening = 'default'; upscaler_sharpener = 'default'
        frame_generation = 'off'; reflex = $rf; texture_detail = 'full'; motion_blur = 'off'; depth_of_field = 'on'; vignette = 'on'; aim_vignette = 'on'; dark_edges = 'on'; heat_haze = 'on'
        draw_scale = '100%'; crowd_density = '100%'; traffic_density = '100%' }
    foreach ($src in ($list | Where-Object { $_.Id -eq 'console' }).F10, $shMaxFps, $shConsole, $drawsDefault) { foreach ($k in $src.Keys) { if (-not $own.Contains($k)) { $own[$k] = 'default' } } }
    $ownDefs = @(
        @{ Id = 'real_s'; Console = 's'; Res = '1920x1080'; Title = 'Gerçek Series S'; Size = '1280x720 çizim, 1920x1080 çıkış'; Rt = @{}; Room = 6
            Desc = 'Series S''in kendi görüntüsü: 720p çizip 1080p''ye büyütür, bütün grafik ayarları ve doku bütçesi oyunun Series S değeri.' }
        @{ Id = 'real_x'; Console = 'x'; Res = '3840x2160'; Title = 'Gerçek Series X'; Size = '2560x1440 çizim, 3840x2160 çıkış'; Rt = @{}; Room = 9
            Desc = 'Series X''in kendi görüntüsü: 1440p çizip 4K''ya büyütür, bütün grafik ayarları ve doku bütçesi oyunun Series X değeri. Çok ağırdır.' }
        @{ Id = 'real_ps5'; Console = 'x'; Res = '3840x2160'; Title = 'PS5 görüntüsü'; Size = '2560x1440 çizim, 3840x2160 çıkış'; Rt = @{}; Room = 9
            Desc = 'PS5, Series X ile aynı boyutta ve neredeyse aynı ayarlarla çizer; oyun dosyaları Xbox sürümü olduğu için Series X değerleri kullanılır. Çok ağırdır.' }
        @{ Id = 'real_pro'; Console = 'x'; Res = '3840x2160'; Title = 'PS5 Pro görüntüsü'; Size = '2560x1440 çizim, 3840x2160 çıkış, ray tracing gölgeler'; Room = 9
            Rt = @{ rt_directional_shadows = 'high'; rt_local_shadows = 'high'; rt_lod_light_shadows = 'on'; rt_dynamic_shadows = 'on' }
            Desc = 'PS5 Pro''nun farkı: 1440p''den 4K''ya yapay zekâ ile büyütme (PSSR yerine kartının yükselticisi) ve ray tracing gölgeler. Deneysel, en ağırı.' }
    )
    foreach ($d in $ownDefs) {
        $f10 = [ordered]@{}
        foreach ($k in $own.Keys) { $f10[$k] = $own[$k] }
        $f10['resolution'] = $d.Res
        foreach ($k in $d.Rt.Keys) { $f10[$k] = $d.Rt[$k] }
        $opt = [ordered]@{ frame_rate = '30'; console = $d.Console; shadder_tier = 'auto'; dlss_preset = $(if ($Traits.Rtx -and -not $Traits.Rtx40) { 'K' } else { 'default' })
            texture_budget = $(if ($Traits.VramGB -gt $d.Room) { 'console' } else { 'tier' }) }
        foreach ($k in $shTierOpt.Keys) { $opt[$k] = $shTierOpt[$k] }
        $list += [pscustomobject]@{ Id = $d.Id; Title = $d.Title; Desc = $d.Desc
            Detail = $common + $d.Desc + " Boyut: $($d.Size). Kare üretimi kapalı, sınır konsoldaki gibi 30 FPS, hareket bulanıklığı kapalı. FPS yetmezse F10'dan yükseltici kipini oyun içinde 'performance' yap: 1080p çizilir, 4K çıkış kalır."
            Opt = $opt; F10 = $f10 }
    }
    # Bu bilgisayara göre: konsolun kendi görüntüsü üzerine Get-AutoPlan'ın seçtikleri.
    $plan = Get-AutoPlan $Sys $Traits $shScreen16x10
    $f10 = [ordered]@{}
    foreach ($k in $own.Keys) { $f10[$k] = $own[$k] }
    foreach ($k in $plan.F10.Keys) { $f10[$k] = $plan.F10[$k] }
    if ($fg -eq 'dlss') { $f10['frame_generator'] = 'dlss' }
    foreach ($k in $script:RtKeys) { $f10[$k] = 'default' }
    $list = @([pscustomobject]@{ Id = 'auto'; Title = 'Otomatik (bu PC)'
        Desc = 'Ekran kartını, RAM''ini, işlemcini ve disklerini inceleyip en güzel görüntüyü akıcı kalacak şekilde seçer; yeni bellek tasarrufu ve takılma ayarlarını da gerektiği kadar açar.'
        Detail = ($plan.Reasons -join ' '); Reasons = $plan.Reasons; Opt = $plan.Opt; F10 = $f10 }) + $list
    # Patates dışındakiler onun kıstığı ayarları oyunun kendi değerine döndürür.
    foreach ($p in $list) { if ($p.Id -ne 'potato') { foreach ($k in $drawsDefault.Keys) { if (-not $p.F10.Contains($k)) { $p.F10[$k] = $drawsDefault[$k] } } } }
    # Yeni özellikler: ray tracing kalitesi (Oyna > Ray tracing kalitesi ile aynı tablo), net dokular (mip_bias),
    # 16x anizotropik filtre ve DLSS Ray Reconstruction (yalnız RTX kartta ve görüntü kalitesinde).
    # Ray Reconstruction stays off in every preset: on a friend's 8 GB RTX 3060 Ti it filled the card's memory and
    # halved the fps. It is a switch on the Oyna page for whoever wants to try it.
    $rr = '0'
    $extra = @{
        smart    = @{ Rt = 'medium';   Opt = [ordered]@{ mip_bias = 'auto';      anisotropy16 = '1'; ray_reconstruction = '0' } }
        natural  = @{ Rt = 'medium'; Opt = [ordered]@{ mip_bias = 'auto';      anisotropy16 = '1'; ray_reconstruction = '0' } }
        console  = @{ Rt = 'console'; Opt = [ordered]@{ mip_bias = 'off';     anisotropy16 = '0'; ray_reconstruction = '0' } }
        fps      = @{ Rt = 'low'; Opt = [ordered]@{ mip_bias = 'auto';      anisotropy16 = '0'; ray_reconstruction = '0' } }
        balanced = @{ Rt = 'medium'; Opt = [ordered]@{ mip_bias = 'auto';      anisotropy16 = '1'; ray_reconstruction = '0' } }
        quality  = @{ Rt = 'high';   Opt = [ordered]@{ mip_bias = 'auto-soft'; anisotropy16 = '1'; ray_reconstruction = $rr } }
        weak     = @{ Rt = 'low';    Opt = [ordered]@{ mip_bias = 'off';       anisotropy16 = '0'; ray_reconstruction = '0' } }
        potato   = @{ Rt = 'low';    Opt = [ordered]@{ mip_bias = 'off';       anisotropy16 = '0'; ray_reconstruction = '0' } }
        sh6s     = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'off'; anisotropy16 = '0'; ray_reconstruction = '0' } }
        sh6f     = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'off'; anisotropy16 = '0'; ray_reconstruction = '0' } }
        sh8      = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'off'; anisotropy16 = '0'; ray_reconstruction = '0' } }
        real_s   = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'auto'; anisotropy16 = '1'; ray_reconstruction = '0' } }
        real_x   = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'auto'; anisotropy16 = '1'; ray_reconstruction = '0' } }
        real_ps5 = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'auto'; anisotropy16 = '1'; ray_reconstruction = '0' } }
        real_pro = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'auto'; anisotropy16 = '1'; ray_reconstruction = '0' } }
        sh16     = @{ Rt = $null; Opt = [ordered]@{ mip_bias = 'off'; anisotropy16 = '0'; ray_reconstruction = '0' } }
    }
    foreach ($p in $list) {
        $e = $extra[$p.Id]
        if (-not $e) { continue }
        # every preset of ours: the 2-buffer swap chain while frame generation runs (no effect without it);
        # the base's presets keep the base's own (no RT level of ours either: their picture sets the RT keys).
        $e.Opt['fg_low_latency'] = $(if ($p.Id -like 'sh*') { '0' } else { '1' })
        if ($e.Rt) {
            $vals = $script:RtPresets[$e.Rt].Values
            for ($i = 0; $i -lt $script:RtKeys.Count; $i++) { $p.F10[$script:RtKeys[$i]] = $vals[$i] }
        }
        foreach ($k in $e.Opt.Keys) { $p.Opt[$k] = $e.Opt[$k] }
    }
    return $list
}

# Hazir ayari su anki degerlere karsi cozer: sadece sema secenekleri; olmayanlar atlanir.
# Başlatma ayarının adı (Native kendi listesinden verir).
function Get-OptLabel([string]$Key) { return $Key }

function Resolve-Preset($Preset, $Schema, $F10Cur, $OptCur) {
    $changes = New-Object System.Collections.ArrayList
    $skipped = New-Object System.Collections.ArrayList
    $same = 0
    foreach ($k0 in $Preset.F10.Keys) {
        $k = [string]$k0
        $v = [string]$Preset.F10[$k0]
        # the base's engine keeps some settings under their older names (lod_scale, tex_lod_scale_lod, ...).
        if (-not $Schema.ByKey.ContainsKey($k) -and $script:RenamedKeys.ContainsKey($k) -and $Schema.ByKey.ContainsKey($script:RenamedKeys[$k])) { $k = $script:RenamedKeys[$k] }
        $s = $Schema.ByKey[[string]$k]
        if (-not $s) { [void]$skipped.Add([pscustomobject]@{ Key = $k; Value = $v; Reason = 'bu oyun sürümünde yok' }); continue }
        if (-not (Test-F10Value $Schema $k $v)) { [void]$skipped.Add([pscustomobject]@{ Key = $k; Value = $v; Reason = 'seçenekler arasında yok' }); continue }
        $old = [string]$F10Cur[$k]
        if ($old -ceq $v) { $same++; continue }
        $t = Get-SettingText $s
        [void]$changes.Add([pscustomobject]@{ Kind = 'f10'; Key = $k; Label = $t.Label; Page = [string]$s.page; Old = $old; New = $v })
    }
    foreach ($k in $Preset.Opt.Keys) {
        $v = [string]$Preset.Opt[$k]
        if (-not (Test-OptValue $k $v)) { [void]$skipped.Add([pscustomobject]@{ Key = $k; Value = $v; Reason = 'geçersiz' }); continue }
        $old = [string]$OptCur[$k]
        if ($old -ceq $v) { $same++; continue }
        $label = switch ($k) { 'frame_rate' { 'Kare hızı (paket ayarı)' } 'mip_bias' { 'DLSS / FSR ile net dokular' } 'anisotropy16' { 'Net uzak zemin (16x filtre)' } 'fg_low_latency' { 'Az gecikmeli kare üretimi' } 'ray_reconstruction' { 'DLSS Ray Reconstruction' } 'shadder_tier' { 'Motor: ekran kartı kademesi' } 'card_budget' { 'Motor: ekran kartı bellek sınırı' } 'dlss_preset' { 'DLSS modeli' } 'texture_budget' { 'Doku bütçesi' } 'console' { 'Konsol görüntüsü' } 'recording_threads' { 'Çizim iş parçacığı sayısı' } 'dlss_int8' { 'RTX 30: DLSS kare üretimi' } default { $d = $script:PerfOptDefs | Where-Object { $_.Key -eq $k } | Select-Object -First 1; if ($d) { $d.Title } else { Get-OptLabel $k } } }
        [void]$changes.Add([pscustomobject]@{ Kind = 'opt'; Key = $k; Label = $label; Page = 'paket'; Old = $old; New = $v })
    }
    return [pscustomobject]@{ Changes = $changes.ToArray(); Skipped = $skipped.ToArray(); Same = $same }
}

function Get-Recommendation($Sys, $Traits) {
    $notes = New-Object System.Collections.ArrayList
    if (-not $Sys) { return [pscustomobject]@{ Id = 'auto'; Reasons = @('Bilgisayarın inceleniyor...'); Notes = @(); Problems = 0 } }
    $problems = 0
    if ($Sys.GameDrive) {
        if ($Sys.GameDrive.Kind -eq 'HDD') { $problems++; [void]$notes.Add(("Oyun klasörü HDD'de ({0}:): dünya yükleme ve doku akıtma yavaş olur; mümkünse SSD'ye taşı." -f $Sys.GameDrive.Letter)) }
        elseif ($Sys.GameDrive.Kind -eq 'SSD') { [void]$notes.Add('Oyun klasörü SSD''de.') }
    } else { [void]$notes.Add('Oyun klasörünün diski bilinmiyor (game-dir.txt yok).') }
    if ($Sys.CacheDrive -and $Sys.CacheDrive.Kind -eq 'HDD') { [void]$notes.Add("Cache klasörü HDD'de: Paket ayarlarından SSD'ye almak açılışı hızlandırır.") }
    return [pscustomobject]@{ Id = 'auto'; Reasons = @((Get-AutoPlan $Sys $Traits).Reasons); Notes = $notes.ToArray(); Problems = $problems }
}

# =====================================================================================================
#  WPF tus adi esleme
# =====================================================================================================
$script:KeyMap = @{
    'Space' = 'Space'; 'Return' = 'Enter'; 'Tab' = 'Tab'; 'Back' = 'Backspace'; 'Escape' = 'Esc'
    'LeftShift' = 'Shift'; 'RightShift' = 'RShift'; 'LeftCtrl' = 'Ctrl'; 'RightCtrl' = 'RCtrl'
    'LeftAlt' = 'Alt'; 'RightAlt' = 'RAlt'; 'Capital' = 'CapsLock'
    'Prior' = 'PageUp'; 'Next' = 'PageDown'; 'End' = 'End'; 'Home' = 'Home'
    'Left' = 'Left'; 'Up' = 'Up'; 'Right' = 'Right'; 'Down' = 'Down'; 'Insert' = 'Insert'; 'Delete' = 'Delete'
    'Oem1' = 'Semicolon'; 'OemPlus' = 'Equals'; 'OemComma' = 'Comma'; 'OemMinus' = 'Minus'; 'OemPeriod' = 'Period'; 'Oem2' = 'Slash'; 'Oem3' = 'Grave'
    'Oem4' = 'LBracket'; 'Oem5' = 'Backslash'; 'Oem6' = 'RBracket'; 'Oem7' = 'Quote'
}
# WPF tusu -> semadaki tus adi; adi olmayan tuslar sanal tus kodundan (0xNN) bulunur. Semada yoksa $null.
function ConvertTo-GameKey([string]$WpfKey) {
    $name = $null
    if ($script:KeyMap.ContainsKey($WpfKey)) { $name = $script:KeyMap[$WpfKey] }
    elseif ($WpfKey -match '^[A-Z]$') { $name = $WpfKey }
    elseif ($WpfKey -match '^D([0-9])$') { $name = $Matches[1] }
    elseif ($WpfKey -match '^NumPad([0-9])$') { $name = 'Num' + $Matches[1] }
    elseif ($WpfKey -match '^F([1-9]|1[0-2])$') { $name = $WpfKey }
    else {
        try {
            $k = [Enum]::Parse([Windows.Input.Key], $WpfKey)
            $vk = [Windows.Input.KeyInterop]::VirtualKeyFromKey($k)
            if ($vk -gt 0) { $name = ('0x{0:X2}' -f $vk) }
        } catch { }
    }
    if ($name -and $script:KeyCanon.ContainsKey($name.ToLowerInvariant())) { return $script:KeyCanon[$name.ToLowerInvariant()] }
    return $null
}
function ConvertTo-GameMouse([string]$Button) {
    switch ($Button) {
        'Left' { return 'Mouse1' } 'Right' { return 'Mouse2' } 'Middle' { return 'Mouse3' }
        'XButton1' { return 'Mouse4' } 'XButton2' { return 'Mouse5' }
    }
    return $null
}

# =====================================================================================================
#  SelfTest
# =====================================================================================================
# ---- Oturumlar, oynama suresi, FPS tahmini, oyun dosyalari, loglar --------------------------------------
# Son oyunun logu oturumlar.csv'ye (oyun acikken degil: log o an yarim). launch.ps1 de oyun kapaninca yazar.
function Initialize-Sessions {
    $script:History = @()
    if (-not $script:HasSessions) { return }
    try { if (-not (Get-GameRunning)) { Update-SessionHistory $script:Root } } catch { Write-Log "oturum kaydi: $($_.Exception.Message)" }
    try { $script:History = @(Read-SessionHistory $script:Root) } catch { $script:History = @() }
}

function Format-Minutes([double]$Min) {
    $m = [int][math]::Round($Min)
    if ($m -lt 60) { return "$m dk" }
    $h = [int][math]::Floor($m / 60); $r = $m % 60
    if ($r -eq 0) { return "$h sa" }
    return "$h sa $r dk"
}

function Format-SessionTime([string]$Start, [string]$Format = 'd MMMM HH:mm') {
    try { return [DateTimeOffset]::Parse($Start, $script:Inv).UtcDateTime.ToLocalTime().ToString($Format, $script:Tr) } catch { return $Start }
}

function Format-FpsRange([double]$Lo, [double]$Hi) {
    $a = [int][math]::Round($Lo); $b = [int][math]::Round($Hi)
    if ($a -ge $b) { return "$b" }
    return "$a-$b"
}

# Bu bilgisayarin parcalari (analiz bitmeden $null: tahmin olcumun donanimini ayni sayar).
function Get-EstimateHw {
    $sys = $script:Sys
    if (-not $sys -or -not $sys.MainGpu) { return $null }
    $t = Get-GpuTraits $sys
    $name = [string]$sys.MainGpu.Name
    $hz = 0; if ([string]$sys.MainGpu.Mode -match '@ (\d+) Hz') { $hz = [int]$Matches[1] }
    return @{ Gpu = $name; VramGB = $t.VramGB; Rtx40 = $t.Rtx40; Rtx50 = ($name -match 'RTX\s*[A-Za-z ]*\s*50\d\d')
        Cpu = $(if ($sys.Cpu) { [string]$sys.Cpu.Name } else { '' }); Threads = $(if ($sys.Cpu) { [string]$sys.Cpu.Threads } else { '' })
        DittoSR = (Test-Path -LiteralPath (Join-Path $script:BinDir 'dittosr\amd_fidelityfx_dx12.dll')); Hz = $hz
        Mfg = (([string]$script:St.OptCur['mfg_unlocker'] -eq '1' -and (Test-Path -LiteralPath (Join-Path $script:BinDir 'mfg\MFGUnlocker.dll'))) -or ([string]$script:St.OptCur['dlss_int8'] -eq '1' -and (Test-Path -LiteralPath (Join-Path $script:BinDir 'dlss-int8\dlssg_sm86.dll')))) }
}

function Get-BasisText($E, [string]$Name) {
    $b = $E.Base
    switch ($E.Basis) {
        'measured' { return ("{0}: bu ayarlarla bu bilgisayarda ölçüldü ({1} oturumu, {2})." -f $Name, (Format-SessionTime $b.start), (Format-Minutes (ConvertTo-SessionNumber $b.minutes))) }
        'scaled' {
            $con = [string]$b.console
            if ($con -and $Name -notmatch " $con$") { return ("{0}: bu ayarlarda ölçüm yok; Series {1} ile {2} oturumunun ölçümünden hesaplandı." -f $Name, $con, (Format-SessionTime $b.start)) }
            return ("{0}: {1} oturumunun ölçümünden, şimdiki ayarlara göre hesaplandı." -f $Name, (Format-SessionTime $b.start))
        }
        default { return '' }
    }
}

function Update-FpsView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('FpsX') -or -not $script:St) { return }
    if (-not $script:HasSessions) {
        $u.FpsX.Text = '?'; $u.FpsS.Text = '?'; $u.FpsNote.Text = 'bin\oturum.ps1 yok: paket eksik çıkarılmış.'; $u.FpsBar.Text = 'Tahmini FPS: ?'; return
    }
    $hw = Get-EstimateHw
    $cap = [string]$script:St.OptCur['frame_rate']
    $set = $script:St.F10Cur
    $ex = Get-FpsEstimate $set $cap 'X' $hw $script:History
    $es = Get-FpsEstimate $set $cap 'S' $hw $script:History
    $last = @($script:History | Sort-Object start | Select-Object -Last 1)
    $lastCon = if ($last.Count) { [string]$last[0].console } else { '' }
    $u.FpsX.Text = Format-FpsRange $ex.ShowLo $ex.ShowHi
    $u.FpsS.Text = Format-FpsRange $es.ShowLo $es.ShowHi
    $u.FpsXSub.Text = ("ortalama {0:0}{1}" -f $ex.ShowMid, $(if ($lastCon -eq 'X') { '  (son oynadığın)' } else { '' }))
    $u.FpsSSub.Text = ("ortalama {0:0}{1}" -f $es.ShowMid, $(if ($lastCon -eq 'S') { '  (son oynadığın)' } else { '' }))
    $p = if ($lastCon -eq 'X') { $ex } else { $es }
    $L = New-Object System.Collections.ArrayList
    if ($es.Basis -eq 'reference') {
        [void]$L.Add('Bu bilgisayarda henüz ölçüm yok: RTX 3060 / Ryzen 5 5500 bir bilgisayarda ölçülenden, senin ekran kartına ve işlemcine göre kaba tahmin. Bir kez 2 dakikadan uzun oynayınca bu bilgisayarın kendi ölçümüne geçer.')
        if (-not $es.HwKnown) { [void]$L.Add($(if ($hw) { 'Donanımın tabloda yok: tahmin daha da kaba.' } else { 'Sistem analizi bitince ekran kartına ve işlemcine göre düzelir.' })) }
    } else {
        foreach ($t in @((Get-BasisText $ex 'Series X'), (Get-BasisText $es 'Series S'))) { if ($t) { [void]$L.Add($t) } }
        if (-not $p.HwKnown) { [void]$L.Add('Ölçümden sonra parça değişmiş, yeni parça tabloda yok: tahmin kaba.') }
    }
    if ($p.FgN -gt 1) { [void]$L.Add(("Kare üretimi {0}x: oyun saniyede {1} kare çiziyor, aradakiler üretiliyor." -f $p.FgN, (Format-FpsRange $p.TitleLo $p.TitleHi))) }
    switch -Wildcard ($p.FgNote) {
        'no-dlss-fg' { [void]$L.Add('Kartında DLSS kare üretimi yok (RTX 40/50 gerekir): kare üretimi çalışmaz. Kare üretici olarak FSR ya da MVFG seç; ya da Çalışma dosyaları > DLSS INT8 (RTX 30) ya da MFG Unlocker''ı aç.') }
        'needs-upscaler' { [void]$L.Add('Kare üretimi için yükseltici (DLSS, FSR ya da DittoSR) açık olmalı: şu an kare üretimi çalışmaz.') }
        'no-dittosr' { [void]$L.Add('DittoSR klasörü (bin\dittosr) yok: Ditto kare üretimi çalışmaz.') }
        'max-*' { [void]$L.Add(("Bu kare üretici en fazla {0}x üretir: {0}x sayıldı." -f $p.FgN)) }
    }
    if ($p.GpuBound) { [void]$L.Add('Darboğaz: ekran kartı. Yükseltici modunu düşürmek (performans) ya da çözünürlüğü azaltmak FPS''i artırır.') }
    else {
        [void]$L.Add('FPS''i ekran kartı ve işlemci birlikte belirler. En çok kare üretimi ve çizim boyutu (çözünürlük, yükseltici modu) etkiler.')
        if ($p.GpuBoundHeavy) { [void]$L.Add('Kalabalık ve ağır sahnelerde ekran kartı da sınıra geliyor.') }
    }
    if ($p.FgN -gt 1 -and $p.TitleMid -lt 30) { [void]$L.Add('Oyunun kendi FPS''i 30''un altındayken kare üretimi akıcı gösterir ama tepki biraz gecikir.') }
    if ($p.CapBound) { [void]$L.Add(("Kare hızı sınırı {0} (Paket ayarları > Kare hızı): oyun kendi karesinde bunun üstüne çıkmaz." -f $p.Cap)) }
    if ($p.Hz -gt 0 -and $p.ShowHi -gt $p.Hz + 1) { [void]$L.Add(("Monitörün {0} Hz: {0} üstündeki kareler ekrana tam yansımaz." -f $p.Hz)) }
    [void]$L.Add('Aralık: oyunun çoğunda görülen FPS (en ağır ve en hafif onda birlik dilimler hariç). Ayar değiştirdikçe hemen güncellenir.')
    $u.FpsNote.Text = ($L -join "`n")
    $u.FpsBar.Text = ("Tahmini FPS   X {0}   |   S {1}" -f (Format-FpsRange $ex.ShowLo $ex.ShowHi), (Format-FpsRange $es.ShowLo $es.ShowHi))
    $u.FpsBarPill.ToolTip = New-Tooltip ("Tahmini FPS (ekranda, şimdiki ayarlarla; kaydedilmemişler dahil)`nSeries X: {0} (ortalama {1:0})`nSeries S: {2} (ortalama {3:0})`n`n{4}" -f (Format-FpsRange $ex.ShowLo $ex.ShowHi), $ex.ShowMid, (Format-FpsRange $es.ShowLo $es.ShowHi), $es.ShowMid, ($L -join "`n"))
}

function Set-Pill($Border, $Text, [string]$Label, [string]$BrushKey) {
    $br = $script:Win.FindResource($BrushKey)
    $Text.Text = $Label; $Text.Foreground = $br; $Border.BorderBrush = $br
}

function Update-GameCheckView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('GfPill')) { return }
    if (-not $script:Sys) { Set-Pill $u.GfPill $u.GfPillText 'Kontrol ediliyor...' 'TextMuted'; $u.GfNote.Text = 'Sistem analiziyle birlikte bakılıyor.'; return }
    $c = $script:Sys.GameCheck
    if (-not $c -or -not $c.Ran) { Set-Pill $u.GfPill $u.GfPillText 'Oyun klasörü bilinmiyor' 'Orange'; $u.GfNote.Text = 'game-dir.txt yok: configure.cmd ile oyunun klasörünü göster (oyunu ilk açışta kendisi de arar).'; return }
    if (-not $c.Exists) { Set-Pill $u.GfPill $u.GfPillText 'Oyun klasörü yok' 'Pink'; $u.GfNote.Text = "game-dir.txt'deki klasör yok: $($c.GameDir)`nDisk takılı mı? Değilse configure.cmd ile yeni yerini göster."; return }
    $broken = @($c.Broken)
    if ($broken.Count -gt 0) {
        Set-Pill $u.GfPill $u.GfPillText ("{0} kırık bağlantı" -f $broken.Count) 'Pink'
        $lines = @("Oyun klasöründe şu klasörler olmayan bir yeri gösteriyor (takılı olmayan bir disk ya da silinmiş bir klasör). Bu, gri/beyaz dokulara ve FPS düşüşüne yol açar. Bu klasörleri asıl yerinden kopyala ya da oyun dosyalarını yeniden kur:")
        foreach ($b in ($broken | Select-Object -First 8)) { $lines += ("- {0}  ->  {1}" -f $b.Path, $(if ($b.Target) { $b.Target } else { '(hedef okunamadı)' })) }
        if ($broken.Count -gt 8) { $lines += ("... ve {0} tane daha (Sistem sekmesinde hepsi)." -f ($broken.Count - 8)) }
        $u.GfNote.Text = ($lines -join "`n")
        return
    }
    if (-not $c.ExeOk) { Set-Pill $u.GfPill $u.GfPillText 'Oyunun exe''si yok' 'Pink'; $u.GfNote.Text = "$($c.GameDir) içinde game_scarlett_master.exe yok: klasör yanlış ya da oyun eksik."; return }
    if (@($c.Missing).Count) { Set-Pill $u.GfPill $u.GfPillText 'Klasör yanlış' 'Pink'; $u.GfNote.Text = "$($c.GameDir) içinde oyunun exe'si var ama yanındaki oyun dosyaları yok: $(@($c.Missing) -join ', ').`nBu klasör oyunun klasörü değil (exe tek başına buraya kopyalanmış olabilir). Oyun bu haliyle açılır açılmaz kapanır. Launcher'da ya da configure.cmd ile exe'nin yanında MicrosoftGame.Config ve DLL'lerin olduğu klasörü seç."; return }
    Set-Pill $u.GfPill $u.GfPillText 'Sağlam' 'Green'
    $u.GfNote.Text = ("{0} klasör kontrol edildi: kırık bağlantı yok, oyunun exe'si yerinde.`n{1}" -f $c.Dirs, $c.GameDir)
}

function Update-PlaytimeView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('PlayGrid')) { return }
    $g = $u.PlayGrid
    $g.Children.Clear(); $g.RowDefinitions.Clear()
    if (-not $script:HasSessions) { Add-InfoRow $g 'Durum' 'bin\oturum.ps1 yok: paket eksik çıkarılmış.' 'Orange'; $u.PlaytimeNote.Text = ''; return }
    $p = Get-PlaytimeSummary $script:History ([DateTime]::UtcNow)
    if ($p.Count -eq 0) { Add-InfoRow $g 'Durum' 'Henüz kayıtlı oturum yok: oyunu bir kez oynayıp kapatınca burada görünür.' 'TextDim'; $u.PlaytimeNote.Text = ''; return }
    Add-InfoRow $g 'Toplam' ("{0}  ({1} oturum)" -f (Format-Minutes $p.TotalMin), $p.Count)
    Add-InfoRow $g 'Son 7 gün' (Format-Minutes $p.WeekMin)
    Add-InfoRow $g 'Bugün' (Format-Minutes $p.TodayMin)
    $l = $p.Last
    # Son 5 oturum, en yenisi üstte: başlangıç, süre, nasıl kapandığı.
    $recent = @($script:History | Where-Object { $_.start } | Sort-Object start -Descending | Select-Object -First 5)
    for ($i = 0; $i -lt $recent.Count; $i++) {
        $r = $recent[$i]
        $brush = 'TextMain'
        $how = 'normal kapandı'
        if ($r.ended -ne 'normal') { $brush = 'Orange'; $how = $(if ($r.exit -and $r.exit -ne '0') { "çıkış kodu $($r.exit)" } else { 'kapanışı logda yok' }) }
        $label = $(if ($i -eq 0) { 'Son 5 oturum' } else { '' })
        Add-InfoRow $g $label ("{0}. {1}, {2}  ({3})" -f ($i + 1), (Format-SessionTime $r.start), (Format-Minutes (ConvertTo-SessionNumber $r.minutes)), $how) $brush
    }
    if ((ConvertTo-SessionNumber $l.samples) -ge 12) {
        $n = (Get-FrameGenMultiplier @{ frame_generation = $l.frame_generation; upscaler = $l.upscaler; frame_generator = $l.frame_generator } @{ Rtx40 = $true; Rtx50 = $true; DittoSR = $true }).N
        $lo = ConvertTo-SessionNumber $l.fps_p10; $md = ConvertTo-SessionNumber $l.fps_p50; $hi = ConvertTo-SessionNumber $l.fps_p90
        $txt = "ekranda {0} (ortalama {1:0}), Series {2}" -f (Format-FpsRange ($lo * $n) ($hi * $n)), ($md * $n), $l.console
        if ($n -gt 1) { $txt += (", oyunun kendisi {0}" -f (Format-FpsRange $lo $hi)) }
        Add-InfoRow $g 'Ölçülen FPS' $txt
    }
    $u.PlaytimeNote.Text = ("Kayıt başlangıcı: {0}. Süre oyunun açık kaldığı süredir (menü ve yükleme dahil)." -f (Format-SessionTime $p.First.start 'd MMMM yyyy'))
}

# Son oyunun logu, ayarlar ve sistem raporu tek zip'e (varsayilan: masaustu). Kayitlar (save) girmez.
function Export-Logs([string]$OutDir = '') {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    if (-not $OutDir) { $OutDir = [Environment]::GetFolderPath('Desktop') }
    if (-not $OutDir -or -not (Test-Path -LiteralPath $OutDir)) { $OutDir = $script:Root }
    $zip = Join-Path $OutDir ('WERFESR-loglar-{0}.zip' -f (Get-Date -Format 'yyyyMMdd-HHmmss'))
    $items = @(
        @('logs/play.log', (Join-Path $script:Root 'logs\play.log')),
        @('logs/oturumlar.csv', (Join-Path $script:Root 'logs\oturumlar.csv')),
        @('data/stalls.log', (Join-Path $script:Root 'data\stalls.log')),
        @('options.ini', $script:OptPath),
        @('data/settings.ini', $script:F10Path),
        @($(if ($script:CtlMode -eq 'bindings') { 'bin/bindings.ini' } else { 'data/controls.ini' }), $script:CtlPath),
        @('data/menu_style.ini', $script:MsPath),
        @('game-dir.txt', (Join-Path $script:Root 'game-dir.txt')),
        @('BUILD.txt', (Join-Path $script:Root 'BUILD.txt')),
        @('baslatici.log', $script:LogPath),
        @('mfg/RTXMFG-Universal.json', (Join-Path $script:BinDir 'RTXMFG-Universal.json')),
        @('mfg/RTXMFG-Universal.status.json', (Join-Path $script:BinDir 'RTXMFG-Universal.status.json')),
        @('mfg/surum.txt', (Join-Path $script:BinDir 'mfg\surum.txt')),
        @('trainer.ini', (Join-Path $script:Root 'trainer.ini')), @('logs/trainer.log', (Join-Path $script:Root 'logs\trainer.log')),
        @('mfg/dlss5-surum.txt', (Join-Path $script:BinDir 'mfg\dlss5-surum.txt')))
    # Native sürümünki (kuruluysa): başlatma, motor, oyunun kendisi, shader hazırlama, ayarlar.
    foreach ($f in 'baslat.log', 'baslat.log.err', 'tequila.log', 'tequila-native.log', 'shader.log', 'shader.log.err', 'doku-kayit.jsonl', 'doku-kayit.onceki.jsonl') { $items += , @("native/$f", (Join-Path $script:Root "logs\native\$f")) }
    $items += , @('native/options-native.ini', (Join-Path $script:Root 'options-native.ini'))
    $items += , @('native/settings.ini', (Join-Path $script:Root 'data-native\7952987A\settings.ini'))
    $items += , @('native/bindings.ini', (Join-Path $script:Root 'data-native\bindings.ini'))
    # The opt-in features' own logs of the last run (logs\ozellikler\*.log, LARP_FEATURE_LOG_DIR).
    foreach ($f in @(Get-ChildItem -LiteralPath (Join-Path $script:Root 'logs\ozellikler') -Filter '*.log' -File -ErrorAction SilentlyContinue)) {
        $items += , @(('logs/ozellikler/' + $f.Name), $f.FullName)
    }
    # MFG Unlocker's own log of the last run (bin\RTXMFG-<program>-<id>.log; the .previous ones stay out).
    $mfgLog = @(Get-ChildItem -LiteralPath $script:BinDir -Filter 'RTXMFG-*.log' -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch '\.previous' } | Sort-Object LastWriteTime -Descending) | Select-Object -First 1
    if ($mfgLog) { $items += , @(('mfg/' + $mfgLog.Name), $mfgLog.FullName) }
    $report = New-Object System.Collections.ArrayList
    [void]$report.Add(("WERFESR log paketi, {0}. Paket: {1}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $script:Root))
    [void]$report.Add('')
    foreach ($x in (Format-SystemReport $script:Sys)) { [void]$report.Add([string]$x) }
    if ($script:HasSessions -and $script:History.Count) {
        $p = Get-PlaytimeSummary $script:History ([DateTime]::UtcNow)
        [void]$report.Add(("Oynama: toplam {0}, {1} oturum; son oturum {2}, {3}, {4}" -f (Format-Minutes $p.TotalMin), $p.Count, (Format-SessionTime $p.Last.start), (Format-Minutes (ConvertTo-SessionNumber $p.Last.minutes)), $p.Last.ended))
    }
    if ($script:UI -and $script:UI.ContainsKey('FpsBar')) { [void]$report.Add([string]$script:UI.FpsBar.Text) }
    if ($script:HasRuntimes) {
        try {
            $m = Get-MfgInstalled $script:BinDir; $cfg = Get-MfgConfig $script:BinDir; $d5 = Get-Dlss5State $script:BinDir
            [void]$report.Add(("MFG Unlocker: {0}{1}, options.ini mfg_unlocker={2}; kendi menusu: {3}; DLSS 5 dosyasi: {4}" -f $m.State, $(if ($m.Version) { " v$($m.Version)" } else { '' }), [string]$script:St.OptCur['mfg_unlocker'],
                $(if ($cfg) { "mod $($cfg.Mode) $($cfg.Multiplier)x, DLSS 5 $(if ($cfg.Dlss5) { 'acik' } else { 'kapali' })" } else { 'ayar dosyasi yok' }), $d5.State))
            $sl = Get-StreamlineState $script:BinDir
            [void]$report.Add(("Streamline: {0}" -f $(if ($sl.Ok) { "tamam $($sl.Version)" } else { "eksik $($sl.Missing)" })))
        } catch { }
    }
    try {
        [void]$report.Add('')
        foreach ($c in @(Get-HealthChecks $script:Root $script:Sys $script:History (Read-LastPlayLog $script:Root) (Get-HagsMode))) {
            [void]$report.Add(('Sorun kontrolu [{0}] {1}' -f $c.Level, $c.Title))
        }
    } catch { }
    $n = 0
    $fs = [IO.File]::Open($zip, [IO.FileMode]::CreateNew)
    try {
        $za = New-Object IO.Compression.ZipArchive($fs, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($it in $items) {
                if (-not $it[1] -or -not (Test-Path -LiteralPath $it[1] -PathType Leaf)) { continue }
                $e = $za.CreateEntry($it[0], [IO.Compression.CompressionLevel]::Optimal)
                $src = [IO.File]::Open($it[1], [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
                try { $dst = $e.Open(); try { $src.CopyTo($dst) } finally { $dst.Dispose() } } finally { $src.Dispose() }
                $n++
            }
            $e = $za.CreateEntry('sistem.txt')
            $w = New-Object IO.StreamWriter($e.Open(), (New-Object Text.UTF8Encoding($true)))
            try { $w.Write(($report.ToArray() -join "`r`n") + "`r`n") } finally { $w.Dispose() }
            $n++
        } finally { $za.Dispose() }
    } finally { $fs.Dispose() }
    return [pscustomobject]@{ Path = $zip; Count = $n }
}

# ---- Sorun kontrolu: arkadaslarin loglarinda gorulen kurulum sorunlari, launcher'da bir bakista ---------------
# Paketin bin klasorunde olan ve oyunun yukledigi dosyalar (gerisi: yedekler, eski exe'ler, yuklenmez).
$script:BinKnown = @('GTA6.exe', 'GTA6.new.exe', 'SDL3.dll', 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'winmm.dll')
$script:BinKnownDirs = @('D3D12', 'dlss', 'fsr', 'shader-replace', 'dittosr', 'mfg', 'sl', 'streamline')

# Son oyunun logu (yoksa bos).
function Read-LastPlayLog([string]$Root) {
    $p = Join-Path $Root 'logs\play.log'
    if (-not (Test-Path -LiteralPath $p)) { return '' }
    try {
        $fs = [IO.File]::Open($p, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
        try { return [regex]::Replace((New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8)).ReadToEnd(), '\x1b\[[0-9;]*m', '') } finally { $fs.Close() }
    } catch { return '' }
}

# Donanim hizlandirmali GPU zamanlamasi: 2 acik, 1 kapali, $null bilinmiyor.
function Get-HagsMode {
    try { return [int](Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction Stop).HwSchMode } catch { return $null }
}

# Her biri: Level (ok / warn / err), Title, Fix; Action 'nvheap' olan bir butonla duzelir.
function Get-HealthChecks([string]$Root, $Sys, $History, [string]$LogText, $Hags, $Tdr = $null) {
    $L = New-Object System.Collections.ArrayList
    $add = { param($lv, $t, $f, $a) [void]$L.Add([pscustomobject]@{ Level = $lv; Title = $t; Fix = $f; Action = $a }) }
    # 1. Pakette olmayan ve oyunun yukledigi dosyalar (OptiScaler'in dxgi.dll'i, ReShade, .asi)
    $bin = Join-Path $Root 'bin'
    $foreign = @(); $mfgLegacy = @()
    # DLSS 5 Uplift (GITC Uplift through ReShade, put there on purpose: bin\dlss5-uplift.installed): its files are not
    # strangers, it is named once as information.
    # (also when switched off on the DLSS 5 card: its marker and dxgi.dll are then *.kapali, GITC-Uplift\ stays)
    $upliftOn = Test-Path -LiteralPath (Join-Path $bin 'dlss5-uplift.installed')
    $uplift = $upliftOn -or (Test-Path -LiteralPath (Join-Path $bin 'GITC-Uplift'))
    $upliftFiles = @('dxgi.dll', 'nvngx_latewarp.dll')
    if (Test-Path -LiteralPath $bin) {
        foreach ($f in @(Get-ChildItem -LiteralPath $bin -File -ErrorAction SilentlyContinue)) {
            if ($f.Extension -notin '.dll', '.asi') { continue }
            if ($script:BinKnown -contains $f.Name) { continue }
            if ($uplift -and $upliftFiles -contains $f.Name) { continue }
            if ($script:HasRuntimes -and (Get-FileProduct $f.FullName).Product -match 'MFG Unlocker') { $mfgLegacy += $f.Name; continue }
            $foreign += $f.Name
        }
        foreach ($d in @(Get-ChildItem -LiteralPath $bin -Directory -ErrorAction SilentlyContinue)) {
            if ($uplift -and $d.Name -match '^(reshade-shaders|GITC-Uplift)$') { continue }
            if ($d.Name -match 'optiscaler|reshade|plugins|scripts') { $foreign += ($d.Name + '\') }
        }
    }
    if ($uplift -and -not $upliftOn) { & $add 'ok' 'DLSS 5 Uplift (ReShade) kurulu, şu an kapalı (Çalışma dosyaları > DLSS 5 kartı).' '' $null }
    elseif ($uplift) { & $add 'ok' 'DLSS 5 Uplift (ReShade) kurulu: oyunda F3 tuşu > GITC Uplift.' 'Kaldırmak için mod klasöründeki Uninstall.bat''ın sildiği dosyalar: bin\dxgi.dll, *.addon64, gitc-uplift-helper64.exe, nvngx_latewarp.dll, GITC-Uplift\, reshade-shaders\, ReShade.ini.' $null }
    if ($foreign.Count) {
        & $add 'err' ("bin klasöründe pakette olmayan dosyalar: {0}" -f ($foreign -join ', ')) 'Bunlar oyuna araya giriyor (örneğin OptiScaler, dxgi.dll); çökme ve FPS düşüşü yapabilir. Başka bir klasöre taşı. Kare üretimi paketin kendi FSR''ıyla zaten çalışıyor.' $null
    } else { & $add 'ok' 'bin klasöründe yabancı DLL yok.' '' $null }
    if ($mfgLegacy.Count) {
        & $add 'warn' ("bin klasörüne elle konmuş MFG Unlocker: {0}" -f ($mfgLegacy -join ', ')) 'Başlatıcı artık onu bin\mfg içinden kendisi yüklüyor; bu kopya ikinci kez yüklenip çakışır. Çalışma dosyaları > MFG Unlocker > "Kenara al" (silinmez, adı .mfg-eski olur).' $null
    }
    # 2. NVIDIA shader yigini
    if ($Sys -and $Sys.NvHeap) {
        if ($Sys.NvHeap.Mb -gt 0 -and $Sys.NvHeap.Mb -lt 1024) {
            & $add 'warn' ("NVIDIA shader yığını {0} MB (sürücünün varsayılanı)." -f $Sys.NvHeap.Mb) 'Ekran kartı çökmelerine (Device Lost, 0x887A0005) yol açabiliyor. Aşağıdaki butonla 2048 MB yap (yönetici izni ister, bir kez yeter; sürücü güncellemesi sıfırlayabilir).' 'nvheap'
        } elseif ($Sys.NvHeap.Mb -ge 1024) { & $add 'ok' ("NVIDIA shader yığını {0} MB." -f $Sys.NvHeap.Mb) '' $null }
    }
    # 3. Resizable BAR (son oyunun logundan: kart bellegine islemciden dogrudan yazma)
    if ($LogText -match 'card memory the CPU maps supported=false') {
        & $add 'warn' 'Resizable BAR kapalı görünüyor (son oyunun logu).' 'BIOS''ta "Above 4G Decoding" ve "Re-Size BAR" seçeneklerini aç. Kapalıyken oyunun belleği ekran kartına daha yavaş yoldan gidiyor.' $null
    } elseif ($LogText -match 'card memory the CPU maps supported=true') { & $add 'ok' 'Resizable BAR açık.' '' $null }
    # 3b. Ekran kartı belleği son oyunda doldu mu ("card's own in use X MB of a budget of Y MB")
    $vram = [regex]::Matches($LogText, "the card's own in use (\d+) MB of a budget of (\d+) MB")
    if ($vram.Count -ge 5) {
        $full = @($vram | Where-Object { [double]$_.Groups[1].Value -ge 0.93 * [double]$_.Groups[2].Value }).Count
        $budget = [int]$vram[$vram.Count - 1].Groups[2].Value
        if ($full -ge [math]::Max(3, [int]($vram.Count / 4))) {
            & $add 'warn' ("Ekran kartı belleği son oyunda doldu ({0} MB'ın %93'ünden fazlası, ölçümlerin {1}/{2}'inde)." -f $budget, $full, $vram.Count) 'Bellek dolunca dokular inip çıkar, oyun takılır, kart sürücüsü sıfırlanabilir (Device Lost). Oyna sayfasında DLSS Ray Reconstruction ve 16x filtreyi kapat, DLSS 5 açıksa kapat; olmazsa Ayarlar > Paket ayarları > Akıtılan doku bütçesi 2000-3000 MB ya da daha düşük bir hazır ayar.' $null
        }
    }
    # 3c. MFG Unlocker: menüsü 'sabit 1x'te mi, RTX 20/30'da gerçek DLSS ara karesi taban FPS'i ne kadar düşürüyor
    if ($script:HasRuntimes -and (Test-Path -LiteralPath (Join-Path $bin 'mfg\MFGUnlocker.dll'))) {
        $mcfg = Get-MfgConfig $bin
        if ($mcfg -and $mcfg.Mode -eq 'fixed' -and $mcfg.Multiplier -le 1) {
            & $add 'warn' "MFG Unlocker'ın kendi menüsü 'sabit 1x'te: F10'da 2x seçsen de ara kare üretilmiyor." 'Akıcı görünmesi bundan; ara kare yok, oyun 1x çalışıyor. Çalışma dosyaları > MFG > MFG ayarlarını sıfırla (oyunu izler, F10''daki 2x gerçekten 2x olur) ya da MFG''yi kapat.' $null
        }
        $gt = Get-GpuTraits $Sys
        if ($gt.Known -and $gt.Nvidia -and -not $gt.Rtx40) {
            # oyun içi FPS satırları ve kare üretiminin açılıp kapandığı yerler: ara kare açıkken taban FPS
            $fgOn = $false; $with = New-Object System.Collections.Generic.List[double]; $without = New-Object System.Collections.Generic.List[double]
            foreach ($ln in ($LogText -split "`n")) {
                if ($ln -match 'DLSS Frame Generation switched on=(\w+) times=(\d+)') { $fgOn = ($Matches[1] -eq 'true' -and [int]$Matches[2] -ge 2); continue }
                if ($ln -match 'larp_gpu::host: ([\d.]+) fps, .*the card about \d+% busy') {
                    $v = [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture)
                    if ($v -lt 5 -or $v -gt 58) { continue }
                    if ($fgOn) { $with.Add($v) } else { $without.Add($v) }
                }
            }
            if ($with.Count -ge 12) {
                $med = { param($xs) $a = @($xs | Sort-Object); $a[[int][math]::Floor($a.Count / 2)] }
                $w = & $med $with
                $txt = "RTX 20/30 kartta MFG ile gerçek DLSS ara karesi: son oyunda ara kare açıkken taban FPS {0:0.#}" -f $w
                if ($without.Count -ge 12) { $txt += (", kapalıyken {0:0.#}" -f (& $med $without)) }
                $lv = if ($w -lt 25) { 'warn' } else { 'ok' }
                & $add $lv ($txt + '.') 'Bu kartlarda DLSS ara karesini MFG yazılımla yapıyor; ekran kartını yorar, taban FPS düşer. Ara kare her zaman bir gerçek kare kadar bekletir: taban FPS 25''in altındayken bu gecikme olarak hissedilir. Az gecikme için MFG''yi kapat (F10 kare üreticisi FSR olur) ya da kare üretimini kapat.' $null
            }
        }
    }
    # 4. Donanim hizlandirmali GPU zamanlamasi
    if ($Hags -eq 1) {
        & $add 'warn' 'Donanım hızlandırmalı GPU zamanlaması kapalı.' 'Windows Ayarlar > Sistem > Ekran > Grafik > Varsayılan grafik ayarları: "Donanım hızlandırmalı GPU zamanlaması"nı aç, bilgisayarı yeniden başlat.' $null
    } elseif ($Hags -eq 2) { & $add 'ok' 'Donanım hızlandırmalı GPU zamanlaması açık.' '' $null }
    # 5. Sanal bellek (RAM + sayfa dosyasi)
    $virt = if ($Sys -and $Sys.Ram) { [double]$Sys.Ram.VirtTotalGB } else { 0 }
    $commitLow = ($LogText -match 'commit headroom fell below')
    if (($virt -gt 0 -and $virt -lt 32) -or $commitLow) {
        $why = if ($commitLow) { 'Son oyunda Windows''un sanal belleği dolmak üzereydi.' } else { ("Sanal bellek sınırı {0:N0} GB (RAM + sayfa dosyası)." -f $virt) }
        & $add 'warn' $why 'Sayfa dosyasını SSD''de büyüt (Sistem > Gelişmiş sistem ayarları > Performans > Gelişmiş > Sanal bellek): RAM ile birlikte toplam en az 40 GB olsun, ya da "sistem yönetsin" seç; sonra yeniden başlat.' $null
    } elseif ($virt -gt 0) { & $add 'ok' ("Sanal bellek {0:N0} GB." -f $virt) '' $null }
    # 6. Son oyunlar coktu mu
    $last = @($History | Where-Object { $_.start } | Sort-Object start | Select-Object -Last 5)
    if ($last.Count) {
        $lost = @($last | Where-Object { $_.exit -eq '-2005270523' }).Count
        $cut = @($last | Where-Object { $_.ended -ne 'normal' -and $_.exit -ne '-2005270523' -and (ConvertTo-SessionNumber $_.minutes) -ge 2 }).Count
        if ($lost -gt 0) {
            & $add 'err' ("Son {0} oyunun {1} tanesi ekran kartı çökmesiyle (Device Lost) bitti." -f $last.Count, $lost) 'Önce bu listedeki yabancı dosya ve shader yığını uyarılarını düzelt; sürmezse ekran kartı sürücüsünü güncelle.' $null
        } elseif ($cut -gt 0) {
            & $add 'warn' ("Son {0} oyunun {1} tanesinin kapanışı logda yok." -f $last.Count, $cut) 'Oyun çökmüş ya da zorla kapatılmış olabilir. Tekrarlarsa "Logları topla" ile zip''i gönder.' $null
        } else { & $add 'ok' ("Son {0} oyun normal kapandı." -f $last.Count) '' $null }
    }
    # 7. Windows' GPU hang timeout (TDR): 2 s by default; a long shader compile or ray-traced frame on a busy card
    #    can pass it and Windows resets the driver (Device Lost / hung). Shown when raised, or when a crash was seen.
    if ($null -ne $Tdr) {
        $lostSeen = @($last | Where-Object { $_.exit -in '-2005270523', '-2005270522' }).Count
        if ($Tdr -ge 8) { & $add 'ok' ("Ekran kartı donma süresi (TDR) {0} sn." -f $Tdr) '' $null }
        elseif ($lostSeen -gt 0) {
            & $add 'warn' ("Ekran kartı donma süresi (TDR) {0} sn (Windows varsayılanı)." -f $Tdr) 'Ekran kartı 2 saniye cevap vermezse Windows sürücüyü sıfırlıyor; oyun "Device Lost" ile kapanıyor. Aşağıdaki butonla 10 saniye yap (yönetici izni ister, bilgisayarı yeniden başlatınca geçerli olur).' 'tdr'
        }
    }
    # 8. Önbellek diskinde boş yer: dolunca shader'lar kaydedilemiyor, her açılış baştan hazırlıyor.
    if ($Sys -and $Sys.CacheDrive -and $null -ne $Sys.CacheDrive.FreeGB) {
        $fg = [double]$Sys.CacheDrive.FreeGB
        if ($fg -lt 3) { & $add 'err' ("Önbellek diskinde ({0}:) sadece {1:0.#} GB boş yer var." -f $Sys.CacheDrive.Letter, $fg) 'Disk dolunca shader''lar kaydedilemiyor: her açılış baştan hazırlanıyor, oyun içinde takılma oluyor. En az 10 GB boş yer aç ya da Paket ayarlarından önbelleği boş bir SSD''ye taşı.' $null }
        elseif ($fg -lt 10) { & $add 'warn' ("Önbellek diskinde ({0}:) {1:0.#} GB boş yer var." -f $Sys.CacheDrive.Letter, $fg) 'Motor 10 GB''ın altında çözülmüş doku saklamayı bırakır; yeni bir sürümde shader''lar yeniden hazırlanınca disk dolabilir. 10 GB''ın üstünde tut.' $null }
        else { & $add 'ok' ("Önbellek diskinde {0:0} GB boş yer var." -f $fg) '' $null }
    }
    # 9. Oyun ya da önbellek HDD'de.
    if ($Sys -and $Sys.GameDrive -and $Sys.GameDrive.Kind -eq 'HDD') { & $add 'warn' ("Oyun dosyaları HDD'de ({0}:)." -f $Sys.GameDrive.Letter) 'Dünya yüklenirken ve araba sürerken dokular geç gelir, takılma olur. Oyun klasörünü SSD''ye taşı.' $null }
    if ($Sys -and $Sys.CacheDrive -and $Sys.CacheDrive.Kind -eq 'HDD') { & $add 'warn' ("Shader önbelleği HDD'de ({0}:)." -f $Sys.CacheDrive.Letter) 'Her açılışta 90 bin pipeline okunuyor; HDD''de bu dakikalar sürer. Paket ayarlarından önbellek klasörünü SSD''ye al.' $null }
    # 10. RAM: 16 GB altı zorlanıyor.
    if ($Sys -and $Sys.Ram -and [double]$Sys.Ram.TotalGB -gt 0 -and [double]$Sys.Ram.TotalGB -lt 15) { & $add 'warn' ("Bilgisayarda {0:0} GB RAM var." -f [double]$Sys.Ram.TotalGB) 'Oyun en az 16 GB istiyor. Paket ayarlarında "Hafıza tasarrufu" ve "RAM azken de oyun içi takılmayı önle"yi aç; sayfa dosyası SSD''de ve büyük olsun.' $null }
    # 11. FrameWarp eklentisi (ReShade): pipeline'ları çok yavaşlatır.
    $fwOn = @(Get-ChildItem -LiteralPath $bin -File -Filter '*.addon64' -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'FrameWarp' })
    if ($fwOn.Count) { & $add 'err' ("FrameWarp eklentisi açık: {0}." -f (($fwOn | ForEach-Object Name) -join ', ')) 'Her shader''ın hazırlanmasını yaklaşık 100 kat yavaşlatıyor (bir ölçümde 2 FPS). "Logları analiz et ve ayarla" bunu kapatabilir ya da dosyanın adını .kapali yap.' $null }
    # 12. Yerleşik DLSS 5 için NVIDIA sürücüsü 610.88 ve üstü.
    if ($script:St -and [string]$script:St.OptCur['neural_rendering'] -eq '1' -and $Sys -and @($Sys.Smi).Count) {
        $dv = 0.0; [void][double]::TryParse([string]@($Sys.Smi)[0].Driver, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$dv)
        if ($dv -gt 0 -and $dv -lt 610.88) { & $add 'warn' ("Yerleşik DLSS 5 açık ama NVIDIA sürücüsü {0}." -f @($Sys.Smi)[0].Driver) 'RTX 20/30/40 kartlarda yerleşik DLSS 5 en az 610.88 sürücü istiyor; eskisinde açılmaz. Sürücüyü güncelle.' $null }
    }
    # 13. Son oyunda takılma: log analizine yönlendir.
    if ($script:HasCozum -and $LogText) {
        $lm = Get-LogMetrics $LogText
        if ($lm.Entry -and $lm.WorldSec -ge 60) {
            $pm = $lm.Hitches / ($lm.WorldSec / 60)
            if ($lm.Stalls -ge 15 -or $pm -ge 15) { & $add 'warn' ("Son oyunda takılma vardı: {0} shader takılması, dakikada {1:0} kısa takılma." -f $lm.Stalls, $pm) 'Yukarıdaki "Logları analiz et ve ayarla" düğmesine bas: sebebini bulur ve çözecek ayarı sorar.' $null }
            else { & $add 'ok' ("Son oyun akıcıydı: FPS ortanca {0:0.#}, {1} shader takılması." -f $lm.FpsMedian, $lm.Stalls) '' $null }
        }
    }
    return $L.ToArray()
}

# ---- Logları analiz et ve ayarla (bin\cozum.ps1) --------------------------------------------------------
function Invoke-LogFix {
    if (-not $script:HasCozum) { return }
    if (Get-GameRunning) { [void](Show-Dialog 'Oyun açık' 'Ayarlar oyun kapalıyken değiştirilir. Önce oyunu kapat, sonra tekrar bas.' @() @('Tamam')); return }
    $text = Read-PlayLogs $script:Root
    $m = Get-LogMetrics $text
    $sum = Format-LogSummary $m
    $f10 = @{}; foreach ($k in $script:St.F10Cur.Keys) { $f10[$k] = [string]$script:St.F10Cur[$k] }
    $opt = @{}; foreach ($k in $script:St.OptCur.Keys) { $opt[$k] = [string]$script:St.OptCur[$k] }
    $found = @(Get-LogFindings $script:BinDir $m $opt $f10 $script:Sys $text)
    Write-Log ("log analizi: {0} | {1} bulgu" -f $sum, $found.Count)
    if (-not $found.Count) {
        $script:UI.LogFixNote.Text = $sum + ' Bilinen bir sorun bulunmadı.'
        [void](Show-Dialog 'Log analizi' ($sum + "`n`nBilinen bir sorun bulunmadı. Takılma sürüyorsa Konsol > ""Logları topla"" ile oluşan zip'i gönder.") @() @('Tamam'))
        return
    }
    $fixable = @($found | Where-Object { @($_.Changes).Count }).Count
    if ((Show-Dialog 'Log analizi' ("{0}`n`n{1} şey bulundu ({2} tanesi bir ayarla çözülür). Her birini tek tek göstereceğim: Uygula dersen değişir, Geç dersen dokunulmaz." -f $sum, $found.Count, $fixable) @() @('Devam', 'Vazgeç')) -ne 0) { return }
    $done = New-Object System.Collections.Generic.List[string]
    $i = 0
    foreach ($fd in $found) {
        $i++
        $changes = @($fd.Changes)
        $head = "{0}/{1}  {2}" -f $i, $found.Count, $fd.Title
        if (-not $changes.Count) { [void](Show-Dialog $head $fd.Why @() @('Tamam')); continue }
        $lines = @($changes | ForEach-Object { '  • ' + (Format-LogChange $_) })
        $msg = "{0}`n`nUygula dersen şu değişir (yedeği alınır):`n{1}" -f $fd.Why, ($lines -join "`n")
        if ((Show-Dialog $head $msg @() @('Uygula', 'Geç')) -ne 0) { continue }
        $f10Changed = $false
        foreach ($c in $changes) {
            try {
                switch ($c.Kind) {
                    'opt' { Set-OptNow $c.Key $c.Value }
                    'f10' {
                        if ($script:Schema -and $script:Schema.ByKey.ContainsKey($c.Key) -and (Test-F10Value $script:Schema $c.Key $c.Value)) {
                            $script:St.F10Cur[$c.Key] = $c.Value; Update-F10Row $c.Key; $f10Changed = $true
                        } else { Write-Log "log analizi: F10 $($c.Key)=$($c.Value) bu programda yok, atlandı" }
                    }
                    'off' { if (Test-Path -LiteralPath $c.Path) { Move-Item -LiteralPath $c.Path -Destination ($c.Path + '.kapali') -Force } }
                }
                $done.Add((Format-LogChange $c))
            } catch { Write-Log ("log analizi: {0} uygulanamadı: {1}" -f (Format-LogChange $c), $_.Exception.Message) }
        }
        if ($f10Changed) { [void](Save-F10) }
    }
    Update-Dirty
    if ($script:HasRuntimes) { Update-RuntimeView }
    Update-HealthView
    if ($done.Count) {
        $script:UI.LogFixNote.Text = ("Uygulandı ({0:dd.MM HH:mm}): {1}. Oyunun bir sonraki açılışında geçerli." -f (Get-Date), ($done -join ', '))
        Set-Status ("Log analizi: {0} ayar değişti. Oyunu yeniden açınca geçerli." -f $done.Count) 'ok'
    } else {
        $script:UI.LogFixNote.Text = $sum + ' Hiçbir şey değiştirilmedi.'
        Set-Status 'Log analizi: hiçbir şey değiştirilmedi.' 'info'
    }
}

# ---- Başarımlar (bin\basarim.ps1) -----------------------------------------------------------------------
# Modlar sayfasının launcher'a bağlı kısmı (modlar.ps1; launcher-native.ps1 kendininkini koyar).
function Get-ModLogText { return (Read-PlayLogs $script:Root) }
function Get-ModMasterText([bool]$On) {
    if (-not $On) { return 'Kapalı: Port hiçbir modu yüklemez. Takılma ya da çökme moddan mı diye bakmanın en kısa yolu budur.' }
    return 'Port açılırken klasördeki açık modlar yüklenir. Bu anahtar yalnız Port içindir; Native''inki kendi launcher''ındadır.'
}

function Update-TrophyView {
    $u = $script:UI
    if (-not $script:HasTrophies -or -not $u.ContainsKey('TrophyList')) { return }
    $rec = Get-AchievementRecords $script:Root
    $on = ([string]$script:St.OptCur['achievements'] -eq '1')
    $mapped = @($script:Trophies | Where-Object { $_.Xbox -and $rec.ContainsKey($_.Xbox) -and $rec[$_.Xbox].Unlocked })
    $others = @($script:Trophies | Where-Object { $_.Xbox }).Count
    $platinum = ($others -gt 0 -and $mapped.Count -ge $others)
    if ($platinum) { $mapped += @($script:Trophies | Where-Object { -not $_.Xbox }) }
    $raw = @($rec.Values | Where-Object { $_.Unlocked } | Sort-Object Unlocked)
    $u.TrophySummary.Text = ("{0} / {1} kupa açıldı  ·  oyunun gönderdiği başarım: {2}" -f $mapped.Count, $script:Trophies.Count, $raw.Count)
    $epoch = [datetime]::new(1970, 1, 1, 0, 0, 0, [DateTimeKind]::Utc)
    $unmatched = @($raw | Where-Object { $id = $_.Id; -not ($script:Trophies | Where-Object { $_.Xbox -eq $id }) })
    $u.TrophyRaw.Text = if (-not $on) { "Kayıt kapalı: $(if ($script:NtDefs) { 'Ayarlar > Başlatma > PANDİK' } else { 'Ayarlar > Paket ayarları' }) > 'Başarımları kaydet'i aç." }
        elseif ($unmatched.Count) { "Eşleşmesi henüz bilinmeyen başarımlar: " + (($unmatched | ForEach-Object { '#{0} ({1:dd.MM.yyyy HH:mm})' -f $_.Id, $epoch.AddSeconds($_.Unlocked).ToLocalTime() }) -join ', ') }
        elseif ($raw.Count) { 'Bütün kayıtlar kupalarla eşleşti.' }
        else { 'Henüz kayıt yok: oyunda bir başarım kazanınca burada görünür.' }
    $u.TrophyList.Children.Clear()
    $colors = @{ P = '#7FB2FF'; G = '#F5C542'; S = '#C9CED6'; B = '#D08A4E' }
    $names = @{ P = 'Platin'; G = 'Altın'; S = 'Gümüş'; B = 'Bronz' }
    foreach ($t in $script:Trophies) {
        $r = if ($t.Xbox -and $rec.ContainsKey($t.Xbox)) { $rec[$t.Xbox] } else { $null }
        $done = if ($t.Xbox) { [bool]($r -and $r.Unlocked) } else { $platinum }
        $g = New-Object Windows.Controls.Grid
        $g.Margin = '0,5,0,5'
        foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $w; [void]$g.ColumnDefinitions.Add($cd) }
        $badge = New-Object Windows.Controls.Border
        $badge.CornerRadius = 9; $badge.Padding = '9,2'; $badge.Margin = '0,0,14,0'; $badge.VerticalAlignment = 'Top'; $badge.MinWidth = 62
        $badge.BorderThickness = 1; $badge.BorderBrush = (New-Object Windows.Media.BrushConverter).ConvertFromString($colors[$t.Grade])
        $bt = New-Object Windows.Controls.TextBlock; $bt.Text = $names[$t.Grade]; $bt.FontSize = 11; $bt.FontWeight = 'SemiBold'; $bt.HorizontalAlignment = 'Center'
        $bt.Foreground = $badge.BorderBrush; $badge.Child = $bt
        $sp = New-Object Windows.Controls.StackPanel
        $n = New-Object Windows.Controls.TextBlock; $n.Text = $t.Name; $n.FontSize = 13.5; $n.FontWeight = 'SemiBold'
        $n.Foreground = $script:Win.FindResource($(if ($done) { 'Green' } else { 'TextMain' }))
        $d = New-Object Windows.Controls.TextBlock; $d.Text = $t.Desc; $d.FontSize = 12; $d.TextWrapping = 'Wrap'; $d.Foreground = $script:Win.FindResource('TextDim')
        [void]$sp.Children.Add($n); [void]$sp.Children.Add($d)
        $st = New-Object Windows.Controls.TextBlock; $st.FontSize = 12; $st.VerticalAlignment = 'Top'; $st.Margin = '14,0,0,0'
        if ($done -and $r -and $r.Unlocked -gt 1) { $st.Text = 'Açıldı  ' + $epoch.AddSeconds($r.Unlocked).ToLocalTime().ToString('dd.MM.yyyy'); $st.Foreground = $script:Win.FindResource('Green') }
        elseif ($done) { $st.Text = 'Açıldı'; $st.Foreground = $script:Win.FindResource('Green') }
        elseif ($r -and $r.Percent -gt 0) { $st.Text = ('%{0}' -f $r.Percent); $st.Foreground = $script:Win.FindResource('Orange') }
        else { $st.Text = 'Kilitli'; $st.Foreground = $script:Win.FindResource('TextMuted') }
        [Windows.Controls.Grid]::SetColumn($sp, 1); [Windows.Controls.Grid]::SetColumn($st, 2)
        [void]$g.Children.Add($badge); [void]$g.Children.Add($sp); [void]$g.Children.Add($st)
        [void]$u.TrophyList.Children.Add($g)
    }
}

function Update-HealthView {
    $u = $script:UI
    if (-not $u -or -not $u.ContainsKey('HealthList')) { return }
    $text = if ($script:HasCozum) { Read-PlayLogs $script:Root } else { Read-LastPlayLog $script:Root }
    $tdr = if ($script:HasRuntimes) { Get-TdrDelay } else { $null }
    $script:Health = @(Get-HealthChecks $script:Root $script:Sys $script:History $text (Get-HagsMode) $tdr)
    $u.HealthList.Children.Clear()
    $bad = 0; $nv = $false; $tdrFix = $false
    foreach ($c in $script:Health) {
        $row = New-Object Windows.Controls.StackPanel
        $row.Margin = '0,4,0,4'
        $head = New-Object Windows.Controls.StackPanel; $head.Orientation = 'Horizontal'
        $tag = New-Object Windows.Controls.TextBlock
        $key = switch ($c.Level) { 'ok' { 'Green' } 'warn' { 'Orange' } default { 'Pink' } }
        $tag.Text = switch ($c.Level) { 'ok' { 'TAMAM' } 'warn' { 'UYARI' } default { 'SORUN' } }
        $tag.Foreground = $script:Win.FindResource($key); $tag.FontWeight = 'Bold'; $tag.FontSize = 11.5; $tag.Width = 52; $tag.VerticalAlignment = 'Top'; $tag.Margin = '0,1,0,0'
        $t = New-Object Windows.Controls.TextBlock
        $t.Text = $c.Title; $t.TextWrapping = 'Wrap'; $t.FontWeight = 'SemiBold'; $t.FontSize = 13; $t.Foreground = $script:Win.FindResource('TextMain'); $t.MaxWidth = 420
        [void]$head.Children.Add($tag); [void]$head.Children.Add($t)
        [void]$row.Children.Add($head)
        if ($c.Fix) {
            $f = New-Object Windows.Controls.TextBlock
            $f.Text = $c.Fix; $f.TextWrapping = 'Wrap'; $f.FontSize = 12.5; $f.Margin = '52,2,0,0'; $f.Foreground = $script:Win.FindResource('TextDim')
            [void]$row.Children.Add($f)
        }
        [void]$u.HealthList.Children.Add($row)
        if ($c.Level -ne 'ok') { $bad++ }
        if ($c.Action -eq 'nvheap') { $nv = $true }
        if ($c.Action -eq 'tdr') { $tdrFix = $true }
    }
    $u.BtnNvFix.Visibility = $(if ($nv) { 'Visible' } else { 'Collapsed' })
    $u.BtnTdrFix.Visibility = $(if ($tdrFix) { 'Visible' } else { 'Collapsed' })
    $u.NavBadge.Text = [string]$bad
    $u.NavBadgeBox.Visibility = $(if ($bad -gt 0) { 'Visible' } else { 'Collapsed' })
    $u.HealthNote.Text = if (-not $script:Sys) { 'Sistem analizi bitince ekran kartı ve bellek kontrolleri de eklenir.' } elseif ($bad -eq 0) { 'Bilinen bir kurulum sorunu yok.' } else { ("{0} şeye bakılmalı." -f $bad) }
}

# NVIDIA shader yiginini 2048 MB yapar: GTA6.exe nv-profile --mb 2048, yonetici olarak (UAC sorar).
function Invoke-NvHeapFix {
    $exe = Join-Path $script:BinDir 'GTA6.exe'
    if (-not (Test-Path -LiteralPath $exe)) { Set-Status 'bin\GTA6.exe yok.' 'err'; return }
    try {
        $p = Start-Process -FilePath $exe -ArgumentList 'nv-profile', '--mb', '2048' -WorkingDirectory $script:BinDir -Verb RunAs -WindowStyle Hidden -PassThru -Wait
        if ($p.ExitCode -eq 0) { Set-Status 'NVIDIA shader yığını 2048 MB yapıldı. Kontrol yenileniyor...' 'ok' }
        else { Set-Status ("nv-profile çıkış kodu {0}: shader yığını ayarlanamadı." -f $p.ExitCode) 'err' }
    } catch { Set-Status 'Yönetici izni verilmedi: shader yığını değişmedi.' 'warn'; return }
    $script:Sys = $null
    Start-Analysis
}

function Invoke-SelfTest {
    $script:T_pass = 0; $script:T_fail = 0
    function Assert([bool]$cond, [string]$name, [string]$detail = '') {
        if ($cond) { $script:T_pass++; Write-Host ("  PASS  {0}" -f $name) }
        else { $script:T_fail++; Write-Host ("  FAIL  {0}  {1}" -f $name, $detail) -ForegroundColor Red }
    }
    Write-Host "== Paket: $script:Root"
    if ($script:HasVersions) {
        Assert ((ConvertTo-PandikVersion 'v2.3') -eq [version]'2.3.0') 'surum: v2.3 okunur'
        Assert ((ConvertTo-PandikVersion 'v2.0') -lt (ConvertTo-PandikVersion 'v2.2.1')) 'surum: siralama'
        $fake = @([pscustomobject]@{ Tag = 'v2.4'; Version = [version]'2.4.0'; Pre = $false }, [pscustomobject]@{ Tag = 'v2.3'; Version = [version]'2.3.0'; Pre = $false })
        Assert ((Find-PandikUpdate $fake 'v2.3').Tag -eq 'v2.4') 'surum: yeni surum bulunur'
        Assert ($null -eq (Find-PandikUpdate $fake 'v2.4')) 'surum: guncelken bildirim yok'
        Assert ((Test-PandikEntryName 'bin/GTA6.exe') -and -not (Test-PandikEntryName '../x') -and -not (Test-PandikEntryName 'C:/x') -and -not (Test-PandikEntryName '/x')) 'surum: zip yolu paketin disina cikamaz'
        Assert ($script:PandikKeep -contains 'bin/bindings.ini') 'surum: tus atamalari korunur'
    }
    if ($script:HasCozum) {
        $ts = '2026-12-20T14:21:00.000000Z'
        $fake = @("$ts INFO larp_gpu::pipeline::make: pipelines: memory floor reached for this preload group, remaining pipelines will load on demand tier=1 floor_mb=2048 avail_commit_mb=49945 avail_phys_mb=946",
            "$ts INFO larp_gpu::pipeline::make: pipelines: startup queue drained, switching to steady workers made=97565 kept_preloaded=64 preload_ram_skipped=10801")
        for ($k = 0; $k -lt 30; $k++) { $fake += ('2026-12-20T14:24:{0:00}.000000Z WARN larp_gpu::pipeline: stall on draw/dispatch ms=200' -f $k) }
        $fake += '2026-12-20T14:30:00.000000Z INFO larp_gpu::host: 14.1 fps, 70.0 ms/frame, 9000 draws/frame'
        $lm = Get-LogMetrics ($fake -join "`n")
        Assert ($lm.Floor1Phys -eq 946 -and $lm.Kept -eq 64 -and $lm.Stalls -ge 29) 'log analizi: RAM ve takilma okunur'
        $fx = @(Get-LogFindings '' $lm @{ drawn_preload_low_ram = '0' } @{} $null ($fake -join "`n"))
        Assert (@($fx | Where-Object { $_.Id -eq 'lowram' -and $_.Changes[0].Key -eq 'drawn_preload_low_ram' -and $_.Changes[0].Value -eq '1' }).Count -eq 1) 'log analizi: RAM azken on hazirlama onerilir'
        $fx2 = @(Get-LogFindings '' $lm @{ drawn_preload_low_ram = '1' } @{} $null ($fake -join "`n"))
        Assert (-not @($fx2 | Where-Object { $_.Id -eq 'lowram' }).Count) 'log analizi: acik ayar tekrar onerilmez'
        Assert ((Get-LogFindings '' (Get-LogMetrics '') @{} @{} $null '').Count -eq 0) 'log analizi: bos logda oneri yok'
        # Düzenli takılma: bir oyuncunun logundaki aralıklar (her 2,1 sn), modlu; motorun baktığı logda modun adı da vardır.
        $rl = @('2026-12-28T00:00:00.000Z  INFO larp::mods: mod loaded mod_name=ViceHook path=X:\ViceHook.dll', '2026-12-28T00:00:00.000Z  INFO larp::mods: mod left to its plugin host mod_name=Kotu Mod path=X:\Kotu Mod.asi host=X:\ViceHook.dll', '2026-12-28T00:00:01.000Z  INFO larp_gpu::host: 30.0 fps, 33.3 ms/frame, 5000 draws/frame')
        for ($ri = 1; $ri -le 16; $ri++) { $rl += ('2026-12-28T00:00:{0:00}.{1:000}Z  WARN larp_gpu::host: hitch: frame interval exceeded threshold dt_ms=300.0' -f [math]::Floor(2.1 * $ri), [int](1000 * ((2.1 * $ri) % 1))) }
        $rm = Get-LogMetrics ($rl -join "`n"); $rf = @((Get-LogFindings '' $rm @{} @{} $null ($rl -join "`n")) | Where-Object { $_.Id -eq 'ritim' })
        Assert ($rm.Rhythm -and [math]::Abs($rm.Rhythm.Every - 2.1) -lt 0.05 -and $rf.Count -eq 1 -and $rf[0].Why -match 'kotu mod, vicehook' -and $rf[0].Changes.Count -eq 0) 'log analizi: duzenli takilma bulunur, modlar sayilir'
        $rl += '2026-12-28T00:00:40.000Z  WARN larp_gpu::rhythm: hitch rhythm: this ran inside the title''s threads in the late frames module=ViceHook.dll seen=6 looks=6'
        $rl += '2026-12-28T00:00:40.000Z  WARN larp_gpu::rhythm: hitch rhythm: this ran inside the title''s threads in the late frames module=Kotu Mod.asi seen=5 looks=6'
        $rt = $rl -join "`n"; $rf = @((Get-LogFindings '' (Get-LogMetrics $rt) @{} @{} $null $rt) | Where-Object { $_.Id -eq 'ritim' })
        Assert ($rf.Count -eq 1 -and $rf[0].Why -match '5 tanesinde oyunun içinde Kotu Mod\.asi') 'log analizi: duzenli takilmada modun adi soylenir'
        Assert ($null -eq (Get-Rhythm @(0, 0.4, 3, 9.5, 10, 17, 19, 30, 31, 45, 46.2)) -and $null -eq (Get-Rhythm @())) 'log analizi: duzensiz takilma ritim sayilmaz'
        if ($script:HasMods) { Test-Mods { param($n, $is) Assert $is $n } } else { Assert $false 'modlar.ps1 pakette' }
        Assert ((Test-OptValue 'mods' '0') -and -not (Test-OptValue 'mods' '2') -and $script:OptDefaults['mods'] -eq '1') 'ayar: mods'
        $dm = Get-LogMetrics ''; $dm.WorldSec = 300.0; $dm.BigHitches = 4
        $ds = { param($ram, $on) @((Get-LogFindings '' $dm @{ direct_reads = $on; memory_saver = '1' } @{} ([pscustomobject]@{ Ram = [pscustomobject]@{ TotalGB = $ram } }) '') | Where-Object { $_.Id -eq 'dosyaoku' }) }
        Assert (@(& $ds 15.9 '0').Count -eq 1 -and @(& $ds 15.9 '1').Count -eq 0 -and @(& $ds 31.9 '0').Count -eq 0 -and (& $ds 15.9 '0')[0].Changes[0].Key -eq 'direct_reads') 'log analizi: uzun donmada onbellege girmeden okuma onerilir'
        Assert (Test-OptValue 'drawn_preload_low_ram' '1') 'log analizi: onerdigi ayar gecerli'
        $slow = @('2026-12-21T19:47:51.121249Z INFO larp_gpu::nvprofile: NVIDIA driver profile: the shader heap setting is set', '2026-12-21T19:51:54.121249Z INFO larp_gpu::host: host device: selected hardware adapter') -join "`n"
        $sm = Get-LogMetrics $slow
        Assert ([int]$sm.DeviceSec -eq 243 -and @((Get-LogFindings '' $sm @{} @{} $null $slow) | Where-Object { $_.Id -eq 'dxcache' }).Count -eq 1) 'log analizi: gec acilan ekran karti surucusu bulunur'
        Assert ((Get-LogMetrics ($slow -replace '19:51:54', '19:47:53')).DeviceSec -lt 20) 'log analizi: hizli acilan surucude uyari yok'
    }
    # --- calisma kopyasi: orijinal test paketine dokunma
    $work = Join-Path ([IO.Path]::GetTempPath()) ('werfesr-selftest-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Path $work)
    # Only what the tests read: the package's own files, bin's top-level files and the title's settings folder.
    # Never the runtime folders, the cache or the saves (a whole package filled a small C: drive).
    Get-ChildItem -LiteralPath $script:Root -File | Copy-Item -Destination $work -Force
    [void](New-Item -ItemType Directory -Force (Join-Path $work 'bin'))
    Get-ChildItem -LiteralPath (Join-Path $script:Root 'bin') -File -ErrorAction SilentlyContinue | Copy-Item -Destination (Join-Path $work 'bin') -Force
    $titleDir = Join-Path $script:Root 'data\7952987A'
    if (Test-Path -LiteralPath $titleDir) {
        [void](New-Item -ItemType Directory -Force (Join-Path $work 'data\7952987A'))
        Get-ChildItem -LiteralPath $titleDir -File | Copy-Item -Destination (Join-Path $work 'data\7952987A') -Force
    }
    $origRoot = $script:Root
    $script:Root = $work; $script:BinDir = Join-Path $work 'bin'
    $script:F10Path = Join-Path $work 'data\7952987A\settings.ini'
    $script:CtlPath = Join-Path $work 'controls.ini'
    $script:MsPath = Join-Path $work 'data\7952987A\menu_style.ini'
    $oldCtl = Join-Path $work 'data\7952987A\controls.ini'
    $oldCtlHash = if (Test-Path $oldCtl) { (Get-FileHash $oldCtl).Hash } else { '' }
    $script:OptPath = Join-Path $work 'options.ini'
    # Kullanicinin bilerek kurdugu DLSS 5 Uplift isareti test kopyasinin saglik kontrolu sayilarini bozmasin.
    foreach ($n in 'dlss5-uplift.installed', 'nvngx_latewarp.dll') { $upm = Join-Path $work "bin\$n"; if (Test-Path -LiteralPath $upm) { Remove-Item -LiteralPath $upm -Force } }
    # Yeni cikarilmis bir pakette options.ini yok (ilk acilista varsayilandan yapilir): test kopyasinda da yap.
    if (-not (Test-Path -LiteralPath $script:OptPath) -and (Test-Path -LiteralPath (Join-Path $origRoot 'options.varsayilan.ini'))) { Copy-Item -LiteralPath (Join-Path $origRoot 'options.varsayilan.ini') -Destination $script:OptPath }
    $script:BackedUp = @{}
    try {
        Write-Host '== Sema'
        $script:Schema = Import-Schema
        Assert ($null -ne $script:Schema) 'sema yuklendi'
        Initialize-KeyCanon
        Set-CtlMode
        Write-Host ("   kaynak: {0}; {1} ayar, {2} kontrol, {3} kontrol ayari, {4} tus adi" -f $script:Schema.Source, $script:Schema.Settings.Count, $script:Schema.Keyboard.Count, $script:Schema.CtlSettings.Count, $script:Schema.Keys.Count)
        Assert ($script:Schema.Source -like 'GTA6.exe schema*') 'sema dogrudan GTA6.exe schema ile okundu' $script:Schema.Source
        Assert ($script:Schema.Settings.Count -ge 104) 'F10 ayar sayisi >= 104'
        Assert ($script:Schema.Keyboard.Count -le 1 -or ($script:Schema.Keyboard.Count -ge 24 -and $script:Schema.CtlSettings.Count -eq 5)) 'en az 24 kontrol + 5 kontrol ayari' "$($script:Schema.Keyboard.Count) kontrol"
        Assert ($script:Schema.ByKey.ContainsKey('game_language') -and ($script:Schema.Keyboard.Count -le 1 -or $script:CtlMode -eq 'bindings' -or $script:Schema.ByKey.ContainsKey('language'))) 'language ve game_language var'
        $missingCtl = @($script:Schema.Keyboard | Where-Object { $script:Schema.Keyboard.Count -gt 1 } | Where-Object { -not $script:ControlText.ContainsKey([string]$_.key) } | ForEach-Object { $_.key })
        Assert ($missingCtl.Count -eq 0) 'her kontrolun Turkce metni var' ($missingCtl -join ',')
        $missingText = @($script:Schema.Settings | Where-Object { -not $script:SettingText.ContainsKey([string]$_.key) } | ForEach-Object { $_.key })
        Assert ($missingText.Count -eq 0) 'her ayarin Turkce metni var' ($missingText -join ',')

        Write-Host '== INI birim testleri (bellekte)'
        foreach ($eol in @("`r`n", "`n")) {
            $name = if ($eol -eq "`n") { 'LF' } else { 'CRLF' }
            $tmp = Join-Path $work 'unit.ini'
            $txt = ((@('; ust yorum', '', '[picture]', '; a icin', 'a = 1', 'b = x', '', '; ikinci bolum', '[untested]', '; c icin', 'c = 3', '') -join $eol))
            [IO.File]::WriteAllText($tmp, $txt, (New-Object Text.UTF8Encoding($false)))
            $ini = Read-IniFile $tmp
            Assert ($ini.Eol -eq $eol) "$name satir sonu algilandi"
            [void](Set-IniValue $ini 'a' '2' 'picture' -AnySection)
            [void](Set-IniValue $ini 'c' '9' 'picture' -AnySection)   # baska bolumdeki anahtar: yerinde degisir
            [void](Set-IniValue $ini 'd' 'new' 'picture' -AnySection) # yeni: picture bolumunun sonuna
            [void](Set-IniValue $ini 'e' 'v' 'yeni' -AnySection)      # yeni bolum
            Write-IniFile $ini
            $after = [IO.File]::ReadAllText($tmp)
            $exp = ((@('; ust yorum', '', '[picture]', '; a icin', 'a = 2', 'b = x', 'd = new', '', '; ikinci bolum', '[untested]', '; c icin', 'c = 9', '', '[yeni]', 'e = v', '') -join $eol))
            Assert ($after -ceq $exp) "$name round-trip beklenen metin" ($after -replace "`r", '\r' -replace "`n", '\n')
        }
        # ayni anahtar iki bolumde (controls): bolum sinirli yazma
        $tmp = Join-Path $work 'unit2.ini'
        [IO.File]::WriteAllText($tmp, "prompts = pad`n`n[keyboard]`nA = Shift, Enter`nLookUp = `n`n[gamepad]`nA = A`n", (New-Object Text.UTF8Encoding($false)))
        $ini = Read-IniFile $tmp
        [void](Set-IniValue $ini 'A' 'Space' 'keyboard')
        [void](Set-IniValue $ini 'LookUp' 'Q' 'keyboard')
        [void](Set-IniValue $ini 'A' 'B' 'gamepad')
        [void](Set-IniValue $ini 'prompts' 'keys' '')
        Write-IniFile $ini
        Assert (([IO.File]::ReadAllText($tmp)) -ceq "prompts = keys`n`n[keyboard]`nA = Space`nLookUp = Q`n`n[gamepad]`nA = B`n") 'bolum sinirli yazma (A klavye/gamepad ayri)' ([IO.File]::ReadAllText($tmp))
        # options: bolumsuz, sona ekle
        $tmp = Join-Path $work 'unit3.ini'
        [IO.File]::WriteAllText($tmp, "; x`nframe_rate = 60`n`n; son`ncache_dir = default`n", (New-Object Text.UTF8Encoding($false)))
        $ini = Read-IniFile $tmp
        [void](Set-IniValue $ini 'newkey' '1' '')
        Write-IniFile $ini
        Assert (([IO.File]::ReadAllText($tmp)) -ceq "; x`nframe_rate = 60`n`n; son`ncache_dir = default`nnewkey = 1`n") 'bolumsuz dosyada eksik anahtar sona eklenir'

        $realOpt = $script:OptPath; $script:OptPath = Join-Path $work 'unit4.ini'
        [IO.File]::WriteAllText($script:OptPath, "frame_rate = 40 ; elle yazilmis not`nram_v115 = 1`ncache_dir = D:\C#\cache`n")
        $ov = Read-OptValues; $script:OptPath = $realOpt
        Assert ($ov['frame_rate'] -ceq '40' -and $ov['ram_v115'] -ceq '1' -and $ov['cache_dir'] -ceq 'D:\C#\cache') 'options: satir sonu aciklamasi degere karismaz, yeni ayar okunur'
        Assert (@('detailed_logs', 'stability_guards', 'ram_v115', 'xess_free_base' | Where-Object { -not $script:OptDefaults.Contains($_) }).Count -eq 0) 'options: yeni ayarlar launcher tarafindan okunur'
        if ($script:Schema.Keyboard.Count -ge 24 -and $script:Schema.ByKey.ContainsKey('language')) {
        Write-Host '== Gercek dosyalarla degisim (diff)'
        Initialize-State
        $st = $script:St
        $beforeF10 = [IO.File]::ReadAllLines($script:F10Path)
        $beforeCtl = [IO.File]::ReadAllLines($script:CtlPath)
        $beforeOpt = [IO.File]::ReadAllLines($script:OptPath)
        $st.F10Cur['upscaler'] = 'dlss'; $st.F10Cur['reflex'] = 'on'; $st.F10Cur['texture_detail'] = '1 level down';         $st.KbCur['jump'] = 'Space, Enter'; $st.KbCur['sprint'] = 'Ctrl'; $st.KbCur['dpad_up'] = 'Up'; $st.CsCur['sensitivity'] = '2.5'; $st.CsCur['wheel_invert'] = '1'
        $st.F10Cur['game_language'] = 'turkce'
        $st.OptCur['frame_rate'] = '30'; $st.OptCur['mouse_sensitivity'] = '0.0020'; $st.OptCur['cache_dir'] = 'D:\WERFESR-cache'
        $ch = Get-Changes
        Assert ($ch.Count -eq 12) 'degisiklik sayisi' ("sayi=$($ch.Count)")
        $nf = Save-F10; $nc = Save-Controls; $no = Save-Options
        Assert ($nf -eq 4 -and $nc -eq 5 -and $no -eq 3) 'yazilan sayilar' "$nf/$nc/$no"
        function Show-Diff($b, $a, $label) {
            $d = Compare-Object -ReferenceObject $b -DifferenceObject $a
            Write-Host "   --- $label (ilk/son satir fark)"
            foreach ($x in $d) { Write-Host ("   {0} {1}" -f $(if ($x.SideIndicator -eq '=>') { '+' } else { '-' }), $x.InputObject) }
            return @($d)
        }
        $afterF10 = [IO.File]::ReadAllLines($script:F10Path)
        $d = Show-Diff $beforeF10 $afterF10 'settings.ini'
        Assert ($d.Count -eq 8) 'settings.ini: yalniz 4 satir degisti (4 eski + 4 yeni)' "fark=$($d.Count)"
        Assert (@($afterF10 | Where-Object { $_.StartsWith(';') }).Count -eq @($beforeF10 | Where-Object { $_.StartsWith(';') }).Count) 'settings.ini: yorum sayisi ayni'
        $afterCtl = [IO.File]::ReadAllLines($script:CtlPath)
        $d = Show-Diff $beforeCtl $afterCtl 'controls.ini'
        Assert ($d.Count -eq 8) 'controls.ini: 3 satir degisti + 2 satir eklendi' "fark=$($d.Count)"
        Assert (@($afterCtl | Where-Object { $_.StartsWith(';') }).Count -eq @($beforeCtl | Where-Object { $_.StartsWith(';') }).Count) 'controls.ini: yorum sayisi ayni'
        Assert ((Get-FileHash $oldCtl).Hash -eq $oldCtlHash) 'eski data controls.ini dosyasina dokunulmadi'
        $afterOpt = [IO.File]::ReadAllLines($script:OptPath)
        $d = Show-Diff $beforeOpt $afterOpt 'options.ini'
        Assert ($d.Count -eq 6) 'options.ini: 3 satir degisti' "fark=$($d.Count)"
        Assert (@($afterOpt | Where-Object { $_.StartsWith(';') }).Count -eq @($beforeOpt | Where-Object { $_.StartsWith(';') }).Count) 'options.ini: yorum sayisi ayni'
        # tekrar oku: degerler tutuyor
        Initialize-State
        Assert ($script:St.F10Orig['upscaler'] -ceq 'dlss' -and $script:St.F10Orig['game_language'] -ceq 'turkce' -and $script:St.F10Orig['language'] -ceq 'default') 'F10 degerleri geri okundu (language ve game_language ayri)'
        Assert ($script:St.KbOrig['jump'] -ceq 'Space, Enter' -and $script:St.KbOrig['sprint'] -ceq 'Ctrl' -and $script:St.KbOrig['dpad_up'] -ceq 'Up' -and $script:St.CsOrig['sensitivity'] -ceq '2.5' -and $script:St.CsOrig['wheel_invert'] -ceq '1') 'kontroller geri okundu'
        Assert ($script:St.KbOrig['reload'] -ceq 'R' -and $script:St.KbOrig['focus'] -ceq 'CapsLock' -and $script:St.CsOrig['invert_y'] -ceq '0') 'dokunulmayan kontroller ayni (SHIFT -> Shift gibi yazilis duzeltmesi dahil)'
        # temizle -> none yazilir
        $script:St.KbCur['focus'] = ''; [void](Save-Controls)
        Assert ((Get-IniValue (Read-IniFile $script:CtlPath) 'focus' '') -ceq 'none') 'bos kontrol none olarak yazilir'
        Initialize-State
        Assert ($script:St.KbOrig['focus'] -ceq '' -and $script:St.KbOrig['dpad_up'] -ceq 'Up') 'none geri okununca bos'
        $script:St.CsCur['sensitivity'] = '9'
        $threw = $false; try { [void](Save-Controls) } catch { $threw = $true }
        Assert $threw 'gecersiz hassasiyet reddedilir'
        $script:St.CsCur['sensitivity'] = $script:St.CsOrig['sensitivity']
        $script:St.KbCur['jump'] = 'FooKey'
        $threw = $false; try { [void](Save-Controls) } catch { $threw = $true }
        Assert $threw 'semada olmayan tus reddedilir'
        $script:St.KbCur['jump'] = $script:St.KbOrig['jump']
        Assert ($script:St.OptOrig['frame_rate'] -ceq '30' -and $script:St.OptOrig['cache_dir'] -ceq 'D:\WERFESR-cache') 'options degerleri geri okundu'
        # gecersiz deger yazilmaz
        $script:St.F10Cur['upscaler'] = 'bogus'
        $threw = $false; try { [void](Save-F10) } catch { $threw = $true }
        Assert $threw 'sema disi F10 degeri reddedilir'
        $script:St.F10Cur['upscaler'] = $script:St.F10Orig['upscaler']
        $script:St.OptCur['frame_rate'] = '75'
        $threw = $false; try { [void](Save-Options) } catch { $threw = $true }
        Assert $threw 'gecersiz options degeri reddedilir'
        $script:St.OptCur['frame_rate'] = $script:St.OptOrig['frame_rate']
        # dosya yoksa olusur
        Remove-Item -LiteralPath $script:CtlPath, $script:F10Path -Force
        Initialize-State
        Assert ($script:St.KbOrig['move_up'] -ceq 'W' -and $script:St.KbOrig['sprint'] -ceq 'Shift' -and $script:St.CsOrig['sensitivity'] -ceq '1.0') 'controls.ini yokken varsayilanlar'
        $script:St.F10Cur['upscaler'] = 'fsr'; $script:St.KbCur['jump'] = 'Z'
        [void](Save-F10); [void](Save-Controls)
        $f = [IO.File]::ReadAllText($script:F10Path)
        Assert ($f -match '\[picture\]' -and $f -match '\[untested\]' -and $f -match 'upscaler = fsr') 'settings.ini yokken iki bolumle olusturuldu'
        $c = [IO.File]::ReadAllText($script:CtlPath)
        Assert ($c -match '(?m)^jump = Z\r?$' -and $c -notmatch 'move_up' -and $c -notmatch '\[') 'controls.ini yokken yalniz degisen satirla olusturuldu (bolumsuz)'
        Assert ((Get-Content ($script:F10Path + '.launcher-yedek') -Raw) -ceq (Get-Content (Join-Path $origRoot 'data\7952987A\settings.ini') -Raw)) 'ilk kayitta olusan .launcher-yedek orijinalin aynisi'

        Write-Host '== Tus esleme'
        $bad = @()
        foreach ($k in [Enum]::GetValues([Windows.Input.Key])) {
            $g = ConvertTo-GameKey ([string]$k)
            if ($g -and $g -cnotin $script:Schema.Keys) { $bad += "$k->$g" }
        }
        Assert ($bad.Count -eq 0) 'esleme sonuclarinin hepsi sema tus adi' ($bad -join ',')
        Assert ((ConvertTo-GameKey 'D5') -eq '5' -and (ConvertTo-GameKey 'NumPad3') -eq 'Num3' -and (ConvertTo-GameKey 'F24') -eq '0x87' -and (ConvertTo-GameKey 'Oem7') -eq 'Quote' -and (ConvertTo-GameKey 'Oem1') -eq 'Semicolon' -and (ConvertTo-GameKey 'LeftShift') -eq 'Shift') 'ornek tus esleri'
        Assert ((ConvertTo-GameMouse 'XButton2') -eq 'Mouse5') 'fare dugmeleri'

        } else { Write-Host '  (Motor: larp kontrol testleri atlandi: motor kendi bindings.ini dosyasini kullaniyor)' }
        if ($script:CtlMode -eq 'bindings') {
            Write-Host '== Kontroller: bindings.ini'
            Assert ($script:Schema.Keyboard.Count -ge 30 -and $script:Schema.Keys -contains 'Mouse1' -and $script:CtlPath -like '*bin\bindings.ini') 'motor kontrolleri semada, yol bin\bindings.ini' "kontrol=$($script:Schema.Keyboard.Count) yol=$($script:CtlPath)"
            $missingTr = @($script:Schema.Keyboard | Where-Object { -not $script:ControlText.ContainsKey([string]$_.key) } | ForEach-Object { $_.key })
            Assert ($missingTr.Count -eq 0) 'her motor kontrolunun Turkce adi var' ($missingTr -join ', ')
            [void](New-Item -ItemType Directory -Force -Path $script:BinDir)
            [IO.File]::WriteAllText($script:CtlPath, "# motor`nAimSensitivity = 0.003`nInvertY = 0`nMoveUp = W`nB = R, Backspace`n")
            Initialize-State
            $st = $script:St
            Assert ($st.CsOrig['sensitivity'] -ceq '2.0' -and $st.KbOrig['MoveUp'] -ceq 'W' -and $st.KbOrig['B'] -ceq 'R, Backspace') 'bindings.ini okunur (0.003 = 2.0 carpan)' "sens=$($st.CsOrig['sensitivity']) up=$($st.KbOrig['MoveUp'])"
            $st.KbCur['MoveUp'] = 'Up'; $st.CsCur['sensitivity'] = '1.0'; $st.CsCur['invert_y'] = '1'; $st.CsCur['wheel_invert'] = '1'
            [void](Save-Controls)
            $t = [IO.File]::ReadAllText($script:CtlPath)
            Assert ($t -match '(?m)^MoveUp = Up\r?$' -and $t -match '(?m)^AimSensitivity = 0\.0015\r?$' -and $t -match '(?m)^InvertY = 1\r?$' -and $t -notmatch 'wheel_invert' -and $t -match '^# motor') 'Kontroller bindings.ini''ye motorun adlariyla yazilir' $t
        }
        Write-Host '== Sistem analizi'
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $sys = Get-SystemInfo -Root $script:Root -CacheDir 'default'
        $sw.Stop()
        Write-Host ("   sure: {0:N1} sn" -f $sw.Elapsed.TotalSeconds)
        foreach ($l in (Format-SystemReport $sys)) { Write-Host "   $l" }
        Assert ($null -ne $sys.MainGpu) 'ana ekran karti bulundu'
        Assert ($sys.Ram.TotalGB -gt 0 -and $sys.Cpu.Threads -gt 0) 'RAM ve CPU okundu'
        Assert ($null -ne $sys.CacheDrive -and $sys.CacheDrive.Kind) 'cache disk turu okundu'
        $tr = Get-GpuTraits $sys
        Write-Host ("   GPU ozellikleri: {0}" -f (($tr.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join '; '))

        Write-Host '== Hazir ayarlar'
        Initialize-State
        $presets = Get-Presets $tr
        foreach ($p in $presets) {
            $res = Resolve-Preset $p $script:Schema $script:St.F10Cur $script:St.OptCur
            Write-Host ("   [{0}] {1}: {2} degisiklik, {3} ayni, {4} atlanan" -f $p.Id, $p.Title, $res.Changes.Count, $res.Same, $res.Skipped.Count)
            foreach ($c in $res.Changes) { Write-Host ("        {0,-34} {1} -> {2}" -f $c.Label, $c.Old, $c.New) }
            foreach ($c in $res.Skipped) { Write-Host ("        ATLANDI {0} = {1} ({2})" -f $c.Key, $c.Value, $c.Reason) }
            Assert ($res.Skipped.Count -eq 0) "$($p.Id): tum degerler semada var" (($res.Skipped | ForEach-Object { $_.Key }) -join ',')
            $allValid = $true
            foreach ($c in $res.Changes) { if ($c.Kind -eq 'f10' -and -not (Test-F10Value $script:Schema $c.Key $c.New)) { $allValid = $false } }
            Assert $allValid "$($p.Id): degisikliklerin hepsi gecerli secenek"
        }
        # sema degisse bile atlanir: bilerek yok bir deger
        $fake = [pscustomobject]@{ Id = 'x'; Title = 'x'; Desc = ''; Opt = [ordered]@{ frame_rate = '99' }; F10 = [ordered]@{ upscaler = 'no-such-upscaler'; nope_key = 'on'; reflex = 'on' } }
        $res = Resolve-Preset $fake $script:Schema $script:St.F10Cur $script:St.OptCur
        Assert ($res.Skipped.Count -eq 3 -and $res.Changes.Count -le 1) 'sema disi degerler atlanir' ("atlanan=$($res.Skipped.Count)")

        $langKeys = @('language', 'game_language')
        $touch = @($presets | ForEach-Object { $_.F10.Keys } | Where-Object { $_ -in $langKeys })
        Assert ($touch.Count -eq 0) 'hazir ayarlar language / game_language dokunmaz'
        $newOk = @($presets | Where-Object { -not ($_.F10.Contains('rt_directional_shadows') -and $_.F10.Contains('bvh_quality') -and $_.Opt.Contains('mip_bias') -and $_.Opt.Contains('anisotropy16') -and $_.Opt.Contains('ray_reconstruction')) }).Count -eq 0
        Assert $newOk 'hazir ayarlar ray tracing, net doku, 16x filtre ve Ray Reconstruction ayarlarini da kurar'
        $pot = $presets | Where-Object { $_.Id -eq 'potato' }
        Assert (@($presets | Where-Object { $_.Id -notlike 'sh*' -and $_.Opt['fg_low_latency'] -ne '1' }).Count -eq 0) 'hazir ayarlar az gecikmeli kare uretimini acar (2 tampon)'
        Assert (@($presets | Where-Object { $_.Id -like 'sh*' }).Count -eq 4 -and @($presets | Where-Object { $_.Id -like 'sh*' -and $_.Opt['shadder_tier'] -notin '6gb_smooth', '6gb_max_fps', '8gb_high', '16gb_ultra' }).Count -eq 0) 'the base hazir ayarlari: dort kademe'
        $realX = $presets | Where-Object { $_.Id -eq 'real_x' }; $realS = $presets | Where-Object { $_.Id -eq 'real_s' }; $realPro = $presets | Where-Object { $_.Id -eq 'real_pro' }
        Assert ($realX.Opt['console'] -eq 'x' -and $realX.F10['resolution'] -eq '3840x2160' -and $realX.F10['upscaler_mode'] -eq 'quality' -and $realX.F10['deepsurface_quality'] -eq 'default' -and $realX.F10['hair_gpu_memory_budget'] -eq 'default' -and $realX.F10['shadow_particle_shadows'] -eq 'default') 'gercek Series X: 1440p cizim, 4K cikis, ayarlar oyunun kendi degeri'
        Assert ($realS.Opt['console'] -eq 's' -and $realS.F10['resolution'] -eq '1920x1080' -and $realPro.F10['rt_directional_shadows'] -eq 'high' -and $realX.F10['rt_directional_shadows'] -eq 'default') 'gercek Series S 720p/1080p; RT golge yalniz PS5 Pro'
        Assert ($pot.Opt['ray_reconstruction'] -eq '0' -and $pot.Opt['anisotropy16'] -eq '0' -and $pot.F10['rt_local_shadows'] -eq 'low') 'Patates: Ray Reconstruction ve 16x kapali, RT dusuk'
        # Her hazir ayar motorla eslesmeli: her F10 anahtari semada ve gecerli, her paket ayari gecerli ve motorun okudugu bir ayar.
        foreach ($trx in @(
                [pscustomobject]@{ Rtx = $true; Rtx40 = $true; Nvidia = $true; VramGB = 16 },
                [pscustomobject]@{ Rtx = $true; Rtx40 = $false; Nvidia = $true; VramGB = 8 },
                [pscustomobject]@{ Rtx = $false; Rtx40 = $false; Nvidia = $false; VramGB = 6 })) {
            foreach ($p in (Get-Presets $trx)) {
                $r = Resolve-Preset $p $script:Schema @{} @{}
                $bad = @($r.Skipped | ForEach-Object { "$($_.Key)=$($_.Value) ($($_.Reason))" })
                $bad += @($p.Opt.Keys | Where-Object { Test-DeadOnEngine ([string]$_) } | ForEach-Object { "$_ motorda okunmuyor" })
                Assert ($bad.Count -eq 0) ("hazir ayar motorla esles: {0} (VRAM {1})" -f $p.Id, $trx.VramGB) ($bad -join '; ')
            }
        }
        $script:St.OptCur['mfg_unlocker'] = '1'
        [void](New-Item -ItemType Directory -Force (Join-Path $script:BinDir 'mfg'))
        [IO.File]::WriteAllBytes((Join-Path $script:BinDir 'mfg\MFGUnlocker.dll'), [byte[]](1))
        $withMfg = Get-Presets (@{ Rtx = $true; Rtx40 = $false; Nvidia = $true; VramGB = 12 })
        Assert (@($withMfg | Where-Object { $_.Id -ne 'natural' -and $_.F10.Contains('frame_generator') -and $_.F10['frame_generator'] -ne 'dlss' }).Count -eq 0) 'MFG acikken RTX 30da hazir ayarlar DLSS kare uretimi secer'
        $nat = @($withMfg | Where-Object { $_.Id -eq 'natural' })[0]
        $con = @($withMfg | Where-Object { $_.Id -eq 'console' })[0]
        Assert ($con -and $con.F10['upscaler'] -eq 'off' -and $con.F10['frame_generation'] -eq 'off' -and $con.Opt['mip_bias'] -eq 'off' -and $con.Opt['anisotropy16'] -eq '0' -and $con.F10['rt_directional_shadows'] -eq 'default' -and $con.F10['global_illumination_quality'] -eq 'default') 'konsol birebir: oyunun kendi buyutucusu ve ayarlari, PC eklemeleri kapali'
        Assert ($nat -and $nat.F10['frame_generator'] -eq 'fsr' -and $nat.Opt['mfg_unlocker'] -eq '0' -and $nat.Opt['dlss_preset'] -eq 'K' -and $nat.F10['upscaler_mode'] -eq 'quality') 'dogal goruntu: FSR kare uretimi, MFG kapali, RTX 30da DLSS K, kalite modu'
        Remove-Item -LiteralPath (Join-Path $script:BinDir 'mfg\MFGUnlocker.dll'); $script:St.OptCur['mfg_unlocker'] = '0'
        $all = @($presets | ForEach-Object { $_.F10.Keys } | Sort-Object -Unique)
        Write-Host ("   hazir ayarlarin dokundugu F10 anahtarlari: {0}" -f $all.Count)

        Write-Host '== Oneri'
        function Mk($vram, $ram, $kind, $name) {
            [pscustomobject]@{ MainGpu = [pscustomobject]@{ Name = $name; Vendor = 'NVIDIA'; VramBytes = [double]($vram * 1GB) }; Ram = [pscustomobject]@{ TotalGB = $ram }
                GameDrive = [pscustomobject]@{ Kind = $kind; Letter = 'D' }; CacheDrive = [pscustomobject]@{ Kind = 'SSD' } }
        }
        # Get-Recommendation hep "auto" der; seçtikleri bilgisayara göre değişmeli.
        $cases = @(
            @{ n = 'RTX 4090, 64 GB'; s = (Mk 24 63.9 'SSD' 'NVIDIA GeForce RTX 4090'); res = '3840x2160'; mode = 'quality'; con = 'x'; ram = '0'; vr = '0'; gi = 'high' }
            @{ n = 'RTX 3060 12 GB, 16 GB (bu PC)'; s = (Mk 12 15.9 'SSD' 'NVIDIA GeForce RTX 3060'); res = '2560x1440'; mode = 'quality'; con = 'x'; ram = '1'; vr = '1'; gi = 'default' }
            @{ n = 'RTX 3060 Ti 8 GB, 16 GB'; s = (Mk 8 15.9 'SSD' 'NVIDIA GeForce RTX 3060 Ti'); res = '1920x1080'; mode = 'quality'; con = 'x'; ram = '1'; vr = '1'; gi = 'default' }
            @{ n = 'RTX 4070 12 GB, 32 GB'; s = (Mk 12 31.9 'SSD' 'NVIDIA GeForce RTX 4070'); res = '3840x2160'; mode = 'quality'; con = 'x'; ram = '0'; vr = '1'; gi = 'default' }
            @{ n = 'RTX 4060 8 GB, 16 GB'; s = (Mk 8 15.9 'SSD' 'NVIDIA GeForce RTX 4060'); res = '1920x1080'; mode = 'quality'; con = 'x'; ram = '1'; vr = '1'; gi = 'default' }
            @{ n = 'GTX 1060 6 GB, 16 GB, HDD'; s = (Mk 6 15.9 'HDD' 'NVIDIA GeForce GTX 1060'); res = '1920x1080'; mode = 'performance'; con = 's'; ram = '1'; vr = '1'; gi = 'default' }
            @{ n = 'RTX 4060 Laptop 8 GB, 16 GB'; s = (Mk 8 15.9 'SSD' 'NVIDIA GeForce RTX 4060 Laptop GPU'); res = '1920x1080'; mode = 'quality'; con = 'x'; ram = '1'; vr = '1'; gi = 'default' }
        )
        foreach ($c in $cases) {
            $t1 = Get-GpuTraits $c.s
            $p = Get-AutoPlan $c.s $t1
            $got = "$($p.F10['resolution'])/$($p.F10['upscaler_mode'])/$($p.Opt['console'])/ram$($p.Opt['fresh_writes'])/vram$($p.Opt['vram_pack'])/$(if ($p.F10.Contains('global_illumination_quality')) { $p.F10['global_illumination_quality'] } else { 'default' })"
            Assert ($got -eq "$($c.res)/$($c.mode)/$($c.con)/ram$($c.ram)/vram$($c.vr)/$($c.gi)") ("otomatik ayar: {0}" -f $c.n) "bulunan=$got"
            Assert ($p.Opt['direct_reads'] -eq $c.ram) ("otomatik ayar, onbellege girmeden okuma: {0}" -f $c.n) "bulunan=$($p.Opt['direct_reads'])"
            Assert ($p.Opt['hand_shaders'] -eq '1' -and $p.Opt['free_copies'] -eq '1') ("otomatik ayar, hizli shader ve serbest kopya: {0}" -f $c.n) "bulunan=$($p.Opt['hand_shaders'])/$($p.Opt['free_copies'])"
            Assert ($p.Opt['known_variants'] -eq '1' -and $p.Opt['amd_fixes'] -eq '0' -and $p.Opt['card_reserve'] -eq $c.vr -and $p.Opt['title_heap_high'] -eq $c.vr -and -not $p.Opt.Contains('water_glass') -and -not $p.Opt.Contains('direct_writes')) ("otomatik ayar, hazir shader listesi ve kart bellegi: {0}" -f $c.n) "bulunan=$($p.Opt['known_variants'])/$($p.Opt['amd_fixes'])/$($p.Opt['card_reserve'])"
            # Oyunda denenmemis ayara otomatik ayar dokunmaz.
            Assert (@('fast_textures', 'texture_keep', 'textures_around', 'finer_textures', 'drive_textures', 'world_loader', 'soft_arrival', 'light_probes' | Where-Object { $p.Opt.Contains($_) }).Count -eq 0) ("otomatik ayar, dokular daha cabuk ayarlarina dokunmaz: {0}" -f $c.n)
            $full = (Get-Presets $t1 $c.s) | Where-Object { $_.Id -eq 'auto' }
            $rs = Resolve-Preset $full $script:Schema @{} @{}
            $dead = @($full.Opt.Keys | Where-Object { Test-DeadOnEngine ([string]$_) })
            Assert ($rs.Skipped.Count -eq 0 -and $dead.Count -eq 0) ("otomatik ayar motorla esles: {0}" -f $c.n) ((@($rs.Skipped | ForEach-Object { $_.Key }) + $dead) -join ',')
            Write-Host ("        {0}: {1}" -f $c.n, ($p.Reasons -join ' | '))
        }
        $rx = [pscustomobject]@{ MainGpu = [pscustomobject]@{ Name = 'AMD Radeon RX 7800 XT'; Vendor = 'AMD'; VramBytes = [double](16GB) }; Ram = [pscustomobject]@{ TotalGB = 31.9 } }
        $p = Get-AutoPlan $rx (Get-GpuTraits $rx)
        Assert ($p.F10['upscaler'] -eq 'fsr' -and $p.F10['frame_generator'] -eq 'fsr' -and $p.F10['reflex'] -eq 'off' -and $p.Opt['driver_cache_ssd'] -eq '0' -and $p.Opt['hand_shaders'] -eq '0' -and $p.Opt['free_copies'] -eq '0' -and $p.Opt['dlss_int8'] -eq '0' -and $p.Opt['recording_threads'] -eq 'default') 'otomatik ayar: AMD kartta NVIDIA ozellikleri kapali'
        Assert ($p.Opt['amd_fixes'] -eq '1' -and $p.Opt['card_reserve'] -eq '0') 'otomatik ayar: AMD duzeltmeleri acik, 16 GB kartta bellek ayirmasi kapali'
        # ilk acilis: yalniz auto_setup = 1 iken uygulanir, bir kez
        $keepSys = $script:Sys; $keepPre = $script:Presets
        $script:Sys = $cases[1].s; $script:Presets = Get-Presets (Get-GpuTraits $script:Sys) $script:Sys
        Initialize-State
        $script:St.OptCur['auto_setup'] = '0'; $script:St.OptCur['fresh_writes'] = '0'
        Assert ((-not (Set-FirstRunAuto)) -and $script:St.OptCur['fresh_writes'] -eq '0') 'ilk acilis: oyuncunun mevcut ayarlarina dokunulmaz'
        $script:St.OptCur['auto_setup'] = '1'
        Assert ((Set-FirstRunAuto) -and $script:St.OptCur['auto_setup'] -eq '0' -and $script:St.OptCur['fresh_writes'] -eq '1' -and $script:St.F10Cur['resolution'] -eq '2560x1440' -and -not (Set-FirstRunAuto)) 'ilk acilis: yeni kurulumda bir kez kendiliginden ayarlanir'
        $bad = @($script:St.OptCur.Keys | Where-Object { -not (Test-OptValue $_ ([string]$script:St.OptCur[$_])) })
        Assert ($bad.Count -eq 0) 'ilk acilis: yazilacak butun paket ayarlari gecerli' ($bad -join ',')
        Initialize-State; $script:Sys = $keepSys; $script:Presets = $keepPre
        $dt = [IO.File]::ReadAllText((Join-Path $origRoot 'options.varsayilan.ini'))
        Assert ($dt -match '(?m)^auto_setup = 1\s*$') 'options.varsayilan.ini: yeni kurulum otomatik ayarla baslar'
        $r = Get-Recommendation $sys $tr
        Write-Host ("   Bu bilgisayar icin oneri: {0}" -f $r.Id)
        foreach ($x in $r.Reasons) { Write-Host "        - $x" }

        Write-Host '== Oturumlar, oynama suresi, FPS tahmini'
        Assert $script:HasSessions 'bin\oturum.ps1 yuklendi'
        $logDir = Join-Path $work 'logs'
        [void](New-Item -ItemType Directory -Force -Path $logDir)
        # Paketin kendi oturum kayitlari testi bozmasin (calisma kopyasi).
        Remove-Item -Path (Join-Path $logDir 'oturumlar.*') -Force -ErrorAction SilentlyContinue
        $esc = [char]27
        $L = New-Object System.Collections.ArrayList
        [void]$L.Add('console        Xbox Series S')
        [void]$L.Add('settings       X: 5 of 104 options set: resolution=1920x1080, upscaler=dlss, upscaler_mode=performance, frame_generation=2x, frame_generator=fsr; fixed by the environment: frame_rate=60 (LARP_FRAME_RATE)')
        [void]$L.Add("resolution     the title's output size this run: 1920x1080 from X")
        $t0 = [DateTime]::SpecifyKind([DateTime]'2026-12-01 10:00:00', 'Utc')
        for ($i = 0; $i -lt 60; $i++) {
            $fps = 20 + ($i % 5)
            $ts = $t0.AddSeconds(5 * $i).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ', $script:Inv)
            [void]$L.Add(("{0}{1}[2m{2}{0}[0m {0}[32m INFO{0}[0m {0}[2mlarp_gpu::host{0}[0m{0}[2m:{0}[0m {3}.0 fps, {4} ms/frame (1.0 ms preparing: copies 0.1 ms 0.3 MB; 6.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 5000 draws/frame; dropped per frame: 0" -f $esc, '', $ts, $fps, (1000.0 / $fps).ToString('0.0', $script:Inv)))
        }
        [void]$L.Add(("{0}  INFO larp_gpu::host: 60.0 fps, 16.7 ms/frame (0.2 ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 73 draws/frame" -f $t0.AddSeconds(301).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ', $script:Inv)))
        [void]$L.Add(("{0}  INFO larp_hle::modules::lifecycle: title: ending (suspended)" -f $t0.AddSeconds(302).ToString('yyyy-MM-ddTHH:mm:ss.ffffffZ', $script:Inv)))
        # oyunun penceresi kapanınca launch.ps1 ölmüştü: ayrıntı (INFO) satırları play.log.err'de kaldı
        $sum = @($L | Where-Object { $_ -notmatch ' INFO' }); $inf = @($L | Where-Object { $_ -match ' INFO' })
        [IO.File]::WriteAllLines((Join-Path $logDir 'play.log'), [string[]]$sum, (New-Object Text.UTF8Encoding($false)))
        [IO.File]::WriteAllLines((Join-Path $logDir 'play.log.err'), [string[]]$inf, (New-Object Text.UTF8Encoding($false)))
        Update-SessionHistory $work
        Assert (-not (Test-Path -LiteralPath (Join-Path $logDir 'play.log.err')) -and @([IO.File]::ReadAllLines((Join-Path $logDir 'play.log'))).Count -eq $L.Count) 'yarim kalan log (play.log.err) play.log''a eklendi'
        Update-SessionHistory $work '0' @{ Gpu = 'NVIDIA GeForce RTX 3060'; Cpu = 'AMD Ryzen 5 5500'; Threads = '12' }
        $hist = @(Read-SessionHistory $work)
        Assert ($hist.Count -eq 1) 'oturum bir kez kaydedildi (ikinci okuma ayni satiri yeniler)' "satir=$($hist.Count)"
        $h0 = $hist[0]
        Assert ($h0.samples -eq '60' -and $h0.console -eq 'S' -and $h0.ended -eq 'normal' -and $h0.exit -eq '0' -and $h0.gpu -match '3060') 'oturum: 60 olcum (menu satiri disarida), Series S, normal kapanis, donanim' ("samples=$($h0.samples) console=$($h0.console) ended=$($h0.ended) exit=$($h0.exit) gpu=$($h0.gpu)")
        Assert ([math]::Abs((ConvertTo-SessionNumber $h0.minutes) - 5.0) -lt 0.1) 'oturum suresi 5 dk' "dk=$($h0.minutes)"
        Assert ((ConvertTo-SessionNumber $h0.fps_p50) -eq 22 -and (ConvertTo-SessionNumber $h0.fps_p10) -eq 20 -and (ConvertTo-SessionNumber $h0.fps_p90) -eq 24) 'olculen FPS 20/22/24' "p10=$($h0.fps_p10) p50=$($h0.fps_p50) p90=$($h0.fps_p90)"
        $set = @{ resolution = '1920x1080'; upscaler = 'dlss'; upscaler_mode = 'performance'; frame_generation = '2x'; frame_generator = 'fsr' }
        $hw = @{ Gpu = 'NVIDIA GeForce RTX 3060'; Cpu = 'AMD Ryzen 5 5500'; Threads = '12'; VramGB = 12; Rtx40 = $false; Rtx50 = $false; DittoSR = $false; Hz = 60 }
        $e = Get-FpsEstimate $set '60' 'S' $hw $hist
        Assert ($e.Basis -eq 'measured' -and [math]::Abs($e.ShowMid - 44) -lt 0.01 -and [math]::Abs($e.ShowLo - 40) -lt 0.01 -and [math]::Abs($e.ShowHi - 48) -lt 0.01) 'tahmin: ayni ayarlar = olculen x2 (40-48)' "basis=$($e.Basis) $($e.ShowLo)-$($e.ShowHi) mid $($e.ShowMid)"
        $b = $set.Clone(); $b.frame_generation = 'off'
        $e = Get-FpsEstimate $b '60' 'S' $hw $hist
        Assert ($e.FgN -eq 1 -and [math]::Abs($e.ShowMid - 22) -lt 0.5) 'tahmin: kare uretimi kapali = oyunun kendisi' "mid=$($e.ShowMid)"
        $b = $set.Clone(); $b.frame_generator = 'dlss'
        $e = Get-FpsEstimate $b '60' 'S' $hw $hist
        Assert ($e.FgN -eq 1 -and $e.FgNote -eq 'no-dlss-fg') 'tahmin: RTX 30da DLSS kare uretimi yok' "fg=$($e.FgN) $($e.FgNote)"
        $b = $set.Clone(); $b.frame_generator = 'mvfg'; $b.frame_generation = '4x'
        $e = Get-FpsEstimate $b '60' 'S' $hw $hist
        Assert ($e.FgN -eq 4 -and $e.ShowMid -gt 80) 'tahmin: MVFG 4x' "fg=$($e.FgN) mid=$($e.ShowMid)"
        $e = Get-FpsEstimate $set '20' 'S' $hw $hist
        Assert ($e.TitleHi -le 20 -and $e.CapBound) 'tahmin: kare hizi siniri tavan' "hi=$($e.TitleHi)"
        $e = Get-FpsEstimate $set '60' 'S' @{ Gpu = 'NVIDIA GeForce GTX 1650'; Cpu = 'Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz'; Threads = '6'; VramGB = 4 } @()
        Assert ($e.Basis -eq 'reference' -and $e.ShowMid -gt 0 -and $e.ShowMid -lt 36) 'tahmin: olcumu olmayan zayif bilgisayar, kaba ve dusuk' "basis=$($e.Basis) mid=$($e.ShowMid)"
        $pt = Get-PlaytimeSummary $hist ([DateTime]::SpecifyKind([DateTime]'2026-12-03 10:00:00', 'Utc'))
        Assert ($pt.Count -eq 1 -and [math]::Abs($pt.TotalMin - 5) -lt 0.1 -and [math]::Abs($pt.WeekMin - 5) -lt 0.1 -and $pt.TodayMin -eq 0) 'oynama suresi: toplam, son 7 gun, bugun' "toplam=$($pt.TotalMin) hafta=$($pt.WeekMin) bugun=$($pt.TodayMin)"
        Assert ((Format-Minutes 125) -eq '2 sa 5 dk' -and (Format-Minutes 45) -eq '45 dk' -and (Format-Minutes 120) -eq '2 sa') 'sure yazimi'

        Write-Host '== Oyun dosyalari kontrolu'
        $gd = Join-Path $work 'oyun'
        [void](New-Item -ItemType Directory -Force -Path (Join-Path $gd 'data\ttdb\peds'))
        [IO.File]::WriteAllText((Join-Path $gd 'game_scarlett_master.exe'), 'x')
        $gone = Join-Path $work 'gidecek'
        [void](New-Item -ItemType Directory -Force -Path $gone)
        $null = cmd /c mklink /J (Join-Path $gd 'data\ttdb\maps') $gone
        $c = Test-GameFiles $gd
        Assert ($c.Exists -and $c.ExeOk -and @($c.Broken).Count -eq 0) 'saglam baglanti kirik sayilmaz' "kirik=$(@($c.Broken).Count)"
        Assert (@($c.Missing).Count -eq 5) 'exe tek basina: oyun dosyalari eksik sayilir' "eksik=$(@($c.Missing) -join ',')"
        foreach ($n in 'MicrosoftGame.Config', 'XboxBvhBuilder.dll', 'Bink2Scarlett.dll', 'libHttpClient.GDK.dll', 'amd_fidelityfx_loader_xbox.dll') { [IO.File]::WriteAllText((Join-Path $gd $n), 'x') }
        $c = Test-GameFiles $gd
        Assert (@($c.Missing).Count -eq 0) 'oyun dosyalari tam' "eksik=$(@($c.Missing) -join ',')"
        Remove-Item -LiteralPath $gone -Force
        $c = Test-GameFiles $gd
        Assert (@($c.Broken).Count -eq 1 -and $c.Broken[0].Path -eq 'data\ttdb\maps' -and $c.Broken[0].Target -like '*gidecek') 'kirik baglanti bulundu (hedefiyle)' ("kirik=" + (@($c.Broken) | ForEach-Object { "$($_.Path) -> $($_.Target)" }))
        $c = Test-GameFiles (Join-Path $work 'olmayan')
        Assert ($c.Ran -and -not $c.Exists) 'olmayan oyun klasoru'
        cmd /c rmdir (Join-Path $gd 'data\ttdb\maps') | Out-Null

        Write-Host '== Loglari topla'
        $od = Join-Path $work 'cikti'
        [void](New-Item -ItemType Directory -Force -Path $od)
        $script:History = $hist
        [IO.File]::WriteAllText((Join-Path $script:BinDir 'RTXMFG-gta6-TEST.log'), 'mfg log')
        [IO.File]::WriteAllText((Join-Path $script:BinDir 'RTXMFG-gta6-TEST.previous.log'), 'eski')
        [IO.File]::WriteAllText((Join-Path $script:BinDir 'RTXMFG-Universal.json'), '{"mode":"follow","multiplier":2,"dlss5":false}')
        $r = Export-Logs $od
        $z = [IO.Compression.ZipFile]::OpenRead($r.Path)
        try { $mn = @($z.Entries | ForEach-Object { $_.FullName }) } finally { $z.Dispose() }
        Assert (($mn -contains 'mfg/RTXMFG-gta6-TEST.log') -and ($mn -contains 'mfg/RTXMFG-Universal.json') -and -not ($mn | Where-Object { $_ -match 'previous' })) 'zip: MFG logu ve ayari (eskiler yok)' ($mn -join ', ')
        Remove-Item -LiteralPath $r.Path
        Remove-Item -LiteralPath (Join-Path $script:BinDir 'RTXMFG-gta6-TEST.log'), (Join-Path $script:BinDir 'RTXMFG-gta6-TEST.previous.log'), (Join-Path $script:BinDir 'RTXMFG-Universal.json')
        $r = Export-Logs $od
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $z = [IO.Compression.ZipFile]::OpenRead($r.Path)
        try { $names = @($z.Entries | ForEach-Object { $_.FullName }) } finally { $z.Dispose() }
        Assert (($names -contains 'logs/play.log') -and ($names -contains 'logs/oturumlar.csv') -and ($names -contains 'sistem.txt') -and ($names -contains 'options.ini')) 'zip: play.log, oturumlar.csv, options.ini, sistem.txt' ($names -join ', ')
        Assert (-not ($names | Where-Object { $_ -match 'Saves|storage' })) 'zip: kayit (save) yok'

        Write-Host '== Sorun kontrolu'
        $hb = $script:BinDir
        [IO.File]::WriteAllText((Join-Path $hb 'dxgi.dll'), 'x')
        [void](New-Item -ItemType Directory -Force -Path (Join-Path $hb 'OptiScaler'))
        $fakeSys = [pscustomobject]@{ NvHeap = [pscustomobject]@{ Mb = 512; Line = 'x' }; Ram = [pscustomobject]@{ VirtTotalGB = 31.9 } }
        $h5 = @(1..5 | ForEach-Object { [pscustomobject]@{ start = "2026-12-0${_}T10:00:00Z"; exit = $(if ($_ -le 3) { '-2005270523' } else { '0' }); ended = $(if ($_ -le 3) { 'yarim' } else { 'normal' }); minutes = '20' } })
        $c = @(Get-HealthChecks $work $fakeSys $h5 'a card memory the CPU maps supported=false b commit headroom fell below 4 GiB c' 1)
        Assert (@($c | Where-Object { $_.Level -eq 'err' -and $_.Title -match 'dxgi\.dll' -and $_.Title -match 'OptiScaler' }).Count -eq 1) 'kontrol: yabanci DLL ve OptiScaler klasoru' (($c | ForEach-Object { $_.Title }) -join ' | ')
        Assert (@($c | Where-Object { $_.Action -eq 'nvheap' -and $_.Level -eq 'warn' }).Count -eq 1) 'kontrol: shader yigini 512 MB (butonlu)'
        Assert (@($c | Where-Object { $_.Title -match 'Resizable BAR kapal' }).Count -eq 1) 'kontrol: Resizable BAR kapali'
        Assert (@($c | Where-Object { $_.Title -match 'zamanlamas' -and $_.Level -eq 'warn' }).Count -eq 1) 'kontrol: GPU zamanlamasi kapali'
        Assert (@($c | Where-Object { $_.Title -match 'sanal belle' -and $_.Level -eq 'warn' }).Count -eq 1) 'kontrol: sanal bellek'
        Assert (@($c | Where-Object { $_.Title -match '5 oyunun 3 tanesi' -and $_.Level -eq 'err' }).Count -eq 1) 'kontrol: 5 oyunun 3 cokmesi'
        Remove-Item -LiteralPath (Join-Path $hb 'dxgi.dll') -Force
        Remove-Item -LiteralPath (Join-Path $hb 'OptiScaler') -Recurse -Force
        $okSys = [pscustomobject]@{ NvHeap = [pscustomobject]@{ Mb = 2048; Line = 'x' }; Ram = [pscustomobject]@{ VirtTotalGB = 48 } }
        $hOk = @($h5 | ForEach-Object { [pscustomobject]@{ start = $_.start; exit = '0'; ended = 'normal'; minutes = '20' } })
        $c = @(Get-HealthChecks $work $okSys $hOk 'card memory the CPU maps supported=true' 2)
        Assert (@($c | Where-Object { $_.Level -ne 'ok' }).Count -eq 0 -and $c.Count -eq 6) 'kontrol: saglam sistemde hepsi TAMAM (6 satir)' (($c | ForEach-Object { "$($_.Level) $($_.Title)" }) -join ' | ')
        $vl = (1..8 | ForEach-Object { "card memory, the system's count: the card's own in use 6549 MB of a budget of 6986 MB" }) -join "`n"
        $c = @(Get-HealthChecks $work $okSys $hOk ('card memory the CPU maps supported=true' + "`n" + $vl) 2)
        Assert (@($c | Where-Object { $_.Level -eq 'warn' -and $_.Title -match 'Ekran kart. belle.i' }).Count -eq 1) 'kontrol: kart bellegi doldu (arkadasin 8 GB logu)' (($c | ForEach-Object { "$($_.Level) $($_.Title)" }) -join ' | ')
        [void](New-Item -ItemType Directory -Force (Join-Path $work 'bin\mfg'))
        [IO.File]::WriteAllBytes((Join-Path $work 'bin\mfg\MFGUnlocker.dll'), [byte[]](1))
        [IO.File]::WriteAllText((Join-Path $work 'bin\RTXMFG-Universal.json'), '{"mode":"fixed","multiplier":1,"dlss5":false}')
        $fl = @('x INFO larp_gpu::slfg: Streamline: DLSS Frame Generation switched on=false times=1 code=0')
        $fl += (1..15 | ForEach-Object { 'x INFO larp_gpu::host: 20.5 fps, 48.0 ms/frame (1.0 ms preparing), 5000 draws/frame; the card about 80% busy' })
        $fl += 'x INFO larp_gpu::slfg: Streamline: DLSS Frame Generation switched on=true times=2 code=0'
        $fl += (1..15 | ForEach-Object { 'x INFO larp_gpu::host: 14.2 fps, 70.0 ms/frame (1.0 ms preparing), 5000 draws/frame; the card about 90% busy' })
        $rtx30 = [pscustomobject]@{ MainGpu = [pscustomobject]@{ Name = 'NVIDIA GeForce RTX 3060'; Vendor = 'NVIDIA'; VramBytes = 12GB }; NvHeap = $okSys.NvHeap; Ram = $okSys.Ram; Rebar = $okSys.Rebar }
        $c = @(Get-HealthChecks $work $rtx30 $hOk ($fl -join "`n") 2)
        Assert (@($c | Where-Object { $_.Level -eq 'warn' -and $_.Title -match 'sabit 1x' }).Count -eq 1) 'kontrol: MFG menusu sabit 1x (F10 2x uretmiyor)' (($c | ForEach-Object { "$($_.Level) $($_.Title)" }) -join ' | ')
        Assert (@($c | Where-Object { $_.Level -eq 'warn' -and $_.Title -match 'taban FPS 14.2, kapal.yken 20.5' }).Count -eq 1) 'kontrol: RTX 30da MFG ara karesi taban FPS 20.5 -> 14.2' (($c | ForEach-Object { "$($_.Level) $($_.Title)" }) -join ' | ')
        Remove-Item -LiteralPath (Join-Path $work 'bin\mfg\MFGUnlocker.dll'), (Join-Path $work 'bin\RTXMFG-Universal.json')
        $c = @(Get-HealthChecks $work $null @() '' $null)
        Assert ($c.Count -eq 1 -and $c[0].Level -eq 'ok') 'kontrol: bilgi yokken sadece dosya kontrolu' "satir=$($c.Count)"
        Assert (Test-Path -LiteralPath (Join-Path $script:Root 'options.varsayilan.ini')) 'paket: options.varsayilan.ini var'

        Write-Host '== TR yama ve oyun durumu'
        # Test kopyasina paketten gelen yama dosyalari (TR yama kurulu bir pakette) testi bozmasin.
        foreach ($n in 'winmm.dll', 'winmm.dll.kapali') { $f = Join-Path $script:BinDir $n; if ($script:BinDir.StartsWith($work) -and (Test-Path -LiteralPath $f)) { Remove-Item -LiteralPath $f -Force } }
        Assert ((Get-TrState) -eq 'none') 'yama durumu: kurulu degil'
        New-Item -ItemType File -Path (Join-Path $script:BinDir 'winmm.dll.kapali') | Out-Null
        Assert ((Get-TrState) -eq 'off') 'yama durumu: kapali'
        Rename-Item (Join-Path $script:BinDir 'winmm.dll.kapali') 'winmm.dll'
        Assert ((Get-TrState) -eq 'on') 'yama durumu: acik'
        Assert ((Get-GameRunning) -eq $false) 'oyun calismiyor algilandi'

        Write-Host '== Kendi trainer''in'
        # Paketten test kopyasina gelen kullanicinin kendi trainer.ini'si testi bozmasin.
        $ti = Join-Path $work 'trainer.ini'; if (Test-Path -LiteralPath $ti) { Remove-Item -LiteralPath $ti -Force }
        $c0 = Read-TrainerConfig $work
        Assert ($c0['enabled'] -eq '0' -and $c0['delay'] -eq '90' -and -not $c0['injector']) 'trainer: dosya yokken kapali, 90 sn'
        Assert (@(Test-TrainerConfig $c0) -match 'Enjektör seçilmedi').Count -eq 1 'trainer: enjektor secilmeden acilmaz'
        $tdir = Join-Path $work 'tüm mod menüler'
        [void](New-Item -ItemType Directory -Force $tdir)
        $inj = Join-Path $tdir 'Injector.exe'; [IO.File]::WriteAllBytes($inj, [byte[]](77, 90))
        $tdl = Join-Path $tdir 'trainer #1; x.dll'; [IO.File]::WriteAllBytes($tdl, [byte[]](77, 90))
        $c0['injector'] = $inj; $c0['dll'] = $tdl; $c0['enabled'] = '1'; $c0['args'] = '--dll {dll} --pid {pid} -p {process}'; $c0['delay'] = '75'
        Write-TrainerConfig $work $c0
        $c1 = Read-TrainerConfig $work
        Assert ($c1['injector'] -ceq $inj -and $c1['dll'] -ceq $tdl -and $c1['enabled'] -eq '1' -and $c1['delay'] -eq '75') 'trainer.ini: yollar (bosluk, Turkce harf, # ve ;) aynen geri okunur' ("inj=$($c1['injector']) dll=$($c1['dll'])")
        Assert (@(Test-TrainerConfig $c1).Count -eq 0) 'trainer: dogru ayarda sorun yok' (@(Test-TrainerConfig $c1) -join ' ')
        Assert ((Expand-TrainerArgs $c1 4242) -ceq ('--dll "' + $tdl + '" --pid 4242 -p GTA6.exe')) 'trainer: komut satiri {dll} {pid} {process}' (Expand-TrainerArgs $c1 4242)
        $c1['delay'] = '3'; $c1['dll'] = (Join-Path $tdir 'yok.dll')
        Assert (@(Test-TrainerConfig $c1).Count -eq 2) 'trainer: kisa bekleme ve olmayan DLL yakalanir' (@(Test-TrainerConfig $c1) -join ' ')
        Assert ((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'launch.ps1') -Raw) -match 'trainer-calistir\.ps1') 'launch.ps1 trainer yardimcisini baslatir'
        # launch.ps1 tanimadigi bir ayari gorunce oyunu hic baslatmaz: varsayilan dosyadaki her ayar onun listesinde olmali.
        $known = [regex]::Match((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'launch.ps1') -Raw), '(?m)^\$opt = @\{(.*)\}').Groups[1].Value
        $inFile = @(Get-Content -LiteralPath (Join-Path (Split-Path $PSScriptRoot) 'options.varsayilan.ini') -Encoding UTF8 | ForEach-Object { if ($_ -match '^\s*([A-Za-z0-9_]+)\s*=') { $Matches[1].ToLowerInvariant() } })
        $unknown = @($inFile | Where-Object { $known -notmatch "(^|;)\s*$_\s*=" })
        Assert ($inFile.Count -gt 50 -and $unknown.Count -eq 0) "launch.ps1 varsayilan dosyadaki her ayari taniyor (tanimadigi: $($unknown -join ', '))"
        Remove-Item -LiteralPath (Join-Path $work 'trainer.ini')

        Write-Host '== Calisma dosyalari (MFG Unlocker, DLSS 5, Streamline)'
        Assert $script:HasRuntimes 'calisma.ps1 yuklu'
        Assert ((Test-OptValue 'fast_inflate' '1') -and (Test-OptValue 'cold_skip' '0') -and -not (Test-OptValue 'cold_skip' 'on')) 'ayar: fast_inflate, cold_skip 0/1'
        Assert ((@($script:PerfOptDefs | Where-Object { -not ((Test-OptValue $_.Key '1') -and (Test-OptValue $_.Key '0') -and -not (Test-OptValue $_.Key '2')) }).Count -eq 0) -and (Test-OptValue 'dstorage_staging' '128') -and -not (Test-OptValue 'dstorage_staging' '100')) 'ayar: performans anahtarlari 0/1, dstorage_staging'
        Assert ((Test-OptValue 'recording_threads' 'auto') -and (Test-OptValue 'recording_threads' '6') -and (Test-OptValue 'recording_threads' '5') -and -not (Test-OptValue 'recording_threads' '4') -and -not (Test-OptValue 'recording_threads' 'AUTO')) 'ayar: recording_threads default/auto/5-8'
        Assert ((Test-OptValue 'dlss_preset' 'K') -and (Test-OptValue 'dlss_preset' 'default') -and -not (Test-OptValue 'dlss_preset' 'k') -and -not (Test-OptValue 'dlss_preset' 'X')) 'ayar: dlss_preset default/K/M'
        Assert ((Test-OptValue 'short_pipeline_wait' '1') -and -not (Test-OptValue 'short_pipeline_wait' '2')) 'ayar: short_pipeline_wait 0/1'
        Assert ((Test-OptValue 'fg_low_latency' '1') -and -not (Test-OptValue 'fg_low_latency' '2')) 'ayar: fg_low_latency 0/1'
        Assert ((Test-OptValue 'mfg_unlocker' '1') -and (Test-OptValue 'mfg_unlocker' '0') -and -not (Test-OptValue 'mfg_unlocker' 'on')) 'ayar: mfg_unlocker 0/1'
        Assert ((Test-OptValue 'console' 's') -and (Test-OptValue 'console' 'x') -and -not (Test-OptValue 'console' 'series-x')) 'ayar: console s/x'
        $bin = $script:BinDir
        Assert ((Get-MfgInstalled $bin).State -eq 'none') 'MFG: kurulu degil'
        [IO.File]::WriteAllBytes((Join-Path $bin 'version.dll'), [byte[]](1, 2, 3))
        Assert (@((Get-MfgInstalled $bin).Legacy).Count -eq 0) 'MFG: baska bir version.dll eski kopya sayilmaz'
        Remove-Item -LiteralPath (Join-Path $bin 'version.dll')
        Assert ((ConvertTo-MfgVersion 'v1.7.3') -eq [version]'1.7.3' -and (ConvertTo-MfgVersion '1.7.3.5') -eq [version]'1.7.3' -and -not (ConvertTo-MfgVersion 'yok')) 'MFG: surum okuma'
        Assert ((ConvertTo-MfgVersion 'v1.8.0') -gt (ConvertTo-MfgVersion '1.7.3.5')) 'MFG: yeni surum karsilastirma'
        $threw = $false
        try { [void](Install-Mfg $bin ([pscustomobject]@{ Tag = 'v9'; Sha256 = ''; Url = 'https://github.com/dashdogy/MFG-Unlocker/releases/download/v9/x.zip' })) } catch { $threw = $true }
        Assert ($threw -and -not (Test-Path (Join-Path $bin 'mfg\MFGUnlocker.dll'))) 'MFG: imzasiz surum kurulmaz'
        $threw = $false
        try { [void](Install-Mfg $bin ([pscustomobject]@{ Tag = 'v9'; Sha256 = ('0' * 64); Url = 'https://example.com/x.zip' })) } catch { $threw = $true }
        Assert $threw 'MFG: baska adresten indirilmez'
        Assert ((Get-Dlss5State $bin).State -eq 'none') 'DLSS 5: dosya yok'
        $src = Join-Path $work 'nvngx_dlssnr.dll'
        [IO.File]::WriteAllBytes($src, [byte[]](7, 7, 7))
        Install-Dlss5 $bin $src
        Assert ((Get-Dlss5State $bin).State -eq 'on') 'DLSS 5: kopyalandi, acik'
        Assert ((Switch-Dlss5 $bin $false) -eq 'off' -and (Test-Path (Join-Path $bin 'mfg\nvngx_dlssnr.dll.kapali'))) 'DLSS 5: kapat (.kapali)'
        Assert ((Switch-Dlss5 $bin $true) -eq 'on') 'DLSS 5: yeniden ac'
        Assert (Test-Path $src) 'DLSS 5: asil dosya yerinde kalir'
        $threw = $false
        try { Install-Dlss5 $bin (Join-Path $work 'options.ini') } catch { $threw = $true }
        Assert $threw 'DLSS 5: baska adli dosya kopyalanmaz'
        $rows = @(Get-RuntimeRows $bin)
        Assert ($rows.Count -eq 6 -and @($rows | Where-Object { $_.Name -eq 'NVIDIA Streamline' }).Count -eq 1) 'calisma dosyalari listesi (6 satir)'
        $slDir = Join-Path $bin 'streamline'; [void](New-Item -ItemType Directory -Path $slDir -Force)
        Assert (-not (Get-StreamlineState $bin).Ok -and (Get-StreamlineState $bin).Missing -eq 'sl.interposer.dll') 'Streamline: eksik dosya adi'
        foreach ($f in $script:StreamlineFiles) { [IO.File]::WriteAllBytes((Join-Path $slDir $f), [byte[]](1)) }
        Assert ((Get-StreamlineState $bin).Ok) 'Streamline: tamam'
        Assert ($null -eq (Get-MfgConfig $bin)) 'MFG ayari: dosya yokken bos'
        [IO.File]::WriteAllText((Join-Path $bin 'RTXMFG-Universal.json'), '{"followGame":false,"mode":"fixed","multiplier":1,"dlss5":true,"dlss5Model":1,"version":13}')
        $c0 = Get-MfgConfig $bin
        Assert ($c0.Mode -eq 'fixed' -and $c0.Multiplier -eq 1 -and $c0.Dlss5) 'MFG ayari okunur'
        Reset-MfgConfig $bin
        $c1 = Get-MfgConfig $bin; $raw1 = Get-Content (Join-Path $bin 'RTXMFG-Universal.json') -Raw
        Assert ($c1.Mode -eq 'follow' -and $c1.Multiplier -eq 2 -and -not $c1.Dlss5 -and $raw1 -match '"dlss5Model":1') 'MFG sifirla: oyuna gore 2x, DLSS 5 kapali, diger ayarlar kalir'
        $s0 = Get-Dlss5Settings $bin
        Assert ($s0['dlss5Model'] -eq 1 -and $s0['dlss5ToneIntensity'] -eq 1.0 -and $s0['dlss5CharacterMask'] -eq $true -and $script:Dlss5Defs.Count -ge 45) 'DLSS 5: dosyadaki ve varsayilan degerler okunur' "model=$($s0['dlss5Model']) tanim=$($script:Dlss5Defs.Count)"
        Set-Dlss5Settings $bin @{ dlss5ToneIntensity = 9.0; dlss5PassCount = 3; dlss5Boost = $true; dlss5HookStage = 3 }
        $s1 = Get-Dlss5Settings $bin; $raw2 = Get-Content (Join-Path $bin 'RTXMFG-Universal.json') -Raw
        Assert ($s1['dlss5ToneIntensity'] -eq 2.0 -and $s1['dlss5PassCount'] -eq 3 -and $s1['dlss5Boost'] -eq $true -and $s1['dlss5HookStage'] -eq 3 -and $raw2 -match '"mode":"follow"' -and $raw2 -match '"version":13') 'DLSS 5: sinira oturtulup yazilir, diger anahtarlar kalir' $raw2
        $threw = $false; try { Set-Dlss5Settings $bin @{ dlss5Model = 7 } } catch { $threw = $true }
        Assert $threw 'DLSS 5: listede olmayan secenek yazilmaz'
        Assert ((ConvertTo-DlssuVersion 'NR-v0.10.10') -gt (ConvertTo-DlssuVersion 'NR-v0.10.6')) 'DLSS Unlocked: surum karsilastirma (0.10.10 > 0.10.6)'
        Assert ((Get-Dlss5Tag $bin) -eq '') 'DLSS 5: elle kopyada surum yok'
        [IO.File]::WriteAllText((Join-Path $bin 'mfg\dlss5-surum.txt'), "NR-v0.10.10`r`nx`r`n")
        Assert ((Get-Dlss5Tag $bin) -eq 'NR-v0.10.10') 'DLSS 5: indirilen surum okunur'
        Install-Dlss5 $bin $src
        Assert ((Get-Dlss5Tag $bin) -eq '') 'DLSS 5: elle kopyalayinca surum notu silinir'
        $threw = $false
        try { [void](Install-Dlss5Remote $bin ([pscustomobject]@{ Tag = 'x'; Url = 'https://example.com/x.zip'; Size = 1 }) $null) } catch { $threw = $true }
        Assert $threw 'DLSS 5: baska adresten indirilmez'
    } finally {
        $script:Root = $origRoot
        try { Remove-Item -LiteralPath $work -Recurse -Force } catch { }
    }
    # Ayar sayfalari, seviyeler, shader karti (pencere kurulmadan)
    . (Join-Path $PSScriptRoot 'grafik.ps1')
    . (Join-Path $PSScriptRoot 'shader.ps1')
    if ($script:Schema -and (Get-Levels).Count) {
        $keys = @(Get-LevelKeys)
        $bad = @(foreach ($l in (Get-Levels)) { foreach ($k in $keys) { if (-not (Test-F10Value $script:Schema $k ([string]$l.values.$k))) { "$($l.id):$k" } } })
        Assert ((Get-Levels).Count -eq 5 -and $keys.Count -ge 40 -and $bad.Count -eq 0) 'seviyeler: bes tane, her degeri motorda var' ($bad -join ', ')
        $in = @(Get-Sheets | ForEach-Object { $_.Groups } | ForEach-Object { $_.Keys })
        Assert ($in.Count -eq @($in | Select-Object -Unique).Count -and @($script:Schema.Settings | Where-Object { $in -notcontains [string]$_.key }).Count -eq 0) 'ayar sayfalari: her ayar bir yerde, bir kez'
    }
    foreach ($st in 'nothing', 'driver', 'unchecked', 'not_ready', 'small', 'ready') {
        $script:SdState = [pscustomobject]@{ state = $st; listed = 10; ready = 5; missing = 5; more_known = 3; refused = 0; blobs = 5; adapter = 'NVIDIA X'; driver = '32.0.16.1088'; made_with = '32.0.15.9999'; same_engine = $true; same_settings = $true }
        $words = Get-ShaderWords $script:SdState
        Assert ([bool]$words.Title -and [bool]$words.Text -and $words.Ask -eq ($st -eq 'ready')) "shader karti: $st"
    }
    Assert ((Format-Driver '32.0.16.1088') -eq '610.88') 'shader karti: surucu adi'
    $sp = Read-ShaderProgress "STEP look`nFILES 1/2 3/4`nSTEP make`nPROGRESS 5/9 2`nSTATE {`"state`":`"small`"}`nEXIT 0"
    Assert ($sp.Made -eq 5 -and $sp.Work -eq 9 -and $sp.State.state -eq 'small' -and $sp.Exit -eq 0) 'shader karti: gunluk okunur'
    Write-Host ''
    Write-Host ("SONUC: {0} gecti, {1} basarisiz" -f $script:T_pass, $script:T_fail)
    if ($script:T_fail -gt 0) { return 1 }
    return 0
}

if ($SelfTest) {
    $code = Invoke-SelfTest
    exit $code
}

# =====================================================================================================
#  ARAYUZ
# =====================================================================================================
$script:NS = 'xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"'

function Get-ButtonStyleXaml([string]$Name, [string]$Kind) {
    $t = @'
<Style x:Key="@N@" TargetType="Button">
  <Setter Property="Foreground" Value="@FG@"/>
  <Setter Property="FontSize" Value="13"/>
  <Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Padding" Value="16,8"/>
  <Setter Property="Cursor" Value="Hand"/>
  <Setter Property="Background" Value="@BG@"/>
  <Setter Property="BorderBrush" Value="@BR@"/>
  <Setter Property="BorderThickness" Value="1"/>
  <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="Button">
        <Border x:Name="bd" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="8" Padding="{TemplateBinding Padding}">
          <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center" RecognizesAccessKey="False"/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True">
            <Setter TargetName="bd" Property="Background" Value="@HV@"/>
          </Trigger>
          <Trigger Property="IsPressed" Value="True">
            <Setter TargetName="bd" Property="Background" Value="@PR@"/>
          </Trigger>
          <Trigger Property="IsEnabled" Value="False">
            <Setter Property="Opacity" Value="0.4"/>
          </Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>
'@
    if ($Kind -eq 'primary') { $c = @('#FFFFFF', '#FF6B1A', '#FF6B1A', '#FF8233', '#E85A0C') }
    else { $c = @('#F2F2F3', '#1E1E22', '#2C2C32', '#26262B', '#2E2E34') }
    return $t.Replace('@N@', $Name).Replace('@FG@', $c[0]).Replace('@BG@', $c[1]).Replace('@BR@', $c[2]).Replace('@HV@', $c[3]).Replace('@PR@', $c[4])
}

$script:ResXaml = @'
<SolidColorBrush x:Key="Pink" Color="#FF5C5C"/>
<SolidColorBrush x:Key="Cyan" Color="#FF7A1F"/>
<SolidColorBrush x:Key="Purple" Color="#3A3A42"/>
<SolidColorBrush x:Key="Orange" Color="#FFB547"/>
<SolidColorBrush x:Key="Green" Color="#3DDC84"/>
<SolidColorBrush x:Key="Accent" Color="#FF6B1A"/>
<SolidColorBrush x:Key="TextMain" Color="#F2F2F3"/>
<SolidColorBrush x:Key="TextDim" Color="#A1A1AA"/>
<SolidColorBrush x:Key="TextMuted" Color="#71717A"/>
<SolidColorBrush x:Key="PanelBg" Color="#17171A"/>
<SolidColorBrush x:Key="PanelBorder" Color="#232327"/>
<SolidColorBrush x:Key="RowBg" Color="#17171A"/>
<SolidColorBrush x:Key="FieldBg" Color="#111114"/>
<SolidColorBrush x:Key="FieldBorder" Color="#2C2C32"/>
<LinearGradientBrush x:Key="Sunset" StartPoint="0,0" EndPoint="1,0">
  <GradientStop Color="#FF8A2E" Offset="0"/><GradientStop Color="#FF6B1A" Offset="1"/>
</LinearGradientBrush>
<SolidColorBrush x:Key="PlayFill" Color="#FF6B1A"/>

<Style x:Key="H1" TargetType="TextBlock">
  <Setter Property="FontSize" Value="15"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/><Setter Property="Margin" Value="0,0,0,6"/>
</Style>
<Style x:Key="Sec" TargetType="TextBlock">
  <Setter Property="FontSize" Value="11.5"/><Setter Property="FontWeight" Value="Bold"/>
  <Setter Property="Foreground" Value="{StaticResource TextMuted}"/><Setter Property="Margin" Value="2,0,0,10"/>
</Style>
<Style x:Key="PageTitle" TargetType="TextBlock">
  <Setter Property="FontSize" Value="32"/><Setter Property="FontWeight" Value="Black"/>
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/>
</Style>
<Style x:Key="Dim" TargetType="TextBlock">
  <Setter Property="Foreground" Value="{StaticResource TextDim}"/><Setter Property="TextWrapping" Value="Wrap"/><Setter Property="FontSize" Value="12.5"/>
</Style>
<Style x:Key="Card" TargetType="Border">
  <Setter Property="Background" Value="{StaticResource PanelBg}"/>
  <Setter Property="BorderBrush" Value="{StaticResource PanelBorder}"/>
  <Setter Property="BorderThickness" Value="1"/>
  <Setter Property="CornerRadius" Value="12"/>
  <Setter Property="Padding" Value="20,16"/>
  <Setter Property="Margin" Value="0,0,0,14"/>
</Style>
<Style x:Key="RowCard" TargetType="Border">
  <Setter Property="Background" Value="{StaticResource RowBg}"/>
  <Setter Property="BorderBrush" Value="{StaticResource PanelBorder}"/>
  <Setter Property="BorderThickness" Value="1"/>
  <Setter Property="CornerRadius" Value="10"/>
  <Setter Property="Padding" Value="0,12,16,12"/>
  <Setter Property="Margin" Value="0,0,0,8"/>
  <Style.Triggers>
    <Trigger Property="IsMouseOver" Value="True"><Setter Property="BorderBrush" Value="#3A3A42"/></Trigger>
  </Style.Triggers>
</Style>
<Style x:Key="QRow" TargetType="Border">
  <Setter Property="BorderBrush" Value="#232327"/><Setter Property="BorderThickness" Value="0,0,0,1"/><Setter Property="Padding" Value="0,12,0,12"/>
</Style>

@BTN_PINK@
@BTN_CYAN@
@BTN_PURPLE@

<Style x:Key="LinkBtn" TargetType="Button">
  <Setter Property="Foreground" Value="{StaticResource TextDim}"/><Setter Property="Cursor" Value="Hand"/><Setter Property="FontSize" Value="13"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button">
    <ContentPresenter x:Name="cp" RecognizesAccessKey="False"/>
    <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter Property="Foreground" Value="#FFFFFF"/></Trigger></ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<Style x:Key="PlayBtn" TargetType="Button">
  <Setter Property="Foreground" Value="White"/>
  <Setter Property="FontSize" Value="16"/><Setter Property="FontWeight" Value="Bold"/>
  <Setter Property="Padding" Value="44,13"/><Setter Property="Cursor" Value="Hand"/>
  <Setter Property="Background" Value="{StaticResource PlayFill}"/>
  <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="Button">
        <Border x:Name="bd" Background="{TemplateBinding Background}" CornerRadius="10" Padding="{TemplateBinding Padding}">
          <Grid>
            <Border x:Name="ov" Background="White" Opacity="0" CornerRadius="10" Margin="-44,-13"/>
            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center" RecognizesAccessKey="False"/>
          </Grid>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="ov" Property="Opacity" Value="0.12"/></Trigger>
          <Trigger Property="IsPressed" Value="True"><Setter TargetName="ov" Property="Opacity" Value="0.22"/></Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter TargetName="bd" Property="Background" Value="#3A3A42"/><Setter Property="Foreground" Value="#A1A1AA"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<Style x:Key="PresetBtn" TargetType="Button">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/>
  <Setter Property="Cursor" Value="Hand"/><Setter Property="Padding" Value="16,14"/>
  <Setter Property="HorizontalContentAlignment" Value="Stretch"/><Setter Property="VerticalContentAlignment" Value="Top"/>
  <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="Button">
        <Border x:Name="bd" Background="#17171A" BorderBrush="#232327" BorderThickness="1" CornerRadius="12" Padding="{TemplateBinding Padding}">
          <ContentPresenter HorizontalAlignment="Stretch" VerticalAlignment="Top"/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bd" Property="BorderBrush" Value="#FF6B1A"/><Setter TargetName="bd" Property="Background" Value="#1C1C20"/></Trigger>
          <Trigger Property="IsPressed" Value="True"><Setter TargetName="bd" Property="Background" Value="#24242A"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<ControlTemplate x:Key="ComboToggle" TargetType="ToggleButton">
  <Border x:Name="bd" Background="{StaticResource FieldBg}" BorderBrush="{StaticResource FieldBorder}" BorderThickness="1" CornerRadius="8">
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="34"/></Grid.ColumnDefinitions>
      <Path Grid.Column="1" HorizontalAlignment="Center" VerticalAlignment="Center" Data="M 0 0 L 4.5 4.5 L 9 0" Stroke="#A1A1AA" StrokeThickness="1.6" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"/>
    </Grid>
  </Border>
  <ControlTemplate.Triggers>
    <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bd" Property="BorderBrush" Value="#4A4A52"/></Trigger>
    <Trigger Property="IsChecked" Value="True"><Setter TargetName="bd" Property="BorderBrush" Value="#FF6B1A"/></Trigger>
  </ControlTemplate.Triggers>
</ControlTemplate>

<Style TargetType="ComboBoxItem">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/>
  <Setter Property="Padding" Value="12,8"/><Setter Property="Cursor" Value="Hand"/><Setter Property="FontSize" Value="13"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="ComboBoxItem">
        <Border x:Name="bd" Background="Transparent" CornerRadius="6" Padding="{TemplateBinding Padding}">
          <ContentPresenter/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsHighlighted" Value="True"><Setter TargetName="bd" Property="Background" Value="#26262B"/></Trigger>
          <Trigger Property="IsSelected" Value="True"><Setter Property="Foreground" Value="#FF8A3D"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<Style TargetType="ComboBox">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/>
  <Setter Property="FontSize" Value="13"/><Setter Property="MinHeight" Value="36"/><Setter Property="Cursor" Value="Hand"/>
  <Setter Property="MaxDropDownHeight" Value="340"/>
  <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="ComboBox">
        <Grid>
          <ToggleButton x:Name="tb" Template="{StaticResource ComboToggle}" Focusable="False" ClickMode="Press"
                        IsChecked="{Binding Path=IsDropDownOpen, Mode=TwoWay, RelativeSource={RelativeSource TemplatedParent}}"/>
          <ContentPresenter IsHitTestVisible="False" Margin="14,0,36,0" VerticalAlignment="Center" HorizontalAlignment="Left"
                            Content="{TemplateBinding SelectionBoxItem}" ContentTemplate="{TemplateBinding SelectionBoxItemTemplate}"/>
          <Popup x:Name="PART_Popup" Placement="Bottom" IsOpen="{TemplateBinding IsDropDownOpen}" AllowsTransparency="True" Focusable="False" PopupAnimation="Fade">
            <Grid MinWidth="{Binding ActualWidth, ElementName=tb}" MaxHeight="{TemplateBinding MaxDropDownHeight}">
              <Border Background="#1A1A1E" BorderBrush="#2C2C32" BorderThickness="1" CornerRadius="10" Margin="0,4,10,12" Padding="4">
                <Border.Effect><DropShadowEffect Color="#000000" BlurRadius="18" ShadowDepth="4" Opacity="0.55"/></Border.Effect>
                <ScrollViewer><StackPanel IsItemsHost="True" KeyboardNavigation.DirectionalNavigation="Contained"/></ScrollViewer>
              </Border>
            </Grid>
          </Popup>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.45"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<Style TargetType="CheckBox">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/><Setter Property="FontSize" Value="13.5"/>
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="CheckBox">
        <StackPanel Orientation="Horizontal" Background="Transparent">
          <Border x:Name="box" Width="22" Height="22" CornerRadius="6" Background="{StaticResource FieldBg}" BorderBrush="{StaticResource FieldBorder}" BorderThickness="1.4" VerticalAlignment="Center">
            <Path x:Name="chk" Data="M 5 11 L 9 15 L 17 6" Stroke="White" StrokeThickness="2.2" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round" Visibility="Collapsed"/>
          </Border>
          <ContentPresenter Margin="12,0,0,0" VerticalAlignment="Center" RecognizesAccessKey="False"/>
        </StackPanel>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="box" Property="BorderBrush" Value="#4A4A52"/></Trigger>
          <Trigger Property="IsChecked" Value="True">
            <Setter TargetName="chk" Property="Visibility" Value="Visible"/>
            <Setter TargetName="box" Property="Background" Value="#FF6B1A"/>
            <Setter TargetName="box" Property="BorderBrush" Value="#FF6B1A"/>
          </Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.45"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<Style x:Key="Toggle" TargetType="CheckBox">
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="CheckBox">
        <Border x:Name="track" Width="44" Height="24" CornerRadius="12" Background="#2C2C32">
          <Ellipse x:Name="knob" Width="18" Height="18" Fill="White" HorizontalAlignment="Left" Margin="3,0,0,0"/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsChecked" Value="True">
            <Setter TargetName="track" Property="Background" Value="#FF6B1A"/>
            <Setter TargetName="knob" Property="HorizontalAlignment" Value="Right"/>
            <Setter TargetName="knob" Property="Margin" Value="0,0,3,0"/>
          </Trigger>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="track" Property="Opacity" Value="0.88"/></Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter TargetName="track" Property="Opacity" Value="0.4"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>

<Style TargetType="RadioButton">
  <Setter Property="Foreground" Value="{StaticResource TextDim}"/><Setter Property="FontSize" Value="13.5"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/><Setter Property="Margin" Value="0"/>
  <Setter Property="Template">
    <Setter.Value>
      <ControlTemplate TargetType="RadioButton">
        <Border x:Name="bd" Background="Transparent" CornerRadius="7" Padding="16,7" MinWidth="52">
          <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center" RecognizesAccessKey="False"/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
          <Trigger Property="IsChecked" Value="True">
            <Setter TargetName="bd" Property="Background" Value="#FF6B1A"/><Setter Property="Foreground" Value="#FFFFFF"/>
          </Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.45"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value>
  </Setter>
</Style>
<Style x:Key="SegBox" TargetType="Border">
  <Setter Property="Background" Value="#0F0F12"/><Setter Property="BorderBrush" Value="#232327"/><Setter Property="BorderThickness" Value="1"/>
  <Setter Property="CornerRadius" Value="9"/><Setter Property="Padding" Value="3"/><Setter Property="HorizontalAlignment" Value="Right"/><Setter Property="VerticalAlignment" Value="Center"/>
</Style>

<Style x:Key="SliderFill" TargetType="RepeatButton">
  <Setter Property="Focusable" Value="False"/><Setter Property="IsTabStop" Value="False"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RepeatButton">
    <Border Height="5" CornerRadius="2.5" Background="#FF6B1A" VerticalAlignment="Center"/>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="SliderRest" TargetType="RepeatButton">
  <Setter Property="Focusable" Value="False"/><Setter Property="IsTabStop" Value="False"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RepeatButton">
    <Border Height="5" CornerRadius="2.5" Background="#2C2C32" VerticalAlignment="Center"/>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="SliderThumb" TargetType="Thumb">
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Thumb">
    <Ellipse Width="18" Height="18" Fill="White" Stroke="#FF6B1A" StrokeThickness="2.5"/>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style TargetType="Slider">
  <Setter Property="Focusable" Value="True"/><Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Slider">
    <Grid MinHeight="26">
      <Track x:Name="PART_Track">
        <Track.DecreaseRepeatButton><RepeatButton Command="Slider.DecreaseLarge" Style="{StaticResource SliderFill}"/></Track.DecreaseRepeatButton>
        <Track.IncreaseRepeatButton><RepeatButton Command="Slider.IncreaseLarge" Style="{StaticResource SliderRest}"/></Track.IncreaseRepeatButton>
        <Track.Thumb><Thumb Style="{StaticResource SliderThumb}"/></Track.Thumb>
      </Track>
    </Grid>
    <ControlTemplate.Triggers><Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.4"/></Trigger></ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<Style x:Key="ScrollThumb" TargetType="Thumb">
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Thumb">
    <Border x:Name="tb" CornerRadius="4" Background="#2C2C32" Margin="2"/>
    <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter TargetName="tb" Property="Background" Value="#4A4A52"/></Trigger></ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="ScrollPage" TargetType="RepeatButton">
  <Setter Property="Focusable" Value="False"/><Setter Property="IsTabStop" Value="False"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RepeatButton"><Border Background="Transparent"/></ControlTemplate></Setter.Value></Setter>
</Style>
<Style TargetType="ScrollBar">
  <Setter Property="Width" Value="8"/><Setter Property="MinWidth" Value="0"/><Setter Property="MinHeight" Value="0"/><Setter Property="Background" Value="Transparent"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ScrollBar">
    <Grid Background="Transparent">
      <Track x:Name="PART_Track" IsDirectionReversed="True">
        <Track.DecreaseRepeatButton><RepeatButton Command="ScrollBar.PageUpCommand" Style="{StaticResource ScrollPage}"/></Track.DecreaseRepeatButton>
        <Track.IncreaseRepeatButton><RepeatButton Command="ScrollBar.PageDownCommand" Style="{StaticResource ScrollPage}"/></Track.IncreaseRepeatButton>
        <Track.Thumb><Thumb Style="{StaticResource ScrollThumb}"/></Track.Thumb>
      </Track>
    </Grid>
  </ControlTemplate></Setter.Value></Setter>
  <Style.Triggers>
    <Trigger Property="Orientation" Value="Horizontal">
      <Setter Property="Width" Value="Auto"/><Setter Property="Height" Value="8"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ScrollBar">
        <Grid Background="Transparent">
          <Track x:Name="PART_Track">
            <Track.DecreaseRepeatButton><RepeatButton Command="ScrollBar.PageLeftCommand" Style="{StaticResource ScrollPage}"/></Track.DecreaseRepeatButton>
            <Track.IncreaseRepeatButton><RepeatButton Command="ScrollBar.PageRightCommand" Style="{StaticResource ScrollPage}"/></Track.IncreaseRepeatButton>
            <Track.Thumb><Thumb Style="{StaticResource ScrollThumb}"/></Track.Thumb>
          </Track>
        </Grid>
      </ControlTemplate></Setter.Value></Setter>
    </Trigger>
  </Style.Triggers>
</Style>
<Style TargetType="ScrollViewer">
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ScrollViewer">
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
      <Grid.RowDefinitions><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
      <ScrollContentPresenter Grid.Column="0" Grid.Row="0" CanContentScroll="{TemplateBinding CanContentScroll}"/>
      <ScrollBar x:Name="PART_VerticalScrollBar" Grid.Column="1" Grid.Row="0" Orientation="Vertical" Margin="4,0,0,0"
                 Value="{Binding Path=VerticalOffset, Mode=OneWay, RelativeSource={RelativeSource TemplatedParent}}"
                 Maximum="{TemplateBinding ScrollableHeight}" ViewportSize="{TemplateBinding ViewportHeight}"
                 Visibility="{TemplateBinding ComputedVerticalScrollBarVisibility}"/>
      <ScrollBar x:Name="PART_HorizontalScrollBar" Grid.Column="0" Grid.Row="1" Orientation="Horizontal"
                 Value="{Binding Path=HorizontalOffset, Mode=OneWay, RelativeSource={RelativeSource TemplatedParent}}"
                 Maximum="{TemplateBinding ScrollableWidth}" ViewportSize="{TemplateBinding ViewportWidth}"
                 Visibility="{TemplateBinding ComputedHorizontalScrollBarVisibility}"/>
    </Grid>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<Style TargetType="TextBox">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/><Setter Property="CaretBrush" Value="#FF6B1A"/>
  <Setter Property="SelectionBrush" Value="#FF6B1A"/><Setter Property="FontSize" Value="13"/><Setter Property="MinHeight" Value="36"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TextBox">
    <Border x:Name="bd" Background="{StaticResource FieldBg}" BorderBrush="{StaticResource FieldBorder}" BorderThickness="1" CornerRadius="8" Padding="10,0">
      <ScrollViewer x:Name="PART_ContentHost" VerticalAlignment="Center" Focusable="False" HorizontalScrollBarVisibility="Hidden" VerticalScrollBarVisibility="Hidden"/>
    </Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bd" Property="BorderBrush" Value="#4A4A52"/></Trigger>
      <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="bd" Property="BorderBrush" Value="#FF6B1A"/></Trigger>
      <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.5"/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="LogBox" TargetType="TextBox">
  <Setter Property="Foreground" Value="#C8C8D0"/><Setter Property="FontFamily" Value="Consolas"/><Setter Property="FontSize" Value="12"/>
  <Setter Property="IsReadOnly" Value="True"/><Setter Property="TextWrapping" Value="NoWrap"/>
  <Setter Property="VerticalScrollBarVisibility" Value="Auto"/><Setter Property="HorizontalScrollBarVisibility" Value="Auto"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TextBox">
    <Border Background="#0B0B0D" BorderBrush="#232327" BorderThickness="1" CornerRadius="10" Padding="12,10">
      <ScrollViewer x:Name="PART_ContentHost"/>
    </Border>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<Style TargetType="ToolTip">
  <Setter Property="Foreground" Value="{StaticResource TextMain}"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ToolTip">
    <Border Background="#1E1E22" BorderBrush="#2C2C32" BorderThickness="1" CornerRadius="8" Padding="12,9" Margin="6">
      <ContentPresenter/>
    </Border>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<!-- Sol menu: sekmeler (Oyna, PC kurulumu, Ayarlar, Calisma dosyalari, Konsol) -->
<Style TargetType="TabItem">
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Foreground" Value="#A1A1AA"/><Setter Property="FontSize" Value="14.5"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TabItem">
    <Border x:Name="bd" Margin="0,0,0,4" Padding="16,11" CornerRadius="10" Background="Transparent">
      <ContentPresenter x:Name="cp" ContentSource="Header"/>
    </Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True">
        <Setter TargetName="bd" Property="Background" Value="#141417"/>
        <Setter Property="Foreground" Value="#FFFFFF"/>
      </Trigger>
      <Trigger Property="IsSelected" Value="True">
        <Setter TargetName="bd" Property="Background" Value="#1E1E22"/>
        <Setter Property="Foreground" Value="#FFFFFF"/>
      </Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style TargetType="TabControl">
  <Setter Property="Background" Value="Transparent"/><Setter Property="BorderThickness" Value="0"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TabControl">
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width="244"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
      <Grid Grid.Column="0" Background="#0C0C0E">
        <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
        <StackPanel Grid.Row="0" Margin="26,30,20,34">
          <TextBlock Text="PANDİK" FontFamily="Segoe UI Black" FontSize="38" FontStyle="Italic" FontWeight="Black" Foreground="#FFFFFF"/>
          <Border Background="#FF6B1A" CornerRadius="4" Padding="8,3" HorizontalAlignment="Left" Margin="2,2,0,0">
            <TextBlock Text="MADE BY WERFESR" FontSize="11" FontWeight="Black" Foreground="#0C0C0E"/>
          </Border>
        </StackPanel>
        <StackPanel Grid.Row="1" Margin="14,0,14,0" IsItemsHost="True"/>
        <ContentPresenter Grid.Row="2" Content="{TemplateBinding Tag}"/>
      </Grid>
      <Border Grid.Column="1" Background="#121215" BorderBrush="#1E1E22" BorderThickness="1,0,0,0" CornerRadius="14,0,0,0"
              TextElement.Foreground="#F2F2F3" TextElement.FontSize="13" TextElement.FontWeight="Normal">
        <ContentPresenter ContentSource="SelectedContent"/>
      </Border>
    </Grid>
  </ControlTemplate></Setter.Value></Setter>
</Style>

<!-- Ayarlar sayfasinin ust sekmeleri -->
<Style x:Key="SubTab" TargetType="TabItem">
  <Setter Property="Cursor" Value="Hand"/><Setter Property="FocusVisualStyle" Value="{x:Null}"/>
  <Setter Property="Foreground" Value="#A1A1AA"/><Setter Property="FontSize" Value="14"/><Setter Property="FontWeight" Value="SemiBold"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TabItem">
    <Border x:Name="bd" Margin="0,0,22,0" Padding="2,10" Background="Transparent" BorderThickness="0,0,0,2" BorderBrush="Transparent">
      <ContentPresenter x:Name="cp" ContentSource="Header"/>
    </Border>
    <ControlTemplate.Triggers>
      <Trigger Property="IsMouseOver" Value="True"><Setter Property="Foreground" Value="#FFFFFF"/></Trigger>
      <Trigger Property="IsSelected" Value="True">
        <Setter TargetName="bd" Property="BorderBrush" Value="#FF6B1A"/>
        <Setter Property="Foreground" Value="#FFFFFF"/>
      </Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate></Setter.Value></Setter>
</Style>
<Style x:Key="SubTabs" TargetType="TabControl">
  <Setter Property="Background" Value="Transparent"/><Setter Property="BorderThickness" Value="0"/>
  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TabControl">
    <Grid>
      <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
      <Border Grid.Row="0" BorderBrush="#232327" BorderThickness="0,0,0,1" Margin="36,0,36,0">
        <StackPanel Orientation="Horizontal" IsItemsHost="True"/>
      </Border>
      <Border Grid.Row="1" TextElement.Foreground="#F2F2F3" TextElement.FontSize="13" TextElement.FontWeight="Normal"><ContentPresenter ContentSource="SelectedContent"/></Border>
    </Grid>
  </ControlTemplate></Setter.Value></Setter>
</Style>
'@

function Get-FullResources {
    $x = $script:ResXaml
    $x = $x.Replace('@BTN_PINK@', (Get-ButtonStyleXaml 'PinkBtn' 'primary'))
    $x = $x.Replace('@BTN_CYAN@', (Get-ButtonStyleXaml 'CyanBtn' 'secondary'))
    $x = $x.Replace('@BTN_PURPLE@', (Get-ButtonStyleXaml 'PurpleBtn' 'secondary'))
    return ($x + $script:ExtraRes)
}

function New-Xaml([string]$Xaml) { return [Windows.Markup.XamlReader]::Parse($Xaml) }
function Esc([string]$s) { return [Security.SecurityElement]::Escape($s) }
function Get-Brush([string]$Key) { return $script:Win.FindResource($Key) }

# ---- Tema pencereleri: soru kutusu ------------------------------------------------------------------
function New-DialogWindow([string]$Title, [string]$Message, [string[]]$Items = @(), [string[]]$Buttons = @('Tamam')) {
    $xaml = @'
<Window @NS@ WindowStyle="None" AllowsTransparency="True" Background="Transparent" ResizeMode="NoResize" SizeToContent="Height"
        Width="640" ShowInTaskbar="False" WindowStartupLocation="CenterOwner" FontFamily="Segoe UI" Foreground="#F2F2F3">
  <Window.Resources>@RES@</Window.Resources>
  <Border x:Name="Frame" Margin="16" CornerRadius="18" BorderBrush="#FF6B1A" BorderThickness="1.5">
    <Border.Background><LinearGradientBrush StartPoint="0,0" EndPoint="0,1"><GradientStop Color="#1A1A1E" Offset="0"/><GradientStop Color="#121215" Offset="1"/></LinearGradientBrush></Border.Background>
    <Border.Effect><DropShadowEffect Color="#000000" BlurRadius="24" ShadowDepth="6" Opacity="0.5"/></Border.Effect>
    <Grid>
      <Grid.RowDefinitions><RowDefinition Height="5"/><RowDefinition Height="*"/></Grid.RowDefinitions>
      <Border Grid.Row="0" Background="{StaticResource Sunset}" CornerRadius="17,17,0,0"/>
      <StackPanel Grid.Row="1" Margin="28,22,28,24">
        <TextBlock x:Name="DlgTitle" FontSize="22" FontWeight="Bold" Foreground="#FF6B1A" TextWrapping="Wrap"/>
        <TextBlock x:Name="DlgMsg" Margin="0,10,0,0" FontSize="14" TextWrapping="Wrap" Foreground="#F2F2F3"/>
        <Border x:Name="ItemsBox" Margin="0,16,0,0" Background="#AA111114" BorderBrush="#553A3A42" BorderThickness="1" CornerRadius="12" Padding="14,10" Visibility="Collapsed">
          <ScrollViewer MaxHeight="340" VerticalScrollBarVisibility="Auto"><StackPanel x:Name="ItemsPanel"/></ScrollViewer>
        </Border>
        <StackPanel x:Name="BtnRow" Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,22,0,0"/>
      </StackPanel>
    </Grid>
  </Border>
</Window>
'@
    $xaml = $xaml.Replace('@NS@', $script:NS).Replace('@RES@', (Get-FullResources))
    $w = New-Xaml $xaml
    $w.FindName('DlgTitle').Text = $Title
    $w.FindName('DlgMsg').Text = $Message
    if (-not $Message) { $w.FindName('DlgMsg').Visibility = 'Collapsed' }
    if ($Items.Count -gt 0) {
        $w.FindName('ItemsBox').Visibility = 'Visible'
        foreach ($it in $Items) {
            $tb = New-Object Windows.Controls.TextBlock
            $tb.Text = $it; $tb.TextWrapping = 'Wrap'; $tb.FontSize = 13; $tb.Margin = '0,3,0,3'
            if ($it.StartsWith('  ')) { $tb.Foreground = $w.FindResource('TextDim'); $tb.FontSize = 12 }
            elseif ($it.EndsWith(':')) { $tb.Foreground = $w.FindResource('Cyan'); $tb.FontWeight = 'Bold'; $tb.Margin = '0,8,0,3' }
            [void]$w.FindName('ItemsPanel').Children.Add($tb)
        }
    }
    $row = $w.FindName('BtnRow')
    $w.Tag = -1
    for ($i = 0; $i -lt $Buttons.Count; $i++) {
        $b = New-Object Windows.Controls.Button
        $b.Content = $Buttons[$i]; $b.Tag = $i; $b.Margin = '10,0,0,0'; $b.MinWidth = 110
        $b.Style = $w.FindResource($(if ($i -eq 0) { 'PinkBtn' } else { 'CyanBtn' }))
        $b.Padding = '22,10'
        $b.Add_Click({ param($snd, $ea) $win = [Windows.Window]::GetWindow($snd); $win.Tag = [int]$snd.Tag; $win.Close() })
        [void]$row.Children.Add($b)
    }
    $w.FindName('Frame').Add_MouseLeftButtonDown({ param($snd, $ea) if ($ea.OriginalSource -is [Windows.Controls.Border] -or $ea.OriginalSource -is [Windows.Controls.TextBlock]) { try { [Windows.Window]::GetWindow($snd).DragMove() } catch { } } })
    return $w
}

# Dondurur: tiklanan dugme sirasi (kapatilirsa -1)
function Show-Dialog([string]$Title, [string]$Message, [string[]]$Items = @(), [string[]]$Buttons = @('Tamam')) {
    $w = New-DialogWindow $Title $Message $Items $Buttons
    if ($script:Win -and $script:Win.IsVisible) { $w.Owner = $script:Win }
    else { $w.WindowStartupLocation = 'CenterScreen' }
    [void]$w.ShowDialog()
    return [int]$w.Tag
}

# ---- Tus yakalama penceresi ----------------------------------------------------------------------------
function New-CaptureWindow([string]$ControlName, [string]$About) {
    $xaml = @'
<Window @NS@ WindowStyle="None" AllowsTransparency="True" Background="Transparent" ResizeMode="NoResize" SizeToContent="Height"
        Width="560" ShowInTaskbar="False" WindowStartupLocation="CenterOwner" FontFamily="Segoe UI" Foreground="#F2F2F3">
  <Window.Resources>@RES@</Window.Resources>
  <Border x:Name="Frame" Margin="16" CornerRadius="18" BorderBrush="#FF8A3D" BorderThickness="1.5">
    <Border.Background><LinearGradientBrush StartPoint="0,0" EndPoint="0,1"><GradientStop Color="#1A1A1E" Offset="0"/><GradientStop Color="#121215" Offset="1"/></LinearGradientBrush></Border.Background>
    <Border.Effect><DropShadowEffect Color="#000000" BlurRadius="24" ShadowDepth="6" Opacity="0.5"/></Border.Effect>
    <StackPanel Margin="28,24,28,24">
      <TextBlock x:Name="CapTitle" FontSize="21" FontWeight="Bold" Foreground="#FF8A3D" TextWrapping="Wrap"/>
      <TextBlock x:Name="CapAbout" Margin="0,4,0,0" FontSize="13" Foreground="#A1A1AA" TextWrapping="Wrap"/>
      <Border x:Name="CapArea" Margin="0,18,0,0" Height="120" CornerRadius="14" BorderBrush="#FF6B1A" BorderThickness="2" Background="#33FF6B1A" Cursor="Hand">
        <StackPanel VerticalAlignment="Center">
          <TextBlock x:Name="CapMain" Text="Bir tuşa bas ya da bir fare düğmesine tıkla" FontSize="17" FontWeight="SemiBold" HorizontalAlignment="Center" Foreground="White"/>
          <TextBlock x:Name="CapSub" Text="(Bu kutunun içinde tıklarsan fare düğmesi atanır)" FontSize="12" HorizontalAlignment="Center" Foreground="#A1A1AA" Margin="0,6,0,0"/>
        </StackPanel>
      </Border>
      <TextBlock x:Name="CapMsg" Margin="0,10,0,0" FontSize="12.5" Foreground="#FFB547" TextWrapping="Wrap" MinHeight="18"/>
      <Grid Margin="0,14,0,0">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <ComboBox x:Name="CapList" MaxDropDownHeight="260" ToolTip="Klavyede olmayan bir tuşu listeden seç"/>
        <Button x:Name="CapPick" Grid.Column="1" Content="Listeden ata" Style="{StaticResource CyanBtn}" Margin="10,0,0,0"/>
      </Grid>
      <Button x:Name="CapCancel" Content="İptal" Style="{StaticResource PinkBtn}" HorizontalAlignment="Right" Margin="0,18,0,0" Padding="24,9"/>
    </StackPanel>
  </Border>
</Window>
'@
    $xaml = $xaml.Replace('@NS@', $script:NS).Replace('@RES@', (Get-FullResources))
    $w = New-Xaml $xaml
    $w.FindName('CapTitle').Text = "$ControlName için tuş ata"
    $w.FindName('CapAbout').Text = $About
    $list = $w.FindName('CapList')
    $ph = New-Object Windows.Controls.ComboBoxItem; $ph.Content = 'Listeden seç...'; $ph.Tag = ''; [void]$list.Items.Add($ph)
    foreach ($k in ($script:Schema.Keys | Where-Object { $_ -notmatch '^0x' })) { $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $k; $i.Tag = $k; [void]$list.Items.Add($i) }
    $list.SelectedIndex = 0
    $w.Tag = ''
    $w.Add_PreviewKeyDown({ param($snd, $ea)
        $k = $ea.Key
        if ($k -eq 'System') { $k = $ea.SystemKey }
        if ($k -eq 'ImeProcessed') { $k = $ea.ImeProcessedKey }
        $name = ConvertTo-GameKey ([string]$k)
        $ea.Handled = $true
        if ($name -and $name -cin $script:Schema.Keys) { $snd.Tag = $name; $snd.Close() }
        else { $snd.FindName('CapMsg').Text = "Bu tuş ($k) desteklenmiyor. Başka bir tuş dene ya da listeden seç." }
    })
    $w.FindName('CapArea').Add_MouseDown({ param($snd, $ea)
        $name = ConvertTo-GameMouse ([string]$ea.ChangedButton)
        $ea.Handled = $true
        $win = [Windows.Window]::GetWindow($snd)
        if ($name) { $win.Tag = $name; $win.Close() }
    })
    $w.FindName('CapPick').Add_Click({ param($snd, $ea)
        $win = [Windows.Window]::GetWindow($snd)
        $sel = $win.FindName('CapList').SelectedItem
        if ($sel -and $sel.Tag) { $win.Tag = [string]$sel.Tag; $win.Close() }
        else { $win.FindName('CapMsg').Text = 'Önce listeden bir tuş seç.' }
    })
    $w.FindName('CapCancel').Add_Click({ param($snd, $ea) $win = [Windows.Window]::GetWindow($snd); $win.Tag = ''; $win.Close() })
    return $w
}

function Read-KeyCapture([string]$ControlName, [string]$About) {
    $w = New-CaptureWindow $ControlName $About
    if ($script:Win -and $script:Win.IsVisible) { $w.Owner = $script:Win }
    [void]$w.ShowDialog()
    return [string]$w.Tag
}

# ---- Ana pencere XAML ------------------------------------------------------------------------------------
$script:MainXaml = @'
<Window @NS@ Title="PANDİK - GTA VI" Width="1240" Height="820" MinWidth="1100" MinHeight="700"
        WindowStartupLocation="CenterScreen" Background="#0C0C0E" FontFamily="Segoe UI" FontSize="13" Foreground="#F2F2F3"
        UseLayoutRounding="True" SnapsToDevicePixels="True" TextOptions.TextFormattingMode="Display">
  <Window.Resources>@RES@</Window.Resources>
  <Grid x:Name="Root" TextElement.Foreground="#F2F2F3" Background="#0C0C0E">
    <Grid.RowDefinitions><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>

    <TabControl x:Name="Tabs" Grid.Row="0">
      <!-- sol menunun alti: surum kutusu -->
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

      <!-- ============ 1. OYNA ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 0 0 L 11 6.5 L 0 13 Z" Fill="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" VerticalAlignment="Center"/>
            <TextBlock Text="Oyna" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}"><Run Text="Oynamaya "/><Run Text="hazır" Foreground="#FF6B1A"/></TextBlock>
            <TextBlock x:Name="PlayNote" Style="{StaticResource Dim}" Margin="0,6,0,0"/>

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
                    <StackPanel VerticalAlignment="Center">
                      <TextBlock Text="Konsol profili" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Oyunun hangi Xbox gibi çalışacağı. Series S ekran kartından daha az ister ve takılmayı azaltır."/>
                    </StackPanel>
                    <Border Grid.Column="1" Style="{StaticResource SegBox}">
                      <StackPanel Orientation="Horizontal">
                        <RadioButton x:Name="QcS" Content="Series S" GroupName="qc" Tag="s"/>
                        <RadioButton x:Name="QcX" Content="Series X" GroupName="qc" Tag="x"/>
                      </StackPanel>
                    </Border>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center">
                      <TextBlock Text="Kare hızı sınırı" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Oyunun saniyede hedeflediği kare (frame_rate). Oyunun kendi değeri 30."/>
                    </StackPanel>
                    <Border Grid.Column="1" Style="{StaticResource SegBox}">
                      <StackPanel Orientation="Horizontal">
                        <RadioButton x:Name="Fr30" Content="30" GroupName="fr" Tag="30"/>
                        <RadioButton x:Name="Fr40" Content="40" GroupName="fr" Tag="40"/>
                        <RadioButton x:Name="Fr60" Content="60" GroupName="fr" Tag="60"/>
                      </StackPanel>
                    </Border>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Ray tracing kalitesi" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock x:Name="RtNote" Style="{StaticResource Dim}" Text="Oyunun donanımsal ray tracing gölgeleri (güneş, lambalar, uzak ışıklar, hareketli nesneler) ve ışın yapısı. Yüksek daha güzel, ekran kartını daha çok yorar."/>
                    </StackPanel>
                    <ComboBox x:Name="QcRt" Grid.Column="1" Width="220" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="DLSS Ray Reconstruction (deneysel)" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Ray tracing gölgelerini, yansımaları ve ışığı DLSS ile temizler (gürültü ve titreme azalır). Yükseltici DLSS olmalı; ekran kartını yorar ve bellek ister: 8 GB kartlarda açma. Sorun olursa oyun kendiliğinden normal DLSS'e döner. Program v1.3.1 ve sonrası."/>
                    </StackPanel>
                    <CheckBox x:Name="QcRr" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Net uzak zemin (16x anizotropik filtre)" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Eğik açıdan görülen yol, zemin ve duvar dokularını netleştirir (LARP_ANISO_16). FPS etkisi çok az. Program v1.3.1 ve sonrası."/>
                    </StackPanel>
                    <CheckBox x:Name="QcAniso" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Az gecikmeli kare üretimi (DLSS FG / MFG)" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Ara kare açıkken ekran 4 yerine 2 tamponla çalışır: kuyrukta bekleyen kare azalır, gecikme düşer. VODKA 0.5.2'nin 'DLSS Frame Gen Pacing Fix'i (LARP_SL_BUFFERS=2). Yalnız DLSS kare üretiminde işler; FSR ve XeSS'te etkisi yok. Oyunun kendi FPS'i düşükse (15 altı) hiçbir ayar gecikmeyi gideremez, 3x ve 4x yalnız görüntüyü akıcılaştırır."/>
                    </StackPanel>
                    <CheckBox x:Name="QcFgLat" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Uzun donmayı kes (shader beklemesi 2 sn)" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Sürücü yeni bir shader'ı geç derlerse oyun 10 sn yerine en çok 2 sn bekler; o nesne bir an görünmeyebilir ama oyun donmaz (LARP_PIPELINE_WAIT_MAX_S=2)."/>
                    </StackPanel>
                    <CheckBox x:Name="QcPipeWait" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}" BorderThickness="0">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="DLSS / FSR ile net dokular" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Büyütülen görüntüde dokular bir kademe net seçilir (mip_bias). Net en keskini; ince çizgilerde hafif parıldayabilir."/>
                    </StackPanel>
                    <ComboBox x:Name="OptMipBias" Grid.Column="1" Width="220" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}" BorderThickness="0,1,0,0">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="DLSS modeli" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="K: RTX 20/30 kartlarda daha hızlı, daha az yumuşatılmış, daha 'ham' görüntü (larp v1.4'ün bu kartlardaki varsayılanı). M: en yeni model. Varsayılan: RTX 20/30'da E (en hızlısı), diğer kartlarda K. DLSS açıkken geçerli; oyunun bir sonraki açılışında."/>
                    </StackPanel>
                    <ComboBox x:Name="OptDlssPreset" Grid.Column="1" Width="220" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
                <Border Style="{StaticResource QRow}" BorderThickness="0,1,0,0">
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel VerticalAlignment="Center" Margin="0,0,20,0">
                      <TextBlock Text="Çizim kayıt iş parçacıkları" FontSize="14" FontWeight="SemiBold"/>
                      <TextBlock Style="{StaticResource Dim}" Text="Oyunun çizim komutlarını kaydeden iş parçacığı sayısı. Otomatik: işlemcinin yarısı (6 çekirdek / 12 iş parçacığında 6), VODKA 0.7.3 gibi; işlemcide tıkanan PC'lerde iş parçacıkları birbirini daha az bekler. Varsayılan: işlemcinin yarısı, 5 ile 8 arası. 5 (deneme): oyunun kendi sayısı; asenkron hesaplama yalnız bununla açık kalır (6 ve üstünde motor kapatır), kart hesaplamayı çizimle aynı anda yapabilir ama işlemciye bir iş parçacığı az düşer."/>
                    </StackPanel>
                    <ComboBox x:Name="OptRecThreads" Grid.Column="1" Width="220" VerticalAlignment="Center"/>
                  </Grid>
                </Border>
              </StackPanel>
            </Border>

            <!-- MFG Unlocker seridi (vodka gibi) -->
            <Border Background="#17171A" BorderBrush="#232327" BorderThickness="1" CornerRadius="12" Padding="20,14" Margin="0,0,0,22">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                <Ellipse x:Name="QmDot" Width="9" Height="9" Fill="#71717A" VerticalAlignment="Center" Margin="0,0,14,0"/>
                <StackPanel Grid.Column="1" VerticalAlignment="Center">
                  <TextBlock x:Name="QmTitle" FontSize="14" FontWeight="Bold" Text="MFG Unlocker"/>
                  <TextBlock x:Name="QmText" Style="{StaticResource Dim}"/>
                </StackPanel>
                <TextBlock Grid.Column="2" Text="Kare üretimi kilidi" FontWeight="SemiBold" VerticalAlignment="Center" Margin="16,0,12,0"/>
                <CheckBox x:Name="QcMfg" Grid.Column="3" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
              </Grid>
            </Border>

            <Grid>
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="16"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
              <Border Style="{StaticResource Card}">
                <StackPanel>
                  <TextBlock Text="TAHMİNİ FPS (EKRANDA)" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                  <Grid>
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="12"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                    <StackPanel Grid.Column="0">
                      <TextBlock Text="SERIES S" FontSize="11.5" FontWeight="SemiBold" Foreground="#71717A"/>
                      <TextBlock x:Name="FpsS" FontSize="28" FontWeight="Bold" Foreground="White"/>
                      <TextBlock x:Name="FpsSSub" FontSize="12" Foreground="#A1A1AA" TextWrapping="Wrap"/>
                    </StackPanel>
                    <StackPanel Grid.Column="2">
                      <TextBlock Text="SERIES X" FontSize="11.5" FontWeight="SemiBold" Foreground="#71717A"/>
                      <TextBlock x:Name="FpsX" FontSize="28" FontWeight="Bold" Foreground="White"/>
                      <TextBlock x:Name="FpsXSub" FontSize="12" Foreground="#A1A1AA" TextWrapping="Wrap"/>
                    </StackPanel>
                  </Grid>
                  <TextBlock x:Name="FpsNote" Style="{StaticResource Dim}" Margin="0,10,0,0" TextWrapping="Wrap"/>
                </StackPanel>
              </Border>
              <Border Grid.Column="2" Style="{StaticResource Card}">
                <StackPanel>
                  <TextBlock Text="ÖNERİLEN (BU PC)" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                  <TextBlock x:Name="RecTitle" FontSize="20" FontWeight="Bold" Foreground="White" TextWrapping="Wrap"/>
                  <TextBlock x:Name="RecWhy" Style="{StaticResource Dim}" Margin="0,6,0,0"/>
                  <Button x:Name="BtnRecApply" Content="Önerileni uygula" Style="{StaticResource PinkBtn}" HorizontalAlignment="Left" Margin="0,12,0,0"/>
                </StackPanel>
              </Border>
            </Grid>

            <TextBlock Text="HAZIR AYARLAR" Style="{StaticResource Sec}" Margin="2,8,0,4"/>
            <TextBlock Style="{StaticResource Dim}" Margin="2,0,0,12" Text="Bir karta tıkla: ne değişeceğini gösteririz, onaylarsan uygulanır ve kaydedilir. Ayarlar oyunun bir sonraki açılışında geçerli olur."/>
            <UniformGrid x:Name="PresetPanel" Columns="3"/>

            <WrapPanel Margin="2,14,0,0">
              <StackPanel Orientation="Horizontal" Margin="0,0,22,0"><Ellipse Width="7" Height="7" Fill="#3DDC84" Margin="0,0,8,0" VerticalAlignment="Center"/><TextBlock x:Name="PlayFootGpu" Foreground="#A1A1AA" FontSize="12.5"/></StackPanel>
              <StackPanel Orientation="Horizontal" Margin="0,0,22,0"><Ellipse x:Name="PlayFootGameDot" Width="7" Height="7" Fill="#3DDC84" Margin="0,0,8,0" VerticalAlignment="Center"/><TextBlock x:Name="PlayFootGame" Foreground="#A1A1AA" FontSize="12.5"/></StackPanel>
              <StackPanel Orientation="Horizontal"><Ellipse x:Name="PlayFootRtDot" Width="7" Height="7" Fill="#3DDC84" Margin="0,0,8,0" VerticalAlignment="Center"/><TextBlock x:Name="PlayFootRt" Foreground="#A1A1AA" FontSize="12.5"/></StackPanel>
            </WrapPanel>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <!-- ============ 2. PC KURULUMU ============ -->
      <TabItem>
        <TabItem.Header>
          <Grid>
            <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 8 0 L 16 3 L 16 8 C 16 12.5 12.5 15.5 8 17 C 3.5 15.5 0 12.5 0 8 L 0 3 Z M 4.5 8.5 L 7 11 L 11.5 6" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Grid.Column="1" Text="PC kurulumu" Margin="14,0,0,0" VerticalAlignment="Center"/>
            <Border x:Name="NavBadgeBox" Grid.Column="2" Background="#FF6B1A" CornerRadius="9" MinWidth="18" Height="18" Padding="5,0" Margin="16,0,0,0" VerticalAlignment="Center" Visibility="Collapsed">
              <TextBlock x:Name="NavBadge" FontSize="11" FontWeight="Bold" Foreground="White" HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
          </Grid>
        </TabItem.Header>
        <ScrollViewer x:Name="SetupScroll" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="PC kurulumu"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" Text="Bilgisayarın oyuna hazır mı: sorunları ve nasıl düzeltileceğini burada görürsün."/>
            <Grid>
              <Grid.ColumnDefinitions><ColumnDefinition Width="1.1*"/><ColumnDefinition Width="16"/><ColumnDefinition Width="1*"/></Grid.ColumnDefinitions>
              <StackPanel Grid.Column="0">
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="LOGLARDAN SORUN BUL VE AYARLA" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                    <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="Takılma, FPS düşüşü ya da çökme mi yaşadın? Bu düğme son oyununun logunu okur: takılmaların sebebini rakamlarıyla bulur ve çözecek ayarı söyler. Her öneriyi tek tek sorar, sen onaylamadan hiçbir şey değişmez."/>
                    <TextBlock x:Name="LogFixNote" Style="{StaticResource Dim}" Foreground="#BFF5D6" TextWrapping="Wrap" Margin="0,8,0,0"/>
                    <Button x:Name="BtnLogFix" Content="Logları analiz et ve ayarla" Style="{StaticResource PinkBtn}" HorizontalAlignment="Left" Margin="0,12,0,0"/>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="SORUN KONTROLÜ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                    <TextBlock x:Name="HealthNote" Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,0,0,6"/>
                    <StackPanel x:Name="HealthList"/>
                    <StackPanel Orientation="Horizontal" Margin="0,12,0,0">
                      <Button x:Name="BtnNvFix" Content="Shader yığınını 2048 MB yap" Style="{StaticResource PinkBtn}" Margin="0,0,10,0" Visibility="Collapsed"/>
                      <Button x:Name="BtnTdrFix" Content="TDR'yi 10 sn yap" Style="{StaticResource PinkBtn}" Margin="0,0,10,0" Visibility="Collapsed"/>
                      <Button x:Name="BtnHealthRefresh" Content="Yeniden kontrol et" Style="{StaticResource CyanBtn}"/>
                    </StackPanel>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="OYUN DOSYALARI" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                    <StackPanel Orientation="Horizontal" Margin="0,2,0,8">
                      <Border x:Name="GfPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A"><TextBlock x:Name="GfPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                    </StackPanel>
                    <TextBlock x:Name="GfNote" Style="{StaticResource Dim}" TextWrapping="Wrap"/>
                  </StackPanel>
                </Border>
              </StackPanel>
              <StackPanel Grid.Column="2">
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="SİSTEM ÖZETİ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                    <Grid x:Name="SumGrid" Margin="0,2,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="108"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                    </Grid>
                    <Button x:Name="BtnSumMore" Content="Ayrıntılı analiz  ↓" Style="{StaticResource CyanBtn}" HorizontalAlignment="Left" Margin="0,14,0,0"/>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="SHADER CACHE" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                    <TextBlock x:Name="CacheInfo" Style="{StaticResource Dim}" Foreground="#F2F2F3"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" Text="Program güncellenince yeni sürüm kendi dosyalarını yazar; eskilerin çoğu kullanılmadan kalır ve diski doldurur. 'Eski dosyaları bul' yalnızca şimdiki program sürümünün hiç okumadığı dosyaları listeler; silmeden önce sorar."/>
                    <Button x:Name="BtnCacheClean" Content="Eski dosyaları bul" Style="{StaticResource CyanBtn}" HorizontalAlignment="Left" Margin="0,12,0,0"/>
                  </StackPanel>
                </Border>
              </StackPanel>
            </Grid>
            <Border x:Name="SysCard" Style="{StaticResource Card}">
              <StackPanel>
                <Grid Margin="0,0,0,10">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                  <StackPanel>
                    <TextBlock Text="SİSTEM ANALİZİ" Style="{StaticResource Sec}" Margin="0,0,0,4"/>
                    <TextBlock x:Name="SysStatus" Style="{StaticResource Dim}" Text="Analiz ediliyor..."/>
                  </StackPanel>
                  <Button x:Name="SysRefresh" Grid.Column="1" Content="Yeniden analiz et" Style="{StaticResource CyanBtn}" VerticalAlignment="Center" Margin="0,0,10,0"/>
                  <Button x:Name="SysCopy" Grid.Column="2" Content="Panoya kopyala" Style="{StaticResource CyanBtn}" VerticalAlignment="Center"/>
                </Grid>
                <StackPanel x:Name="SysPanel"/>
              </StackPanel>
            </Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <!-- ============ 3. AYARLAR ============ -->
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
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,0" Text="Oyundaki F10 menüsüyle aynı dosyalar. Değişiklikler alttaki Kaydet ile yazılır."/>
          </StackPanel>
          <TabControl x:Name="SetTabs" Grid.Row="1" Style="{StaticResource SubTabs}" Margin="4,0,0,0">

@SHEETS@
            <TabItem Header="Kontroller" Style="{StaticResource SubTab}">
              <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
                <StackPanel Margin="40,18,36,22">
                  <Grid Margin="0,0,0,14">
                    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                    <StackPanel>
                      <TextBlock Text="KONTROLLER (F10 > Kontroller)" Style="{StaticResource H1}" Margin="0"/>
                      <TextBlock Style="{StaticResource Dim}" Text="bin\bindings.ini (oyundaki F10 > Controls ile aynı dosya). 'Ata' deyip bir tuşa ya da fare düğmesine bas. Boş bırakılan kontrol oyuna 'none' olarak yazılır."/>
                    </StackPanel>
                    <Button x:Name="CtlResetAll" Grid.Column="1" Content="Hepsini varsayılana al" Style="{StaticResource CyanBtn}" VerticalAlignment="Center" Margin="14,0,0,0"/>
                  </Grid>
                  <Border Style="{StaticResource Card}" Margin="0,0,0,18">
                    <Grid>
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="40"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="FARE VE SÜRÜŞ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Text="Fare hassasiyeti (sensitivity)" FontWeight="SemiBold" Margin="0,4,0,0"/>
                        <Grid Margin="0,6,0,0">
                          <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="60"/></Grid.ColumnDefinitions>
                          <Slider x:Name="CtlSens" Minimum="1" Maximum="50" TickFrequency="1" IsSnapToTickEnabled="True" VerticalAlignment="Center"/>
                          <TextBlock x:Name="CtlSensVal" Grid.Column="1" HorizontalAlignment="Right" VerticalAlignment="Center" FontWeight="Bold" Foreground="#FF8A3D" FontSize="15"/>
                        </Grid>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,2,0,0" Text="0.1 (yavaş) - 5.0 (hızlı); varsayılan 1.0."/>
                        <CheckBox x:Name="CtlKbDrive" Content="Klavye ile sürüş (keyboard_driving)" Margin="0,18,0,0"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" Text="Açıkken araçta el freni tuşu (aşağıdaki 'Sürüş el freni') çalışır."/>
                      </StackPanel>
                      <StackPanel Grid.Column="2" Margin="0,30,0,0">
                        <CheckBox x:Name="CtlInvert" Content="Fareyi ters çevir: yukarı-aşağı (invert_y)"/>
                        <CheckBox x:Name="CtlWheel" Content="Fare tekerleği yönünü ters çevir (wheel_invert)" Margin="0,16,0,0"/>
                        <TextBlock Text="Araçta direksiyonu otomatik ortala (vehicle_auto_center)" FontWeight="SemiBold" Margin="0,18,0,0"/>
                        <ComboBox x:Name="CtlAuto" Margin="0,8,0,0" Width="260" HorizontalAlignment="Left"/>
                      </StackPanel>
                    </Grid>
                  </Border>
                  <TextBlock Text="TUŞ ATAMALARI" Style="{StaticResource Sec}"/>
                  <StackPanel x:Name="KbList"/>
                </StackPanel>
              </ScrollViewer>
            </TabItem>

            <TabItem Header="Motor" Style="{StaticResource SubTab}">
              <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
                <StackPanel Margin="40,18,36,22">
                  <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,0,0,12" Text="Motorun kendi ayarları. 'Kademe' seçeneği motorun ekran kartı belleğine göre seçtiği değeri kullanır (6 GB ve altı: 6gb_smooth, 12 GB'a kadar: 8gb_high, üstü: 16gb_ultra). Oyunun bir sonraki açılışında geçerli olur. Görüntü, efekt, kalabalık ve trafik ayarları Grafik ve Gelişmiş sekmelerinde."/>
                  <StackPanel x:Name="ShOpts"/>
                </StackPanel>
              </ScrollViewer>
            </TabItem>

            <TabItem Header="Paket ayarları" Style="{StaticResource SubTab}">
              <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
                <Grid Margin="40,18,36,22">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="16"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <StackPanel Grid.Column="0">
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="PENCERE" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <CheckBox x:Name="OptFull" Content="Pencereli tam ekran (fullscreen)"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" Text="Açıkken oyun bütün ekranı kaplayan çerçevesiz bir pencerede başlar. Oyunda Alt+Enter ikisi arasında geçiş yapar, Alt'ı basılı tutmak fareyi serbest bırakır."/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="TUŞ RESİMLERİ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Style="{StaticResource Dim}" Text="Oyunda ekranda çıkan tuş resimleri (button_prompts). Oyun açılırken seçilir."/>
                        <ComboBox x:Name="OptPrompts" Margin="0,8,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock x:Name="OptPromptsNote" Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap"/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="MOUSE VE KLAVYE" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <CheckBox x:Name="OptMK" Content="Mouse ve klavye ile oyna (mouse_keyboard)"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" Text="Açıkken fare kamerayı çevirir, sol tık ateş, sağ tık nişan; tuşları Kontroller sekmesinden değiştirirsin."/>
                        <TextBlock Text="Fare hassasiyeti (kamera dönüşü)" FontWeight="SemiBold" Margin="0,18,0,0"/>
                        <Grid Margin="0,8,0,0">
                          <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="86"/></Grid.ColumnDefinitions>
                          <Slider x:Name="SensSlider" Minimum="5" Maximum="50" TickFrequency="1" IsSnapToTickEnabled="True" VerticalAlignment="Center"/>
                          <TextBlock x:Name="SensVal" Grid.Column="1" HorizontalAlignment="Right" VerticalAlignment="Center" FontWeight="Bold" Foreground="#FF8A3D" FontSize="15"/>
                        </Grid>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,2,0,0" Text="Sola yavaş, sağa hızlı (0.0005 - 0.0050). Oyunun kendi değeri 0.0015."/>
                        <CheckBox x:Name="SensDefault" Content="Oyunun kendi değerini kullan (default)" Margin="0,10,0,0"/>
                        <CheckBox x:Name="OptInv" Content="Fareyi ters çevir: yukarı-aşağı (mouse_invert_y)" Margin="0,16,0,0"/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="MENÜ VE YAMA" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <CheckBox x:Name="OptMenu" Content="WERFESR MENU HUB (oyunda F4) açık (werfesr_menu)"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" Text="Araç çıkarma, ölümsüzlük, hava, ışınlanma gibi şeyleri oyun içinden açar."/>
                        <CheckBox x:Name="OptTr" Content="TR yamanın yeni sürümünü her açılışta ara (tr_patch_update)" Margin="0,16,0,0"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" Text="Yama kurulu değilse bir şey yapmaz."/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="CO-OP (DENEYSEL)" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="Arkadaşınla aynı açık dünyada: birbirinizi ve birbirinizin aracını görürsünüz, saat host'unkine uyar. Biri host olur, öbürü onun adresine katılır. İkiniz aynı sanal ağda (Radmin VPN, ZeroTier) olun ya da host UDP portunu açsın."/>
                        <TextBlock Text="Mod" FontWeight="SemiBold" Margin="0,12,0,0"/>
                        <ComboBox x:Name="CoopMode" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Text="Host'un adresi (katılırken)" FontWeight="SemiBold" Margin="0,12,0,0"/>
                        <TextBox x:Name="CoopAddress" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Text="Port (ikinizde aynı)" FontWeight="SemiBold" Margin="0,12,0,0"/>
                        <TextBox x:Name="CoopPort" Margin="0,6,0,0" Width="120" HorizontalAlignment="Left"/>
                        <TextBlock x:Name="CoopNote" Style="{StaticResource Dim}" Margin="0,10,0,0" TextWrapping="Wrap"/>
                      </StackPanel>
                    </Border>
                  </StackPanel>
                  <StackPanel Grid.Column="2">
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="CACHE KLASÖRÜ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Style="{StaticResource Dim}" Text="Oyunun shader ve pipeline önbelleği (cache_dir). SSD'ye almak her açılıştaki pipeline yüklemesini hızlandırır."/>
                        <Grid Margin="0,12,0,0">
                          <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                          <TextBox x:Name="CacheText" IsReadOnly="True"/>
                          <Button x:Name="CacheBrowse" Grid.Column="1" Content="Klasör seç..." Style="{StaticResource PinkBtn}" Margin="10,0,0,0"/>
                        </Grid>
                        <StackPanel Orientation="Horizontal" Margin="0,10,0,0">
                          <Button x:Name="CacheDefault" Content="Varsayılana dön" Style="{StaticResource CyanBtn}" Margin="0,0,10,0"/>
                          <Button x:Name="CacheOpen" Content="Klasörü aç" Style="{StaticResource CyanBtn}"/>
                        </StackPanel>
                        <Border Background="#1FFFB547" BorderBrush="#66FFB547" BorderThickness="1" CornerRadius="8" Padding="12,9" Margin="0,14,0,0">
                          <TextBlock x:Name="CacheNote" Style="{StaticResource Dim}" Foreground="#FFD9A0" Text="Önemli: Yeni klasör seçmeden önce şimdiki cache klasörünün içini oraya kopyala; yoksa oyun ilk açılışta cache'i baştan kurar (uzun sürer)."/>
                        </Border>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="AKITILAN DOKU BÜTÇESİ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Style="{StaticResource Dim}" Text="stream_budget: tier (motorun kartına göre seçtiği: 6 GB 1850, 8-12 GB 3200, 16 GB+ oyunun kendi), default (oyunun kendi değeri: Series X 6236, Series S 3977 MB) ya da MB cinsinden bir sayı."/>
                        <WrapPanel Margin="0,12,0,0">
                          <TextBox x:Name="BudgetText" Width="120" Margin="0,0,10,6"/>
                          <TextBlock Text="MB" VerticalAlignment="Center" Foreground="#A1A1AA" Margin="0,0,14,6"/>
                          <Button x:Name="BudgetTier" Content="Kademe (tier)" Style="{StaticResource CyanBtn}" Margin="0,0,6,6" Tag="tier" Padding="12,7"/>
                          <Button x:Name="BudgetDefault" Content="default" Style="{StaticResource CyanBtn}" Margin="0,0,6,6" Tag="default" Padding="12,7"/>
                          <Button x:Name="Budget2000" Content="2000" Style="{StaticResource CyanBtn}" Margin="0,0,6,6" Tag="2000" Padding="12,7"/>
                          <Button x:Name="Budget3000" Content="3000" Style="{StaticResource CyanBtn}" Margin="0,0,6,6" Tag="3000" Padding="12,7"/>
                          <Button x:Name="Budget4000" Content="4000" Style="{StaticResource CyanBtn}" Tag="4000" Padding="12,7" Margin="0,0,0,6"/>
                        </WrapPanel>
                        <TextBlock x:Name="BudgetMsg" Style="{StaticResource Dim}" Margin="0,8,0,0" Foreground="#FFB547"/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="OYUN İÇİ BAŞLANGIÇ AYARLARI (F10)" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="Oyundaki F10 menüsünün oyun açılırken okunan ayarları (data\7952987A\menu_style.ini). Oyunun bir sonraki açılışında geçerli olur."/>
                        <TextBlock Text="Performans paneli açık başlasın (F9)" FontWeight="SemiBold" Margin="0,10,0,0"/>
                        <ComboBox x:Name="Ms_perf_overlay" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="F9 performans paneli oyun açılırken gösterilir; F9 yine açıp kapatır."/>
                        <TextBlock Text="Açılış önerileri (advisor)" FontWeight="SemiBold" Margin="0,14,0,0"/>
                        <ComboBox x:Name="Ms_advisor" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="Açılışta shader yığını ve RAM hızı gibi kontrolleri yapıp loga ve konsola öneri yazar."/>
                        <TextBlock Text="Görüntüyü pencereye ger" FontWeight="SemiBold" Margin="0,14,0,0"/>
                        <ComboBox x:Name="Ms_stretch" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="Açıkken görüntü pencerenin tamamını doldurur (oran bozulabilir); kapalıyken oran korunur."/>
                        <TextBlock Text="Ekran kartı bellek sınırı (VRAM)" FontWeight="SemiBold" Margin="0,14,0,0"/>
                        <ComboBox x:Name="Ms_card_budget" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="Programın esas aldığı ekran kartı belleği. VRAM dolup takılıyorsa düşür."/>
                        <TextBlock Text="DualSense uyarlanabilir tetikler" FontWeight="SemiBold" Margin="0,14,0,0"/>
                        <ComboBox x:Name="Ms_ds_triggers" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="Oyunun tetik efektlerini ve tetik titreşimini DualSense kola gönderir (sadece DualSense)."/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="DÜZELTMELER" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                        <CheckBox x:Name="OptSunFloor" Content="Güneş gölgesi en az Medium (rt_sun_shadow_floor)"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" TextWrapping="Wrap" Text="Ray tracing güneş gölgesi Low iken insanlarda ve yüzeylerde siyah kare/merdiven gölgeler çıkıyordu; açıkken en az Medium kullanılır."/>
                        <CheckBox x:Name="OptRangeFix" Content="Bellek ayırıcı düzeltmesi (range_allocator_fix)" Margin="0,14,0,0"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" TextWrapping="Wrap" Text="Oyunun bellek ayırıcısında iki iş parçacığı aynı anda çalışınca oluşan donma ve çökme düzeltmesi. Sadece bir sorun olursa denemek için kapat."/>
                        <CheckBox x:Name="OptWatchdog" Content="Uzun yüklemede oyunu kapatma (title_watchdog = 0)" Margin="0,14,0,0"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="34,6,0,0" TextWrapping="Wrap" Text="Oyunun kendi donma bekçisi 30 saniye kare çizilmezse oyunu kapatıyor (crash gibi görünür). İşaretlersen uzun yükleme çöktürmez; ama gerçekten donarsa oyunu sen kapatırsın."/>
                      </StackPanel>
                    </Border>
                    <Border Style="{StaticResource Card}">
                      <StackPanel>
                        <TextBlock Text="PERFORMANS VE TAKILMA" Style="{StaticResource Sec}" Margin="0,0,0,4"/>
                        <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Margin="0,0,0,8" Text="Programın zaten bildiği ama kapalı duran ayarlar (larp'ın kendi anahtarları). Hepsi kapalı başlar; oyunun bir sonraki açılışında geçerli olur. Birini açınca ilk açılış biraz uzun sürebilir."/>
                        <StackPanel x:Name="PerfOpts"/>
                        <TextBlock Text="DirectStorage tampon boyutu" FontWeight="SemiBold" Margin="0,14,0,0"/>
                        <ComboBox x:Name="OptDsStaging" Margin="0,6,0,0" Width="260" HorizontalAlignment="Left"/>
                        <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" TextWrapping="Wrap" Text="Hızlı NVMe SSD'lerde daha büyük tampon, oyun dosyalarını daha az parçada okur (LARP_DSTORAGE_STAGING_MB). SATA SSD ve HDD'de varsayılanda bırak."/>
                      </StackPanel>
                    </Border>
                  </StackPanel>
                </Grid>
              </ScrollViewer>
            </TabItem>
          </TabControl>
        </Grid>
      </TabItem>

      <!-- ============ 4. CALISMA DOSYALARI ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 8 0 L 16 4 L 8 8 L 0 4 Z M 0 8 L 8 12 L 16 8 M 0 12 L 8 16 L 16 12" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Çalışma dosyaları" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Çalışma dosyaları"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" Text="Programın yanında yüklenen dosyalar ve açıp kapatabileceğin kilit açıcılar. Oyun açıkken değiştirilemez."/>
            <Grid>
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="16"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
              <StackPanel Grid.Column="0">
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="DLSS 5: HANGİSİ AÇIK OLSUN?" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                    <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="DLSS 5'in iki yolu var. İkisi aynı anda çalışmaz: birini açınca diğeri kapanır."/>
                    <Grid Margin="0,14,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="Yerleşik DLSS 5 (motorun içinde)" FontWeight="SemiBold"/>
                        <Border x:Name="NrPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left" Margin="0,6,0,0"><TextBlock x:Name="NrPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="NrOn" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock x:Name="NrNote" Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap"/>
                    <Grid Margin="0,10,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel VerticalAlignment="Center" Margin="0,0,16,0">
                        <TextBlock Text="Model boyutu" FontWeight="SemiBold"/>
                        <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="Küçüldükçe çok hızlanır. Oyunda F10 > DLSS 5 model size ile de değişir."/>
                      </StackPanel>
                      <ComboBox x:Name="NrScale" Grid.Column="1" Width="120" VerticalAlignment="Center"/>
                    </Grid>
                    <Grid Margin="0,18,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="DLSS 5 Uplift (ReShade eklentisi, menüsü F3)" FontWeight="SemiBold"/>
                        <Border x:Name="UpPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left" Margin="0,6,0,0"><TextBlock x:Name="UpPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="UpOn" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock x:Name="UpNote" Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap"/>
                    <Border Background="#1F3DDC84" BorderBrush="#663DDC84" BorderThickness="1" CornerRadius="8" Padding="12,9" Margin="0,12,0,0">
                      <TextBlock Style="{StaticResource Dim}" Foreground="#BFF5D6" TextWrapping="Wrap" Text="Ölçüm (RTX 3060, 1080p, XeSS 3x kare üretimi, 20 Aralık 2026 logları): Uplift ekranda 56 FPS. Yerleşik %50: 44 FPS (DLSS 5 her karede 12 ms). Yerleşik %100: 30 FPS (39 ms). Uplift'in yanındaki FrameWarp eklentisi açıksa oyun 2 FPS'e düşüyordu: o kapalı kalsın. 8 GB ve altı kartlarda yerleşikte %50 ya da %25 seç."/>
                    </Border>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <Grid>
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="DLSS INT8 KARE ÜRETİMİ (RTX 30, MFG'SİZ)" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                        <Border x:Name="Int8Pill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left"><TextBlock x:Name="Int8PillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="Int8On" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock x:Name="Int8Note" Style="{StaticResource Dim}" Margin="0,10,0,0" TextWrapping="Wrap"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap" Text="RTX 30 kartlarda DLSS kare üretimini MFG Unlocker olmadan açar (sdli1995/dlssg_for_sm86). Açınca F10'daki kare üreticisi DLSS olur ve MFG Unlocker kapanır; ikisi birlikte çalışmaz."/>
                    <WrapPanel Margin="0,14,0,0">
                      <Button x:Name="BtnInt8Get" Content="İndir" Style="{StaticResource PinkBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnInt8Remove" Content="Kaldır" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                    </WrapPanel>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <Grid>
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="MFG UNLOCKER" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                        <Border x:Name="MfgPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left"><TextBlock x:Name="MfgPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="MfgOn" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock x:Name="MfgNote" Style="{StaticResource Dim}" Margin="0,10,0,0"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" Text="DLSS kare üretimini RTX 30 ve 20 kartlarda da açar: 2x, 3x, 4x. Oyunda Backspace ile kendi menüsü açılır; kaç kare üretileceğini oradan da seçersin. Açınca F10'daki kare üreticisi DLSS olur. github.com/dashdogy/MFG-Unlocker"/>
                    <WrapPanel Margin="0,14,0,0">
                      <Button x:Name="BtnMfgGet" Content="İndir" Style="{StaticResource PinkBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnMfgCheck" Content="Güncellemeleri denetle" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnMfgRemove" Content="Kaldır" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnMfgReset" Content="MFG ayarlarını sıfırla" Style="{StaticResource CyanBtn}" Margin="0,0,8,8" ToolTip="MFG Unlocker'ın kendi menüsündeki seçimleri güvenli hâle döndürür: mod 'Oyuna göre' (kaç kare üretileceğini oyunun F10 ayarı belirler), DLSS 5 kapalı."/>
                    </WrapPanel>
                    <Border Background="#1FFFB547" BorderBrush="#66FFB547" BorderThickness="1" CornerRadius="8" Padding="12,9" Margin="0,8,0,0">
                      <TextBlock Style="{StaticResource Dim}" Foreground="#FFD9A0" TextWrapping="Wrap" Text="Dikkat: MFG Unlocker bu portta oyunu belirgin şekilde kastırıyor. RTX 20/30 kartlarda DLSS kare üretimini taklit ederek çalıştığı için taban FPS düşüyor ve kare süreleri dalgalanıyor (ölçümde ortalama 12 FPS, FSR kare üretimiyle 19,5). İçindeki DLSS 5 bir RTX 3060'ta her karede yaklaşık 31 ms ekran kartı süresi harcıyor. Akıcı oyun için kapalı tutup FSR kare üretimini kullan."/>
                    </Border>
                    <Border x:Name="MfgLegacyBox" Background="#1FFFB547" BorderBrush="#66FFB547" BorderThickness="1" CornerRadius="8" Padding="12,9" Margin="0,8,0,0" Visibility="Collapsed">
                      <StackPanel>
                        <TextBlock x:Name="MfgLegacyNote" Style="{StaticResource Dim}" Foreground="#FFD9A0"/>
                        <Button x:Name="BtnMfgLegacy" Content="Kenara al" Style="{StaticResource CyanBtn}" HorizontalAlignment="Left" Margin="0,8,0,0"/>
                      </StackPanel>
                    </Border>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <Grid>
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="DLSS 5 DOSYASI (MFG UNLOCKER YOLU İÇİN, YERLEŞİK DE KULLANIR)" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                        <Border x:Name="Dlss5Pill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left"><TextBlock x:Name="Dlss5PillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="Dlss5On" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock x:Name="Dlss5Note" Style="{StaticResource Dim}" Margin="0,10,0,0"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" Text="MFG Unlocker'ın menüsüne (Backspace) DLSS 5 sekmesini ekler: görüntüyü yapay zekayla yeniden işler. Ekran kartını çok yorar; FPS düşebilir. MFG Unlocker açık olmalı. Dosya pakette gelmez: DLSS Unlocked'ın (github.com/ShyVortex/dlss-unlocked) GitHub sürümünden indirilir ya da bilgisayarındaki kopya alınır."/>
                    <WrapPanel Margin="0,14,0,0">
                      <Button x:Name="BtnDlss5Get" Content="İndir (GitHub)" Style="{StaticResource PinkBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnDlss5Find" Content="Bilgisayarda bul" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnDlss5Pick" Content="Dosya seç..." Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnDlss5Remove" Content="Kaldır" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                    </WrapPanel>
                    <TextBlock Text="DLSS 5 AYARLARI" Style="{StaticResource Sec}" Margin="0,16,0,4"/>
                    <TextBlock Style="{StaticResource Dim}" TextWrapping="Wrap" Text="MFG Unlocker'ın oyundaki menüsünü (Backspace) açmadan, bütün DLSS 5 ayarları burada. Oyun kapalıyken değiştir: MFG Unlocker ayar dosyasını (bin\RTXMFG-Universal.json) oyun açılırken okur. Değişiklik hemen kaydedilir."/>
                    <WrapPanel Margin="0,10,0,0">
                      <TextBlock Text="Hazır görünüm:" VerticalAlignment="Center" Margin="0,0,8,8"/>
                      <Button x:Name="BtnD5Balanced" Content="Dengeli" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnD5Subtle" Content="Hafif" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnD5Strong" Content="Güçlü" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnD5Defaults" Content="Hepsini varsayılana döndür" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                    </WrapPanel>
                    <TextBlock x:Name="Dlss5OptsNote" Style="{StaticResource Dim}" Foreground="#FFD9A0" TextWrapping="Wrap" Margin="0,4,0,0"/>
                    <StackPanel x:Name="Dlss5Opts"/>
                  </StackPanel>
                </Border>
              </StackPanel>
              <StackPanel Grid.Column="2">
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <Grid Margin="0,0,0,6">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <TextBlock Text="PAKETTEKİ ÇALIŞMA DOSYALARI" Style="{StaticResource Sec}" Margin="0"/>
                      <TextBlock x:Name="RtSummary" Grid.Column="1" FontSize="12" FontWeight="SemiBold" Foreground="#3DDC84"/>
                    </Grid>
                    <StackPanel x:Name="RtList"/>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <TextBlock Text="TÜRKÇE YAMA (TR)" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                    <StackPanel Orientation="Horizontal" Margin="0,2,0,8">
                      <Border x:Name="TrPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A"><TextBlock x:Name="TrPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                    </StackPanel>
                    <TextBlock x:Name="TrNote" Style="{StaticResource Dim}"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" Foreground="#FFB547" Text="Not: Bu portta TR yama dünyanın yüklenmesini yavaşlatıyor. Yalnızca Türkçe altyazı istiyorsan kur."/>
                    <StackPanel Orientation="Horizontal" Margin="0,14,0,0">
                      <Button x:Name="BtnTrKur" Content="Yamayı kur" Style="{StaticResource PinkBtn}" Margin="0,0,10,0"/>
                      <Button x:Name="BtnTrKaldir" Content="Yamayı kaldır" Style="{StaticResource CyanBtn}"/>
                    </StackPanel>
                  </StackPanel>
                </Border>
                <Border Style="{StaticResource Card}">
                  <StackPanel>
                    <Grid>
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel>
                        <TextBlock Text="KENDİ TRAINER'IN" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                        <Border x:Name="TrainerPill" CornerRadius="11" Padding="11,3" BorderThickness="1" BorderBrush="#71717A" HorizontalAlignment="Left"><TextBlock x:Name="TrainerPillText" FontWeight="SemiBold" Foreground="#A1A1AA"/></Border>
                      </StackPanel>
                      <CheckBox x:Name="TrainerOn" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,10,0,0" Text="Oyunu launcher'dan başlatınca kendi enjektörün, oyun açıldıktan sonra kendiliğinden çalıştırılır. Paket hiçbir şey enjekte etmez; yalnızca seçtiğin programı başlatır. Neyi çalıştırdığın senin sorumluluğunda."/>
                    <TextBlock Text="Enjektör (.exe)" FontWeight="SemiBold" Margin="0,12,0,4"/>
                    <TextBlock x:Name="TrainerInjText" Style="{StaticResource Dim}" TextWrapping="Wrap"/>
                    <TextBlock Text="Trainer DLL'i (isteğe bağlı)" FontWeight="SemiBold" Margin="0,10,0,4"/>
                    <TextBlock x:Name="TrainerDllText" Style="{StaticResource Dim}" TextWrapping="Wrap"/>
                    <WrapPanel Margin="0,10,0,0">
                      <Button x:Name="BtnTrainerInj" Content="Enjektör seç..." Style="{StaticResource PinkBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnTrainerDll" Content="DLL seç..." Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                      <Button x:Name="BtnTrainerDllClear" Content="DLL'yi çıkar" Style="{StaticResource CyanBtn}" Margin="0,0,8,8"/>
                    </WrapPanel>
                    <Grid Margin="0,4,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel VerticalAlignment="Center" Margin="0,0,16,0">
                        <TextBlock Text="Oyun açıldıktan kaç saniye sonra" FontWeight="SemiBold"/>
                        <TextBlock Style="{StaticResource Dim}" Text="Dünya yüklenmeden enjekte edilirse çökebilir: 60-120 sn iyi (5-600)."/>
                      </StackPanel>
                      <TextBox x:Name="TrainerDelay" Grid.Column="1" Width="80" VerticalAlignment="Center"/>
                    </Grid>
                    <Grid Margin="0,10,0,0">
                      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                      <StackPanel VerticalAlignment="Center" Margin="0,0,16,0">
                        <TextBlock Text="Yönetici olarak başlat" FontWeight="SemiBold"/>
                        <TextBlock Style="{StaticResource Dim}" Text="Enjektör yönetici izni istiyorsa aç; Windows onay sorar."/>
                      </StackPanel>
                      <CheckBox x:Name="TrainerAdmin" Grid.Column="1" Style="{StaticResource Toggle}" VerticalAlignment="Center"/>
                    </Grid>
                    <TextBlock Text="Enjektörün komut satırı (isteğe bağlı)" FontWeight="SemiBold" Margin="0,10,0,4"/>
                    <TextBox x:Name="TrainerArgs"/>
                    <TextBlock Style="{StaticResource Dim}" Margin="0,4,0,0" Text="Boşsa enjektör yalnızca açılır (kendi DLL'ini kendisi yükleyen ya da pencereden seçtiren enjektörler). Komut satırı alıyorsa örnek: --process {process} --dll {dll}. {dll} seçtiğin DLL'in yolu, {pid} oyunun işlem numarası, {process} GTA6.exe."/>
                    <TextBlock x:Name="TrainerNote" Style="{StaticResource Dim}" Margin="0,10,0,0" Foreground="#FFB547"/>
                  </StackPanel>
                </Border>
              </StackPanel>
            </Grid>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <!-- ============ 5. KONSOL ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 0.8 1 L 15.2 1 L 15.2 15 L 0.8 15 Z M 3.5 5 L 6.5 8 L 3.5 11 M 8.5 11 L 12.5 11" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" StrokeStartLineCap="Round" StrokeEndLineCap="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Konsol" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <Grid Margin="40,32,40,22">
          <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
          <StackPanel>
            <TextBlock Style="{StaticResource PageTitle}" Text="Konsol"/>
            <TextBlock x:Name="PkgText" Style="{StaticResource Dim}" Margin="0,6,0,18" TextTrimming="CharacterEllipsis"/>
          </StackPanel>
          <Border Grid.Row="1" Style="{StaticResource Card}">
            <Grid>
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="20"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
              <StackPanel>
                <TextBlock Text="OYNAMA SÜRESİ" Style="{StaticResource Sec}" Margin="0,0,0,8"/>
                <Grid x:Name="PlayGrid">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="108"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                </Grid>
                <TextBlock x:Name="PlaytimeNote" Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap"/>
              </StackPanel>
              <StackPanel Grid.Column="2" VerticalAlignment="Top" Width="260">
                <Button x:Name="BtnLogs" Content="Logları topla" Style="{StaticResource PinkBtn}" HorizontalAlignment="Stretch"/>
                <Button x:Name="BtnLogDir" Content="Log klasörünü aç" Style="{StaticResource CyanBtn}" HorizontalAlignment="Stretch" Margin="0,8,0,0"/>
                <TextBlock Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap" Text="Logları topla: son oyunun logu, ayarlar ve sistem raporu masaüstüne tek bir zip olur; sorun olunca onu gönder. Kayıtlar (save) girmez."/>
              </StackPanel>
            </Grid>
          </Border>
          <Grid Grid.Row="2">
            <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
            <Grid Margin="0,4,0,8">
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
              <TextBlock Text="SON OYUNUN LOGU (logs\play.log, son satırlar)" Style="{StaticResource Sec}" Margin="2,0,0,0" VerticalAlignment="Center"/>
              <Button x:Name="BtnLogRefresh" Grid.Column="1" Content="Yenile" Style="{StaticResource CyanBtn}" Padding="14,6"/>
            </Grid>
            <TextBox x:Name="LogView" Grid.Row="1" Style="{StaticResource LogBox}" MinHeight="160"/>
          </Grid>
        </Grid>
      </TabItem>

      <!-- ============ 6. SURUMLER ============ -->
      <TabItem>
        <TabItem.Header>
          <Grid>
            <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 8 1 L 8 11 M 4 7 L 8 11 L 12 7 M 1 14 L 15 14" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.6" StrokeLineJoin="Round" StrokeStartLineCap="Round" StrokeEndLineCap="Round" VerticalAlignment="Center"/>
            <TextBlock Grid.Column="1" Text="Sürümler" Margin="14,0,0,0" VerticalAlignment="Center"/>
            <Border x:Name="VerBadgeBox" Grid.Column="2" Background="#FF2D87" CornerRadius="9" MinWidth="18" Height="18" Padding="5,0" Margin="16,0,0,0" VerticalAlignment="Center" Visibility="Collapsed">
              <TextBlock Text="1" FontSize="11" FontWeight="Bold" Foreground="White" HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
          </Grid>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Sürümler"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" TextWrapping="Wrap" Text="PANDİK'in GitHub sürümleri (github.com/WERFESR/PANDIK-WERFESR-SHADDER). Yeni sürüm çıkınca launcher açılışta haber verir; tek tıkla güncellenir. İstediğin sürüme de geçebilirsin. Ayarların (options.ini), tuşların (bin\bindings.ini), kayıtların, logların, önbellek ve modlar korunur; değişen dosyaların yedeği paketteki guncelleme klasörüne alınır. Launcher eski bir sürüme geçince bu sayfa olmayabilir: geri dönmek için paketteki SURUM-DEGISTIR.cmd'yi aç."/>
            <Border Style="{StaticResource Card}">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                <StackPanel>
                  <TextBlock Text="KURULU SÜRÜM" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                  <TextBlock x:Name="VerInstalled" FontSize="20" FontWeight="Bold" Foreground="White"/>
                  <TextBlock x:Name="VerStatus" Style="{StaticResource Dim}" Margin="0,6,0,0" TextWrapping="Wrap"/>
                </StackPanel>
                <StackPanel Grid.Column="1" Orientation="Horizontal" VerticalAlignment="Center">
                  <Button x:Name="BtnVerUpdate" Content="Güncelle" Style="{StaticResource PinkBtn}" Margin="0,0,8,0"/>
                  <Button x:Name="BtnVerCheck" Content="Yenile" Style="{StaticResource CyanBtn}"/>
                </StackPanel>
              </Grid>
            </Border>
            <TextBlock Text="TÜM SÜRÜMLER" Style="{StaticResource Sec}" Margin="2,10,0,8"/>
            <StackPanel x:Name="VerList"/>
          </StackPanel>
        </ScrollViewer>
      </TabItem>

      <!-- ============ 7. BASARIMLAR ============ -->
      <TabItem>
        <TabItem.Header>
          <StackPanel Orientation="Horizontal">
            <Path Width="16" Height="16" Stretch="Uniform" Data="M 4 1 L 12 1 L 12 6 C 12 8.5 10 10 8 10 C 6 10 4 8.5 4 6 Z M 4 3 L 1 3 L 1 5 C 1 6.5 2.5 7 4 7 M 12 3 L 15 3 L 15 5 C 15 6.5 13.5 7 12 7 M 8 10 L 8 13 M 5 15 L 11 15" Stroke="{Binding Path=(TextElement.Foreground), RelativeSource={RelativeSource Self}}" StrokeThickness="1.5" StrokeLineJoin="Round" VerticalAlignment="Center"/>
            <TextBlock Text="Başarımlar" Margin="14,0,0,0" VerticalAlignment="Center"/>
          </StackPanel>
        </TabItem.Header>
        <ScrollViewer VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Disabled">
          <StackPanel Margin="40,32,40,28">
            <TextBlock Style="{StaticResource PageTitle}" Text="Başarımlar"/>
            <TextBlock Style="{StaticResource Dim}" Margin="0,6,0,22" TextWrapping="Wrap" Text="GTA VI'ın 55 kupası (PlayStation listesi). Oyun bir başarım kazandığında bunu Xbox'a bildirmek için gönderdiği kaydı motor yakalar ve buraya yazar (Paket ayarları > 'Başarımları kaydet' açık olmalı). Oyun açılırken kayıttaki ilerlemeyi de gönderir: kısmen ilerlemiş kupaların yüzdesi turuncu görünür."/>
            <Border Style="{StaticResource Card}">
              <StackPanel>
                <TextBlock Text="DURUM" Style="{StaticResource Sec}" Margin="0,0,0,6"/>
                <TextBlock x:Name="TrophySummary" FontSize="18" FontWeight="Bold" Foreground="White" TextWrapping="Wrap"/>
                <TextBlock x:Name="TrophyRaw" Style="{StaticResource Dim}" Margin="0,8,0,0" TextWrapping="Wrap"/>
              </StackPanel>
            </Border>
            <TextBlock Text="KUPALAR" Style="{StaticResource Sec}" Margin="2,10,0,8"/>
            <StackPanel x:Name="TrophyList"/>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
@MODS@
    </TabControl>

    <!-- Alt serit (vodka gibi): durum, FPS, kaydet, OYNA -->
    <Border Grid.Row="1" Background="#0C0C0E" BorderBrush="#1E1E22" BorderThickness="0,1,0,0" Padding="26,12,22,12">
      <Grid>
        <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <Ellipse x:Name="StatusDot" Width="8" Height="8" Fill="#3DDC84" VerticalAlignment="Center" Margin="0,0,12,0"/>
        <StackPanel Grid.Column="1" VerticalAlignment="Center" Margin="0,0,16,0">
          <TextBlock x:Name="StatusText" FontSize="13.5" FontWeight="SemiBold" Text="Hazır." TextTrimming="CharacterEllipsis"/>
          <TextBlock x:Name="FootText" FontSize="11" Foreground="#71717A" Margin="0,2,0,0" Text="made by WERFESR" TextTrimming="CharacterEllipsis"/>
        </StackPanel>
        <StackPanel Grid.Column="2" Orientation="Horizontal" VerticalAlignment="Center">
          <TextBlock x:Name="DirtyText" VerticalAlignment="Center" Margin="0,0,14,0" Foreground="#FFB547" FontWeight="SemiBold"/>
          <Border x:Name="FpsBarPill" CornerRadius="9" Padding="10,4" BorderThickness="1" BorderBrush="#2C2C32" Background="#141417" Margin="0,0,10,0" VerticalAlignment="Center">
            <TextBlock x:Name="FpsBar" FontSize="12.5" FontWeight="SemiBold" Foreground="#F2F2F3"/>
          </Border>
          <Border x:Name="GamePill" CornerRadius="9" Padding="10,4" BorderThickness="1" BorderBrush="#3DDC84" Background="#143DDC84" Margin="0,0,16,0" VerticalAlignment="Center">
            <TextBlock x:Name="GamePillText" Text="Oyun kapalı" FontWeight="SemiBold" FontSize="12.5" Foreground="#3DDC84"/>
          </Border>
        </StackPanel>
        <Button x:Name="BtnRevert" Grid.Column="3" Content="Geri al" Style="{StaticResource CyanBtn}" Margin="0,0,8,0" VerticalAlignment="Center"/>
        <Button x:Name="BtnSave" Grid.Column="4" Content="Kaydet" Style="{StaticResource CyanBtn}" Margin="0,0,12,0" VerticalAlignment="Center"/>
        <Button x:Name="BtnPlay" Grid.Column="5" Style="{StaticResource PlayBtn}" VerticalAlignment="Center">
          <StackPanel Orientation="Horizontal">
            <Path Data="M 0 0 L 9 5.5 L 0 11 Z" Fill="White" VerticalAlignment="Center" Margin="0,0,10,0"/>
            <TextBlock x:Name="BtnPlayText" Text="Oyna" Foreground="White"/>
          </StackPanel>
        </Button>
      </Grid>
    </Border>
  </Grid>
</Window>
'@

# ---- Ayar sayfalari ve hazir seviyeler (bin\grafik.ps1) -------------------------------------------------------
. (Join-Path $PSScriptRoot 'grafik.ps1')
. (Join-Path $PSScriptRoot 'shader.ps1')

# ---- Satir sablonlari ---------------------------------------------------------------------------------------
$script:KbRowXaml = @'
<Border @NS@ Style="{DynamicResource RowCard}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="6"/><ColumnDefinition Width="*"/><ColumnDefinition Width="250"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <Rectangle x:Name="Bar" Width="4" RadiusX="2" RadiusY="2" Fill="Transparent" HorizontalAlignment="Left" Margin="0,2,0,2"/>
    <StackPanel Grid.Column="1" Margin="14,0,16,0" VerticalAlignment="Center">
      <TextBlock x:Name="Nm" FontSize="15" FontWeight="Bold" Foreground="#FF8A3D" TextWrapping="Wrap"/>
      <TextBlock x:Name="Abt" Margin="0,3,0,0" TextWrapping="Wrap" FontSize="12.5" Foreground="#A1A1AA"/>
      <TextBlock x:Name="Ky" Margin="0,3,0,0" FontSize="10.5" Foreground="#71717A"/>
    </StackPanel>
    <WrapPanel x:Name="Pills" Grid.Column="2" VerticalAlignment="Center"/>
    <StackPanel Grid.Column="3" Orientation="Horizontal" Margin="12,0,0,0" VerticalAlignment="Center">
      <Button x:Name="BAta" Content="Ata" Style="{DynamicResource PinkBtn}" Padding="16,6" MinWidth="58" Margin="0,0,6,0" ToolTip="Mevcut tuşların yerine yeni tuş ata"/>
      <Button x:Name="BEkle" Content="+ Ekle" Style="{DynamicResource CyanBtn}" Padding="12,6" Margin="0,0,6,0" ToolTip="Mevcut tuşlara bir tuş daha ekle"/>
      <Button x:Name="BTemiz" Content="Temizle" Style="{DynamicResource CyanBtn}" Padding="12,6" Margin="0,0,6,0" ToolTip="Bu kontrolün tuşlarını boşalt (oyuna none yazılır)"/>
      <Button x:Name="BVars" Content="Varsayılan" Style="{DynamicResource CyanBtn}" Padding="12,6" ToolTip="Bu kontrolü varsayılan tuşuna döndür"/>
    </StackPanel>
  </Grid>
</Border>
'@

function New-Tooltip([string]$Text) {
    $tb = New-Object Windows.Controls.TextBlock
    $tb.Text = $Text; $tb.TextWrapping = 'Wrap'; $tb.MaxWidth = 420; $tb.FontSize = 12.5
    $tt = New-Object Windows.Controls.ToolTip
    $tt.Content = $tb
    return $tt
}

# ---- Durum seridi ---------------------------------------------------------------------------------------------
function Set-Status([string]$Text, [string]$Kind = 'info') {
    $u = $script:UI
    $u.StatusText.Text = $Text
    $key = switch ($Kind) { 'ok' { 'Green' } 'warn' { 'Orange' } 'err' { 'Pink' } default { 'TextMain' } }
    $u.StatusText.Foreground = $script:Win.FindResource($(if ($key -eq 'TextMain') { 'TextMain' } else { $key }))
    if ($u.ContainsKey('StatusDot')) { $u.StatusDot.Fill = $script:Win.FindResource($(if ($key -eq 'TextMain') { 'Green' } else { $key })) }
}

function Invoke-Guard([scriptblock]$Block) {
    try { & $Block }
    catch {
        $msg = $_.Exception.Message
        Write-Log ("HATA: " + $msg + "`n" + $_.ScriptStackTrace)
        try { Set-Status ("Hata: " + $msg) 'err' } catch { }
    }
}

function Update-Dirty {
    $u = $script:UI
    $ch = Get-Changes
    if ($ch.Count -gt 0) {
        $u.DirtyText.Text = ("* {0} kaydedilmemiş değişiklik" -f $ch.Count)
        $u.BtnSave.IsEnabled = $true; $u.BtnRevert.IsEnabled = $true
    } else {
        $u.DirtyText.Text = ''
        $u.BtnSave.IsEnabled = $false; $u.BtnRevert.IsEnabled = $false
    }
    try { Update-FpsView } catch { Write-Log "fps tahmini: $($_.Exception.Message)" }
    try { Sync-RtCombo } catch { Write-Log "rt: $($_.Exception.Message)" }
}

# ---- F10 satirlari ---------------------------------------------------------------------------------------------
$script:F10Rows = @{}
# Başlatma ayarı (options.ini) olarak da duran satırlar; bkz. grafik.ps1, Get-F10Link.
$script:F10Links = @{
    frame_rate = @{ Opt = 'frame_rate'; Map = [ordered]@{ '20' = '20'; '30' = '30'; '40' = '40'; '60' = '60' }; Default = '60' }
    display_mode = @{ Opt = 'fullscreen'; Map = [ordered]@{ 'default' = '0'; 'borderless' = '1'; 'windowed' = '0' }; Wins = @('1'); Default = 'borderless' }
    ray_reconstruction = @{ Opt = 'ray_reconstruction'; Map = [ordered]@{ 'default' = '0'; 'off' = '0'; 'on' = '1' }; Wins = @('1'); Default = 'off' }
    neural_rendering = @{ Opt = 'neural_rendering'; Map = [ordered]@{ 'default' = '0'; 'off' = '0'; 'on' = '1' }; Wins = @('1'); Default = 'off' }
    neural_rendering_scale = @{ Opt = 'neural_rendering_scale'; Map = [ordered]@{ '100%' = '1'; '75%' = '0.75'; '50%' = '0.5'; '25%' = '0.25' }; Default = '50%' }
}
function Get-F10Items($Set) {
    $key = [string]$Set.key
    $items = New-Object System.Collections.ArrayList
    [void]$items.Add('default')
    foreach ($c in $Set.choices) {
        $cs = [string]$c
        if ($key -eq 'game_language' -and $cs -eq 'turkce' -and $script:TrState -eq 'none' -and [string]$script:St.F10Cur['game_language'] -cne 'turkce') { continue }
        [void]$items.Add($cs)
    }
    return $items
}

function Set-ComboItems($Cmb, $Values) {
    $Cmb.Items.Clear()
    foreach ($v in $Values) {
        $i = New-Object Windows.Controls.ComboBoxItem
        $i.Content = Get-ValueGloss ([string]$v); $i.Tag = [string]$v
        [void]$Cmb.Items.Add($i)
    }
}


# Bir denetimin kartini (en yakin Border) gizler.
function Hide-CardOf($El) {
    $p = $El.Parent
    while ($p -and -not ($p -is [Windows.Controls.Border])) { $p = $p.Parent }
    if ($p) { $p.Visibility = 'Collapsed' }
}

function Hide-DeadSettings {
    if ($script:CtlMode -ne 'bindings') { return }
    $u = $script:UI
    # Duzeltmeler karti (rt_sun_shadow_floor, range_allocator_fix, title_watchdog), F10 baslangic ayarlari
    # (menu_style.ini: motor okumuyor) ve hizli ayarlardaki 2 sn shader beklemesi.
    foreach ($n in 'OptSunFloor', 'Ms_perf_overlay', 'QcPipeWait') { if ($u.ContainsKey($n) -and $u[$n]) { Hide-CardOf $u[$n] } }
    # DirectStorage tampon boyutu: basligi, kutusu ve aciklamasi.
    if ($u.ContainsKey('OptDsStaging') -and $u.OptDsStaging) {
        $parent = $u.OptDsStaging.Parent
        $i = $parent.Children.IndexOf($u.OptDsStaging)
        foreach ($j in ($i - 1), $i, ($i + 1)) { if ($j -ge 0 -and $j -lt $parent.Children.Count) { $parent.Children[$j].Visibility = 'Collapsed' } }
    }
}

# ---- DLSS 5 ayarlari (calisma.ps1: $script:Dlss5Defs) ------------------------------------------------------------
$script:Dlss5Ctl = @{}
function Save-Dlss5([hashtable]$Values) {
    $u = $script:UI
    if (Get-GameRunning) { $u.Dlss5OptsNote.Text = 'Oyun açık: MFG Unlocker ayarı oyun açılırken okur ve kapanırken kendi ayarını yazabilir. Oyunu kapatıp tekrar değiştir.'; Update-Dlss5Opts; return }
    try { Set-Dlss5Settings $script:BinDir $Values; $u.Dlss5OptsNote.Text = ('Kaydedildi ({0:HH:mm:ss}). Oyunun bir sonraki açılışında geçerli.' -f (Get-Date)) }
    catch { $u.Dlss5OptsNote.Text = "Kaydedilemedi: $($_.Exception.Message)" }
    Update-Dlss5Opts
}

function Initialize-Dlss5Opts {
    $u = $script:UI
    if (-not $script:HasRuntimes -or -not $u.ContainsKey('Dlss5Opts')) { return }
    $panels = [ordered]@{}
    foreach ($d in $script:Dlss5Defs) {
        if (-not $panels.Contains($d.G)) {
            $ex = New-Object Windows.Controls.Expander
            $ex.Header = $d.G; $ex.Margin = '0,12,0,0'; $ex.Foreground = '#F2F2F3'; $ex.FontWeight = 'SemiBold'
            $ex.IsExpanded = ($d.G -in 'Temel', 'Görünüm')
            $sp = New-Object Windows.Controls.StackPanel; $sp.Margin = '8,4,0,0'
            $ex.Content = $sp
            [void]$u.Dlss5Opts.Children.Add($ex)
            $panels[$d.G] = $sp
        }
        $sp = $panels[$d.G]
        $key = [string]$d.K
        switch ($d.T) {
            'b' {
                $cb = New-Object Windows.Controls.CheckBox; $cb.Content = $d.L; $cb.Tag = $key; $cb.Margin = '0,10,0,0'; $cb.FontWeight = 'Normal'
                $cb.Add_Click({ param($snd, $ea) if ($script:Loading) { return }; Invoke-Guard { Save-Dlss5 @{ ([string]$snd.Tag) = [bool]$snd.IsChecked } } })
                [void]$sp.Children.Add($cb); $script:Dlss5Ctl[$key] = $cb
            }
            'e' {
                $t = New-Object Windows.Controls.TextBlock; $t.Text = $d.L; $t.Margin = '0,10,0,0'; $t.FontWeight = 'Normal'
                $cmb = New-Object Windows.Controls.ComboBox; $cmb.Tag = $key; $cmb.Width = 300; $cmb.HorizontalAlignment = 'Left'; $cmb.Margin = '0,4,0,0'; $cmb.FontWeight = 'Normal'
                foreach ($e in $d.E) { $p = $e.Split('|', 2); $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$cmb.Items.Add($i) }
                $cmb.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }; Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Save-Dlss5 @{ ([string]$snd.Tag) = [int]$sel.Tag } } } })
                [void]$sp.Children.Add($t); [void]$sp.Children.Add($cmb); $script:Dlss5Ctl[$key] = $cmb
            }
            default {
                $t = New-Object Windows.Controls.TextBlock; $t.Text = $d.L; $t.Margin = '0,10,0,0'; $t.FontWeight = 'Normal'
                $g = New-Object Windows.Controls.Grid; $g.Margin = '0,4,0,0'
                $c1 = New-Object Windows.Controls.ColumnDefinition; $c1.Width = '*'; $c2 = New-Object Windows.Controls.ColumnDefinition; $c2.Width = '70'
                $g.ColumnDefinitions.Add($c1); $g.ColumnDefinitions.Add($c2)
                $sl = New-Object Windows.Controls.Slider; $sl.Minimum = [double]$d.Min; $sl.Maximum = [double]$d.Max; $sl.Tag = $key; $sl.VerticalAlignment = 'Center'
                $sl.TickFrequency = $(if ($d.T -eq 'i') { 1 } else { [double]$d.Step }); $sl.IsSnapToTickEnabled = $true
                $val = New-Object Windows.Controls.TextBlock; $val.Margin = '10,0,0,0'; $val.VerticalAlignment = 'Center'; $val.FontWeight = 'Normal'
                [Windows.Controls.Grid]::SetColumn($val, 1)
                [void]$g.Children.Add($sl); [void]$g.Children.Add($val)
                $sl.Add_ValueChanged({ param($snd, $ea)
                    $v = $script:Dlss5Ctl[([string]$snd.Tag) + '#val']; if ($v) { $v.Text = ([double]$snd.Value).ToString('0.##', $script:Inv) } })
                $sl.Add_PreviewMouseUp({ param($snd, $ea) if ($script:Loading) { return }; Invoke-Guard { Save-Dlss5 @{ ([string]$snd.Tag) = [double]$snd.Value } } })
                $sl.Add_KeyUp({ param($snd, $ea) if ($script:Loading) { return }; Invoke-Guard { Save-Dlss5 @{ ([string]$snd.Tag) = [double]$snd.Value } } })
                [void]$sp.Children.Add($t); [void]$sp.Children.Add($g)
                $script:Dlss5Ctl[$key] = $sl; $script:Dlss5Ctl[$key + '#val'] = $val
            }
        }
        if ($d.A) { $a = New-Object Windows.Controls.TextBlock; $a.Text = $d.A; $a.TextWrapping = 'Wrap'; $a.Margin = '0,3,0,0'; $a.FontWeight = 'Normal'; $a.Style = $script:Win.FindResource('Dim'); [void]$sp.Children.Add($a) }
    }
    foreach ($pair in @(@('BtnD5Balanced', 'Dengeli'), @('BtnD5Subtle', 'Hafif'), @('BtnD5Strong', 'Güçlü'))) {
        $b = $u[$pair[0]]; $b.Tag = $pair[1]
        $b.Add_Click({ param($snd, $ea) Invoke-Guard { Save-Dlss5 (@{} + $script:Dlss5Looks[[string]$snd.Tag]) } })
    }
    $u.BtnD5Defaults.Add_Click({ param($snd, $ea) Invoke-Guard {
        $all = @{}; foreach ($d in $script:Dlss5Defs) { if ($d.K -ne 'dlss5') { $all[[string]$d.K] = $d.D } }
        Save-Dlss5 $all } })
    Update-Dlss5Opts
}

function Update-Dlss5Opts {
    if (-not $script:Dlss5Ctl.Count) { return }
    $v = Get-Dlss5Settings $script:BinDir
    $script:Loading = $true
    try {
        foreach ($d in $script:Dlss5Defs) {
            $c = $script:Dlss5Ctl[[string]$d.K]
            $x = $v[[string]$d.K]
            switch ($d.T) {
                'b' { $c.IsChecked = [bool]$x }
                'e' { [void](Select-ComboValue $c ([string][int]$x)) }
                default { $c.Value = [double]$x; $script:Dlss5Ctl[[string]$d.K + '#val'].Text = ([double]$x).ToString('0.##', $script:Inv) }
            }
        }
    } finally { $script:Loading = $false }
}

function Initialize-PerfOpts {
    $u = $script:UI
    foreach ($d in ($script:PerfOptDefs | Where-Object { -not (Test-DeadOnEngine $_.Key) })) {
        $cb = New-Object Windows.Controls.CheckBox
        $cb.Content = $d.Title; $cb.Tag = $d.Key; $cb.Margin = '0,10,0,0'
        $cb.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt ([string]$snd.Tag) $(if ($snd.IsChecked) { '1' } else { '0' }) } })
        $tb = New-Object Windows.Controls.TextBlock
        $tb.Text = $d.Text; $tb.TextWrapping = 'Wrap'; $tb.Margin = '34,4,0,0'
        $tb.Style = $script:Win.FindResource('Dim')
        [void]$u.PerfOpts.Children.Add($cb); [void]$u.PerfOpts.Children.Add($tb)
    }
    foreach ($p in @(@('default', 'Varsayılan (32 MB)'), @('64', '64 MB'), @('128', '128 MB'), @('256', '256 MB'))) {
        $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.OptDsStaging.Items.Add($i)
    }
    $u.OptDsStaging.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt 'dstorage_staging' ([string]$sel.Tag) } } })
    if ($script:St -and $script:St.OptCur) {
        $was = $script:Loading; $script:Loading = $true
        try { Sync-PerfOpts $script:St.OptCur } finally { $script:Loading = $was }
    }
}

function Sync-PerfOpts($o) {
    $u = $script:UI
    foreach ($cb in $u.PerfOpts.Children) {
        if ($cb -is [Windows.Controls.CheckBox]) { $cb.IsChecked = ($o[[string]$cb.Tag] -eq '1') }
    }
    [void](Select-ComboValue $u.OptDsStaging ([string]$o['dstorage_staging']))
}

function Select-ComboValue($Cmb, [string]$Value) {
    $Cmb.SelectedIndex = -1
    for ($i = 0; $i -lt $Cmb.Items.Count; $i++) {
        if ([string]$Cmb.Items[$i].Tag -ceq $Value) { $Cmb.SelectedIndex = $i; return $true }
    }
    return $false
}

# ---- Kontroller ---------------------------------------------------------------------------------------------------
$script:KbRows = @{}

function Set-KeyPills($Panel, [string]$Keys) {
    $Panel.Children.Clear()
    $list = Split-Keys $Keys
    if ($list.Count -eq 0) {
        $tb = New-Object Windows.Controls.TextBlock
        $tb.Text = 'boş'; $tb.FontStyle = 'Italic'; $tb.Foreground = $script:Win.FindResource('TextMuted'); $tb.Margin = '2,0,0,0'
        [void]$Panel.Children.Add($tb); return
    }
    foreach ($k in $list) {
        $b = New-Object Windows.Controls.Border
        $b.CornerRadius = New-Object Windows.CornerRadius 7
        $b.BorderThickness = New-Object Windows.Thickness 1.2
        $b.BorderBrush = $script:Win.FindResource('Cyan')
        $b.Background = (New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString('#22FF8A3D')))
        $b.Padding = New-Object Windows.Thickness 10, 3, 10, 3
        $b.Margin = New-Object Windows.Thickness 0, 2, 6, 2
        $tb = New-Object Windows.Controls.TextBlock
        $tb.Text = $k; $tb.FontWeight = 'SemiBold'; $tb.FontSize = 13; $tb.Foreground = $script:Win.FindResource('TextMain')
        $b.Child = $tb
        [void]$Panel.Children.Add($b)
    }
}

function Update-KbRow([string]$Name) {
    $r = $script:KbRows[$Name]
    if (-not $r) { return }
    $cur = [string]$script:St.KbCur[$Name]
    Set-KeyPills $r.Pills $cur
    $mod = ($cur -cne [string]$script:St.KbOrig[$Name])
    $r.Bar.Fill = if ($mod) { $script:Win.FindResource('Pink') } else { [Windows.Media.Brushes]::Transparent }
}

function Sync-Controls {
    foreach ($k in @($script:KbRows.Keys)) { Update-KbRow $k }
    $u = $script:UI; $c = $script:St.CsCur
    $script:Loading = $true
    try {
        $d = 1.0
        [void][double]::TryParse([string]$c['sensitivity'], [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d)
        $u.CtlSens.Value = [math]::Min(50, [math]::Max(1, [math]::Round($d * 10)))
        $u.CtlSensVal.Text = Format-CtlSens $d
        $u.CtlInvert.IsChecked = ([string]$c['invert_y'] -eq '1')
        $u.CtlWheel.IsChecked = ([string]$c['wheel_invert'] -eq '1')
        $u.CtlWheel.Visibility = if ($script:CtlMode -eq 'bindings') { 'Collapsed' } else { 'Visible' }
        $u.CtlKbDrive.IsChecked = ([string]$c['keyboard_driving'] -eq '1')
        [void](Select-ComboValue $u.CtlAuto ([string]$c['vehicle_auto_center']))
    } finally { $script:Loading = $false }
}

function Set-CtlSetting([string]$Key, [string]$Value) {
    if (-not (Test-CtlSetting $Key $Value)) { Set-Status "Geçersiz değer, yazılmayacak: $Key = $Value" 'err'; return }
    $script:St.CsCur[$Key] = $Value
    Update-Dirty
    Set-Status ("{0} -> {1} (Kaydet'e basınca yazılır)" -f $Key, $Value) 'info'
}

function Find-KeyOwner([string]$Key, [string]$ExceptName) {
    $o = @()
    foreach ($n in $script:St.KbCur.Keys) {
        if ($n -ceq $ExceptName) { continue }
        if ((Split-Keys ([string]$script:St.KbCur[$n])) -ccontains $Key) { $o += $n }
    }
    return $o
}

function Invoke-KeyAssign([string]$Name, [bool]$Append) {
    $ct = $script:ControlText[$Name]
    $label = if ($ct) { $ct.Label } else { $Name }
    $key = Read-KeyCapture $label $(if ($ct) { $ct.About } else { '' })
    if (-not $key) { Set-Status 'Tuş atama iptal edildi.' 'info'; return }
    $owners = Find-KeyOwner $key $Name
    if ($owners.Count -gt 0) {
        $r = Show-Dialog 'Aynı tuş başka yerde de var' ("'{0}' tuşu şu kontrol(ler)e de atanmış: {1}. Yine de {2} için atansın mı?" -f $key, (($owners | ForEach-Object { if ($script:ControlText[$_]) { $script:ControlText[$_].Label } else { $_ } }) -join ', '), $label) @() @('Evet, ata', 'Vazgeç')
        if ($r -ne 0) { Set-Status 'Tuş atama iptal edildi.' 'info'; return }
    }
    $cur = Split-Keys ([string]$script:St.KbCur[$Name])
    if ($Append) {
        if ($cur -ccontains $key) { Set-Status "$Name zaten '$key' tuşuna sahip." 'warn'; return }
        if ($cur.Count -ge 4) { Set-Status "$Name için en fazla 4 tuş eklenebilir." 'warn'; return }
        $new = Join-Keys ($cur + $key)
    } else { $new = $key }
    $script:St.KbCur[$Name] = $new
    Update-KbRow $Name; Update-Dirty
    Set-Status ("{0} -> {1} (Kaydet'e basınca yazılır)" -f $Name, $new) 'info'
}

function New-KbRow($K) {
    $name = [string]$K.key
    $row = New-Xaml ($script:KbRowXaml.Replace('@NS@', $script:NS))
    $ct = $script:ControlText[$name]
    $row.FindName('Nm').Text = $(if ($ct) { $ct.Label } else { [string]$K.label })
    $row.FindName('Abt').Text = $(if ($ct) { $ct.About } else { [string]$K.about })
    $row.FindName('Ky').Text = ('{0}   |   özgün ad: {1}   |   varsayılan: {2}' -f $name, [string]$K.label, [string]$K.default)
    foreach ($bn in 'BAta', 'BEkle', 'BTemiz', 'BVars') { $row.FindName($bn).Tag = $name }
    $row.FindName('BAta').Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-KeyAssign ([string]$snd.Tag) $false } })
    $row.FindName('BEkle').Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-KeyAssign ([string]$snd.Tag) $true } })
    $row.FindName('BTemiz').Add_Click({ param($snd, $ea) Invoke-Guard {
        $n = [string]$snd.Tag; $script:St.KbCur[$n] = ''; Update-KbRow $n; Update-Dirty
        Set-Status "$n tuşları temizlendi (Kaydet'e basınca yazılır)." 'info' } })
    $row.FindName('BVars').Add_Click({ param($snd, $ea) Invoke-Guard {
        $n = [string]$snd.Tag
        $def = $script:Schema.Keyboard | Where-Object { [string]$_.key -eq $n } | Select-Object -First 1
        $script:St.KbCur[$n] = Join-Keys (Split-Keys ([string]$def.default)); Update-KbRow $n; Update-Dirty
        Set-Status "$n varsayılana döndü (Kaydet'e basınca yazılır)." 'info' } })
    $script:KbRows[$name] = @{ Row = $row; Pills = $row.FindName('Pills'); Bar = $row.FindName('Bar') }
    return $row
}

function Initialize-ControlLists {
    $u = $script:UI
    $u.KbList.Children.Clear(); $script:KbRows = @{}
    foreach ($k in $script:Schema.Keyboard) { [void]$u.KbList.Children.Add((New-KbRow $k)) }
    $script:Loading = $true
    try {
        Set-ComboItems $u.CtlAuto @('0', 'auto', '1')
        $u.CtlAuto.Items[0].Content = 'off (kapalı)'; $u.CtlAuto.Items[1].Content = 'auto (otomatik)'; $u.CtlAuto.Items[2].Content = 'on (açık)'
    } finally { $script:Loading = $false }
    Sync-Controls
}

function Register-ControlEvents {
    $ui = $script:UI
    $ui.CtlResetAll.Add_Click({ param($snd, $ea) Invoke-Guard {
        $r = Show-Dialog 'Kontrolleri sıfırla' 'Bütün tuş atamaları ve fare/sürüş ayarları varsayılana dönecek. Kaydet''e basana kadar dosyaya yazılmaz.' @() @('Sıfırla', 'Vazgeç')
        if ($r -eq 0) { Reset-AllControls; Set-Status "Kontroller varsayılana alındı (Kaydet'e basınca yazılır)." 'info' } } })
    $ui.CtlSens.Add_ValueChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard {
            $v = [math]::Round($snd.Value) / 10.0
            $script:UI.CtlSensVal.Text = Format-CtlSens $v
            Set-CtlSetting 'sensitivity' (Format-CtlSens $v) } })
    $ui.CtlInvert.Add_Click({ param($snd, $ea) Invoke-Guard { Set-CtlSetting 'invert_y' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.CtlWheel.Add_Click({ param($snd, $ea) Invoke-Guard { Set-CtlSetting 'wheel_invert' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.CtlKbDrive.Add_Click({ param($snd, $ea) Invoke-Guard { Set-CtlSetting 'keyboard_driving' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.CtlAuto.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-CtlSetting 'vehicle_auto_center' ([string]$sel.Tag) } } })
}

function Reset-AllControls {
    foreach ($k in $script:Schema.Keyboard) { $script:St.KbCur[[string]$k.key] = Join-Keys (Split-Keys ([string]$k.default)) }
    foreach ($k in $script:CtlSetDefaults.Keys) { $script:St.CsCur[$k] = $script:CtlSetDefaults[$k] }
    Sync-Controls; Update-Dirty
}

# ---- Paket ayarlari -----------------------------------------------------------------------------------------------------
function Format-Sens([double]$v) { return $v.ToString('0.0000', $script:Inv) }

# Bu bilgisayarin IPv4 adresleri (host arkadasina bunu verir): Radmin VPN, ZeroTier, yerel ag. Bir kere okunur.
function Get-LocalAddresses {
    if ($null -ne $script:LocalAddresses) { return $script:LocalAddresses }
    $list = @()
    try {
        foreach ($n in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
            if ($n.OperationalStatus -ne 'Up' -or $n.NetworkInterfaceType -eq 'Loopback') { continue }
            $kind = if ($n.Description -match 'Radmin') { 'Radmin VPN' } elseif ($n.Description -match 'ZeroTier') { 'ZeroTier' } else { 'yerel ağ' }
            foreach ($a in $n.GetIPProperties().UnicastAddresses) {
                if ($a.Address.AddressFamily -ne 'InterNetwork') { continue }
                $ip = $a.Address.ToString()
                if ($ip.StartsWith('169.254.') -or $ip.StartsWith('127.')) { continue }
                $list += [pscustomobject]@{ Ip = $ip; Kind = $kind }
            }
        }
    } catch { }
    # Sanal agin adresi once.
    $script:LocalAddresses = @($list | Sort-Object @{ Expression = { $_.Kind -eq 'yerel ağ' } }, Ip)
    return $script:LocalAddresses
}

# coop: kartin altindaki not.
function Get-CoopNote($c) {
    switch ($c.Mode) {
        'host' {
            $ips = @(Get-LocalAddresses | ForEach-Object { "$($_.Ip) ($($_.Kind))" })
            $where = if ($ips.Count) { 'Arkadaşına vereceğin adres: ' + ($ips -join ', ') + '.' } else { 'Bu bilgisayarın adresi okunamadı.' }
            return "Sen host'sun: arkadaşın senin adresine ($($c.Port) portu) katılır. $where Windows güvenlik duvarı ilk seferde GTA6.exe için izin isteyebilir; 'İzin ver' de."
        }
        'join' { if ($c.Address) { return "$($c.Address):$($c.Port) adresindeki host'a katılırsın. Host oyunu açtıktan sonra sen aç." } return 'Host''un adresini yaz (örnek: Radmin VPN''deki 26.x.x.x adresi).' }
        'echo' { return 'Tek bilgisayarda deneme: kendini bir saniye geç, 3 metre yanında bir yaya olarak görürsün; araca binince aracın da çıkar.' }
        default { return 'Kapalı: co-op hiç çalışmaz.' }
    }
}

# button_prompts ile mouse_keyboard birlikte: secilen resimlerin neyi gosterecegi.
function Get-PromptsNote($o) {
    $mk = ($o['mouse_keyboard'] -eq '1')
    switch ([string]$o['button_prompts']) {
        'auto' {
            if ($mk) { return 'Otomatik: kol takılı değilse klavye tuşları (Kontroller sekmesindeki atamalarınla), DualSense/DS4 takılıysa PlayStation, başka kol takılıysa Xbox. Oyundaki F10 menüsünde seçim yaptıysan o geçerli.' }
            return 'Otomatik: mouse ve klavye kapalı, takılı kola göre PlayStation ya da Xbox. Oyundaki F10 menüsünde seçim yaptıysan o geçerli.'
        }
        'keys' {
            if ($mk) { return 'Klavye tuşları: Kontroller sekmesinde atadığın tuşlar gösterilir. Kol takılı olsa da tuş resmi çıkar.' }
            return 'Dikkat: mouse ve klavye kapalıyken klavye tuşu resimleri kolla oynarken yanlış yol gösterir. Mouse ve klavyeyi aç ya da Otomatik/Xbox/PlayStation seç.'
        }
        'live' { return 'Anlık değişim: en son hangi cihaza bastıysan tuş resimleri anında ona döner. Klavye/fare: klavye tuşları, PlayStation kolu: PlayStation, Xbox kolu: Xbox. F10 menüsündeki tuş resmi seçimini de geçersiz kılar.' }
        'xbox' { return 'Xbox: her zaman Xbox kol tuşları (A B X Y). Klavyeyle oynarken tuşlar resimdekiyle eşleşmez.' }
        'playstation' { return 'PlayStation: her zaman PlayStation kol tuşları (çarpı, daire, kare, üçgen). Klavyeyle oynarken tuşlar resimdekiyle eşleşmez.' }
    }
    return ''
}

function Sync-Options {
    $u = $script:UI; $o = $script:St.OptCur
    $script:Loading = $true
    try {
        $u.QcS.IsChecked = ($o['console'] -ne 'x'); $u.QcX.IsChecked = ($o['console'] -eq 'x')
        $u.QcAniso.IsChecked = ($o['anisotropy16'] -eq '1')
        $u.QcFgLat.IsChecked = ($o['fg_low_latency'] -eq '1')
        $u.QcPipeWait.IsChecked = ($o['short_pipeline_wait'] -eq '1')
        $u.QcRr.IsChecked = ((Get-F10Shown 'ray_reconstruction') -eq 'on')
        $u.Fr30.IsChecked = ($o['frame_rate'] -eq '30'); $u.Fr40.IsChecked = ($o['frame_rate'] -eq '40'); $u.Fr60.IsChecked = ($o['frame_rate'] -eq '60')
        $u.OptMK.IsChecked = ($o['mouse_keyboard'] -eq '1')
        $u.OptInv.IsChecked = ($o['mouse_invert_y'] -eq '1')
        $u.OptFull.IsChecked = ($o['fullscreen'] -eq '1')
        if ($u.OptPrompts.Items.Count -eq 0) {
            foreach ($p in @(@('auto', 'Otomatik'), @('live', 'Anlık değişim (son basılan cihaz)'), @('keys', 'Klavye tuşları'), @('xbox', 'Xbox'), @('playstation', 'PlayStation'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.OptPrompts.Items.Add($i)
            }
        }
        [void](Select-ComboValue $u.OptPrompts ([string]$o['button_prompts']))
        if ($u.OptMipBias.Items.Count -eq 0) {
            foreach ($p in @(@('off', 'Kapalı (oyunun kendi)'), @('auto', 'Net'), @('auto-soft', 'Hafif net'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.OptMipBias.Items.Add($i)
            }
        }
        [void](Select-ComboValue $u.OptMipBias ([string]$o['mip_bias']))
        if ($u.OptDlssPreset.Items.Count -eq 0) {
            foreach ($p in @(@('default', 'Varsayılan (kartına göre)'), @('K', 'K (RTX 20/30 için)'), @('M', 'M (en yeni)'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.OptDlssPreset.Items.Add($i)
            }
        }
        [void](Select-ComboValue $u.OptDlssPreset ([string]$o['dlss_preset']))
        if ($u.OptRecThreads.Items.Count -eq 0) {
            foreach ($p in @(@('default', ('Varsayılan ({0})' -f [Math]::Min(8, [Math]::Max(5, [int][Math]::Floor([Environment]::ProcessorCount / 2))))), @('auto', ('Otomatik ({0})' -f [Math]::Min(8, [Math]::Max(6, [int][Math]::Floor([Environment]::ProcessorCount / 2))))), @('5', '5 (asenkron hesaplama açık)'), @('6', '6'), @('7', '7'), @('8', '8'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.OptRecThreads.Items.Add($i)
            }
        }
        [void](Select-ComboValue $u.OptRecThreads ([string]$o['recording_threads']))
        $u.OptPromptsNote.Text = Get-PromptsNote $o
        $u.OptSunFloor.IsChecked = ($o['rt_sun_shadow_floor'] -ne '0')
        $u.OptRangeFix.IsChecked = ($o['range_allocator_fix'] -ne '0')
        $u.OptWatchdog.IsChecked = ($o['title_watchdog'] -eq '0')
        Sync-PerfOpts $o
        if ($script:UI.ShOpts.Children.Count) { Sync-ShOpts $o }
        if ($u.CoopMode.Items.Count -eq 0) {
            foreach ($p in @(@('off', 'Kapalı'), @('host', 'Host ol (arkadaşın sana katılır)'), @('join', 'Arkadaşa katıl'), @('echo', 'Echo testi (tek bilgisayar)'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.CoopMode.Items.Add($i)
            }
        }
        $c = Split-Coop ([string]$o['coop'])
        [void](Select-ComboValue $u.CoopMode $c.Mode)
        if (-not $u.CoopAddress.IsKeyboardFocused) { $u.CoopAddress.Text = $c.Address }
        if (-not $u.CoopPort.IsKeyboardFocused) { $u.CoopPort.Text = $c.Port }
        $u.CoopAddress.IsEnabled = ($c.Mode -eq 'join'); $u.CoopPort.IsEnabled = ($c.Mode -in 'host', 'join')
        $u.CoopNote.Text = Get-CoopNote $c
        foreach ($d in $script:MsDefs) {
            $c = $u['Ms_' + $d.Key]
            if ($c.Items.Count -eq 0) { foreach ($v in $d.Values) { $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $v[1]; $i.Tag = $v[0]; [void]$c.Items.Add($i) } }
            [void](Select-ComboValue $c ([string]$script:St.MsCur[$d.Key]))
        }
        $u.OptMenu.IsChecked = ($o['werfesr_menu'] -eq '1')
        $u.OptTr.IsChecked = ($o['tr_patch_update'] -eq '1')
        $isDef = ($o['mouse_sensitivity'] -ceq 'default')
        $u.SensDefault.IsChecked = $isDef
        $val = 0.0015
        if (-not $isDef) { $d = 0.0; if ([double]::TryParse([string]$o['mouse_sensitivity'], [Globalization.NumberStyles]::Float, $script:Inv, [ref]$d)) { $val = $d } }
        $u.SensSlider.Value = [math]::Min(50, [math]::Max(5, [math]::Round($val * 10000)))
        $u.SensSlider.IsEnabled = -not $isDef
        $u.SensVal.Text = if ($isDef) { 'default' } else { Format-Sens $val }
        $u.CacheText.Text = if ($o['cache_dir'] -ceq 'default') { 'default  (paketin yanındaki cache\ klasörü)' } else { [string]$o['cache_dir'] }
        if (-not $u.BudgetText.IsKeyboardFocused) { $u.BudgetText.Text = [string]$o['stream_budget'] }
        $u.BudgetText.BorderBrush = $script:Win.FindResource('FieldBorder')
        $u.BudgetMsg.Text = ''
        # Kutu geçerli değere döndü: yazılmış geçersiz değer kaydetmeyi artık engellemez.
        if (-not $u.BudgetText.IsKeyboardFocused) { $script:St.Invalid.Remove('stream_budget') }
    } finally { $script:Loading = $false }
}

function Set-OptNow([string]$Key, [string]$Value) {
    if (-not (Test-OptValue $Key $Value)) { throw "Geçersiz değer: $Key = $Value" }
    $ini = Read-IniFile $script:OptPath
    if ($ini.Exists) { Backup-Once $script:OptPath }
    [void](Set-IniValue $ini $Key $Value '')
    Write-IniFile $ini
    $script:St.OptCur[$Key] = $Value; $script:St.OptOrig[$Key] = $Value
    Update-LinkedRows
    Update-Dirty
}

function Set-Opt([string]$Key, [string]$Value) {
    if (-not (Test-OptValue $Key $Value)) { Set-Status "Geçersiz değer, yazılmayacak: $Key = $Value" 'err'; return }
    $script:St.OptCur[$Key] = $Value
    Update-LinkedRows
    Update-Dirty
    Set-Status ("{0} -> {1} (Kaydet'e basınca yazılır)" -f $Key, $Value) 'info'
}

# ---- Ana Sayfa / sistem gorunumu ----------------------------------------------------------------------------------------
function Add-InfoRow($Grid, [string]$Label, [string]$Value, [string]$ValueBrush = 'TextMain', [int]$LabelWidth = 0) {
    $r = $Grid.RowDefinitions.Count
    $rd = New-Object Windows.Controls.RowDefinition; $rd.Height = 'Auto'; [void]$Grid.RowDefinitions.Add($rd)
    $a = New-Object Windows.Controls.TextBlock
    $a.Text = $Label; $a.Foreground = $script:Win.FindResource('TextMuted'); $a.Margin = '0,4,10,4'; $a.VerticalAlignment = 'Top'; $a.FontSize = 12.5
    [Windows.Controls.Grid]::SetRow($a, $r); [Windows.Controls.Grid]::SetColumn($a, 0)
    $b = New-Object Windows.Controls.TextBlock
    $b.Text = $Value; $b.TextWrapping = 'Wrap'; $b.Margin = '0,4,0,4'; $b.Foreground = $script:Win.FindResource($ValueBrush); $b.FontWeight = 'SemiBold'; $b.FontSize = 13
    [Windows.Controls.Grid]::SetRow($b, $r); [Windows.Controls.Grid]::SetColumn($b, 1)
    [void]$Grid.Children.Add($a); [void]$Grid.Children.Add($b)
}

function Update-SummaryGrid {
    $g = $script:UI.SumGrid
    $g.Children.Clear(); $g.RowDefinitions.Clear()
    $sys = $script:Sys
    if (-not $sys) { Add-InfoRow $g 'Durum' 'Analiz ediliyor...' 'TextDim'; return }
    $mg = $sys.MainGpu
    if ($mg) { Add-InfoRow $g 'Ekran kartı' ("{0}  ({1} VRAM)" -f $mg.Name, (Format-GB $mg.VramBytes)) } else { Add-InfoRow $g 'Ekran kartı' 'bulunamadı' 'Orange' }
    if ($sys.Cpu) { Add-InfoRow $g 'İşlemci' ("{0}  ({1} çekirdek / {2} iş parçacığı)" -f $sys.Cpu.Name, $sys.Cpu.Cores, $sys.Cpu.Threads) }
    if ($sys.Ram) { Add-InfoRow $g 'RAM' ("{0:N1} GB  (boş {1:N1} GB)" -f $sys.Ram.TotalGB, $sys.Ram.FreeGB) }
    $gd = $sys.GameDrive
    $brush = if ($gd -and $gd.Kind -eq 'HDD') { 'Orange' } else { 'TextMain' }
    Add-InfoRow $g 'Oyun diski' $(if ($gd) { Get-DriveText $gd } else { 'game-dir.txt yok' }) $brush
    $cd = $sys.CacheDrive
    $brush = if ($cd -and $cd.Kind -eq 'HDD') { 'Orange' } else { 'TextMain' }
    Add-InfoRow $g 'Cache diski' (Get-DriveText $cd) $brush
}

function Update-TrView {
    $u = $script:UI
    $script:TrState = Get-TrState
    $pill = $u.TrPill; $txt = $u.TrPillText
    switch ($script:TrState) {
        'on' { $txt.Text = 'Kurulu ve açık'; $pill.BorderBrush = $script:Win.FindResource('Green'); $txt.Foreground = $script:Win.FindResource('Green')
            $u.TrNote.Text = 'bin\winmm.dll yerinde: oyunda F10 > Dil içinde Türkçe seçilebilir.' }
        'off' { $txt.Text = 'Kurulu ama kapalı'; $pill.BorderBrush = $script:Win.FindResource('Orange'); $txt.Foreground = $script:Win.FindResource('Orange')
            $u.TrNote.Text = 'bin\winmm.dll.kapali: oyun başka bir dille açılınca yama kendini kapatır, Türkçe seçince açılır.' }
        default { $txt.Text = 'Kurulu değil'; $pill.BorderBrush = $script:Win.FindResource('TextMuted'); $txt.Foreground = $script:Win.FindResource('TextDim')
            $u.TrNote.Text = '"Yamayı kur" demek, yamanın oyunun bir sonraki açılışında turkceoyna.com''dan indirilip kurulmasını ister. Kurulana kadar Türkçe dil seçeneği çıkmaz.' }
    }
    if ($script:F10Rows.ContainsKey('game_language')) { Update-F10Row 'game_language' }
}

function Update-GameState {
    $u = $script:UI
    $run = $false
    try { $run = Get-GameRunning } catch { }
    $script:GameRunning = $run
    if ($run) {
        $u.GamePillText.Text = 'Oyun açık'; $u.GamePillText.Foreground = $script:Win.FindResource('Pink')
        $u.GamePill.BorderBrush = $script:Win.FindResource('Pink'); $u.GamePill.Background = (New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString('#33FF6B1A')))
        $u.PlayNote.Text = 'Oyun şu an açık. Yaptığın ayar değişiklikleri oyunun bir sonraki açılışında geçerli olur ("Hemen etkili" olanlar için oyundaki F10 menüsünü kullan). İkinci kez başlatılamaz.'
        $u.PlayNote.Foreground = $script:Win.FindResource('Orange')
        $u.BtnPlay.IsEnabled = $false; $u.BtnPlayText.Text = 'Oyun açık'
    } else {
        $u.GamePillText.Text = 'Oyun kapalı'; $u.GamePillText.Foreground = $script:Win.FindResource('Green')
        $u.GamePill.BorderBrush = $script:Win.FindResource('Green'); $u.GamePill.Background = (New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString('#223DDC84')))
        $u.PlayNote.Text = 'İlk açılış uzun sürer: oyunun shader''ları bu bilgisayar için hazırlanır. Sonraki açılışlar hızlıdır.'
        $u.PlayNote.Foreground = $script:Win.FindResource('TextDim')
        $u.BtnPlay.IsEnabled = $true; $u.BtnPlayText.Text = 'Oyna'
    }
    $tr = Get-TrState
    if ($tr -ne $script:TrState) { Update-TrView }
}

function Update-Presets {
    $u = $script:UI
    $traits = Get-GpuTraits $script:Sys
    $script:Presets = Get-Presets $traits $script:Sys
    $script:Rec = Get-Recommendation $script:Sys $traits
    $u.PresetPanel.Children.Clear()
    foreach ($p in $script:Presets) {
        $isRec = ($p.Id -eq $script:Rec.Id)
        $xaml = @'
<StackPanel @NS@>
  <Grid>
    <TextBlock x:Name="T" FontSize="17" FontWeight="Bold" Foreground="White"/>
    <Border x:Name="Badge" HorizontalAlignment="Right" VerticalAlignment="Top" CornerRadius="8" Background="#FF6B1A" Padding="8,2" Visibility="Collapsed">
      <TextBlock Text="ÖNERİLEN" FontSize="10" FontWeight="Bold" Foreground="White"/>
    </Border>
  </Grid>
  <TextBlock x:Name="D" TextWrapping="Wrap" FontSize="12.5" Foreground="#A1A1AA" Margin="0,8,0,0"/>
</StackPanel>
'@
        $content = New-Xaml $xaml.Replace('@NS@', $script:NS)
        $content.FindName('T').Text = $p.Title
        $content.FindName('D').Text = $p.Desc
        if ($isRec) { $content.FindName('Badge').Visibility = 'Visible' }
        $b = New-Object Windows.Controls.Button
        $b.Style = $script:Win.FindResource('PresetBtn'); $b.Content = $content; $b.Tag = $p.Id
        $b.Margin = New-Object Windows.Thickness 0, 0, 14, 14
        $b.ToolTip = New-Tooltip ("{0}`n{1}" -f $p.Title, $p.Desc)
        $b.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-PresetFlow ([string]$snd.Tag) } })
        [void]$u.PresetPanel.Children.Add($b)
    }
    $recP = $script:Presets | Where-Object { $_.Id -eq $script:Rec.Id } | Select-Object -First 1
    $u.RecTitle.Text = $recP.Title
    $why = @()
    foreach ($r in $script:Rec.Reasons) { $why += "- $r" }
    foreach ($r in $script:Rec.Notes) { $why += "- $r" }
    $u.RecWhy.Text = ($why -join "`n")
    $u.BtnRecApply.Tag = $recP.Id
}

function Update-SystemView {
    $u = $script:UI; $sys = $script:Sys
    $pnl = $u.SysPanel
    $pnl.Children.Clear()
    if (-not $sys) { $u.SysStatus.Text = 'Analiz ediliyor...'; return }
    $u.SysStatus.Text = ('Analiz tamam ({0:HH:mm:ss}). Oyun klasörü: {1}' -f $script:SysTime, $(if ($sys.GameDir) { $sys.GameDir } else { 'game-dir.txt yok' }))
    function Add-Card([string]$Title) {
        $card = New-Object Windows.Controls.Border; $card.Style = $script:Win.FindResource('Card')
        $sp = New-Object Windows.Controls.StackPanel
        $h = New-Object Windows.Controls.TextBlock; $h.Text = $Title; $h.Style = $script:Win.FindResource('H1')
        [void]$sp.Children.Add($h)
        $g = New-Object Windows.Controls.Grid
        $c1 = New-Object Windows.Controls.ColumnDefinition; $c1.Width = New-Object Windows.GridLength 190
        $c2 = New-Object Windows.Controls.ColumnDefinition; $c2.Width = New-Object Windows.GridLength 1, 'Star'
        [void]$g.ColumnDefinitions.Add($c1); [void]$g.ColumnDefinitions.Add($c2)
        [void]$sp.Children.Add($g); $card.Child = $sp
        [void]$pnl.Children.Add($card)
        return $g
    }
    # Ekran karti
    foreach ($gpu in $sys.Gpus) {
        $isMain = $sys.MainGpu -and ($gpu.Name -eq $sys.MainGpu.Name)
        $g = Add-Card ($(if ($isMain) { 'EKRAN KARTI (oyunun kullanacağı)' } else { 'EKRAN KARTI' }))
        Add-InfoRow $g 'Ad' $gpu.Name
        Add-InfoRow $g 'Üretici' $gpu.Vendor
        Add-InfoRow $g 'Video belleği (VRAM)' ("{0}   [{1}]" -f (Format-GB $gpu.VramBytes), $(if ($gpu.VramSource) { $gpu.VramSource } else { 'bilinmiyor' }))
        Add-InfoRow $g 'Sürücü sürümü' $gpu.Driver
        if ($gpu.Mode -and $gpu.Mode -notmatch '^x') { Add-InfoRow $g 'Geçerli görüntü modu' $gpu.Mode }
    }
    if ($sys.Smi.Count -gt 0) {
        $g = Add-Card 'NVIDIA-SMI'
        foreach ($s in $sys.Smi) {
            Add-InfoRow $g 'Ad' $s.Name
            Add-InfoRow $g 'Bellek (toplam / kullanılan)' ("{0} MB / {1} MB" -f $s.MemTotalMB, $s.MemUsedMB)
            Add-InfoRow $g 'Sürücü' $s.Driver
            if ($s.TempC) { Add-InfoRow $g 'Sıcaklık' ("{0} C" -f $s.TempC) }
            if ($s.PowerW) { Add-InfoRow $g 'Güç sınırı' ("{0} W" -f $s.PowerW) }
        }
    } else {
        $g = Add-Card 'NVIDIA-SMI'
        Add-InfoRow $g 'Durum' 'nvidia-smi bulunamadı (NVIDIA sürücüsü yoksa ya da AMD kartsa normal).' 'TextDim'
    }
    $g = Add-Card 'İŞLEMCİ'
    if ($sys.Cpu) {
        Add-InfoRow $g 'Ad' $sys.Cpu.Name
        Add-InfoRow $g 'Çekirdek / iş parçacığı' ("{0} / {1}" -f $sys.Cpu.Cores, $sys.Cpu.Threads)
        Add-InfoRow $g 'En yüksek saat' ("{0:N2} GHz" -f ($sys.Cpu.MaxMHz / 1000))
    }
    $g = Add-Card 'BELLEK VE SAYFA DOSYASI'
    if ($sys.Ram) {
        Add-InfoRow $g 'RAM toplam' ("{0:N1} GB" -f $sys.Ram.TotalGB)
        Add-InfoRow $g 'RAM boş' ("{0:N1} GB" -f $sys.Ram.FreeGB)
        Add-InfoRow $g 'Sanal bellek (toplam / boş)' ("{0:N1} GB / {1:N1} GB" -f $sys.Ram.VirtTotalGB, $sys.Ram.VirtFreeGB)
    }
    if ($sys.PageFiles.Count -eq 0) { Add-InfoRow $g 'Sayfa dosyası' 'yok' 'Orange' }
    foreach ($p in $sys.PageFiles) {
        Add-InfoRow $g 'Sayfa dosyası' ("{0}  -  ayrılan {1:N0} MB, kullanılan {2:N0} MB (en çok {3:N0} MB)" -f $p.Name, $p.AllocMB, $p.UsedMB, $p.PeakMB)
    }
    Add-InfoRow $g 'Yönetim' $(if ($sys.PageAuto) { 'Windows otomatik yönetiyor' } else { 'elle ayarlı' })
    $g = Add-Card 'DİSKLER'
    Add-InfoRow $g 'Oyun klasörü' $(if ($sys.GameDir) { $sys.GameDir } else { 'game-dir.txt yok' })
    $gd = $sys.GameDrive
    Add-InfoRow $g 'Oyun diski' (Get-DriveText $gd) $(if ($gd -and $gd.Kind -eq 'HDD') { 'Orange' } else { 'TextMain' })
    if ($gd -and $gd.Detail) { Add-InfoRow $g 'Disk modeli' $gd.Detail }
    Add-InfoRow $g 'Cache klasörü' $sys.CacheDir
    $cd = $sys.CacheDrive
    Add-InfoRow $g 'Cache diski' (Get-DriveText $cd) $(if ($cd -and $cd.Kind -eq 'HDD') { 'Orange' } else { 'TextMain' })
    if ($cd -and $cd.Detail) { Add-InfoRow $g 'Cache disk modeli' $cd.Detail }
    $g = Add-Card 'WINDOWS'
    Add-InfoRow $g 'Sürüm' $sys.Os
    # Oneri
    if ($script:Rec) {
        $g = Add-Card 'ANALİZ SONUCU'
        $recP = $script:Presets | Where-Object { $_.Id -eq $script:Rec.Id } | Select-Object -First 1
        Add-InfoRow $g 'Önerilen hazır ayar' $recP.Title 'Pink'
        $i = 1
        foreach ($r in $script:Rec.Reasons) { Add-InfoRow $g ("Neden $i") $r; $i++ }
        foreach ($r in $script:Rec.Notes) { Add-InfoRow $g 'Not' $r 'TextDim' }
    }
}

function Set-SystemResult($Sys) {
    $script:Sys = $Sys
    $script:SysTime = Get-Date
    Update-SummaryGrid
    Update-Presets
    Update-SystemView
    Update-GameCheckView
    Update-FpsView
    Update-HealthView
    Update-PlayFooter
}

function Start-Analysis {
    if ($script:AnaBusy) { return }
    $script:AnaBusy = $true
    $script:UI.SysStatus.Text = 'Analiz ediliyor... (birkaç saniye sürebilir)'
    $fn = 'function Get-SystemInfo {' + ${function:Get-SystemInfo}.ToString() + "}`nfunction Test-GameFiles {" + ${function:Test-GameFiles}.ToString() + '}'
    $ps = [powershell]::Create()
    [void]$ps.AddScript($fn + "`nGet-SystemInfo -Root `$args[0] -CacheDir `$args[1]").AddArgument($script:Root).AddArgument([string]$script:St.OptCur['cache_dir'])
    $script:AnaPS = $ps
    $script:AnaAsync = $ps.BeginInvoke()
    $t = New-Object Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromMilliseconds(400)
    $t.Add_Tick({
        if ($script:AnaAsync.IsCompleted) {
            $script:AnaTimer.Stop()
            $res = $null
            try { $r = $script:AnaPS.EndInvoke($script:AnaAsync); $res = $r | Select-Object -Last 1 } catch { Write-Log ("analiz hatasi: " + $_.Exception.Message) }
            try { $script:AnaPS.Dispose() } catch { }
            $script:AnaBusy = $false
            Invoke-Guard {
                Set-SystemResult $res
                $auto = Set-FirstRunAuto
                if ($auto) { Sync-F10Rows; Sync-Options; $auto = Save-All }
                $nb = if ($res -and $res.GameCheck) { @($res.GameCheck.Broken).Count } else { 0 }
                if ($nb -gt 0) { Set-Status ("Oyun klasöründe {0} kırık bağlantı var: Ana Sayfa > Oyun dosyaları." -f $nb) 'err' }
                elseif ($auto) { Set-Status 'Bilgisayarın incelendi, sana en uygun ayarlar kendiliğinden yapıldı. Dilediğini değiştirebilirsin.' 'ok' }
                else { Set-Status 'Sistem analizi tamam.' 'info' }
            }
        }
    })
    $script:AnaTimer = $t
    $t.Start()
}

# ---- Hazir ayar akisi --------------------------------------------------------------------------------------------------
function Get-PresetPlan([string]$Id) {
    $p = $script:Presets | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
    $res = Resolve-Preset $p $script:Schema $script:St.F10Cur $script:St.OptCur
    return @{ Preset = $p; Result = $res }
}

function Get-ShortAbout($Change) {
    if ($Change.Kind -eq 'opt') {
        switch ([string]$Change.Key) {
            'mip_bias' { return 'Büyütülen görüntüde dokular bir kademe net seçilir.' }
            'anisotropy16' { return 'Eğik açıdan görülen yol ve zemin dokuları netleşir (program v1.3.1 ve sonrası).' }
            'fg_low_latency' { return 'DLSS kare üretimi açıkken 2 tampon: gecikme düşer. FSR ve XeSS''te etkisi yok.' }
            'ray_reconstruction' { return 'Ray tracing gölge ve yansımalarını DLSS temizler; ekran kartını yorar (program v1.3.1 ve sonrası).' }
            'frame_rate' { return 'Oyunun hedeflediği saniyedeki kare sayısı (paket ayarı, F10 değerinin önüne geçer).' }
            default { return '' }
        }
    }
    $set = $script:Schema.ByKey[[string]$Change.Key]
    if (-not $set) { return '' }
    $s = [string](Get-SettingText $set).About
    $i = $s.IndexOf('. ')
    if ($i -gt 0) { $s = $s.Substring(0, $i + 1) }
    return $s
}

# Bir değişikliğin değeri, ekranda yazdığı adla.
function Get-ChangeValue($Change, [string]$Value) {
    if ($Change.Kind -eq 'opt') { return $Value }
    return (Get-ValueName $script:Schema.ByKey[[string]$Change.Key] $Value)
}

function Get-PresetLines($Plan) {
    $lines = New-Object System.Collections.ArrayList
    $res = $Plan.Result
    $groups = @(
        @{ T = 'Grafik ve oyun ayarları:'; L = @($res.Changes | Where-Object { $_.Kind -ne 'opt' }) }
        @{ T = 'Paket ayarları:'; L = @($res.Changes | Where-Object { $_.Kind -eq 'opt' }) }
    )
    foreach ($g in $groups) {
        if ($g.L.Count -eq 0) { continue }
        [void]$lines.Add($g.T)
        foreach ($c in $g.L) {
            [void]$lines.Add(("{0}:  {1}  ->  {2}" -f $c.Label, (Get-ChangeValue $c $c.Old), (Get-ChangeValue $c $c.New)))
            $why = Get-ShortAbout $c
            if ($why) { [void]$lines.Add('  ' + $why) }
        }
    }
    if ($res.Skipped.Count) { [void]$lines.Add('Atlanan (bu oyun sürümünde yok):'); foreach ($c in $res.Skipped) { [void]$lines.Add(("  {0} = {1}" -f $c.Key, $c.Value)) } }
    return $lines.ToArray()
}

function Invoke-PresetFlow([string]$Id) {
    $plan = Get-PresetPlan $Id
    $p = $plan.Preset; $res = $plan.Result
    if ($res.Changes.Count -eq 0) {
        [void](Show-Dialog $p.Title 'Ayarların zaten bu hazır ayardaki gibi; değiştirilecek bir şey yok.' @() @('Tamam'))
        return
    }
    $msg = "{0}: {1} ayar değişecek. {2} Dil ayarlarına dokunulmaz." -f $p.Title, $res.Changes.Count, $p.Detail
    if ($script:GameRunning) { $msg += ' (Oyun açık: değişiklikler çoğunlukla oyunun bir sonraki açılışında geçerli olur.)' }
    $pending = (Get-Changes).Count
    if ($pending -gt 0) { $msg += " Kaydedilmemiş $pending değişikliğin de birlikte kaydedilecek." }
    $r = Show-Dialog 'Hazır ayarı uygula' $msg (Get-PresetLines $plan) @('Uygula ve kaydet', 'Vazgeç')
    if ($r -ne 0) { Set-Status 'Hazır ayar uygulanmadı.' 'info'; return }
    foreach ($c in $res.Changes) {
        if ($c.Kind -eq 'f10') { $script:St.F10Cur[$c.Key] = $c.New } else { $script:St.OptCur[$c.Key] = $c.New }
    }
    Sync-F10Rows; Sync-Options; Update-Dirty
    if (Save-All) { Set-Status ("'{0}' uygulandı ve kaydedildi ({1} ayar)." -f $p.Title, $res.Changes.Count) 'ok' }
}

# ---- Kaydet / geri al ----------------------------------------------------------------------------------------------------
function Save-All {
    $invalid = @($script:St.Invalid.Keys)
    if ($invalid.Count -gt 0) {
        Set-Status ("Kaydedilemedi: geçersiz değer var ({0}). Düzeltip tekrar dene." -f ($invalid -join ', ')) 'err'
        return $false
    }
    $parts = @()
    $oldCache = [string]$script:St.OptOrig['cache_dir']
    try {
        $n1 = Save-F10; if ($n1) { $parts += "grafik $n1" }
        $n2 = Save-Controls; if ($n2) { $parts += "kontroller $n2" }
        $n3 = Save-Options; if ($n3) { $parts += "paket $n3" }
        $n4 = Save-MenuStyle; if ($n4) { $parts += "baslangic $n4" }
    } catch {
        Write-Log ('kayit hatasi: ' + $_.Exception.Message)
        Set-Status ("Kaydedilemedi: " + $_.Exception.Message) 'err'
        Sync-F10Rows; Sync-Controls; Update-Dirty
        return $false
    }
    Sync-F10Rows; Sync-Controls; Update-Dirty
    if ($parts.Count -eq 0) { Set-Status 'Kaydedilecek değişiklik yok.' 'info'; return $true }
    $extra = if ($script:GameRunning) { ' Oyun açık: değişiklikler oyunun bir sonraki açılışında geçerli olur.' } else { '' }
    Set-Status ("Kaydedildi ({0}).{1}" -f ($parts -join ', '), $extra) 'ok'
    if ($oldCache -cne [string]$script:St.OptOrig['cache_dir']) { Start-Analysis }
    return $true
}

function Undo-All {
    $st = $script:St
    $st.F10Cur = Copy-Map $st.F10Orig; $st.KbCur = Copy-Map $st.KbOrig; $st.CsCur = Copy-Map $st.CsOrig
    $st.OptCur = Copy-Map $st.OptOrig; $st.MsCur = Copy-Map $st.MsOrig; $st.Invalid = @{}
    Sync-F10Rows; Sync-Controls; Sync-Options; Update-Dirty
    Set-Status 'Değişiklikler geri alındı.' 'info'
}

# ---- Oyunu baslat -------------------------------------------------------------------------------------------------------
function Start-Game([string]$Variant) {
    if (Get-GameRunning) { Update-GameState; Set-Status 'Oyun zaten açık. Ayarlar oyunun bir sonraki açılışında geçerli olur.' 'warn'; return }
    if ([string]$script:St.OptCur['auto_setup'] -eq '1' -and $script:AnaBusy) { Set-Status 'Bilgisayarın inceleniyor, ayarların hazırlanıyor. Birkaç saniye sonra tekrar bas.' 'info'; return }
    if (Test-ShaderWork) {
        if ($script:SdMode -ne 'look') {
            $r = Show-Dialog 'Shader''lar hazırlanıyor' 'Oyun ile hazırlama aynı anda çalışamaz. Hazırlananlar kalır; kalanı oyun açılırken derler ya da sonra buradan devam edersin.' @() @('Durdur ve oyna', 'Vazgeç')
            if ($r -ne 0) { return }
        }
        if (-not (Stop-ShaderWork 60)) { Set-Status 'Hazırlama henüz durmadı; birkaç saniye sonra tekrar bas.' 'warn'; return }
    }
    if (Test-JobWriting 'Yine de başlat') { Set-Status 'Oyun başlatılmadı: önce kurulumun bitmesini bekle.' 'warn'; return }
    $cmd = Join-Path $script:Root ("series-{0}.cmd" -f $Variant)
    if (-not (Test-Path -LiteralPath $cmd)) {
        [void](Show-Dialog 'Başlatılamadı' ("Şu dosya yok:`n{0}`nPaketi eksiksiz çıkardığından emin ol." -f $cmd) @() @('Tamam'))
        return
    }
    $ch = Get-Changes
    if ($ch.Count -gt 0) {
        $r = Show-Dialog 'Kaydedilmemiş değişiklikler' ("{0} değişiklik henüz kaydedilmedi. Önce kaydedip başlatalım mı?" -f $ch.Count) @() @('Kaydet ve başlat', 'Kaydetmeden başlat', 'Vazgeç')
        if ($r -eq 0) { if (-not (Save-All)) { return } }
        elseif ($r -eq 1) { }
        else { return }
    }
    Start-Process -FilePath $cmd -WorkingDirectory $script:Root
    $script:ClosingForGame = $true
    $script:Win.Close()
}

function Invoke-TrButton([string]$Which) {
    if ($Which -eq 'kaldir') {
        if (Get-GameRunning) { [void](Show-Dialog 'Oyun açık' 'Yamayı kaldırmak için önce oyunu kapat.' @() @('Tamam')); return }
        if ($script:TrState -eq 'none') { [void](Show-Dialog 'Yama kurulu değil' 'Kaldırılacak bir yama yok.' @() @('Tamam')); return }
    }
    $bat = Join-Path $script:Root $(if ($Which -eq 'kur') { 'TR-YAMA-KUR.bat' } else { 'TR-YAMA-KALDIR.bat' })
    if (-not (Test-Path -LiteralPath $bat)) { [void](Show-Dialog 'Dosya yok' ("Şu dosya bulunamadı:`n$bat") @() @('Tamam')); return }
    if ($Which -eq 'kur') {
        $r = Show-Dialog 'TR yamayı kur' 'Yama, oyunun bir sonraki açılışında turkceoyna.com''dan indirilip kurulur. Unutma: bu portta dünyanın yüklenmesini yavaşlatıyor. Devam edilsin mi?' @() @('Evet, kur', 'Vazgeç')
        if ($r -ne 0) { return }
    } else {
        $r = Show-Dialog 'TR yamayı kaldır' 'Yama silinecek (bin\winmm.dll). Sonraki açılışta tekrar sorulur. Devam edilsin mi?' @() @('Evet, kaldır', 'Vazgeç')
        if ($r -ne 0) { return }
    }
    Start-Process -FilePath $bat -WorkingDirectory $script:Root
    Set-Status 'TR yama işlemi ayrı bir pencerede çalışıyor; bitince durum burada güncellenir.' 'info'
}

function Get-RtPresetNow {
    $cur = $script:St.F10Cur
    $vals = @($script:RtKeys | ForEach-Object { [string]$cur[$_] })
    if (@($vals | Where-Object { $_ -ne 'default' }).Count -eq 0) { return 'default' }
    foreach ($k in $script:RtPresets.Keys) {
        $ok = $true
        for ($i = 0; $i -lt $script:RtKeys.Count; $i++) { if ($vals[$i] -ne $script:RtPresets[$k].Values[$i]) { $ok = $false; break } }
        if ($ok) { return $k }
    }
    return 'custom'
}

function Sync-RtCombo {
    $u = $script:UI
    if (-not $u.ContainsKey('QcRt')) { return }
    $has = @($script:RtKeys | Where-Object { $script:St.F10Cur.Contains($_) }).Count -eq $script:RtKeys.Count
    $u.QcRt.IsEnabled = $has
    if (-not $has) { return }
    $was = $script:Loading; $script:Loading = $true
    try {
        if ($u.QcRt.Items.Count -eq 0) {
            $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = 'Oyunun kendi'; $i.Tag = 'default'; [void]$u.QcRt.Items.Add($i)
            foreach ($k in $script:RtPresets.Keys) { $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $script:RtPresets[$k].Label; $i.Tag = $k; [void]$u.QcRt.Items.Add($i) }
            $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = 'Özel (Ayarlar sayfasında)'; $i.Tag = 'custom'; $i.IsEnabled = $false; [void]$u.QcRt.Items.Add($i)
        }
        [void](Select-ComboValue $u.QcRt (Get-RtPresetNow))
    } finally { $script:Loading = $was }
}

function Set-RtPreset([string]$Id) {
    for ($i = 0; $i -lt $script:RtKeys.Count; $i++) {
        $k = $script:RtKeys[$i]
        $v = if ($Id -eq 'default') { 'default' } else { $script:RtPresets[$Id].Values[$i] }
        $script:St.F10Cur[$k] = $v
        Update-F10Row $k
    }
    Update-Dirty
    Set-Status ("Ray tracing kalitesi: {0} (Kaydet'e basınca yazılır; güneş gölgesi en az Orta kalır)." -f $(if ($Id -eq 'default') { 'oyunun kendi' } else { $script:RtPresets[$Id].Label })) 'info'
}

# ---- Oyna sayfasinin alt satiri, Calisma dosyalari, Konsol -------------------------------------------------------------
function Set-Dot($Ellipse, [string]$BrushKey) { $Ellipse.Fill = $script:Win.FindResource($BrushKey) }

function Update-PlayFooter {
    $u = $script:UI
    $sys = $script:Sys
    if ($sys -and $sys.MainGpu) { $u.PlayFootGpu.Text = ("{0} · {1}" -f $sys.MainGpu.Name, (Format-GB $sys.MainGpu.VramBytes)) }
    else { $u.PlayFootGpu.Text = 'Ekran kartı inceleniyor...' }
    $gdFile = Join-Path $script:Root 'game-dir.txt'
    $gd = if (Test-Path -LiteralPath $gdFile) { ([IO.File]::ReadAllText($gdFile)).Trim() } else { '' }
    if ($gd) { $u.PlayFootGame.Text = (Split-Path $gd -Leaf); $u.PlayFootGame.ToolTip = $gd; Set-Dot $u.PlayFootGameDot 'Green' }
    else { $u.PlayFootGame.Text = 'oyun klasörü ilk açılışta sorulur'; Set-Dot $u.PlayFootGameDot 'Orange' }
    if ($script:HasRuntimes) {
        $rows = @(Get-RuntimeRows $script:BinDir)
        $ok = @($rows | Where-Object { $_.Ok }).Count
        $u.PlayFootRt.Text = ("{0}/{1} çalışma dosyası tamam" -f $ok, $rows.Count)
        Set-Dot $u.PlayFootRtDot $(if ($ok -eq $rows.Count) { 'Green' } else { 'Orange' })
    }
}

function Set-PillState($Pill, $Text, [string]$Label, [string]$BrushKey) {
    $b = $script:Win.FindResource($BrushKey)
    $Text.Text = $Label; $Text.Foreground = $b; $Pill.BorderBrush = $b
}

# ---- Kendi trainer'in (bin\trainer.ps1, trainer.ini) -------------------------------------------------
function Update-TrainerView {
    $u = $script:UI
    if (-not $script:HasTrainer -or -not $u.ContainsKey('TrainerOn')) { return }
    $script:Loading = $true
    try {
        $c = Read-TrainerConfig $script:Root
        $bad = @(Test-TrainerConfig $c)
        $u.TrainerInjText.Text = if ($c['injector']) { [string]$c['injector'] } else { 'Seçilmedi' }
        $u.TrainerDllText.Text = if ($c['dll']) { [string]$c['dll'] } else { 'Seçilmedi (enjektör kendi DLL''ini kullanır ya da sen seçersin)' }
        $u.TrainerDelay.Text = [string]$c['delay']
        $u.TrainerArgs.Text = [string]$c['args']
        $u.TrainerAdmin.IsChecked = ($c['admin'] -eq '1')
        $u.TrainerOn.IsChecked = ($c['enabled'] -eq '1')
        $u.TrainerOn.IsEnabled = ($bad.Count -eq 0 -or $c['enabled'] -eq '1')
        if ($c['enabled'] -eq '1' -and $bad.Count -eq 0) { Set-PillState $u.TrainerPill $u.TrainerPillText ('Açık · {0} sn sonra' -f $c['delay']) 'Green' }
        elseif ($c['enabled'] -eq '1') { Set-PillState $u.TrainerPill $u.TrainerPillText 'Açık ama eksik' 'Orange' }
        elseif ($c['injector']) { Set-PillState $u.TrainerPill $u.TrainerPillText 'Kapalı' 'TextDim' }
        else { Set-PillState $u.TrainerPill $u.TrainerPillText 'Ayarlanmadı' 'TextDim' }
        $u.TrainerNote.Text = if ($bad.Count) { ($bad -join ' ') } else { '' }
    } finally { $script:Loading = $false }
}

function Set-TrainerValue([string]$Key, [string]$Value) {
    if ($script:Loading) { return }
    if (Get-GameRunning) { Set-Status 'Oyun açıkken trainer ayarı değiştirilemez.' 'warn'; Update-TrainerView; return }
    $c = Read-TrainerConfig $script:Root
    $c[$Key] = $Value
    if ($Key -eq 'enabled' -and $Value -eq '1') {
        $bad = @(Test-TrainerConfig $c)
        if ($bad.Count) { Set-Status ('Trainer açılamadı: ' + ($bad -join ' ')) 'warn'; Update-TrainerView; return }
    }
    Write-TrainerConfig $script:Root $c
    Update-TrainerView
    $msg = switch ($Key) {
        'enabled' { if ($Value -eq '1') { ("Trainer açık: oyunu Oyna ile başlatınca enjektör {0} sn sonra çalışır (logs\trainer.log)." -f $c['delay']) } else { 'Trainer kapalı.' } }
        default { 'Trainer ayarı kaydedildi.' }
    }
    Set-Status $msg 'ok'
}

function Update-RuntimeView {
    $u = $script:UI
    if (-not $script:HasRuntimes) { return }
    $script:Loading = $true
    try {
        $m = Get-MfgInstalled $script:BinDir
        $on = ([string]$script:St.OptCur['mfg_unlocker'] -eq '1')
        $sl = Get-StreamlineState $script:BinDir
        $ver = if ($m.Version) { 'v' + $m.Version } else { '' }
        if ($m.State -eq 'on') {
            if ($on) { Set-PillState $u.MfgPill $u.MfgPillText ("Açık · {0}" -f $ver) 'Green' } else { Set-PillState $u.MfgPill $u.MfgPillText ("Kurulu, kapalı · {0}" -f $ver) 'Orange' }
            $u.BtnMfgGet.Content = 'Yeniden indir'
            $u.MfgNote.Text = if ($script:MfgLatest -and $m.Version -and $script:MfgLatest.Version -and $script:MfgLatest.Version -gt $m.Version) { ("Yeni sürüm var: {0}. 'Güncelle' ile indirilir." -f $script:MfgLatest.Tag) } else { 'bin\mfg\MFGUnlocker.dll. Başlatıcı her açılışta yeni sürümü arar, varsa kendisi indirir.' }
            if ($script:MfgLatest -and $m.Version -and $script:MfgLatest.Version -gt $m.Version) { $u.BtnMfgGet.Content = 'Güncelle' }
        } else {
            Set-PillState $u.MfgPill $u.MfgPillText 'İndirilmedi' 'TextDim'
            $u.BtnMfgGet.Content = 'İndir'
            $u.MfgNote.Text = 'İndir deyince GitHub''dan resmi sürüm indirilir, imzası (SHA-256) kontrol edilir ve bin\mfg içine konur (yaklaşık 5 MB).'
        }
        if (-not $sl.Ok) { $u.MfgNote.Text += ("  Uyarı: NVIDIA Streamline eksik (bin\streamline\{0}); kare üretimi bunsuz çalışmaz." -f $sl.Missing) }
        $cfg = Get-MfgConfig $script:BinDir
        if ($m.State -eq 'on' -and $cfg) {
            if ($cfg.Mode -eq 'fixed' -and $cfg.Multiplier -le 1) { $u.MfgNote.Text += "  Uyarı: MFG menüsünde mod 'sabit 1x': ara kare üretilmiyor ama kare üretimi gecikme ekliyor. 'MFG ayarlarını sıfırla' ile düzelt." }
            if ($cfg.Dlss5) { $u.MfgNote.Text += '  Uyarı: MFG menüsünde DLSS 5 açık: her karede 20-70 ms ekran kartı süresi; görüntüyü yumuşatır, FPS''i düşürür.' }
        }
        $gtr = Get-GpuTraits $script:Sys
        if ($on -and $m.State -eq 'on' -and $gtr.Known -and $gtr.Nvidia -and -not $gtr.Rtx40) { $u.MfgNote.Text += '  Not: RTX 20/30 kartta DLSS ara karesini MFG yazılımla yapar; taban FPS yaklaşık üçte bir düşer (bu PC''de 20''den 14''e) ve gecikme artar. Az gecikme için MFG''yi kapat: F10''da FSR 2x daha hafif.' }
        # DLSS INT8 (MFG'siz DLSS kare uretimi, RTX 30)
        $i8 = Get-Int8State $script:BinDir
        $i8on = ([string]$script:St.OptCur['dlss_int8'] -eq '1')
        if ($i8.State -eq 'on') {
            if ($i8on) { Set-PillState $u.Int8Pill $u.Int8PillText ("Açık · {0}" -f $i8.Tag) 'Green' } else { Set-PillState $u.Int8Pill $u.Int8PillText ("Kurulu, kapalı · {0}" -f $i8.Tag) 'Orange' }
            $u.BtnInt8Get.Content = 'Yeniden indir'
            $u.Int8Note.Text = 'bin\dlss-int8 içinde; dosyalar SHA-256 ile doğrulandı.'
        } else {
            Set-PillState $u.Int8Pill $u.Int8PillText 'İndirilmedi' 'TextDim'
            $u.BtnInt8Get.Content = 'İndir'
            $u.Int8Note.Text = 'İndir deyince GitHub''dan (sdli1995/dlssg_for_sm86 0.4.3-bugfix2) indirilir, zip''in ve her dosyanın SHA-256''sı kontrol edilir, bin\dlss-int8 içine konur.'
        }
        if (-not $sl.Ok) { $u.Int8Note.Text += ("  Uyarı: NVIDIA Streamline eksik (bin\streamline\{0}); kare üretimi bunsuz çalışmaz." -f $sl.Missing) }
        $u.Int8On.IsChecked = ($i8on -and $i8.State -eq 'on')
        $u.Int8On.IsEnabled = ($i8.State -eq 'on')
        $u.BtnInt8Remove.IsEnabled = ($i8.State -eq 'on')
        $u.MfgOn.IsChecked = ($on -and $m.State -eq 'on')
        $u.MfgOn.IsEnabled = ($m.State -eq 'on')
        $u.BtnMfgRemove.IsEnabled = ($m.State -eq 'on')
        if (@($m.Legacy).Count) {
            $u.MfgLegacyBox.Visibility = 'Visible'
            $u.MfgLegacyNote.Text = ("bin klasöründe elle konmuş bir MFG Unlocker kopyası var: {0}. İkinci kopya yüklenip çakışır; 'Kenara al' ile adı .mfg-eski olur (silinmez)." -f (@($m.Legacy) -join ', '))
        } else { $u.MfgLegacyBox.Visibility = 'Collapsed' }

        # Oyna sayfasindaki serit
        $u.QmTitle.Text = if ($m.State -eq 'on') { "MFG Unlocker $ver" } else { 'MFG Unlocker' }
        if ($m.State -ne 'on') { Set-Dot $u.QmDot 'TextMuted'; $u.QmText.Text = 'İndirilmedi. Çalışma dosyaları sayfasından indir: RTX 30/20 kartta DLSS kare üretimi 2x-4x.' }
        elseif ($on) { Set-Dot $u.QmDot 'Green'; $u.QmText.Text = 'Hazır · DLSS kare üretimi RTX 20/30/40 kartlarda da açık (oyunda Backspace menüsü)' }
        else { Set-Dot $u.QmDot 'Orange'; $u.QmText.Text = 'Kurulu ama kapalı · DLSS kare üretimi bu kartta açılmaz' }
        $u.QcMfg.IsChecked = ($on -and $m.State -eq 'on')

        $d = Get-Dlss5State $script:BinDir
        switch ($d.State) {
            'on' { Set-PillState $u.Dlss5Pill $u.Dlss5PillText ("Açık · {0}" -f $d.Version) 'Green'; $u.Dlss5Note.Text = 'bin\mfg\nvngx_dlssnr.dll yerinde: oyunda Backspace > DLSS 5 sekmesi.' }
            'off' { Set-PillState $u.Dlss5Pill $u.Dlss5PillText ("Kapalı · {0}" -f $d.Version) 'Orange'; $u.Dlss5Note.Text = 'Dosya bin\mfg\nvngx_dlssnr.dll.kapali olarak duruyor; açınca geri gelir.' }
            default { Set-PillState $u.Dlss5Pill $u.Dlss5PillText 'Dosya yok' 'TextDim'; $u.Dlss5Note.Text = '"Bilgisayarda bul" İndirilenler, Masaüstü ve Belgeler''de nvngx_dlssnr.dll arar; ya da "Dosya seç..." ile göster.' }
        }
        # DLSS 5 is loaded by MFG Unlocker: without it (downloaded and on) the file does nothing in game.
        if ($d.State -eq 'on') {
            $mfgNow = Get-MfgInstalled $script:BinDir
            if ($mfgNow.State -ne 'on') { $u.Dlss5Note.Text = 'UYARI: MFG Unlocker indirilmemiş: DLSS 5 onunla çalışır, şu an oyunda açılmaz. Yukarıdaki MFG Unlocker kartından İndir, sonra aç.' }
            elseif ([string]$script:St.OptCur['mfg_unlocker'] -ne '1') { $u.Dlss5Note.Text = 'UYARI: MFG Unlocker kapalı: DLSS 5 onunla çalışır, şu an oyunda açılmaz. MFG Unlocker''ı aç.' }
        }
        $tag = Get-Dlss5Tag $script:BinDir
        $lt = $script:DlssuLatest
        $newer = ($lt -and $tag -and (ConvertTo-DlssuVersion $lt.Tag) -gt (ConvertTo-DlssuVersion $tag))
        if ($d.State -ne 'none') {
            $u.Dlss5Note.Text += $(if ($tag) { " Kaynak: DLSS Unlocked $tag." } else { ' Kaynak: elle kopyalandı.' })
            if ($newer) { $u.Dlss5Note.Text += (" Yeni sürüm var: {0}." -f $lt.Tag) }
        }
        $u.BtnDlss5Get.Content = if ($newer) { "Güncelle ($($lt.Tag))" } elseif ($d.State -ne 'none' -and $tag) { 'Yeniden indir' } else { 'İndir (GitHub, ~190 MB)' }
        $u.Dlss5On.IsChecked = ($d.State -eq 'on')
        $u.Dlss5On.IsEnabled = ($d.State -ne 'none')
        $u.BtnDlss5Remove.IsEnabled = ($d.State -ne 'none')

        $u.RtList.Children.Clear()
        $rows = @(Get-RuntimeRows $script:BinDir)
        foreach ($r in $rows) {
            $g = New-Object Windows.Controls.Grid
            $g.Margin = '0,7,0,7'
            foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $w; [void]$g.ColumnDefinitions.Add($cd) }
            $dot = New-Object Windows.Shapes.Ellipse; $dot.Width = 8; $dot.Height = 8; $dot.Margin = '0,0,12,0'; $dot.VerticalAlignment = 'Center'
            $dot.Fill = $script:Win.FindResource($(if ($r.Ok) { 'Green' } else { 'Pink' }))
            $n = New-Object Windows.Controls.TextBlock; $n.Text = $r.Name; $n.FontWeight = 'SemiBold'; $n.FontSize = 13; $n.Foreground = $script:Win.FindResource('TextMain')
            $t = New-Object Windows.Controls.TextBlock; $t.Text = $r.Detail; $t.FontSize = 12; $t.Foreground = $script:Win.FindResource($(if ($r.Ok) { 'TextMuted' } else { 'Pink' })); $t.VerticalAlignment = 'Center'
            [Windows.Controls.Grid]::SetColumn($n, 1); [Windows.Controls.Grid]::SetColumn($t, 2)
            [void]$g.Children.Add($dot); [void]$g.Children.Add($n); [void]$g.Children.Add($t)
            [void]$u.RtList.Children.Add($g)
        }
        $ok = @($rows | Where-Object { $_.Ok }).Count
        $u.RtSummary.Text = ("{0}/{1} tamam" -f $ok, $rows.Count)
        $u.RtSummary.Foreground = $script:Win.FindResource($(if ($ok -eq $rows.Count) { 'Green' } else { 'Orange' }))
    } finally { $script:Loading = $false }
    Update-Dlss5ChoiceView
    Update-PlayFooter
}

# ---- DLSS 5: yerleşik (options.ini neural_rendering) ya da Uplift (ReShade dxgi.dll) ----------------------
# Uplift kurulu sayılır: bin\GITC-Uplift\ ya da bin\gitc-uplift.addon64 varsa. Açık = bin\dxgi.dll; kapalı =
# dxgi.dll.kapali* (silinmez). İkisi aynı anda açık olmaz.
function Get-UpliftState([string]$Bin) {
    $has = (Test-Path -LiteralPath (Join-Path $Bin 'GITC-Uplift')) -or (Test-Path -LiteralPath (Join-Path $Bin 'gitc-uplift.addon64'))
    if (-not $has) { return 'none' }
    if (Test-Path -LiteralPath (Join-Path $Bin 'dxgi.dll')) { return 'on' }
    if (@(Get-ChildItem -LiteralPath $Bin -Filter 'dxgi.dll.kapali*' -File -ErrorAction SilentlyContinue).Count) { return 'off' }
    return 'none'
}

function Switch-UpliftFiles([string]$Bin, [bool]$On) {
    foreach ($n in 'dxgi.dll', 'dlss5-uplift.installed') {
        $live = Join-Path $Bin $n
        if ($On) {
            if (Test-Path -LiteralPath $live) { continue }
            $off = @(Get-ChildItem -LiteralPath $Bin -Filter ($n + '.kapali*') -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending) | Select-Object -First 1
            if ($off) { Move-Item -LiteralPath $off.FullName -Destination $live }
        } elseif (Test-Path -LiteralPath $live) {
            Move-Item -LiteralPath $live -Destination ($live + '.kapali') -Force
        }
    }
}

# Where the built-in DLSS 5 gets its openNR file on RTX 20/30/40 (launch.ps1 copies it into bin\dlss-nr-compat).
function Get-NrFileState([string]$Bin) {
    if (Test-Path -LiteralPath (Join-Path $Bin 'dlss-nr-compat\nvngx_dlssnr.dll')) { return 'ready' }
    foreach ($c in 'GITC-Uplift\nvngx_dlssnr.dll', 'mfg\nvngx_dlssnr.dll', 'mfg\nvngx_dlssnr.dll.kapali') {
        if (Test-Path -LiteralPath (Join-Path $Bin $c)) { return 'source' }
    }
    return 'none'
}

function Update-Dlss5ChoiceView {
    $u = $script:UI
    if (-not $u.ContainsKey('NrOn')) { return }
    $was = $script:Loading; $script:Loading = $true
    try {
        $nr = ([string]$script:St.OptCur['neural_rendering'] -eq '1')
        $file = Get-NrFileState $script:BinDir
        if ($nr) { Set-PillState $u.NrPill $u.NrPillText 'Açık' 'Green' } else { Set-PillState $u.NrPill $u.NrPillText 'Kapalı' 'TextDim' }
        $u.NrNote.Text = switch ($file) {
            'ready' { 'MFG Unlocker ve ReShade gerekmez; DLSS büyütme açık olmalı. Oyunda F10 > DLSS 5 (built-in) ile anında açılıp kapanır. RTX 20/30/40 dosyası hazır (bin\dlss-nr-compat).' }
            'source' { 'MFG Unlocker ve ReShade gerekmez; DLSS büyütme açık olmalı. RTX 20/30/40 için gereken dosya oyun açılırken pakettekinden kendiliğinden kopyalanır.' }
            default { 'MFG Unlocker ve ReShade gerekmez; DLSS büyütme açık olmalı. RTX 20/30/40 için nvngx_dlssnr.dll gerekir: aşağıdaki DLSS 5 kartından "İndir (GitHub)" ile al (RTX 50''de gerekmez).' }
        }
        $u.NrOn.IsChecked = $nr
        if ($u.NrScale.Items.Count -eq 0) {
            foreach ($p in @(@('1', '%100'), @('0.75', '%75'), @('0.5', '%50'), @('0.25', '%25'))) {
                $i = New-Object Windows.Controls.ComboBoxItem; $i.Content = $p[1]; $i.Tag = $p[0]; [void]$u.NrScale.Items.Add($i)
            }
        }
        $sc = [string]$script:St.OptCur['neural_rendering_scale']; if (-not $sc) { $sc = '0.5' }
        [void](Select-ComboValue $u.NrScale $sc)
        $up = Get-UpliftState $script:BinDir
        switch ($up) {
            'on' { Set-PillState $u.UpPill $u.UpPillText 'Açık' 'Green'; $u.UpNote.Text = 'bin\dxgi.dll (ReShade) yerinde: oyunda F3 > GITC Uplift.' }
            'off' { Set-PillState $u.UpPill $u.UpPillText 'Kurulu, kapalı' 'Orange'; $u.UpNote.Text = 'Dosyası bin\dxgi.dll.kapali olarak duruyor; açınca geri gelir.' }
            default { Set-PillState $u.UpPill $u.UpPillText 'Kurulu değil' 'TextDim'; $u.UpNote.Text = 'Uplift bir mod: kendi Install.bat''ıyla bin klasörüne kurulur (dxgi.dll, gitc-uplift.addon64, GITC-Uplift\). Kurulunca buradan açıp kapatırsın.' }
        }
        $u.UpOn.IsChecked = ($up -eq 'on')
        $u.UpOn.IsEnabled = ($up -ne 'none')
    } finally { $script:Loading = $was }
}

function Set-NrEnabled([bool]$On) {
    if (Test-RuntimeBusy) { Update-Dlss5ChoiceView; return }
    Set-OptNow 'neural_rendering' $(if ($On) { '1' } else { '0' })
    $msg = if ($On) { 'Yerleşik DLSS 5 açık (oyunun bir sonraki açılışında).' } else { 'Yerleşik DLSS 5 kapalı.' }
    if ($On -and (Get-UpliftState $script:BinDir) -eq 'on') { Switch-UpliftFiles $script:BinDir $false; $msg += ' Uplift kapatıldı.' }
    Update-Dlss5ChoiceView
    Set-Status $msg 'ok'
}

function Set-UpliftEnabled([bool]$On) {
    if (Test-RuntimeBusy) { Update-Dlss5ChoiceView; return }
    Switch-UpliftFiles $script:BinDir $On
    $msg = if ($On) { 'DLSS 5 Uplift açık: oyunda F3.' } else { 'DLSS 5 Uplift kapalı (dosyası .kapali oldu).' }
    if ($On -and [string]$script:St.OptCur['neural_rendering'] -eq '1') { Set-OptNow 'neural_rendering' '0'; $msg += ' Yerleşik DLSS 5 kapatıldı.' }
    Update-Dlss5ChoiceView
    Set-Status $msg 'ok'
}

# ---- Sürümler (bin\surum.ps1) -------------------------------------------------------------------------
function Get-InstalledTag { if ($script:HasVersions) { return (Get-PandikInstalled $script:Root $script:LauncherVersion) } else { return ('v' + $script:LauncherVersion) } }

function Update-VersionView {
    $u = $script:UI
    if (-not $u.ContainsKey('VerList')) { return }
    $have = Get-InstalledTag
    $u.VerInstalled.Text = "PANDİK $have"
    $up = $script:PandikUpdate
    $u.VerBadgeBox.Visibility = if ($up) { 'Visible' } else { 'Collapsed' }
    $u.BtnVerUpdate.Visibility = if ($up) { 'Visible' } else { 'Collapsed' }
    if ($up) {
        $u.BtnVerUpdate.Content = "Güncelle: $($up.Tag)"
        $u.VerStatus.Text = ("Yeni sürüm var: {0} ({1:dd.MM.yyyy}, {2:N0} MB). Güncelle'ye basınca indirilir, SHA-256'sı kontrol edilir ve kurulur." -f $up.Tag, $up.Date, ($up.Size / 1MB))
        $u.SideSub.Text = "Güncelleme var: $($up.Tag)"
        $u.SideSub.Foreground = $script:Win.FindResource('Pink')
    } elseif (@($script:Releases).Count) {
        $u.VerStatus.Text = 'Güncelsin.'
    } elseif (-not $u.VerStatus.Text) {
        $u.VerStatus.Text = 'Sürümler GitHub''dan okunuyor...'
    }
    $u.VerList.Children.Clear()
    foreach ($r in @($script:Releases)) {
        $card = New-Object Windows.Controls.Border
        $card.Style = $script:Win.FindResource('Card')
        $g = New-Object Windows.Controls.Grid
        foreach ($w in '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $w; [void]$g.ColumnDefinitions.Add($cd) }
        $sp = New-Object Windows.Controls.StackPanel
        $t = New-Object Windows.Controls.TextBlock
        $t.Text = $(if ($r.Name) { $r.Name } else { $r.Tag }); $t.FontSize = 15; $t.FontWeight = 'Bold'; $t.Foreground = $script:Win.FindResource('TextMain')
        [void]$sp.Children.Add($t)
        $d = New-Object Windows.Controls.TextBlock
        $tags = @(); if ($r.Tag -eq $have) { $tags += 'kurulu' }; if ($up -and $r.Tag -eq $up.Tag) { $tags += 'yeni' }; if ($r.Pre) { $tags += 'ön sürüm' }
        $d.Text = ("{0}  ·  {1:dd.MM.yyyy}  ·  {2:N0} MB{3}" -f $r.Tag, $r.Date, ($r.Size / 1MB), $(if ($tags.Count) { '  ·  ' + ($tags -join ', ') } else { '' }))
        $d.FontSize = 12; $d.Margin = '0,3,0,0'; $d.Foreground = $script:Win.FindResource($(if ($r.Tag -eq $have) { 'Green' } else { 'TextMuted' }))
        [void]$sp.Children.Add($d)
        $lines = @(([string]$r.Notes) -split "`r?`n" | Where-Object { $_ -match '\S' -and $_ -notmatch '^\s*(#|<|!\[|\||---)' } | Select-Object -First 4)
        if ($lines.Count) {
            $n = New-Object Windows.Controls.TextBlock
            $n.Text = (($lines | ForEach-Object { ($_ -replace '\*\*', '' -replace '^\s*[-*]\s*', '• ').Trim() }) -join "`n")
            $n.FontSize = 12; $n.TextWrapping = 'Wrap'; $n.Margin = '0,8,0,0'; $n.Foreground = $script:Win.FindResource('TextDim')
            [void]$sp.Children.Add($n)
        }
        [void]$g.Children.Add($sp)
        $b = New-Object Windows.Controls.Button
        $b.Style = $script:Win.FindResource($(if ($up -and $r.Tag -eq $up.Tag) { 'PinkBtn' } else { 'CyanBtn' }))
        $b.Content = $(if ($r.Tag -eq $have) { 'Yeniden kur' } elseif ($r.Version -and (ConvertTo-PandikVersion $have) -and $r.Version -gt (ConvertTo-PandikVersion $have)) { 'Bu sürüme güncelle' } else { 'Bu sürüme geç' })
        $b.VerticalAlignment = 'Top'; $b.Margin = '16,0,0,0'; $b.Tag = $r
        $b.Add_Click({ param($snd, $ea) Invoke-Guard { Start-VersionInstall $snd.Tag } })
        [Windows.Controls.Grid]::SetColumn($b, 1)
        [void]$g.Children.Add($b)
        $card.Child = $g
        [void]$u.VerList.Children.Add($card)
    }
}

# GitHub's releases in a runspace of their own (the runtime jobs keep theirs); at start a newer stable release
# is announced with a dialog.
function Start-VersionCheck([switch]$Manual) {
    if (-not $script:HasVersions -or $script:VerBusy) { return }
    $script:VerBusy = $true; $script:VerManual = [bool]$Manual
    if ($Manual) { $script:UI.VerStatus.Text = 'GitHub''a bakılıyor...' }
    $ps = [powershell]::Create()
    [void]$ps.AddScript("`$ErrorActionPreference = 'Stop'`n. '" + (Join-Path $script:BinDir 'surum.ps1').Replace("'", "''") + "'`nGet-PandikReleases")
    $script:VerPS = $ps; $script:VerAsync = $ps.BeginInvoke()
    $t = New-Object Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromMilliseconds(400)
    $t.Add_Tick({
        if (-not $script:VerAsync.IsCompleted) { return }
        $script:VerTimer.Stop()
        $rels = @(); $err = $null
        try { $rels = @($script:VerPS.EndInvoke($script:VerAsync)); if ($script:VerPS.HadErrors -and $script:VerPS.Streams.Error.Count) { $err = [string]$script:VerPS.Streams.Error[0] } }
        catch { $err = $_.Exception.InnerException.Message; if (-not $err) { $err = $_.Exception.Message } }
        try { $script:VerPS.Dispose() } catch { }
        $script:VerBusy = $false
        Invoke-Guard {
            if ($err -and -not $rels.Count) {
                Write-Log "surum kontrolu: $err"
                $script:UI.VerStatus.Text = "GitHub'a ulaşılamadı: $err"
                return
            }
            $script:Releases = $rels
            $script:PandikUpdate = Find-PandikUpdate $rels (Get-InstalledTag)
            Update-VersionView
            $up = $script:PandikUpdate
            if ($up -and -not $script:VerManual -and -not $script:VerAsked) {
                $script:VerAsked = $true
                $notes = @(([string]$up.Notes) -split "`r?`n" | Where-Object { $_ -match '\S' -and $_ -notmatch '^\s*(#|<|!\[|\||---)' } | Select-Object -First 8 | ForEach-Object { ($_ -replace '\*\*', '' -replace '^\s*[-*]\s*', '• ').Trim() })
                $msg = ("PANDİK {0} çıktı (sende {1}). Tek tıkla güncellenir: ayarların, tuşların ve kayıtların korunur.`n`n{2}" -f $up.Tag, (Get-InstalledTag), ($notes -join "`n"))
                $r = Show-Dialog 'Yeni sürüm var' $msg @() @('Şimdi güncelle', 'Sonra')
                if ($r -eq 0) { Start-VersionInstall $up }
                else { Set-Status ("Yeni sürüm: {0}. Sürümler sayfasından güncelleyebilirsin." -f $up.Tag) 'warn' }
            } elseif ($script:VerManual) {
                Set-Status $(if ($up) { "Yeni sürüm var: $($up.Tag)." } else { 'PANDİK güncel.' }) $(if ($up) { 'warn' } else { 'ok' })
            }
        }
    })
    $script:VerTimer = $t
    $t.Start()
}

function Start-VersionInstall($Rel) {
    if (-not $Rel) { return }
    if (Test-RuntimeBusy) { return }
    $have = Get-InstalledTag
    $hv = ConvertTo-PandikVersion $have
    $what = if ($Rel.Tag -eq $have) { 'yeniden kurulacak' } elseif ($hv -and $Rel.Version -and $Rel.Version -lt $hv) { 'eski bir sürüm: geçilecek' } else { 'kurulacak' }
    $own = if (Test-Path -LiteralPath (Join-Path $script:Root 'ozel-paket.txt')) { "`n`nDikkat: bu paket GitHub sürümünden farklı derlenmiş özel bir paket; GitHub sürümü kurulunca program GitHub'daki olur." } else { '' }
    $msg = ("PANDİK {0} {1} ({2:N0} MB indirilir). Değişen dosyaların yedeği guncelleme klasörüne alınır; ayarların, tuşların, kayıtların ve modların olduğu gibi kalır. Bittiğinde launcher yeniden açılır.{3}" -f $Rel.Tag, $what, ($Rel.Size / 1MB), $own)
    if ((Show-Dialog ("PANDİK " + $Rel.Tag) $msg @() @('Devam', 'Vazgeç')) -ne 0) { return }
    $p = [long[]]@(0, 0)
    $script:VerInstalling = $Rel
    Set-Status ("PANDİK {0} indiriliyor..." -f $Rel.Tag) 'info'
    Start-RuntimeJob (". '" + (Join-Path $script:BinDir 'surum.ps1').Replace("'", "''") + "'`nInstall-PandikRelease `$args[0] `$args[1] `$args[2] `$args[3]") @($script:Root, $Rel, $p, $have) {
        param($res, $err)
        if ($err) { Set-Status ("Güncelleme olmadı: {0}" -f $err) 'err'; Write-Log "surum kur: $err"; return }
        Write-Log "surum kur: $res"
        [void](Show-Dialog 'Tamam' ("PANDİK {0} kuruldu. Launcher yeniden açılıyor." -f $script:VerInstalling.Tag) @() @('Tamam'))
        $cmd = Join-Path $script:Root 'PANDIK-LAUNCHER.cmd'
        if (Test-Path -LiteralPath $cmd) { Start-Process -FilePath $cmd -WorkingDirectory $script:Root -WindowStyle Hidden }
        $script:Win.Close()
    } $p ("PANDİK {0} indiriliyor" -f $Rel.Tag)
}

function Test-RuntimeBusy {
    if (Get-GameRunning) { [void](Show-Dialog 'Oyun açık' 'Çalışma dosyaları oyun açıkken değiştirilemez. Önce oyunu kapat.' @() @('Tamam')); return $true }
    return $false
}

# RTX 30/20 (and other non-40/50) cards: DLSS frame generation only through MFG Unlocker.
function Test-NeedsMfgForDlssFg {
    $t = Get-GpuTraits $script:Sys
    return -not ($t.Rtx40)
}

function Set-MfgEnabled([bool]$On) {
    if (Test-RuntimeBusy) { Update-RuntimeView; return }
    $m = Get-MfgInstalled $script:BinDir
    if ($On -and $m.State -ne 'on') { Set-Status 'Önce MFG Unlocker''ı indir (Çalışma dosyaları).' 'warn'; Update-RuntimeView; return }
    if ($On -and @($m.Legacy).Count) { Move-MfgLegacy $script:BinDir @($m.Legacy) }
    Set-OptNow 'mfg_unlocker' $(if ($On) { '1' } else { '0' })
    # İkisi aynı anda çalışamaz: DLSS INT8 açık kalırsa launch.ps1 MFG Unlocker'ı yüklemez.
    $int8Off = $On -and [string]$script:St.OptCur['dlss_int8'] -eq '1'
    if ($int8Off) { Set-OptNow 'dlss_int8' '0' }
    if ($On) {
        $cfg = Get-MfgConfig $script:BinDir
        if (-not $cfg -or ($cfg.Mode -eq 'fixed' -and $cfg.Multiplier -le 1)) { Reset-MfgConfig $script:BinDir }
    }
    $msg = if ($On) { 'MFG Unlocker açık: oyunda Backspace ile menüsü açılır.' } else { 'MFG Unlocker kapalı.' }
    if ($int8Off) { $msg += ' DLSS INT8 kapatıldı.' }
    if ($script:Schema.Settings | Where-Object { $_.key -eq 'frame_generator' }) {
        $fg = [string]$script:St.F10Cur['frame_generator']
        if ($On -and $fg -ne 'dlss') { $script:St.F10Cur['frame_generator'] = 'dlss'; Update-F10Row 'frame_generator'; $msg += ' F10 kare üreticisi DLSS yapıldı (Kaydet).' }
        elseif (-not $On -and $fg -eq 'dlss' -and (Test-NeedsMfgForDlssFg)) { $script:St.F10Cur['frame_generator'] = 'fsr'; Update-F10Row 'frame_generator'; $msg += ' Bu kartta DLSS kare üretimi kilitsiz çalışmadığı için F10 kare üreticisi FSR yapıldı (Kaydet).' }
        Update-Dirty
    }
    Update-RuntimeView
    Update-Presets
    Set-Status $msg 'ok'
}

# DLSS INT8 on/off: on turns MFG Unlocker off (they cannot share a process) and makes F10's frame generator DLSS.
function Set-Int8Enabled([bool]$On) {
    if (Test-RuntimeBusy) { Update-RuntimeView; return }
    if ($On -and (Get-Int8State $script:BinDir).State -ne 'on') { Set-Status 'Önce DLSS INT8''i indir.' 'warn'; Update-RuntimeView; return }
    Set-OptNow 'dlss_int8' $(if ($On) { '1' } else { '0' })
    $msg = if ($On) { 'DLSS INT8 açık: RTX 30''da DLSS kare üretimi MFG Unlocker''sız.' } else { 'DLSS INT8 kapalı.' }
    if ($On -and [string]$script:St.OptCur['mfg_unlocker'] -eq '1') { Set-OptNow 'mfg_unlocker' '0'; $msg += ' MFG Unlocker kapatıldı.' }
    if ($script:Schema.Settings | Where-Object { $_.key -eq 'frame_generator' }) {
        $fg = [string]$script:St.F10Cur['frame_generator']
        if ($On -and $fg -ne 'dlss') { $script:St.F10Cur['frame_generator'] = 'dlss'; Update-F10Row 'frame_generator'; $msg += ' F10 kare üreticisi DLSS yapıldı (Kaydet).' }
        elseif (-not $On -and $fg -eq 'dlss' -and (Test-NeedsMfgForDlssFg)) { $script:St.F10Cur['frame_generator'] = 'fsr'; Update-F10Row 'frame_generator'; $msg += ' F10 kare üreticisi FSR yapıldı (Kaydet).' }
        Update-Dirty
    }
    Update-RuntimeView
    Update-Presets
    Set-Status $msg 'ok'
}

# Background job: $Script runs in its own runspace with calisma.ps1 loaded; $OnDone gets (result, error).
function Start-RuntimeJob([string]$Script, [object[]]$Arguments, [scriptblock]$OnDone, [long[]]$Progress = $null, [string]$ProgressText = '') {
    if ($script:RtBusy) { Set-Status 'Bir indirme sürüyor, bitmesini bekle.' 'warn'; return }
    $script:RtBusy = $true
    $script:RtWrites = $Script -match '(Install|Remove)-'
    $ps = [powershell]::Create()
    [void]$ps.AddScript("`$ErrorActionPreference = 'Stop'`n. '" + (Join-Path $script:BinDir 'calisma.ps1').Replace("'", "''") + "'`n" + $Script)
    foreach ($a in $Arguments) { [void]$ps.AddArgument($a) }
    $script:RtPS = $ps; $script:RtDone = $OnDone; $script:RtProgress = $Progress; $script:RtProgressText = $ProgressText
    $script:RtAsync = $ps.BeginInvoke()
    $t = New-Object Windows.Threading.DispatcherTimer
    $t.Interval = [TimeSpan]::FromMilliseconds(300)
    $t.Add_Tick({
        if (-not $script:RtAsync.IsCompleted) {
            $pr = $script:RtProgress
            if ($pr -and $pr[1] -gt 0) { Set-Status ("{0}: {1:N0} / {2:N0} MB  (%{3:N0})" -f $script:RtProgressText, ($pr[0] / 1MB), ($pr[1] / 1MB), (100.0 * $pr[0] / $pr[1])) 'info' }
            return
        }
        $script:RtTimer.Stop()
        $res = $null; $err = $null
        try { $res = @($script:RtPS.EndInvoke($script:RtAsync)) | Select-Object -Last 1; if ($script:RtPS.HadErrors -and $script:RtPS.Streams.Error.Count) { $err = [string]$script:RtPS.Streams.Error[0] } }
        catch { $err = $_.Exception.InnerException.Message; if (-not $err) { $err = $_.Exception.Message } }
        try { $script:RtPS.Dispose() } catch { }
        $script:RtBusy = $false
        $cb = $script:RtDone
        Invoke-Guard { & $cb $res $err }
    })
    $script:RtTimer = $t
    $t.Start()
}

# Paketin dosyalarını değiştiren bir iş sürüyor mu (kurulum, silme; yalnız sürüme bakmak sayılmaz). Sürüyorsa
# oyuncuya sorar; $true: vazgeçildi, beklenecek.
function Test-JobWriting([string]$Anyway) {
    if (-not ($script:RtBusy -and $script:RtWrites)) { return $false }
    return (Show-Dialog 'Kurulum sürüyor' 'Arka planda bir indirme ya da kurulum sürüyor. Yarıda kesilirse paketin bir kısmı yeni, bir kısmı eski kalabilir. Bitmesini beklemen iyi olur.' @() @('Bekle', $Anyway)) -ne 1
}

# Looks for a newer MFG Unlocker; with -Install (and the game closed) puts it in place.
function Start-MfgCheck([switch]$Install, [switch]$Quiet) {
    if (-not $script:HasRuntimes) { return }
    if (-not $Quiet) { Set-Status 'MFG Unlocker: GitHub''da sürüm bakılıyor...' 'info' }
    $script:MfgInstallAfter = [bool]$Install; $script:MfgQuiet = [bool]$Quiet
    Start-RuntimeJob 'Get-MfgLatest' @() {
        param($res, $err)
        if ($err -or -not $res) { if (-not $script:MfgQuiet) { Set-Status ("MFG Unlocker sürümü öğrenilemedi: {0}" -f $err) 'err' }; Write-Log "mfg surum: $err"; return }
        $script:MfgLatest = $res
        $m = Get-MfgInstalled $script:BinDir
        $newer = ($m.State -ne 'on') -or ($res.Version -and $m.Version -and $res.Version -gt $m.Version)
        Update-RuntimeView
        if ($newer -and $script:MfgInstallAfter -and -not (Get-GameRunning)) { Start-MfgInstall $res }
        elseif ($newer -and $m.State -eq 'on') { Set-Status ("MFG Unlocker {0} çıkmış; Çalışma dosyaları > Güncelle." -f $res.Tag) 'warn' }
        elseif (-not $script:MfgQuiet) { Set-Status ("MFG Unlocker güncel ({0})." -f $res.Tag) 'ok' }
    }
}

function Start-MfgInstall($Latest) {
    if (Test-RuntimeBusy) { return }
    Set-Status ("MFG Unlocker {0} indiriliyor..." -f $Latest.Tag) 'info'
    Start-RuntimeJob 'Install-Mfg $args[0] $args[1]' @($script:BinDir, $Latest) {
        param($res, $err)
        if ($err) { Set-Status ("MFG Unlocker kurulamadı: {0}" -f $err) 'err'; Write-Log "mfg kur: $err"; Update-RuntimeView; return }
        $m = Get-MfgInstalled $script:BinDir
        if (@($m.Legacy).Count) { Move-MfgLegacy $script:BinDir @($m.Legacy) }
        Update-RuntimeView
        Set-Status ("MFG Unlocker {0} kuruldu (imza doğrulandı). Açmak için anahtarı aç." -f $res) 'ok'
    }
}

function Start-Dlss5Download($Latest) {
    if (Test-RuntimeBusy) { return }
    $p = [long[]]@(0, 0)
    Set-Status ("DLSS 5: DLSS Unlocked {0} içinden nvngx_dlssnr.dll indiriliyor..." -f $Latest.Tag) 'info'
    Start-RuntimeJob 'Install-Dlss5Remote $args[0] $args[1] $args[2]' @($script:BinDir, $Latest, $p) {
        param($res, $err)
        if ($err) { Set-Status ("DLSS 5 indirilemedi: {0}" -f $err) 'err'; Write-Log "dlss5 indir: $err"; Update-RuntimeView; return }
        Update-RuntimeView
        $st = (Get-Dlss5State $script:BinDir).State
        Set-Status ("DLSS 5 ({0}) indirildi ve doğrulandı.{1}" -f $res, $(if ($st -eq 'off') { ' Açmak için anahtarı aç.' } else { '' })) 'ok'
    } $p 'DLSS 5 indiriliyor'
}

function Start-Dlss5Check([switch]$ThenDownload) {
    $script:Dlss5Then = [bool]$ThenDownload
    Set-Status 'DLSS Unlocked: GitHub''da sürüm bakılıyor...' 'info'
    Start-RuntimeJob 'Get-DlssuLatest' @() {
        param($res, $err)
        if ($err -or -not $res) { Set-Status ("DLSS Unlocked sürümü öğrenilemedi: {0}" -f $err) 'err'; return }
        $script:DlssuLatest = $res; Update-RuntimeView
        if ($script:Dlss5Then) { Start-Dlss5Download $res } else { Set-Status ("DLSS Unlocked son sürüm: {0}." -f $res.Tag) 'info' }
    }
}

# At start: the newest releases of both, quietly. A newer MFG Unlocker is put in place (small); a newer DLSS 5
# (about 190 MB) is only announced, with its button turned to "Güncelle".
function Start-StartupCheck {
    if (-not $script:HasRuntimes) { return }
    $m = Get-MfgInstalled $script:BinDir
    $tag5 = Get-Dlss5Tag $script:BinDir
    if ($m.State -ne 'on' -and -not $tag5) { return }
    Start-RuntimeJob '$o = [ordered]@{ Mfg = $null; Dlssu = $null }; if ($args[0]) { try { $o.Mfg = Get-MfgLatest } catch { } }; if ($args[1]) { try { $o.Dlssu = Get-DlssuLatest } catch { } }; [pscustomobject]$o' @(($m.State -eq 'on'), [bool]$tag5) {
        param($res, $err)
        if ($err -or -not $res) { Write-Log "acilis surum kontrolu: $err"; return }
        if ($res.Dlssu) { $script:DlssuLatest = $res.Dlssu }
        if ($res.Mfg) { $script:MfgLatest = $res.Mfg }
        Update-RuntimeView
        $mi = Get-MfgInstalled $script:BinDir
        if ($res.Mfg -and $mi.State -eq 'on' -and $res.Mfg.Version -and $mi.Version -and $res.Mfg.Version -gt $mi.Version -and -not (Get-GameRunning)) { Start-MfgInstall $res.Mfg; return }
        $t5 = Get-Dlss5Tag $script:BinDir
        if ($res.Dlssu -and $t5 -and (ConvertTo-DlssuVersion $res.Dlssu.Tag) -gt (ConvertTo-DlssuVersion $t5)) { Set-Status ("DLSS 5: yeni sürüm var ({0}). Çalışma dosyaları > DLSS 5 > Güncelle." -f $res.Dlssu.Tag) 'warn' }
    }
}

function Get-CacheDirPath {
    $p = [string]$script:St.OptCur['cache_dir']
    if ($p -ceq 'default' -or -not $p) { $p = Join-Path $script:Root 'cache' }
    return [Environment]::ExpandEnvironmentVariables($p)
}

function Update-CacheInfo {
    $u = $script:UI
    $dir = Get-CacheDirPath
    try {
        $drive = New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($dir))
        $free = '{0:N1} GB boş' -f ($drive.AvailableFreeSpace / 1GB)
    } catch { $free = '' }
    $u.CacheInfo.Text = ("{0}   ·   diskte {1}" -f $dir, $free)
}

function Invoke-TdrFix {
    $cmd = "Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name TdrDelay -Value 10 -Type DWord; Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name TdrDdiDelay -Value 20 -Type DWord"
    try {
        $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-Command', $cmd) -Verb RunAs -PassThru -WindowStyle Hidden
        $p.WaitForExit()
        if ((Get-TdrDelay) -ge 10) { Set-Status 'TDR 10 saniye yapıldı. Bilgisayarı yeniden başlatınca geçerli olur.' 'ok' } else { Set-Status 'TDR değiştirilemedi.' 'err' }
    } catch { Set-Status 'TDR değiştirilmedi (yönetici izni verilmedi).' 'warn' }
    Update-HealthView
}

function Start-CacheClean {
    if (Test-RuntimeBusy) { return }
    $dir = Get-CacheDirPath
    if (-not (Test-Path -LiteralPath $dir)) { Set-Status "Cache klasörü yok: $dir" 'warn'; return }
    if (-not (Test-LastAccessOn)) { [void](Show-Dialog 'Temizlenemez' 'Windows bu bilgisayarda dosyaların son okunma zamanını tutmuyor; hangi dosyanın kullanılmadığı güvenle bilinemez. Bir şey silinmedi.' @() @('Tamam')); return }
    $exe = Join-Path $script:BinDir 'GTA6.exe'
    $cut = (Get-Item -LiteralPath $exe).LastWriteTime
    $played = @($script:History | Where-Object { $_.start -and ([datetime]::Parse([string]$_.start, $script:Inv)) -gt $cut.AddMinutes(5) }).Count
    if ($played -eq 0) { [void](Show-Dialog 'Önce bir kez oyna' ("Şimdiki program ({0:dd.MM.yyyy HH:mm}) ile henüz oynanmamış: hangi eski dosyaların kullanılmadığı ancak bir oyundan sonra bilinir. Bir kez oyna, sonra tekrar dene." -f $cut) @() @('Tamam')); return }
    $script:CacheCut = $cut
    Set-Status 'Cache taranıyor (çok dosya varsa birkaç dakika sürebilir)...' 'info'
    Start-RuntimeJob 'Find-StaleCache $args[0] $args[1]' @($dir, $cut) {
        param($res, $err)
        if ($err -or -not $res) { Set-Status ("Cache taranamadı: {0}" -f $err) 'err'; return }
        $n = @($res.Files).Count
        if ($n -eq 0) { Set-Status 'Silinecek eski cache dosyası yok.' 'ok'; return }
        $msg = ("{0:N0} dosya, {1:N2} GB: şimdiki program sürümünden ({2:dd.MM.yyyy HH:mm}) önce yazılmış ve o günden beri hiç okunmamış. Silinsin mi? Geri alınamaz; gerekirse oyun bunları yeniden hazırlar." -f $n, ($res.Bytes / 1GB), $script:CacheCut)
        $r = Show-Dialog 'Eski cache dosyaları' $msg @() @('Sil', 'Vazgeç')
        if ($r -ne 0) { Set-Status 'Cache temizliği iptal edildi.' 'info'; return }
        if (Get-GameRunning) { Set-Status 'Oyun açıldı; temizlik yapılmadı.' 'warn'; return }
        $script:CacheBytes = $res.Bytes
        Set-Status 'Eski cache dosyaları siliniyor...' 'info'
        Start-RuntimeJob 'Remove-StaleCache $args[0]' @(, [string[]]$res.Files) {
            param($res2, $err2)
            if ($err2) { Set-Status ("Silme yarıda kaldı: {0}" -f $err2) 'err' }
            else { Set-Status ("{0:N0} eski cache dosyası silindi ({1:N2} GB yer açıldı)." -f $res2, ($script:CacheBytes / 1GB)) 'ok' }
            Update-CacheInfo
        }
    }
}

function Invoke-Dlss5Install([string]$Path) {
    if (Test-RuntimeBusy) { return }
    Install-Dlss5 $script:BinDir $Path
    Update-RuntimeView
    $extra = if ([string]$script:St.OptCur['mfg_unlocker'] -ne '1') { ' MFG Unlocker da açık olmalı.' } else { '' }
    Set-Status ("DLSS 5 dosyası kopyalandı: {0}.{1}" -f $Path, $extra) 'ok'
}

function Update-LogView {
    $u = $script:UI
    $text = Read-LastPlayLog $script:Root
    if (-not $text) { $u.LogView.Text = 'Henüz log yok: oyun bir kez açılınca logs\play.log oluşur.'; return }
    $lines = $text -split "`r?`n"
    $from = [math]::Max(0, $lines.Count - 400)
    $u.LogView.Text = ($lines[$from..($lines.Count - 1)] -join "`r`n")
    $u.LogView.ScrollToEnd()
}

# ---- Pencereyi kur ------------------------------------------------------------------------------------------------
function Build-MainWindow {
    $xaml = $script:MainXaml.Replace('@MODS@', $script:ModXaml).Replace('@SHEETS@', (Get-SheetTabsXaml)).Replace('@SHADERS@', $script:ShaderCardXaml).Replace('@NS@', $script:NS).Replace('@RES@', (Get-FullResources))
    $script:Win = New-Xaml $xaml
    $w = $script:Win
    $ui = @{}
    foreach ($m in [regex]::Matches($xaml, 'x:Name="(\w+)"')) { $n = $m.Groups[1].Value; $e = $w.FindName($n); if ($e) { $ui[$n] = $e } }
    $script:UI = $ui
    $script:Loading = $false; $script:GameRunning = $false; $script:ClosingForGame = $false; $script:AnaBusy = $false
    $script:TrState = Get-TrState
    $script:Sys = $null; $script:Presets = @(); $script:Rec = $null

    $ui.PkgText.Text = "Paket klasörü: $script:Root"
    $ui.PkgText.ToolTip = New-Tooltip $script:Root
    $ui.SideVer.Text = "PANDİK $script:LauncherVersion"
    $base = ''
    $bt = Join-Path $script:Root 'BUILD.txt'
    if (Test-Path -LiteralPath $bt) { $m = [regex]::Match([IO.File]::ReadAllText($bt), 'upstream (v[0-9.]+)'); if ($m.Success) { $base = $m.Groups[1].Value } }
    $ui.SideSub.Text = if ($base) { "larp $base tabanı" } else { 'made by WERFESR' }

    Initialize-F10Lists
    Initialize-ShaderCard
    Initialize-ControlLists
    Sync-Options
    Update-TrView
    Update-GameState
    Update-SummaryGrid
    $script:Presets = Get-Presets (Get-GpuTraits $null)
    Update-Presets
    Initialize-Sessions
    Update-PlaytimeView
    Update-GameCheckView
    Update-HealthView
    Update-RuntimeView
    Update-PlayFooter
    if ($script:HasRuntimes) { Update-CacheInfo }
    Update-Dirty
    $ui.FootText.Text = ("PANDİK {0}   ·   made by WERFESR   ·   şema: {1}" -f $script:LauncherVersion, $script:Schema.Source)

    # --- olaylar
    $ui.BtnNvFix.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-NvHeapFix } })
    $ui.BtnTdrFix.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-TdrFix } })
    $ui.BtnCacheClean.Add_Click({ param($snd, $ea) Invoke-Guard { Start-CacheClean } })
    $ui.BtnHealthRefresh.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (-not $script:AnaBusy) { $script:Sys = $null; Update-HealthView; Start-Analysis } } })
    $ui.BtnLogs.Add_Click({ param($snd, $ea) Invoke-Guard {
        $r = Export-Logs
        Set-Status ("Loglar kaydedildi: {0} ({1} dosya). Bu zip'i gönder." -f (Split-Path $r.Path -Leaf), $r.Count) 'ok'
        try { Start-Process explorer.exe ('/select,"' + $r.Path + '"') } catch { } } })
    $ui.BtnLogDir.Add_Click({ param($snd, $ea) Invoke-Guard {
        $d = Join-Path $script:Root 'logs'
        if (-not (Test-Path -LiteralPath $d)) { Set-Status 'Henüz log yok: oyun bir kez açılınca logs klasörü oluşur.' 'warn'; return }
        Start-Process explorer.exe ('"' + $d + '"') } })
    $ui.BtnPlay.Add_Click({ param($snd, $ea) Invoke-Guard { Start-Game $(if ([string]$script:St.OptCur['console'] -eq 'x') { 'x' } else { 's' }) } })
    foreach ($rb in 'QcS', 'QcX') {
        $ui[$rb].Add_Checked({ param($snd, $ea) if ($script:Loading) { return } Invoke-Guard {
            Set-OptNow 'console' ([string]$snd.Tag)
            Set-Status ("Konsol profili: Series {0}. Oyna bununla başlatır." -f ([string]$snd.Tag).ToUpperInvariant()) 'info' } })
    }
    if ($script:HasMods) { Register-ModEvents }
    $ui.BtnAllSettings.Add_Click({ param($snd, $ea) $script:UI.Tabs.SelectedIndex = 2 })
    $ui.QcRt.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel -and [string]$sel.Tag -ne 'custom' -and [string]$sel.Tag -ne (Get-RtPresetNow)) { Set-RtPreset ([string]$sel.Tag) } } })
    $ui.QcAniso.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'anisotropy16' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.QcFgLat.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'fg_low_latency' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.QcPipeWait.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'short_pipeline_wait' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.QcRr.Add_Click({ param($snd, $ea) Invoke-Guard {
        Set-F10Value 'ray_reconstruction' $(if ($snd.IsChecked) { 'on' } else { 'off' })
        if ($snd.IsChecked -and [string]$script:St.F10Cur['upscaler'] -ne 'dlss') { Set-Status "Ray Reconstruction yalnız DLSS ile çalışır: Ayarlar > Grafik > Görüntü yükseltici = dlss yap (Kaydet'e basınca yazılır)." 'warn' } } })
    $ui.BtnPkgOpen.Add_Click({ param($snd, $ea) Invoke-Guard { Start-Process explorer.exe ('"' + $script:Root + '"') } })
    $ui.QcMfg.Add_Click({ param($snd, $ea) Invoke-Guard { Set-MfgEnabled ([bool]$snd.IsChecked) } })
    $ui.MfgOn.Add_Click({ param($snd, $ea) Invoke-Guard { Set-MfgEnabled ([bool]$snd.IsChecked) } })
    $ui.Int8On.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Int8Enabled ([bool]$snd.IsChecked) } })
    $ui.NrOn.Add_Click({ param($snd, $ea) Invoke-Guard { Set-NrEnabled ([bool]$snd.IsChecked) } })
    $ui.UpOn.Add_Click({ param($snd, $ea) Invoke-Guard { Set-UpliftEnabled ([bool]$snd.IsChecked) } })
    $ui.NrScale.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading -or -not $snd.SelectedItem) { return }
        Invoke-Guard { Set-OptNow 'neural_rendering_scale' ([string]$snd.SelectedItem.Tag); Set-Status ("Yerleşik DLSS 5 model boyutu: {0}" -f $snd.SelectedItem.Content) 'ok' } })
    $ui.BtnVerCheck.Add_Click({ param($snd, $ea) Invoke-Guard { Start-VersionCheck -Manual } })
    $ui.BtnLogFix.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-LogFix } })
    if (-not $script:HasCozum) { $ui.BtnLogFix.IsEnabled = $false }
    $ui.SideSub.Cursor = 'Hand'
    $ui.SideSub.Add_MouseLeftButtonUp({ param($snd, $ea) if ($script:PandikUpdate) { $script:UI.Tabs.SelectedIndex = 5 } })
    $ui.BtnVerUpdate.Add_Click({ param($snd, $ea) Invoke-Guard { Start-VersionInstall $script:PandikUpdate } })
    $ui.BtnInt8Get.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $r = Show-Dialog 'DLSS INT8 indir' 'GitHub''dan sdli1995/dlssg_for_sm86 0.4.3-bugfix2 paketi indirilecek. Zip''in ve içinden çıkan 9 dosyanın SHA-256''sı (VODKA''nın doğruladığı değerler) kontrol edilir, bin\dlss-int8 içine konur. Hiçbir şey çalıştırılmaz.' @() @('İndir', 'Vazgeç')
        if ($r -ne 0) { return }
        Set-Status 'DLSS INT8 indiriliyor...' 'info'
        Start-RuntimeJob 'Install-Int8 $args[0] $args[1]' @($script:BinDir, [long[]]@(0, 0)) {
            param($res, $err)
            if ($err) { Set-Status ("DLSS INT8 kurulamadı: {0}" -f $err) 'err'; Write-Log "int8 kur: $err"; Update-RuntimeView; return }
            Update-RuntimeView
            Set-Status ("DLSS INT8 {0} kuruldu ve doğrulandı. Açmak için anahtarı aç." -f $res) 'ok'
        } } })
    $ui.BtnInt8Remove.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $r = Show-Dialog 'DLSS INT8''i kaldır' 'bin\dlss-int8 klasörü silinecek ve DLSS INT8 kare üretimi kapanacak.' @() @('Kaldır', 'Vazgeç')
        if ($r -ne 0) { return }
        if ([string]$script:St.OptCur['dlss_int8'] -eq '1') { Set-Int8Enabled $false }
        Remove-Int8 $script:BinDir; Update-RuntimeView; Set-Status 'DLSS INT8 kaldırıldı.' 'ok' } })
    $ui.BtnMfgGet.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        if ($script:MfgLatest) { Start-MfgInstall $script:MfgLatest } else { Start-MfgCheck -Install } } })
    $ui.BtnMfgCheck.Add_Click({ param($snd, $ea) Invoke-Guard { Start-MfgCheck } })
    $ui.BtnMfgReset.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        Reset-MfgConfig $script:BinDir; Update-RuntimeView
        Set-Status "MFG ayarları sıfırlandı: mod 'Oyuna göre' (kaç kare üretileceğini F10'daki Kare üretimi belirler), DLSS 5 kapalı." 'ok' } })
    $ui.BtnMfgRemove.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $r = Show-Dialog 'MFG Unlocker''ı kaldır' 'bin\mfg\MFGUnlocker.dll silinecek ve kare üretimi kilidi kapanacak. İstersen sonra yeniden indirirsin.' @() @('Kaldır', 'Vazgeç')
        if ($r -ne 0) { return }
        if ([string]$script:St.OptCur['mfg_unlocker'] -eq '1') { Set-MfgEnabled $false }
        Remove-Mfg $script:BinDir; Update-RuntimeView; Set-Status 'MFG Unlocker kaldırıldı.' 'ok' } })
    $ui.BtnMfgLegacy.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $m = Get-MfgInstalled $script:BinDir; Move-MfgLegacy $script:BinDir @($m.Legacy); Update-RuntimeView; Update-HealthView
        Set-Status ("Kenara alındı: {0} (.mfg-eski)." -f (@($m.Legacy) -join ', ')) 'ok' } })
    $ui.Dlss5On.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        if ($snd.IsChecked) {
            $r = Show-Dialog 'DLSS 5 çok ağır' 'Bu bilgisayarda (RTX 3060) DLSS 5 her karede ekran kartından 20-70 ms aldı: FPS yarıya iner, kare üretimi gecikmeli hissettirir, görüntü yağlı boya gibi yumuşar. Yalnızca denemek için aç; oyunda MFG menüsünden (Backspace > DLSS 5) kapatabilirsin. Dosya yine de yerinde dursun mu, açılsın mı?' @() @('Yine de aç', 'Kapalı kalsın')
            if ($r -ne 0) { $snd.IsChecked = $false; return }
        }
        $on = [bool]$snd.IsChecked
        $st = Switch-Dlss5 $script:BinDir $on
        # MFG Unlocker's own DLSS 5 switch (RTXMFG-Universal.json "dlss5") follows the launcher's.
        try { Set-Dlss5Settings $script:BinDir @{ dlss5 = ($st -eq 'on') }; Update-Dlss5Opts } catch { Write-Log "DLSS 5 ayari yazilamadi: $($_.Exception.Message)" }
        Update-RuntimeView
        if ($st -ne 'on') { Set-Status 'DLSS 5 kapalı.' 'ok'; return }
        # DLSS 5 runs through MFG Unlocker: say so, and offer to get it or turn it on.
        $mfg = Get-MfgInstalled $script:BinDir
        if ($mfg.State -ne 'on') {
            $r = Show-Dialog 'DLSS 5 için MFG Unlocker gerekli' 'DLSS 5 dosyası açıldı ama oyunda DLSS 5''i MFG Unlocker yükler; MFG Unlocker indirilmemiş. Şimdi indirilsin mi? İndirme bitince MFG Unlocker kartından açman yeter.' @() @('MFG Unlocker''ı indir', 'Sonra')
            if ($r -eq 0) { if ($script:MfgLatest) { Start-MfgInstall $script:MfgLatest } else { Start-MfgCheck -Install } }
            else { Set-Status 'DLSS 5 dosyası açık, ama MFG Unlocker indirilmeden oyunda çalışmaz.' 'warn' }
            return
        }
        if ([string]$script:St.OptCur['mfg_unlocker'] -ne '1') {
            $r = Show-Dialog 'DLSS 5 için MFG Unlocker açık olmalı' 'DLSS 5''i oyunda MFG Unlocker yükler ve şu an kapalı. Açılsın mı? (MFG Unlocker bu portta oyunu kastırabilir.)' @() @('MFG Unlocker''ı aç', 'Kapalı kalsın')
            if ($r -eq 0) { Set-MfgEnabled $true; Set-Status 'DLSS 5 ve MFG Unlocker açık: oyunda Backspace > DLSS 5.' 'ok' }
            else { Set-Status 'DLSS 5 dosyası açık, ama MFG Unlocker kapalıyken oyunda çalışmaz.' 'warn' }
            return
        }
        Set-Status 'DLSS 5 açık: oyunda Backspace > DLSS 5.' 'ok' } })
    $ui.BtnDlss5Get.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $r = Show-Dialog 'DLSS 5 indir' 'DLSS Unlocked''ın GitHub sürümünden yalnızca nvngx_dlssnr.dll alınır (yaklaşık 190 MB indirilir, 745 MB''lık zip''in tamamı değil). Dosya zip''teki CRC ile, kontrol edilmiş sürümde SHA-256 ile doğrulanır ve kapalı olarak bin\mfg içine konur.' @() @('İndir', 'Vazgeç')
        if ($r -ne 0) { return }
        if ($script:DlssuLatest) { Start-Dlss5Download $script:DlssuLatest } else { Start-Dlss5Check -ThenDownload } } })
    $ui.BtnDlss5Find.Add_Click({ param($snd, $ea) Invoke-Guard {
        Set-Status 'nvngx_dlssnr.dll aranıyor...' 'info'
        [Windows.Input.Mouse]::OverrideCursor = [Windows.Input.Cursors]::Wait
        try { $found = @(Find-Dlss5Dll) } finally { [Windows.Input.Mouse]::OverrideCursor = $null }
        if (-not $found.Count) { Set-Status 'nvngx_dlssnr.dll bulunamadı (İndirilenler, Masaüstü, Belgeler). "Dosya seç..." ile göster.' 'warn'; return }
        $r = Show-Dialog 'DLSS 5 dosyası bulundu' 'Bu dosya bin\mfg içine kopyalansın mı?' @($found[0]) @('Kopyala', 'Vazgeç')
        if ($r -eq 0) { Invoke-Dlss5Install $found[0] } } })
    $ui.BtnDlss5Pick.Add_Click({ param($snd, $ea) Invoke-Guard {
        $d = New-Object Windows.Forms.OpenFileDialog
        $d.Title = 'nvngx_dlssnr.dll dosyasını seç'; $d.Filter = 'DLSS 5 (nvngx_dlssnr.dll)|nvngx_dlssnr.dll'
        if ($d.ShowDialog() -eq 'OK') { Invoke-Dlss5Install $d.FileName } } })
    $ui.BtnDlss5Remove.Add_Click({ param($snd, $ea) Invoke-Guard {
        if (Test-RuntimeBusy) { return }
        $s5 = Get-Dlss5State $script:BinDir
        if ($s5.State -ne 'none') { Remove-Item -LiteralPath $s5.Path -Force }
        Remove-Item -LiteralPath (Join-Path $script:BinDir 'mfg\dlss5-surum.txt') -Force -ErrorAction SilentlyContinue
        Update-RuntimeView; Set-Status 'DLSS 5 dosyası bin\mfg''den silindi (asıl kopyan yerinde).' 'ok' } })
    $ui.BtnLogRefresh.Add_Click({ param($snd, $ea) Invoke-Guard { Update-LogView } })
    $ui.Tabs.Add_SelectionChanged({ param($snd, $ea)
        if ($ea.OriginalSource -ne $snd) { return }
        Invoke-Guard { switch ($snd.SelectedIndex) { 3 { Update-RuntimeView; Update-TrainerView } 4 { Update-LogView } } } })
    $ui.BtnTrKur.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-TrButton 'kur' } })
    $ui.BtnTrKaldir.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-TrButton 'kaldir' } })
    if ($script:HasTrainer) {
        $ui.TrainerOn.Add_Click({ param($snd, $ea) Invoke-Guard { Set-TrainerValue 'enabled' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
        $ui.TrainerAdmin.Add_Click({ param($snd, $ea) Invoke-Guard { Set-TrainerValue 'admin' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
        $ui.BtnTrainerInj.Add_Click({ param($snd, $ea) Invoke-Guard {
            $d = New-Object Windows.Forms.OpenFileDialog
            $d.Title = 'Enjektörü seç'; $d.Filter = 'Enjektör (*.exe;*.bat;*.cmd)|*.exe;*.bat;*.cmd'
            if ($d.ShowDialog() -eq 'OK') { Set-TrainerValue 'injector' $d.FileName } } })
        $ui.BtnTrainerDll.Add_Click({ param($snd, $ea) Invoke-Guard {
            $d = New-Object Windows.Forms.OpenFileDialog
            $d.Title = 'Trainer DLL''ini seç'; $d.Filter = 'Trainer (*.dll)|*.dll'
            if ($d.ShowDialog() -eq 'OK') { Set-TrainerValue 'dll' $d.FileName } } })
        $ui.BtnTrainerDllClear.Add_Click({ param($snd, $ea) Invoke-Guard { Set-TrainerValue 'dll' '' } })
        $ui.TrainerDelay.Add_LostFocus({ param($snd, $ea) Invoke-Guard {
            $v = $snd.Text.Trim(); $n = 0
            if ([int]::TryParse($v, [ref]$n) -and $n -ge 5 -and $n -le 600) { if ($v -ne (Read-TrainerConfig $script:Root)['delay']) { Set-TrainerValue 'delay' ([string]$n) } }
            else { Set-Status 'Bekleme 5 ile 600 saniye arası bir sayı olmalı.' 'warn'; Update-TrainerView } } })
        $ui.TrainerArgs.Add_LostFocus({ param($snd, $ea) Invoke-Guard {
            $v = $snd.Text.Trim()
            if ($v -ne (Read-TrainerConfig $script:Root)['args']) { Set-TrainerValue 'args' $v } } })
    }
    $ui.BtnSumMore.Add_Click({ param($snd, $ea) $script:UI.SysCard.BringIntoView() })
    $ui.BtnRecApply.Add_Click({ param($snd, $ea) Invoke-Guard { Invoke-PresetFlow ([string]$snd.Tag) } })
    $ui.BtnSave.Add_Click({ param($snd, $ea) Invoke-Guard { [void](Save-All) } })
    $ui.BtnRevert.Add_Click({ param($snd, $ea) Invoke-Guard { Undo-All } })
    Register-ControlEvents
    foreach ($rb in 'Fr30', 'Fr40', 'Fr60') {
        $ui[$rb].Add_Checked({ param($snd, $ea) if ($script:Loading) { return } Invoke-Guard { Set-Opt 'frame_rate' ([string]$snd.Tag) } })
    }
    $ui.OptMK.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'mouse_keyboard' $(if ($snd.IsChecked) { '1' } else { '0' }); $script:UI.OptPromptsNote.Text = Get-PromptsNote $script:St.OptCur } })
    $coopChanged = {
        if ($script:Loading) { return }
        Invoke-Guard {
            $u = $script:UI; $sel = $u.CoopMode.SelectedItem; $mode = if ($sel) { [string]$sel.Tag } else { 'off' }
            $v = Join-Coop $mode $u.CoopAddress.Text $u.CoopPort.Text
            $u.CoopAddress.IsEnabled = ($mode -eq 'join'); $u.CoopPort.IsEnabled = ($mode -in 'host', 'join')
            if ($mode -eq 'join' -and -not $u.CoopAddress.Text.Trim()) { $u.CoopNote.Text ='Host''un adresini yaz (örnek: Radmin VPN''deki 26.x.x.x adresi).'; return }
            if (Test-OptValue 'coop' $v) { Set-Opt 'coop' $v; $u.CoopNote.Text = Get-CoopNote (Split-Coop $v) }
            else { Set-Status "Co-op ayarı geçersiz: $v (adres harf, rakam, nokta, tire; port 1-65535)" 'err' }
        }
    }
    $ui.CoopMode.Add_SelectionChanged($coopChanged)
    $ui.CoopAddress.Add_LostFocus($coopChanged)
    $ui.CoopPort.Add_LostFocus($coopChanged)
    $ui.OptSunFloor.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'rt_sun_shadow_floor' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.OptRangeFix.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'range_allocator_fix' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    Initialize-PerfOpts
    Initialize-ShOpts
    Hide-DeadSettings
    Initialize-Dlss5Opts
    $ui.OptWatchdog.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'title_watchdog' $(if ($snd.IsChecked) { '0' } else { '1' }) } })
    foreach ($d in $script:MsDefs) {
        $ui['Ms_' + $d.Key].Tag = $d.Key
        $ui['Ms_' + $d.Key].Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
            Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { $k = [string]$snd.Tag; $script:St.MsCur[$k] = [string]$sel.Tag; Update-Dirty
                Set-Status ("{0} -> {1} (Kaydet'e basınca yazılır)" -f $k, [string]$sel.Content) 'info' } } })
    }
    $ui.OptMipBias.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt 'mip_bias' ([string]$sel.Tag) } } })
    $ui.OptDlssPreset.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt 'dlss_preset' ([string]$sel.Tag) } } })
    $ui.OptRecThreads.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt 'recording_threads' ([string]$sel.Tag) } } })
    $ui.OptPrompts.Add_SelectionChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard { $sel = $snd.SelectedItem; if ($sel) { Set-Opt 'button_prompts' ([string]$sel.Tag); $script:UI.OptPromptsNote.Text = Get-PromptsNote $script:St.OptCur } } })
    $ui.OptInv.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'mouse_invert_y' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.OptFull.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'fullscreen' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.OptMenu.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'werfesr_menu' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.OptTr.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'tr_patch_update' $(if ($snd.IsChecked) { '1' } else { '0' }) } })
    $ui.SensDefault.Add_Click({ param($snd, $ea) Invoke-Guard {
        if ($snd.IsChecked) { Set-Opt 'mouse_sensitivity' 'default' }
        else { Set-Opt 'mouse_sensitivity' (Format-Sens 0.0015) }
        Sync-Options } })
    $ui.SensSlider.Add_ValueChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard {
            if ($script:UI.SensDefault.IsChecked) { return }
            $v = [math]::Round($snd.Value) / 10000.0
            $script:UI.SensVal.Text = Format-Sens $v
            Set-Opt 'mouse_sensitivity' (Format-Sens $v) } })
    $ui.CacheBrowse.Add_Click({ param($snd, $ea) Invoke-Guard {
        $d = New-Object Windows.Forms.FolderBrowserDialog
        $d.Description = 'Cache klasörünü seç (SSD tercih et). Önce şimdiki cache klasörünün içini buraya kopyalamayı unutma.'
        $d.ShowNewFolderButton = $true
        if ($d.ShowDialog() -eq 'OK' -and $d.SelectedPath) {
            $p = $d.SelectedPath.TrimEnd('\')
            if ($p -match '^[A-Za-z]:$') { $p += '\' }
            if (-not (Test-OptValue 'cache_dir' $p)) { Set-Status "Bu klasör kullanılamaz: $p" 'err'; return }
            $script:St.OptCur['cache_dir'] = $p
            Sync-Options; Update-Dirty
            Set-Status "Cache klasörü: $p  - Önce eski cache klasörünün içini oraya kopyala, sonra Kaydet." 'warn'
        } } })
    $ui.CacheDefault.Add_Click({ param($snd, $ea) Invoke-Guard { Set-Opt 'cache_dir' 'default'; Sync-Options } })
    $ui.CacheOpen.Add_Click({ param($snd, $ea) Invoke-Guard {
        $p = [string]$script:St.OptCur['cache_dir']
        if ($p -ceq 'default') { $p = Join-Path $script:Root 'cache' }
        if (Test-Path -LiteralPath $p) { Start-Process explorer.exe -ArgumentList ('"{0}"' -f $p) }
        else { Set-Status "Klasör henüz yok: $p" 'warn' } } })
    $ui.BudgetText.Add_TextChanged({ param($snd, $ea) if ($script:Loading) { return }
        Invoke-Guard {
            $t = $snd.Text.Trim()
            if (Test-OptValue 'stream_budget' $t) {
                $script:St.Invalid.Remove('stream_budget')
                $snd.BorderBrush = $script:Win.FindResource('FieldBorder'); $script:UI.BudgetMsg.Text = ''
                $script:St.OptCur['stream_budget'] = $t; Update-Dirty
            } else {
                $script:St.Invalid['stream_budget'] = $true
                $snd.BorderBrush = $script:Win.FindResource('Pink')
                $script:UI.BudgetMsg.Text = 'Geçersiz: "default" ya da 100 ile 999999 arası bir sayı (MB) yaz.'
            } } })
    foreach ($bn in 'BudgetTier', 'BudgetDefault', 'Budget2000', 'Budget3000', 'Budget4000') {
        $ui[$bn].Add_Click({ param($snd, $ea) Invoke-Guard { $script:UI.BudgetText.Text = [string]$snd.Tag } })
    }
    $ui.SysRefresh.Add_Click({ param($snd, $ea) Invoke-Guard { Start-Analysis } })
    $ui.SysCopy.Add_Click({ param($snd, $ea) Invoke-Guard {
        [Windows.Clipboard]::SetText((Format-SystemReport $script:Sys) -join "`r`n"); Set-Status 'Sistem raporu panoya kopyalandı.' 'ok' } })

    $w.Add_PreviewKeyDown({ param($snd, $ea)
        if ($ea.Key -eq 'S' -and ([Windows.Input.Keyboard]::Modifiers -band [Windows.Input.ModifierKeys]::Control)) {
            $ea.Handled = $true; Invoke-Guard { [void](Save-All) } } })
    $w.Add_Closing({ param($snd, $ea)
        if ($script:ClosingForGame) { return }
        if (Test-JobWriting 'Yine de kapat') { $ea.Cancel = $true; return }
        if ($script:SdMode -and $script:SdMode -ne 'look') {
            $r = Show-Dialog 'Shader''lar hazırlanıyor' 'Pencereyi kapatınca hazırlama arkada sürebilir; launcher''ı yeniden açınca kaldığı yeri gösterir.' @() @('Arkada sürsün', 'Durdur', 'Vazgeç')
            if ($r -eq 1) { [void](Stop-ShaderWork) } elseif ($r -ne 0) { $ea.Cancel = $true; return }
        }
        $ch = Get-Changes
        if ($ch.Count -gt 0) {
            $r = Show-Dialog 'Kaydedilmemiş değişiklikler' ("{0} değişiklik kaydedilmedi. Ne yapalım?" -f $ch.Count) @() @('Kaydet ve çık', 'Kaydetmeden çık', 'Vazgeç')
            if ($r -eq 0) { if (-not (Save-All)) { $ea.Cancel = $true } }
            elseif ($r -ne 1) { $ea.Cancel = $true }
        } })
    return $w
}

function Save-Png($Visual, [string]$Path, [int]$W, [int]$H) {
    $Visual.Measure((New-Object Windows.Size $W, $H))
    $Visual.Arrange((New-Object Windows.Rect 0, 0, $W, $H))
    $Visual.UpdateLayout()
    $d = [Windows.Threading.Dispatcher]::CurrentDispatcher
    $d.Invoke([Action]{}, [Windows.Threading.DispatcherPriority]::Background)
    $Visual.UpdateLayout()
    $bmp = New-Object Windows.Media.Imaging.RenderTargetBitmap $W, $H, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
    $bmp.Render($Visual)
    $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder
    $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
    $fs = [IO.File]::Create($Path)
    try { $enc.Save($fs) } finally { $fs.Close() }
}

function Invoke-RenderPng([string]$OutDir) {
    if (-not (Test-Path -LiteralPath $OutDir)) { [void](New-Item -ItemType Directory -Path $OutDir -Force) }
    $w = Build-MainWindow
    Write-Host 'Sistem analizi (render icin eszamanli)...'
    Set-SystemResult (Get-SystemInfo -Root $script:Root -CacheDir ([string]$script:St.OptCur['cache_dir']))
    $root = $w.Content
    $W = 1240; $H = 820
    # bazi satirlari "degismis" gostermek icin
    $script:St.F10Cur['upscaler'] = 'dlss'; Update-F10Row 'upscaler'; Update-Dirty
    Set-Status 'Değişti: Görüntü yükseltici -> dlss (Kaydet''e basınca yazılır)' 'info'
    # Ayarlar'ın sekmeleri: önce şemanın sayfaları (Grafik, Oyun, Gelişmiş), sonra launcher'ın kendi sekmeleri.
    $pages = @(@(0, -1, 'oyna'), @(1, -1, 'pc-kurulumu'))
    $k = 0
    foreach ($s in (Get-Sheets)) { $pages += , @(2, $k, "ayarlar-$($s.Id)"); $k++ }
    $kon = $k; $pages += , @(2, $kon, 'ayarlar-kontroller'); $pages += , @(2, ($kon + 1), 'ayarlar-motor'); $pages += , @(2, ($kon + 2), 'ayarlar-paket')
    $pages += @(@(3, -1, 'calisma'), @(4, -1, 'konsol'), @(5, -1, 'surumler'), @(6, -1, 'basarimlar'), @(7, -1, 'mods'), @(8, -1, 'mod-dosyalari'))
    $n = 0
    foreach ($pg in $pages) {
        $n++
        $script:UI.Tabs.SelectedIndex = $pg[0]
        if ($pg[1] -ge 0) { $script:UI.SetTabs.SelectedIndex = $pg[1] }
        if ($pg[0] -eq 3) { Update-RuntimeView } elseif ($pg[0] -eq 4) { Update-LogView } elseif ($pg[0] -eq 6) { Update-TrophyView } elseif ($pg[0] -in 7, 8) { Update-ModView } elseif ($pg[0] -eq 5) { if ($script:HasVersions) { try { $script:Releases = @(Get-PandikReleases); $script:PandikUpdate = Find-PandikUpdate $script:Releases (Get-InstalledTag) } catch { } }; Update-VersionView }
        $p = Join-Path $OutDir ("{0}-{1}.png" -f $n, $pg[2]); Save-Png $root $p $W $H; Write-Host "  $p"
    }
    foreach ($pg in @(@(0, -1, 'oyna-uzun'), @(1, -1, 'pc-kurulumu-uzun'), @(2, 0, 'ayarlar-graphics-uzun'), @(2, ($kon + 1), 'ayarlar-motor-uzun'), @(2, ($kon + 2), 'ayarlar-paket-uzun'), @(3, -1, 'calisma-uzun'))) {
        $script:UI.Tabs.SelectedIndex = $pg[0]
        if ($pg[1] -ge 0) { $script:UI.SetTabs.SelectedIndex = $pg[1] }
        $p = Join-Path $OutDir ("{0}.png" -f $pg[2]); Save-Png $root $p $W 2200; Write-Host "  $p"
    }
    # kucuk pencere (en kucuk boyut)
    $script:UI.Tabs.SelectedIndex = 0
    $p = Join-Path $OutDir 'oyna-1100x700.png'; Save-Png $root $p 1100 700; Write-Host "  $p"
    # oyun acik hali
    $u = $script:UI
    # diyaloglar
    $plan = Get-PresetPlan 'weak'
    $dlg = New-DialogWindow 'Hazır ayarı uygula' ("Zayıf bilgisayar: {0} ayar değişecek." -f $plan.Result.Changes.Count) (Get-PresetLines $plan) @('Uygula ve kaydet', 'Vazgeç')
    $dc = $dlg.Content
    $dc.Measure((New-Object Windows.Size 640, 2000)); $sz = $dc.DesiredSize
    $p = Join-Path $OutDir 'dialog-hazir-ayar.png'; Save-Png $dc $p ([int]$sz.Width) ([int]$sz.Height); Write-Host "  $p"
    $q = Get-LevelQuestion $(if ((Get-LevelNow) -eq 4) { 3 } else { 4 })
    if ($q) {
        $dc = (New-DialogWindow $q.Title $q.Text $q.Points @('Evet, uygula', 'Vazgeç')).Content
        $dc.Measure((New-Object Windows.Size 640, 2000)); $sz = $dc.DesiredSize
        $p = Join-Path $OutDir 'dialog-seviye.png'; Save-Png $dc $p ([int]$sz.Width) ([int]$sz.Height); Write-Host "  $p"
    }
    $cap = New-CaptureWindow 'MoveUp' 'Ileri yuru / surus (sol cubuk)'
    $cc = $cap.Content
    $cc.Measure((New-Object Windows.Size 560, 2000)); $sz = $cc.DesiredSize
    $p = Join-Path $OutDir 'dialog-tus-ata.png'; Save-Png $cc $p ([int]$sz.Width) ([int]$sz.Height); Write-Host "  $p"
    return 0
}

# =====================================================================================================
#  BASLAT
# =====================================================================================================
if ($AsLibrary) { return }
$script:Schema = Import-Schema
if ($script:Schema) { Initialize-KeyCanon; Set-CtlMode }
if (-not $script:Schema) {
    [void][Windows.MessageBox]::Show("Oyunun ayar şeması okunamadı.`n`n$($script:BinDir)\GTA6.exe schema çalışmadı ve bin\schema.cache.json yok.`nPaketi eksiksiz çıkardığından emin ol.", 'PANDİK başlatıcı', 'OK', 'Error')
    exit 1
}
if (-not (Test-Path -LiteralPath $script:OptPath) -and (Test-Path -LiteralPath $script:OptDefaultPath)) {
    try { Copy-Item -LiteralPath $script:OptDefaultPath -Destination $script:OptPath } catch { Write-Log "options.ini olusturulamadi: $($_.Exception.Message)" }
}
Initialize-State

if ($RenderPng) {
    $code = Invoke-RenderPng $RenderPng
    exit $code
}

[void](Build-MainWindow)
try {
    [Windows.Threading.Dispatcher]::CurrentDispatcher.add_UnhandledException({ param($snd, $ea) Write-Log ('Yakalanmamis hata: ' + $ea.Exception.Message); $ea.Handled = $true })
} catch { }
$script:Win.Add_ContentRendered({ Invoke-Guard { if (-not $script:AnaBusy -and -not $script:Sys) { Start-Analysis } } })
$script:Win.Add_ContentRendered({ Invoke-Guard { Start-StartupCheck } })
$script:Win.Add_ContentRendered({ Invoke-Guard { Start-ShaderCheck } })
$script:Win.Add_ContentRendered({ Invoke-Guard { Update-VersionView; Start-VersionCheck } })
$script:Win.Add_ContentRendered({ Invoke-Guard { Update-TrophyView } })
$script:Win.Add_ContentRendered({ Invoke-Guard { Update-ModView } })
$gameTimer = New-Object Windows.Threading.DispatcherTimer
$gameTimer.Interval = [TimeSpan]::FromSeconds(3)
$gameTimer.Add_Tick({ Invoke-Guard { Update-GameState } })
$gameTimer.Start()
[void]$script:Win.ShowDialog()
$gameTimer.Stop()
