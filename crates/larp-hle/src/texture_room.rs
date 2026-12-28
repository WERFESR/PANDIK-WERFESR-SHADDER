//! Once a frame: how much room there is for textures that were in view a moment ago (`larp_loader::texture_keep`), and whether the title's
//! thread that brings the world in is on time (`larp_loader::world_loader`).

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use larp_loader::texture_keep::{self, Room};

/// Every so many frames.
const EVERY: u32 = 8;

pub(crate) fn frame() {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    larp_loader::world_loader::frame();
    if !texture_keep::wants_room() || !FRAMES.fetch_add(1, Relaxed).is_multiple_of(EVERY) {
        return;
    }
    larp_gpu::driver_files_make_room();
    texture_keep::frame(Room {
        card: larp_gpu::cardmem::room_for_textures(),
        memory: larp_gpu::memory_left(),
        waits: crate::modules::dstorage::waits().as_millis().try_into().unwrap_or(u32::MAX),
        drawn: larp_gpu::drawn_part(),
    });
}
