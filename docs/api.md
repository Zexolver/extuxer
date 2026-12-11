# extuxer plugin API (draft)

Nothing here is stable. This is the shape the first version aims for. A **host** is any
Fluxer client that runs extuxer plugins (desktop, mobile, terminal, browser extension); every
host offers the same calls, so a plugin needs no changes from one client to another.

## A plugin

A plugin is a WebAssembly module (`wasm32-unknown-unknown`, no WASI needed) with a manifest
built in as a custom section named `extuxer`, holding JSON:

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

The host shows the manifest when a plugin is added and asks for the permissions it lists.
Every host has an **Extuxer** section in its client's settings, with the plugins, their
settings, and adding plugins (see the README).

## Talking to the host

Everything crosses as JSON in the plugin's memory: simple to support from any language and
from any host (Rust, JavaScript, Kotlin, Swift), and fast enough for chat.

What the plugin exports:

| Export | Called |
|---|---|
| `ext_alloc(len: i32) -> i32` | to get memory for something the host hands over |
| `ext_start()` | once, after loading |
| `ext_event(ptr: i32, len: i32) -> i64` | for each event the plugin subscribed to; may answer (below) |
| `ext_stop()` | before unloading |

What every host offers (imports, module `extuxer`):

| Import | Does |
|---|---|
| `subscribe(ptr, len)` | names the events wanted (`message_create`, `command`, `render_message`, …) |
| `register_command(ptr, len)` | adds a `/command` with its description |
| `setting_get(ptr, len) -> i64` / `setting_schema(ptr, len)` | the plugin's settings, shown in the host's plugin settings |
| `store_get` / `store_set` | a small private key-value store |
| `host_info() -> i64` | which client this is, and what it can draw (colours, pictures…) |
| `log(level, ptr, len)` | to the host's log |
| `send_message(ptr, len)` | *permission `send`*: sends a message |
| `http_request(ptr, len) -> i64` | *permission `net:<host>`*: a web request to a named host |

`i64` answers pack a pointer and a length (high and low 32 bits) of JSON the plugin wrote.

## Events (first set)

- `message_create`, `message_update`, `message_delete`: the message as Fluxer's API gives it.
- `typing_start`, `channel_select`.
- `command`: one of the plugin's commands was run, with its arguments.
- `render_message`: a message is about to be drawn. The plugin may answer with changes:
  text to add before or after the author's name or the message, and styles (colour, bold,
  italic) for parts of it. Each host draws these its own way (a terminal with its colours and
  attributes, a graphical client with its own styling).

## Libraries in this repo (planned)

- `extuxer` (Rust): the plugin SDK. It wraps the above, so a plugin is a few lines.
- `extuxer-host` (Rust): runs plugins with wasmi, for Rust clients (termiflux) and for mobile
  apps through it.
- `extuxer-host` (JavaScript): runs plugins with the browser's WebAssembly, for a browser
  extension on Fluxer's web app and for Electron clients.

```rust
use extuxer::*;

plugin! {
    id: "shrug", name: "Shrug", version: "1.0.0",
}

#[command(description = "Adds ¯\\_(ツ)_/¯ to your message")]
fn shrug(args: &str) -> Reply {
    Reply::send(format!("{args} ¯\\_(ツ)_/¯"))
}
```
