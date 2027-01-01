// SPDX-License-Identifier: GPL-3.0-or-later

//! Lets so many threads unpack at once. Many helpers (`LARP_READ_HELPERS=auto`) wait for the disk; without this they would all unpack when it gives them
//! what they wait for, and take the processor from the frame. (`tequila-pc` has the same in `system/reads.rs`.)
//!
//! Whoever is through takes locks behind it, never the other way round: nobody waits here with one.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

pub(super) struct Gate {
    free: Mutex<usize>,
    more: Condvar,
}

/// One of those, until this goes.
pub(super) struct Through<'a>(&'a Gate);

impl Gate {
    pub(super) fn new(most: usize) -> Gate {
        Gate { free: Mutex::new(most.max(1)), more: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, usize> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn enter(&self) -> Through<'_> {
        let mut free = self.lock();
        while *free == 0 {
            free = self.more.wait(free).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        Through(self)
    }
}

impl Drop for Through<'_> {
    fn drop(&mut self) {
        *self.0.lock() += 1;
        self.0.more.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// However many threads come, so many are through at once, and all of them get through.
    #[test]
    fn a_gate_lets_so_many_through_at_once() {
        let (gate, inside, most, all) = (Gate::new(3), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..12 {
                scope.spawn(|| {
                    for _ in 0..50 {
                        let _through = gate.enter();
                        most.fetch_max(inside.fetch_add(1, SeqCst) + 1, SeqCst);
                        std::thread::yield_now();
                        all.fetch_add(1, SeqCst);
                        inside.fetch_sub(1, SeqCst);
                    }
                });
            }
        });
        assert_eq!((all.load(SeqCst), *gate.lock()), (600, 3));
        assert!((1..=3).contains(&most.load(SeqCst)));
    }
}
