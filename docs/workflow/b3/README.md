# Improvement round of the base game (stage B3, plan §0.5): what every owner and reviewer has to know

The base game is complete and playable. This round makes it look and feel like a good game, and removes the small defects that the first
reviews found. The owner of the project asks for an "extremely realistic" picture, for a game that is fluid and nice to play, and for one
that runs on many computers. Judge your own work as a demanding player would.

- **Your order** is the brief of your item in this folder, together with the findings that it names. They are texts in
  `artifacts/B/reviews/<part>.md`: look for the identifier. They are part of your order even if they were called minor there.
- **Time limits.** Two hours to build, half an hour to review, one hour to repair. At the limit hand over what is finished and say what is
  missing. Begin with what a player notices most. No experiment, measurement or test that cannot change a decision.
- **Pictures.** `cargo run -p thespade --example view -- artifacts/B3/<item>/view [hero]` shows the whole game without a window: every
  screen and important places. Most crates have an example of their own that makes pictures of one part. Look at your pictures with your own
  eyes, at full size, and compare them with those from before your change. Keep only the pictures that prove something; everything goes to
  `artifacts/B3/<item>/`.
- **The running game.** `cargo xtask build-web --features testhooks --out artifacts/B3/<item>/web` builds a page with test hooks into a
  folder of your own (delete it at the end), `dist/e2e` is shared and belongs to `cargo xtask e2e`.
- **Do not queue for the screen.** For pictures and for playing through, start the browser or the desktop program with
  `tools/invisible.sh <command>`: a screen of its own that nobody sees, with the real graphics chip and without a lock, for example
  `tools/invisible.sh node e2e/play.mjs --browser chrome --web artifacts/B3/<item>/web --out artifacts/B3/<item>/play`. Only timing needs
  the real screen and `flock target/browser.lock`.
- **Speed.** Chrome on this laptop: at most 250 draw calls with shadows, 600 000 triangles, 3 ms of rules per step, 2 ms of building meshes
  per frame, 60 frames per second at 1280×720 and more. Loading at most 20 s from a cold start, first playable picture. Nothing may be
  prepared (shaders, pictures) after the loading screen.
- **WebGL2 is the floor**, other devices use plain http, and Safari, Windows and macOS have to work as well (plan §0.3).
- **A base, not a throw-away version** (plan §0.4): the next plant, weapon, enemy or place is one entry more.
- Several items run at the same time in this working tree. If a crate that you do not own does not compile for a moment, wait a minute and
  try again; do not repair it.
- Report honestly what you saw, ran and skipped.
- **Strange compile errors before 07:43 on 24 December** (`ts_contracts` or `ts_quality` with fields or names that nobody has written, a test program
  that does not fit its source) came from the integrator: builds of the private copy `artifacts/wt` landed in the shared `target/`. That has
  stopped, and every crate that differed will be built again from this tree. If you started in `artifacts/wt` yourself, set
  `CARGO_TARGET_DIR` to the `target/` of the tree whose `Cargo.toml` you name: cargo chooses that folder by the current folder.
- **Joined by the integrator at 07:52 on 24 December:** `ts_contracts` has a sound for every weapon, power and enemy (`Sound`), `Effect::Leap` and
  `Effect::Awakening`, `SHADE_LAYER`, `ImageSize` and the test command `{"slow":3}`; the saved game knows the last altar (`Progress::altar`, version 2).
  The first build after that takes some minutes longer.
