# Kahraman E

PANDİK'in kendi kahraman modu. Launcher'daki **Mods** sayfasından açılır; kapalıyken oyuna hiçbir şey eklemez.

| Tuş | Ne yapar |
|---|---|
| N | kahraman ol / eski haline dön (kahraman ölümsüzdür) |
| T | uçuş: W A S D yön, SHIFT hızlı, SPACE yukarı, CTRL aşağı |
| ALT + W | yerde süper hız |
| Z / Y | göz ışını / dondurucu nefes (basılı tut) |
| O | duvarların arkasındaki insanları gör |
| Sol tık | yumruk; basılı tutunca karşındakini tutar, bırakınca baktığın yere fırlatır. Tutarken sağ tık atışın gücünü ayarlar |

Native sürümünde oynandı. Pelerinin kumaş fiziği, yeni tutma ve fırlatma ve yeni göz ışını henüz oyunda denenmedi. Port'ta oynanmadı.

## English

An original character (our own suit, cape, hair and letter; no game or film character). Off until it is switched on in the launcher's page "Mods".

**No game data in this repository or in the package.** The body was shaped from the game's plain male model. What came from it is stored in `kahraman.tarif` only as the number of a corner in the game's model and how far that corner was moved; the rest of the model and every picture is our own. On the player's PC `kahraman-arac.exe` reads the corners from the player's own `packs.rpf` (build 1.0.2.1), puts the two together and writes the result into `bin/mods/rpf`. The game folder is only read.

| File | What it is |
|---|---|
| `kara_e.luau` | keys and powers, a script for ViceHook's Luau host |
| `eklenti/kara_e.cpp` | the body: a ped of its own that the player changes into, `kara_e.asi` |
| `eklenti/pelerin*.h` | the cape: a cloth of 13x16 points with the body as capsules, written into the skinning table (matrices or dual quaternions); less than 1 ms a frame |
| `arac/vicerpf-0.18.0.patch` | `ped own --recipe` for [vicerpf](https://github.com/0x000NULL/vicerpf) v0.18.0 (MIT) |
| `arac/vicerpf-modloader-0.2.10.patch` | the mod loader in the native version ([vicerpf-modloader](https://github.com/0x000NULL/vicerpf-modloader) v0.2.10, MIT): it finds the game by `LARP_GAME_DIR` |
| `arac/tarif.py` | writes the recipe |

Build: `cl /std:c++20 /O2 /MT /EHsc /utf-8 /LD eklenti/kara_e.cpp /Fe:kara_e.asi /link /NOIMPLIB /NOEXP`; the two tools with `git apply` on the tags named above, then `cargo build --release` and CMake. The launcher's side is `paket/bin/kahraman.ps1`.

`ViceHook.dll` and `ViceLuau.asi` in the package are the files of [ViceHook](https://github.com/0x000NULL/vicehook) 0.19.0 (Ethan Aldrich, MIT), unchanged. A ViceHook that is already in `bin/mods` is never replaced. Our own files here are GPL-3.0-or-later like the rest.
