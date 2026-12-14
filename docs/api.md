# extuxer plugin API, version 1

A **plugin** is a WebAssembly module (`wasm32-unknown-unknown`, no WASI). A **host** is a
Fluxer client that runs plugins. Every host offers the same API, so a plugin runs unchanged
in any of them. Everything that crosses between the two is JSON (UTF-8) in the plugin's
memory.

## The manifest

A custom section named `extuxer` holds the plugin's manifest:

```json
{
  "id": "platform-indicators",
  "name": "Platform Indicators",
  "version": "1.0.0",
  "author": "Zexolver",
  "description": "Shows whether people are on a phone or a computer.",
  "api": 1,
  "permissions": [],
  "settings": [
    { "key": "messages", "label": "Next to names in messages", "kind": "bool", "default": true },
    { "key": "style", "label": "Look", "kind": "choice", "choices": ["emoji", "text"], "default": "emoji" },
    { "key": "greeting", "label": "Greeting", "kind": "text", "default": "hi" }
  ]
}
```

- `id`: lowercase letters, digits and `-`; unique among plugins.
- `api`: the API version the plugin was written for (1).
- `permissions`: what the plugin needs beyond the basics (below). The host asks before
  turning the plugin on.
- `settings`: what the user can set. The host shows them in its **Extuxer** section of
  settings, from this declaration (the plugin draws nothing itself). Kinds: `bool`, `choice`
  (with `choices`), `text`.

## What the plugin exports

| Export | |
|---|---|
| `memory` | its memory |
| `ext_alloc(len: i32) -> i32` | room for `len` bytes the host is about to write |
| `ext_event(ptr: i32, len: i32) -> i64` | an event (JSON at `ptr`, `len` bytes); the answer, packed, or 0 for none |
| `ext_start()` | optional: called once, after loading |

An answer is packed in an `i64` as `ptr << 32 | len`: JSON the plugin wrote in its memory.

## What the host offers

Imports from the module `extuxer`:

| Import | |
|---|---|
| `call(ptr: i32, len: i32) -> i64` | a request to the host (JSON); its answer, packed, or 0 |
| `log(level: i32, ptr: i32, len: i32)` | a line for the host's log (0 error, 1 warning, 2 info, 3 debug) |

Requests through `call` are `{"call": name, ...}`:

| `call` | Answer |
|---|---|
| `host` | `{"name": "termiflux", "version": "0.1.0", "api": 1, "draws": ["text", "color"]}` |
| `subscribe`, with `events: [names]` | `true`: only these events are sent from then on |
| `setting`, with `key` | the setting's value (its default if never set) |
| `store_get`, with `key` | what was stored, or `null` |
| `store_set`, with `key`, `value` | `true` (the store is the plugin's own, kept by the host) |
| `send_message`, with `channel_id`, `content` | `true`, if the plugin has the `send_messages` permission |

## Events

The host calls `ext_event` with `{"event": name, "data": {...}}`. A plugin gets only the
events it subscribed to.

| Event | Data | Answer |
|---|---|---|
| `ready` | `{"me": id, "presences": [presence…]}` | — |
| `presence_update` | a presence | — |
| `message_create` | `{"message": message}` | — |
| `decorate_name` | `{"user_id": id, "context": "message" \| "member_list" \| "dm_list" \| "profile"}` | a decoration |
| `setting_changed` | `{"key": key, "value": value}` | — |

A **presence** is `{"user_id": id, "status": "online" \| "idle" \| "dnd" \| "offline",
"mobile": bool}`. A **message** is `{"id", "channel_id", "author_id", "content"}`.

A **decoration** is shown by the host next to a person's name, in its own way (a terminal
in its colours, a graphical client as small labels):

```json
{ "after": [{ "text": "📱", "color": "#3ba55c", "hint": "On a phone" }], "before": [] }
```

## Limits

Hosts run plugins in a sandbox: a plugin reaches nothing but the calls above. Each call into
a plugin has a fuel limit (the host's choice; termiflux allows 50 million instructions), so a
stuck plugin is stopped instead of freezing the client. A plugin that traps is turned off.
