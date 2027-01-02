//! The way to the activity and back. `packaging/android/java` has the other
//! side: `Native` lists what it calls here, `Game` has what is called there.

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jfloat, jint, jlong};
use jni::{JNIEnv, JavaVM};

use super::window;

struct Activity {
    vm: JavaVM,
    game: GlobalRef,
}

static ACTIVITY: OnceLock<Activity> = OnceLock::new();

/// Calls something of the activity. An exception there is reported and ends
/// the call, never the game.
fn call<T>(what: &str, work: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let activity = ACTIVITY.get()?;
    let mut env = activity.vm.attach_current_thread().ok()?;
    let done = env.with_local_frame(16, |env| work(env, activity.game.as_obj()));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    done.map_err(|why: jni::errors::Error| crate::say!("{what}: {why}")).ok()
}

/// What is on the picture now, see `touch/situation.rs` of the game.
pub fn situation(state: u32, fields: &[i32], point: f32) {
    call("situation", |env, game| {
        let array = env.new_int_array(fields.len() as i32)?;
        env.set_int_array_region(&array, 0, fields)?;
        env.call_method(game, "situation", "(I[IF)V", &[JValue::Int(state as i32), JValue::Object(&array), JValue::Float(point)])?;
        Ok(())
    });
}

pub fn capture(on: bool) {
    call("capture", |env, game| env.call_method(game, "capture", "(Z)V", &[JValue::Bool(on as u8)]).map(|_| ()));
}

/// The game is over. With a reason it says so first.
pub fn leave(why: &str) {
    call("leave", |env, game| {
        let why = env.new_string(why)?;
        env.call_method(game, "leave", "(Ljava/lang/String;)V", &[JValue::Object(&why)]).map(|_| ())
    });
}

/// Ends the process and starts the game again.
pub fn again() {
    call("again", |env, game| env.call_method(game, "again", "()V", &[]).map(|_| ()));
}

pub fn copy(text: &str) {
    call("copy", |env, game| {
        let text = env.new_string(text)?;
        env.call_method(game, "copy", "(Ljava/lang/String;)V", &[JValue::Object(&text)]).map(|_| ())
    });
}

fn string(env: &mut JNIEnv, object: JObject) -> jni::errors::Result<String> {
    if object.is_null() {
        return Ok(String::new());
    }
    let text = JString::from(object);
    let text = env.get_string(&text)?;
    Ok(text.into())
}

pub fn paste() -> String {
    call("paste", |env, game| {
        let text = env.call_method(game, "paste", "()Ljava/lang/String;", &[])?.l()?;
        string(env, text)
    })
    .unwrap_or_default()
}

/// Where an address leads to, empty if nowhere.
pub fn redirect(url: &str) -> Option<String> {
    call("redirect", |env, game| {
        let url = env.new_string(url)?;
        let to = env.call_method(game, "redirect", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&url)])?.l()?;
        string(env, to)
    })
}

/// Loads an address to a file and gives its size. Below zero: -1 the network,
/// -2 the storage, -3 more than `most`, -5 it waits for Wi-Fi, -404 there is no such file.
pub fn fetch(url: &str, file: &str, most: u64) -> i64 {
    call("fetch", |env, game| {
        let (url, file) = (env.new_string(url)?, env.new_string(file)?);
        let most = JValue::Long(most as jlong);
        env.call_method(game, "fetch", "(Ljava/lang/String;Ljava/lang/String;J)J", &[JValue::Object(&url), JValue::Object(&file), most])?.j()
    })
    .unwrap_or(-1)
}

/// Returns when this package may be loaded: in Wi-Fi at once,
/// otherwise when the player agrees.
pub fn wait_for_network(version: &str, url: &str) {
    call("await", |env, game| {
        let (version, url) = (env.new_string(version)?, env.new_string(url)?);
        env.call_method(game, "await", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&version), JValue::Object(&url)]).map(|_| ())
    });
}

/// Asks on the first page whether the package shall be installed now or later.
pub fn offer(version: &str, file: &str) {
    call("offer", |env, game| {
        let (version, file) = (env.new_string(version)?, env.new_string(file)?);
        env.call_method(game, "offer", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&version), JValue::Object(&file)]).map(|_| ())
    });
}

