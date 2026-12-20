# PANDİK

Oyun dosyalarını kullanıcının kendisinin sağladığı bir Xbox Series uyumluluk katmanı: GTA VI'nın Xbox Series 1.0.2.1 sürümünü Windows'ta çalıştırır. Açık kaynak larp soyundan bir motor üzerine kurulu (bkz. Emeği geçenler). Üstüne oyun içi menümüz (F4), PANDİK launcher'ı ve isteğe bağlı performans ayarları eklendi.

> **Bu repoda oyun dosyası, oyun kodu ya da oyuna ait içerik yoktur.** Oyunun kendi kopyanız gerekir. Oyunun geliştiricisi ya da yayıncısıyla bir bağı yoktur. Yalnız tek oyunculu kullanım içindir.

## Neler var

**Motor:** DLSS, FSR ve XeSS ile görüntü büyütme ve kare üretimi (XeSS kare üretimi NVIDIA ve AMD kartlarda da 3x/4x). Ekran kartı belleğine göre ayarlanan doku ve ray tracing bütçeleri, kalabalık ve trafik yoğunluğu, ekran efektleri ve birinci şahıs görüş açısı. Mavi tema ve logo.

**PANDİK launcher** (`paket/bin/launcher.ps1`, `PANDIK-LAUNCHER.cmd`)
- Bütün grafik ayarları, tuşlar ve paket ayarları tek yerde. Oyunun ayar listesi motorun kendisinden okunur.
- **Motor sekmesi:** ekran kartı kademesi, bellek ve akış, doku, ray tracing, düzeltmeler, performans.
- **Hazır ayarlar:**
  - Kart kademeleri: 6 GB akıcı, 6 GB en yüksek FPS, 8-12 GB yüksek, 16 GB+ ultra
  - Doğal görüntü, Konsol birebir
  - En yüksek FPS, Dengeli, Görüntü kalitesi, Zayıf bilgisayar, Patates
- **Diğerleri:** tahmini FPS, sorun kontrolleri, tek tıkla log toplama, DLSS modeli seçimi, MFG Unlocker desteği (pakete dahil değil), Türkçe yama desteği.
- **Kontroller:** 39 kontrolün hepsi Türkçe; launcher ile oyundaki F10 aynı tuş dosyasını (`bin\bindings.ini`) kullanır. Tuş resimleri sabit ya da son basılan cihaza göre anlık değişir.
- **DLSS 5 ayarları:** MFG Unlocker'ın bütün DLSS 5 ayarları Türkçe, hazır görünümlerle.
- **Performans ve takılma ayarları:** hepsi isteğe bağlı, kapalı gelir.
- **DLSS 5 seçimi:** motorun içindeki yerleşik DLSS 5 (MFG Unlocker ve ReShade olmadan, model boyutu %100/75/50/25) ya da DLSS 5 Uplift; tek kartta, ikisi aynı anda açılmaz.
- **Güncellemeler ve sürümler:** launcher açılışta GitHub'daki yeni sürümü haber verir ve tek tıkla günceller (zip'in SHA-256'sı kontrol edilir, değişen dosyalar yedeklenir; ayarlar, tuşlar, kayıtlar ve modlar korunur). **Sürümler** sayfasından istenen sürüme geçilir; `SURUM-DEGISTIR.cmd` aynısını konsoldan yapar.
- **Logları analiz et ve ayarla:** son oyunun logundan takılma ve FPS düşüşünün sebebini bulur, çözecek ayarı tek tek sorar ve onaylanırsa uygular. PC kurulumu sayfası disk, RAM, sürücü ve eklenti sorunlarını da gösterir.
- **Discord:** isteğe bağlı "GTA VI oynuyor" durumu; altında oyundan okunan bilgi (karakter, araç, hız, aranma, saat, nakit).

