# TheSpade Adventures: rules for every agent

A browser and native third-person adventure in Rust and Bevy, in Italian, English and Spanish, set in a giant forest crossed on vines.

| Read | For |
|---|---|
| `videogame_specs.md` | The owner's requirements. Never edit it |
| `plan/batons/README.md` | **What is still to do**, one package for one agent: start here with an empty context |
| `docs/workflow/full/README.md` | **The full game, which is being built now**: where to work, limits, what already exists |
| `docs/design/README.md` | The one plan out of five designs: what holds where they clash, order of the items, what goes first if time runs short |
| `plan/videogame_plan.md` | The base game (§0, finished 24 December 2026, tag `base`), design (§5), architecture and ownership (§6), gates and rubric (§7), milestones (§9), fallbacks (§10) |
| `docs/STATUS.md` | Where the project stands, decisions, known issues, next action |
| `docs/adr/` | Accepted decisions. An ADR overrides a plan number or tool choice marked *(initial)* or *(default)* |

## Rules (plan §8.3)

1. **Ownership.** Write only inside the paths you were given. Never work in a crate someone else owns. The shared paths
   `crates/core`, `crates/collision`, `crates/contracts`, `bins/thespade`, the root `Cargo.toml`, `Cargo.lock` policy, `.cargo/`,
   `rust-toolchain.toml` and this file belong to the integrator. Need a change there? Describe it in `contractRequests` and
   keep a local stand-in.
2. **Git.** Read-only git is fine. Never run a git command that changes state (`add`, `commit`, `stash`, `checkout`,
   `restore`, `reset`, `clean`, `tag`). The orchestrator commits. Never push or publish anything.
3. **Cargo.** One shared `target/`. Never `cargo clean`, `cargo update`, or delete `target/`. Always select packages with
   `-p`. Never use `--workspace`, `RUSTFLAGS`, another target directory, other `bevy` features or ad-hoc profiles: each of
   these compiles the engine again (10 minutes and more, and everybody waits). So does **one command for a pure crate and an engine
   crate**, such as `cargo test -p ts_save -p ts_net`: test them one after the other (`xtask/src/deps.rs` lists which is which).
   "Blocking waiting for file lock" is normal: wait. Only checks and builds
   for Windows and macOS use `CARGO_TARGET_DIR=target/cross`, because another `--target` in `target/` blocks everybody.
4. **Docs first.** Engine knowledge from memory is stale. Read the pinned sources before writing engine code (below).
5. **Three languages.** Player-facing text goes through `ts_i18n` keys, never in code: correct Italian first (plan §5.13), then English and Spanish
   with the names of `docs/design/terms.md` (ADR-003). A test fails if one is missing.
6. **Originality and licences.** Plan §5.1. Every third-party file gets an entry in `assets/LICENSES.md` before it is used.
   Only CC0 (assets) and OFL (fonts) are acceptable. If the licence cannot be verified at the source, do not use the file.
7. **Evidence.** Report only what you ran, with the real result. Failing is acceptable; hiding it is not. Say what you
   skipped and what you could not verify.
8. **Measurements.** Only the evidence runner produces valid benchmarks; anything measured while others work is indicative
   and must be labelled so. Ports 8080 and 8443 are for the evidence runner and the player: use other ports or port 0.
9. **Root causes.** Fix the cause, not the symptom. Never weaken a test or a budget to pass a gate. Budgets change only by
   ADR with measurements.
10. **Scope.** Stay inside your brief. Put other ideas in `openIssues`.
11. **Machine.** No `sudo`, no system packages, no global installs, nothing written outside this repository except the
    scratch or temp folder and cargo's and npm's caches. Network only for crates.io, rustup, npm and the CC0 sources your
    item names. Stop every process you start (server, browser, game) and touch no process you did not start.

## Shell on this laptop

- `cargo` is not on the PATH: begin a command with `. ~/.cargo/env;`.
- Never write `cd dir && command`: a shell hook breaks the chain and the command is silently skipped. Run from the repository
  root with absolute paths, `--manifest-path`, `npm --prefix`, `git -C`.
- 4 cores, 8 threads, 15 GB of memory, shared with up to five other agents. Limit heavy builds to `-j 4`.
- `/tmp` lies in the memory of this laptop. Large files, build folders and pictures go to `artifacts/` (ignored by git).
- Do not waste wall-clock time. Run independent commands side by side in one call (`a & b & wait`), and write measuring or
  checking scripts so that they finish in about a minute unless a longer run is needed for a reliable answer. Never save time
  by skipping a check, by overloading the machine, or by making a result less reliable.
- Long builds: use a long timeout or a background run, never a sleep loop.
- `wasm-opt` takes three minutes on all cores. Run it only for packages (`build-web --opt`), once, with `nice`, never while trying things out.
- **Pictures and play-throughs need no screen:** `tools/invisible.sh <command>` runs a browser or the desktop program on a screen of its own,
  with the real graphics chip, several at a time, for example `tools/invisible.sh node e2e/play.mjs --help`. `cargo xtask e2e` and
  `node e2e/tools/run-page.mjs` go there by themselves; `--visible` shows the window. Nothing started there outlives the command, not even a server
  in the background.
