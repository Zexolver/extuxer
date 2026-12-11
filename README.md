# extuxer

Cross-client plugins for [Fluxer](https://fluxer.app): **one plugin file that works in any
Fluxer client that hosts extuxer**, whether a desktop app, iOS or Android, a terminal client
like [termiflux](https://github.com/Zexolver/termiflux), or the web app through a browser
extension.

> **Design stage.** The API below is a draft; nothing here is stable yet.

## How

An extuxer plugin is a WebAssembly module. WebAssembly runs the same everywhere:

| Client | Runs plugins with |
|---|---|
| Desktop and terminal clients (Rust) | [wasmi](https://github.com/wasmi-labs/wasmi), a pure-Rust interpreter |
| Android, iOS | wasmi (no code generated at run time, as iOS requires), or the platform's own engine |
| Browser extension (Fluxer's web app) | the browser's own WebAssembly |

A client becomes a **host** by offering the extuxer API to plugins: a small set of calls
(events in, actions out) described in [docs/api.md](docs/api.md). This repo will hold:

- **the API spec**, versioned, so plugins and hosts agree on what they can rely on;
- **host libraries**: a Rust crate (for termiflux and other Rust clients, and mobile apps
  through it) and a JavaScript one (for the browser extension and Electron clients);
- **a Rust SDK** for writing plugins, and example plugins.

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

## BetterFluxer and Reflux plugins

[BetterFluxer](https://github.com/RoxyBoxxy/BetterFluxer) and
[Reflux](https://github.com/Its3rr0rsWRLD/Reflux) are injectors for the Fluxer desktop app
(Electron). Their plugins are JavaScript that patches that app's web page, so they work only
there and can't be converted automatically in general:

- plugins that restyle or add to the page (most of them) need that page;
- plugins that work on data (gateway events, messages, settings, storage) could run through a
  compatibility plugin later: a `.wasm` carrying a small JavaScript engine and offering the
  parts of their API that make sense everywhere. Porting one by hand is usually a few lines.

## License

MIT OR Apache-2.0, at your choice, so hosts and plugins can use any license.
