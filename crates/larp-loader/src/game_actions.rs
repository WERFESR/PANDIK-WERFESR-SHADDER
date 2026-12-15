//! Where the title's own code for the WERFESR MENU HUB's game actions is, and the hook that runs them once a
//! frame on the title's own thread. From ProjectLeonida/mandy (`leonida-loader/src/game_actions.rs`, GPL-3.0),
//! found and seen working there on the 1.0.2.1 executable; each pattern was checked again against that
//! executable here (every one is in its code exactly once). Off unless `LARP_WERFESR_MENU=1`.
//!
//! The title has a cheat system of its own: a function reads the pad once a frame (a step of the title's update
//! graph), and a typed cheat is run through a table of sixteen handlers that take no argument. That function is
//! where our work is done: its one call site becomes a call of ours, which calls it and then hands the title's own
//! deferred-call queue (the one its cheats go through) the work the menu asked for. So an action runs where the
//! title runs its own cheats, never on a thread of ours.
//!
//! Every place is named by a short pattern of its bytes (`??`: any byte, for what another build changes) that
//! must be in the image's code exactly once, never by an address. What a place gives (a function, a global a
//! displacement in it points at, a number in it) is read from the mapped image. Nothing of the title is here but
//! those patterns.
use crate::pattern::Pattern;

/// The environment variable that turns the game actions on (`=1`).
pub const ENV: &str = "LARP_WERFESR_MENU";

/// Whether this run asks for the game actions.
pub fn wanted() -> bool {
    std::env::var_os(ENV).is_some_and(|v| v == "1")
}

/// What the actions need of the title, each an offset in its image (or a number read from its code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Site {
    /// The `call` (its first byte) of the cheat input function, in the update step that wraps it.
    HookCall,
    /// The cheat input function: reads the pad, once a frame.
    CheatsUpdate,
    /// The title's deferred call: `(queue, closure)`; runs the closure now, or at the queue's next point of
    /// rest when the thread is inside a parallel update.
    Defer,
    /// Runs cheat `*index`: `(index: *const u32)`, through the table.
    CheatDispatch,
    /// The table of the sixteen cheat handlers (functions without arguments).
    CheatTable,
    /// The global that holds the player's ped.
    PlayerPed,
    /// Sets a ped's wanted level: `(ped, level, bool, bool, bool)`; level 0 clears it.
    WantedSet,
    /// The wanted state of an entity: `(entity id) -> pointer or null`.
    WantedGet,
    /// Number: where the level is in the wanted state.
    WantedLevelAt,
    /// Sets the time of day: `(hour, minute, second)`.
    ClockSet,
    /// The clock's time: hour, minute, second, millisecond (four `i32`).
    ClockTime,
    /// The byte that stops the clock.
    ClockPaused,
    /// Forces a weather type now: `(type index, flags)`.
    WeatherForce,
    /// Lets the weather run again: `()`.
    WeatherClear,
    /// The weather state; its first `u32` is the number of types.
    Weather,
    /// The weather's previous, next and forced type index (`u32` each; forced is -1 when none).
    WeatherPrev,
    WeatherNext,
    WeatherForced,
    /// The global that points at the weather types ([`WEATHER_TYPE_STRIDE`] bytes each, the name's hash first).
    WeatherTypes,
    /// The global that holds the vehicle the player is in, null on foot. Read from the code, not yet seen in
    /// the running title: its one setter is called with a vehicle from a large function, with null where a ped
    /// that is the player is taken out of a vehicle, and with what the title's own "the vehicle this ped is in"
    /// gives when the player's ped is set (`docs/gameinput.md`).
    PlayerVehicle,
}

/// How many [`Site`]s there are.
pub const SITES: usize = Site::PlayerVehicle as usize + 1;

/// The queue the title's own cheats are deferred to (`mov ecx, 4` in the pattern of [`Site::Defer`], whose
/// stores are the closure's four words).
pub const CHEAT_QUEUE: u32 = 4;
/// The cheat table's entries: 0 to 15 (the dispatcher does not check).
pub const CHEATS: u32 = 16;
/// Where an entity keeps its id (`mov ebx, [rsi + 9Ch]` in the pattern of [`Site::WantedSet`]).
pub const ENTITY_ID_AT: usize = 0x9c;
/// Where an entity keeps its position (`vmovaps xmm0, [rax + 70h]` in the pattern of [`Site::PlayerPed`]): the
/// fourth row of a 4x4 matrix at 40h, whose second row (50h) is the forward axis the title's vehicle cheats use.
pub const ENTITY_POSITION_AT: usize = 0x70;
pub const ENTITY_FORWARD_AT: usize = 0x50;
/// The size of a weather type and where its name's hash is (`imul rax, rax, 38h; mov eax, [rcx + rax]` in the
/// pattern of [`Site::WeatherTypes`]).
pub const WEATHER_TYPE_STRIDE: usize = 0x38;

