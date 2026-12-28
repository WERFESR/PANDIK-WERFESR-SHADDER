# PANDİK Native

The PC version in PANDİK's package: the player's own copy of the game (Xbox Series build 1.0.2.1) turned into a Windows program on the player's PC, with its own Direct3D 12 renderer. No game file, game code or game asset is in this repository or in the package.

The native base is [Tequila](https://github.com/recompdev/tequila) v0.7.1 (recompdev, GPL-3.0-or-later). What that is built on is named in [ATTRIBUTION.md](ATTRIBUTION.md), file by file in the sources.

## What PANDİK changed

- F4, F9 and F10, alerts, notices and the shader progress on PANDİK's glass, in Turkish and English (`native/crates/tequila-pc/src/panels/glass/`, `native/crates/larp-game/src/panel*`).
- `tequila.exe shaders <game> [--prepare [--again]] [--closely] [--stop FILE]`: how much of the game's shaders is ready, and what is missing made without starting the game (`apps/larp/src/`).
- `tequila-native.exe schema`: every setting with its words, sheets and levels, for the launcher.
- The page of memory the two programs share is the same in both: "stop" and "all is made" arrive now, and a start no longer looks at every pipeline again.
- Ray-tracing quality changed several times in a row no longer ends the game (`native/crates/tequila-pc/src/render/rays.rs`, `field.rs`, `hooks_rays.rs`).
- Finer textures come as many a second whatever the frame rate, until 90 % of the card's memory (`settings/held/tex_upgrades.rs`, `render/files_card.rs`).
- Late textures and pop-in: `texture_keep.rs`, `world_loader.rs` and `near_detail.rs` in `larp-loader`, each with its own switch; the ground's tiles are drawn again when their textures come.
- The driver's mapped shader files leave memory in play too when the PC is short of it (`system/trim.rs`).
- Frame generation: ticks held on every card, Frame Warp for each shown picture (`render/tickhold.rs`, `generate.rs`, `warp.rs`).
- F4 with places, persons, more vehicle and world rows and the game's own cheats; direct file reads, a floor in RAM, a card memory reservation, Discord.

## Build (Windows, Rust from `rust-toolchain.toml`, the Vulkan SDK's `dxc.exe` in `DXC`)

```
cd native
cargo build --release --locked -p tequila-game --lib --target x86_64-pc-windows-msvc
cargo build --release --locked -p tequila-game --bin tequila-native --target x86_64-pc-windows-msvc
cd ..
set TEQUILA_NATIVE_DIR=<folder of tequila_native.dll and tequila-native.exe>
set TEQUILA_NATIVE_D3D12=<D3D12Core.dll of the Agility SDK>
cargo build --release --locked -p larp --features native-pack --target x86_64-pc-windows-msvc
```

`TEQUILA_NATIVE_LIST=<render.pipelines>` is optional: a list of pipelines for `tequila.exe` to carry, so they are made before the first start (`tequila pipeline-list` makes one from what the engine created on a PC). Without it they are made as the game asks for them.

`RUSTFLAGS=-C target-cpu=x86-64-v3` is used for the package. `tequila.exe` goes in the package as `bin-native\tequila.exe`. The sources must keep their LF line endings: a digest of them decides whether a shader pack made before still fits.

Tests: `cargo test` in both workspaces.
