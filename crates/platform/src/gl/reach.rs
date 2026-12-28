//! OpenGL from the driver of the system.

use std::ffi::{c_char, CStr};

use super::{Gl, EXTENSIONS, NUM_EXTENSIONS};

macro_rules! functions {
    ($table:ident; $($name:ident = $symbol:tt ($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        pub struct $table {
            $($name: unsafe extern "system" fn($($type),*) $(-> $result)?,)*
        }

        impl $table {
            /// `find` looks a function up in the driver.
            ///
            /// # Safety
            /// `find` has to give functions of a current context, which has
            /// to stay current as long as they are used.
            pub unsafe fn load(find: impl Fn(&std::ffi::CStr) -> Pointer) -> Result<Self, String> {
                Ok(Self {
                    $($name: {
                        let symbol = std::ffi::CString::new($symbol).unwrap();
                        let found = find(&symbol);
                        if found.is_null() {
                            return Err(format!("the graphics driver has no {}", $symbol));
                        }
                        std::mem::transmute::<Pointer, unsafe extern "system" fn($($type),*) $(-> $result)?>(found)
                    },)*
                })
            }

            $(
                #[allow(clippy::too_many_arguments)]
                #[inline]
                pub fn $name(&self, $($arg: $type),*) $(-> $result)? {
                    // SAFETY: loaded from the current context, see `load`.
                    unsafe { (self.$name)($($arg),*) }
                }
            )*
        }
    };
}

impl Gl {
    pub fn text(&self, key: u32) -> String {
        owned(self.get_string(key))
    }

    pub fn has_extension(&self, name: &str) -> bool {
        (0..self.number(NUM_EXTENSIONS) as u32).any(|i| owned(self.get_stringi(EXTENSIONS, i)) == name)
    }
}

fn owned(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the driver gives texts that end with a zero.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}
