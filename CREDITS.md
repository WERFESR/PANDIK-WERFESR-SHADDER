# PANDİK — License & Open-Source Attribution

PANDİK is distributed under the **GNU General Public License v3.0 or later** (`LICENSE`).

## Third-Party Libraries & Components
- **D3D12 Memory Allocator (AMD, MIT):** `crates/larp-gpu/d3d12ma/`
- **libdeflate 1.27 (MIT):** `third-party/libdeflate-1.27/`
- **Opus 1.5.2 (BSD-3-Clause):** `third-party/opus-1.5.2/`
- **AMD FidelityFX CAS (MIT):** `crates/larp-gpu/src/cas/`
- **NVIDIA Image Scaling (MIT):** `crates/larp-gpu/src/nis/`
- **VI-Ultrawide (MIT):** `crates/larp-ultrawide/`
- **Coroq 1.5.1 (GPL-3.0-or-later):** the compute programs written by hand in `shaders/replace/by-hand/`, adapted to this layer's descriptors
- **Clancy 2.1.0 (ka1qux, GPL-3.0-or-later):** console instructions replaced where they first fault (`crates/larp-loader/src/console_patch.rs`), the guard for entries without a type (`apps/larp/src/entry_type.rs`), the list of pipelines made only in play (`known-variants.bin`), the fog tile bounds (after larp #2998) and the two AMD translation forms in `crates/larp-shader`
- **VIctory Suspect 2.3.0 (DKSus17, GPL-3.0-or-later):** the end of the 48-byte record pool (`apps/larp/src/poolend.rs`, by @sanleesam in VODKA), the "no model" check (`apps/larp/src/model_check.rs`, from Kelvaroq-Resurrectum 0.4.0), the card memory floor (`crates/larp-gpu/src/cardmem/reserve.rs`, after larp-more-better 740) and the keyboard shortcut guard (`crates/larp-core/src/shortcuts.rs`, from Coroq)
- **VIctory Suspect 2.4.0 and vodka-continued 1.1.2 (GPL-3.0-or-later):** the title guards (`crates/larp-loader/src/title_guards/`; the source of each is named in its file)
- **Coroq 1.5.1, Darner, PengVIn, SHADDER v12 (GPL-3.0-or-later):** the rules for late textures and objects: the world loader's rank (`world_loader.rs`, Coroq), the texture detail for the screen (`texture_keep.rs`, Darner), the full detail area in double precision (`near_detail.rs`, PengVIn), the balance of readers on a fast drive (SHADDER v12); all in `crates/larp-loader/src/`
- **vodka-continued (GPL-3.0-or-later):** buffer views asked again after a list cut (VODKA pull 90) and the split of the lists' view slots
- **Tequila 0.7.1 (recompdev, GPL-3.0-or-later):** the native version (`native/`, see `native/ATTRIBUTION.md`); in the port the order real-time reads start in (`crates/larp-hle/src/modules/dstorage.rs`, after VODKA v0.9.1), the helpers beside the readers, the spreading of texture uploads over the frames (`crates/larp-gpu/src/mips/pace.rs`) and the memory rule of the texture cap (`crates/larp-hle/src/settings/tex_upgrades.rs`)
- **Clancy 2.2.0 (GPL-3.0-or-later):** the bounds for camera cuts in frame generation (`crates/larp-gpu/src/dlssfg.rs`, `render/generate.rs` in the native version)
- **VIctory Suspect 3.0.1 (GPL-3.0-or-later):** the passes that give a frame generator the motion of shadows (`render/shadowmotion.rs` and `shaders/shadow_motion.hlsl` in the native version; first in LarpCity, by way of Amelo32's larp)
- **larp-more-better v0.8.1 (GPL-3.0-or-later):** the distance objects appear at held every frame (`crates/larp-hle/src/settings.rs`)
- **LarpSandwich Native (MochaMishu, GPL-3.0-or-later), read in Tequila 1.0.0:** houses, props and trees that finish loading in view come in softly (`crates/larp-loader/src/arrival.rs`, `arrival/trees.rs`)
- **ViceHook 0.19.0 (Ethan Aldrich, MIT):** `ViceHook.dll` and `ViceLuau.asi`, unchanged, in the package's `bin/kahraman/`; with MinHook (BSD-2-Clause), Luau (MIT) and names of the GTA VI NativeDB (CC BY 4.0). Notices in `bin/kahraman/lisanslar/`
- **vicerpf 0.18.0 and vicerpf-modloader 0.2.10 (Ethan Aldrich, MIT):** `kahraman-arac.exe` and `vicerpf_mods.dll` in `bin/kahraman/`, built from their sources with the two patches in `kahraman/arac/`
- Built upon the open-source GPL-3.0 GTA VI PC compatibility runtime ecosystem.

## PANDİK
This fork (PANDİK) is built on SHADDER (github.com/shadder6/SHADDER) and larp (github.com/larpcity/larp); its PC (Native) version on Tequila (github.com/recompdev/tequila), which itself builds on Darner, LarpSandwich Native, Hustler and others named in `native/ATTRIBUTION.md`. All GPL-3.0-or-later; see README.md.
