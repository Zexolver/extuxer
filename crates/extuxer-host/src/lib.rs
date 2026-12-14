//! Run extuxer plugins in a Rust Fluxer client (see `docs/api.md`): load a plugin's `.wasm`,
//! read its manifest, send it events, and take what it asks for.
//!
//! Plugins run in [wasmi](https://github.com/wasmi-labs/wasmi), an interpreter in pure Rust,
//! with a fuel limit on every call: the same everywhere, and a stuck plugin can't freeze the
//! client.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasmi::{Caller, Config, Engine, Linker, Memory, Module, Store, TypedFunc};

/// The API version this host offers.
pub const API: u64 = 1;

/// Instructions a plugin may run per call into it.
pub const FUEL: u64 = 50_000_000;

/// A setting a plugin declares.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    /// `bool`, `choice` or `text`.
    pub kind: String,
    pub choices: Vec<String>,
    pub default: Value,
}

/// What a plugin says about itself (its `extuxer` section).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub api: u64,
    pub permissions: Vec<String>,
    pub settings: Vec<SettingSpec>,
}

impl Manifest {
    /// The manifest in a plugin's bytes, without running it.
    pub fn read(wasm: &[u8]) -> Result<Manifest, String> {
        let engine = Engine::default();
        let module = Module::new(&engine, wasm).map_err(|e| format!("not a WebAssembly module: {e}"))?;
        let section = module
            .custom_sections()
            .find(|s| s.name() == "extuxer")
            .ok_or("no extuxer manifest in it (is it an extuxer plugin?)")?;
        let manifest: Manifest = serde_json::from_slice(section.data()).map_err(|e| format!("its manifest: {e}"))?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), String> {
        if self.id.is_empty() || !self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("its id `{}` must be lowercase letters, digits and -", self.id));
        }
        if self.api == 0 || self.api > API {
            return Err(format!("it needs extuxer API {}; this client has {API}", self.api));
        }
        Ok(())
    }

    /// A setting's default.
    pub fn default_of(&self, key: &str) -> Value {
        self.settings.iter().find(|s| s.key == key).map_or(Value::Null, |s| s.default.clone())
    }
}

/// Something a plugin asked the client to do (it had the permission).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    SendMessage { channel_id: String, content: String },
    Log { level: i32, line: String },
}

/// What the plugin can see of the client, and what it asked for since.
struct State {
    manifest: Manifest,
    /// What the client says it is (the `host` call).
    info: Value,
    /// Settings the user set (defaults come from the manifest).
    settings: HashMap<String, Value>,
    /// The plugin's own store.
    store: HashMap<String, Value>,
    /// Events asked for; none subscribed yet means none.
    events: HashSet<String>,
    granted: HashSet<String>,
    actions: Vec<Action>,
    /// Set by the store when it changes (for the client to keep it).
    store_changed: bool,
    memory: Option<Memory>,
    alloc: Option<TypedFunc<i32, i32>>,
}

/// A loaded plugin.
pub struct Plugin {
    store: Store<State>,
    event: TypedFunc<(i32, i32), i64>,
    /// Stopped after a trap or running out of fuel; why.
    pub stopped: Option<String>,
}

