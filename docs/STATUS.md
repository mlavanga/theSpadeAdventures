# Status

Single source of truth for the project's state (plan §8.7). A fresh session resumes from here.

**Now (night to 27 December 2026):** every part of the full game that was promised is built and reviewed, and it speaks Italian, English and Spanish. Version **0.9.0** (commit `44c2afa`) has passed the
gates and is the first release on GitHub. On top of it came the app for iPhone and iPad. `main` moves on only to states that have passed the gates, and goes to
`git@github.com:mlavanga/theSpadeAdventures.git` (**public**; only `main` goes there, and releases with the app for Android). What is left: the evidence for the judges, their round and its repairs, the
official measurement of speed, packages for all systems (baton 1).

The plan is `docs/design/README.md` with its designs (the plan of the base game: `plan/videogame_plan.md`); what builders have to know is `docs/workflow/full/README.md`. The work happens in the git worktree
`artifacts/wt` on the branch `full-game`. **Next action:** `plan/batons/README.md`.

**Wishes of the owner, 26 December, 23:10 and 23:38:**

| Wish | State |
|---|---|
| How the apps are built, why Rust, how to publish: a document that is not in git | `dist/BUILD_AND_PUBLISH.md` of the main folder |
| Italian, English and Spanish, to be chosen in the menu | built for all platforms: *Opzioni → Lingua*, at the first start the language of the device (`docs/adr/ADR-003-three-languages.md`) |
| Google Play: free of charge, `thespade.adventures`, with the account of a developer who has one | the bundle (`cargo xtask android --bundle`), the texts, the answers and the page about privacy (`store/`) are ready, and the app has passed its trial on Android 16 (`docs/PHONE.md`, part 5). The pictures for both stores are in `dist/store/` of the main folder, made by `store/pictures.mjs`. Baton 3 |
| Releases of the `.apk` on GitHub | version 0.9.0, signed with the key of the game (`artifacts/keys` of the main folder: **never delete, never publish**). `artifacts/full/releases/publish.sh` makes a release |
| An app for iPhone and iPad | written and joined: the whole game compiles for both, and `cargo xtask ios` packs it on a Mac. Nobody has a Mac: it can only be linked and tried on one. **The owner has not yet said whether the Macs of GitHub may be used** (asked on 26 December, 23:43); until then nothing is started there. Baton 4 |
| Batons for whoever goes on | `plan/batons/` |

## The full game: 26 December

The owner asked on 24 December for the finished game with an app for Android on the evening of 25 December. **That was missed**: ten helpers at once
overloaded the laptop and used up the weekly limit of the account, and nothing ran from 24 December 23:56 to 26 December 01:00. Since then at most
four work at the same moment. On 26 December in the morning the owner set this order:

| # | Task | State |
|---|---|---|
| 1 | Copy the packages to the second laptop (Ubuntu 22.04, in the home network, clone of this repository) and see quickly whether they run | done 10:05: `dist/TheSpade-linux` there, unpacked. Window: 45 to 55 pictures a second at 1844 x 1016 on its HD 630; server: 20 360 answers in 40 s without a failure, 13 MB; Chrome 135: 49 pictures a second, no message. Its firewall (`ufw`) keeps other devices out until `sudo ufw allow 8080/tcp` |
| 2 | The app for Android at once, tried on the virtual phone; a short guide for adb (`docs/PHONE.md`); then the owner's phone, one hour at most | done 11:29: 60 pictures a second on a Galaxy S26 Ultra, everything by touch, two defects repaired; numbers in `docs/PHONE.md`. Open: a tablet (the owner tries it), a phone with another graphics chip |
| 3 | The plan in a folder of its own, with the original beside it | done: `plan/videogame_plan.md`, `plan/videogame_plan_original.md` |
| 4 | Everything else | below |