/// What a place gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Take {
    /// The address this many bytes into the pattern.
    At(usize),
    /// The address this many bytes before the pattern: the start of the function the pattern lies in, which
    /// must be at a multiple of 16 as the title's functions are.
    Back(usize),
    /// What a 32-bit displacement at `at` points to, counted from `next` (offsets in the pattern).
    Rel { at: usize, next: usize },
    /// The 32-bit number at this offset in the pattern.
    Number(usize),
}

/// A place in the title's code and what is read there.
struct Place {
    what: &'static str,
    pattern: &'static str,
    takes: &'static [(Site, Take)],
}

/// The places. The comments read the patterns, which are no longer than they must be to be in the code once
/// and to hold what is taken.
const PLACES: &[Place] = &[
    Place {
        what: "the update step that reads the cheat buttons",
        // sub rsp, 28h; call +7 (the function right after); mov al, 1; add rsp, 28h; ret;
        // push rsi; push rdi; push rbx; sub rsp, 30h; mov esi, [...
        pattern: "48 83 EC 28 E8 07 00 00 00 B0 01 48 83 C4 28 C3 56 57 53 48 83 EC 30 8B 35",
        takes: &[(Site::HookCall, Take::At(4)), (Site::CheatsUpdate, Take::At(16))],
    },
    Place {
        what: "the deferred call of a typed cheat",
        // mov ecx, 4; lea r9, [copy]; mov byte [x], 1; mov [rdx], rax; mov [rdx + 8], r8; lea r8, [nothing];
        // mov [rdx + 10h], r9; mov dword [rax], 0; mov [rdx + 18h], r8; call defer
        pattern: "B9 04 00 00 00 4C 8D 0D ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 48 89 02 4C 89 42 08 4C 8D 05 ?? ?? ?? ?? \
                  4C 89 4A 10 C7 00 00 00 00 00 4C 89 42 18 E8 ?? ?? ?? ??",
        takes: &[(Site::Defer, Take::Rel { at: 48, next: 52 })],
    },
    Place {
        what: "the cheat dispatcher",
        // mov eax, [rcx]; lea rcx, [rax - 10h]; cmp rcx, 3; jae +0Ch; lea rcx, [toggles]; xor byte [rax + rcx], 1;
        // ret; lea rcx, [table]; jmp [rcx + rax * 8]
        pattern: "8B 01 48 8D 48 F0 48 83 F9 03 73 0C 48 8D 0D ?? ?? ?? ?? 80 34 08 01 C3 48 8D 0D ?? ?? ?? ?? 48 FF 24 C1",
        takes: &[(Site::CheatDispatch, Take::At(0)), (Site::CheatTable, Take::Rel { at: 27, next: 31 })],
    },
    Place {
        what: "the function that gives the player's position",
        // sub rsp, 38h; mov rax, [player]; mov rdx, rcx; test rax, rax; je +1Bh; vmovaps xmm0, [rax + 70h]
        pattern: "48 83 EC 38 48 8B 05 ?? ?? ?? ?? 48 89 CA 48 85 C0 74 1B C5 F8 28 40 70",
        takes: &[(Site::PlayerPed, Take::Rel { at: 7, next: 11 })],
    },
    Place {
        what: "the function that sets a ped's wanted level",
        // 39 bytes into it: mov ebx, [rsi + 9Ch]; mov bpl, [rsp + n]; mov edi, edx; mov r15d, r8d; mov r13d, r9d;
        // mov ecx, ebx; call (wanted state); test rax, rax; je; mov r12d, [rax + level]
        pattern: "8B 9E 9C 00 00 00 40 8A AC 24 ?? ?? ?? ?? 89 D7 45 89 C7 45 89 CD 89 D9 E8 ?? ?? ?? ?? 48 85 C0 \
                  0F 84 ?? ?? ?? ?? 44 8B A0 ?? ?? 00 00",
        takes: &[
            (Site::WantedSet, Take::Back(39)),
            (Site::WantedGet, Take::Rel { at: 25, next: 29 }),
            (Site::WantedLevelAt, Take::Number(41)),
        ],
    },
    Place {
        what: "the function that sets the time of day",
        // push rsi, rdi, rbx; sub rsp, 50h; vmovups ymm0, [clock]; mov r9d, r8d; mov r8d, edx; mov edx, ecx;
        // lea rsi, [rsp + 30h]; lea rcx, [clock's time]; lea rdi, [...
        pattern: "56 57 53 48 83 EC 50 C5 FC 10 05 ?? ?? ?? ?? 45 89 C1 41 89 D0 89 CA 48 8D 74 24 30 48 8D 0D ?? ?? ?? ?? 48 8D 3D",
        takes: &[(Site::ClockSet, Take::At(0)), (Site::ClockTime, Take::Rel { at: 31, next: 35 })],
    },
    Place {
        what: "the function that gives the length of a game minute",
        // cmp byte [paused], 0; mov eax, [ms a minute]; jne; vmovss xmm0, [x]; vxorps xmm1, xmm1, xmm1;
        // xor ecx, ecx; vmulss
        pattern: "80 3D ?? ?? ?? ?? 00 8B 05 ?? ?? ?? ?? 75 ?? C5 FA 10 05 ?? ?? ?? ?? C5 F0 57 C9 31 C9 C5 FA 59",
        takes: &[(Site::ClockPaused, Take::Rel { at: 2, next: 7 })],
    },
    Place {
        what: "the function that forces a weather type",
        // push rsi, rdi; sub rsp, 28h; cmp [types], ecx; jbe; mov esi, edx; mov edi, ecx; call; mov edx, esi;
        // mov ecx, edi; mov dword [x], 0; and edx, 2; shr edx, 1; call; (12 bytes); mov [previous], edi;
        // mov [next], edi; mov [forced], edi
        pattern: "56 57 48 83 EC 28 39 0D ?? ?? ?? ?? 76 ?? 89 D6 89 CF E8 ?? ?? ?? ?? 89 F2 89 F9 C7 05 ?? ?? ?? ?? \
                  00 00 00 00 83 E2 02 D1 EA E8 ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? \
                  89 3D ?? ?? ?? ?? 89 3D ?? ?? ?? ?? 89 3D ?? ?? ?? ??",
        takes: &[
            (Site::WeatherForce, Take::At(0)),
            (Site::Weather, Take::Rel { at: 8, next: 12 }),
            (Site::WeatherPrev, Take::Rel { at: 61, next: 65 }),
            (Site::WeatherNext, Take::Rel { at: 67, next: 71 }),
            (Site::WeatherForced, Take::Rel { at: 73, next: 77 }),
        ],
    },
    Place {
        what: "the function that lets the weather run again",
        // sub rsp, 28h; vxorps xmm1, xmm1, xmm1; mov ecx, -1; mov r8b, 1; mov dword [forced], -1; call
        pattern: "48 83 EC 28 C5 F0 57 C9 B9 FF FF FF FF 41 B0 01 C7 05 ?? ?? ?? ?? FF FF FF FF E8",
        takes: &[(Site::WeatherClear, Take::At(0))],
    },
    Place {
        what: "a read of the current weather type's name",
        // mov rcx, [types]; lea rdx, [rsp + n]; mov r8w, 8000h; vucomiss xmm0, [half]; seta al; add rsi, imm;
        // mov eax, [rdi + rax * 4 + n]; imul rax, rax, 38h; mov eax, [rcx + rax]
        pattern: "48 8B 0D ?? ?? ?? ?? 48 8D 54 24 ?? 66 41 B8 00 80 C5 F8 2E 05 ?? ?? ?? ?? 0F 97 C0 48 81 C6 ?? ?? ?? ?? \
                  8B 84 87 ?? ?? 00 00 48 6B C0 38 8B 04 01",
        takes: &[(Site::WeatherTypes, Take::Rel { at: 3, next: 7 })],
    },
    Place {
        what: "the function that records the vehicle the player is in",
        // push rsi, rdi; sub rsp, 38h; mov rsi, rcx; lea rcx, [player's vehicle]; mov rdx, rsi; call (set the
        // reference); test rsi, rsi; je; mov rcx, rsi; call; test al, al; jne
        pattern: "56 57 48 83 EC 38 48 89 CE 48 8D 0D ?? ?? ?? ?? 48 89 F2 E8 ?? ?? ?? ?? 48 85 F6 0F 84 ?? ?? ?? ?? \
                  48 89 F1 E8 ?? ?? ?? ?? 84 C0 0F 85",
        takes: &[(Site::PlayerVehicle, Take::Rel { at: 12, next: 16 })],
    },
];

