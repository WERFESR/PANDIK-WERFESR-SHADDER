//! Silahlar (F4): the weapons the title has, read from its own weapon metadata, given to the player with its
//! own inventory function (full ammo where the weapon has an ammo item), on the title's thread
//! (`super::actions`).
//!
//! Ported from JustCity 0.1.4 (`crates/darner-hle/src/title_cheats.rs`, GPL-3.0-or-later), which took it
//! from ReVIctory (https://github.com/ReTerryDavis/ReVIctory, GPL-3.0-or-later): the weapon metadata scan
//! (`DAT_14a922fc0` with `g_pMetadataPoolBase`, filtered by the item database so only weapons a player can
//! hold are listed), the names from the item database's UI labels or the title's localized text, and the
//! give (`CPedWeaponInventory::GiveWeapon` + `SET_CURRENT_PED_WEAPON`). Build 1.0.2.1: every function's first
//! bytes are compared with the image ([`code_ok`]) before any is called; with other bytes the page is off.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// `[+0xab56e38]`: the player's ped.
const PLAYER_PED: usize = 0x0AB5_6E38;
/// The id of an entity, in it.
const ENTITY_ID: usize = 0x9c;
/// `g_pMetadataPoolBase`.
const METADATA_POOL_BASE: usize = 0x0AB8_3EC0;
/// `DAT_14a922fc0`: the weapon metadata store (`CWeaponInfo` wrapper entries in the metadata pool).
const WEAPONMETA_STORE: usize = 0x0A92_2FC0;
/// The item database (`CItemDatabase*`).
const ITEM_DATABASE: usize = 0x0ABB_75A0;
/// The title's "no transaction" id: a give that left it there was refused.
const NO_TRANSACTION: usize = 0x0AB3_CD80;
/// The item database's UI label types: the preferred name, then the name.
const LABEL_PREFERRED_NAME: u32 = 0x00DC_A6E6;
const LABEL_NAME: u32 = 0x7318_6832;
/// The reason the title's own weapon rewards give.
const GIVE_REASON: u32 = 0x0665_32DD;
/// The slot the inventory picks itself.
const INVENTORY_AUTO_SLOT: u32 = 0xA121_2100;

// The title's functions (offset in the image, its first bytes).
const TEXT_GET_LOCALIZED: usize = 0x010F_BF80;
const WEAPON_META_LOOKUP: usize = 0x0008_1790;
const PED_GET_INVENTORY: usize = 0x004D_D470;
const GIVE_WEAPON_TO_INVENTORY: usize = 0x02EE_4C60;
const SET_CURRENT_PED_WEAPON: usize = 0x04AA_2E50;
const WEAPON_MAX_AMMO: usize = 0x0149_E500;
const PED_WEAPON_MGR: usize = 0x050A_B0D0;
const ITEMDB_ITEM_LOOKUP: usize = 0x00B1_ED80;

const CHECKS: [(usize, &str); 8] = [
    (TEXT_GET_LOCALIZED, "4883ec284189d089ca488d4c242048b800000000ffffffff488901e8509da8ff"),
    (
        WEAPON_META_LOOKUP,
        "4157415641545657534883ec2885c90f84f5000000488b1514188a0a4885d20f84e5000000807a200189ce7506807a210175418b42144885c00f84cb00000048",
    ),
    (PED_GET_INVENTORY, "4883ec28e8170000004885c07409488b40184883c428c331c0ebf7"),
    (
        GIVE_WEAPON_TO_INVENTORY,
        "4157415641554154565755534881ecd80000004c89c74989d64c8d4424484c89ce4989cf4889fa49c70000000000e88dfcffff84c00f84a9010000408aaf8100",
    ),
    (
        SET_CURRENT_PED_WEAPON,
        "41574156565755534883ec284885c90f84990000004889cf8b899c0000004489ce4489c389d5e8558260004885c0747e4889f989eae8e6bb04fd4885c0746f49",
    ),
    (
        WEAPON_MAX_AMMO,
        "56574881ec98000000488d051084710989d648c74424200000000048894424284d85c075174889cf89f131d2e89fb9e9014889f94989c04885c0745b488d7c24",
    ),
    (PED_WEAPON_MGR, "4883ec28e8170000004885c07409488b40184883c428c331"),
    (ITEMDB_ITEM_LOOKUP, "56574883ec2889d64889cfe880fbe1ff84c0741389f1e835aa81024885ff0f94c108c17407eb514885ff744c0fb74f60"),
];

