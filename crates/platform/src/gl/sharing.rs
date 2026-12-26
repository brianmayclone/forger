//! Memory of another program interface, such as Vulkan, as a buffer of
//! OpenGL. Not every driver has it, so nothing may depend on it.

use super::Pointer;
use std::ffi::CStr;
#[cfg(windows)]
use std::ffi::c_void;

functions! { Sharing;
    buffer_storage_mem = "glBufferStorageMemEXT"(target: u32, size: isize, memory: u32, offset: u64);
    client_wait_sync = "glClientWaitSync"(sync: Pointer, flags: u32, nanoseconds: u64) -> u32;
    create_memory_objects = "glCreateMemoryObjectsEXT"(n: i32, ids: *mut u32);
    delete_memory_objects = "glDeleteMemoryObjectsEXT"(n: i32, ids: *const u32);
    delete_sync = "glDeleteSync"(sync: Pointer);
    fence_sync = "glFenceSync"(condition: u32, flags: u32) -> Pointer;
    get_unsigned_bytei_v = "glGetUnsignedBytei_vEXT"(key: u32, index: u32, out: *mut u8);
    import = IMPORT(memory: u32, size: u64, kind: u32, handle: Handle);
}

#[cfg(windows)]
const IMPORT: &str = "glImportMemoryWin32HandleEXT";
#[cfg(windows)]
type Handle = *mut c_void;
#[cfg(windows)]
const NEEDED: &str = "GL_EXT_memory_object_win32";
#[cfg(windows)]
const OPAQUE: u32 = 0x9587;

#[cfg(not(windows))]
const IMPORT: &str = "glImportMemoryFdEXT";
#[cfg(not(windows))]
type Handle = i32;
#[cfg(not(windows))]
const NEEDED: &str = "GL_EXT_memory_object_fd";
#[cfg(not(windows))]
const OPAQUE: u32 = 0x9586;

const DEVICE_UUID: u32 = 0x9597;
const NUM_DEVICE_UUIDS: u32 = 0x9596;
const GPU_COMMANDS_COMPLETE: u32 = 0x9117;
const FLUSH_COMMANDS: u32 = 1;

impl Sharing {
    /// # Safety
    /// The same as for `Gl::load`.
    pub unsafe fn find(gl: &super::Gl, find: impl Fn(&CStr) -> Pointer) -> Option<Self> {
        (gl.has_extension("GL_EXT_memory_object") && gl.has_extension(NEEDED)).then(|| Self::load(find).ok()).flatten()
    }

    /// Numbers of the cards that OpenGL draws with.
    pub fn cards(&self, gl: &super::Gl) -> Vec<[u8; 16]> {
        (0..gl.number(NUM_DEVICE_UUIDS).clamp(0, 16) as u32)
            .map(|i| {
                let mut one = [0; 16];
                self.get_unsigned_bytei_v(DEVICE_UUID, i, one.as_mut_ptr());
                one
            })
            .collect()
    }

    /// Takes the handle over in any case.
    pub fn memory(&self, handle: isize, size: u64) -> u32 {
        let mut memory = 0;
        self.create_memory_objects(1, &mut memory);
        self.import(memory, size, OPAQUE, handle as Handle);
        // On Linux OpenGL owns the handle from now on, on Windows it does not.
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(handle: *mut c_void) -> i32;
            }
            // SAFETY: made for this call only, nobody else knows it.
            unsafe { CloseHandle(handle as Handle) };
        }
        memory
    }

    /// Marks this place in the work of the card.
    pub fn mark(&self) -> Pointer {
        self.fence_sync(GPU_COMMANDS_COMPLETE, 0)
    }

    /// Waits until the card has come to the mark, which is gone then.
    pub fn wait(&self, mark: Pointer) {
        if !mark.is_null() {
            self.client_wait_sync(mark, FLUSH_COMMANDS, 1_000_000_000);
            self.delete_sync(mark);
        }
    }
}
