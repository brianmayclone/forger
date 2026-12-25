//! The physics library of anyOS with the functions of its client.
#![allow(static_mut_refs, clippy::all)]

extern crate alloc;

#[path = "../../../anyos/libs/libphysics/src/aabb.rs"]
#[allow(dead_code)]
mod aabb;
#[path = "../../../anyos/libs/libphysics/src/body.rs"]
#[allow(dead_code)]
mod body;
#[allow(dead_code)]
mod engine {
    include!(concat!(env!("OUT_DIR"), "/engine.rs"));
}

use engine::*;

pub type WorldQueryFn = extern "C" fn(i32, i32, i32) -> bool;

pub fn init() -> bool {
    true
}

pub fn physics_init(query: WorldQueryFn) {
    engine::physics_init(query);
}

pub fn create_player(x: f32, y: f32, z: f32, width: f32, height: f32) -> u32 {
    physics_create_player(x, y, z, width, height)
}

pub fn set_velocity(id: u32, vx: f32, vy: f32, vz: f32) {
    physics_set_velocity(id, vx, vy, vz);
}

fn three(read: impl FnOnce([*mut f32; 3])) -> (f32, f32, f32) {
    let mut v = [0.0f32; 3];
    let [x, y, z] = &mut v;
    read([x, y, z]);
    (v[0], v[1], v[2])
}

pub fn get_position(id: u32) -> (f32, f32, f32) {
    three(|[x, y, z]| physics_get_position(id, x, y, z))
}

pub fn get_velocity(id: u32) -> (f32, f32, f32) {
    three(|[x, y, z]| physics_get_velocity(id, x, y, z))
}

pub fn is_on_ground(id: u32) -> bool {
    physics_is_on_ground(id)
}

pub fn set_flying(id: u32, flying: bool) {
    physics_set_flying(id, flying);
}

pub fn is_flying(id: u32) -> bool {
    physics_is_flying(id)
}

pub fn set_gravity(g: f32) {
    physics_set_gravity(g);
}

pub fn step(dt: f32) {
    physics_step(dt);
}
