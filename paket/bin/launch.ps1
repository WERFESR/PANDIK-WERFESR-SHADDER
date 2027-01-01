# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on
# -Intro, which keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (configure.cmd writes it), the frame-rate cap and the
# stream budget from options.ini, both in the package's folder, at each launch. The shader cache, the
# game's saves and settings, and the log stay there too: cache\, data\, logs\play.log (written anew at
# each launch).
#
# -Shaders look | prepare | again: does not start the game. The program says how much of the game's shaders is ready, or makes
# what is missing, with the very settings a start of the game has (logs\shader.log; the launcher shows it, bin\shader.ps1).
param([switch]$Intro, [switch]$SeriesS, [switch]$Plain, [ValidateSet('', 'look', 'prepare', 'again')][string]$Shaders = '')
$ErrorActionPreference = 'Stop'
try { $Host.UI.RawUI.WindowTitle = 'WERFESR - GTA VI' } catch { }
Write-Host ''
Write-Host '  ==== WERFESR - GTA VI ====   made by WERFESR'
Write-Host '  F4 WERFESR MENU HUB   F9 performans   F10 ayarlar ve kontroller   Alt+Enter tam ekran'
Write-Host ''
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
$gameDir = if (Test-Path $gameFile) { ([string](Get-Content -LiteralPath $gameFile -TotalCount 1 -Encoding UTF8)).Trim() } else { '' }
# The title's own files beside its exe: without them the folder is not the game's (the exe alone copied
# somewhere) and the title closes within seconds (identity 00000000, its DLLs unbound).
$companions = @('MicrosoftGame.Config', 'XboxBvhBuilder.dll', 'Bink2Scarlett.dll', 'libHttpClient.GDK.dll', 'amd_fidelityfx_loader_xbox.dll')
function Get-MissingGameFiles([string]$Dir) { @($companions | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Dir $_)) }) }
if ($gameDir -and (Test-Path (Join-Path $gameDir 'game_scarlett_master.exe')) -and (Get-MissingGameFiles $gameDir).Count) {
    Write-Host "UYARI: $gameDir oyunun klasoru degil, exe'nin yaninda su dosyalar yok: $((Get-MissingGameFiles $gameDir) -join ', '). Dogru klasor araniyor..."
    $gameDir = ''
}
if (-not $gameDir -or -not (Test-Path (Join-Path $gameDir 'game_scarlett_master.exe'))) {
    # No game-dir.txt yet, or the game moved: look for it (oyun-bul.ps1 writes game-dir.txt).
    $gameDir = & (Join-Path $bin 'oyun-bul.ps1') -Here $here | Select-Object -Last 1
    if (-not $gameDir) { throw 'oyun klasoru bulunamadi: configure.cmd ile oyunun klasorunu yaz' }
}
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run configure.cmd again" }
if ((Get-MissingGameFiles $gameDir).Count) { throw "oyun klasoru eksik: $gameDir icinde $((Get-MissingGameFiles $gameDir) -join ', ') yok. configure.cmd ile exe'nin yaninda bu dosyalarin oldugu klasoru yaz." }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
# options.ini is not in the package (an update unzipped over the folder keeps the player's): made from
# options.varsayilan.ini when it is not there yet.
$iniDefault = Join-Path $here 'options.varsayilan.ini'
if (-not (Test-Path $ini) -and (Test-Path $iniDefault)) { Copy-Item -LiteralPath $iniDefault -Destination $ini }
$opt = @{ auto_setup = '0'; frame_rate = '60'; stream_budget = 'tier'; mouse_keyboard = '1'; mouse_sensitivity = 'default'; mouse_invert_y = '0'; tr_patch_update = '1'; werfesr_menu = '1'; cache_dir = 'default'; fullscreen = '1'; button_prompts = 'auto'; rt_sun_shadow_floor = '1'; range_allocator_fix = '1'; title_watchdog = '1'; mip_bias = 'off'; coop = 'off'; mfg_unlocker = '0'; console = 's'; anisotropy16 = '0'; ray_reconstruction = '0'; fg_low_latency = '0'; fast_inflate = '0'; cold_skip = '0'; short_pipeline_wait = '0'; dlss_preset = 'default'; recording_threads = 'default'; skip_intro = '0'; keep_world_load = '0'; quad_prewarm = '0'; pipeline_frame_wait = '0'; audio_lock = '0'; fast_first_compile = '0'; cvv = '0'; no_tearing = '0'; dxcache_warm = '0'; dlss_int8 = '0'; vram_pack = '0'; copy_slab_reuse = '0'; rt_compact = '0'; visual_fixes = '0'; driver_check = '0'; neural_rendering = '0'; neural_rendering_scale = '0.5'; drawn_preload_low_ram = '0'; ram_protect = '0'; achievements = '0'; detailed_logs = '0'; stability_guards = '0'; ram_v115 = '0'; ram_lean = '0'; ram_prefetch = '0'; window_fence = '0'; hair_snapshot = '0'; gpu_times = '0'; hitch_stacks = '0'; texture_budget = 'tier'; pso_prebind = '0'; recent_pipelines = '0'; fresh_writes = '0'; ssd_heap = '0'; direct_reads = '0'; hand_shaders = '0'; free_copies = '0'; fast_textures = '0'; texture_keep = '0'; textures_around = '0'; light_probes = '0'; soft_arrival = '0'; finer_textures = '0'; drive_textures = '0'; quick_reads = '1'; world_loader = '0'; mods = '1'; crash_catch = '1'; title_guards = '1'; title_heap_high = '0'; water_glass = '0'; cpu_patch = '1'; card_reserve = '0'; known_variants = '0'; direct_writes = '0'; amd_fixes = '0'; sticky_keys_guard = '0'; pipeline_pin = '0'; driver_cache_ssd = '0'; xess_free_base = '0'; memory_saver = '0'; grow_counts_copies = '0'; trim_list_buffers = '0'; fps_cap_keep = '0'; discord = '0'; discord_app_id = ''; inflate_cache = '0'; dstorage_staging = 'default'; shadder_tier = 'auto'; card_budget = 'tier'; kept_mips_mb = 'tier'; arena_keep_mb = 'tier'; anisotropy = 'tier'; rt_minimize_memory = 'tier'; rt_positions_mb = 'tier'; rt_fast_trace = 'tier'; dstorage_cache_gb = 'default'; fma_split = '1'; hair_tile_shadows = '1'; weather_fix = '1'; lazy_pipelines = '0'; parachute_guard = '1'; async_compute = '1'; perf_overlay_start = '0'; hide_pipeline_banner = '0'; gpu_crash_diag = '0'; above_normal_priority = '1'; vsync = '0'; fg_fps_cap = 'off'; ultrawide = 'auto' }
if (Test-Path $ini) {
    # UTF-8 (the launcher writes it so, without a BOM): a cache folder with Turkish letters keeps its name.
    foreach ($line in Get-Content -LiteralPath $ini -Encoding UTF8) {
        # A comment starts the line or follows a space: a folder such as D:\C#\cache is not cut.
        $t = ($line -replace '(^|\s)[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim() }
        $k = $k.ToLowerInvariant()
        if ($null -ne $v -and $k -ne 'cache_dir') { $v = $v.ToLowerInvariant() }
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
if ($opt['frame_rate'] -notin '20', '30', '40', '60') {
    throw "${ini}: frame_rate is 20, 30, 40 or 60, not $($opt['frame_rate'])"
}
if ($opt['stream_budget'] -notmatch '^(tier|default|[1-9][0-9]{0,6})$') {
    throw "${ini}: stream_budget is tier, default or a number of MB (as 2000), not $($opt['stream_budget'])"
}
if ($opt['texture_budget'] -notin 'tier', 'console') { throw "${ini}: texture_budget is tier or console, not $($opt['texture_budget'])" }
# The engine's launcher settings (their defaults by the card's memory: shadder_tier).
if ($opt['shadder_tier'] -notin 'auto', '6gb_smooth', '6gb_max_fps', '8gb_high', '16gb_ultra') { throw "${ini}: shadder_tier is auto, 6gb_smooth, 6gb_max_fps, 8gb_high or 16gb_ultra, not $($opt['shadder_tier'])" }
foreach ($k in 'card_budget', 'kept_mips_mb', 'arena_keep_mb', 'rt_positions_mb') { if ($opt[$k] -notmatch '^(tier|default|[1-9][0-9]{0,6})$') { throw "${ini}: $k is tier, default or a number of MB, not $($opt[$k])" } }
if ($opt['anisotropy'] -notin 'tier', '1', '2', '4', '8', '16') { throw "${ini}: anisotropy is tier, 1, 2, 4, 8 or 16, not $($opt['anisotropy'])" }
if ($opt['rt_minimize_memory'] -notin 'tier', 'auto', 'on', 'off') { throw "${ini}: rt_minimize_memory is tier, auto, on or off, not $($opt['rt_minimize_memory'])" }
if ($opt['rt_fast_trace'] -notin 'tier', 'auto', 'off', 'all') { throw "${ini}: rt_fast_trace is tier, auto, off or all, not $($opt['rt_fast_trace'])" }
if ($opt['dstorage_cache_gb'] -notmatch '^(default|[1-9][0-9]{0,3})$') { throw "${ini}: dstorage_cache_gb is default or a number of GB, not $($opt['dstorage_cache_gb'])" }
foreach ($k in 'fma_split', 'hair_tile_shadows', 'weather_fix', 'lazy_pipelines', 'parachute_guard', 'async_compute', 'perf_overlay_start', 'hide_pipeline_banner', 'gpu_crash_diag', 'above_normal_priority', 'vsync') { if ($opt[$k] -notin '0', '1') { throw "${ini}: $k is 0 or 1, not $($opt[$k])" } }
if ($opt['fg_fps_cap'] -notmatch '^(off|[1-9][0-9]{1,2})$') { throw "${ini}: fg_fps_cap is off or a number of fps, not $($opt['fg_fps_cap'])" }
if ($opt['ultrawide'] -notin 'auto', '0', '1') { throw "${ini}: ultrawide is auto, 0 or 1, not $($opt['ultrawide'])" }
if ($opt['mouse_keyboard'] -notin '0', '1') { throw "${ini}: mouse_keyboard is 0 or 1, not $($opt['mouse_keyboard'])" }
if ($opt['fullscreen'] -notin '0', '1') { throw "${ini}: fullscreen is 0 or 1, not $($opt['fullscreen'])" }
if ($opt['werfesr_menu'] -notin '0', '1') { throw "${ini}: werfesr_menu is 0 or 1, not $($opt['werfesr_menu'])" }
if ($opt['tr_patch_update'] -notin '0', '1') { throw "${ini}: tr_patch_update is 0 or 1, not $($opt['tr_patch_update'])" }
if ($opt['button_prompts'] -notin 'auto', 'live', 'keys', 'xbox', 'playstation') {
    throw "${ini}: button_prompts is auto, live, keys, xbox or playstation, not $($opt['button_prompts'])"
}
if ($opt['coop'] -notmatch '^(off|echo|host(:[0-9]{1,5})?|join:[A-Za-z0-9][A-Za-z0-9.-]*(:[0-9]{1,5})?)$') {
    throw "${ini}: coop is off, echo, host, host:PORT, join:ADDRESS or join:ADDRESS:PORT, not $($opt['coop'])"
}
# console: the launcher's Play button (series-s.cmd / series-x.cmd decide what the game sees); only checked here.
if ($opt['console'] -notin 's', 'x') { throw "${ini}: console is s or x, not $($opt['console'])" }
foreach ($k in 'skip_intro', 'keep_world_load', 'quad_prewarm', 'pipeline_frame_wait', 'audio_lock', 'fast_first_compile', 'cvv', 'no_tearing', 'inflate_cache', 'dxcache_warm', 'memory_saver', 'grow_counts_copies', 'trim_list_buffers', 'fps_cap_keep', 'vram_pack', 'copy_slab_reuse', 'rt_compact', 'visual_fixes', 'driver_check', 'neural_rendering', 'drawn_preload_low_ram', 'ram_protect', 'achievements', 'detailed_logs', 'stability_guards', 'ram_v115', 'ram_lean', 'ram_prefetch', 'window_fence', 'hair_snapshot', 'gpu_times', 'hitch_stacks', 'pso_prebind', 'driver_cache_ssd', 'pipeline_pin', 'ssd_heap', 'direct_reads', 'hand_shaders', 'free_copies', 'fast_textures', 'texture_keep', 'textures_around', 'finer_textures', 'drive_textures', 'quick_reads', 'world_loader', 'soft_arrival', 'mods', 'crash_catch', 'title_guards', 'title_heap_high', 'water_glass', 'cpu_patch', 'card_reserve', 'known_variants', 'direct_writes', 'amd_fixes', 'sticky_keys_guard', 'fresh_writes', 'recent_pipelines', 'xess_free_base', 'dlss_int8', 'discord') { if ($opt[$k] -notin '0', '1') { throw "${ini}: $k is 0 or 1, not $($opt[$k])" } }
if ($opt['neural_rendering_scale'] -notin '1', '0.75', '0.5', '0.25') { throw "${ini}: neural_rendering_scale is 1, 0.75, 0.5 or 0.25, not $($opt['neural_rendering_scale'])" }
if ($opt['dstorage_staging'] -notin 'default', '64', '128', '256') { throw "${ini}: dstorage_staging is default, 64, 128 or 256, not $($opt['dstorage_staging'])" }
if ($opt['recording_threads'] -notin 'default', 'auto', '5', '6', '7', '8') { throw "${ini}: recording_threads is default, auto, 5, 6, 7 or 8, not $($opt['recording_threads'])" }
if ($opt['dlss_preset'] -notin 'default', 'K', 'M') { throw "${ini}: dlss_preset is default, K or M, not $($opt['dlss_preset'])" }
if ($opt['mip_bias'] -notin 'off', 'auto', 'auto-soft') { throw "${ini}: mip_bias is off, auto or auto-soft, not $($opt['mip_bias'])" }
foreach ($k in 'rt_sun_shadow_floor', 'range_allocator_fix', 'title_watchdog', 'mfg_unlocker', 'anisotropy16', 'ray_reconstruction', 'fg_low_latency', 'fast_inflate', 'cold_skip', 'short_pipeline_wait') { if ($opt[$k] -notin '0', '1') { throw "${ini}: $k is 0 or 1, not $($opt[$k])" } }
if ($opt['mouse_invert_y'] -notin '0', '1') { throw "${ini}: mouse_invert_y is 0 or 1, not $($opt['mouse_invert_y'])" }
if ($opt['mouse_sensitivity'] -notmatch '^(default|0?\.[0-9]+)$') {
    throw "${ini}: mouse_sensitivity is default or a number as 0.0015, not $($opt['mouse_sensitivity'])"
}

# -Plain (TEST-ORIJINAL-GIBI.cmd): the program as the original package runs it, to compare: no mouse
# and keyboard, no WERFESR MENU HUB, no Turkish patch, no language of ours.
if ($Plain) {
    $opt['mouse_keyboard'] = '0'
    $opt['werfesr_menu'] = '0'
    $opt['tr_patch_update'] = '0'
    $opt['button_prompts'] = 'auto'
    $opt['coop'] = 'off'
    $opt['mfg_unlocker'] = '0'
    Write-Host 'TEST: orijinal paket gibi (mouse/klavye, F4 menu, TR yama ve dil kapali)'
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
# cache_dir: where the shader and pipeline cache lives (default: cache\ beside this); %VARIABLES% are
# expanded. A folder on an SSD makes the start's pipeline loading (95,000 small files) much faster.
$env:LARP_CACHE_DIR = if ($opt['cache_dir'] -eq 'default') { Join-Path $here 'cache' } else { [Environment]::ExpandEnvironmentVariables($opt['cache_dir']) }
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
# mouse_keyboard: 1 leaves the program's own choice (mouse and keyboard on, gamepads too), 0 turns them
# off (LARP_CONTROLS=pad: gamepad only, F10 cannot turn them back on).
if ($opt['mouse_keyboard'] -eq '0') { $env:LARP_CONTROLS = 'pad'; $env:LARP_MNK = '0' }
if ($opt['werfesr_menu'] -eq '1') { $env:LARP_WERFESR_MENU = '1' }
if ($opt['fullscreen'] -eq '1') { $env:LARP_BORDERLESS = '1'; $env:LARP_DISPLAY_MODE = 'borderless' }
# mouse_sensitivity / mouse_invert_y: written into bin\bindings.ini further down (AimSensitivity, InvertY).
# button_prompts: the button pictures in the game. auto leaves the program's choice (key caps with no
# gamepad, PlayStation for a DualSense/DS4, else Xbox; the F10 menu's choice when it made one); the
# others fix it (keys, xbox, playstation). live: the pictures follow the device pressed last (keyboard/mouse:
# key caps, PlayStation pad: PlayStation, other pad: Xbox), over bindings.ini's and the F10 menu's choice.
if ($opt['button_prompts'] -eq 'live') { $env:LARP_PROMPTS = 'auto' }
elseif ($opt['button_prompts'] -ne 'auto') { $env:LARP_PROMPTS = $opt['button_prompts'] }
# (larp's rt_sun_shadow_floor, range_allocator_fix, title_watchdog, skip_intro, keep_world_load, quad_prewarm,
# pipeline_frame_wait, audio_lock, fast_first_compile, cvv, dstorage_staging and short_pipeline_wait switches are
# not read by this engine: options.ini may still hold them, nothing is passed on and the launcher hides them.)
# mip_bias: sharper textures while DLSS/FSR upscales (upstream larp PR #2018, LARP_MIP_BIAS): auto is the
# DLSS guide's bias (log2(render/output) - 1), auto-soft the milder log2(render/output); off: the title's own.
if ($opt['mip_bias'] -ne 'off') { $env:LARP_MIP_BIAS = $opt['mip_bias'] }
# dlss_preset: DLSS Super Resolution's model (LARP_DLSS_PRESET). default: this engine picks E on RTX 20/30, K on the others; upstream v1.4 (#6611)
# asks K on RTX 20/30, whose cards have no FP8 for M: faster there, and a less smoothed picture. default: larp's.
if ($opt['dlss_preset'] -ne 'default') { $env:LARP_DLSS_PRESET = $opt['dlss_preset'] }
# recording_threads: the title's command recording threads (LARP_SUBRENDER_WORKERS; larp adds up to 8 to its 5).
# auto: half the logical processors, 6 to 8, as VODKA 0.7.3 does (6 on 6-core/12-thread CPUs: fewer threads
# fighting for the cores on CPU-bound PCs; its test: +4.4% heavy-scene FPS, -14% p99 frame time together with
# its other scheduling changes). default: half the logical processors, 5 to 8. 5: the title's own count, the only
# one that leaves its async compute on (the engine turns it off for 6 and more: compute then runs between the draws).
if ($opt['recording_threads'] -eq 'auto') { $env:LARP_SUBRENDER_WORKERS = [string][Math]::Min(8, [Math]::Max(6, [int][Math]::Floor([Environment]::ProcessorCount / 2))) }
elseif ($opt['recording_threads'] -ne 'default') { $env:LARP_SUBRENDER_WORKERS = $opt['recording_threads'] }
# Performance and stutter switches the engine reads, off unless options.ini turns them on (launcher: Ayarlar >
# Paket ayarlari > PERFORMANS VE TAKILMA).
# dxcache_warm: NVIDIA's shader cache mapped while the game starts, not at the first new shader in the world.
if ($opt['dxcache_warm'] -eq '1') { $env:LARP_DXCACHE_WARM = '1' }
# From vodka-rdna 1.4.2 (opt-in here): memory_saver lets idle system-RAM graphics copies go after 5 s, not 10 s;
# grow_counts_copies counts the frame's admitted copies when texture heaps grow; trim_list_buffers lets idle list
# scratch on the card go under card memory pressure; fps_cap_keep keeps the F10 frame rate cap after the title asks 60.
if ($opt['memory_saver'] -eq '1') { $env:LARP_MEMORY_SAVER = '1' }
# vram_pack: VODKA 0.7.7's 8 GB VRAM changes that fit this engine (#3521): geometry tile heaps, 32 MiB small-card
# heaps, 0.5 s sparse unmap over budget, elastic texture budget shrink over target.
if ($opt['vram_pack'] -eq '1') { $env:LARP_VRAM_PACK = '1' }
# copy_slab_reuse: VODKA 0.7.7's reuse of freed copy slab ranges, cleared on the copy queue first.
if ($opt['copy_slab_reuse'] -eq '1') { $env:LARP_COPY_SLAB_REUSE = '1' }
# rt_compact: prebuilt ray tracing bottom levels compacted after their build (VODKA 0.7.7's idea, this layer's map).
if ($opt['rt_compact'] -eq '1') { $env:LARP_RT_COMPACT = '1' }
# drawn_preload_low_ram: the ~4,000 pipelines earlier runs drew are preloaded whatever the free RAM (only the 2 GB commit floor; default: 2 GB free RAM);
# the world creates them anyway, so with little free RAM skipping them only moved each one into a frame (a stall).
if ($opt['drawn_preload_low_ram'] -eq '1') { $env:LARP_PRELOAD_DRAWN_PHYS_MB = '0' }
# ram_protect: a hard floor under the game's working set (45% of RAM, 2-8 GB): when RAM runs short Windows pages the
# idle programs out first, not the game (runtime.rs protect_working_set).
if ($opt['ram_protect'] -eq '1') { $env:LARP_WORKING_SET_MIN_MB = 'auto' }
# achievements: the title's achievement reports caught on their way to libHttpClient (werfesr\basarim.rs), kept in
# data\7952987A\basarimlar.txt for the launcher's Basarimlar page.
if ($opt['achievements'] -eq '1') { $env:LARP_ACHIEVEMENTS = '1' }
# visual_fixes: VODKA 0.8's shader fixes, each for its own few programs (only those are translated again):
# far streetlamp light read as a cube array, the sun shadow pyramid's point samples rounded as on the
# console (black 16x16 squares on lit ground), and the sun tile flags packed whole.
# driver_check: a start after the card's driver changed makes every pipeline again, before play (offline.rs).
if ($opt['driver_check'] -eq '1') { $env:LARP_DRIVER_CHECK = '1' }
if ($opt['visual_fixes'] -eq '1') { $env:LARP_CUBE_ARRAYS = '1'; $env:LARP_ROUNDED_POINT_SAMPLES = '1'; $env:LARP_SUN_TILE_PACK = '1' }
# window_fence, hair_snapshot: two fixes from VODKA 0.9. A barrier before the far windows' indirect draws, whose
# culling wrote what they read (windows white or flashing at night), and the hair colour tables' uploads read when
# recorded, before the game writes the next frame's rows there (hair flashing grey, most at 30 fps).
if ($opt['window_fence'] -eq '1') { $env:LARP_WINDOW_FENCE = '1' }
if ($opt['hair_snapshot'] -eq '1') { $env:LARP_HAIR_SNAPSHOT = '1' }
if ($opt['grow_counts_copies'] -eq '1') { $env:LARP_GROW_COUNTS_COPIES = '1' }
if ($opt['trim_list_buffers'] -eq '1') { $env:LARP_TRIM_LIST_BUFFERS = '1' }
if ($opt['fps_cap_keep'] -eq '1') { $env:LARP_FPS_CAP_KEEP = '1' }
# discord: Discord "Playing" status with what the game reads (driving/on foot, speed, wanted level, clock, cash),
# over the Discord client's local pipe only. discord_app_id is the user's own Discord application's ID.
if ($opt['discord_app_id'] -and $opt['discord_app_id'] -notmatch '^\d{15,21}$') { throw "${ini}: discord_app_id is a Discord application ID (15-21 digits), not $($opt['discord_app_id'])" }
if ($opt['discord'] -eq '1') {
    if ($opt['discord_app_id']) { $env:LARP_DISCORD = '1'; $env:LARP_DISCORD_APP_ID = $opt['discord_app_id'] }
    else { Write-Host "discord: acik ama discord_app_id bos; Discord durumu gosterilmeyecek" }
}
# inflate_cache: VODKA 0.6.2's RAM working set of decoded zlib blocks (programs from 2026-12-14 on); auto sizes it by
# the PC's RAM (192 MB at 16 GB, none under 15 GB).
if ($opt['inflate_cache'] -eq '1') { $env:LARP_INFLATE_CACHE_MB = 'auto' }
# xess_free_base: XeSS frame generation waits three quarters of an even slot between its pictures, not all of
# it: those waits hold the title's own thread (xepacing.rs), so the real frame rate goes up where the card is not the limit.
if ($opt['xess_free_base'] -eq '1') { $env:LARP_XESS_FG_SLOT_PERCENT = '75' }
# ram_lean: equal driver pipelines share one object (SHADDER v11.5, LARP_PSO_SHARE), and the ~190 MB of stored
# shader containers are read from their cache file, not kept as a copy in RAM (LARP_MAP_SHADERS); idle pipeline workers give their empty heap pages back
# (LARP_HEAP_REST); upload memory comes in smaller blocks with one spare (LARP_PC_HEAP_LEAN). Same picture.
if ($opt['ram_lean'] -eq '1') { $env:LARP_PSO_SHARE = '1'; $env:LARP_MAP_SHADERS = '1'; $env:LARP_HEAP_REST = '1'; $env:LARP_PC_HEAP_LEAN = '1' }
# ram_lean under 24 GB of RAM: shadow pipelines no earlier run drew are made when first needed, not kept from the
# start (the driver held 700 MB for 2,707 of them, 2026-12-22). Those that were drawn are preloaded as before.
if ($opt['ram_lean'] -eq '1' -and -not $env:LARP_PRELOAD_NO_DEPTH) {
    $ramGb = try { (Get-CimInstance Win32_ComputerSystem -ErrorAction Stop).TotalPhysicalMemory / 1GB } catch { 0 }
    if ($ramGb -gt 0 -and $ramGb -lt 24) { $env:LARP_PRELOAD_NO_DEPTH = 'drawn' }
}
# ram_prefetch: memory of the game Windows wrote to the page file is read back in the background while 1 GB of RAM
# or more is free, so the game does not wait for the disk (LARP_RAM_PREFETCH). Nothing is pinned or changed.
if ($opt['ram_prefetch'] -eq '1') { $env:LARP_RAM_PREFETCH = '1' }
# ram_v115 (SHADDER v11.5): the title's 6.1 GiB physical-page sections committed page by page as they are
# mapped (LARP_XMEM_LAZY_COMMIT=1), and the decoded zlib working set at 48 MB unless inflate_cache asks for more.
if ($opt['ram_v115'] -eq '1') {
    $env:LARP_XMEM_LAZY_COMMIT = '1'
    if ($opt['inflate_cache'] -ne '1') { $env:LARP_INFLATE_CACHE_MB = '48' }
}
# stability_guards (SHADDER v11.5): byte-checked guards in the title's code against crashes and hangs:
# record pools 2x, full-pool trap, vehicle pool free-list loops/races, deleted child entities,
# record-set wraparound, stranded job workers (LARP_STABILITY_GUARDS=1).
if ($opt['stability_guards'] -eq '1') { $env:LARP_STABILITY_GUARDS = '1' }
# detailed_logs also has the engine write its own memory account (by pool) every 10 s (LARP_MEM_LOG=1).
if ($opt['detailed_logs'] -eq '1') { $env:LARP_MEM_LOG = '1' }
# gpu_times: the engine writes, every 5 s, the card's time a frame by program (LARP_CARD_TIMES; timestamps cost some fps).
if ($opt['gpu_times'] -eq '1') { $env:LARP_CARD_TIMES = '1' }
# pso_prebind: every pipeline made before the world is bound once on a private list at the start (LARP_PSO_PREBIND), so
# the driver's first-use work, one lock for all threads, is not met while driving. detailed_logs names binds over 2 ms.
if ($opt['pso_prebind'] -eq '1') { $env:LARP_PSO_PREBIND = '1' }
# recent_pipelines: the start preloads the pipelines the last three runs drew, not all any run ever drew; that list only
# grows (4,354 after ten days, 1,500 used in a run, some 0.3 MB of RAM each). Others are made at first draw (LARP_DRAWN_RUNS=3).
if ($opt['recent_pipelines'] -eq '1') { $env:LARP_DRAWN_RUNS = '3' }
# fresh_writes: memory the title's streaming is about to overwrite whole is not first read back from the page file
# (LARP_FRESH_WRITES=1).
if ($opt['fresh_writes'] -eq '1') { $env:LARP_FRESH_WRITES = '1' }
# ssd_heap: the title's three great blocks of memory (2.3 GB) are backed by a temporary file on the cache folder's SSD, not by
# the page file, where a page file is on a hard disk; 1.5 GB of the SSD stays free (LARP_SSD_HEAP=auto).
if ($opt['ssd_heap'] -eq '1') { $env:LARP_SSD_HEAP = 'auto' }
# direct_reads: the title's files are read past Windows' file cache, as the console reads them. The cache took a page of RAM
# for every byte streamed (60-100 MB a second), and the title's own memory went to a disk for it.
# Files on a hard disk are still read through the cache (LARP_DSTORAGE_DIRECT=1).
if ($opt['direct_reads'] -eq '1') { $env:LARP_DSTORAGE_DIRECT = '1' }
# hand_shaders: eight of the title's compute programs (fog, indirect light, reflections) as Coroq wrote them by hand for less
# work on the card, in shader-replace\by-hand; the same picture (LARP_HAND_SHADERS=1).
if ($opt['hand_shaders'] -eq '1') { $env:LARP_HAND_SHADERS = '1' }
# free_copies: streamed textures' levels are copied without a wait for the card's second queue where nothing can have read what
# they are copied into (LARP_FREE_COPIES=1).
if ($opt['free_copies'] -eq '1') { $env:LARP_FREE_COPIES = '1' }
# fast_textures: the title's cap on finer texture levels follows the frames and the card's memory instead of 5 a frame, their
# reads keep the order the title asked in, and what they upload is spread over the frames (LARP_FAST_TEXTURES=1).
if ($opt['fast_textures'] -eq '1') { $env:LARP_FAST_TEXTURES = '1' }
# texture_keep: a texture stays fine for 15 s after it was last in view while there is room for it, where the title lets it go
# after half a second and reads it again when the camera turns back (LARP_TEXTURE_KEEP=15).
if ($opt['texture_keep'] -eq '1') { $env:LARP_TEXTURE_KEEP = '15' }
# textures_around: what stands within 120 m of the camera has its fine textures before it is in view, where the title asks for them
# only once it is; from 54 km/h on that is 220 to 260 m along the way, for where the car will be in two seconds. The distance shrinks
# while the card, the RAM or the disk have little to spare (LARP_TEXTURES_AROUND=120).
if ($opt['textures_around'] -eq '1') { $env:LARP_TEXTURES_AROUND = '120' }
# finer_textures: with DLSS, FSR or XeSS textures are loaded for the size of the screen, not of the smaller picture the title
# draws; only while there is ample room (LARP_FINER_TEXTURES=1).
if ($opt['finer_textures'] -eq '1') { $env:LARP_FINER_TEXTURES = '1' }
# drive_textures: textures get finer above 100 km/h too, where the title stops at small things, while the reads keep up; two
# more threads read while many reads wait (LARP_FAST_DRIVE_TEXTURES=1, LARP_READ_HELPERS=2).
if ($opt['drive_textures'] -eq '1') { $env:LARP_FAST_DRIVE_TEXTURES = '1'; $env:LARP_READ_HELPERS = '2' }
# quick_reads: neighbouring pieces of a file are read together, and the disk of the unpacked textures is waited for 25 ms at the
# most. On in the engine; 0: each piece alone, and that disk is waited for (LARP_READ_RUNS=0, LARP_STORE_PATIENCE=0).
if ($opt['quick_reads'] -eq '0') { $env:LARP_READ_RUNS = '0'; $env:LARP_STORE_PATIENCE = '0' }
# world_loader: the title's thread that puts trees, cars' parts and buildings into the world is lifted from its lowest priority
# while it is late, and only then (LARP_WORLD_LOADER=late); and small things nearby no longer drop out for a picture, as the title
# finds the area it draws in full detail to the last digit (LARP_NEAR_DETAIL=1).
if ($opt['world_loader'] -eq '1') { $env:LARP_WORLD_LOADER = 'late'; $env:LARP_NEAR_DETAIL = '1' }
# soft_arrival: houses, walls and props that finish loading in view come in within 300 ms instead of from one picture to the next, and
# the picture of a tree far away stays behind the tree until that is all there (LARP_FADE_IN=1, LARP_TREE_CHANGE=1).
if ($opt['soft_arrival'] -eq '1') { $env:LARP_FADE_IN = '1'; $env:LARP_TREE_CHANGE = '1' }
# light_probes: the light from everywhere is measured at squares of 16 pixels instead of 32 while an upscaler has the picture drawn
# smaller, so that the shade under a car does not swarm (LARP_LIGHT_PROBES=1).
if ($opt['light_probes'] -eq '1') { $env:LARP_LIGHT_PROBES = '1' }
# mods: the files in bin\mods (the launcher's page Modlar; the native version reads the same folder). 0: none is loaded.
if ($opt['mods'] -eq '0') { $env:LARP_NO_MODS = '1' }
# crash_catch: three places where the game ends for certain answer "nothing" instead: a full pool of render records, a model
# asked for by the handle of no model, a pack's entry without a type. On in the engine; 0 leaves the title's code as it is.
if ($opt['crash_catch'] -eq '0') { $env:LARP_RECORD_POOL_CATCH = '0'; $env:LARP_MODEL_NONE_GUARD = '0'; $env:LARP_ENTRY_TYPE_GUARD = '0' }
# title_guards: eight more places where the title's own code ends the game or writes past a list, an explosion's sprites whose
# count can be anything, and a crash that never closes (15 s). On in the engine; 0 leaves the title's code as it is.
if ($opt['title_guards'] -eq '0') { $env:LARP_TITLE_GUARDS = '0' }
# title_heap_high: the title's graphics heap (174 MB, read by every frame's shaders) is the last Windows moves off a full card.
if ($opt['title_heap_high'] -eq '1') { $env:LARP_RESIDENCY_TITLE_HEAP = '1' }
# water_glass: windows and windscreens seen from under water show what is behind them; the console shows them black.
if ($opt['water_glass'] -eq '1') { $env:LARP_WATER_GLASS = '1' }
# cpu_patch: console processor instructions this PC's lacks (Intel) are replaced where they first fault, not emulated by an
# exception each time. On in the engine; nothing on a processor that has them (LARP_CONSOLE_INSN_PATCH).
if ($opt['cpu_patch'] -eq '0') { $env:LARP_CONSOLE_INSN_PATCH = '0' }
# card_reserve: Windows is asked to keep the game's part of the card's memory on the card; cards of 3-12 GB (LARP_CARD_RESERVE=auto).
if ($opt['card_reserve'] -eq '1') { $env:LARP_CARD_RESERVE = 'auto' }
# known_variants: some 600 pipelines the game makes only in play are made with the others at the start (LARP_KNOWN_VARIANTS=1).
if ($opt['known_variants'] -eq '1') { $env:LARP_KNOWN_VARIANTS = '1' }
# direct_writes: the game's data for the card is written straight into the card's memory (Resizable BAR, Windows 11 24H2),
# not through the copy queue; as before where the PC cannot (LARP_HEAP_DIRECT=1, LARP_OBJECT_DIRECT=1).
if ($opt['direct_writes'] -eq '1') { $env:LARP_HEAP_DIRECT = '1'; $env:LARP_OBJECT_DIRECT = '1' }
# amd_fixes: two forms of shader translation AMD's compiler was seen to get wrong are written another way; read on AMD cards
# only, where the shaders are translated again once (LARP_AMD_PLAIN_BRANCHES=1, LARP_HEAP_NONUNIFORM=default).
if ($opt['amd_fixes'] -eq '1') { $env:LARP_AMD_PLAIN_BRANCHES = '1'; $env:LARP_HEAP_NONUNIFORM = 'default' }
# sticky_keys_guard: Shift pressed five times opens no Windows question while the game's window is in front; put back when it
# is not and when the game ends (LARP_STICKY_KEYS_GUARD=1).
if ($opt['sticky_keys_guard'] -eq '1') { $env:LARP_STICKY_KEYS_GUARD = '1' }
# pipeline_pin: the few pages the driver reads to bind a pipeline (some 140 MB for 7,000) are found in the menu and locked
# in RAM, so a list thread never waits for a disk while driving (LARP_PSO_PIN=1).
if ($opt['pipeline_pin'] -eq '1') { $env:LARP_PSO_PIN = '1' }
# driver_cache_ssd: where the NVIDIA driver's own shader cache folder is on a hard disk, this program alone is given one
# on an SSD (LocalLow or beside the game's cache). Nothing is moved or deleted (LARP_DRIVER_CACHE_HOME=auto).
if ($opt['driver_cache_ssd'] -eq '1') { $env:LARP_DRIVER_CACHE_HOME = 'auto' }
if ($opt['detailed_logs'] -eq '1') { $env:LARP_PSO_BIND_TRACE_US = '2000' }
# hitch_stacks: while a frame is later than 110 ms, every thread's stack goes to logs\takilma-yigin.log (LARP_HITCH_STACKS).
if ($opt['hitch_stacks'] -eq '1') { $env:LARP_HITCH_STACKS = Join-Path $here 'logs\takilma-yigin.log' }
# anisotropy16: 16x anisotropic filtering, given to the engine as LARP_ANISOTROPY = 16 with the tier's value below.
# fg_low_latency: 2 back buffers instead of 4 while Streamline owns the swap chain (DLSS frame generation, MFG
# Unlocker): fewer of the title's frames wait in the queue, so less delay. VODKA 0.5.2 went back to 2 for its
# 'DLSS Frame Gen Pacing Fix' (4 gave a present sawtooth). 0 (default): larp's 4.
if ($opt['fg_low_latency'] -eq '1') { $env:LARP_SL_BUFFERS = '2' }
# fast_inflate: DirectStorage's zlib streams inflated by libdeflate (LARP_INFLATE=fast; ~9% faster in a synthetic
# test). cold_skip: refreshes pass over 2 MiB chunks of game memory nothing wrote in (LARP_COLD_SKIP=1, from
# MiniXS). Both programs from 2026-12-13 on; 0 (default): off.
if ($opt['fast_inflate'] -eq '1') { $env:LARP_INFLATE = 'fast' }
if ($opt['cold_skip'] -eq '1') { $env:LARP_COLD_SKIP = '1' }
# ray_reconstruction: DLSS Ray Reconstruction in place of DLSS Super Resolution where the game's G-buffer and camera
# are there (LARP_RR; programs from larp 1.3.1 on, bin\dlss\nvngx_dlssd.dll). Falls back to Super Resolution by itself.
if ($opt['ray_reconstruction'] -eq '1') { $env:LARP_RR = '1' }
# neural_rendering: VODKA's built-in DLSS 5 (dlss::nr, LARP_NEURAL_RENDERING; F10 > Picture > DLSS 5 (built-in) switches it
# live). RTX 20/30/40 take the pinned openNR 310.9.16 file in bin\dlss-nr-compat\ (the engine checks its SHA-256 itself):
# copied there from a matching copy already in the package (GITC-Uplift\, mfg\, also the launcher's download kept
# off as mfg\nvngx_dlssnr.dll.kapali) when it is not there yet. RTX 50 use
# NVIDIA's signed file through NGX. Not together with DLSS 5 Uplift (ReShade).
if ($opt['neural_rendering'] -eq '1') {
    $nrDir = Join-Path $bin 'dlss-nr-compat'; $nrDll = Join-Path $nrDir 'nvngx_dlssnr.dll'
    $nrSha = 'CDFA6C1EC784867182164C7836F324F087B5C9F374D0C9FE46F54999FEABF3ED'
    if (-not (Test-Path -LiteralPath $nrDll)) {
        foreach ($c in (Join-Path $bin 'GITC-Uplift\nvngx_dlssnr.dll'), (Join-Path $bin 'mfg\nvngx_dlssnr.dll'), (Join-Path $bin 'mfg\nvngx_dlssnr.dll.kapali')) {
            if ((Test-Path -LiteralPath $c) -and (Get-FileHash -LiteralPath $c -Algorithm SHA256).Hash -eq $nrSha) {
                New-Item -ItemType Directory -Force -Path $nrDir | Out-Null
                Copy-Item -LiteralPath $c -Destination $nrDll
                Write-Host "DLSS 5 (yerlesik): openNR dosyasi kopyalandi ($c)"
                break
            }
        }
    }
    if (-not (Test-Path -LiteralPath $nrDll)) { Write-Host 'UYARI: neural_rendering = 1 ama bin\dlss-nr-compat\nvngx_dlssnr.dll yok (RTX 50 disinda gerekli): launcher''dan DLSS 5''i indir' }
    if (Test-Path -LiteralPath (Join-Path $bin 'dxgi.dll')) { Write-Host 'UYARI: bin\dxgi.dll (ReShade / DLSS 5 Uplift) de acik: ikisi birden DLSS 5 calistirir' }
    $env:LARP_NEURAL_RENDERING = '1'
    # The model's working size, each side as a part of the picture's (F10 > DLSS 5 model size changes it live).
    $env:LARP_NR_SCALE = $opt['neural_rendering_scale']
}
# MFG Unlocker (github.com/dashdogy/MFG-Unlocker; the launcher downloads it into bin\mfg\): DLSS frame
# generation 2x-4x on RTX 30/20 too. The program loads it before NVIDIA Streamline (bin\streamline\) and then
# sends frame generation through Streamline. Its menu opens in game with Backspace; with nvngx_dlssnr.dll in
# bin\mfg\ that menu also has DLSS 5. 0 (default): nothing of it is loaded.
# dlss_int8: the INT8 package's own DLSS frame generation on RTX 30, without MFG Unlocker (bin\dlss-int8, loaded by the
# engine before Streamline; streamline.rs load_dlss_int8). The two cannot share a process, so MFG Unlocker is not loaded.
$int8On = $false
if ($opt['dlss_int8'] -eq '1') {
    if (Test-Path -LiteralPath (Join-Path $bin 'dlss-int8\dlssg_sm86.dll')) {
        $env:LARP_DLSS_INT8 = 'auto-int8'; $env:LARP_DLSS_INT8_FG = '1'; $env:LARP_DLSS_INT8_DIR = Join-Path $bin 'dlss-int8'
        $int8On = $true
        Write-Host 'DLSS INT8: acik (RTX 30 DLSS kare uretimi, MFG Unlocker yuklenmez)'
    } else { Write-Host 'UYARI: dlss_int8 = 1 ama bin\dlss-int8 yok: launcher''dan indir' }
}
if ($opt['mfg_unlocker'] -eq '1' -and -not $int8On) {
    $mfgDll = Join-Path $bin 'mfg\MFGUnlocker.dll'
    if (Test-Path -LiteralPath $mfgDll) {
        # The engine takes the DLL's path in LARP_MFG_UNLOCKER itself.
        $env:LARP_MFG_UNLOCKER = $mfgDll
        $dlss5 = Test-Path -LiteralPath (Join-Path $bin 'mfg\nvngx_dlssnr.dll')
        Write-Host ("MFG Unlocker: acik (oyunda Backspace menusu){0}" -f $(if ($dlss5) { ', DLSS 5 dosyasi var' } else { '' }))
    } else {
        Write-Host 'MFG Unlocker: options.ini acik diyor ama bin\mfg\MFGUnlocker.dll yok; baslaticidan indir (Calisma dosyalari).'
    }
}
# (Engine: an unset LARP_MFG_UNLOCKER loads nothing; '0' would be read as a path.)
# ---- Engine: what the base launcher gives the engine (the base launcher), by the card's memory ----
# shadder_tier auto: the engine's pick (6 GB or less: 6gb_smooth, up to 12 GB: 8gb_high, more: 16gb_ultra). Each
# 'tier' value below takes the tier's; a value set in options.ini (launcher: Motor) wins.
function Get-VramGb {
    $best = 0
    try {
        Get-ChildItem 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | ForEach-Object {
            $v = (Get-ItemProperty -LiteralPath $_.PSPath -Name 'HardwareInformation.qwMemorySize' -ErrorAction SilentlyContinue).'HardwareInformation.qwMemorySize'
            if ($v -and [double]$v -gt $best) { $best = [double]$v }
        }
    } catch { }
    if ($best -le 0) { return 0 }
    [int][math]::Max(1, [math]::Round($best / 1GB))
}
$vramGb = Get-VramGb
$tier = $opt['shadder_tier']
if ($tier -eq 'auto') { $tier = if ($vramGb -gt 12) { '16gb_ultra' } elseif ($vramGb -gt 6) { '8gb_high' } else { '6gb_smooth' } }
$tiers = @{
    '6gb_smooth'  = @{ stream = '1850'; card = '4800'; kept = '128'; arena = '256'; aniso = '8'; rtmin = 'on'; rtpos = '256'; fast = 'off' }
    '6gb_max_fps' = @{ stream = '1800'; card = '4700'; kept = '128'; arena = '256'; aniso = '8'; rtmin = 'on'; rtpos = '192'; fast = 'off' }
    '8gb_high'    = @{ stream = '3200'; card = 'default'; kept = '256'; arena = '256'; aniso = '16'; rtmin = 'auto'; rtpos = '384'; fast = 'auto' }
    '16gb_ultra'  = @{ stream = 'default'; card = 'default'; kept = 'default'; arena = '256'; aniso = '16'; rtmin = 'off'; rtpos = '512'; fast = 'all' }
}
$t = $tiers[$tier]
function Get-TierValue([string]$Key, [string]$TierKey) { if ($opt[$Key] -eq 'tier') { $t[$TierKey] } else { $opt[$Key] } }
$streamBudget = Get-TierValue 'stream_budget' 'stream'
$cardBudget = Get-TierValue 'card_budget' 'card'
# texture_budget console: streamed textures keep the console's own budget (Series X 1855 MB, Series S 1029) while
# stream_budget lowers the rest; at 3200 a Series X's textures had 952 MB, less than a Series S's (LARP_STREAM_TEXTURES).
if ($opt['texture_budget'] -eq 'console') { $env:LARP_STREAM_TEXTURES = 'console' }
Write-Host "WERFESR: kademe $tier (ekran karti $vramGb GB), doku butcesi $streamBudget, kart butcesi $cardBudget"
$env:LARP_LOG = 'info'
$env:NO_COLOR = '1'
$env:LARP_GAME_DIR = $gameDir
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
$env:LARP_XESS_PATH = Join-Path $bin 'xess'
if (Test-Path -LiteralPath (Join-Path $bin 'streamline\sl.interposer.dll')) { $env:LARP_STREAMLINE_DIR = Join-Path $bin 'streamline' }
$bindings = Join-Path $bin 'bindings.ini'
if ($opt['mouse_keyboard'] -eq '1' -and (Test-Path -LiteralPath $bindings)) { $env:LARP_MNK_BINDINGS = $bindings }
# The engine takes the mouse's camera turn and inversion from bindings.ini (AimSensitivity: radians per count,
# 0.0015 its own; InvertY), not from the environment: the launcher's mouse settings go there before the start.
# mouse_sensitivity 'default' and mouse_invert_y 0 leave the file as F10 > Controls left it.
function Set-BindingLine([string]$Path, [string]$Key, [string]$Value) {
    $text = [IO.File]::ReadAllText($Path)
    $eol = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    $rx = '(?mi)^[ \t]*' + [regex]::Escape($Key) + '[ \t]*=[^\r\n]*'
    $new = if ([regex]::IsMatch($text, $rx)) { [regex]::Replace($text, $rx, "$Key = $Value", 1) } else { $text.TrimEnd("`r", "`n") + $eol + "$Key = $Value" + $eol }
    if ($new -cne $text) { [IO.File]::WriteAllText($Path, $new, (New-Object Text.UTF8Encoding($false))) }
}
if (Test-Path -LiteralPath $bindings) {
    try {
        if ($opt['mouse_sensitivity'] -ne 'default') { Set-BindingLine $bindings 'AimSensitivity' $opt['mouse_sensitivity'] }
        if ($opt['mouse_invert_y'] -eq '1') { Set-BindingLine $bindings 'InvertY' '1' }
    } catch { Write-Host "UYARI: bindings.ini'ye fare ayari yazilamadi: $($_.Exception.Message)" }
}
$env:LARP_OVERLAY_THEME = 'werfesr'
$env:LARP_RT = 'hardware'
$kept = Get-TierValue 'kept_mips_mb' 'kept'; if ($kept -ne 'default') { $env:LARP_KEPT_MIPS_MB = $kept }
$env:LARP_ARENA_KEEP = Get-TierValue 'arena_keep_mb' 'arena'
# ram_lean: 64 MB of returned streaming pages kept committed, as SHADDER v11.5 does up to 16 GB RAM (a set arena_keep_mb wins).
if ($opt['ram_lean'] -eq '1' -and $opt['arena_keep_mb'] -eq 'tier' -and [int]$env:LARP_ARENA_KEEP -gt 64) { $env:LARP_ARENA_KEEP = '64' }
$aniso = if ($opt['anisotropy16'] -eq '1') { '16' } else { Get-TierValue 'anisotropy' 'aniso' }; if ($aniso -ne '1') { $env:LARP_ANISOTROPY = $aniso }
$rtmin = Get-TierValue 'rt_minimize_memory' 'rtmin'; if ($rtmin -eq 'on') { $env:LARP_RT_MINIMIZE_MEMORY = '1' } elseif ($rtmin -eq 'off') { $env:LARP_RT_MINIMIZE_MEMORY = '0' }
$env:LARP_RT_POSITIONS_MB = Get-TierValue 'rt_positions_mb' 'rtpos'
$fast = Get-TierValue 'rt_fast_trace' 'fast'; if ($fast -eq 'off') { $env:LARP_RT_FAST_TRACE = '0' } elseif ($fast -eq 'all') { $env:LARP_RT_FAST_TRACE = 'all' }
if ($opt['dstorage_cache_gb'] -ne 'default') { $env:LARP_DSTORAGE_CACHE_GB = $opt['dstorage_cache_gb'] }
$env:LARP_FMA_SPLIT = $opt['fma_split']
$env:LARP_HAIR_TILE_SHADOWS = $opt['hair_tile_shadows']
if ($opt['weather_fix'] -eq '1') { $env:LARP_WEATHER_FIX = '1' }
if ($opt['recording_threads'] -eq 'default') { $env:LARP_SUBRENDER_WORKERS = [string][Math]::Min(8, [Math]::Max(5, [int][Math]::Floor([Environment]::ProcessorCount / 2))) }
$env:LARP_LAZY_PIPELINES = $opt['lazy_pipelines']
$env:LARP_PERF_OVERLAY = $opt['perf_overlay_start']
if ($opt['hide_pipeline_banner'] -eq '1') { $env:LARP_HIDE_PIPELINE_BANNER = '1' }
if ($opt['async_compute'] -eq '0') { $env:LARP_ASYNC_COMPUTE = '0' }
# (the engine places it only when asked: until 2.8 a 1 here was never passed on)
$env:LARP_PARACHUTE_GUARD = $opt['parachute_guard']
if ($opt['gpu_crash_diag'] -eq '1') { $env:LARP_D3D12_DRED = '1' }
if ($opt['vsync'] -eq '1') { $env:LARP_VSYNC = '1' }
if ($opt['fg_fps_cap'] -ne 'off') { $env:LARP_FG_FPS_CAP = $opt['fg_fps_cap'] }
# The base launcher has no tearing by default: always on here, `no_tearing` in options.ini changes nothing.
$env:LARP_NO_TEARING = '1'
$uw = $opt['ultrawide']
if ($uw -eq 'auto') {
    try { Add-Type -AssemblyName System.Windows.Forms; $sc = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $uw = if ($sc.Height -gt 0 -and [math]::Abs($sc.Width / $sc.Height - 1.6) -lt 0.05) { '1' } else { '0' } } catch { $uw = '0' }
}
$env:LARP_ULTRAWIDE = $uw
# the base's launcher always names the output size (LARP_RESOLUTION); without it the engine took the console's 4K.
$resLine = Get-Content -LiteralPath (Join-Path $here 'data\7952987A\settings.ini') -ErrorAction SilentlyContinue | Where-Object { $_ -match '^\s*resolution\s*=\s*([0-9]{3,5}x[0-9]{3,5})\s*$' } | Select-Object -First 1
$env:LARP_RESOLUTION = if ($resLine -match '([0-9]{3,5}x[0-9]{3,5})') { $Matches[1] } else { '1920x1080' }

# Co-op (two players in one world, docs\werfesr-coop.md): off unless asked for.
if ($opt['coop'] -ne 'off') { $env:LARP_COOP = $opt['coop']; Write-Host "co-op: $($opt['coop'])" }

# The Turkish patch beside the program, brought up to date before the game starts (tr-guncelle.ps1).
if (-not $Shaders -and $opt['tr_patch_update'] -eq '1' -and (Test-Path (Join-Path $bin 'tr-guncelle.ps1'))) {
    try { & (Join-Path $bin 'tr-guncelle.ps1') -Bin $bin -GameDir $gameDir } catch { Write-Host "TR yama: guncelleme bakilamadi: $($_.Exception.Message)" }
}

# Language: `language = <value>` in data\7952987A\settings.ini (F10 menu writes it). The Turkish patch
# (winmm.dll) is active only for turkce: otherwise it is renamed to winmm.dll.kapali, and back again.
function Get-LarpLanguage([string]$SettingsFile) {
    # `game_language` (ours); an older `language = <one of ours>` line is still read.
    $lang = 'default'
    $ours = @('turkce', 'english', 'francais', 'deutsch', 'italiano', 'espanol', 'espanol_mx', 'portugues_br', 'portugues_pt', 'polski', 'russkiy', 'korean', 'chinese')
    if (Test-Path -LiteralPath $SettingsFile) {
        foreach ($line in Get-Content -LiteralPath $SettingsFile) {
            $t = ($line -replace ';.*$', '').Trim()
            if ($t -match '^game_language\s*=\s*(\S+)') { return $Matches[1].ToLowerInvariant() }
            if ($t -match '^language\s*=\s*(\S+)' -and $ours -contains $Matches[1].ToLowerInvariant()) { $lang = $Matches[1].ToLowerInvariant() }
        }
    }
    $lang
}
$locales = @{ turkce = 'en-US'; english = 'en-US'; francais = 'fr-FR'; deutsch = 'de-DE'; italiano = 'it-IT'
    espanol = 'es-ES'; espanol_mx = 'es-MX'; portugues_br = 'pt-BR'; portugues_pt = 'pt-PT'; polski = 'pl-PL'
    russkiy = 'ru-RU'; korean = 'ko-KR'; chinese = 'zh-TW' }
$dllOn = Join-Path $bin 'winmm.dll'
$dllOff = Join-Path $bin 'winmm.dll.kapali'
$trInstalled = (Test-Path -LiteralPath $dllOn) -or (Test-Path -LiteralPath $dllOff)
$langValue = Get-LarpLanguage (Join-Path $here 'data\7952987A\settings.ini')
if ($langValue -ne 'default' -and -not $locales.ContainsKey($langValue)) {
    Write-Host "dil: $langValue taninmiyor, default sayildi"
    $langValue = 'default'
}
$lang = if ($langValue -eq 'default') { if ($trInstalled) { 'turkce' } else { 'english' } } else { $langValue }
if ($Plain) { $lang = 'english' }
$trState = 'kurulu degil'
if ($trInstalled -and -not $Shaders) {
    try {
        if ($lang -eq 'turkce') {
            if (-not (Test-Path -LiteralPath $dllOn)) { Move-Item -LiteralPath $dllOff -Destination $dllOn -Force }
            $trState = 'acik'
        } else {
            if (Test-Path -LiteralPath $dllOn) { Move-Item -LiteralPath $dllOn -Destination $dllOff -Force }
            $trState = 'kapali'
        }
    } catch {
        Write-Host "TR yama acilip kapatilamadi: $($_.Exception.Message)"
        $trState = if (Test-Path -LiteralPath $dllOn) { 'acik' } else { 'kapali' }
    }
}
if (-not $Plain) { $env:LARP_LOCALE = $locales[$lang] }
Write-Host "dil: $langValue ($($env:LARP_LOCALE)), TR yama: $trState"

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
# A log file per opt-in feature and a 10 s VRAM summary (logs\ozellikler\<feature>.log, the engine's featlog);
# the run before is kept as logs\ozellikler-onceki.
$featLogs = Join-Path $logs 'ozellikler'
$featPrev = Join-Path $logs 'ozellikler-onceki'
if (-not $Shaders) { try {
    if (Test-Path -LiteralPath $featLogs) {
        if (Test-Path -LiteralPath $featPrev) { Remove-Item -LiteralPath $featPrev -Recurse -Force }
        Rename-Item -LiteralPath $featLogs -NewName 'ozellikler-onceki'
    }
} catch { Write-Host "UYARI: onceki ozellik loglari tasinamadi: $($_.Exception.Message)" } }
$env:LARP_FEATURE_LOG_DIR = $featLogs
# Long frames that come like a clock are looked at once a run: whose code ran in them goes to the log and here.
$env:LARP_HITCH_RHYTHM = Join-Path $featLogs 'ritim.log'
Set-Location $here
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($streamBudget -ne 'default') { $args_ += @('--stream-budget', $streamBudget) }
if ($cardBudget -ne 'default') { $args_ += @('--card-budget', $cardBudget) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "options.ini: $($opt['frame_rate']) frames a second, stream budget $streamBudget, card budget $cardBudget"
Write-Host "mouse and keyboard: $(if ($opt['mouse_keyboard'] -eq '1') { 'on' } else { 'off' }), button pictures: $($opt['button_prompts']), Turkish patch: $trState"
Write-Host "log:  $log"
$exe = Join-Path $bin 'GTA6.exe'
# A new program left beside the old one while the game was running: put in place now.
$newExe = Join-Path $bin 'GTA6.new.exe'
if (Test-Path $newExe) {
    try { Move-Item -LiteralPath $newExe -Destination $exe -Force; Write-Host 'yeni surum yerine kondu (GTA6.new.exe -> GTA6.exe)' }
    catch { Write-Host "yeni surum yerine konamadi: $($_.Exception.Message)" }
}
if (-not (Test-Path $exe)) { $exe = Join-Path $bin 'larp.exe' }
$shaderStop = Join-Path $logs 'shader-dur.txt'
if ($Shaders) {
    Remove-Item env:LARP_FEATURE_LOG_DIR, env:LARP_HITCH_RHYTHM
    $shaderLog = Join-Path $logs 'shader.log'
    $a = @('shaders', '--stop', "`"$shaderStop`"")
    $known = Join-Path $bin 'pipelines.list'
    if (Test-Path -LiteralPath $known) { $a += @('--known', "`"$known`"") }
    if ($Shaders -ne 'look') { $a += '--prepare' }
    if ($Shaders -eq 'again') { $a += '--again' }
    $p = Start-Process -FilePath $exe -ArgumentList $a -NoNewWindow -PassThru -RedirectStandardOutput $shaderLog -RedirectStandardError "$shaderLog.err"
    $null = $p.Handle
    # The player goes on using the PC meanwhile.
    try { $p.PriorityClass = 'BelowNormal' } catch { }
    $p.WaitForExit()
    [IO.File]::AppendAllText($shaderLog, "EXIT $($p.ExitCode)`r`n")
    exit $p.ExitCode
}
# Shaders are being prepared (the launcher's button): that and the game cannot run together. What is made is kept.
$work = $null
if ([Threading.Mutex]::TryOpenExisting('Local\PANDIK-shader', [ref]$work)) {
    $work.Dispose()
    Write-Host 'shader hazirlama suruyor: durduruluyor, hazirlananlar kalir...'
    [IO.File]::WriteAllText($shaderStop, 'dur')
    for ($i = 0; $i -lt 300; $i++) {
        $work = $null
        if (-not [Threading.Mutex]::TryOpenExisting('Local\PANDIK-shader', [ref]$work)) { break }
        $work.Dispose(); Start-Sleep -Milliseconds 200
    }
}
# The native version's saves (data-native\, "PANDIK Launcher Native.bat"): the newest of both goes to both, before either starts.
if (Test-Path -LiteralPath (Join-Path $here 'data-native')) {
    try {
        . (Join-Path $bin 'native.ps1')
        Initialize-NativePaths $here
        $nativeOpen = (Get-NativeRunning) -eq 'game'
        if (Stop-NativeWork) { Write-Host 'native: arkadaki shader derlemesi durduruldu, yaptiklari kalir' }
        $was = Invoke-SharedSaves $here
        if ($was) { Write-Host "kayitlar: en yenisi $was tarafindaydi, ikisi de guncellendi" }
    } catch { Write-Host "kayitlar esitlenemedi: $($_.Exception.Message)" }
    if ($nativeOpen) { throw 'Native surumu acik. Ikisi ayni anda calismaz: once onu kapat.' }
}
$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
# the base's launcher runs the engine above normal priority.
if ($opt['above_normal_priority'] -eq '1') { try { $p.PriorityClass = 'AboveNormal' } catch { } }
# Kendi trainer'in (trainer.ini, launcher > Calisma dosyalari): a hidden helper waits while the game runs and
# starts the player's injector after the delay. Off unless the player turned it on.
$trainerIni = Join-Path $here 'trainer.ini'
if ((Test-Path -LiteralPath $trainerIni) -and (Select-String -LiteralPath $trainerIni -Pattern '^\s*enabled\s*=\s*1\s*$' -Quiet)) {
    try {
        Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
            ('"' + (Join-Path $bin 'trainer-calistir.ps1') + '"'), '-PackageRoot', ('"' + $here + '"'), '-GamePid', $p.Id) | Out-Null
        Write-Host 'trainer: acik; enjektor oyun acildiktan sonra baslatilacak (logs\trainer.log)'
    } catch { Write-Host "trainer baslatilamadi: $($_.Exception.Message)" }
}
# detailed_logs: a hidden, idle-priority watcher writes one log per subject (logs\izleme\<time>\, izle.ps1)
# and after the exit lines up every hitch with what the PC was doing that second.
if ($opt['detailed_logs'] -eq '1' -and (Test-Path (Join-Path $bin 'izle.ps1'))) {
    try {
        Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
            ('"' + (Join-Path $bin 'izle.ps1') + '"'), '-PackageRoot', ('"' + $here + '"'), '-GamePid', $p.Id) | Out-Null
        Write-Host 'ayrintili loglar: acik (logs\izleme)'
    } catch { Write-Host "ayrintili loglar baslatilamadi: $($_.Exception.Message)" }
}
$p.WaitForExit()
# The engine's lines after launch.ps1's own in play.log, as bytes (oturum.ps1); a play.log another program
# holds open leaves them in play.log.err, which every reader of the log knows.
# The session's summary into logs\oturumlar.csv (oturum.ps1): the launcher's play time and frame-rate
# estimate. Never in the way of the exit code.
try { . (Join-Path $bin 'oturum.ps1'); [void](Complete-PlayLog $here); Update-SessionHistory $here ([string]$p.ExitCode) (Get-MainHardware) }
catch { Write-Host "oturum kaydi yazilamadi: $($_.Exception.Message)" }
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