**v2.3'te neler var**
- Yerleşik DLSS 5 (VODKA'nın neural rendering'i): RTX 50'de NVIDIA'nın imzalı dosyası, RTX 20/30/40'ta openNR 310.9.16 (SHA-256 sabit). RTX 3060'ta 1080p ölçüm: model %50'de DLSS 5 her karede 12 ms.
- Görüntü düzeltmeleri (VODKA 0.8, isteğe bağlı): uzak sokak lambalarının ışığı geri geldi, güneşli zemindeki siyah 16x16 kareler düzeldi.
- XeSS kare üretimi 3x/4x NVIDIA ve AMD'de.
- Disk dolunca shader'lar artık düşmüyor: kaydedilemeyen çeviri o oturumda yine kullanılır.
- Hata raporlarında aynı adresteki tekrar eden istisnalar sayılır, log şişmez.
- Launcher: son 5 oturum ve toplam oynama süresi, güncelleme bildirimi, Sürümler sayfası, DLSS 5 seçim kartı.

**F4 menüsü (MENU HUB, launcher'dan açılır)**
- Silahlar ve araç spawn
- Uçma modu, ışınlanma
- Ölümsüzlük, aranmama
- Oyunun kendi hile kodları
- Saat, hava ve trafik
- Süper zıplama, hayalet mod ve daha fazlası

## Gereksinimler

- Windows 10/11 64 bit, NVIDIA ekran kartı ve güncel sürücü (AMD ve Intel kartlar için motorda FSR ve XeSS var)
- GTA VI Xbox Series 1.0.2.1 dosyaları
- En az 16 GB RAM. Oyun ve shader önbelleği **SSD'de** olmalı: HDD'de önbellek okuması çok yavaşlar.

## Derleme

```
cargo build --release -p larp
```

`target/release/` altında çıkan motor exe'si, pakette `bin\GTA6.exe` olarak durur. Paket betikleri `paket/` klasöründe.

## Tuşlar

| Tuş | Ne yapar |
|---|---|
| F4 | Menü (MENU HUB) |
| F9 | Performans paneli |
| F10 | Ayarlar |
| Alt+Enter | Tam ekran / pencere |

## Emeği geçenler

- **[SHADDER](https://github.com/shadder6/SHADDER)** (shadder6): motorun temeli.
- **[larp / LarpCity](https://github.com/larpcity/larp)** ve katkıcıları: motorun temeli.
- **[VODKA](https://github.com/skuza-oss/vodka)**, **VIctory**, **CptnTrainer**, **Z-ROX**, **mandy** (ProjectLeonida), **scripthook-vi** native veritabanı: menü özellikleri ve düzeltmeler. Alındıkları yer kaynak kodda yazılı.
- Üçüncü taraf kütüphaneler: [CREDITS.md](CREDITS.md).

## Lisans

GPL-3.0-or-later ([LICENSE](LICENSE)).

---

## English

**PANDİK** is a Windows compatibility layer that runs the Xbox Series (GDK, "Scarlett") build 1.0.2.1 of GTA VI on PC from your own dump. It is built on the open-source larp lineage (see the credits above). It ships no game data and no title executable.

### How it works

| Part | Crate | What it does |
|---|---|---|
| PE loader | `larp-pe`, `larp-loader` | Loads the title's PE32+ image, applies relocations, TLS and resolves imports (IAT) against our HLE modules |
| HLE runtime | `larp-hle` | Re-implements the GDK system libraries: `xgameruntime`, `kernelx`, `xmem`, XGameSave, GameInput, XStore, DirectStorage and audio (XMA2) |
| Graphics | `larp-gpu` | Translates `d3d12_xs` (the Xbox D3D12 variant) to PC D3D12: command lists, descriptor heaps, texture tiling and swizzle, BCPack |
| Shaders | `larp-shader`, `larp-pipeline` | RDNA2 shader recompiler to DXIL, with a pipeline cache on disk |
| Formats | `larp-formats`, `larp-deflate`, `larp-opus` | RPF9 and game file formats, compression, audio |
| Upscaling | `larp-gpu` | DLSS, FSR 3.1 and XeSS upscaling and frame generation, ultrawide (`larp-ultrawide`) |

### What PANDİK adds

- **F4 menu (MENU HUB):** an in-game menu that calls the game's own script natives: weapons, vehicle spawn, fly mode, teleport, god mode, wanted level, time, weather and traffic.
- **PANDIK launcher:** one window for every engine setting, read from the engine itself (`GTA6.exe schema`), with VRAM-based tiers (6 GB / 8-12 GB / 16 GB+), presets, an FPS estimate, a game-files check and one-click log collection.
- **Optional performance settings,** all off by default: pipeline wait limit, DirectStorage inflate cache, recording thread count, DLSS preset K/M.
- **Built-in DLSS 5 (neural rendering, NGX Feature 18)** ported from VODKA: no MFG Unlocker or ReShade needed. RTX 50 uses NVIDIA's signed `nvngx_dlssnr.dll` through NGX (Authenticode signer checked); RTX 20/30/40 use the hash-pinned openNR 310.9.16 runtime through a direct route (driver 610.88+). The model can run at 100/75/50/25% of the output size.
- **Shader recompiler fixes** (opt-in, per-program rules keyed by BLAKE3 hash, so only those programs are translated again): far streetlamp profiles sampled as cube arrays in the DXIL (`TextureCubeArray`, face + 8 x slice), point samples of the sun shadow min/max pyramid nudged as the RDNA2 sampler rounds (black 16x16 tiles on NVIDIA), sun tile flags packed whole.
- **XeSS frame generation 3x/4x** on NVIDIA and AMD, with frame pacing.
- **Self-updating launcher:** checks the GitHub releases of this repository at start, installs a release zip after checking its size and SHA-256 digest, backs up replaced files and keeps the player's settings, controls and saves; a Versions page switches to any release.
- **Log analysis in the launcher:** reads the last game's log (world time, FPS, compile stalls, hitches, free RAM at the pipeline preload, frame generator, DLSS 5 GPU time, VRAM pressure, cache disk errors) and offers the setting that fixes each finding, applied only after the player confirms.
- **Preload under low RAM (opt-in):** the pipelines earlier runs drew are preloaded with only the commit floor, not the 2 GB free-RAM floor; with 946 MB free at start this turned 229 in-world compile stalls into 0.
- A full disk no longer drops shaders: a translation the cache cannot store is still used for the run.
- A blue overlay theme and logo.

### Status

| Area | Status |
|---|---|
| GTA VI executable loads and boots | ✅ |
| Intro, loading screen and main menu | ✅ |
| Story mode: the open world loads and is drawn | ✅ |
| Playable on foot and driving, keyboard/mouse and controller | ✅ |
| Shader pipelines | ✅ First start compiles about 60,000 pipelines (20-30 min), later starts load them from the cache |
| Built-in DLSS 5 (neural rendering) | ✅ Evaluated in game on RTX 3060 (openNR route) |
| XeSS frame generation 3x | ✅ |
| Performance | 🟡 See the measurements below |
| Full story completion | 🟡 Not verified |

### Measurements

- GTA VI runs in the open world at 20-30 fps native on an RTX 3060 Ti 8 GB with a Ryzen 5 5600X (tester report), and about 50 fps with FSR 2x frame generation.
- Our own run reached the open world with a 3840x2160 output at 11 fps before tuning; the launcher now sets the output resolution from the settings.
- RTX 3060 12 GB, 1080p, DLSS upscaling with XeSS 3x frame generation (v2.3): 54-56 fps shown with no compile stalls in the world; built-in DLSS 5 costs 39 ms per frame at full model size and 12 ms at 50% (44 fps shown).
- Keep the game and the shader cache on an SSD: with the cache on a hard disk, loading 90,000 cached pipelines took far longer than on an SSD.

### Build

```
cargo build --release -p larp
cargo test --workspace
```

Tests: `cargo test -p larp-gpu --lib` (623 tests passing) and `cargo test -p larp-shader` (175 unit tests passing, including the new per-program shader rules).

The engine executable built under `target/release/` goes in the package as `bin\GTA6.exe`. Package scripts are in `paket/`.

### Legal

No game files, game code or game assets are included. You need your own copy of the game. Not affiliated with the game's developer or publisher. Single-player use only. GPL-3.0-or-later.

---

PANDİK
