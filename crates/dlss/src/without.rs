//! What a version without the kit of NVIDIA answers.

use ash::vk;

use crate::{Frame, Quality};

const WHY: &str = "this version is built without DLSS";

pub fn instance_extensions() -> Result<Vec<std::ffi::CString>, String> {
    Err(WHY.into())
}

/// # Safety
/// Nothing is used here.
pub unsafe fn device_extensions(_: vk::Instance, _: vk::PhysicalDevice) -> Result<Vec<std::ffi::CString>, String> {
    Err(WHY.into())
}

/// Nobody can have one.
pub enum Dlss {}

impl Dlss {
    /// # Safety
    /// Nothing is used here.
    pub unsafe fn open(_: &ash::Entry, _: &ash::Instance, _: vk::PhysicalDevice, _: &ash::Device) -> Result<Self, String> {
        Err(WHY.into())
    }

    pub fn size(&self, _: [u32; 2], _: Quality) -> Result<[u32; 2], String> {
        match *self {}
    }

    /// # Safety
    /// There is no `self`.
    pub unsafe fn make(&mut self, _: vk::CommandBuffer, _: [u32; 2], _: [u32; 2], _: Quality) -> Result<(), String> {
        match *self {}
    }

    /// # Safety
    /// There is no `self`.
    pub unsafe fn run(&self, _: vk::CommandBuffer, _: &Frame) -> Result<(), String> {
        match *self {}
    }
}
