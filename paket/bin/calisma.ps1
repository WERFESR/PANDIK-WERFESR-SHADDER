# PANDIK launcher: the "Calisma dosyalari" (runtimes) page - what the program loads beside GTA6.exe, and the
# two optional unlockers the player turns on there. Dot-sourced by launcher.ps1; ASCII only (PowerShell 5.1).
#
#   bin\mfg\MFGUnlocker.dll   MFG Unlocker (github.com/dashdogy/MFG-Unlocker), downloaded from its GitHub release
#                             and checked against a known SHA-256 (or the digest GitHub gives for the asset).
#                             launch.ps1 hands it to the program (LARP_MFG_UNLOCKER_DLL) when options.ini says
#                             mfg_unlocker = 1; the program loads it before NVIDIA Streamline.
#   bin\mfg\nvngx_dlssnr.dll  DLSS 5 (neural rendering) for MFG Unlocker's DLSS 5 tab. Never downloaded and never
#                             shipped: the player's own copy is copied in (found on the PC or picked by hand).
#                             Off = renamed to nvngx_dlssnr.dll.kapali.
#   bin\streamline\           NVIDIA Streamline 2.14.16 (MIT), shipped in the package: DLSS frame generation
#                             goes through it when MFG Unlocker is on.

$script:MfgRepo = 'dashdogy/MFG-Unlocker'
# Release zip SHA-256 values checked by hand; newer releases are checked against GitHub's own asset digest.
$script:MfgKnownZip = @{ 'v1.7.3' = '004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222' }
# nvngx_dlssg.dll beside them: MFG Unlocker answers Streamline's "is DLSS-G supported" only when it finds the provider
# there at slInit (in bin\dlss alone it was found a minute later and frame generation stayed off).
$script:StreamlineFiles = @('sl.interposer.dll', 'sl.common.dll', 'sl.dlss_g.dll', 'sl.reflex.dll', 'sl.pcl.dll', 'nvngx_dlssg.dll')

function Get-FileProduct([string]$Path) {
    try { $v = (Get-Item -LiteralPath $Path).VersionInfo; return [pscustomobject]@{ Product = [string]$v.ProductName; Version = [string]$v.ProductVersion; File = ('{0}.{1}.{2}.{3}' -f $v.FileMajorPart, $v.FileMinorPart, $v.FileBuildPart, $v.FilePrivatePart) } }
    catch { return [pscustomobject]@{ Product = ''; Version = ''; File = '' } }
}

# 'v1.7.3' / '1.7.3' / '1.7.3.5' -> [version] 1.7.3 (or $null)
function ConvertTo-MfgVersion([string]$Text) {
    if ($Text -match '(\d+)\.(\d+)\.(\d+)') { return [version]('{0}.{1}.{2}' -f $Matches[1], $Matches[2], $Matches[3]) }
    return $null
}

# What is installed: State none / on (bin\mfg\MFGUnlocker.dll); Legacy lists MFG Unlocker copies dropped
# straight into bin\ under a proxy name (version.dll ...), which would load a second copy.
function Get-MfgInstalled([string]$Bin) {
    $dll = Join-Path $Bin 'mfg\MFGUnlocker.dll'
    $legacy = @()
    foreach ($n in 'version.dll', 'dxgi.dll', 'd3d12.dll', 'dinput8.dll', 'winmm.dll') {
        $p = Join-Path $Bin $n
        if ((Test-Path -LiteralPath $p) -and ((Get-FileProduct $p).Product -match 'MFG Unlocker')) { $legacy += $n }
    }
    if (Test-Path -LiteralPath $dll) {
        $fp = Get-FileProduct $dll
        return [pscustomobject]@{ State = 'on'; Path = $dll; Version = (ConvertTo-MfgVersion $fp.Version); Legacy = $legacy }
    }
    return [pscustomobject]@{ State = 'none'; Path = $dll; Version = $null; Legacy = $legacy }
}

function Invoke-GitHubJson([string]$Url) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    return Invoke-RestMethod -Uri $Url -Headers @{ 'User-Agent' = 'PANDIK-launcher'; 'Accept' = 'application/vnd.github+json' } -TimeoutSec 20 -UseBasicParsing
}