/// A weapon of the list.
#[derive(Clone, Debug)]
pub struct Weapon {
    pub hash: u32,
    pub name: String,
    pub category: String,
}

static LIST: Mutex<Vec<Weapon>> = Mutex::new(Vec::new());

/// The list as last read (empty before [`refresh`]).
pub fn list() -> Vec<Weapon> {
    LIST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// Whether every function used here is the code expected (build 1.0.2.1).
pub fn code_ok(base: usize) -> bool {
    CHECKS.iter().all(|(rva, bytes)| {
        let want = hex(bytes);
        read(base + rva, want.len()).is_some_and(|got| got == want)
    })
}

fn read(at: usize, n: usize) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 || at >> 47 != 0 || n == 0 {
        return None;
    }
    let mut out = vec![0u8; n];
    let mut done = 0usize;
    // SAFETY: the kernel copies at most `n` bytes into `out`, and fails where there is nothing to read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), n, &mut done) };
    (ok != 0 && done == n).then_some(out)
}

fn peek(at: usize, n: usize) -> Option<u64> {
    let b = read(at, n.min(8))?;
    let mut v = [0u8; 8];
    v[..b.len()].copy_from_slice(&b);
    Some(u64::from_le_bytes(v))
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap_or_default())
}
fn u16_at(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(b[off..off + 2].try_into().unwrap_or_default())
}
fn u64_at(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(b[off..off + 8].try_into().unwrap_or_default())
}

/// # Safety
/// `T` is the type of the title's function at `base + at`, checked by [`code_ok`].
unsafe fn game<T: Copy>(base: usize, at: usize) -> T {
    // SAFETY: by the caller.
    unsafe { std::mem::transmute_copy::<usize, T>(&(base + at)) }
}

/// A C string of the title's, at most `max` bytes.
fn read_cstr(ptr: usize, max: usize) -> Option<String> {
    if ptr == 0 {
        return None;
    }
    let mut buf = Vec::new();
    let mut off = 0;
    while off < max {
        let chunk = (max - off).min(32);
        let Some(bytes) = read(ptr + off, chunk) else {
            if off == 0 {
                return None;
            }
            break;
        };
        if let Some(nul) = bytes.iter().position(|&b| b == 0) {
            buf.extend_from_slice(&bytes[..nul]);
            break;
        }
        buf.extend_from_slice(&bytes);
        off += chunk;
    }
    let s = String::from_utf8_lossy(&buf).trim().to_owned();
    (!s.is_empty() && !s.eq_ignore_ascii_case("NULL")).then_some(s)
}

/// The title's text without its `~x~` tags and line breaks.
fn clean_text(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '~' {
            let look: String = chars.clone().take(17).collect();
            if let Some(len) = look.chars().position(|t| t == '~').filter(|&l| l > 0 && l <= 16) {
                let newline = len == 1 && look.starts_with(['n', 'N']);
                for _ in 0..=len {
                    chars.next();
                }
                if newline {
                    out.push(' ');
                }
                continue;
            }
        }
        out.push(if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c });
    }
    let s = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty() && !s.eq_ignore_ascii_case("NULL")).then_some(s)
}

/// The title's text for `hash`.
///
/// # Safety
/// On the title's thread; [`code_ok`] held.
unsafe fn localized(base: usize, hash: u32) -> Option<String> {
    if hash == 0 {
        return None;
    }
    type GetText = unsafe extern "system" fn(u32, u32) -> usize;
    // SAFETY: the title's text lookup (checked): a C string or null.
    let ptr = unsafe { game::<GetText>(base, TEXT_GET_LOCALIZED)(hash, 0) };
    clean_text(&read_cstr(ptr, 160)?)
}

