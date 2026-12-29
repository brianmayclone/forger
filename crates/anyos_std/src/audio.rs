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

/// Keep supplying the device while a frame is being drawn. Only the producer
/// and gameplay share this lock. The system audio callback has its own queue.
#[cfg(not(target_family = "wasm"))]
pub struct Playback<T> {
    state: std::sync::Arc<std::sync::Mutex<T>>,
    running: bool,
}

#[cfg(not(target_family = "wasm"))]
impl<T: Send + 'static> Playback<T> {
    pub fn new(state: T, mut supply: impl FnMut(&mut T, usize) + Send + 'static) -> Self {
        let state = std::sync::Arc::new(std::sync::Mutex::new(state));
        let weak = std::sync::Arc::downgrade(&state);
        let running = audio_is_available() && std::thread::Builder::new()
            .name("forger-mixer".into())
            .spawn(move || {
                while let Some(shared) = weak.upgrade() {
                    supply(&mut *shared.lock().unwrap(), audio::ahead());
                    drop(shared);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }).is_ok();
        Self { state, running }
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn borrow_mut(&self) -> std::sync::MutexGuard<'_, T> {
        self.state.lock().unwrap()
    }
}
