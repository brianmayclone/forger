//! OpenGL from the page, which has it from WebGL 2.

use super::Gl;

/// In a browser `web/gl.js` has these functions.
macro_rules! functions {
    ($table:ident; $($name:ident = $symbol:tt ($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        pub struct $table;

        impl $table {
            $(
                #[allow(clippy::too_many_arguments)]
                #[inline]
                pub fn $name(&self, $($arg: $type),*) $(-> $result)? {
                    #[link(wasm_import_module = "gl")]
                    extern "C" {
                        #[link_name = $symbol]
                        fn call($($arg: $type),*) $(-> $result)?;
                    }
                    // SAFETY: pointers are read and written as OpenGL does it.
                    unsafe { call($($arg),*) }
                }
            )*
        }
    };
}

impl Gl {
    pub fn text(&self, key: u32) -> String {
        #[link(wasm_import_module = "gl")]
        extern "C" {
            fn text(key: u32, out: *mut u8, room: usize) -> usize;
        }
        let mut out = vec![0; 256];
        // SAFETY: writes no more than there is room.
        let len = unsafe { text(key, out.as_mut_ptr(), out.len()) };
        out.truncate(len);
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Browsers name them without the prefix.
    pub fn has_extension(&self, name: &str) -> bool {
        #[link(wasm_import_module = "gl")]
        extern "C" {
            fn has_extension(name: *const u8, len: usize) -> u32;
        }
        // SAFETY: only reads the name.
        unsafe { has_extension(name.as_ptr(), name.len()) != 0 }
    }
}
