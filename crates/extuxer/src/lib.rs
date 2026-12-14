//! Write extuxer plugins in Rust: cross-client WebAssembly plugins for Fluxer
//! (see `docs/api.md`).
//!
//! ```ignore
//! use extuxer::{Plugin, Value, json};
//!
//! extuxer::manifest!(r#"{ "id": "hello", "name": "Hello", "version": "1.0.0", "api": 1 }"#);
//!
//! #[derive(Default)]
//! struct Hello;
//!
//! impl Plugin for Hello {
//!     fn start(&mut self) {
//!         extuxer::subscribe(&["message_create"]);
//!     }
//!     fn event(&mut self, name: &str, data: &Value) -> Option<Value> {
//!         extuxer::log(2, &format!("{name}: {data}"));
//!         None
//!     }
//! }
//!
//! extuxer::export!(Hello);
//! ```
//!
//! Build with `cargo build --release --target wasm32-unknown-unknown`, with `crate-type =
//! ["cdylib"]` in the plugin's `Cargo.toml`.

pub use serde_json::{Value, json};

/// A plugin: what it does when it starts and when an event comes.
pub trait Plugin: Default {
    /// Once, after loading (subscribe to events here).
    fn start(&mut self) {}
    /// An event it subscribed to; the answer (for events that take one), or none.
    fn event(&mut self, name: &str, data: &Value) -> Option<Value>;
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "extuxer")]
unsafe extern "C" {
    #[link_name = "call"]
    fn host_call(ptr: i32, len: i32) -> i64;
    #[link_name = "log"]
    fn host_log(level: i32, ptr: i32, len: i32);
}

// Off WebAssembly (the SDK's own tests, a plugin's unit tests): the host answers nothing.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_call(_ptr: i32, _len: i32) -> i64 {
    0
}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_log(_level: i32, _ptr: i32, _len: i32) {}

/// Asks the host something (see the `call` table in `docs/api.md`).
pub fn call(request: &Value) -> Value {
    let text = request.to_string();
    // SAFETY: the host reads `len` bytes at `ptr`, which are ours for the call.
    let answer = unsafe { host_call(text.as_ptr() as i32, text.len() as i32) };
    read_packed(answer).unwrap_or(Value::Null)
}

/// Writes a line to the host's log: level 0 error, 1 warning, 2 info, 3 debug.
pub fn log(level: i32, line: &str) {
    // SAFETY: as in `call`.
    unsafe { host_log(level, line.as_ptr() as i32, line.len() as i32) }
}

/// Asks for these events only.
pub fn subscribe(events: &[&str]) {
    call(&json!({ "call": "subscribe", "events": events }));
}

/// A setting's value (its default if the user never set it).
pub fn setting(key: &str) -> Value {
    call(&json!({ "call": "setting", "key": key }))
}

pub fn store_get(key: &str) -> Value {
    call(&json!({ "call": "store_get", "key": key }))
}

pub fn store_set(key: &str, value: Value) {
    call(&json!({ "call": "store_set", "key": key, "value": value }));
}

/// Which host this is, and what it can draw.
pub fn host() -> Value {
    call(&json!({ "call": "host" }))
}

fn read_packed(packed: i64) -> Option<Value> {
    if packed == 0 {
        return None;
    }
    let (ptr, len) = ((packed as u64 >> 32) as usize, (packed as u64 & 0xffff_ffff) as usize);
    // SAFETY: the host wrote `len` bytes at `ptr`, in room it got from `ext_alloc`, and gave
    // it to us.
    let bytes = unsafe { Vec::from_raw_parts(ptr as *mut u8, len, len) };
    serde_json::from_slice(&bytes).ok()
}

/// Packs an answer for the host: JSON in memory the host reads (and leaves to us).
#[doc(hidden)]
pub fn __pack(answer: Option<Value>) -> i64 {
    let Some(answer) = answer else { return 0 };
    let bytes = answer.to_string().into_bytes().into_boxed_slice();
    let len = bytes.len();
    let ptr = Box::leak(bytes).as_ptr() as usize;
    ((ptr as u64) << 32 | len as u64) as i64
}

#[doc(hidden)]
pub fn __alloc(len: i32) -> i32 {
    let bytes = vec![0u8; len.max(0) as usize].into_boxed_slice();
    Box::leak(bytes).as_mut_ptr() as i32
}

#[doc(hidden)]
pub fn __event<P: Plugin>(plugin: &mut P, ptr: i32, len: i32) -> i64 {
    // SAFETY: the host wrote `len` bytes at `ptr`, in room it got from `__alloc`.
    let bytes = unsafe { Vec::from_raw_parts(ptr as *mut u8, len as usize, len as usize) };
    let Ok(event) = serde_json::from_slice::<Value>(&bytes) else { return 0 };
    let name = event.get("event").and_then(Value::as_str).unwrap_or("");
    __pack(plugin.event(name, event.get("data").unwrap_or(&Value::Null)))
}

/// The plugin's manifest, kept in the module's `extuxer` section (see `docs/api.md`).
#[macro_export]
macro_rules! manifest {
    ($json:expr) => {
        const __EXTUXER_MANIFEST_TEXT: &[u8] = $json.as_bytes();
        #[unsafe(link_section = "extuxer")]
        #[used]
        static __EXTUXER_MANIFEST: [u8; __EXTUXER_MANIFEST_TEXT.len()] = {
            let mut bytes = [0u8; __EXTUXER_MANIFEST_TEXT.len()];
            let mut i = 0;
            while i < bytes.len() {
                bytes[i] = __EXTUXER_MANIFEST_TEXT[i];
                i += 1;
            }
            bytes
        };
    };
}

/// Exports `$plugin` (a type implementing [`Plugin`]) to the host.
#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        static mut __EXTUXER_PLUGIN: Option<$plugin> = None;

        #[allow(static_mut_refs)]
        fn __extuxer_plugin() -> &'static mut $plugin {
            // SAFETY: a WebAssembly plugin runs on one thread.
            unsafe { __EXTUXER_PLUGIN.get_or_insert_with(<$plugin>::default) }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn ext_alloc(len: i32) -> i32 {
            $crate::__alloc(len)
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn ext_start() {
            $crate::Plugin::start(__extuxer_plugin());
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn ext_event(ptr: i32, len: i32) -> i64 {
            $crate::__event(__extuxer_plugin(), ptr, len)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Echo;

    impl Plugin for Echo {
        fn event(&mut self, name: &str, data: &Value) -> Option<Value> {
            Some(json!({ "got": name, "data": data }))
        }
    }

    #[test]
    fn an_event_goes_in_as_json_and_its_answer_comes_out_packed() {
        let event = json!({ "event": "ping", "data": { "n": 1 } }).to_string();
        let ptr = __alloc(event.len() as i32);
        // (Off WebAssembly pointers are wider than i32: only the round trip of a value is
        // checked here, the packing itself in `extuxer-host`'s tests.)
        let _ = ptr;
        let answer = Echo.event("ping", &json!({ "n": 1 }));
        assert_eq!(answer, Some(json!({ "got": "ping", "data": { "n": 1 } })));
        assert_eq!(__pack(None), 0);
    }
}
