# termiflux-plugins

The plugin system for [termiflux](https://github.com/Zexolver/termiflux), the terminal
Fluxer client: the plugin API, a Rust SDK for writing plugins, and example plugins.

> **Design stage.** The API below is a draft; nothing here is stable yet.

## Why WebAssembly

A termiflux plugin is one `.wasm` file. termiflux runs it with
[wasmi](https://github.com/wasmi-labs/wasmi), a WebAssembly interpreter written in pure Rust
that doesn't compile code at run time, so:

- **the same file works everywhere termiflux runs**: Linux, Windows, macOS, Android (Termux),
  and iOS, where apps may not generate code at run time;
- **plugins can be written in any language that builds to WebAssembly**: Rust (with the SDK
  here), Zig, C, AssemblyScript, and others;
- **plugins are sandboxed**: a plugin sees only what the API hands it. It can't read your
  token, your files or the network unless the API offers that and you allowed it.

## What a plugin can do (draft)

- **React to events**: a message arrives, is edited or deleted; someone starts typing; you
  switch channel.
- **Add commands**: `/shrug`, `/remind 10m …`, shown in the composer's suggestions.
- **Change how messages look**: rewrite or decorate a message before it's drawn (a pronoun
  next to a name, a highlight on a keyword), within what the terminal can show.
- **Keep settings and data**: its own settings, shown in termiflux's Settings → Plugins, and
  a small private store.
- **Ask for more**, with your permission per plugin: making web requests (to the hosts it
  names), sending messages.

See [docs/api.md](docs/api.md) for the draft interface.

## BetterFluxer and Reflux plugins

[BetterFluxer](https://github.com/RoxyBoxxy/BetterFluxer) and
[Reflux](https://github.com/Its3rr0rsWRLD/Reflux) plugins are JavaScript that patches the
Fluxer desktop app's web page (its DOM, styles and React components). A terminal client
has no web page, so they can't be converted automatically in general:

- plugins that restyle or add to the page (most of them) have nothing to act on here;
- plugins that work on data (gateway events, messages, settings, storage) could run through a
  compatibility plugin: itself a `.wasm` file that carries a small JavaScript engine and
  offers the parts of their API that make sense in a terminal. That is possible later;
  porting such a plugin to the API here by hand is usually a few lines.

## License

MIT OR Apache-2.0, at your choice, so plugins built with the SDK can use any license.