/// The item database's tables this needs: item categories, and the UI labels of items and bundles.
struct ItemDb {
    /// `item -> (category, group)` (`+0x58`, stride 0x68).
    cats: HashMap<u32, (u32, u32)>,
    /// `bundle -> ui key` (`+0x70`, stride 0x20).
    bundle_keys: HashMap<u32, u32>,
    /// `key -> (title, groups, count)` for items (`+0x110`) and bundles (`+0x128`), stride 0x30.
    item_ui: HashMap<u32, (u32, usize, u16)>,
    bundle_ui: HashMap<u32, (u32, usize, u16)>,
}

impl ItemDb {
    fn load(base: usize) -> Self {
        let mut db = Self { cats: HashMap::new(), bundle_keys: HashMap::new(), item_ui: HashMap::new(), bundle_ui: HashMap::new() };
        let item_db = peek(base + ITEM_DATABASE, 8).unwrap_or(0) as usize;
        if item_db == 0 {
            return db;
        }
        let table = |ptr_at: usize, count_at: usize, stride: usize| -> Option<Vec<u8>> {
            let ptr = peek(item_db + ptr_at, 8)? as usize;
            let count = (peek(item_db + count_at, 2)? as usize).min(65535);
            (ptr != 0 && count > 0).then(|| read(ptr, count * stride)).flatten()
        };
        if let Some(raw) = table(0x58, 0x60, 0x68) {
            for e in raw.chunks_exact(0x68) {
                if u32_at(e, 0) != 0 {
                    db.cats.insert(u32_at(e, 0), (u32_at(e, 0x14), u32_at(e, 0x18)));
                }
            }
        }
        if let Some(raw) = table(0x70, 0x78, 0x20) {
            for e in raw.chunks_exact(0x20) {
                if u32_at(e, 0) != 0 && u32_at(e, 8) != 0 {
                    db.bundle_keys.insert(u32_at(e, 0), u32_at(e, 8));
                }
            }
        }
        for (ptr_at, count_at, map) in [(0x110, 0x118, &mut db.item_ui), (0x128, 0x130, &mut db.bundle_ui)] {
            if let Some(raw) = table(ptr_at, count_at, 0x30) {
                for e in raw.chunks_exact(0x30) {
                    if u32_at(e, 0) != 0 {
                        map.insert(u32_at(e, 0), (u32_at(e, 8), u64_at(e, 0x10) as usize, u16_at(e, 0x18)));
                    }
                }
            }
        }
        db
    }

    /// The name of a UI entry: its preferred name, its name, its title, else its shortest label.
    ///
    /// # Safety
    /// As [`localized`].
    unsafe fn ui_name(&self, base: usize, (title, groups, count): (u32, usize, u16)) -> Option<String> {
        let (mut preferred, mut name, mut others) = (0u32, 0u32, Vec::new());
        let count = usize::from(count).min(32);
        if groups != 0
            && count > 0
            && let Some(raw) = read(groups, count * 0x18)
        {
            for g in raw.chunks_exact(0x18) {
                let (kind, hashes, n) = (u32_at(g, 0), u64_at(g, 8) as usize, u16_at(g, 0x10));
                if hashes == 0 || n == 0 {
                    continue;
                }
                let Some(first) = peek(hashes, 4).map(|v| v as u32).filter(|&h| h != 0) else { continue };
                if kind == LABEL_PREFERRED_NAME {
                    preferred = first;
                    break;
                } else if kind == LABEL_NAME && name == 0 {
                    name = first;
                } else {
                    others.push(first);
                }
            }
        }
        for h in [preferred, name, title] {
            // SAFETY: forwarded.
            if let Some(s) = unsafe { localized(base, h) } {
                return Some(s);
            }
        }
        // SAFETY: forwarded.
        others.into_iter().filter_map(|h| unsafe { localized(base, h) }).min_by_key(String::len).filter(|s| s.len() <= 72)
    }

    /// # Safety
    /// As [`localized`].
    unsafe fn display_name(&self, base: usize, key: u32) -> Option<String> {
        if key == 0 {
            return None;
        }
        let entries = [
            self.item_ui.get(&key).copied(),
            self.bundle_keys.get(&key).and_then(|k| self.bundle_ui.get(k)).copied(),
            self.bundle_ui.get(&key).copied(),
        ];
        // SAFETY: forwarded.
        entries.into_iter().flatten().find_map(|e| unsafe { self.ui_name(base, e) })
    }
}