| Run (`docs/workflow/full/`) | Content | State |
|---|---|---|
| Round 1 and `last-day-a` to `last-day-h` | Ground, generator, light, heroes, people, quests, dialogue, map, keys, far ways, enemies and powers from files, packages; ways, streaming, waking up, crowns (W3, W5, W6, F2), light of the heroes (M4), display (A8), fingers (T1), voices and music (E15), people talk (A9), murmurs (A2), the app (N1) | done, on `full-game` |
| `day-26-a.json`, `day-26-b.json` | The two runs planned for this day | the first was paused at 10:45 on the owner's wish, for the app and the second laptop. E9 (minds of the enemies) is finished and reviewed. What the others had written was completed by the integrator, passes all gates and is in `main`, but nobody else has reviewed it |
| `day-26-c.json` | Both in one: S1 a picture without the needless copy, E5 Giaguaro into the game with all signs, **M5 water**, K2 journeys, **E10 the three lords**, E6 Trivella, E7 Troll delle Radici, E14 bar of the lords, K4 options, W7 last look at all 22 places, N1 review of the app and the hole of the camera, K6 films, T4 trial by touch, A12 the lords' quest, E16 fair fights, Q1 the whole way and the guide. Each part begins with the review of what was completed this morning | done on 27 December at 00:47, begun at 12:37, run `wf_dd389d01-e29` (script `artifacts/full/runs/day-26-c.js`). Every part is finished, reviewed and committed: S1, E5 (14:11), K2 (14:45: one click on compass or map, 275 m in 54 s in the real program), E10 and E6 (15:40), M5 (16:10), E7 (16:20), E14 (17:55), K6 (18:35, and at 19:05 what its report left open: rolls out of a blow and elbows no longer jump), K4 (19:25). All three lords were fought in the real program from the warning to the saved victory without an error message, and a script played the whole game from the title to the ending on the desktop (13 steps, Iara). W7 (20:50: at most 245 draw calls and 585 202 triangles from every platform and vine), T4 (20:50: 21 of 21 steps by touch in Chrome at three sizes, saving and going on in the app at two), A12 (20:35: Mirta sends the hero to the three lords), N1 (21:15: the app fills the whole screen of a phone, around the hole for the camera). The integrator's own changes of the day were reviewed by somebody who has not made them, and what that found is repaired (21:50). E16 (fair fights), Q1 (27 December, 00:48: the script plays the whole way of a new player in Chrome, 20 steps from the lesson to a lord and a lost graphics card; what it found, that whoever lands on a high stone is stuck, is repaired) |
| End | Judges and repairs, packages for all systems, final report | |

**What the packages of noon do** (built from `f1c01b6` with every part compiled anew; app, desktop program and website hold word for word the same texts and data):

| | Result |
|---|---|
| Gates | `cargo xtask ci --quick`: 84 steps passed; the one that failed (a line too long in LEGGIMI) is repaired and its 70 tests pass |
| App | whole trial on the virtual device, once at the size of a phone and once at that of a tablet (2136 x 3200): new game, moving, home key, back key, process ended, *Continua* at the same place. On the Galaxy S26 Ultra ran the version of 11:12, which has the same files except the program itself |
| Server | 24 402 answers in 30 s without a failure, 15 MB of memory |
| Desktop program | 85 s of play by keys, 796 MB from start to end, closes cleanly, asks for nothing above glibc 2.34 |
| Loading in Chrome | title after 11.9 s with an empty cache, after 6.0 s with a full one (limits 20 and 8) |
| Speed in Chrome | **met**: 57.9 pictures a second at full screen, 95 % within 19.0 ms, 99 % within 20.8 ms, longest 43 ms, 1280 x 720 (`artifacts/full/S1/speed-cool`; the base game had 59.0 and 18.8 ms). Right after a long build, when heat slows the graphics chip down to 90 %, still 55.0 and 20.2 ms. There is no reserve: in the village the adaptive quality lets the forest end at 0.6 of the usual reach (base game 1.0). Item S1 of the next run saves a needless copy, about 1.4 of 16 ms |
| Second laptop | went offline at 11:52, before the packages were ready. It still has the app of 11:04 and the Linux package of the base game. `artifacts/full/node/final/deliver.sh there` brings the new files and compares all of them |

**Left for later** (their assignments stay in `round-2.json` to `round-4.json`): bodies of their own for the three lords (E11 to E13), Troll di Pietra, Pianta
Carnivora and Torretta Laser (E7, E8), things worth finding and bridges (W8, W9, W10), Mirta's own body (A3), hair and cloth that move (H2), litter, roots and vines (F3,
F4), music by place (the rest of A2), the bell of the village as a thing to look at (the rest of A10: it is heard, and Zeno's lamps hang on the ladders), living prompts (K5), weight in the air (K7), more about lost connections (K9), light from effects (L1),
T2 and T3 (M6, R3), WebGPU and https (G1, K11).

## Milestones

| Milestone | Status | Tag | Gates | Key metrics |
|---|---|---|---|---|
| M0 Fondamenta | closed early by the owner's decision (plan §0.6) | `m0` | `cargo xtask ci --quick` green | ADR-001 |
| **B Il Gioco Base** | **done, 24 December 2026** | `base` | `cargo xtask ci` green | the table below |
| M1 Scheletro | is part of the base game | | | |
| M2 to M7 | in work, see above | | | |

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
- Two copies of the project must never share a build folder without `artifacts/full/tools/own.sh`. Cargo picks `target/` by the current folder, not by `--manifest-path`; it
  compares only times; and it keeps files outside of a crate's own folder (`assets/i18n`, `assets/data`, fonts) by absolute path. A second copy then gets old
  pieces, texts and data without a word. `own.sh` makes everything count as changed when the owner of the folder changes; `newest.py` beside it shows what is foreign.
- Cargo's unused-dependency lint is off while the crates are shells. Turn it back on when the parts are joined (root `Cargo.toml`).
- Chrome 155 crashes when a script closes it while the game still runs. Players are not affected. `e2e/tools/run-page.mjs` closes the page first; since
  then one crash in 45 starts. Each crash also upsets KDE's crash notifier, a fault that was on this laptop before the project. The dumps of
  23 December (about 3 GB in `/var/lib/systemd/coredump`) expire after two weeks.
