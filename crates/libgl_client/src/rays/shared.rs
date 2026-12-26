//! The picture of the rays stays on the card: Vulkan writes it into memory
//! that is a buffer of OpenGL, too. Two of them take turns, so nobody waits
//! for the other.

use std::ptr::null;

use forger_platform::{gl::sharing::Sharing, window::sharing};

use crate::{constants::GL_NO_ERROR, gl};

/// Where textures take their points from.
pub const SOURCE: u32 = 0x88EC;

pub struct Shared {
    with: &'static Sharing,
    memory: [u32; 2],
    buffers: [u32; 2],
    marks: [*const std::ffi::c_void; 2],
}

/// Numbers of the cards of OpenGL, none if it can not share.
pub fn cards() -> Vec<[u8; 16]> {
    sharing().map(|s| s.cards(gl())).unwrap_or_default()
}

impl Shared {
    pub fn new(handles: [isize; 2], room: u64, size: usize) -> Result<Self, String> {
        let (gl, with) = (gl(), sharing().ok_or("OpenGL does not share")?);
        let fine = |what: &str| match gl.get_error() {
            GL_NO_ERROR => Ok(()),
            e => Err(format!("OpenGL does not take the {what}, error {e:#x}")),
        };
        while gl.get_error() != GL_NO_ERROR {}
        let mut made = Self { with, memory: [0; 2], buffers: [0; 2], marks: [null(); 2] };
        gl.gen_buffers(2, made.buffers.as_mut_ptr());
        for i in 0..2 {
            made.memory[i] = with.memory(handles[i], room);
        }
        fine("memory")?;
        for i in 0..2 {
            gl.bind_buffer(SOURCE, made.buffers[i]);
            with.buffer_storage_mem(SOURCE, size as isize, made.memory[i], 0);
        }
        gl.bind_buffer(SOURCE, 0);
        fine("buffer")?;
        Ok(made)
    }

    /// Before Vulkan writes into this one again.
    pub fn wait(&mut self, turn: usize) {
        self.with.wait(std::mem::replace(&mut self.marks[turn], null()));
    }

    /// Lets `work` fill textures from it, with offsets instead of pointers.
    pub fn read(&mut self, turn: usize, work: impl FnOnce()) {
        self.wait(turn);
        gl().bind_buffer(SOURCE, self.buffers[turn]);
        work();
        gl().bind_buffer(SOURCE, 0);
        self.marks[turn] = self.with.mark();
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.wait(0);
        self.wait(1);
        gl().delete_buffers(2, self.buffers.as_ptr());
        self.with.delete_memory_objects(2, self.memory.as_ptr());
    }
}
