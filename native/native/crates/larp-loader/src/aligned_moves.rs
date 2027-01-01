//! A mod that gives a function of the title's a place for a vector which does not lie on 16 bytes gets its answer.
//!
//! The title's compiler moves vectors with instructions that want their place on 16 (or 32) bytes, for its own scripts always give such a one. Mods do not:
//! a buffer of a script host's lies on 8, and half of the time not on 16. The player's logs of 2026-12-29 have it 444 times in 43 seconds, for one mod that
//! asks what a ray hit (`GET_SHAPE_TEST_RESULT`, `vmovaps [rdi], xmm0` at `+0x1aba22c`): each time the processor refuses, the host gives the lock back and
//! goes on without the answer, and after three in a row it never calls that function again. What the mod did with it (who sees whom, where the ground is)
//! is gone for the rest of the game.
//!
//! Every such instruction has a sister that does the same and takes any place, of the same length: one byte differs. So the instruction that was refused is
//! made that one, where it stands, and runs again. With a place that lies right the two are equally fast. Only an access that would have failed comes this
//! way, and only for an address that could be one: a wild one (an address no program can have is refused with the same words) goes on to the report as before.
//!
//! `LARP_ALIGNED_MOVES=0` turns it off.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD, FlushInstructionCache};
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const TITLE_HASH: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The longest instruction looked at: two bytes before a VEX of three, its opcode, two for the operand and a distance of four, and one to spare.
const LOOKED_AT: usize = 12;
/// The lines written for one run.
const LINES: u32 = 32;

/// The title's instructions: the first address, and how many bytes.
static CODE: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static CHANGED: AtomicU32 = AtomicU32::new(0);

/// Turns it on for a mapped image of the build it knows. Call before a mod is loaded.
pub fn enable_aligned_moves(hash: &str, base: usize) -> bool {
    let code = (hash == TITLE_HASH && base != 0).then(|| instructions(base)).flatten();
    let (at, bytes) = code.unwrap_or_default();
    CODE[1].store(bytes, Relaxed);
    CODE[0].store(at, Relaxed);
    code.is_some()
}

/// The first section of the program at `base`, if that holds instructions.
fn instructions(base: usize) -> Option<(usize, usize)> {
    let u32_at = |at: usize| crate::crash::diagnostic_bytes(base.checked_add(at)?).map(|bytes| u32::from_le_bytes(bytes) as usize);
    let pe = u32_at(0x3c).filter(|&pe| pe < 0x1000)?;
    let section = pe + 24 + (u32_at(pe + 20)? & 0xffff);
    (u32_at(section)?.to_le_bytes().starts_with(b".tex")).then_some(())?;
    Some((base.checked_add(u32_at(section + 12)?)?, u32_at(section + 8)?)).filter(|&(_, bytes)| bytes != 0)
}

/// An instruction that moves a vector between a register and memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Move {
    /// The byte in which it differs from its sister that takes any place, and what stands there in that one. None: it is that one.
    change: Option<(usize, u8)>,
    /// Where its operand begins, and the bits that make its two registers those above 7 (the base's, the index's).
    operand: usize,
    above: [bool; 2],
}

/// The move at the beginning of `code`: `(v)movaps`, `(v)movapd`, `(v)movdqa`, of 16 or 32 bytes, or one of their sisters.
fn vector_move(code: &[u8]) -> Option<Move> {
    let at = |i: usize| code.get(i).copied();
    // Where the opcode stands, where the byte that says which of them it is, and what that says: 0 nothing, 1 `66`, 2 `f3`, 3 `f2`.
    let (opcode, kind_at, kind, above) = match at(0)? {
        0xc5 => (2, 1, at(1)? & 3, [false; 2]),
        0xc4 => {
            // (The first of the three tables of opcodes; the bits of the registers stand the other way round.)
            (at(1)? & 0x1f == 1).then_some(())?;
            (3, 2, at(2)? & 3, [at(1)? & 0x20 == 0, at(1)? & 0x40 == 0])
        }
        first => {
            let kind = match first {
                0x66 => 1,
                0xf3 => 2,
                0xf2 => 3,
                _ => 0,
            };
            let mut i = usize::from(kind != 0);
            let rex = if at(i)? & 0xf0 == 0x40 { at(i)? } else { 0 };
            i += usize::from(rex != 0);
            (at(i)? == 0x0f).then_some(())?;
            (i + 1, 0, kind, [rex & 1 != 0, rex & 2 != 0])
        }
    };
    let change = match (at(opcode)?, kind) {
        (op @ (0x28 | 0x29), 0 | 1) => Some((opcode, op ^ 0x38)),
        (0x10 | 0x11, 0 | 1) => None,
        (0x6f | 0x7f, 1) if matches!(at(0)?, 0xc4 | 0xc5) => Some((kind_at, at(kind_at)? ^ 3)),
        (0x6f | 0x7f, 1) => Some((0, 0xf3)),
        (0x6f | 0x7f, 2) => None,
        _ => return None,
    };
    Some(Move { change, operand: opcode + 1, above })
}

