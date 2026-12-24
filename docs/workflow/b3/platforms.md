# Platforms: one command, and it runs; one script, and we know

Owns: `xtask`, `e2e`, `.github`, `README.md`, `web`, `config`, `bins/thespade-server`, `crates/net`, `crates/save`.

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

Accepted when: `cargo test -p xtask`, `cargo test -p ts_save`, then `cargo test -p ts_net -p thespade-server` pass; clippy without warnings;
`cargo xtask platforms` passes; `cargo xtask e2e --browser chrome` and the gallery ran to their end and their pictures are in
`artifacts/B3/platforms/`; the bench ran once in Chrome and once on the desktop (say how busy the laptop was).
