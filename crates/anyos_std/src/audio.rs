//! 48 kHz, 16 bit, two channels.

use forger_platform::audio;

pub fn audio_is_available() -> bool {
    audio::available()
}

pub fn audio_pending_frames() -> u32 {
    audio::pending() as u32
}

/// Gives the bytes back that were taken.
pub fn audio_write(pcm: &[u8]) -> u32 {
    let frames = pcm.chunks_exact(4).map(|f| [i16::from_ne_bytes([f[0], f[1]]), i16::from_ne_bytes([f[2], f[3]])]);
    audio::write(frames) as u32 * 4
}