/// The address an operand of `code` means, by the registers. None: it is no memory, or lies beside the instruction (the title's own, which lies right).
fn address(code: &[u8], of: &Move, register: impl Fn(u8) -> u64) -> Option<u64> {
    let at = |i: usize| code.get(i).copied();
    let numbered = |low: u8, above: bool| register(low & 7 | u8::from(above) << 3);
    let modrm = at(of.operand)?;
    let (mode, low) = (modrm >> 6, modrm & 7);
    let mut next = of.operand + 1;
    let mut place = 0u64;
    let mut no_base = mode == 0 && low == 5;
    if mode == 3 || no_base {
        return None;
    }
    if low == 4 {
        let sib = at(next)?;
        next += 1;
        no_base = mode == 0 && sib & 7 == 5;
        if !no_base {
            place = numbered(sib, of.above[0]);
        }
        if (sib >> 3) & 7 != 4 || of.above[1] {
            place = place.wrapping_add(numbered(sib >> 3, of.above[1]) << (sib >> 6));
        }
    } else {
        place = numbered(low, of.above[0]);
    }
    let distance = match mode {
        1 => i64::from(at(next)? as i8),
        _ if mode == 2 || no_base => i64::from(i32::from_le_bytes(code.get(next..next + 4)?.try_into().ok()?)),
        _ => 0,
    };
    Some(place.wrapping_add_signed(distance))
}

/// Whether a program can have memory at `address`, for a vector that does not lie right there.
fn lies_wrong(address: u64) -> bool {
    address % 16 != 0 && (0x1_0000..0x7fff_ffff_0000).contains(&address)
}

/// What there is to do at a fault: nothing more (another thread was refused by the same instruction and has changed it by now), or a byte to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Do {
    Again,
    Change { at: usize, to: u8 },
}

fn wanted(range: (usize, usize), fault: &EXCEPTION_RECORD, ctx: &CONTEXT) -> Option<Do> {
    let at = ctx.Rip as usize;
    // (Refused for its place, not for want of memory there: Windows then says it read the last address of all.)
    if fault.ExceptionCode != EXCEPTION_ACCESS_VIOLATION
        || fault.NumberParameters < 2
        || fault.ExceptionInformation[1] != usize::MAX
        || at.checked_sub(range.0).is_none_or(|offset| offset >= range.1)
    {
        return None;
    }
    let code: [u8; LOOKED_AT] = crate::crash::diagnostic_bytes(at)?;
    let of = vector_move(&code)?;
    let register = |number: u8| {
        [
            ctx.Rax, ctx.Rcx, ctx.Rdx, ctx.Rbx, ctx.Rsp, ctx.Rbp, ctx.Rsi, ctx.Rdi, ctx.R8, ctx.R9, ctx.R10, ctx.R11, ctx.R12, ctx.R13, ctx.R14, ctx.R15,
        ][usize::from(number & 15)]
    };
    lies_wrong(address(&code, &of, register)?).then_some(match of.change {
        Some((byte, to)) => Do::Change { at: at + byte, to },
        None => Do::Again,
    })
}

/// One byte of the title's instructions. (One byte is written whole: a thread that runs there meets the old instruction or the new one.)
fn change(at: usize, to: u8) -> bool {
    let mut was = 0;
    // SAFETY: a byte that was just read, in the title's own instructions, whose protection is given back; both instructions do the same.
    unsafe {
        if VirtualProtect(at as *const _, 1, PAGE_EXECUTE_READWRITE, &mut was) == 0 {
            return false;
        }
        (at as *mut u8).write_volatile(to);
        VirtualProtect(at as *const _, 1, was, &mut was);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, 1);
    }
    true
}