/// What was found: each [`Site`]'s offset in the image (or its number), `None` for what this executable does
/// not have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sites {
    found: [Option<usize>; SITES],
    /// The places that were not found, or were found more than once, as text for the log.
    pub missing: Vec<String>,
}

impl Sites {
    /// The site's offset in the image, or its number.
    pub fn get(&self, site: Site) -> Option<usize> {
        self.found[site as usize]
    }

    /// How many of the [`SITES`] were found.
    pub fn count(&self) -> usize {
        self.found.iter().flatten().count()
    }

    /// Whether every one of `sites` was found.
    pub fn has(&self, sites: &[Site]) -> bool {
        sites.iter().all(|s| self.get(*s).is_some())
    }
}

/// Where the pattern is in `code` (offset in the image, bytes), if it is there exactly once.
fn once(pattern: &Pattern, code: &[(usize, &[u8])]) -> Result<(usize, usize), &'static str> {
    let mut found = None;
    for (section, &(start, bytes)) in code.iter().enumerate() {
        for offset in pattern.find(bytes, 2) {
            if found.is_some() {
                return Err("is there more than once");
            }
            found = Some((section, start + offset));
        }
    }
    found.ok_or("is not there")
}

/// The sites of an image whose executable sections are `code` (offset in the image, bytes) and whose size is
/// `image_size`. A place that is missing, there twice, or that points outside the image leaves its sites `None`
/// and a line in [`Sites::missing`].
pub fn resolve(code: &[(usize, &[u8])], image_size: usize) -> Sites {
    resolve_some(code, image_size, None)
}

