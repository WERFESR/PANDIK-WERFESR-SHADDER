//! Once a frame: how much room there is for textures that were in view a moment ago (`larp_loader::texture_keep`), and whether the title's
//! thread that brings the world in is on time (`larp_loader::world_loader`).

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use larp_loader::texture_keep::{self, Room};

/// Every so many frames.
const EVERY: u32 = 8;

pub(crate) fn frame() {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    larp_loader::world_loader::frame();
    larp_loader::arrival::frame();
    if !texture_keep::wants_room() {
        return;
    }
    let ms = |waited: std::time::Duration| waited.as_millis().try_into().unwrap_or(u32::MAX);
    let (waits, world) = (ms(crate::modules::dstorage::waits()), ms(crate::modules::dstorage::world_waits()));
    if !FRAMES.fetch_add(1, Relaxed).is_multiple_of(EVERY) {
        return texture_keep::reads(waits, world);
    }
    larp_gpu::driver_files_make_room();
    texture_keep::frame(Room {
        card: larp_gpu::cardmem::room_for_textures(),
        seen: larp_gpu::cardmem::room_for_seen_textures(),
        memory: larp_gpu::memory_left(),
        waits,
        world,
        drawn: larp_gpu::drawn_part(),
    });
}
