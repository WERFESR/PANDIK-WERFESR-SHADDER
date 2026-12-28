//! Guards against ends of the game that lie in the title's own code (build 1.0.2.1), each at its own place in the image,
//! compared byte for byte before anything is written. Where nothing goes wrong the title does what it always did.
//!
//! `LARP_TITLE_GUARDS=0` leaves all of them out, and each has a switch of its own (see its file). `water_glass.rs` is no
//! guard but a picture's correction, and only for who asks for it (`LARP_WATER_GLASS=1`).
//!
//! The guards are PengVIn's, Darner's, VODKA's and Coroq's by way of Suspect 2.4.0, all GPL-3.0-or-later; each file names
//! its own. The Port and the Native version have this folder byte for byte the same.

mod entity_components;
mod event_pool;
mod instance_list;
mod interior_bounds;
mod page_transitions;
mod pool_wait;
mod script_null;
mod title_code;
mod vehicle_lod_distances;
mod water_glass;

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD, ReadProcessMemory};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Whether the guards are wanted at all, for one that lies elsewhere: `switch` is its own.
pub fn wanted(switch: &str) -> bool {
    title_code::on(switch)
}

/// Puts the guards in the image at `base`, if it is the build they were written for. `script_calls`: a script's calls on an
/// object that is gone are answered here, for an engine without a guard of its own for them. Call once, after every other
/// change of the title's code and before the title runs.
pub fn install(hash: &str, base: usize, script_calls: bool) {
    script_null::script_null_unless_off(hash, base, script_calls);
    pool_wait::pool_wait_unless_off(hash, base);
    instance_list::install(hash, base);
    event_pool::install(hash, base);
    vehicle_lod_distances::install(hash, base);
    interior_bounds::install(hash, base);
    entity_components::install(hash, base);
    page_transitions::install(hash, base);
    water_glass::install(hash, base);
}

/// For the exception handler: `true` if `ctx` now goes on past the fault. `false` leaves everything as it was.
pub(crate) fn recover(fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    script_null::recover(fault, ctx) || pool_wait::recover(fault, ctx)
}

fn read<const N: usize>(address: usize) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    read_into(address, &mut bytes).then_some(bytes)
}

/// Fills `bytes` from `address`, through the kernel, which refuses a page that cannot be read instead of faulting:
/// whether all of them were read.
fn read_into(address: usize, bytes: &mut [u8]) -> bool {
    let mut copied = 0;
    // SAFETY: the OS checks the source range. The destination is a live slice of that length.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), address as *const _, bytes.as_mut_ptr().cast(), bytes.len(), &mut copied)
    };
    ok != 0 && copied == bytes.len()
}

fn word(base: usize, offset: usize) -> Option<usize> {
    Some(usize::from_le_bytes(read(base.checked_add(offset)?)?))
}
