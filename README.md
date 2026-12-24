# TheSpade Adventures

A third-person adventure across the canopy of a giant forest: swing from vine to vine, fight spiders, saw drones and mud trolls, and
bring three ancient seeds back to the heart of the forest. The game speaks Italian. It is written in Rust with
[Bevy](https://bevy.org) and runs in the browser, on every device of the home network, and as a desktop program.

**Just want to play?** Take the folder `TheSpade-<system>` that `cargo xtask dist` makes (see [Packages](#packages-for-players)), and read
`LEGGIMI.txt` in it. Nothing has to be installed. How to play is in [GUIDA.md](GUIDA.md) (Italian).

## What to install

Rust is enough, through [rustup](https://rustup.rs): the right version and the target for the browser install themselves the first time you
run a command below. Each system also needs a linker, and Linux a few libraries:

| System | Install |
|---|---|
| Windows 10 or 11 | rustup. Its installer offers the **Visual Studio C++ Build Tools**; accept them (workload "Desktop development with C++"). |
| macOS | `xcode-select --install`, then rustup |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel wayland-devel libxkbcommon-devel`, then rustup |
| Debian, Ubuntu | `sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev`, then rustup |

Not required, but useful:

- `wasm-opt` from [Binaryen](https://github.com/WebAssembly/binaryen/releases), version 126 or newer, on the `PATH`. It makes the program for the
  browser a sixth smaller and somewhat faster, and takes a few minutes. Over the network the game is 16 MB with it and without it.
- Node 22 or newer and Chrome, Brave or Firefox, only for the script that plays the game (see [Checks](#checks)).

The first build compiles the whole engine. That takes from ten minutes to more than half an hour and, with everything below, tens of
gigabytes in `target/`. Later builds only compile what has changed.

## Play

The commands are the same on all three systems. Run them in the folder of the project.

| Command | What it does |
|---|---|
| `cargo xtask play` | Builds whatever is missing or out of date, starts the server and opens the game in the browser. `--fast` skips `wasm-opt`. |
| `cargo xtask serve` | The same without building anything |
| `cargo xtask desktop` | Builds the desktop program and starts it in a window |

`play` and `serve` take `--port 9000` for another port and `--no-browser` if you only want the server. Ctrl+C ends it.

**Browsers:** Chrome, Edge, Brave, Firefox, and Safari from version 16.4, each with hardware acceleration. The game needs WebGL 2 and nothing newer.

### On other devices at home

The server prints the address for other devices, for example `http://192.168.1.20:8080`. Open it there; the device has to be in the same
network. If it does not answer, the firewall of the computer with the server is in the way:

- **Windows** asks at the first start. Allow *private networks*. To change it later: Windows Security → Firewall & network protection → Allow
  an app through firewall.
- **macOS** asks whether `thespade-server` may accept incoming connections. Allow it.
- **Fedora:** `sudo firewall-cmd --add-port=8080/tcp` until the next restart; with `--permanent` as well, for good.
- **Ubuntu**, if the firewall is on: `sudo ufw allow 8080/tcp`

There is no password: whoever is in the network can play, and replace the saved game. To keep the game to this computer, write
`bind = "127.0.0.1"` in `config/thespade.toml`.

### Settings of the server, and the saved game

`config/thespade.toml` appears at the first start as a copy of [config/thespade.example.toml](config/thespade.example.toml), which explains every
entry: address, port, where and how the game is saved, first values of the options.

There is one saved game for the browser and one for the desktop program:

| Played | Saved in |
|---|---|
| In the browser, on any device | On the computer with the server: `data/` in the folder of the project or of the package |
| Desktop, Windows | `%APPDATA%\TheSpade Adventures` |
| Desktop, macOS | `~/Library/Application Support/TheSpade Adventures` |
| Desktop, Linux | `~/.local/share/thespade-adventures` |

Copy the folder to keep a game; delete it to start from nothing. `THESPADE_STORAGE_FOLDER` chooses another one.

## Packages for players

```
cargo xtask dist                                    # for the system of this computer
cargo xtask dist --target x86_64-pc-windows-gnu     # for Windows, on Linux
```

This makes `dist/TheSpade-<system>/`, with the desktop program, the server, the website, an example of the configuration, a readme, the guide and
all licences. Copy the folder to another computer and double-click a program in it. The server always has a window, which shows its address and
ends it when it is closed; Linux opens a terminal for that. A second double click finds the server that runs and only opens the browser. A
package that exists is renewed; a saved game in it stays.

For Windows on Linux you need `rustup target add x86_64-pc-windows-gnu` and MinGW (Fedora: `sudo dnf install mingw64-gcc`, Ubuntu:
`sudo apt install gcc-mingw-w64-x86-64`). A package for macOS can only be made on a Mac, and it is for the processor of that Mac.

The programs are not signed. Windows and macOS warn at the first start; `LEGGIMI.txt` says where to click. A package for Linux runs on
systems whose C library (glibc) is at least as new as the one of the computer that built it, so build it on the oldest one you have: a
package from Fedora 44 needs glibc 2.43 and does not start on Ubuntu 24.04.

## Checks

| Command | What it does |
|---|---|
| `cargo xtask ci --quick` | Style, rules and all tests |
| `cargo xtask ci` | The same, plus the release and web builds |
| `cargo xtask platforms` | Checks on Linux that everything compiles for Windows and macOS |
| `npm --prefix e2e ci` | Once, for the next command: what the script needs to drive a browser |
| `cargo xtask e2e --browser all` | A script plays the game in Chrome, Brave and Firefox with real keys and clicks. With `--desktop` it plays the desktop program, with `--lan` as another device in the network, with `--browser webkit` in the engine of Safari. `cargo xtask e2e -- --help` lists everything. |
| `cargo xtask bench` | Measures how fast the game loads and runs, against the limits of the plan. With `--desktop` the desktop program. The result only counts on a quiet computer on mains power. |

`.github/workflows/ci.yml` runs the quick checks and makes the packages on Windows, macOS and Linux.

### What has been tried on which system

As of 24 December 2026. "Played" means that the script went from the title through a new game, four vines in a row, a fight and an ancient
seed to the saved game, and found the same place, level and seeds after a restart.

| System | In the browser | Server | Desktop program |
|---|---|---|---|
| Linux (Fedora 44, KDE, Wayland) | Played in Chrome 155, Brave and Firefox 151 | Used for all of this; also started from the package in another folder, and with `Gioca nel browser` in KDE. Not tried in GNOME and other desktops | Played, once on to the ending; also started from the package in another folder |
| Windows | Not tried yet | Built on Linux, needs only libraries that every Windows has. Never started | The same as the server |
| macOS | Not tried yet, nor Safari | Only checked that it compiles | Only checked that it compiles |

Edge has not been tried either; it is built on the same engine as Chrome. The game needs a keyboard and a mouse or trackpad, so phones and tablets
cannot play it.

## Where things are

| Folder | Content |
|---|---|
| `bins/thespade` | The game, for the browser and as a desktop program |
| `bins/thespade-server` | The server |
| `crates/` | The parts of the game, one crate each; the head comment of each says what it does and how to add the next thing |
| `assets/` | Models, texts and all numbers that can be tuned (`assets/data`), with [their licences](assets/LICENSES.md) |
| `web/` | The page that loads the game in the browser |
| `xtask/` | All commands above |
| `e2e/` | The script that plays the game |

`videogame_plan.md` describes the design and the plan, `docs/STATUS.md` the present state.
