# Platforms: one command, and it runs; one script, and we know

Owns: `xtask`, `e2e`, `.github`, `README.md`, `web`, `config`, `bins/thespade-server`, `crates/net`, `crates/save`.

**State on 24 December, 08:40.** The integrator has already done these points; use them, and repair what does not hold:

| Point | Done | Still to do |
|---|---|---|
| 1 | `e2e/speed.mjs`, `cargo xtask bench [--desktop] [--browser NAME] [--fast]` | It runs in Chrome. The columns of work (`e2e/play/costs.mjs`: milliseconds of the processor and of the graphics card for one frame, read from Linux) stay useful while others work. Run it on the desktop, and see that the columns are right there |
| 2 | `--hero`, `--gallery` (`e2e/play/gallery.mjs`, test hook `slow`) | See that all sixteen moves are in the pictures, with the enemy, at the moment of the blow |
| 3 | platforms-4 to platforms-10, `build-web --example` | Look over them once. `build-web` now also puts the page and the assets beside the bundle of the game |
| 6 | `e2e/play/webkit.mjs`, `--browser webkit` | At 08:02 it played from the title to four vines in a row, then a time limit of the integrator ended it. Play to the end including *Continua* (`--patience 5`, about ten minutes; only one minute at a time needs the screen if you let it wait for the lock per run) |
| 7 | `bins/thespade-server/src/single.rs`, `--window` | `cargo xtask play` once from a folder without a website |
| 8 | `--lan` and the step `two-devices`: all 12 steps passed in Chrome | Once more at the end |

Points 4 and 5 are open. They matter most: nobody has read this for Windows and macOS yet.

1. **A permanent check of speed**: `e2e/speed.mjs`, started by `cargo xtask bench`. It plays a fixed way through the real game in Chrome at
   full screen (start, run, climb, four vines, a fight, a seed), measures loading (cold and warm) and the time of every frame, draws them
   (JSON and one line per part: average, 95 %, 99 %, longest, size of the 3D image, step of quality), compares them with plan §6.9 and says
   which limit is missed. Also in the desktop program (`--desktop`). `artifacts/B/light/bench.mjs` and `artifacts/B/speed/` are a good start.
   It takes `target/browser.lock` itself, needs less than three minutes, and says that numbers are only valid on a quiet laptop on AC power.
2. **The playing script knows all heroes**: `cargo xtask e2e --hero iara` and `--gallery`: for each of the four heroes both weapons and both
   powers against an enemy, with pictures at the moment of the blow, in one run of about four minutes. The judges need these pictures.
3. Findings in `artifacts/B/reviews/platforms.md`: `platforms-4` to `platforms-10`. Some may be done already: check first. Also
   `cargo xtask build-web --example NAME`, which several parts missed.
4. **The first start on another computer** in plain words: `README.md` for whoever builds it, and an Italian `LEGGIMI.txt` in the packages for
   whoever only plays it: start on Windows (including the warning about an unknown program), on macOS, on Linux, from another device in the
   home network, what to do when nothing happens. Try the Linux package from an empty folder with an empty home folder.
5. Read `xtask`, server, page and `ts_net` once more with the eyes of somebody on Windows, on macOS with Safari, on a screen of 4K at 200 %, on
   a machine without a graphics card, with a German keyboard: what fails, what is slow, what is not said? Repair what is in your paths.

6. **WebKit, the engine of Safari, is on this laptop**: the runtime of an installed snap brings GNOME's WebKit with WebGL 2.
   `artifacts/B/webkit/minibrowser.sh` starts it in a sandbox without changing the system, and `artifacts/B/webkit/play-webkit.mjs` lets the
   playing script hold it: on 24 December it played from the title to the saved game. Make this a driver of `e2e/play` like the others
   (`--browser webkit`, a clear message where the runtime is missing, not part of `all`), play to the end including *Continua*, and repair what
   is wrong there. That is the best proof for macOS and iPad that this laptop can give; say in the README that it is a relative of Safari, not
   Safari itself.

7. **The server starts once, and never unseen**, on every system. A second start finds the one that runs: hold a lock (`File::try_lock`) on a
   file in the data folder that contains the address; if it is taken, say *Il server è già acceso: {address}*, open the browser there when
   asked, and end with success. Then `running()` and the lock in `xtask/package/thespade-server.sh` go: they are a stand-in for Linux only.
   Started on Linux without arguments and without a terminal, it does not keep running where nobody sees it. Run `cargo xtask play` once from a
   folder without a website (`--web <new folder> --no-browser --port <free>`): the last repair could not finish that check.

8. **Played as another device plays it**: `cargo xtask e2e --lan` opens the page under the address of this laptop in the home network, plain
   http, where the browser has no secure origin (no `AudioWorklet`, no `navigator.gpu`, no `crypto`). `localhost` hides such mistakes. Play in
   Chrome from the title to the saved game that way, with sound running (state `running` of the audio context), and once with a second page
   open under `localhost` that stores a newer game: the question about the other device has to appear.

9. Checked by the integrator on 24 December: with a plain file server that answers 404 for `/api/...` the page starts, and the display says
   *Salvataggio non riuscito* when something should be stored. Nothing to do.

Accepted when: `cargo test -p xtask`, `cargo test -p ts_save`, then `cargo test -p ts_net -p thespade-server` pass; clippy without warnings;
`cargo xtask platforms` passes; `cargo xtask e2e --browser chrome` and the gallery ran to their end and their pictures are in
`artifacts/B3/platforms/`; the bench ran once in Chrome and once on the desktop (say how busy the laptop was); the run with `--lan` and the run in WebKit ended with the
saved game loaded again.
