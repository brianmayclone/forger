use std::ffi::c_void;

use crate::{constants::*, gl};

/// ES has places for sixteen attributes at least. The game uses the place of
/// a missing one, which is far beyond that.
const PLACES: u32 = 16;

pub fn gen_buffers(n: i32, ids: &mut [u32]) {
    gl().gen_buffers(n.min(ids.len() as i32), ids.as_mut_ptr());
}
pub fn delete_buffers(ids: &[u32]) {
    gl().delete_buffers(ids.len() as i32, ids.as_ptr());
}
pub fn bind_buffer(target: GLenum, id: u32) {
    gl().bind_buffer(target, id);
}
pub fn buffer_data(target: GLenum, data: &[u8], usage: GLenum) {
    gl().buffer_data(target, data.len() as isize, data.as_ptr().cast(), usage);
}
pub fn buffer_data_f32(target: GLenum, data: &[f32], usage: GLenum) {
    gl().buffer_data(target, std::mem::size_of_val(data) as isize, data.as_ptr().cast(), usage);
}
pub fn enable_vertex_attrib_array(index: u32) {
    if index < PLACES {
        gl().enable_vertex_attrib_array(index);
    }
}
pub fn disable_vertex_attrib_array(index: u32) {
    if index < PLACES {
        gl().disable_vertex_attrib_array(index);
    }
}
pub fn vertex_attrib_pointer(index: u32, size: i32, kind: GLenum, normalized: bool, stride: i32, offset: usize) {
    if index < PLACES {
        gl().vertex_attrib_pointer(index, size, kind, normalized as u8, stride, offset as *const c_void);
    }
}
pub fn draw_arrays(mode: GLenum, first: i32, count: i32) {
    gl().draw_arrays(mode, first, count);
}
pub fn draw_elements(mode: GLenum, count: i32, kind: GLenum, offset: usize) {
    gl().draw_elements(mode, count, kind, offset as *const c_void);
}
