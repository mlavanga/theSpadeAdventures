# TheSpade Adventures

A third-person adventure across the canopy of a giant forest: swing from vine to vine, fight spiders, saw drones and mud trolls, and
bring three ancient seeds back to the heart of the forest. The game speaks Italian. It is written in Rust with
[Bevy](https://bevy.org) and runs in the browser, on every device of the home network, and as a desktop program.

**Just want to play?** Take the folder `TheSpade-<system>` that `cargo xtask dist` makes (see [Packages](#packages-for-players)), and read
`LEGGIMI.txt` in it. Nothing has to be installed. How to play is in [GUIDA.md](GUIDA.md) (Italian).

## Quick start: build it on your computer

1. Install [Git](https://git-scm.com), [Rust through rustup](https://rustup.rs), and the few things that [the table below](#what-to-install) names for
   your system. Have 15 GB of disk space to spare.
2. Get the project (without an SSH key: `git clone https://github.com/mlavanga/theSpadeAdventures.git`):

   ```
   git clone git@github.com:mlavanga/theSpadeAdventures.git
   cd theSpadeAdventures
   ```

3. Start it with one of these commands. They are the same on Windows, macOS and Linux:

| You want | Command | What happens |
|---|---|---|
| **A desktop app** | `cargo xtask desktop` | Builds the game and opens it in a window of its own. This is the fastest way to play on this computer |
| **The game in the browser**, on this computer and on every other one at home | `cargo xtask play` | Builds the game and its server, then opens `http://localhost:8080`. The terminal also shows the address for the other computers, for example `http://192.168.1.20:8080`: type it into their browser. The server runs until you press Ctrl+C |
| **A folder to copy to other computers**, with the app and the server in it | `cargo xtask dist` | Makes `dist/TheSpade-<system>`. Whoever gets it has to install nothing and needs neither Rust nor this project |

The first build compiles the whole engine and takes from ten minutes to more than half an hour. After that only what has changed is built again.
If something does not go as described, see [the first start, step by step](#the-first-start-step-by-step).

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

## The first start, step by step

1. Put the project on a drive of this computer with 15 GB to spare (60 GB for everything below), and not into a folder that OneDrive, iCloud
   or Dropbox copies to the internet, as `Documents` on a Mac may be: a build writes thousands of files.
2. Install what the table names, then open a **new** terminal, because an old one does not know `cargo` yet: *Terminal* or *PowerShell* on Windows,
   *Terminal* on a Mac.
3. Go to the folder of the project: type `cd` and a space, drag the folder into the window, press Enter.
4. Type `cargo xtask play` and press Enter. The first time this compiles the whole engine, which takes from ten minutes to more than half an
   hour, with one line `Compiling …` after the other. Later builds only compile what has changed.
5. The browser opens by itself. The terminal shows the address of the game, also the one for other computers, and ends the server with Ctrl+C.
   The window stays open while you play.

If it does not go like that:

| What you see | What to do |
|---|---|
| `cargo` is not found | Open a new terminal. If that is not enough, sign out and in again |
| Windows: `linker link.exe not found` | The C++ Build Tools are missing. Start the *Visual Studio Installer* and choose "Desktop development with C++" |
| macOS: `linker cc not found`, or `xcrun: error` | `xcode-select --install` |
| Linux: `alsa.pc`, `wayland-client.pc` or `xkbcommon.pc` is not found | The libraries of the table are missing |
| `can't find crate for core` | This Rust does not come from rustup, so it cannot fetch what is missing. Remove it and take the one from rustup |
| The computer comes to a halt, or a build is `killed` | Its memory is full. Close other programs and set `CARGO_BUILD_JOBS=2`, then start again: what is done stays done |
| The browser does not open | Open it yourself, with the address in the terminal |
| The page says that the browser cannot show the game | It also says what to change. A computer without a graphics card cannot show it: play from another one |
| Windows: `STATUS_CONTROL_C_EXIT` after Ctrl+C | Nothing is wrong. That is how a program ends there, and the game is saved |

## Play

The commands are the same on all three systems. Run them in the folder of the project.

| Command | What it does |
|---|---|
| `cargo xtask play` | Builds whatever is missing or out of date, starts the server and opens the game in the browser. `--fast` skips `wasm-opt`. |
| `cargo xtask serve` | The same without building anything |
| `cargo xtask desktop` | Builds the desktop program and starts it in a window. This build takes longest: at the end the game is optimised as a whole, and for minutes nothing seems to happen. |

`play` and `serve` take `--port 9000` for another port and `--no-browser` if you only want the server. Ctrl+C ends it.

**Browsers:** Chrome, Edge, Brave, Firefox, and Safari from version 16.4, each with hardware acceleration. The game needs WebGL 2 and nothing newer.
On battery many laptops and browsers draw fewer pictures a second, Safari as few as 30 in the low power mode: plug it in.

**Keyboards:** the keys go by their place, so Italian, German and American keyboards are the same to the game. On a French one the letters W, A
and Q are printed on other keys.

### On other devices at home

The server prints the address for other devices, for example `http://192.168.1.20:8080`. Type it there with the `http://`. The device has to be in the
same network, which the one for guests is not, and the computer with the server must not go to sleep. If it does not answer, the firewall of the
computer with the server is in the way:

- **Windows** asks at the first start. Allow *private networks*. To change it later: Windows Security → Firewall & network protection → Allow
  an app through firewall. Windows takes a new network for a public one and keeps it closed: Settings → Network & internet → the properties
  of the network → *Private network*.
- **macOS** asks whether `thespade-server` may accept incoming connections. Allow it. To change it later: System Settings → Network → Firewall →
  Options.
- **Fedora:** `sudo firewall-cmd --add-port=8080/tcp` until the next restart; with `--permanent` as well, for good.
- **Ubuntu**, if the firewall is on: `sudo ufw allow 8080/tcp`

If the *other* device is a Mac with macOS 15 or newer, Chrome, Firefox, Edge and Brave may ask there whether they may find devices in the local
network. Allow it: without that permission they say that the address cannot be reached. Later it is under System Settings → Privacy &
Security → Local Network.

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

This makes `dist/TheSpade-<system>/`, with the desktop program, the server, the website, an example of the configuration, a readme
(`LEGGIMI.txt`), the guide and all licences. Copy the whole folder to another computer and double-click a program in it. An archive has to be
unpacked there first: Windows shows the content of a ZIP file as if it were a folder, but no program in it finds its files. For Linux and macOS
use a `.tar.gz`, which remembers which files are programs.

The server always has a window, which shows its address and ends it when it is closed; Linux opens a terminal for that. A second double click finds
the server that runs and only opens the browser. A package that exists is renewed; a saved game in it stays.

For Windows on Linux you need `rustup target add x86_64-pc-windows-gnu` and MinGW (Fedora: `sudo dnf install mingw64-gcc`, Ubuntu:
`sudo apt install gcc-mingw-w64-x86-64`). A package for macOS can only be made on a Mac, and it is for the processor of that Mac.

No registered developer has signed the programs. Windows and macOS warn at the first start; `LEGGIMI.txt` says where to click. A Windows with *Smart
App Control* does not start them at all: play in the browser there, with the server on another computer. A package for Linux (x86-64) starts on
every system with glibc 2.35 or newer, for example Ubuntu 22.04, Debian 12 and Fedora 36: `cargo xtask dist` looks at the finished programs and
fails if they ask for more.

## Checks

| Command | What it does |
|---|---|
| `cargo xtask ci --quick` | Style, rules and all tests |
| `cargo xtask ci` | The same, plus the release and web builds |
| `cargo xtask platforms` | Checks on Linux that everything compiles for Windows and macOS |
| `npm --prefix e2e ci` | Once, for the next command: what the script needs to drive a browser |
| `cargo xtask e2e --browser all` | A script plays the game in Chrome, Brave and Firefox with real keys and clicks. With `--desktop` it plays the desktop program, with `--lan` as another device in the network, with `--browser webkit` in the engine of Safari, with `--size 1920x1080 --density 2` on a screen of 4K at 200 %. `cargo xtask e2e -- --help` lists everything. |
| `cargo xtask bench` | Measures how fast the game loads and runs, against the limits of the plan. With `--desktop` the desktop program. The result only counts on a quiet computer on mains power. On Linux it also shows how long the processor and the graphics card work for one picture. That can be compared on a busy computer as well, if the clock beside it was about the same: a hot laptop lowers it. |

`.github/workflows/ci.yml` runs the quick checks and makes the packages on Windows, macOS and Linux. It starts only by hand, on GitHub under
*Actions*, *CI*, *Run workflow*, because it uses up the free minutes of the account.

### What has been tried on which system

As of 24 December 2026. "Played" means that the script went from the title through a new game, four vines in a row, a fight and an ancient
seed to the saved game, and found the same place, level and seeds after a restart.

| System | In the browser | Server | Desktop program |
|---|---|---|---|
| Linux (Fedora 44, KDE, Wayland) | Played in Chrome 155 (once on to the ending), Brave 155 and Firefox 151, in Chrome also through the address for other devices. At the pixels of a 4K screen at 200 % only the title was looked at | Used for all of this; also started from the package, copied into an empty folder and with an empty home folder, and with `Gioca nel browser` in KDE. Not tried in GNOME and other desktops | Played, once on to the ending (test commands brought the hero to the last two seeds and to the Ceiba); also started from the package, copied in the same way. In a small Debian the server starts as well |
| Windows | Not tried yet | Built on Linux, needs only libraries that every Windows has. Never started | The same as the server |
| macOS | Not tried yet, nor Safari itself. Its nearest relative on Linux, GNOME's browser with the same engine WebKit, was played like the others: the same rules for pages, but other graphics and sound underneath | Only checked that it compiles | Only checked that it compiles |

The script moves the pointer by itself. No hand has tried the trackpad yet: `node spikes/s3-input/manual.mjs` checks it in two minutes. Many
systems switch the trackpad off for a moment after every key, which is made for typing and bad for games; `GUIDA.md` says where to change that.

Edge has not been tried either; it is built on the same engine as Chrome. The game needs a keyboard and a mouse or trackpad, so phones and tablets
cannot play it yet. An app for Android with controls on the screen is being built.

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