/// `(ammo item, default clip)` of a weapon metadata entry.
fn ammo_info(entry: usize) -> (u32, i32) {
    let info = peek(entry + 0x28, 8).unwrap_or(0) as usize;
    if info == 0 {
        return (0, 0);
    }
    let inner = peek(info + 0x10, 8).unwrap_or(0) as usize;
    let clip = if inner != 0 { (peek(inner + 0x2f0, 4).unwrap_or(0) as u32 as i32).clamp(0, 500) } else { 0 };
    let count = peek(info + 0x118, 2).unwrap_or(0) as u16;
    let ammo = peek(info + 0x110, 8).unwrap_or(0) as usize;
    let hash = if count > 0 && ammo != 0 {
        let first = peek(ammo, 8).unwrap_or(0) as usize;
        let meta = if first != 0 { peek(first + 0x28, 8).unwrap_or(0) as usize } else { 0 };
        if meta != 0 { peek(meta + 0x20, 4).unwrap_or(0) as u32 } else { 0 }
    } else {
        0
    };
    (hash, clip)
}

/// Reads the weapons the title has into the list; how many.
///
/// # Safety
/// On the title's thread, from the deferred call; [`code_ok`] held.
pub unsafe fn refresh(base: usize) -> Result<usize, String> {
    let store = peek(base + WEAPONMETA_STORE, 8).unwrap_or(0) as usize;
    let pool = peek(base + METADATA_POOL_BASE, 8).unwrap_or(0) as usize;
    if store == 0 || pool == 0 {
        return Err("silah verisi daha yuklenmedi (oyuna gir)".into());
    }
    let db = ItemDb::load(base);
    if db.cats.is_empty() {
        return Err("esya veritabani daha yuklenmedi (oyuna gir)".into());
    }
    let count = (peek(store + 0x14, 4).unwrap_or(0) as usize).min(4096);
    let offsets = peek(store + 0x18, 8).unwrap_or(0) as usize;
    let raw = read(offsets, count * 4).ok_or("silah listesi okunamadi")?;
    let mut seen = HashSet::new();
    let (mut named, mut unnamed) = (Vec::new(), Vec::new());
    for chunk in raw.chunks_exact(4) {
        let off = u32_at(chunk, 0) as usize;
        if off == 0 {
            continue;
        }
        let entry = pool.wrapping_add(off);
        let Some(header) = read(entry, 0x30) else { continue };
        if header[0x19] != 1 {
            continue;
        }
        let hash = u32_at(&header, 0x20);
        let info = u64_at(&header, 0x28) as usize;
        if hash == 0 || info == 0 || !seen.insert(hash) {
            continue;
        }
        // Only what the item database holds: a player's weapons, not vehicles', animals' or the title's own.
        let Some(&(cat, group)) = db.cats.get(&hash) else { continue };
        let has_ammo = ammo_info(entry).0 != 0;
        let inner = peek(info + 0x10, 8).unwrap_or(0) as usize;
        let (info_group, slot) =
            if inner != 0 { (peek(inner + 0x20, 4).unwrap_or(0) as u32, peek(inner + 0x30, 4).unwrap_or(0) as u32 as i32) } else { (0, 0) };
        // SAFETY: forwarded.
        let category = [group, cat, info_group]
            .into_iter()
            .find_map(|h| unsafe { db.display_name(base, h).or_else(|| localized(base, h)) })
            .unwrap_or_else(|| {
                match slot {
                    1 => "Tabancalar",
                    2 => "Uzun silahlar",
                    3 if has_ammo => "Atilanlar",
                    3 => "Yakin dovus",
                    _ if has_ammo => "Ates silahlari",
                    _ => "Diger",
                }
                .to_owned()
            });
        // SAFETY: forwarded.
        match unsafe { db.display_name(base, hash).or_else(|| localized(base, hash)) } {
            Some(name) => named.push(Weapon { hash, name, category }),
            None if unnamed.len() < 512 => {
                let name = format!("{category} #{:03} ({hash:#010x})", unnamed.len() + 1);
                unnamed.push(Weapon { hash, name, category });
            }
            None => {}
        }
    }
    let mut out = if named.is_empty() { unnamed } else { named };
    out.sort_by(|a, b| {
        (a.category.to_lowercase(), a.name.to_lowercase(), a.hash).cmp(&(b.category.to_lowercase(), b.name.to_lowercase(), b.hash))
    });
    // The same name twice in a category: numbered.
    let mut totals: HashMap<(String, String), usize> = HashMap::new();
    for w in &out {
        *totals.entry((w.category.to_lowercase(), w.name.to_lowercase())).or_default() += 1;
    }
    let mut nth: HashMap<(String, String), usize> = HashMap::new();
    for w in &mut out {
        let key = (w.category.to_lowercase(), w.name.to_lowercase());
        if totals[&key] > 1 {
            let n = nth.entry(key).or_default();
            *n += 1;
            if *n > 1 {
                w.name = format!("{} ({n})", w.name);
            }
        }
    }
    tracing::info!(store_count = count, weapons = out.len(), "werfesr menu: weapon list read");
    let n = out.len();
    *LIST.lock().unwrap_or_else(|e| e.into_inner()) = out;
    Ok(n)
}

