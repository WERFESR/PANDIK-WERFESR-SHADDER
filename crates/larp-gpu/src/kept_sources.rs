//! Keeps the translations of an earlier translator where this one makes the same.
//!
//! A kept translation is named by the BLAKE3 of the translator's sources
//! (`shader_cache::build`), so any edit of its code, however small, has every program
//! translated again: some 55,000 of them for one who has played, the best part of an hour on
//! the title's first loading screen. An edit that changes only programs named by hash needs
//! none of it: those programs' own keys say so already (`larp_shader::emit::rules_for`).
//!
//! For such an edit [`KEPT`] says that this build's sources ([`Kept::now`]) make, but for
//! those programs, what the earlier sources made, and holds as much of the hash of the
//! earlier ones as it takes to end it with this run's settings: the chaining values of their
//! whole subtrees and the bytes behind them. Any other edit gives other sources than `now`
//! and so keys of its own, as before: nothing is kept by mistake, only by the statement in
//! `kept_sources/kept.rs`, which a run of the test `write_kept_sources` makes and a comparison
//! of the translations before and after has to back.

use blake3::hazmat::{ChainingValue, HasherExt, Mode, left_subtree_len, merge_subtrees_non_root, merge_subtrees_root};

/// Earlier sources whose translations this build's sources would make again.
pub(crate) struct Kept {
    /// The BLAKE3 of this build's sources, as [`identity`] takes them.
    now: [u8; 32],
    /// The earlier sources' whole subtrees, the largest first: their chunks (1024 bytes each)
    /// and chaining value.
    subtrees: &'static [(u64, ChainingValue)],
    /// The earlier sources' bytes behind them.
    rest: &'static [u8],
}

/// None when no earlier translations are kept.
const KEPT: Option<Kept> = include!("kept_sources/kept.rs");

const CHUNK: u64 = blake3::CHUNK_LEN as u64;

/// The hash that names the translations made by `sources` with `settings` (both as they are
/// hashed, one behind the other), or by the earlier sources [`KEPT`] names.
pub(crate) fn identity(sources: &[u8], settings: &[u8]) -> [u8; 32] {
    if let Some(kept) = &KEPT
        && blake3::hash(sources).as_bytes() == &kept.now
    {
        tracing::info!("shader cache: this build keeps the translations of an earlier one, but for the programs it changed");
        return resumed(kept.subtrees, kept.rest, settings);
    }
    let mut hash = blake3::Hasher::new();
    hash.update(sources).update(settings);
    *hash.finalize().as_bytes()
}

/// The BLAKE3 of the bytes `subtrees` and `rest` stand for with `behind` after them.
fn resumed(subtrees: &[(u64, ChainingValue)], rest: &[u8], behind: &[u8]) -> [u8; 32] {
    let whole = subtrees.iter().map(|s| s.0).sum::<u64>() * CHUNK;
    let bytes = [rest, behind].concat();
    let len = whole + bytes.len() as u64;
    if whole == 0 {
        return *blake3::hash(&bytes).as_bytes();
    }
    // (With nothing behind one whole subtree the hash would be that subtree's own as a root,
    // which its chaining value does not give: `behind` is never empty.)
    assert!(len > whole);
    let tree = Tree { subtrees, whole, bytes: &bytes };
    let left = left_subtree_len(len);
    *merge_subtrees_root(&tree.value(0, left), &tree.value(left, len - left), Mode::Hash).as_bytes()
}

struct Tree<'a> {
    subtrees: &'a [(u64, ChainingValue)],
    /// Bytes under `subtrees`.
    whole: u64,
    /// The bytes behind those.
    bytes: &'a [u8],
}

