//! Sound: a ring of 48 kHz stereo in shared memory. The page has a player in
//! the sound thread of the browser that empties it, see `web/sound.js`.

use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::OnceLock;

/// Two thirds of a second, a power of two so the counters may run over.
const ROOM: usize = 32_768;
/// Half a second, more is refused.
const MOST: usize = 24_000;

type Frame = [i16; 2];

#[repr(C)]
struct Ring {
    /// Frames that were put in, and that were taken out by the page.
    written: AtomicU32,
    played: AtomicU32,
    frames: [AtomicU32; ROOM],
}

static RING: Ring = Ring { written: AtomicU32::new(0), played: AtomicU32::new(0), frames: [const { AtomicU32::new(0) }; ROOM] };

#[link(wasm_import_module = "forger")]
extern "C" {
    fn sound(ring: *const Ring, room: usize) -> u32;
}

/// The first call gives the ring to the page.
pub fn available() -> bool {
    static OPEN: OnceLock<bool> = OnceLock::new();
    // SAFETY: the ring is there for as long as the memory.
    *OPEN.get_or_init(|| unsafe { sound(&RING, ROOM) != 0 })
}

/// Frames that are not played yet.
pub fn pending() -> usize {
    RING.written.load(Relaxed).wrapping_sub(RING.played.load(Acquire)) as usize
}

/// Takes what there is room for and tells how many frames that were.
pub fn write(frames: impl Iterator<Item = Frame>) -> usize {
    let begin = RING.written.load(Relaxed);
    let mut at = begin;
    for [left, right] in frames.take(MOST.saturating_sub(pending())) {
        RING.frames[at as usize % ROOM].store(left as u16 as u32 | (right as u16 as u32) << 16, Relaxed);
        at = at.wrapping_add(1);
    }
    RING.written.store(at, Release);
    at.wrapping_sub(begin) as usize
}