/// The title's give request (`CWeaponGiveRequest`, 0x90 bytes).
#[repr(C, align(16))]
struct GiveRequest {
    bytes: [u8; 0x90],
}

impl GiveRequest {
    fn new(hash: u32, ammo: i32, equip: bool, to_storage: bool) -> Self {
        let mut r = Self { bytes: [0; 0x90] };
        if to_storage {
            r.bytes[0x81] = 1;
        } else {
            // +0x28: use +0x2c; +0x2c: 1 in the hand, 2 on the body.
            r.bytes[0x28] = 1;
            r.bytes[0x2c..0x30].copy_from_slice(&(if equip { 1u32 } else { 2 }).to_le_bytes());
        }
        r.bytes[0x64..0x68].copy_from_slice(&hash.to_le_bytes());
        r.bytes[0x70..0x74].copy_from_slice(&GIVE_REASON.to_le_bytes());
        r.bytes[0x74..0x78].copy_from_slice(&ammo.to_le_bytes());
        r.bytes[0x78..0x7c].copy_from_slice(&INVENTORY_AUTO_SLOT.to_le_bytes());
        // A full slot: the weapon in it is stowed.
        r.bytes[0x7c..0x80].copy_from_slice(&2u32.to_le_bytes());
        r
    }
}

/// Gives the weapon `hash` to the player, with as much ammo as it can carry, in the hand.
///
/// # Safety
/// On the title's thread, from the deferred call; [`code_ok`] held.
pub unsafe fn give(base: usize, hash: u32) -> Result<String, String> {
    let label = list().into_iter().find(|w| w.hash == hash).map_or_else(|| format!("{hash:#010x}"), |w| w.name);
    let ped = peek(base + PLAYER_PED, 8).unwrap_or(0) as usize;
    if ped == 0 {
        return Err("oyuncu yok".into());
    }
    let id = peek(ped + ENTITY_ID, 4).ok_or("oyuncu okunamadi")? as u32;
    type OfEntity = unsafe extern "system" fn(u32) -> usize;
    // SAFETY: the title's functions (checked) with the player's id.
    let inventory = unsafe { game::<OfEntity>(base, PED_GET_INVENTORY)(id) };
    if inventory == 0 {
        return Err("envanter daha hazir degil".into());
    }
    type MetaLookup = unsafe extern "system" fn(u32) -> usize;
    // SAFETY: as above.
    let entry = unsafe { game::<MetaLookup>(base, WEAPON_META_LOOKUP)(hash) };
    if entry == 0 {
        return Err(format!("{label}: oyunun silah verisinde yok"));
    }
    let (ammo_item, clip) = ammo_info(entry);
    let item_db = peek(base + ITEM_DATABASE, 8).unwrap_or(0) as usize;
    type ItemLookup = unsafe extern "system" fn(usize, u32) -> usize;
    // SAFETY: as above; the ammo is an item the inventory takes (flag bit 0 clear).
    let grantable = ammo_item != 0
        && item_db != 0
        && unsafe { game::<ItemLookup>(base, ITEMDB_ITEM_LOOKUP)(item_db, ammo_item) }
            .checked_add(0x18)
            .and_then(|at| peek(at, 1))
            .is_some_and(|flags| flags & 1 == 0);
    let ammo = if grantable {
        // SAFETY: as above.
        let manager = unsafe { game::<OfEntity>(base, PED_WEAPON_MGR)(id) };
        type MaxAmmo = unsafe extern "system" fn(usize, u32, usize) -> u32;
        // SAFETY: as above.
        let max = if manager != 0 { unsafe { game::<MaxAmmo>(base, WEAPON_MAX_AMMO)(manager, ammo_item, 0) } } else { 0 };
        if (1..=9999).contains(&max) {
            max as i32
        } else if clip > 0 {
            clip.saturating_mul(4).clamp(1, 250)
        } else {
            25
        }
    } else {
        0
    };
    let refused = peek(base + NO_TRANSACTION, 4).unwrap_or(0) as u32;
    type Give = unsafe extern "system" fn(usize, *mut u32, *mut GiveRequest, *const [u8; 0x68]);
    let callback = [0u8; 0x68];
    let mut tx = refused;
    let mut request = GiveRequest::new(hash, ammo, true, false);
    // SAFETY: the title's give (checked) on the player's weapon inventory (+0x190), its own request layout.
    unsafe { game::<Give>(base, GIVE_WEAPON_TO_INVENTORY)(inventory + 0x190, &mut tx, &mut request, &callback) };
    let mut stored = false;
    if tx == refused {
        // Carry slots full or locked: into the inventory's storage.
        let mut request = GiveRequest::new(hash, ammo, false, true);
        // SAFETY: as above.
        unsafe { game::<Give>(base, GIVE_WEAPON_TO_INVENTORY)(inventory + 0x190, &mut tx, &mut request, &callback) };
        stored = tx != refused;
    }
    if tx == refused {
        return Err(format!("{label}: oyun vermedi (envanter dolu ya da su an yasak)"));
    }
    if !stored {
        type SetCurrent = unsafe extern "system" fn(usize, u32, u8, u32, u8, u8, i32);
        // SAFETY: the title's equip (checked): in the right hand.
        unsafe { game::<SetCurrent>(base, SET_CURRENT_PED_WEAPON)(ped, hash, 1, 0, 0, 1, 0) };
    }
    tracing::info!(weapon = %label, hash = format_args!("{hash:#010x}"), ammo, stored, "werfesr menu: weapon given");
    Ok(match (ammo > 0, stored) {
        (true, false) => format!("{label}: {ammo} mermiyle elde"),
        (false, false) => format!("{label}: elde"),
        (_, true) => format!("{label}: envantere kondu"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_are_whole_bytes() {
        for (_, h) in CHECKS {
            assert_eq!(h.len() % 2, 0);
            assert_eq!(hex(h).len(), h.len() / 2);
        }
    }

    #[test]
    fn text_tags_and_breaks_go() {
        assert_eq!(clean_text("~r~Pistol~s~").as_deref(), Some("Pistol"));
        assert_eq!(clean_text("Pump~n~Shotgun").as_deref(), Some("Pump Shotgun"));
        assert_eq!(clean_text("  NULL "), None);
        assert_eq!(clean_text("a ~ b").as_deref(), Some("a ~ b"));
    }

    #[test]
    fn the_give_request_is_the_titles_layout() {
        let r = GiveRequest::new(0x1234_5678, 250, true, false);
        assert_eq!(r.bytes[0x28], 1);
        assert_eq!(u32_at(&r.bytes, 0x2c), 1);
        assert_eq!(u32_at(&r.bytes, 0x64), 0x1234_5678);
        assert_eq!(u32_at(&r.bytes, 0x70), GIVE_REASON);
        assert_eq!(u32_at(&r.bytes, 0x74), 250);
        assert_eq!(u32_at(&r.bytes, 0x78), INVENTORY_AUTO_SLOT);
        let s = GiveRequest::new(1, 0, false, true);
        assert_eq!((s.bytes[0x81], s.bytes[0x28]), (1, 0));
    }
}
