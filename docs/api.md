# Plugin API (draft)

Nothing here is stable. This is the shape the first version aims for.

## A plugin

A plugin is a WebAssembly module (`wasm32-unknown-unknown`, no WASI needed) with a manifest
built in as a custom section named `termiflux-plugin`, holding JSON:

```json
{
  "id": "pronouns",
  "name": "Pronouns in chat",
  "version": "1.0.0",
  "author": "someone",
  "description": "Shows people's pronouns next to their names.",
  "api": 1,
  "permissions": ["profiles"]
}
```

termiflux shows the manifest when a plugin is added and asks for the permissions it lists.

## Talking to termiflux

Everything crosses as JSON in the plugin's memory: simple to support from any language, and
fast enough for chat.

What the plugin exports:

| Export | Called |
|---|---|
| `tf_alloc(len: i32) -> i32` | to get memory for something termiflux hands over |
| `tf_start()` | once, after loading |
| `tf_event(ptr: i32, len: i32) -> i64` | for each event the plugin subscribed to; may answer (below) |
| `tf_stop()` | before unloading |

What termiflux offers (imports, module `termiflux`):

| Import | Does |
|---|---|
| `subscribe(ptr, len)` | names the events wanted (`message_create`, `command`, `render_message`, …) |
| `register_command(ptr, len)` | adds a `/command` with its description |
| `setting_get(ptr, len) -> i64` / `setting_schema(ptr, len)` | the plugin's settings, shown in Settings → Plugins |
| `store_get` / `store_set` | a small private key-value store |
| `log(level, ptr, len)` | to termiflux's log |
| `send_message(ptr, len)` | *permission `send`*: sends a message |
| `http_request(ptr, len) -> i64` | *permission `net:<host>`*: a web request to a named host |

`i64` answers pack a pointer and a length (high and low 32 bits) of JSON the plugin wrote.

## Events (first set)

- `message_create`, `message_update`, `message_delete`: the message as Fluxer's API gives it.
- `typing_start`, `channel_select`.
- `command`: one of the plugin's commands was run, with its arguments.
- `render_message`: a message is about to be drawn. The plugin may answer with changes:
  text to add before or after the author's name or the message, and styles (colour, bold,
  italic) for parts of it.

## The Rust SDK

`termiflux-plugin` (in this repo) wraps the above, so a plugin is a few lines:

```rust
use termiflux_plugin::*;

plugin! {
    id: "shrug", name: "Shrug", version: "1.0.0",
}

#[command(description = "Adds ¯\\_(ツ)_/¯ to your message")]
fn shrug(args: &str) -> Reply {
    Reply::send(format!("{args} ¯\\_(ツ)_/¯"))
}
```