- **Never touch the saved game of whoever sits here** (`~/.local/share/thespade-adventures`). On the invisible screen the desktop program has a folder of
  its own; anywhere else start it with `THESPADE_STORAGE_FOLDER=<a folder of yours>`.
- **Timing needs the real screen**, and there is one for everybody: from the repository root, start every timing run and every visible window as
  `flock target/browser.lock <command>`, for about two minutes at most. `cargo xtask bench` takes this lock itself: do not start it through `flock`.
- Bundling the web program needs 4 GB of memory for half a minute. While others work, start it with `choom -n 900 --`, so that the kernel ends the
  build and not the work of somebody else if memory runs out.
- Cargo takes `.cargo/config.toml`, and with it the build folder, from the **current folder**, not from `--manifest-path`: stay in the
  repository root, or the engine is compiled again somewhere else.
- Open browsers with `openBrowser` of `e2e/tools/browser.mjs`: it is silent and closes the page before the browser.
  Chrome 155 dumps core when it is closed while the game still runs, and every dump sets off a chain of KDE crash reports
  that costs processor time and disk space.

## Commands

| Goal | Command |
|---|---|
| Lint one crate (also type-checks) | `cargo clippy -p ts_x --all-targets -- -D warnings` |
| Test one crate | `cargo test -p ts_x` |
| Check browser-only code | `cargo clippy --target wasm32-unknown-unknown --profile web -p ts_x -- -D warnings` |
| Format your crate | `cargo fmt -p ts_x` |
| Web bundle | `cargo xtask build-web -p <package> --backend gl` (output in `dist/web/gl/`) |
| Gates G1 to G4 | `cargo xtask ci --quick` |
| Gates G1 to G5 | `cargo xtask ci` |
| Open a page in real Chrome on the GPU | `node e2e/tools/run-page.mjs --help` |

Profiles: `dev` (native work and tests), `release` (native shipping and native benchmarks, thin LTO), `web` (every
WebAssembly build). Third-party crates are declared once in the root `Cargo.toml`; members write `name.workspace = true`.
In spikes you may use any crate that is already declared there.

`crates/unify` keeps the engine cached: it lists every third-party crate of the game so that all `-p` selections resolve the
same features. A crate missing there is a gate failure. Engine crates have no dev-dependencies: property tests and temporary
folders belong to the pure crates. The integrator owns `crates/unify`.

## Engine: Bevy 0.20.1, pinned

Everything you need is on disk; `S=$(echo ~/.cargo/registry/src/index.crates.io-*)`:

- Sources: `$S/bevy_*-0.20.1/src`. Examples for the exact version: `$S/bevy-0.20.1/examples`.
- What changed: `$S/bevy-0.20.1/_release-content/migration-guides` and `release-notes`. Read what touches your area first.
- `glam` is 0.33 and `parry3d` 0.31 because the engine uses that glam. Do not raise either on its own.
- Never use a feature list of your own for `bevy`: it would compile the engine again. Ask for features in `contractRequests`.
- The `webgpu` feature overrides `webgl2`, so there are two bundles. WebGL2 is the baseline and must always work.

**Other devices open the game over plain http** from the address of this laptop in the home network. A browser does not count that as a
secure origin, so these do not exist there: `AudioWorklet`, `navigator.gpu`, `crypto.subtle`, clipboard, service workers, wake lock.
`localhost` hides the mistake. Nothing may need one of them, except what plan and designs offer only over https (WebGPU).

Verified in the pinned sources for **WebGL2**: one directional light, one shadow cascade
(`bevy_pbr/src/render/light.rs`); no compute shaders, hence no SSAO, no atmosphere, no GPU-driven batching; limits are
`downlevel_webgl2_defaults`; the browser build is single-threaded.

## Definition of done (plan §7.3)

- Acceptance criteria met, with the commands and their real results in your report.
- Tests written first and passing. Your crates pass `clippy` with warnings denied, `cargo test` and `cargo fmt --check`.
- Only owned paths changed. No new third-party dependency without the integrator.
- Player-facing text only through i18n keys. Tunable values in `assets/data/`, not constants.
- No per-frame heap allocation in hot systems. No `unwrap()` outside tests unless marked
  `#[expect(clippy::unwrap_used, reason = "...")]`. No `unsafe`, except where Android and iOS offer something only through pointers
  (`crates/app/src/system.rs` and `ios.rs`), and for two names that the Mac App Store does not want to see (`bins/thespade/src/blur.rs`), each time
  with its reason.
- Simulation code is deterministic: seeded streams from `ts_core`, fixed 60 Hz steps, no wall clock, no hash-map iteration
  order, `libm` instead of the platform's maths library wherever results are baked or hashed.
