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

# ---- DLSS 5 ayarlari (MFG Unlocker'in RTXMFG-Universal.json'indaki dlss5* anahtarlari) -------------------------
# Anlamlar, araliklar ve varsayilanlar MFG Unlocker'in kaynagindan (source/native/dlss5_policy.h kFields, docs/menu.md).
# Tip: b = acik/kapali, f = ondalik (Min, Max, Step), i = tam sayi, e = secenek listesi (deger|ad).
$script:Dlss5Defs = @(
    @{ G = 'Temel'; K = 'dlss5'; T = 'b'; D = $false; L = 'DLSS 5 açık'; A = 'MFG Unlocker''ın DLSS 5''i çalıştırması. Kapalıyken diğer ayarlar bir şey yapmaz.' }
    @{ G = 'Temel'; K = 'dlss5HookStage'; T = 'e'; D = 0; E = @('0|Otomatik (büyütmeden sonra)', '1|Büyütmeden önce (çizim çözünürlüğü)', '2|Büyütmeden sonra', '3|Ekrana çıkarken (arayüz dahil)'); L = 'Nerede çalışsın (Hook Method)'; A = 'DLSS 5''in görüntüye hangi aşamada uygulanacağı. Değişince DLSS 5 yeniden kurulur.' }
    @{ G = 'Temel'; K = 'dlss5Model'; T = 'e'; D = 0; E = @('0|Model A', '1|Model B', '2|Model C'); L = 'Model (stil)'; A = 'Yapay zekanın görünüm stili. Değişince DLSS 5 yeniden kurulur.' }
    @{ G = 'Temel'; K = 'dlss5Preset'; T = 'e'; D = 0; E = @('0|Sürücü seçsin', '1|Kalite (büyük ağ)', '2|Hızlı'); L = 'Ağ boyutu'; A = 'Kalite daha iyi görünür ama daha ağırdır; Hızlı ekran kartını daha az yorar.' }
    @{ G = 'Görünüm'; K = 'dlss5OverallIntensity'; T = 'f'; D = 1.0; Min = 0.0; Max = 1.0; Step = 0.05; L = 'Genel yoğunluk'; A = 'Etkinin tamamının gücü. 0: etkisiz, 1: tam.' }
    @{ G = 'Görünüm'; K = 'dlss5StructureIntensity'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Yapı (detay) yoğunluğu'; A = 'Yüzeylerdeki ince detayın ne kadar değişeceği.' }
    @{ G = 'Görünüm'; K = 'dlss5ToneIntensity'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Ton yoğunluğu'; A = 'Işık ve renk tonunun ne kadar değişeceği.' }
    @{ G = 'Görünüm'; K = 'dlss5CharacterMask'; T = 'b'; D = $true; L = 'Yüz ve ten maskesi'; A = 'Karakterlerin yüz ve tenini otomatik ayırır, onlara ayrı güç uygular.' }
    @{ G = 'Görünüm'; K = 'dlss5CharacterIntensity'; T = 'f'; D = -1.0; Min = -1.0; Max = 2.0; Step = 0.05; L = 'Yüz ve ten gücü'; A = '-1: yapı yoğunluğunu izler. Yüzler fazla değişiyorsa düşür.' }
    @{ G = 'Görünüm'; K = 'dlss5BlendStrength'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Değişim çarpanı'; A = 'Modelin değişikliğinin görüntüye ne kadar katılacağı.' }
    @{ G = 'Görünüm'; K = 'dlss5ColorStrength'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Renk gücü'; A = '0: oyunun renkleri aynen kalır, sadece parlaklık değişir.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5ResolutionScale'; T = 'f'; D = 100.0; Min = 25.0; Max = 200.0; Step = 5.0; L = 'Çözünürlük (%)'; A = 'Ağın işlediği görüntünün boyutu. Düşürmek FPS kazandırır, görüntüyü yumuşatır. Değişince DLSS 5 yeniden kurulur.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5ResolutionScaleAuto'; T = 'b'; D = $false; L = 'Çözünürlüğü otomatik düşür'; A = 'DLSS 5 çok ağır gelirse çözünürlüğü kendisi düşürür (en az %75, kaydırıcıdan yukarı çıkmaz).' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5Boost'; T = 'b'; D = $false; L = 'Yarım hız (her iki karede bir)'; A = 'Ağ her iki karede bir çalışır: maliyet yaklaşık yarıya iner, hareketli yerlerde iz kalabilir.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5BoostTolerance'; T = 'e'; D = 1; E = @('0|Sıkı', '1|Normal', '2|Gevşek'); L = 'Yarım hız toleransı'; A = 'Yarım hızda hangi değişimlerde tam karenin çalıştırılacağı.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5PassCount'; T = 'i'; D = 1; Min = 1; Max = 10; L = 'Geçiş sayısı'; A = 'Ağın üst üste kaç kez çalışacağı. Her geçiş maliyeti bir kez daha ekler. Değişince DLSS 5 yeniden kurulur.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5DownsampleFilter'; T = 'e'; D = 0; E = @('0|Alan', '1|Çift doğrusal', '2|En yakın'); L = 'Küçültme süzgeci'; A = 'Çözünürlük %100 altındayken görüntü küçültülürken.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5UpsampleFilter'; T = 'e'; D = 0; E = @('0|Çift doğrusal', '1|Çift kübik', '2|En yakın', '3|Kenar duyarlı'); L = 'Büyütme süzgeci'; A = 'Ağın sonucu ekran boyutuna büyütülürken.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5SupersampleFilter'; T = 'e'; D = 0; E = @('0|Çift doğrusal', '1|Alan'); L = 'Süper örnekleme süzgeci'; A = 'Çözünürlük %100 üstündeyken.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5ScalingDomain'; T = 'e'; D = 0; E = @('0|scRGB doğrusal olmayan', '1|İşaretli PQ', '2|Doğrusal'); L = 'Ölçekleme renk alanı'; A = 'Yeniden örneklemenin yapıldığı renk alanı.' }
    @{ G = 'Çözünürlük ve hız'; K = 'dlss5ScaleReconstruction'; T = 'e'; D = 0; E = @('0|RGB farkı', '1|İşlenmiş görüntü'); L = 'Sonucun kurulması'; A = 'Ağın çıktısının görüntüye nasıl geri konacağı.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HighlightGuard'; T = 'b'; D = $false; L = 'Parlama koruması'; A = 'Bir noktanın aşağıdaki sınırdan fazla parlamasını engeller.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HighlightLimit'; T = 'f'; D = 2.0; Min = 1.0; Max = 8.0; Step = 0.1; L = 'Parlama sınırı (kat)'; A = 'Parlama koruması açıkken en fazla kaç kat parlayabilir.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HaloDark'; T = 'f'; D = 0.0; Min = 0.0; Max = 1.0; Step = 0.05; L = 'Hale azaltma (parlak kenar)'; A = 'Parlak çevreye yakın ince değişimi geri alır.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HaloBright'; T = 'f'; D = 0.0; Min = 0.0; Max = 1.0; Step = 0.05; L = 'Hale azaltma (karanlık kenar)'; A = 'Karanlık çevreye yakın ince değişimi geri alır.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HaloRadius'; T = 'i'; D = 2; Min = 1; Max = 4; L = 'Hale yarıçapı'; A = 'Hale azaltmanın baktığı uzaklık (ağ pikseli).' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5UseExposureValue'; T = 'e'; D = 1; E = @('0|Kapalı', '1|Açık', '2|Ters'); L = 'Pozlama değeri kullanımı'; A = 'Aşağıdaki pozlama değerinin ağa nasıl verileceği.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5Exposure'; T = 'f'; D = 1.0; Min = 0.0; Max = 100.0; Step = 0.1; L = 'Pozlama'; A = 'Ağa verilen pozlama.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5AdaptiveExposure'; T = 'b'; D = $false; L = 'Uyarlanır pozlama (sadece HDR)'; A = 'Oyununkinin yanında ikinci bir göz uyumu.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5AdaptiveTarget'; T = 'f'; D = 0.18; Min = 0.05; Max = 0.5; Step = 0.01; L = 'Uyarlanır pozlama hedefi'; A = 'Uyarlanır pozlamanın hedeflediği ortalama parlaklık.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5HdrKnee'; T = 'f'; D = 0.8; Min = 0.5; Max = 0.95; Step = 0.01; L = 'HDR omuz başlangıcı'; A = 'HDR''den SDR''ye sıkıştırmanın başladığı nokta.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5Encoding'; T = 'e'; D = 0; E = @('0|Otomatik', '1|Doğrusal', '2|sRGB', '3|HDR10', '4|scRGB', '5|scRGB doğrusal olmayan'); L = 'Giriş renk kodlaması'; A = 'Aşamanın giriş görüntüsünün renk kodlaması.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5SignalEncoding'; T = 'e'; D = 0; E = @('0|sRGB', '1|PQ SDR', '2|Doğrusal SDR'); L = 'Ağ sinyal kodlaması'; A = 'Ağa verilen sinyalin kodlaması.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5DiffuseWhiteOverride'; T = 'b'; D = $false; L = 'Beyaz seviyesini elle ver'; A = 'Elle seçilmiş kodlamayla birlikte kullanılır.' }
    @{ G = 'Parlaklık ve HDR'; K = 'dlss5DiffuseWhite'; T = 'f'; D = 100.0; Min = 48.0; Max = 500.0; Step = 1.0; L = 'Beyaz seviyesi (nit)'; A = 'HDR''den SDR''ye köprüde referans beyaz.' }
    @{ G = 'Gelişmiş'; K = 'dlss5UseDlssResources'; T = 'e'; D = 1; E = @('0|Hiç', '1|Varsa', '2|Gerekli'); L = 'DLSS kaynaklarını kullan'; A = 'Aşamanın DLSS giriş/çıkış kaynaklarını kullanması.' }
    @{ G = 'Gelişmiş'; K = 'dlss5UiCorrection'; T = 'e'; D = 0; E = @('0|Otomatik', '1|Kapalı', '2|Açık'); L = 'Arayüz düzeltmesi'; A = 'Ekrandaki arayüzün etkiden korunması.' }
    @{ G = 'Gelişmiş'; K = 'dlss5BlockHudless'; T = 'b'; D = $true; L = 'Arayüzsüz kareyi kare üretiminden sakla'; A = 'Oyunun arayüzsüz kopyası kare üretimine verilmez.' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterPassesCustom'; T = 'b'; D = $false; L = '2. ve sonraki geçişlere ayrı ayar'; A = 'Geçiş sayısı 1''den büyükken sonraki geçişler aşağıdaki değerleri kullanır.' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterModel'; T = 'e'; D = 0; E = @('0|Model A', '1|Model B', '2|Model C'); L = 'Sonraki geçişler: model'; A = '' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterIntensity'; T = 'f'; D = 1.0; Min = 0.0; Max = 1.0; Step = 0.05; L = 'Sonraki geçişler: yoğunluk'; A = '' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterStructure'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Sonraki geçişler: yapı'; A = '' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterTone'; T = 'f'; D = 1.0; Min = 0.0; Max = 2.0; Step = 0.05; L = 'Sonraki geçişler: ton'; A = '' }
    @{ G = 'Gelişmiş'; K = 'dlss5LaterCharacter'; T = 'f'; D = -1.0; Min = -1.0; Max = 2.0; Step = 0.05; L = 'Sonraki geçişler: yüz ve ten'; A = '-1: yapıyı izler.' }
    @{ G = 'Karşılaştırma ve hata ayıklama'; K = 'dlss5CompareSplitView'; T = 'b'; D = $false; L = 'Bölünmüş görünüm'; A = 'Ekranın bir yanında orijinal görüntüyü gösterir.' }
    @{ G = 'Karşılaştırma ve hata ayıklama'; K = 'dlss5CompareSplit'; T = 'f'; D = 50.0; Min = 5.0; Max = 95.0; Step = 1.0; L = 'Bölme çizgisi (%)'; A = '' }
    @{ G = 'Karşılaştırma ve hata ayıklama'; K = 'dlss5CompareSwap'; T = 'b'; D = $false; L = 'Tarafları değiştir'; A = 'Orijinal sağda gösterilir.' }
    @{ G = 'Karşılaştırma ve hata ayıklama'; K = 'dlss5CompareKey'; T = 'e'; D = 0; E = @('0|Yok', '20|Caps Lock', '45|Insert', '46|Delete', '36|Home', '35|End', '33|Page Up', '34|Page Down', '118|F7', '119|F8'); L = 'Basılı tutunca orijinali göster'; A = 'Bu tuşa basılı tutarken DLSS 5 olmadan görürsün.' }
    @{ G = 'Karşılaştırma ve hata ayıklama'; K = 'dlss5DebugView'; T = 'e'; D = 0; E = @('0|Kapalı', '1|Ağın girişi', '2|Ağın çıkışı', '3|Değişim'); L = 'Hata ayıklama görünümü'; A = '' }
)

# Hazir gorunumler (MFG Unlocker'in Balanced / Subtle / Strong'u, dlss5_policy.h kLooks).
$script:Dlss5Looks = [ordered]@{
    'Dengeli' = @{ dlss5OverallIntensity = 1.0; dlss5Model = 0; dlss5StructureIntensity = 1.0; dlss5ToneIntensity = 1.0; dlss5CharacterIntensity = -1.0 }
    'Hafif'   = @{ dlss5OverallIntensity = 0.5; dlss5Model = 0; dlss5StructureIntensity = 1.0; dlss5ToneIntensity = 1.0; dlss5CharacterIntensity = -1.0 }
    'Güçlü'   = @{ dlss5OverallIntensity = 1.0; dlss5Model = 1; dlss5StructureIntensity = 1.5; dlss5ToneIntensity = 1.5; dlss5CharacterIntensity = -1.0 }
}

function Read-MfgJson([string]$Bin) {
    $p = Join-Path $Bin 'RTXMFG-Universal.json'
    if (Test-Path -LiteralPath $p) { try { $o = [IO.File]::ReadAllText($p) | ConvertFrom-Json; if ($o) { return $o } } catch { } }
    return [pscustomobject]@{ version = 13 }
}

# Her DLSS 5 ayarinin su anki degeri (dosyada yoksa varsayilani).
function Get-Dlss5Settings([string]$Bin) {
    $o = Read-MfgJson $Bin
    $v = @{}
    foreach ($d in $script:Dlss5Defs) {
        $p = $o.PSObject.Properties[$d.K]
        $v[$d.K] = if ($p) { $p.Value } else { $d.D }
    }
    return $v
}

# Degerleri sinirlarina oturtup dosyaya yazar; dosyadaki diger anahtarlar oldugu gibi kalir.
function Set-Dlss5Settings([string]$Bin, [hashtable]$Values) {
    $o = Read-MfgJson $Bin
    foreach ($k in $Values.Keys) {
        $d = $script:Dlss5Defs | Where-Object { $_.K -ceq $k } | Select-Object -First 1
        if (-not $d) { throw "Bilinmeyen DLSS 5 ayari: $k" }
        $x = $Values[$k]
        switch ($d.T) {
            'b' { $x = [bool]$x }
            'f' { $x = [double]$x; $x = [math]::Round([math]::Min([double]$d.Max, [math]::Max([double]$d.Min, $x)), 4) }
            'i' { $x = [int][math]::Min([int]$d.Max, [math]::Max([int]$d.Min, [int]$x)) }
            'e' { $x = [int]$x; if (-not (@($d.E | ForEach-Object { [int]($_.Split('|')[0]) }) -contains $x)) { throw "Gecersiz DLSS 5 degeri: $k = $x" } }
        }
        if ($o.PSObject.Properties[$k]) { $o.$k = $x } else { $o | Add-Member -NotePropertyName $k -NotePropertyValue $x }
    }
    $p = Join-Path $Bin 'RTXMFG-Universal.json'
    [IO.File]::WriteAllText($p, ($o | ConvertTo-Json -Compress -Depth 6), (New-Object Text.UTF8Encoding($false)))
}

# ---- DLSS INT8 (sdli1995/dlssg_for_sm86): DLSS kare uretimi RTX 30'da MFG Unlocker'siz ---------------------------
# Motor bin\dlss-int8\dlssg_sm86.dll'i LARP_DLSS_INT8 ile yukler (streamline.rs load_dlss_int8). Adres ve SHA-256'lar
# VODKA'nin scripts\get-runtimes.ps1 (DLSSINT8, 0.4.3-bugfix2) listesinden.
$script:Int8Pkg = @{
    Tag = '0.4.3-bugfix2'
    Url = 'https://github.com/sdli1995/dlssg_for_sm86/releases/download/0.4.3-bugfix2/dlssg-release-0.4.3-bugfix2-x64.zip'
    Sha256 = '032735c063d372d52961ca4583d449fa2f800be74d5d6373da3ee9b574bc0860'
    Files = @(
        @('dlssg_sm86.dll', '898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56', 'version.dll'),
        @('dlssg_sm86/backend/sm86_backend.dll', '2e73ff16db16cf75bd9aecfdbe918520c112db4595572602bab0be311e472fdb', $null),
        @('dlssg_sm86/kernels/fg_kernels.dll', '1b98a185873edefbfac0fbc2874b1da85289b84c963d340f87c7cc5e7eaff7b3', $null),
        @('dlssg_sm86/runtime/nvngx_dlssg.dll', 'cadee1aa6db3907babdc3285da2aebc4553d92b89c38ba3eae8abd8bba1bea72', $null),
        @('dlssg_sm86/sr/nvngx_dlss.dll', '858ccff96360c3098db9264cd6f13d04a027e09b6ce7ad5bbc297570e824b4f2', $null),
        @('dlssg_sm86/sr/sr_kernels.dll', 'da77fb2ee39137145545511b68a179c85942b32615ddc615dcc4807a9c48801c', $null),
        @('dlssg_sm86/rr/nvngx_dlssd.dll', '8be37e0da7a04852a84e45315f7d231ca59a3c3c71f6b4ea9680e883966b3cbf', $null),
        @('dlssg_sm86/rr/rr_kernels.dll', '66450c1e516c8341323adb95eb4b872b8165ee6bec0edc0c7919368c94d4cc7a', $null),
        @('THIRD_PARTY_NOTICES.txt', '4963071aad4988b4b2323a35eb36ae0fbb23faba3d50be03cf0d85313f5206b9', $null)
    )
}

# 'on' when every file of the package is in bin\dlss-int8 (sizes not hashed here: Install checked them), else 'none'.
function Get-Int8State([string]$Bin) {
    $dir = Join-Path $Bin 'dlss-int8'
    foreach ($f in $script:Int8Pkg.Files) { if (-not (Test-Path -LiteralPath (Join-Path $dir $f[0]))) { return [pscustomobject]@{ State = 'none'; Dir = $dir; Missing = $f[0] } } }
    $tag = ''; $t = Join-Path $dir 'surum.txt'; if (Test-Path -LiteralPath $t) { $tag = ([IO.File]::ReadAllLines($t) | Select-Object -First 1) }
    return [pscustomobject]@{ State = 'on'; Dir = $dir; Missing = ''; Tag = $tag }
}

# Downloads the package (temporary file beside bin, on the package's drive), checks the zip's and every file's
# SHA-256, then puts the files in bin\dlss-int8. Nothing is run.
function Install-Int8([string]$Bin, [long[]]$Progress) {
    $p = $script:Int8Pkg
    if ($p.Url -notmatch '^https://github\.com/sdli1995/dlssg_for_sm86/releases/download/') { throw "unexpected download address: $($p.Url)" }
    $tmp = Join-Path (Split-Path -Parent $Bin) ('dlss-int8-indirme-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    [void](New-Item -ItemType Directory -Path $tmp)
    try {
        $zip = Join-Path $tmp 'int8.zip'
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $old = $ProgressPreference; $ProgressPreference = 'SilentlyContinue'
        try { Invoke-WebRequest -Uri $p.Url -OutFile $zip -UseBasicParsing -TimeoutSec 600 -Headers @{ 'User-Agent' = 'PANDIK-launcher' } } finally { $ProgressPreference = $old }
        $got = Get-Sha256 $zip
        if ($got -ne $p.Sha256) { throw "zip checksum mismatch: $got" }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $stage = Join-Path $tmp 'files'
        $za = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            foreach ($f in $p.Files) {
                $src = if ($f[2]) { $f[2] } else { $f[0] }
                $entry = $za.GetEntry($src)
                if (-not $entry) { $entry = @($za.Entries | Where-Object { $_.FullName -replace '\\', '/' -ieq $src }) | Select-Object -First 1 }
                if (-not $entry) { throw "zip has no $src" }
                $out = Join-Path $stage ($f[0] -replace '/', '\')
                [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $out))
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $out, $true)
                $h = Get-Sha256 $out
                if ($h -ne $f[1]) { throw "$($f[0]) checksum mismatch: $h" }
            }
        } finally { $za.Dispose() }
        $dir = Join-Path $Bin 'dlss-int8'
        foreach ($f in $p.Files) {
            $to = Join-Path $dir ($f[0] -replace '/', '\')
            [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to))
            Copy-Item -LiteralPath (Join-Path $stage ($f[0] -replace '/', '\')) -Destination $to -Force
        }
        [IO.File]::WriteAllText((Join-Path $dir 'surum.txt'), ("{0}`r`nzip sha256 {1}`r`n{2}`r`n" -f $p.Tag, $p.Sha256, $p.Url))
        return $p.Tag
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

function Remove-Int8([string]$Bin) {
    $dir = Join-Path $Bin 'dlss-int8'
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
}
