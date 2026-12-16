# PANDİK

Oyun dosyalarını kullanıcının kendisinin sağladığı bir Xbox Series uyumluluk katmanı: GTA VI'nın Xbox Series 1.0.2.1 sürümünü Windows'ta çalıştırır. Açık kaynak larp soyundan bir motor üzerine kurulu (bkz. Emeği geçenler). Üstüne oyun içi menümüz (F4), PANDİK launcher'ı ve isteğe bağlı performans ayarları eklendi.

> **Bu repoda oyun dosyası, oyun kodu ya da oyuna ait içerik yoktur.** Oyunun kendi kopyanız gerekir. Oyunun geliştiricisi ya da yayıncısıyla bir bağı yoktur. Yalnız tek oyunculu kullanım içindir.

## Neler var

**Motor:** DLSS, FSR ve XeSS ile görüntü büyütme ve kare üretimi. Ekran kartı belleğine göre ayarlanan doku ve ray tracing bütçeleri, kalabalık ve trafik yoğunluğu, ekran efektleri ve birinci şahıs görüş açısı. Mavi tema ve logo.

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
- A blue overlay theme and logo.

### Status

| Area | Status |
|---|---|
| GTA VI executable loads and boots | ✅ |
| Intro, loading screen and main menu | ✅ |
| Story mode: the open world loads and is drawn | ✅ |
| Playable on foot and driving, keyboard/mouse and controller | ✅ |
| Shader pipelines | ✅ First start compiles about 60,000 pipelines (20-30 min), later starts load them from the cache |
| Performance | 🟡 See the measurements below |
| Full story completion | 🟡 Not verified |

### Measurements

- GTA VI runs in the open world at 20-30 fps native on an RTX 3060 Ti 8 GB with a Ryzen 5 5600X (tester report), and about 50 fps with FSR 2x frame generation.
- Our own run reached the open world with a 3840x2160 output at 11 fps before tuning; the launcher now sets the output resolution from the settings.
- Keep the game and the shader cache on an SSD: with the cache on a hard disk, loading 90,000 cached pipelines took far longer than on an SSD.

### Build

```
cargo build --release -p larp
cargo test --workspace
```

The engine executable built under `target/release/` goes in the package as `bin\GTA6.exe`. Package scripts are in `paket/`.

### Legal

No game files, game code or game assets are included. You need your own copy of the game. Not affiliated with the game's developer or publisher. Single-player use only. GPL-3.0-or-later.

---

PANDİK
