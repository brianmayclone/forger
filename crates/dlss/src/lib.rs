//! The way to NVIDIA DLSS. It makes a large picture out of a small one and
//! the pictures before it. Only in versions for Windows that were built with
//! the kit of NVIDIA, and only on cards that can do it. In all other cases
//! `Dlss::open` says why.

use ash::vk;

/// How much smaller the game draws. The numbers are those of the kit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Quality {
    Fast = 0,
    Balanced = 1,
    Fine = 2,
    /// Not smaller, only smoother edges.
    Full = 5,
}

/// A picture on the card, readable or for the result writable by a shader.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Picture {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub width: u32,
    pub height: u32,
    pub aspect: vk::ImageAspectFlags,
}

pub struct Frame {
    pub color: Picture,
    pub depth: Picture,
    /// Where each point was in the last picture, in points of the small one.
    pub movement: Picture,
    /// 1 for what moves by itself, the old pictures say little about it.
    pub alive: Picture,
    pub result: Picture,
    /// How far aside this picture was taken, in points of the small one.
    pub aside: [f32; 2],
    /// Nothing before it counts.
    pub fresh: bool,
    pub milliseconds: f32,
}

/// Movement has the small size, and depth is 1 at the eye and 0 far away.
pub const FLAGS: i32 = 2 | 8;

/// Whether this version was built with the kit.
pub const BUILT_IN: bool = cfg!(ngx);

#[cfg(ngx)]
mod kit;
#[cfg(ngx)]
pub use kit::{device_extensions, instance_extensions, Dlss};

#[cfg(not(ngx))]
mod without;
#[cfg(not(ngx))]
pub use without::{device_extensions, instance_extensions, Dlss};
