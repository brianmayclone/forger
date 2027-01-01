//! A temporary change on exactly one output. CDS_FULLSCREEN gives the
//! original mode back to Windows on process exit, even after an abort.
use crate::display::Mode;
use windows_sys::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_FULLSCREEN, DEVMODEW, DISP_CHANGE_SUCCESSFUL, ENUM_CURRENT_SETTINGS,
};
use winit::monitor::MonitorHandle;

pub(super) struct Restore(Vec<u16>, DEVMODEW);

fn read(device: &[u16], index: u32) -> Option<DEVMODEW> {
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: device is NUL-terminated, m is a complete DEVMODEW without driver data.
    (unsafe { EnumDisplaySettingsW(device.as_ptr(), index, &mut m) } != 0).then_some(m)
}

fn set(device: &[u16], mode: &DEVMODEW) -> bool {
    // SAFETY: both records are owned here. Neither pointer escapes this call.
    unsafe {
        ChangeDisplaySettingsExW(device.as_ptr(), mode, std::ptr::null_mut(), CDS_FULLSCREEN, std::ptr::null())
            == DISP_CHANGE_SUCCESSFUL
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        if !set(&self.0, &self.1) {
            crate::say!("cannot restore display mode");
        }
    }
}

pub(super) fn change(monitor: &MonitorHandle, mode: Mode) -> Result<Option<Restore>, String> {
    let device: Vec<_> = monitor.name().ok_or("missing output")?.encode_utf16().chain([0]).collect();
    let old = read(&device, ENUM_CURRENT_SETTINGS).ok_or("missing desktop mode")?;
    let matches = |m: &DEVMODEW| [m.dmPelsWidth, m.dmPelsHeight] == mode.size && m.dmDisplayFrequency == mode.hertz;
    if matches(&old) {
        return Ok(None);
    }
    let next = (0..)
        .map_while(|i| read(&device, i))
        .filter(matches)
        .max_by_key(|m| m.dmBitsPerPel)
        .ok_or("display mode is no longer available")?;
    if !set(&device, &next) {
        return Err("display refused the requested resolution".into());
    }
    Ok(Some(Restore(device, old)))
}
