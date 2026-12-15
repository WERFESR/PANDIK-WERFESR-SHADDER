# WERFESR / PANDİK: bu fork'un larp'a eklediği her şey

larp (github.com/larpcity/larp) üzerine kurulu. Bu belge, upstream'e her birleştirmede neyin bizim olduğunu
ve neyin korunması gerektiğini tek yerde toplar. Kural: **eklemeler anahtarla gelir, yeni şeyler arkadaş ve
public paketlerinde kapalı başlar, upstream'in davranışı anahtar kapalıyken değişmez.**

## Dallar ve paketler

| Dal | Ne | Paket |
|---|---|---|
| `v131-birlestirme` (worktree `larp-v131`) | larp v1.3.1 + bizimkiler: **oyunun çalıştığı dal** | oyun paketi (`D:\gta 6\larp-werfesr`), arkadaş zip'i |
| `upstream-birlestirme` (worktree `larp`) | larp v1.3.0 + bizimkiler; launcher burada yazılıp v131'e birleştirilir | public zip (hâlâ v1.3.0) |
| `main` (worktree `larp-public`) | public paket (`--features public`) | public zip |
| `ram-optimizasyon` (worktree `larp-ram`) | RAM ölçümleri, **durduruldu** | yok |
| `cpu-iyilestirme` | BCPack AVX2, libdeflate, cold skip: **v131'e birleşti** | yok |

Upstream: `git fetch upstream --tags` (yalnız `main` ve etiketler; gönderme kapalı).

## Programa (Rust) eklenenler

| Ne | Anahtar (ortam) | Varsayılan | Nerede |
|---|---|---|---|
| Fare ve klavye, F11 kontroller menüsü, tuş resimleri | `LARP_CONTROLS`, `LARP_MOUSE_SENS`, `LARP_PROMPTS` | options.ini | apps/larp, larp-hle gameinput |
| Türkçe yama (bin\winmm.dll) | `LARP_TR_PATCH` | yama kuruluysa | launch.ps1 |
| WERFESR menüsü (F4: araç tamiri, aranma, ölümsüzlük...) | `LARP_WERFESR_MENU` | açık | apps/larp |
| İki oyunculu co-op denemesi | `LARP_COOP` | kapalı | docs/werfesr-coop.md |
| Güneş RT gölgesi tabanı, aralık ayırıcı düzeltmesi, oyun bekçisi | `LARP_RT_SUN_SHADOW_FLOOR`, `LARP_RANGE_ALLOCATOR_FIX`, `LARP_TITLE_WATCHDOG` | açık | |
| DirectStorage önbelleği için boş yer sınırı (upstream 10 GB) | `LARP_DSTORAGE_KEEP_FREE_GB` (1-100) | paket 3 verir | larp-hle dstorage/store.rs |
| 16x anizotropik filtre | `LARP_ANISO_16` | kapalı | larp-gpu aniso16.rs |
| DLSS Ray Reconstruction (DropItLikeItsHot'tan) | `LARP_RR` | kapalı | larp-gpu gbuffer.rs, rrdecode.rs, rr.rs |
| 32 kanallı kartlarda RT gölge blokları (VODKA 0.7.0'dan, 4 shader) | yok (her zaman) | | larp-shader emit/by_hash/whole.rs `Rule::WaveWide` |
| BCPack AVX2 (DropItLikeItsHot'tan) | `LARP_BCPACK_AVX2=0` kapatır | **açık** (çıktı birebir aynı, testli) | larp-formats bcpack/avx2.rs |
| libdeflate ile zlib açma | `LARP_INFLATE=fast` | kapalı | larp-hle dstorage/inflate.rs |
| Yazılmamış belleği atlama (MiniXS'ten) | `LARP_COLD_SKIP=1` | kapalı | larp-gpu cold_skip.rs |

Upstream'in kendi anahtarı olup paketin ayarladıkları: `LARP_SL_BUFFERS=2` (options.ini `fg_low_latency`,
ara kare gecikmesi; VODKA 0.5.2 ile aynı), `LARP_MFG_UNLOCKER(_DLL)`, `LARP_MIP_BIAS`, `LARP_FRAME_RATE`.

**Önbellek uyarısı:** `crates/larp-formats/src/bcpack.rs` ve `bcpack/avx2.rs` değişirse oyuncuların çözülmüş doku
önbelleği bir kez boşalır (store kimliği kaynağı özetler). Shader çeviricisine dokunan her değişiklik
shader önbelleğini yeniden derletir: `whole.rs` kuralları yalnız kendi programlarını etkiler.

## Paket (paket/)

- `bin/launcher.ps1`: PANDİK launcher (WPF, PowerShell 5.1, UTF-8 BOM). Kendi testi:
  `launcher.ps1 -SelfTest -PackageRoot <deneme klasörü>`; sayfa resimleri: `-RenderPng <klasör>`.
- `bin/launch.ps1`: options.ini'yi okur, ortamı kurar, oyunu başlatır. Yeni options.ini anahtarı = burada
  varsayılan + doğrulama + launcher'da `Test-OptValue` + `options.varsayilan.ini`.
- `bin/calisma.ps1`: MFG Unlocker (SHA sabitli indirme), DLSS 5, Streamline, önbellek temizliği.
- `bin/oturum.ps1`: oturumlar.csv, FPS tahmini; yarım kalan logu (play.log.err) tamamlar.
- `bin/trainer.ps1`, `bin/trainer-calistir.ps1`: kendi trainer'ın (trainer.ini; paket kendisi enjekte etmez).
- Zip'e asla girmez: options.ini, trainer.ini, data\, cache\, logs\, bin\mfg\ (MFGUnlocker.dll, nvngx_dlssnr.dll
  çalışma anında indirilir), winmm.dll (TR yama).
- Paket güncelleme: `tools\werfesr\paket-guncelle.ps1 -Dir <paket> -Zip <zip> -Repo <worktree> [-Public] [-KeepBinary]`.

## Upstream yeni sürüm çıkınca

1. `git fetch upstream --tags`; yeni sürümden `vX-birlestirme` dalı aç, bizim dalı birleştir.
2. `cargo build --release -p larp`; değişen crate'lerin `cargo test --release -p <crate> --lib`'i.
3. Launcher kendi testi; hazır ayarların değişen ayar adları (v1.3.0'da ayar adları değişmişti).
4. Gözetimsiz açılış testi (aç, yükle, bekle, kapat, logu oku), sonra bir oyun.
5. Sorun yoksa oyun paketine, sonra arkadaş zip'ine, en son public'e.

## Yedek

`tools\werfesr\yedekle.ps1`: bütün dallar ve etiketler tek dosyada (git bundle) + gta6-port notları,
`Documents\gta6-port-yedek` içine, son 5'i kalır. Geri yükleme: `git clone <dosya>.bundle larp`.
