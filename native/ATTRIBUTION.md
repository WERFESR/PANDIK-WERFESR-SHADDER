# Third-Party & Upstream Attribution

Tequila is free and open-source software distributed under the GNU General Public License v3.0 or later ([LICENSE](LICENSE)).
In addition to Tequila's own development (**recompdev**, **Xmarc**), Tequila builds upon and adapts code and fixes from the following upstream open-source projects and community contributors:

## Upstream Projects
- **VODKA** (`skuza-oss/vodka`, up to v0.8.1, GPL-3.0-or-later): base runtime, D3D12 translation layer, shader translator, launcher foundation and its translation system, v0.8.0/v0.8.1 memory, CPU and audio work, 8–10 GB VRAM pool and copy-slab fixes, non-blocking logging, and frame-limit defaults.
- **larp-more-better (LMB)** (up to v0.7.0, GPL-3.0-or-later): stability and crash guards (`crashguard`, `recguard`, `rtultra`, WDDM paging-stall watchdog), visual safety clamps, native ray-tile sorting fixes, whole-refresh VSync, lock-free 64 KiB shadow radix page table, the ray-tile sort group wait and the weather fix.
- **larp-more-better (LMB) v0.8.1 "Beer RR"** (GPL-3.0-or-later): opt-in raw reflections for DLSS Ray Reconstruction, the "Max Ray Tracing" option in Tequila (`LARP_RR_RAW_TITLE=beer`), including the translator's raw sibling programs.
- **larp-more-better (LMB) v0.8.1** (GPL-3.0-or-later): DualSense speaker, police radio, Bluetooth haptics and PS5 feel, ported to Tequila by **Ememas07**.
- **larp-more-better (LMB) v0.8.1** (GPL-3.0-or-later): draw distance held every frame, tree quality above the title's own, hair in the sun's shadow tiles, water disturber order, opt-in `LARP_FG_CAMERA=projection` camera mode, `max_tex_upgrades_per_frame` floor on 12+ GiB cards, and dedicated `PresentQueue` default cleanup.
- **VODKA** v0.9.0 (GPL-3.0-or-later): raw mouse wheel, key binding, settings, launcher configuration, DirectStorage retry and task queue fixes.
- **VODKA** v0.9.1 (GPL-3.0-or-later): the order textures and geometry are read in and the protection of the first two readers, lamp shadow tiles (by **hodenbaer**), two mission crash guards, no heap destroyed on a frame's thread when RAM runs low, SDR after a refused HDR10 swap chain, the DLSS model by graphics card and the Ray Reconstruction model kept with older drivers (by **skuzadev**).
- **VODKA** v0.9.2 (GPL-3.0-or-later): DLSS Neural Rendering relapse backoff (`2fd4ae3d47`, by **hombagay**) and runtime-only SDK path entries in the warm pipeline manifest (`d00d4e7b46`, by **hombagay**).
- **VODKA** `3592afcf` (GPL-3.0-or-later): the Aspect ratio choice of the launcher and the longer list of resolutions (by **skuzadev**).
- **Whiskey** (`nerofrizzy`, GPL-3.0-or-later): core v0.4.0 performance, streaming, shader, and submission optimization work, subrender worker expansion, and paired shadow improvements.
- **NEAT** (`clemthohere/NEAT-Xbox-compatibility-layer`, v0.2.0, GPL-3.0-or-later): opt-in raw sun and lamp shadows for Ray Reconstruction and the RR guide decode fix.
- **larp-weather-fix** (`sov87`, GPL-3.0-or-later, via larp-more-better): the weather cycle fix.
- **VIctory Suspect** 2.4.0 (`DKSus17/Suspect`, GPL-3.0-or-later): the guards for the title's own code in `native/crates/larp-loader/src/title_guards/`, by **PengVIn**, **trustno1-coder** (Darner), **sanleesam** and **grosterr** (VODKA), and the **Kelvaroq** and **Coroq** contributors; each file names its own.
- **VIctory Suspect** 2.3.0 (`DKSus17/Suspect`, GPL-3.0-or-later): the "no model" check (`larp-loader/src/model_check.rs`, from **Kelvaroq-Resurrectum** 0.4.0), the card memory floor (`tequila-pc/src/render/card_reserve.rs`, after larp-more-better) and the keyboard shortcut guard (`larp-core/src/shortcuts.rs`, from **Coroq**).
- **VIctory Suspect** 3.0.1 (`DKSus17/Suspect`, GPL-3.0-or-later): the movements of moving shadows for frame generation (`render/shadowmotion.rs`, `shaders/shadow_motion.hlsl`) and the scenes it is measured with.
- **Clancy** 2.1.0 (`ka1qux/clancy-larp`, GPL-3.0-or-later): the guard for entries without a type (`larp-loader/src/entry_type.rs`).
- **Clancy** 2.2.0 (`ka1qux/clancy-larp`, GPL-3.0-or-later): how far a camera moves, turns or zooms in one frame before it counts as a cut (`render/generate.rs`, `View::cut_from`).
- **Tequila** 0.7.2 (`recompdev/tequila`, GPL-3.0-or-later): the views of textures that are gone (`render/views.rs`), typed views without slack (`render/decode.rs`), a larger pool of pages (`system/memory.rs`), and, with **Darner** (`engine/finer.rs`), textures as fine as the screen shows them and on a fast drive too (`larp-loader/src/texture_keep.rs`).
- **Coroq** 1.5.1 (GPL-3.0-or-later): the late thread that brings the world in (`larp-loader/src/world_loader.rs`).
- **PengVIn** (GPL-3.0-or-later), read in Coroq 1.5.1 and SHADDER 12.0: the area drawn in full detail, worked out in double precision (`larp-loader/src/near_detail.rs`).
- **SHADDER** 12.0 (GPL-3.0-or-later): the balance between readers, their helpers and their priorities (`tequila-pc/src/system/reads.rs`, `shield.rs`).
- **CptnTrainer**: the lists of places in `tequila-pc/src/trainer/places/`; **El1xr**: the keys of the persons' models.
- **Beer** (`readmet3xt-lab/Beer-by-Foxhound`), **Darner** (`tyr0nsur/Darner`) and **DarlingLucia** (GPL-3.0-or-later): smaller fixes adapted in earlier releases.