/// [`resolve`] for the places that give one of `wanted` only (all of them with `None`): each place is a pass
/// over the image's code, and whoever needs two sites need not pay for all.
pub fn resolve_some(code: &[(usize, &[u8])], image_size: usize, wanted: Option<&[Site]>) -> Sites {
    let mut sites = Sites::default();
    for place in PLACES {
        if wanted.is_some_and(|wanted| !place.takes.iter().any(|(site, _)| wanted.contains(site))) {
            continue;
        }
        let Some(pattern) = Pattern::parse(place.pattern) else {
            sites.missing.push(format!("{}: its pattern does not read", place.what));
            continue;
        };
        let (section, at) = match once(&pattern, code) {
            Ok(found) => found,
            Err(why) => {
                sites.missing.push(format!("{}: its code {why} in this executable", place.what));
                continue;
            }
        };
        let (start, bytes) = code[section];
        let here = &bytes[at - start..];
        let u32_at = |offset: usize| -> Option<u32> {
            Some(u32::from_le_bytes(here.get(offset..offset + 4)?.try_into().ok()?))
        };
        let taken: Option<Vec<(Site, usize)>> = place
            .takes
            .iter()
            .map(|&(site, take)| {
                let value = match take {
                    Take::At(offset) => at + offset,
                    Take::Back(offset) => at.checked_sub(offset).filter(|start| start.is_multiple_of(16))?,
                    Take::Rel { at: disp, next } => {
                        let target = (at + next) as i64 + i64::from(u32_at(disp)? as i32);
                        usize::try_from(target).ok().filter(|t| *t > 0 && *t < image_size)?
                    }
                    Take::Number(offset) => u32_at(offset)? as usize,
                };
                Some((site, value))
            })
            .collect();
        match taken {
            Some(taken) => taken.into_iter().for_each(|(site, value)| sites.found[site as usize] = Some(value)),
            None => sites.missing.push(format!("{}: it does not lead where it should", place.what)),
        }
    }
    sites
}

