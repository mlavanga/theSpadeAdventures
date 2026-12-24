# Status

Single source of truth for the project's state (plan §8.7). A fresh session resumes from here.

**Now:** the base game (plan §0 and §9 B), decided by the owner on 2026-12-23 at 23:15. All eleven parts are built, reviewed by somebody
else, repaired and joined. The improvement round (B3) is nearly through: fights, enemies, movement, looks, surfaces and forest are finished
and committed; interface, sound and platforms are in their review or repair (24 December, 10:35). **Next action:** test and commit each of
them when it is finished. Meanwhile the judges look at the joined state (`integrated: true` and `evidence` in
`docs/workflow/thespade-milestone.js`, evidence in `artifacts/B/round-1`), and what they find is repaired. Then speed and loading on a quiet
laptop, the exit criteria (B4) and the handover (B5). Code freeze at the latest at 16:00, packages from 15:00 on.
**Target: 24 December 2026, 18:00.**

## Milestones

| Milestone | Status | Tag | Gates | Key metrics |
|---|---|---|---|---|
| M0 Fondamenta | closed early by the owner's decision (plan §0.6) | `m0` | `cargo xtask ci --quick` green | ADR-001 |
| **B Il Gioco Base** | **stages B1 to B3** | | | |
| M1 Scheletro | is part of the base game | | | |
| M2 to M7 | on top of the base game, see the table in plan §9 | | | |

## Stages of the base game

| Stage | State |
|---|---|
| B0 Plan, shared groundwork, commit | done 2026-12-23 |
| B1 Eleven parts | done 2026-12-24 06:13: built, reviewed, repaired, committed |
| B2 First playable version | played by a script in Chrome, Brave, Firefox and on the desktop, one ending included; since the repairs all quick gates are green. WebKit (the engine of Safari) played it up to the saved game |
| B3 Improvement | nine briefs in `docs/workflow/b3/`, started one by one with `{ milestone: "B", buildOnly: true }`. Finished: fights, enemies, movement, looks, surfaces, forest. Running: interface, sound, platforms |
| B4 Exit criteria | |
| B5 Handover | |

## What the experiments of M0 left behind

Finished and reviewed: build checks (G0), assets (A0), start page and effects (S1), input (S3). Finished, last review not done: forest (S2). Stopped
during its second repair, all its tests green: collision (S9). Dropped: S4 to S7. Their code stays in `spikes/` until the base game has taken over
what it needs; decisions are in `docs/adr/ADR-001-base-game.md`.

## Shared groundwork of the base game (orchestrator)

`ts_core` (who is who, progress, settings, random numbers), `ts_collision` (solids and the controller), `ts_rules` (difficulty, levels),
`ts_contracts` (states, order of the systems, messages, practice course, windowless stage). Every part is built against these.

## Toolchain and machine

- Rust 1.100.1 through rustup, pinned in `rust-toolchain.toml`; extra targets installed here: `x86_64-pc-windows-gnu`, `aarch64-apple-darwin`.
- System packages of plan §4.4 plus `mingw64-gcc` (13 packages, none upgraded).
- One engine build per profile thanks to `crates/unify`: select packages with `-p`, never `--workspace`.
- Cold builds (`-j 5`, two at a time): native lint 436 s, native tests 923 s more, web bundle 475 to 571 s, native release 1143 s.
- Playwright drives Chrome and Brave; puppeteer-core drives the stock Firefox.
- KDE never dims, locks or suspends on AC power.

## Decisions

| Date | Decision | Where |
|---|---|---|
| 2026-12-23 | Portable cargo configuration: no mold or clang requirement in the repository | `.cargo/config.toml` |
| 2026-12-23 | wasm-bindgen as a library inside xtask instead of Trunk (Trunk downloads tools from outside the allowed sources) | `xtask/src/web.rs` |
| 2026-12-23 | Extra crate `crates/unify`, so that the engine compiles once per profile | `crates/unify/Cargo.toml` |
| 2026-12-23 | Milestones run `docs/workflow/thespade-milestone.js`: the script of plan §8.5, but an item starts as soon as its own dependencies are finished, an agent without an answer gets a second try, and an interrupted run can be taken over | `docs/workflow/` |
| 2026-12-23 | **Owner: base game first, on several platforms, as the base for the full game** | plan §0 |
| 2026-12-23 | Technical decisions from the experiments | `docs/adr/ADR-001-base-game.md` |

## Known issues

- Small things of B3 that nobody has repaired yet: tuning constants in `ts_combat` (`STEP`, `BRIEF`, `END`, `BRAKE`, `JERK`, `PATIENCE`) belong into the
  data files (fights-3); Zeno's crossbow passes his neck while he aims, hardly visible from behind (looks-2); braids and bob are stiff
  (looks-3).
- Two working copies (`artifacts/wt` is a git worktree) must never share a build folder: cargo picks `target/` by the current folder, not by
  `--manifest-path`. Set `CARGO_TARGET_DIR` for the second one.
- Cargo's unused-dependency lint is off while the crates are shells. Turn it back on when the parts are joined (root `Cargo.toml`).
- Chrome 155 crashes when a script closes it while the game still runs. Players are not affected. `e2e/tools/run-page.mjs` closes the page first; since
  then one crash in 45 starts. Each crash also upsets KDE's crash notifier, a fault that was on this laptop before the project. The dumps of
  23 December (about 3 GB in `/var/lib/systemd/coredump`) expire after two weeks.
