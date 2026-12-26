//! Speaks to ngx.c.

use std::ffi::{c_char, c_void, CString};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use ash::vk::{self, Handle};

use crate::{Frame, Picture, Quality, FLAGS};

type Wide = *const u16;

extern "C" {
    fn forger_ngx_extensions(instance: *mut c_void, card: *mut c_void, data: Wide, folder: Wide, out: *mut c_char, room: usize) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn forger_ngx_open(instance: *mut c_void, card: *mut c_void, device: *mut c_void, of_instance: *const c_void, of_device: *const c_void, data: Wide, folder: Wide, outdated: *mut i32) -> i32;
    fn forger_ngx_size(width: u32, height: u32, quality: i32, w: *mut u32, h: *mut u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn forger_ngx_make(device: *mut c_void, commands: *mut c_void, w: u32, h: u32, width: u32, height: u32, quality: i32, flags: i32) -> i32;
    fn forger_ngx_run(commands: *mut c_void, pictures: *const Picture, aside: *const f32, fresh: i32, milliseconds: f32) -> i32;
    fn forger_ngx_close(device: *mut c_void);
}

/// Every failure starts with these bits.
fn check(what: &str, result: i32) -> Result<(), String> {
    match result as u32 {
        r if r & 0xFFF0_0000 != 0xBAD0_0000 => Ok(()),
        0xBAD0_0001 => Err("this graphics card has no DLSS".into()),
        r => Err(format!("DLSS, {what}: {r:#x}")),
    }
}

fn wide(path: &std::path::Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Where the kit may write, and where nvngx_dlss.dll lies: beside the game.
fn folders() -> Result<[Vec<u16>; 2], String> {
    let game = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).ok_or("the game does not know its folder")?;
    if !game.join("nvngx_dlss.dll").exists() {
        return Err("nvngx_dlss.dll is missing".into());
    }
    let data = std::env::temp_dir().join("Forger");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    Ok([wide(&data), wide(&game)])
}

fn extensions(instance: *mut c_void, card: *mut c_void) -> Result<Vec<CString>, String> {
    let [data, game] = folders()?;
    let mut text = vec![0u8; 16 * 1024];
    // SAFETY: both texts end with 0 and `text` is as large as it says.
    check("extensions", unsafe { forger_ngx_extensions(instance, card, data.as_ptr(), game.as_ptr(), text.as_mut_ptr().cast(), text.len()) })?;
    let end = text.iter().position(|b| *b == 0).unwrap_or(0);
    Ok(text[..end].split(|b| *b == b'\n').filter(|n| !n.is_empty()).filter_map(|n| CString::new(n).ok()).collect())
}

/// What Vulkan has to be started with.
pub fn instance_extensions() -> Result<Vec<CString>, String> {
    extensions(std::ptr::null_mut(), std::ptr::null_mut())
}

/// What the card has to be started with.
///
/// # Safety
/// `card` belongs to `instance`, and both live.
pub unsafe fn device_extensions(instance: vk::Instance, card: vk::PhysicalDevice) -> Result<Vec<CString>, String> {
    extensions(instance.as_raw() as _, card.as_raw() as _)
}

/// There is only one at a time. It goes before the device does.
pub struct Dlss {
    device: vk::Device,
}

impl Dlss {
    /// # Safety
    /// All belong together, were started with the extensions above, and the
    /// device outlives what this returns.
    pub unsafe fn open(entry: &ash::Entry, instance: &ash::Instance, card: vk::PhysicalDevice, device: &ash::Device) -> Result<Self, String> {
        let [data, game] = folders()?;
        let mut outdated = 0;
        let r = forger_ngx_open(
            instance.handle().as_raw() as _,
            card.as_raw() as _,
            device.handle().as_raw() as _,
            entry.static_fn().get_instance_proc_addr as *const c_void,
            instance.fp_v1_0().get_device_proc_addr as *const c_void,
            data.as_ptr(),
            game.as_ptr(),
            &mut outdated,
        );
        check("start", r).map_err(|e| if outdated != 0 { "DLSS needs a newer driver".into() } else { e })?;
        Ok(Self { device: device.handle() })
    }

    /// How large the game draws for a picture of this size.
    pub fn size(&self, [width, height]: [u32; 2], quality: Quality) -> Result<[u32; 2], String> {
        let mut small = [0; 2];
        let [w, h] = &mut small;
        // SAFETY: only while it is open.
        check("size", unsafe { forger_ngx_size(width, height, quality as i32, w, h) })?;
        if small.contains(&0) { Err("DLSS does not offer this quality".into()) } else { Ok(small) }
    }

    /// Prepares for pictures of these sizes.
    ///
    /// # Safety
    /// The card is idle, and `commands` are being recorded and then run
    /// before those of `run`.
    pub unsafe fn make(&mut self, commands: vk::CommandBuffer, small: [u32; 2], large: [u32; 2], quality: Quality) -> Result<(), String> {
        check("preparing", forger_ngx_make(self.device.as_raw() as _, commands.as_raw() as _, small[0], small[1], large[0], large[1], quality as i32, FLAGS))
    }

    /// # Safety
    /// `commands` are being recorded. The pictures live until they have run,
    /// have the sizes of `make`, and can be read or written by shaders.
    pub unsafe fn run(&self, commands: vk::CommandBuffer, f: &Frame) -> Result<(), String> {
        let pictures = [f.color, f.depth, f.movement, f.alive, f.result];
        check("picture", forger_ngx_run(commands.as_raw() as _, pictures.as_ptr(), f.aside.as_ptr(), f.fresh as i32, f.milliseconds))
    }
}

impl Drop for Dlss {
    fn drop(&mut self) {
        // SAFETY: the device lives longer.
        unsafe { forger_ngx_close(self.device.as_raw() as _) }
    }
}
