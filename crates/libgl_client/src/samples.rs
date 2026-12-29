//! A picture with several samples for each point. OpenGL ES 2.0 has none, so
//! the game only asks for it in the versions for other systems.

use crate::{gl, GL_COLOR_ATTACHMENT0, GL_DEPTH_ATTACHMENT, GL_FRAMEBUFFER, GL_FRAMEBUFFER_COMPLETE, GL_RGBA16F};
use forger_platform::gl as raw;

const RENDERBUFFER: u32 = 0x8D41;
const DEPTH_COMPONENT24: u32 = 0x81A6;
const DEPTH_BUFFER_BIT: u32 = 0x100;
const NEAREST: u32 = 0x2600;
const MAX_SAMPLES: u32 = 0x8D57;
/// More of them cost much and show little.
const MOST: u32 = 8;

/// A framebuffer with its colour and its depth.
pub struct Samples {
    pub framebuffer: u32,
    buffers: [u32; 2],
    size: [i32; 2],
}

impl Samples {
    /// `None` if the card has no memory for it or cannot draw into it.
    pub fn new(width: u32, height: u32, count: u32) -> Option<Self> {
        let gl = gl();
        let mut new = Self { framebuffer: 0, buffers: [0; 2], size: [width as i32, height as i32] };
        while gl.get_error() != 0 {}
        gl.gen_framebuffers(1, &mut new.framebuffer);
        gl.gen_renderbuffers(2, new.buffers.as_mut_ptr());
        gl.bind_framebuffer(GL_FRAMEBUFFER, new.framebuffer);
        for (id, format, place) in [(new.buffers[0], GL_RGBA16F as u32, GL_COLOR_ATTACHMENT0), (new.buffers[1], DEPTH_COMPONENT24, GL_DEPTH_ATTACHMENT)] {
            gl.bind_renderbuffer(RENDERBUFFER, id);
            gl.renderbuffer_storage_multisample(RENDERBUFFER, count as i32, format, width as i32, height as i32);
            gl.framebuffer_renderbuffer(GL_FRAMEBUFFER, place, RENDERBUFFER, id);
        }
        gl.bind_renderbuffer(RENDERBUFFER, 0);
        let works = gl.check_framebuffer_status(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE && gl.get_error() == 0;
        crate::bind_framebuffer(GL_FRAMEBUFFER, 0);
        if !works {
            new.release();
        }
        works.then_some(new)
    }

    /// Mix the samples of each point into another framebuffer of this size,
    /// whose depth has the same format.
    pub fn resolve(&self, into: u32, depth: bool) {
        let (gl, [w, h]) = (gl(), self.size);
        gl.bind_framebuffer(raw::READ_FRAMEBUFFER, self.framebuffer);
        gl.bind_framebuffer(raw::DRAW_FRAMEBUFFER, into);
        // Depth would be mixed into places that do not exist.
        gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, raw::COLOR_BUFFER_BIT, NEAREST);
        if depth {
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, DEPTH_BUFFER_BIT, NEAREST);
        }
        crate::bind_framebuffer(GL_FRAMEBUFFER, into);
    }

    pub fn release(&self) {
        gl().delete_framebuffers(1, &self.framebuffer);
        gl().delete_renderbuffers(2, self.buffers.as_ptr());
    }
}

/// How many samples of a point the card has at most, 1 if it cannot do it.
pub fn samples_most() -> u32 {
    use std::sync::OnceLock;
    static MOST_HERE: OnceLock<u32> = OnceLock::new();
    *MOST_HERE.get_or_init(|| {
        let told = (gl().number(MAX_SAMPLES).max(1) as u32).min(MOST);
        [8, 4, 2].into_iter().filter(|n| *n <= told).find(|n| Samples::new(16, 16, *n).map(|s| s.release()).is_some()).unwrap_or(1)
    })
}