/// Android asks the player whether this package may be installed.
pub fn install(file: &str) -> bool {
    call("install", |env, game| {
        let file = env.new_string(file)?;
        env.call_method(game, "install", "(Ljava/lang/String;)Z", &[JValue::Object(&file)])?.z()
    })
    .unwrap_or(false)
}

/// What came of `install`, and how far `fetch` is.
pub static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static LOADED: [std::sync::atomic::AtomicI64; 2] = [const { std::sync::atomic::AtomicI64::new(0) }; 2];

extern "C" {
    /// The start of the game, from `anyos_std::entry`. Not `main`: the program
    /// that starts every Android app has one, too.
    fn forger_main(count: i32, args: *const *const u8) -> i32;
}

macro_rules! native {
    ($($name:ident = $symbol:ident ($env:ident $(, $arg:ident: $type:ty)*) $(-> $result:ty)? $body:block)*) => {
        $(#[no_mangle]
        extern "system" fn $symbol<'a>(#[allow(unused_mut, unused_variables)] mut $env: JNIEnv<'a>, _: JClass<'a> $(, $arg: $type)*) $(-> $result)? $body)*
    };
}

native! {
    // `variables` has lines such as HOME=/data/…, set before there is a
    // second thread of the game.
    start = Java_io_github_brianmayclone_forger_Native_start(env, game: JObject<'a>, package: JString<'a>, variables: JString<'a>) {
        let text = |env: &mut JNIEnv, s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
        let (package, variables) = (text(&mut env, &package), text(&mut env, &variables));
        for (name, value) in variables.lines().filter_map(|l| l.split_once('=')) {
            std::env::set_var(name, value);
        }
        let (Ok(vm), Ok(game)) = (env.get_java_vm(), env.new_global_ref(game)) else { return };
        let (vm_pointer, context) = (vm.get_java_vm_pointer(), game.as_obj().as_raw());
        if ACTIVITY.set(Activity { vm, game }).is_err() {
            return;
        }
        // SAFETY: both stay until the process ends.
        unsafe { ndk_context::initialize_android_context(vm_pointer.cast(), context.cast()) };
        if let Err(why) = super::pack::open(package.as_ref()) {
            crate::say!("the files of the game cannot be read: {why}");
        }
        let game = || {
            // SAFETY: the game looks at neither.
            let code = unsafe { forger_main(0, std::ptr::null()) };
            window::over();
            leave(if code == 0 { "" } else { "failed" });
        };
        // As much as the main thread has elsewhere.
        if std::thread::Builder::new().name("forger".into()).stack_size(16 << 20).spawn(game).is_err() {
            leave("failed");
        }
    }

    surface = Java_io_github_brianmayclone_forger_Native_surface(env, surface: JObject<'a>) {
        let window = if surface.is_null() { std::ptr::null_mut() } else {
            // SAFETY: a living Surface, and this takes a reference of its own.
            unsafe { super::context::ANativeWindow_fromSurface(env.get_raw().cast(), surface.as_raw().cast()) }
        };
        window::surface(window);
    }

    size = Java_io_github_brianmayclone_forger_Native_size(_env, width: jint, height: jint, density: jfloat, hertz: jfloat) {
        window::sized([width.max(0) as u32, height.max(0) as u32], density, hertz);
    }

    event = Java_io_github_brianmayclone_forger_Native_event(_env, kind: jint, a: jint, b: jint, c: jint) {
        window::happened([kind, a, b, c]);
    }

    pause = Java_io_github_brianmayclone_forger_Native_pause(_env) {
        window::pause();
    }

    resume = Java_io_github_brianmayclone_forger_Native_resume(_env) {
        window::resume();
    }

    home = Java_io_github_brianmayclone_forger_Native_home(_env) -> jint {
        window::at_home() as jint
    }

    progress = Java_io_github_brianmayclone_forger_Native_progress(_env, bytes: jlong, total: jlong) {
        LOADED[1].store(total, std::sync::atomic::Ordering::Relaxed);
        LOADED[0].store(bytes, std::sync::atomic::Ordering::Relaxed);
    }

    refused = Java_io_github_brianmayclone_forger_Native_refused(_env) {
        FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