# The newest release: Tag, Version, Url, Size, Sha256 (known value, else GitHub's digest, else '').
function Get-MfgLatest {
    $r = Invoke-GitHubJson ("https://api.github.com/repos/{0}/releases/latest" -f $script:MfgRepo)
    $asset = @($r.assets | Where-Object { $_.name -match '^MFGUnlocker-v?[0-9.]+\.zip$' }) | Select-Object -First 1
    if (-not $asset) { throw 'release has no MFGUnlocker zip' }
    $sha = $script:MfgKnownZip[[string]$r.tag_name]
    if (-not $sha -and $asset.PSObject.Properties['digest'] -and ([string]$asset.digest) -match '^sha256:([0-9a-fA-F]{64})$') { $sha = $Matches[1] }
    return [pscustomobject]@{ Tag = [string]$r.tag_name; Version = (ConvertTo-MfgVersion ([string]$r.tag_name)); Url = [string]$asset.browser_download_url; Size = [long]$asset.size; Sha256 = ([string]$sha).ToLowerInvariant() }
}

function Get-Sha256([string]$Path) { return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }

# Downloads the release zip, checks its SHA-256 and puts MFGUnlocker.dll in bin\mfg\. Nothing is replaced
# unless the check passes. Returns the installed tag.
function Install-Mfg([string]$Bin, $Latest) {
    if (-not $Latest.Sha256) { throw 'no checksum for this release: not installed' }
    if ($Latest.Url -notmatch '^https://github\.com/dashdogy/MFG-Unlocker/releases/download/') { throw "unexpected download address: $($Latest.Url)" }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('pandik-mfg-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Path $tmp)
    try {
        $zip = Join-Path $tmp 'mfg.zip'
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $old = $ProgressPreference; $ProgressPreference = 'SilentlyContinue'
        try { Invoke-WebRequest -Uri $Latest.Url -OutFile $zip -UseBasicParsing -TimeoutSec 120 -Headers @{ 'User-Agent' = 'PANDIK-launcher' } } finally { $ProgressPreference = $old }
        $got = Get-Sha256 $zip
        if ($got -ne $Latest.Sha256) { throw "checksum mismatch: $got" }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $za = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $entry = @($za.Entries | Where-Object { $_.Name -ieq 'MFGUnlocker.dll' }) | Select-Object -First 1
            if (-not $entry) { throw 'zip has no MFGUnlocker.dll' }
            $dir = Join-Path $Bin 'mfg'
            if (-not (Test-Path -LiteralPath $dir)) { [void](New-Item -ItemType Directory -Path $dir) }
            $new = Join-Path $dir 'MFGUnlocker.dll.yeni'
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $new, $true)
        } finally { $za.Dispose() }
        $dest = Join-Path $dir 'MFGUnlocker.dll'
        Move-Item -LiteralPath $new -Destination $dest -Force
        [IO.File]::WriteAllText((Join-Path $dir 'surum.txt'), ("{0}`r`nzip sha256 {1}`r`n{2}`r`n" -f $Latest.Tag, $Latest.Sha256, $Latest.Url))
        return $Latest.Tag
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

function Remove-Mfg([string]$Bin) {
    $dir = Join-Path $Bin 'mfg'
    foreach ($n in 'MFGUnlocker.dll', 'surum.txt') { Remove-Item -LiteralPath (Join-Path $dir $n) -Force -ErrorAction SilentlyContinue }
}

# A legacy proxy copy (bin\version.dll ...) is set aside, not deleted: <name>.mfg-eski.
function Move-MfgLegacy([string]$Bin, [string[]]$Names) {
    foreach ($n in $Names) {
        $p = Join-Path $Bin $n
        if (Test-Path -LiteralPath $p) { Move-Item -LiteralPath $p -Destination ($p + '.mfg-eski') -Force }
    }
}

# DLSS 5: State none / on / off, with the file's version.
function Get-Dlss5State([string]$Bin) {
    $on = Join-Path $Bin 'mfg\nvngx_dlssnr.dll'
    $off = $on + '.kapali'
    if (Test-Path -LiteralPath $on) { return [pscustomobject]@{ State = 'on'; Path = $on; Version = (Get-FileProduct $on).File } }
    if (Test-Path -LiteralPath $off) { return [pscustomobject]@{ State = 'off'; Path = $off; Version = (Get-FileProduct $off).File } }
    return [pscustomobject]@{ State = 'none'; Path = $on; Version = '' }
}

function Get-DownloadsDir {
    try {
        $v = (Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders' -Name '{374DE290-123F-4565-9164-39C4925E467B}' -ErrorAction Stop).'{374DE290-123F-4565-9164-39C4925E467B}'
        return [Environment]::ExpandEnvironmentVariables([string]$v)
    } catch { return (Join-Path $env:USERPROFILE 'Downloads') }
}

# Looks for the player's nvngx_dlssnr.dll in the usual places (downloads, desktop, documents), a few folders
# deep; newest first. Only file names are compared; nothing is run or opened.
function Find-Dlss5Dll {
    $roots = @((Get-DownloadsDir), [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('MyDocuments')) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique
    $found = New-Object System.Collections.ArrayList
    foreach ($r in $roots) {
        foreach ($f in @(Get-ChildItem -LiteralPath $r -Filter 'nvngx_dlssnr.dll' -File -Recurse -Depth 4 -ErrorAction SilentlyContinue)) { [void]$found.Add($f) }
    }
    return @($found | Sort-Object LastWriteTime -Descending | ForEach-Object { $_.FullName })
}

function Install-Dlss5([string]$Bin, [string]$Source) {
    if ((Split-Path $Source -Leaf) -ine 'nvngx_dlssnr.dll') { throw 'not nvngx_dlssnr.dll' }
    $dir = Join-Path $Bin 'mfg'
    if (-not (Test-Path -LiteralPath $dir)) { [void](New-Item -ItemType Directory -Path $dir) }
    $on = Join-Path $dir 'nvngx_dlssnr.dll'
    Remove-Item -LiteralPath ($on + '.kapali') -Force -ErrorAction SilentlyContinue
    Copy-Item -LiteralPath $Source -Destination $on -Force
    Remove-Item -LiteralPath (Join-Path $dir 'dlss5-surum.txt') -Force -ErrorAction SilentlyContinue
}

# ---- DLSS Unlocked (github.com/ShyVortex/dlss-unlocked): its nvngx_dlssnr.dll, taken out of the release's
# standalone zip without downloading the whole zip (745 MB): HTTP range requests read the zip's directory, then
# only that file's compressed bytes (~190 MB). The file is checked against the CRC-32 in the zip's directory
# and, for releases checked by hand, against a known SHA-256.
$script:DlssuRepo = 'ShyVortex/dlss-unlocked'
$script:DlssuKnownDll = @{ 'NR-v0.10.10' = 'cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed' }
$script:ZipPartCs = @'
using System;
using System.IO;
using System.IO.Compression;
using System.Net;
public static class PandikZipPart {
    static uint[] table;
    static uint[] Table() {
        if (table != null) return table;
        var t = new uint[256];
        for (uint i = 0; i < 256; i++) { uint c = i; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? 0xEDB88320u ^ (c >> 1) : c >> 1; t[i] = c; }
        table = t; return t;
    }
    static HttpWebRequest Req(string url) {
        var r = (HttpWebRequest)WebRequest.Create(url);
        r.UserAgent = "PANDIK-launcher"; r.Timeout = 60000; r.ReadWriteTimeout = 60000;
        return r;
    }
    // The address a GitHub release download redirects to (range requests go straight there).
    public static string Resolve(string url) {
        var r = Req(url); r.AllowAutoRedirect = false;
        using (var resp = (HttpWebResponse)r.GetResponse()) {
            int code = (int)resp.StatusCode;
            if (code >= 300 && code < 400) { var loc = resp.Headers["Location"]; if (String.IsNullOrEmpty(loc)) throw new Exception("redirect without Location"); return loc; }
            return url;
        }
    }
    public static byte[] Range(string url, long from, long to) {
        var r = Req(url); r.AddRange(from, to);
        using (var resp = (HttpWebResponse)r.GetResponse()) {
            if ((int)resp.StatusCode != 206) throw new Exception("the server does not give parts of the file (" + (int)resp.StatusCode + ")");
            using (var s = resp.GetResponseStream()) using (var ms = new MemoryStream()) {
                s.CopyTo(ms); var b = ms.ToArray();
                if (b.Length != to - from + 1) throw new Exception("short read");
                return b;
            }
        }
    }
    // Downloads bytes from..to into a file; progress[0] counts the bytes so far.
    public static void RangeToFile(string url, long from, long to, string path, long[] progress) {
        var r = Req(url); r.AddRange(from, to);
        using (var resp = (HttpWebResponse)r.GetResponse()) {
            if ((int)resp.StatusCode != 206) throw new Exception("the server does not give parts of the file (" + (int)resp.StatusCode + ")");
            using (var s = resp.GetResponseStream()) using (var f = File.Create(path)) {
                var buf = new byte[1 << 20]; int n; long got = 0;
                while ((n = s.Read(buf, 0, buf.Length)) > 0) { f.Write(buf, 0, n); got += n; if (progress != null) progress[0] = got; }
                if (got != to - from + 1) throw new Exception("short download");
            }
        }
    }
    // Inflates (method 8) or copies (method 0) a zip entry's data into dst; returns its CRC-32 and length.
    public static uint Unpack(string src, string dst, int method, long[] outLength) {
        var t = Table(); uint crc = 0xFFFFFFFFu; long len = 0;
        using (var fs = File.OpenRead(src))
        using (Stream s = method == 8 ? (Stream)new DeflateStream(fs, CompressionMode.Decompress) : (method == 0 ? (Stream)fs : null))
        using (var o = File.Create(dst)) {
            if (s == null) throw new Exception("unsupported zip method " + method);
            var buf = new byte[1 << 20]; int n;
            while ((n = s.Read(buf, 0, buf.Length)) > 0) {
                for (int i = 0; i < n; i++) crc = t[(crc ^ buf[i]) & 0xFF] ^ (crc >> 8);
                o.Write(buf, 0, n); len += n;
            }
        }
        outLength[0] = len;
        return crc ^ 0xFFFFFFFFu;
    }
}
'@

function Initialize-ZipPart { if (-not ('PandikZipPart' -as [type])) { Add-Type -TypeDefinition $script:ZipPartCs -Language CSharp } }

# Newest DLSS Unlocked release: Tag, Url (standalone zip), Size.
function Get-DlssuLatest {
    $r = Invoke-GitHubJson ("https://api.github.com/repos/{0}/releases/latest" -f $script:DlssuRepo)
    $asset = @($r.assets | Where-Object { $_.name -match '^dlss-unlocked-standalone-.*\.zip$' }) | Select-Object -First 1
    if (-not $asset) { throw 'release has no standalone zip' }
    return [pscustomobject]@{ Tag = [string]$r.tag_name; Url = [string]$asset.browser_download_url; Size = [long]$asset.size }
}

# Reads a zip's central directory over HTTP: name -> entry (Method, Crc, CSize, USize, Offset).
function Get-RemoteZipEntry([string]$Url, [long]$Size, [string]$Name) {
    Initialize-ZipPart
    $tailLen = [long][math]::Min($Size, 65557)
    $tail = [PandikZipPart]::Range($Url, $Size - $tailLen, $Size - 1)
    $e = -1
    for ($i = $tail.Length - 22; $i -ge 0; $i--) { if ($tail[$i] -eq 0x50 -and $tail[$i + 1] -eq 0x4b -and $tail[$i + 2] -eq 5 -and $tail[$i + 3] -eq 6) { $e = $i; break } }
    if ($e -lt 0) { throw 'zip end record not found' }
    $cdSize = [long][BitConverter]::ToUInt32($tail, $e + 12); $cdOff = [long][BitConverter]::ToUInt32($tail, $e + 16)
    if ($cdOff -eq 0xFFFFFFFFL -or $cdSize -eq 0xFFFFFFFFL) { throw 'zip64 archives are not supported' }
    $cd = [PandikZipPart]::Range($Url, $cdOff, $cdOff + $cdSize - 1)
    $p = 0
    while ($p + 46 -le $cd.Length -and [BitConverter]::ToUInt32($cd, $p) -eq 0x02014b50) {
        $nl = [BitConverter]::ToUInt16($cd, $p + 28); $xl = [BitConverter]::ToUInt16($cd, $p + 30); $cl = [BitConverter]::ToUInt16($cd, $p + 32)
        $n = [Text.Encoding]::UTF8.GetString($cd, $p + 46, $nl)
        if ($n -ceq $Name) {
            $cs = [long][BitConverter]::ToUInt32($cd, $p + 20); $us = [long][BitConverter]::ToUInt32($cd, $p + 24); $off = [long][BitConverter]::ToUInt32($cd, $p + 42)
            if ($cs -eq 0xFFFFFFFFL -or $us -eq 0xFFFFFFFFL -or $off -eq 0xFFFFFFFFL) { throw 'zip64 entry not supported' }
            return [pscustomobject]@{ Method = [int][BitConverter]::ToUInt16($cd, $p + 10); Crc = [uint32][BitConverter]::ToUInt32($cd, $p + 16); CSize = $cs; USize = $us; Offset = $off }
        }
        $p += 46 + $nl + $xl + $cl
    }
    throw "$Name not in the zip"
}

# Puts the release's nvngx_dlssnr.dll in bin\mfg (keeping the on/off state); $Progress[0] = bytes downloaded,
# $Progress[1] = bytes to download. Returns the tag.
function Install-Dlss5Remote([string]$Bin, $Latest, [long[]]$Progress) {
    if ($Latest.Url -notmatch '^https://github\.com/ShyVortex/dlss-unlocked/releases/download/') { throw "unexpected download address: $($Latest.Url)" }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    Initialize-ZipPart
    $url = [PandikZipPart]::Resolve($Latest.Url)
    $en = Get-RemoteZipEntry $url $Latest.Size 'nvngx_dlssnr.dll'
    $lh = [PandikZipPart]::Range($url, $en.Offset, $en.Offset + 29)
    if ([BitConverter]::ToUInt32($lh, 0) -ne 0x04034b50) { throw 'zip local header not found' }
    $data = $en.Offset + 30 + [BitConverter]::ToUInt16($lh, 26) + [BitConverter]::ToUInt16($lh, 28)
    $dir = Join-Path $Bin 'mfg'
    if (-not (Test-Path -LiteralPath $dir)) { [void](New-Item -ItemType Directory -Path $dir) }
    $part = Join-Path $dir 'dlss5-indirme.part'; $new = Join-Path $dir 'nvngx_dlssnr.dll.yeni'
    if ($Progress) { $Progress[1] = $en.CSize }
    try {
        [PandikZipPart]::RangeToFile($url, $data, $data + $en.CSize - 1, $part, $Progress)
        $len = [long[]]@(0)
        $crc = [PandikZipPart]::Unpack($part, $new, $en.Method, $len)
        if ($len[0] -ne $en.USize) { throw "size mismatch: $($len[0])" }
        if ($crc -ne $en.Crc) { throw ('CRC mismatch: {0:X8} / {1:X8}' -f $crc, $en.Crc) }
        $known = $script:DlssuKnownDll[[string]$Latest.Tag]
        if ($known -and (Get-Sha256 $new) -ne $known) { throw 'SHA-256 does not match the checked release' }
        $state = (Get-Dlss5State $Bin).State
        $dest = Join-Path $dir $(if ($state -eq 'off') { 'nvngx_dlssnr.dll.kapali' } else { 'nvngx_dlssnr.dll' })
        if ($state -eq 'none') { $dest = Join-Path $dir 'nvngx_dlssnr.dll.kapali' }
        Move-Item -LiteralPath $new -Destination $dest -Force
        [IO.File]::WriteAllText((Join-Path $dir 'dlss5-surum.txt'), ("{0}`r`nnvngx_dlssnr.dll crc32 {1:X8}{2}`r`n{3}`r`n" -f $Latest.Tag, $en.Crc, $(if ($known) { ", sha256 $known" } else { '' }), $Latest.Url))
        return $Latest.Tag
    } finally {
        Remove-Item -LiteralPath $part, $new -Force -ErrorAction SilentlyContinue
    }
}

# The DLSS Unlocked release the copy in bin\mfg came from ('' when copied by hand).
function Get-Dlss5Tag([string]$Bin) {
    $f = Join-Path $Bin 'mfg\dlss5-surum.txt'
    if (Test-Path -LiteralPath $f) { return ([IO.File]::ReadAllLines($f) | Select-Object -First 1).Trim() }
    return ''
}

# 'NR-v0.10.10' -> [version] 0.10.10
function ConvertTo-DlssuVersion([string]$Tag) { if ($Tag -match '(\d+)\.(\d+)\.(\d+)') { return [version]('{0}.{1}.{2}' -f $Matches[1], $Matches[2], $Matches[3]) }; return $null }

# on <-> off by renaming; returns the new state.
function Switch-Dlss5([string]$Bin, [bool]$On) {
    $s = Get-Dlss5State $Bin
    $onPath = Join-Path $Bin 'mfg\nvngx_dlssnr.dll'
    if ($On -and $s.State -eq 'off') { Move-Item -LiteralPath $s.Path -Destination $onPath -Force }
    elseif (-not $On -and $s.State -eq 'on') { Move-Item -LiteralPath $onPath -Destination ($onPath + '.kapali') -Force }
    return (Get-Dlss5State $Bin).State
}

# Streamline beside the program: every file frame generation needs, or the first one missing.
function Get-StreamlineState([string]$Bin) {
    $dir = Join-Path $Bin 'streamline'
    foreach ($f in $script:StreamlineFiles) { if (-not (Test-Path -LiteralPath (Join-Path $dir $f))) { return [pscustomobject]@{ Ok = $false; Missing = $f; Version = '' } } }
    return [pscustomobject]@{ Ok = $true; Missing = ''; Version = (Get-FileProduct (Join-Path $dir 'sl.interposer.dll')).File }
}

# The rows of the runtimes list: Name, Ok, Detail (version or what is missing).
function Get-RuntimeRows([string]$Bin) {
    $rows = New-Object System.Collections.ArrayList
    $add = { param($n, $ok, $d) [void]$rows.Add([pscustomobject]@{ Name = $n; Ok = $ok; Detail = $d }) }
    $d3d = Join-Path $Bin 'D3D12\D3D12Core.dll'
    & $add 'Direct3D 12 Agility SDK' (Test-Path -LiteralPath $d3d) $(if (Test-Path -LiteralPath $d3d) { (Get-FileProduct $d3d).File } else { 'bin\D3D12\D3D12Core.dll yok' })
    $dl = Join-Path $Bin 'dlss\nvngx_dlss.dll'
    & $add 'NVIDIA DLSS' (Test-Path -LiteralPath $dl) $(if (Test-Path -LiteralPath $dl) { (Get-FileProduct $dl).File } else { 'bin\dlss\nvngx_dlss.dll yok' })
    $fg = Join-Path $Bin 'dlss\nvngx_dlssg.dll'
    & $add 'NVIDIA DLSS kare uretimi' (Test-Path -LiteralPath $fg) $(if (Test-Path -LiteralPath $fg) { (Get-FileProduct $fg).File } else { 'bin\dlss\nvngx_dlssg.dll yok' })
    $fsr = Join-Path $Bin 'fsr\amd_fidelityfx_loader_dx12.dll'
    & $add 'AMD FSR' (Test-Path -LiteralPath $fsr) $(if (Test-Path -LiteralPath $fsr) { (Get-FileProduct $fsr).File } else { 'bin\fsr yok' })
    $sl = Get-StreamlineState $Bin
    & $add 'NVIDIA Streamline' $sl.Ok $(if ($sl.Ok) { $sl.Version } else { "bin\streamline\$($sl.Missing) yok" })
    $sdl = Join-Path $Bin 'SDL3.dll'
    & $add 'SDL3 (kol destegi)' (Test-Path -LiteralPath $sdl) $(if (Test-Path -LiteralPath $sdl) { (Get-FileProduct $sdl).File } else { 'bin\SDL3.dll yok' })
    return $rows.ToArray()
}

# ---- shader cache: files an older program made and the current one never read ---------------------------------
# A file is stale when both its last write and its last read are before the current GTA6.exe was built, and the
# program has been played since (else nothing has had a chance to read it). Needs NTFS last-access updates on.
function Test-LastAccessOn {
    try {
        $v = (Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' -Name NtfsDisableLastAccessUpdate -ErrorAction Stop).NtfsDisableLastAccessUpdate
        return (([int64]$v -band 1) -eq 0)
    } catch { return $true }
}

function Find-StaleCache([string]$CacheDir, [datetime]$Cutoff) {
    $files = New-Object System.Collections.Generic.List[string]
    [long]$bytes = 0
    foreach ($sub in 'shaders', 'pipelines') {
        $d = Join-Path $CacheDir $sub
        if (-not (Test-Path -LiteralPath $d)) { continue }
        foreach ($f in [IO.Directory]::EnumerateFiles($d, '*', [IO.SearchOption]::AllDirectories)) {
            $fi = New-Object IO.FileInfo $f
            if ($fi.Directory.FullName -eq $d) { continue }   # the folder's own index files stay
            if ($fi.LastWriteTime -lt $Cutoff -and $fi.LastAccessTime -lt $Cutoff) { $files.Add($f); $bytes += $fi.Length }
        }
    }
    return [pscustomobject]@{ Files = $files.ToArray(); Bytes = $bytes }
}

function Remove-StaleCache([string[]]$Files) {
    $n = 0
    foreach ($f in $Files) { try { [IO.File]::Delete($f); $n++ } catch { } }
    return $n
}

# Windows' GPU hang timeout (TdrDelay, seconds; 2 when not set).
function Get-TdrDelay {
    try { return [int](Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name TdrDelay -ErrorAction Stop).TdrDelay } catch { return 2 }
}

# MFG Unlocker's own control file beside the program (RTXMFG-Universal.json): back to "follow the game" (the
# game's frame generation setting decides 2x-6x) with DLSS 5 off. A "fixed 1x" left there generates no frame but
# keeps frame generation's queue and pacing: only latency. Other keys stay as they are.
function Reset-MfgConfig([string]$Bin) {
    $p = Join-Path $Bin 'RTXMFG-Universal.json'
    $o = $null
    if (Test-Path -LiteralPath $p) { try { $o = Get-Content -LiteralPath $p -Raw | ConvertFrom-Json } catch { $o = $null } }
    if (-not $o) { $o = [pscustomobject]@{ version = 13 } }
    foreach ($kv in @(@('followGame', $true), @('mode', 'follow'), @('multiplier', 2), @('dlss5', $false))) {
        if ($o.PSObject.Properties[$kv[0]]) { $o.($kv[0]) = $kv[1] } else { $o | Add-Member -NotePropertyName $kv[0] -NotePropertyValue $kv[1] }
    }
    [IO.File]::WriteAllText($p, ($o | ConvertTo-Json -Compress -Depth 6), (New-Object Text.UTF8Encoding($false)))
}

# What MFG Unlocker is set to now: Mode (follow / fixed), Multiplier, Dlss5.
function Get-MfgConfig([string]$Bin) {
    $p = Join-Path $Bin 'RTXMFG-Universal.json'
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    try { $o = Get-Content -LiteralPath $p -Raw | ConvertFrom-Json } catch { return $null }
    return [pscustomobject]@{ Mode = [string]$o.mode; Multiplier = [int]$o.multiplier; Dlss5 = [bool]$o.dlss5 }
}
