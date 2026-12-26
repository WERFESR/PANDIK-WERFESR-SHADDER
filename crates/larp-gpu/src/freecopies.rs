//! Copies into textures no shader can have seen go to the graphics queue without a wait for the
//! compute queue (`LARP_FREE_COPIES=1`).
//!
//! Ahead of a submission's lists the layer copies streamed levels into host textures
//! (`Host::mips_send`, `Host::texture_drain`). What shaders read through views picked from a heap
//! is not tracked, so those copies stood behind every compute flight in the air: the graphics
//! queue emptied while the compute queue finished work that has nothing to do with them. While
//! driving that is every frame.
//!
//! The wait guards one thing: a flight reading a texture while a copy writes it or a barrier
//! moves it. Neither can be where
//! - what is written was never shown: a slot is made of a mip handle's texture only once the
//!   drain that filled it is sent (`crate::texevents` `handle_shows`), and a flight sent before
//!   names a texture that did not exist or was not in a slot; its memory is given out again only
//!   once every submission that ran beside its last use has finished (`crate::host::retire`);
//! - what is read is not moved. A mip handle's texture rested in the shader-read state, and the
//!   copy of the levels a change keeps moved it out and back. With this on it rests in the
//!   shader-read and copy-source states together, as a loaded handle's always did.
//!
//! The compute queue still goes behind the copies (`Host::sends_signal`): its later lists may
//! read what they wrote.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATES};

use crate::mips::Op;
use crate::texevents::Hosted;

/// `LARP_FREE_COPIES=1` (opt-in).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_FREE_COPIES").is_ok_and(|v| v.trim() == "1"))
}

/// Since the last line, of the mip handles' copies and of the texture events' uploads: drains
/// that went without the wait, and drains that had to take it.
static DRAINS: [[AtomicU64; 2]; 2] = [const { [const { AtomicU64::new(0) }; 2] }; 2];

fn counted(what: usize, free: bool) -> bool {
    DRAINS[what][usize::from(!free)].fetch_add(1, Relaxed);
    free
}

/// Whether a texture that rests in `rest` is a copy's source as it is.
pub(crate) fn rests_as_source(rest: D3D12_RESOURCE_STATES) -> bool {
    rest.0 & D3D12_RESOURCE_STATE_COPY_SOURCE.0 != 0
}

/// Whether `ops` need no wait for the compute queue.
pub(crate) fn mips(ops: &[Op]) -> bool {
    on() && counted(0, ops.iter().all(free))
}

fn free(op: &Op) -> bool {
    match op {
        Op::Upload { into, .. } | Op::GpuUpload { into, .. } => into.never_sent(),
        Op::Copy { from, into, .. } => {
            into.never_sent() && !Arc::ptr_eq(from, into) && (from.never_sent() || rests_as_source(from.rest()))
        }
        // (Only a texture no drain has had is moved for it.)
        Op::Shows { .. } => true,
    }
}

/// Whether uploads into `textures` need no wait for the compute queue: each has its first.
pub(crate) fn events<'a>(mut textures: impl Iterator<Item = &'a Hosted>) -> bool {
    on() && counted(1, textures.all(|h| !h.ready()))
}

/// The log's line of what was counted since the last, with `LARP_CARD_TIMES`.
pub(crate) fn report(frames: f64) {
    if !on() {
        return;
    }
    let n = DRAINS.each_ref().map(|d| d.each_ref().map(|n| n.swap(0, Relaxed) as f64 / frames));
    tracing::info!(
        "copies into unseen textures (LARP_FREE_COPIES), per frame: the mip handles' without a wait for the compute \
         queue {:.2}, with it {:.2}; the texture events' {:.2}, {:.2}",
        n[0][0],
        n[0][1],
        n[1][0],
        n[1][1],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE as COMPUTE_READ, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE as PIXEL_READ,
    };

    fn copy(from: &Arc<Hosted>, into: &Arc<Hosted>) -> Op {
        Op::Copy { from: from.clone(), into: into.clone(), subresources: vec![(0, 1)] }
    }

    /// A copy goes ahead of the flights in the air only where none of them can read what it
    /// writes or what it moves.
    #[test]
    fn only_what_no_flight_can_read_is_written_or_moved_without_the_wait() {
        let read = COMPUTE_READ | PIXEL_READ;
        let source = read | D3D12_RESOURCE_STATE_COPY_SOURCE;
        let shown = |rest| {
            let h = Hosted::resting(rest);
            h.set_sent(3);
            h
        };
        let new = || Hosted::resting(source);
        assert!(free(&copy(&shown(source), &new())));
        assert!(free(&copy(&new(), &new())));
        // The source is on screen and would be moved to be read.
        assert!(!free(&copy(&shown(read), &new())));
        // What is written is on screen, whatever it is written from.
        assert!(!free(&copy(&new(), &shown(source))));
        assert!(!free(&copy(&shown(source), &shown(source))));
        // Levels moved inside one texture.
        let own = new();
        assert!(!free(&copy(&own, &own)));
        assert!(free(&Op::Shows { handle: 1, hosted: shown(read) }));
    }

    #[test]
    fn a_source_is_left_where_it_rests_only_if_that_holds_a_copys_read() {
        assert!(rests_as_source(D3D12_RESOURCE_STATE_COPY_SOURCE | COMPUTE_READ));
        assert!(!rests_as_source(COMPUTE_READ | PIXEL_READ));
    }
}
