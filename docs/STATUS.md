# Status

Single source of truth for the project's state (plan §8.7). A fresh session resumes from here.

**Now:** the full game (M2 to M7) on top of the finished base game (tag `base`, code `62a8918`, packages in `dist/` of the main folder). The plan
is `docs/design/README.md` with its five designs; what builders have to know is `docs/workflow/full/README.md`. The work happens in the git
worktree `artifacts/wt` on the branch `full-game`; `main` moves on only to states that have passed the gates, and goes to
`git@github.com:mlavanga/theSpadeAdventures.git` (private; nothing else is ever pushed there, no tags). **Next action:** see the next section.

## The last day of the full game

On 24 December at 19:00 the owner asked for the finished game **on 25 December in the evening, with an app for Android**, and offers an Android phone for
one hour. So the rounds of `docs/workflow/full/round-*.json` are given up: whatever is ready to start starts, and extras are left out.

| Run | Content | State |
|---|---|---|
| Ground | Everything that several parts need (`docs/design/README.md` §2) | done 24 December, 15:05 |
| Round 1 | W2, W4 the generator of the large world · F1 leaves · R1, R2, M1, M2 light and ground · H1 heroes · A1, A4, A5, A6, A7 people, quests, dialogue, map · K1 far ways, K3 keys · E2, E3, E4 enemies and powers · K10 packages | done but for the repair of E4 |
| `last-day-a.json` | W3, W5, W6, F2, **W7 the new map**, K2 journeys · M4, M3, **M5 water** · A8, T2, E14 the display, also for fingers | W3, W6, F2 done, W5 in review, M4 and A8 in work |
| `last-day-b.json` | **N1 the app for Android** · E15 voices, music of the lords, three volumes | E15 done; the app starts on the virtual phone and shows its loading page |
| `last-day-c.json`, `last-day-f.json`, `last-day-h.json` | T1 fingers · T3 and K4 pages · A2 murmurs of the people and sounds of quests | T1 done, T3 and A2 in work since 22:39 |
| `last-day-d.json` | A9 **people talk and give quests** · E9 minds of the new enemies · K6 weight on the ground | A9 done, E9 in repair, K6 in work |
| `last-day-g.json` | E17 signs · E5 Giaguaro · E6 Trivella · E7 Troll delle Radici · **E10 the three lords**, A12 their quest · E16 fair fights | when E4 of round 1 is done |
| `last-day-e.json` | T4 the trial by touch, in Chrome and in the emulator, and everything for the hour with the phone · Q1 the whole way, the guide | after the others |
| End | Judges and repairs (morning of the 25th) · the owner's phone (20 minutes at noon, 40 at about 17:00) · packages, final report | |

**Left for later** (their assignments stay in `round-2.json` to `round-4.json`): bodies of their own for the three lords (E11 to E13), Troll di Pietra, Pianta
Carnivora and Torretta Laser (E7, E8), things worth finding and bridges (W8, W9, W10), Mirta's own body (A3), hair and cloth that move (H2), litter, roots and vines (F3,
F4), music by place (the rest of A2), what the quests change in the village (A10), living prompts (K5), weight in the air (K7), more about lost connections (K9), light from effects (L1),
T2 and T3 (M6, R3), WebGPU and https (G1, K11).

From 20:29 to 21:31 everything stood still, because the usage limit of the account was reached. It may happen again, about once in five hours; the workflows go on
by themselves afterwards.

## Milestones

| Milestone | Status | Tag | Gates | Key metrics |
|---|---|---|---|---|
| M0 Fondamenta | closed early by the owner's decision (plan §0.6) | `m0` | `cargo xtask ci --quick` green | ADR-001 |
| **B Il Gioco Base** | **done, 24 December 2026** | `base` | `cargo xtask ci` green | the table below |
| M1 Scheletro | is part of the base game | | | |
| M2 to M7 | in work, see "Rounds of the full game" | | | |

## Stages of the base game