/// Called by the handler of faults: whether the thread may go on with the same instruction.
pub(crate) fn recover(fault: &EXCEPTION_RECORD, ctx: &CONTEXT) -> bool {
    let range = (CODE[0].load(Relaxed), CODE[1].load(Relaxed));
    match wanted(range, fault, ctx) {
        None => false,
        Some(Do::Again) => true,
        Some(Do::Change { at, to }) => {
            let done = change(at, to);
            if done && CHANGED.fetch_add(1, Relaxed) < LINES {
                tracing::info!("mods: a vector's place did not lie on 16 bytes at title+{:#x}; the instruction there takes any place now", ctx.Rip as usize + 0x1000 - range.0);
            }
            done
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each move, its sister (as a disassembler reads both), and where it goes: `[rdi]`, `[rsi+0x10]`, `[r12]`, `[rsp+rcx*4-8]`, `[r13+r9*2+0x12345678]`.
    const PAIRS: &[(&[u8], &[u8], u64)] = &[
        (&[0xc5, 0xf8, 0x29, 0x07], &[0xc5, 0xf8, 0x11, 0x07], 0x7000),
        (&[0xc5, 0xf8, 0x28, 0x46, 0x10], &[0xc5, 0xf8, 0x10, 0x46, 0x10], 0x6010),
        (&[0xc5, 0xfd, 0x29, 0x07], &[0xc5, 0xfd, 0x11, 0x07], 0x7000),
        (&[0xc5, 0xf9, 0x7f, 0x07], &[0xc5, 0xfa, 0x7f, 0x07], 0x7000),
        (&[0xc5, 0xf9, 0x6f, 0x07], &[0xc5, 0xfa, 0x6f, 0x07], 0x7000),
        (&[0xc4, 0xc1, 0x78, 0x29, 0x04, 0x24], &[0xc4, 0xc1, 0x78, 0x11, 0x04, 0x24], 0xc000),
        (&[0xc4, 0xc1, 0x79, 0x7f, 0x04, 0x24], &[0xc4, 0xc1, 0x7a, 0x7f, 0x04, 0x24], 0xc000),
        (&[0x0f, 0x29, 0x07], &[0x0f, 0x11, 0x07], 0x7000),
        (&[0x0f, 0x28, 0x44, 0x8c, 0xf8], &[0x0f, 0x10, 0x44, 0x8c, 0xf8], 0x4000 + 4 * 0x1000 - 8),
        (&[0x66, 0x0f, 0x29, 0x07], &[0x66, 0x0f, 0x11, 0x07], 0x7000),
        (&[0x66, 0x44, 0x0f, 0x7f, 0x07], &[0xf3, 0x44, 0x0f, 0x7f, 0x07], 0x7000),
        (
            &[0x47, 0x0f, 0x29, 0x84, 0x4d, 0x78, 0x56, 0x34, 0x12],
            &[0x47, 0x0f, 0x11, 0x84, 0x4d, 0x78, 0x56, 0x34, 0x12],
            0xd000 + 2 * 0x9000 + 0x1234_5678,
        ),
    ];

    /// Register `n` holds `n * 0x1000`.
    fn numbered(n: u8) -> u64 {
        u64::from(n) * 0x1000
    }

    #[test]
    fn every_move_has_its_sister_and_its_place() {
        for &(code, sister, place) in PAIRS {
            let of = vector_move(code).unwrap_or_else(|| panic!("{code:02x?}"));
            let (at, to) = of.change.unwrap();
            let mut made = code.to_vec();
            made[at] = to;
            assert_eq!(made, sister);
            assert_eq!(address(code, &of, numbered), Some(place), "{code:02x?}");
            let after = vector_move(sister).unwrap();
            assert_eq!((after.change, address(sister, &after, numbered)), (None, Some(place)), "{sister:02x?}");
        }
    }

    #[test]
    fn what_is_no_such_move_is_left_alone() {
        for other in [
            // Past the caches, a sum, a number, one of four bytes, a byte of a table, no code at all; a table of opcodes that is another.
            &[0xc5, 0xf8, 0x2b, 0x07][..],
            &[0xc5, 0xf8, 0x58, 0x07],
            &[0x48, 0x89, 0x07, 0x90],
            &[0xf3, 0x0f, 0x11, 0x07],
            &[0x0f, 0xb6, 0x07, 0x90],
            &[0xc4, 0xe2, 0x79, 0x29, 0x07],
            &[0x0f],
            &[],
        ] {
            assert_eq!(vector_move(other), None, "{other:02x?}");
        }
        // From one register to another, and beside the instruction.
        for code in [&[0xc5, 0xf8, 0x28, 0xc1][..], &[0xc5, 0xf8, 0x28, 0x05, 1, 0, 0, 0]] {
            assert_eq!(address(code, &vector_move(code).unwrap(), numbered), None);
        }
        assert!(lies_wrong(0x1234_5678) && !lies_wrong(0x1234_5670) && !lies_wrong(8) && !lies_wrong(0xdead_beef_dead_beef));
    }

    fn at(rip: usize, rdi: u64) -> (EXCEPTION_RECORD, CONTEXT) {
        // SAFETY: the Windows structures contain integers, pointers and byte arrays.
        let (mut fault, mut ctx): (EXCEPTION_RECORD, CONTEXT) = unsafe { std::mem::zeroed() };
        fault.ExceptionCode = EXCEPTION_ACCESS_VIOLATION;
        fault.NumberParameters = 2;
        fault.ExceptionInformation[1] = usize::MAX;
        (ctx.Rip, ctx.Rdi) = (rip as u64, rdi);
        (fault, ctx)
    }

    #[test]
    fn a_refused_move_is_changed_once_and_a_wild_address_is_not() {
        let mut code = vec![0x90u8; 64];
        code[16..20].copy_from_slice(&[0xc5, 0xf8, 0x29, 0x07]);
        let (base, place) = (code.as_ptr() as usize, code.as_ptr() as usize + 16);
        let range = (base, code.len());
        let (fault, ctx) = at(place, 0x1234_5678);
        assert_eq!(wanted(range, &fault, &ctx), Some(Do::Change { at: place + 2, to: 0x11 }));
        // A thread that was refused before another changed it goes on; with a wild address, or one that lies right, both are other faults.
        for wild in [0xdead_beef_dead_beef, 0x1234_5670, 8] {
            assert_eq!(wanted(range, &fault, &at(place, wild).1), None);
        }
        code[18] = 0x11;
        assert_eq!(wanted(range, &fault, &ctx), Some(Do::Again));
        assert_eq!(wanted(range, &fault, &at(place, 0xdead_beef_dead_beef).1), None);
        // Outside the title, and for want of memory there.
        assert_eq!(wanted((base + 32, 32), &fault, &ctx), None);
        let (mut other, _) = at(place, 0);
        other.ExceptionInformation[1] = 0x1234_5678;
        assert_eq!(wanted(range, &other, &ctx), None);
    }

    /// The real thing: a function with such an instruction is called with a place on 8 bytes, the processor refuses, and the answer is there.
    #[test]
    fn a_function_of_the_titles_answers_into_any_place() {
        use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS, RemoveVectoredExceptionHandler};
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, VirtualAlloc, VirtualFree};
        static OURS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
        unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
            // SAFETY: what Windows gives while the exception is looked at.
            let (fault, ctx) = unsafe { (&*(*info).ExceptionRecord, &*(*info).ContextRecord) };
            match wanted((OURS[0].load(Relaxed), 4096), fault, ctx) {
                Some(Do::Change { at, to }) if change(at, to) => {
                    OURS[1].fetch_add(1, Relaxed);
                    -1
                }
                Some(Do::Again) => -1,
                _ => 0,
            }
        }
        // `movups xmm0, [rcx] ; movaps [rdx], xmm0 ; ret`, and the same with `movdqa`.
        const FUNCTION: [u8; 7] = [0x0f, 0x10, 0x01, 0x0f, 0x29, 0x02, 0xc3];
        const OTHER: [u8; 8] = [0x0f, 0x10, 0x01, 0x66, 0x0f, 0x7f, 0x02, 0xc3];
        // SAFETY: a page of our own with two functions as just written, called with places that are there.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
            assert!(!page.is_null());
            page.copy_from_nonoverlapping(FUNCTION.as_ptr(), FUNCTION.len());
            page.add(64).copy_from_nonoverlapping(OTHER.as_ptr(), OTHER.len());
            let mut was = 0;
            assert_ne!(VirtualProtect(page.cast(), 4096, PAGE_EXECUTE_READ, &mut was), 0);
            OURS[0].store(page as usize, Relaxed);
            let ours = AddVectoredExceptionHandler(1, Some(handler));
            #[repr(align(16))]
            struct Room([u64; 8]);
            for (n, function) in [page, page.add(64)].into_iter().enumerate() {
                let copy: extern "system" fn(*const u64, *mut u64) = std::mem::transmute(function);
                let from = [0x1111_2222_3333_4444 + n as u64, 0x5555_6666_7777_8888];
                let mut room = Room([0; 8]);
                for place in [1, 3, 4] {
                    copy(from.as_ptr(), room.0.as_mut_ptr().add(place));
                    assert_eq!(room.0[place..place + 2], from);
                }
                // Refused once, never again.
                assert_eq!(OURS[1].load(Relaxed), n + 1);
            }
            RemoveVectoredExceptionHandler(ours);
            // The page is as it was protected.
            assert_ne!(VirtualProtect(page.cast(), 4096, PAGE_EXECUTE_READ, &mut was), 0);
            assert_eq!(was, PAGE_EXECUTE_READ);
            VirtualFree(page.cast(), 0, MEM_RELEASE);
        }
    }
}
