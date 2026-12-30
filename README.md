# TheSpade Adventures

A third-person adventure across the canopy of a giant forest: swing from vine to vine, wade through the flooded wood, fight spiders, jaguars, robots
and trolls, defeat the three lords of the forest, and bring three ancient seeds back to its heart. The game speaks Italian, English and Spanish. It is
written in Rust with [Bevy](https://bevy.org) and runs in the browser, on every device of the home network, as a desktop program, and as an app on
phones and tablets with Android.

How to play is in [GUIDE.md](GUIDE.md), in Italian in [GUIDA.md](GUIDA.md), in Spanish in [GUIA.md](GUIA.md).

| You want to | Go to |
|---|---|
| play on a phone or tablet with Android | **[Install it from Google Play](https://play.google.com/store/apps/details?id=thespade.adventures.app)**. Free, no advertising, no account. Without Google Play: [download the app](https://github.com/mlavanga/theSpadeAdventures/releases/latest), open the file, install. |
| play on a computer with Windows, Linux or macOS, without building anything | [Just play](#just-play-download-a-package): download one file and unpack it |
| build the game yourself | [Build it](#build-it-yourself): what to install, and three commands |

## Just play: download a package

A package holds the whole game. The computer on which you play needs **neither Rust nor this project, and nothing has to be installed**.

1. Open the [latest release](https://github.com/mlavanga/theSpadeAdventures/releases/latest) and download the file for your system:

   | You play on | Download this file |
   |---|---|
   | Windows 10 or 11 | `TheSpade-windows.zip` |
   | Linux (Intel or AMD) | `TheSpade-linux.tar.gz` |
   | a phone or tablet with Android | nothing: install it from [Google Play](https://play.google.com/store/apps/details?id=thespade.adventures.app). Without Google Play: `TheSpade-android.apk` |
   | a Mac with an Apple processor (M1 or newer) and macOS 14.2 or newer | `TheSpade-macos.tar.gz`. On an older Mac play in the browser while another computer at home runs the server |
   | iPhone, iPad | nothing yet: the app waits for Apple's review and will then be in the App Store. `TheSpade-ios-unsigned.ipa` is for developers: no device installs it before somebody registered with Apple has signed it. The browser version has not been tried on a real iPhone or iPad |

   On the phone or tablet tap the file, allow the browser to install apps, install. This app and the one from Google Play are two: they lie side by side, each with its own saved games. [docs/PHONE.md](docs/PHONE.md) says more, also how to do it by cable with
   `adb`. The rest of this list is for computers.

2. A computer without internet gets the file with a USB stick or over the network at home. It has about 95 MB.
3. Unpack it. Windows: right click, *Extract All*. macOS: double click. Linux: *Extract*, or `tar -xf TheSpade-linux.tar.gz`.
4. Open the new folder and double-click

   - `thespade` for the game in a window of its own (on a Mac *TheSpade Adventures*), or
   - `thespade-server` for the game in the browser (on Linux *Gioca nel browser*). While its window is open, every other computer at home can play as well: it shows
     the address to type there.

Windows and macOS warn at the first start, because no registered developer has signed the programs. `README.txt` in the folder says where to click.

**A package of your own**, for example with something you have changed: `cargo xtask dist --archive` puts the one for the computer on which it runs into the
folder `dist/`, and on Linux also the one for Windows (see [Packages](#packages-for-players)). Only a Mac can make the one for macOS.

## Build it yourself

**What is Cargo?** The build tool of Rust, the language in which the game is written. One command fetches the libraries that the game uses, compiles
everything and starts it. Cargo comes with **rustup**, the installer of Rust. Commands that begin with `cargo xtask` are those of this project: they
work the same on every system, and `cargo xtask --help` lists them.

### 1. Install the tools

Copy the lines for your system into a terminal, one after the other.

**Windows 10 or 11**, in *PowerShell*: Git, the C++ tools of Microsoft, which Rust needs to put programs together, and Rust.

```powershell
winget install --id Git.Git --source winget
winget install --id Microsoft.VisualStudio.Community --source winget --force --override "--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.28000 --addProductLang En-us"
winget install --id Rustlang.Rustup --source winget
```

**macOS**, in *Terminal*: the tools of Apple, with Git, and Rust.

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Fedora**

```bash
sudo dnf install git curl gcc pkgconf-pkg-config alsa-lib-devel wayland-devel libxkbcommon-devel
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Debian, Ubuntu**

```bash
sudo apt install git curl build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

The installer of Rust asks one question; press Enter. Then open a **new** terminal and check that it answers with a version:

```
cargo --version
```

### 2. Get the project

You need 15 GB of free disk space, and a folder that OneDrive, iCloud or Dropbox does not copy to the internet, as `Documents` on a Mac may be: a build
writes thousands of files.

```
git clone git@github.com:mlavanga/theSpadeAdventures.git
cd theSpadeAdventures
```

Without an SSH key at GitHub: `git clone https://github.com/mlavanga/theSpadeAdventures.git`

### 3. Build and play

| You want | Command | What happens |
|---|---|---|
| **A desktop app** | `cargo xtask desktop` | Builds the game and opens it in a window of its own. This is the fastest way to play on this computer |
| **The game in the browser**, here and on every other computer at home | `cargo xtask play` | Builds the game and its server, then opens `http://localhost:8080`. The terminal also shows the address for the other computers, for example `http://192.168.1.20:8080`. Ctrl+C ends the server |
| **A file to copy to another computer** | `cargo xtask dist --archive` | Makes the file of [Just play](#just-play-download-a-package) in `dist/` |
| **The app for Android** | `cargo xtask android` | Makes `dist/TheSpade-android.apk`. It needs [a few tools of Android](#the-app-for-android) first |
| **The app for iPhone and iPad** | `cargo xtask ios` | Makes `dist/TheSpade-ios-unsigned.ipa`, [only on a Mac](#the-app-for-iphone-and-ipad). Somebody registered with Apple has to sign it |
| **The app for the Mac App Store** | `cargo xtask mac-store` | Only on a Mac: turns `dist/TheSpade-macos/` into the app that Apple wants, which lives in a sandbox. Somebody registered with Apple has to sign it ([how](plan/batons/4-app-store.md#the-mac-app-store)) |

The first build fetches the right version of Rust by itself and compiles the whole engine: from ten minutes to more than half an hour. After that only what
has changed is built again.

### The app for Android

On Linux, macOS or Windows. Besides Rust it needs Java, the program `zip` and four parts of the Android SDK, about 3 GB. Load the *command line tools* from
[developer.android.com/studio](https://developer.android.com/studio#command-line-tools-only) and unpack them so that `~/Android/Sdk/cmdline-tools/latest/bin`
exists. Then, on Linux:

```bash
sudo dnf install java-25-openjdk-headless zip        # Ubuntu: sudo apt install openjdk-21-jdk-headless zip
~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager "platform-tools" "ndk;29.0.14206865" "build-tools;35.0.0" "platforms;android-36"
rustup target add aarch64-linux-android

cargo xtask android        # the first time about half an hour, then a quarter of one
```

If something is missing, the command names it, with the line that installs it. `ANDROID_HOME` names another folder of the SDK. [docs/PHONE.md](docs/PHONE.md) says how
the app gets onto the phone. `cargo xtask android --emulator` makes one for the virtual phone of the SDK.

**For Google Play**, `cargo xtask android --bundle` makes `dist/TheSpade-android.aab` as well, with `--bundle-name <package>` under another package name. The variable `BUNDLETOOL` names the file of Google's
[bundletool](https://github.com/google/bundletool/releases), `THESPADE_KEY` the key with which the game is signed, and `THESPADE_KEY_PASSWORD_FILE` a file with its
password. Without a key the app gets one for trials, which every store refuses. Texts and answers for the stores are in [store/](store/ANSWERS.md).

### The app for iPhone and iPad

It takes a Mac with **Xcode 26** ([developer.apple.com/xcode](https://developer.apple.com/xcode)): an app made with Xcode 27 would not start
([why](plan/batons/4-app-store.md)). There is no Xcode project; one command does everything.

On 27 December 2026 a Mac at GitHub (Xcode 26.6) made the app for the first time, and a script played it there by touch on a simulated iPhone 17 Pro and iPad Pro with iOS 26.5: a new game, running, climbing,
swinging on a vine, map, options, home key, and *Continua* at the same place. No real iPhone or iPad has had it yet.

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim

cargo xtask ios --simulator                                          # dist/ios-simulator/TheSpade.app
xcrun simctl boot "iPhone 17 Pro"; open -a Simulator
xcrun simctl install booted dist/ios-simulator/TheSpade.app
xcrun simctl launch booted thespade.adventures

cargo xtask ios                                                      # dist/TheSpade-ios-unsigned.ipa
```

No device takes that last file before a developer registered with Apple has signed it; [this page](plan/batons/4-app-store.md#signing-and-testflight) says how. Without a Mac:
the workflow *iOS* on GitHub (Actions, iOS, *Run workflow*) makes both apps there, plays the game on an iPhone and on an iPad of the simulator, and keeps pictures and logs.

### Useful, but not required

- `wasm-opt` from [Binaryen](https://github.com/WebAssembly/binaryen/releases), version 126 or newer, on the `PATH`. It makes the program for the
  browser a sixth smaller and somewhat faster, and takes a few minutes. Over the network the game is 17 MB with it and without it.
- Node 22 or newer and Chrome, Brave or Firefox, only for the script that plays the game (see [Checks](#checks)).

### If the build does not work

| What you see | What to do |
|---|---|
| `cargo` is not found | Open a new terminal. If that is not enough, sign out and in again |
| Windows: `linker link.exe not found` | The C++ Build Tools are missing. Start the *Visual Studio Installer* and choose "Desktop development with C++" |
| macOS: `linker cc not found`, or `xcrun: error` | `xcode-select --install` |
| Linux: `alsa.pc`, `wayland-client.pc` or `xkbcommon.pc` is not found | The libraries of [the first step](#1-install-the-tools) are missing |
| `can't find crate for core` | This Rust does not come from rustup, so it cannot fetch what is missing. Remove it and take the one from rustup |
| The computer comes to a halt, or a build is `killed` | Its memory is full. Close other programs and set `CARGO_BUILD_JOBS=2`, then start again: what is done stays done |
| A build says `Compiling …` for a long time | That is normal the first time. At the end of `cargo xtask desktop` nothing seems to happen for minutes |
| The browser does not open | Open it yourself, with the address in the terminal |
| The page says that the browser cannot show the game | It also says what to change. A computer without a graphics card cannot show it: play from another one |
| Windows: `STATUS_CONTROL_C_EXIT` after Ctrl+C | Nothing is wrong. That is how a program ends there, and the game is saved |

## Play

The commands are the same on all three systems. Run them in the folder of the project.

| Command | What it does |
|---|---|
| `cargo xtask play` | Builds whatever is missing or out of date, starts the server and opens the game in the browser. `--fast` skips `wasm-opt`. |
| `cargo xtask serve` | The same without building anything |
| `cargo xtask desktop` | Builds the desktop program and starts it in a window. This build takes longest, because at the end the game is optimised as a whole. |

`play` and `serve` take `--port 9000` for another port and `--no-browser` if you only want the server. Ctrl+C ends it.

**Browsers:** Chrome, Edge, Brave and Firefox, each with hardware acceleration. The game needs WebGL 2 and nothing newer. On battery many laptops and browsers draw fewer pictures a second: plug it in.

**Safari** (27.2) was tried only by a script, on a Mac at GitHub: on 29 December 2026 it went four times from the title through the menus into the forest, ran and saved, and once it played on for ten minutes, without a fault. Nobody has played there by hand yet,
and the speed is unknown. On an iPhone or iPad most other browsers use the engine of Safari too; there nobody has tried the browser version.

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
`bind = "127.0.0.1"` in `config/thespade.toml`. Websites stay outside: the server answers only to addresses, to names that exist nowhere but at
home, such as `localhost`, `pc.local` or `pc.fritz.box`, and to those that you add to `names` in the same file.

### Settings of the server, and the saved game

`config/thespade.toml` appears at the first start as a copy of [config/thespade.example.toml](config/thespade.example.toml), which explains every
entry: address, port, names, where and how the game is saved, first values of the options.

The server speaks Italian, English or Spanish, whichever the computer speaks. `THESPADE_LANGUAGE=it` (or `en`, `es`) chooses another one.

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
cargo xtask dist --archive                                    # for the system of this computer
cargo xtask dist --archive --target x86_64-pc-windows-gnu     # for Windows, on Linux
```

This makes `dist/TheSpade-<system>/`, with the desktop program, the server, the website, an example of the configuration, a readme
and the player's guide in three languages (`README.txt`, `LEGGIMI.txt`, `LEEME.txt`), and all licences. With `--archive` the same also lies beside it as one file of about 95 MB: `TheSpade-linux.tar.gz`,
`TheSpade-macos.tar.gz` or `TheSpade-windows.zip`. **Pass on that file, not the folder.** It remembers which files are programs, which a mail, a
cloud or a USB stick forgets. And it holds nothing of a player, neither a saved game nor settings, even if somebody has played from the folder.

Before anybody can play, the file has to be unpacked:

| System | How |
|---|---|
| Windows | Right click, *Extract All* (*Estrai tutto*). Windows also shows the content of a ZIP file as if it were a folder, but no program in it finds its files |
| macOS | Double click |
| Linux | *Extract* in the file manager, or `tar -xf TheSpade-linux.tar.gz` |

Then a double click on a program in the folder starts it. The server always has a window, which shows its address and ends it when it is closed; Linux
opens a terminal for that. A second double click finds the server that runs and only opens the browser. A package that exists is renewed; a saved
game in it stays.

At the end `dist` starts the programs as a computer does that has never seen them: from the unpacked archive, in an empty home folder, where they
find nothing but what the package brings along. The server has to give out the game. On Linux with KDE Plasma the desktop program has to run for 20
seconds as well, on a screen that nobody sees. If one of them ends too early or reports an error, the command fails.

For Windows on Linux you need `rustup target add x86_64-pc-windows-gnu`, MinGW and `zip` (Fedora: `sudo dnf install mingw64-gcc zip`, Ubuntu:
`sudo apt install gcc-mingw-w64-x86-64 zip`). A package for macOS can only be made on a Mac, and it is for the processor of that Mac and
for macOS 14.2 or newer.

No registered developer has signed the programs. Windows and macOS warn at the first start; `README.txt` says where to click. A Windows with *Smart
App Control* does not start them at all: play in the browser there, with the server on another computer. A package for Linux (x86-64) starts on
every system with glibc 2.35 or newer, for example Ubuntu 22.04, Debian 12 and Fedora 36: `cargo xtask dist` looks at the finished programs and
fails if they ask for more.

### Five minutes on a computer that nobody has tried

A script has tried Windows and macOS on computers of GitHub that have neither a graphics card of their own nor sound; no person has played there yet
(see [the table](#what-has-been-tried-on-which-system)). If you have one of them, go through its list.
Write down the version of the system or the browser and, for every step, whether it went as described. If something fails, take a photograph of the
screen: the exact words help most. Then the table can say *played* instead of *not tried yet*, or what does not work.

**Windows 10 or 11**

1. Unpack `TheSpade-windows.zip` as shown above and open the folder that appears.
2. Double-click `thespade`. If Windows warns, choose *More info*, then *Run anyway* (*Ulteriori informazioni*, *Esegui comunque*). The title appears
   within a minute, with music.
3. Press Enter, choose *Nuova partita*, a hero and *Facile*. Play for two minutes: click on the ground, on a ladder, on a vine; turn the view with the
   right button held down; press F twice, for the whole screen and back.
4. Close the window, start the game again and choose *Continua*. The hero has the same level and stands where he was, or nearly.
5. Double-click `thespade-server`. If Windows asks, allow private networks. A window shows two addresses and the browser opens the game.
6. Type the second address, with its `http://`, on another computer at home. The title appears there, too. Close the window of the server: it ends.

**macOS**

Make the package on a Mac with `cargo xtask dist --archive`, or let the [workflow](.github/workflows/ci.yml) make it, for Macs with an Apple processor and macOS 14.2 or
newer. Without a package go on with the browser.

1. Double-click `TheSpade-macos.tar.gz` and open the folder that appears.
2. Double-click *TheSpade Adventures*. macOS blocks it. Close the message, open *System Settings*, *Privacy & Security* and choose *Open Anyway* at
   the bottom (*Impostazioni di Sistema*, *Privacy e sicurezza*, *Apri comunque*). The title appears, with music.
3. Steps 3 to 6 of the list for Windows. On a trackpad a click with two fingers is the right button, and two fingers bring the view nearer. For
   `thespade-server` you have to choose *Open Anyway* once more.

**In the browser on a Mac** (Chrome, Firefox or Safari; only Safari was tried, by a script)

Beside the browser nothing has to be installed on the Mac. Any computer at home runs the server, from a package or with `cargo xtask play`.

1. Type the address for other devices, for example `http://192.168.1.20:8080`, with the `http://`. The title appears within a minute.
2. Press Enter. From now on there is music: no browser plays any before the first key or click.
3. Step 3 of the list for Windows. Is the picture smooth?
4. Press F, then run with W, A, S and D for ten seconds. Does the hero obey, or does the browser show a message over the game? Leave with Esc.
5. Load the page again and choose *Continua*: the same level, nearly the same place. Then switch to another tab and back: the game waits in its
   pause. Choose *Riprendi*. Does the sound return?

## Checks

| Command | What it does |
|---|---|
| `cargo xtask ci --quick` | Style, rules and all tests |
| `cargo xtask ci` | The same, plus the release and web builds |
| `cargo xtask platforms` | Checks on Linux that everything compiles for Windows and macOS |
| `npm --prefix e2e ci` | Once, for the next command: what the script needs to drive a browser |
| `cargo xtask e2e --browser all` | A script plays the game in Chrome, Brave and Firefox with real keys and clicks. With `--desktop` it plays the desktop program, with `--lan` as another device in the network, with `--browser webkit` in the engine of Safari, with `--size 1920x1080 --density 2` on a screen of 4K at 200 %. On Linux with KDE Plasma all this happens on a screen that nobody sees, so you can go on working; `--visible` shows it. `cargo xtask e2e -- --help` lists everything else. |
| `cargo xtask bench` | Measures how fast the game loads and runs, against the limits of the plan. With `--desktop` the desktop program. It needs the real screen, so leave the computer alone meanwhile. The result only counts on a quiet computer on mains power. On Linux it also shows how long the processor and the graphics card work for one picture. That can be compared on a busy computer as well, if the clock beside it was about the same: a hot laptop lowers it. |

`.github/workflows/ci.yml` runs the quick checks on Windows, macOS and Linux and makes the three packages, each as one file to pass on; GitHub wraps
it in one more ZIP file for the download. It starts only by hand, on GitHub under *Actions*, *CI*, *Run workflow*. On 27 December 2026
everything passed on all three.

`.github/workflows/try.yml` (*Actions*, *Try*) takes finished packages, those of the latest release or of a run of *CI*, starts server and game on a Windows computer and on a Mac at
GitHub, goes into the forest with a few keys, once in the window of the game and once in Edge or Safari, and keeps pictures of the screen. `node e2e/tools/try-package.mjs` does the same on any computer at which
nobody works. If a browser shows nothing, `e2e/tools/witness.mjs` finds out what the game has drawn there.

### What has been tried on which system

As of 27 December 2026. "Played" means that the script went the whole way of a new player with real keys and a real pointer: a new game, Mirta's lesson, the first
quest of a guardian, four vines in a row, a fight, an ancient seed, the page of the hero, the map, a journey, another key for a command, all three languages, the saved
game with the same place, level and seeds after a restart, and one lord of the forest.

| System | In the browser | Server | Desktop program |
|---|---|---|---|
| Linux (Fedora 44, KDE, Wayland) | Played in Chrome 155 (on to the ending), Brave 155 and Firefox 151, in Chrome also through the address for other devices, and by touch at the size of a phone and of a tablet. In each of the three the graphics card was taken away once: half a minute later the hero stood at the same place again. At the pixels of a 4K screen at 200 % only the title was looked at | Used for all of this; also started from the package, unpacked from `TheSpade-linux.tar.gz` into an empty folder and with an empty home folder, and with `Gioca nel browser` in KDE. Not tried in GNOME and other desktops | Played on to the ending (test commands brought the hero to the arena of the lord, to the last two seeds and to the Ceiba), and one fight against each of the three lords; also started from the same unpacked file. In a small Debian 13 the server starts as well |
| Windows (Server 2025, at GitHub) | Edge, with version 1.0.1: title, menu, hero, difficulty, forest, running, pause by a few real keys; the game was saved when the window was closed, and every picture looks right | The one of version 1.0.1, as everybody downloads it: starts and gives out the game | The one of version 1.0.1, three times: the same way, saved and closed, and every picture looks right. That computer has neither graphics card nor sound: nothing is known about both, and nobody has played there |
| macOS (26, Apple processor, at GitHub) | Safari 27.2, with version 1.0.1, four times on 29 December: title, menu, hero, difficulty, forest, running, pause, by a few keys, and once ten more minutes of moving and striking; the game was saved, and every picture looks right. The screen of that Mac shows no page at all in Safari, so the pictures were read from the game itself. Version 1.0.2 went the same way in the next Safari, *Safari Technology Preview*, and there the page could be seen on the screen. GNOME's browser on Linux with the same engine WebKit was played like the others, up to the lord. Other browsers on a Mac: not tried yet | The one of the package from *CI* (1.0.1): starts and gives out the game | The one of the same package and that of version 1.0.2: title, menu, hero, difficulty, forest, running, pause, saving and closing by a few real keys, and every picture looks right. That Mac is a virtual one: nothing is known about speed and sound, and nobody has played there |

The script moves the pointer by itself. No hand has tried the trackpad yet: `node spikes/s3-input/manual.mjs` checks it in two minutes. Many
systems switch the trackpad off for a moment after every key, which is made for typing and bad for games; `GUIDE.md` says where to change that.

**A second laptop**, 26 December 2026: the package of the base game, copied to a Dell Latitude 5480 with Ubuntu 22.04 (GNOME on X11, HD Graphics 630). The desktop program ran
with 45 to 55 pictures a second in a window of 1844 x 1016, the browser version with about 49 in Chrome 135, and the server answered 20 360 requests in
40 seconds without a failure. That was a look of a few minutes and no play-through. The finished game has not been there yet.

**Android**, 26 December 2026: on a Samsung Galaxy S26 Ultra with Android 17, 60 pictures a second standing, running, swinging and fighting, for seven and a half
minutes without getting warm; new game by touch, home key, back key, the app ended by the system, *Continua*. The same by touch on a virtual phone with Android 16.
[docs/PHONE.md](docs/PHONE.md) has the numbers. No tablet yet.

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

[`plan/videogame_plan.md`](plan/videogame_plan.md) describes the design and the plan as it is now, [`plan/videogame_plan_original.md`](plan/videogame_plan_original.md) is the plan
of the first day, and `docs/STATUS.md` says where the work stands.