| Stage | State |
|---|---|
| B0 Plan, shared groundwork, commit | done 2026-12-23 |
| B1 Eleven parts | done 2026-12-24 06:13: built, reviewed, repaired, committed |
| B2 First playable version | played by a script in Chrome, Brave, Firefox and on the desktop, one ending included; since the repairs all quick gates are green. WebKit (the engine of Safari) played it up to the saved game |
| B3 Improvement | done 2026-12-24 12:28: nine briefs in `docs/workflow/b3/` and one round of repairs after the first judges, all reviewed by somebody else and committed |
| B4 Exit criteria | done 2026-12-24 14:45: all eleven met, see the table below |
| B5 Handover | done 2026-12-24: `dist/TheSpade-linux`, `dist/TheSpade-windows`, how to start in `README.md` |

## The base game against its exit criteria (plan §9 B)

Judged on 24 December 2026. Evidence: `artifacts/B/round-2/INDEX.md` and `artifacts/B/final/`.

| # | Criterion | Result | Proof |
|---|---|---|---|
| 1 | `cargo xtask ci` green | **met**: exit code 0 at 14:35 | 24 December |
| 2 | A script plays everywhere, one run to the ending | **met**: Chrome and the desktop program to the ending; Brave, Firefox, WebKit, and Chrome as another device up to the saved game | `artifacts/B/final/`. Firefox needed a second run: in the first one the script held the button for ever at the rim of a platform, where only a new click leads on. The script now clicks again, as a person would |
| 3 | Every weapon and every superpower | **met** | `crates/combat/tests/fights.rs`, `crates/powers/tests/powers.rs`, `crates/ai/tests/balance.rs` |
| 4 | Three families attack at random by the tables, Facile preset | **met** | `assets/data/encounters.ron`, tests of `ts_ai` and `ts_enemies`; 2 enemies met in every play-through |
| 5 | Speed in Chrome, full screen | **met**: 59.0 pictures a second, 95 % within 18.8 ms, 99 % within 20.3 ms, longest 41 ms, 1280×720; title after 12.4 s, the second time after 5.9 s | `artifacts/B/round-2/speed3/` |
| 6 | Packages and platforms | **met**, as far as it can be tried here: package for Linux started from an empty folder (window and browser), glibc 2.34 or newer; package for Windows built on Linux, never started; Windows and macOS compile (`cargo xtask platforms`) | `dist/`, `README.md` |
| 7 | One slot, two devices, configuration | **met** | step `two-devices` in every browser, tests of `ts_net`, `ts_save` and the server |
| 8 | Italian, superpowers in menu and guide | **met** | lint of `ts_i18n` in the gates, judge for Italian, test `the_guide_lists_every_superpower` |
| 9 | Licences | **met** | `assets/LICENSES.md`, `licenze/` in every package |
| 10 | Pictures at least 3.0, nothing below 2 | **met**: 3.25, nothing below 3 | below |
| 11 | README and ARCHITECTURE | **met** | both files |

Pictures, eight lines of the rubric (plan §7.2), average **3.25**, nothing below 3: light 3.5, materials 3, plants 3, vines 3, characters 3, effects
3.5, interface 4, steadiness of the picture 3.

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
| 2026-12-24 | The large world is 700 m wide and planned at the start | `docs/adr/ADR-002-large-world.md` |
| 2026-12-24 | The full game is built in a worktree of its own, so that the finished base game stays untouched until something better has passed the gates | `docs/workflow/full/README.md` |

## Known issues

- Small things for later, sorted by crate: `docs/BACKLOG.md`.
- Two working copies (`artifacts/wt` is a git worktree) must never share a build folder: cargo picks `target/` by the current folder, not by
  `--manifest-path`. Set `CARGO_TARGET_DIR` for the second one.
- Cargo's unused-dependency lint is off while the crates are shells. Turn it back on when the parts are joined (root `Cargo.toml`).
- Chrome 155 crashes when a script closes it while the game still runs. Players are not affected. `e2e/tools/run-page.mjs` closes the page first; since
  then one crash in 45 starts. Each crash also upsets KDE's crash notifier, a fault that was on this laptop before the project. The dumps of
  23 December (about 3 GB in `/var/lib/systemd/coredump`) expire after two weeks.
