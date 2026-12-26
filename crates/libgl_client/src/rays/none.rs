//! Browsers follow no rays and make no pictures larger.

#[derive(Clone, Copy, Default)]
pub struct RayView {
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub ahead: [f32; 3],
    pub tan: f32,
    pub aspect: f32,
    pub sun: [f32; 3],
    pub sunlight: [f32; 3],
    pub sky: [f32; 3],
    pub bounce: [f32; 3],
    pub meadow: [f32; 4],
    pub foliage: [f32; 4],
    pub ground: [f32; 2],
    pub lamps: [[f32; 4]; 8],
    pub glows: [[[f32; 4]; 2]; 4],
}

pub fn rays_available() -> bool {
    false
}
pub fn rays_mesh(_id: u32, _vertices: &[f32], _glass: bool) {}
pub fn rays_mesh_from_buffer(_buffer: u32, _id: u32, _first: u32, _count: u32, _glass: bool) {}
pub fn rays_mesh_gone(_id: u32) {}
pub fn rays_colours(_colours: &[[u8; 4]]) {}
pub fn rays_picture(_view: &RayView, _width: u32, _height: u32) -> Option<([u32; 2], f32)> {
    None
}

pub struct Small {
    pub color: u32,
    pub about: u32,
    pub size: [u32; 2],
    pub large: [u32; 2],
    pub quality: u8,
    pub aside: [f32; 2],
    pub fresh: bool,
    pub milliseconds: f32,
}

pub struct Maker {
    pub short: &'static str,
    pub about: &'static [&'static str],
}

pub fn enlarge_maker() -> Option<Maker> {
    None
}
pub fn enlarge_size(_large: [u32; 2], _quality: u8) -> Option<[u32; 2]> {
    None
}
pub fn enlarge(_small: &Small) -> Option<u32> {
    None
}
