# Status

Single source of truth for the project's state (plan §8.7). A fresh session resumes from here.

**Now (29 December 2026):** the full game is finished, in Italian, English and Spanish: version **1.0.0**, tag `v1.0.0-rc1`, and since the evening of 27 December **1.0.1** with what the trials on other systems had shown.
It has passed the gates, two groups of judges and the trials of its packages. `docs/FINAL_REPORT.md` says how to start it, what was measured, what nobody has tried and what is known. `main` lies at
`git@github.com:mlavanga/theSpadeAdventures.git` (**public**; only `main` goes there, and releases with the finished packages).

**What is still open:**

| What | State | How it goes on |
|---|---|---|
| App Store, iPhone and iPad | **With Apple for review again since 30 December, 11:25** (version 1.0.1, *Waiting for Review*). Sent for the first time on 29 December, 22:17; at 5:16 Apple had found no fault, but wanted a recording from a real device and seven answers about the app (guideline 2.1, *Information Needed*). It has both now. The app becomes public by itself after the approval, at <https://apps.apple.com/app/id6853794463>. Played in Apple's simulator on an iPhone and an iPad, and by a tester on an iPhone 16 Pro Max through TestFlight: seven sessions, no crash | baton 4 |
| App Store, Mac | Prepared, not sent: its page is filled in with texts, pictures and the answers for the reviewer, and the app (1.0.2) passed its trial in the sandbox on 29 December (run 52621620659). **Only the signature is missing**: Apple's developer site refuses the owner's login the certificates, although App Store Connect shows that right as given. Either the holder of the account gives it anew, or whoever signed the app for iPhone signs this one too, with the `sign.sh` of its package | baton 4, *The Mac App Store* |
| Google Play | **Public since 29 December 2026** (sent 21:50, the page opened for everybody at 22:47): <https://play.google.com/store/apps/details?id=thespade.adventures.app>, version 1.0.1, 178 countries, three languages. The entry of 27 December could be seen by one organisation only, for ever, and is unpublished; only the holder of the account can delete it for good | baton 3, `store/ANSWERS.md` |
| Safari | plays since 29 December on a Mac at GitHub, by a script, from the title to the pause and the saved game. Waits for a person at a Mac, an iPhone or an iPad | `docs/BACKLOG.md`, last row |
| The same packages on the Ubuntu laptop | waits for the laptop: out of the network since 26 December, 11:52 | baton 5, `artifacts/full/node/final/deliver.sh there` |
| A real tablet, a hand on the trackpad, an ear for the sound | waits for people | `docs/PHONE.md`, `docs/BACKLOG.md` |

The plan is `docs/design/README.md` with its designs (the plan of the base game: `plan/videogame_plan.md`); what builders have to know is `docs/workflow/full/README.md`. The work happens in the git worktree
`artifacts/wt` on the branch `full-game`. **Next action:** `plan/batons/README.md`.

**Wishes of the owner, 26 December, 23:10 and 23:38:**

| Wish | State |
|---|---|
| How the apps are built, why Rust, how to publish: a document that is not in git | `dist/BUILD_AND_PUBLISH.md` of the main folder |
| Italian, English and Spanish, to be chosen in the menu | built for all platforms: *Opzioni → Lingua*, at the first start the language of the device (`docs/adr/ADR-003-three-languages.md`) |
| Google Play: free of charge, with the account of a developer who has one | **done, public since 29 December** (see above). `store/ANSWERS.md` has every answer that was given. The pictures for both stores are in `dist/store/` of the main folder, made by `store/pictures.mjs`. Baton 3 |
| Releases on GitHub: the `.apk`, since 27 December, 16:09, also the packages for Linux and Windows, since 30 December also the package for macOS and the unsigned app for iPhone and iPad | version 1.0.1 with all five, 1.0.0 with the first three, 0.9.0 before them. The app is signed with the key of the game (`artifacts/keys` of the main folder: **never delete, never publish**). `artifacts/full/releases/publish.sh` makes a release, `add-packages.sh` adds the packages |
| An app for iPhone and iPad | in review since 29 December (see above). `cargo xtask ios` packs it on a Mac, and nobody here has one: GitHub's may be used since 27 December, 16:05. There the app was made and played by touch in the simulator, sixteen steps each on an iPhone and an iPad, all passed. Baton 4 |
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
| End | Evidence, two groups of judges with ten lenses, repairs, speed, packages for all systems, final report | done on 27 December: `docs/FINAL_REPORT.md`, evidence in `artifacts/full/evidence/final` |

**What the packages of version 1.0.1 do** (all from commit `71ba95e`, in `dist/` of the main folder):

| | Result |
|---|---|
| Gates | `cargo xtask ci --quick`: 93 of 93 steps here, and the same on computers of GitHub with Linux, Windows and macOS (run 52149205712) |
| App | installs over version 1.0.0 and keeps the saved game: same hero, place, level, difficulty and forest. The trials by touch on a phone, a small phone and a tablet were made with 1.0.0; the app differs from it only by a rule for devices that draw without a graphics chip |
| Linux | unpacked into an empty folder and played there with keys, in its own window (755 MB) and in Chrome (60 pictures a second in the forest); server: 14 616 answers in 31 s without a failure; nothing above glibc 2.34 |
| Windows | the file from the release, on three computers of GitHub: started, played by a few real keys, saved and closed, in its window and in Edge, and every picture looks right. They have neither a graphics card nor sound |
| macOS | started on a Mac at GitHub (macOS 26, Apple processor) in its own window: title, menu, hero, difficulty, forest, running, pause, saving and closing by a few real keys, exit code 0, and every picture looks right (runs 52161303120 and, on 29 December, 52531491118). Since 30 December in the public release, by the owner's decision. Safari 27.2 there: the same way, four times on 29 December, the last time with ten more minutes of play, without a fault (runs 52525049508, 52529525448, 52529521856, 52535547800); the pictures were read from the canvas, because the screen of that Mac shows no page. Version 1.0.2 went the same way there, in its window and in the next Safari (*Safari Technology Preview*), whose pages can be seen on that screen (run 52616205677) |
| iPhone, iPad | version 1.0.0, made at GitHub, sixteen steps by touch on each in Apple's simulator; no signature yet |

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
| M2 to M7 The full game | **done, 27 December 2026** | `v1.0.0-rc1` | `cargo xtask ci` green | `docs/FINAL_REPORT.md` |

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
