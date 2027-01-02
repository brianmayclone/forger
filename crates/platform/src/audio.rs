//! Sound: a queue of 48 kHz stereo that the device empties.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const RATE: u32 = 48_000;
/// Allow one second of audio during slow frames.
const ROOM: usize = RATE as usize;

type Frame = [i16; 2];

// Some devices ask for two buffers in quick succession. Keep a third
// ready for the producer to catch up, with a 100 ms floor on small periods.
static AHEAD: AtomicUsize = AtomicUsize::new(4800);

fn reserve(frames: usize, rate: u32) -> usize {
    (frames * 3 * RATE as usize).div_ceil(rate as usize).clamp(4800, ROOM)
}

pub fn ahead() -> usize {
    AHEAD.load(Ordering::Relaxed)
}

static QUEUE: Mutex<VecDeque<Frame>> = Mutex::new(VecDeque::new());

/// Whether there is a device. The first call opens it.
pub fn available() -> bool {
    static OPEN: OnceLock<bool> = OnceLock::new();
    *OPEN.get_or_init(|| {
        let (tell, hear) = std::sync::mpsc::channel();
        // A stream has to stay in the thread that opened it.
        let thread = std::thread::Builder::new().name("forger-sound".into()).spawn(move || match open() {
            Ok(stream) => {
                let _ = tell.send(true);
                keep(stream)
            }
            Err(why) => {
                crate::say!("no sound: {why}");
                let _ = tell.send(false);
            }
        });
        thread.is_ok() && hear.recv_timeout(Duration::from_secs(3)).unwrap_or(false)
    })
}

#[cfg(not(target_os = "android"))]
fn keep(_stream: cpal::Stream) -> ! {
    loop {
        std::thread::park();
    }
}

/// What the thread of the sound shall do: rest, go on, or open the device
/// again, as Android closes it when headphones come or go.
#[cfg(target_os = "android")]
static WISH: (Mutex<[bool; 2]>, std::sync::Condvar) = (Mutex::new([false; 2]), std::sync::Condvar::new());

#[cfg(target_os = "android")]
fn wish(change: impl FnOnce(&mut [bool; 2])) {
    change(&mut WISH.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    WISH.1.notify_all();
}

/// Out of sight nothing plays.
#[cfg(target_os = "android")]
pub fn rest(on: bool) {
    wish(|w| w[0] = on);
}

#[cfg(target_os = "android")]
fn keep(stream: cpal::Stream) -> ! {
    let (mut stream, mut rests) = (Some(stream), false);
    let mut wish = WISH.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    loop {
        let (rest, again) = (wish[0], std::mem::take(&mut wish[1]));
        if again || rest != rests || stream.is_none() && !rest {
            drop(wish);
            rests = rest;
            // A stream that has rested may belong to a device that is gone.
            stream = None;
            if !rest {
                stream = open().map_err(|why| crate::say!("no sound: {why}")).ok();
            }
            wish = WISH.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if *wish != [rest, false] {
                continue;
            }
        }
        let wait = Duration::from_secs(if stream.is_none() && !rests { 2 } else { 3600 });
        wish = WISH.1.wait_timeout(wish, wait).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    }
}

/// Frames that are not played yet.
pub fn pending() -> usize {
    QUEUE.lock().map_or(0, |q| q.len())
}

/// Takes what there is room for and tells how many frames that were.
pub fn write(frames: impl Iterator<Item = Frame>) -> usize {
    let Ok(mut queue) = QUEUE.lock() else { return 0 };
    let before = queue.len();
    let room = ROOM.saturating_sub(before);
    queue.extend(frames.take(room));
    queue.len() - before
}

fn open() -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no device")?;
    let usual = device.default_output_config().map_err(|e| e.to_string())?;
    let config = usual.config();
    crate::say!("sound at {} Hz with {} channels", config.sample_rate.0, config.channels);
    let stream = match usual.sample_format() {
        cpal::SampleFormat::I16 => play::<i16>(&device, &config),
        cpal::SampleFormat::I32 => play::<i32>(&device, &config),
        cpal::SampleFormat::U8 => play::<u8>(&device, &config),
        _ => play::<f32>(&device, &config),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn play<S: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device, config: &cpal::StreamConfig,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    let mut resampler = Resampler::new(rate);
    let fill = move |out: &mut [S], _: &cpal::OutputCallbackInfo| {
        AHEAD.fetch_max(reserve(out.len() / channels, rate), Ordering::Relaxed);
        let mut queue = QUEUE.lock().ok();
        for place in out.chunks_exact_mut(channels) {
            let [left, right] = resampler.next(|| queue.as_mut().and_then(|q| q.pop_front()).unwrap_or_default());
            for (i, out) in place.iter_mut().enumerate() {
                *out = S::from_sample(match (channels, i) {
                    (1, _) => (left + right) * 0.5,
                    (_, 0) => left,
                    (_, 1) => right,
                    _ => 0.0,
                });
            }
        }
    };
    device.build_output_stream(config, fill, |e| {
        crate::say!("sound: {e}");
        #[cfg(target_os = "android")]
        wish(|w| w[1] = true);
    }, None)
}

/// Straight lines between the frames, for devices with another rate.
struct Resampler {
    step: f64,
    at: f64,
    frames: [[f32; 2]; 2],
}

impl Resampler {
    fn new(rate: u32) -> Self {
        Self { step: RATE as f64 / rate as f64, at: 1.0, frames: [[0.0; 2]; 2] }
    }

    fn next(&mut self, mut take: impl FnMut() -> Frame) -> [f32; 2] {
        while self.at >= 1.0 {
            self.at -= 1.0;
            self.frames = [self.frames[1], take().map(|v| v as f32 / 32768.0)];
        }
        let k = self.at as f32;
        self.at += self.step;
        [0, 1].map(|i| self.frames[0][i] + (self.frames[1][i] - self.frames[0][i]) * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_periods_are_measured_at_the_mixer_rate() {
        assert_eq!(reserve(512, 48_000), 4800);
        assert_eq!(reserve(4410, 44_100), 14400);
        assert_eq!(reserve(9600, 96_000), 14400);
        assert_eq!(reserve(48_000, 48_000), ROOM);
    }

    #[test]
    fn same_rate_changes_nothing() {
        let mut from = (1..=100).map(|i| [i * 100, -i * 100]);
        let mut r = Resampler::new(RATE);
        let out: Vec<f32> = (0..99).map(|_| r.next(|| from.next().unwrap_or_default())[0] * 32768.0).collect();
        assert_eq!(out[1..5], [100.0, 200.0, 300.0, 400.0]);
    }

    #[test]
    fn other_rates_take_the_right_amount() {
        for rate in [44_100, 96_000] {
            let mut taken = 0;
            let mut r = Resampler::new(rate);
            (0..rate).for_each(|_| {
                r.next(|| {
                    taken += 1;
                    [0; 2]
                });
            });
            assert!((RATE - 2..=RATE + 2).contains(&taken), "{rate}: {taken}");
        }
    }
}