/// The image mapped at `base`: its size and its sections (offset, size, characteristics, name).
///
/// # Safety
/// `base` is a mapped PE image.
pub unsafe fn sections(base: usize) -> (usize, Vec<(usize, usize, u32, [u8; 8])>) {
    // SAFETY: the image's headers, mapped with it.
    unsafe {
        let pe = base + (base as *const u8).add(0x3c).cast::<u32>().read_unaligned() as usize;
        let count = (pe as *const u8).add(6).cast::<u16>().read_unaligned() as usize;
        let optional = (pe as *const u8).add(20).cast::<u16>().read_unaligned() as usize;
        let size_of_image = (pe as *const u8).add(24 + 56).cast::<u32>().read_unaligned() as usize;
        let table = pe + 24 + optional;
        let list = (0..count.min(96))
            .map(|i| {
                let s = (table + i * 40) as *const u8;
                let name = s.cast::<[u8; 8]>().read_unaligned();
                let size = s.add(8).cast::<u32>().read_unaligned() as usize;
                let rva = s.add(12).cast::<u32>().read_unaligned() as usize;
                let flags = s.add(36).cast::<u32>().read_unaligned();
                (rva, size, flags, name)
            })
            .filter(|&(rva, size, _, _)| rva.checked_add(size).is_some_and(|end| end <= size_of_image))
            .collect();
        (size_of_image, list)
    }
}

/// `IMAGE_SCN_MEM_EXECUTE`.
pub(crate) const SCN_MEM_EXECUTE: u32 = 0x2000_0000;