impl Tree<'_> {
    /// The chaining value of the subtree of `len` bytes at `from`.
    fn value(&self, from: u64, len: u64) -> ChainingValue {
        if from >= self.whole {
            let at = (from - self.whole) as usize;
            let mut hash = blake3::Hasher::new();
            hash.set_input_offset(from);
            hash.update(&self.bytes[at..at + len as usize]);
            return hash.finalize_non_root();
        }
        let mut at = 0;
        for (chunks, value) in self.subtrees {
            if (at, chunks * CHUNK) == (from, len) {
                return *value;
            }
            at += chunks * CHUNK;
        }
        // Not one of them, and it begins before their end: it holds more than one.
        let left = left_subtree_len(len);
        merge_subtrees_non_root(&self.value(from, left), &self.value(from + left, len - left), Mode::Hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole subtrees of `bytes`, the largest first, and the bytes behind them.
    fn taken_apart(bytes: &[u8]) -> (Vec<(u64, ChainingValue)>, &[u8]) {
        let mut subtrees = Vec::new();
        let mut at = 0u64;
        let mut chunks = bytes.len() as u64 / CHUNK;
        while chunks > 0 {
            let size = 1 << chunks.ilog2();
            let mut hash = blake3::Hasher::new();
            hash.set_input_offset(at);
            hash.update(&bytes[at as usize..(at + size * CHUNK) as usize]);
            subtrees.push((size, hash.finalize_non_root()));
            at += size * CHUNK;
            chunks -= size;
        }
        (subtrees, &bytes[at as usize..])
    }

    #[test]
    fn a_resumed_hash_is_the_hash_of_the_whole() {
        let bytes: Vec<u8> = (0..400_000u32).map(|n| (n.wrapping_mul(0x9e37_79b1) >> 24) as u8).collect();
        for first in [0, 1, 1023, 1024, 1025, 2048, 3072, 4096, 5000, 7168, 8192, 65_536, 130_000, 262_144, 300_001] {
            let (subtrees, rest) = taken_apart(&bytes[..first]);
            for behind in [1, 7, 500, 1023, 1024, 1025, 2049, 4096, 9000, 70_000] {
                assert_eq!(
                    resumed(&subtrees, rest, &bytes[first..first + behind]),
                    *blake3::hash(&bytes[..first + behind]).as_bytes(),
                    "{first} bytes and {behind} behind"
                );
            }
        }
    }

    /// Fails when the translator's sources are no longer those the statement in
    /// `kept_sources/kept.rs` is about: every kept translation would be made again. Where the
    /// edit changes only programs named by hash (compare the translations before and after),
    /// make the statement anew (`write_kept_sources`); else put `None` there.
    #[test]
    fn the_statement_is_about_these_sources() {
        if let Some(kept) = &KEPT {
            assert_eq!(blake3::hash(&crate::shader_cache::sources()).as_bytes(), &kept.now);
        }
    }

    /// Writes `kept_sources/kept.rs`: `LARP_KEPT_FROM` is the folder of a checkout whose
    /// translations are to be kept.
    #[test]
    #[ignore = "writes a source file"]
    fn write_kept_sources() {
        use std::fmt::Write;
        let from = std::path::PathBuf::from(std::env::var_os("LARP_KEPT_FROM").expect("LARP_KEPT_FROM"));
        let read = |path: &str| std::fs::read_to_string(from.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let lib = read("crates/larp-shader/src/lib.rs");
        let list = lib.split("pub fn sources()").nth(1).unwrap().split("\n}").next().unwrap();
        let mut earlier = Vec::new();
        for name in list.split("include_str!(\"").skip(1).map(|n| n.split('"').next().unwrap()) {
            crate::shader_cache::normalized(&mut earlier, &read(&format!("crates/larp-shader/src/{name}")));
        }
        crate::shader_cache::normalized(&mut earlier, &read("crates/larp-gpu/src/shader_cache.rs"));
        let (subtrees, rest) = taken_apart(&earlier);
        let mut out = format!(
            "// Made by the test `write_kept_sources` (`kept_sources.rs`, which says what it is).\nSome(Kept {{\n    now: {:?},\n    subtrees: &[\n",
            blake3::hash(&crate::shader_cache::sources()).as_bytes()
        );
        for (chunks, value) in subtrees {
            writeln!(out, "        ({chunks}, {value:?}),").unwrap();
        }
        writeln!(out, "    ],\n    rest: &{rest:?},\n}})").unwrap();
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/kept_sources/kept.rs"), out).unwrap();
    }
}
