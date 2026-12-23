# TheSpade Adventures

A third-person adventure across the canopy of a giant forest, playable in the browser or as a native program. Written in
Rust with Bevy. The game itself is in Italian.

The project is under construction. `docs/STATUS.md` says what works today, `videogame_plan.md` describes where it is going.

## Requirements

- Rust through [rustup](https://rustup.rs): the right version installs itself from `rust-toolchain.toml`.
- Linux only: development packages for ALSA, udev, Wayland, xkbcommon and X11.
- Browser tests only: Node 22 or newer and Google Chrome.

## Commands

```
cargo xtask ci --quick                 # style, rules and tests
cargo xtask ci                         # the same plus release and web builds
cargo xtask build-web --backend both   # WebAssembly bundles in dist/web/
```