/// The executable sections of the image at `base`, as (offset, bytes).
///
/// # Safety
/// `base` is a mapped PE image whose code nothing writes meanwhile.
pub(crate) unsafe fn code_of(base: usize) -> (usize, Vec<(usize, &'static [u8])>) {
    // SAFETY: forwarded.
    let (size, list) = unsafe { sections(base) };
    let code = list
        .into_iter()
        .filter(|s| s.2 & SCN_MEM_EXECUTE != 0)
        // SAFETY: a section of the mapped image, readable, which nothing writes now.
        .map(|(rva, len, _, _)| (rva, unsafe { std::slice::from_raw_parts((base + rva) as *const u8, len) }))
        .collect();
    (size, code)
}

/// The sites (those of `wanted`, or all with `None`) of the image mapped at `base`. Reads the image's code and
/// changes nothing.
///
/// # Safety
/// `base` is the mapped image, and nothing writes its code meanwhile (none of it runs yet).
pub unsafe fn find(base: usize, wanted: Option<&[Site]>) -> Sites {
    // SAFETY: forwarded from this function's contract.
    let (size, code) = unsafe { code_of(base) };
    resolve_some(&code, size, wanted)
}

/// Finds the sites in the image mapped at `base` and makes the title's call of its cheat input function a call
/// of `hook` (a function without arguments in the title's calling convention, which calls
/// [`Site::CheatsUpdate`] itself). `Err` says why nothing was changed; the sites are returned either way.
///
/// # Safety
/// `base` is the mapped image, no title code runs yet, and `hook` stays valid for the process.
pub unsafe fn install(base: usize, hook: usize) -> (Sites, Result<(), String>) {
    // SAFETY: forwarded from this function's contract.
    let sites = unsafe { find(base, None) };
    let (Some(call), Some(update), Some(_)) =
        (sites.get(Site::HookCall), sites.get(Site::CheatsUpdate), sites.get(Site::Defer))
    else {
        return (sites, Err("the title's cheat update or its deferred call was not found".into()));
    };
    // The pattern's own bytes: `call +7`, the function right after it.
    if update != call + 12 {
        return (sites, Err("the cheat update is not where its call leads".into()));
    }
    // SAFETY: a direct call of the title's code with these bytes (checked by `call_site`), before it runs.
    match unsafe { crate::detour::call_site(base + call, &[0xE8, 0x07, 0x00, 0x00, 0x00], hook) } {
        Ok(()) => (sites, Ok(())),
        Err(e) => (sites, Err(format!("the call could not be rewritten: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 1.0.2.1 executable on disk (`LARP_TEST_GAME_EXE`): every site found, and the natives the menu calls.
    #[test]
    fn the_retail_executable_has_every_site_and_the_menus_natives() {
        let Some(path) = std::env::var_os("LARP_TEST_GAME_EXE") else { return };
        let file = std::fs::read(path).expect("the executable");
        let pe = u32::from_le_bytes(file[0x3c..0x40].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(file[pe + 6..pe + 8].try_into().unwrap()) as usize;
        let optional = u16::from_le_bytes(file[pe + 20..pe + 22].try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(file[pe + 24 + 56..pe + 24 + 60].try_into().unwrap()) as usize;
        let mut code = Vec::new();
        let mut pdata = None;
        for i in 0..count {
            let s = pe + 24 + optional + i * 40;
            let field = |at: usize| u32::from_le_bytes(file[s + at..s + at + 4].try_into().unwrap()) as usize;
            let (rva, raw, raw_len, flags) = (field(12), field(20), field(16), field(36) as u32);
            let bytes = &file[raw..raw + raw_len.min(field(8))];
            if flags & SCN_MEM_EXECUTE != 0 {
                code.push((rva, bytes));
            }
            if &file[s..s + 8] == b".pdata\0\0" {
                pdata = Some(crate::natives::functions_of(bytes));
            }
        }
        let sites = resolve(&code, size);
        assert!(sites.missing.is_empty(), "{:?}", sites.missing);
        assert_eq!(sites.count(), SITES);
        let natives = crate::natives::scan(&code, &pdata.expect(".pdata"));
        // A developer's dump of every native's handler (`LARP_DUMP_NATIVES` = a file to write), to name natives
        // by the functions other projects name.
        if let Some(out) = std::env::var_os("LARP_DUMP_NATIVES") {
            let text: String = natives.entries().iter().map(|(h, rva)| format!("{h:#018x},{rva:#x}
")).collect();
            std::fs::write(out, text).expect("the dump");
        }
        let missing = [
            0x6471_F11F_F69D_8A77u64,
            0x3BD9_0347_5A3C_78C9,
            0xF9F5_FD94_F97B_C258,
            0x6C66_0BB2_5792_A0F9,
            0x6D73_8559_B1B4_6693,
            0x37B2_7ED0_E86B_4B03,
            0xA95A_B1D5_4ED7_C88F,
            0x4943_58BE_0455_E1F9,
            0xAF7A_B7A9_697D_509F,
            0x6DEF_2C9A_2589_560C,
            0x26A8_372B_B81C_7A4F,
            0x895C_EAF9_12BF_C7FF,
            0x9DB9_03CF_05D7_01C5,
            0x622A_2E49_ED7C_4747,
            0xD742_B065_B526_9106,
            0x292E_8225_3C0F_6216,
            0x8E93_0071_290C_4928,
            // CptnTrainer's switches, one-shots and the waypoint (werfesr/flags.rs).
            0xBE0F_39BF_DF49_C015,
            0xF4F4_E615_D069_188D,
            0x7A27_6DB4_10A5_C2DD,
            0x76DA_47AD_CB9C_F589,
            0xB974_9640_0434_A90C,
            0xEE48_4EF5_2895_1B79,
            0x74C5_D2DA_F356_C98E,
            0x09BC_1070_B32D_8BD9,
            0x58E3_D977_B71B_3EC8,
            0x5F3B_5E8B_3A87_F93A,
            0x5DFF_E3EB_A86A_0418,
            0x74B9_AB10_7423_A466,
            0x0D73_985F_AA33_551B,
            0x1C41_36B3_954D_6E71,
            0xE4B8_83B7_859A_CA96,
            0x4952_69F5_600B_B849,
            0xCCF4_C8D9_84F9_8D22,
            0x5F75_7FE3_CEA9_DC72,
            0x562E_51A9_867E_ED7D,
            0x116E_A2F5_8A73_CB9F,
            0x6188_D2D6_6A78_6EC4,
            0x3447_39AA_F8F2_9535,
            0xA4FB_052C_BF93_30AA,
            0x543F_AA0B_F5D5_4848,
            0x3954_A11B_DFD4_E440,
            0x3C08_78C4_D64C_F2F8,
            0x9CE6_1954_D5D6_3565,
            0x9D5F_CC36_F5C8_DF0E,
            // Player ped natives and the protagonist switch.
            0xF3C8_7E2F_9F2F_F6B1,
            0xB50C_7619_AE6B_8700,
            0x8D7F_C247_5110_7432,
            0x7022_29C7_0178_11F7,
            0xAFA0_9F8B_EEEE_7FB7,
            0xFCB8_DFE9_6657_55DB,
            0x33E8_0177_B03D_A5B6,
            0xD91A_A37E_72B9_1618,
            0xB954_8C32_BD16_DC09,
            0xDA47_D31E_9BE2_9968,
            0x0AB7_68C9_0340_657C,
            // Batch 1 of the mod menus' features (werfesr/flags.rs BATCH_NATIVES).
            0x1DF5_91DA_54F2_AAC0, 0x20E1_0293_D13A_DD21, 0x03D8_4ECC_9F9C_8B14, 0x6F1E_15F3_E06E_2BBB,
            0xC729_E2B5_0120_5689, 0x2A82_8C76_87AE_881B, 0xD0E2_14F5_2A3E_6759, 0x1430_8F21_7766_3DBB,
            0xCAEF_901A_142F_5B16, 0x1B9C_1D15_8B72_0C17, 0x6B5A_E56C_DDA2_D72A, 0x27AF_2B2C_B362_AC7B,
            0xF860_8BD9_6BB7_A1E7, 0x60ED_0918_0606_D50B, 0x8B35_3295_CA52_6C73, 0xF8A2_AA26_6908_7595,
            0xFDB2_AC92_EFD1_974D, 0x469B_4D71_49A5_CD26, 0x7A0E_8008_5CED_F5EC, 0xAEF0_5F7F_C962_4A4D,
            0x5A5B_A7E8_701D_D98A, 0x255B_C181_638D_F889, 0x597B_AD5A_9A7A_26AA, 0x1588_2A4E_C477_D569,
            0xA991_3491_8CCB_7BFD, 0x0815_AC2C_9CD5_5EF4,
            // Batch 2: movement and player (werfesr/flags.rs BATCH2_NATIVES).
            0x5AF5_C62E_F7A4_07F0, 0x9076_F447_0511_F663, 0x3CDC_5451_252F_7504, 0xA7D6_A859_FDAD_2D4A,
            0x294E_68AB_8261_0485, 0xB7EC_78A5_1FA7_F137, 0xBA3B_9AE4_30D4_63F9, 0x61E3_F9C2_08A4_F29D,
            0xE2DA_35F4_6685_4298,
            // Batch 3: Menyoo's ideas (werfesr/flags.rs BATCH3_NATIVES).
            0xFF5F_4068_3125_43A6, 0x95BE_623A_0D24_F67E, 0x9169_2E90_E366_4484, 0x6256_DACF_8290_A709,
            0x13A8_9628_8A23_1261, 0x3465_D187_49B3_05EB, 0xE261_8458_F208_96D4, 0xB886_2654_8BB4_610B,
            0xD97C_F029_E6C2_03FA, 0x3ECF_DDB4_6CE4_A0B3,
            // Co-op (werfesr/coop/world.rs NATIVES).
            0x6471_F11F_F69D_8A77,
            0xDA47_D31E_9BE2_9968,
            0xF4F4_E615_D069_188D,
            0x6C66_0BB2_5792_A0F9,
            0x91D0_AAF8_3DCF_226A,
            0x3CD3_4B70_1F63_5079,
            0x6DEF_2C9A_2589_560C,
            0xE2DA_35F4_6685_4298,
            0xD1F0_E988_2BD4_2914,
            0x5880_7E9B_3CC5_4789,
            0xC9BA_E7E4_AD0B_A2FC,
            0xF7D1_A791_23E6_3D77,
            0x9268_240B_6075_56B2,
            0x3BD9_0347_5A3C_78C9,
            0xA95A_B1D5_4ED7_C88F,
            0x834C_DF67_555C_B075,
            0x294E_68AB_8261_0485,
            0xB7EC_78A5_1FA7_F137,
            0xF9F5_FD94_F97B_C258,
            0xBA3B_9AE4_30D4_63F9,
            0x0121_BBE1_6337_CEB2,
            0x61E3_F9C2_08A4_F29D,
            0xD218_24F5_CAB0_9D98,
            0x8E93_0071_290C_4928,
            0x3D4E_6E66_37D3_0DF7,
            0x47DC_2440_B1E9_DDCE,
            // Wanted clear and never wanted (werfesr/actions.rs).
            0x88C9_7E5E_37D8_2C5F,
            0x898F_4E90_4B06_F050,
            0x11DC_91E6_D75B_42D3,
        ]
        .into_iter()
        .filter(|&h| natives.find(h).is_none())
        .collect::<Vec<u64>>();
        // Not found in this executable (CptnTrainer's damage modifier and radio-off hashes): the menu dims them.
        assert_eq!(missing, [0xEE48_4EF5_2895_1B79, 0xCCF4_C8D9_84F9_8D22], "{missing:x?}");
        println!("{} sites, {} natives", sites.count(), natives.len());
    }
}
