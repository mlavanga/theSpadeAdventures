# Status

Single source of truth for the project's state (plan §8.7). A fresh session resumes from here.

**Now:** M0 in progress. **Next action:** run the M0 workflow (plan §8.5) on the bootstrapped skeleton.

## Milestones

| Milestone | Status | Tag | Gates | Key metrics |
|---|---|---|---|---|
| M0 Fondamenta | bootstrap done, spikes to run | | | |
| M1 Scheletro | not started | | | |
| M2 La Foresta | not started | | | |
| M3 Il Movimento | not started | | | |
| M4 Il Combattimento | not started | | | |
| M5 L'Avventura | not started | | | |
| M6 La Rifinitura | not started | | | |
| M7 Il Collaudo | not started | | | |

## M0 bootstrap (done inline by the orchestrator, 2026-12-23)

- **Toolchain:** Rust 1.100.1 through rustup, with clippy, rustfmt and `wasm32-unknown-unknown`, pinned in
  `rust-toolchain.toml`. System packages of plan §4.4 are installed (clang 22.1.8, mold 2.40.4, binaryen 126 and the
  `-devel` packages). No linker is configured: Rust links with its bundled lld, so a fresh clone builds on any OS.
- **Engine:** Bevy 0.20.1, pinned exactly, with a curated feature list in the root `Cargo.toml`. All other versions were
  checked against crates.io on the same day and are locked in `Cargo.lock`.
- **Workspace:** the crates of plan §6.1 exist as empty shells; engine crates expose an empty plugin that `bins/thespade`
  registers. Spike crates `spikes/s1-web`, `s2-forest`, `s3-input`, `s4-audio`, `s5-server`, `s7-character` exist with
  valid manifests and an empty `main`. Spike S6 is JavaScript and lives in `e2e/`.
- **Tooling:** `cargo xtask ci [--quick]` runs G1 to G5 as far as they exist (rustfmt, clippy, dependency rules, name
  denylist, tests, release and web builds). `cargo xtask build-web -p <package> --backend gl|gpu|both` makes bundles;
  wasm-bindgen runs as a library, so no CLI has to match the lockfile. Trunk is not used.
- **Browser harness:** `node e2e/tools/run-page.mjs` opens a page in the installed Chrome, Brave or Firefox, headed, on the
  real GPU, and reports console, errors, frame intervals and a screenshot. Playwright drives Chrome and Brave;
  puppeteer-core drives the stock Firefox through WebDriver BiDi, because Playwright needs its own patched Firefox.
- **Desktop:** KDE never dims, locks or suspends on AC, so unattended browser runs are not throttled.

- **One engine build per profile.** `-p` selections used to resolve different features for `glam`, `serde` and 30 more
  crates, which would have compiled the engine once per crate. `crates/unify` fixes that; the gates build in three groups
  (pure, engine, host tools) and `cargo ... --workspace` is off limits. Checked: 24 selections, native and web, 0 differences.

### Cold build times (empty crates, `-j 5`, native and web chains running at the same time)

| Build | Time |
|---|---|
| Native lint (`clippy`, everything) | 436 s |
| Native test build after that | 923 s |
| Web bundle `gl` (profile `web`) | 571 s |
| Web bundle `gpu` after `gl` | 465 s |

Bundle size of the empty app: 135 MiB raw with names, 49.9 MiB after `wasm-opt -O2` (about 2 minutes), 12.8 MiB gzipped.

### Facts found so far

| Fact | Source |
|---|---|
| On WebGL2 the engine allows one directional light and one shadow cascade | `bevy_pbr` `render/light.rs` |
| SSAO needs compute; its docs say it supports neither WebGL2 nor WebGPU | `bevy_pbr` `ssao/mod.rs` |
| The atmosphere plugin needs compute shaders, so it does not load on WebGL2 | `bevy_pbr` `atmosphere/mod.rs` |
| `MainPassResolutionOverride` renders the main 3D pass at a lower resolution and leaves post-processing alone | `bevy_camera` `camera.rs` |
| `navigator.gpu` exists in Chrome 155 and Brave 155 here, and is missing in Firefox 151 | harness run |
| The published `bevy` crate contains its examples and migration guides, so docs-first needs no network | `~/.cargo/registry` |

The plan's tier table (§6.4) gives T1 two cascades on "WebGL2 or WebGPU". The first fact rules that out on WebGL2 with the
stock renderer; S8 has to settle it in an ADR.

## Briefing for the M0 planner

- **Paths.** S1 to S5 and S7 own `spikes/<name>/`, S6 owns `e2e/` (keep `e2e/tools/run-page.mjs` working: every spike uses it),
  S8 owns `docs/adr/` and depends on all the others. Root manifests are shared: spikes use crates that are already declared.
- **Reports.** Each spike ends with `spikes/<name>/REPORT.md`: the question, the answer, how to reproduce it (exact commands),
  the numbers with their conditions, and a recommendation. S8 builds the ADRs from these files.
- **Reproducible measurements.** S2 and S7 need one command each that anybody can re-run and that writes JSON, for the browser
  and natively, because the evidence runner repeats them alone on the machine. About a minute per configuration is enough.
- **The 60 Hz cap hides headroom.** Report frame times with and without the cap: Chrome switches
  `--disable-frame-rate-limit --disable-gpu-vsync` (pass them with `--flag`), and `PresentMode::AutoNoVsync` natively.
  Check that uncapped numbers are plausible before relying on them, for example by scaling the resolution.
- **Collision has no spike of its own**, yet ADR-005 needs evidence. Measure `parry3d` where it will run: a capsule moving
  over a heightfield with about 500 trunk and branch capsules, cost per step natively and in WebAssembly. It has no engine
  dependency and fits S2 or S7.
- **Interface approach (ADR-007)** needs evidence that engine UI text stays sharp at native resolution while the 3D pass is
  scaled, and that Italian accented letters render with an OFL font. This fits S2.
- **S5 has no WebAssembly client yet.** The save round trip can be proven from a page in Chrome over HTTP and HTTPS.
- **WebGPU cannot be reached in Chrome here by default.** S1 should find out whether a switch exposes an adapter for testing
  only, so that the `gpu` bundle is started at least once on this laptop. Players never need such a switch.

## Decisions

| Date | Decision | Where |
|---|---|---|
| 2026-12-23 | Portable cargo configuration: no mold or clang requirement in the repository | `.cargo/config.toml` |
| 2026-12-23 | wasm-bindgen as a library inside xtask instead of Trunk (Trunk downloads tools from outside the allowed sources) | `xtask/src/web.rs` |

| 2026-12-23 | Extra crate `crates/unify` (not in plan §6.1), owned by the integrator, so that the engine compiles once per profile | `crates/unify/Cargo.toml` |

## Known issues

- Cargo's unused-dependency lint is off while the crates are shells. Turn it back on at the end of M1 (root `Cargo.toml`).
