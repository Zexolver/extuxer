# extuxer

Cross-client plugins for [Fluxer](https://fluxer.app): **one plugin file that works in any
Fluxer client that hosts extuxer**, whether a desktop app, iOS or Android, a terminal client
like [termiflux](https://github.com/Zexolver/termiflux), or the web app through a browser
extension.

> **Version 1 of the API is in use** (termiflux runs it). It may still change before 1.0.

## How

An extuxer plugin is a WebAssembly module. WebAssembly runs the same everywhere:

| Client | Runs plugins with |
|---|---|
| Desktop and terminal clients (Rust) | [wasmi](https://github.com/wasmi-labs/wasmi), a pure-Rust interpreter |
| Android, iOS | wasmi (no code generated at run time, as iOS requires), or the platform's own engine |
| Browser extension (Fluxer's web app) | the browser's own WebAssembly |

A client becomes a **host** by offering the extuxer API to plugins: a small set of calls
(events in, actions out) described in [docs/api.md](docs/api.md). This repo holds:

- **[the API spec](docs/api.md)**, versioned, so plugins and hosts agree on what they can
  rely on;
- **`extuxer`** ([crates/extuxer](crates/extuxer)): the Rust SDK for writing plugins;
- **`extuxer-host`** ([crates/extuxer-host](crates/extuxer-host)): runs plugins in a Rust
  client (termiflux, and mobile apps through it), with wasmi and a fuel limit per call;
- planned: a JavaScript host, for a browser extension and Electron clients.

Plugins themselves, a template to start from included, are in
[extuxer-plugins](https://github.com/Zexolver/extuxer-plugins).

Plugins can be written in any language that builds to WebAssembly: Rust (with the SDK), Zig,
C, AssemblyScript, and others.

## What a plugin can do (draft)

Only what every client can offer, so a plugin behaves the same everywhere:

- **React to events**: a message arrives, is edited or deleted; someone starts typing; you
  switch channel.
- **Add commands**: `/shrug`, `/remind 10m …`.
- **Change how messages are shown**, in terms every client can draw: text before or after a
  name or a message, colours and emphasis for parts of it. Each host draws that its own way.
- **Keep settings and data**: settings the host shows in its plugin settings, and a small
  private store.
- **Ask for more, with your permission per plugin**: web requests to the hosts it names,
  sending messages.

Plugins are sandboxed: a plugin sees only what the API hands it. It never gets your token,
your files or the network unless the API offers that and you allowed it.

## The Extuxer section in settings

Like Vencord's section in Discord's settings, every host adds an **Extuxer** section to its
client's settings. The section looks and works the same everywhere, drawn in each client's
own style:

- **Plugins**: the plugins installed, each with an on/off switch, its description, author and
  version, and the permissions it was given (which can be taken back).
- **A plugin's settings**: each plugin can declare settings (switches, choices, text,
  numbers); the host draws them from that declaration, so plugins need no drawing code.
- **Add a plugin**: from a file or a link, showing its manifest and the permissions it asks
  for before it is turned on.
- **Extuxer itself**: its version and the API version the host offers.

Plugins are made for extuxer: there is no compatibility layer for BetterFluxer or Reflux
plugins, which are written against the Fluxer desktop app's web page.

## License

MIT OR Apache-2.0, at your choice, so hosts and plugins can use any license.
