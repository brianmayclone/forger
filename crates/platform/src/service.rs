//! The server as a service of Windows. It has an account of its own, and its
//! files are in a folder that only this account and administrators open, see
//! `packaging/server/install-service.cmd`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{ERROR_CALL_NOT_IMPLEMENTED, NO_ERROR};
use windows_sys::Win32::System::Services::*;

/// Ends in a zero, as Windows wants it.
const NAME: [u16; 13] = {
    let (text, mut wide, mut i) = (b"ForgerServer", [0; 13], 0);
    while i < text.len() {
        wide[i] = text[i] as u16;
        i += 1;
    }
    wide
};

static HANDLE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static WORK: OnceLock<fn() -> bool> = OnceLock::new();

/// Runs `work` as the service and comes back when it has ended. False if
/// Windows has not started this program as a service.
pub fn run(work: fn() -> bool) -> bool {
    let _ = WORK.set(work);
    let mut name = NAME;
    let table = [
        SERVICE_TABLE_ENTRYW { lpServiceName: name.as_mut_ptr(), lpServiceProc: Some(main) },
        SERVICE_TABLE_ENTRYW { lpServiceName: std::ptr::null_mut(), lpServiceProc: None },
    ];
    // SAFETY: the table ends with an empty entry and outlives the call.
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) != 0 }
}

unsafe extern "system" fn main(_count: u32, _arguments: *mut *mut u16) {
    // SAFETY: the name ends with a zero, and `heard` needs no context.
    let handle = unsafe { RegisterServiceCtrlHandlerExW(NAME.as_ptr(), Some(heard), std::ptr::null()) };
    if handle.is_null() {
        return;
    }
    HANDLE.store(handle, Ordering::Release);
    tell(SERVICE_RUNNING, 0);
    let good = WORK.get().is_some_and(|work| work());
    // Windows may end the program right after this.
    crate::log::flush();
    tell(SERVICE_STOPPED, if good { 0 } else { 1 });
}

unsafe extern "system" fn heard(control: u32, _kind: u32, _data: *mut c_void, _context: *mut c_void) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            tell(SERVICE_STOP_PENDING, 0);
            crate::stop::wish();
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

fn tell(state: u32, code: u32) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 },
        dwWin32ExitCode: code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        // Saving a large world takes a moment.
        dwWaitHint: if state == SERVICE_STOP_PENDING { 20_000 } else { 0 },
    };
    // SAFETY: the handle is the one Windows gave, it needs no closing.
    unsafe { SetServiceStatus(HANDLE.load(Ordering::Acquire), &status) };
}