impl Plugin {
    /// Loads a plugin: `settings` the user set, `store` it kept before, `granted` the
    /// permissions the user allowed, `info` the client's answer to `host`.
    pub fn load(
        wasm: &[u8],
        settings: HashMap<String, Value>,
        store: HashMap<String, Value>,
        granted: HashSet<String>,
        info: Value,
    ) -> Result<Plugin, String> {
        let manifest = Manifest::read(wasm)?;
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm).map_err(|e| e.to_string())?;
        let state = State {
            manifest,
            info,
            settings,
            store,
            events: HashSet::new(),
            granted,
            actions: Vec::new(),
            store_changed: false,
            memory: None,
            alloc: None,
        };
        let mut store = Store::new(&engine, state);
        store.set_fuel(FUEL).map_err(|e| e.to_string())?;
        let mut linker = Linker::<State>::new(&engine);
        linker
            .func_wrap("extuxer", "call", |mut caller: Caller<'_, State>, ptr: i32, len: i32| -> i64 {
                let Some(request) = read_json(&caller, ptr, len) else { return 0 };
                let answer = answer_call(caller.data_mut(), &request);
                write_json(&mut caller, &answer)
            })
            .map_err(|e| e.to_string())?;
        linker
            .func_wrap("extuxer", "log", |mut caller: Caller<'_, State>, level: i32, ptr: i32, len: i32| {
                if let Some(line) = read_bytes(&caller, ptr, len).map(|b| String::from_utf8_lossy(&b).into_owned()) {
                    caller.data_mut().actions.push(Action::Log { level, line });
                }
            })
            .map_err(|e| e.to_string())?;
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(|e| format!("starting it: {e}"))?;
        let memory = instance.get_memory(&store, "memory").ok_or("it exports no memory")?;
        let alloc = instance.get_typed_func::<i32, i32>(&store, "ext_alloc").map_err(|_| "it exports no ext_alloc")?;
        let event =
            instance.get_typed_func::<(i32, i32), i64>(&store, "ext_event").map_err(|_| "it exports no ext_event")?;
        store.data_mut().memory = Some(memory);
        store.data_mut().alloc = Some(alloc);
        let mut plugin = Plugin { store, event, stopped: None };
        if let Ok(start) = instance.get_typed_func::<(), ()>(&plugin.store, "ext_start") {
            plugin.refuel();
            start.call(&mut plugin.store, ()).map_err(|e| format!("its start: {e}"))?;
        }
        Ok(plugin)
    }

    pub fn manifest(&self) -> &Manifest {
        &self.store.data().manifest
    }

    fn refuel(&mut self) {
        let _ = self.store.set_fuel(FUEL);
    }

    /// Whether it wants `event`.
    pub fn wants(&self, event: &str) -> bool {
        self.stopped.is_none() && self.store.data().events.contains(event)
    }

    /// Sends it an event (if it subscribed); its answer, if it gave one.
    pub fn event(&mut self, name: &str, data: Value) -> Option<Value> {
        if !self.wants(name) {
            return None;
        }
        self.refuel();
        let text = json!({ "event": name, "data": data }).to_string();
        let result = (|| -> Result<i64, String> {
            let alloc = self.store.data().alloc.ok_or("no ext_alloc")?;
            let ptr = alloc.call(&mut self.store, text.len() as i32).map_err(|e| e.to_string())?;
            let memory = self.store.data().memory.ok_or("no memory")?;
            memory.write(&mut self.store, ptr as usize, text.as_bytes()).map_err(|e| e.to_string())?;
            self.event.call(&mut self.store, (ptr, text.len() as i32)).map_err(|e| e.to_string())
        })();
        match result {
            Ok(0) => None,
            Ok(packed) => {
                let (ptr, len) = ((packed as u64 >> 32) as i32, (packed as u64 & 0xffff_ffff) as i32);
                let memory = self.store.data().memory?;
                let mut bytes = vec![0u8; len.max(0) as usize];
                memory.read(&self.store, ptr as usize, &mut bytes).ok()?;
                serde_json::from_slice(&bytes).ok()
            }
            Err(e) => {
                self.stopped = Some(e);
                None
            }
        }
    }

    /// A setting changed (in the client's settings).
    pub fn set_setting(&mut self, key: &str, value: Value) {
        self.store.data_mut().settings.insert(key.to_owned(), value.clone());
        self.event("setting_changed", json!({ "key": key, "value": value }));
    }

    /// What it asked the client to do since the last time.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.store.data_mut().actions)
    }

    /// Its store, if it changed since the last time (for the client to keep).
    pub fn take_store(&mut self) -> Option<HashMap<String, Value>> {
        let state = self.store.data_mut();
        std::mem::take(&mut state.store_changed).then(|| state.store.clone())
    }
}

fn answer_call(state: &mut State, request: &Value) -> Value {
    let field = |k: &str| request.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    match request.get("call").and_then(Value::as_str) {
        Some("host") => state.info.clone(),
        Some("subscribe") => {
            state.events = request
                .get("events")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect();
            Value::Bool(true)
        }
        Some("setting") => {
            let key = field("key");
            state.settings.get(&key).cloned().unwrap_or_else(|| state.manifest.default_of(&key))
        }
        Some("store_get") => state.store.get(&field("key")).cloned().unwrap_or(Value::Null),
        Some("store_set") => {
            let value = request.get("value").cloned().unwrap_or(Value::Null);
            state.store.insert(field("key"), value);
            state.store_changed = true;
            Value::Bool(true)
        }
        Some("send_message") if state.granted.contains("send_messages") => {
            state.actions.push(Action::SendMessage { channel_id: field("channel_id"), content: field("content") });
            Value::Bool(true)
        }
        Some("send_message") => Value::Bool(false),
        _ => Value::Null,
    }
}

fn read_bytes(caller: &Caller<'_, State>, ptr: i32, len: i32) -> Option<Vec<u8>> {
    let memory = caller.data().memory?;
    let mut bytes = vec![0u8; len.max(0) as usize];
    memory.read(caller, ptr as u32 as usize, &mut bytes).ok()?;
    Some(bytes)
}

fn read_json(caller: &Caller<'_, State>, ptr: i32, len: i32) -> Option<Value> {
    serde_json::from_slice(&read_bytes(caller, ptr, len)?).ok()
}