## Libraries & Community Contributions
- **D3D12 Memory Allocator (D3D12MA)** by **AMD** (MIT): GPU memory allocation backend (see `licenses/D3D12MA-LICENSE.txt` and `licenses/D3D12MA-NOTICES.txt`).
- **Unbounded** (The Unbounded Project Authors), SIL Open Font License 1.1: launcher and in-game overlay display type (see `launcher/src/fonts/` and `crates/larp-gpu/src/overlay/fonts/`).
- **VI-Ultrawide** by **outcome**: ultrawide aspect-ratio support (see `licenses/VI-Ultrawide-CREDITS.txt`).
- **VIrage** (`VIrage-bench/VIrage`, GPL-3.0-or-later): headless benchmark harness and flight routes used for Tequila v0.7 performance, streaming, and soak verification.
- **LarpCity** (`gamingwithhomie69/larpcity`), **deebsy**, **SASKOMANDO** & **wh0am-i**: warm pipeline manifest foundation and mod loader support.
- **PadLights** (`WaterFB/PadLights`): light colours of third-party RGB controllers, used with **WaterFB**'s permission and adapted by **Ememas07**.
- **Ememas07**: DualSense light bar and audio port, DualSense speaker over Bluetooth, controller light settings, Photo Mode pictures, Discord Rich Presence, mod loading order.
- **CubanLegend**: FPS caps above 60 without Frame Generation.
- **moistman7**: ultrawide pause map.
- **Katkat95**: shader progress speed and time left, launcher top bar, number fields and French texts.
- **lobomfz** (`VIctory-xmem`): memory utilities.
- **@ddxsuperman**: `LARP_HEAP_DIRECT` direct-heap path.
- **tomk134**: experimental Reflex Frame Warp support.
- **Yol**, **Mj** & **Toxik**: in-game testing of the 0.4.3 T-pose fix.
- **Devcloud**: tracking down the 0.4.3 ASI mod clash.
- **Devcloud**, **saintsrfb**, **Dark**, **Wr250r**, **exotxmarzog** & **Aces**: testing the 0.5.0 builds (stutters, crashes, DLSS 5, Support Bundles).
- **Community testers on Fluxer**: live testing, bug reports, and validation across 6–16 GB+ GPUs.

## The native version (`native/`, `crates/larp-pack`, `crates/larp-archive`)

- **Hustler** by CoinTosser (`git.gtahub.st/skodar/CoinTosser`, GPL-3.0-or-later): the game as a Windows program with its own Direct3D 12 renderer, input, sound and system parts, and the binding planner of its converter.
- **Darner** by TrustNo1 (`git.gtahub.st/TrustNo1/Darner`, v2026.12.23.01, GPL-3.0-or-later): the tools that make the program, the shader pack and the pipeline list from the player's own files, the fallback to the classic version, and most of the settings, DLSS, Ray Reconstruction, neural rendering, frame generation, Reflex, HDR and Frame Warp parts of the native renderer. Imported from the state before `632723e2`; its multiplayer was left out.
- **LarpSandwich Native** by MochaMishu (`git.gtahub.st/MochaMishu/LarpSandwich_Native`, v0.1.7-beta, GPL-3.0-or-later): the ideas of a list of often drawn pipelines and of keeping the driver's own compile threads on one core, even steps between generated pictures, XeSS frame generation as the native renderer uses it (by way of MrEikka's jaxe), ordinary memory for cards without Resizable BAR, and the form VI-Ultrawide's patches (by outcome) have in `engine/wide.rs`. Each place in the code names it. From its v0.2.x, as read in Tequila v1.0.0: what finishes loading in view comes in softly (`larp-loader/src/arrival.rs`, `arrival/trees.rs`), textures that change bit by bit (`render/fade.rs`), finished lists that do not wait for the job behind them (`engine/hand_over.rs`) and the joining of neighbours in the streaming pool.
- **Tequila v1.0.0** (`recompdev/tequila`, GPL-3.0-or-later): the streaming pool that asks Windows outside its lock (`system/streamed.rs`), and the measure for whether Windows has the finished pipelines (`render/driver.rs`).
- **VIctory Suspect Native 3.1.1** (`DKSus17/Suspect`, GPL-3.0-or-later): the comparison of code before it is changed (`engine/title_code.rs`).
- Opus 1.5.2 (`native/third-party/opus-1.5.2`, BSD-3-Clause).