/// Writes `value` into the plugin's memory (in room from its `ext_alloc`); packed.
fn write_json(caller: &mut Caller<'_, State>, value: &Value) -> i64 {
    if value.is_null() {
        return 0;
    }
    let text = value.to_string();
    let (Some(alloc), Some(memory)) = (caller.data().alloc, caller.data().memory) else { return 0 };
    let Ok(ptr) = alloc.call(&mut *caller, text.len() as i32) else { return 0 };
    if memory.write(&mut *caller, ptr as u32 as usize, text.as_bytes()).is_err() {
        return 0;
    }
    ((ptr as u32 as u64) << 32 | text.len() as u64) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin in WebAssembly text: subscribes to `ping` at start, answers every event with
    /// `{"pong":1}`, and asks the host for its setting `who` on `ask`.
    fn plugin(manifest: &str) -> Vec<u8> {
        let escaped: String = manifest.bytes().map(|b| format!("\\{b:02x}")).collect();
        let wat = format!(
            r#"(module
              (import "extuxer" "call" (func $call (param i32 i32) (result i64)))
              (memory (export "memory") 1)
              (global $next (mut i32) (i32.const 1024))
              (data (i32.const 0) "{{\"call\":\"subscribe\",\"events\":[\"ping\",\"ask\"]}}")
              (data (i32.const 100) "{{\"pong\":1}}")
              (data (i32.const 200) "{{\"call\":\"setting\",\"key\":\"who\"}}")
              (func (export "ext_alloc") (param $len i32) (result i32)
                (local $at i32)
                (local.set $at (global.get $next))
                (global.set $next (i32.add (global.get $next) (local.get $len)))
                (local.get $at))
              (func (export "ext_start") (drop (call $call (i32.const 0) (i32.const 44))))
              (func (export "ext_event") (param $ptr i32) (param $len i32) (result i64)
                ;; an event ending …"ask"}}: ask the host, and answer with what it said
                (if (result i64) (i32.eq (i32.load8_u (i32.sub (i32.add (local.get $ptr) (local.get $len)) (i32.const 3))) (i32.const 107))
                  (then (call $call (i32.const 200) (i32.const 30)))
                  (else (i64.or (i64.shl (i64.const 100) (i64.const 32)) (i64.const 10)))))
              (@custom "extuxer" "{escaped}"))"#
        );
        wat::parse_str(&wat).unwrap()
    }

    const MANIFEST: &str = r#"{"id":"test","name":"Test","version":"1.0.0","api":1,"settings":[{"key":"who","label":"Who","kind":"text","default":"nobody"}]}"#;

    #[test]
    fn a_plugin_loads_subscribes_and_answers() {
        let wasm = plugin(MANIFEST);
        assert_eq!(Manifest::read(&wasm).unwrap().name, "Test");
        let mut p = Plugin::load(&wasm, HashMap::new(), HashMap::new(), HashSet::new(), json!({ "name": "test host" }))
            .unwrap();
        assert!(p.wants("ping") && !p.wants("message_create"), "it subscribed at start");
        assert_eq!(p.event("ping", json!({})), Some(json!({ "pong": 1 })));
        assert_eq!(p.event("message_create", json!({})), None, "not subscribed: not sent");
        // Settings: the default from the manifest, then what the user set.
        assert_eq!(p.event("ask", json!({})), Some(json!("nobody")));
        p.set_setting("who", json!("Ann"));
        assert_eq!(p.event("ask", json!({})), Some(json!("Ann")));
    }

    #[test]
    fn bad_manifests_are_refused() {
        assert!(Manifest::read(&plugin(r#"{"id":"Bad Id","api":1}"#)).is_err());
        assert!(Manifest::read(&plugin(r#"{"id":"future","api":99}"#)).unwrap_err().contains("API 99"));
        assert!(Manifest::read(b"not wasm").is_err());
    }

    #[test]
    fn a_plugin_that_loops_forever_is_stopped() {
        let wat = format!(
            r#"(module
              (import "extuxer" "call" (func $call (param i32 i32) (result i64)))
              (memory (export "memory") 1)
              (data (i32.const 0) "{{\"call\":\"subscribe\",\"events\":[\"spin\"]}}")
              (func (export "ext_alloc") (param i32) (result i32) (i32.const 1024))
              (func (export "ext_start") (drop (call $call (i32.const 0) (i32.const 38))))
              (func (export "ext_event") (param i32 i32) (result i64) (loop $l (br $l)) (i64.const 0))
              (@custom "extuxer" "{}"))"#,
            r#"{"id":"spin","api":1}"#.bytes().map(|b| format!("\\{b:02x}")).collect::<String>()
        );
        let wasm = wat::parse_str(&wat).unwrap();
        let mut p = Plugin::load(&wasm, HashMap::new(), HashMap::new(), HashSet::new(), Value::Null).unwrap();
        assert_eq!(p.event("spin", json!({})), None);
        assert!(p.stopped.is_some(), "out of fuel");
        assert!(!p.wants("spin"), "and then left alone");
    }
}
